//! A window that shows a picture with transparency, and a glass panel made of such a window.
use crate::{
    draw::*,
    gfx::*,
    paint::brightness,
    wall::Picture,
    surface::{consts, Shape},
};
use windows::{
    core::*,
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
};

/// BGRA pixels in memory that GDI can draw with, top row first.
struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    len: usize,
}
impl Dib {
    fn new(w: i32, h: i32) -> Option<Dib> {
        unsafe {
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let dc = CreateCompatibleDC(None);
            let old = SelectObject(dc, bmp.into());
            Some(Dib { dc, bmp, old, bits: bits as _, len: (w * h * 4) as usize })
        }
    }
}
impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bmp.into());
        }
    }
}

/// Moves the window and gives it a new picture (premultiplied BGRA) in one step.
pub fn push(hwnd: HWND, (x, y): (i32, i32), (w, h): (i32, i32), px: &[u8], alpha: f32) {
    let Some(d) = Dib::new(w, h).filter(|d| d.len == px.len()) else { return };
    unsafe {
        std::ptr::copy_nonoverlapping(px.as_ptr(), d.bits, d.len);
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (alpha.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        let _ = UpdateLayeredWindow(hwnd, None, Some(&POINT { x, y }), Some(&SIZE { cx: w, cy: h }), Some(d.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
    }
}
/// What is on the screen right now.
pub fn screen(r: RECT) -> Option<Vec<u8>> {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let d = Dib::new(w, h)?;
    unsafe {
        let dc = GetDC(None);
        let ok = BitBlt(d.dc, 0, 0, w, h, Some(dc), r.left, r.top, SRCCOPY).is_ok();
        ReleaseDC(None, dc);
        let _ = GdiFlush();
        ok.then(|| {
            let mut v = std::slice::from_raw_parts(d.bits, d.len).to_vec();
            v.chunks_exact_mut(4).for_each(|p| p[3] = 255);
            v
        })
    }
}

/// Glass over a picture of what was there when it opened. It is open only for a moment, so nothing
/// is taken from the screen again and again, except once when it is picked up.
pub struct Pane {
    pub hwnd: HWND,
    pub area: RECT,
    pub s: f32,
    pub ink: Ink,
    pub light: f32,
    glass: bool,
    /// What lies behind it, and while it is moved, behind every place it can come to.
    back: Vec<u8>,
    all: Option<Picture>,
}
impl Pane {
    pub fn new(hwnd: HWND, area: RECT, s: f32, glass: bool) -> Result<Pane> {
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        let mut ink = Ink::new(Gfx::new(Target::Offscreen, w as u32, h as u32)?, s);
        let (mut light, mut back) = (0.0, vec![]);
        let n = |i| unsafe { GetSystemMetrics(i) };
        let (l, t) = (n(SM_XVIRTUALSCREEN), n(SM_YVIRTUALSCREEN));
        // Past the edge of the screen there would only be black.
        let out = area.left < l || area.top < t || area.right > l + n(SM_CXVIRTUALSCREEN) || area.bottom > t + n(SM_CYVIRTUALSCREEN);
        let there = || if out { Picture::screen(area, &[]).map(|p| p.cut(area.left, area.top, w, h)) } else { screen(area) };
        if let Some(px) = glass.then(there).flatten() {
            light = brightness(&px, w as usize, w as usize, h as usize, 0.0);
            ink.g.set_background(&px);
            back = px;
        }
        Ok(Pane { hwnd, area, s, ink, light, glass, back, all: None })
    }
    pub fn lift(&mut self) {
        if !self.back.is_empty() {
            self.all = Picture::screen(self.area, &self.back);
        }
    }
    pub fn rest(&mut self) {
        self.all = None;
    }
    /// The picture follows with the next frame.
    pub fn go(&mut self, x: i32, y: i32) {
        let (w, h) = (self.area.right - self.area.left, self.area.bottom - self.area.top);
        self.area = RECT { left: x, top: y, right: x + w, bottom: y + h };
        if let Some(p) = &self.all {
            self.back = p.cut(x, y, w, h);
            self.light = brightness(&self.back, w as usize, w as usize, h as usize, self.light);
            self.ink.g.set_background(&self.back);
        }
    }
    /// The colour of letters on it.
    pub fn text(&self) -> [f32; 3] {
        if self.light > 0.5 { [0.0; 3] } else { WHITE }
    }
    pub fn frame(&self, p: Shape, alpha: f32, draw: impl FnOnce(&Ink)) -> Result<()> {
        self.ink.g.frame(consts(p, self.s, self.glass as u8 as f32, self.light), false, |_| draw(&self.ink))?;
        let px = self.ink.g.read_back()?;
        push(self.hwnd, (self.area.left, self.area.top), (self.ink.g.w as i32, self.ink.g.h as i32), &px, alpha);
        Ok(())
    }
}

/// Shows where a widget will come to lie in the grid.
pub struct Mark {
    pub hwnd: HWND,
    /// Left and top in pixels.
    pub at: [Spring; 2],
    pub show: Spring,
    size: (i32, i32),
    px: Vec<u8>,
}
impl Mark {
    pub fn new(hwnd: HWND) -> Mark {
        Mark { hwnd, at: [Spring::at(0.0); 2], show: Spring::at(0.0), size: (0, 0), px: vec![] }
    }
    pub fn to(&mut self, x: f32, y: f32, (w, h): (f32, f32), s: f32) {
        let size = ((w * s).round() as i32, (h * s).round() as i32);
        let to = [x, y];
        if size != self.size {
            self.size = size;
            self.px = outline(size, crate::paint::ROUND * s, 1.5 * s);
            self.at = to.map(Spring::at);
        }
        self.at.iter_mut().zip(to).for_each(|(a, t)| a.to = t);
        self.show.to = 1.0;
    }
    pub fn step(&mut self, dt: f32, still: bool) -> bool {
        let mut moving = false;
        for v in self.at.iter_mut().chain([&mut self.show]) {
            if still {
                moving |= v.x != v.to;
                *v = Spring::at(v.to);
            }
        }
        for v in &mut self.at {
            moving |= v.step(dt, 420.0, 34.0, 0.2);
        }
        moving |= self.show.step(dt, 300.0, 30.0, 0.004);
        if moving && !self.px.is_empty() {
            push(self.hwnd, (self.at[0].x.round() as i32, self.at[1].x.round() as i32), self.size, &self.px, self.show.x);
        }
        moving
    }
}
impl Drop for Mark {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
/// A light, rounded frame with a dark rim that is seen on any wallpaper.
fn outline((w, h): (i32, i32), r: f32, thick: f32) -> Vec<u8> {
    let (hw, hh) = (w as f32 / 2.0, h as f32 / 2.0);
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let q = ((x as f32 + 0.5 - hw).abs() - hw + r, (y as f32 + 0.5 - hh).abs() - hh + r);
            // Distance from the edge, inwards.
            let d = r - q.0.max(0.0).hypot(q.1.max(0.0)) - q.0.max(q.1).min(0.0);
            let band = |a: f32, b: f32| ((d - a + 0.5).clamp(0.0, 1.0) - (d - b + 0.5).clamp(0.0, 1.0)).max(0.0);
            let (line, rim) = (0.8 * band(thick * 0.7, thick * 1.7), 0.35 * (band(0.0, thick * 0.7) + band(thick * 1.7, thick * 2.4)));
            let fill = 0.12 * (d + 0.5).clamp(0.0, 1.0);
            let white = line + fill * (1.0 - line - rim);
            let c = (white * 255.0) as u8;
            out.extend([c, c, c, ((white + rim) * 255.0).min(255.0) as u8]);
        }
    }
    out
}
