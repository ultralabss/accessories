//! The dock: order, magnification and drawing. Works along one axis, so it can stand on any side.
use crate::{badge::Badge, bar::fg, config::Edge, draw::*, icons, surface::Surface};
use std::collections::HashMap;

/// Distance from the screen edge, inner margin and space between icons.
pub const GAP: f32 = 8.0;
pub const PAD: f32 = 8.0;
const BETWEEN: f32 = 8.0;
const DIVIDER: f32 = 15.0;
/// How much an icon gives way to a click.
const PRESS: f32 = 0.05;
/// How much the icon under the pointer grows.
pub const GROW: f32 = 0.36;
/// Glass around an enlarged icon where the edge curves.
const RIM: f32 = 5.0;

#[derive(Clone, PartialEq, Debug)]
pub enum Kind {
    Start,
    /// Index into the list of programs.
    App(usize),
    Divider,
    /// The newest file among the downloads.
    Downloads,
    Bin,
}

/// One place in the dock with everything that moves about it.
pub struct Cell {
    pub kind: Kind,
    pub key: String,
    /// Shell path whose icon is shown.
    pub icon: String,
    /// What it showed before, until the new picture has come in (`swap` 0..1).
    pub was: String,
    pub swap: Spring,
    pub running: usize,
    pub active: bool,
    /// 0 not there .. 1 full width
    pub grow: Spring,
    /// Centre along the dock, measured from its middle, without magnification.
    pub at: Spring,
    /// Height of the jump while a program starts, in icon sizes.
    pub hop: Spring,
    pub press: Spring,
    /// The last badge, which stays while it leaves (`pop` 0..1).
    pub badge: Option<Badge>,
    pub pop: Spring,
    /// 0 at rest .. 1 enlarged under the pointer
    pub mag: Spring,
}
impl Cell {
    pub fn new(kind: Kind, key: String, icon: String) -> Cell {
        Cell { kind, key, icon, was: String::new(), swap: Spring::at(1.0), running: 0, active: false, grow: Spring::at(0.0), at: Spring::at(0.0), hop: Spring::at(0.0), press: Spring::at(0.0), badge: None, pop: Spring::at(0.0), mag: Spring::at(0.0) }
    }
    pub fn show(&mut self, icon: String) {
        if icon != self.icon {
            let old = std::mem::replace(&mut self.icon, icon);
            if !old.is_empty() {
                // One that never arrived gives way to the one still on show.
                if self.swap.to > 0.0 || self.was.is_empty() {
                    self.was = old;
                }
                self.swap = Spring::at(0.0);
            }
        }
    }
    pub fn mark(&mut self, b: Option<Badge>) {
        self.pop.aim(b.is_some() as u8 as f32, 5.0);
        if b.is_some() && b != self.badge {
            if self.badge.is_some() && self.pop.x > 0.5 {
                // One more: it swells for a moment.
                self.pop.v += 7.0;
            }
            self.badge = b;
        }
    }
    fn width(&self, size: f32) -> f32 {
        if self.kind == Kind::Divider { DIVIDER } else { size + BETWEEN }
    }
}

/// Room a dock needs beyond its resting length when it magnifies.
pub fn swell(size: f32) -> f32 {
    // Two of them for the moment in which one takes over from the other.
    GROW * (size + BETWEEN) * 2.0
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

/// Every enlarged icon grows around its own middle and pushes both sides away by the same
/// amount, so the one under the pointer never moves, whatever the pointer does on it.
pub fn lens(cells: &[Cell], size: f32, len: f32) -> Lens {
    let extra: Vec<f32> = cells.iter().map(|c| if c.kind == Kind::Divider { 0.0 } else { c.mag.x * GROW }).collect();
    let wide = |i: usize| extra[i] * cells[i].width(size) * cells[i].grow.x.max(0.0) / 2.0;
    let all: f32 = (0..cells.len()).map(wide).sum();
    let mut before = 0.0;
    let out = (0..cells.len())
        .map(|i| {
            let e = wide(i);
            // Half of what lies before pushes this way, half of what comes after the other.
            let at = cells[i].at.x + before - (all - before - e);
            before += e;
            (at, 1.0 + extra[i])
        })
        .collect();
    Lens { cells: out, from: -len / 2.0 - all, to: len / 2.0 + all }
}

/// A second piece of glass that melts into the dock behind the enlarged icon, so that the edge
/// curves around it: its rectangle and corners, and how far the two flow into each other.
pub struct Bulge {
    pub rect: [f32; 4],
    pub r: f32,
    pub blend: f32,
}
/// From icon to icon there is one that flows along, not two.
pub fn bulge(cells: &[Cell], l: &Lens, st: &Stand) -> Option<Bulge> {
    let mag = |c: &Cell| if c.kind == Kind::Divider { 0.0 } else { c.mag.x.max(0.0) * c.grow.x.clamp(0.0, 1.0) };
    let all: f32 = cells.iter().map(mag).sum();
    if all < 0.01 {
        return None;
    }
    let at = cells.iter().zip(&l.cells).map(|(c, p)| mag(c) * p.0).sum::<f32>() / all;
    let blend = st.thick() * 0.5;
    // Where both meet, the edge lies a quarter of the blend further out. Around the icon stays a
    // narrow rim. At 0 it lies so deep in the dock that nothing of it shows.
    let out = st.size * GROW - st.pad + RIM - blend * 0.25;
    let far = st.gap + st.thick() + out * all.min(1.15) - blend * 1.1 * (1.0 - all).max(0.0);
    // The side at the edge of the screen stays straight.
    let near = (st.gap + blend * 1.1).min(far - 8.0);
    let half = st.size * (1.0 + GROW) * 0.5 + RIM - blend * 0.25;
    let rect = st.rect(at - half, at + half, near, far);
    Some(Bulge { rect, r: half.min((far - near) / 2.0), blend })
}

/// Place for a dragged icon among the programs: how many of them lie before `p`.
pub fn slot(cells: &[Cell], skip: usize, p: f32) -> usize {
    cells.iter().enumerate().filter(|(i, c)| matches!(c.kind, Kind::App(_)) && *i != skip && c.at.to < p).count()
}

/// The least width of a bar below a dock at the side.
const COLUMN: f32 = 58.0;
/// The most a margin can be, see `pad`.
pub const PAD_MOST: f32 = (COLUMN - crate::config::SIZES.0) / 2.0;
/// Between the glass and the icons, across the edge. With the bar below it, both are equally
/// wide, so that their icons lie on one line.
pub fn pad(size: f32, column: bool) -> f32 {
    if column { PAD.max((COLUMN - size) / 2.0) } else { PAD }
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
    /// From the edge of the screen to the glass.
    pub gap: f32,
    /// From the glass to the icons, across the edge.
    pub pad: f32,
    /// Length of the edge, for a dock that is as long as the edge.
    pub full: Option<f32>,
}
impl Stand {
    pub fn thick(&self) -> f32 {
        self.size + self.pad * 2.0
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
        match self.full {
            // Its other sides lie beyond the screen, so that they do not shine.
            Some(all) => self.rect(-self.mid - 20.0, all - self.mid + 20.0, -20.0, self.thick()),
            None => self.rect(l.from, l.to, self.gap, self.gap + self.thick()),
        }
    }
}

pub struct Scene<'a> {
    pub cells: &'a [Cell],
    pub lens: &'a Lens,
    pub stand: Stand,
    pub icons: &'a HashMap<String, crate::apps::Pixels>,
    /// Dragged icon and its pointer position in the window.
    pub drag: Option<(usize, (f32, f32))>,
    /// Less than 1 while the dock turns into something else.
    pub alpha: f32,
}

pub fn draw(s: &Surface, i: &Ink, d: &Scene, light: f32) {
    let c = fg(light);
    let st = d.stand;
    for (n, (cell, (at, k))) in d.cells.iter().zip(&d.lens.cells).enumerate() {
        let g = cell.grow.x.clamp(0.0, 1.2);
        if g < 0.02 {
            continue;
        }
        let a = g.min(1.0) * d.alpha;
        if cell.kind == Kind::Divider {
            i.g.rrect(st.rect(at - 0.6, at + 0.6, st.gap + st.pad + 4.0, st.gap + st.thick() - st.pad - 4.0), 0.6, c, 0.28 * a);
            continue;
        }
        let size = st.size * k * g * (1.0 - PRESS * cell.press.x);
        // Icons stand on the inner margin and grow away from the screen edge.
        let foot = st.gap + st.pad + (st.size * k * (1.0 - g * (1.0 - PRESS * cell.press.x))) / 2.0 + cell.hop.x * st.size;
        let mut r = st.rect(at - size / 2.0, at + size / 2.0, foot, foot + size);
        if let Some((_, p)) = d.drag.filter(|x| x.0 == n) {
            r = [p.0 - size * 0.54, p.1 - size * 0.54, size * 1.08, size * 1.08];
        }
        if cell.kind == Kind::Start {
            start(i, r, a);
        } else if let Some(b) = d.icons.get(&cell.icon).and_then(|p| s.bitmap(&cell.icon, 0, p)) {
            let k = cell.swap.x.clamp(0.0, 1.0);
            if let Some(o) = d.icons.get(&cell.was).filter(|_| k < 1.0).and_then(|p| s.bitmap(&cell.was, 0, p)) {
                put(i, &cell.was, &o, scaled(r, 1.0 - 0.15 * k), a * (1.0 - k));
            }
            put(i, &cell.icon, &b, scaled(r, 0.75 + 0.25 * cell.swap.x), a * k);
        } else if let Some(o) = d.icons.get(&cell.was).and_then(|p| s.bitmap(&cell.was, 0, p)) {
            put(i, &cell.was, &o, r, a);
        } else {
            i.g.rrect(r, size * 0.24, c, 0.16 * a);
        }
        if let Some(b) = cell.badge.as_ref().filter(|_| cell.pop.x > 0.02) {
            badge(s, i, b, r, cell.pop.x, a);
        }
        if cell.running > 0 {
            // A dot per program, longer for the one in front.
            let w = if cell.active { 7.0 } else { 2.0 };
            i.g.rrect(st.rect(at - w, at + w, st.gap + 2.6, st.gap + 5.8), 1.6, c, 0.55 * a);
        }
    }
}

/// On the upper right corner of an icon at `r`; `k` is how much of it is there.
fn badge(s: &Surface, i: &Ink, b: &Badge, r: [f32; 4], k: f32, a: f32) {
    let a = a * (k * 2.0).min(1.0);
    let high = (r[2] * 0.4).clamp(13.0, 24.0);
    let (mx, my) = (r[0] + r[2] - high * 0.26, r[1] + high * 0.26);
    let at = |w: f32, h: f32| [mx - w * k / 2.0, my - h * k / 2.0, w * k, h * k];
    const RED: [f32; 3] = [1.0, 0.23, 0.19];
    match b {
        Badge::Dot => {
            let d = high * 0.68;
            i.g.rrect(at(d + 1.6, d + 1.6), (d + 1.6) * k / 2.0, [0.0; 3], 0.22 * a);
            i.g.rrect(at(d, d), d * k / 2.0, RED, a);
        }
        Badge::Count(n) => {
            let t = if *n > 99 { "99+".to_string() } else { n.to_string() };
            let size = high * 0.66;
            // Grows to the left, so that it does not reach over the next icon.
            let w = (i.g.text_width(&t, size, 700) + high * 0.52).max(high);
            let left = (w - high) / 2.0 * 0.8;
            let mut p = at(w, high);
            p[0] -= left * k;
            i.g.rrect([p[0] - 0.8, p[1] - 0.8, p[2] + 1.6, p[3] + 1.6], (p[3] + 1.6) / 2.0, [0.0; 3], 0.22 * a);
            i.g.rrect(p, p[3] / 2.0, RED, a);
            i.g.text(&t, p, size * k.clamp(0.3, 1.2), 700, 0, WHITE, a);
        }
        Badge::Picture(rev, px) => {
            if let Some(b) = s.bitmap(&format!("badge:{rev}"), 0, px) {
                i.picture(&b, at(high * 1.08, high * 1.08), a);
            }
        }
    }
}

fn scaled(r: [f32; 4], k: f32) -> [f32; 4] {
    [r[0] + r[2] * (1.0 - k) / 2.0, r[1] + r[3] * (1.0 - k) / 2.0, r[2] * k, r[3] * k]
}
/// An icon, or a photo with round corners.
fn put(i: &Ink, key: &str, b: &windows::Win32::Graphics::Direct2D::ID2D1Bitmap1, r: [f32; 4], a: f32) {
    if !key.starts_with("file:") || !crate::apps::pictured(key) {
        return i.picture(b, r, a);
    }
    let z = unsafe { b.GetSize() };
    let k = (r[2] / z.width.max(1.0)).min(r[3] / z.height.max(1.0)) * 0.94;
    let (w, h) = (z.width * k, z.height * k);
    let t = [r[0] + (r[2] - w) / 2.0, r[1] + (r[3] - h) / 2.0, w, h];
    i.cover(b, t, r[2] * 0.09, a);
    i.g.rrect_line(t, r[2] * 0.09, 1.0, WHITE, 0.35 * a);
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
    fn the_edge_curves_around_the_enlarged_icon() {
        let mut c: Vec<Cell> = (0..5).map(|i| Cell::new(Kind::App(i), i.to_string(), String::new())).collect();
        c.iter_mut().for_each(|c| c.grow = Spring::at(1.0));
        let len = arrange(&mut c, 48.0, true);
        let st = Stand { edge: Edge::Bottom, mid: 400.0, depth: 170.0, size: 48.0, gap: GAP, pad: PAD, full: None };
        let of = |c: &[Cell]| bulge(c, &lens(c, 48.0, len), &st);
        assert!(of(&c).is_none());
        let top = st.glass(&lens(&c, 48.0, len))[1];
        // Begins out of sight: where the two lie further apart than the blend they do not touch.
        c[2].mag = Spring::at(0.02);
        let b = of(&c).unwrap();
        assert!(b.rect[1] - top > b.blend);
        c[2].mag = Spring::at(1.0);
        let b = of(&c).unwrap();
        let icon = st.depth - GAP - PAD - 48.0 * (1.0 + GROW);
        assert!((b.rect[1] - b.blend * 0.25 - (icon - RIM)).abs() < 0.01 && b.rect[0] + b.rect[2] / 2.0 == 400.0);
        // The edge at the screen stays as it is.
        assert!(st.depth - GAP - (b.rect[1] + b.rect[3]) > b.blend);
        // From one icon to the next it is between them, as far out as before.
        (c[2].mag, c[3].mag) = (Spring::at(0.5), Spring::at(0.5));
        let m = of(&c).unwrap();
        assert!((m.rect[1] - b.rect[1]).abs() < 0.01 && m.rect[0] > b.rect[0]);
    }
    #[test]
    fn magnifies_only_the_one() {
        let mut d = dock(8);
        let len = arrange(&mut d, 48.0, true);
        let rest = lens(&d, 48.0, len);
        assert!((rest.from + rest.to).abs() < 0.01 && rest.cells.iter().all(|c| c.1 == 1.0));
        for n in [0, 3, 9] {
            d.iter_mut().for_each(|c| c.mag = Spring::at(0.0));
            d[n].mag = Spring::at(1.0);
            let l = lens(&d, 48.0, len);
            assert!((l.cells[n].0 - d[n].at.x).abs() < 0.01 && l.to - l.from > len);
            assert!(l.cells.iter().enumerate().all(|(i, c)| (c.1 > 1.0) == (i == n)));
            // Also halfway from one to the next, neighbours never overlap.
            if n < 7 {
                (d[n].mag, d[n + 1].mag) = (Spring::at(0.6), Spring::at(0.5));
                let l = lens(&d, 48.0, len);
                for w in l.cells[..8].windows(2) {
                    assert!(w[1].0 - w[0].0 >= 24.0 * (w[0].1 + w[1].1));
                }
            }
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
        let st = |edge| Stand { edge, mid: 500.0, depth: 120.0, size: 48.0, gap: GAP, pad: PAD, full: None };
        assert_eq!(st(Edge::Bottom).rect(-10.0, 10.0, 8.0, 72.0), [490.0, 48.0, 20.0, 64.0]);
        let l = Lens { cells: vec![], from: -10.0, to: 10.0 };
        let g = Stand { gap: 0.0, full: Some(1000.0), ..st(Edge::Bottom) }.glass(&l);
        assert_eq!(g, [-20.0, 56.0, 1040.0, 84.0]);
        assert_eq!(st(Edge::Left).rect(-10.0, 10.0, 8.0, 72.0), [8.0, 490.0, 64.0, 20.0]);
        assert_eq!(st(Edge::Right).rect(-10.0, 10.0, 8.0, 72.0), [48.0, 490.0, 64.0, 20.0]);
    }
}
