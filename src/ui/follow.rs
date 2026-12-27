//! What plays after a list ends in Soloist. Spotify would go on with its own
//! picks, which are often the same ones. Spotirust queues other songs before
//! them, or starts the list again when repeat is on.
//!
//! Spotify keeps queued songs, also after the app is closed or something else
//! is started, and has no command to remove them. So the songs queued here are
//! recorded until they are heard, and skipped if they turn up after the user
//! has started something new.
use super::similar::{seeds, Step, Suggestions};
use super::*;
use std::collections::{HashSet, VecDeque};
use std::{fs, path::PathBuf};

/// Songs kept ready. Only one of them is in Spotify's queue at a time, so no
/// more than one can be left there.
const AHEAD: usize = 3;
const TRIES: u32 = 4;

#[derive(Default)]
pub(super) struct Follow {
    /// Link of the playlist, album or artist that was started.
    context: String,
    played: Vec<Item>,
    found: Suggestions,
    ready: VecDeque<Item>,
    asked: Option<Step>,
    tries: u32,
    /// Songs of the list and the queue still to come, once they are known.
    left: Option<usize>,
    /// Songs that Spotify itself would play next.
    foreign: HashSet<String>,
    mine: HashSet<String>,
    /// The current song is one of Spotify's own picks.
    strayed: bool,
    /// Additions whose answer needs no message.
    silent: usize,
    hold: Option<Instant>,
}
/// Most songs recorded, and for how many seconds.
const KEPT: usize = 10;
const KEPT_FOR: u64 = 7 * 24 * 60 * 60;

struct Waiting {
    uri: String,
    at: u64,
    /// Something else was started after it was queued.
    old: bool,
    /// Queue reads since it was last listed as added to the queue.
    missed: Option<u8>,
}

/// Songs queued from here that have not been heard yet. Only their links and
/// the time of queueing are stored.
#[derive(Default)]
pub(super) struct Leftover {
    songs: Vec<Waiting>,
    /// The song the user has just started is still to come.
    opening: bool,
    /// The last song heard.
    current: String,
}
fn seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |t| t.as_secs())
}
impl Leftover {
    fn path() -> Option<PathBuf> {
        let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
        root.is_absolute()
            .then(|| root.join("Spotirust").join("queued.txt"))
    }
    fn parse(data: &str, now: u64) -> Self {
        let songs = data.lines().filter_map(|line| {
            let (at, uri) = line.split_once(' ')?;
            let at: u64 = at.parse().ok()?;
            let id = uri.strip_prefix("spotify:track:")?;
            (api::valid_id(id) && now.saturating_sub(at) < KEPT_FOR).then(|| Waiting {
                uri: uri.into(),
                at,
                old: false,
                missed: None,
            })
        });
        Self {
            songs: songs.take(KEPT).collect(),
            ..Default::default()
        }
    }
    fn text(&self) -> String {
        self.songs
            .iter()
            .map(|s| format!("{} {}\n", s.at, s.uri))
            .collect()
    }
    pub(super) fn load() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        Self::path()
            .and_then(|p| fs::read_to_string(p).ok())
            .map(|data| Self::parse(&data, seconds()))
            .unwrap_or_default()
    }
    /// A failed write only means that a left song is not skipped later.
    fn save(&self) {
        if cfg!(test) {
            return;
        }
        if let Some(path) = Self::path() {
            let _ = fs::create_dir_all(path.parent().unwrap());
            let _ = fs::write(path, self.text());
        }
    }
    fn add(&mut self, uri: &str) {
        self.songs.retain(|s| s.uri != uri);
        if self.songs.len() >= KEPT {
            self.songs.remove(0);
        }
        self.songs.push(Waiting {
            uri: uri.into(),
            at: seconds(),
            old: false,
            missed: None,
        });
        self.save();
    }
    fn forget(&mut self, uri: &str) {
        let before = self.songs.len();
        self.songs.retain(|s| s.uri != uri);
        if before != self.songs.len() {
            self.save();
        }
    }
    /// The user starts something; `current` is the song heard until now.
    fn start(&mut self, track: &str, current: &str) {
        self.forget(track);
        for song in &mut self.songs {
            song.old = true;
        }
        self.current = current.into();
        self.opening = track != current || track.is_empty();
    }
    fn read(&mut self, queued: &[String]) {
        for song in &mut self.songs {
            song.missed = if queued.contains(&song.uri) {
                Some(0)
            } else {
                song.missed.map(|n| n.saturating_add(1))
            };
        }
    }
    /// An old song that is known to wait in the queue. Soloist may publish the
    /// queue without it shortly before it reports that the song has started.
    fn waits(&self, uri: &str) -> bool {
        self.songs
            .iter()
            .any(|s| s.old && s.uri == uri && s.missed.is_some_and(|n| n <= 2))
    }
    /// The queue still has to be seen.
    fn unseen(&self) -> bool {
        self.songs.iter().any(|s| s.old && s.missed.is_none())
    }
    fn old(&self) -> bool {
        self.songs.iter().any(|s| s.old)
    }
    /// True when the song that has just started is to be skipped.
    fn hear(&mut self, uri: &str, position: u32, may_skip: bool) -> bool {
        if uri == self.current {
            return false;
        }
        self.current = uri.into();
        if std::mem::take(&mut self.opening) {
            // The chosen song itself, also when it is waiting in the queue too.
            return false;
        }
        if self.waits(uri) {
            return may_skip && position < 15000;
        }
        if self.songs.iter().any(|s| !s.old && s.uri == uri) {
            self.forget(uri);
        }
        false
    }
}

fn listed(uri: &str) -> bool {
    ["playlist", "album", "artist"].iter().any(|kind| {
        uri.strip_prefix("spotify:")
            .and_then(|s| s.strip_prefix(kind))
            .and_then(|s| s.strip_prefix(':'))
            .is_some_and(api::valid_id)
    })
}
fn random() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |t| t.subsec_nanos() / 100)
}
impl Follow {
    fn begin(&mut self, context: String) {
        *self = Self {
            context,
            silent: self.silent,
            found: self.found.fresh(),
            ..Default::default()
        };
    }
    fn gave_up(&self) -> bool {
        self.tries >= TRIES
    }
    /// True when the answer belongs to a song that was queued from here.
    pub(super) fn quiet(&mut self) -> bool {
        let quiet = self.silent > 0;
        self.silent = self.silent.saturating_sub(1);
        quiet
    }
    pub(super) fn refused(&mut self) {
        self.hold = Some(Instant::now() + Duration::from_secs(30));
    }
}

impl App {
    fn follows(&self) -> bool {
        self.solo.mode == Mode::Active
            && self.connected
            && !self.login
            && !self.offline.active()
            && !self.jam.guest()
            && !self.follow.context.is_empty()
    }
    fn skips_leftovers(&self) -> bool {
        self.solo.mode == Mode::Active && !self.login && !self.offline.active() && !self.jam.guest()
    }
    /// The queue is read once for every song, also while it is not shown.
    pub(super) fn follow_waits(&self) -> bool {
        let unread = self.follow.left.is_none();
        (self.follows() && unread)
            || (self.skips_leftovers() && self.leftover.old() && (unread || self.leftover.unseen()))
    }
    /// Remembers which list was started here; Soloist may report only songs.
    pub(super) fn follow_command(&mut self, cmd: &Command) {
        let current = self.player.as_ref().map_or("", |p| p.item.uri.as_str());
        match cmd {
            // A song the user adds or chooses is never skipped.
            Command::Enqueue(uri) => self.leftover.forget(uri),
            Command::Play(uri) => self.leftover.start(uri, current),
            Command::PlayInList(_, uri) => self.leftover.start(uri, current),
            _ => {}
        }
        let context = match cmd {
            Command::Play(uri) => uri.clone(),
            Command::PlayInList(id, _) if api::valid_id(id) => format!("spotify:playlist:{id}"),
            Command::PlayInList(uri, _) => uri.clone(),
            _ => return,
        };
        let context = if listed(&context) {
            context
        } else {
            String::new()
        };
        self.follow.begin(context);
    }
    pub(super) fn follow_song(&mut self, p: &Player) {
        if !p.playing {
            return;
        }
        let may_skip = self.skips_leftovers();
        if self.leftover.hear(&p.item.uri, p.position, may_skip)
            && self
                .solo
                .tx
                .try_send(Request::Control(Command::Next))
                .is_ok()
        {
            // Once per record, so this cannot repeat.
            self.leftover.forget(&p.item.uri);
            self.follow.left = None;
            self.follow.strayed = false;
            self.queue.due = None;
            return;
        }
        // Spotify may report its own picks as another list.
        let picked = self.follow.foreign.contains(&p.item.uri);
        if listed(&p.context) && p.context != self.follow.context && !picked {
            self.follow.begin(p.context.clone());
        }
        let f = &mut self.follow;
        let known = f.played.last().is_some_and(|last| last.uri == p.item.uri);
        if known || !p.item.uri.starts_with("spotify:track:") {
            return;
        }
        f.strayed = f.foreign.contains(&p.item.uri) && !f.mine.contains(&p.item.uri);
        f.left = None;
        if f.played.len() >= 300 {
            f.played.remove(0);
        }
        f.played.push(p.item.clone());
        if self.follows() || self.leftover.old() {
            self.queue.due = None;
        }
    }
    /// `own` is the number of songs before Spotify's own picks. Those picks
    /// are not shown while other songs are about to replace them.
    pub(super) fn follow_queue(&mut self, items: &mut Vec<Item>, own: usize, queued: &[String]) {
        let mut own = own.min(items.len());
        self.leftover.read(queued);
        // Songs that will be skipped are neither shown nor counted.
        if self.skips_leftovers() {
            for uri in queued.iter().filter(|uri| self.leftover.waits(uri)) {
                if let Some(at) = items[..own].iter().position(|i| i.uri == *uri) {
                    items.remove(at);
                    own -= 1;
                }
            }
        }
        let position = self.player.as_ref().map_or(0, |p| p.progress(self.updated));
        let f = &mut self.follow;
        // An empty queue at the start of a song may simply not be ready yet.
        f.left = (!items.is_empty() || position >= 5000).then_some(own);
        f.foreign = items[own..].iter().map(|i| i.uri.clone()).collect();
        if self.follows() && !self.follow.gave_up() {
            items.truncate(own);
        }
    }
    pub(super) fn follow_tick(&mut self, now: Instant) -> bool {
        if !self.follows() || self.follow.hold.is_some_and(|at| now < at) {
            return false;
        }
        let Some((repeat, position)) = self
            .player
            .as_ref()
            .filter(|p| p.playing)
            .map(|p| (p.repeat, p.progress(self.updated)))
        else {
            return false;
        };
        match repeat {
            Repeat::Track => return false,
            Repeat::Context => {
                if self.follow.strayed {
                    self.follow.strayed = false;
                    let context = self.follow.context.clone();
                    self.play_context(&context);
                    return true;
                }
                return false;
            }
            Repeat::Off => {}
        }
        let f = &mut self.follow;
        if f.left.is_none_or(|n| n > 2) {
            return false;
        }
        if f.ready.len() < AHEAD && !f.gave_up() && f.asked.is_none() {
            if !f.found.searching {
                let artists = seeds(&f.played);
                if artists.is_empty() {
                    return false;
                }
                f.found.round = match f.tries {
                    0 => random() % 9,
                    1 => f.found.round / 3,
                    _ => TRIES - 1 - f.tries,
                };
                f.found.start(&artists);
            }
            if let Some(step) = f.found.steps.front().cloned() {
                if self.web.try_send(step.command()).is_ok() {
                    f.found.steps.pop_front();
                    f.asked = Some(step);
                }
            } else {
                f.found.finish(&f.played);
                let songs = std::mem::take(&mut f.found.shown);
                f.tries = if songs.is_empty() { f.tries + 1 } else { 0 };
                f.ready.extend(songs);
            }
        }
        // A song that has just started may still get its list a moment later.
        if f.left == Some(0) && !f.ready.is_empty() && (position >= 3000 || f.strayed) {
            let Some(item) = f.ready.pop_front() else {
                return false;
            };
            let request = Request::Control(Command::Enqueue(item.uri.clone()));
            if self.solo.tx.try_send(request).is_err() {
                f.ready.push_front(item);
                return false;
            }
            self.leftover.add(&item.uri);
            f.mine.insert(item.uri);
            f.silent += 1;
            f.left = Some(1);
            f.hold = Some(now + Duration::from_secs(3));
            // Do not cut a song that has been playing for a while.
            if std::mem::take(&mut f.strayed) && position < 15000 {
                let _ = self.solo.tx.try_send(Request::Control(Command::Next));
            }
            self.queue.refresh_after_change();
            return true;
        }
        false
    }
    pub(super) fn follow_reply(&mut self, cmd: &Command, outcome: Result<Reply>) {
        let f = &mut self.follow;
        let Some(step) = f.asked.take_if(|step| step.command() == *cmd) else {
            return;
        };
        f.found.answer(&step, outcome);
        if f.found.failed {
            // Songs found before the failure are still used.
            f.hold = Some(Instant::now() + Duration::from_secs(20));
        } else if matches!(step, Step::Genres(_)) && f.found.steps.is_empty() {
            f.found.plan(&seeds(&f.played));
        }
    }
    /// Starts a playlist, an album or an artist from the beginning.
    pub(super) fn play_context(&mut self, uri: &str) -> bool {
        self.send(if uri.starts_with("spotify:artist:") {
            Command::PlayInList(uri.into(), String::new())
        } else {
            Command::Play(uri.into())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn song(id: &str) -> Item {
        Item {
            title: id.into(),
            uri: format!("spotify:track:{id}"),
            artist: format!("Sanatçı {id}"),
            artists: vec![(format!("artist{id}"), format!("Sanatçı {id}"))],
            duration: 200_000,
            ..Default::default()
        }
    }
    struct Test {
        app: App,
        solo: mpsc::Receiver<Request>,
        web: mpsc::Receiver<Command>,
    }
    fn playing(repeat: Repeat) -> Test {
        let mut app = App::new(null_mut(), null_mut());
        let (tx, solo) = mpsc::sync_channel(16);
        app.solo.tx = tx;
        let (tx, web) = mpsc::sync_channel(8);
        app.web = tx;
        app.connected = true;
        app.solo.mode = Mode::Active;
        let mut t = Test { app, solo, web };
        t.play("last", "spotify:playlist:abc", repeat);
        t
    }
    impl Test {
        fn play(&mut self, id: &str, context: &str, repeat: Repeat) {
            let p = Player {
                item: song(id),
                context: context.into(),
                playing: true,
                position: 10_000,
                repeat,
                ..Default::default()
            };
            self.app.follow_song(&p);
            self.app.updated = Instant::now();
            self.app.player = Some(p);
        }
        fn queue(&mut self, ids: &[&str], own: usize) -> Vec<Item> {
            self.read(ids, own, &[])
        }
        /// `queued` are the songs listed as added to the queue.
        fn read(&mut self, ids: &[&str], own: usize, queued: &[&str]) -> Vec<Item> {
            let mut items: Vec<_> = ids.iter().map(|id| song(id)).collect();
            let queued: Vec<_> = queued.iter().map(|id| song(id).uri).collect();
            self.app.follow_queue(&mut items, own, &queued);
            items
        }
        /// Answers searches until songs are queued; returns their links.
        fn run(&mut self) -> Vec<String> {
            for n in 0..40 {
                self.app.follow_tick(Instant::now());
                while let Ok(cmd) = self.web.try_recv() {
                    let reply = match &cmd {
                        Command::Genres(_) => Reply::Genres(vec!["pop".into()]),
                        Command::Similar(..) => Reply::Page(Page {
                            items: (0..3).map(|i| song(&format!("yeni{n}x{i}"))).collect(),
                            more: true,
                        }),
                        other => panic!("{other:?}"),
                    };
                    self.app.follow_reply(&cmd, Ok(reply));
                }
            }
            self.sent()
        }
        fn sent(&self) -> Vec<String> {
            self.solo
                .try_iter()
                .map(|r| match r {
                    Request::Control(Command::Enqueue(uri)) => uri,
                    Request::Control(Command::Next) => "next".into(),
                    Request::Control(Command::Play(uri)) => format!("play {uri}"),
                    _ => "other".into(),
                })
                .collect()
        }
    }
    #[test]
    fn other_songs_are_queued_when_the_list_ends() {
        let mut t = playing(Repeat::Off);
        assert!(t.app.follow_waits());
        assert_eq!(t.queue(&["a", "b", "c", "auto"], 3).len(), 3);
        assert!(!t.app.follow_waits());
        assert!(t.run().is_empty());
        assert!(t.queue(&["auto", "auto2"], 0).is_empty());
        let sent = t.run();
        assert_eq!(sent.len(), 1);
        assert!(sent[0].contains("yeni"));
        assert!(t.app.follow.quiet());
        assert!(!t.app.follow.quiet());
        // The queued songs are not cut short and nothing is added meanwhile.
        let next = sent[0].strip_prefix("spotify:track:").unwrap().to_owned();
        t.play(&next, "", Repeat::Off);
        t.app.follow.hold = None;
        t.queue(&["x", "y", "auto"], 2);
        assert!(t.run().is_empty());
        // Once it has been heard, the next one follows.
        t.queue(&["auto"], 0);
        assert_eq!(t.run().len(), 1);
    }
    #[test]
    fn a_pick_of_spotify_is_replaced_at_its_start() {
        let mut t = playing(Repeat::Off);
        t.queue(&["auto", "auto2"], 0);
        t.play("auto", "", Repeat::Off);
        t.queue(&["auto2"], 0);
        let sent = t.run();
        assert_eq!(sent.len(), 2);
        assert_eq!(sent.last().unwrap(), "next");
    }
    /// A song queued from here is still waiting when something else is chosen.
    fn left_over() -> Test {
        let mut t = playing(Repeat::Off);
        t.app.leftover.add(&song("kalan").uri);
        t.app
            .follow_command(&Command::Play("spotify:track:secilen".into()));
        t
    }
    #[test]
    fn a_left_song_is_skipped_once_after_something_new() {
        let mut t = left_over();
        // Still the old song: the chosen one is yet to start.
        t.play("last", "", Repeat::Off);
        assert!(t.app.follow_waits());
        let shown = t.read(&["kalan", "elle", "auto"], 2, &["kalan", "elle"]);
        assert_eq!(shown, [song("elle"), song("auto")]);
        t.play("secilen", "", Repeat::Off);
        assert!(t.sent().is_empty());
        // Soloist may publish the queue before it reports the new song.
        t.read(&["elle", "auto"], 1, &["elle"]);
        t.play("kalan", "", Repeat::Off);
        assert_eq!(t.sent(), ["next"]);
        t.play("kalan", "", Repeat::Off);
        t.play("elle", "", Repeat::Off);
        t.play("kalan", "", Repeat::Off);
        assert!(t.sent().is_empty());
        assert!(t.app.leftover.songs.is_empty());
    }
    #[test]
    fn songs_the_user_chose_or_added_are_not_skipped() {
        // Added by hand as well.
        let mut t = left_over();
        t.app
            .follow_command(&Command::Enqueue(song("kalan").uri.clone()));
        let shown = t.read(&["kalan"], 1, &["kalan"]);
        assert_eq!(shown.len(), 1);
        t.play("secilen", "", Repeat::Off);
        t.play("kalan", "", Repeat::Off);
        assert!(t.sent().is_empty());
        // The chosen list may start with the same song.
        let mut t = left_over();
        t.read(&["kalan"], 1, &["kalan"]);
        t.play("kalan", "", Repeat::Off);
        assert!(t.sent().is_empty());
        // In the new list only, not added to the queue.
        let mut t = left_over();
        t.read(&["kalan"], 1, &[]);
        t.play("secilen", "", Repeat::Off);
        t.play("kalan", "", Repeat::Off);
        assert!(t.sent().is_empty());
        // Nothing new was started.
        let mut t = playing(Repeat::Off);
        t.app.leftover.add(&song("kalan").uri);
        assert_eq!(t.read(&["kalan"], 1, &["kalan"]).len(), 1);
        t.play("kalan", "", Repeat::Off);
        assert!(t.sent().is_empty() && t.app.leftover.songs.is_empty());
        // Another device is the active one.
        let mut t = left_over();
        t.app.solo.mode = Mode::Ready;
        assert_eq!(t.read(&["kalan"], 1, &["kalan"]).len(), 1);
        t.play("secilen", "", Repeat::Off);
        t.play("kalan", "", Repeat::Off);
        assert!(t.sent().is_empty());
    }
    #[test]
    fn the_record_keeps_only_recent_song_links() {
        let id = "0123456789abcdefghijAB";
        let data = format!("100 spotify:track:{id}\nbad\n100 spotify:album:{id}\n");
        let kept = Leftover::parse(&data, 200);
        assert_eq!(kept.text(), format!("100 spotify:track:{id}\n"));
        assert!(Leftover::parse(&data, 100 + KEPT_FOR).songs.is_empty());
        let mut record = Leftover::default();
        for n in 0..KEPT + 3 {
            record.add(&n.to_string());
        }
        assert_eq!(record.songs.len(), KEPT);
    }
    #[test]
    fn repeat_starts_the_list_again() {
        let mut t = playing(Repeat::Context);
        t.queue(&["auto"], 0);
        assert!(t.run().is_empty());
        t.play("auto", "", Repeat::Context);
        assert_eq!(t.run(), ["play spotify:playlist:abc"]);
    }
    #[test]
    fn single_songs_and_failed_searches_leave_spotify_alone() {
        let mut t = playing(Repeat::Off);
        t.app
            .follow_command(&Command::Play("spotify:track:abc".into()));
        t.play("abc", "", Repeat::Off);
        assert_eq!(t.queue(&["auto"], 0).len(), 1);
        assert!(t.run().is_empty());

        let mut t = playing(Repeat::Off);
        t.queue(&["auto"], 0);
        for _ in 0..60 {
            t.app.follow_tick(Instant::now());
            while let Ok(cmd) = t.web.try_recv() {
                let empty = Reply::Page(Page {
                    items: vec![],
                    more: false,
                });
                t.app.follow_reply(&cmd, Ok(empty));
            }
        }
        assert!(t.app.follow.gave_up());
        assert_eq!(t.queue(&["auto"], 0).len(), 1);
    }
    #[test]
    fn an_artist_starts_through_the_web_api() {
        let mut t = playing(Repeat::Off);
        assert!(t.app.play_context("spotify:artist:abc"));
        assert!(
            matches!(t.web.try_recv(), Ok(Command::PlayInList(list, uri)) if list == "spotify:artist:abc" && uri.is_empty())
        );
        assert_eq!(t.app.follow.context, "spotify:artist:abc");
    }
}
