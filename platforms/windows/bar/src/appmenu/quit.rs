//! The list for force quitting: running programs, or all processes, with their memory, those that
//! hang marked and first. Read only while it is open.
use super::front::{nice, pid_of};
use crate::apps::{self, Apps, Pixels};
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    sync::{
        mpsc::{channel, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    time::Duration,
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::{Com::*, Diagnostics::ToolHelp::*, ProcessStatus::*, RemoteDesktop::ProcessIdToSessionId, SystemInformation::*, Threading::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

/// All processes of one program.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Proc {
    pub key: u64,
    pub name: String,
    /// Path of its file in small letters.
    pub exe: String,
    pub pids: Vec<u32>,
    pub mem: u64,
    /// Does not answer.
    pub frozen: bool,
    /// Uses a lot of memory.
    pub heavy: bool,
    /// Has a window.
    pub app: bool,
    pub icon: Option<Arc<Pixels>>,
}
pub enum Order {
    Watch(bool),
    Kill(Proc),
}
pub type Slot = Arc<Mutex<Option<Vec<Proc>>>>;

/// Windows ends without these, or signs out, or they come back at once; and what draws the screen.
const NEVER: [&str; 14] = ["csrss.exe", "winlogon.exe", "wininit.exe", "smss.exe", "lsass.exe", "services.exe", "dwm.exe", "fontdrvhost.exe", "sihost.exe", "logonui.exe", "svchost.exe", "conhost.exe", "ctfmon.exe", "applicationframehost.exe"];
pub fn allowed(exe: &str, ours: &str) -> bool {
    let file = exe.rsplit('\\').next().unwrap_or("");
    exe.contains('\\') && exe != ours && !NEVER.contains(&file)
}
/// From how much memory on a program is marked.
fn limit(total: u64) -> u64 {
    (total / 10).max(1500 << 20)
}
/// Those in trouble first, then by memory.
pub fn sort(list: &mut [Proc]) {
    list.sort_by(|a, b| (b.frozen, b.heavy, b.mem).cmp(&(a.frozen, a.heavy, a.mem)));
}
pub fn matches(p: &Proc, filter: &str) -> bool {
    let f = filter.trim().to_lowercase();
    // The ending all of them have finds nothing.
    let (f, file) = (f.trim_end_matches(".exe"), p.exe.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe"));
    p.name.to_lowercase().contains(f) || file.contains(f)
}
pub fn bytes(n: u64, sk: bool) -> String {
    let m = n as f64 / 1048576.0;
    if m < 1000.0 {
        return format!("{m:.0} MB");
    }
    let s = format!("{:.1} GB", m / 1024.0);
    if sk { s.replace('.', ",") } else { s }
}

/// Number and file name of every process of this session.
fn processes() -> Vec<(u32, String)> {
    let mut v = vec![];
    unsafe {
        let session = |pid| {
            let mut s = 0;
            ProcessIdToSessionId(pid, &mut s).is_ok().then_some(s)
        };
        let mine = session(GetCurrentProcessId());
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            if e.th32ProcessID > 4 && session(e.th32ProcessID) == mine {
                v.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase()));
            }
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    v
}
/// Memory only this process uses, as the Task Manager counts it where Windows tells.
fn memory(pid: u32) -> Option<u64> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut c = PROCESS_MEMORY_COUNTERS_EX2 { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
        let mut ok = K32GetProcessMemoryInfo(p, &mut c as *mut _ as _, c.cb).as_bool();
        let mut n = c.PrivateWorkingSetSize as u64;
        if !ok || n == 0 {
            let mut c = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
            ok = K32GetProcessMemoryInfo(p, &mut c as *mut _ as _, c.cb).as_bool();
            n = if c.PrivateUsage > 0 { c.WorkingSetSize.min(c.PrivateUsage) } else { c.WorkingSetSize } as u64;
        }
        let _ = CloseHandle(p);
        ok.then_some(n)
    }
}
/// The program behind a window. Apps from the Store lie in a window of a common host.
fn program_of(h: isize) -> u32 {
    extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let v = unsafe { &mut *(l.0 as *mut (u32, u32)) };
        let p = pid_of(h.0 as isize);
        if p != v.0 && crate::class(h) == "Windows.UI.Core.CoreWindow" {
            v.1 = p;
        }
        (v.1 == 0).into()
    }
    let mut v = (pid_of(h), 0);
    if crate::class(HWND(h as _)) == "ApplicationFrameWindow" {
        let _ = unsafe { EnumChildWindows(Some(HWND(h as _)), Some(each), LPARAM(&mut v as *mut _ as isize)) };
    }
    if v.1 != 0 { v.1 } else { v.0 }
}

/// Small enough to keep one of every program.
fn shrink(p: Pixels) -> Pixels {
    let (w, h, px) = p;
    let k = w.max(h).div_ceil(64).max(1);
    if k == 1 {
        return (w, h, px);
    }
    let (nw, nh) = ((w / k).max(1), (h / k).max(1));
    let mut out = Vec::with_capacity((nw * nh * 4) as usize);
    for y in 0..nh {
        for x in 0..nw {
            for c in 0..4 {
                let sum: u32 = (0..k * k).map(|i| px[(((y * k + i / k) * w + x * k + i % k) * 4 + c) as usize] as u32).sum();
                out.push((sum / (k * k)) as u8);
            }
        }
    }
    (nw, nh, out)
}

#[derive(Default)]
struct Reader {
    /// Name and picture of a file.
    known: HashMap<String, (String, Option<Arc<Pixels>>)>,
}
impl Reader {
    fn list(&self, apps: &mut Apps) -> Vec<Proc> {
        apps.refresh();
        let windows: Vec<(u32, isize, String)> = apps.list.iter().flat_map(|a| a.windows.iter().map(|w| (program_of(*w), *w, a.name.clone()))).collect();
        let ours = crate::traymenu::file_of(std::process::id());
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let _ = unsafe { GlobalMemoryStatusEx(&mut m) };
        let mut v: Vec<Proc> = vec![];
        for (pid, _) in processes() {
            let exe = crate::traymenu::file_of(pid);
            if !allowed(&exe, &ours) {
                continue;
            }
            let Some(mem) = memory(pid) else { continue };
            let i = v.iter().position(|p| p.exe == exe).unwrap_or_else(|| {
                let mut h = DefaultHasher::new();
                exe.hash(&mut h);
                let (name, icon) = self.known.get(&exe).cloned().unwrap_or_else(|| (nice(&exe), None));
                v.push(Proc { key: h.finish(), name, icon, exe: exe.clone(), ..Default::default() });
                v.len() - 1
            });
            let p = &mut v[i];
            p.pids.push(pid);
            p.mem += mem;
            for (_, w, name) in windows.iter().filter(|w| w.0 == pid) {
                if !p.app && !name.is_empty() {
                    p.name.clone_from(name);
                }
                p.app = true;
                p.frozen |= unsafe { IsHungAppWindow(HWND(*w as _)) }.as_bool();
            }
        }
        v.iter_mut().for_each(|p| p.heavy = p.mem > limit(m.ullTotalPhys));
        sort(&mut v);
        v
    }
    /// Looks up a few more names and pictures; false when all are known.
    fn learn(&mut self, list: &[Proc]) -> bool {
        // Programs with a window are seen first.
        let mut new: Vec<&Proc> = list.iter().filter(|p| !self.known.contains_key(&p.exe)).collect();
        new.sort_by_key(|p| !p.app);
        for p in new.iter().take(10) {
            let name = apps::describe(&p.exe, true).filter(|n| n.chars().count() <= 60).unwrap_or_else(|| nice(&p.exe));
            let icon = apps::icon(&p.exe).ok().map(|i| Arc::new(shrink(i)));
            self.known.insert(p.exe.clone(), (name, icon));
        }
        !new.is_empty()
    }
}

/// Ends the processes, if they still are what was shown.
fn kill(p: &Proc) {
    let file = p.exe.rsplit('\\').next().unwrap_or("").to_string();
    let mut refused = vec![];
    for pid in p.pids.iter().filter(|pid| crate::traymenu::file_of(**pid) == p.exe) {
        unsafe {
            let r = OpenProcess(PROCESS_TERMINATE, false, *pid).and_then(|h| {
                let r = TerminateProcess(h, 1);
                let _ = CloseHandle(h);
                r
            });
            // Many end by themselves once the first one is gone.
            if r.is_err_and(|e| e.code() == E_ACCESSDENIED) {
                refused.push(*pid);
            }
        }
    }
    crate::log(&format!("force quit {file}: {} processes, {} refused", p.pids.len(), refused.len()));
    if !refused.is_empty() {
        // With administrator rights Windows asks the user first.
        let args = refused.iter().fold("/F".to_string(), |s, p| format!("{s} /PID {p}"));
        let tool = format!(r"{}\System32\taskkill.exe", std::env::var("WINDIR").unwrap_or(r"C:\Windows".into()));
        unsafe { ShellExecuteW(None, w!("runas"), &HSTRING::from(tool), &HSTRING::from(args), None, SW_HIDE) };
    }
    if file == "explorer.exe" {
        // Windows brings it back by itself, but not always.
        std::thread::sleep(Duration::from_millis(2500));
        if !processes().iter().any(|p| p.1 == file) {
            apps::open("explorer.exe");
        }
    }
}

pub fn start(owner: HWND, msg: u32, slot: Slot) -> Sender<Order> {
    let (tx, rx) = channel::<Order>();
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let (mut on, mut r, mut apps) = (false, Reader::default(), Apps::none());
        let mut wait = Duration::ZERO;
        loop {
            let order = if on { rx.recv_timeout(wait) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            match order {
                Err(RecvTimeoutError::Disconnected) => return,
                Ok(Order::Watch(b)) => on = b,
                Ok(Order::Kill(p)) => {
                    kill(&p);
                    std::thread::sleep(Duration::from_millis(150));
                }
                Err(_) => {}
            }
            if on {
                let list = r.list(&mut apps);
                *slot.lock().unwrap() = Some(list.clone());
                let _ = unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0)) };
                wait = if r.learn(&list) { Duration::ZERO } else { Duration::from_millis(1500) };
            } else {
                r.known.clear();
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_may_be_ended() {
        let us = r"c:\x\ultraaccessories.exe";
        assert!(allowed(r"c:\x\discord.exe", us) && allowed(r"c:\windows\explorer.exe", us));
        assert!(!allowed(us, us) && !allowed(r"c:\windows\system32\csrss.exe", us) && !allowed(r"c:\windows\system32\dwm.exe", us));
        // Without a path we do not know what it is.
        assert!(!allowed("registry", us));
    }

    #[test]
    fn trouble_comes_first() {
        let p = |name: &str, mem, frozen, heavy| Proc { name: name.into(), exe: format!("c:\\{name}.exe"), mem, frozen, heavy, ..Default::default() };
        let mut v = vec![p("a", 5, false, false), p("b", 9, false, true), p("c", 1, true, false), p("d", 7, false, false)];
        sort(&mut v);
        assert_eq!(v.iter().map(|p| p.name.as_str()).collect::<String>(), "cbda");
        assert!(matches(&v[0], " C") && matches(&v[0], "c.EXE") && matches(&v[0], "") && !matches(&v[0], "x"));
        assert_eq!((bytes(3 << 29, true), bytes(3 << 29, false), bytes(340 << 20, true)), ("1,5 GB".into(), "1.5 GB".into(), "340 MB".into()));
        assert_eq!((limit(8 << 30), limit(64 << 30)), (1500 << 20, (64 << 30) / 10));
        assert_eq!(shrink((128, 128, vec![7; 128 * 128 * 4])), (64, 64, vec![7; 64 * 64 * 4]));
    }

    #[test]
    fn ends_only_the_one_that_was_shown() {
        let start = || std::process::Command::new("cmd.exe").args(["/c", "pause"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).spawn().unwrap();
        let mut c = start();
        std::thread::sleep(Duration::from_millis(500));
        let exe = crate::traymenu::file_of(c.id());
        assert!(processes().iter().any(|p| p.0 == c.id()) && memory(c.id()).is_some());
        let mut p = Proc { exe: "c:\\other.exe".into(), pids: vec![c.id()], ..Default::default() };
        kill(&p);
        assert!(c.try_wait().unwrap().is_none(), "the number belongs to another program now");
        p.exe = exe;
        kill(&p);
        assert_eq!(c.wait().unwrap().code(), Some(1));
    }
}
