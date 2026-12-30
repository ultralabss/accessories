//! Ultra Accessories: every tool in one program. Each part runs as its own process,
//! so one can crash or restart without the others:
//!
//! - no argument: everything
//! - `--island`: Dynamic Island alone
//! - `--bar`: dock and top bar
//! - `--frames`: corners and buttons of other programs' windows
//! - `--desktop`: positions and order of the icons on the desktop
//! - `--search`: search box for the Windows key
//! - `--files [place or folder]`, `--files --select <path>`: file manager, only while a window of it is open
//! - `--empty-bin`: asks and empties the Recycle Bin, then ends
//! - `--drop [files]`: sends files to devices nearby; `--drop --background` waits hidden for others,
//!   and ends at once where it is switched off
//! - `--lock`: keeps chosen programs locked, and ends at once where none is; `--lock --ask …` asks one question
//! - `--settings`: settings window
#![windows_subsystem = "windows"]

mod config;
mod lock;
#[cfg(windows)]
#[path = "windows.rs"]
mod os;
#[cfg(not(windows))]
#[path = "stub.rs"]
mod os;
mod settings;
#[cfg(all(windows, target_env = "gnu"))]
mod webview2;

/// Starts another part of this program.
fn start(part: &str) -> std::io::Result<()> {
    std::process::Command::new(std::env::current_exe()?).args(part.split(' ')).spawn().map(|_| ())
}

fn main() {
    // The VPN service, and its installation with administrator rights.
    if let Some(code) = ultra_vpn::run() {
        std::process::exit(code);
    }
    // The process with administrator rights for the optimization page; it opens nothing.
    if let Some(code) = ultra_optimize::elevated() {
        std::process::exit(code);
    }
    match std::env::args().nth(1).as_deref() {
        Some("--settings") => {
            #[cfg(windows)]
            if !os::webview() {
                return;
            }
            settings::main()
        }
        #[cfg(windows)]
        Some("--bar") => ultra_bar::main(&["--bar"], &std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--frames") => ultra_frames::main(&["--frames"], &std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--desktop") => ultra_desktop::main(&["--desktop"], &std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--search") => ultra_search::main(&std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--files") if !os::webview() => {}
        #[cfg(windows)]
        Some("--files") => ultra_files::main(tauri::generate_context!("../files/tauri.conf.json"), &std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--empty-bin") => ultra_trash::main(&std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--drop") => ultra_drop::main(&std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--lock") => std::process::exit(ultra_lock::main(&std::env::args().skip(2).collect::<Vec<_>>())),
        #[cfg(windows)]
        Some("--island") => island(),
        #[cfg(windows)]
        _ => {
            // A settings window left open by an older version would come up instead of the new one.
            os::close_settings();
            os::refresh_autostart();
            // This computer gets its name and key for others once. Without the folder it is a new user,
            // who has not chosen anything yet.
            if ultra_drop::device::look().id.is_empty() && settings::known() {
                std::thread::spawn(|| {
                    if let Err(e) = ultra_drop::device::me() {
                        eprintln!("device: {e}");
                    }
                });
            }
            // Before the bar takes its strip and Windows moves icons out of it.
            ultra_desktop::remember();
            // First, so that locked programs that start with Windows are not open for long.
            let _ = start("--lock");
            let _ = start("--desktop");
            let _ = start("--bar");
            let _ = start("--frames");
            let _ = start("--search");
            let _ = start("--drop --background");
            island();
        }
        #[cfg(not(windows))]
        _ => {}
    }
}

/// Choosing Quit in the island's menu ends all parts.
#[cfg(windows)]
fn island() {
    if ultra_island::main() {
        os::close_settings();
        os::close_parts();
    }
}
