//! Drawing helpers on top of the island's renderer: outline icons and pictures.
use crate::gfx::Gfx;
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::atomic::{AtomicU32, Ordering},
};
use windows::{
    core::*,
    Win32::Graphics::Direct2D::{Common::*, *},
};
use windows_numerics::{Matrix3x2, Vector2};

pub const WHITE: [f32; 3] = [1.0; 3];
/// Kept for the search, which shares this file; new code takes `accent()`.
#[allow(dead_code)]
pub const BLUE: [f32; 3] = [0.04, 0.52, 1.0];
/// The colour Windows is set to, the same everywhere; blue until `set_accent` is called.
static ACCENT: AtomicU32 = AtomicU32::new(0x0a85ff);
#[allow(dead_code)]
pub fn accent() -> [f32; 3] {
    let v = ACCENT.load(Ordering::Relaxed);
    [v >> 16, v >> 8, v].map(|b| (b & 255) as f32 / 255.0)
}
#[allow(dead_code)]
pub fn set_accent(rgb: [u8; 3]) {
    ACCENT.store(u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]), Ordering::Relaxed);
}
/// White or black, whichever can be read on the accent colour.
#[allow(dead_code)]
pub fn on_accent() -> [f32; 3] {
    reads_on(accent())
}

/// The accent colour for what is switched on. Windows may be set to a grey, which would look just
/// like switched off, so then it is blue.
#[allow(dead_code)]
pub fn active() -> [f32; 3] {
    told_from_off(accent())
}
fn told_from_off(c: [f32; 3]) -> [f32; 3] {
    let (most, least) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    if most - least < 0.14 { BLUE } else { c }
}
/// White or black, whichever can be read on `active`.
#[allow(dead_code)]
pub fn on_active() -> [f32; 3] {
    reads_on(active())
}
fn reads_on(c: [f32; 3]) -> [f32; 3] {
    if 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2] > 0.62 { [0.0; 3] } else { WHITE }
}

/// One monitor-independent canvas: the renderer, its scale and cached icon outlines.
pub struct Ink {
    pub g: Gfx,
    pub s: f32,
    icons: RefCell<HashMap<usize, ID2D1PathGeometry>>,
}

/// Moves and scales everything drawn through it, in dips.
#[derive(Clone, Copy)]
pub struct View {
    pub k: f32,
    pub x: f32,
    pub y: f32,
}
impl View {
    #[cfg(feature = "shots")]
    pub const NONE: View = View { k: 1.0, x: 0.0, y: 0.0 };
    /// Scaled by `k` around a point.
    pub fn around(k: f32, at: (f32, f32)) -> View {
        View { k, x: at.0 * (1.0 - k), y: at.1 * (1.0 - k) }
    }
    /// This one inside another.
    #[allow(dead_code)]
    pub fn within(self, outer: View) -> View {
        View { k: self.k * outer.k, x: self.x * outer.k + outer.x, y: self.y * outer.k + outer.y }
    }
}

impl Ink {
    pub fn new(g: Gfx, s: f32) -> Ink {
        Ink { g, s, icons: Default::default() }
    }

    pub fn view(&self, v: View) {
        let s = self.s;
        unsafe { self.g.d2d.SetTransform(&Matrix3x2 { M11: v.k * s, M12: 0.0, M21: 0.0, M22: v.k * s, M31: v.x * s, M32: v.y * s }) };
    }

    /// An icon from `icons.rs` centred at a point.
    pub fn icon(&self, path: &'static str, c: (f32, f32), size: f32, weight: f32, rgb: [f32; 3], a: f32) {
        self.outline(path, false, c, size, weight, rgb, a);
    }
    /// The same with its areas filled; `weight` is a line around them, 0 for none.
    #[allow(dead_code)]
    pub fn solid(&self, path: &'static str, c: (f32, f32), size: f32, weight: f32, rgb: [f32; 3], a: f32) {
        self.outline(path, true, c, size, weight, rgb, a);
    }
    #[allow(clippy::too_many_arguments)]
    fn outline(&self, path: &'static str, full: bool, c: (f32, f32), size: f32, weight: f32, rgb: [f32; 3], a: f32) {
        if a <= 0.004 {
            return;
        }
        let mut map = self.icons.borrow_mut();
        let key = path.as_ptr() as usize * 2 + full as usize;
        if !map.contains_key(&key) {
            match geometry(&self.g.d2d, path, full) {
                Ok(geo) => map.insert(key, geo),
                Err(_) => return,
            };
        }
        unsafe {
            let mut old = Matrix3x2::default();
            self.g.d2d.GetTransform(&mut old);
            let k = size / 24.0;
            let (x, y) = (c.0 - size / 2.0, c.1 - size / 2.0);
            self.g.d2d.SetTransform(&Matrix3x2 { M11: old.M11 * k, M12: 0.0, M21: 0.0, M22: old.M22 * k, M31: old.M31 + x * old.M11, M32: old.M32 + y * old.M22 });
            if full {
                self.g.d2d.FillGeometry(&map[&key], self.g.paint(rgb, self.g.firm(rgb, a)), None);
            }
            let style = (|| {
                let f: ID2D1Factory1 = self.g.d2d.GetFactory()?.cast()?;
                f.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, ..Default::default() }, None)
            })();
            if let (Ok(style), true) = (style, weight > 0.0) {
                self.g.d2d.DrawGeometry(&map[&key], self.g.paint(rgb, self.g.firm(rgb, a)), weight / k, &style);
            }
            self.g.d2d.SetTransform(&old);
        }
    }

    /// A picture that fills a rectangle with round corners, cut where it does not fit.
    #[allow(dead_code)]
    pub fn cover(&self, b: &ID2D1Bitmap1, r: [f32; 4], rad: f32, a: f32) {
        unsafe {
            let z = b.GetSize();
            let k = (r[2] / z.width.max(1.0)).max(r[3] / z.height.max(1.0));
            let m = Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: r[0] - (z.width * k - r[2]) / 2.0, M32: r[1] - (z.height * k - r[3]) / 2.0 };
            let bp = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC };
            if let Ok(b) = self.g.d2d.CreateBitmapBrush(b, Some(&bp), Some(&D2D1_BRUSH_PROPERTIES { opacity: a.clamp(0.0, 1.0), transform: m })) {
                let rect = D2D_RECT_F { left: r[0], top: r[1], right: r[0] + r[2], bottom: r[1] + r[3] };
                self.g.d2d.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect, radiusX: rad, radiusY: rad }, &b);
            }
        }
    }

    /// A whole picture fitted into a square, resampled well at any size.
    pub fn picture(&self, b: &ID2D1Bitmap1, r: [f32; 4], a: f32) {
        if a <= 0.004 {
            return;
        }
        unsafe {
            let z = b.GetSize();
            let k = (r[2] / z.width.max(1.0)).min(r[3] / z.height.max(1.0));
            let (w, h) = (z.width * k, z.height * k);
            let (x, y) = (r[0] + (r[2] - w) / 2.0, r[1] + (r[3] - h) / 2.0);
            let to = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
            self.g.d2d.DrawBitmap(b, Some(&to), a, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None);
        }
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum Seg {
    Move(f32, f32),
    Line(f32, f32),
    Cubic([f32; 6]),
    Close,
}

/// The subset of SVG path data that Lucide uses, turned into absolute segments.
fn parse(d: &str) -> Vec<Seg> {
    let b = d.as_bytes();
    let (mut i, mut out) = (0, vec![]);
    let (mut p, mut start) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32));
    // Second control point of the previous curve, for `s`.
    let mut ctrl: Option<(f32, f32)> = None;
    let mut cmd = b'M';
    fn skip(b: &[u8], i: &mut usize) {
        while *i < b.len() && (b[*i] == b' ' || b[*i] == b',' || b[*i] == b'\n') {
            *i += 1;
        }
    }
    fn num(b: &[u8], i: &mut usize) -> f32 {
        skip(b, i);
        let from = *i;
        let mut dot = false;
        while *i < b.len() {
            match b[*i] {
                b'0'..=b'9' => {}
                b'-' if *i == from => {}
                b'.' if !dot => dot = true,
                _ => break,
            }
            *i += 1;
        }
        std::str::from_utf8(&b[from..*i]).ok().and_then(|s| s.parse().ok()).unwrap_or(0.0)
    }
    /// Arc flags may be written without any separator.
    fn flag(b: &[u8], i: &mut usize) -> bool {
        skip(b, i);
        *i += 1;
        b.get(*i - 1) == Some(&b'1')
    }
    loop {
        skip(b, &mut i);
        if i >= b.len() {
            return out;
        }
        if b[i].is_ascii_alphabetic() {
            cmd = b[i];
            i += 1;
        } else if !matches!(b[i], b'0'..=b'9' | b'-' | b'.') {
            return out;
        }
        let rel = cmd.is_ascii_lowercase();
        let o = if rel { p } else { (0.0, 0.0) };
        let mut next = None;
        match cmd.to_ascii_uppercase() {
            b'M' => {
                p = (o.0 + num(b, &mut i), o.1 + num(b, &mut i));
                start = p;
                out.push(Seg::Move(p.0, p.1));
                cmd = if rel { b'l' } else { b'L' };
            }
            b'L' => p = (o.0 + num(b, &mut i), o.1 + num(b, &mut i)),
            b'H' => p.0 = o.0 + num(b, &mut i),
            b'V' => p.1 = o.1 + num(b, &mut i),
            c @ (b'C' | b'S') => {
                let mut v = [0.0; 6];
                if c == b'S' {
                    let q = ctrl.map_or(p, |q| (2.0 * p.0 - q.0, 2.0 * p.1 - q.1));
                    (v[0], v[1]) = q;
                } else {
                    v[0] = o.0 + num(b, &mut i);
                    v[1] = o.1 + num(b, &mut i);
                }
                for k in [2, 4] {
                    v[k] = o.0 + num(b, &mut i);
                    v[k + 1] = o.1 + num(b, &mut i);
                }
                next = Some((v[2], v[3]));
                p = (v[4], v[5]);
                out.push(Seg::Cubic(v));
            }
            b'A' => {
                let (rx, ry, _) = (num(b, &mut i), num(b, &mut i), num(b, &mut i));
                let (large, sweep) = (flag(b, &mut i), flag(b, &mut i));
                let to = (o.0 + num(b, &mut i), o.1 + num(b, &mut i));
                arc(p, (rx, ry), large, sweep, to, &mut out);
                p = to;
            }
            b'Z' => {
                p = start;
                out.push(Seg::Close);
            }
            _ => return out,
        }
        if matches!(cmd.to_ascii_uppercase(), b'L' | b'H' | b'V') && !matches!(out.last(), Some(Seg::Move(x, y)) if (*x, *y) == p) {
            out.push(Seg::Line(p.0, p.1));
        }
        ctrl = next;
    }
}

/// An SVG arc without rotation as curves of at most a quarter turn each.
fn arc(p: (f32, f32), r: (f32, f32), large: bool, sweep: bool, to: (f32, f32), out: &mut Vec<Seg>) {
    let (hx, hy) = ((p.0 - to.0) / 2.0, (p.1 - to.1) / 2.0);
    // Radii too small for the distance grow until they fit.
    let l = ((hx / r.0).powi(2) + (hy / r.1).powi(2)).sqrt().max(1.0);
    let (rx, ry) = (r.0 * l, r.1 * l);
    let q = (hx / rx).powi(2) + (hy / ry).powi(2);
    let k = ((1.0 - q).max(0.0) / q.max(1e-9)).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let (ux, uy) = (k * rx * hy / ry, -k * ry * hx / rx);
    let c = (ux + (p.0 + to.0) / 2.0, uy + (p.1 + to.1) / 2.0);
    let angle = |x: f32, y: f32| ((y - c.1) / ry).atan2((x - c.0) / rx);
    let (from, mut turn) = (angle(p.0, p.1), angle(to.0, to.1) - angle(p.0, p.1));
    let full = std::f32::consts::TAU;
    if sweep && turn < 0.0 {
        turn += full;
    } else if !sweep && turn > 0.0 {
        turn -= full;
    }
    let n = (turn.abs() / std::f32::consts::FRAC_PI_2 - 0.001).ceil().max(1.0);
    let d = turn / n;
    let h = 4.0 / 3.0 * (d / 4.0).tan();
    for i in 0..n as u32 {
        let (a, b) = (from + d * i as f32, from + d * (i + 1) as f32);
        let at = |t: f32, u: f32| (c.0 + rx * (t.cos() - u * t.sin()), c.1 + ry * (t.sin() + u * t.cos()));
        let (one, two) = (at(a, h), at(b, -h));
        let end = if i as f32 + 1.0 == n { to } else { at(b, 0.0) };
        out.push(Seg::Cubic([one.0, one.1, two.0, two.1, end.0, end.1]));
    }
}

fn geometry(d2d: &ID2D1DeviceContext, d: &str, full: bool) -> Result<ID2D1PathGeometry> {
    unsafe {
        let g = d2d.GetFactory()?.CreatePathGeometry()?;
        let s = g.Open()?;
        let mut open = false;
        for seg in parse(d) {
            let v = |x, y| Vector2 { X: x, Y: y };
            match seg {
                Seg::Move(x, y) => {
                    if open {
                        s.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    s.BeginFigure(v(x, y), if full { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
                    open = true;
                }
                Seg::Line(x, y) => s.AddLine(v(x, y)),
                Seg::Cubic(c) => s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(c[0], c[1]), point2: v(c[2], c[3]), point3: v(c[4], c[5]) }),
                Seg::Close => {
                    if open {
                        s.EndFigure(D2D1_FIGURE_END_CLOSED);
                    }
                    open = false;
                }
            }
        }
        if open {
            s.EndFigure(D2D1_FIGURE_END_OPEN);
        }
        s.Close()?;
        Ok(g)
    }
}

/// Moves towards its target like a mass on a spring.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
    pub to: f32,
}
impl Spring {
    pub fn at(x: f32) -> Self {
        Spring { x, v: 0.0, to: x }
    }
    /// Sets a new target; `back` first pulls the other way, as a drawn animation would.
    pub fn aim(&mut self, to: f32, back: f32) {
        if self.to != to {
            self.v -= (to - self.x) * back;
            self.to = to;
        }
    }
    /// Stiffness and damping; `eps` is how close counts as arrived. False once at rest.
    pub fn step(&mut self, dt: f32, k: f32, damp: f32, eps: f32) -> bool {
        if self.x == self.to && self.v == 0.0 {
            return false;
        }
        let n = (dt / 0.004).ceil().max(1.0);
        for _ in 0..n as u32 {
            self.v += ((self.to - self.x) * k - self.v * damp) * dt / n;
            self.x += self.v * dt / n;
        }
        if (self.to - self.x).abs() < eps && self.v.abs() < eps * 25.0 {
            (self.x, self.v) = (self.to, 0.0);
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths() {
        assert_eq!(parse("m2 2 20 20"), [Seg::Move(2.0, 2.0), Seg::Line(22.0, 22.0)]);
        // Packed numbers and arc flags.
        assert!(matches!(parse("M14 17a2 2 0 013-1.5")[..], [Seg::Move(..), .., Seg::Cubic([.., x, y])] if (x, y) == (17.0, 15.5)));
        // Half a circle over the top: its middle is the highest point.
        match parse("M4 12a8 8 0 0 1 16 0")[..] {
            [_, Seg::Cubic(a), Seg::Cubic(b)] => assert!((a[4] - 12.0).abs() < 0.01 && (a[5] - 4.0).abs() < 0.01 && b[4] == 20.0),
            _ => panic!(),
        }
        assert_eq!(parse("M1.5.5-1 2"), [Seg::Move(1.5, 0.5), Seg::Line(-1.0, 2.0)]);
        assert_eq!(parse("M1 1h2v2z"), [Seg::Move(1.0, 1.0), Seg::Line(3.0, 1.0), Seg::Line(3.0, 3.0), Seg::Close]);
        assert_eq!(parse("M0 0c1 0 2 1 2 2s1 2 2 2")[2], Seg::Cubic([2.0, 3.0, 3.0, 4.0, 4.0, 4.0]));
    }

    #[test]
    fn icons_stay_on_their_grid() {
        let mut n = 0;
        for line in include_str!("icons.rs").lines().filter(|l| l.contains("&str")) {
            let path = line.split('"').nth(1).unwrap();
            for seg in parse(path) {
                let (x, y) = match seg {
                    Seg::Move(x, y) | Seg::Line(x, y) | Seg::Cubic([.., x, y]) => (x, y),
                    Seg::Close => continue,
                };
                assert!((1.0..=23.0).contains(&x) && (1.0..=23.0).contains(&y), "{line} reaches {x}, {y}");
            }
            n += 1;
        }
        assert!(n > 20);
    }

    #[test]
    fn spring_anticipates_and_arrives() {
        let mut s = Spring::at(0.0);
        s.aim(1.0, 3.0);
        s.step(0.01, 300.0, 24.0, 0.001);
        assert!(s.x < 0.0);
        let mut n = 0;
        while s.step(0.016, 300.0, 24.0, 0.001) {
            n += 1;
            assert!(n < 120);
        }
        assert_eq!(s.x, 1.0);
    }
}
