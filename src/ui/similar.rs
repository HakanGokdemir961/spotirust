//! Song suggestions under a playlist, found with ordinary Spotify searches:
//! first the genres of its most frequent artists, then those artists.
use super::layout::{clock, X};
use super::*;
use std::collections::{HashMap, HashSet, VecDeque};

const SHOWN: usize = 10;
const SEEDS: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Step {
    /// Reads the genres of one artist.
    Genres(String),
    Genre(String, u32),
    /// Artist id and name.
    Artist(String, String, u32),
}
impl Step {
    pub(super) fn command(&self) -> Command {
        let quoted = |s: &str| s.replace('"', " ");
        match self {
            Self::Genres(id) => Command::Genres(id.clone()),
            Self::Genre(name, offset) => {
                Command::Similar(format!("genre:\"{}\"", quoted(name)), *offset)
            }
            Self::Artist(_, name, offset) => {
                Command::Similar(format!("artist:\"{}\"", quoted(name)), *offset)
            }
        }
    }
}
#[derive(Default)]
pub(super) struct Suggestions {
    pub(super) round: u32,
    pub(super) steps: VecDeque<Step>,
    /// Genres in the order they were read, with the number of artists.
    genres: Vec<(String, usize)>,
    by_genre: Vec<Item>,
    by_artist: Vec<Item>,
    pub(super) searching: bool,
    pub(super) failed: bool,
    /// Genre whose songs are among those shown.
    label: String,
    pub(super) shown: Vec<Item>,
    seen: HashSet<String>,
}
#[derive(Default)]
pub(super) struct Similar {
    lists: HashMap<String, Suggestions>,
    /// Playlist and step of the request on its way.
    asked: Option<(String, Step)>,
    /// Song being added to the open playlist.
    adding: Option<String>,
}
#[cfg(test)]
impl Similar {
    pub(super) fn show(&mut self, list: &str, genre: &str, shown: Vec<Item>) {
        let entry = Suggestions {
            label: genre.into(),
            shown,
            ..Default::default()
        };
        self.lists.insert(list.into(), entry);
    }
}

/// Artists of the playlist, the most frequent first.
pub(super) fn seeds(items: &[Item]) -> Vec<(String, String)> {
    let mut order = Vec::<(&(String, String), usize)>::new();
    let mut place = HashMap::new();
    for artist in items.iter().flat_map(|i| &i.artists) {
        if api::valid_id(&artist.0) && !artist.1.is_empty() {
            let at = *place.entry(&artist.0).or_insert_with(|| {
                order.push((artist, 0));
                order.len() - 1
            });
            order[at].1 += 1;
        }
    }
    order.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    order
        .into_iter()
        .take(SEEDS * 3)
        .map(|(a, _)| a.clone())
        .collect()
}
/// The same song is often released more than once with an addition to its name.
fn same_song(item: &Item) -> (String, String) {
    let title = item.title.split(" - ").next().unwrap_or_default();
    let title = title.split(" (").next().unwrap_or_default();
    let artist = item
        .artists
        .first()
        .map_or(item.artist.as_str(), |(_, name)| name);
    (title.trim().to_lowercase(), artist.to_lowercase())
}
impl Suggestions {
    /// An empty set that still avoids the songs suggested before.
    pub(super) fn fresh(&mut self) -> Self {
        Self {
            seen: std::mem::take(&mut self.seen),
            ..Default::default()
        }
    }
    pub(super) fn answer(&mut self, step: &Step, outcome: Result<Reply>) {
        match outcome {
            Ok(Reply::Genres(names)) => {
                for name in names {
                    match self.genres.iter_mut().find(|(n, _)| *n == name) {
                        Some((_, count)) => *count += 1,
                        None => self.genres.push((name, 1)),
                    }
                }
            }
            Ok(Reply::Page(page)) => self.found(step, page.items),
            _ if matches!(step, Step::Genres(_)) => {}
            _ => {
                self.failed = true;
                self.steps.clear();
            }
        }
    }
    pub(super) fn start(&mut self, artists: &[(String, String)]) {
        self.genres.clear();
        self.by_genre.clear();
        self.by_artist.clear();
        self.failed = false;
        self.searching = true;
        self.steps = self
            .chosen(artists)
            .map(|(id, _)| Step::Genres(id.clone()))
            .collect();
    }
    /// Each round looks at other artists of the list, if there are any.
    fn chosen<'a>(
        &self,
        artists: &'a [(String, String)],
    ) -> impl Iterator<Item = &'a (String, String)> {
        let groups = artists.len().div_ceil(SEEDS).max(1);
        artists
            .iter()
            .skip(self.round as usize % groups * SEEDS)
            .take(SEEDS)
    }
    /// Searches to make once the genres are known.
    pub(super) fn plan(&mut self, artists: &[(String, String)]) {
        self.genres.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let groups = artists.len().div_ceil(SEEDS).max(1) as u32;
        let mut steps: VecDeque<_> = self
            .genres
            .iter()
            .take(2)
            .map(|(name, _)| Step::Genre(name.clone(), self.round * LIMIT))
            .collect();
        steps.extend(
            self.chosen(artists).map(|(id, name)| {
                Step::Artist(id.clone(), name.clone(), self.round / groups * LIMIT)
            }),
        );
        self.steps = steps;
    }
    fn found(&mut self, step: &Step, items: Vec<Item>) {
        match step {
            Step::Artist(id, ..) => self.by_artist.extend(
                items
                    .into_iter()
                    .filter(|i| i.artists.iter().any(|(other, _)| other == id)),
            ),
            _ => self.by_genre.extend(items),
        }
    }
    /// Takes songs of the genre and of the artists in turn.
    pub(super) fn finish(&mut self, list: &[Item]) {
        self.searching = false;
        let mut songs: HashSet<_> = list.iter().map(same_song).collect();
        let uris: HashSet<_> = list.iter().map(|i| i.uri.as_str()).collect();
        // Without a genre there are few artists to choose from.
        let most = if self.by_genre.is_empty() { 4 } else { 2 };
        let mut artists = HashMap::<String, usize>::new();
        let mut groups = [
            std::mem::take(&mut self.by_genre).into_iter(),
            std::mem::take(&mut self.by_artist).into_iter(),
        ];
        let mut picked = Vec::new();
        let mut from_genre = false;
        while picked.len() < SHOWN {
            let before = picked.len();
            for (n, group) in groups.iter_mut().enumerate() {
                let next = group.find(|item| {
                    let song = same_song(item);
                    !item.unavailable
                        && !uris.contains(item.uri.as_str())
                        && !self.seen.contains(&item.uri)
                        && artists.get(&song.1).is_none_or(|n| *n < most)
                        && songs.insert(song)
                });
                if let Some(item) = next.filter(|_| picked.len() < SHOWN) {
                    *artists.entry(same_song(&item).1).or_default() += 1;
                    from_genre |= n == 0;
                    picked.push(item);
                }
            }
            if picked.len() == before {
                break;
            }
        }
        if picked.is_empty() {
            return;
        }
        self.seen.extend(picked.iter().map(|i| i.uri.clone()));
        self.label = match self.genres.first() {
            Some((name, _)) if from_genre => name.clone(),
            _ => String::new(),
        };
        self.shown = picked;
    }
}

impl App {
    /// Playlist whose songs are all loaded, so suggestions can follow them.
    fn similar_list(&self) -> Option<&str> {
        match &self.view {
            View::Playlist(list)
                if self.connected && !self.more && !self.loading && !self.items.is_empty() =>
            {
                Some(&list.uri)
            }
            _ => None,
        }
    }
    fn suggestions(&self) -> Option<&Suggestions> {
        self.similar.lists.get(self.similar_list()?)
    }
    /// Suggested songs of the open playlist.
    pub(super) fn similar_items(&self) -> &[Item] {
        self.suggestions().map_or(&[], |s| &s.shown)
    }
    /// Rows below the songs of the open playlist: a heading and the songs.
    pub(super) fn similar_rows(&self) -> usize {
        self.suggestions().map_or(0, |s| 1 + s.shown.len())
    }
    /// Makes one request at a time, so that playback commands never wait long.
    pub(super) fn fetch_similar(&mut self) -> bool {
        if self.mini || self.login || self.capacity <= 0. || self.similar.asked.is_some() {
            return false;
        }
        let Some(id) = self.similar_list().map(str::to_owned) else {
            return false;
        };
        // Nothing is asked before the end of the list comes into view.
        if self.scroll.to + self.capacity < self.items.len() as f32 {
            return false;
        }
        if !self.similar.lists.contains_key(&id) {
            let artists = seeds(&self.items);
            if artists.is_empty() {
                return false;
            }
            if self.similar.lists.len() >= 20 {
                self.similar.lists.clear();
            }
            let mut new = Suggestions::default();
            new.start(&artists);
            self.similar.lists.insert(id.clone(), new);
        }
        let Some(entry) = self.similar.lists.get_mut(&id).filter(|s| s.searching) else {
            return false;
        };
        let Some(step) = entry.steps.front().cloned() else {
            entry.finish(&self.items);
            return true;
        };
        if self.web.try_send(step.command()).is_ok() {
            entry.steps.pop_front();
            self.similar.asked = Some((id, step));
        }
        true
    }
    /// Stores an answer; a failed search never shows an error message.
    pub(super) fn similar_reply(&mut self, cmd: &Command, outcome: Result<Reply>) {
        let Some((id, step)) = self
            .similar
            .asked
            .take_if(|(_, step)| step.command() == *cmd)
        else {
            return self.follow_reply(cmd, outcome);
        };
        let Some(entry) = self.similar.lists.get_mut(&id) else {
            return;
        };
        entry.answer(&step, outcome);
        if matches!(step, Step::Genres(_)) && entry.steps.is_empty() {
            // The list may have been left meanwhile; its artists come back with it.
            if matches!(&self.view, View::Playlist(list) if list.uri == id) {
                entry.plan(&seeds(&self.items));
            } else {
                self.similar.lists.remove(&id);
            }
        }
    }
    /// Another set of songs for the open playlist.
    pub(super) fn more_similar(&mut self) {
        let Some(id) = self.similar_list().map(str::to_owned) else {
            return;
        };
        let artists = seeds(&self.items);
        if let Some(entry) = self.similar.lists.get_mut(&id).filter(|s| !s.searching) {
            if !entry.failed {
                entry.round += 1;
            }
            entry.start(&artists);
        }
    }
    pub(super) fn add_similar(&mut self, item: Item) {
        let View::Playlist(list) = &self.view else {
            return;
        };
        if self.similar.adding.is_none() {
            let cmd = Command::AddTo(item.uri.clone(), list.clone());
            if self.send(cmd) {
                self.similar.adding = Some(item.uri);
            }
        }
    }
    /// The answer to an addition; an added suggestion becomes the last song.
    /// Returns false when the song was not a suggestion of the open list.
    pub(super) fn similar_added(&mut self, uri: &str, list: &str, added: bool) -> bool {
        self.similar.adding.take_if(|v| v == uri);
        if !added || self.similar_list() != Some(list) {
            return false;
        }
        let Some(entry) = self.similar.lists.get_mut(list) else {
            return false;
        };
        let Some(at) = entry.shown.iter().position(|i| i.uri == uri) else {
            return false;
        };
        self.items.push(entry.shown.remove(at));
        self.playlist_next += 1;
        true
    }
    /// Draws the section; `y` is where the row after the last song starts.
    pub(super) fn similar_section(&mut self, c: &mut Canvas, w: i32, y: i32, area: Rect) {
        let Some(s) = self.suggestions() else {
            return;
        };
        let detail = if s.searching {
            "Öneriler hazırlanıyor…".into()
        } else if s.failed && s.shown.is_empty() {
            "Öneriler alınamadı. Yenilemeyi dene.".into()
        } else if s.shown.is_empty() {
            "Şu an öneri bulunamadı.".into()
        } else if s.label.is_empty() {
            "Bu listedeki sanatçılardan".into()
        } else {
            format!("Bu listenin türünden ({}) ve sanatçılarından", s.label)
        };
        let searching = s.searching;
        let items = s.shown.clone();
        let width = w - X - 32;
        let visible = |yy: i32| yy + 56 > area.1 - 56 && yy < area.1 + area.3 + 56;
        if visible(y) {
            c.fill(Rect(X, y + 1, width, 1), LINE);
            c.text(
                Rect(X, y + 6, width - 60, 26),
                "Önerilen şarkılar",
                18,
                700,
                INK,
            );
            c.text(Rect(X, y + 31, width - 60, 21), &detail, 13, 400, DIM);
            let r = Rect(w - 80, y + 9, 38, 38);
            let hot = !searching && self.target(r, Action::MoreSimilar);
            if hot {
                c.round(r, 9, HOVER);
            }
            c.icon(
                r,
                if searching { "\u{e712}" } else { "\u{e72c}" },
                16,
                if hot { GREEN } else { DIM },
            );
        }
        for (i, item) in items.into_iter().enumerate() {
            let yy = y + (i as i32 + 1) * 56;
            if !visible(yy) {
                continue;
            }
            let r = Rect(X, yy, width, 54);
            let hot = self.target(r, Action::Send(Command::Play(item.uri.clone())));
            if hot {
                c.round(r, 9, HOVER);
                c.icon(Rect(X, yy, 43, 54), "\u{e768}", 15, GREEN);
            }
            let current = self.player.as_ref().is_some_and(|p| p.item.uri == item.uri);
            let cover = Rect(X + 46, yy + 6, 42, 42);
            if !c.artwork(
                cover.0,
                cover.1,
                42,
                self.track_covers.images.get(&item.art),
            ) {
                c.round(cover, 5, PANEL);
                c.icon(cover, "\u{e8d6}", 18, DIM);
            }
            c.text(
                Rect(X + 99, yy + 3, width / 2 - 67, 24),
                &item.title,
                16,
                600,
                if current { GREEN } else { INK },
            );
            c.text(
                Rect(X + 99, yy + 27, width / 2 - 67, 22),
                &item.artist,
                14,
                400,
                DIM,
            );
            c.text(
                Rect(X + width / 2 + 52, yy, width / 2 - 235, 54),
                &item.album,
                14,
                400,
                DIM,
            );
            c.center(
                Rect(w - 209, yy, 60, 54),
                &clock(item.duration),
                14,
                400,
                DIM,
            );
            self.enqueue_button(c, Rect(w - 142, yy + 8, 38, 38), &item);
            let r = Rect(w - 80, yy + 8, 38, 38);
            let adding = self.similar.adding.as_ref() == Some(&item.uri);
            let hot = self.target(r, Action::AddSimilar(item));
            if hot {
                c.round(r, 9, HOVER);
            }
            c.icon(
                r,
                if adding { "\u{e712}" } else { "\u{e710}" },
                16,
                if hot { GREEN } else { DIM },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn song(id: &str, title: &str, artist: &str) -> Item {
        Item {
            uri: format!("spotify:track:{id}"),
            title: title.into(),
            artist: artist.into(),
            artists: vec![(artist.to_lowercase(), artist.into())],
            duration: 200_000,
            ..Default::default()
        }
    }
    #[test]
    fn suggests_new_songs_of_the_genre_and_artists_and_adds_them() {
        let mut app = App::new(null_mut(), null_mut());
        let (tx, rx) = mpsc::sync_channel(8);
        let (answers, inbox) = mpsc::channel();
        app.web = tx;
        app.inbox = inbox;
        app.connected = true;
        app.next_poll = Instant::now() + Duration::from_secs(60);
        app.view = View::Playlist(Item {
            uri: "list".into(),
            ..Default::default()
        });
        app.items = vec![
            song("1", "Bir", "Ada"),
            song("2", "İki", "Mavi"),
            song("3", "Üç", "Mavi"),
        ];
        app.capacity = 5.;
        // An unfinished list has no section yet.
        app.more = true;
        assert!(!app.fetch_similar());
        app.more = false;
        let mut asked = Vec::new();
        let mut run = |app: &mut App| {
            asked.clear();
            for _ in 0..12 {
                app.fetch_similar();
                let Ok(cmd) = rx.try_recv() else { break };
                assert!(rx.try_recv().is_err());
                let reply = match &cmd {
                    Command::Genres(id) => {
                        asked.push(id.clone());
                        Reply::Genres(vec!["anadolu rock".into()])
                    }
                    Command::Similar(q, offset) => {
                        asked.push(format!("{q} {offset}"));
                        let items = if q.starts_with("genre") {
                            vec![
                                song("2", "İki", "Mavi"),
                                song("4", "Bir - Canlı", "Ada"),
                                song("5", "Beş", "Deniz"),
                                song("6", "Altı", "Deniz"),
                                song("7", "Yedi", "Deniz"),
                            ]
                        } else {
                            vec![song("8", "Sekiz", "Mavi"), song("9", "Dokuz", "Başka")]
                        };
                        Reply::Page(Page { items, more: true })
                    }
                    _ => panic!("{cmd:?}"),
                };
                answers.send((true, cmd, Ok(reply), true)).unwrap();
                app.tick();
            }
            asked.clone()
        };
        assert_eq!(
            run(&mut app),
            [
                "mavi",
                "ada",
                "genre:\"anadolu rock\" 0",
                "artist:\"Mavi\" 0",
                "artist:\"Ada\" 0"
            ]
        );
        let titles = |app: &App| {
            app.similar_items()
                .iter()
                .map(|i| i.title.clone())
                .collect::<Vec<_>>()
        };
        // Known songs, other releases of them and a third song by one artist are left out.
        assert_eq!(titles(&app), ["Beş", "Sekiz", "Altı"]);
        assert_eq!(app.similar_rows(), 4);
        assert_eq!(app.suggestions().unwrap().label, "anadolu rock");

        app.act(Action::AddSimilar(app.similar_items()[1].clone()));
        app.act(Action::AddSimilar(app.similar_items()[0].clone()));
        let cmd = rx.try_recv().unwrap();
        assert!(matches!(&cmd, Command::AddTo(uri, l) if uri.ends_with(":8") && l.uri == "list"));
        assert!(rx.try_recv().is_err());
        answers
            .send((true, cmd, Ok(Reply::Added(Some("Liste".into()))), true))
            .unwrap();
        app.tick();
        assert_eq!(titles(&app), ["Beş", "Altı"]);
        assert_eq!(app.items.last().unwrap().title, "Sekiz");
        assert!(rx.try_recv().is_err());

        // The next round goes on and keeps the old songs if nothing new comes.
        app.act(Action::MoreSimilar);
        let asked = run(&mut app);
        assert!(
            asked.contains(&"genre:\"anadolu rock\" 10".into()),
            "{asked:?}"
        );
        assert_eq!(titles(&app), ["Yedi"]);
        app.act(Action::MoreSimilar);
        run(&mut app);
        assert_eq!(titles(&app), ["Yedi"]);
    }
    #[test]
    fn suggestions_survive_missing_genres_and_errors() {
        let artists = [("ada".to_owned(), "Ada \"A\"".to_owned())];
        let mut s = Suggestions::default();
        s.start(&artists);
        assert_eq!(s.steps, [Step::Genres("ada".into())]);
        s.plan(&artists);
        assert_eq!(s.steps.len(), 1);
        assert!(
            matches!(s.steps[0].command(), Command::Similar(q, 0) if q == "artist:\"Ada  A \"")
        );
        let step = s.steps.pop_front().unwrap();
        let songs = (0..6).map(|i| song(&i.to_string(), &format!("Şarkı {i}"), "Ada"));
        s.found(&step, songs.collect());
        s.finish(&[]);
        assert_eq!(s.shown.len(), 4);
        assert!(s.label.is_empty() && !s.searching);

        let mut app = App::new(null_mut(), null_mut());
        app.connected = true;
        app.view = View::Playlist(Item {
            uri: "list".into(),
            ..Default::default()
        });
        app.items = vec![song("1", "Bir", "Ada")];
        app.capacity = 5.;
        let (tx, rx) = mpsc::sync_channel(8);
        app.web = tx;
        for _ in 0..2 {
            assert!(app.fetch_similar());
            let cmd = rx.try_recv().unwrap();
            app.similar_reply(&cmd, Err(fail("429")));
        }
        assert!(app.fetch_similar());
        assert!(app.suggestions().unwrap().failed);
        assert!(app.notice.is_none());
        assert!(!app.fetch_similar() && rx.try_recv().is_err());
    }
}
