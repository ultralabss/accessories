//! Where the widgets of other programs get their values: notes on the disk, the media service of
//! Windows, our island, and Riot's public status page. Nothing touches a game or its processes.
use crate::{apps::{self, Game}, gfx, links, log, lyrics, paint::PICTURES, screen};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    sync::{atomic::{AtomicBool, AtomicU32, Ordering}, Mutex},
    time::{Duration, Instant, SystemTime},
};
use windows::{
    core::*,
    Win32::{Foundation::*, Globalization::*, UI::WindowsAndMessaging::*},
};

/// Adds a picture under a name of ours; those with the same beginning that `keep` refuses go.
fn put(begin: &str, new: Option<(String, (u32, u32, Vec<u8>))>, keep: impl Fn(&str) -> bool) {
    let mut all = PICTURES.lock().unwrap();
    all.retain(|p| p.0.strip_prefix(begin).is_none_or(&keep));
    all.extend(new);
}
pub fn there(key: String) -> String {
    if PICTURES.lock().unwrap().iter().any(|p| p.0 == key) { key } else { String::new() }
}
/// Given out by this part and not by the one for screen time.
pub fn ours(key: &str) -> bool {
    ["unread:", "steam:", "face:", "cover:"].iter().any(|b| key.starts_with(b))
}

// --- the bar's note about unread messages

/// `None` while the bar does not run.
pub static UNREAD: Mutex<Option<String>> = Mutex::new(None);
pub fn unread() -> impl FnMut() -> (Duration, bool) {
    let mut seen: Option<SystemTime> = None;
    let mut failed: Vec<String> = vec![];
    move || {
        let wait = Duration::from_secs(2);
        let p = crate::data_dir().join("unread.txt");
        let bar = unsafe { FindWindowW(w!("UltraBarInput"), None) }.is_ok();
        let now = std::fs::metadata(&p).and_then(|m| m.modified()).ok().filter(|_| bar);
        if now == seen {
            return (wait, false);
        }
        seen = now;
        let text = now.and_then(|_| std::fs::read_to_string(&p).ok());
        let keys: Vec<String> = text.as_deref().and_then(apps::badges).unwrap_or_default().iter().take(12).map(|b| b.key.to_string()).collect();
        put("unread:", None, |k| keys.iter().any(|x| x == k));
        for k in keys {
            if failed.contains(&k) || !there(format!("unread:{k}")).is_empty() {
                continue;
            }
            match screen::icon(&k) {
                Ok(i) => put("unread:", Some((format!("unread:{k}"), i)), |_| true),
                Err(e) => {
                    log(&format!("icon {k}: {:?}", e.code()));
                    failed.push(k);
                }
            }
        }
        let other = *UNREAD.lock().unwrap() != text;
        *UNREAD.lock().unwrap() = text;
        (wait, other)
    }
}

// --- the island and its call

pub static SAID: Mutex<Option<Value>> = Mutex::new(None);
fn ask() -> u32 {
    unsafe { RegisterWindowMessageW(w!("UltraAccessories.DiscordWidget")) }
}
fn island() -> Option<HWND> {
    unsafe { FindWindowW(w!("UltraIslandInput"), None) }.ok()
}
/// 1 mute, 2 deafen, 3 leave, 4 connect, 5 we need nothing more.
pub fn tell(hwnd: HWND, what: usize) {
    if let Some(h) = island() {
        let _ = unsafe { PostMessageW(Some(h), ask(), WPARAM(what), LPARAM(hwnd.0 as _)) };
    }
}
/// Asks an island that has started to keep us informed.
pub fn call(hwnd: HWND) -> impl FnMut() -> (Duration, bool) {
    let (mut known, hwnd) = (0, hwnd.0 as isize);
    let mut last = Instant::now();
    move || {
        let now = island().map_or(0, |h| h.0 as isize);
        // After a rest it has to be asked again, too.
        let rested = last.elapsed() > Duration::from_secs(12);
        last = Instant::now();
        let other = now != known;
        if now == 0 {
            *SAID.lock().unwrap() = None;
        } else if other || rested {
            tell(HWND(hwnd as _), 0);
        }
        known = now;
        (Duration::from_secs(5), other)
    }
}
/// What the island sends with `WM_COPYDATA`; false for anything else.
pub fn hear(what: usize, b: &[u8]) -> bool {
    match what {
        1 => match serde_json::from_slice::<Value>(b) {
            Ok(v) => {
                let id = |p: &Value| format!("{} {}", p["id"].as_str().unwrap_or(""), p["avatar"].as_str().unwrap_or(""));
                let all: Vec<String> = v["call"]["people"].as_array().into_iter().flatten().map(id).collect();
                put("face:", None, |k| all.iter().any(|a| a == k));
                *SAID.lock().unwrap() = Some(v);
                true
            }
            Err(_) => false,
        },
        2 => {
            let Some(cut) = b.iter().position(|c| *c == b'\n') else { return false };
            let Ok(v) = serde_json::from_slice::<Value>(&b[..cut]) else { return false };
            let (w, h, px) = (v["w"].as_u64().unwrap_or(0), v["h"].as_u64().unwrap_or(0), &b[cut + 1..]);
            let (Some(id), Some(avatar)) = (v["id"].as_str(), v["avatar"].as_str()) else { return false };
            if !(1..=256).contains(&w) || !(1..=256).contains(&h) || px.len() as u64 != w * h * 4 {
                return false;
            }
            let key = format!("{id} {avatar}");
            put("face:", Some((format!("face:{key}"), (w as u32, h as u32, px.to_vec()))), |k| k != key);
            true
        }
        _ => false,
    }
}
pub fn face(id: &str, avatar: &str) -> String {
    there(format!("face:{id} {avatar}"))
}

// --- Steam

/// `None` until it was looked for; then whether there is Steam, its games and the running one.
pub static STEAM: Mutex<Option<(Option<Vec<Game>>, u32)>> = Mutex::new(None);
fn stamp(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}
fn read(p: PathBuf) -> String {
    std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}
fn listing(p: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(p).into_iter().flatten().flatten().map(|f| f.path()).collect()
}
pub fn cover(id: u32, wide: bool) -> String {
    there(format!("steam:{id}{}", if wide { "w" } else { "t" }))
}
/// The picture Steam shows in its library, which it keeps in one of several ways.
fn picture(steam: &Path, id: u32, wide: bool) -> Option<(u32, u32, Vec<u8>)> {
    let cache = steam.join("appcache").join("librarycache");
    let own = cache.join(id.to_string());
    let names: [&str; 2] = if wide { ["header.jpg", "library_header.jpg"] } else { ["library_600x900.jpg", "library_capsule.jpg"] };
    let mut places = vec![own.clone()];
    places.extend(listing(&own).into_iter().filter(|p| p.is_dir()));
    let mut all: Vec<PathBuf> = names.iter().flat_map(|n| places.iter().map(move |p| p.join(n))).collect();
    all.extend(names.iter().map(|n| cache.join(format!("{id}_{n}"))));
    all.into_iter().find_map(|f| gfx::decode_pixels(&std::fs::read(f).ok()?, Some(if wide { 220 } else { 200 })).ok())
}
pub fn steam() -> impl FnMut() -> (Duration, bool) {
    let mut seen: Vec<Option<SystemTime>> = vec![];
    move || {
        let wait = Duration::from_secs(15);
        let key = windows_registry::CURRENT_USER.open(r"Software\Valve\Steam").ok();
        let steam = key.as_ref().and_then(|k| k.get_string("SteamPath").ok()).map(PathBuf::from).filter(|p| p.is_dir());
        let Some(steam) = steam else {
            let new = Some((None, 0));
            let other = *STEAM.lock().unwrap() != new;
            *STEAM.lock().unwrap() = new;
            return (Duration::from_secs(60), other);
        };
        let running = key.and_then(|k| k.get_u32("RunningAppID").ok()).unwrap_or(0);
        let mut places = vec![steam.join("steamapps")];
        let folders = apps::Vdf::parse(&read(steam.join("steamapps").join("libraryfolders.vdf")));
        places.extend(folders.at(&["libraryfolders"]).into_iter().flat_map(|f| f.kids()).filter_map(|(_, v)| v.text(&["path"])).map(|p| PathBuf::from(p).join("steamapps")));
        let configs: Vec<PathBuf> = listing(&steam.join("userdata")).into_iter().map(|p| p.join("config").join("localconfig.vdf")).filter(|p| p.is_file()).collect();
        let now: Vec<_> = places.iter().chain(&configs).map(|p| stamp(p)).collect();
        let before = STEAM.lock().unwrap().clone();
        let games = match before.as_ref().and_then(|b| b.0.clone()).filter(|_| now == seen) {
            Some(g) => g,
            None => {
                seen = now;
                let mut g: Vec<Game> = vec![];
                for f in places.iter().flat_map(|p| listing(p)) {
                    let n = f.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                    if n.starts_with("appmanifest_") && n.ends_with(".acf") {
                        // Steam's own folder is among the places as well.
                        g.extend(apps::game(&read(f)).filter(|x| g.iter().all(|y| y.id != x.id)));
                    }
                }
                configs.into_iter().for_each(|c| apps::played(&mut g, &read(c)));
                g.sort_by_key(|g| std::cmp::Reverse(g.last));
                g
            }
        };
        // One running that is not among the first ones moves there.
        let show: Vec<u32> = games.iter().filter(|g| g.id == running).chain(games.iter().take(6)).map(|g| g.id).collect();
        put("steam:", None, |k| show.iter().any(|i| k.trim_end_matches(['w', 't']) == i.to_string()));
        let new = Some((Some(games), running));
        let mut other = before != new;
        if other {
            for (id, wide) in show.iter().flat_map(|i| [(*i, false), (*i, true)]) {
                if cover(id, wide).is_empty() {
                    if let Some(p) = picture(&steam, id, wide) {
                        put("steam:", Some((format!("steam:{id}{}", if wide { "w" } else { "t" }), p)), |_| true);
                        other = true;
                    }
                }
            }
        }
        *STEAM.lock().unwrap() = new;
        (wait, other)
    }
}

/// The game that runs or was played last, and whether it runs.
fn latest() -> Option<(Game, bool)> {
    let s = STEAM.lock().unwrap();
    let (games, running) = s.as_ref()?;
    let g = games.as_ref()?;
    g.iter().find(|g| g.id == *running).or(g.iter().find(|g| g.last > 0)).map(|g| (g.clone(), g.id == *running))
}
/// Of which game, and what Steam said about it; `None` when it did not answer.
pub static POSTS: Mutex<Option<(u32, Option<apps::Posts>)>> = Mutex::new(None);
/// Steam tells both to everybody, without an account or a key. It learns only which game is meant.
pub fn posts() -> impl FnMut() -> (Duration, bool) {
    let mut last: Option<(u32, Instant)> = None;
    move || {
        let wait = Duration::from_secs(3);
        let Some((g, _)) = latest() else { return (wait, false) };
        if last.is_some_and(|(id, at)| id == g.id && at.elapsed() < Duration::from_secs(600)) {
            return (Duration::from_secs(15), false);
        }
        let get = |s: &str| links::download(&format!("https://api.steampowered.com/{s}appid={}", g.id));
        let news = get("ISteamNews/GetNewsForApp/v2/?count=5&maxlength=1&feeds=steam_community_announcements&");
        // For a game that Steam does not count there is an answer without a number.
        let players = get("ISteamUserStats/GetNumberOfCurrentPlayers/v1/?").ok().and_then(|b| apps::players(&b));
        if let Err(e) = &news {
            log(&format!("news of a game: {:?}", e.code()));
        }
        let list = news.ok().and_then(|b| apps::posts(&b));
        let new = list.map(|list| apps::Posts { players, list });
        last = Some((g.id, Instant::now() - Duration::from_secs(if new.is_none() { 480 } else { 0 })));
        let mut old = POSTS.lock().unwrap();
        // A short outage keeps what was there.
        if new.is_none() && old.as_ref().is_some_and(|o| o.0 == g.id && o.1.is_some()) {
            return (Duration::from_secs(15), false);
        }
        let new = Some((g.id, new));
        let other = *old != new;
        *old = new;
        (Duration::from_secs(15), other)
    }
}
pub fn steam_game(now: i64, sk: bool) -> Value {
    if STEAM.lock().unwrap().is_none() {
        return Value::Null;
    }
    let g = latest();
    let p = POSTS.lock().unwrap();
    let p = p.as_ref().filter(|p| g.as_ref().is_some_and(|g| g.0.id == p.0));
    let pic = g.as_ref().map(|g| cover(g.0.id, true)).unwrap_or_default();
    apps::steam_game(g.as_ref().map(|g| &g.0), g.as_ref().is_some_and(|g| g.1), p.map(|p| p.1.as_ref()), pic, now, sk)
}

// --- Valorant and League of Legends

/// What Riot's page for everybody said last, `None` before; the second is whether it failed.
pub type Said = Mutex<(Option<Vec<u8>>, bool)>;
pub static RIOT: Said = Mutex::new((None, false));
pub static LEAGUE: Said = Mutex::new((None, false));
#[derive(Clone, Copy, PartialEq)]
pub enum Riot {
    Valorant,
    League,
}
impl Riot {
    fn product(self) -> &'static str {
        if self == Riot::League { "league_of_legends" } else { "valorant" }
    }
    fn host(self) -> &'static str {
        if self == Riot::League { "lol" } else { "valorant" }
    }
    pub fn said(self) -> &'static Said {
        if self == Riot::League { &LEAGUE } else { &RIOT }
    }
}
pub fn place(g: Riot) -> &'static str {
    let mut b = [0u16; 8];
    let n = unsafe { GetUserDefaultGeoName(&mut b) }.max(1) as usize;
    let country = String::from_utf16_lossy(&b[..n - 1]);
    if g == Riot::League { apps::shard(&country) } else { apps::region(&country) }
}
pub fn riot(g: Riot) -> impl FnMut() -> (Duration, bool) {
    move || {
        let r = links::download(&format!("https://{}.secure.dyn.riotcdn.net/channels/public/x/status/{}.json", g.host(), place(g)));
        let good = r.as_ref().is_ok_and(|b| apps::status(b, false).is_some());
        if !good {
            log(&format!("status of {}: {:?}", g.host(), r.as_ref().err().map(|e| e.code())));
        }
        let mut old = g.said().lock().unwrap();
        // A short outage of the page keeps what it said before.
        let new = if good { (r.ok(), false) } else { (old.0.take(), true) };
        let other = *old != new || !good;
        *old = new;
        (Duration::from_secs(if good { 600 } else { 120 }), other)
    }
}
fn client(g: Riot) -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os("PROGRAMDATA")?).join("Riot Games");
    // The launcher may be there for another game alone.
    p.join("Metadata").join(format!("{}.live", g.product())).is_dir().then_some(())?;
    let v: Value = serde_json::from_slice(&std::fs::read(p.join("RiotClientInstalls.json")).ok()?).ok()?;
    ["rc_default", "rc_live"].iter().find_map(|k| v[*k].as_str()).map(PathBuf::from).filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")))
}
pub fn installed(g: Riot) -> bool {
    client(g).is_some()
}
/// The same as the shortcut on the desktop does.
pub fn play(g: Riot) {
    if let Some(c) = client(g) {
        if let Err(e) = std::process::Command::new(c).args([&format!("--launch-product={}", g.product()), "--launch-patchline=live"]).spawn() {
            log(&format!("{}: {e}", g.product()));
        }
    }
}

// --- music

static ART: AtomicU32 = AtomicU32::new(0);
pub fn song(slot: &crate::media::Slot, sk: bool) -> Value {
    let m = slot.lock().unwrap().clone();
    let Some(m) = m else { return apps::music(None, String::new(), sk) };
    let key = m.art_id.to_string();
    // Decoded once for each song.
    if ART.swap(m.art_id + 1, Ordering::Relaxed) != m.art_id + 1 {
        let p = m.art.as_ref().and_then(|a| gfx::decode_pixels(a, Some(460)).ok());
        put("cover:", p.map(|p| (format!("cover:{key}"), p)), |_| false);
    }
    apps::music(Some(apps::Song { title: &m.title, artist: &m.artist, playing: m.playing, at: m.now(), long: m.duration }), there(format!("cover:{key}")), sk)
}

// --- the words of a song, from the same collection as in the island

/// `lyrics` of the settings.
pub static WORDS: AtomicBool = AtomicBool::new(true);
/// The song asked for last.
static ASKED: Mutex<Option<(String, String, Instant)>> = Mutex::new(None);
pub fn words(hwnd: HWND, msg: u32, slot: &crate::media::Slot, sk: bool) -> Value {
    let on = WORDS.load(Ordering::Relaxed);
    let Some(m) = slot.lock().unwrap().clone() else { return serde_json::json!({"some": false, "list": []}) };
    let found = lyrics::known(&m.title, &m.artist);
    if on && found.is_none() && !m.title.is_empty() {
        let mut asked = ASKED.lock().unwrap();
        // After a failure once more, but not at once.
        if !asked.as_ref().is_some_and(|a| a.0 == m.title && a.1 == m.artist && a.2.elapsed() < Duration::from_secs(90)) {
            *asked = Some((m.title.clone(), m.artist.clone(), Instant::now()));
            lyrics::find(hwnd, msg, m.title.clone(), m.artist.clone(), m.duration);
        }
    }
    apps::lyrics(on, found.as_ref().map(|f| f.as_ref().map(|l| l.as_slice())), m.now(), sk)
}
/// Milliseconds until the next line, while the song runs.
pub fn next_line(slot: &crate::media::Slot) -> Option<u32> {
    let m = slot.lock().unwrap().clone().filter(|m| m.playing && WORDS.load(Ordering::Relaxed))?;
    let l = lyrics::known(&m.title, &m.artist)??;
    apps::next_line(&l, m.now()).map(|s| (s * 1000.0) as u32)
}
