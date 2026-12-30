//! Room for a title bar of ours above windows that have menus or tabs where our buttons belong.
use crate::probe;
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

/// Height in dips.
pub const HEIGHT: f32 = 28.0;

/// Where a window has to go so that `low` pixels are free above it. `win` is the window as Windows counts
/// it, `seen` its visible part. `fixed` ones keep their size, `held` ones their lower side.
fn place(win: RECT, seen: RECT, work: RECT, low: i32, held: bool, fixed: bool) -> Option<RECT> {
    let d = work.top + low - seen.top;
    if d <= 0 {
        return None;
    }
    let mut r = RECT { top: win.top + d, ..win };
    if !held {
        // Not pushed out of the screen at the bottom if it was inside.
        let most = if fixed { i32::MAX } else { win.bottom + (work.bottom - seen.bottom).max(0) };
        r.bottom = (win.bottom + d).min(most);
    }
    Some(r)
}
fn go(h: HWND, r: RECT) {
    let _ = unsafe { SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
}
/// Moves the window down if there is not enough room above it; tells whether there was not.
/// `calm`: it has kept its place for a moment. While Windows restores a window, it is already
/// ordinary but still as large as the screen, and moving it then would keep it that large.
pub fn lower(h: HWND, low: i32, calm: bool, mut allowed: impl FnMut() -> bool) -> bool {
    let mut win = RECT::default();
    let zoomed = unsafe {
        let _ = GetWindowRect(h, &mut win);
        IsZoomed(h).as_bool()
    };
    let work = probe::monitor(h).rcWork;
    if !calm && !(zoomed && win.left <= work.left && win.right >= work.right) {
        return false;
    }
    let to = place(win, probe::frame(h), work, low, zoomed || probe::arranged(h), probe::style(h) & WS_THICKFRAME.0 == 0);
    let Some(r) = to else { return false };
    if allowed() {
        go(h, r);
    }
    true
}
/// Gives a maximized window its whole place back. Others are where the user could have put them too.
pub fn raise(h: HWND) {
    unsafe {
        let mut r = RECT::default();
        if IsZoomed(h).as_bool() && GetWindowRect(h, &mut r).is_ok() {
            let w = probe::monitor(h).rcWork;
            go(h, RECT { top: w.top - (w.left - r.left).max(0), ..r });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_room() {
        let r = |a, b, c, d| RECT { left: a, top: b, right: c, bottom: d };
        let work = r(0, 55, 3440, 1380);
        // Maximized, with its borders outside of the screen.
        assert_eq!(place(r(-10, 45, 3450, 1390), work, work, 35, true, false), Some(r(-10, 80, 3450, 1390)));
        // An ordinary one moves, and gets smaller only if it would leave the screen.
        assert_eq!(place(r(90, 60, 1010, 710), r(100, 60, 1000, 700), work, 35, false, false), Some(r(90, 90, 1010, 740)));
        assert_eq!(place(r(90, 60, 1010, 1380), r(100, 60, 1000, 1370), work, 35, false, false), Some(r(90, 90, 1010, 1390)));
        assert_eq!(place(r(90, 60, 1010, 1380), r(100, 60, 1000, 1370), work, 35, false, true), Some(r(90, 90, 1010, 1410)));
        assert_eq!(place(r(90, 100, 1010, 700), r(100, 100, 1000, 690), work, 35, false, false), None);
    }
}
