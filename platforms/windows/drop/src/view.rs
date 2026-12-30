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
    No,
    Yes,
    Cancel,
    Hide,
    /// Puts away a card that is over.
    Enough,
    Show,
    Copy,
}

/// A device as it is shown.
#[derive(Clone, PartialEq, Debug)]
pub struct Peer {
    pub id: u64,
    pub name: String,
    pub kind: Kind,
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
    pub text: Option<String>,
}
impl From<&Job> for Card {
    fn from(j: &Job) -> Card {
        Card { id: j.id, incoming: j.incoming, peer: j.peer.clone(), kind: j.kind, first: j.first.clone(), count: j.count, total: j.total, done: j.done.min(j.total), stage: j.stage.clone(), text: j.text.clone() }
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
    if let Page::Near { peers, on: true, .. } = p { rows(peers).saturating_sub(ROWS) } else { 0 }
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
                Stage::Ask if job.text.is_some() => 178.0,
                Stage::Ask => 142.0,
                Stage::Moving | Stage::Waiting => 178.0,
                _ => 126.0,
            },
            Page::Phone { .. } => 60.0 + CODE + 74.0,
        }
    }
    /// Pages that are not alike fade over; the same one only changes.
    pub fn like(&self, o: &Page) -> bool {
        match (self, o) {
            (Page::Near { on: a, .. }, Page::Near { on: b, .. }) => a == b,
            (Page::Card { job: a, .. }, Page::Card { job: b, .. }) => a.id == b.id && a.stage == b.stage,
            (Page::Phone { .. }, Page::Phone { .. }) => true,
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
        match self {
            Page::Near { on, files, peers, .. } => {
                let mut v = vec![(Button::Close, [W - PAD - 24.0, 22.0, 28.0, 28.0]), (Button::Visible, [W - PAD - 24.0 - 10.0 - SWITCH.0, 23.0, SWITCH.0, SWITCH.1])];
                if !on {
                    return v;
                }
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
                Stage::Ask if job.text.is_some() => two(Button::Enough, Button::Copy),
                Stage::Ask => two(Button::No, Button::Yes),
                Stage::Moving | Stage::Waiting => two(Button::Cancel, Button::Hide),
                Stage::Done if job.incoming && job.text.is_none() => two(Button::Enough, Button::Show),
                _ => vec![(Button::Enough, [PAD, y, W - 2.0 * PAD, BUTTON])],
            },
            Page::Phone { .. } => vec![(Button::Back, [PAD - 2.0, 18.0, 28.0, 28.0]), (Button::Close, [W - PAD - 24.0, 18.0, 28.0, 28.0])],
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
        Some(b)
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
        Button::Show => ("Zobraziť", "Show"),
        Button::Copy => ("Kopírovať", "Copy"),
        _ => ("", ""),
    };
    if sk { s } else { e }
}
fn picture(k: Kind) -> &'static str {
    match k {
        Kind::Phone => icons::PHONE,
        Kind::Mac => icons::LAPTOP,
        Kind::Windows | Kind::Computer => icons::MONITOR,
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
            Button::Device(_) => {}
            Button::Yes => kit.main_button(*r, name(*b, sk), &f),
            _ => kit.button(*r, name(*b, sk), &f),
        }
    }
    match p {
        Page::Near { on, me, files, peers, late } => {
            title("Ultra Drop", PAD, 17.0, 200.0);
            let seen = if *on { format!("{} {me}", t("Viditeľný ako", "Visible as")) } else { t("Vypnuté", "Off").into() };
            line(&seen, PAD, 38.0, W - 2.0 * PAD - 92.0);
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
                    middle(t("Nič som nenašiel. Na Macu a mobile otvor appku", "Nothing found. Open the app LocalSend on a Mac"), y + 108.0);
                    middle(t("LocalSend, alebo naskenuj QR kód telefónom.", "or a phone, or scan the QR code with a phone."), y + 124.0);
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
                    if let Some(s) = &job.text {
                        line(t("Poslal ti správu:", "Sent you a message:"), LEFT, 38.0, right);
                        let flat = s.split_whitespace().collect::<Vec<_>>().join(" ");
                        for (n, l) in lines(&flat, W - 2.0 * PAD, 3, |s| i.g.text_width(s, 12.5, 500)).iter().enumerate() {
                            i.g.text(l, [PAD, 66.0 + 17.0 * n as f32, W - 2.0 * PAD, 18.0], 12.5, 500, -1, c, 0.92 * a);
                        }
                    } else {
                        line(&format!("{} {what}", t("Chce ti poslať", "Wants to send you")), LEFT, 38.0, right);
                        line(&first(&job.first, job.count, sk), LEFT, 55.0, right);
                    }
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
        Peer { id, name: "Mac".into(), kind: Kind::Mac, stage: None, share: 0.0 }
    }
    fn near(n: u64, files: bool) -> Page {
        Page::Near { on: true, me: "PC".into(), files: files.then(|| ("a".into(), 2)), peers: (0..n).map(peer).collect(), late: false }
    }
    fn card(stage: Stage, text: bool) -> Page {
        Page::Card { job: Card { id: 1, incoming: true, peer: "Mac".into(), kind: Kind::Mac, first: "a".into(), count: 1, total: 1, done: 0, stage, text: text.then(|| "hi".into()) }, rate: 0 }
    }

    #[test]
    fn buttons_are_inside_and_apart() {
        let off = Page::Near { on: false, me: String::new(), files: None, peers: vec![], late: false };
        let phone = Page::Phone { code: Code::Making, files: 0, state: None };
        for p in [near(0, false), near(1, false), near(2, true), near(6, true), off, phone, card(Stage::Ask, false), card(Stage::Ask, true), card(Stage::Moving, false), card(Stage::Done, false), card(Stage::Refused, false)] {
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
