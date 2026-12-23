use super::*;

#[derive(Default)]
pub(super) struct Queue {
    pub open: bool,
    pub items: Vec<Item>,
    pub scroll: usize,
    pub due: Option<Instant>,
    pending: Option<Instant>,
    error: bool,
}

impl Queue {
    pub fn refresh_after_change(&mut self) {
        self.due = Some(Instant::now() + Duration::from_millis(500));
    }
    pub fn change_track(&mut self) {
        self.items.clear();
        self.scroll = 0;
        self.due = None;
    }
    pub fn update(&mut self, items: Vec<Item>) {
        if self.items.first().map(|t| &t.uri) != items.first().map(|t| &t.uri) {
            self.scroll = 0;
        }
        self.items = items;
        self.pending = None;
        self.error = false;
    }
    pub fn failed(&mut self) {
        self.pending = None;
        self.error = true;
        self.items.clear();
        self.due = Some(Instant::now() + Duration::from_secs(30));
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
    pub(super) fn queue_available(&self) -> bool {
        if self.solo.enabled() {
            self.solo.mode.paired()
        } else {
            self.connected
        }
    }
    pub(super) fn poll_queue(&mut self, now: Instant) -> bool {
        if !(self.mini || self.queue.open)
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
            self.queue.due = Some(now + Duration::from_secs(12));
        } else {
            self.queue.failed();
        }
        true
    }
}
