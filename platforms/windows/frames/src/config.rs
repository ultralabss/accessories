//! The part of `island.cfg` that concerns windows. Only read here; the settings window writes it.
use windows::{core::*, Win32::UI::WindowsAndMessaging::*};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Buttons {
    Off,
    /// On the left where the title bar has room for them, otherwise in place of the old ones.
    Left,
    /// Always in place of the old ones.
    Right,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Config {
    pub round: bool,
    pub buttons: Buttons,
    /// Our own movement for the green and the yellow button.
    pub grow: bool,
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
        if get("win_mac") == Some("0") {
            return Config { round: false, grow: false, buttons: Buttons::Off };
        }
        Config {
            round: get("win_round") != Some("0"),
            grow: get("win_grow") != Some("0"),
            buttons: match get("win_buttons") {
                Some("off") => Buttons::Off,
                Some("right") => Buttons::Right,
                _ => Buttons::Left,
            },
        }
    }
    pub fn off(&self) -> bool {
        !self.round && self.buttons == Buttons::Off
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values() {
        assert_eq!(Config::parse("dock=1\n"), Config { round: true, buttons: Buttons::Left, grow: true });
        assert!(Config::parse("\u{feff}win_round = 0\nwin_buttons=right\nwin_buttons=off").off());
        // One switch for everything keeps the choices below it.
        assert!(Config::parse("win_mac=0\nwin_round=1\n").off());
    }
}
