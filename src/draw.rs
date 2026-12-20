//! Small Win32 drawing layer. Each paint uses a single offscreen surface.
use crate::wide;
use std::{collections::HashMap, ptr::null_mut, sync::Arc};
use windows::core::{IUnknown, Interface};
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::{Gdi::*, GdiPlus::*},
    UI::Shell::SHCreateMemStream,
};

pub const BG: u32 = 0x141619;
pub const NAV: u32 = 0x0e1012;
pub const PANEL: u32 = 0x202328;
pub const HOVER: u32 = 0x30353b;
pub const INK: u32 = 0xf4f6f5;
pub const DIM: u32 = 0xa6abb3;
pub const GREEN: u32 = 0xc3f86c;
pub const ACTIVE: u32 = 0x283321;
pub const LINE: u32 = 0x34383e;
pub const INPUT: u32 = 0x292d32;
pub fn rgb(c: u32) -> u32 {
    c.swap_bytes() >> 8
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Rect(pub i32, pub i32, pub i32, pub i32);
impl Rect {
    pub fn contains(self, (x, y): (i32, i32)) -> bool {
        x >= self.0 && y >= self.1 && x < self.0 + self.2 && y < self.1 + self.3
    }
}
struct Image {
    data: Arc<[u8]>,
    _stream: IUnknown,
    image: *mut GpImage,
}
impl Image {
    fn new(data: Arc<[u8]>) -> Option<Self> {
        // GDI+ borrows the stream until GdipDisposeImage.
        unsafe {
            let stream = SHCreateMemStream(data.as_ptr(), data.len() as u32);
            if stream.is_null() {
                return None;
            }
            let owner = IUnknown::from_raw(stream);
            let mut image = null_mut();
            if GdipLoadImageFromStream(stream, &mut image) != 0 {
                return None;
            }
            Some(Self {
                data,
                _stream: owner,
                image,
            })
        }
    }
}
impl Drop for Image {
    fn drop(&mut self) {
        unsafe {
            GdipDisposeImage(self.image);
        }
    }
}
#[derive(Default)]
pub struct Resources {
    fonts: HashMap<(i32, i32), HFONT>,
    image: Option<Image>,
}
impl Resources {
    pub fn font(&mut self, size: i32, weight: i32) -> HFONT {
        *self.fonts.entry((size, weight)).or_insert_with(|| unsafe {
            let face = if weight == 0 {
                "Segoe MDL2 Assets"
            } else {
                "Segoe UI"
            };
            CreateFontW(
                -size,
                0,
                0,
                0,
                weight.max(400),
                0,
                0,
                0,
                DEFAULT_CHARSET.into(),
                0,
                0,
                CLEARTYPE_QUALITY.into(),
                0,
                wide(face).as_ptr(),
            )
        })
    }
    pub fn forget_image(&mut self) {
        self.image = None
    }
}
impl Drop for Resources {
    fn drop(&mut self) {
        for font in self.fonts.values() {
            unsafe {
                DeleteObject(*font);
            }
        }
    }
}
pub struct Canvas<'a> {
    dc: HDC,
    resources: &'a mut Resources,
    /// Opacity, 0..=1, applied by blending every color toward `backdrop`.
    pub fade: f32,
    /// Color that faded drawing blends into.
    pub backdrop: u32,
    /// Vertical offset added to everything drawn, for slide-in effects.
    pub dy: i32,
}
impl<'a> Canvas<'a> {
    pub unsafe fn paint(
        target: HDC,
        w: i32,
        h: i32,
        resources: &'a mut Resources,
        draw: impl FnOnce(&mut Canvas),
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        let dc = CreateCompatibleDC(target);
        let bmp = CreateCompatibleBitmap(target, w, h);
        if !dc.is_null() && !bmp.is_null() {
            let old = SelectObject(dc, bmp);
            SelectObject(dc, GetStockObject(DC_BRUSH));
            SelectObject(dc, GetStockObject(NULL_PEN));
            SetBkMode(dc, TRANSPARENT as i32);
            let mut c = Canvas {
                dc,
                resources,
                fade: 1.,
                backdrop: BG,
                dy: 0,
            };
            c.fill(Rect(0, 0, w, h), BG);
            draw(&mut c);
            BitBlt(target, 0, 0, w, h, dc, 0, 0, SRCCOPY);
            SelectObject(dc, old);
        }
        DeleteDC(dc);
        DeleteObject(bmp);
    }
    /// Runs `draw` with the given opacity and vertical offset, then restores
    /// the previous values.
    pub fn layer(&mut self, fade: f32, dy: i32, draw: impl FnOnce(&mut Self)) {
        let (old_fade, old_dy) = (self.fade, self.dy);
        self.fade = old_fade * fade.clamp(0., 1.);
        self.dy = old_dy + dy;
        draw(self);
        self.fade = old_fade;
        self.dy = old_dy;
    }
    fn tone(&self, color: u32) -> u32 {
        if self.fade >= 1. {
            color
        } else {
            crate::ui::mix(self.backdrop, color, self.fade)
        }
    }
    pub fn fill(&self, r: Rect, color: u32) {
        self.round(r, 0, color)
    }
    pub fn round(&self, Rect(x, y, w, h): Rect, r: i32, color: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let y = y + self.dy;
        unsafe {
            SetDCBrushColor(self.dc, rgb(self.tone(color)));
            if r == 0 {
                FillRect(
                    self.dc,
                    &RECT {
                        left: x,
                        top: y,
                        right: x + w,
                        bottom: y + h,
                    },
                    GetStockObject(DC_BRUSH),
                );
            } else {
                RoundRect(self.dc, x, y, x + w, y + h, r * 2, r * 2);
            }
        }
    }
    pub fn circle(&self, x: i32, y: i32, r: i32, color: u32) {
        unsafe {
            SetDCBrushColor(self.dc, rgb(self.tone(color)));
            let y = y + self.dy;
            Ellipse(self.dc, x - r, y - r, x + r, y + r);
        }
    }
    fn label(
        &mut self,
        Rect(x, y, w, h): Rect,
        text: &str,
        size: i32,
        weight: i32,
        color: u32,
        align: u32,
    ) {
        let value = wide(text);
        let y = y + self.dy;
        let mut rect = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        unsafe {
            SelectObject(self.dc, self.resources.font(size, weight));
            SetTextColor(self.dc, rgb(self.tone(color)));
            DrawTextW(
                self.dc,
                value.as_ptr(),
                -1,
                &mut rect,
                DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | align,
            );
        }
    }
    pub fn text(&mut self, r: Rect, text: &str, size: i32, weight: i32, color: u32) {
        self.label(r, text, size, weight, color, DT_LEFT)
    }
    pub fn center(&mut self, r: Rect, text: &str, size: i32, weight: i32, color: u32) {
        self.label(r, text, size, weight, color, DT_CENTER)
    }
    pub fn icon(&mut self, r: Rect, code: &str, size: i32, color: u32) {
        self.center(r, code, size, 0, color)
    }
    pub fn logo(&self, x: i32, y: i32) {
        for (i, h) in [12, 23, 32, 18, 10].into_iter().enumerate() {
            self.round(Rect(x + i as i32 * 6, y - h / 2, 4, h), 2, GREEN);
        }
    }
    pub fn sleeve(&mut self, x: i32, y: i32, s: i32, data: Option<&Arc<[u8]>>) {
        // Cover art cannot be blended, so it only appears once mostly opaque.
        if let Some(bytes) = data.filter(|_| self.fade > 0.6) {
            if self
                .resources
                .image
                .as_ref()
                .is_none_or(|i| !Arc::ptr_eq(&i.data, bytes))
            {
                self.resources.image = Image::new(bytes.clone());
            }
            if let Some(img) = &self.resources.image {
                unsafe {
                    let mut g = null_mut();
                    if GdipCreateFromHDC(self.dc, &mut g) == 0 {
                        GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
                        let ok = GdipDrawImageRectI(g, img.image, x, y + self.dy, s, s) == 0;
                        GdipDeleteGraphics(g);
                        if ok {
                            return;
                        }
                    }
                }
            }
        }
        // Original, procedural sleeve for the disconnected state.
        self.fill(Rect(x, y, s, s), 0xbdf570);
        self.circle(x + s * 64 / 100, y + s * 36 / 100, s * 24 / 100, 0xeeffc3);
        for i in 0..s {
            let t = i as f64 / s as f64;
            for (k, color) in [0x7cb46b, 0x497969, 0x28484c, 0x182939]
                .into_iter()
                .enumerate()
            {
                let f = k as f64;
                let v = 0.47
                    + f * 0.12
                    + 0.13 * (t * 5.0 + f * 1.4).sin()
                    + 0.04 * (t * 12.0 + f).cos();
                let height = ((1.0 - v) * s as f64) as i32;
                self.fill(Rect(x + i, y + s - height, 1, height), color)
            }
        }
        if s > 100 {
            self.text(
                Rect(x + 13, y + 9, s - 22, 22),
                "S P O T I R U S T",
                11,
                800,
                0x19302b,
            );
            self.logo(x + 14, y + s - 23)
        }
    }
}
