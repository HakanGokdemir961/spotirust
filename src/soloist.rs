//! Dedicated worker for the optional local playback engine.
//! Never route a failed Soloist command to another Spotify device.
use crate::{
    api::Web,
    engine::{Engine, Settings},
    protocol::{self, Socket, Update},
    *,
};
use std::sync::mpsc::{Receiver as Rx, RecvTimeoutError, Sender as Tx};
use std::{path::PathBuf, time::Duration};

pub const DOWNLOAD: &str =
    "https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates";
pub const KEY_PAGE: &str = "https://developer.spotify.com/dashboard/soloist";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Off,
    Starting,
    Pairing,
    Ready,
    Active,
    Failed,
}
impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Soloist kurulumu",
            Self::Starting => "Başlatılıyor…",
            Self::Pairing => "Eşleştirme bekleniyor",
            Self::Ready => "Çalmaya hazır",
            Self::Active => "Bu bilgisayarda etkin",
            Self::Failed => "Bağlantı kesildi",
        }
    }
    pub fn paired(self) -> bool {
        matches!(self, Self::Ready | Self::Active)
    }
}
pub enum Request {
    Restore,
    Setup(PathBuf, String, Option<String>),
    Disable,
    Activate,
    Control(Command),
}
pub enum Event {
    Queued,
    QueueRejected,
    QueueUnavailable,
    Queue(Vec<Item>, usize, Vec<String>),
    Mode(Mode),
    Saved(bool),
    Player(Option<Box<Player>>),
    Cover(String, Arc<[u8]>),
    Notice(String),
}
pub struct Port {
    pub mode: Mode,
    pub saved: bool,
    pub path: Option<PathBuf>,
    pub problem: String,
    pub tx: mpsc::SyncSender<Request>,
    pub rx: Rx<Event>,
}
impl Port {
    pub fn new() -> Self {
        let (tx, requests) = mpsc::sync_channel(16);
        let (events, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let ok = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
            run(requests, events);
            if ok {
                unsafe { RoUninitialize() }
            }
        });
        if !cfg!(test) {
            let _ = tx.send(Request::Restore);
        }
        Self {
            tx,
            rx,
            mode: Mode::Off,
            saved: false,
            path: None,
            problem: String::new(),
        }
    }
    pub fn enabled(&self) -> bool {
        self.mode != Mode::Off
    }
}

struct Session {
    engine: Engine,
    socket: Option<Socket>,
    opened: Instant,
    heartbeat: Instant,
    last_event: Instant,
    mode: Mode,
    playing: bool,
    refresh: Option<Instant>,
    art: String,
    images: mpsc::SyncSender<String>,
}
fn image_worker(events: Tx<Event>) -> mpsc::SyncSender<String> {
    let (tx, rx) = mpsc::sync_channel::<String>(2);
    std::thread::spawn(move || {
        let ok = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        {
            let mut web = Web::default();
            while let Ok(mut url) = rx.recv() {
                for newer in rx.try_iter() {
                    url = newer
                }
                if let Ok(bytes) = web.image(&url) {
                    if events.send(Event::Cover(url, bytes)).is_err() {
                        break;
                    }
                }
            }
        }
        if ok {
            unsafe { RoUninitialize() }
        }
    });
    tx
}
fn report(err: windows::core::Error) -> String {
    if err.code().0 == 0x80004005u32 as i32 {
        err.message()
    } else {
        "Soloist bağlantısı kurulamadı. Yeniden dene.".into()
    }
}
fn run(rx: Rx<Request>, tx: Tx<Event>) {
    let mut current: Option<Session> = None;
    loop {
        let delay = if current.is_some() {
            Duration::from_millis(175)
        } else {
            Duration::from_secs(60)
        };
        let result = match rx.recv_timeout(delay) {
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => Ok(()),
            Ok(Request::Disable) => {
                current = None;
                Settings::forget().map(|_| {
                    let _ = tx.send(Event::Saved(false));
                    let _ = tx.send(Event::Mode(Mode::Off));
                })
            }
            Ok(Request::Activate) => {
                if let Some(session) = current.as_mut() {
                    if let Some(socket) = session.socket.as_ref() {
                        if let Err(e) = socket.send(protocol::ACTIVATE) {
                            let _ = tx.send(Event::Notice(report(e)));
                        }
                        session.refresh = Some(Instant::now() + Duration::from_millis(350));
                    }
                }
                Ok(())
            }
            Ok(Request::Control(cmd)) => {
                if let Some(session) = current.as_mut() {
                    if let Err(e) = session.control(cmd) {
                        let _ = tx.send(Event::Notice(report(e)));
                    }
                }
                Ok(())
            }
            Ok(request) => {
                current = None;
                start(request, &tx).map(|session| current = session)
            }
        };
        let result = result.and_then(|_| {
            if let Some(session) = current.as_mut() {
                session.tick(&tx)
            } else {
                Ok(())
            }
        });
        if let Err(e) = result {
            current = None;
            let _ = tx.send(Event::Mode(Mode::Failed));
            let _ = tx.send(Event::Notice(report(e)));
        }
    }
}

fn start(req: Request, tx: &Tx<Event>) -> Result<Option<Session>> {
    let (settings, save) = match req {
        Request::Restore => match Settings::read() {
            Ok(Some(s)) => {
                let _ = tx.send(Event::Saved(true));
                (s, false)
            }
            Ok(None) => {
                let _ = tx.send(Event::Mode(Mode::Off));
                return Ok(None);
            }
            Err(err) => {
                let _ = tx.send(Event::Notice(report(err)));
                let _ = tx.send(Event::Mode(Mode::Off));
                return Ok(None);
            }
        },
        Request::Setup(p, key, expected) => {
            let settings = Settings::new(p, key)?;
            if expected.is_some_and(|digest| digest != settings.digest) {
                return Err(fail("İndirilen Soloist dosyası değişti. Tekrar indir."));
            }
            (settings, true)
        }
        _ => unreachable!(),
    };
    let _ = tx.send(Event::Mode(Mode::Starting));
    let engine = Engine::start(&settings)?;
    if save {
        settings.save()?;
        let _ = tx.send(Event::Saved(true));
    }
    let now = Instant::now();
    Ok(Some(Session {
        engine,
        socket: None,
        opened: now,
        heartbeat: now,
        last_event: now,
        mode: Mode::Starting,
        playing: false,
        refresh: None,
        art: String::new(),
        images: image_worker(tx.clone()),
    }))
}
impl Session {
    fn change(&mut self, mode: Mode, tx: &Tx<Event>) {
        if self.mode != mode {
            self.mode = mode;
            let _ = tx.send(Event::Mode(mode));
        }
    }
    fn control(&mut self, cmd: Command) -> Result<()> {
        let socket = self
            .socket
            .as_ref()
            .ok_or_else(|| fail("Soloist başlatılıyor."))?;
        if !self.mode.paired() {
            return Err(fail("Telefondan Spotirust cihazını seç."));
        }
        if self.mode == Mode::Ready
            && matches!(
                cmd,
                Command::Play(_) | Command::Toggle | Command::ResumeAt(_)
            )
        {
            socket.send(protocol::ACTIVATE)?;
        }
        if let Command::ResumeAt(ms) = cmd {
            socket.send(&protocol::command(&Command::Seek(ms), self.playing)?)?;
        }
        if let Command::Repeat(mode) = cmd {
            for data in protocol::repeat_commands(mode) {
                socket.send(&data)?;
            }
        } else {
            socket.send(&protocol::command(&cmd, self.playing)?)?;
        }
        if !matches!(cmd, Command::Queue) {
            self.refresh = Some(Instant::now() + Duration::from_millis(350));
        }
        Ok(())
    }
    fn tick(&mut self, tx: &Tx<Event>) -> Result<()> {
        self.engine.check()?;
        let now = Instant::now();
        if self.socket.is_none() {
            if self.opened.elapsed() > Duration::from_secs(22) {
                return Err(fail(
                    "Soloist yerel bağlantısı açılamadı. Windows x64 paketini kontrol et.",
                ));
            }
            let Some(url) = self.engine.endpoint() else {
                return Ok(());
            };
            let Ok(socket) = Socket::connect(&url) else {
                return Ok(());
            };
            self.socket = Some(socket);
            self.last_event = now;
            self.heartbeat = now;
        }
        while let Ok(line) = self.socket.as_ref().unwrap().events.try_recv() {
            let Ok(update) = protocol::parse(&line) else {
                continue;
            };
            self.last_event = now;
            match update {
                Update::Queued => {
                    let _ = tx.send(Event::Queued);
                }
                Update::QueueRejected => {
                    let _ = tx.send(Event::QueueRejected);
                }
                Update::QueueUnavailable => {
                    let _ = tx.send(Event::QueueUnavailable);
                }
                Update::Queue(items, own, queued) => {
                    let _ = tx.send(Event::Queue(items, own, queued));
                }
                Update::Auth(false, _) => {
                    self.change(Mode::Pairing, tx);
                    self.playing = false;
                    self.refresh = None;
                    self.art.clear();
                }
                Update::Auth(true, active) => {
                    let fresh = !self.mode.paired();
                    self.change(if active { Mode::Active } else { Mode::Ready }, tx);
                    if fresh {
                        self.refresh = Some(now)
                    }
                }
                Update::Playback(player, active) => {
                    let mut player = player.map(|p| *p);
                    self.change(if active { Mode::Active } else { Mode::Ready }, tx);
                    if !active {
                        player = None
                    }
                    self.playing = player.as_ref().is_some_and(|p| p.playing);
                    let url = player.as_ref().map(|p| p.item.art.as_str()).unwrap_or("");
                    if url != self.art
                        && (url.is_empty() || self.images.try_send(url.to_owned()).is_ok())
                    {
                        self.art = url.to_owned()
                    }
                    let _ = tx.send(Event::Player(player.map(Box::new)));
                }
                Update::Changed => {
                    if self.mode.paired() {
                        self.refresh.get_or_insert(now + Duration::from_millis(100));
                    }
                }
                Update::Rejected => {
                    let _ = tx.send(Event::Notice(
                        "Soloist komutu reddetti. Cihaz eşleştirmesini kontrol et.".into(),
                    ));
                }
                Update::Ignore => {}
            }
        }
        let reconnect = self.last_event.elapsed() > Duration::from_secs(28);
        let socket = self.socket.as_ref().unwrap();
        let ping = self.heartbeat.elapsed() > Duration::from_secs(12);
        let refresh = self.refresh.is_some_and(|at| at <= now);
        if ping {
            self.heartbeat = now;
        }
        if refresh {
            self.refresh = None
        }
        if reconnect
            || (ping && socket.send(protocol::AUTH).is_err())
            || ((refresh || ping) && self.mode.paired() && socket.send(protocol::STATE).is_err())
        {
            self.socket = None;
            self.opened = now;
            self.change(Mode::Starting, tx);
        }
        Ok(())
    }
}
