use super::*;

const DARK: u32 = 0x090e1a;
const RED: u32 = 0xff484f;
const WHITE: u32 = 0xeef8ff;

// Half of the hanging sprite, reflected about the thread.
const MASK: [&[u8]; 24] = [
    b"       #",
    b"      #r",
    b"     #rr",
    b"    #rr#",
    b"   #rb#r",
    b"  #rbb#r",
    b"  #b#bbr",
    b"   #r#bb",
    b"    #rr#",
    b"   #r##r",
    b"  ######",
    b" #drrrrr",
    b" #r###rr",
    b"#r#www#r",
    b"#r#wwww#",
    b"#r#wwww#",
    b"#d#wwwg#",
    b"#d#wwg#r",
    b"#dr#w#rr",
    b" #dr#rrr",
    b" #drrrrr",
    b"  #ddrrr",
    b"   ##ddd",
    b"     ###",
];

fn strand(c: &Canvas, (x, y): (i32, i32), (u, v): (i32, i32), color: u32) {
    let n = (u - x).abs().max((v - y).abs()).max(1);
    for i in (0..=n).step_by(2) {
        c.fill(Rect(x + (u - x) * i / n, y + (v - y) * i / n, 2, 2), color);
    }
}

fn skyline(c: &Canvas, pos: u32) {
    for y in 0..150 {
        let light = 150 - y;
        let v = (light * light / 1200) as u32;
        c.fill(Rect(8, y + 6, 160, 1), 0x121426 + v * 0x010101);
    }
    // The eight legs form a faint emblem behind the swinging character.
    for side in [-1, 1] {
        for path in [
            [(88, 75), (136, 51), (132, 36), (113, 15)],
            [(88, 73), (119, 52), (116, 40), (106, 27)],
            [(88, 76), (148, 83), (141, 109), (123, 135)],
            [(88, 75), (126, 91), (124, 108), (110, 130)],
        ] {
            for pair in path.windows(2) {
                let reflect = |(x, y): (i32, i32)| (88 + side * (x - 88), y);
                let (x, y) = reflect(pair[0]);
                let (u, v) = reflect(pair[1]);
                for offset in [0, 3] {
                    strand(c, (x + offset * side, y), (u + offset * side, v), 0x343749);
                }
            }
        }
    }
    for (i, (x, y)) in [
        (22, 24),
        (38, 66),
        (149, 31),
        (60, 14),
        (18, 96),
        (112, 104),
        (155, 73),
        (55, 110),
    ]
    .into_iter()
    .enumerate()
    {
        let color = if (pos / 500 + i as u32).is_multiple_of(4) {
            WHITE
        } else {
            0x73869e
        };
        c.fill(Rect(x, y, 2, 2), color);
        if i % 3 == 0 {
            c.fill(Rect(x - 2, y, 6, 2), color);
            c.fill(Rect(x, y - 2, 2, 6), color);
        }
    }
    for (i, height) in [
        41, 26, 34, 19, 24, 12, 15, 10, 17, 23, 13, 30, 20, 39, 29, 46,
    ]
    .into_iter()
    .enumerate()
    {
        let x = 8 + 10 * i as i32;
        let y = 156 - height;
        if height > 31 {
            c.fill(Rect(x + 4, y - 10, 2, 10), DARK);
            c.fill(Rect(x + 4, y - 11, 2, 2), RED);
            c.fill(Rect(x + 2, y - 4, 6, 4), DARK);
        }
        c.fill(Rect(x, y, 10, height), DARK);
        for k in 0..(height - 4) / 5 {
            for column in 0..2 {
                let seed = (i as i32 * 13 + k * 7 + column * 23) % 11;
                let color = match seed {
                    0 => 0xffbe75,
                    1 | 2 => 0x88c4df,
                    3..=6 => 0x315174,
                    _ => continue,
                };
                c.fill(Rect(x + 2 + column * 4, y + 3 + 5 * k, 2, 3), color);
            }
        }
    }
    let phase = (pos % 3600) as f32 * std::f32::consts::TAU / 3600.;
    let angle = phase.sin() * 0.255;
    let length = 52. + 3. * (phase * 2.).cos();
    let cx = 88 + (angle.sin() * length).round() as i32;
    let top = 5 + (angle.cos() * length).round() as i32;
    strand(c, (88, 6), (cx, top), 0xb8c5d4);
    for i in (0..top - 6).step_by(8) {
        c.fill(Rect(87 + i * (cx - 88) / (top - 6), 6 + i, 4, 3), WHITE);
    }
    sprite(c, cx, top, angle, 3);
}

pub(super) fn sprite(c: &Canvas, cx: i32, top: i32, angle: f32, scale: i32) {
    for shadow in [true, false] {
        for (row, line) in MASK.iter().enumerate() {
            for (col, byte) in line.iter().enumerate() {
                let color = match byte {
                    b'#' => 0x080914,
                    b'r' => RED,
                    b'd' => 0xb7213c,
                    b'b' => 0x309ed7,
                    b'w' => WHITE,
                    b'g' => 0x91cbea,
                    _ => continue,
                };
                let y = row as i32 * scale;
                let x = cx + (angle.sin() * y as f32 * 0.68).round() as i32;
                for dx in [col as i32 - 8, 7 - col as i32] {
                    c.fill(
                        Rect(
                            x + scale * dx,
                            top + y + if shadow { scale } else { 0 },
                            scale,
                            scale,
                        ),
                        if shadow { DARK } else { color },
                    );
                }
            }
        }
    }
}

// Mirror the left half. The two bright eyes double as pause bars.
const EMBLEM: [&[u8; 15]; 22] = [
    b".....rr........",
    b"....hrr.....###",
    b"....hrd...##hhh",
    b".....rr..#hrrrr",
    b".rr...rr#hrrrrr",
    b"hrrr...#hrrrrrr",
    b"hr.rrr.#rr####r",
    b"....drr#r#wwww#",
    b"......d#r#wwww#",
    b"..rrr..#r#wwww#",
    b".hrrrrr#r#wwww#",
    b"rr...dd#r#wwww#",
    b"rd.....#r#wwww#",
    b".......#r#bbbb#",
    b".......#rr####r",
    b"........#pppr#r",
    b"......rr#prrrr#",
    b".....hrrd#drrrr",
    b"....hrd...#dddd",
    b"....rr.....####",
    b"....rd.........",
    b"....dd.........",
];

fn key(c: &mut Canvas, r: Rect, icon: &str, active: bool, hot: bool, primary: bool) {
    let Rect(x, y, w, h) = r;
    let (face, edge, base) = if primary {
        (if hot { 0xff7573 } else { RED }, 0xffaba0, 0x9b263d)
    } else if active || hot {
        (ICE, WHITE, 0x4e839f)
    } else {
        (0x29334a, 0x50637c, 0x172033)
    };
    c.fill(Rect(x + 3, y, w - 6, h), DARK);
    c.fill(Rect(x, y + 3, w, h - 6), DARK);
    c.fill(Rect(x + 4, y + 2, w - 8, h - 4), base);
    c.fill(Rect(x + 2, y + 4, w - 4, h - 10), face);
    c.fill(Rect(x + 5, y + 2, w - 10, 2), edge);
    if primary && active {
        c.fill(
            Rect(x + 4, y + 4, w - 8, h - 10),
            if hot { 0x35425c } else { 0x1c2132 },
        );
        let center = x + w / 2;
        let top = y + (h - EMBLEM.len() as i32) / 2 - 1 - i32::from(hot);
        for (dy, row) in EMBLEM.iter().enumerate() {
            for (dx, pixel) in row.iter().enumerate() {
                let color = match pixel {
                    b'r' => {
                        if hot {
                            0xff646d
                        } else {
                            0xff3949
                        }
                    }
                    b'h' => 0xff9786,
                    b'd' => 0xc32646,
                    b'w' => WHITE,
                    b'b' => 0xa6dcff,
                    b'p' => 0xff9da8,
                    b'#' => DARK,
                    _ => continue,
                };
                let offset = (row.len() - dx) as i32;
                for px in [center - offset, center + offset - 1] {
                    c.fill(Rect(px, top + dy as i32, 1, 1), color);
                }
            }
        }
        return;
    }
    c.icon(
        Rect(x, y - 2, w, h),
        icon,
        if primary { 20 } else { 16 },
        if primary {
            WHITE
        } else if active || hot {
            DARK
        } else {
            0xcce8fa
        },
    );
}

impl App {
    pub(super) fn spider_radio(&mut self, c: &mut Canvas, p: &Player, pos: u32, toggle: Action) {
        c.fill(Rect(0, 0, 600, 162), DARK);
        c.fill(Rect(5, 4, 590, 154), 0x1b2131);
        skyline(c, pos);
        for x in [0, 168, 592] {
            c.fill(Rect(x, 0, 8, 162), 0x486b8d);
            c.fill(Rect(x + 1, 0, 5, 162), 0x93cbea);
            c.fill(Rect(x + 1, 0, 1, 162), 0xd1f1ff);
            for y in [5, 150] {
                c.fill(Rect(x + 2, y, 4, 6), 0x355270);
                c.fill(Rect(x + 2, y + 1, 4, 2), 0xc5efff);
            }
        }
        c.fill(Rect(176, 5, 416, 100), 0x141928);
        let loaded = self.player.is_some();
        let label = if p.playing {
            "PLAY"
        } else if loaded {
            "PAUSE"
        } else {
            "READY"
        };
        c.fill(Rect(189, 13, 44, 15), RED);
        display::line(
            c,
            Rect(211 - 3 * label.len() as i32, 17, 40, 7),
            label,
            1,
            0,
            WHITE,
        );
        display::line(c, Rect(245, 17, 26, 7), "NEXT", 1, 0, BLUE);
        let next = self.queue.items.first().map_or("—", |s| s.title.as_str());
        display::line(c, Rect(277, 17, 199, 7), next, 1, pos, 0xb4c7df);
        let time = format!("{} / {}", clock(pos), clock(p.item.duration));
        display::line(
            c,
            Rect(579 - 6 * time.len() as i32, 17, 96, 7),
            &time,
            1,
            0,
            ICE,
        );
        display::line(
            c,
            Rect(190, 40, 298, 14),
            if loaded { &p.item.title } else { "SPOTIRUST" },
            2,
            pos,
            WHITE,
        );
        c.text(
            Rect(190, 59, 295, 22),
            if loaded {
                &p.item.artist
            } else {
                "Spotify bekleniyor"
            },
            15,
            600,
            0xaac7e1,
        );
        spectrum(
            c,
            Rect(501, 30, 78, 50),
            if p.playing {
                &self.meter.levels
            } else {
                &[0.; spectrum::BANDS]
            },
        );
        let r = Rect(190, 83, 389, 19);
        let hot = p.item.duration > 0 && self.target(r, Action::Seek);
        let n = (388 * pos as u64 / p.item.duration.max(1) as u64) as i32;
        c.fill(Rect(190, 91, 389, 3), 0x394965);
        c.fill(Rect(190, 91, n, 3), RED);
        let x = 190 + n;
        c.fill(Rect(x - 4, 88, 9, 9), if hot { ICE } else { WHITE });
        c.fill(Rect(x - 2, 90, 5, 5), RED);
        c.fill(Rect(176, 105, 416, 2), DARK);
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
            (263, 46, "\u{e768}", p.playing, toggle),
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
            (547, 34, "\u{e740}", false, Action::Mini),
        ] {
            let r = Rect(x, 114, w, 38);
            let hot = self.target(r, action);
            key(c, r, icon, on, hot, w == 46);
        }
        self.mini_sliders(c, Rect(430, 115, 110, 36), p.volume);
    }
}
