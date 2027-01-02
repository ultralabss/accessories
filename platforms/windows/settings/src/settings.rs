//! The settings window. It is a process of its own and runs only while it is open.
use crate::{account::*, config, lock::*, modes::*, os};
use std::{collections::BTreeMap, path::PathBuf};
use tauri::{Emitter, Manager, WebviewWindow};

fn data_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories")
}
fn cfg() -> PathBuf {
    data_dir().join("island.cfg")
}

/// The first setup is not finished, so no part may run yet.
pub fn setup_ahead() -> bool {
    config::setup_ahead(&data_dir())
}
/// A switch that is on unless it was turned off.
pub fn on(key: &str) -> bool {
    config::read(&cfg()).map_or(true, |t| config::parse(&t).get(key).is_none_or(|v| v != "0"))
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn value(key: &str) -> Option<String> {
    config::parse(&config::read(&cfg()).ok()?).remove(key)
}

#[derive(serde::Serialize)]
struct State {
    values: BTreeMap<String, String>,
    version: &'static str,
    running: bool,
    autostart: bool,
    /// What the running island says about the headphones, see its README.
    headset: BTreeMap<String, String>,
    /// Windows can blur what is behind the sidebar.
    glass: bool,
    /// The accent color chosen in Windows, as `#rrggbb`.
    windows_accent: Option<String>,
    /// The first setup is not finished: `running` then says whether the island will start.
    setup: bool,
    /// The name of this computer for devices nearby.
    device: Option<String>,
    account: Option<serde_json::Value>,
    /// There is a server to sign in to.
    account_ready: bool,
    /// Types of pictures and videos: `ext`, `video`, and `ours` if Windows opens them with us.
    viewer_types: Vec<serde_json::Value>,
    text_types: Vec<serde_json::Value>,
}

#[tauri::command]
fn state() -> Result<State, String> {
    let setup = setup_ahead();
    let running = if setup { on("island") } else { os::running() };
    // Without the island the file is old.
    let headset = if running { config::parse(&config::read(&data_dir().join("headset.txt")).unwrap_or_default()) } else { BTreeMap::new() };
    Ok(State {
        values: config::parse(&config::read(&cfg()).map_err(|e| e.to_string())?),
        version: env!("CARGO_PKG_VERSION"),
        running,
        headset,
        autostart: os::autostart(),
        glass: os::glass(),
        windows_accent: os::accent(),
        setup,
        device: os::device(),
        account: os::account(),
        account_ready: ready(),
        viewer_types: os::viewer_types(),
        text_types: os::text_types(),
    })
}

#[tauri::command]
fn set(values: Vec<(String, String)>) -> Result<(), String> {
    if let Some((key, _)) = values.iter().find(|(k, v)| !config::valid(k, v)) {
        return Err(format!("invalid setting {key}"));
    }
    config::set(&cfg(), &values).map_err(|e| e.to_string())?;
    os::broadcast();
    if let Some((_, v)) = values.iter().find(|(k, _)| k == "viewer") {
        os::viewer(v == "1");
    }
    #[cfg(windows)]
    if let Some((_, v)) = values.iter().find(|(k, _)| k == "updates") {
        if v == "0" {
            crate::install::stop();
        } else if !setup_ahead() {
            let _ = crate::start("--update --background");
        }
    }
    if let Some((_, v)) = values.iter().find(|(k, _)| k == "text") {
        os::text(v == "1");
    }
    Ok(())
}

#[tauri::command(async)]
fn update_state() -> crate::update::State {
    #[cfg(windows)]
    let working = crate::install::working();
    #[cfg(not(windows))]
    let working = false;
    crate::update::state(working)
}
/// Asks for a newer version and downloads it, also while updates are off.
#[tauri::command]
fn update_look() -> Result<(), String> {
    crate::start("--update --now").map_err(|e| e.to_string())
}
/// Closes everything, this window too, and starts the new version.
#[tauri::command]
fn update_install() -> Result<(), String> {
    crate::start("--update --install").map_err(|e| e.to_string())
}

/// Closes everything and takes the program out of Windows; `undo` gives back what the optimization changed, `all`
/// deletes what the user has here.
#[tauri::command]
fn uninstall(undo: bool, all: bool) -> Result<(), String> {
    crate::start(&["--uninstall --now", if undo { " --undo" } else { "" }, if all { " --all" } else { "" }].concat()).map_err(|e| e.to_string())
}
/// How many switches of the optimization can be given back.
#[tauri::command(async)]
fn uninstall_changed() -> usize {
    ultra_optimize::state().map_or(0, |s| s.changed)
}

#[tauri::command]
fn set_running(on: bool) -> Result<(), String> {
    config::set(&cfg(), &[("island".into(), if on { "1" } else { "0" }.into())]).map_err(|e| e.to_string())?;
    if setup_ahead() {
        return Ok(());
    }
    if on == os::running() {
        return Ok(());
    }
    if !on {
        return os::stop();
    }
    crate::start("--island").map_err(|e| e.to_string())
}

#[tauri::command]
fn set_autostart(on: bool) -> Result<(), String> {
    os::set_autostart(on)
}

/// Ends the setup. The first time everything starts now, and closes this window as it does.
#[tauri::command]
fn finish_setup(autostart: bool, device: Option<String>, updates: String) -> Result<(), String> {
    if !config::valid("updates", &updates) {
        return Err("invalid setting updates".into());
    }
    let first = setup_ahead();
    os::make_device(device.as_deref())?;
    if autostart != os::autostart() {
        os::set_autostart(autostart)?;
    }
    config::set(&cfg(), &[("updates".into(), updates), ("setup".into(), "done".into())]).map_err(|e| e.to_string())?;
    if first {
        // Told apart from a start by hand, after which settings open where nothing else is on.
        crate::start("--autostart").map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn open_setup() -> Result<(), String> {
    crate::start("--setup").map_err(|e| e.to_string())
}

/// Ends every part, also where the island and its menu are off.
#[tauri::command]
fn quit(window: WebviewWindow) -> Result<(), String> {
    os::stop()?;
    os::close_parts();
    window.close().map_err(|e| e.to_string())
}

/// The devices the island saw, for a request to support other headphones.
#[tauri::command]
fn headset_report() -> Result<String, String> {
    config::read(&data_dir().join("headset-report.txt")).map_err(|e| e.to_string())
}

/// How the connection to Discord goes, as the island says in `discord.txt`; empty without the island, when the file is old.
#[tauri::command]
fn discord_state() -> String {
    if !os::running() {
        return String::new();
    }
    config::parse(&config::read(&data_dir().join("discord.txt")).unwrap_or_default()).remove("state").unwrap_or_default()
}
/// Asks the island to connect to Discord, or to forget it.
#[tauri::command]
fn discord_link(on: bool) -> Result<(), String> {
    os::discord(on)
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

#[tauri::command]
fn rename_device(name: String) -> Result<(), String> {
    os::rename_device(&name)
}

/// How many things from before the restart can be opened again; `open` also opens them.
#[tauri::command]
fn reopen(open: bool) -> usize {
    os::reopen(open)
}

/// Sends files to devices nearby; hidden, it only waits for theirs.
#[tauri::command]
fn open_drop(hidden: bool) -> Result<(), String> {
    let mut c = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    c.arg("--drop");
    if hidden {
        c.arg("--background");
    }
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// The widgets on the desktop, or the window where they are added.
#[tauri::command]
fn open_widgets(gallery: bool) -> Result<(), String> {
    let mut c = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    c.arg("--widgets");
    if gallery {
        c.arg("--gallery");
    }
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// The screen saver: waits for its time, or is shown `now`.
#[tauri::command]
fn open_saver(now: bool) -> Result<(), String> {
    crate::start(if now { "--saver --now" } else { "--saver" }).map_err(|e| e.to_string())
}

/// Starts the dictation; it downloads what it needs. A running one makes way for the new one.
#[tauri::command]
fn open_dictate() -> Result<(), String> {
    crate::start("--dictate").map_err(|e| e.to_string())
}
#[derive(serde::Serialize)]
struct Dictate {
    ready: bool,
    done: u64,
    total: u64,
    fault: String,
}
#[tauri::command]
fn dictate_state() -> Dictate {
    let s = ultra_dictate::state();
    Dictate { ready: s.ready, done: s.done, total: s.total, fault: s.fault }
}
/// Deletes what was downloaded. The dictation, just switched off, needs a moment to let go of it.
#[tauri::command(async)]
fn dictate_remove() -> Result<(), String> {
    let mut r = Ok(());
    for _ in 0..10 {
        r = ultra_dictate::fetch::remove(&ultra_dictate::fetch::dir());
        if r.is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    r.map_err(|e| e.to_string())
}

/// Lets the user take a picture of the screen, as the shortcut does.
#[tauri::command]
fn shot_take() -> Result<(), String> {
    crate::start("--shot area --wait 200").map_err(|e| e.to_string())
}
/// Whether Windows can read Slovak letters in a picture.
#[tauri::command(async)]
fn shot_slovak() -> bool {
    os::reads_slovak()
}
/// Windows gets the letters from Microsoft; it takes a while. `false` when the user said no.
#[tauri::command(async)]
fn shot_add_slovak() -> Result<bool, String> {
    os::add_slovak()
}

/// Our own file manager, in a process of its own; `place` is one of its pages.
#[tauri::command]
fn open_files(place: Option<String>) -> Result<(), String> {
    let mut c = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    c.arg("--files");
    if place.as_deref() == Some("apps") {
        c.arg("apps");
    }
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

// The pages "Windows". They wait for Windows, so they run beside the window's thread.
#[tauri::command(async)]
fn system_read(page: String) -> Result<serde_json::Value, String> {
    ultra_system::read(&page)
}
#[tauri::command(async)]
fn system_set(what: String, value: serde_json::Value) -> Result<(), String> {
    ultra_system::set(&what, &value)
}
#[tauri::command(async)]
fn system_open(link: String) -> Result<(), String> {
    ultra_system::open(&link)
}
/// Asks by itself before it empties anything.
#[tauri::command]
fn empty_bin() -> Result<(), String> {
    crate::start("--empty-bin").map_err(|e| e.to_string())
}

/// The page asked for with `--settings <page>`: its name, or an address such as `ms-settings:sound`.
fn wanted(args: &[String]) -> Option<String> {
    args.iter().skip_while(|a| *a != "--settings").nth(1).cloned()
}
#[tauri::command]
fn visit() -> Option<String> {
    wanted(&std::env::args().collect::<Vec<_>>())
}

/// Only the user can choose what opens files, in the settings of Windows.
#[tauri::command(async)]
fn viewer_ask() -> Result<(), String> {
    os::viewer_ask()
}
#[tauri::command(async)]
fn text_ask() -> Result<(), String> {
    os::text_ask()
}

/// The backdrop behind the sidebar follows the theme of the page.
#[tauri::command]
fn look(window: WebviewWindow, theme: String, dark: bool) -> Result<(), String> {
    let theme = match theme.as_str() {
        "dark" => Some(tauri::Theme::Dark),
        "light" => Some(tauri::Theme::Light),
        _ => None,
    };
    window.set_theme(theme).map_err(|e| e.to_string())?;
    os::backdrop(&window, dark)
}

/// Texts that must be shipped with the program.
#[tauri::command]
fn licenses() -> String {
    let ours = concat!(include_str!("../../optimize/THIRD-PARTY.md"), "\n", include_str!("../../dictate/THIRD-PARTY.md"), "\n", include_str!("../../text/THIRD-PARTY.md"), "\n## Lucide\n\nhttps://lucide.dev\n\n", include_str!("../../bar/assets/LUCIDE.txt"), "\n## MET Norway\n\nWeather data from MET Norway, CC BY 4.0, https://api.met.no\n\n## Inter\n\nhttps://github.com/rsms/inter\n\n", include_str!("../ui/font/LICENSE.txt"),
        "\n## Outfit\n\n", include_str!("../../saver/assets/OUTFIT.txt"), "\n## League Gothic\n\n", include_str!("../../widgets/assets/LEAGUE-GOTHIC.txt"), "\n## GeoNames\n\nNames and places of towns from GeoNames, https://www.geonames.org, CC BY 4.0, https://creativecommons.org/licenses/by/4.0/, shortened. Taken from all-the-cities by Zeke Sikelianos, MIT License.\n\n## systray-util\n\nThe way to the tray icons follows systray-util by glzr-io, https://github.com/glzr-io/zebar, MIT License.\n");
    format!("{ours}\n## WireGuardNT\n\nhttps://git.zx2c4.com/wireguard-nt/\n\n{}\n{}", ultra_vpn::LICENSE, include_str!("../CRATES.md"))
}

// The optimization page. These wait for Windows and the user, so they run beside the window's thread.
#[tauri::command(async)]
fn optimize_state() -> Result<ultra_optimize::State, String> {
    ultra_optimize::state()
}
#[tauri::command(async)]
fn optimize_set(ids: Vec<String>, on: bool) -> Result<(), String> {
    ultra_optimize::set(&ids, on)
}
#[tauri::command(async)]
fn optimize_basic() -> Result<(), String> {
    ultra_optimize::basic()
}
#[tauri::command(async)]
fn optimize_undo() -> Result<(), String> {
    ultra_optimize::undo()
}
#[tauri::command(async)]
fn optimize_remove_app(package: String) -> Result<(), String> {
    ultra_optimize::remove_app(&package)
}
#[tauri::command(async)]
fn optimize_restore_app(package: String) -> Result<bool, String> {
    ultra_optimize::restore_app(&package)
}
#[tauri::command(async)]
fn optimize_index() -> Option<ultra_optimize::Index> {
    ultra_optimize::index()
}
#[tauri::command(async)]
fn optimize_rebuild_index() -> Result<(), String> {
    ultra_optimize::rebuild_index()
}
#[tauri::command(async)]
fn optimize_startup() -> Result<ultra_optimize::Startup, String> {
    ultra_optimize::startup()
}
#[tauri::command(async)]
fn optimize_sleep() -> ultra_optimize::Sleep {
    ultra_optimize::sleep()
}
#[tauri::command(async)]
fn optimize_awake() -> Result<Vec<ultra_optimize::Awake>, String> {
    ultra_optimize::awake()
}
#[tauri::command(async)]
fn optimize_onedrive() -> Result<ultra_optimize::OneDrive, String> {
    ultra_optimize::onedrive()
}
#[tauri::command(async)]
fn optimize_onedrive_back() -> Result<(), String> {
    ultra_optimize::onedrive_back()
}
#[tauri::command(async)]
fn optimize_onedrive_stop() {
    ultra_optimize::onedrive_stop();
}
#[tauri::command(async)]
fn optimize_set_startup(ids: Vec<String>, on: bool) -> Result<(), String> {
    ultra_optimize::set_startup(&ids, on)
}

pub fn main() {
    run(tauri::generate_context!());
}

/// The same program with another page and window. Its own identifier lets it open beside the settings.
pub fn setup() {
    let mut context = tauri::generate_context!();
    let c = context.config_mut();
    c.identifier = "com.ultralabs.accessories.setup".into();
    if let Some(w) = c.app.windows.first_mut() {
        w.url = tauri::WebviewUrl::App("setup.html".into());
        (w.width, w.height) = (920.0, 620.0);
        (w.min_width, w.max_width, w.min_height, w.max_height) = (Some(920.0), Some(920.0), Some(620.0), Some(620.0));
        w.resizable = false;
    }
    run(context);
}

fn run(context: tauri::Context) {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if let Some(w) = app.get_webview_window("main") {
                if let Some(p) = wanted(&args) {
                    let _ = w.emit("visit", p);
                }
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
        .invoke_handler(tauri::generate_handler![state, set, update_state, update_look, update_install, uninstall, uninstall_changed, set_running, finish_setup, open_setup, quit, set_autostart, hotkey_free, headset_report, discord_state, discord_link, open_data, open_files, system_read, system_set, system_open, empty_bin, visit, open_drop, reopen, open_widgets, open_saver, open_dictate, dictate_state, dictate_remove, shot_take, shot_slovak, shot_add_slovak, viewer_ask, text_ask, rename_device, look, licenses, optimize_state, optimize_set, optimize_basic, optimize_undo, optimize_remove_app, optimize_restore_app, optimize_index, optimize_rebuild_index, optimize_startup, optimize_set_startup, optimize_sleep, optimize_awake, optimize_onedrive, optimize_onedrive_back, optimize_onedrive_stop, account_sign_in, account_cancel, account_refresh, account_rename, account_remove, account_sign_out, lock_state, lock_programs, lock_add, lock_remove, lock_turn, lock_again, lock_hello, lock_pin, modes_state, modes_now, modes_save, modes_reset, modes_turn])
        .run(context)
        .expect("the window could not start");
}
