//! Keeps windows out of the bar and the dock while they are dragged.
//!
//! Nothing is injected into other programs: while a window is being moved, the pointer itself
//! is held where the window would touch the reserved strip.
use std::cell::RefCell;
use windows::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

struct Drag {
    hwnd: HWND,
    screen: RECT,
    /// Where the pointer may go, top and bottom.
    limit: (i32, i32),
    /// Moved, not resized.
    moved: bool,
    hook: HWINEVENTHOOK,
}
thread_local!(static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) });

/// The visible part of a window, without its invisible resize borders.
pub fn frame(h: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() || r == RECT::default() {
            let _ = GetWindowRect(h, &mut r);
        }
    }
    r
}

fn resizing(win: RECT, p: POINT) -> bool {
    let near = 9;
    p.x < win.left + near || p.x >= win.right - near || p.y >= win.bottom - near || p.y < win.top + 4
}

/// Pointer limits for a window grabbed at `p`. Only the strips count, so a side without one stays open.
fn limits(win: RECT, p: POINT, free: RECT, screen: RECT) -> (i32, i32) {
    let (above, below) = if resizing(win, p) { (0, 0) } else { (p.y - win.top, win.bottom - p.y) };
    let top = if free.top > screen.top { free.top + above } else { screen.top };
    let bottom = if free.bottom < screen.bottom { free.bottom - below } else { screen.bottom - 1 };
    let bottom = bottom.min(screen.bottom - 1);
    // A window taller than the free space gives way at the bottom.
    (top, if bottom < top { screen.bottom - 1 } else { bottom })
}

/// Where a window has to move to be out of the strips.
fn pushed(win: RECT, free: RECT, screen: RECT, bottom: bool) -> i32 {
    let mut dy = 0;
    if bottom && free.bottom < screen.bottom && win.bottom > free.bottom {
        dy = free.bottom - win.bottom;
    }
    if win.top + dy < free.top {
        dy = free.top - win.top;
    }
    dy
}

fn clip(d: &Drag) {
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        let mut r = RECT { left: x, top: y, right: x + GetSystemMetrics(SM_CXVIRTUALSCREEN), bottom: y + GetSystemMetrics(SM_CYVIRTUALSCREEN) };
        // Other monitors stay free, also those above or below.
        if p.x >= d.screen.left && p.x < d.screen.right && p.y >= d.screen.top && p.y < d.screen.bottom {
            if r.top >= d.screen.top {
                r.top = d.limit.0;
            }
            if r.bottom <= d.screen.bottom {
                r.bottom = d.limit.1 + 1;
            }
        }
        let _ = ClipCursor(Some(&r));
    }
}

extern "system" fn moved(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    DRAG.with_borrow(|d| {
        if let Some(d) = d.as_ref().filter(|d| d.hwnd == h && object == OBJID_WINDOW.0) {
            clip(d);
        }
    });
}

/// A window starts to be moved or resized.
pub fn begin(h: HWND, free: RECT, screen: RECT) {
    end();
    unsafe {
        if MonitorFromWindow(h, MONITOR_DEFAULTTONULL) != MonitorFromPoint(POINT { x: screen.left, y: screen.top }, MONITOR_DEFAULTTONULL) || !dragging() {
            return;
        }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let (mut pid, win) = (0, frame(h));
        let tid = GetWindowThreadProcessId(h, Some(&mut pid));
        // A maximized window shrinks under the pointer when it is pulled down, so only the pointer counts.
        let limit = if IsZoomed(h).as_bool() { (free.top.max(screen.top), screen.bottom - 1) } else { limits(win, p, free, screen) };
        let hook = SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(moved), pid, tid, WINEVENT_OUTOFCONTEXT);
        let d = Drag { hwnd: h, screen, limit, moved: IsZoomed(h).as_bool() || !resizing(win, p), hook };
        clip(&d);
        DRAG.set(Some(d));
    }
}

pub fn dragging() -> bool {
    // Either button, because they may be swapped.
    unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 || GetAsyncKeyState(VK_RBUTTON.0 as i32) < 0 }
}

/// Frees the pointer. Safe to call at any time.
pub fn end() -> Option<HWND> {
    DRAG.take().map(|d| unsafe {
        let _ = UnhookWinEvent(d.hook);
        let _ = ClipCursor(None);
        d.hwnd
    })
}

/// The window that is being moved and the highest place the pointer can reach.
pub fn moving() -> Option<(HWND, i32)> {
    DRAG.with_borrow(|d| d.as_ref().filter(|d| d.moved && dragging()).map(|d| (d.hwnd, d.limit.0)))
}

/// Called often during a drag: the pointer must never stay held after the button is up.
pub fn check() -> bool {
    let on = DRAG.with_borrow(|d| d.is_some());
    if on && !dragging() {
        end();
        return false;
    }
    on
}

/// Whether the window look animates a window into its new place just now.
pub fn animated() -> bool {
    unsafe { FindWindowW(windows::core::w!("UltraFrameStage"), None).is_ok_and(|h| IsWindowVisible(h).as_bool()) }
}

/// Moves a window that lies in a strip out of it.
pub fn push_out(h: HWND, free: RECT, screen: RECT, bottom: bool) {
    unsafe {
        if !IsWindowVisible(h).as_bool() || IsZoomed(h).as_bool() || IsIconic(h).as_bool() || !crate::apps::is_app(h) {
            return;
        }
        let win = frame(h);
        let whole = win.left <= screen.left && win.top <= screen.top && win.right >= screen.right && win.bottom >= screen.bottom;
        let inside = win.right > screen.left && win.left < screen.right && win.bottom > screen.top && win.top < screen.bottom;
        let dy = pushed(win, free, screen, bottom);
        if whole || !inside || dy == 0 {
            return;
        }
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);
        let _ = SetWindowPos(h, None, r.left, r.top + dy, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCREEN: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
    const FREE: RECT = RECT { left: 0, top: 44, right: 1920, bottom: 1000 };
    fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }

    #[test]
    fn pointer_limits() {
        // Held by the title, 12 px under the top of a 500 px high window.
        assert_eq!(limits(r(100, 200, 900, 700), POINT { x: 400, y: 212 }, FREE, SCREEN), (56, 512));
        // Resizing by the bottom edge only keeps the pointer out.
        assert_eq!(limits(r(100, 200, 900, 700), POINT { x: 400, y: 697 }, FREE, SCREEN), (44, 1000));
        // Taller than the free space: the top wins.
        let (a, b) = limits(r(0, 100, 900, 1070), POINT { x: 400, y: 110 }, FREE, SCREEN);
        assert!(a == 54 && b == 1079);
        // No strips, no limits.
        assert_eq!(limits(r(100, 200, 900, 700), POINT { x: 400, y: 212 }, SCREEN, SCREEN), (0, 1079));
    }

    #[test]
    fn pushes_out_of_the_strips() {
        assert_eq!(pushed(r(0, 10, 500, 400), FREE, SCREEN, true), 34);
        assert_eq!(pushed(r(0, 700, 500, 1050), FREE, SCREEN, true), -50);
        assert_eq!(pushed(r(0, 700, 500, 1050), FREE, SCREEN, false), 0);
        assert_eq!(pushed(r(0, 60, 500, 1060), FREE, SCREEN, true), -16);
    }
}
