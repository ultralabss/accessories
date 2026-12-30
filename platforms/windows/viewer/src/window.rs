//! The windows and what their page may ask for. One process holds all windows and ends with the last.
use crate::{defaults, media, model, model::Memory};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, OpenOptions},
    io::{Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU32, Ordering::SeqCst},
        Mutex, OnceLock,
    },
    time::SystemTime,
};
use tauri::{AppHandle, Emitter, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use ultra_files::{
    ops,
    places::{self, Item},
    shell::{self, text, Res},
};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        Storage::FileSystem::{ReplaceFileW, REPLACE_FILE_FLAGS},
        System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL},
        UI::{Shell::{PropertiesSystem::*, *}, WindowsAndMessaging::*},
    },
};
use windows_registry::CURRENT_USER;

fn data(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories").join(name)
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

/// The file a window begins with, by its label.
static AT: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
static MEMORY: Mutex<()> = Mutex::new(());

#[derive(Serialize)]
struct State {
    /// `island.cfg`, shared by all parts.
    values: HashMap<String, String>,
    accent: Option<String>,
    at: String,
    volume: f64,
    muted: bool,
    strip: bool,
    info: bool,
    /// Seconds a double click may take.
    double: f64,
}
#[tauri::command(async)]
fn state(window: WebviewWindow) -> State {
    let accent = CURRENT_USER.open(r"Software\Microsoft\Windows\DWM").and_then(|k| k.get_u32("AccentColor")).ok().map(|c| {
        let [r, g, b, _] = c.to_le_bytes();
        format!("#{r:02x}{g:02x}{b:02x}")
    });
    let m = Memory::load(&data("viewer.json"));
    State {
        values: values(),
        accent,
        at: AT.lock().unwrap().as_ref().and_then(|m| m.get(window.label()).cloned()).unwrap_or_default(),
        volume: m.volume,
        muted: m.muted,
        strip: m.strip,
        info: m.info,
        double: unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() } as f64 / 1000.0,
    }
}
fn memory<T>(f: impl FnOnce(&mut Memory) -> T) -> Res<T> {
    let _one = MEMORY.lock().unwrap();
    let mut m = Memory::load(&data("viewer.json"));
    let old = m.clone();
    let r = f(&mut m);
    if m != old {
        m.save(&data("viewer.json")).map_err(|e| e.to_string())?;
    }
    Ok(r)
}
#[tauri::command(async)]
fn keep(volume: Option<f64>, muted: Option<bool>, strip: Option<bool>, info: Option<bool>) -> Res<()> {
    memory(|m| {
        m.volume = volume.unwrap_or(m.volume).clamp(0.0, 1.0);
        m.muted = muted.unwrap_or(m.muted);
        m.strip = strip.unwrap_or(m.strip);
        m.info = info.unwrap_or(m.info);
    })
}
#[tauri::command(async)]
fn leave(path: String, at: f64, long: f64) -> Res<()> {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    memory(|m| m.leave(&path, at, long, now))
}
#[tauri::command(async)]
fn left(path: String) -> Option<f64> {
    Memory::load(&data("viewer.json")).left.get(&path.to_lowercase()).map(|v| v.0)
}

#[derive(Serialize)]
struct One {
    #[serde(flatten)]
    item: Item,
    video: bool,
    /// The page shows the file itself; otherwise Windows reads it.
    plain: bool,
}
#[derive(Serialize)]
struct Folder {
    items: Vec<One>,
    by: String,
    down: bool,
}
/// The pictures and videos beside a file, and the order the file manager has there.
#[tauri::command(async)]
fn folder(path: String) -> Res<Folder> {
    let dir = Path::new(&path).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    let mut l = places::list(&dir).unwrap_or_default();
    if !l.iter().any(|i| i.p.eq_ignore_ascii_case(&path)) {
        l.push(places::describe(Path::new(&path), &fs::metadata(&path).map_err(|_| "gone")?));
    }
    let items = l.into_iter().filter(|i| !i.d && (!i.h || i.p.eq_ignore_ascii_case(&path))).filter_map(|item| model::kind(&item.p).map(|t| One { video: t.kind == model::Kind::Video, plain: !t.mime.is_empty(), item })).collect();
    let known = |id| places::known(id).unwrap_or_default();
    let (by, down) = model::order(&fs::read(data("files.json")).unwrap_or_default(), &dir, &known("downloads"), &known("pictures"));
    Ok(Folder { items, by, down })
}

/// What Windows knows about a file, in its own words.
#[tauri::command(async)]
fn facts(path: String) -> BTreeMap<&'static str, String> {
    const ASK: [(&str, PCWSTR); 10] = [
        ("camera", w!("System.Photo.CameraModel")),
        ("lens", w!("System.Photo.LensModel")),
        ("taken", w!("System.Photo.DateTaken")),
        ("aperture", w!("System.Photo.FNumber")),
        ("exposure", w!("System.Photo.ExposureTime")),
        ("iso", w!("System.Photo.ISOSpeed")),
        ("focal", w!("System.Photo.FocalLength")),
        ("rate", w!("System.Video.FrameRate")),
        ("bits", w!("System.Video.TotalBitrate")),
        ("coded", w!("System.Media.DateEncoded")),
    ];
    shell::sta(move || unsafe {
        let s: IPropertyStore = SHGetPropertyStoreFromParsingName(&HSTRING::from(&path), None, GPS_DEFAULT).map_err(text)?;
        let mut out = BTreeMap::new();
        for (id, name) in ASK {
            let mut k = PROPERTYKEY::default();
            if PSGetPropertyKeyFromName(name, &mut k).is_err() {
                continue;
            }
            let Ok(v) = s.GetValue(&k) else { continue };
            if v.is_empty() {
                continue;
            }
            if let Ok(t) = PSFormatForDisplayAlloc(&k, &v, PDFF_DEFAULT) {
                // Windows puts marks for the direction of writing around dates.
                let t: String = t.to_string().map(|s| { CoTaskMemFree(Some(t.0 as _)); s }).unwrap_or_default().chars().filter(|c| !matches!(c, '\u{200e}' | '\u{200f}')).collect();
                if !t.trim().is_empty() {
                    out.insert(id, t.trim().to_string());
                }
            }
        }
        Ok(out)
    })
    .unwrap_or_default()
}
#[tauri::command(async)]
fn inside(path: String) -> Res<model::Inside> {
    media::inside(&path)
}
/// Subtitles beside a video that have its name: `film.srt`, `film.sk.srt`.
#[tauri::command(async)]
fn subtitles(path: String) -> Vec<String> {
    let p = Path::new(&path);
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut l: Vec<_> = p.parent().and_then(|d| fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.path()).filter(|f| {
        let n = f.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        n.strip_prefix(&stem).and_then(|r| r.strip_suffix(".srt").or(r.strip_suffix(".vtt"))).is_some_and(|r| r.is_empty() || r.starts_with('.') && r.len() < 24)
    }).map(|f| f.to_string_lossy().into_owned()).collect();
    l.sort();
    l
}

// Changing

/// Turns a JPEG by quarters to the right, without packing it again. `turn` as an error: this one cannot be.
#[tauri::command(async)]
fn turn(path: String, quarters: u32) -> Res<()> {
    let e = |e: std::io::Error| if e.kind() == std::io::ErrorKind::PermissionDenied { "denied".to_string() } else { e.to_string() };
    let b = fs::read(&path).map_err(e)?;
    match model::turn(&b, quarters).ok_or("turn")? {
        model::Turn::Patch(at, v) => {
            let mut f = OpenOptions::new().write(true).open(&path).map_err(e)?;
            f.seek(SeekFrom::Start(at)).and_then(|_| f.write_all(&v)).map_err(e)
        }
        model::Turn::Insert(at, part) => {
            // Whole beside the old one first, then in its place, which keeps the dates and rights of the old one.
            let new = format!("{path}.{}.tmp", std::process::id());
            let done = fs::File::create_new(&new).and_then(|mut f| {
                f.write_all(&b[..at])?;
                f.write_all(&part)?;
                f.write_all(&b[at..])?;
                f.sync_all()
            });
            let done = done.map_err(e).and_then(|_| unsafe { ReplaceFileW(&HSTRING::from(&path), &HSTRING::from(&new), None, REPLACE_FILE_FLAGS(0), None, None) }.map_err(text));
            if done.is_err() {
                let _ = fs::remove_file(&new);
            }
            done
        }
    }
}
#[tauri::command(async)]
fn trash(path: String) -> Res<()> {
    static ID: AtomicU32 = AtomicU32::new(1);
    ops::start(ID.fetch_add(1, SeqCst), ops::Kind::Trash, vec![path], String::new(), String::new(), |_, _, _| {}).map(|_| ())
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
fn wallpaper(path: String) -> Res<()> {
    shell::sta(move || unsafe {
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).map_err(text)?;
        d.SetWallpaper(None, &HSTRING::from(path)).map_err(text)
    })
}
#[tauri::command(async)]
fn copy_file(path: String) -> Res<()> {
    shell::sta(move || shell::clip_set(&[path], false))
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
/// Our editor of screenshots. It writes over our own screenshots only, else its result is a new file beside the picture.
#[tauri::command(async)]
fn edit(path: String) -> Res<()> {
    part(&["--shot", "--edit", &path])
}
/// The text in a picture goes to the clipboard, and the island says so.
#[tauri::command(async)]
fn read(path: String) -> Res<()> {
    part(&["--shot", "--read", &path])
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
#[tauri::command(async)]
fn print(path: String) -> Res<()> {
    shell::sta(move || shell::open(&path, "print").map(|_| ()))
}
#[tauri::command(async)]
fn store(what: String) -> Res<()> {
    defaults::store(&what)
}

/// The largest size with the shape of a picture that leaves some desktop around it, never larger than the picture itself.
fn fitting(w: f64, h: f64, room: (f64, f64), k: f64) -> (f64, f64) {
    let (w, h) = (w.max(1.0), h.max(1.0));
    let z = (room.0 * 0.8 / w).min(room.1 * 0.84 / h).min(1.0);
    // Room for the buttons, in the shape of the picture where there is place for that.
    let least = ((620.0 * k) / (w * z)).max((400.0 * k) / (h * z)).max(1.0);
    let z = z * least;
    ((w * z).min(room.0 * 0.9).max(620.0 * k).min(room.0), (h * z).min(room.1 * 0.9).max(400.0 * k).min(room.1))
}
/// Gives the window the shape of its first picture, `w` by `h` pixels, in the middle of its monitor.
#[tauri::command(async)]
fn fit(window: WebviewWindow, w: f64, h: f64) -> Res<()> {
    let e = |e: tauri::Error| e.to_string();
    if window.is_maximized().map_err(e)? || window.is_fullscreen().map_err(e)? {
        return Ok(());
    }
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(MonitorFromWindow(HWND(window.hwnd().map_err(e)?.0 as _), MONITOR_DEFAULTTONEAREST), &mut m) };
    let r = m.rcWork;
    let room = ((r.right - r.left) as f64, (r.bottom - r.top) as f64);
    let (w, h) = fitting(w, h, room, window.scale_factor().map_err(e)?);
    window.set_size(tauri::PhysicalSize::new(w.round() as u32, h.round() as u32)).map_err(e)?;
    // Windows of several pictures do not lie exactly on each other.
    let n = window.label().rsplit('-').next().and_then(|n| n.parse::<i32>().ok()).unwrap_or(0) % 6;
    let at = |from: i32, room: f64, own: f64| from + (((room - own) / 2.0) as i32 + n * 26).min((room - own) as i32).max(0);
    window.set_position(tauri::PhysicalPosition::new(at(r.left, room.0, w), at(r.top, room.1, h))).map_err(e)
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

/// Opens a window. Never on the thread of the windows: making the page there would wait for itself.
fn show(app: &AppHandle, at: String) -> Res<()> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let label = format!("view-{}", COUNT.fetch_add(1, SeqCst));
    AT.lock().unwrap().get_or_insert_default().insert(label.clone(), at);
    let w = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
        .title(defaults::NAME)
        .inner_size(960., 640.)
        .min_inner_size(520., 340.)
        .center()
        .decorations(false)
        .shadow(true)
        .visible(false)
        .background_color(tauri::window::Color(20, 20, 22, 255))
        // For checks on a computer in use: nothing appears there, and nothing sounds.
        .initialization_script(if std::env::var_os("ULTRA_VIEW_QUIET").is_some() { "window.QUIET = true" } else { "" })
        .build()
        .map_err(|e| e.to_string())?;
    let hwnd = w.hwnd().map_err(|e| e.to_string())?.0 as usize;
    let copy = w.clone();
    let _ = w.run_on_main_thread(move || {
        let _ = unsafe { SetWindowSubclass(HWND(hwnd as _), Some(proc), 1, Box::into_raw(Box::new(copy)) as usize) };
    });
    w.on_window_event(move |e| {
        if let WindowEvent::Destroyed = e {
            AT.lock().unwrap().get_or_insert_default().remove(&label);
        }
    });
    Ok(())
}

/// `args`: the path of a picture or video. Opens the first or one more window. `context` is made only when it is needed.
pub fn main(context: impl FnOnce() -> Option<tauri::Context>, args: &[String]) {
    let Some(first) = args.first().cloned() else { return };
    // Switched off, or a file of a type we do not know: whatever opened it before opens it now.
    let context = (crate::on() && model::kind(&first).is_some()).then(context).flatten();
    // A window of a process that already runs may come to the front.
    let _ = unsafe { AllowSetForegroundWindow(u32::MAX) };
    let Some(context) = context else {
        if let Err(e) = defaults::hand_on(&first) {
            eprintln!("open: {e}");
        }
        return;
    };
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            // Program, `--view`, path
            if let Some(at) = args.get(2).cloned() {
                let app = app.clone();
                std::thread::spawn(move || show(&app, at));
            }
        }))
        .register_asynchronous_uri_scheme_protocol("media", |_, q, a| {
            std::thread::spawn(move || a.respond(media::answer(&q)));
        })
        // `thumb://…/<path>?s=96`: the small picture of a file
        .register_asynchronous_uri_scheme_protocol("thumb", |_, q, a| {
            let side = q.uri().query().and_then(|q| q.strip_prefix("s=")).and_then(|q| q.split('&').next()).and_then(|s| s.parse().ok()).unwrap_or(96).clamp(16, 512);
            shell::picture_later(model::decode(q.uri().path().trim_start_matches('/')), side, false, Box::new(move |b| {
                let r = tauri::http::Response::builder().header("Content-Type", "image/bmp").status(if b.is_some() { 200 } else { 404 });
                a.respond(r.body(b.unwrap_or_default()).expect("a plain answer"));
            }));
        })
        .setup(move |app| {
            let h = app.handle().clone();
            std::thread::spawn(move || {
                if let Err(e) = show(&h, first) {
                    let m = HSTRING::from(e);
                    unsafe { MessageBoxW(None, &m, w!("Ultra Accessories"), MB_ICONERROR) };
                    h.exit(1);
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![state, keep, leave, left, folder, facts, inside, subtitles, turn, trash, undo, has_bin, wallpaper, copy_file, reveal, send, edit, read, apps, open_with, print, store, fit])
        .run(context)
        .expect("the window of the viewer could not start");
}

#[cfg(test)]
mod tests {
    use super::fitting;

    #[test]
    fn windows_have_the_shape_of_the_picture() {
        let room = (1920.0, 1040.0);
        // A photo of a phone, a screenshot of the whole monitor, a small icon, a long strip
        let (w, h) = fitting(3024.0, 4032.0, room, 1.0);
        assert!((w / h - 0.75).abs() < 0.01 && h < 1040.0 && w >= 620.0);
        let (w, h) = fitting(1920.0, 1080.0, room, 1.0);
        assert!((w / h - 16.0 / 9.0).abs() < 0.01 && w <= 1536.1);
        assert_eq!(fitting(32.0, 32.0, room, 1.0), (620.0, 620.0));
        let (w, h) = fitting(1000.0, 20000.0, room, 1.0);
        assert!(w >= 620.0 && h <= 1040.0);
    }
    #[test]
    fn a_jpeg_is_turned_on_the_disk() {
        let p = std::env::temp_dir().join(format!("ultra-turn-{}.jpg", std::process::id()));
        std::fs::write(&p, [0xff, 0xd8, 0xff, 0xdb, 0, 3, 9, 0xff, 0xda, 0, 2, 7]).unwrap();
        let path = p.display().to_string();
        super::turn(path.clone(), 1).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().len(), 12 + 36);
        super::turn(path.clone(), 1).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().len(), 12 + 36);
        std::fs::write(&p, "no picture").unwrap();
        assert_eq!(super::turn(path, 1), Err("turn".into()));
        std::fs::remove_file(p).unwrap();
    }
}
