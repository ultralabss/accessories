//! The glass bar at the bottom: what to take, and a cross. Everything in dips of its window.
use crate::{controls::*, draw::*, icons, pics, pick::Mode, surface::Shape};

/// Around the bar inside its window, for the shadow.
pub const MARGIN: f32 = 26.0;
const HIGH: f32 = 50.0;
const PAD: f32 = 5.0;
const SIZE: f32 = 13.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Mode(Mode),
    Close,
}

#[derive(Default)]
pub struct Plan {
    seg: Vec<[f32; 4]>,
    close: [f32; 4],
    pub w: f32,
}
pub fn name(m: Mode) -> &'static str {
    match m {
        Mode::Area => crate::t("Oblasť", "Area"),
        Mode::Window => crate::t("Okno", "Window"),
        Mode::Screen => crate::t("Obrazovka", "Screen"),
        Mode::Text => crate::t("Text", "Text"),
    }
}
fn picture(m: Mode) -> &'static str {
    match m {
        Mode::Area => pics::AREA,
        Mode::Window => pics::WINDOW,
        Mode::Screen => pics::SCREEN,
        Mode::Text => pics::TEXT,
    }
}

impl Plan {
    /// `measure` gives the width of a name.
    pub fn new(measure: impl Fn(&str) -> f32) -> Plan {
        let mut x = MARGIN + PAD;
        let h = HIGH - 2.0 * PAD;
        let mut seg = vec![];
        for m in Mode::ALL {
            let w = measure(name(m)).ceil() + 51.0;
            seg.push([x, MARGIN + PAD, w, h]);
            x += w;
        }
        x += 13.0;
        Plan { seg, close: [x, MARGIN + PAD, h, h], w: x + h + PAD + MARGIN }
    }
    pub fn size(&self) -> (f32, f32) {
        (self.w, HIGH + 2.0 * MARGIN)
    }
    pub fn rect(&self) -> [f32; 4] {
        [MARGIN, MARGIN, self.w - 2.0 * MARGIN, HIGH]
    }
    pub fn mark(&self, m: Mode) -> [f32; 4] {
        self.seg[Mode::ALL.iter().position(|x| *x == m).unwrap()]
    }
    pub fn at(&self, (x, y): (f32, f32)) -> Option<Hit> {
        let on = |r: &[f32; 4]| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3];
        Mode::ALL.into_iter().find(|m| on(&self.mark(*m))).map(Hit::Mode).or(on(&self.close).then_some(Hit::Close))
    }
    pub fn all() -> impl Iterator<Item = Hit> {
        Mode::ALL.into_iter().map(Hit::Mode).chain([Hit::Close])
    }
    /// How it comes and goes: from a little below.
    pub fn view(&self, show: f32) -> View {
        let k = 0.94 + 0.06 * show;
        let v = View::around(k, (self.w / 2.0, MARGIN + HIGH / 2.0));
        View { y: v.y + (1.0 - show) * 10.0, ..v }
    }
    pub fn shape(&self, show: f32) -> Shape {
        let (v, r) = (self.view(show), self.rect());
        Shape { rect: [r[0] * v.k + v.x, r[1] * v.k + v.y, r[2] * v.k, r[3] * v.k], r: HIGH / 2.0 * v.k, attached: false, alpha: show.clamp(0.0, 1.0), tint: 1.0 }
    }
    /// `mark` is the left edge and the width of the glass behind the chosen one.
    pub fn draw(&self, i: &Ink, light: f32, show: f32, mark: [f32; 2], feels: &Feels<Hit>) {
        let a = show.clamp(0.0, 1.0);
        let view = self.view(show);
        i.view(view);
        let ink = mix(WHITE, [0.09, 0.09, 0.11], light);
        let r = [mark[0], MARGIN + PAD, mark[1], HIGH - 2.0 * PAD];
        i.g.piece(r, r[3] / 2.0, active(), POUR + 0.12, 0.0, a);
        for (n, m) in Mode::ALL.into_iter().enumerate() {
            let s = self.seg[n];
            let f = feels.get(Hit::Mode(m));
            i.view(pressed(s, &f).within(view));
            // The letters change with the glass that comes under them.
            let under = (1.0 - (mark[0] - s[0]).abs() / s[2]).clamp(0.0, 1.0);
            let c = mix(ink, on_active(), under);
            i.g.rrect(s, s[3] / 2.0, ink, 0.10 * f.hover.x * (1.0 - under) * a);
            let y = s[1] + s[3] / 2.0;
            i.icon(picture(m), (s[0] + 23.0, y), 18.0, 1.7, c, a);
            i.g.text(name(m), [s[0] + 37.0, s[1], s[2] - 40.0, s[3] - 1.0], SIZE, 600, -1, c, a);
            i.view(view);
        }
        let c = self.close;
        i.g.rrect([c[0] - 7.0, MARGIN + 15.0, 1.0, HIGH - 30.0], 0.5, ink, 0.22 * a);
        let f = feels.get(Hit::Close);
        i.view(pressed(c, &f).within(view));
        i.g.rrect(c, c[3] / 2.0, ink, 0.12 * f.hover.x * a);
        i.icon(icons::X, (c[0] + c[2] / 2.0, c[1] + c[3] / 2.0), 17.0, 1.9, ink, a);
        i.view(view);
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
        for h in Plan::all() {
            let r = if let Hit::Mode(m) = h { p.mark(m) } else { p.close };
            assert_eq!(p.at((r[0] + 1.0, r[1] + 1.0)), Some(h));
            assert_eq!(p.at((r[0] + r[2] - 1.0, r[1] + r[3] - 1.0)), Some(h));
        }
        assert_eq!(p.at((MARGIN + 1.0, MARGIN + 1.0)), None);
        assert!(p.close[0] + p.close[2] + PAD + MARGIN == p.size().0);
    }
}
