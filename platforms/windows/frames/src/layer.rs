//! Our small windows on top of other programs' windows.
use crate::paint::{dib, Pic};
use windows::{
    core::*,
    Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::*, UI::WindowsAndMessaging::*},
};

pub const CLASS: PCWSTR = w!("UltraFrame");

pub struct Layer {
    pub hwnd: HWND,
    pub rect: RECT,
    pub shown: bool,
    alpha: u8,
    pic: Option<Pic>,
}

impl Layer {
    /// Without `mouse`, clicks go through to the window under it.
    pub fn new(mouse: bool) -> Result<Layer> {
        let through = if mouse { WINDOW_EX_STYLE(0) } else { WS_EX_TRANSPARENT };
        let hwnd = unsafe { CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | through, CLASS, None, WS_POPUP, 0, 0, 1, 1, None, None, Some(GetModuleHandleW(None)?.into()), None)? };
        Ok(Layer { hwnd, rect: RECT::default(), shown: false, alpha: 0, pic: None })
    }

    pub fn draw(&mut self, x: i32, y: i32, p: Pic, alpha: u8) {
        self.push(x, y, &p, alpha);
        // Kept only as long as it is still fading in.
        self.pic = (alpha < 255).then_some(p);
    }
    fn push(&mut self, x: i32, y: i32, p: &Pic, alpha: u8) {
        unsafe {
            let Some((bmp, bits)) = dib(p.w, p.h) else { return };
            std::ptr::copy_nonoverlapping(p.px.as_ptr(), bits, p.px.len());
            let dc = CreateCompatibleDC(None);
            let old = SelectObject(dc, bmp.into());
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let _ = UpdateLayeredWindow(self.hwnd, None, Some(&POINT { x, y }), Some(&SIZE { cx: p.w, cy: p.h }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            SelectObject(dc, old);
            let _ = DeleteDC(dc);
            let _ = DeleteObject(bmp.into());
        }
        self.rect = RECT { left: x, top: y, right: x + p.w, bottom: y + p.h };
        self.alpha = alpha;
    }
    pub fn fade(&mut self, alpha: u8) {
        if alpha != self.alpha {
            if let Some(p) = self.pic.take() {
                self.draw(self.rect.left, self.rect.top, p, alpha);
            }
        }
    }
    pub fn alpha(&self) -> u8 {
        self.alpha
    }
    /// Like `fade` for a large picture: on the way Windows only makes the one it has stronger.
    pub fn dim(&mut self, alpha: u8) {
        if alpha == 255 {
            self.fade(alpha);
        } else if alpha != self.alpha {
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let _ = unsafe { UpdateLayeredWindow(self.hwnd, None, None, None, None, None, COLORREF(0), Some(&blend), ULW_ALPHA) };
            self.alpha = alpha;
        }
    }
    pub fn place(&mut self, x: i32, y: i32) {
        if (x, y) != (self.rect.left, self.rect.top) {
            let (w, h) = (self.rect.right - self.rect.left, self.rect.bottom - self.rect.top);
            let _ = unsafe { SetWindowPos(self.hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
            self.rect = RECT { left: x, top: y, right: x + w, bottom: y + h };
        }
    }
    pub fn show(&mut self, on: bool) {
        if on != self.shown {
            let _ = unsafe { ShowWindow(self.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
            self.shown = on;
        }
    }
}
impl Drop for Layer {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

pub fn topmost(h: HWND) -> bool {
    unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
}

/// Puts the layers directly above `target`, the last one uppermost. Does nothing when they are there.
pub fn stack(target: HWND, layers: &[HWND]) {
    unsafe {
        let above = |h: HWND| GetWindow(h, GW_HWNDPREV).ok();
        let ok = || {
            let mut h = target;
            layers.iter().all(|l| above(h).inspect(|a| h = *a) == Some(*l))
        };
        if ok() {
            return;
        }
        let mut next = above(target);
        while let Some(n) = next.filter(|n| layers.contains(n)) {
            next = above(n);
        }
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        let top = topmost(target);
        // Behind a window that is always on top there is no ordinary place, so go to the top of the ordinary ones.
        match next.filter(|n| top || !topmost(*n)) {
            Some(n) => {
                for l in layers {
                    let _ = SetWindowPos(*l, Some(n), 0, 0, 0, 0, flags);
                }
            }
            None if top => {
                for l in layers {
                    let _ = SetWindowPos(*l, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
                }
            }
            None => {
                for l in layers {
                    let _ = SetWindowPos(*l, Some(HWND_TOP), 0, 0, 0, 0, flags);
                }
                if !ok() {
                    // Windows does not let a background program to the top; this way round it does.
                    for l in layers {
                        let _ = SetWindowPos(*l, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
                        let _ = SetWindowPos(*l, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
                    }
                }
            }
        }
    }
}
