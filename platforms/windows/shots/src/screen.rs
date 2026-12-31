//! What is on the screen at one moment: its picture, the monitors and the windows.
use crate::{
    paint::Picture,
    pick::{Area, At},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        Storage::Xps::*,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

pub fn area(r: RECT) -> Area {
    Area([r.left, r.top, r.right, r.bottom])
}
pub fn rect(a: Area) -> RECT {
    RECT { left: a.0[0], top: a.0[1], right: a.0[2], bottom: a.0[3] }
}

/// A bitmap whose pixels can be reached directly.
pub struct Sheet {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    pub w: i32,
    pub h: i32,
}
impl Sheet {
    pub fn new(w: i32, h: i32) -> Result<Sheet> {
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0);
            ReleaseDC(None, screen);
            let bmp = bmp.inspect_err(|_| {
                let _ = DeleteDC(dc);
            })?;
            Ok(Sheet { dc, bmp, old: SelectObject(dc, bmp.into()), bits: bits as _, w, h })
        }
    }
    pub fn px(&mut self) -> &mut [u8] {
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize)
        }
    }
}
impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Everything on all monitors, as it is now.
pub fn freeze() -> Result<Picture> {
    unsafe {
        let [x, y, w, h] = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|m| GetSystemMetrics(m));
        let mut s = Sheet::new(w, h)?;
        let screen = GetDC(None);
        let r = BitBlt(s.dc, 0, 0, w, h, Some(screen), x, y, SRCCOPY | CAPTUREBLT);
        ReleaseDC(None, screen);
        r?;
        Ok(Picture { at: (x, y), w, h, px: s.px().to_vec() })
    }
}

pub fn pointer() -> At {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

/// Monitors with their pixels in a dip.
pub fn monitors() -> Vec<(Area, f32)> {
    extern "system" fn each(m: HMONITOR, _: HDC, r: *mut RECT, l: LPARAM) -> BOOL {
        unsafe {
            let (mut dx, mut dy) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            (*(l.0 as *mut Vec<(Area, f32)>)).push((area(*r), dx as f32 / 96.0));
        }
        true.into()
    }
    let mut v: Vec<(Area, f32)> = vec![];
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut v as *mut _ as isize)) };
    v
}

pub struct Window {
    pub h: isize,
    pub area: Area,
    /// Of its corners, in pixels.
    pub round: f32,
    /// Something lies over it.
    pub covered: bool,
}

/// Windows with a frame of their own, the top one first.
pub fn windows() -> Vec<Window> {
    extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HWND>)).push(h) };
        true.into()
    }
    let mut all: Vec<HWND> = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize)) };
    let eleven = windows_version::OsVersion::current().build >= 22000;
    let mut above: Vec<Area> = vec![];
    let mut out = vec![];
    for h in all {
        unsafe {
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
            // What lets clicks through is glass or an ornament, such as our own corners.
            let clear = GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0;
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || cloaked != 0 || clear {
                continue;
            }
            let a = area(crate::block::frame(h));
            if a.empty() {
                continue;
            }
            if crate::apps::is_app(h) && a.w() > 40 && a.h() > 30 {
                let covered = above.iter().any(|o| !o.cut(a).empty());
                let square = IsZoomed(h).as_bool() || !eleven || {
                    let mut p = 0i32;
                    let _ = DwmGetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &mut p as *mut _ as _, 4);
                    p == DWMWCP_DONOTROUND.0
                };
                out.push(Window { h: h.0 as isize, area: a, round: if square { 0.0 } else { 8.0 * GetDpiForWindow(h) as f32 / 96.0 }, covered });
            }
            above.push(a);
        }
    }
    out
}

/// A window by itself, also the part another one covers. Asks the window to draw itself, which
/// games with an anticheat are never asked.
pub fn alone(h: isize) -> Option<Picture> {
    let h = HWND(h as _);
    unsafe {
        // A locked one would show what is behind its lock.
        if crate::peek::locked(h.0 as isize) || crate::peek::hands_off(&crate::apps::program(h.0 as isize)) || IsHungAppWindow(h).as_bool() {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(h, &mut r).ok()?;
        let f = area(crate::block::frame(h));
        let mut s = Sheet::new(r.right - r.left, r.bottom - r.top).ok()?;
        if !PrintWindow(h, s.dc, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool() {
            return None;
        }
        let p = Picture { at: (r.left, r.top), w: s.w, h: s.h, px: s.px().to_vec() }.crop(f);
        // Programs that cannot do it leave it black.
        p.px.chunks_exact(4).any(|c| c[..3].iter().any(|v| *v > 8)).then_some(p)
    }
}
