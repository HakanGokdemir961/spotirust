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

/// Glove with the web shooter; the forearm comes up from the window's edge.
const ARM: [&str; 38] = [
    "................oooo........",
    "..............oorrrroooooo..",
    ".............orrrrrrrrrrrrro",
    "............orrdrrrrrroooooo",
    "...........orrrrdrrroo......",
    "..........orrrrrrdrrrro.....",
    ".........orrdrrrrdorrdo.....",
    ".........orrrdrrrrdooo......",
    "........orrrrrdrrrdrrrro....",
    "........orrrrrrrrrdorrdo....",
    ".......orrdrrrrrrrrdoooooo..",
    ".......orrrdrrrrrrrrrrrrrro.",
    "......ossorrrrrrrrrrooooooo.",
    "......osssoorrrrrooo........",
    ".....orosswwoooooo..........",
    ".....orrosso................",
    "....orrrrooo................",
    "....ordrrro.................",
    "....orrrrro.................",
    "....orrdrro.................",
    "....orrrrro.................",
    "....ooooooo.................",
    "....obbbbbo.................",
    "....obnbbbo.................",
    "....obbbbbo.................",
    "....obbbnbo.................",
    "....obbbbbo.................",
    "....obnbbbo.................",
    "....obbbbbo.................",
    "....obbbnbo.................",
    "....obbbbbo.................",
    "....obnbbbo.................",
    "....obbbbbo.................",
    "....obbbnbo.................",
    "....obbbbbo.................",
    "....obnbbbo.................",
    "....obbbbbo.................",
    "....obbbnbo.................",
];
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
            // The web leaves the shooter at the wrist.
            let start = x + 6;
            if loaded && n > 8 {
                let end = x + n;
                for i in 0..end - start {
                    let a = i as f32 * 0.42;
                    // The strands part at the shooter and meet at the tip.
                    let wide = 2.2 * ((end - start - i) as f32 / 12.).min(1.);
                    let dy = (a.sin() * wide).round() as i32;
                    c.fill(Rect(start + i, y + dy, 1, 1), 0xffffff);
                    c.fill(Rect(start + i, y - dy, 1, 1), 0xa9c4dc);
                    if i % 15 == 7 {
                        c.fill(Rect(start + i, y - 2, 1, 5), 0xd9e7f5);
                    }
                }
                let reach = if hot { 7. } else { 5.5 };
                let tip = (end as f32, y as f32 + 0.5);
                for k in 0..8 {
                    let a = k as f32 * std::f32::consts::TAU / 8. + 0.2;
                    let r = if k % 2 == 0 { reach } else { reach * 0.65 };
                    c.stroke(
                        tip,
                        (tip.0 + r * a.cos(), tip.1 + r * a.sin()),
                        1.3,
                        0xeef8ff,
                    );
                }
                c.disc(tip.0, tip.1, 2.3, 0xffffff, 100);
            }
            sprite(c, (x - 5, y - 14), 1, &ARM, |k| {
                Some(match k {
                    b'o' => 0x0a0b16,
                    b'r' => 0xff484f,
                    b'd' => 0xb7213c,
                    b'b' => 0x2f7fc4,
                    b'n' => 0x1f5a94,
                    b's' => 0x8d9bb0,
                    b'w' => 0xffffff,
                    _ => return None,
                })
            });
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
