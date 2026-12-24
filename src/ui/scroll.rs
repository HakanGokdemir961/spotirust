use super::*;

/// Time in which the list covers about two thirds of the remaining distance.
const EASE: f32 = 0.065;

/// Scroll position of one list, measured in rows. `to` is where the wheel
/// asked to go; `at` follows it frame by frame.
#[derive(Default)]
pub(super) struct Scroll {
    pub at: f32,
    pub to: f32,
    /// Distance asked for beyond the loaded rows, used when the next page comes.
    pub pending: f32,
    moved: Option<Instant>,
}
impl Scroll {
    pub fn set(&mut self, row: usize) {
        *self = Self {
            at: row as f32,
            to: row as f32,
            ..Default::default()
        };
    }
    /// Moves the target by `rows`; `end` is the last possible position.
    pub fn push(&mut self, rows: f32, end: f32, more: bool) {
        let desired = (self.to + rows).max(0.);
        self.to = desired.min(end);
        self.pending = if more { (desired - end).max(0.) } else { 0. };
    }
    pub fn loaded(&mut self, end: f32) {
        self.to = (self.to + std::mem::take(&mut self.pending)).min(end);
    }
    /// Keeps the position valid when the list or the window changes.
    pub fn clamp(&mut self, end: f32) {
        self.to = self.to.min(end);
        self.at = self.at.min(end);
    }
    pub fn moving(&self) -> bool {
        self.at != self.to
    }
    pub fn step(&mut self, now: Instant) -> bool {
        if !self.moving() {
            self.moved = None;
            return false;
        }
        // The first frame after a rest counts as one screen refresh.
        let time = self
            .moved
            .replace(now)
            .map_or(1. / 120., |t| (now - t).as_secs_f32());
        self.at += (self.to - self.at) * (1. - (-time / EASE).exp());
        if (self.to - self.at).abs() < 0.006 {
            self.at = self.to;
        }
        true
    }
    /// First row on screen and how much of it is already scrolled away.
    pub fn first(&self) -> (usize, f32) {
        (self.at as usize, self.at.fract())
    }
}
/// Rows for one wheel message. Touchpads send many small parts of a notch.
pub(super) fn wheel(wp: WPARAM, rows: f32) -> f32 {
    let mut lines = 3u32;
    unsafe {
        SystemParametersInfoW(
            SPI_GETWHEELSCROLLLINES,
            0,
            (&mut lines as *mut u32).cast(),
            0,
        );
    }
    // Windows reports "one page" as the highest number.
    let speed = lines.min(12) as f32 / 3.;
    -((wp >> 16) as i16 as f32) / WHEEL_DELTA as f32 * rows * speed
}
/// Windows setting for people who do not want moving content.
fn animations() -> bool {
    let mut on = 1i32;
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut on as *mut i32).cast(),
            0,
        );
    }
    on != 0
}

impl App {
    /// Limits drawing and clicks to a scrolling area; content moves up by
    /// `rows` parts of `pitch`.
    pub(super) fn begin_scroll(&mut self, c: &mut Canvas, area: Rect, rows: f32, pitch: i32) {
        c.scissor(area, rows * pitch as f32);
        self.clip = Some((area, c.lift()));
    }
    pub(super) fn end_scroll(&mut self, c: &mut Canvas) {
        c.open();
        self.clip = None;
    }
    pub(super) fn scrolling(&self) -> bool {
        !self.mini && (self.scroll.moving() || self.shelf.scroll.moving() || self.queue.moving())
    }
    /// Moves every list one frame on and returns the parts to draw again.
    pub(super) fn scroll_frame(&mut self, now: Instant, w: i32, h: i32) -> Vec<Rect> {
        let mut areas = Vec::new();
        if !animations() {
            for s in [
                &mut self.scroll,
                &mut self.shelf.scroll,
                &mut self.queue.scroll,
            ] {
                s.at = s.to;
            }
            return vec![Rect(0, 0, w, h)];
        }
        if self.scroll.step(now) | (self.queue.open && self.queue.scroll.step(now)) {
            areas.push(Rect(layout::SIDE, 0, w - layout::SIDE, h - 98));
        }
        if self.shelf.scroll.step(now) {
            areas.push(Rect(0, 100, layout::SIDE, h - 198));
        }
        areas
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wheel_moves_smoothly_and_settles_on_the_target() {
        let mut s = Scroll::default();
        s.push(2., 10., false);
        let start = Instant::now();
        let mut last = 0.;
        let mut frames = 0;
        for i in 0..200 {
            if !s.step(start + Duration::from_millis(7 * i)) {
                break;
            }
            assert!(s.at > last && s.at - last < 0.4, "{last} -> {}", s.at);
            last = s.at;
            frames += 1;
        }
        assert_eq!(s.at, 2.);
        assert!((20..80).contains(&frames), "{frames}");
        s.push(-100., 10., true);
        assert_eq!((s.to, s.pending), (0., 0.));
        s.push(13., 10., true);
        s.loaded(20.);
        assert_eq!(s.to, 13.);
    }
    #[test]
    fn small_touchpad_steps_add_up_to_one_notch() {
        let part = |delta: i16| wheel((delta as u16 as usize) << 16, 2.);
        let sum: f32 = (0..12).map(|_| part(-10)).sum();
        assert!((sum - part(-120)).abs() < 0.001 && sum > 0.);
        assert!(part(120) < 0.);
    }
}
