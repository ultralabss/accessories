//! What a mode is, when it turns on by itself and which one is on. Without Windows, so that all of it can be tested.
use serde::{Deserialize, Serialize};

/// A program as the app lock knows it; `source` is where its icon is and what starts it.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct App {
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub source: String,
}
impl App {
    /// The name under which Windows keeps its notifications.
    pub fn aumid(&self) -> Option<&str> {
        self.source.strip_prefix("shell:AppsFolder\\")
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Notify {
    /// Nothing comes through.
    #[default]
    None,
    /// Only `Mode::only`.
    Only,
    /// All but `Mode::except`.
    Except,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Time {
    pub on: bool,
    pub from: String,
    pub to: String,
    /// Monday first; over midnight the day on which it begins counts.
    pub days: [bool; 7],
}
impl Default for Time {
    fn default() -> Time {
        Time { on: false, from: "09:00".into(), to: "17:00".into(), days: [true, true, true, true, true, false, false] }
    }
}
fn minutes(s: &str) -> Option<u32> {
    let (h, m) = s.split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}
impl Time {
    /// `day` is 0 on Monday, `minute` counts from midnight.
    pub fn now(&self, day: usize, minute: u32) -> bool {
        let (true, Some(from), Some(to)) = (self.on, minutes(&self.from), minutes(&self.to)) else { return false };
        let (today, before) = (self.days[day % 7], self.days[(day + 6) % 7]);
        if from < to { today && (from..to).contains(&minute) } else { today && minute >= from || before && minute < to }
    }
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mode {
    pub id: String,
    /// Empty for ours, which are named in the language of the program.
    pub name: String,
    pub icon: String,
    pub notify: Notify,
    pub only: Vec<App>,
    pub except: Vec<App>,
    /// The island makes no sounds, except for alarms and timers.
    pub silent: bool,
    /// The dock shows no badges.
    pub badges_off: bool,
    pub awake: bool,
    pub dark: bool,
    /// Minimized and silent until the user opens them.
    pub away: Vec<App>,
    /// Started together with the mode.
    pub open: Vec<App>,
    pub time: Time,
    /// On while a window of one of them is open.
    pub with: Vec<App>,
    pub game: bool,
    pub share: bool,
}

/// Id, Slovak and English name.
const NAMES: [(&str, &str, &str); 7] = [
    ("dnd", "Nerušiť", "Do Not Disturb"),
    ("focus", "Sústredenie", "Focus"),
    ("work", "Práca", "Work"),
    ("personal", "Čas pre seba", "Personal"),
    ("game", "Hranie", "Gaming"),
    ("sleep", "Spánok", "Sleep"),
    ("show", "Prezentácia", "Presenting"),
];
/// Signs in `../../../ui/modes.json`, with the colour the island lights up in.
pub const ICONS: [(&str, &str); 12] = [
    ("moon", "#7d7aff"), ("target", "#bf5af2"), ("briefcase", "#40c8e0"), ("person", "#ff6482"), ("gamepad", "#30d158"), ("bed", "#64d2ff"),
    ("screen", "#ff9f0a"), ("book", "#ffb340"), ("car", "#409cff"), ("heart", "#ff6482"), ("star", "#ffd426"), ("cup", "#d4a276"),
];
/// As many as the panel has room for.
pub const MOST: usize = 10;

impl Mode {
    pub fn title(&self, sk: bool) -> String {
        if !self.name.is_empty() {
            return self.name.clone();
        }
        NAMES.iter().find(|n| n.0 == self.id).map_or("?", |n| if sk { n.1 } else { n.2 }).into()
    }
    pub fn color(&self) -> &'static str {
        ICONS.iter().find(|i| i.0 == self.icon).map_or(ICONS[0].1, |i| i.1)
    }
}

/// Parts of names of programs that distract from work, and of those that bring work home.
const PLAY: [&str; 17] = ["discord", "steam", "spotify", "whatsapp", "messenger", "telegram", "instagram", "tiktok", "facebook", "snapchat", "twitch", "epic games", "battle.net", "xbox", "netflix", "signal", "reddit"];
const JOB: [&str; 14] = ["teams", "outlook", "slack", "zoom", "webex", "jira", "notion", "asana", "trello", "linear", "skype", "thunderbird", "mail", "basecamp"];
/// What people who play want to hear from.
const CHAT: [&str; 3] = ["discord", "steam", "teamspeak"];
fn pick(all: &[App], words: &[&str]) -> Vec<App> {
    let starts = |n: &str, w: &str| n.match_indices(w).any(|(i, _)| i == 0 || !n[..i].ends_with(char::is_alphanumeric));
    all.iter().filter(|a| a.aumid().is_some() && words.iter().any(|w| starts(&a.name.to_lowercase(), w))).cloned().collect()
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Store {
    pub modes: Vec<Mode>,
}
impl Store {
    /// Ours as they come, with what of their programs is installed here.
    pub fn first(all: &[App]) -> Store {
        let m = |id: &str, icon: &str| Mode { id: id.into(), icon: icon.into(), silent: true, badges_off: true, ..Default::default() };
        let (play, job) = (pick(all, &PLAY), pick(all, &JOB));
        Store {
            modes: vec![
                Mode { badges_off: false, ..m("dnd", "moon") },
                Mode { awake: true, away: play.clone(), ..m("focus", "target") },
                Mode { notify: Notify::Except, except: play, silent: false, badges_off: false, ..m("work", "briefcase") },
                Mode { notify: Notify::Except, except: job, silent: false, badges_off: false, time: Time { from: "17:00".into(), to: "21:00".into(), ..Default::default() }, ..m("personal", "person") },
                Mode { notify: Notify::Only, only: pick(all, &CHAT), badges_off: false, ..m("game", "gamepad") },
                Mode { dark: true, time: Time { from: "23:00".into(), to: "07:00".into(), days: [true; 7], ..Default::default() }, ..m("sleep", "bed") },
                Mode { awake: true, ..m("show", "screen") },
            ],
        }
    }
    pub fn parse(s: &str) -> Option<Store> {
        let mut t: Store = serde_json::from_str(s.trim_start_matches('\u{feff}')).ok()?;
        t.modes.retain(|m| !m.id.is_empty());
        t.modes.truncate(MOST);
        (!t.modes.is_empty()).then_some(t)
    }
    /// Keeps a faulty page from writing nonsense.
    pub fn valid(&self) -> bool {
        let line = |s: &str| s.chars().count() <= 40 && !s.contains(char::is_control);
        (1..=MOST).contains(&self.modes.len())
            && self.modes.iter().enumerate().all(|(i, m)| {
                !m.id.is_empty() && m.id.len() <= 24 && m.id.bytes().all(|b| b.is_ascii_alphanumeric())
                    && self.modes[..i].iter().all(|o| o.id != m.id)
                    && line(&m.name)
                    && (!m.name.trim().is_empty() || NAMES.iter().any(|n| n.0 == m.id))
                    && ICONS.iter().any(|i| i.0 == m.icon)
                    && minutes(&m.time.from).is_some()
                    && minutes(&m.time.to).is_some()
            })
    }
    pub fn get(&self, id: &str) -> Option<&Mode> {
        self.modes.iter().find(|m| m.id == id)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum By {
    Hand,
    Time,
    App,
    Share,
    Game,
}
impl By {
    pub fn name(self) -> &'static str {
        match self {
            By::Hand => "hand",
            By::Time => "time",
            By::App => "app",
            By::Share => "share",
            By::Game => "game",
        }
    }
}

/// Turned on by the user; `until` in seconds of Unix time.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Hand {
    pub id: String,
    pub until: Option<i64>,
}
/// Which mode is on. What the user chose wins; otherwise the reason that came last, and once it is gone the one before.
#[derive(Default)]
pub struct Turn {
    pub hand: Option<Hand>,
    /// Reasons that hold now, in the order in which they came.
    pub(super) reasons: Vec<(String, By)>,
    /// Those the user has turned off; they count again once they have been gone.
    pub(super) refused: Vec<(String, By)>,
}
impl Turn {
    /// `live` are all reasons that hold now.
    pub fn step(&mut self, live: Vec<(String, By)>, now: i64) -> Option<(String, By)> {
        self.reasons.retain(|r| live.contains(r));
        self.refused.retain(|r| live.contains(r));
        for r in live {
            if !self.reasons.contains(&r) {
                self.reasons.push(r);
            }
        }
        self.hand.take_if(|h| h.until.is_some_and(|t| now >= t));
        self.now()
    }
    pub fn now(&self) -> Option<(String, By)> {
        self.hand.as_ref().map(|h| (h.id.clone(), By::Hand)).or_else(|| self.reasons.iter().rev().find(|r| !self.refused.contains(r)).cloned())
    }
    pub fn on(&mut self, id: &str, until: Option<i64>) {
        self.hand = Some(Hand { id: id.into(), until });
    }
    /// Nothing stays on, not even what another reason would bring.
    pub fn off(&mut self) {
        self.hand = None;
        self.refused = self.reasons.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str) -> App {
        App { key: format!("exe:{name}"), name: name.into(), source: format!("shell:AppsFolder\\{name}") }
    }

    #[test]
    fn time_over_midnight() {
        let t = Time { on: true, from: "23:00".into(), to: "07:00".into(), days: [true, false, false, false, false, false, false] };
        assert!(t.now(0, 23 * 60) && t.now(1, 0) && t.now(1, 419));
        assert!(!t.now(0, 0) && !t.now(1, 420) && !t.now(1, 23 * 60));
        let t = Time { on: true, ..Default::default() };
        assert!(t.now(4, 540) && !t.now(4, 539) && !t.now(4, 1020) && !t.now(5, 600));
        assert!(!Time::default().now(0, 600));
        assert!(!Time { on: true, from: "x".into(), ..Default::default() }.now(0, 600));
    }

    #[test]
    fn who_wins() {
        let r = |id: &str, by| (id.to_string(), by);
        let (night, game) = (r("sleep", By::Time), r("game", By::Game));
        let mut t = Turn::default();
        assert_eq!(t.step(vec![night.clone()], 0), Some(night.clone()));
        // The later reason, then back to the earlier one.
        assert_eq!(t.step(vec![game.clone(), night.clone()], 1), Some(game.clone()));
        assert_eq!(t.step(vec![night.clone()], 2), Some(night.clone()));
        // What was turned off stays off until it has begun anew.
        t.off();
        assert_eq!(t.step(vec![night.clone()], 3), None);
        assert_eq!(t.step(vec![night.clone(), game.clone()], 4), Some(game.clone()));
        assert_eq!(t.step(vec![], 5), None);
        assert_eq!(t.step(vec![night.clone()], 6), Some(night.clone()));
        // The user wins, until the time is over.
        t.on("work", Some(10));
        assert_eq!(t.step(vec![night.clone(), game], 9), Some(r("work", By::Hand)));
        assert_eq!(t.step(vec![night.clone()], 10), Some(night));
    }

    #[test]
    fn stored() {
        let all = [app("Discord"), app("Microsoft Teams"), app("Streamlabs"), app("Gmail"), app("Mail"), App { source: r"C:\x\steam.exe".into(), ..app("Steam") }];
        let s = Store::first(&all);
        assert!(s.valid() && s.modes.len() == 7);
        let names = |v: &[App]| v.iter().map(|a| a.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&s.get("work").unwrap().except), ["Discord"]);
        assert_eq!(names(&s.get("personal").unwrap().except), ["Microsoft Teams", "Mail"]);
        assert_eq!(names(&s.get("focus").unwrap().away), ["Discord"]);
        assert_eq!(Store::parse(&serde_json::to_string(&s).unwrap()).unwrap(), s);
        // What a later version or a hand leaves out takes its default.
        let t = Store::parse(r#"{"modes":[{"id":"own1","name":"Štúdium","icon":"book","notify":"only"}]}"#).unwrap();
        assert!(t.valid() && t.modes[0].notify == Notify::Only && !t.modes[0].time.on);
        assert_eq!((t.modes[0].title(true), t.modes[0].color()), ("Štúdium".into(), "#ffb340"));
        for bad in ["", "{}", r#"{"modes":[]}"#] {
            assert!(Store::parse(bad).is_none());
        }
        let wrong = |f: fn(&mut Mode)| {
            let mut s = s.clone();
            f(&mut s.modes[1]);
            !s.valid()
        };
        assert!(wrong(|m| m.id = "dnd".into()) && wrong(|m| m.icon = "x".into()) && wrong(|m| m.name = "a\nb".into()) && wrong(|m| m.time.to = "24:00".into()) && wrong(|m| m.id = "own".into()));
        assert_eq!((s.modes[0].title(true), s.modes[3].title(false)), ("Nerušiť".into(), "Personal".into()));
    }
}
