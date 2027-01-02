//! What widgets show, gathered from Windows and the network. Each source rests completely while no
//! widget in sight uses it. A widget never asks for anything itself; it only reads the result.
use crate::{apps, devices, events, forecast, ics::DAY, links, live::{self, Riot}, media, names, places, reminders, screen, system, weather};
use serde_json::{json, Map, Value};
use std::{
    collections::{BTreeSet, VecDeque},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    time::{Duration, Instant, SystemTime},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Globalization::*,
        Storage::FileSystem::*,
        System::{Com::*, Power::*, SystemInformation::*},
        UI::WindowsAndMessaging::*,
    },
};

/// Between looks at the load of the computer.
pub const PACE: u64 = 2000;
const KEPT: usize = 60;

/// Runs a job at its own pace on its own thread, which exists only once it is needed.
struct Worker {
    tx: Sender<(bool, bool)>,
    on: bool,
}
impl Worker {
    /// `job` tells after how long it wants to run again, and whether anything is new.
    fn new(hwnd: HWND, msg: u32, mut job: impl FnMut() -> (Duration, bool) + Send + 'static) -> Worker {
        let (tx, rx) = channel::<(bool, bool)>();
        let hwnd = hwnd.0 as isize;
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let (mut on, mut due) = (false, Instant::now());
            loop {
                let got = if on { rx.recv_timeout(due.saturating_duration_since(Instant::now())) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
                match got {
                    Ok((o, now)) => {
                        on = o;
                        if now {
                            due = Instant::now();
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        let (wait, new) = job();
                        due = Instant::now() + wait;
                        if new {
                            let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), msg, WPARAM(0), LPARAM(0)) };
                        }
                    }
                    Err(_) => return,
                }
            }
        });
        Worker { tx, on: false }
    }
    fn set(&mut self, on: bool) {
        if on != self.on {
            self.on = on;
            let _ = self.tx.send((on, false));
        }
    }
    fn again(&self) {
        let _ = self.tx.send((self.on, true));
    }
}

#[derive(Default)]
enum Sky {
    #[default]
    Waiting,
    NoPlace,
    Failed,
    Ready(Vec<u8>),
}
/// Written by the workers.
#[derive(Default)]
struct Shared {
    sky: Mutex<Sky>,
    place: Mutex<Option<(f64, f64)>>,
    calendar: Mutex<Value>,
    disks: Mutex<Value>,
    /// Where the forecast is for.
    here: Mutex<Option<(f64, f64)>>,
    /// What the island tells about batteries, `None` while it does not run.
    devices: Mutex<Option<String>>,
    sk: AtomicBool,
}

#[derive(Default)]
struct History {
    lists: [VecDeque<f32>; 5],
    peak: f64,
}
impl History {
    fn push(&mut self, l: &system::Load) {
        for (q, v) in self.lists.iter_mut().zip([l.cpu, l.gpu.unwrap_or(0.0), l.ram, l.down as f32, l.up as f32]) {
            // What was before the first look is empty, so that the times below the graph are true.
            if q.is_empty() {
                q.resize(KEPT, 0.0);
            }
            q.push_back(v);
            if q.len() > KEPT {
                q.pop_front();
            }
        }
        // At least 100 kB/s, or the noise of an idle line would look like a storm.
        self.peak = self.lists[3].iter().chain(&self.lists[4]).fold(100_000.0f32, |a, b| a.max(*b)) as f64;
    }
}

pub struct Sources {
    hwnd: HWND,
    msg: u32,
    shared: Arc<Shared>,
    sky: Option<Worker>,
    days: Option<Worker>,
    disks: Option<Worker>,
    devices: Option<Worker>,
    screen: Option<Worker>,
    unread: Option<Worker>,
    call: Option<Worker>,
    steam: Option<Worker>,
    riot: Option<Worker>,
    league: Option<Worker>,
    posts: Option<Worker>,
    media: Option<Sender<media::Cmd>>,
    song: media::Slot,
    pub list: Vec<String>,
    system: bool,
    history: History,
    first: usize,
    /// The forecast as shown, and the hour it was read for.
    read: (i64, Value),
}

fn local() -> SYSTEMTIME {
    unsafe { GetLocalTime() }
}
fn utc() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
/// The day a week begins with, Monday is 0.
fn first_day() -> usize {
    let mut b = [0u16; 4];
    unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_IFIRSTDAYOFWEEK, Some(&mut b)) };
    (b[0].wrapping_sub(b'0' as u16) as usize).min(6)
}

fn battery(sk: bool) -> Value {
    let mut p = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut p) }.is_err() || p.BatteryFlag & 128 != 0 || p.BatteryLifePercent > 100 {
        return json!({"present": false, "state": if sk { "Bez batérie" } else { "No battery" }});
    }
    let level = p.BatteryLifePercent as f64 / 100.0;
    let (plugged, charging) = (p.ACLineStatus == 1, p.BatteryFlag & 8 != 0);
    let state = match (charging, plugged) {
        (true, _) => if sk { "Nabíja sa" } else { "Charging" },
        (_, true) => if sk { "V zásuvke" } else { "Plugged in" },
        _ => if sk { "Na batériu" } else { "On battery" },
    };
    let left = match p.BatteryLifeTime {
        u32::MAX => String::new(),
        s => {
            let (h, m) = (s / 3600, s / 60 % 60);
            let t = if h > 0 { format!("{h} h {m} min") } else { format!("{m} min") };
            if sk { format!("Ostáva {t}") } else { format!("{t} left") }
        }
    };
    let tone = if charging || plugged { "green" } else if level <= 0.1 { "red" } else if level <= 0.2 { "yellow" } else { "accent" };
    json!({"present": true, "level": level, "charging": charging || plugged, "tone": tone, "state": state, "left": left})
}

fn disks(sk: bool) -> Value {
    let mut out = vec![];
    let all = unsafe { GetLogicalDrives() };
    for n in (0..26).filter(|n| all >> n & 1 == 1) {
        let letter = format!("{}:", (b'A' + n) as char);
        let root = HSTRING::from(format!("{letter}\\"));
        unsafe {
            // A network drive that does not answer would hold everything up.
            if GetDriveTypeW(&root) != 3 {
                continue;
            }
            let (mut size, mut free) = (0u64, 0u64);
            if GetDiskFreeSpaceExW(&root, None, Some(&mut size), Some(&mut free)).is_err() || size == 0 {
                continue;
            }
            let mut b = [0u16; 64];
            let _ = GetVolumeInformationW(&root, Some(&mut b), None, None, None, None);
            let label = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
            let label = if label.is_empty() { if sk { "Disk" } else { "Disk" }.to_string() } else { label };
            out.push(json!({"letter": letter, "name": format!("{label} ({letter})"), "used": 1.0 - free as f64 / size as f64, "free": free}));
        }
    }
    json!({"list": out})
}

fn forecasts(s: Arc<Shared>) -> impl FnMut() -> (Duration, bool) {
    move || {
        let place = *s.place.lock().unwrap();
        let place = place.or_else(|| weather::locate().map_err(|e| crate::log(&format!("location: {:?}", e.code()))).ok());
        *s.here.lock().unwrap() = place;
        let new = match place {
            None => Sky::NoPlace,
            // Two places are about a kilometre; nobody has to know more.
            Some((lat, lon)) => match weather::download(&format!("/weatherapi/locationforecast/2.0/compact?lat={lat:.2}&lon={lon:.2}")) {
                Ok(b) => Sky::Ready(b),
                Err(e) => {
                    crate::log(&format!("weather: {:?}", e.code()));
                    Sky::Failed
                }
            },
        };
        let good = matches!(new, Sky::Ready(_));
        let mut now = s.sky.lock().unwrap();
        // A short outage keeps the last forecast; it is dropped by itself once it is too old.
        if good || !matches!(*now, Sky::Ready(_)) {
            *now = new;
        }
        (Duration::from_secs(if good { 1800 } else { 300 }), true)
    }
}

fn bookings(s: Arc<Shared>, first: usize) -> impl FnMut() -> (Duration, bool) {
    let mut all: Vec<links::Source> = vec![];
    let mut seen: Option<Option<SystemTime>> = None;
    let mut fresh = Instant::now();
    let mut said = false;
    move || {
        // Written by the bar when a calendar is added, removed or downloaded.
        let changed = std::fs::metadata(links::path()).and_then(|m| m.modified()).ok();
        if seen != Some(changed) {
            if let Some(l) = links::load() {
                (all, seen) = (l, Some(changed));
                let age = changed.and_then(|t| t.elapsed().ok()).unwrap_or_default();
                fresh = Instant::now().checked_sub(age).unwrap_or(fresh);
            } else if !std::mem::replace(&mut said, true) {
                crate::log("calendars cannot be read");
            }
        }
        if !all.is_empty() && fresh.elapsed() > Duration::from_secs(3600) {
            fresh = Instant::now();
            for c in &mut all {
                let text = links::address(&c.url).and_then(|u| links::download(&u).ok()).map(|b| String::from_utf8_lossy(&b).into_owned());
                if let Some((t, cal)) = text.and_then(|t| crate::ics::Calendar::parse(&t).map(|c| (t, c))) {
                    (c.text, c.cal) = (t, cal);
                }
            }
        }
        let now = links::minutes(&local());
        let events = all.iter().flat_map(|c| c.cal.between(now - 40 * DAY, now + 40 * DAY, links::local)).collect();
        let new = events::read(events, now, !all.is_empty(), first, s.sk.load(Ordering::Relaxed));
        let mut old = s.calendar.lock().unwrap();
        let other = *old != new;
        *old = new;
        // On the minute, when an event may end.
        (Duration::from_secs(61 - local().wSecond.min(60) as u64), other)
    }
}

impl Sources {
    /// `msg` is posted to `hwnd` when something is new, `msg + 1` after a look at the load.
    pub fn new(hwnd: HWND, msg: u32) -> Sources {
        system::PACE.store(PACE, Ordering::Relaxed);
        Sources { hwnd, msg, shared: Default::default(), sky: None, days: None, disks: None, devices: None, screen: None, unread: None, call: None, steam: None, posts: None, riot: None, league: None, media: None, song: Default::default(), list: vec![], system: false, history: Default::default(), first: first_day(), read: (0, Value::Null) }
    }
    pub fn setup(&mut self, sk: bool, place: Option<(f64, f64)>) {
        if self.shared.sk.swap(sk, Ordering::Relaxed) != sk {
            self.read.0 = 0;
            [&self.days, &self.disks].into_iter().flatten().for_each(|w| w.again());
        }
        let moved = std::mem::replace(&mut *self.shared.place.lock().unwrap(), place) != place;
        if let (true, Some(w)) = (moved, &self.sky) {
            *self.shared.sky.lock().unwrap() = Sky::Waiting;
            w.again();
        }
    }

    /// Only these are gathered from now on.
    /// `screen`: there is a widget of screen time, seen or not, and the display is on.
    pub fn want(&mut self, w: &BTreeSet<String>, screen: bool) {
        let (h, m, s) = (self.hwnd, self.msg, &self.shared);
        let on = |k: &str| w.contains(k);
        if on("weather") || self.sky.is_some() {
            self.sky.get_or_insert_with(|| Worker::new(h, m, forecasts(s.clone()))).set(on("weather"));
        }
        if on("calendar") || self.days.is_some() {
            let first = self.first;
            self.days.get_or_insert_with(|| Worker::new(h, m, bookings(s.clone(), first))).set(on("calendar"));
        }
        if on("disks") || self.disks.is_some() {
            let make = || {
                let s = s.clone();
                Worker::new(h, m, move || {
                    let new = disks(s.sk.load(Ordering::Relaxed));
                    let mut old = s.disks.lock().unwrap();
                    let other = *old != new;
                    *old = new;
                    (Duration::from_secs(120), other)
                })
            };
            self.disks.get_or_insert_with(make).set(on("disks"));
        }
        if on("devices") || self.devices.is_some() {
            let make = || {
                let s = s.clone();
                Worker::new(h, m, move || {
                    let there = unsafe { FindWindowW(w!("UltraIslandInput"), None) }.is_ok();
                    let new = there.then(|| std::fs::read_to_string(crate::data_dir().join("devices.txt")).unwrap_or_default());
                    let old = std::mem::replace(&mut *s.devices.lock().unwrap(), new.clone());
                    (Duration::from_secs(15), old != new)
                })
            };
            self.devices.get_or_insert_with(make).set(on("devices"));
        }
        // Discord's own number is among the unread ones.
        let (talk, unread) = (on("discord"), on("unread") || on("discord"));
        if unread || self.unread.is_some() {
            self.unread.get_or_insert_with(|| Worker::new(h, m, live::unread())).set(unread);
        }
        if talk || self.call.is_some() {
            let w = self.call.get_or_insert_with(|| Worker::new(h, m, live::call(h)));
            if w.on && !talk {
                live::tell(h, 5);
            }
            w.set(talk);
        }
        let game = on("steamgame");
        if on("steam") || game || self.steam.is_some() {
            self.steam.get_or_insert_with(|| Worker::new(h, m, live::steam())).set(on("steam") || game);
        }
        if game || self.posts.is_some() {
            self.posts.get_or_insert_with(|| Worker::new(h, m, live::posts())).set(game);
        }
        if on("valorant") || self.riot.is_some() {
            self.riot.get_or_insert_with(|| Worker::new(h, m, live::riot(Riot::Valorant))).set(on("valorant"));
        }
        if on("league") || self.league.is_some() {
            self.league.get_or_insert_with(|| Worker::new(h, m, live::riot(Riot::League))).set(on("league"));
        }
        if (on("music") || on("lyrics")) && self.media.is_none() {
            self.media = Some(media::start(h, m, self.song.clone()));
        }
        if screen {
            screen::begin();
        }
        if screen || self.screen.is_some() {
            self.screen.get_or_insert_with(|| Worker::new(h, m, screen::watch())).set(screen);
        }
        if on("system") && !self.system {
            self.system = true;
            system::start(h, m + 1);
        }
        if self.system {
            system::watch(on("system"));
        }
    }
    /// Windows was asleep, or the clock was set: everything may be out of date.
    pub fn again(&self) {
        [&self.sky, &self.days, &self.disks, &self.riot, &self.league].into_iter().flatten().for_each(|w| w.again());
    }
    /// A song runs, so what is shown changes every second.
    pub fn plays(&self) -> bool {
        self.song.lock().unwrap().as_ref().is_some_and(|m| m.playing)
    }
    pub fn line(&self) -> Option<u32> {
        live::next_line(&self.song)
    }
    pub fn music(&self, c: media::Cmd) {
        if let Some(tx) = &self.media {
            let _ = tx.send(c);
        }
    }
    /// Windows does not tell where we are.
    pub fn lost(&self) -> bool {
        matches!(*self.shared.sky.lock().unwrap(), Sky::NoPlace)
    }
    pub fn sampled(&mut self) {
        self.history.push(&system::latest());
    }

    fn sky(&mut self, sk: bool) -> Value {
        let s = self.shared.sky.lock().unwrap();
        let note = |a: &str, b: &str| json!({"ready": false, "note": if sk { a } else { b }});
        let failed = || note("Predpoveď sa nepodarilo načítať. Skúsim to znova.", "The forecast could not be loaded. Trying again soon.");
        match &*s {
            Sky::Waiting => json!({"ready": false}),
            Sky::NoPlace => note("Zapni polohu v nastaveniach Windows.", "Turn on location in the settings of Windows."),
            Sky::Failed => failed(),
            Sky::Ready(b) => {
                let hour = utc() / 600 + ((b.as_ptr() as i64) << 8);
                if self.read.0 != hour {
                    let words = |c: &str| {
                        let (i, t) = weather::describe(c, sk);
                        (names::of(i).to_string(), t.to_string())
                    };
                    let v = forecast::read(b, utc(), |t| links::local(t.div_euclid(60)) * 60 + t.rem_euclid(60), words, sk);
                    self.read = (hour, v.unwrap_or_else(failed));
                }
                let mut v = self.read.1.clone();
                if let Some(p) = (*self.shared.here.lock().unwrap()).and_then(|(a, o)| places::near(a, o, sk)) {
                    v["place"] = p.into();
                }
                v
            }
        }
    }
    fn load(&self) -> Value {
        let l = system::latest();
        let h = &self.history;
        let list = |n: usize, by: f64| h.lists[n].iter().map(|v| ((*v as f64 / by).min(1.0) * 1000.0).round() / 1000.0).collect::<Vec<_>>();
        let round = |v: f32| (v as f64 * 1000.0).round() / 1000.0;
        let mut m = Map::new();
        let mut put = |k: &str, v: Value| m.insert(k.into(), v);
        put("cpu", json!(round(l.cpu)));
        put("ram", json!(round(l.ram)));
        put("disk", json!(round(l.disk)));
        put("ram_used", json!(l.ram_used));
        put("disk_free", json!(l.disk_free));
        put("down", json!(l.down.round()));
        put("up", json!(l.up.round()));
        put("peak", json!(1.0));
        // Of the scale beside the graph.
        put("top", json!(h.peak));
        put("half", json!(h.peak / 2.0));
        if let Some(v) = l.gpu {
            put("gpu", json!(round(v)));
        }
        for (k, v) in [("cpu_temp", l.cpu_temp), ("gpu_temp", l.gpu_temp)] {
            if let Some(v) = v {
                put(k, json!(v.round()));
            }
        }
        if let Some(v) = l.ghz {
            put("ghz", json!((v as f64 * 10.0).round() / 10.0));
        }
        put("history", json!({"cpu": list(0, 1.0), "gpu": list(1, 1.0), "ram": list(2, 1.0), "down": list(3, h.peak.max(1.0)), "up": list(4, h.peak.max(1.0))}));
        Value::Object(m)
    }

    /// Everything known right now about the sources in `w`.
    pub fn data(&mut self, w: &BTreeSet<String>) -> Value {
        let sk = self.shared.sk.load(Ordering::Relaxed);
        let mut m = Map::new();
        for k in w {
            let v = match k.as_str() {
                "clock" => clock(&local()),
                "weather" => self.sky(sk),
                "calendar" => {
                    let v = self.shared.calendar.lock().unwrap().clone();
                    // The month is known without any calendar.
                    if v.is_null() { events::read(vec![], links::minutes(&local()), true, self.first, sk) } else { v }
                }
                "system" => self.load(),
                "disks" => self.shared.disks.lock().unwrap().clone(),
                "battery" => battery(sk),
                "devices" => {
                    let b = battery(sk);
                    devices::read(self.shared.devices.lock().unwrap().as_deref(), b["level"].as_f64().map(|l| (l, b["charging"] == true)), sk)
                }
                "screen" => {
                    let d = screen::DAY.lock().unwrap().clone().unwrap_or_default();
                    let there = crate::paint::PICTURES.lock().unwrap().iter().map(|p| p.0.clone()).collect::<Vec<_>>();
                    d.read(links::minutes(&local()).div_euclid(DAY), |k| if there.iter().any(|t| t == k) { k.into() } else { String::new() })
                }
                "unread" => apps::unread(live::UNREAD.lock().unwrap().as_deref(), |k| live::there(format!("unread:{k}")), sk),
                "discord" => apps::discord(live::SAID.lock().unwrap().as_ref(), live::UNREAD.lock().unwrap().as_deref(), utc(), live::face, sk),
                "music" => live::song(&self.song, sk),
                "steam" => match live::STEAM.lock().unwrap().as_ref() {
                    Some((games, running)) => apps::steam(games.as_deref(), *running, live::cover, sk),
                    None => json!({}),
                },
                "valorant" => riot(Riot::Valorant, screen::VALORANT, sk),
                "league" => riot(Riot::League, screen::LEAGUE, sk),
                "steamgame" => live::steam_game(utc(), sk),
                "lyrics" => live::words(self.hwnd, self.msg, &self.song, sk),
                "games" => screen::GAMES.lock().unwrap().as_ref().map_or(Value::Null, |g| {
                    let there = crate::paint::PICTURES.lock().unwrap().iter().map(|p| p.0.clone()).collect::<Vec<_>>();
                    g.read(links::minutes(&local()).div_euclid(DAY), |k| if there.iter().any(|t| t == k) { k.into() } else { String::new() }, sk)
                }),
                "reminders" => reminders::read(&self.list, sk),
                _ => continue,
            };
            m.insert(k.clone(), v);
        }
        Value::Object(m)
    }
}

/// A game of Riot: its servers, and how long it was in front today.
fn riot(g: Riot, key: &str, sk: bool) -> Value {
    let r = g.said().lock().unwrap();
    let words = |a: &str, b: &str| json!({"text": if sk { a } else { b }, "tone": "secondary", "list": []});
    let mut v = r.0.as_ref().and_then(|b| apps::status(b, sk)).unwrap_or_else(|| if r.1 { words("Stav neznámy", "Status unknown") } else { words("Zisťujem stav…", "Looking up the status…") });
    v["installed"] = live::installed(g).into();
    v["today"] = screen::DAY.lock().unwrap().as_ref().map_or(Value::Null, |d| d.of(links::minutes(&local()).div_euclid(DAY), key).into());
    v
}
fn clock(t: &SYSTEMTIME) -> Value {
    json!({"now": links::minutes(t) * 60 + t.wSecond as i64, "hour": t.wHour, "minute": t.wMinute, "second": t.wSecond})
}
/// Milliseconds to the next full second or minute.
pub fn next(minute: bool) -> u32 {
    let t = local();
    let ms = 1000 - t.wMilliseconds.min(999) as u32;
    if minute { (59 - t.wSecond.min(59) as u32) * 1000 + ms } else { ms }
}
