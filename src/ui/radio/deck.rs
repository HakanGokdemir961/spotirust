//! Controls and display lines shared by the newer mini player themes.
use super::*;

pub(super) struct Key {
    pub r: Rect,
    pub icon: &'static str,
    pub on: bool,
    pub hot: bool,
}
/// Colours of the status label, its text, the next song, title and artist.
pub(super) struct Ink(pub u32, pub u32, pub u32, pub u32, pub u32);

pub(super) fn level(levels: &spectrum::Levels, i: usize, n: usize) -> f32 {
    let range = i * levels.len() / n..(i + 1) * levels.len() / n;
    levels[range].iter().copied().fold(0., f32::max)
}

impl App {
    /// Shuffle, previous, play, next, repeat, add and window, in this order.
    pub(super) fn deck_keys(&mut self, p: &Player, toggle: Action, at: [Rect; 7]) -> [Key; 7] {
        let added = self.added();
        let mut keys = [
            (
                "\u{e8b1}",
                p.shuffle,
                Action::Send(Command::Shuffle(!p.shuffle)),
            ),
            ("\u{e892}", false, Action::Send(Command::Previous)),
            (
                if p.playing { "\u{e769}" } else { "\u{e768}" },
                p.playing,
                toggle,
            ),
            ("\u{e893}", false, Action::Send(Command::Next)),
            (
                if p.repeat == Repeat::Track {
                    "\u{e8ed}"
                } else {
                    "\u{e8ee}"
                },
                p.repeat != Repeat::Off,
                Action::Send(Command::Repeat(p.repeat.next())),
            ),
            (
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
            ("\u{e740}", false, Action::Mini),
        ]
        .into_iter();
        at.map(|r| {
            let (icon, on, action) = keys.next().unwrap();
            let hot = self.target(r, action);
            Key { r, icon, on, hot }
        })
    }
    pub(super) fn deck_levels(&self, p: &Player) -> spectrum::Levels {
        if p.playing {
            self.meter.levels
        } else {
            [0.; spectrum::BANDS]
        }
    }
    pub(super) fn deck_status(&self, p: &Player) -> &'static str {
        if p.playing {
            "PLAY"
        } else if self.player.is_some() {
            "PAUSE"
        } else {
            "READY"
        }
    }
    /// Status, next song and time in one line, title and artist below.
    pub(super) fn deck_text(
        &self,
        c: &mut Canvas,
        p: &Player,
        pos: u32,
        (x, y, w): (i32, i32, i32),
        text: i32,
        ink: Ink,
    ) {
        let loaded = self.player.is_some();
        let label = self.deck_status(p);
        c.fill(Rect(x, y, 44, 15), ink.0);
        let left = x + 22 - 3 * label.len() as i32;
        display::line(c, Rect(left, y + 4, 40, 7), label, 1, 0, ink.1);
        let time = format!("{} / {}", clock(pos), clock(p.item.duration));
        let end = x + w - 6 * time.len() as i32;
        display::line(c, Rect(end, y + 4, 96, 7), &time, 1, 0, ink.3);
        display::line(c, Rect(x + 54, y + 4, 26, 7), "NEXT", 1, 0, ink.4);
        let next = self.queue.items.first().map_or("—", |s| s.title.as_str());
        let room = Rect(x + 86, y + 4, end - x - 98, 7);
        display::line(c, room, next, 1, pos, ink.2);
        let title = if loaded { &p.item.title } else { "SPOTIRUST" };
        display::line(c, Rect(x, y + 27, text, 14), title, 2, pos, ink.3);
        let artist = if loaded {
            &p.item.artist
        } else {
            "Spotify bekleniyor"
        };
        c.text(Rect(x, y + 45, text, 22), artist, 15, 600, ink.4);
    }
}
