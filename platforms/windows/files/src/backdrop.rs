//! What Windows shows through a window of ours: a blur of everything behind it, always in the theme of the page.
use windows::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    UI::{Shell::*, WindowsAndMessaging::*},
};

/// Call on the thread of the window. `dark` is what the page is, `on` whether Windows is to blur.
pub fn backdrop(window: isize, dark: bool, on: bool) {
    let h = HWND(window as _);
    unsafe {
        let _ = SetWindowSubclass(h, Some(proc), 21, dark as usize);
        tint(h, dark);
        let kind = if on { DWMSBT_TRANSIENTWINDOW } else { DWMSBT_NONE };
        let _ = DwmSetWindowAttribute(h, DWMWA_SYSTEMBACKDROP_TYPE, &kind as *const _ as _, 4);
        clear(h);
        SetTimer(Some(h), CLEAR, 300, None);
    }
}
const CLEAR: usize = 0x5c1ea2;
/// The window itself starts out white, which lies between the blur and the page. Black drawn the old way has no opacity,
/// so it lets the blur through. The page is drawn elsewhere and stays, though this goes over its windows too.
unsafe fn clear(h: HWND) {
    unsafe {
        let mut r = RECT::default();
        let _ = GetClientRect(h, &mut r);
        let d = GetDCEx(Some(h), None, DCX_CACHE);
        FillRect(d, &r, HBRUSH(GetStockObject(BLACK_BRUSH).0));
        ReleaseDC(Some(h), d);
    }
}
/// A light backdrop under a dark page is a grey page.
unsafe fn tint(h: HWND, dark: bool) {
    let dark = windows::core::BOOL::from(dark);
    let _ = unsafe { DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4) };
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, dark: usize) -> LRESULT {
    unsafe {
        if m == WM_TIMER && w.0 == CLEAR {
            let _ = KillTimer(Some(h), CLEAR);
            clear(h);
            return LRESULT(0);
        }
        let r = DefSubclassProc(h, m, w, l);
        match m {
            // Without the focus Windows would replace the blur with one flat colour; the frame is told that it still has it.
            WM_NCACTIVATE if w.0 == 0 => {
                DefWindowProcW(h, m, WPARAM(1), LPARAM(-1));
            }
            // The library of the window has just set the theme of Windows.
            WM_SETTINGCHANGE | WM_THEMECHANGED | WM_DWMCOLORIZATIONCOLORCHANGED => tint(h, dark != 0),
            WM_ERASEBKGND => {
                clear(h);
                return LRESULT(1);
            }
            // Now, and again when the windows of the page have followed.
            WM_SIZE | WM_SHOWWINDOW => {
                clear(h);
                SetTimer(Some(h), CLEAR, 300, None);
            }
            WM_NCDESTROY => {
                let _ = RemoveWindowSubclass(h, Some(proc), 21);
            }
            _ => {}
        }
        r
    }
}
