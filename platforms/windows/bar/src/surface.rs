//! One glass bubble in its own click-through window.
use crate::{capture, draw::*, gfx::*};
use std::time::{Duration, Instant};
use std::{cell::RefCell, collections::HashMap};
use windows::{
    core::*,
    Win32::{Foundation::*, Graphics::Direct2D::ID2D1Bitmap1, UI::WindowsAndMessaging::*},
};

/// Where a bubble is inside its window, in dips.
#[derive(Clone, Copy, Default, Debug)]
pub struct Shape {
    pub rect: [f32; 4],
    pub r: f32,
    /// Joined to the upper screen edge.
    pub attached: bool,
    pub alpha: f32,
    pub tint: f32,
}

pub struct Surface {
    pub hwnd: HWND,
    pub area: RECT,
    pub s: f32,
    pub ink: Option<Ink>,
    pub slot: capture::Slot,
    pub light: Spring,
    pub dirty: bool,
    bg: Vec<u8>,
    /// A picture that differs only away from the bubble, where that is, and when it is used.
    later: Option<(Vec<u8>, [f32; 4], Instant)>,
    bitmaps: RefCell<HashMap<String, (u32, ID2D1Bitmap1)>>,
}

pub fn width(r: RECT) -> i32 {
    r.right - r.left
}
pub fn height(r: RECT) -> i32 {
    r.bottom - r.top
}

/// Between pictures that change only the blur.
const PAUSE: Duration = Duration::from_millis(400);
/// The part that shows clearly through the glass, in pixels: left, top, right, bottom.
fn near(r: [f32; 4], s: f32) -> [usize; 4] {
    let m = 3.0;
    [r[0] - m, r[1] - m, r[0] + r[2] + m, r[1] + r[3] + m].map(|v| (v * s).max(0.0) as usize)
}
/// Whether two pictures `w` pixels wide are the same in one part.
fn alike(a: &[u8], b: &[u8], w: usize, [l, t, r, u]: [usize; 4]) -> bool {
    let (r, u) = (r.min(w), u.min(b.len() / 4 / w.max(1)));
    a.len() == b.len() && (t..u).all(|y| l >= r || a[(y * w + l) * 4..(y * w + r) * 4] == b[(y * w + l) * 4..(y * w + r) * 4])
}

impl Surface {
    pub fn new(hwnd: HWND) -> Surface {
        Surface { hwnd, area: RECT::default(), s: 1.0, ink: None, slot: Default::default(), light: Spring::at(0.0), dirty: true, bg: vec![], later: None, bitmaps: Default::default() }
    }

    /// Moves the window; the renderer is made on first use and again when the size changes.
    pub fn place(&mut self, area: RECT, s: f32) -> Result<()> {
        let same = self.ink.is_some() && width(area) == width(self.area) && height(area) == height(self.area) && s == self.s;
        if area != self.area {
            unsafe { SetWindowPos(self.hwnd, Some(HWND_TOPMOST), area.left, area.top, width(area), height(area), SWP_NOACTIVATE)? };
        }
        (self.area, self.s) = (area, s);
        self.dirty = true;
        if !same { self.build() } else { Ok(()) }
    }

    /// The same, but only what depends on the size is made anew. Pictures stay.
    #[allow(dead_code)] // only the switcher changes its size often
    pub fn fit(&mut self, area: RECT, s: f32) -> Result<()> {
        let Some(i) = &mut self.ink else { return self.place(area, s) };
        unsafe { SetWindowPos(self.hwnd, Some(HWND_TOPMOST), area.left, area.top, width(area), height(area), SWP_NOACTIVATE)? };
        (self.area, self.s, self.dirty) = (area, s, true);
        i.s = s;
        if let Err(e) = i.g.resize(width(area) as u32, height(area) as u32) {
            crate::log(&format!("another size: {e}"));
            return self.build();
        }
        Ok(())
    }

    pub fn build(&mut self) -> Result<()> {
        // A window can hold only one composition target, and pictures belong to the old device.
        self.bitmaps.borrow_mut().clear();
        if let Some(i) = &mut self.ink {
            i.g.release();
        }
        self.ink = None;
        self.later = None;
        self.ink = Some(Ink::new(Gfx::new(Target::Window(self.hwnd), width(self.area) as u32, height(self.area) as u32)?, self.s));
        self.bg.clear();
        self.dirty = true;
        Ok(())
    }

    /// Takes the newest picture of the desktop and picks dark or light glass for the bubble.
    pub fn take_background(&mut self, rect: [f32; 4]) {
        let px = self.slot.lock().unwrap().take();
        let Some((px, ink)) = px.zip(self.ink.as_mut()) else { return };
        self.later = None;
        ink.g.set_background(&px);
        self.bg = px;
        self.measure(rect);
        self.dirty = true;
    }
    /// The same for a bubble that is small in its window. What changes away from it, such as a
    /// video below the bar, only tints its blur a little, so that waits for its turn.
    #[allow(dead_code)] // the search shares this file
    pub fn take_near(&mut self, rect: [f32; 4]) {
        let new = self.slot.lock().unwrap().take();
        let (Some(px), Some(ink)) = (new, &self.ink) else { return };
        if ink.g.has_bg && alike(&self.bg, &px, ink.g.w as usize, near(rect, self.s)) {
            let due = self.later.as_ref().map_or_else(|| Instant::now() + PAUSE, |l| l.2);
            self.later = Some((px, rect, due));
            return;
        }
        *self.slot.lock().unwrap() = Some(px);
        self.take_background(rect);
    }
    /// Uses a picture that waited long enough; otherwise says how much longer.
    #[allow(dead_code)]
    pub fn settle(&mut self) -> Option<Duration> {
        let left = self.later.as_ref()?.2.saturating_duration_since(Instant::now());
        if !left.is_zero() {
            return Some(left);
        }
        let (px, rect, _) = self.later.take()?;
        // One that came meanwhile is newer.
        self.slot.lock().unwrap().get_or_insert(px);
        self.take_background(rect);
        None
    }
    /// Dark glass that needs no picture of the desktop.
    pub fn plain(&mut self) {
        let _ = self.slot.lock().unwrap().take();
        self.later = None;
        if let Some(i) = &mut self.ink {
            i.g.has_bg = false;
        }
        self.bg.clear();
        self.light = Spring::at(0.0);
        self.dirty = true;
    }
    pub fn measure(&mut self, r: [f32; 4]) {
        let Some(ink) = &self.ink else { return };
        let k = [r[0], r[1], r[0] + r[2], r[1] + r[3]].map(|v| (v * self.s).max(0.0) as usize);
        if let Some(l) = brightness(&self.bg, ink.g.w as usize, k) {
            if l > 0.62 {
                self.light.to = 1.0;
            } else if l < 0.52 {
                self.light.to = 0.0;
            }
        }
    }

    pub fn bitmap(&self, key: &str, rev: u32, px: &(u32, u32, Vec<u8>)) -> Option<ID2D1Bitmap1> {
        let mut map = self.bitmaps.borrow_mut();
        if let Some((_, b)) = map.get(key).filter(|b| b.0 == rev) {
            return Some(b.clone());
        }
        let b = self.ink.as_ref()?.g.bitmap(px.0, px.1, &px.2).ok()?;
        map.insert(key.into(), (rev, b.clone()));
        Some(b)
    }

    /// Frees the pictures whose key does not pass.
    pub fn keep(&self, f: impl Fn(&str) -> bool) {
        self.bitmaps.borrow_mut().retain(|k, _| f(k));
    }

    pub fn frame(&self, p: Shape, glass: f32, sync: bool, draw: impl FnOnce(&Ink, f32)) -> Result<()> {
        let Some(ink) = &self.ink else { return Ok(()) };
        let light = self.light.x * glass;
        ink.g.frame(consts(p, self.s, glass, light), sync, |_| draw(ink, light))
    }

    /// Like `frame`, with another piece that melts into the shape: rectangle, corners and how far
    /// the two flow into each other.
    #[allow(dead_code)]
    pub fn frame_with(&self, p: Shape, more: Option<([f32; 4], f32, f32)>, glass: f32, sync: bool, draw: impl FnOnce(&Ink, f32)) -> Result<()> {
        let Some(ink) = &self.ink else { return Ok(()) };
        let (light, s) = (self.light.x * glass, self.s);
        let mut c = consts(p, s, glass, light);
        if let Some(([x, y, w, h], r, blend)) = more {
            (c.c2, c.h2) = ([(x + w / 2.0) * s, (y + h / 2.0) * s], [w / 2.0 * s, h / 2.0 * s]);
            (c.r2, c.blend) = (r.min(w / 2.0).min(h / 2.0) * s, blend * s);
        }
        ink.g.frame(c, sync, |_| draw(ink, light))
    }

    /// Loose pieces of glass over a blur; with `boxed` 1 the box `p` like in `frame`.
    #[allow(dead_code)]
    pub fn frame_tiles(&self, p: Shape, glass: f32, boxed: f32, list: &[Tile], sync: bool, draw: impl FnOnce(&Ink, f32)) -> Result<()> {
        let Some(ink) = &self.ink else { return Ok(()) };
        let light = self.light.x * glass;
        let mut t = Tiles { accent: active(), boxed, count: list.len().min(32) as f32, ..Default::default() };
        for (n, x) in list.iter().take(32).enumerate() {
            let ([l, u, w, h], s) = (x.rect, self.s);
            t.at[n] = [(l + w / 2.0) * s, (u + h / 2.0) * s, w / 2.0 * s, h / 2.0 * s];
            t.look[n] = [x.r.min(w / 2.0).min(h / 2.0) * s, x.fill.clamp(0.0, 1.0), x.alpha.clamp(0.0, 1.0), x.glow];
        }
        ink.g.frame_tiles(consts(p, self.s, glass, light), &t, sync, |_| draw(ink, light))
    }
}

/// One loose piece of glass, in dips.
#[derive(Clone, Copy, Debug)]
pub struct Tile {
    pub rect: [f32; 4],
    pub r: f32,
    /// Share of the accent colour.
    pub fill: f32,
    pub alpha: f32,
    /// 1 under the pointer.
    pub glow: f32,
}

pub fn consts(p: Shape, s: f32, glass: f32, light: f32) -> Consts {
    let [x, y, w, h] = p.rect;
    // Attached, it continues above the screen, which leaves the upper corners out of sight.
    let up = if p.attached { 40.0 } else { 0.0 };
    Consts {
        c: [(x + w / 2.0) * s, (y + (h - up) / 2.0) * s],
        h: [w / 2.0 * s, (h + up) / 2.0 * s],
        r: p.r.min(w / 2.0).min(h / 2.0) * s,
        s,
        glass,
        light,
        tint: p.tint,
        fillet: if p.attached { 9.0 * s } else { 0.0 },
        over: 1.0,
        fade: 1.0 - p.alpha.clamp(0.0, 1.0),
        ..Default::default()
    }
}

/// Average brightness of a rectangle (left, top, right, bottom) in a BGRA picture.
fn brightness(bg: &[u8], w: usize, r: [usize; 4]) -> Option<f32> {
    let h = bg.len() / 4 / w.max(1);
    let (mut sum, mut n) = (0.0f32, 0.0f32);
    for y in (r[1]..r[3].min(h)).step_by(5) {
        for x in (r[0]..r[2].min(w)).step_by(7) {
            let p = &bg[(y * w + x) * 4..];
            sum += 0.0722 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.2126 * p[2] as f32;
            n += 255.0;
        }
    }
    (n > 0.0).then(|| sum / n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_changes_near_the_bubble_count() {
        let old = vec![0u8; 20 * 10 * 4];
        let with = |x: usize, y: usize| {
            let mut v = old.clone();
            v[(y * 20 + x) * 4 + 1] = 9;
            v
        };
        let part = near([6.0, 0.0, 6.0, 4.0], 1.0);
        assert_eq!(part, [3, 0, 15, 7]);
        assert!(alike(&old, &with(5, 8), 20, part) && alike(&old, &with(17, 2), 20, part));
        assert!(!alike(&old, &with(14, 6), 20, part) && !alike(&old, &[], 20, part));
        assert!(!alike(&old, &with(19, 9), 20, [0, 0, 99, 99]));
    }
}
