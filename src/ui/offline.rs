use super::*;
use layout::X;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicU8,
};
use windows::{
    Foundation::{TimeSpan, TypedEventHandler},
    Media::Playback::MediaPlayer,
};
use windows_sys::Win32::UI::Shell::*;
#[derive(Default)]
pub(super) struct Library {
    files: Vec<PathBuf>,
    order: Vec<PathBuf>,
    index: usize,
    media: Option<MediaPlayer>,
    event: Arc<AtomicU8>,
    import: Option<mpsc::Receiver<usize>>,
}
impl Library {
    pub fn active(&self) -> bool {
        self.media.is_some()
    }
}
fn root() -> Option<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    unsafe {
        let mut p = null_mut();
        if SHGetKnownFolderPath(&FOLDERID_Downloads, 0, null_mut(), &mut p) < 0 {
            return None;
        }
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1
        }
        let dir =
            PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(p, n))).join("Spotirust");
        windows_sys::Win32::System::Com::CoTaskMemFree(p.cast());
        fs::create_dir_all(&dir).ok()?;
        Some(dir)
    }
}
fn supported(p: &Path) -> bool {
    p.extension().and_then(|v| v.to_str()).is_some_and(|s| {
        matches!(
            s.to_ascii_lowercase().as_str(),
            "mp3" | "wav" | "m4a" | "aac" | "wma" | "flac"
        )
    })
}
fn collect(dir: &Path, files: &mut Vec<PathBuf>, depth: u8) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_file() && supported(&e.path()) {
            files.push(e.path())
        } else if kind.is_dir() && depth > 0 {
            collect(&e.path(), files, depth - 1)
        }
    }
}
fn copy_file(src: &Path, folder: &Path) -> std::io::Result<()> {
    if !supported(src) || !src.is_file() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let dest = folder.join(src.file_name().unwrap());
    let mut input = fs::File::open(src)?;
    let mut output = fs::File::create_new(&dest)?;
    if let Err(e) = std::io::copy(&mut input, &mut output) {
        drop(output);
        let _ = fs::remove_file(dest);
        return Err(e);
    }
    Ok(())
}
fn song(path: &Path, i: usize) -> Item {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let (artist, title) = name.split_once(" - ").unwrap_or(("Yerel müzik", &name));
    Item {
        title: title.into(),
        artist: artist.into(),
        artists: vec![(String::new(), artist.into())],
        uri: format!("local:{i}"),
        album: path
            .parent()
            .and_then(Path::file_name)
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        ..Default::default()
    }
}
impl App {
    pub(super) fn scan_files(&mut self) {
        let Some(dir) = root() else {
            self.tell("İndirilenler klasörü açılamadı.");
            return;
        };
        let files = &mut self.offline.files;
        files.clear();
        collect(&dir, files, 8);
        files.sort();
        self.items = files.iter().enumerate().map(|(i, p)| song(p, i)).collect();
        self.scroll.set(0);
    }
    pub(super) fn open_folder(&mut self) {
        if let Some(dir) = root() {
            unsafe {
                ShellExecuteW(
                    self.window,
                    null(),
                    wide(&dir.to_string_lossy()).as_ptr(),
                    null(),
                    null(),
                    SW_SHOWNORMAL,
                );
            }
        }
    }
    pub(super) fn import_audio(&mut self, paths: Vec<PathBuf>) {
        if self.offline.import.is_some() {
            self.tell("Kopyalama sürüyor.");
            return;
        }
        let Some(dir) = root() else {
            self.tell("İndirilenler açılamadı.");
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.offline.import = Some(rx);
        std::thread::spawn(move || {
            let count = paths.iter().filter(|p| copy_file(p, &dir).is_ok()).count();
            let _ = tx.send(count);
        });
        self.tell("Müzikler kopyalanıyor…")
    }
    pub(super) fn download_page(&mut self, c: &mut Canvas, w: i32, h: i32) {
        c.text(Rect(X, 78, 244, 40), "İndirilenler", 27, 700, INK);
        if self.offline.active() {
            self.button(
                c,
                Rect(w - 202, 80, 170, 36),
                "Spotify’a dön",
                false,
                Action::StopLocal,
            )
        }
        for (i, (label, action)) in [
            ("Dosya ekle", Action::PickFile(true)),
            ("Klasörü aç", Action::Folder),
            ("Yenile", Action::Go(View::Downloads)),
        ]
        .into_iter()
        .enumerate()
        {
            self.button(
                c,
                Rect(X + i as i32 * 136, 128, 128, 36),
                label,
                i == 0,
                action,
            )
        }
        c.text(
            Rect(X, 170, w - X - 32, 32),
            "Yerel müzik • Aynı klasördeki parçalar birlikte çalınır.",
            15,
            500,
            DIM,
        );
        if self.items.is_empty() {
            c.text(
                Rect(X, 230, w - X - 32, 32),
                "MP3, FLAC, WAV, M4A, AAC veya WMA dosyalarını ekle.",
                16,
                500,
                INK,
            );
            c.text(
                Rect(X, 268, w - X - 32, 32),
                "Spotify indirmeleri için Spotify uygulamasını kullan.",
                15,
                400,
                DIM,
            );
        } else {
            self.rows(c, w, h, 207, false)
        }
    }
    pub(super) fn stop_local(&mut self) {
        if let Some(m) = self.offline.media.take() {
            let _ = m.Pause();
            let _ = m.Close();
            self.player = None;
            self.queue.change_track(None);
            self.next_poll = Instant::now()
        }
    }
    pub(super) fn start_local(&mut self, uri: &str) {
        let Some(path) = uri[6..]
            .parse::<usize>()
            .ok()
            .and_then(|i| self.offline.files.get(i))
        else {
            return;
        };
        let order: Vec<_> = self
            .offline
            .files
            .iter()
            .filter(|p| p.parent() == path.parent())
            .cloned()
            .collect();
        let Some(index) = order.iter().position(|p| p == path) else {
            return;
        };
        if !self.offline.active() && self.player.as_ref().is_some_and(|p| p.playing) {
            self.send(Command::Pause);
        }
        self.offline.order = order;
        self.play_file(index)
    }
    fn play_file(&mut self, index: usize) {
        let mut p = if self.offline.active() {
            self.player.clone().unwrap_or_default()
        } else {
            Player {
                volume: Some(65),
                device: "Bu bilgisayar".into(),
                ..Default::default()
            }
        };
        self.stop_local();
        let path = &self.offline.order[index];
        let event = Arc::new(AtomicU8::new(0));
        let ended = event.clone();
        let failed = event.clone();
        let result = (|| -> Result<MediaPlayer> {
            let m = MediaPlayer::new()?;
            m.SetVolume(p.volume.unwrap_or(65) as f64 / 100.)?;
            m.MediaEnded(&TypedEventHandler::new(move |_, _| {
                ended.store(1, Ordering::Relaxed);
                Ok(())
            }))?;
            m.MediaFailed(&TypedEventHandler::new(move |_, _| {
                failed.store(2, Ordering::Relaxed);
                Ok(())
            }))?;
            let stream: windows::Storage::Streams::IRandomAccessStream = unsafe {
                windows::Win32::System::WinRT::CreateRandomAccessStreamOnFile(
                    &windows::core::HSTRING::from(path.as_os_str()),
                    0,
                )?
            };
            m.SetStreamSource(&stream)?;
            m.Play()?;
            Ok(m)
        })();
        let Ok(media) = result else {
            self.tell("Windows bu dosyayı açamadı.");
            return;
        };
        p.item = song(
            path,
            self.offline
                .files
                .iter()
                .position(|f| f == path)
                .unwrap_or(usize::MAX),
        );
        p.playing = true;
        p.position = 0;
        self.offline.index = index;
        self.offline.media = Some(media);
        self.offline.event = event;
        self.player = Some(p);
        self.updated = Instant::now();
        self.update_local_queue();
    }
    fn update_local_queue(&mut self) {
        let Some(p) = &self.player else { return };
        let order = &self.offline.order;
        let i = self.offline.index;
        let mut upcoming: Vec<_> = (i + 1..order.len()).collect();
        if p.repeat == Repeat::Context || p.shuffle {
            upcoming.extend(0..=i)
        }
        if p.shuffle && order.len() > 1 {
            upcoming.retain(|&n| n != i);
            let mut seed = self.radio_start.elapsed().as_nanos() as u64;
            for j in (1..upcoming.len()).rev() {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                upcoming.swap(j, (seed >> 32) as usize % (j + 1))
            }
        }
        if p.repeat == Repeat::Track {
            upcoming.insert(0, i)
        }
        self.queue.update(
            upcoming
                .into_iter()
                .take(30)
                .map(|j| song(&order[j], j))
                .collect(),
        );
    }
    pub(super) fn local_command(&mut self, cmd: &Command) -> bool {
        let Some(m) = &self.offline.media else {
            return false;
        };
        let Some(p) = &mut self.player else {
            self.stop_local();
            return false;
        };
        match *cmd {
            Command::Play(_) | Command::PlayInList(..) => {
                self.stop_local();
                return false;
            }
            Command::Toggle | Command::Pause => {
                p.playing = !p.playing && matches!(cmd, Command::Toggle);
                let _ = if p.playing { m.Play() } else { m.Pause() };
            }
            Command::Seek(ms) | Command::ResumeAt(ms) => {
                if let Ok(session) = m.PlaybackSession() {
                    let _ = session.SetPosition(TimeSpan {
                        Duration: ms as i64 * 10000,
                    });
                }
                if matches!(cmd, Command::ResumeAt(_)) {
                    let _ = m.Play();
                    p.playing = true
                }
            }
            Command::Volume(v) => {
                let _ = m.SetVolume(v as f64 / 100.);
                p.volume = Some(v);
            }
            Command::Repeat(r) => {
                p.repeat = r;
                self.update_local_queue()
            }
            Command::Shuffle(s) => {
                p.shuffle = s;
                self.update_local_queue()
            }
            Command::Next | Command::Previous => {
                let n = self.offline.order.len();
                let step = if matches!(cmd, Command::Previous) {
                    n - 1
                } else if p.shuffle && n > 1 {
                    self.queue
                        .items
                        .iter()
                        .filter_map(|t| t.uri.strip_prefix("local:")?.parse::<usize>().ok())
                        .find(|&j| j != self.offline.index)
                        .map_or(1, |j| j + n - self.offline.index)
                } else {
                    1
                };
                self.play_file((self.offline.index + step) % n)
            }
            _ => return false,
        }
        true
    }
    pub(super) fn local_tick(&mut self) -> bool {
        if let Some(count) = self.offline.import.as_ref().and_then(|r| r.try_recv().ok()) {
            self.offline.import = None;
            if self.view == View::Downloads {
                self.scan_files()
            }
            self.tell(format!(
                "{count} dosya eklendi. Aynı adlı veya okunamayan dosyalar atlandı."
            ));
            return true;
        }
        let Some(m) = &self.offline.media else {
            return false;
        };
        let Some(p) = &mut self.player else {
            self.stop_local();
            return true;
        };
        match self.offline.event.swap(0, Ordering::Relaxed) {
            2 => {
                self.stop_local();
                self.tell("Dosya çalınamadı. Windows ses codec’ini kontrol et.")
            }
            1 if p.repeat == Repeat::Track => self.play_file(self.offline.index),
            1 if p.repeat == Repeat::Off
                && !p.shuffle
                && self.offline.index + 1 == self.offline.order.len() =>
            {
                p.playing = false;
                p.position = 0;
            }
            1 => {
                self.local_command(&Command::Next);
            }
            _ => {
                if let Ok(session) = m.PlaybackSession() {
                    if let Ok(d) = session.NaturalDuration() {
                        p.item.duration = (d.Duration / 10000) as u32
                    }
                    if let Ok(t) = session.Position() {
                        p.position = (t.Duration / 10000) as u32;
                        self.updated = Instant::now()
                    }
                }
            }
        }
        true
    }
}

#[cfg(test)]
#[test]
fn silent_wav_plays_offline() {
    use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
    unsafe { RoInitialize(RO_INIT_MULTITHREADED).unwrap() };
    let dir = std::env::temp_dir().join(format!("spotirust-audio-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("Güneş - Şarkı #1.wav");
    let mut bytes = b"RIFF".to_vec();
    bytes.extend(32036u32.to_le_bytes());
    bytes.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    bytes.extend(8000u32.to_le_bytes());
    bytes.extend(16000u32.to_le_bytes());
    bytes.extend(b"\x02\0\x10\0data");
    bytes.extend(32000u32.to_le_bytes());
    bytes.resize(32044, 0);
    fs::write(&path, bytes).unwrap();
    assert!(copy_file(&path, &dir).is_err());
    let mut app = App::new(null_mut(), null_mut());
    collect(&dir, &mut app.offline.files, 1);
    app.start_local("local:0");
    let start = Instant::now();
    while app.offline.active() && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(50));
        app.local_tick();
        if app.player.as_ref().is_some_and(|p| p.position > 0) {
            break;
        }
    }
    let playing = app.player.clone();
    if app.offline.active() {
        app.send(Command::Pause);
        app.send(Command::Seek(500));
        app.send(Command::Volume(10));
    }
    let paused = app.player.clone();
    app.stop_local();
    drop(app);
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
    unsafe { RoUninitialize() };
    let p = playing.expect("Windows failed to load the WAV");
    assert_eq!(p.item.title, "Şarkı #1");
    assert_eq!(p.item.duration, 2000);
    assert!(p.position > 0);
    assert!(paused.is_some_and(|p| !p.playing && p.volume == Some(10)));
}
