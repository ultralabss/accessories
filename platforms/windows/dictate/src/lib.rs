//! Ultra Dictation: press a shortcut, speak, and the text is where the keyboard is. Everything is
//! recognised in this computer. Runs only while it is switched on. See README.md.
//!
//! The first part builds everywhere, for the settings window and the tests.
mod cut;
pub mod fetch;
#[cfg(windows)]
mod app;
#[cfg(windows)]
mod audio;
#[cfg_attr(not(windows), allow(dead_code))]
mod config;
#[cfg(windows)]
mod engine;
#[cfg(windows)]
mod insert;
#[cfg_attr(not(windows), allow(dead_code))]
mod words;

#[allow(dead_code)]
#[cfg(windows)]
#[path = "../../ui/accent.rs"]
mod accent;
#[allow(dead_code)]
#[cfg(windows)]
#[path = "../../island/src/capture.rs"]
mod capture;
#[allow(dead_code)]
#[cfg(windows)]
#[path = "../../bar/src/draw.rs"]
mod draw;
#[allow(dead_code)]
#[cfg(windows)]
#[path = "../../island/src/gfx.rs"]
mod gfx;
#[allow(dead_code)]
#[cfg(windows)]
#[path = "../../bar/src/icons.rs"]
mod lucide;
#[cfg(all(windows, feature = "shots"))]
mod shots;
#[allow(dead_code)]
#[cfg(windows)]
#[path = "../../island/src/slide.rs"]
mod slide;
#[allow(dead_code)]
#[cfg(windows)]
#[path = "../../bar/src/surface.rs"]
mod surface;
#[cfg(windows)]
mod view;

#[cfg(windows)]
pub use app::main;
use std::{io::Write, path::PathBuf};

pub fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories");
    let _ = std::fs::create_dir_all(&d);
    d
}
/// Never with anything that was said.
pub fn log(s: &str) {
    if cfg!(test) {
        return eprintln!("{s}");
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("dictate.log")) {
        let _ = writeln!(f, "{s}");
    }
}

/// How the download is, for the settings window; the running dictation writes it.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct State {
    pub ready: bool,
    pub done: u64,
    pub total: u64,
    /// `net`, `disk` or `changed`; empty while all is well.
    pub fault: String,
}
const NOTE: &str = "state.txt";
pub fn state() -> State {
    let d = fetch::dir();
    if fetch::ready(&d) {
        return State { ready: true, done: fetch::total(), total: fetch::total(), fault: String::new() };
    }
    let s = std::fs::read_to_string(d.join(NOTE)).unwrap_or_default();
    let (done, fault) = s.split_once(' ').unwrap_or(("0", ""));
    State { ready: false, done: done.parse().unwrap_or(0), total: fetch::total(), fault: fault.trim().into() }
}
#[cfg_attr(not(windows), allow(dead_code))]
fn note(done: u64, fault: &str) {
    let _ = std::fs::write(fetch::dir().join(NOTE), format!("{done} {fault}"));
}
