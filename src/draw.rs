//! Small Win32 drawing layer. Each paint uses a single offscreen surface.
use crate::wide;
use std::{collections::HashMap, ptr::null_mut, sync::Arc};
use windows::core::{IUnknown, Interface};
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::{Gdi::*, GdiPlus::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Shell::SHCreateMemStream,
        WindowsAndMessaging::{DestroyIcon, DrawIconEx, LoadImageW, DI_NORMAL, HICON, IMAGE_ICON},
    },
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
#[derive(Clone, Copy)]
pub struct Scale(pub i32);
impl Scale {
    pub fn px(self, v: i32) -> i32 {
        (v * self.0 + 48).div_euclid(96)
    }
    pub fn logical(self, v: i32) -> i32 {
        (v * 96 + self.0 / 2).div_euclid(self.0)
    }
    pub fn rect(self, Rect(x, y, w, h): Rect) -> Rect {
        let (left, top) = (self.px(x), self.px(y));
        Rect(left, top, self.px(x + w) - left, self.px(y + h) - top)
    }
}
impl Rect {
    pub fn contains(self, (x, y): (i32, i32)) -> bool {
        x >= self.0 && y >= self.1 && x < self.0 + self.2 && y < self.1 + self.3
    }
}
mod animation;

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
pub fn jpeg_cover(data: Arc<[u8]>) -> Option<Arc<[u8]>> {
    use windows::Win32::System::Com::{IStream, STREAM_SEEK_SET};
    let source = Image::new(data)?;
    unsafe {
        let (mut w, mut h) = (0, 0);
        if GdipGetImageWidth(source.image, &mut w) != 0
            || GdipGetImageHeight(source.image, &mut h) != 0
            || w.saturating_mul(h) > 48000000
            || w.min(h) == 0
        {
            return None;
        }
        let side = w.min(h) as i32;
        let jpeg = windows_sys::core::GUID::from_u128(0x557cf401_1a04_11d3_9a73_0000f81ef32e);
        for size in [640, 512, 384] {
            let raw = SHCreateMemStream(std::ptr::null(), 0);
            if raw.is_null() {
                return None;
            }
            let stream = IStream::from_raw(raw);
            let mut bitmap = null_mut();
            if GdipCreateBitmapFromScan0(size, size, 0, 0x26200a, null_mut(), &mut bitmap) != 0 {
                return None;
            }
            let mut g = null_mut();
            if GdipGetImageGraphicsContext(bitmap.cast(), &mut g) != 0 {
                GdipDisposeImage(bitmap.cast());
                return None;
            }
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            let drawn = GdipDrawImageRectRectI(
                g,
                source.image,
                0,
                0,
                size,
                size,
                (w as i32 - side) / 2,
                (h as i32 - side) / 2,
                side,
                side,
                UnitPixel,
                null_mut(),
                0,
                null_mut(),
            );
            GdipDeleteGraphics(g);
            let saved = GdipSaveImageToStream(bitmap.cast(), raw, &jpeg, std::ptr::null());
            GdipDisposeImage(bitmap.cast());
            if drawn != 0 || saved != 0 {
                return None;
            }
            stream.Seek(0, STREAM_SEEK_SET, None).ok()?;
            let mut bytes = vec![0u8; 192 * 1024 + 1];
            let mut read = 0;
            stream
                .Read(
                    bytes.as_mut_ptr().cast(),
                    bytes.len() as u32,
                    Some(&mut read),
                )
                .ok()
                .ok()?;
            if read > 0 && read < bytes.len() as u32 {
                bytes.truncate(read as usize);
                return Some(bytes.into());
            }
        }
    }
    None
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
    display_pixels: Vec<u32>,
    icons: HashMap<i32, HICON>,
    fonts: HashMap<(i32, i32), HFONT>,
    images: Vec<Image>,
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
    pub fn prune_images(&mut self) {
        self.images.retain(|img| Arc::strong_count(&img.data) > 1);
    }
}
impl Drop for Resources {
    fn drop(&mut self) {
        for icon in self.icons.values() {
            unsafe {
                DestroyIcon(*icon);
            }
        }
        for font in self.fonts.values() {
            unsafe {
                DeleteObject(*font);
            }
        }
    }
}
pub struct Canvas<'a> {
    pub scale: Scale,
    pub smooth: bool,
    pub theme: crate::theme::Theme,
    dc: HDC,
    resources: &'a mut Resources,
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
                scale: Scale(96),
                smooth: false,
                dc,
                resources,
                theme: Default::default(),
            };
            draw(&mut c);
            BitBlt(target, 0, 0, w, h, dc, 0, 0, SRCCOPY);
            SelectObject(dc, old);
        }
        DeleteDC(dc);
        DeleteObject(bmp);
    }
    // Keep the GDI+ graphics lifetime inside each operation so it never
    // overlaps a GDI draw on the same device context.
    fn antialias(
        &self,
        color: u32,
        paint: impl FnOnce(*mut GpGraphics, *mut GpBrush) -> bool,
    ) -> bool {
        if !self.smooth {
            return false;
        }
        unsafe {
            let mut g = null_mut();
            if GdipCreateFromHDC(self.dc, &mut g) != 0 {
                return false;
            }
            let mut brush = null_mut();
            let mut ok = false;
            if GdipCreateSolidFill(0xff000000 | self.theme.color(color), &mut brush) == 0 {
                GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
                ok = paint(g, brush.cast());
                GdipDeleteBrush(brush.cast());
            }
            GdipDeleteGraphics(g);
            ok
        }
    }
    pub fn fill(&self, r: Rect, color: u32) {
        self.round(r, 0, color)
    }
    pub fn round(&self, Rect(x, y, w, h): Rect, r: i32, color: u32) {
        let Rect(x, y, w, h) = self.scale.rect(Rect(x, y, w, h));
        let r = self.scale.px(r);
        if w <= 0 || h <= 0 {
            return;
        }
        unsafe {
            SetDCBrushColor(self.dc, rgb(self.theme.color(color)));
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
            } else if !self.antialias(color, |g, b| {
                let mut path = null_mut();
                if GdipCreatePath(FillModeWinding, &mut path) != 0 {
                    return false;
                }
                let d = (2 * r).min(w).min(h);
                for (left, top, angle) in [
                    (x, y, 180.),
                    (x + w - d, y, 270.),
                    (x + w - d, y + h - d, 0.),
                    (x, y + h - d, 90.),
                ] {
                    GdipAddPathArcI(path, left, top, d, d, angle, 90.);
                }
                GdipClosePathFigure(path);
                let ok = GdipFillPath(g, b, path) == 0;
                GdipDeletePath(path);
                ok
            }) {
                RoundRect(self.dc, x, y, x + w, y + h, r * 2, r * 2);
            }
        }
    }
    /// Rounded rectangle that fades from `from` (left) to `to` (right).
    pub fn gradient(&self, r: Rect, radius: i32, from: u32, to: u32) {
        let (from, to) = (self.theme.color(from), self.theme.color(to));
        let Rect(x, y, w, h) = self.scale.rect(r);
        let d = (2 * self.scale.px(radius)).min(w).min(h);
        if w <= 0 || h <= 0 || d <= 0 {
            return;
        }
        if !self.antialias(from, |g, _| unsafe {
            let mut brush = null_mut();
            // One extra pixel on each side keeps the brush from wrapping.
            let area = windows_sys::Win32::Graphics::GdiPlus::Rect {
                X: x - 1,
                Y: y - 1,
                Width: w + 2,
                Height: h + 2,
            };
            if GdipCreateLineBrushFromRectI(
                &area,
                0xff000000 | from,
                0xff000000 | to,
                LinearGradientModeHorizontal,
                WrapModeTile,
                &mut brush,
            ) != 0
            {
                return false;
            }
            let mut path = null_mut();
            let mut ok = false;
            if GdipCreatePath(FillModeWinding, &mut path) == 0 {
                for (left, top, angle) in [
                    (x, y, 180.),
                    (x + w - d, y, 270.),
                    (x + w - d, y + h - d, 0.),
                    (x, y + h - d, 90.),
                ] {
                    GdipAddPathArcI(path, left, top, d, d, angle, 90.);
                }
                GdipClosePathFigure(path);
                ok = GdipFillPath(g, brush.cast(), path) == 0;
                GdipDeletePath(path);
            }
            GdipDeleteBrush(brush.cast());
            ok
        }) {
            self.round(r, radius, from);
        }
    }
    /// Covers an area with a translucent colour, for example over a cover.
    pub fn veil(&self, r: Rect, color: u32, percent: u32) {
        let Rect(x, y, w, h) = self.scale.rect(r);
        self.antialias(color, |g, brush| unsafe {
            let argb = ((255 * percent / 100) << 24) | self.theme.color(color);
            GdipSetSolidFillColor(brush.cast(), argb) == 0
                && GdipFillRectangleI(g, brush, x, y, w, h) == 0
        });
    }
    pub fn circle(&self, x: i32, y: i32, r: i32, color: u32) {
        let (x, y, r) = (self.scale.px(x), self.scale.px(y), self.scale.px(r));
        unsafe {
            if self.antialias(color, |g, b| {
                GdipFillEllipseI(g, b, x - r, y - r, 2 * r, 2 * r) == 0
            }) {
                return;
            }
            SetDCBrushColor(self.dc, rgb(self.theme.color(color)));
            Ellipse(self.dc, x - r, y - r, x + r, y + r);
        }
    }
    pub fn transport_symbol(&self, x: i32, y: i32, playing: bool, color: u32) {
        if playing {
            for dx in [-5, 5] {
                self.round(Rect(x + dx - 2, y - 8, 4, 16), 1, color);
            }
            return;
        }
        // Center the triangle's area on the button, accounting for its heavier left edge.
        let points = [
            Point { X: x - 5, Y: y - 9 },
            Point { X: x + 10, Y: y },
            Point { X: x - 5, Y: y + 9 },
        ]
        .map(|p| Point {
            X: self.scale.px(p.X),
            Y: self.scale.px(p.Y),
        });
        unsafe {
            if !self.antialias(color, |g, b| {
                GdipFillPolygonI(g, b, points.as_ptr(), 3, FillModeWinding) == 0
            }) {
                SetDCBrushColor(self.dc, rgb(self.theme.color(color)));
                let vertices =
                    points.map(|p| windows_sys::Win32::Foundation::POINT { x: p.X, y: p.Y });
                Polygon(self.dc, vertices.as_ptr(), 3);
            }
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
        let Rect(x, y, w, h) = self.scale.rect(Rect(x, y, w, h));
        let size = self.scale.px(size);
        let value = wide(text);
        let mut rect = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        unsafe {
            SelectObject(self.dc, self.resources.font(size, weight));
            SetTextColor(self.dc, rgb(self.theme.color(color)));
            DrawTextW(
                self.dc,
                value.as_ptr(),
                -1,
                &mut rect,
                DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | align,
            );
        }
    }
    pub fn text_width(&mut self, text: &str, size: i32, weight: i32) -> i32 {
        let size = self.scale.px(size);
        let value = wide(text);
        let mut bounds = windows_sys::Win32::Foundation::SIZE::default();
        unsafe {
            SelectObject(self.dc, self.resources.font(size, weight));
            GetTextExtentPoint32W(self.dc, value.as_ptr(), value.len() as i32 - 1, &mut bounds);
        }
        self.scale.logical(bounds.cx)
    }
    pub fn text(&mut self, r: Rect, text: &str, size: i32, weight: i32, color: u32) {
        self.label(r, text, size, weight, color, DT_LEFT)
    }
    pub fn center(&mut self, r: Rect, text: &str, size: i32, weight: i32, color: u32) {
        self.label(r, text, size, weight, color, DT_CENTER)
    }
    /// Shuffle, speaker and note are drawn here on a 24-unit grid, so they do
    /// not depend on the symbol font that is installed.
    fn drawn_icon(&self, r: Rect, code: &str, size: i32, color: u32) -> bool {
        type Shape = &'static [(f32, f32)];
        let (lines, areas): (&[Shape], &[Shape]) = match code {
            "\u{e8b1}" => (
                &[
                    &[
                        (1.5, 6.5),
                        (5.5, 6.5),
                        (8.5, 8.2),
                        (14., 15.8),
                        (17., 17.5),
                        (19., 17.5),
                    ],
                    &[(1.5, 17.5), (5.5, 17.5), (8.3, 16.), (9.9, 13.8)],
                    &[(12.7, 10.), (14.2, 8.), (17., 6.5), (19., 6.5)],
                ],
                &[
                    &[(18., 2.5), (23., 6.5), (18., 10.5)],
                    &[(18., 13.5), (23., 17.5), (18., 21.5)],
                ],
            ),
            "\u{e767}" => (
                &[
                    &[(15.5, 8.5), (17., 12.), (15.5, 15.5)],
                    &[(18.5, 5.5), (21.5, 12.), (18.5, 18.5)],
                ],
                &[&[
                    (2., 9.),
                    (6.5, 9.),
                    (12.5, 3.5),
                    (12.5, 20.5),
                    (6.5, 15.),
                    (2., 15.),
                ]],
            ),
            "\u{e8d6}" => (
                &[&[(9.5, 18.), (9.5, 5.5), (19.5, 3.5), (19.5, 16.)]],
                &[
                    &[
                        (4., 18.),
                        (6., 15.5),
                        (10., 15.8),
                        (10., 19.),
                        (7.5, 21.),
                        (4.5, 20.5),
                    ],
                    &[
                        (14., 16.),
                        (16., 13.5),
                        (20., 13.8),
                        (20., 17.),
                        (17.5, 19.),
                        (14.5, 18.5),
                    ],
                ],
            ),
            _ => return false,
        };
        let r = self.scale.rect(r);
        let unit = self.scale.px(size) as f32 * 1.12 / 24.;
        let origin = (
            r.0 as f32 + r.2 as f32 / 2. - 12. * unit,
            r.1 as f32 + r.3 as f32 / 2. - 12. * unit,
        );
        let place = |shape: Shape| {
            shape
                .iter()
                .map(|(x, y)| PointF {
                    X: origin.0 + x * unit,
                    Y: origin.1 + y * unit,
                })
                .collect::<Vec<_>>()
        };
        let argb = 0xff000000 | self.theme.color(color);
        unsafe {
            let mut g = null_mut();
            if GdipCreateFromHDC(self.dc, &mut g) != 0 {
                return false;
            }
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            let mut pen = null_mut();
            let mut brush = null_mut();
            let ok = GdipCreatePen1(argb, (2. * unit).max(1.3), UnitPixel, &mut pen) == 0
                && GdipCreateSolidFill(argb, &mut brush) == 0;
            if ok {
                GdipSetPenLineJoin(pen, LineJoinRound);
                for points in lines.iter().map(|s| place(s)) {
                    GdipDrawLines(g, pen, points.as_ptr(), points.len() as i32);
                }
                for points in areas.iter().map(|s| place(s)) {
                    GdipFillPolygon(
                        g,
                        brush.cast(),
                        points.as_ptr(),
                        points.len() as i32,
                        FillModeWinding,
                    );
                }
            }
            if !brush.is_null() {
                GdipDeleteBrush(brush.cast());
            }
            if !pen.is_null() {
                GdipDeletePen(pen);
            }
            GdipDeleteGraphics(g);
            ok
        }
    }
    pub fn icon(&mut self, r: Rect, code: &str, size: i32, color: u32) {
        if self.drawn_icon(r, code, size, color) {
            return;
        }
        if self.antialias(color, |g, brush| unsafe {
            let r = self.scale.rect(r);
            let size = self.scale.px(size);
            let mut family = null_mut();
            if GdipCreateFontFamilyFromName(
                wide("Segoe MDL2 Assets").as_ptr(),
                null_mut(),
                &mut family,
            ) != 0
            {
                return false;
            }
            let mut path = null_mut();
            let mut ok = false;
            if GdipCreatePath(FillModeWinding, &mut path) == 0 {
                let mut bounds = RectF::default();
                if GdipAddPathString(
                    path,
                    wide(code).as_ptr(),
                    -1,
                    family,
                    0,
                    size as f32,
                    &RectF::default(),
                    null_mut(),
                ) == 0
                    && GdipGetPathWorldBounds(path, &mut bounds, null_mut(), null_mut()) == 0
                    && bounds.Width > 0.
                {
                    GdipTranslateWorldTransform(
                        g,
                        r.0 as f32 + (r.2 as f32 - bounds.Width) / 2. - bounds.X,
                        r.1 as f32 + (r.3 as f32 - bounds.Height) / 2. - bounds.Y,
                        MatrixOrderAppend,
                    );
                    ok = GdipFillPath(g, brush, path) == 0;
                }
                GdipDeletePath(path);
            }
            GdipDeleteFontFamily(family);
            ok
        }) {
            return;
        }
        self.center(r, code, size, 0, color)
    }
    pub fn logo(&mut self, x: i32, y: i32, size: i32) {
        let (x, y, size) = (self.scale.px(x), self.scale.px(y), self.scale.px(size));
        unsafe {
            let icon = *self.resources.icons.entry(size).or_insert_with(|| {
                LoadImageW(
                    GetModuleHandleW(std::ptr::null()),
                    101usize as *const u16,
                    IMAGE_ICON,
                    size,
                    size,
                    0,
                )
            });
            if !icon.is_null() {
                DrawIconEx(self.dc, x, y, icon, size, size, 0, null_mut(), DI_NORMAL);
            }
        }
    }
    pub fn artwork(&mut self, x: i32, y: i32, s: i32, data: Option<&Arc<[u8]>>) -> bool {
        self.draw_image(x, y, s, data, false)
    }
    pub fn avatar(&mut self, x: i32, y: i32, s: i32, data: Option<&Arc<[u8]>>) -> bool {
        self.draw_image(x, y, s, data, true)
    }
    fn draw_image(
        &mut self,
        x: i32,
        y: i32,
        s: i32,
        data: Option<&Arc<[u8]>>,
        circle: bool,
    ) -> bool {
        let (x, y, s) = (self.scale.px(x), self.scale.px(y), self.scale.px(s));
        if let Some(bytes) = data {
            let images = &mut self.resources.images;
            let index = images
                .iter()
                .position(|i| Arc::ptr_eq(&i.data, bytes))
                .unwrap_or_else(|| {
                    let index = images.len();
                    images.extend(Image::new(bytes.clone()));
                    index
                });
            if let Some(img) = images.get(index) {
                unsafe {
                    let mut g = null_mut();
                    if GdipCreateFromHDC(self.dc, &mut g) == 0 {
                        GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
                        let ok = if circle {
                            let mut texture = null_mut();
                            let (mut w, mut h) = (0, 0);
                            GdipGetImageWidth(img.image, &mut w);
                            GdipGetImageHeight(img.image, &mut h);
                            let side = w.min(h);
                            if side > 0
                                && GdipCreateTexture(img.image, WrapModeClamp, &mut texture) == 0
                            {
                                let scale = s as f32 / side as f32;
                                GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
                                GdipScaleTextureTransform(texture, scale, scale, MatrixOrderAppend);
                                GdipTranslateTextureTransform(
                                    texture,
                                    x as f32 - (w - side) as f32 * scale / 2.,
                                    y as f32 - (h - side) as f32 * scale / 2.,
                                    MatrixOrderAppend,
                                );
                                let drawn = GdipFillEllipseI(g, texture.cast(), x, y, s, s) == 0;
                                GdipDeleteBrush(texture.cast());
                                drawn
                            } else {
                                false
                            }
                        } else {
                            GdipDrawImageRectI(g, img.image, x, y, s, s) == 0
                        };
                        GdipDeleteGraphics(g);
                        if ok {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
    pub fn sleeve(&mut self, x: i32, y: i32, s: i32, data: Option<&Arc<[u8]>>) {
        if self.artwork(x, y, s, data) {
            return;
        }
        self.logo(x, y, s);
    }
}
