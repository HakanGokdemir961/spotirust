//! Progress bars of the main window, one for each theme. A drawing stays
//! between the time labels and within 16 pixels above and 22 below the line.
use super::*;

/// Runs of equal characters become one rectangle each.
pub(super) fn sprite(
    c: &Canvas,
    (x, y): (i32, i32),
    size: i32,
    art: &[&str],
    color: impl Fn(u8) -> Option<u32>,
) {
    for (row, line) in art.iter().enumerate() {
        let line = line.as_bytes();
        let mut start = 0;
        while start < line.len() {
            let kind = line[start];
            let run = line[start..].iter().take_while(|b| **b == kind).count();
            if let Some(color) = color(kind) {
                let (dx, dy) = (start as i32 * size, row as i32 * size);
                c.fill(Rect(x + dx, y + dy, run as i32 * size, size), color);
            }
            start += run;
        }
    }
}

const SPIDER_INK: u32 = 0x100e21;
const WEB_OUTLET: (f32, f32) = (7.5, 1.2);

/// Drawn in logical pixels around the left end of the rail.
fn spider_arm(c: &Canvas, (x, y): (f32, f32)) {
    let at = |(dx, dy)| (x + dx, y + dy);
    let shape = |points: &[(f32, f32)], color| {
        let points: Vec<_> = points.iter().copied().map(at).collect();
        c.polygon(&points, color, 100);
    };
    let line = |points: &[(f32, f32)], width, color| {
        for pair in points.windows(2) {
            c.stroke(at(pair[0]), at(pair[1]), width, color);
        }
    };

    // One silhouette from the sleeve to the fingertips. The gaps above the
    // curled fingers and beside the thumb do most of the work at 1x.
    shape(
        &[
            (-7.3, 22.),
            (-5.8, 12.4),
            (-3.8, 5.),
            (-1.6, -1.6),
            (0.6, -6.5),
            (-2.5, -9.1),
            (-3.4, -11.),
            (-2.9, -12.6),
            (-1.6, -13.2),
            (0.3, -12.9),
            (5.9, -9.7),
            (10.2, -10.9),
            (15., -12.7),
            (25.7, -15.2),
            (29.4, -15.6),
            (31., -14.9),
            (31.5, -13.5),
            (30.7, -12.3),
            (29.4, -11.7),
            (19.2, -9.5),
            (20.6, -8.9),
            (21.8, -7.8),
            (21.8, -6.8),
            (26.7, -7.7),
            (28.7, -7.3),
            (29.8, -6.1),
            (29.6, -4.6),
            (28.3, -3.7),
            (17.2, -1.7),
            (13.8, 0.2),
            (9.2, 0.8),
            (7.9, 3.5),
            (7., 11.8),
            (6.9, 22.),
        ],
        SPIDER_INK,
    );
    shape(
        &[
            (-6.1, 22.),
            (-4.6, 12.6),
            (-2.4, 5.1),
            (6.9, 5.5),
            (5.8, 12.),
            (5.7, 22.),
        ],
        0x2858ab,
    );
    shape(
        &[
            (-6.1, 22.),
            (-4.6, 12.6),
            (-2.4, 5.1),
            (0.5, 8.7),
            (-2.8, 16.5),
            (-3.7, 22.),
        ],
        0x4a92e2,
    );
    shape(
        &[
            (5.7, 22.),
            (5.8, 12.),
            (6.9, 5.5),
            (3.9, 9.2),
            (3.1, 15.),
            (3.6, 22.),
        ],
        0x1c326b,
    );
    // The glove sweeps across the cuff and back into the bent wrist.
    shape(
        &[
            (-4.5, 12.4),
            (-2.7, 5.4),
            (-0.5, -1.3),
            (2.3, -6.6),
            (-1.5, -9.8),
            (-2.1, -11.),
            (-1.7, -11.9),
            (-0.5, -11.9),
            (0.9, -11.3),
            (5.7, -8.3),
            (10.6, -9.7),
            (15.4, -11.6),
            (26., -14.1),
            (29.2, -14.4),
            (30.1, -14.1),
            (30.2, -13.6),
            (29.3, -12.9),
            (18.2, -10.5),
            (17.7, -9.),
            (20.3, -8.1),
            (20.7, -7.4),
            (20.3, -6.8),
            (18.7, -5.2),
            (26.8, -6.6),
            (28.2, -6.2),
            (28.5, -5.5),
            (27.8, -4.9),
            (16.7, -2.8),
            (13.5, -1.),
            (8.4, -0.2),
            (6.7, 3.4),
            (6.2, 8.6),
            (2.6, 11.),
            (-1., 12.1),
        ],
        0xf34050,
    );
    shape(
        &[
            (-4.5, 12.4),
            (-1.5, 9.8),
            (2.1, 9.2),
            (3.1, 3.),
            (5.4, -1.7),
            (10.8, -3.),
            (16.1, -5.),
            (26.8, -6.6),
            (28.2, -6.2),
            (28.5, -5.5),
            (27.8, -4.9),
            (16.7, -2.8),
            (13.5, -1.),
            (8.4, -0.2),
            (6.7, 3.4),
            (6.2, 8.6),
            (2.6, 11.),
            (-1., 12.1),
        ],
        0xaa1f3d,
    );
    shape(
        &[
            (0.1, -0.1),
            (3.4, -6.4),
            (-1.3, -10.9),
            (0.2, -11.),
            (5.4, -7.2),
            (10.3, -8.7),
            (15.5, -11.1),
            (26.8, -13.7),
            (29.1, -13.8),
            (24.7, -12.5),
            (15.5, -10.),
            (10.9, -7.1),
            (5.3, -5.7),
            (2.7, -3.),
        ],
        0xff8a89,
    );

    shape(
        &[
            (19., -4.6),
            (22.2, -5.9),
            (26.8, -6.4),
            (28.2, -5.9),
            (25.3, -5.5),
        ],
        0xff7279,
    );

    // The folded middle and ring fingers sit on top of the palm.
    shape(
        &[
            (12.1, -8.7),
            (17.8, -10.5),
            (17.7, -9.),
            (20.5, -8.2),
            (20.8, -7.4),
            (20.1, -6.1),
            (17.2, -4.6),
            (13.2, -4.5),
            (12.5, -5.8),
            (11.8, -7.1),
        ],
        0x6e1935,
    );
    shape(
        &[
            (12.9, -8.1),
            (16.8, -9.5),
            (16.8, -8.4),
            (15.7, -7.5),
            (14.4, -6.9),
            (13.3, -7.),
        ],
        0xff6670,
    );
    shape(
        &[
            (14.7, -5.9),
            (17.9, -7.7),
            (19.5, -7.6),
            (19.9, -7.1),
            (18.8, -6.1),
            (16.6, -5.2),
        ],
        0xe63c53,
    );

    // The longitudinal threads fan out from the palm. Cross threads bow
    // towards the palm between those spokes.
    for path in [
        &[
            (-3.3, 10.6),
            (-1.7, 6.4),
            (0.4, 2.4),
            (3.2, -1.5),
            (6.6, -4.9),
        ][..],
        &[(0.2, 11.1), (1.9, 7.4), (3.8, 3.2), (6.6, -4.9), (7., -8.3)],
        &[(4.5, 9.6), (4.6, 7.1), (5.5, 3.), (6.6, -4.9), (11.4, -8.7)],
        &[
            (-3.4, 8.2),
            (-2.7, 8.3),
            (-2.2, 7.9),
            (-0.7, 8.7),
            (1., 8.5),
            (1.9, 7.4),
            (3.2, 7.8),
            (4.6, 7.1),
            (5.9, 7.2),
        ],
        &[
            (-2., 3.3),
            (-1.4, 4.5),
            (-0.4, 4.),
            (0.7, 5.1),
            (1.8, 5.),
            (3.1, 4.8),
            (4.2, 5.1),
            (5.1, 4.6),
            (6.3, 4.6),
        ],
        &[
            (-0.3, -1.),
            (0.4, 0.8),
            (1.7, 0.6),
            (2.4, 1.9),
            (3.4, 1.7),
            (4.5, 1.2),
            (5.2, 1.5),
            (6., 0.8),
            (7.1, 0.4),
        ],
        &[
            (2., -4.6),
            (3., -3.4),
            (5., -3.3),
            (5.4, -2.),
            (6.3, -2.2),
            (7.4, -1.9),
            (9., -2.3),
        ],
        &[
            (3.7, -7.5),
            (4.8, -6.1),
            (6.7, -6.1),
            (7.9, -5.5),
            (9.3, -6.9),
            (11.4, -7.1),
        ],
        &[(22.3, -13.1), (22.9, -11.7)],
        &[(25.7, -13.8), (26.2, -12.6)],
        &[(24.7, -6.1), (24.9, -4.8)],
    ] {
        line(path, 0.72, 0x66152f);
    }
    line(
        &[(-4.5, 12.4), (-1., 12.1), (2.6, 11.), (6.2, 8.6)],
        0.8,
        SPIDER_INK,
    );

    // A little steel nozzle on the underside of the wrist.
    shape(
        &[
            (5.1, -0.5),
            (8.5, -0.3),
            (9.2, 0.6),
            (8.7, 2.2),
            (5.6, 3.),
            (4.6, 2.),
        ],
        SPIDER_INK,
    );
    shape(
        &[(5.7, 0.2), (8.4, 0.3), (8.4, 1.5), (5.8, 2.1), (5.4, 1.7)],
        0x7792ae,
    );
    let outlet = at(WEB_OUTLET);
    c.disc(outlet.0, outlet.1, 0.65, 0xe1edf9, 100);
}

fn spider_web(c: &Canvas, (x, y): (f32, f32), n: i32, hot: bool) {
    if n == 0 {
        return;
    }
    let end = n as f32;
    let tip = (x + end, y);
    let (outlet, height) = WEB_OUTLET;
    if end > outlet {
        let length = end - outlet;
        let steps = (length / 2.).ceil() as usize;
        // Fill each whole ribbon in one call. The braid narrows into the
        // shooter and the leading point, even on very short runs.
        let mut ribbon = Vec::with_capacity((steps + 1) * 2);
        for (side, color) in [(-1., 0x9eb9d8), (1., 0xeaf6ff)] {
            let point = |i, edge: f32| {
                let t = i as f32 / steps as f32;
                let dx = t * length;
                let spread = (dx.min(length - dx) / 13.).min(1.);
                let wave = (dx * 0.20).sin() * 1.35 * spread;
                let base = height * (1. - dx / length.min(9.)).max(0.);
                (x + outlet + dx, y + base + side * wave + edge)
            };
            ribbon.extend((0..=steps).map(|i| point(i, -0.51)));
            ribbon.extend((0..=steps).rev().map(|i| point(i, 0.51)));
            c.polygon(&ribbon, color, 100);
            ribbon.clear();
        }
    }

    let reach = (if hot { 6.8 } else { 5.3 }) * (end / 19.).min(1.);
    let (tx, ty) = tip;
    c.polygon(
        &[
            (tx - reach, ty),
            (tx - 0.31 * reach, ty - 0.24 * reach),
            (tx + 0.14 * reach, ty - 0.79 * reach),
            (tx + 0.32 * reach, ty - 0.24 * reach),
            (tx + reach, ty),
            (tx + 0.31 * reach, ty + 0.22 * reach),
            (tx - 0.15 * reach, ty + 0.73 * reach),
            (tx - 0.34 * reach, ty + 0.24 * reach),
        ],
        0xf1faff,
        100,
    );
    c.disc(tx, ty, (reach * 0.27).max(0.75), 0xffffff, 100);
}

/// The retrowave car from the side.
const COUPE: [&str; 11] = [
    "..........hhhhhhhhh.................",
    "........hhwwwwowwwwhh...............",
    ".##...hhwwwwwwowwwwwwhh.............",
    ".#hhhhhbbbbbbbobbbbbbbbhhhhhhhhh....",
    ".rbbbbbbbbbbbbobbbbbbbbbbbbbbbbbhhy.",
    ".rpppppppppppppppppppppppppppppppppy",
    ".dbb####bbbbbbbbbbbbbbbb####bbbbbbd.",
    "..d##oo##dddddddddddddd##oo##ddddd..",
    "...#oooo#..............#oooo#.......",
    "...##oo##..............##oo##.......",
    "....####................####........",
];
const ROSE: [&str; 13] = [
    ".....ooooo....",
    "...oohhrrroo..",
    "..ohhrrrrrrro.",
    ".ohrroooorrrdo",
    ".ohrorrrrorrdo",
    "ohrrorhhrorrdo",
    "ohrrorohrorddo",
    "orrrrooorrrddo",
    ".orrrrrrrrddo.",
    ".oddrrrrdddo..",
    "..ooddddoog...",
    "..ggoooogg....",
    ".gg..gg..g....",
];

pub(in crate::ui) fn progress(
    c: &Canvas,
    theme: MiniTheme,
    (x, y, w): (i32, i32, i32),
    played: Option<(i32, bool)>,
    pos: u32,
) {
    // Winamp and the pixel garden have a rail of their own.
    if !matches!(theme, MiniTheme::Winamp | MiniTheme::Pixel) {
        c.round(Rect(x, y - 2, w, 4), 2, LINE);
    }
    // Keeps a figure of width `size` inside the bar at both ends.
    let (n, hot) = played.unwrap_or((0, false));
    let inside = |size: i32| (x + n - size / 2).clamp(x, x + w - size);
    let loaded = played.is_some();
    match theme {
        MiniTheme::Classic if loaded => {
            c.gradient(
                Rect(x, y - 2, n, 4),
                2,
                super::super::layout::tint(c, 55),
                GREEN,
            );
            let tip = (x + n) as f32;
            for (r, percent) in [(10., 14), (7.5, 24)] {
                c.disc(tip, y as f32, r, GREEN, percent);
            }
            c.disc(tip, y as f32, if hot { 5.5 } else { 4.5 }, GREEN, 100);
            c.disc(tip, y as f32, 2., 0xffffff, 80);
        }
        MiniTheme::Dolphins if loaded => {
            let phase = (pos / 100) as f32 * 0.22;
            for i in (0..n).step_by(2) {
                let a = i as f32 * 0.16 - phase;
                let top = y - 3 + (a.sin() * 2.).round() as i32;
                let run = 2.min(n - i);
                c.fill(Rect(x + i, top, run, y + 5 - top), 0x1b77ab);
                c.fill(Rect(x + i, top + 3, run, y + 5 - top - 3), 0x105587);
                let foam = a.sin() < -0.8;
                c.fill(
                    Rect(x + i, top, run, 1),
                    if foam { 0xe8faff } else { GREEN },
                );
            }
            let bob = (phase.sin() * 2.).round() as i32;
            sea::swim(c, inside(44), y - 14 + bob, 1, &sea::SMALL);
        }
        MiniTheme::Spider => {
            let origin = (x as f32, y as f32);
            spider_arm(c, origin);
            spider_web(c, origin, n, hot);
        }
        MiniTheme::Winamp => {
            c.fill(Rect(x - 2, y - 6, w + 4, 12), 0x0e0d19);
            c.fill(Rect(x - 2, y + 6, w + 4, 1), 0x6f708b);
            for i in (0..w).step_by(6) {
                let lit = loaded && i < n;
                let run = 4.min(w - i);
                c.fill(
                    Rect(x + i, y - 4, run, 8),
                    if lit { GREEN } else { 0x25273a },
                );
                if lit {
                    c.fill(Rect(x + i, y + 1, run, 3), mix(c.theme.color(GREEN), 0, 28));
                }
            }
            if loaded {
                let r = Rect(inside(16), y - 8, 16, 16);
                key(c, r, hot);
                for i in 0..3 {
                    c.fill(Rect(r.0 + 4 + i * 3, y - 4, 1, 8), 0x20202e);
                    c.fill(Rect(r.0 + 5 + i * 3, y - 4, 1, 8), 0xd0cde1);
                }
            }
        }
        MiniTheme::Retro if loaded => {
            c.fill(Rect(x, y - 3, n, 10), 0x0a0419);
            for i in (0..n).step_by(4) {
                let color = mix(0x8b3dff, c.theme.color(GREEN), (i * 100 / w) as u32);
                let run = 4.min(n - i);
                c.fill(Rect(x + i, y - 4, run, 1), color);
                c.fill(Rect(x + i, y + 6, run, 2), color);
            }
            // Lane marks rush past the car.
            let shift = (pos / 25 % 14) as i32;
            for i in (-shift..n).step_by(14) {
                let (from, to) = (i.max(0), (i + 7).min(n));
                c.fill(Rect(x + from, y + 1, to - from, 1), 0xffd75e);
            }
            let bounce = i32::from((pos / 110).is_multiple_of(4));
            let left = inside(36);
            sprite(c, (left, y - 6 - bounce), 1, &COUPE, |k| {
                Some(match k {
                    b'h' => 0xb48cff,
                    b'b' => 0x6a32d6,
                    b'd' => 0x3c1a86,
                    b'w' => 0xff8a6b,
                    b'p' => 0xff3fa4,
                    b'r' => 0xff2d55,
                    b'y' => 0xffe9a8,
                    b'o' => 0x59e6ff,
                    b'#' => 0x07030f,
                    _ => return None,
                })
            });
        }
        MiniTheme::Pixel => pixel::lawn(c, (x, y, w), played, inside(22), pos),
        MiniTheme::Gothic if loaded => {
            let wave = |i: i32| y as f32 + (i as f32 * 0.075).sin() * 2.5;
            // The vine straightens towards the flower it carries.
            for i in 0..n {
                let top = wave(i).round() as i32;
                c.fill(Rect(x + i, top - 1, 1, 2), 0x4c7a45);
                c.fill(Rect(x + i, top + 1, 1, 1), 0x24402a);
            }
            for (k, i) in (9..n - 6).step_by(13).enumerate() {
                let (px, py) = ((x + i) as f32, wave(i));
                let side = if k % 2 == 0 { -1. } else { 1. };
                let thorn = [(px - 2.5, py), (px + 2.5, py), (px + 4., py + 6. * side)];
                c.polygon(&thorn, 0x8d7f63, 100);
                if k % 3 == 1 {
                    let (px, side) = (px + 6., -side);
                    let leaf = [
                        (px, py),
                        (px + 1.5, py + 5. * side),
                        (px + 7., py + 8. * side),
                        (px + 7.5, py + 3. * side),
                    ];
                    c.polygon(&leaf, 0x3d6b3c, 100);
                }
            }
            let color = c.theme.color(GREEN);
            sprite(c, (inside(14), y - 7), 1, &ROSE, |k| {
                Some(match k {
                    b'o' => 0x2a060c,
                    b'r' => mix(color, 0xff3040, 30),
                    b'h' => mix(color, 0xffb0a8, 45),
                    b'd' => mix(color, 0, 38),
                    b'g' => 0x4c7a45,
                    _ => return None,
                })
            });
        }
        MiniTheme::Jdm if loaded => jdm::drift(c, (x, y, n), inside(48), pos),
        _ => {}
    }
}
