//! Android kapaklarını ve yüzde 0–100 arasındaki konum çizimlerini üretir.
use super::*;
use windows_sys::Win32::Graphics::GdiPlus::{
    GdipCreateBitmapFromHBITMAP, GdipDisposeImage, GdipSaveImageToFile,
};

fn png(name: &str, w: i32, h: i32, paint: impl FnOnce(&mut Canvas)) {
    unsafe {
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, bmp);
        Canvas::paint(dc, w, h, Rect(0, 0, w, h), &mut Resources::default(), paint);
        GdiFlush();
        SelectObject(dc, old);
        let mut img = null_mut();
        assert_eq!(GdipCreateBitmapFromHBITMAP(bmp, null_mut(), &mut img), 0);
        let path = wide(&format!(
            "mobile/android/app/src/main/res/drawable-nodpi/{name}.png"
        ));
        let encoder = windows_sys::core::GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
        assert_eq!(
            GdipSaveImageToFile(img.cast(), path.as_ptr(), &encoder, null_mut()),
            0
        );
        GdipDisposeImage(img.cast());
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
    }
}

fn scene(c: &mut Canvas, t: MiniTheme) {
    let r = Rect(0, 0, 256, 142);
    match t {
        MiniTheme::Gothic => gothic::scene(c, Rect(0, 5, 256, 112), 9000),
        MiniTheme::Pixel => pixel::banner(c, r, 2700),
        MiniTheme::Retro => retro::scene(c, r, 128, 3200),
        MiniTheme::Jdm => jdm::banner(c, Rect(0, 10, 256, 108), 2400),
        MiniTheme::Dolphins => {
            c.dolphins(Rect(-155, 0, 568, 142), 500);
            sea::scene(c, r, 500);
            sea::swim(c, 34, 48, 1, &sea::SMALL);
        }
        MiniTheme::Spider => {
            c.gradient(r, 0, 0x101425, 0x414062);
            c.disc(52., 48., 25., 0xffecd2, 95);
            for i in 0..19 {
                let h = 14 + (29 * i + 3) % 30;
                c.fill(Rect(i * 14, 142 - h, 13, h), 0x080d1a);
                for j in 0..h / 8 {
                    c.fill(Rect(i * 14 + 4, 145 - h + j * 8, 3, 3), 0xffbd74);
                }
            }
            c.fill(Rect(127, 0, 2, 26), INK);
            spider::sprite(c, 128, 25, 0., 3);
        }
        MiniTheme::Winamp => {
            c.fill(r, 0x34344b);
            for i in 0..4 {
                c.fill(Rect(10, 9 + i * 4, 236, 2), 0xffdf86);
            }
            c.fill(Rect(9, 30, 238, 105), 0x080a0b);
            for i in 0..29 {
                let n = 9 + ((i as f32 * 0.63).sin() * 5. + (i as f32 * 0.28).sin() * 4.) as i32;
                for j in 0..n {
                    c.fill(
                        Rect(14 + i * 8, 125 - j * 5, 6, 4),
                        match j {
                            0..=9 => 0x91f350,
                            10..=13 => 0xffdb56,
                            _ => 0xff5933,
                        },
                    );
                }
            }
        }
        MiniTheme::Classic => {
            c.gradient(r, 0, 0x10222d, 0x060e13);
            let levels = std::array::from_fn(|i| 0.48 + 0.35 * (i as f32 * 0.61).sin());
            spectrum(c, Rect(12, 4, 232, 132), &levels);
            for (radius, color) in [(52, BG), (48, GREEN), (45, 0x17222b), (37, 0x080d12)] {
                c.circle(128, 71, radius, color);
            }
            c.logo(93, 36, 70);
        }
    }
}

#[test]
#[ignore = "Android radyo görsellerini yeniden üretir"]
fn export_android_radio() {
    let mut token = 0;
    let config = GdiplusStartupInput {
        GdiplusVersion: 1,
        ..Default::default()
    };
    unsafe { assert_eq!(GdiplusStartup(&mut token, &config, null_mut()), 0) };
    std::fs::create_dir_all("mobile/android/app/src/main/res/drawable-nodpi").unwrap();
    for (t, key, title) in MiniTheme::ALL {
        let theme = Theme(Theme::default().0, t, t).main();
        png(&format!("radyo_{key}"), 256, 256, |c| {
            c.theme = theme;
            c.fill(Rect(0, 0, 256, 256), BG);
            scene(c, t);
            c.fill(Rect(0, 142, 256, 2), GREEN);
            c.center(Rect(0, 150, 256, 20), "S P O T I R U S T", 13, 700, GREEN);
            c.center(Rect(0, 168, 256, 37), title, 26, 800, INK);
            progress(c, t, (20, 226, 216), Some((124, false)), 0);
        });
        png(&format!("sure_{key}"), 1024, 1144, |c| {
            c.theme = theme;
            c.fill(Rect(0, 0, 1024, 1144), BG);
            for p in 0..=100 {
                progress(
                    c,
                    t,
                    (p % 4 * 256 + 20, p / 4 * 44 + 20, 216),
                    Some((216 * p / 100, false)),
                    0,
                );
            }
        });
    }
    unsafe { GdiplusShutdown(token) };
}
