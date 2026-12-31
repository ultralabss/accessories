//! Undoes what was changed on other programs' windows, also after a crash.
//!
//! What we draw belongs to our process and vanishes with it. In the other windows live on the corner
//! preference, a switched off transition and the folder tree's style. Their handles are noted in
//! `frames.restore`; a second small process waits for this one to end and resets them.
use crate::{strip, tree};
use std::{collections::{BTreeMap, BTreeSet}, path::PathBuf, time::Duration};
use windows::{
    core::BOOL,
    Win32::{Foundation::*, Graphics::Dwm::*, System::Threading::*, UI::WindowsAndMessaging::*},
};

fn marker() -> PathBuf {
    crate::data_dir().join("frames.restore")
}

#[derive(Default)]
pub struct Kept {
    windows: BTreeSet<isize>,
    /// Folder trees, and whether they moved sideways by themselves.
    trees: BTreeMap<isize, bool>,
    /// Moved down for a title bar of ours.
    low: BTreeSet<isize>,
}

fn prefer(h: HWND, p: DWM_WINDOW_CORNER_PREFERENCE) -> windows::core::Result<()> {
    unsafe { DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &p as *const _ as _, 4) }
}
thread_local! {
    /// Windows whose own animations stay off as long as we run.
    static STILL: std::cell::RefCell<BTreeSet<isize>> = const { std::cell::RefCell::new(BTreeSet::new()) };
}
pub fn is_still(h: HWND) -> bool {
    STILL.with_borrow(|s| s.contains(&(h.0 as isize)))
}
pub fn transitions(h: HWND, on: bool) -> bool {
    if on && is_still(h) {
        return true;
    }
    let off = BOOL::from(!on);
    unsafe { DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &off as *const _ as _, 4) }.is_ok()
}

fn there(h: &isize) -> bool {
    unsafe { IsWindow(Some(HWND(*h as _))) }.as_bool()
}

impl Kept {
    /// Written before anything is changed. Without it nothing may be changed.
    fn note(&mut self) -> bool {
        self.windows.retain(there);
        self.trees.retain(|h, _| there(h));
        self.low.retain(there);
        let mut s: String = self.windows.iter().map(|h| format!("{h}\n")).collect();
        s.extend(self.trees.iter().map(|(h, a)| format!("{} {h}\n", if *a { "tree-auto" } else { "tree" })));
        s.extend(self.low.iter().map(|h| format!("low {h}\n")));
        std::fs::write(marker(), s).map_err(|e| crate::log(&format!("no note, windows stay as they are: {e}"))).is_ok()
    }
    /// Asks Windows to round windows it would leave square. Without `round` they are only noted, for the animation.
    pub fn add(&mut self, windows: &[HWND], round: bool) {
        let new: Vec<_> = windows.iter().filter(|h| !self.windows.contains(&(h.0 as isize))).collect();
        if new.is_empty() {
            return;
        }
        self.windows.extend(new.iter().map(|h| h.0 as isize));
        if self.note() && round {
            for h in new {
                let _ = prefer(*h, DWMWCP_ROUND);
            }
        }
    }
    pub fn trees(&mut self, new: &[(HWND, bool)]) {
        self.trees.extend(new.iter().map(|(h, a)| (h.0 as isize, *a)));
        if self.note() {
            new.iter().for_each(|(h, a)| tree::sideways(*h, true, *a));
        }
    }
    /// Windows no longer animates this one, because glass over it could not move along.
    pub fn still(&mut self, h: HWND) {
        self.add(&[h], false);
        if self.windows.contains(&(h.0 as isize)) && transitions(h, false) {
            STILL.with_borrow_mut(|s| s.insert(h.0 as isize));
        }
    }
    pub fn low(&mut self, h: HWND) -> bool {
        !self.low.insert(h.0 as isize) || self.note()
    }
    pub fn undo(&mut self) {
        *self = Kept::default();
        STILL.take();
        restore();
    }
}

pub fn restore() {
    let Ok(s) = std::fs::read_to_string(marker()) else { return };
    for l in s.lines() {
        let (kind, h) = l.split_once(' ').unwrap_or(("", l));
        let Some(h) = h.parse::<isize>().ok().filter(there).map(|h| HWND(h as _)) else { continue };
        match kind {
            "tree" | "tree-auto" => tree::sideways(h, false, kind == "tree-auto"),
            "low" => strip::raise(h),
            "" => {
                let _ = prefer(h, DWMWCP_DEFAULT);
                transitions(h, true);
            }
            _ => {}
        }
    }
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

/// Body of the guard process. A hung copy is stopped too, because its pictures would stay in place.
pub fn guard(pid: u32) {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid) else { return restore() };
        let mut hung = 0;
        while WaitForSingleObject(p, 1000) == WAIT_TIMEOUT {
            let mut owner = 0;
            let w = FindWindowW(crate::INPUT, None).unwrap_or_default();
            GetWindowThreadProcessId(w, Some(&mut owner));
            let frozen = owner == pid && SendMessageTimeoutW(w, WM_NULL, WPARAM(0), LPARAM(0), SMTO_BLOCK, 1000, None).0 == 0;
            hung = if frozen { hung + 1 } else { 0 };
            if hung >= 3 {
                crate::log("not responding, stopped by the guard");
                let _ = TerminateProcess(p, 1);
                WaitForSingleObject(p, 3000);
                break;
            }
        }
        let _ = CloseHandle(p);
    }
    // A new copy that has taken over keeps its own note.
    std::thread::sleep(Duration::from_millis(300));
    if unsafe { FindWindowW(crate::INPUT, None) }.is_err() {
        restore();
    }
}
