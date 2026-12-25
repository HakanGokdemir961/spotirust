//! Lyrics of the playing song from LRCLIB. The song is looked up only while
//! this page is open. Lines with times follow the music.
use super::layout::X;
use super::*;
use std::collections::VecDeque;
use windows::{
    core::HSTRING,
    Data::Json::{JsonArray, JsonObject as Json},
    Foundation::Uri,
    Web::Http::HttpClient,
};

const SERVER: &str = "https://lrclib.net/api";
const TOP: i32 = 154;
const PITCH: i32 = 42;
const SIZE: i32 = 25;
/// Pages reached after scrolling by hand stay for this long.
const REST: Duration = Duration::from_secs(5);
/// Skipping through songs should not ask for each of them.
const PAUSE: Duration = Duration::from_millis(500);
/// Two recordings are the same if their lengths differ by at most this much.
const NEAR: u32 = 3000;

#[derive(Clone, Debug, PartialEq)]
struct Line {
    at: Option<u32>,
    text: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
enum Answer {
    Text(Vec<Line>),
    Instrumental,
    Missing,
    /// Not known yet, or the server could not be reached.
    #[default]
    Failed,
}
/// One recording as LRCLIB describes it.
#[derive(Clone, Debug, Default)]
struct Record {
    duration: u32,
    instrumental: bool,
    plain: String,
    synced: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
struct Song {
    title: String,
    artist: String,
    album: String,
    duration: u32,
}
impl Song {
    fn of(item: &Item) -> Self {
        let first = item.artists.first().map(|(_, name)| name.as_str());
        Self {
            title: item.title.clone(),
            artist: first.unwrap_or(&item.artist).into(),
            album: item.album.clone(),
            duration: item.duration,
        }
    }
    /// The length and album can arrive later than the name.
    fn same(&self, other: &Self) -> bool {
        self.title == other.title && self.artist == other.artist
    }
    /// Name without additions such as "- 2011 Remaster" or "(feat. …)".
    fn plain_title(&self) -> &str {
        let cut = [" - ", " (", " ["]
            .iter()
            .filter_map(|mark| self.title.find(mark))
            .min();
        self.title[..cut.unwrap_or(self.title.len())].trim()
    }
}
#[derive(Default)]
pub(super) struct Lyrics {
    song: Song,
    answer: Answer,
    due: Option<Instant>,
    pending: Option<mpsc::Receiver<Answer>>,
    /// The latest songs, so that going back does not ask again.
    known: VecDeque<(Song, Answer)>,
    /// Rows on screen with the line each belongs to, for a width and scale.
    rows: Vec<(usize, String)>,
    wrapped: Option<(i32, i32)>,
    current: Option<usize>,
    pub(super) touched: Option<Instant>,
}
impl Lyrics {
    pub(super) fn rows(&self) -> usize {
        self.rows.len()
    }
    fn lines(&self) -> &[Line] {
        match &self.answer {
            Answer::Text(lines) => lines,
            _ => &[],
        }
    }
    fn waiting(&self) -> bool {
        self.due.is_some() || self.pending.is_some()
    }
    fn set(&mut self, answer: Answer) {
        self.answer = answer;
        self.rows.clear();
        self.wrapped = None;
        self.current = None;
        self.touched = None;
    }
    fn retry(&mut self) {
        self.set(Answer::Failed);
        self.due = Some(Instant::now());
    }
    /// Line being sung at `ms`; none before the first one.
    fn line_at(&self, ms: u32) -> Option<usize> {
        self.lines()
            .iter()
            .rposition(|line| line.at.is_some_and(|at| at <= ms))
    }
}

/// Reads `[mm:ss.xx]` lines; one text can carry several times.
fn parse(text: &str) -> Vec<Line> {
    fn time(tag: &str) -> Option<u32> {
        let (minutes, rest) = tag.split_once(':')?;
        let (seconds, part) = rest.split_once(['.', ':']).unwrap_or((rest, "0"));
        let digits = part.len().min(3);
        let part: u32 = part.get(..digits)?.parse().ok()?;
        let seconds: u32 = seconds.parse().ok().filter(|s| *s < 60)?;
        let minutes: u32 = minutes.parse().ok().filter(|m| *m < 600)?;
        Some((minutes * 60 + seconds) * 1000 + part * 10u32.pow(3 - digits as u32))
    }
    let mut lines = Vec::new();
    for row in text.lines() {
        let mut rest = row.trim();
        let mut times = Vec::new();
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some(at) = time(tag) else { break };
            times.push(at);
            rest = after.trim_start();
        }
        lines.extend(times.into_iter().map(|at| Line {
            at: Some(at),
            text: rest.into(),
        }));
    }
    lines.sort_by_key(|line| line.at);
    lines
}
fn untimed(text: &str) -> Vec<Line> {
    text.trim()
        .lines()
        .map(|row| Line {
            at: None,
            text: row.trim().into(),
        })
        .collect()
}
impl Record {
    /// Times only fit a recording of the same length.
    fn answer(&self, duration: u32) -> Option<Answer> {
        let near = duration == 0 || self.duration.abs_diff(duration) <= NEAR;
        let synced = parse(&self.synced);
        if near && !synced.is_empty() {
            return Some(Answer::Text(synced));
        }
        if !self.plain.trim().is_empty() {
            return Some(Answer::Text(untimed(&self.plain)));
        }
        if !synced.is_empty() {
            let lines = synced.into_iter().map(|l| Line { at: None, ..l });
            return Some(Answer::Text(lines.collect()));
        }
        (near && self.instrumental).then_some(Answer::Instrumental)
    }
}
/// Timed text first, then plain text, then "no words", then nothing.
fn best(records: &[Record], duration: u32) -> Answer {
    let rank = |answer: &Answer| match answer {
        Answer::Text(lines) if lines.iter().any(|l| l.at.is_some()) => 0,
        Answer::Text(_) => 1,
        _ => 2,
    };
    records
        .iter()
        .filter_map(|r| {
            let answer = r.answer(duration)?;
            Some((rank(&answer), r.duration.abs_diff(duration), answer))
        })
        .min_by_key(|(rank, distance, _)| (*rank, *distance))
        .map_or(Answer::Missing, |(_, _, answer)| answer)
}

fn record(row: &Json) -> Record {
    // Absent texts are null, which is not a string.
    let text = |key: &str| {
        row.GetNamedString(&key.into())
            .map(|s| s.to_string())
            .unwrap_or_default()
    };
    Record {
        duration: (row.GetNamedNumber(&"duration".into()).unwrap_or(0.) * 1000.) as u32,
        instrumental: row.GetNamedBoolean(&"instrumental".into()).unwrap_or(false),
        plain: text("plainLyrics"),
        synced: text("syncedLyrics"),
    }
}
/// Body of the reply; none if there is no such song.
fn read(client: &HttpClient, url: &str) -> Result<Option<HSTRING>> {
    let reply = client
        .GetAsync(&Uri::CreateUri(&HSTRING::from(url))?)?
        .join()?;
    match reply.StatusCode()?.0 {
        200 => Ok(Some(reply.Content()?.ReadAsStringAsync()?.join()?)),
        400 | 404 => Ok(None),
        _ => Err(fail("Şarkı sözleri alınamadı.")),
    }
}
fn find(song: &Song) -> Result<Answer> {
    let mut web = api::Web::default();
    let client = web.client()?;
    client.DefaultRequestHeaders()?.TryAppendWithoutValidation(
        &"User-Agent".into(),
        &concat!("Spotirust/", env!("CARGO_PKG_VERSION")).into(),
    )?;
    let artist = auth::encode(&song.artist)?;
    let url = format!(
        "{SERVER}/get?artist_name={artist}&track_name={}&album_name={}&duration={}",
        auth::encode(&song.title)?,
        auth::encode(&song.album)?,
        (song.duration + 500) / 1000
    );
    let mut records = Vec::new();
    if let Some(body) = read(client, &url)? {
        records.push(record(&Json::Parse(&body)?));
    }
    // An exact match without times may still have a timed twin.
    if records
        .iter()
        .all(|r| r.synced.is_empty() && !r.instrumental)
    {
        let url = format!(
            "{SERVER}/search?artist_name={artist}&track_name={}",
            auth::encode(song.plain_title())?
        );
        if let Some(body) = read(client, &url)? {
            let rows = JsonArray::Parse(&body)?;
            for i in 0..rows.Size()?.min(20) {
                records.push(record(&rows.GetObjectAt(i)?));
            }
        }
    }
    Ok(best(&records, song.duration))
}
fn request(song: Song) -> mpsc::Receiver<Answer> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let init = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        let answer = find(&song).unwrap_or_default();
        if init {
            unsafe { RoUninitialize() }
        }
        let _ = tx.send(answer);
    });
    rx
}

/// Genius offers no lyrics to other programs, only its own pages.
fn genius(item: &Item) -> Result<String> {
    let query = auth::encode(&format!("{} {}", item.artist, item.title))?;
    Ok(format!("https://genius.com/search?q={query}"))
}

/// Breaks a line between words so that every row fits.
fn wrap(text: &str, width: i32, mut measure: impl FnMut(&str) -> i32) -> Vec<String> {
    let mut rows = vec![String::new()];
    for word in text.split_whitespace() {
        let row = rows.last_mut().unwrap();
        let longer = if row.is_empty() {
            word.to_owned()
        } else {
            format!("{row} {word}")
        };
        if row.is_empty() || measure(&longer) <= width {
            *row = longer;
        } else {
            rows.push(word.into());
        }
    }
    rows
}

impl App {
    /// Opens the page, or returns to the one before it.
    pub(super) fn toggle_lyrics(&mut self) {
        if self.view == View::Lyrics {
            return self.act(Action::Back);
        }
        let mut back = std::mem::take(&mut self.back);
        back.push(self.view.clone());
        self.navigate(View::Lyrics, 0);
        self.back = back;
        self.lyrics.current = None;
        self.lyrics.touched = None;
        self.lyrics_tick(Instant::now());
    }
    pub(super) fn retry_lyrics(&mut self) {
        self.lyrics.retry();
    }
    /// Looks up a new song and follows the music. True if the page changed.
    pub(super) fn lyrics_tick(&mut self, now: Instant) -> bool {
        if self.view != View::Lyrics || self.mini {
            return false;
        }
        let Some(p) = &self.player else { return false };
        let (song, position) = (Song::of(&p.item), p.progress(self.updated));
        let mut dirty = false;
        if !song.same(&self.lyrics.song) {
            let known = self.lyrics.known.iter().find(|(s, _)| s.same(&song));
            let known = known.map(|(_, answer)| answer.clone());
            let (listed, episode) = (
                !song.title.is_empty() && !song.artist.is_empty(),
                p.item.uri.starts_with("spotify:episode:"),
            );
            self.lyrics.pending = None;
            self.lyrics.due = None;
            self.lyrics.song = song.clone();
            self.scroll.set(0);
            if known.is_none() && listed && !episode {
                self.lyrics.set(Answer::Failed);
                self.lyrics.due = Some(now + PAUSE);
            } else {
                self.lyrics.set(known.unwrap_or(Answer::Missing));
            }
            dirty = true;
        }
        if self.lyrics.due.is_some_and(|due| now >= due) {
            // By now the player also knows the length.
            self.lyrics.due = None;
            self.lyrics.song = song.clone();
            self.lyrics.pending = Some(request(song));
        }
        let answer = self.lyrics.pending.as_ref().map(|rx| rx.try_recv());
        match answer {
            Some(Err(mpsc::TryRecvError::Empty)) | None => {}
            Some(answer) => {
                let answer = answer.unwrap_or_default();
                self.lyrics.pending = None;
                if answer != Answer::Failed {
                    self.lyrics
                        .known
                        .push_front((self.lyrics.song.clone(), answer.clone()));
                    self.lyrics.known.truncate(30);
                }
                self.lyrics.set(answer);
                dirty = true;
            }
        }
        let resting = self.lyrics.touched.is_some_and(|at| now - at < REST);
        let follow = !resting && self.lyrics.touched.take().is_some();
        let line = self.lyrics.line_at(position);
        if line != self.lyrics.current {
            self.lyrics.current = line;
            dirty = true;
        } else if !follow {
            return dirty;
        }
        if !resting {
            self.follow_line();
        }
        dirty
    }
    /// Brings the current line a little above the middle.
    fn follow_line(&mut self) {
        let Some(line) = self.lyrics.current else {
            return;
        };
        if let Some(row) = self.lyrics.rows.iter().position(|(l, _)| *l == line) {
            let end = self.scroll_end();
            self.scroll.to = (row as f32 - self.capacity * 0.4).clamp(0., end);
        }
    }
    pub(super) fn lyrics_page(&mut self, c: &mut Canvas, w: i32, h: i32) {
        let width = w - X - 32;
        let height = h - 110 - TOP;
        self.capacity = height as f32 / PITCH as f32;
        let Some(p) = self.player.clone() else {
            let middle = Rect(X, TOP + height / 2 - 40, width, 34);
            c.center(
                middle,
                "Sözlerini görmek için bir şarkı başlat",
                19,
                600,
                DIM,
            );
            return;
        };
        c.sleeve(X, 84, 54, p.cover.as_ref());
        c.text(
            Rect(X + 70, 85, width - 260, 30),
            &p.item.title,
            21,
            700,
            INK,
        );
        c.text(
            Rect(X + 70, 113, width - 260, 23),
            &p.item.artist,
            15,
            500,
            DIM,
        );
        let timed = self.lyrics.lines().iter().any(|l| l.at.is_some());
        if !self.lyrics.lines().is_empty() {
            let source = if timed {
                "Kaynak: LRCLIB"
            } else {
                "Kaynak: LRCLIB · Zamansız"
            };
            let wide = c.text_width(source, 13, 500) + 2;
            c.text(Rect(X + width - wide, 99, wide, 22), source, 13, 500, DIM);
        }
        let (message, retry) = match &self.lyrics.answer {
            Answer::Text(_) => return self.lyrics_rows(c, width, height, timed),
            _ if self.lyrics.waiting() => ("Şarkı sözleri aranıyor…", None),
            Answer::Instrumental => ("Bu şarkının sözü yok", None),
            Answer::Missing => ("Söz bulunamadı", Some(false)),
            Answer::Failed => ("Şarkı sözleri alınamadı", Some(true)),
        };
        let y = TOP + height / 2 - 60;
        c.center(Rect(X, y, width, 34), message, 21, 600, INK);
        if let (Some(retry), Ok(link)) = (retry, genius(&p.item)) {
            let mut left = X + width / 2 - if retry { 160 } else { 78 };
            if retry {
                self.button(
                    c,
                    Rect(left, y + 52, 156, 38),
                    "Tekrar dene",
                    true,
                    Action::RetryLyrics,
                );
                left += 164;
            }
            let r = Rect(left, y + 52, 156, 38);
            self.button(c, r, "Genius’ta ara", !retry, Action::Open(link));
        }
    }
    fn lyrics_rows(&mut self, c: &mut Canvas, width: i32, height: i32, timed: bool) {
        let shape = (width, c.scale.0);
        if self.lyrics.wrapped != Some(shape) {
            let mut rows = Vec::new();
            for (i, line) in self.lyrics.lines().iter().enumerate() {
                let text = if timed && line.text.is_empty() {
                    "♪"
                } else {
                    &line.text
                };
                let parts = wrap(text, width - 24, |s| c.text_width(s, SIZE, 700));
                rows.extend(parts.into_iter().map(|part| (i, part)));
            }
            self.lyrics.rows = rows;
            self.lyrics.wrapped = Some(shape);
            let end = self.scroll_end();
            self.scroll.clamp(end);
            if self.lyrics.touched.is_none() {
                self.follow_line();
            }
        }
        let area = Rect(X, TOP, width, height);
        let (first, part) = self.scroll.first();
        self.begin_scroll(c, area, part, PITCH);
        let shown = self.capacity as usize + 2;
        let end = (first + shown).min(self.lyrics.rows.len());
        for i in first..end {
            let (line, text) = self.lyrics.rows[i].clone();
            let y = TOP + (i - first) as i32 * PITCH;
            let r = Rect(X, y, width, PITCH);
            let at = self.lyrics.lines()[line].at;
            let hot = at.is_some_and(|at| self.target(r, Action::Send(Command::Seek(at))));
            let color = match self.lyrics.current {
                Some(now) if now == line => GREEN,
                _ if hot || !timed => INK,
                Some(now) if now > line => {
                    crate::theme::mix(c.theme.color(DIM), c.theme.color(BG), 45)
                }
                _ => DIM,
            };
            c.text(Rect(X + 4, y, width - 8, PITCH), &text, SIZE, 700, color);
        }
        self.end_scroll(c);
    }
}

#[cfg(test)]
impl Lyrics {
    pub(super) fn show(&mut self, item: &Item, lrc: &str) {
        self.song = Song::of(item);
        self.due = None;
        let lines = parse(lrc);
        self.set(match lrc {
            "" => Answer::Missing,
            _ if lines.is_empty() => Answer::Text(untimed(lrc)),
            _ => Answer::Text(lines),
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn rec(seconds: u32, plain: &str, synced: &str) -> Record {
        Record {
            duration: seconds * 1000,
            plain: plain.into(),
            synced: synced.into(),
            ..Default::default()
        }
    }
    #[test]
    fn reads_times() {
        let lines = parse(
            "[ar:Ada]\n[00:12.34]Kıyıda\r\n[01:02.5] Gece\n[00:20.120][00:05.00]Nakarat\n[00:30.00]\n[99]x\nboş",
        );
        let shown: Vec<_> = lines
            .iter()
            .map(|l| (l.at.unwrap(), l.text.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                (5000, "Nakarat"),
                (12340, "Kıyıda"),
                (20120, "Nakarat"),
                (30000, ""),
                (62500, "Gece")
            ]
        );
        assert!(parse("[00:99.00]a\n[00:1é]b\n[:]c").is_empty());
        let lyrics = Lyrics {
            answer: Answer::Text(lines),
            ..Default::default()
        };
        assert_eq!(lyrics.line_at(4999), None);
        assert_eq!(lyrics.line_at(5000), Some(0));
        assert_eq!(lyrics.line_at(999_999), Some(4));
    }
    #[test]
    fn prefers_timed_text_of_the_same_length() {
        let timed = |a: &Answer| match a {
            Answer::Text(l) => Some(l[0].at.is_some()),
            _ => None,
        };
        let rows = [
            rec(200, "düz", ""),
            rec(260, "", "[00:01.00]uzun"),
            rec(202, "", "[00:01.00]doğru"),
        ];
        assert_eq!(best(&rows, 200_000), Answer::Text(parse("[00:01.00]doğru")));
        // Times of a longer recording would run away from the music.
        assert_eq!(timed(&best(&rows[..2], 200_000)), Some(false));
        assert_eq!(timed(&best(&rows[1..2], 200_000)), Some(false));
        assert_eq!(best(&[], 200_000), Answer::Missing);
        let silent = Record {
            duration: 200_000,
            instrumental: true,
            ..Default::default()
        };
        assert_eq!(best(&[silent], 200_000), Answer::Instrumental);
    }
    #[test]
    fn cleans_titles_and_wraps_words() {
        let song = |title: &str| Song {
            title: title.into(),
            ..Default::default()
        };
        assert_eq!(song("Kıyı - 2011 Remaster").plain_title(), "Kıyı");
        assert_eq!(song("Kıyı (feat. Ada) - Live").plain_title(), "Kıyı");
        assert_eq!(song("Ay-Kız").plain_title(), "Ay-Kız");
        let width = |s: &str| s.chars().count() as i32;
        assert_eq!(wrap("gece çok uzun", 8, width), ["gece çok", "uzun"]);
        assert_eq!(
            wrap("upuzunbirkelime a", 5, width),
            ["upuzunbirkelime", "a"]
        );
        assert_eq!(wrap("", 5, width), [""]);
    }
    #[test]
    fn reads_server_records() {
        let row = Json::Parse(
            &r#"{"duration":201.5,"instrumental":false,"plainLyrics":"a\nb","syncedLyrics":null}"#
                .into(),
        )
        .unwrap();
        let r = record(&row);
        assert_eq!((r.duration, r.plain.as_str()), (201_500, "a\nb"));
        assert!(r.synced.is_empty() && !r.instrumental);
    }
    #[test]
    fn links_to_genius() {
        let item = Item {
            title: "Gece & Gündüz".into(),
            artist: "Ada".into(),
            ..Default::default()
        };
        let link = genius(&item).unwrap();
        assert!(link.starts_with("https://genius.com/search?q=Ada"));
        assert!(link.contains("%26") && !link.contains(' '), "{link}");
    }
    #[test]
    fn page_follows_the_music_until_it_is_scrolled() {
        let mut app = App::new(null_mut(), null_mut());
        let item = Item {
            title: "Kıyı".into(),
            artist: "Ada".into(),
            duration: 300_000,
            ..Default::default()
        };
        app.view = View::Liked;
        app.act(Action::Lyrics);
        assert!(app.view == View::Lyrics && !app.lyrics.waiting());
        let lrc: String = (0..40)
            .map(|i| format!("[00:{i:02}.00]Satır {i}\n"))
            .collect();
        app.lyrics.show(&item, &lrc);
        app.lyrics.rows = (0..40).map(|i| (i, String::new())).collect();
        app.capacity = 10.;
        app.player = Some(Player {
            item,
            position: 20_000,
            ..Default::default()
        });
        let now = Instant::now();
        assert!(app.lyrics_tick(now));
        assert_eq!(app.scroll.to, 16.);
        assert!(!app.lyrics_tick(now));
        app.scroll_rows(-9.);
        app.player.as_mut().unwrap().position = 22_000;
        assert!(app.lyrics_tick(now));
        assert_eq!(app.scroll.to, 7.);
        app.lyrics_tick(Instant::now() + REST);
        assert_eq!(app.scroll.to, 18.);
        // Without an artist nothing is asked.
        app.player.as_mut().unwrap().item = Item {
            title: "dosya".into(),
            ..Default::default()
        };
        app.lyrics_tick(Instant::now());
        assert!(!app.lyrics.waiting() && app.lyrics.answer == Answer::Missing);
        app.act(Action::Lyrics);
        assert_eq!(app.view, View::Liked);
    }
}
