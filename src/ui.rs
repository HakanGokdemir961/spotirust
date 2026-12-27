use crate::{api::LIMIT, auth, draw::*, *};
use std::{cell::RefCell, sync::atomic::Ordering, time::Duration};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{
        Dwm::*,
        Gdi::*,
        GdiPlus::{GdiplusShutdown, GdiplusStartup, GdiplusStartupInput},
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

mod editor;
mod follow;
mod jam;
mod jog;
mod keyboard;
mod layout;
mod lyrics;
mod offline;
mod queue;
mod radio;
mod scroll;
mod seek;
mod similar;
mod system;
pub(crate) use system::{update_in_place, wait_for_exit, UPDATE, UPDATED};
mod volume;
use crate::theme::{MiniTheme, Theme};
use soloist::{Event, Mode, Port, Request};
use windows_sys::Win32::UI::Controls::{EM_SETLIMITTEXT, EM_SETPASSWORDCHAR, EM_SETSEL};
#[derive(Clone, Copy, Debug, PartialEq)]
enum SettingsTab {
    System,
    MiniThemes,
    MainThemes,
}
#[derive(Clone, Debug)]
enum Action {
    MainTheme(MiniTheme),
    /// Uses the theme chosen on the open tab for both players.
    MatchThemes,
    PickFile(bool),
    Edit(Option<String>),
    Folder,
    StopLocal,
    Delete(Item),
    Startup,
    AutoUpdate,
    Update,
    ToggleQueue,
    QueuePanel,
    Lyrics,
    RetryLyrics,
    Jam,
    SongLink(Option<usize>),
    Filter(Kind),
    Back,
    AddTrack,
    PickColor(usize),
    MiniTheme(MiniTheme),
    SettingsTab(SettingsTab),
    ResetColors,
    Go(View),
    Send(Command),
    Open(String),
    Submit,
    ClientSetup,
    InstallSoloist,
    SelectSoloist,
    DisableSoloist,
    RetrySoloist,
    Mini,
    Cancel,
    Seek,
    Jog,
    Volume,
    Transparency,
    Grid(bool),
    Compact,
    Fold,
    RefreshShelf,
    ToggleHistory,
    AddSimilar(Item),
    MoreSimilar,
    ShufflePlaylist(String),
    Item(Item),
}
#[derive(Default)]
struct PlaylistCovers {
    profile_url: String,
    images: std::collections::HashMap<String, Arc<[u8]>>,
    pending: Option<mpsc::Receiver<(String, Arc<[u8]>)>>,
    requests: Option<mpsc::Sender<String>>,
    queued: std::collections::HashSet<String>,
}
impl PlaylistCovers {
    fn profile(&self) -> Option<&Arc<[u8]>> {
        self.images.get(&self.profile_url)
    }
    fn load_profile(&mut self, url: String) {
        if self.profile_url != url {
            self.images.remove(&self.profile_url);
            self.queued.remove(&self.profile_url);
            self.request(&url);
            self.profile_url = url;
        }
    }
    fn load(&mut self, items: &[Item], first: bool) {
        if first {
            self.images
                .retain(|url, _| url == &self.profile_url || items.iter().any(|i| &i.art == url));
        }
        for item in items {
            self.request(&item.art);
        }
    }
    /// Forgets old covers, but never those that are about to be shown.
    fn trim(&mut self, keep: &[Item]) {
        if self.queued.len() > 300 {
            let wanted = |url: &String| keep.iter().any(|i| &i.art == url);
            self.images.retain(|url, _| wanted(url));
            self.queued.retain(wanted);
        }
    }
    fn request(&mut self, url: &str) {
        if url.is_empty() || self.images.contains_key(url) || !self.queued.insert(url.into()) {
            return;
        }
        if self.requests.is_none() {
            self.start();
        }
        if let Some(tx) = &self.requests {
            let _ = tx.send(url.into());
        }
    }
    fn start(&mut self) {
        let (requests, urls) = mpsc::channel::<String>();
        self.requests = Some(requests);
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
                return;
            }
            {
                let mut web = api::Web::default();
                for url in urls {
                    if let Ok(data) = web.image(&url) {
                        if tx.send((url, data)).is_err() {
                            break;
                        }
                    }
                }
            }
            unsafe { RoUninitialize() }
        });
    }
}
#[derive(Default)]
struct Shelf {
    recent: Vec<String>,
    requested: std::collections::HashSet<String>,
    info_pending: bool,
    live: Option<String>,
    last_played: Option<String>,
    /// The library: what Spotify lists as the user's own and saved playlists.
    lists: Vec<Item>,
    /// Details of recently played lists that are not (yet) in the library.
    heard: Vec<Item>,
    offset: u32,
    loading: bool,
    more: bool,
    failed: bool,
    scroll: scroll::Scroll,
    capacity: f32,
    folded: bool,
    compact: bool,
}
impl Shelf {
    fn prioritize(&mut self) {
        self.lists.sort_by_key(|item| {
            self.recent
                .iter()
                .position(|id| *id == item.uri)
                .unwrap_or(8)
        });
        self.heard.retain(|v| self.recent.contains(&v.uri));
        self.requested.retain(|id| self.recent.contains(id));
    }
    fn find(&self, id: &str) -> Option<&Item> {
        self.lists.iter().chain(&self.heard).find(|v| v.uri == id)
    }
    fn recent_lists(&self) -> Vec<Item> {
        self.recent
            .iter()
            .filter_map(|id| self.find(id).cloned())
            .collect()
    }
    /// Before the first library page replaces the old one. Recent lists keep
    /// their name and cover even if they only come back on a later page.
    fn reset_library(&mut self) {
        let old = self.lists.drain(..);
        self.heard
            .extend(old.filter(|v| self.recent.contains(&v.uri)));
    }
    /// Details of one list, which do not say whether it is in the library.
    fn add_info(&mut self, item: Item) {
        if self.lists.iter().any(|v| v.uri == item.uri) {
            self.add_lists(&[item]);
        } else {
            self.heard.retain(|v| v.uri != item.uri);
            self.heard.push(item);
        }
    }
    fn merge_history(&mut self, ids: Vec<String>) {
        for id in ids {
            if self.recent.len() >= 8 {
                break;
            }
            if !self.recent.contains(&id) {
                self.recent.push(id);
            }
        }
        self.prioritize();
    }
    fn add_lists(&mut self, items: &[Item]) {
        for item in items {
            self.heard.retain(|v| v.uri != item.uri);
            if let Some(existing) = self.lists.iter_mut().find(|v| v.uri == item.uri) {
                existing.clone_from(item);
            } else {
                self.lists.push(item.clone());
            }
        }
        if !self.recent.is_empty() {
            self.prioritize();
        }
    }
}
struct PlaylistStart {
    id: String,
    track: Option<String>,
    ordered: bool,
    previous: Option<String>,
    expires: Instant,
}

struct App {
    queue: queue::Queue,
    back: Vec<View>,
    /// When to search for what is being typed.
    suggest: Option<Instant>,
    home_rows: usize,
    solo: Port,
    download: Option<mpsc::Receiver<install::Event>>,
    download_status: String,
    installed_digest: Option<String>,
    local: Sender,
    web: Sender,
    inbox: mpsc::Receiver<Answer>,
    cancel: Arc<AtomicBool>,
    connected: bool,
    restoring: bool,
    retry_at: Option<Instant>,
    profile: String,
    access_denied: Option<bool>,
    saved: bool,
    login: bool,
    poll_pending: bool,
    next_poll: Instant,
    updated: Instant,
    last_draw: u32,
    player: Option<Player>,
    media_keys: keyboard::MediaKeys,
    volume: volume::Slider,
    transparency: u32,
    transparency_drag: Option<Rect>,
    jog: jog::Jog,
    seek: seek::Seek,
    history: Vec<Item>,
    show_tracks: bool,
    track_origin: Option<PlaylistStart>,
    removing: Option<(String, String)>,
    playlist_next: u32,
    pending_link: Option<(String, Option<usize>)>,
    adding: bool,
    last_added: Option<SaveTrack>,
    track_covers: PlaylistCovers,
    artist_profiles: std::collections::HashMap<(String, String), Option<Item>>,
    similar: similar::Similar,
    follow: follow::Follow,
    leftover: follow::Leftover,
    lyrics: lyrics::Lyrics,
    artist_pending: bool,
    artist_retry: std::collections::HashMap<(String, String), Instant>,
    view: View,
    items: Vec<Item>,
    covers: PlaylistCovers,
    shelf: Shelf,
    pending_shuffle: Option<(String, Instant)>,
    grid: bool,
    columns: usize,
    more: bool,
    offset: u32,
    scroll: scroll::Scroll,
    /// Rows that fit on the screen.
    capacity: f32,
    /// Area and offset of the list being drawn, for its click targets.
    clip: Option<(Rect, i32)>,
    loading: bool,
    notice: Option<(String, Instant)>,
    mini: bool,
    radio_start: Instant,
    meter: spectrum::Meter,
    normal: RECT,
    targets: Vec<(Rect, Action)>,
    mouse: (i32, i32),
    window: HWND,
    edit: HWND,
    edit_view: Option<View>,
    edit_rect: Option<Rect>,
    client_id: String,
    client_setup: bool,
    theme: Theme,
    pending_context: Option<(Command, Instant)>,
    menu_track: Option<(String, POINT)>,
    confirm: Option<Item>,
    system: system::Settings,
    settings_tab: SettingsTab,
    editor: editor::Editor,
    offline: offline::Library,
    pick_file: Option<bool>,
    jam: jam::Jam,
    picker: Option<usize>,
}
impl App {
    fn new(window: HWND, edit: HWND) -> Self {
        let (tx, inbox) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let now = Instant::now();
        Self {
            solo: Port::new(),
            download: None,
            download_status: String::new(),
            installed_digest: None,
            local: worker(false, tx.clone(), cancel.clone()),
            web: worker(true, tx, cancel.clone()),
            inbox,
            cancel,
            connected: false,
            restoring: false,
            retry_at: None,
            profile: String::new(),
            access_denied: None,
            saved: false,
            login: false,
            poll_pending: false,
            next_poll: now,
            updated: now,
            last_draw: 0,
            player: None,
            media_keys: Default::default(),
            volume: Default::default(),
            transparency: 0,
            transparency_drag: None,
            jog: Default::default(),
            seek: Default::default(),
            history: vec![],
            show_tracks: false,
            track_origin: None,
            removing: None,
            playlist_next: 0,
            pending_link: None,
            adding: false,
            last_added: None,
            track_covers: Default::default(),
            queue: Default::default(),
            artist_profiles: Default::default(),
            similar: Default::default(),
            follow: Default::default(),
            leftover: follow::Leftover::load(),
            lyrics: Default::default(),
            artist_pending: false,
            artist_retry: Default::default(),
            view: View::Discover,
            back: Vec::new(),
            suggest: None,
            home_rows: 0,
            items: vec![],
            covers: PlaylistCovers::default(),
            shelf: Default::default(),
            pending_shuffle: None,
            grid: false,
            columns: 1,
            more: false,
            offset: 0,
            scroll: Default::default(),
            capacity: 0.,
            clip: None,
            loading: false,
            notice: None,
            mini: false,
            radio_start: now,
            meter: Default::default(),
            normal: RECT::default(),
            targets: vec![],
            mouse: (-1, -1),
            window,
            edit,
            edit_view: None,
            edit_rect: None,
            client_id: crate::vault::configured_client(),
            client_setup: false,
            theme: Theme::load(),
            pending_context: None,
            menu_track: None,
            confirm: None,
            system: Default::default(),
            settings_tab: SettingsTab::MainThemes,
            editor: Default::default(),
            offline: Default::default(),
            pick_file: None,
            jam: Default::default(),
            picker: None,
        }
    }
    fn tell(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), Instant::now() + Duration::from_secs(5)));
    }
    fn send(&mut self, cmd: Command) -> bool {
        if self.jam.blocks(&cmd) {
            self.tell("Jam’de müziği başlatan kişi yönetiyor. Şarkı önermek için sıraya ekle.");
            return false;
        }
        if matches!(
            cmd,
            Command::Play(_)
                | Command::PlayInList(..)
                | Command::Next
                | Command::Previous
                | Command::Seek(_)
                | Command::ResumeAt(_)
        ) {
            self.seek.forget();
        }
        if matches!(
            cmd,
            Command::Play(_)
                | Command::PlayInList(..)
                | Command::Next
                | Command::Previous
                | Command::Toggle
                | Command::Logout
                | Command::Pause
        ) {
            self.pending_context = None;
        }
        if matches!(cmd, Command::Shuffle(_) | Command::Pause | Command::Toggle) {
            if let Some(start) = &mut self.track_origin {
                start.ordered = false
            }
        }
        if self.offline.active() && self.local_command(&cmd) {
            return true;
        }
        self.follow_command(&cmd);
        if matches!(
            cmd,
            Command::Play(_) | Command::PlayInList(..) | Command::Next | Command::Previous
        ) {
            self.track_origin = None;
        }
        if matches!(
            cmd,
            Command::Next
                | Command::Previous
                | Command::Shuffle(_)
                | Command::Repeat(_)
                | Command::Play(_)
                | Command::PlayInList(..)
        ) {
            self.queue.refresh_after_change();
        }
        if matches!(
            cmd,
            Command::Play(_)
                | Command::PlayInList(..)
                | Command::Shuffle(_)
                | Command::Toggle
                | Command::Logout
        ) {
            self.pending_shuffle = None;
        }
        if matches!(cmd, Command::PlayInList(..)) && self.solo.enabled() {
            if !self.connected || !self.solo.mode.paired() {
                self.tell("Spotify hesabını bağla ve Soloist’i eşleştir.");
                return false;
            }
            if self.solo.mode == Mode::Ready {
                if self.solo.tx.try_send(Request::Activate).is_err() {
                    self.tell("Soloist şu anda meşgul.");
                    return false;
                }
                self.pending_context = Some((cmd, Instant::now() + Duration::from_secs(10)));
                return true;
            }
        }
        if self.solo.enabled()
            && !matches!(
                cmd,
                Command::Restore
                    | Command::Login(_)
                    | Command::Logout
                    | Command::Browse(..)
                    | Command::Remember(_)
                    | Command::Save(_)
                    | Command::RemoveTrack { .. }
                    | Command::Renew(_)
                    | Command::Recent
                    | Command::DeleteList(_)
                    | Command::AddTo(..)
                    | Command::PlayInList(..)
                    | Command::ReadPlaylist(_)
                    | Command::WritePlaylist(_)
                    | Command::PlaylistInfo(_)
                    | Command::TrackInfo(_)
                    | Command::ArtistInfo(..)
            )
        {
            if !self.solo.mode.paired() {
                self.tell("Soloist ekranında kurulumu ve eşleştirmeyi tamamla.");
                return false;
            }
            let playlist = match &cmd {
                Command::Play(uri) => uri
                    .strip_prefix("spotify:playlist:")
                    .filter(|id| api::valid_id(id))
                    .map(str::to_owned),
                _ => None,
            };
            if self.solo.tx.try_send(Request::Control(cmd)).is_err() {
                self.tell("Soloist şu anda meşgul.");
                return false;
            }
            if let Some(id) = playlist {
                self.track_origin = Some(PlaylistStart {
                    id,
                    track: None,
                    ordered: false,
                    previous: self.player.as_ref().map(|p| p.item.uri.clone()),
                    expires: Instant::now() + Duration::from_secs(15),
                });
            }
            return true;
        }
        let channel = if self.connected
            || matches!(cmd, Command::Restore | Command::Login(_) | Command::Logout)
        {
            &self.web
        } else {
            &self.local
        };
        if channel.try_send(cmd).is_err() {
            self.tell("İstek sırası dolu. Biraz bekle.");
            false
        } else {
            true
        }
    }
    fn observe_playlist(&mut self, p: &Player) {
        if !p.playing {
            // A restored paused session can be newer than Spotify's history.
            if self.shelf.live.is_none() && p.position > 0 {
                self.shelf.live = p
                    .context
                    .strip_prefix("spotify:playlist:")
                    .filter(|id| api::valid_id(id))
                    .map(str::to_owned);
            }
            return;
        }
        let context = p
            .context
            .strip_prefix("spotify:playlist:")
            .filter(|v| api::valid_id(v));
        // Soloist sometimes reports only the track. Wait for the requested
        // song (or a change after starting a list) before recording its origin.
        let mut source = None;
        if let Some(start) = self
            .track_origin
            .take()
            .filter(|s| Instant::now() < s.expires)
        {
            let arrived = match &start.track {
                Some(uri) => uri == &p.item.uri && context.is_none_or(|id| id == start.id),
                None => {
                    context == Some(start.id.as_str())
                        || (!p.item.uri.is_empty() && start.previous.as_ref() != Some(&p.item.uri))
                }
            };
            // Only change shuffle once the selected song actually starts.
            if arrived && start.ordered && p.shuffle {
                self.send(Command::Shuffle(false));
            }
            if !arrived {
                self.track_origin = Some(start);
            } else if p.context.is_empty()
                || p.context == p.item.uri
                || p.context.starts_with("spotify:track:")
            {
                source = Some(start.id);
            }
        }
        let Some(id) = context.or(source.as_deref()) else {
            return;
        };
        if self.shelf.live.as_deref() == Some(id)
            && self.shelf.recent.first().is_some_and(|v| v == id)
        {
            return;
        }
        let id = id.to_owned();
        self.shelf.live = Some(id.clone());
        self.shelf.recent.retain(|v| *v != id);
        self.shelf.recent.insert(0, id.clone());
        self.shelf.recent.truncate(8);
        if self.shelf.find(&id).is_none() {
            self.shelf.heard.push(Item {
                uri: id.clone(),
                title: if p.context_name.is_empty() {
                    format!("Liste · {}", &id[..id.len().min(6)])
                } else {
                    p.context_name.clone()
                },
                ..Default::default()
            });
        }
        self.shelf.prioritize();
        self.shelf.scroll.set(0);
        self.show_tracks = false;
        if self.view == View::Lists {
            self.items.clone_from(&self.shelf.lists);
            self.scroll.set(0);
        }
        if self.connected {
            self.send(Command::Remember(id));
        }
    }
    fn fetch_recent_info(&mut self) {
        if !self.connected || self.shelf.loading || self.shelf.info_pending {
            return;
        }
        let next = self
            .shelf
            .recent
            .iter()
            .find(|id| {
                !self.shelf.requested.contains(*id)
                    && self
                        .shelf
                        .find(id)
                        .is_none_or(|v| v.art.is_empty() && v.artist.is_empty())
            })
            .cloned();
        if let Some(id) = next {
            if self.send(Command::PlaylistInfo(id.clone())) {
                self.shelf.requested.insert(id);
                self.shelf.info_pending = true;
            }
        }
    }
    fn fetch_shelf(&mut self, offset: u32) {
        if self.connected && !self.shelf.loading {
            self.shelf.loading = self.send(Command::Browse(View::Lists, offset));
            self.shelf.failed = !self.shelf.loading;
            if self.shelf.loading {
                self.shelf.offset = offset;
                if self.view == View::Lists {
                    self.loading = true;
                }
            }
        }
    }
    fn scroll_shelf(&mut self, rows: f32) {
        if self.shelf.folded {
            return;
        }
        let end = (self.shelf.lists.len() as f32 - self.shelf.capacity).max(0.);
        self.shelf.scroll.push(rows, end, self.shelf.more);
        if rows > 0. && self.shelf.more && self.shelf.scroll.to + self.shelf.capacity >= end {
            self.fetch_shelf(self.shelf.offset + LIMIT);
        }
    }
    fn navigate(&mut self, view: View, offset: u32) {
        self.queue.open = false;
        self.suggest = None;
        self.pending_link = None;
        if !matches!(view, View::Artist(_) | View::Album(_) | View::Playlist(_)) {
            self.back.clear();
        }
        if self.view != view {
            self.track_covers = Default::default();
        }
        if view == View::Home {
            self.show_tracks = false;
        }
        self.columns = 1;
        self.items.clear();
        self.more = false;
        self.offset = offset;
        self.playlist_next = offset;
        self.scroll.set(0);
        self.capacity = 0.;
        self.view = view;
        if self.view == View::Downloads {
            self.scan_files()
        }
        if self.connected && self.view == View::Lists {
            self.items.clone_from(&self.shelf.lists);
            self.more = self.shelf.more;
            self.loading = self.shelf.loading;
            if self.items.is_empty() {
                self.fetch_shelf(0);
            }
            return;
        }
        self.loading = self.connected
            && match &self.view {
                View::Liked
                | View::Lists
                | View::Playlist(..)
                | View::Artist(_)
                | View::Album(_) => true,
                View::Search(q, _) => !q.is_empty(),
                _ => false,
            }
            && self.send(Command::Browse(self.view.clone(), offset));
    }
    fn load_more(&mut self) {
        if self.connected && self.more && !self.loading {
            if self.view == View::Lists {
                self.fetch_shelf(self.shelf.offset + LIMIT);
                return;
            }
            let next = if matches!(self.view, View::Playlist(_)) {
                if self.removing.is_some() {
                    return;
                }
                self.playlist_next
            } else {
                self.offset + api::page_size(&self.view)
            };
            if self.send(Command::Browse(self.view.clone(), next)) {
                self.offset = next;
                self.loading = true;
            }
        }
    }
    /// Last scroll position of the open list.
    fn scroll_end(&self) -> f32 {
        let count = if self.view == View::Discover {
            self.home_rows
        } else if self.view == View::Lyrics {
            self.lyrics.rows()
        } else if self.view == View::Home {
            self.history.len().saturating_sub(1)
        } else {
            self.items.len().div_ceil(self.columns) + self.similar_rows()
        };
        (count as f32 - self.capacity).max(0.)
    }
    fn scroll_rows(&mut self, rows: f32) {
        let end = self.scroll_end();
        self.scroll.push(rows, end, self.more);
        if self.view == View::Lyrics {
            self.lyrics.touched = Some(Instant::now());
        }
        // Ask for the next page one screen before the list runs out.
        if rows > 0. && self.scroll.to + self.capacity >= end {
            self.load_more();
        }
    }
    fn download_events(&mut self) -> bool {
        let Some(channel) = self.download.as_ref() else {
            return false;
        };
        let mut dirty = false;
        loop {
            match channel.try_recv() {
                Ok(install::Event::Status(label)) => {
                    self.download_status = label;
                    dirty = true
                }
                Ok(install::Event::Done(path, digest)) => {
                    self.download = None;
                    self.solo.path = Some(path);
                    self.installed_digest = Some(digest);
                    self.solo.problem.clear();
                    self.notice = None;
                    return true;
                }
                Ok(install::Event::Failed(message)) => {
                    self.download = None;
                    self.solo.problem = message.clone();
                    self.tell(message);
                    return true;
                }
                Err(mpsc::TryRecvError::Empty) => return dirty,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.download = None;
                    self.tell("İndirme kesildi. Tekrar dene.");
                    return true;
                }
            }
        }
    }
    fn solo_events(&mut self) -> bool {
        let mut dirty = self.download_events();
        while let Ok(event) = self.solo.rx.try_recv() {
            dirty = true;
            match event {
                Event::Queue(..) if self.offline.active() => continue,
                Event::Queue(mut items, own, queued) => {
                    self.follow_queue(&mut items, own, &queued);
                    self.queue.update(items)
                }
                Event::Queued if self.follow.quiet() => {}
                Event::Queued => self.queued(),
                Event::QueueRejected if self.follow.quiet() => self.follow.refused(),
                Event::QueueRejected => {
                    self.tell("Şarkı sıraya eklenemedi. Önce Spotirust’ta bir şarkı başlat.")
                }
                Event::QueueUnavailable if self.offline.active() => continue,
                Event::QueueUnavailable => self.queue.failed(),
                Event::Saved(v) => self.solo.saved = v,
                Event::Notice(msg) => {
                    self.track_origin = None;
                    self.solo.problem = msg.clone();
                    self.tell(msg)
                }
                Event::Mode(mode) => {
                    if self.solo.mode != mode {
                        self.queue = Default::default();
                        self.follow = Default::default();
                        if (!mode.paired() || !self.solo.mode.paired()) && !self.offline.active() {
                            self.player = None;
                            if !self.connected {
                                self.history.clear();
                            }
                        }
                        self.poll_pending = false;
                        self.next_poll = Instant::now();
                        self.solo.mode = mode;
                        self.solo.problem.clear();
                        self.notice = None;
                        if mode == Mode::Off {
                            self.installed_digest = None;
                            self.solo.path = None
                        }
                    }
                }
                Event::Player(_) if self.offline.active() => continue,
                Event::Player(value) => {
                    let mut p = value.map(|p| *p);
                    if let (Some(old), Some(new)) = (&self.player, &mut p) {
                        if new.item.art == old.item.art {
                            new.cover = old.cover.clone()
                        }
                    }
                    if let Some(player) = &p {
                        self.observe_playlist(player);
                        self.follow_song(player);
                        if self.history.first() != Some(&player.item) {
                            self.history.retain(|i| i != &player.item);
                            self.history.insert(0, player.item.clone());
                            self.history.truncate(25);
                        }
                    }
                    self.updated = Instant::now();
                    self.player = p;
                }
                Event::Cover(url, data) => {
                    if let Some(p) = &mut self.player {
                        if p.item.art == url {
                            p.cover = Some(data)
                        }
                    }
                }
            }
        }
        dirty
    }
    fn solo_request(&mut self, request: Request) {
        self.pending_shuffle = None;
        if self.solo.tx.try_send(request).is_ok() {
            self.solo.mode = Mode::Starting;
            self.solo.problem.clear();
            self.player = None;
            self.history.clear();
            self.poll_pending = false;
        } else {
            self.tell("Soloist işlemi başlatılamadı.")
        }
    }
    fn disconnect(&mut self) {
        if !self.solo.enabled() {
            self.queue = Default::default();
        }
        self.pending_context = None;
        self.menu_track = None;
        self.access_denied = None;
        self.last_added = None;
        self.adding = false;
        self.track_origin = None;
        self.removing = None;
        self.shelf = Shelf::default();
        self.pending_shuffle = None;
        self.covers = PlaylistCovers::default();
        self.artist_profiles.clear();
        self.similar = Default::default();
        self.artist_pending = false;
        self.artist_retry.clear();
        self.connected = false;
        self.profile.clear();
        self.saved = false;
        self.history.clear();
        if !self.solo.enabled() && !self.offline.active() {
            self.player = None;
        }
        self.poll_pending = false;
        self.next_poll = Instant::now();
        self.navigate(View::Account, 0);
    }
    fn show_login(&self) -> bool {
        !self.connected
            && !self.login
            && !self.restoring
            && self.retry_at.is_none()
            && self.access_denied.is_none()
    }
    /// Closing the app would stop this music, unlike Spotify's own playback.
    fn playing_here(&self) -> bool {
        (self.offline.active() || self.solo.enabled())
            && self.player.as_ref().is_some_and(|p| p.playing)
    }
    fn restart(&mut self) {
        if self.system.relaunch() {
            unsafe {
                PostMessageW(self.window, WM_CLOSE, 0, 0);
            }
        }
    }
    fn tick(&mut self) -> bool {
        let now = Instant::now();
        let mut dirty = self.solo_events();
        dirty |= self.system.tick(self.playing_here());
        if self.system.take_restart() {
            self.restart();
        }
        if let Some((cmd, until)) = self.pending_context.take() {
            if !self.connected || self.offline.active() || !self.solo.mode.paired() || now >= until
            {
                self.track_origin = None;
                self.tell("Soloist etkinleştirilemedi.");
                dirty = true
            } else if self.solo.mode == Mode::Active {
                if self.web.try_send(cmd).is_err() {
                    self.track_origin = None;
                    self.tell("İstek sırası dolu.");
                }
                dirty = true
            } else {
                self.pending_context = Some((cmd, until))
            }
        }
        dirty |= self.local_tick();
        dirty |= self.volume.expire();
        dirty |= self.lyrics_tick(now);
        if let Some(rx) = &self.track_covers.pending {
            for (url, data) in rx.try_iter() {
                self.track_covers.images.insert(url, data);
                dirty = true;
            }
        }
        if let Some(rx) = &self.covers.pending {
            for (url, data) in rx.try_iter() {
                self.covers.images.insert(url, data);
                dirty = true;
            }
        }
        while let Ok((remote, cmd, outcome, saved)) = self.inbox.try_recv() {
            if matches!(cmd, Command::ReadPlaylist(_) | Command::WritePlaylist(_)) {
                self.editor.busy = false;
            }
            if matches!(cmd, Command::RemoveTrack { .. }) {
                self.removing = None;
            }
            if let Command::ArtistInfo(uri, name) = &cmd {
                self.artist_pending = false;
                if outcome.is_err() {
                    self.artist_retry
                        .insert((uri.clone(), name.clone()), now + Duration::from_secs(60));
                    continue;
                }
            }
            if matches!(cmd, Command::Renew(_)) {
                self.login = false;
            }
            if matches!(cmd, Command::Save(_) | Command::Renew(_)) {
                self.adding = false;
            }
            if remote {
                if self.connected
                    && self.saved
                    && !saved
                    && !matches!(outcome, Ok(Reply::Disconnected | Reply::Expired(_)))
                {
                    self.tell("Oturum kaydedilemedi. Sonraki açılışta giriş gerekebilir.");
                    dirty = true;
                }
                self.saved = saved;
            }
            if !matches!(outcome, Ok(Reply::Expired(_))) {
                if matches!(cmd, Command::Genres(_) | Command::Similar(..)) {
                    self.similar_reply(&cmd, outcome);
                    dirty = true;
                    continue;
                }
                if self.solo.enabled()
                    && !matches!(
                        cmd,
                        Command::Restore
                            | Command::Login(_)
                            | Command::Logout
                            | Command::Browse(..)
                            | Command::Remember(_)
                            | Command::Save(_)
                            | Command::RemoveTrack { .. }
                            | Command::Renew(_)
                            | Command::Recent
                            | Command::DeleteList(_)
                            | Command::AddTo(..)
                            | Command::PlayInList(..)
                            | Command::ReadPlaylist(_)
                            | Command::WritePlaylist(_)
                            | Command::PlaylistInfo(_)
                            | Command::TrackInfo(_)
                            | Command::ArtistInfo(..)
                    )
                {
                    continue;
                }
                if matches!(cmd, Command::Restore | Command::Logout) {
                    self.restoring = false;
                    self.retry_at = None;
                } else if matches!(cmd, Command::Login(_)) {
                    self.login = false
                } else if remote != self.connected && !matches!(cmd, Command::Logout) {
                    continue;
                }
                if matches!(cmd, Command::Poll) {
                    self.poll_pending = false;
                    self.next_poll = now + Duration::from_secs(if remote { 8 } else { 3 });
                }
                if let Command::Browse(ref view, n) = cmd {
                    if *view == View::Lists {
                        if !self.shelf.loading || n != self.shelf.offset {
                            continue;
                        }
                        self.shelf.loading = false;
                        if self.view == View::Lists {
                            self.loading = false;
                        }
                        dirty = true;
                        if let Ok(Reply::Page(page)) = &outcome {
                            if n == 0 {
                                self.shelf.reset_library();
                            }
                            self.shelf.add_lists(&page.items);
                            if n == 0 {
                                // Keep the covers of recent lists outside this page.
                                let keep = [&page.items[..], &self.shelf.heard].concat();
                                self.covers.load(&keep, true);
                            } else {
                                self.covers.load(&page.items, false);
                            }
                            self.shelf.more = page.more;
                            let end = self.shelf.lists.len() as f32 - self.shelf.capacity;
                            self.shelf.scroll.loaded(end.max(0.));
                            if self.view != View::Lists {
                                continue;
                            }
                            if n == 0 {
                                self.items.clear();
                            }
                        } else {
                            self.shelf.failed = true;
                            self.shelf.scroll.pending = 0.;
                            self.shelf.offset = n.saturating_sub(LIMIT);
                        }
                    } else {
                        if *view != self.view || n != self.offset || !self.loading {
                            continue;
                        }
                        self.loading = false
                    }
                }
            }
            if let Command::TrackInfo(id) = &cmd {
                if self.pending_link.as_ref().is_none_or(|(key, _)| key != id) {
                    continue;
                }
                if outcome.is_err() {
                    self.pending_link = None;
                }
            }
            dirty |= !matches!(outcome, Ok(Reply::Player(None)));
            match outcome {
                Ok(Reply::Queue(_)) if self.offline.active() => continue,
                Ok(Reply::Queue(items)) => self.queue.update(items),
                Ok(Reply::Queued) => self.queued(),
                Ok(Reply::PlaylistRead(d, art)) => self.read_details(d, art),
                Ok(Reply::PlaylistWritten(item, ok)) => self.written(item, ok),
                Ok(Reply::Player(_)) if self.offline.active() => continue,
                Ok(Reply::Player(value)) => {
                    if self.player.as_ref().map(|p| &p.item.uri)
                        != value.as_ref().map(|p| &p.item.uri)
                    {
                        self.queue
                            .change_track(value.as_ref().map(|p| p.item.uri.as_str()));
                    }
                    if let Some(p) = &value {
                        self.observe_playlist(p);
                        if self.history.first() != Some(&p.item) {
                            self.history.retain(|i| i != &p.item);
                            self.history.insert(0, p.item.clone());
                            self.history.truncate(25);
                        }
                    }
                    dirty |= self.player.is_some() || value.is_some();
                    self.player = value;
                    self.updated = now;
                }
                Ok(Reply::Page(p)) => {
                    if let Command::Browse(view @ View::Playlist(_), offset) = &cmd {
                        self.playlist_next = offset + api::page_size(view);
                    }
                    if self.view == View::Lists {
                        self.items.clone_from(&self.shelf.lists);
                    } else {
                        if matches!(cmd, Command::Browse(View::Search(..), 0)) {
                            self.items.clear();
                            self.scroll.set(0);
                        }
                        self.items.extend(p.items);
                    }
                    self.more = p.more;
                    let end = self.scroll_end();
                    self.scroll.loaded(end);
                }
                Ok(Reply::AccessDenied { registration }) => {
                    self.disconnect();
                    self.saved = saved;
                    self.retry_at = None;
                    self.access_denied = Some(registration);
                    self.tell("Spotify kitaplığa erişimi reddetti (403).");
                }
                Ok(Reply::Expired(id)) => {
                    self.client_id = id;
                    self.restoring = false;
                    self.retry_at = None;
                    self.disconnect();
                    self.tell("Spotify izni sona erdi. Hesabını yeniden bağla.");
                }
                // The app always opens on the home page, which tells what to do.
                Ok(Reply::NoAccount) => {}
                Ok(Reply::Offline(name)) => {
                    self.profile = name;
                    self.retry_at = Some(now + Duration::from_secs(30));
                    self.tell("Kayıtlı hesaba ulaşılamadı. Otomatik olarak tekrar denenecek.");
                }
                Ok(Reply::Disconnected) => {
                    self.retry_at = None;
                    self.client_id = crate::vault::configured_client();
                    self.disconnect();
                    self.tell("Hesap bağlantısı kesildi. Yerel oturum silindi.");
                }
                Ok(Reply::Stored | Reply::Genres(_)) => {}
                Ok(Reply::NeedPermission) => {
                    if let Command::Save(track) = cmd {
                        self.renew_permissions(Some(track));
                    } else if matches!(cmd, Command::WritePlaylist(_)) {
                        self.renew_permissions(None);
                    }
                }
                Ok(Reply::Renewed) => self.tell("Spotify izinleri yenilendi."),
                Ok(Reply::Deleted(id)) => {
                    self.shelf.lists.retain(|v| v.uri != id);
                    self.shelf.heard.retain(|v| v.uri != id);
                    self.shelf.recent.retain(|v| *v != id);
                    if self.shelf.last_played.as_ref() == Some(&id) {
                        self.shelf.last_played = None;
                    }
                    if self.shelf.live.as_ref() == Some(&id) {
                        self.shelf.live = None;
                    }
                    if matches!(&self.view,View::Playlist(v) if v.uri==id)
                        || self.view == View::Lists
                    {
                        self.navigate(View::Lists, 0)
                    }
                    self.fetch_shelf(0);
                    self.tell("Liste kitaplığından kaldırıldı.")
                }
                Ok(Reply::Added(name)) => {
                    if let Command::AddTo(uri, list) = &cmd {
                        if !self.similar_added(uri, &list.uri, true)
                            && matches!(&self.view,View::Playlist(v) if v.uri==list.uri)
                        {
                            self.navigate(self.view.clone(), 0)
                        }
                    }
                    if let Command::Save(track) | Command::Renew(Some(track)) = cmd {
                        let refresh = match (&self.view, &name) {
                            (View::Liked, None) => true,
                            (View::Playlist(list), Some(_)) => {
                                Some(&list.uri) == track.playlist.as_ref()
                            }
                            _ => false,
                        };
                        self.last_added = Some(track);
                        if refresh {
                            self.navigate(self.view.clone(), 0);
                        }
                    }
                    self.tell(match name {
                        Some(n) if !n.is_empty() => format!("Şarkı eklendi · {n}"),
                        Some(_) => "Şarkı son çalma listene eklendi.".into(),
                        None => "Şarkı Beğenilenler’e eklendi.".into(),
                    });
                }
                Ok(Reply::Removed) => {
                    if let Command::RemoveTrack { playlist, uri } = cmd {
                        if self
                            .last_added
                            .as_ref()
                            .is_some_and(|t| t.uri == uri && t.playlist.as_ref() == Some(&playlist))
                        {
                            self.last_added = None;
                        }
                        if matches!(&self.view,View::Playlist(list) if list.uri==playlist) {
                            let before = self.items.len();
                            self.items.retain(|item| item.uri != uri);
                            self.playlist_next = self
                                .playlist_next
                                .saturating_sub((before - self.items.len()) as u32);
                            let end = self.scroll_end();
                            self.scroll.clamp(end);
                        }
                        self.tell("Şarkı çalma listesinden kaldırıldı.");
                    }
                }
                Ok(Reply::Recent(ids, songs, last_played)) => {
                    self.shelf.last_played = last_played;
                    for song in songs {
                        if self.history.len() >= 25 {
                            break;
                        }
                        if !self.history.iter().any(|v| v.uri == song.uri) {
                            self.history.push(song)
                        }
                    }
                    self.shelf.recent = self.shelf.live.iter().cloned().collect();
                    self.shelf.merge_history(ids);
                    if self.view == View::Lists {
                        self.items.clone_from(&self.shelf.lists);
                    }
                }
                Ok(Reply::ArtistInfo(artist)) => {
                    if let Command::ArtistInfo(uri, name) = cmd {
                        self.artist_profiles.insert((uri, name), artist);
                    }
                }
                Ok(Reply::TrackInfo(song)) => {
                    if let Some((_, index)) = self.pending_link.take() {
                        self.song_link(&song, index, false);
                    }
                }
                Ok(Reply::PlaylistInfo(item)) => {
                    self.shelf.info_pending = false;
                    if let Some(item) = item.filter(|v| self.shelf.recent.contains(&v.uri)) {
                        self.covers.load(std::slice::from_ref(&item), false);
                        self.shelf.add_info(item);
                        if self.view == View::Lists {
                            self.items.clone_from(&self.shelf.lists);
                        }
                    }
                }
                Ok(Reply::Connected(name, ids, can_read, photo)) => {
                    let recovered = self.access_denied.take().is_some();
                    self.connected = true;
                    if matches!(cmd, Command::Login(_)) {
                        self.shelf = Shelf::default();
                        self.track_origin = None;
                        self.last_added = None;
                        self.covers = PlaylistCovers::default();
                    }
                    self.covers.load_profile(photo);
                    self.shelf.merge_history(ids);
                    self.fetch_shelf(0);
                    if can_read {
                        self.send(Command::Recent);
                    }
                    self.profile = name;
                    if self.offline.active() {
                        self.history.clear()
                    } else if !self.solo.enabled() {
                        self.player = None;
                        self.history.clear();
                    } else if let Some(player) = self.player.clone() {
                        self.shelf.live = None;
                        self.observe_playlist(&player);
                    }
                    self.poll_pending = false;
                    if recovered {
                        self.navigate(View::Lists, 0);
                    } else if matches!(cmd, Command::Login(_)) {
                        self.navigate(View::Discover, 0);
                    } else if matches!(self.view, View::Liked | View::Lists | View::Search(..)) {
                        self.navigate(self.view.clone(), 0);
                    }
                    self.next_poll = now;
                    if !saved {
                        self.tell("Hesap bağlandı ama kaydedilemedi. Tekrar giriş gerekebilir.");
                    } else if matches!(cmd, Command::Login(_)) {
                        self.tell("Spotify hesabın bu bilgisayara kaydedildi.");
                    }
                }
                Ok(Reply::Refresh) => self.next_poll = now + Duration::from_millis(400),
                Err(e) => {
                    if let Command::AddTo(uri, list) = &cmd {
                        self.similar_added(uri, &list.uri, false);
                    }
                    if let Command::PlayInList(id, uri) = &cmd {
                        if api::valid_id(id) {
                            // Ignore late failures after a different selection or confirmed playback.
                            let Some(start) = self.track_origin.as_ref().filter(|s| {
                                s.id == *id && s.track.as_deref() == Some(uri.as_str())
                            }) else {
                                continue;
                            };
                            if self.solo.mode == Mode::Active
                                && start.ordered
                                && now < start.expires
                                && !self.offline.active()
                                && self
                                    .solo
                                    .tx
                                    .try_send(Request::Control(Command::Play(uri.clone())))
                                    .is_ok()
                            {
                                self.tell(
                                    "Liste başlatılamadı. Soloist parçayı tek başına açıyor.",
                                );
                                continue;
                            }
                            self.track_origin = None;
                        }
                    } else if matches!(cmd, Command::Play(_)) {
                        self.track_origin = None;
                    }
                    if matches!(cmd, Command::Seek(_)) {
                        self.seek.forget();
                    }
                    if matches!(cmd, Command::Queue) {
                        self.queue.failed();
                        continue;
                    }
                    if matches!(cmd, Command::Browse(View::Search(..), 0)) {
                        self.items.clear();
                    }
                    if matches!(&cmd, Command::Browse(v,_) if *v!=View::Lists) && self.offset > 0 {
                        self.offset -= api::page_size(&self.view);
                        self.scroll.pending = 0.;
                    }
                    if matches!(&cmd,Command::Play(uri) if self.pending_shuffle.as_ref().is_some_and(|(target,_)|target==uri))
                    {
                        self.pending_shuffle = None;
                    }
                    if matches!(cmd, Command::Logout) && !self.connected {
                        self.retry_at = Some(now + Duration::from_secs(30));
                    }
                    if matches!(cmd, Command::Poll) {
                        self.next_poll = now + Duration::from_secs(15)
                    }
                    let message = if !remote && e.code().0 == 0x80070005u32 as i32 {
                        self.next_poll = now + Duration::from_secs(60);
                        "Windows medya erişimini reddetti. Hesap sekmesinden Spotify Connect’i deneyebilirsin.".into()
                    } else if e.code().0 == 0x80004005u32 as i32 {
                        e.message()
                    } else if matches!(cmd, Command::PlayInList(..)) {
                        format!("Spotify listeyi başlatamadı (0x{:08X}).", e.code().0)
                    } else {
                        "İşlem başarısız. Spotify bağlantını kontrol et.".into()
                    };
                    self.tell(message);
                }
            }
        }
        dirty |= self.seek_tick();
        if !self.mini
            && !self.shelf.folded
            && !self.shelf.failed
            && self.shelf.more
            && self.shelf.capacity >= self.shelf.lists.len() as f32
        {
            self.fetch_shelf(self.shelf.offset + LIMIT);
        }
        if !self.mini
            && self.capacity > 0.
            && self.more
            && !self.loading
            && self.scroll_end() <= self.scroll.to
            && self.notice.is_none()
        {
            self.load_more();
            dirty |= self.loading;
        }
        // One search at a time: the queue of requests stays short.
        if !self.loading && self.suggest.is_some_and(|at| now >= at) {
            self.suggest = None;
            self.suggest(self.input());
            dirty = true;
        }
        if self.pending_shuffle.is_some() {
            self.finish_playlist_shuffle(now);
            dirty |= self.pending_shuffle.is_none();
        }
        self.fetch_recent_info();
        self.fetch_artist_profile(now);
        dirty |= self.fetch_similar();
        dirty |= self.follow_tick(now);
        dirty |= self.jam_tick(now);
        if !self.restoring && self.retry_at.is_some_and(|t| now >= t) {
            self.restoring = self.send(Command::Restore);
            dirty = true;
        }
        if !self.offline.active()
            && !self.restoring
            && !self.solo.enabled()
            && !self.poll_pending
            && now >= self.next_poll
        {
            self.poll_pending = self.send(Command::Poll);
        }
        if !self.offline.active() {
            dirty |= self.poll_queue(now);
        }
        if self.notice.as_ref().is_some_and(|(_, until)| *until <= now) {
            self.notice = None;
            dirty = true
        }
        let seconds = self
            .player
            .as_ref()
            .map_or(0, |p| p.progress(self.updated) / 1000);
        if self.last_draw != seconds {
            self.last_draw = seconds;
            dirty = true
        }
        dirty
    }
    // Wait for the requested playlist so shuffle cannot affect the previous queue.
    fn finish_playlist_shuffle(&mut self, now: Instant) {
        let Some((uri, until)) = &self.pending_shuffle else {
            return;
        };
        if now >= *until {
            self.pending_shuffle = None;
            self.tell("Liste doğrulanamadı. Karışık çalmayı tekrar dene.");
        } else if let Some(p) = self
            .player
            .as_ref()
            .filter(|p| p.context == *uri && p.playing)
        {
            self.pending_shuffle = None;
            if !p.shuffle {
                self.send(Command::Shuffle(true));
            }
        }
    }
    fn input(&self) -> String {
        let mut buf = [0u16; 2049];
        let n = unsafe { GetWindowTextW(self.edit, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..n as usize])
            .trim()
            .to_owned()
    }
    fn launch(&mut self, url: &str) {
        if self.solo.enabled() && url.starts_with("spotify:") {
            self.tell("Soloist açıkken Spotify masaüstü başlatılmaz.");
            return;
        }
        if let Err(e) = open(url) {
            self.tell(e.message())
        }
    }
    fn typed(&mut self, now: Instant) {
        if matches!(self.view, View::Search(..)) && self.connected {
            self.suggest = Some(now + Duration::from_millis(300));
        }
    }
    /// Searches for the typed text without Enter. Unlike `navigate`, it keeps
    /// the text box and the previous results until the new ones arrive.
    fn suggest(&mut self, text: String) {
        let View::Search(q, kind) = &self.view else {
            return;
        };
        // Links play music and only do so after Enter.
        let link = text.contains("://") || text.starts_with("spotify:");
        let link = link || (jam::available() && jam::looks_like_code(&text));
        if *q == text || link || text.chars().count() == 1 {
            return;
        }
        let kind = *kind;
        self.view = View::Search(text.clone(), kind);
        self.edit_view = Some(self.view.clone());
        self.offset = 0;
        self.more = false;
        if text.is_empty() {
            self.items.clear();
            return;
        }
        self.loading = self.send(Command::Browse(self.view.clone(), 0));
    }
    fn search(&mut self, q: String) {
        if q.is_empty() {
            self.tell("Şarkı veya sanatçı adı gir.");
            return;
        }
        if self.join_jam(&q) {
            return;
        }
        // The suggestions already are the results of this search.
        if self.connected
            && matches!(&self.view, View::Search(old, _) if *old == q)
            && (self.loading || !self.items.is_empty())
        {
            return;
        }
        if self.solo.enabled() {
            if let Some(uri) = protocol::playable(&q) {
                if self.send(Command::Play(uri)) {
                    self.navigate(View::Home, 0)
                }
                return;
            }
            if !self.connected {
                self.tell("Spotify bağlantısı yapıştır veya metin araması için hesabını bağla.");
                return;
            }
        }
        if self.connected {
            self.navigate(
                View::Search(
                    q,
                    match self.view {
                        View::Search(_, kind) => kind,
                        _ => Kind::All,
                    },
                ),
                0,
            )
        } else if let Ok(term) = auth::encode(&q) {
            self.launch(&format!("spotify:search:{term}"))
        }
    }
    fn apply_theme(&mut self, theme: Theme) {
        self.theme = theme;
        if theme.save().is_err() {
            self.tell("Tema değişti ancak kaydedilemedi.")
        }
        unsafe {
            if !self.edit.is_null() {
                InvalidateRect(self.edit, null(), 1);
            }
        }
    }
    fn last_playlist(&self) -> Option<&String> {
        self.shelf.live.as_ref().or(self.shelf.last_played.as_ref())
    }
    fn added(&self) -> bool {
        self.last_added.as_ref().is_some_and(|last| {
            self.player.as_ref().is_some_and(|p| p.item.uri == last.uri)
                && last.playlist.as_ref() == self.last_playlist()
        })
    }
    fn renew_permissions(&mut self, pending: Option<SaveTrack>) {
        if self.login || self.restoring || !self.connected || self.adding {
            return;
        }
        self.cancel.store(false, Ordering::Relaxed);
        self.login = self.send(Command::Renew(pending));
        self.adding = self.login;
        if self.login {
            self.tell("Tarayıcıda aynı Spotify hesabıyla izinleri onayla.");
        }
    }
    fn song_link(&mut self, song: &Item, index: Option<usize>, lookup: bool) {
        self.pending_link = None;
        let (kind, id, name) = if let Some(i) = index {
            let (id, name) = song
                .artists
                .get(i)
                .map(|(id, n)| (id.as_str(), n.as_str()))
                .unwrap_or(("", song.artist.as_str()));
            (Kind::Artist, id, name)
        } else {
            (Kind::Album, song.album_id.as_str(), song.album.as_str())
        };
        if api::valid_id(id) {
            if self.connected {
                let uri = format!("spotify:{}:{id}", kind.key());
                if matches!(&self.view,View::Artist(a)|View::Album(a) if a.uri==uri) {
                    return;
                }
                let mut target = Item {
                    title: name.into(),
                    uri,
                    ..Default::default()
                };
                if kind == Kind::Album {
                    target.art.clone_from(&song.art);
                    target.artist.clone_from(&song.artist);
                }
                self.act(Action::Item(target));
            } else {
                self.launch(&format!("https://open.spotify.com/{}/{id}", kind.key()));
            }
            return;
        }
        if lookup && self.connected {
            if let Some(track) = song
                .uri
                .strip_prefix("spotify:track:")
                .filter(|v| api::valid_id(v))
            {
                if self.send(Command::TrackInfo(track.into())) {
                    self.pending_link = Some((track.into(), index));
                }
                return;
            }
        }
        let term = if kind == Kind::Album {
            format!(
                "{} {}",
                if name.is_empty() { &song.title } else { name },
                song.artist
            )
        } else {
            name.to_owned()
        };
        if self.connected {
            self.navigate(View::Search(term, kind), 0);
        } else if let Ok(q) = auth::encode(&term) {
            self.launch(&format!(
                "https://open.spotify.com/search/{q}/{}s",
                kind.key()
            ));
        }
    }
    fn act(&mut self, action: Action) {
        self.notice = None;
        match action {
            Action::PickFile(audio) => {
                if audio || !self.editor.busy {
                    self.pick_file = Some(audio)
                }
            }
            Action::Edit(id) => self.start_edit(id),
            Action::Folder => self.open_folder(),
            Action::StopLocal => self.stop_local(),
            Action::AddTrack | Action::SongLink(_) if self.offline.active() => {
                self.navigate(View::Downloads, 0)
            }
            Action::ToggleQueue => {
                self.queue.open = !self.queue.open;
                self.queue.scroll.set(0);
                self.queue.due = None;
            }
            Action::QueuePanel => {}
            Action::Lyrics => self.toggle_lyrics(),
            Action::RetryLyrics => self.retry_lyrics(),
            Action::Jam => self.jam.menu = true,
            Action::Send(Command::RemoveTrack { playlist, uri }) => {
                if !self.connected
                    || !matches!(&self.view, View::Playlist(list) if list.uri==playlist)
                    || !self.items.iter().any(|item| item.uri == uri)
                {
                    return;
                }
                if self.removing.is_some() {
                    self.tell("Önceki kaldırma işlemi tamamlanıyor…");
                    return;
                }
                if self.send(Command::RemoveTrack {
                    playlist: playlist.clone(),
                    uri: uri.clone(),
                }) {
                    self.removing = Some((playlist, uri));
                    self.tell("Şarkı listeden kaldırılıyor…");
                }
            }
            Action::Send(Command::Enqueue(uri)) => self.enqueue(uri),
            Action::SongLink(index) => {
                if let Some(song) = self.player.as_ref().map(|p| p.item.clone()) {
                    self.song_link(&song, index, true);
                }
            }
            Action::Go(v) => {
                if matches!(v, View::Playlist(_)) {
                    self.back.clear();
                    if self.view == View::Discover {
                        self.back.push(View::Discover);
                    }
                }
                self.navigate(v, 0);
            }
            Action::Back => {
                let last = self.back.pop().unwrap_or(View::Discover);
                self.navigate(last, 0);
            }
            Action::Filter(kind) => {
                let q = self.input();
                self.navigate(View::Search(q, kind), 0);
            }
            Action::AddTrack => {
                if !self.connected {
                    self.tell("Şarkı eklemek için Spotify hesabını bağla.");
                    return;
                }
                if self.adding {
                    self.tell("Şarkı ekleniyor…");
                    return;
                }
                if self.added() {
                    self.tell("Bu şarkıyı zaten ekledin.");
                    return;
                }
                let Some(p) = &self.player else {
                    self.tell("Önce bir şarkı başlat.");
                    return;
                };
                let track = SaveTrack {
                    uri: p.item.uri.clone(),
                    playlist: self.last_playlist().cloned(),
                };
                self.adding = self.send(Command::Save(track));
                if self.adding {
                    self.tell("Şarkı ekleniyor…");
                }
            }
            Action::Delete(list) => self.confirm = Some(list),
            Action::Startup => self.system.toggle_start(),
            Action::AutoUpdate => self.system.toggle_auto(),
            Action::Update => self.system.act(),
            Action::PickColor(i) => self.picker = Some(i),
            Action::MiniTheme(mode) => self.apply_theme(Theme(self.theme.0, mode, self.theme.2)),
            Action::MainTheme(mode) => self.apply_theme(Theme(self.theme.0, self.theme.1, mode)),
            Action::MatchThemes => {
                let Theme(colors, mini, main) = self.theme;
                if mini == main {
                    return;
                }
                let theme = if self.settings_tab == SettingsTab::MiniThemes {
                    mini
                } else {
                    main
                };
                self.apply_theme(Theme(colors, theme, theme));
            }
            Action::SettingsTab(tab) => self.settings_tab = tab,
            Action::ResetColors => {
                let mut theme = self.theme;
                if self.settings_tab == SettingsTab::MiniThemes {
                    theme.0[3] = theme::BLUE
                } else {
                    theme.0[..3].copy_from_slice(&Theme::default().0[..3])
                }
                self.apply_theme(theme)
            }
            Action::ToggleHistory => {
                self.show_tracks = !self.show_tracks;
                self.scroll.set(0);
            }
            Action::Fold => self.shelf.folded = !self.shelf.folded,
            Action::Compact => self.shelf.compact = !self.shelf.compact,
            Action::AddSimilar(item) => self.add_similar(item),
            Action::MoreSimilar => self.more_similar(),
            Action::RefreshShelf => self.fetch_shelf(if self.shelf.lists.is_empty() {
                0
            } else {
                self.shelf.offset + LIMIT
            }),
            Action::ShufflePlaylist(uri) => {
                if let Some(p) = self
                    .player
                    .as_ref()
                    .filter(|p| p.context == uri && p.playing)
                {
                    self.send(Command::Shuffle(!p.shuffle));
                } else if self.send(Command::Play(uri.clone())) {
                    self.pending_shuffle = Some((uri, Instant::now() + Duration::from_secs(12)));
                }
            }
            Action::Grid(grid) => {
                let first = self.scroll.at * self.columns as f32;
                self.scroll.set(first.round() as usize);
                self.columns = 1;
                self.grid = grid;
            }
            Action::Send(Command::Renew(_)) => self.renew_permissions(None),
            Action::Send(Command::Restore) => {
                if !self.restoring {
                    self.restoring = self.send(Command::Restore);
                }
            }
            Action::Send(Command::Logout) => {
                if self.send(Command::Logout) {
                    self.retry_at = None;
                    self.restoring = true;
                }
            }
            Action::Send(cmd) => {
                self.send(cmd);
            }
            Action::InstallSoloist
                if self.download.is_none()
                    && matches!(self.solo.mode, Mode::Off | Mode::Failed) =>
            {
                self.solo.problem.clear();
                self.download_status = "Bağlanıyor…".into();
                self.download = Some(install::start());
            }
            Action::InstallSoloist => {}
            Action::SelectSoloist if self.download.is_some() => {}
            Action::SelectSoloist => match engine::select(self.window) {
                Ok(Some(p)) => {
                    self.solo.path = Some(p);
                    self.installed_digest = None;
                    self.solo.problem.clear();
                }
                Ok(None) => {}
                Err(e) => self.tell(e.message()),
            },
            Action::DisableSoloist => self.solo_request(Request::Disable),
            Action::RetrySoloist => self.solo_request(Request::Restore),
            Action::Mini => self.toggle_mini(),
            Action::Open(url) => self.launch(&url),
            Action::Cancel => self.cancel.store(true, Ordering::Relaxed),
            Action::ClientSetup => self.client_setup = !self.client_setup,
            Action::Submit => match self.view {
                View::Editor(_) => self.save_details(),
                View::Soloist if matches!(self.solo.mode, Mode::Off | Mode::Failed) => {
                    if self.download.is_some() {
                        self.tell("Önce indirmenin tamamlanmasını bekle.");
                        return;
                    }
                    let Some(path) = self.solo.path.clone() else {
                        self.tell("Önce İndir ve kur düğmesine bas veya dosyayı seç.");
                        return;
                    };
                    let key = self.input();
                    if key.is_empty() {
                        self.tell("Soloist API anahtarını gir.");
                        return;
                    }
                    self.solo_request(Request::Setup(path, key, self.installed_digest.clone()));
                }
                View::Account if self.show_login() => {
                    let id = if self.client_setup {
                        self.input()
                    } else {
                        self.client_id.clone()
                    };
                    if !auth::valid_client(&id) {
                        self.client_setup = true;
                        self.tell("Spotify Dashboard'daki 32 karakterli Client ID değerini gir.");
                        return;
                    }
                    self.cancel.store(false, Ordering::Relaxed);
                    self.client_id = id.clone();
                    self.login = self.send(Command::Login(id));
                    if self.login {
                        self.client_setup = false;
                    }
                }
                View::Search(..) => self.search(self.input()),
                _ => {}
            },
            Action::Item(item) if item.uri.starts_with("local:") => self.start_local(&item.uri),
            Action::Item(item) => {
                if self.connected && item.uri.starts_with("spotify:artist:") {
                    self.back.push(self.view.clone());
                    self.navigate(View::Artist(item), 0);
                } else if self.connected && item.uri.starts_with("spotify:album:") {
                    self.back.push(self.view.clone());
                    self.navigate(View::Album(item), 0);
                } else if self.view == View::Lists
                    || (matches!(self.view, View::Search(..)) && api::valid_id(&item.uri))
                {
                    if matches!(self.view, View::Search(..)) {
                        self.back.push(self.view.clone());
                    }
                    self.navigate(View::Playlist(item), 0)
                } else if (self.connected || self.solo.enabled()) && !item.uri.is_empty() {
                    let origin = match &self.view {
                        View::Playlist(list) => Some(PlaylistStart {
                            track: Some(item.uri.clone()),
                            ordered: true,
                            id: list.uri.clone(),
                            previous: None,
                            expires: Instant::now() + Duration::from_secs(15),
                        }),
                        _ => None,
                    };
                    let command = match &self.view {
                        View::Playlist(list) | View::Album(list) => {
                            Command::PlayInList(list.uri.clone(), item.uri)
                        }
                        _ => Command::Play(item.uri),
                    };
                    if self.send(command) {
                        self.track_origin = origin;
                    }
                } else {
                    self.search(format!("{} {}", item.title, item.artist))
                }
            }
            Action::Seek | Action::Volume | Action::Transparency | Action::Jog => {}
        }
    }

    fn toggle_mini(&mut self) {
        if self.jog.active() {
            self.jog_cancel();
        }
        self.seek.abandon();
        unsafe {
            let flags = WS_OVERLAPPEDWINDOW;
            if self.mini {
                let r = self.normal;
                self.mini = false;
                if self.transparency_drag.take().is_some() && GetCapture() == self.window {
                    ReleaseCapture();
                }
                self.apply_transparency();
                let style = GetWindowLongW(self.window, GWL_STYLE) as u32;
                SetWindowLongW(self.window, GWL_STYLE, ((style & !WS_POPUP) | flags) as i32);
                self.meter = Default::default();
                KillTimer(self.window, 2);
                SetWindowPos(
                    self.window,
                    HWND_NOTOPMOST,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_FRAMECHANGED,
                );
            } else {
                if IsZoomed(self.window) != 0 {
                    ShowWindow(self.window, SW_RESTORE);
                }
                GetWindowRect(self.window, &mut self.normal);
                self.mini = true;
                self.apply_transparency();
                self.queue.due = None;
                self.queue.open = false;
                let style = GetWindowLongW(self.window, GWL_STYLE) as u32 & !flags;
                SetWindowLongW(self.window, GWL_STYLE, (style | WS_POPUP) as i32);
                let fixed = mini_size(self.window);
                self.radio_start = Instant::now();
                SetTimer(self.window, 2, 40, None);
                SetWindowPos(
                    self.window,
                    HWND_TOPMOST,
                    0,
                    0,
                    fixed.x,
                    fixed.y,
                    SWP_NOMOVE | SWP_FRAMECHANGED,
                );
            }
        }
    }
    fn click(&mut self, point: (i32, i32)) {
        if let Some((r, mut action)) = self.hit(point) {
            match action {
                Action::Seek => {
                    if let Some(p) = &self.player {
                        action =
                            Action::Send(Command::Seek(seek::value_at(r, point.0, p.item.duration)))
                    }
                }
                Action::Volume | Action::Transparency => return,
                _ => {}
            }
            self.act(action)
        }
    }
    fn hit(&self, point: (i32, i32)) -> Option<(Rect, Action)> {
        if self.mini
            && self.theme.1 == MiniTheme::Dolphins
            && jog::on_ring(point)
            && self.player.as_ref().is_some_and(|p| p.item.duration > 0)
        {
            return Some((Rect(11, 19, 89, 89), Action::Jog));
        }
        self.targets
            .iter()
            .rev()
            .find(|(r, _)| r.contains(point))
            .cloned()
    }
    fn sync_edit(&mut self, w: i32) {
        let rect = match self.view {
            View::Soloist if !self.mini && matches!(self.solo.mode, Mode::Off | Mode::Failed) => {
                Some(Rect(layout::X + 37, 285, w - layout::X - 276, 24))
            }
            View::Account if self.show_login() && self.client_setup && !self.mini => {
                Some(Rect(layout::X + 40, 231, w - layout::X - 248, 24))
            }
            View::Search(..) if !self.mini => {
                let r = layout::search_rect(w, &self.view);
                Some(Rect(r.0 + 43, 32, r.2 - 86, 24))
            }
            View::Editor(_) if self.editor.ready && !self.mini && !self.queue.open => {
                Some(Rect(layout::X + 193, 187, w - layout::X - 237, 24))
            }
            _ => None,
        };
        let rect = rect.map(|r| unsafe { window_scale(self.window, false).rect(r) });
        unsafe {
            if matches!(self.view, View::Editor(_)) && rect.is_some() {
                let Rect(x, y, width, height) = window_scale(self.window, false).rect(Rect(
                    layout::X + 193,
                    269,
                    w - layout::X - 237,
                    80,
                ));
                SetWindowPos(
                    self.editor.description,
                    null_mut(),
                    x,
                    y,
                    width,
                    height,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            } else if IsWindowVisible(self.editor.description) != 0 {
                ShowWindow(self.editor.description, SW_HIDE);
            }
            if let Some(Rect(x, y, width, height)) = rect {
                let new_view = self.edit_view.as_ref() != Some(&self.view);
                if new_view {
                    SetWindowTextW(self.edit, wide("").as_ptr());
                    let secret = self.view == View::Soloist;
                    SendMessageW(
                        self.edit,
                        EM_SETPASSWORDCHAR,
                        if secret { 0x25cf } else { 0 },
                        0,
                    );
                    SendMessageW(
                        self.edit,
                        EM_SETLIMITTEXT,
                        if secret { 2048 } else { 256 },
                        0,
                    );
                }
                if self.edit_rect != rect {
                    SetWindowPos(
                        self.edit,
                        null_mut(),
                        x,
                        y,
                        width,
                        height,
                        SWP_NOZORDER | SWP_SHOWWINDOW,
                    );
                }
                if new_view {
                    let value = match &self.view {
                        View::Search(q, _) => q,
                        View::Editor(_) => {
                            SetWindowTextW(
                                self.editor.description,
                                wide(&self.editor.draft.description).as_ptr(),
                            );
                            &self.editor.draft.title
                        }
                        View::Soloist => "",
                        _ => &self.client_id,
                    };
                    SetWindowTextW(self.edit, wide(value).as_ptr());
                    SetFocus(self.edit);
                    SendMessageW(self.edit, EM_SETSEL, 0, -1);
                    self.edit_view = Some(self.view.clone());
                }
            } else if self.edit_rect.is_some() {
                if matches!(self.edit_view, Some(View::Editor(_)))
                    && matches!(self.view, View::Editor(_))
                {
                    self.editor.draft.title = self.input();
                    let mut buf = [0; 1024];
                    let n = GetWindowTextW(self.editor.description, buf.as_mut_ptr(), 1024);
                    self.editor.draft.description = String::from_utf16_lossy(&buf[..n as usize]);
                }
                SetWindowTextW(self.edit, wide("").as_ptr());
                ShowWindow(self.edit, SW_HIDE);
                self.edit_view = None;
                SetFocus(self.window);
            }
        }
        self.edit_rect = rect;
    }
}

thread_local! {
    static STATE: RefCell<Option<(App,Resources)>>=const{RefCell::new(None)};
}
const MINI: (i32, i32) = (600, 162);
fn display_scale(dpi: u32, mini: bool) -> Scale {
    let dpi = dpi.max(96) as i32;
    // A 16-DPI increment adds exactly 100 x 27 pixels to the radio.
    Scale(if mini { ((dpi + 8) / 16) * 16 } else { dpi })
}
unsafe fn window_scale(window: HWND, mini: bool) -> Scale {
    display_scale(GetDpiForWindow(window), mini)
}
unsafe fn mini_frame(window: HWND) -> bool {
    GetWindowLongW(window, GWL_STYLE) as u32 & (WS_POPUP | WS_CAPTION | WS_THICKFRAME) == WS_POPUP
}
unsafe fn mini_size(window: HWND) -> POINT {
    let dpi = GetDpiForWindow(window).max(96);
    let scale = display_scale(dpi, true);
    let mut r = RECT {
        left: 0,
        top: 0,
        right: scale.px(MINI.0),
        bottom: scale.px(MINI.1),
    };
    AdjustWindowRectExForDpi(
        &mut r,
        GetWindowLongW(window, GWL_STYLE) as u32,
        0,
        GetWindowLongW(window, GWL_EXSTYLE) as u32,
        dpi,
    );
    POINT {
        x: r.right - r.left,
        y: r.bottom - r.top,
    }
}
unsafe fn size(window: HWND) -> (i32, i32) {
    let mut rect = RECT::default();
    GetClientRect(window, &mut rect);
    (rect.right, rect.bottom)
}

unsafe extern "system" fn event(window: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_DESTROY => {
            STATE.with(|cell| {
                if let Ok(mut state) = cell.try_borrow_mut() {
                    if let Some((app, _)) = state.as_mut() {
                        app.media_keys.sync(window, false, None);
                    }
                }
            });
            PostQuitMessage(0);
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_NCHITTEST if mini_frame(window) => {
            let mut pt = POINT {
                x: lp as i16 as i32,
                y: (lp >> 16) as i16 as i32,
            };
            ScreenToClient(window, &mut pt);
            let scale = window_scale(window, true);
            let draggable = STATE.with(|cell| {
                cell.try_borrow().is_ok_and(|state| {
                    state.as_ref().is_some_and(|(app, _)| {
                        app.mini
                            && app
                                .hit((scale.logical(pt.x), scale.logical(pt.y)))
                                .is_none()
                    })
                })
            });
            return if draggable { HTCAPTION } else { HTCLIENT } as LRESULT;
        }
        WM_WINDOWPOSCHANGING if mini_frame(window) && IsIconic(window) == 0 => {
            let pos = &mut *(lp as *mut WINDOWPOS);
            if pos.flags & SWP_NOSIZE == 0 {
                let fixed = mini_size(window);
                pos.cx = fixed.x;
                pos.cy = fixed.y;
            }
            return DefWindowProcW(window, msg, wp, lp);
        }
        WM_DPICHANGED => {
            let r = *(lp as *const RECT);
            let (w, h) = if mini_frame(window) {
                let fixed = mini_size(window);
                (fixed.x, fixed.y)
            } else {
                (r.right - r.left, r.bottom - r.top)
            };
            SetWindowPos(
                window,
                null_mut(),
                r.left,
                r.top,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            InvalidateRect(window, null(), 1);
        }
        WM_GETMINMAXINFO => {
            let info = &mut *(lp as *mut MINMAXINFO);
            if mini_frame(window) {
                let fixed = mini_size(window);
                info.ptMinTrackSize = fixed;
                info.ptMaxTrackSize = fixed;
                info.ptMaxSize = fixed;
                return 0;
            }
            info.ptMinTrackSize = POINT { x: 536, y: 201 };
            let full = STATE.with(|cell| {
                cell.try_borrow()
                    .is_ok_and(|s| s.as_ref().is_some_and(|(a, _)| !a.mini))
            });
            if full {
                let scale = window_scale(window, false);
                info.ptMinTrackSize = POINT {
                    x: scale.px(890),
                    y: scale.px(630),
                };
            }
            return 0;
        }
        WM_SYSCOMMAND
            if matches!(wp as u32 & 0xfff0, SC_SIZE | SC_MAXIMIZE) && mini_frame(window) =>
        {
            return 0
        }
        WM_COMMAND if (wp >> 16) as u16 == EN_CHANGE as u16 => {
            keyboard::text_changed();
            // The app's own changes to the box come while STATE is borrowed.
            STATE.with(|cell| {
                if let Ok(mut state) = cell.try_borrow_mut() {
                    if let Some((app, _)) = state.as_mut() {
                        if lp as HWND == app.edit {
                            app.typed(Instant::now());
                        }
                    }
                }
            });
            return 0;
        }
        WM_CTLCOLOREDIT => {
            let dc = wp as HDC;
            let theme = STATE
                .with(|cell| {
                    cell.try_borrow()
                        .ok()
                        .and_then(|state| state.as_ref().map(|(a, _)| a.theme.main()))
                })
                .unwrap_or_default();
            SetTextColor(dc, rgb(theme.color(INK)));
            SetBkColor(dc, rgb(theme.color(INPUT)));
            SetDCBrushColor(dc, rgb(theme.color(INPUT)));
            return GetStockObject(DC_BRUSH) as LRESULT;
        }
        _ => {}
    }
    // Native child controls can re-enter this callback during SetFocus/SetWindowPos.
    let mut picker = None;
    let mut files = None;
    let mut jam = false;
    let mut confirm = None;
    let mut menu = None;
    let handled = STATE.with(|cell| {
        let mut state = cell.try_borrow_mut().ok()?;
        let (app, res) = state.as_mut()?;
        let scale = window_scale(window, app.mini);
        let point = (
            scale.logical(lp as i16 as i32),
            scale.logical((lp >> 16) as i16 as i32),
        );
        let (pw, ph) = size(window);
        let (w, h) = if app.mini {
            MINI
        } else {
            let extent = |v: i32| (v * 96 + scale.0 - 1) / scale.0;
            (extent(pw), extent(ph))
        };
        if let Some(cmd) =
            keyboard::media_action(msg, wp, lp, app.player.as_ref().is_some_and(|p| p.playing))
        {
            if msg != WM_KEYDOWN || lp & (1 << 30) == 0 {
                app.send(cmd);
            }
            InvalidateRect(window, null(), 0);
            return Some(1);
        }
        match msg {
            WM_DPICHANGED => {
                SendMessageW(
                    app.edit,
                    WM_SETFONT,
                    res.font(window_scale(window, false).px(17), 400) as usize,
                    1,
                );
                SendMessageW(
                    app.editor.description,
                    WM_SETFONT,
                    res.font(window_scale(window, false).px(17), 400) as usize,
                    1,
                );
                app.edit_rect = None;
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(window, &mut ps);
                let dirty = Rect(
                    ps.rcPaint.left,
                    ps.rcPaint.top,
                    ps.rcPaint.right - ps.rcPaint.left,
                    ps.rcPaint.bottom - ps.rcPaint.top,
                );
                Canvas::paint(dc, pw, ph, dirty, res, |c| {
                    c.scale = scale;
                    app.layout(c, w, h);
                });
                EndPaint(window, &ps);
                return Some(0);
            }
            WM_TIMER if wp == 4 => {
                if !app.jog.active() {
                    return Some(0);
                }
                if !app.jog_valid() {
                    app.jog_cancel();
                }
                InvalidateRect(window, null(), 0);
                return Some(0);
            }
            WM_TIMER if wp == 5 => {
                // Only the banner moves between the regular updates.
                if IsIconic(window) == 0 && app.player.as_ref().is_some_and(|p| p.playing) {
                    if let Some(r) = app.banner_rect(w) {
                        let Rect(x, y, w, h) = scale.rect(r);
                        let area = RECT {
                            left: x,
                            top: y,
                            right: x + w,
                            bottom: y + h,
                        };
                        InvalidateRect(window, &area, 0);
                    }
                }
                return Some(0);
            }
            WM_TIMER if wp == 6 => {
                // Keeps the figure on the progress bar moving. A timer of its own
                // lets it repaint apart from the banner, not the window between them.
                if !app.mini
                    && IsIconic(window) == 0
                    && app.theme.2 != MiniTheme::Classic
                    && app.player.as_ref().is_some_and(|p| p.playing)
                {
                    let Rect(x, y, w, h) = scale.rect(app.progress_rect(w, h));
                    let area = RECT {
                        left: x,
                        top: y,
                        right: x + w,
                        bottom: y + h,
                    };
                    InvalidateRect(window, &area, 0);
                }
                return Some(0);
            }
            WM_TIMER if wp == 3 => {
                if !app.volume.animate() {
                    KillTimer(window, 3);
                }
                InvalidateRect(window, null(), 0);
                return Some(0);
            }
            WM_TIMER if wp == 2 => {
                let active = app.mini
                    && IsIconic(window) == 0
                    && app.player.as_ref().is_some_and(|p| p.playing);
                app.meter.update(active, app.solo.enabled());
                if !app.mini
                    || IsIconic(window) != 0
                    || (!app.player.as_ref().is_some_and(|p| p.playing)
                        && app.radio_start.elapsed() > Duration::from_millis(1500))
                {
                    return Some(0);
                }
                InvalidateRect(window, null(), 0);
                return Some(0);
            }
            WM_TIMER => {
                // Keep processing playback replies even while the window is minimized.
                let dirty = app.tick();
                if IsIconic(window) == 0 && !app.shelf.loading {
                    if let Some((uri, pt)) = app.menu_track.take() {
                        if app.connected {
                            menu = Some((
                                uri,
                                pt,
                                app.shelf.lists.clone(),
                                app.shelf.more && !app.shelf.failed,
                            ))
                        }
                    }
                }
                let active = keyboard::controls_available(app.solo.mode, app.player.is_some());
                // Spotify Desktop already publishes its own Windows media session.
                let status = (active
                    && (app.connected || app.solo.enabled() || app.offline.active()))
                .then(|| app.player.as_ref().is_some_and(|p| p.playing));
                app.media_keys.sync(window, active, status);
                if !dirty || IsIconic(window) != 0 {
                    return Some(0);
                }
                res.prune_images();
            }
            WM_LBUTTONDOWN => {
                if matches!(app.hit(point), Some((_, Action::Jog))) {
                    SetFocus(window);
                    app.mouse = point;
                    app.jog_begin(point);
                    if app.jog.active() {
                        SetCapture(window);
                        SetTimer(window, 4, 16, None);
                    }
                } else if let Some((r, Action::Transparency)) = app.hit(point) {
                    SetFocus(window);
                    SetCapture(window);
                    app.mouse = point;
                    app.transparency_drag = Some(r);
                    app.drag_transparency(point.0);
                } else if let Some((r, Action::Volume)) = app.hit(point) {
                    SetFocus(window);
                    SetCapture(window);
                    app.mouse = point;
                    app.begin_volume(r, point.0);
                    SetTimer(window, 3, 16, None);
                } else if let Some((r, Action::Seek)) = app.hit(point) {
                    // A Jam guest falls through to the click, which explains why not.
                    if !app.begin_seek(r, point.0) {
                        return None;
                    }
                    SetFocus(window);
                    SetCapture(window);
                    app.mouse = point;
                } else {
                    return None;
                }
            }
            WM_MOUSEMOVE | WM_LBUTTONUP if app.jog.active() => {
                app.mouse = point;
                app.jog_move(point, msg == WM_LBUTTONUP);
                if msg == WM_LBUTTONUP {
                    app.jog_cancel();
                }
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                InvalidateRect(window, null(), 0);
                return Some(0);
            }
            WM_CAPTURECHANGED | WM_CANCELMODE if app.jog.active() => app.jog_cancel(),
            WM_MOUSEMOVE | WM_LBUTTONUP if app.transparency_drag.is_some() => {
                app.mouse = point;
                app.drag_transparency(point.0);
                if msg == WM_LBUTTONUP {
                    app.transparency_drag = None;
                    ReleaseCapture();
                }
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                InvalidateRect(window, null(), 0);
                return Some(0);
            }
            WM_CAPTURECHANGED | WM_CANCELMODE if app.transparency_drag.is_some() => {
                app.transparency_drag = None;
                if msg == WM_CANCELMODE {
                    ReleaseCapture();
                }
            }
            WM_MOUSEMOVE | WM_LBUTTONUP if app.seek.dragging() => {
                app.mouse = point;
                if msg == WM_LBUTTONUP {
                    app.finish_seek(point.0);
                    ReleaseCapture();
                } else {
                    app.drag_seek(point.0);
                }
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                InvalidateRect(window, null(), 0);
                return Some(0);
            }
            WM_CAPTURECHANGED | WM_CANCELMODE if app.seek.dragging() => {
                app.seek.cancel();
                if msg == WM_CANCELMODE {
                    ReleaseCapture();
                }
            }
            WM_MOUSEMOVE if app.volume.drag.is_some() => {
                app.mouse = point;
                app.drag_volume(point.0, false);
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                InvalidateRect(window, null(), 0);
                return Some(0);
            }
            WM_CAPTURECHANGED | WM_CANCELMODE if app.volume.drag.is_some() => {
                app.drag_volume(app.mouse.0, true);
                if msg == WM_CANCELMODE {
                    ReleaseCapture();
                }
                SetTimer(window, 3, 16, None);
            }
            WM_LBUTTONUP if app.volume.drag.is_some() => {
                app.drag_volume(point.0, true);
                ReleaseCapture();
                SetTimer(window, 3, 16, None);
            }
            WM_MOUSEMOVE => {
                let old = app.hit(app.mouse).map(|(r, _)| r);
                let new = app.hit(point).map(|(r, _)| r);
                app.mouse = point;
                SetCursor(LoadCursorW(
                    null_mut(),
                    if new.is_some() { IDC_HAND } else { IDC_ARROW },
                ));
                if old == new {
                    return Some(0);
                }
            }
            WM_RBUTTONUP if !app.mini => {
                let uri = match app.hit(point).map(|(_, a)| a) {
                    Some(Action::Item(i) | Action::AddSimilar(i)) => Some(i.uri),
                    Some(Action::Send(
                        Command::Play(uri)
                        | Command::Enqueue(uri)
                        | Command::RemoveTrack { uri, .. },
                    )) => Some(uri),
                    Some(Action::SongLink(_) | Action::AddTrack) => {
                        app.player.as_ref().map(|p| p.item.uri.clone())
                    }
                    _ => None,
                };
                if let Some(uri) = uri.filter(|u| u.starts_with("spotify:track:")) {
                    if app.connected {
                        let mut pt = POINT::default();
                        GetCursorPos(&mut pt);
                        menu = Some((
                            uri,
                            pt,
                            app.shelf.lists.clone(),
                            app.shelf.more || app.shelf.loading,
                        ));
                    } else {
                        app.tell("Listeye eklemek için Spotify hesabını bağla.")
                    }
                }
            }
            WM_LBUTTONUP => {
                SetFocus(window);
                app.click(point);
                confirm = app.confirm.take();
                files = app.pick_file.take();
                jam = std::mem::take(&mut app.jam.menu);
                picker = app.picker.take().map(|i| (i, app.theme));
            }
            WM_MOUSEWHEEL
                if !app.mini && app.queue.open && queue::panel_rect(w, h).contains(app.mouse) =>
            {
                let end = app.queue.end;
                app.queue.scroll.push(scroll::wheel(wp, 1.), end, false);
                return Some(0);
            }
            WM_MOUSEWHEEL
                if app.mini && matches!(app.hit(app.mouse), Some((_, Action::Transparency))) =>
            {
                let step = ((wp >> 16) as i16).signum() as i32;
                app.transparency = (app.transparency as i32 + step * 5)
                    .clamp(0, volume::MAX_TRANSPARENCY as i32)
                    as u32;
                app.apply_transparency();
            }
            WM_MOUSEWHEEL
                if app.mini || matches!(app.hit(app.mouse), Some((_, Action::Volume))) =>
            {
                app.wheel_volume(((wp >> 16) as i16).signum() as i32);
            }
            WM_MOUSEWHEEL => {
                if app.mouse.0 >= 0 && app.mouse.0 < layout::SIDE && app.mouse.1 < h - 98 {
                    app.scroll_shelf(scroll::wheel(wp, 2.));
                } else {
                    let rows = if app.columns > 1 { 1. } else { 2. };
                    app.scroll_rows(scroll::wheel(wp, rows));
                }
                // The message loop draws the movement.
                return Some(0);
            }
            WM_SIZE => {
                if w == 0 {
                    return Some(0);
                }
            }
            WM_KEYDOWN | WM_APP => {
                let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
                match wp as u16 {
                    VK_ESCAPE if app.mini => app.toggle_mini(),
                    VK_ESCAPE if app.queue.open => app.queue.open = false,
                    VK_ESCAPE => app.act(Action::Back),
                    VK_RETURN => app.act(Action::Submit),
                    VK_SPACE => {
                        app.send(Command::Toggle);
                    }
                    VK_RIGHT => {
                        app.send(Command::Next);
                    }
                    VK_LEFT => {
                        app.send(Command::Previous);
                    }
                    VK_K if ctrl && !app.mini => {
                        if matches!(app.view, View::Search(..)) {
                            SetFocus(app.edit);
                            SendMessageW(app.edit, EM_SETSEL, 0, -1);
                        } else {
                            app.navigate(View::Search(String::new(), Kind::All), 0);
                        }
                    }
                    VK_M if ctrl => app.toggle_mini(),
                    _ => return None,
                }
            }
            _ => return None,
        }
        app.sync_edit(window_scale(window, false).logical(size(window).0));
        InvalidateRect(window, null(), 0);
        Some(0)
    });
    // The modal dialog pumps window messages. Release the STATE borrow first.
    if let Some(list) = confirm {
        let msg=format!("“{}” çalma listesini kitaplığından kaldırmak istiyor musun?\nŞarkılar Spotify’dan silinmez.",list.title);
        if MessageBoxW(
            window,
            wide(&msg).as_ptr(),
            wide("Çalma listesini sil").as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
        ) == IDYES
        {
            STATE.with(|s| {
                if let Some((app, _)) = s.borrow_mut().as_mut() {
                    if app.connected && matches!(&app.view,View::Playlist(v) if v.uri==list.uri) {
                        app.send(Command::DeleteList(list.uri));
                    }
                }
            })
        }
    }
    if let Some((uri, pt, lists, more)) = menu {
        let handle = CreatePopupMenu();
        if !handle.is_null() {
            AppendMenuW(handle, MF_GRAYED, 0, wide("Çalma listesine ekle").as_ptr());
            AppendMenuW(handle, MF_SEPARATOR, 0, null());
            for (i, list) in lists.iter().enumerate() {
                let label = if list.artist.is_empty() {
                    list.title.clone()
                } else {
                    format!("{}   ·   {}", list.title, list.artist)
                };
                AppendMenuW(
                    handle,
                    MF_STRING,
                    i + 1,
                    wide(&label.replace('&', "&&")).as_ptr(),
                );
            }
            if more {
                AppendMenuW(
                    handle,
                    MF_STRING,
                    lists.len() + 1,
                    wide("Diğer listeleri yükle…").as_ptr(),
                );
            } else if lists.is_empty() {
                AppendMenuW(handle, MF_GRAYED, 0, wide("Liste bulunamadı").as_ptr());
            }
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
            if selected > 0 {
                STATE.with(|s| {
                    if let Some((app, _)) = s.borrow_mut().as_mut() {
                        if !app.connected {
                            return;
                        }
                        if let Some(list) = lists.get(selected - 1) {
                            if app.send(Command::AddTo(uri, list.clone())) {
                                app.tell("Listeye ekleniyor…")
                            }
                        } else if more {
                            app.menu_track = Some((uri, pt));
                            if app.shelf.more {
                                app.fetch_shelf(app.shelf.offset + LIMIT)
                            }
                        }
                    }
                })
            }
        }
    }
    if jam {
        jam::menu(window);
    }
    if let Some(audio) = files {
        let paths = editor::choose(window, audio);
        if !paths.is_empty() {
            STATE.with(|cell| {
                if let Some((app, _)) = cell.borrow_mut().as_mut() {
                    if audio {
                        app.import_audio(paths)
                    } else if let Some(bytes) = std::fs::metadata(&paths[0])
                        .ok()
                        .filter(|m| m.len() <= 32000000)
                        .and_then(|_| std::fs::read(&paths[0]).ok())
                        .and_then(|b| jpeg_cover(b.into()))
                    {
                        app.editor.draft.cover = Some(bytes)
                    } else {
                        app.tell("Kapak okunamadı. Daha küçük bir JPEG veya PNG seç.")
                    }
                }
            });
            InvalidateRect(window, null(), 1);
        }
    }
    if let Some((i, mut theme)) = picker {
        use windows_sys::Win32::UI::Controls::Dialogs::*;
        let mut custom = [0xffffff; 16];
        custom[..4].copy_from_slice(&theme.0.map(rgb));
        let mut dialog = CHOOSECOLORW {
            lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
            hwndOwner: window,
            rgbResult: rgb(theme.0[i]),
            lpCustColors: custom.as_mut_ptr(),
            Flags: CC_FULLOPEN | CC_RGBINIT,
            ..Default::default()
        };
        if ChooseColorW(&mut dialog) != 0 {
            theme.0[i] = rgb(dialog.rgbResult);
            STATE.with(|cell| {
                if let Some((app, _)) = cell.borrow_mut().as_mut() {
                    app.apply_theme(theme)
                }
            });
            InvalidateRect(window, null(), 1);
        }
    }
    handled.unwrap_or_else(|| DefWindowProcW(window, msg, wp, lp))
}

/// Draws the next frame of a scrolling list. Returns false when nothing moves.
unsafe fn scroll_step(window: HWND) -> bool {
    let areas = STATE.with(|cell| {
        let mut state = cell.try_borrow_mut().ok()?;
        let (app, _) = state.as_mut()?;
        if !app.scrolling() || IsIconic(window) != 0 {
            return None;
        }
        let scale = window_scale(window, false);
        let (w, h) = size(window);
        let areas = app.scroll_frame(Instant::now(), scale.logical(w), scale.logical(h));
        Some(areas.into_iter().map(|r| scale.rect(r)).collect::<Vec<_>>())
    });
    let Some(areas) = areas else {
        return false;
    };
    for Rect(x, y, w, h) in areas {
        let area = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        RedrawWindow(window, &area, null_mut(), RDW_INVALIDATE | RDW_UPDATENOW);
    }
    if DwmFlush() < 0 {
        std::thread::sleep(Duration::from_millis(8));
    }
    true
}

pub fn run(updated: bool) {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let initial = display_scale(GetDpiForSystem(), false);
        let mut token = 0;
        let config = GdiplusStartupInput {
            GdiplusVersion: 1,
            SuppressExternalCodecs: 1,
            ..Default::default()
        };
        if GdiplusStartup(&mut token, &config, null_mut()) != 0 {
            return;
        }
        let instance = GetModuleHandleW(null());
        let class = wide("Spotirust.Window");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            hIcon: LoadIconW(instance, 101usize as *const u16),
            hIconSm: LoadImageW(
                instance,
                101usize as *const u16,
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                0,
            ),
            lpfnWndProc: Some(event),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Spotirust").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            initial.px(1060),
            initial.px(736),
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            GdiplusShutdown(token);
            return;
        }
        let dark = 1i32;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&dark as *const i32).cast(),
            4,
        );
        let edit = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null(),
            WS_CHILD | ES_AUTOHSCROLL as u32,
            0,
            0,
            10,
            10,
            hwnd,
            null_mut(),
            instance,
            null(),
        );
        let mut res = Resources::default();
        SendMessageW(
            edit,
            WM_SETFONT,
            res.font(window_scale(hwnd, false).px(17), 400) as usize,
            0,
        );
        SendMessageW(edit, EM_SETLIMITTEXT, 256, 0);
        let mut app = App::new(hwnd, edit);
        let desc = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null(),
            WS_CHILD | (ES_MULTILINE | ES_AUTOVSCROLL) as u32,
            0,
            0,
            10,
            10,
            hwnd,
            null_mut(),
            instance,
            null(),
        );
        SendMessageW(
            desc,
            WM_SETFONT,
            res.font(window_scale(hwnd, false).px(17), 400) as usize,
            0,
        );
        SendMessageW(desc, EM_SETLIMITTEXT, 300, 0);
        app.editor.description = desc;
        let initialized =
            RoInitialize(windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED).is_ok();
        app.system.start(updated);
        app.restoring = app.send(Command::Restore);
        STATE.with(|s| s.replace(Some((app, res))));
        SetTimer(hwnd, 1, 100, None);
        SetTimer(hwnd, 5, 50, None);
        SetTimer(hwnd, 6, 100, None);
        ShowWindow(hwnd, SW_SHOWNORMAL);
        let mut message = MSG::default();
        loop {
            if PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) == 0 {
                // Lists move only after waiting messages, once per screen refresh.
                if scroll_step(hwnd) {
                    continue;
                }
                if GetMessageW(&mut message, null_mut(), 0, 0) <= 0 {
                    break;
                }
            }
            if message.message == WM_QUIT {
                break;
            }
            if (message.hwnd == edit || message.hwnd == desc)
                && message.message == WM_KEYDOWN
                && keyboard::handle(hwnd, message.hwnd, message.wParam as u16)
            {
                continue;
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        STATE.with(|s| s.replace(None));
        if initialized {
            RoUninitialize();
        }
        if !wc.hIconSm.is_null() {
            DestroyIcon(wc.hIconSm);
        }
        GdiplusShutdown(token);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Requires an active Spotify desktop media session"]
    fn desktop_session_read_only() {
        let mut app = App::new(null_mut(), null_mut());
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            app.tick();
            if let Some(player) = &app.player {
                assert!(!player.item.title.is_empty());
                eprintln!(
                    "Session OK. Artwork: {}, timeline: {}",
                    player.cover.is_some(),
                    player.item.duration > 0
                );
                return;
            }
            if let Some((notice, _)) = &app.notice {
                panic!("{notice}")
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("No active Spotify media session")
    }

    #[test]
    fn mini_scale_preserves_ratio_and_input() {
        for dpi in 96..=288 {
            let scale = display_scale(dpi, true);
            let (w, h) = (scale.px(MINI.0), scale.px(MINI.1));
            assert_eq!(w * 27, h * 100);
            assert!((scale.0 - dpi as i32).abs() <= 8);
            for coord in 0..=MINI.0 {
                assert_eq!(scale.logical(scale.px(coord)), coord);
            }
            assert_eq!(display_scale(dpi, false).0, dpi as i32);
        }
    }
    #[test]
    fn fixed_mini_window_restores_resizing() {
        unsafe {
            let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let class = wide("Spotirust.TestMini");
            let instance = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(event),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..Default::default()
            };
            assert_ne!(RegisterClassW(&wc), 0);
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                null(),
                WS_OVERLAPPEDWINDOW,
                50,
                50,
                1060,
                736,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            assert!(!hwnd.is_null());
            let before = size(hwnd);
            let mut app = App::new(hwnd, null_mut());
            app.toggle_mini();
            let scale = window_scale(hwnd, true);
            let expected = (scale.px(MINI.0), scale.px(MINI.1));
            assert_eq!(size(hwnd), expected);
            let alpha = || {
                let mut alpha = 0;
                assert_ne!(
                    GetLayeredWindowAttributes(hwnd, null_mut(), &mut alpha, null_mut()),
                    0
                );
                alpha
            };
            assert_eq!(alpha(), 255);
            app.transparency_drag = Some(Rect(30, 139, 90, 17));
            app.drag_transparency(75);
            assert_eq!(alpha(), 153);
            app.drag_transparency(999);
            assert_eq!(alpha(), 51);
            app.drag_transparency(-50);
            assert_eq!(alpha(), 255);
            app.drag_transparency(75);
            app.transparency_drag = None;
            let mut bounds = RECT::default();
            GetWindowRect(hwnd, &mut bounds);
            assert_eq!(
                (bounds.right - bounds.left, bounds.bottom - bounds.top),
                expected
            );
            app.targets.push((Rect(10, 10, 60, 60), Action::Mini));
            STATE.with(|s| s.replace(Some((app, Resources::default()))));
            let hit = |x| {
                let pt = ((bounds.left + scale.px(x)) as u16 as isize)
                    | (((bounds.top + scale.px(30)) as isize) << 16);
                SendMessageW(hwnd, WM_NCHITTEST, 0, pt)
            };
            assert_eq!(hit(30), HTCLIENT as isize);
            assert_eq!(hit(300), HTCAPTION as isize);
            let (mut app, _) = STATE.with(|s| s.replace(None)).unwrap();
            SetWindowPos(
                hwnd,
                null_mut(),
                0,
                0,
                1200,
                300,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            assert_eq!(size(hwnd), expected);
            assert_eq!(
                GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_OVERLAPPEDWINDOW,
                0
            );
            let mut limits = MINMAXINFO::default();
            SendMessageW(hwnd, WM_GETMINMAXINFO, 0, &mut limits as *mut _ as isize);
            assert_eq!(limits.ptMinTrackSize.x, limits.ptMaxTrackSize.x);
            assert_eq!(limits.ptMinTrackSize.y, limits.ptMaxTrackSize.y);
            SendMessageW(hwnd, WM_SYSCOMMAND, SC_MAXIMIZE as usize, 0);
            assert_eq!(size(hwnd), expected);
            app.toggle_mini();
            assert_eq!(size(hwnd), before);
            assert_eq!(GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_LAYERED, 0);
            assert_eq!(
                GetWindowLongW(hwnd, GWL_STYLE) as u32 & (WS_POPUP | WS_OVERLAPPEDWINDOW),
                WS_OVERLAPPEDWINDOW
            );
            assert_ne!(GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_THICKFRAME, 0);
            DestroyWindow(hwnd);
            UnregisterClassW(class.as_ptr(), instance);
            SetThreadDpiAwarenessContext(previous);
        }
    }
    #[test]
    fn denied_account_retries_library_with_saved_session() {
        let mut app = App::new(null_mut(), null_mut());
        let (tx, rx) = mpsc::channel();
        app.inbox = rx;
        let (web, requests) = mpsc::sync_channel(8);
        app.web = web;
        app.solo.mode = Mode::Ready;
        app.login = true;
        tx.send((
            true,
            Command::Login("a".repeat(32)),
            Ok(Reply::AccessDenied { registration: true }),
            true,
        ))
        .unwrap();
        app.tick();
        assert!(app.saved && !app.connected && !app.show_login());
        assert_eq!(app.view, View::Account);
        app.act(Action::Send(Command::Restore));
        assert!(matches!(requests.try_recv(), Ok(Command::Restore)));
        tx.send((
            true,
            Command::Restore,
            Ok(Reply::Connected("Ada".into(), vec![], false, String::new())),
            true,
        ))
        .unwrap();
        app.tick();
        assert!(app.connected && app.access_denied.is_none());
        assert_eq!(app.view, View::Lists);
        assert!(matches!(
            requests.try_recv(),
            Ok(Command::Browse(View::Lists, 0))
        ));
    }

    #[test]
    fn account_state_is_restored_and_cleared_with_soloist_active() {
        let mut app = App::new(null_mut(), null_mut());
        let (tx, rx) = mpsc::channel();
        app.inbox = rx;
        app.solo.mode = Mode::Ready;
        app.restoring = true;
        app.navigate(View::Account, 0);
        tx.send((
            true,
            Command::Restore,
            Ok(Reply::Offline("Ada".into())),
            true,
        ))
        .unwrap();
        assert!(app.tick());
        assert!(!app.show_login() && app.retry_at.is_some());
        tx.send((
            true,
            Command::Restore,
            Ok(Reply::Connected("Ada".into(), vec![], false, String::new())),
            true,
        ))
        .unwrap();
        assert!(app.tick());
        assert!(app.connected && app.saved && app.retry_at.is_none());
        assert_eq!(app.profile, "Ada");
        tx.send((true, Command::Logout, Ok(Reply::Disconnected), false))
            .unwrap();
        assert!(app.tick());
        assert!(app.show_login() && app.profile.is_empty() && !app.saved);
        assert_eq!(app.solo.mode, Mode::Ready);
    }

    #[test]
    fn shuffle_waits_for_selected_playlist() {
        let mut app = App::new(null_mut(), null_mut());
        let (tx, rx) = mpsc::sync_channel(8);
        app.web = tx;
        app.connected = true;
        let uri = "spotify:playlist:target".to_string();
        app.player = Some(Player {
            playing: true,
            context: "spotify:playlist:other".into(),
            ..Default::default()
        });
        app.act(Action::ShufflePlaylist(uri.clone()));
        assert!(matches!(rx.try_recv(),Ok(Command::Play(id)) if id==uri));
        app.finish_playlist_shuffle(Instant::now());
        assert!(rx.try_recv().is_err());
        app.player.as_mut().unwrap().context = uri.clone();
        app.finish_playlist_shuffle(Instant::now());
        assert!(matches!(rx.try_recv(), Ok(Command::Shuffle(true))));
        assert!(app.pending_shuffle.is_none());
        app.player.as_mut().unwrap().shuffle = true;
        app.act(Action::ShufflePlaylist(uri));
        assert!(matches!(rx.try_recv(), Ok(Command::Shuffle(false))));
    }
    #[test]
    fn quick_add_follows_playback_not_open_list_or_cached_order() {
        let mut app = App::new(null_mut(), null_mut());
        let (tx, rx) = mpsc::sync_channel(12);
        app.web = tx;
        app.connected = true;
        app.solo.mode = Mode::Ready;
        app.shelf.merge_history(vec!["cached".into()]);
        let mut p = Player {
            playing: true,
            item: Item {
                uri: "spotify:track:song".into(),
                ..Default::default()
            },
            ..Default::default()
        };
        app.player = Some(p.clone());
        app.view = View::Playlist(Item {
            uri: "viewed".into(),
            ..Default::default()
        });
        app.act(Action::AddTrack);
        assert!(matches!(rx.try_recv(),Ok(Command::Save(track)) if track.playlist.is_none()));
        app.adding = false;
        app.shelf.last_played = Some("history".into());
        assert_eq!(app.last_playlist().map(String::as_str), Some("history"));
        p.context = "spotify:playlist:heard".into();
        app.observe_playlist(&p);
        p.context = "spotify:album:album".into();
        app.observe_playlist(&p);
        app.act(Action::AddTrack);
        assert!(
            matches!(rx.try_iter().last(),Some(Command::Save(track)) if track.playlist.as_deref()==Some("heard"))
        );
    }
    #[test]
    fn ordered_play_waits_for_selected_song() {
        let mut app = App::new(null_mut(), null_mut());
        let (tx, rx) = mpsc::sync_channel(8);
        app.connected = true;
        app.web = tx;
        app.view = View::Playlist(Item {
            uri: "abc".into(),
            ..Default::default()
        });
        let song = Item {
            uri: "spotify:track:xyz".into(),
            ..Default::default()
        };
        app.act(Action::Item(song.clone()));
        assert!(matches!(rx.try_recv(), Ok(Command::PlayInList(..))));
        let mut p = Player {
            playing: true,
            shuffle: true,
            item: song,
            context: "spotify:playlist:old".into(),
            ..Default::default()
        };
        app.observe_playlist(&p);
        assert!(!rx.try_iter().any(|cmd| matches!(cmd, Command::Shuffle(_))));
        p.context = "spotify:playlist:abc".into();
        app.observe_playlist(&p);
        app.observe_playlist(&p);
        assert_eq!(
            rx.try_iter()
                .filter(|cmd| matches!(cmd, Command::Shuffle(false)))
                .count(),
            1
        );
    }
    #[test]
    fn playlist_selection_waits_for_active_soloist() {
        let mut app = App::new(null_mut(), null_mut());
        let (tx, rx) = mpsc::sync_channel(8);
        app.solo.tx = tx;
        app.solo.mode = Mode::Ready;
        let (web, commands) = mpsc::sync_channel(8);
        app.web = web;
        app.connected = true;
        app.view = View::Playlist(Item {
            uri: "chosen".into(),
            ..Default::default()
        });
        app.act(Action::Item(Item {
            uri: "spotify:track:abc".into(),
            ..Default::default()
        }));
        assert!(matches!(rx.try_recv(), Ok(Request::Activate)));
        assert!(commands.try_recv().is_err());
        app.solo.mode = Mode::Active;
        app.tick();
        assert!(
            matches!(commands.try_recv(),Ok(Command::PlayInList(id,track)) if id=="chosen" && track=="spotify:track:abc")
        );
        assert!(app.pending_context.is_none());
    }
    #[test]
    fn soloist_origin_is_consumed_only_for_the_played_track() {
        let mut app = App::new(null_mut(), null_mut());
        let (tx, _rx) = mpsc::sync_channel(8);
        app.solo.tx = tx;
        app.solo.mode = Mode::Active;
        let mut p = Player {
            playing: true,
            item: Item {
                uri: "spotify:track:x".into(),
                ..Default::default()
            },
            ..Default::default()
        };
        app.player = Some(p.clone());
        app.act(Action::Send(Command::Play("spotify:playlist:new".into())));
        app.observe_playlist(&p);
        assert!(app.last_playlist().is_none());
        p.item.uri = "spotify:track:y".into();
        app.observe_playlist(&p);
        assert_eq!(app.last_playlist().map(String::as_str), Some("new"));
        app.view = View::Playlist(Item {
            uri: "picked".into(),
            ..Default::default()
        });
        let (web, commands) = mpsc::sync_channel(8);
        app.web = web;
        app.connected = true;
        app.act(Action::Item(p.item.clone()));
        assert!(
            matches!(commands.try_recv(), Ok(Command::PlayInList(id,uri)) if id=="picked" && uri=="spotify:track:y")
        );
        app.observe_playlist(&p);
        assert_eq!(app.last_playlist().map(String::as_str), Some("picked"));
        p.context = "spotify:playlist:later".into();
        app.observe_playlist(&p);
        p.context.clear();
        app.observe_playlist(&p);
        assert_eq!(app.last_playlist().map(String::as_str), Some("later"));
    }
    #[test]
    fn removal_waits_for_success_and_preserves_paging() {
        let mut app = App::new(null_mut(), null_mut());
        let (tx, rx) = mpsc::sync_channel(8);
        let (answers, inbox) = mpsc::channel();
        app.web = tx;
        app.inbox = inbox;
        app.connected = true;
        app.solo.mode = Mode::Active;
        app.view = View::Playlist(Item {
            uri: "current".into(),
            ..Default::default()
        });
        app.items = vec![Item {
            uri: "spotify:track:song".into(),
            ..Default::default()
        }];
        app.playlist_next = LIMIT;
        let action = Action::Send(Command::RemoveTrack {
            playlist: "current".into(),
            uri: app.items[0].uri.clone(),
        });
        app.act(action.clone());
        app.act(action.clone());
        let cmd = rx.try_recv().unwrap();
        assert!(matches!(cmd, Command::RemoveTrack { .. }));
        assert!(rx.try_recv().is_err());
        assert_eq!(app.items.len(), 1);
        answers.send((true, cmd, Err(fail("403")), false)).unwrap();
        app.tick();
        assert_eq!(app.items.len(), 1);
        app.act(action);
        answers
            .send((true, rx.try_recv().unwrap(), Ok(Reply::Removed), false))
            .unwrap();
        app.tick();
        assert!(app.items.is_empty());
        assert_eq!(app.playlist_next, LIMIT - 1);
    }
    #[test]
    fn last_eight_playlists_are_unique_and_follow_playback() {
        let mut app = App::new(null_mut(), null_mut());
        let mut p = Player {
            context: "spotify:playlist:unused".into(),
            ..Default::default()
        };
        app.observe_playlist(&p);
        assert!(app.shelf.recent.is_empty());
        p.playing = true;
        for i in 0..10 {
            p.context = format!("spotify:playlist:{i}");
            app.observe_playlist(&p);
        }
        p.context = "spotify:playlist:4".into();
        app.observe_playlist(&p);
        app.shelf.scroll.set(2);
        app.observe_playlist(&p);
        assert_eq!(app.shelf.scroll.at, 2.);
        assert_eq!(app.shelf.recent, ["4", "9", "8", "7", "6", "5", "3", "2"]);
        assert!(app.shelf.lists.is_empty());
        assert_eq!(app.shelf.heard.len(), 8);
        assert_eq!(app.shelf.recent_lists()[0].uri, "4");
        app.shelf.add_lists(&[Item {
            uri: "4".into(),
            title: "Güncel".into(),
            ..Default::default()
        }]);
        assert_eq!(app.shelf.lists[0].title, "Güncel");
        assert_eq!(app.shelf.lists.len(), 1);
        assert_eq!(app.shelf.heard.len(), 7);
    }
    #[test]
    fn heard_lists_stay_out_of_the_library() {
        let named = |id: &str| Item {
            uri: id.into(),
            title: format!("Ad {id}"),
            artist: "Sahip".into(),
            ..Default::default()
        };
        let mut app = App::new(null_mut(), null_mut());
        let (tx, commands) = mpsc::sync_channel(16);
        let (responses, inbox) = mpsc::channel();
        app.web = tx;
        app.inbox = inbox;
        app.solo.mode = Mode::Ready;
        // A restored session only knows the ids.
        responses
            .send((
                true,
                Command::Restore,
                Ok(Reply::Connected(
                    "Ada".into(),
                    vec!["late".into()],
                    false,
                    String::new(),
                )),
                true,
            ))
            .unwrap();
        app.tick();
        let page = |app: &mut App, offset: u32, ids: &[&str], more| {
            let cmd = commands.try_iter().last().unwrap();
            assert!(matches!(cmd, Command::Browse(View::Lists, n) if n == offset));
            let items = ids.iter().map(|id| named(id)).collect();
            responses
                .send((true, cmd, Ok(Reply::Page(Page { items, more })), true))
                .unwrap();
            app.tick();
        };
        let info = |app: &mut App, id: &str| {
            let cmd = commands.try_iter().last().unwrap();
            assert!(matches!(&cmd, Command::PlaylistInfo(v) if v == id));
            responses
                .send((true, cmd, Ok(Reply::PlaylistInfo(Some(named(id)))), true))
                .unwrap();
            app.tick();
        };
        let library =
            |app: &App| -> Vec<String> { app.shelf.lists.iter().map(|v| v.uri.clone()).collect() };
        page(&mut app, 0, &["own"], true);
        // A library list from a later page has its name before that page.
        info(&mut app, "late");
        assert_eq!(library(&app), ["own"]);
        assert_eq!(app.shelf.recent_lists()[0].title, "Ad late");
        app.fetch_shelf(LIMIT);
        page(&mut app, LIMIT, &["late"], false);
        assert_eq!(library(&app), ["late", "own"]);
        assert!(app.shelf.heard.is_empty());
        app.observe_playlist(&Player {
            playing: true,
            context: "spotify:playlist:foreign".into(),
            ..Default::default()
        });
        app.tick();
        info(&mut app, "foreign");
        app.fetch_shelf(0);
        page(&mut app, 0, &["own"], true);
        assert_eq!(library(&app), ["own"]);
        app.navigate(View::Lists, 0);
        assert_eq!(app.items, app.shelf.lists);
        let recent: Vec<_> = app
            .shelf
            .recent_lists()
            .into_iter()
            .map(|v| v.title)
            .collect();
        assert_eq!(recent, ["Ad foreign", "Ad late"]);
    }
    #[test]
    fn shelf_paging_is_independent_of_open_playlist() {
        let mut app = App::new(null_mut(), null_mut());
        let (tx, commands) = mpsc::sync_channel(8);
        let (responses, inbox) = mpsc::channel();
        app.web = tx;
        app.inbox = inbox;
        app.solo.mode = Mode::Ready;
        responses
            .send((
                true,
                Command::Restore,
                Ok(Reply::Connected("Ada".into(), vec![], false, String::new())),
                true,
            ))
            .unwrap();
        app.tick();
        let respond = |offset: u32, more| {
            let cmd = commands.try_recv().unwrap();
            assert!(matches!(cmd,Command::Browse(View::Lists,n) if n==offset));
            let items = (offset..offset + LIMIT)
                .map(|i| Item {
                    uri: i.to_string(),
                    ..Default::default()
                })
                .collect();
            responses
                .send((true, cmd, Ok(Reply::Page(Page { items, more })), true))
                .unwrap();
        };
        respond(0, true);
        app.tick();
        app.shelf.capacity = 4.;
        app.navigate(View::Playlist(app.shelf.lists[2].clone()), 0);
        let cmd = commands.try_recv().unwrap();
        let song = Item {
            title: "Kıyı".into(),
            ..Default::default()
        };
        responses
            .send((
                true,
                cmd,
                Ok(Reply::Page(Page {
                    items: vec![song.clone()],
                    more: false,
                })),
                true,
            ))
            .unwrap();
        app.tick();
        app.scroll_shelf(8.);
        respond(LIMIT, false);
        app.tick();
        assert_eq!(app.items, vec![song]);
        assert_eq!(app.shelf.scroll.to, 8.);
        assert_eq!(app.shelf.lists.len(), 20);
        app.navigate(View::Lists, 0);
        assert_eq!(app.items, app.shelf.lists);
        assert!(commands.try_recv().is_err());
        app.disconnect();
        assert!(app.shelf.lists.is_empty());
    }
    #[test]
    fn continuous_scroll_appends_and_keeps_position() {
        for columns in [1, 4] {
            let mut app = App::new(null_mut(), null_mut());
            let (tx, rx) = mpsc::sync_channel(8);
            app.web = tx;
            let (replies, inbox) = mpsc::channel();
            app.inbox = inbox;
            app.connected = true;
            app.next_poll = Instant::now() + Duration::from_secs(30);
            app.navigate(View::Lists, 0);
            let page = |start: u32, more| {
                Reply::Page(Page {
                    items: (start..start + LIMIT)
                        .map(|n| Item {
                            uri: n.to_string(),
                            ..Default::default()
                        })
                        .collect(),
                    more,
                })
            };
            replies
                .send((true, rx.try_recv().unwrap(), Ok(page(0, true)), true))
                .unwrap();
            app.tick();
            app.columns = columns;
            app.capacity = 2.;
            let end = app.items.len().div_ceil(columns) - 2;
            app.scroll.set(end);
            app.scroll_rows(1.);
            app.scroll_rows(1.);
            let second = rx.try_recv().unwrap();
            assert!(matches!(second, Command::Browse(View::Lists, LIMIT)));
            assert!(rx.try_recv().is_err());
            assert_eq!(app.items.len(), 10);
            replies
                .send((true, second, Ok(page(LIMIT, false)), true))
                .unwrap();
            app.tick();
            assert_eq!(app.scroll.to, end as f32 + 1.);
            assert_eq!(app.items.len(), 20);
            assert_eq!(app.items[10].uri, "10");
            app.scroll_rows(-100.);
            assert_eq!(app.scroll.to, 0.);
            assert_eq!(app.items[0].uri, "0");
            app.scroll_rows(100.);
            assert!(rx.try_recv().is_err());
        }
    }
    #[test]
    fn minimized_player_processes_replies_and_media_keys() {
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                null(),
                WS_MINIMIZE,
                0,
                0,
                300,
                100,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert_ne!(IsIconic(hwnd), 0);
            let mut app = App::new(hwnd, null_mut());
            let (tx, inbox) = mpsc::channel();
            let (local, requests) = mpsc::sync_channel(8);
            app.local = local;
            app.inbox = inbox;
            app.solo.mode = Mode::Off;
            let (_events, rx) = mpsc::channel();
            app.solo.rx = rx;
            app.poll_pending = true;
            tx.send((
                false,
                Command::Poll,
                Ok(Reply::Player(Some(Player {
                    playing: true,
                    ..Default::default()
                }))),
                false,
            ))
            .unwrap();
            STATE.with(|s| s.replace(Some((app, Resources::default()))));
            event(hwnd, WM_TIMER, 1, 0);
            STATE.with(|s| {
                let state = s.borrow();
                let app = &state.as_ref().unwrap().0;
                assert!(app.player.as_ref().is_some_and(|p| p.playing));
            });
            event(hwnd, WM_HOTKEY, VK_MEDIA_NEXT_TRACK as usize, 0);
            event(
                hwnd,
                keyboard::MEDIA_BUTTON,
                windows_sys::Win32::System::SystemServices::APPCOMMAND_MEDIA_PAUSE as usize,
                0,
            );
            let (mut app, _) = STATE.with(|s| s.replace(None)).unwrap();
            app.media_keys.sync(hwnd, false, None);
            DestroyWindow(hwnd);
            assert!(matches!(requests.try_recv(), Ok(Command::Next)));
            assert!(matches!(requests.try_recv(), Ok(Command::Toggle)));
        }
    }
    #[test]
    fn media_keys_and_app_commands() {
        use keyboard::media_action;
        use windows_sys::Win32::System::SystemServices::*;
        assert!(matches!(
            media_action(WM_HOTKEY, VK_MEDIA_NEXT_TRACK as usize, 0, true),
            Some(Command::Next)
        ));
        assert!(matches!(
            media_action(WM_KEYDOWN, VK_MEDIA_PREV_TRACK as usize, 0, true),
            Some(Command::Previous)
        ));
        assert!(matches!(
            media_action(
                WM_APPCOMMAND,
                0,
                (APPCOMMAND_MEDIA_PLAY_PAUSE as isize) << 16,
                false
            ),
            Some(Command::Toggle)
        ));
        assert!(media_action(WM_HOTKEY, VK_MEDIA_STOP as usize, 0, false).is_none());
        assert!(media_action(WM_KEYDOWN, VK_VOLUME_UP as usize, 0, false).is_none());
    }
    #[test]
    fn slider_follows_pointer_clamps_and_sends_final_value() {
        let mut app = App::new(null_mut(), null_mut());
        let (tx, rx) = mpsc::sync_channel(8);
        app.web = tx;
        app.connected = true;
        app.begin_volume(Rect(10, 0, 116, 22), 68);
        assert!(matches!(rx.try_recv(), Ok(Command::Volume(50))));
        app.drag_volume(-500, false);
        assert_eq!(app.volume.shown(75), 0);
        app.drag_volume(999, true);
        assert!(app.volume.drag.is_none());
        assert_eq!(app.volume.shown(75), 100);
        assert!(matches!(rx.try_iter().last(), Some(Command::Volume(100))));
    }
    #[test]
    fn application_icon_is_embedded() {
        unsafe {
            let module = GetModuleHandleW(null());
            for size in [16, 20, 24, 32, 40, 48, 64, 96, 128, 256] {
                let icon = LoadImageW(module, 101usize as *const u16, IMAGE_ICON, size, size, 0);
                assert!(!icon.is_null(), "Missing {size}px icon");
                DestroyIcon(icon);
            }
        }
    }
    /// Set SPOTIRUST_GALLERY to a folder to keep every frame as raw BGRA.
    #[test]
    fn themes_stay_apart_and_removed_songs_are_passive() {
        unsafe {
            let (w, h) = (1044, 697);
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = null_mut();
            let bmp = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bmp.is_null());
            let old = SelectObject(dc, bmp);
            let mut token = 0;
            let config = GdiplusStartupInput {
                GdiplusVersion: 1,
                ..Default::default()
            };
            assert_eq!(GdiplusStartup(&mut token, &config, null_mut()), 0);
            let mut res = Resources::default();
            let mut app = App::new(null_mut(), null_mut());
            let song = |i: usize, title: &str, artist: &str| Item {
                title: title.into(),
                artist: artist.into(),
                artists: vec![(format!("a{i}"), artist.into())],
                album: "Mavi Saatler".into(),
                uri: format!("spotify:track:{i}"),
                duration: 201000 + 7000 * i as u32,
                ..Default::default()
            };
            app.connected = true;
            let (web, _requests) = mpsc::sync_channel(64);
            app.web = web;
            app.history = vec![
                song(0, "Gece Yolculuğu", "Mavi Frekans"),
                song(1, "Kıyı", "Ada"),
                song(2, "Neon Yağmur", "Lale Deniz"),
                song(3, "Son Vapur", "Emre Atlas"),
            ];
            app.player = Some(Player {
                item: app.history[0].clone(),
                position: 78000,
                volume: Some(65),
                device: "Spotirust".into(),
                shuffle: true,
                ..Default::default()
            });
            let mut frame = |app: &mut App, name: &str, w: i32, h: i32| {
                Canvas::paint(dc, w, h, Rect(0, 0, w, h), &mut res, |c| {
                    app.layout(c, w, h)
                });
                GdiFlush();
                let data = std::slice::from_raw_parts(bits.cast::<u8>(), 1044 * 697 * 4);
                if let Some(dir) = std::env::var_os("SPOTIRUST_GALLERY") {
                    let file = format!("{name}-{w}x{h}.bgra");
                    std::fs::write(std::path::Path::new(&dir).join(file), data).unwrap();
                }
                data.as_chunks::<{ 1044 * 4 }>()
                    .0
                    .iter()
                    .take(h as usize)
                    .flat_map(|row| row[..w as usize * 4].iter().copied())
                    .collect::<Vec<_>>()
            };
            let all = MiniTheme::ALL.map(|t| t.0);
            // The mini player's theme and light colour never reach the main window.
            for main in all {
                app.theme = Theme::default();
                app.act(Action::MainTheme(main));
                for view in [View::Discover, View::Home, View::Liked] {
                    app.view = view.clone();
                    let name = format!("{main:?}-{view:?}");
                    app.theme = Theme(Theme::default().0, MiniTheme::Classic, main);
                    let before = frame(&mut app, &name, w, h);
                    frame(&mut app, &name, 874, 590);
                    for mini in all {
                        app.act(Action::MiniTheme(mini));
                        app.theme.0[3] = 0xff7733;
                        assert!(before == frame(&mut app, "last", w, h), "{main:?} {mini:?}");
                    }
                }
            }
            // Every progress drawing stays between the time labels and clickable
            // from the first to the last pixel of the bar.
            app.view = View::Liked;
            {
                let (w, h) = (874, 590);
                for main in all {
                    app.theme.2 = main;
                    let Rect(x, y, span, tall) = app.progress_rect(w, h);
                    let [start, end, moved] =
                        [("start", 0), ("end", 200999), ("moved", 200999 - 4321)].map(
                            |(name, ms)| {
                                app.player.as_mut().unwrap().position = ms;
                                frame(&mut app, &format!("{main:?}-{name}"), w, h)
                            },
                        );
                    for px in [x + 2, x + span / 2, x + span - 3] {
                        let hit = app.hit((px, h - 24));
                        assert!(matches!(hit, Some((_, Action::Seek))), "{main:?} {px}");
                    }
                    assert!(start != end && end != moved, "{main:?}");
                    let pixel = |f: &[u8], x: i32, y: i32| {
                        let i = ((y * w + x) * 4) as usize;
                        [f[i], f[i + 1], f[i + 2]]
                    };
                    // The water, grid and road below these three move by themselves.
                    let moving = matches!(
                        main,
                        MiniTheme::Dolphins | MiniTheme::Retro | MiniTheme::Jdm
                    );
                    for py in (y..y + tall).filter(|_| !moving) {
                        for px in [x - 9, x + span + 9] {
                            let same = pixel(&start, px, py) == pixel(&end, px, py);
                            assert!(same, "{main:?} {px},{py}");
                        }
                    }
                }
            }
            app.player.as_mut().unwrap().position = 78000;
            let item = app.player.as_ref().unwrap().item.clone();
            app.navigate(View::Lyrics, 0);
            for (name, text) in [
                (
                    "lyrics",
                    "[00:50.00]Işıklar söndü sahilde\n[01:00.00]\n[01:09.00]Bir gemi geçiyor uzaktan, adını bilmediğim bir limana doğru sessizce\n[01:15.00]Yol uzun, gece kısa\n[01:22.00]Şimdi çığ gibi büyür özlem\n[01:30.00]Rüzgâr eser, ben giderim\n[01:40.00]Kıyıda bir ışık kalır\n[01:50.00]Üşür ellerim",
                ),
                ("lyrics-plain", "Işıklar söndü sahilde\n\nYol uzun, gece kısa"),
                ("lyrics-none", ""),
            ] {
                app.lyrics.show(&item, text);
                app.lyrics_tick(Instant::now());
                for main in [MiniTheme::Classic, MiniTheme::Gothic] {
                    app.theme.2 = main;
                    frame(&mut app, &format!("{main:?}-{name}"), w, h);
                    frame(&mut app, &format!("{main:?}-{name}"), 874, 590);
                }
            }
            app.theme = Theme::default();
            app.view = View::Settings;
            for (tab, name) in [
                (SettingsTab::MainThemes, "settings-main"),
                (SettingsTab::MiniThemes, "settings-mini"),
            ] {
                app.act(Action::SettingsTab(tab));
                frame(&mut app, name, 874, 590);
            }
            app.click((355, 300));
            assert_eq!(app.theme.1, MiniTheme::Retro);
            // An update marks the settings symbol and the system tab.
            app.system.found("v99.0.0");
            app.system.tick(false);
            app.mouse = (824, 96);
            frame(&mut app, "settings-update", 874, 590);
            app.click((824, 96));
            assert_eq!(app.theme.2, MiniTheme::Retro);
            app.mouse = (-1, -1);
            app.act(Action::SettingsTab(SettingsTab::System));
            frame(&mut app, "settings-update", w, h);
            app.system = Default::default();

            // A removed song stays visible but offers neither play nor queue.
            app.navigate(View::Lists, 0);
            app.view = View::Playlist(Item {
                title: "Gece Sürüşü".into(),
                artist: "Arda".into(),
                uri: "list".into(),
                ..Default::default()
            });
            app.items = app.history.clone();
            app.items[1].unavailable = true;
            app.items.push(Item {
                title: "Spotify’dan kaldırılmış şarkı".into(),
                unavailable: true,
                ..Default::default()
            });
            for main in all {
                app.theme.2 = main;
                frame(&mut app, &format!("{main:?}-Playlist"), w, h);
            }
            assert!(matches!(app.hit((400, 220)), Some((_, Action::Item(_)))));
            assert!(app.hit((400, 276)).is_none());
            assert!(app.hit((400, 444)).is_none());
            let queued: Vec<_> = app
                .targets
                .iter()
                .filter_map(|(_, a)| match a {
                    Action::Send(Command::Enqueue(uri)) => Some(uri.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(
                queued,
                ["spotify:track:0", "spotify:track:2", "spotify:track:3"]
            );
            assert!(app.targets.iter().any(|(_, a)| matches!(a,
                Action::Send(Command::RemoveTrack { uri, .. }) if uri == "spotify:track:1")));

            // Suggestions scroll in below the last song.
            app.similar.show(
                "list",
                "anadolu rock",
                (10..15)
                    .map(|i| song(i, &format!("Öneri {i}"), "Lale Deniz"))
                    .collect(),
            );
            app.loading = false;
            app.theme.2 = MiniTheme::Classic;
            frame(&mut app, "similar-top", w, h);
            app.scroll_rows(99.);
            app.scroll.at = app.scroll.to;
            app.mouse = (984, 540);
            frame(&mut app, "similar", w, h);
            assert!(matches!(app.hit(app.mouse),
                Some((_, Action::AddSimilar(i))) if i.uri == "spotify:track:14"));
            assert!(matches!(app.hit((400, 540)),
                Some((_, Action::Send(Command::Play(uri)))) if uri == "spotify:track:14"));
            assert!(app
                .targets
                .iter()
                .any(|(_, a)| matches!(a, Action::MoreSimilar)));
            frame(&mut app, "similar", 874, 590);
            app.mouse = (-1, -1);

            app.mini = true;
            app.meter.levels = std::array::from_fn(|i| 0.45 + 0.3 * (i as f32 * 0.7).sin());
            app.queue.update(vec![app.history[1].clone()]);
            app.theme = Theme::default();
            for mini in all {
                app.theme.1 = mini;
                app.player.as_mut().unwrap().playing = true;
                app.updated = Instant::now();
                frame(&mut app, &format!("mini-{mini:?}"), 600, 162);
                app.player.as_mut().unwrap().playing = false;
                frame(&mut app, &format!("paused-{mini:?}"), 600, 162);
                if matches!(mini, MiniTheme::Pixel | MiniTheme::Gothic | MiniTheme::Jdm) {
                    // Every control is there and none covers another.
                    let mut areas: Vec<Rect> = Vec::new();
                    for found in [
                        |a: &Action| matches!(a, Action::Send(Command::Shuffle(_))),
                        |a: &Action| matches!(a, Action::Send(Command::Previous)),
                        |a: &Action| matches!(a, Action::Send(Command::Toggle)),
                        |a: &Action| matches!(a, Action::Send(Command::Next)),
                        |a: &Action| matches!(a, Action::Send(Command::Repeat(_))),
                        |a: &Action| matches!(a, Action::AddTrack),
                        |a: &Action| matches!(a, Action::Mini),
                        |a: &Action| matches!(a, Action::Seek),
                        |a: &Action| matches!(a, Action::Volume),
                        |a: &Action| matches!(a, Action::Transparency),
                    ] {
                        let (r, _) = app.targets.iter().find(|(_, a)| found(a)).unwrap();
                        assert!(r.cut(Rect(0, 0, 600, 162)) == *r, "{mini:?}");
                        for other in &areas {
                            let Rect(_, _, w, h) = r.cut(*other);
                            assert!(w == 0 || h == 0, "{mini:?} {},{}", r.0, r.1);
                        }
                        areas.push(*r);
                    }
                }
            }
            app.theme.1 = MiniTheme::Dolphins;
            app.adding = true;
            frame(&mut app, "adding", 600, 162);
            app.adding = false;
            app.last_added = Some(SaveTrack {
                uri: app.player.as_ref().unwrap().item.uri.clone(),
                playlist: app.last_playlist().cloned(),
            });
            frame(&mut app, "added", 600, 162);
            app.last_added = None;
            app.theme.1 = MiniTheme::Retro;
            // The road rolls while the song moves and stops with it.
            let mut at = |ms, playing, name: &str| {
                let p = app.player.as_mut().unwrap();
                (p.position, p.playing) = (ms, playing);
                app.updated = Instant::now();
                frame(&mut app, name, 600, 162)
            };
            assert!(at(78000, false, "still") == at(78000, false, "still"));
            assert!(at(78000, false, "still") != at(78350, false, "still"));
            if std::env::var_os("SPOTIRUST_GALLERY").is_some() {
                for i in 0..42 {
                    at(78000 + 50 * i, false, &format!("drive{i:02}"));
                }
            }
            assert!(matches!(
                app.hit((285, 131)),
                Some((_, Action::Send(Command::Toggle)))
            ));
            assert!(matches!(app.hit((320, 93)), Some((_, Action::Seek))));
            assert!(matches!(app.hit((485, 123)), Some((_, Action::Volume))));
            assert!(matches!(
                app.hit((485, 142)),
                Some((_, Action::Transparency))
            ));
            assert!(matches!(app.hit((566, 131)), Some((_, Action::Mini))));
            res.prune_images();
            GdiplusShutdown(token);
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
        }
    }
    #[test]
    fn matching_themes_follows_the_open_tab_and_keeps_colours() {
        let mut app = App::new(null_mut(), null_mut());
        let colors = [1, 2, 3, 4];
        for (tab, expected) in [
            (SettingsTab::MainThemes, MiniTheme::Retro),
            (SettingsTab::System, MiniTheme::Retro),
            (SettingsTab::MiniThemes, MiniTheme::Dolphins),
        ] {
            app.theme = Theme(colors, MiniTheme::Dolphins, MiniTheme::Retro);
            app.settings_tab = tab;
            app.act(Action::MatchThemes);
            assert_eq!(app.theme, Theme(colors, expected, expected));
        }
    }
    #[test]
    fn typing_searches_after_a_pause_and_replaces_old_results() {
        unsafe {
            let edit = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                null(),
                0,
                0,
                0,
                100,
                20,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            let mut app = App::new(null_mut(), edit);
            let (tx, rx) = mpsc::sync_channel(8);
            let (replies, inbox) = mpsc::channel();
            app.web = tx;
            app.inbox = inbox;
            app.connected = true;
            app.next_poll = Instant::now() + Duration::from_secs(60);
            app.navigate(View::Search(String::new(), Kind::Track), 0);
            app.edit_view = Some(app.view.clone());
            let write = |app: &mut App, text: &str| {
                SetWindowTextW(edit, wide(text).as_ptr());
                app.typed(Instant::now());
                app.tick();
                assert!(app.loading || !matches!(rx.try_recv(), Ok(Command::Browse(..))));
                app.suggest = app.suggest.map(|_| Instant::now());
                app.tick();
                rx.try_iter().find_map(|c| match c {
                    Command::Browse(View::Search(q, _), 0) => Some(q),
                    _ => None,
                })
            };
            assert_eq!(write(&mut app, "a"), None);
            assert_eq!(write(&mut app, "ada").as_deref(), Some("ada"));
            // The box keeps its text and caret: `sync_edit` sees a known view.
            assert!(app.edit_view.as_ref() == Some(&app.view));
            // The next search waits for the running one.
            assert_eq!(write(&mut app, "ada m"), None);
            let page = |title: &str| {
                Ok(Reply::Page(Page {
                    items: vec![Item {
                        title: title.into(),
                        ..Default::default()
                    }],
                    more: false,
                }))
            };
            let search = |q: &str| Command::Browse(View::Search(q.into(), Kind::Track), 0);
            replies
                .send((true, search("ada"), page("first"), true))
                .unwrap();
            app.tick();
            assert_eq!(app.view, View::Search("ada m".into(), Kind::Track));
            assert_eq!(app.items[0].title, "first");
            replies
                .send((true, search("ada m"), page("second"), true))
                .unwrap();
            app.tick();
            assert_eq!(app.items.len(), 1);
            assert_eq!(app.items[0].title, "second");
            // Enter does not repeat a search whose results are on screen.
            while rx.try_recv().is_ok() {}
            app.act(Action::Submit);
            assert!(rx.try_recv().is_err());
            // Links wait for Enter, and other pages never search.
            for text in ["https://open.spotify.com/track/abc", "spotify:track:abc"] {
                app.suggest(text.into());
                assert!(rx.try_recv().is_err());
            }
            app.navigate(View::Soloist, 0);
            app.typed(Instant::now());
            assert!(app.suggest.is_none());
            DestroyWindow(edit);
        }
    }
    /// Prints how long one frame of a scrolled list takes with real cover sizes.
    #[test]
    #[ignore = "Timing report, run in release mode"]
    fn scroll_frame_cost() {
        unsafe {
            let mut token = 0;
            let config = GdiplusStartupInput {
                GdiplusVersion: 1,
                ..Default::default()
            };
            assert_eq!(GdiplusStartup(&mut token, &config, null_mut()), 0);
            // Noisy 640x640 pictures compress and decode like album covers.
            let covers: Vec<Arc<[u8]>> = (0..24u32)
                .map(|n| {
                    let mut bmp = vec![0u8; 54 + 640 * 640 * 3];
                    bmp[..2].copy_from_slice(b"BM");
                    for (at, v) in [(10, 54u32), (14, 40), (18, 640), (22, 640), (26, 0x180001)] {
                        bmp[at..at + 4].copy_from_slice(&v.to_le_bytes());
                    }
                    let mut seed = n + 1;
                    for (i, b) in bmp[54..].iter_mut().enumerate() {
                        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        *b = (i / 7680 + n as usize * 9) as u8 ^ (seed >> 28) as u8;
                    }
                    jpeg_cover(bmp.into()).unwrap()
                })
                .collect();
            let mut app = App::new(null_mut(), null_mut());
            let (web, _requests) = mpsc::sync_channel(64);
            app.web = web;
            app.connected = true;
            for (list, art) in [(false, false), (false, true), (true, true)] {
                app.view = if list { View::Lists } else { View::Liked };
                app.items = (0..200)
                    .map(|i| Item {
                        title: format!("Gece Yolculuğu {i}"),
                        artist: "Mavi Frekans".into(),
                        album: "Mavi Saatler".into(),
                        uri: format!("spotify:track:{i}"),
                        art: if art {
                            format!("c{}", i % 24)
                        } else {
                            String::new()
                        },
                        duration: 200000,
                        ..Default::default()
                    })
                    .collect();
                for (i, data) in covers.iter().enumerate() {
                    let url = format!("c{i}");
                    app.track_covers.images.insert(url.clone(), data.clone());
                    app.track_covers.queued.insert(url.clone());
                    app.covers.images.insert(url, data.clone());
                }
                app.shelf.lists = app.items.clone();
                for (dpi, w, h) in [(96, 1044, 697), (120, 1300, 870), (120, 1920, 1009)] {
                    let screen = GetDC(null_mut());
                    let dc = CreateCompatibleDC(screen);
                    let bmp = CreateCompatibleBitmap(screen, w, h);
                    let old = SelectObject(dc, bmp);
                    let mut res = Resources::default();
                    let mut times = Vec::new();
                    // The part that a scrolling list draws again.
                    let left = layout::SIDE * dpi / 96;
                    let column = Rect(left, 0, w - left, h - 98 * dpi / 96);
                    for i in 0..20 {
                        app.scroll.at = i as f32 * 0.37;
                        app.scroll.to = app.scroll.at;
                        let start = Instant::now();
                        Canvas::paint(dc, w, h, column, &mut res, |c| {
                            c.scale = Scale(dpi);
                            app.layout(c, w * 96 / dpi, h * 96 / dpi)
                        });
                        GdiFlush();
                        times.push(start.elapsed().as_secs_f32() * 1000.);
                    }
                    let first = times[0];
                    times.sort_by(f32::total_cmp);
                    eprintln!(
                        "lists={list} covers={art} {w}x{h}@{dpi}: first {first:.1} ms, median {:.1}, max {:.1}",
                        times[10], times[19]
                    );
                    SelectObject(dc, old);
                    DeleteObject(bmp);
                    DeleteDC(dc);
                    ReleaseDC(null_mut(), screen);
                }
            }
            GdiplusShutdown(token);
        }
    }
    #[test]
    fn render_and_navigate_offscreen() {
        unsafe {
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = 1044;
            info.bmiHeader.biHeight = -697;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut pixels = null_mut();
            let bmp = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
            assert!(!bmp.is_null());
            let old = SelectObject(dc, bmp);
            let mut app = App::new(null_mut(), null_mut());
            let mut res = Resources::default();
            Canvas::paint(dc, 1044, 697, Rect(0, 0, 1044, 697), &mut res, |c| {
                app.layout(c, 1044, 697)
            });
            GdiFlush();
            assert!(matches!(
                app.hit((35, 122)),
                Some((_, Action::Go(View::Search(..))))
            ));
            if let Some(path) = std::env::var_os("SPOTIRUST_PREVIEW_BGRA") {
                std::fs::write(
                    path,
                    std::slice::from_raw_parts(pixels.cast::<u8>(), 1044 * 697 * 4),
                )
                .unwrap();
            }
            app.click((233, 37));
            assert_eq!(app.view, View::Settings);
            assert!(matches!(app.hit((68, 122)), Some((_, Action::Edit(None)))));
            assert!(matches!(
                app.hit((96, 122)),
                Some((_, Action::Go(View::Downloads)))
            ));
            assert!(matches!(
                app.hit((520, 44)),
                Some((_, Action::Go(View::Search(..))))
            ));
            app.connected = true;
            app.start_edit(None);
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            assert!(matches!(app.hit((718, 425)), Some((_, Action::Submit))));
            assert!(matches!(
                app.hit((355, 340)),
                Some((_, Action::PickFile(false)))
            ));
            app.connected = false;
            app.navigate(View::Settings, 0);
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            app.click((680, 240));
            assert_eq!(app.theme.2, MiniTheme::Winamp);
            assert_eq!(app.theme.1, MiniTheme::Classic);
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            if let Some(path) = std::env::var_os("SPOTIRUST_MAIN_BGRA") {
                GdiFlush();
                std::fs::write(
                    path,
                    std::slice::from_raw_parts(pixels.cast::<u8>(), 1044 * 697 * 4),
                )
                .unwrap();
            }
            app.theme.0 = [1, 2, 3, 4];
            for i in 0..3 {
                app.click((310 + 185 * i, 452));
                assert_eq!(app.picker.take(), Some(i as usize));
            }
            app.click((740, 398));
            assert_eq!(app.theme.0, [BG, GREEN, INK, 4]);
            app.click((745, 96));
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            assert!(app
                .targets
                .iter()
                .any(|(_, a)| matches!(a, Action::Startup)));
            app.click((550, 96));
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            app.click((355, 240));
            assert_eq!(app.theme.1, MiniTheme::Spider);
            assert_eq!(app.theme.2, MiniTheme::Winamp);
            app.click((315, 452));
            assert_eq!(app.picker.take(), Some(3));
            app.click((740, 398));
            assert_eq!(app.theme.0, Theme::default().0);
            app.apply_theme(Theme::default());
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            if let Some(path) = std::env::var_os("SPOTIRUST_THEMES_BGRA") {
                GdiFlush();
                std::fs::write(
                    path,
                    std::slice::from_raw_parts(pixels.cast::<u8>(), 1044 * 697 * 4),
                )
                .unwrap();
            }
            app.click((191, 37));
            assert_eq!(app.view, View::Account);
            Canvas::paint(dc, 1044, 697, Rect(0, 0, 1044, 697), &mut res, |c| {
                app.layout(c, 1044, 697)
            });
            assert!(matches!(app.hit((370, 275)), Some((_, Action::Submit))));
            app.click((370, 375));
            assert!(app.client_setup);
            app.act(Action::ClientSetup);
            let (tx, rx) = std::sync::mpsc::sync_channel(4);
            let worker = std::mem::replace(&mut app.web, tx);
            app.client_id = "a".repeat(32);
            app.click((370, 275));
            assert!(matches!(rx.try_recv(), Ok(Command::Login(id)) if id == app.client_id));
            app.web = worker;
            app.login = false;
            app.click((802, 44));
            assert_eq!(app.view, View::Soloist);
            Canvas::paint(dc, 1044, 697, Rect(0, 0, 1044, 697), &mut res, |c| {
                app.layout(c, 1044, 697)
            });
            GdiFlush();
            assert!(matches!(
                app.hit((350, 180)),
                Some((_, Action::InstallSoloist))
            ));
            if let Some(path) = std::env::var_os("SPOTIRUST_SETUP_BGRA") {
                std::fs::write(
                    path,
                    std::slice::from_raw_parts(pixels.cast::<u8>(), 1044 * 697 * 4),
                )
                .unwrap();
            }
            let (tx, rx) = mpsc::channel();
            app.download = Some(rx);
            tx.send(install::Event::Status("Test".into())).unwrap();
            assert!(app.download_events());
            Canvas::paint(dc, 1044, 697, Rect(0, 0, 1044, 697), &mut res, |c| {
                app.layout(c, 1044, 697)
            });
            assert!(app.hit((350, 180)).is_none());
            tx.send(install::Event::Done("soloist.exe".into(), "fixture".into()))
                .unwrap();
            assert!(app.download_events());
            assert!(app.solo.path.is_some() && app.download.is_none());
            assert_eq!(app.installed_digest.as_deref(), Some("fixture"));
            assert_eq!(app.solo.mode, Mode::Off);
            for mode in [
                Mode::Off,
                Mode::Starting,
                Mode::Pairing,
                Mode::Ready,
                Mode::Active,
                Mode::Failed,
            ] {
                app.solo.mode = mode;
                for view in [
                    View::Soloist,
                    View::Home,
                    View::Liked,
                    View::Search(String::new(), Kind::All),
                ] {
                    app.navigate(view, 0);
                    Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                        app.layout(c, 874, 590)
                    });
                    if app.solo.enabled() {
                        assert!(!app.targets.iter().any(|(_,action)|matches!(action,Action::Open(url) if url.starts_with("spotify:"))))
                    }
                }
            }
            app.solo.mode = Mode::Off;
            app.click((35, 122));
            assert_eq!(app.view, View::Search(String::new(), Kind::All));
            for v in [
                View::Search(String::new(), Kind::All),
                View::Liked,
                View::Lists,
                View::Account,
            ] {
                app.navigate(v, 0);
                Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                    app.layout(c, 874, 590)
                });
                assert!(!app.targets.is_empty());
            }
            let mut token = 0;
            let config = GdiplusStartupInput {
                GdiplusVersion: 1,
                ..Default::default()
            };
            assert_eq!(GdiplusStartup(&mut token, &config, null_mut()), 0);
            // A solid red 8x8 24-bit BMP lets us verify the actual cover pixels.
            let mut cover = [0u8; 246];
            cover[..2].copy_from_slice(b"BM");
            for (at, value) in [
                (2, 246),
                (10, 54),
                (14, 40),
                (18, 8),
                (22, 8),
                (26, 1),
                (28, 24),
                (34, 192),
            ] {
                cover[at] = value;
            }
            for pixel in cover[54..].as_chunks_mut::<3>().0 {
                pixel[2] = 255;
            }
            app.navigate(View::Lists, 0);
            app.connected = true;
            app.items = (0..10)
                .map(|i| Item {
                    title: format!("Liste {i}"),
                    artist: "Test".into(),
                    uri: i.to_string(),
                    art: "cover".into(),
                    ..Default::default()
                })
                .collect();
            app.covers.images.insert("cover".into(), Arc::from(cover));
            app.shelf.lists = app.items.clone();
            app.covers.profile_url = "profile".into();
            app.covers.images.insert("profile".into(), Arc::from(cover));
            app.covers.load(&app.items, true);
            app.view = View::Account;
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            assert_eq!(GetPixel(dc, 191, 37), rgb(0xff0000));
            assert_eq!(GetPixel(dc, 352, 145), rgb(0xff0000));
            assert_ne!(GetPixel(dc, 314, 107), rgb(0xff0000));
            assert!(matches!(
                app.hit((191, 37)),
                Some((_, Action::Go(View::Account)))
            ));
            app.covers.load_profile(String::new());
            assert!(app.covers.profile().is_none());
            let jpeg = jpeg_cover(Arc::from(cover)).unwrap();
            assert!(jpeg.starts_with(&[255, 216]) && jpeg.len() <= 192 * 1024);
            app.view = View::Lists;
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            assert_eq!(GetPixel(dc, 314, 119), rgb(0xff0000));
            assert_eq!(GetPixel(dc, 54, 234), rgb(0xff0000));
            app.scroll_shelf(2.);
            app.shelf.scroll.at = app.shelf.scroll.to;
            assert_eq!(app.scroll.to, 0.);
            let (tx, rx) = mpsc::sync_channel(8);
            app.web = tx;
            app.click((329, 132));
            assert_eq!(app.view, View::Lists);
            assert!(matches!(rx.try_recv(),Ok(Command::Play(uri)) if uri=="spotify:playlist:0"));
            app.click((650, 44));
            assert!(app.grid);
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            assert_eq!(GetPixel(dc, 354, 150), rgb(0xff0000));
            app.click((387, 190));
            assert_eq!(app.view, View::Lists);
            assert!(matches!(rx.try_recv(),Ok(Command::Play(uri)) if uri=="spotify:playlist:0"));
            assert_eq!((app.columns, app.capacity as i32), (4, 2));
            app.scroll.set(1);
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            assert!(matches!(app.hit((444,300)),Some((_,Action::Item(item))) if item.uri=="9"));
            app.click((560, 44));
            assert!(!app.grid);
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            // The last row ends exactly at the bottom, so the first one is cut.
            assert!(matches!(app.hit((314,100)),Some((_,Action::Item(item))) if item.uri=="3"));
            assert!(matches!(app.hit((314,140)),Some((_,Action::Item(item))) if item.uri=="4"));
            assert!(app
                .targets
                .iter()
                .all(|(r, a)| !matches!(a, Action::Item(_)) || (r.1 >= 92 && r.1 + r.3 <= 462)));
            app.click((314, 140));
            assert!(
                matches!(rx.try_recv(),Ok(Command::Browse(View::Playlist(list),0)) if list.title=="Liste 4")
            );
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            assert!(matches!(
                app.hit((421, 160)),
                Some((_, Action::Edit(Some(_))))
            ));
            assert!(matches!(app.hit((466, 160)), Some((_, Action::Delete(_)))));
            assert_eq!(GetPixel(dc, 336, 126), rgb(0xff0000));
            assert_eq!(app.shelf.scroll.at, 2.);
            assert!(
                matches!(app.hit((110,236)),Some((_,Action::Go(View::Playlist(item)))) if item.uri=="2")
            );
            if let Some(path) = std::env::var_os("SPOTIRUST_SHELF_BGRA") {
                GdiFlush();
                std::fs::write(
                    path,
                    std::slice::from_raw_parts(pixels.cast::<u8>(), 1044 * 697 * 4),
                )
                .unwrap();
            }
            assert!(
                matches!(app.hit((758,126)),Some((_,Action::Send(Command::Play(uri)))) if uri=="spotify:playlist:4")
            );
            assert!(
                matches!(app.hit((818,126)),Some((_,Action::ShufflePlaylist(uri))) if uri=="spotify:playlist:4")
            );
            app.loading = false;
            app.items = vec![Item {
                title: "Kıyı".into(),
                art: "album".into(),
                uri: "spotify:track:abc".into(),
                ..Default::default()
            }];
            app.track_covers
                .images
                .insert("album".into(), Arc::from(cover));
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            assert_eq!(GetPixel(dc, 355, 219), rgb(0xff0000));
            assert!(
                matches!(app.hit((813,217)),Some((_,Action::Send(Command::RemoveTrack{playlist,uri}))) if playlist=="4" && uri=="spotify:track:abc")
            );
            app.click((749, 217));
            assert!(matches!(rx.try_recv(),Ok(Command::Enqueue(uri)) if uri=="spotify:track:abc"));
            app.click((645, 526));
            assert!(app.queue.open);
            assert!(app.poll_queue(Instant::now()));
            assert!(matches!(rx.try_recv(), Ok(Command::Queue)));
            app.queue.update(app.items.clone());
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            if let Some(path) = std::env::var_os("SPOTIRUST_QUEUE_BGRA") {
                GdiFlush();
                std::fs::write(
                    path,
                    std::slice::from_raw_parts(pixels.cast::<u8>(), 1044 * 697 * 4),
                )
                .unwrap();
            }
            assert!(matches!(app.hit((749, 230)), Some((_, Action::QueuePanel))));
            assert_eq!(
                matches!(app.hit((760, 191)), Some((_, Action::Jam))),
                jam::available()
            );
            app.click((814, 190));
            assert!(!app.queue.open);
            app.navigate(View::Home, 0);
            app.shelf
                .merge_history((0..8).map(|i| i.to_string()).collect());
            app.history = vec![Item::default(); 2];
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            let buttons: Vec<_> = app
                .targets
                .iter()
                .filter(|(r, a)| r.0 >= layout::X && matches!(a, Action::Send(Command::Play(_))))
                .collect();
            assert_eq!(buttons.len(), 8);
            for (i, (r, _)) in buttons.into_iter().enumerate() {
                assert!(r.1 + r.3 <= 590 - 98);
                assert!(
                    matches!(app.hit((r.0+15,r.1+15)),Some((_,Action::Send(Command::Play(uri)))) if uri==format!("spotify:playlist:{i}"))
                );
            }
            if let Some(path) = std::env::var_os("SPOTIRUST_RECENT_BGRA") {
                GdiFlush();
                std::fs::write(
                    path,
                    std::slice::from_raw_parts(pixels.cast::<u8>(), 1044 * 697 * 4),
                )
                .unwrap();
            }
            app.click((82, 37));
            assert_eq!(app.view, View::Discover);
            app.history = [
                "Ada", "Atlas", "Deniz", "Lale", "Emre", "Ada", "Mavi", "Elif",
            ]
            .into_iter()
            .enumerate()
            .map(|(i, name)| Item {
                title: format!("Gece Yolculuğu {i}"),
                artist: name.into(),
                artists: vec![(name.to_owned(), name.to_owned())],
                uri: format!("spotify:track:{i}"),
                ..Default::default()
            })
            .collect();
            app.fetch_artist_profile(Instant::now());
            assert!(
                matches!(rx.try_recv(),Ok(Command::ArtistInfo(uri,name)) if uri=="spotify:artist:Ada" && name=="Ada")
            );
            let profile = Item {
                uri: "spotify:artist:Ada".into(),
                title: "Ada".into(),
                art: "portrait".into(),
                ..Default::default()
            };
            app.artist_profiles
                .insert((profile.uri.clone(), profile.title.clone()), Some(profile));
            app.track_covers
                .images
                .insert("portrait".into(), Arc::from(cover));
            Canvas::paint(dc, 1044, 697, Rect(0, 0, 1044, 697), &mut res, |c| {
                app.layout(c, 1044, 697)
            });
            assert!(matches!(
                app.hit((400, 130)),
                Some((_, Action::Go(View::Home)))
            ));
            assert_eq!(GetPixel(dc, 314, 283), rgb(0xff0000));
            assert!(
                matches!(app.hit((314,283)),Some((_,Action::Item(a))) if a.uri=="spotify:artist:Ada"&&a.art=="portrait")
            );
            assert!(
                matches!(app.hit((345,461)),Some((_,Action::Item(t))) if t.uri=="spotify:track:0")
            );
            if let Some(path) = std::env::var_os("SPOTIRUST_DISCOVER_BGRA") {
                GdiFlush();
                std::fs::write(
                    path,
                    std::slice::from_raw_parts(pixels.cast::<u8>(), 1044 * 697 * 4),
                )
                .unwrap();
            }
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            app.scroll.set(0);
            app.scroll_rows(1.4);
            app.scroll.at = app.scroll.to;
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            if let Some(path) = std::env::var_os("SPOTIRUST_SCROLLED_BGRA") {
                GdiFlush();
                std::fs::write(
                    path,
                    std::slice::from_raw_parts(pixels.cast::<u8>(), 1044 * 697 * 4),
                )
                .unwrap();
            }
            app.scroll_rows(50.);
            app.scroll.at = app.scroll.to;
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            assert!(app.targets.iter().any(
                |(_, a)| matches!(a,Action::Send(Command::Play(uri)) if uri=="spotify:playlist:7")
            ));
            let (web, requests) = mpsc::sync_channel(12);
            app.web = web;
            let search = View::Search("Ada".into(), Kind::All);
            app.navigate(search.clone(), 0);
            for (uri, y) in [
                ("spotify:artist:abc", 158),
                ("spotify:album:rec", 204),
                ("spotify:track:xyz", 204),
            ] {
                app.items = vec![Item {
                    title: "Ada".into(),
                    uri: uri.into(),
                    ..Default::default()
                }];
                Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                    app.layout(c, 874, 590)
                });
                if y == 158 {
                    assert!(matches!(
                        app.hit((472, 105)),
                        Some((_, Action::Filter(Kind::Artist)))
                    ));
                }
                app.click((380, y));
            }
            assert!(matches!(app.view, View::Album(_)));
            assert!(requests.try_iter().any(|v|matches!(v,Command::PlayInList(album,song) if album=="spotify:album:rec"&&song=="spotify:track:xyz")));
            app.act(Action::Back);
            assert!(matches!(app.view, View::Artist(_)));
            app.act(Action::Back);
            assert_eq!(app.view, search);
            app.player = Some(Player {
                item: Item {
                    title: "Kıyı".into(),
                    album: "Gece".into(),
                    album_id: "rec".into(),
                    artist: "Ada, Mavi".into(),
                    artists: vec![("ada".into(), "Ada".into()), ("mavi".into(), "Mavi".into())],
                    ..Default::default()
                },
                ..Default::default()
            });
            Canvas::paint(dc, 874, 590, Rect(0, 0, 874, 590), &mut res, |c| {
                app.layout(c, 874, 590)
            });
            assert!(matches!(
                app.hit((40, 535)),
                Some((_, Action::Go(View::Home)))
            ));
            app.click((95, 526));
            assert!(matches!(&app.view,View::Album(a) if a.uri=="spotify:album:rec"));
            app.click((95, 550));
            assert!(matches!(&app.view,View::Artist(a) if a.uri=="spotify:artist:ada"));
            app.click((130, 550));
            assert!(matches!(&app.view,View::Artist(a) if a.uri=="spotify:artist:mavi"));
            app.history.clear();
            app.disconnect();
            for playing in [false, true] {
                app.player = Some(Player {
                    playing,
                    ..Default::default()
                });
                for (w, h) in [(874, 590), (1044, 697)] {
                    Canvas::paint(dc, w, h, Rect(0, 0, w, h), &mut res, |c| {
                        app.layout(c, w, h)
                    });
                    GdiFlush();
                    let (mut area, mut sx, mut sy) = (0, 0, 0);
                    for dx in -11..=11 {
                        for dy in -11..=11 {
                            let green = (GetPixel(dc, w / 2 + dx, h - 64 + dy) >> 8) & 255;
                            let weight = 248 - green as i32;
                            area += weight;
                            sx += dx * weight;
                            sy += dy * weight;
                        }
                    }
                    assert!(
                        area > 20000 && sx.abs() * 2 < area && sy.abs() * 2 < area,
                        "playing={playing}: {sx},{sy} / {area}"
                    );
                }
            }
            res.prune_images();
            GdiplusShutdown(token);
            app.view = View::Home;
            app.player = Some(Player {
                item: Item {
                    title: "Gece Yolculuğu".into(),
                    artist: "Mavi Frekans".into(),
                    duration: 224000,
                    ..Default::default()
                },
                playing: true,
                shuffle: true,
                repeat: Repeat::Context,
                position: 78000,
                volume: Some(65),
                device: "Spotirust".into(),
                ..Default::default()
            });
            app.updated = Instant::now();
            Canvas::paint(dc, 1044, 697, Rect(0, 0, 1044, 697), &mut res, |c| {
                app.layout(c, 1044, 697)
            });
            assert!(matches!(
                app.hit((414, 633)),
                Some((_, Action::Send(Command::Shuffle(false))))
            ));
            assert!(matches!(
                app.hit((630, 633)),
                Some((_, Action::Send(Command::Repeat(Repeat::Track))))
            ));
            assert!(matches!(app.hit((968, 664)), Some((_, Action::Volume))));
            assert_eq!(GetPixel(dc, 968, 660), rgb(GREEN));
            assert!(matches!(app.hit((676, 633)), Some((_, Action::AddTrack))));
            app.mini = true;
            app.queue.update(vec![Item {
                title: "Bir Sonraki Şarkı".into(),
                ..Default::default()
            }]);
            app.radio_start = Instant::now() - Duration::from_millis(550);
            Canvas::paint(dc, 600, 162, Rect(0, 0, 600, 162), &mut res, |c| {
                app.layout(c, 600, 162)
            });
            assert!(matches!(app.hit((540, 132)), Some((_, Action::Mini))));
            assert!(matches!(app.hit((79, 130)), Some((_, Action::Volume))));
            assert!(matches!(
                app.hit((79, 147)),
                Some((_, Action::Transparency))
            ));
            assert_eq!(GetPixel(dc, 70, 130), rgb(0x39dfff));
            let custom = Theme(
                [0x24142a, 0xff8899, 0xffeeee, 0xff7733],
                MiniTheme::Classic,
                MiniTheme::Classic,
            );
            app.apply_theme(custom);
            Canvas::paint(dc, 600, 162, Rect(0, 0, 600, 162), &mut res, |c| {
                app.layout(c, 600, 162)
            });
            assert_eq!(GetPixel(dc, 70, 130), rgb(custom.0[3]));
            app.apply_theme(Theme::default());
            Canvas::paint(dc, 600, 162, Rect(0, 0, 600, 162), &mut res, |c| {
                app.layout(c, 600, 162)
            });
            assert!(matches!(
                app.hit((67, 81)),
                Some((_, Action::Send(Command::Toggle)))
            ));
            assert!(matches!(
                app.hit((350, 132)),
                Some((_, Action::Send(Command::Shuffle(false))))
            ));
            assert!(matches!(
                app.hit((392, 132)),
                Some((_, Action::Send(Command::Repeat(Repeat::Track))))
            ));
            assert!(matches!(app.hit((470, 132)), Some((_, Action::AddTrack))));
            assert!(matches!(app.hit((550, 132)), Some((_, Action::Mini))));
            assert!(matches!(app.hit((300, 98)), Some((_, Action::Seek))));
            if let Some(path) = std::env::var_os("SPOTIRUST_RADIO_BGRA") {
                GdiFlush();
                std::fs::write(
                    path,
                    std::slice::from_raw_parts(pixels.cast::<u8>(), 1044 * 697 * 4),
                )
                .unwrap();
            }
            let mut frame = |level, playing| {
                app.meter.levels = [level; spectrum::BANDS];
                app.player.as_mut().unwrap().playing = playing;
                Canvas::paint(dc, 600, 162, Rect(0, 0, 600, 162), &mut res, |c| {
                    app.layout(c, 600, 162)
                });
                GdiFlush();
                let pixels = std::slice::from_raw_parts(pixels.cast::<u32>(), 1044 * 697);
                (40..92)
                    .flat_map(|y| pixels[1044 * y + 430..1044 * y + 570].iter().copied())
                    .collect::<Vec<_>>()
            };
            assert_ne!(frame(0., true), frame(0.9, true));
            assert_eq!(frame(0., true), frame(0.9, false));
            app.act(Action::MiniTheme(MiniTheme::Winamp));
            Canvas::paint(dc, 600, 162, Rect(0, 0, 600, 162), &mut res, |c| {
                app.layout(c, 600, 162)
            });
            assert!(matches!(
                app.hit((70, 133)),
                Some((_, Action::Send(Command::Toggle)))
            ));
            assert!(matches!(app.hit((280, 105)), Some((_, Action::Seek))));
            if let Some(path) = std::env::var_os("SPOTIRUST_WINAMP_BGRA") {
                GdiFlush();
                std::fs::write(
                    path,
                    std::slice::from_raw_parts(pixels.cast::<u8>(), 1044 * 697 * 4),
                )
                .unwrap();
            }
            app.act(Action::MiniTheme(MiniTheme::Spider));
            app.player.as_mut().unwrap().playing = true;
            app.updated = Instant::now();
            app.meter.levels = std::array::from_fn(|i| 0.45 + 0.3 * (i as f32 * 0.7).sin());
            Canvas::paint(dc, 600, 162, Rect(0, 0, 600, 162), &mut res, |c| {
                app.layout(c, 600, 162)
            });
            assert!(matches!(
                app.hit((285, 131)),
                Some((_, Action::Send(Command::Toggle)))
            ));
            assert!(matches!(app.hit((320, 92)), Some((_, Action::Seek))));
            assert!(matches!(app.hit((485, 123)), Some((_, Action::Volume))));
            assert!(matches!(
                app.hit((485, 142)),
                Some((_, Action::Transparency))
            ));
            assert!(matches!(app.hit((566, 131)), Some((_, Action::Mini))));
            assert!(app.hit((55, 30)).is_none());
            if let Some(path) = std::env::var_os("SPOTIRUST_SPIDER_BGRA") {
                GdiFlush();
                std::fs::write(
                    path,
                    std::slice::from_raw_parts(pixels.cast::<u8>(), 1044 * 697 * 4),
                )
                .unwrap();
            }
            app.player.as_mut().unwrap().playing = false;
            app.act(Action::MiniTheme(MiniTheme::Dolphins));
            let mut dolphin_frame = |ms| {
                app.player.as_mut().unwrap().position = ms;
                Canvas::paint(dc, 600, 162, Rect(0, 0, 600, 162), &mut res, |c| {
                    app.layout(c, 600, 162)
                });
                GdiFlush();
                let data = std::slice::from_raw_parts(pixels.cast::<u32>(), 1044 * 697);
                (41..91)
                    .flat_map(|y| data[1044 * y + 372..1044 * y + 572].iter().copied())
                    .collect::<Vec<_>>()
            };
            assert_ne!(dolphin_frame(78150), dolphin_frame(78500));
            assert!(matches!(
                app.hit((55, 63)),
                Some((_, Action::Send(Command::Toggle)))
            ));
            assert!(matches!(app.hit((564, 140)), Some((_, Action::Mini))));
            assert!(matches!(
                app.hit((568, 35)),
                Some((_, Action::Send(Command::Next)))
            ));
            assert!(matches!(
                app.hit((568, 91)),
                Some((_, Action::Send(Command::Previous)))
            ));
            assert!(matches!(app.hit((93, 131)), Some((_, Action::Volume))));
            assert!(matches!(
                app.hit((93, 148)),
                Some((_, Action::Transparency))
            ));
            assert!(matches!(app.hit((300, 110)), Some((_, Action::Seek))));
            if let Some(path) = std::env::var_os("SPOTIRUST_DOLPHINS_BGRA") {
                std::fs::write(
                    path,
                    std::slice::from_raw_parts(pixels.cast::<u8>(), 1044 * 697 * 4),
                )
                .unwrap();
            }
            for dpi in [120, 144, 168, 192, 240, 288] {
                let scale = display_scale(dpi, true);
                let (w, h) = (scale.px(MINI.0), scale.px(MINI.1));
                info.bmiHeader.biWidth = w;
                info.bmiHeader.biHeight = -h;
                let scaled =
                    CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
                assert!(!scaled.is_null());
                SelectObject(dc, scaled);
                Canvas::paint(dc, w, h, Rect(0, 0, w, h), &mut res, |c| {
                    c.scale = scale;
                    app.layout(c, MINI.0, MINI.1)
                });
                assert_eq!(GetPixel(dc, scale.px(79), scale.px(131)), rgb(0x39dfff));
                assert_eq!(GetPixel(dc, 0, 0), rgb(0xe3ebef));
                assert!(matches!(
                    app.hit((scale.logical(w / 2), scale.logical(scale.px(110)))),
                    Some((_, Action::Seek))
                ));
                if dpi == 192 {
                    if let Some(path) = std::env::var_os("SPOTIRUST_HIDPI_BGRA") {
                        GdiFlush();
                        std::fs::write(
                            path,
                            std::slice::from_raw_parts(pixels.cast::<u8>(), (w * h * 4) as usize),
                        )
                        .unwrap();
                    }
                }
                app.act(Action::MiniTheme(MiniTheme::Classic));
                Canvas::paint(dc, w, h, Rect(0, 0, w, h), &mut res, |c| {
                    c.scale = scale;
                    app.layout(c, MINI.0, MINI.1)
                });
                assert_eq!(GetPixel(dc, w - 1, 0), rgb(0x78818c));
                assert!(matches!(app.hit((300, 98)), Some((_, Action::Seek))));
                app.act(Action::MiniTheme(MiniTheme::Spider));
                Canvas::paint(dc, w, h, Rect(0, 0, w, h), &mut res, |c| {
                    c.scale = scale;
                    app.layout(c, MINI.0, MINI.1)
                });
                for (x, action) in [
                    (242, Command::Previous),
                    (285, Command::Toggle),
                    (330, Command::Next),
                ] {
                    let point = (scale.logical(scale.px(x)), scale.logical(scale.px(130)));
                    assert!(
                        matches!(app.hit(point),Some((_,Action::Send(cmd))) if std::mem::discriminant(&cmd)==std::mem::discriminant(&action))
                    );
                }
                app.act(Action::MiniTheme(MiniTheme::Dolphins));
                SelectObject(dc, bmp);
                DeleteObject(scaled);
            }
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
        }
    }
}
