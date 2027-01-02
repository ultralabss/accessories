//! The bar's and dock's part of `island.cfg`, the settings file of all Ultra Accessories programs.
//! One `key=value` per line; lines this program does not know are kept.
use windows::{
    core::*,
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    /// Top right corner, like on a Mac.
    Corner,
    /// A bubble next to the island.
    Island,
    /// A bubble at the end of the dock.
    Dock,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edge {
    Bottom,
    Left,
    Right,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    pub glass: bool,
    pub accent: Option<[u8; 3]>,
    pub lang: String,
    /// The island is joined to the top edge, so the bar is too.
    pub attached: bool,
    pub fullscreen_hide: bool,
    pub bar: bool,
    pub place: Place,
    pub date: String,
    pub tray_open: bool,
    pub weather: bool,
    /// Latitude and longitude; `None` asks Windows.
    pub weather_place: Option<(f64, f64)>,
    pub dock: bool,
    pub edge: Edge,
    pub size: f32,
    pub zoom: bool,
    /// The edge of the dock curves around the enlarged icon.
    pub curve: bool,
    /// A click beside the dock shows the desktop.
    pub desktop: bool,
    pub preview: bool,
    pub hide_taskbar: bool,
    /// Menus of tray icons in our look.
    pub tray_glass: bool,
    /// The desktop's own menu in our look.
    pub desk_glass: bool,
    /// Our panel in place of the quick settings of Windows.
    pub own_panel: bool,
    pub block: bool,
    /// The bin and the newest downloads at the end of the dock.
    pub bin: bool,
    pub downloads: bool,
    /// The dock as wide as the screen, without a gap, like the taskbar of Windows.
    pub full: bool,
    /// Tray icons in a menu behind the arrow instead of in a row.
    pub tray_menu: bool,
    /// Our control centre laid out like the one of Windows.
    pub win_panel: bool,
    /// The program in front and its menus at the top left.
    pub app_menu: bool,
    /// Our own file manager in place of the Explorer.
    pub files: bool,
    /// Our screenshots in place of the tool of Windows.
    pub shot: bool,
    /// Our own task manager opens instead of that of Windows.
    pub tasks: bool,
    /// Badges on the icons of programs with something new.
    pub badges: bool,
    /// Whether other windows stay out of the row of the island at the top.
    pub top: bool,
}

pub const SIZES: (f32, f32) = (28.0, 80.0);

/// Broadcast by whoever changed the file.
pub fn changed_message() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.SettingsChanged")) })
}

/// The colour chosen in our settings, unless it is the one of Windows.
pub fn chosen_accent() -> Option<[u8; 3]> {
    crate::accent::chosen(&std::fs::read_to_string(path()).ok()?)
}
fn path() -> std::path::PathBuf {
    crate::data_dir().join("island.cfg")
}

impl Config {
    pub fn load() -> Config {
        let c = Self::parse(&std::fs::read_to_string(path()).unwrap_or_default());
        crate::apps::OWN_FILES.store(c.files && crate::apps::has_files(), std::sync::atomic::Ordering::Relaxed);
        crate::apps::OWN_SHOTS.store(c.shot && crate::apps::has_files(), std::sync::atomic::Ordering::Relaxed);
        c
    }

    pub fn parse(s: &str) -> Config {
        let get = |k: &str| s.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).filter(|(n, _)| n.trim() == k).map(|(_, v)| v.trim()).last();
        let on = |k: &str| get(k) != Some("0");
        let dock = on("dock");
        Config {
            glass: get("style") != Some("solid"),
            accent: crate::accent::chosen(s),
            lang: get("lang").unwrap_or("auto").into(),
            attached: get("placement") == Some("attached"),
            fullscreen_hide: on("fullscreen_hide"),
            bar: on("bar"),
            place: match get("bar_place") {
                Some("island") => Place::Island,
                Some("dock") if dock => Place::Dock,
                _ => Place::Corner,
            },
            date: get("bar_date").filter(|d| !d.is_empty()).unwrap_or("ddd dd MM").into(),
            tray_open: get("bar_tray") != Some("closed"),
            weather: on("weather"),
            weather_place: get("weather_place").and_then(parse_place),
            dock,
            edge: match get("dock_pos") {
                Some("left") => Edge::Left,
                Some("right") => Edge::Right,
                _ => Edge::Bottom,
            },
            size: get("dock_size").and_then(|v| v.parse().ok()).filter(|v: &f32| v.is_finite()).unwrap_or(48.0).clamp(SIZES.0, SIZES.1),
            zoom: on("dock_zoom"),
            curve: get("dock_curve") == Some("1"),
            desktop: on("dock_desktop"),
            preview: on("dock_preview"),
            hide_taskbar: get("taskbar") != Some("keep"),
            tray_glass: on("tray_menus"),
            desk_glass: on("desktop_menu"),
            own_panel: get("control_center") != Some("windows"),
            block: on("block"),
            bin: on("dock_bin"),
            downloads: on("dock_downloads"),
            full: get("dock_look") == Some("full"),
            tray_menu: get("tray_icons") == Some("menu"),
            win_panel: get("control_look") == Some("windows"),
            app_menu: on("app_menu"),
            files: on("files"),
            shot: on("shot"),
            tasks: on("tasks"),
            badges: on("dock_badges"),
            // Like in Windows itself, windows go up to the edge there unless told otherwise.
            // The bar in the top right corner would lie on their tabs and buttons, so there the row is
            // always free. The setting itself stays as it is and counts again elsewhere.
            top: on("bar") && !matches!(get("bar_place"), Some("island")) && !(dock && get("bar_place") == Some("dock")) || get("block_top").map_or(get("dock_look") != Some("full"), |v| v != "0"),
        }
    }
}

fn parse_place(s: &str) -> Option<(f64, f64)> {
    let (a, b) = s.split_once(',')?;
    let (a, b): (f64, f64) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    (a.abs() <= 90.0 && b.abs() <= 180.0).then_some((a, b))
}

fn with(old: &str, key: &str, value: &str) -> String {
    let mut out: String = old.trim_start_matches('\u{feff}').lines().filter(|l| l.split_once('=').is_none_or(|(k, _)| k.trim() != key)).map(|l| format!("{l}\n")).collect();
    out += &format!("{key}={value}\n");
    out
}

/// Changes one key and tells every program, this one included.
pub fn set(key: &str, value: &str) {
    let write = || {
        let old = match std::fs::read_to_string(path()) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            r => r.unwrap_or_default(),
        };
        let tmp = path().with_extension("cfg.bar");
        std::fs::write(&tmp, with(&old, key, value))?;
        std::fs::rename(&tmp, path())
    };
    if let Err(e) = write() {
        crate::log(&format!("settings: {e}"));
    }
    let _ = unsafe { PostMessageW(Some(HWND_BROADCAST), changed_message(), WPARAM(0), LPARAM(0)) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_bad_values() {
        let c = Config::parse("");
        assert_eq!((c.place, c.edge, c.size, c.zoom, c.hide_taskbar), (Place::Corner, Edge::Bottom, 48.0, true, true));
        let c = Config::parse("dock_size=900\nweather_place=48.15, 17.11\nbar_place=dock\ndock_pos=left\ntaskbar=keep\n");
        assert_eq!((c.size, c.weather_place, c.place, c.edge, c.hide_taskbar), (80.0, Some((48.15, 17.11)), Place::Dock, Edge::Left, false));
        // Without a dock there is nothing to stand beside.
        assert_eq!(Config::parse("dock=0\nbar_place=dock").place, Place::Corner);
        assert_eq!(Config::parse("weather_place=Bratislava\ndock_size=NaN").weather_place, None);
        assert_eq!(Config::parse("dock_size=NaN").size, 48.0);
    }

    #[test]
    fn looks() {
        let c = Config::parse("");
        assert_eq!((c.bin, c.downloads, c.full, c.tray_menu, c.win_panel), (true, true, false, false, false));
        let c = Config::parse("dock_bin=0\ndock_downloads=0\ndock_look=full\ntray_icons=menu\ncontrol_look=windows");
        assert_eq!((c.bin, c.downloads, c.full, c.tray_menu, c.win_panel), (false, false, true, true, true));
    }

    #[test]
    fn accent() {
        assert_eq!(Config::parse("accent=red\n").accent, Some([0xec, 0x5f, 0x5d]));
        assert_eq!((Config::parse("").accent, Config::parse("accent=windows").accent), (None, None));
    }

    #[test]
    fn top_edge_and_badges() {
        let top = |s: &str| Config::parse(s).top;
        let dock = |s: &str| top(&format!("bar_place=dock\n{s}"));
        assert_eq!([dock(""), dock("dock_look=full"), dock("dock_look=full\nblock_top=1"), dock("block_top=0")], [true, false, true, false]);
        // At the top right the row is free whatever is set, elsewhere what was set counts again.
        assert_eq!(["bar_place=corner", "", "bar_place=island", "bar=0", "bar_place=dock\ndock=0"].map(|p| top(&format!("{p}\nblock_top=0"))), [true, true, false, false, true]);
        assert!(Config::parse("").badges && !Config::parse("dock_badges=0").badges);
    }

    #[test]
    fn keeps_other_keys() {
        assert_eq!(with("accent=blue\ndock=1\n", "dock", "0"), "accent=blue\ndock=0\n");
    }
}
