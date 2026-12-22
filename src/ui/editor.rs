use super::*;
use layout::X;
use std::path::PathBuf;
#[derive(Default)]
pub(super) struct Editor {
    pub draft: PlaylistDraft,
    pub description: HWND,
    pub busy: bool,
    pub ready: bool,
    art: String,
}
pub(super) fn choose(hwnd: HWND, audio: bool) -> Vec<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut buf = vec![0u16; 65536];
    let filter = wide(if audio {
        "Müzik\0*.mp3;*.wav;*.flac;*.m4a;*.aac;*.wma\0"
    } else {
        "Kapak\0*.jpg;*.jpeg;*.png\0"
    });
    let mut d = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as u32,
        Flags: OFN_EXPLORER
            | OFN_FILEMUSTEXIST
            | OFN_NOCHANGEDIR
            | if audio { OFN_ALLOWMULTISELECT } else { 0 },
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut d) } == 0 {
        return vec![];
    }
    let mut parts = buf
        .split(|c| *c == 0)
        .take_while(|s| !s.is_empty())
        .map(|s| PathBuf::from(std::ffi::OsString::from_wide(s)));
    let Some(root) = parts.next() else {
        return vec![];
    };
    let files: Vec<_> = parts.map(|f| root.join(f)).collect();
    if files.is_empty() {
        vec![root]
    } else {
        files
    }
}
impl App {
    pub(super) fn start_edit(&mut self, id: Option<String>) {
        if !self.connected {
            self.navigate(View::Account, 0);
            self.tell("Liste oluşturmak için Spotify hesabını bağla.");
            return;
        }
        if self.editor.busy {
            return;
        }
        self.editor = Editor {
            description: self.editor.description,
            ready: id.is_none(),
            ..Default::default()
        };
        self.edit_view = None;
        self.navigate(View::Editor(id.clone()), 0);
        if let Some(key) = id {
            self.editor.busy = self.send(Command::ReadPlaylist(key))
        }
    }
    pub(super) fn read_details(&mut self, d: PlaylistDraft, art: String) {
        self.covers.request(&art);
        self.editor.draft = d;
        self.editor.art = art;
        self.editor.ready = true;
        if matches!(self.view, View::Editor(_)) {
            self.edit_view = None;
        }
    }
    pub(super) fn save_details(&mut self) {
        if !self.editor.ready || self.editor.busy || !self.connected {
            return;
        }
        self.editor.draft.title = self.input();
        let mut text = [0; 1024];
        let n = unsafe { GetWindowTextW(self.editor.description, text.as_mut_ptr(), 1024) };
        self.editor.draft.description = String::from_utf16_lossy(&text[..n as usize]);
        if self.editor.draft.title.is_empty() {
            self.tell("Liste adı gerekli.");
            return;
        }
        self.editor.busy = self.send(Command::WritePlaylist(self.editor.draft.clone()));
    }
    pub(super) fn written(&mut self, mut item: Item, ok: bool) {
        if let Some(old) = self.shelf.lists.iter().find(|i| i.uri == item.uri) {
            item.artist.clone_from(&old.artist)
        }
        item.art.clone_from(&self.editor.art);
        if let Some(bytes) = self.editor.draft.cover.clone().filter(|_| ok) {
            item.art = format!("cover:{}:{:?}", item.uri, Instant::now());
            self.covers.images.insert(item.art.clone(), bytes);
        }
        self.shelf.add_lists(&[item.clone()]);
        self.editor.draft.id = Some(item.uri.clone());
        if matches!(self.view, View::Editor(_)) {
            if ok {
                self.navigate(View::Playlist(item), 0)
            } else {
                self.view = View::Editor(Some(item.uri))
            }
        }
        self.tell(if ok {
            "Çalma listesi kaydedildi."
        } else {
            "Liste kaydedildi. Kapak yüklenemedi, tekrar dene."
        });
    }
    pub(super) fn edit_page(&mut self, c: &mut Canvas, w: i32) {
        let width = w - X - 32;
        let new = self.editor.draft.id.is_none() && matches!(self.view, View::Editor(None));
        c.text(
            Rect(X, 92, width, 43),
            if new {
                "Yeni çalma listesi"
            } else {
                "Listeyi düzenle"
            },
            28,
            700,
            INK,
        );
        if self.editor.ready {
            let cover = self
                .editor
                .draft
                .cover
                .as_ref()
                .or_else(|| self.covers.images.get(&self.editor.art));
            c.sleeve(X, 159, 158, cover);
            self.button(
                c,
                Rect(X, 326, 158, 36),
                "Kapak seç",
                false,
                Action::PickFile(false),
            );
            for (y, label, h) in [(149, "Liste adı", 44), (231, "Açıklama", 102)] {
                c.text(Rect(X + 181, y, width - 181, 25), label, 15, 600, DIM);
                c.round(Rect(X + 181, y + 28, width - 181, h), 10, INPUT);
            }
            c.text(
                Rect(X, 374, width, 27),
                if new {
                    "Yeni listeler gizli oluşturulur. Kapak kare olarak kırpılır."
                } else {
                    "Yalnızca yönetebildiğin listelerde değişiklik yapabilirsin."
                },
                14,
                400,
                DIM,
            );
            self.button(
                c,
                Rect(w - 185, 411, 153, 40),
                if self.editor.busy {
                    "Kaydediliyor…"
                } else if new {
                    "Oluştur"
                } else {
                    "Kaydet"
                },
                true,
                Action::Submit,
            );
        } else {
            c.text(
                Rect(X, 160, width, 32),
                if self.editor.busy {
                    "Yükleniyor…"
                } else {
                    "Liste okunamadı."
                },
                17,
                500,
                DIM,
            );
        }
        self.button(
            c,
            Rect(X, 411, 120, 40),
            "Listeler",
            false,
            Action::Go(View::Lists),
        );
    }
}
