#[cfg(test)]
mod android;
mod deck;
mod display;
mod gothic;
mod jdm;
mod pixel;
mod progress;
mod retro;
mod sea;
mod spider;
mod winamp;
use super::layout::clock;
use super::*;
use deck::Ink;
pub(super) use progress::progress;
pub(super) const ICE: u32 = 0xb9faff;
use crate::theme::{mix, BLUE};
pub(super) const FAINT: u32 = 0x5294ad;
pub(super) const AMBER: u32 = 0xffb44c;

pub(super) fn theme_preview(c: &mut Canvas, x: i32, y: i32, mode: MiniTheme, main: bool) {
    c.round(Rect(x, y, 128, 56), 7, 0x080b10);
    match mode {
        MiniTheme::Classic => {
            for (radius, color) in [(20, 0x165571), (18, BLUE), (16, 0x152033), (12, 0x303843)] {
                c.circle(x + 26, y + 28, radius, color);
            }
            c.icon(Rect(x + 14, y + 16, 24, 24), "\u{e768}", 13, ICE);
            let levels = std::array::from_fn(|i| 0.42 + 0.21 * (i as f32 * 0.66).sin());
            spectrum(c, Rect(x + 52, y + 2, 72, 52), &levels);
        }
        MiniTheme::Dolphins => {
            if main {
                return sea::preview(c, x, y);
            }
            c.dolphins(Rect(x + 4, y + 7, 120, 30), 500);
            for i in 0..6 {
                c.fill(Rect(x + 8 + i * 19, y + 43, 15, 4), BLUE);
            }
        }
        MiniTheme::Winamp => winamp::preview(c, x, y),
        MiniTheme::Retro => retro::preview(c, x, y),
        MiniTheme::Pixel => pixel::preview(c, x, y, main),
        MiniTheme::Gothic => gothic::preview(c, x, y, main),
        MiniTheme::Jdm => jdm::preview(c, x, y, main),
        MiniTheme::Spider => {
            c.fill(Rect(x + 4, y + 3, 120, 50), 0x1b2131);
            for dx in [6, 119] {
                c.fill(Rect(x + dx, y + 3, 3, 50), 0x93cbea);
            }
            c.fill(Rect(x + 63, y + 3, 2, 12), 0xeef8ff);
            spider::sprite(c, x + 64, y + 13, 0., 1);
            for (i, h) in [9, 14, 7, 12, 5, 7, 5, 6, 9, 13, 8, 16]
                .into_iter()
                .enumerate()
            {
                c.fill(Rect(x + 11 + 9 * i as i32, y + 53 - h, 8, h), 0x090e1a);
                c.fill(Rect(x + 13 + 9 * i as i32, y + 55 - h, 2, 2), ICE);
            }
        }
    }
}

/// Theme artwork inside the banner of the home page.
pub(super) fn emblem(c: &Canvas, theme: MiniTheme, r: Rect, pos: u32) {
    let Rect(x, y, w, h) = r;
    match theme {
        MiniTheme::Classic | MiniTheme::Winamp => {
            let (step, bar) = if theme == MiniTheme::Winamp {
                (8, 6)
            } else {
                (11, 7)
            };
            let n = (w * 42 / 100 / step).min(30);
            let t = (pos / 200) as f32 * 0.35;
            for i in 0..n {
                let a = i as f32;
                let wave = 0.5 + 0.28 * (a * 0.55 + t).sin() + 0.2 * (a * 1.31 - t * 0.7).sin();
                let height = ((h - 34) as f32 * wave.clamp(0.08, 1.)) as i32;
                let left = x + w - 20 - (n - i) * step;
                // Bars fade in from the text side.
                let color = mix(c.theme.color(PANEL), c.theme.color(GREEN), {
                    12 + (62 * i / n.max(1)) as u32
                });
                if theme == MiniTheme::Winamp {
                    for k in (0..height).step_by(5) {
                        c.fill(Rect(left, y + h - 20 - k, bar, 3), color);
                    }
                } else {
                    c.round(Rect(left, y + h - 17 - height, bar, height), 3, color);
                }
            }
        }
        MiniTheme::Dolphins => sea::scene(c, r, pos),
        MiniTheme::Pixel => pixel::banner(c, r, pos),
        MiniTheme::Gothic => gothic::banner(c, r, pos),
        MiniTheme::Jdm => jdm::banner(c, r, pos),
        MiniTheme::Spider => {
            for i in 0..w / 18 + 1 {
                // Low roofs under the text, taller ones towards the figure.
                let height = 8 + (i * 29 + 11) % (10 + 24 * i * 18 / w);
                let left = x + i * 18;
                let width = 17.min(x + w - left);
                c.fill(Rect(left, y + h - height, width, height), 0x0c1222);
                for k in 0..height / 9 {
                    if (i * 5 + k * 3) % 4 == 0 && width > 12 {
                        c.fill(Rect(left + 5, y + h - height + 4 + k * 8, 3, 4), 0xffbe75);
                    }
                }
            }
            let t = (pos % 3600) as f32 * std::f32::consts::TAU / 3600.;
            let (angle, cx) = (t.sin() * 0.2, x + w - 84);
            let top = 24;
            let end = cx + (angle * top as f32) as i32;
            for i in 0..top {
                c.fill(Rect(cx + (end - cx) * i / top, y + i, 2, 1), 0xd9e7f5);
            }
            spider::sprite(c, end, y + top, angle, 2);
        }
        MiniTheme::Retro => {
            retro::scene(c, r, x + w - 130, pos);
            // Shade the side that carries the text.
            for i in 0..12 {
                c.veil(Rect(x, y, w * (12 - i) / 16, h), 0x0d0721, 12);
            }
        }
    }
}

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
        let mut p = self.player.clone().unwrap_or_default();
        if self.jog.active() {
            p.playing = false;
        }
        let t = self.radio_start.elapsed().as_secs_f32();
        let pos = self.seek.preview(&p, p.progress(self.updated));
        let toggle = if self.player.is_none() && !self.connected && !self.solo.enabled() {
            Action::Open("spotify:".into())
        } else {
            Action::Send(Command::Toggle)
        };
        match self.theme.1 {
            MiniTheme::Winamp => return self.winamp(c, &p, pos, toggle),
            MiniTheme::Spider => return self.spider_radio(c, &p, pos, toggle),
            MiniTheme::Retro => return self.retro_radio(c, &p, pos, toggle),
            MiniTheme::Pixel => return self.pixel_radio(c, &p, pos, toggle),
            MiniTheme::Gothic => return self.gothic_radio(c, &p, pos, toggle),
            MiniTheme::Jdm => return self.jdm_radio(c, &p, pos, toggle),
            MiniTheme::Dolphins => {
                return self.dolphin_radio(c, &p, self.jog.preview(&p, pos), toggle)
            }
            MiniTheme::Classic => {}
        }
        let cy = 66;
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
        let area = Rect(split, 41 + mid, bars, 50);
        spectrum(
            c,
            area,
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
        self.mini_sliders(c, Rect(12, 122, 108, 34), p.volume);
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

    fn dolphin_radio(&mut self, c: &mut Canvas, p: &Player, pos: u32, toggle: Action) {
        // Silver faceplate, dark glass and a separate two-way track rocker.
        metal(c, Rect(0, 0, 600, 162), 156, 58);
        c.fill(Rect(0, 0, 600, 2), 0xe3ebef);
        c.fill(Rect(0, 159, 600, 3), 0x1c2227);
        c.round(Rect(5, 5, 590, 118), 12, 0xc7cfd4);
        c.round(Rect(5, 4, 590, 117), 12, 0x080b10);
        c.round(Rect(105, 7, 438, 112), 7, 0x323c46);
        c.round(Rect(106, 8, 436, 110), 6, 0x010407);
        c.dolphins(Rect(112, 10, 424, 106), pos);
        let loaded = self.player.is_some();
        let status = if let Some(direction) = self.jog.status() {
            direction
        } else if p.playing {
            "PLAY"
        } else if loaded {
            "PAUSE"
        } else {
            "READY"
        };
        display::time(c, pos);
        let repeat = if p.repeat == Repeat::Track {
            "\u{e8ed}"
        } else {
            "\u{e8ee}"
        };
        c.fill(Rect(189, 17, 41, 15), BLUE);
        display::line(
            c,
            Rect(210 - status.len() as i32 * 3, 21, 41, 7),
            status,
            1,
            0,
            0x03121e,
        );
        for (x, icon, on) in [
            (236, "\u{e8b1}", p.shuffle),
            (271, repeat, p.repeat != Repeat::Off),
        ] {
            let r = Rect(x, 17, 31, 15);
            c.fill(r, if on { BLUE } else { 0x0b3049 });
            c.icon(r, icon, 12, if on { 0x03121e } else { FAINT });
        }
        display::line(
            c,
            Rect(121, 42, 180, 14),
            if loaded { &p.item.title } else { "SPOTIRUST" },
            2,
            pos,
            ICE,
        );
        display::line(
            c,
            Rect(121, 65, 180, 14),
            if loaded { &p.item.artist } else { "NO SIGNAL" },
            2,
            pos,
            BLUE,
        );
        let next = self.queue.items.first().map_or_else(
            || {
                if self.queue_available() {
                    self.queue.status()
                } else {
                    "—"
                }
            },
            |i| i.title.as_str(),
        );
        c.fill(Rect(121, 86, 31, 12), 0x165571);
        display::line(c, Rect(125, 89, 24, 7), "NEXT", 1, 0, ICE);
        display::line(c, Rect(157, 89, 144, 7), next, 1, pos, BLUE);
        let hot = p.item.duration > 0 && self.target(Rect(120, 98, 407, 17), Action::Seek);
        let count = 82u64 * pos as u64 / p.item.duration.max(1) as u64;
        for i in 0..82 {
            c.fill(
                Rect(120 + i * 5, 104, 3, 4),
                if (i as u64) < count {
                    if hot {
                        AMBER
                    } else {
                        ICE
                    }
                } else {
                    0x165571
                },
            );
        }

        // Turned aluminium centre, illuminated perimeter and volume markers.
        let hot = self.target(Rect(31, 39, 48, 48), toggle) && !self.jog.active();
        c.center(Rect(8, 5, 94, 16), "S P O T I R U S T", 10, 800, 0xe4ebf2);
        for (r, color) in [
            (42, 0x384657),
            (40, 0x007acf),
            (38, BLUE),
            (35, 0x04080e),
            (32, 0x646d79),
        ] {
            c.circle(55, 63, r, color);
        }
        for dy in -31i32..=31 {
            let dx = ((961 - dy * dy) as f32).sqrt() as i32;
            let value = (199 - dy * 2 + (dy % 2) * 7) as u32;
            c.fill(Rect(55 - dx, 63 + dy, 2 * dx + 1, 1), value * 0x010101);
        }
        c.circle(55, 63, 25, 0x4a535f);
        c.circle(55, 63, 24, 0x10151c);
        c.circle(55, 63, 21, 0x222931);
        c.icon(
            Rect(35, 43, 40, 40),
            if p.playing { "\u{e769}" } else { "\u{e768}" },
            21,
            if hot { AMBER } else { ICE },
        );
        self.jog.draw(c, jog::on_ring(self.mouse));
        for i in 0..21 {
            let a = (i as f32 - 10.) * 0.25;
            c.circle(
                55 + (39. * a.sin()).round() as i32,
                63 - (39. * a.cos()).round() as i32,
                2,
                if i * 5 < p.volume.unwrap_or(0) {
                    ICE
                } else {
                    0x114365
                },
            );
        }
        c.center(
            Rect(8, 103, 94, 17),
            &p.volume
                .map_or_else(|| "STEREO".into(), |v| format!("VOL   {v:02}")),
            11,
            700,
            BLUE,
        );
        c.round(Rect(7, 123, 134, 35), 7, 0x101820);
        self.mini_sliders(c, Rect(11, 123, 126, 34), p.volume);
        for (y, icon, cmd) in [
            (10, "\u{e893}", Command::Next),
            (66, "\u{e892}", Command::Previous),
        ] {
            let r = Rect(547, y, 43, 50);
            let hot = self.target(r, Action::Send(cmd));
            deck_key(c, r, hot);
            c.icon(r, icon, 17, if hot { ICE } else { BLUE });
        }
        let added = self.added();
        for (i, (label, on, action)) in [
            (
                "\u{e8b1}",
                p.shuffle,
                Action::Send(Command::Shuffle(!p.shuffle)),
            ),
            (
                repeat,
                p.repeat != Repeat::Off,
                Action::Send(Command::Repeat(p.repeat.next())),
            ),
            ("", added, Action::AddTrack),
            ("\u{e740}", false, Action::Mini),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect(148 + i as i32 * 112, 125, 107, 31);
            let hot = self.target(r, action);
            deck_key(c, r, hot);
            let color = if on {
                AMBER
            } else if hot {
                ICE
            } else {
                BLUE
            };
            c.center(
                Rect(r.0 + 3, r.1, 27, 30),
                &(i + 1).to_string(),
                11,
                700,
                0xa8b8c7,
            );
            c.fill(Rect(r.0 + 30, r.1 + 8, 1, 15), 0x080c12);
            let face = Rect(r.0 + 32, r.1, 70, 28);
            if i == 2 {
                let state = if self.adding {
                    AddState::Adding
                } else if added {
                    AddState::Added
                } else {
                    AddState::Ready
                };
                c.add_badge(Rect(face.0, face.1, 70, 27), state, color, 0x10151c);
            } else {
                c.icon(face, label, 17, color);
            }
            c.fill(Rect(r.0 + 42, r.1 + 26, 48, 2), color);
        }
    }
}

fn deck_key(c: &Canvas, r: Rect, hot: bool) {
    let Rect(x, y, w, h) = r;
    c.round(r, 6, 0x04070a);
    metal(
        c,
        Rect(x + 3, y + 2, w - 6, h - 5),
        if hot { 103 } else { 67 },
        16,
    );
    c.fill(Rect(x + 4, y + 2, w - 8, 1), 0xa5b1b9);
    c.fill(Rect(x + 4, y + h - 3, w - 8, 1), 0x373f4b);
}

pub(super) fn key(c: &Canvas, Rect(x, y, w, h): Rect, hot: bool) {
    c.fill(Rect(x, y, w, h), 0x11121e);
    c.fill(Rect(x + 1, y + 1, w - 3, h - 3), 0xd0cde1);
    c.fill(Rect(x + 2, y + 2, w - 4, h - 4), 0x51516a);
    metal(
        c,
        Rect(x + 3, y + 3, w - 6, h - 6),
        if hot { 206 } else { 138 },
        74,
    );
}
pub(super) fn header(c: &mut Canvas, theme: MiniTheme, w: i32) {
    match theme {
        MiniTheme::Classic => (),
        MiniTheme::Retro => retro::header(c, w),
        MiniTheme::Pixel => pixel::header(c, w),
        MiniTheme::Gothic => gothic::header(c, w),
        MiniTheme::Jdm => jdm::header(c, w),
        MiniTheme::Winamp => {
            for i in 0..4 {
                c.fill(
                    Rect(14, 4 + i * 3, w - 28, 2),
                    if i < 2 { 0xffdf86 } else { 0x9d7437 },
                )
            }
            c.fill(Rect(w / 2 - 66, 0, 132, 17), super::layout::glow(c, 8));
            c.center(
                Rect(w / 2 - 66, 0, 132, 17),
                "S P O T I R U S T",
                12,
                800,
                INK,
            );
        }
        MiniTheme::Spider => {
            for i in 0..w / 30 {
                let h = 3 + (i * 13 % 11);
                c.fill(Rect(i * 30, 0, 29, h), 0x344362);
                c.fill(Rect(i * 30 + 5, h - 3, 3, 2), ICE)
            }
            c.fill(Rect(w - 18, 0, 2, 28), ICE);
            spider::sprite(c, w - 17, 26, 0., 1);
        }
        MiniTheme::Dolphins => {
            for i in (0..w).step_by(3) {
                let t = i as f32 * 0.033;
                c.fill(Rect(i, 0, 3, 8 + (t.sin() * 4.) as i32), 0x105587);
                c.fill(Rect(i, 0, 3, 5 + (t.cos() * 3.) as i32), BLUE)
            }
        }
    }
}
pub(super) fn trim(c: &Canvas, theme: MiniTheme, w: i32, y: i32, pos: u32) {
    match theme {
        MiniTheme::Classic => (),
        MiniTheme::Dolphins => {
            c.fill(Rect(0, y, w, 2), 0x105587);
            sea::floor(c, w, y, pos);
        }
        MiniTheme::Retro => retro::floor(c, w, y, pos),
        MiniTheme::Pixel => pixel::floor(c, w, y),
        MiniTheme::Gothic => gothic::floor(c, w, y),
        MiniTheme::Jdm => jdm::floor(c, w, y, pos),
        MiniTheme::Spider => {
            for i in 0..w / 16 {
                let h = 3 + i * 7 % 11;
                c.fill(Rect(i * 16, y - h, 15, h), 0x0a0e19);
                c.fill(
                    Rect(i * 16 + 4, y - h + 1, 3, 2),
                    if i % 3 == 0 { GREEN } else { ICE },
                );
            }
            c.fill(Rect(0, y, w, 2), GREEN);
            for x in [4, w - 7] {
                c.fill(Rect(x, y + 2, 3, 96), 0x93cbea)
            }
        }
        MiniTheme::Winamp => {
            for (i, color) in [0x0e0d19, 0xdedbec, 0x6f708b, 0x434563, 0x151627]
                .into_iter()
                .enumerate()
            {
                c.fill(Rect(0, y + i as i32, w, 1), color)
            }
            for i in 0..w / 8 {
                c.fill(Rect(i * 8, y + 94, 6, 2), 0x62637e)
            }
        }
    }
}
