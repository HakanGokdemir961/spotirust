//! Pixel garden: a pastel evening, a cat in the grass and a handheld console.
use super::progress::sprite;
use super::*;

const NIGHT: u32 = 0x2b2640;
const CREAM: u32 = 0xfff3e4;
const PEACH: u32 = 0xf4a6b7;
const MEADOW: u32 = 0x7cc79b;
const GRASS: u32 = 0x5aa883;
const BLOOMS: [u32; 4] = [0xf4a6b7, 0xfff3e4, 0xc9b1f2, 0xffc98a];

const WALK: [[&str; 13]; 2] = [
    [
        "oo..............o...o.",
        "obo............obo.obo",
        ".obo...........obbbbbo",
        ".obo...........obebbeo",
        "..obo..oooooooobbbpbbo",
        "..obbobbbbbbbbbbbbbbo.",
        "...obbbsbbsbbbbbbooo..",
        "...obbbsbbsbbbbbbo....",
        "...obbbbbbbbbbbbbo....",
        "...obbllllllllbbbo....",
        "...obo.obo..obo.obo...",
        "...obo..obo.obo..obo..",
        "...ooo..ooo.ooo..ooo..",
    ],
    [
        ".oo.............o...o.",
        ".obo...........obo.obo",
        ".obo...........obbbbbo",
        "..obo..........obebbeo",
        "..obo..oooooooobbbpbbo",
        "..obbobbbbbbbbbbbbbbo.",
        "...obbbsbbsbbbbbbooo..",
        "...obbbsbbsbbbbbbo....",
        "...obbbbbbbbbbbbbo....",
        "...obbllllllllbbbo....",
        "....obobo....obobo....",
        "....obobo....obobo....",
        "....ooooo....ooooo....",
    ],
];
/// Asleep, then with an ear and the tail lifted for the music.
const NAP: [[&str; 12]; 2] = [
    [
        "..................o....o..",
        "..................oo..oo..",
        ".......ooooooo....obo.obo.",
        ".....oobbbbbbboo..obbbbbbo",
        "...oobbbsbbsbbbboobbbbbbbo",
        "..obbbbbsbbsbbbbbobeebbeeo",
        ".obbbbbbbbbbbbbbbobbbppbbo",
        ".obbbbbbbbbbbbbbbbobbbbbo.",
        "obbobbbbbbbbbbbbbbbooooo..",
        "obbooooooooobbbbbbbbllo...",
        ".obbbbbbbbbbbooooooooo....",
        "..ooooooooooo.............",
    ],
    [
        "...................o......",
        "..................obo...oo",
        "oo.....ooooooo....obo.obbo",
        "obo..oobbbbbbboo..obbbbbbo",
        "oboooobbsbbsbbbboobbbbbbbo",
        "obbobbbbsbbsbbbbbobeebbeeo",
        ".obbbbbbbbbbbbbbbobbbppbbo",
        ".obbbbbbbbbbbbbbbbobbbbbo.",
        "..obbbbbbbbbbbbbbbbooooo..",
        "..obbbbbbbbbbbbbbbbbllo...",
        "..obbbbbbbbbbooooooooo....",
        "...oooooooooo.............",
    ],
];

fn cat(c: &Canvas, at: (i32, i32), size: i32, art: &[&str]) {
    sprite(c, at, size, art, |k| {
        Some(match k {
            b'o' => 0x4a3350,
            b'b' => 0xffe0bd,
            b's' => 0xe79a6a,
            b'l' => 0xffffff,
            b'e' => 0x33233a,
            b'p' => 0xf08aa0,
            _ => return None,
        })
    });
}

/// `x` is the stem, `base` the ground; one square of the bloom is `size` wide.
fn flower(c: &Canvas, x: i32, base: i32, stem: i32, size: i32, color: u32) {
    c.fill(Rect(x, base - stem, size, stem), 0x3f8a68);
    if stem > 5 * size {
        c.fill(Rect(x + size, base - stem / 2, size, size), 0x3f8a68);
        c.fill(
            Rect(x + 2 * size, base - stem / 2 - size, size, size),
            0x3f8a68,
        );
    }
    let top = base - stem;
    c.fill(Rect(x - size, top - size, 3 * size, size), color);
    c.fill(Rect(x, top - 2 * size, size, 3 * size), color);
    c.fill(Rect(x, top - size, size, size), 0xf2b134);
}

fn cloud(c: &Canvas, area: Rect, x: i32, y: i32, size: i32, color: u32) {
    for (dx, dy, w, h) in [(0, 3, 16, 3), (2, 1, 11, 2), (4, 0, 5, 1), (1, 6, 13, 1)] {
        let r = Rect(x + dx * size, y + dy * size, w * size, h * size).cut(area);
        c.fill(
            r,
            if dy == 6 {
                mix(color, 0x8f7fc4, 40)
            } else {
                color
            },
        );
    }
}

fn sky(c: &Canvas, Rect(x, y, w, h): Rect) {
    let steps = [
        0x7f74b8, 0x9483c4, 0xb193cb, 0xd0a2c9, 0xecb0c0, 0xf8c3b4, 0xffd9b8,
    ];
    let n = steps.len() as i32;
    for (i, color) in steps.into_iter().enumerate() {
        let (top, end) = (h * i as i32 / n, h * (i as i32 + 1) / n);
        c.fill(Rect(x, y + top, w, end - top), color);
        // A dotted row softens the step to the next colour.
        if i > 0 {
            for dx in (0..w - 1).step_by(6) {
                c.fill(Rect(x + dx, y + top - 2, 3.min(w - dx), 2), color);
            }
        }
    }
}

fn hills(c: &Canvas, Rect(x, y, w, h): Rect, size: i32) {
    for (length, lift, low, color, rim) in [
        (0.021f32, 0.30f32, 0.42f32, 0x8f86c0, 0xa79bd0),
        (0.034, 0.16, 0.26, MEADOW, 0xa8e0b6),
    ] {
        for i in (0..w).step_by(size as usize) {
            let a = i as f32 * length + low * 9.;
            let height = (h as f32 * (low + lift * (a.sin() * 0.5 + 0.2))) as i32 / size * size;
            let run = size.min(w - i);
            c.fill(Rect(x + i, y + h - height, run, height), color);
            c.fill(Rect(x + i, y + h - height, run, size), rim);
        }
    }
}

pub(super) fn scene(c: &Canvas, r: Rect, pos: u32, size: i32) {
    let Rect(x, y, w, h) = r;
    sky(c, r);
    let drift = (pos / 400) as i32;
    for (i, (dy, big)) in [(6, 2), (18, 1), (9, 2), (24, 1), (4, 1)]
        .into_iter()
        .enumerate()
    {
        let track = w + 80;
        let dx = (i as i32 * 173 + 40 + drift * big) % track - 40;
        let scale = (big * size / 2).max(1);
        cloud(c, r, x + dx, y + dy * h / 100 + 2, scale, CREAM);
    }
    hills(c, r, size);
    let ground = 6 * size;
    c.fill(Rect(x, y + h - ground, w, ground), GRASS);
    for i in (0..w - size).step_by(5 * size as usize) {
        let tall = 1 + i / size * 7 % 3;
        c.fill(
            Rect(
                x + i,
                y + h - ground - tall * size / 2,
                size,
                tall * size / 2,
            ),
            GRASS,
        );
    }
    let sway = |i: i32| i32::from((pos / 600 + i as u32).is_multiple_of(3));
    for i in 0..w / (17 * size) {
        let left = x + 8 * size + i * 17 * size;
        let stem = (4 + i * 5 % 7) * size;
        let color = BLOOMS[i as usize * 3 % 4];
        flower(c, left + sway(i), y + h - 2 * size, stem, size, color);
    }
}

pub(super) fn banner(c: &Canvas, r: Rect, pos: u32) {
    let Rect(x, y, w, h) = r;
    scene(c, r, pos, 2);
    let ear = usize::from(pos / 900 % 4 == 3);
    cat(c, (x + w - 112, y + h - 36), 2, &NAP[ear]);
    // Narrow steps, because the light sky shows every edge.
    for i in 0..48 {
        c.veil(Rect(x, y, w * (48 - i) / 60, h), NIGHT, 4);
    }
}

pub(super) fn preview(c: &Canvas, x: i32, y: i32, main: bool) {
    if main {
        scene(c, Rect(x + 4, y + 4, 120, 48), 0, 1);
        cat(c, (x + 58, y + 34), 1, &NAP[0]);
        return;
    }
    c.fill(Rect(x + 4, y + 4, 120, 48), PEACH);
    c.fill(Rect(x + 30, y + 8, 68, 40), NIGHT);
    c.fill(Rect(x + 33, y + 11, 62, 34), BLUE);
    c.fill(Rect(x + 33, y + 39, 62, 6), GRASS);
    cat(c, (x + 36, y + 29), 1, &NAP[0]);
    for (i, stem) in [9, 15, 11, 18].into_iter().enumerate() {
        flower(c, x + 69 + 7 * i as i32, y + 40, stem, 1, BLOOMS[i]);
    }
    c.fill(Rect(x + 13, y + 20, 5, 15), NIGHT);
    c.fill(Rect(x + 8, y + 25, 15, 5), NIGHT);
    for (dx, dy) in [(111, 20), (104, 30)] {
        c.fill(Rect(x + dx, y + dy, 6, 6), 0x9d6fb8);
    }
}

pub(super) fn header(c: &Canvas, w: i32) {
    for i in 0..w / 26 + 1 {
        let (x, deep) = (i * 26, i * 5 % 3);
        c.fill(Rect(x, 0, 26, 3), 0xd0a2c9);
        c.fill(Rect(x + 3, 3, 18, 2 + deep), 0xd0a2c9);
        c.fill(Rect(x + 3, 0, 18, 2 + deep), CREAM);
    }
}

pub(super) fn floor(c: &Canvas, w: i32, y: i32) {
    c.fill(Rect(0, y, w, 3), GRASS);
    for i in (0..w).step_by(8) {
        let tall = 2 + i / 8 * 7 % 4;
        c.fill(Rect(i, y - tall, 2, tall), GRASS);
        c.fill(Rect(i + 4, y - 1, 2, 1), MEADOW);
    }
    for i in 0..w / 90 {
        let x = 30 + i * 90 + i * 37 % 40;
        flower(c, x, y, 5 + i % 3 * 2, 2, BLOOMS[i as usize % 4]);
    }
}

/// The lawn grows behind the walking cat and flowers open in its wake.
pub(super) fn lawn(
    c: &Canvas,
    (x, y, w): (i32, i32, i32),
    played: Option<(i32, bool)>,
    left: i32,
    pos: u32,
) {
    c.fill(Rect(x, y + 5, w, 4), 0x4a4166);
    for i in (6..w).step_by(18) {
        c.fill(Rect(x + i, y + 6, 2, 2), 0x64598a);
    }
    let Some((n, hot)) = played else { return };
    c.fill(Rect(x, y + 5, n, 4), GRASS);
    c.fill(Rect(x, y + 5, n, 1), MEADOW);
    for i in (0..n - 1).step_by(4) {
        let tall = 1 + i / 4 * 5 % 4;
        c.fill(Rect(x + i, y + 5 - tall, 2, tall), MEADOW);
    }
    for (k, i) in (8..n - 16).step_by(22).enumerate() {
        // Young flowers right behind the cat are still short.
        let stem = (4 + k as i32 * 5 % 5).min(1 + (n - 16 - i) / 4);
        flower(c, x + i, y + 5, stem, 2, BLOOMS[k % 4]);
    }
    let step = (pos / 200 % 2) as usize;
    cat(c, (left, y - 7 - i32::from(hot)), 1, &WALK[step]);
}

fn slab(c: &Canvas, Rect(x, y, w, h): Rect, step: i32, color: u32) {
    c.fill(Rect(x + step, y, w - 2 * step, h), color);
    c.fill(Rect(x, y + step, w, h - 2 * step), color);
}

impl App {
    pub(super) fn pixel_radio(&mut self, c: &mut Canvas, p: &Player, pos: u32, toggle: Action) {
        const SHELL: u32 = 0xf2b8c6;
        const LIGHT: u32 = 0xffdbe0;
        const SHADE: u32 = 0xc98aa8;
        const PLUM: u32 = 0x6a4a80;
        c.fill(Rect(0, 0, 600, 162), NIGHT);
        slab(c, Rect(0, 0, 600, 162), 4, SHADE);
        slab(c, Rect(0, 0, 600, 157), 4, SHELL);
        c.fill(Rect(6, 2, 588, 3), LIGHT);

        // The screen and its glass.
        slab(c, Rect(124, 7, 394, 147), 4, NIGHT);
        let glass = c.theme.color(BLUE);
        let (dark, soft) = if crate::theme::contrast(glass) == NAV {
            (mix(glass, 0x241d38, 88), mix(glass, 0x241d38, 66))
        } else {
            (mix(glass, 0xffffff, 92), mix(glass, 0xffffff, 66))
        };
        c.fill(Rect(133, 14, 376, 118), BLUE);
        for y in (16..108).step_by(4) {
            c.fill(Rect(133, y, 376, 1), mix(glass, 0xffffff, 16));
        }
        cloud(
            c,
            Rect(133, 14, 376, 118),
            316,
            66,
            2,
            mix(glass, 0xffffff, 45),
        );
        let ink = Ink(dark, glass, soft, dark, soft);
        self.deck_text(c, p, pos, (142, 19, 358), 358, ink);

        let ground = 112;
        c.fill(Rect(133, ground, 376, 20), GRASS);
        for i in 0..94 {
            let tall = 1 + i * 7 % 4;
            c.fill(Rect(133 + i * 4, ground - tall, 2, tall), GRASS);
        }
        let levels = self.deck_levels(p);
        for i in 0..14 {
            // Stems follow the music and stay clear of the artist's name.
            let stem = 6 + (deck::level(&levels, i, 14) * 30.) as i32 / 2 * 2;
            let x = 322 + 13 * i as i32;
            flower(c, x, ground, stem, 2, BLOOMS[i * 3 % 4]);
        }
        let awake = p.playing && pos / 450 % 2 == 1;
        cat(c, (252, ground - 21), 2, &NAP[usize::from(awake)]);
        if !p.playing {
            for (x, y, s) in [(306, 88, 1), (312, 78, 1)] {
                c.fill(Rect(x, y, 5 * s, s), dark);
                c.fill(Rect(x + 3 * s, y + s, s, s), dark);
                c.fill(Rect(x + 2 * s, y + 2 * s, s, s), dark);
                c.fill(Rect(x + s, y + 3 * s, s, s), dark);
                c.fill(Rect(x, y + 4 * s, 5 * s, s), dark);
            }
        }
        let hot = p.item.duration > 0 && self.target(Rect(142, 114, 358, 18), Action::Seek);
        let n = (357 * pos as u64 / p.item.duration.max(1) as u64) as i32;
        c.fill(Rect(142, 121, 358, 4), 0x2f6b52);
        c.fill(Rect(142, 121, n, 4), CREAM);
        slab(
            c,
            Rect(142 + n - 5, 118, 10, 10),
            2,
            if hot { CREAM } else { PEACH },
        );
        display::line(c, Rect(290, 140, 60, 7), "SPOTIRUST", 1, 0, SHADE);

        // Cross pad on the left, two round keys on the right.
        for (x, y, w, h, color) in [
            (43, 8, 38, 110, SHADE),
            (7, 44, 110, 38, SHADE),
            (43, 6, 38, 110, NIGHT),
            (7, 42, 110, 38, NIGHT),
        ] {
            slab(c, Rect(x, y, w, h), 3, color);
        }
        let keys = self.deck_keys(
            p,
            toggle,
            [
                Rect(45, 8, 34, 34),
                Rect(9, 44, 34, 34),
                Rect(45, 44, 34, 34),
                Rect(81, 44, 34, 34),
                Rect(45, 80, 34, 34),
                Rect(545, 24, 42, 42),
                Rect(530, 76, 42, 42),
            ],
        );
        for (i, k) in keys.iter().enumerate() {
            let Rect(x, y, w, h) = k.r;
            let color = if i > 4 {
                slab(c, Rect(x, y + 3, w, h), 7, SHADE);
                slab(c, k.r, 7, if k.hot { 0x8b64a6 } else { PLUM });
                c.fill(Rect(x + 8, y + 2, w - 16, 2), 0xa684bd);
                if k.on {
                    0xffc98a
                } else {
                    CREAM
                }
            } else {
                if k.hot || i == 2 {
                    let face = if k.hot { 0x5b4f86 } else { 0x453c66 };
                    slab(c, Rect(x + 1, y + 1, w - 2, h - 2), 3, face);
                }
                if k.on && i != 2 {
                    0xffc98a
                } else {
                    CREAM
                }
            };
            c.icon(k.r, k.icon, if i == 2 { 18 } else { 16 }, color);
        }
        slab(c, Rect(5, 121, 114, 34), 4, NIGHT);
        self.mini_sliders(c, Rect(9, 121, 106, 34), p.volume);
        for i in 0..5 {
            c.fill(Rect(534 + i * 10, 130, 4, 18), SHADE);
        }
    }
}
