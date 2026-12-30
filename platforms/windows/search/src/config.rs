//! The search's part of `island.cfg`, the settings file of all Ultra Accessories programs.
use windows::{core::w, Win32::UI::WindowsAndMessaging::RegisterWindowMessageW};

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    pub glass: bool,
    pub lang: String,
    pub on: bool,
    /// The Windows key opens the search instead of Start.
    pub key: bool,
    pub files: bool,
    pub web: bool,
    /// Remembers what was copied, in memory only.
    pub clip: bool,
    /// Looks and behaves like Start of Windows 11.
    pub windows_look: bool,
    /// Folders open in our own file manager.
    pub own_files: bool,
    /// Our own Task Manager opens instead of the one of Windows.
    pub own_tasks: bool,
}

/// Broadcast by whoever changed the file.
pub fn changed_message() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.SettingsChanged")) })
}

impl Config {
    pub fn load() -> Config {
        Self::parse(&std::fs::read_to_string(crate::data_dir().join("island.cfg")).unwrap_or_default())
    }
    pub fn parse(s: &str) -> Config {
        let get = |k: &str| s.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).filter(|(n, _)| n.trim() == k).map(|(_, v)| v.trim()).last();
        let on = |k: &str| get(k) != Some("0");
        Config { glass: get("style") != Some("solid"), lang: get("lang").unwrap_or("auto").into(), on: on("search"), key: on("search_key"), files: on("search_files"), web: on("search_web"), clip: on("search_clip"), windows_look: get("search_look") == Some("windows"), own_files: on("files") && !cfg!(feature = "standalone"), own_tasks: on("tasks") && !cfg!(feature = "standalone") }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_its_keys() {
        let c = super::Config::parse("search_key=0\r\nstyle=solid\nsearch_web = 0\n");
        assert_eq!((c.on, c.key, c.files, c.web, c.glass), (true, false, true, false, false));
        assert!(!c.windows_look && super::Config::parse("search_look=windows").windows_look);
    }
}
