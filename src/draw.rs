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
    pub fn cut(self, o: Rect) -> Rect {
        let (x, y) = (self.0.max(o.0), self.1.max(o.1));
        let right = (self.0 + self.2).min(o.0 + o.2);
        let bottom = (self.1 + self.3).min(o.1 + o.3);
        Rect(x, y, (right - x).max(0), (bottom - y).max(0))
    }
    pub fn contains(self, (x, y): (i32, i32)) -> bool {
        x >= self.0 && y >= self.1 && x < self.0 + self.2 && y < self.1 + self.3
    }
}
mod animation;
#[derive(Clone, Copy, PartialEq)]
pub enum AddState {
    Ready,
    Adding,
    Added,
}

struct Image {
    _data: Arc<[u8]>,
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
                _data: data,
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
/// Memory bitmap that GDI and GDI+ can both draw on quickly.
struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    w: i32,
    h: i32,
}
impl Surface {
    fn new(target: HDC, w: i32, h: i32) -> Option<Self> {
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        unsafe {
            let dc = CreateCompatibleDC(target);
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if dc.is_null() || bitmap.is_null() {
                DeleteDC(dc);
                return None;
            }
            Some(Self {
                old: SelectObject(dc, bitmap),
                dc,
                bitmap,
                bits: bits.cast(),
                w,
                h,
            })
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
/// A cover with the sizes it was drawn in. Decoding and scaling a cover takes
/// longer than a whole frame, so each size is prepared only once.
struct Cover {
    data: Arc<[u8]>,
    sizes: Vec<(i32, bool, Option<Surface>)>,
}
fn shrink(data: &Arc<[u8]>, s: i32, circle: bool) -> Option<Surface> {
    let source = Image::new(data.clone())?;
    let surface = Surface::new(null_mut(), s, s)?;
    unsafe {
        let (mut bitmap, mut g) = (null_mut(), null_mut());
        // 0xe200b: 32-bit premultiplied ARGB, as GdiAlphaBlend expects.
        if GdipCreateBitmapFromScan0(s, s, s * 4, 0xe200b, surface.bits, &mut bitmap) != 0 {
            return None;
        }
        let mut drawn = false;
        if GdipGetImageGraphicsContext(bitmap.cast(), &mut g) == 0 {
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            drawn = if circle {
                fill_circle(g, source.image, s)
            } else {
                GdipDrawImageRectI(g, source.image, 0, 0, s, s) == 0
            };
            GdipDeleteGraphics(g);
        }
        GdipDisposeImage(bitmap.cast());
        drawn.then_some(surface)
    }
}
unsafe fn fill_circle(g: *mut GpGraphics, image: *mut GpImage, s: i32) -> bool {
    let mut texture = null_mut();
    let (mut w, mut h) = (0, 0);
    GdipGetImageWidth(image, &mut w);
    GdipGetImageHeight(image, &mut h);
    let side = w.min(h);
    if side == 0 || GdipCreateTexture(image, WrapModeClamp, &mut texture) != 0 {
        return false;
    }
    let scale = s as f32 / side as f32;
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipScaleTextureTransform(texture, scale, scale, MatrixOrderAppend);
    GdipTranslateTextureTransform(
        texture,
        -((w - side) as f32) * scale / 2.,
        -((h - side) as f32) * scale / 2.,
        MatrixOrderAppend,
    );
    let drawn = GdipFillEllipseI(g, texture.cast(), 0, 0, s, s) == 0;
    GdipDeleteBrush(texture.cast());
    drawn
}
#[derive(Default)]
pub struct Resources {
    display_pixels: Vec<u32>,
    icons: HashMap<i32, HICON>,
    fonts: HashMap<(i32, i32), HFONT>,
    covers: Vec<Cover>,
    frame: Option<Surface>,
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
        self.covers.retain(|c| Arc::strong_count(&c.data) > 1);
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
    /// Pixels by which a scrolled list is moved up.
    lift: i32,
    /// Only this part of the window is drawn, in pixels.
    dirty: Rect,
    clip: Rect,
    dc: HDC,
    resources: &'a mut Resources,
}
impl<'a> Canvas<'a> {
    pub unsafe fn paint(
        target: HDC,
        w: i32,
        h: i32,
        dirty: Rect,
        resources: &'a mut Resources,
        draw: impl FnOnce(&mut Canvas),
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        // The surface is kept between frames; only a new window size replaces it.
        let kept = resources.frame.take().filter(|f| (f.w, f.h) == (w, h));
        if let Some(frame) = kept.or_else(|| Surface::new(target, w, h)) {
            let dc = frame.dc;
            SelectObject(dc, GetStockObject(DC_BRUSH));
            SelectObject(dc, GetStockObject(NULL_PEN));
            SetBkMode(dc, TRANSPARENT as i32);
            let mut c = Canvas {
                lift: 0,
                dirty,
                clip: dirty,
                scale: Scale(96),
                smooth: false,
                dc,
                resources,
                theme: Default::default(),
            };
            c.open();
            draw(&mut c);
            SelectClipRgn(dc, null_mut());
            let Rect(x, y, w, h) = dirty;
            BitBlt(target, x, y, w, h, dc, x, y, SRCCOPY);
            c.resources.frame = Some(frame);
        }
    }
    /// Clips to `area` (window coordinates) and moves what follows up by
    /// `lift` logical pixels.
    pub fn scissor(&mut self, area: Rect, lift: f32) {
        self.clip = self.scale.rect(area).cut(self.dirty);
        self.lift = (lift * self.scale.0 as f32 / 96.).round() as i32;
        self.select_clip();
    }
    pub fn open(&mut self) {
        self.clip = self.dirty;
        self.lift = 0;
        self.select_clip();
    }
    fn select_clip(&self) {
        let Rect(x, y, w, h) = self.clip;
        unsafe {
            SelectClipRgn(self.dc, null_mut());
            IntersectClipRect(self.dc, x, y, x + w, y + h);
        }
    }
    /// How far a scrolled list is moved up, in logical pixels.
    pub fn lift(&self) -> i32 {
        self.scale.logical(self.lift)
    }
    fn place(&self, r: Rect) -> Rect {
        let Rect(x, y, w, h) = self.scale.rect(r);
        Rect(x, y - self.lift, w, h)
    }
    fn hidden(&self, r: Rect) -> bool {
        let Rect(_, _, w, h) = r.cut(self.clip);
        w <= 0 || h <= 0
    }
    // Keep the GDI+ graphics lifetime inside each operation so it never
    // overlaps a GDI draw on the same device context.
    fn antialias(
        &self,
        color: u32,
        paint: impl FnOnce(*mut GpGraphics, *mut GpBrush) -> bool,
    ) -> bool {
        self.smooth && self.brush(color, paint)
    }
    fn brush(&self, color: u32, paint: impl FnOnce(*mut GpGraphics, *mut GpBrush) -> bool) -> bool {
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
        if self.stepped() && r > 2 {
            return self.steps(Rect(x, y, w, h), r, color);
        }
        let Rect(x, y, w, h) = self.place(Rect(x, y, w, h));
        let r = self.scale.px(r);
        if w <= 0 || h <= 0 || self.hidden(Rect(x, y, w, h)) {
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
        let Rect(x, y, w, h) = self.place(r);
        let d = (2 * self.scale.px(radius)).min(w).min(h);
        if w <= 0 || h <= 0 || d <= 0 || self.hidden(Rect(x, y, w, h)) {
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
            if self.stepped() {
                let points = self.stairs(r, radius.min(r.2 / 2).min(r.3 / 2));
                let n = points.len() as i32;
                let ok = GdipFillPolygonI(g, brush.cast(), points.as_ptr(), n, FillModeWinding);
                GdipDeleteBrush(brush.cast());
                return ok == 0;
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
        let Rect(x, y, w, h) = self.place(r);
        if self.hidden(Rect(x, y, w, h)) {
            return;
        }
        self.antialias(color, |g, brush| unsafe {
            let argb = ((255 * percent / 100) << 24) | self.theme.color(color);
            GdipSetSolidFillColor(brush.cast(), argb) == 0
                && GdipFillRectangleI(g, brush, x, y, w, h) == 0
        });
    }
    /// Filled shape with smooth edges in both windows, `percent` opaque.
    pub fn polygon(&self, points: &[(f32, f32)], color: u32, percent: u32) {
        self.paint_polygon(points, color, |g, brush, points, _| unsafe {
            let argb = ((255 * percent / 100) << 24) | self.theme.color(color);
            GdipSetSolidFillColor(brush.cast(), argb) == 0
                && GdipFillPolygon(
                    g,
                    brush,
                    points.as_ptr(),
                    points.len() as i32,
                    FillModeWinding,
                ) == 0
        });
    }

    /// Smooth polygon filled by a vertical gradient with stops from 0 to 1.
    pub fn shaded_polygon<const N: usize>(&self, points: &[(f32, f32)], stops: [(f32, u32); N]) {
        let colors = stops.map(|(_, color)| 0xff000000 | self.theme.color(color));
        let positions = stops.map(|(position, _)| position);
        self.paint_polygon(points, stops[0].1, |g, solid, points, bounds| unsafe {
            let Rect(x, y, w, h) = bounds;
            let area = windows_sys::Win32::Graphics::GdiPlus::Rect {
                X: x - 1,
                Y: y - 1,
                Width: w + 2,
                Height: h + 2,
            };
            let mut brush = null_mut();
            if GdipCreateLineBrushFromRectI(
                &area,
                colors[0],
                colors[N - 1],
                LinearGradientModeVertical,
                WrapModeTile,
                &mut brush,
            ) != 0
            {
                return GdipFillPolygon(
                    g,
                    solid,
                    points.as_ptr(),
                    points.len() as i32,
                    FillModeWinding,
                ) == 0;
            }
            let preset =
                GdipSetLinePresetBlend(brush, colors.as_ptr(), positions.as_ptr(), N as i32);
            let fill = if preset == 0 { brush.cast() } else { solid };
            let ok = GdipFillPolygon(
                g,
                fill,
                points.as_ptr(),
                points.len() as i32,
                FillModeWinding,
            ) == 0;
            GdipDeleteBrush(brush.cast());
            ok
        });
    }

    fn paint_polygon(
        &self,
        points: &[(f32, f32)],
        color: u32,
        paint: impl FnOnce(*mut GpGraphics, *mut GpBrush, &[PointF], Rect) -> bool,
    ) {
        let unit = self.scale.0 as f32 / 96.;
        let points: Vec<_> = points
            .iter()
            .map(|(x, y)| PointF {
                X: x * unit,
                Y: y * unit - self.lift as f32,
            })
            .collect();
        let edge = |f: fn(f32, f32) -> f32, start, axis: fn(&PointF) -> f32| {
            points.iter().map(axis).fold(start, f) as i32
        };
        let (left, top) = (
            edge(f32::min, f32::MAX, |p| p.X),
            edge(f32::min, f32::MAX, |p| p.Y),
        );
        let (right, bottom) = (
            edge(f32::max, f32::MIN, |p| p.X),
            edge(f32::max, f32::MIN, |p| p.Y),
        );
        let bounds = Rect(left, top, right - left + 1, bottom - top + 1);
        if self.hidden(bounds) {
            return;
        }
        self.brush(color, |g, brush| unsafe {
            GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
            paint(g, brush, &points, bounds)
        });
    }
    pub fn disc(&self, x: f32, y: f32, r: f32, color: u32, percent: u32) {
        let points: [_; 28] = std::array::from_fn(|i| {
            let a = i as f32 * std::f32::consts::TAU / 28.;
            (x + r * a.cos(), y + r * a.sin())
        });
        self.polygon(&points, color, percent);
    }
    pub fn stroke(&self, a: (f32, f32), b: (f32, f32), width: f32, color: u32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let n = width / 2. / (dx * dx + dy * dy).sqrt().max(0.01);
        let (nx, ny) = (-dy * n, dx * n);
        let points = [
            (a.0 + nx, a.1 + ny),
            (b.0 + nx, b.1 + ny),
            (b.0 - nx, b.1 - ny),
            (a.0 - nx, a.1 - ny),
        ];
        self.polygon(&points, color, 100);
    }
    /// The pixel theme of the main window cuts corners in steps.
    pub fn stepped(&self) -> bool {
        self.smooth && self.theme.2 == crate::theme::MiniTheme::Pixel
    }
    /// How far row `i` of a corner of radius `r` is cut in, in steps.
    pub fn step(r: i32, i: i32) -> i32 {
        let size = if r > 8 { 3 } else { 2 };
        let d = (r - i / size * size) as f32 - size as f32 / 2.;
        let cut = r as f32 - ((r * r) as f32 - d * d).max(0.).sqrt();
        (cut / size as f32).round() as i32 * size
    }
    /// Outline of a rectangle with stepped corners, in pixels.
    fn stairs(&self, Rect(x, y, w, h): Rect, r: i32) -> Vec<Point> {
        let mut left = Vec::new();
        for i in 0..r {
            let cut = Self::step(r, i);
            left.extend([(cut, i), (cut, i + 1)]);
        }
        left.push((0, r));
        let lower: Vec<_> = left.iter().rev().map(|(dx, dy)| (*dx, h - dy)).collect();
        left.extend(lower);
        let right: Vec<_> = left.iter().rev().map(|(dx, dy)| (w - dx, *dy)).collect();
        left.extend(right);
        left.into_iter()
            .map(|(dx, dy)| Point {
                X: self.scale.px(x + dx),
                Y: self.scale.px(y + dy) - self.lift,
            })
            .collect()
    }
    fn steps(&self, Rect(x, y, w, h): Rect, r: i32, color: u32) {
        let r = r.min(w / 2).min(h / 2);
        for i in 0..r {
            let cut = Self::step(r, i);
            for row in [y + i, y + h - 1 - i] {
                self.fill(Rect(x + cut, row, w - 2 * cut, 1), color);
            }
        }
        self.fill(Rect(x, y + r, w, h - 2 * r), color);
    }
    pub fn circle(&self, x: i32, y: i32, r: i32, color: u32) {
        if self.stepped() && r > 5 {
            return self.steps(Rect(x - r, y - r, 2 * r, 2 * r), r, color);
        }
        let (x, y, r) = (
            self.scale.px(x),
            self.scale.px(y) - self.lift,
            self.scale.px(r),
        );
        if self.hidden(Rect(x - r, y - r, 2 * r + 1, 2 * r + 1)) {
            return;
        }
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
            Y: self.scale.px(p.Y) - self.lift,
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
        let Rect(x, y, w, h) = self.place(Rect(x, y, w, h));
        if self.hidden(Rect(x, y, w, h)) {
            return;
        }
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
        let r = self.place(r);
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
    /// Ring with a plus, three dots while adding, or a tick on a filled disc.
    pub fn add_badge(&self, r: Rect, state: AddState, color: u32, mark: u32) {
        let r = self.place(r);
        if self.hidden(r) {
            return;
        }
        let unit = self.scale.0 as f32 / 96.;
        let (x, y) = (r.0 as f32 + r.2 as f32 / 2., r.1 as f32 + r.3 as f32 / 2.);
        let at = |dx: f32, dy: f32| PointF {
            X: x + dx * unit,
            Y: y + dy * unit,
        };
        let argb = |c| 0xff000000 | self.theme.color(c);
        unsafe {
            let (mut g, mut pen, mut brush) = (null_mut(), null_mut(), null_mut());
            if GdipCreateFromHDC(self.dc, &mut g) != 0 {
                return;
            }
            GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
            let done = state == AddState::Added;
            if GdipCreateSolidFill(argb(color), &mut brush) == 0
                && GdipCreatePen1(
                    argb(if done { mark } else { color }),
                    1.7 * unit,
                    UnitPixel,
                    &mut pen,
                ) == 0
            {
                GdipSetPenStartCap(pen, LineCapRound);
                GdipSetPenEndCap(pen, LineCapRound);
                GdipSetPenLineJoin(pen, LineJoinRound);
                let disc = |r: f32, dx: f32| {
                    let p = at(dx - r, -r);
                    GdipFillEllipse(g, brush.cast(), p.X, p.Y, 2. * r * unit, 2. * r * unit);
                };
                let line = |points: &[PointF]| {
                    GdipDrawLines(g, pen, points.as_ptr(), points.len() as i32);
                };
                if done {
                    disc(9., 0.);
                    line(&[at(-4., 0.3), at(-1.2, 3.1), at(4.2, -2.8)]);
                } else {
                    let p = at(-8.2, -8.2);
                    GdipDrawEllipse(g, pen, p.X, p.Y, 16.4 * unit, 16.4 * unit);
                    if state == AddState::Adding {
                        for dx in [-3.8, 0., 3.8] {
                            disc(1.2, dx);
                        }
                    } else {
                        line(&[at(-4., 0.), at(4., 0.)]);
                        line(&[at(0., -4.), at(0., 4.)]);
                    }
                }
            }
            if !pen.is_null() {
                GdipDeletePen(pen);
            }
            if !brush.is_null() {
                GdipDeleteBrush(brush.cast());
            }
            GdipDeleteGraphics(g);
        }
    }
    pub fn icon(&mut self, r: Rect, code: &str, size: i32, color: u32) {
        if self.hidden(self.place(r)) {
            return;
        }
        if self.drawn_icon(r, code, size, color) {
            return;
        }
        if self.antialias(color, |g, brush| unsafe {
            let r = self.place(r);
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
        let Rect(x, y, size, _) = self.place(Rect(x, y, size, size));
        if self.hidden(Rect(x, y, size, size)) {
            return;
        }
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
        let (x, y, s) = (
            self.scale.px(x),
            self.scale.px(y) - self.lift,
            self.scale.px(s),
        );
        let Some(bytes) = data else {
            return false;
        };
        if self.hidden(Rect(x, y, s, s)) {
            return true;
        }
        let covers = &mut self.resources.covers;
        let index = covers
            .iter()
            .position(|c| Arc::ptr_eq(&c.data, bytes))
            .unwrap_or_else(|| {
                covers.push(Cover {
                    data: bytes.clone(),
                    sizes: Vec::new(),
                });
                covers.len() - 1
            });
        let sizes = &mut covers[index].sizes;
        let at = sizes
            .iter()
            .position(|(size, round, _)| *size == s && *round == circle)
            .unwrap_or_else(|| {
                // Resizing the window can ask for many sizes of one cover.
                if sizes.len() == 6 {
                    sizes.remove(0);
                }
                sizes.push((s, circle, shrink(bytes, s, circle)));
                sizes.len() - 1
            });
        let Some(surface) = &sizes[at].2 else {
            return false;
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe { GdiAlphaBlend(self.dc, x, y, s, s, surface.dc, 0, 0, s, s, blend) != 0 }
    }
    pub fn sleeve(&mut self, x: i32, y: i32, s: i32, data: Option<&Arc<[u8]>>) {
        if self.artwork(x, y, s, data) {
            return;
        }
        self.logo(x, y, s);
    }
}
