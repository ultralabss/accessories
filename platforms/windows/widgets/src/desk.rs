//! Our place on the desktop. A widget is a child of the window of Explorer that holds the icons, just
//! above them. So it can never come before a program, and it is there whenever the desktop is.
//!
//! Explorer keeps the icons in `Progman`, and moves them to a `WorkerW` for programs with moving
//! wallpapers. When it ends, its children end with it; `app.rs` makes them anew.
//!
//! Windows lets a child and its parent share their input, so our thread must never wait for long:
//! the desktop would wait with it.
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use windows::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::ScreenToClient,
        UI::WindowsAndMessaging::*,
    },
};

fn icons(h: HWND) -> Option<HWND> {
    unsafe { FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None) }.ok()
}
/// A host that did not take us in, so that it is not asked again and again.
static REFUSED: AtomicIsize = AtomicIsize::new(0);
/// The window that holds the icons now.
pub fn host() -> Option<HWND> {
    find().filter(|h| h.0 as isize != REFUSED.load(Relaxed))
}
fn find() -> Option<HWND> {
    let shell = Some(unsafe { GetShellWindow() }).filter(|h| !h.is_invalid())?;
    if icons(shell).is_some() {
        return Some(shell);
    }
    let mut last = None;
    while let Ok(h) = unsafe { FindWindowExW(None, last, w!("WorkerW"), None) } {
        if icons(h).is_some() {
            return Some(h);
        }
        last = Some(h);
    }
    None
}
/// Puts one of our windows there, at the same place of the screen. False when Windows refuses.
pub fn sit(h: HWND, host: HWND) -> bool {
    unsafe {
        if !IsWindow(Some(h)).as_bool() {
            return false;
        }
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);
        let style = GetWindowLongW(h, GWL_STYLE) as u32;
        SetWindowLongW(h, GWL_STYLE, (style & !WS_POPUP.0 | WS_CHILD.0) as i32);
        if let Err(e) = SetParent(h, Some(host)) {
            crate::app::log(&format!("the desktop refuses a widget: {:?}", e.code()));
            SetWindowLongW(h, GWL_STYLE, style as i32);
            if IsWindow(Some(host)).as_bool() {
                REFUSED.store(host.0 as isize, Relaxed);
            }
            return false;
        }
        let mut p = POINT { x: r.left, y: r.top };
        let _ = ScreenToClient(host, &mut p);
        let _ = SetWindowPos(h, Some(HWND_TOP), p.x, p.y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
    true
}
/// Should the icons have come before some of `ours`, those go on top again.
pub fn above_icons(host: HWND, ours: &[HWND]) {
    let Some(icons) = icons(host) else { return };
    let mut above = vec![];
    let mut h = unsafe { GetTopWindow(Some(host)) }.ok();
    while let Some(x) = h.filter(|x| *x != icons) {
        above.push(x);
        h = unsafe { GetWindow(x, GW_HWNDNEXT) }.ok();
    }
    for h in ours.iter().filter(|h| !above.contains(h)) {
        let _ = unsafe { SetWindowPos(*h, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }
}
