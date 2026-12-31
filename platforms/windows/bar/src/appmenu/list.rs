//! The glass bubbles under and beside the line: a menu, or the list for force quitting.
use super::{
    built::{Do, Row},
    quit::{self, Proc},
};
use crate::{
    bar::fg,
    controls::*,
    draw::*,
    field::{self, Field, Look},
    icons,
    surface::{Shape, Surface},
};
use std::time::{Duration, Instant};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Direct2D::{Common::D2D_RECT_F, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE},
        UI::WindowsAndMessaging::*,
    },
};

const ROW: f32 = 28.0;
const LINE: f32 = 9.0;
const PAD: f32 = 7.0;
pub const EDGE: f32 = 8.0;

/// Width of the list for force quitting, what lies above its rows, and their height and number.
const WIDE: f32 = 336.0;
const HEAD: f32 = 92.0;
const SEAT: f32 = 42.0;
const MOST: usize = 8;

#[derive(Clone, PartialEq, Debug)]
pub enum Body {
    Menu(Vec<Row>),
    Quit,
}
/// What can be clicked; programs go by their key.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Row(usize),
    Field,
    Tab(bool),
    Proc(u64),
    Kill(u64),
    Yes(u64),
    No(u64),
}
/// Where a bubble grows from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grow {
    Down,
    Right,
    Left,
}

/// A row of the list on its way in, out or to another place.
struct Seat {
    p: Proc,
    y: Spring,
    show: Spring,
    ask: Spring,
}
pub struct Quit {
    sk: bool,
    procs: bool,
    tab: Spring,
    pub field: Field,
    pub typing: bool,
    blink: Instant,
    all: Option<Vec<Proc>>,
    seats: Vec<Seat>,
    sure: Option<u64>,
    /// Ended a moment ago, but maybe still there.
    going: Vec<(u64, Instant)>,
}
impl Quit {
    pub fn new(sk: bool) -> Quit {
        Quit { sk, procs: false, tab: Spring::at(0.0), field: Field::default(), typing: false, blink: Instant::now(), all: None, seats: vec![], sure: None, going: vec![] }
    }
    fn count(&self) -> usize {
        self.seats.iter().filter(|s| s.show.to > 0.0).count()
    }
    fn size(&self) -> (f32, f32, f32) {
        (WIDE, HEAD + self.count().clamp(1, MOST) as f32 * SEAT + 8.0, 20.0)
    }
    /// A new reading. While the pointer is on the list nothing changes its place under it.
    pub fn take(&mut self, all: Vec<Proc>, inside: bool) {
        let now = Instant::now();
        self.going.retain(|g| now - g.1 < Duration::from_secs(4) && all.iter().any(|p| p.key == g.0));
        self.all = Some(all);
        self.arrange(inside);
    }
    /// Something else is to be listed.
    pub fn again(&mut self) {
        self.sure = None;
        self.blink = Instant::now();
        self.arrange(false);
    }
    pub fn tab(&mut self, procs: bool) {
        self.procs = procs;
        self.tab.aim(procs as u8 as f32, 3.0);
        self.again();
    }
    fn arrange(&mut self, stay: bool) {
        let text = self.field.string();
        let mut want: Vec<Proc> = self.all.iter().flatten().filter(|p| (self.procs || p.app) && quit::matches(p, &text)).cloned().collect();
        if stay {
            let place = |k: u64| self.seats.iter().filter(|s| s.show.to > 0.0).position(|s| s.p.key == k).unwrap_or(usize::MAX);
            want.sort_by_key(|p| place(p.key));
        }
        for s in &mut self.seats {
            if !want.iter().any(|p| p.key == s.p.key) {
                s.show.to = 0.0;
            }
        }
        for (n, p) in want.into_iter().enumerate() {
            let y = n as f32 * SEAT;
            match self.seats.iter_mut().find(|s| s.p.key == p.key) {
                Some(s) => {
                    if s.show.x < 0.05 { s.y = Spring::at(y) } else { s.y.to = y }
                    (s.show.to, s.p) = (1.0, p);
                }
                None => self.seats.push(Seat { p, y: Spring::at(y), show: Spring { x: 0.0, v: 0.0, to: 1.0 }, ask: Spring::at(0.0) }),
            }
        }
    }
    pub fn ask(&mut self, key: Option<u64>) {
        self.sure = key;
    }
    /// The program to end; its row says so from now on.
    pub fn end(&mut self, key: u64) -> Option<Proc> {
        self.sure = None;
        self.going.push((key, Instant::now()));
        self.seats.iter().find(|s| s.p.key == key).map(|s| s.p.clone())
    }
    fn buttons(&self, scroll: f32) -> Vec<(Hit, [f32; 4])> {
        let mut v = vec![(Hit::Field, [12.0, 12.0, WIDE - 24.0, 30.0]), (Hit::Tab(false), [12.0, 50.0, WIDE / 2.0 - 12.0, 30.0]), (Hit::Tab(true), [WIDE / 2.0, 50.0, WIDE / 2.0 - 12.0, 30.0])];
        let shown = HEAD + MOST as f32 * SEAT;
        for s in self.seats.iter().filter(|s| s.show.to > 0.0) {
            let (y, k) = (HEAD + s.y.to - scroll, s.p.key);
            if y < HEAD - SEAT / 2.0 || y + SEAT / 2.0 > shown || self.going.iter().any(|g| g.0 == k) {
                continue;
            }
            if self.sure == Some(k) {
                v.extend([(Hit::Yes(k), [WIDE - 82.0, y + 8.0, 70.0, 26.0]), (Hit::No(k), [WIDE - 148.0, y + 8.0, 60.0, 26.0])]);
            } else {
                v.push((Hit::Kill(k), [WIDE - 42.0, y + 7.0, 28.0, 28.0]));
            }
            v.push((Hit::Proc(k), [6.0, y, WIDE - 12.0, SEAT]));
        }
        v
    }
    fn step(&mut self, dt: f32, reduced: bool) -> bool {
        let mut moving = false;
        for s in &mut self.seats {
            s.ask.to = (self.sure == Some(s.p.key)) as u8 as f32;
            for (x, k, d) in [(&mut s.y, 300.0, 30.0), (&mut s.show, 200.0, 28.0), (&mut s.ask, 300.0, 32.0)] {
                if reduced {
                    moving |= x.x != x.to;
                    *x = Spring::at(x.to);
                } else {
                    moving |= x.step(dt, k, d, 0.004);
                }
            }
        }
        if reduced { self.tab = Spring::at(self.tab.to) } else { moving |= self.tab.step(dt, 330.0, 27.0, 0.003) }
        let n = self.seats.len();
        self.seats.retain(|s| s.show.to > 0.0 || s.show.x > 0.01);
        moving || n != self.seats.len()
    }
    /// When the caret changes next.
    pub fn wait(&self) -> Option<Duration> {
        self.typing.then(|| Duration::from_millis(530 - self.blink.elapsed().as_millis() as u64 % 530))
    }
    fn caret(&self) -> bool {
        self.blink.elapsed().as_millis() / 530 % 2 == 0
    }

    fn draw(&self, i: &Ink, s: &Surface, view: View, h: f32, scroll: f32, f: &Feels<Hit>, c: [f32; 3], a: f32) {
        let t = |s: &'static str, e: &'static str| if self.sk { s } else { e };
        let kit = Kit { i, view, c, a };
        let look = Look { ink: c, tint: active(), a, focus: self.typing, wrong: false, caret: self.caret() };
        self.field.draw(i, [12.0, 12.0, WIDE - 24.0, 30.0], t("Hľadať", "Filter"), look);
        let half = WIDE / 2.0 - 12.0;
        i.g.rrect([12.0, 50.0, 2.0 * half, 30.0], 15.0, c, 0.08 * a);
        i.g.rrect([14.0 + self.tab.x * half, 52.0, half - 4.0, 26.0], 13.0, c, 0.20 * a);
        for (n, s) in [t("Appky", "Apps"), t("Procesy", "Processes")].into_iter().enumerate() {
            let on = 1.0 - (self.tab.x - n as f32).abs().min(1.0);
            i.g.text(s, [12.0 + n as f32 * half, 50.0, half, 30.0], 12.0, 600, 0, c, (0.62 + 0.36 * on) * a);
        }
        if self.count() == 0 {
            let s = if self.all.is_none() { t("Načítavam…", "Loading…") } else { t("Nič také nebeží", "Nothing like that is running") };
            i.g.text(s, [12.0, HEAD, WIDE - 24.0, SEAT], 12.0, 500, 0, c, 0.6 * a);
        }
        unsafe { i.g.d2d.PushAxisAlignedClip(&D2D_RECT_F { left: 0.0, top: HEAD - 4.0, right: WIDE, bottom: h - 5.0 }, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
        for seat in &self.seats {
            let (y, p) = (HEAD + seat.y.x - scroll, &seat.p);
            if y > h || y + SEAT < HEAD {
                continue;
            }
            let a = a * seat.show.x.clamp(0.0, 1.0);
            let going = self.going.iter().any(|g| g.0 == p.key);
            let over = f.get(Hit::Proc(p.key)).hover.x.max(f.get(Hit::Kill(p.key)).hover.x).max(seat.ask.x);
            i.g.rrect([6.0, y + 1.0, WIDE - 12.0, SEAT - 2.0], 11.0, c, 0.09 * over * a);
            let k = if going { 0.45 } else { 1.0 };
            match p.icon.as_ref().and_then(|x| s.bitmap(&format!("quit:{}", p.key), 0, x)) {
                Some(b) => i.picture(&b, [16.0, y + 9.0, 24.0, 24.0], k * a),
                None => i.g.rrect([17.0, y + 10.0, 22.0, 22.0], 6.0, c, 0.14 * a),
            }
            let ask = seat.ask.x.clamp(0.0, 1.0);
            // Makes room for the buttons.
            let room = WIDE - 50.0 - 46.0 - 104.0 * ask;
            let name = if p.pids.len() > 1 { format!("{}  ×{}", p.name, p.pids.len()) } else { p.name.clone() };
            i.g.text(&name, [50.0, y + 5.0, room, 17.0], 12.5, 600, -1, c, 0.95 * k * a);
            let used = quit::bytes(p.mem, self.sk);
            let (note, rgb, x) = if going {
                (t("Ukončujem…", "Ending…").into(), c, 0.6)
            } else if p.frozen {
                (format!("{} · {used}", t("Neodpovedá", "Not responding")), field::RED, 1.0)
            } else if p.heavy {
                (format!("{used} · {}", t("Veľa pamäte", "A lot of memory")), ORANGE, 1.0)
            } else {
                (used, c, 0.55)
            };
            // Red and orange need more weight on light glass.
            let rgb = if c[0] < 0.5 && rgb != c { mix(rgb, [0.0; 3], 0.25) } else { rgb };
            i.g.text(&note, [50.0, y + 21.0, room, 15.0], 11.0, 500, -1, rgb, x * a * (1.0 - ask));
            i.g.text(t("Neuložené sa stratí", "Unsaved work is lost"), [50.0, y + 21.0, room + 8.0, 15.0], 11.0, 500, -1, c, 0.6 * a * ask);
            if !going {
                let x = f.get(Hit::Kill(p.key));
                let k = (over * (1.0 - ask)).max(if p.frozen { 1.0 - ask } else { 0.0 });
                i.g.rrect([WIDE - 40.0, y + 9.0, 24.0, 24.0], 12.0, mix(c, field::RED, x.hover.x), (0.10 + 0.6 * x.hover.x) * k * a);
                i.icon(icons::X, (WIDE - 28.0, y + 21.0), 12.0, 1.9, mix(c, WHITE, x.hover.x), 0.9 * k * a);
            }
            if ask > 0.01 {
                let kit = Kit { i, view, c, a: a * ask };
                kit.button([WIDE - 148.0, y + 8.0, 60.0, 26.0], t("Zrušiť", "Cancel"), &f.get(Hit::No(p.key)));
                let r = [WIDE - 82.0, y + 8.0, 70.0, 26.0];
                i.view(pressed(r, &f.get(Hit::Yes(p.key))).within(view));
                i.g.rrect(r, 13.0, mix(field::RED, WHITE, 0.12 * f.get(Hit::Yes(p.key)).hover.x), 0.92 * kit.a);
                i.g.text(t("Ukončiť", "Quit"), r, 12.0, 600, 0, WHITE, kit.a);
                i.view(view);
            }
        }
        unsafe { i.g.d2d.PopAxisAlignedClip() };
        let _ = kit;
    }
}
const ORANGE: [f32; 3] = [1.0, 0.62, 0.10];

/// Top and height of every row.
fn rows(l: &[Row]) -> impl Iterator<Item = (f32, f32)> + '_ {
    let mut y = PAD;
    l.iter().map(move |r| {
        let h = if r.text.is_empty() { LINE } else { ROW };
        y += h;
        (y - h, h)
    })
}
/// Where the texts begin: all move in when one is ticked.
fn indent(l: &[Row]) -> f32 {
    if l.iter().any(|r| r.on) { 32.0 } else { 17.0 }
}

pub struct Bubble {
    pub surface: Surface,
    pub input: HWND,
    pub body: Body,
    rect: [Spring; 4],
    r: Spring,
    pub show: Spring,
    grow: Grow,
    fade: f32,
    old: Option<(Body, f32)>,
    scroll: Spring,
    /// Height of everything, of which only a part may be seen.
    full: f32,
    pub feels: Feels<Hit>,
    /// Row that stays marked while the pointer is in the bubble beside it.
    pub keep: Option<usize>,
    pub pointer: (f32, f32),
    pub inside: bool,
    shown: bool,
}

impl Bubble {
    pub fn new(render: HWND, input: HWND) -> Bubble {
        Bubble { surface: Surface::new(render), input, body: Body::Menu(vec![]), rect: [Spring::at(0.0); 4], r: Spring::at(16.0), show: Spring::at(0.0), grow: Grow::Down, fade: 1.0, old: None, scroll: Spring::at(0.0), full: 0.0, feels: Default::default(), keep: None, pointer: (0.0, 0.0), inside: false, shown: false }
    }
    pub fn visible(&self) -> bool {
        self.show.x > 0.01 || self.show.to > 0.0
    }
    pub fn open(&self) -> bool {
        self.show.to > 0.0
    }
    pub fn rows(&self) -> &[Row] {
        if let Body::Menu(l) = &self.body { l } else { &[] }
    }
    pub fn target(&self) -> [f32; 4] {
        self.rect.map(|s| s.to)
    }
    /// Top of row `n` in the window.
    pub fn row_top(&self, n: usize) -> f32 {
        self.rect[1].to + rows(self.rows()).nth(n).map_or(0.0, |r| r.0) - self.scroll.to
    }
    /// Width, height and corner radius.
    fn size(&self, body: &Body, q: &Quit) -> (f32, f32, f32) {
        match (body, &self.surface.ink) {
            (Body::Menu(l), Some(i)) => {
                let most = |f: &dyn Fn(&Row) -> f32| l.iter().map(f).fold(0.0, f32::max);
                let text = most(&|r| i.g.text_width(&r.text, 12.5, 500));
                let note = most(&|r| if r.note.is_empty() { 0.0 } else { i.g.text_width(&r.note, 12.0, 500) + 26.0 });
                let more = most(&|r| if r.opens() { 20.0 } else { 0.0 });
                ((indent(l) + text + note + more + 18.0).ceil().clamp(170.0, 420.0), rows(l).map(|r| r.1).sum::<f32>() + 2.0 * PAD, 16.0)
            }
            _ => q.size(),
        }
    }

    /// Opens with the upper corner at `at` in dips of the window, or glides there. `side` is a
    /// second place for the right edge should there be no room on the right.
    pub fn open_at(&mut self, body: Body, q: &Quit, at: (f32, f32), side: Option<f32>) {
        let (w, full, r) = self.size(&body, q);
        let (rw, rh) = (self.surface.area.right - self.surface.area.left, self.surface.area.bottom - self.surface.area.top);
        let (rw, rh) = (rw as f32 / self.surface.s, rh as f32 / self.surface.s);
        let (mut x, mut grow) = (at.0, if side.is_some() { Grow::Right } else { Grow::Down });
        if let Some(left) = side.filter(|l| x + w > rw - EDGE && l - w >= EDGE) {
            (x, grow) = (left - w, Grow::Left);
        }
        let x = x.min(rw - w - EDGE).max(EDGE);
        // A menu below the line stays there and scrolls, one beside another moves up first.
        let least = if side.is_some() { 48.0 } else { at.1 };
        let h = full.min(rh - least - EDGE - 12.0);
        let y = at.1.min(rh - h - EDGE - 12.0).max(least);
        let fresh = self.show.x < 0.05 || grow != self.grow;
        for (s, to) in self.rect.iter_mut().zip([x, y, w, h]) {
            if fresh { *s = Spring::at(to) } else { s.to = to }
        }
        if fresh { self.r = Spring::at(r) } else { self.r.to = r }
        if fresh || body != self.body {
            self.old = (!fresh).then(|| (self.body.clone(), self.scroll.x));
            self.fade = if fresh { 1.0 } else { 0.0 };
            self.scroll = Spring::at(0.0);
        }
        (self.body, self.grow, self.full) = (body, grow, full);
        self.show.aim(1.0, if fresh { 3.0 } else { 0.0 });
        self.surface.dirty = true;
        self.place();
    }
    /// The list has become longer or shorter.
    pub fn refit(&mut self, q: &Quit) {
        if self.open() && self.body == Body::Quit {
            let (_, h, _) = self.size(&Body::Quit, q);
            let rh = (self.surface.area.bottom - self.surface.area.top) as f32 / self.surface.s;
            self.full = HEAD + q.count() as f32 * SEAT + 8.0;
            self.rect[3].to = h;
            self.rect[1].to = self.rect[1].to.min(rh - h - EDGE - 12.0).max(EDGE);
            self.scroll.to = self.scroll.to.min(self.beyond());
            self.surface.dirty = true;
            self.place();
        }
    }
    pub fn close(&mut self) {
        if self.open() {
            self.show.aim(0.0, 0.0);
            (self.inside, self.keep) = (false, None);
            self.surface.dirty = true;
            let _ = unsafe { ShowWindow(self.input, SW_HIDE) };
        }
    }
    /// How far the rows can scroll.
    fn beyond(&self) -> f32 {
        (self.full - self.rect[3].to).max(0.0)
    }
    pub fn wheel(&mut self, d: f32) {
        self.scroll.to = (self.scroll.to - d).clamp(0.0, self.beyond());
        self.surface.dirty = true;
    }
    pub fn top(&mut self) {
        self.scroll.to = 0.0;
    }

    fn px(&self, r: [f32; 4]) -> [i32; 4] {
        let (s, a) = (self.surface.s, self.surface.area);
        [a.left + (r[0] * s).round() as i32, a.top + (r[1] * s).round() as i32, (r[2] * s).round() as i32, (r[3] * s).round() as i32]
    }
    fn place(&self) {
        #[cfg(feature = "shots")]
        if std::env::var_os("ULTRA_NO_INPUT").is_some() {
            return;
        }
        let r = self.px(self.target());
        let _ = unsafe { SetWindowPos(self.input, Some(HWND_TOPMOST), r[0], r[1], r[2], r[3], SWP_NOACTIVATE | SWP_SHOWWINDOW) };
    }
    /// The pointer is at a point of the screen; whether that is on the bubble.
    pub fn point(&mut self, p: POINT) -> bool {
        let (r, a, s) = (self.target(), self.surface.area, self.surface.s);
        self.pointer = ((p.x - a.left) as f32 / s - r[0], (p.y - a.top) as f32 / s - r[1]);
        self.inside = self.open() && self.pointer.0 >= 0.0 && self.pointer.1 >= 0.0 && self.pointer.0 < r[2] && self.pointer.1 < r[3];
        self.inside
    }
    fn buttons(&self, q: &Quit) -> Vec<(Hit, [f32; 4])> {
        let (w, h) = (self.rect[2].to, self.rect[3].to);
        match &self.body {
            Body::Quit => q.buttons(self.scroll.to),
            Body::Menu(l) => rows(l).enumerate().filter(|(n, r)| l[*n].chosen() && r.0 - self.scroll.x < h && r.0 + r.1 > self.scroll.x).map(|(n, (y, h))| (Hit::Row(n), [0.0, y - self.scroll.x, w, h])).collect(),
        }
    }
    pub fn hot(&self, q: &Quit) -> Option<(Hit, [f32; 4])> {
        let p = self.pointer;
        self.buttons(q).into_iter().find(|(_, r)| self.inside && p.0 >= r[0] && p.0 < r[0] + r[2] && p.1 >= r[1] && p.1 < r[1] + r[3])
    }
    /// The large transparent window exists on screen only while there is something in it.
    pub fn show_window(&mut self) {
        let want = self.visible();
        if want != self.shown {
            self.shown = want;
            let _ = unsafe { ShowWindow(self.surface.hwnd, if want { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
            self.surface.dirty = true;
            if !want {
                self.surface.keep(|_| false);
            }
        }
    }

    pub fn step(&mut self, dt: f32, reduced: bool, q: &mut Quit) -> bool {
        if !self.visible() {
            return false;
        }
        let hot = self.hot(q).map(|h| h.0);
        let mut moving = self.feels.step(dt, reduced, self.buttons(q).into_iter().map(|b| (b.0, false)), hot);
        if self.body == Body::Quit {
            moving |= q.step(dt, reduced);
        } else if self.inside && self.open() && self.beyond() > 0.0 {
            // Near an edge a long menu goes on by itself.
            let d = if self.pointer.1 < 20.0 { -1.0 } else if self.pointer.1 > self.rect[3].to - 20.0 { 1.0 } else { 0.0 };
            let to = (self.scroll.to + d * dt * 420.0).clamp(0.0, self.beyond());
            moving |= to != self.scroll.to;
            self.scroll.to = to;
        }
        if reduced {
            for s in self.rect.iter_mut().chain([&mut self.r, &mut self.show, &mut self.surface.light, &mut self.scroll]) {
                moving |= s.x != s.to;
                *s = Spring::at(s.to);
            }
            (self.fade, self.old) = (1.0, None);
        } else {
            for s in self.rect.iter_mut().chain([&mut self.r]) {
                moving |= s.step(dt, 420.0, 34.0, 0.05);
            }
            let (k, damp) = if self.show.to > 0.0 { (330.0, 25.0) } else { (420.0, 41.0) };
            moving |= self.show.step(dt, k, damp, 0.003);
            moving |= self.scroll.step(dt, 380.0, 39.0, 0.05);
            moving |= self.surface.light.step(dt, 120.0, 22.0, 0.004);
            if self.fade < 1.0 {
                self.fade = (self.fade + dt / 0.24).min(1.0);
                moving = true;
            } else {
                self.old = None;
            }
        }
        moving
    }

    fn paint(&self, i: &Ink, body: &Body, q: &Quit, view: View, (w, h): (f32, f32), scroll: f32, light: f32, a: f32, now: bool) {
        let c = fg(light);
        let Body::Menu(l) = body else { return q.draw(i, &self.surface, view, h, scroll, &self.feels, c, a) };
        let hot = if !now {
            None
        } else if let Some((Hit::Row(n), _)) = self.hot(q) {
            Some(n)
        } else {
            self.keep
        };
        let left = indent(l);
        for (n, (r, (y, rh))) in l.iter().zip(rows(l)).enumerate() {
            let y = y - scroll;
            if y > h || y + rh < 0.0 {
                continue;
            }
            if r.text.is_empty() {
                i.g.rrect([14.0, y + rh / 2.0 - 0.5, w - 28.0, 1.0], 0.5, c, 0.16 * a);
                continue;
            }
            let on = hot == Some(n);
            if on {
                i.g.piece([6.0, y, w - 12.0, rh], 9.0, accent(), POUR, 0.0, a);
            }
            let rgb = if on { on_accent() } else { c };
            // Words that are no choice are to be read all the same.
            let a = if !r.off { 0.96 } else if r.act == Do::None { 0.75 } else { 0.45 } * a;
            if r.on {
                i.icon(icons::CHECK, (left - 13.0, y + rh / 2.0), 13.0, 2.2, rgb, a);
            }
            let end = if r.opens() { 32.0 } else { 16.0 };
            i.g.text(&r.text, [left, y, w - left - end, rh], 12.5, 500, -1, if r.alarm && !on && r.note.is_empty() { alarm(c) } else { rgb }, a);
            i.g.text(&r.note, [left, y, w - left - end, rh], 12.0, 500, 1, if r.alarm && !on { alarm(c) } else { rgb }, if r.alarm || on { a } else { 0.55 * a });
            if r.opens() {
                i.icon(icons::CHEVRON_RIGHT, (w - 20.0, y + rh / 2.0), 14.0, 1.8, rgb, 0.8 * a);
            }
        }
        // There is more above or below.
        for (more, path, y) in [(scroll > 2.0, "M18 15l-6-6-6 6", 8.0), (now && scroll < self.beyond() - 2.0, "M6 9l6 6 6-6", h - 8.0)] {
            if more {
                i.icon(path, (w / 2.0, y), 13.0, 2.0, c, 0.7 * a);
            }
        }
    }

    pub fn draw(&self, q: &Quit, glass: f32, sync: bool) -> Result<()> {
        let [x, y, w, h] = self.rect.map(|s| s.x);
        let k = 0.55 + 0.45 * self.show.x;
        // Grows out of what it belongs to.
        let from = match self.grow {
            Grow::Down => (x + 28.0, y - 8.0),
            Grow::Right => (x - 8.0, y + 20.0),
            Grow::Left => (x + w + 8.0, y + 20.0),
        };
        let v = View::around(k, from);
        let shape = Shape { rect: [v.x + x * k, v.y + y * k, w * k, h * k], r: self.r.x * k, alpha: (self.show.x * 1.6).clamp(0.0, 1.0), tint: 1.0, attached: false };
        let view = View { k, x: v.x + x * k, y: v.y + y * k };
        self.surface.frame(shape, glass, sync, |i, light| {
            i.view(view);
            // While the bubble still grows, nothing may stand beside it.
            unsafe { i.g.d2d.PushAxisAlignedClip(&D2D_RECT_F { left: 0.0, top: 1.0, right: w, bottom: h - 1.0 }, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
            let mut new = self.fade;
            if let Some((b, scroll)) = &self.old {
                self.paint(i, b, q, view, (w, h), *scroll, light, (1.0 - new / 0.45).max(0.0), false);
                new = ((new - 0.35) / 0.65).max(0.0);
            }
            self.paint(i, &self.body, q, view, (w, h), self.scroll.x, light, new, true);
            unsafe { i.g.d2d.PopAxisAlignedClip() };
        })
    }
}
fn alarm(c: [f32; 3]) -> [f32; 3] {
    if c[0] < 0.5 { mix(field::RED, [0.0; 3], 0.2) } else { mix(field::RED, WHITE, 0.15) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(key: u64, mem: u64, app: bool) -> Proc {
        Proc { key, name: format!("P{key}"), exe: format!("c:\\p{key}.exe"), pids: vec![1], mem, app, ..Default::default() }
    }
    fn order(q: &Quit) -> Vec<u64> {
        let mut v: Vec<_> = q.seats.iter().filter(|s| s.show.to > 0.0).collect();
        v.sort_by(|a, b| a.y.to.total_cmp(&b.y.to));
        v.iter().map(|s| s.p.key).collect()
    }

    #[test]
    fn nothing_moves_under_the_pointer() {
        let mut q = Quit::new(true);
        q.take(vec![p(1, 9, true), p(2, 5, true), p(3, 4, false)], false);
        assert_eq!(order(&q), [1, 2]);
        // The second one has grown and a new one came.
        let new = vec![p(2, 20, true), p(4, 12, true), p(1, 9, true)];
        q.take(new.clone(), true);
        assert_eq!(order(&q), [1, 2, 4]);
        q.take(new, false);
        assert_eq!(order(&q), [2, 4, 1]);
        q.take(vec![p(2, 20, true), p(3, 4, false)], true);
        assert_eq!(order(&q), [2]);
        q.tab(true);
        assert_eq!(order(&q), [2, 3]);
        q.field.insert("p3");
        q.again();
        assert_eq!(order(&q), [3]);
    }

    #[test]
    fn a_click_on_the_cross_only_asks() {
        let mut q = Quit::new(true);
        q.take(vec![p(1, 9, true)], false);
        let has = |q: &Quit, h| q.buttons(0.0).iter().any(|b| b.0 == h);
        assert!(has(&q, Hit::Kill(1)) && !has(&q, Hit::Yes(1)));
        q.ask(Some(1));
        assert!(has(&q, Hit::Yes(1)) && !has(&q, Hit::Kill(1)));
        assert_eq!(q.end(1).unwrap().key, 1);
        // While it ends it cannot be ended again.
        assert!(!has(&q, Hit::Yes(1)) && !has(&q, Hit::Kill(1)));
    }
}
