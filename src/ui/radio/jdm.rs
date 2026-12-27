//! JDM: a wet night expressway, a tuned coupe and a rev counter.
use super::*;

const NIGHT: u32 = 0x0d111c;
const ICE_WHITE: u32 = 0xeef3f8;
const ASPHALT: u32 = 0x161c29;
const RED: u32 = 0xff3b30;
const DASH: u32 = 0x0a0e17;
const ORANGE: u32 = 0xff6a1a;

type Point = (f32, f32);

const CAR_LENGTH: f32 = 430.;
const REAR_AXLE: f32 = 78.;
const FRONT_AXLE: f32 = 340.;
const TYRE: f32 = 34.;
const TAIL_LAMP: Point = (16., 74.);
const HEAD_LAMP: Point = (412., 59.);

/// Right-facing profile. Heights are measured up from the tyre contact patches.
struct Car {
    x: f32,
    ground: f32,
    size: f32,
    /// Nose up when positive, in radians, around the rear wheel.
    pitch: f32,
}
impl Car {
    fn at(&self, (x, y): Point) -> Point {
        let (dx, dy) = (x - REAR_AXLE, y - TYRE);
        let (s, k) = self.pitch.sin_cos();
        let (rx, ry) = (REAR_AXLE + dx * k - dy * s, TYRE + dx * s + dy * k);
        (self.x + rx * self.size, self.ground - ry * self.size)
    }

    fn part(&self, c: &Canvas, points: &[Point], color: u32) {
        let points: Vec<_> = points.iter().map(|&p| self.at(p)).collect();
        c.polygon(&points, color, 100);
    }

    // Cubic segments, each given as two control points and an end point.
    fn outline(&self, start: Point, curves: &[[Point; 3]]) -> Vec<Point> {
        let steps = if self.size < 0.15 { 4 } else { 8 };
        let mut points = Vec::with_capacity(1 + curves.len() * steps);
        let mut a = start;
        points.push(self.at(a));
        for &[b, d, end] in curves {
            for i in 1..=steps {
                let t = i as f32 / steps as f32;
                let u = 1. - t;
                let blend = |a, b, d, e| {
                    u * u * u * a + 3. * u * u * t * b + 3. * u * t * t * d + t * t * t * e
                };
                points.push(self.at((blend(a.0, b.0, d.0, end.0), blend(a.1, b.1, d.1, end.1))));
            }
            a = end;
        }
        points
    }

    fn panel(&self, c: &Canvas, start: Point, curves: &[[Point; 3]], color: u32) {
        c.polygon(&self.outline(start, curves), color, 100);
    }

    fn draw(&self, c: &Canvas, turn: f32, paint: u32) {
        let small = self.size < 0.15;
        let shade = mix(paint, 0x200f25, 40);
        let sill = mix(paint, 0x161322, 64);
        let light = mix(paint, 0xffe4cc, 38);
        let trim = 0x10141e;

        // Feather the contact shadow without pitching it with the chassis.
        for (rx, ry, opacity) in [(219., 9., 20), (205., 6., 27), (177., 3.5, 38)] {
            soft_oval(
                c,
                (self.x + CAR_LENGTH * 0.5 * self.size, self.ground),
                (rx * self.size, ry * self.size),
                0x05060a,
                opacity,
            );
        }

        // The spoiler sits just above the hatch lip on short, raked mounts.
        for x in [21., 46.] {
            self.part(
                c,
                &[(x, 85.), (x + 7., 87.), (x + 2., 109.), (x - 4., 109.)],
                shade,
            );
        }
        self.part(
            c,
            &[
                (7., 115.),
                (12., 105.),
                (57., 104.),
                (66., 111.),
                (60., 113.),
            ],
            sill,
        );
        self.part(
            c,
            &[(7., 115.), (60., 113.), (66., 111.), (12., 110.)],
            light,
        );

        // The hatch and roof share a tangent. The hood swells over the front
        // axle, then rolls down into a short bumper with a nearly vertical face.
        let body = self.outline(
            (17., 14.),
            &[
                [(7., 15.), (4., 23.), (3., 36.)],
                [(0., 53.), (1., 68.), (10., 78.)],
                [(17., 86.), (36., 89.), (54., 95.)],
                [(102., 105.), (146., 130.), (200., 130.)],
                [(234., 130.), (259., 104.), (280., 91.)],
                [(307., 89.), (317., 95.), (345., 91.)],
                [(374., 89.), (396., 80.), (412., 67.)],
                [(426., 56.), (429., 45.), (428., 27.)],
                [(428., 19.), (429., 14.), (430., 11.)],
                [(428., 8.), (421., 7.), (414., 7.)],
                [(313., 8.), (137., 8.), (17., 14.)],
            ],
        );

        c.shaded_polygon(
            &body,
            [
                (0., mix(paint, 0xffddbd, 24)),
                (0.21, paint),
                (0.36, mix(paint, 0xffd7ad, 28)),
                (0.48, paint),
                (0.72, shade),
                (0.89, mix(paint, 0x211528, 31)),
                (1., sill),
            ],
        );

        // The rocker and bumper lip pick up a narrow reflection near the road.
        self.panel(
            c,
            (15., 18.),
            &[
                [(76., 13.), (133., 15.), (186., 15.)],
                [(264., 14.), (391., 11.), (429., 14.)],
                [(429., 12.), (430., 12.), (430., 11.)],
                [(428., 8.), (421., 7.), (414., 7.)],
                [(309., 8.), (134., 8.), (17., 14.)],
            ],
            sill,
        );
        self.panel(
            c,
            (19., 72.),
            &[
                [(41., 84.), (64., 89.), (92., 88.)],
                [(129., 88.), (148., 80.), (197., 80.)],
                [(253., 80.), (299., 91.), (339., 87.)],
                [(371., 86.), (391., 77.), (405., 69.)],
                [(379., 79.), (362., 84.), (338., 84.)],
                [(290., 87.), (250., 77.), (196., 78.)],
                [(149., 78.), (123., 85.), (91., 85.)],
                [(65., 85.), (37., 79.), (19., 72.)],
            ],
            light,
        );

        if !small {
            // Soft rolls in the sheet metal taper into the shoulder.
            for (x, reach, peak) in [(REAR_AXLE, 57., 83.), (FRONT_AXLE, 52., 81.)] {
                self.panel(
                    c,
                    (x - reach, 53.),
                    &[
                        [(x - 41., 74.), (x - 24., peak), (x, peak)],
                        [(x + 27., peak), (x + 43., 67.), (x + reach, 49.)],
                        [(x + 39., 65.), (x + 23., peak - 6.), (x, peak - 6.)],
                        [(x - 24., peak - 6.), (x - 39., 70.), (x - reach, 53.)],
                    ],
                    mix(paint, 0xffd9ae, 16),
                );
            }
        }

        // A single curved opening with a triangular quarter light behind the B-pillar.
        self.panel(
            c,
            (112., 97.),
            &[
                [(127., 113.), (169., 126.), (200., 126.)],
                [(229., 126.), (252., 108.), (273., 91.)],
                [(245., 87.), (195., 87.), (155., 88.)],
                [(136., 88.), (120., 89.), (112., 89.)],
            ],
            trim,
        );
        self.panel(
            c,
            (118., 97.),
            &[
                [(125., 104.), (137., 110.), (150., 114.)],
                [(150., 106.), (149., 98.), (149., 92.)],
                [(136., 92.), (126., 92.), (118., 92.)],
            ],
            0x3d5164,
        );
        self.panel(
            c,
            (158., 116.),
            &[
                [(173., 121.), (189., 123.), (200., 123.)],
                [(227., 123.), (248., 106.), (265., 94.)],
                [(231., 91.), (187., 91.), (156., 92.)],
            ],
            0x304559,
        );
        if !small {
            self.panel(
                c,
                (158., 116.),
                &[
                    [(177., 122.), (190., 123.), (200., 123.)],
                    [(219., 123.), (233., 115.), (248., 104.)],
                    [(215., 113.), (184., 105.), (157., 100.)],
                ],
                0x526c81,
            );
            self.panel(
                c,
                (144., 83.),
                &[
                    [(142., 68.), (141., 49.), (152., 34.)],
                    [(158., 25.), (166., 23.), (185., 23.)],
                    [(215., 22.), (257., 23.), (278., 23.)],
                    [(283., 33.), (284., 59.), (281., 77.)],
                    [(287., 62.), (286., 35.), (279., 21.)],
                    [(252., 21.), (211., 20.), (185., 21.)],
                    [(165., 21.), (156., 22.), (150., 32.)],
                    [(139., 47.), (139., 66.), (144., 83.)],
                ],
                mix(paint, 0x1a121b, 49),
            );
            self.panel(
                c,
                (115., 16.),
                &[
                    [(156., 19.), (221., 17.), (281., 16.)],
                    [(259., 12.), (170., 12.), (115., 14.)],
                ],
                mix(paint, 0xffd4ad, 19),
            );
            self.part(
                c,
                &[(395., 31.), (425., 34.), (425., 27.), (397., 23.)],
                sill,
            );
        }
        // Z33's upright metal pull and the mirror at the base of the A-pillar.
        self.part(
            c,
            &[(147., 68.), (155., 68.), (158., 88.), (150., 89.)],
            sill,
        );
        self.part(
            c,
            &[(149., 70.), (154., 70.), (156., 87.), (151., 88.)],
            0xdce0e4,
        );
        self.panel(
            c,
            (247., 91.),
            &[
                [(248., 98.), (256., 101.), (264., 98.)],
                [(273., 94.), (268., 89.), (263., 88.)],
                [(256., 88.), (250., 89.), (247., 91.)],
            ],
            shade,
        );
        self.part(
            c,
            &[(250., 94.), (257., 98.), (264., 97.), (268., 94.)],
            light,
        );

        // Lamps follow the curves of the rear corner and front fender.
        self.panel(
            c,
            (7., 72.),
            &[
                [(12., 82.), (26., 87.), (51., 90.)],
                [(42., 84.), (27., 73.), (10., 68.)],
            ],
            0x841b37,
        );
        self.panel(
            c,
            (8., 74.),
            &[
                [(15., 82.), (31., 86.), (47., 88.)],
                [(34., 81.), (22., 76.), (8., 72.)],
            ],
            0xff4a59,
        );
        self.panel(
            c,
            (373., 80.),
            &[
                [(392., 80.), (411., 69.), (421., 56.)],
                [(412., 53.), (401., 60.), (395., 65.)],
                [(385., 72.), (377., 76.), (373., 80.)],
            ],
            0x49546a,
        );
        self.panel(
            c,
            (377., 79.),
            &[
                [(394., 77.), (411., 67.), (419., 57.)],
                [(410., 57.), (400., 64.), (394., 68.)],
                [(385., 74.), (381., 76.), (377., 79.)],
            ],
            0xe8f3fa,
        );

        for axle in [REAR_AXLE, FRONT_AXLE] {
            self.wheel(c, axle, turn, small);
        }
    }

    fn wheel(&self, c: &Canvas, x: f32, turn: f32, small: bool) {
        self.panel(
            c,
            (x - 27., 10.),
            &[
                [(x - 34., 16.), (x - 37.5, 24.), (x - 37.5, 34.)],
                [(x - 37.5, 56.), (x - 21., 71.), (x, 71.)],
                [(x + 21., 71.), (x + 37.5, 56.), (x + 37.5, 34.)],
                [(x + 37.5, 24.), (x + 34., 16.), (x + 27., 10.)],
            ],
            0x17121c,
        );
        let (px, py) = self.at((x, TYRE));
        let s = self.size;
        let disc = |r, color| c.disc(px, py, r * s, color, 100);
        disc(TYRE, 0x090c12);
        if small {
            disc(27., 0x29313e);
            let spokes: [_; 24] = std::array::from_fn(|i| {
                let angle = turn + (i / 4) as f32 * std::f32::consts::TAU / 6.;
                let (r, offset) = [(10., -0.26), (25., -0.13), (25., 0.13), (10., 0.26)][i % 4];
                let (sin, cos) = (angle + offset).sin_cos();
                (px + r * s * cos, py + r * s * sin)
            });
            c.polygon(&spokes, 0x87929e, 100);
            disc(5., 0x343d49);
            return;
        }
        disc(29.5, 0x687482);
        disc(27.5, 0x313945);
        disc(25., 0x141b25);
        disc(19., 0x454e59);
        self.part(
            c,
            &[
                (x + 13., 43.),
                (x + 20., 43.),
                (x + 23., 35.),
                (x + 19., 27.),
                (x + 13., 29.),
            ],
            0xd73c44,
        );
        for i in 0..6 {
            let angle = turn + i as f32 * std::f32::consts::TAU / 6.;
            let (sin, cos) = angle.sin_cos();
            let spoke = |r, d| (px + s * (r * cos - d * sin), py + s * (r * sin + d * cos));
            let root = spoke(5., -3.5);
            let tip = spoke(27., -4.);
            c.polygon(&[root, tip, spoke(27., 2.), spoke(7., 4.5)], 0x707b88, 100);
            c.polygon(
                &[root, tip, spoke(24., -2.), spoke(7., -0.5)],
                0xa1aab3,
                100,
            );
        }
        disc(7.5, 0x343d49);
        disc(4.3, 0x85909d);
    }
}

fn soft_oval(c: &Canvas, (x, y): Point, (rx, ry): Point, color: u32, opacity: u32) {
    let points: [_; 20] = std::array::from_fn(|i| {
        let (s, k) = (i as f32 * std::f32::consts::TAU / 20.).sin_cos();
        (x + k * rx, y + s * ry)
    });
    c.polygon(&points, color, opacity);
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

    let size = h as f32 * 1.62 / CAR_LENGTH;
    let left = x as f32 + w as f32 - h as f32 * 2.02;
    let road = y + h * 86 / 100;
    // The wet road catches a compressed, diffuse body reflection.
    for (reach, depth, opacity) in [(216., 14., 8), (197., 8., 12), (185., 4., 20)] {
        soft_oval(
            c,
            (left + CAR_LENGTH * 0.5 * size, road as f32 + 8. * size),
            (reach * size, depth * size),
            paint,
            opacity,
        );
    }
    let car = Car {
        x: left,
        ground: road as f32,
        size,
        pitch: 0.,
    };
    let (nose, lamp) = car.at(HEAD_LAMP);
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
    let (tail, lamp) = car.at(TAIL_LAMP);
    soft_oval(c, (tail, lamp), (38. * size, 15. * size), 0xff334b, 14);
    // Rain falls while the song moves.
    let drop = (h / 14).max(2);
    for i in 0..w / 9 {
        let speed = 3 + i % 3;
        let fall = (i * 71 + (pos / 12) as i32 * speed / 3) % (h + drop) - drop;
        let r = Rect(x + (i * 47 + 13) % w, y + fall, 1, drop).cut(r);
        c.fill(r, if i % 4 == 0 { 0x8fa6c4 } else { 0x4d5f7c });
    }
    car.draw(c, 0.3, paint);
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
    let sway = ((pos / 100) as f32 * 0.3).sin() * 0.025;
    let car = Car {
        x: left as f32 + 1.,
        ground: ground as f32,
        size: 46. / CAR_LENGTH,
        pitch: 0.06 + sway,
    };
    let (tail, contact) = car.at((REAR_AXLE, 0.));
    let marked = n.min(tail.round() as i32 - x);
    for i in 0..marked {
        let sway = ((i as f32 * 0.045).sin() * 0.8).round() as i32;
        for offset in [-5, -1] {
            c.fill(
                Rect(x + i, contact.round() as i32 + offset + sway, 1, 1),
                0x0a0d14,
            );
        }
    }
    for i in 0..6 {
        let age = ((pos / 100) as f32 * 0.17 + i as f32 / 6.).fract();
        let px = tail - age * 34.;
        if px > x as f32 + 3. {
            let py = contact - 2. - age * 7.;
            c.disc(px, py, 2.5 + age * 4., 0xc4cedb, 42 - (age * 36.) as u32);
        }
    }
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
