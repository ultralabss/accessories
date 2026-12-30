//! Makes room for our buttons in a program's own row of icons, as programs on a Mac do it themselves.
//!
//! The program is not touched: a live picture of its icons (a DWM thumbnail) lies further right, the
//! place they really are at is painted over, and clicks on the picture are passed on to that place.
use crate::{grow::Stage, layer::Layer, paint::Pic, probe};
use windows::{
    core::*,
    Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::ScreenToClient}, UI::WindowsAndMessaging::*},
};

/// Room around the icons in the picture, in dips.
pub const PAD: f32 = 6.0;

pub struct Moved {
    /// None under Wine, which has no thumbnails.
    stage: Option<Stage>,
    /// Lies on the picture, catches the mouse and marks the icon under it.
    pub top: Layer,
    set: Option<(RECT, i32, bool, u8)>,
    /// Where the picture begins in the program's window.
    from: i32,
    target: HWND,
}

impl Moved {
    pub fn new(target: HWND) -> Result<Moved> {
        let stage = Stage::new(RECT { left: 0, top: 0, right: 1, bottom: 1 }, target);
        #[cfg(not(feature = "poll"))]
        let stage = Some(stage?);
        #[cfg(feature = "poll")]
        let stage = stage.ok();
        if let Some(s) = &stage {
            origin(target, s)?;
        }
        Ok(Moved { stage, top: Layer::new(true)?, set: None, from: 0, target })
    }
    pub fn layers(&self) -> Vec<HWND> {
        [self.stage.as_ref().map(|s| s.hwnd), Some(self.top.hwnd)].into_iter().flatten().filter(|_| self.top.shown).collect()
    }
    /// Shows the part of the window from `from` on at `x`, `y`; `p` lies on top and gives the size.
    #[cfg_attr(not(feature = "poll"), allow(unused_mut))]
    pub fn draw(&mut self, x: i32, y: i32, from: i32, mut p: Pic, alpha: u8) {
        #[cfg(feature = "poll")]
        if self.stage.is_none() {
            if let Some(q) = probe::print(self.target, from + p.w, p.h) {
                for i in 0..p.px.len() as i32 {
                    let (x, y) = (i % p.w, i / p.w);
                    if p.px[i as usize] >> 24 < 8 {
                        p.px[i as usize] = q.px[(y * q.w + x + from) as usize] | 0xff << 24;
                    }
                }
            }
        }
        self.from = from;
        self.top.draw(x, y, p, alpha);
        self.sync();
    }
    /// The picture goes where the layer above it is.
    pub fn sync(&mut self) {
        let Some(s) = &self.stage else { return };
        let to = (self.top.rect, self.from, self.top.shown, self.top.alpha());
        if self.set == Some(to) {
            return;
        }
        let (r, w, h) = (to.0, to.0.right - to.0.left, to.0.bottom - to.0.top);
        unsafe {
            let _ = SetWindowPos(s.hwnd, None, r.left, r.top, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        if let Ok((dx, dy)) = origin(self.target, s) {
            let from = RECT { left: self.from + dx, top: dy, right: self.from + dx + w, bottom: dy + h };
            let _ = s.set(RECT { left: 0, top: 0, right: w, bottom: h }, Some(from), to.3 as f32 / 255.0);
        }
        let _ = unsafe { ShowWindow(s.hwnd, if to.2 { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
        self.set = Some(to);
    }
}

/// Where the visible part of the window begins in its thumbnail, which may or may not have the invisible borders.
fn origin(h: HWND, s: &Stage) -> Result<(i32, i32)> {
    let (mut win, f) = (RECT::default(), probe::frame(h));
    let n = unsafe {
        GetWindowRect(h, &mut win)?;
        DwmQueryThumbnailSourceSize(s.thumb)?
    };
    let fits = |r: RECT| (r.right - r.left - n.cx).abs() <= 2 && (r.bottom - r.top - n.cy).abs() <= 2;
    if fits(f) {
        Ok((0, 0))
    } else if fits(win) {
        Ok((f.left - win.left, f.top - win.top))
    } else {
        crate::log(&format!("picture of another size: {n:?}, window {win:?}, seen {f:?}"));
        Err(E_FAIL.into())
    }
}

/// A click at a point of the screen, for a window that is covered there by us.
pub fn click(h: HWND, at: POINT) {
    unsafe {
        let _ = SetForegroundWindow(h);
        let inside = |w: HWND| {
            let mut p = at;
            let _ = ScreenToClient(w, &mut p);
            p
        };
        // Down to the part of the window that would have got it.
        let mut to = h;
        for _ in 0..12 {
            let c = ChildWindowFromPointEx(to, inside(to), CWP_SKIPINVISIBLE | CWP_SKIPDISABLED);
            if c.is_invalid() || c == to || probe::hit(c, at.x, at.y).ok() == Some(HTTRANSPARENT as u32) {
                break;
            }
            to = c;
        }
        let p = inside(to);
        let l = LPARAM(((p.y as u16 as u32) << 16 | p.x as u16 as u32) as isize);
        // Only once the button is up: otherwise the program would wait for a release that comes to us.
        for (m, w) in [(WM_MOUSEMOVE, 0), (WM_LBUTTONDOWN, 1), (WM_LBUTTONUP, 0)] {
            if let Err(e) = PostMessageW(Some(to), m, WPARAM(w), l) {
                crate::log(&format!("click: {e}"));
            }
        }
    }
}
