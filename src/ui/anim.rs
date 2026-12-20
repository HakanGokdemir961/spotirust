//! Immediate-mode animation state.
//!
//! The layout asks for a value with [`Anim::to`]: it gets the current, eased
//! value and registers the target. A 16 ms window timer calls [`Anim::step`]
//! while any value is still moving, then stops so an idle window costs nothing.
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    time::{Duration, Instant},
};

/// Interval of the animation timer while something moves.
pub const FRAME: u32 = 16;
/// Timer id used for animation frames. Id 1 is the 200 ms poll timer.
pub const TIMER: usize = 2;

/// How fast tweened values approach their target, per second.
const SPEED: f32 = 14.0;
/// Length of time-based transitions such as a view change.
pub const TRANSITION: Duration = Duration::from_millis(260);

pub struct Anim {
    values: HashMap<u64, (f32, f32)>,
    last: Instant,
    clock: Instant,
    /// When the current view or mode appeared.
    pub shown: Instant,
    /// When the notice toast appeared.
    pub notice: Instant,
    /// Set by the layout when something animates continuously, such as the
    /// equalizer while music plays.
    pub live: bool,
    /// When `true` every value jumps to its target. Used by tests and when the
    /// window is minimized.
    pub instant: bool,
}

pub fn key(id: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    id.hash(&mut h);
    h.finish()
}

/// Cubic ease-out, clamped to 0..=1.
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    1. - (1. - t).powi(3)
}

/// Blends two 0xRRGGBB colors. `t = 0` gives `a`, `t = 1` gives `b`.
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0., 1.);
    let mut out = 0;
    for shift in [16, 8, 0] {
        let x = (a >> shift & 0xff) as f32;
        let y = (b >> shift & 0xff) as f32;
        out |= ((x + (y - x) * t).round() as u32) << shift;
    }
    out
}

pub fn lerp(a: i32, b: i32, t: f32) -> i32 {
    a + ((b - a) as f32 * t).round() as i32
}

impl Default for Anim {
    fn default() -> Self {
        let now = Instant::now();
        let past = now.checked_sub(TRANSITION).unwrap_or(now);
        Self {
            values: HashMap::new(),
            last: now,
            clock: now,
            shown: past,
            notice: past,
            live: false,
            instant: false,
        }
    }
}

impl Anim {
    /// Returns the current value for `id` and makes `target` its goal. A new
    /// id starts at `target`, so nothing animates on first sight.
    pub fn to(&mut self, id: impl Hash, target: f32) -> f32 {
        let instant = self.instant;
        let entry = self.values.entry(key(id)).or_insert((target, target));
        entry.1 = target;
        if instant {
            entry.0 = target;
        }
        entry.0
    }
    /// Like [`Anim::to`] but starts from `from` when the id is new.
    pub fn from(&mut self, id: impl Hash, from: f32, target: f32) -> f32 {
        let instant = self.instant;
        let entry = self.values.entry(key(id)).or_insert((from, target));
        entry.1 = target;
        if instant {
            entry.0 = target;
        }
        entry.0
    }
    /// 0..=1 for `true`/`false` with easing, e.g. hover highlight strength.
    pub fn flag(&mut self, id: impl Hash, on: bool) -> f32 {
        self.to(id, if on { 1. } else { 0. })
    }
    /// Forgets a value so it starts fresh next time.
    pub fn reset(&mut self, id: impl Hash) {
        self.values.remove(&key(id));
    }
    /// Eased progress, 0..=1, of a transition that started at `since`.
    pub fn progress(&self, since: Instant) -> f32 {
        if self.instant {
            return 1.;
        }
        ease(since.elapsed().as_secs_f32() / TRANSITION.as_secs_f32())
    }
    /// Seconds since the window opened, for looping effects.
    pub fn seconds(&self) -> f32 {
        self.clock.elapsed().as_secs_f32()
    }
    /// Starts the view transition.
    pub fn show(&mut self) {
        self.shown = Instant::now();
    }
    /// Advances every value. Returns `true` while anything still moves.
    pub fn step(&mut self) -> bool {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32().min(0.1);
        self.last = now;
        let k = 1. - (-SPEED * dt).exp();
        for (value, target) in self.values.values_mut() {
            let d = *target - *value;
            if d.abs() < 0.002 {
                *value = *target;
            } else {
                *value += d * k;
            }
        }
        self.busy()
    }
    /// `true` while a value or a timed transition is still in motion.
    pub fn busy(&self) -> bool {
        if self.instant {
            return false;
        }
        self.live
            || self.shown.elapsed() < TRANSITION
            || self.notice.elapsed() < TRANSITION
            || self.values.values().any(|(v, t)| v != t)
    }
    /// Call before the next paint so the clock does not jump after idling.
    pub fn wake(&mut self) {
        self.last = Instant::now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixes_colors() {
        assert_eq!(mix(0x000000, 0xffffff, 0.), 0x000000);
        assert_eq!(mix(0x000000, 0xffffff, 1.), 0xffffff);
        assert_eq!(mix(0x102030, 0x304050, 0.5), 0x203040);
    }
    #[test]
    fn eases_and_settles() {
        assert_eq!(ease(0.), 0.);
        assert_eq!(ease(1.), 1.);
        assert!(ease(0.5) > 0.5);
        let mut a = Anim::default();
        assert_eq!(a.to("x", 1.), 1.);
        a.to("x", 0.);
        assert!(a.busy());
        for _ in 0..200 {
            a.last -= Duration::from_millis(16);
            a.step();
        }
        assert_eq!(a.to("x", 0.), 0.);
        assert!(!a.busy());
    }
}
