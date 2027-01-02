//! The island process, start with Windows, and messages between the two programs.
use std::sync::OnceLock;
use tauri::{Emitter, WebviewWindow};
use windows::{
    core::{w, BOOL},
    Win32::{
        Foundation::*,
        Globalization::GetUserDefaultUILanguage,
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};
use windows_registry::CURRENT_USER;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager remembers that the user turned a start entry off.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NAME: &str = "Ultra Accessories";
/// The entry of versions that were separate programs.
const OLD_NAME: &str = "Ultra Island";

fn changed() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.SettingsChanged")) })
}
pub fn broadcast() {
    let _ = unsafe { PostMessageW(Some(HWND_BROADCAST), changed(), WPARAM(0), LPARAM(0)) };
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, window: usize) -> LRESULT {
    // Also when the accent color or transparency of Windows changes.
    if m == changed() || m == WM_SETTINGCHANGE || m == WM_DWMCOLORIZATIONCOLORCHANGED {
        // The box lives as long as the program, which ends with this window.
        let _ = unsafe { &*(window as *const WebviewWindow) }.emit("changed", ());
    }
    unsafe { DefSubclassProc(h, m, w, l) }
}
/// Tells the page when the island has changed the settings.
pub fn watch(w: &WebviewWindow) -> Result<(), Box<dyn std::error::Error>> {
    let h = HWND(w.hwnd()?.0 as _);
    let data = Box::into_raw(Box::new(w.clone())) as usize;
    let _ = unsafe { SetWindowSubclass(h, Some(proc), 1, data) };
    Ok(())
}

fn window() -> Option<HWND> {
    unsafe { FindWindowW(w!("UltraIslandInput"), None) }.ok()
}
pub fn running() -> bool {
    window().is_some()
}
pub fn stop() -> Result<(), String> {
    let Some(h) = window() else { return Ok(()) };
    unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) }.map_err(|e| e.message())
}

pub fn autostart() -> bool {
    let entry = CURRENT_USER.open(RUN).and_then(|k| k.get_string(NAME)).is_ok();
    let off = CURRENT_USER.open(APPROVED).and_then(|k| k.get_value(NAME)).is_ok_and(|v| v.first().is_some_and(|b| b & 1 == 1));
    entry && !off
}
pub fn set_autostart(on: bool) -> Result<(), String> {
    let run = CURRENT_USER.create(RUN).map_err(|e| e.message())?;
    if let Ok(k) = CURRENT_USER.options().read().write().open(APPROVED) {
        let _ = k.remove_value(NAME);
    }
    let _ = run.remove_value(OLD_NAME);
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        run.set_string(NAME, format!("\"{}\" --autostart", exe.display())).map_err(|e| e.message())
    } else if run.get_string(NAME).is_ok() {
        run.remove_value(NAME).map_err(|e| e.message())
    } else {
        Ok(())
    }
}
/// Each version has its own folder, so the entry has to follow the one in use.
pub fn refresh_autostart() {
    let old = CURRENT_USER.open(RUN).and_then(|k| k.get_string(OLD_NAME)).is_ok();
    if autostart() || old {
        let _ = set_autostart(true);
    }
}

unsafe extern "system" fn close_if_settings(h: HWND, _: LPARAM) -> BOOL {
    unsafe {
        let (mut title, mut class) = ([0; 64], [0; 64]);
        let (t, c) = (GetWindowTextW(h, &mut title) as usize, GetClassNameW(h, &mut class) as usize);
        if String::from_utf16_lossy(&title[..t]) == "Ultra Accessories" && String::from_utf16_lossy(&class[..c]) == "Tauri Window" {
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    true.into()
}
pub fn close_settings() {
    let _ = unsafe { EnumWindows(Some(close_if_settings), LPARAM(0)) };
}
/// Makes the device of this computer if there is none yet, and gives it a name.
pub fn make_device(name: Option<&str>) -> Result<(), String> {
    match name {
        Some(n) => ultra_drop::device::rename(n),
        None => ultra_drop::device::me(),
    }
    .map(|_| ())
}

/// The bar, the desktop, the frames and the helpers put back what they changed before they end.
pub fn close_parts() {
    for class in [w!("UltraBarInput"), w!("UltraDesktopInput"), w!("UltraFrameInput"), w!("UltraSearch"), w!("UltraSwitch"), w!("UltraHelpers"), w!("UltraDrop"), w!("UltraWidgets"), w!("UltraLock"), w!("UltraShot"), w!("UltraRecord"), w!("UltraDictate"), w!("UltraSaver")] {
        if let Ok(h) = unsafe { FindWindowW(class, None) } {
            let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
    }
    // Any number of screenshots can be pinned to the screen.
    let mut last = None;
    while let Ok(h) = unsafe { FindWindowExW(None, last, w!("UltraShotPin"), None) } {
        let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        last = Some(h);
    }
}

/// Connects the island to Discord, or ends it.
pub fn discord(on: bool) -> Result<(), String> {
    let h = window().ok_or("the island is off")?;
    unsafe { PostMessageW(Some(h), RegisterWindowMessageW(w!("UltraAccessories.Discord")), WPARAM(if on { 1 } else { 2 }), LPARAM(0)) }.map_err(|e| e.message())
}

/// Asks the helpers how much from before the restart is not open; `open` makes them open it.
pub fn reopen(open: bool) -> usize {
    unsafe {
        let Ok(h) = FindWindowW(w!("UltraHelpers"), None) else { return 0 };
        let mut n = 0;
        if open {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid);
        }
        SendMessageTimeoutW(h, RegisterWindowMessageW(w!("UltraAccessories.Reopen")), WPARAM(open as usize), LPARAM(0), SMTO_ABORTIFHUNG, 500, Some(&mut n));
        n
    }
}

pub fn hotkey_free(m: u32, k: u32) -> bool {
    unsafe {
        let ok = RegisterHotKey(None, 1, HOT_KEY_MODIFIERS(m), k).is_ok();
        if ok {
            let _ = UnregisterHotKey(None, 1);
        }
        ok
    }
}

/// The language of our texts outside the pages.
pub fn slovak() -> bool {
    match crate::settings::value("lang").as_deref() {
        Some("sk") => true,
        Some("en") => false,
        _ => (unsafe { GetUserDefaultUILanguage() }) & 0x3ff == 0x1b,
    }
}

/// Off when transparency is off in Windows. The system backdrop needs Windows 11 22H2; the older blur makes moving the window slow.
pub fn glass() -> bool {
    let on = CURRENT_USER.open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").and_then(|k| k.get_u32("EnableTransparency"));
    windows_version::OsVersion::current().build >= 22621 && on.unwrap_or(1) != 0
}

/// What others see this computer as; nothing is written for it.
pub fn device() -> Option<String> {
    Some(ultra_drop::device::look().name)
}
pub fn rename_device(name: &str) -> Result<(), String> {
    ultra_drop::device::rename(name).map(|_| ())
}
/// Nobody while signing in does not exist.
pub fn account() -> Option<serde_json::Value> {
    ultra_drop::account::state().and_then(|a| serde_json::to_value(a).ok())
}

/// Our windows are web pages. Windows 11 always has what shows them, a few computers with Windows 10 do not.
/// Without it the user is asked to get it from Microsoft, instead of nothing happening.
pub fn webview() -> bool {
    if tauri::webview_version().is_ok() {
        return true;
    }
    let sk = unsafe { GetUserDefaultUILanguage() } & 0x3ff == 0x1b;
    let ask = if sk {
        w!("Toto okno potrebuje Microsoft Edge WebView2, ktorý v tomto počítači chýba.\n\nOtvoriť stránku Microsoftu, kde sa dá stiahnuť? Po inštalácii otvor okno znova.")
    } else {
        w!("This window needs Microsoft Edge WebView2, which is missing on this computer.\n\nOpen Microsoft's page to download it? Open the window again after installing it.")
    };
    unsafe {
        if MessageBoxW(None, ask, w!("Ultra Accessories"), MB_YESNO | MB_ICONINFORMATION | MB_SETFOREGROUND) == IDYES {
            ShellExecuteW(None, w!("open"), w!("https://developer.microsoft.com/microsoft-edge/webview2/consumer/"), None, None, SW_SHOWNORMAL);
        }
    }
    false
}

/// The blur of Windows behind the window. `dark` is what the page is. On the thread of the window.
pub fn backdrop(w: &WebviewWindow, dark: bool) -> Result<(), String> {
    ultra_files::backdrop(w.hwnd().map_err(|e| e.to_string())?.0 as isize, dark, glass());
    Ok(())
}

pub fn accent() -> Option<String> {
    let [r, g, b, _] = CURRENT_USER.open(r"Software\Microsoft\Windows\DWM").and_then(|k| k.get_u32("AccentColor")).ok()?.to_le_bytes();
    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

/// Whether Windows can read Slovak letters in a picture.
pub fn reads_slovak() -> bool {
    ultra_shots::reads("sk")
}
pub fn add_slovak() -> Result<bool, String> {
    ultra_shots::add_slovak()
}

/// Enters the viewer of pictures and videos in Windows or takes it out.
pub fn viewer(on: bool) {
    if !on {
        ultra_viewer::defaults::leave(false);
    } else if let Err(e) = ultra_viewer::defaults::enter(ultra_viewer::slovak()) {
        eprintln!("viewer: {e}");
    }
}
/// The main types of pictures and videos, and which of them Windows opens with us.
pub fn viewer_types() -> Vec<serde_json::Value> {
    ultra_viewer::defaults::state().into_iter().filter_map(|d| serde_json::to_value(d).ok()).collect()
}
/// Opens our page among the default apps of Windows, where the user confirms them.
pub fn viewer_ask() -> Result<(), String> {
    viewer(true);
    ultra_viewer::defaults::ask()
}

/// The same for text files.
pub fn text(on: bool) {
    if !on {
        ultra_text::defaults::leave(false);
    } else if let Err(e) = ultra_text::defaults::enter(ultra_text::slovak()) {
        eprintln!("text: {e}");
    }
}
pub fn text_types() -> Vec<serde_json::Value> {
    ultra_text::defaults::state().into_iter().filter_map(|d| serde_json::to_value(d).ok()).collect()
}
pub fn text_ask() -> Result<(), String> {
    text(true);
    ultra_text::defaults::ask()
}
