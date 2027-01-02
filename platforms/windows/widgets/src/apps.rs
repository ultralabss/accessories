//! Discord, Steam, Valorant, music and unread messages in the words of a widget. No Windows calls.
use serde_json::{json, Value};
use std::collections::BTreeMap;

// --- unread messages: the bar notes the badges of its dock in `unread.txt`

pub struct Badge<'a> {
    /// 0 for a badge without a number.
    pub count: u32,
    pub name: &'a str,
    /// What opens the program.
    pub key: &'a str,
}
/// `None` while badges are not read at all.
pub fn badges(file: &str) -> Option<Vec<Badge<'_>>> {
    (file.trim() != "-").then(|| {
        file.lines()
            .filter_map(|l| {
                let mut p = l.splitn(3, '\t');
                Some(Badge { count: p.next()?.parse().ok()?, name: p.next()?, key: p.next().filter(|k| !k.is_empty())? })
            })
            .collect()
    })
}
/// `file` is `None` while the bar does not run. `icon` gives the key of a picture.
pub fn unread(file: Option<&str>, icon: impl Fn(&str) -> String, sk: bool) -> Value {
    let t = |a: &'static str, b: &'static str| if sk { a } else { b };
    let Some(list) = file.and_then(badges) else {
        return json!({"ready": false, "total": 0, "list": [], "note": t("Zapni odznaky na ikonkách v nastaveniach docku.", "Turn on badges on icons in the settings of the dock.")});
    };
    let total: u32 = list.iter().map(|b| b.count).sum();
    // Most first, those without a number last.
    let mut list = list;
    list.sort_by_key(|b| std::cmp::Reverse(b.count));
    let note = if list.is_empty() { t("Všetko máš prečítané.", "You are all caught up.") } else { "" };
    let shown = |n: u32| match n { 0 => String::new(), n if n > 99 => "99+".into(), n => n.to_string() };
    let out: Vec<_> = list.iter().map(|b| json!({"name": b.name, "key": b.key, "icon": icon(b.key), "count": shown(b.count)})).collect();
    json!({"ready": true, "total": total, "some": !list.is_empty(), "list": out, "note": note})
}
/// Of Discord's own messages.
fn discord_unread(file: Option<&str>) -> u32 {
    let is = |b: &Badge| b.name.to_lowercase().contains("discord") || b.key.to_lowercase().contains("discord");
    file.and_then(badges).map_or(0, |l| l.iter().filter(|b| is(b)).map(|b| b.count).sum())
}

// --- Discord: the island is the one program it lets in, and tells us

/// `said` is what the island sent, `None` while it does not run. `now` in seconds since 1970.
pub fn discord(said: Option<&Value>, unread: Option<&str>, now: i64, face: impl Fn(&str, &str) -> String, sk: bool) -> Value {
    let t = |a: &'static str, b: &'static str| if sk { a } else { b };
    let state = said.and_then(|s| s["state"].as_str()).unwrap_or("none");
    // What to do about it: open Discord, connect, or the settings.
    let (note, act) = match state {
        "none" => (t("Hovor ukazuje Ultra Island. Zapni ho v nastaveniach.", "Ultra Island shows the call. Turn it on in the settings."), "setup"),
        "off" => (t("Hovor z Discordu je v nastaveniach vypnutý.", "The Discord call is turned off in the settings."), "setup"),
        "noapp" => (t("Prepoj Discord v nastaveniach a uvidíš tu svoj hovor.", "Connect Discord in the settings to see your call here."), "setup"),
        "closed" => (t("Discord nie je spustený.", "Discord is not running."), "open"),
        "ask" => (t("Discord čaká na prepojenie.", "Discord is not connected yet."), "connect"),
        "denied" => (t("Discord prepojenie odmietol.", "Discord refused the connection."), "connect"),
        "waiting" => (t("Potvrď prepojenie v Discorde.", "Confirm the connection in Discord."), "open"),
        "error" => (t("Discord teraz neodpovedá.", "Discord does not answer right now."), "connect"),
        _ => (t("Nie si v žiadnom hovore.", "You are not in a call."), "open"),
    };
    let missed = discord_unread(unread);
    let call = said.map(|s| &s["call"]).filter(|c| c.is_object() && state == "ok");
    let Some(c) = call else {
        return json!({"in": false, "note": note, "act": act, "setup": act == "setup", "connect": act == "connect", "open": act == "open", "unread": missed});
    };
    let people: Vec<_> = c["people"].as_array().into_iter().flatten().map(|p| {
        let s = |k: &str| p[k].as_str().unwrap_or("");
        let (mute, deaf) = (p["mute"] == true, p["deaf"] == true);
        json!({"name": s("name"), "icon": face(s("id"), s("avatar")), "speaks": p["speaks"] == true && !mute && !deaf, "state": if deaf { "headphones-off" } else if mute { "mic-off" } else { "" }})
    }).collect();
    let secs = c["since"].as_i64().filter(|s| *s > 0).map_or(0, |s| (now - s).max(0));
    let time = if secs < 3600 { format!("{} min", secs / 60) } else { format!("{} h {} min", secs / 3600, secs / 60 % 60) };
    let name = c["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(t("Hovor", "Call"));
    let more = |n: usize| if people.len() > n { format!("+{}", people.len() - n) } else { String::new() };
    json!({"in": true, "name": name, "time": time, "mute": c["mute"] == true || c["deaf"] == true, "deaf": c["deaf"] == true, "count": people.len(), "more3": more(3), "more4": more(4), "more6": more(6), "people": people, "unread": missed})
}

// --- Steam: what it notes about games on the disk

/// Steam's files: names in quotes, each with a text or with more of the same in braces.
#[derive(Debug, PartialEq)]
pub enum Vdf {
    Text(String),
    Tree(BTreeMap<String, Vdf>),
}
impl Vdf {
    pub fn parse(s: &str) -> Vdf {
        fn tree(c: &mut std::iter::Peekable<std::str::Chars>, deep: usize) -> Vdf {
            let (mut out, mut name) = (BTreeMap::new(), None::<String>);
            while let Some(k) = c.next() {
                match k {
                    '"' => {
                        let mut s = String::new();
                        while let Some(k) = c.next().filter(|k| *k != '"') {
                            s.push(if k == '\\' { c.next().unwrap_or(k) } else { k });
                        }
                        match name.take() {
                            Some(n) => drop(out.insert(n, Vdf::Text(s))),
                            None => name = Some(s.to_lowercase()),
                        }
                    }
                    '{' if deep < 40 => drop(name.take().map(|n| out.insert(n, tree(c, deep + 1)))),
                    '{' | '}' => break,
                    _ => {}
                }
            }
            Vdf::Tree(out)
        }
        tree(&mut s.chars().peekable(), 0)
    }
    /// Names in small letters, as Steam itself changes them now and then.
    pub fn at(&self, path: &[&str]) -> Option<&Vdf> {
        path.iter().try_fold(self, |v, p| if let Vdf::Tree(t) = v { t.get(*p) } else { None })
    }
    pub fn text(&self, path: &[&str]) -> Option<&str> {
        self.at(path).and_then(|v| if let Vdf::Text(s) = v { Some(s.as_str()) } else { None })
    }
    pub fn number(&self, path: &[&str]) -> u64 {
        self.text(path).and_then(|s| s.parse().ok()).unwrap_or(0)
    }
    pub fn kids(&self) -> impl Iterator<Item = (&String, &Vdf)> {
        if let Vdf::Tree(t) = self { Some(t) } else { None }.into_iter().flatten()
    }
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Game {
    pub id: u32,
    pub name: String,
    pub last: u64,
    /// In minutes: all, and of the last two weeks.
    pub played: (u64, u64),
}
/// Tools that Steam installs beside games.
const TOOLS: [u32; 3] = [228980, 250820, 1070560];
pub fn game(manifest: &str) -> Option<Game> {
    let v = Vdf::parse(manifest);
    let a = v.at(&["appstate"])?;
    let id = a.text(&["appid"])?.parse().ok().filter(|i| !TOOLS.contains(i))?;
    let name = a.text(&["name"]).filter(|n| !n.is_empty() && !n.starts_with("Proton ") && !n.starts_with("Steam Linux Runtime"))?;
    Some(Game { id, name: name.into(), last: a.number(&["lastplayed"]), played: (0, 0) })
}
/// Adds how long they were played, from `localconfig.vdf` of an account.
pub fn played(list: &mut [Game], config: &str) {
    let v = Vdf::parse(config);
    let Some(apps) = v.at(&["userlocalconfigstore", "software", "valve", "steam", "apps"]) else { return };
    for g in list {
        if let Some(a) = apps.at(&[&g.id.to_string()]) {
            g.played = (g.played.0.max(a.number(&["playtime"])), g.played.1.max(a.number(&["playtime2wks"])));
            g.last = g.last.max(a.number(&["lastplayed"]));
        }
    }
}
/// `games`: `None` without Steam, the one played last first. `cover` gives the key of a picture, tall or wide.
pub fn steam(games: Option<&[Game]>, running: u32, cover: impl Fn(u32, bool) -> String, sk: bool) -> Value {
    let t = |a: &'static str, b: &'static str| if sk { a } else { b };
    let Some(all) = games else { return json!({"list": [], "note": t("Steam nie je nainštalovaný.", "Steam is not installed.")}) };
    let hours = |m: u64| match m {
        0 => String::new(),
        m if m < 60 => format!("{m} min"),
        m if m < 6000 && !sk => format!("{:.1} h", m as f64 / 60.0),
        m if m < 6000 => format!("{:.1} h", m as f64 / 60.0).replace('.', ","),
        m => format!("{} h", m / 60),
    };
    let mut l: Vec<&Game> = all.iter().collect();
    l.sort_by_key(|g| g.id != running);
    let list: Vec<_> = l.iter().take(6).map(|g| {
        let weeks = hours(g.played.1);
        let time = match (g.id == running, weeks.is_empty(), hours(g.played.0)) {
            (true, ..) => t("Práve hráš", "Playing now").to_string(),
            (_, _, h) if h.is_empty() => t("Ešte nehrané", "Not played yet").into(),
            (_, true, h) => if sk { format!("{h} celkovo") } else { format!("{h} in total") },
            (_, _, h) => if sk { format!("{h}, z toho {weeks} za 2 týždne") } else { format!("{h}, {weeks} in 2 weeks") },
        };
        json!({"id": g.id.to_string(), "name": g.name, "tall": cover(g.id, false), "wide": cover(g.id, true), "time": time, "hours": hours(g.played.0), "playing": g.id == running})
    }).collect();
    json!({"list": list, "note": if all.is_empty() { t("Nemáš nainštalovanú žiadnu hru.", "No game is installed.") } else { "" }})
}

// --- Valorant: only what Riot tells everybody

/// The servers of a country, in the words of Riot's status page.
pub fn region(country: &str) -> &'static str {
    match country {
        "US" | "CA" => "na",
        "BR" => "br",
        "MX" | "AR" | "CL" | "CO" | "PE" | "VE" | "UY" | "PY" | "BO" | "EC" | "CR" | "PA" | "GT" | "HN" | "SV" | "NI" | "DO" => "latam",
        "KR" => "kr",
        "JP" | "AU" | "NZ" | "SG" | "MY" | "TH" | "VN" | "PH" | "ID" | "IN" | "TW" | "HK" | "MO" | "PK" | "BD" | "LK" | "MN" => "ap",
        _ => "eu",
    }
}
/// The same for League of Legends, whose servers are named otherwise.
pub fn shard(country: &str) -> &'static str {
    match country {
        "US" | "CA" => "na1",
        "BR" => "br1",
        "MX" | "CR" | "PA" | "GT" | "HN" | "SV" | "NI" | "DO" | "CO" | "VE" | "EC" => "la1",
        "AR" | "CL" | "PE" | "UY" | "PY" | "BO" => "la2",
        "KR" => "kr",
        "JP" => "jp1",
        "AU" | "NZ" => "oc1",
        "SG" | "MY" | "TH" | "PH" | "ID" => "sg2",
        "VN" => "vn2",
        "TW" | "HK" | "MO" => "tw2",
        "TR" => "tr1",
        "SK" | "CZ" | "PL" | "HU" | "RO" | "BG" | "GR" | "HR" | "SI" | "RS" | "BA" | "MK" | "ME" | "AL" | "XK" | "EE" | "LV" | "LT" | "FI" | "SE" | "NO" | "DK" | "IS" | "CY" => "eun1",
        _ => "euw1",
    }
}
/// What is written on the status page, `None` if this is no such thing.
pub fn status(b: &[u8], sk: bool) -> Option<Value> {
    let v: Value = serde_json::from_slice(b).ok()?;
    let (plans, troubles) = (v["maintenances"].as_array()?, v["incidents"].as_array()?);
    // Riot writes neither Slovak nor Czech.
    let title = |e: &Value| {
        let all = e["titles"].as_array()?;
        let t = all.iter().find(|t| t["locale"] == "en_US").or(all.first())?;
        Some(t["content"].as_str()?.trim().to_string())
    };
    // Consoles have messages of their own.
    let ours = |e: &&Value| e["platforms"].as_array().is_none_or(|p| p.is_empty() || p.iter().any(|p| p == "windows"));
    let t = |a: &'static str, b: &'static str| if sk { a } else { b };
    // How much each matters: a note stays on the page for months, and even "critical" may be about
    // payments only, so what it is about is left to its title.
    let trouble = |e: &Value| match e["incident_severity"].as_str() { Some("critical") => 3, Some("info" | "informational") => 0, _ => 2 };
    let plan = |e: &Value| match e["maintenance_status"].as_str() { Some("in_progress") => 4, Some("complete" | "completed") => 0, _ => 1 };
    let mut all: Vec<(i32, String)> = troubles.iter().filter(ours).map(|e| (trouble(e), e)).chain(plans.iter().filter(ours).map(|e| (plan(e), e))).filter_map(|(n, e)| Some((n, title(e)?))).filter(|e| e.0 > 0).collect();
    all.sort_by_key(|e| -e.0);
    let (text, tone) = match all.first().map_or(0, |e| e.0) {
        0 => (t("Servery bežia", "Servers are up"), "green"),
        1 => (t("Plánovaná údržba", "Maintenance planned"), "blue"),
        4 => (t("Prebieha údržba", "Under maintenance"), "red"),
        _ => (t("Riot hlási problém", "Issue reported"), "yellow"),
    };
    let look = |n: i32| match n { 1 => ("clock", "blue"), 2 => ("triangle-alert", "yellow"), _ => ("triangle-alert", "red") };
    let list: Vec<_> = all.iter().map(|(n, s)| json!({"title": s, "icon": look(*n).0, "tone": look(*n).1})).collect();
    Some(json!({"text": text, "tone": tone, "list": list}))
}

// --- one game of Steam: what its makers wrote, and how many play it now

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Posts {
    pub players: Option<u64>,
    /// When, in seconds since 1970, and the title.
    pub list: Vec<(i64, String)>,
}
pub fn players(b: &[u8]) -> Option<u64> {
    let v: Value = serde_json::from_slice(b).ok()?;
    v["response"]["player_count"].as_u64()
}
pub fn posts(b: &[u8]) -> Option<Vec<(i64, String)>> {
    let v: Value = serde_json::from_slice(b).ok()?;
    let all = v["appnews"]["newsitems"].as_array()?;
    Some(all.iter().filter_map(|n| Some((n["date"].as_i64()?, n["title"].as_str()?.trim().to_string()))).filter(|n| !n.1.is_empty()).take(5).collect())
}
/// `1234567` as `1 234 567` or `1,234,567`.
fn many(n: u64, sk: bool) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(if sk { '\u{a0}' } else { ',' });
        }
        out.push(c);
    }
    out
}
/// `game`: the one running or played last; `None` without Steam or games. `posts` is `None` while
/// they are looked for, `Some(None)` when Steam did not answer.
pub fn steam_game(game: Option<&Game>, running: bool, posts: Option<Option<&Posts>>, cover: String, now: i64, sk: bool) -> Value {
    let t = |a: &'static str, b: &'static str| if sk { a } else { b };
    let Some(g) = game else { return json!({"some": false, "note": t("Keď si zahráš hru zo Steamu, uvidíš tu jej novinky.", "Play a game from Steam to see its news here.")}) };
    let ago = |at: i64| match (now - at).max(0) / 86_400 {
        0 => t("dnes", "today").to_string(),
        1 => t("včera", "yesterday").into(),
        n if n < 30 => if sk { format!("pred {n} dňami") } else { format!("{n} days ago") },
        n if n < 60 => t("pred mesiacom", "a month ago").into(),
        n if n < 365 => if sk { format!("pred {} mesiacmi", n / 30) } else { format!("{} months ago", n / 30) },
        _ => t("pred viac ako rokom", "over a year ago").into(),
    };
    let p = posts.flatten();
    let list: Vec<_> = p.iter().flat_map(|p| &p.list).map(|(at, s)| json!({"title": s, "when": ago(*at)})).collect();
    let note = match posts {
        None => t("Zisťujem novinky…", "Looking for news…"),
        Some(None) => t("Steam teraz neodpovedá.", "Steam does not answer right now."),
        _ if list.is_empty() => t("Táto hra nemá žiadne novinky.", "This game has no news."),
        _ => "",
    };
    let players = p.and_then(|p| p.players).map(|n| many(n, sk)).unwrap_or_default();
    json!({"some": true, "id": g.id.to_string(), "name": g.name, "wide": cover, "playing": running, "players": players, "list": list, "note": note})
}

// --- the words of a song

/// `lines`: `None` while they are looked for, `Some(None)` when there are none.
pub fn lyrics(on: bool, lines: Option<Option<&[(f64, String)]>>, at: f64, sk: bool) -> Value {
    let t = |a: &'static str, b: &'static str| if sk { a } else { b };
    let note = |s: &str| json!({"some": false, "note": s, "list": []});
    let all = match (on, lines) {
        (false, _) => return note(t("Texty piesní sú v nastaveniach vypnuté.", "Lyrics are turned off in the settings.")),
        (_, None) => return note(t("Hľadám text…", "Looking for the lyrics…")),
        (_, Some(None)) => return note(t("K tejto skladbe text nie je.", "There are no lyrics for this song.")),
        (_, Some(Some(l))) => l,
    };
    // How many have begun; the last of them is sung now.
    let n = all.partition_point(|l| l.0 <= at) as i64;
    let line = |k: i64| match k {
        -1 => "♪",
        k if k < -1 => "",
        k => all.get(k as usize).map_or("", |l| if l.1.trim().is_empty() { "♪" } else { l.1.trim() }),
    };
    let list: Vec<_> = (n - 3..n + 4).map(|k| json!({"text": line(k), "now": k == n - 1, "tone": match k - (n - 1) { 0 => "primary", -1 | 1 => "shade-55", _ => "shade-35" }})).collect();
    json!({"some": true, "note": "", "before": line(n - 2), "now": line(n - 1), "next": line(n), "after": line(n + 1), "list": list})
}
/// Seconds until the next line.
pub fn next_line(lines: &[(f64, String)], at: f64) -> Option<f64> {
    lines.get(lines.partition_point(|l| l.0 <= at)).map(|l| l.0 - at)
}

// --- music

pub struct Song<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub playing: bool,
    pub at: f64,
    pub long: f64,
}
pub fn music(s: Option<Song>, cover: String, sk: bool) -> Value {
    let Some(s) = s else { return json!({"some": false, "note": if sk { "Nič nehrá." } else { "Nothing is playing." }}) };
    let clock = |s: f64| format!("{}:{:02}", s as u64 / 60, s as u64 % 60);
    // A live stream has no end.
    let long = s.long > 1.0 && s.long < 86_400.0;
    let at = s.at.clamp(0.0, s.long.max(0.0));
    json!({"some": true, "title": s.title, "artist": s.artist, "playing": s.playing, "cover": cover, "timed": long,
        "share": if long { at / s.long } else { 0.0 }, "at": if long { clock(at) } else { String::new() }, "left": if long { format!("-{}", clock((s.long.floor() - at.floor()).max(0.0))) } else { String::new() }})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unread_lines() {
        let f = "0\tMail\tC:\\Mail.exe\n12\tDiscord\tC:\\x\\Discord.lnk\nbroken\n140\tChat\tshell:AppsFolder\\chat\n";
        let v = unread(Some(f), |k| format!("i:{k}"), true);
        assert_eq!((v["total"].as_u64(), v["list"][0]["count"].as_str(), v["list"][1]["name"].as_str(), v["list"][2]["count"].as_str()), (Some(152), Some("99+"), Some("Discord"), Some("")));
        assert_eq!(unread(Some(""), |_| String::new(), false)["note"], "You are all caught up.");
        for f in [None, Some("-\n")] {
            assert_eq!(unread(f, |_| String::new(), false)["ready"], false);
        }
        assert_eq!(discord_unread(Some(f)), 12);
    }
    #[test]
    fn a_call() {
        let said = json!({"state": "ok", "call": {"name": "", "since": 1000, "mute": false, "deaf": true, "people": [{"id": "1", "avatar": "a", "name": "Eva", "speaks": true, "mute": true, "deaf": false}, {"id": "2", "avatar": "", "name": "Ján", "speaks": true}]}});
        let v = discord(Some(&said), None, 1000 + 3725, |a, b| format!("{a}{b}"), true);
        assert_eq!((v["in"].as_bool(), v["name"].as_str(), v["time"].as_str(), v["mute"].as_bool()), (Some(true), Some("Hovor"), Some("1 h 2 min"), Some(true)));
        assert_eq!((v["people"][0]["speaks"].as_bool(), v["people"][0]["state"].as_str(), v["people"][1]["speaks"].as_bool(), v["people"][0]["icon"].as_str()), (Some(false), Some("mic-off"), Some(true), Some("1a")));
        assert_eq!(discord(None, None, 0, |_, _| String::new(), true)["setup"], true);
        // Without a call it is connected all the same.
        let v = discord(Some(&json!({"state": "ok", "call": null})), Some("3\tDiscord\tx"), 0, |_, _| String::new(), false);
        assert_eq!((v["in"].as_bool(), v["open"].as_bool(), v["unread"].as_u64()), (Some(false), Some(true), Some(3)));
    }
    #[test]
    fn games() {
        let g = |id: u32, name: &str| format!("\"AppState\"\n{{\n\t\"appid\"\t\"{id}\"\n\t\"name\"\t\"{name}\"\n\t\"LastPlayed\"\t\"5\"\n\t\"UserConfig\"\n\t{{\n\t\t\"name\"\t\"no\"\n\t}}\n}}");
        let mut l = vec![game(&g(10, "The \\\"Old\\\" One")).unwrap(), game(&g(730, "Shooter")).unwrap()];
        assert!(game(&g(228980, "Redistributables")).is_none() && game("{}").is_none());
        played(&mut l, "\"UserLocalConfigStore\" { \"Software\" { \"Valve\" { \"Steam\" { \"apps\" { \"730\" { \"LastPlayed\" \"9\" \"Playtime2wks\" \"90\" \"Playtime\" \"7200\" } } } } } }");
        assert_eq!((l[0].name.as_str(), l[1].last, l[1].played), ("The \"Old\" One", 9, (7200, 90)));
        let v = steam(Some(&l), 10, |i, w| format!("{i}{w}"), true);
        assert_eq!((v["list"][0]["time"].as_str(), v["list"][1]["time"].as_str(), v["list"][1]["tall"].as_str()), (Some("Práve hráš"), Some("120 h, z toho 1,5 h za 2 týždne"), Some("730false")));
        assert!(!steam(None, 0, |_, _| String::new(), false)["note"].as_str().unwrap().is_empty());
        // Anything may be in a file, also nothing but braces.
        Vdf::parse(&"\"a\" {".repeat(5000));
    }
    #[test]
    fn servers() {
        let e = |k: &str, v: &str, l: &str| json!({"titles": [{"locale": "en_US", "content": "Down"}, {"locale": "fr_FR", "content": "Panne"}], k: v, "platforms": [l]});
        let s = |m: Vec<Value>, i: Vec<Value>, sk| status(json!({"id": "eu", "maintenances": m, "incidents": i}).to_string().as_bytes(), sk).unwrap();
        assert_eq!(s(vec![], vec![], true)["tone"], "green");
        let v = s(vec![], vec![e("incident_severity", "warning", "windows")], true);
        assert_eq!((v["text"].as_str(), v["list"][0]["title"].as_str()), (Some("Riot hlási problém"), Some("Down")));
        assert_eq!(s(vec![e("maintenance_status", "scheduled", "windows")], vec![], false)["text"], "Maintenance planned");
        assert_eq!(s(vec![e("maintenance_status", "in_progress", "windows")], vec![e("incident_severity", "critical", "ps5")], false)["text"], "Under maintenance");
        assert_eq!(s(vec![], vec![e("incident_severity", "info", "windows")], false), s(vec![], vec![], false));
        assert!(status(b"<html>", true).is_none() && status(b"{}", true).is_none());
        assert_eq!((region("SK"), region("US"), region("JP")), ("eu", "na", "ap"));
    }
    #[test]
    fn one_game() {
        let n = posts(br#"{"appnews":{"appid":1,"newsitems":[{"gid":"5","title":" Patch ","date":1000},{"title":""}]}}"#).unwrap();
        assert_eq!((n.clone(), players(br#"{"response":{"player_count":1234567,"result":1}}"#), posts(b"{}")), (vec![(1000, "Patch".into())], Some(1_234_567), None));
        let g = Game { id: 7, name: "G".into(), ..Default::default() };
        let p = Posts { players: Some(1_234_567), list: n };
        let v = steam_game(Some(&g), true, Some(Some(&p)), String::new(), 1000 + 3 * 86_400, true);
        assert_eq!((v["players"].as_str(), v["list"][0]["when"].as_str(), v["note"].as_str()), (Some("1\u{a0}234\u{a0}567"), Some("pred 3 dňami"), Some("")));
        assert_eq!((many(999, false), many(1000, false)), ("999".into(), "1,000".into()));
        assert!(steam_game(None, false, None, String::new(), 0, false)["some"] == false && steam_game(Some(&g), false, None, String::new(), 0, false)["list"][0].is_null());
        assert_eq!((shard("SK"), shard("DE"), shard("US")), ("eun1", "euw1", "na1"));
    }
    #[test]
    fn words_of_a_song() {
        let l = [(2.0, "one".to_string()), (4.0, String::new()), (6.5, "three".into())];
        let v = |at| lyrics(true, Some(Some(&l)), at, false);
        assert_eq!((v(0.0)["now"].as_str(), v(0.0)["next"].as_str(), v(0.0)["before"].as_str()), (Some("♪"), Some("one"), Some("")));
        assert_eq!((v(3.0)["now"].as_str(), v(5.0)["now"].as_str(), v(9.0)["now"].as_str(), v(9.0)["next"].as_str()), (Some("one"), Some("♪"), Some("three"), Some("")));
        assert_eq!((v(3.0)["list"].as_array().unwrap().len(), v(3.0)["list"][2]["now"].as_bool()), (7, Some(true)));
        assert_eq!((next_line(&l, 5.0), next_line(&l, 7.0)), (Some(1.5), None));
        assert!(lyrics(false, None, 0.0, true)["some"] == false && lyrics(true, Some(None), 0.0, true)["some"] == false);
    }
    #[test]
    fn a_song() {
        let s = |at, long| music(Some(Song { title: "T", artist: "A", playing: true, at, long }), String::new(), true);
        assert_eq!((s(65.4, 200.0)["at"].as_str(), s(65.4, 200.0)["left"].as_str(), s(900.0, 200.0)["share"].as_f64()), (Some("1:05"), Some("-2:15"), Some(1.0)));
        assert_eq!((s(5.0, 0.0)["timed"].as_bool(), music(None, String::new(), true)["some"].as_bool()), (Some(false), Some(false)));
    }
}
