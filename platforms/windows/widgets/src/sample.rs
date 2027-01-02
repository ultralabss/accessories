//! What the gallery shows where nothing real is known yet, and what pictures for review are made of.
use crate::data::{day_of, weekday};
use serde_json::{json, Value};

/// The month around a day, as the calendar shows it. `busy`: days with something booked.
/// `first` is the weekday the week begins with, Monday is 0.
pub fn month(today: i64, busy: &dyn Fn(i64) -> bool, first: usize, sk: bool) -> (Value, Value) {
    let (y, m, _) = crate::data::civil(today);
    let start = day_of(y, m, 1);
    let from = start - (weekday(start) + 7 - first) as i64 % 7;
    let next = if m == 12 { day_of(y + 1, 1, 1) } else { day_of(y, m + 1, 1) };
    let weeks: Vec<_> = (0..(next - from + 6) / 7)
        .map(|w| {
            let days: Vec<_> = (0..7)
                .map(|d| {
                    let day = from + w * 7 + d;
                    let (_, mm, n) = crate::data::civil(day);
                    let tone = if day == today { "#ffffff" } else if weekday(day) >= 5 { "secondary" } else { "primary" };
                    // Days of the other months are left out.
                    if mm != m { json!({"day": "", "today": false, "tone": tone, "busy": false}) } else { json!({"day": n, "today": day == today, "tone": tone, "busy": busy(day)}) }
                })
                .collect();
            json!({"days": days})
        })
        .collect();
    // 1970-01-05 was a Monday.
    let names: Vec<_> = (0..7).map(|d| 4 + (first as i64 + d) % 7).map(|d| crate::data::date(d, "ddd", sk)).enumerate().map(|(d, n)| json!({"letter": n.chars().take(1).collect::<String>(), "name": n, "tone": if (first + d) % 7 >= 5 { "secondary" } else { "primary" }})).collect();
    (json!(weeks), json!(names))
}

pub fn data(sk: bool) -> Value {
    let t = |s: &str, e: &str| if sk { s.to_string() } else { e.to_string() };
    let today = day_of(2026, 12, 30);
    let wave = |a: f64, b: f64, k: f64| (0..60).map(|i| (a + b * (i as f64 * k).sin() * (i as f64 * 0.31).cos()).clamp(0.02, 1.0)).collect::<Vec<_>>();
    let (weeks, names) = month(today, &|d| [2, 9, 16, 18, 23, 24, 30, 31].contains(&crate::data::civil(d).2), if sk { 0 } else { 6 }, sk);
    let hour = |n: i64, i: &str, c: i64| json!({"name": if n == 0 { t("Teraz", "Now") } else { format!("{:02}", 10 + n) }, "icon": i, "temp": c});
    let day = |sk_: &str, e: &str, i: &str, a: f64, b: f64| json!({"name": t(sk_, e), "icon": i, "low": a, "high": b, "from": (a + 6.0) / 13.0, "to": (b + 6.0) / 13.0});
    let event = |s: &str, e: &str, w: String| json!({"title": t(s, e), "when": w});
    let gb = 1_073_741_824u64;
    json!({
        "clock": {"now": today * 86_400 + 23 * 3600 + 21 * 60 + 36, "hour": 23, "minute": 21, "second": 36},
        "weather": {"ready": true, "place": "Bratislava", "sky": "#343c4a", "rain": t("Sneženie v piatok, 3,2 mm", "Snow Friday, 3.2 mm"), "temp": 3, "icon": "cloud-sun", "text": t("Polooblačno", "Partly cloudy"), "high": 4, "low": -2,
            "hours": [hour(0, "cloud-sun", 3), hour(1, "cloud-sun", 4), hour(2, "cloud", 3), hour(3, "cloud-drizzle", 2), hour(4, "cloud-moon", 0), hour(5, "moon", -1), hour(6, "moon", -1)],
            "days": [day("Dnes", "Today", "cloud-sun", -2.0, 4.0), day("Št", "Thu", "sun", -4.0, 6.0), day("Pi", "Fri", "cloud-snow", -6.0, 1.0), day("So", "Sat", "cloud", -3.0, 3.0), day("Ne", "Sun", "cloud-rain", 1.0, 7.0)]},
        "calendar": {"weeks": weeks, "names": names, "note": "",
            "events": [event("Káva s Petrom", "Coffee with Peter", t("Dnes 13:00 – 14:00", "Today 13:00 – 14:00")), event("Zubár", "Dentist", t("Zajtra 9:30 – 10:00", "Tomorrow 9:30 – 10:00")), event("Silvester", "New Year's Eve", t("Zajtra celý deň", "Tomorrow, all day")), event("Porada tímu", "Team meeting", t("Pondelok 10:00 – 11:00", "Monday 10:00 – 11:00"))]},
        "system": {"cpu": 0.23, "gpu": 0.41, "ram": 0.58, "disk": 0.67, "cpu_temp": 52, "gpu_temp": 47, "ghz": 4.2, "ram_used": 18 * gb, "disk_free": 312 * gb, "down": 3_400_000, "up": 420_000, "peak": 1.0, "top": 5_242_880, "half": 2_621_440,
            "history": {"cpu": wave(0.3, 0.2, 0.7), "gpu": wave(0.42, 0.25, 0.43), "ram": wave(0.58, 0.03, 0.2), "down": wave(0.45, 0.4, 0.53), "up": wave(0.12, 0.1, 0.9)}},
        "disks": {"list": [{"letter": "C:", "name": "Windows (C:)", "used": 0.67, "free": 312 * gb}, {"letter": "D:", "name": t("Hry (D:)", "Games (D:)"), "used": 0.84, "free": 290 * gb}, {"letter": "E:", "name": t("Fotky (E:)", "Photos (E:)"), "used": 0.31, "free": 1380 * gb}]},
        "devices": {"some": true, "note": "", "list": [
            {"name": t("Počítač", "This PC"), "icon": "laptop", "level": 0.8, "tone": "green", "charging": true},
            {"name": t("Slúchadlá", "Headphones"), "icon": "headphones", "level": 0.55, "tone": "green", "charging": false},
            {"name": t("Myš", "Mouse"), "icon": "mouse", "level": 0.18, "tone": "red", "charging": false},
            {"name": t("Ovládač", "Controller"), "icon": "gamepad", "level": 0.92, "tone": "green", "charging": false}]},
        "screen": {"ready": true, "total": "5 h 42 min", "note": "", "hours": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.3, 0.75, 0.9, 0.6, 0.2, 0.0, 0.55, 0.85, 0.7, 0.35, 0.0, 0.2, 0.3, 0.0, 0.0, 0.0, 0.0],
            "apps": [{"name": t("Prehliadač", "Browser"), "icon": "sample:globe:#3b82f6", "time": "2 h 10 min", "short": "2 h", "share": 1.0}, {"name": t("Editor", "Editor"), "icon": "sample:code:#7c5cf0", "time": "1 h 35 min", "short": "1 h", "share": 0.73}, {"name": t("Správy", "Messages"), "icon": "sample:message-circle:#30c148", "time": "52 min", "short": "52 min", "share": 0.4}, {"name": t("Hudba", "Music"), "icon": "sample:music:#e85c97", "time": "38 min", "short": "38 min", "share": 0.29}]},
        "reminders": {"open": 3, "note": "", "list": [{"text": t("Zavolať mame", "Call mum")}, {"text": t("Kúpiť mlieko", "Buy milk")}, {"text": t("Poslať faktúru", "Send the invoice")}]},
        "discord": {"in": true, "name": t("Večerná partia", "Evening squad"), "time": "24 min", "mute": false, "deaf": false, "count": 4, "more3": "+1", "more4": "", "more6": "", "unread": 3, "people": [
            {"name": "Nina", "icon": "sample:user:#e85c97", "speaks": true, "state": ""}, {"name": "Tomáš", "icon": "sample:user:#3b82f6", "speaks": false, "state": "mic-off"},
            {"name": "Leo", "icon": "sample:user:#f0883e", "speaks": false, "state": ""}, {"name": "Ema", "icon": "sample:user:#30c148", "speaks": false, "state": "headphones-off"}]},
        "valorant": {"text": t("Servery bežia", "Servers are up"), "tone": "green", "list": [{"title": t("V stredu ráno bude údržba.", "Maintenance on Wednesday morning."), "icon": "clock", "tone": "blue"}], "installed": true, "today": "1 h 25 min"},
        "steam": {"note": "", "list": [
            {"id": "1", "name": t("Hviezdy", "Starfall"), "tall": "sample:moon:#5b4bd6", "wide": "sample:moon:#5b4bd6", "time": t("Práve hráš", "Playing now"), "hours": "86 h", "playing": true},
            {"id": "2", "name": t("Tichý les", "Quiet Forest"), "tall": "sample:trees:#1f8a5b", "wide": "sample:trees:#1f8a5b", "time": t("42 h, z toho 6 h za 2 týždne", "42 h, 6 h in 2 weeks"), "hours": "42 h", "playing": false},
            {"id": "3", "name": t("Preteky", "Racing"), "tall": "sample:car:#d6453d", "wide": "sample:car:#d6453d", "time": t("19 h celkovo", "19 h in total"), "hours": "19 h", "playing": false},
            {"id": "4", "name": t("Hrad", "The Castle"), "tall": "sample:castle:#b98524", "wide": "sample:castle:#b98524", "time": t("7,5 h celkovo", "7.5 h in total"), "hours": "7 h", "playing": false}]},
        "league": {"text": t("Servery bežia", "Servers are up"), "tone": "green", "list": [{"title": t("Vo štvrtok ráno bude údržba.", "Maintenance on Thursday morning."), "icon": "clock", "tone": "blue"}], "installed": true, "today": "48 min"},
        "steamgame": {"some": true, "id": "1", "name": t("Hviezdy", "Starfall"), "wide": "sample:moon:#5b4bd6", "playing": true, "players": t("48 210", "48,210"), "note": "", "list": [
            {"title": t("Zimná aktualizácia je tu", "The winter update is here"), "when": t("dnes", "today")}, {"title": t("Oprava 1.4.2", "Patch 1.4.2"), "when": t("pred 4 dňami", "4 days ago")}, {"title": t("Čo chystáme na rok 2027", "What we plan for 2027"), "when": t("pred 12 dňami", "12 days ago")}]},
        "games": {"week": "11 h 25 min", "today": "2 h 13 min", "note": "", "bars": [0.35, 0.0, 0.62, 0.2, 1.0, 0.8, 0.55], "days": (0..7).map(|d| json!({"name": crate::data::date(today - 6 + d, "ddd", sk), "tone": if d == 6 { "primary" } else { "secondary" }})).collect::<Vec<_>>(), "list": [
            {"name": "VALORANT", "icon": "sample:crosshair:#e8434f", "time": "6 h 40 min", "short": "6:40 h", "share": 1.0}, {"name": t("Hviezdy", "Starfall"), "icon": "sample:moon:#5b4bd6", "time": "3 h 5 min", "short": "3:05 h", "share": 0.46}, {"name": t("Preteky", "Racing"), "icon": "sample:car:#d6453d", "time": "1 h 40 min", "short": "1:40 h", "share": 0.25}]},
        "lyrics": crate::apps::lyrics(true, Some(Some(&[
            (0.0, t("Mesto pomaly zhasína", "The city slowly fades")), (4.0, t("a cesta patrí nám", "the road is ours alone")), (8.0, t("Svetlá bežia popri okne", "The lights run past the window")), (12.0, t("nikam sa neponáhľam", "I am in no rush at all")), (16.0, t("Nočná cesta, tichý tón", "Night drive, a quiet tone")), (20.0, t("ešte jeden kilometer", "just one more mile to go")), (24.0, t("a potom ďalší znova", "and then another one"))])), 13.0, sk),
        "music": {"some": true, "title": t("Nočná cesta", "Night Drive"), "artist": "Luna", "playing": true, "cover": "sample:music:#7c5cf0", "timed": true, "share": 0.38, "at": "1:24", "left": "-2:17"},
        "unread": {"ready": true, "some": true, "total": 9, "note": "", "list": [
            {"name": t("Správy", "Messages"), "key": "1", "icon": "sample:message-circle:#30c148", "count": "5"}, {"name": t("Pošta", "Mail"), "key": "2", "icon": "sample:inbox:#3b82f6", "count": "3"},
            {"name": "Discord", "key": "3", "icon": "sample:gamepad:#5865f2", "count": "1"}, {"name": t("Kalendár", "Calendar"), "key": "4", "icon": "sample:calendar:#e5493d", "count": ""}]},
        "battery": {"present": true, "level": 0.76, "charging": true, "tone": "green", "state": t("Nabíja sa", "Charging"), "left": t("Plná o 48 min", "Full in 48 min")}
    })
}
