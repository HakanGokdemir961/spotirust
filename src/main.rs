#![windows_subsystem = "windows"]
mod api;
mod auth;
mod draw;
mod engine;
mod install;
mod local;
mod protocol;
mod soloist;
mod spectrum;
mod theme;
mod ui;
mod vault;

use std::{
    ptr::null,
    ptr::null_mut,
    sync::{atomic::AtomicBool, mpsc, Arc},
    time::Instant,
};
use windows::{
    core::{Error, HRESULT},
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};
use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

type Result<T> = windows::core::Result<T>;
fn fail(message: &str) -> Error {
    Error::new(HRESULT(0x80004005u32 as i32), message)
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn open(url: &str) -> Result<()> {
    if ![
        "https://accounts.spotify.com/",
        "https://developer.spotify.com/",
        "https://open.spotify.com/",
        "https://genius.com/search?q=",
        "spotify:",
    ]
    .iter()
    .any(|base| url.starts_with(base))
    {
        return Err(fail("Bağlantı geçersiz."));
    }
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            null(),
            wide(url).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if result as usize <= 32 {
        Err(fail("Bağlantı açılamadı. Spotify kurulumunu kontrol et."))
    } else {
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Item {
    album_id: String,
    artists: Vec<(String, String)>,
    title: String,
    artist: String,
    album: String,
    duration: u32,
    uri: String,
    art: String,
    /// Listed by Spotify but not playable any more.
    unavailable: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Repeat {
    #[default]
    Off,
    Context,
    Track,
}
impl Repeat {
    fn parse(value: &str) -> Self {
        match value {
            "context" => Self::Context,
            "track" => Self::Track,
            _ => Self::Off,
        }
    }
    fn next(self) -> Self {
        match self {
            Self::Off => Self::Context,
            Self::Context => Self::Track,
            Self::Track => Self::Off,
        }
    }
}
#[derive(Clone, Debug, Default)]
struct Player {
    context: String,
    context_name: String,
    shuffle: bool,
    repeat: Repeat,
    item: Item,
    playing: bool,
    position: u32,
    volume: Option<u32>,
    device: String,
    cover: Option<Arc<[u8]>>,
}
impl Player {
    fn progress(&self, since: Instant) -> u32 {
        let delta = if self.playing {
            since.elapsed().as_millis() as u32
        } else {
            0
        };
        self.position.saturating_add(delta).min(self.item.duration)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    All,
    Track,
    Artist,
    Album,
    Playlist,
}
impl Kind {
    fn key(self) -> &'static str {
        match self {
            Self::All => "track,artist,album,playlist",
            Self::Track => "track",
            Self::Artist => "artist",
            Self::Album => "album",
            Self::Playlist => "playlist",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum View {
    Discover,
    Artist(Item),
    Album(Item),
    Home,
    Search(String, Kind),
    Liked,
    Lists,
    Playlist(Item),
    Account,
    Settings,
    Editor(Option<String>),
    Downloads,
    Soloist,
    Lyrics,
}
#[derive(Clone, Debug)]
struct Page {
    items: Vec<Item>,
    more: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct SaveTrack {
    uri: String,
    playlist: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
enum Command {
    DeleteList(String),
    AddTo(String, Item),
    ReadPlaylist(String),
    WritePlaylist(PlaylistDraft),
    Enqueue(String),
    Queue,
    Renew(Option<SaveTrack>),
    Save(SaveTrack),
    RemoveTrack {
        playlist: String,
        uri: String,
    },
    Poll,
    Toggle,
    Pause,
    ResumeAt(u32),
    Next,
    Previous,
    Seek(u32),
    Volume(u32),
    Shuffle(bool),
    Repeat(Repeat),
    PlayInList(String, String),
    Play(String),
    Browse(View, u32),
    Remember(String),
    PlaylistInfo(String),
    TrackInfo(String),
    ArtistInfo(String, String),
    /// Genres of the artist with this id.
    Genres(String),
    /// Songs for a search text, for suggestions.
    Similar(String, u32),
    Recent,
    Restore,
    Login(String),
    Logout,
}
#[derive(Clone, Debug, Default, PartialEq)]
struct PlaylistDraft {
    id: Option<String>,
    title: String,
    description: String,
    cover: Option<Arc<[u8]>>,
}
enum Reply {
    PlaylistRead(PlaylistDraft, String),
    PlaylistWritten(Item, bool),
    Queued,
    Queue(Vec<Item>),
    AccessDenied { registration: bool },
    NeedPermission,
    Renewed,
    Added(Option<String>),
    Deleted(String),
    Removed,
    Player(Option<Player>),
    Page(Page),
    Connected(String, Vec<String>, bool, String),
    Recent(Vec<String>, Vec<Item>, Option<String>),
    PlaylistInfo(Option<Item>),
    TrackInfo(Item),
    ArtistInfo(Option<Item>),
    Genres(Vec<String>),
    Stored,
    NoAccount,
    Offline(String),
    Expired(String),
    Disconnected,
    Refresh,
}
type Answer = (bool, Command, Result<Reply>, bool);
type Sender = mpsc::SyncSender<Command>;

fn worker(remote: bool, tx: mpsc::Sender<Answer>, cancel: Arc<AtomicBool>) -> Sender {
    let (send, rx) = mpsc::sync_channel::<Command>(8);
    std::thread::spawn(move || {
        // WinRT async operations are joined only on worker threads, never on the UI thread.
        let initialized = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        {
            let mut local = local::Local::default();
            let mut web = api::Web::default();
            for command in rx {
                let result = if remote {
                    web.handle(&command, &cancel)
                } else {
                    local.handle(&command)
                };
                if tx.send((remote, command, result, web.saved)).is_err() {
                    break;
                }
            }
        }
        if initialized {
            unsafe { RoUninitialize() }
        }
    });
    send
}
fn main() {
    if std::env::args_os().nth(1).is_some_and(|a| a == ui::UPDATE) {
        std::process::exit(ui::update_in_place());
    }
    let mut args = std::env::args().skip(1);
    let updated = args.next().is_some_and(|a| a == ui::UPDATED);
    if updated {
        ui::wait_for_exit(args.next().and_then(|id| id.parse().ok()));
    }
    ui::run(updated)
}
