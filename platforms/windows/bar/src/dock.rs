//! The dock: order, magnification and drawing. Works along one axis, so it can stand on any side.
use crate::{bar::fg, config::Edge, draw::*, icons, surface::Surface};
use std::collections::HashMap;

/// Distance from the screen edge, inner margin and space between icons.
pub const GAP: f32 = 8.0;
pub const PAD: f32 = 8.0;
const BETWEEN: f32 = 8.0;
const DIVIDER: f32 = 15.0;
/// How much an icon gives way to a click.
const PRESS: f32 = 0.05;
/// How much an icon grows right under the pointer.
pub const GROW: f32 = 0.55;

#[derive(Clone, PartialEq, Debug)]
pub enum Kind {
    Start,
    /// Index into the list of programs.
    App(usize),
    Divider,
    Bin,
}

/// One place in the dock with everything that moves about it.
pub struct Cell {
    pub kind: Kind,
    pub key: String,
    /// Shell path whose icon is shown.
    pub icon: String,
    pub running: usize,
    pub active: bool,
    /// 0 not there .. 1 full width
    pub grow: Spring,
    /// Centre along the dock, measured from its middle, without magnification.
    pub at: Spring,
    /// Height of the jump while a program starts, in icon sizes.
    pub hop: Spring,
    pub press: Spring,
}
impl Cell {
    pub fn new(kind: Kind, key: String, icon: String) -> Cell {
        Cell { kind, key, icon, running: 0, active: false, grow: Spring::at(0.0), at: Spring::at(0.0), hop: Spring::at(0.0), press: Spring::at(0.0) }
    }
    fn width(&self, size: f32) -> f32 {
        if self.kind == Kind::Divider { DIVIDER } else { size + BETWEEN }
    }
}

/// Room a dock needs beyond its resting length when it magnifies.
pub fn swell(size: f32) -> f32 {
    GROW * (size + BETWEEN) * 2.6
}

/// Icon size that fits `room`, at most `size`.
pub fn fit(size: f32, icons: usize, dividers: usize, room: f32) -> f32 {
    let free = room - PAD * 2.0 - dividers as f32 * DIVIDER;
    size.min(free / icons.max(1) as f32 - BETWEEN).max(16.0)
}

/// Aims the resting positions; returns the length of the dock.
pub fn arrange(cells: &mut [Cell], size: f32, instant: bool) -> f32 {
    let total: f32 = cells.iter().map(|c| c.width(size) * c.grow.to).sum();
    let mut x = -total / 2.0;
    for c in cells {
        let w = c.width(size) * c.grow.to;
        let to = x + w / 2.0;
        // A new icon grows where it belongs instead of flying in.
        if instant || (c.grow.x < 0.01 && c.grow.to > 0.0) {
            c.at = Spring::at(to);
        } else {
            c.at.to = to;
        }
        x += w;
    }
    total + PAD * 2.0 - BETWEEN + 4.0
}

/// Icons after magnification: centre and scale of each, and both ends of the dock.
pub struct Lens {
    pub cells: Vec<(f32, f32)>,
    pub from: f32,
    pub to: f32,
}

/// `p` is the pointer along the dock and `z` how far magnification has set in.
/// What is under the pointer stays there, the rest makes room on both sides.
pub fn lens(cells: &[Cell], size: f32, len: f32, p: f32, z: f32) -> Lens {
    let reach = (size + BETWEEN) * 2.6;
    let extra: Vec<f32> = cells
        .iter()
        .map(|c| {
            if c.kind == Kind::Divider {
                return 0.0;
            }
            let d = ((p - c.at.x).abs() / reach).min(1.0);
            (std::f32::consts::FRAC_PI_2 * d).cos().powi(2) * GROW * z
        })
        .collect();
    let wide = |i: usize| cells[i].width(size) * cells[i].grow.x.max(0.0);
    let shift: f32 = (0..cells.len()).map(|i| extra[i] * wide(i) * ((p - cells[i].at.x) / wide(i).max(0.01) + 0.5).clamp(0.0, 1.0)).sum();
    let mut before = -shift;
    let out = (0..cells.len())
        .map(|i| {
            let e = extra[i] * wide(i);
            let r = (cells[i].at.x + before + e / 2.0, 1.0 + extra[i]);
            before += e;
            r
        })
        .collect();
    Lens { cells: out, from: -len / 2.0 - shift, to: len / 2.0 + before }
}

/// Place for a dragged icon among the programs: how many of them lie before `p`.
pub fn slot(cells: &[Cell], skip: usize, p: f32) -> usize {
    cells.iter().enumerate().filter(|(i, c)| matches!(c.kind, Kind::App(_)) && *i != skip && c.at.to < p).count()
}

/// Where the dock is inside its window.
#[derive(Clone, Copy)]
pub struct Stand {
    pub edge: Edge,
    /// Middle of the resting dock along the edge.
    pub mid: f32,
    /// Size of the window across the edge.
    pub depth: f32,
    pub size: f32,
}
impl Stand {
    pub fn thick(&self) -> f32 {
        self.size + PAD * 2.0
    }
    /// A rectangle given along the edge and by its distance from it.
    pub fn rect(&self, from: f32, to: f32, near: f32, far: f32) -> [f32; 4] {
        match self.edge {
            Edge::Bottom => [self.mid + from, self.depth - far, to - from, far - near],
            Edge::Left => [near, self.mid + from, far - near, to - from],
            Edge::Right => [self.depth - far, self.mid + from, far - near, to - from],
        }
    }
    pub fn glass(&self, l: &Lens) -> [f32; 4] {
        self.rect(l.from, l.to, GAP, GAP + self.thick())
    }
}

pub struct Scene<'a> {
    pub cells: &'a [Cell],
    pub lens: &'a Lens,
    pub stand: Stand,
    pub icons: &'a HashMap<String, crate::apps::Pixels>,
    /// Dragged icon and its pointer position in the window.
    pub drag: Option<(usize, (f32, f32))>,
}

pub fn draw(s: &Surface, i: &Ink, d: &Scene, light: f32) {
    let c = fg(light);
    let st = d.stand;
    for (n, (cell, (at, k))) in d.cells.iter().zip(&d.lens.cells).enumerate() {
        let g = cell.grow.x.clamp(0.0, 1.2);
        if g < 0.02 {
            continue;
        }
        let a = g.min(1.0);
        if cell.kind == Kind::Divider {
            i.g.rrect(st.rect(at - 0.6, at + 0.6, GAP + PAD + 4.0, GAP + st.thick() - PAD - 4.0), 0.6, c, 0.28 * a);
            continue;
        }
        let size = st.size * k * g * (1.0 - PRESS * cell.press.x);
        // Icons stand on the inner margin and grow away from the screen edge.
        let foot = GAP + PAD + (st.size * k * (1.0 - g * (1.0 - PRESS * cell.press.x))) / 2.0 + cell.hop.x * st.size;
        let mut r = st.rect(at - size / 2.0, at + size / 2.0, foot, foot + size);
        if let Some((_, p)) = d.drag.filter(|x| x.0 == n) {
            r = [p.0 - size * 0.54, p.1 - size * 0.54, size * 1.08, size * 1.08];
        }
        if cell.kind == Kind::Start {
            start(i, r, a);
        } else if let Some(b) = d.icons.get(&cell.icon).and_then(|p| s.bitmap(&cell.icon, 0, p)) {
            i.picture(&b, r, a);
        } else {
            i.g.rrect(r, size * 0.24, c, 0.16 * a);
        }
        if cell.running > 0 {
            // A dot per program, longer for the one in front.
            let w = if cell.active { 7.0 } else { 2.0 };
            i.g.rrect(st.rect(at - w, at + w, GAP + 2.6, GAP + 5.8), 1.6, if cell.active { BLUE } else { c }, if cell.active { 1.0 } else { 0.55 } * a);
        }
    }
}

/// Our own start button, drawn like a neighbouring app icon.
fn start(i: &Ink, r: [f32; 4], a: f32) {
    let m = r[2] * 0.06;
    let t = [r[0] + m, r[1] + m, r[2] - 2.0 * m, r[3] - 2.0 * m];
    i.g.rrect(t, t[2] * 0.24, [0.12, 0.42, 0.95], a);
    i.g.rrect([t[0], t[1], t[2], t[3] * 0.5], t[2] * 0.24, WHITE, 0.10 * a);
    i.icon(icons::LAYOUT_GRID, (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0), t[2] * 0.56, t[2] * 0.045, WHITE, a);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dock(n: usize) -> Vec<Cell> {
        let mut v: Vec<Cell> = (0..n).map(|i| Cell::new(Kind::App(i), i.to_string(), String::new())).collect();
        v.push(Cell::new(Kind::Divider, "|".into(), String::new()));
        v.push(Cell::new(Kind::Bin, "bin".into(), String::new()));
        v.iter_mut().for_each(|c| c.grow = Spring::at(1.0));
        v
    }

    #[test]
    fn magnifies_around_the_pointer() {
        let mut d = dock(8);
        let len = arrange(&mut d, 48.0, true);
        let rest = lens(&d, 48.0, len, 0.0, 0.0);
        assert!((rest.from + rest.to).abs() < 0.01 && rest.cells.iter().all(|c| c.1 == 1.0));
        for p in [d[0].at.x, 13.0, -70.0, d[9].at.x] {
            let l = lens(&d, 48.0, len, p, 1.0);
            assert!(l.to - l.from > len);
            // Neighbours never overlap.
            for w in l.cells.windows(2) {
                assert!(w[1].0 > w[0].0);
            }
            for i in 0..7 {
                let (a, b) = (l.cells[i], l.cells[i + 1]);
                assert!(b.0 - a.0 >= 24.0 * (a.1 + b.1));
            }
            // The icon under the pointer is still under it.
            let near = |c: &[f32]| (0..c.len()).min_by(|a, b| (c[*a] - p).abs().total_cmp(&(c[*b] - p).abs())).unwrap();
            let base: Vec<f32> = d.iter().map(|c| c.at.x).collect();
            let big: Vec<f32> = l.cells.iter().map(|c| c.0).collect();
            assert_eq!(near(&base), near(&big));
        }
    }

    #[test]
    fn drops_and_fits() {
        let mut d = dock(4);
        arrange(&mut d, 48.0, true);
        assert_eq!((slot(&d, 0, -1000.0), slot(&d, 0, d[2].at.x + 1.0), slot(&d, 0, 1000.0)), (0, 2, 3));
        assert_eq!(fit(48.0, 10, 1, 2000.0), 48.0);
        let s = fit(48.0, 30, 1, 900.0);
        assert!(30.0 * (s + BETWEEN) + DIVIDER + PAD * 2.0 <= 900.1);
    }

    #[test]
    fn stands_on_every_side() {
        let st = |edge| Stand { edge, mid: 500.0, depth: 120.0, size: 48.0 };
        assert_eq!(st(Edge::Bottom).rect(-10.0, 10.0, 8.0, 72.0), [490.0, 48.0, 20.0, 64.0]);
        assert_eq!(st(Edge::Left).rect(-10.0, 10.0, 8.0, 72.0), [8.0, 490.0, 64.0, 20.0]);
        assert_eq!(st(Edge::Right).rect(-10.0, 10.0, 8.0, 72.0), [48.0, 490.0, 64.0, 20.0]);
    }
}
