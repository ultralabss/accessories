//! A window that shows a picture with transparency, and a glass panel made of such a window.
use crate::{
    draw::{Ink, WHITE},
    gfx::*,
    paint::brightness,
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
fn screen(r: RECT) -> Option<Vec<u8>> {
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
/// is taken from the screen again and again.
pub struct Pane {
    pub hwnd: HWND,
    pub area: RECT,
    pub s: f32,
    pub ink: Ink,
    pub light: f32,
    glass: bool,
}
impl Pane {
    pub fn new(hwnd: HWND, area: RECT, s: f32, glass: bool) -> Result<Pane> {
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        let mut ink = Ink::new(Gfx::new(Target::Offscreen, w as u32, h as u32)?, s);
        let mut light = 0.0;
        if let Some(px) = screen(area).filter(|_| glass) {
            light = brightness(&px, w as usize, w as usize, h as usize, 0.0);
            ink.g.set_background(&px);
        }
        Ok(Pane { hwnd, area, s, ink, light, glass })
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
