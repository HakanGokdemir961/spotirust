use super::*;

const WIDTH: i32 = 424;
const HEIGHT: i32 = 106;
const PIXELS: usize = (WIDTH * HEIGHT) as usize;
const FRAMES: &[u8; PIXELS * 90] = include_bytes!("../../assets/dolphins.gray");

// One three-second loop sampled at the source's 30 fps, synced to playback.
fn frame(ms: u32) -> &'static [u8] {
    let start = ((ms % 3000) * 30 / 1000) as usize * PIXELS;
    &FRAMES[start..start + PIXELS]
}

impl Canvas<'_> {
    pub fn dolphins(&mut self, area: Rect, ms: u32) {
        let Rect(x, y, w, h) = self.scale.rect(area);
        let color = self.theme.color(crate::theme::BLUE);
        let background = self.theme.color(0x03121e);
        let palette: [u32; 256] = std::array::from_fn(|i| {
            let level = i as u32;
            let channel = |shift: u32| {
                (((background >> shift) & 255) * (255 - level) + ((color >> shift) & 255) * level)
                    / 255
            };
            channel(16) << 16 | channel(8) << 8 | channel(0)
        });
        // Fade the panorama behind the title and timeline, with fine LCD scan lines.
        let pixels = &mut self.resources.display_pixels;
        pixels.resize(PIXELS, 0);
        let (rows, _) = pixels.as_chunks_mut::<{ WIDTH as usize }>();
        let (source_rows, _) = frame(ms).as_chunks::<{ WIDTH as usize }>();
        for (y, (row, source)) in rows.iter_mut().zip(source_rows).enumerate() {
            let light = (HEIGHT as usize - y).min(28) * if y % 3 == 2 { 84 } else { 100 };
            for (x, (pixel, &level)) in row.iter_mut().zip(source).enumerate() {
                let fade = 10 + x.saturating_sub(154).min(80);
                *pixel = palette[level as usize * fade * light / (90 * 28 * 100)];
            }
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: WIDTH,
                biHeight: -HEIGHT,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let saved = if w < WIDTH { SaveDC(self.dc) } else { 0 };
            if saved != 0 {
                SetStretchBltMode(self.dc, HALFTONE);
                SetBrushOrgEx(self.dc, 0, 0, null_mut());
            }
            StretchDIBits(
                self.dc,
                x,
                y,
                w,
                h,
                0,
                0,
                WIDTH,
                HEIGHT,
                pixels.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            if saved != 0 {
                RestoreDC(self.dc, saved);
            }
        }
    }
}

#[test]
fn dolphin_motion_and_loop() {
    assert_ne!(frame(0), frame(500));
    assert_eq!(frame(0), frame(3000));
    assert_eq!(frame(2999).len(), PIXELS);
}
