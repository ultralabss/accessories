//! Outline icons on a 24 x 24 grid, from Lucide (ISC licence, see bar/assets/LUCIDE.txt). The reader
//! of their paths is the one of `../bar/src/draw.rs`.
use crate::gfx::Gfx;
use std::{cell::RefCell, collections::HashMap};
use windows::{
    core::*,
    Win32::Graphics::Direct2D::{Common::*, *},
};
use windows_numerics::{Matrix3x2, Vector2};

pub const OVERVIEW: &str = "M4 3h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1z M15 3h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1z M15 14h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1z M4 14h5a1 1 0 0 1 1 1v5a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-5a1 1 0 0 1 1 -1z";
pub const PHONE: &str = "M13.832 16.568a1 1 0 0 0 1.213-.303l.355-.465A2 2 0 0 1 17 15h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2A18 18 0 0 1 2 4a2 2 0 0 1 2-2h3a2 2 0 0 1 2 2v3a2 2 0 0 1-.8 1.6l-.468.351a1 1 0 0 0-.292 1.233 14 14 0 0 0 6.392 6.384";
pub const PHONE_OFF: &str = "M10.1 13.9a14 14 0 0 0 3.732 2.668 1 1 0 0 0 1.213-.303l.355-.465A2 2 0 0 1 17 15h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2 18 18 0 0 1-12.728-5.272 M22 2L2 22 M4.76 13.582A18 18 0 0 1 2 4a2 2 0 0 1 2-2h3a2 2 0 0 1 2 2v3a2 2 0 0 1-.8 1.6l-.468.351a1 1 0 0 0-.292 1.233 14 14 0 0 0 .244.473";
pub const HEADPHONES: &str = "M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a9 9 0 0 1 18 0v7a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3";
pub const HEADPHONES_OFF: &str = "M21 14h-1.343 M9.128 3.47A9 9 0 0 1 21 12v3.343 M2 2l20 20 M20.414 20.414A2 2 0 0 1 19 21h-1a2 2 0 0 1-2-2v-3 M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a9 9 0 0 1 2.636-6.364";
pub const MIC: &str = "M12 19v3 M19 10v2a7 7 0 0 1-14 0v-2 M12 2h0a3 3 0 0 1 3 3v7a3 3 0 0 1 -3 3h0a3 3 0 0 1 -3 -3v-7a3 3 0 0 1 3 -3z";
pub const MIC_OFF: &str = "M12 19v3 M15 9.34V5a3 3 0 0 0-5.68-1.33 M16.95 16.95A7 7 0 0 1 5 12v-2 M18.89 13.23A7 7 0 0 0 19 12v-2 M2 2l20 20 M9 9v3a3 3 0 0 0 5.12 2.12";
pub const MUSIC: &str = "M21 16V3a1 1 0 0 0-1.28-.96l-10 2.917a1 1 0 0 0-.72.96V19 M15 16a3 3 0 1 0 6 0a3 3 0 1 0 -6 0 M3 19a3 3 0 1 0 6 0a3 3 0 1 0 -6 0";
pub const GAUGE: &str = "M12 14l4-4 M3.34 19a10 10 0 1 1 17.32 0";
pub const FOLDER: &str = "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z";
pub const BACK: &str = "M17.971 4.285A2 2 0 0 1 21 6v12a2 2 0 0 1-3.029 1.715l-9.997-5.998a2 2 0 0 1-.003-3.432z M3 20V4";
pub const FORWARD: &str = "M21 4v16 M6.029 4.285A2 2 0 0 0 3 6v12a2 2 0 0 0 3.029 1.715l9.997-5.998a2 2 0 0 0 .003-3.432z";
pub const LOCK: &str = "M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-7a2 2 0 0 1 2 -2z M7 11V7a5 5 0 0 1 10 0v4";
pub const TIMER: &str = "M10 2h4 M12 14l3-3 M4 14a8 8 0 1 0 16 0a8 8 0 1 0 -16 0";
pub const PLAY: &str = "M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z";
pub const PAUSE: &str = "M15 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-16a1 1 0 0 1 1 -1z M6 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1 -1 1h-3a1 1 0 0 1 -1 -1v-16a1 1 0 0 1 1 -1z";

/// Icons of the modes of silence, by the names the helpers give them.
pub fn of_mode(name: &str) -> &'static str {
    match name {
        "briefcase" => "M16 20V4a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v16 M4 6h16a2 2 0 0 1 2 2v10a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-10a2 2 0 0 1 2 -2z",
        "target" => "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0 M6 12a6 6 0 1 0 12 0a6 6 0 1 0 -12 0 M10 12a2 2 0 1 0 4 0a2 2 0 1 0 -4 0",
        "person" => "M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2 M8 7a4 4 0 1 0 8 0a4 4 0 1 0 -8 0",
        "gamepad" => "M6 11L10 11 M8 9L8 13 M15 12L15.01 12 M18 10L18.01 10 M17.32 5H6.68a4 4 0 0 0-3.978 3.59l-.017.152C2.604 9.416 2 14.456 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.414-1.414A2 2 0 0 1 9.828 16h4.344a2 2 0 0 1 1.414.586L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.545-.604-6.584-.685-7.258l-.017-.151A4 4 0 0 0 17.32 5",
        "bed" => "M2 4v16 M2 8h18a2 2 0 0 1 2 2v10 M2 17h20 M6 8v9",
        "screen" => "M4 3h16a2 2 0 0 1 2 2v10a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-10a2 2 0 0 1 2 -2z M8 21L16 21 M12 17L12 21",
        "book" => "M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20",
        "car" => "M19 17h2c.6 0 1-.4 1-1v-3c0-.9-.7-1.7-1.5-1.9C18.7 10.6 16 10 16 10s-1.3-1.4-2.2-2.3c-.5-.4-1.1-.7-1.8-.7H5c-.6 0-1.1.4-1.4.9l-1.4 2.9A3.7 3.7 0 0 0 2 12v4c0 .6.4 1 1 1h2 M5 17a2 2 0 1 0 4 0a2 2 0 1 0 -4 0 M9 17h6 M15 17a2 2 0 1 0 4 0a2 2 0 1 0 -4 0",
        "heart" => "M2 9.5a5.5 5.5 0 0 1 9.591-3.676.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-5.492 5.313a2 2 0 0 1-3 .019L5 15c-1.5-1.5-3-3.2-3-5.5",
        "star" => "M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.12 2.12 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.12 2.12 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.12 2.12 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.12 2.12 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.12 2.12 0 0 0 1.597-1.16z",
        "cup" => "M10 2v2 M14 2v2 M16 8a1 1 0 0 1 1 1v8a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1h14a4 4 0 1 1 0 8h-1 M6 2v2",
        _ => "M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401",
    }
}

thread_local!(static SHAPES: RefCell<HashMap<(usize, usize), ID2D1PathGeometry>> = RefCell::default());

impl Gfx {
    /// An icon centred at a point, in dips. `full` fills its areas as well.
    #[allow(clippy::too_many_arguments)]
    pub fn icon(&self, path: &'static str, c: (f32, f32), size: f32, weight: f32, full: bool, rgb: [f32; 3], a: f32) {
        if a <= 0.004 {
            return;
        }
        let draw = || -> Result<()> {
            unsafe {
                let f: ID2D1Factory1 = self.d2d.GetFactory()?.cast()?;
                // A shape belongs to the factory it was made with.
                let key = (f.as_raw() as usize, path.as_ptr() as usize);
                let shape = match SHAPES.with_borrow(|m| m.get(&key).cloned()) {
                    Some(s) => s,
                    None => {
                        let s = geometry(&self.d2d, path)?;
                        SHAPES.with_borrow_mut(|m| m.insert(key, s.clone()));
                        s
                    }
                };
                let mut old = Matrix3x2::default();
                self.d2d.GetTransform(&mut old);
                let k = size / 24.0;
                let (x, y) = (c.0 - size / 2.0, c.1 - size / 2.0);
                self.d2d.SetTransform(&Matrix3x2 { M11: old.M11 * k, M12: 0.0, M21: 0.0, M22: old.M22 * k, M31: old.M31 + x * old.M11, M32: old.M32 + y * old.M22 });
                if full {
                    self.d2d.FillGeometry(&shape, self.paint(rgb, self.firm(rgb, a)), None);
                }
                let round = f.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, ..Default::default() }, None);
                if let Ok(round) = round {
                    self.d2d.DrawGeometry(&shape, self.paint(rgb, self.firm(rgb, a)), weight / k, &round);
                }
                self.d2d.SetTransform(&old);
            }
            Ok(())
        };
        let _ = draw();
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

fn geometry(d2d: &ID2D1DeviceContext, d: &str) -> Result<ID2D1PathGeometry> {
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
                    s.BeginFigure(v(x, y), D2D1_FIGURE_BEGIN_FILLED);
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
