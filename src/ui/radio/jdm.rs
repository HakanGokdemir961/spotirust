//! JDM: a wet night expressway, a tuned coupe and a rev counter.
use super::*;

const NIGHT: u32 = 0x0d111c;
const ICE_WHITE: u32 = 0xeef3f8;
const ASPHALT: u32 = 0x161c29;
const RED: u32 = 0xff3b30;
const DASH: u32 = 0x0a0e17;
const ORANGE: u32 = 0xff6a1a;

/// Side view facing right on a grid of 430 by 130, wheels on the ground.
struct Car {
    x: f32,
    ground: f32,
    size: f32,
    /// Nose up when positive, in radians, around the rear wheel.
    pitch: f32,
}
impl Car {
    fn at(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let (dx, dy) = (x - 84., y - 30.);
        let (s, k) = self.pitch.sin_cos();
        let (rx, ry) = (84. + dx * k - dy * s, 30. + dx * s + dy * k);
        (self.x + rx * self.size, self.ground - ry * self.size)
    }
    fn part(&self, c: &Canvas, points: &[(f32, f32)], color: u32) {
        let points: Vec<_> = points.iter().map(|p| self.at(*p)).collect();
        c.polygon(&points, color, 100);
    }
    fn draw(&self, c: &Canvas, turn: f32, paint: u32) {
        let shade = mix(paint, 0x14060a, 42);
        let light = mix(paint, 0xffffff, 38);
        let dark = 0x080b12;
        // Wing on two struts behind the hatch.
        for x in [20., 44.] {
            self.part(
                c,
                &[(x, 82.), (x + 7., 84.), (x + 3., 113.), (x - 3., 113.)],
                shade,
            );
        }
        self.part(
            c,
            &[
                (-6., 121.),
                (-4., 111.),
                (54., 113.),
                (58., 117.),
                (50., 120.),
            ],
            dark,
        );
        self.part(
            c,
            &[(-6., 121.), (-5., 117.), (56., 116.5), (50., 120.)],
            paint,
        );
        // One long arc from the tail over the roof down to the nose.
        let body = [
            (14., 14.),
            (6., 26.),
            (1., 46.),
            (3., 64.),
            (12., 82.),
            (40., 93.),
            (80., 106.),
            (120., 117.),
            (160., 123.),
            (195., 124.),
            (226., 119.),
            (258., 106.),
            (292., 88.),
            (330., 82.),
            (368., 73.),
            (400., 60.),
            (421., 45.),
            (428., 32.),
            (425., 14.),
        ];
        self.part(c, &body, paint);
        // Shaded lower half, sill and front lip.
        let lower = [
            (14., 14.),
            (6., 26.),
            (1., 44.),
            (120., 50.),
            (290., 47.),
            (423., 42.),
            (428., 32.),
            (425., 14.),
        ];
        self.part(c, &lower, shade);
        self.part(c, &[(108., 8.), (108., 17.), (322., 17.), (322., 8.)], dark);
        self.part(c, &[(372., 7.), (376., 15.), (436., 15.), (434., 7.)], dark);
        // Shoulder light and the arches over both wheels.
        self.part(
            c,
            &[
                (24., 84.),
                (292., 86.),
                (372., 70.),
                (290., 81.),
                (110., 76.),
            ],
            light,
        );
        for x in [84., 348.] {
            let centre = self.at((x, 32.));
            c.disc(centre.0, centre.1, 41. * self.size, dark, 100);
        }
        // Glass narrows to a point behind the door.
        let glass = [
            (92., 97.),
            (126., 110.),
            (162., 117.),
            (196., 118.),
            (222., 113.),
            (250., 101.),
            (274., 88.),
            (180., 87.),
        ];
        self.part(c, &glass, 0x101a2b);
        self.part(
            c,
            &[(204., 117.), (222., 113.), (250., 101.), (232., 101.)],
            0x8fb4d6,
        );
        self.part(
            c,
            &[(166., 87.), (172., 87.), (166., 117.), (158., 116.)],
            paint,
        );
        // Door cut, upright handle, mirror.
        self.part(
            c,
            &[(276., 86.), (278., 86.), (270., 20.), (267., 20.)],
            shade,
        );
        self.part(
            c,
            &[(158., 82.), (160., 82.), (152., 20.), (149., 20.)],
            shade,
        );
        self.part(
            c,
            &[(163., 60.), (170., 60.), (173., 83.), (166., 83.)],
            0xe6ebf2,
        );
        self.part(
            c,
            &[(246., 88.), (264., 88.), (262., 99.), (249., 99.)],
            shade,
        );
        // Upright lamps at both ends.
        self.part(
            c,
            &[(368., 71.), (392., 62.), (402., 45.), (388., 47.)],
            0xfdf6d8,
        );
        self.part(
            c,
            &[(376., 65.), (390., 60.), (394., 50.), (386., 52.)],
            0xffffff,
        );
        self.part(c, &[(3., 60.), (13., 81.), (25., 85.), (17., 58.)], RED);
        for x in [84., 348.] {
            let (px, py) = self.at((x, 32.));
            let s = self.size;
            c.disc(px, py, 34. * s, 0x05070b, 100);
            c.disc(px, py, 27. * s, 0xb9c3cf, 100);
            c.disc(px, py, 24. * s, 0x1b222e, 100);
            for i in 0..5 {
                let a = turn + i as f32 * std::f32::consts::TAU / 5.;
                let tip = (px + 25. * s * a.cos(), py + 25. * s * a.sin());
                c.stroke((px, py), tip, 7. * s, 0xd8e0ea);
            }
            c.disc(px, py, 6. * s, 0x8b97a6, 100);
        }
    }
}

/// Lights of the far city and what the wet road throws back.
fn city(c: &Canvas, Rect(x, y, w, h): Rect, ground: i32) {
    for i in 0..w / 9 + 1 {
        let left = x + i * 9;
        let run = 9.min(x + w - left);
        let tall = ground * (18 + (i * 37 + 11) % 40) / 100;
        c.fill(Rect(left, y + ground - tall, run, tall), 0x141b2b);
        if run < 9 {
            continue;
        }
        for k in 0..tall / 5 {
            let seed = (i * 13 + k * 7) % 11;
            let color = match seed {
                0 => 0xffb765,
                1 => 0x6fb6d8,
                2..=4 => 0x3a4a68,
                _ => continue,
            };
            let dx = 2 + (i + k) % 3 * 2;
            c.fill(Rect(left + dx, y + ground - tall + 2 + k * 5, 1, 2), color);
        }
        let glow = [0xffb765, 0x4fe3d0, 0xff5a4a, 0x6fb6d8][(i * 5 % 4) as usize];
        if i % 3 == 0 {
            let depth = (h - ground) * (30 + i * 17 % 50) / 100;
            for d in (0..depth).step_by(2) {
                let p = 30 * (depth - d) as u32 / depth.max(1) as u32;
                let sway = (d / 2 * 7 + i) % 3 - 1;
                c.fill(
                    Rect(left + 3 + sway, y + ground + 2 + d, 2, 1),
                    mix(ASPHALT, glow, p),
                );
            }
        }
    }
}

/// Overhead sign with a lane arrow; `s` is its height.
fn sign(c: &Canvas, x: i32, y: i32, s: i32, color: u32) {
    let w = s * 2;
    c.round(Rect(x, y, w, s), 2, 0xdfe8ef);
    c.round(Rect(x + 1, y + 1, w - 2, s - 2), 2, color);
    let (px, top) = ((x + s / 2) as f32, (y + s / 5) as f32);
    let k = s as f32 * 0.6;
    c.stroke((px, top + k), (px, top + k * 0.3), k * 0.2, ICE_WHITE);
    let head = [
        (px, top),
        (px + k * 0.32, top + k * 0.42),
        (px - k * 0.32, top + k * 0.42),
    ];
    c.polygon(&head, ICE_WHITE, 100);
    for (i, part) in [(0, 9), (1, 6)] {
        let run = s * part / 10;
        c.fill(
            Rect(x + s, y + s * (3 + 3 * i) / 10, run, (s / 8).max(1)),
            ICE_WHITE,
        );
    }
}

fn scene(c: &Canvas, r: Rect, pos: u32, paint: u32) {
    let Rect(x, y, w, h) = r;
    let ground = h * 62 / 100;
    for i in (0..ground).step_by(2) {
        let p = (i * 100 / ground) as u32;
        c.fill(
            Rect(x, y + i, w, 2.min(ground - i)),
            mix(0x080b14, 0x2a3350, p),
        );
    }
    c.fill(Rect(x, y + ground, w, h - ground), ASPHALT);
    city(c, r, ground);
    // Guard rail, then the lane marks of the road in front of it.
    let rail = (h / 22).max(1);
    c.fill(Rect(x, y + ground - rail, w, rail), 0x5d6b80);
    c.fill(Rect(x, y + ground - rail, w, 1), 0x9fb0c6);
    for i in (h / 6..w).step_by((h / 3) as usize) {
        c.fill(
            Rect(x + i, y + ground - rail, (h / 40).max(1), rail * 2),
            0x3a4558,
        );
    }
    for i in (0..w).step_by((h * 7 / 10) as usize) {
        let run = (h * 3 / 10).min(w - i);
        c.fill(Rect(x + i, y + h - h / 10, run, (h / 36).max(1)), 0x8c97a8);
    }
    // Gantry with two signs.
    let post = (x + w - h * 23 / 10).max(x + 3);
    let beam = y + h / 9;
    c.fill(Rect(post, beam, (h / 34).max(1), ground - h / 9), 0x4a566b);
    c.fill(Rect(post, beam, h * 13 / 10, (h / 34).max(1)), 0x4a566b);
    let s = h * 24 / 100;
    sign(c, post + h / 10, beam - s / 4, s, 0x1d7a55);
    sign(c, post + h * 7 / 10, beam - s / 4, s, 0x2457a6);

    let size = h as f32 * 1.62 / 430.;
    let left = x as f32 + w as f32 - h as f32 * 2.02;
    let road = y + h * 86 / 100;
    // Mirror of the body and the beam of the lamps on the wet asphalt.
    for (dy, inset, p) in [(1, 2, 26), (4, 5, 17), (8, 9, 9)] {
        let (dx, dy) = (h * inset / 100, h * dy / 100);
        let span = h * 162 / 100 - 2 * dx;
        let color = mix(ASPHALT, paint, p);
        c.fill(
            Rect(left as i32 + dx, road + dy, span, (h / 30).max(1)),
            color,
        );
    }
    let nose = left + 392. * size;
    let lamp = road as f32 - 56. * size;
    let edge = (x + w) as f32;
    c.polygon(
        &[
            (nose, lamp - 1.),
            (edge, lamp - h as f32 * 0.04),
            (edge, lamp + h as f32 * 0.34),
        ],
        0xfdf6d8,
        15,
    );
    let shadow = [
        (left, road as f32 - 1.),
        (left + 430. * size, road as f32 - 1.),
        (left + 415. * size, road as f32 + 2.),
        (left + 15. * size, road as f32 + 2.),
    ];
    c.polygon(&shadow, 0x05070b, 80);
    let car = Car {
        x: left,
        ground: road as f32,
        size,
        pitch: 0.,
    };
    car.draw(c, 0.3, paint);
    // Rain falls while the song moves.
    let drop = (h / 14).max(2);
    for i in 0..w / 9 {
        let speed = 3 + i % 3;
        let fall = (i * 71 + (pos / 12) as i32 * speed / 3) % (h + drop) - drop;
        let r = Rect(x + (i * 47 + 13) % w, y + fall, 1, drop).cut(r);
        c.fill(r, if i % 4 == 0 { 0x8fa6c4 } else { 0x4d5f7c });
    }
}

pub(super) fn banner(c: &Canvas, r: Rect, pos: u32) {
    scene(c, r, pos, c.theme.color(GREEN));
    let Rect(x, y, w, h) = r;
    for i in 0..10 {
        c.veil(Rect(x, y, w * (10 - i) / 17, h), NIGHT, 14);
    }
}

pub(super) fn preview(c: &Canvas, x: i32, y: i32, main: bool) {
    let r = Rect(x + 4, y + 4, 120, 48);
    if main {
        return scene(c, r, 0, ORANGE);
    }
    c.fill(r, DASH);
    gauge(c, (x + 30) as f32, (y + 28) as f32, 22., 5.4);
    let levels = std::array::from_fn(|i| 0.55 + 0.35 * (i as f32 * 0.5).sin());
    shift_lights(c, Rect(x + 58, y + 10, 62, 36), &levels, 10);
}

pub(super) fn header(c: &Canvas, w: i32) {
    c.fill(Rect(0, 0, w, 4), 0x05070c);
    // Shift lights: green, amber, then red towards the right.
    let n = w / 16;
    for i in 0..n {
        c.fill(Rect(4 + i * 16, 1, 10, 2), rev_color(i, n));
    }
}

pub(super) fn floor(c: &Canvas, w: i32, y: i32, pos: u32) {
    for i in 0..98 {
        c.fill(Rect(0, y + i, w, 1), mix(0x0a0e17, 0x151b28, i as u32));
    }
    c.fill(Rect(0, y, w, 1), 0x9fb0c6);
    c.fill(Rect(0, y + 1, w, 2), 0x4a566b);
    // Coloured light on the wet road stays faint behind the controls.
    for i in 0..w / 46 + 1 {
        let glow = [0xffb765, 0x4fe3d0, 0xff5a4a, 0x6fb6d8][(i * 5 % 4) as usize];
        let x = i * 46 + i * 29 % 31;
        for d in (0..34).step_by(2) {
            let sway = (d / 2 * 7 + i) % 3 - 1;
            let p = 16 * (34 - d) as u32 / 34;
            c.fill(Rect(x + sway, y + 3 + d, 3, 1), mix(0x0e131e, glow, p));
        }
    }
    let shift = (pos / 20 % 60) as i32;
    for i in (-shift..w).step_by(60) {
        c.fill(Rect(i, y + 94, 34, 2), 0x5d6b80);
    }
}

/// Tyre marks and smoke trail the sliding car along the progress bar.
pub(super) fn drift(c: &Canvas, (x, y, n): (i32, i32, i32), left: i32, pos: u32) {
    let ground = y + 7;
    let accent = c.theme.color(GREEN);
    c.fill(Rect(x, y, n, 9), 0x3a4558);
    for i in (0..n).step_by(4) {
        let color = mix(mix(NIGHT, accent, 45), accent, (i * 100 / n.max(1)) as u32);
        c.fill(Rect(x + i, y - 2, 4.min(n - i), 2), color);
    }
    for i in 0..n {
        let sway = ((i as f32 * 0.045).sin() * 1.6).round() as i32;
        for dy in [2, 6] {
            c.fill(Rect(x + i, y + dy + sway / 2, 1, 1), 0x0a0d14);
        }
    }
    let tail = left as f32 + 6.;
    for i in 0..6 {
        let age = ((pos / 100) as f32 * 0.17 + i as f32 / 6.).fract();
        let px = tail - age * 34.;
        if px > x as f32 + 3. {
            let py = ground as f32 - 3. - age * 6.;
            c.disc(px, py, 2.5 + age * 4., 0xc4cedb, 42 - (age * 36.) as u32);
        }
    }
    let sway = ((pos / 100) as f32 * 0.3).sin() * 0.025;
    let car = Car {
        x: left as f32 + 1.,
        ground: ground as f32,
        size: 46. / 440.,
        pitch: 0.06 + sway,
    };
    car.draw(c, (pos / 40) as f32 * 0.7, accent);
}

fn rev_color(i: i32, n: i32) -> u32 {
    match i * 10 / n.max(1) {
        0..=5 => 0x37d67a,
        6..=7 => 0xffc93c,
        _ => RED,
    }
}

fn shift_lights(c: &Canvas, Rect(x, y, w, h): Rect, levels: &spectrum::Levels, n: usize) {
    let (pitch, rows) = (w / n as i32, h / 4);
    for i in 0..n {
        let lit = (deck::level(levels, i, n) * rows as f32).round() as i32;
        for j in 0..rows {
            let color = rev_color(j, rows);
            let r = Rect(x + i as i32 * pitch, y + h - 3 - j * 4, pitch - 2, 3);
            c.fill(r, if j < lit { color } else { mix(DASH, color, 16) });
        }
    }
}

/// Rev counter up to nine; `rev` moves the needle.
fn gauge(c: &Canvas, x: f32, y: f32, r: f32, rev: f32) {
    let turn = |v: f32| (135. + v * 30.).to_radians();
    let at = |v: f32, reach: f32| {
        let (s, k) = turn(v).sin_cos();
        (x + k * r * reach, y + s * r * reach)
    };
    for (k, color) in [
        (1., 0x03050a),
        (0.97, 0x707d90),
        (0.93, 0x222a38),
        (0.9, DASH),
    ] {
        c.disc(x, y, r * k, color, 100);
    }
    let arc = |from: f32, to: f32, inner: f32, outer: f32, color: u32| {
        let n = 14;
        let step = |i: i32| from + (to - from) * i as f32 / n as f32;
        let mut points: Vec<_> = (0..=n).map(|i| at(step(i), outer)).collect();
        points.extend((0..=n).rev().map(|i| at(step(i), inner)));
        c.polygon(&points, color, 100);
    };
    arc(0., 9., 0.83, 0.87, 0x2c3648);
    arc(0., rev.min(7.), 0.83, 0.87, BLUE);
    arc(7., 9., 0.8, 0.87, RED);
    for i in 0..=18 {
        let v = i as f32 / 2.;
        let whole = i % 2 == 0;
        let color = if v >= 7. { RED } else { ICE_WHITE };
        let width = r * if whole { 0.035 } else { 0.018 };
        c.stroke(
            at(v, if whole { 0.68 } else { 0.73 }),
            at(v, 0.79),
            width,
            color,
        );
    }
    let tip = at(rev, 0.76);
    let back = at(rev, -0.12);
    let (dx, dy) = ((tip.1 - y) * 0.045, (x - tip.0) * 0.045);
    let needle = [(back.0 + dx, back.1 + dy), tip, (back.0 - dx, back.1 - dy)];
    c.polygon(&needle, ORANGE, 100);
}

impl App {
    pub(super) fn jdm_radio(&mut self, c: &mut Canvas, p: &Player, pos: u32, toggle: Action) {
        // Woven dashboard with a thin orange seam.
        c.fill(Rect(0, 0, 600, 162), 0x10141d);
        for y in (0..162).step_by(4) {
            for x in (y / 4 % 2 * 4..600).step_by(8) {
                c.fill(Rect(x, y, 4, 4), 0x161b26);
            }
        }
        c.fill(Rect(0, 0, 600, 2), 0x4a566b);
        c.fill(Rect(0, 159, 600, 3), ORANGE);
        c.round(Rect(176, 7, 416, 100), 9, 0x4a566b);
        c.round(Rect(177, 8, 414, 98), 8, 0x05070c);
        let levels = self.deck_levels(p);
        let ink = Ink(ORANGE, 0x140a04, 0x9db0c4, ICE_WHITE, BLUE);
        self.deck_text(c, p, pos, (190, 14, 389), 280, ink);
        shift_lights(c, Rect(487, 34, 96, 46), &levels, 12);
        let hot = p.item.duration > 0 && self.target(Rect(190, 84, 389, 19), Action::Seek);
        let n = (388 * pos as u64 / p.item.duration.max(1) as u64) as i32;
        c.fill(Rect(190, 91, 389, 5), 0x1b2230);
        for i in (0..389).step_by(97) {
            c.fill(Rect(190 + i, 89, 1, 9), 0x4a566b);
        }
        c.fill(Rect(190, 91, n, 5), BLUE);
        c.fill(
            Rect(190 + n - 1, 87, 4, 13),
            if hot { ICE_WHITE } else { ORANGE },
        );

        // The needle follows the music and drops to idle when it stops.
        let power = levels.iter().sum::<f32>() / levels.len() as f32;
        let rev = if p.playing { 1.4 + power * 8. } else { 0.9 };
        gauge(c, 88., 80., 77., rev.min(8.8));
        let hot = self.target(Rect(16, 8, 144, 144), toggle.clone());
        for i in 0..10 {
            let a = (135. + i as f32 * 30.).to_radians();
            let (x, y) = (88. + 43. * a.cos(), 80. + 43. * a.sin());
            let color = if i >= 7 { RED } else { ICE_WHITE };
            let r = Rect(x.round() as i32 - 8, y.round() as i32 - 8, 16, 16);
            c.center(r, &i.to_string(), 12, 700, color);
        }
        c.disc(88., 80., 22., 0x707d90, 100);
        c.disc(88., 80., 20.5, if hot { ORANGE } else { 0x161c29 }, 100);
        c.icon(
            Rect(68, 60, 40, 40),
            if p.playing { "\u{e769}" } else { "\u{e768}" },
            20,
            if hot { ICE_WHITE } else { BLUE },
        );
        c.center(Rect(58, 129, 60, 14), "x1000", 10, 600, 0x8c97a8);
        let keys = self.deck_keys(
            p,
            toggle,
            [
                Rect(186, 114, 40, 38),
                Rect(231, 114, 40, 38),
                Rect(66, 58, 44, 44),
                Rect(276, 114, 40, 38),
                Rect(321, 114, 40, 38),
                Rect(366, 114, 40, 38),
                Rect(548, 114, 40, 38),
            ],
        );
        for (_, k) in keys.iter().enumerate().filter(|(i, _)| *i != 2) {
            let Rect(x, y, w, h) = k.r;
            c.round(k.r, 6, 0x03050a);
            c.round(
                Rect(x + 1, y + 1, w - 2, h - 2),
                5,
                if k.hot { 0x3a4558 } else { 0x222a38 },
            );
            c.fill(Rect(x + 6, y + 2, w - 12, 1), 0x707d90);
            let color = if k.hot || k.on { ICE_WHITE } else { 0xb9c6d6 };
            c.icon(Rect(x, y, w, h - 5), k.icon, 16, color);
            // Lamp below the symbol, as on dashboard switches.
            let lamp = if k.on { ORANGE } else { 0x46536a };
            c.fill(Rect(x + w / 2 - 8, y + h - 8, 16, 3), lamp);
        }
        c.round(Rect(414, 113, 127, 40), 7, 0x05070c);
        self.mini_sliders(c, Rect(419, 115, 117, 36), p.volume);
    }
}
