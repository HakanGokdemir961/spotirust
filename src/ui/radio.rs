use super::layout::clock;
use super::*;
const ICE: u32 = 0xb9faff;
use crate::theme::BLUE;
const FAINT: u32 = 0x5294ad;
const AMBER: u32 = 0xffb44c;

fn metal(c: &Canvas, Rect(x, y, w, h): Rect, top: i32, bottom: i32) {
    for i in 0..h {
        let v = (top + (bottom - top) * i / h) as u32;
        c.fill(Rect(x, y + i, w, 1), v * 0x010101 + 0x00030a);
    }
}

fn spectrum(c: &Canvas, r: Rect, levels: &spectrum::Levels) {
    let n = r.2 / 6;
    for i in 0..n {
        let edge = |bar: i32| bar as usize * levels.len() / n as usize;
        let level = levels[edge(i)..edge(i + 1)]
            .iter()
            .copied()
            .fold(0., f32::max);
        let count = (level * 12.).round() as i32;
        for j in 0..13 {
            let color = if count > 0 && j == count {
                ICE
            } else if j >= count {
                0x0b3049
            } else if j < 3 {
                0x127ab9
            } else {
                BLUE
            };
            c.fill(Rect(r.0 + i * 6, r.1 + r.3 - 3 - j * 4, 4, 3), color);
        }
    }
}
impl App {
    pub(super) fn radio(&mut self, c: &mut Canvas, w: i32, h: i32) {
        let p = self.player.clone().unwrap_or_default();
        let t = self.radio_start.elapsed().as_secs_f32();
        let pos = p.progress(self.updated);
        let toggle = if self.player.is_none() && !self.connected && !self.solo.enabled() {
            Action::Open("spotify:".into())
        } else {
            Action::Send(Command::Toggle)
        };
        let cy = h / 2;
        let cx = 67;
        let bottom = h - 45;
        // Brushed fascia and recessed blue display.
        metal(c, Rect(0, 0, w, h), 45, 8);
        c.fill(Rect(0, 0, w, 2), 0x78818c);
        c.fill(Rect(0, h - 3, w, 1), 0x4e5968);
        c.round(Rect(5, 5, w - 10, h - 11), 12, 0x080b11);
        c.round(Rect(7, 7, w - 14, h - 16), 11, 0x242932);
        metal(c, Rect(123, 8, w - 140, h - 18), 34, 13);
        c.round(Rect(127, 12, w - 140, bottom - 18), 7, 0x556371);
        c.round(Rect(127, 11, w - 140, bottom - 18), 7, 0x05070c);
        let left = 142;
        let right = w - 28;
        let width = right - left;
        for y in 16..bottom - 12 {
            c.fill(
                Rect(132, y, w - 150, 1),
                if y % 3 == 0 { 0x03121e } else { 0x061c2e },
            );
        }
        let mid = (bottom - 116) / 2;
        let bars = (width / 3).min(180);
        let split = right - bars;
        let next = self.queue.items.first();
        c.text(Rect(left, 18, 61, 17), "SIRADA", 12, 800, BLUE);
        c.text(
            Rect(left + 58, 18, width - 208, 17),
            next.map_or_else(
                || {
                    if self.queue_available() {
                        self.queue.status()
                    } else {
                        "—"
                    }
                },
                |item| item.title.as_str(),
            ),
            13,
            700,
            ICE,
        );
        c.center(
            Rect(right - 146, 19, 54, 16),
            if p.playing {
                "PLAY"
            } else if self.player.is_some() {
                "PAUSE"
            } else {
                "READY"
            },
            11,
            800,
            BLUE,
        );
        c.center(
            Rect(right - 90, 19, 42, 16),
            "RDM",
            11,
            700,
            if p.shuffle { AMBER } else { FAINT },
        );
        c.center(
            Rect(right - 48, 19, 48, 16),
            if p.repeat == Repeat::Track {
                "RPT 1"
            } else {
                "RPT"
            },
            11,
            700,
            if p.repeat != Repeat::Off {
                AMBER
            } else {
                FAINT
            },
        );
        c.fill(Rect(left, 36, width, 1), 0x165571);
        let title_x = if c.artwork(left, 42 + mid, 44, p.cover.as_ref()) {
            left + 54
        } else {
            left
        };
        let text_width = split - title_x - 12;
        c.text(
            Rect(title_x, 38 + mid, text_width, 29),
            if self.player.is_some() {
                &p.item.title
            } else {
                "SPOTIRUST"
            },
            23,
            700,
            ICE,
        );
        c.text(
            Rect(title_x, 65 + mid, text_width - 52, 22),
            if self.player.is_some() {
                &p.item.artist
            } else {
                "Spotify bekleniyor"
            },
            15,
            600,
            BLUE,
        );
        c.center(
            Rect(split - 64, 65 + mid, 52, 22),
            &clock(pos),
            15,
            700,
            ICE,
        );
        spectrum(
            c,
            Rect(split, 41 + mid, bars, 50),
            if p.playing {
                &self.meter.levels
            } else {
                &[0.; spectrum::BANDS]
            },
        );
        let py = bottom - 19;
        c.fill(Rect(left, py - 2, width, 4), 0x114365);
        if p.item.duration > 0 {
            let n = (width as i64 * pos as i64 / p.item.duration as i64) as i32;
            let hot = self.target(Rect(left, py - 8, width, 16), Action::Seek);
            c.fill(Rect(left, py - 2, n, 4), BLUE);
            c.fill(
                Rect(left + n - 1, py - 4, 3, 8),
                if hot { AMBER } else { ICE },
            );
        }
        // A light travels around the dial on power-up and during playback.
        let hot = self.target(Rect(cx - 43, cy - 43, 86, 86), toggle);
        for (radius, color) in [
            (54, 0x505968),
            (53, 0x080b10),
            (49, 0x0a3558),
            (46, 0x007acf),
            (44, BLUE),
            (42, 0x152033),
            (40, 0x697581),
            (38, 0x11151a),
        ] {
            c.circle(cx, cy, radius, color);
        }
        let angle = if t < 1.45 {
            t * 4.34
        } else if p.playing {
            pos as f32 * 0.0012
        } else {
            0.
        };
        for i in 0..48 {
            let a = i as f32 * std::f32::consts::TAU / 48.;
            let lit = (a - angle).cos() > 0.88;
            c.circle(
                cx + (49. * a.sin()).round() as i32,
                cy - (49. * a.cos()).round() as i32,
                if lit { 2 } else { 1 },
                if lit { ICE } else { 0x3397da },
            );
        }
        for radius in (1..=36).rev() {
            let v = (25 + radius / 2 + radius % 2 * 6) as u32;
            c.circle(cx, cy, radius, v * 0x010101 + 0x00050d);
        }
        c.icon(
            Rect(cx - 22, cy - 22, 44, 44),
            if p.playing { "\u{e769}" } else { "\u{e768}" },
            24,
            if hot { AMBER } else { ICE },
        );
        c.center(Rect(12, 9, 110, 16), "D E H   •   0 2", 11, 700, 0xb2bdcd);
        if let Some(v) = p.volume {
            self.volume_bar(c, Rect(18, h - 29, 98, 22), v, BLUE, 0x405569);
        } else {
            c.center(Rect(12, h - 27, 110, 16), "STEREO", 10, 700, FAINT);
        }
        let pitch = (w - 135) / 6;
        let added = self.added();
        for (i, (label, icon, on, action)) in [
            ("", "\u{e892}", false, Action::Send(Command::Previous)),
            ("", "\u{e893}", false, Action::Send(Command::Next)),
            (
                "RDM",
                "",
                p.shuffle,
                Action::Send(Command::Shuffle(!p.shuffle)),
            ),
            (
                if p.repeat == Repeat::Track {
                    "RPT 1"
                } else {
                    "RPT"
                },
                "",
                p.repeat != Repeat::Off,
                Action::Send(Command::Repeat(p.repeat.next())),
            ),
            (
                "",
                if self.adding {
                    "\u{e712}"
                } else if added {
                    "\u{e73e}"
                } else {
                    "\u{e710}"
                },
                added,
                Action::AddTrack,
            ),
            ("", "\u{e740}", false, Action::Mini),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect(127 + i as i32 * pitch, bottom, pitch - 5, 33);
            let hot = self.target(r, action);
            c.round(r, 6, 0x03060a);
            metal(
                c,
                Rect(r.0 + 2, r.1 + 2, r.2 - 4, 28),
                if hot { 97 } else { 62 },
                21,
            );
            c.fill(Rect(r.0 + 4, r.1 + 2, r.2 - 8, 1), 0x84919d);
            let color = if on {
                AMBER
            } else if hot {
                ICE
            } else {
                BLUE
            };
            if icon.is_empty() {
                c.center(r, label, 13, 800, color)
            } else {
                c.icon(r, icon, 16, color)
            }
            c.fill(Rect(r.0 + r.2 / 2 - 10, r.1 + 29, 20, 2), color);
        }
    }
}
