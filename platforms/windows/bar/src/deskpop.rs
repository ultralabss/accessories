//! Shows the menu of the desktop, which `deskmenu.rs` reads, as our own glass: the menu at the pointer on
//! any monitor and one submenu beside it. Submenus come from Explorer only when the pointer asks for them.
use crate::{
    bar::Model,
    capture,
    deskmenu::{self, Ask, Desk, Row, Say, Slot},
    pop::{Act, Content, Dir, Item, Pop},
    surface::{height, width},
    Screen,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}},
};

/// Room for a menu with a submenu on either side and their shadows, in dips.
const ROOM: (f32, f32) = (1110.0, 760.0);
/// Free space around the pointer's corner, for the shadow.
const EDGE: f32 = 24.0;
/// The menu waits this long for the picture of the desktop behind it.
const PATIENCE: Duration = Duration::from_millis(120);

/// Middle of the menu's upper or lower edge, and where it grows.
type Place = ((f32, f32), Dir);

pub struct DeskPop {
    desk: Option<Desk>,
    slot: Slot,
    owner: HWND,
    msg: u32,
    pub menu: Pop,
    pub side: Pop,
    /// Which area of the capture is ours.
    area: usize,
    main: Screen,
    /// The menu lies where the capture sees it.
    seen: bool,
    /// Ready, but still without its background.
    coming: Option<(Instant, Vec<Item>, Place)>,
    /// `Item::id` is the place in the menu of Windows. Levels open beside the menu, the last one shows.
    levels: Vec<(Vec<u32>, Vec<Item>)>,
    /// Row whose submenu is asked for or open.
    of: Option<usize>,
    next: Option<(Option<usize>, Instant)>,
    /// The button is down since it was pressed on ours; whether on the submenu, and on which row.
    down: Option<(bool, Option<usize>)>,
    /// When ours was last clicked.
    hit: Option<Instant>,
    /// The menu of Windows has closed because of a click on ours. It comes again when needed.
    alone: bool,
    /// The pointer is a hand.
    hand: bool,
}

/// Left button, right button and Esc: down now, and pressed since the last call.
fn buttons() -> [(bool, bool); 3] {
    [VK_LBUTTON, VK_RBUTTON, VK_ESCAPE].map(|k| {
        let s = unsafe { GetAsyncKeyState(k.0 as i32) };
        (s < 0, s != 0)
    })
}
fn items(rows: Vec<Row>) -> Vec<Item> {
    rows.into_iter().map(|r| Item { id: r.pos, text: r.text, on: r.on, off: r.off, more: r.more, icon: r.icon.map(Arc::new), sub: vec![] }).collect()
}
/// Whether a menu of size `len` goes to the right of (below) `at`, or else to the left (above).
fn forward(at: f32, len: f32, room: f32) -> bool {
    at + len + 8.0 <= room || at < len + 8.0
}
/// Part of the monitor given to the menu: around the point, inside the monitor.
fn part(m: RECT, size: (i32, i32), p: (i32, i32), edge: i32) -> RECT {
    let at = |p: i32, len: i32, from: i32, to: i32| (p - edge).min(to - len).max(from);
    let (x, y) = (at(p.0, size.0, m.left, m.right), at(p.1, size.1, m.top, m.bottom));
    RECT { left: x, top: y, right: x + size.0, bottom: y + size.1 }
}

impl DeskPop {
    /// Render and input window of the menu, then of its submenu.
    pub fn new(w: [HWND; 4], owner: HWND, msg: u32, area: usize) -> DeskPop {
        DeskPop { desk: None, slot: Default::default(), owner, msg, menu: Pop::new(w[0], w[1]), side: Pop::new(w[2], w[3]), area, main: Screen::read(), seen: false, coming: None, levels: vec![], of: None, next: None, down: None, hit: None, alone: false, hand: false }
    }
    fn size(s: &Screen) -> (i32, i32) {
        (((ROOM.0 * s.s) as i32).min(width(s.m)), ((ROOM.1 * s.s) as i32).min(height(s.m)))
    }
    /// Part of the main monitor to start with; every later one there has the same size.
    fn home(&self) -> RECT {
        part(self.main.m, Self::size(&self.main), (self.main.m.left, self.main.m.top), 0)
    }
    /// The area for a capture that starts now.
    pub fn captured(&self) -> Option<RECT> {
        self.menu.surface.ink.as_ref()?;
        Some(if self.seen { self.menu.surface.area } else { self.home() })
    }

    /// The renderers are made here, so that the first menu does not wait for them.
    pub fn arrange(&mut self, on: bool, main: Screen) -> Result<()> {
        if on && (main != self.main || self.menu.surface.ink.is_none()) {
            self.close();
            (self.main, self.seen) = (main, false);
            let home = self.home();
            self.menu.surface.place(home, main.s)?;
            self.side.surface.place(home, main.s)?;
        }
        if on && self.desk.is_none() {
            self.desk = Some(deskmenu::start(self.owner, self.msg, self.slot.clone()));
        }
        if !on {
            self.close();
        }
        self.ask(Ask::On(on));
        Ok(())
    }
    pub fn ask(&self, a: Ask) {
        if let Some(d) = &self.desk {
            d.ask(a);
        }
    }
    /// The picture of the desktop is needed.
    pub fn looks(&self) -> bool {
        self.seen && (self.coming.is_some() || self.menu.visible() || self.side.visible())
    }

    /// Something came from the menu of Windows.
    pub fn hear(&mut self, m: &Model, glass: bool) {
        let said = std::mem::take(&mut *self.slot.lock().unwrap());
        for s in said {
            match s {
                Say::Menu(at, rows) => {
                    if let Err(e) = self.begin(at, items(rows), m, glass) {
                        crate::log(&format!("desktop menu: {e}, left to Windows"));
                        self.close();
                        self.ask(Ask::Leave);
                    }
                }
                Say::Sub(path, rows) => {
                    self.alone = false;
                    self.sub(path, items(rows), m);
                }
                Say::Mark(path) => self.mark(&path),
                Say::Closed => {
                    self.follow(m);
                    // It tells a moment after the click.
                    self.alone = self.menu.is_menu() && self.hit.is_some_and(|t| t.elapsed() < Duration::from_millis(500));
                    if !self.alone {
                        self.close();
                    }
                }
            }
        }
    }

    fn begin(&mut self, p: POINT, list: Vec<Item>, m: &Model, glass: bool) -> Result<()> {
        self.close();
        // Not from where the last one is still fading.
        for p in [&mut self.menu, &mut self.side] {
            p.show = crate::Spring::at(0.0);
        }
        let screen = Screen::at(p);
        let (size, edge) = (Self::size(&screen), (EDGE * screen.s) as i32);
        let area = part(screen.m, size, (p.x, p.y), edge);
        self.menu.surface.place(area, screen.s)?;
        self.side.surface.place(area, screen.s)?;
        let (rw, rh) = (width(area) as f32 / screen.s, height(area) as f32 / screen.s);
        let ink = self.menu.surface.ink.as_ref().ok_or(Error::from(E_FAIL))?;
        let (w, h, _) = Content::Menu(list.clone()).size(m, |s, z, b| ink.g.text_width(s, z, b));
        if h + 16.0 > rh {
            return Err(Error::new(E_FAIL, "too long"));
        }
        let (x, y) = ((p.x - area.left) as f32 / screen.s, (p.y - area.top) as f32 / screen.s);
        let x = if forward(x, w, rw) { x + w / 2.0 } else { x - w / 2.0 };
        let down = forward(y, h, rh);
        // Without room on either side it ends at the lower edge.
        let y = if down { y.min(rh - h - 8.0) } else { y };
        self.seen = glass && screen == self.main;
        self.coming = Some((Instant::now(), list, ((x, y), if down { Dir::Down } else { Dir::Up })));
        if self.seen {
            capture::move_area(self.area, area);
        } else {
            // One monitor is captured, on the others the glass is plain.
            self.menu.surface.plain();
            self.side.surface.plain();
            self.show(m);
        }
        buttons();
        Ok(())
    }
    fn show(&mut self, m: &Model) {
        if let Some((_, list, (at, dir))) = self.coming.take() {
            self.menu.inside = false;
            self.menu.open_at(Content::Menu(list), m, at, dir, true);
        }
    }
    /// The desktop behind the menu; both windows lie in the same place.
    pub fn background(&mut self, m: &Model) {
        let px = self.menu.surface.slot.lock().unwrap().clone();
        *self.side.surface.slot.lock().unwrap() = px;
        if !self.seen {
            return self.plain();
        }
        if let Some((_, list, (at, dir))) = &self.coming {
            // Dark or light glass from the first moment on.
            let ink = self.menu.surface.ink.as_ref().unwrap();
            let (w, h, _) = Content::Menu(list.clone()).size(m, |s, z, b| ink.g.text_width(s, z, b));
            let r = [at.0 - w / 2.0, if *dir == Dir::Down { at.1 } else { at.1 - h }, w, h];
            for s in [&mut self.menu.surface, &mut self.side.surface] {
                s.take_background(r);
                s.light = crate::Spring::at(s.light.to);
            }
            return self.show(m);
        }
        for p in [&mut self.menu, &mut self.side] {
            let r = p.target();
            p.surface.take_near(r);
        }
    }
    pub fn plain(&mut self) {
        self.menu.surface.plain();
        self.side.surface.plain();
    }

    fn close_side(&mut self) {
        (self.of, self.next, self.menu.keep, self.side.keep) = (None, None, None, None);
        self.levels.clear();
        self.side.close();
    }
    pub fn close(&mut self) {
        (self.coming, self.down, self.hit, self.alone) = (None, None, None, false);
        capture::EAGER.store(false, std::sync::atomic::Ordering::Relaxed);
        self.close_side();
        self.menu.close();
    }
    fn list(&self) -> &[Item] {
        if let Content::Menu(l) = &self.menu.content { l } else { &[] }
    }

    fn sub(&mut self, path: Vec<u32>, list: Vec<Item>, m: &Model) {
        let Some(n) = path.first().and_then(|p| self.list().iter().position(|i| i.id == *p && !i.text.is_empty())).filter(|_| self.menu.open()) else { return };
        if path.len() == 1 {
            // The pointer may have gone on in the meantime.
            if self.of.is_some_and(|o| o != n) {
                return;
            }
            self.of = Some(n);
            self.levels.clear();
        } else {
            self.levels.retain(|l| l.0.len() < path.len() && path.starts_with(&l.0));
            if self.levels.len() + 1 != path.len() {
                return;
            }
        }
        self.levels.push((path, list));
        self.lay(m);
    }
    /// Shows the last level beside the menu; a deeper one starts with the way back.
    fn lay(&mut self, m: &Model) {
        let (Some(n), Some((path, list))) = (self.of, self.levels.last()) else { return };
        let mut list = list.clone();
        if let [.., above, _] = &self.levels[..] {
            let name = above.1.iter().find(|i| Some(&i.id) == path.last()).map_or("", |i| &i.text);
            list.splice(0..0, [Item::new(0, &format!("‹  {name}"), false), Item::default()]);
        }
        if let Content::Menu(l) = &mut self.menu.content {
            l[n].sub = list;
        }
        self.menu.keep = Some(Act::Item(n));
        if !self.side.open_beside(&self.menu, n, m) || self.side.target()[3] + 16.0 > height(self.side.surface.area) as f32 / self.side.surface.s {
            crate::log("desktop menu: no room for a submenu, left to Windows");
            self.close();
            self.ask(Ask::Leave);
        }
    }
    /// The arrow keys go to the menu of Windows; ours follows.
    fn mark(&mut self, path: &[u32]) {
        let Some((last, way)) = path.split_last() else { return };
        self.menu.inside = false;
        self.side.inside = false;
        let find = |l: &[Item]| l.iter().position(|i| i.id == *last && !i.text.is_empty()).map(Act::Item);
        if way.is_empty() {
            self.close_side();
            self.menu.keep = find(self.list());
        } else if let (Some(l), Content::Menu(list)) = (self.levels.last(), &self.side.content) {
            if l.0 == way {
                // Past the way back.
                let skip = if way.len() > 1 { 2 } else { 0 };
                self.side.keep = list.get(skip..).and_then(find).map(|a| if let Act::Item(n) = a { Act::Item(n + skip) } else { a });
            }
        }
        (self.menu.surface.dirty, self.side.surface.dirty) = (true, true);
    }

    /// A click on row `n` of the menu, or of the submenu beside it.
    pub fn pick(&mut self, beside: bool, n: usize, m: &Model) {
        let mut path = vec![];
        let item = if beside {
            let Some((way, list)) = self.levels.last() else { return };
            path.clone_from(way);
            let n = if self.levels.len() < 2 {
                n
            } else if n == 0 {
                self.levels.pop();
                return self.lay(m);
            } else {
                n - 2
            };
            list.get(n).cloned()
        } else {
            self.list().get(n).cloned()
        };
        let Some(item) = item.filter(|i| !i.off && !i.text.is_empty()) else { return };
        path.push(item.id);
        if !item.more {
            self.close();
            self.ask(Ask::Choose(path, item.text));
        } else if beside {
            self.ask(Ask::Open(path));
        } else {
            self.open_row(n);
        }
    }
    fn open_row(&mut self, n: usize) {
        if self.of == Some(n) && !self.levels.is_empty() {
            return;
        }
        let id = self.list()[n].id;
        self.close_side();
        self.of = Some(n);
        self.menu.keep = Some(Act::Item(n));
        self.ask(Ask::Open(vec![id]));
    }

    /// While a menu of Windows is open it gets the mouse of the whole screen, so ours looks for itself.
    fn follow(&mut self, m: &Model) {
        let mut p = POINT::default();
        if unsafe { GetCursorPos(&mut p) }.is_err() {
            return;
        }
        let mut on = None;
        for (beside, pop) in [(true, &mut self.side), (false, &mut self.menu)] {
            let (r, a, s) = (pop.target(), pop.surface.area, pop.surface.s);
            let at = ((p.x - a.left) as f32 / s - r[0], (p.y - a.top) as f32 / s - r[1]);
            let inside = on.is_none() && pop.holds(p, 0.0);
            // The arrow keys may have marked another row; only a movement takes the mark back.
            if at != pop.pointer || !inside {
                pop.inside = inside;
            }
            pop.pointer = at;
            if inside {
                on = Some((beside, pop.hot(m).and_then(|h| if let Act::Item(n) = h.0 { Some(n) } else { None })));
            }
        }
        let [left, right, escape] = buttons();
        let pressed = left.1 || right.1;
        if self.down.is_none() && pressed && on.is_some() {
            self.down = on;
        } else if pressed && on.is_none() && self.down.is_none() || escape.1 && self.alone {
            // Windows' menu closes by itself then, unless the click was on another window of ours,
            // which never becomes active.
            let h = unsafe { WindowFromPoint(p) };
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            if self.alone || pid == std::process::id() {
                self.close();
                self.ask(Ask::Close);
            }
        }
        if self.down.is_some() {
            self.hit = Some(Instant::now());
        }
        if !left.0 && !right.0 {
            if let Some((beside, Some(n))) = self.down.take().filter(|d| Some(*d) == on) {
                self.pick(beside, n, m);
            }
        }
    }

    /// Submenus follow the pointer. Returns when to look again.
    pub fn tick(&mut self, now: Instant, m: &Model) -> Option<Duration> {
        if let Some(c) = &self.coming {
            if let Some(left) = PATIENCE.checked_sub(now - c.0).filter(|d| !d.is_zero()) {
                return Some(left);
            }
            self.plain();
            self.show(m);
        }
        if self.menu.is_menu() {
            self.follow(m);
        }
        let hand = self.menu.is_menu() && (self.menu.hot(m).is_some() || self.side.hot(m).is_some());
        if hand != std::mem::replace(&mut self.hand, hand) {
            crate::pointer::shape(if hand { IDC_HAND } else { IDC_ARROW });
        }
        if !self.menu.is_menu() {
            return None;
        }
        let look = Some(Duration::from_millis(12));
        let over = self.menu.hot(m).and_then(|h| if let Act::Item(n) = h.0 { Some(n) } else { None });
        let next = over.map(|n| self.list().get(n).is_some_and(|i| i.more).then_some(n)).filter(|n| *n != self.of);
        let Some(next) = next else {
            self.next = None;
            return look;
        };
        let since = self.next.filter(|s| s.0 == next).map_or(now, |s| s.1);
        self.next = Some((next, since));
        // The way into an open submenu may lead over other rows.
        let pause = Duration::from_millis(if self.of.is_some() { 220 } else { 90 });
        if let Some(left) = pause.checked_sub(now - since).filter(|d| !d.is_zero()) {
            return look.map(|l| l.min(left));
        }
        match next {
            Some(n) => self.open_row(n),
            None => self.close_side(),
        }
        look
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_on_its_monitor() {
        let m = RECT { left: -1920, top: 0, right: 0, bottom: 1080 };
        let has = |p, x, y| assert_eq!((part(m, (800, 760), p, 24).left, part(m, (800, 760), p, 24).top), (x, y));
        has((-1500, 100), -1524, 76);
        has((-1920, 0), -1920, 0);
        has((-1, 1079), -800, 320);
    }
    #[test]
    fn there_is_always_a_side_for_the_submenu() {
        // The widest menu and submenu, wherever the pointer is on a monitor.
        for p in (0..1920).step_by(7) {
            let a = part(RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, (1110, 760), (p, 0), 24);
            let x = (p - a.left) as f32;
            let left = if forward(x, 360.0, 1110.0) { x } else { x - 360.0 };
            assert!(left >= 0.0 && left + 360.0 <= 1110.0, "{p}: {left}");
            assert!(left + 366.0 + 360.0 <= 1102.0 || left - 366.0 >= 8.0, "{p}: {left}");
        }
    }
    #[test]
    fn mouse_or_keyboard() {
        use deskmenu::corner;
        let r = RECT { left: 100, top: 100, right: 400, bottom: 500 };
        assert!(corner(r, POINT { x: 101, y: 100 }) && corner(r, POINT { x: 400, y: 499 }));
        assert!(!corner(r, POINT { x: 100, y: 300 }) && !corner(r, POINT { x: 900, y: 100 }));
    }
}
