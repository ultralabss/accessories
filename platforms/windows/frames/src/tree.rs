//! Lets the folder tree of File Explorer scroll sideways, for long and deeply nested names.
//! It is an ordinary tree view that was only told not to. It ignores the wheel while Shift is held, so
//! that is where sideways scrolling goes, as on a Mac.
use crate::probe;
use std::time::Duration;
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::LibraryLoader::*,
        UI::{Input::{KeyboardAndMouse::*, *}, WindowsAndMessaging::*},
    },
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

/// Hears the wheel on a thread of its own, because a fast mouse sends thousands of messages a second.
pub struct Wheel {
    window: isize,
    on: bool,
}

impl Wheel {
    pub fn new() -> Result<Wheel> {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let h = unsafe { CreateWindowExW(Default::default(), w!("Static"), None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, GetModuleHandleW(None).ok().map(|i| i.into()), None) };
            let _ = tx.send(h.as_ref().map(|h| h.0 as isize).unwrap_or(0));
            if h.is_ok() {
                turns();
            }
        });
        match rx.recv() {
            Ok(window) if window != 0 => Ok(Wheel { window, on: false }),
            _ => Err(E_FAIL.into()),
        }
    }
    /// Only while File Explorer is in front.
    pub fn listen(&mut self, on: bool) {
        if on != self.on {
            self.on = on;
            let d = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE }, hwndTarget: if on { HWND(self.window as _) } else { HWND::default() } };
            if let Err(e) = unsafe { RegisterRawInputDevices(&[d], size_of::<RAWINPUTDEVICE>() as u32) } {
                crate::log(&format!("wheel: {e}"));
            }
        }
    }
}

/// How far the wheel was turned.
fn turned(l: LPARAM) -> i32 {
    unsafe {
        let mut r = RAWINPUT::default();
        let mut n = size_of::<RAWINPUT>() as u32;
        if GetRawInputData(HRAWINPUT(l.0 as _), RID_INPUT, Some(&mut r as *mut _ as _), &mut n, size_of::<RAWINPUTHEADER>() as u32) == u32::MAX || r.header.dwType != RIM_TYPEMOUSE.0 {
            return 0;
        }
        let b = r.data.mouse.Anonymous.Anonymous;
        if b.usButtonFlags as u32 & RI_MOUSE_WHEEL != 0 { b.usButtonData as i16 as i32 } else { 0 }
    }
}
/// Position and the last one possible.
fn scrolled(h: HWND) -> Option<(f32, f32)> {
    let mut i = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL, ..Default::default() };
    unsafe { GetScrollInfo(h, SB_HORZ, &mut i) }.ok()?;
    Some((i.nPos as f32, (i.nMax - i.nPage as i32 + 1).max(0) as f32))
}
fn under_mouse() -> Option<HWND> {
    let mut p = POINT::default();
    unsafe {
        GetCursorPos(&mut p).ok()?;
        let h = WindowFromPoint(p);
        (probe::class(h) == "SysTreeView32" && probe::class(GetAncestor(h, GA_ROOT)) == "CabinetWClass").then_some(h)
    }
}

fn turns() {
    // The tree that is moving, where it is and where it goes.
    let mut going: Option<(HWND, f32, f32)> = None;
    let mut told = false;
    let mut m = MSG::default();
    loop {
        unsafe {
            if going.is_none() {
                let _ = WaitMessage();
            } else {
                std::thread::sleep(Duration::from_millis(8));
            }
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_INPUT {
                    let d = turned(m.lParam);
                    if d != 0 && GetAsyncKeyState(VK_SHIFT.0 as i32) < 0 {
                        match under_mouse().map(|h| (h, scrolled(h))) {
                            Some((h, Some((pos, end)))) => {
                                let (at, to) = going.filter(|g| g.0 == h).map_or((pos, pos), |g| (g.1, g.2));
                                going = Some((h, at, (to - d as f32 / 120.0 * 70.0 * probe::scale(h)).clamp(0.0, end)));
                            }
                            // Its place is not known, so by its own steps.
                            Some((h, None)) => (0..8).for_each(|_| {
                                ask(h, WM_HSCROLL, if d < 0 { SB_LINERIGHT } else { SB_LINELEFT }.0 as usize, 0);
                            }),
                            None => {}
                        }
                    }
                }
                DispatchMessageW(&m);
            }
        }
        if let Some((h, at, to)) = &mut going {
            *at += (*to - *at) * 0.28;
            let there = (*to - *at).abs() < 2.5;
            // Its own small steps until it is where it should be by now.
            for _ in 0..30 {
                let Some((pos, _)) = scrolled(*h).filter(|p| (*at - p.0).abs() >= 4.0) else { break };
                ask(*h, WM_HSCROLL, if *at > pos { SB_LINERIGHT } else { SB_LINELEFT }.0 as usize, 0);
                if scrolled(*h).is_none_or(|p| p.0 == pos) {
                    break;
                }
            }
            if there {
                if !std::mem::replace(&mut told, true) {
                    crate::log(&format!("folder tree turned sideways to {to}: {:?}", scrolled(*h)));
                }
                going = None;
            }
        }
    }
}
