//! Calendars in the iCalendar format (RFC 5545), as Google, Outlook and iCloud give them out:
//! only what is needed to know when something is on. Times are minutes of the local wall clock
//! counted from the first of January 1970.
use std::collections::{HashMap, HashSet};

pub const DAY: i64 = 1440;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Event {
    pub start: i64,
    /// Not part of it any more; the same as `start` for a moment.
    pub end: i64,
    pub whole: bool,
    pub title: String,
    pub place: String,
    /// Which calendar it is from.
    pub from: usize,
}
impl Event {
    /// Days it touches.
    pub fn days(&self) -> std::ops::RangeInclusive<i64> {
        let first = self.start.div_euclid(DAY);
        first..=(self.end - 1).div_euclid(DAY).max(first)
    }
}

/// Days since 1970 of a date, and back (Howard Hinnant's method).
pub fn day_of(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}
pub fn date_of(day: i64) -> (i64, i64, i64) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1)
}
/// 0 is Monday.
pub fn weekday(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}
pub fn month_length(y: i64, m: i64) -> i64 {
    day_of(if m == 12 { y + 1 } else { y }, m % 12 + 1, 1) - day_of(y, m, 1)
}

/// Which clock a time is told by.
#[derive(Clone, PartialEq, Debug)]
enum Clock {
    Local,
    Utc,
    Zone(String),
}
#[derive(Clone, PartialEq, Debug)]
struct Time {
    at: i64,
    clock: Clock,
    whole: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}
#[derive(Clone, PartialEq, Debug)]
struct Rule {
    freq: Freq,
    every: i64,
    count: Option<usize>,
    until: Option<Time>,
    /// Which one of the month (0 all, negative from its end) and the weekday.
    days: Vec<(i64, i64)>,
    month_days: Vec<i64>,
    months: Vec<i64>,
    places: Vec<i64>,
    /// First day of the week.
    first: i64,
}

#[derive(Clone, Debug)]
struct Raw {
    uid: String,
    start: Time,
    long: i64,
    title: String,
    place: String,
    rule: Option<Rule>,
    more: Vec<Time>,
    not: Vec<Time>,
    /// Stands in for this one of the series.
    instead: Option<Time>,
    gone: bool,
}

/// A change between summer and winter time.
#[derive(Clone, Debug)]
struct Shift {
    start: i64,
    rule: Option<Rule>,
    offset: i64,
}

#[derive(Clone, Default, Debug)]
pub struct Calendar {
    pub name: String,
    events: Vec<Raw>,
    zones: HashMap<String, Vec<Shift>>,
}

/// One line: its name, its parameters and the value.
fn split(line: &str) -> Option<(String, Vec<(String, String)>, &str)> {
    let mut quoted = false;
    let end = line.char_indices().find(|(_, c)| {
        quoted ^= *c == '"';
        *c == ':' && !quoted
    })?;
    let (head, value) = (&line[..end.0], &line[end.0 + 1..]);
    let mut parts = vec![String::new()];
    quoted = false;
    for c in head.chars() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => parts.push(String::new()),
            c => parts.last_mut()?.push(c),
        }
    }
    let name = parts.remove(0).to_uppercase();
    Some((name, parts.iter().filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_uppercase(), v.to_string())).collect(), value))
}
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        match c {
            '\\' => match it.next() {
                Some('n' | 'N') => out.push(' '),
                Some(c) => out.push(c),
                None => {}
            },
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out.trim().chars().take(200).collect()
}
fn time(s: &str, params: &[(String, String)]) -> Option<Time> {
    let s = s.trim();
    let n = |a: usize, b: usize| s.get(a..b).filter(|p| p.bytes().all(|b| b.is_ascii_digit()))?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(4, 6)?, n(6, 8)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = day_of(y, m, d) * DAY;
    if s.len() == 8 {
        return Some(Time { at: day, clock: Clock::Local, whole: true });
    }
    let zone = params.iter().find(|p| p.0 == "TZID").map(|p| p.1.clone());
    let clock = if s.ends_with(['Z', 'z']) { Clock::Utc } else { zone.map_or(Clock::Local, Clock::Zone) };
    Some(Time { at: day + n(9, 11)? * 60 + n(11, 13)?, clock, whole: false })
}
/// Minutes of a length such as `P1DT2H30M`.
fn length(s: &str) -> Option<i64> {
    let (minus, s) = (s.starts_with('-'), s.trim_start_matches(['+', '-']).strip_prefix('P')?);
    let (mut sum, mut n) = (0i64, 0i64);
    for c in s.chars() {
        match c {
            '0'..='9' => n = (n * 10 + c as i64 - 48).min(1_000_000),
            'T' => {}
            c => {
                sum += n * match c { 'W' => 7 * DAY, 'D' => DAY, 'H' => 60, 'M' => 1, 'S' => 0, _ => return None };
                n = 0;
            }
        }
    }
    Some(if minus { -sum } else { sum })
}
fn week_day(s: &str) -> Option<i64> {
    ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].iter().position(|d| s.eq_ignore_ascii_case(d)).map(|n| n as i64)
}
fn rule(s: &str) -> Option<Rule> {
    let get = |k: &str| s.split(';').filter_map(|p| p.split_once('=')).find(|p| p.0.trim().eq_ignore_ascii_case(k)).map(|p| p.1.trim());
    let list = |k: &str| get(k).map_or(vec![], |v| v.split(',').filter_map(|n| n.trim().parse::<i64>().ok()).collect::<Vec<i64>>());
    let freq = match get("FREQ")?.to_uppercase().as_str() {
        "DAILY" => Freq::Daily,
        "WEEKLY" => Freq::Weekly,
        "MONTHLY" => Freq::Monthly,
        "YEARLY" => Freq::Yearly,
        _ => return None,
    };
    let days = get("BYDAY").map_or(vec![], |v| v.split(',').filter_map(|d| {
        let d = d.trim();
        let at = d.len().checked_sub(2).filter(|n| d.is_char_boundary(*n))?;
        let (n, day) = d.split_at(at);
        Some((if n.is_empty() { 0 } else { n.parse().ok()? }, week_day(day)?))
    }).collect());
    Some(Rule { freq, every: get("INTERVAL").and_then(|v| v.parse().ok()).unwrap_or(1).clamp(1, 10_000), count: get("COUNT").and_then(|v| v.parse().ok()), until: get("UNTIL").and_then(|v| time(v, &[])), days, month_days: list("BYMONTHDAY"), months: list("BYMONTH"), places: list("BYSETPOS"), first: get("WKST").and_then(week_day).unwrap_or(0) })
}

impl Rule {
    /// Days of one period, a day, week, month or year; `n` counts them from the one of `first`.
    fn period(&self, first: i64, n: i64) -> Vec<i64> {
        let (y, m, d) = date_of(first);
        let step = n * self.every;
        let by_month = |day: i64| self.months.is_empty() || self.months.contains(&date_of(day).1);
        let by_date = |day: i64| {
            let (y, m, d) = date_of(day);
            self.month_days.is_empty() || self.month_days.iter().any(|x| *x == d || *x < 0 && month_length(y, m) + 1 + x == d)
        };
        // Weekdays inside a month or a year, the n-th of them where one is named.
        let within = |from: i64, len: i64| -> Vec<i64> {
            let mut v = vec![];
            for (n, w) in &self.days {
                let one = from + (w - weekday(from)).rem_euclid(7);
                let all: Vec<i64> = (one..from + len).step_by(7).collect();
                match *n {
                    0 => v.extend(all),
                    n if n > 0 => v.extend(all.get(n as usize - 1)),
                    n => v.extend(all.len().checked_sub(n.unsigned_abs() as usize).map(|i| all[i])),
                }
            }
            v
        };
        let month = |y: i64, m: i64| -> Vec<i64> {
            let (from, len) = (day_of(y, m, 1), month_length(y, m));
            if !self.days.is_empty() {
                within(from, len).into_iter().filter(|d| by_date(*d)).collect()
            } else if !self.month_days.is_empty() {
                (from..from + len).filter(|d| by_date(*d)).collect()
            } else if d <= len {
                vec![from + d - 1]
            } else {
                vec![]
            }
        };
        let mut v = match self.freq {
            Freq::Daily => [first + step].into_iter().filter(|x| by_month(*x) && by_date(*x) && (self.days.is_empty() || self.days.iter().any(|w| w.1 == weekday(*x)))).collect(),
            Freq::Weekly => {
                let week = first - (weekday(first) - self.first).rem_euclid(7) + step * 7;
                let days = if self.days.is_empty() { vec![(0, weekday(first))] } else { self.days.clone() };
                days.iter().map(|w| week + (w.1 - self.first).rem_euclid(7)).filter(|x| by_month(*x)).collect()
            }
            Freq::Monthly => {
                let at = y * 12 + m - 1 + step;
                let (y, m) = (at.div_euclid(12), at.rem_euclid(12) + 1);
                if self.months.is_empty() || self.months.contains(&m) { month(y, m) } else { vec![] }
            }
            Freq::Yearly => {
                let y = y + step;
                if self.months.is_empty() && !self.days.is_empty() && self.month_days.is_empty() {
                    within(day_of(y, 1, 1), day_of(y + 1, 1, 1) - day_of(y, 1, 1))
                } else if self.months.is_empty() {
                    month(y, m)
                } else {
                    self.months.iter().filter(|m| (1..=12).contains(*m)).flat_map(|m| month(y, *m)).collect()
                }
            }
        };
        v.sort_unstable();
        v.dedup();
        if !self.places.is_empty() {
            let len = v.len() as i64;
            v = v.iter().enumerate().filter(|(n, _)| self.places.iter().any(|p| *p == *n as i64 + 1 || *p == *n as i64 - len)).map(|x| *x.1).collect();
        }
        v
    }
    /// Starts of all of a series from its first one to `to`. `end` is what `until` means here.
    fn starts(&self, first: i64, from: i64, to: i64, end: Option<i64>) -> Vec<i64> {
        let (day, clock) = (first.div_euclid(DAY), first.rem_euclid(DAY));
        let length = match self.freq { Freq::Daily => 1, Freq::Weekly => 7, Freq::Monthly => 31, Freq::Yearly => 366 } * self.every;
        // Long ago nothing has to be counted, unless the series is counted.
        let mut n = if self.count.is_some() { 0 } else { ((from.div_euclid(DAY) - day) / length - 2).max(0) };
        let (mut v, mut seen, mut empty) = (vec![], 0, 0);
        loop {
            let days = self.period(day, n);
            n += 1;
            // Such as the 30th of February.
            empty = if days.is_empty() { empty + 1 } else { 0 };
            if empty > 2000 {
                return v;
            }
            // The next period may begin later than this one only seems to.
            if days.is_empty() && day + (n - 1) * self.every * match self.freq { Freq::Daily => 1, Freq::Weekly => 7, Freq::Monthly => 28, Freq::Yearly => 365 } > to.div_euclid(DAY) + 366 {
                return v;
            }
            for d in days {
                let at = d * DAY + clock;
                if at < first {
                    continue;
                }
                if at > to || end.is_some_and(|e| at > e) || self.count.is_some_and(|c| seen >= c) || v.len() > 20_000 {
                    return v;
                }
                seen += 1;
                if at >= from {
                    v.push(at);
                }
            }
        }
    }
}

impl Calendar {
    /// `None` if this is no calendar.
    pub fn parse(text: &str) -> Option<Calendar> {
        let text = text.trim_start_matches('\u{feff}').trim_start();
        if !text.get(..15)?.eq_ignore_ascii_case("BEGIN:VCALENDAR") {
            return None;
        }
        // A long line goes on in the next one after a space.
        let mut lines: Vec<String> = vec![];
        for l in text.split('\n') {
            let l = l.trim_end_matches('\r');
            match (l.strip_prefix([' ', '\t']), lines.last_mut()) {
                (Some(rest), Some(last)) => last.push_str(rest),
                _ => lines.push(l.into()),
            }
        }
        let mut cal = Calendar::default();
        let mut inside: Vec<String> = vec![];
        let mut props: Vec<(String, Vec<(String, String)>, String)> = vec![];
        let (mut zone, mut shifts) = (String::new(), vec![]);
        for l in &lines {
            let Some((name, params, value)) = split(l) else { continue };
            let what = value.trim().to_uppercase();
            match name.as_str() {
                "BEGIN" => {
                    if matches!(what.as_str(), "VEVENT" | "STANDARD" | "DAYLIGHT") {
                        props.clear();
                    }
                    inside.push(what);
                }
                "END" => {
                    inside.pop();
                    match what.as_str() {
                        "VEVENT" => cal.events.extend(event(&std::mem::take(&mut props))),
                        "STANDARD" | "DAYLIGHT" => shifts.extend(shift(&std::mem::take(&mut props))),
                        "VTIMEZONE" => _ = cal.zones.insert(std::mem::take(&mut zone), std::mem::take(&mut shifts)),
                        _ => {}
                    }
                }
                _ => match inside.last().map(String::as_str) {
                    Some("VCALENDAR") if name == "X-WR-CALNAME" || name == "NAME" && cal.name.is_empty() => cal.name = plain(value),
                    Some("VTIMEZONE") if name == "TZID" => zone = value.trim().into(),
                    Some("VEVENT" | "STANDARD" | "DAYLIGHT") => props.push((name, params, value.into())),
                    _ => {}
                },
            }
        }
        Some(cal)
    }

    /// Minutes that zone is ahead of UTC when its clock shows `at`.
    fn offset(&self, zone: &str, at: i64) -> Option<i64> {
        let all = self.zones.get(zone)?;
        let last = |s: &Shift| match &s.rule {
            _ if s.start > at => None,
            None => Some(s.start),
            // Until is told in UTC; a day more or less does not matter for changes half a year apart.
            Some(r) => r.starts(s.start, at - 400 * DAY, at, r.until.as_ref().map(|u| u.at + DAY)).last().copied(),
        };
        let now = all.iter().filter_map(|s| Some((last(s)?, s.offset))).max_by_key(|s| s.0);
        now.map(|s| s.1).or_else(|| all.iter().min_by_key(|s| s.start).map(|s| s.offset))
    }
    /// The same moment on our own clock. `local` turns UTC into it.
    fn local(&self, at: i64, clock: &Clock, local: &impl Fn(i64) -> i64) -> i64 {
        match clock {
            Clock::Local => at,
            Clock::Utc => local(at),
            Clock::Zone(z) => self.offset(z, at).map_or(at, |o| local(at - o)),
        }
    }

    /// Everything that touches the time between `from` and `to`, sorted.
    pub fn between(&self, from: i64, to: i64, local: impl Fn(i64) -> i64) -> Vec<Event> {
        let mut v = vec![];
        let moved: HashSet<(&str, i64)> = self.events.iter().filter_map(|e| Some((e.uid.as_str(), self.local(e.instead.as_ref()?.at, &e.instead.as_ref()?.clock, &local)))).collect();
        for e in &self.events {
            if e.gone {
                continue;
            }
            let ours = |t: &Time| self.local(t.at, &t.clock, &local);
            let mut starts = match (&e.rule, &e.instead) {
                (Some(r), None) => {
                    // The series keeps the time of its own clock; the end may be told in UTC.
                    let end = r.until.as_ref().map(|u| match (&u.clock, &e.start.clock) {
                        _ if u.whole => u.at + DAY - 1,
                        (Clock::Utc, Clock::Zone(z)) => u.at + self.offset(z, u.at).unwrap_or(0),
                        (Clock::Utc, Clock::Local) => local(u.at),
                        _ => u.at,
                    });
                    r.starts(e.start.at, from - e.long - 2 * DAY, to + 2 * DAY, end)
                }
                _ => vec![e.start.at],
            };
            // The first one counts even where the rule leaves it out.
            if e.rule.is_some() && e.start.at >= from - e.long - 2 * DAY && !starts.contains(&e.start.at) {
                starts.push(e.start.at);
            }
            let not: HashSet<i64> = e.not.iter().map(ours).collect();
            let mut all: Vec<i64> = starts.into_iter().map(|s| self.local(s, &e.start.clock, &local)).chain(e.more.iter().map(ours)).collect();
            all.sort_unstable();
            all.dedup();
            for s in all {
                if s > to || s + e.long < from || not.contains(&s) || e.instead.is_none() && moved.contains(&(e.uid.as_str(), s)) {
                    continue;
                }
                v.push(Event { start: s, end: s + e.long, whole: e.start.whole, title: e.title.clone(), place: e.place.clone(), from: 0 });
            }
        }
        v.sort_by(|a, b| (a.start, !a.whole, &a.title).cmp(&(b.start, !b.whole, &b.title)));
        v
    }
}

type Props = [(String, Vec<(String, String)>, String)];
fn event(p: &Props) -> Option<Raw> {
    let one = |k: &str| p.iter().find(|x| x.0 == k);
    let at = |k: &str| one(k).and_then(|x| time(&x.2, &x.1));
    let many = |k: &str| p.iter().filter(|x| x.0 == k).flat_map(|x| x.2.split(',').filter_map(|v| time(v.split('/').next()?, &x.1))).collect::<Vec<_>>();
    let text = |k: &str| one(k).map_or(String::new(), |x| plain(&x.2));
    let start = at("DTSTART")?;
    let long = match (at("DTEND"), one("DURATION").and_then(|x| length(x.2.trim()))) {
        // Flights end in another zone than they begin, so both would have to be known first.
        (Some(e), _) if e.clock == start.clock => e.at - start.at,
        (Some(e), _) => (e.at - start.at).max(0).min(DAY),
        (_, Some(l)) => l,
        _ if start.whole => DAY,
        _ => 0,
    };
    Some(Raw { uid: text("UID"), long: long.max(if start.whole { DAY } else { 0 }), title: text("SUMMARY"), place: text("LOCATION"), rule: one("RRULE").and_then(|x| rule(&x.2)), more: many("RDATE"), not: many("EXDATE"), instead: at("RECURRENCE-ID"), gone: text("STATUS").eq_ignore_ascii_case("CANCELLED"), start })
}
fn shift(p: &Props) -> Option<Shift> {
    let one = |k: &str| p.iter().find(|x| x.0 == k).map(|x| x.2.trim());
    let o = one("TZOFFSETTO")?;
    let n = |a: usize, b: usize| o.get(a..b)?.parse::<i64>().ok();
    let offset = (n(1, 3)? * 60 + n(3, 5)?) * if o.starts_with('-') { -1 } else { 1 };
    Some(Shift { start: time(one("DTSTART")?, &[])?.at, rule: one("RRULE").and_then(rule), offset })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Like Bratislava in winter.
    fn hour_ahead(t: i64) -> i64 {
        t + 60
    }
    fn at(y: i64, m: i64, d: i64, h: i64, min: i64) -> i64 {
        day_of(y, m, d) * DAY + h * 60 + min
    }
    const ZONE: &str = "BEGIN:VTIMEZONE\r\nTZID:America/New_York\r\nBEGIN:DAYLIGHT\r\nTZOFFSETFROM:-0500\r\nTZOFFSETTO:-0400\r\nDTSTART:19700308T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU\r\nEND:DAYLIGHT\r\nBEGIN:STANDARD\r\nTZOFFSETFROM:-0400\r\nTZOFFSETTO:-0500\r\nDTSTART:19701101T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n";
    fn cal(body: &str) -> Calendar {
        Calendar::parse(&format!("BEGIN:VCALENDAR\r\nX-WR-CALNAME:Práca\r\n{ZONE}{body}END:VCALENDAR\r\n")).unwrap()
    }
    fn series(start: &str, rule: &str, more: &str) -> Vec<i64> {
        let c = cal(&format!("BEGIN:VEVENT\r\nUID:a\r\nDTSTART{start}\r\nRRULE:{rule}\r\n{more}SUMMARY:x\r\nEND:VEVENT\r\n"));
        c.between(at(2026, 1, 1, 0, 0), at(2028, 12, 31, 0, 0), hour_ahead).iter().map(|e| e.start).collect()
    }

    #[test]
    fn dates() {
        assert_eq!((day_of(1970, 1, 1), weekday(0), weekday(day_of(2026, 12, 29))), (0, 3, 1));
        for d in (-200_000..200_000).step_by(37) {
            let (y, m, x) = date_of(d);
            assert_eq!(day_of(y, m, x), d);
        }
        assert_eq!((month_length(2028, 2), month_length(2026, 12)), (29, 31));
    }

    #[test]
    fn single_events() {
        let c = cal("BEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261229\r\nDTEND;VALUE=DATE:20261231\r\nSUMMARY:Hory\\, chata\r\n  a sneh\r\nBEGIN:VALARM\r\nSUMMARY:nie\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:20261229T090000Z\r\nDURATION:PT1H30M\r\nLOCATION:Doma\r\nSUMMARY:Hovor\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:20261229T200000\r\nSTATUS:CANCELLED\r\nEND:VEVENT\r\n");
        let v = c.between(at(2026, 12, 1, 0, 0), at(2027, 1, 1, 0, 0), hour_ahead);
        assert_eq!((c.name.as_str(), v.len()), ("Práca", 2));
        assert_eq!((v[0].title.as_str(), v[0].whole, v[0].days()), ("Hory, chata a sneh", true, day_of(2026, 12, 29)..=day_of(2026, 12, 30)));
        assert_eq!((v[1].start, v[1].end, v[1].place.as_str()), (at(2026, 12, 29, 10, 0), at(2026, 12, 29, 11, 30), "Doma"));
        assert!(Calendar::parse("<html>").is_none() && Calendar::parse("").is_none());
    }

    #[test]
    fn zones_follow_summer_time() {
        // New York in winter and in summer; we stay an hour ahead of UTC here.
        let v = series(";TZID=America/New_York:20260115T090000", "FREQ=MONTHLY;INTERVAL=6;COUNT=2", "");
        assert_eq!(v, [at(2026, 1, 15, 15, 0), at(2026, 7, 15, 14, 0)]);
        // A zone nobody explained is taken for ours.
        assert_eq!(series(";TZID=Mars:20260115T090000", "FREQ=DAILY;COUNT=1", ""), [at(2026, 1, 15, 9, 0)]);
    }

    #[test]
    fn rules() {
        assert_eq!(series(":20261228T080000", "FREQ=WEEKLY;BYDAY=MO,WE;UNTIL=20270106T070000Z", ""), [at(2026, 12, 28, 8, 0), at(2026, 12, 30, 8, 0), at(2027, 1, 4, 8, 0), at(2027, 1, 6, 8, 0)]);
        assert_eq!(series(";VALUE=DATE:20260130", "FREQ=MONTHLY;BYDAY=-1FR;COUNT=3", ""), [at(2026, 1, 30, 0, 0), at(2026, 2, 27, 0, 0), at(2026, 3, 27, 0, 0)]);
        assert_eq!(series(";VALUE=DATE:20240229", "FREQ=YEARLY", ""), [at(2028, 2, 29, 0, 0)]);
        assert_eq!(series(";VALUE=DATE:20260131", "FREQ=MONTHLY;COUNT=3", ""), [at(2026, 1, 31, 0, 0), at(2026, 3, 31, 0, 0), at(2026, 5, 31, 0, 0)]);
        assert_eq!(series(";VALUE=DATE:20260101", "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1;COUNT=2", "").len(), 3);
        // Began long ago, every other week.
        let v = series(":19990104T100000", "FREQ=WEEKLY;INTERVAL=2", "");
        assert!(v.len() > 70 && v.windows(2).all(|w| w[1] - w[0] == 14 * DAY) && (v[0] - at(1999, 1, 4, 10, 0)) % (14 * DAY) == 0);
        assert_eq!(series(":20260105T100000", "FREQ=DAILY;COUNT=3", "EXDATE:20260106T100000\r\n"), [at(2026, 1, 5, 10, 0), at(2026, 1, 7, 10, 0)]);
        // Never happens, and must not take forever.
        assert_eq!(series(";VALUE=DATE:20260101", "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30", "").len(), 1);
    }

    #[test]
    fn one_of_a_series_moved() {
        let c = cal("BEGIN:VEVENT\r\nUID:a\r\nDTSTART:20260105T100000\r\nDTEND:20260105T110000\r\nRRULE:FREQ=DAILY;COUNT=3\r\nSUMMARY:x\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:a\r\nRECURRENCE-ID:20260106T100000\r\nDTSTART:20260106T150000\r\nSUMMARY:y\r\nEND:VEVENT\r\n");
        let v: Vec<_> = c.between(at(2026, 1, 1, 0, 0), at(2026, 2, 1, 0, 0), hour_ahead).into_iter().map(|e| (e.start, e.title)).collect();
        assert_eq!(v, [(at(2026, 1, 5, 10, 0), "x".into()), (at(2026, 1, 6, 15, 0), "y".into()), (at(2026, 1, 7, 10, 0), "x".into())]);
    }
}
