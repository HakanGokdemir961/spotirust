use super::*;

enum Row {
    Heading(&'static str),
    Artists(Vec<Item>),
    Music(Vec<Item>, bool),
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
        self.home_rows = rows.len();
        let top = 77;
        let height = h - 110 - top;
        self.capacity = (height / 60).max(1) as usize;
        self.track_covers.load(songs, false);
        self.scrollbar(c, w, top, height, rows.len());
        for (i, row) in rows
            .into_iter()
            .skip(self.scroll)
            .take(self.capacity)
            .enumerate()
        {
            let y = top + 60 * i as i32;
            match row {
                Row::Heading(title) => c.text(Rect(X, y + 8, width, 46), title, 20, 700, INK),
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
                        if !c.artwork(x + 5, y + 5, 42, self.track_covers.images.get(&artist.art)) {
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
    }
}
