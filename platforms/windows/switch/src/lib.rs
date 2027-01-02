//! Ultra Switch: Alt+Tab as on the Mac. One icon for each program in the order they were used, in
//! a glass box in the middle of the screen; the windows of a program with the arrow down, or with
//! Alt and the key above Tab.

#[path = "../../ui/accent.rs"]
mod accent;
#[allow(dead_code)]
#[path = "../../bar/src/apps.rs"]
mod apps;
#[path = "../../island/src/capture.rs"]
mod capture;
mod config;
#[allow(dead_code)]
#[path = "../../bar/src/draw.rs"]
mod draw;
#[allow(dead_code)]
#[path = "../../island/src/fullscreen.rs"]
mod fullscreen;
#[allow(dead_code)]
#[path = "../../island/src/gfx.rs"]
mod gfx;
#[cfg(windows)]
mod judge;
#[cfg(windows)]
mod keys;
#[allow(dead_code)]
#[path = "../../bar/src/icons.rs"]
mod lucide;
mod order;
#[allow(dead_code)]
#[path = "../../bar/src/peek.rs"]
mod peek;
#[path = "../../ui/pointer.rs"]
mod pointer;
#[cfg(feature = "shots")]
mod shots;
#[allow(dead_code)]
#[path = "../../island/src/slide.rs"]
mod slide;
#[allow(dead_code)]
#[path = "../../island/src/snap.rs"]
mod snap;
#[allow(dead_code)]
#[path = "../../bar/src/surface.rs"]
mod surface;
mod stage;
mod tap;
mod view;
mod wheel;

/// What `peek.rs` needs of the bar's file of this name.
mod block {
    use windows::Win32::{Foundation::*, Graphics::Dwm::*, UI::WindowsAndMessaging::*};
    /// A window without its invisible borders.
    pub fn frame(h: HWND) -> RECT {
        let mut r = RECT::default();
        unsafe {
            if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() || r == RECT::default() {
                let _ = GetWindowRect(h, &mut r);
            }
        }
        r
    }
}

use apps::Apps;
use config::{Config, Kind};
use draw::{Spring, View};
use keys::{Key, Keys};
use order::{Entry, Order, Pick};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    io::Write,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    time::{Duration, Instant},
};
use surface::{height, width, Surface};
use view::{Card, Hit, Look, Plan};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Globalization::GetUserDefaultLocaleName,
        Graphics::{Direct2D::ID2D1Bitmap1, Gdi::*},
        System::{Com::*, LibraryLoader::GetModuleHandleW},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

/// The box. `WM_CLOSE` to a window of this class quits the program.
pub const CLASS: PCWSTR = w!("UltraSwitch");
const WM_BACKGROUND: u32 = WM_APP + 1;
const WM_ICON: u32 = WM_APP + 2;
const WM_PEEK: u32 = WM_APP + 3;
const WM_BACK: u32 = WM_APP + 4;
/// A short Alt+Tab only changes the window, without the box flashing up.
const PATIENCE: Duration = Duration::from_millis(110);
/// How often to look whether Alt is still held, should its release not be told.
const POLL: u32 = 25;
/// The window in front is looked at this often even when nothing was told.
const GLANCE: Duration = Duration::from_secs(1);

pub fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn log(s: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("switch.log")) {
        let _ = writeln!(f, "{s}");
    }
}

static SLOVAK: AtomicBool = AtomicBool::new(false);
pub fn slovak() -> bool {
    SLOVAK.load(Ordering::Relaxed)
}
fn set_language(lang: &str) {
    let mut b = [0u16; 85];
    unsafe { GetUserDefaultLocaleName(&mut b) };
    SLOVAK.store(lang == "sk" || lang != "en" && b[0] == b's' as u16 && b[1] == b'k' as u16, Ordering::Relaxed);
}

// The window procedure only queues; the main loop owns all state, so nested messages never re-enter it.
thread_local! {
    static EVENTS: RefCell<VecDeque<(u32, WPARAM, LPARAM)>> = const { RefCell::new(VecDeque::new()) };
}
extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let push = || EVENTS.with_borrow_mut(|q| q.push_back((m, w, l)));
    match m {
        // The keys stop here: Windows would open the menu of the window for a lone Alt.
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP | WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEWHEEL | WM_HOTKEY | WM_DISPLAYCHANGE | WM_BACKGROUND | WM_ICON | WM_PEEK | WM_BACK => {
            push();
            LRESULT(0)
        }
        WM_ACTIVATE => {
            push();
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        WM_CHAR | WM_SYSCHAR | WM_SYSCOMMAND => LRESULT(0),
        WM_SETCURSOR if l.0 as u16 as u32 == HTCLIENT => pointer::answer(),
        WM_CLOSE => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ if m == config::changed_message() => {
            push();
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}

struct Switch {
    hwnd: HWND,
    cfg: Config,
    keys: Keys,
    judge: judge::Judge,
    /// The window in front when it was last looked at.
    front: isize,
    follow: fullscreen::Follow,
    apps: Apps,
    order: Order,
    /// What the box shows, and what is chosen of it.
    list: Vec<Entry>,
    pick: Pick,
    plan: Plan,
    cards: Vec<Card>,
    /// The program whose windows the cards are.
    of: usize,
    surf: Surface,
    open: bool,
    waiting: Option<Instant>,
    /// Has had the keyboard since it opened.
    focused: bool,
    before: HWND,
    /// Where the pointer was; it chooses something only once it moves.
    rest: Option<POINT>,
    pressed: Option<Hit>,
    looked: Instant,
    glanced: Instant,
    still: bool,
    show: Spring,
    wide: Spring,
    shown: Spring,
    mark: [Spring; 3],
    mark2: [Spring; 2],
    scroll: Spring,
    /// Of the cylinder, in pictures; grows without end as it turns on.
    turn: Spring,
    drag: Option<Drag>,
    /// Finished pictures for it, and what each was made of.
    faces: RefCell<HashMap<isize, (Made, ID2D1Bitmap1)>>,
    /// Frame and shade, with the scale and colour they were made for.
    plates: RefCell<Option<((u32, [u32; 3]), [Option<ID2D1Bitmap1>; 2])>>,
    /// What is behind it, with a number for each new one.
    back: Option<(u32, apps::Pixels)>,
    back_slot: stage::Slot,
    /// The light behind it, on its way to the colour of the chosen program, and those of all.
    tone: [f32; 3],
    tones: HashMap<String, [f32; 3]>,
    icons: Sender<String>,
    icon_slot: apps::IconSlot,
    pics: HashMap<String, apps::Pixels>,
    wanted: HashSet<String>,
    peeks: peek::Peeks,
    peek_slot: peek::Slot,
    peek: Sender<(Vec<isize>, i32)>,
}

/// Which window picture, whether it is sharp, whether the icon was there, and the scale.
type Made = (u32, bool, bool, u32);
/// The cylinder under a held mouse button.
struct Drag {
    from: i32,
    turn: f32,
    /// Moved far enough not to be a click.
    moved: bool,
    last: (i32, Instant),
    speed: f32,
}

/// Windows from the one on top to the one at the bottom.
fn stacked() -> Vec<isize> {
    extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe { &mut *(l.0 as *mut Vec<isize>) }.push(h.0 as isize);
        true.into()
    }
    let mut v: Vec<isize> = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize)) };
    v
}
/// Width by height, also of a minimized window.
fn ratio(h: isize) -> f32 {
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    let h = HWND(h as _);
    let r = unsafe { if IsIconic(h).as_bool() && GetWindowPlacement(h, &mut p).is_ok() { p.rcNormalPosition } else { block::frame(h) } };
    width(r).max(1) as f32 / height(r).max(1) as f32
}

impl Switch {
    /// Notes what is in front, reads the windows again and decides whose Alt+Tab it is.
    fn look_around(&mut self) {
        let front = unsafe { GetForegroundWindow() };
        if !self.open && front.0 as isize != self.front {
            self.front = front.0 as isize;
            if apps::is_app(front) {
                self.order.touch(front.0 as isize);
            }
            self.refresh();
        }
        if !self.open {
            let ours = self.cfg.on && !self.judge.leave_alone();
            self.keys.want(self.hwnd, ours, self.cfg.windows);
        }
    }
    fn refresh(&mut self) {
        self.apps.refresh();
        for a in &mut self.apps.list {
            if a.is_explorer() {
                a.name = if slovak() { "Prieskumník" } else { "File Explorer" }.into();
            }
            if self.wanted.insert(a.open.clone()) {
                let _ = self.icons.send(a.open.clone());
            }
        }
    }

    fn start(&mut self, key: Key) -> Result<()> {
        unsafe {
            let front = GetForegroundWindow();
            if front != self.hwnd {
                self.before = front;
            }
        }
        let front = self.before.0 as isize;
        if apps::is_app(self.before) {
            self.order.touch(front);
        }
        self.refresh();
        self.list = self.order.sort(&self.apps.list, &stacked());
        let pick = match key {
            Key::App { back } => Some(Pick::first(&self.list, front, back)),
            Key::Window { back } => Pick::first_window(&self.list, front, back),
            Key::Cancel => None,
        };
        let Some(pick) = pick.filter(|_| !self.list.is_empty()) else { return Ok(()) };
        unsafe {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            self.rest = Some(p);
            let mon = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY);
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut m);
            let (mut dx, mut dy) = (96, 96);
            let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            self.arrange(m.rcMonitor, dx as f32 / 96.0)?;
            let mut anim = BOOL(1);
            let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anim as *mut _ as _), Default::default());
            self.still = !anim.as_bool();
        }
        self.pick = Pick { app: pick.app.min(self.list.len() - 1), window: pick.window };
        (self.open, self.waiting, self.focused, self.pressed, self.looked) = (true, Some(Instant::now()), false, None, Instant::now());
        if let Some(c) = accent_color() {
            draw::set_accent(c);
        }
        let used: HashSet<&str> = self.apps.list.iter().map(|a| a.open.as_str()).collect();
        self.pics.retain(|k, _| used.contains(k.as_str()));
        self.wanted.retain(|k| used.contains(k.as_str()));
        self.surf.keep(|k| k.strip_prefix("icon:").is_some_and(|k| used.contains(k)));
        self.surf.plain();
        self.faces.borrow_mut().retain(|h, _| self.list.iter().any(|e| e.windows.contains(h)));
        self.cards.clear();
        self.ask(None);
        (self.show, self.shown, self.scroll) = (Spring::at(0.0), Spring::at(0.0), Spring::at(0.0));
        self.drag = None;
        self.aim(true);
        // The cylinder starts at the program in front and turns once it is seen.
        (self.turn.x, self.turn.v) = (0.0, 0.0);
        self.draw(false)?;
        self.keys.open(self.hwnd, true);
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNA);
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            // With the keyboard the arrows work, and the program in front does not take the
            // release of Alt for a press of its menu.
            if SetForegroundWindow(self.hwnd).as_bool() {
                let _ = SetFocus(Some(self.hwnd));
            } else {
                log("the keyboard stayed with another window");
            }
        }
        self.watch_background();
        Ok(())
    }
    /// The window over the middle of the monitor.
    fn arrange(&mut self, m: RECT, s: f32) -> Result<()> {
        if self.cfg.kind == Kind::Wheel {
            stage::start(self.hwnd, WM_BACK, m, self.back_slot.clone());
            self.plan = Plan::new(self.list.len(), (width(m) as f32 / s, height(m) as f32 / s), self.cfg.kind);
            self.list.truncate(self.plan.count());
            return self.surf.fit(m, s);
        }
        let (w, h) = view::area((width(m) as f32 / s, height(m) as f32 / s), self.cfg.kind);
        self.plan = Plan::new(self.list.len(), (w, h), self.cfg.kind);
        self.list.truncate(self.plan.count());
        let (w, h) = ((w * s) as i32, (h * s) as i32);
        let top = m.top + height(m) / 2 - (self.plan.centre().1 * s) as i32;
        let (x, y) = (m.left + (width(m) - w) / 2, top.min(m.bottom - h).max(m.top));
        self.surf.place(RECT { left: x, top: y, right: x + w, bottom: y + h }, s)
    }
    fn watch_background(&mut self) {
        // The cylinder has the wallpaper behind it and no glass.
        if self.cfg.kind == Kind::Wheel {
            return;
        }
        let hidden = self.cfg.glass && (unsafe { SetWindowDisplayAffinity(self.hwnd, capture::affinity(true)) }.is_ok() || !capture::hides());
        if hidden && self.open {
            capture::start(self.hwnd, WM_BACKGROUND, vec![(self.surf.area, self.surf.slot.clone())]);
            capture::set_active(1);
        } else {
            capture::stop();
            capture::set_active(0);
        }
    }

    /// Alt was let go, or something was clicked.
    fn choose(&mut self) {
        let to = self.pick.target(&self.list);
        // Before the window hides, while we are still the ones allowed to say who comes to the front.
        match to {
            Some(h) => apps::activate(h),
            None => self.give_back(),
        }
        self.close();
        if let Some(h) = to {
            self.order.touch(h);
        }
    }
    fn cancel(&mut self) {
        self.give_back();
        self.close();
    }
    fn give_back(&self) {
        if !self.before.is_invalid() && unsafe { GetForegroundWindow() } == self.hwnd {
            let _ = unsafe { SetForegroundWindow(self.before) };
        }
    }
    fn close(&mut self) {
        (self.open, self.waiting) = (false, None);
        self.show.to = 0.0;
        self.keys.open(self.hwnd, false);
        if self.drag.take().is_some() {
            let _ = unsafe { ReleaseCapture() };
        }
        capture::stop();
        capture::set_active(0);
        self.look_around();
    }

    /// Everything goes to the place of what is chosen now.
    fn aim(&mut self, jump: bool) {
        if let Some(w) = self.plan.wheel.filter(|_| self.drag.is_none()) {
            let to = w.turn_to(self.pick.app, if jump { 0.0 } else { self.turn.to.round() });
            self.turn.aim(to, if jump { 0.0 } else { 1.0 });
        }
        if self.pick.window.is_some() && (self.cards.is_empty() || self.of != self.pick.app) {
            self.lay();
        }
        let out = self.pick.window.is_some();
        self.shown.aim(out as u8 as f32, if jump { 0.0 } else { 1.5 });
        let ats: Vec<[f32; 2]> = self.cards.iter().map(|c| c.at).collect();
        self.wide.to = self.plan.width(if out { view::span(&ats) } else { 0.0 });
        let r = self.plan.icon(self.pick.app);
        for (m, to) in self.mark.iter_mut().zip([r[0], r[1], r[2]]) {
            m.to = to;
        }
        if let Some(c) = self.pick.window.and_then(|w| ats.get(w)) {
            // The mark starts where it is needed and does not come flying.
            let fresh = self.shown.x < 0.05;
            for (m, to) in self.mark2.iter_mut().zip(c) {
                if fresh { *m = Spring::at(*to) } else { m.to = *to }
            }
            self.scroll.to = self.plan.scroll_to(*c, view::span(&ats), self.scroll.to);
            if fresh {
                self.scroll = Spring::at(self.scroll.to);
            }
        }
        if jump {
            for m in [&mut self.wide, &mut self.shown].into_iter().chain(&mut self.mark).chain(&mut self.mark2) {
                *m = Spring::at(m.to);
            }
        }
        self.surf.dirty = true;
    }
    /// The windows of the chosen program.
    fn lay(&mut self) {
        let Some(e) = self.list.get(self.pick.app) else { return };
        let ats = view::row(&e.windows.iter().map(|h| ratio(*h)).collect::<Vec<_>>());
        self.cards = e.windows.iter().zip(ats).map(|(h, at)| Card { at, title: if peek::locked(*h) { e.name.clone() } else { apps::title(*h) }, icon: e.icon.clone(), key: *h }).collect();
        self.of = self.pick.app;
        self.ask(Some(self.pick.app));
    }
    /// Asks for pictures: of all windows of one program, and with previews of the last one of each.
    fn ask(&mut self, whole: Option<usize>) {
        let mut wanted = vec![];
        let last = self.list.iter().filter(|_| self.cfg.kind != Kind::Icons).map(|e| (e, &e.windows[..e.windows.len().min(1)]));
        for (e, windows) in whole.and_then(|n| self.list.get(n)).map(|e| (e, &e.windows[..])).into_iter().chain(last) {
            for h in windows {
                // A picture from before the app lock closed the window goes too.
                if self.peeks.get(*h).is_none_or(|p| p.sharp.is_some() && peek::locked(*h)) {
                    self.peeks.put(*h, None, view::stand_in(self.pics.get(&e.icon)));
                }
                if !peek::hands_off(&e.id.exe) && !peek::locked(*h) && !wanted.contains(h) {
                    wanted.push(*h);
                }
            }
        }
        if !wanted.is_empty() {
            let _ = self.peek.send((wanted, self.plan.wheel.map_or((view::PICTURE * 1.5 * self.surf.s) as i32, |w| wheel::sharp(w.scale() * self.surf.s))));
        }
    }

    /// A picture as large as the screen and those of the windows are much to keep for the next time.
    fn rest(&mut self) -> Result<()> {
        if self.cfg.kind != Kind::Wheel {
            return Ok(());
        }
        self.forget();
        self.surf.keep(|k| k.starts_with("icon:") || k == "back");
        // Those used last are there at once the next time.
        let few: Vec<isize> = self.list.iter().take(8).filter_map(|e| e.windows.first().copied()).collect();
        self.peeks.retain(|h| few.contains(&h));
        self.surf.fit(RECT { right: self.surf.area.left + 16, bottom: self.surf.area.top + 16, ..self.surf.area }, self.surf.s)
    }
    /// What was drawn for the cylinder.
    fn forget(&self) {
        self.faces.borrow_mut().clear();
        *self.plates.borrow_mut() = None;
    }

    /// Windows that were closed meanwhile disappear.
    fn prune(&mut self) {
        self.looked = Instant::now();
        if self.plan.wheel.is_some() {
            // The dock and the bar may have come to the top meanwhile.
            let _ = unsafe { SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        }
        let gone = |h: isize| !apps::is_app(HWND(h as _));
        if !self.list.iter().any(|e| e.windows.iter().any(|h| gone(*h))) {
            return;
        }
        self.pick.prune(&mut self.list, |h| !gone(h));
        if self.list.is_empty() {
            return self.cancel();
        }
        self.plan = Plan::new(self.list.len(), (width(self.surf.area) as f32 / self.surf.s, height(self.surf.area) as f32 / self.surf.s), self.cfg.kind);
        // The places have moved; the chosen one stays in front.
        self.turn = Spring::at(self.pick.app as f32);
        self.cards.clear();
        self.aim(false);
    }

    fn step_to(&mut self, key: Key) {
        match key {
            Key::App { back } => self.pick.next(&self.list, back),
            Key::Window { back } => {
                let front = self.before.0 as isize;
                let first = self.pick.window.is_none();
                self.pick.next_window(&self.list, back);
                // From the window in front to the one after it.
                if first && !back && self.pick.target(&self.list) == Some(front) {
                    self.pick.next_window(&self.list, false);
                }
            }
            Key::Cancel => return self.cancel(),
        }
        self.aim(false);
    }
    fn key(&mut self, k: VIRTUAL_KEY) {
        let inside = self.pick.window.is_some();
        match k {
            VK_LEFT | VK_RIGHT => self.step_to(if inside { Key::Window { back: k == VK_LEFT } } else { Key::App { back: k == VK_LEFT } }),
            VK_DOWN if !inside => self.step_to(Key::Window { back: false }),
            VK_UP if inside => {
                self.pick.window = None;
                self.aim(false);
            }
            VK_ESCAPE => self.cancel(),
            VK_RETURN | VK_SPACE => self.choose(),
            VK_HOME | VK_END => {
                self.pick = Pick { app: if k == VK_HOME { 0 } else { self.list.len() - 1 }, window: None };
                self.aim(false);
            }
            // As on the Mac; what is not saved the program asks about itself.
            VK_Q => self.windows().iter().for_each(|h| apps::close(*h)),
            VK_H => self.windows().iter().filter(|h| !unsafe { IsIconic(HWND(**h as _)) }.as_bool()).for_each(|h| apps::minimize(*h)),
            // One window, as in the switcher of Windows.
            VK_DELETE | VK_W => {
                if let Some(h) = self.pick.target(&self.list) {
                    apps::close(h);
                }
            }
            _ => {}
        }
    }
    /// All windows of the chosen program.
    fn windows(&self) -> &[isize] {
        self.list.get(self.pick.app).map_or(&[], |e| &e.windows)
    }
    fn hit(&self, l: LPARAM) -> (Option<Hit>, (f32, f32)) {
        let p = (l.0 as i16 as f32 / self.surf.s, (l.0 >> 16) as i16 as f32 / self.surf.s);
        let ats: Vec<[f32; 2]> = self.cards.iter().map(|c| c.at).collect();
        (self.plan.at(p, self.turn.x, self.pick.window.map(|_| (&ats[..], self.scroll.x))), p)
    }
    fn select(&mut self, h: Hit) {
        let pick = match h {
            // The windows stay out while the pointer passes their own program.
            Hit::App(n) if n == self.pick.app => return,
            Hit::App(n) => Pick { app: n, window: None },
            Hit::Window(n) => Pick { app: self.pick.app, window: Some(n) },
        };
        if pick != self.pick {
            self.pick = pick;
            self.aim(false);
        }
    }

    /// The cylinder follows the pointer.
    fn pull(&mut self, x: i32) {
        let (Some(w), Some(d)) = (self.plan.wheel, &mut self.drag) else { return };
        let step = w.step() * self.surf.s;
        d.moved |= (x - d.from).abs() as f32 > 5.0 * self.surf.s;
        if !d.moved {
            return;
        }
        let secs = d.last.1.elapsed().as_secs_f32();
        if secs > 0.004 {
            d.speed = d.speed * 0.4 - (x - d.last.0) as f32 / step / secs * 0.6;
            d.last = (x, Instant::now());
        }
        self.turn = Spring::at(d.turn - (x - d.from) as f32 / step);
        self.surf.dirty = true;
        self.front_is_chosen();
    }
    /// Runs on as fast as it was thrown and stops with a picture in front. False for a click.
    fn let_go(&mut self, d: Drag) -> bool {
        if !d.moved {
            return false;
        }
        // Held still before letting go is no throw.
        let speed = if d.last.1.elapsed() < Duration::from_millis(80) { d.speed.clamp(-30.0, 30.0) } else { 0.0 };
        self.turn.v = speed;
        self.turn.to = (self.turn.x + speed * 0.16).round();
        if let Some(w) = self.plan.wheel {
            self.pick = Pick { app: w.chosen(self.turn.to), window: None };
        }
        self.aim(false);
        true
    }
    fn front_is_chosen(&mut self) {
        let Some(w) = self.plan.wheel else { return };
        let n = w.chosen(self.turn.x);
        if n != self.pick.app {
            self.pick = Pick { app: n, window: None };
            self.aim(false);
        }
    }

    fn event(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Result<()> {
        match m {
            WM_HOTKEY => match keys::read(w.0) {
                Some(k) if self.open => self.step_to(k),
                Some(k) => self.start(k)?,
                None => {}
            },
            _ if m == config::changed_message() => {
                let c = Config::load();
                if c != self.cfg {
                    self.cfg = c;
                    set_language(&self.cfg.lang);
                    if self.open {
                        self.cancel();
                    }
                    self.look_around();
                }
            }
            WM_BACKGROUND if self.open => {
                self.surf.take_background(self.plan.shape(1.0, self.wide.to, self.shown.to, 1.0).rect);
                if self.waiting.is_some() {
                    self.surf.light.x = self.surf.light.to;
                }
            }
            WM_ICON => {
                self.pics.extend(self.icon_slot.lock().unwrap().drain(..));
                self.surf.dirty = true;
            }
            WM_BACK => {
                if let Some(px) = self.back_slot.lock().unwrap().take() {
                    self.back = Some((self.back.as_ref().map_or(0, |b| b.0 + 1), px));
                    self.surf.dirty = true;
                }
            }
            WM_PEEK => {
                for (h, sharp, dim) in self.peek_slot.lock().unwrap().drain(..) {
                    self.peeks.put(h, Some(sharp), dim);
                }
                self.surf.dirty = true;
            }
            _ if !self.open => {}
            WM_DISPLAYCHANGE => self.cancel(),
            WM_ACTIVATE => {
                if w.0 & 0xffff != 0 {
                    self.focused = true;
                } else if self.focused && unsafe { GetForegroundWindow() } != self.hwnd {
                    // Something else came to the front, and there it stays.
                    self.close();
                }
            }
            WM_KEYUP | WM_SYSKEYUP if w.0 as u16 == VK_MENU.0 => self.choose(),
            WM_KEYDOWN | WM_SYSKEYDOWN => self.key(VIRTUAL_KEY(w.0 as u16)),
            WM_MOUSEMOVE => {
                let mut p = POINT::default();
                let _ = unsafe { GetCursorPos(&mut p) };
                if self.drag.is_some() {
                    return Ok(self.pull(p.x));
                }
                if self.rest == Some(p) || self.waiting.is_some() {
                    return Ok(());
                }
                self.rest = None;
                let (hit, at) = self.hit(l);
                let name = self.plan.on_name(at) && self.list.get(self.pick.app).is_some_and(|e| e.windows.len() > 1);
                pointer::shape(if hit.is_some() || name { IDC_HAND } else { IDC_ARROW });
                // The cylinder would run away from the pointer.
                if let Some(h) = hit.filter(|h| self.plan.wheel.is_none() || matches!(h, Hit::Window(_))) {
                    self.select(h);
                }
            }
            WM_LBUTTONDOWN => {
                let (hit, at) = self.hit(l);
                self.pressed = hit;
                if self.plan.wheel.is_some() && !matches!(hit, Some(Hit::Window(_))) && self.plan.on_icons(at) {
                    let mut p = POINT::default();
                    let _ = unsafe { GetCursorPos(&mut p) };
                    self.drag = Some(Drag { from: p.x, turn: self.turn.x, moved: false, last: (p.x, Instant::now()), speed: 0.0 });
                    unsafe { SetCapture(self.hwnd) };
                }
            }
            WM_LBUTTONUP => {
                let _ = unsafe { ReleaseCapture() };
                if self.drag.take().is_some_and(|d| self.let_go(d)) {
                    self.pressed = None;
                    return Ok(());
                }
                let (hit, at) = self.hit(l);
                let s = self.plan.shape(1.0, self.wide.x, self.shown.x, 1.0).rect;
                if let Some(h) = hit.filter(|h| self.pressed == Some(*h)) {
                    self.select(h);
                    self.choose();
                } else if self.plan.on_name(at) {
                    self.key(if self.pick.window.is_some() { VK_UP } else { VK_DOWN });
                } else if self.plan.wheel.is_some() {
                    // Beside everything; between the small pictures of the windows a miss is likely.
                    if self.pick.window.is_none() || self.plan.on_icons(at) {
                        self.cancel();
                    }
                } else if at.0 < s[0] || at.0 > s[0] + s[2] || at.1 < s[1] || at.1 > s[1] + s[3] {
                    self.cancel();
                }
                self.pressed = None;
            }
            WM_MOUSEWHEEL => {
                let back = (w.0 >> 16) as i16 > 0;
                self.step_to(if self.pick.window.is_some() { Key::Window { back } } else { Key::App { back } });
            }
            _ => {}
        }
        Ok(())
    }

    /// Moves everything on. True while something still moves.
    fn step(&mut self, dt: f32) -> bool {
        if self.waiting.is_some_and(|t| t.elapsed() >= PATIENCE) {
            self.waiting = None;
            self.show.aim(1.0, 0.0);
        }
        if self.still {
            for m in [&mut self.show, &mut self.wide, &mut self.shown, &mut self.scroll].into_iter()
                .chain(&mut self.mark).chain(&mut self.mark2).chain([&mut self.turn]) {
                self.surf.dirty |= m.x != m.to;
                *m = Spring::at(m.to);
            }
        }
        let mut busy = if self.open { self.show.step(dt, 460.0, 29.0, 0.002) } else { self.show.step(dt, 900.0, 60.0, 0.01) };
        busy |= self.wide.step(dt, 360.0, 34.0, 0.2);
        busy |= self.shown.step(dt, 300.0, 33.0, 0.003);
        for m in &mut self.mark {
            busy |= m.step(dt, 700.0, 42.0, 0.2);
        }
        for m in &mut self.mark2 {
            busy |= m.step(dt, 700.0, 46.0, 0.2);
        }
        busy |= self.scroll.step(dt, 320.0, 36.0, 0.2);
        self.plan.out = self.shown.x;
        if self.plan.wheel.is_some() {
            let to = self.list.get(self.pick.app).and_then(|e| self.pics.get(&e.icon).map(|p| *self.tones.entry(e.icon.clone()).or_insert_with(|| stage::tone(p)))).unwrap_or(draw::active());
            let k = if self.waiting.is_some() || self.still { 1.0 } else { 1.0 - (-7.0 * dt).exp() };
            if self.tone.iter().zip(to).any(|(a, b)| (a - b).abs() > 0.004) {
                self.tone = std::array::from_fn(|n| self.tone[n] + (to[n] - self.tone[n]) * k);
                busy = true;
            }
        }
        // Not before it is seen.
        if self.waiting.is_none() && self.plan.wheel.is_some() {
            busy |= self.turn.step(dt, 150.0, 21.0, 0.001);
        }
        busy | self.surf.light.step(dt, 120.0, 22.0, 0.01)
    }

    fn draw(&mut self, sync: bool) -> Result<()> {
        self.surf.dirty = false;
        let (k, a) = if self.plan.wheel.is_some() { view::pose_full(self.show.x, self.open) } else { view::pose(self.show.x, self.open) };
        let shown = self.shown.x.max(0.0);
        let apps: Vec<_> = self.list.iter().map(|e| (e.icon.clone(), e.name.clone(), e.windows.len(), e.windows.first().copied().unwrap_or_default())).collect();
        let look = Look {
            plan: &self.plan,
            apps: &apps,
            cards: &self.cards,
            pick: self.pick,
            mark: self.mark.map(|m| m.x),
            mark2: self.mark2.map(|m| m.x),
            scroll: self.scroll.x,
            shown,
            width: self.wide.x,
            turn: self.turn.x,
            sk: slovak(),
        };
        let s = &self.surf;
        let pic = |p: &str| self.pics.get(p).and_then(|px| s.bitmap(&format!("icon:{p}"), 0, px));
        let peek = |h: isize| self.peeks.get(h).and_then(|p| Some((s.bitmap(&format!("peek:{h}"), p.rev, p.sharp.as_ref().unwrap_or(&p.dim))?, p.sharp.is_some())));
        let scale = self.plan.wheel.map_or(1.0, |w| w.scale() * s.s);
        let face = |n: usize| {
            let e = self.list.get(n)?;
            let h = *e.windows.first()?;
            let (p, icon) = (self.peeks.get(h)?, pic(&e.icon));
            let made = (p.rev, p.sharp.is_some(), icon.is_some(), (scale * 100.0) as u32);
            let mut all = self.faces.borrow_mut();
            if all.get(&h).is_none_or(|f| f.0 != made) {
                let i = s.ink.as_ref()?;
                let px = p.sharp.as_ref().unwrap_or(&p.dim);
                let b = i.g.bitmap(px.0, px.1, &px.2).and_then(|b| wheel::face(i, scale, &b, p.sharp.is_some(), icon.as_ref())).ok()?;
                all.insert(h, (made, b));
            }
            Some(all[&h].1.clone())
        };
        let plates = || {
            let c = draw::active();
            let made = ((scale * 100.0) as u32, c.map(|v| (v * 255.0) as u32));
            let mut all = self.plates.borrow_mut();
            if all.as_ref().is_none_or(|p| p.0 != made) {
                let i = s.ink.as_ref()?;
                *all = Some((made, [wheel::frame(i, scale, c).ok(), wheel::shade(i, scale).ok()]));
            }
            all.as_ref().map(|p| p.1.clone())
        };
        s.frame(self.plan.shape(k, self.wide.x, shown, a), if self.cfg.glass { 1.0 } else { 0.0 }, sync, |i, light| {
            i.view(View::around(k, self.plan.centre()));
            let faces = self.plan.wheel.map(|_| {
                let [frame, shade] = plates().unwrap_or_default();
                let back = self.back.as_ref().and_then(|(rev, px)| s.bitmap("back", *rev, px));
                view::Faces { back, tone: self.tone, zoom: k, face: &face, frame, shade }
            });
            view::draw(i, &look, light, &pic, &peek, faces);
        })
    }
}

/// The colour chosen in our settings, else that of Windows, or its lighter shade when it would be lost on dark glass, as in
/// the bar.
fn accent_color() -> Option<[u8; 3]> {
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    if let Some(c) = accent::chosen(&std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default()) {
        return Some(c);
    }
    let s = UISettings::new().ok()?;
    let get = |k| s.GetColorValue(k).ok().map(|c| [c.R, c.G, c.B]);
    let c = get(UIColorType::Accent)?;
    let bright = 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32;
    if bright < 60.0 { get(UIColorType::AccentLight1) } else { Some(c) }
}

fn run() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        // A new version takes over from the running one.
        for _ in 0..40 {
            let Ok(old) = FindWindowW(CLASS, None) else { break };
            let _ = PostMessageW(Some(old), WM_CLOSE, WPARAM(0), LPARAM(0));
            std::thread::sleep(Duration::from_millis(50));
        }
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hi, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: CLASS, ..Default::default() });
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP, CLASS, w!("Ultra Switch"), WS_POPUP, 0, 0, 10, 10, None, None, Some(hi), None)?;
        let icon_slot = apps::IconSlot::default();
        let peek_slot = peek::Slot::default();
        let zero = Spring::at(0.0);
        let mut a = Switch {
            hwnd,
            cfg: Config::load(),
            keys: Keys::default(),
            judge: Default::default(),
            front: 0,
            follow: Default::default(),
            apps: Apps::none(),
            order: Order::default(),
            list: vec![],
            pick: Pick::default(),
            plan: Plan::default(),
            cards: vec![],
            of: 0,
            surf: Surface::new(hwnd),
            open: false,
            waiting: None,
            focused: false,
            before: HWND::default(),
            rest: None,
            pressed: None,
            looked: Instant::now(),
            glanced: Instant::now(),
            still: false,
            show: zero,
            wide: zero,
            shown: zero,
            mark: [zero; 3],
            mark2: [zero; 2],
            scroll: zero,
            turn: zero,
            drag: None,
            faces: Default::default(),
            plates: Default::default(),
            back: None,
            back_slot: Default::default(),
            tone: draw::active(),
            tones: HashMap::new(),
            icons: apps::icon_loader(hwnd, WM_ICON, icon_slot.clone()),
            icon_slot,
            pics: HashMap::new(),
            wanted: HashSet::new(),
            peeks: Default::default(),
            peek: peek::start(hwnd, WM_PEEK, peek_slot.clone()),
            peek_slot,
        };
        set_language(&a.cfg.lang);
        // The windows there are now, as they lie; from here on it is known which one was used last.
        for h in stacked().into_iter().filter(|h| apps::is_app(HWND(*h as _))).collect::<Vec<_>>().into_iter().rev() {
            a.order.touch(h);
        }
        if a.cfg.on {
            // The renderer is made ahead, so that the first opening is as quick as the others.
            a.arrange(RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) }, GetDpiForSystem() as f32 / 96.0)?;
            a.rest()?;
        }
        a.look_around();

        let mut last = Instant::now();
        let mut visible = false;
        let mut lost = 0;
        loop {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    capture::stop();
                    a.keys.end(hwnd);
                    return Ok(());
                }
                DispatchMessageW(&m);
            }
            while let Some((m, w, l)) = EVENTS.with_borrow_mut(|q| q.pop_front()) {
                a.event(m, w, l)?;
            }
            if a.cfg.on {
                // Changes are told at once, except by games that are not listened to.
                if a.follow.look(Instant::now()).is_some() || a.glanced.elapsed() >= GLANCE {
                    a.glanced = Instant::now();
                    a.look_around();
                }
            }
            if a.open {
                // Let go before the box had the keyboard, or while another window has it.
                if !keys::alt_held() {
                    a.choose();
                } else if a.looked.elapsed() > Duration::from_millis(200) {
                    a.prune();
                }
            }
            let dt = last.elapsed().as_secs_f32().min(0.033);
            last = Instant::now();
            let busy = a.step(dt);
            let now = a.open || a.show.x > 0.0;
            if now && (busy || a.surf.dirty) {
                match a.draw(true) {
                    Ok(()) => lost = 0,
                    // A driver update or a graphics card that went to sleep.
                    Err(e) => {
                        log(&format!("drawing: {e}"));
                        lost += 1;
                        if lost > 5 {
                            return Err(e);
                        }
                        std::thread::sleep(Duration::from_millis(200));
                        a.forget();
                        a.surf.build()?;
                        a.watch_background();
                    }
                }
            }
            if visible && !now {
                let _ = ShowWindow(hwnd, SW_HIDE);
                a.rest()?;
            }
            visible = now;
            if !(now && busy) && EVENTS.with_borrow(|q| q.is_empty()) {
                // Shortly after a change of the window in front it is looked at again.
                let rest = if a.waiting.is_some() { 8 } else if a.open { POLL } else if a.follow.settling() { 100 } else if a.cfg.on { GLANCE.as_millis() as u32 } else { u32::MAX };
                MsgWaitForMultipleObjectsEx(None, rest, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                // The time asleep is not a step of an animation.
                last = Instant::now() - Duration::from_millis(8);
            }
        }
    }
}

pub fn main(args: &[String]) {
    match args.iter().map(|a| a.as_str()).collect::<Vec<_>>()[..] {
        #[cfg(feature = "shots")]
        ["--shots", dir] => return shots::run(dir).unwrap(),
        _ => {}
    }
    let _ = std::fs::remove_file(data_dir().join("switch.log"));
    std::panic::set_hook(Box::new(|p| log(&format!("crash: {p}"))));
    if let Err(e) = run() {
        log(&format!("stopped: {e}"));
    }
}
