//! User-initiated, direct download from Spotify. No Soloist binaries ship with Spotirust.
use crate::{api::Web, engine::fingerprint, fail, Result};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    os::windows::{ffi::OsStringExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};
use windows::{
    Foundation::Uri,
    Security::Cryptography::CryptographicBuffer as Crypto,
    Storage::Streams::{Buffer, InputStreamOptions},
    Web::Http::HttpCompletionOption,
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

const URL: &str = "https://soloist-builds.spotifycdn.com/soloist_release_windows_x86_64.zip";
const MAX_ZIP: u64 = 160 * 1024 * 1024;
const MAX_EXE: u64 = 320 * 1024 * 1024;
const BAD_ARCHIVE: &str = "ZIP geçersiz veya soloist.exe bulunamadı.";
const DISK: &str = "Soloist klasörüne yazılamadı. Boş alanı ve izinleri kontrol et.";
const NETWORK: &str = "Spotify’a ulaşılamadı. İnternetini kontrol et veya resmî sayfayı aç.";

pub enum Event {
    Status(String),
    Done(PathBuf, String),
    Failed(String),
}
pub fn start() -> Receiver<Event> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let init = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        let result = download(&tx);
        let _ = tx.send(match result {
            Ok((path, hash)) => Event::Done(path, hash),
            Err(e) if e.code().0 == 0x80004005u32 as i32 => Event::Failed(e.message()),
            Err(_) => Event::Failed(NETWORK.into()),
        });
        if init {
            unsafe { RoUninitialize() }
        }
    });
    rx
}

struct Staging(PathBuf);
impl Staging {
    fn create(root: &Path) -> Result<Self> {
        if !root.is_absolute() {
            return Err(fail(DISK));
        }
        fs::create_dir_all(root).map_err(|_| fail(DISK))?;
        let nonce = Crypto::EncodeToHexString(&Crypto::GenerateRandom(16)?)?;
        let dir = root.join(format!(".download-{nonce}"));
        fs::create_dir(&dir).map_err(|_| fail(DISK))?;
        Ok(Self(dir))
    }
}
impl Drop for Staging {
    fn drop(&mut self) {
        // Only files created in our new, private staging directory.
        for f in ["download.zip", "soloist.exe"] {
            let _ = fs::remove_file(self.0.join(f));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn download(tx: &Sender<Event>) -> Result<(PathBuf, String)> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or_else(|| fail(DISK))?)
        .join("Spotirust")
        .join("Soloist")
        .join("bin");
    fetch_zip(tx, URL, &root)
}

fn fetch_zip(tx: &Sender<Event>, url: &str, root: &Path) -> Result<(PathBuf, String)> {
    // A fresh client has no account tokens. Its filter disables redirects and cookies.
    let mut web = Web::default();
    let response = web
        .client()?
        .GetWithOptionAsync(
            &Uri::CreateUri(&url.into())?,
            HttpCompletionOption::ResponseHeadersRead,
        )?
        .join()
        .map_err(|_| fail(NETWORK))?;
    if response.StatusCode()?.0 != 200 {
        return Err(fail(
            "Spotify paketi alınamadı. Resmî sayfadan indirmeyi dene.",
        ));
    }
    let content = response.Content()?;
    let length = content
        .Headers()?
        .ContentLength()
        .and_then(|v| v.Value())
        .ok();
    if length.is_some_and(|len| len == 0 || len > MAX_ZIP) {
        return Err(fail(BAD_ARCHIVE));
    }
    let stream = content.ReadAsInputStreamAsync()?.join()?;

    let dir = Staging::create(root)?;
    let mut file = File::create_new(dir.0.join("download.zip")).map_err(|_| fail(DISK))?;
    let mut total = 0u64;
    let mut last = Instant::now();
    let buf = Buffer::Create(128 * 1024)?;
    loop {
        let part = stream
            .ReadAsync(&buf, 128 * 1024, InputStreamOptions::Partial)?
            .join()?;
        let size = part.Length()?;
        if size == 0 {
            break;
        }
        total += u64::from(size);
        if total > MAX_ZIP {
            return Err(fail(BAD_ARCHIVE));
        }
        let mut bytes = windows::core::Array::new();
        Crypto::CopyToByteArray(&part, &mut bytes)?;
        file.write_all(bytes.as_slice()).map_err(|_| fail(DISK))?;
        if last.elapsed() >= Duration::from_millis(200) {
            let label = match length {
                Some(len) => format!("İndiriliyor  %{}", (100 * total / len).min(100)),
                None => format!("İndiriliyor  {:.1} MB", total as f64 / 1048576.),
            };
            tx.send(Event::Status(label))
                .map_err(|_| fail("İndirme iptal edildi."))?;
            last = Instant::now()
        }
    }
    if length.is_some_and(|len| len != total) {
        return Err(fail("Eksik indirme. Tekrar dene."));
    }
    drop(file);
    let _ = tx.send(Event::Status("Paket açılıyor…".into()));
    unpack(root, dir)
}

fn archive_tool() -> Result<Command> {
    let mut system = [0u16; 512];
    let n = unsafe { GetSystemDirectoryW(system.as_mut_ptr(), system.len() as u32) } as usize;
    if n == 0 || n >= system.len() {
        return Err(fail("Windows sistem dizini bulunamadı."));
    }
    let path = PathBuf::from(std::ffi::OsString::from_wide(&system[..n])).join("tar.exe");
    let mut tool = Command::new(path);
    tool.creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    Ok(tool)
}

// Only read archive contents on stdout. Never let archive paths choose output locations.
fn stream_tar(cmd: &mut Command, limit: u64, mut destination: impl Write) -> Result<()> {
    let mut child = cmd
        .spawn()
        .map_err(|_| fail("Windows tar.exe bulunamadı. Dosyayı elle seç."))?;
    let mut pipe = child.stdout.take().unwrap().take(limit + 1);
    let copied = io::copy(&mut pipe, &mut destination);
    drop(pipe);
    if !matches!(copied,Ok(n) if n<=limit) {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|_| fail(BAD_ARCHIVE))?;
    if !status.success() || copied.map_err(|_| fail(DISK))? > limit {
        return Err(fail(BAD_ARCHIVE));
    }
    Ok(())
}
fn member(list: &str) -> Result<&str> {
    let mut matches = list.lines().filter(|n| {
        n.rsplit('/')
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case("soloist.exe"))
    });
    let name = matches.next().ok_or_else(|| fail(BAD_ARCHIVE))?;
    let clean = name.strip_prefix("./").unwrap_or(name);
    if matches.next().is_some()
        || clean.starts_with('-')
        || clean
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == "..")
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._- /".contains(&b))
    {
        return Err(fail(BAD_ARCHIVE));
    }
    Ok(name)
}
fn check_executable(path: &Path) -> Result<()> {
    use std::io::{Seek, SeekFrom};
    let mut f = File::open(path).map_err(|_| fail(DISK))?;
    let mut dos = [0u8; 64];
    f.read_exact(&mut dos).map_err(|_| fail(BAD_ARCHIVE))?;
    let offset = u32::from_le_bytes(dos[60..64].try_into().unwrap());
    let mut pe = [0u8; 26];
    f.seek(SeekFrom::Start(offset.into()))
        .and_then(|_| f.read_exact(&mut pe))
        .map_err(|_| fail(BAD_ARCHIVE))?;
    if &dos[..2] != b"MZ"
        || &pe[..6] != b"PE\0\0\x64\x86"
        || pe[22] & 2 == 0
        || pe[23] & 32 != 0
        || pe[24..26] != [11, 2]
    {
        return Err(fail("Paket geçerli bir Windows x64 uygulaması içermiyor."));
    }
    Ok(())
}

fn unpack(root: &Path, dir: Staging) -> Result<(PathBuf, String)> {
    let archive = dir.0.join("download.zip");
    let mut magic = [0; 4];
    File::open(&archive)
        .and_then(|mut f| f.read_exact(&mut magic))
        .map_err(|_| fail(BAD_ARCHIVE))?;
    if magic != *b"PK\x03\x04" {
        return Err(fail(BAD_ARCHIVE));
    }
    let mut listing = vec![];
    stream_tar(
        archive_tool()?.arg("-tf").arg(&archive),
        1024 * 1024,
        &mut listing,
    )?;
    let entry = member(std::str::from_utf8(&listing).map_err(|_| fail(BAD_ARCHIVE))?)?;
    let exe = dir.0.join("soloist.exe");
    let file = File::create_new(&exe).map_err(|_| fail(DISK))?;
    stream_tar(
        archive_tool()?
            .arg("-xOf")
            .arg(&archive)
            .arg("--")
            .arg(entry),
        MAX_EXE,
        file,
    )?;
    check_executable(&exe)?;
    let digest = fingerprint(&exe)?.1;
    let dest = root.join(&digest);
    let installed = dest.join("soloist.exe");
    fs::remove_file(archive).map_err(|_| fail(DISK))?;
    // Publish a complete folder. A broken download cannot overwrite a previous version.
    if fs::rename(&dir.0, &dest).is_err()
        && fingerprint(&installed)
            .map(|(_, h)| h != digest)
            .unwrap_or(true)
    {
        return Err(fail("Kurulum tamamlanamadı. Önceki dosya korundu."));
    }
    Ok((installed, digest))
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    #[test]
    fn exactly_one_regular_member() {
        assert_eq!(
            member("notes.txt\nrelease/soloist.exe\n").unwrap(),
            "release/soloist.exe"
        );
        for list in [
            "../soloist.exe",
            "/soloist.exe",
            "soloist.exe\nx/soloist.exe",
            "bad*/soloist.exe",
            "c:/soloist.exe",
            "other.exe",
        ] {
            assert!(member(list).is_err());
        }
    }
    fn fixture() -> (Staging, Vec<u8>) {
        let folder = Staging::create(&std::env::temp_dir()).unwrap();
        let source = folder.0.join("soloist.exe");
        let zip = folder.0.join("download.zip");
        fs::copy(std::env::current_exe().unwrap(), &source).unwrap();
        let result = archive_tool()
            .unwrap()
            .arg("-acf")
            .arg(&zip)
            .arg("-C")
            .arg(&folder.0)
            .arg("soloist.exe")
            .status()
            .unwrap();
        assert!(result.success());
        let data = fs::read(&zip).unwrap();
        (folder, data)
    }
    fn remove_fixture(path: PathBuf) {
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap()
    }
    #[test]
    fn duplicate_and_broken_download_keep_last_good_install() {
        let (root, bytes) = fixture();
        let run = |data: &[u8]| {
            let dir = Staging::create(&root.0).unwrap();
            fs::write(dir.0.join("download.zip"), data).unwrap();
            unpack(&root.0, dir)
        };
        let (path, hash) = run(&bytes).unwrap();
        assert_eq!(run(&bytes).unwrap().0, path);
        assert!(run(b"PK\x03\x04truncated").is_err());
        assert!(run(b"<html>error</html>").is_err());
        assert_eq!(fingerprint(&path).unwrap().1, hash);
        remove_fixture(path);
    }
    #[test]
    fn refuses_invalid_executable() {
        let stage = Staging::create(&std::env::temp_dir()).unwrap();
        let path = stage.0.join("soloist.exe");
        fs::write(&path, b"MZ but invalid").unwrap();
        assert!(check_executable(&path).is_err());
    }
    #[test]
    fn streams_zip_from_loopback_and_selects_executable() {
        use std::io::{BufRead, BufReader};
        let (root, body) = fixture();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let url = format!("http://{}/test.zip", listener.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            for line in BufReader::new(&socket).lines() {
                let line = line.unwrap();
                if line.is_empty() {
                    break;
                }
                assert!(!line.to_lowercase().starts_with("authorization:"));
            }
            write!(socket,"HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()).unwrap();
            socket.write_all(&body).unwrap();
        });
        let (tx, _rx) = mpsc::channel();
        let init = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        let (path, hash) = fetch_zip(&tx, &url, &root.0).unwrap();
        worker.join().unwrap();
        assert_eq!(fingerprint(&root.0.join("soloist.exe")).unwrap().1, hash);
        assert_eq!(path.file_name().unwrap(), "soloist.exe");
        remove_fixture(path);
        if init {
            unsafe { RoUninitialize() }
        }
    }
}
