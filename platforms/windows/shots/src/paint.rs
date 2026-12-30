//! Draws what lies over one monitor while something is chosen: the frozen picture, darkened, with
//! the chosen part in full light, and a magnifier at the pointer. Done by the processor straight
//! into the picture of the window, so it is there at once and needs no graphics card.
use crate::pick::{Area, At};

/// Pixels as Windows keeps them: blue, green, red and a fourth byte, rows from the top.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Picture {
    /// Where its first pixel lies on the desktop.
    pub at: At,
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
}
impl Picture {
    pub fn area(&self) -> Area {
        Area([self.at.0, self.at.1, self.at.0 + self.w, self.at.1 + self.h])
    }
    /// The colour at a place of the desktop.
    pub fn get(&self, (x, y): At) -> Option<[u8; 3]> {
        if !self.area().has((x, y)) {
            return None;
        }
        let i = (((y - self.at.1) * self.w + x - self.at.0) * 4) as usize;
        Some([self.px[i], self.px[i + 1], self.px[i + 2]])
    }
    /// A part of it, whole where it reaches out.
    pub fn crop(&self, a: Area) -> Picture {
        let a = a.cut(self.area());
        let (w, h) = (a.w().max(0), a.h().max(0));
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for y in a.0[1]..a.0[1] + h {
            let i = (((y - self.at.1) * self.w + a.0[0] - self.at.0) * 4) as usize;
            px.extend_from_slice(&self.px[i..i + (w * 4) as usize]);
        }
        Picture { at: (a.0[0], a.0[1]), w, h, px }
    }
    /// The fourth byte means nothing on the screen; in a file it would be holes.
    pub fn solid(mut self) -> Picture {
        self.px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        self
    }
    /// Cuts the corners round, as Windows 11 shows its windows. Not premultiplied, as PNG wants it.
    pub fn rounded(mut self, r: f32) -> Picture {
        let n = r.ceil() as i32;
        if r < 0.5 || self.w < 2 * n || self.h < 2 * n {
            return self;
        }
        for (x, y) in (0..n).flat_map(|y| (0..n).map(move |x| (x, y))) {
            let a = (r - (r - x as f32 - 0.5).hypot(r - y as f32 - 0.5) + 0.5).clamp(0.0, 1.0);
            for (x, y) in [(x, y), (self.w - 1 - x, y), (x, self.h - 1 - y), (self.w - 1 - x, self.h - 1 - y)] {
                self.px[((y * self.w + x) * 4 + 3) as usize] = (a * 255.0).round() as u8;
            }
        }
        self
    }
}

/// How much a text covers each pixel.
#[derive(Clone, Default)]
pub struct Mask {
    pub w: i32,
    pub h: i32,
    pub a: Vec<u8>,
}

/// The magnifier.
pub struct Lens<'a> {
    /// The pixel in its middle.
    pub at: At,
    /// To which side of the pointer it lies, -1..1.
    pub side: (f32, f32),
    pub label: Option<&'a Mask>,
}

pub struct Scene<'a> {
    pub src: &'a Picture,
    /// The monitor this is drawn for.
    pub screen: Area,
    /// Pixels in a dip.
    pub s: f32,
    /// 0 as it was .. 1 dark.
    pub dim: f32,
    /// The part in full light, how round it is and how much it is there.
    pub hole: [f32; 4],
    pub round: f32,
    pub lit: f32,
    /// Blue, green, red.
    pub accent: [f32; 3],
    pub lens: Option<Lens<'a>>,
}

/// How dark it gets.
const DARK: f32 = 0.46;
const LENS: f32 = 54.0;
const LINE: f32 = 2.0;

/// Distance from the edge of a rectangle with round corners, negative inside.
fn edge(r: [f32; 4], rad: f32, x: f32, y: f32) -> f32 {
    let (hw, hh) = ((r[2] - r[0]) / 2.0, (r[3] - r[1]) / 2.0);
    let (qx, qy) = ((x - r[0] - hw).abs() - hw + rad, (y - r[1] - hh).abs() - hh + rad);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rad
}

/// The window's own picture; places in it are those of the desktop.
struct Canvas<'a> {
    px: &'a mut [u8],
    area: Area,
    clip: Area,
}
impl Canvas<'_> {
    fn at(&self, x: i32, y: i32) -> usize {
        (((y - self.area.0[1]) * self.area.w() + x - self.area.0[0]) * 4) as usize
    }
    fn mix(&mut self, x: i32, y: i32, c: [f32; 3], a: f32) {
        if a > 0.003 {
            let i = self.at(x, y);
            for (p, c) in self.px[i..i + 3].iter_mut().zip(c) {
                *p = (*p as f32 + (c * 255.0 - *p as f32) * a + 0.5) as u8;
            }
        }
    }
    /// Every pixel of a part, for a shape that says how much it covers.
    fn shape(&mut self, a: Area, c: [f32; 3], cover: impl Fn(f32, f32) -> f32) {
        let a = a.cut(self.clip);
        for y in a.0[1]..a.0[3] {
            for x in a.0[0]..a.0[2] {
                self.mix(x, y, c, cover(x as f32 + 0.5, y as f32 + 0.5));
            }
        }
    }
    /// A line around a rectangle, outside of it.
    fn frame(&mut self, r: [f32; 4], rad: f32, w: f32, c: [f32; 3], a: f32) {
        let out = around(r, w + 1.0);
        let n = (rad + w + 2.0) as i32;
        let [l, t, rr, b] = out.0;
        let cover = |x, y| {
            let d = edge(r, rad, x, y);
            ((d + 0.5).clamp(0.0, 1.0) * (w - d + 0.5).clamp(0.0, 1.0)) * a
        };
        // Only the strips where the line is.
        for s in [[l, t, rr, (t + n).min(b)], [l, (b - n).max(t + n), rr, b], [l, t + n, (l + n).min(rr), b - n], [(rr - n).max(l + n), t + n, rr, b - n]] {
            self.shape(Area(s), c, cover);
        }
    }
    fn text(&mut self, m: &Mask, (x, y): At, c: [f32; 3], a: f32) {
        let r = Area([x, y, x + m.w, y + m.h]).cut(self.clip);
        for v in r.0[1]..r.0[3] {
            for u in r.0[0]..r.0[2] {
                self.mix(u, v, c, m.a[((v - y) * m.w + u - x) as usize] as f32 / 255.0 * a);
            }
        }
    }
}
/// Copies pixels with `keep` of 256 parts of their light.
fn shade(to: &mut [u8], from: &[u8], keep: u16) {
    if keep >= 256 {
        to.copy_from_slice(from);
    } else {
        to.iter_mut().zip(from).for_each(|(t, s)| *t = (*s as u16 * keep >> 8) as u8);
    }
}
fn around(r: [f32; 4], n: f32) -> Area {
    Area([(r[0] - n).floor() as i32, (r[1] - n).floor() as i32, (r[2] + n).ceil() as i32, (r[3] + n).ceil() as i32])
}

impl Scene<'_> {
    fn middle(&self, l: &Lens) -> (f32, f32) {
        let far = (LENS + 20.0) * self.s;
        (l.at.0 as f32 + 0.5 + l.side.0 * far, l.at.1 as f32 + 0.5 + l.side.1 * far)
    }
    /// The side of the pointer where the magnifier has room.
    pub fn side(screen: Area, s: f32, at: At) -> (f32, f32) {
        let need = ((2.0 * LENS + 52.0) * s) as i32;
        let go = |room: i32| if room >= need { 1.0 } else { -1.0 };
        (go(screen.0[2] - at.0), go(screen.0[3] - at.1))
    }
    /// Everything that is not just the darkened picture.
    pub fn busy(&self) -> Area {
        let mut a = if self.lit > 0.0 { around(self.hole, 6.0 * self.s) } else { Area::default() };
        if let Some(l) = &self.lens {
            let (x, y) = self.middle(l);
            a = a.with(around([x, y, x, y], (LENS + 42.0) * self.s));
        }
        a.cut(self.screen)
    }

    /// Draws one part of the monitor into the picture of its window.
    pub fn draw(&self, px: &mut [u8], part: Area) {
        let part = part.cut(self.screen).cut(self.src.area());
        if part.empty() {
            return;
        }
        let mut c = Canvas { px, area: self.screen, clip: part };
        let keep = (256.0 * (1.0 - DARK * self.dim.clamp(0.0, 1.0))).round() as u16;
        let n = (part.w() * 4) as usize;
        let from = |x: i32, y: i32| (((y - self.src.at.1) * self.src.w + x - self.src.at.0) * 4) as usize;
        for y in part.0[1]..part.0[3] {
            let (i, o) = (from(part.0[0], y), c.at(part.0[0], y));
            shade(&mut c.px[o..o + n], &self.src.px[i..i + n], keep);
        }
        if self.lit > 0.0 {
            self.light(&mut c, keep, from);
        }
        if let Some(l) = &self.lens {
            self.lens(&mut c, l);
        }
    }

    fn light(&self, c: &mut Canvas, keep: u16, from: impl Fn(i32, i32) -> usize) {
        let (h, lit) = (self.hole, self.lit.min(1.0));
        let inner = around(h, 0.0).cut(c.clip);
        let r = self.round;
        for y in inner.0[1]..inner.0[3] {
            // Only near the corners and at the edges does a pixel belong to it in part.
            let near = (y as f32) < h[1] + r + 1.0 || (y as f32) > h[3] - r - 2.0;
            let whole = if near { 0..0 } else { (h[0] as i32 + 1).max(inner.0[0])..(h[2] as i32 - 1).min(inner.0[2]).max(inner.0[0]) };
            if !whole.is_empty() {
                let (i, o, n) = (from(whole.start, y), c.at(whole.start, y), (whole.end - whole.start) as usize * 4);
                shade(&mut c.px[o..o + n], &self.src.px[i..i + n], keep + ((256 - keep) as f32 * lit).round() as u16);
            }
            for x in inner.0[0]..inner.0[2] {
                if whole.contains(&x) {
                    continue;
                }
                let a = (0.5 - edge(h, r, x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0) * lit;
                let i = from(x, y);
                let p = [0, 1, 2].map(|k| self.src.px[i + k] as f32 / 255.0);
                c.mix(x, y, p, a);
            }
        }
        // Seen on any colour: the accent with a thin dark line around it.
        let w = (LINE * self.s).round().max(1.0);
        c.frame(h, r, w, self.accent, lit);
        c.frame([h[0] - w, h[1] - w, h[2] + w, h[3] + w], r + w, 1.0, [0.0; 3], 0.28 * lit);
    }

    fn lens(&self, c: &mut Canvas, l: &Lens) {
        let s = self.s;
        let (mx, my) = self.middle(l);
        let rad = LENS * s;
        let far = |x: f32, y: f32| (x - mx).hypot(y - my);
        let box_ = around([mx, my, mx, my], rad + 10.0 * s);
        // A soft shadow, the ring, and the big pixels in it.
        c.shape(box_, [0.0; 3], |x, y| 0.34 * (1.0 - (far(x, y - 2.0 * s) - rad) / (9.0 * s)).clamp(0.0, 1.0).powi(2));
        let cell = (9.0 * s).round();
        let part = box_.cut(c.clip);
        for y in part.0[1]..part.0[3] {
            for x in part.0[0]..part.0[2] {
                let (u, v) = (x as f32 + 0.5, y as f32 + 0.5);
                let a = (rad - far(u, v) + 0.5).clamp(0.0, 1.0);
                if a <= 0.0 {
                    continue;
                }
                let (gx, gy) = ((u - mx + cell / 2.0) / cell, (v - my + cell / 2.0) / cell);
                let p = self.src.get((l.at.0 + gx.floor() as i32, l.at.1 + gy.floor() as i32)).unwrap_or([28; 3]);
                let line = gx.fract().abs().min(gy.fract().abs()) * cell < 1.0;
                let p = p.map(|v| v as f32 / 255.0 * if line { 0.88 } else { 1.0 });
                c.mix(x, y, p, a);
            }
        }
        c.shape(box_, [1.0; 3], |x, y| (1.5 * s - (far(x, y) - rad).abs() + 0.5).clamp(0.0, 1.0));
        let h = cell / 2.0;
        let mid = [mx - h, my - h, mx + h, my + h];
        c.frame(mid, 1.0, (1.5 * s).round(), [1.0; 3], 1.0);
        c.frame([mid[0] - 1.5 * s, mid[1] - 1.5 * s, mid[2] + 1.5 * s, mid[3] + 1.5 * s], 2.0, 1.0, [0.0; 3], 0.45);
        if let Some(m) = l.label {
            let (w, h) = (m.w as f32 + 18.0 * s, 24.0 * s);
            let y = my + rad + 7.0 * s;
            let r = [mx - w / 2.0, y, mx + w / 2.0, y + h];
            c.shape(around(r, 1.0), [0.09; 3], |x, y| (0.5 - edge(r, h / 2.0, x, y)).clamp(0.0, 1.0) * 0.86);
            c.text(m, ((mx - m.w as f32 / 2.0).round() as i32, (y + (h - m.h as f32) / 2.0).round() as i32), [1.0; 3], 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(at: At, w: i32, h: i32) -> Picture {
        Picture { at, w, h, px: (0..w * h).flat_map(|i| [(i % w) as u8, (i / w) as u8, 200, 0]).collect() }
    }
    fn scene(src: &Picture, screen: Area) -> Scene<'_> {
        Scene { src, screen, s: 1.0, dim: 1.0, hole: [0.0; 4], round: 0.0, lit: 0.0, accent: [1.0, 0.5, 0.0], lens: None }
    }

    #[test]
    fn darkens_all_but_the_chosen_part() {
        let src = grey((-40, -10), 200, 100);
        let screen = Area([0, 0, 120, 80]);
        let mut s = scene(&src, screen);
        (s.hole, s.lit) = ([20.0, 20.0, 60.0, 50.0], 1.0);
        let mut px = vec![0; 120 * 80 * 4];
        s.draw(&mut px, screen);
        let at = |x: i32, y: i32| &px[((y * 120 + x) * 4) as usize..][..3];
        assert_eq!(at(100, 70), [75, 43, 107]);
        for p in [(20, 20), (59, 49), (40, 30), (20, 35)] {
            assert_eq!(at(p.0, p.1), [(p.0 + 40) as u8, (p.1 + 10) as u8, 200], "{p:?}");
        }
        assert_eq!((at(19, 30), at(18, 30), at(60, 30)), (&[255, 128, 0][..], &[255, 128, 0][..], &[255, 128, 0][..]));
        // Nothing was changed outside of what it says it uses.
        let plain = scene(&src, screen);
        let mut old = vec![0; px.len()];
        plain.draw(&mut old, screen);
        let b = s.busy();
        for y in 0..80 {
            for x in 0..120 {
                let i = ((y * 120 + x) * 4) as usize;
                assert!(b.has((x, y)) || px[i..i + 3] == old[i..i + 3], "{x} {y}");
            }
        }
    }

    #[test]
    fn a_part_drawn_alone_is_the_same() {
        let src = grey((0, 0), 400, 300);
        let screen = src.area();
        let m = Mask { w: 30, h: 10, a: vec![200; 300] };
        let mut s = scene(&src, screen);
        (s.hole, s.round, s.lit) = ([30.5, 40.2, 220.7, 160.1], 8.0, 1.0);
        s.lens = Some(Lens { at: (200, 100), side: Scene::side(screen, 1.0, (200, 100)), label: Some(&m) });
        let (mut a, mut b) = (vec![0; 400 * 300 * 4], vec![0; 400 * 300 * 4]);
        s.draw(&mut a, screen);
        for y in 0..5 {
            for x in 0..4 {
                s.draw(&mut b, Area([x * 100, y * 60, x * 100 + 100, y * 60 + 60]));
            }
        }
        assert!(a == b);
    }

    #[test]
    fn the_magnifier_stays_on_its_monitor() {
        let m = Area([-1920, 0, 0, 1080]);
        assert_eq!(Scene::side(m, 1.5, (-1900, 10)), (1.0, 1.0));
        assert_eq!(Scene::side(m, 1.5, (-10, 1070)), (-1.0, -1.0));
        // Its middle shows the pixel under the pointer.
        let src = grey((0, 0), 400, 300);
        let mut s = scene(&src, src.area());
        s.lens = Some(Lens { at: (50, 60), side: (1.0, 1.0), label: None });
        let mut px = vec![0; 400 * 300 * 4];
        s.draw(&mut px, src.area());
        let i = ((60 + 74) * 400 + 50 + 74) * 4;
        assert_eq!(px[i..i + 3], [50, 60, 200]);
    }

    #[test]
    fn crops_and_rounds() {
        let p = grey((-10, 5), 50, 40);
        let c = p.crop(Area([-20, 10, 5, 20]));
        assert_eq!((c.at, c.w, c.h, &c.px[..3]), ((-10, 10), 15, 10, &[0, 5, 200][..]));
        assert_eq!(p.get((-10, 5)), Some([0, 0, 200]));
        assert_eq!(p.get((40, 5)), None);
        let r = p.solid().rounded(8.0);
        let a = |x: i32, y: i32| r.px[((y * 50 + x) * 4 + 3) as usize];
        assert_eq!((a(0, 0), a(49, 39), a(25, 0), a(8, 8), a(0, 20)), (0, 0, 255, 255, 255));
        assert!(a(2, 2) > 0 && a(2, 2) < 255 && a(2, 2) == a(47, 2));
    }
}
