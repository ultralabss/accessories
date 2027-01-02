//! Modes, as Focus on a Mac: each quiets notifications in its own way and changes a few things around.
//! See `README.md`, "Modes".
pub mod model;
#[cfg(windows)]
mod hush;
#[cfg(windows)]
mod quiet;
#[cfg(windows)]
mod run;
#[cfg(windows)]
pub use run::{load, message, now, save, turn, Modes, SWITCHED_OFF};

/// Files beside the settings.
#[cfg(windows)]
mod file {
    use std::{fs, io};

    pub fn read(name: &str) -> Option<String> {
        fs::read_to_string(crate::data_dir().join(name)).ok()
    }
    /// In one step, so nobody reads half of it.
    pub fn write(name: &str, text: &str) -> io::Result<()> {
        let p = crate::data_dir().join(name);
        let tmp = p.with_extension("new");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, &p)
    }
    pub fn remove(name: &str) {
        let _ = fs::remove_file(crate::data_dir().join(name));
    }
}
