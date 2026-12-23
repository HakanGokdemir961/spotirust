use super::*;
use layout::X;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use windows::{
    Data::Json::JsonObject,
    Foundation::Uri,
    Security::Cryptography::{Core::HashAlgorithmProvider, CryptographicBuffer as Crypto},
    Web::Http::HttpClient,
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED},
    System::{
        Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
        Registry::*,
        Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE},
    },
    UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW},
};

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "HakanGokdemir961/spotirust";
/// Starts this program only to replace its own file, with administrator rights.
pub(crate) const UPDATE: &str = "--update";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
fn startup(enable: Option<bool>) -> Option<bool> {
    let key = wide(RUN);
    let name = wide("Spotirust");
    let value = wide(&format!("\"{}\"", std::env::current_exe().ok()?.display()));
    unsafe {
        let result = match enable {
            Some(true) => RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                value.as_ptr().cast(),
                (value.len() * 2) as u32,
            ),
            Some(false) => RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()),
            None => {
                let mut buf = vec![0u16; 32768];
                let mut len = 65536;
                let status = RegGetValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    name.as_ptr(),
                    RRF_RT_REG_SZ,
                    null_mut(),
                    buf.as_mut_ptr().cast(),
                    &mut len,
                );
                return Some(status == 0 && buf.get(..len as usize / 2) == Some(value.as_slice()));
            }
        };
        (result == 0).then_some(enable.unwrap_or(false))
    }
}
fn pref() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("Spotirust")
            .join("auto-update"),
    )
}
fn version(s: &str) -> Option<[u32; 3]> {
    let mut it = s.trim_start_matches('v').split('.');
    let mut numbers = [0; 3];
    for n in &mut numbers {
        let part = it.next()?;
        if !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *n = part.parse().ok()?
    }
    it.next().is_none().then_some(numbers)
}
#[derive(Clone)]
struct Release {
    tag: String,
    hash: String,
    url: String,
    size: u32,
}
fn latest(client: &HttpClient) -> Result<Release> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let headers = client.DefaultRequestHeaders()?;
    headers.TryAppendWithoutValidation(&"User-Agent".into(), &"Spotirust".into())?;
    headers.TryAppendWithoutValidation(&"Cache-Control".into(), &"no-cache".into())?;
    let row = JsonObject::Parse(
        &client
            .GetStringAsync(&Uri::CreateUri(&url.into())?)?
            .join()?,
    )?;
    let tag = row.GetNamedString(&"tag_name".into())?.to_string();
    if !tag.starts_with('v')
        || version(&tag[1..]).is_none()
        || row.GetNamedBoolean(&"draft".into())?
        || row.GetNamedBoolean(&"prerelease".into())?
    {
        return Err(fail("Geçersiz sürüm"));
    }
    let url = format!("https://github.com/{REPO}/releases/download/{tag}/spotirust.exe");
    let assets = row.GetNamedArray(&"assets".into())?;
    for i in 0..assets.Size()? {
        let a = assets.GetObjectAt(i)?;
        if a.GetNamedString(&"browser_download_url".into())? != url.as_str() {
            continue;
        }
        let hash = a.GetNamedString(&"digest".into())?.to_string();
        let size = a.GetNamedNumber(&"size".into())? as u32;
        if hash.starts_with("sha256:") && hash.len() == 71 && (1..=64000000).contains(&size) {
            return Ok(Release {
                tag,
                url,
                hash,
                size,
            });
        }
    }
    Err(fail("Windows paketi bulunamadı."))
}
fn install(client: &HttpClient, r: &Release) -> Result<()> {
    if version(&r.tag) <= version(CURRENT) {
        return Err(fail("Sürüm güncel."));
    }
    let exe = std::env::current_exe().map_err(|_| fail("Dosya yolu"))?;
    download(client, r, &exe)
}
fn download(client: &HttpClient, r: &Release, exe: &Path) -> Result<()> {
    let bytes = client
        .GetBufferAsync(&Uri::CreateUri(&r.url.as_str().into())?)?
        .join()?;
    if bytes.Length()? != r.size {
        return Err(fail("Boyut hatası"));
    }
    let digest = HashAlgorithmProvider::OpenAlgorithm(&"SHA256".into())?.HashData(&bytes)?;
    if format!("sha256:{}", Crypto::EncodeToHexString(&digest)?).to_lowercase() != r.hash {
        return Err(fail("Paket doğrulanamadı."));
    }
    let mut buf = windows::core::Array::new();
    Crypto::CopyToByteArray(&bytes, &mut buf)?;
    let token = Crypto::EncodeToHexString(&Crypto::GenerateRandom(12)?)?;
    replace(exe, buf.as_slice(), &token.to_string()).map_err(|_| fail("Yazma hatası"))
}
fn replace(exe: &Path, data: &[u8], token: &str) -> std::io::Result<()> {
    let temp = exe.with_extension(format!("{token}.tmp"));
    let backup = exe.with_extension(format!("{token}.old"));
    let mut file = fs::File::create_new(&temp)?;
    let result = (|| {
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(exe, &backup)?;
        if let Err(e) = fs::rename(&temp, exe) {
            fs::rename(&backup, exe)?;
            return Err(e);
        }
        let _ = fs::remove_file(backup);
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
/// Windows does not let ordinary programs create files in places such as `C:\`.
fn needs_permission(exe: &Path) -> bool {
    let probe = exe.with_extension(format!("{}.tmp", std::process::id()));
    match fs::File::create_new(&probe) {
        Ok(file) => {
            drop(file);
            let _ = fs::remove_file(probe);
            false
        }
        Err(e) => e.kind() == std::io::ErrorKind::PermissionDenied,
    }
}
/// A running program cannot delete its old file, so a later start does it.
fn clean(exe: &Path) {
    let (Some(dir), Some(stem)) = (exe.parent(), exe.file_stem().and_then(|s| s.to_str())) else {
        return;
    };
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let token = name
            .to_str()
            .and_then(|n| n.strip_prefix(stem))
            .and_then(|n| n.strip_prefix('.'))
            .and_then(|n| n.strip_suffix(".old"));
        if token.is_some_and(|t| t.len() == 24 && t.bytes().all(|b| b.is_ascii_hexdigit())) {
            let _ = fs::remove_file(entry.path());
        }
    }
}
/// Asks through the Windows permission prompt. The new process downloads and
/// verifies the package itself, so no file from here is trusted.
fn elevate(exe: &Path, window: usize) -> Event {
    let file = wide(&exe.display().to_string());
    let (verb, args) = (wide("runas"), wide(UPDATE));
    unsafe {
        let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) >= 0;
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            hwnd: window as HWND,
            lpVerb: verb.as_ptr(),
            lpFile: file.as_ptr(),
            lpParameters: args.as_ptr(),
            nShow: SW_HIDE,
            ..Default::default()
        };
        let event = if ShellExecuteExW(&mut info) == 0 {
            if GetLastError() == ERROR_CANCELLED {
                Event::Denied
            } else {
                Event::Failed
            }
        } else if info.hProcess.is_null() {
            Event::Failed
        } else {
            let mut code = 1;
            WaitForSingleObject(info.hProcess, INFINITE);
            let done = GetExitCodeProcess(info.hProcess, &mut code) != 0 && code == 0;
            CloseHandle(info.hProcess);
            if done {
                Event::Installed
            } else {
                Event::Failed
            }
        };
        if com {
            CoUninitialize();
        }
        event
    }
}
/// The elevated half of `elevate`; the result is the process exit code.
pub(crate) fn update_in_place() -> i32 {
    if let Ok(exe) = std::env::current_exe() {
        clean(&exe);
    }
    let init = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
    let result = HttpClient::new().and_then(|client| install(&client, &latest(&client)?));
    if init {
        unsafe { RoUninitialize() }
    }
    i32::from(result.is_err())
}
enum Event {
    Found(Release),
    Installed,
    Denied,
    Failed,
}
#[derive(Default)]
pub(super) struct Settings {
    startup: bool,
    auto: bool,
    latest: Option<Release>,
    rx: Option<mpsc::Receiver<Event>>,
    status: String,
    installed: bool,
    pub popup: Option<String>,
}
impl Settings {
    pub fn start(&mut self) {
        if let Ok(exe) = std::env::current_exe() {
            clean(&exe);
        }
        self.startup = startup(None) == Some(true);
        self.auto = pref().is_some_and(|p| p.is_file());
        self.update()
    }
    pub fn toggle_start(&mut self) {
        if let Some(v) = startup(Some(!self.startup)) {
            self.startup = v
        } else {
            self.status = "Başlangıç ayarı kaydedilemedi.".into()
        }
    }
    pub fn toggle_auto(&mut self) {
        let Some(p) = pref() else { return };
        let result = if self.auto {
            fs::remove_file(p)
        } else {
            fs::create_dir_all(p.parent().unwrap()).and_then(|_| fs::write(p, b"1"))
        };
        if result.is_ok() {
            self.auto = !self.auto
        } else {
            self.status = "Ayar kaydedilemedi.".into()
        }
    }
    fn available(&self) -> bool {
        self.latest
            .as_ref()
            .is_some_and(|r| version(&r.tag) > version(CURRENT))
    }
    pub fn update(&mut self) {
        if self.rx.is_some() || self.installed {
            return;
        }
        let release = if self.available() {
            self.latest.clone()
        } else {
            None
        };
        self.status = if release.is_some() {
            "Paket indiriliyor ve doğrulanıyor…"
        } else {
            "GitHub kontrol ediliyor…"
        }
        .into();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let window = unsafe { GetActiveWindow() } as usize;
        std::thread::spawn(move || {
            if release.is_some() {
                if let Some(exe) = std::env::current_exe().ok().filter(|p| needs_permission(p)) {
                    let _ = tx.send(elevate(&exe, window));
                    return;
                }
            }
            let init = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
            let res = HttpClient::new().and_then(|client| match release {
                Some(r) => install(&client, &r).map(|_| Event::Installed),
                None => latest(&client).map(Event::Found),
            });
            if init {
                unsafe { RoUninitialize() }
            }
            let _ = tx.send(res.unwrap_or(Event::Failed));
        });
    }
    pub fn tick(&mut self) -> bool {
        let Some(event) = self.rx.as_ref().and_then(|r| r.try_recv().ok()) else {
            return false;
        };
        self.rx = None;
        match event {
            Event::Found(r) => {
                let tag = r.tag.clone();
                self.latest = Some(r);
                if self.available() {
                    self.status = format!("{tag} sürümü hazır.");
                    if self.auto {
                        self.update()
                    } else {
                        self.popup=Some(format!("Yeni güncelleme mevcut ({tag}).\nAyarlar → Sistem bölümünden güncelleyebilirsin."))
                    }
                } else {
                    self.status = "Güncelsin.".into()
                }
            }
            Event::Installed => {
                self.installed = true;
                self.status = "Güncellendi. Uygulamayı yeniden aç.".into();
                self.popup = Some(self.status.clone())
            }
            Event::Denied => {
                self.status = "İzin verilmedi. Güncelle’ye basıp Windows iznini onayla.".into()
            }
            Event::Failed => {
                self.status = if self.available() {
                    "Güncellenemedi. Bağlantıyı ve klasör iznini kontrol et."
                } else {
                    "GitHub sürüm bilgisi alınamadı."
                }
                .into()
            }
        }
        true
    }
}
impl App {
    pub(super) fn system_page(&mut self, c: &mut Canvas, width: i32) {
        for (y, name, value, action) in [
            (
                132,
                "Windows açılınca otomatik çalıştır",
                self.system.startup,
                Action::Startup,
            ),
            (
                201,
                "Otomatik güncelle",
                self.system.auto,
                Action::AutoUpdate,
            ),
        ] {
            let r = Rect(X, y, width, 60);
            let hot = self.target(r, action);
            c.round(r, 12, if hot { HOVER } else { PANEL });
            c.text(Rect(X + 18, y, width - 110, 60), name, 17, 600, INK);
            c.round(
                Rect(X + width - 72, y + 16, 52, 28),
                14,
                if value { GREEN } else { LINE },
            );
            c.circle(
                X + width - if value { 34 } else { 58 },
                y + 30,
                10,
                if value { theme::ON_ACCENT } else { INK },
            );
        }
        c.round(Rect(X, 274, width, 160), 12, PANEL);
        let latest = self.system.latest.as_ref().map_or("—", |r| r.tag.as_str());
        c.text(
            Rect(X + 18, 285, width - 36, 32),
            &format!("Spotirust v{CURRENT}     •     GitHub  {latest}"),
            18,
            700,
            INK,
        );
        c.text(
            Rect(X + 18, 319, width - 36, 25),
            "Her açılışta bir kez yeni sürüm kontrol edilir.",
            14,
            400,
            DIM,
        );
        c.text(
            Rect(X + 18, 346, width - 36, 24),
            &self.system.status,
            14,
            500,
            INK,
        );
        if self.system.rx.is_none() && !self.system.installed {
            self.button(
                c,
                Rect(X + 18, 381, 160, 38),
                if self.system.available() {
                    "Güncelle"
                } else {
                    "Kontrol et"
                },
                true,
                Action::Update,
            )
        }
    }
}
#[test]
#[ignore = "GitHub release download"]
fn verify_live_release() {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED).unwrap() };
    let client = HttpClient::new().unwrap();
    let release = latest(&client).unwrap();
    let dir = std::env::temp_dir().join(format!("spotirust-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let target = dir.join("sample.bin");
    fs::write(&target, b"old").unwrap();
    download(&client, &release, &target).unwrap();
    assert_eq!(fs::metadata(&target).unwrap().len(), release.size as u64);
    fs::remove_file(target).unwrap();
    fs::remove_dir(dir).unwrap();
    drop(client);
    unsafe { RoUninitialize() }
}
/// Set SPOTIRUST_ELEVATE to an older Spotirust in a folder that needs
/// administrator rights, then accept the Windows prompt.
#[test]
#[ignore = "Shows the Windows permission prompt"]
fn protected_folder_updates_after_permission() {
    let exe = PathBuf::from(std::env::var_os("SPOTIRUST_ELEVATE").unwrap());
    let before = fs::read(&exe).unwrap();
    assert!(needs_permission(&exe));
    assert!(matches!(elevate(&exe, 0), Event::Installed));
    assert!(fs::read(&exe).unwrap() != before);
}
#[test]
fn update_replaces_the_same_file_and_cleans_up() {
    let dir = std::env::temp_dir().join(format!("spotirust-replace-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let exe = dir.join("spotirust.exe");
    fs::write(&exe, b"old").unwrap();
    assert!(!needs_permission(&exe));
    replace(&exe, b"new", "0123456789abcdef01234567").unwrap();
    assert_eq!(fs::read(&exe).unwrap(), b"new");
    let left = dir.join("spotirust.0123456789abcdef01234567.old");
    let other = dir.join("spotirust.backup.old");
    fs::write(&left, b"").unwrap();
    fs::write(&other, b"").unwrap();
    clean(&exe);
    assert!(!left.exists() && other.exists() && exe.exists());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn update_versions() {
    assert!(version("v0.10.0") > version("0.9.8"));
    assert!(version("v1.2.0-rc1").is_none());
    assert!(version("v1.0.1/abc").is_none());
}
