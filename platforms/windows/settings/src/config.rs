//! `island.cfg`: UTF-8, one `key=value` per line, shared with the island.
//! Each side changes only its own keys and keeps every line it does not know.
use std::{collections::BTreeMap, fs, io, path::Path};

pub fn parse(text: &str) -> BTreeMap<String, String> {
    text.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().into(), v.trim().into())).collect()
}

/// Returns `text` with `key` set to `value`; all other lines stay as they are.
pub fn with(text: &str, key: &str, value: &str) -> String {
    let mut out = String::new();
    let mut done = false;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let same = line.split_once('=').is_some_and(|(k, _)| k.trim() == key);
        if !same {
            out += line;
            out.push('\n');
        } else if !done {
            out += &format!("{key}={value}\n");
            done = true;
        }
    }
    if !done {
        out += &format!("{key}={value}\n");
    }
    out
}

/// Whether the island would accept this setting. Keeps a faulty page from writing nonsense.
pub fn valid(key: &str, value: &str) -> bool {
    match key {
        "style" => matches!(value, "glass" | "solid"),
        "lang" => matches!(value, "auto" | "sk" | "en"),
        "accent" => matches!(value, "blue" | "purple" | "pink" | "red" | "orange" | "yellow" | "green" | "gray" | "windows"),
        "sounds" => matches!(value, "glass" | "soft" | "off"),
        "placement" => matches!(value, "floating" | "attached"),
        "visibility" => matches!(value, "always" | "edge"),
        "opens" => matches!(value, "active" | "overview"),
        "steps" => matches!(value, "icons" | "bubbles"),
        // The number of the app the user made at Discord; empty is none.
        "discord_app" => value.is_empty() || ((17..=20).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit())),
        "saver" | "saver_awake" => matches!(value, "0" | "1"),
        // Minutes.
        "saver_after" => value.parse::<u32>().is_ok_and(|n| (1..=60).contains(&n)),
        "settings_theme" => matches!(value, "auto" | "light" | "dark"),
        "music" | "volume" | "power" | "headset" | "mic" | "sharing" | "hover" | "fullscreen_hide" | "lyrics" | "call" | "island_notify" | "discord_notify" => matches!(value, "0" | "1"),
        // The step the first setup has reached.
        "setup" => value == "done" || matches!(value.as_bytes(), [b'0'..=b'9'] | [b'1'..=b'9', b'0'..=b'9']),
        "island" | "updates" | "mascot" | "desktop" | "desktop_menu" | "dock" | "dock_zoom" | "dock_curve" | "dock_preview" | "dock_desktop" | "bar" | "weather" | "block" | "block_top" | "dock_badges" | "tray_menus" | "win_mac" | "win_round" | "win_grow" | "win_strip" | "win_shift" | "win_glass" | "tree_scroll" | "dock_bin" | "dock_downloads" | "drop" | "widgets" | "dictate" | "app_menu" | "files" | "tasks" | "viewer" | "text" | "search" | "search_key" | "search_files" | "search_web" | "search_clip" | "switch" | "switch_windows" => matches!(value, "0" | "1"),
        "shot" | "shot_win" | "shot_print" | "shot_save" | "video_sound" | "video_mic" => matches!(value, "0" | "1"),
        "shot_after" => matches!(value, "island" | "editor" | "none"),
        "video_fps" => matches!(value, "60" | "30"),
        "win_return" | "reopen" | "focus_keep" | "sound_keep" | "mic_keep" | "keys_app" | "keys_fixed" | "keys_clean" => matches!(value, "0" | "1"),
        "corner_tl" | "corner_tr" | "corner_bl" | "corner_br" => matches!(value, "none" | "desktop" | "windows" | "search" | "lock" | "off"),
        // Empty: the icons lie as Windows has them.
        "desktop_sort" => matches!(value, "" | "none" | "grid" | "name" | "kind" | "opened" | "added" | "modified" | "created" | "size" | "tags" | "az" | "za"),
        "dock_pos" => matches!(value, "bottom" | "left" | "right"),
        "dock_size" => value.parse::<u32>().is_ok_and(|n| (28..=80).contains(&n)),
        "bar_place" => matches!(value, "corner" | "island" | "dock"),
        "bar_date" => (1..=40).contains(&value.len()) && value.chars().all(|c| "dMy .,/-".contains(c)),
        "control_center" => matches!(value, "own" | "windows"),
        "switch_look" => matches!(value, "icons" | "previews" | "wheel"),
        "search_look" | "control_look" => matches!(value, "mac" | "windows"),
        "dock_look" => matches!(value, "floating" | "full"),
        "tray_icons" => matches!(value, "row" | "menu"),
        "win_open" => matches!(value, "normal" | "any"),
        "win_buttons" => matches!(value, "left" | "right" | "off"),
        "taskbar" => matches!(value, "hide" | "keep"),
        "alarms" => value.is_empty() || (value.split(',').all(time) && value.split(',').count() <= 4),
        "shelf_hotkey" | "mic_hotkey" | "mode_hotkey" | "shot_hotkey" | "dictate_key" => value.is_empty() || hotkey(value).is_some(),
        _ => false,
    }
}

/// Whether the first setup is still ahead, given the folder with the settings. Nothing of ours writes there
/// before it, so whoever has anything in it used the program before there was a setup.
pub fn setup_ahead(dir: &Path) -> bool {
    let Ok(text) = read(&dir.join("island.cfg")) else { return false };
    match parse(&text).get("setup") {
        Some(v) => v != "done",
        None => match fs::read_dir(dir) {
            Ok(mut d) => d.next().is_none(),
            Err(e) => e.kind() == io::ErrorKind::NotFound,
        },
    }
}

fn time(t: &str) -> bool {
    let b = t.as_bytes();
    let num = |i: usize| b[i].is_ascii_digit().then(|| b[i] - b'0');
    b.len() == 5 && b[2] == b':' && matches!((num(0), num(1), num(3), num(4)), (Some(a), Some(b), Some(c), Some(_)) if a * 10 + b < 24 && c < 6)
}

/// `Win+Shift+Z` as `RegisterHotKey` modifiers and a virtual key code.
/// It needs a modifier, and a letter or digit one other than Shift, or typing would trigger it.
pub fn hotkey(s: &str) -> Option<(u32, u32)> {
    let (mods, key) = s.rsplit_once('+').unwrap_or(("", s));
    let mut m = 0;
    for p in mods.split('+').filter(|p| !p.is_empty()) {
        let bit = match p {
            "Alt" => 1,
            "Ctrl" => 2,
            "Shift" => 4,
            "Win" => 8,
            _ => return None,
        };
        if m & bit != 0 {
            return None;
        }
        m |= bit;
    }
    let b = key.as_bytes();
    if b.len() == 1 && (b[0].is_ascii_uppercase() || b[0].is_ascii_digit()) {
        return (m & !4 != 0).then_some((m, b[0] as u32));
    }
    let n: u32 = key.strip_prefix('F').filter(|n| !n.starts_with(['0', '+']))?.parse().ok()?;
    (m != 0 && (1..=24).contains(&n)).then_some((m, 0x6f + n))
}

pub fn read(path: &Path) -> io::Result<String> {
    match fs::read(path) {
        Ok(b) => Ok(String::from_utf8_lossy(&b).into_owned()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e),
    }
}

/// Replaces the file in one step, so the island never reads half of it.
/// Writes all of them at once, so nobody reads a half of them.
pub fn set(path: &Path, values: &[(String, String)]) -> io::Result<()> {
    let text = values.iter().fold(read(path)?, |t, (k, v)| with(&t, k, v));
    if let Some(d) = path.parent() {
        fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("cfg.tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_unknown_lines() {
        assert_eq!(with("a=1\n# note\nstyle=glass\nz=9", "style", "solid"), "a=1\n# note\nstyle=solid\nz=9\n");
        assert_eq!(with("", "style", "solid"), "style=solid\n");
        assert_eq!(with("style=a\r\nstyle=b\r\n", "style", "solid"), "style=solid\n");
    }

    #[test]
    fn parses() {
        let m = parse("\u{feff}style = solid\r\nalarms=07:00,08:30\nnonsense\n");
        assert_eq!(m["style"], "solid");
        assert_eq!(m["alarms"], "07:00,08:30");
        assert_eq!(m.len(), 2);
    }

    #[test]
    fn checks_values() {
        for (k, v) in [("switch_look", "previews"), ("switch_look", "wheel"), ("shot_hotkey", "Win+Shift+A"), ("shot_after", "editor"), ("video_fps", "30"), ("shot_print", "1"), ("alarms", ""), ("alarms", "07:00,23:59"), ("shelf_hotkey", ""), ("shelf_hotkey", "Win+Shift+Z"), ("shelf_hotkey", "Shift+F9"), ("hover", "0"), ("placement", "attached"), ("dock_size", "80"), ("win_buttons", "off"), ("desktop_menu", "0"), ("desktop_sort", ""), ("desktop_sort", "za"), ("win_mac", "0"), ("search_look", "windows"), ("dock_look", "full"), ("tray_icons", "menu"), ("control_look", "windows"), ("win_open", "any"), ("app_menu", "0"), ("search_key", "0"), ("control_center", "windows"), ("bar_date", "ddd d MMM"), ("setup", "done"), ("setup", "0"), ("setup", "11"), ("updates", "0"), ("mascot", "0"), ("island", "0"), ("mic_hotkey", "Ctrl+Alt+M"), ("corner_br", "off"), ("keys_app", "1"), ("switch", "0"), ("switch_windows", "1"), ("opens", "overview"), ("steps", "bubbles"), ("lyrics", "0"), ("island_notify", "0"), ("discord_notify", "1"), ("call", "0"), ("saver", "1"), ("saver_after", "15"), ("discord_app", ""), ("discord_app", "12345678901234567")] {
            assert!(valid(k, v), "{k}={v}");
        }
        for (k, v) in [("shot_hotkey", "PrintScreen"), ("shot_after", "word"), ("video_fps", "50"), ("shot_save", "yes"), ("alarms", "24:00"), ("alarms", "7:00"), ("alarms", "07:60"), ("alarms", "07:00,"), ("shelf_hotkey", "Shift+Z"), ("shelf_hotkey", "Z"), ("shelf_hotkey", "Ctrl+Ctrl+Z"), ("shelf_hotkey", "F9"), ("shelf_hotkey", "Ctrl+F25"), ("alarms", "01:00,02:00,03:00,04:00,05:00"), ("style", "x\ny=1"), ("other", "1"), ("dock_size", "81"), ("win_buttons", "top"), ("desktop_sort", "date"), ("search", "on"), ("control_center", "1"), ("bar_date", "HH:mm"), ("setup", ""), ("setup", "x"), ("setup", "123"), ("mic_hotkey", "M"), ("corner_br", "sleep"), ("focus_keep", "on"), ("switch", "yes"), ("opens", "music"), ("saver_after", "0"), ("discord_app", "1234567890123456"), ("discord_app", "1234567890123456x")] {
            assert!(!valid(k, v), "{k}={v}");
        }
        assert_eq!(hotkey("Win+Shift+Z"), Some((12, 0x5a)));
        assert_eq!(hotkey("Ctrl+F1"), Some((2, 0x70)));
    }

    #[test]
    fn setup_only_for_new_users() {
        let d = std::env::temp_dir().join(format!("ultra-setup-{}", std::process::id()));
        assert!(setup_ahead(&d));
        fs::create_dir_all(&d).unwrap();
        assert!(setup_ahead(&d));
        // Somebody who used the program before, with and without changed settings.
        fs::write(d.join("bar.log"), "").unwrap();
        assert!(!setup_ahead(&d));
        fs::write(d.join("island.cfg"), "style=solid\n").unwrap();
        assert!(!setup_ahead(&d));
        fs::write(d.join("island.cfg"), "style=solid\nsetup=4\n").unwrap();
        assert!(setup_ahead(&d));
        fs::write(d.join("island.cfg"), "style=solid\nsetup=done\n").unwrap();
        assert!(!setup_ahead(&d));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn writes_file() {
        let p = std::env::temp_dir().join(format!("ultra-settings-{}/island.cfg", std::process::id()));
        set(&p, &[("style".into(), "solid".into())]).unwrap();
        set(&p, &[("hover".into(), "0".into())]).unwrap();
        set(&p, &[("style".into(), "glass".into()), ("dock".into(), "0".into())]).unwrap();
        assert_eq!(read(&p).unwrap(), "style=glass\nhover=0\ndock=0\n");
        fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }
}
