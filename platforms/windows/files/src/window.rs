//! The windows and what their page may ask for. One process holds all windows and ends with the last.
use crate::{
    apps, archives, bin, holders, map, model,
    model::{Places, Prefs, Spots, Trace},
    ops,
    places::{self, Item, Pin},
    shell::{self, Res},
    updates,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU32, AtomicU64, Ordering::SeqCst},
        mpsc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use windows::{
    core::{s, w, PCWSTR},
    Win32::{
        Foundation::*,
        System::Threading::{CreateEventW, SetEvent},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
use windows_registry::CURRENT_USER;

fn data(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories").join(name)
}

/// Where a new window begins, by its label.
static AT: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

#[derive(Serialize)]
struct State {
    /// `island.cfg`, shared by all parts.
    values: HashMap<String, String>,
    prefs: Prefs,
    /// Windows can blur what is behind the window.
    glass: bool,
    accent: Option<String>,
    at: String,
    home: String,
}
fn glass() -> bool {
    let on = CURRENT_USER.open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").and_then(|k| k.get_u32("EnableTransparency"));
    windows_version::OsVersion::current().build >= 22621 && on.unwrap_or(1) != 0
}
#[tauri::command(async)]
fn state(window: WebviewWindow) -> State {
    let accent = CURRENT_USER.open(r"Software\Microsoft\Windows\DWM").and_then(|k| k.get_u32("AccentColor")).ok().map(|c| {
        let [r, g, b, _] = c.to_le_bytes();
        format!("#{r:02x}{g:02x}{b:02x}")
    });
    State {
        values: model::parse_cfg(&String::from_utf8_lossy(&std::fs::read(data("island.cfg")).unwrap_or_default())),
        prefs: Prefs::load(&data("files.json")),
        glass: glass(),
        accent,
        at: AT.lock().unwrap().as_ref().and_then(|m| m.get(window.label()).cloned()).unwrap_or_default(),
        home: places::known("home").unwrap_or_default(),
    }
}
/// Whether a listener is in the window `me`. Which kind it is depends on how the page listens.
fn own(t: &tauri::EventTarget, me: &str) -> bool {
    use tauri::EventTarget::*;
    matches!(t, Window { label } | Webview { label } | WebviewWindow { label } if label == me)
}
/// Changes some of the preferences; another window may have changed the others.
#[tauri::command(async)]
fn set_prefs(app: AppHandle, window: WebviewWindow, change: serde_json::Map<String, serde_json::Value>) -> Res<()> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap();
    let path = data("files.json");
    let mut all = serde_json::to_value(Prefs::load(&path)).map_err(|e| e.to_string())?;
    for (k, v) in change {
        all[k] = v;
    }
    serde_json::from_value::<Prefs>(all).map_err(|e| e.to_string())?.save(&path).map_err(|e| e.to_string())?;
    let me = window.label().to_string();
    app.emit_filter("prefs", (), |t| !own(t, &me)).map_err(|e| e.to_string())
}
#[tauri::command]
fn look(window: WebviewWindow, theme: String, dark: bool) -> Res<()> {
    let theme = match theme.as_str() {
        "dark" => Some(tauri::Theme::Dark),
        "light" => Some(tauri::Theme::Light),
        _ => None,
    };
    window.set_theme(theme).map_err(|e| e.to_string())?;
    crate::backdrop(window.hwnd().map_err(|e| e.to_string())?.0 as isize, dark, glass());
    Ok(())
}

// Reading

#[derive(Serialize)]
struct Side {
    pins: Vec<Pin>,
    /// The folders Windows knows, pinned or not.
    known: Vec<Pin>,
    drives: Vec<places::Drive>,
    others: Vec<places::Place>,
}
#[tauri::command(async)]
fn side() -> Side {
    let pins = places::pins(&Prefs::load(&data("files.json")).pins);
    let known = places::pins(&model::KNOWN[1..].iter().map(|s| s.to_string()).collect::<Vec<_>>());
    Side { pins, known, drives: places::drives(), others: places::others() }
}
#[tauri::command(async)]
fn pc() -> places::Pc {
    places::pc()
}
#[tauri::command(async)]
fn list(path: String) -> Res<Vec<Item>> {
    places::list(&path)
}
#[tauri::command(async)]
fn recents(n: usize) -> Vec<places::Lately> {
    places::recents(n.min(300))
}
#[tauri::command(async)]
fn kinds(exts: Vec<String>) -> HashMap<String, String> {
    exts.into_iter().map(|e| (e.clone(), shell::kind(&e))).collect()
}
/// What a path typed by hand is: `folder`, `file` or nothing.
#[tauri::command(async)]
fn what(path: String) -> &'static str {
    let p = Path::new(&path);
    if p.is_dir() { "folder" } else if p.exists() { "file" } else { "" }
}
/// The beginning of a text file; nothing if it is something else.
#[tauri::command(async)]
fn read_text(path: String) -> Res<Option<String>> {
    use std::io::Read;
    let mut b = vec![];
    std::fs::File::open(path).and_then(|f| f.take(96 << 10).read_to_end(&mut b)).map_err(|e| e.to_string())?;
    if b.starts_with(&[0xff, 0xfe]) {
        return Ok(Some(String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())));
    }
    Ok((!b.contains(&0)).then(|| String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').into()))
}
static SEARCH: AtomicU32 = AtomicU32::new(0);
#[derive(Serialize, Clone)]
struct Found {
    id: u32,
    items: Vec<Item>,
    end: bool,
}
/// Answers with `found` events. A new search, also in another window, or `id` 0 ends the last one.
#[tauri::command(async)]
fn search(window: WebviewWindow, id: u32, dir: String, q: String, hidden: bool) {
    SEARCH.store(id, SeqCst);
    if id != 0 {
        places::search(&dir, &q, hidden, |items, end| SEARCH.load(SeqCst) == id && window.emit_to(window.label(), "found", Found { id, items, end }).is_ok());
    }
}

// Watching the folder on show

static WATCHES: Mutex<Option<HashMap<String, Vec<usize>>>> = Mutex::new(None);
fn unwatch(label: &str) {
    for h in WATCHES.lock().unwrap().get_or_insert_default().remove(label).unwrap_or_default() {
        let _ = unsafe { SetEvent(HANDLE(h as _)) };
    }
}
/// Tells the page about changes in the folders on show; there are several in columns.
#[tauri::command(async)]
fn watch(window: WebviewWindow, paths: Vec<String>) -> Res<()> {
    let label = window.label().to_string();
    unwatch(&label);
    for path in paths.into_iter().filter(|p| p.get(1..3) == Some(":\\")).take(24) {
        let stop = unsafe { CreateEventW(None, true, false, None) }.map_err(shell::text)?.0 as usize;
        WATCHES.lock().unwrap().get_or_insert_default().entry(label.clone()).or_default().push(stop);
        let (window, label) = (window.clone(), label.clone());
        std::thread::spawn(move || {
            places::watch(&path, HANDLE(stop as _), || drop(window.emit_to(&label, "touched", &path)));
            // Not closed while `unwatch` could still use it.
            let mut l = WATCHES.lock().unwrap();
            l.get_or_insert_default().values_mut().for_each(|v| v.retain(|h| *h != stop));
            let _ = unsafe { CloseHandle(HANDLE(stop as _)) };
        });
    }
    Ok(())
}

// Changing

#[derive(Serialize, Clone)]
struct Step {
    id: u32,
    done: u32,
    total: u32,
}
#[derive(Deserialize)]
struct Job {
    id: u32,
    kind: String,
    paths: Vec<String>,
    to: String,
    clash: String,
}
#[tauri::command(async)]
fn work(window: WebviewWindow, job: Job) -> Res<Vec<String>> {
    let kind = match job.kind.as_str() {
        "copy" => ops::Kind::Copy,
        "move" => ops::Kind::Move,
        "trash" => ops::Kind::Trash,
        "delete" => ops::Kind::Delete,
        _ => return Err("?".into()),
    };
    let tell = steps(window, job.id);
    ops::start(job.id, kind, job.paths, job.to, job.clash, move |done, total, _| tell(done, total))
}
/// Tells the page how far a work is, but not too often.
fn steps(window: WebviewWindow, id: u32) -> impl Fn(u32, u32) + Send + 'static {
    let last = AtomicU64::new(0);
    let begin = Instant::now();
    let label = window.label().to_string();
    move |done, total| {
        let now = begin.elapsed().as_millis() as u64;
        if now.saturating_sub(last.load(SeqCst)) > 60 {
            last.store(now, SeqCst);
            let _ = window.emit_to(&label, "step", Step { id, done, total });
        }
    }
}
#[tauri::command]
fn stop(id: u32) {
    ops::stop(id);
}
#[tauri::command(async)]
fn clashes(paths: Vec<String>, to: String) -> Vec<String> {
    ops::clashes(&paths, &to)
}
#[tauri::command(async)]
fn rename(path: String, name: String) -> Res<String> {
    let to = ops::rename(path.clone(), name)?;
    let _one = PLACES.lock().unwrap();
    let mut p = Places::load(&data("places.json"));
    if p.renamed(&path, &to) {
        let _ = p.save(&data("places.json"));
    }
    Ok(to)
}
static PLACES: Mutex<()> = Mutex::new(());
/// Where the icons of a folder lie.
#[tauri::command(async)]
fn places(path: String) -> Spots {
    Places::load(&data("places.json")).of(&path)
}
#[tauri::command(async)]
fn set_places(app: AppHandle, window: WebviewWindow, path: String, places: Spots) -> Res<()> {
    let _one = PLACES.lock().unwrap();
    let mut p = Places::load(&data("places.json"));
    p.set(&path, places);
    p.save(&data("places.json")).map_err(|e| e.to_string())?;
    let me = window.label().to_string();
    app.emit_filter("touched", path, |t| !own(t, &me)).map_err(|e| e.to_string())
}
#[tauri::command(async)]
fn make(dir: String, name: String, folder: bool) -> Res<String> {
    ops::make(dir, name, folder)
}
#[tauri::command(async)]
fn undo() -> Res<bool> {
    ops::undo()
}
#[tauri::command(async)]
fn has_bin(path: String) -> bool {
    ops::has_bin(&path)
}
#[tauri::command(async)]
fn clip_set(paths: Vec<String>, cut: bool) -> Res<()> {
    shell::sta(move || shell::clip_set(&paths, cut))
}
#[tauri::command(async)]
fn clip_get() -> Res<(Vec<String>, bool)> {
    shell::sta(shell::clip_get)
}
#[tauri::command(async)]
fn clip_clear() -> Res<()> {
    shell::sta(shell::clip_clear)
}

// The bin

#[tauri::command(async)]
fn bin_list() -> Res<bin::Bin> {
    bin::all()
}
#[tauri::command(async)]
fn bin_restore(window: WebviewWindow, id: u32, paths: Vec<String>) -> Res<Vec<String>> {
    let tell = steps(window, id);
    bin::restore(id, paths, move |done, total, _| tell(done, total))
}
#[tauri::command(async)]
fn bin_delete(window: WebviewWindow, id: u32, paths: Vec<String>) -> Res<()> {
    let tell = steps(window, id);
    bin::delete(id, paths, move |done, total, _| tell(done, total))
}
/// A panel of its own asks first and then empties it quickly.
#[tauri::command]
fn bin_empty() -> Res<()> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(exe).arg("--empty-bin").spawn().map(|c| drop(unsafe { AllowSetForegroundWindow(c.id()) })).map_err(|e| e.to_string())
}

// Opening

#[tauri::command(async)]
fn open(path: String, verb: String) -> Res<Option<String>> {
    if !matches!(verb.as_str(), "" | "runas" | "openas" | "print") {
        return Err("?".into());
    }
    if verb.is_empty() && (crate::viewer::view(&path) || crate::text::edit(&path)) {
        return Ok(None);
    }
    shell::sta(move || shell::open(&path, &verb))
}
/// Shows a file in Windows' own File Explorer.
#[tauri::command(async)]
fn explorer(path: String) -> Res<()> {
    use std::os::windows::process::CommandExt;
    let dir = Path::new(&path).is_dir();
    std::process::Command::new("explorer.exe").raw_arg(if dir { format!("\"{path}\"") } else { format!("/select,\"{path}\"") }).spawn().map(|_| ()).map_err(|e| e.to_string())
}
/// Runs `f` on the thread of the windows and waits for it. Menus and dragging need that thread.
fn on_main<T: Send + 'static>(window: &WebviewWindow, f: impl FnOnce(HWND) -> Res<T> + Send + 'static) -> Res<T> {
    let (tx, rx) = mpsc::channel();
    let h = window.hwnd().map_err(|e| e.to_string())?.0 as usize;
    window.run_on_main_thread(move || drop(tx.send(f(HWND(h as _))))).map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?
}
#[tauri::command(async)]
fn properties(window: WebviewWindow, path: String) -> Res<()> {
    // The dialog lives in the thread that asks for it.
    on_main(&window, move |_| shell::execute(&path, "", "properties").map(|_| ()))
}
#[tauri::command(async)]
fn menu(window: WebviewWindow, folder: String, paths: Vec<String>) -> Res<String> {
    on_main(&window, move |h| shell::menu(h, &folder, &paths))
}
#[tauri::command(async)]
fn drag(window: WebviewWindow, paths: Vec<String>) -> Res<()> {
    on_main(&window, move |h| shell::drag(h, &paths))
}
#[tauri::command]
fn drop_moves(from: String, to: String) -> bool {
    ops::drop_moves(&from, &to)
}
#[tauri::command(async)]
fn eject(app: AppHandle, path: String) -> Res<()> {
    // Our own watch would keep the drive busy.
    app.webview_windows().keys().for_each(|l| unwatch(l));
    std::thread::sleep(Duration::from_millis(250));
    shell::sta(move || shell::command(&path, s!("eject")))
}
#[tauri::command(async)]
fn new_window(app: AppHandle, at: String) -> Res<()> {
    show(&app, at)
}
/// Hands files to uDrop, which is another part of the same exe.
#[tauri::command(async)]
fn send(paths: Vec<String>) -> Res<()> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(exe).arg("--drop").args(paths).spawn().map(drop).map_err(|e| e.to_string())
}

// Programs

#[tauri::command(async)]
fn programs() -> Res<Vec<apps::App>> {
    apps::list()
}
/// What to remember of a program before it is removed, for `leftovers` after it.
#[tauri::command(async)]
fn trace(what: String, name: String, exe: String) -> Option<Trace> {
    apps::trace(&what, &name, &exe)
}
#[tauri::command(async)]
fn leftovers(trace: Trace) -> Vec<apps::Left> {
    // Uninstallers clean up for a moment after they are gone.
    std::thread::sleep(Duration::from_millis(1500));
    apps::leftovers(&trace)
}
/// New versions; `how` is `known` for what was found before, `` for a look when that is old, `again` for a look now.
#[tauri::command(async)]
fn new_versions(how: String) -> Res<updates::Known> {
    let f = data("updates.json");
    if how == "known" { Ok(updates::known(&f)) } else { updates::list(&f, how == "again") }
}
#[tauri::command(async)]
fn update_program(id: String) -> Res<&'static str> {
    updates::install(&data("updates.json"), &id)
}

// Who holds a file

#[tauri::command(async)]
fn held_by(app: AppHandle, paths: Vec<String>) -> Res<Vec<holders::Holder>> {
    // Our own watches would be in the way of what comes next.
    if paths.iter().any(|p| p.len() <= 3) {
        app.webview_windows().keys().for_each(|l| unwatch(l));
    }
    holders::find(paths)
}
#[tauri::command(async)]
fn close_program(exe: String, processes: Vec<holders::Process>, force: bool) -> Res<bool> {
    holders::close(exe, processes, force)
}

// Archives

#[tauri::command(async)]
fn archive_list(path: String, password: String) -> Res<serde_json::Value> {
    archives::list(path, password)
}
#[tauri::command(async)]
fn archive_set(path: String) -> Res<Vec<String>> {
    archives::set(path)
}
#[tauri::command(async)]
fn archive_unpack(window: WebviewWindow, id: u32, path: String, to: String, password: String, only: Option<Vec<String>>) -> Res<Vec<String>> {
    archives::unpack(id, path, to, password, only, steps(window, id))
}
#[tauri::command(async)]
fn archive_make(window: WebviewWindow, id: u32, paths: Vec<String>, to: String, plan: archives::Plan) -> Res<Vec<String>> {
    archives::make(id, paths, to, plan, steps(window, id))
}

// The map of a drive

#[tauri::command(async)]
fn map_start(path: String, again: bool, gentle: bool) {
    map::start(&path, again, gentle);
}
#[tauri::command(async)]
fn map_level(path: String) -> Option<map::Level> {
    map::level(&path)
}
#[tauri::command(async)]
fn map_forget(paths: Vec<String>) {
    map::forget(&paths);
}

#[tauri::command(async)]
fn remove_program(what: String) -> Res<bool> {
    apps::remove(&what)
}

/// What Windows tells every window: a drive came or went, our settings or its colours changed.
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, window: usize) -> LRESULT {
    static CHANGED: OnceLock<u32> = OnceLock::new();
    let changed = *CHANGED.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.SettingsChanged")) });
    let data = window as *mut WebviewWindow;
    unsafe {
        if m == changed || m == WM_SETTINGCHANGE || m == WM_DWMCOLORIZATIONCOLORCHANGED {
            let _ = (*data).emit_to((*data).label(), "changed", ());
        } else if m == WM_DEVICECHANGE {
            let _ = (*data).emit_to((*data).label(), "drives", ());
        } else if m == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(h, Some(proc), 1);
            drop(Box::from_raw(data));
        }
        DefSubclassProc(h, m, w, l)
    }
}

/// Opens a window. Never on the thread of the windows: making the page there would wait for itself.
fn show(app: &AppHandle, at: String) -> Res<()> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let n = COUNT.fetch_add(1, SeqCst);
    let label = format!("files-{n}");
    AT.lock().unwrap().get_or_insert_default().insert(label.clone(), at);
    let [w, h] = Prefs::load(&data("files.json")).size.map(|x| x as f64);
    let sk = std::fs::read_to_string(data("island.cfg")).ok().and_then(|t| model::parse_cfg(&t).get("lang").cloned()).filter(|l| l != "auto").map_or_else(
        || {
            let mut b = [0u16; 85];
            let n = unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut b) };
            String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]).starts_with("sk")
        },
        |l| l == "sk",
    );
    let mut b = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
        .title(if sk { "Súbory" } else { "Files" })
        .inner_size(w.clamp(640., 3000.), h.clamp(420., 2000.))
        .min_inner_size(640., 420.)
        .decorations(false)
        .transparent(true)
        .shadow(true)
        .visible(false)
        // For checks on a computer in use: nothing appears there.
        .initialization_script(if std::env::var_os("ULTRA_FILES_QUIET").is_some() { "window.QUIET = true" } else { "" });
    // A new window beside the one it came from.
    let front = app.webview_windows().into_values().find(|w| w.is_focused().unwrap_or(false));
    b = match front.and_then(|f| Some((f.outer_position().ok()?, f.scale_factor().ok()?, f.is_maximized().ok()?))) {
        Some((p, s, false)) => b.position(p.x as f64 / s + 28., p.y as f64 / s + 28.),
        _ => b.center(),
    };
    let w = b.build().map_err(|e| e.to_string())?;
    let hwnd = HWND(w.hwnd().map_err(|e| e.to_string())?.0 as _);
    let copy = w.clone();
    let hwnd = hwnd.0 as usize;
    let _ = w.run_on_main_thread(move || {
        let _ = unsafe { SetWindowSubclass(HWND(hwnd as _), Some(proc), 1, Box::into_raw(Box::new(copy)) as usize) };
    });
    let win = w.clone();
    w.on_window_event(move |e| match e {
        WindowEvent::CloseRequested { .. } => {
            if let (Ok(false), Ok(s), Ok(k)) = (win.is_maximized(), win.inner_size(), win.scale_factor()) {
                let path = data("files.json");
                let mut p = Prefs::load(&path);
                let size = [(s.width as f64 / k).round() as u32, (s.height as f64 / k).round() as u32];
                if p.size != size && size[0] >= 600 {
                    p.size = size;
                    let _ = p.save(&path);
                }
            }
        }
        WindowEvent::Destroyed => {
            unwatch(win.label());
            AT.lock().unwrap().get_or_insert_default().remove(win.label());
        }
        _ => {}
    });
    Ok(())
}

/// `icon://…/<path>?s=64&i=1`: the picture of a file, `i` for its icon only, `t` without empty edges.
fn icons(uri: &tauri::http::Uri) -> (String, i32, bool, bool) {
    let q = |k: &str| uri.query().unwrap_or("").split('&').find_map(|p| p.strip_prefix(k)).unwrap_or("").to_string();
    (decode(uri.path().trim_start_matches('/')), q("s=").parse().unwrap_or(64).clamp(16, 1600), q("i=") == "1", q("t=") == "1")
}
/// Undoes `encodeURIComponent`.
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        let hex = |n: usize| b.get(n).and_then(|c| (*c as char).to_digit(16));
        match (b[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(a), Some(c)) => {
                out.push((a * 16 + c) as u8);
                i += 3;
            }
            _ => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What follows `--files`. A thing to be shown selected in its folder goes to the page as `select:<path>`.
fn place(args: &[String]) -> String {
    match args {
        [a, path, ..] if a == "--select" => format!("select:{path}"),
        [a, ..] if a.eq_ignore_ascii_case("shell:RecycleBinFolder") => "bin".into(),
        [a, ..] => a.clone(),
        [] => String::new(),
    }
}
/// `args`: a place (`home`, `recents`, `apps`, `pc`, `bin`), a folder, or `--select` and a path. Opens the first or one more window.
pub fn main(context: tauri::Context, args: &[String]) {
    let first = place(args);
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            // Program, `--files`, place
            let (app, at) = (app.clone(), place(args.get(2..).unwrap_or_default()));
            std::thread::spawn(move || show(&app, at));
        }))
        .register_asynchronous_uri_scheme_protocol("icon", |_, request, answer| {
            let (path, side, only, tight) = icons(request.uri());
            shell::picture_later(path, side, only, Box::new(move |b| {
                let r = tauri::http::Response::builder().header("Content-Type", "image/bmp").header("Cache-Control", "max-age=86400");
                let r = match b {
                    Some(b) => r.body(if tight { model::trim(b) } else { b }),
                    None => r.status(404).header("Cache-Control", "no-store").body(vec![]),
                };
                answer.respond(r.expect("a plain answer"));
            }));
        })
        .setup(move |app| {
            let h = app.handle().clone();
            std::thread::spawn(move || {
                if let Err(e) = show(&h, first) {
                    let m = windows::core::HSTRING::from(e);
                    unsafe { MessageBoxW(None, PCWSTR(m.as_ptr()), w!("Ultra Accessories"), MB_ICONERROR) };
                    h.exit(1);
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![state, set_prefs, look, side, pc, list, places, set_places, recents, kinds, what, read_text, search, watch, work, stop, clashes, rename, make, undo, has_bin, clip_set, clip_get, clip_clear, open, explorer, properties, menu, drag, drop_moves, eject, new_window, send, programs, remove_program, trace, leftovers, new_versions, update_program, held_by, close_program, map_start, map_level, map_forget, archive_list, archive_set, archive_unpack, archive_make, bin_list, bin_restore, bin_delete, bin_empty])
        .run(context)
        .expect("the window of files could not start");
}
