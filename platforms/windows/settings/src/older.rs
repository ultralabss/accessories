//! After an update, the file manager of the version before may still be open. It runs as a single instance, so every
//! later window would join it and show old code. It is replaced here, but never while it copies, moves or unpacks.
use std::{path::Path, time::{Duration, Instant}};
use windows::{
    core::{BOOL, PWSTR},
    Win32::{
        Foundation::*,
        System::{Diagnostics::ToolHelp::*, Threading::*},
        UI::WindowsAndMessaging::*,
    },
};

pub struct Process(HANDLE);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
impl Process {
    pub fn open(pid: u32) -> Option<Process> {
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, pid) }.ok().map(Process)
    }
    pub fn exe(&self) -> String {
        let (mut b, mut n) = ([0u16; 1024], 1024);
        match unsafe { QueryFullProcessImageNameW(self.0, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n) } {
            Ok(()) => String::from_utf16_lossy(&b[..n as usize]),
            Err(_) => String::new(),
        }
    }
    /// How it was started. `None` if Windows does not tell.
    pub fn command(&self) -> Option<String> {
        #[link(name = "ntdll")]
        extern "system" {
            fn NtQueryInformationProcess(p: HANDLE, what: u32, to: *mut core::ffi::c_void, size: u32, got: *mut u32) -> i32;
        }
        const COMMAND_LINE: u32 = 60;
        // A length in bytes, its room, a pointer to the text, then the text.
        let (mut b, mut got) = (vec![0u64; 8200], 0);
        let r = unsafe { NtQueryInformationProcess(self.0, COMMAND_LINE, b.as_mut_ptr().cast(), (b.len() * 8) as u32, &mut got) };
        let (len, text) = ((b[0] & 0xffff) as usize / 2, b[1] as *const u16);
        let room = b.as_ptr_range();
        let end = text.wrapping_add(len);
        if r < 0 || text.cast::<u64>() < room.start || end.cast::<u64>() > room.end {
            return None;
        }
        Some(String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, len) }))
    }
    /// What it has read and written so far, in bytes, and how often it went to the drive.
    pub fn work(&self) -> Option<(u64, u64)> {
        let mut c = IO_COUNTERS::default();
        unsafe { GetProcessIoCounters(self.0, &mut c) }.ok()?;
        Some((c.ReadTransferCount + c.WriteTransferCount, c.ReadOperationCount + c.WriteOperationCount + c.OtherOperationCount))
    }
    pub fn ended(&self, wait: u32) -> bool {
        unsafe { WaitForSingleObject(self.0, wait) == WAIT_OBJECT_0 }
    }
}

fn name(exe: &str) -> String {
    exe.rsplit('\\').next().unwrap_or_default().to_lowercase()
}
/// Whether `exe` is this program in another folder, thus another version.
fn other(exe: &str, me: &Path) -> bool {
    let me = me.to_string_lossy();
    let me = me.trim_start_matches(r"\\?\");
    let it = name(exe);
    (it == name(me) || it.starts_with("ultraaccessories") && it.ends_with(".exe")) && !exe.eq_ignore_ascii_case(me)
}
/// Whether a command line starts one of these parts.
pub fn runs(command: &str, parts: &[&str]) -> bool {
    let c = command.trim_start();
    let rest = match c.strip_prefix('"') {
        Some(r) => r.split_once('"').map_or("", |x| x.1),
        None => c.split_once(' ').map_or("", |x| x.1),
    };
    rest.split_whitespace().next().is_some_and(|a| parts.contains(&a.trim_matches('"')))
}
fn files(command: &str) -> bool {
    runs(command, &["--files"])
}
/// Between two looks two seconds apart: a copy moves far more than a window at rest, many small files touch the drive often.
fn calm(a: (u64, u64), b: (u64, u64)) -> bool {
    b.0.saturating_sub(a.0) < 256 << 10 && b.1.saturating_sub(a.1) < 200
}

unsafe extern "system" fn each(h: HWND, to: LPARAM) -> BOOL {
    unsafe {
        let mut class = [0; 64];
        let n = GetClassNameW(h, &mut class) as usize;
        if String::from_utf16_lossy(&class[..n]) == "Tauri Window" {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            (*(to.0 as *mut Vec<(isize, u32)>)).push((h.0 as isize, pid));
        }
    }
    true.into()
}
fn windows() -> Vec<(isize, u32)> {
    let mut v = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize)) };
    v
}
/// Every process: its number, that of the one that started it, and the name of its file. Empty if Windows does not tell.
pub fn all() -> Vec<(u32, u32, String)> {
    let mut v = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map(Process) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s.0, &mut e).is_ok();
        while more {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            v.push((e.th32ProcessID, e.th32ParentProcessID, String::from_utf16_lossy(&e.szExeFile[..n])));
            more = Process32NextW(s.0, &mut e).is_ok();
        }
    }
    v
}
/// Whether a process of ours works for `pid`: archives are packed and unpacked by one of their own.
fn helped(pid: u32) -> bool {
    let all = all();
    // Without an answer nothing is closed.
    all.is_empty() || all.iter().any(|(_, by, name)| *by == pid && name.to_lowercase().starts_with("ultraaccessories"))
}

/// Closes the file manager of another version once it does nothing, and calls `open` for one of this version.
pub fn replace(open: impl Fn()) {
    let Ok(me) = std::env::current_exe() else { return };
    let mut pids: Vec<u32> = windows().into_iter().map(|w| w.1).collect();
    pids.sort();
    pids.dedup();
    let old = pids.into_iter().find_map(|pid| Process::open(pid).filter(|p| other(&p.exe(), &me) && p.command().is_some_and(|c| files(&c))).map(|p| (pid, p)));
    let Some((pid, p)) = old else { return };
    let until = Instant::now() + Duration::from_secs(1800);
    loop {
        let Some(before) = p.work() else { return };
        if p.ended(2000) {
            return;
        }
        let Some(now) = p.work() else { return };
        if calm(before, now) && !helped(pid) {
            break;
        }
        if Instant::now() > until {
            return;
        }
    }
    for (h, _) in windows().into_iter().filter(|w| w.1 == pid) {
        let _ = unsafe { PostMessageW(Some(HWND(h as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
    // Before it has ended, a new window would still join it.
    if p.ended(8000) {
        open();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_file_manager() {
        let me = Path::new(r"\\?\C:\A\v51\UltraAccessories.exe");
        assert!(other(r"C:\A\v50\UltraAccessories.exe", me) && other(r"C:\A\v50\ultraaccessories (1).exe", me));
        assert!(!other(r"c:\a\V51\ultraaccessories.exe", me) && !other(r"C:\A\v50\notepad.exe", me) && !other("", me));
        assert!(files(r#""C:\A b\UltraAccessories.exe" --files home"#) && files(r"C:\A\U.exe --files"));
        assert!(!files(r#""C:\A\U.exe" --shot --files"#) && !files(r#""C:\--files\U.exe""#) && !files(""));
        assert!(calm((0, 0), (1000, 20)) && !calm((0, 0), (1 << 20, 3)) && !calm((5, 5), (6, 900)));
    }
}
