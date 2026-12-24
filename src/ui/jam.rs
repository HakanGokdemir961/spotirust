//! Spotify runs the Jam. Spotirust only opens Spotify and passes invite links on.
use super::*;

const START: usize = 1;
const JOIN: usize = 2;

/// Accepts only Jam invite links, so other pasted text is still searched.
pub(super) fn invite(text: &str) -> Option<&str> {
    let text = text.trim();
    let path = if let Some(id) = text.strip_prefix("spotify:socialsession:") {
        id
    } else if let Some(id) = text.strip_prefix("https://spotify.link/") {
        id
    } else {
        let path = text.strip_prefix("https://open.spotify.com/")?;
        let path = match path.split_once('/') {
            Some((lang, rest)) if lang.starts_with("intl-") => rest,
            _ => path,
        };
        path.strip_prefix("socialsession/")?
    };
    let id = path.split(['?', '#', '/']).next()?;
    let safe = |b: u8| b.is_ascii_alphanumeric() || b"-_.~%=&?#/+".contains(&b);
    (!id.is_empty() && text.len() <= 1024 && path.bytes().all(safe)).then_some(text)
}
/// The playing song, or Spotify itself when the song has no usable link.
fn start_link(player: Option<&Player>) -> String {
    player
        .map(|p| p.item.uri.as_str())
        .filter(|uri| {
            uri.strip_prefix("spotify:track:")
                .is_some_and(api::valid_id)
        })
        .unwrap_or("spotify:")
        .to_owned()
}
fn steps(soloist: bool) -> String {
    let mut text = String::from(
        "Jam Spotify uygulamasında başlar. Tamam dediğinde Spotify açılacak.\n\n\
         1. Şarkıya sağ tıkla ve Jam başlat (Start a Jam) seçeneğine bas.\n\
         2. Davet et (Invite) ile bağlantıyı kopyala ve arkadaşlarına gönder.\n\n\
         Jam başlatmak ve uzaktan katılmak için Premium gerekir.",
    );
    if soloist {
        text.push_str("\n\nMüzik Spotirust’tan Spotify uygulamasına geçebilir.");
    }
    text
}

impl App {
    /// Jam is started by the user, so it may open Spotify while Soloist is on.
    fn open_jam(&mut self, link: &str) {
        if let Err(e) = open(link) {
            self.tell(e.message())
        }
    }
    /// Opens a pasted invite. Returns false when the text is not one.
    pub(super) fn join_jam(&mut self, text: &str) -> bool {
        let Some(link) = invite(text) else {
            return false;
        };
        self.tell("Jam bağlantısı Spotify’da açılıyor…");
        self.open_jam(link);
        true
    }
    fn ask_invite(&mut self) {
        self.navigate(View::Search(String::new(), Kind::All), 0);
        self.tell("Jam bağlantısını arama kutusuna yapıştır ve Enter’a bas.");
    }
}

/// The menu and the dialog pump window messages. Call without a STATE borrow.
pub(super) unsafe fn menu(window: HWND) {
    let handle = CreatePopupMenu();
    if handle.is_null() {
        return;
    }
    for (id, label) in [(START, "Jam başlat"), (JOIN, "Bağlantıyla katıl")] {
        AppendMenuW(handle, MF_STRING, id, wide(label).as_ptr());
    }
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    let selected = TrackPopupMenu(
        handle,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        window,
        null(),
    ) as usize;
    DestroyMenu(handle);
    if selected == START {
        let soloist = STATE.with(|s| {
            s.borrow()
                .as_ref()
                .is_some_and(|(app, _)| app.solo.enabled())
        });
        if MessageBoxW(
            window,
            wide(&steps(soloist)).as_ptr(),
            wide("Jam başlat").as_ptr(),
            MB_OKCANCEL | MB_ICONINFORMATION,
        ) != IDOK
        {
            return;
        }
    }
    STATE.with(|s| {
        if let Some((app, _)) = s.borrow_mut().as_mut() {
            match selected {
                START => {
                    let link = start_link(app.player.as_ref());
                    app.open_jam(&link)
                }
                JOIN => {
                    app.ask_invite();
                    app.sync_edit(window_scale(window, false).logical(size(window).0));
                }
                _ => {}
            }
        }
    });
    InvalidateRect(window, null(), 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_only_jam_invites() {
        for link in [
            "https://spotify.link/AbC123",
            "https://open.spotify.com/socialsession/AbC123?si=x&pi=y",
            "https://open.spotify.com/intl-tr/socialsession/AbC123",
            "spotify:socialsession:AbC123",
        ] {
            assert_eq!(invite(&format!(" {link}\n")), Some(link));
        }
        for text in [
            "jam",
            "https://spotify.link/",
            "https://spotify.link/?x=1",
            "https://spotify.link.example.com/AbC123",
            "http://spotify.link/AbC123",
            "https://spotify.link/a b",
            "https://spotify.link/a\"b",
            "https://open.spotify.com/track/0123456789abcdefghijAB",
            "https://example.com/socialsession/AbC123",
        ] {
            assert_eq!(invite(text), None, "{text}");
        }
    }
    #[test]
    fn starts_from_the_playing_song_or_opens_spotify() {
        let mut player = Player::default();
        assert_eq!(start_link(None), "spotify:");
        assert_eq!(start_link(Some(&player)), "spotify:");
        player.item.uri = "spotify:track:0123456789abcdefghijAB".into();
        assert_eq!(start_link(Some(&player)), player.item.uri);
        player.item.uri = "spotify:local:a:b:c:1".into();
        assert_eq!(start_link(Some(&player)), "spotify:");
    }
    #[test]
    fn joining_leads_to_the_search_box() {
        let mut app = App::new(null_mut(), null_mut());
        app.act(Action::Jam);
        assert!(std::mem::take(&mut app.jam));
        app.ask_invite();
        assert_eq!(app.view, View::Search(String::new(), Kind::All));
        assert!(app.notice.is_some());
        assert!(!app.join_jam("jam"));
    }
}
