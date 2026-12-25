use crate::draw::*;
use std::{fs, io, path::PathBuf};

pub const BLUE: u32 = 0x39dfff;
pub const ON_ACCENT: u32 = 0x1000000;
pub const ON_TEXT: u32 = 0x1000001;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MiniTheme {
    Classic,
    Dolphins,
    Spider,
    Winamp,
    Retro,
    Pixel,
    Gothic,
    Jdm,
}
impl MiniTheme {
    /// Every theme with its name in the settings file and on screen.
    pub const ALL: [(Self, &'static str, &'static str); 8] = [
        (Self::Classic, "classic", "Klasik"),
        (Self::Dolphins, "dolphins", "Yunuslar"),
        (Self::Spider, "spider", "Örümcek"),
        (Self::Winamp, "winamp", "Winamp"),
        (Self::Retro, "retrowave", "Retrowave"),
        (Self::Pixel, "pixel", "Piksel Bahçe"),
        (Self::Gothic, "gothic", "Gotik"),
        (Self::Jdm, "jdm", "JDM"),
    ];
    /// Colour of the mini player's display unless the user has chosen one.
    pub fn led(self, chosen: u32) -> u32 {
        match self {
            _ if chosen != BLUE => chosen,
            Self::Pixel => 0xa8e6cf,
            Self::Gothic => 0xe0a84e,
            Self::Jdm => 0x4fe3d0,
            _ => BLUE,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme(pub [u32; 4], pub MiniTheme, pub MiniTheme);

impl Default for Theme {
    fn default() -> Self {
        Self(
            [BG, GREEN, INK, BLUE],
            MiniTheme::Classic,
            MiniTheme::Classic,
        )
    }
}

pub fn mix(a: u32, b: u32, p: u32) -> u32 {
    let channel = |s: u32| ((((a >> s) & 255) * (100 - p) + ((b >> s) & 255) * p) / 100) << s;
    channel(16) | channel(8) | channel(0)
}

pub fn contrast(c: u32) -> u32 {
    if (c >> 16) * 299 + ((c >> 8) & 255) * 587 + (c & 255) * 114 > 145000 {
        NAV
    } else {
        0xffffff
    }
}

impl Theme {
    fn path() -> Option<PathBuf> {
        let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
        root.is_absolute()
            .then(|| root.join("Spotirust").join("theme.txt"))
    }
    fn parse(s: &str) -> Option<Self> {
        let mut parts = s.split_whitespace();
        let mut colors = [0; 4];
        for c in &mut colors {
            let part = parts.next()?;
            if part.len() != 6 || !part.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            *c = u32::from_str_radix(part, 16).ok()?;
        }
        let parse = |s: Option<&str>| {
            let s = s.unwrap_or("classic");
            Some(MiniTheme::ALL.iter().find(|t| t.1 == s)?.0)
        };
        let t = Self(colors, parse(parts.next())?, parse(parts.next())?);
        parts.next().is_none().then_some(t)
    }
    /// Palette of the main window. The fourth colour belongs to the mini
    /// player's display, so the main window always uses its default.
    pub fn main(mut self) -> Self {
        self.0[3] = BLUE;
        let palette = match self.2 {
            MiniTheme::Classic => return self,
            MiniTheme::Dolphins => [0x05182e, 0x42e3ff, 0xe2fbff],
            MiniTheme::Spider => [0x191f31, 0xff5266, 0xf0f5ff],
            MiniTheme::Winamp => [0x26263f, 0xacff43, 0xf7efd9],
            MiniTheme::Retro => [0x170d2e, 0xff5cb4, 0xfbeeff],
            MiniTheme::Pixel => [0x2b2640, 0xf4a6b7, 0xfff3e4],
            MiniTheme::Gothic => [0x120e16, 0xd93a48, 0xe8dfd0],
            MiniTheme::Jdm => [0x0d111c, 0xff6a1a, 0xeef3f8],
        };
        for (i, v) in palette.into_iter().enumerate() {
            if self.0[i] == Self::default().0[i] {
                self.0[i] = v
            }
        }
        self
    }
    pub fn load() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        Self::path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| Self::parse(&s))
            .unwrap_or_default()
    }
    pub fn save(self) -> io::Result<()> {
        if cfg!(test) {
            return Ok(());
        }
        let path = Self::path().ok_or(io::ErrorKind::NotFound)?;
        fs::create_dir_all(path.parent().unwrap())?;
        let mut data = self.0.map(|c| format!("{c:06X}")).join(" ");
        for t in [self.1, self.2] {
            let (_, name, _) = MiniTheme::ALL.iter().find(|a| a.0 == t).unwrap();
            data.push(' ');
            data.push_str(name);
        }
        fs::write(path, data)
    }
    pub fn color(self, c: u32) -> u32 {
        let [bg, accent, ink, led] = self.0;
        let surface = |percent| mix(bg, contrast(bg), percent);
        match c {
            BG => bg,
            GREEN => accent,
            INK => ink,
            0x8cff36 if led != BLUE => led,
            BLUE => led,
            ON_ACCENT => contrast(accent),
            ON_TEXT => contrast(ink),
            DIM if ink != INK || bg != BG => mix(ink, bg, 32),
            NAV | 0x101112 if bg != BG => mix(bg, 0, 19),
            PANEL | 0x292a2b if bg != BG => surface(6),
            INPUT if bg != BG => surface(10),
            HOVER | LINE if bg != BG => surface(15),
            0x444951 if bg != BG => surface(21),
            ACTIVE | 0x394038 if accent != GREEN || bg != BG => mix(bg, accent, 17),
            0xd6ff95 | 0xe1ffad | 0x718350 if accent != GREEN => mix(accent, 0xffffff, 24),
            0xb9faff if led != BLUE => mix(led, 0xffffff, 63),
            0x5294ad | 0x3397da | 0x127ab9 | 0x007acf if led != BLUE => mix(0, led, 64),
            0x165571 | 0x114365 | 0x405569 if led != BLUE => mix(0, led, 35),
            0x0b3049 | 0x0a3558 | 0x152033 if led != BLUE => mix(0, led, 22),
            0x03121e if led != BLUE => mix(0, led, 9),
            0x061c2e if led != BLUE => mix(0, led, 14),
            _ => c,
        }
    }
}

#[test]
fn four_independent_colors() {
    let t = Theme::parse("000001 334455 AABBCC FF0088").unwrap();
    assert_eq!(t.1, MiniTheme::Classic);
    assert_eq!(
        Theme::parse("000001 334455 AABBCC FF0088 spider")
            .unwrap()
            .1,
        MiniTheme::Spider
    );
    assert_eq!(
        Theme::parse("000001 334455 AABBCC FF0088 dolphins")
            .unwrap()
            .1,
        MiniTheme::Dolphins
    );
    assert_eq!(
        Theme::parse("000001 334455 AABBCC FF0088 retrowave winamp"),
        Some(Theme(t.0, MiniTheme::Retro, MiniTheme::Winamp))
    );
    assert_eq!([BG, GREEN, INK, BLUE].map(|c| t.color(c)), t.0);
    assert_ne!(t.color(0x0b3049), 0x0b3049);
    for (theme, name, _) in MiniTheme::ALL {
        let t = Theme::parse(&format!("000001 334455 AABBCC FF0088 {name} {name}")).unwrap();
        assert_eq!((t.1, t.2), (theme, theme));
        assert_eq!(theme.led(0xff0088), 0xff0088);
    }
    assert!(Theme::parse("000000 111111 222222 xyz").is_none());
    assert!(Theme::parse("FFFFFF").is_none());
}
