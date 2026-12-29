//! The panel of the clock: notifications, a watch and the calendar; and the page that adds
//! calendars.
use crate::{
    agenda::{Days, Note, Notes, Order, Tell, Wrong},
    apps::Pixels,
    controls::*,
    draw::*,
    field::{self, Field},
    icons,
    ics::{date_of, day_of, month_length, weekday, Event, DAY},
};
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::HWND,
    Graphics::Direct2D::{Common::D2D_RECT_F, ID2D1Bitmap1, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE},
    UI::Input::KeyboardAndMouse::*,
};

pub const W: f32 = 344.0;
const PAD: f32 = 12.0;
/// A notification and the gap below it.
const CARD: f32 = 64.0;
const STEP: f32 = 70.0;
/// Heights: title of a part, the watch, the head of the month, a week, an event.
const HEAD: f32 = 34.0;
const WATCH: f32 = 100.0;
const MONTH: f32 = 58.0;
const WEEK: f32 = 31.0;
const EVENT: f32 = 36.0;
const SPACE: f32 = 10.0;
const CELL: f32 = (W - 2.0 * PAD) / 7.0;
/// A line of the page with the calendars.
const LINE: f32 = 36.0;
/// Colours of the calendars, in the order they were added.
const COLOURS: [[f32; 3]; 6] = [[0.04, 0.52, 1.0], [1.0, 0.58, 0.0], [0.20, 0.78, 0.35], [0.69, 0.32, 0.87], [1.0, 0.27, 0.35], [0.19, 0.69, 0.78]];
fn colour(n: usize) -> [f32; 3] {
    COLOURS[n % COLOURS.len()]
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    /// Opens the program a notification is from.
    Open(u32),
    Drop(u32),
    Clear,
    Allow,
    Before,
    After,
    /// Back to today.
    Now,
    Pick(i64),
    /// The page with the calendars, and back from it.
    Calendars,
    Back,
    Remove(usize),
    Focus,
    Add,
    /// Where Google, Outlook and Apple show the link.
    Help(usize),
}
/// What the program has to do after an action.
pub enum Then {
    Nothing,
    Open(String),
    Tell(Tell),
    Order(Order),
    /// The other page.
    Turn(bool),
}

#[derive(Clone)]
struct Card {
    note: Note,
    y: Spring,
    show: Spring,
}
#[derive(Clone)]
pub struct Panel {
    pub sk: bool,
    /// Height the panel may take; 0 while it is not known.
    pub room: f32,
    notes: Notes,
    cards: Vec<Card>,
    roll: Spring,
    pub icons: HashMap<String, Arc<Pixels>>,
    days: Days,
    /// Which events a day has.
    on: HashMap<i64, Vec<usize>>,
    today: i64,
    /// Hour, minute and second.
    now: (u32, u32, u32),
    hand: Spring,
    month: (i64, i64),
    /// The month that slides out, and how far the new one still is from its place.
    left: (i64, i64),
    slide: Spring,
    pick: i64,
    link: Field,
    typed: Option<Instant>,
}
impl Default for Panel {
    fn default() -> Self {
        let still = Spring::at(0.0);
        Panel { sk: false, room: 0.0, notes: Notes::Waiting, cards: vec![], roll: still, icons: HashMap::new(), days: Days::default(), on: HashMap::new(), today: 0, now: (0, 0, 0), hand: still, month: (1970, 1), left: (1970, 1), slide: still, pick: 0, link: fresh(), typed: None }
    }
}
fn fresh() -> Field {
    let mut f = Field::default();
    f.most = 2000;
    f
}

/// How many notifications and events are in sight.
struct Plan {
    cards: usize,
    events: usize,
    /// Tops of the watch, the calendar and the events, and the lower end.
    watch: f32,
    month: f32,
    list: f32,
    end: f32,
}

const MONTHS: [&str; 12] = ["Január", "Február", "Marec", "Apríl", "Máj", "Jún", "Júl", "August", "September", "Október", "November", "December"];
const OF_MONTH: [&str; 12] = ["januára", "februára", "marca", "apríla", "mája", "júna", "júla", "augusta", "septembra", "októbra", "novembra", "decembra"];
const MONTHS_EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Pondelok", "Utorok", "Streda", "Štvrtok", "Piatok", "Sobota", "Nedeľa"];
const DAYS_EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const SHORT: [&str; 7] = ["po", "ut", "st", "št", "pi", "so", "ne"];
const SHORT_EN: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
const HELP: [(&str, &str); 3] = [("Google", "https://calendar.google.com/calendar/r/settings"), ("Outlook", "https://outlook.live.com/calendar/0/options/calendar/SharedCalendars"), ("iCloud", "https://www.icloud.com/calendar")];

fn long_date(day: i64, sk: bool) -> String {
    let ((_, m, d), w) = (date_of(day), weekday(day) as usize);
    if sk { format!("{} {d}. {}", DAYS[w], OF_MONTH[m as usize - 1]) } else { format!("{} {d} {}", DAYS_EN[w], MONTHS_EN[m as usize - 1]) }
}
fn clock(at: i64) -> String {
    let t = at.rem_euclid(DAY);
    format!("{}:{:02}", t / 60, t % 60)
}
/// "1 udalosť", "3 udalosti", "5 udalostí".
fn more(n: usize, sk: bool) -> String {
    match (sk, n) {
        (true, 1) => "a ešte 1 udalosť".into(),
        (true, 2..=4) => format!("a ešte {n} udalosti"),
        (true, _) => format!("a ešte {n} udalostí"),
        (_, 1) => "and 1 more event".into(),
        _ => format!("and {n} more events"),
    }
}
/// The day the first week in sight begins with, and the number of weeks.
fn weeks((y, m): (i64, i64)) -> (i64, usize) {
    let first = day_of(y, m, 1);
    let from = first - weekday(first);
    (from, (weekday(first) + month_length(y, m) + 6) as usize / 7)
}
fn step_month((y, m): (i64, i64), by: i64) -> (i64, i64) {
    let n = y * 12 + m - 1 + by;
    (n.div_euclid(12), n.rem_euclid(12) + 1)
}

impl Panel {
    pub fn new(sk: bool) -> Panel {
        Panel { sk, ..Default::default() }
    }
    /// The panel opens: today, from the top.
    pub fn begin(&mut self, today: i64) {
        (self.today, self.pick) = (today, today);
        let (y, m, _) = date_of(today);
        (self.month, self.slide, self.roll) = ((y, m), Spring::at(0.0), Spring::at(0.0));
        self.cards.retain(|c| c.show.to > 0.0);
    }
    pub fn close(&mut self) {
        self.link = fresh();
        self.days.wrong = None;
    }
    /// A new second. True if the date has changed too.
    pub fn time(&mut self, today: i64, h: u32, m: u32, s: u32) -> bool {
        self.now = (h, m, s);
        // On through the top instead of back.
        let to = s as f32;
        if to < self.hand.to {
            self.hand.x -= 60.0;
        }
        self.hand.to = to;
        if (self.hand.to - self.hand.x).abs() > 1.5 {
            self.hand = Spring::at(to);
        }
        let new = today != self.today;
        if new && self.pick == self.today {
            self.pick = today;
            let (y, m, _) = date_of(today);
            self.month = (y, m);
        }
        self.today = today;
        new
    }

    pub fn update_notes(&mut self, n: Notes) {
        if let Notes::Ready(list) = &n {
            let first = !matches!(self.notes, Notes::Ready(_));
            for c in &mut self.cards {
                if !list.iter().any(|n| n.id == c.note.id) {
                    c.show.to = 0.0;
                }
            }
            for (at, n) in list.iter().enumerate() {
                let y = STEP * at as f32;
                match self.cards.iter_mut().find(|c| c.note.id == n.id) {
                    Some(c) => {
                        // One that was dropped here stays away until Windows has caught up.
                        c.note = n.clone();
                        c.y.to = y;
                    }
                    None => self.cards.push(Card { note: n.clone(), y: Spring::at(y), show: if first { Spring::at(1.0) } else { Spring { x: 0.0, v: 0.0, to: 1.0 } } }),
                }
            }
        }
        self.notes = n;
        self.order();
    }
    /// Those still there move together.
    fn order(&mut self) {
        self.cards.sort_by_key(|c| std::cmp::Reverse((c.note.at, c.note.id)));
        self.cards.iter_mut().filter(|c| c.show.to > 0.0).enumerate().for_each(|(n, c)| c.y.to = STEP * n as f32);
        let most = (self.count() - self.plan().cards) as f32 * STEP;
        self.roll.to = self.roll.to.min(most);
    }
    fn count(&self) -> usize {
        self.cards.iter().filter(|c| c.show.to > 0.0).count()
    }
    /// Icons to load.
    pub fn wanted(&self) -> impl Iterator<Item = String> + '_ {
        self.cards.iter().filter(|c| !c.note.aumid.is_empty()).map(|c| icon_key(&c.note.aumid))
    }

    /// True once a calendar has been added.
    pub fn update_days(&mut self, d: Days) -> bool {
        let done = d.added > self.days.added;
        self.on.clear();
        for (n, e) in d.events.iter().enumerate() {
            // Something without an end must not fill the memory.
            for day in e.days().take(800) {
                self.on.entry(day).or_default().push(n);
            }
        }
        self.days = d;
        if done {
            self.link = fresh();
        }
        done
    }
    fn events(&self, day: i64) -> impl Iterator<Item = &Event> {
        self.on.get(&day).into_iter().flatten().map(|n| &self.days.events[*n])
    }

    /// Calendars come first, then as many notifications as there is room for.
    fn plan(&self) -> Plan {
        let all = self.events(self.pick).count();
        let (mut cards, mut events) = (self.count().min(3), all.min(4));
        loop {
            let notes = PAD + HEAD + if cards > 0 { STEP * cards as f32 } else if matches!(self.notes, Notes::Denied) { 44.0 } else { 28.0 };
            let watch = notes + SPACE;
            let month = watch + WATCH + SPACE;
            let list = month + MONTH + WEEK * weeks(self.month).1 as f32 + SPACE;
            let rows = if self.days.names.is_empty() { 40.0 } else if all == 0 { 26.0 } else { EVENT * events as f32 + if all > events { 20.0 } else { 0.0 } };
            let end = list + if self.days.names.is_empty() { 0.0 } else { HEAD } + rows + PAD;
            if self.room <= 0.0 || end <= self.room || cards <= 1 && events <= 1 {
                return Plan { cards, events, watch, month, list, end };
            }
            if cards > 1 && (cards > 2 || events < 3) || events <= 1 { cards -= 1 } else { events -= 1 }
        }
    }
    pub fn size(&self, page: bool) -> (f32, f32, f32) {
        if page {
            return (W, self.form() + 118.0 + 46.0, 24.0);
        }
        (W, self.plan().end, 26.0)
    }
    /// Top of the field on the page with the calendars.
    fn form(&self) -> f32 {
        50.0 + LINE * self.days.names.len() as f32
    }

    /// What lies on top of another button comes before it. Only what is in sight.
    pub fn buttons(&self, page: bool) -> Vec<(Act, [f32; 4])> {
        let mut v = vec![];
        if page {
            v.push((Act::Back, [8.0, 11.0, 28.0, 28.0]));
            v.extend((0..self.days.names.len()).map(|n| (Act::Remove(n), [W - 42.0, 50.0 + LINE * n as f32 + 4.0, 28.0, 28.0])));
            let y = self.form();
            v.push((Act::Focus, [PAD, y + 4.0, W - 2.0 * PAD, 34.0]));
            let w = (W - 2.0 * PAD - 16.0) / 3.0;
            v.extend((0..3).map(|n| (Act::Help(n), [PAD + (w + 8.0) * n as f32, y + 80.0, w, 30.0])));
            v.push((Act::Add, [PAD, y + 118.0, W - 2.0 * PAD, 34.0]));
            return v;
        }
        let p = self.plan();
        if self.count() > 0 {
            v.push((Act::Clear, [W - PAD - 112.0, PAD, 112.0, 26.0]));
        } else if matches!(self.notes, Notes::Denied) {
            v.push((Act::Allow, [W - PAD - 92.0, PAD + HEAD, 92.0, 32.0]));
        }
        for c in self.cards.iter().filter(|c| c.show.to > 0.0) {
            let y = PAD + HEAD + c.y.to - self.roll.to;
            if c.y.to - self.roll.to > -1.0 && c.y.to - self.roll.to < STEP * p.cards as f32 - 1.0 {
                v.push((Act::Drop(c.note.id), [W - PAD - 30.0, y + 5.0, 24.0, 24.0]));
                v.push((Act::Open(c.note.id), [PAD, y, W - 2.0 * PAD, CARD]));
            }
        }
        v.push((Act::Before, [W - PAD - 62.0, p.month, 28.0, 28.0]));
        v.push((Act::After, [W - PAD - 28.0, p.month, 28.0, 28.0]));
        v.push((Act::Now, [PAD, p.month, 200.0, 28.0]));
        let (from, n) = weeks(self.month);
        v.extend((0..n as i64 * 7).map(|k| (Act::Pick(from + k), [PAD + CELL * (k % 7) as f32, p.month + MONTH + WEEK * (k / 7) as f32, CELL, WEEK])));
        v.push((Act::Calendars, if self.days.names.is_empty() { [PAD, p.list + 2.0, W - 2.0 * PAD, 34.0] } else { [W - PAD - 28.0, p.list, 28.0, 28.0] }));
        v
    }

    fn go(&mut self, to: (i64, i64)) {
        let by = (to.0 * 12 + to.1) - (self.month.0 * 12 + self.month.1);
        if by != 0 {
            self.left = self.month;
            self.month = to;
            self.slide = Spring { x: by.signum() as f32, v: 0.0, to: 0.0 };
        }
    }
    /// A look at the month in sight, for events far away.
    fn look(&self) -> Then {
        Then::Order(Order::Look(day_of(self.month.0, self.month.1, 15)))
    }
    /// `x` is the pointer inside the panel.
    pub fn act(&mut self, a: Act, i: Option<&Ink>, x: f32) -> Then {
        self.typed = Some(Instant::now());
        match a {
            Act::Open(id) => {
                let Some(c) = self.cards.iter().find(|c| c.note.id == id) else { return Then::Nothing };
                if c.note.aumid.is_empty() {
                    return Then::Nothing;
                }
                return Then::Open(icon_key(&c.note.aumid));
            }
            Act::Drop(id) => {
                self.cards.iter_mut().filter(|c| c.note.id == id).for_each(|c| c.show.to = 0.0);
                self.order();
                return Then::Tell(Tell::Remove(id));
            }
            Act::Clear => {
                self.cards.iter_mut().for_each(|c| c.show.to = 0.0);
                self.order();
                return Then::Tell(Tell::Clear);
            }
            Act::Allow => return Then::Tell(Tell::Ask),
            Act::Before | Act::After => {
                self.go(step_month(self.month, if a == Act::After { 1 } else { -1 }));
                let (y, m, _) = date_of(self.today);
                self.pick = if (y, m) == self.month { self.today } else { day_of(self.month.0, self.month.1, 1) };
                return self.look();
            }
            Act::Now | Act::Pick(_) => {
                self.pick = if let Act::Pick(d) = a { d } else { self.today };
                let (y, m, _) = date_of(self.pick);
                self.go((y, m));
                return self.look();
            }
            Act::Calendars => return Then::Turn(true),
            Act::Back => {
                self.close();
                return Then::Turn(false);
            }
            Act::Remove(n) => return Then::Order(Order::Remove(n)),
            Act::Focus => {
                if let Some(i) = i {
                    let to = self.link.letter(i, x - PAD, W - 2.0 * PAD);
                    self.link.go(to, unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0);
                }
            }
            Act::Help(n) => return Then::Open(HELP[n].1.into()),
            Act::Add => {
                if !self.days.busy {
                    self.days.busy = true;
                    self.days.wrong = None;
                    return Then::Order(Order::Add(self.link.string()));
                }
            }
        }
        Then::Nothing
    }
    /// True if that changed the month.
    pub fn wheel(&mut self, up: bool, y: f32) -> Option<Then> {
        let p = self.plan();
        if y < p.watch {
            let most = (self.count() - p.cards) as f32 * STEP;
            self.roll.to = (self.roll.to + if up { -STEP } else { STEP }).clamp(0.0, most);
        } else if y >= p.month && y < p.list && self.slide.x.abs() < 0.3 {
            return Some(self.act(if up { Act::Before } else { Act::After }, None, 0.0));
        }
        None
    }
    pub fn character(&mut self, s: &str) {
        self.typed = Some(Instant::now());
        self.link.insert(s);
        self.days.wrong = None;
    }
    pub fn key(&mut self, h: HWND, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> Then {
        self.typed = Some(Instant::now());
        if k == VK_RETURN {
            return self.act(Act::Add, None, 0.0);
        }
        if self.link.key(h, k, ctrl, shift) {
            self.days.wrong = None;
        }
        Then::Nothing
    }

    pub fn step(&mut self, dt: f32, reduced: bool) -> bool {
        let before = self.cards.len();
        let mut moving = false;
        for s in self.cards.iter_mut().flat_map(|c| [&mut c.y, &mut c.show]).chain([&mut self.roll, &mut self.hand, &mut self.slide]) {
            if reduced {
                moving |= s.x != s.to;
                *s = Spring::at(s.to);
            }
        }
        if !reduced {
            for c in &mut self.cards {
                moving |= c.y.step(dt, 300.0, 30.0, 0.1);
                moving |= c.show.step(dt, 260.0, 30.0, 0.004);
            }
            moving |= self.roll.step(dt, 320.0, 34.0, 0.2);
            // Ticks a little past its place, like a real one.
            moving |= self.hand.step(dt, 900.0, 26.0, 0.01);
            moving |= self.slide.step(dt, 250.0, 30.0, 0.002);
        }
        self.cards.retain(|c| c.show.to > 0.0 || c.show.x > 0.01);
        moving || before != self.cards.len()
    }

    /// The icons of all cards, in their order.
    pub fn pictures(&self, make: impl Fn(&str, &Arc<Pixels>) -> Option<ID2D1Bitmap1>) -> Vec<Option<ID2D1Bitmap1>> {
        self.cards.iter().map(|c| self.icons.get(&icon_key(&c.note.aumid)).and_then(|p| make(&c.note.aumid, p))).collect()
    }
    #[cfg(feature = "shots")]
    pub fn samples() -> [Panel; 5] {
        let today = day_of(2026, 12, 29);
        let note = |id: u32, app: &str, title: &str, body: &str, h: i64, m: i64| Note { id, app: app.into(), aumid: app.into(), title: title.into(), body: body.into(), at: today * DAY + h * 60 + m };
        let ev = |day: i64, h: i64, m: i64, long: i64, title: &str, from: usize| Event { start: day * DAY + h * 60 + m, end: day * DAY + h * 60 + m + long, whole: long >= DAY, title: title.into(), place: if long == 60 { "Google Meet".into() } else { String::new() }, from };
        let events = vec![ev(today - 21, 9, 0, 30, "Zubár", 1), ev(today - 13, 9, 0, 60, "x", 0), ev(today - 13, 12, 0, 60, "x", 1), ev(today - 6, 0, 0, 3 * DAY, "Vianoce", 2), ev(today, 0, 0, DAY, "Voľno", 2), ev(today, 15, 30, 60, "Hovor s tímom Ultra Labs", 0), ev(today, 18, 0, 90, "Tréning", 1), ev(today + 2, 20, 0, 300, "Silvester", 1), ev(today + 3, 0, 0, DAY, "Nový rok", 2)];
        let mut full = Panel { sk: true, room: 0.0, ..Default::default() };
        full.time(today, 14, 8, 37);
        full.begin(today);
        full.update_notes(Notes::Ready(vec![note(4, "Discord", "Matej", "Ideš dnes večer hrať? Čakáme ťa o ôsmej na serveri", 14, 7), note(3, "Snapchat", "Nová správa", "Lucia ti poslala snap", 13, 52), note(2, "Windows", "Aktualizácia je pripravená", "Reštartuj počítač, keď sa ti to bude hodiť", 11, 30), note(1, "Steam", "Sťahovanie dokončené", "Counter-Strike 2", 9, 5)]));
        full.icons = ["Discord", "Snapchat", "Steam"].iter().enumerate().map(|(n, a)| (icon_key(a), Arc::new(crate::shots::app_icon(n + 3)))).collect();
        full.update_days(Days { names: vec!["Práca".into(), "Osobné".into(), "Sviatky na Slovensku".into()], events, ..Default::default() });
        let mut empty = Panel { sk: true, ..Default::default() };
        empty.time(today, 10, 9, 5);
        empty.begin(today);
        empty.notes = Notes::Ready(vec![]);
        let mut slide = Panel { notes: Notes::Denied, cards: vec![], ..full.clone() };
        slide.act(Act::After, None, 0.0);
        slide.slide.x = 0.45;
        let low = Panel { room: 640.0, ..full.clone() };
        let mut page = full.clone();
        page.days.wrong = Some(Wrong::Link);
        page.link.insert("http://calendar.example.com/private.ics");
        [full, empty, slide, low, page]
    }
}
pub fn icon_key(aumid: &str) -> String {
    format!("shell:AppsFolder\\{aumid}")
}

pub fn wait() -> Duration {
    Duration::from_millis(500)
}

fn clipped(i: &Ink, r: [f32; 4], f: impl FnOnce()) {
    unsafe {
        i.g.d2d.PushAxisAlignedClip(&D2D_RECT_F { left: r[0], top: r[1], right: r[0] + r[2], bottom: r[1] + r[3] }, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        f();
        i.g.d2d.PopAxisAlignedClip();
    }
}
/// Figures on places of the same width, so that nothing trembles as they change. Returns the end.
fn figures(i: &Ink, s: &str, x: f32, y: f32, size: f32, weight: i32, c: [f32; 3], a: f32) -> f32 {
    let wide = i.g.text_width("0", size, weight);
    let mut x = x;
    for ch in s.chars() {
        let w = if ch == ':' { wide * 0.52 } else { wide };
        // The colon stands in the middle of the figures, not on their line.
        let up = if ch == ':' { size * 0.07 } else { 0.0 };
        i.g.text(&ch.to_string(), [x - 6.0, y - up, w + 12.0, size * 1.3], size, weight, 0, c, a);
        x += w;
    }
    x
}
/// A hand from `back` behind the middle to `long`, `at` in turns.
fn hand(i: &Ink, m: (f32, f32), at: f32, back: f32, long: f32, w: f32, c: [f32; 3], a: f32) {
    let (s, k) = (at * std::f32::consts::TAU).sin_cos();
    let p = |along: f32, side: f32| (m.0 + s * along + k * side, m.1 - k * along + s * side);
    let h = w / 2.0;
    // Round ends.
    let mut v = vec![];
    for n in 0..=6 {
        let q = std::f32::consts::PI * n as f32 / 6.0;
        v.push(p(long - h + h * q.sin(), -h * q.cos()));
    }
    for n in 0..=6 {
        let q = std::f32::consts::PI * n as f32 / 6.0;
        v.push(p(-back + h - h * q.sin(), h * q.cos()));
    }
    i.g.poly(&v, 0.0, c, a);
}

fn watch(i: &Ink, m: &Panel, m_at: (f32, f32), r: f32, c: [f32; 3], a: f32) {
    i.g.piece([m_at.0 - r, m_at.1 - r, 2.0 * r, 2.0 * r], r, active(), 0.0, 0.0, a);
    for n in 0..12 {
        let big = n % 3 == 0;
        let (s, k) = (n as f32 / 12.0 * std::f32::consts::TAU).sin_cos();
        let d = r - 6.5;
        let z = if big { 1.5 } else { 0.9 };
        i.g.rrect([m_at.0 + s * d - z, m_at.1 - k * d - z, 2.0 * z, 2.0 * z], z, c, if big { 0.85 } else { 0.4 } * a);
    }
    let (h, min, s) = (m.now.0 as f32, m.now.1 as f32, m.now.2 as f32);
    hand(i, m_at, (h % 12.0 + min / 60.0) / 12.0, 0.0, r * 0.50, 3.4, c, 0.96 * a);
    hand(i, m_at, (min + s / 60.0) / 60.0, 0.0, r * 0.74, 2.6, c, 0.96 * a);
    hand(i, m_at, m.hand.x / 60.0, 8.0, r * 0.80, 1.3, active(), a);
    i.g.rrect([m_at.0 - 2.8, m_at.1 - 2.8, 5.6, 5.6], 2.8, active(), a);
}

fn month(k: &Kit, m: &Panel, of: (i64, i64), x: f32, top: f32, a: f32, feel: &impl Fn(Act) -> Feel) {
    let (i, c) = (k.i, k.c);
    let (from, n) = weeks(of);
    for d in 0..n as i64 * 7 {
        let day = from + d;
        let (y, mo, date) = date_of(day);
        let at = (x + PAD + CELL * ((d % 7) as f32 + 0.5), top + WEEK * ((d / 7) as f32 + 0.5));
        let inside = (y, mo) == of;
        let f = feel(Act::Pick(day));
        let dim = if inside { 1.0 } else { 0.34 };
        let (now, picked) = (day == m.today, day == m.pick && inside);
        let half = 13.5 - 1.5 * f.press.x;
        let ring = [at.0 - half, at.1 - half, 2.0 * half, 2.0 * half];
        let mine: Vec<usize> = m.events(day).map(|e| e.from).fold(vec![], |mut v, f| {
            if !v.contains(&f) && v.len() < 3 {
                v.push(f);
            }
            v
        });
        if now {
            i.g.rrect(ring, half, active(), dim * a);
        } else if !mine.is_empty() || f.hover.x > 0.0 {
            // A taken day is seen from afar.
            let taken = if mine.is_empty() { 0.0 } else { 0.10 };
            i.g.rrect(ring, half, c, (taken + 0.10 * f.hover.x) * dim * a);
        }
        if picked && !now {
            i.g.rrect_line([ring[0] + 0.7, ring[1] + 0.7, ring[2] - 1.4, ring[3] - 1.4], half - 0.7, 1.4, active(), a);
        }
        let text = if now { on_active() } else { c };
        let up = if mine.is_empty() { 0.0 } else { 2.5 };
        i.g.text(&date.to_string(), [at.0 - 16.0, at.1 - 9.0 - up, 32.0, 18.0], 12.5, if now || picked { 700 } else { 500 }, 0, text, if weekday(day) > 4 && !now { 0.7 } else { 0.95 } * dim * a);
        for (n, from) in mine.iter().enumerate() {
            let dx = (n as f32 - (mine.len() - 1) as f32 / 2.0) * 5.2;
            i.g.rrect([at.0 + dx - 1.9, at.1 + 5.6, 3.8, 3.8], 1.9, if now { on_active() } else { colour(*from) }, dim * a);
        }
    }
}

/// The panel, or with `page` the calendars.
pub fn draw(k: &Kit, m: &Panel, page: bool, pictures: &[Option<ID2D1Bitmap1>], feel: impl Fn(Act) -> Feel) {
    if page {
        return calendars(k, m, feel);
    }
    let t = |s: &'static str, e: &'static str| if m.sk { s } else { e };
    let (i, c, a) = (k.i, k.c, k.a);
    let (g, p, all) = (&i.g, m.plan(), m.buttons(false));
    let at = |act: Act| all.iter().find(|b| b.0 == act).map_or([0.0; 4], |b| b.1);
    let count = m.count();

    // Notifications.
    g.text(t("Oznámenia", "Notifications"), [PAD + 6.0, PAD, 160.0, 26.0], 14.0, 600, -1, c, a);
    if count > p.cards {
        let x = PAD + 14.0 + g.text_width(t("Oznámenia", "Notifications"), 14.0, 600);
        g.text(&count.to_string(), [x, PAD, 40.0, 26.0], 12.5, 500, -1, c, 0.55 * a);
    }
    let top = PAD + HEAD;
    if count > 0 {
        k.button(at(Act::Clear), t("Vymazať všetko", "Clear all"), &feel(Act::Clear));
    } else {
        let s = match m.notes {
            Notes::Waiting => t("Načítavam…", "Loading…"),
            Notes::Denied => t("Windows ich nedovolí čítať", "Windows does not let us read them"),
            Notes::Failed => t("Nepodarilo sa ich načítať", "They could not be read"),
            Notes::Ready(_) => t("Žiadne nové", "Nothing new"),
        };
        let denied = matches!(m.notes, Notes::Denied);
        g.text(s, [PAD + 6.0, top - 2.0, W - 2.0 * PAD - if denied { 106.0 } else { 12.0 }, if denied { 36.0 } else { 22.0 }], 12.5, 400, -1, c, 0.62 * a);
        if denied {
            k.button(at(Act::Allow), t("Povoliť", "Allow"), &feel(Act::Allow));
        }
    }
    let seen = STEP * p.cards as f32;
    for (n, card) in m.cards.iter().enumerate() {
        let y = card.y.x - m.roll.x;
        // Fades where the list goes on.
        let over = (-y).max(y + CARD - seen.max(CARD));
        let a = a * card.show.x.clamp(0.0, 1.0) * (1.0 - over / (CARD * 0.5)).clamp(0.0, 1.0);
        if a <= 0.004 {
            continue;
        }
        let (body, x) = (feel(Act::Open(card.note.id)), feel(Act::Drop(card.note.id)));
        // One that goes slides out to the right, a new one comes from there.
        let r = [PAD + 40.0 * (1.0 - card.show.x), top + y, W - 2.0 * PAD, CARD];
        let v = pressed(r, &body).within(k.view);
        i.view(v);
        let over = body.hover.x.max(x.hover.x).clamp(0.0, 1.0);
        g.piece(r, 16.0, active(), 0.0, over, a);
        let pic = [r[0] + 11.0, r[1] + 16.0, 32.0, 32.0];
        match pictures.get(n) {
            Some(Some(b)) => i.picture(b, pic, a),
            _ => {
                g.rrect(pic, 9.0, c, 0.12 * a);
                i.icon(icons::BELL, (pic[0] + 16.0, pic[1] + 16.0), 17.0, 1.7, c, 0.85 * a);
            }
        }
        let (left, room) = (r[0] + 53.0, r[2] - 53.0 - 12.0);
        g.text(&card.note.app, [left, r[1] + 7.0, room - 50.0, 15.0], 10.8, 500, -1, c, 0.6 * a);
        let d = card.note.at.div_euclid(DAY);
        let when = if d == m.today {
            clock(card.note.at)
        } else if d == m.today - 1 {
            t("včera", "yesterday").into()
        } else {
            let (_, mo, d) = date_of(d);
            if m.sk { format!("{d}. {mo}.") } else { format!("{d}/{mo}") }
        };
        g.text(&when, [r[0] + r[2] - 72.0, r[1] + 7.0, 60.0, 15.0], 10.8, 500, 1, c, 0.6 * (1.0 - over) * a);
        g.text(&card.note.title, [left, r[1] + 22.0, room, 17.0], 12.8, 600, -1, c, 0.97 * a);
        g.text(&card.note.body, [left, r[1] + 39.0, room, 17.0], 12.0, 400, -1, c, 0.78 * a);
        let q = at(Act::Drop(card.note.id));
        if over > 0.0 && q[2] > 0.0 {
            let mid = (q[0] + 12.0 + r[0] - PAD, r[1] + 17.0);
            g.rrect([mid.0 - 10.0, mid.1 - 10.0, 20.0, 20.0], 10.0, c, (0.12 + 0.14 * x.hover.x) * over * a);
            i.icon(icons::X, mid, 12.0, 1.8, c, 0.95 * over * a);
        }
        i.view(k.view);
    }

    // The watch.
    let line = |y: f32| g.rrect([PAD + 6.0, y, W - 2.0 * PAD - 12.0, 1.0], 0.5, c, 0.13 * a);
    line(p.watch - SPACE / 2.0);
    let mid = p.watch + WATCH / 2.0;
    watch(i, m, (PAD + 6.0 + 41.0, mid), 41.0, c, a);
    let x = PAD + 108.0;
    let end = figures(i, &format!("{:02}:{:02}", m.now.0, m.now.1), x, mid - 34.0, 38.0, 300, c, a);
    figures(i, &format!("{:02}", m.now.2), end + 8.0, mid - 13.5, 19.0, 400, active(), a);
    g.text(&long_date(m.today, m.sk), [x + 2.0, mid + 16.0, W - x - PAD, 18.0], 12.8, 500, -1, c, 0.72 * a);
    line(p.month - SPACE / 2.0);

    // The month; the one before slides out as the new one comes.
    let s = m.slide.x;
    let title = |of: (i64, i64), a: f32, dx: f32| {
        let n = of.1 as usize - 1;
        g.text(&format!("{} {}", if m.sk { MONTHS[n] } else { MONTHS_EN[n] }, of.0), [PAD + 6.0 + dx, p.month + 1.0, 190.0, 26.0], 14.0, 600, -1, c, a);
    };
    title(m.month, a * (1.0 - s.abs() * 1.6).clamp(0.0, 1.0), 14.0 * s);
    k.round(at(Act::Before), icons::CHEVRON_LEFT, &feel(Act::Before), false);
    k.round(at(Act::After), icons::CHEVRON_RIGHT, &feel(Act::After), false);
    for (n, d) in if m.sk { SHORT } else { SHORT_EN }.iter().enumerate() {
        g.text(d, [PAD + CELL * n as f32, p.month + 35.0, CELL, 18.0], 11.0, 500, 0, c, 0.5 * a);
    }
    let grid = p.month + MONTH;
    clipped(i, [2.0, grid - 1.0, W - 4.0, WEEK * weeks(m.month).1.max(if s != 0.0 { weeks(m.left).1 } else { 0 }) as f32 + 2.0], || {
        let still = |_: Act| Feel { press: Spring::at(0.0), on: Spring::at(0.0), hover: Spring::at(0.0) };
        if s.abs() > 0.002 {
            month(k, m, m.left, W * (s - s.signum()), grid, a * s.abs().min(1.0), &still);
            month(k, m, m.month, W * s, grid, a * (1.0 - s.abs()).clamp(0.0, 1.0), &still);
        } else {
            month(k, m, m.month, 0.0, grid, a, &feel);
        }
    });

    // What is on that day. It comes up from below as the month grows or shrinks.
    let y = p.list;
    if m.days.names.is_empty() {
        return k.button(at(Act::Calendars), t("Pridať kalendár", "Add a calendar"), &feel(Act::Calendars));
    }
    let head = match m.pick - m.today {
        0 => t("Dnes", "Today").into(),
        1 => t("Zajtra", "Tomorrow").into(),
        -1 => t("Včera", "Yesterday").into(),
        _ => long_date(m.pick, m.sk),
    };
    g.text(&head, [PAD + 6.0, y, 240.0, 28.0], 13.0, 600, -1, c, 0.95 * a);
    k.round(at(Act::Calendars), icons::CALENDAR, &feel(Act::Calendars), false);
    let y = y + HEAD;
    let all = m.events(m.pick).count();
    if all == 0 {
        return g.text(t("Žiadne udalosti", "No events"), [PAD + 6.0, y - 4.0, W - 40.0, 22.0], 12.5, 400, -1, c, 0.62 * a);
    }
    for (n, e) in m.events(m.pick).take(p.events).enumerate() {
        let y = y + EVENT * n as f32;
        g.rrect([PAD + 6.0, y + 2.0, 3.0, EVENT - 8.0], 1.5, colour(e.from), a);
        let when = if e.whole {
            t("Celý deň", "All day").into()
        } else {
            match (e.start.div_euclid(DAY) == m.pick, e.days().end() == &m.pick) {
                (true, true) if e.end > e.start => format!("{} – {}", clock(e.start), clock(e.end)),
                (true, _) => clock(e.start),
                (_, true) => format!("{} {}", t("do", "until"), clock(e.end)),
                _ => t("Celý deň", "All day").into(),
            }
        };
        let name = if e.title.is_empty() { t("Bez názvu", "No title") } else { &e.title };
        g.text(name, [PAD + 18.0, y - 1.0, W - 2.0 * PAD - 24.0, 17.0], 12.8, 600, -1, c, 0.95 * a);
        let below = if e.place.is_empty() { when } else { format!("{when} · {}", e.place) };
        g.text(&below, [PAD + 18.0, y + 15.0, W - 2.0 * PAD - 24.0, 15.0], 11.2, 400, -1, c, 0.66 * a);
    }
    if all > p.events {
        g.text(&more(all - p.events, m.sk), [PAD + 18.0, y + EVENT * p.events as f32 - 3.0, 240.0, 18.0], 11.2, 500, -1, c, 0.62 * a);
    }
}

fn calendars(k: &Kit, m: &Panel, feel: impl Fn(Act) -> Feel) {
    let t = |s: &'static str, e: &'static str| if m.sk { s } else { e };
    let (i, c, a, all) = (k.i, k.c, k.a, m.buttons(true));
    let g = &i.g;
    let at = |act: Act| all.iter().find(|b| b.0 == act).map_or([0.0; 4], |b| b.1);
    k.back(at(Act::Back), &feel(Act::Back));
    g.text(t("Kalendáre", "Calendars"), [42.0, 12.0, 220.0, 26.0], 14.0, 600, -1, c, a);
    for (n, name) in m.days.names.iter().enumerate() {
        let y = 50.0 + LINE * n as f32;
        g.rrect([PAD + 8.0, y + LINE / 2.0 - 5.0, 10.0, 10.0], 5.0, colour(n), a);
        g.text(name, [PAD + 28.0, y, W - 90.0, LINE], 12.8, 500, -1, c, 0.95 * a);
        k.round(at(Act::Remove(n)), icons::X, &feel(Act::Remove(n)), false);
    }
    let y = m.form();
    let caret = m.typed.is_none_or(|t| t.elapsed().as_millis() % 1000 < 500);
    m.link.draw(i, at(Act::Focus), t("Vlož súkromný odkaz iCal (https://…)", "Paste the private iCal link (https://…)"), field::Look { ink: c, tint: active(), a, focus: true, wrong: m.days.wrong.is_some(), caret });
    let (s, red) = match m.days.wrong {
        Some(Wrong::Link) => (t("Toto nie je odkaz začínajúci na https:// alebo webcal://", "The link has to begin with https:// or webcal://"), true),
        Some(Wrong::Twice) => (t("Tento kalendár tu už máš", "You already have this calendar"), true),
        Some(Wrong::NoAnswer) => (t("Kalendár sa nepodarilo stiahnuť, skontroluj odkaz", "It could not be downloaded, check the link"), true),
        Some(Wrong::NoCalendar) => (t("Pod odkazom nie je kalendár, treba ten na iCal", "There is no calendar there, use the iCal link"), true),
        None => (t("Kde odkaz nájdeš:", "Where to find the link:"), false),
    };
    g.text(s, [PAD + 6.0, y + 48.0, W - 2.0 * PAD - 12.0, 22.0], 11.8, 500, -1, if red { mix(c, field::RED, 0.7) } else { c }, if red { 1.0 } else { 0.62 } * a);
    for (n, h) in HELP.iter().enumerate() {
        k.button(at(Act::Help(n)), h.0, &feel(Act::Help(n)));
    }
    k.main_button(at(Act::Add), if m.days.busy { t("Sťahujem…", "Downloading…") } else { t("Pridať kalendár", "Add calendar") }, &feel(Act::Add));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(notes: usize, events: usize, room: f32) -> Panel {
        let mut p = Panel { room, ..Default::default() };
        p.begin(day_of(2026, 8, 5));
        p.update_notes(Notes::Ready((0..notes as u32).map(|id| Note { id, at: id as i64, ..Default::default() }).collect()));
        let e = Event { start: p.today * DAY + 600, end: p.today * DAY + 660, ..Default::default() };
        p.update_days(Days { names: vec!["a".into()], events: vec![e; events], ..Default::default() });
        p
    }

    #[test]
    fn fits_and_buttons_lie_inside() {
        // August 2026 has six weeks.
        for (notes, events, room) in [(0, 0, 0.0), (9, 9, 0.0), (9, 9, 620.0), (1, 2, 620.0), (9, 0, 700.0)] {
            let p = panel(notes, events, room);
            let (w, h, _) = p.size(false);
            assert!(room == 0.0 || h <= room, "{notes} {events}: {h} > {room}");
            for page in [false, true] {
                let (w2, h2, _) = p.size(page);
                assert!(w == w2 && p.buttons(page).iter().all(|(_, r)| r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= w2 && r[1] + r[3] <= h2));
            }
        }
    }

    #[test]
    fn months() {
        assert_eq!(weeks((2026, 12)), (day_of(2026, 11, 30), 5));
        assert_eq!((weeks((2026, 8)).1, weeks((2027, 2)).1), (6, 4));
        assert_eq!((step_month((2026, 12), 1), step_month((2026, 1), -1)), ((2027, 1), (2025, 12)));
        assert_eq!(long_date(day_of(2026, 12, 29), true), "Utorok 29. decembra");
        let mut p = panel(0, 1, 0.0);
        p.act(Act::After, None, 0.0);
        assert_eq!((p.month, p.pick), ((2026, 9), day_of(2026, 9, 1)));
        p.act(Act::Now, None, 0.0);
        assert_eq!((p.month, p.pick), ((2026, 8), p.today));
    }

    #[test]
    fn dropped_notes_stay_away() {
        let mut p = panel(5, 0, 0.0);
        p.wheel(false, 60.0);
        p.wheel(false, 60.0);
        p.wheel(false, 60.0);
        assert_eq!(p.roll.to, 2.0 * STEP);
        assert!(matches!(p.act(Act::Drop(4), None, 0.0), Then::Tell(Tell::Remove(4))));
        assert_eq!((p.count(), p.roll.to), (4, STEP));
        // Windows still names it for a moment.
        let list = |n: std::ops::Range<u32>| Notes::Ready(n.map(|id| Note { id, at: id as i64, ..Default::default() }).collect());
        p.update_notes(list(0..5));
        assert_eq!(p.count(), 4);
        p.step(0.0, true);
        p.update_notes(list(0..4));
        assert_eq!((p.count(), p.cards.len(), p.cards[0].note.id), (4, 4, 3));
    }

    #[test]
    fn the_hand_goes_on_through_the_top() {
        let mut p = panel(0, 0, 0.0);
        p.time(p.today, 1, 0, 59);
        p.time(p.today, 1, 1, 0);
        assert_eq!((p.hand.x, p.hand.to), (-1.0, 0.0));
        // Opened later, it is simply there.
        p.time(p.today, 1, 1, 30);
        assert_eq!(p.hand.x, 30.0);
    }
}
