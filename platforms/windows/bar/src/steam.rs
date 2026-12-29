//! Our menu for Steam's icon. Steam draws its own with a browser, in another process than the one
//! the icon belongs to, so there is nothing to read. Ours is made of the notes Steam keeps about
//! installed games on the disk and does everything with `steam://` links; the account, its
//! folder and the web are left alone.
use crate::{apps::{self, Pixels}, gfx, pop::Item};
use std::{path::{Path, PathBuf}, sync::Arc};
use windows::{core::*, Win32::System::Registry::*};

/// A program of its own among the games.
const VR: u32 = 250820;
/// Entries that are no game count down from here; games have their own numbers.
const LAST: u32 = u32::MAX;
const LINKS: [&str; 7] = ["steam://store", "steam://open/games", "steam://url/CommunityHome/", "steam://open/friends", "steam://open/settings", "steam://open/bigpicture", "steam://exit"];

pub fn owns(icon: &crate::tray::Icon) -> bool {
    let name = crate::tray::owner(icon);
    ["steam.exe", "steamwebhelper.exe"].contains(&name.as_str())
}

fn folder() -> Option<PathBuf> {
    text(HKEY_CURRENT_USER, r"Software\Valve\Steam", w!("SteamPath"), Default::default()).map(PathBuf::from).filter(|p| p.is_dir())
}
/// Whether we have a menu for this icon.
pub fn ready(icon: &crate::tray::Icon) -> bool {
    owns(icon) && folder().is_some()
}
/// What a double click does.
pub fn window() {
    apps::open("steam://open/main");
}

fn text(key: HKEY, sub: &str, name: PCWSTR, flags: REG_ROUTINE_FLAGS) -> Option<String> {
    let mut b = [0u16; 1024];
    let mut n = size_of_val(&b) as u32;
    unsafe { RegGetValueW(key, &HSTRING::from(sub), name, RRF_RT_REG_SZ | flags, None, Some(b.as_mut_ptr() as _), Some(&mut n)) }.ok().ok()?;
    Some(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])).filter(|s| !s.is_empty())
}

/// All values with this name in one of Steam's files, such as `"path"  "D:\\Games"`.
fn values(file: &str, name: &str) -> Vec<String> {
    let mut list = vec![];
    let mut chars = file.chars();
    let mut before: Option<String> = None;
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                let mut s = String::new();
                while let Some(c) = chars.next().filter(|c| *c != '"') {
                    s.push(if c == '\\' { chars.next().unwrap_or(c) } else { c });
                }
                match before.take() {
                    Some(k) => {
                        if k.eq_ignore_ascii_case(name) {
                            list.push(s);
                        }
                    }
                    None => before = Some(s),
                }
            }
            '{' | '}' => before = None,
            _ => {}
        }
    }
    list
}

#[derive(Debug, PartialEq)]
struct Game {
    id: u32,
    name: String,
    /// When it was last played, in seconds; 0 for never.
    last: u64,
}
fn game(file: &str) -> Option<Game> {
    let one = |n: &str| values(file, n).into_iter().next();
    Some(Game { id: one("appid")?.parse().ok()?, name: one("name").filter(|n| !n.is_empty())?, last: one("LastPlayed").and_then(|l| l.parse().ok()).unwrap_or(0) })
}
/// Every installed game, the one played last first.
fn games(steam: &Path) -> Vec<Game> {
    let read = |p: PathBuf| std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let mut places: Vec<PathBuf> = vec![steam.into()];
    places.extend(values(&read(steam.join("steamapps").join("libraryfolders.vdf")), "path").into_iter().map(PathBuf::from));
    let mut list: Vec<Game> = vec![];
    for p in places {
        for f in std::fs::read_dir(p.join("steamapps")).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().to_lowercase();
            if n.starts_with("appmanifest_") && n.ends_with(".acf") {
                // Steam's own folder is among the places as well.
                list.extend(game(&read(f.path())).filter(|g| list.iter().all(|x| x.id != g.id)));
            }
        }
    }
    list.sort_by_key(|g| std::cmp::Reverse(g.last));
    list
}

/// Small pictures of games: `<id>/<hash>.jpg`, before that `<id>_icon.jpg`, else what Windows'
/// list of installed programs names.
fn picture(steam: &Path, id: u32) -> Option<Pixels> {
    let cache = steam.join("appcache").join("librarycache");
    let hash = |n: &str| n.len() == 44 && n.ends_with(".jpg") && n[..40].bytes().all(|b| b.is_ascii_hexdigit());
    let mut files: Vec<PathBuf> = std::fs::read_dir(cache.join(id.to_string())).into_iter().flatten().flatten().filter(|f| f.file_name().to_str().is_some_and(hash)).map(|f| f.path()).collect();
    files.push(cache.join(format!("{id}_icon.jpg")));
    let listed = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Steam App {id}");
    files.extend(text(HKEY_LOCAL_MACHINE, &listed, w!("DisplayIcon"), RRF_SUBKEY_WOW6464KEY).filter(|f| f.to_lowercase().ends_with(".ico")).map(PathBuf::from));
    files.iter().filter_map(|f| gfx::decode_pixels(&std::fs::read(f).ok()?, Some(32)).ok()).find(|p| p.0 == p.1)
}

/// None without Steam's folder.
pub fn menu() -> Option<Vec<Item>> {
    let sk = crate::slovak();
    folder().map(|steam| list(&steam, sk))
}
fn list(steam: &Path, sk: bool) -> Vec<Item> {
    let all = games(steam);
    let mut items: Vec<Item> = all.iter().filter(|g| g.last > 0 && g.id != VR).take(5).map(|g| Item { icon: picture(steam, g.id).map(Arc::new), ..Item::new(g.id, &short(&g.name), false) }).collect();
    let t = |s: &'static str, e: &'static str| if sk { s } else { e };
    let names = [t("Obchod", "Store"), t("Knižnica", "Library"), t("Komunita", "Community"), t("Priatelia", "Friends"), t("Nastavenia", "Settings"), t("Veľký obraz", "Big Picture"), t("Ukončiť Steam", "Exit Steam")];
    let link = |n: usize| Item::new(LAST - n as u32, names[n], false);
    let vr = all.iter().any(|g| g.id == VR).then(|| Item::new(VR, "SteamVR", false));
    let groups = [vec![link(0), link(1), link(2)], vec![link(3), link(4)], std::iter::once(link(5)).chain(vr).collect(), vec![link(6)]];
    for g in groups {
        if !items.is_empty() {
            items.push(Item::default());
        }
        items.extend(g);
    }
    items
}
fn short(s: &str) -> String {
    if s.chars().count() <= 34 { s.into() } else { s.chars().take(33).collect::<String>().trim_end().to_string() + "…" }
}
fn link(id: u32) -> String {
    LINKS.get((LAST - id) as usize).map_or_else(|| format!("steam://rungameid/{id}"), |l| l.to_string())
}
pub fn choose(id: u32) {
    if id != 0 {
        apps::open(&link(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_a_menu_of_the_files() {
        let at = std::env::temp_dir().join(format!("ultra-steam-{}", std::process::id()));
        let (steam, other) = (at.join("Steam"), at.join("Other"));
        for d in [steam.join("steamapps"), other.join("steamapps"), steam.join("appcache/librarycache/730")] {
            std::fs::create_dir_all(d).unwrap();
        }
        let path = |p: &Path| p.to_string_lossy().replace('\\', "\\\\");
        std::fs::write(steam.join("steamapps/libraryfolders.vdf"), format!("\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t\t\"apps\"\n\t\t{{\n\t\t\t\"730\"\t\t\"1\"\n\t\t}}\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n", path(&steam), path(&other))).unwrap();
        let put = |lib: &Path, id: u32, name: &str, last: u64| std::fs::write(lib.join(format!("steamapps/appmanifest_{id}.acf")), format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"LastPlayed\"\t\t\"{last}\"\n\t\"UserConfig\"\n\t{{\n\t\t\"name\"\t\t\"no\"\n\t}}\n}}\n")).unwrap();
        put(&steam, 730, "Counter-Strike 2", 50);
        put(&steam, 228980, "Steamworks Common Redistributables", 0);
        put(&other, 10, "The \\\"Old\\\" One", 90);
        put(&other, VR, "SteamVR", 99);
        for n in 0..5 {
            put(&other, 1000 + n, &format!("Game {n}"), 60 + n as u64);
        }
        let l = list(&steam, false);
        assert_eq!(l.iter().map(|i| i.text.as_str()).collect::<Vec<_>>(), ["The \"Old\" One", "Game 4", "Game 3", "Game 2", "Game 1", "", "Store", "Library", "Community", "", "Friends", "Settings", "", "Big Picture", "SteamVR", "", "Exit Steam"]);
        let of = |t: &str| link(l.iter().find(|i| i.text == t).unwrap().id);
        assert_eq!((of("Game 4"), of("Exit Steam"), of("SteamVR")), ("steam://rungameid/1004".into(), "steam://exit".into(), "steam://rungameid/250820".into()));
        assert_eq!((of("Store"), of("Library"), of("Friends"), of("Big Picture")), ("steam://store".into(), "steam://open/games".into(), "steam://open/friends".into(), "steam://open/bigpicture".into()));
        // Nothing but the links where nothing is installed.
        assert_eq!(list(&at.join("none"), true)[0].text, "Obchod");
        std::fs::remove_dir_all(at).unwrap();
    }
}
