//! Pixel-art dolphins and waves for the main window's Dolphins theme.
use super::*;

const BIG: [&str; 36] = [
    ".....................odoooo",
    "......................oddddoo",
    ".......................odddddo",
    "........................odddddo",
    ".........................odddddoo",
    ".........................odddddddoo",
    ".........................odddddddddoooo",
    "........................oddddddddddddddoo",
    "......................ooddddddddmmmddddddoo",
    "....................oodddddmmmmmmmmmmmmddddo",
    "...................oddddmmmmmmmmlllmmmmmmdddo",
    ".................oodddmmmmmllllllllllllmmmmddo",
    "................odddmmmmllllllllmmmllllllmmmddo",
    "...............odddmmmlllllmmmmmmmmmmmmllllmmddo",
    "..............oddmmmmlllmmmmmmmmmmmmmmmmmlllmewdo",
    ".............oddmmmmmlmmmmmmmmmmmmmmmmmmmmmlleeddoo",
    "............oddmmmmmmmmmmmmmmmmmmmmmmmmmmmmmllmmdddoo",
    "...........oddmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmlmmmddddoo",
    "..........oddmmmmmmmmmmmmmmmmmmmwwwwwmmwwwwwwwwwwwwwdddo",
    "..........odmmmmmmmmmmmwwwwwwwwwwwwwwmddddwwwwwggggwwgdo",
    ".........odmmmmmmmmmwwwwwwwwwwwwwwwwwmdddddwgggooooggoo",
    "oooooo...odmmmmmmmwwwwgggggggggggggggmdddddgooo....oo",
    "ddddddooodmmmmmmmwwgggooooooooooooooomddddoo",
    "odmmmmddodmmmmmwwggooo.............omdddddo",
    ".oodmmmmdmmmmmwggoo................omddddo",
    "...odmmmdmmmmwgoo.................omddddo",
    "...odmmmmmmmwgo..................omddddo",
    "....odmmmmmmgo..................omddddo",
    "....odmmmmmmo.................oomddddo",
    "....odmmmmmo.................omdddooo",
    "...odmmmmmmo..................oooo",
    "...odmmmmmo",
    "...odmmmoo",
    "..odmmmo",
    "..odmoo",
    "...oo",
];
pub(super) const SMALL: [&str; 28] = [
    "................oddooo",
    ".................oddddoo",
    "..................ooddddo",
    "...................odddddo",
    "...................oddddddoooo",
    "...................oddddddddddoo",
    ".................oodddddddddddddoo",
    "...............oodddddmmmmmmmmddddo",
    "..............oddddmmmmmmmmmmmmmdddo",
    ".............odddmmmmmllllllllmmmmddo",
    "............oddmmmmlllllllllllllmmmddo",
    "...........oddmmmlllllmmmmmmmmllllmewdoo",
    "..........oddmmmlllmmmmmmmmmmmmmllleedddoo",
    ".........oddmmmmlmmmmmmmmmmmmmmmmmllmmddddo",
    "........oddmmmmmmmmmmwwwwwwwwwmwwwwwwwwwwwdo",
    ".......oddmmmmmmmwwwwwwwwwwwwmdddwwgggggggdo",
    "ooooo..odmmmmmmwwggggggggggggmddddgoooooooo",
    "dddddoodmmmmmwgggoooooooooooomdddoo",
    "odmmmdodmmmmwgooo..........omdddo",
    ".odmmmdmmmmggo.............omdddo",
    "..odmmdmmmgoo.............omdddo",
    "...odmmmmgo.............oomdddo",
    "...odmmmmo.............omdddoo",
    "...odmmmo...............oooo",
    "..odmmmmo",
    "..odmmoo",
    ".odmmo",
    "..ooo",
];

pub(super) fn swim(c: &Canvas, x: i32, y: i32, scale: i32, art: &[&str]) {
    for (row, line) in art.iter().enumerate() {
        let line = line.as_bytes();
        let mut start = 0;
        while start < line.len() {
            let kind = line[start];
            let run = line[start..].iter().take_while(|b| **b == kind).count();
            let color = match kind {
                b'o' => 0x0a2642,
                b'd' => 0x1c6296,
                b'm' => 0x3896cd,
                b'l' => 0x7ad0f2,
                b'g' => 0xa6d6ec,
                b'w' => 0xe8faff,
                b'e' => 0x050e1c,
                _ => {
                    start += run;
                    continue;
                }
            };
            c.fill(
                Rect(
                    x + start as i32 * scale,
                    y + row as i32 * scale,
                    run as i32 * scale,
                    scale,
                ),
                color,
            );
            start += run;
        }
    }
}

/// Two layers of rolling water with foam on the crests. `h` is the depth.
pub(super) fn water(c: &Canvas, Rect(x, y, w, h): Rect, pos: u32) {
    let phase = (pos / 200) as f32 * 0.22;
    for (layer, body, crest, length, lift) in [
        (0, 0x0d4a78, 0x2a86bd, 0.085f32, 0),
        (1, 0x0a3860, 0x5fc4ee, 0.12, 3),
    ] {
        for i in (0..w).step_by(2) {
            let a = i as f32 * length + if layer == 0 { phase } else { -phase };
            let top = lift + ((a.sin() + 1.) * 1.8).round() as i32;
            let n = 2.min(w - i);
            c.fill(Rect(x + i, y + top, n, h - top), body);
            c.fill(
                Rect(x + i, y + top, n, 1),
                if a.sin() < -0.86 { 0xe8faff } else { crest },
            );
        }
    }
}

fn splash(c: &Canvas, x: i32, y: i32) {
    for (dx, dy, size) in [
        (-7, -3, 2),
        (-4, -7, 1),
        (-1, -5, 2),
        (4, -8, 1),
        (7, -4, 2),
        (11, -6, 1),
    ] {
        c.fill(Rect(x + dx, y + dy, size, size), 0xc9efff);
    }
}

pub(super) fn preview(c: &Canvas, x: i32, y: i32) {
    c.fill(Rect(x + 4, y + 4, 120, 48), 0x072341);
    swim(c, x + 36, y + 7, 1, &BIG);
    splash(c, x + 42, y + 44);
    water(c, Rect(x + 4, y + 40, 120, 12), 0);
}

/// Large scene used on the home page.
pub(super) fn scene(c: &Canvas, Rect(x, y, w, h): Rect, pos: u32) {
    if w >= 540 {
        let left = x + w * 56 / 100;
        swim(c, left, y + h - 38, 1, &SMALL);
        splash(c, left + 6, y + h - 15);
    }
    let scale = if h >= 104 { 2 } else { 1 };
    let left = x + w - 56 * scale - 18;
    swim(c, left, y + h - 38 * scale - 6, scale, &BIG);
    splash(c, left + 8 * scale, y + h - 15);
    water(c, Rect(x, y + h - 15, w, 15), pos);
}

/// The bottom bar keeps its controls clear: dolphins jump in the two gaps
/// beside the progress bar and the water runs along the lower edge.
pub(super) fn floor(c: &Canvas, w: i32, y: i32, pos: u32) {
    let span = super::super::layout::progress_span(w);
    let (left, right) = (w / 2 - span / 2 - 54, w / 2 + span / 2 + 54);
    swim(c, left - 48, y + 70, 1, &SMALL);
    splash(c, left - 42, y + 92);
    swim(c, right + ((w - 185 - right) - 56) / 2, y + 57, 1, &BIG);
    splash(c, right + ((w - 185 - right) - 56) / 2 + 6, y + 92);
    water(c, Rect(0, y + 86, w, 12), pos);
}
