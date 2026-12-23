use super::*;
const LIME: u32 = 0x8cff36;
const LCD: u32 = 0x060b07;
fn bars(c: &Canvas, x: i32, y: i32, levels: &spectrum::Levels) {
    for i in 0..28 {
        let n = (levels[i * levels.len() / 28] * 8.).round() as i32;
        for j in 0..8 {
            c.fill(
                Rect(x + i as i32 * 4, y - j * 3, 3, 2),
                if j >= n {
                    0x172414
                } else if j > 6 {
                    0xff5032
                } else if j > 4 {
                    0xffd341
                } else {
                    LIME
                },
            )
        }
    }
}
pub(super) fn preview(c: &mut Canvas, x: i32, y: i32) {
    c.fill(Rect(x + 2, y + 2, 124, 52), 0x34344b);
    c.fill(Rect(x + 5, y + 5, 118, 3), 0xffdf86);
    c.fill(Rect(x + 5, y + 10, 118, 26), LCD);
    bars(
        c,
        x + 8,
        y + 33,
        &std::array::from_fn(|i| 0.56 + 0.4 * (i as f32 * 0.53).sin()),
    );
    for i in 0..6 {
        key(c, Rect(x + 5 + i * 20, y + 38, 18, 13), false)
    }
}
impl App {
    pub(super) fn winamp(&mut self, c: &mut Canvas, p: &Player, pos: u32, toggle: Action) {
        c.fill(Rect(0, 0, 600, 162), 0x151522);
        c.fill(Rect(1, 1, 598, 160), 0x9497ad);
        c.fill(Rect(3, 3, 594, 156), 0x373753);
        for i in 0..4 {
            c.fill(
                Rect(10, 7 + i * 3, 548, 2),
                if i < 2 { 0xffea9c } else { 0xba8740 },
            )
        }
        c.fill(Rect(198, 4, 202, 17), 0x373753);
        c.center(
            Rect(198, 3, 202, 18),
            "S P O T I R U S T   •   WINAMP",
            12,
            800,
            0xffebaf,
        );
        let expand = Rect(562, 4, 30, 18);
        let hot = self.target(expand, Action::Mini);
        key(c, expand, hot);
        c.icon(expand, "\u{e740}", 11, 0x111226);
        for r in [Rect(10, 24, 146, 72), Rect(161, 24, 429, 72)] {
            c.fill(r, 0xa6a6bc);
            c.fill(Rect(r.0, r.1, r.2 - 1, r.3 - 1), 0x141322);
            c.fill(Rect(r.0 + 2, r.1 + 2, r.2 - 4, r.3 - 4), LCD)
        }
        c.icon(
            Rect(16, 33, 23, 28),
            if p.playing { "\u{e768}" } else { "\u{e769}" },
            14,
            LIME,
        );
        display::line(c, Rect(40, 37, 108, 21), &clock(pos), 3, 0, LIME);
        bars(c, 26, 88, &self.meter.levels);
        display::line(
            c,
            Rect(173, 34, 405, 14),
            if p.item.title.is_empty() {
                "SPOTIRUST"
            } else {
                &p.item.title
            },
            2,
            pos,
            LIME,
        );
        c.text(Rect(173, 51, 404, 20), &p.item.artist, 14, 700, 0xdafcb8);
        c.text(
            Rect(173, 71, 403, 18),
            &format!(
                "SIRADA   /   {}",
                self.queue.items.first().map_or("—", |s| &s.title)
            ),
            12,
            600,
            0x9dbf8e,
        );
        self.target(Rect(10, 97, 580, 19), Action::Seek);
        c.fill(Rect(10, 102, 580, 7), 0x141321);
        c.fill(Rect(10, 109, 580, 1), 0xa1a2bf);
        let x = 10 + (553. * pos as f64 / p.item.duration.max(1) as f64) as i32;
        c.fill(Rect(x, 100, 27, 12), 0xcc8b38);
        c.fill(Rect(x, 100, 27, 6), 0xffde7b);
        for i in 0..3 {
            c.fill(Rect(x + 9 + i * 4, 102, 1, 8), 0x764e29)
        }
        for (i, (icon, action, lit)) in [
            ("\u{e892}", Action::Send(Command::Previous), false),
            (
                if p.playing { "\u{e769}" } else { "\u{e768}" },
                toggle,
                true,
            ),
            ("\u{e893}", Action::Send(Command::Next), false),
            (
                "\u{e8b1}",
                Action::Send(Command::Shuffle(!p.shuffle)),
                p.shuffle,
            ),
            (
                if p.repeat == Repeat::Track {
                    "\u{e8ed}"
                } else {
                    "\u{e8ee}"
                },
                Action::Send(Command::Repeat(p.repeat.next())),
                p.repeat != Repeat::Off,
            ),
            ("\u{e710}", Action::AddTrack, self.added()),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect(10 + i as i32 * 49, 119, 47, 34);
            let hot = self.target(r, action);
            key(c, r, hot);
            c.icon(r, icon, 17, 0x101125);
            if lit {
                c.fill(Rect(r.0 + 6, 125, 4, 4), LIME)
            }
        }
        if c.theme.0[3] == BLUE {
            c.theme.0[3] = LIME;
        }
        self.mini_sliders(c, Rect(316, 118, 272, 36), p.volume);
    }
}
