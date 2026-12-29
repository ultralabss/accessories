//! Keeps windows out of the bar's strip while they are dragged. Under the dock they may go, but
//! their title stays above it, or nobody could pull them out again.
//!
//! Nothing is injected into other programs: while a window is being moved, the pointer itself
//! is held where the window would touch the reserved strip.
use crate::config::Edge;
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
thread_local! {
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
    /// Windows we have moved: where they were and where we put them.
    static MOVED: RefCell<Vec<(isize, RECT, RECT)>> = const { RefCell::new(vec![]) };
}

fn near(a: RECT, b: RECT) -> bool {
    [(a.left, b.left), (a.top, b.top), (a.right, b.right), (a.bottom, b.bottom)].iter().all(|(a, b)| (a - b).abs() <= 2)
}
/// Remembers a move. One that goes on from an earlier one keeps the first place.
fn note(list: &mut Vec<(isize, RECT, RECT)>, h: isize, from: RECT, to: RECT) {
    match list.iter_mut().find(|m| m.0 == h) {
        Some(m) if near(m.2, from) => m.2 = to,
        Some(m) => *m = (h, from, to),
        None => list.push((h, from, to)),
    }
}
fn place(h: HWND, from: RECT, to: RECT) {
    let _ = unsafe { SetWindowPos(h, None, to.left, to.top, to.right - to.left, to.bottom - to.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
    MOVED.with_borrow_mut(|m| note(m, h.0 as isize, from, to));
}
/// When we go: windows nobody has touched since return to where they were before us.
pub fn give_back() {
    for (h, from, to) in MOVED.take() {
        let (h, mut r) = (HWND(h as _), RECT::default());
        unsafe {
            if GetWindowRect(h, &mut r).is_ok() && near(r, to) && !IsZoomed(h).as_bool() && !IsIconic(h).as_bool() {
                let _ = SetWindowPos(h, None, from.left, from.top, from.right - from.left, from.bottom - from.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            }
        }
    }
}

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
    let sized = resizing(win, p);
    let above = if sized { 0 } else { p.y - win.top };
    let top = if free.top > screen.top { free.top + above } else { screen.top };
    // One that is already lower stays where it is.
    (top, if sized { screen.bottom - 1 } else { (free.bottom - 1).max(p.y).min(screen.bottom - 1) })
}

/// How far a window has to move to be out of the upper strip.
fn pushed(win: RECT, free: RECT) -> i32 {
    (free.top - win.top).max(0)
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

/// Where a window goes that a dock at `edge` would cover: narrower or lower beside the dock, or
/// moved when it cannot be resized or too little would be left.
fn beside(w: RECT, strip: RECT, edge: Edge, free: RECT, sizable: bool) -> RECT {
    const LEAST: (i32, i32) = (420, 260);
    let (tall, wide) = (w.bottom - w.top, w.right - w.left);
    match edge {
        Edge::Bottom => {
            let up = if sizable && strip.top - w.top >= LEAST.1.min(tall) { w.top } else { (strip.top - tall).max(free.top) };
            RECT { top: up, bottom: if sizable { strip.top } else { up + tall }, ..w }
        }
        Edge::Left => {
            let right = if sizable && w.right - strip.right >= LEAST.0.min(wide) { w.right } else { (strip.right + wide).min(free.right.max(w.right)) };
            RECT { left: strip.right, right: if sizable { right } else { strip.right + wide }, ..w }
        }
        Edge::Right => {
            let left = if sizable && strip.left - w.left >= LEAST.0.min(wide) { w.left } else { (strip.left - wide).max(free.left.min(w.left)) };
            RECT { left: if sizable { left } else { strip.left - wide }, right: strip.left, ..w }
        }
    }
}
/// Moves or resizes a window the dock's strip would cover. Maximized ones follow by themselves.
pub fn make_room(h: HWND, strip: RECT, edge: Edge, free: RECT, screen: RECT) {
    unsafe {
        if !IsWindowVisible(h).as_bool() || IsZoomed(h).as_bool() || IsIconic(h).as_bool() || !crate::apps::is_app(h) {
            return;
        }
        let (win, mut r, mut both) = (frame(h), RECT::default(), RECT::default());
        if win == screen || !IntersectRect(&mut both, &win, &strip).as_bool() || GetWindowRect(h, &mut r).is_err() {
            return;
        }
        let to = beside(win, strip, edge, free, GetWindowLongW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0);
        // The invisible borders stay as wide as they are.
        place(h, r, RECT { left: to.left + r.left - win.left, top: to.top + r.top - win.top, right: to.right + r.right - win.right, bottom: to.bottom + r.bottom - win.bottom });
    }
}

/// Moves a window that lies in a strip out of it.
pub fn push_out(h: HWND, free: RECT, screen: RECT) {
    unsafe {
        if !IsWindowVisible(h).as_bool() || IsZoomed(h).as_bool() || IsIconic(h).as_bool() || !crate::apps::is_app(h) {
            return;
        }
        let win = frame(h);
        let whole = win.left <= screen.left && win.top <= screen.top && win.right >= screen.right && win.bottom >= screen.bottom;
        let inside = win.right > screen.left && win.left < screen.right && win.bottom > screen.top && win.top < screen.bottom;
        let dy = pushed(win, free);
        if whole || !inside || dy == 0 {
            return;
        }
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);
        place(h, r, RECT { top: r.top + dy, bottom: r.bottom + dy, ..r });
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
        assert_eq!(limits(r(100, 200, 900, 700), POINT { x: 400, y: 212 }, FREE, SCREEN), (56, 999));
        assert_eq!(limits(r(100, 200, 900, 700), POINT { x: 400, y: 697 }, FREE, SCREEN), (44, 1079));
        // Its title lies beside the dock already.
        assert_eq!(limits(r(0, 1010, 900, 1500), POINT { x: 400, y: 1025 }, FREE, SCREEN).1, 1025);
        // No strips, no limits.
        assert_eq!(limits(r(100, 200, 900, 700), POINT { x: 400, y: 212 }, SCREEN, SCREEN), (0, 1079));
    }

    #[test]
    fn remembers_the_first_place() {
        let (a, b, c, d) = (r(0, 0, 9, 9), r(80, 0, 90, 9), r(0, 0, 9, 5), r(50, 50, 99, 99));
        let mut l = vec![];
        note(&mut l, 1, a, b);
        note(&mut l, 1, b, c);
        assert_eq!(l, [(1, a, c)]);
        // Moved by the user in between.
        note(&mut l, 1, d, b);
        assert_eq!(l, [(1, d, b)]);
    }

    #[test]
    fn makes_room_for_the_dock() {
        let bottom = RECT { top: 1000, ..SCREEN };
        let left = RECT { right: 80, ..SCREEN };
        let right = RECT { left: 1840, ..SCREEN };
        let go = |w, s, e, sizable| beside(w, s, e, FREE, sizable);
        assert_eq!(go(r(100, 300, 900, 1070), bottom, Edge::Bottom, true), r(100, 300, 900, 1000));
        assert_eq!(go(r(0, 44, 960, 1000), left, Edge::Left, true), r(80, 44, 960, 1000));
        assert_eq!(go(r(960, 44, 1920, 1000), right, Edge::Right, true), r(960, 44, 1840, 1000));
        // Almost nothing would be left, or its size is fixed.
        assert_eq!(go(r(100, 900, 900, 1500), bottom, Edge::Bottom, true), r(100, 400, 900, 1000));
        assert_eq!(go(r(1700, 100, 2500, 700), right, Edge::Right, true), r(1040, 100, 1840, 700));
        assert_eq!(go(r(0, 100, 500, 400), left, Edge::Left, false), r(80, 100, 580, 400));
    }

    #[test]
    fn pushes_out_of_the_strips() {
        assert_eq!(pushed(r(0, 10, 500, 400), FREE), 34);
        assert_eq!(pushed(r(0, 700, 500, 1050), FREE), 0);
    }
}
