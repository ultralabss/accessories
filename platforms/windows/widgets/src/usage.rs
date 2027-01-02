//! How long which program was in front today. Only the present day is kept, on this computer; of games
//! two weeks, while there is a widget for that. No Windows calls.
use serde_json::{json, Value};

#[derive(Clone, PartialEq, Debug)]
pub struct App {
    /// Path of the program, or `app:` and the id of one from the Store.
    pub key: String,
    pub name: String,
    pub secs: f32,
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Day {
    pub day: i64,
    pub hours: [f32; 24],
    pub apps: Vec<App>,
}
/// Something was in front for less than a minute: not worth a line.
const LEAST: f32 = 30.0;

impl Day {
    pub fn add(&mut self, day: i64, hour: usize, secs: f32, app: Option<(&str, &str)>) {
        if day != self.day {
            *self = Day { day, ..Default::default() };
        }
        let h = &mut self.hours[hour.min(23)];
        *h = (*h + secs).min(3600.0);
        if let Some((key, name)) = app {
            match self.apps.iter_mut().find(|a| a.key == key) {
                Some(a) => a.secs += secs,
                None => self.apps.push(App { key: key.into(), name: name.into(), secs }),
            }
        }
    }
    pub fn parse(s: &str) -> Option<Day> {
        let v: Value = serde_json::from_str(s).ok()?;
        let mut d = Day { day: v["day"].as_i64()?, ..Default::default() };
        for (h, v) in d.hours.iter_mut().zip(v["hours"].as_array()?) {
            *h = (v.as_f64()? as f32).clamp(0.0, 3600.0);
        }
        d.apps = v["apps"].as_array()?.iter().filter_map(|a| Some(App { key: a["key"].as_str()?.into(), name: a["name"].as_str()?.into(), secs: a["secs"].as_f64()? as f32 })).collect();
        Some(d)
    }
    pub fn write(&self) -> String {
        let apps: Vec<_> = self.apps.iter().map(|a| json!({"key": a.key, "name": a.name, "secs": a.secs.round()})).collect();
        json!({"day": self.day, "hours": self.hours.map(|h| h.round()), "apps": apps}).to_string()
    }
    /// The ones used most, longest first.
    pub fn top(&self, n: usize) -> Vec<&App> {
        let mut l: Vec<_> = self.apps.iter().filter(|a| a.secs >= LEAST).collect();
        l.sort_by(|a, b| b.secs.total_cmp(&a.secs));
        l.truncate(n);
        l
    }
    /// How long one program was in front, in words.
    pub fn of(&self, today: i64, key: &str) -> String {
        span(self.apps.iter().filter(|a| a.key == key && self.day == today).map(|a| a.secs).sum())
    }
    /// `icon` gives the key of a picture that is there, or nothing.
    pub fn read(&self, today: i64, icon: impl Fn(&str) -> String) -> Value {
        let none = Day::default();
        let d = if self.day == today { self } else { &none };
        let top = d.top(4);
        let most = top.first().map_or(1.0, |a| a.secs);
        let apps: Vec<_> = top.iter().map(|a| json!({"name": a.name, "icon": icon(&a.key), "time": span(a.secs), "short": short(a.secs), "share": a.secs / most})).collect();
        let hours: Vec<_> = d.hours.iter().map(|h| (h / 3600.0 * 60.0).round() as f64 / 60.0).collect();
        json!({"total": span(d.hours.iter().sum()), "hours": hours, "apps": apps})
    }
}
/// Whether a program is a game: where it lies tells, and the ones of Riot have names of their own.
pub fn game(key: &str) -> bool {
    let k = key.to_lowercase();
    let places = [r"\steamapps\common\", r"\epic games\", r"\xboxgames\", r"\gog galaxy\games\", r"\gog games\", r"\ubisoft game launcher\games\", r"\ea games\"];
    // A wallpaper and the shops themselves are none.
    let not = [r"\wallpaper_engine\", r"\epic games\launcher\"];
    k.starts_with("riot:") || places.iter().any(|p| k.contains(p)) && !not.iter().any(|p| k.contains(p))
}
/// Games by days.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Games(Vec<(i64, Vec<App>)>);
impl Games {
    pub fn add(&mut self, day: i64, secs: f32, key: &str, name: &str) {
        if self.0.last().is_none_or(|d| d.0 != day) {
            self.0.retain(|d| d.0 > day - 14 && d.0 < day);
            self.0.push((day, vec![]));
        }
        let Some((_, l)) = self.0.last_mut() else { return };
        match l.iter_mut().find(|a| a.key == key) {
            Some(a) => a.secs += secs,
            None => l.push(App { key: key.into(), name: name.into(), secs }),
        }
    }
    pub fn parse(s: &str) -> Option<Games> {
        let v: Value = serde_json::from_str(s).ok()?;
        let app = |a: &Value| Some(App { key: a["key"].as_str()?.into(), name: a["name"].as_str()?.into(), secs: a["secs"].as_f64()? as f32 });
        let mut l: Vec<(i64, Vec<App>)> = v["days"].as_array()?.iter().filter_map(|d| Some((d["day"].as_i64()?, d["games"].as_array()?.iter().filter_map(app).collect()))).collect();
        l.sort_by_key(|d| d.0);
        Some(Games(l))
    }
    pub fn write(&self) -> String {
        let days: Vec<_> = self.0.iter().map(|(d, l)| json!({"day": d, "games": l.iter().map(|a| json!({"key": a.key, "name": a.name, "secs": a.secs.round()})).collect::<Vec<_>>()})).collect();
        json!({"days": days}).to_string()
    }
    /// Of the seven days that end today, longest first.
    pub fn top(&self, today: i64) -> Vec<App> {
        let mut out: Vec<App> = vec![];
        for a in self.0.iter().filter(|d| (today - 6..=today).contains(&d.0)).flat_map(|d| &d.1) {
            match out.iter_mut().find(|o| o.key == a.key) {
                Some(o) => o.secs += a.secs,
                None => out.push(a.clone()),
            }
        }
        out.retain(|a| a.secs >= LEAST);
        out.sort_by(|a, b| b.secs.total_cmp(&a.secs));
        out
    }
    pub fn read(&self, today: i64, icon: impl Fn(&str) -> String, sk: bool) -> Value {
        let of = |day: i64| -> f32 { self.0.iter().filter(|d| d.0 == day).flat_map(|d| &d.1).map(|a| a.secs).sum() };
        let week: Vec<f32> = (today - 6..=today).map(of).collect();
        let most = week.iter().copied().fold(3600.0, f32::max);
        let days: Vec<_> = (today - 6..=today).map(|d| json!({"name": crate::data::date(d, "ddd", sk), "tone": if d == today { "primary" } else { "secondary" }})).collect();
        let top = self.top(today);
        let first = top.first().map_or(1.0, |a| a.secs);
        let list: Vec<_> = top.iter().take(4).map(|a| json!({"name": a.name, "icon": icon(&a.key), "time": span(a.secs), "short": short(a.secs), "share": a.secs / first})).collect();
        let note = if !list.is_empty() { "" } else if sk { "Odohraný čas sa začne počítať, keď spustíš hru." } else { "Your time is counted from the next game you start." };
        json!({"week": span(week.iter().sum()), "today": span(week[6]), "bars": week.iter().map(|s| s / most).collect::<Vec<_>>(), "days": days, "list": list, "note": note})
    }
}
fn minutes(secs: f32) -> u32 {
    (secs / 60.0).round() as u32
}
fn span(secs: f32) -> String {
    match minutes(secs) {
        m if m >= 60 => format!("{} h {} min", m / 60, m % 60),
        m => format!("{m} min"),
    }
}
/// For a narrow place.
fn short(secs: f32) -> String {
    match minutes(secs) {
        m if m >= 60 => format!("{}:{:02} h", m / 60, m % 60),
        m => format!("{m} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_week_of_games() {
        let mut g = Games::default();
        for d in 1..=30 {
            g.add(d, 1800.0, "riot:valorant", "V");
        }
        g.add(30, 5400.0, r"D:\SteamLibrary\steamapps\common\X\x.exe", "X");
        assert_eq!((g.0.len(), Games::parse(&g.write())), (14, Some(g.clone())));
        let v = g.read(30, |k| k.into(), true);
        assert_eq!((v["week"].as_str(), v["today"].as_str(), v["list"][0]["name"].as_str(), v["bars"][6].as_f64()), (Some("5 h 0 min"), Some("2 h 0 min"), Some("V"), Some(1.0)));
        // Days without a game are there all the same.
        let v = g.read(33, |k| k.into(), false);
        assert_eq!((v["today"].as_str(), v["bars"].as_array().map(|b| b.len())), (Some("0 min"), Some(7)));
        assert!(!Games::default().read(5, |_| String::new(), true)["note"].as_str().unwrap().is_empty());
        assert!(game("riot:valorant") && game(r"D:\SteamLibrary\steamapps\common\X\x.exe") && game(r"C:\Program Files\Epic Games\Y\y.exe"));
        assert!(!game(r"C:\Steam\steamapps\common\wallpaper_engine\ui32.exe") && !game(r"C:\Steam\steam.exe") && !game(r"C:\Program Files (x86)\Epic Games\Launcher\a.exe"));
    }
    #[test]
    fn a_day() {
        let mut d = Day::default();
        (0..720).for_each(|_| d.add(5, 9, 5.0, Some((r"C:\a.exe", "A"))));
        (0..60).for_each(|_| d.add(5, 10, 5.0, Some((r"C:\b.exe", "B"))));
        d.add(5, 10, 5.0, Some(("c", "C")));
        d.add(5, 11, 60.0, None);
        assert_eq!(Day::parse(&d.write()), Some(d.clone()));
        let v = d.read(5, |k| k.to_uppercase());
        assert_eq!((v["total"].as_str(), v["hours"][9].as_f64(), v["apps"].as_array().map(|a| a.len())), (Some("1 h 6 min"), Some(1.0), Some(2)));
        assert_eq!((v["apps"][0]["short"].as_str(), v["apps"][1]["time"].as_str(), v["apps"][1]["icon"].as_str()), (Some("1:00 h"), Some("5 min"), Some(r"C:\B.EXE")));
        assert_eq!(d.read(6, |_| String::new())["total"], "0 min");
        assert_eq!((d.of(5, r"C:\b.exe"), d.of(6, r"C:\b.exe")), ("5 min".into(), "0 min".into()));
        d.add(6, 0, 5.0, None);
        assert!(d.apps.is_empty() && d.hours[9] == 0.0);
        assert!(Day::parse("{}").is_none());
    }
}
