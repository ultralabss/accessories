//! The glass bubble under the island: a picture or a video, of what, and a cross. Everything in dips
//! of its window.
use crate::{controls::*, draw::*, icons, pics, pick::Mode, surface::Shape};

/// Around the bar inside its window, for the shadow.
pub const MARGIN: f32 = 26.0;
const HIGH: f32 = 50.0;
const PAD: f32 = 5.0;
const SIZE: f32 = 13.0;
/// Between groups, with a thin line in the middle.
const GROUP: f32 = 13.0;
/// What records is red everywhere.
pub const RED: [f32; 3] = [1.0, 0.27, 0.23];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    /// A picture, or a video.
    Film(bool),
    Mode(Mode),
    Sound,
    Mic,
    Close,
}
/// In their order from the left; the last ones of a picture and of a video share a place.
const ALL: [Hit; 9] = [Hit::Film(false), Hit::Film(true), Hit::Mode(Mode::Area), Hit::Mode(Mode::Window), Hit::Mode(Mode::Screen), Hit::Mode(Mode::Text), Hit::Sound, Hit::Mic, Hit::Close];
/// Whether a button is there, for a picture and for a video.
fn there(h: Hit) -> [bool; 2] {
    match h {
        Hit::Mode(Mode::Text) => [true, false],
        Hit::Sound | Hit::Mic => [false, true],
        _ => [true; 2],
    }
}

/// What is switched on, and how far it has moved.
#[derive(Clone, Copy, Default)]
pub struct Look {
    /// 0 a picture .. 1 a video.
    pub film: f32,
    /// Which kind has the glass behind it, 0..3; between two it is on its way.
    pub mark: f32,
    pub sound: bool,
    pub mic: bool,
}

#[derive(Default)]
pub struct Plan {
    /// Left edge and width of each button, for a picture and for a video, from the middle of the bar.
    seg: [Vec<[f32; 2]>; 2],
    /// Width of the bar in both.
    wide: [f32; 2],
    w: f32,
}
pub fn name(h: Hit) -> &'static str {
    match h {
        Hit::Film(false) => crate::t("Snímka", "Photo"),
        Hit::Film(true) => crate::t("Video", "Video"),
        Hit::Mode(Mode::Area) => crate::t("Oblasť", "Area"),
        Hit::Mode(Mode::Window) => crate::t("Okno", "Window"),
        Hit::Mode(Mode::Screen) => crate::t("Obrazovka", "Screen"),
        Hit::Mode(Mode::Text) => crate::t("Text", "Text"),
        Hit::Sound => crate::t("Zvuk", "Sound"),
        Hit::Mic => crate::t("Mikrofón", "Microphone"),
        Hit::Close => "",
    }
}
fn picture(h: Hit, look: &Look) -> &'static str {
    match h {
        Hit::Film(false) => icons::CAMERA,
        Hit::Film(true) => pics::VIDEO,
        Hit::Mode(Mode::Area) => pics::AREA,
        Hit::Mode(Mode::Window) => pics::WINDOW,
        Hit::Mode(Mode::Screen) => pics::SCREEN,
        Hit::Mode(Mode::Text) => pics::TEXT,
        Hit::Sound if look.sound => icons::VOLUME_2,
        Hit::Sound => icons::VOLUME_X,
        Hit::Mic if look.mic => icons::MIC,
        Hit::Mic => icons::MIC_OFF,
        Hit::Close => icons::X,
    }
}
fn between(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl Plan {
    /// `measure` gives the width of a name.
    pub fn new(measure: impl Fn(&str) -> f32) -> Plan {
        let mut wide = [0.0; 2];
        let seg = [0, 1].map(|k| {
            let mut x = PAD;
            let mut all: Vec<[f32; 2]> = ALL
                .into_iter()
                .map(|h| {
                    // A new group begins here.
                    if matches!(h, Hit::Mode(Mode::Area) | Hit::Close) || h == Hit::Sound && k == 1 {
                        x += GROUP;
                    }
                    let w = if h == Hit::Close { HIGH - 2.0 * PAD } else { measure(name(h)).ceil() + 51.0 };
                    let at = x;
                    if there(h)[k] {
                        x += w;
                    }
                    [at, w]
                })
                .collect();
            wide[k] = x + PAD;
            all.iter_mut().for_each(|s| s[0] -= wide[k] / 2.0);
            all
        });
        Plan { seg, wide, w: wide[0].max(wide[1]) + 2.0 * MARGIN }
    }
    pub fn size(&self) -> (f32, f32) {
        (self.w, HIGH + 2.0 * MARGIN)
    }
    pub fn rect(&self, film: f32) -> [f32; 4] {
        let w = between(self.wide[0], self.wide[1], film);
        [(self.w - w) / 2.0, MARGIN, w, HIGH]
    }
    fn place(&self, h: Hit, film: f32) -> [f32; 4] {
        let n = ALL.iter().position(|x| *x == h).unwrap();
        let (a, b) = (self.seg[0][n], self.seg[1][n]);
        [self.w / 2.0 + between(a[0], b[0], film), MARGIN + PAD, between(a[1], b[1], film), HIGH - 2.0 * PAD]
    }
    /// The glass behind the chosen kind; past the ends it goes on a little.
    fn mark(&self, look: &Look) -> [f32; 4] {
        let n = (look.mark.floor().clamp(0.0, 2.0)) as usize;
        let [a, b] = [n, n + 1].map(|n| self.place(Hit::Mode(Mode::ALL[n]), look.film));
        let t = look.mark - n as f32;
        std::array::from_fn(|k| between(a[k], b[k], t))
    }
    pub fn at(&self, (x, y): (f32, f32), film: bool) -> Option<Hit> {
        let on = |r: [f32; 4]| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3];
        let k = film as usize;
        ALL.into_iter().find(|h| there(*h)[k] && on(self.place(*h, k as f32)))
    }
    pub fn all() -> impl Iterator<Item = Hit> {
        ALL.into_iter()
    }
    /// How it comes and goes: from the island above it.
    pub fn view(&self, show: f32) -> View {
        let k = 0.9 + 0.1 * show;
        let v = View::around(k, (self.w / 2.0, MARGIN));
        View { y: v.y - (1.0 - show) * 14.0, ..v }
    }
    pub fn shape(&self, show: f32, film: f32) -> Shape {
        let (v, r) = (self.view(show), self.rect(film));
        Shape { rect: [r[0] * v.k + v.x, r[1] * v.k + v.y, r[2] * v.k, r[3] * v.k], r: HIGH / 2.0 * v.k, attached: false, alpha: show.clamp(0.0, 1.0), tint: 1.0 }
    }
    pub fn draw(&self, i: &Ink, light: f32, show: f32, look: &Look, feels: &Feels<Hit>) {
        let all = show.clamp(0.0, 1.0);
        let view = self.view(show);
        i.view(view);
        let ink = mix(WHITE, [0.09, 0.09, 0.11], light);
        let film = look.film.clamp(0.0, 1.0);
        let [p, f] = [false, true].map(|k| self.place(Hit::Film(k), look.film));
        let kind: [f32; 4] = std::array::from_fn(|k| between(p[k], f[k], look.film));
        let mark = self.mark(look);
        i.g.piece(kind, kind[3] / 2.0, mix(active(), RED, film), POUR + 0.12, 0.0, all);
        i.g.rrect(mark, mark[3] / 2.0, ink, 0.20 * all);
        for h in ALL {
            // What only one of them has gives way before the other comes.
            let a = all
                * match there(h) {
                    [true, false] => (1.0 - 2.0 * film).clamp(0.0, 1.0),
                    [false, true] => (2.0 * film - 1.0).clamp(0.0, 1.0),
                    _ => 1.0,
                };
            if a <= 0.0 {
                continue;
            }
            let s = self.place(h, look.film);
            let f = feels.get(h);
            i.view(pressed(s, &f).within(view));
            let y = s[1] + s[3] / 2.0;
            let over = |m: [f32; 4]| (1.0 - (m[0] - s[0]).abs() / s[2]).clamp(0.0, 1.0);
            let (under, c) = match h {
                // The letters change with the glass that comes under them.
                Hit::Film(_) => (over(kind), mix(ink, mix(on_active(), WHITE, film), over(kind))),
                Hit::Mode(_) => (over(mark), ink),
                _ => (0.0, ink),
            };
            i.g.rrect(s, s[3] / 2.0, ink, 0.10 * f.hover.x * (1.0 - under) * a);
            if h == Hit::Close {
                i.icon(icons::X, (s[0] + s[2] / 2.0, y), 17.0, 1.9, c, a);
            } else {
                // Sound that is off is paler, and its picture is crossed out.
                let a = if matches!(h, Hit::Sound | Hit::Mic) { a * (0.55 + 0.45 * f.on.x.clamp(0.0, 1.0)) } else { a };
                i.icon(picture(h, look), (s[0] + 23.0, y), 18.0, 1.7, c, a);
                i.g.text(name(h), [s[0] + 37.0, s[1], s[2] - 40.0, s[3] - 1.0], SIZE, 600, -1, c, a);
            }
            i.view(view);
            let first = matches!(h, Hit::Mode(Mode::Area) | Hit::Sound | Hit::Close);
            if first {
                i.g.rrect([s[0] - GROUP / 2.0 - 0.5, MARGIN + 15.0, 1.0, HIGH - 30.0], 0.5, ink, 0.22 * a);
            }
        }
    }
}
/// Width of a name in the bar.
pub fn measure(i: &Ink, s: &str) -> f32 {
    i.g.text_width(s, SIZE, 600)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_button_is_found() {
        let p = Plan::new(|s| s.chars().count() as f32 * 7.0);
        for film in [false, true] {
            let mut found = vec![];
            for h in Plan::all().filter(|h| there(*h)[film as usize]) {
                let r = p.place(h, film as u8 as f32);
                assert_eq!(p.at((r[0] + 1.0, r[1] + 1.0), film), Some(h));
                assert_eq!(p.at((r[0] + r[2] - 1.0, r[1] + r[3] - 1.0), film), Some(h));
                found.push(h);
            }
            assert_eq!(found.len(), if film { 8 } else { 7 });
            let (b, close) = (p.rect(film as u8 as f32), p.place(Hit::Close, film as u8 as f32));
            assert!((b[0] + b[2] - PAD - close[0] - close[2]).abs() < 0.01 && b[0] >= MARGIN - 0.01);
            assert_eq!(p.at((b[0] + 1.0, MARGIN + 1.0), film), None);
        }
    }

    #[test]
    fn the_mark_goes_from_kind_to_kind() {
        let p = Plan::new(|s| s.chars().count() as f32 * 7.0);
        for (n, m) in Mode::ALL.into_iter().enumerate() {
            let (a, b) = (p.mark(&Look { mark: n as f32, ..Default::default() }), p.place(Hit::Mode(m), 0.0));
            assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01));
        }
    }
}
