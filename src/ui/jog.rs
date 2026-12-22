use super::*;
use std::f32::consts::{PI, TAU};
mod sound;
const TURN_MS: f32 = 12000.;
fn vector((x, y): (i32, i32)) -> (f32, f32) {
    (x as f32 - 55., y as f32 - 63.)
}
pub(super) fn on_ring(point: (i32, i32)) -> bool {
    let (x, y) = vector(point);
    (24.0..=44.0).contains(&x.hypot(y))
}
fn angle(point: (i32, i32)) -> Option<f32> {
    let (x, y) = vector(point);
    (x.hypot(y) > 12.).then(|| y.atan2(x))
}

struct Drag {
    track: Item,
    previous: Option<f32>,
    position: f32,
    moved: bool,
    motion: Instant,
    resume: bool,
    speed: f32,
    sound: Option<mpsc::Sender<f32>>,
}
impl Drag {
    fn matches(&self, p: &Player) -> bool {
        self.track.uri == p.item.uri
            && self.track.title == p.item.title
            && self.track.duration == p.item.duration
    }
    fn turn(&mut self, point: (i32, i32), now: Instant) -> f32 {
        let current = angle(point);
        let previous = std::mem::replace(&mut self.previous, current);
        let (Some(a), Some(b)) = (previous, current) else {
            return 0.;
        };
        let delta = (b - a + PI).rem_euclid(TAU) - PI;
        if delta.abs() < 0.0001 {
            return 0.;
        }
        self.position = (self.position + delta * TURN_MS / TAU)
            .clamp(0., self.track.duration.saturating_sub(1) as f32);
        self.moved = true;
        let seconds = now
            .duration_since(self.motion)
            .as_secs_f32()
            .clamp(0.004, 0.05);
        self.motion = now;
        let velocity = (delta / (TAU * seconds)).clamp(-3., 3.);
        self.speed = 0.3 * self.speed + 0.7 * velocity;
        if let Some(tx) = &self.sound {
            let _ = tx.send(self.speed);
        }
        delta
    }
}
#[derive(Default)]
pub(super) struct Jog {
    drag: Option<Drag>,
    rotation: f32,
}
impl Jog {
    pub fn active(&self) -> bool {
        self.drag.is_some()
    }
    pub fn preview(&self, p: &Player, pos: u32) -> u32 {
        self.drag
            .as_ref()
            .filter(|d| d.matches(p))
            .map_or(pos, |d| d.position.round() as u32)
    }
    pub fn status(&self) -> Option<&'static str> {
        self.drag.as_ref().map(|d| {
            if !d.moved || d.motion.elapsed() > Duration::from_millis(120) {
                "JOG"
            } else if d.speed > 0. {
                "FWD"
            } else {
                "REV"
            }
        })
    }
    pub fn draw(&self, c: &Canvas, hot: bool) {
        let speed = self.drag.as_ref().map_or(0., |d| {
            d.speed * (1. - d.motion.elapsed().as_secs_f32() / 0.14).max(0.)
        });
        for i in 0..24 {
            let a = self.rotation + i as f32 * TAU / 24.;
            let radius = if i % 6 == 0 { 2 } else { 1 };
            c.circle(
                55 + (28. * a.sin()).round() as i32,
                63 - (28. * a.cos()).round() as i32,
                radius,
                0x172334,
            );
        }
        for i in (0..=8).rev() {
            let strength = (speed.abs() * 4. - i as f32).clamp(0., 1.);
            if i > 0 && strength == 0. {
                continue;
            }
            let a = self.rotation - i as f32 * speed.signum() * 0.106;
            let color = if i == 0 {
                if hot || self.active() {
                    radio::AMBER
                } else {
                    radio::ICE
                }
            } else {
                crate::theme::BLUE
            };
            let x = 55 + (32. * a.sin()).round() as i32;
            let y = 63 - (32. * a.cos()).round() as i32;
            if i == 0 {
                c.circle(x, y, 4, 0x03121e);
            }
            c.circle(
                x,
                y,
                if i == 0 {
                    3
                } else {
                    (strength * 2.).ceil() as i32
                },
                color,
            );
        }
    }
}
impl App {
    pub(super) fn jog_begin(&mut self, point: (i32, i32)) {
        let Some(p) = &self.player else { return };
        let now = Instant::now();
        let drag = Drag {
            track: p.item.clone(),
            previous: angle(point),
            position: p.progress(self.updated) as f32,
            moved: false,
            motion: now,
            resume: p.playing,
            speed: 0.,
            sound: sound::start(p.volume.unwrap_or(65)),
        };
        if drag.resume {
            if !self.send(Command::Pause) {
                return;
            }
            if let Some(p) = &mut self.player {
                p.playing = false;
                p.position = drag.position as u32;
            }
        }
        self.jog.drag = Some(drag);
    }
    pub(super) fn jog_move(&mut self, point: (i32, i32), finish: bool) {
        let Some(d) = &mut self.jog.drag else { return };
        if !self.player.as_ref().is_some_and(|p| d.matches(p)) {
            return;
        }
        let now = Instant::now();
        let delta = d.turn(point, now);
        self.jog.rotation = (self.jog.rotation + delta).rem_euclid(TAU);
        if finish {
            self.jog_finish();
        }
    }
    // Preview locally while held. Restore playback with a single queued
    // command so a quick release doesn't depend on the next player poll.
    fn jog_finish(&mut self) {
        let Some(d) = self.jog.drag.take() else {
            return;
        };
        if !self.player.as_ref().is_some_and(|p| d.matches(p)) || !(d.resume || d.moved) {
            return;
        }
        let ms = (d.position.round() as u32).min(d.track.duration.saturating_sub(1));
        let command = if d.resume {
            Command::ResumeAt(ms)
        } else {
            Command::Seek(ms)
        };
        if self.send(command) {
            if let Some(p) = &mut self.player {
                p.position = ms;
                p.playing = d.resume;
                self.updated = Instant::now();
            }
        }
    }
    pub(super) fn jog_cancel(&mut self) {
        self.jog_finish();
        if !self.window.is_null() {
            unsafe {
                KillTimer(self.window, 4);
                if GetCapture() == self.window {
                    ReleaseCapture();
                }
            }
        }
    }
    pub(super) fn jog_valid(&self) -> bool {
        self.mini
            && self.theme.1 == MiniTheme::Dolphins
            && self
                .jog
                .drag
                .as_ref()
                .is_some_and(|d| self.player.as_ref().is_some_and(|p| d.matches(p)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> (App, mpsc::Receiver<Command>) {
        let mut app = App::new(null_mut(), null_mut());
        app.theme.1 = MiniTheme::Dolphins;
        app.mini = true;
        app.player = Some(Player {
            item: Item {
                duration: 60000,
                ..Default::default()
            },
            position: 20000,
            ..Default::default()
        });
        let (tx, rx) = mpsc::sync_channel(8);
        app.local = tx;
        app.solo.mode = Mode::Off;
        (app, rx)
    }
    #[test]
    fn hold_pauses_and_release_resumes_at_preview() {
        let (mut app, rx) = setup();
        app.player.as_mut().unwrap().playing = true;
        app.updated = Instant::now();
        app.jog_begin((55, 30));
        assert!(matches!(rx.try_recv(), Ok(Command::Pause)));
        assert!(!app.player.as_ref().unwrap().playing);
        let start = app.player.as_ref().unwrap().position;
        app.jog_move((22, 63), false);
        assert!(rx.try_recv().is_err());
        app.jog_move((22, 63), true);
        app.jog_cancel();
        assert!(matches!(rx.try_recv(),Ok(Command::ResumeAt(ms)) if ms==start-3000));
        assert!(rx.try_recv().is_err());
        assert!(app.player.unwrap().playing);
    }
    #[test]
    fn hold_without_motion_and_capture_loss_restore_initial_state_once() {
        let (mut app, rx) = setup();
        for cancelled in [false, true] {
            app.player.as_mut().unwrap().playing = true;
            app.jog_begin((55, 30));
            let start = app.player.as_ref().unwrap().position;
            if !cancelled {
                app.jog_move((55, 30), true);
            }
            app.jog_cancel();
            assert!(matches!(rx.try_recv(), Ok(Command::Pause)));
            assert!(matches!(rx.try_recv(),Ok(Command::ResumeAt(ms)) if ms==start));
            assert!(rx.try_recv().is_err());
        }
        app.player.as_mut().unwrap().playing = false;
        app.jog_begin((55, 30));
        app.jog_move((55, 30), true);
        assert!(rx.try_recv().is_err());
    }
    #[test]
    fn ring_wraps_both_directions_without_toggling() {
        let (mut app, rx) = setup();
        let points = [(55, 30), (88, 63), (55, 96), (22, 63), (55, 30)];
        assert!(!on_ring((55, 63)));
        assert!(!on_ring((13, 21)));
        for point in points {
            assert!(matches!(app.hit(point), Some((_, Action::Jog))));
        }
        app.jog_begin(points[0]);
        for point in points {
            app.jog_move(point, false);
        }
        assert_eq!(app.jog.preview(app.player.as_ref().unwrap(), 0), 32000);
        app.jog_move(points[0], true);
        assert!(matches!(rx.try_iter().last(), Some(Command::Seek(32000))));
        app.jog_begin(points[0]);
        for point in points.into_iter().rev() {
            app.jog_move(point, false);
        }
        app.jog_move(points[0], true);
        assert!(matches!(rx.try_iter().last(), Some(Command::Seek(20000))));
        assert!(!app.jog.active());
        assert!(!app.player.unwrap().playing);
    }
    #[test]
    fn ring_clamps_and_ignores_centre_crossing_or_changed_track() {
        let (mut app, rx) = setup();
        app.player.as_mut().unwrap().position = 10;
        app.jog_begin((55, 30));
        app.jog_move((22, 63), true);
        assert!(matches!(rx.try_recv(), Ok(Command::Seek(0))));
        app.player.as_mut().unwrap().position = 59000;
        app.jog_begin((55, 30));
        app.jog_move((88, 63), true);
        assert!(matches!(rx.try_recv(), Ok(Command::Seek(59999))));
        app.jog_begin((88, 63));
        app.jog_move((55, 63), false);
        app.jog_move((22, 63), true);
        assert!(rx.try_recv().is_err());
        app.jog_begin((88, 63));
        app.player.as_mut().unwrap().item.uri = "new".into();
        assert!(!app.jog_valid());
        app.jog_move((55, 30), true);
        app.jog_cancel();
        assert!(rx.try_recv().is_err());
    }
}
