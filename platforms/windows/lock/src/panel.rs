//! The window with the panel: opening, typing, asking Windows Hello, and the answer.
use crate::{
    capture, controls::Feels, draw::*, field::Field, hello::*, model, pointer, programs,
    store::{self, Pin, Store, Try},
    surface::{height, width, Surface},
    view::{self, Button, Stage, What, MARGIN, TALL, W},
};
use std::{
    sync::mpsc::*,
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

pub const WM_BACKGROUND: u32 = WM_APP + 1;
/// How long the first picture behind the glass is waited for.
const PATIENCE: Duration = Duration::from_millis(90);
/// Keys that opened the program, still held or repeated, must not answer.
const CARE: Duration = Duration::from_millis(350);

pub struct Event {
    pub h: HWND,
    pub m: u32,
    pub w: WPARAM,
    pub l: LPARAM,
}
/// What the panel is to achieve.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Goal {
    /// Somebody who may unlock is here.
    Confirm,
    /// The same, then a new PIN is kept.
    NewPin,
    /// Windows Hello works and it is the user.
    Hello,
}
enum Done {
    Tried(Try),
    Saved(bool),
}

pub struct Panel {
    pub hwnd: HWND,
    pub open: bool,
    /// The answer, once there is one.
    pub outcome: Option<bool>,
    sk: bool,
    glass: bool,
    calm: bool,
    surf: Surface,
    what: What,
    goal: Goal,
    stage: Stage,
    opened: Instant,
    waiting: Option<Instant>,
    show: Spring,
    tall: Spring,
    fresh: Spring,
    shake: Spring,
    feels: Feels<Button>,
    over: Option<Button>,
    held: Option<Button>,
    field: Field,
    typed: Instant,
    /// The caret as it was drawn last.
    blink: bool,
    first: String,
    question: Option<Question>,
    /// Windows Hello is asked once the panel is there.
    ask: bool,
    work: Option<Receiver<Done>>,
    source: String,
    icon: Option<programs::Pixels>,
    lost: u32,
}

impl Panel {
    pub fn new(hwnd: HWND) -> Panel {
        let zero = Spring::at(0.0);
        let mut field = Field::default();
        (field.secret, field.most) = (true, model::MOST);
        Panel { hwnd, open: false, outcome: None, sk: true, glass: true, calm: false, surf: Surface::new(hwnd), what: What::Change, goal: Goal::Confirm, stage: Stage::Forgot, opened: Instant::now(), waiting: None, show: zero, tall: zero, fresh: zero, shake: zero, feels: Default::default(), over: None, held: None, field, typed: Instant::now(), blink: true, first: String::new(), question: None, ask: false, work: None, source: String::new(), icon: None, lost: 0 }
    }
    /// Windows is asking, so another window in front is no surprise.
    pub fn asking(&self) -> bool {
        self.question.is_some() || self.ask
    }
    pub fn visible(&self) -> bool {
        self.open || self.show.x > 0.0
    }

    /// The stage that asks the user to unlock.
    fn gate(&self, s: &Store, hello: bool) -> Stage {
        if s.hello && hello || s.pin.is_none() {
            return Stage::Hello { busy: false, pin: s.pin.is_some(), failed: false, first: false };
        }
        let gone = s.minutes();
        Stage::Pin { wrong: false, busy: false, wait: s.wait(), hello: s.hello, gone }
    }
    /// Asks on the monitor of `near`. `source` is where the icon of the program comes from.
    pub fn begin(&mut self, what: What, goal: Goal, source: &str, near: HWND) -> Result<()> {
        let s = Store::load();
        (self.sk, self.glass) = crate::settings();
        if let Some(c) = crate::accent_color() {
            set_accent(c);
        }
        let mut anim = BOOL(1);
        let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anim as *mut _ as _), Default::default()) };
        self.calm = !anim.as_bool();
        (self.what, self.goal, self.outcome, self.question, self.work) = (what, goal, None, None, None);
        self.icon = if source.is_empty() { None } else { programs::icon(source, 96).ok() };
        self.source = format!("{source}:{}", self.icon.is_some());
        self.first.clear();
        let stage = match goal {
            Goal::Hello => Stage::Hello { busy: false, pin: false, failed: false, first: true },
            Goal::NewPin if !s.set_up() => Stage::New { short: false },
            _ => self.gate(&s, true),
        };
        self.turn(stage);
        self.appear(near)
    }
    fn turn(&mut self, s: Stage) {
        // The same stage with another word in it does not start anew.
        if std::mem::discriminant(&s) != std::mem::discriminant(&self.stage) || !self.open {
            self.fresh = Spring { x: 0.0, v: 0.0, to: 1.0 };
            (self.over, self.held) = (None, None);
            self.clear();
            self.ask = matches!(s, Stage::Hello { failed: false, .. });
        }
        self.stage = s;
        self.tall.to = s.height();
        self.surf.dirty = true;
    }
    fn clear(&mut self) {
        self.field.all();
        self.field.insert("");
        self.typed = Instant::now();
    }

    fn appear(&mut self, near: HWND) -> Result<()> {
        unsafe {
            if !self.open {
                let mon = MonitorFromWindow(near, MONITOR_DEFAULTTOPRIMARY);
                let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                let _ = GetMonitorInfoW(mon, &mut m);
                let (mut dx, mut dy) = (96, 96);
                let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
                let s = dx as f32 / 96.0;
                // Tall enough for every stage, so that the window itself never changes.
                let (w, h) = (((W + 2.0 * MARGIN) * s) as i32, ((TALL + 2.0 * MARGIN) * s) as i32);
                let (x, y) = (m.rcMonitor.left + (width(m.rcMonitor) - w) / 2, m.rcMonitor.top + (height(m.rcMonitor) - h) * 2 / 5);
                self.surf.place(RECT { left: x, top: y, right: x + w, bottom: y + h }, s)?;
                (self.open, self.waiting) = (true, Some(Instant::now()));
                self.show = Spring::at(0.0);
                self.shake = Spring::at(0.0);
                self.tall = Spring::at(self.stage.height());
                self.surf.plain();
                self.draw(false)?;
                let _ = ShowWindow(self.hwnd, SW_SHOW);
                self.watch_background();
            }
            self.opened = Instant::now();
            self.front();
        }
        Ok(())
    }
    /// Above everything and with the keyboard.
    pub fn front(&self) {
        unsafe {
            // The window of Windows Hello must not end up under the panel.
            let level = if self.question.is_some() { HWND_NOTOPMOST } else { HWND_TOPMOST };
            let _ = SetWindowPos(self.hwnd, Some(level), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | if self.question.is_some() { SWP_NOACTIVATE } else { Default::default() });
            if self.question.is_some() || GetForegroundWindow() == self.hwnd {
                return;
            }
            if !SetForegroundWindow(self.hwnd).as_bool() || GetForegroundWindow() != self.hwnd {
                // Windows lets the program in front that got the last input; this is a mouse that did not move.
                SendInput(&[INPUT { r#type: INPUT_MOUSE, ..Default::default() }], size_of::<INPUT>() as i32);
                let _ = SetForegroundWindow(self.hwnd);
            }
            let _ = SetFocus(Some(self.hwnd));
        }
    }
    fn watch_background(&mut self) {
        let seen = self.glass && (unsafe { SetWindowDisplayAffinity(self.hwnd, capture::affinity(true)) }.is_ok() || !capture::hides());
        if seen {
            capture::start(self.hwnd, WM_BACKGROUND, vec![(self.surf.area, self.surf.slot.clone())]);
            capture::set_active(1);
        } else {
            self.waiting = self.waiting.map(|t| t - PATIENCE);
        }
    }
    pub fn end(&mut self, right: bool) {
        if !self.open {
            return;
        }
        (self.outcome, self.open, self.waiting, self.question, self.work, self.ask) = (Some(right), false, None, None, None, false);
        self.show.to = 0.0;
        self.clear();
        self.first.clear();
        capture::stop();
        capture::set_active(0);
    }
    /// The user has shown that they may unlock.
    fn passed(&mut self) {
        if self.goal == Goal::NewPin {
            self.turn(Stage::New { short: false });
        } else {
            self.end(true);
        }
    }

    fn wrong(&mut self) {
        self.clear();
        if !self.calm {
            self.shake.v = 420.0;
        }
        self.surf.dirty = true;
    }
    fn go(&mut self) {
        if !self.stage.takes(Button::Go) {
            return;
        }
        let pin = self.field.string();
        let sender = |me: &mut Self| {
            let (tx, rx) = channel();
            me.work = Some(rx);
            me.surf.dirty = true;
            tx
        };
        match self.stage {
            Stage::Hello { .. } => self.ask = true,
            Stage::Pin { .. } if pin.is_empty() => self.wrong(),
            Stage::Pin { wait, hello, gone, .. } => {
                self.stage = Stage::Pin { wrong: false, busy: true, wait, hello, gone };
                let tx = sender(self);
                std::thread::spawn(move || tx.send(Done::Tried(store::try_pin(&pin))));
            }
            Stage::New { .. } if !model::good_pin(&pin) => {
                self.wrong();
                self.stage = Stage::New { short: true };
            }
            Stage::New { .. } => {
                self.first = pin;
                self.turn(Stage::Again { wrong: false, busy: false });
            }
            Stage::Again { .. } if pin != self.first => {
                self.wrong();
                self.stage = Stage::Again { wrong: true, busy: false };
            }
            Stage::Again { .. } => {
                self.stage = Stage::Again { wrong: false, busy: true };
                let tx = sender(self);
                std::thread::spawn(move || {
                    let r = Pin::new(&pin).and_then(|p| Store::change(|s| (s.pin, s.fails, s.until, s.reset) = (Some(p), 0, 0, None)));
                    if let Err(e) = &r {
                        crate::log(&format!("new PIN: {e}"));
                    }
                    tx.send(Done::Saved(r.is_ok()))
                });
            }
            Stage::Forgot => {}
        }
    }
    fn act(&mut self, b: Button) {
        match b {
            Button::No => self.end(false),
            Button::Go => self.go(),
            Button::UsePin | Button::Back => {
                let s = Store::load();
                let g = self.gate(&s, false);
                self.turn(g);
                // Back is not another question by Windows.
                self.ask = false;
            }
            Button::UseHello => self.turn(Stage::Hello { busy: false, pin: true, failed: false, first: false }),
            Button::Forgot => self.turn(Stage::Forgot),
            Button::Reset => {
                if let Err(e) = Store::change(|s| s.reset = s.reset.or(Some(store::now() + store::RESET))) {
                    crate::log(&format!("reset: {e}"));
                }
                self.end(false);
            }
            Button::Field => {}
        }
    }

    /// Whether answers came; looks every time around.
    pub fn watch(&mut self) {
        if self.ask && self.open && self.waiting.is_none() && self.show.x > 0.6 {
            self.ask = false;
            let why = match (&self.what, self.sk) {
                (What::Open(n), true) => format!("Odomknúť {n}"),
                (What::Open(n), false) => format!("Unlock {n}"),
                (_, true) => "Zámok appiek v Ultra Accessories".into(),
                (_, false) => "App lock in Ultra Accessories".into(),
            };
            let q = Question::ask(self.hwnd, &why).inspect_err(|e| crate::log(&format!("Windows Hello: {e}"))).ok();
            if let Stage::Hello { pin, first, .. } = self.stage {
                self.stage = Stage::Hello { busy: q.is_some(), pin, failed: q.is_none(), first };
                self.tall.to = self.stage.height();
            }
            self.question = q;
            self.surf.dirty = true;
            self.front();
        }
        if let Some(a) = self.question.as_ref().and_then(|q| q.answer()) {
            self.question = None;
            if a == Answer::Yes {
                // Whoever unlocks also stops a reset that somebody else has asked for.
                if Store::load().reset.is_some() {
                    let _ = Store::change(|s| s.reset = None);
                }
                return self.passed();
            }
            if let Stage::Hello { pin, first, .. } = self.stage {
                self.stage = Stage::Hello { busy: false, pin, failed: a == Answer::Broken, first };
                self.tall.to = self.stage.height();
            }
            self.surf.dirty = true;
            self.front();
        }
        match self.work.as_ref().map(|w| w.try_recv()) {
            None | Some(Err(TryRecvError::Empty)) => {}
            Some(r) => {
                self.work = None;
                self.surf.dirty = true;
                match r {
                    Ok(Done::Tried(Try::Right)) => self.passed(),
                    Ok(Done::Saved(ok)) => self.end(ok),
                    r => {
                        let wait = if let Ok(Done::Tried(Try::Wait(n))) = r { n } else { 0 };
                        if let Stage::Pin { hello, gone, .. } = self.stage {
                            self.stage = Stage::Pin { wrong: true, busy: false, wait, hello, gone };
                        }
                        self.wrong();
                    }
                }
            }
        }
        if let Stage::Pin { wrong, busy, wait: 1.., hello, gone } = self.stage {
            let wait = Store::load().wait();
            let new = Stage::Pin { wrong: wrong && wait > 0, busy, wait, hello, gone };
            if new != self.stage {
                (self.stage, self.surf.dirty) = (new, true);
            }
        }
        if self.open && self.stage.types() && self.caret() != self.blink {
            self.surf.dirty = true;
        }
    }
    fn caret(&self) -> bool {
        self.typed.elapsed().as_millis() / 530 % 2 == 0
    }

    pub fn event(&mut self, e: Event) -> Result<()> {
        let at = ((e.l.0 as i16) as f32 / self.surf.s - MARGIN, ((e.l.0 >> 16) as i16) as f32 / self.surf.s - MARGIN);
        match e.m {
            _ if !self.open => {}
            WM_BACKGROUND => {
                self.surf.take_background([MARGIN, MARGIN, W, self.tall.to]);
                if self.waiting.take().is_some() {
                    self.surf.light.x = self.surf.light.to;
                    self.show.aim(1.0, 0.0);
                }
            }
            WM_CLOSE => self.end(false),
            WM_MOUSEMOVE => {
                let o = self.stage.at(at);
                if o != self.over {
                    (self.over, self.surf.dirty) = (o, true);
                }
                pointer::shape(match o {
                    Some(Button::Field) => IDC_IBEAM,
                    Some(b) if self.stage.takes(b) => IDC_HAND,
                    _ => IDC_ARROW,
                });
            }
            WM_LBUTTONDOWN => {
                self.held = self.stage.at(at);
                if let Some(b) = self.held.filter(|b| self.stage.takes(*b)) {
                    self.feels.down(b);
                }
                if self.held == Some(Button::Field) {
                    let (x, w) = view::in_field(at.0);
                    if let Some(n) = self.surf.ink.as_ref().map(|i| self.field.letter(i, x, w)) {
                        self.field.go(n, unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0);
                    }
                    self.typed = Instant::now();
                }
                self.surf.dirty = true;
            }
            WM_LBUTTONUP => {
                let b = self.stage.at(at);
                self.feels.up();
                self.surf.dirty = true;
                if let Some(b) = self.held.take().filter(|h| Some(*h) == b) {
                    self.act(b);
                }
            }
            WM_KEYDOWN => {
                let again = e.l.0 >> 30 & 1 == 1;
                let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
                match VIRTUAL_KEY(e.w.0 as u16) {
                    VK_ESCAPE if !again => if self.stage == Stage::Forgot { self.act(Button::Back) } else { self.end(false) },
                    // Never the button that gives the lock up.
                    VK_RETURN if !again && self.opened.elapsed() > CARE => self.go(),
                    k if self.stage.types() && self.work.is_none() => {
                        if self.field.key(self.hwnd, k, down(VK_CONTROL), down(VK_SHIFT)) {
                            (self.typed, self.surf.dirty) = (Instant::now(), true);
                        }
                    }
                    _ => {}
                }
            }
            WM_CHAR if self.stage.types() && self.work.is_none() => {
                if let Some(c) = char::from_u32(e.w.0 as u32).filter(|c| c.is_ascii_digit()) {
                    self.field.insert(c.encode_utf8(&mut [0; 4]));
                    (self.typed, self.surf.dirty) = (Instant::now(), true);
                    // What was wrong is being put right.
                    match &mut self.stage {
                        Stage::Pin { wrong, wait: 0, .. } | Stage::Again { wrong, .. } => *wrong = false,
                        Stage::New { short } => *short = false,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Moves everything on and draws it. True while something moves.
    pub fn step(&mut self, dt: f32) -> Result<bool> {
        if self.waiting.is_some_and(|t| t.elapsed() >= PATIENCE) {
            self.waiting = None;
            self.show.aim(1.0, 0.0);
        }
        let mut busy = if self.open { self.show.step(dt, 420.0, 27.0, 0.002) } else { self.show.step(dt, 700.0, 53.0, 0.01) };
        busy |= self.tall.step(dt, 380.0, 31.0, 0.2);
        busy |= self.fresh.step(dt, 240.0, 31.0, 0.004);
        busy |= self.shake.step(dt, 900.0, 11.0, 0.2);
        busy |= self.surf.light.step(dt, 120.0, 22.0, 0.01);
        if self.calm {
            for s in [&mut self.show, &mut self.tall, &mut self.fresh] {
                *s = Spring::at(s.to);
            }
        }
        let over = self.over.filter(|b| self.stage.takes(*b));
        busy |= self.feels.step(dt, self.calm, self.stage.buttons().into_iter().map(|b| (b.0, false)), over);
        if self.visible() && (busy || self.surf.dirty) {
            match self.draw(true) {
                Ok(()) => self.lost = 0,
                Err(e) => {
                    crate::log(&format!("drawing: {e}"));
                    self.lost += 1;
                    if self.lost > 5 {
                        return Err(e);
                    }
                    std::thread::sleep(Duration::from_millis(200));
                    self.surf.build()?;
                    if self.open {
                        self.watch_background();
                    }
                }
            }
        }
        if !self.visible() && unsafe { IsWindowVisible(self.hwnd) }.as_bool() {
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        }
        Ok(self.visible() && busy)
    }
    /// Milliseconds until it wants to be looked at again.
    pub fn rest(&self) -> u32 {
        match () {
            _ if !self.visible() => u32::MAX,
            _ if self.waiting.is_some() || self.ask => 8,
            _ if self.question.is_some() || self.work.is_some() => 30,
            _ if self.stage.types() => 100,
            _ => 1000,
        }
    }
    fn draw(&mut self, sync: bool) -> Result<()> {
        self.surf.dirty = false;
        self.blink = self.caret();
        let far = if self.open { 0.90 } else { 0.95 };
        let (k, a) = (far + (1.0 - far) * self.show.x, (self.show.x * if self.open { 1.6 } else { 1.0 }).clamp(0.0, 1.0));
        let (h, dx) = (self.tall.x, self.shake.x);
        let at = View { k, x: MARGIN + W / 2.0 * (1.0 - k) + dx, y: MARGIN + h / 2.0 * (1.0 - k) };
        let icon = self.icon.as_ref().and_then(|px| self.surf.bitmap(&self.source, 0, px));
        self.surf.frame(view::shape(k, h, a, dx), self.glass as u8 as f32, sync, |i, light| {
            i.view(at);
            view::draw(i, view::Paint { what: &self.what, stage: self.stage, sk: self.sk, light, feels: &self.feels, view: at, a: self.fresh.x.clamp(0.0, 1.0), field: &self.field, caret: self.blink, icon: icon.as_ref() });
        })
    }
}
