//! The panel: which program is locked and how to open it.
use crate::{controls::*, draw::*, field::*, icons, model, surface::Shape};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

pub const W: f32 = 340.0;
/// Room around the panel for its shadow and for the bounce.
pub const MARGIN: f32 = 34.0;
/// The tallest a panel gets.
pub const TALL: f32 = 224.0;
const PAD: f32 = 20.0;
const LEFT: f32 = PAD + 44.0 + 14.0;
const BUTTON: f32 = 34.0;
const FIELD: [f32; 4] = [PAD, 80.0, W - 2.0 * PAD, 34.0];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Button {
    No,
    /// Checks what was typed, or asks Windows Hello again.
    Go,
    /// Types the PIN instead.
    UsePin,
    UseHello,
    Forgot,
    /// Back from what was forgotten.
    Back,
    Reset,
    Field,
}

/// What the panel is for.
#[derive(Clone, PartialEq, Debug)]
pub enum What {
    /// Opens a locked program.
    Open(String),
    /// Changes the lock in settings.
    Change,
    /// Adds Windows Hello or a PIN for the first time.
    Begin,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage {
    /// Windows asks by itself. `pin`: there is one as well; `failed`: it did not work at all;
    /// `first`: it is only being set up, so there is nothing to give up yet.
    Hello { busy: bool, pin: bool, failed: bool, first: bool },
    /// `wait`: seconds until the next try; `gone`: minutes until the lock goes away because the PIN was forgotten.
    Pin { wrong: bool, busy: bool, wait: u64, hello: bool, gone: Option<u64> },
    New { short: bool },
    Again { wrong: bool, busy: bool },
    Forgot,
}
impl Stage {
    pub fn types(self) -> bool {
        matches!(self, Stage::Pin { .. } | Stage::New { .. } | Stage::Again { .. })
    }
    fn link(self) -> Option<Button> {
        match self {
            Stage::Hello { busy: false, pin: true, .. } => Some(Button::UsePin),
            Stage::Hello { failed: true, pin: false, first: false, .. } => Some(Button::Forgot),
            Stage::Pin { hello: true, .. } => Some(Button::UseHello),
            Stage::Pin { gone: None, .. } => Some(Button::Forgot),
            _ => None,
        }
    }
    pub fn height(self) -> f32 {
        let base = match self {
            Stage::Hello { .. } => 136.0,
            Stage::Forgot => 176.0,
            _ => 178.0,
        };
        base + if self.link().is_some() { 26.0 } else { 0.0 }
    }
    /// Buttons with their places; the second one is the main one.
    pub fn buttons(self) -> Vec<(Button, [f32; 4])> {
        let link = self.link();
        let y = self.height() - PAD + 2.0 - BUTTON - if link.is_some() { 26.0 } else { 0.0 };
        let w = (W - 2.0 * PAD - 10.0) / 2.0;
        let (a, b) = if self == Stage::Forgot { (Button::Back, Button::Reset) } else { (Button::No, Button::Go) };
        let mut v = vec![(a, [PAD, y, w, BUTTON]), (b, [PAD + w + 10.0, y, w, BUTTON])];
        v.extend(link.map(|l| (l, [W / 2.0 - 75.0, y + BUTTON + 7.0, 150.0, 22.0])));
        if self.types() {
            v.push((Button::Field, FIELD));
        }
        v
    }
    pub fn at(self, p: (f32, f32)) -> Option<Button> {
        self.buttons().into_iter().find(|(_, r)| p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3]).map(|b| b.0)
    }
    /// Whether a click on this does something now.
    pub fn takes(self, b: Button) -> bool {
        b != Button::Go || !matches!(self, Stage::Hello { busy: true, .. } | Stage::Pin { busy: true, .. } | Stage::Pin { wait: 1.., .. } | Stage::Again { busy: true, .. })
    }
}
/// The place of a letter in the field under the pointer.
pub fn in_field(x: f32) -> (f32, f32) {
    (x - FIELD[0], FIELD[2])
}

pub fn shape(k: f32, h: f32, alpha: f32, dx: f32) -> Shape {
    let (w, t) = (W * k, h * k);
    Shape { rect: [MARGIN + (W - w) / 2.0 + dx, MARGIN + (h - t) / 2.0, w, t], r: 26.0 * k, attached: false, alpha, tint: 0.0 }
}

fn title(what: &What, s: Stage, sk: bool) -> String {
    let t = |s: &str, e: &str| if sk { s } else { e }.to_string();
    match (s, what) {
        (Stage::New { .. }, _) => t("Nový PIN", "New PIN"),
        (Stage::Again { .. }, _) => t("Zopakuj PIN", "Repeat the PIN"),
        (Stage::Forgot, _) => t("Neviem odomknúť", "I cannot unlock"),
        (_, What::Open(name)) => name.clone(),
        (_, What::Change) => t("Zmena zámku", "Change the lock"),
        (_, What::Begin) => t("Zámok appiek", "App lock"),
    }
}
/// The line under the title, and whether it is a warning.
fn line(what: &What, s: Stage, sk: bool) -> (String, bool) {
    let t = |s: &str, e: &str| if sk { s } else { e }.to_string();
    let open = matches!(what, What::Open(_));
    match s {
        Stage::Hello { failed: true, .. } => (t("Windows Hello teraz nefunguje.", "Windows Hello does not work now."), true),
        Stage::Hello { .. } if open => (t("Zamknuté. Odomkni cez Windows Hello.", "Locked. Unlock with Windows Hello."), false),
        Stage::Hello { .. } => (t("Potvrď cez Windows Hello.", "Confirm with Windows Hello."), false),
        Stage::Pin { wait: n @ 1.., .. } => (if sk { format!("Priveľa pokusov. Skús to o {n} s.") } else { format!("Too many tries. Wait {n} s.") }, true),
        Stage::Pin { wrong: true, .. } => (t("Nesprávny PIN.", "Wrong PIN."), true),
        Stage::Pin { gone: Some(m), .. } => (if sk { format!("Zámok sa vypne o {} min.", m.max(1)) } else { format!("The lock turns off in {} min.", m.max(1)) }, false),
        Stage::Pin { .. } if open => (t("Zamknuté. Zadaj PIN zámku.", "Locked. Enter the lock's PIN."), false),
        Stage::Pin { .. } => (t("Zadaj terajší PIN zámku.", "Enter the lock's present PIN."), false),
        Stage::New { short } => (if sk { format!("{} až {} číslic, iný ako do banky.", model::LEAST, model::MOST) } else { format!("{} to {} digits, not your bank's.", model::LEAST, model::MOST) }, short),
        Stage::Again { wrong: true, .. } => (t("PIN sa nezhoduje.", "The PINs differ."), true),
        Stage::Again { .. } => (t("Aby sa v ňom nestala chyba.", "To be sure there is no mistake."), false),
        Stage::Forgot => (t("Zámok sa dá zrušiť o hodinu.", "The lock can be removed in an hour."), false),
    }
}
fn name(b: Button, what: &What, s: Stage, sk: bool) -> &'static str {
    let (s, e) = match b {
        Button::No => ("Zrušiť", "Cancel"),
        Button::Go => match (s, what) {
            (Stage::Hello { .. }, _) => ("Windows Hello", "Windows Hello"),
            (Stage::New { .. }, _) => ("Ďalej", "Next"),
            (Stage::Again { .. }, _) => ("Uložiť", "Save"),
            (_, What::Open(_)) => ("Odomknúť", "Unlock"),
            _ => ("Potvrdiť", "Confirm"),
        },
        Button::UsePin => ("Použiť PIN zámku", "Use the lock's PIN"),
        Button::UseHello => ("Použiť Windows Hello", "Use Windows Hello"),
        Button::Forgot => ("Neviem odomknúť", "I cannot unlock"),
        Button::Back => ("Späť", "Back"),
        Button::Reset => ("Zrušiť o hodinu", "Remove in 1 hour"),
        Button::Field => ("", ""),
    };
    if sk { s } else { e }
}

pub struct Paint<'a> {
    pub what: &'a What,
    pub stage: Stage,
    pub sk: bool,
    pub light: f32,
    pub feels: &'a Feels<Button>,
    pub view: View,
    /// How visible the contents are.
    pub a: f32,
    pub field: &'a Field,
    pub caret: bool,
    pub icon: Option<&'a ID2D1Bitmap1>,
}
pub fn draw(i: &Ink, p: Paint) {
    let (s, sk, a) = (p.stage, p.sk, p.a);
    let c = [1.0 - p.light; 3];
    let kit = Kit { i, view: p.view, c, a };
    let right = W - PAD - LEFT;
    i.g.text(&title(p.what, s, sk), [LEFT, 20.0, right, 22.0], 14.5, 600, -1, c, 0.96 * a);
    let (text, warn) = line(p.what, s, sk);
    // Red alone is hard to read on glass, so the words stay in the colour of the text.
    i.g.text(&text, [LEFT, 42.0, right, 18.0], 12.0, if warn { 600 } else { 400 }, -1, c, if warn { 0.95 } else { 0.68 } * a);
    match p.icon {
        Some(b) => {
            i.picture(b, [PAD, 19.0, 44.0, 44.0], a);
            i.g.rrect([PAD + 28.0, 47.0, 20.0, 20.0], 10.0, active(), a);
            i.icon(icons::LOCK, (PAD + 38.0, 56.6), 11.5, 2.2, on_active(), a);
        }
        None => {
            i.g.rrect([PAD, 19.0, 44.0, 44.0], 22.0, c, 0.12 * a);
            i.icon(icons::LOCK, (PAD + 22.0, 40.5), 21.0, 1.7, c, 0.95 * a);
        }
    }
    if s == Stage::Forgot {
        let l = if sk {
            ["Potom sa všetky appky odomknú a PIN sa zmaže.", "Kto dovtedy appku odomkne, zrušenie zastaví."]
        } else {
            ["Then all apps are unlocked and the PIN is deleted.", "Unlocking an app before that stops the removal."]
        };
        for (n, l) in l.iter().enumerate() {
            i.g.text(l, [PAD, 78.0 + 17.0 * n as f32, W - 2.0 * PAD, 17.0], 11.5, 400, -1, c, 0.72 * a);
        }
    }
    for (b, r) in s.buttons() {
        let f = p.feels.get(b);
        let words = name(b, p.what, s, sk);
        match b {
            Button::Field => p.field.draw(i, r, "PIN", Look { ink: c, tint: active(), a, focus: true, wrong: warn && !matches!(s, Stage::New { .. }), caret: p.caret }),
            Button::Go if s.takes(b) => kit.main_button(r, words, &f),
            Button::Go => Kit { a: a * 0.45, ..kit }.button(r, words, &f),
            Button::UsePin | Button::UseHello | Button::Forgot => i.g.text(words, r, 11.5, 500, 0, c, (0.62 + 0.34 * f.hover.x) * a),
            _ => kit.button(r, words, &f),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_inside_and_apart() {
        let all = [Stage::Hello { busy: false, pin: true, failed: false, first: false }, Stage::Hello { busy: true, pin: false, failed: false, first: false }, Stage::Pin { wrong: false, busy: false, wait: 0, hello: false, gone: None }, Stage::New { short: false }, Stage::Forgot];
        for s in all {
            let b = s.buttons();
            assert!(s.height() <= TALL);
            for (n, (k, r)) in b.iter().enumerate() {
                assert!(r[0] >= PAD && r[0] + r[2] <= W - PAD + 0.1 && r[1] > 63.0 && r[1] + r[3] < s.height(), "{s:?} {k:?}");
                assert_eq!(s.at((r[0] + r[2] / 2.0, r[1] + 3.0)), Some(*k));
                assert!(b[..n].iter().all(|(_, o)| r[0] >= o[0] + o[2] || o[0] >= r[0] + r[2] || r[1] >= o[1] + o[3] || o[1] >= r[1] + r[3]));
            }
        }
        // There is always a way out for somebody who cannot unlock.
        assert!(all[2].buttons().iter().any(|b| b.0 == Button::Forgot));
        assert!(Stage::Hello { busy: false, pin: false, failed: true, first: false }.buttons().iter().any(|b| b.0 == Button::Forgot));
        assert!(!Stage::Pin { wrong: true, busy: false, wait: 3, hello: false, gone: None }.takes(Button::Go));
    }
}
