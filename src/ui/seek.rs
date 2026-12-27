//! Dragging the progress bar. The player hears about it once, on release.
use super::*;

/// How long reports from before a seek are not believed.
const HOLD: Duration = Duration::from_secs(3);
/// A report this close to the new position shows that the seek arrived.
const NEAR: u32 = 2000;

fn same(song: &Item, p: &Player) -> bool {
    song.uri == p.item.uri && song.title == p.item.title && song.duration == p.item.duration
}

/// The position under `x` on a bar. Points outside it give its ends.
pub(super) fn value_at(bar: Rect, x: i32, duration: u32) -> u32 {
    let ratio = ((x - bar.0) as f64 / (bar.2 - 1).max(1) as f64).clamp(0., 1.);
    (ratio * duration.saturating_sub(1) as f64) as u32
}

struct Drag {
    song: Item,
    bar: Rect,
    at: u32,
    /// The song or the window changed. The release is still swallowed.
    abandoned: bool,
}
struct Sent {
    song: Item,
    at: u32,
    since: Instant,
    /// `App::updated` as we left it. Any other value is a new report.
    stamp: Instant,
}
#[derive(Default)]
pub(super) struct Seek {
    drag: Option<Drag>,
    sent: Option<Sent>,
}
impl Seek {
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    /// What the bar and the clock show in place of the player's position.
    pub fn preview(&self, p: &Player, pos: u32) -> u32 {
        self.drag
            .as_ref()
            .filter(|d| !d.abandoned && same(&d.song, p))
            .map_or(pos, |d| d.at)
    }
    pub fn abandon(&mut self) {
        if let Some(d) = &mut self.drag {
            d.abandoned = true;
        }
    }
    /// Ends the drag without seeking.
    pub fn cancel(&mut self) {
        self.drag = None;
    }
    /// Another command now decides the position.
    pub fn forget(&mut self) {
        self.sent = None;
    }
}

impl App {
    /// False when there is nothing to drag, or a Jam guest may not seek.
    pub(super) fn begin_seek(&mut self, bar: Rect, x: i32) -> bool {
        if self.jam.blocks(&Command::Seek(0)) {
            return false;
        }
        let Some(p) = self.player.as_ref().filter(|p| p.item.duration > 0) else {
            return false;
        };
        self.seek.drag = Some(Drag {
            song: p.item.clone(),
            bar,
            at: value_at(bar, x, p.item.duration),
            abandoned: false,
        });
        true
    }
    pub(super) fn drag_seek(&mut self, x: i32) {
        if let Some(d) = &mut self.seek.drag {
            d.at = value_at(d.bar, x, d.song.duration);
        }
    }
    pub(super) fn finish_seek(&mut self, x: i32) {
        self.drag_seek(x);
        let Some(d) = self.seek.drag.take() else {
            return;
        };
        if d.abandoned || !self.player.as_ref().is_some_and(|p| same(&d.song, p)) {
            return;
        }
        self.notice = None;
        if !self.send(Command::Seek(d.at)) {
            return;
        }
        if let Some(p) = &mut self.player {
            p.position = d.at;
            self.updated = Instant::now();
            self.seek.sent = Some(Sent {
                song: d.song,
                at: d.at,
                since: self.updated,
                stamp: self.updated,
            });
        }
    }
    /// Runs after the replies: drops a drag whose song is gone, and keeps the
    /// bar from jumping back when a report predates the seek. True if it did.
    pub(super) fn seek_tick(&mut self) -> bool {
        if let Some(d) = &self.seek.drag {
            if !self.player.as_ref().is_some_and(|p| same(&d.song, p)) {
                self.seek.abandon();
            }
        }
        let Some(sent) = &mut self.seek.sent else {
            return false;
        };
        let Some(p) = self.player.as_mut().filter(|p| same(&sent.song, p)) else {
            self.seek.sent = None;
            return false;
        };
        if sent.since.elapsed() >= HOLD {
            self.seek.sent = None;
            return false;
        }
        if self.updated == sent.stamp {
            return false;
        }
        let passed = if p.playing {
            sent.since.elapsed().as_millis() as u32
        } else {
            0
        };
        let expected = sent.at.saturating_add(passed).min(p.item.duration);
        if p.progress(self.updated).abs_diff(expected) < NEAR {
            self.seek.sent = None;
            return false;
        }
        p.position = expected;
        self.updated = Instant::now();
        sent.stamp = self.updated;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::Resources;

    fn player(uri: &str, position: u32) -> Player {
        Player {
            item: Item {
                uri: uri.into(),
                duration: 200_000,
                ..Default::default()
            },
            position,
            ..Default::default()
        }
    }
    fn app(window: HWND) -> (App, mpsc::Receiver<Command>) {
        let mut app = App::new(window, null_mut());
        let (tx, rx) = mpsc::sync_channel(8);
        app.local = tx;
        app.solo.mode = Mode::Off;
        app.player = Some(player("a", 20_000));
        (app, rx)
    }
    /// Draws the screen and returns its progress bar.
    fn bar(app: &mut App, w: i32, h: i32) -> Rect {
        unsafe {
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(dc, bitmap);
            let mut res = Resources::default();
            Canvas::paint(dc, w, h, Rect(0, 0, w, h), &mut res, |c| {
                app.layout(c, w, h)
            });
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
        }
        app.targets
            .iter()
            .find(|(_, a)| matches!(a, Action::Seek))
            .expect("no progress bar")
            .0
    }
    fn with<T>(f: impl FnOnce(&mut App) -> T) -> T {
        STATE.with(|s| f(&mut s.borrow_mut().as_mut().unwrap().0))
    }
    fn mouse(window: HWND, msg: u32, x: i32, y: i32) {
        let scale = unsafe { window_scale(window, with(|app| app.mini)) };
        let low = scale.px(x) as u16 as u32;
        let high = scale.px(y) as u16 as u32;
        unsafe { event(window, msg, 0, (low | high << 16) as i32 as LPARAM) };
    }
    fn shown() -> u32 {
        with(|app| {
            let p = app.player.as_ref().unwrap();
            app.seek.preview(p, p.progress(app.updated))
        })
    }

    #[test]
    fn main_and_mini_bars_follow_the_mouse_and_seek_once() {
        let window = unsafe {
            CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                null(),
                0,
                0,
                0,
                1100,
                800,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        let screens = [
            None,
            Some(MiniTheme::Classic),
            Some(MiniTheme::Dolphins),
            Some(MiniTheme::Winamp),
            Some(MiniTheme::Spider),
            Some(MiniTheme::Retro),
            Some(MiniTheme::Pixel),
            Some(MiniTheme::Gothic),
            Some(MiniTheme::Jdm),
        ];
        for screen in screens {
            let (mut app, rx) = app(window);
            if let Some(theme) = screen {
                app.mini = true;
                app.theme.1 = theme;
            }
            let (w, h) = if app.mini { MINI } else { (1044, 697) };
            let r = bar(&mut app, w, h);
            let (mid, y) = (r.0 + r.2 / 2, r.1 + r.3 / 2);
            assert!(matches!(app.hit((mid, y)), Some((_, Action::Seek))));
            STATE.with(|s| s.replace(Some((app, Resources::default()))));

            // Follows outside the bar, and seeks only on release there.
            mouse(window, WM_LBUTTONDOWN, mid, y);
            assert!((95_000..105_000).contains(&shown()), "{screen:?}");
            mouse(window, WM_MOUSEMOVE, r.0 - 40, y - 60);
            assert_eq!(shown(), 0);
            mouse(window, WM_MOUSEMOVE, r.0 + r.2 + 40, y + 60);
            assert_eq!(shown(), 199_999);
            assert!(rx.try_recv().is_err());
            mouse(window, WM_LBUTTONUP, r.0 + r.2 + 40, y + 60);
            assert_eq!(rx.try_recv(), Ok(Command::Seek(199_999)), "{screen:?}");
            assert!(rx.try_recv().is_err());
            assert_eq!(shown(), 199_999);
            assert!(!with(|app| app.seek.dragging()));

            // A plain click seeks once too.
            mouse(window, WM_LBUTTONDOWN, r.0, y);
            mouse(window, WM_LBUTTONUP, r.0, y);
            assert_eq!(rx.try_recv(), Ok(Command::Seek(0)));
            assert!(rx.try_recv().is_err());

            // Losing the mouse sends nothing.
            for lost in [WM_CAPTURECHANGED, WM_CANCELMODE] {
                mouse(window, WM_LBUTTONDOWN, mid, y);
                unsafe { event(window, lost, 0, 0) };
                assert_eq!(shown(), 0);
                assert!(!with(|app| app.seek.dragging()));
                assert!(rx.try_recv().is_err());
            }

            // Neither does a release after the song changed or the player left.
            for next in [Some(player("b", 1000)), None] {
                with(|app| app.player = Some(player("a", 1000)));
                mouse(window, WM_LBUTTONDOWN, mid, y);
                with(|app| {
                    app.player = next.clone();
                    app.seek_tick();
                    // Coming back does not revive it.
                    app.player = Some(player("a", 1000));
                });
                mouse(window, WM_MOUSEMOVE, mid, y);
                assert!((1000..2000).contains(&shown()));
                mouse(window, WM_LBUTTONUP, mid, y);
                assert!(rx.try_recv().is_err(), "{screen:?}");
            }
            STATE.with(|s| s.replace(None));
        }
        unsafe { DestroyWindow(window) };
    }

    #[test]
    fn old_reports_do_not_pull_the_bar_back() {
        let (mut app, rx) = app(null_mut());
        let bar = Rect(0, 0, 201, 10);
        assert!(app.begin_seek(bar, 100));
        app.finish_seek(100);
        let Ok(Command::Seek(at)) = rx.try_recv() else {
            panic!("no seek");
        };
        let report = |app: &mut App, position| {
            app.player = Some(player("a", position));
            app.updated = Instant::now() + Duration::from_nanos(1);
            app.seek_tick();
            app.player.as_ref().unwrap().position
        };
        assert_eq!(report(&mut app, 20_000), at);
        assert_eq!(report(&mut app, at + 500), at + 500);
        // Once it arrived, the player is believed again.
        assert_eq!(report(&mut app, 30_000), 30_000);

        // A later command ends the wait.
        assert!(app.begin_seek(bar, 100));
        app.finish_seek(100);
        app.send(Command::Next);
        assert_eq!(report(&mut app, 0), 0);
    }
}
