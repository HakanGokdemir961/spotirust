use super::*;
mod discover;
use crate::theme::{mix, ON_ACCENT, ON_TEXT};
pub(super) const SIDE: i32 = 264;
pub(super) const X: i32 = SIDE + 24;
const GLOW: i32 = 260;
/// Marks a waiting update in every theme.
const NOTICE: u32 = 0xffcf40;
pub(super) fn clock(ms: u32) -> String {
    format!("{}:{:02}", ms / 60_000, ms / 1000 % 60)
}
pub(super) fn search_rect(w: i32, view: &View) -> Rect {
    let left = X + if matches!(
        view,
        View::Playlist(_) | View::Artist(_) | View::Album(_) | View::Lyrics
    ) {
        50
    } else {
        0
    };
    // Leave room for the buttons that some pages add on the right.
    let right = w - match view {
        View::Lists => 358,
        View::Discover => 322,
        View::Account => 294,
        _ => 176,
    };
    let width = (right - left).min(460);
    Rect(((w - width) / 2).clamp(left, right - width), 22, width, 44)
}
/// Background colour at height `y`: the accent glows softly from the top.
pub(super) fn glow(c: &Canvas, y: i32) -> u32 {
    let (bg, accent) = (c.theme.color(BG), c.theme.color(GREEN));
    let p = (GLOW - y).clamp(0, GLOW) * 100 / GLOW;
    mix(bg, mix(bg, accent, 17), p as u32)
}
/// Card colour on the brighter side of a gradient.
pub(super) fn tint(c: &Canvas, percent: u32) -> u32 {
    mix(c.theme.color(PANEL), c.theme.color(GREEN), percent)
}
/// Rounds the corners of artwork drawn edge to edge inside a card.
fn round_corners(c: &Canvas, Rect(x, y, w, h): Rect, r: i32) {
    let lift = c.lift();
    for i in 0..r {
        let d = (r - i) as f32 - 0.5;
        let cut = if c.stepped() {
            Canvas::step(r, i)
        } else {
            r - ((r * r) as f32 - d * d).sqrt().round() as i32
        };
        for row in [y + i, y + h - 1 - i] {
            for left in [x, x + w - cut] {
                c.fill(Rect(left, row, cut, 1), glow(c, row - lift));
            }
        }
    }
}
/// Width of the progress bar in a window of width `w`.
pub(super) fn progress_span(w: i32) -> i32 {
    (w * 32 / 100).min(500)
}
fn go_search() -> Action {
    Action::Go(View::Search(String::new(), Kind::All))
}
fn open_spotify() -> Action {
    Action::Open("spotify:".into())
}
impl App {
    pub(super) fn target(&mut self, r: Rect, action: Action) -> bool {
        let mut r = r;
        if let Some((area, lift)) = self.clip {
            r.1 -= lift;
            r = r.cut(area);
            if r.2 == 0 || r.3 == 0 {
                return false;
            }
        }
        self.targets.push((r, action));
        r.contains(self.mouse)
    }
    pub(super) fn button(
        &mut self,
        c: &mut Canvas,
        r: Rect,
        label: &str,
        primary: bool,
        action: Action,
    ) {
        let hot = self.target(r, action);
        c.round(
            r,
            r.3 / 2,
            match (primary, hot) {
                (true, true) => 0xd6ff95,
                (true, false) => GREEN,
                (false, true) => 0x444951,
                _ => HOVER,
            },
        );
        c.center(r, label, 14, 600, if primary { ON_ACCENT } else { INK });
    }
    pub(super) fn layout(&mut self, c: &mut Canvas, w: i32, h: i32) {
        self.targets.clear();
        c.theme = if self.mini {
            let mut mini = self.theme;
            mini.0[..3].copy_from_slice(&Theme::default().0[..3]);
            mini.0[3] = mini.1.led(mini.0[3]);
            mini
        } else {
            self.theme.main()
        };
        c.smooth = !self.mini;
        c.fill(Rect(0, 0, w, h), BG);
        if self.mini {
            self.radio(c, w, h);
        } else {
            for y in (0..GLOW).step_by(2) {
                c.fill(Rect(0, y, w, 2), glow(c, y));
            }
            self.sidebar(c, h);
            radio::header(c, self.theme.2, w);
            let lists = self.connected && self.view == View::Lists;
            if matches!(
                self.view,
                View::Playlist(_) | View::Artist(_) | View::Album(_) | View::Lyrics
            ) {
                self.button(
                    c,
                    Rect(X, 24, 40, 40),
                    "‹",
                    false,
                    if self.back.is_empty() {
                        Action::Go(View::Lists)
                    } else {
                        Action::Back
                    },
                );
            }
            let r = search_rect(w, &self.view);
            let active = matches!(self.view, View::Search(..));
            let hot = !active && self.target(r, go_search());
            c.round(r, 22, if hot { HOVER } else { INPUT });
            c.icon(Rect(r.0 + 3, 22, 40, 44), "\u{e721}", 19, INK);
            if active {
                let submit = Rect(r.0 + r.2 - 41, 24, 40, 40);
                self.target(submit, Action::Submit);
                c.icon(submit, "\u{e72a}", 18, GREEN);
            } else {
                c.text(
                    Rect(r.0 + 44, 22, r.2 - 56, 44),
                    "Ne dinlemek istiyorsun?",
                    16,
                    500,
                    DIM,
                );
            }
            if lists {
                self.button(
                    c,
                    Rect(w - 348, 27, 78, 35),
                    "Liste",
                    !self.grid,
                    Action::Grid(false),
                );
                self.button(
                    c,
                    Rect(w - 264, 27, 84, 35),
                    "Izgara",
                    self.grid,
                    Action::Grid(true),
                );
            }
            self.button(
                c,
                Rect(w - 164, 27, 132, 35),
                "Mini oynatıcı",
                false,
                Action::Mini,
            );
            match self.view {
                View::Editor(_) => self.edit_page(c, w),
                View::Downloads => self.download_page(c, w, h),
                View::Discover => self.discover(c, w, h),
                View::Home => self.home(c, w, h),
                View::Soloist => self.soloist(c, w),
                View::Lyrics => self.lyrics_page(c, w, h),
                View::Account => self.account(c, w),
                View::Settings => self.settings(c, w),
                _ => self.library(c, w, h),
            }
            self.controls(c, w, h);
            if self.queue.open {
                self.queue_panel(c, w, h);
            }
            if let Some((r, Action::Edit(None) | Action::Go(View::Downloads))) =
                self.hit(self.mouse)
            {
                let tip = Rect(r.0 - 20, 142, 154, 30);
                c.round(tip, 8, HOVER);
                c.center(
                    tip,
                    if r.0 == 52 {
                        "Yeni çalma listesi"
                    } else {
                        "İndirilenler"
                    },
                    14,
                    600,
                    INK,
                );
            } else if let Some((r, Action::MatchThemes)) = self.hit(self.mouse) {
                let tip = Rect(r.0 + r.2 - 250, 118, 250, 30);
                c.round(tip, 8, HOVER);
                let label = if self.settings_tab == SettingsTab::MiniThemes {
                    "Ana temayı mini temayla eşle"
                } else {
                    "Mini temayı ana temayla eşle"
                };
                c.center(tip, label, 14, 600, INK);
            } else if let Some((r, Action::Send(Command::Enqueue(_)))) = self.hit(self.mouse) {
                let tip = Rect(r.0 - 78, r.1 - 32, 116, 30);
                c.round(tip, 8, HOVER);
                c.center(tip, "Sıraya ekle", 14, 600, INK);
            } else if let Some((r, Action::Lyrics)) = self.hit(self.mouse) {
                let tip = Rect(r.0 - 40, r.1 - 36, 120, 30);
                c.round(tip, 8, HOVER);
                c.center(tip, "Şarkı sözleri", 14, 600, INK);
            } else if let Some((r, Action::AddSimilar(_))) = self.hit(self.mouse) {
                let tip = Rect(r.0 - 78, r.1 - 32, 116, 30);
                c.round(tip, 8, HOVER);
                c.center(tip, "Bu listeye ekle", 14, 600, INK);
            } else if let Some((r, Action::MoreSimilar)) = self.hit(self.mouse) {
                let tip = Rect(r.0 - 118, r.1 - 32, 156, 30);
                c.round(tip, 8, HOVER);
                c.center(tip, "Başka şarkılar öner", 14, 600, INK);
            } else if let Some((r, Action::Send(Command::RemoveTrack { .. }))) =
                self.hit(self.mouse)
            {
                let tip = Rect(r.0 - 143, r.1 - 32, 181, 30);
                c.round(tip, 8, HOVER);
                c.center(tip, "Çalma listesinden kaldır", 14, 600, INK);
            }
        }
        if let Some((text, _)) = &self.notice {
            let r = if self.mini {
                Rect(4, 0, w - 8, 30)
            } else {
                Rect(X, h - 151, w - X - 32, 39)
            };
            c.round(r, 9, 0x394038);
            c.center(r, text, 14, 600, INK);
        }
    }

    fn sidebar(&mut self, c: &mut Canvas, h: i32) {
        let bottom = h - 106;
        c.round(Rect(8, 8, SIDE - 8, bottom - 8), 10, 0x101112);
        let home = Rect(18, 18, 150, 38);
        let hot = self.target(home, Action::Go(View::Discover));
        c.logo(18, 21, 32);
        c.text(
            Rect(57, 18, 110, 38),
            "Ana sayfa",
            19,
            750,
            if hot || self.view == View::Discover {
                GREEN
            } else {
                INK
            },
        );
        for (x, icon, view) in [
            (174, "\u{e77b}", View::Account),
            (216, "\u{e713}", View::Settings),
        ] {
            let r = Rect(x, 20, 34, 34);
            let selected = self.view == view;
            let account = view == View::Account;
            let hot = self.target(r, Action::Go(view));
            if account && self.connected && self.covers.profile().is_some() {
                c.circle(x + 17, 37, 18, if selected || hot { GREEN } else { PANEL });
                if c.avatar(x + 1, 21, 32, self.covers.profile()) {
                    continue;
                }
            }
            if hot || selected || x == 174 {
                c.circle(x + 17, 37, 17, if hot { HOVER } else { PANEL });
            }
            c.icon(r, icon, 16, if selected { GREEN } else { INK });
            if !account && self.system.available() {
                c.circle(x + 28, 25, 8, 0x101112);
                c.circle(x + 28, 25, 7, NOTICE);
                c.center(Rect(x + 21, 17, 14, 15), "!", 12, 800, 0x201a00);
            }
        }
        let liked = self.view == View::Liked;
        for (r, name, selected, view) in [
            (
                Rect(20, 66, 114, 32),
                "Çalma listeleri",
                matches!(self.view, View::Lists | View::Playlist(_)),
                View::Lists,
            ),
            (Rect(141, 66, 110, 32), "Beğenilenler", liked, View::Liked),
        ] {
            let hot = self.target(r, Action::Go(view));
            c.round(
                r,
                16,
                if selected {
                    INK
                } else if hot {
                    HOVER
                } else {
                    PANEL
                },
            );
            c.center(r, name, 14, 600, if selected { ON_TEXT } else { INK });
        }
        let search = Rect(16, 104, 38, 36);
        let hot = self.target(search, go_search());
        if hot {
            c.circle(35, 122, 17, HOVER);
        }
        c.icon(
            search,
            "\u{e721}",
            17,
            if matches!(self.view, View::Search(..)) {
                GREEN
            } else {
                INK
            },
        );
        for (x, icon, action) in [
            (52, "\u{e710}", Action::Edit(None)),
            (84, "\u{e896}", Action::Go(View::Downloads)),
        ] {
            let r = Rect(x, 104, 32, 36);
            if self.target(r, action) {
                c.circle(x + 16, 122, 16, HOVER);
            }
            c.icon(
                r,
                icon,
                17,
                if x == 84 && self.view == View::Downloads {
                    GREEN
                } else {
                    INK
                },
            );
        }
        let compact = self.shelf.compact;
        let hot = self.target(Rect(116, 104, 134, 36), Action::Compact);
        let color = if hot { INK } else { DIM };
        c.center(
            Rect(124, 104, 96, 36),
            if compact { "Kompakt" } else { "Varsayılan" },
            14,
            600,
            color,
        );
        c.icon(Rect(218, 104, 32, 36), "\u{e8fd}", 16, color);

        if !self.connected && self.shelf.lists.is_empty() {
            c.text(
                Rect(24, 154, SIDE - 48, 24),
                if self.access_denied.is_some() {
                    "Kitaplığa erişim yok"
                } else {
                    "Listelerini görmek için"
                },
                15,
                600,
                INK,
            );
            c.text(
                Rect(24, 178, SIDE - 48, 22),
                if self.access_denied.is_some() {
                    "Spotify isteği reddetti (403)."
                } else {
                    "Spotify hesabını bağla."
                },
                14,
                400,
                DIM,
            );
            self.button(
                c,
                Rect(24, 215, 136, 36),
                if self.access_denied.is_some() {
                    "Ayrıntılar"
                } else {
                    "Hesabı bağla"
                },
                true,
                Action::Go(View::Account),
            );
            return;
        }
        let folded = self.shelf.folded;
        let hot = self.target(Rect(15, 144, SIDE - 22, 56), Action::Fold);
        if hot {
            c.round(Rect(15, 144, SIDE - 22, 56), 7, PANEL);
        }
        c.round(Rect(22, 149, 46, 46), 5, 0x292a2b);
        c.round(Rect(33, 162, 12, 8), 2, DIM);
        c.round(Rect(33, 165, 24, 17), 2, DIM);
        c.fill(Rect(35, 164, 8, 5), 0x292a2b);
        c.fill(Rect(35, 167, 20, 13), 0x292a2b);
        c.text(Rect(79, 150, 138, 23), "Tüm listeler", 16, 650, INK);
        let count = self.shelf.lists.len();
        let subtitle = if self.shelf.loading {
            "Yükleniyor…".to_owned()
        } else {
            format!(
                "{count}{} çalma listesi",
                if self.shelf.more { "+" } else { "" }
            )
        };
        c.text(Rect(79, 173, 145, 21), &subtitle, 14, 400, DIM);
        c.icon(
            Rect(221, 152, 28, 40),
            if folded { "\u{e70d}" } else { "\u{e70e}" },
            13,
            DIM,
        );
        if folded {
            return;
        }
        let pitch = if compact { 44 } else { 62 };
        let size = pitch - 14;
        let top = 204;
        let available = bottom - top - if self.shelf.failed { 42 } else { 4 };
        let capacity = available as f32 / pitch as f32;
        self.shelf.capacity = capacity;
        let end = (count as f32 - capacity).max(0.);
        self.shelf.scroll.clamp(end);
        let (first, part) = self.shelf.scroll.first();
        self.begin_scroll(c, Rect(8, top, SIDE - 8, available), part, pitch);
        for i in 0..(capacity.ceil() as usize + 1).min(count - first) {
            let list = self.shelf.lists[first + i].clone();
            let y = top + i as i32 * pitch;
            let row = Rect(16, y, SIDE - 24, pitch - 2);
            let selected = matches!(&self.view,View::Playlist(v) if v.uri==list.uri);
            let playing = self.player.as_ref().is_some_and(|p| {
                p.playing && p.context.strip_prefix("spotify:playlist:") == Some(&list.uri)
            });
            let hot = self.target(
                row,
                if self.connected {
                    Action::Go(View::Playlist(list.clone()))
                } else {
                    Action::Send(Command::Play(format!("spotify:playlist:{}", list.uri)))
                },
            );
            if selected || hot {
                c.round(row, 7, if hot { HOVER } else { PANEL });
            }
            self.playlist_cover(c, &list, 30, y + 6, size);
            if hot {
                self.playlist_play(
                    c,
                    &list,
                    30 + size / 2,
                    y + 6 + size / 2,
                    if compact { 12 } else { 16 },
                );
            }
            let x = 42 + size;
            let width = SIDE - x - if playing { 40 } else { 18 };
            c.text(
                Rect(x, y + if compact { 2 } else { 8 }, width, 22),
                &list.title,
                16,
                600,
                if playing { GREEN } else { INK },
            );
            c.text(
                Rect(x, y + if compact { 22 } else { 31 }, width, 19),
                &list.artist,
                13,
                400,
                DIM,
            );
            if playing {
                c.icon(Rect(SIDE - 38, y, 28, pitch), "\u{e995}", 15, GREEN);
            }
        }
        self.end_scroll(c);
        if end > 0. {
            let handle = ((available as f32 * capacity) as i32 / count as i32).max(16);
            let pos = ((available - handle) as f32 * self.shelf.scroll.at / end) as i32;
            c.round(Rect(SIDE - 5, top + pos, 3, handle), 1, 0x54565a);
        }
        if self.shelf.failed {
            self.button(
                c,
                Rect(24, bottom - 40, 138, 32),
                "Tekrar dene",
                false,
                Action::RefreshShelf,
            );
        }
    }

    fn recent_cards(&mut self, c: &mut Canvas, width: i32, h: i32, lists: &[Item]) {
        let rows = lists.len().div_ceil(2) as i32;
        let hero = (h - 254 - rows * 56).clamp(96, 218);
        c.gradient(Rect(X, 87, width, hero), 14, tint(c, 26), PANEL);
        let side = hero - 28;
        c.sleeve(
            X + 14,
            101,
            side,
            self.player.as_ref().and_then(|p| p.cover.as_ref()),
        );
        let tx = X + side + 32;
        let tw = width - side - 48;
        let cy = 87 + hero / 2;
        let player = self.player.clone();
        let p = player.as_ref();
        c.text(
            Rect(tx, cy - 43, tw, 20),
            match p {
                Some(v) if v.playing => "Ç A L I Y O R",
                Some(_) => "D U R A K L A T I L D I",
                None => "S P O T I R U S T",
            },
            12,
            700,
            GREEN,
        );
        c.text(
            Rect(tx, cy - 21, tw, 38),
            p.map_or("Müziğini başlat", |v| &v.item.title),
            27,
            700,
            INK,
        );
        c.text(
            Rect(tx, cy + 18, tw, 25),
            p.map_or("Aşağıdan bir liste seç.", |v| &v.item.artist),
            16,
            500,
            DIM,
        );
        let top = 87 + hero + 12;
        c.text(
            Rect(X, top, width - 135, 32),
            "Son dinlediğin listeler",
            20,
            700,
            INK,
        );
        if self.history.len() > 1 {
            self.button(
                c,
                Rect(X + width - 116, top, 116, 32),
                "Son şarkılar",
                false,
                Action::ToggleHistory,
            );
        }
        let y = top + 42;
        let stride = ((h - 104 - y) / rows).clamp(40, 72);
        let slot = (width - 12) / 2;
        for (i, list) in lists.iter().enumerate() {
            let left = X + (i as i32 % 2) * (slot + 12);
            let top = y + (i as i32 / 2) * stride;
            let card = Rect(left, top, slot, stride - 7);
            let play = Action::Send(Command::Play(format!("spotify:playlist:{}", list.uri)));
            let hot = self.target(
                card,
                if self.connected {
                    Action::Go(View::Playlist(list.clone()))
                } else {
                    play
                },
            );
            let active = p.is_some_and(|v| {
                v.playing && v.context.strip_prefix("spotify:playlist:") == Some(&list.uri)
            });
            c.round(
                card,
                8,
                if hot {
                    HOVER
                } else if active {
                    ACTIVE
                } else {
                    PANEL
                },
            );
            let size = card.3 - 8;
            self.playlist_cover(c, list, left + 4, top + 4, size);
            let detail = !list.artist.is_empty() && card.3 >= 46;
            let mid = top + card.3 / 2;
            c.text(
                Rect(
                    left + size + 15,
                    mid - if detail { 21 } else { 12 },
                    slot - size - 66,
                    23,
                ),
                &list.title,
                15,
                650,
                if active { GREEN } else { INK },
            );
            if detail {
                c.text(
                    Rect(left + size + 15, mid + 1, slot - size - 66, 19),
                    &list.artist,
                    13,
                    400,
                    DIM,
                );
            }
            self.playlist_play(c, list, left + slot - 25, mid, 15);
        }
    }
    fn home(&mut self, c: &mut Canvas, w: i32, h: i32) {
        let width = w - X - 32;
        let lists: Vec<_> = self
            .shelf
            .recent
            .iter()
            .filter_map(|id| self.shelf.lists.iter().find(|v| v.uri == *id).cloned())
            .collect();
        if !lists.is_empty() && (!self.show_tracks || self.history.len() < 2) {
            self.recent_cards(c, width, h, &lists);
            return;
        }
        let y = 87;
        let hero = if h < 650 { 224 } else { 266 };
        c.gradient(Rect(X, y, width, hero), 18, tint(c, 26), PANEL);
        let side = (hero - 52).min((width - 254) * 2 / 3);
        let bx = X + 26;
        let cy = y + hero / 2;
        let disc_x = bx + side - 42;
        let p = self.player.clone();
        if let Some(cover) = p.as_ref().and_then(|v| v.cover.as_ref()) {
            for i in (1..=side / 2 - 5).rev() {
                c.circle(disc_x, cy, i, if i % 6 == 0 { 0x33373b } else { 0x111315 });
            }
            c.circle(disc_x, cy, side / 5, 0x718350);
            c.sleeve(bx, y + 26, side, Some(cover));
        } else {
            c.logo(bx + (disc_x - side / 2 - bx) / 2, cy - side / 2, side);
        }
        let tx = disc_x + side / 2 + 26;
        let tw = w - 56 - tx;
        let status = match &p {
            Some(p) if p.playing => "Ç A L I Y O R",
            Some(_) => "D U R A K L A T I L D I",
            None => "S P O T I R U S T",
        };
        c.text(Rect(tx, cy - 90, tw, 23), status, 12, 700, GREEN);
        let (title, artist, album) = if let Some(p) = &p {
            (
                p.item.title.as_str(),
                p.item.artist.as_str(),
                p.item.album.as_str(),
            )
        } else if self.solo.enabled() {
            (
                self.solo.mode.label(),
                "Spotify Soloist",
                if self.solo.mode.paired() {
                    "Bir bağlantı yapıştır veya şarkı ara."
                } else {
                    "Kurulumu Soloist ekranında tamamla."
                },
            )
        } else if self.connected {
            (
                "Müziğini başlat",
                "Spotify Connect",
                "Bir cihazda oynatmayı başlat.",
            )
        } else {
            (
                "Bilgisayarında çal",
                "Spotify masaüstünü kapatabilirsin.",
                "Soloist kurulumu için Premium gerekir.",
            )
        };
        c.text(
            Rect(tx, cy - 62, tw, 46),
            title,
            if tw < 330 { 27 } else { 34 },
            700,
            INK,
        );
        c.text(Rect(tx, cy - 13, tw, 26), artist, 18, 600, INK);
        c.text(Rect(tx, cy + 16, tw, 24), album, 15, 400, DIM);
        let action = if self.solo.enabled() || (p.is_none() && !self.connected) {
            Action::Go(View::Soloist)
        } else {
            match p {
                Some(v) if !v.item.uri.is_empty() => Action::Open(v.item.uri),
                Some(v) => Action::Item(v.item),
                None => open_spotify(),
            }
        };
        self.button(
            c,
            Rect(tx, cy + 57, 148, 37),
            if self.solo.enabled() {
                "Soloist ayarları"
            } else if self.player.is_none() && !self.connected {
                "Soloist’i kur"
            } else if self.player.is_none() {
                "Spotify’ı aç"
            } else if self.connected {
                "Spotify’da aç"
            } else {
                "Spotify’da ara"
            },
            true,
            action,
        );
        self.button(
            c,
            Rect(tx + 159, cy + 57, 81, 37),
            "Ara",
            false,
            go_search(),
        );

        let top = y + hero + 23;
        if self.history.len() > 1 {
            if !lists.is_empty() {
                self.button(
                    c,
                    Rect(X + width - 116, top, 116, 32),
                    "Son listeler",
                    false,
                    Action::ToggleHistory,
                );
            }
            c.text(
                Rect(X, top, width, 30),
                "Son dinlediğin şarkılar",
                20,
                650,
                INK,
            );
            self.rows(c, w, h, top + 41, true);
        } else {
            c.text(Rect(X, top, width, 30), "Hızlı erişim", 20, 650, INK);
            let slot = (width - 24) / 3;
            for (i, (glyph, title, action, color)) in [
                (
                    "\u{eb51}",
                    "Beğenilenler",
                    Action::Go(View::Liked),
                    0xf2b1c6,
                ),
                (
                    "\u{e8fd}",
                    "Çalma listeleri",
                    Action::Go(View::Lists),
                    0xb8b7ff,
                ),
                ("\u{e721}", "Müzik ara", go_search(), GREEN),
            ]
            .into_iter()
            .enumerate()
            {
                let x = X + i as i32 * (slot + 12);
                let r = Rect(x, top + 45, slot, (h - top - 160).clamp(68, 108));
                let hot = self.target(r, action);
                c.round(r, 13, if hot { HOVER } else { PANEL });
                let mid = r.1 + r.3 / 2;
                let tile = Rect(x + 12, mid - 19, 38, 38);
                let shade = mix(c.theme.color(color), c.theme.color(BG), 45);
                c.gradient(tile, 10, color, shade);
                c.icon(tile, glyph, 19, NAV);
                c.text(Rect(x + 60, r.1, slot - 64, r.3), title, 15, 600, INK);
            }
        }
    }
    fn soloist(&mut self, c: &mut Canvas, w: i32) {
        let tx = X + 24;
        let width = w - X - 32;
        let tw = width - 48;
        let mode = self.solo.mode;
        c.round(Rect(X, 84, width, 354), 16, PANEL);
        if matches!(mode, Mode::Off | Mode::Failed) {
            c.text(
                Rect(tx, 99, tw, 30),
                "Spotify masaüstü kapalıyken dinle",
                21,
                700,
                INK,
            );
            let busy = self.download.is_some();
            let automatic = self.installed_digest.is_some();
            let instruction = if busy {
                "1. Soloist paketi Spotify’dan alınıyor. Pencereyi açık tut."
            } else if automatic {
                "1. Soloist kuruldu ve seçildi. Şimdi anahtarını girebilirsin."
            } else if self.solo.path.is_some() {
                "1. Bilgisayarındaki soloist.exe seçildi."
            } else {
                "1. Soloist’i Spotify’dan otomatik indir veya bilgisayarından seç."
            };
            c.text(
                Rect(tx, 132, tw, 25),
                instruction,
                15,
                400,
                if !busy && self.solo.path.is_some() {
                    GREEN
                } else {
                    DIM
                },
            );
            if busy {
                c.round(Rect(tx, 166, tw - 146, 36), 16, ACTIVE);
                c.center(
                    Rect(tx, 166, tw - 146, 36),
                    &self.download_status,
                    14,
                    600,
                    GREEN,
                );
            } else {
                self.button(
                    c,
                    Rect(tx, 166, 145, 36),
                    if automatic {
                        "Tekrar indir"
                    } else {
                        "İndir ve kur"
                    },
                    !automatic,
                    Action::InstallSoloist,
                );
                self.button(
                    c,
                    Rect(tx + 156, 166, 118, 36),
                    "Dosya seç",
                    false,
                    Action::SelectSoloist,
                );
            }
            self.button(
                c,
                Rect(w - 192, 166, 136, 36),
                "Resmî sayfa",
                false,
                Action::Open(soloist::DOWNLOAD.into()),
            );
            c.fill(Rect(tx, 218, tw, 1), LINE);
            c.text(
                Rect(tx, 231, tw - 157, 30),
                "2. Premium hesabınla Soloist API anahtarı oluştur.",
                15,
                600,
                INK,
            );
            self.button(
                c,
                Rect(w - 205, 228, 149, 33),
                "Anahtar oluştur",
                false,
                Action::Open(soloist::KEY_PAGE.into()),
            );
            c.round(Rect(tx, 275, tw - 176, 44), 9, INPUT);
            self.button(
                c,
                Rect(w - 220, 275, 164, 44),
                "Kaydet ve başlat",
                true,
                Action::Submit,
            );
            c.text(
                Rect(tx, 329, tw, 22),
                "Anahtar Windows Kimlik Bilgileri Yöneticisi’ne kaydedilir.",
                14,
                400,
                DIM,
            );
            c.text(
                Rect(tx, 350, tw, 22),
                "Soloist, Spotirust ile birlikte başlar ve kapanır.",
                14,
                400,
                DIM,
            );
            if self.solo.saved && !busy {
                self.button(
                    c,
                    Rect(tx, 386, 142, 36),
                    "Yeniden dene",
                    false,
                    Action::RetrySoloist,
                );
            }
            if mode == Mode::Failed && !busy {
                self.button(
                    c,
                    Rect(tx + 154, 386, 172, 36),
                    if self.solo.saved {
                        "Kaydı kaldır"
                    } else {
                        "Yerel moda dön"
                    },
                    false,
                    Action::DisableSoloist,
                );
            } else {
                c.text(
                    Rect(tx, 384, tw, 35),
                    "3. Telefonda Spotify’ın cihaz listesinden Spotirust’ı seç.",
                    15,
                    600,
                    GREEN,
                );
            }
        } else {
            let paired = mode.paired();
            c.logo(tx, 116, 32);
            c.text(
                Rect(tx + 44, 108, tw - 48, 45),
                mode.label(),
                24,
                700,
                GREEN,
            );
            let (first, second, third) = match mode {
                Mode::Starting => (
                    "Soloist arka planda başlatılıyor.",
                    "İlk açılışta cihazı telefonundan eşleştireceksin.",
                    "",
                ),
                Mode::Pairing => (
                    "1. Telefon ve bilgisayar aynı yerel ağda olsun.",
                    "2. Telefonunda Spotify’ı aç ve cihaz listesinden Spotirust’ı seç.",
                    "3. Eşleştirme bitince telefonundaki uygulamayı kapatabilirsin.",
                ),
                _ => (
                    "Müzik bu bilgisayarın varsayılan ses çıkışından çalar.",
                    "Ara ekranına Spotify parça, albüm veya liste bağlantısı yapıştır.",
                    "Metin araması ve kitaplık için Hesap bölümünden giriş yap.",
                ),
            };
            for (i, line) in [first, second, third].into_iter().enumerate() {
                c.text(Rect(tx, 171 + i as i32 * 36, tw, 32), line, 16, 400, INK);
            }
            if paired {
                self.button(
                    c,
                    Rect(tx, 292, 182, 39),
                    "Bağlantıdan çal",
                    true,
                    go_search(),
                );
                self.button(
                    c,
                    Rect(tx + 194, 292, 160, 39),
                    if self.connected {
                        "Kitaplığa git"
                    } else {
                        "Hesabı bağla"
                    },
                    false,
                    Action::Go(if self.connected {
                        View::Lists
                    } else {
                        View::Account
                    }),
                );
            }
            c.fill(Rect(tx, 350, tw, 1), LINE);
            if self.solo.saved {
                self.button(
                    c,
                    Rect(tx, 373, 224, 39),
                    "Durdur ve anahtarı unut",
                    false,
                    Action::DisableSoloist,
                );
                c.text(
                    Rect(tx + 238, 373, tw - 238, 39),
                    "Soloist eşleştirmesi korunur.",
                    14,
                    400,
                    DIM,
                );
            }
        }
        if !self.solo.problem.is_empty() {
            c.text(
                Rect(X, 445, width, 28),
                &self.solo.problem,
                14,
                600,
                0xffbd91,
            );
        }
    }
    fn settings(&mut self, c: &mut Canvas, w: i32) {
        let width = w - X - 32;
        for (offset, size, label, tab) in [
            (0, 194, "Ana oynatıcı teması", SettingsTab::MainThemes),
            (201, 194, "Mini oynatıcı teması", SettingsTab::MiniThemes),
            (402, 110, "Sistem", SettingsTab::System),
        ] {
            self.button(
                c,
                Rect(X + offset, 78, size, 36),
                label,
                self.settings_tab == tab,
                Action::SettingsTab(tab),
            );
        }
        if self.system.available() {
            c.circle(X + 402 + 95, 96, 4, NOTICE);
        }
        // The narrowest window has room for a symbol only.
        let wide = width >= 512 + 160;
        let r = if wide {
            Rect(X + width - 146, 78, 146, 36)
        } else {
            Rect(X + width - 36, 78, 36, 36)
        };
        let same = self.theme.1 == self.theme.2;
        let hot = self.target(r, Action::MatchThemes);
        c.round(r, 18, if hot { 0x444951 } else { HOVER });
        let color = if same { GREEN } else { INK };
        let link = Rect(r.0 + if wide { 6 } else { 0 }, r.1, 36, 36);
        c.icon(link, if same { "\u{e73e}" } else { "\u{e71b}" }, 15, color);
        if wide {
            let label = if same {
                "Temalar eşit"
            } else {
                "Temaları eşle"
            };
            c.text(Rect(r.0 + 42, r.1, r.2 - 46, 36), label, 14, 600, color);
        }
        match self.settings_tab {
            SettingsTab::System => self.system_page(c, width),
            tab => {
                let main = tab == SettingsTab::MainThemes;
                for (i, (mode, _, name)) in MiniTheme::ALL.into_iter().enumerate() {
                    let span = (width - 10) / 2;
                    let x = X + i as i32 % 2 * (span + 10);
                    let y = 122 + i as i32 / 2 * 64;
                    let r = Rect(x, y, span, 60);
                    let hot = self.target(
                        r,
                        if main {
                            Action::MainTheme(mode)
                        } else {
                            Action::MiniTheme(mode)
                        },
                    );
                    let selected = mode == if main { self.theme.2 } else { self.theme.1 };
                    c.round(r, 12, if selected { GREEN } else { LINE });
                    c.round(
                        Rect(x + 2, y + 2, span - 4, 56),
                        10,
                        if hot { HOVER } else { PANEL },
                    );
                    if !main {
                        c.theme.0[3] = mode.led(self.theme.0[3]);
                    }
                    radio::theme_preview(c, x + 10, y + 2, mode, main);
                    c.theme = self.theme.main();
                    c.text(
                        Rect(x + 148, y, span - 152, 60),
                        name,
                        16,
                        700,
                        if selected { GREEN } else { INK },
                    );
                }
                c.text(Rect(X, 382, 200, 34), "Renkler", 19, 700, INK);
                self.button(
                    c,
                    Rect(w - 188, 382, 156, 34),
                    "Renkleri sıfırla",
                    false,
                    Action::ResetColors,
                );
                let span = if main { (width - 16) / 3 } else { width };
                for (i, label) in ["Arka plan", "Vurgu", "Yazı", "Ekran ve ışıklar"]
                    .iter()
                    .enumerate()
                {
                    if main == (i == 3) {
                        continue;
                    }
                    let x = X + (i % 3) as i32 * (span + 8);
                    let r = Rect(x, 422, span, 62);
                    let hot = self.target(r, Action::PickColor(i));
                    c.round(r, 11, if hot { HOVER } else { PANEL });
                    c.circle(x + 29, 453, 18, DIM);
                    let color = if main {
                        self.theme.main().0[i]
                    } else {
                        self.theme.1.led(self.theme.0[i])
                    };
                    c.circle(x + 29, 453, 16, color);
                    c.text(Rect(x + 60, 427, span - 65, 26), label, 16, 600, INK);
                    c.text(
                        Rect(x + 60, 453, span - 65, 22),
                        &format!("#{color:06X}"),
                        14,
                        500,
                        DIM,
                    )
                }
            }
        }
    }
    fn account(&mut self, c: &mut Canvas, w: i32) {
        self.button(
            c,
            Rect(w - 284, 27, 108, 35),
            "Soloist",
            false,
            Action::Go(View::Soloist),
        );
        let inner = w - X - 32;
        c.round(Rect(X, 87, inner, 346), 17, PANEL);
        let tx = X + 25;
        let tw = inner - 50;
        if self.connected {
            let inset = if c.avatar(tx, 106, 78, self.covers.profile()) {
                96
            } else {
                0
            };
            c.text(
                Rect(tx + inset, 112, tw - inset, 36),
                if self.profile.is_empty() {
                    "Spotify Connect etkin"
                } else {
                    &self.profile
                },
                23,
                700,
                GREEN,
            );
            c.text(
                Rect(tx + inset, 154, tw - inset, 28),
                if self.solo.enabled() {
                    "Kitaplık bağlı. Oynatmayı Soloist yönetiyor."
                } else {
                    "Müzik, Spotify’daki etkin cihazında çalar."
                },
                16,
                400,
                INK,
            );
            c.text(
                Rect(tx, 197, tw, 28),
                if self.saved {
                    "Hesabın bu bilgisayarda kayıtlı. Bağlantıyı kesersen kayıt silinir."
                } else {
                    "Oturum kaydedilemedi. Sonraki açılışta tekrar giriş yapman gerekebilir."
                },
                15,
                400,
                DIM,
            );
            if self.login {
                c.text(
                    Rect(tx, 238, tw, 26),
                    "Tarayıcıda bu hesapla Spotify izinlerini onayla.",
                    15,
                    500,
                    INK,
                );
                self.button(c, Rect(tx, 278, 145, 40), "İptal et", false, Action::Cancel);
            } else {
                self.button(
                    c,
                    Rect(tx, 270, 177, 40),
                    "İzinleri yenile",
                    true,
                    Action::Send(Command::Renew(None)),
                );
                self.button(
                    c,
                    Rect(tx + 190, 270, 177, 40),
                    "Bağlantıyı kes",
                    false,
                    Action::Send(Command::Logout),
                );
            }
        } else if let Some(registration) = self.access_denied {
            c.text(
                Rect(tx, 110, tw, 38),
                "Kitaplığa erişim reddedildi (403)",
                22,
                700,
                INK,
            );
            c.text(
                Rect(tx, 156, tw, 27),
                if registration {
                    "Spotify bu hesabı uygulama için kayıtlı bulamadı."
                } else {
                    "Spotify bu hesap için erişime izin vermedi."
                },
                15,
                500,
                INK,
            );
            c.text(
                Rect(tx, 192, tw, 25),
                "Uygulama sahibi Spotify Dashboard → User Management",
                15,
                400,
                DIM,
            );
            c.text(
                Rect(tx, 217, tw, 25),
                "bölümünde Spotify hesabının e-posta adresini kontrol etmeli.",
                15,
                400,
                DIM,
            );
            c.text(
                Rect(tx, 254, tw, 25),
                "Erişim verildikten sonra oturumu kapatmadan tekrar dene.",
                15,
                400,
                INK,
            );
            if self.restoring {
                c.text(
                    Rect(tx, 301, tw, 37),
                    "Erişim kontrol ediliyor…",
                    15,
                    600,
                    GREEN,
                );
            } else {
                self.button(
                    c,
                    Rect(tx, 301, 143, 37),
                    "Tekrar dene",
                    true,
                    Action::Send(Command::Restore),
                );
                self.button(
                    c,
                    Rect(tx + 154, 301, 164, 37),
                    "Dashboard’u aç",
                    false,
                    Action::Open("https://developer.spotify.com/dashboard".into()),
                );
                self.button(
                    c,
                    Rect(tx, 354, 166, 37),
                    "Bağlantıyı kes",
                    false,
                    Action::Send(Command::Logout),
                );
            }
        } else if self.restoring || self.retry_at.is_some() {
            c.text(
                Rect(tx, 112, tw, 36),
                if self.profile.is_empty() {
                    "Kayıtlı Spotify hesabı"
                } else {
                    &self.profile
                },
                23,
                700,
                INK,
            );
            c.text(
                Rect(tx, 163, tw, 28),
                if self.restoring {
                    "Oturum açılıyor…"
                } else {
                    "Spotify’a ulaşılamadı. 30 saniye içinde yeniden denenecek."
                },
                15,
                400,
                DIM,
            );
            if !self.restoring {
                self.button(
                    c,
                    Rect(tx, 239, 165, 40),
                    "Yeniden dene",
                    true,
                    Action::Send(Command::Restore),
                );
                self.button(
                    c,
                    Rect(tx + 180, 239, 180, 40),
                    "Bağlantıyı kes",
                    false,
                    Action::Send(Command::Logout),
                );
            }
        } else if self.login {
            c.text(Rect(tx, 114, tw, 39), "Tarayıcıda giriş yap", 24, 700, INK);
            c.text(
                Rect(tx, 163, tw, 28),
                "Spotify izinlerini onayladığında bu pencere otomatik güncellenir.",
                15,
                400,
                DIM,
            );
            self.button(c, Rect(tx, 239, 110, 40), "İptal et", false, Action::Cancel);
        } else if !self.client_setup {
            c.text(
                Rect(tx, 118, tw, 40),
                "Spotify hesabınla giriş yap",
                25,
                700,
                INK,
            );
            c.text(
                Rect(tx, 173, tw, 26),
                "Spotify’ın resmi giriş sayfası tarayıcıda açılır.",
                16,
                400,
                INK,
            );
            c.text(
                Rect(tx, 201, tw, 26),
                "E-posta adresini ve şifreni yalnızca Spotify’a gir.",
                15,
                400,
                DIM,
            );
            self.button(
                c,
                Rect(tx, 255, 235, 48),
                "Spotify ile giriş yap",
                true,
                Action::Submit,
            );
            self.button(
                c,
                Rect(tx, 360, 190, 38),
                "Bağlantı ayarları",
                false,
                Action::ClientSetup,
            );
        } else {
            c.text(Rect(tx, 106, tw, 36), "Bağlantı ayarları", 23, 700, INK);
            c.text(
                Rect(tx, 150, tw, 24),
                "Kendi Spotify uygulamanı kullanmak için Client ID gir.",
                15,
                400,
                DIM,
            );
            c.text(Rect(tx, 190, tw, 23), "Spotify Client ID", 14, 600, INK);
            c.round(Rect(tx, 221, w - X - 220, 45), 9, INPUT);
            self.button(
                c,
                Rect(w - 181, 221, 122, 45),
                "Bağlan",
                true,
                Action::Submit,
            );
            c.text(
                Rect(tx, 284, tw, 26),
                "Spotify Dashboard’da Redirect URI olarak bu adresi ekle",
                15,
                400,
                DIM,
            );
            c.text(Rect(tx, 312, tw, 27), auth::REDIRECT, 17, 600, GREEN);
            self.button(
                c,
                Rect(tx, 369, 194, 39),
                "Dashboard’u aç",
                false,
                Action::Open("https://developer.spotify.com/dashboard".into()),
            );
            self.button(
                c,
                Rect(tx + 211, 369, 145, 39),
                "Geri dön",
                false,
                Action::ClientSetup,
            );
        }
        c.text(
            Rect(X, 448, inner, 26),
            if self.solo.enabled() {
                "Soloist bağlantısı ayrı yönetilir."
            } else {
                "Yerel modda Windows’taki Spotify uygulamasını giriş yapmadan kontrol edebilirsin."
            },
            14,
            400,
            DIM,
        );
    }

    fn library(&mut self, c: &mut Canvas, w: i32, h: i32) {
        let width = w - X - 32;
        let search = matches!(self.view, View::Search(..));
        let mut top = 92;
        if search {
            if let View::Search(_, selected) = self.view {
                if self.connected {
                    let mut left = X;
                    for (k, name, span) in [
                        (Kind::All, "Tümü", 62),
                        (Kind::Track, "Şarkılar", 80),
                        (Kind::Artist, "Sanatçılar", 99),
                        (Kind::Album, "Albümler", 92),
                        (Kind::Playlist, "Çalma listeleri", 132),
                    ] {
                        self.button(
                            c,
                            Rect(left, 90, span, 33),
                            name,
                            k == selected,
                            Action::Filter(k),
                        );
                        left += span + 7;
                    }
                    top = 136;
                }
            }
            if !self.connected || matches!(&self.view,View::Search(q,_) if q.is_empty()) {
                c.text(
                    Rect(X, top, width, 30),
                    if self.solo.enabled() {
                        if self.connected {
                            "Şarkı ara veya bir Spotify bağlantısı yapıştırıp Enter’a bas."
                        } else {
                            "Parça, albüm veya liste bağlantısını yapıştırıp Enter’a bas."
                        }
                    } else if self.connected {
                        "Şarkı, sanatçı, albüm veya çalma listesi ara."
                    } else {
                        "Yerel modda arama sonuçları Spotify uygulamasında açılır."
                    },
                    16,
                    400,
                    DIM,
                );
                if self.connected {
                    return;
                }
                top += 51;
            }
        }
        if !self.connected {
            c.round(Rect(X, top, width, 174), 15, PANEL);
            c.text(
                Rect(X + 22, top + 17, width - 40, 35),
                "Spotify kitaplığını bağla",
                22,
                700,
                INK,
            );
            c.text(
                Rect(X + 22, top + 56, width - 40, 30),
                "Uygulama içinde arama yapmak ve listelerini görmek için hesabını bağla.",
                15,
                400,
                DIM,
            );
            self.button(
                c,
                Rect(X + 22, top + 109, 160, 40),
                "Hesabı bağla",
                true,
                Action::Go(View::Account),
            );
            if !search && !self.solo.enabled() {
                let uri = if self.view == View::Liked {
                    "spotify:collection:tracks"
                } else {
                    "spotify:collection:playlists"
                };
                self.button(
                    c,
                    Rect(X + 196, top + 109, 148, 40),
                    "Spotify’da aç",
                    false,
                    Action::Open(uri.into()),
                );
            }
            return;
        }
        if let View::Playlist(list) = &self.view {
            if !self.covers.images.contains_key(&list.art) {
                self.track_covers.load(std::slice::from_ref(list), false);
            }
            self.playlist_header(c, width, &list.clone());
            top = 192;
        }
        if let View::Album(item) | View::Artist(item) = self.view.clone() {
            let album = matches!(self.view, View::Album(_));
            self.track_covers.load(std::slice::from_ref(&item), false);
            c.sleeve(X, 80, 86, self.track_covers.images.get(&item.art));
            c.text(
                Rect(X + 104, 88, width - 224, 37),
                &item.title,
                25,
                700,
                INK,
            );
            c.text(
                Rect(X + 104, 128, width - 224, 26),
                if album {
                    &item.artist
                } else {
                    "Albümler ve single’lar"
                },
                15,
                500,
                DIM,
            );
            if album {
                self.button(
                    c,
                    Rect(X + width - 112, 103, 112, 40),
                    "▶  Çal",
                    true,
                    Action::Send(Command::Play(item.uri)),
                );
            } else {
                // Shuffle stays as it is: on for random songs, off to start
                // with the most popular ones.
                self.button(
                    c,
                    Rect(X + width - 112, 103, 112, 40),
                    "▶  Çal",
                    true,
                    Action::Send(Command::PlayInList(item.uri, String::new())),
                );
            }
            top = 182;
        }
        if self.loading && self.items.is_empty() {
            c.text(Rect(X, top, width, 40), "Yükleniyor…", 16, 400, DIM);
            return;
        }
        if self.items.is_empty() {
            c.text(
                Rect(X, top, width, 40),
                "Gösterilecek sonuç yok.",
                16,
                400,
                DIM,
            );
        }
        if self.view == View::Lists && self.grid {
            self.playlist_grid(c, w, h, top);
        } else {
            self.rows(c, w, h, top, false);
        }
        if self.loading {
            c.center(Rect(X, h - 128, width, 28), "Yükleniyor…", 14, 500, DIM);
        }
    }
    fn scrollbar(&mut self, c: &Canvas, w: i32, y: i32, height: i32, count: usize) {
        let end = (count as f32 - self.capacity).max(0.);
        self.scroll.clamp(end);
        if end > 0. {
            let handle = ((height as f32 * self.capacity) as i32 / count as i32).max(16);
            let pos = ((height - handle) as f32 * self.scroll.at / end) as i32;
            c.round(Rect(w - 20, y, 4, height), 2, PANEL);
            c.round(Rect(w - 20, y + pos, 4, handle), 2, DIM);
        }
    }
    fn playlist_cover(&self, c: &mut Canvas, item: &Item, x: i32, y: i32, size: i32) {
        if !c.artwork(
            x,
            y,
            size,
            self.covers
                .images
                .get(&item.art)
                .or_else(|| self.track_covers.images.get(&item.art)),
        ) {
            let r = Rect(x, y, size, size);
            c.round(r, 6, ACTIVE);
            c.icon(r, "\u{e8fd}", size / 2, GREEN);
        }
    }
    fn playlist_play(&mut self, c: &mut Canvas, item: &Item, x: i32, y: i32, radius: i32) {
        let uri = format!("spotify:playlist:{}", item.uri);
        let r = Rect(x - radius, y - radius, radius * 2, radius * 2);
        let hot = self.target(r, Action::Send(Command::Play(uri)));
        c.circle(x, y, radius + 2, NAV);
        c.circle(x, y, radius, if hot { 0xe1ffad } else { GREEN });
        c.icon(
            Rect(x - radius + 1, y - radius, radius * 2, radius * 2),
            "\u{e768}",
            radius,
            ON_ACCENT,
        );
    }
    fn playlist_header(&mut self, c: &mut Canvas, width: i32, list: &Item) {
        let right = X + width;
        self.playlist_cover(c, list, X, 78, 96);
        c.text(
            Rect(X + 114, 76, width - 238, 40),
            &list.title,
            28,
            700,
            INK,
        );
        c.text(
            Rect(X + 114, 115, width - 238, 26),
            &list.artist,
            16,
            400,
            DIM,
        );
        for (x, icon, action) in [
            (114, "\u{e70f}", Action::Edit(Some(list.uri.clone()))),
            (158, "\u{e74d}", Action::Delete(list.clone())),
        ] {
            let r = Rect(X + x, 144, 38, 34);
            let hot = self.target(r, action);
            c.round(r, 10, if hot { HOVER } else { PANEL });
            c.icon(r, icon, 16, if x == 158 { 0xff8585 } else { INK });
        }
        self.button(
            c,
            Rect(X + 202, 145, 130, 32),
            "Spotify’da aç",
            false,
            Action::Open(format!("https://open.spotify.com/playlist/{}", list.uri)),
        );
        self.playlist_play(c, list, right - 84, 126, 24);
        let uri = format!("spotify:playlist:{}", list.uri);
        let active = self
            .player
            .as_ref()
            .is_some_and(|p| p.context == uri && p.shuffle);
        let r = Rect(right - 48, 102, 48, 48);
        let hot = self.target(r, Action::ShufflePlaylist(uri));
        c.circle(
            right - 24,
            126,
            24,
            if hot {
                HOVER
            } else if active {
                ACTIVE
            } else {
                PANEL
            },
        );
        c.icon(r, "\u{e8b1}", 23, if active { GREEN } else { INK });
        if active {
            c.circle(right - 24, 143, 2, GREEN);
        }
        c.fill(Rect(X, 184, width, 1), LINE);
    }
    fn playlist_grid(&mut self, c: &mut Canvas, w: i32, h: i32, y: i32) {
        let width = w - X - 32;
        let height = h - 128 - y;
        let cols = ((width + 12) / 140).max(1);
        if self.columns != cols as usize {
            let first = self.scroll.at * self.columns as f32 / cols as f32;
            self.scroll.set(first as usize);
            self.columns = cols as usize;
        }
        let pitch = (width + 12) / cols;
        let stride = (height / (height / 168).max(1)).min(pitch + 38);
        self.capacity = height as f32 / stride as f32;
        let side = (pitch - 32).min(stride - 70).max(1);
        self.scrollbar(c, w, y, height, self.items.len().div_ceil(self.columns));
        let (first, part) = self.scroll.first();
        let start = (first * self.columns).min(self.items.len());
        let shown = (self.capacity.ceil() as usize + 1) * self.columns;
        self.begin_scroll(c, Rect(X, y, width, height), part, stride);
        for i in 0..shown.min(self.items.len() - start) {
            let item = self.items[start + i].clone();
            let left = X + i as i32 % cols * pitch;
            let top = y + i as i32 / cols * stride;
            let card = Rect(left, top, pitch - 12, stride - 10);
            let hot = self.target(card, Action::Item(item.clone()));
            c.round(card, 10, if hot { HOVER } else { PANEL });
            let cover_x = left + (card.2 - side) / 2;
            self.playlist_cover(c, &item, cover_x, top + 9, side);
            self.playlist_play(c, &item, cover_x + side - 20, top + 9 + side - 20, 15);
            c.text(
                Rect(left + 10, top + side + 12, card.2 - 20, 22),
                &item.title,
                15,
                600,
                INK,
            );
            c.text(
                Rect(left + 10, top + side + 34, card.2 - 20, 20),
                &item.artist,
                13,
                400,
                DIM,
            );
        }
        self.end_scroll(c);
    }
    pub(super) fn rows(&mut self, c: &mut Canvas, w: i32, h: i32, y: i32, history: bool) {
        let height = h - if history { 112 } else { 128 } - y;
        self.capacity = height as f32 / 56.;
        self.scrollbar(
            c,
            w,
            y,
            height,
            if history {
                self.history.len().saturating_sub(1)
            } else {
                self.items.len() + self.similar_rows()
            },
        );
        let width = w - X - 32;
        let data = if history {
            &self.history[1..]
        } else {
            &self.items[..]
        };
        let count = data.len();
        let (first, part) = self.scroll.first();
        let shown = self.capacity.ceil() as usize + 1;
        // Covers of the next screen are requested before it scrolls in.
        let mut rows = data
            .iter()
            .skip(first)
            .take(shown * 2)
            .cloned()
            .collect::<Vec<_>>();
        let tracks = self.view != View::Lists;
        if tracks {
            if !history && first + shown * 2 > self.items.len() {
                rows.extend_from_slice(self.similar_items());
            }
            self.track_covers.trim(&rows);
            self.track_covers.load(&rows, false);
        }
        rows.truncate(shown.min(count.saturating_sub(first)));
        self.begin_scroll(c, Rect(X, y, width, height), part, 56);
        for (i, item) in rows.into_iter().enumerate() {
            let yy = y + i as i32 * 56;
            let r = Rect(X, yy, width, 54);
            let hot = !item.unavailable && self.target(r, Action::Item(item.clone()));
            if hot {
                c.round(r, 9, HOVER)
            }
            let current = self.player.as_ref().is_some_and(|p| {
                if item.uri.is_empty() {
                    p.item == item
                } else {
                    p.item.uri == item.uri
                }
            });
            if self.view == View::Lists
                || (matches!(self.view, View::Search(..)) && api::valid_id(&item.uri))
            {
                self.playlist_cover(c, &item, X + 4, yy + 5, 44);
                self.playlist_play(c, &item, X + 41, yy + 40, 11);
                c.text(
                    Rect(X + 62, yy + 3, width - 112, 24),
                    &item.title,
                    16,
                    600,
                    INK,
                );
                c.text(
                    Rect(X + 62, yy + 27, width - 112, 22),
                    &format!("Çalma listesi · {}", item.artist),
                    14,
                    400,
                    DIM,
                );
                c.icon(
                    Rect(w - 78, yy, 46, 54),
                    "\u{e76c}",
                    14,
                    if hot { GREEN } else { DIM },
                );
                continue;
            }
            if item.uri.starts_with("spotify:artist:") || item.uri.starts_with("spotify:album:") {
                let album = item.uri.starts_with("spotify:album:");
                c.sleeve(X + 4, yy + 4, 46, self.track_covers.images.get(&item.art));
                c.text(
                    Rect(X + 64, yy + 3, width - 130, 25),
                    &item.title,
                    16,
                    650,
                    INK,
                );
                let detail = if album {
                    format!("Albüm · {}  {}", item.artist, item.album)
                } else {
                    "Sanatçı".to_owned()
                };
                c.text(
                    Rect(X + 64, yy + 28, width - 130, 22),
                    &detail,
                    14,
                    400,
                    DIM,
                );
                c.icon(
                    Rect(w - 78, yy, 46, 54),
                    "\u{e76c}",
                    15,
                    if hot { GREEN } else { DIM },
                );
                continue;
            }
            let faded = mix(c.theme.color(DIM), c.theme.color(BG), 48);
            let quiet = if item.unavailable { faded } else { DIM };
            if hot || (current && !item.unavailable) {
                c.icon(Rect(X, yy, 43, 54), "\u{e768}", 15, GREEN);
            } else {
                c.center(
                    Rect(X, yy, 43, 54),
                    &format!("{:02}", first + i + 1),
                    14,
                    400,
                    quiet,
                );
            }
            let extra = if tracks {
                let r = Rect(X + 46, yy + 6, 42, 42);
                if !c.artwork(r.0, r.1, r.2, self.track_covers.images.get(&item.art)) {
                    c.round(r, 5, PANEL);
                    c.icon(
                        r,
                        "\u{e8d6}",
                        18,
                        if item.unavailable { faded } else { DIM },
                    );
                } else if item.unavailable {
                    c.veil(r, BG, 70);
                }
                49
            } else {
                0
            };
            c.text(
                Rect(X + 50 + extra, yy + 3, width / 2 - 18 - extra, 24),
                &item.title,
                16,
                600,
                if item.unavailable {
                    faded
                } else if current {
                    GREEN
                } else {
                    INK
                },
            );
            c.text(
                Rect(X + 50 + extra, yy + 27, width / 2 - 18 - extra, 22),
                &item.artist,
                14,
                400,
                quiet,
            );
            let track = item.uri.starts_with("spotify:track:");
            let can_queue = track && !item.unavailable;
            let remove = match &self.view {
                View::Playlist(list) if !history && track => Some(list.uri.clone()),
                _ => None,
            };
            let duration_x = if remove.is_some() { w - 209 } else { w - 98 };
            if item.unavailable {
                let badge = Rect(X + width / 2 + 48, yy + 15, 112, 24);
                c.round(badge, 12, PANEL);
                c.center(badge, "Kullanılamıyor", 12, 600, DIM);
                if let Some(playlist) = remove {
                    self.remove_button(c, Rect(w - 80, yy + 8, 38, 38), playlist, &item.uri);
                }
                continue;
            }
            c.text(
                Rect(
                    X + width / 2 + 52,
                    yy,
                    width / 2
                        - if remove.is_some() {
                            235
                        } else if can_queue {
                            180
                        } else {
                            133
                        },
                    54,
                ),
                &item.album,
                14,
                400,
                DIM,
            );
            if can_queue {
                self.enqueue_button(c, Rect(w - 142, yy + 8, 38, 38), &item);
            }
            if let Some(playlist) = remove {
                self.remove_button(c, Rect(w - 80, yy + 8, 38, 38), playlist, &item.uri);
            }
            if item.duration > 0 {
                c.center(
                    Rect(duration_x, yy, 60, 54),
                    &clock(item.duration),
                    14,
                    400,
                    DIM,
                );
            } else {
                c.icon(Rect(duration_x, yy, 60, 54), "\u{e76c}", 14, DIM);
            }
        }
        if !history {
            let after = y + (count as i32 - first as i32) * 56;
            self.similar_section(c, w, after, Rect(X, y, width, height));
        }
        self.end_scroll(c);
    }
    fn remove_button(&mut self, c: &mut Canvas, r: Rect, playlist: String, uri: &str) {
        let pending = self
            .removing
            .as_ref()
            .is_some_and(|(id, song)| *id == playlist && song == uri);
        let hover = self.target(
            r,
            Action::Send(Command::RemoveTrack {
                playlist,
                uri: uri.into(),
            }),
        );
        if hover {
            c.round(r, 9, 0x49262c);
        }
        c.icon(
            r,
            if pending { "\u{e712}" } else { "\u{e74d}" },
            16,
            if hover { 0xff9095 } else { DIM },
        );
    }
    pub(super) fn enqueue_button(&mut self, c: &mut Canvas, r: Rect, item: &Item) {
        let hot = self.target(r, Action::Send(Command::Enqueue(item.uri.clone())));
        if hot {
            c.round(r, 9, HOVER);
        }
        let (x, y) = (r.0 + r.2 / 2, r.1 + r.3 / 2);
        let color = if hot { GREEN } else { DIM };
        for (dy, len) in [(-7, 17), (-1, 10), (5, 8)] {
            c.round(Rect(x - 10, y + dy, len, 2), 1, color);
        }
        c.round(Rect(x + 2, y + 4, 10, 2), 1, color);
        c.round(Rect(x + 6, y, 2, 10), 1, color);
    }
    fn queue_panel(&mut self, c: &mut Canvas, w: i32, h: i32) {
        let r = queue::panel_rect(w, h);
        let Rect(x, y, width, height) = r;
        self.target(r, Action::QueuePanel);
        c.round(r, 15, LINE);
        c.round(Rect(x + 1, y + 1, width - 2, height - 2), 14, PANEL);
        c.text(
            Rect(x + 18, y + 8, width - 135, 36),
            self.jam.heading().as_deref().unwrap_or("Sıradaki şarkılar"),
            18,
            700,
            INK,
        );
        let close = Rect(x + width - 45, y + 8, 34, 34);
        let hot = self.target(close, Action::ToggleQueue);
        c.icon(close, "\u{e711}", 14, if hot { GREEN } else { DIM });
        if jam::available() {
            self.button(
                c,
                Rect(x + width - 107, y + 10, 56, 30),
                "Jam",
                self.jam.active(),
                Action::Jam,
            );
        }
        c.fill(Rect(x + 15, y + 51, width - 30, 1), LINE);
        if self.queue.items.is_empty() {
            c.center(
                Rect(x + 6, y + 56, width - 12, height - 64),
                if self.offline.active() {
                    "Klasörün sonundasın."
                } else if self.queue_available() {
                    self.queue.status()
                } else {
                    "Spotify hesabını bağla."
                },
                15,
                500,
                DIM,
            );
            return;
        }
        let area = Rect(x + 1, y + 55, width - 2, height - 62);
        let capacity = area.3 as f32 / 50.;
        let count = self.queue.items.len();
        let end = (count as f32 - capacity).max(0.);
        self.queue.end = end;
        self.queue.scroll.clamp(end);
        let (first, part) = self.queue.scroll.first();
        self.begin_scroll(c, area, part, 50);
        let last = count.min(first + capacity.ceil() as usize + 1);
        let visible = &self.queue.items[first..last];
        self.track_covers.load(visible, false);
        for (i, item) in visible.iter().enumerate() {
            let n = i + first;
            let top = y + 57 + 50 * i as i32;
            let color = if n == 0 { GREEN } else { INK };
            c.center(
                Rect(x + 6, top, 31, 48),
                &(n + 1).to_string(),
                13,
                600,
                color,
            );
            c.sleeve(x + 40, top + 5, 38, self.track_covers.images.get(&item.art));
            c.text(
                Rect(x + 89, top + 2, width - 111, 23),
                &item.title,
                15,
                600,
                color,
            );
            c.text(
                Rect(x + 89, top + 24, width - 111, 21),
                &item.artist,
                13,
                400,
                DIM,
            );
        }
        self.end_scroll(c);
        if end > 0. {
            let rail = height - 72;
            let len = ((rail as f32 * capacity) as i32 / count as i32).max(18);
            let pos = ((rail - len) as f32 * self.queue.scroll.at / end) as i32;
            c.round(Rect(x + width - 9, y + 59 + pos, 3, len), 1, DIM);
        }
    }
    /// The part of the bottom bar that the progress drawing uses.
    pub(super) fn progress_rect(&self, w: i32, h: i32) -> Rect {
        let span = progress_span(w);
        Rect(w / 2 - span / 2 - 2, h - 98 + 57, span + 4, 41)
    }
    fn controls(&mut self, c: &mut Canvas, w: i32, h: i32) {
        let y = h - 98;
        let p = self.player.clone().unwrap_or_default();
        let active = self.player.is_some();
        c.fill(Rect(0, y, w, h - y), NAV);
        c.fill(Rect(0, y, w, 1), LINE);
        radio::trim(c, self.theme.2, w, y, p.progress(self.updated));
        c.sleeve(20, y + 21, 54, p.cover.as_ref());
        let cx = w / 2;
        let nw = cx - 266;
        self.target(Rect(14, y + 15, 68, 68), Action::Go(View::Home));
        let title = Rect(88, y + 23, nw, 23);
        let hot = active && self.target(title, Action::SongLink(None));
        c.text(
            title,
            if active { &p.item.title } else { "Spotirust" },
            16,
            600,
            if hot { GREEN } else { INK },
        );
        if active {
            let mut x = 88;
            let end = x + nw;
            for i in 0..p.item.artists.len().max(1) {
                let name = p
                    .item
                    .artists
                    .get(i)
                    .map_or(&p.item.artist, |(_, name)| name);
                if name.is_empty() || end - x < 14 {
                    break;
                }
                let width = (c.text_width(name, 14, 400) + 1).min(end - x);
                let link = Rect(x, y + 48, width, 22);
                let hover = self.target(link, Action::SongLink(Some(i)));
                c.text(link, name, 14, 400, if hover { GREEN } else { DIM });
                x += width;
                if i + 1 < p.item.artists.len() && end - x >= 22 {
                    c.text(Rect(x, y + 48, 8, 22), ",", 14, 400, DIM);
                    x += 8;
                } else {
                    break;
                }
            }
        } else {
            c.text(
                Rect(88, y + 48, nw, 22),
                if self.solo.enabled() {
                    self.solo.mode.label()
                } else {
                    "Spotify bekleniyor"
                },
                14,
                400,
                DIM,
            );
        }
        let cy = y + 34;
        let words = Rect(cx - 169, cy - 20, 40, 40);
        let hover = self.target(words, Action::Lyrics);
        let open = self.view == View::Lyrics;
        if hover {
            c.circle(cx - 149, cy, 19, HOVER);
        }
        let color = if open {
            GREEN
        } else if hover {
            INK
        } else {
            DIM
        };
        c.icon(words, "\u{e720}", 18, color);
        if open {
            c.circle(cx - 149, cy + 16, 2, GREEN);
        }
        let qr = Rect(cx + 178, cy - 16, 72, 32);
        let hover = self.target(qr, Action::ToggleQueue);
        c.round(
            qr,
            16,
            if self.queue.open {
                ACTIVE
            } else if hover {
                HOVER
            } else {
                PANEL
            },
        );
        let color = if self.queue.open { GREEN } else { INK };
        c.icon(Rect(qr.0 + 7, qr.1, 21, 32), "\u{e8fd}", 14, color);
        c.text(Rect(qr.0 + 31, qr.1, 39, 32), "Sıra", 13, 600, color);
        let add = Rect(cx + 134, cy - 20, 40, 40);
        let hot = self.target(add, Action::AddTrack);
        let added = self.added();
        if hot {
            c.circle(cx + 154, cy, 19, HOVER);
        }
        c.icon(
            add,
            if self.adding {
                "\u{e712}"
            } else if added {
                "\u{e73e}"
            } else {
                "\u{e710}"
            },
            19,
            if added || hot { GREEN } else { INK },
        );
        for (dx, icon, on, cmd) in [
            (-108, "\u{e8b1}", p.shuffle, Command::Shuffle(!p.shuffle)),
            (
                108,
                if p.repeat == Repeat::Track {
                    "\u{e8ed}"
                } else {
                    "\u{e8ee}"
                },
                p.repeat != Repeat::Off,
                Command::Repeat(p.repeat.next()),
            ),
        ] {
            let r = Rect(cx + dx - 21, cy - 21, 42, 42);
            let hot = self.target(r, Action::Send(cmd));
            if hot {
                c.circle(cx + dx, cy, 19, HOVER);
            }
            c.icon(
                r,
                icon,
                19,
                if on {
                    GREEN
                } else if hot {
                    INK
                } else {
                    DIM
                },
            );
            if on {
                c.circle(cx + dx, cy + 16, 2, GREEN);
            }
        }
        for (delta, icon, cmd) in [
            (-54, "\u{e892}", Command::Previous),
            (0, "", Command::Toggle),
            (54, "\u{e893}", Command::Next),
        ] {
            let r = Rect(cx + delta - 21, cy - 21, 42, 42);
            if self.theme.2 == MiniTheme::Winamp && delta != 0 {
                radio::key(c, r, false);
            }
            let hot = self.target(
                r,
                if !active && !self.connected && !self.solo.enabled() {
                    open_spotify()
                } else {
                    Action::Send(cmd)
                },
            );
            if delta == 0 {
                c.circle(cx, cy, if hot { 23 } else { 21 }, GREEN);
                c.transport_symbol(cx, cy, p.playing, ON_ACCENT);
                continue;
            } else if hot {
                c.circle(cx + delta, cy, 19, HOVER)
            }
            c.icon(r, icon, 18, INK);
        }
        let pos = self.seek.preview(&p, p.progress(self.updated));
        let duration = p.item.duration;
        let span = progress_span(w);
        let start = cx - span / 2;
        let py = y + 74;
        let mut played = None;
        if duration != 0 {
            let hot =
                self.target(Rect(start, py - 9, span, 18), Action::Seek) || self.seek.dragging();
            let n = (span as i64 * pos as i64 / duration as i64) as i32;
            played = Some((n.clamp(0, span), hot));
        }
        radio::progress(c, self.theme.2, (start, py, span), played, pos);
        {
            c.center(Rect(start - 54, py - 12, 50, 24), &clock(pos), 13, 400, DIM);
            c.center(
                Rect(start + span + 4, py - 12, 50, 24),
                &clock(duration),
                13,
                400,
                DIM,
            );
            let end = w - 185;
            c.icon(Rect(end, y + 21, 25, 30), "\u{e7f4}", 17, DIM);
            c.text(
                Rect(end + 33, y + 21, 142, 30),
                if active { &p.device } else { "Etkin cihaz yok" },
                14,
                600,
                INK,
            );
            if let Some(volume) = p.volume {
                self.volume_bar(c, Rect(end + 25, y + 53, 133, 24), volume, GREEN, LINE);
            } else {
                let r = Rect(end + 33, y + 50, 145, 24);
                let hot = self.target(
                    r,
                    if self.solo.enabled() {
                        Action::Go(View::Soloist)
                    } else {
                        open_spotify()
                    },
                );
                c.text(
                    r,
                    if self.solo.enabled() {
                        "Soloist"
                    } else {
                        "Spotify’ı aç"
                    },
                    13,
                    400,
                    if hot { GREEN } else { DIM },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats_track_time() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(189999), "3:09");
    }
    #[test]
    fn search_bar_never_covers_other_buttons() {
        let list = Item::default();
        for (view, left) in [
            (View::Discover, 312),
            (View::Lists, 348),
            (View::Account, 284),
            (View::Home, 164),
            (View::Playlist(list), 164),
        ] {
            for w in 874..1500 {
                let r = search_rect(w, &view);
                assert!(r.0 >= X && r.2 >= 220, "{w}");
                assert!(r.0 + r.2 + 8 <= w - left, "{w}");
            }
        }
    }
}
