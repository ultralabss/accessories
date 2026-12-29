//! The VPN page of the control center: the list, and the form for a new or stored VPN.
use crate::{draw::*, field::{self, Field, RED}, icons};
use std::time::{Duration, Instant};
use ultra_vpn::{client::{self, View as State}, model::{Active, Draft, Field as Name, Phase, Trouble, EVERYTHING}};
use windows::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::*};

pub const W: f32 = 340.0;
const HEAD: f32 = 48.0;
const ROW: f32 = 46.0;
const LINE: f32 = 38.0;
/// Left end of the boxes in the form.
const BOX: f32 = 118.0;
const FOOT: f32 = 52.0;
const MOST: usize = 7;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    /// To the list, or out of it.
    Back,
    Add,
    Row(usize),
    Edit(usize),
    Windows,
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
    typed: Option<Instant>,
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
    pub fn samples() -> [Menu; 4] {
        use ultra_vpn::model::Summary;
        let p = |id: &str, name: &str, end: &str| Summary { id: id.into(), name: name.into(), endpoint: end.into(), public_key: "loVSWh+3DIMR6Le2LYzsBTXuiv7/lp2q7VKm1nvmXQY=".into(), server_key: "bAcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=".into(), address: "10.8.0.3/32".into(), dns: "10.8.0.1".into(), allowed: "10.8.0.0/24, 192.168.1.0/24".into(), keepalive: 25, ..Default::default() };
        let list = State { known: true, profiles: vec![p("a", "Domov", "vpn.example.com:51820"), p("b", "Ultra Labs", "185.12.44.7:51820")], active: Some(Active { id: "a".into(), phase: Phase::Connected, seconds: 4000, received: 1_240_000_000, sent: 86_000_000 }), ..Default::default() };
        let menu = |state: State| Menu { sk: true, state, ..Default::default() };
        let (mut new, mut edit) = (menu(State::default()), menu(list.clone()));
        new.act(Act::Add, None, HWND::default(), 0.0);
        new.character("Domov");
        new.act(Act::Save, None, HWND::default(), 0.0);
        edit.state.trouble = Some(Trouble::Silent);
        edit.act(Act::Edit(0), None, HWND::default(), 0.0);
        edit.act(Act::More, None, HWND::default(), 0.0);
        [menu(list), menu(State::default()), new, edit]
    }
    pub fn typing(&self) -> bool {
        self.form.is_some()
    }
    /// How long until the picture changes by itself.
    pub fn wait(&self) -> Option<Duration> {
        self.form.is_some().then_some(Duration::from_millis(500))
    }
    fn count(&self) -> usize {
        self.state.profiles.len().min(MOST)
    }
    fn note(&self) -> Option<String> {
        self.state.trouble.as_ref().and_then(|t| trouble(t, self.sk))
    }
    pub fn size(&self) -> (f32, f32, f32) {
        let note = if self.note().is_some() { 44.0 } else { 0.0 };
        let h = match &self.form {
            Some(f) => HEAD + note + LINE * f.lines().len() as f32 + FOOT,
            None if self.count() == 0 => HEAD + note + 96.0 + FOOT,
            None => HEAD + note + ROW * self.count() as f32 + FOOT,
        };
        (W, h, 24.0)
    }
    /// What lies on top of another button comes before it.
    pub fn buttons(&self) -> Vec<(Act, [f32; 4])> {
        let h = self.size().1;
        let top = HEAD + if self.note().is_some() { 44.0 } else { 0.0 };
        let mut v = vec![(Act::Back, [8.0, 11.0, 28.0, 28.0])];
        let half = (W - 32.0) / 2.0;
        match &self.form {
            None => {
                v.push((Act::Add, if self.count() == 0 { [12.0, h - 46.0, half, 34.0] } else { [W - 40.0, 11.0, 28.0, 28.0] }));
                v.push((Act::Windows, if self.count() == 0 { [20.0 + half, h - 46.0, half, 34.0] } else { [12.0, h - 46.0, W - 24.0, 34.0] }));
                for n in 0..self.count() {
                    let y = top + ROW * n as f32;
                    v.push((Act::Edit(n), [W - 44.0, y, 36.0, ROW - 2.0]));
                    v.push((Act::Row(n), [8.0, y, W - 16.0, ROW - 2.0]));
                }
            }
            Some(f) => {
                for (n, l) in f.lines().into_iter().enumerate() {
                    let y = top + LINE * n as f32;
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
            }
        }
        if old == self.size() { Then::Nothing } else { Then::Reopen }
    }
    /// `x` is the pointer inside the page.
    pub fn act(&mut self, a: Act, i: Option<&Ink>, h: HWND, x: f32) -> Then {
        self.typed = Some(Instant::now());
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
            }
            (Act::Edit(n), _) => {
                let Some(p) = known(n) else { return Then::Nothing };
                let shared = p.has_preshared;
                self.form = Some(Form { shared, ..Form::new(&Draft::edit(p), p.public_key.clone()) });
            }
            (Act::Row(n), _) => {
                let Some(p) = known(n) else { return Then::Nothing };
                if self.state.active.as_ref().is_some_and(|a| a.id == p.id) { client::disconnect() } else { client::connect(&p.id) }
                self.state.trouble = None;
            }
            (_, None) => return Then::Nothing,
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
        Then::Reopen
    }
    pub fn character(&mut self, s: &str) {
        self.typed = Some(Instant::now());
        if let Some(f) = &mut self.form {
            f.fields[f.focus].insert(s);
            f.wrong.retain(|w| *w != FIELDS[f.focus]);
            f.sure = false;
        }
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
/// State of the VPN in use, for its line and the tile.
pub fn status(a: &Active, sk: bool) -> String {
    let s = |a: &str, b: &str| if sk { a } else { b }.to_string();
    match a.phase {
        Phase::Connecting => s("Pripájam…", "Connecting…"),
        Phase::Stalled => s("Server neodpovedá", "No answer from the server"),
        Phase::Connected => match a.seconds / 60 {
            0 => s("Pripojené", "Connected"),
            m if m < 60 => format!("{} · {m} min", s("Pripojené", "Connected")),
            m => format!("{} · {} h {:02} min", s("Pripojené", "Connected"), m / 60, m % 60),
        },
    }
}

pub fn draw(i: &Ink, m: &Menu, hot: Option<Act>, c: [f32; 3], tint: [f32; 3], a: f32) {
    let t = |s: &'static str, e: &'static str| if m.sk { s } else { e };
    let (g, all) = (&i.g, m.buttons());
    let at = |act: Act| all.iter().find(|b| b.0 == act).map_or([0.0; 4], |b| b.1);
    let over = |act: Act| if hot == Some(act) { 0.07 } else { 0.0 };
    let round = |act: Act, icon: &'static str, size: f32| {
        let r = at(act);
        g.rrect(r, r[3] / 2.0, c, 2.0 * over(act) * a);
        i.icon(icon, (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0), size, 1.8, c, 0.85 * a);
    };
    let button = |act: Act, s: &str, main: Option<[f32; 3]>| {
        let r = at(act);
        g.rrect(r, r[3] / 2.0, main.unwrap_or(c), if main.is_some() { 0.92 - 2.0 * over(act) } else { 0.10 + over(act) } * a);
        g.text(s, [r[0] + 6.0, r[1], r[2] - 12.0, r[3]], 12.0, 600, 0, if main.is_some() { WHITE } else { c }, 0.95 * a);
    };
    let switch = |r: [f32; 4], on: bool| {
        g.rrect(r, r[3] / 2.0, if on { tint } else { c }, if on { 1.0 } else { 0.22 } * a);
        let d = r[3] - 4.0;
        g.rrect([if on { r[0] + r[2] - d - 2.0 } else { r[0] + 2.0 }, r[1] + 2.0, d, d], d / 2.0, WHITE, a);
    };

    round(Act::Back, icons::CHEVRON_LEFT, 16.0);
    let title = match &m.form {
        None => "VPN",
        Some(f) if f.id.is_empty() => t("Nová VPN", "New VPN"),
        _ => t("Upraviť VPN", "Edit VPN"),
    };
    g.text(title, [38.0, 12.0, 220.0, 26.0], 14.0, 600, -1, c, a);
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
        button(Act::Windows, t("VPN vo Windowse", "VPN in Windows"), None);
        if m.count() == 0 {
            i.icon(icons::SHIELD_CHECK, (W / 2.0, top + 30.0), 30.0, 1.6, c, 0.5 * a);
            g.text(t("Zatiaľ tu nemáš žiadnu VPN", "You have no VPN yet"), [16.0, top + 54.0, W - 32.0, 24.0], 12.5, 500, 0, c, 0.62 * a);
            button(Act::Add, t("Pridať VPN", "Add VPN"), Some(tint));
            return;
        }
        round(Act::Add, icons::PLUS, 17.0);
        for (n, p) in m.state.profiles.iter().take(MOST).enumerate() {
            let y = top + ROW * n as f32;
            let on = m.state.active.as_ref().filter(|a| a.id == p.id);
            let lit = hot == Some(Act::Row(n)) || hot == Some(Act::Edit(n));
            if lit {
                g.rrect(at(Act::Row(n)), 14.0, c, 0.07 * a);
            }
            g.rrect([16.0, y + 7.0, 30.0, 30.0], 15.0, if on.is_some() { tint } else { c }, if on.is_some() { 1.0 } else { 0.14 } * a);
            i.icon(icons::SHIELD_CHECK, (31.0, y + 22.0), 16.0, 1.8, if on.is_some() { WHITE } else { c }, 0.95 * a);
            g.text(&p.name, [56.0, y + 5.0, W - 110.0, 18.0], 13.0, 600, -1, c, 0.96 * a);
            let below = match on {
                Some(x) if x.phase != Phase::Connecting => format!("{}  ↓ {}  ↑ {}", status(x, m.sk), bytes(x.received, m.sk), bytes(x.sent, m.sk)),
                Some(x) => status(x, m.sk),
                None => p.endpoint.clone(),
            };
            g.text(&below, [56.0, y + 23.0, W - if lit { 104.0 } else { 72.0 }, 16.0], 11.0, 500, -1, c, 0.6 * a);
            if lit {
                round(Act::Edit(n), icons::CHEVRON_RIGHT, 16.0);
            }
        }
        return;
    };

    let blink = m.typed.is_none_or(|t| t.elapsed().as_millis() / 500 % 2 == 0);
    let label = |s: &str, y: f32| g.text(s, [18.0, y, BOX - 22.0, LINE], 12.5, 500, -1, c, 0.8 * a);
    for (n, l) in f.lines().into_iter().enumerate() {
        let y = top + LINE * n as f32;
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
                    round(Act::Own, icons::X, 15.0);
                }
            }
            Line::Public => {
                label(t("Môj kľúč", "My key"), y);
                let r = at(Act::Copy);
                g.rrect(r, r[3] / 2.0, c, (0.08 + over(Act::Copy)) * a);
                let copied = f.copied.is_some_and(|t| t.elapsed() < Duration::from_secs(2));
                let s = if copied { t("Skopírované, daj ho serveru", "Copied, give it to the server") } else { &f.public };
                g.text(s, [r[0] + 10.0, r[1], r[2] - 36.0, r[3]], 12.5, 500, -1, c, 0.75 * a);
                i.icon(if copied { icons::CHECK } else { icons::COPY }, (r[0] + r[2] - 16.0, r[1] + r[3] / 2.0), 14.0, 1.8, c, 0.85 * a);
                round(Act::Own, icons::PENCIL, 14.0);
            }
            Line::All => {
                g.text(t("Celý internet cez VPN", "All internet through the VPN"), [18.0, y, W - 84.0, LINE], 12.5, 500, -1, c, 0.8 * a);
                switch(at(Act::All), f.all);
            }
            Line::More => {
                let r = at(Act::More);
                g.rrect(r, r[3] / 2.0, c, 1.4 * over(Act::More) * a);
                g.text(if f.more { t("Menej", "Less") } else { t("Viac možností", "More options") }, [18.0, y, 100.0, LINE], 12.5, 600, -1, c, 0.8 * a);
            }
        }
    }
    if !f.id.is_empty() {
        button(Act::Remove, if f.sure { t("Naozaj odstrániť", "Really remove") } else { t("Odstrániť", "Remove") }, f.sure.then_some(RED));
    }
    button(Act::Save, if f.sent.is_some() { t("Ukladám…", "Saving…") } else { t("Uložiť", "Save") }, Some(tint));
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
    fn numbers() {
        assert_eq!([0, 999, 1500, 12_345_678, 3_400_000_000].map(|n| bytes(n, true)), ["0 B", "999 B", "2 kB", "12 MB", "3,4 GB"]);
        let a = |s| Active { id: String::new(), phase: Phase::Connected, seconds: s, received: 0, sent: 0 };
        assert_eq!([5, 60, 3900].map(|s| status(&a(s), true)), ["Pripojené", "Pripojené · 1 min", "Pripojené · 1 h 05 min"]);
    }
}
