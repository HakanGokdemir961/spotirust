use super::*;

#[derive(Default)]
pub(super) struct Queue {
    pub open: bool,
    pub items: Vec<Item>,
    pub scroll: scroll::Scroll,
    /// Last scroll position of the panel at its current height.
    pub end: f32,
    pub due: Option<Instant>,
    /// Spotify publishes queue changes late, so one more read follows.
    again: Option<Instant>,
    pending: Option<Instant>,
    error: bool,
}

impl Queue {
    pub fn refresh_after_change(&mut self) {
        let now = Instant::now();
        self.due = Some(now + Duration::from_millis(500));
        self.again = Some(now + Duration::from_secs(3));
    }
    /// Moving on to the queued song keeps the rest of the queue on screen.
    pub fn change_track(&mut self, uri: Option<&str>) {
        if uri.is_some_and(|u| !u.is_empty() && self.items.first().is_some_and(|t| t.uri == u)) {
            self.items.remove(0);
        } else {
            self.items.clear();
        }
        self.scroll.set(0);
        self.due = None;
    }
    pub fn update(&mut self, items: Vec<Item>) {
        if self.items.first().map(|t| &t.uri) != items.first().map(|t| &t.uri) {
            self.scroll.set(0);
        }
        self.items = items;
        self.pending = None;
        self.error = false;
    }
    pub fn failed(&mut self) {
        self.pending = None;
        self.error = true;
        self.due = Some(Instant::now() + Duration::from_secs(15));
    }
    pub fn moving(&self) -> bool {
        self.open && self.scroll.moving()
    }
    pub fn status(&self) -> &'static str {
        if self.error {
            "Sıra alınamadı"
        } else if self.pending.is_some() {
            "Sıra yükleniyor…"
        } else {
            "Sıra boş"
        }
    }
}

pub(super) fn panel_rect(w: i32, h: i32) -> Rect {
    let height = (h - 322).clamp(118, 362);
    Rect(w - 366, h - 156 - height, 334, height)
}

impl App {
    pub(super) fn queued(&mut self) {
        self.queue.refresh_after_change();
        self.tell("Şarkı sıraya eklendi.");
    }
    pub(super) fn enqueue(&mut self, uri: String) {
        if self.jam.guest() {
            self.add_to_jam(&uri);
        } else if self.offline.active() {
            self.tell("Yerel dosya çalıyor. Önce İndirilenler’den Spotify’a dön.");
        } else if self.solo.mode == Mode::Ready {
            self.tell("Sıraya eklemek için önce Spotirust’ta bir şarkı başlat.");
        } else if !self.connected && !self.solo.enabled() {
            self.tell("Sıraya eklemek için Spotify hesabını bağla.");
        } else if self.send(Command::Enqueue(uri)) {
            self.tell("Sıraya ekleniyor…");
        }
    }
    pub(super) fn queue_available(&self) -> bool {
        if self.solo.enabled() {
            self.solo.mode.paired()
        } else {
            self.connected
        }
    }
    pub(super) fn poll_queue(&mut self, now: Instant) -> bool {
        if !(self.mini || self.queue.open || self.follow_waits())
            || !self.queue_available()
            || self.login
            || self.restoring
        {
            return false;
        }
        if let Some(start) = self.queue.pending {
            if now.duration_since(start) > Duration::from_secs(15) {
                self.queue.failed();
                return true;
            }
            return false;
        }
        if self.queue.due.is_some_and(|at| now < at) {
            return false;
        }
        if self.send(Command::Queue) {
            self.queue.pending = Some(now);
            let regular = now + Duration::from_secs(12);
            self.queue.due = Some(match self.queue.again {
                Some(at) if at > now => at.min(regular),
                _ => {
                    self.queue.again = None;
                    regular
                }
            });
        } else {
            self.queue.failed();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn song(id: &str) -> Item {
        Item {
            title: id.into(),
            uri: format!("spotify:track:{id}"),
            ..Default::default()
        }
    }
    #[test]
    fn queue_survives_song_changes_and_failed_reads() {
        let mut q = Queue::default();
        q.update(vec![song("a"), song("b"), song("a")]);
        q.failed();
        assert_eq!(q.items.len(), 3);
        q.change_track(Some("spotify:track:a"));
        assert_eq!(q.items, [song("b"), song("a")]);
        q.change_track(Some("spotify:track:z"));
        assert!(q.items.is_empty());
        q.update(vec![song("a")]);
        q.change_track(None);
        assert!(q.items.is_empty());
    }
    #[test]
    fn adding_reports_why_it_cannot_work_and_reads_the_queue_twice() {
        let mut app = App::new(null_mut(), null_mut());
        let (tx, rx) = mpsc::sync_channel(8);
        app.web = tx;
        let add = || Action::Send(Command::Enqueue("spotify:track:a".into()));
        app.act(add());
        app.solo.mode = Mode::Ready;
        app.act(add());
        assert!(rx.try_recv().is_err());
        app.solo.mode = Mode::Off;
        app.connected = true;
        app.act(add());
        assert!(matches!(rx.try_recv(), Ok(Command::Enqueue(_))));

        app.queued();
        app.queue.open = true;
        let start = Instant::now();
        assert!(!app.poll_queue(start));
        assert!(app.poll_queue(start + Duration::from_millis(600)));
        assert!(matches!(rx.try_recv(), Ok(Command::Queue)));
        app.queue.update(vec![song("a")]);
        assert!(!app.poll_queue(start + Duration::from_secs(2)));
        assert!(app.poll_queue(start + Duration::from_secs(4)));
        app.queue.update(vec![song("a")]);
        assert!(!app.poll_queue(start + Duration::from_secs(9)));
    }
}
