//! What stands in the sidebar and on the pages of our own: drives, clouds, the computer, recent files.
use crate::{
    model::{self, Recent},
    shell::{self, take, Res},
};
use serde::Serialize;
use std::{
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::{Ioctl::*, SystemInformation::*, IO::DeviceIoControl},
        UI::Shell::*,
    },
};
use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

#[derive(Serialize, Clone)]
pub struct Item {
    pub n: String,
    pub p: String,
    /// It is a folder.
    pub d: bool,
    pub s: u64,
    pub m: i64,
    pub c: i64,
    /// Hidden.
    pub h: bool,
    /// A link to another place.
    pub l: bool,
}
pub fn millis(t: std::io::Result<SystemTime>) -> i64 {
    t.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64)
}
pub fn describe(path: &Path, m: &fs::Metadata) -> Item {
    let a = m.file_attributes();
    let link = a & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 && m.file_type().is_symlink();
    // A link to a folder is opened as one.
    let dir = m.is_dir() || link && path.is_dir();
    Item { n: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), p: path.to_string_lossy().into_owned(), d: dir, s: if dir { 0 } else { m.len() }, m: millis(m.modified()), c: millis(m.created()), h: a & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0) != 0, l: link }
}

/// A computer in the network, or the network itself: only the shell can list these.
fn by_shell(path: &str) -> bool {
    path.starts_with("::") || path.strip_prefix("\\\\").is_some_and(|r| !r.trim_end_matches('\\').contains('\\'))
}
pub fn list(path: &str) -> Res<Vec<Item>> {
    if by_shell(path) {
        let p = path.to_string();
        return Ok(shell::sta(move || shell::list(&p))?.into_iter().filter(|(_, p)| p.starts_with("\\\\")).map(|(n, p)| Item { n, p, d: true, s: 0, m: 0, c: 0, h: false, l: false }).collect());
    }
    // `C:` alone means the folder last used on that drive.
    let dir = if path.ends_with(':') { format!("{path}\\") } else { path.into() };
    let all = fs::read_dir(&dir).map_err(|e| if e.kind() == std::io::ErrorKind::PermissionDenied { "denied".into() } else if e.kind() == std::io::ErrorKind::NotFound { "gone".into() } else { e.to_string() })?;
    Ok(all.flatten().filter_map(|e| Some(describe(&e.path(), &e.metadata().ok()?))).collect())
}

pub fn known(id: &str) -> Option<String> {
    let f = match id {
        "desktop" => FOLDERID_Desktop,
        "downloads" => FOLDERID_Downloads,
        "documents" => FOLDERID_Documents,
        "pictures" => FOLDERID_Pictures,
        "music" => FOLDERID_Music,
        "videos" => FOLDERID_Videos,
        "home" => FOLDERID_Profile,
        _ => return None,
    };
    unsafe { SHGetKnownFolderPath(&f, KF_FLAG_DEFAULT, None) }.ok().map(take)
}

#[derive(Serialize, Clone)]
pub struct Pin {
    pub id: String,
    pub path: String,
    pub name: String,
    pub gone: bool,
}
pub fn pins(ids: &[String]) -> Vec<Pin> {
    ids.iter()
        .filter_map(|id| {
            let path = if id == "apps" { String::new() } else if model::KNOWN.contains(&id.as_str()) { known(id)? } else { id.clone() };
            // A sleeping network place must not hold up the window.
            let gone = path.get(1..3) == Some(":\\") && !Path::new(&path).is_dir();
            Some(Pin { id: id.clone(), name: Path::new(&path).file_name().map_or(path.clone(), |n| n.to_string_lossy().into_owned()), path, gone })
        })
        .collect()
}

#[derive(Serialize, Clone)]
pub struct Drive {
    pub path: String,
    pub name: String,
    /// `disk`, `usb`, `network`, `cd`
    pub kind: &'static str,
    pub ssd: Option<bool>,
    pub system: String,
    pub total: u64,
    pub free: u64,
    pub ready: bool,
    pub windows: bool,
}
fn ssd(letter: char) -> Option<bool> {
    unsafe {
        let h = CreateFileW(&HSTRING::from(format!(r"\\.\{letter}:")), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
        let q = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceSeekPenaltyProperty, QueryType: PropertyStandardQuery, ..Default::default() };
        let mut d = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
        let r = DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&q as *const _ as _), size_of_val(&q) as u32, Some(&mut d as *mut _ as _), size_of_val(&d) as u32, Some(&mut 0), None);
        let _ = CloseHandle(h);
        r.ok().map(|_| !d.IncursSeekPenalty)
    }
}
fn drive(letter: char) -> Drive {
    let path = format!("{letter}:\\");
    let p = HSTRING::from(&path);
    unsafe {
        let kind = match GetDriveTypeW(&p) {
            2 => "usb",
            4 => "network",
            5 => "cd",
            _ => "disk",
        };
        let (mut name, mut system) = ([0u16; 64], [0u16; 32]);
        let ready = GetVolumeInformationW(&p, Some(&mut name), None, None, None, Some(&mut system)).is_ok();
        let (mut free, mut total) = (0, 0);
        let _ = GetDiskFreeSpaceExW(&p, Some(&mut free), Some(&mut total), None);
        let s = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
        let win = std::env::var("SystemDrive").is_ok_and(|d| d.starts_with(letter));
        Drive { path, name: s(&name), kind, ssd: if kind == "disk" { ssd(letter) } else { None }, system: s(&system), total, free, ready, windows: win }
    }
}
pub fn drives() -> Vec<Drive> {
    let all = unsafe { GetLogicalDrives() };
    let (tx, rx) = mpsc::channel();
    let letters: Vec<_> = (0..26).filter(|i| all & (1 << i) != 0).map(|i| (b'A' + i as u8) as char).collect();
    for l in letters.clone() {
        let tx = tx.clone();
        std::thread::spawn(move || tx.send(drive(l)));
    }
    drop(tx);
    let end = Instant::now() + Duration::from_millis(1500);
    let mut out = vec![];
    while let Ok(d) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
        out.push(d);
    }
    // Network drives that do not answer are shown all the same.
    for l in letters {
        if !out.iter().any(|d| d.path.starts_with(l)) {
            out.push(Drive { path: format!("{l}:\\"), name: String::new(), kind: "network", ssd: None, system: String::new(), total: 0, free: 0, ready: false, windows: false });
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

#[derive(Serialize, Clone)]
pub struct Place {
    pub name: String,
    pub path: String,
    /// `cloud`, `linux`, `network`
    pub kind: &'static str,
}
/// Clouds register themselves as folders beside This PC; Linux systems have their own list.
pub fn others() -> Vec<Place> {
    let mut out: Vec<Place> = vec![];
    if let Ok(k) = CURRENT_USER.open(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Desktop\NameSpace") {
        for id in k.keys().into_iter().flatten() {
            let c = CURRENT_USER.open(format!(r"Software\Classes\CLSID\{id}"));
            let path = c.as_ref().ok().and_then(|c| c.open(r"Instance\InitPropertyBag").ok()).and_then(|b| b.get_string("TargetFolderPath").ok()).unwrap_or_default();
            let name = c.ok().and_then(|c| c.get_string("").ok()).unwrap_or_default();
            if !path.is_empty() && Path::new(&path).is_dir() && !out.iter().any(|p| p.path.eq_ignore_ascii_case(&path)) {
                let name = if name.is_empty() { Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() } else { name };
                out.push(Place { name, path, kind: "cloud" });
            }
        }
    }
    for (dir, name) in [("iCloudDrive", "iCloud Drive"), ("OneDrive", "OneDrive")] {
        if let Some(p) = known("home").map(|h| PathBuf::from(h).join(dir)).filter(|p| p.is_dir()) {
            let path = p.to_string_lossy().into_owned();
            if !out.iter().any(|o| o.path.eq_ignore_ascii_case(&path)) {
                out.push(Place { name: name.into(), path, kind: "cloud" });
            }
        }
    }
    if let Ok(k) = CURRENT_USER.open(r"Software\Microsoft\Windows\CurrentVersion\Lxss") {
        for id in k.keys().into_iter().flatten() {
            // Docker's own systems hold nothing for people.
            if let Some(n) = k.open(id).ok().and_then(|k| k.get_string("DistributionName").ok()).filter(|n| !n.starts_with("docker-desktop")) {
                out.push(Place { path: format!(r"\\wsl.localhost\{n}"), name: n, kind: "linux" });
            }
        }
    }
    out.push(Place { name: String::new(), path: "::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}".into(), kind: "network" });
    out
}

#[derive(Serialize)]
pub struct Pc {
    pub name: String,
    pub windows: String,
    pub cpu: String,
    pub gpu: String,
    pub memory: u64,
    pub memory_free: u64,
    /// Seconds since the start.
    pub up: u64,
}
pub fn pc() -> Pc {
    let v = LOCAL_MACHINE.open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").ok();
    let s = |n: &str| v.as_ref().and_then(|v| v.get_string(n).ok()).unwrap_or_default();
    let build = windows_version::OsVersion::current().build;
    // Windows 11 still calls itself 10 here.
    let product = s("ProductName");
    let product = if build >= 22000 { product.replace("Windows 10", "Windows 11") } else { product };
    let cpu = LOCAL_MACHINE.open(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0").and_then(|k| k.get_string("ProcessorNameString")).unwrap_or_default();
    let class = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let gpu = (0..8).filter_map(|i| LOCAL_MACHINE.open(format!("{class}\\{i:04}")).and_then(|k| k.get_string("DriverDesc")).ok()).find(|n| !n.contains("Basic") && !n.contains("Virtual")).unwrap_or_default();
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let _ = unsafe { GlobalMemoryStatusEx(&mut m) };
    Pc { name: std::env::var("COMPUTERNAME").unwrap_or_default(), windows: format!("{product} {}", s("DisplayVersion")).trim().into(), cpu: cpu.split_whitespace().collect::<Vec<_>>().join(" "), gpu, memory: m.ullTotalPhys, memory_free: m.ullAvailPhys, up: unsafe { GetTickCount64() } / 1000 }
}

#[derive(Serialize)]
pub struct Lately {
    #[serde(flatten)]
    pub item: Item,
    pub why: &'static str,
    pub when: i64,
}
/// Downloaded, edited and opened files. Reads the folders themselves, so it also works with Windows' index off.
pub fn recents(n: usize) -> Vec<Lately> {
    let end = Instant::now() + Duration::from_millis(1500);
    let mut all = vec![];
    let month = millis(Ok(SystemTime::now())) - 60 * 86_400_000;
    let downloads = known("downloads").map(PathBuf::from);
    for (id, depth) in [("downloads", 1), ("desktop", 2), ("documents", 4), ("pictures", 2), ("videos", 2), ("music", 1)] {
        let Some(root) = known(id).map(PathBuf::from) else { continue };
        let mut todo = vec![(root, 0)];
        while let Some((dir, d)) = todo.pop() {
            if Instant::now() > end {
                break;
            }
            for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
                let Ok(m) = e.metadata() else { continue };
                let name = e.file_name().to_string_lossy().into_owned();
                let a = m.file_attributes();
                if a & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0) != 0 || name.starts_with('.') {
                    continue;
                }
                if m.is_dir() {
                    // Folders of projects change by themselves all the time.
                    if d < depth && a & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 && !matches!(name.as_str(), "node_modules" | "target" | "build" | "dist") && !e.path().join(".git").exists() {
                        todo.push((e.path(), d + 1));
                    }
                    continue;
                }
                if !model::worth_showing(&name) {
                    continue;
                }
                let path = e.path().to_string_lossy().into_owned();
                let (made, edited) = (millis(m.created()), millis(m.modified()));
                let ours = downloads.as_ref().is_some_and(|r| dir.starts_with(r));
                if ours && made > month {
                    all.push(Recent { path: path.clone(), why: "downloaded", when: made });
                }
                if edited > month && (!ours || edited > made) {
                    all.push(Recent { path, why: "edited", when: edited });
                }
            }
        }
    }
    all.extend(opened().unwrap_or_default());
    model::recents(all, n)
        .into_iter()
        .filter_map(|r| {
            let p = Path::new(&r.path);
            let m = fs::metadata(p).ok().filter(|m| !m.is_dir())?;
            Some(Lately { item: describe(p, &m), why: r.why, when: r.when })
        })
        .collect()
}
/// What Windows remembers as opened. Empty when it is told not to.
fn opened() -> Res<Vec<Recent>> {
    let dir = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Recent");
    let mut l: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| Some((millis(e.metadata().ok()?.modified()), e.path().to_string_lossy().into_owned()))).filter(|e| e.1.to_lowercase().ends_with(".lnk")).collect();
    l.sort_by_key(|e| std::cmp::Reverse(e.0));
    l.truncate(60);
    shell::sta(move || {
        Ok(l.into_iter()
            .filter_map(|(when, link)| Some(Recent { path: shell::target(&link)?, why: "opened", when }))
            // Only on lettered drives; a sleeping network place would hold up the rest.
            .filter(|r| r.path.get(1..3) == Some(":\\") && model::worth_showing(r.path.rsplit('\\').next().unwrap_or("")))
            .collect())
    })
}

/// All files and folders below `dir` with every word of `q` in their names. `found` returns false to stop.
pub fn search(dir: &str, q: &str, hidden: bool, mut found: impl FnMut(Vec<Item>, bool) -> bool) {
    let words: Vec<String> = q.split_whitespace().map(model::fold).collect();
    let mut todo = std::collections::VecDeque::from([PathBuf::from(dir)]);
    let (mut some, mut last, mut count) = (vec![], Instant::now(), 0);
    while let Some(d) = todo.pop_front() {
        for e in fs::read_dir(&d).into_iter().flatten().flatten() {
            let Ok(m) = e.metadata() else { continue };
            let i = describe(&e.path(), &m);
            if i.h && !hidden {
                continue;
            }
            if m.is_dir() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 {
                todo.push_back(e.path());
            }
            let n = model::fold(&i.n);
            if words.iter().all(|w| n.contains(w)) {
                some.push(i);
                count += 1;
            }
        }
        if last.elapsed() > Duration::from_millis(120) {
            last = Instant::now();
            if !found(std::mem::take(&mut some), false) || count >= 2000 {
                break;
            }
        }
    }
    found(some, true);
}

/// Waits for changes in one folder until `stop` is set. The caller closes `stop`.
pub fn watch(path: &str, stop: HANDLE, changed: impl Fn()) {
    use windows::Win32::System::Threading::*;
    unsafe {
        let f = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_ATTRIBUTES;
        let Ok(h) = FindFirstChangeNotificationW(&HSTRING::from(path), false, f) else { return };
        while WaitForMultipleObjects(&[stop, h], false, INFINITE) == WAIT_EVENT(WAIT_OBJECT_0.0 + 1) {
            // Changes come in bursts.
            if WaitForSingleObject(stop, 150) != WAIT_TIMEOUT || FindNextChangeNotification(h).is_err() {
                break;
            }
            changed();
        }
        let _ = FindCloseChangeNotification(h);
    }
}
