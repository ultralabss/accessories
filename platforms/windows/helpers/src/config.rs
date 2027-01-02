//! The part of `island.cfg` that concerns the helpers.

/// What a corner of the screen does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    None,
    Desktop,
    Windows,
    Search,
    Lock,
    ScreenOff,
}
impl Act {
    fn parse(s: &str) -> Act {
        match s {
            "desktop" => Act::Desktop,
            "windows" => Act::Windows,
            "search" => Act::Search,
            "lock" => Act::Lock,
            "off" => Act::ScreenOff,
            _ => Act::None,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    pub win_return: bool,
    /// What was open is noted, to be reopened after a restart.
    pub reopen: bool,
    pub sound_keep: bool,
    pub mic_keep: bool,
    /// Modifiers and key for `RegisterHotKey`.
    pub mic_hotkey: Option<(u32, u32)>,
    /// Turns the last mode on, or the present one off.
    pub mode_hotkey: Option<(u32, u32)>,
    /// Takes a picture of a part of the screen.
    pub shot: Option<(u32, u32)>,
    /// And so does Win+Shift+S, in place of the tool of Windows.
    pub shot_win: bool,
    /// Print Screen does the same.
    pub shot_print: bool,
    /// Archives are taken out as soon as they are downloaded, and then go to the bin.
    pub unzip: bool,
    pub unzip_bin: bool,
    pub focus_keep: bool,
    pub keys_app: bool,
    pub keys_clean: bool,
    /// Alt + Shift and Ctrl + Shift no longer change the keyboard.
    pub keys_fixed: bool,
    /// Top left, top right, bottom left, bottom right.
    pub corners: [Act; 4],
}

impl Config {
    pub fn parse(s: &str) -> Config {
        let get = |k: &str| s.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).filter(|(n, _)| n.trim() == k).map(|(_, v)| v.trim()).next_back();
        let on = |k| get(k) == Some("1");
        Config {
            win_return: get("win_return") != Some("0"),
            reopen: get("reopen") != Some("0"),
            sound_keep: on("sound_keep"),
            mic_keep: on("mic_keep"),
            mic_hotkey: get("mic_hotkey").and_then(hotkey),
            mode_hotkey: get("mode_hotkey").and_then(hotkey),
            shot: hotkey(get("shot_hotkey").unwrap_or("Win+Shift+A")).filter(|_| get("shot") != Some("0")),
            shot_win: get("shot_win") != Some("0") && get("shot") != Some("0"),
            shot_print: on("shot_print") && get("shot") != Some("0"),
            unzip: on("unzip"),
            unzip_bin: on("unzip_bin"),
            focus_keep: on("focus_keep"),
            keys_app: on("keys_app"),
            keys_clean: on("keys_clean"),
            keys_fixed: on("keys_fixed"),
            corners: ["corner_tl", "corner_tr", "corner_bl", "corner_br"].map(|k| get(k).map_or(Act::None, Act::parse)),
        }
    }
}

/// `Ctrl+Alt+M`, as the settings window writes it after checking it.
fn hotkey(s: &str) -> Option<(u32, u32)> {
    let (mods, key) = s.rsplit_once('+')?;
    let mut m = 0;
    for p in mods.split('+') {
        m |= match p {
            "Alt" => 1,
            "Ctrl" => 2,
            "Shift" => 4,
            "Win" => 8,
            _ => return None,
        };
    }
    let k = match key.as_bytes() {
        [b] if b.is_ascii_uppercase() || b.is_ascii_digit() => *b as u32,
        _ => 0x6f + key.strip_prefix('F')?.parse::<u32>().ok().filter(|n| (1..=24).contains(n))?,
    };
    Some((m, k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values() {
        let c = Config::parse("");
        assert!(c.win_return && c.reopen && !c.sound_keep && !c.mic_keep && !c.focus_keep && !c.keys_app && !c.keys_clean && !c.keys_fixed && !c.unzip && !c.unzip_bin);
        assert_eq!((c.mic_hotkey, c.mode_hotkey, c.corners), (None, None, [Act::None; 4]));
        assert_eq!((c.shot, c.shot_win, c.shot_print), (Some((12, 0x41)), true, false));
        assert!(!Config::parse("shot_win=0").shot_win && !Config::parse("shot=0").shot_win);
        let c = Config::parse("shot_hotkey=\nshot_print=1\n");
        assert_eq!((c.shot, c.shot_print), (None, true));
        let c = Config::parse("shot=0\nshot_hotkey=Ctrl+Alt+S\nshot_print=1\n");
        assert_eq!((c.shot, c.shot_print), (None, false));
        let c = Config::parse("\u{feff}win_return=0\r\nmic_hotkey = Ctrl+Alt+M\r\ncorner_tl=desktop\ncorner_br=off\ncorner_bl=nonsense\nfocus_keep=1\nunzip=1\n");
        assert!(!c.win_return && c.focus_keep && c.unzip && !c.unzip_bin);
        assert_eq!((c.mic_hotkey, c.corners), (Some((3, 0x4d)), [Act::Desktop, Act::None, Act::None, Act::ScreenOff]));
        assert_eq!((hotkey("Win+F9"), hotkey("M"), hotkey("Win+"), hotkey("Win+F25")), (Some((8, 0x78)), None, None, None));
    }
}
