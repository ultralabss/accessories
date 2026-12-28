//! Ultra Settings: the settings window of Ultra Accessories.
//! It runs only while it is open; the island is a separate program.
#![windows_subsystem = "windows"]

mod config;
#[cfg(windows)]
#[path = "windows.rs"]
mod os;
#[cfg(not(windows))]
#[path = "stub.rs"]
mod os;

use std::{collections::BTreeMap, path::PathBuf};
use tauri::{Manager, WebviewWindow};

fn data_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories")
}
fn cfg() -> PathBuf {
    data_dir().join("island.cfg")
}
fn island() -> Option<PathBuf> {
    let p = std::env::current_exe().ok()?.with_file_name("UltraIsland.exe");
    p.is_file().then_some(p)
}

#[derive(serde::Serialize)]
struct State {
    values: BTreeMap<String, String>,
    version: &'static str,
    /// UltraIsland.exe lies next to this program.
    installed: bool,
    running: bool,
    autostart: bool,
    /// What the running island says about the headphones, see its README.
    headset: BTreeMap<String, String>,
    /// Windows can blur what is behind the sidebar.
    glass: bool,
    /// The accent color chosen in Windows, as `#rrggbb`.
    windows_accent: Option<String>,
}

#[tauri::command]
fn state() -> Result<State, String> {
    let running = os::running();
    // Without the island the file is old.
    let headset = if running { config::parse(&config::read(&data_dir().join("headset.txt")).unwrap_or_default()) } else { BTreeMap::new() };
    Ok(State {
        values: config::parse(&config::read(&cfg()).map_err(|e| e.to_string())?),
        version: env!("CARGO_PKG_VERSION"),
        installed: island().is_some(),
        running,
        headset,
        autostart: os::autostart(),
        glass: os::glass(),
        windows_accent: os::accent(),
    })
}

#[tauri::command]
fn set(key: String, value: String) -> Result<(), String> {
    if !config::valid(&key, &value) {
        return Err(format!("invalid setting {key}"));
    }
    config::set(&cfg(), &key, &value).map_err(|e| e.to_string())?;
    os::broadcast();
    Ok(())
}

#[tauri::command]
fn set_running(on: bool) -> Result<(), String> {
    if on == os::running() {
        return Ok(());
    }
    if !on {
        return os::stop();
    }
    let exe = island().ok_or("UltraIsland.exe is missing")?;
    std::process::Command::new(exe).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_autostart(on: bool) -> Result<(), String> {
    let exe = island();
    if on && exe.is_none() {
        return Err("UltraIsland.exe is missing".into());
    }
    os::set_autostart(exe.filter(|_| on).as_deref())
}

/// The devices the island saw, for a request to support other headphones.
#[tauri::command]
fn headset_report() -> Result<String, String> {
    config::read(&data_dir().join("headset-report.txt")).map_err(|e| e.to_string())
}

/// False when Windows or another program already uses the shortcut.
#[tauri::command]
fn hotkey_free(keys: String) -> bool {
    config::hotkey(&keys).is_some_and(|(m, k)| os::hotkey_free(m, k))
}

#[tauri::command]
fn open_data() -> Result<(), String> {
    let d = data_dir();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer.exe").arg(d).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// The backdrop behind the sidebar follows the theme of the page.
#[tauri::command]
fn look(window: WebviewWindow, theme: String) -> Result<(), String> {
    use tauri::window::{Effect, EffectsBuilder};
    let theme = match theme.as_str() {
        "dark" => Some(tauri::Theme::Dark),
        "light" => Some(tauri::Theme::Light),
        _ => None,
    };
    window.set_theme(theme).map_err(|e| e.to_string())?;
    let fx = os::glass().then(|| EffectsBuilder::new().effect(Effect::Acrylic).build());
    window.set_effects(fx).map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .setup(|app| {
            if let Some(w) = app.get_webview_window("main") {
                os::watch(&w)?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![state, set, set_running, set_autostart, hotkey_free, headset_report, open_data, look])
        .run(tauri::generate_context!())
        .expect("the settings window could not start");
}
