//! The VPN page of the control center: the list, and the form for a new or stored VPN.
use crate::{controls::*, draw::*, field::{self, Field, RED}, icons};
use std::{collections::HashMap, time::{Duration, Instant}};
use ultra_vpn::{client::{self, View as State}, model::{Draft, Field as Name, Other, Phase, Reach, Trouble, EVERYTHING}};
use windows::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::*};

pub const W: f32 = 340.0;
const HEAD: f32 = 48.0;
const ROW: f32 = 46.0;
const LINE: f32 = 38.0;
/// Left end of the boxes in the form.
const BOX: f32 = 118.0;
const FOOT: f32 = 52.0;
/// Lines of the list in sight; the wheel shows the others.
const MOST: usize = 7;
/// Between the connected VPNs and the others.
const GAP: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    /// To the list, or out of it.
    Back,
    Add,
    Row(usize),
    /// The arrow of a line: our VPN to edit, or the program another one belongs to.
    Edit(usize),
    Windows,
    /// Removes the service, the driver and all stored VPNs, after a second click.
    Clean,
    Focus(usize),
    Copy,
    /// The user has a private key already.
    Own,
    All,
    More,
    Save,
    Remove,
}
/// What the bar has to do after a click or a key.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Then {
    Nothing,
    /// The page has another size or needs the keyboard now.
    Reopen,
    Control,
    Windows,
    /// Another program comes to the front.
    Close,
}

const FIELDS: [Name; 10] = [Name::Name, Name::Endpoint, Name::ServerKey, Name::Address, Name::PrivateKey, Name::Dns, Name::Allowed, Name::Preshared, Name::Keepalive, Name::Mtu];

#[derive(Clone, PartialEq, Debug)]
struct Form {
    id: String,
    fields: [Field; 10],
    /// Given to the server. Of the new key, or of the stored one.
    public: String,
    /// The field for a private key is open.
    own: bool,
    /// The stored VPN has a shared key, which is not shown.
    shared: bool,
    all: bool,
    more: bool,
    focus: usize,
    wrong: Vec<Name>,
    copied: Option<Instant>,
    /// Asked once whether to remove it.
    sure: bool,
    /// Saved forms before this one was sent.
    sent: Option<u32>,
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Menu {
    pub sk: bool,
    pub state: State,
    form: Option<Form>,
    /// First line in sight.
    from: usize,
    /// Height the page may take; 0 while it is not known.
    pub room: f32,
    /// How far the form is rolled up, for when it is higher than that.
    roll: Roll,
    /// Asked once whether to remove everything.
    clean: bool,
    typed: Option<Instant>,
    /// What is known of other programs' VPNs is from now, which it is only while a menu follows them.
    fresh: bool,
    left: Option<Instant>,
    places: Places,
}
/// Where the lines lie just now, by their VPN, and the lower end of the box around the connected
/// ones. Only what is drawn follows this, the mouse finds a line at its final place.
#[derive(Clone, Default, Debug)]
struct Places {
    rows: HashMap<String, Spring>,
    /// 0 without a box.
    box_h: Option<Spring>,
}
impl PartialEq for Places {
    fn eq(&self, _: &Places) -> bool {
        true
    }
}
/// How long that still counts after the menu is gone; by then the network has been read again.
const COUNTS: Duration = Duration::from_secs(6);

#[derive(Clone, Copy, Debug)]
struct Roll(Spring);
impl Default for Roll {
    fn default() -> Self {
        Roll(Spring::at(0.0))
    }
}
impl PartialEq for Roll {
    fn eq(&self, o: &Roll) -> bool {
        self.0.to == o.0.to
    }
}

/// The lines of the form from top to bottom.
#[derive(Clone, Copy, PartialEq)]
enum Line {
    Text(usize),
    Public,
    All,
    More,
}
impl Form {
    fn new(d: &Draft, public: String) -> Form {
        let all = d.allowed == EVERYTHING || d.allowed == "0.0.0.0/0";
        let mut fields = [&d.name, &d.endpoint, &d.server_key, &d.address, &*d.private_key, &d.dns, &d.allowed, &*d.preshared, &d.keepalive, &d.mtu].map(|s| Field::new(s));
        for (f, n) in fields.iter_mut().zip(FIELDS) {
            f.secret = matches!(n, Name::PrivateKey | Name::Preshared);
        }
        if all {
            fields[6] = Field::default();
        }
        Form { id: d.id.clone(), fields, public, own: false, shared: false, all, more: false, focus: 0, wrong: vec![], copied: None, sure: false, sent: None }
    }
    fn lines(&self) -> Vec<Line> {
        let mut v: Vec<Line> = (0..4).map(Line::Text).collect();
        v.push(if self.own { Line::Text(4) } else { Line::Public });
        v.extend([Line::Text(5), Line::All]);
        if !self.all {
            v.push(Line::Text(6));
        }
        v.push(Line::More);
        if self.more {
            v.extend((7..10).map(Line::Text));
        }
        v
    }
    fn draft(&self) -> Draft {
        let s = |n: usize| self.fields[n].string();
        Draft { id: self.id.clone(), name: s(0), endpoint: s(1), server_key: s(2), address: s(3), private_key: s(4).into(), dns: s(5), allowed: if self.all { EVERYTHING.into() } else { s(6) }, preshared: s(7).into(), keepalive: s(8), mtu: s(9) }
    }
    /// Opens what is hidden and goes to the first wrong field.
    fn point(&mut self, wrong: Vec<Name>) {
        self.own |= wrong.contains(&Name::PrivateKey);
        self.more |= wrong.iter().any(|w| matches!(w, Name::Preshared | Name::Keepalive | Name::Mtu));
        let first = self.lines().into_iter().find_map(|l| match l {
            Line::Text(n) if wrong.contains(&FIELDS[n]) => Some(n),
            _ => None,
        });
        if let Some(n) = first {
            self.focus = n;
        }
        self.wrong = wrong;
    }
    fn next(&mut self, back: bool) {
        let v: Vec<usize> = self.lines().into_iter().filter_map(|l| if let Line::Text(n) = l { Some(n) } else { None }).collect();
        let at = v.iter().position(|n| *n == self.focus).unwrap_or(0);
        self.focus = v[(at + if back { v.len() - 1 } else { 1 }) % v.len()];
        self.fields[self.focus].all();
    }
}

impl Menu {
    pub fn new(sk: bool) -> Menu {
        Menu { sk, ..Default::default() }
    }
    /// Pages for the review pictures.
    #[cfg(feature = "shots")]
    pub fn samples() -> [Menu; 5] {
        use ultra_vpn::model::{Active, App, Summary};
        let p = |id: &str, name: &str, end: &str| Summary { id: id.into(), name: name.into(), endpoint: end.into(), public_key: "loVSWh+3DIMR6Le2LYzsBTXuiv7/lp2q7VKm1nvmXQY=".into(), server_key: "bAcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=".into(), address: "10.8.0.3/32".into(), dns: "10.8.0.1".into(), allowed: "10.8.0.0/24, 192.168.1.0/24".into(), keepalive: 25, ..Default::default() };
        let other = |app, name: &str, reach, s: Option<u64>| Other { app, id: name.into(), name: name.into(), reach, phase: s.map(|_| Phase::Connected), seconds: s };
        let list = State { known: true, installed: true, profiles: vec![p("a", "Domov", "vpn.example.com:51820"), p("b", "Ultra Labs", "185.12.44.7:51820")], active: Some(Active { id: "a".into(), phase: Phase::Connected, seconds: 4000, received: 1_240_000_000, sent: 86_000_000 }), others: vec![other(App::WireGuard, "Praca", Reach::Full, Some(93_000)), other(App::WireGuard, "Berlin", Reach::Full, None), other(App::OpenVpn, "klient-ba", Reach::Full, None), other(App::Windows, "Kancelária", Reach::Full, None), other(App::OpenVpnConnect, "OpenVPN Connect", Reach::Open, None)], ..Default::default() };
        let locked = State { others: vec![other(App::WireGuard, "WireGuard", Reach::Ask, None)], ..Default::default() };
        let menu = |state: State| Menu { sk: true, fresh: true, state, ..Default::default() };
        let (mut new, mut edit) = (menu(State::default()), menu(list.clone()));
        new.act(Act::Add, None, HWND::default(), 0.0);
        new.character("Domov");
        new.act(Act::Save, None, HWND::default(), 0.0);
        edit.state.trouble = Some(Trouble::Silent);
        edit.act(Act::Edit(0), None, HWND::default(), 0.0);
        edit.act(Act::More, None, HWND::default(), 0.0);
        let mut small = Menu { room: 420.0, ..edit.clone() };
        small.reveal();
        small.step(0.0, true);
        [menu(list), menu(locked), new, edit, small]
    }
    /// The page came into sight or went out of it.
    pub fn rest(&mut self, seen: bool) {
        self.clean = false;
        self.left = (!seen).then(Instant::now);
    }
    /// Until the others are out of date.
    pub fn ages(&self) -> Option<Duration> {
        self.left.filter(|_| self.fresh).map(|t| COUNTS.saturating_sub(t.elapsed()))
    }
    pub fn age(&mut self) {
        self.fresh = false;
    }
    /// A VPN of another program that is on, as long as that is from now.
    fn foreign(&self) -> Option<&Other> {
        self.state.other().filter(|_| self.fresh)
    }
    pub fn typing(&self) -> bool {
        self.form.is_some()
    }
    /// How long until the picture changes by itself.
    pub fn wait(&self) -> Option<Duration> {
        self.form.is_some().then_some(Duration::from_millis(500))
    }
    fn all(&self) -> usize {
        self.state.profiles.len() + self.state.others.len()
    }
    fn count(&self) -> usize {
        let most = if self.room > 0.0 { ((self.room - self.top() - self.gap() - FOOT) / ROW).max(1.0) as usize } else { MOST };
        self.all().min(MOST).min(most)
    }
    /// Really connected, not only on the way: a line moves once it is there, not under the click.
    fn up(&self, n: usize) -> bool {
        let phase = match self.state.profiles.get(n) {
            Some(p) => self.state.active.as_ref().filter(|a| a.id == p.id).map(|a| a.phase),
            None => self.other(n).and_then(|o| o.phase),
        };
        phase.is_some_and(|p| p != Phase::Connecting)
    }
    fn gap(&self) -> f32 {
        let up = (0..self.all()).filter(|n| self.up(*n)).count();
        if up > 0 && up < self.all() { GAP } else { 0.0 }
    }
    /// The VPNs in sight from top to bottom, the connected ones first, and where each line begins.
    fn sight(&self) -> Vec<(usize, f32)> {
        let mut all: Vec<usize> = (0..self.all()).collect();
        all.sort_by_key(|n| !self.up(*n));
        all[self.rows()].iter().enumerate().map(|(at, n)| (*n, ROW * at as f32 + if self.up(*n) { 0.0 } else { self.gap() })).collect()
    }
    fn tag(&self, n: usize) -> String {
        match (self.state.profiles.get(n), self.other(n)) {
            (Some(p), _) => p.id.clone(),
            (_, Some(o)) => format!("{:?} {}", o.app, o.id),
            _ => String::new(),
        }
    }
    /// A VPN is on its way, but not there yet.
    pub fn joining(&self) -> bool {
        self.state.active.as_ref().map(|a| a.phase).or_else(|| self.foreign()?.phase) == Some(Phase::Connecting)
    }
    /// Lets the lines glide to their places.
    fn glide(&mut self, dt: f32, reduced: bool) -> bool {
        let now = self.sight();
        let end = now.iter().filter(|(n, _)| self.up(*n)).map(|(_, y)| y + ROW - 2.0).fold(0.0, f32::max);
        let want: Vec<_> = now.into_iter().map(|(n, y)| (self.tag(n), y)).collect();
        // Out of sight, or after the wheel, everything is simply in its place.
        let still = reduced || self.left.is_some() || self.form.is_some();
        let p = &mut self.places;
        p.rows.retain(|k, _| want.iter().any(|w| w.0 == *k));
        let mut moving = false;
        let box_h = p.box_h.get_or_insert(Spring::at(end));
        let rows = &mut p.rows;
        for (key, y) in want {
            let s = rows.entry(key).or_insert(Spring::at(y));
            s.to = y;
            if still { *s = Spring::at(y) } else { moving |= s.step(dt, 210.0, 25.0, 0.1) }
        }
        box_h.to = end;
        if still { *box_h = Spring::at(end) } else { moving |= box_h.step(dt, 210.0, 25.0, 0.1) }
        moving
    }
    /// The lines in sight.
    fn rows(&self) -> std::ops::Range<usize> {
        let from = self.from.min(self.all() - self.count());
        from..from + self.count()
    }
    /// Ours come first.
    fn other(&self, n: usize) -> Option<&Other> {
        self.state.others.get(n.checked_sub(self.state.profiles.len())?)
    }
    /// Up is positive, as Windows counts.
    pub fn wheel(&mut self, up: bool) {
        if self.form.is_some() {
            return self.roll_to(self.roll.0.to + if up { -1.5 * LINE } else { 1.5 * LINE });
        }
        let r = self.rows();
        self.places = Places::default();
        self.from = if up { r.start.saturating_sub(1) } else { (r.start + 1).min(self.all() - r.len()) };
    }
    fn top(&self) -> f32 {
        HEAD + if self.note().is_some() { 44.0 } else { 0.0 }
    }
    /// Height of all lines of the form, and of those in sight.
    fn long(&self) -> (f32, f32) {
        let all = self.form.as_ref().map_or(0.0, |f| LINE * f.lines().len() as f32);
        let room = if self.room > 0.0 { self.room - self.top() - FOOT } else { all };
        (all, all.min(room.max(2.0 * LINE)))
    }
    fn roll_to(&mut self, y: f32) {
        let (all, seen) = self.long();
        self.roll.0.to = y.clamp(0.0, all - seen);
    }
    /// Rolls the line with the caret into sight.
    fn reveal(&mut self) {
        let Some(f) = &self.form else { return };
        let y = f.lines().iter().position(|l| *l == Line::Text(f.focus)).unwrap_or(0) as f32 * LINE;
        let (_, seen) = self.long();
        // With a bit of the next line, so that one sees there is more.
        self.roll_to(self.roll.0.to.min(y - LINE * 0.6).max(y + 1.6 * LINE - seen));
    }
    /// Advances the rolling; true while it moves.
    pub fn step(&mut self, dt: f32, reduced: bool) -> bool {
        self.glide(dt, reduced) | self.roll(dt, reduced)
    }
    fn roll(&mut self, dt: f32, reduced: bool) -> bool {
        let (all, seen) = self.long();
        let s = &mut self.roll.0;
        s.to = s.to.clamp(0.0, all - seen);
        if reduced {
            let moved = s.x != s.to;
            *s = Spring::at(s.to);
            return moved;
        }
        s.step(dt, 320.0, 34.0, 0.2)
    }
    /// How much of a line `y` from the top of the form is in sight; it fades at the edges.
    fn seen(&self, y: f32) -> f32 {
        let over = (-y).max(y + LINE - self.long().1);
        (1.0 - over / (LINE * 0.6)).clamp(0.0, 1.0)
    }
    pub fn on(&self) -> bool {
        self.state.on() || self.foreign().is_some()
    }
    pub fn lit(&self, a: Act) -> bool {
        match a {
            Act::Row(n) => match self.state.profiles.get(n) {
                Some(p) => self.state.active.as_ref().is_some_and(|a| a.id == p.id),
                None => self.other(n).is_some_and(|o| o.phase.is_some()),
            },
            Act::All => self.form.as_ref().is_some_and(|f| f.all),
            _ => false,
        }
    }
    /// What the tile says while a VPN we can name is on.
    pub fn tile(&self) -> Option<String> {
        let (name, phase, s) = match (&self.state.active, self.foreign()) {
            (Some(a), _) => (self.state.name().unwrap_or("VPN"), a.phase, a.seconds),
            (_, Some(o)) => (o.name.as_str(), o.phase?, 0),
            _ => return None,
        };
        Some(if phase == Phase::Connected { name.into() } else { status(phase, Some(s), self.sk) })
    }
    fn note(&self) -> Option<String> {
        self.state.trouble.as_ref().and_then(|t| trouble(t, self.sk))
    }
    pub fn size(&self) -> (f32, f32, f32) {
        let note = if self.note().is_some() { 44.0 } else { 0.0 };
        let h = match &self.form {
            Some(_) => HEAD + note + self.long().1 + FOOT,
            None if self.count() == 0 => HEAD + note + 96.0 + FOOT,
            None => HEAD + note + ROW * self.count() as f32 + self.gap() + FOOT,
        };
        (W, h, 24.0)
    }
    /// What lies on top of another button comes before it. Only what is in sight.
    pub fn buttons(&self) -> Vec<(Act, [f32; 4])> {
        let mut v = self.places();
        if self.form.is_some() {
            let (a, b) = (self.top(), self.top() + self.long().1);
            v.retain(|(act, r)| matches!(act, Act::Back | Act::Save | Act::Remove) || (a..=b).contains(&(r[1] + r[3] / 2.0)));
        }
        v
    }
    fn places(&self) -> Vec<(Act, [f32; 4])> {
        let h = self.size().1;
        let top = self.top();
        let mut v = vec![(Act::Back, [8.0, 11.0, 28.0, 28.0])];
        let half = (W - 32.0) / 2.0;
        match &self.form {
            None => {
                v.push((Act::Add, if self.count() == 0 { [12.0, h - 46.0, half, 34.0] } else { [W - 40.0, 11.0, 28.0, 28.0] }));
                let (left, right, whole) = ([12.0, h - 46.0, half, 34.0], [20.0 + half, h - 46.0, half, 34.0], [12.0, h - 46.0, W - 24.0, 34.0]);
                // An empty list has the button to add in the left place.
                match (self.count() == 0, self.state.installed) {
                    (true, true) => v.push((Act::Clean, right)),
                    (true, false) => v.push((Act::Windows, right)),
                    (_, true) => v.extend([(Act::Windows, left), (Act::Clean, right)]),
                    _ => v.push((Act::Windows, whole)),
                }
                for (n, y) in self.sight() {
                    let y = top + y;
                    if self.other(n).is_none_or(|o| o.reach == Reach::Full) {
                        v.push((Act::Edit(n), [W - 44.0, y, 36.0, ROW - 2.0]));
                    }
                    v.push((Act::Row(n), [8.0, y, W - 16.0, ROW - 2.0]));
                }
            }
            Some(f) => {
                for (n, l) in f.lines().into_iter().enumerate() {
                    let y = top + LINE * n as f32 - self.roll.0.x;
                    match l {
                        Line::Text(4) => v.extend([(Act::Own, [W - 40.0, y + 4.0, 28.0, 30.0]), (Act::Focus(4), [BOX, y + 4.0, W - BOX - 46.0, 30.0])]),
                        Line::Text(n) => v.push((Act::Focus(n), [BOX, y + 4.0, W - BOX - 14.0, 30.0])),
                        Line::Public => v.extend([(Act::Own, [W - 40.0, y + 4.0, 28.0, 30.0]), (Act::Copy, [BOX, y + 4.0, W - BOX - 46.0, 30.0])]),
                        Line::All => v.push((Act::All, [W - 58.0, y + 6.0, 44.0, 26.0])),
                        Line::More => v.push((Act::More, [8.0, y + 4.0, 110.0, 30.0])),
                    }
                }
                if f.id.is_empty() {
                    v.push((Act::Save, [12.0, h - 46.0, W - 24.0, 34.0]));
                } else {
                    v.extend([(Act::Remove, [12.0, h - 46.0, half, 34.0]), (Act::Save, [20.0 + half, h - 46.0, half, 34.0])]);
                }
            }
        }
        v
    }

    /// A new picture from the client. `Reopen` when the page has changed its size.
    pub fn update(&mut self, s: State) -> Then {
        let old = self.size();
        self.state = s;
        self.fresh = self.left.is_none_or(|t| t.elapsed() < COUNTS);
        if let Some(f) = &mut self.form {
            if f.sent.is_some_and(|n| self.state.saved > n) {
                self.form = None;
                return Then::Reopen;
            }
            if !self.state.busy {
                f.sent = None;
            }
            if let Some(Trouble::Form(w)) = &self.state.trouble {
                f.point(w.clone());
                self.reveal();
            }
        }
        if old == self.size() { Then::Nothing } else { Then::Reopen }
    }
    /// `x` is the pointer inside the page.
    pub fn act(&mut self, a: Act, i: Option<&Ink>, h: HWND, x: f32) -> Then {
        self.typed = Some(Instant::now());
        let clean = std::mem::take(&mut self.clean);
        if a == Act::Clean {
            if clean {
                client::uninstall();
                self.state = client::view();
            }
            self.clean = !clean;
            return Then::Reopen;
        }
        if let Act::Row(n) | Act::Edit(n) = a {
            if let Some(o) = self.other(n).cloned() {
                if matches!(a, Act::Edit(_)) { client::show_other(&o) } else { client::switch_other(&o) }
                if matches!(a, Act::Edit(_)) || o.reach == Reach::Open {
                    return Then::Close;
                }
                self.state = client::view();
                return Then::Reopen;
            }
        }
        let known = |n: usize| self.state.profiles.get(n);
        match (a, &mut self.form) {
            (Act::Back, None) => return Then::Control,
            (Act::Windows, _) => return Then::Windows,
            (Act::Back, _) => {
                self.form = None;
                client::clear_trouble();
                self.state.trouble = None;
            }
            (Act::Add, _) => {
                let d = Draft::fresh();
                self.form = Some(Form::new(&d, d.public_key().unwrap_or_default()));
                self.roll = Roll::default();
            }
            (Act::Edit(n), _) => {
                let Some(p) = known(n) else { return Then::Nothing };
                let shared = p.has_preshared;
                self.form = Some(Form { shared, ..Form::new(&Draft::edit(p), p.public_key.clone()) });
                self.roll = Roll::default();
            }
            (Act::Row(n), _) => {
                let Some(p) = known(n) else { return Then::Nothing };
                if self.state.active.as_ref().is_some_and(|a| a.id == p.id) { client::disconnect() } else { client::connect(&p.id) }
                self.state.trouble = None;
            }
            (Act::Clean, _) | (_, None) => return Then::Nothing,
            (Act::Focus(n), Some(f)) => {
                f.focus = n;
                if let Some(i) = i {
                    let r = self.buttons().into_iter().find(|b| b.0 == a).map_or([0.0; 4], |b| b.1);
                    let f = self.form.as_mut().unwrap();
                    let to = f.fields[n].letter(i, x - r[0], r[2]);
                    f.fields[n].go(to, unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0);
                }
                return Then::Nothing;
            }
            (Act::Copy, Some(f)) => {
                if field::copy(h, &f.public) {
                    f.copied = Some(Instant::now());
                }
                return Then::Nothing;
            }
            (Act::Own, Some(f)) => {
                f.own = !f.own;
                // Another key than the one shown must be typed on purpose, and going back makes a new one.
                let d = Draft::fresh();
                let new = f.id.is_empty() && !f.own;
                f.fields[4] = Field::new(if new { &d.private_key } else { "" });
                f.fields[4].secret = true;
                if new {
                    f.public = d.public_key().unwrap_or_default();
                }
                f.focus = if f.own { 4 } else { 0 };
                f.wrong.retain(|w| *w != Name::PrivateKey);
            }
            (Act::All, Some(f)) => {
                f.all = !f.all;
                f.focus = if f.all { 0 } else { 6 };
            }
            (Act::More, Some(f)) => {
                f.more = !f.more;
                f.focus = if f.more { 7 } else { 0 };
            }
            (Act::Save, Some(f)) => {
                if f.sent.is_some() {
                    return Then::Nothing;
                }
                let d = f.draft();
                // Here first, so that a mistake does not ask for administrator rights. A stored key is known to the service only.
                let mut wrong = d.check(None).err().unwrap_or_default();
                if !d.id.is_empty() && d.private_key.is_empty() && !f.own {
                    wrong.retain(|w| *w != Name::PrivateKey);
                }
                f.point(wrong);
                if f.wrong.is_empty() {
                    f.sent = Some(self.state.saved);
                    self.state.trouble = None;
                    client::save(d);
                }
            }
            (Act::Remove, Some(f)) => {
                if !std::mem::replace(&mut f.sure, true) {
                    return Then::Nothing;
                }
                client::remove(&f.id);
                self.form = None;
            }
        }
        if matches!(a, Act::Own | Act::All | Act::More | Act::Save) {
            self.reveal();
        }
        Then::Reopen
    }
    pub fn character(&mut self, s: &str) {
        self.typed = Some(Instant::now());
        if let Some(f) = &mut self.form {
            f.fields[f.focus].insert(s);
            f.wrong.retain(|w| *w != FIELDS[f.focus]);
            f.sure = false;
        }
        self.reveal();
    }
    pub fn key(&mut self, h: HWND, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> Then {
        self.typed = Some(Instant::now());
        let Some(f) = &mut self.form else { return Then::Nothing };
        match k {
            VK_RETURN => return self.act(Act::Save, None, h, 0.0),
            VK_TAB | VK_DOWN | VK_UP => f.next(k == VK_UP || k == VK_TAB && shift),
            _ => {
                if f.fields[f.focus].key(h, k, ctrl, shift) {
                    f.wrong.retain(|w| *w != FIELDS[f.focus]);
                }
            }
        }
        self.reveal();
        Then::Nothing
    }
}

fn trouble(t: &Trouble, sk: bool) -> Option<String> {
    let s = |a: &str, b: &str| Some(if sk { a } else { b }.to_string());
    match t {
        Trouble::Refused => s("Bez povolenia správcu sa VPN nedá nastaviť.", "The VPN needs an administrator's permission."),
        Trouble::Service(e) => s(&format!("Služba VPN sa nespustila. {e}"), &format!("The VPN service did not start. {e}")),
        Trouble::Form(_) => None,
        Trouble::Name => s("Server sa nenašiel. Skontroluj jeho adresu.", "Server not found. Check its address."),
        Trouble::Silent => s("Server neodpovedá, internet ide zas bez VPN. Skontroluj adresu, port a kľúče.", "No answer, so you are back online without the VPN. Check address, port and keys."),
        Trouble::Tunnel(e) => s(&format!("Windows tunel nevytvoril. {e}"), &format!("Windows could not create the tunnel. {e}")),
        Trouble::Storage(e) => s(&format!("VPN sa nepodarilo uložiť. {e}"), &format!("The VPN could not be saved. {e}")),
        Trouble::Other(n) => s(&format!("VPN {n} sa nezapla. Pomôcť môže reštart počítača."), &format!("The VPN {n} did not start. Restarting the computer may help.")),
        Trouble::Dial(e) => s(&format!("Windows VPN nepripojil. {e}"), &format!("Windows could not connect. {e}")),
        Trouble::Missing => s("Táto VPN už neexistuje.", "This VPN no longer exists."),
    }
}
pub fn bytes(n: u64, sk: bool) -> String {
    let (mut v, mut u) = (n as f64, 0);
    while v >= 999.5 && u < 4 {
        v /= 1000.0;
        u += 1;
    }
    let s = if u < 2 || v >= 9.95 { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{} {}", if sk { s.replace('.', ",") } else { s }, ["B", "kB", "MB", "GB", "TB"][u])
}
/// State of a VPN that is on, for its line and the tile.
pub fn status(phase: Phase, seconds: Option<u64>, sk: bool) -> String {
    let s = |a: &str, b: &str| if sk { a } else { b }.to_string();
    match phase {
        Phase::Connecting => s("Pripájam…", "Connecting…"),
        Phase::Stalled => s("Server neodpovedá", "No answer from the server"),
        Phase::Connected => match seconds.unwrap_or(0) / 60 {
            0 => s("Pripojené", "Connected"),
            m if m < 60 => format!("{} · {m} min", s("Pripojené", "Connected")),
            m if m < 1440 => format!("{} · {} h {:02} min", s("Pripojené", "Connected"), m / 60, m % 60),
            m => format!("{} · {} d {} h", s("Pripojené", "Connected"), m / 1440, m / 60 % 24),
        },
    }
}

pub fn draw(k: &Kit, m: &Menu, feel: impl Fn(Act) -> Feel) {
    let t = |s: &'static str, e: &'static str| if m.sk { s } else { e };
    let (i, c, a, tint) = (k.i, k.c, k.a, active());
    let (g, all) = (&i.g, m.places());
    let at = |act: Act| all.iter().find(|b| b.0 == act).map_or([0.0; 4], |b| b.1);
    let round = |act: Act, icon: &'static str| k.round(at(act), icon, &feel(act), false);
    let button = |act: Act, s: &str| k.button(at(act), s, &feel(act));
    let main_button = |act: Act, s: &str| k.main_button(at(act), s, &feel(act));

    let warn = |act: Act, s: &str| {
        let (r, h) = (at(act), feel(act));
        i.view(pressed(r, &h).within(k.view));
        g.piece(r, r[3] / 2.0, RED, POUR, h.hover.x, a);
        g.text(s, r, 12.0, 600, 0, WHITE, a);
        i.view(k.view);
    };

    k.back(at(Act::Back), &feel(Act::Back));
    let title = match &m.form {
        None => "VPN",
        Some(f) if f.id.is_empty() => t("Nová VPN", "New VPN"),
        _ => t("Upraviť VPN", "Edit VPN"),
    };
    g.text(title, [42.0, 12.0, 220.0, 26.0], 14.0, 600, -1, c, a);
    let mut top = HEAD;
    if let Some(s) = m.note() {
        g.rrect([12.0, top, W - 24.0, 38.0], 12.0, RED, 0.18 * a);
        let (one, two) = split(i, &s, W - 48.0);
        if two.is_empty() {
            g.text(&one, [24.0, top, W - 48.0, 38.0], 11.5, 500, -1, c, 0.95 * a);
        } else {
            g.text(&one, [24.0, top + 4.0, W - 48.0, 15.0], 11.5, 500, -1, c, 0.95 * a);
            g.text(&two, [24.0, top + 19.0, W - 48.0, 15.0], 11.5, 500, -1, c, 0.95 * a);
        }
        top += 44.0;
    }

    let Some(f) = &m.form else {
        if !m.state.installed || m.count() > 0 {
            button(Act::Windows, t("VPN vo Windowse", "VPN in Windows"));
        }
        if m.state.installed {
            if m.clean {
                warn(Act::Clean, t("Aj s uloženými VPN?", "Stored VPNs too?"));
            } else {
                button(Act::Clean, t("Odstrániť službu", "Remove service"));
            }
        }
        if m.count() == 0 {
            i.icon(icons::SHIELD_CHECK, (W / 2.0, top + 30.0), 30.0, 1.6, c, 0.5 * a);
            g.text(t("Zatiaľ tu nemáš žiadnu VPN", "You have no VPN yet"), [16.0, top + 54.0, W - 32.0, 24.0], 12.5, 500, 0, c, 0.62 * a);
            main_button(Act::Add, t("Pridať VPN", "Add VPN"));
            return;
        }
        round(Act::Add, icons::PLUS);
        let sight = m.sight();
        // A hint of the accent colour around the connected ones.
        let long = m.places.box_h.map_or_else(|| sight.iter().filter(|s| m.up(s.0)).map(|s| s.1 + ROW - 2.0).fold(0.0, f32::max), |s| s.x);
        let seen = (long / (ROW - 2.0)).clamp(0.0, 1.0);
        if seen > 0.01 {
            let r = [8.0, top, W - 16.0, long.max(1.0)];
            let round = 14.0f32.min(r[3] / 2.0);
            g.rrect(r, round, tint, 0.13 * seen * a);
            g.rrect_line([r[0] + 0.5, r[1] + 0.5, r[2] - 1.0, (r[3] - 1.0).max(0.5)], round, 1.0, tint, 0.30 * seen * a);
        }
        for (n, to) in sight {
            let y = top + m.places.rows.get(&m.tag(n)).map_or(to, |s| s.x);
            let (row, arrow) = (feel(Act::Row(n)), feel(Act::Edit(n)));
            let r = [8.0, y, W - 16.0, ROW - 2.0];
            let over = row.hover.x.max(arrow.hover.x).clamp(0.0, 1.0);
            // Programs without a VPN to switch open by themselves.
            let (name, below) = match (m.state.profiles.get(n), m.other(n)) {
                (Some(p), _) => (&p.name, match m.state.active.as_ref().filter(|a| a.id == p.id) {
                    Some(x) if x.phase != Phase::Connecting => format!("{}  ↓ {}  ↑ {}", status(x.phase, Some(x.seconds), m.sk), bytes(x.received, m.sk), bytes(x.sent, m.sk)),
                    Some(x) => status(x.phase, None, m.sk),
                    None => p.endpoint.clone(),
                }),
                (_, Some(o)) => (&o.name, match (o.reach, o.phase) {
                    (Reach::Ask, _) if m.state.busy => t("Čakám na povolenie…", "Waiting for permission…").into(),
                    (Reach::Ask, _) => t("Klikni a povoľ, aby sa ukázali jeho VPN", "Click and allow, to see its VPNs").into(),
                    (Reach::Open, None) => t("Otvoriť aplikáciu", "Open the app").into(),
                    (Reach::Open, Some(p)) => format!("{}, {}", status(p, None, m.sk), t("ovláda sa v aplikácii", "see the app")),
                    (_, Some(p)) => format!("{} · {}", o.app.name(), status(p, o.seconds, m.sk)),
                    (_, None) => format!("{} · {}", o.app.name(), t("Odpojené", "Not connected")),
                }),
                _ => continue,
            };
            let v = pressed(r, &row).within(k.view);
            i.view(v);
            g.rrect(r, 14.0, c, 0.08 * over * a);
            Kit { i, view: v, c, a }.round([16.0, y + 7.0, 30.0, 30.0], icons::SHIELD_CHECK, &Feel { press: Spring::at(0.0), ..row }, false);
            g.text(name, [56.0, y + 5.0, W - 110.0, 18.0], 13.0, 600, -1, c, 0.96 * a);
            g.text(&below, [56.0, y + 23.0, W - 72.0 - 32.0 * over, 16.0], 11.0, 500, -1, c, 0.6 * a);
            g.rrect([W - 40.0, y + 8.0, 28.0, 28.0], 14.0, c, 0.12 * arrow.hover.x * a);
            i.icon(icons::CHEVRON_RIGHT, (W - 29.0 + 3.0 * over, y + 22.0), 15.0, 1.7, c, 0.8 * over * a);
            i.view(k.view);
        }
        return;
    };

    let blink = m.typed.is_none_or(|t| t.elapsed().as_millis() / 500 % 2 == 0);
    let (long, seen) = m.long();
    if long > seen + 0.5 {
        // Where we are in the form.
        let (h, way) = (seen * seen / long, m.roll.0.x / (long - seen));
        g.rrect([W - 7.0, top + (seen - h) * way.clamp(0.0, 1.0), 3.0, h], 1.5, c, 0.28 * a);
    }
    for (n, l) in f.lines().into_iter().enumerate() {
        let y = LINE * n as f32 - m.roll.0.x;
        let a = a * m.seen(y);
        if a <= 0.0 {
            continue;
        }
        let y = top + y;
        let k = &Kit { i, view: k.view, c, a };
        let round = |act: Act, icon: &'static str| k.round(at(act), icon, &feel(act), false);
        let label = |s: &str, y: f32| g.text(s, [18.0, y, BOX - 22.0, LINE], 12.5, 500, -1, c, 0.8 * a);
        match l {
            Line::Text(n) => {
                let (name, hint) = match FIELDS[n] {
                    Name::Name => (t("Názov", "Name"), t("Napríklad Domov", "For example Home")),
                    Name::Endpoint => (t("Server", "Server"), "vpn.example.com:51820"),
                    Name::ServerKey => (t("Kľúč servera", "Server key"), t("Verejný kľúč servera", "Public key of the server")),
                    Name::Address => (t("Moja adresa", "My address"), "10.0.0.2/32"),
                    Name::PrivateKey => (t("Môj kľúč", "My key"), t("Súkromný kľúč", "Private key")),
                    Name::Dns => ("DNS", t("Bez zmeny", "Unchanged")),
                    Name::Allowed => (t("Siete", "Networks"), "192.168.1.0/24"),
                    Name::Preshared => (t("Zdieľaný kľúč", "Shared key"), if f.shared { t("Uložený", "Stored") } else { t("Nepovinný", "Optional") }),
                    Name::Keepalive => (t("Udržiavať", "Keepalive"), t("Každých koľko sekúnd", "Every how many seconds")),
                    Name::Mtu => ("MTU", t("Automaticky", "Automatic")),
                };
                label(name, y);
                f.fields[n].draw(i, at(Act::Focus(n)), hint, field::Look { ink: c, tint, a, focus: f.focus == n, wrong: f.wrong.contains(&FIELDS[n]), caret: blink });
                if n == 4 {
                    round(Act::Own, icons::X);
                }
            }
            Line::Public => {
                label(t("Môj kľúč", "My key"), y);
                let r = at(Act::Copy);
                g.rrect(r, r[3] / 2.0, c, (0.08 + 0.07 * feel(Act::Copy).hover.x) * a);
                let copied = f.copied.is_some_and(|t| t.elapsed() < Duration::from_secs(2));
                let s = if copied { t("Skopírované, daj ho serveru", "Copied, give it to the server") } else { &f.public };
                g.text(s, [r[0] + 10.0, r[1], r[2] - 36.0, r[3]], 12.5, 500, -1, c, 0.75 * a);
                i.icon(if copied { icons::CHECK } else { icons::COPY }, (r[0] + r[2] - 16.0, r[1] + r[3] / 2.0), 14.0, 1.8, c, 0.85 * a);
                round(Act::Own, icons::PENCIL);
            }
            Line::All => {
                g.text(t("Celý internet cez VPN", "All internet through the VPN"), [18.0, y, W - 84.0, LINE], 12.5, 500, -1, c, 0.8 * a);
                k.switch(at(Act::All), &feel(Act::All));
            }
            Line::More => {
                let r = at(Act::More);
                g.rrect(r, r[3] / 2.0, c, 0.10 * feel(Act::More).hover.x * a);
                g.text(if f.more { t("Menej", "Less") } else { t("Viac možností", "More options") }, [18.0, y, 100.0, LINE], 12.5, 600, -1, c, 0.8 * a);
            }
        }
    }
    if !f.id.is_empty() {
        if f.sure {
            warn(Act::Remove, t("Naozaj odstrániť", "Really remove"));
        } else {
            button(Act::Remove, t("Odstrániť", "Remove"));
        }
    }
    main_button(Act::Save, if f.sent.is_some() { t("Ukladám…", "Saving…") } else { t("Uložiť", "Save") });
}
/// Breaks a sentence into two lines.
fn split(i: &Ink, s: &str, w: f32) -> (String, String) {
    let fits = |s: &str| i.g.text_width(s, 11.5, 500) <= w;
    if fits(s) {
        return (s.into(), String::new());
    }
    let cut = s.match_indices(' ').map(|m| m.0).take_while(|n| fits(&s[..*n])).last().unwrap_or(s.len());
    (s[..cut].into(), s[cut..].trim_start().into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ultra_vpn::model::App;

    #[test]
    fn flow() {
        let h = HWND::default();
        let mut m = Menu { sk: true, ..Default::default() };
        assert_eq!(m.act(Act::Back, None, h, 0.0), Then::Control);
        assert_eq!(m.act(Act::Add, None, h, 0.0), Then::Reopen);
        // Nothing filled in: every empty field is marked and nothing is sent.
        m.act(Act::Save, None, h, 0.0);
        let f = m.form.as_ref().unwrap();
        assert_eq!((f.wrong.len(), f.focus, f.sent), (4, 0, None));
        m.character("Domov");
        for s in ["vpn.example.com", "bAcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=", "10.0.0.2"] {
            m.key(h, VK_TAB, false, false);
            m.character(s);
        }
        assert!(m.form.as_ref().unwrap().wrong.is_empty());
        let before = m.size().1;
        m.act(Act::All, None, h, 0.0);
        assert_eq!(m.size().1, before + LINE);
        m.key(h, VK_RETURN, false, false);
        assert_eq!(m.form.as_ref().unwrap().wrong, [Name::Allowed]);
        m.act(Act::All, None, h, 0.0);
        m.key(h, VK_RETURN, false, false);
        assert_eq!(m.form.as_ref().unwrap().sent, Some(0));
        assert_eq!(m.update(State { saved: 1, known: true, ..Default::default() }), Then::Reopen);
        assert!(!m.typing());
    }
    #[test]
    fn rolls_when_there_is_little_room() {
        let h = HWND::default();
        let mut m = Menu { room: 400.0, ..Default::default() };
        m.act(Act::Add, None, h, 0.0);
        m.act(Act::More, None, h, 0.0);
        m.step(0.0, true);
        let y = |m: &Menu, a| m.buttons().iter().find(|b| b.0 == a).map(|b| b.1[1]);
        // The button to save stays in sight, and so does the field one is in.
        assert!(m.size().1 <= 400.0 && y(&m, Act::Save).unwrap() + 34.0 < 400.0);
        assert!(y(&m, Act::Focus(7)).is_some() && y(&m, Act::Focus(0)).is_none());
        (0..9).for_each(|_| m.wheel(true));
        m.step(0.0, true);
        assert!(y(&m, Act::Focus(0)).is_some() && y(&m, Act::Focus(9)).is_none());
        (0..9).for_each(|_| m.wheel(false));
        m.step(0.0, true);
        let last = y(&m, Act::Focus(9)).unwrap();
        assert!(last + 30.0 <= y(&m, Act::Save).unwrap());
        m.room = 900.0;
        m.step(0.0, true);
        assert!(y(&m, Act::Focus(0)).is_some() && y(&m, Act::Focus(9)).is_some());
    }
    #[test]
    fn numbers() {
        assert_eq!([0, 999, 1500, 12_345_678, 3_400_000_000].map(|n| bytes(n, true)), ["0 B", "999 B", "2 kB", "12 MB", "3,4 GB"]);
        assert_eq!([5, 60, 3900, 93_000].map(|s| status(Phase::Connected, Some(s), true)), ["Pripojené", "Pripojené · 1 min", "Pripojené · 1 h 05 min", "Pripojené · 1 d 1 h"]);
    }
    #[test]
    fn others_follow_ours() {
        let o = |n: u64| Other { app: App::WireGuard, id: n.to_string(), name: format!("vpn{n}"), reach: if n == 8 { Reach::Open } else { Reach::Full }, phase: (n == 2).then_some(Phase::Connected), seconds: None };
        let mut m = Menu { state: State { profiles: vec![Default::default()], others: (0..9).map(o).collect(), ..Default::default() }, fresh: true, ..Default::default() };
        assert!(m.other(0).is_none() && m.lit(Act::Row(3)) && !m.lit(Act::Row(0)) && m.on());
        assert_eq!((m.tile().as_deref(), m.rows()), (Some("vpn2"), 0..7));
        // Once nobody follows them, only the network itself can say what is on.
        let mut gone = m.clone();
        gone.rest(false);
        assert!(gone.on() && gone.ages().is_some_and(|d| !d.is_zero()));
        gone.age();
        assert!(!gone.on() && gone.tile().is_none() && gone.ages().is_none());
        gone.rest(true);
        gone.update(m.state.clone());
        assert!(gone.on());
        (0..9).for_each(|_| m.wheel(false));
        assert_eq!(m.rows(), 3..10);
        // A program that only opens has no arrow of its own.
        let b = m.buttons();
        assert!(b.iter().any(|b| b.0 == Act::Edit(8)) && b.iter().any(|b| b.0 == Act::Row(9)) && !b.iter().any(|b| b.0 == Act::Edit(9)));
        m.state.others.clear();
        assert_eq!(m.rows(), 0..1);
        // Removing everything takes two clicks in a row.
        let h = HWND::default();
        assert!(!m.buttons().iter().any(|b| b.0 == Act::Clean));
        m.state.installed = true;
        assert!(m.buttons().iter().any(|b| b.0 == Act::Clean));
        let own = std::mem::take(&mut m.state.profiles);
        assert!(m.buttons().iter().any(|b| b.0 == Act::Clean), "also when the list is empty");
        m.state.profiles = own;
        m.act(Act::Clean, None, h, 0.0);
        assert!(m.clean);
        m.act(Act::Add, None, h, 0.0);
        assert!(!m.clean);
    }
    #[test]
    fn connected_ones_glide_to_the_top() {
        let o = |n: u64| Other { app: App::WireGuard, id: n.to_string(), name: format!("vpn{n}"), reach: Reach::Full, phase: None, seconds: None };
        let mut m = Menu { state: State { others: (0..4).map(o).collect(), ..Default::default() }, fresh: true, ..Default::default() };
        let order = |m: &Menu| m.sight().iter().map(|s| s.0).collect::<Vec<_>>();
        m.step(0.0, false);
        let h = m.size().1;
        // Nothing moves away under the click.
        m.state.others[2].phase = Some(Phase::Connecting);
        assert!(order(&m) == [0, 1, 2, 3] && m.joining() && m.size().1 == h);
        m.state.others[2].phase = Some(Phase::Connected);
        assert!(order(&m) == [2, 0, 1, 3] && !m.joining() && m.size().1 == h + GAP);
        // The mouse finds it there at once, the picture follows.
        assert_eq!(m.buttons().iter().find(|b| b.0 == Act::Row(2)).unwrap().1[1], m.top());
        assert!(m.step(0.016, false) && m.places.rows[&m.tag(2)].x > ROW);
        (0..200).for_each(|_| _ = m.step(0.016, false));
        assert!((m.places.rows[&m.tag(2)].x, m.places.rows[&m.tag(0)].x) == (0.0, ROW + GAP) && !m.step(0.016, false));
        m.state.others.iter_mut().for_each(|o| o.phase = Some(Phase::Connected));
        assert!(order(&m) == [0, 1, 2, 3] && m.size().1 == h);
    }
}
