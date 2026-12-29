//! Hides the Windows taskbar and makes sure it always comes back, also after a crash.
//!
//! The original state is kept in `taskbar.restore` as long as the taskbar is hidden. A second
//! small process waits for this one to end and puts the taskbar back if that file still exists.
use std::{path::PathBuf, time::Duration};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::Threading::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

fn marker() -> PathBuf {
    crate::data_dir().join("taskbar.restore")
}

/// The taskbar of Windows itself, not the look-alike from `tray.rs`.
pub fn real() -> Option<HWND> {
    let mut prev = None;
    unsafe {
        while let Ok(h) = FindWindowExW(None, prev, w!("Shell_TrayWnd"), None) {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid != GetCurrentProcessId() {
                return Some(h);
            }
            prev = Some(h);
        }
    }
    None
}

fn state(msg: u32, value: u32) -> u32 {
    let mut a = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: real().unwrap_or_default(), lParam: LPARAM(value as _), ..Default::default() };
    unsafe { SHAppBarMessage(msg, &mut a) as u32 }
}

/// Auto-hide gives the reserved space back; hiding the window keeps it from sliding in.
pub fn hide() {
    let Some(h) = real() else { return };
    if !marker().exists() {
        let old = state(ABM_GETSTATE, 0);
        if let Err(e) = std::fs::write(marker(), old.to_string()) {
            // Without the note the original state could be lost, so leave the taskbar alone.
            crate::log(&format!("taskbar stays: {e}"));
            return;
        }
    }
    state(ABM_SETSTATE, ABS_AUTOHIDE);
    let _ = unsafe { ShowWindow(h, SW_HIDE) };
}

/// Explorer shows its taskbar again on some occasions.
pub fn keep_hidden() {
    if let Some(h) = real().filter(|h| unsafe { IsWindowVisible(*h) }.as_bool()) {
        let _ = unsafe { ShowWindow(h, SW_HIDE) };
    }
}

pub fn restore() {
    let Ok(old) = std::fs::read_to_string(marker()) else { return };
    // Explorer may be restarting right now.
    for _ in 0..50 {
        if real().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let Some(h) = real() else { return };
    state(ABM_SETSTATE, old.trim().parse().unwrap_or(0));
    let _ = unsafe { ShowWindow(h, SW_SHOWNOACTIVATE) };
    let _ = std::fs::remove_file(marker());
}

pub fn start_guard(prefix: &[&str]) {
    let run = || {
        use std::os::windows::process::CommandExt;
        let pid = std::process::id().to_string();
        std::process::Command::new(std::env::current_exe()?).args(prefix).args(["--guard", &pid]).creation_flags(CREATE_NO_WINDOW.0).spawn()
    };
    if let Err(e) = run() {
        crate::log(&format!("guard: {e}"));
    }
}

/// Body of the guard process.
fn restore_all() {
    // The pointer may have been held out of the strip.
    let _ = unsafe { ClipCursor(None) };
    crate::snapbar::restore();
    restore();
}
pub fn guard(pid: u32) {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid) else {
            return restore_all();
        };
        let mut hung = 0;
        while WaitForSingleObject(p, 2000) == WAIT_TIMEOUT {
            // A frozen dock is as bad as a crashed one.
            let mut frozen = false;
            if let Ok(h) = FindWindowW(crate::CLASS, None) {
                let mut owner = 0;
                GetWindowThreadProcessId(h, Some(&mut owner));
                frozen = owner == pid && IsHungAppWindow(h).as_bool();
            }
            hung = if frozen { hung + 1 } else { 0 };
            if hung >= 5 {
                crate::log("not responding, stopped by the guard");
                let _ = TerminateProcess(p, 1);
                WaitForSingleObject(p, 3000);
                break;
            }
        }
        let _ = CloseHandle(p);
        restore_all();
    }
}

/// Reserves a strip along a screen edge, so maximized and snapped windows stay out of it.
pub struct Strip {
    hwnd: HWND,
    edge: u32,
    msg: u32,
    rect: Option<RECT>,
}
impl Strip {
    pub fn new(hwnd: HWND, msg: u32) -> Strip {
        Strip { hwnd, edge: 0, msg, rect: None }
    }
    fn send(&self, op: u32, rc: RECT) -> RECT {
        let mut a = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, uCallbackMessage: self.msg, uEdge: self.edge, rc, ..Default::default() };
        unsafe { SHAppBarMessage(op, &mut a) };
        a.rc
    }
    pub fn set(&mut self, want: Option<(u32, RECT)>) {
        let new = want.map(|w| w.1);
        if new == self.rect && want.is_none_or(|w| w.0 == self.edge) {
            return;
        }
        if self.rect.is_none() {
            self.send(ABM_NEW, RECT::default());
        }
        match want {
            Some((edge, rc)) => {
                self.edge = edge;
                self.send(ABM_SETPOS, rc);
            }
            None => {
                self.send(ABM_REMOVE, RECT::default());
            }
        }
        self.rect = new;
    }
    pub fn rect(&self) -> Option<RECT> {
        self.rect
    }
    /// Explorer has restarted and forgotten everything.
    pub fn again(&mut self) {
        if let Some(rc) = self.rect.take() {
            self.set(Some((self.edge, rc)));
        }
    }
}
