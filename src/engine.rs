//! Windows-only executable selection, Credential Manager and process ownership.
//! The Soloist key must never be part of Debug, user-facing errors or logs.
use crate::{fail, wide, Result};
use std::{
    fs::{self, File, OpenOptions},
    io::Read,
    mem::size_of,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    ptr::{null, null_mut},
    time::SystemTime,
};
use windows::Security::Cryptography::{Core::HashAlgorithmProvider, CryptographicBuffer as Crypto};
use windows_sys::Win32::{
    Foundation::*, Security::Credentials::*, System::JobObjects::*, UI::Controls::Dialogs::*,
};

const TARGET: &str = "Spotirust/Soloist/v1";
const NO_WINDOW: u32 = 0x08000000;

pub fn select(owner: HWND) -> Result<Option<PathBuf>> {
    let mut buffer = vec![0u16; 32768];
    let title = wide("Spotify'ın resmî paketinden çıkardığın soloist.exe dosyasını seç");
    let filter = wide("Spotify Soloist (soloist.exe)\0soloist.exe\0");
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        lpstrTitle: title.as_ptr(),
        lpstrFilter: filter.as_ptr(),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_DONTADDTORECENT,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        return Ok(None);
    }
    let end = buffer
        .iter()
        .position(|&ch| ch == 0)
        .unwrap_or(buffer.len());
    let path = PathBuf::from(
        String::from_utf16(&buffer[..end]).map_err(|_| fail("Dosya yolu okunamadı."))?,
    );
    validate_path(&path)?;
    Ok(Some(path))
}
fn validate_path(p: &Path) -> Result<()> {
    if !p.is_absolute()
        || p.to_string_lossy().starts_with(r"\\")
        || !p
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("soloist.exe"))
    {
        return Err(fail("Yerel diskteki resmî soloist.exe dosyasını seç."));
    }
    Ok(())
}

// Hold an exclusive-against-write file handle between verification and spawn.
pub(crate) fn fingerprint(path: &Path) -> Result<(File, String)> {
    validate_path(path)?;
    let mut file = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(path)
        .map_err(|_| fail("soloist.exe açılamadı. Dosyayı yeniden seç."))?;
    let hash = HashAlgorithmProvider::OpenAlgorithm(&"SHA256".into())?.CreateHash()?;
    let mut buf = vec![0; 128 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|_| fail("Soloist dosyası okunamadı."))?;
        if n == 0 {
            break;
        }
        hash.Append(&Crypto::CreateFromByteArray(&buf[..n])?)?;
    }
    Ok((
        file,
        Crypto::EncodeToHexString(&hash.GetValueAndReset()?)?.to_string(),
    ))
}

pub struct Settings {
    pub path: PathBuf,
    pub(crate) digest: String,
    key: String,
}
impl Settings {
    pub fn new(path: PathBuf, key: String) -> Result<Self> {
        if key.is_empty()
            || key.starts_with('-')
            || key.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(fail("Geçerli bir Soloist API anahtarı gir."));
        }
        let (_, digest) = fingerprint(&path)?;
        Ok(Self { path, digest, key })
    }
    fn decode(data: &[u8]) -> Option<Self> {
        let mut fields = std::str::from_utf8(data).ok()?.splitn(3, '\n');
        let path = PathBuf::from(fields.next()?);
        let digest = fields.next()?.to_owned();
        let key = fields.next()?.to_owned();
        if digest.len() != 64 || key.is_empty() || validate_path(&path).is_err() {
            return None;
        }
        Some(Self { path, digest, key })
    }
    pub fn read() -> Result<Option<Self>> {
        let mut ptr = null_mut();
        let target = wide(TARGET);
        unsafe {
            if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) == 0 {
                return if GetLastError() == ERROR_NOT_FOUND {
                    Ok(None)
                } else {
                    Err(fail("Windows Kimlik Bilgileri Yöneticisi açılamadı."))
                };
            }
            let entry = &*ptr;
            let value = if entry.CredentialBlob.is_null() {
                None
            } else {
                Self::decode(std::slice::from_raw_parts(
                    entry.CredentialBlob,
                    entry.CredentialBlobSize as usize,
                ))
            };
            CredFree(ptr.cast());
            value
                .map(Some)
                .ok_or_else(|| fail("Soloist ayarlarını yeniden kaydet."))
        }
    }
    pub fn save(&self) -> Result<()> {
        let mut bytes =
            format!("{}\n{}\n{}", self.path.display(), self.digest, self.key).into_bytes();
        if bytes.len() > CRED_MAX_CREDENTIAL_BLOB_SIZE as usize {
            return Err(fail("Dosya yolu veya anahtar çok uzun."));
        }
        let mut target = wide(TARGET);
        let mut user = wide("Spotify Soloist");
        let record = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            TargetName: target.as_mut_ptr(),
            UserName: user.as_mut_ptr(),
            CredentialBlob: bytes.as_mut_ptr(),
            CredentialBlobSize: bytes.len() as u32,
            ..Default::default()
        };
        let ok = unsafe { CredWriteW(&record, 0) };
        bytes.fill(0);
        if ok == 0 {
            return Err(fail("Anahtar Windows'a kaydedilemedi."));
        }
        Ok(())
    }
    pub fn forget() -> Result<()> {
        let target = wide(TARGET);
        unsafe {
            if CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) == 0
                && GetLastError() != ERROR_NOT_FOUND
            {
                return Err(fail(
                    "Kayıt silinemedi. Windows Kimlik Bilgileri Yöneticisi’ni kontrol et.",
                ));
            }
        }
        Ok(())
    }
}

// Closing the last handle to this private job also stops our child on abnormal app exit.
struct Job(HANDLE);
impl Job {
    fn new() -> Result<Self> {
        unsafe {
            let h = CreateJobObjectW(null(), null());
            if h.is_null() {
                return Err(fail("Soloist işlem grubu açılamadı."));
            }
            let job = Self(h);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                h,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            ) == 0
            {
                return Err(fail("Soloist kapanış kuralı uygulanamadı."));
            }
            Ok(job)
        }
    }
    fn attach(&self, cmd: &mut Command) -> Result<Child> {
        let mut child = cmd
            .creation_flags(NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| fail("Soloist başlatılamadı. Windows x64 paketini kontrol et."))?;
        if unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle()) } == 0 {
            let _ = child.kill();
            let _ = child.wait();
            return Err(fail("Windows, Soloist işlem grubuna izin vermedi."));
        }
        Ok(child)
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub struct Engine {
    child: Child,
    _job: Job,
    data: PathBuf,
    started: SystemTime,
}
impl Engine {
    pub fn start(config: &Settings) -> Result<Self> {
        let (_lock, digest) = fingerprint(&config.path)?;
        if digest != config.digest {
            return Err(fail(
                "Soloist dosyası değişti. Resmî dosyayı tekrar seçip anahtarı gir.",
            ));
        }
        let base = PathBuf::from(
            std::env::var_os("LOCALAPPDATA")
                .ok_or_else(|| fail("Yerel uygulama klasörü bulunamadı."))?,
        )
        .join("Spotirust")
        .join("Soloist");
        let data = base.join("data");
        let cache = base.join("cache");
        for dir in [&data, &cache] {
            fs::create_dir_all(dir).map_err(|_| fail("Soloist veri dizini oluşturulamadı."))?;
        }
        let job = Job::new()?;
        let started = SystemTime::now();
        let mut cmd = Command::new(&config.path);
        cmd.current_dir(&base)
            .args([
                "--device-name",
                "Spotirust",
                "--ws",
                "127.0.0.1:0",
                "--cache-size",
                "256",
            ])
            .arg("--data-dir")
            .arg(&data)
            .arg("--cache-dir")
            .arg(cache)
            .arg("--api-key")
            .arg(&config.key);
        let child = job.attach(&mut cmd)?;
        Ok(Self {
            child,
            _job: job,
            data,
            started,
        })
    }
    pub fn check(&mut self) -> Result<()> {
        match self.child.try_wait() {
            Ok(None) => Ok(()),
            Ok(Some(code)) if code.code() == Some(10) => {
                Err(fail("Soloist sürümü eskidi. Resmî paketi güncelle."))
            }
            _ => Err(fail(
                "Soloist durdu. Anahtarı ve başka açık bir Spotirust olup olmadığını kontrol et.",
            )),
        }
    }
    pub fn endpoint(&self) -> Option<String> {
        let path = self.data.join("ws.port");
        if path.metadata().ok()?.modified().ok()? < self.started {
            return None;
        }
        let addr = fs::read_to_string(self.data.join("ws.addr")).ok()?;
        let port = fs::read_to_string(path).ok()?;
        local_endpoint(&addr, &port)
    }
}
fn local_endpoint(addr: &str, port: &str) -> Option<String> {
    let n = port.trim().parse::<u16>().ok()?;
    (addr.trim() == "127.0.0.1" && n != 0).then(|| format!("ws://127.0.0.1:{n}/"))
}
impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_only_loopback_endpoint() {
        assert_eq!(
            local_endpoint("127.0.0.1\n", "50321\n").as_deref(),
            Some("ws://127.0.0.1:50321/")
        );
        for (a, b) in [
            ("0.0.0.0", "9000"),
            ("127.0.0.1", "0"),
            ("127.0.0.1", "65536"),
            ("localhost", "3200"),
        ] {
            assert!(local_endpoint(a, b).is_none())
        }
    }
    #[test]
    fn validates_local_program_and_record() {
        assert!(validate_path(Path::new(r"C:\Tools\soloist.exe")).is_ok());
        for p in [
            r"soloist.exe",
            r"\\server\soloist.exe",
            r"D:\test\other.exe",
        ] {
            assert!(validate_path(Path::new(p)).is_err())
        }
        let blob = format!("C:\\Müzik\\soloist.exe\n{}\nexample", "a".repeat(64));
        assert!(Settings::decode(blob.as_bytes()).is_some());
        assert!(Settings::decode(b"broken").is_none());
    }
    #[test]
    fn replaced_binary_is_refused_before_launch() {
        let root = std::env::temp_dir().join(format!(
            "spotirust-test-{}-{}",
            std::process::id(),
            Crypto::GenerateRandomNumber().unwrap()
        ));
        fs::create_dir(&root).unwrap();
        let path = root.join("soloist.exe");
        fs::write(&path, b"fixture, not an executable").unwrap();
        let settings = Settings::new(path.clone(), "dummy".into()).unwrap();
        fs::write(&path, b"changed fixture").unwrap();
        assert!(Engine::start(&settings)
            .err()
            .unwrap()
            .message()
            .contains("değişti"));
        fs::remove_file(path).unwrap();
        fs::remove_dir(root).unwrap();
    }
    #[test]
    fn owned_job_closes_child() {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(["--ignored", "--exact", "engine::tests::sleep_fixture"]);
        let job = Job::new().unwrap();
        let mut child = job.attach(&mut command).unwrap();
        assert!(child.try_wait().unwrap().is_none());
        drop(job);
        let t = std::time::Instant::now();
        let _ = child.wait().unwrap();
        assert!(t.elapsed().as_secs() < 4);
    }
    #[test]
    #[ignore = "Child process for the job lifetime test"]
    fn sleep_fixture() {
        std::thread::sleep(std::time::Duration::from_secs(6));
    }
}
