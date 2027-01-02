//! Hides the Windows taskbar and makes sure it always comes back, also after a crash.
//!
//! The original state is kept in `taskbar.restore` as long as the taskbar is hidden. A second
//! small process waits for this one to end and puts the taskbar back if that file still exists.
use std::{cell::Cell, path::PathBuf, sync::atomic::{AtomicBool, Ordering}, time::Duration};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::Threading::*,
        UI::{Accessibility::*, Shell::*, WindowsAndMessaging::*},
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
    crate::tray::directly(|| unsafe { SHAppBarMessage(msg, &mut a) as u32 })
}

/// Versions 53 and 54 made the taskbar see-through as well. It is not ours to change that much, so
/// this takes it back where one of them has left it.
fn not_clear(h: HWND) {
    const CLEAR: PCWSTR = w!("UltraAccessories.Clear");
    unsafe {
        if GetPropW(h, CLEAR).is_invalid() {
            return;
        }
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
        SetWindowLongPtrW(h, GWL_EXSTYLE, GetWindowLongPtrW(h, GWL_EXSTYLE) & !(WS_EX_LAYERED.0 as isize));
        let _ = RemovePropW(h, CLEAR);
        crate::log("the taskbar was still see-through from an older version");
    }
}

/// Auto-hide gives the reserved space back; hiding the window keeps it from sliding in.
pub fn hide() {
    let Some(h) = real() else { return };
    not_clear(h);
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
        // Explorer may be busy, and this is called all the time.
        let _ = unsafe { ShowWindowAsync(h, SW_HIDE) };
    }
}

/// Whether the taskbar is to stay away, for `guard_hidden`.
pub static AWAY: AtomicBool = AtomicBool::new(false);
thread_local! {
    /// The taskbar whose thread is listened to.
    static BAR: Cell<isize> = const { Cell::new(0) };
}
/// Hides the taskbar the moment Explorer shows it, as it does when Start opens over a program in
/// full screen. On a thread of its own, because the main one is busy with bringing out the dock
/// just then, and the taskbar would be seen until it gets to it. Windows tells from outside (out
/// of context), and only about the one thread of Explorer that owns the taskbar.
pub fn guard_hidden() {
    extern "system" fn shown(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
        if object == OBJID_WINDOW.0 && child == 0 && h.0 as isize == BAR.get() && AWAY.load(Ordering::Relaxed) {
            let _ = unsafe { ShowWindowAsync(h, SW_HIDE) };
        }
    }
    std::thread::spawn(|| unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
        let mut hook = HWINEVENTHOOK::default();
        let mut m = MSG::default();
        loop {
            // Explorer may restart, and then it is another taskbar.
            let now = real().map_or(0, |h| h.0 as isize);
            if now != BAR.get() {
                if !hook.is_invalid() {
                    let _ = UnhookWinEvent(hook);
                }
                BAR.set(now);
                let mut pid = 0;
                let tid = GetWindowThreadProcessId(HWND(now as _), Some(&mut pid));
                hook = if tid == 0 { Default::default() } else { 
                    // Wine knows no hooks for a single thread.
                    [tid, 0].into_iter().map(|t| SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(shown), pid, t, WINEVENT_OUTOFCONTEXT)).find(|k| !k.is_invalid()).unwrap_or_default()
                };
            }
            MsgWaitForMultipleObjects(None, false, 2000, QS_ALLINPUT);
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
    });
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
    not_clear(h);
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
    crate::snapbar::restore(false);
    restore();
}
/// How often the dock may come back by itself, and in what time.
const TRIES: usize = 3;
const WITHIN: u64 = 600;
fn restarts() -> PathBuf {
    crate::data_dir().join("bar.restarts")
}
/// The times of earlier restarts that still count.
fn recent(note: &str, now: u64) -> Vec<u64> {
    note.lines().filter_map(|l| l.parse().ok()).filter(|t| *t <= now && now - t < WITHIN).collect()
}
fn clock() -> u64 {
    std::time::SystemTime::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs())
}
/// Something that goes wrong at every start must not go on forever.
pub fn may_restart() -> bool {
    recent(&std::fs::read_to_string(restarts()).unwrap_or_default(), clock()).len() < TRIES
}
/// Starts the dock again after it crashed or hung. Its log stays as `bar.crash.log`.
fn restart(prefix: &[&str]) {
    let _ = std::fs::copy(crate::data_dir().join("bar.log"), crate::data_dir().join("bar.crash.log"));
    let now = clock();
    let mut list = recent(&std::fs::read_to_string(restarts()).unwrap_or_default(), now);
    if list.len() >= TRIES {
        return crate::log("ended too often, not started again");
    }
    list.push(now);
    // Without the note nobody could count.
    if std::fs::write(restarts(), list.iter().map(|t| format!("{t}\n")).collect::<String>()).is_err() {
        return;
    }
    // Whatever was wrong gets a moment to pass.
    std::thread::sleep(Duration::from_secs(2));
    let r = std::env::current_exe().and_then(|e| std::process::Command::new(e).args(prefix).spawn());
    if let Err(e) = r {
        crate::log(&format!("not started again: {e}"));
    }
}

pub fn guard(pid: u32, prefix: &[&str]) {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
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
        let mut code = 0;
        let _ = GetExitCodeProcess(p, &mut code);
        let _ = CloseHandle(p);
        restore_all();
        // Zero when it was asked to end; at the end of the session everything does.
        if code != 0 && GetSystemMetrics(SM_SHUTTINGDOWN) == 0 {
            restart(prefix);
        }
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
    /// Explorer has to answer, so nobody waits for it here.
    fn send(&self, op: u32, rc: RECT) {
        let (h, msg, edge) = (self.hwnd.0 as isize, self.msg, self.edge);
        crate::aside::run(move || {
            let mut a = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: HWND(h as _), uCallbackMessage: msg, uEdge: edge, rc, ..Default::default() };
            crate::tray::directly(|| unsafe { SHAppBarMessage(op, &mut a) });
        });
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
    /// Explorer still knows the window, but not its place.
    pub fn anew(&mut self) {
        if self.rect.is_some() {
            self.send(ABM_REMOVE, RECT::default());
            self.again();
        }
    }
    /// Explorer has restarted and forgotten everything.
    pub fn again(&mut self) {
        if let Some(rc) = self.rect.take() {
            self.set(Some((self.edge, rc)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_taskbar_left_clear_is_seen_again() {
        unsafe {
            let h = CreateWindowExW(WS_EX_LAYERED, w!("Static"), None, WS_POPUP, 0, 0, 9, 9, None, None, None, None).unwrap();
            let layered = || GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_LAYERED.0 as isize != 0;
            SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA).unwrap();
            // Made see-through by some other tool.
            not_clear(h);
            assert!(layered());
            SetPropW(h, w!("UltraAccessories.Clear"), Some(HANDLE(1 as _))).unwrap();
            not_clear(h);
            assert!(!layered());
            let _ = DestroyWindow(h);
        }
    }

    #[test]
    fn only_late_restarts_count() {
        assert_eq!(recent("100\nnonsense\n900\n1000\n5000\n", 1000), [900, 1000]);
        assert!(recent("", 1000).is_empty());
    }
}
