//! Our place on the desktop. A widget is a child of Explorer's window for the icons, just above them.
//! So it can never come before a program, and it is there whenever the desktop is.
//!
//! That window is `SHELLDLL_DefView`. Explorer keeps it in `Progman`, and moves it to a `WorkerW` for
//! programs with moving wallpapers. Its parent would not do: since Windows 11 24H2 nothing is drawn there
//! of a layered window. When Explorer ends, its children end with it; `app.rs` makes them anew.
//!
//! Windows lets a child and its parent share their input, so our thread must never wait for long:
//! the desktop would wait with it.
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use windows::{
    core::{w, PCWSTR},
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
};

/// A host that did not take us in, so that it is not asked again and again.
static REFUSED: AtomicIsize = AtomicIsize::new(0);
pub fn refused(host: HWND) {
    REFUSED.store(host.0 as isize, Relaxed);
}
fn child(h: HWND, class: PCWSTR) -> Option<HWND> {
    unsafe { FindWindowExW(Some(h), None, class, None) }.ok()
}
/// The window for the icons.
pub fn host() -> Option<HWND> {
    find().filter(|h| h.0 as isize != REFUSED.load(Relaxed))
}
fn find() -> Option<HWND> {
    let icons = w!("SHELLDLL_DefView");
    let shell = Some(unsafe { GetShellWindow() }).filter(|h| !h.is_invalid())?;
    if let Some(h) = child(shell, icons) {
        return Some(h);
    }
    let mut last = None;
    while let Ok(h) = unsafe { FindWindowExW(None, last, w!("WorkerW"), None) } {
        if let Some(h) = child(h, icons) {
            return Some(h);
        }
        last = Some(h);
    }
    None
}
/// Should the icons have come before some of `ours`, those go on top again.
pub fn above_icons(host: HWND, ours: &[HWND]) {
    let Some(icons) = child(host, w!("SysListView32")) else { return };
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
