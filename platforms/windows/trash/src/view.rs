//! The panel: a question, the progress and how it ended.
use crate::{controls::*, draw::*, icons, surface::Shape, words::*};

pub const W: f32 = 348.0;
/// Room around the panel for its shadow and for the bounce.
pub const MARGIN: f32 = 34.0;
const PAD: f32 = 20.0;
const LEFT: f32 = PAD + 40.0 + 14.0;
const BUTTON: f32 = 34.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Button {
    Empty,
    /// Leaves without deleting anything.
    No,
    Stop,
    Hide,
    /// Shows what is left.
    Show,
    Close,
}

/// What the panel shows.
#[derive(Clone, PartialEq, Debug)]
pub enum Stage {
    Reading,
    Ask { entries: u64, bytes: u64 },
    Working { share: f32, name: String, items: u64, bytes: u64, speed: u64, stopping: bool },
    /// `left` of the entries could not be deleted.
    Done { items: u64, bytes: u64, secs: f32, left: u64 },
    Stopped { items: u64, bytes: u64 },
    Nothing,
}

impl Stage {
    pub fn height(&self) -> f32 {
        match self {
            Stage::Reading | Stage::Nothing => 80.0,
            Stage::Ask { .. } => 144.0,
            Stage::Working { .. } => 178.0,
            Stage::Done { left: 0, .. } => 80.0,
            Stage::Done { .. } => 162.0,
            Stage::Stopped { .. } => 162.0,
        }
    }
    /// Buttons from left to right; the last one is the main one where it is tinted.
    pub fn buttons(&self) -> Vec<(Button, [f32; 4])> {
        let two = |a, b| {
            let (w, y) = ((W - 2.0 * PAD - 10.0) / 2.0, self.height() - PAD + 2.0 - BUTTON);
            vec![(a, [PAD, y, w, BUTTON]), (b, [PAD + w + 10.0, y, w, BUTTON])]
        };
        match self {
            Stage::Ask { .. } => two(Button::No, Button::Empty),
            Stage::Working { .. } => two(Button::Stop, Button::Hide),
            Stage::Done { left: 1.., .. } | Stage::Stopped { .. } => two(Button::Show, Button::Close),
            _ => vec![],
        }
    }
    pub fn at(&self, p: (f32, f32)) -> Option<Button> {
        self.buttons().into_iter().find(|(_, r)| p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3]).map(|b| b.0)
    }
}

pub fn shape(k: f32, h: f32, alpha: f32) -> Shape {
    let (w, t) = (W * k, h * k);
    Shape { rect: [MARGIN + (W - w) / 2.0, MARGIN + (h - t) / 2.0, w, t], r: 26.0 * k, attached: false, alpha, tint: 0.0 }
}

fn name(b: Button, sk: bool) -> &'static str {
    let (s, e) = match b {
        Button::Empty => ("Vyprázdniť", "Empty"),
        Button::No => ("Nechať tak", "Cancel"),
        Button::Stop => ("Zastaviť", "Stop"),
        Button::Hide => ("Skryť", "Hide"),
        Button::Show => ("Otvoriť Kôš", "Open Recycle Bin"),
        Button::Close => ("Zavrieť", "Close"),
    };
    if sk { s } else { e }
}

/// `bar` is the shown progress, `a` how visible the contents are.
pub fn draw(i: &Ink, s: &Stage, sk: bool, light: f32, bar: f32, feels: &Feels<Button>, view: View, a: f32) {
    let c = [1.0 - light; 3];
    let kit = Kit { i, view, c, a };
    let t = |s: &'static str, e: &'static str| if sk { s } else { e };
    let right = W - PAD - LEFT;
    let (mut picture, mut ink) = (icons::TRASH, c);
    let head = |title: &str, line: &str, w: f32| {
        i.g.text(title, [LEFT, 19.0, w, 22.0], 14.5, 600, -1, c, 0.96 * a);
        i.g.text(line, [LEFT, 41.0, right, 18.0], 12.0, 400, -1, c, 0.68 * a);
    };
    match s {
        Stage::Reading => head(t("Vyprázdniť Kôš", "Empty Recycle Bin"), t("Pozerám, čo v ňom je…", "Looking what is in it…"), right),
        Stage::Nothing => head(t("Kôš je prázdny", "The Recycle Bin is empty"), t("Nie je čo mazať.", "There is nothing to delete."), right),
        Stage::Ask { entries, bytes } => {
            head(t("Vyprázdniť Kôš?", "Empty the Recycle Bin?"), &format!("{} · {}", items(*entries, sk), size(*bytes, sk)), right);
            i.g.text(t("Zmazané súbory sa už nedajú obnoviť.", "Deleted files cannot be brought back."), [LEFT, 58.0, right, 18.0], 12.0, 400, -1, c, 0.68 * a);
        }
        Stage::Working { share, name, items: n, bytes, speed, stopping } => {
            head(if *stopping { t("Zastavujem…", "Stopping…") } else { t("Vyprázdňujem Kôš", "Emptying the Recycle Bin") }, name, right - 48.0);
            i.g.text(&format!("{} %", (share * 100.0).floor()), [W - PAD - 48.0, 19.0, 48.0, 22.0], 14.0, 600, 1, c, 0.9 * a);
            let w = W - 2.0 * PAD;
            i.g.rrect([PAD, 78.0, w, 7.0], 3.5, c, 0.18 * a);
            i.g.rrect([PAD, 78.0, (w * bar).clamp(7.0, w), 7.0], 3.5, accent(), a);
            i.g.text(&format!("{} · {}", items(*n, sk), size(*bytes, sk)), [PAD, 94.0, w, 18.0], 12.0, 500, -1, c, 0.72 * a);
            if *speed > 0 {
                i.g.text(&format!("{}/s", number(*speed, sk)), [PAD, 94.0, w, 18.0], 12.0, 500, 1, c, 0.72 * a);
            }
        }
        Stage::Done { items: n, bytes, secs, left } => {
            let line = format!("{} · {}", items(*n, sk), size(*bytes, sk));
            if *left == 0 {
                (picture, ink) = (icons::CHECK, accent());
                head(t("Kôš je prázdny", "The Recycle Bin is empty"), &format!("{line} · {}", time(*secs, sk)), right);
            } else {
                picture = icons::ALERT;
                head(t("Niečo v Koši ostalo", "Something was left behind"), &format!("{}: {}", t("Zmazané", "Deleted"), line), right);
                let one = if sk { format!("Zmazať sa nedalo: {}.", items(*left, sk)) } else { format!("Could not be deleted: {}.", items(*left, sk)) };
                i.g.text(&one, [LEFT, 59.0, right, 18.0], 12.0, 400, -1, c, 0.68 * a);
                i.g.text(t("Asi ich práve používa iný program.", "Another program is probably using it."), [LEFT, 77.0, right, 18.0], 12.0, 400, -1, c, 0.68 * a);
            }
        }
        Stage::Stopped { items: n, bytes } => {
            picture = icons::ALERT;
            head(t("Zastavené", "Stopped"), &format!("{}: {} · {}", t("Zmazané", "Deleted"), items(*n, sk), size(*bytes, sk)), right);
            i.g.text(t("Zvyšok ostal v Koši. Rozrobené priečinky", "The rest is still in the bin. Folders that"), [LEFT, 59.0, right, 18.0], 12.0, 400, -1, c, 0.68 * a);
            i.g.text(t("v ňom už nemusia byť celé.", "were being deleted may be incomplete."), [LEFT, 77.0, right, 18.0], 12.0, 400, -1, c, 0.68 * a);
        }
    }
    i.g.rrect([PAD, 20.0, 40.0, 40.0], 20.0, ink, 0.12 * a);
    i.icon(picture, (PAD + 20.0, 40.0), 20.0, 1.7, ink, 0.95 * a);
    for (b, r) in s.buttons() {
        if b == Button::Empty { kit.main_button(r, name(b, sk), &feels.get(b)) } else { kit.button(r, name(b, sk), &feels.get(b)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_are_inside_and_apart() {
        for s in [Stage::Ask { entries: 1, bytes: 1 }, Stage::Stopped { items: 0, bytes: 0 }, Stage::Done { items: 0, bytes: 0, secs: 0.0, left: 1 }] {
            let b = s.buttons();
            assert!(b.iter().all(|(_, r)| r[0] >= PAD && r[0] + r[2] <= W - PAD + 0.1 && r[1] + r[3] < s.height()));
            assert!(b[0].1[0] + b[0].1[2] < b[1].1[0]);
            assert_eq!(s.at((b[1].1[0] + 5.0, b[1].1[1] + 5.0)), Some(b[1].0));
        }
        assert_eq!(Stage::Nothing.at((100.0, 40.0)), None);
    }
}
