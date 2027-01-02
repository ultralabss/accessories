//! `island.cfg`: one `key=value` per line. Shared with the settings window,
//! so lines this program does not know are kept as they are.
use crate::sound::Kit;
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

pub const DEFAULT_HOTKEY: &str = "Win+Shift+Z";

/// Broadcast by whoever changed the file.
pub fn changed_message() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.SettingsChanged")) })
}

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    pub glass: bool,
    /// `auto`, `sk` or `en`.
    pub lang: String,
    pub music: bool,
    pub volume: bool,
    pub power: bool,
    /// Battery of wireless headphones.
    pub headset: bool,
    /// Who uses the microphone, and whether the screen is shared.
    pub mic: bool,
    pub sharing: bool,
    /// Whether a VPN is connected.
    pub vpn: bool,
    /// Opens on hover; otherwise only on click.
    pub hover: bool,
    pub fullscreen_hide: bool,
    /// Joined to the top edge of the monitor instead of floating under it.
    pub attached: bool,
    /// Hidden until the pointer reaches the top edge.
    pub edge: bool,
    /// Opens on the overview instead of what is going on.
    pub overview: bool,
    /// The other pages float beside the open one instead of icons above it.
    pub bubbles: bool,
    /// Looked up on the internet when the page of the music is open.
    pub lyrics: bool,
    /// The call in Discord, and the number of the app of Discord it is read with.
    pub call: bool,
    pub discord: String,
    /// New notifications of Windows, and those of Discord among them.
    pub notify: bool,
    pub notify_discord: bool,
    pub hotkey: String,
    /// `None` is silent; alarms ring anyway.
    pub sounds: Option<Kit>,
    /// Hour and minute.
    pub alarms: Vec<(u8, u8)>,
}

fn path() -> std::path::PathBuf {
    crate::data_dir().join("island.cfg")
}

pub fn parse_alarm(s: &str) -> Option<(u8, u8)> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}
pub fn alarm_list(a: &[(u8, u8)]) -> String {
    a.iter().map(|(h, m)| format!("{h:02}:{m:02}")).collect::<Vec<_>>().join(",")
}

impl Config {
    pub fn load() -> Config {
        Self::parse(&std::fs::read_to_string(path()).unwrap_or_default())
    }

    fn parse(s: &str) -> Config {
        let get = |k: &str| s.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).filter(|(n, _)| n.trim() == k).map(|(_, v)| v.trim()).last();
        let on = |k: &str| get(k) != Some("0");
        let mut alarms: Vec<_> = get("alarms").unwrap_or("").split(',').filter_map(parse_alarm).collect();
        alarms.sort();
        alarms.dedup();
        alarms.truncate(crate::view::MAX_ALARMS);
        Config {
            glass: get("style") != Some("solid"),
            lang: get("lang").unwrap_or("auto").into(),
            music: on("music"),
            volume: on("volume"),
            power: on("power"),
            headset: on("headset"),
            mic: on("mic"),
            sharing: on("sharing"),
            vpn: on("vpn"),
            hover: on("hover"),
            fullscreen_hide: on("fullscreen_hide"),
            attached: get("placement") == Some("attached"),
            edge: get("visibility") == Some("edge"),
            overview: get("opens") == Some("overview"),
            bubbles: get("steps") == Some("bubbles"),
            lyrics: on("lyrics"),
            call: on("call"),
            discord: get("discord_app").filter(|v| (15..=22).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_digit())).unwrap_or("").into(),
            notify: on("island_notify"),
            notify_discord: on("discord_notify"),
            hotkey: get("shelf_hotkey").unwrap_or(DEFAULT_HOTKEY).into(),
            sounds: Kit::parse(get("sounds")),
            alarms,
        }
    }
}

fn with(old: &str, key: &str, value: &str) -> String {
    let mut out: String = old.trim_start_matches('\u{feff}').lines().filter(|l| l.split_once('=').is_none_or(|(k, _)| k.trim() != key)).map(|l| format!("{l}\n")).collect();
    out += &format!("{key}={value}\n");
    out
}

/// Changes one key and tells the other programs.
/// Whether a part of ours is turned on.
pub fn on(key: &str) -> bool {
    let s = String::from_utf8_lossy(&std::fs::read(path()).unwrap_or_default()).into_owned();
    s.lines().filter_map(|l| l.split_once('=')).filter(|(k, _)| k.trim() == key).next_back().is_some_and(|(_, v)| v.trim() == "1")
}
pub fn set(key: &str, value: &str) {
    let write = || {
        let old = match std::fs::read_to_string(path()) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            r => r.unwrap_or_default(),
        };
        let tmp = path().with_extension("cfg.island");
        std::fs::write(&tmp, with(&old, key, value))?;
        std::fs::rename(&tmp, path())
    };
    if let Err(e) = write() {
        crate::log(&format!("settings: {e}"));
    }
    let _ = unsafe { PostMessageW(Some(HWND_BROADCAST), changed_message(), WPARAM(0), LPARAM(0)) };
}

pub fn parse_hotkey(s: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let (mut mods, mut key) = (MOD_NOREPEAT, None);
    for p in s.split('+') {
        let p = p.trim().to_ascii_uppercase();
        match p.as_str() {
            "WIN" => mods |= MOD_WIN,
            "CTRL" => mods |= MOD_CONTROL,
            "ALT" => mods |= MOD_ALT,
            "SHIFT" => mods |= MOD_SHIFT,
            _ if p.len() == 1 && p.as_bytes()[0].is_ascii_alphanumeric() => key = Some(p.as_bytes()[0] as u32),
            _ => key = Some(p.strip_prefix('F')?.parse::<u32>().ok().filter(|n| (1..=24).contains(n))? + 0x6F),
        }
    }
    key.filter(|_| mods != MOD_NOREPEAT).map(|k| (mods, k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_one_key_and_keeps_the_rest() {
        let old = "accent=blue\nstyle=solid\nalarms=8:30,07:00,99:99\nhover=0\n";
        let c = Config::parse(old);
        assert_eq!((c.glass, c.hover, c.music, c.hotkey.as_str()), (false, false, true, DEFAULT_HOTKEY));
        assert_eq!(alarm_list(&c.alarms), "07:00,08:30");
        let text = with(old, "style", "glass");
        assert_eq!(text, "accent=blue\nalarms=8:30,07:00,99:99\nhover=0\nstyle=glass\n");
        assert!(Config::parse(&text).glass);
    }

    #[test]
    fn hotkeys() {
        assert_eq!(parse_hotkey("Win+Shift+Z"), Some((MOD_NOREPEAT | MOD_WIN | MOD_SHIFT, 0x5A)));
        assert_eq!(parse_hotkey("ctrl + F9"), Some((MOD_NOREPEAT | MOD_CONTROL, 0x78)));
        for bad in ["", "Z", "Ctrl+", "Ctrl+Foo", "Ctrl+F99"] {
            assert_eq!(parse_hotkey(bad), None, "{bad}");
        }
    }
}
