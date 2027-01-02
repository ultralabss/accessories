//! Running and pinned programs: which windows belong to which, their names, icons and starting.
/// Which files our viewer opens. Here, because the switcher uses this file too.
#[path = "../../viewer/src/types.rs"]
mod viewer;
#[path = "../../text/src/types.rs"]
mod text;
#[path = "../../ui/own.rs"]
pub mod own;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        mpsc::{channel, Sender},
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*, Imaging::*},
        Storage::{FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL}, Packaging::Appx::GetApplicationUserModelId},
        System::{Com::{StructuredStorage::PropVariantToStringAlloc, *}, Registry::*, Threading::*},
        UI::{Controls::{IImageList, ILD_TRANSPARENT}, Input::KeyboardAndMouse::{IsWindowEnabled, SendInput, INPUT, INPUT_MOUSE}, Shell::{PropertiesSystem::*, *}, WindowsAndMessaging::*},
    },
};

const PKEY_AUMID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };
const PKEY_DESCRIPTION: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x0cef7d53_fa64_11d1_a203_0000f81fedee), pid: 3 };

/// Our own file manager opens in place of the Explorer. Set with the settings.
pub static OWN_FILES: AtomicBool = AtomicBool::new(false);
/// Whether this exe has the file manager inside, which the bar alone has not.
pub fn has_files() -> bool {
    std::env::current_exe().is_ok_and(|e| !e.file_stem().is_some_and(|s| s.eq_ignore_ascii_case("UltraBar")))
}
const EXPLORER: &str = "Microsoft.Windows.Explorer";
fn explorer() -> String {
    format!("{}\\explorer.exe", std::env::var("WINDIR").unwrap_or(r"C:\Windows".into()))
}
fn is_explorer(what: &str) -> bool {
    what.rsplit('\\').next().is_some_and(|f| f.eq_ignore_ascii_case("explorer.exe"))
}
/// Whether an exe is our program, in any version: a window opened by the one before stays open after an
/// update, and later windows join it there, so its folder is not that of the dock.
fn ours(exe: &str) -> bool {
    let name = |p: &str| p.rsplit('\\').next().unwrap_or_default().to_lowercase();
    let it = name(exe);
    has_files() && (it.starts_with("ultraaccessories") && it.ends_with(".exe") || std::env::current_exe().is_ok_and(|me| name(&me.to_string_lossy()) == it))
}
/// The part of our program a process runs, such as `--files`, empty without one. `None` if Windows does not tell.
fn part(p: HANDLE) -> Option<String> {
    #[link(name = "ntdll")]
    extern "system" {
        fn NtQueryInformationProcess(p: HANDLE, what: u32, to: *mut core::ffi::c_void, size: u32, got: *mut u32) -> i32;
    }
    // The command line: its length and address, then the text itself.
    let (mut b, mut n) = (vec![0u64; 512], 0);
    if unsafe { NtQueryInformationProcess(p, 60, b.as_mut_ptr() as _, 4096, &mut n) } < 0 {
        return None;
    }
    let len = (b[0] as u16 / 2) as usize;
    let text: Vec<u16> = b[2..].iter().flat_map(|v| (0..4).map(move |i| (v >> (16 * i)) as u16)).take(len).collect();
    Some(second(&String::from_utf16_lossy(&text)).unwrap_or_default())
}
/// The first argument after the program, which may be in quotes.
fn second(line: &str) -> Option<String> {
    let line = line.trim_start();
    let rest = match line.strip_prefix('"') {
        Some(l) => l.split_once('"')?.1,
        None => line.split_once(' ')?.1,
    };
    rest.split_whitespace().next().map(|a| a.trim_matches('"').to_string())
}

/// What a program is recognised by.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Ident {
    pub aumid: Option<String>,
    pub exe: String,
    /// What the exe says it is, for windows only.
    pub about: String,
}
impl Ident {
    /// One of our own programs, `key` as in `own.rs`.
    fn own(key: &str) -> Ident {
        Ident { aumid: Some(format!("own:{key}")), ..Default::default() }
    }
    /// Two different application ids are two programs even when they share an exe, such as web apps in a browser.
    pub fn same(&self, o: &Ident) -> bool {
        if self.version_of(&o.exe) || o.version_of(&self.exe) {
            return true;
        }
        match (&self.aumid, &o.aumid) {
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
            _ => !self.exe.is_empty() && self.exe.to_lowercase() == o.exe.to_lowercase(),
        }
    }
    /// Programs such as Discord start through a small exe, or Update.exe, and run from a folder
    /// beside it that changes with every version: `Discord\\app-1.0.9\\Discord.exe`.
    fn version_of(&self, start: &str) -> bool {
        let (run, start) = (self.exe.to_lowercase(), start.to_lowercase());
        let (Some((dir, name)), Some((home, first))) = (run.rsplit_once('\\'), start.rsplit_once('\\')) else { return false };
        let below = dir.strip_prefix(home).and_then(|r| r.strip_prefix('\\'));
        below.is_some_and(|v| {
            let v = v.strip_prefix("app-").unwrap_or(v);
            v.starts_with(|c: char| c.is_ascii_digit()) && !v.contains('\\') && (name == first || first == "update.exe")
        })
    }
    /// What the shell can open and draw an icon for.
    fn source(&self) -> String {
        match &self.aumid {
            Some(a) if a.starts_with("own:") => a.clone(),
            Some(a) if self.exe.is_empty() || a.contains('!') => format!("shell:AppsFolder\\{a}"),
            _ => self.exe.clone(),
        }
    }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct App {
    pub id: Ident,
    /// Shortcut, exe or `shell:AppsFolder\…`; starts it and gives the icon.
    pub open: String,
    pub name: String,
    pub pinned: bool,
    pub windows: Vec<isize>,
}

impl App {
    pub fn is_explorer(&self) -> bool {
        self.id.aumid.as_deref() == Some(EXPLORER) || is_explorer(&self.id.exe)
    }
    pub fn own(&self) -> Option<&'static own::Own> {
        own::get(self.id.aumid.as_deref()?)
    }
    /// A pinned launcher whose program runs from a folder below its own under the same name.
    fn starts(&self, o: &Ident) -> bool {
        let (run, start) = (o.exe.to_lowercase(), self.id.exe.to_lowercase());
        let Some((home, _)) = start.rsplit_once('\\') else { return false };
        // Not from a folder many programs share, such as C:\Program Files.
        self.pinned && home.matches('\\').count() >= 2 && run != start && run.strip_prefix(home).is_some_and(|r| r.starts_with('\\')) && !o.about.is_empty() && o.about.eq_ignore_ascii_case(&self.name)
    }
}

fn pins_path() -> PathBuf {
    crate::data_dir().join("dock.txt")
}
fn write_pins(apps: &[App]) -> String {
    let mut kept: Vec<App> = apps.iter().filter(|a| a.pinned).cloned().collect();
    // Our file manager is noted as the Explorer it stands in for, which older versions know as well.
    stand_in(&mut kept, false);
    kept.iter().map(|a| format!("{}\t{}\t{}\t{}\n", a.name, a.open, a.id.aumid.as_deref().unwrap_or(""), a.id.exe)).collect()
}
fn read_pins(s: &str) -> Vec<App> {
    s.lines()
        .filter_map(|l| {
            let mut p = l.split('\t');
            let (name, open, aumid, exe) = (p.next()?, p.next()?, p.next()?, p.next()?);
            (!open.is_empty()).then(|| App { id: Ident { aumid: Some(aumid.to_string()).filter(|a| !a.is_empty()), exe: exe.into(), ..Default::default() }, open: open.into(), name: name.into(), pinned: true, windows: vec![] })
        })
        .collect()
}

fn property(s: &IPropertyStore, key: &PROPERTYKEY) -> Option<String> {
    unsafe {
        let v = s.GetValue(key).ok()?;
        let p = PropVariantToStringAlloc(&v).ok()?;
        let t = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        t.filter(|t| !t.is_empty())
    }
}

/// The programs pinned to the Windows taskbar, as far as they are shortcuts.
fn windows_pins() -> Vec<App> {
    let dir = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
    let mut files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))).collect();
    files.sort_by_key(|p| p.metadata().and_then(|m| m.created()).ok());
    let one = |p: &PathBuf| -> Result<App> {
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.cast::<IPersistFile>()?.Load(&HSTRING::from(p.as_os_str()), STGM_READ)?;
            let mut b = [0u16; 1024];
            let _ = link.GetPath(&mut b, std::ptr::null_mut(), 0);
            let exe = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
            let aumid = link.cast::<IPropertyStore>().ok().and_then(|s| property(&s, &PKEY_AUMID));
            Ok(App { id: Ident { aumid, exe, ..Default::default() }, open: p.to_string_lossy().into(), name: p.file_stem().unwrap_or_default().to_string_lossy().into(), pinned: true, windows: vec![] })
        }
    };
    let mut list = vec![App { id: Ident { aumid: Some(EXPLORER.into()), exe: explorer(), ..Default::default() }, ..Default::default() }];
    list[0].open = list[0].id.exe.clone();
    list[0].name = if crate::slovak() { "Prieskumník" } else { "File Explorer" }.into();
    list[0].pinned = true;
    for a in files.iter().filter_map(|p| one(p).ok()) {
        if !list.iter().any(|b| b.id.same(&a.id)) {
            list.push(a);
        }
    }
    list
}

/// Whether a window belongs on a taskbar.
pub fn is_app(h: HWND) -> bool {
    unsafe {
        let style = GetWindowLongW(h, GWL_STYLE) as u32;
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        if !IsWindowVisible(h).as_bool() || style & WS_CHILD.0 != 0 {
            return false;
        }
        let listed = ex & WS_EX_APPWINDOW.0 != 0;
        if !listed && (ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE).0 != 0 || GetWindow(h, GW_OWNER).is_ok_and(|o| IsWindowVisible(o).as_bool())) {
            return false;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        cloaked == 0 && GetWindowTextLengthW(h) > 0
    }
}

pub fn title(h: isize) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetWindowTextW(HWND(h as _), &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

/// File name of the program behind a window, for the log.
pub fn program(h: isize) -> String {
    let (mut pid, mut b, mut n) = (0, [0u16; 1024], 1024);
    unsafe {
        GetWindowThreadProcessId(HWND(h as _), Some(&mut pid));
        if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_err() {
                n = 0;
            }
            let _ = CloseHandle(p);
        } else {
            n = 0;
        }
    }
    String::from_utf16_lossy(&b[..n as usize]).rsplit('\\').next().unwrap_or_default().to_string()
}

fn identify(h: HWND) -> Ident {
    unsafe {
        // Wine does not tell the command line, so there a title such as `own:tasks` stands for it.
        #[cfg(feature = "shots")]
        if let Some(o) = own::get(&title(h.0 as isize)) {
            return Ident::own(o.key);
        }
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let mut id = Ident { aumid: SHGetPropertyStoreForWindow::<IPropertyStore>(h).ok().and_then(|s| property(&s, &PKEY_AUMID)), ..Default::default() };
        if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let (mut b, mut n) = ([0u16; 1024], 1024);
            if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok() {
                id.exe = String::from_utf16_lossy(&b[..n as usize]);
            }
            if ours(&id.exe) {
                let part = part(p);
                let _ = CloseHandle(p);
                // The program as a whole is no place in the dock: what has no name of its own belongs to the settings.
                return Ident::own(part.as_deref().and_then(own::of).map_or_else(|| {
                    crate::log(&format!("a window of ours without a name: {part:?}"));
                    "settings"
                }, |o| o.key));
            }
            let mut n = 512;
            // Wine, where the test build runs, does not have this function.
            if !cfg!(feature = "shots") && id.aumid.is_none() && GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr()))) == ERROR_SUCCESS {
                id.aumid = Some(String::from_utf16_lossy(&b[..n.saturating_sub(1) as usize]));
            }
            let _ = CloseHandle(p);
        }
        // Store apps share one host process, which says nothing about them.
        if id.aumid.is_some() && id.exe.to_lowercase().ends_with("\\applicationframehost.exe") {
            id.exe.clear();
        } else if !id.exe.is_empty() {
            id.about = describe(&id.exe, true).unwrap_or_default();
        }
        id
    }
}

pub(crate) fn describe(source: &str, exe: bool) -> Option<String> {
    unsafe {
        let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(source), None).ok()?;
        let s = if exe { i.GetString(&PKEY_DESCRIPTION).ok()? } else { i.GetDisplayName(SIGDN_NORMALDISPLAY).ok()? };
        let t = s.to_string().ok();
        CoTaskMemFree(Some(s.0 as _));
        t.map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
    }
}

/// Pinned programs in their order, then the others in the order they were opened.
pub struct Apps {
    pub list: Vec<App>,
    known: HashMap<isize, (u32, Ident)>,
}

impl Apps {
    /// Only what runs, without the pinned ones and without the file they are kept in.
    pub fn none() -> Apps {
        Apps { list: vec![], known: Default::default() }
    }
    pub fn load() -> Apps {
        let mut list = match std::fs::read_to_string(pins_path()) {
            Ok(s) => read_pins(&s),
            Err(_) => windows_pins(),
        };
        // Kept before our programs had names: the exe of some version, whichever part it was.
        for a in list.iter_mut().filter(|a| a.own().is_none() && ours(&a.id.exe)) {
            a.id = Ident::own("settings");
            a.open = a.id.source();
            a.name.clear();
        }
        let mut seen: Vec<String> = vec![];
        list.retain(|a| a.own().is_none_or(|o| !seen.contains(&o.key.to_string()) && { seen.push(o.key.into()); true }));
        stand_in(&mut list, OWN_FILES.load(Ordering::Relaxed));
        let a = Apps { list, known: Default::default() };
        a.save();
        a
    }
    pub fn save(&self) {
        let new = write_pins(&self.list);
        if std::fs::read_to_string(pins_path()).ok().as_deref() != Some(&new) {
            if let Err(e) = std::fs::write(pins_path(), new) {
                crate::log(&format!("dock.txt: {e}"));
            }
        }
    }

    /// Reads the open windows again. True when the dock has to change.
    pub fn refresh(&mut self) -> bool {
        extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
            if is_app(h) {
                unsafe { &mut *(l.0 as *mut Vec<isize>) }.push(h.0 as isize);
            }
            true.into()
        }
        let mut now: Vec<isize> = vec![];
        let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut now as *mut _ as isize)) };
        let mut found = vec![];
        for h in now {
            let pid = {
                let mut p = 0;
                unsafe { GetWindowThreadProcessId(HWND(h as _), Some(&mut p)) };
                p
            };
            // Handles are reused, so the process has to match too.
            if self.known.get(&h).is_none_or(|k| k.0 != pid) {
                self.known.insert(h, (pid, identify(HWND(h as _))));
            }
            found.push((h, self.known[&h].1.clone()));
        }
        self.known.retain(|h, _| found.iter().any(|f| f.0 == *h));
        let old = self.list.clone();
        stand_in(&mut self.list, OWN_FILES.load(Ordering::Relaxed));
        merge(&mut self.list, found);
        for a in self.list.iter_mut() {
            if let Some(o) = a.own() {
                // Also after the language has changed.
                let name = if crate::slovak() { o.sk } else { o.en };
                if a.name != name {
                    a.name = name.into();
                }
            }
            if !a.name.is_empty() {
                continue;
            }
            let src = a.id.source();
            let stem = || std::path::Path::new(&a.id.exe).file_stem().map(|s| s.to_string_lossy().to_string());
            a.name = describe(&src, !src.starts_with("shell:")).or_else(stem).unwrap_or_else(|| a.windows.first().map_or(String::new(), |h| title(*h)));
        }
        old != self.list
    }
}

/// The Explorer kept in the dock is our file manager while that opens in its place, and the Explorer again after. Its
/// windows go to the one they belong to with the next `merge`.
fn stand_in(list: &mut Vec<App>, ours: bool) {
    let files = Ident::own("files");
    let (from, to) = if ours { (Ident { aumid: Some(EXPLORER.into()), exe: explorer(), ..Default::default() }, files) } else { (files, Ident { aumid: Some(EXPLORER.into()), exe: explorer(), ..Default::default() }) };
    let Some(n) = list.iter().position(|a| a.pinned && (a.id.same(&from) || ours && a.is_explorer())) else { return };
    list[n] = App { open: to.source(), id: to.clone(), pinned: true, ..Default::default() };
    if !ours {
        list[n].open = explorer();
        list[n].name = if crate::slovak() { "Prieskumník" } else { "File Explorer" }.into();
    }
    // One that is open is at a place of its own so far.
    let mut k = 0;
    list.retain(|a| {
        k += 1;
        k - 1 == n || !a.id.same(&to)
    });
}

/// Sorts windows into the list: known windows keep their order, new ones go last.
fn merge(list: &mut Vec<App>, found: Vec<(isize, Ident)>) {
    for a in list.iter_mut() {
        a.windows.retain(|w| found.iter().any(|f| f.0 == *w));
    }
    for (h, id) in found {
        if list.iter().any(|a| a.windows.contains(&h)) {
            continue;
        }
        let n = list.iter().position(|a| a.id.same(&id)).or_else(|| list.iter().position(|a| a.starts(&id)));
        match n.map(|n| &mut list[n]) {
            Some(a) => a.windows.push(h),
            None => list.push(App { open: id.source(), id, windows: vec![h], ..Default::default() }),
        }
    }
    list.retain(|a| a.pinned || !a.windows.is_empty());
}

pub fn open(what: &str) {
    if let Some(o) = own::get(what) {
        return start_own(o);
    }
    if is_explorer(what) && OWN_FILES.load(Ordering::Relaxed) {
        return files("home");
    }
    if what == BIN && OWN_FILES.load(Ordering::Relaxed) {
        return files("bin");
    }
    if viewer::view(what) || text::edit(what) {
        return;
    }
    run(what);
}
/// One of our own programs. Those that run already bring their window to the front.
fn start_own(o: &own::Own) {
    let args: &[&str] = match o.key {
        "files" => return files("home"),
        // Without a picture there is nothing to show, so it lets one be chosen.
        "view" => {
            let at = unsafe { SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None) }.map(|p| {
                let s = unsafe { p.to_string() }.unwrap_or_default();
                unsafe { CoTaskMemFree(Some(p.0 as _)) };
                s
            });
            return at.map_or_else(|e| crate::log(&format!("pictures: {e}")), |p| folder(std::path::Path::new(&p)));
        }
        "shot" => &["--shot", "area", "--wait", "350"],
        _ => &[o.part],
    };
    match std::env::current_exe().and_then(|e| std::process::Command::new(e).args(args).spawn()) {
        // The dock took the click without coming to the front, so that right has to be passed on.
        Ok(c) => drop(unsafe { AllowSetForegroundWindow(c.id()) }),
        Err(e) => crate::log(&format!("{}: {e}", o.part)),
    }
}
/// Our screenshots in place of the tool of Windows. Set with the settings.
pub static OWN_SHOTS: AtomicBool = AtomicBool::new(false);
/// Lets the user choose a part of the screen, once the panel is gone from it.
pub fn shot() {
    if !OWN_SHOTS.load(Ordering::Relaxed) {
        return open("ms-screenclip:");
    }
    match std::env::current_exe().and_then(|e| std::process::Command::new(e).args(["--shot", "area", "--wait", "350"]).spawn()) {
        Ok(c) => drop(unsafe { windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(c.id()) }),
        Err(e) => crate::log(&format!("screenshot: {e}")),
    }
}
/// A page of our settings.
pub fn settings(page: &str) {
    match std::env::current_exe().and_then(|e| std::process::Command::new(e).args(["--settings", page]).spawn()) {
        Ok(c) => drop(unsafe { windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(c.id()) }),
        Err(e) => crate::log(&format!("settings: {e}")),
    }
}
const BIN: &str = "shell:RecycleBinFolder";
/// A folder, in our file manager or the Explorer.
pub fn folder(path: &std::path::Path) {
    if OWN_FILES.load(Ordering::Relaxed) { files(&path.to_string_lossy()) } else { run(&path.to_string_lossy()) }
}
fn files(at: &str) {
    if let Err(e) = std::env::current_exe().and_then(|e| std::process::Command::new(e).args(["--files", at]).spawn()) {
        crate::log(&format!("files: {e}"));
        run(match at { "home" => "explorer.exe", "bin" => BIN, _ => at });
    }
}
/// Our own task manager where the program has one, otherwise that of Windows.
pub fn task_manager(own: bool) {
    if own && has_files() {
        return open("own:tasks");
    }
    run("taskmgr.exe");
}
/// As it is, so the Explorer is the Explorer.
pub fn run(what: &str) {
    let what = HSTRING::from(what);
    // A program may take long to start, and the dock is not to wait for it.
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let r = ShellExecuteW(None, w!("open"), &what, None, None, SW_SHOWNORMAL);
        if r.0 as isize <= 32 {
            crate::log(&format!("open {what}: {}", r.0 as isize));
        }
        CoUninitialize();
    });
}

/// `ShowWindowAsync`, also for windows of programs with administrator rights, such as Task
/// Manager. Windows refuses it there, but lets the command of the window's own menu through.
pub fn show(h: HWND, cmd: SHOW_WINDOW_CMD) {
    if !unsafe { ShowWindowAsync(h, cmd) }.as_bool() {
        ask(h, cmd);
    }
}
pub fn ask(h: HWND, cmd: SHOW_WINDOW_CMD) {
    let what = match cmd {
        SW_MINIMIZE | SW_SHOWMINNOACTIVE => SC_MINIMIZE,
        SW_MAXIMIZE if !unsafe { IsIconic(h) }.as_bool() => SC_MAXIMIZE,
        // One that was maximized before comes back maximized.
        _ => SC_RESTORE,
    };
    let _ = unsafe { PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(what as usize), LPARAM(0)) };
}

/// Without the movement of Windows, which goes to the button of its hidden taskbar.
fn at_once(h: HWND, cmd: SHOW_WINDOW_CMD) {
    let quiet = move |h: isize, on: bool| {
        let on = BOOL::from(on);
        let _ = unsafe { DwmSetWindowAttribute(HWND(h as _), DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as _, 4) };
    };
    let id = h.0 as isize;
    quiet(id, true);
    show(h, cmd);
    // Only this once; the window's own movements come back when the program has had time to obey.
    std::thread::spawn(move || {
        let start = std::time::Instant::now();
        let done = || unsafe { IsIconic(HWND(id as _)) }.as_bool() == (cmd == SW_MINIMIZE);
        while !done() && start.elapsed().as_millis() < 3000 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        quiet(id, false);
    });
}

pub fn activate(h: isize) {
    let h = HWND(h as _);
    unsafe {
        if IsIconic(h).as_bool() {
            at_once(h, SW_RESTORE);
        }
        // A window blocked by a dialog hands over to that dialog.
        let p = GetLastActivePopup(h);
        let to = if !IsWindowEnabled(h).as_bool() && IsWindowVisible(p).as_bool() { p } else { h };
        if !SetForegroundWindow(to).as_bool() {
            let (front, app) = (program(GetForegroundWindow().0 as isize), program(to.0 as isize));
            // Only the program that had the last input may do this, and a click on the desktop was
            // not ours. A movement of the mouse by nothing makes it ours. Not near Riot's games.
            let riot = [&front, &app].iter().any(|p| [r"\riot games\", "vanguard", "valorant"].iter().any(|s| p.to_lowercase().contains(s)));
            let none = INPUT { r#type: INPUT_MOUSE, ..Default::default() };
            let ok = !riot && SendInput(&[none], size_of::<INPUT>() as i32) == 1 && SetForegroundWindow(to).as_bool();
            crate::log(&format!("Windows keeps {front} in front of {app}, {}", if ok { "asked again" } else { "asked the other way" }));
            if !ok {
                // What Alt+Tab does.
                SwitchToThisWindow(to, true);
            }
        }
    }
}
pub fn minimize(h: isize) {
    at_once(HWND(h as _), SW_MINIMIZE);
}
pub fn close(h: isize) {
    let h = Some(HWND(h as _));
    unsafe {
        if PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0)).is_err() {
            let _ = PostMessageW(h, WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0));
        }
    }
}

pub type Pixels = (u32, u32, Vec<u8>);
/// Finished icons, waiting to become bitmaps.
pub type IconSlot = Arc<Mutex<Vec<(String, Pixels)>>>;

/// Loads icons on its own thread, because shell extensions can be slow.
pub fn icon_loader(owner: HWND, msg: u32, slot: IconSlot) -> Sender<String> {
    let (tx, rx) = channel::<String>();
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        for what in rx {
            match picture(&what) {
                Ok(p) => {
                    slot.lock().unwrap().push((what, p));
                    let _ = unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0)) };
                }
                Err(e) => crate::log(&format!("icon {what}: {e}")),
            }
        }
    });
    tx
}

/// Pictures and films show what is in them.
pub fn pictured(name: &str) -> bool {
    let end = name.rsplit('.').next().unwrap_or("").to_lowercase();
    ["jpg", "jpeg", "jfif", "png", "gif", "webp", "bmp", "tif", "tiff", "heic", "heif", "avif", "mp4", "mov", "mkv", "avi", "webm", "m4v", "wmv"].contains(&end.as_str())
}

/// An icon by its shell path, `bin:empty` and `bin:full`, or `file:` and the path of a file whose
/// contents are shown where Windows has a picture of them.
fn picture(what: &str) -> Result<Pixels> {
    if let Some(o) = own::get(what) {
        return crate::gfx::decode_pixels(o.icon, None);
    }
    if let Some(full) = what.strip_prefix("bin:") {
        return bin(full).or_else(|_| icon("shell:RecycleBinFolder"));
    }
    let Some(path) = what.strip_prefix("file:") else { return icon(what) };
    // Wine has no pictures of files.
    #[cfg(feature = "shots")]
    if let Some((w, h, px)) = std::fs::read(path).ok().filter(|_| pictured(path)).and_then(|b| crate::gfx::decode_pixels(&b, None).ok()) {
        return Ok((w, h, px));
    }
    let r = image(path, SIIGBF_RESIZETOFIT, pictured(path));
    let r = if pictured(path) { r } else { r.map(trim) };
    // One that is locked, half gone or kept elsewhere still has the icon of its kind.
    r.or_else(|e| kind_icon(path).map_err(|_| e))
}
/// The icon Windows has for files that end like this one; the file itself is not opened.
fn kind_icon(path: &str) -> Result<Pixels> {
    let what = if std::path::Path::new(path).is_dir() { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL };
    let mut i = SHFILEINFOW::default();
    unsafe {
        if SHGetFileInfoW(&HSTRING::from(path), what, Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX | SHGFI_USEFILEATTRIBUTES) == 0 {
            return Err(E_FAIL.into());
        }
        let find = |size: u32| -> Result<Pixels> {
            let list: IImageList = SHGetImageList(size as i32)?;
            from_icon(list.GetIcon(i.iIcon, ILD_TRANSPARENT.0)?)
        };
        find(SHIL_JUMBO).or_else(|_| find(SHIL_EXTRALARGE))
    }
}
/// Its pixels; the icon is destroyed.
fn from_icon(icon: HICON) -> Result<Pixels> {
    unsafe {
        let read = || -> Result<Pixels> {
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let to = wic.CreateFormatConverter()?;
            to.Initialize(&wic.CreateBitmapFromHICON(icon)?, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let (mut w, mut h) = (0, 0);
            to.GetSize(&mut w, &mut h)?;
            let mut px = vec![0; (w * h * 4) as usize];
            to.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
            Ok((w, h, px))
        };
        let r = read();
        let _ = DestroyIcon(icon);
        r.map(trim)
    }
}
pub(crate) fn icon(what: &str) -> Result<Pixels> {
    // The shortcut's target draws the icon without the little arrow.
    image(what, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK, false).map(trim)
}

/// The bin as the user has set it up in Windows, `which` is "empty" or "full".
fn bin(which: &str) -> Result<Pixels> {
    let mut b = [0u16; 512];
    let mut n = size_of_val(&b) as u32;
    let key = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\DefaultIcon");
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, &HSTRING::from(which), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) };
    let set = if r.is_ok() { String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]) } else { String::new() };
    let system = std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into());
    let usual = (format!(r"{system}\System32\imageres.dll"), if which == "full" { -54 } else { -55 });
    let own = set.rsplit_once(',').and_then(|(f, i)| Some((f.trim_matches('"').to_string(), i.trim().parse().ok()?)));
    let (file, index) = own.unwrap_or(usual);
    let mut path = [0u16; 260];
    file.encode_utf16().take(259).enumerate().for_each(|(i, c)| path[i] = c);
    let mut found = [HICON::default()];
    unsafe {
        if !matches!(PrivateExtractIconsW(&path, index, 256, 256, Some(&mut found), None, 0), 1..=9) || found[0].is_invalid() {
            return Err(E_FAIL.into());
        }
        from_icon(found[0])
    }
}

/// `solid`: a picture without transparency is one that fills everything.
fn image(what: &str, how: SIIGBF, solid: bool) -> Result<Pixels> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(what), None)?;
        let bmp = f.GetImage(SIZE { cx: 256, cy: 256 }, how)?;
        let read = || -> Result<Pixels> {
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let src = wic.CreateBitmapFromHBITMAP(bmp, HPALETTE::default(), WICBitmapUsePremultipliedAlpha)?;
            let (mut w, mut h) = (0, 0);
            src.GetSize(&mut w, &mut h)?;
            let mut px = vec![0; (w * h * 4) as usize];
            src.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
            if px.chunks(4).all(|p| p[3] == 0) {
                // Without transparency data the plain tile is better than a hole in the dock.
                if !solid {
                    return Err(E_NOTIMPL.into());
                }
                px.chunks_mut(4).for_each(|p| p[3] = 255);
            }
            Ok((w, h, px))
        };
        let r = read();
        let _ = DeleteObject(bmp.into());
        r
    }
}

/// Smallest rectangle (left, top, right, bottom) inside `r` that holds everything visible.
fn bounds(w: u32, px: &[u8], r: [u32; 4]) -> Option<[u32; 4]> {
    let mut b = [u32::MAX, u32::MAX, 0, 0];
    for y in r[1]..r[3] {
        for x in r[0]..r[2] {
            if px[((y * w + x) * 4 + 3) as usize] > 24 {
                b = [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)];
            }
        }
    }
    (b[2] > 0).then_some(b)
}

/// Programs with only small icons: the shell puts them in the middle of a large empty square,
/// often with a thin frame around it. Both go, so that the icon fills its place.
fn trim((w, h, px): Pixels) -> Pixels {
    let Some(all) = bounds(w, &px, [0, 0, w, h]) else { return (w, h, px) };
    let mut b = all;
    let clear = |x: u32, y: u32| px[((y * w + x) * 4 + 3) as usize] <= 24;
    // A frame is a line with an empty ring right behind it.
    for n in 1..=w.min(h) / 16 {
        let r = [all[0] + n, all[1] + n, all[2].saturating_sub(n), all[3].saturating_sub(n)];
        if r[0] + 2 >= r[2] || r[1] + 2 >= r[3] {
            break;
        }
        if (r[0]..r[2]).all(|x| clear(x, r[1]) && clear(x, r[3] - 1)) && (r[1]..r[3]).all(|y| clear(r[0], y) && clear(r[2] - 1, y)) {
            if let Some(i) = bounds(w, &px, r) {
                b = i;
            }
            break;
        }
    }
    let side = (b[2] - b[0]).max(b[3] - b[1]);
    if side * 10 > w.min(h) * 7 {
        return (w, h, px);
    }
    let (ox, oy) = ((b[0] + b[2]).saturating_sub(side) / 2, (b[1] + b[3]).saturating_sub(side) / 2);
    let mut out = vec![0; (side * side * 4) as usize];
    for y in 0..side.min(h - oy) {
        for x in 0..side.min(w - ox) {
            // Only what is inside, or a wide icon would bring back a piece of the frame.
            if (b[0]..b[2]).contains(&(x + ox)) && (b[1]..b[3]).contains(&(y + oy)) {
                let (a, c) = (((y * side + x) * 4) as usize, (((y + oy) * w + x + ox) * 4) as usize);
                out[a..a + 4].copy_from_slice(&px[c..c + 4]);
            }
        }
    }
    (side, side, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn id(aumid: &str, exe: &str) -> Ident {
        Ident { aumid: Some(aumid.to_string()).filter(|a| !a.is_empty()), exe: exe.into(), ..Default::default() }
    }

    #[test]
    fn knows_the_parts_of_our_program() {
        assert_eq!(second(r#""C:\a b\Ultra.exe" --files "C:\x y""#).as_deref(), Some("--files"));
        assert_eq!(second(r"C:\a\Ultra.exe --settings").as_deref(), Some("--settings"));
        assert!(second(r#""C:\a b\Ultra.exe""#).is_none() && second("Ultra.exe").is_none());
        assert!(is_explorer("explorer.exe") && is_explorer(r"C:\Windows\Explorer.EXE") && !is_explorer(r"C:\x\myexplorer.exe"));
        // Wine does not tell the command line.
        if let Some(p) = part(unsafe { GetCurrentProcess() }) {
            assert_eq!(p, std::env::args().nth(1).map_or(String::new(), |a| a.trim_matches('"').to_string()));
        }
        // An older version in another folder is ours as well.
        assert!(ours(r"C:\Users\a\Downloads\Ultra Accessories\v49\UltraAccessories.exe") && ours(r"D:\ultraaccessories (1).exe"));
        assert!(!ours(r"C:\Windows\notepad.exe") && !ours(r"C:\UltraAccessories\other.exe") && !ours(""));
    }

    #[test]
    fn our_programs_have_their_own_places() {
        assert_eq!(["--files", "--tasks", "", "--autostart"].map(|p| own::of(p).unwrap().key), ["files", "tasks", "settings", "settings"]);
        assert!(own::of("--bar").is_none() && own::get("own:x").is_none() && own::get("files").is_none());
        for o in own::ALL {
            let (w, h, px) = { let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }; picture(&format!("own:{}", o.key)).unwrap() };
            assert!((w, h) == (256, 256) && px[3] == 0 && px[(128 * 256 + 128) * 4 + 3] == 255, "{}", o.key);
        }
        let mut list = read_pins("Prieskumník\tC:\\Windows\\explorer.exe\tMicrosoft.Windows.Explorer\tC:\\Windows\\explorer.exe\nChrome\tC:\\c.lnk\t\tC:\\chrome.exe\n");
        let open = || vec![(1, Ident::own("tasks")), (2, Ident::own("files")), (3, id(EXPLORER, "C:\\Windows\\explorer.exe"))];
        let look = |l: &Vec<App>| l.iter().map(|a| (a.open.rsplit('\\').next().unwrap().to_lowercase(), a.windows.clone())).collect::<Vec<_>>();
        merge(&mut list, open());
        let w = |s: &str, w: isize| (s.to_string(), vec![w]);
        assert_eq!(look(&list), [w("explorer.exe", 3), ("c.lnk".into(), vec![]), w("own:tasks", 1), w("own:files", 2)]);
        // Our file manager opens in place of the Explorer, whose own windows go to the end.
        for _ in 0..2 {
            stand_in(&mut list, true);
            merge(&mut list, open());
            assert_eq!(look(&list), [w("own:files", 2), ("c.lnk".into(), vec![]), w("own:tasks", 1), w("explorer.exe", 3)]);
            list = { let l = read_pins(&write_pins(&list)); let mut l = l; merge(&mut l, open()); l };
        }
        stand_in(&mut list, false);
        merge(&mut list, open());
        assert_eq!(look(&list), [w("explorer.exe", 3), ("c.lnk".into(), vec![]), w("own:tasks", 1), w("own:files", 2)]);
    }

    #[test]
    fn a_missing_file_has_the_icon_of_its_kind() {
        // As the thread that loads them.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        for n in [r"C:\nowhere\a.zip", r"C:\nowhere\b.pdf", r"C:\nowhere\c", r"C:\windows"] {
            let (w, h, px) = picture(&format!("file:{n}")).unwrap();
            assert!(w >= 16 && h >= 16 && px.chunks(4).any(|p| p[3] > 200), "{n} {w}x{h}");
        }
    }

    #[test]
    fn launchers_are_their_program() {
        let pins = "Discord\tC:\\Discord.lnk\tcom.squirrel.Discord.Discord\tC:\\U\\Local\\Discord\\Discord.exe\nSlack\tC:\\s.lnk\t\tC:\\U\\Local\\slack\\Update.exe\nRiot Client\tC:\\r.lnk\t\tC:\\Riot Games\\Riot Client\\Start.exe\n";
        let mut list = read_pins(pins);
        let riot = Ident { about: "Riot Client".into(), ..id("", "C:\\Riot Games\\Riot Client\\UX\\RiotClientUx.exe") };
        merge(&mut list, vec![(1, id("", "C:\\U\\Local\\Discord\\app-1.0.9200\\Discord.exe")), (2, id("com.other", "C:\\U\\Local\\slack\\app-4.1\\slack.exe")), (3, riot), (4, id("", "C:\\U\\Local\\Discord\\Tools\\Discord.exe"))]);
        assert_eq!(list.iter().map(|a| a.windows.clone()).collect::<Vec<_>>(), [vec![1], vec![2], vec![3], vec![4]]);
    }

    #[test]
    fn windows_find_their_program() {
        let mut list = read_pins("Chrome\tC:\\Chrome.lnk\tChrome\tC:\\chrome.exe\nPoznámky\tC:\\n.lnk\t\tC:\\Notepad.exe\n");
        merge(&mut list, vec![(1, id("Chrome", "C:\\chrome.exe")), (2, id("Chrome._crx_a", "C:\\chrome.exe")), (3, id("", "c:\\NOTEPAD.exe")), (4, id("", "C:\\notepad.exe"))]);
        assert_eq!(list.iter().map(|a| a.windows.clone()).collect::<Vec<_>>(), [vec![1], vec![3, 4], vec![2]]);
        // The web app closes and disappears, the pinned ones stay.
        merge(&mut list, vec![(4, id("", "C:\\notepad.exe"))]);
        assert_eq!(list.iter().map(|a| a.windows.clone()).collect::<Vec<_>>(), [vec![], vec![4]]);
        assert_eq!(read_pins(&write_pins(&list)).len(), 2);
    }

    #[test]
    fn the_windows_own_menu_moves_it() {
        unsafe {
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("menu"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 50, 50, 300, 200, None, None, None, None).unwrap();
            let run = || {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
            };
            for (cmd, iconic, zoomed) in [(SW_SHOWMINNOACTIVE, true, false), (SW_SHOWNOACTIVATE, false, false), (SW_MAXIMIZE, false, true), (SW_MINIMIZE, true, false), (SW_SHOWMAXIMIZED, false, true)] {
                ask(h, cmd);
                run();
                assert_eq!((IsIconic(h).as_bool(), IsZoomed(h).as_bool()), (iconic, zoomed), "{cmd:?}");
            }
            let _ = DestroyWindow(h);
        }
    }

    #[test]
    fn small_icons_fill_their_square() {
        let mut px = vec![0u8; 16 * 16 * 4];
        for (x, y) in [(6, 6), (9, 9)] {
            px[(y * 16 + x) * 4 + 3] = 255;
        }
        let (w, h, out) = trim((16, 16, px));
        assert_eq!((w, h, out[3], out[(3 * 4 + 3) * 4 + 3]), (4, 4, 255, 255));
        assert_eq!(trim((2, 2, vec![255; 16])).0, 2);
        // The same in a thin frame, as the shell draws it.
        let put = |px: &mut Vec<u8>, x: usize, y: usize| px[(y * 256 + x) * 4 + 3] = 255;
        let mut px = vec![0u8; 256 * 256 * 4];
        for i in 0..256 {
            for e in [0, 1, 254, 255] {
                put(&mut px, i, e);
                put(&mut px, e, i);
            }
        }
        let frame = px.clone();
        for i in 0..48 * 48 {
            put(&mut px, 104 + i % 48, 104 + i / 48);
        }
        let (w, h, out) = trim((256, 256, px));
        assert!((w, h) == (48, 48) && out.chunks(4).all(|p| p[3] == 255));
        // An icon that is a frame, and one that is a ring, stay as they are.
        assert_eq!(trim((256, 256, frame)).0, 256);
        let mut ring = vec![0u8; 256 * 256 * 4];
        for i in 0..256 * 256 {
            let d = (i % 256) as f32 - 127.5;
            let e = (i / 256) as f32 - 127.5;
            if (120.0..127.0).contains(&d.hypot(e)) || d.hypot(e) < 30.0 {
                put(&mut ring, i % 256, i / 256);
            }
        }
        assert_eq!(trim((256, 256, ring)).0, 256);
    }
}
