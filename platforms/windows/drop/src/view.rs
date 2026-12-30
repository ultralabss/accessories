//! What the window shows: devices nearby, a question, the progress, a code for phones.
use crate::{
    controls::*,
    draw::*,
    engine::{Job, Kind, Stage},
    icons,
    surface::Shape,
    words::*,
};

pub const W: f32 = 360.0;
/// Room around the window for its shadow and for the bounce.
pub const MARGIN: f32 = 34.0;
/// The tallest page.
pub const MOST: f32 = 392.0;
const PAD: f32 = 18.0;
const LEFT: f32 = PAD + 40.0 + 14.0;
const BUTTON: f32 = 34.0;
const COLUMN: f32 = (W - 2.0 * PAD) / 3.0;
const CODE: f32 = 204.0;
/// Rows of devices that are seen at once.
const ROWS: usize = 2;
/// The two ways to add a device.
const WAY: f32 = 54.0;
/// Rows of trusted devices, and how many are seen at once.
const LINE: f32 = 36.0;
const LINES: usize = 4;
/// Where the trusted devices begin.
const TRUSTED: f32 = 58.0 + 2.0 * WAY + 34.0;
/// Fields of a code.
const FIELDS: f32 = 88.0;
const FIELD: (f32, f32) = (44.0, 56.0);
/// Left edge of a field; between two on the way from one to the next.
fn field(n: f32) -> f32 {
    25.0 + n * (FIELD.0 + 8.0) + 6.0 * (n - 2.0).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Button {
    /// Whether others see this computer.
    Visible,
    Close,
    /// The chosen files after all not.
    Clear,
    Pick,
    Code,
    Back,
    Device(u64),
    /// The menu for adding devices.
    Add,
    Enter,
    Mine,
    /// Another code, and the same one once more.
    Fresh,
    Again,
    Forget(u64),
    Done,
    /// Not to be clicked; a field of a code has its movement by this name.
    Digit(usize),
    No,
    Yes,
    Cancel,
    Hide,
    /// Puts away a card that is over.
    Enough,
    Show,
}

/// A device as it is shown.
#[derive(Clone, PartialEq, Debug)]
pub struct Peer {
    pub id: u64,
    pub name: String,
    pub kind: Kind,
    /// Trusted: by a code or by the account.
    pub own: bool,
    /// The last thing sent to it.
    pub stage: Option<Stage>,
    pub share: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Code {
    Making,
    /// Dark squares, row by row, and how many are in a row.
    Ready(usize, Vec<bool>),
    NoNetwork,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Page {
    /// `files`: the first one and how many. `late`: it has been looking for a while.
    Near { on: bool, me: String, files: Option<(String, usize)>, peers: Vec<Peer>, late: bool },
    /// `rate` in bytes a second.
    Card { job: Card, rate: u64 },
    /// `state` says what the phone does.
    Phone { code: Code, files: usize, state: Option<String> },
    /// The menu behind +, with the devices that are trusted.
    Add { trusted: Vec<(u64, String, Kind)> },
    /// Where the code of another device is written. A digit that was taken away stays, so that it can leave.
    Enter { digits: [char; 6], count: usize, state: Try },
    /// Our code and how many seconds it is good.
    Mine { digits: [char; 6], left: Option<u64> },
    Added { name: String, kind: Kind },
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Try {
    Write,
    Look,
    Wrong,
    Nobody,
}
/// What of a transfer is shown.
#[derive(Clone, PartialEq, Debug)]
pub struct Card {
    pub id: u64,
    pub incoming: bool,
    pub peer: String,
    pub kind: Kind,
    pub first: String,
    pub count: usize,
    pub total: u64,
    pub done: u64,
    pub stage: Stage,
    pub own: bool,
}
impl From<&Job> for Card {
    fn from(j: &Job) -> Card {
        Card { id: j.id, incoming: j.incoming, peer: j.peer.clone(), kind: j.kind, first: j.first.clone(), count: j.count, total: j.total, done: j.done.min(j.total), stage: j.stage.clone(), own: j.own }
    }
}
impl Card {
    pub fn share(&self) -> f32 {
        if self.total == 0 { 0.0 } else { (self.done as f64 / self.total as f64) as f32 }
    }
}

fn rows(peers: &[Peer]) -> usize {
    peers.len().div_ceil(3)
}
/// The furthest row the list can start at.
pub fn last_row(p: &Page) -> usize {
    match p {
        Page::Near { peers, on: true, .. } => rows(peers).saturating_sub(ROWS),
        Page::Add { trusted } => trusted.len().saturating_sub(LINES),
        _ => 0,
    }
}
/// Where the devices begin.
fn top(files: bool) -> f32 {
    if files { 118.0 } else { 70.0 }
}

impl Page {
    pub fn height(&self) -> f32 {
        match self {
            Page::Near { on: false, .. } => 66.0 + 60.0,
            Page::Near { files, peers, .. } => {
                let area = if peers.is_empty() { 146.0 } else { rows(peers).min(ROWS) as f32 * CONTACT };
                top(files.is_some()) + area + 12.0 + BUTTON + 16.0
            }
            Page::Card { job, .. } => match job.stage {
                Stage::Ask => 142.0,
                Stage::Moving | Stage::Waiting => 178.0,
                _ => 126.0,
            },
            Page::Phone { .. } => 60.0 + CODE + 74.0,
            Page::Add { trusted } if trusted.is_empty() => 58.0 + 2.0 * WAY + 12.0,
            Page::Add { trusted } => TRUSTED + trusted.len().min(LINES) as f32 * LINE + 12.0,
            Page::Enter { state: Try::Nobody, .. } | Page::Mine { left: None, .. } => 238.0,
            Page::Enter { .. } => 192.0,
            Page::Mine { .. } => 214.0,
            Page::Added { .. } => 126.0,
        }
    }
    /// Pages that are not alike fade over; the same one only changes.
    pub fn like(&self, o: &Page) -> bool {
        match (self, o) {
            (Page::Near { on: a, .. }, Page::Near { on: b, .. }) => a == b,
            (Page::Card { job: a, .. }, Page::Card { job: b, .. }) => a.id == b.id && a.stage == b.stage,
            (Page::Phone { .. }, Page::Phone { .. }) | (Page::Add { .. }, Page::Add { .. }) | (Page::Enter { .. }, Page::Enter { .. }) | (Page::Mine { .. }, Page::Mine { .. }) => true,
            _ => false,
        }
    }
    /// Everything that can be clicked, the smaller first where two overlap. `row` is how far the
    /// devices are scrolled.
    pub fn buttons(&self, row: f32) -> Vec<(Button, [f32; 4])> {
        let y = self.height() - 16.0 - BUTTON;
        let two = |a, b| {
            let w = (W - 2.0 * PAD - 10.0) / 2.0;
            vec![(a, [PAD, y, w, BUTTON]), (b, [PAD + w + 10.0, y, w, BUTTON])]
        };
        let head = || vec![(Button::Back, [PAD - 2.0, 18.0, 28.0, 28.0]), (Button::Close, [W - PAD - 24.0, 18.0, 28.0, 28.0])];
        match self {
            Page::Near { on, files, peers, .. } => {
                let mut v = vec![(Button::Close, [W - PAD - 24.0, 22.0, 28.0, 28.0]), (Button::Visible, [W - PAD - 24.0 - 10.0 - SWITCH.0, 23.0, SWITCH.0, SWITCH.1])];
                if !on {
                    return v;
                }
                v.push((Button::Add, [W - PAD - 24.0 - 20.0 - SWITCH.0 - 28.0, 22.0, 28.0, 28.0]));
                if files.is_some() {
                    v.push((Button::Clear, [W - PAD - 34.0, 73.0, 28.0, 28.0]));
                }
                v.extend(two(Button::Pick, Button::Code));
                // One or two are in the middle.
                let left = PAD + COLUMN * 3usize.saturating_sub(peers.len()) as f32 / 2.0;
                for (n, p) in peers.iter().enumerate() {
                    let r = [left + COLUMN * (n % 3) as f32, top(files.is_some()) + ((n / 3) as f32 - row) * CONTACT, COLUMN, CONTACT];
                    v.push((Button::Device(p.id), r));
                }
                v
            }
            Page::Card { job, .. } => match &job.stage {
                Stage::Ask => two(Button::No, Button::Yes),
                Stage::Moving | Stage::Waiting => two(Button::Cancel, Button::Hide),
                Stage::Done if job.incoming => two(Button::Enough, Button::Show),
                _ => vec![(Button::Enough, [PAD, y, W - 2.0 * PAD, BUTTON])],
            },
            Page::Phone { .. } => head(),
            Page::Add { trusted } => {
                let mut v = head();
                for (n, b) in [Button::Enter, Button::Mine].into_iter().enumerate() {
                    v.push((b, [PAD - 6.0, 56.0 + n as f32 * WAY, W - 2.0 * PAD + 12.0, WAY]));
                }
                v.extend(trusted.iter().enumerate().map(|(n, t)| (Button::Forget(t.0), [W - PAD - 26.0, TRUSTED + (n as f32 - row) * LINE + 4.0, 28.0, 28.0])));
                v
            }
            Page::Enter { state, .. } => {
                let mut v = head();
                if *state == Try::Nobody {
                    v.push((Button::Again, [PAD, y, W - 2.0 * PAD, BUTTON]));
                }
                v
            }
            Page::Mine { left, .. } => {
                let mut v = head();
                if left.is_none() {
                    v.push((Button::Fresh, [PAD, y, W - 2.0 * PAD, BUTTON]));
                }
                v
            }
            Page::Added { .. } => vec![(Button::Done, [PAD, y, W - 2.0 * PAD, BUTTON])],
        }
    }
    pub fn at(&self, p: (f32, f32), row: f32) -> Option<Button> {
        let b = self.buttons(row).into_iter().find(|(_, r)| p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3])?.0;
        if let (Button::Device(_), Page::Near { files, .. }) = (b, self) {
            let t = top(files.is_some());
            if p.1 < t || p.1 >= t + ROWS as f32 * CONTACT {
                return None;
            }
        }
        if matches!(b, Button::Forget(_)) && (p.1 < TRUSTED || p.1 >= TRUSTED + LINES as f32 * LINE) {
            return None;
        }
        Some(b)
    }
    /// The fields of a code and which are filled.
    pub fn fields(&self) -> impl Iterator<Item = (Button, bool)> + use<> {
        let n = match self {
            Page::Enter { count, .. } => Some(*count),
            Page::Mine { .. } => Some(6),
            _ => None,
        };
        (0..6).filter_map(move |k| n.map(|n| (Button::Digit(k), k < n)))
    }
}

pub fn shape(k: f32, h: f32, alpha: f32) -> Shape {
    let (w, t) = (W * k, h * k);
    Shape { rect: [MARGIN + (W - w) / 2.0, MARGIN + (h - t) / 2.0, w, t], r: 26.0 * k, attached: false, alpha, tint: 0.0 }
}

fn name(b: Button, sk: bool) -> &'static str {
    let (s, e) = match b {
        Button::Pick => ("Vybrať súbory", "Choose files"),
        Button::Code => ("QR pre telefón", "QR for a phone"),
        Button::No => ("Odmietnuť", "Decline"),
        Button::Yes => ("Prijať", "Accept"),
        Button::Cancel => ("Zrušiť", "Cancel"),
        Button::Hide => ("Skryť", "Hide"),
        Button::Enough => ("Zavrieť", "Close"),
        Button::Fresh => ("Nový kód", "New code"),
        Button::Again => ("Skúsiť znova", "Try again"),
        Button::Done => ("Hotovo", "Done"),
        Button::Show => ("Zobraziť", "Show"),
        _ => ("", ""),
    };
    if sk { s } else { e }
}
fn picture(k: Kind) -> &'static str {
    match k {
        Kind::Phone => icons::PHONE,
        Kind::Mac | Kind::Laptop => icons::LAPTOP,
        Kind::Desktop => icons::MONITOR,
        Kind::Browser => icons::GLOBE,
    }
}

/// What moves by itself while a page is shown.
#[derive(Clone, Copy)]
pub struct Motion {
    /// Seconds since the search began.
    pub time: f32,
    /// The shown progress of a card.
    pub bar: f32,
    /// How far the devices are scrolled.
    pub row: f32,
    /// The field that is written next, on its way between two, and how far a wrong code shakes them.
    pub at: f32,
    pub shake: f32,
}

/// `a` is how visible the contents are.
pub fn draw(i: &Ink, p: &Page, sk: bool, light: f32, m: Motion, feels: &Feels<Button>, view: View, a: f32) {
    let c = [1.0 - light; 3];
    let kit = Kit { i, view, c, a };
    let t = |s: &'static str, e: &'static str| if sk { s } else { e };
    let title = |s: &str, x: f32, y: f32, w: f32| i.g.text(s, [x, y, w, 22.0], 14.5, 600, -1, c, 0.96 * a);
    let line = |s: &str, x: f32, y: f32, w: f32| i.g.text(s, [x, y, w, 18.0], 12.0, 400, -1, c, 0.68 * a);
    let middle = |s: &str, y: f32| i.g.text(s, [PAD, y, W - 2.0 * PAD, 18.0], 12.0, 400, 0, c, 0.68 * a);
    let buttons = p.buttons(m.row);
    for (b, r) in &buttons {
        let f = feels.get(*b);
        match b {
            Button::Visible => kit.switch(*r, &f),
            Button::Close | Button::Clear => kit.bare(*r, icons::X, 15.0, 1.8, &f),
            Button::Back => kit.back(*r, &f),
            Button::Add => kit.round(*r, icons::PLUS, &f, false),
            Button::Device(_) | Button::Forget(_) => {}
            Button::Enter | Button::Mine => {
                let (icon, says, note) = if *b == Button::Enter { (icons::HASH, t("Pridať podľa kódu", "Add by code"), t("Napíšeš kód z druhého zariadenia", "Write the code of the other device")) } else { (icons::MONITOR, t("Zobraziť môj kód", "Show my code"), t("Napíšeš ho na druhom zariadení", "Write it on the other device")) };
                i.g.rrect(*r, 16.0, c, 0.09 * f.hover.x * a);
                kit.wide(*r, icon, says, note, &Feel { press: Spring::at(0.0), ..f }, &f);
            }
            Button::Fresh | Button::Again | Button::Yes => kit.main_button(*r, name(*b, sk), &f),
            _ => kit.button(*r, name(*b, sk), &f),
        }
    }
    match p {
        Page::Near { on, me, files, peers, late } => {
            title("Ultra Drop", PAD, 17.0, 200.0);
            let seen = if *on { format!("{} {me}", t("Viditeľný ako", "Visible as")) } else { t("Vypnuté", "Off").into() };
            line(&seen, PAD, 38.0, W - 2.0 * PAD - if *on { 126.0 } else { 92.0 });
            if !on {
                line(t("Nikto v okolí tento počítač nevidí a nedá sa", "Nobody nearby sees this computer and nothing"), PAD, 70.0, W - 2.0 * PAD);
                line(t("naň nič poslať.", "can be sent to it."), PAD, 88.0, W - 2.0 * PAD);
                return;
            }
            if let Some((first_name, n)) = files {
                i.g.rrect([PAD, 68.0, W - 2.0 * PAD, 38.0], 13.0, c, 0.10 * a);
                i.icon(if *n > 1 { icons::FILES } else { icons::FILE }, (PAD + 20.0, 87.0), 17.0, 1.6, c, 0.9 * a);
                i.g.text(&first(first_name, *n, sk), [PAD + 38.0, 78.0, W - 2.0 * PAD - 78.0, 18.0], 12.5, 600, -1, c, 0.92 * a);
            }
            let y = top(files.is_some());
            if peers.is_empty() {
                let at = (W / 2.0, y + 50.0);
                for n in 0..3 {
                    // Rings that grow and fade, one after another.
                    let k = (m.time / 2.7 + n as f32 / 3.0).fract();
                    let r = 20.0 + 34.0 * (1.0 - (1.0 - k).powi(2));
                    i.g.rrect_line([at.0 - r, at.1 - r, 2.0 * r, 2.0 * r], r, 1.5, c, 0.34 * (1.0 - k) * (k * 8.0).min(1.0) * a);
                }
                i.icon(icons::MONITOR, at, 22.0, 1.6, c, 0.92 * a);
                if *late {
                    middle(t("Nič som nenašiel. Na druhom počítači zapni", "Nothing found. Turn on Ultra Drop in Ultra"), y + 108.0);
                    middle(t("Ultra Drop v našej appke, pre mobil použi QR kód.", "Accessories there, or use the QR code for a phone."), y + 124.0);
                } else {
                    middle(t("Hľadám zariadenia v tvojej sieti…", "Looking for devices on your network…"), y + 114.0);
                }
            }
            for (peer, (_, r)) in peers.iter().zip(buttons.iter().filter(|b| matches!(b.0, Button::Device(_)))) {
                // Rows leave by fading, as there is no edge to hide behind.
                let out = (y - r[1]).max(r[1] + CONTACT - (y + ROWS as f32 * CONTACT)).max(0.0) / CONTACT;
                let vis = (1.0 - out * 1.8).clamp(0.0, 1.0);
                if vis == 0.0 {
                    continue;
                }
                let f = feels.get(Button::Device(peer.id));
                let live = peer.stage.as_ref().filter(|s| !s.over());
                let note = match &peer.stage {
                    Some(Stage::Moving) => format!("{} %", (peer.share * 100.0).floor()),
                    Some(s) => short(s, sk).into(),
                    None if peer.own => t("Dôveryhodné", "Trusted").into(),
                    None => String::new(),
                };
                let icon = match &peer.stage {
                    Some(Stage::Done) => icons::CHECK,
                    // A click would stop it.
                    Some(_) if live.is_some() && f.hover.x > 0.5 => icons::X,
                    _ => picture(peer.kind),
                };
                Kit { i, view, c, a: a * vis }.contact(*r, icon, &peer.name, &note, live.map(|_| peer.share), &f);
            }
        }
        Page::Card { job, rate } => {
            let right = W - PAD - LEFT;
            let what = format!("{} · {}", files(job.count, sk), size(job.total, sk));
            let (mut icon, mut ink) = (picture(job.kind), c);
            match &job.stage {
                Stage::Ask => {
                    title(&job.peer, LEFT, 17.0, right);
                    let who = if job.own { t("Dôveryhodné zariadenie:", "A trusted device:") } else { t("Chce ti poslať", "Wants to send you") };
                    line(&format!("{who} {what}"), LEFT, 38.0, right);
                    line(&first(&job.first, job.count, sk), LEFT, 55.0, right);
                }
                Stage::Moving | Stage::Waiting => {
                    title(&job.peer, LEFT, 17.0, right - 48.0);
                    line(&first(&job.first, job.count, sk), LEFT, 38.0, right);
                    i.g.text(&format!("{} %", (job.share() * 100.0).floor()), [W - PAD - 48.0, 17.0, 48.0, 22.0], 14.0, 600, 1, c, 0.9 * a);
                    let w = W - 2.0 * PAD;
                    i.g.rrect([PAD, 78.0, w, 7.0], 3.5, c, 0.18 * a);
                    i.g.rrect([PAD, 78.0, (w * m.bar).clamp(7.0, w), 7.0], 3.5, active(), a);
                    let of = format!("{} {} {}", size(job.done, sk), t("z", "of"), size(job.total, sk));
                    i.g.text(&of, [PAD, 94.0, w, 18.0], 12.0, 500, -1, c, 0.72 * a);
                    if *rate > 0 {
                        i.g.text(&format!("{}/s", size(*rate, sk)), [PAD, 94.0, w, 18.0], 12.0, 500, 1, c, 0.72 * a);
                    }
                }
                Stage::Done => {
                    (icon, ink) = (icons::CHECK, active());
                    title(if job.incoming { t("Prijaté", "Received") } else { t("Odoslané", "Sent") }, LEFT, 17.0, right);
                    line(&format!("{} · {what}", job.peer), LEFT, 38.0, right);
                }
                s => {
                    icon = icons::ALERT;
                    let done = if job.incoming { t("Neprijaté", "Not received") } else { t("Neodoslané", "Not sent") };
                    title(&format!("{done}: {}", job.peer), LEFT, 17.0, right);
                    line(why(s, sk), LEFT, 38.0, right);
                }
            }
            i.g.rrect([PAD, 19.0, 40.0, 40.0], 20.0, ink, 0.12 * a);
            i.icon(icon, (PAD + 20.0, 39.0), 20.0, 1.7, ink, 0.95 * a);
        }
        Page::Add { trusted } => {
            i.g.text(t("Pridať zariadenie", "Add a device"), [50.0, 21.0, W - 100.0, 22.0], 14.5, 600, 0, c, 0.96 * a);
            if !trusted.is_empty() {
                i.g.text(t("Dôveryhodné zariadenia", "Trusted devices"), [PAD + 4.0, TRUSTED - 25.0, W - 2.0 * PAD, 18.0], 11.5, 600, -1, c, 0.6 * a);
            }
            for ((id, name, kind), (_, r)) in trusted.iter().zip(buttons.iter().filter(|b| matches!(b.0, Button::Forget(_)))) {
                let y = r[1] - 4.0;
                let out = (TRUSTED - y).max(y + LINE - (TRUSTED + LINES as f32 * LINE)).max(0.0) / LINE;
                let vis = (1.0 - out * 1.8).clamp(0.0, 1.0);
                if vis > 0.0 {
                    i.icon(picture(*kind), (PAD + 14.0, y + LINE / 2.0), 17.0, 1.6, c, 0.85 * a * vis);
                    i.g.text(name, [PAD + 36.0, y, W - 2.0 * PAD - 72.0, LINE], 12.5, 500, -1, c, 0.92 * a * vis);
                    Kit { i, view, c, a: a * vis }.bare(*r, icons::X, 13.0, 1.8, &feels.get(Button::Forget(*id)));
                }
            }
        }
        Page::Enter { digits, state, .. } => {
            i.g.text(t("Pridať podľa kódu", "Add by code"), [50.0, 21.0, W - 100.0, 22.0], 14.5, 600, 0, c, 0.96 * a);
            middle(t("Napíš kód, ktorý ukazuje druhé zariadenie.", "Write the code the other device shows."), 55.0);
            let moved = View { x: view.x + m.shake * view.k, ..view };
            i.view(moved);
            let kit = Kit { i, view: moved, c, a };
            for (n, d) in digits.iter().enumerate() {
                kit.digit([field(n as f32), FIELDS, FIELD.0, FIELD.1], *d, *state == Try::Look, &feels.get(Button::Digit(n)));
            }
            // Fades out behind the last one.
            let on = (6.0 - m.at).clamp(0.0, 1.0) * a;
            let x = field(m.at.min(5.0));
            i.g.rrect_line([x + 1.0, FIELDS + 1.0, FIELD.0 - 2.0, FIELD.1 - 2.0], 13.0, 2.0, active(), on);
            if (m.time * 0.9).fract() < 0.55 {
                i.g.rrect([x + FIELD.0 / 2.0 - 0.8, FIELDS + 16.0, 1.6, FIELD.1 - 32.0], 0.8, c, 0.8 * on * (1.0 - (m.at - m.at.round()).abs() * 4.0).max(0.0));
            }
            i.view(view);
            let says = match state {
                Try::Write => t("Zobrazíš ho tam cez + a Zobraziť môj kód.", "There it is under + and Show my code."),
                Try::Look => t("Hľadám zariadenie…", "Looking for the device…"),
                Try::Wrong => t("Kód nesedí, skús to znova.", "That is not the code, try again."),
                Try::Nobody => t("Nikto v tejto sieti teraz kód neukazuje.", "Nobody on this network shows a code now."),
            };
            i.g.text(says, [PAD, 157.0, W - 2.0 * PAD, 18.0], 12.0, if matches!(state, Try::Wrong | Try::Nobody) { 600 } else { 400 }, 0, c, if matches!(state, Try::Wrong | Try::Nobody) { 0.94 } else { 0.68 } * a);
        }
        Page::Mine { digits, left } => {
            i.g.text(t("Môj kód", "My code"), [50.0, 21.0, W - 100.0, 22.0], 14.5, 600, 0, c, 0.96 * a);
            middle(t("Na druhom zariadení klikni na + a napíš ho tam.", "On the other device click + and write it there."), 55.0);
            for (n, d) in digits.iter().enumerate() {
                kit.digit([field(n as f32), FIELDS, FIELD.0, FIELD.1], *d, left.is_none(), &feels.get(Button::Digit(n)));
            }
            match left {
                Some(s) => {
                    let w = W - 2.0 * PAD - 14.0;
                    i.g.rrect([25.0, 164.0, w, 5.0], 2.5, c, 0.18 * a);
                    i.g.rrect([25.0, 164.0, (w * m.bar).clamp(5.0, w), 5.0], 2.5, active(), a);
                    middle(&format!("{} {}:{:02}", t("Platí raz, ešte", "Good once, for"), s / 60, s % 60), 179.0);
                }
                None => middle(t("Tento kód už neplatí.", "This code is no longer good."), 157.0),
            }
        }
        Page::Added { name, kind } => {
            title(t("Zariadenie pridané", "Device added"), LEFT, 17.0, W - PAD - LEFT);
            line(name, LEFT, 38.0, W - PAD - LEFT);
            i.g.rrect([PAD, 19.0, 40.0, 40.0], 20.0, active(), 0.12 * a);
            i.icon(picture(*kind), (PAD + 20.0, 39.0), 20.0, 1.7, active(), 0.95 * a);
            i.icon(icons::CHECK, (W - PAD - 12.0, 39.0), 20.0, 2.0, active(), 0.95 * a);
        }
        Page::Phone { code, files: n, state } => {
            i.g.text(t("Telefón bez appky", "A phone without an app"), [50.0, 21.0, W - 100.0, 22.0], 14.5, 600, 0, c, 0.96 * a);
            let (x, y) = ((W - CODE) / 2.0, 58.0);
            i.g.rrect([x, y, CODE, CODE], 18.0, WHITE, if matches!(code, Code::Ready(..)) { a } else { 0.14 * a });
            match code {
                Code::Ready(side, dark) => {
                    let k = (CODE - 28.0) / *side as f32;
                    for r in 0..*side {
                        // Runs of dark squares as one piece, so that no gaps show between them.
                        let mut q = 0;
                        while q < *side {
                            let from = q;
                            while q < *side && dark[r * side + q] {
                                q += 1;
                            }
                            if q > from {
                                i.g.rrect([x + 14.0 + from as f32 * k, y + 14.0 + r as f32 * k, (q - from) as f32 * k, k + 0.15], 0.0, [0.0; 3], a);
                            }
                            q += 1;
                        }
                    }
                }
                Code::Making => i.g.text(t("Pripravujem…", "Preparing…"), [x, y, CODE, CODE], 12.5, 500, 0, c, 0.8 * a),
                Code::NoNetwork => {
                    i.icon(icons::WIFI_OFF, (W / 2.0, y + CODE / 2.0 - 16.0), 30.0, 1.6, c, 0.9 * a);
                    i.g.text(t("Počítač nie je v sieti", "This computer is offline"), [x, y + CODE / 2.0 + 8.0, CODE, 20.0], 12.5, 500, 0, c, 0.8 * a);
                }
            }
            let y = y + CODE + 12.0;
            match state {
                Some(s) => i.g.text(s, [PAD, y, W - 2.0 * PAD, 18.0], 12.5, 600, 0, c, 0.92 * a),
                None if *n > 0 => i.g.text(&format!("{} {}", t("Na stiahnutie:", "To download:"), files(*n, sk)), [PAD, y, W - 2.0 * PAD, 18.0], 12.5, 600, 0, c, 0.92 * a),
                None => i.g.text(t("Namier naň foťák telefónu", "Point the phone's camera at it"), [PAD, y, W - 2.0 * PAD, 18.0], 12.5, 600, 0, c, 0.92 * a),
            }
            middle(t("Telefón musí byť na tej istej wifi.", "The phone has to be on the same Wi-Fi."), y + 19.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(id: u64) -> Peer {
        Peer { id, name: "Mac".into(), kind: Kind::Mac, own: false, stage: None, share: 0.0 }
    }
    fn near(n: u64, files: bool) -> Page {
        Page::Near { on: true, me: "PC".into(), files: files.then(|| ("a".into(), 2)), peers: (0..n).map(peer).collect(), late: false }
    }
    fn card(stage: Stage) -> Page {
        Page::Card { job: Card { id: 1, incoming: true, peer: "Mac".into(), kind: Kind::Mac, first: "a".into(), count: 1, total: 1, done: 0, stage, own: false }, rate: 0 }
    }

    #[test]
    fn buttons_are_inside_and_apart() {
        let off = Page::Near { on: false, me: String::new(), files: None, peers: vec![], late: false };
        let phone = Page::Phone { code: Code::Making, files: 0, state: None };
        let trusted = |n: u64| Page::Add { trusted: (0..n).map(|n| (n, "PC".to_string(), Kind::Laptop)).collect() };
        let enter = |state| Page::Enter { digits: ['0'; 6], count: 2, state };
        let mine = |left| Page::Mine { digits: ['0'; 6], left };
        let added = Page::Added { name: "PC".into(), kind: Kind::Laptop };
        assert_eq!(field(5.0) + FIELD.0, W - field(0.0));
        for p in [trusted(0), trusted(4), enter(Try::Write), enter(Try::Nobody), mine(Some(9)), mine(None), added, near(0, false), near(1, false), near(2, true), near(6, true), off, phone, card(Stage::Ask), card(Stage::Moving), card(Stage::Done), card(Stage::Refused)] {
            assert!(p.height() <= MOST);
            let b = p.buttons(0.0);
            assert!(!b.is_empty());
            for (n, (k, r)) in b.iter().enumerate() {
                assert!(r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= W && r[1] + r[3] <= p.height(), "{k:?}");
                assert_eq!(p.at((r[0] + r[2] / 2.0, r[1] + r[3] / 2.0), 0.0), Some(*k));
                for (_, o) in &b[n + 1..] {
                    assert!(r[0] + r[2] <= o[0] + 0.1 || o[0] + o[2] <= r[0] + 0.1 || r[1] + r[3] <= o[1] + 0.1 || o[1] + o[3] <= r[1] + 0.1, "{k:?}");
                }
            }
        }
    }

    #[test]
    fn devices_scroll() {
        let p = near(10, false);
        assert_eq!((last_row(&p), last_row(&near(6, false)), last_row(&near(0, false))), (2, 0, 0));
        let first = (PAD + 20.0, top(false) + 30.0);
        assert_eq!((p.at(first, 0.0), p.at(first, 2.0)), (Some(Button::Device(0)), Some(Button::Device(6))));
        // What is scrolled away cannot be hit under the title or the buttons.
        assert_eq!(p.at((PAD + 20.0, 60.0), 1.0), None);
        assert_eq!(p.at((PAD + 20.0, p.height() - 30.0), 0.0), Some(Button::Pick));
    }
}
