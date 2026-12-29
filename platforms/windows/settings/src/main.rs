//! Ultra Accessories: every tool in one program. Each part runs as its own process,
//! so one can crash or restart without the others:
//!
//! - no argument: everything
//! - `--island`: Dynamic Island alone
//! - `--bar`: dock and top bar
//! - `--settings`: settings window
#![windows_subsystem = "windows"]

mod config;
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
    std::process::Command::new(std::env::current_exe()?).arg(part).spawn().map(|_| ())
}

fn main() {
    // The process with administrator rights for the optimization page; it opens nothing.
    if let Some(code) = ultra_optimize::elevated() {
        std::process::exit(code);
    }
    match std::env::args().nth(1).as_deref() {
        Some("--settings") => settings::main(),
        #[cfg(all(windows, feature = "bar"))]
        Some("--bar") => ultra_bar::main(&["--bar"], &std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--island") => island(),
        #[cfg(windows)]
        _ => {
            // A settings window left open by an older version would come up instead of the new one.
            os::close_settings();
            os::refresh_autostart();
            #[cfg(feature = "bar")]
            let _ = start("--bar");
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
        #[cfg(feature = "bar")]
        os::close_bar();
    }
}
