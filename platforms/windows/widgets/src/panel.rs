//! The gallery of widgets and the menu of a widget.
use crate::{
    controls::*,
    draw::*,
    field::{Field, Look},
    format::{Def, Size, SIZES},
    layer::Pane,
    layout::build,
    names,
    paint::{self, Widths, ROUND as CORNER},
    place::Item,
    surface::Shape,
};
use serde_json::Value;
use std::{cell::RefCell, collections::HashMap, rc::Rc};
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

/// What both have in common: glass that opens and closes, and how its buttons feel.
pub struct Sheet {
    pub pane: Pane,
    size: (f32, f32),
    /// Where it grows from, in dips of the window.
    from: (f32, f32),
    show: Spring,
    feels: Feels<Key>,
    pub hot: Option<Key>,
    pub down: Option<Key>,
    drawn: bool,
    /// Held at a place without a button: where the pointer was, and the corner of the window then.
    held: Option<(POINT, (i32, i32))>,
    to: Option<(i32, i32)>,
}
impl Sheet {
    fn new(hwnd: HWND, screen: &Screen, at: (f32, f32), size: (f32, f32), from: (f32, f32), glass: bool) -> Result<Sheet> {
        let s = screen.s;
        let (x, y) = (screen.rect.left + ((at.0 - M) * s).round() as i32, screen.rect.top + ((at.1 - M) * s).round() as i32);
        let area = RECT { left: x, top: y, right: x + ((size.0 + 2.0 * M) * s).ceil() as i32, bottom: y + ((size.1 + 2.0 * M) * s).ceil() as i32 };
        let mut show = Spring::at(0.0);
        show.to = 1.0;
        Ok(Sheet { pane: Pane::new(hwnd, area, s, glass)?, size, from, show, feels: Default::default(), hot: None, down: None, drawn: false, held: None, to: None })
    }
    /// A point on the screen in dips of the panel.
    fn dips(&self, p: POINT) -> (f32, f32) {
        ((p.x - self.pane.area.left) as f32 / self.pane.s - M, (p.y - self.pane.area.top) as f32 / self.pane.s - M)
    }
    /// Takes hold of the panel itself. False beside it, where only its shadow is.
    pub fn grab(&mut self, p: POINT) -> bool {
        if self.closing() || !inside([0.0, 0.0, self.size.0, self.size.1], self.dips(p)) {
            return false;
        }
        self.pane.lift();
        self.held = Some((p, (self.pane.area.left, self.pane.area.top)));
        true
    }
    /// True while it is held.
    pub fn drag(&mut self, p: POINT) -> bool {
        let Some((from, at)) = self.held else { return false };
        self.to = Some((at.0 + p.x - from.x, at.1 + p.y - from.y));
        true
    }
    /// True when it was held.
    pub fn let_go(&mut self, p: POINT) -> bool {
        self.drag(p);
        self.held.take().is_some()
    }
    /// The corner of its window and its middle, in pixels.
    pub fn place(&self) -> ((i32, i32), POINT) {
        let a = self.pane.area;
        let (x, y) = self.to.unwrap_or((a.left, a.top));
        ((x, y), POINT { x: x + (a.right - a.left) / 2, y: y + (a.bottom - a.top) / 2 })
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
        let mut moving = if still {
            let was = self.show.x != self.show.to;
            self.show = Spring::at(self.show.to);
            was
        } else {
            self.show.step(dt, 420.0, 34.0, 0.002)
        };
        moving |= self.feels.step(dt, still, keys.iter().copied(), self.hot);
        moving |= !std::mem::replace(&mut self.drawn, true);
        if let Some(to) = self.to.take() {
            self.pane.go(to.0, to.1);
            moving = true;
        }
        if self.held.is_none() {
            self.pane.rest();
        }
        moving
    }
    fn frame(&self, draw: impl FnOnce(&Kit)) -> Result<()> {
        let t = self.show.x.clamp(0.0, 1.0);
        let v = View::around(0.9 + 0.1 * self.show.x, self.from);
        let view = View { x: v.x + M, y: v.y + M, ..v };
        let rect = [view.x, view.y, self.size.0 * v.k, self.size.1 * v.k];
        let shape = Shape { rect, r: RADIUS * v.k, attached: false, alpha: 1.0, tint: 0.55 };
        self.pane.frame(shape, (t * 1.6).min(1.0), |i| {
            i.view(view);
            draw(&Kit { i, view, c: self.pane.text(), a: 1.0 });
        })
    }
}

// --- the gallery

const SIDE: f32 = 190.0;
const ROW: f32 = 34.0;
/// How large the previews are.
const K: f32 = 1.0;
const GALLERY: (f32, f32) = (SIDE + 24.0 + 336.0 * K * 2.0 + 16.0 + 24.0, 520.0);
const TOP: f32 = 96.0;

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
    pub at: usize,
    /// Where the mouse went down.
    pub pressed: POINT,
    /// The one that was shown before, and how far the change has come.
    old: usize,
    turn: f32,
    mark: Spring,
    data: Value,
    sk: bool,
    widths: RefCell<HashMap<(String, u32), f32>>,
}
impl Gallery {
    /// `at`: the corner of its window where it was left the last time, in pixels.
    pub fn new(hwnd: HWND, screen: &Screen, at: Option<(i32, i32)>, defs: Vec<Rc<Def>>, glass: bool, sk: bool) -> Result<Gallery> {
        let (w, h) = ((screen.rect.right - screen.rect.left) as f32 / screen.s, (screen.rect.bottom - screen.rect.top) as f32 / screen.s);
        let at = match at {
            // Left half outside, it comes back whole.
            Some((x, y)) => {
                let (x, y) = ((x - screen.rect.left) as f32 / screen.s + M, (y - screen.rect.top) as f32 / screen.s + M);
                (x.min(w - GALLERY.0 - 8.0).max(8.0), y.min(h - GALLERY.1 - 8.0).max(8.0))
            }
            None => ((w - GALLERY.0) / 2.0, ((h - GALLERY.1) / 2.0).max(8.0)),
        };
        let sheet = Sheet::new(hwnd, screen, at, GALLERY, (GALLERY.0 / 2.0, GALLERY.1 / 2.0), glass)?;
        Ok(Gallery { sheet, defs, at: 0, pressed: POINT::default(), old: 0, turn: 1.0, mark: Spring::at(0.0), data: crate::sample::data(sk), sk, widths: Default::default() })
    }
    fn row(n: usize) -> [f32; 4] {
        [12.0, 56.0 + ROW * n as f32, SIDE - 24.0, ROW - 2.0]
    }
    fn places(&self) -> Vec<(Key, [f32; 4])> {
        let mut v = vec![(Key::Close, [GALLERY.0 - 44.0, 20.0, 26.0, 26.0])];
        v.extend((0..self.defs.len()).map(|n| (Key::Pick(n), Self::row(n))));
        v.extend(self.defs[self.at].sizes.iter().map(|s| (Key::Size(s.0), preview(s.0))));
        v
    }
    pub fn over(&mut self, p: POINT) -> bool {
        let p = self.sheet.dips(p);
        let hot = self.places().into_iter().find(|(_, r)| inside(*r, p)).map(|k| k.0).filter(|_| !self.sheet.closing());
        std::mem::replace(&mut self.sheet.hot, hot) != hot
    }
    pub fn pick(&mut self, n: usize) {
        if n < self.defs.len() && n != self.at {
            (self.old, self.at, self.turn) = (self.at, n, 0.0);
            self.mark.aim(n as f32, 2.0);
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
        if self.turn < 1.0 {
            self.turn = if still { 1.0 } else { (self.turn + dt / 0.34).min(1.0) };
            moving = true;
        }
        if still {
            self.mark = Spring::at(self.mark.to);
        }
        self.mark.step(dt, 380.0, 32.0, 0.002) || moving
    }

    pub fn draw(&self) -> Result<()> {
        self.sheet.frame(|k| {
            let (g, c) = (&k.i.g, k.c);
            let t = |s, e| if self.sk { s } else { e };
            g.text(t("Widgety", "Widgets"), [22.0, 18.0, SIDE - 30.0, 26.0], 17.0, 700, -1, c, 0.96);
            g.rrect([SIDE, 18.0, 1.0, GALLERY.1 - 36.0], 0.5, c, 0.12);
            let mut m = Self::row(0);
            m[1] += ROW * self.mark.x;
            // Longer on its way, as if it were pulled.
            let far = (self.mark.to - self.mark.x).abs().min(1.0);
            g.rrect([m[0], m[1] - 2.0 * far, m[2], m[3] + 4.0 * far], 11.0, c, 0.14);
            for (n, d) in self.defs.iter().enumerate() {
                let icon = names::find(&d.icon).unwrap_or(names::more::INFO);
                k.row(Self::row(n), icon, &d.name, "", n == self.at, &self.sheet.feels.get(Key::Pick(n)));
            }
            k.round([GALLERY.0 - 44.0, 20.0, 26.0, 26.0], crate::icons::X, &self.sheet.feels.get(Key::Close), false);
            // The old one leaves first, so the two are never seen at once.
            let (n, a, x) = if self.turn < 0.35 {
                let u = self.turn / 0.35;
                (self.old, 1.0 - u, -10.0 * u * u)
            } else {
                let u = 1.0 - (self.turn - 0.35) / 0.65;
                (self.at, 1.0 - u * u, 30.0 * u * u * u)
            };
            let on = Kit { i: k.i, view: View { x: k.view.x + x * k.view.k, ..k.view }, c, a };
            on.i.view(on.view);
            self.page(&on, &self.defs[n]);
            k.i.view(k.view);
            g.text(t("Klikni na veľkosť, alebo ju potiahni na plochu.", "Click a size, or drag it to the desktop."), [SIDE + 24.0, GALLERY.1 - 44.0, 520.0, 20.0], 12.0, 500, -1, c, 0.6);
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
