//! Gothic: lancet windows, a rose window as the play key and candles.
use super::*;
use std::f32::consts::{PI, TAU};

const NIGHT: u32 = 0x120e16;
const STONE: u32 = 0x3b3342;
const EDGE: u32 = 0x5a4f63;
const LEAD: u32 = 0x0b080e;
const IRON: u32 = 0x4a4352;
const BONE: u32 = 0xe8dfd0;
const BLOOD: u32 = 0xb3202e;
const AMBER_GLASS: u32 = 0xd08a2e;
const SAPPHIRE: u32 = 0x2f4fa8;
const VIOLET: u32 = 0x6d3a8c;
const EMERALD: u32 = 0x2c7a58;
const MOON: u32 = 0xf1e6cc;

/// Pointed arch: `r` is its bounding box, the sides rise straight below it.
fn arch(Rect(x, y, w, h): Rect) -> Vec<(f32, f32)> {
    let (x, y, w, h) = (x as f32, y as f32, w as f32, h as f32);
    let rise = (w * 0.866).min(h);
    let spring = y + rise;
    let curve = |i: i32| {
        let a = PI / 3. * i as f32 / 8.;
        (a.cos() * w, a.sin() * w * rise / (w * 0.866))
    };
    let mut points = vec![(x, y + h)];
    points.extend((0..=8).map(|i| {
        let (dx, dy) = curve(i);
        (x + w - dx, spring - dy)
    }));
    points.extend((0..8).rev().map(|i| {
        let (dx, dy) = curve(i);
        (x + dx, spring - dy)
    }));
    points.push((x + w, y + h));
    points
}
fn inset(Rect(x, y, w, h): Rect, d: i32) -> Rect {
    Rect(x + d, y + d * 3 / 2, w - 2 * d, h - d * 3 / 2)
}

/// Petals around a point, coloured in turn.
fn rosette(c: &Canvas, (x, y): (f32, f32), r: f32, n: i32, colors: &[u32]) {
    for i in 0..n {
        let a = (i as f32 + 0.5) * TAU / n as f32;
        let half = PI / n as f32 * 0.8;
        let at = |turn: f32, reach: f32| {
            let (s, k) = (a + turn).sin_cos();
            (x + k * r * reach, y + s * r * reach)
        };
        let petal = [
            at(0., 0.36),
            at(-half, 0.66),
            at(-half * 0.95, 0.84),
            at(-half * 0.45, 0.95),
            at(0., 0.98),
            at(half * 0.45, 0.95),
            at(half * 0.95, 0.84),
            at(half, 0.66),
        ];
        c.polygon(&petal, colors[i as usize % colors.len()], 100);
    }
}

/// Tracery window: two stained lancets under a small rose.
fn window(c: &Canvas, r: Rect, turn: usize) {
    let glass = [SAPPHIRE, BLOOD, AMBER_GLASS, VIOLET, EMERALD];
    let pick = |i: usize| glass[(i + turn) % glass.len()];
    c.polygon(&arch(r), EDGE, 100);
    c.polygon(&arch(inset(r, 2)), STONE, 100);
    let inner = inset(r, 4);
    c.polygon(&arch(inner), LEAD, 100);
    let Rect(x, y, w, h) = inner;
    let half = w / 2 - 1;
    let top = y + w * 7 / 10;
    for (k, left) in [x + 1, x + w - half].into_iter().enumerate() {
        let pane = Rect(left, top, half - 1, h - (top - y));
        c.polygon(&arch(pane), pick(k), 100);
        let start = pane.1 + pane.2 * 9 / 10;
        let step = (pane.1 + pane.3 - start) / 3;
        for i in 0..3 {
            let row = start + i * step;
            let color = pick(k + 1 + i as usize);
            c.fill(Rect(left, row, pane.2, 1), LEAD);
            c.fill(Rect(left, row + 1, pane.2, step - 1), color);
            let (cx, cy) = (left as f32 + pane.2 as f32 / 2., (row + step / 2) as f32);
            let (dx, dy) = (pane.2 as f32 * 0.36, step as f32 * 0.36);
            let gem = [(cx, cy - dy), (cx + dx, cy), (cx, cy + dy), (cx - dx, cy)];
            c.polygon(&gem, mix(pick(k + 3 + i as usize), 0xffffff, 28), 100);
        }
    }
    let centre = (x as f32 + w as f32 / 2., y as f32 + w as f32 * 0.52);
    let radius = w as f32 * 0.27;
    c.disc(centre.0, centre.1, radius, LEAD, 100);
    rosette(c, centre, radius, 6, &[BLOOD, AMBER_GLASS]);
    c.disc(centre.0, centre.1, radius * 0.26, MOON, 100);
}

fn moon(c: &Canvas, x: f32, y: f32, r: f32) {
    for (k, percent) in [(1.7, 7), (1.4, 9), (1.18, 14)] {
        c.disc(x, y, r * k, MOON, percent);
    }
    c.disc(x, y, r, MOON, 100);
    for (dx, dy, k) in [(-0.35, -0.2, 0.2), (0.25, 0.3, 0.26), (0.3, -0.42, 0.12)] {
        c.disc(x + r * dx, y + r * dy, r * k, 0xd3c6aa, 100);
    }
}

fn bat(c: &Canvas, x: f32, y: f32, s: f32, pos: u32) {
    let flap = if (pos / 160).is_multiple_of(2) {
        -1.
    } else {
        0.55
    };
    for side in [-1., 1.] {
        let wing = [
            (x, y - s * 0.1),
            (x + side * s * 0.45, y + s * 0.38 * flap),
            (x + side * s, y + s * 0.2 * flap),
            (x + side * s * 0.8, y + s * (0.35 + 0.2 * flap)),
            (x + side * s * 0.5, y + s * (0.22 + 0.2 * flap)),
            (x + side * s * 0.3, y + s * 0.4),
            (x, y + s * 0.3),
        ];
        c.polygon(&wing, 0x07050a, 100);
        let ear = [
            (x, y),
            (x + side * s * 0.16, y - s * 0.3),
            (x + side * s * 0.18, y),
        ];
        c.polygon(&ear, 0x07050a, 100);
    }
}
/// Now and then a bat crosses `r`. It appears for a third of its round.
fn visitor(c: &Canvas, Rect(x, y, w, h): Rect, s: f32, pos: u32) {
    let t = (pos % 15000) as f32 / 5000.;
    if t < 1. {
        let px = x as f32 + s + (w as f32 - 2. * s) * t;
        let py = y as f32 + h as f32 * (0.35 + 0.16 * (t * 9.).sin());
        bat(c, px, py, s, pos);
    }
}

fn sky(c: &Canvas, Rect(x, y, w, h): Rect) {
    for i in (0..h).step_by(2) {
        let p = (i * 100 / h) as u32;
        c.fill(Rect(x, y + i, w, 2.min(h - i)), mix(0x1a1526, 0x44202f, p));
    }
}

pub(super) fn scene(c: &Canvas, r: Rect, pos: u32) {
    let Rect(x, y, w, h) = r;
    sky(c, r);
    // Windows stand on the right; the moon hangs in the open bay.
    let bay = (h * 46 / 100).max(22);
    // A narrow banner keeps the moon clear of the title with one window less.
    let count = if (200..640).contains(&w) { 2 } else { 3 };
    let right = x + w - bay / 4;
    let wall = right - bay * (12 + 115 * count) / 100;
    let open = wall - bay * 195 / 100;
    moon(
        c,
        open as f32 + bay as f32 * 0.7,
        y as f32 + h as f32 * 0.4,
        h as f32 * 0.23,
    );
    visitor(c, Rect(open - bay, y, 3 * bay, h), h as f32 * 0.12, pos);
    c.fill(Rect(wall, y, x + w - wall, h), 0x241e2b);
    for row in 0..h / 10 + 1 {
        let top = y + row * 10;
        c.fill(Rect(wall, top, x + w - wall, 1), 0x1b1620);
        for k in 0..(x + w - wall) / 22 + 1 {
            let left = wall + k * 22 + row % 2 * 11;
            if left < x + w {
                c.fill(Rect(left, top, 1, 10.min(y + h - top)), 0x1b1620);
            }
        }
    }
    c.fill(Rect(wall, y, 3, h), EDGE);
    for i in 0..count {
        let left = right - (count - i) * (bay + bay / 7);
        let top = y + h / 16;
        window(c, Rect(left, top, bay, h - h / 16 - h / 9), i as usize * 2);
        // Coloured light falls to the floor below each window.
        c.fill(Rect(left, y + h - h / 9, bay, h / 9), 0x3a2430);
    }
    c.fill(Rect(wall, y + h - h / 9, x + w - wall, 2), EDGE);
    // Thin iron railing across the open bay.
    let base = y + h;
    c.fill(Rect(x, base - h / 5, wall - x, 2), LEAD);
    for i in (4..wall - x).step_by(9) {
        spike(c, x + i, base - h / 5, base, h / 11, LEAD);
    }
}

fn spike(c: &Canvas, x: i32, rail: i32, base: i32, tall: i32, color: u32) {
    let (px, top) = (x as f32, rail as f32);
    c.fill(Rect(x - 1, rail, 2, base - rail), color);
    let tip = tall as f32;
    let head = [
        (px, top - tip),
        (px + tip * 0.32, top - tip * 0.42),
        (px, top + 1.),
        (px - tip * 0.32, top - tip * 0.42),
    ];
    c.polygon(&head, color, 100);
}

pub(super) fn banner(c: &Canvas, r: Rect, pos: u32) {
    scene(c, r, pos);
    let Rect(x, y, w, h) = r;
    for i in 0..10 {
        c.veil(Rect(x, y, w * (10 - i) / 18, h), NIGHT, 14);
    }
}

pub(super) fn preview(c: &Canvas, x: i32, y: i32, main: bool) {
    let r = Rect(x + 4, y + 4, 120, 48);
    if main {
        return scene(c, r, 9000);
    }
    c.fill(r, 0x1c1722);
    wheel(c, (x + 64) as f32, (y + 28) as f32, 21., true);
    for (i, tall) in [9, 14, 11].into_iter().enumerate() {
        for left in [x + 10 + 11 * i as i32, x + 89 + 11 * i as i32] {
            candle(c, left, y + 50, 6, tall, Some(0.5));
        }
    }
}

pub(super) fn header(c: &Canvas, w: i32) {
    c.fill(Rect(0, 0, w, 2), EDGE);
    for i in 0..w / 22 + 1 {
        let x = (i * 22) as f32;
        let drop = [(x, 1.), (x + 5., 1.), (x + 2.5, 9.)];
        c.polygon(&drop, EDGE, 100);
        let small = [(x + 11., 1.), (x + 16., 1.), (x + 13.5, 5.)];
        c.polygon(&small, IRON, 100);
    }
}

pub(super) fn floor(c: &Canvas, w: i32, y: i32) {
    for i in 0..w / 14 + 1 {
        spike(c, 7 + i * 14, y - 1, y, 7 + i % 2 * 3, IRON);
    }
    c.fill(Rect(0, y - 1, w, 2), EDGE);
    // Faint arcade along the lower edge.
    for i in 0..w / 34 + 1 {
        let r = Rect(i * 34, y + 80, 32, 18);
        c.polygon(&arch(r), 0x1a1420, 100);
        c.polygon(&arch(inset(r, 3)), 0x0e0a12, 100);
    }
}

/// Rose window; the glass is lit from behind while music plays.
fn wheel(c: &Canvas, x: f32, y: f32, r: f32, lit: bool) {
    let shine = |color| {
        if lit {
            mix(color, 0xffffff, 12)
        } else {
            mix(color, LEAD, 52)
        }
    };
    for (k, color) in [(1., 0x07050a), (0.97, EDGE), (0.91, STONE), (0.87, LEAD)] {
        c.disc(x, y, r * k, color, 100);
    }
    let glass = [BLOOD, SAPPHIRE, AMBER_GLASS, VIOLET].map(shine);
    rosette(c, (x, y), r * 0.86, 12, &glass);
    for i in 0..12 {
        let (s, k) = (i as f32 * TAU / 12.).sin_cos();
        c.disc(
            x + k * r * 0.79,
            y + s * r * 0.79,
            r * 0.055,
            shine(MOON),
            100,
        );
        c.disc(x + k * r * 0.94, y + s * r * 0.94, r * 0.03, 0x8a7d93, 100);
    }
}

/// `level` is the height of the flame; none leaves a smoking wick.
fn candle(c: &Canvas, x: i32, base: i32, w: i32, tall: i32, level: Option<f32>) {
    let top = base - tall;
    c.fill(Rect(x, top, w, tall), 0xcfc3ad);
    c.fill(Rect(x, top, w / 3, tall), BONE);
    c.fill(Rect(x + w - 1, top + tall / 4, 1, tall * 3 / 4), 0x9c8f7c);
    c.fill(Rect(x + w / 2, top - 3, 1, 3), 0x2a2228);
    let cx = x as f32 + w as f32 / 2. + 0.5;
    let foot = top as f32 - 1.;
    let Some(level) = level else {
        for (dx, dy) in [(0., 6.), (1.5, 10.), (-0.5, 14.)] {
            c.disc(cx + dx, foot - dy, 1.2, 0x8a8090, 45);
        }
        return;
    };
    let high = w as f32 * (0.9 + 2.6 * level);
    let wide = w as f32 * (0.34 + 0.16 * level);
    for k in [0.5, 0.36, 0.24] {
        c.disc(cx, foot - high * 0.42, high * k, BLUE, 7);
    }
    for (k, color) in [(1., 0xff8a2e), (0.72, 0xffc24d), (0.4, 0xfff3c4)] {
        let (h, r) = (high * k, wide * k);
        let flame = [
            (cx, foot - h),
            (cx + r * 0.55, foot - h * 0.6),
            (cx + r, foot - h * 0.28),
            (cx + r * 0.6, foot - h * 0.05),
            (cx, foot),
            (cx - r * 0.6, foot - h * 0.05),
            (cx - r, foot - h * 0.28),
            (cx - r * 0.55, foot - h * 0.6),
        ];
        c.polygon(&flame, color, 100);
    }
}

fn frame(c: &Canvas, r: Rect) {
    c.round(r, 6, 0x07050a);
    c.round(Rect(r.0 + 1, r.1 + 1, r.2 - 2, r.3 - 2), 5, EDGE);
    c.round(Rect(r.0 + 3, r.1 + 3, r.2 - 6, r.3 - 6), 4, 0x0d0a11);
}

impl App {
    pub(super) fn gothic_radio(&mut self, c: &mut Canvas, p: &Player, pos: u32, toggle: Action) {
        // Forged frame with a row of cusps between two rails.
        c.fill(Rect(0, 0, 600, 162), 0x231d2a);
        for (y, h, color) in [
            (0, 1, 0x7a6d85),
            (1, 2, IRON),
            (158, 2, IRON),
            (160, 2, LEAD),
        ] {
            c.fill(Rect(0, y, 600, h), color);
        }
        for x in [0, 597] {
            c.fill(Rect(x, 0, 3, 162), IRON);
        }
        let (text, hall) = (Rect(8, 7, 224, 106), Rect(368, 7, 224, 106));
        for r in [text, hall] {
            frame(c, r);
        }
        let loaded = self.player.is_some();
        let label = self.deck_status(p);
        c.fill(Rect(18, 15, 44, 15), BLOOD);
        let left = 40 - 3 * label.len() as i32;
        display::line(c, Rect(left, 19, 40, 7), label, 1, 0, BONE);
        let time = format!("{} / {}", clock(pos), clock(p.item.duration));
        let end = 222 - 6 * time.len() as i32;
        display::line(c, Rect(end, 19, 96, 7), &time, 1, 0, BLUE);
        let title = if loaded { &p.item.title } else { "SPOTIRUST" };
        display::line(c, Rect(18, 40, 204, 14), title, 2, pos, BONE);
        let artist = if loaded {
            &p.item.artist
        } else {
            "Spotify bekleniyor"
        };
        c.text(Rect(18, 56, 204, 21), artist, 15, 600, BLUE);
        display::line(c, Rect(18, 81, 26, 7), "NEXT", 1, 0, 0x9a8ca6);
        let next = self.queue.items.first().map_or("—", |s| s.title.as_str());
        display::line(c, Rect(48, 81, 174, 7), next, 1, pos, 0xb8abc2);
        let hot = p.item.duration > 0 && self.target(Rect(18, 92, 205, 17), Action::Seek);
        let n = (204 * pos as u64 / p.item.duration.max(1) as u64) as i32;
        c.fill(Rect(18, 99, 205, 3), 0x3a3142);
        c.fill(Rect(18, 99, n, 3), BLOOD);
        let (x, r) = ((18 + n) as f32, if hot { 6.5 } else { 5.5 });
        let gem = |r: f32| {
            [
                (x, 100.5 - r),
                (x + r, 100.5),
                (x, 100.5 + r),
                (x - r, 100.5),
            ]
        };
        c.polygon(&gem(r), BONE, 100);
        c.polygon(&gem(r - 2.), BLOOD, 100);

        // Candles stand before the night; their flames follow the music.
        let night = Rect(hall.0 + 3, hall.1 + 3, hall.2 - 6, hall.3 - 6);
        sky(c, night);
        moon(c, 566., 30., 11.);
        visitor(c, Rect(night.0, night.1, night.2, 50), 13., pos);
        let levels = self.deck_levels(p);
        for i in 0..10 {
            let tall = [24, 34, 28, 40, 31, 36, 26, 38, 30, 22][i];
            let flame = p.playing.then(|| deck::level(&levels, i, 10));
            candle(c, 380 + 21 * i as i32, 106, 11, tall, flame);
        }
        c.fill(Rect(night.0, 106, night.2, 4), IRON);
        c.fill(Rect(night.0, 106, night.2, 1), EDGE);

        let hot = self.target(Rect(242, 14, 116, 134), toggle.clone());
        for x in [236, 361] {
            c.fill(Rect(x, 3, 3, 155), IRON);
        }
        let hood = Rect(238, 4, 124, 154);
        c.polygon(&arch(hood), EDGE, 100);
        c.polygon(&arch(inset(hood, 3)), 0x17121c, 100);
        wheel(c, 300., 86., 57., p.playing);
        c.disc(300., 86., 20., 0x07050a, 100);
        c.disc(300., 86., 18., if hot { BLOOD } else { 0x241a26 }, 100);
        c.icon(
            Rect(280, 66, 40, 40),
            if p.playing { "\u{e769}" } else { "\u{e768}" },
            20,
            if hot { BONE } else { BLUE },
        );
        let keys = self.deck_keys(
            p,
            toggle,
            [
                Rect(140, 119, 42, 34),
                Rect(188, 119, 42, 34),
                Rect(278, 64, 44, 44),
                Rect(370, 119, 42, 34),
                Rect(418, 119, 42, 34),
                Rect(466, 119, 42, 34),
                Rect(548, 119, 42, 34),
            ],
        );
        for (i, k) in keys.iter().enumerate().filter(|(i, _)| *i != 2) {
            let Rect(x, y, w, h) = k.r;
            c.round(k.r, 5, 0x07050a);
            c.round(
                Rect(x + 1, y + 1, w - 2, h - 2),
                4,
                if k.on { BLUE } else { EDGE },
            );
            let face = if k.hot { 0x4a2430 } else { 0x1d1723 };
            c.round(Rect(x + 2, y + 2, w - 4, h - 4), 3, face);
            let color = if k.on || k.hot { BLUE } else { BONE };
            c.icon(k.r, k.icon, if i == 6 { 15 } else { 16 }, color);
        }
        c.round(Rect(8, 118, 126, 36), 5, 0x100c14);
        self.mini_sliders(c, Rect(13, 118, 116, 36), p.volume);
    }
}
