//! One glass bubble in its own click-through window.
use crate::{capture, draw::*, gfx::*};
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
    bitmaps: RefCell<HashMap<String, (u32, ID2D1Bitmap1)>>,
}

pub fn width(r: RECT) -> i32 {
    r.right - r.left
}
pub fn height(r: RECT) -> i32 {
    r.bottom - r.top
}

impl Surface {
    pub fn new(hwnd: HWND) -> Surface {
        Surface { hwnd, area: RECT::default(), s: 1.0, ink: None, slot: Default::default(), light: Spring::at(0.0), dirty: true, bg: vec![], bitmaps: Default::default() }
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

    pub fn build(&mut self) -> Result<()> {
        // A window can hold only one composition target, and pictures belong to the old device.
        self.bitmaps.borrow_mut().clear();
        if let Some(i) = &mut self.ink {
            i.g.release();
        }
        self.ink = None;
        self.ink = Some(Ink::new(Gfx::new(Target::Window(self.hwnd), width(self.area) as u32, height(self.area) as u32)?, self.s));
        self.bg.clear();
        self.dirty = true;
        Ok(())
    }

    /// Takes the newest picture of the desktop and picks dark or light glass for the bubble.
    pub fn take_background(&mut self, rect: [f32; 4]) {
        let px = self.slot.lock().unwrap().take();
        let Some((px, ink)) = px.zip(self.ink.as_mut()) else { return };
        ink.g.set_background(&px);
        self.bg = px;
        self.measure(rect);
        self.dirty = true;
    }
    /// Dark glass that needs no picture of the desktop.
    pub fn plain(&mut self) {
        let _ = self.slot.lock().unwrap().take();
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

    /// Loose pieces of glass over a blur; with `boxed` 1 the box `p` like in `frame`.
    #[allow(dead_code)]
    pub fn frame_tiles(&self, p: Shape, glass: f32, boxed: f32, list: &[Tile], sync: bool, draw: impl FnOnce(&Ink, f32)) -> Result<()> {
        let Some(ink) = &self.ink else { return Ok(()) };
        let light = self.light.x * glass;
        let mut t = Tiles { accent: accent(), boxed, count: list.len().min(32) as f32, ..Default::default() };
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
