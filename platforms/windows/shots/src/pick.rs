//! What is being chosen: from the pointer and the keys to a part of the screen. No Windows here.
//! All places are pixels of the whole desktop, which may begin left of or above zero.

pub type At = (i32, i32);

/// Left, top, right, bottom.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Area(pub [i32; 4]);
impl Area {
    pub fn w(&self) -> i32 {
        self.0[2] - self.0[0]
    }
    pub fn h(&self) -> i32 {
        self.0[3] - self.0[1]
    }
    pub fn has(&self, (x, y): At) -> bool {
        x >= self.0[0] && x < self.0[2] && y >= self.0[1] && y < self.0[3]
    }
    pub fn cut(&self, o: Area) -> Area {
        let (a, b) = (self.0, o.0);
        let (l, t) = (a[0].max(b[0]), a[1].max(b[1]));
        Area([l, t, a[2].min(b[2]).max(l), a[3].min(b[3]).max(t)])
    }
    /// The smallest one around both; an empty one does not count.
    pub fn with(&self, o: Area) -> Area {
        if self.empty() {
            return o;
        }
        if o.empty() {
            return *self;
        }
        let (a, b) = (self.0, o.0);
        Area([a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
    }
    pub fn grow(&self, n: i32) -> Area {
        let a = self.0;
        Area([a[0] - n, a[1] - n, a[2] + n, a[3] + n])
    }
    pub fn moved(&self, (x, y): At) -> Area {
        let a = self.0;
        Area([a[0] + x, a[1] + y, a[2] + x, a[3] + y])
    }
    pub fn empty(&self) -> bool {
        self.w() <= 0 || self.h() <= 0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Area,
    Window,
    Screen,
    Text,
}
impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Area, Mode::Window, Mode::Screen, Mode::Text];
    pub fn parse(s: &str) -> Option<Mode> {
        Some(match s {
            "area" => Mode::Area,
            "window" => Mode::Window,
            "screen" => Mode::Screen,
            "text" => Mode::Text,
            _ => return None,
        })
    }
    /// Drawn with the pointer, not pointed at.
    pub fn drawn(self) -> bool {
        matches!(self, Mode::Area | Mode::Text)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Done {
    Area(Area),
    /// Index in the list of windows.
    Window(usize),
    /// Index in the list of monitors.
    Screen(usize),
    Text(Area),
}

/// Less than this is a click, not a drag.
const LEAST: i32 = 5;

pub struct Pick {
    pub mode: Mode,
    pub at: At,
    /// Where the drag began.
    pub from: Option<At>,
    /// Space is held while dragging: the area moves instead of growing.
    carried: bool,
    pub screens: Vec<Area>,
    /// Windows from the top one down.
    pub windows: Vec<Area>,
    all: Area,
}

impl Pick {
    pub fn new(mode: Mode, at: At, screens: Vec<Area>, windows: Vec<Area>) -> Pick {
        let all = screens.iter().fold(Area::default(), |a, s| a.with(*s));
        Pick { mode, at, from: None, carried: false, screens, windows, all }
    }
    pub fn screen(&self) -> usize {
        self.screens.iter().position(|s| s.has(self.at)).unwrap_or(0)
    }
    pub fn window(&self) -> Option<usize> {
        self.windows.iter().position(|w| w.has(self.at))
    }
    /// The area being drawn, with the pixels under both its corners.
    pub fn drawn(&self) -> Option<Area> {
        let (f, a) = (self.from?, self.at);
        let r = Area([f.0.min(a.0), f.1.min(a.1), f.0.max(a.0) + 1, f.1.max(a.1) + 1]).cut(self.all);
        (r.w() >= LEAST || r.h() >= LEAST).then_some(r)
    }
    /// What would be taken now.
    pub fn aimed(&self) -> Option<Area> {
        match self.mode {
            Mode::Area | Mode::Text => self.drawn(),
            Mode::Window => self.window().map(|n| self.windows[n].cut(self.all)),
            Mode::Screen => self.screens.get(self.screen()).copied(),
        }
    }
    pub fn go(&mut self, to: At) {
        if self.carried {
            if let Some(f) = &mut self.from {
                *f = (f.0 + to.0 - self.at.0, f.1 + to.1 - self.at.1);
            }
        }
        self.at = to;
    }
    pub fn down(&mut self) {
        self.from = Some(self.at);
        self.carried = false;
    }
    pub fn up(&mut self) -> Option<Done> {
        let drawn = self.drawn();
        let from = self.from.take()?;
        self.carried = false;
        match self.mode {
            // A thin line is a slip of the hand.
            Mode::Area => drawn.filter(|a| a.w() >= LEAST && a.h() >= LEAST).map(Done::Area),
            Mode::Text => drawn.filter(|a| a.w() >= LEAST && a.h() >= LEAST).map(Done::Text),
            // Let go elsewhere, it was not meant.
            Mode::Window => self.window().filter(|n| self.windows[*n].has(from)).map(Done::Window),
            Mode::Screen => self.screens.get(self.screen()).filter(|s| s.has(from)).map(|_| Done::Screen(self.screen())),
        }
    }
    /// Space: moves what is being drawn, or changes between an area and a window, as on the Mac.
    pub fn space(&mut self, down: bool) {
        if self.from.is_some() && self.mode.drawn() {
            self.carried = down;
        } else if down {
            self.from = None;
            self.mode = if self.mode == Mode::Window { Mode::Area } else { Mode::Window };
        }
    }
    /// Enter: what is aimed at, or else the whole monitor.
    pub fn enter(&self) -> Done {
        match self.mode {
            Mode::Window => self.window().map_or(Done::Screen(self.screen()), Done::Window),
            Mode::Text => Done::Text(self.drawn().unwrap_or(self.screens[self.screen()])),
            Mode::Area => self.drawn().map_or(Done::Screen(self.screen()), Done::Area),
            Mode::Screen => Done::Screen(self.screen()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(mode: Mode) -> Pick {
        // The left monitor is smaller and begins below zero.
        Pick::new(mode, (100, 100), vec![Area([0, 0, 1920, 1080]), Area([-1280, 100, 0, 820])], vec![Area([200, 200, 600, 500]), Area([-1290, 90, 10, 830]), Area([100, 100, 900, 900])])
    }

    #[test]
    fn draws_an_area_across_monitors() {
        let mut p = pick(Mode::Area);
        p.go((50, 300));
        p.down();
        assert_eq!(p.aimed(), None);
        p.go((-100, 200));
        assert_eq!(p.aimed(), Some(Area([-100, 200, 51, 301])));
        assert_eq!(p.up(), Some(Done::Area(Area([-100, 200, 51, 301]))));
        assert!(p.up().is_none() && p.from.is_none());
        // Up to the last pixel of the screen, not beyond it.
        p.go((1900, 1000));
        p.down();
        p.go((1919, 1079));
        assert_eq!(p.up(), Some(Done::Area(Area([1900, 1000, 1920, 1080]))));
    }

    #[test]
    fn a_click_or_a_line_is_nothing() {
        let mut p = pick(Mode::Area);
        p.down();
        assert_eq!(p.up(), None);
        p.down();
        p.go((400, 101));
        assert_eq!(p.up(), None);
    }

    #[test]
    fn space_carries_the_area() {
        let mut p = pick(Mode::Area);
        p.down();
        p.go((200, 200));
        p.space(true);
        p.go((250, 220));
        assert_eq!(p.aimed(), Some(Area([150, 120, 251, 221])));
        p.space(false);
        p.go((260, 220));
        assert_eq!(p.aimed(), Some(Area([150, 120, 261, 221])));
        assert_eq!(p.mode, Mode::Area);
        p.up();
        p.space(true);
        assert_eq!(p.mode, Mode::Window);
    }

    #[test]
    fn takes_the_window_on_top() {
        let mut p = pick(Mode::Window);
        p.go((300, 300));
        assert_eq!(p.aimed(), Some(Area([200, 200, 600, 500])));
        p.down();
        assert_eq!(p.up(), Some(Done::Window(0)));
        p.go((150, 150));
        assert_eq!(p.window(), Some(2));
        // Cut where it reaches out of the screen.
        p.go((-600, 300));
        assert_eq!(p.aimed(), Some(Area([-1280, 90, 10, 830])));
        p.down();
        p.go((300, 300));
        assert_eq!(p.up(), None);
        p.go((1500, 20));
        assert_eq!((p.aimed(), p.enter()), (None, Done::Screen(0)));
    }

    #[test]
    fn takes_the_monitor_under_the_pointer() {
        let mut p = pick(Mode::Screen);
        p.go((-5, 400));
        assert_eq!((p.screen(), p.enter()), (1, Done::Screen(1)));
        p.down();
        assert_eq!(p.up(), Some(Done::Screen(1)));
        assert_eq!(pick(Mode::Text).enter(), Done::Text(Area([0, 0, 1920, 1080])));
    }
}
