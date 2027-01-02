//! The third look of the box: a cylinder that turns around its upright axis, with a picture of
//! each program on its outside. It is seen from a little above, so the far side can be seen over
//! the near one, through the glass.
//!
//! Every picture is drawn as narrow upright strips, each as high as its distance makes it. That
//! bends it around the cylinder without a shader of its own; what is round or soft is already in
//! the picture, with an empty edge around it, so no strip shows.
use crate::{apps::Pixels, draw::*, view::MARGIN};
use std::f32::consts::{PI, TAU};
use windows::Win32::Graphics::Direct2D::{Common::*, *};
use windows_numerics::Matrix3x2;

/// A picture at its largest.
pub const FACE: (f32, f32) = (236.0, 150.0);
const GAP: f32 = 22.0;
/// From the eye to the nearest point of the cylinder.
const EYE: f32 = 900.0;
/// How far the far side is lifted, by distance.
const LIFT: f32 = 0.19;
/// The cylinder above and below the pictures.
const BAND: f32 = 14.0;
/// The chosen one comes this much closer.
const NEAR: f32 = 0.07;
/// The thinnest cylinder; its pictures would be bent too much.
const THIN: f32 = 250.0;
/// Fewer pictures would leave one alone in front.
const FEWEST: usize = 6;
/// Around the frame of the chosen one, for its glow.
pub const GLOW: f32 = 18.0;
/// Empty edge around every picture.
const EDGE: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    /// Programs.
    count: usize,
    /// Pictures on the cylinder. A few programs go around more than once, so that the next one
    /// is always seen beside the one in front.
    places: usize,
    r: f32,
    /// Size of everything; less than 1 on small screens.
    k: f32,
    /// Where the middle of the nearest picture is, in dips of the window.
    at: (f32, f32),
}

/// A point of the cylinder on the screen: across, the middle of its height, and its scale.
#[derive(Clone, Copy, Debug)]
struct Spot {
    x: f32,
    y: f32,
    k: f32,
}

impl Wheel {
    /// As large as `room` and `high` allow, with its middle at `middle`.
    pub fn new(count: usize, middle: f32, top: f32, room: f32, high: f32) -> Wheel {
        let count = count.max(1);
        let places = if count == 1 { 1 } else { count * FEWEST.div_ceil(count) };
        let r = (places as f32 * (FACE.0 + GAP) / TAU).max(THIN);
        let mut w = Wheel { count, places, r, k: 1.0, at: (0.0, 0.0) };
        let (wide, tall) = w.size();
        w.k = (room / wide).min(high / tall).min(1.0);
        w.at = (middle, top + w.above() * w.k);
        w
    }
    /// The angle behind which the outside cannot be seen any more.
    fn rim(&self) -> f32 {
        (self.r / (self.r + EYE)).acos()
    }
    fn spot(&self, angle: f32) -> Spot {
        let z = self.r * (1.0 - angle.cos());
        let k = EYE / (EYE + z) * self.k;
        Spot { x: self.at.0 + self.r * angle.sin() * k, y: self.at.1 - z * LIFT * k, k }
    }
    /// From the middle of the nearest picture to the top of the whole at scale 1.
    fn above(&self) -> f32 {
        let far = EYE / (EYE + 2.0 * self.r);
        let half = FACE.1 / 2.0 + BAND;
        (FACE.1 / 2.0 * (1.0 + NEAR) + GLOW * 0.5).max((half + 2.0 * self.r * LIFT) * far + 2.0).max(half + 2.0)
    }
    pub fn size(&self) -> (f32, f32) {
        let rim = self.rim();
        let wide = 2.0 * self.r * rim.sin() * EYE / (EYE + self.r * (1.0 - rim.cos()));
        ((wide + 8.0) * self.k, (self.above() + (FACE.1 / 2.0 * (1.0 + NEAR) + GLOW * 0.5).max(FACE.1 / 2.0 + BAND + 2.0)) * self.k)
    }
    /// The nearest picture.
    pub fn front(&self) -> [f32; 4] {
        let (w, h) = (FACE.0 * self.k, FACE.1 * self.k);
        [self.at.0 - w / 2.0, self.at.1 - h / 2.0, w, h]
    }
    /// How far the pointer goes for one picture.
    pub fn step(&self) -> f32 {
        TAU * self.r / self.places as f32 * self.k
    }
    /// The turn at which picture `n` is in front, by the shorter way from `now`.
    pub fn turn_to(&self, n: usize, now: f32) -> f32 {
        let c = self.count as f32;
        let d = (n as f32 - now).rem_euclid(c);
        now + if d > c / 2.0 { d - c } else { d }
    }
    /// The picture in front.
    pub fn chosen(&self, turn: f32) -> usize {
        (turn.round() as i64).rem_euclid(self.count as i64) as usize
    }
    /// The program whose picture is at a place.
    fn app(&self, place: usize) -> usize {
        place % self.count
    }
    /// Where the middle of the picture at a place is, from -PI to PI, 0 in front.
    fn angle(&self, n: usize, turn: f32) -> f32 {
        let a = (n as f32 - turn) / self.places as f32 * TAU;
        (a + PI).rem_euclid(TAU) - PI
    }
    /// 1 in front, 0 once the next one is halfway there.
    fn close(&self, n: usize, turn: f32) -> f32 {
        let d = self.angle(n, turn).abs() / TAU * self.places as f32;
        let x = ((0.5 - d) / 0.14).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    }
    /// The picture at a point, only on the near side.
    pub fn hit(&self, p: (f32, f32), turn: f32) -> Option<usize> {
        let rim = self.rim();
        let half = FACE.0 / 2.0 / self.r;
        (0..self.places)
            .filter(|n| {
                let a = self.angle(*n, turn);
                let (from, to) = ((a - half).max(-rim), (a + half).min(rim));
                if from >= to {
                    return false;
                }
                let (l, r) = (self.spot(from), self.spot(to));
                if p.0 < l.x || p.0 >= r.x {
                    return false;
                }
                let t = (p.0 - l.x) / (r.x - l.x).max(0.1);
                let (y, k) = (l.y + (r.y - l.y) * t, l.k + (r.k - l.k) * t);
                (p.1 - y).abs() < FACE.1 / 2.0 * k
            })
            .min_by(|a, b| self.angle(*a, turn).abs().total_cmp(&self.angle(*b, turn).abs()))
            .map(|n| self.app(n))
    }

    /// Strips of a picture `size` dips large around `angle`, on the near or the far side: where
    /// the middle of its left and right edge goes, its height, and which part of the picture from
    /// 0 to 1 it is. On the far side left is right of right.
    fn strips(&self, angle: f32, size: (f32, f32), far: bool, s: f32) -> Vec<([(f32, f32); 2], f32, [f32; 2])> {
        let rim = self.rim();
        let half = size.0 / 2.0 / self.r;
        let mut out = vec![];
        // On the far side the picture is seen from behind, and may reach over the seam.
        let parts = if far { [(rim, TAU - rim), (rim - TAU, -rim)] } else { [(-rim, rim), (0.0, 0.0)] };
        for (lo, hi) in parts {
            let (from, to) = ((angle - half).max(lo), (angle + half).min(hi));
            if from >= to {
                continue;
            }
            let px = (self.spot(from).x - self.spot(to).x).abs() * s;
            let n = (px / if far { 4.0 } else { 2.5 }).ceil().clamp(2.0, 160.0);
            let mut a = self.spot(from);
            for i in 0..n as usize {
                let (t0, t1) = (from + (to - from) * i as f32 / n, from + (to - from) * (i + 1) as f32 / n);
                let b = self.spot(t1);
                out.push(([(a.x, a.y), (b.x, b.y)], size.1 * (a.k + b.k) / 2.0, [t0, t1].map(|t| ((t - angle + half) / (2.0 * half)).clamp(0.0, 1.0))));
                a = b;
            }
        }
        out
    }
    fn bend(&self, i: &Ink, b: &ID2D1Bitmap1, angle: f32, size: (f32, f32), far: bool, alpha: f32) {
        if alpha <= 0.004 {
            return;
        }
        unsafe {
            let z = b.GetSize();
            let mut old = Matrix3x2::default();
            i.g.d2d.GetTransform(&mut old);
            for ([l, r], h, [u0, u1]) in self.strips(angle, size, far, i.s) {
                let (from, to) = (u0 * z.width, u1 * z.width);
                if to - from < 0.01 {
                    continue;
                }
                // Each leans the way its middle line does, or steps would show at the sides.
                let (kx, lean, ky) = ((r.0 - l.0) / (to - from), (r.1 - l.1) / (to - from), h / z.height);
                let (x, y) = (l.0 - from * kx, l.1 - h / 2.0 - from * lean);
                i.g.d2d.SetTransform(&Matrix3x2 {
                    M11: kx * old.M11,
                    M12: lean * old.M22,
                    M21: 0.0,
                    M22: ky * old.M22,
                    M31: x * old.M11 + old.M31,
                    M32: y * old.M22 + old.M32,
                });
                let part = D2D_RECT_F { left: from, top: 0.0, right: to, bottom: z.height };
                i.g.d2d.DrawBitmap(b, Some(&part), alpha, D2D1_INTERPOLATION_MODE_LINEAR, Some(&part), None);
            }
            i.g.d2d.SetTransform(&old);
        }
    }
    /// The edge of the cylinder at a height, `w` thick.
    fn edge(&self, i: &Ink, v: f32, (from, to): (f32, f32), w: f32, c: [f32; 3], a: f32) {
        let n = 64;
        let p: Vec<Spot> = (0..=n).map(|j| self.spot(from + (to - from) * j as f32 / n as f32)).collect();
        let up = p.iter().map(|s| (s.x, s.y + v * s.k - w / 2.0));
        let down = p.iter().rev().map(|s| (s.x, s.y + v * s.k + w / 2.0));
        i.g.poly(&up.chain(down).collect::<Vec<_>>(), 0.0, c, a);
    }
    /// The surface itself between two angles.
    fn side(&self, i: &Ink, (from, to): (f32, f32), c: [f32; 3], a: f32) {
        let half = FACE.1 / 2.0 + BAND;
        let n = 48;
        let p: Vec<Spot> = (0..=n).map(|j| self.spot(from + (to - from) * j as f32 / n as f32)).collect();
        let up = p.iter().map(|s| (s.x, s.y - half * s.k));
        let down = p.iter().rev().map(|s| (s.x, s.y + half * s.k));
        i.g.poly(&up.chain(down).collect::<Vec<_>>(), 0.0, c, a);
    }

    /// `face` finds the finished picture of a program, `frame` is that of `frame()` and `shade`
    /// that of `shade()`; `c` is the colour of what is written on the glass.
    pub fn draw(&self, i: &Ink, turn: f32, c: [f32; 3], face: &dyn Fn(usize) -> Option<ID2D1Bitmap1>, frame: Option<ID2D1Bitmap1>, shade: Option<ID2D1Bitmap1>) {
        let rim = self.rim();
        let half = FACE.1 / 2.0 + BAND;
        let full = |grow: f32| ((FACE.0 + 2.0 * EDGE) * grow, (FACE.1 + 2.0 * EDGE) * grow);
        let mut all: Vec<(usize, f32)> = (0..self.places).map(|n| (n, self.angle(n, turn))).collect();
        all.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        unsafe { i.g.d2d.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED) };
        for (n, a) in &all {
            if let Some(b) = face(self.app(*n)) {
                self.bend(i, &b, *a, full(1.0), true, 0.34);
            }
        }
        unsafe { i.g.d2d.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
        self.edge(i, -half, (rim, TAU - rim), 1.2, c, 0.28);
        self.edge(i, half, (rim, TAU - rim), 1.2, c, 0.12);
        // Light falls on it from the left, and a little comes back on the right.
        self.side(i, (-rim, rim), c, 0.07);
        for (l, r, a) in [(0.55, 0.9, 0.035), (0.62, 0.82, 0.05), (-0.8, -0.66, 0.03)] {
            self.side(i, (-rim * r, -rim * l), c, a);
        }
        self.edge(i, -half, (-rim, rim), 1.4, c, 0.5);
        self.edge(i, half, (-rim, rim), 1.4, c, 0.3);
        unsafe { i.g.d2d.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED) };
        for (n, a) in &all {
            let close = self.close(*n, turn);
            let size = full(1.0 + NEAR * close);
            if let Some(f) = frame.as_ref().filter(|_| close > 0.0) {
                let more = 2.0 * (GLOW - EDGE);
                self.bend(i, f, *a, (size.0 + more, size.1 + more), false, close);
            }
            if let Some(b) = face(self.app(*n)) {
                self.bend(i, &b, *a, size, false, 1.0);
            }
            // Further around it gets darker.
            if let Some(b) = &shade {
                self.bend(i, b, *a, size, false, (0.16 * (1.0 - close) + 0.42 * (a.abs() / rim).min(1.0).powi(2)).min(0.6));
            }
        }
        unsafe { i.g.d2d.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
    }
}

/// How far inside a rectangle with round corners a point is, in px; negative outside.
fn inside(x: f32, y: f32, [l, t, w, h]: [f32; 4], r: f32) -> f32 {
    let (dx, dy) = ((x - l - w / 2.0).abs() - w / 2.0 + r, (y - t - h / 2.0).abs() - h / 2.0 + r);
    r - dx.max(0.0).hypot(dy.max(0.0)) - dx.max(dy).min(0.0)
}
const ROUND: f32 = 13.0;

/// Average of a part of a picture, or the nearest pixels where it is smaller than one.
fn sample((w, h, px): &Pixels, x: f32, y: f32, step: f32) -> [f32; 4] {
    let (w, h) = (*w as i32, *h as i32);
    let n = (step.ceil() as i32).clamp(1, 8);
    let mut sum = [0f32; 4];
    for j in 0..n {
        for i in 0..n {
            let (u, v) = (x + step * ((i as f32 + 0.5) / n as f32 - 0.5) - 0.5, y + step * ((j as f32 + 0.5) / n as f32 - 0.5) - 0.5);
            let (fu, fv) = (u - u.floor(), v - v.floor());
            for (du, dv, a) in [(0, 0, (1.0 - fu) * (1.0 - fv)), (1, 0, fu * (1.0 - fv)), (0, 1, (1.0 - fu) * fv), (1, 1, fu * fv)] {
                let at = ((v.floor() as i32 + dv).clamp(0, h - 1) * w + (u.floor() as i32 + du).clamp(0, w - 1)) as usize * 4;
                for k in 0..4 {
                    sum[k] += px[at + k] as f32 * a;
                }
            }
        }
    }
    sum.map(|v| v / (n * n) as f32)
}

/// The finished picture of a program: its window with round corners and the icon in the corner,
/// or in the middle while the window cannot be seen. `s` is pixels by dip.
pub fn face(window: &Pixels, sharp: bool, icon: Option<&Pixels>, s: f32) -> Pixels {
    let (w, h) = (((FACE.0 + 2.0 * EDGE) * s) as u32, ((FACE.1 + 2.0 * EDGE) * s) as u32);
    let e = EDGE * s;
    let r = [e, e, w as f32 - 2.0 * e, h as f32 - 2.0 * e];
    // Cut where it does not fit, as in the other looks, but the title bar stays.
    let k = (r[2] / window.0.max(1) as f32).max(r[3] / window.1.max(1) as f32);
    let left = (window.0 as f32 - r[2] / k) / 2.0;
    let size = if sharp { 34.0 * s } else { 56.0 * s };
    let badge = if sharp { (r[0] + r[2] - size - 7.0 * s, r[1] + r[3] - size - 7.0 * s) } else { ((w as f32 - size) / 2.0, (h as f32 - size) / 2.0) };
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            let a = (inside(x, y, r, ROUND * s) + 0.5).clamp(0.0, 1.0);
            if a == 0.0 {
                out.extend([0; 4]);
                continue;
            }
            let mut c = sample(window, left + (x - r[0]) / k, (y - r[1]) / k, 1.0 / k);
            if let Some(i) = icon.filter(|_| x >= badge.0 && x < badge.0 + size && y >= badge.1 && y < badge.1 + size) {
                let z = i.0.max(1) as f32 / size;
                let o = sample(i, (x - badge.0) * z, (y - badge.1) * i.1.max(1) as f32 / size, z);
                for n in 0..3 {
                    c[n] = o[n] + c[n] * (1.0 - o[3] / 255.0);
                }
            }
            out.extend([c[0] * a, c[1] * a, c[2] * a, 255.0 * a].map(|v| v.round().clamp(0.0, 255.0) as u8));
        }
    }
    (w, h, out)
}
/// Black in the shape of a picture.
pub fn shade(s: f32) -> Pixels {
    shape(s, 0.0, |d| ([0.0; 3], (d + 0.5).clamp(0.0, 1.0)))
}
/// A line in the colour of what is switched on around a picture, and its light around that.
pub fn frame(s: f32, c: [f32; 3]) -> Pixels {
    let line = 4.5 * s;
    shape(s, GLOW - EDGE, |d| {
        if d >= 0.0 {
            return (c, 1.0);
        }
        let solid = (line + d + 0.5).clamp(0.0, 1.0);
        let light = (1.0 - (-d - line).max(0.0) / ((GLOW - 2.0) * s - line)).clamp(0.0, 1.0);
        (c, solid.max(light * light * 0.5))
    })
}
/// `look` gets how far inside the picture a pixel is, and gives its colour and alpha.
fn shape(s: f32, more: f32, look: impl Fn(f32) -> ([f32; 3], f32)) -> Pixels {
    let (w, h) = (((FACE.0 + 2.0 * (EDGE + more)) * s) as u32, ((FACE.1 + 2.0 * (EDGE + more)) * s) as u32);
    let e = (EDGE + more) * s;
    let r = [e, e, w as f32 - 2.0 * e, h as f32 - 2.0 * e];
    let px = (0..w * h).flat_map(|i| {
        let ([cr, cg, cb], a) = look(inside((i % w) as f32 + 0.5, (i / w) as f32 + 0.5, r, ROUND * s));
        [cb * a, cg * a, cr * a, a].map(|v| (v * 255.0).round() as u8)
    });
    (w, h, px.collect())
}
/// Room for it in the window, above the name.
pub const HIGH: f32 = 268.0;
pub const TOP: f32 = MARGIN + 18.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_and_turns() {
        for (room, high) in [(1200.0, HIGH), (700.0, 200.0), (400.0, 150.0)] {
            for n in 1..=24 {
                let w = Wheel::new(n, 640.0, TOP, room, high);
                let (x, y) = w.size();
                assert!(x <= room + 0.1 && y <= high + 0.1 && w.k > 0.3, "{n} {room}: {x} {y} {}", w.k);
                // Nothing is drawn outside of it.
                for j in 0..w.places {
                    for far in [false, true] {
                        for (e, h, u) in w.strips(w.angle(j, 0.3), (FACE.0, FACE.1), far, 1.5) {
                            assert_eq!(e[1].0 < e[0].0, far);
                            assert!(u[0] < u[1]);
                            for p in e {
                                assert!((p.0 - 640.0).abs() <= x / 2.0 + 0.1, "{n} {p:?}");
                                assert!(p.1 - h / 2.0 >= TOP - 0.1 && p.1 + h / 2.0 <= TOP + y + 0.1, "{n} {p:?}");
                            }
                        }
                    }
                }
                let f = w.front();
                let mid = (f[0] + f[2] / 2.0, f[1] + f[3] / 2.0);
                for t in 0..n {
                    assert_eq!((w.hit(mid, t as f32), w.chosen(t as f32)), (Some(t), t));
                }
                assert_eq!(w.hit((mid.0, f[1] + f[3] + 40.0), 0.0), None);
            }
        }
    }

    #[test]
    fn takes_the_shorter_way() {
        let w = Wheel::new(6, 0.0, 0.0, 1200.0, HIGH);
        assert_eq!((w.turn_to(1, 0.0), w.turn_to(5, 0.0), w.turn_to(0, 5.0), w.turn_to(0, 17.0)), (1.0, -1.0, 6.0, 18.0));
        assert_eq!((w.chosen(-1.2), w.chosen(13.0)), (5, 1));
        let two = Wheel::new(2, 0.0, 0.0, 1200.0, HIGH);
        assert_eq!((two.places, two.app(3), Wheel::new(5, 0.0, 0.0, 1200.0, HIGH).places), (6, 1, 10));
        // With two, on is always on.
        assert_eq!(Wheel::new(2, 0.0, 0.0, 1200.0, HIGH).turn_to(0, 1.0), 2.0);
    }

    #[test]
    fn pictures_are_round_and_whole() {
        let window = (300, 200, vec![200u8; 300 * 200 * 4]);
        let icon = (64, 64, [10u8, 20, 30, 255].repeat(64 * 64));
        let f = face(&window, true, Some(&icon), 1.0);
        let at = |p: &Pixels, x: u32, y: u32| -> [u8; 4] { p.2[((y * p.0 + x) * 4) as usize..][..4].try_into().unwrap() };
        assert_eq!((f.0, f.1, f.2.len()), (240, 154, 240 * 154 * 4));
        assert_eq!((at(&f, 0, 0), at(&f, 4, 4)[3] < 255), ([0; 4], true));
        assert_eq!((at(&f, 100, 50), at(&f, 210, 125)), ([200, 200, 200, 255], [10, 20, 30, 255]));
        // Without a picture of the window the icon is in the middle.
        assert_eq!(at(&face(&window, false, Some(&icon), 1.0), 120, 77), [10, 20, 30, 255]);
        let g = frame(1.0, [0.0, 0.5, 1.0]);
        assert_eq!((at(&g, g.0 / 2, 0)[3], at(&g, g.0 / 2, g.1 / 2)), (0, [255, 128, 0, 255]));
        assert!(at(&g, g.0 / 2, 15)[3] == 255 && (1..200).contains(&at(&g, g.0 / 2, 8)[3]));
        assert_eq!(at(&shade(1.0), 100, 70), [0, 0, 0, 255]);
    }
}
