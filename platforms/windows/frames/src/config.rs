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
    /// A title bar of ours above windows without room on the left.
    pub strip: bool,
    /// A few icons on the left move aside for them.
    pub shift: bool,
    /// Our own movement for the green and the yellow button.
    pub grow: bool,
    /// Liquid glass for Windows' own windows.
    pub glass: bool,
    /// The folder tree scrolls sideways.
    pub tree: bool,
    /// Programs do not open maximized.
    pub open: bool,
}
impl Default for Config {
    fn default() -> Config {
        Config { round: false, buttons: Buttons::Off, strip: false, shift: false, grow: false, glass: false, tree: false, open: false }
    }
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
        // These suit either style, so the switch for the Mac windows leaves them alone.
        let (glass, tree, open) = (get("win_glass") != Some("0"), get("tree_scroll") != Some("0"), get("win_open") != Some("any"));
        if get("win_mac") == Some("0") {
            return Config { glass, tree, open, ..Default::default() };
        }
        let buttons = match get("win_buttons") {
            Some("off") => Buttons::Off,
            Some("right") => Buttons::Right,
            _ => Buttons::Left,
        };
        Config {
            glass,
            tree,
            open,
            shift: buttons == Buttons::Left && get("win_shift") != Some("0"),
            strip: buttons == Buttons::Left && get("win_strip") != Some("0"),
            round: get("win_round") != Some("0"),
            grow: get("win_grow") != Some("0"),
            buttons,
        }
    }
    pub fn off(&self) -> bool {
        *self == Config::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values() {
        assert_eq!(Config::parse("dock=1\n"), Config { round: true, buttons: Buttons::Left, strip: true, shift: true, grow: true, glass: true, tree: true, open: true });
        assert!(Config::parse("\u{feff}win_round = 0\nwin_buttons=right\nwin_buttons=off\nwin_grow=0\nwin_glass=0\ntree_scroll=0\nwin_open=any").off());
        let c = Config::parse("win_mac=0");
        assert!(c.glass && c.tree && c.open && !c.round);
        assert!(!Config::parse("win_strip=0").strip && !Config::parse("win_buttons=right").strip);
        assert!(!Config::parse("win_shift=0").shift && Config::parse("win_shift=0").strip);
        // One switch for everything keeps the choices below it.
        assert!(Config::parse("win_mac=0\nwin_round=1\nwin_glass=0\ntree_scroll=0\nwin_open=any").off());
    }
}
