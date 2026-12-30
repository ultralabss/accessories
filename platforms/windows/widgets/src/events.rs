//! What is booked, in the words of the calendar widgets. No Windows calls.
use crate::{
    data::{capital, date},
    ics::{Event, DAY},
};
use serde_json::{json, Value};

const MOST: usize = 12;

/// When it is, seen from the minute `now`.
fn when(e: &Event, now: i64, sk: bool) -> String {
    let (day, today) = (e.start.div_euclid(DAY), now.div_euclid(DAY));
    let name = match day - today {
        ..0 => if sk { "Prebieha" } else { "Now" }.into(),
        0 => if sk { "Dnes" } else { "Today" }.into(),
        1 => if sk { "Zajtra" } else { "Tomorrow" }.into(),
        2..=6 => date(day, "dddd", sk),
        _ => date(day, if sk { "d. MMMM" } else { "d MMMM" }, sk),
    };
    let clock = |t: i64| format!("{}:{:02}", t.rem_euclid(DAY) / 60, t.rem_euclid(60));
    if e.whole {
        return if day < today { name } else if sk { format!("{name} celý deň") } else { format!("{name}, all day") };
    }
    let last = (e.end - 1).max(e.start).div_euclid(DAY);
    match () {
        _ if day < today => if last > today { name } else if sk { format!("{name} do {}", clock(e.end)) } else { format!("{name}, until {}", clock(e.end)) },
        _ if e.end <= e.start || last != day => format!("{name} {}", clock(e.start)),
        _ => format!("{name} {} \u{2013} {}", clock(e.start), clock(e.end)),
    }
}

/// `all` are the events around `now` (local minutes since 1970), in any order; `known` is whether
/// any calendar has been added at all.
pub fn read(mut all: Vec<Event>, now: i64, known: bool, first: usize, sk: bool) -> Value {
    all.sort_by_key(|e| (e.start, !e.whole));
    // The same event often lies in two calendars.
    all.dedup_by(|a, b| (a.start, a.end, &a.title) == (b.start, b.end, &b.title));
    let (weeks, names) = crate::sample::month(now.div_euclid(DAY), &|d| all.iter().any(|e| e.days().contains(&d)), first, sk);
    let title = |e: &Event| if e.title.trim().is_empty() { if sk { "Bez názvu" } else { "Untitled" }.to_string() } else { capital(e.title.trim()) };
    let next: Vec<_> = all.iter().filter(|e| e.end.max(e.start + 1) > now).take(MOST).map(|e| json!({"title": title(e), "when": when(e, now, sk)})).collect();
    let note = match (next.is_empty(), known, sk) {
        (false, ..) => "",
        (_, true, true) => "Najbližšie týždne nemáš nič naplánované.",
        (_, true, false) => "Nothing planned for the next weeks.",
        (_, false, true) => "Pridaj si kalendár v paneli po kliknutí na dátum v lište.",
        (_, false, false) => "Add a calendar in the panel behind the date in the bar.",
    };
    json!({"weeks": weeks, "names": names, "events": next, "note": note})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::day_of;

    #[test]
    fn words() {
        let today = day_of(2026, 12, 30) * DAY;
        let e = |start: i64, end: i64, whole: bool, t: &str| Event { start: today + start, end: today + end, whole, title: t.into(), ..Default::default() };
        let list = vec![
            e(15 * 60, 16 * 60 + 30, false, "porada"),
            e(15 * 60, 16 * 60 + 30, false, "porada"),
            e(DAY, 2 * DAY, true, "Silvester"),
            e(8 * 60, 9 * 60, false, "preč"),
            e(-60, 11 * 60, false, "nočná"),
            e(2 * DAY + 60, 2 * DAY + 60, false, ""),
            e(9 * DAY + 600, 9 * DAY + 660, false, "o týždeň"),
        ];
        let v = read(list, today + 600, true, 0, true);
        let l: Vec<_> = v["events"].as_array().unwrap().iter().map(|e| format!("{}: {}", e["title"].as_str().unwrap(), e["when"].as_str().unwrap())).collect();
        assert_eq!(l, ["Nočná: Prebieha do 11:00", "Porada: Dnes 15:00 \u{2013} 16:30", "Silvester: Zajtra celý deň", "Bez názvu: Piatok 1:00", "O týždeň: 8. januára 10:00 \u{2013} 11:00"]);
        assert_eq!(v["note"], "");
        let busy = |w: usize, d: usize| v["weeks"][w]["days"][d]["busy"] == true;
        // The 31st is a Thursday in the last week.
        assert!(busy(4, 3) && busy(4, 2) && !busy(3, 0));
        assert!(read(vec![], today, false, 6, false)["note"].as_str().unwrap().starts_with("Add"));
    }
}
