//! Which programs hold a file, a folder or a whole drive, and closing them. Only asked, never watched.
use crate::shell::{self, take, text, Res};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    ffi::c_void,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Wdk::{
        Storage::FileSystem::{FileProcessIdsUsingFileInformation, NtQueryInformationFile},
        System::SystemInformation::{NtQuerySystemInformation, SYSTEM_INFORMATION_CLASS},
    },
    Win32::{
        Foundation::*,
        Storage::{EnhancedStorage::PKEY_FileDescription, FileSystem::*},
        System::{ProcessStatus::*, RemoteDesktop::ProcessIdToSessionId, Threading::*, IO::IO_STATUS_BLOCK},
        UI::{Shell::IShellItem2, WindowsAndMessaging::*},
    },
};

/// A process, told apart from a later one with the same number by when it began.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct Process {
    id: u32,
    began: Began,
}
/// Page numbers are not exact enough for file times, so they travel as text.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Began(u64);
impl Serialize for Began {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.0.to_string())
    }
}
impl<'a> Deserialize<'a> for Began {
    fn deserialize<D: serde::Deserializer<'a>>(d: D) -> std::result::Result<Self, D::Error> {
        String::deserialize(d)?.parse().map(Began).map_err(serde::de::Error::custom)
    }
}
#[derive(Serialize, Debug)]
pub struct Holder {
    pub name: String,
    pub exe: String,
    /// `app`, `explorer` (only its windows are closed) or `system`, which stays.
    pub kind: &'static str,
    processes: Vec<Process>,
    /// Some of what it holds.
    pub files: Vec<String>,
}

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// The path as Windows itself writes it, in small letters: links are followed, short names made long.
fn true_path(h: HANDLE) -> Option<String> {
    let mut b = [0u16; 2048];
    let n = unsafe { GetFinalPathNameByHandleW(h, &mut b, GETFINALPATHNAMEBYHANDLE_FLAGS(0)) } as usize;
    if n == 0 || n > b.len() {
        return None;
    }
    let s = String::from_utf16_lossy(&b[..n]);
    Some(match s.strip_prefix(r"\\?\UNC\") {
        Some(r) => format!(r"\\{r}"),
        None => s.trim_start_matches(r"\\?\").to_string(),
    })
}
fn open(path: &Path) -> Option<Owned> {
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    unsafe { CreateFileW(&HSTRING::from(path), FILE_READ_ATTRIBUTES.0, share, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT, None) }.ok().map(Owned)
}
/// Asks Windows about one file. It also names programs run as administrator.
fn using(path: &Path) -> Vec<u32> {
    let Some(h) = open(path) else { return vec![] };
    let mut b = vec![0usize; 512];
    let mut s = IO_STATUS_BLOCK::default();
    let r = unsafe { NtQueryInformationFile(h.0, &mut s, b.as_mut_ptr() as _, size_of_val(&b[..]) as u32, FileProcessIdsUsingFileInformation) };
    if r.is_err() {
        return vec![];
    }
    let n = b[0] as u32 as usize;
    b[1..].iter().take(n).map(|p| *p as u32).collect()
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Open {
    object: *mut c_void,
    pid: usize,
    handle: usize,
    access: u32,
    trace: u16,
    kind: u16,
    attributes: u32,
    reserved: u32,
}
/// Everything that is open in the whole system.
fn all_open() -> Vec<Open> {
    let mut size = 4usize << 20;
    loop {
        let mut b = vec![0usize; size / 8];
        let mut need = 0;
        let r = unsafe { NtQuerySystemInformation(SYSTEM_INFORMATION_CLASS(64), b.as_mut_ptr() as _, size as u32, &mut need) };
        if r == STATUS_INFO_LENGTH_MISMATCH && size < 512 << 20 {
            size = (need as usize + (1 << 20)).max(size * 2) & !7;
            continue;
        }
        if r.is_err() {
            return vec![];
        }
        let n = b[0].min((size - 16) / size_of::<Open>());
        // Two numbers, then the entries.
        return unsafe { std::slice::from_raw_parts(b.as_ptr().add(2) as *const Open, n) }.to_vec();
    }
}
/// Names what is behind a handle on a thread of its own: a pipe in use may never answer.
struct Namer {
    ask: mpsc::Sender<usize>,
    answer: mpsc::Receiver<Option<String>>,
}
impl Namer {
    fn new() -> Self {
        let (ask, asked) = mpsc::channel::<usize>();
        let (tell, answer) = mpsc::channel();
        std::thread::spawn(move || {
            for h in asked {
                let h = Owned(HANDLE(h as _));
                let n = if unsafe { GetFileType(h.0) } == FILE_TYPE_DISK { true_path(h.0) } else { None };
                if tell.send(n).is_err() {
                    break;
                }
            }
        });
        Self { ask, answer }
    }
}

fn under(p: &str, root: &str) -> bool {
    let (p, root) = (p.to_lowercase(), root.trim_end_matches('\\').to_lowercase());
    p.strip_prefix(&root).is_some_and(|r| r.is_empty() || r.starts_with('\\'))
}

fn processes() -> Vec<u32> {
    let mut b = vec![0u32; 8192];
    let mut n = 0;
    let _ = unsafe { K32EnumProcesses(b.as_mut_ptr(), size_of_val(&b[..]) as u32, &mut n) };
    b.truncate(n as usize / 4);
    b
}
fn began(h: HANDLE) -> u64 {
    let mut t = [FILETIME::default(); 4];
    let [a, b, c, d] = &mut t;
    let _ = unsafe { GetProcessTimes(h, a, b, c, d) };
    (t[0].dwHighDateTime as u64) << 32 | t[0].dwLowDateTime as u64
}
fn exe_of(h: HANDLE) -> String {
    let mut b = [0u16; 1024];
    let mut n = b.len() as u32;
    unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n) }.map(|_| String::from_utf16_lossy(&b[..n as usize])).unwrap_or_default()
}
/// The programs and libraries of a process.
fn modules(pid: u32) -> Vec<String> {
    let Ok(h) = (unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid) }).map(Owned) else { return vec![] };
    let mut m = vec![HMODULE::default(); 1024];
    let mut n = 0;
    if !unsafe { K32EnumProcessModulesEx(h.0, m.as_mut_ptr(), size_of_val(&m[..]) as u32, &mut n, 3) }.as_bool() {
        return vec![];
    }
    m.truncate(n as usize / size_of::<HMODULE>());
    m.into_iter()
        .map(|m| {
            let mut b = [0u16; 1024];
            let n = unsafe { K32GetModuleFileNameExW(Some(h.0), Some(m), &mut b) };
            String::from_utf16_lossy(&b[..n as usize])
        })
        .collect()
}

/// Top windows of processes, only those a user sees.
fn windows_of(pids: &HashSet<u32>) -> Vec<HWND> {
    struct Look<'a>(&'a HashSet<u32>, Vec<HWND>);
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let l = unsafe { &mut *(l.0 as *mut Look) };
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        if l.0.contains(&pid) && unsafe { IsWindowVisible(h) }.as_bool() {
            l.1.push(h);
        }
        true.into()
    }
    let mut l = Look(pids, vec![]);
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut l as *mut _ as _)) };
    l.1
}
fn class(h: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n as usize])
}
fn name_of(exe: &str) -> String {
    let said = shell::item(exe).and_then(|i| i.cast::<IShellItem2>()).and_then(|i| unsafe { i.GetString(&PKEY_FileDescription) }).map(take).unwrap_or_default();
    if said.trim().is_empty() { Path::new(exe).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() } else { said.trim().into() }
}

/// Programs that hold any of `paths` or something below them. Takes up to a few seconds.
pub fn find(paths: Vec<String>) -> Res<Vec<Holder>> {
    let end = Instant::now() + Duration::from_secs(5);
    let me = std::process::id();
    let roots: Vec<String> = paths.iter().map(|p| open(Path::new(p)).and_then(|h| true_path(h.0)).unwrap_or_else(|| p.clone())).collect();
    let mut held: HashMap<u32, Vec<String>> = HashMap::new();
    let mut add = |pid: u32, p: &str| {
        if pid != me && pid != 0 {
            let l = held.entry(pid).or_default();
            if l.len() < 3 && !l.iter().any(|x| x.eq_ignore_ascii_case(p)) {
                l.push(p.into());
            }
        }
    };
    let ours = |p: &str| roots.iter().any(|r| under(p, r));

    // 1. All that is open, by name. Programs run as administrator do not let us look.
    let probe = std::env::current_exe().ok().and_then(|p| std::fs::File::open(p).ok());
    let all = all_open();
    let kind = probe.as_ref().and_then(|f| {
        use std::os::windows::io::AsRawHandle;
        all.iter().find(|o| o.pid == me as usize && o.handle == f.as_raw_handle() as usize).map(|o| o.kind)
    });
    let mut namer = Namer::new();
    let mut process: (usize, Option<Owned>) = (0, None);
    let mut stuck = 0;
    for o in all.iter().filter(|o| Some(o.kind) == kind && o.pid != me as usize) {
        if Instant::now() > end || stuck > 12 {
            break;
        }
        if process.0 != o.pid {
            process = (o.pid, unsafe { OpenProcess(PROCESS_DUP_HANDLE, false, o.pid as u32) }.ok().map(Owned));
        }
        let Some(p) = &process.1 else { continue };
        let mut h = HANDLE::default();
        if unsafe { DuplicateHandle(p.0, HANDLE(o.handle as _), GetCurrentProcess(), &mut h, 0, false, DUPLICATE_SAME_ACCESS) }.is_err() {
            continue;
        }
        let _ = namer.ask.send(h.0 as usize);
        match namer.answer.recv_timeout(Duration::from_millis(150)) {
            Ok(Some(n)) if ours(&n) => add(o.pid as u32, &n),
            Ok(_) => {}
            Err(_) => {
                namer = Namer::new();
                stuck += 1;
            }
        }
    }
    // 2. Programs that run from there, and their libraries.
    for pid in processes() {
        if Instant::now() > end + Duration::from_secs(1) {
            break;
        }
        for m in modules(pid).iter().filter(|m| ours(m)) {
            add(pid, m);
        }
    }
    // 3. File by file, which also sees administrators' programs.
    let end = Instant::now() + Duration::from_millis(1500);
    let mut todo: std::collections::VecDeque<PathBuf> = roots.iter().map(PathBuf::from).collect();
    while let Some(p) = todo.pop_front() {
        for pid in using(&p) {
            add(pid, &p.to_string_lossy());
        }
        if Instant::now() > end {
            break;
        }
        if p.symlink_metadata().is_ok_and(|m| m.is_dir()) && todo.len() < 20_000 {
            todo.extend(std::fs::read_dir(&p).into_iter().flatten().flatten().map(|e| e.path()));
        }
    }

    let drive = roots.iter().all(|r| r.trim_end_matches('\\').len() == 2);
    let own = std::env::current_exe().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
    let windir = std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into());
    let mut by: Vec<Holder> = vec![];
    for (pid, files) in held {
        let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok().map(Owned);
        let exe = h.as_ref().map(|h| exe_of(h.0)).unwrap_or_default();
        let low = exe.to_lowercase();
        let explorer = low == format!("{}\\explorer.exe", windir.to_lowercase());
        // It lets go of a drive by itself when that is ejected.
        if explorer && drive {
            continue;
        }
        let mut session = 0;
        let _ = unsafe { ProcessIdToSessionId(pid, &mut session) };
        let seen = || !windows_of(&HashSet::from([pid])).is_empty();
        // Consoles have their window in another process, so they look as if they had none.
        let console = matches!(low.rsplit('\\').next(), Some("cmd.exe" | "powershell.exe" | "wscript.exe" | "cscript.exe" | "mmc.exe" | "ftp.exe" | "ssh.exe"));
        let kind = if explorer { "explorer" } else if pid <= 4 || session == 0 || exe.is_empty() || low == own || under(&exe, &windir) && !console && !seen() { "system" } else { "app" };
        let p = Process { id: pid, began: Began(h.map(|h| began(h.0)).unwrap_or(0)) };
        match by.iter_mut().find(|b| b.exe == exe && b.kind == kind) {
            Some(b) => {
                b.processes.push(p);
                b.files.extend(files.into_iter().take(3usize.saturating_sub(b.files.len())));
            }
            None => by.push(Holder { name: String::new(), exe, kind, processes: vec![p], files }),
        }
    }
    let mut by = shell::sta(move || {
        for b in &mut by {
            b.name = if b.exe.is_empty() { "Windows".into() } else { name_of(&b.exe) };
        }
        Ok(by)
    })?;
    by.sort_by(|a, b| (a.kind == "system").cmp(&(b.kind == "system")).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(by)
}

fn alive(l: &[Process]) -> Vec<Process> {
    l.iter()
        .filter(|p| {
            // One that may not be opened is taken as living.
            match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, p.id) }.map(Owned) {
                Ok(h) => began(h.0) == p.began.0 && unsafe { WaitForSingleObject(h.0, 0) } == WAIT_TIMEOUT,
                Err(e) => e.code() == E_ACCESSDENIED,
            }
        })
        .copied()
        .collect()
}
/// Closes a program: asks its windows as their cross would, or with `force` ends it, what is not saved is lost then.
/// True when it is gone.
pub fn close(exe: String, processes: Vec<Process>, force: bool) -> Res<bool> {
    let explorer = exe.to_lowercase().ends_with("\\explorer.exe");
    let left = alive(&processes);
    if force && !explorer {
        let mut refused = vec![];
        for p in &left {
            match unsafe { OpenProcess(PROCESS_TERMINATE, false, p.id) }.map(Owned) {
                Ok(h) => drop(unsafe { TerminateProcess(h.0, 1) }),
                Err(_) => refused.push(p.id),
            }
        }
        if !refused.is_empty() {
            // Run as administrator: Windows asks for the right to end it.
            let args = refused.iter().map(|p| format!("/PID {p} ")).collect::<String>() + "/F";
            let p = shell::sta(move || shell::execute(&format!("{}\\System32\\taskkill.exe", std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into())), &args, "runas").map(|h| h.0 as usize))?;
            if p != 0 {
                let h = Owned(HANDLE(p as _));
                unsafe { WaitForSingleObject(h.0, 10_000) };
            }
        }
    } else {
        // The one that holds the file may have no window; its siblings do.
        let mut pids: HashSet<u32> = left.iter().map(|p| p.id).collect();
        for pid in self::processes() {
            if let Ok(h) = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.map(Owned) {
                if exe_of(h.0).eq_ignore_ascii_case(&exe) {
                    pids.insert(pid);
                }
            }
        }
        let l: Vec<HWND> = windows_of(&pids).into_iter().filter(|h| !explorer || matches!(class(*h).as_str(), "CabinetWClass" | "ExploreWClass")).collect();
        if l.is_empty() {
            return Ok(false);
        }
        for h in l {
            unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) }.map_err(text).ok();
        }
        if explorer {
            std::thread::sleep(Duration::from_millis(900));
            return Ok(true);
        }
    }
    let end = Instant::now() + Duration::from_secs(6);
    while Instant::now() < end {
        if alive(&left).is_empty() {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    Ok(false)
}

#[cfg(test)]
pub fn processes_of(h: &Holder) -> Vec<Process> {
    h.processes.clone()
}
#[cfg(test)]
pub fn ids(h: &Holder) -> Vec<u32> {
    h.processes.iter().map(|p| p.id).collect()
}
