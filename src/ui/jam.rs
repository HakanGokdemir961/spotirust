//! Spotirust's own Jam. Everybody plays the music from their own account; only
//! the song and its position travel through the small server in `jam-sunucu`.
use super::*;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender as Tx};
use windows::{
    Data::Json::{JsonObject as Json, JsonValue},
    Security::Cryptography::CryptographicBuffer as Crypto,
};
use windows_sys::Win32::System::{DataExchange::*, Memory::*};

const START: usize = 1;
const JOIN: usize = 2;
const COPY: usize = 3;
const LEAVE: usize = 4;

/// Address of the server, without a path. A build can name another one; an
/// empty address hides Jam.
const SERVER: &str = match option_env!("SPOTIRUST_JAM_SERVER") {
    Some(address) => address,
    None => "wss://spotirust-jam.spotirust.workers.dev",
};
const LETTERS: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
/// Differences up to this many milliseconds are left alone.
const DRIFT: u32 = 2500;
const PING: &str = r#"{"t":"ping"}"#;

fn server() -> Option<String> {
    let address = std::env::var("SPOTIRUST_JAM_SERVER").unwrap_or_else(|_| SERVER.into());
    let address = address.trim().trim_end_matches('/');
    (address.starts_with("wss://") || address.starts_with("ws://127.0.0.1:"))
        .then(|| address.to_owned())
}
/// Builds without a server address do not show Jam at all.
pub(super) fn available() -> bool {
    server().is_some()
}
fn random(count: u32) -> Result<Vec<u8>> {
    let mut bytes = windows::core::Array::new();
    Crypto::CopyToByteArray(&Crypto::GenerateRandom(count)?, &mut bytes)?;
    Ok(bytes.as_slice().to_vec())
}
fn new_code() -> Result<String> {
    let mut code = String::new();
    while code.len() < 12 {
        for byte in random(32)? {
            // The rest would make some letters more likely than others.
            if (byte as usize) < 256 / LETTERS.len() * LETTERS.len() && code.len() < 12 {
                code.push(LETTERS[byte as usize % LETTERS.len()] as char);
            }
        }
    }
    Ok(code)
}
fn shown(code: &str) -> String {
    format!("JAM-{}-{}-{}", &code[..4], &code[4..8], &code[8..])
}
/// Reads a code such as `JAM-ABCD-EFGH-JKLM`; other text is still searched.
fn parse_code(text: &str) -> Option<String> {
    let text = text.trim().to_ascii_uppercase();
    let code: String = text
        .strip_prefix("JAM-")?
        .chars()
        .filter(|c| !matches!(c, '-' | ' '))
        .collect();
    (code.len() == 12 && code.bytes().all(|b| LETTERS.contains(&b))).then_some(code)
}
/// Codes are not sent to Spotify as a search while they are typed.
pub(super) fn looks_like_code(text: &str) -> bool {
    text.trim_start()
        .get(..4)
        .is_some_and(|start| start.eq_ignore_ascii_case("JAM-"))
}
fn valid_track(uri: &str) -> bool {
    uri.strip_prefix("spotify:track:")
        .is_some_and(api::valid_id)
}

#[derive(Clone, Debug, PartialEq)]
struct Shared {
    uri: String,
    title: String,
    artist: String,
    position: u32,
    playing: bool,
    since: Instant,
}
impl Shared {
    fn now(&self) -> u32 {
        let passed = if self.playing {
            self.since.elapsed().as_millis() as u32
        } else {
            0
        };
        self.position.saturating_add(passed)
    }
    /// Spotify can give the same song another id in another country.
    fn same(&self, item: &Item) -> bool {
        self.uri == item.uri
            || (!self.title.is_empty() && self.title == item.title && self.artist == item.artist)
    }
    fn message(&self) -> Result<String> {
        let quote = |s: &str| -> Result<String> {
            let short: String = s.chars().take(200).collect();
            Ok(JsonValue::CreateStringValue(&short.into())?
                .Stringify()?
                .to_string())
        };
        Ok(format!(
            r#"{{"t":"durum","uri":{},"ad":{},"sanatci":{},"konum":{},"caliyor":{}}}"#,
            quote(&self.uri)?,
            quote(&self.title)?,
            quote(&self.artist)?,
            self.now(),
            self.playing
        ))
    }
}
#[derive(Debug, PartialEq)]
enum News {
    People(u32),
    Song(Shared),
    Add(String),
    Ended,
    Unknown,
    Full,
    Offline,
}
fn read(line: &str) -> Option<News> {
    let row = Json::Parse(&line.into()).ok()?;
    let text = |key: &str| {
        row.GetNamedString(&key.into())
            .map(|s| s.to_string())
            .unwrap_or_default()
    };
    let number = |key: &str| row.GetNamedNumber(&key.into()).unwrap_or(0.).max(0.) as u32;
    Some(match text("t").as_str() {
        "kisi" => News::People(number("sayi")),
        "durum" => {
            let uri = text("uri");
            let playing = row.GetNamedBoolean(&"caliyor".into()).unwrap_or(false);
            if !valid_track(&uri) {
                return None;
            }
            let age = if playing { number("yas") } else { 0 };
            News::Song(Shared {
                uri,
                title: text("ad"),
                artist: text("sanatci"),
                position: number("konum").saturating_add(age),
                playing,
                since: Instant::now(),
            })
        }
        "ekle" => News::Add(Some(text("uri")).filter(|uri| valid_track(uri))?),
        "bitti" => News::Ended,
        "yok" => News::Unknown,
        "dolu" => News::Full,
        _ => return None,
    })
}

/// Keeps the connection until the sender is dropped.
fn network(url: String, out: Receiver<String>, news: Tx<News>) {
    loop {
        if let Ok(socket) = protocol::Socket::connect(&url) {
            let mut last = Instant::now();
            let mut ping = last;
            let mut ok = true;
            while ok && last.elapsed() < Duration::from_secs(45) {
                match out.recv_timeout(Duration::from_millis(100)) {
                    Ok(message) => ok = socket.send(&message).is_ok(),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                for line in socket.events.try_iter() {
                    last = Instant::now();
                    if let Some(item) = read(&line.to_string()) {
                        let done = matches!(item, News::Ended | News::Unknown | News::Full);
                        if news.send(item).is_err() || done {
                            return;
                        }
                    }
                }
                if ok && ping.elapsed() > Duration::from_secs(15) {
                    ping = Instant::now();
                    ok = socket.send(PING).is_ok();
                }
            }
        }
        if news.send(News::Offline).is_err() {
            return;
        }
        let retry = Instant::now() + Duration::from_secs(4);
        while Instant::now() < retry {
            match out.recv_timeout(Duration::from_millis(200)) {
                // What was said meanwhile is out of date by then.
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

struct Link {
    code: String,
    host: bool,
    out: Tx<String>,
    news: Receiver<News>,
    people: u32,
    online: bool,
    /// What the host sent last, or what a guest should be playing.
    song: Option<Shared>,
    sent: Instant,
    /// A guest waits until then for the effect of the last correction.
    hold: Instant,
    tries: u32,
}
#[derive(Default)]
pub(super) struct Jam {
    /// The menu opens once the STATE borrow ends.
    pub menu: bool,
    link: Option<Link>,
    /// The command being sent comes from the Jam, not from the user.
    applying: bool,
}
impl Jam {
    pub(super) fn guest(&self) -> bool {
        self.link.as_ref().is_some_and(|l| !l.host)
    }
    pub(super) fn active(&self) -> bool {
        self.link.is_some()
    }
    pub(super) fn heading(&self) -> Option<String> {
        self.link.as_ref().map(|l| {
            if l.online {
                format!("Jam · {} kişi", l.people)
            } else {
                "Jam · bağlanıyor…".into()
            }
        })
    }
    /// Playback commands that only the host of a Jam may give.
    pub(super) fn blocks(&self, cmd: &Command) -> bool {
        self.guest()
            && !self.applying
            && matches!(
                cmd,
                Command::Play(_)
                    | Command::PlayInList(..)
                    | Command::Next
                    | Command::Previous
                    | Command::Toggle
                    | Command::Pause
                    | Command::ResumeAt(_)
                    | Command::Seek(_)
            )
    }
}
#[derive(Debug, PartialEq)]
enum Fix {
    Play(String),
    Pause,
    Resume(u32),
    Seek(u32),
}
/// What a guest has to do to hear the same as the host.
fn fix(song: &Shared, player: Option<&Player>, position: u32) -> Option<Fix> {
    let target = song.now();
    let Some(p) = player.filter(|p| song.same(&p.item)) else {
        return song.playing.then(|| Fix::Play(song.uri.clone()));
    };
    // The next song is about to start anyway.
    if p.item.duration > 0 && target + 2000 >= p.item.duration {
        return None;
    }
    match (song.playing, p.playing) {
        (false, true) => Some(Fix::Pause),
        (true, false) => Some(Fix::Resume(target)),
        (true, true) if position.abs_diff(target) > DRIFT => Some(Fix::Seek(target)),
        _ => None,
    }
}

impl App {
    fn connect_jam(&mut self, code: String, host: bool) -> Result<()> {
        let server = server().ok_or_else(|| fail("Jam sunucusu bu sürümde henüz ayarlanmadı."))?;
        let mut url = format!("{server}/oda/{code}");
        if host {
            url.push_str("?ev=");
            for byte in random(16)? {
                url.push_str(&format!("{byte:02x}"));
            }
        }
        let (out, requests) = mpsc::channel();
        let (tx, news) = mpsc::channel();
        std::thread::spawn(move || {
            let ok = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
            network(url, requests, tx);
            if ok {
                unsafe { RoUninitialize() }
            }
        });
        let now = Instant::now();
        self.jam.link = Some(Link {
            code,
            host,
            out,
            news,
            people: 1,
            online: false,
            song: None,
            sent: now,
            hold: now,
            tries: 0,
        });
        Ok(())
    }
    /// Joins with a typed code. Returns false when the text is not one.
    pub(super) fn join_jam(&mut self, text: &str) -> bool {
        if !available() {
            return false;
        }
        let Some(code) = parse_code(text) else {
            if looks_like_code(text) {
                self.tell("Jam kodu eksik veya hatalı.");
                return true;
            }
            return false;
        };
        if self.jam.active() {
            self.tell("Önce bulunduğun Jam’den ayrıl.");
        } else if self.offline.active() {
            self.tell("Yerel dosya çalıyor. Önce İndirilenler’den Spotify’a dön.");
        } else if !self.connected && !self.solo.mode.paired() {
            self.tell("Jam’e katılmak için Spotify hesabını bağla veya Soloist’i eşleştir.");
        } else {
            match self.connect_jam(code, false) {
                Ok(()) => {
                    self.navigate(View::Home, 0);
                    self.tell("Jam’e katılıyorsun…");
                }
                Err(e) => self.tell(e.message()),
            }
        }
        true
    }
    fn start_jam(&mut self) {
        match new_code().and_then(|code| self.connect_jam(code, true)) {
            Ok(()) => self.copy_invite(),
            Err(e) => self.tell(e.message()),
        }
    }
    fn copy_invite(&mut self) {
        if let Some(link) = &self.jam.link {
            let code = shown(&link.code);
            let done = unsafe { copy(self.window, &code) };
            self.tell(if done {
                format!("Davet kodu kopyalandı: {code}")
            } else {
                format!("Davet kodun: {code}")
            });
        }
    }
    fn leave_jam(&mut self) {
        if let Some(link) = self.jam.link.take() {
            if link.host {
                let _ = link.out.send(r#"{"t":"bitir"}"#.into());
            }
            self.tell(if link.host {
                "Jam bitti."
            } else {
                "Jam’den ayrıldın."
            });
        }
    }
    /// A guest's song goes to the queue of the host.
    pub(super) fn add_to_jam(&mut self, uri: &str) {
        if let Some(link) = self.jam.link.as_ref().filter(|_| valid_track(uri)) {
            let _ = link.out.send(format!(r#"{{"t":"ekle","uri":"{uri}"}}"#));
            self.tell("Şarkı Jam sırasına gönderildi.");
        }
    }
    pub(super) fn jam_tick(&mut self, now: Instant) -> bool {
        let Some(link) = &mut self.jam.link else {
            return false;
        };
        let host = link.host;
        let mut dirty = false;
        let mut end = None;
        let mut songs = Vec::new();
        while let Ok(news) = link.news.try_recv() {
            dirty = true;
            if !matches!(news, News::Offline) {
                link.online = true;
            }
            match news {
                News::People(n) => link.people = n,
                News::Song(song) if !link.host => {
                    if link.song.as_ref().is_none_or(|old| old.uri != song.uri) {
                        link.tries = 0;
                        link.hold = now;
                    }
                    link.song = Some(song);
                }
                News::Song(_) => {}
                News::Add(uri) if link.host => songs.push(uri),
                News::Add(_) => {}
                News::Offline => {
                    link.online = false;
                    if host {
                        // The host tells the song again after reconnecting.
                        link.song = None;
                    }
                }
                News::Ended => end = Some("Jam’i başlatan kişi Jam’i bitirdi."),
                News::Unknown => end = Some("Bu kodla açık bir Jam yok."),
                News::Full => end = Some("Bu Jam dolu."),
            }
        }
        if let Some(message) = end {
            self.jam.link = None;
            self.tell(message);
            return true;
        }
        for uri in songs {
            self.enqueue(uri);
        }
        if host {
            self.share(now);
        } else {
            self.follow_host(now);
        }
        dirty
    }
    fn share(&mut self, now: Instant) {
        let song = self
            .player
            .as_ref()
            .filter(|p| !self.offline.active() && valid_track(&p.item.uri))
            .map(|p| Shared {
                uri: p.item.uri.clone(),
                title: p.item.title.clone(),
                artist: p.item.artist.clone(),
                position: p.progress(self.updated),
                playing: p.playing,
                since: now,
            });
        let link = self.jam.link.as_mut().filter(|l| l.online);
        let (Some(link), Some(song)) = (link, song) else {
            return;
        };
        let known = link.song.as_ref().is_some_and(|old| {
            old.uri == song.uri
                && old.playing == song.playing
                && old.now().abs_diff(song.position) < 1500
        });
        let quiet = now.duration_since(link.sent);
        if (known && quiet < Duration::from_secs(20)) || quiet < Duration::from_millis(400) {
            return;
        }
        if let Ok(message) = song.message() {
            let _ = link.out.send(message);
            link.sent = now;
            link.song = Some(song);
        }
    }
    fn follow_host(&mut self, now: Instant) {
        let position = self.player.as_ref().map_or(0, |p| p.progress(self.updated));
        // The Web API reports changes later than Soloist.
        let wait = Duration::from_secs(if self.solo.enabled() { 4 } else { 11 });
        let Some(link) = self.jam.link.as_mut().filter(|l| now >= l.hold) else {
            return;
        };
        let Some(todo) = link
            .song
            .as_ref()
            .and_then(|song| fix(song, self.player.as_ref(), position))
        else {
            return;
        };
        link.hold = now + wait;
        let cmd = match todo {
            Fix::Play(uri) => {
                // Do not restart a song forever that is not available here.
                link.tries += 1;
                if link.tries > 3 {
                    if link.tries == 4 {
                        self.tell("Bu şarkı hesabında çalınamıyor. Sonraki şarkı bekleniyor.");
                    }
                    return;
                }
                Command::Play(uri)
            }
            Fix::Pause => Command::Pause,
            Fix::Resume(at) => Command::ResumeAt(at),
            Fix::Seek(at) => Command::Seek(at),
        };
        self.jam.applying = true;
        self.send(cmd);
        self.jam.applying = false;
    }
}

unsafe fn copy(window: HWND, text: &str) -> bool {
    const UNICODE: u32 = 13;
    let data = wide(text);
    if window.is_null() || OpenClipboard(window) == 0 {
        return false;
    }
    EmptyClipboard();
    let memory = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
    let target = if memory.is_null() {
        null_mut()
    } else {
        GlobalLock(memory).cast::<u16>()
    };
    let mut done = false;
    if !target.is_null() {
        std::ptr::copy_nonoverlapping(data.as_ptr(), target, data.len());
        GlobalUnlock(memory);
        // Windows owns the memory from here on.
        done = !SetClipboardData(UNICODE, memory).is_null();
    }
    if !done && !memory.is_null() {
        GlobalFree(memory);
    }
    CloseClipboard();
    done
}

/// The menu pumps window messages. Call without a STATE borrow.
pub(super) unsafe fn menu(window: HWND) {
    let role = STATE.with(|s| {
        s.borrow()
            .as_ref()
            .and_then(|(app, _)| app.jam.link.as_ref().map(|l| l.host))
    });
    let handle = CreatePopupMenu();
    if handle.is_null() {
        return;
    }
    let items: &[(usize, &str)] = match role {
        None => &[(START, "Jam başlat"), (JOIN, "Kodla katıl")],
        Some(true) => &[(COPY, "Davet kodunu kopyala"), (LEAVE, "Jam’i bitir")],
        Some(false) => &[(COPY, "Davet kodunu kopyala"), (LEAVE, "Jam’den ayrıl")],
    };
    for (id, label) in items {
        AppendMenuW(handle, MF_STRING, *id, wide(label).as_ptr());
    }
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    let selected = TrackPopupMenu(
        handle,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        window,
        null(),
    ) as usize;
    DestroyMenu(handle);
    STATE.with(|s| {
        if let Some((app, _)) = s.borrow_mut().as_mut() {
            match selected {
                START => app.start_jam(),
                COPY => app.copy_invite(),
                LEAVE => app.leave_jam(),
                JOIN => {
                    app.navigate(View::Search(String::new(), Kind::All), 0);
                    app.tell("Jam kodunu arama kutusuna yapıştır ve Enter’a bas.");
                    app.sync_edit(window_scale(window, false).logical(size(window).0));
                }
                _ => {}
            }
        }
    });
    InvalidateRect(window, null(), 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn shared(position: u32, playing: bool) -> Shared {
        Shared {
            uri: "spotify:track:abc".into(),
            title: "Kıyı \"1\"".into(),
            artist: "Ada".into(),
            position,
            playing,
            since: Instant::now(),
        }
    }
    fn player(uri: &str, position: u32, playing: bool) -> Player {
        Player {
            item: Item {
                title: "Başka".into(),
                uri: uri.into(),
                duration: 200_000,
                ..Default::default()
            },
            position,
            playing,
            ..Default::default()
        }
    }
    fn joined(host: bool) -> (App, Tx<News>, Receiver<String>, Receiver<Command>) {
        let mut app = App::new(null_mut(), null_mut());
        let (web, commands) = mpsc::sync_channel(8);
        app.web = web;
        app.connected = true;
        let (out, sent) = mpsc::channel();
        let (tx, news) = mpsc::channel();
        let now = Instant::now();
        app.jam.link = Some(Link {
            code: "ABCDEFGHJKLM".replace('L', "N"),
            host,
            out,
            news,
            people: 1,
            online: true,
            song: None,
            sent: now - Duration::from_secs(1),
            hold: now,
            tries: 0,
        });
        (app, tx, sent, commands)
    }
    #[test]
    fn codes() {
        let code = new_code().unwrap();
        assert_ne!(code, new_code().unwrap());
        assert_eq!(parse_code(&shown(&code)), Some(code.clone()));
        assert_eq!(
            parse_code(&format!(" {}\n", shown(&code).to_lowercase())),
            Some(code)
        );
        for text in [
            "jam",
            "JAM-ABCD",
            "JAM-ABCD-EFGH-JKL0",
            "ABCD-EFGH-JKMN",
            "çay",
        ] {
            assert_eq!(parse_code(text), None, "{text}");
        }
        assert!(looks_like_code("jam-ab") && !looks_like_code("jamiroquai"));
        assert!(!looks_like_code("şşş"));
    }
    #[test]
    fn messages() {
        let text = shared(5000, false).message().unwrap();
        let Some(News::Song(song)) = read(&text) else {
            panic!("{text}")
        };
        assert_eq!((song.title.as_str(), song.position), ("Kıyı \"1\"", 5000));
        let late =
            r#"{"t":"durum","uri":"spotify:track:abc","konum":1000,"caliyor":true,"yas":700}"#;
        assert!(matches!(read(late), Some(News::Song(s)) if s.position == 1700));
        assert_eq!(read(r#"{"t":"kisi","sayi":3}"#), Some(News::People(3)));
        for bad in [
            "x",
            "{}",
            r#"{"t":"pong"}"#,
            r#"{"t":"ekle","uri":"spotify:track:a\"b"}"#,
            r#"{"t":"durum","uri":"spotify:playlist:abc"}"#,
        ] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }
    #[test]
    fn guests_are_corrected_only_when_needed() {
        let own = "spotify:track:abc";
        let check = |song: &Shared, p: Option<Player>| {
            let at = p.as_ref().map_or(0, |p| p.position);
            fix(song, p.as_ref(), at)
        };
        let song = shared(60_000, true);
        assert_eq!(check(&song, None), Some(Fix::Play(own.into())));
        let other = player("spotify:track:x", 0, true);
        assert_eq!(
            check(&song, Some(other.clone())),
            Some(Fix::Play(own.into()))
        );
        assert_eq!(check(&song, Some(player(own, 61_000, true))), None);
        assert!(matches!(
            check(&song, Some(player(own, 50_000, true))),
            Some(Fix::Seek(at)) if at >= 60_000
        ));
        assert!(matches!(
            check(&song, Some(player(own, 60_000, false))),
            Some(Fix::Resume(_))
        ));
        let paused = shared(60_000, false);
        assert_eq!(check(&paused, Some(player(own, 1, true))), Some(Fix::Pause));
        assert_eq!(check(&paused, Some(other)), None);
        assert_eq!(
            check(&shared(199_000, true), Some(player(own, 1, true))),
            None
        );
        let mut renamed = player("spotify:track:yerel", 60_000, true);
        renamed.item.title = song.title.clone();
        renamed.item.artist = song.artist.clone();
        assert_eq!(check(&song, Some(renamed)), None);
    }
    #[test]
    fn a_guest_follows_and_cannot_change_the_music() {
        let (mut app, tx, sent, commands) = joined(false);
        tx.send(News::Song(shared(1000, true))).unwrap();
        tx.send(News::People(2)).unwrap();
        assert!(app.jam_tick(Instant::now()));
        assert!(matches!(commands.try_recv(), Ok(Command::Play(uri)) if uri.ends_with("abc")));
        assert_eq!(app.jam.heading().unwrap(), "Jam · 2 kişi");
        // Waits for the effect before trying again.
        app.jam_tick(Instant::now());
        assert!(!app.send(Command::Next) && commands.try_recv().is_err());
        app.enqueue("spotify:track:xyz".into());
        assert_eq!(
            sent.try_recv().unwrap(),
            r#"{"t":"ekle","uri":"spotify:track:xyz"}"#
        );
        for _ in 0..6 {
            app.jam.link.as_mut().unwrap().hold = Instant::now();
            app.jam_tick(Instant::now());
        }
        assert_eq!(commands.try_iter().count(), 2);
        tx.send(News::Ended).unwrap();
        app.jam_tick(Instant::now());
        assert!(!app.jam.active() && app.send(Command::Next));
    }
    #[test]
    fn the_host_shares_changes_and_accepts_songs() {
        let (mut app, tx, sent, commands) = joined(true);
        app.player = Some(player("spotify:track:abc", 1000, true));
        app.updated = Instant::now();
        app.jam_tick(Instant::now());
        assert!(sent.try_recv().unwrap().contains("spotify:track:abc"));
        app.jam_tick(Instant::now());
        assert!(sent.try_recv().is_err());
        app.player.as_mut().unwrap().playing = false;
        app.jam_tick(Instant::now() + Duration::from_secs(1));
        assert!(sent.try_recv().unwrap().contains(r#""caliyor":false"#));
        tx.send(News::Add("spotify:track:xyz".into())).unwrap();
        app.jam_tick(Instant::now());
        assert!(matches!(commands.try_recv(), Ok(Command::Enqueue(_))));
        app.leave_jam();
        assert_eq!(sent.try_recv().unwrap(), r#"{"t":"bitir"}"#);
    }
    #[test]
    #[ignore = "Requires a running Jam server in SPOTIRUST_JAM_SERVER"]
    fn two_apps_meet_on_a_server() {
        let app = || {
            let mut app = App::new(null_mut(), null_mut());
            let (web, commands) = mpsc::sync_channel(8);
            app.web = web;
            app.connected = true;
            (app, commands)
        };
        let ((mut host, queued), (mut guest, played)) = (app(), app());
        host.player = Some(player("spotify:track:abc", 30_000, true));
        host.updated = Instant::now();
        host.start_jam();
        let code = shown(&host.jam.link.as_ref().unwrap().code);
        let run = |host: &mut App, guest: &mut App| {
            for _ in 0..25 {
                host.jam_tick(Instant::now());
                guest.jam_tick(Instant::now());
                std::thread::sleep(Duration::from_millis(100));
            }
        };
        run(&mut host, &mut guest);
        assert!(guest.join_jam(&code));
        run(&mut host, &mut guest);
        assert!(matches!(played.try_recv(), Ok(Command::Play(uri)) if uri == "spotify:track:abc"));
        assert_eq!(host.jam.heading().unwrap(), "Jam · 2 kişi");
        let heard = guest
            .jam
            .link
            .as_ref()
            .unwrap()
            .song
            .as_ref()
            .unwrap()
            .now();
        let real = host.player.as_ref().unwrap().progress(host.updated);
        assert!(heard.abs_diff(real) < 1000, "{heard} {real}");
        guest.enqueue("spotify:track:xyz".into());
        run(&mut host, &mut guest);
        assert!(queued.try_iter().any(|c| matches!(c, Command::Enqueue(_))));
        host.leave_jam();
        run(&mut host, &mut guest);
        assert!(!guest.jam.active());
    }
}
