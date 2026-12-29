//! Lets the folder tree of File Explorer scroll sideways, for long and deeply nested names.
//! It is an ordinary tree view that was only told not to.
use crate::probe;
use windows::{
    core::BOOL,
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
};

const NO_SIDEWAYS: i32 = 0x8000;
/// Explorer moves the tree sideways by itself when the pointer enters; with a scroll bar that fights the user.
const AUTO: usize = 0x20;
const SET_EX: u32 = 0x1100 + 44;
const GET_EX: u32 = 0x1100 + 45;

unsafe extern "system" fn child(h: HWND, l: LPARAM) -> BOOL {
    if probe::class(h) == "SysTreeView32" {
        unsafe { &mut *(l.0 as *mut Vec<HWND>) }.push(h);
    }
    true.into()
}
/// Trees of a window that do not scroll sideways yet, with what has to be put back.
pub fn find(window: HWND) -> Vec<(HWND, bool)> {
    let mut v: Vec<HWND> = vec![];
    let _ = unsafe { EnumChildWindows(Some(window), Some(child), LPARAM(&mut v as *mut _ as _)) };
    v.into_iter().filter(|h| probe::style(*h) as i32 & NO_SIDEWAYS != 0).map(|h| (h, ask(h, GET_EX, 0, 0) & AUTO != 0)).collect()
}
fn ask(h: HWND, m: u32, w: usize, l: isize) -> usize {
    let mut r = 0;
    unsafe { SendMessageTimeoutW(h, m, WPARAM(w), LPARAM(l), SMTO_ABORTIFHUNG, 100, Some(&mut r)) };
    r
}
/// `auto`: whether it moved by itself before.
pub fn sideways(h: HWND, on: bool, auto: bool) {
    unsafe {
        let s = GetWindowLongW(h, GWL_STYLE);
        SetWindowLongW(h, GWL_STYLE, if on { s & !NO_SIDEWAYS } else { s | NO_SIDEWAYS });
        if auto {
            ask(h, SET_EX, AUTO, if on { 0 } else { AUTO as isize });
        }
        let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_ASYNCWINDOWPOS);
    }
    // Makes it count its width again.
    ask(h, WM_SETREDRAW, 1, 0);
}
