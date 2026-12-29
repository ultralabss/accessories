//! The shape of the pointer: a hand over everything that can be clicked. A window answers
//! `WM_SETCURSOR` with `answer`, or Windows would put the arrow back at every movement.
use std::cell::Cell;
use windows::{
    core::PCWSTR,
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
};

thread_local!(static NOW: Cell<PCWSTR> = const { Cell::new(IDC_ARROW) });

/// Call when the pointer has moved over a window of ours or what is under it has changed.
pub fn shape(id: PCWSTR) {
    if NOW.replace(id) != id {
        unsafe { SetCursor(LoadCursorW(None, id).ok()) };
    }
}
pub fn answer() -> LRESULT {
    unsafe { SetCursor(LoadCursorW(None, NOW.get()).ok()) };
    LRESULT(1)
}
