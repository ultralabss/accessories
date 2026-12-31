//! The window and what its page may ask for. There is one process with one window; every further start adds tabs to it.
use crate::{
    defaults, encode, markdown,
    session::{Drafts, Session},
    shape::{self, Node, Table, Wrong},
    types, yaml,
};
use serde::Serialize;
use std::{
    collections::HashMap,
    fs,
    io::{self, Read, Seek, SeekFrom, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use ultra_files::{
    places,
    shell::{self, text, Res},
};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::*,
        Globalization::GetACP,
        Storage::FileSystem::{ReplaceFileW, REPLACE_FILE_FLAGS},
        System::{
            Com::{CoCreateInstance, CLSCTX_ALL},
            DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard},
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
            Ole::CF_UNICODETEXT,
            Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
        },
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
use windows_registry::CURRENT_USER;

const LABEL: &str = "text";
/// Longer files are shown in part and cannot be changed.
const WHOLE: u64 = 48 << 20;
const PART: u64 = 16 << 20;

fn data(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories").join(name)
}
fn drafts() -> Drafts {
    Drafts(data("text"))
}
fn values() -> HashMap<String, String> {
    ultra_files::model::parse_cfg(&String::from_utf8_lossy(&fs::read(data("island.cfg")).unwrap_or_default()))
}
pub fn slovak() -> bool {
    values().get("lang").filter(|l| *l != "auto").map_or_else(
        || {
            let mut b = [0u16; 85];
            let n = unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut b) };
            String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]).starts_with("sk")
        },
        |l| l == "sk",
    )
}
/// The encoding of old programs here, for files that are not Unicode.
fn old() -> &'static str {
    match unsafe { GetACP() } {
        1250 => "windows-1250",
        1251 => "windows-1251",
        1253 => "windows-1253",
        1254 => "windows-1254",
        1257 => "windows-1257",
        932 => "shift_jis",
        936 => "gbk",
        949 => "euc-kr",
        950 => "big5",
        65001 if slovak() => "windows-1250",
        _ => "windows-1252",
    }
}
fn said(e: io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => "gone".into(),
        io::ErrorKind::PermissionDenied => "denied".into(),
        _ if e.raw_os_error() == Some(32) => "held".into(),
        _ => e.to_string(),
    }
}

/// Files that wait for the page: those of the start and of further starts.
static WAITING: Mutex<Vec<String>> = Mutex::new(vec![]);

#[derive(Serialize)]
struct State {
    /// `island.cfg`, shared by all parts.
    values: HashMap<String, String>,
    accent: Option<String>,
    /// Windows can blur what is behind the window.
    glass: bool,
    session: Session,
    old: &'static str,
}
fn glass() -> bool {
    windows_version::OsVersion::current().build >= 22621
        && CURRENT_USER.open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").and_then(|k| k.get_u32("EnableTransparency")).unwrap_or(1) != 0
}
#[tauri::command(async)]
fn state() -> State {
    let accent = CURRENT_USER.open(r"Software\Microsoft\Windows\DWM").and_then(|k| k.get_u32("AccentColor")).ok().map(|c| {
        let [r, g, b, _] = c.to_le_bytes();
        format!("#{r:02x}{g:02x}{b:02x}")
    });
    let mut session = Session::load(&data("text.json"));
    // Unsaved text nobody knows about any more, after a crash or with a broken list: it comes back as a new text.
    for draft in drafts().lost(&session.tabs) {
        session.tabs.push(crate::session::Tab { draft, ..Default::default() });
    }
    State { values: values(), accent, glass: glass(), session, old: old() }
}
#[tauri::command]
fn look(window: WebviewWindow, theme: String, dark: bool) -> Res<()> {
    let theme = match theme.as_str() {
        "dark" => Some(tauri::Theme::Dark),
        "light" => Some(tauri::Theme::Light),
        _ => None,
    };
    window.set_theme(theme).map_err(|e| e.to_string())?;
    ultra_files::backdrop(window.hwnd().map_err(|e| e.to_string())?.0 as isize, dark, glass());
    Ok(())
}
#[tauri::command(async)]
fn waiting() -> Vec<String> {
    std::mem::take(&mut WAITING.lock().unwrap())
}

// What is open

static KEEPING: Mutex<()> = Mutex::new(());
#[tauri::command(async)]
fn keep(session: Session) -> Res<()> {
    let _one = KEEPING.lock().unwrap();
    session.save(&data("text.json")).map_err(said)?;
    drafts().tidy(&session.tabs);
    Ok(())
}
#[tauri::command(async)]
fn draft(id: String, text: String) -> Res<()> {
    let _one = KEEPING.lock().unwrap();
    drafts().write(&id, &text).map_err(said)
}
#[tauri::command(async)]
fn draft_read(id: String) -> Option<String> {
    drafts().read(&id)
}
/// The page has put everything away.
#[tauri::command]
fn done(app: AppHandle) {
    app.exit(0);
}

// Files

#[derive(Serialize)]
struct Opened {
    path: String,
    #[serde(flatten)]
    text: encode::Text,
    lang: &'static str,
    /// The time of the last change and the length, to see changes from elsewhere.
    stamp: i64,
    size: u64,
    /// Only a part of a long file.
    part: bool,
    /// Windows has it marked as read-only.
    fixed: bool,
}
fn stamp(m: &fs::Metadata) -> i64 {
    places::millis(m.modified())
}
#[tauri::command(async)]
fn open(path: String, enc: Option<String>) -> Res<Opened> {
    let mut f = fs::File::open(&path).map_err(|e| if Path::new(&path).is_dir() { "folder".into() } else { said(e) })?;
    let m = f.metadata().map_err(said)?;
    if m.is_dir() {
        return Err("folder".into());
    }
    let known = types::kind(&path).map(|k| k.0);
    let part = m.len() > WHOLE;
    let mut b = vec![];
    if part && known == Some("log") {
        // Of a log the end matters.
        f.seek(SeekFrom::Start(m.len() - PART)).map_err(said)?;
    }
    f.take(if part { PART } else { WHOLE + 1 }).read_to_end(&mut b).map_err(said)?;
    if part {
        let end = b.iter().rposition(|c| *c == b'\n').map_or(b.len(), |i| i + 1);
        b.truncate(end);
        if known == Some("log") {
            let start = b.iter().position(|c| *c == b'\n').map_or(0, |i| i + 1);
            b.drain(..start);
        }
    }
    let enc = match enc {
        Some(e) => e,
        None => encode::guess(&b, old())?,
    };
    let text = encode::decode(&b, &enc);
    let lang = known.unwrap_or_else(|| guess(&text.text));
    Ok(Opened { path, text, lang, stamp: stamp(&m), size: m.len(), part, fixed: m.file_attributes() & 1 != 0 })
}
/// The language of a file whose name says nothing.
fn guess(t: &str) -> &'static str {
    let s = t.trim_start();
    if s.starts_with("<?xml") {
        "xml"
    } else if s.starts_with("#!") && s.lines().next().is_some_and(|l| l.contains("sh")) {
        "shell"
    } else if s.starts_with(['{', '[']) && t.len() < 4 << 20 && shape::check(t, "json").is_none() {
        "json"
    } else if s.starts_with("---\n") && t.len() < 1 << 20 && yaml::read(t).is_ok_and(|n| n.kind == "object") {
        "yaml"
    } else {
        "text"
    }
}
#[tauri::command(async)]
fn stamps(paths: Vec<String>) -> Vec<Option<(i64, u64)>> {
    paths.iter().map(|p| fs::metadata(p).ok().map(|m| (stamp(&m), m.len()))).collect()
}
#[derive(Serialize)]
struct Added {
    text: String,
    size: u64,
    stamp: i64,
}
/// Whole lines a growing file got behind its first `from` bytes.
#[tauri::command(async)]
fn added(path: String, from: u64, enc: String) -> Res<Added> {
    let mut f = fs::File::open(&path).map_err(said)?;
    let m = f.metadata().map_err(said)?;
    let mut b = vec![];
    f.seek(SeekFrom::Start(from)).map_err(said)?;
    f.take(PART).read_to_end(&mut b).map_err(said)?;
    let (text, n) = encode::added(&b, &enc);
    Ok(Added { text, size: from + n as u64, stamp: stamp(&m) })
}

/// Writes a file whole beside the old one and then puts it in its place, which keeps the dates and rights of the old one.
fn put(path: &Path, b: &[u8]) -> Res<()> {
    // A link stays a link: what it leads to is written.
    let path = &fs::canonicalize(path).unwrap_or_else(|_| path.into());
    let new = path.with_file_name(format!("{}.{}.tmp", path.file_name().unwrap_or_default().to_string_lossy(), std::process::id()));
    let beside = fs::File::create_new(&new).and_then(|mut f| f.write_all(b).and_then(|_| f.sync_all()));
    if beside.is_ok() {
        let there = path.exists();
        let done = if there {
            unsafe { ReplaceFileW(&HSTRING::from(path.as_os_str()), &HSTRING::from(new.as_os_str()), None, REPLACE_FILE_FLAGS(0), None, None) }.is_ok()
        } else {
            fs::rename(&new, path).is_ok()
        };
        if done {
            return Ok(());
        }
        // The old file can have been moved away without the new one taking its place.
        if there && !path.exists() {
            return fs::rename(&new, path).map_err(said);
        }
    }
    // Without room on the disk, writing over the old file would only destroy it.
    if let Err(e) = beside.as_ref().map_err(|e| e.raw_os_error()) {
        if matches!(e, Some(39 | 112)) {
            let _ = fs::remove_file(&new);
            return Err("full".into());
        }
    }
    // The folder takes no new files, or somebody reads the old one: written over in place.
    let r = fs::OpenOptions::new().write(true).create(true).truncate(false).open(path).and_then(|mut f| {
        f.write_all(b)?;
        f.set_len(b.len() as u64)?;
        f.sync_all()
    });
    let _ = fs::remove_file(&new);
    r.map_err(said)
}
#[derive(Serialize)]
struct Saved {
    stamp: i64,
    size: u64,
    /// By the name, which may be a new one.
    lang: Option<&'static str>,
}
/// `stamp` is the time of the file the text comes from; `changed` when it is another one now. Without it, it is written over.
#[tauri::command(async)]
fn save(path: String, text: String, enc: String, eol: String, stamp: Option<i64>) -> Res<Saved> {
    let b = encode::encode(&text, &enc, &eol)?;
    let p = Path::new(&path);
    if let (Some(s), Ok(m)) = (stamp, fs::metadata(p)) {
        if self::stamp(&m) != s {
            return Err("changed".into());
        }
    }
    put(p, &b)?;
    let m = fs::metadata(p).map_err(said)?;
    Ok(Saved { stamp: self::stamp(&m), size: m.len(), lang: types::kind(&path).map(|k| k.0) })
}

/// Text files in the folder of a file.
#[derive(Serialize)]
struct Beside {
    n: String,
    p: String,
}
#[tauri::command(async)]
fn beside(path: String) -> Vec<Beside> {
    let dir = Path::new(&path).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    let mut l: Vec<_> = places::list(&dir).unwrap_or_default().into_iter().filter(|i| !i.d && !i.h && types::kind(&i.p).is_some()).map(|i| Beside { n: i.n, p: i.p }).collect();
    l.sort_by_cached_key(|i| i.n.to_lowercase());
    l.truncate(400);
    l
}

// Windows' own windows for choosing files

/// `save`: the name offered. Empty: the user said no.
#[tauri::command(async)]
fn choose(window: WebviewWindow, save: Option<String>, ext: Option<String>, dir: Option<String>) -> Res<Vec<String>> {
    let owner = window.hwnd().map_err(|e| e.to_string())?.0 as usize;
    shell::sta(move || unsafe {
        let d: IFileDialog = match save {
            Some(_) => CoCreateInstance::<_, IFileSaveDialog>(&FileSaveDialog, None, CLSCTX_ALL).map_err(text)?.into(),
            None => CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_ALL).map_err(text)?.into(),
        };
        let mut o = d.GetOptions().map_err(text)? | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR;
        if let Some(name) = &save {
            o |= FOS_OVERWRITEPROMPT;
            d.SetFileName(&HSTRING::from(name)).map_err(text)?;
            if let Some(e) = &ext {
                let _ = d.SetDefaultExtension(&HSTRING::from(e));
            }
        } else {
            o |= FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST;
        }
        d.SetOptions(o).map_err(text)?;
        if let Some(f) = dir.filter(|d| Path::new(d).is_dir()).and_then(|d| shell::item(&d).ok()) {
            let _ = d.SetFolder(&f);
        }
        match d.Show(Some(HWND(owner as _))) {
            Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => return Ok(vec![]),
            r => r.map_err(text)?,
        }
        let path = |i: IShellItem| i.GetDisplayName(SIGDN_FILESYSPATH).map(shell::take).map_err(text);
        if save.is_some() {
            return Ok(vec![path(d.GetResult().map_err(text)?)?]);
        }
        use windows::core::Interface;
        let l = d.cast::<IFileOpenDialog>().and_then(|d| d.GetResults()).map_err(text)?;
        (0..l.GetCount().map_err(text)?).map(|i| path(l.GetItemAt(i).map_err(text)?)).collect()
    })
}

// The content

#[tauri::command(async)]
fn tree(text: String, lang: String) -> Result<Node, Wrong> {
    shape::tree(&text, &lang)
}
#[tauri::command(async)]
fn table(text: String) -> Table {
    shape::table(&text)
}
#[tauri::command(async)]
fn check(text: String, lang: String) -> Option<Wrong> {
    shape::check(&text, &lang)
}
#[tauri::command(async)]
fn format(text: String, lang: String, small: bool) -> Result<String, Wrong> {
    shape::format(&text, &lang, small)
}
#[tauri::command(async)]
fn page(text: String, path: String) -> markdown::Page {
    let dir = Path::new(&path).parent().map(Path::to_path_buf);
    markdown::page(&text, |u| match &dir {
        Some(d) if picture(u).is_some() => format!("http://pic.localhost/{}", percent(&d.join(plain(u)).to_string_lossy())),
        _ => String::new(),
    })
}
fn percent(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
fn plain(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(x)) => {
                out.push(x);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
fn picture(path: &str) -> Option<&'static str> {
    Some(match path.rsplit_once('.')?.1.to_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        _ => return None,
    })
}

/// The text in the clipboard. The page itself may only write there.
#[tauri::command(async)]
fn clip() -> Option<String> {
    unsafe {
        // Another program may hold it for a moment.
        (0..5).find_map(|_| OpenClipboard(None).ok().or_else(|| { std::thread::sleep(std::time::Duration::from_millis(20)); None }))?;
        let s = GetClipboardData(CF_UNICODETEXT.0 as u32).ok().and_then(|h| {
            let m = HGLOBAL(h.0);
            let p = GlobalLock(m) as *const u16;
            (!p.is_null()).then(|| {
                // Never behind the end of the memory, even where the closing zero is missing.
                let all = std::slice::from_raw_parts(p, GlobalSize(m) / 2);
                let s = String::from_utf16_lossy(&all[..all.iter().position(|c| *c == 0).unwrap_or(all.len())]);
                let _ = GlobalUnlock(m);
                s
            })
        });
        let _ = CloseClipboard();
        s.map(|s| s.replace("\r\n", "\n"))
    }
}

// Elsewhere

fn part(args: &[&str]) -> Res<()> {
    let _ = unsafe { AllowSetForegroundWindow(u32::MAX) };
    std::env::current_exe().and_then(|e| std::process::Command::new(e).args(args).spawn()).map(drop).map_err(|e| e.to_string())
}
/// Shows the file selected in its folder, in our file manager or in Explorer.
#[tauri::command(async)]
fn reveal(path: String) -> Res<()> {
    use std::os::windows::process::CommandExt;
    if values().get("files").is_none_or(|v| v != "0") {
        return part(&["--files", "--select", &path]);
    }
    std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{path}\"")).spawn().map(drop).map_err(|e| e.to_string())
}
#[tauri::command(async)]
fn send(path: String) -> Res<()> {
    part(&["--drop", &path])
}
#[tauri::command(async)]
fn apps(path: String) -> Vec<String> {
    defaults::names(path)
}
#[tauri::command(async)]
fn open_with(path: String, name: String) -> Res<()> {
    if name.is_empty() {
        return shell::sta(move || shell::open(&path, "openas").map(|_| ()));
    }
    defaults::open_with(path, name)
}
/// A link in Markdown. The web and mail go to their program; a text file beside this one comes back as its path and
/// opens in a tab. Anything else is only shown in its folder: a click on a link never starts a program.
#[tauri::command(async)]
fn follow(path: String, url: String) -> Res<Option<String>> {
    let u = url.to_lowercase();
    if u.starts_with("https://") || u.starts_with("http://") || u.starts_with("mailto:") {
        return shell::sta(move || shell::execute(&url, "", "").map(|_| None));
    }
    if !markdown::near(&url) {
        return Err("gone".into());
    }
    let to = Path::new(&path).parent().unwrap_or(Path::new("")).join(plain(url.split('#').next().unwrap_or_default()));
    let to = std::path::absolute(to).map_err(said)?;
    if !to.exists() {
        return Err("gone".into());
    }
    let s = to.to_string_lossy().into_owned();
    if to.is_file() && types::kind(&s).is_some() {
        return Ok(Some(s));
    }
    reveal(s).map(|_| None)
}

/// What Windows tells every window: our settings or its colours changed.
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, window: usize) -> LRESULT {
    static CHANGED: OnceLock<u32> = OnceLock::new();
    let changed = *CHANGED.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.SettingsChanged")) });
    let data = window as *mut WebviewWindow;
    unsafe {
        if m == changed || m == WM_SETTINGCHANGE || m == WM_DWMCOLORIZATIONCOLORCHANGED {
            let _ = (*data).emit_to((*data).label(), "changed", ());
        } else if m == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(h, Some(proc), 1);
            drop(Box::from_raw(data));
        }
        DefSubclassProc(h, m, w, l)
    }
}
fn show(app: &AppHandle) -> Res<()> {
    let e = |e: tauri::Error| e.to_string();
    let s = Session::load(&data("text.json"));
    let w = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title(defaults::NAME)
        .inner_size(s.width.clamp(560., 3000.), s.height.clamp(380., 2000.))
        .min_inner_size(560., 380.)
        .maximized(s.max)
        .center()
        .decorations(false)
        .transparent(true)
        .shadow(true)
        .visible(false)
        // For checks on a computer in use: nothing appears there.
        .initialization_script(if std::env::var_os("ULTRA_TEXT_QUIET").is_some() { "window.QUIET = true" } else { "" })
        .build()
        .map_err(e)?;
    let hwnd = w.hwnd().map_err(e)?.0 as usize;
    let copy = w.clone();
    let _ = w.run_on_main_thread(move || {
        let _ = unsafe { SetWindowSubclass(HWND(hwnd as _), Some(proc), 1, Box::into_raw(Box::new(copy)) as usize) };
    });
    let own = w.clone();
    w.on_window_event(move |e| {
        if let WindowEvent::CloseRequested { api, .. } = e {
            // The page first puts away what is not saved, and then ends the program. One that hangs does not stay for ever.
            api.prevent_close();
            let _ = own.emit_to(LABEL, "closing", ());
            let own = own.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(5));
                own.app_handle().exit(0);
            });
        }
    });
    Ok(())
}

/// Held while a process finds out whether it is the first one.
struct Turn(HANDLE);
impl Turn {
    fn take() -> Turn {
        unsafe {
            let h = CreateMutexW(None, false, w!("UltraAccessories.Text.Start")).unwrap_or_default();
            if !h.is_invalid() {
                WaitForSingleObject(h, 8000);
            }
            Turn(h)
        }
    }
    /// On the thread that took it.
    fn give(&self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = ReleaseMutex(self.0);
            }
        }
    }
}
// Only a number, used on the main thread.
unsafe impl Send for Turn {}

fn whole(paths: &[String], from: &Path) -> Vec<String> {
    paths.iter().filter(|p| !p.is_empty()).map(|p| std::path::absolute(from.join(p)).map_or_else(|_| p.clone(), |p| p.to_string_lossy().into_owned())).collect()
}
/// `args`: paths of text files, none for a new text. `context` is made only when it is needed.
pub fn main(context: impl FnOnce() -> Option<tauri::Context>, args: &[String]) {
    let files = whole(args, &std::env::current_dir().unwrap_or_default());
    // A window of a process that already runs may come to the front.
    let _ = unsafe { AllowSetForegroundWindow(u32::MAX) };
    let Some(context) = types::on().then(context).flatten() else {
        // Switched off: whatever opened it before opens it now.
        for f in &files {
            if let Err(e) = defaults::hand_on(f) {
                eprintln!("open: {e}");
            }
        }
        return;
    };
    // Several files opened at once start several of us. They go one after another, so that each finds the first one ready.
    let turn = Turn::take();
    WAITING.lock().unwrap().extend(files);
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, dir| {
            // Program, `--text`, paths
            WAITING.lock().unwrap().extend(whole(args.get(2..).unwrap_or_default(), Path::new(&dir)));
            if let Some(w) = app.get_webview_window(LABEL) {
                let _ = w.emit_to(LABEL, "waiting", ());
                if std::env::var_os("ULTRA_TEXT_QUIET").is_none() {
                    let _ = w.unminimize();
                    let _ = w.set_focus();
                }
            }
        }))
        // A picture in Markdown, from the disk of the user
        .register_asynchronous_uri_scheme_protocol("pic", |_, q, a| {
            std::thread::spawn(move || {
                let path = plain(q.uri().path().trim_start_matches('/'));
                let mime = picture(&path);
                let b = mime.filter(|_| fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() < 64 << 20)).and_then(|_| fs::read(&path).ok());
                let r = tauri::http::Response::builder().header("Content-Type", mime.unwrap_or("text/plain")).header("X-Content-Type-Options", "nosniff").status(if b.is_some() { 200 } else { 404 });
                a.respond(r.body(b.unwrap_or_default()).expect("a plain answer"));
            });
        })
        .setup(move |app| {
            turn.give();
            let h = app.handle().clone();
            // Never on the thread of the windows: making the page there would wait for itself.
            std::thread::spawn(move || {
                if let Err(e) = show(&h) {
                    let m = HSTRING::from(e);
                    unsafe { MessageBoxW(None, &m, w!("Ultra Accessories"), MB_ICONERROR) };
                    h.exit(1);
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![state, look, waiting, keep, draft, draft_read, done, open, stamps, added, save, beside, choose, tree, table, check, format, page, reveal, send, apps, open_with, follow, clip])
        .run(context)
        .expect("the window of the editor could not start");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ultra-text-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn saves_as_it_was_and_never_over_a_change() {
        let d = dir("save");
        let p = d.join("Poznámky žltý.txt");
        let path = p.to_string_lossy().into_owned();
        fs::write(&p, b"\xff\xfeA\0\r\0\n\0\x7e\x01").unwrap();
        let o = open(path.clone(), None).unwrap();
        assert_eq!((o.text.text.as_str(), o.lang, o.part, o.fixed), ("A\nž", "text", false, false));
        let enc = serde_json::to_value(&o).unwrap();
        let s = |k: &str| enc[k].as_str().unwrap().to_string();
        let r = save(path.clone(), "A\nž\nB".into(), s("enc"), s("eol"), Some(o.stamp)).unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"\xff\xfeA\0\r\0\n\0\x7e\x01\r\0\n\0B\0");
        assert_eq!(stamps(vec![path.clone()]), [Some((r.stamp, r.size))]);
        assert_eq!(save(path.clone(), "x".into(), s("enc"), s("eol"), Some(r.stamp - 5000)).err().unwrap(), "changed");
        // Nothing is left beside it.
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
        assert_eq!(open(d.join("nie.txt").to_string_lossy().into(), None).err().unwrap(), "gone");
        assert_eq!(open(d.to_string_lossy().into(), None).err().unwrap(), "folder");
        fs::write(d.join("x.json"), "\0\0\0\u{1}abc").unwrap();
        assert_eq!(open(d.join("x.json").to_string_lossy().into(), None).err().unwrap(), "binary");
        let _ = fs::remove_dir_all(d);
    }
    #[test]
    fn reads_what_a_log_gets() {
        let d = dir("log");
        let p = d.join("a.log");
        fs::write(&p, "one\n").unwrap();
        fs::OpenOptions::new().append(true).open(&p).unwrap().write_all(b"two\nthr").unwrap();
        let a = added(p.to_string_lossy().into(), 4, "utf8".into()).unwrap();
        assert!(a.text.starts_with("two"));
        let _ = fs::remove_dir_all(d);
    }
}
