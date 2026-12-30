//! The window where a picture is marked up. Its page is in `ui`, in the look of the file manager;
//! the picture goes there and back as a whole file, so nothing of it is written on the way.
use crate::{ocr, output, words};
use serde::Serialize;
use std::{
    collections::HashMap,
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};
use tauri::{
    ipc::{InvokeBody, Request, Response},
    Emitter, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use ultra_files::shell::{self, Res};
use windows::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{HiDpi::GetDpiForMonitor, HiDpi::MDT_EFFECTIVE_DPI, Shell::*, WindowsAndMessaging::*},
    },
};
use windows_registry::CURRENT_USER;

/// The file on show; it changes when a copy is saved.
static AT: Mutex<Option<PathBuf>> = Mutex::new(None);
fn at() -> PathBuf {
    AT.lock().unwrap().clone().unwrap_or_default()
}
fn values() -> HashMap<String, String> {
    ultra_files::model::parse_cfg(&String::from_utf8_lossy(&std::fs::read(crate::data_dir().join("island.cfg")).unwrap_or_default()))
}
fn off(e: impl ToString) -> String {
    e.to_string()
}
/// WIC and the recogniser want COM on their thread.
fn com<T: Send + 'static>(f: impl FnOnce() -> windows::core::Result<T> + Send + 'static) -> Res<T> {
    shell::sta(move || f().map_err(shell::text))
}

#[derive(Serialize)]
struct State {
    /// `island.cfg`, shared by all parts.
    values: HashMap<String, String>,
    accent: Option<String>,
    path: String,
    name: String,
}
#[tauri::command(async)]
fn state() -> State {
    let accent = CURRENT_USER.open(r"Software\Microsoft\Windows\DWM").and_then(|k| k.get_u32("AccentColor")).ok().map(|c| {
        let [r, g, b, _] = c.to_le_bytes();
        format!("#{r:02x}{g:02x}{b:02x}")
    });
    let p = at();
    State { values: values(), accent, path: p.to_string_lossy().into(), name: p.file_name().unwrap_or_default().to_string_lossy().into() }
}
#[tauri::command(async)]
fn picture() -> Res<Response> {
    std::fs::read(at()).map(Response::new).map_err(|_| "gone".into())
}

#[derive(Serialize)]
struct Found {
    lines: Vec<words::Line>,
    text: String,
    /// Windows can read Slovak.
    slovak: bool,
}
#[tauri::command(async)]
fn words() -> Res<Found> {
    let data = std::fs::read(at()).map_err(|_| "gone")?;
    com(move || {
        let lines = ocr::read(&output::read(&data)?)?;
        Ok(Found { text: words::text(&lines), lines, slovak: ocr::reads("sk") })
    })
}
/// Asks Windows to add what it needs to read Slovak. It asks for permission and takes a while.
#[tauri::command(async)]
fn add_slovak() -> Res<bool> {
    ocr::add_slovak()
}

/// What happens to the finished picture: `copy`, `save`, `more` (one more file), `pin` or `send`.
/// The body is a PNG, or empty when nothing was changed. Returns where the picture is now.
#[tauri::command(async)]
fn finish(request: Request<'_>) -> Res<String> {
    let what = request.headers().get("x-act").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
    let InvokeBody::Raw(new) = request.body() else { return Err("?".into()) };
    let from = at();
    let png = if new.is_empty() { None } else { Some(new.clone()) };
    let whole = |png: Option<Vec<u8>>| png.map_or_else(|| std::fs::read(&from).map_err(|_| "gone".to_string()), Ok);
    match what.as_str() {
        "copy" => {
            let data = whole(png)?;
            com(move || {
                let p = output::read(&data)?;
                // Any other kind of file becomes a PNG on the way.
                let data = if data.starts_with(b"\x89PNG") { data } else { output::png(&p)? };
                output::copy(&p, &data)
            })?;
        }
        "save" | "more" => {
            let to = output::place(&from, what == "more");
            if png.is_some() || to != from {
                output::write(&to, &whole(png)?).map_err(off)?;
            }
            *AT.lock().unwrap() = Some(to);
        }
        "pin" | "send" => {
            // As it is now, without touching the file of the user.
            let p = match png {
                Some(b) => output::save(&b, false).map_err(off)?,
                None => from,
            };
            let first: &[&OsStr] = if what == "pin" { &[OsStr::new("--shot"), OsStr::new("--pin")] } else { &[OsStr::new("--drop")] };
            output::start(&[first, &[p.as_os_str()]].concat());
        }
        _ => return Err("?".into()),
    }
    Ok(at().to_string_lossy().into())
}
#[tauri::command(async)]
fn copy_text(text: String) -> Res<()> {
    com(move || output::copy_text(&text))
}
#[tauri::command(async)]
fn reveal() -> Res<()> {
    let p = at();
    if values().get("files").is_some_and(|v| v == "1") {
        output::start(&[OsStr::new("--files"), OsStr::new("--select"), p.as_os_str()]);
        return Ok(());
    }
    // Quotes around the path alone, which is what the Explorer wants.
    use std::os::windows::process::CommandExt;
    std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", p.display())).spawn().map(drop).map_err(off)
}

/// Windows blurs what is behind a window since 11 22H2, if the user wants it to.
fn glass() -> bool {
    windows_version::OsVersion::current().build >= 22621 && CURRENT_USER.open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").and_then(|k| k.get_u32("EnableTransparency")).map_or(true, |v| v != 0)
}
/// The backdrop follows the theme of the page. Returns whether Windows blurs.
#[tauri::command]
fn look(window: WebviewWindow, theme: String) -> Res<bool> {
    use tauri::window::{Effect, EffectsBuilder};
    let theme = match theme.as_str() {
        "dark" => Some(tauri::Theme::Dark),
        "light" => Some(tauri::Theme::Light),
        _ => None,
    };
    window.set_theme(theme).map_err(off)?;
    window.set_effects(glass().then(|| EffectsBuilder::new().effect(Effect::Acrylic).build())).map_err(off)?;
    Ok(glass())
}
#[tauri::command(async)]
fn wall(window: WebviewWindow) -> Res<shell::Wall> {
    shell::wall(window.hwnd().map_err(off)?.0 as isize)
}
#[tauri::command(async)]
fn wall_picture(path: String) -> Res<Response> {
    shell::wall_picture(path).map(Response::new)
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, window: usize) -> LRESULT {
    static CHANGED: OnceLock<u32> = OnceLock::new();
    let changed = *CHANGED.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.SettingsChanged")) });
    let data = window as *mut WebviewWindow;
    unsafe {
        if m == changed || m == WM_SETTINGCHANGE || m == WM_DWMCOLORIZATIONCOLORCHANGED {
            let _ = (*data).emit_to((*data).label(), "changed", ());
        } else if m == WM_MOVE {
            let _ = (*data).emit_to((*data).label(), "moved", [l.0 as i16, (l.0 >> 16) as i16]);
        } else if m == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(h, Some(proc), 1);
            drop(Box::from_raw(data));
        }
        DefSubclassProc(h, m, w, l)
    }
}

/// Around a picture of this size, in dips; `most` is the room on the monitor.
fn size((w, h): (f64, f64), most: (f64, f64)) -> (f64, f64) {
    ((w + 48.0).clamp(760.0, (most.0 * 0.88).max(760.0)), (h + 172.0).clamp(480.0, (most.1 * 0.9).max(480.0)))
}
/// The monitor with the pointer: its middle and size in pixels, and its scale.
fn monitor() -> ((i32, i32), (i32, i32), f64) {
    let mut p = POINT::default();
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut x, mut y) = (96, 96);
    unsafe {
        let _ = GetCursorPos(&mut p);
        let h = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY);
        let _ = GetMonitorInfoW(h, &mut m);
        let _ = GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    let r = m.rcWork;
    (((r.left + r.right) / 2, (r.top + r.bottom) / 2), (r.right - r.left, r.bottom - r.top), x as f64 / 96.0)
}

fn show(app: &tauri::App) -> tauri::Result<()> {
    let (mid, room, s) = monitor();
    let pic = std::fs::read(at()).ok().and_then(|d| output::size(&d).ok()).unwrap_or((900, 600));
    let (w, h) = size((pic.0 as f64 / s, pic.1 as f64 / s), (room.0 as f64 / s, room.1 as f64 / s));
    let window = WebviewWindowBuilder::new(app, "shot-edit", WebviewUrl::App("index.html".into()))
        .title(crate::t("Úprava snímky", "Edit screenshot"))
        .inner_size(w, h)
        .min_inner_size(760.0, 420.0)
        .decorations(false)
        .transparent(true)
        .shadow(true)
        .visible(false)
        .build()?;
    // The scale of the monitor it was made on may be another one.
    let (pw, ph) = ((w * s).round() as i32, (h * s).round() as i32);
    window.set_position(tauri::PhysicalPosition::new(mid.0 - pw / 2, mid.1 - ph / 2))?;
    window.set_size(tauri::PhysicalSize::new(pw as u32, ph as u32))?;
    let hwnd = window.hwnd()?.0 as usize;
    let copy = window.clone();
    window.run_on_main_thread(move || {
        let _ = unsafe { SetWindowSubclass(HWND(hwnd as _), Some(proc), 1, Box::into_raw(Box::new(copy)) as usize) };
    })
}

pub fn edit(context: tauri::Context, path: &str) {
    *AT.lock().unwrap() = Some(Path::new(path).to_path_buf());
    let r = tauri::Builder::default()
        .setup(|app| show(app).map_err(Into::into))
        .invoke_handler(tauri::generate_handler![state, picture, words, add_slovak, finish, copy_text, reveal, look, wall, wall_picture])
        .run(context);
    if let Err(e) = r {
        crate::log(&format!("editor: {e}"));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_window_holds_the_picture() {
        let most = (1920.0, 1040.0);
        assert_eq!(super::size((1000.0, 500.0), most), (1048.0, 672.0));
        assert_eq!(super::size((20.0, 20.0), most), (760.0, 480.0));
        let (w, h) = super::size((3840.0, 2160.0), most);
        assert!((w - 1689.6).abs() < 0.1 && (h - 936.0).abs() < 0.1);
        assert_eq!(super::size((900.0, 900.0), (700.0, 400.0)), (760.0, 480.0));
    }
}
