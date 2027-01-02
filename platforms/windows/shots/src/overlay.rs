//! Choosing what to take. The screen is frozen first and only then covered, so menus and whatever
//! else would go away stay in the picture.
use crate::{
    controls::Feels,
    draw::{self, Spring},
    paint::{Lens, Mask, Picture, Scene},
    pick::{Area, At, Done, Mode, Pick},
    pointer, screen,
    surface::Surface,
    tools::{self, Hit, Look, Plan, RED},
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

/// Over each monitor. `WM_CLOSE` to one of this class ends the choosing. The other parts know the
/// name too, so that they do not take it for a game, see `island/src/snap.rs`.
pub const CLASS: PCWSTR = w!("UltraShot");
const BAR: PCWSTR = w!("UltraShotTools");
const ESC: i32 = 1;

// The window procedure only queues; the main loop owns all state, so nested messages never re-enter it.
thread_local! {
    static EVENTS: RefCell<VecDeque<(isize, u32, WPARAM, LPARAM)>> = const { RefCell::new(VecDeque::new()) };
}
extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let push = || EVENTS.with_borrow_mut(|q| q.push_back((h.0 as isize, m, w, l)));
    match m {
        WM_KEYDOWN | WM_KEYUP | WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP | WM_HOTKEY | WM_DISPLAYCHANGE | WM_CLOSE | WM_CAPTURECHANGED => {
            push();
            LRESULT(0)
        }
        WM_PAINT => {
            unsafe {
                let _ = ValidateRect(Some(h), None);
            }
            push();
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEACTIVATE if class(h) == "UltraShotTools" => LRESULT(MA_NOACTIVATE as _),
        WM_SETCURSOR if l.0 as u16 as u32 == HTCLIENT => pointer::answer(),
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}
/// Where the button was pressed or let go. While the screen is being frozen or the computer is busy the message
/// waits, and the pointer is already somewhere else.
fn place(h: isize, l: LPARAM) -> At {
    let mut p = POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 };
    let _ = unsafe { ClientToScreen(HWND(h as _), &mut p) };
    (p.x, p.y)
}
fn class(h: HWND) -> String {
    let mut b = [0u16; 32];
    let n = unsafe { GetClassNameW(h, &mut b) }.max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}

/// A window over one monitor.
struct Pane {
    h: HWND,
    area: Area,
    s: f32,
    sheet: screen::Sheet,
    /// What was drawn there besides the darkened picture.
    busy: Area,
    whole: bool,
}

/// What the user chose.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Choice {
    pub what: Done,
    /// A video with these sounds, or a picture.
    pub film: Option<Sounds>,
}
/// What is heard in a video.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sounds {
    pub system: bool,
    pub mic: bool,
}

struct Overlay<'a> {
    src: &'a Picture,
    pick: Pick,
    rounds: Vec<f32>,
    panes: Vec<Pane>,
    bar: HWND,
    surf: Surface,
    plan: Plan,
    feels: Feels<Hit>,
    hot: Option<Hit>,
    pressed: Option<Hit>,
    /// The pointer is over the bar.
    on_bar: bool,
    accent: [f32; 3],
    /// A video is chosen, how far the bar has changed for it, and what is heard.
    film: bool,
    turned: Spring,
    sounds: Sounds,
    /// Dips between the upper edge of the screen and the bar.
    top: f32,
    dim: Spring,
    show: Spring,
    mark: Spring,
    hole: [Spring; 4],
    round: Spring,
    lit: Spring,
    side: [Spring; 2],
    label: Option<(String, u32, Mask)>,
    still: bool,
    dirty: bool,
    over: Option<Option<Choice>>,
}

/// White letters on black, whose brightness is how much they cover.
pub fn mask(s: &str, high: i32) -> Result<Mask> {
    unsafe {
        let u: Vec<u16> = s.encode_utf16().collect();
        let mut sheet = screen::Sheet::new(high * (u.len() as i32 + 2), high * 2)?;
        let font = CreateFontW(-high, 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe UI"));
        let old = SelectObject(sheet.dc, font.into());
        SetBkMode(sheet.dc, TRANSPARENT);
        SetTextColor(sheet.dc, COLORREF(0xffffff));
        let mut z = SIZE::default();
        let _ = GetTextExtentPoint32W(sheet.dc, &u, &mut z);
        let _ = TextOutW(sheet.dc, 0, 0, &u);
        SelectObject(sheet.dc, old);
        let _ = DeleteObject(font.into());
        let (w, h, full) = (z.cx.min(sheet.w), z.cy.min(sheet.h), sheet.w);
        let px = sheet.px();
        let a = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| px[((y * full + x) * 4 + 1) as usize]).collect();
        Ok(Mask { w, h, a })
    }
}
/// `1 280 × 720`
pub fn size_text(a: Area) -> String {
    let n = |v: i32| if v >= 1000 { format!("{} {:03}", v / 1000, v % 1000) } else { v.to_string() };
    format!("{} × {}", n(a.w()), n(a.h()))
}

impl Overlay<'_> {
    fn pane(&self) -> usize {
        self.pick.screen().min(self.panes.len() - 1)
    }
    /// The bar under the island of the monitor with the pointer, on the frozen picture.
    fn place_bar(&mut self) -> Result<()> {
        let p = &self.panes[self.pane()];
        let (w, h) = self.plan.size();
        let (w, h) = ((w * p.s) as i32, (h * p.s) as i32);
        let x = p.area.0[0] + (p.area.w() - w) / 2;
        let y = p.area.0[1] + ((self.top - tools::MARGIN) * p.s) as i32;
        let a = Area([x, y, x + w, y + h]);
        self.surf.place(screen::rect(a), p.s)?;
        *self.surf.slot.lock().unwrap() = Some(piece(self.src, a));
        self.surf.take_background(self.plan.rect(self.film as u8 as f32));
        self.surf.light.x = self.surf.light.to;
        Ok(())
    }
    fn aim(&mut self) {
        self.mark.aim(Mode::ALL.iter().position(|m| *m == self.pick.mode).unwrap() as f32, 3.0);
        self.turned.aim(self.film as u8 as f32, 3.0);
        let mode = self.pick.mode;
        let aimed = if self.on_bar && !self.dragging() { None } else { self.pick.aimed() };
        if let Some(a) = aimed {
            let to = a.0.map(|v| v as f32);
            let round = if mode == Mode::Window { self.pick.window().map_or(0.0, |n| self.rounds[n]) } else { 0.0 };
            // Drawn by hand it follows the hand; from window to window it glides.
            let jump = mode.drawn() || self.lit.x < 0.05;
            for (h, to) in self.hole.iter_mut().zip(to).chain([(&mut self.round, round)]) {
                if jump { *h = Spring::at(to) } else { h.to = to }
            }
        }
        self.lit.to = aimed.is_some() as u8 as f32;
        if mode.drawn() {
            self.lit.x = self.lit.to;
        }
        // Out of the way of the hand.
        self.show.to = (!self.dragging() && self.over.is_none()) as u8 as f32;
        let p = &self.panes[self.pane()];
        let to = Scene::side(p.area, p.s, self.pick.at);
        (self.side[0].to, self.side[1].to) = to;
        self.dirty = true;
        pointer::shape(match self.hot {
            Some(_) => IDC_HAND,
            None if self.on_bar && !self.dragging() => IDC_ARROW,
            None if mode.drawn() => IDC_CROSS,
            None => IDC_HAND,
        });
    }
    fn dragging(&self) -> bool {
        self.pick.from.is_some() && self.pick.mode.drawn()
    }
    fn turn(&mut self, m: Mode) {
        self.pick.from = None;
        self.pick.mode = m;
        self.aim();
    }
    fn film(&mut self, on: bool) {
        self.film = on;
        // A video has no text to read.
        let m = if on && self.pick.mode == Mode::Text { Mode::Area } else { self.pick.mode };
        self.turn(m);
    }
    fn end(&mut self, d: Option<Done>) {
        if self.over.is_none() {
            self.over = Some(d.map(|what| Choice { what, film: self.film.then_some(self.sounds) }));
            // What was taken stays in light while the rest comes back.
            self.dim.to = 0.0;
            self.show.to = 0.0;
            self.dirty = true;
        }
    }
    fn event(&mut self, h: isize, m: u32, w: WPARAM, l: LPARAM) -> Result<()> {
        if self.over.is_some() {
            return Ok(());
        }
        let bar = h == self.bar.0 as isize;
        let at = |s: &Surface| (l.0 as i16 as f32 / s.s, (l.0 >> 16) as i16 as f32 / s.s);
        match m {
            WM_MOUSEMOVE => {
                let before = self.pane();
                self.pick.go(screen::pointer());
                self.on_bar = bar && !self.dragging();
                self.hot = if self.on_bar { self.plan.at(at(&self.surf), self.film) } else { None };
                if self.pane() != before && !self.dragging() {
                    self.place_bar()?;
                }
                self.aim();
            }
            WM_LBUTTONDOWN if bar => {
                self.pressed = self.plan.at(at(&self.surf), self.film);
                self.pressed.into_iter().for_each(|h| self.feels.down(h));
                unsafe { SetCapture(self.bar) };
                self.dirty = true;
            }
            WM_LBUTTONUP if self.pressed.is_some() || bar => {
                let _ = unsafe { ReleaseCapture() };
                self.feels.up();
                let hit = self.plan.at(at(&self.surf), self.film);
                match self.pressed.take().filter(|h| hit == Some(*h)) {
                    Some(Hit::Film(on)) => self.film(on),
                    Some(Hit::Mode(m)) => self.turn(m),
                    Some(Hit::Sound) => self.sounds.system = !self.sounds.system,
                    Some(Hit::Mic) => self.sounds.mic = !self.sounds.mic,
                    Some(Hit::Close) => self.end(None),
                    None => {}
                }
                self.dirty = true;
            }
            WM_LBUTTONDOWN => {
                self.pick.go(place(h, l));
                self.pick.down();
                unsafe { SetCapture(HWND(h as _)) };
                self.aim();
            }
            WM_LBUTTONUP => {
                let _ = unsafe { ReleaseCapture() };
                self.pick.go(place(h, l));
                let d = self.pick.up();
                if d.is_some() { self.end(d) } else { self.aim() }
            }
            // The right button takes back one step.
            WM_RBUTTONUP if self.pick.from.is_some() => {
                self.pick.from = None;
                let _ = unsafe { ReleaseCapture() };
                self.aim();
            }
            WM_RBUTTONUP | WM_CLOSE | WM_DISPLAYCHANGE => self.end(None),
            WM_HOTKEY if w.0 as i32 == ESC => self.end(None),
            WM_KEYDOWN => self.key(VIRTUAL_KEY(w.0 as u16), l.0 >> 30 & 1 != 0),
            WM_KEYUP if w.0 as u16 == VK_SPACE.0 && self.pick.from.is_some() => self.pick.space(false),
            WM_PAINT => {
                for p in &mut self.panes {
                    p.whole |= p.h.0 as isize == h;
                }
                self.dirty = true;
            }
            _ => {}
        }
        Ok(())
    }
    fn key(&mut self, k: VIRTUAL_KEY, again: bool) {
        // The pointer by single pixels, or ten at once.
        let by = |x: i32, y: i32| unsafe {
            let n = if GetKeyState(VK_SHIFT.0 as i32) < 0 { 10 } else { 1 };
            let p = screen::pointer();
            let _ = SetCursorPos(p.0 + x * n, p.1 + y * n);
        };
        match k {
            VK_ESCAPE => self.end(None),
            VK_RETURN if !again => self.end(Some(self.pick.enter())),
            VK_SPACE if !again => {
                self.pick.space(true);
                self.aim();
            }
            VK_LEFT => by(-1, 0),
            VK_RIGHT => by(1, 0),
            VK_UP => by(0, -1),
            VK_DOWN => by(0, 1),
            VK_TAB => {
                let n = Mode::ALL.iter().position(|m| *m == self.pick.mode).unwrap();
                self.turn(Mode::ALL[(n + 1) % if self.film { 3 } else { 4 }]);
            }
            VK_V if !again => self.film(!self.film),
            VIRTUAL_KEY(n @ 0x31..=0x34) if n < 0x34 || !self.film => self.turn(Mode::ALL[n as usize - 0x31]),
            _ => {}
        }
    }

    fn step(&mut self, dt: f32) -> bool {
        let hot = self.hot;
        let mode = self.pick.mode;
        let (film, sounds) = (self.film, self.sounds);
        let on = Plan::all().map(|h| {
            let on = match h {
                Hit::Film(f) => f == film,
                Hit::Mode(m) => m == mode,
                Hit::Sound => sounds.system,
                Hit::Mic => sounds.mic,
                Hit::Close => false,
            };
            (h, on)
        });
        let mut busy = self.feels.step(dt, self.still, on, hot);
        if self.still {
            for s in [&mut self.dim, &mut self.show, &mut self.round, &mut self.lit, &mut self.mark, &mut self.turned].into_iter().chain(&mut self.hole).chain(&mut self.side) {
                busy |= s.x != s.to;
                *s = Spring::at(s.to);
            }
            return busy;
        }
        let fast = if self.over.is_some() { (1400.0, 75.0) } else { (420.0, 41.0) };
        busy |= self.dim.step(dt, fast.0, fast.1, 0.004);
        busy |= self.show.step(dt, if self.show.to > 0.0 { 420.0 } else { 1200.0 }, if self.show.to > 0.0 { 32.0 } else { 70.0 }, 0.004);
        busy |= self.mark.step(dt, 520.0, 36.0, 0.002);
        busy |= self.turned.step(dt, 360.0, 32.0, 0.002);
        for s in &mut self.hole {
            busy |= s.step(dt, 620.0, 48.0, 0.4);
        }
        busy |= self.round.step(dt, 620.0, 48.0, 0.1);
        busy |= self.lit.step(dt, 600.0, 48.0, 0.004);
        for s in &mut self.side {
            busy |= s.step(dt, 380.0, 36.0, 0.004);
        }
        busy
    }
    fn draw(&mut self) -> Result<()> {
        self.dirty = false;
        let drag = self.dragging();
        let lens = self.pick.mode.drawn() && !(self.on_bar && !drag) && self.over.is_none();
        let at = self.pane();
        let label = if drag { self.pick.drawn().map(size_text) } else { None };
        if let Some(t) = &label {
            let s = self.panes[at].s;
            if self.label.as_ref().is_none_or(|l| l.0 != *t || l.1 != s.to_bits()) {
                self.label = Some((t.clone(), s.to_bits(), mask(t, (12.5 * s).round() as i32)?));
            }
        }
        let hole = self.hole.map(|s| s.x);
        // The line around a video is red, as everything that records.
        let t = self.turned.x.clamp(0.0, 1.0);
        let accent = std::array::from_fn(|k| self.accent[k] + (RED[2 - k] - self.accent[k]) * t);
        for (n, p) in self.panes.iter_mut().enumerate() {
            let lens = (lens && n == at).then(|| Lens { at: self.pick.at, side: (self.side[0].x, self.side[1].x), label: self.label.as_ref().filter(|_| label.is_some()).map(|l| &l.2) });
            let scene = Scene { src: self.src, screen: p.area, s: p.s, dim: self.dim.x, hole, round: self.round.x, lit: self.lit.x, accent, lens };
            let busy = scene.busy();
            // The first pictures change everywhere.
            let part = if p.whole || self.dim.x != self.dim.to { p.area } else { busy.with(p.busy) };
            p.whole = false;
            p.busy = busy;
            if part.empty() {
                continue;
            }
            let (x, y) = (part.0[0] - p.area.0[0], part.0[1] - p.area.0[1]);
            scene.draw(p.sheet.px(), part);
            unsafe {
                let dc = GetDC(Some(p.h));
                let r = BitBlt(dc, x, y, part.w(), part.h(), Some(p.sheet.dc), x, y, SRCCOPY);
                ReleaseDC(Some(p.h), dc);
                r?;
            }
        }
        let show = self.show.x;
        let look = Look { film: self.turned.x, mark: self.mark.x, sound: self.sounds.system, mic: self.sounds.mic };
        self.surf.frame(self.plan.shape(show, look.film), 1.0, false, |i, light| self.plan.draw(i, light, show, &look, &self.feels))
    }
    fn raise(&self) {
        for h in self.panes.iter().map(|p| p.h).chain([self.bar]) {
            let _ = unsafe { SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        }
    }
    fn ours(&self, h: HWND) -> bool {
        h == self.bar || self.panes.iter().any(|p| p.h == h)
    }
}

/// Pixels of a part, black where there is no screen.
pub fn piece(src: &Picture, a: Area) -> Vec<u8> {
    let mut px = vec![0; (a.w() * a.h() * 4) as usize];
    let c = src.crop(a);
    for y in 0..c.h {
        let to = (((c.at.1 + y - a.0[1]) * a.w() + c.at.0 - a.0[0]) * 4) as usize;
        let n = (c.w * 4) as usize;
        px[to..to + n].copy_from_slice(&c.px[y as usize * n..][..n]);
    }
    px
}

/// Hides or shows a window without Windows drawing half of it.
fn cloak(h: HWND, on: bool) {
    let b = BOOL(on as i32);
    let _ = unsafe { DwmSetWindowAttribute(h, DWMWA_CLOAK, &b as *const _ as _, 4) };
}

/// How the choosing begins.
pub struct Start {
    pub mode: Mode,
    pub film: bool,
    pub sounds: Sounds,
    pub top: f32,
}
/// Lets the user choose. `None` when they changed their mind.
pub fn choose(src: &Picture, start: Start, screens: &[(Area, f32)], windows: &[screen::Window]) -> Result<Option<Choice>> {
    let Start { mode, film, sounds, top } = start;
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        for c in [CLASS, BAR] {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hi, hCursor: LoadCursorW(None, IDC_CROSS)?, lpszClassName: c, ..Default::default() });
        }
        let before = GetForegroundWindow();
        let at: At = screen::pointer();
        let mut panes = vec![];
        for (a, s) in screens {
            let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, CLASS, w!("Ultra Shot"), WS_POPUP, a.0[0], a.0[1], a.w(), a.h(), None, None, Some(hi), None)?;
            let no = BOOL(1);
            let _ = DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &no as *const _ as _, 4);
            panes.push(Pane { h, area: *a, s: *s, sheet: screen::Sheet::new(a.w(), a.h())?, busy: Area::default(), whole: true });
        }
        let bar = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP, BAR, w!("Ultra Shot Tools"), WS_POPUP, 0, 0, 10, 10, Some(panes[0].h), None, Some(hi), None)?;
        let zero = Spring::at(0.0);
        let mut anim = BOOL(1);
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anim as *mut _ as _), Default::default());
        let c = draw::active();
        let mut o = Overlay {
            src,
            pick: Pick::new(mode, at, screens.iter().map(|s| s.0).collect(), windows.iter().map(|w| w.area).collect()),
            rounds: windows.iter().map(|w| w.round).collect(),
            panes,
            bar,
            surf: Surface::new(bar),
            plan: Plan::default(),
            feels: Default::default(),
            hot: None,
            pressed: None,
            on_bar: false,
            accent: [c[2], c[1], c[0]],
            film,
            turned: Spring::at(film as u8 as f32),
            sounds,
            top,
            dim: zero,
            show: zero,
            mark: Spring::at(Mode::ALL.iter().position(|m| *m == mode).unwrap() as f32),
            hole: [zero; 4],
            round: zero,
            lit: zero,
            side: [Spring::at(1.0); 2],
            label: None,
            still: !anim.as_bool(),
            dirty: true,
            over: None,
        };
        // Covered before anything can change in the picture; the renderer of the bar takes longer.
        for p in &mut o.panes {
            cloak(p.h, true);
            let _ = ShowWindow(p.h, SW_SHOWNA);
            p.sheet.px().copy_from_slice(&piece(src, p.area));
            let dc = GetDC(Some(p.h));
            let _ = BitBlt(dc, 0, 0, p.area.w(), p.area.h(), Some(p.sheet.dc), 0, 0, SRCCOPY);
            ReleaseDC(Some(p.h), dc);
        }
        o.panes.iter().for_each(|p| cloak(p.h, false));
        let first = o.panes[o.pane()].h;
        if SetForegroundWindow(first).as_bool() {
            let _ = SetFocus(Some(first));
        }
        // Also when Windows left the keyboard to another program.
        let _ = RegisterHotKey(Some(o.panes[0].h), ESC, HOT_KEY_MODIFIERS(0), VK_ESCAPE.0 as u32);

        o.surf.place(RECT { left: at.0, top: at.1, right: at.0 + 100, bottom: at.1 + 100 }, o.panes[o.pane()].s)?;
        o.plan = Plan::new(|s| o.surf.ink.as_ref().map_or(0.0, |i| tools::measure(i, s)));
        o.place_bar()?;
        o.dim.to = 1.0;
        let side = Scene::side(o.panes[o.pane()].area, o.panes[o.pane()].s, at);
        o.side = [Spring::at(side.0), Spring::at(side.1)];
        o.aim();
        o.draw()?;
        let _ = ShowWindow(bar, SW_SHOWNA);

        let mut last = Instant::now();
        let mut looked = Instant::now();
        loop {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
            while let Some((h, m, w, l)) = EVENTS.with_borrow_mut(|q| {
                // Of many movements only the last one counts.
                while q.len() > 1 && q[0].1 == WM_MOUSEMOVE && q[1].1 == WM_MOUSEMOVE && q[0].0 == q[1].0 {
                    q.pop_front();
                }
                q.pop_front()
            }) {
                o.event(h, m, w, l)?;
            }
            if looked.elapsed() > Duration::from_millis(120) {
                looked = Instant::now();
                // Another window that keeps itself on top would take the clicks.
                let p = screen::pointer();
                if !o.ours(WindowFromPoint(POINT { x: p.0, y: p.1 })) {
                    o.raise();
                }
            }
            let dt = last.elapsed().as_secs_f32().min(0.033);
            last = Instant::now();
            let busy = o.step(dt);
            if busy || o.dirty {
                o.draw()?;
                // One picture for each refresh of the screen.
                let _ = DwmFlush();
            }
            if o.over.is_some() && (o.dim.x < 0.06 || o.still) {
                break;
            }
            if !busy && EVENTS.with_borrow(|q| q.is_empty()) {
                MsgWaitForMultipleObjectsEx(None, 120, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                last = Instant::now() - Duration::from_millis(8);
            }
        }
        let _ = UnregisterHotKey(Some(o.panes[0].h), ESC);
        if GetForegroundWindow() == first && !before.is_invalid() {
            let _ = SetForegroundWindow(before);
        }
        if let Some(i) = &mut o.surf.ink {
            i.g.release();
        }
        let _ = DestroyWindow(bar);
        o.panes.iter().for_each(|p| drop(DestroyWindow(p.h)));
        Ok(o.over.flatten())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_easy_to_read() {
        assert_eq!(size_text(Area([-10, 0, 1270, 720])), "1 280 × 720");
        assert_eq!(size_text(Area([0, 0, 3840, 1005])), "3 840 × 1 005");
    }
}
