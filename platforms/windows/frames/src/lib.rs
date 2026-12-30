//! Ultra Frames: rounded corners and Mac-like buttons for the windows of other programs.
//!
//! Everything is drawn in small windows of our own, placed directly above the window they belong
//! to. Nothing is injected; see README.md for the limits that follow from that.
#[cfg(windows)]
mod config;
#[cfg(windows)]
mod glass;
#[cfg(windows)]
mod grow;
#[cfg(windows)]
mod keep;
#[cfg(windows)]
mod layer;
#[cfg(windows)]
mod open;
#[cfg(windows)]
mod paint;
#[cfg(windows)]
mod probe;
#[cfg(windows)]
mod shift;
#[cfg(windows)]
mod strip;
#[cfg(windows)]
mod tree;
#[cfg(windows)]
mod wall;

#[cfg(windows)]
pub use app::main;
#[cfg(windows)]
use app::{command, data_dir, log, INPUT};

#[cfg(windows)]
mod app {
    use super::{
        config::{self, Buttons, Config},
        glass::{self, Glass, Shape},
        grow::{self, Grow},
        keep,
        layer::{self, Layer},
        open,
        paint::{self, Pic, Rgb},
        shift::{self, Moved},
        strip,
        probe::{self, Look, CLOSE, MAX, MIN},
        tree,
        wall::Wall,
    };
    use std::{
        cell::RefCell,
        collections::{HashMap, HashSet},
        time::{Duration, Instant},
    };
    use windows::{
        core::*,
        Win32::{
            Foundation::*,
            Graphics::Dwm::DwmFlush,
            System::{Com::*, LibraryLoader::*, Threading::*},
            UI::{Accessibility::*, Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
        },
    };

    /// The window that stands for the whole program: receives messages, `WM_CLOSE` quits.
    pub const INPUT: PCWSTR = w!("UltraFrameInput");
    /// Windows' own animations have ended by then.
    const SETTLE: Duration = Duration::from_millis(220);
    const FADE: f32 = 0.10;
    /// Whoever moves a window waits until it has rested for so long.
    const CALM: Duration = Duration::from_millis(150);

    pub fn data_dir() -> std::path::PathBuf {
        let d = std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories");
        let _ = std::fs::create_dir_all(&d);
        d
    }
    pub fn log(s: &str) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("frames.log")) {
            let _ = writeln!(f, "{s}");
        }
    }

    /// Minimizes, maximizes or restores as the program's own button would.
    pub fn command(h: HWND, cmd: SHOW_WINDOW_CMD) {
        unsafe {
            // Web pages that look like programs may have no system commands.
            if probe::style(h) & WS_SYSMENU.0 == 0 {
                let _ = ShowWindowAsync(h, cmd);
                return;
            }
            let sc = match cmd {
                SW_MAXIMIZE => SC_MAXIMIZE,
                SW_MINIMIZE => SC_MINIMIZE,
                _ => SC_RESTORE,
            };
            if let Err(e) = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(sc as usize), LPARAM(0)) {
                log(&format!("button: {e}"));
            }
        }
    }

    /// Windows calls back while we are asking another program something, so events only queue up.
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Event {
        Win(u32, isize),
        /// Mouse on one of our layers: message and point inside it.
        Mouse(isize, u32, i32, i32),
        Settings,
        Display,
        Wallpaper,
        Quit,
    }
    thread_local! {
        static QUEUE: RefCell<Vec<Event>> = const { RefCell::new(vec![]) };
    }
    fn push(e: Event) {
        QUEUE.with_borrow_mut(|q| {
            if q.last() != Some(&e) {
                q.push(e);
            }
        });
    }

    extern "system" fn winevent(_: HWINEVENTHOOK, e: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
        if object == OBJID_WINDOW.0 && child == 0 && !h.is_invalid() {
            push(Event::Win(e, h.0 as isize));
        }
    }

    extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        let at = ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
        match m {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as _),
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSELEAVE => push(Event::Mouse(h.0 as isize, m, at.0, at.1)),
            _ => {}
        }
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    extern "system" fn input_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match m {
            WM_CLOSE => {
                push(Event::Quit);
                return LRESULT(0);
            }
            WM_QUERYENDSESSION => return LRESULT(1),
            WM_ENDSESSION if w.0 != 0 => push(Event::Quit),
            WM_DISPLAYCHANGE | WM_DPICHANGED => push(Event::Display),
            WM_SETTINGCHANGE if w.0 as u32 == SPI_SETDESKWALLPAPER.0 => push(Event::Wallpaper),
            WM_SETTINGCHANGE if w.0 as u32 == SPI_SETWORKAREA.0 => push(Event::Display),
            _ if m == config::changed_message() => push(Event::Settings),
            _ => {}
        }
        unsafe { DefWindowProcW(h, m, w, l) }
    }

    thread_local! {
        /// Programs whose maximized windows do not stay down for our title bar.
        static STUBBORN: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    }
    /// Asks for the buttons again when a program was busy or still starting.
    const RETRY: [u64; 5] = [150, 500, 1500, 4000, 12000];

    struct Frame {
        h: HWND,
        rect: RECT,
        zoomed: bool,
        /// Snapped, or maximized: Windows leaves these square.
        square: bool,
        s: f32,
        look: Option<Look>,
        tries: usize,
        ask_at: Option<Instant>,
        glass: Option<Glass>,
        /// Belongs to Windows itself, so it gets glass.
        system: bool,
        refused: bool,
        /// First seen then; `None` when it is not new.
        born: Option<Instant>,
        /// Title bar with our title; only over title bars of Windows.
        cover: Option<Layer>,
        /// Keeps the old buttons from being clicked through the cover.
        guard: Option<Layer>,
        lights: Option<Layer>,
        /// The program's icons, moved aside for our buttons.
        moved_icons: Option<Moved>,
        /// The icons from left to right, and the one under the mouse.
        icons: Vec<(i32, i32)>,
        pointed: Option<usize>,
        pressed: bool,
        /// Their picture failed.
        no_shift: bool,
        /// When the left side is looked at again, how often it was another then, and what lay there.
        check_at: Option<Instant>,
        votes: u32,
        hits: Vec<u32>,
        /// It was open before and has only been away.
        back: bool,
        /// A place between our buttons on the screen, and the colour drawn there.
        mark: Option<(i32, i32, Rgb)>,
        corners: Vec<Layer>,
        colour: Option<Rgb>,
        /// The same on the left side, where a program's own title bar may look different.
        tone: Option<Rgb>,
        /// Whether there is room on the left could not be seen yet.
        unsure: bool,
        /// The layers are those of a title bar above the window.
        strip: bool,
        /// When it was last moved down for our title bar, and how often shortly after another.
        lowered: (Option<Instant>, u32),
        moved: Instant,
        sample_at: Vec<Instant>,
        hover: Option<usize>,
        inside: bool,
        down: Option<usize>,
        active: bool,
        title: String,
        program: String,
        /// Hidden until then, because Windows is animating the window.
        show_at: Option<Instant>,
        fade: Option<Instant>,
        dirty: bool,
        desk_dirty: bool,
    }

    fn w(r: RECT) -> i32 {
        r.right - r.left
    }
    fn ht(r: RECT) -> i32 {
        r.bottom - r.top
    }

    /// Our buttons from left to right, with the middle of each, and what is drawn under them.
    struct Row {
        rect: RECT,
        mids: Vec<(usize, f32)>,
        y: f32,
        left: bool,
    }

    /// Radius, distance between the middles, distance of the outer one from the side, in dips.
    const LIGHT: (f32, f32, f32) = (6.0, 20.0, 19.0);

    /// What the buttons need on the left side.
    const WIDE: f32 = LIGHT.2 + 2.0 * LIGHT.1 + 15.0;

    fn row(f: RECT, s: f32, l: &Look, left: bool) -> Row {
        let (_, pitch, side) = LIGHT;
        let y = l.height as f32 / 2.0;
        if left {
            let wide = l.room.unwrap_or((WIDE * s) as i32);
            return Row { rect: RECT { left: f.left, top: f.top, right: f.left + wide, bottom: f.top + l.height }, mids: [CLOSE, MIN, MAX].iter().enumerate().map(|(i, b)| (*b, (side + pitch * i as f32) * s)).collect(), y, left };
        }
        // In place of the old ones, close stays in the corner where the hand expects it.
        let rect = RECT { left: f.right - l.left, top: f.top, right: f.right - l.right, bottom: f.top + l.height };
        let have: Vec<usize> = [CLOSE, MAX, MIN].into_iter().filter(|b| l.has[*b]).collect();
        let first = if have.len() == 1 { w(rect) as f32 / 2.0 } else { side * s };
        Row { rect, mids: have.iter().enumerate().rev().map(|(i, b)| (*b, w(rect) as f32 - first - pitch * i as f32 * s)).collect(), y, left: false }
    }
    impl Row {
        fn at(&self, x: i32, s: f32) -> Option<usize> {
            let reach = LIGHT.1 / 2.0 * s;
            // Up to the side of the window, so that a corner can be hit without aiming.
            let side = |i: usize, m: f32| if self.left { i == 0 && (x as f32) < m } else { i + 1 == self.mids.len() && x as f32 > m };
            self.mids.iter().enumerate().find(|(i, (_, m))| (x as f32 - m).abs() <= reach || side(*i, *m)).map(|(_, b)| b.0)
        }
    }

    /// How far icons that begin at `first` move to leave `zone` to our buttons.
    pub fn aside(first: i32, s: f32, zone: i32) -> i32 {
        (zone + (4.0 * s) as i32 - first).max(0)
    }

    fn draw_lights(p: &mut Pic, r: &Row, s: f32, f: &Frame, bg: Rgb) {
        let light = paint::bright(bg);
        for &(b, x) in &r.mids {
            let has = f.look.is_some_and(|l| l.has[b]);
            let colour: Rgb = if !has || !(f.active || f.inside) {
                if light { [205, 205, 207] } else { [84, 84, 88] }
            } else {
                match b {
                    CLOSE => [255, 95, 87],
                    MIN => [254, 188, 46],
                    _ => [40, 200, 64],
                }
            };
            let colour = if f.down == Some(b) && f.hover == Some(b) { paint::mix(colour, [0; 3], 0.22) } else { colour };
            let q = LIGHT.0 * s;
            p.dot(x, r.y, q, paint::mix(colour, [0; 3], 0.14), 1.0);
            p.dot(x, r.y, q - 0.6 * s, colour, 1.0);
            if f.inside && has {
                let ink = paint::mix(colour, [0; 3], 0.62);
                let (k, line) = (2.5 * s, 1.25 * s);
                match b {
                    CLOSE => {
                        p.line([x - k, r.y - k], [x + k, r.y + k], line, ink, 1.0);
                        p.line([x - k, r.y + k], [x + k, r.y - k], line, ink, 1.0);
                    }
                    MIN => p.line([x - 3.2 * s, r.y], [x + 3.2 * s, r.y], line, ink, 1.0),
                    _ => {
                        p.line([x - 3.2 * s, r.y], [x + 3.2 * s, r.y], line, ink, 1.0);
                        p.line([x, r.y - 3.2 * s], [x, r.y + 3.2 * s], line, ink, 1.0);
                    }
                }
            }
        }
    }

    impl Frame {
        fn new(h: HWND) -> Frame {
            let now = Instant::now();
            Frame { h, rect: probe::frame(h), zoomed: false, square: false, s: probe::scale(h), look: None, tries: 0, ask_at: Some(now), glass: None, system: glass::wanted(h), refused: false, born: None, cover: None, guard: None, lights: None, moved_icons: None, icons: vec![], pointed: None, pressed: false, no_shift: false, check_at: None, votes: 0, hits: vec![], back: false, mark: None, corners: vec![], colour: None, tone: None, unsure: false, strip: false, lowered: (None, 0), moved: now, sample_at: vec![], hover: None, inside: false, down: None, active: false, title: probe::title(h), program: probe::program(h), show_at: Some(now + SETTLE), fade: None, dirty: true, desk_dirty: true }
        }
        fn layers(&self) -> Vec<HWND> {
            // From the lowest up.
            let own = |l: &Layer| l.shown.then_some(l.hwnd);
            let low = [&self.cover, &self.guard, &self.lights].into_iter().flatten().filter_map(own);
            let high = self.glass.iter().map(|g| g.layer()).chain(&self.corners).filter_map(own);
            low.chain(self.moved_icons.iter().flat_map(|m| m.layers())).chain(high).collect()
        }
        fn each(&mut self, mut f: impl FnMut(&mut Layer)) {
            [&mut self.cover, &mut self.guard, &mut self.lights].into_iter().flatten().chain(self.moved_icons.as_mut().map(|m| &mut m.top)).chain(&mut self.corners).for_each(&mut f);
            self.moved_icons.iter_mut().for_each(|m| m.sync());
        }
        fn hide(&mut self) {
            self.each(|l| l.show(false));
            if let Some(g) = &mut self.glass {
                g.turn(false);
            }
            (self.hover, self.down, self.inside, self.pointed) = (None, None, false, None);
        }
        fn settle(&mut self) {
            self.hide();
            self.show_at = Some(Instant::now() + SETTLE);
            self.dirty = true;
            self.desk_dirty = true;
        }
        fn ask(&mut self, cfg: &Config, now: Instant) {
            let old = self.look;
            let found = if cfg.buttons == Buttons::Off { Ok(None) } else { probe::look(self.h, self.s) };
            let wait = RETRY.get(self.tries).map(|t| now + Duration::from_millis(*t));
            self.tries += 1;
            self.ask_at = None;
            match found {
                Ok(Some(mut l)) => {
                    self.unsure = false;
                    if cfg.buttons == Buttons::Left && !l.plain {
                        match self.side(cfg, l) {
                            Ok(n) => l = n,
                            // Under our own buttons nothing can be seen if the window gives no picture.
                            Err(_) => {
                                if let Some(o) = old.filter(|o| o.height == l.height) {
                                    l = Look { room: o.room, tabs: o.tabs, fill: o.fill, clear: o.clear, icons: o.icons, ..l };
                                }
                            }
                        }
                        if l.room.is_none() && !l.tabs {
                            (self.unsure, self.ask_at) = (true, wait);
                        }
                    }
                    self.look = Some(l);
                }
                // Drawn buttons cannot be seen under ours; the place from the right side is the same.
                Ok(None) if old.is_some_and(|l| l.drawn) && cfg.buttons != Buttons::Off => {}
                Ok(None) => (self.look, self.ask_at) = (None, wait),
                // What was known a moment ago is better than the old buttons.
                Err(probe::Busy) => self.ask_at = wait,
            }
            if self.look != old || old.is_none() && self.tries == 1 {
                log(&format!("{} {}: {:?}{}", probe::class(self.h), probe::program(self.h), self.look, if self.zoomed { ", maximized" } else { "" }));
            }
            if self.look.is_none() {
                (self.cover, self.guard, self.lights, self.moved_icons) = (None, None, None, None);
            }
            self.sample_at.push(now);
            self.dirty = true;
        }
        /// Adds what lies on the left side.
        fn side(&mut self, cfg: &Config, l: Look) -> std::result::Result<Look, probe::Busy> {
            let under = self.lights.is_some() && self.look.is_some_and(|o| o.room.is_some());
            let n = probe::side(self.h, self.s, l.height, WIDE, !under)?;
            let icons = n.icons.first().zip(n.icons.last()).map(|(a, b)| (a.0, b.1)).filter(|_| cfg.shift && !self.no_shift);
            self.icons = n.icons;
            let zone = (WIDE * self.s) as i32;
            let room = n.room.or(icons.map(|(a, b)| b + aside(a, self.s, zone) + (shift::PAD * self.s) as i32));
            Ok(Look { room, tabs: room.is_none(), fill: n.fill, clear: n.clear, icons, ..l })
        }
        /// Programs change their title bars, for instance when a side panel opens.
        fn check(&mut self, cfg: &Config, now: Instant, slow: bool) {
            let Some(l) = self.look.filter(|l| cfg.buttons == Buttons::Left && !l.plain && (l.room.is_some() || l.tabs)) else { return };
            if slow && self.active {
                let to = l.room.unwrap_or((200.0 * self.s) as i32);
                let hits: Vec<u32> = (0..to).step_by((16.0 * self.s) as usize).map_while(|x| probe::hit(self.h, self.rect.left + x, self.rect.top + l.height / 2).ok()).collect();
                if hits != self.hits {
                    self.hits = hits;
                    self.check_at = Some(now);
                }
                self.check_at.get_or_insert(now + Duration::from_secs(15));
            }
            if self.check_at.is_none_or(|t| t > now) {
                return;
            }
            self.check_at = None;
            let Ok(n) = self.side(cfg, l) else { return };
            if n == l {
                self.votes = 0;
                return;
            }
            // The place of the buttons changes only when it stays that way.
            if (n.tabs, n.icons.is_some()) != (l.tabs, l.icons.is_some()) && self.votes < 2 {
                self.votes += 1;
                self.check_at = Some(now + Duration::from_secs(1));
                return;
            }
            self.votes = 0;
            if n.tabs != l.tabs {
                log(&format!("{}: now {n:?}", probe::program(self.h)));
                if l.tabs {
                    strip::raise(self.h);
                }
            }
            (self.look, self.dirty) = (Some(n), true);
            self.sample_at.push(now);
        }
        fn left(&self, cfg: &Config) -> bool {
            cfg.buttons == Buttons::Left && self.look.is_some_and(|l| l.plain || l.room.is_some())
        }
        /// Height of our title bar above the window, or 0.
        fn above(&self, cfg: &Config) -> i32 {
            self.above_as(cfg, self.zoomed)
        }
        fn above_as(&self, cfg: &Config, zoomed: bool) -> i32 {
            // A window that does not stay down is left where it wants to be.
            let stays = if zoomed { !STUBBORN.with_borrow(|s| s.contains(&self.program)) } else { self.lowered.1 < 5 };
            let has = cfg.strip && stays && self.look.is_some_and(|l| !l.plain && l.tabs);
            if has { (strip::HEIGHT * self.s) as i32 } else { 0 }
        }
        /// The window together with it.
        fn outer(&self, cfg: &Config) -> RECT {
            RECT { top: self.rect.top - if self.waits(cfg) { 0 } else { self.above(cfg) }, ..self.rect }
        }
        /// It still has to move down before our title bar fits above it.
        fn waits(&self, cfg: &Config) -> bool {
            let n = self.above(cfg);
            n > 0 && self.square && self.rect.top - n < probe::monitor(self.h).rcWork.top - 1
        }
        fn row(&self, cfg: &Config, l: &Look) -> Row {
            match self.above(cfg) {
                0 => row(self.rect, self.s, l, self.left(cfg)),
                n => row(self.outer(cfg), self.s, &Look { height: n, room: None, ..*l }, true),
            }
        }
        /// Makes room for it.
        fn lower(&mut self, cfg: &Config, kept: &mut keep::Kept, now: Instant) {
            let n = self.above(cfg);
            if n == 0 || self.lowered.0.is_some_and(|t| now - t < Duration::from_millis(250)) {
                return;
            }
            if strip::lower(self.h, n, now.saturating_duration_since(self.moved) > CALM, || kept.low(self.h)) {
                let again = self.lowered.0.is_some_and(|t| now - t < Duration::from_secs(4));
                self.lowered = (Some(now), if again { self.lowered.1 + 1 } else { 1 });
                if self.lowered.1 == if self.zoomed { 3 } else { 5 } {
                    log(&format!("does not stay down: {} {:?}, work area {:?}, maximized {}", probe::program(self.h), self.rect, probe::monitor(self.h).rcWork, self.zoomed));
                    if self.zoomed {
                        STUBBORN.with_borrow_mut(|s| s.insert(self.program.clone()));
                        self.lowered = (None, 0);
                    }
                    strip::raise(self.h);
                    self.cover = None;
                    self.dirty = true;
                    self.desk_dirty = true;
                }
            }
        }

        /// Middles of our buttons in the window.
        fn dots(&self, cfg: &Config) -> Vec<(f32, f32)> {
            let Some(l) = self.look.filter(|_| self.lights.is_some()) else { return vec![] };
            let r = self.row(cfg, &l);
            r.mids.iter().map(|m| (m.1 + (r.rect.left - self.rect.left) as f32, r.y)).collect()
        }

        /// Reads the title bar's colour beside the old buttons, where nothing of ours lies.
        fn sample(&mut self) {
            let Some(l) = self.look else { return };
            let (y, n) = (self.rect.top + 4, l.height - 8);
            let seen = |x, y| unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) == self.h };
            // Beside our buttons, or under them as long as there are none and that is all there is.
            let mut at = vec![self.rect.right - l.left - 2];
            if self.lights.is_none() {
                at.push(self.rect.right - l.left + 2);
            }
            let Some(x) = at.into_iter().find(|x| n >= 3 && *x > self.rect.left && seen(*x, y) && seen(*x, y + n - 1)) else { return };
            let now = Instant::now();
            if let Some(g) = self.glass.as_ref().filter(|g| g.steady_at > now) {
                self.sample_at.push(g.steady_at);
                return;
            }
            // Whether pictures of the screen show the glass; between our buttons it lies on a known colour.
            let glass = self.glass.as_ref().filter(|g| self.mark.is_none_or(|(x, y, bg)| paint::screen(x, y, 1, 1).is_some_and(|v| g.lies_on(x, y, bg, v[0]))));
            let read = |x: i32| paint::screen(x, y, 1, n).and_then(|mut v| {
                // The glass lies over our title bar as well, so its own colour is needed.
                glass.iter().for_each(|g| g.without(x, y, &mut v));
                paint::main_colour(&v)
            });
            let c = read(x);
            // Our buttons are see-through there.
            let ours = |x, y| self.lights.as_ref().is_some_and(|g| unsafe { WindowFromPoint(POINT { x, y }) } == g.hwnd);
            let beside = l.room.and(l.clear).map(|c| self.rect.left + c).filter(|x| [y, y + n - 1].iter().all(|y| seen(*x, *y) || ours(*x, *y)));
            let tone = beside.and_then(read);
            if tone.is_some() && tone != self.tone {
                (self.tone, self.dirty) = (tone, true);
            }
            if c.is_some() && c != self.colour {
                self.colour = c;
                self.dirty = true;
            }
        }

        fn draw_buttons(&mut self, cfg: &Config) -> Result<()> {
            let (Some(l), Some(bg)) = (self.look, self.colour) else { return Ok(()) };
            let (f, s, left) = (self.rect, self.s, self.left(cfg));
            let alpha = self.alpha();
            let r = self.row(cfg, &l);
            let above = self.above(cfg);
            if (above > 0) != self.strip {
                self.strip = above > 0;
                (self.cover, self.guard, self.lights) = (None, None, None);
            }
            // Windows' own rounding under ours, and its thin border at the top.
            let round = if self.square || !probe::rounds() { 0.0 } else { 8.0 * s - 1.0 };
            let edge = if self.zoomed { 0 } else { 1 };
            // In a title bar of the program's own the old ones are painted over and ours lie on the left.
            let own = left && !l.plain;
            let ink = if paint::bright(bg) { [0; 3] } else { [255; 3] };
            let faint = if self.active { 0.86 } else { 0.45 };
            if above > 0 {
                self.draw_strip(above, bg, ink, faint, w(r.rect), alpha)?;
                let mut p = Pic::new(l.left - l.right, l.height);
                p.fill(bg);
                let g = match &mut self.guard {
                    Some(g) => g,
                    None => self.guard.insert(Layer::new(true)?),
                };
                g.draw(f.right - l.left, f.top, p, alpha);
            } else if left && !own {
                let mut p = Pic::new(w(f) - 2 * edge, l.height - edge);
                p.fill(bg);
                p.round_top(round, true, true);
                let gap = p.w + edge - l.left;
                p.clear_columns(gap - 4, gap);
                // Clear of our buttons on the left and of the seen-through gap on the right.
                p.text(&self.title, 13.0 * s, p.w / 2, w(r.rect), gap - (10.0 * s) as i32, ink, faint);
                let c = match &mut self.cover {
                    Some(c) => c,
                    None => self.cover.insert(Layer::new(false)?),
                };
                c.draw(f.left + edge, f.top + edge, p, alpha);
                let g = match &mut self.guard {
                    Some(g) => g,
                    None => self.guard.insert(Layer::new(true)?),
                };
                g.draw(f.right - l.left, f.top + edge, Pic::catcher(l.left - l.right, l.height - edge), 255);
            } else if own {
                self.cover = None;
                let mut p = Pic::new(l.left - l.right, l.height - edge);
                p.fill(bg);
                if l.right == 0 {
                    p.round_top(round, false, true);
                }
                let g = match &mut self.guard {
                    Some(g) => g,
                    None => self.guard.insert(Layer::new(true)?),
                };
                g.draw(f.right - l.left, f.top + edge, p, alpha);
            } else {
                (self.cover, self.guard) = (None, None);
            }
            let bg = if own { self.tone.unwrap_or(bg) } else { bg };
            let mut p = if above > 0 || left { Pic::catcher(w(r.rect), ht(r.rect)) } else { Pic::new(w(r.rect), ht(r.rect)) };
            if let Some(b) = l.fill.filter(|_| own) {
                // Only what is there, so that no edge shows where the colours differ a little.
                p.block(b, bg);
            }
            if above == 0 && !left {
                p.fill(bg);
                if l.right == 0 {
                    p.round_top(round, false, true);
                }
                if edge == 1 {
                    // The border of the window stays in sight.
                    p.px[..p.w as usize].fill(0);
                }
            }
            draw_lights(&mut p, &r, s, self, bg);
            self.mark = r.mids.first().map(|m| (r.rect.left + (m.1 + LIGHT.1 / 2.0 * s) as i32, r.rect.top + r.y as i32, bg));
            let g = match &mut self.lights {
                Some(g) => g,
                None => self.lights.insert(Layer::new(true)?),
            };
            g.draw(r.rect.left, r.rect.top, p, alpha);
            self.draw_icons(l.icons.filter(|_| own), l.height, bg, alpha);
            Ok(())
        }
        fn aside(&self, first: i32) -> i32 {
            aside(first, self.s, (WIDE * self.s) as i32)
        }
        fn draw_icons(&mut self, icons: Option<(i32, i32)>, high: i32, bg: Rgb, alpha: u8) {
            let Some((a, b)) = icons else {
                self.moved_icons = None;
                return;
            };
            if self.moved_icons.is_none() {
                match Moved::new(self.h) {
                    Ok(m) => self.moved_icons = Some(m),
                    Err(e) => {
                        log(&format!("icons stay where they are: {e}"));
                        (self.no_shift, self.check_at, self.votes) = (true, Some(Instant::now()), 2);
                        return;
                    }
                }
            }
            let (pad, by) = ((shift::PAD * self.s) as i32, self.aside(a));
            let mut p = Pic::catcher(b + 1 - a + 2 * pad, high - 2);
            if let Some(i) = self.pointed.and_then(|i| self.icons.get(i)) {
                let ink = if paint::bright(bg) { [0; 3] } else { [255; 3] };
                let x = (i.0 + i.1 + 1) as f32 / 2.0 - (a - pad) as f32;
                p.dot(x, high as f32 / 2.0 - 1.0, (15.0 * self.s).min(x).min(p.w as f32 - x), ink, 0.10);
            }
            if let Some(m) = &mut self.moved_icons {
                m.draw(self.rect.left + a - pad + by, self.rect.top + 1, a - pad, p, alpha);
            }
        }

        /// Our title bar above the window. It reaches a little over the window to fill its rounded corners.
        fn draw_strip(&mut self, high: i32, bg: Rgb, ink: Rgb, faint: f32, side: i32, alpha: u8) -> Result<()> {
            let (f, s) = (self.rect, self.s);
            let round = if self.square || !probe::rounds() { 0.0 } else { 8.0 * s };
            let mut t = Pic::new(w(f), high);
            t.fill(bg);
            t.round_top(round, true, true);
            t.text(&self.title, 13.0 * s, t.w / 2, side, t.w - side, ink, faint);
            let mut p = Pic::new(w(f), high + (round.ceil() as i32).max(1));
            p.px[..t.px.len()].copy_from_slice(&t.px);
            p.join(high, round, bg);
            let c = match &mut self.cover {
                Some(c) => c,
                None => self.cover.insert(Layer::new(true)?),
            };
            c.draw(f.left, f.top - high, p, alpha);
            Ok(())
        }

        fn draw_corners(&mut self, wall: &mut Wall, cfg: &Config) -> Result<()> {
            let (f, r) = (self.outer(cfg), 12.0 * self.s);
            let n = r.ceil() as i32;
            let m = probe::monitor(self.h).rcMonitor;
            while self.corners.len() < 4 {
                self.corners.push(Layer::new(false)?);
            }
            let alpha = self.alpha();
            for (i, c) in self.corners.iter_mut().enumerate() {
                let (right, bottom) = (i % 2 == 1, i > 1);
                let (x, y) = (if right { f.right - n } else { f.left }, if bottom { f.bottom - n } else { f.top });
                c.draw(x, y, paint::corner(n, r, right, bottom, &wall.corner(x, y, n, right, bottom, m)), alpha);
            }
            Ok(())
        }

        fn alpha(&self) -> u8 {
            self.fade.map_or(255, |t| (t.elapsed().as_secs_f32() / FADE * 255.0).min(255.0) as u8)
        }
    }

    struct App {
        cfg: Config,
        frames: HashMap<isize, Frame>,
        /// Whether a window belongs to a game or to us and is left alone, looked up once.
        games: HashMap<isize, bool>,
        /// Buttons and colour of windows that are minimized or hidden, for when they come back.
        known: HashMap<isize, (Look, Rgb)>,
        hooks: Vec<HWINEVENTHOOK>,
        moves: HashMap<u32, HWINEVENTHOOK>,
        wall: Wall,
        kept: keep::Kept,
        /// Every window seen so far; only others are new.
        met: HashSet<isize>,
        /// The next look around does not take what it finds for new.
        settling: bool,
        /// Windows whose own transitions come back then.
        later: Vec<(Instant, isize)>,
        scan_at: Option<Instant>,
        dragged: Option<isize>,
        /// Last click beside the buttons.
        clicked: Option<(Instant, isize)>,
        front: isize,
        /// A program fills the screen; nothing is asked or drawn until it is gone.
        rest: bool,
        grow: Option<Grow>,
        wheel: Option<tree::Wheel>,
        tick: Instant,
    }

    unsafe extern "system" fn collect(h: HWND, l: LPARAM) -> BOOL {
        unsafe { &mut *(l.0 as *mut Vec<HWND>) }.push(h);
        true.into()
    }

    impl App {
        fn hook(&mut self) {
            let groups = [
                (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
                (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),
                (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
                (EVENT_OBJECT_DESTROY, EVENT_OBJECT_REORDER),
                (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
            ];
            self.unhook();
            // At rest only the question which window is in front remains.
            let n = if self.rest { 1 } else { groups.len() };
            self.hooks = groups[..n].iter().map(|(a, b)| unsafe { SetWinEventHook(*a, *b, None, Some(winevent), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) }).collect();
        }
        fn unhook(&mut self) {
            for k in self.hooks.drain(..).chain(self.moves.drain().map(|m| m.1)) {
                let _ = unsafe { UnhookWinEvent(k) };
            }
        }
        /// Movement and titles only from threads that own one of the windows. For the whole system
        /// there would be an event for every movement of the mouse.
        fn hook_moves(&mut self) {
            let want: HashMap<u32, u32> = self.frames.values().map(|f| {
                let mut pid = 0;
                (unsafe { GetWindowThreadProcessId(f.h, Some(&mut pid)) }, pid)
            }).collect();
            self.moves.retain(|t, k| {
                let keep = want.contains_key(t);
                if !keep {
                    let _ = unsafe { UnhookWinEvent(*k) };
                }
                keep
            });
            for (t, p) in want {
                self.moves.entry(t).or_insert_with(|| unsafe { SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE, None, Some(winevent), p, t, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) });
            }
        }

        fn front(&mut self) {
            let h = unsafe { GetForegroundWindow() };
            if h.is_invalid() {
                return;
            }
            let id = h.0 as isize;
            let rest = probe::fills(h);
            if rest != self.rest {
                self.rest = rest;
                if rest {
                    self.grow = None;
                    self.settling = true;
                }
                self.hook();
                self.scan_at = Some(Instant::now());
            }
            if id == self.front {
                return;
            }
            let now = Instant::now();
            for i in [self.front, id] {
                if let Some(f) = self.frames.get_mut(&i) {
                    f.active = i == id;
                    f.dirty = true;
                    // The title bar changes its colour with a short transition.
                    f.sample_at = [30, 130, 300].map(|t| now + Duration::from_millis(t)).into();
                    if (f.look.is_none() || f.unsure) && f.tries >= RETRY.len() && i == id {
                        f.tries = RETRY.len() - 1;
                        f.ask_at = Some(now);
                    }
                }
            }
            self.front = id;
        }

        fn scan(&mut self) {
            if self.rest || self.cfg.off() {
                return;
            }
            let mut all: Vec<HWND> = vec![];
            let _ = unsafe { EnumWindows(Some(collect), LPARAM(&mut all as *mut _ as _)) };
            let me = unsafe { GetCurrentProcessId() };
            let games = &mut self.games;
            all.retain(|h| {
                let mut pid = 0;
                unsafe { GetWindowThreadProcessId(*h, Some(&mut pid)) };
                pid != me && probe::concerned(*h) && !*games.entry(h.0 as isize).or_insert_with(|| probe::game(*h) || probe::ours(*h))
            });
            games.retain(|h, _| unsafe { IsWindow(Some(HWND(*h as _))) }.as_bool());
            let known = &mut self.known;
            self.frames.retain(|h, f| {
                let stays = all.iter().any(|a| a.0 as isize == *h);
                if !stays {
                    known.extend(f.look.zip(f.colour).map(|k| (*h, k)));
                }
                stays
            });
            known.retain(|h, _| unsafe { IsWindow(Some(HWND(*h as _))) }.as_bool());
            self.kept.add(&all, self.cfg.round);
            self.met.retain(|h| unsafe { IsWindow(Some(HWND(*h as _))) }.as_bool());
            let settling = std::mem::take(&mut self.settling);
            for h in all {
                let id = h.0 as isize;
                let new = self.met.insert(id) && !settling;
                let (front, known) = (self.front, &mut self.known);
                self.frames.entry(id).or_insert_with(|| {
                    let mut f = Frame { active: id == front, born: new.then(Instant::now), ..Frame::new(h) };
                    if let Some((l, c)) = known.remove(&id) {
                        // Back from the dock: its buttons are there with it, not a moment later.
                        (f.look, f.colour, f.show_at, f.back) = (Some(l), Some(c), None, true);
                        f.zoomed = unsafe { IsZoomed(h) }.as_bool();
                        f.square = f.zoomed || probe::arranged(h);
                        f.ask_at = Some(Instant::now() + Duration::from_millis(250));
                        f.sample_at = vec![Instant::now() + Duration::from_millis(120)];
                    }
                    f
                });
            }
            // One may have come out from behind another.
            let soon = Instant::now() + Duration::from_millis(30);
            for f in self.frames.values_mut().filter(|f| f.look.is_some() && f.colour.is_none()) {
                f.sample_at = vec![soon];
            }
            self.hook_moves();
        }

        /// Brings a frame in line with where its window is.
        fn follow(&mut self, id: isize) {
            let Some(f) = self.frames.get_mut(&id) else { return };
            if self.grow.as_ref().is_some_and(|g| g.target == f.h) {
                return;
            }
            let (r, s) = (probe::frame(f.h), probe::scale(f.h));
            let zoomed = unsafe { IsZoomed(f.h) }.as_bool();
            let square = zoomed || probe::arranged(f.h);
            if (r, s, zoomed, square) == (f.rect, f.s, f.zoomed, f.square) {
                return;
            }
            let was = f.rect;
            f.moved = Instant::now();
            let same = (w(r), ht(r)) == (w(was), ht(was));
            let other = zoomed != f.zoomed || s != f.s;
            if !same {
                f.check_at = Some(f.moved + Duration::from_millis(300));
            }
            (f.rect, f.s, f.zoomed, f.square) = (r, s, zoomed, square);
            if other {
                // The buttons may have another size now.
                (f.tries, f.ask_at) = (0, Some(Instant::now() + Duration::from_millis(200)));
            }
            if other && f.look.is_some() && f.show_at.is_none() {
                // At once at the new place: while ours are gone, the old buttons would be seen.
                (f.dirty, f.desk_dirty) = (true, true);
                (f.hover, f.inside) = (None, false);
            } else if (other || !same && self.dragged != Some(id)) && !(keep::is_still(f.h) && f.show_at.is_none()) {
                f.settle();
            } else if same && !f.dirty && !square {
                let (dx, dy) = (r.left - was.left, r.top - was.top);
                f.each(|l| l.place(l.rect.left + dx, l.rect.top + dy));
                if let Some(g) = &mut f.glass {
                    g.shift(dx, dy);
                }
            } else {
                f.dirty = true;
                f.desk_dirty = true;
            }
        }

        fn window_event(&mut self, e: u32, id: isize) {
            match e {
                EVENT_OBJECT_LOCATIONCHANGE => return self.follow(id),
                EVENT_OBJECT_NAMECHANGE => {
                    if let Some(f) = self.frames.get_mut(&id) {
                        let t = probe::title(f.h);
                        if t != f.title {
                            (f.title, f.dirty) = (t, true);
                            f.check_at = Some(Instant::now() + Duration::from_millis(400));
                        }
                    }
                    return;
                }
                EVENT_SYSTEM_FOREGROUND => self.front(),
                EVENT_SYSTEM_MOVESIZESTART => self.dragged = Some(id),
                EVENT_SYSTEM_MOVESIZEEND => {
                    self.dragged = None;
                    self.follow(id);
                }
                EVENT_SYSTEM_MINIMIZESTART | EVENT_OBJECT_HIDE | EVENT_OBJECT_DESTROY | EVENT_OBJECT_CLOAKED => {
                    let Some(f) = self.frames.remove(&id) else { return };
                    self.known.extend(f.look.zip(f.colour).map(|k| (id, k)));
                }
                EVENT_OBJECT_REORDER if id == unsafe { GetDesktopWindow() }.0 as isize => {}
                // Only whole windows, not the parts inside them.
                _ if unsafe { GetAncestor(HWND(id as _), GA_ROOT) }.0 as isize != id => return,
                _ => {}
            }
            self.scan_at.get_or_insert(Instant::now() + Duration::from_millis(5));
        }

        fn mouse(&mut self, layer: isize, m: u32, x: i32, y: i32) {
            let on_icons = |f: &Frame| f.moved_icons.as_ref().is_some_and(|m| m.top.hwnd.0 as isize == layer);
            let Some(f) = self.frames.values_mut().find(|f| on_icons(f) || [&f.lights, &f.guard, &f.cover].into_iter().flatten().any(|l| l.hwnd.0 as isize == layer)) else { return };
            let Some(l) = f.look else { return };
            if let Some((a, _)) = l.icons.filter(|_| on_icons(f)) {
                // The place in the window that is seen here.
                let at = POINT { x: f.rect.left + a - (shift::PAD * f.s) as i32 + x, y: f.rect.top + 1 + y };
                let wx = at.x - f.rect.left;
                let reach = (8.0 * f.s) as i32;
                let i = f.icons.iter().position(|i| i.0 - reach <= wx && wx <= i.1 + reach);
                let drags = m == WM_LBUTTONDOWN && probe::hit(f.h, at.x, at.y).ok() == Some(HTCAPTION);
                let old = f.pointed;
                f.pointed = if m == WM_MOUSELEAVE { None } else { i };
                f.dirty |= old != f.pointed;
                if m == WM_LBUTTONUP && f.pressed {
                    shift::click(f.h, at);
                    f.check_at = Some(Instant::now() + Duration::from_millis(500));
                }
                f.pressed = m == WM_LBUTTONDOWN && !drags || m == WM_MOUSEMOVE && f.pressed;
                if m == WM_MOUSEMOVE {
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: HWND(layer as _), dwHoverTime: 0 };
                    let _ = unsafe { TrackMouseEvent(&mut t) };
                }
                if !drags {
                    return;
                }
            }
            let on_guard = f.lights.as_ref().is_none_or(|g| g.hwnd.0 as isize != layer);
            let r = f.row(&self.cfg, &l);
            let over = if on_guard || y < 0 || y >= ht(r.rect) || x < 0 || x >= w(r.rect) { None } else { r.at(x, f.s).filter(|b| l.has[*b]) };
            let old = (f.hover, f.down, f.inside);
            match m {
                WM_MOUSEMOVE => {
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: HWND(layer as _), dwHoverTime: 0 };
                    let _ = unsafe { TrackMouseEvent(&mut t) };
                    (f.hover, f.inside) = (over, over.is_some());
                }
                WM_MOUSELEAVE => (f.hover, f.inside, f.down) = (None, false, None),
                WM_LBUTTONDOWN if over.is_some() => (f.hover, f.inside, f.down) = (over, true, over),
                WM_LBUTTONDOWN => {
                    // Beside the buttons the title bar is for dragging, or for a double click.
                    let now = Instant::now();
                    let twice = Duration::from_millis(unsafe { GetDoubleClickTime() } as u64);
                    if l.has[MAX] && self.clicked.replace((now, f.h.0 as isize)).is_some_and(|c| c.1 == f.h.0 as isize && now - c.0 < twice) {
                        self.clicked = None;
                        let h = f.h;
                        return self.press(h, MAX);
                    }
                    let mut p = POINT::default();
                    unsafe {
                        let _ = GetCursorPos(&mut p);
                        let _ = SetForegroundWindow(f.h);
                        let at = LPARAM(((p.y as u16 as u32) << 16 | p.x as u16 as u32) as isize);
                        let _ = PostMessageW(Some(f.h), WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), at);
                    }
                }
                WM_LBUTTONUP => {
                    if let Some(b) = f.down.take().filter(|b| over == Some(*b)) {
                        let h = f.h;
                        f.dirty = true;
                        return self.press(h, b);
                    }
                }
                _ => {}
            }
            f.dirty |= old != (f.hover, f.down, f.inside);
        }

        fn press(&mut self, h: HWND, b: usize) {
            unsafe {
                if !IsWindowEnabled(h).as_bool() {
                    // A dialog of the program waits for an answer first.
                    let _ = SetForegroundWindow(GetLastActivePopup(h));
                    return;
                }
                if b == CLOSE {
                    let (m, w) = if probe::style(h) & WS_SYSMENU.0 == 0 { (WM_CLOSE, 0) } else { (WM_SYSCOMMAND, SC_CLOSE as usize) };
                    if let Err(e) = PostMessageW(Some(h), m, WPARAM(w), LPARAM(0)) {
                        log(&format!("button: {e}"));
                    }
                    return;
                }
                if b == MAX {
                    let _ = SetForegroundWindow(h);
                }
                if self.cfg.grow && self.grow.is_none() {
                    // For the rest of its movement the front window is a picture.
                    let low = self.frames.get(&(h.0 as isize)).map_or(0, |f| f.above_as(&self.cfg, !f.zoomed));
                    let (wall, s) = (&mut self.wall, probe::scale(h));
                    let radius = match (IsZoomed(h).as_bool(), self.cfg.round) {
                        (true, _) => if probe::rounds() { 8.0 } else { 0.0 },
                        (_, on) => if on { 12.0 } else { 0.0 },
                    } * s;
                    let mut paint = |r: RECT| {
                        let t = wall.tint(probe::monitor(h).rcMonitor);
                        let size = (r.right - r.left, r.bottom - r.top);
                        let sheet = paint::Sheet::new(size, s, |x, y| t.at(r.left as f32 + x, r.top as f32 + y));
                        paint::glass(&sheet, size, radius, s, &[])
                    };
                    let glazed = self.frames.get(&(h.0 as isize)).is_some_and(|f| f.glass.is_some());
                    match if b == MAX { Grow::size(h, low, if glazed { Some(&mut paint) } else { None }) } else { Grow::away(h) } {
                        Ok(g) => {
                            if let Some(f) = self.frames.get_mut(&(h.0 as isize)) {
                                f.hide();
                                (f.show_at, f.fade, f.hover, f.inside) = (None, None, None, false);
                            }
                            self.grow = Some(g);
                            return;
                        }
                        Err(e) if e.code() == E_NOTIMPL => {}
                        Err(e) => log(&format!("no animation: {e}")),
                    }
                }
                command(h, match b {
                    MIN => SW_MINIMIZE,
                    _ if IsZoomed(h).as_bool() => SW_RESTORE,
                    _ => SW_MAXIMIZE,
                });
            }
        }

        /// One frame of our movement, with the buttons on top of the pictures.
        fn grow_step(&mut self, now: Instant) {
            let Some(g) = &mut self.grow else { return };
            let id = g.target.0 as isize;
            let at = g.step();
            let f = self.frames.get_mut(&id);
            if let Some(r) = at {
                let mut all = g.layers();
                if let Some(f) = f.filter(|_| g.carries()) {
                    (f.rect, f.zoomed, f.square) = (r, g.grows(), false);
                    let _ = f.draw_buttons(&self.cfg);
                    let n = f.above(&self.cfg);
                    let fits = n == 0 || r.top - n >= probe::monitor(f.h).rcWork.top - 1;
                    let guard = f.guard.as_ref().map(|g| g.hwnd);
                    [&mut f.cover, &mut f.guard, &mut f.lights].into_iter().flatten().for_each(|l| {
                        l.show(fits || Some(l.hwnd) == guard);
                        all.extend(l.shown.then_some(l.hwnd));
                    });
                    if let Some(m) = &mut f.moved_icons {
                        m.top.show(true);
                        m.sync();
                        all.extend(m.layers());
                    }
                }
                all.extend(g.over());
                layer::stack(g.target, &all);
                return;
            }
            if let Some(f) = f {
                // It is where it belongs, so everything can appear at once.
                (f.rect, f.s, f.zoomed) = (probe::frame(f.h), probe::scale(f.h), unsafe { IsZoomed(f.h) }.as_bool());
                f.square = f.zoomed || probe::arranged(f.h);
                (f.dirty, f.desk_dirty, f.show_at) = (true, true, None);
                (f.tries, f.ask_at) = (0, Some(now + Duration::from_millis(200)));
                f.glass.iter_mut().filter(|_| self.cfg.glass).for_each(|g| g.at_once());
            }
            // The pictures go only after the real buttons are up.
            let old = self.grow.take();
            self.draw_all(now, false);
            drop(old);
        }

        fn update(&mut self, now: Instant) {
            let slow = now - self.tick >= Duration::from_secs(1);
            if slow {
                self.tick = now;
                self.front();
            }
            if self.scan_at.is_some_and(|t| t <= now) {
                self.scan_at = None;
                self.scan();
            }
            if self.rest {
                self.wheel.iter_mut().for_each(|w| w.listen(false));
                return;
            }
            self.grow_step(now);
            if slow {
                // Some programs move without telling.
                for id in self.frames.keys().copied().collect::<Vec<_>>() {
                    self.follow(id);
                }
            }
            self.draw_all(now, slow);
        }

        /// Programs of Windows, new windows and folder trees.
        fn extras(&mut self, now: Instant, slow: bool) {
            self.later.retain(|(t, h)| {
                let wait = *t > now;
                if !wait {
                    keep::transitions(HWND(*h as _), true);
                }
                wait
            });
            let growing = self.grow.as_ref().map(|g| g.target);
            for f in self.frames.values_mut() {
                if let Some(t) = f.born {
                    if now - t > Duration::from_millis(700) || !self.cfg.open {
                        f.born = None;
                    } else if unsafe { IsZoomed(f.h) }.as_bool() && probe::style(f.h) & WS_THICKFRAME.0 != 0 {
                        f.born = None;
                        self.later.push((now + Duration::from_millis(400), f.h.0 as isize));
                        if let Err(e) = open::shrink(f.h) {
                            log(&format!("stays maximized: {e}"));
                        }
                    }
                }
                // The content of such a window joins its frame a moment after it has appeared.
                if !f.system && (slow || f.dirty) && probe::class(f.h) == "ApplicationFrameWindow" {
                    f.system = glass::wanted(f.h);
                }
                if !f.system {
                    continue;
                }
                if self.cfg.tree && (slow || f.dirty) && probe::class(f.h) == "CabinetWClass" {
                    let t = tree::find(f.h);
                    if !t.is_empty() {
                        self.kept.trees(&t);
                        log(&format!("folder tree scrolls sideways: {}", tree::find(f.h).is_empty()));
                    }
                }
                let on = self.cfg.glass && f.show_at.is_none() && growing != Some(f.h);
                if f.glass.is_none() && on && !f.refused {
                    let made = Glass::new();
                    f.refused = made.is_err();
                    log(&format!("glass for {} {}: {:?}", probe::class(f.h), probe::program(f.h), made.as_ref().err()));
                    f.glass = made.ok();
                    if f.glass.is_some() {
                        self.kept.still(f.h);
                    }
                    f.glass.iter_mut().filter(|_| f.back).for_each(|g| g.at_once());
                }
                if let Some(g) = &mut f.glass {
                    g.turn(on);
                }
            }
            let tree = self.cfg.tree && !self.rest && self.frames.get(&self.front).is_some_and(|f| f.system && probe::class(f.h) == "CabinetWClass");
            if tree && self.wheel.is_none() {
                self.wheel = tree::Wheel::new().map_err(|e| log(&format!("wheel: {e}"))).ok();
            }
            if let Some(w) = &mut self.wheel {
                w.listen(tree);
            }
        }

        fn draw_all(&mut self, now: Instant, slow: bool) {
            self.extras(now, slow);
            let growing = self.grow.as_ref().map(|g| g.target);
            for f in self.frames.values_mut().filter(|f| Some(f.h) != growing) {
                // Buttons that are only drawn may appear at any time, such as after signing in.
                let again = slow && f.look.is_none() && f.ask_at.is_none() && self.cfg.buttons != Buttons::Off && probe::in_sight(f.h, f.s);
                let again = again || slow && f.active && f.unsure && f.ask_at.is_none();
                if again || f.ask_at.is_some_and(|t| t <= now) {
                    f.ask(&self.cfg, now);
                }
                if f.show_at.is_some_and(|t| t > now) {
                    continue;
                }
                let shows = f.show_at.take().is_some();
                if shows {
                    f.fade = Some(now);
                    f.dirty = true;
                }
                if shows || f.sample_at.iter().any(|t| *t <= now) || slow && (f.active || f.colour.is_none()) {
                    f.sample_at.retain(|t| *t > now);
                    f.sample();
                    f.desk_dirty |= slow || shows;
                }
                if self.dragged != Some(f.h.0 as isize) {
                    f.check(&self.cfg, now, slow);
                    f.lower(&self.cfg, &mut self.kept, now);
                }
                if std::mem::take(&mut f.dirty) {
                    if let Err(e) = f.draw_buttons(&self.cfg) {
                        log(&format!("buttons: {e}"));
                    }
                }
                if !(f.square && self.cfg.round) {
                    f.corners.clear();
                } else if std::mem::take(&mut f.desk_dirty) {
                    if let Err(e) = f.draw_corners(&mut self.wall, &self.cfg) {
                        log(&format!("corners: {e}"));
                    }
                }
                if f.fade.is_some() {
                    let a = f.alpha();
                    if a == 255 {
                        f.fade = None;
                    }
                    // Transparent, unless the old buttons are painted over.
                    let guard = f.guard.as_ref().filter(|_| f.cover.is_some() && !f.strip).map(|g| g.hwnd);
                    f.each(|l| if Some(l.hwnd) != guard { l.fade(a) });
                }
                let to = Shape { rect: f.outer(&self.cfg), s: f.s, radius: if !f.square { if probe::rounds() { 8.0 } else { 0.0 } } else if self.cfg.round { 12.0 } else { 0.0 } * f.s, dots: f.dots(&self.cfg) };
                if let Some(g) = &mut f.glass {
                    let (wall, h) = (&mut self.wall, f.h);
                    g.follow(to, self.dragged == Some(h.0 as isize), || wall.tint(probe::monitor(h).rcMonitor));
                }
                let hidden = f.waits(&self.cfg).then(|| [&f.cover, &f.lights].map(|l| l.as_ref().map(|l| l.hwnd)));
                f.each(|l| l.show(!hidden.is_some_and(|h| h.contains(&Some(l.hwnd)))));
                layer::stack(f.h, &f.layers());
            }
        }

        /// Stands in for the events, which Wine does not deliver between programs.
        #[cfg(feature = "poll")]
        fn poll(&mut self) {
            self.front();
            for id in self.frames.keys().copied().collect::<Vec<_>>() {
                self.follow(id);
            }
            self.scan_at.get_or_insert(Instant::now() + Duration::from_millis(50));
        }

        #[cfg_attr(feature = "poll", allow(unused_variables))]
        fn wait(&self, now: Instant) -> Duration {
            #[cfg(feature = "poll")]
            return Duration::from_millis(10);
            #[cfg(not(feature = "poll"))]
            self.next(now)
        }
        #[cfg_attr(feature = "poll", allow(dead_code))]
        fn next(&self, now: Instant) -> Duration {
            if self.grow.is_some() {
                return Duration::ZERO;
            }
            let mut w = Duration::from_secs(1);
            if self.cfg.off() {
                return w * 60;
            }
            let mut due = |t: Option<Instant>| {
                if let Some(t) = t {
                    w = w.min(t.saturating_duration_since(now));
                }
            };
            due(self.scan_at);
            self.later.iter().for_each(|l| due(Some(l.0)));
            if !self.rest {
                for f in self.frames.values() {
                    due(f.show_at);
                    due(Some(f.moved + CALM + Duration::from_millis(5)).filter(|t| *t > now));
                    due(f.glass.as_ref().is_some_and(|g| g.fading()).then(|| now + Duration::from_millis(8)));
                    due(f.born.map(|_| now + Duration::from_millis(60)));
                    due(f.ask_at);
                    due(f.check_at);
                    f.sample_at.iter().for_each(|t| due(Some(*t)));
                    due((f.dirty && f.show_at.is_none() || f.fade.is_some()).then(|| now + Duration::from_millis(8)));
                }
            }
            w
        }

        fn apply(&mut self, cfg: Config) {
            self.grow = None;
            self.frames.clear();
            if self.cfg != cfg {
                self.kept.undo();
            }
            self.cfg = cfg;
            self.settling = true;
            self.known.clear();
            if let Some(w) = &mut self.wheel {
                w.listen(false);
            }
            if cfg.off() {
                self.unhook();
                self.kept.undo();
            } else {
                self.front();
                self.hook();
                self.scan_at = Some(Instant::now());
            }
        }
    }

    fn message_window() -> Result<HWND> {
        unsafe {
            // A copy that is already running gives way.
            for _ in 0..60 {
                let Ok(h) = FindWindowW(INPUT, None) else { break };
                let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                std::thread::sleep(Duration::from_millis(50));
            }
            let i: HINSTANCE = GetModuleHandleW(None)?.into();
            let arrow = LoadCursorW(None, IDC_ARROW)?;
            for (name, p) in [(INPUT, input_proc as extern "system" fn(_, _, _, _) -> _), (layer::CLASS, proc), (grow::CLASS, proc)] {
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(std::mem::transmute::<extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT, unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>(p)), hInstance: i, hCursor: arrow, lpszClassName: name, ..Default::default() });
            }
            CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, INPUT, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(i), None)
        }
    }

    fn run(prefix: &[&str]) -> Result<()> {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let input = message_window()?;
            // Left behind by a crash that took the guard with it.
            keep::restore();
            keep::start_guard(prefix);
            let mut a = App { cfg: Config::default(), frames: HashMap::new(), games: HashMap::new(), known: HashMap::new(), hooks: vec![], moves: HashMap::new(), wall: Wall::default(), kept: Default::default(), met: HashSet::new(), settling: true, later: vec![], scan_at: None, dragged: None, clicked: None, front: 0, rest: false, grow: None, wheel: None, tick: Instant::now() };
            a.apply(Config::load());
            'run: loop {
                let ms = a.wait(Instant::now()).as_millis() as u32;
                if a.grow.is_some() {
                    // One frame of the screen.
                    let _ = DwmFlush();
                } else {
                    MsgWaitForMultipleObjectsEx(None, ms + 1, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                }
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                for e in QUEUE.take() {
                    match e {
                        Event::Win(e, h) => a.window_event(e, h),
                        Event::Mouse(h, m, x, y) => a.mouse(h, m, x, y),
                        Event::Settings => {
                            let c = Config::load();
                            if c != a.cfg {
                                a.apply(c);
                            }
                        }
                        Event::Display | Event::Wallpaper => {
                            a.wall.forget();
                            for id in a.frames.keys().copied().collect::<Vec<_>>() {
                                a.follow(id);
                            }
                            // The new picture fades in.
                            let t = Instant::now() + Duration::from_millis(900);
                            a.frames.values_mut().for_each(|f| {
                                f.desk_dirty = true;
                                f.glass.iter_mut().for_each(|g| g.forget());
                                f.sample_at.push(t);
                            });
                        }
                        Event::Quit => break 'run,
                    }
                }
                #[cfg(feature = "poll")]
                a.poll();
                a.update(Instant::now());
            }
            a.grow = None;
            a.frames.clear();
            a.unhook();
            a.kept.undo();
            let _ = DestroyWindow(input);
            Ok(())
        }
    }

    /// `prefix` holds the arguments with which the program that contains this one gets here again.
    pub fn main(prefix: &[&str], args: &[String]) {
        match args.iter().map(|a| a.as_str()).collect::<Vec<_>>()[..] {
            ["--guard", pid] => return keep::guard(pid.parse().unwrap_or(0)),
            ["--restore"] => return keep::restore(),
            _ => {}
        }
        // Started anew with every sign-in, so the log cannot grow without end.
        let _ = std::fs::remove_file(data_dir().join("frames.log"));
        std::panic::set_hook(Box::new(|p| log(&format!("crash: {p}"))));
        if let Err(e) = run(prefix) {
            log(&format!("stopped: {e}"));
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn buttons_in_the_corner() {
            let f = RECT { left: 100, top: 50, right: 1100, bottom: 800 };
            let l = Look { plain: true, left: 138, right: 0, height: 30, has: [true; 3], drawn: false, room: None, tabs: false, fill: None, clear: None, icons: None };
            let r = row(f, 1.0, &l, true);
            assert_eq!((r.at(0, 1.0), r.at(39, 1.0), r.at(59, 1.0), r.at(73, 1.0)), (Some(CLOSE), Some(MIN), Some(MAX), None));
            let r = row(f, 1.0, &l, false);
            assert_eq!((r.rect.left, r.rect.right), (962, 1100));
            assert_eq!((r.at(137, 1.0), r.at(99, 1.0), r.at(79, 1.0), r.at(10, 1.0)), (Some(CLOSE), Some(MAX), Some(MIN), None));
        }
    }
}
