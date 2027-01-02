//! Buttons, tiles, switches and sliders in liquid glass, the same everywhere. See README.md.
//!
//! Included with `#[path]` by crates that have `draw`, `surface` and `icons` as modules.
#![allow(dead_code)]
use crate::{draw::*, icons, surface::Tile};

/// Corner radius of a tile.
pub const ROUND: f32 = 18.0;
/// Between tiles.
pub const GAP: f32 = 8.0;
/// Part of a wide tile that belongs to its icon.
pub const ICON: f32 = 48.0;
/// Height of a slider tile, and where in it the track lies.
pub const SLIDER: f32 = 62.0;
/// Height of a tile with an icon over its name, and the size of the letters.
pub const SMALL: f32 = 70.0;
/// Height of a `contact`.
pub const CONTACT: f32 = 100.0;
/// Height of a `level`.
pub const LEVEL: f32 = 46.0;
const NAME: f32 = 10.2;
const TRACK_Y: f32 = 42.0;
/// Note of a row that is the chosen one.
pub const TICK: &str = "\u{2713}";

/// How much of the accent colour is poured into glass that is switched on; the rest stays clear.
pub const POUR: f32 = 0.74;
/// Size of a switch; a button of this size can also be dragged.
pub const SWITCH: (f32, f32) = (44.0, 26.0);

/// How one button feels right now, all 0..1.
#[derive(Clone, Copy, Debug)]
pub struct Feel {
    pub press: Spring,
    pub on: Spring,
    pub hover: Spring,
}

/// The state of all buttons of a panel, by whatever names them.
#[derive(Clone, Debug)]
pub struct Feels<K>(Vec<(K, Feel)>);
impl<K> Default for Feels<K> {
    fn default() -> Self {
        Feels(vec![])
    }
}
impl<K: Copy + PartialEq> Feels<K> {
    /// Puts a switch that is dragged where the pointer has it, 0..1.
    pub fn pull(&mut self, k: K, on: f32) {
        if let Some(f) = self.0.iter_mut().find(|f| f.0 == k) {
            f.1.on = Spring { x: f.1.on.x + (on - f.1.on.x) * 0.5, v: 0.0, to: on };
        }
    }
    pub fn get(&self, k: K) -> Feel {
        let none = Spring::at(0.0);
        self.0.iter().find(|f| f.0 == k).map_or(Feel { press: none, on: none, hover: none }, |f| f.1)
    }
    pub fn down(&mut self, k: K) {
        if let Some(f) = self.0.iter_mut().find(|f| f.0 == k) {
            f.1.press.to = 1.0;
        }
    }
    /// Springs back past its size, also after a click too short to be seen.
    pub fn up(&mut self) {
        for (_, f) in self.0.iter_mut().filter(|f| f.1.press.to > 0.0) {
            f.press.x = f.press.x.max(0.7);
            f.press.to = 0.0;
        }
    }
    /// Advances everything; true while something moves. `now` lists the buttons there are and
    /// which are switched on. New ones start as they are, without a movement.
    pub fn step(&mut self, dt: f32, reduced: bool, now: impl Iterator<Item = (K, bool)>, hot: Option<K>) -> bool {
        let mut moving = false;
        let mut list = vec![];
        for (k, on) in now {
            if list.iter().any(|f: &(K, Feel)| f.0 == k) {
                continue;
            }
            let (on, hover) = (on as u8 as f32, (hot == Some(k)) as u8 as f32);
            let mut f = self.0.iter().find(|f| f.0 == k).map_or(Feel { press: Spring::at(0.0), on: Spring::at(on), hover: Spring::at(0.0) }, |f| f.1);
            (f.on.to, f.hover.to) = (on, hover);
            if reduced {
                moving |= [f.press, f.on, f.hover].iter().any(|s| s.x != s.to);
                f = Feel { press: Spring::at(0.0), on: Spring::at(on), hover: Spring::at(hover) };
            } else {
                // The same bounce as a click on the island.
                moving |= f.press.step(dt, 620.0, 17.0, 0.004);
                moving |= f.on.step(dt, 380.0, 23.0, 0.003);
                // Slow, without a swing.
                moving |= f.hover.step(dt, 70.0, 17.0, 0.004);
            }
            list.push((k, f));
        }
        self.0 = list;
        moving
    }
}

/// A place that shrinks when pressed and springs out when let go.
pub fn pressed(r: [f32; 4], f: &Feel) -> View {
    // About the same distance whatever the size, as on the island.
    let k = 1.0 - f.press.x * (7.0 / r[2].min(150.0)).min(0.12);
    View::around(k, (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0))
}
fn moved(r: [f32; 4], v: View) -> [f32; 4] {
    [r[0] * v.k + v.x, r[1] * v.k + v.y, r[2] * v.k, r[3] * v.k]
}
/// The glass of a tile; `view` is what its panel is drawn with.
pub fn glass(r: [f32; 4], f: &Feel, fill: f32, view: View, alpha: f32) -> Tile {
    let v = pressed(r, f).within(view);
    Tile { rect: moved(r, v), r: ROUND * v.k, fill: fill * POUR, alpha, glow: f.hover.x }
}
/// The colour between two.
pub fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// Draws the contents of controls. `c` is the text colour, `a` how visible everything is.
pub struct Kit<'a> {
    pub i: &'a Ink,
    pub view: View,
    pub c: [f32; 3],
    pub a: f32,
}
impl Kit<'_> {
    /// Draws pressed in; everything in dips of the panel.
    pub fn bounce(&self, r: [f32; 4], f: &Feel, draw: impl FnOnce()) {
        self.i.view(pressed(r, f).within(self.view));
        draw();
        self.i.view(self.view);
    }

    /// Icon in a disc, name and a line under it. The disc is a button of its own (`icon`), the
    /// rest of the tile (`body`) opens more, which the arrow says while the pointer is there.
    pub fn wide(&self, r: [f32; 4], picture: &'static str, name: &str, note: &str, icon: &Feel, body: &Feel) {
        self.tile(r, picture, name, note, icon, body, 1.0);
    }
    /// The same with nothing more to open: all of it is one switch, without an arrow.
    pub fn plain(&self, r: [f32; 4], picture: &'static str, name: &str, note: &str, f: &Feel) {
        self.tile(r, picture, name, note, &Feel { press: Spring::at(0.0), ..*f }, f, 0.0);
    }
    fn tile(&self, r: [f32; 4], picture: &'static str, name: &str, note: &str, icon: &Feel, body: &Feel, arrow: f32) {
        let (i, c, a) = (self.i, self.c, self.a);
        self.bounce(r, body, || {
            i.g.text(name, [r[0] + 51.0, r[1] + 9.0, r[2] - 72.0, 18.0], 12.5, 600, -1, c, 0.96 * a);
            i.g.text(note, [r[0] + 51.0, r[1] + 26.0, r[2] - 72.0, 16.0], 11.0, 400, -1, c, 0.66 * a);
            let h = body.hover.x.max(icon.hover.x).clamp(0.0, 1.0);
            i.icon(icons::CHEVRON_RIGHT, (r[0] + r[2] - 16.0 + 3.0 * h, r[1] + r[3] / 2.0), 14.0, 1.7, c, 0.75 * h * arrow * a);
        });
        let d = [r[0] + 9.0, r[1] + r[3] / 2.0 - 17.0, 34.0, 34.0];
        // Pressed with the tile as well.
        let both = Feel { press: Spring::at(body.press.x * 0.4 + icon.press.x * 1.6), ..*icon };
        self.bounce(d, &both, || {
            let (x, y) = (d[0] + 17.0, d[1] + 17.0);
            self.piece(d, icon, icon.on.x);
            i.icon(picture, (x, y), 16.0, 1.7, mix(c, on_active(), icon.on.x), a);
        });
    }
    /// Round glass with the accent colour poured in by `on`, which may swing a little past 1.
    fn piece(&self, r: [f32; 4], f: &Feel, on: f32) {
        let k = 1.0 + 0.6 * (on - on.clamp(0.0, 1.0));
        let (w, h) = (r[2] * k, r[3] * k);
        self.i.g.piece([r[0] + (r[2] - w) / 2.0, r[1] + (r[3] - h) / 2.0, w, h], h / 2.0, active(), on * POUR, f.hover.x, self.a);
    }
    /// White, and a larger bubble of glass while it is held (`press`).
    fn knob(&self, (x, y): (f32, f32), (w, h): (f32, f32), press: f32) {
        let p = press.clamp(0.0, 1.0);
        if p < 1.0 {
            self.i.g.rrect([x - w / 2.0, y - h / 2.0 + 0.7, w, h], h / 2.0, [0.0; 3], 0.16 * (1.0 - p) * self.a);
            self.i.g.rrect([x - w / 2.0, y - h / 2.0, w, h], h / 2.0, WHITE, (1.0 - p) * self.a);
        }
        // Springs, so it wobbles a little when it is let go.
        let (w, h) = (w + 14.0 * press, h + 9.0 * press);
        self.i.g.bubble([x - w / 2.0, y - h / 2.0, w, h], h / 2.0, p * self.a);
    }
    /// Icon over a name of up to two rows, `SMALL` high. The icon is at the same height with one
    /// row or two. A name that is longer still ends in dots; under the pointer the icon floats up
    /// and makes room for all of it. The glass takes the accent colour (`fill` = `f.on.x`).
    pub fn small(&self, r: [f32; 4], picture: &'static str, name: &str, f: &Feel) {
        let (g, a) = (&self.i.g, self.a);
        let c = mix(self.c, on_active(), f.on.x);
        let room = r[2] - 10.0;
        let measure = |s: &str| g.text_width(s, NAME, 600);
        let short = lines(name, room, 2, measure);
        let h = if short.iter().any(|l| measure(l) > room) { f.hover.x.clamp(0.0, 1.0) } else { 0.0 };
        self.bounce(r, f, || {
            let mid = r[1] + SMALL / 2.0;
            self.i.icon(picture, (r[0] + r[2] / 2.0, mid - 12.5 - 9.0 * h), 20.0 + 1.5 * f.hover.x - 5.0 * h, 1.6, c, 0.95 * a);
            // In the middle of what is left under the icon.
            let write = |l: &[String], at: f32, size: f32, step: f32, a: f32| {
                let top = at - step * l.len() as f32 / 2.0;
                for (n, l) in l.iter().enumerate() {
                    g.text(l, [r[0] + 5.0, top + step * n as f32, room, step], size, 600, 0, c, 0.9 * a);
                }
            };
            write(&short, mid + 15.0, NAME, 12.0, a * (1.0 - h * 2.0).max(0.0));
            if h > 0.0 {
                let all = lines(name, room, 4, measure);
                // A word too long for the button gets smaller letters.
                let k = all.iter().map(|l| room / measure(l)).fold(1.0, f32::min).max(0.68);
                write(&all, mid + 10.0 - 2.0 * h, NAME * k, 11.5 * k, a * (h * 2.0 - 1.0).max(0.0));
            }
        });
    }
    /// Two rows: the name, then icon, track and icon. `v` is 0..1; `more` is for a name that
    /// opens something: a word on what is chosen there, and an arrow under the pointer.
    pub fn slider(&self, r: [f32; 4], name: &str, (less, full): (&'static str, &'static str), v: f32, f: &Feel, more: Option<(&Feel, &str)>) {
        let (i, c, a) = (self.i, self.c, self.a);
        i.g.text(name, [r[0] + 14.0, r[1] + 7.0, r[2] - 44.0, 18.0], 12.0, 600, -1, c, 0.96 * a);
        if let Some((m, note)) = more {
            let h = m.hover.x.clamp(0.0, 1.0);
            i.g.text(note, [r[0] + 80.0, r[1] + 7.0, r[2] - 94.0 - 14.0 * h, 18.0], 11.5, 500, 1, c, (0.62 + 0.3 * h) * a);
            i.icon(icons::CHEVRON_RIGHT, (r[0] + r[2] - 21.0 + 3.0 * h, r[1] + 16.0), 14.0, 1.7, c, 0.75 * h * a);
        }
        let y = r[1] + TRACK_Y;
        i.icon(less, (r[0] + 23.0, y), 16.0, 1.6, c, 0.85 * a);
        i.icon(full, (r[0] + r[2] - 23.0, y), 16.0, 1.6, c, 0.85 * a);
        let (x, len) = track(r);
        i.g.rrect([x, y - 3.5, len, 7.0], 3.5, c, 0.18 * a);
        i.g.rrect([x, y - 3.5, (len * v).max(7.0), 7.0], 3.5, active(), a);
        let k = 16.0 + 2.0 * f.hover.x;
        self.knob((x + (len - 8.0) * v + 4.0, y), (k + 4.0 * f.press.x.max(0.0), k), f.press.x);
    }
    /// A tile as in the control centre of Windows, its name (up to two rows) below it. With `more`
    /// the icon is a button of its own and the arrow beside it opens something; `arrow` alone
    /// only says that something opens.
    pub fn cell(&self, r: [f32; 4], picture: &'static str, name: &str, icon: &Feel, more: Option<&Feel>, arrow: bool) {
        let (i, a, on) = (self.i, self.a, icon.on.x);
        let rad = 13.0;
        self.bounce(r, more.unwrap_or(icon), || {
            i.g.piece(r, rad, active(), 0.0, more.map_or(0.0, |m| m.hover.x).max(icon.hover.x * (1.0 - on.clamp(0.0, 1.0))), a);
            let part = if more.is_some() { [r[0], r[1], r[2] / 2.0, r[3]] } else { r };
            let y = r[1] + r[3] / 2.0;
            let k = 1.0 - 0.06 * icon.press.x * more.is_some() as u8 as f32;
            let lit = [part[0] + part[2] * (1.0 - k) / 2.0, part[1] + part[3] * (1.0 - k) / 2.0, part[2] * k, part[3] * k];
            i.g.rrect(lit, rad, WHITE, (0.86 + 0.08 * icon.hover.x) * on.clamp(0.0, 1.0) * a);
            let c = mix(self.c, active(), on);
            let split = more.is_some() || arrow;
            let x = r[0] + if split { r[2] / 4.0 } else { r[2] / 2.0 } + if arrow && more.is_none() { 5.0 } else { 0.0 };
            i.icon(picture, (x, y), 20.0 * k, 1.6, c, 0.96 * a);
            if split {
                let h = more.unwrap_or(icon).hover.x;
                i.icon(icons::CHEVRON_RIGHT, (r[0] + r[2] * 0.70 + 2.0 * h, y), 16.0, 1.7, self.c, (0.8 + 0.2 * h) * a);
            }
        });
        for (n, l) in lines(name, r[2] + 8.0, 2, |s| i.g.text_width(s, 11.0, 500)).iter().enumerate() {
            i.g.text(l, [r[0] - 5.0, r[1] + r[3] + 6.0 + 14.0 * n as f32, r[2] + 10.0, 14.0], 11.0, 500, 0, self.c, 0.94 * a);
        }
    }
    /// A thick track, `v` 0..1. Its knob is plain white at rest and a wide bubble of glass while it is held.
    pub fn thick(&self, r: [f32; 4], v: f32, f: &Feel) {
        let (i, a, y) = (self.i, self.a, r[1] + r[3] / 2.0);
        let (x, len) = track(r);
        i.g.rrect([x, y - 6.0, len, 12.0], 4.0, self.c, 0.34 * a);
        i.g.rrect([x, y - 6.0, (len * v).max(8.0), 12.0], 4.0, active(), a);
        let k = 20.0 + 2.0 * f.hover.x;
        // A little past the ends, so that no track shows beside it.
        self.knob((x + 8.0 + (len - 16.0) * v, y), (k + 10.0 * f.press.x.max(0.0), k + 2.0 * f.press.x.max(0.0)), f.press.x);
    }
    /// An icon alone, which lights up under the pointer.
    pub fn bare(&self, r: [f32; 4], picture: &'static str, size: f32, weight: f32, f: &Feel) {
        self.bounce(r, f, || {
            self.i.g.rrect(r, 9.0, self.c, 0.11 * f.hover.x * self.a);
            self.i.icon(picture, (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0), size, weight, self.c, 0.94 * self.a);
        });
    }
    /// The volume of one thing among many, `LEVEL` high: name, a note on the right and a track, which
    /// `track` and `slid` know. The caller draws a picture at `portrait`; with `more` an arrow opens something.
    pub fn level(&self, r: [f32; 4], name: &str, note: &str, v: f32, f: &Feel, more: Option<([f32; 4], &Feel)>) {
        let (i, c, a) = (self.i, self.c, self.a);
        let (x, len) = track(r);
        let side = if note.is_empty() { 0.0 } else { 0.44 * len };
        i.g.text(name, [x, r[1] + 4.0, len - side, 17.0], 12.0, 600, -1, c, 0.96 * a);
        i.g.text(note, [x + len - side, r[1] + 4.0, side, 17.0], 11.0, 500, 1, c, 0.62 * a);
        let y = r[1] + 31.0;
        i.g.rrect([x, y - 3.0, len, 6.0], 3.0, c, 0.18 * a);
        i.g.rrect([x, y - 3.0, (len * v).max(6.0), 6.0], 3.0, active(), a);
        let k = 14.0 + 2.0 * f.hover.x;
        self.knob((x + (len - 8.0) * v + 4.0, y), (k + 4.0 * f.press.x.max(0.0), k), f.press.x);
        if let Some((r, m)) = more {
            self.bounce(r, m, || {
                i.g.rrect(r, 9.0, c, 0.11 * m.hover.x * a);
                i.icon(icons::CHEVRON_RIGHT, (r[0] + r[2] / 2.0 + m.hover.x, r[1] + r[3] / 2.0), 14.0, 1.7, c, (0.7 + 0.25 * m.hover.x) * a);
            });
        }
    }
    /// `SWITCH` large. The knob turns into a bubble while it is held.
    pub fn switch(&self, r: [f32; 4], f: &Feel) {
        let on = f.on.x.clamp(0.0, 1.0);
        self.i.g.rrect(r, 13.0, self.c, 0.22 * (1.0 - on) * self.a);
        self.i.g.rrect(r, 13.0, active(), on * self.a);
        // Longer on its way, as if it were pulled.
        let w = 22.0 + 5.0 * (1.0 - (2.0 * on - 1.0).abs());
        let x = r[0] + 2.0 + w / 2.0 + (r[2] - 4.0 - w) * f.on.x.clamp(-0.05, 1.05);
        self.knob((x, r[1] + r[3] / 2.0), (w, r[3] - 4.0), f.press.x);
    }
    /// A button of clear glass inside a box of glass.
    pub fn button(&self, r: [f32; 4], name: &str, f: &Feel) {
        self.bounce(r, f, || {
            self.piece(r, f, 0.0);
            self.i.g.text(name, [r[0] + 6.0, r[1], r[2] - 12.0, r[3]], 12.0, 600, 0, self.c, 0.92 * self.a);
        });
    }
    /// The same tinted with the accent colour, for the one that matters.
    pub fn main_button(&self, r: [f32; 4], name: &str, f: &Feel) {
        self.bounce(r, f, || {
            self.piece(r, f, 1.0);
            self.i.g.text(name, [r[0] + 6.0, r[1], r[2] - 12.0, r[3]], 12.0, 600, 0, on_active(), self.a);
        });
    }
    /// A round icon button inside a box of glass, such as in a text field. `f.on` pours the
    /// accent colour in; one that is `off` cannot be used yet.
    pub fn round(&self, r: [f32; 4], picture: &'static str, f: &Feel, off: bool) {
        let (i, rad) = (self.i, r[3] / 2.0);
        let a = self.a * if off { 0.38 } else { 1.0 };
        let feel = if off { Feel { hover: Spring::at(0.0), ..*f } } else { *f };
        self.bounce(r, f, || {
            self.piece(r, &feel, f.on.x);
            i.icon(picture, (r[0] + r[2] / 2.0, r[1] + rad), r[3] * 0.5, 1.7, mix(self.c, on_active(), f.on.x), 0.95 * a);
        });
    }
    /// The round arrow back, 28 x 28.
    pub fn back(&self, r: [f32; 4], f: &Feel) {
        self.bounce(r, f, || {
            self.piece(r, f, 0.0);
            self.i.icon(icons::CHEVRON_LEFT, (r[0] + r[2] / 2.0 - 1.0, r[1] + r[3] / 2.0), 16.0, 1.8, self.c, 0.9 * self.a);
        });
    }
    /// A field for one digit of a code. `f.on` is whether it is filled; `digit` stays while it leaves.
    /// `faint` is for a code that is no longer good.
    pub fn digit(&self, r: [f32; 4], digit: char, faint: bool, f: &Feel) {
        self.i.g.piece(r, 14.0, active(), 0.0, f.hover.x, self.a);
        let k = 0.55 + 0.45 * f.on.x;
        self.i.view(View::around(k, (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0)).within(self.view));
        self.i.g.text(digit.encode_utf8(&mut [0; 4]), r, 27.0, 600, 0, self.c, f.on.x.clamp(0.0, 1.0) * if faint { 0.32 } else { 0.96 } * self.a);
        self.i.view(self.view);
    }
    /// Somebody or something to choose: a large round piece of glass, its name and a note under it.
    /// `share` draws how far it is around it. `CONTACT` high.
    pub fn contact(&self, r: [f32; 4], picture: &'static str, name: &str, note: &str, share: Option<f32>, f: &Feel) {
        let (i, c, a) = (self.i, self.c, self.a);
        let d = 56.0;
        let (x, y) = (r[0] + r[2] / 2.0, r[1] + 4.0 + d / 2.0);
        self.bounce([x - d / 2.0, y - d / 2.0, d, d], f, || {
            self.piece([x - d / 2.0, y - d / 2.0, d, d], f, f.on.x);
            i.icon(picture, (x, y), 25.0, 1.6, mix(c, on_active(), f.on.x), 0.95 * a);
            if let Some(v) = share {
                i.g.arc((x, y), d / 2.0 + 3.5, 0.0, 1.0, 3.0, c, 0.16 * a);
                i.g.arc((x, y), d / 2.0 + 3.5, 0.0, v.clamp(0.02, 1.0), 3.0, active(), a);
            }
        });
        i.g.text(name, [r[0] + 3.0, r[1] + d + 11.0, r[2] - 6.0, 15.0], 11.5, 600, 0, c, 0.94 * a);
        i.g.text(note, [r[0] + 3.0, r[1] + d + 25.0, r[2] - 6.0, 14.0], 10.5, 500, 0, c, 0.62 * a);
    }
    /// A line of a list: icon, name and a note on the right, or a tick for `TICK`. `on` gives the icon the accent colour.
    pub fn row(&self, r: [f32; 4], picture: &'static str, name: &str, note: &str, on: bool, f: &Feel) {
        let (i, c, a) = (self.i, self.c, self.a);
        self.bounce(r, f, || {
            i.g.rrect(r, 11.0, c, 0.09 * f.hover.x * a);
            let y = r[1] + r[3] / 2.0;
            i.icon(picture, (r[0] + 18.0, y), 15.0, 1.6, if on { seen(active(), c) } else { c }, if on { 1.0 } else { 0.6 } * a);
            let side = if note.is_empty() { 0.0 } else if note == TICK { 20.0 } else { 74.0 };
            i.g.text(name, [r[0] + 36.0, r[1], r[2] - 46.0 - side, r[3]], 12.5, if on { 600 } else { 500 }, -1, c, if on { 0.96 } else { 0.72 } * a);
            if note == TICK {
                i.icon(icons::CHECK, (r[0] + r[2] - 18.0, y), 15.0, 2.0, active(), a);
            } else if side > 0.0 {
                i.g.text(note, [r[0] + r[2] - 10.0 - side, r[1], side, r[3]], 11.5, 500, 1, c, 0.62 * a);
            }
        });
    }
}

/// A dark accent colour is not seen on dark glass, so it comes nearer to the colour of the writing.
fn seen(accent: [f32; 3], text: [f32; 3]) -> [f32; 3] {
    let light = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let lacks = if light(text) > 0.5 { ((0.45 - light(accent)) / 0.45).clamp(0.0, 1.0) } else { 0.0 };
    mix(accent, text, lacks)
}

/// Breaks a name between words into rows of `room`; whatever is left over ends up in the last one.
pub fn lines(s: &str, room: f32, most: usize, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for w in s.split_whitespace() {
        let last = v.len() == most;
        match v.last_mut() {
            Some(l) if last || measure(&format!("{l} {w}")) <= room => {
                l.push(' ');
                l.push_str(w);
            }
            _ => v.push(w.into()),
        }
    }
    v
}

/// Left end and length of the track in a slider tile.
pub fn track(r: [f32; 4]) -> (f32, f32) {
    (r[0] + 44.0, r[2] - 88.0)
}
/// Value for a pointer at `x`.
pub fn slid(r: [f32; 4], x: f32) -> f32 {
    let (l, w) = track(r);
    ((x - l) / w).clamp(0.0, 1.0)
}
/// Place of the picture of a `level`.
pub fn portrait(r: [f32; 4]) -> [f32; 4] {
    [r[0] + 5.0, r[1] + 7.0, 32.0, 32.0]
}
/// The part of a `level` that moves it, and its arrow.
pub fn level_parts(r: [f32; 4]) -> ([f32; 4], [f32; 4]) {
    let (x, w) = track(r);
    ([x - 7.0, r[1] + 20.0, w + 14.0, 24.0], [r[0] + r[2] - 34.0, r[1] + 7.0, 30.0, 32.0])
}
/// The part of a slider tile that moves it.
pub fn slides(r: [f32; 4]) -> [f32; 4] {
    [r[0] + ICON - 12.0, r[1] + 27.0, r[2] - 2.0 * (ICON - 12.0), r[3] - 27.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_bounces_and_rests() {
        let mut f: Feels<u8> = Feels::default();
        let go = |f: &mut Feels<u8>, on, hot| f.step(0.008, false, [(1u8, on)].into_iter(), hot);
        assert!(!go(&mut f, true, None) && f.get(1).on.x == 1.0, "starts as it is");
        f.down(1);
        f.up();
        let mut least = 0.0f32;
        let mut n = 0;
        while go(&mut f, false, Some(1)) {
            least = least.min(f.get(1).press.x);
            n += 1;
            assert!(n < 400);
        }
        // Past its size once, then exactly back.
        assert!(least < -0.05 && f.get(1).press.x == 0.0 && f.get(1).on.x == 0.0 && f.get(1).hover.x == 1.0);
        assert_eq!(f.get(9).on.x, 0.0);
    }

    #[test]
    fn names_break_between_words() {
        let by = |s: &str, most| lines(s, 10.0, most, |s| s.chars().count() as f32);
        assert_eq!(by("Mic", 2), ["Mic"]);
        assert_eq!(by("Nočné svetlo", 2), ["Nočné", "svetlo"]);
        assert_eq!(by("On at the same time as all", 2), ["On at the", "same time as all"]);
        assert_eq!(by("On at the same time as all", 4), ["On at the", "same time", "as all"]);
        assert!(by("", 2).is_empty());
    }

    #[test]
    fn sliders_reach_both_ends() {
        let r = [12.0, 276.0, 296.0, SLIDER];
        let (l, w) = track(r);
        assert_eq!((slid(r, l - 5.0), slid(r, l + w / 2.0), slid(r, l + w)), (0.0, 0.5, 1.0));
        let s = slides(r);
        assert!(s[0] < l && s[0] + s[2] > l + w && s[1] + s[3] <= r[1] + r[3]);
    }
}
