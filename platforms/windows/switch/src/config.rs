//! The switcher's part of `island.cfg`, the settings file of all Ultra Accessories programs.
use windows::{core::w, Win32::UI::WindowsAndMessaging::RegisterWindowMessageW};

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    pub glass: bool,
    pub lang: String,
    pub on: bool,
    /// Alt and the key above Tab go through the windows of one program.
    pub windows: bool,
    pub kind: Kind,
}

/// What stands for each program.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Kind {
    #[default]
    Icons,
    /// Pictures of the windows.
    Previews,
    /// The same on a cylinder that turns.
    Wheel,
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
        Config { glass: get("style") != Some("solid"), lang: get("lang").unwrap_or("auto").into(), on: on("switch"), windows: on("switch_windows"), kind: match get("switch_look") { Some("previews") => Kind::Previews, Some("wheel") => Kind::Wheel, _ => Kind::Icons } }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_its_keys() {
        let c = super::Config::parse("\u{feff}switch = 1\r\nswitch_windows=0\nstyle=solid\nsearch=0\n");
        assert_eq!(["", "switch_look=previews", "switch_look=wheel", "switch_look=x"].map(|s| super::Config::parse(s).kind), [super::Kind::Icons, super::Kind::Previews, super::Kind::Wheel, super::Kind::Icons]);
        assert_eq!((c.on, c.windows, c.glass, c.lang.as_str()), (true, false, false, "auto"));
        assert!(super::Config::parse("").on && !super::Config::parse("switch=0").on);
    }
}
