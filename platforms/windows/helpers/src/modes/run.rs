//! Turns modes on and off and carries out what belongs to them.
use super::{
    file,
    hush::Hush,
    model::{App, By, Hand, Mode, Notify, Store, Turn},
    quiet::{Quiet, Who},
};
use crate::win;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Globalization::GetUserDefaultLocaleName,
        System::{Com::*, Power::*, SystemInformation::GetLocalTime},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
use windows_registry::CURRENT_USER;

const MODES: &str = "modes.json";
/// What the other parts read, see the README.
const NOW: &str = "mode.txt";
/// What a mode has changed, and the choice of the user, for the next start.
const KEPT: &str = "modes.kept.json";
/// The user has switched "do not disturb" off in Windows.
pub const SWITCHED_OFF: u32 = WM_APP + 40;
/// A program closed for an update goes on with the mode within this time.
const PAUSE: i64 = 600;

pub fn message() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.Mode")) })
}
fn unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// The modes as the user has them; the first time ours, with the programs that are here. That takes a moment.
pub fn load() -> Store {
    if let Some(s) = file::read(MODES).and_then(|s| Store::parse(&s)) {
        return s;
    }
    let all: Vec<App> = ultra_lock::names().into_iter().map(|p| App { key: p.key, name: p.name, source: p.source }).collect();
    let s = Store::first(&all);
    // Another part may have been faster.
    if let Some(s) = file::read(MODES).and_then(|s| Store::parse(&s)) {
        return s;
    }
    if let Err(e) = save(&s) {
        crate::log(&format!("modes: {e}"));
    }
    s
}
pub fn save(s: &Store) -> std::result::Result<(), String> {
    if !s.valid() {
        return Err("invalid modes".into());
    }
    let text = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    file::write(MODES, &text).map_err(|e| e.to_string())
}
/// Lines of `mode.txt` by name; empty when nobody looks after the modes.
pub fn now() -> HashMap<String, String> {
    if unsafe { FindWindowW(w!("UltraHelpers"), None) }.is_err() {
        return HashMap::new();
    }
    file::read(NOW).unwrap_or_default().lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect()
}
/// Mode `n` of the list for so many minutes, 0 until it is turned off; `None` turns all off.
pub fn turn(mode: Option<(usize, u16)>) -> std::result::Result<(), String> {
    unsafe {
        let h = FindWindowW(w!("UltraHelpers"), None).map_err(|e| e.to_string())?;
        let (w, l) = mode.map_or((1, 0), |(n, min)| (2, n & 0xffff | (min as usize) << 16));
        PostMessageW(Some(h), message(), WPARAM(w), LPARAM(l as _)).map_err(|e| e.to_string())
    }
}

#[derive(Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// Apps and system, as they were before the dark look.
    light: Option<[u32; 2]>,
    hand: Option<Hand>,
    last: String,
    /// When the program ended.
    at: i64,
}

const THEME: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const LIGHTS: [&str; 2] = ["AppsUseLightTheme", "SystemUsesLightTheme"];
fn lights() -> [u32; 2] {
    let k = CURRENT_USER.open(THEME);
    LIGHTS.map(|n| k.as_ref().ok().and_then(|k| k.get_u32(n).ok()).unwrap_or(1))
}
fn set_lights(v: [u32; 2]) {
    if lights() == v {
        return;
    }
    let r = CURRENT_USER.create(THEME).and_then(|k| LIGHTS.iter().zip(v).try_for_each(|(n, v)| k.set_u32(n, v)));
    if let Err(e) = r {
        crate::log(&format!("modes: dark look: {e}"));
    }
    let area = w!("ImmersiveColorSet");
    let _ = unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(area.0 as _), SMTO_ABORTIFHUNG, 200, None) };
}

fn slovak() -> bool {
    let cfg = file::read("island.cfg").unwrap_or_default();
    match cfg.lines().filter_map(|l| l.split_once('=')).filter(|l| l.0.trim() == "lang").last().map(|l| l.1.trim()) {
        Some("sk") => true,
        Some("en") => false,
        _ => {
            let mut b = [0u16; 85];
            unsafe { GetUserDefaultLocaleName(&mut b) };
            b[..2] == [b's' as u16, b'k' as u16]
        }
    }
}

/// Programs Windows itself takes for games, in lower case.
fn known_games() -> Vec<String> {
    let all = CURRENT_USER.open(r"System\GameConfigStore\Children").ok();
    all.iter().filter_map(|k| Some((k, k.keys().ok()?))).flat_map(|(k, names)| names.filter_map(|n| k.open(n).ok()?.get_string("MatchedExeFullPath").ok()).collect::<Vec<_>>()).map(|p| p.to_lowercase()).collect()
}
/// The screen is shown to others: the island sees a shared one, the rest is a presentation here.
fn shown(front: isize) -> bool {
    unsafe {
        let shared = FindWindowW(w!("UltraIslandInput"), None).is_ok_and(|h| GetPropW(h, w!("UltraAccessories.Sharing")).0 as usize == 1);
        shared || win::class(front) == "screenClass" || SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_PRESENTATION_MODE)
    }
}
fn open_keys() -> Vec<(isize, String)> {
    win::programs().into_iter().filter_map(|h| Some((h, ultra_lock::of_window(win::hwnd(h))?.0))).collect()
}

pub struct Modes {
    store: Store,
    turn: Turn,
    /// The mode whose changes are in force.
    on: Option<(Mode, By)>,
    until: Option<i64>,
    kept: Kept,
    quiet: Quiet,
    hush: Hush,
    /// Programs put away that the user has opened since.
    back: Vec<String>,
    /// The window of a game in full screen; the mode stays until it closes.
    game: Option<isize>,
    /// Front windows that are no game.
    plain: isize,
    look: Instant,
    /// Whether it was told that Windows does not quiet notifications.
    works: bool,
}

impl Modes {
    pub fn start(owner: HWND) -> Modes {
        let mut kept: Kept = file::read(KEPT).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let now = unix();
        // Ours may have been replaced by a newer version, or Windows restarted in the middle of a chosen time.
        let hand = kept.hand.take().filter(|h| h.until.map_or(now - kept.at < PAUSE, |t| t > now));
        let turn = Turn { hand, ..Default::default() };
        // Without a file it was the first start, or a crash, which writes no end.
        let known = file::read(MODES).and_then(|s| Store::parse(&s));
        if known.is_none() {
            // Looking for programs takes a while; until then ours go without them.
            let h = owner.0 as isize;
            std::thread::spawn(move || {
                load();
                let _ = unsafe { PostMessageW(Some(HWND(h as _)), RegisterWindowMessageW(w!("UltraAccessories.SettingsChanged")), WPARAM(0), LPARAM(0)) };
            });
        }
        let quiet = Quiet::start(owner, SWITCHED_OFF);
        quiet.set(None);
        let mut m = Modes { store: known.unwrap_or_else(|| Store::first(&[])), turn, on: None, until: None, kept, quiet, hush: Hush::start(), back: vec![], game: None, plain: 0, look: Instant::now(), works: true };
        // What a crash has left dark.
        m.darken(false);
        m.tell(false);
        m.step();
        m
    }
    /// The file may have changed.
    pub fn settings(&mut self) {
        if let Some(s) = file::read(MODES).and_then(|s| Store::parse(&s)) {
            self.store = s;
        }
        // Also for the language.
        self.write();
        self.step();
    }
    pub fn message(&mut self, w: usize, l: usize) {
        match w {
            1 => self.turn.off(),
            2 => {
                let Some(m) = self.store.modes.get(l & 0xffff) else { return };
                let min = (l >> 16 & 0xffff) as i64;
                let id = m.id.clone();
                self.turn.on(&id, (min > 0).then(|| unix() + min * 60));
            }
            _ => return self.tell(false),
        }
        self.step();
    }
    /// The shortcut: off, or the last one on again.
    pub fn toggle(&mut self) {
        if self.on.is_some() {
            self.turn.off();
        } else {
            let id = self.store.get(&self.kept.last).or(self.store.modes.first()).map(|m| m.id.clone()).unwrap_or_default();
            self.turn.on(&id, None);
        }
        self.step();
    }
    /// The user has ended the quiet in Windows, so all of it ends.
    pub fn switched_off(&mut self) {
        if self.on.is_some() {
            self.turn.off();
            self.step();
        }
    }
    /// A window came to the front. One put away is back because the user wants it.
    pub fn front(&mut self, h: isize) {
        let Some((m, _)) = &self.on else { return };
        if m.away.is_empty() || win::iconic(h) {
            return;
        }
        let Some((key, _)) = ultra_lock::of_window(win::hwnd(h)) else { return };
        if m.away.iter().any(|a| a.key == key) && !self.back.contains(&key) {
            self.back.push(key);
            self.hush.set(self.hushed());
        }
    }
    fn hushed(&self) -> Vec<String> {
        self.on.iter().flat_map(|o| &o.0.away).map(|a| a.key.clone()).filter(|k| !self.back.contains(k)).collect()
    }

    fn watches(&self) -> bool {
        self.store.modes.iter().any(|m| m.game || m.share || !m.with.is_empty())
    }
    fn every(&self) -> Duration {
        Duration::from_secs(if self.watches() { 2 } else { 5 })
    }
    /// When to look again, `None` if only an event can change something.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        let needed = self.on.is_some() || self.turn.hand.is_some() || self.watches() || self.store.modes.iter().any(|m| m.time.on);
        needed.then(|| self.look.saturating_duration_since(now))
    }
    pub fn poll(&mut self, now: Instant) {
        if self.wait(now) == Some(Duration::ZERO) {
            self.step();
        }
    }

    fn reasons(&mut self) -> Vec<(String, By)> {
        let t = unsafe { GetLocalTime() };
        let (day, minute) = ((t.wDayOfWeek as usize + 6) % 7, t.wHour as u32 * 60 + t.wMinute as u32);
        let front = unsafe { GetForegroundWindow() }.0 as isize;
        let has = |f: fn(&Mode) -> bool| self.store.modes.iter().any(f);
        let open = if has(|m| !m.with.is_empty()) { open_keys() } else { vec![] };
        let share = has(|m| m.share) && shown(front);
        if has(|m| m.game) {
            self.game = self.game.filter(|h| win::alive(*h));
            if self.game.is_none() && front != self.plain && win::full(front) {
                let path = win::path(win::owner(front).1).unwrap_or_default();
                if ultra_lock::is_game(&path) || known_games().contains(&path) { self.game = Some(front) } else { self.plain = front }
            }
        } else {
            self.game = None;
        }
        let mut v = vec![];
        for m in &self.store.modes {
            let mut add = |is: bool, by| if is { v.push((m.id.clone(), by)) };
            add(m.time.now(day, minute), By::Time);
            add(m.with.iter().any(|a| open.iter().any(|o| o.1 == a.key)), By::App);
            add(m.share && share, By::Share);
            add(m.game && self.game.is_some(), By::Game);
        }
        v
    }

    fn step(&mut self) {
        self.look = Instant::now() + self.every();
        let live = self.reasons();
        let mut next = self.turn.step(live, unix());
        if next.as_ref().is_some_and(|n| self.store.get(&n.0).is_none()) {
            // Deleted while it was on.
            self.turn.hand = None;
            next = self.turn.now().filter(|n| self.store.get(&n.0).is_some());
        }
        let next = next.and_then(|(id, by)| Some((self.store.get(&id)?.clone(), by)));
        let until = self.turn.hand.as_ref().and_then(|h| h.until);
        if next != self.on || until != self.until {
            let old = std::mem::replace(&mut self.on, next);
            self.until = until;
            self.change(old);
        }
        if self.on.is_some() && self.quiet.works() != self.works {
            self.works = !self.works;
            self.tell(false);
        }
    }

    fn change(&mut self, old: Option<(Mode, By)>) {
        let on = self.on.as_ref().map(|o| o.0.clone());
        let other = old.as_ref().map(|o| &o.0.id) != on.as_ref().map(|m| &m.id);
        if other {
            self.back.clear();
            crate::log(&format!("modes: {} ({})", on.as_ref().map_or("off", |m| &m.id), self.on.as_ref().map_or("", |o| o.1.name())));
        }
        let ids = |v: &[App]| v.iter().filter_map(|a| a.aumid().map(String::from)).collect::<Vec<_>>();
        let who = |m: &Mode| match m.notify {
            Notify::None => Who::Only(vec![]),
            Notify::Only => Who::Only(ids(&m.only)),
            Notify::Except => Who::Except(ids(&m.except)),
        };
        if old.as_ref().map(|o| who(&o.0)) != on.as_ref().map(who) {
            self.quiet.set(on.as_ref().map(who));
        }
        self.darken(on.as_ref().is_some_and(|m| m.dark));
        let awake = on.as_ref().is_some_and(|m| m.awake);
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | if awake { ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { Default::default() }) };
        self.hush.set(self.hushed());
        if let Some(m) = on.filter(|_| other) {
            self.kept.last = m.id.clone();
            self.arrange(&m);
        }
        self.keep(0);
        self.tell(other);
    }
    /// Puts programs away and opens others.
    fn arrange(&self, m: &Mode) {
        if m.away.is_empty() && m.open.is_empty() {
            return;
        }
        let open = open_keys();
        for (h, _) in open.iter().filter(|o| m.away.iter().any(|a| a.key == o.1) && !win::full(o.0)) {
            let _ = unsafe { ShowWindowAsync(win::hwnd(*h), SW_SHOWMINNOACTIVE) };
        }
        let start: Vec<String> = m.open.iter().filter(|a| !a.source.is_empty() && !open.iter().any(|o| o.1 == a.key)).map(|a| a.source.clone()).collect();
        if !start.is_empty() {
            std::thread::spawn(move || {
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
                for s in start {
                    unsafe { ShellExecuteW(None, None, &HSTRING::from(s), None, None, SW_SHOWNORMAL) };
                }
            });
        }
    }
    fn darken(&mut self, on: bool) {
        match (on, self.kept.light) {
            (true, None) => {
                self.kept.light = Some(lights());
                self.keep(0);
                set_lights([0, 0]);
            }
            (false, Some(old)) => {
                // Unless the user has changed it since.
                if lights() == [0, 0] {
                    set_lights(old);
                }
                self.kept.light = None;
                self.keep(0);
            }
            _ => {}
        }
    }
    fn keep(&mut self, end: i64) {
        self.kept.hand = self.turn.hand.clone();
        self.kept.at = if end > 0 { end } else { unix() };
        let r = serde_json::to_string(&self.kept).map_err(std::io::Error::other).and_then(|s| file::write(KEPT, &s));
        if let Err(e) = r {
            crate::log(&format!("modes: {KEPT}: {e}"));
        }
    }

    fn write(&self) {
        let sk = slovak();
        let mut s = String::new();
        match &self.on {
            Some((m, by)) => s += &format!("id={}\nname={}\nicon={}\ncolor={}\nuntil={}\nby={}\nsilent={}\nbadges={}\n", m.id, m.title(sk), m.icon, m.color(), self.until.unwrap_or(0), by.name(), m.silent as u8, !m.badges_off as u8),
            None => s += "id=\nuntil=0\nsilent=0\nbadges=1\n",
        }
        s += &format!("quiet={}\nlast={}\n", if self.quiet.works() { "ok" } else { "failed" }, self.kept.last);
        for m in &self.store.modes {
            s += &format!("mode={}\t{}\t{}\n", m.id, m.icon, m.title(sk));
        }
        if let Err(e) = file::write(NOW, &s) {
            crate::log(&format!("modes: {NOW}: {e}"));
        }
    }
    /// Tells the island and the bar. `news`: another mode, or none, which the island shows.
    fn tell(&self, news: bool) {
        self.write();
        for class in [w!("UltraIslandInput"), w!("UltraBarInput")] {
            if let Ok(h) = unsafe { FindWindowW(class, None) } {
                let _ = unsafe { PostMessageW(Some(h), message(), WPARAM(self.on.is_some() as usize), LPARAM(news as _)) };
            }
        }
    }
    /// Windows gets everything back as it was; the choice of the user stays noted.
    pub fn stop(mut self) {
        self.darken(false);
        self.keep(unix());
        self.on = None;
        self.write();
        self.hush.stop();
        self.quiet.stop();
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}
