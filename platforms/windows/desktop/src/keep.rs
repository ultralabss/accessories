//! The layout Windows had before we started, and its way back, also after a crash.
//!
//! It lies in `desktop.windows.txt` as long as ours is in use. A second small process waits for this one
//! to end and puts it back if the file still exists.
use crate::{layout::{Point, Snapshot}, menu, view::{self, View}};
use std::{path::PathBuf, time::{Duration, Instant}};
use windows::{
    core::*,
    Win32::{Foundation::*, System::{Com::*, Threading::*}, UI::WindowsAndMessaging::*},
};

fn marker() -> PathBuf {
    crate::data_dir().join("desktop.windows.txt")
}
/// One for each resolution, so a game or another monitor that changes it does not cost the layout.
fn ours((w, h): Point) -> PathBuf {
    crate::data_dir().join(format!("desktop.ours.{w}x{h}.txt"))
}
pub fn load_ours(screen: Point) -> Option<Snapshot> {
    Snapshot::parse(&std::fs::read_to_string(ours(screen)).ok()?).filter(|s| s.screen == screen)
}
pub fn save_ours(s: &Snapshot) {
    if let Err(e) = crate::config::write(&ours(s.screen), &s.text()) {
        crate::log(&format!("our layout: {e}"));
    }
}

/// Notes the layout of Windows unless that has been done. `false`: it could not be kept, so nothing may be moved.
pub fn remember(v: &View) -> bool {
    if marker().exists() {
        return true;
    }
    let done = v.snapshot().map_err(|e| e.to_string()).and_then(|s| {
        crate::log(&format!("Windows' layout kept: {} icons, switches {}", s.at.len(), s.flags));
        crate::config::write(&marker(), &s.text()).map_err(|e| e.to_string())
    });
    done.map_err(|e| crate::log(&format!("layout not kept, icons stay: {e}"))).is_ok()
}

/// The bar gives its strip back when it ends, and Windows may move icons then.
fn wait_for_bar() {
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end && unsafe { FindWindowW(w!("UltraBarInput"), None) }.is_ok() {
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(300));
}

/// Puts back what Windows had. The note stays when that fails, for the next try.
pub fn restore() -> bool {
    let Ok(s) = std::fs::read_to_string(marker()) else { return true };
    let Some(kept) = Snapshot::parse(&s) else {
        crate::log("the note is damaged");
        let _ = std::fs::rename(marker(), marker().with_extension("damaged.txt"));
        return true;
    };
    let back = || -> Result<usize> {
        let v = View::open()?;
        let now = v.snapshot()?;
        // At another resolution the old positions mean nothing; Windows arranges them itself.
        let to = if now.screen == kept.screen { v.grid(None)?.back(&kept.at, &now.at) } else { now.at };
        v.place(&to, kept.flags)
    };
    // Explorer may be restarting right now.
    for _ in 0..10 {
        match back() {
            Ok(n) => {
                crate::log(&format!("Windows' layout is back, {n} icons moved"));
                let _ = std::fs::remove_file(marker());
                return true;
            }
            Err(e) => crate::log(&format!("not back yet: {e}")),
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    false
}
/// Everything of ours goes: the layout and the menu.
pub fn leave(bar_too: bool) {
    menu::remove();
    if bar_too {
        menu::remove_widgets();
        wait_for_bar();
    }
    restore();
}

pub fn start_guard(prefix: &[&str]) {
    let run = || {
        use std::os::windows::process::CommandExt;
        std::process::Command::new(std::env::current_exe()?).args(prefix).args(["--guard", &std::process::id().to_string()]).creation_flags(CREATE_NO_WINDOW.0).spawn()
    };
    if let Err(e) = run() {
        crate::log(&format!("guard: {e}"));
    }
}
pub fn guard(pid: u32) {
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(p, INFINITE);
            let _ = CloseHandle(p);
        }
        // A new copy that has taken over keeps the note.
        std::thread::sleep(Duration::from_millis(500));
        if FindWindowW(crate::INPUT, None).is_err() && marker().exists() {
            crate::log("ended without cleaning up");
            by_hand();
        }
    }
}
pub fn by_hand() {
    unsafe {
        view::aware();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    leave(true);
}
