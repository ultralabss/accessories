//! The gallery of widgets and the menu of a widget.
use crate::{
    config::Edge,
    controls::*,
    draw::*,
    field::{Field, Look},
    format::{Def, Size, SIZES},
    home::{self, Dock, Tell},
    layer::Pane,
    layout::build,
    names,
    paint::{self, Widths, ROUND as CORNER},
    place::Item,
    surface::Shape,
};
use serde_json::Value;
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};
use windows::{
    core::Result,
    Win32::{
        Foundation::{HWND, POINT, RECT},
        Graphics::Direct2D::{Common::D2D_RECT_F, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE},
    },
};

/// Around a panel, for its shadow.
const M: f32 = 26.0;
const RADIUS: f32 = 28.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Close,
    /// A widget in the list of the gallery.
    Pick(usize),
    /// A size, in the gallery and in the menu.
    Size(Size),
    Switch(usize),
    Gallery,
    Remove,
    /// The place to write a reminder, and a reminder.
    Write,
    Tick(u32),
}

fn inside(r: [f32; 4], p: (f32, f32)) -> bool {
    p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3]
}
fn size_name(s: Size, sk: bool) -> &'static str {
    match (s, sk) {
        (Size::Small, true) => "Malý",
        (Size::Medium, true) => "Stredný",
        (Size::Large, true) => "Veľký",
        (Size::Small, _) => "Small",
        (Size::Medium, _) => "Medium",
        (Size::Large, _) => "Large",
    }
}
pub struct Screen {
    pub rect: RECT,
    pub s: f32,
}

/// What all have in common: glass that opens and closes, and how its buttons feel.
pub struct Sheet {
    pub pane: Pane,
    size: (f32, f32),
    /// Its corner in the window, in dips.
    origin: (f32, f32),
    /// Where it grows from, in dips of the window.
    from: (f32, f32),
    /// What it is made of instead, and becomes again.
    seat: Option<Seat>,
    show: Spring,
    feels: Feels<Key>,
    pub hot: Option<Key>,
    pub down: Option<Key>,
    drawn: bool,
}
impl Sheet {
    fn new(hwnd: HWND, screen: &Screen, at: (f32, f32), size: (f32, f32), from: (f32, f32), glass: bool) -> Result<Sheet> {
        let s = screen.s;
        let (x, y) = (screen.rect.left + ((at.0 - M) * s).round() as i32, screen.rect.top + ((at.1 - M) * s).round() as i32);
        let area = RECT { left: x, top: y, right: x + ((size.0 + 2.0 * M) * s).ceil() as i32, bottom: y + ((size.1 + 2.0 * M) * s).ceil() as i32 };
        let mut show = Spring::at(0.0);
        show.to = 1.0;
        Ok(Sheet::with(Pane::new(hwnd, area, s, glass)?, size, (M, M), from, show))
    }
    fn with(pane: Pane, size: (f32, f32), origin: (f32, f32), from: (f32, f32), show: Spring) -> Sheet {
        Sheet { pane, size, origin, from, seat: None, show, feels: Default::default(), hot: None, down: None, drawn: false }
    }
    /// A point on the screen in dips of the panel.
    fn dips(&self, p: POINT) -> (f32, f32) {
        ((p.x - self.pane.area.left) as f32 / self.pane.s - self.origin.0, (p.y - self.pane.area.top) as f32 / self.pane.s - self.origin.1)
    }
    pub fn close(&mut self) {
        self.show.aim(0.0, 1.5);
        self.hot = None;
    }
    pub fn closing(&self) -> bool {
        self.show.to == 0.0
    }
    pub fn gone(&self) -> bool {
        self.closing() && self.show.x <= 0.01
    }
    pub fn press(&mut self) -> Option<Key> {
        self.down = self.hot;
        if let Some(k) = self.down {
            self.feels.down(k);
        }
        self.down
    }
    /// The button that was pressed and let go.
    pub fn release(&mut self) -> Option<Key> {
        self.feels.up();
        self.down.take().filter(|k| self.hot == Some(*k))
    }
    fn step(&mut self, dt: f32, still: bool, keys: &[(Key, bool)]) -> bool {
        // A long way needs a calm end; a small panel may swing a little.
        let (k, damp, eps) = if self.seat.is_some() { (330.0, 32.0, 0.0008) } else { (420.0, 34.0, 0.002) };
        let mut moving = if still {
            let was = self.show.x != self.show.to;
            self.show = Spring::at(self.show.to);
            was
        } else {
            self.show.step(dt, k, damp, eps)
        };
        moving |= self.feels.step(dt, still, keys.iter().copied(), self.hot);
        moving | !std::mem::replace(&mut self.drawn, true)
    }
    fn frame(&self, draw: impl FnOnce(&Kit)) -> Result<()> {
        if let Some(seat) = &self.seat {
            return self.grow(seat, draw);
        }
        let t = self.show.x.clamp(0.0, 1.0);
        let v = View::around(0.9 + 0.1 * self.show.x, self.from);
        let view = View { x: v.x + self.origin.0, y: v.y + self.origin.1, ..v };
        let rect = [view.x, view.y, self.size.0 * v.k, self.size.1 * v.k];
        let shape = Shape { rect, r: RADIUS * v.k, attached: false, alpha: 1.0, tint: 0.55 };
        self.pane.frame(shape, (t * 1.6).min(1.0), self.pane.light, |i| {
            i.view(view);
            draw(&Kit { i, view, c: self.pane.text(), a: 1.0 });
        })
    }
    /// On the way from the glass of the dock to its own size: one piece of glass all the time.
    fn grow(&self, seat: &Seat, draw: impl FnOnce(&Kit)) -> Result<()> {
        let (x, t) = (self.show.x, self.show.x.clamp(0.0, 1.0));
        let mix = |a: f32, b: f32| a + (b - a) * x;
        let to = [self.origin.0, self.origin.1, self.size.0, self.size.1];
        let mut rect: [f32; 4] = std::array::from_fn(|n| mix(seat.glass[n], to[n]));
        rect[2] = rect[2].max(16.0);
        rect[3] = rect[3].max(16.0);
        let shape = Shape { rect, r: mix(seat.round, RADIUS).max(0.0), attached: false, alpha: 1.0, tint: 0.55 * t };
        // The contents come once there is room for them, and have left before it gets narrow.
        let u = ((t - 0.5) / 0.46).clamp(0.0, 1.0);
        let a = u * u * (3.0 - 2.0 * u);
        // They hang on its upper edge, so that the title rises with the glass and is not cut off.
        let v = View::around(0.95 + 0.05 * u, (seat.hold, 0.0));
        let view = View { x: v.x + to[0], y: v.y + rect[1], ..v };
        self.pane.frame(shape, if seat.empty { 0.0 } else { 1.0 }, seat.light + (self.pane.light - seat.light) * t, |i| {
            if a > 0.004 {
                // Nothing is written past the glass that is there so far.
                i.view(View { k: 1.0, x: 0.0, y: 0.0 });
                unsafe { i.g.d2d.PushAxisAlignedClip(&D2D_RECT_F { left: rect[0], top: rect[1], right: rect[0] + rect[2], bottom: rect[1] + rect[3] }, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
                i.view(view);
                draw(&Kit { i, view, c: self.pane.text(), a });
                unsafe { i.g.d2d.PopAxisAlignedClip() };
            }
        })
    }
}

/// The glass the gallery is made of.
struct Seat {
    /// The dock, or nothing where there is none: then it comes up from the edge of the screen.
    dock: Option<Dock>,
    /// Left, top, width and height in dips of the window.
    glass: [f32; 4],
    round: f32,
    light: f32,
    /// Where the contents stay as they are, from the left of the panel.
    hold: f32,
    /// The icons of the dock are on their way back; the dock has its glass again.
    returning: bool,
    landed: Option<Instant>,
    /// The last picture, with nothing in it: the window may stay for the mouse's sake.
    empty: bool,
}

// --- the gallery

const SIDE: f32 = 190.0;
const ROW: f32 = 34.0;
/// How large the previews are.
const K: f32 = 1.0;
const GALLERY: (f32, f32) = (SIDE + 24.0 + 336.0 * K * 2.0 + 16.0 + 24.0, 520.0);
const TOP: f32 = 96.0;
/// The list on the left begins and ends here, and how high a heading in it is.
const LIST_TOP: f32 = 50.0;
const LIST_END: f32 = GALLERY.1 - 12.0;
const HEAD: f32 = 27.0;
/// Between the gallery and the edge of the screen where no dock says how much.
const GAP_BELOW: f32 = 8.0;

/// The corner of the gallery in dips of the screen: it keeps the side of the dock that is at the
/// edge of the screen, and its middle as far as there is room. `glass` is that of the dock.
fn place(room: (f32, f32), glass: [f32; 4], edge: Edge) -> (f32, f32) {
    let (w, h) = (room.0 - GALLERY.0, room.1 - GALLERY.1);
    let fit = |v: f32, most: f32| v.min(most - GAP_BELOW).max(GAP_BELOW.min(most / 2.0).max(0.0));
    let middle = (glass[0] + (glass[2] - GALLERY.0) / 2.0, glass[1] + (glass[3] - GALLERY.1) / 2.0);
    match edge {
        Edge::Bottom => (fit(middle.0, w), fit(glass[1] + glass[3] - GALLERY.1, h)),
        Edge::Left => (fit(glass[0], w), fit(middle.1, h)),
        Edge::Right => (fit(glass[0] + glass[2] - GALLERY.0, w), fit(middle.1, h)),
    }
}

fn preview(s: Size) -> [f32; 4] {
    let (w, h) = s.dips();
    let (x, y) = (SIDE + 24.0, TOP);
    let (w, h) = (w * K, h * K);
    match s {
        Size::Medium => [x, y, w, h],
        Size::Small => [x, y + 336.0 * K - h, w, h],
        Size::Large => [x + w + 16.0, y, w, h],
    }
}

pub struct Gallery {
    pub sheet: Sheet,
    defs: Vec<Rc<Def>>,
    /// How many of the first ones are about programs, they have a heading of their own.
    apps: usize,
    pub at: usize,
    /// Where the mouse went down.
    pub pressed: POINT,
    /// The one that was shown before, and how far the change has come.
    old: usize,
    turn: f32,
    /// Top of the mark in the list, and how far that is scrolled.
    mark: Spring,
    scroll: Spring,
    data: Value,
    sk: bool,
    /// Back in the dock while a widget is carried to its place.
    pub waits: bool,
    /// It or the desktop has been in front, so a program that is there now was gone to.
    pub front: bool,
    widths: RefCell<HashMap<(String, u32), f32>>,
}
impl Gallery {
    /// `base`: where the free part of the screen ends below, in dips, for when there is no dock.
    pub fn new(hwnd: HWND, owner: HWND, screen: &Screen, dock: Option<Dock>, base: f32, defs: Vec<Rc<Def>>, glass: bool, sk: bool) -> Result<Gallery> {
        let (r, s) = (screen.rect, screen.s);
        let room = ((r.right - r.left) as f32 / s, (r.bottom - r.top) as f32 / s);
        let from = match &dock {
            Some(d) => [(d.glass.left - r.left) as f32 / s, (d.glass.top - r.top) as f32 / s, (d.glass.right - d.glass.left) as f32 / s, (d.glass.bottom - d.glass.top) as f32 / s],
            None => [room.0 / 2.0, base - GAP_BELOW, 0.0, 0.0],
        };
        let edge = dock.map_or(Edge::Bottom, |d| d.edge);
        let at = place(room, from, edge);
        // Without a dock all of it comes up from below.
        let from = if dock.is_some() { from } else { [at.0, room.1 + 12.0, GALLERY.0, GALLERY.1] };
        // One window for the whole way, no larger than the screen.
        let px = |o: i32, v: f32| o + (v * s).round() as i32;
        let union = [from[0].min(at.0), from[1].min(at.1), (from[0] + from[2]).max(at.0 + GALLERY.0), (from[1] + from[3]).max(at.1 + GALLERY.1)];
        let area = RECT { left: px(r.left, union[0] - M).max(r.left), top: px(r.top, union[1] - M).max(r.top), right: px(r.left, union[2] + M).min(r.right), bottom: px(r.top, union[3] + M).min(r.bottom) };
        let corner = ((area.left - r.left) as f32 / s, (area.top - r.top) as f32 / s);
        let pane = Pane::over(hwnd, area, s, glass, glass.then(|| home::behind(owner, area)).flatten())?;
        let mut show = Spring::at(0.0);
        // First a little into itself, as if it took a run.
        show.aim(1.0, 0.7);
        let mut sheet = Sheet::with(pane, GALLERY, (at.0 - corner.0, at.1 - corner.1), (0.0, 0.0), show);
        let hold = match edge {
            Edge::Bottom => GALLERY.0 / 2.0,
            Edge::Left => 0.0,
            Edge::Right => GALLERY.0,
        };
        sheet.seat = Some(Seat { dock, glass: [from[0] - corner.0, from[1] - corner.1, from[2], from[3]], round: dock.map_or(RADIUS, |d| d.round / s), light: dock.map_or(sheet.pane.light, |d| d.light), hold, returning: false, landed: None, empty: false });
        let apps = defs.iter().take_while(|d| crate::defs::app(&d.id)).count();
        Ok(Gallery { sheet, defs, apps, at: 0, pressed: POINT::default(), old: 0, turn: 1.0, mark: Spring::at(0.0), scroll: Spring::at(0.0), data: crate::sample::data(sk), sk, waits: false, front: false, widths: Default::default() }.ready())
    }
    fn ready(mut self) -> Gallery {
        self.mark = Spring::at(self.top(0));
        self
    }
    /// Draws all of it once before it is seen. Fonts and shaders are loaded then, and the glass
    /// does not stop on its way.
    pub fn first(&mut self) -> Result<()> {
        let show = std::mem::replace(&mut self.sheet.show, Spring::at(1.0));
        let all = self.draw();
        self.sheet.show = show;
        all.and_then(|_| self.draw())
    }
    /// The dock is told only once our glass is on the screen.
    pub fn arrive(&self) {
        if let Some(d) = self.dock() {
            d.below(self.sheet.pane.hwnd);
            d.tell(Tell::Here, self.sheet.pane.hwnd);
        }
    }
    fn dock(&self) -> Option<Dock> {
        self.sheet.seat.as_ref().and_then(|s| s.dock)
    }
    pub fn close(&mut self) {
        if self.sheet.closing() {
            return;
        }
        if let Some(d) = self.dock() {
            d.below(self.sheet.pane.hwnd);
        }
        self.sheet.show.aim(0.0, 0.7);
        self.sheet.hot = None;
    }
    /// Somebody went back to their programs. It belongs to the desktop and does not come again.
    pub fn leave(&mut self) {
        self.waits = false;
        self.close();
    }
    /// The widget lies on the desktop now, and another one can be chosen. `owner`: it lies behind
    /// the gallery, so the picture there has to be taken anew.
    pub fn again(&mut self, owner: Option<HWND>) {
        self.waits = false;
        let pane = &mut self.sheet.pane;
        let hwnd = pane.hwnd;
        if let Some(o) = owner.filter(|_| self.sheet.show.x < 0.02) {
            pane.behind(home::behind(o, pane.area));
        }
        self.sheet.show.aim(1.0, 0.7);
        if let Some(s) = &mut self.sheet.seat {
            (s.returning, s.landed, s.empty) = (false, None, false);
            if let Some(d) = &s.dock {
                d.below(hwnd);
                d.tell(Tell::Here, hwnd);
            }
        }
    }
    /// Its window may go.
    pub fn gone(&self) -> bool {
        !self.waits && self.landed()
    }
    fn landed(&self) -> bool {
        // The dock needs a moment to draw its glass again.
        self.sheet.closing() && self.sheet.seat.as_ref().and_then(|s| s.landed).is_some_and(|t| t.elapsed() > Duration::from_millis(70))
    }
    /// Top of a row in the list, which starts at 0.
    fn top(&self, n: usize) -> f32 {
        let heads = if self.apps == 0 || self.apps == self.defs.len() { 0 } else { 1 + (n >= self.apps) as usize };
        ROW * n as f32 + HEAD * heads as f32
    }
    fn row(&self, n: usize) -> [f32; 4] {
        [12.0, LIST_TOP + self.top(n) - self.scroll.x, SIDE - 24.0, ROW - 2.0]
    }
    fn places(&self) -> Vec<(Key, [f32; 4])> {
        let mut v = vec![(Key::Close, [GALLERY.0 - 44.0, 20.0, 26.0, 26.0])];
        v.extend((0..self.defs.len()).map(|n| (Key::Pick(n), self.row(n))));
        v.extend(self.defs[self.at].sizes.iter().map(|s| (Key::Size(s.0), preview(s.0))));
        v
    }
    pub fn over(&mut self, p: POINT) -> bool {
        let p = self.sheet.dips(p);
        let seen = |k: &Key| !matches!(k, Key::Pick(_)) || (LIST_TOP..LIST_END).contains(&p.1);
        let hot = self.places().into_iter().find(|(k, r)| inside(*r, p) && seen(k)).map(|k| k.0).filter(|_| !self.sheet.closing());
        std::mem::replace(&mut self.sheet.hot, hot) != hot
    }
    pub fn wheel(&mut self, by: f32) {
        self.scroll_to(self.scroll.to - by * ROW * 2.0);
    }
    fn scroll_to(&mut self, y: f32) {
        let most = (self.top(self.defs.len() - 1) + ROW - (LIST_END - LIST_TOP)).max(0.0);
        self.scroll.to = y.clamp(0.0, most);
    }
    pub fn pick(&mut self, n: usize) {
        if n < self.defs.len() && n != self.at {
            (self.old, self.at, self.turn) = (self.at, n, 0.0);
            let y = self.top(n);
            self.mark.aim(y, 2.0);
            let high = LIST_END - LIST_TOP;
            self.scroll_to(self.scroll.to.clamp(y + 1.6 * ROW - high, (y - HEAD - 0.4 * ROW).max(0.0)));
        }
    }
    pub fn def(&self) -> &Rc<Def> {
        &self.defs[self.at]
    }
    /// Where a point lies on a preview, as shares of its size.
    pub fn grip(&self, s: Size, p: POINT) -> (f32, f32) {
        let (p, r) = (self.sheet.dips(p), preview(s));
        (((p.0 - r[0]) / r[2]).clamp(0.0, 1.0), ((p.1 - r[1]) / r[3]).clamp(0.0, 1.0))
    }
    pub fn step(&mut self, dt: f32, still: bool) -> bool {
        let keys: Vec<_> = self.places().into_iter().map(|k| (k.0, false)).collect();
        let mut moving = self.sheet.step(dt, still, &keys);
        let (me, x, closing) = (self.sheet.pane.hwnd, self.sheet.show.x, self.sheet.closing());
        let rests = self.sheet.show.x == self.sheet.show.to && self.sheet.show.v == 0.0;
        if let Some(s) = self.sheet.seat.as_mut().filter(|_| closing) {
            let tell = |t| s.dock.iter().for_each(|d| d.tell(t, me));
            if !s.returning && x < 0.4 {
                s.returning = true;
                tell(Tell::Returning);
            }
            if rests && s.landed.is_none() {
                s.landed = Some(Instant::now());
                tell(Tell::Landed);
            }
        }
        // Until the dock has its glass again.
        let over = self.landed();
        if let Some(s) = self.sheet.seat.as_mut().filter(|_| closing) {
            moving |= !std::mem::replace(&mut s.empty, over);
        }
        if self.turn < 1.0 {
            self.turn = if still { 1.0 } else { (self.turn + dt / 0.34).min(1.0) };
            moving = true;
        }
        for (v, k, damp, eps) in [(&mut self.mark, 380.0, 32.0, 0.05), (&mut self.scroll, 300.0, 34.0, 0.05)] {
            if still {
                moving |= v.x != v.to;
                *v = Spring::at(v.to);
            }
            moving |= v.step(dt, k, damp, eps);
        }
        moving
    }

    pub fn draw(&self) -> Result<()> {
        self.sheet.frame(|k| {
            let (g, c, a) = (&k.i.g, k.c, k.a);
            let t = |s, e| if self.sk { s } else { e };
            g.text(t("Widgety", "Widgets"), [22.0, 18.0, SIDE - 30.0, 26.0], 17.0, 700, -1, c, 0.96 * a);
            g.rrect([SIDE, 18.0, 1.0, GALLERY.1 - 36.0], 0.5, c, 0.12 * a);
            unsafe { g.d2d.PushAxisAlignedClip(&D2D_RECT_F { left: 0.0, top: LIST_TOP - 2.0, right: SIDE, bottom: LIST_END }, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
            // What is half out of the list fades, which also shows that it goes on.
            let fades = |y: f32, h: f32| {
                let room = ((y - LIST_TOP + 4.0).min(LIST_END - y - h + 4.0) / h + 1.0).clamp(0.0, 1.0);
                a * room * room
            };
            let first = LIST_TOP - self.scroll.x;
            if self.top(0) > 0.0 {
                for (n, name) in [(0, t("Appky", "Apps")), (self.apps, t("Deň a počítač", "Day and computer"))] {
                    let y = first + self.top(n) - HEAD;
                    g.text(name, [22.0, y + 5.0, SIDE - 40.0, 18.0], 11.0, 600, -1, c, 0.5 * fades(y, HEAD));
                }
            }
            // Longer on its way, as if it were pulled.
            let far = ((self.mark.to - self.mark.x).abs() / ROW).min(1.0);
            let y = first + self.mark.x;
            g.rrect([12.0, y - 2.0 * far, SIDE - 24.0, ROW - 2.0 + 4.0 * far], 11.0, c, 0.14 * fades(y, ROW));
            for (n, d) in self.defs.iter().enumerate() {
                let (r, icon) = (self.row(n), names::find(&d.icon).unwrap_or(names::more::INFO));
                let a = fades(r[1], r[3]);
                if a > 0.004 {
                    Kit { i: k.i, view: k.view, c, a }.row_in(r, icon, &d.name, "", n == self.at, &self.sheet.feels.get(Key::Pick(n)), c);
                }
            }
            unsafe { g.d2d.PopAxisAlignedClip() };
            k.round([GALLERY.0 - 44.0, 20.0, 26.0, 26.0], crate::icons::X, &self.sheet.feels.get(Key::Close), false);
            // The old one leaves first, so the two are never seen at once.
            let (n, a, x) = if self.turn < 0.35 {
                let u = self.turn / 0.35;
                (self.old, 1.0 - u, -10.0 * u * u)
            } else {
                let u = 1.0 - (self.turn - 0.35) / 0.65;
                (self.at, 1.0 - u * u, 30.0 * u * u * u)
            };
            let on = Kit { i: k.i, view: View { x: k.view.x + x * k.view.k, ..k.view }, c, a: a * k.a };
            on.i.view(on.view);
            self.page(&on, &self.defs[n]);
            k.i.view(k.view);
            g.text(t("Klikni na veľkosť, alebo ju potiahni na plochu.", "Click a size, or drag it to the desktop."), [SIDE + 24.0, GALLERY.1 - 44.0, 520.0, 20.0], 12.0, 500, -1, c, 0.6 * k.a);
        })
    }
    fn page(&self, k: &Kit, d: &Def) {
        let (g, c, a) = (&k.i.g, k.c, k.a);
        let x = SIDE + 24.0;
        g.text(&d.name, [x, 18.0, 420.0, 26.0], 19.0, 700, -1, c, 0.96 * a);
        g.text(&d.note, [x, 45.0, 480.0, 20.0], 12.5, 500, -1, c, 0.66 * a);
        let options = Value::Object(d.switches.iter().map(|s| (s.key.clone(), s.on.into())).collect());
        for s in SIZES {
            let Some(node) = d.node(s) else { continue };
            let (r, f) = (preview(s), self.sheet.feels.get(Key::Size(s)));
            let v = pressed(r, &f).within(k.view);
            k.i.view(v);
            let back = paint::back(d, (&self.data, &options), self.sk);
            g.piece(r, CORNER * K, back.0, back.1.max(0.8), f.hover.x * 0.6, a);
            let scope = crate::data::Scope { data: &self.data, options: &options, item: None, sk: self.sk };
            let ops = build(node, scope, s.dips(), &Widths(g, &self.widths));
            k.i.view(View { k: K, x: r[0], y: r[1] }.within(v));
            paint::draw(k.i, &ops, paint::light_of(back), a);
            k.i.view(v);
            // The plus says what a click does.
            let h = f.hover.x.clamp(0.0, 1.0);
            if h > 0.01 {
                let at = (r[0] + r[2] - 6.0, r[1] + 6.0);
                let z = 24.0 * (0.6 + 0.4 * h);
                g.rrect([at.0 - z / 2.0, at.1 - z / 2.0, z, z], z / 2.0, active(), h * a);
                k.i.icon(crate::icons::PLUS, at, 15.0 * (0.6 + 0.4 * h), 2.2, on_active(), h * a);
            }
            k.i.view(k.view);
        }
    }
}

// --- the menu

const WIDE: f32 = 236.0;
const TILE: f32 = 64.0;

pub struct Menu {
    pub sheet: Sheet,
    pub id: u64,
    def: Rc<Def>,
    pub size: Size,
    pub on: Vec<bool>,
    sk: bool,
}
impl Menu {
    fn height(d: &Def) -> f32 {
        40.0 + TILE + 10.0 + ROW * d.switches.len() as f32 + 11.0 + ROW * 2.0 + 10.0
    }
    pub fn new(hwnd: HWND, screen: &Screen, at: POINT, item: &Item, def: Rc<Def>, glass: bool, sk: bool) -> Result<Menu> {
        let size = (WIDE, Self::height(&def));
        let p = ((at.x - screen.rect.left) as f32 / screen.s, (at.y - screen.rect.top) as f32 / screen.s);
        let room = ((screen.rect.right - screen.rect.left) as f32 / screen.s, (screen.rect.bottom - screen.rect.top) as f32 / screen.s);
        let x = if p.0 + size.0 + 8.0 > room.0 { p.0 - size.0 } else { p.0 };
        let y = if p.1 + size.1 + 8.0 > room.1 { p.1 - size.1 } else { p.1 };
        let (x, y) = (x.max(8.0), y.max(8.0));
        let sheet = Sheet::new(hwnd, screen, (x, y), size, (p.0 - x, p.1 - y), glass)?;
        let on = def.switches.iter().map(|s| item.options.get(&s.key).and_then(|v| v.as_bool()).unwrap_or(s.on)).collect();
        Ok(Menu { sheet, id: item.id, def, size: item.size, on, sk })
    }
    fn places(&self) -> Vec<(Key, [f32; 4])> {
        let w = (WIDE - 24.0 - 2.0 * GAP) / 3.0;
        let mut v: Vec<_> = SIZES.into_iter().enumerate().map(|(n, s)| (Key::Size(s), [12.0 + (w + GAP) * n as f32, 40.0, w, TILE])).collect();
        let mut y = 40.0 + TILE + 10.0;
        let mut row = |k| {
            v.push((k, [8.0, y, WIDE - 16.0, ROW - 2.0]));
            y += ROW;
        };
        (0..self.on.len()).for_each(|n| row(Key::Switch(n)));
        [Key::Gallery, Key::Remove].into_iter().for_each(&mut row);
        let last = v.len() - 2;
        v[last..].iter_mut().for_each(|p| p.1[1] += 11.0);
        v
    }
    pub fn over(&mut self, p: POINT) -> bool {
        let p = self.sheet.dips(p);
        let hot = self.places().into_iter().find(|(_, r)| inside(*r, p)).map(|k| k.0).filter(|_| !self.sheet.closing());
        std::mem::replace(&mut self.sheet.hot, hot) != hot
    }
    pub fn key(&self, n: usize) -> Option<&str> {
        self.def.switches.get(n).map(|s| s.key.as_str())
    }
    pub fn step(&mut self, dt: f32, still: bool) -> bool {
        let keys: Vec<_> = self.places().into_iter().map(|(k, _)| (k, match k {
            Key::Size(s) => s == self.size,
            Key::Switch(n) => self.on[n],
            _ => false,
        })).collect();
        self.sheet.step(dt, still, &keys)
    }
    pub fn draw(&self) -> Result<()> {
        self.sheet.frame(|k| {
            let (g, c) = (&k.i.g, k.c);
            let t = |s, e| if self.sk { s } else { e };
            g.text(&self.def.name, [18.0, 11.0, WIDE - 36.0, 20.0], 13.0, 700, -1, c, 0.94);
            for (key, r) in self.places() {
                let f = self.sheet.feels.get(key);
                match key {
                    Key::Size(s) => {
                        k.i.view(pressed(r, &f).within(k.view));
                        g.piece(r, 14.0, active(), f.on.x * POUR, f.hover.x, k.a);
                        let ink = mix(c, on_active(), f.on.x);
                        // The shape of the widget itself, small.
                        let (w, h) = s.dips();
                        let (w, h) = (w * 0.085, h * 0.085);
                        g.rrect_line([r[0] + (r[2] - w) / 2.0, r[1] + 25.0 - h / 2.0, w, h], 3.5, 1.6, ink, 0.92);
                        g.text(size_name(s, self.sk), [r[0], r[1] + 44.0, r[2], 14.0], 10.5, 600, 0, ink, 0.9);
                        k.i.view(k.view);
                    }
                    Key::Switch(n) => {
                        g.rrect(r, 11.0, c, 0.09 * f.hover.x);
                        g.text(&self.def.switches[n].name, [r[0] + 10.0, r[1], r[2] - 70.0, r[3]], 12.5, 500, -1, c, 0.92);
                        k.switch([r[0] + r[2] - SWITCH.0 - 6.0, r[1] + (r[3] - SWITCH.1) / 2.0, SWITCH.0, SWITCH.1], &f);
                    }
                    Key::Gallery => {
                        g.rrect([16.0, r[1] - 7.0, WIDE - 32.0, 1.0], 0.5, c, 0.13);
                        k.row(r, crate::icons::LAYOUT_GRID, t("Upraviť widgety\u{2026}", "Edit Widgets\u{2026}"), "", false, &f);
                    }
                    Key::Remove => k.row(r, crate::icons::X, t("Odstrániť", "Remove"), "", false, &f),
                    _ => {}
                }
            }
        })
    }
}

// --- the reminders

const LIST: (f32, f32) = (300.0, 400.0);
/// Where the lines begin and end.
const FROM: f32 = 98.0;
const TO: f32 = LIST.1 - 14.0;
const LINE: f32 = 34.0;

struct Line {
    id: u32,
    text: String,
    done: bool,
    y: Spring,
    show: Spring,
}
/// The short list, opened by a click on its widget. What is ticked off stays until it closes, so a
/// slip can be taken back.
pub struct List {
    pub sheet: Sheet,
    lines: Vec<Line>,
    pub field: Field,
    next: u32,
    scroll: Spring,
    dirty: bool,
    sk: bool,
}
impl List {
    /// `by`: the widget it belongs to, in dips of the screen.
    pub fn new(hwnd: HWND, screen: &Screen, by: [f32; 4], all: &[String], glass: bool, sk: bool) -> Result<List> {
        let room = ((screen.rect.right - screen.rect.left) as f32 / screen.s, (screen.rect.bottom - screen.rect.top) as f32 / screen.s);
        let right = by[0] + by[2] + 12.0;
        let (x, side) = if right + LIST.0 + 8.0 <= room.0 { (right, 0.0) } else { ((by[0] - 12.0 - LIST.0).max(8.0), LIST.0) };
        let y = by[1].min(room.1 - LIST.1 - 8.0).max(8.0);
        let sheet = Sheet::new(hwnd, screen, (x, y), LIST, (side, (by[1] + 40.0 - y).clamp(0.0, LIST.1)), glass)?;
        let lines = all.iter().enumerate().map(|(n, t)| Line { id: n as u32, text: t.clone(), done: false, y: Spring::at(n as f32 * LINE), show: Spring::at(1.0) }).collect();
        let mut field = Field::new("");
        field.most = 200;
        Ok(List { sheet, lines, field, next: all.len() as u32, scroll: Spring::at(0.0), dirty: true, sk })
    }
    /// Those that are still open.
    pub fn open(&self) -> Vec<String> {
        self.lines.iter().filter(|l| !l.done).map(|l| l.text.clone()).collect()
    }
    /// Takes over what is written; false when there is nothing.
    pub fn add(&mut self) -> bool {
        let text = self.field.string().trim().to_string();
        if text.is_empty() || self.lines.len() >= crate::reminders::MOST {
            return false;
        }
        self.field.all();
        self.field.insert("");
        let mut show = Spring::at(0.0);
        show.to = 1.0;
        // The new one comes first, and the others make room.
        self.lines.insert(0, Line { id: self.next, text, done: false, y: Spring::at(-10.0), show });
        self.next += 1;
        self.lines.iter_mut().enumerate().for_each(|(n, l)| l.y.to = n as f32 * LINE);
        self.scroll.to = 0.0;
        true
    }
    pub fn tick(&mut self, id: u32) {
        if let Some(l) = self.lines.iter_mut().find(|l| l.id == id) {
            l.done = !l.done;
        }
    }
    pub fn wheel(&mut self, by: f32) {
        let most = (self.lines.len() as f32 * LINE - (TO - FROM)).max(0.0);
        self.scroll.to = (self.scroll.to - by * LINE * 1.5).clamp(0.0, most);
    }
    pub fn typed(&mut self) {
        self.dirty = true;
    }
    fn write() -> [f32; 4] {
        [16.0, 52.0, LIST.0 - 32.0, 34.0]
    }
    fn close() -> [f32; 4] {
        [LIST.0 - 42.0, 16.0, 26.0, 26.0]
    }
    fn line(&self, l: &Line) -> [f32; 4] {
        [10.0, FROM + l.y.x - self.scroll.x, LIST.0 - 20.0, LINE - 2.0]
    }
    pub fn over(&mut self, p: POINT) {
        let p = self.sheet.dips(p);
        let line = || self.lines.iter().find(|l| p.1 >= FROM && p.1 < TO && inside(self.line(l), p)).map(|l| Key::Tick(l.id));
        let hot = if inside(Self::close(), p) { Some(Key::Close) } else if inside(Self::write(), p) { Some(Key::Write) } else { line() };
        self.sheet.hot = hot.filter(|_| !self.sheet.closing());
    }
    /// Puts the caret where the pointer is.
    pub fn aim(&mut self, p: POINT) {
        let r = Self::write();
        let at = self.field.letter(&self.sheet.pane.ink, self.sheet.dips(p).0 - r[0], r[2]);
        self.field.go(at, false);
        self.dirty = true;
    }
    pub fn step(&mut self, dt: f32, still: bool) -> bool {
        let keys: Vec<_> = [(Key::Close, false), (Key::Write, false)].into_iter().chain(self.lines.iter().map(|l| (Key::Tick(l.id), l.done))).collect();
        let mut moving = self.sheet.step(dt, still, &keys) | std::mem::take(&mut self.dirty);
        for s in self.lines.iter_mut().flat_map(|l| [&mut l.y, &mut l.show]).chain([&mut self.scroll]) {
            if still {
                moving |= s.x != s.to;
                *s = Spring::at(s.to);
            }
            moving |= s.step(dt, 380.0, 34.0, 0.01);
        }
        moving
    }
    pub fn draw(&self) -> Result<()> {
        const ORANGE: [f32; 3] = [1.0, 0.624, 0.22];
        self.sheet.frame(|k| {
            let (g, c) = (&k.i.g, k.c);
            let t = |s, e| if self.sk { s } else { e };
            g.text(t("Pripomienky", "Reminders"), [20.0, 16.0, 200.0, 26.0], 17.0, 700, -1, ORANGE, 1.0);
            k.round(Self::close(), crate::icons::X, &self.sheet.feels.get(Key::Close), false);
            self.field.draw(k.i, Self::write(), t("Nová pripomienka, potvrď Enterom", "New reminder, press Enter"), Look { ink: c, tint: active(), a: 1.0, focus: true, wrong: false, caret: true });
            if self.lines.is_empty() {
                g.text(t("Všetko hotovo.", "All reminders completed."), [20.0, FROM + 4.0, LIST.0 - 40.0, 20.0], 13.0, 500, -1, c, 0.55);
            }
            unsafe { g.d2d.PushAxisAlignedClip(&D2D_RECT_F { left: 0.0, top: FROM, right: LIST.0, bottom: TO }, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
            for l in &self.lines {
                let (r, f, a) = (self.line(l), self.sheet.feels.get(Key::Tick(l.id)), l.show.x.clamp(0.0, 1.0));
                if r[1] > TO || r[1] + r[3] < FROM {
                    continue;
                }
                let on = f.on.x.clamp(0.0, 1.0);
                g.rrect(r, 10.0, c, 0.09 * f.hover.x * a);
                let at = (r[0] + 19.0, r[1] + r[3] / 2.0);
                g.arc(at, 8.0, 0.0, 1.0, 1.6, c, 0.45 * (1.0 - on) * a);
                let z = 18.0 * (0.4 + 0.6 * f.on.x);
                g.rrect([at.0 - z / 2.0, at.1 - z / 2.0, z, z], z / 2.0, ORANGE, on * a);
                k.i.icon(names::more::CHECK, at, 12.0 * (0.4 + 0.6 * f.on.x), 2.2, [0.0; 3], on * a);
                let x = r[0] + 38.0;
                let room = r[2] - 48.0;
                g.text(&l.text, [x, r[1], room, r[3]], 13.0, 500, -1, c, (0.94 - 0.5 * on) * a);
                // The line is drawn through it from left to right.
                let w = g.text_width(&l.text, 13.0, 500).min(room);
                g.rrect([x, at.1, w * on, 1.3], 0.6, c, 0.5 * on * a);
            }
            unsafe { g.d2d.PopAxisAlignedClip() };
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_at_the_edge_of_the_dock() {
        let room = (1920.0, 1080.0);
        // In the middle of the dock, with the same lower edge.
        let (x, y) = place(room, [710.0, 1008.0, 500.0, 64.0], Edge::Bottom);
        assert_eq!((x + GALLERY.0 / 2.0, y + GALLERY.1), (960.0, 1072.0));
        // As wide as the screen and without a gap it still leaves one.
        assert_eq!(place(room, [0.0, 1020.0, 1920.0, 60.0], Edge::Bottom).1 + GALLERY.1, 1072.0);
        assert_eq!(place(room, [8.0, 300.0, 64.0, 480.0], Edge::Left), (8.0, 280.0));
        assert_eq!(place(room, [1848.0, 0.0, 64.0, 200.0], Edge::Right), (1912.0 - GALLERY.0, 8.0));
        // Hardly any room, as on a small screen at 200 %.
        let (x, y) = place((960.0, 540.0), [300.0, 468.0, 360.0, 64.0], Edge::Bottom);
        assert!(x >= 0.0 && y >= 0.0 && x + GALLERY.0 <= 960.0 && y + GALLERY.1 <= 540.0);
    }
}
