//! Looks at all processes once a second, only while the window can be seen.
use crate::{model::*, net, system};
use std::{
    collections::{HashMap, HashSet},
    sync::{mpsc, Mutex},
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Wdk::System::SystemInformation::*,
    Win32::{
        Foundation::*,
        Storage::FileSystem::QueryDosDeviceW,
        System::{Performance::*, ProcessStatus::*, SystemInformation::*, Threading::*, WindowsProgramming::SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION},
        UI::WindowsAndMessaging::*,
    },
};

/// Everything there is to say about one moment.
#[derive(Clone, Default)]
pub struct Moment {
    pub groups: Vec<Group>,
    /// Load of each processor core, 0..1.
    pub cores: Vec<f32>,
    pub disk: Disk,
    /// Dedicated memory of the graphics card in use.
    pub vram: u64,
    pub processes: u32,
    pub threads: u32,
    pub handles: u32,
    pub committed: u64,
    pub limit: u64,
    pub cached: u64,
    pub total: u64,
    pub up: u64,
    /// Traffic is known for each program.
    pub nets: bool,
}
#[derive(Clone, Copy, Default)]
pub struct Disk {
    /// Share of the time it was busy.
    pub busy: f32,
    pub read: f64,
    pub write: f64,
}

pub fn snapshot() -> Vec<Proc> {
    // Aligned as Windows wants it. New processes may start between two calls, hence the room.
    let mut buf = vec![0u64; 1 << 17];
    for _ in 0..5 {
        let mut need = 0;
        let r = unsafe { NtQuerySystemInformation(SystemProcessInformation, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut need) };
        if r.is_ok() {
            return parse(unsafe { std::slice::from_raw_parts(buf.as_ptr().cast(), (need as usize).min(buf.len() * 8)) });
        }
        buf.resize(buf.len().max(need as usize / 8) * 2, 0);
    }
    vec![]
}

/// Drive letters by the names that Windows uses inside.
fn drives() -> Vec<(String, String)> {
    (b'A'..=b'Z')
        .filter_map(|c| {
            let letter = format!("{}:", c as char);
            let mut b = [0u16; 512];
            let n = unsafe { QueryDosDeviceW(&HSTRING::from(&letter), Some(&mut b)) } as usize;
            let end = b[..n].iter().position(|c| *c == 0)?;
            Some((String::from_utf16_lossy(&b[..end]) + "\\", letter))
        })
        .collect()
}
/// Asks Windows by number, so that no process is opened for it; some games watch that.
fn path_of(pid: u32, drives: &[(String, String)]) -> String {
    #[repr(C)]
    struct Ask {
        pid: usize,
        name: UNICODE_STRING,
    }
    let mut b = [0u16; 2048];
    let mut ask = Ask { pid: pid as usize, name: UNICODE_STRING { Length: 0, MaximumLength: 4096, Buffer: PWSTR(b.as_mut_ptr()) } };
    let r = unsafe { NtQuerySystemInformation(SYSTEM_INFORMATION_CLASS(88), &mut ask as *mut _ as _, size_of::<Ask>() as u32, &mut 0) };
    if r.is_ok() {
        let s = String::from_utf16_lossy(&b[..(ask.name.Length as usize / 2).min(b.len())]);
        return drives.iter().find_map(|(d, l)| Some(format!("{l}\\{}", s.strip_prefix(d.as_str())?))).unwrap_or(s);
    }
    #[cfg(feature = "shots")] // Wine does not answer
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut n = b.len() as u32;
            let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
            let _ = CloseHandle(h);
            if r.is_ok() {
                return String::from_utf16_lossy(&b[..n as usize]);
            }
        }
    }
    String::new()
}

/// Windows people know about: seen, with a title, and not a helper of another one.
fn windows_of() -> HashMap<u32, (Vec<isize>, bool)> {
    extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            let mut cloak = 0u32;
            let _ = windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(h, windows::Win32::Graphics::Dwm::DWMWA_CLOAKED, &mut cloak as *mut _ as _, 4);
            if IsWindowVisible(h).as_bool() && cloak == 0 && GetWindowTextLengthW(h) > 0 && ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) == 0 && GetWindow(h, GW_OWNER).is_err() {
                let mut c = [0u16; 32];
                let n = GetClassNameW(h, &mut c) as usize;
                if String::from_utf16_lossy(&c[..n]) != "Progman" {
                    let mut pid = 0;
                    GetWindowThreadProcessId(h, Some(&mut pid));
                    let map = &mut *(l.0 as *mut HashMap<u32, (Vec<isize>, bool)>);
                    let w = map.entry(pid).or_default();
                    w.0.push(h.0 as isize);
                    w.1 |= IsHungAppWindow(h).as_bool();
                }
            }
        }
        true.into()
    }
    let mut map = HashMap::new();
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut map as *mut _ as isize)) };
    map
}

fn cores() -> Vec<(i64, i64)> {
    let mut v = [SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION::default(); 256];
    let mut need = 0;
    let r = unsafe { NtQuerySystemInformation(SystemProcessorPerformanceInformation, v.as_mut_ptr() as _, size_of_val(&v) as u32, &mut need) };
    if r.is_err() {
        return vec![];
    }
    // Kernel time already includes idle time.
    v[..need as usize / size_of::<SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION>()].iter().map(|c| (c.IdleTime, c.KernelTime + c.UserTime)).collect()
}

/// The disk and the memory of the graphics card, from the performance counters.
struct Counters(PDH_HQUERY, [PDH_HCOUNTER; 4]);
impl Counters {
    fn new() -> Counters {
        let mut c = Counters(Default::default(), Default::default());
        unsafe {
            if PdhOpenQueryW(None, 0, &mut c.0) == 0 {
                let names = [w!("\\PhysicalDisk(_Total)\\% Idle Time"), w!("\\PhysicalDisk(_Total)\\Disk Read Bytes/sec"), w!("\\PhysicalDisk(_Total)\\Disk Write Bytes/sec"), w!("\\GPU Adapter Memory(*)\\Dedicated Usage")];
                for (n, h) in names.into_iter().zip(&mut c.1) {
                    PdhAddEnglishCounterW(c.0, n, 0, h);
                }
                PdhCollectQueryData(c.0);
            }
        }
        c
    }
    fn read(&self) -> (Disk, u64) {
        unsafe {
            PdhCollectQueryData(self.0);
            let one = |h: PDH_HCOUNTER| {
                let mut v = PDH_FMT_COUNTERVALUE::default();
                (!h.is_invalid() && PdhGetFormattedCounterValue(h, PDH_FMT_DOUBLE, None, &mut v) == 0).then(|| v.Anonymous.doubleValue)
            };
            let disk = Disk { busy: one(self.1[0]).map_or(0.0, |i| (1.0 - i as f32 / 100.0).clamp(0.0, 1.0)), read: one(self.1[1]).unwrap_or(0.0), write: one(self.1[2]).unwrap_or(0.0) };
            (disk, system::values(self.1[3]).iter().map(|v| v.1).fold(0.0, f64::max) as u64)
        }
    }
}
impl Drop for Counters {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.0) };
    }
}

pub enum Ask {
    /// Whether the window can be seen.
    Seen(bool),
    /// Something was ended: look again soon.
    Now,
}

pub struct Watch {
    ask: mpsc::Sender<Ask>,
    pub last: std::sync::Arc<Mutex<Option<Moment>>>,
}
impl Watch {
    pub fn tell(&self, a: Ask) {
        let _ = self.ask.send(a);
    }
}

/// Posts `msg` to the window after each look.
pub fn start(hwnd: HWND, msg: u32, admin: bool) -> Watch {
    let (ask, asked) = mpsc::channel();
    let last = std::sync::Arc::new(Mutex::new(None));
    let (hwnd, out) = (hwnd.0 as isize, last.clone());
    std::thread::spawn(move || {
        let windows = std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into());
        let drives = drives();
        let mut names: HashMap<String, Option<String>> = HashMap::new();
        let mut paths: HashMap<(u32, i64), String> = HashMap::new();
        let mut old: (Vec<Proc>, Vec<(i64, i64)>, Instant) = (vec![], vec![], Instant::now());
        // Both take a moment to open, and the list should not wait for them.
        let mut slow: Option<(Counters, Option<system::Encoders>)> = None;
        let mut net = net::Net::default();
        let (mut seen, mut round) = (true, 0u32);
        loop {
            let began = Instant::now();
            let mut all = snapshot();
            let cpu = cores();
            let secs = (began - old.2).as_secs_f64().max(0.001);
            measure(&old.0, &mut all, (secs * 1e7) as u64, cpu.len().max(1) as u32);
            let cores = cpu.iter().zip(&old.1).map(|(n, o)| (1.0 - (n.0 - o.0) as f32 / (n.1 - o.1).max(1) as f32).clamp(0.0, 1.0)).collect();
            old = (all.clone(), cpu, began);

            let alive: HashSet<(u32, i64)> = all.iter().map(|p| (p.pid, p.born)).collect();
            paths.retain(|k, _| alive.contains(k));
            let wins = windows_of();
            let gpu = slow.as_ref().and_then(|s| Some(s.1.as_ref()?.loads())).unwrap_or_default();
            let traffic = net.take();
            for p in &mut all {
                // Windows' own few that are no program (System, Registry...) have no path.
                p.path = paths.entry((p.pid, p.born)).or_insert_with(|| if p.pid == 4 { String::new() } else { path_of(p.pid, &drives) }).clone();
                if let Some(w) = wins.get(&p.pid) {
                    (p.wins, p.hung) = w.clone();
                }
                p.gpu = gpu.get(&p.pid).copied().unwrap_or(0.0);
                p.net = traffic.get(&p.pid).map_or(0.0, |b| *b as f64 / secs);
            }
            // Reading the names of a hundred programs takes longer than everything else, so the
            // first picture goes without them.
            if round > 0 {
                for p in all.iter().filter(|p| !p.path.is_empty()) {
                    names.entry(p.path.clone()).or_insert_with(|| ultra_optimize::about(&p.path, "FileDescription"));
                }
            }
            let mut m = Moment { cores, nets: net.on(), processes: all.len() as u32, threads: all.iter().map(|p| p.threads).sum(), handles: all.iter().map(|p| p.handles).sum(), up: unsafe { GetTickCount64() } / 1000, ..Default::default() };
            m.groups = group(all, &windows, |p| names.get(&p.path).cloned().flatten());
            if let Some((c, _)) = &slow {
                (m.disk, m.vram) = c.read();
            }
            unsafe {
                let mut i = PERFORMANCE_INFORMATION { cb: size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
                if GetPerformanceInfo(&mut i, i.cb).is_ok() {
                    let page = i.PageSize as u64;
                    (m.committed, m.limit, m.cached, m.total) = (i.CommitTotal as u64 * page, i.CommitLimit as u64 * page, i.SystemCache as u64 * page, i.PhysicalTotal as u64 * page);
                }
            }
            *out.lock().unwrap() = Some(m);
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), msg, WPARAM(0), LPARAM(0)) };
            if slow.is_none() {
                slow = Some((Counters::new(), system::Encoders::new()));
                if admin {
                    net.start();
                }
            }
            round += 1;
            // The second look comes at once, as the load is only known from two.
            let pause = Duration::from_millis(if round < 2 { 60 } else if round < 3 { 500 } else { 1000 });
            let until = Instant::now() + pause;
            loop {
                let left = until.saturating_duration_since(Instant::now());
                let a = if seen { asked.recv_timeout(left).map_err(|e| e == mpsc::RecvTimeoutError::Timeout) } else { asked.recv().map_err(|_| false) };
                match a {
                    Ok(Ask::Seen(s)) => {
                        let back = s && !seen;
                        seen = s;
                        if back {
                            break;
                        }
                    }
                    Ok(Ask::Now) => {
                        std::thread::sleep(Duration::from_millis(120));
                        break;
                    }
                    Err(true) => break,
                    // The window is gone.
                    Err(false) => return,
                }
            }
        }
    });
    Watch { ask, last }
}

/// Whether this process has administrator rights.
pub fn admin() -> bool {
    use windows::Win32::Security::*;
    unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).is_err() {
            return false;
        }
        let (mut e, mut n) = (TOKEN_ELEVATION::default(), 0);
        let r = GetTokenInformation(t, TokenElevation, Some(&mut e as *mut _ as _), size_of::<TOKEN_ELEVATION>() as u32, &mut n);
        let _ = CloseHandle(t);
        r.is_ok() && e.TokenIsElevated != 0
    }
}
