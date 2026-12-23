use super::*;

const PAD: i32 = 8;
pub(super) const MAX_TRANSPARENCY: u32 = 80;
#[derive(Default)]
pub(super) struct Slider {
    pub drag: Option<Rect>,
    preview: Option<(u32, Instant)>,
    last: Option<(u32, Instant)>,
    pulse: Option<Instant>,
}

fn value_at(r: Rect, x: i32) -> u32 {
    let span = (r.2 - 2 * PAD).max(1);
    (((x - r.0 - PAD).clamp(0, span) * 100 + span / 2) / span) as u32
}
impl Slider {
    pub(super) fn shown(&self, actual: u32) -> u32 {
        self.preview
            .filter(|(_, t)| self.drag.is_some() || t.elapsed() < Duration::from_millis(1600))
            .map_or(actual, |(v, _)| v)
            .min(100)
    }
    pub fn animate(&mut self) -> bool {
        if self
            .pulse
            .is_some_and(|t| t.elapsed() < Duration::from_millis(170))
        {
            return true;
        }
        self.pulse = None;
        false
    }
    pub fn expire(&mut self) -> bool {
        if self.drag.is_none()
            && self
                .preview
                .is_some_and(|(_, t)| t.elapsed() >= Duration::from_millis(1600))
        {
            self.preview = None;
            return true;
        }
        false
    }
}

impl App {
    pub(super) fn apply_transparency(&self) {
        if self.window.is_null() {
            return;
        }
        unsafe {
            let style = GetWindowLongW(self.window, GWL_EXSTYLE) as u32;
            if self.mini {
                if style & WS_EX_LAYERED == 0 {
                    SetWindowLongW(self.window, GWL_EXSTYLE, (style | WS_EX_LAYERED) as i32);
                }
                let alpha = ((100 - self.transparency) * 255 + 50) / 100;
                SetLayeredWindowAttributes(self.window, 0, alpha as u8, LWA_ALPHA);
            } else if style & WS_EX_LAYERED != 0 {
                SetWindowLongW(self.window, GWL_EXSTYLE, (style & !WS_EX_LAYERED) as i32);
            }
        }
    }
    pub(super) fn drag_transparency(&mut self, x: i32) {
        if let Some(r) = self.transparency_drag {
            self.transparency = (value_at(r, x) * MAX_TRANSPARENCY + 50) / 100;
            self.apply_transparency();
        }
    }
    pub(super) fn mini_sliders(
        &mut self,
        c: &mut Canvas,
        Rect(x, y, w, h): Rect,
        volume: Option<u32>,
    ) {
        use crate::theme::BLUE;
        let row = h / 2;
        let top = Rect(x + 18, y, w - 18, row);
        let bottom = Rect(top.0, y + row, top.2, row);
        c.icon(
            Rect(x, y, 17, row),
            "\u{e767}",
            13,
            if volume.is_some() { BLUE } else { radio::FAINT },
        );
        // Checkerboard icon for transparency.
        for i in 0..4 {
            for j in 0..4 {
                c.fill(
                    Rect(x + 3 + i * 3, bottom.1 + 3 + j * 3, 3, 3),
                    if (i + j) % 2 == 0 { BLUE } else { 0x165571 },
                );
            }
        }
        if let Some(v) = volume {
            self.volume_bar(c, top, v, BLUE, 0x405569);
        } else {
            c.center(top, "STEREO", 10, 700, radio::FAINT);
        }
        let hot = self.target(bottom, Action::Transparency);
        let span = bottom.2 - 2 * PAD;
        let start = bottom.0 + PAD;
        let cy = bottom.1 + row / 2;
        let length = (self.transparency * span as u32 + MAX_TRANSPARENCY / 2) / MAX_TRANSPARENCY;
        let end = start + length as i32;
        c.round(Rect(start, cy - 2, span, 4), 2, 0x405569);
        c.round(Rect(start, cy - 2, end - start, 4), 2, BLUE);
        let dragging = self.transparency_drag.is_some();
        c.circle(end, cy, if hot || dragging { 6 } else { 5 }, BLUE);
        if hot || dragging {
            c.circle(end, cy, 3, INK);
        }
        if dragging {
            let bubble = Rect(end - 23, cy - 36, 46, 22);
            c.round(bubble, 6, BLUE);
            c.center(bubble, &format!("%{}", self.transparency), 13, 700, NAV);
        }
    }
    pub(super) fn volume_bar(
        &mut self,
        c: &mut Canvas,
        r: Rect,
        actual: u32,
        accent: u32,
        track: u32,
    ) {
        let hot = self.target(r, Action::Volume);
        let v = self.volume.shown(actual);
        let span = r.2 - PAD * 2;
        let x = r.0 + PAD;
        let y = r.1 + r.3 / 2;
        let n = (span * v as i32 + 50) / 100;
        let dragging = self.volume.drag.is_some();
        let phase = self
            .volume
            .pulse
            .map_or(1., |t| (t.elapsed().as_secs_f32() / 0.16).min(1.));
        let amount = if dragging {
            1. - (1. - phase).powi(3)
        } else {
            (1. - phase).powi(2)
        };
        let radius = if hot { 6 } else { 5 } + (amount * 2.).round() as i32;
        c.round(Rect(x, y - 2, span, 4), 2, track);
        c.round(Rect(x, y - 2, n, 4), 2, accent);
        c.circle(x + n, y, radius + 1, NAV);
        c.circle(x + n, y, radius, accent);
        if dragging || hot {
            c.circle(x + n, y, 3, INK);
        }
        if dragging {
            let bubble = Rect(x + n - 23, y - 34, 46, 22);
            c.round(bubble, 6, accent);
            c.center(bubble, &format!("%{v}"), 13, 700, NAV);
        }
    }
    pub(super) fn drag_volume(&mut self, x: i32, finish: bool) {
        let Some(r) = self.volume.drag else { return };
        let v = value_at(r, x);
        if finish {
            self.volume.drag = None;
            self.volume.pulse = Some(Instant::now());
        }
        self.set_volume(v, finish);
    }
    pub(super) fn wheel_volume(&mut self, steps: i32) {
        if let Some(actual) = self.player.as_ref().and_then(|p| p.volume) {
            let v = (self.volume.shown(actual) as i32 + 5 * steps).clamp(0, 100);
            self.set_volume(v as u32, true);
        }
    }
    fn set_volume(&mut self, v: u32, finish: bool) {
        let now = Instant::now();
        let interval = Duration::from_millis(if self.solo.enabled() { 75 } else { 320 });
        self.volume.preview = Some((v, now));
        if let Some((prev, t)) = self.volume.last {
            if (v == prev && now.duration_since(t) < Duration::from_secs(1))
                || (!finish && now.duration_since(t) < interval)
            {
                return;
            }
        }
        if self.send(Command::Volume(v)) {
            self.volume.last = Some((v, now));
        } else {
            self.volume.preview = None;
        }
    }
    pub(super) fn begin_volume(&mut self, r: Rect, x: i32) {
        self.volume.drag = Some(r);
        self.volume.pulse = Some(Instant::now());
        self.drag_volume(x, false);
    }
}
