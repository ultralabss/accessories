//! Liquid glass for windows of Windows itself, such as File Explorer and Settings.
//!
//! They cannot be given another background from outside. Instead the whole window becomes a little
//! transparent, a window of ours directly under it shows the blurred desktop, and one above it
//! draws the light on the edge of the glass.
use crate::{keep, layer::Layer, paint, probe};
use std::time::Instant;
use windows::{
    core::*,
    Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::LibraryLoader::*, UI::{Controls::MARGINS, WindowsAndMessaging::*}},
};

pub const CLASS: PCWSTR = w!("UltraFrameGlass");
/// How much of the window itself stays; text has to be easy to read.
const SOLID: f32 = 0.84;
const FADE: f32 = 0.14;

pub struct Glass {
    target: HWND,
    under: HWND,
    /// Top, bottom, left, right.
    rim: Vec<Layer>,
    drawn: RECT,
    level: f32,
    on: bool,
    at: Instant,
}

pub extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            // Windows blurs only behind active windows, and this one never is.
            WM_NCACTIVATE => DefWindowProcW(h, m, WPARAM(1), LPARAM(-1)),
            WM_NCCALCSIZE if w.0 != 0 => LRESULT(0),
            WM_ERASEBKGND => {
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                // Black without coverage lets the blur through.
                FillRect(HDC(w.0 as _), &r, HBRUSH(GetStockObject(BLACK_BRUSH).0));
                LRESULT(1)
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

/// Windows' own programs. Others may show pictures or video, where this would hurt.
pub fn wanted(h: HWND) -> bool {
    let name = match probe::class(h).as_str() {
        "CabinetWClass" => return true,
        // The frame belongs to one program for all, the content to the real one.
        "ApplicationFrameWindow" => unsafe { FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None) }.map(probe::program).unwrap_or_default(),
        _ => probe::program(h),
    };
    matches!(name.to_lowercase().as_str(), "systemsettings.exe" | "notepad.exe" | "calculatorapp.exe" | "time.exe")
}

pub fn layered(h: HWND) -> bool {
    unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 != 0 }
}

fn repaint(h: HWND) {
    let _ = unsafe { RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN) };
}

/// Makes a window solid again and takes the style back.
pub fn undo(h: HWND) {
    unsafe {
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
        let ex = GetWindowLongW(h, GWL_EXSTYLE);
        SetWindowLongW(h, GWL_EXSTYLE, ex & !(WS_EX_LAYERED.0 as i32));
    }
    repaint(h);
}

impl Glass {
    /// The window has to be noted in `keep` before.
    pub fn new(target: HWND, dark: bool) -> Result<Glass> {
        unsafe {
            let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let under = CreateWindowExW(ex, CLASS, None, WS_POPUP | WS_THICKFRAME | WS_CAPTION | WS_DISABLED, 0, 0, 1, 1, None, None, Some(GetModuleHandleW(None)?.into()), None)?;
            let g = Glass { target, under, rim: vec![], drawn: RECT::default(), level: 0.0, on: false, at: Instant::now() };
            keep::transitions(under, false);
            let set = |a: DWMWINDOWATTRIBUTE, v: u32| DwmSetWindowAttribute(under, a, &v as *const _ as _, 4);
            DwmExtendFrameIntoClientArea(under, &MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 })?;
            set(DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW.0 as u32)?;
            let _ = set(DWMWA_USE_IMMERSIVE_DARK_MODE, dark as u32);
            let _ = set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
            SetWindowLongW(target, GWL_EXSTYLE, GetWindowLongW(target, GWL_EXSTYLE) | WS_EX_LAYERED.0 as i32);
            SetLayeredWindowAttributes(target, COLORREF(0), 255, LWA_ALPHA)?;
            // Its picture starts empty with the new style.
            repaint(target);
            Ok(g)
        }
    }

    /// Turned off while the window moves: what lies under it would trail behind.
    pub fn turn(&mut self, on: bool) {
        if on != self.on {
            (self.on, self.at) = (on, Instant::now());
            if !on {
                self.level = 0.0;
                let _ = unsafe { SetLayeredWindowAttributes(self.target, COLORREF(0), 255, LWA_ALPHA) };
                let _ = unsafe { ShowWindow(self.under, SW_HIDE) };
                self.rim.iter_mut().for_each(|l| l.show(false));
            }
        }
    }
    pub fn fading(&self) -> bool {
        self.on && self.level < 1.0
    }

    /// Brings everything to the window's place. `square` for windows with corners of ours.
    pub fn follow(&mut self, r: RECT, s: f32, square: bool) -> Result<()> {
        if !self.on {
            return Ok(());
        }
        unsafe {
            if GetWindow(self.target, GW_HWNDNEXT).ok() != Some(self.under) || self.drawn != r || !IsWindowVisible(self.under).as_bool() {
                let round = if square { DWMWCP_DONOTROUND } else { DWMWCP_ROUND };
                let _ = DwmSetWindowAttribute(self.under, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
                SetWindowPos(self.under, Some(self.target), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
            }
        }
        self.level = (self.at.elapsed().as_secs_f32() / FADE).min(1.0);
        let k = 1.0 - (1.0 - SOLID) * self.level;
        unsafe { SetLayeredWindowAttributes(self.target, COLORREF(0), (k * 255.0).round() as u8, LWA_ALPHA)? };
        if self.drawn != r || self.rim.is_empty() {
            while self.rim.len() < 4 {
                self.rim.push(Layer::new(false)?);
            }
            let (w, h, t) = (r.right - r.left, r.bottom - r.top, (12.0 * s).ceil() as i32);
            let radius = if square { 12.0 } else { 8.0 } * s;
            for (l, (x, y, a, b)) in self.rim.iter_mut().zip([(0, 0, w, t), (0, h - t, w, t), (0, t, t, h - 2 * t), (w - t, t, t, h - 2 * t)]) {
                l.draw(r.left + x, r.top + y, paint::rim((x, y, a, b), (w, h), radius, s), 255);
            }
            self.drawn = r;
        }
        self.rim.iter_mut().for_each(|l| l.show(true));
        Ok(())
    }
    pub fn layers(&self) -> impl Iterator<Item = &Layer> {
        self.rim.iter()
    }
}
impl Drop for Glass {
    fn drop(&mut self) {
        undo(self.target);
        let _ = unsafe { DestroyWindow(self.under) };
    }
}
