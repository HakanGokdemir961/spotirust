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

type Point = (f32, f32);

/// Two circular arcs meet at the crown. Short openings use a shallower rise.
fn arch(Rect(x, y, w, h): Rect) -> Vec<Point> {
    pointed_arch([x as f32, y as f32, w as f32, h as f32])
}

fn pointed_arch([x, y, w, h]: [f32; 4]) -> Vec<Point> {
    let rise = (w * 3_f32.sqrt() / 2.).min(h);
    let mut points = Vec::with_capacity(27);
    points.push((x, y + h));
    for i in 0..=24 {
        let a = PI / 36. * i.min(24 - i) as f32;
        let (s, k) = a.sin_cos();
        let dx = w * (1. - k);
        let left = if i <= 12 { x + dx } else { x + w - dx };
        points.push((left, y + rise * (1. - s / (3_f32.sqrt() / 2.))));
    }
    points.push((x + w, y + h));
    points
}

fn inset(Rect(x, y, w, h): Rect, d: i32) -> Rect {
    Rect(x + d, y + d * 3 / 2, w - 2 * d, h - d * 3 / 2)
}

const GLASS: [u32; 5] = [SAPPHIRE, BLOOD, AMBER_GLASS, VIOLET, EMERALD];

fn between(a: Point, b: Point, t: f32) -> Point {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

/// Leave a narrow seam of the dark backing exposed between adjoining pieces.
fn glass<const N: usize>(c: &Canvas, mut pane: [Point; N], color: u32, seam: f32) {
    let (x, y) = pane.iter().fold((0., 0.), |(x, y), p| (x + p.0, y + p.1));
    let centre = (x / N as f32, y / N as f32);
    for p in &mut pane {
        let distance = (p.0 - centre.0).hypot(p.1 - centre.1);
        *p = between(*p, centre, (seam / distance.max(0.1)).min(0.26));
    }
    c.polygon(&pane, color, 100);
}

/// Blue and ruby at the rim, warmer glass in the lobes and a pale boss.
fn rosette(c: &Canvas, centre: Point, radius: f32, n: usize, turn: usize, light: u32) {
    let (x, y) = centre;
    let shine = |color| mix(LEAD, color, light);
    for (r, color, dx, dy) in [
        (1.04, 0x15101a, 0.025, 0.035),
        (1., 0x776777, 0., 0.),
        (0.96, 0x342b38, 0.018, 0.025),
        (0.88, 0x846e73, 0.012, 0.02),
        (0.84, LEAD, 0., 0.),
    ] {
        c.disc(x + dx * radius, y + dy * radius, radius * r, color, 100);
    }
    let faceted = radius >= 11.;
    let large = radius >= 30.;
    for i in 0..n {
        let angle = i as f32 * TAU / n as f32 - PI / 2.;
        let half = PI / n as f32;
        let at = |t: f32, r: f32| {
            let (s, k) = (angle + half * t).sin_cos();
            (x + k * radius * r, y + s * radius * r)
        };
        let rim = GLASS[(turn + i % 2) % GLASS.len()];
        c.polygon(
            &[
                at(-0.97, 0.37),
                at(-0.97, 0.75),
                at(-0.5, 0.82),
                at(0., 0.835),
                at(0.5, 0.82),
                at(0.97, 0.75),
                at(0.97, 0.37),
                at(0., 0.19),
            ],
            shine(mix(rim, LEAD, 33 + (i * 7 % 15) as u32)),
            100,
        );
        let lobe = [
            at(0., 0.18),
            at(-0.45, 0.35),
            at(-0.63, 0.46),
            at(-0.74, 0.59),
            at(-0.64, 0.7),
            at(-0.36, 0.765),
            at(0., 0.785),
            at(0.36, 0.765),
            at(0.64, 0.7),
            at(0.74, 0.59),
            at(0.63, 0.46),
            at(0.45, 0.35),
        ];
        let hue = if i % 2 == 0 { AMBER_GLASS } else { BLOOD };
        c.polygon(&lobe, LEAD, 100);
        let gem = shine(mix(hue, MOON, 9));
        if large {
            // The glass beside the boss is the brightest part of the wheel.
            let fork = at(0.09, 0.47);
            glass(
                c,
                [lobe[0], lobe[1], lobe[2], fork, lobe[10], lobe[11]],
                shine(mix(hue, MOON, 34)),
                0.45,
            );
            glass(
                c,
                [lobe[2], lobe[3], lobe[4], lobe[5], lobe[6], fork],
                gem,
                0.45,
            );
            glass(
                c,
                [fork, lobe[6], lobe[7], lobe[8], lobe[9], lobe[10]],
                shine(mix(hue, LEAD, 12)),
                0.45,
            );
            glass(
                c,
                [at(0.7, 0.76), at(1., 0.64), at(1.3, 0.76), at(1., 0.82)],
                shine(mix(rim, MOON, 46)),
                0.35,
            );
            c.stroke(at(1., 0.35), at(1., 0.64), 0.95, 0x655269);
        } else if faceted {
            glass(
                c,
                [
                    lobe[0], lobe[1], lobe[2], lobe[3], lobe[4], lobe[5], lobe[6],
                ],
                gem,
                0.25,
            );
            glass(
                c,
                [
                    lobe[0], lobe[6], lobe[7], lobe[8], lobe[9], lobe[10], lobe[11],
                ],
                shine(mix(hue, MOON, 29)),
                0.25,
            );
        } else {
            glass(c, lobe, gem, 0.25);
        }
    }
    c.disc(x, y, radius * 0.21, LEAD, 100);
    c.disc(x, y, radius * 0.145, shine(MOON), 100);
}

/// A lancet is a continuous field of glass with a border and repeating floral
/// medallions. The staggered joints in the border carry through into the field.
fn lancet(c: &Canvas, [x, y, w, h]: [f32; 4], turn: usize) {
    let frame = pointed_arch([x, y, w, h]);
    c.polygon(&frame, 0x695a66, 100);
    let lip = (w * 0.047).clamp(0.6, 1.6);
    let [x, y, w, h] = [x + lip, y + lip * 1.6, w - lip * 2.4, h - lip * 2.3];
    let aperture = pointed_arch([x, y, w, h]);
    c.polygon(&aperture, LEAD, 100);

    let field = GLASS[turn % GLASS.len()];
    let border = GLASS[(turn + 3) % GLASS.len()];
    let spring = aperture[1].1;
    let bottom = y + h;
    let detailed = w >= 13.;
    let rows = if detailed {
        ((bottom - spring) / (w * 1.1)).round().clamp(1., 4.) as usize
    } else {
        2
    };
    let step = (bottom - spring) / rows as f32;
    let seam = (w * 0.018).clamp(0.24, 0.48);
    let edge = |row: usize| {
        let ry = spring + row as f32 * step;
        let stagger = if row == 0 || row == rows {
            0.
        } else {
            step * 0.11
        };
        [
            (x, ry),
            (x + w * 0.18, ry + stagger),
            (x + w * 0.81, ry - stagger * 0.7),
            (x + w, ry),
        ]
    };

    // Fan the crown into the first lead joints at the springing line.
    let joint = (x + w * 0.5, spring - w * 0.18);
    for (i, a) in (1..25).step_by(6).enumerate() {
        let color = if i == 0 || i == 3 { border } else { field };
        let shard: [Point; 8] =
            std::array::from_fn(|j| if j == 0 { joint } else { aperture[a + j - 1] });
        glass(
            c,
            shard,
            mix(color, if i % 2 == 1 { MOON } else { LEAD }, 13),
            seam,
        );
    }
    let [left, _, _, right] = edge(0);
    glass(c, [left, joint, right], mix(field, LEAD, 16), seam * 0.8);
    if detailed {
        let bud = [
            (joint.0, y + w * 0.15),
            (joint.0 + w * 0.12, joint.1 - w * 0.13),
            (joint.0, spring - w * 0.06),
            (joint.0 - w * 0.12, joint.1 - w * 0.13),
        ];
        c.polygon(&bud, LEAD, 100);
        glass(c, bud, mix(AMBER_GLASS, MOON, 15), 0.5);
    }

    for row in 0..rows {
        let [a, b, d, e] = edge(row);
        let [f, g, j, k] = edge(row + 1);
        let cy = spring + (row as f32 + 0.5) * step;
        let shift = if row % 2 == 0 { -0.10 } else { 0.13 };
        let left_joint = (b.0 + w * shift, cy - step * 0.13);
        let right_joint = (d.0 + w * shift * 0.65, cy + step * 0.13);
        let left_edge = (x, left_joint.1 + step * 0.08);
        let right_edge = (x + w, right_joint.1 - step * 0.12);
        let dim = 24 + row as u32 * 4;
        let gold = mix(AMBER_GLASS, border, 31);
        for (pane, color) in [
            ([a, b, left_joint, left_edge], mix(border, LEAD, dim)),
            ([left_edge, left_joint, g, f], mix(gold, border, dim)),
            ([d, e, right_edge, right_joint], mix(gold, border, dim + 9)),
            ([right_joint, right_edge, k, j], mix(border, LEAD, dim + 6)),
        ] {
            glass(c, pane, color, seam);
        }
        let outer = [
            between(b, d, 0.43),
            d,
            right_joint,
            j,
            between(g, j, 0.55),
            g,
            left_joint,
            b,
        ];
        let centre = (x + w * (0.5 + shift * 0.16), cy);
        let ring = outer.map(|p| between(centre, p, 0.61));
        let heart = ring.map(|p| between(centre, p, 0.64));
        if detailed {
            for i in 0..outer.len() {
                let next = (i + 1) % outer.len();
                let cold = mix(field, LEAD, 11 + ((i * 13 + row * 7) % 31) as u32);
                glass(c, [outer[i], outer[next], ring[next], ring[i]], cold, seam);
                let color = if i % 2 == 0 { gold } else { AMBER_GLASS };
                glass(
                    c,
                    [ring[i], ring[next], heart[next], heart[i]],
                    color,
                    seam * 0.75,
                );
            }
        } else {
            glass(c, outer, mix(field, LEAD, 14), seam);
            c.polygon(&ring, LEAD, 100);
        }
        let flower = if field == BLOOD { VIOLET } else { BLOOD };
        let petals = if detailed { heart } else { ring };
        for i in (0..8).step_by(2) {
            let color = mix(flower, MOON, 18 + (i * 3) as u32);
            glass(
                c,
                [centre, petals[i], petals[i + 1], petals[(i + 2) % 8]],
                color,
                seam,
            );
        }
        c.disc(centre.0, centre.1, (w * 0.071).max(0.55), MOON, 100);
    }
}

fn glow(c: &Canvas, (x, y): Point, (rx, ry): Point, color: u32, strength: u32) {
    for i in (1..=7).rev() {
        let scale = i as f32 / 7.;
        let ellipse: [Point; 28] = std::array::from_fn(|j| {
            let (s, k) = (j as f32 * TAU / 28.).sin_cos();
            (x + rx * k * scale, y + ry * s * scale)
        });
        c.polygon(&ellipse, color, strength);
    }
}

/// Deep moulding around two lights and a stone-ringed rose.
fn window(c: &Canvas, Rect(x, y, w, h): Rect, turn: usize) {
    let [x, y, w, h] = [x as f32, y as f32, w as f32, h as f32];
    let centre = x + w * 0.5;
    let foot = y + h;
    let color = GLASS[turn % GLASS.len()];
    glow(c, (centre, y + h * 0.54), (w * 0.66, h * 0.52), color, 5);
    let depth = (w * 0.045).clamp(0.8, 3.7);
    for (dx, dy, shrink, color) in [
        (-0.45, -0.2, -1., 0x16111b),
        (0., 0., 0., 0x897786),
        (0.36, 0.25, 0.49, STONE),
        (0.92, 1.44, 1.48, 0x66576b),
        (1.55, 2.29, 2.87, 0x211924),
        (1.91, 3.1, 3.75, 0x29212e),
    ] {
        c.polygon(
            &pointed_arch([
                x + dx * depth,
                y + dy * depth,
                w - shrink * depth,
                h - dy * depth,
            ]),
            color,
            100,
        );
    }

    let top = y + w * 0.71;
    let sash = w * 0.38;
    let sill = foot - depth * 1.5;
    for (i, left) in [centre - sash - depth * 0.45, centre + depth * 0.45]
        .into_iter()
        .enumerate()
    {
        lancet(c, [left, top, sash, sill - top], turn + i);
    }
    let rose = (centre, y + w * 0.49);
    rosette(c, rose, w * 0.25, if w < 30. { 4 } else { 6 }, turn, 100);
    // A small cusped light fills the head of the mullion under the rose.
    let cusp = [
        (centre, y + w * 0.746),
        (centre + w * 0.063, y + w * 0.81),
        (centre + w * 0.055, y + w * 0.86),
        (centre, y + w * 0.93),
        (centre - w * 0.055, y + w * 0.86),
        (centre - w * 0.063, y + w * 0.81),
    ];
    c.polygon(&cusp, 0x625264, 100);
    glass(c, cusp, mix(color, MOON, 15), depth * 0.35);

    let sill_face = [
        (x + depth * 0.55, sill),
        (x + w - depth * 0.55, sill),
        (x + w + depth * 0.45, foot),
        (x - depth * 0.45, foot),
    ];
    c.polygon(&sill_face, 0x4a3b4b, 100);
    c.stroke(sill_face[0], sill_face[1], depth * 0.36, 0x87707b);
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
        let light = GLASS[i as usize * 2 % GLASS.len()];
        glow(
            c,
            (left as f32 + bay as f32 * 0.49, y as f32 + h as f32 * 0.938),
            (bay as f32 * 0.65, h as f32 * 0.061),
            mix(light, AMBER_GLASS, 35),
            8,
        );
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
    rosette(
        c,
        (x, y),
        r,
        if r > 30. { 10 } else { 6 },
        0,
        if lit { 100 } else { 44 },
    );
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
