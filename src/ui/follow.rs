//! What plays after a list ends in Soloist. Spotify would go on with its own
//! picks, which are often the same ones. Spotirust queues other songs before
//! them, or starts the list again when repeat is on.
use super::similar::{seeds, Step, Suggestions};
use super::*;
use std::collections::{HashSet, VecDeque};

/// Songs queued at a time. Queued songs play before Spotify's own picks.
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
    /// The queue is read once for every song, also while it is not shown.
    pub(super) fn follow_waits(&self) -> bool {
        self.follows() && self.follow.left.is_none()
    }
    /// Remembers which list was started here; Soloist may report only songs.
    pub(super) fn follow_command(&mut self, cmd: &Command) {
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
        if self.follows() {
            self.queue.due = None;
        }
    }
    /// `own` is the number of songs before Spotify's own picks. Those picks
    /// are not shown while other songs are about to replace them.
    pub(super) fn follow_queue(&mut self, items: &mut Vec<Item>, own: usize) {
        let position = self.player.as_ref().map_or(0, |p| p.progress(self.updated));
        let f = &mut self.follow;
        let own = own.min(items.len());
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
            let mut added = 0;
            while added < AHEAD {
                let Some(item) = f.ready.pop_front() else {
                    break;
                };
                let request = Request::Control(Command::Enqueue(item.uri.clone()));
                if self.solo.tx.try_send(request).is_err() {
                    f.ready.push_front(item);
                    break;
                }
                f.mine.insert(item.uri);
                f.silent += 1;
                added += 1;
            }
            if added > 0 {
                f.left = Some(added);
                f.hold = Some(now + Duration::from_secs(3));
                // Do not cut a song that has been playing for a while.
                if std::mem::take(&mut f.strayed) && position < 15000 {
                    let _ = self.solo.tx.try_send(Request::Control(Command::Next));
                }
                self.queue.refresh_after_change();
                return true;
            }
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
            let mut items: Vec<_> = ids.iter().map(|id| song(id)).collect();
            self.app.follow_queue(&mut items, own);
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
        assert_eq!(sent.len(), AHEAD);
        assert!(sent.iter().all(|uri| uri.contains("yeni")));
        for _ in 0..AHEAD {
            assert!(t.app.follow.quiet());
        }
        assert!(!t.app.follow.quiet());
        // The queued songs are not cut short and nothing is added meanwhile.
        let next = sent[0].strip_prefix("spotify:track:").unwrap().to_owned();
        t.play(&next, "", Repeat::Off);
        t.app.follow.hold = None;
        t.queue(&["x", "y", "auto"], 2);
        assert!(t.run().is_empty());
    }
    #[test]
    fn a_pick_of_spotify_is_replaced_at_its_start() {
        let mut t = playing(Repeat::Off);
        t.queue(&["auto", "auto2"], 0);
        t.play("auto", "", Repeat::Off);
        t.queue(&["auto2"], 0);
        let sent = t.run();
        assert_eq!(sent.len(), AHEAD + 1);
        assert_eq!(sent.last().unwrap(), "next");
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
