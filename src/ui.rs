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
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

mod keyboard;
mod layout;
use soloist::{Event, Mode, Port, Request};
use windows_sys::Win32::UI::Controls::{EM_SETLIMITTEXT, EM_SETPASSWORDCHAR, EM_SETSEL};
#[derive(Clone, Debug)]
enum Action {
    Go(View),
    Send(Command),
    Open(String),
    Submit,
    InstallSoloist,
    SelectSoloist,
    DisableSoloist,
    RetrySoloist,
    Mini,
    Cancel,
    Seek,
    Volume,
    Page(u32),
    Grid(bool),
    Item(Item),
}
#[derive(Default)]
struct PlaylistCovers {
    images: std::collections::HashMap<String, Arc<[u8]>>,
    pending: Option<mpsc::Receiver<(String, Arc<[u8]>)>>,
}
impl PlaylistCovers {
    fn load(&mut self, items: &[Item]) {
        let mut urls = Vec::new();
        for item in items {
            if !item.art.is_empty() && !urls.contains(&item.art) {
                urls.push(item.art.clone());
            }
        }
        self.images.retain(|url, _| urls.contains(url));
        urls.retain(|url| !self.images.contains_key(url));
        self.pending = None;
        if urls.is_empty() {
            return;
        }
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
struct App {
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
    saved: bool,
    login: bool,
    poll_pending: bool,
    next_poll: Instant,
    updated: Instant,
    last_draw: u32,
    player: Option<Player>,
    history: Vec<Item>,
    view: View,
    items: Vec<Item>,
    covers: PlaylistCovers,
    grid: bool,
    columns: usize,
    more: bool,
    offset: u32,
    scroll: usize,
    capacity: usize,
    loading: bool,
    notice: Option<(String, Instant)>,
    mini: bool,
    normal: RECT,
    targets: Vec<(Rect, Action)>,
    mouse: (i32, i32),
    window: HWND,
    edit: HWND,
    edit_view: Option<View>,
    edit_rect: Option<Rect>,
    client_id: String,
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
            saved: false,
            login: false,
            poll_pending: false,
            next_poll: now,
            updated: now,
            last_draw: 0,
            player: None,
            history: vec![],
            view: View::Home,
            items: vec![],
            covers: PlaylistCovers::default(),
            grid: false,
            columns: 1,
            more: false,
            offset: 0,
            scroll: 0,
            capacity: 0,
            loading: false,
            notice: None,
            mini: false,
            normal: RECT::default(),
            targets: vec![],
            mouse: (-1, -1),
            window,
            edit,
            edit_view: None,
            edit_rect: None,
            client_id: std::env::var("SPOTIFY_CLIENT_ID")
                .ok()
                .filter(|v| auth::valid_client(v))
                .unwrap_or_default(),
        }
    }
    fn tell(&mut self, msg: impl Into<String>) {
        self.notice = Some((msg.into(), Instant::now() + Duration::from_secs(5)));
    }
    fn send(&mut self, cmd: Command) -> bool {
        if self.solo.enabled()
            && !matches!(
                cmd,
                Command::Restore | Command::Login(_) | Command::Logout | Command::Browse(..)
            )
        {
            if !self.solo.mode.paired() {
                self.tell("Soloist ekranında kurulumu ve eşleştirmeyi tamamla.");
                return false;
            }
            if self.solo.tx.try_send(Request::Control(cmd)).is_err() {
                self.tell("Soloist şu anda meşgul.");
                return false;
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
    fn navigate(&mut self, view: View, offset: u32) {
        self.covers.pending = None;
        self.columns = 1;
        self.items.clear();
        self.more = false;
        self.offset = offset;
        self.scroll = 0;
        self.view = view;
        self.loading = self.connected
            && match &self.view {
                View::Liked | View::Lists | View::Playlist(..) => true,
                View::Search(q) => !q.is_empty(),
                _ => false,
            }
            && self.send(Command::Browse(self.view.clone(), offset));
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
                Event::Saved(v) => self.solo.saved = v,
                Event::Notice(msg) => {
                    self.solo.problem = msg.clone();
                    self.tell(msg)
                }
                Event::Mode(mode) => {
                    if self.solo.mode != mode {
                        if !mode.paired() || !self.solo.mode.paired() {
                            self.player = None;
                            self.history.clear();
                        }
                        self.poll_pending = false;
                        self.next_poll = Instant::now();
                        self.solo.mode = mode;
                        self.solo.problem.clear();
                        self.notice = None;
                        if mode == Mode::Pairing && self.view == View::Home {
                            self.navigate(View::Soloist, 0)
                        }
                        if mode == Mode::Off {
                            self.installed_digest = None;
                            self.solo.path = None
                        }
                    }
                }
                Event::Player(mut p) => {
                    if let (Some(old), Some(new)) = (&self.player, &mut p) {
                        if new.item.art == old.item.art {
                            new.cover = old.cover.clone()
                        }
                    }
                    if let Some(player) = &p {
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
        self.covers = PlaylistCovers::default();
        self.connected = false;
        self.profile.clear();
        self.saved = false;
        self.history.clear();
        if !self.solo.enabled() {
            self.player = None;
        }
        self.poll_pending = false;
        self.next_poll = Instant::now();
        self.navigate(View::Account, 0);
    }
    fn show_login(&self) -> bool {
        !self.connected && !self.login && !self.restoring && self.retry_at.is_none()
    }
    fn tick(&mut self) -> bool {
        let now = Instant::now();
        let mut dirty = self.solo_events();
        if let Some(rx) = &self.covers.pending {
            for (url, data) in rx.try_iter() {
                self.covers.images.insert(url, data);
                dirty |= self.view == View::Lists;
            }
        }
        while let Ok((remote, cmd, outcome, saved)) = self.inbox.try_recv() {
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
                if self.solo.enabled()
                    && !matches!(
                        cmd,
                        Command::Restore
                            | Command::Login(_)
                            | Command::Logout
                            | Command::Browse(..)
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
                    if *view != self.view || n != self.offset {
                        continue;
                    }
                    self.loading = false
                }
            }
            dirty |= !matches!(outcome, Ok(Reply::Player(None)));
            match outcome {
                Ok(Reply::Player(value)) => {
                    if let Some(p) = &value {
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
                    if self.view == View::Lists {
                        self.covers.load(&p.items);
                    }
                    self.items = p.items;
                    self.more = p.more;
                }
                Ok(Reply::Expired(id)) => {
                    self.client_id = id;
                    self.restoring = false;
                    self.retry_at = None;
                    self.disconnect();
                    self.tell("Spotify izni sona erdi. Hesabını yeniden bağla.");
                }
                Ok(Reply::NoAccount) => {
                    if self.view == View::Home && !self.solo.enabled() && self.player.is_none() {
                        self.navigate(View::Account, 0);
                    }
                }
                Ok(Reply::Offline(name)) => {
                    self.profile = name;
                    self.retry_at = Some(now + Duration::from_secs(30));
                    self.tell("Kayıtlı hesaba ulaşılamadı. Otomatik olarak tekrar denenecek.");
                }
                Ok(Reply::Disconnected) => {
                    self.retry_at = None;
                    self.client_id.clear();
                    self.disconnect();
                    self.tell("Hesap bağlantısı kesildi. Yerel oturum silindi.");
                }
                Ok(Reply::Connected(name)) => {
                    self.connected = true;
                    self.profile = name;
                    if !self.solo.enabled() {
                        self.player = None;
                        self.history.clear();
                    }
                    self.poll_pending = false;
                    if matches!(cmd, Command::Login(_)) {
                        self.navigate(View::Home, 0);
                    } else if matches!(self.view, View::Liked | View::Lists | View::Search(_)) {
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
                    } else {
                        "İşlem başarısız. Spotify bağlantını kontrol et.".into()
                    };
                    self.tell(message);
                }
            }
        }
        if !self.restoring && self.retry_at.is_some_and(|t| now >= t) {
            self.restoring = self.send(Command::Restore);
            dirty = true;
        }
        if !self.restoring && !self.solo.enabled() && !self.poll_pending && now >= self.next_poll {
            self.poll_pending = self.send(Command::Poll);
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
    fn search(&mut self, q: String) {
        if q.is_empty() {
            self.tell("Şarkı veya sanatçı adı gir.");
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
            self.navigate(View::Search(q), 0)
        } else if let Ok(term) = auth::encode(&q) {
            self.launch(&format!("spotify:search:{term}"))
        }
    }
    fn act(&mut self, action: Action) {
        self.notice = None;
        match action {
            Action::Go(v) => self.navigate(v, 0),
            Action::Page(n) => self.navigate(self.view.clone(), n),
            Action::Grid(grid) => {
                self.scroll *= self.columns;
                self.columns = 1;
                self.grid = grid;
            }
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
            Action::Submit => match self.view {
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
                    let id = self.input();
                    if !auth::valid_client(&id) {
                        self.tell("Spotify Dashboard'daki 32 karakterli Client ID değerini gir.");
                        return;
                    }
                    self.cancel.store(false, Ordering::Relaxed);
                    self.client_id = id.clone();
                    self.login = self.send(Command::Login(id));
                }
                View::Search(_) => self.search(self.input()),
                _ => {}
            },
            Action::Item(item) => {
                if self.view == View::Lists {
                    self.navigate(View::Playlist(item.uri, item.title), 0)
                } else if (self.connected || self.solo.enabled()) && !item.uri.is_empty() {
                    self.send(Command::Play(item.uri));
                } else {
                    self.search(format!("{} {}", item.title, item.artist))
                }
            }
            Action::Seek | Action::Volume => {}
        }
    }

    fn toggle_mini(&mut self) {
        unsafe {
            if self.mini {
                let r = self.normal;
                self.mini = false;
                SetWindowPos(
                    self.window,
                    HWND_NOTOPMOST,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    0,
                );
            } else {
                if IsZoomed(self.window) != 0 {
                    ShowWindow(self.window, SW_RESTORE);
                }
                GetWindowRect(self.window, &mut self.normal);
                self.mini = true;
                SetWindowPos(self.window, HWND_TOPMOST, 0, 0, 486, 142, SWP_NOMOVE);
            }
        }
    }
    fn click(&mut self, point: (i32, i32)) {
        if let Some((r, mut action)) = self.hit(point) {
            let ratio = ((point.0 - r.0) as f64 / (r.2 - 1).max(1) as f64).clamp(0., 1.);
            match action {
                Action::Seek => {
                    if let Some(p) = &self.player {
                        action = Action::Send(Command::Seek(
                            (ratio * p.item.duration.saturating_sub(1) as f64) as u32,
                        ))
                    }
                }
                Action::Volume => {
                    action = Action::Send(Command::Volume((ratio * 100.).round() as u32))
                }
                _ => {}
            }
            self.act(action)
        }
    }
    fn hit(&self, point: (i32, i32)) -> Option<(Rect, Action)> {
        self.targets
            .iter()
            .rev()
            .find(|(r, _)| r.contains(point))
            .cloned()
    }
    fn sync_edit(&mut self, w: i32) {
        let rect = match self.view {
            View::Soloist if !self.mini && matches!(self.solo.mode, Mode::Off | Mode::Failed) => {
                Some(Rect(273, 285, w - 512, 24))
            }
            View::Account if self.show_login() && !self.mini => Some(Rect(276, 231, w - 484, 24)),
            View::Search(_) if !self.mini => Some(Rect(256, 106, w - 466, 24)),
            _ => None,
        };
        unsafe {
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
                        View::Search(q) => q,
                        View::Soloist => "",
                        _ => &self.client_id,
                    };
                    SetWindowTextW(self.edit, wide(value).as_ptr());
                    SetFocus(self.edit);
                    SendMessageW(self.edit, EM_SETSEL, 0, -1);
                    self.edit_view = Some(self.view.clone());
                }
            } else if self.edit_rect.is_some() {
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
unsafe fn size(window: HWND) -> (i32, i32) {
    let mut rect = RECT::default();
    GetClientRect(window, &mut rect);
    (rect.right, rect.bottom)
}

unsafe extern "system" fn event(window: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_GETMINMAXINFO => {
            let info = &mut *(lp as *mut MINMAXINFO);
            info.ptMinTrackSize = POINT { x: 486, y: 142 };
            let full = STATE.with(|cell| {
                cell.try_borrow()
                    .is_ok_and(|s| s.as_ref().is_some_and(|(a, _)| !a.mini))
            });
            if full {
                info.ptMinTrackSize = POINT { x: 890, y: 630 };
            }
            return 0;
        }
        WM_COMMAND if (wp >> 16) as u16 == EN_CHANGE as u16 => {
            keyboard::text_changed();
            return 0;
        }
        WM_CTLCOLOREDIT => {
            let dc = wp as HDC;
            SetTextColor(dc, rgb(INK));
            SetBkColor(dc, rgb(INPUT));
            SetDCBrushColor(dc, rgb(INPUT));
            return GetStockObject(DC_BRUSH) as LRESULT;
        }
        _ => {}
    }
    // Native child controls can re-enter this callback during SetFocus/SetWindowPos.
    let handled = STATE.with(|cell| {
        let mut state = cell.try_borrow_mut().ok()?;
        let (app, res) = state.as_mut()?;
        let point = ((lp as i16) as i32, ((lp >> 16) as i16) as i32);
        let (w, h) = size(window);
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(window, &mut ps);
                Canvas::paint(dc, w, h, res, |c| app.layout(c, w, h));
                EndPaint(window, &ps);
                return Some(0);
            }
            WM_TIMER => {
                if IsIconic(window) != 0 {
                    app.solo_events();
                    return Some(0);
                }
                if !app.tick() {
                    return Some(0);
                }
                res.prune_images();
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
            WM_LBUTTONUP => {
                SetFocus(window);
                app.click(point);
            }
            WM_MOUSEWHEEL => {
                let n = if app.view == View::Home {
                    app.history.len().saturating_sub(1)
                } else {
                    app.items.len().div_ceil(app.columns)
                };
                let steps =
                    -((wp >> 16) as i16 as isize).signum() * if app.columns > 1 { 1 } else { 2 };
                app.scroll = app
                    .scroll
                    .saturating_add_signed(steps)
                    .min(n.saturating_sub(app.capacity));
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
                    VK_ESCAPE => app.navigate(View::Home, 0),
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
                        if matches!(app.view, View::Search(_)) {
                            SetFocus(app.edit);
                            SendMessageW(app.edit, EM_SETSEL, 0, -1);
                        } else {
                            app.navigate(View::Search(String::new()), 0);
                        }
                    }
                    VK_M if ctrl => app.toggle_mini(),
                    _ => return None,
                }
            }
            _ => return None,
        }
        app.sync_edit(size(window).0);
        InvalidateRect(window, null(), 0);
        Some(0)
    });
    handled.unwrap_or_else(|| DefWindowProcW(window, msg, wp, lp))
}

pub fn run() {
    unsafe {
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
        let wc = WNDCLASSW {
            lpfnWndProc: Some(event),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Spotirust").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1060,
            736,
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
        SendMessageW(edit, WM_SETFONT, res.font(17, 400) as usize, 0);
        SendMessageW(edit, EM_SETLIMITTEXT, 256, 0);
        let mut app = App::new(hwnd, edit);
        app.restoring = app.send(Command::Restore);
        STATE.with(|s| s.replace(Some((app, res))));
        SetTimer(hwnd, 1, 200, None);
        ShowWindow(hwnd, SW_SHOWNORMAL);
        let mut message = MSG::default();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            if message.hwnd == edit
                && message.message == WM_KEYDOWN
                && keyboard::handle(hwnd, edit, message.wParam as u16)
            {
                continue;
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        STATE.with(|s| s.replace(None));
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
            Ok(Reply::Connected("Ada".into())),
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
            Canvas::paint(dc, 1044, 697, &mut res, |c| app.layout(c, 1044, 697));
            GdiFlush();
            assert!(app.hit((38, 140)).is_some());
            if let Some(path) = std::env::var_os("SPOTIRUST_PREVIEW_BGRA") {
                std::fs::write(
                    path,
                    std::slice::from_raw_parts(pixels.cast::<u8>(), 1044 * 697 * 4),
                )
                .unwrap();
            }
            app.click((62, 382));
            assert_eq!(app.view, View::Soloist);
            Canvas::paint(dc, 1044, 697, &mut res, |c| app.layout(c, 1044, 697));
            GdiFlush();
            assert!(matches!(
                app.hit((300, 180)),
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
            Canvas::paint(dc, 1044, 697, &mut res, |c| app.layout(c, 1044, 697));
            assert!(app.hit((300, 180)).is_none());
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
                    View::Search(String::new()),
                ] {
                    app.navigate(view, 0);
                    Canvas::paint(dc, 874, 590, &mut res, |c| app.layout(c, 874, 590));
                    if app.solo.enabled() {
                        assert!(!app.targets.iter().any(|(_,action)|matches!(action,Action::Open(url) if url.starts_with("spotify:"))))
                    }
                }
            }
            app.solo.mode = Mode::Off;
            app.click((57, 190));
            assert_eq!(app.view, View::Search(String::new()));
            for v in [
                View::Search(String::new()),
                View::Liked,
                View::Lists,
                View::Account,
            ] {
                app.navigate(v, 0);
                Canvas::paint(dc, 874, 590, &mut res, |c| app.layout(c, 874, 590));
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
            for pixel in cover[54..].chunks_exact_mut(3) {
                pixel[2] = 255;
            }
            app.navigate(View::Lists, 0);
            app.connected = true;
            app.items = (0..10)
                .map(|i| Item {
                    title: format!("Liste {i}"),
                    uri: i.to_string(),
                    art: "cover".into(),
                    ..Default::default()
                })
                .collect();
            app.covers.images.insert("cover".into(), Arc::from(cover));
            Canvas::paint(dc, 874, 590, &mut res, |c| app.layout(c, 874, 590));
            assert_eq!(GetPixel(dc, 262, 119), rgb(0xff0000));
            app.click((650, 44));
            assert!(app.grid);
            Canvas::paint(dc, 874, 590, &mut res, |c| app.layout(c, 874, 590));
            assert_eq!(GetPixel(dc, 304, 150), rgb(0xff0000));
            assert_eq!((app.columns, app.capacity), (4, 2));
            app.scroll = 1;
            Canvas::paint(dc, 874, 590, &mut res, |c| app.layout(c, 874, 590));
            assert!(matches!(app.hit((444,300)),Some((_,Action::Item(item))) if item.uri=="9"));
            app.click((560, 44));
            assert!(!app.grid);
            Canvas::paint(dc, 874, 590, &mut res, |c| app.layout(c, 874, 590));
            assert!(matches!(app.hit((262,119)),Some((_,Action::Item(item))) if item.uri=="4"));
            app.disconnect();
            res.prune_images();
            GdiplusShutdown(token);
            app.mini = true;
            Canvas::paint(dc, 470, 103, &mut res, |c| app.layout(c, 470, 103));
            assert!(matches!(app.hit((430, 45)), Some((_, Action::Mini))));
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
        }
    }
}
