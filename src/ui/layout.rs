use super::*;
const SIDE: i32 = 204;
const X: i32 = 236;
fn clock(ms: u32) -> String {
    format!("{}:{:02}", ms / 60_000, ms / 1000 % 60)
}
fn go_search() -> Action {
    Action::Go(View::Search(String::new()))
}
fn open_spotify() -> Action {
    Action::Open("spotify:".into())
}
impl App {
    fn target(&mut self, r: Rect, action: Action) -> bool {
        self.targets.push((r, action));
        r.contains(self.mouse)
    }
    fn button(&mut self, c: &mut Canvas, r: Rect, label: &str, primary: bool, action: Action) {
        let hot = self.target(r, action);
        c.round(
            r,
            r.3 / 2,
            match (primary, hot) {
                (true, true) => 0xd6ff95,
                (true, false) => GREEN,
                (false, true) => 0x444951,
                _ => HOVER,
            },
        );
        c.center(r, label, 14, 600, if primary { NAV } else { INK });
    }
    pub(super) fn layout(&mut self, c: &mut Canvas, w: i32, h: i32) {
        self.targets.clear();
        if self.mini {
            self.controls(c, w, h, true);
        } else {
            self.sidebar(c, h);
            let title = match &self.view {
                View::Home => "Şimdi çalıyor",
                View::Liked => "Beğenilen şarkılar",
                View::Lists => "Çalma listeleri",
                View::Soloist => "Soloist",
                View::Account => "Spotify bağlantısı",
                View::Search(_) => "Ara",
                View::Playlist(_, name) => name,
            };
            let lists = self.connected && self.view == View::Lists;
            c.text(
                Rect(X, 22, w - X - if lists { 360 } else { 218 }, 44),
                title,
                30,
                700,
                INK,
            );
            if lists {
                self.button(
                    c,
                    Rect(w - 348, 27, 78, 35),
                    "Liste",
                    !self.grid,
                    Action::Grid(false),
                );
                self.button(
                    c,
                    Rect(w - 264, 27, 84, 35),
                    "Izgara",
                    self.grid,
                    Action::Grid(true),
                );
            }
            self.button(
                c,
                Rect(w - 164, 27, 132, 35),
                "Mini oynatıcı",
                false,
                Action::Mini,
            );
            match self.view {
                View::Home => self.home(c, w, h),
                View::Soloist => self.soloist(c, w),
                View::Account => self.account(c, w),
                _ => self.library(c, w, h),
            }
            self.controls(c, w, h, false);
        }
        if let Some((text, _)) = &self.notice {
            let r = if self.mini {
                Rect(4, 0, w - 8, 30)
            } else {
                Rect(X, h - 151, w - X - 32, 39)
            };
            c.round(r, 9, 0x394038);
            c.center(r, text, 14, 600, INK);
        }
    }

    fn sidebar(&mut self, c: &mut Canvas, h: i32) {
        c.fill(Rect(0, 0, SIDE, h - 98), NAV);
        c.logo(24, 44);
        c.text(Rect(62, 21, 137, 44), "Spotirust", 25, 700, INK);
        c.text(Rect(24, 93, 156, 20), "M Ü Z İ K", 11, 700, DIM);
        for (i, (glyph, label, view)) in [
            ("\u{e768}", "Şimdi çalıyor", View::Home),
            ("\u{e721}", "Ara", View::Search(String::new())),
            ("\u{eb51}", "Beğenilenler", View::Liked),
            ("\u{e8fd}", "Çalma listeleri", View::Lists),
            ("\u{e77b}", "Hesap", View::Account),
            ("\u{e7f6}", "Soloist", View::Soloist),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 124 + i as i32 * 48;
            let r = Rect(12, y, SIDE - 24, 43);
            let selected = self.view == view
                || matches!(
                    (&self.view, &view),
                    (View::Search(_), View::Search(_)) | (View::Playlist(..), View::Lists)
                );
            let hot = self.target(r, Action::Go(view));
            if selected || hot {
                c.round(r, 10, if selected { ACTIVE } else { PANEL });
            }
            let color = if selected {
                GREEN
            } else if hot {
                INK
            } else {
                DIM
            };
            c.icon(Rect(20, y, 32, 43), glyph, 18, color);
            c.text(Rect(60, y, 126, 43), label, 15, 600, color);
        }
        if h > 672 {
            c.text(Rect(24, h - 238, 160, 25), "Ctrl + K     Ara", 13, 400, DIM);
            c.text(
                Rect(24, h - 214, 160, 25),
                "Ctrl + M    Mini oynatıcı",
                13,
                400,
                DIM,
            );
        }
        c.fill(Rect(20, h - 183, SIDE - 40, 1), LINE);
        let active = self.solo.mode.paired() || self.connected || self.player.is_some();
        c.circle(29, h - 155, 4, if active { GREEN } else { DIM });
        c.text(
            Rect(44, h - 168, 145, 24),
            if self.solo.enabled() {
                "Soloist"
            } else if self.connected {
                "Spotify Connect"
            } else {
                "Yerel mod"
            },
            14,
            600,
            INK,
        );
        let r = Rect(24, h - 143, 164, 26);
        let hot = self.target(
            r,
            Action::Go(if self.solo.enabled() {
                View::Soloist
            } else {
                View::Account
            }),
        );
        c.text(
            r,
            if self.solo.enabled() {
                self.solo.mode.label()
            } else if self.connected {
                if self.profile.is_empty() {
                    "Bağlantıyı yönet"
                } else {
                    &self.profile
                }
            } else {
                "Spotify hesabını bağla"
            },
            13,
            400,
            if hot { INK } else { GREEN },
        );
    }

    fn home(&mut self, c: &mut Canvas, w: i32, h: i32) {
        let width = w - X - 32;
        let y = 87;
        let hero = if h < 650 { 224 } else { 266 };
        c.round(Rect(X, y, width, hero), 18, PANEL);
        let side = hero - 52;
        let bx = X + 26;
        let cy = y + hero / 2;
        let disc_x = bx + side - 42;
        for i in (1..=side / 2 - 5).rev() {
            c.circle(disc_x, cy, i, if i % 6 == 0 { 0x33373b } else { 0x111315 });
        }
        c.circle(disc_x, cy, side / 5, 0x718350);
        let p = self.player.clone();
        c.sleeve(bx, y + 26, side, p.as_ref().and_then(|v| v.cover.as_ref()));
        let tx = disc_x + side / 2 + 26;
        let tw = w - 56 - tx;
        let status = match &p {
            Some(p) if p.playing => "Ç A L I Y O R",
            Some(_) => "D U R A K L A T I L D I",
            None => "S P O T I R U S T",
        };
        c.text(Rect(tx, cy - 90, tw, 23), status, 12, 700, GREEN);
        let (title, artist, album) = if let Some(p) = &p {
            (
                p.item.title.as_str(),
                p.item.artist.as_str(),
                p.item.album.as_str(),
            )
        } else if self.solo.enabled() {
            (
                self.solo.mode.label(),
                "Spotify Soloist",
                if self.solo.mode.paired() {
                    "Bir bağlantı yapıştır veya şarkı ara."
                } else {
                    "Kurulumu Soloist ekranında tamamla."
                },
            )
        } else if self.connected {
            (
                "Müziğini başlat",
                "Spotify Connect",
                "Bir cihazda oynatmayı başlat.",
            )
        } else {
            (
                "Bilgisayarında çal",
                "Spotify masaüstünü kapatabilirsin.",
                "Soloist kurulumu için Premium gerekir.",
            )
        };
        c.text(
            Rect(tx, cy - 62, tw, 46),
            title,
            if tw < 330 { 27 } else { 34 },
            700,
            INK,
        );
        c.text(Rect(tx, cy - 13, tw, 26), artist, 18, 600, INK);
        c.text(Rect(tx, cy + 16, tw, 24), album, 15, 400, DIM);
        let action = if self.solo.enabled() || (p.is_none() && !self.connected) {
            Action::Go(View::Soloist)
        } else {
            match p {
                Some(v) if !v.item.uri.is_empty() => Action::Open(v.item.uri),
                Some(v) => Action::Item(v.item),
                None => open_spotify(),
            }
        };
        self.button(
            c,
            Rect(tx, cy + 57, 148, 37),
            if self.solo.enabled() {
                "Soloist ayarları"
            } else if self.player.is_none() && !self.connected {
                "Soloist’i kur"
            } else if self.player.is_none() {
                "Spotify’ı aç"
            } else if self.connected {
                "Spotify’da aç"
            } else {
                "Spotify’da ara"
            },
            true,
            action,
        );
        self.button(
            c,
            Rect(tx + 159, cy + 57, 81, 37),
            "Ara",
            false,
            go_search(),
        );

        let top = y + hero + 23;
        if self.history.len() > 1 {
            c.text(
                Rect(X, top, width, 30),
                "Bu oturumda dinlediklerin",
                20,
                650,
                INK,
            );
            self.rows(c, w, h, top + 41, true);
        } else {
            c.text(Rect(X, top, width, 30), "Hızlı erişim", 20, 650, INK);
            let slot = (width - 24) / 3;
            for (i, (glyph, title, action, color)) in [
                (
                    "\u{eb51}",
                    "Beğenilenler",
                    Action::Go(View::Liked),
                    0xf2b1c6,
                ),
                (
                    "\u{e8fd}",
                    "Çalma listeleri",
                    Action::Go(View::Lists),
                    0xb8b7ff,
                ),
                ("\u{e721}", "Müzik ara", go_search(), GREEN),
            ]
            .into_iter()
            .enumerate()
            {
                let x = X + i as i32 * (slot + 12);
                let r = Rect(x, top + 45, slot, (h - top - 160).clamp(68, 108));
                let hot = self.target(r, action);
                c.round(r, 13, if hot { HOVER } else { PANEL });
                c.icon(Rect(x + 13, r.1, 28, r.3), glyph, 21, color);
                c.text(Rect(x + 51, r.1, slot - 56, r.3), title, 15, 600, INK);
            }
        }
    }
    fn soloist(&mut self, c: &mut Canvas, w: i32) {
        let tx = X + 24;
        let width = w - X - 32;
        let tw = width - 48;
        let mode = self.solo.mode;
        c.round(Rect(X, 84, width, 354), 16, PANEL);
        if matches!(mode, Mode::Off | Mode::Failed) {
            c.text(
                Rect(tx, 99, tw, 30),
                "Spotify masaüstü kapalıyken dinle",
                21,
                700,
                INK,
            );
            let busy = self.download.is_some();
            let automatic = self.installed_digest.is_some();
            let instruction = if busy {
                "1. Soloist paketi Spotify’dan alınıyor. Pencereyi açık tut."
            } else if automatic {
                "1. Soloist kuruldu ve seçildi. Şimdi anahtarını girebilirsin."
            } else if self.solo.path.is_some() {
                "1. Bilgisayarındaki soloist.exe seçildi."
            } else {
                "1. Soloist’i Spotify’dan otomatik indir veya bilgisayarından seç."
            };
            c.text(
                Rect(tx, 132, tw, 25),
                instruction,
                15,
                400,
                if !busy && self.solo.path.is_some() {
                    GREEN
                } else {
                    DIM
                },
            );
            if busy {
                c.round(Rect(tx, 166, tw - 146, 36), 16, ACTIVE);
                c.center(
                    Rect(tx, 166, tw - 146, 36),
                    &self.download_status,
                    14,
                    600,
                    GREEN,
                );
            } else {
                self.button(
                    c,
                    Rect(tx, 166, 145, 36),
                    if automatic {
                        "Tekrar indir"
                    } else {
                        "İndir ve kur"
                    },
                    !automatic,
                    Action::InstallSoloist,
                );
                self.button(
                    c,
                    Rect(tx + 156, 166, 118, 36),
                    "Dosya seç",
                    false,
                    Action::SelectSoloist,
                );
            }
            self.button(
                c,
                Rect(w - 192, 166, 136, 36),
                "Resmî sayfa",
                false,
                Action::Open(soloist::DOWNLOAD.into()),
            );
            c.fill(Rect(tx, 218, tw, 1), LINE);
            c.text(
                Rect(tx, 231, tw - 157, 30),
                "2. Premium hesabınla Soloist API anahtarı oluştur.",
                15,
                600,
                INK,
            );
            self.button(
                c,
                Rect(w - 205, 228, 149, 33),
                "Anahtar oluştur",
                false,
                Action::Open(soloist::KEY_PAGE.into()),
            );
            c.round(Rect(tx, 275, tw - 176, 44), 9, INPUT);
            self.button(
                c,
                Rect(w - 220, 275, 164, 44),
                "Kaydet ve başlat",
                true,
                Action::Submit,
            );
            c.text(
                Rect(tx, 329, tw, 22),
                "Anahtar Windows Kimlik Bilgileri Yöneticisi’ne kaydedilir.",
                14,
                400,
                DIM,
            );
            c.text(
                Rect(tx, 350, tw, 22),
                "Soloist, Spotirust ile birlikte başlar ve kapanır.",
                14,
                400,
                DIM,
            );
            if self.solo.saved && !busy {
                self.button(
                    c,
                    Rect(tx, 386, 142, 36),
                    "Yeniden dene",
                    false,
                    Action::RetrySoloist,
                );
            }
            if mode == Mode::Failed && !busy {
                self.button(
                    c,
                    Rect(tx + 154, 386, 172, 36),
                    if self.solo.saved {
                        "Kaydı kaldır"
                    } else {
                        "Yerel moda dön"
                    },
                    false,
                    Action::DisableSoloist,
                );
            } else {
                c.text(
                    Rect(tx, 384, tw, 35),
                    "3. Telefonda Spotify’ın cihaz listesinden Spotirust’ı seç.",
                    15,
                    600,
                    GREEN,
                );
            }
        } else {
            let paired = mode.paired();
            c.logo(tx, 132);
            c.text(
                Rect(tx + 44, 108, tw - 48, 45),
                mode.label(),
                24,
                700,
                GREEN,
            );
            let (first, second, third) = match mode {
                Mode::Starting => (
                    "Soloist arka planda başlatılıyor.",
                    "İlk açılışta cihazı telefonundan eşleştireceksin.",
                    "",
                ),
                Mode::Pairing => (
                    "1. Telefon ve bilgisayar aynı yerel ağda olsun.",
                    "2. Telefonunda Spotify’ı aç ve cihaz listesinden Spotirust’ı seç.",
                    "3. Eşleştirme bitince telefonundaki uygulamayı kapatabilirsin.",
                ),
                _ => (
                    "Müzik bu bilgisayarın varsayılan ses çıkışından çalar.",
                    "Ara ekranına Spotify parça, albüm veya liste bağlantısı yapıştır.",
                    "Metin araması ve kitaplık için Hesap bölümünden giriş yap.",
                ),
            };
            for (i, line) in [first, second, third].into_iter().enumerate() {
                c.text(Rect(tx, 171 + i as i32 * 36, tw, 32), line, 16, 400, INK);
            }
            if paired {
                self.button(
                    c,
                    Rect(tx, 292, 182, 39),
                    "Bağlantıdan çal",
                    true,
                    go_search(),
                );
                self.button(
                    c,
                    Rect(tx + 194, 292, 160, 39),
                    if self.connected {
                        "Kitaplığa git"
                    } else {
                        "Hesabı bağla"
                    },
                    false,
                    Action::Go(if self.connected {
                        View::Lists
                    } else {
                        View::Account
                    }),
                );
            }
            c.fill(Rect(tx, 350, tw, 1), LINE);
            if self.solo.saved {
                self.button(
                    c,
                    Rect(tx, 373, 224, 39),
                    "Durdur ve anahtarı unut",
                    false,
                    Action::DisableSoloist,
                );
                c.text(
                    Rect(tx + 238, 373, tw - 238, 39),
                    "Soloist eşleştirmesi korunur.",
                    14,
                    400,
                    DIM,
                );
            }
        }
        if !self.solo.problem.is_empty() {
            c.text(
                Rect(X, 445, width, 28),
                &self.solo.problem,
                14,
                600,
                0xffbd91,
            );
        }
    }
    fn account(&mut self, c: &mut Canvas, w: i32) {
        let inner = w - X - 32;
        c.round(Rect(X, 87, inner, 346), 17, PANEL);
        let tx = X + 25;
        let tw = inner - 50;
        if self.connected {
            c.text(
                Rect(tx, 112, tw, 36),
                if self.profile.is_empty() {
                    "Spotify Connect etkin"
                } else {
                    &self.profile
                },
                23,
                700,
                GREEN,
            );
            c.text(
                Rect(tx, 163, tw, 28),
                if self.solo.enabled() {
                    "Kitaplık bağlı. Oynatmayı Soloist yönetiyor."
                } else {
                    "Müzik, Spotify’daki etkin cihazında çalar."
                },
                16,
                400,
                INK,
            );
            c.text(
                Rect(tx, 197, tw, 28),
                if self.saved {
                    "Hesabın bu bilgisayarda kayıtlı. Bağlantıyı kesersen kayıt silinir."
                } else {
                    "Oturum kaydedilemedi. Sonraki açılışta tekrar giriş yapman gerekebilir."
                },
                15,
                400,
                DIM,
            );
            self.button(
                c,
                Rect(tx, 270, 177, 40),
                "Bağlantıyı kes",
                false,
                Action::Send(Command::Logout),
            );
        } else if self.restoring || self.retry_at.is_some() {
            c.text(
                Rect(tx, 112, tw, 36),
                if self.profile.is_empty() {
                    "Kayıtlı Spotify hesabı"
                } else {
                    &self.profile
                },
                23,
                700,
                INK,
            );
            c.text(
                Rect(tx, 163, tw, 28),
                if self.restoring {
                    "Oturum açılıyor…"
                } else {
                    "Spotify’a ulaşılamadı. 30 saniye içinde yeniden denenecek."
                },
                15,
                400,
                DIM,
            );
            if !self.restoring {
                self.button(
                    c,
                    Rect(tx, 239, 165, 40),
                    "Yeniden dene",
                    true,
                    Action::Send(Command::Restore),
                );
                self.button(
                    c,
                    Rect(tx + 180, 239, 180, 40),
                    "Bağlantıyı kes",
                    false,
                    Action::Send(Command::Logout),
                );
            }
        } else if self.login {
            c.text(Rect(tx, 114, tw, 39), "Tarayıcıda giriş yap", 24, 700, INK);
            c.text(
                Rect(tx, 163, tw, 28),
                "Spotify izinlerini onayladığında bu pencere otomatik güncellenir.",
                15,
                400,
                DIM,
            );
            self.button(c, Rect(tx, 239, 110, 40), "İptal et", false, Action::Cancel);
        } else {
            c.text(Rect(tx, 106, tw, 36), "Hesabını bağla", 23, 700, INK);
            c.text(Rect(tx,150,tw,24),"Kitaplık ve cihaz kontrolü için Spotify Premium ve bir Web API uygulaması gerekir.",15,400,DIM);
            c.text(Rect(tx, 190, tw, 23), "Spotify Client ID", 14, 600, INK);
            c.round(Rect(tx, 221, w - 456, 45), 9, INPUT);
            self.button(
                c,
                Rect(w - 181, 221, 122, 45),
                "Bağlan",
                true,
                Action::Submit,
            );
            c.text(
                Rect(tx, 284, tw, 26),
                "Spotify Dashboard’da Redirect URI olarak bu adresi ekle",
                15,
                400,
                DIM,
            );
            c.text(Rect(tx, 312, tw, 27), auth::REDIRECT, 17, 600, GREEN);
            self.button(
                c,
                Rect(tx, 369, 194, 39),
                "Dashboard’u aç",
                false,
                Action::Open("https://developer.spotify.com/dashboard".into()),
            );
            c.text(
                Rect(tx + 211, 369, tw - 211, 39),
                "Bu Windows hesabında oturumun hatırlanır.",
                14,
                400,
                DIM,
            );
        }
        c.text(
            Rect(X, 448, inner, 26),
            if self.solo.enabled() {
                "Soloist anahtarı ayrı tutulur. Buraya Web API Client ID değerini gir."
            } else {
                "Yerel modda Windows’taki Spotify uygulamasını giriş yapmadan kontrol edebilirsin."
            },
            14,
            400,
            DIM,
        );
    }

    fn library(&mut self, c: &mut Canvas, w: i32, h: i32) {
        let width = w - X - 32;
        let search = matches!(self.view, View::Search(_));
        let mut top = 92;
        if search {
            c.round(Rect(X, 95, width - 148, 46), 12, INPUT);
            self.button(
                c,
                Rect(w - 168, 95, 136, 46),
                if self.solo.enabled() && !self.connected {
                    "Bağlantıdan çal"
                } else if self.connected {
                    "Ara"
                } else {
                    "Spotify’da ara"
                },
                true,
                Action::Submit,
            );
            top = 164;
            if !self.connected || matches!(&self.view,View::Search(q) if q.is_empty()) {
                c.text(
                    Rect(X, top, width, 30),
                    if self.solo.enabled() {
                        if self.connected {
                            "Şarkı ara veya bir Spotify bağlantısı yapıştırıp Enter’a bas."
                        } else {
                            "Parça, albüm veya liste bağlantısını yapıştırıp Enter’a bas."
                        }
                    } else if self.connected {
                        "Şarkı veya sanatçı adı yazıp Enter’a bas."
                    } else {
                        "Yerel modda arama sonuçları Spotify uygulamasında açılır."
                    },
                    16,
                    400,
                    DIM,
                );
                if self.connected {
                    return;
                }
                top += 51;
            }
        }
        if !self.connected {
            c.round(Rect(X, top, width, 174), 15, PANEL);
            c.text(
                Rect(X + 22, top + 17, width - 40, 35),
                "Spotify kitaplığını bağla",
                22,
                700,
                INK,
            );
            c.text(
                Rect(X + 22, top + 56, width - 40, 30),
                "Uygulama içinde arama yapmak ve listelerini görmek için hesabını bağla.",
                15,
                400,
                DIM,
            );
            self.button(
                c,
                Rect(X + 22, top + 109, 160, 40),
                "Hesabı bağla",
                true,
                Action::Go(View::Account),
            );
            if !search && !self.solo.enabled() {
                let uri = if self.view == View::Liked {
                    "spotify:collection:tracks"
                } else {
                    "spotify:collection:playlists"
                };
                self.button(
                    c,
                    Rect(X + 196, top + 109, 148, 40),
                    "Spotify’da aç",
                    false,
                    Action::Open(uri.into()),
                );
            }
            return;
        }
        if matches!(self.view, View::Playlist(..)) {
            self.button(
                c,
                Rect(X, top, 156, 34),
                "‹   Çalma listeleri",
                false,
                Action::Go(View::Lists),
            );
            top += 50;
        }
        if self.loading {
            c.text(Rect(X, top, width, 40), "Yükleniyor…", 16, 400, DIM);
            return;
        }
        if self.items.is_empty() {
            c.text(
                Rect(X, top, width, 40),
                "Bu sayfada gösterilecek sonuç yok.",
                16,
                400,
                DIM,
            );
        }
        if self.view == View::Lists && self.grid {
            self.playlist_grid(c, w, h, top);
        } else {
            self.rows(c, w, h, top, false);
        }
        if self.offset > 0 {
            self.button(
                c,
                Rect(X, h - 153, 108, 36),
                "‹  Önceki",
                false,
                Action::Page(self.offset.saturating_sub(LIMIT)),
            )
        }
        c.center(
            Rect(X + 110, h - 153, width - 220, 36),
            &format!("Sayfa {}", self.offset / LIMIT + 1),
            14,
            400,
            DIM,
        );
        if self.more {
            self.button(
                c,
                Rect(w - 140, h - 153, 108, 36),
                "Sonraki  ›",
                false,
                Action::Page(self.offset + LIMIT),
            )
        }
    }
    fn scrollbar(&mut self, c: &Canvas, w: i32, y: i32, height: i32, count: usize) {
        self.scroll = self.scroll.min(count.saturating_sub(self.capacity));
        if self.capacity < count {
            let handle = height * self.capacity as i32 / count as i32;
            let pos = (height - handle) * self.scroll as i32 / (count - self.capacity) as i32;
            c.round(Rect(w - 20, y, 4, height), 2, PANEL);
            c.round(Rect(w - 20, y + pos, 4, handle), 2, DIM);
        }
    }
    fn playlist_cover(&self, c: &mut Canvas, item: &Item, x: i32, y: i32, size: i32) {
        if !c.artwork(x, y, size, self.covers.images.get(&item.art)) {
            let r = Rect(x, y, size, size);
            c.round(r, 6, ACTIVE);
            c.icon(r, "\u{e8fd}", size / 2, GREEN);
        }
    }
    fn playlist_grid(&mut self, c: &mut Canvas, w: i32, h: i32, y: i32) {
        let width = w - X - 32;
        let height = h - 162 - y;
        let cols = ((width + 12) / 150).max(1);
        self.scroll = self.scroll * self.columns / cols as usize;
        self.columns = cols as usize;
        let pitch = (width + 12) / cols;
        self.capacity = (height / 168).max(1) as usize;
        let stride = (height / self.capacity as i32).min(pitch + 38);
        let side = (pitch - 32).min(stride - 70).max(1);
        self.scrollbar(c, w, y, height, self.items.len().div_ceil(self.columns));
        let start = self.scroll * self.columns;
        for i in 0..(self.capacity * self.columns).min(self.items.len() - start) {
            let item = self.items[start + i].clone();
            let left = X + i as i32 % cols * pitch;
            let top = y + i as i32 / cols * stride;
            let card = Rect(left, top, pitch - 12, stride - 10);
            let hot = self.target(card, Action::Item(item.clone()));
            c.round(card, 10, if hot { HOVER } else { PANEL });
            self.playlist_cover(c, &item, left + (card.2 - side) / 2, top + 9, side);
            c.text(
                Rect(left + 10, top + side + 12, card.2 - 20, 22),
                &item.title,
                15,
                600,
                INK,
            );
            c.text(
                Rect(left + 10, top + side + 34, card.2 - 20, 20),
                &item.artist,
                13,
                400,
                DIM,
            );
        }
    }
    fn rows(&mut self, c: &mut Canvas, w: i32, h: i32, y: i32, history: bool) {
        let height = h - if history { 112 } else { 162 } - y;
        self.capacity = (height / 56).max(1) as usize;
        self.scrollbar(
            c,
            w,
            y,
            height,
            if history {
                self.history.len().saturating_sub(1)
            } else {
                self.items.len()
            },
        );
        let width = w - X - 32;
        let data = if history {
            &self.history[1..]
        } else {
            &self.items[..]
        };
        let rows = data
            .iter()
            .skip(self.scroll)
            .take(self.capacity)
            .cloned()
            .collect::<Vec<_>>();
        for (i, item) in rows.into_iter().enumerate() {
            let yy = y + i as i32 * 56;
            let r = Rect(X, yy, width, 54);
            let hot = self.target(r, Action::Item(item.clone()));
            if hot {
                c.round(r, 9, HOVER)
            }
            let current = self.player.as_ref().is_some_and(|p| p.item == item);
            if self.view == View::Lists {
                self.playlist_cover(c, &item, X + 4, yy + 5, 44);
                c.text(
                    Rect(X + 62, yy + 3, width - 112, 24),
                    &item.title,
                    16,
                    600,
                    INK,
                );
                c.text(
                    Rect(X + 62, yy + 27, width - 112, 22),
                    &item.artist,
                    14,
                    400,
                    DIM,
                );
                c.icon(
                    Rect(w - 78, yy, 46, 54),
                    "\u{e76c}",
                    14,
                    if hot { GREEN } else { DIM },
                );
                continue;
            }
            if hot || current {
                c.icon(Rect(X, yy, 43, 54), "\u{e768}", 15, GREEN);
            } else {
                c.center(
                    Rect(X, yy, 43, 54),
                    &format!("{:02}", self.offset as usize + self.scroll + i + 1),
                    14,
                    400,
                    DIM,
                );
            }
            c.text(
                Rect(X + 50, yy + 3, width / 2 - 18, 24),
                &item.title,
                16,
                600,
                if current { GREEN } else { INK },
            );
            c.text(
                Rect(X + 50, yy + 27, width / 2 - 18, 22),
                &item.artist,
                14,
                400,
                DIM,
            );
            c.text(
                Rect(X + width / 2 + 52, yy, width / 2 - 133, 54),
                &item.album,
                14,
                400,
                DIM,
            );
            if item.duration > 0 {
                c.center(
                    Rect(w - 98, yy, 60, 54),
                    &clock(item.duration),
                    14,
                    400,
                    DIM,
                );
            } else {
                c.icon(Rect(w - 98, yy, 60, 54), "\u{e76c}", 14, DIM);
            }
        }
    }
    fn controls(&mut self, c: &mut Canvas, w: i32, h: i32, mini: bool) {
        let y = if mini { 0 } else { h - 98 };
        let p = self.player.clone().unwrap_or_default();
        let active = self.player.is_some();
        c.fill(Rect(0, y, w, h - y), NAV);
        c.fill(Rect(0, y, w, 1), LINE);
        c.sleeve(20, y + 21, 54, p.cover.as_ref());
        let cx = if mini { w - 147 } else { w / 2 };
        let nw = if mini { cx - 183 } else { cx - 290 };
        c.text(
            Rect(88, y + 23, nw, 23),
            if active { &p.item.title } else { "Spotirust" },
            16,
            600,
            INK,
        );
        c.text(
            Rect(88, y + 48, nw, 22),
            if active {
                &p.item.artist
            } else {
                if self.solo.enabled() {
                    self.solo.mode.label()
                } else {
                    "Spotify bekleniyor"
                }
            },
            14,
            400,
            DIM,
        );
        let cy = y + if mini { 44 } else { 34 };
        for (delta, icon, cmd) in [
            (-54, "\u{e892}", Command::Previous),
            (
                0,
                if p.playing { "\u{e769}" } else { "\u{e768}" },
                Command::Toggle,
            ),
            (54, "\u{e893}", Command::Next),
        ] {
            let r = Rect(cx + delta - 21, cy - 21, 42, 42);
            let hot = self.target(
                r,
                if !active && !self.connected && !self.solo.enabled() {
                    open_spotify()
                } else {
                    Action::Send(cmd)
                },
            );
            if delta == 0 {
                c.circle(cx, cy, if hot { 23 } else { 21 }, GREEN)
            } else if hot {
                c.circle(cx + delta, cy, 19, HOVER)
            }
            c.icon(r, icon, 18, if delta == 0 { NAV } else { INK });
        }
        let pos = p.progress(self.updated);
        let duration = p.item.duration;
        let span = if mini {
            w - 40
        } else {
            (w * 32 / 100).min(500)
        };
        let start = if mini { 20 } else { cx - span / 2 };
        let py = if mini { h - 12 } else { y + 74 };
        c.round(Rect(start, py - 2, span, 4), 2, LINE);
        if duration != 0 {
            let hot = self.target(Rect(start, py - 9, span, 18), Action::Seek);
            let n = (span as i64 * pos as i64 / duration as i64) as i32;
            c.round(Rect(start, py - 2, n, 4), 2, GREEN);
            if hot {
                c.circle(start + n, py, 5, GREEN)
            }
        }
        if mini {
            let r = Rect(w - 56, y + 23, 42, 42);
            let hot = self.target(r, Action::Mini);
            c.icon(r, "\u{e740}", 18, if hot { GREEN } else { DIM });
        } else {
            c.center(Rect(start - 54, py - 12, 50, 24), &clock(pos), 13, 400, DIM);
            c.center(
                Rect(start + span + 4, py - 12, 50, 24),
                &clock(duration),
                13,
                400,
                DIM,
            );
            let end = w - 185;
            c.icon(Rect(end, y + 21, 25, 30), "\u{e7f4}", 17, DIM);
            c.text(
                Rect(end + 33, y + 21, 142, 30),
                if active { &p.device } else { "Etkin cihaz yok" },
                14,
                600,
                INK,
            );
            if let Some(volume) = p.volume {
                let _ = self.target(Rect(end + 33, y + 54, 117, 21), Action::Volume);
                c.round(Rect(end + 33, y + 63, 117, 4), 2, LINE);
                c.round(
                    Rect(end + 33, y + 63, (117 * volume.min(100) / 100) as i32, 4),
                    2,
                    GREEN,
                );
            } else {
                let r = Rect(end + 33, y + 50, 145, 24);
                let hot = self.target(
                    r,
                    if self.solo.enabled() {
                        Action::Go(View::Soloist)
                    } else {
                        open_spotify()
                    },
                );
                c.text(
                    r,
                    if self.solo.enabled() {
                        "Soloist"
                    } else {
                        "Spotify’ı aç"
                    },
                    13,
                    400,
                    if hot { GREEN } else { DIM },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats_track_time() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(189999), "3:09");
    }
}
