use super::*;

const TOP: i32 = 77;

enum Row {
    Banner,
    /// Second half of the banner.
    Space,
    Heading(&'static str),
    Artists(Vec<Item>),
    Music(Vec<Item>, bool),
}

fn banner_at(w: i32) -> Rect {
    Rect(X, TOP + 4, w - X - 32, 112)
}
fn greeting() -> &'static str {
    let hour = unsafe {
        let mut now = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut now);
        now.wHour
    };
    match hour {
        5..=10 => "Günaydın",
        11..=17 => "İyi günler",
        18..=22 => "İyi akşamlar",
        _ => "İyi geceler",
    }
}

impl App {
    pub(in crate::ui) fn fetch_artist_profile(&mut self, now: Instant) {
        if !self.connected
            || self.view != View::Discover
            || self.mini
            || self.artist_pending
            || self.login
        {
            return;
        }
        self.artist_retry.retain(|_, t| now < *t);
        let recent = self.recent_artists();
        if self.artist_profiles.len() > 32 {
            self.artist_profiles
                .retain(|(uri, name), _| recent.iter().any(|a| a.uri == *uri && a.title == *name));
        }
        for artist in recent {
            let key = (artist.uri, artist.title);
            if !self.artist_profiles.contains_key(&key) && !self.artist_retry.contains_key(&key) {
                self.artist_pending = self.web.try_send(Command::ArtistInfo(key.0, key.1)).is_ok();
                break;
            }
        }
    }
    fn recent_artists(&self) -> Vec<Item> {
        let mut artists = Vec::<Item>::new();
        for song in &self.history {
            let mut add = |id: &str, name: &str| {
                if name.trim().is_empty()
                    || artists.iter().any(|a| a.title.eq_ignore_ascii_case(name))
                {
                    return;
                }
                let uri = if api::valid_id(id) {
                    format!("spotify:artist:{id}")
                } else {
                    String::new()
                };
                artists.push(Item {
                    title: name.into(),
                    uri,
                    ..Default::default()
                });
            };
            if song.artists.is_empty() {
                add("", &song.artist)
            } else {
                for (id, name) in &song.artists {
                    add(id, name)
                }
            }
            if artists.len() >= 8 {
                break;
            }
        }
        artists.truncate(8);
        artists
    }
    /// Where the moving artwork is, while the home page shows it.
    pub(in crate::ui) fn banner_rect(&self, w: i32) -> Option<Rect> {
        let shown = self.view == View::Discover && !self.mini && self.scroll.at < 1.9;
        let mut r = banner_at(w);
        r.1 -= (self.scroll.at * 60.) as i32;
        // Two spare pixels cover the rounding of a scrolled position.
        r.3 += 2;
        (shown && !self.history.is_empty()).then(|| r.cut(Rect(X, TOP, r.2, r.3)))
    }
    fn banner(&mut self, c: &mut Canvas, r: Rect) {
        let Rect(x, y, w, h) = r;
        let hot = self.target(r, Action::Go(View::Home));
        let p = self.player.clone();
        let pos = p.as_ref().map_or(0, |p| p.progress(self.updated));
        c.gradient(r, 16, tint(c, if hot { 44 } else { 34 }), PANEL);
        radio::emblem(c, self.theme.2, r, pos);
        round_corners(c, r, 16);
        let cover = p.as_ref().and_then(|p| p.cover.as_ref());
        let side = h - 28;
        c.sleeve(x + 14, y + 14, side, cover);
        let left = x + side + 32;
        let width = w * 58 / 100 - side - 32;
        c.text(
            Rect(left, y + 11, width, 20),
            match &p {
                Some(p) if p.playing => "ŞİMDİ ÇALIYOR",
                Some(_) => "DURAKLATILDI",
                None => "SPOTIRUST",
            },
            12,
            700,
            GREEN,
        );
        c.text(
            Rect(left, y + 29, width, 38),
            p.as_ref()
                .map_or_else(|| greeting(), |p| p.item.title.as_str()),
            26,
            700,
            INK,
        );
        c.text(
            Rect(left, y + 66, width, 24),
            p.as_ref()
                .map_or("Bugün ne dinlemek istersin?", |p| p.item.artist.as_str()),
            15,
            500,
            INK,
        );
    }
    pub(super) fn discover(&mut self, c: &mut Canvas, w: i32, h: i32) {
        let width = w - X - 32;
        self.button(
            c,
            Rect(w - 312, 27, 138, 35),
            "Şimdi çalıyor",
            false,
            Action::Go(View::Home),
        );
        let mut artists = self.recent_artists();
        for a in &mut artists {
            if let Some(Some(profile)) = self.artist_profiles.get(&(a.uri.clone(), a.title.clone()))
            {
                a.clone_from(profile);
            }
        }
        if artists.iter().any(|a| !a.art.is_empty()) {
            self.track_covers.load(&artists, false);
        }
        let lists: Vec<Item> = self
            .shelf
            .recent
            .iter()
            .filter_map(|id| self.shelf.lists.iter().find(|v| &v.uri == id).cloned())
            .collect();
        let mut rows = Vec::new();
        if !artists.is_empty() {
            rows.push(Row::Heading("Son dinlediğin sanatçılar"));
            for chunk in artists.chunks(if width < 700 { 3 } else { 4 }) {
                rows.push(Row::Artists(chunk.to_vec()));
            }
        }
        let songs = &self.history[..self.history.len().min(8)];
        for (name, items, playlist) in [
            ("Son dinlediğin şarkılar", songs, false),
            ("Son dinlediğin listeler", lists.as_slice(), true),
        ] {
            if items.is_empty() {
                continue;
            }
            rows.push(Row::Heading(name));
            for pair in items.chunks(2) {
                rows.push(Row::Music(pair.to_vec(), playlist));
            }
        }
        if rows.is_empty() {
            self.home(c, w, h);
            return;
        }
        rows.splice(0..0, [Row::Banner, Row::Space]);
        self.home_rows = rows.len();
        let top = TOP;
        let height = h - 110 - top;
        self.capacity = height as f32 / 60.;
        self.track_covers.load(songs, false);
        self.scrollbar(c, w, top, height, rows.len());
        let (first, part) = self.scroll.first();
        self.begin_scroll(c, Rect(X, top, width, height), part, 60);
        // The banner is two rows high, so the row above may still be visible.
        for (i, row) in rows
            .into_iter()
            .enumerate()
            .skip(first.saturating_sub(1))
            .take(self.capacity.ceil() as usize + 2)
        {
            let y = top + 60 * (i as i32 - first as i32);
            match row {
                Row::Banner => {
                    let Rect(x, _, width, height) = banner_at(w);
                    self.banner(c, Rect(x, y + 4, width, height));
                }
                Row::Space => (),
                Row::Heading(title) => {
                    c.round(Rect(X, y + 22, 4, 20), 2, GREEN);
                    c.text(Rect(X + 14, y + 8, width - 14, 46), title, 20, 700, INK);
                }
                Row::Artists(items) => {
                    let pitch = (width + 10) / if width < 700 { 3 } else { 4 };
                    for (j, artist) in items.into_iter().enumerate() {
                        let x = X + j as i32 * pitch;
                        let r = Rect(x, y, pitch - 10, 52);
                        let action = if self.connected && !artist.uri.is_empty() {
                            Action::Item(artist.clone())
                        } else if self.connected {
                            Action::Go(View::Search(artist.title.clone(), Kind::Artist))
                        } else {
                            Action::Item(artist.clone())
                        };
                        let hot = self.target(r, action);
                        c.round(r, 10, if hot { HOVER } else { PANEL });
                        if !c.avatar(x + 5, y + 5, 42, self.track_covers.images.get(&artist.art)) {
                            c.circle(x + 26, y + 26, 20, ACTIVE);
                            let initial = artist
                                .title
                                .chars()
                                .next()
                                .unwrap_or('♪')
                                .to_uppercase()
                                .to_string();
                            c.center(Rect(x + 6, y + 6, 40, 40), &initial, 19, 700, GREEN);
                        }
                        c.text(Rect(x + 55, y, pitch - 76, 52), &artist.title, 15, 600, INK);
                    }
                }
                Row::Music(items, playlist) => {
                    let pitch = (width + 12) / 2;
                    for (j, item) in items.into_iter().enumerate() {
                        let x = X + j as i32 * pitch;
                        let r = Rect(x, y, pitch - 12, 53);
                        let action = if playlist {
                            if self.connected {
                                Action::Go(View::Playlist(item.clone()))
                            } else {
                                Action::Send(Command::Play(format!(
                                    "spotify:playlist:{}",
                                    item.uri
                                )))
                            }
                        } else {
                            Action::Item(item.clone())
                        };
                        let hot = self.target(r, action);
                        let active = !playlist
                            && self
                                .player
                                .as_ref()
                                .is_some_and(|p| p.item.uri == item.uri && !item.uri.is_empty());
                        c.round(
                            r,
                            9,
                            if hot {
                                HOVER
                            } else if active {
                                ACTIVE
                            } else {
                                PANEL
                            },
                        );
                        if playlist {
                            self.playlist_cover(c, &item, x + 5, y + 5, 43);
                            self.playlist_play(c, &item, x + r.2 - 25, y + 26, 15);
                        } else {
                            c.sleeve(x + 5, y + 5, 43, self.track_covers.images.get(&item.art));
                            if item.uri.starts_with("spotify:track:") {
                                self.enqueue_button(c, Rect(x + r.2 - 42, y + 8, 37, 37), &item);
                            } else {
                                c.icon(
                                    Rect(x + r.2 - 46, y, 42, 53),
                                    "\u{e768}",
                                    15,
                                    if hot { GREEN } else { DIM },
                                );
                            }
                        }
                        c.text(
                            Rect(x + 60, y + 4, r.2 - 110, 23),
                            &item.title,
                            15,
                            650,
                            if active { GREEN } else { INK },
                        );
                        c.text(
                            Rect(x + 60, y + 26, r.2 - 110, 21),
                            &item.artist,
                            13,
                            400,
                            DIM,
                        );
                    }
                }
            }
        }
        self.end_scroll(c);
    }
}
