//! Retrowave: a striped sunset, a neon grid and a night-glass display.
use super::*;

const NIGHT: u32 = 0x0d0721;
const GLASS: u32 = 0x130a2c;
const PINK: u32 = 0xff3fa4;
const VIOLET: u32 = 0x8b3dff;
const SUN: u32 = 0xffd75e;
const WHITE: u32 = 0xfff2fc;
const MUTED: u32 = 0xc3a4e6;
const RED: u32 = 0xff2d55;
const NEON: u32 = 0x59e6ff;
const ROAD: u32 = 0x0a0419;
const SHADE: u32 = 0x0b0418;

/// Left half of the car seen from behind; the right half mirrors it.
const CAR: [&[u8; 19]; 16] = [
    b".......############",
    b"......#cccccccccccc",
    b".....#wwwwwwwwwwwww",
    b"....#wwwwwwwwwwwwww",
    b"...#wwwwwwwwwwwwwww",
    b".hhhhhhhhhhhhhhhhhh",
    b"##bb###############",
    b".#bbbbbbbbbbbbbbbbb",
    b"#bbbbbbbbbbbbbbbbbb",
    b"#b#rrrrrrrrr#######",
    b"#b#pppppppppp#yyyyy",
    b"#b############yyyyy",
    b"#dddddddddddddddddd",
    b".##################",
    b".#####............o",
    b"..####.............",
];

fn car(c: &Canvas, cx: i32, bottom: i32, pos: u32) {
    // The body shivers by a pixel while the tyres keep to the road.
    let bounce = i32::from((pos / 110).is_multiple_of(4));
    let top = bottom - CAR.len() as i32;
    for (i, spread) in [(0, 15), (1, 13), (2, 10)] {
        let glow = mix(ROAD, RED, 60 - 18 * i as u32);
        c.fill(Rect(cx - 17 + i, bottom + i, spread, 1), glow);
        c.fill(Rect(cx + 17 - i - spread, bottom + i, spread, 1), glow);
    }
    for (dy, row) in CAR.iter().enumerate() {
        let lift = if dy < 13 { bounce } else { 0 };
        for (dx, pixel) in row.iter().enumerate() {
            let color = match pixel {
                b'#' => 0x07030f,
                b'c' | b'o' => NEON,
                b'w' => mix(0x2b1763, 0xff8a6b, dy as u32 * 16),
                b'h' => 0xb48cff,
                b'b' => 0x6a32d6,
                b'd' => 0x3c1a86,
                b'r' => 0xff6f8f,
                b'p' => RED,
                b'y' => 0xffe9a8,
                _ => continue,
            };
            let offset = (row.len() - dx) as i32;
            for x in [cx - offset, cx + offset - 1] {
                c.fill(Rect(x, top + dy as i32 - lift, 1, 1), color);
            }
        }
    }
}

/// Palm silhouette with a neon rim. `lean` is -1 or 1.
fn palm(c: &Canvas, x: i32, base: i32, height: i32, lean: i32) {
    let trunk = height * 3 / 4;
    let bend = |t: f32| (lean as f32 * height as f32 * 0.16 * t * t).round() as i32;
    for i in 0..trunk {
        let left = x + bend(i as f32 / trunk as f32);
        let width = if i < trunk / 5 { 4 } else { 3 };
        let rim = if lean > 0 { left + width } else { left - 1 };
        c.fill(Rect(left, base - i, width, 1), SHADE);
        c.fill(
            Rect(rim, base - i, 1, 1),
            if i % 4 == 0 { 0x59205f } else { 0xb52f86 },
        );
    }
    let (cx, cy) = (x + 1 + bend(1.), base - trunk);
    let reach = height as f32 * 0.36;
    for (length, rise, drop) in [
        (1.0f32, 0.35f32, 1.25f32),
        (1.0, 0.75, 1.0),
        (0.75, 1.15, 0.95),
        (0.95, -0.1, 0.95),
        (0.25, 1.15, 0.55),
    ] {
        for side in [-1., 1.] {
            let n = reach as i32 + 2;
            for i in 0..=n {
                let t = i as f32 / n as f32;
                let px = cx + (side * length * reach * t).round() as i32;
                let py = cy + (reach * (drop * t * t - rise * t)).round() as i32;
                // Leaflets hang longest in the middle of a frond.
                let hang = (height as f32 * 0.085 * (1. - (2. * t - 0.9).abs())) as i32;
                let hang = (hang + 1).max(1) - i32::from(i % 2 == 1 && hang > 1);
                c.fill(Rect(px, py, 1, hang + 1), SHADE);
                c.fill(
                    Rect(px, py - 1, 1, 1),
                    mix(PINK, 0x9b5cff, (t * 100.) as u32),
                );
            }
        }
    }
    c.fill(Rect(cx - 1, cy, 3, 3), SHADE);
}

/// Dark road with neon edges; its centre line and lamps rush to the viewer.
fn road(c: &Canvas, Rect(x, y, w, h): Rect, cx: i32, pos: u32) {
    let half = |dy: i32| 2 + 45 * dy / 59;
    for dy in 1..h {
        let s = half(dy);
        let edge = if dy > h / 2 { 2 } else { 1 };
        c.fill(Rect(cx - s, y + dy, 2 * s, 1), ROAD);
        c.fill(Rect(cx - s - edge, y + dy, edge, 1), PINK);
        c.fill(Rect(cx + s, y + dy, edge, 1), PINK);
    }
    let shift = (pos % 700) as f32 / 700.;
    let at = |depth: f32| (depth * depth * h as f32) as i32;
    for k in 0..6 {
        let near = (k as f32 + shift) / 6.;
        for dy in at(near).max(1)..at(near + 0.075).min(h) {
            let s = (half(dy) / 9).max(1);
            c.fill(Rect(cx - s / 2, y + dy, s, 1), SUN);
        }
    }
    for k in 0..3 {
        let depth = (k as f32 + (pos % 2100) as f32 / 2100.) / 3.;
        let dy = at(depth);
        let height = 1 + dy * 26 / 59;
        let away = half(dy) + 3 + dy * 13 / 59;
        for px in [cx - away, cx + away] {
            if dy > 2 && px > x + 1 && px < x + w - 3 {
                let width = 1 + dy / 28;
                let top = y + dy - height;
                c.fill(Rect(px, top, width, height), 0x5c3aa8);
                c.fill(Rect(px, top, width, 1 + dy / 18), NEON);
            }
        }
    }
}

/// Sky, sun, palms and a car on a neon road that rolls with the song.
pub(super) fn scene(c: &Canvas, Rect(x, y, w, h): Rect, cx: i32, pos: u32) {
    let horizon = h * 64 / 100;
    for i in (0..horizon).step_by(2) {
        let p = (i * 100 / horizon) as u32;
        c.fill(
            Rect(x, y + i, w, 2.min(horizon - i)),
            mix(NIGHT, 0x7a1f78, p * p / 100),
        );
    }
    // Stars stay in the upper sky and twinkle while the song moves.
    for i in 0..w / 13 {
        let dx = (i * 97 + 31) % w.max(1);
        let dy = (i * 53 + 7) % (horizon * 6 / 10).max(1);
        let bright = (pos / 500 + i as u32).is_multiple_of(5);
        c.fill(
            Rect(x + dx, y + dy, 1, 1),
            if bright { WHITE } else { 0x9a78c9 },
        );
    }
    let radius = horizon * 54 / 100;
    let cy = horizon - radius * 45 / 100;
    for dy in -radius..(horizon - cy) {
        // Dark bands get thicker towards the horizon.
        let low = dy + radius / 6;
        if low > 0 && low % 7 < 1 + low * 3 / radius.max(1) {
            continue;
        }
        let half = (((radius * radius - dy * dy) as f32).sqrt()) as i32;
        let (l, r) = ((cx - half).max(x), (cx + half).min(x + w));
        let p = ((dy + radius) * 100 / (horizon - cy + radius)) as u32;
        c.fill(Rect(l, y + cy + dy, r - l, 1), mix(SUN, PINK, p));
    }
    // Two mountain ranges frame the sun.
    for i in 0..w {
        let away = (x + i - cx).abs() - radius;
        if away < -radius / 5 {
            continue;
        }
        let ridge = [7, 15, 9, 19, 12, 23, 14, 18];
        let step = 17;
        let k = (i / step) as usize;
        let (a, b) = (ridge[k % 8], ridge[(k + 1) % 8]);
        let shape = a + (b - a) * (i % step) / step;
        let height = (shape * horizon / 62).min((away + radius / 5) * 2 / 3 + 1);
        c.fill(Rect(x + i, y + horizon - height, 1, height), 0x1b0d3d);
        c.fill(Rect(x + i, y + horizon - height, 1, 1), BLUE);
    }
    let floor = Rect(x, y + horizon, w, h - horizon);
    grid(c, floor, cx, pos, NIGHT, VIOLET, PINK);
    road(c, floor, cx, pos);
    let away = radius + horizon * 9 / 100;
    let height = horizon * 70 / 100;
    palm(c, cx - away, y + horizon + 2, height, 1);
    palm(c, cx + away - 3, y + horizon + 2, height, -1);
    car(c, cx, y + h - 3 - (h - horizon) / 12, pos);
}

fn grid(c: &Canvas, Rect(x, y, w, h): Rect, cx: i32, pos: u32, floor: u32, line: u32, edge: u32) {
    c.fill(Rect(x, y, w, h), floor);
    for dy in 1..h {
        let spread = 6. + 46. * dy as f32 / h as f32;
        let reach = (w as f32 / spread) as i32 + 1;
        let color = mix(floor, line, 35 + (50 * dy / h) as u32);
        for k in -reach..=reach {
            let px = cx + (k as f32 * spread) as i32;
            if px >= x && px < x + w {
                c.fill(Rect(px, y + dy, 1, 1), color);
            }
        }
    }
    let shift = (pos % 700) as f32 / 700.;
    for k in 0..7 {
        let depth = (k as f32 + shift) / 7.;
        let dy = (depth * depth * h as f32) as i32;
        c.fill(
            Rect(x, y + dy, w, 1),
            mix(floor, line, 40 + (55. * depth) as u32),
        );
    }
    c.fill(Rect(x, y, w, 1), edge);
}

pub(super) fn preview(c: &Canvas, x: i32, y: i32) {
    scene(c, Rect(x + 4, y + 4, 120, 48), x + 64, 0);
}

pub(super) fn header(c: &Canvas, w: i32) {
    for i in (0..w).step_by(4) {
        c.fill(
            Rect(i, 0, 4, 3),
            mix(PINK, 0x39dfff, (i * 100 / w.max(1)) as u32),
        );
    }
}

/// A dim grid behind the bottom bar, dark enough to keep labels readable.
pub(super) fn floor(c: &Canvas, w: i32, y: i32, pos: u32) {
    grid(c, Rect(0, y, w, 98), w / 2, pos, 0x110827, 0x3c1c68, PINK);
    c.fill(Rect(0, y + 1, w, 1), 0x7a1f78);
}

fn key(c: &mut Canvas, r: Rect, icon: &str, on: bool, hot: bool, primary: bool) {
    let edge = if primary || on { PINK } else { BLUE };
    let face = match (primary, hot) {
        (true, true) => 0xff70bc,
        (true, false) => PINK,
        (false, true) => 0x3a1f6b,
        _ => 0x1d1040,
    };
    c.round(r, 7, edge);
    c.round(Rect(r.0 + 1, r.1 + 1, r.2 - 2, r.3 - 2), 6, face);
    c.icon(
        r,
        icon,
        if primary { 20 } else { 16 },
        if primary {
            WHITE
        } else if on {
            PINK
        } else if hot {
            WHITE
        } else {
            ICE
        },
    );
}

fn bars(c: &Canvas, r: Rect, levels: &spectrum::Levels) {
    let n = 13;
    for i in 0..n {
        let range = i * levels.len() / n..(i + 1) * levels.len() / n;
        let level = levels[range].iter().copied().fold(0., f32::max);
        let lit = (level * 12.).round() as i32;
        for j in 0..12 {
            c.fill(
                Rect(r.0 + i as i32 * 6, r.1 + r.3 - 3 - j * 4, 4, 3),
                if j < lit {
                    mix(PINK, SUN, (j * 100 / 11) as u32)
                } else {
                    0x2a1650
                },
            );
        }
    }
}

impl App {
    pub(super) fn retro_radio(&mut self, c: &mut Canvas, p: &Player, pos: u32, toggle: Action) {
        scene(c, Rect(0, 0, 600, 162), 88, pos);
        for (inset, color) in [(0, PINK), (1, 0x7a1f78)] {
            let (w, h) = (600 - 2 * inset, 162 - 2 * inset);
            c.fill(Rect(inset, inset, w, 1), color);
            c.fill(Rect(inset, 161 - inset, w, 1), color);
            c.fill(Rect(inset, inset, 1, h), color);
            c.fill(Rect(599 - inset, inset, 1, h), color);
        }
        c.round(Rect(176, 8, 416, 98), 8, BLUE);
        c.round(Rect(177, 9, 414, 96), 7, GLASS);
        for y in (12..102).step_by(3) {
            c.fill(Rect(180, y, 408, 1), 0x170d35);
        }
        let loaded = self.player.is_some();
        let label = if p.playing {
            "PLAY"
        } else if loaded {
            "PAUSE"
        } else {
            "READY"
        };
        c.fill(Rect(189, 15, 44, 15), PINK);
        display::line(
            c,
            Rect(211 - 3 * label.len() as i32, 19, 40, 7),
            label,
            1,
            0,
            WHITE,
        );
        display::line(c, Rect(245, 19, 26, 7), "NEXT", 1, 0, BLUE);
        let next = self.queue.items.first().map_or("—", |s| s.title.as_str());
        display::line(c, Rect(277, 19, 199, 7), next, 1, pos, MUTED);
        let time = format!("{} / {}", clock(pos), clock(p.item.duration));
        display::line(
            c,
            Rect(579 - 6 * time.len() as i32, 19, 96, 7),
            &time,
            1,
            0,
            ICE,
        );
        // A one-pixel magenta ghost gives the title its neon glow.
        let title = if loaded { &p.item.title } else { "SPOTIRUST" };
        display::line(c, Rect(191, 42, 298, 14), title, 2, pos, 0x8c2470);
        display::line(c, Rect(190, 41, 298, 14), title, 2, pos, WHITE);
        c.text(
            Rect(190, 60, 295, 22),
            if loaded {
                &p.item.artist
            } else {
                "Spotify bekleniyor"
            },
            15,
            600,
            BLUE,
        );
        bars(
            c,
            Rect(501, 32, 78, 48),
            if p.playing {
                &self.meter.levels
            } else {
                &[0.; spectrum::BANDS]
            },
        );
        let hot = p.item.duration > 0 && self.target(Rect(190, 84, 389, 19), Action::Seek);
        let n = (388 * pos as u64 / p.item.duration.max(1) as u64) as i32;
        c.fill(Rect(190, 92, 389, 3), 0x3a1f6b);
        for i in (0..n).step_by(4) {
            c.fill(
                Rect(190 + i, 92, 4.min(n - i), 3),
                mix(VIOLET, PINK, (i * 100 / 388) as u32),
            );
        }
        c.circle(190 + n, 93, if hot { 6 } else { 5 }, WHITE);
        c.circle(190 + n, 93, 3, PINK);
        let added = self.added();
        for (x, w, icon, on, action) in [
            (
                187,
                34,
                "\u{e8b1}",
                p.shuffle,
                Action::Send(Command::Shuffle(!p.shuffle)),
            ),
            (224, 36, "\u{e892}", false, Action::Send(Command::Previous)),
            (
                263,
                46,
                if p.playing { "\u{e769}" } else { "\u{e768}" },
                false,
                toggle,
            ),
            (312, 36, "\u{e893}", false, Action::Send(Command::Next)),
            (
                351,
                34,
                if p.repeat == Repeat::Track {
                    "\u{e8ed}"
                } else {
                    "\u{e8ee}"
                },
                p.repeat != Repeat::Off,
                Action::Send(Command::Repeat(p.repeat.next())),
            ),
            (
                388,
                34,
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
            (549, 38, "\u{e740}", false, Action::Mini),
        ] {
            let r = Rect(x, 114, w, 38);
            let hot = self.target(r, action);
            key(c, r, icon, on, hot, w == 46);
        }
        c.round(Rect(427, 113, 117, 40), 7, 0x1d1040);
        self.mini_sliders(c, Rect(430, 115, 110, 36), p.volume);
    }
}
