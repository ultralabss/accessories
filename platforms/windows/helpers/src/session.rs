//! Programs, folders and documents that were open come back after a restart, once the user asks.
//! Nothing opens by itself. The list stays on this computer, in `session.txt` and `session.last.txt`.
use crate::{data_dir, focus, log, places, win};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
        mpsc::{channel, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Wdk::System::Threading::{NtQueryInformationProcess, PROCESSINFOCLASS},
    Win32::{
        Foundation::*,
        Storage::{EnhancedStorage::PKEY_AppUserModel_ID, FileSystem::GetDriveTypeW, Packaging::Appx::GetApplicationUserModelId},
        System::{Com::*, Diagnostics::ToolHelp::*, SystemInformation::GetTickCount, Threading::*, Variant::VARIANT},
        UI::{
            Shell::{PropertiesSystem::*, *},
            WindowsAndMessaging::*,
        },
    },
};
use windows_registry::CURRENT_USER;

/// Lasts until the user signs out, so it tells a new session from a new start of this program.
const KEY: &str = r"Software\Ultra Accessories\Helpers\Session";
const LOOK: Duration = Duration::from_secs(5);
/// Windows and the programs that start with it come first.
const OFFER: Duration = Duration::from_secs(15);
/// Another restart this soon must not lose the list that was not used yet.
const HOLD: Duration = Duration::from_secs(600);
/// Slow programs take this long to show their windows.
const PATIENCE: Duration = Duration::from_secs(45);

/// How many things can be reopened now.
pub static COUNT: AtomicUsize = AtomicUsize::new(0);
/// Windows is ending: programs close, and that is not the user's doing.
pub static ENDING: AtomicBool = AtomicBool::new(false);

pub fn message() -> u32 {
    thread_local!(static ID: u32 = unsafe { RegisterWindowMessageW(w!("UltraAccessories.Reopen")) });
    ID.with(|i| *i)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Kind {
    /// A program by its path.
    Exe,
    /// A program from the Store by its name in Windows.
    App,
    /// A folder in Windows' File Explorer.
    Folder,
    /// Our own file manager.
    Files,
}
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Item {
    kind: Kind,
    what: String,
    /// The documents it was started with.
    docs: Vec<String>,
}
#[derive(Clone, PartialEq, Debug)]
struct Window {
    item: Item,
    normal: [i32; 4],
    zoomed: bool,
    iconic: bool,
}
#[derive(Clone, PartialEq, Default, Debug)]
struct List {
    screens: String,
    windows: Vec<Window>,
}

impl List {
    fn write(&self) -> String {
        let mut s = format!("{}\n", self.screens);
        for w in &self.windows {
            let k = match w.item.kind {
                Kind::Exe => "exe",
                Kind::App => "app",
                Kind::Folder => "folder",
                Kind::Files => "files",
            };
            let [l, t, r, b] = w.normal;
            s += &format!("{k}\t{l} {t} {r} {b} {} {}\t{}", w.zoomed as u8, w.iconic as u8, w.item.what);
            for d in &w.item.docs {
                s += "\t";
                s += d;
            }
            s += "\n";
        }
        s
    }
    fn read(s: &str) -> List {
        let mut l = s.lines();
        let screens = l.next().unwrap_or_default().to_string();
        let window = |l: &str| {
            let mut p = l.split('\t');
            let kind = match p.next()? {
                "exe" => Kind::Exe,
                "app" => Kind::App,
                "folder" => Kind::Folder,
                "files" => Kind::Files,
                _ => return None,
            };
            let n: Vec<i32> = p.next()?.split(' ').map_while(|n| n.parse().ok()).collect();
            let [l, t, r, b, zoomed, iconic] = n[..] else { return None };
            Some(Window { item: Item { kind, what: p.next()?.into(), docs: p.map(String::from).collect() }, normal: [l, t, r, b], zoomed: zoomed == 1, iconic: iconic == 1 })
        };
        List { screens, windows: l.filter_map(window).collect() }
    }
}

fn name(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}
/// What is not there any more, each thing once.
fn missing(last: &List, open: &HashSet<Item>, running: &HashSet<String>) -> Vec<Item> {
    let mut seen = HashSet::new();
    last.windows
        .iter()
        .map(|w| &w.item)
        .filter(|i| seen.insert(*i) && !open.contains(*i))
        // A program without a window may wait in the tray. Its folder can change with an update.
        .filter(|i| i.kind != Kind::Exe || !i.docs.is_empty() || !running.contains(name(&i.what)))
        .cloned()
        .collect()
}

/// Opening one of these would run something again instead of showing it.
fn runs(doc: &str) -> bool {
    let e = Path::new(doc).extension().unwrap_or_default().to_string_lossy().to_lowercase();
    matches!(e.as_str(), "exe" | "com" | "scr" | "bat" | "cmd" | "ps1" | "psm1" | "vbs" | "vbe" | "js" | "jse" | "mjs" | "wsf" | "py" | "pyw" | "rb" | "pl" | "sh" | "jar" | "msi" | "msp" | "msix" | "appx" | "reg" | "lnk" | "url" | "hta" | "ahk" | "dll" | "cpl" | "msc")
}
/// Installers and what lives only for a while.
fn passing(path: &str) -> bool {
    let n = name(path);
    path.contains("\\temp\\") || n == "msiexec.exe" || ["setup", "install", "unins"].iter().any(|t| n.contains(t))
}
/// Asking for a file on a network that is away can take half a minute, so only disks inside count.
fn on_disk(p: &str) -> bool {
    let b = p.as_bytes();
    b.len() > 2 && b[0].is_ascii_alphabetic() && &b[1..3] == b":\\" && unsafe { GetDriveTypeW(&HSTRING::from(&p[..3])) } == 3
}

struct Process(HANDLE);
impl Process {
    fn open(pid: u32) -> Option<Process> {
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok().map(Process)
    }
    /// Windows does not show the token of a program with administrator rights to others.
    fn ours(&self) -> bool {
        let mut t = HANDLE::default();
        unsafe { OpenProcessToken(self.0, windows::Win32::Security::TOKEN_QUERY, &mut t).map(|_| CloseHandle(t)).is_ok() }
    }
    fn app(&self) -> Option<String> {
        // Wine ends the program that asks.
        if cfg!(feature = "poll") {
            return None;
        }
        let mut b = [0u16; 256];
        let mut n = b.len() as u32;
        let ok = unsafe { GetApplicationUserModelId(self.0, &mut n, Some(PWSTR(b.as_mut_ptr()))) } == ERROR_SUCCESS;
        (ok && n > 1).then(|| String::from_utf16_lossy(&b[..n as usize - 1]))
    }
    /// What it was started with, without the program itself.
    fn args(&self) -> Vec<String> {
        // ProcessCommandLineInformation: a UNICODE_STRING with its text behind it.
        let mut b = vec![0u64; 8200];
        let mut n = 0;
        unsafe {
            if NtQueryInformationProcess(self.0, PROCESSINFOCLASS(60), b.as_mut_ptr() as _, (b.len() * 8) as u32, &mut n).is_err() {
                return vec![];
            }
            let s = &*(b.as_ptr() as *const UNICODE_STRING);
            if s.Buffer.is_null() || s.Length == 0 {
                return vec![];
            }
            let line = HSTRING::from_wide(std::slice::from_raw_parts(s.Buffer.0, s.Length as usize / 2));
            let mut n = 0;
            let v = CommandLineToArgvW(&line, &mut n);
            if v.is_null() {
                return vec![];
            }
            let l = (1..n as usize).filter_map(|i| (*v.add(i)).to_string().ok()).collect();
            let _ = LocalFree(Some(HLOCAL(v as _)));
            l
        }
    }
}
impl Drop for Process {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// The app inside a frame that Windows draws for it.
fn framed(h: isize) -> Option<String> {
    unsafe {
        let s: IPropertyStore = SHGetPropertyStoreForWindow(win::hwnd(h)).ok()?;
        let v = s.GetValue(&PKEY_AppUserModel_ID).ok()?.to_string();
        (!v.is_empty()).then_some(v)
    }
}
/// Folders by the window they are in; tabs share one.
fn folders() -> Result<Vec<(isize, String)>> {
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        let mut v = vec![];
        for i in 0..all.Count()? {
            let Ok(b) = all.Item(&VARIANT::from(i)).and_then(|d| d.cast::<IWebBrowserApp>()) else { continue };
            let (Ok(h), Ok(url)) = (b.HWND(), b.LocationURL()) else { continue };
            let (mut p, mut n) = ([0u16; 2048], 2048);
            if url.is_empty() || PathCreateFromUrlW(&HSTRING::from(url.to_string()), PWSTR(p.as_mut_ptr()), &mut n, 0).is_err() {
                continue;
            }
            v.push((h.0 as isize, String::from_utf16_lossy(&p[..n as usize])));
        }
        Ok(v)
    }
}
/// Names of all running programs.
fn running() -> HashSet<String> {
    let mut v = HashSet::new();
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(s, &mut e).is_ok();
        while ok {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            v.insert(String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase());
            ok = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    v
}

#[derive(Default)]
struct Eyes {
    /// What a process is does not change.
    known: HashMap<u32, Option<Item>>,
    before: HashMap<isize, Vec<Window>>,
}
impl Eyes {
    fn item(&mut self, h: isize) -> Option<Item> {
        let pid = win::owner(h).1;
        if let Some(i) = self.known.get(&pid) {
            return i.clone();
        }
        let plain = |kind, what| Item { kind, what, docs: vec![] };
        let path = win::path(pid)?;
        if name(&path) == "applicationframehost.exe" {
            return framed(h).map(|a| plain(Kind::App, a));
        }
        let find = || {
            let p = Process::open(pid)?;
            if !p.ours() || passing(&path) || win::guarded(&path) {
                return None;
            }
            let args = p.args();
            if std::env::current_exe().is_ok_and(|e| e.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase() == name(&path))) {
                return args.first().is_some_and(|a| a == "--files").then(|| plain(Kind::Files, String::new()));
            }
            if let Some(a) = p.app() {
                return Some(plain(Kind::App, a));
            }
            let docs: Vec<String> = args.into_iter().filter(|a| !a.contains('\t') && on_disk(a) && Path::new(a).exists()).collect();
            if docs.iter().any(|d| runs(d)) {
                return None;
            }
            Some(Item { docs, ..plain(Kind::Exe, path.clone()) })
        };
        let i = find();
        self.known.insert(pid, i.clone());
        i
    }
    fn look(&mut self) -> List {
        let all: Vec<isize> = win::programs().into_iter().filter(|h| unsafe { GetWindow(win::hwnd(*h), GW_OWNER) }.is_err()).collect();
        let explorer = all.iter().any(|h| win::class(*h) == "CabinetWClass");
        let folders = if explorer { folders().unwrap_or_default() } else { vec![] };
        let mut now = HashMap::new();
        let mut list = List { screens: format!("{:?}", places::screens()), windows: vec![] };
        for &h in &all {
            let v = if win::full(h) {
                // A game never was a window; a video was one a moment ago.
                self.before.remove(&h).unwrap_or_default()
            } else if let Some(p) = places::placement(h) {
                let r = p.rcNormalPosition;
                let w = |item| Window { item, normal: [r.left, r.top, r.right, r.bottom], zoomed: win::zoomed(h), iconic: win::iconic(h) };
                if win::class(h) == "CabinetWClass" {
                    folders.iter().filter(|f| f.0 == h).map(|f| w(Item { kind: Kind::Folder, what: f.1.clone(), docs: vec![] })).collect()
                } else {
                    self.item(h).filter(|i| name(&i.what) != "explorer.exe").map(w).into_iter().collect()
                }
            } else {
                vec![]
            };
            list.windows.extend(v.iter().cloned());
            now.insert(h, v);
        }
        self.before = now;
        let pids: HashSet<u32> = all.iter().map(|h| win::owner(*h).1).collect();
        self.known.retain(|p, _| pids.contains(p));
        list
    }
}

/// The text for `ShellExecute`: what to open and with what.
fn command(i: &Item) -> Option<(String, String)> {
    let quoted = i.docs.iter().filter(|d| Path::new(d).exists()).map(|d| format!("\"{}\"", d.trim_end_matches('\\'))).collect::<Vec<_>>().join(" ");
    match i.kind {
        Kind::App => Some((format!(r"shell:AppsFolder\{}", i.what), String::new())),
        Kind::Folder => (!on_disk(&i.what) || Path::new(&i.what).is_dir()).then(|| (i.what.clone(), String::new())),
        Kind::Files => Some((std::env::current_exe().ok()?.to_string_lossy().into_owned(), "--files".into())),
        Kind::Exe => {
            let p = Path::new(&i.what);
            // Discord and others live in a folder for each version, with their updater above it.
            let update = p.parent().filter(|d| d.file_name().is_some_and(|n| n.to_string_lossy().starts_with("app-"))).and_then(Path::parent).map(|d| d.join("update.exe")).filter(|u| u.exists());
            match update {
                Some(u) => Some((u.to_string_lossy().into_owned(), format!("--processStart {}", name(&i.what)))),
                None => p.exists().then(|| (i.what.clone(), quoted)),
            }
        }
    }
}
fn launch(i: &Item) -> bool {
    let Some((file, args)) = command(i) else { return false };
    let dir = if i.kind == Kind::Exe { Path::new(&file).parent().map(PathBuf::from).unwrap_or_default() } else { PathBuf::new() };
    let (f, a, d) = (HSTRING::from(&file), HSTRING::from(&args), HSTRING::from(dir.as_os_str()));
    let mut e = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI, lpFile: PCWSTR(f.as_ptr()), lpParameters: PCWSTR(a.as_ptr()), lpDirectory: PCWSTR(d.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
    unsafe { ShellExecuteExW(&mut e) }.inspect_err(|e| log(&format!("{} was not reopened: {e}", name(&i.what)))).is_ok()
}
fn put(h: isize, w: &Window) {
    if let Some(mut p) = places::placement(h) {
        let [left, top, right, bottom] = w.normal;
        p.rcNormalPosition = RECT { left, top, right, bottom };
        p.flags |= WPF_ASYNCWINDOWPLACEMENT;
        p.showCmd = if w.iconic { SW_SHOWMINNOACTIVE } else if w.zoomed { SW_SHOWMAXIMIZED } else { SW_SHOWNOACTIVATE }.0 as u32;
        if unsafe { SetWindowPlacement(win::hwnd(h), &p) }.is_err() && !w.iconic && !w.zoomed {
            let _ = unsafe { SetWindowPos(win::hwnd(h), None, left, top, right - left, bottom - top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
        }
    }
}

/// Opens what is missing and puts the new windows where they were.
fn reopen(last: &List, eyes: &mut Eyes) {
    let open = eyes.look();
    let mut known: HashSet<isize> = eyes.before.keys().copied().collect();
    let items = missing(last, &open.windows.into_iter().map(|w| w.item).collect(), &running());
    let mut left: Vec<&Window> = last.windows.iter().filter(|w| items.contains(&w.item)).collect();
    let n = items.iter().filter(|i| {
        let ok = launch(i);
        std::thread::sleep(Duration::from_millis(300));
        ok
    });
    log(&format!("{} of {} reopened", n.count(), items.len()));
    if open.screens != last.screens {
        return;
    }
    // Two looks for each: programs also move their windows right after showing them.
    let mut again: Vec<(isize, &Window)> = vec![];
    let end = Instant::now() + PATIENCE;
    while (!left.is_empty() || !again.is_empty()) && Instant::now() < end && !ENDING.load(SeqCst) {
        std::thread::sleep(Duration::from_millis(700));
        for (h, w) in again.drain(..) {
            put(h, w);
        }
        eyes.look();
        for (h, v) in &eyes.before {
            let Some(now) = v.first().filter(|_| !known.contains(h)) else { continue };
            // A program can open its documents in a process of its own.
            let same = |w: &&Window| w.item == now.item;
            let near = |w: &&Window| w.item.kind == now.item.kind && name(&w.item.what) == name(&now.item.what);
            if let Some(i) = left.iter().position(same).or_else(|| left.iter().position(near)) {
                let w = left.remove(i);
                put(*h, w);
                again.push((*h, w));
            }
        }
        known.extend(eyes.before.keys());
    }
}

fn load(p: &Path) -> List {
    std::fs::read_to_string(p).map(|s| List::read(&s)).unwrap_or_default()
}
fn save(p: &Path, l: &List) {
    let t = p.with_extension("new");
    if let Err(e) = std::fs::write(&t, l.write()).and_then(|_| std::fs::rename(&t, p)) {
        log(&format!("session: {e}"));
    }
}
fn paths() -> (PathBuf, PathBuf) {
    (data_dir().join("session.txt"), data_dir().join("session.last.txt"))
}
/// Whether the user has signed in since the last time; then the list becomes the last one.
fn turn(key: &str, now: &Path, last: &Path) -> bool {
    if CURRENT_USER.open(key).is_ok() {
        return false;
    }
    if let Err(e) = CURRENT_USER.create(key.rsplit_once('\\').map_or(key, |k| k.0)).and_then(|_| CURRENT_USER.options().read().write().create().volatile().open(key)) {
        log(&format!("session: {e}"));
        return false;
    }
    // Without a new list the sign-in before was too short, and the older one still counts.
    let _ = std::fs::rename(now, last);
    true
}

/// The island offers `n` things, or takes its offer away.
fn tell(n: usize) {
    unsafe {
        if let Ok(h) = FindWindowW(w!("UltraIslandInput"), None) {
            let _ = PostMessageW(Some(h), message(), WPARAM(n), LPARAM(0));
        }
    }
}

fn run(rx: std::sync::mpsc::Receiver<()>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let (path, old) = paths();
    let fresh = turn(KEY, &path, &old);
    let last = load(&old);
    let begin = Instant::now();
    let mut offer = (fresh && !last.windows.is_empty()).then_some(begin + OFFER);
    let mut hold = offer.map(|_| begin + HOLD);
    let mut eyes = Eyes::default();
    let (mut seen, mut saved) = (List::default(), List::default());
    let mut first = true;
    loop {
        let wait = if std::mem::take(&mut first) { Duration::ZERO } else { LOOK };
        match rx.recv_timeout(wait) {
            Ok(()) => {
                COUNT.store(0, SeqCst);
                (offer, hold) = (None, None);
                tell(0);
                reopen(&last, &mut eyes);
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
        let now = Instant::now();
        if offer.is_none() && hold.is_none() && seen == saved && saved != List::default() && unsafe { GetTickCount() }.wrapping_sub(focus::last_input()) > 60_000 {
            continue;
        }
        let l = eyes.look();
        if ENDING.load(SeqCst) {
            continue;
        }
        if !last.windows.is_empty() {
            let open = l.windows.iter().map(|w| w.item.clone()).collect();
            let n = missing(&last, &open, &running()).iter().filter(|i| command(i).is_some()).count();
            COUNT.store(n, SeqCst);
            if offer.is_some_and(|t| now >= t) {
                offer = None;
                if n > 0 {
                    tell(n);
                }
            }
        }
        // Something seen twice is no program just being closed together with all others.
        if l == seen && l != saved && hold.is_none_or(|t| now >= t) {
            save(&path, &l);
            saved = l;
        } else {
            seen = l;
        }
    }
}

pub fn start() -> Sender<()> {
    ENDING.store(false, SeqCst);
    let (tx, rx) = channel();
    std::thread::spawn(move || run(rx));
    tx
}
/// The user ends the program: what happens after that is not known, so there is nothing to offer.
pub fn quit() {
    ENDING.store(true, SeqCst);
    let (path, _) = paths();
    if path.exists() {
        save(&path, &List::default());
    }
}
/// Turned off: the lists go away.
pub fn forget() {
    COUNT.store(0, SeqCst);
    let (a, b) = paths();
    for p in [a, b] {
        let _ = std::fs::remove_file(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(kind: Kind, what: &str, docs: &[&str]) -> Window {
        Window { item: Item { kind, what: what.into(), docs: docs.iter().map(|d| d.to_string()).collect() }, normal: [-5, 10, 800, 600], zoomed: true, iconic: false }
    }

    #[test]
    fn a_list_survives_the_file() {
        let l = List { screens: "[(\"\\\\\\\\.\\\\DISPLAY1\", 96)]".into(), windows: vec![w(Kind::Exe, r"c:\a b\x.exe", &[r"C:\Môj súbor.txt", r"C:\b.txt"]), w(Kind::Files, "", &[]), w(Kind::App, "A_b!App", &[]), w(Kind::Folder, r"C:\", &[])] };
        assert_eq!(List::read(&l.write()), l);
        assert_eq!(List::read("x\nnonsense\nexe\t1 2 3\tc\n").windows, []);
        assert_eq!(List::read(""), List::default());
    }

    #[test]
    fn only_what_is_missing() {
        let last = List { screens: String::new(), windows: vec![w(Kind::Exe, r"c:\app-1\chat.exe", &[]), w(Kind::Exe, r"c:\edit.exe", &[r"C:\a.txt"]), w(Kind::Folder, r"C:\x", &[]), w(Kind::Folder, r"C:\x", &[]), w(Kind::App, "Mail", &[])] };
        let all = missing(&last, &HashSet::new(), &HashSet::new());
        assert_eq!(all.len(), 4);
        // Updated meanwhile and waiting in the tray; the editor runs, but without the document.
        let run = ["chat.exe".to_string(), "edit.exe".to_string()].into();
        let m = missing(&last, &[last.windows[4].item.clone()].into(), &run);
        assert_eq!(m, [last.windows[1].item.clone(), last.windows[2].item.clone()]);
    }

    #[test]
    fn nothing_runs_twice() {
        assert!(runs(r"C:\a.PS1") && runs(r"C:\x.py") && !runs(r"C:\a.docx") && !runs(r"C:\folder"));
        assert!(passing(r"c:\users\x\appdata\local\temp\a.exe") && passing(r"c:\vlc-setup.exe") && !passing(r"c:\windows\notepad.exe"));
    }

    #[test]
    fn reads_its_own_arguments() {
        let p = Process::open(std::process::id()).unwrap();
        assert!(p.ours());
        // Wine does not tell them.
        let wine = unsafe { windows::Win32::System::LibraryLoader::GetProcAddress(windows::Win32::System::LibraryLoader::GetModuleHandleW(w!("ntdll")).unwrap(), s!("wine_get_version")) }.is_some();
        assert_eq!(p.args(), if wine { vec![] } else { std::env::args().skip(1).collect::<Vec<_>>() });
    }

    #[test]
    fn a_sign_in_turns_the_list() {
        let d = std::env::temp_dir().join(format!("ultra-session-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (now, last) = (d.join("a.txt"), d.join("b.txt"));
        let key = format!(r"Software\Ultra Accessories Test {}\Session", std::process::id());
        let l = List { screens: "s".into(), windows: vec![w(Kind::Folder, r"C:\", &[])] };
        save(&now, &l);
        assert!(turn(&key, &now, &last));
        assert_eq!(load(&last), l);
        // Started again in the same session.
        assert!(!turn(&key, &now, &last));
        // Signed in again before anything was noted.
        CURRENT_USER.remove_tree(&key).unwrap();
        assert!(turn(&key, &now, &last));
        assert_eq!(load(&last), l);
        CURRENT_USER.remove_tree(key.rsplit_once('\\').unwrap().0).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
    }
}
