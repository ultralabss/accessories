//! The third look: a cylinder as large as the screen that turns around its upright axis, with a
//! picture of each program on its outside. It is seen from a little above, so the far side can be
//! seen over the near one.
//!
//! Every picture is drawn as narrow upright strips, each as high as its distance makes it. That
//! bends it around the cylinder without a shader of its own; what is round or soft is already in
//! the picture, with an empty edge around it, so no strip shows.
use crate::draw::*;
use std::f32::consts::{PI, TAU};
use windows::{
    core::Result,
    Win32::Graphics::{
        Direct2D::{Common::*, *},
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
    },
};
use windows_numerics::Matrix3x2;

/// A picture, and everything around it, before it is sized to the screen.
pub const FACE: (f32, f32) = (236.0, 150.0);
const GAP: f32 = 20.0;
/// From the eye to the nearest point of the cylinder.
const EYE: f32 = 900.0;
/// The cylinder above and below the pictures.
const BAND: f32 = 9.0;
/// The chosen one comes this much closer.
const NEAR: f32 = 0.07;
/// Fewer pictures would leave one alone in front.
const FEWEST: usize = 6;
/// Around the frame of the chosen one, for its glow.
const GLOW: f32 = 13.0;
/// The frame itself.
const LINE: f32 = 1.9;
/// Empty edge around every picture.
const EDGE: f32 = 1.0;
const ROUND: f32 = 5.5;
/// Share of the screen the picture in front takes: of its height, or of a narrow one's width.
const PART: (f32, f32) = (0.46, 0.5);
/// Free above the cylinder, and below it for the name, in dips.
pub const HEAD: f32 = 34.0;
pub const FOOT: f32 = 92.0;
/// Pictures are not made larger than this, in pixels.
const MOST: f32 = 900.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    /// Programs.
    count: usize,
    /// Pictures on the cylinder. A few programs go around more than once, so that the next one
    /// is always seen beside the one in front.
    places: usize,
    r: f32,
    /// Dips by unit of the constants above.
    k: f32,
    /// How far the far side is lifted, by distance.
    lift: f32,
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
    /// From one side of the screen to the other and from its top to the name.
    pub fn new(count: usize, (wide, high): (f32, f32)) -> Wheel {
        let count = count.max(1);
        // Two, three or four go around until there are eight or more.
        let places = match count {
            1 => 1,
            n if n >= FEWEST => n,
            n => n * 8usize.div_ceil(n),
        };
        let mut w = Wheel { count, places, r: places as f32 * (FACE.0 + GAP) / TAU, k: (wide * PART.0 / FACE.0).min(high * PART.1 / FACE.1), lift: 0.0, at: (0.0, 0.0) };
        // Many reach over the sides, where the pictures are seen from their edge anyway.
        w.k = (wide * 1.25 / w.width()).clamp(w.k * 0.7, w.k);
        // Few lie on a cylinder that is larger than they need.
        let (mut a, mut b) = (w.r, 20.0 * FACE.0);
        for _ in 0..24 {
            w.r = (a + b) / 2.0;
            if w.width() * w.k < wide * 0.97 { a = w.r } else { b = w.r }
        }
        w.r = a;
        let y = high - FOOT - w.below() * w.k;
        // The far side is lifted until it reaches the top.
        let far = EYE / (EYE + 2.0 * w.r);
        w.lift = (((y - HEAD) / w.k / far - FACE.1 / 2.0 - BAND) / (2.0 * w.r)).clamp(0.05, 0.4);
        w.at = (wide / 2.0, y - ((y - HEAD - w.above() * w.k) / 2.0).max(0.0));
        w
    }
    /// A smaller one that leaves the lower part of the screen free.
    pub fn zoom(&self, z: f32) -> Wheel {
        Wheel { k: self.k * z, at: (self.at.0, HEAD + (self.at.1 - HEAD) * z), ..*self }
    }
    /// The angle behind which the outside cannot be seen any more.
    fn rim(&self) -> f32 {
        (self.r / (self.r + EYE)).acos()
    }
    fn spot(&self, angle: f32) -> Spot {
        let z = self.r * (1.0 - angle.cos());
        let k = EYE / (EYE + z) * self.k;
        Spot { x: self.at.0 + self.r * angle.sin() * k, y: self.at.1 - z * self.lift * k, k }
    }
    /// From the middle of the nearest picture to the top and to the bottom of the whole.
    fn above(&self) -> f32 {
        let far = EYE / (EYE + 2.0 * self.r);
        ((FACE.1 / 2.0 + BAND + 2.0 * self.r * self.lift) * far).max(self.below())
    }
    fn below(&self) -> f32 {
        (FACE.1 / 2.0 * (1.0 + NEAR) + GLOW * 0.4).max(FACE.1 / 2.0 + BAND)
    }
    fn width(&self) -> f32 {
        let rim = self.rim();
        2.0 * self.r * rim.sin() * EYE / (EYE + self.r * (1.0 - rim.cos()))
    }
    /// Where the front one ends, in dips.
    pub fn bottom(&self) -> f32 {
        self.at.1 + self.below() * self.k
    }
    /// The nearest picture.
    pub fn front(&self) -> [f32; 4] {
        let (w, h) = (FACE.0 * self.k, FACE.1 * self.k);
        [self.at.0 - w / 2.0, self.at.1 - h / 2.0, w, h]
    }
    pub fn scale(&self) -> f32 {
        self.k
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
            let n = (px / if far { 7.0 } else { 4.5 }).ceil().clamp(2.0, 220.0);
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
            // Much smaller than it is, a picture would flicker as it moves.
            let how = if size.1 * self.spot(angle).k * old.M22 < z.height * 0.7 { D2D1_INTERPOLATION_MODE_MULTI_SAMPLE_LINEAR } else { D2D1_INTERPOLATION_MODE_LINEAR };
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
                i.g.d2d.DrawBitmap(b, Some(&part), alpha, how, Some(&part), None);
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
                self.bend(i, &b, *a, full(1.0), true, 0.42);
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

/// Pixels by unit of the constants above, for the pictures made here.
fn fine(k: f32) -> f32 {
    k.min(MOST / FACE.1)
}
/// Height of the picture of a window that is asked for, given `scale()` of the cylinder.
pub fn sharp(k: f32) -> i32 {
    (FACE.1 * fine(k)) as i32
}

/// Draws a new picture, while another is being drawn. `more` is the empty edge.
fn make(i: &Ink, k: f32, more: f32, draw: impl FnOnce([f32; 4], f32)) -> Result<ID2D1Bitmap1> {
    let k = fine(k);
    let (w, h) = (((FACE.0 + 2.0 * more) * k).round(), ((FACE.1 + 2.0 * more) * k).round());
    let d = &i.g.d2d;
    unsafe {
        let look = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            ..Default::default()
        };
        let b = d.CreateBitmap(D2D_SIZE_U { width: w as u32, height: h as u32 }, None, 0, &look)?;
        let (before, mut old) = (d.GetTarget()?, Matrix3x2::default());
        d.GetTransform(&mut old);
        d.SetTarget(&b);
        d.SetTransform(&Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 0.0, M32: 0.0 });
        d.Clear(Some(&D2D1_COLOR_F::default()));
        draw([more * k, more * k, w - 2.0 * more * k, h - 2.0 * more * k], k);
        d.SetTarget(&before);
        d.SetTransform(&old);
        Ok(b)
    }
}
/// The finished picture of a program: its window with round corners and the icon in the corner,
/// or in the middle while the window cannot be seen.
pub fn face(i: &Ink, k: f32, window: &ID2D1Bitmap1, sharp: bool, icon: Option<&ID2D1Bitmap1>) -> Result<ID2D1Bitmap1> {
    make(i, k, EDGE, |r, k| {
        i.cover(window, r, ROUND * k, 1.0);
        let size = if sharp { 17.0 * k } else { 46.0 * k };
        let at = if sharp { [r[0] + r[2] - size - 4.5 * k, r[1] + r[3] - size - 4.5 * k] } else { [r[0] + (r[2] - size) / 2.0, r[1] + (r[3] - size) / 2.0] };
        if let Some(b) = icon {
            i.picture(b, [at[0], at[1], size, size], 1.0);
        }
    })
}
/// Black in the shape of a picture.
pub fn shade(i: &Ink, k: f32) -> Result<ID2D1Bitmap1> {
    make(i, k, EDGE, |r, k| i.g.rrect(r, ROUND * k, [0.0; 3], 1.0))
}
/// A line in the colour of what is switched on around a picture, and its light around that.
pub fn frame(i: &Ink, k: f32, c: [f32; 3]) -> Result<ID2D1Bitmap1> {
    make(i, k, GLOW, |r, k| {
        let out = |d: f32| ([r[0] - d, r[1] - d, r[2] + 2.0 * d, r[3] + 2.0 * d], ROUND * k + d);
        // Each ring lies under the smaller ones, so its share is what it adds to them.
        let n = ((GLOW - LINE) * k / 2.0).ceil();
        let light = |j: f32| 0.55 * (1.0 - j / n).powi(2);
        for j in (0..n as i32).rev() {
            let (here, outer) = (light(j as f32), light(j as f32 + 1.0));
            let (z, round) = out((LINE + (GLOW - LINE) * (j as f32 + 1.0) / n) * k - 1.0);
            i.g.rrect(z, round, c, ((here - outer) / (1.0 - outer)).max(0.0045));
        }
        let (z, round) = out(LINE * k);
        i.g.rrect(z, round, c, 1.0);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_the_screen_and_turns() {
        for screen in [(1920.0, 1080.0), (2560.0, 1440.0), (3440.0, 1440.0), (1280.0, 720.0), (1024.0, 600.0), (1080.0, 1920.0)] {
            for n in 1..=24 {
                let w = Wheel::new(n, screen);
                let wide = w.width() * w.k;
                assert!(wide > screen.0 * 0.96, "{n} {screen:?}: {wide}");
                // Far larger than in a box.
                let f = w.front();
                assert!(f[3] > screen.1.min(screen.0) * 0.19 && f[2] < screen.0 * 0.6, "{n} {screen:?}: {f:?}");
                assert!(n > 9 || screen != (1920.0, 1080.0) || f[2] >= 3.0 * FACE.0, "{n}: {f:?}");
                assert!(w.at.1 - w.above() * w.k >= HEAD - 0.5 && w.bottom() <= screen.1 - FOOT + 0.5, "{n} {screen:?}");
                for j in 0..w.places {
                    for far in [false, true] {
                        for (e, h, u) in w.strips(w.angle(j, 0.3), FACE, far, 1.5) {
                            assert_eq!(e[1].0 < e[0].0, far);
                            assert!(u[0] < u[1]);
                            for p in e {
                                assert!(p.1 - h / 2.0 >= 0.0 && p.1 + h / 2.0 <= screen.1 - FOOT + 0.5, "{n} {screen:?} {p:?}");
                            }
                        }
                    }
                }
                let mid = (f[0] + f[2] / 2.0, f[1] + f[3] / 2.0);
                for t in 0..n {
                    assert_eq!((w.hit(mid, t as f32), w.chosen(t as f32)), (Some(t), t));
                }
                assert_eq!(w.hit((mid.0, f[1] + f[3] + 40.0), 0.0), None);
                let z = w.zoom(0.8);
                assert!(z.bottom() < w.bottom() && z.at.1 - z.above() * z.k >= HEAD - 0.5);
            }
        }
    }

    #[test]
    fn takes_the_shorter_way() {
        let wheel = |n| Wheel::new(n, (1920.0, 1080.0));
        let w = wheel(6);
        assert_eq!((w.turn_to(1, 0.0), w.turn_to(5, 0.0), w.turn_to(0, 5.0), w.turn_to(0, 17.0)), (1.0, -1.0, 6.0, 18.0));
        assert_eq!((w.chosen(-1.2), w.chosen(13.0)), (5, 1));
        assert_eq!([1, 2, 3, 4, 5, 6, 7].map(|n| wheel(n).places), [1, 8, 9, 8, 10, 6, 7]);
        // With two, on is always on.
        assert_eq!((wheel(2).app(3), wheel(2).turn_to(0, 1.0)), (1, 2.0));
    }
}
