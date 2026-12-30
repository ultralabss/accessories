//! Draws the ops of `layout.rs`, and the glass below them.
use crate::{
    draw::*,
    format::{Def, Size, Tone},
    gfx::*,
    layout::{build, Measure, Op},
    names,
    surface::{consts, Shape},
};
use serde_json::Value;
use std::{cell::RefCell, collections::HashMap};
use windows::{
    core::*,
    Win32::Graphics::Direct2D::{Common::*, *},
};
use windows_numerics::Vector2;

/// Around a widget, for its shadow and for the bounce.
pub const MARGIN: f32 = 14.0;
pub const ROUND: f32 = 24.0;
/// How far a widget may swing past its size.
pub const SWING: f32 = 24.0;

/// Widths of texts, which are the same again and again.
pub struct Widths<'a>(pub &'a Gfx, pub &'a RefCell<HashMap<(String, u32), f32>>);
impl Measure for Widths<'_> {
    fn width(&self, s: &str, size: f32, weight: i32) -> f32 {
        let key = (s.to_string(), (size * 10.0) as u32 * 1000 + weight as u32);
        if let Some(w) = self.1.borrow().get(&key) {
            return *w;
        }
        let w = self.0.text_width(s, size, weight);
        let mut m = self.1.borrow_mut();
        if m.len() > 2000 {
            m.clear();
        }
        m.insert(key, w);
        w
    }
}

fn hex(v: u32) -> [f32; 3] {
    [v >> 16, v >> 8, v].map(|b| (b & 255) as f32 / 255.0)
}
/// Colour and visibility on glass from dark (0) to light (1).
fn shade(t: Tone, light: f32) -> ([f32; 3], f32) {
    let ink = [1.0 - light; 3];
    let two = |dark: u32, bright: u32| (if light > 0.5 { hex(bright) } else { hex(dark) }, 1.0);
    match t {
        Tone::Primary => (ink, 0.96),
        Tone::Secondary => (ink, 0.66),
        Tone::Faint => (ink, 0.36),
        Tone::Track => (ink, 0.14),
        Tone::Accent => (active(), 1.0),
        Tone::OnAccent => (on_active(), 1.0),
        // The same hues in steps for dark and light, told apart also by the colour-blind.
        Tone::Blue => two(0x4c9df2, 0x257de0),
        Tone::Orange => two(0xf07a3c, 0xe2621f),
        Tone::Aqua => two(0x12bd9b, 0x009a7c),
        Tone::Yellow => two(0xe5a21c, 0xc98a00),
        Tone::Magenta => two(0xe85c97, 0xd6457f),
        Tone::Green => two(0x30c148, 0x008a17),
        Tone::Violet => two(0xa596f3, 0x6a4ce2),
        Tone::Red => two(0xff6961, 0xd63a3b),
        Tone::Rgb(c) => (c.map(|b| b as f32 / 255.0), 1.0),
    }
}

/// In dips from where the view of `i` begins.
pub fn draw(i: &Ink, ops: &[Op], light: f32, a: f32) {
    let g = &i.g;
    for o in ops {
        match o {
            Op::Text { s, r, size, weight, align, tone } => {
                let (c, k) = shade(*tone, light);
                // Letters of some fonts reach past their line.
                g.text(s, [r[0], r[1] - size * 0.3, r[2], r[3] + size * 0.6], *size, *weight, *align, c, k * a);
            }
            Op::Icon { name, at, size, tone } => {
                let (c, k) = shade(*tone, light);
                if let Some(p) = names::find(name) {
                    i.icon(p, *at, *size, (size * 0.075).clamp(1.4, 3.0), c, k * a);
                }
            }
            Op::Fill { r, round, tone } => {
                let (c, k) = shade(*tone, light);
                g.rrect(*r, *round, c, k * a);
            }
            Op::Arc { at, r, sweep, thick, tone } => {
                let (c, k) = shade(*tone, light);
                g.arc(*at, *r, 0.0, *sweep, *thick, c, k * a);
            }
            Op::Line { points, thick, tone } => {
                let (c, k) = shade(*tone, light);
                let _ = path(g, points, Some(*thick), c, k * a);
            }
            Op::Under { points, tone } => {
                let (c, k) = shade(*tone, light);
                let _ = path(g, points, None, c, 0.16 * k * a);
            }
        }
    }
}
fn path(g: &Gfx, p: &[(f32, f32)], thick: Option<f32>, c: [f32; 3], a: f32) -> Result<()> {
    let v = |p: (f32, f32)| Vector2 { X: p.0, Y: p.1 };
    let (Some(first), true) = (p.first(), a > 0.004) else { return Ok(()) };
    unsafe {
        let f: ID2D1Factory1 = g.d2d.GetFactory()?.cast()?;
        if let Some(t) = thick {
            // Piece by piece: joined into one path, some renderers let sharp turns stick out as spikes.
            let style = f.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, ..Default::default() }, None)?;
            p.windows(2).for_each(|w| g.d2d.DrawLine(v(w[0]), v(w[1]), g.paint(c, a), t, &style));
            return Ok(());
        }
        let geo = f.CreatePathGeometry()?;
        let s = geo.Open()?;
        s.BeginFigure(v(*first), D2D1_FIGURE_BEGIN_FILLED);
        p[1..].iter().for_each(|p| s.AddLine(v(*p)));
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        s.Close()?;
        g.d2d.FillGeometry(&geo, g.paint(c, a), None);
    }
    Ok(())
}

/// The renderer for all widgets of one scale. A single one keeps the memory low, however many
/// widgets there are.
pub struct Studio {
    pub ink: Ink,
    pub widths: RefCell<HashMap<(String, u32), f32>>,
}
impl Studio {
    pub fn new(s: f32) -> Result<Studio> {
        let (w, h) = Size::Large.dips();
        let px = |v: f32| ((v + SWING + 2.0 * MARGIN) * s).ceil() as u32;
        Ok(Studio { ink: Ink::new(Gfx::new(Target::Offscreen, px(w), px(h))?, s), widths: Default::default() })
    }
    pub fn canvas(&self) -> (i32, i32) {
        (self.ink.g.w as i32, self.ink.g.h as i32)
    }
    pub fn ops(&self, d: &Def, size: Size, scope: (&Value, &Value), sk: bool) -> Vec<Op> {
        let s = crate::data::Scope { data: scope.0, options: scope.1, item: None, sk };
        d.node(size).map_or(vec![], |n| build(n, s, size.dips(), &Widths(&self.ink.g, &self.widths)))
    }

    /// The empty glass of a widget `size` dips large over `wall`, a part of the wallpaper as large
    /// as the canvas. Without one it is plain dark glass. `k` is how large it is right now.
    pub fn plate(&mut self, wall: Option<&[u8]>, size: (f32, f32), k: f32, glass: bool, light: f32) -> Result<Plate> {
        let s = self.ink.s;
        match wall {
            Some(px) => self.ink.g.set_background(px),
            None => self.ink.g.has_bg = false,
        }
        let (w, h) = (size.0 * k, size.1 * k);
        let at = [MARGIN + (size.0 - w) / 2.0, MARGIN + (size.1 - h) / 2.0, w, h];
        let c = consts(Shape { rect: at, r: ROUND * k, alpha: 1.0, tint: 0.35, attached: false }, s, glass as u8 as f32, light);
        self.ink.g.frame(c, false, |_| {})?;
        let all = self.ink.g.read_back()?;
        let mut p = Plate { w: ((size.0 + 2.0 * MARGIN) * s).ceil() as i32, h: ((size.1 + 2.0 * MARGIN) * s).ceil() as i32, px: vec![] };
        p.px = cut(&all, self.ink.g.w as usize, p.w as usize, p.h as usize);
        p.fade(MARGIN * s);
        Ok(p)
    }
    /// The glass with everything on it, ready for the screen. `ops` were laid out for `size`; the
    /// widget may be on its way to it and is `now` large.
    pub fn finish(&self, p: &Plate, ops: &[Op], size: (f32, f32), now: (f32, f32), k: f32, light: f32, a: f32) -> Result<Vec<u8>> {
        let s = self.ink.s;
        let layer = self.ink.g.layer(s, |_| {
            let k = k * (now.0 / size.0).min(now.1 / size.1);
            self.ink.view(View { k, x: MARGIN + (now.0 - size.0 * k) / 2.0, y: MARGIN + (now.1 - size.1 * k) / 2.0 });
            draw(&self.ink, ops, light, a);
        })?;
        let (from, w) = (self.ink.g.w as usize * 4, p.w as usize * 4);
        let mut out = p.px.clone();
        for (y, row) in out.chunks_exact_mut(w).enumerate() {
            for (o, c) in row.chunks_exact_mut(4).zip(layer[y * from..].chunks_exact(4)) {
                if c[3] > 0 {
                    let rest = 255 - c[3] as u32;
                    (0..4).for_each(|i| o[i] = (c[i] as u32 + (o[i] as u32 * rest + 127) / 255).min(255) as u8);
                }
            }
        }
        Ok(out)
    }
}
fn cut(px: &[u8], wide: usize, w: usize, h: usize) -> Vec<u8> {
    (0..h).flat_map(|y| &px[y * wide * 4..(y * wide + w) * 4]).copied().collect()
}

#[derive(Default)]
pub struct Plate {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
}
impl Plate {
    /// The shadow is gone before the window ends, so that no edge is seen.
    fn fade(&mut self, room: f32) {
        let (w, h) = (self.w, self.h);
        for (i, p) in self.px.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i as i32 % w, i as i32 / w);
            let edge = x.min(y).min(w - 1 - x).min(h - 1 - y) as f32 / room;
            if edge < 1.0 {
                let k = edge * edge * (3.0 - 2.0 * edge);
                p.iter_mut().for_each(|v| *v = (*v as f32 * k) as u8);
            }
        }
    }
}

/// 0 for dark glass, 1 for light, by what lies behind; `now` stays while it is not clear.
pub fn brightness(px: &[u8], wide: usize, w: usize, h: usize, now: f32) -> f32 {
    let (mut sum, mut n) = (0.0f32, 0.0f32);
    for y in (0..h).step_by(5) {
        for x in (0..w).step_by(7) {
            let Some(p) = px.get((y * wide + x) * 4..(y * wide + x) * 4 + 3) else { continue };
            sum += 0.0722 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.2126 * p[2] as f32;
            n += 255.0;
        }
    }
    match sum / n.max(1.0) {
        l if l > 0.62 => 1.0,
        l if l < 0.52 => 0.0,
        _ => now,
    }
}
