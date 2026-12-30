//! A menu like the one of the Mac at the top left: the logo of Windows, the name of the program
//! in front and its menus. `README.md` tells which program gets which menu.
//!
//! It is a process of its own beside the bar. Reading other programs' menus can take long or go
//! wrong, which is then none of the bar's business, and a process can read the desktop behind
//! its glass in one place only.
mod built;
mod front;
mod line;
mod list;
mod quit;
mod read;
#[cfg(feature = "shots")]
pub mod shots;

use crate::{
    apps::{self, Apps},
    bar::{fg, LINE},
    block, capture,
    config::{self, Config},
    controls::Feels,
    draw::*,
    fullscreen::{self, State},
    height, pointer, snap,
    surface::{Shape, Surface},
    width, Screen,
};
use built::{Do, Of, Power, Row};
use front::Front;
use line::{Line, Spot};
use list::{Body, Bubble, Hit, Quit};
use read::{Ask, Say, Title};
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    process::Child,
    sync::{mpsc::Sender, Mutex, OnceLock},
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Dwm::DwmFlush,
        Security::{Authentication::Identity::*, *},
        System::{LibraryLoader::GetModuleHandleW, Ole::OleInitialize, Power::*, Shutdown::*, Threading::*},
        UI::{Accessibility::*, Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

/// Class of the window that takes the mouse over the line. Its property tells the bar where the
/// line ends, in pixels of the screen; 0 while there is none.
pub const CLASS: PCWSTR = w!("UltraAppMenu");
const END: PCWSTR = w!("UltraAccessories.AppMenu");

const WM_BACK: u32 = WM_APP + 1;
const WM_SAID: u32 = WM_APP + 2;
const WM_PROCS: u32 = WM_APP + 3;

// ---- In the bar ----

static PREFIX: OnceLock<Vec<String>> = OnceLock::new();
static CHILD: Mutex<(Option<Child>, u32)> = Mutex::new((None, 0));
/// `prefix` are the arguments with which the running program gets to `crate::main` again.
pub fn prepare(prefix: &[&str]) {
    let _ = PREFIX.set(prefix.iter().map(|s| s.to_string()).collect());
}
/// Called once a second: starts the process when it is wanted. It ends by itself, with the bar or
/// when the settings say so. After three crashes it stays away until the next start.
pub fn keep(on: bool) {
    let (child, crashes) = &mut *CHILD.lock().unwrap();
    if let Some(c) = child {
        match c.try_wait() {
            Ok(None) => return,
            Ok(Some(s)) if !s.success() => {
                *crashes += 1;
                crate::log(&format!("the app menu ended, {s}"));
            }
            _ => {}
        }
        *child = None;
    }
    let Some(prefix) = PREFIX.get().filter(|_| on && *crashes < 3) else { return };
    let r = std::env::current_exe().and_then(|e| std::process::Command::new(e).args(prefix).args(["--menu", &std::process::id().to_string()]).spawn());
    match r {
        Ok(c) => *child = Some(c),
        Err(e) => {
            *crashes += 1;
            crate::log(&format!("app menu: {e}"));
        }
    }
}

// ---- In its own process ----

enum Event {
    /// 0 line, 1 menu, 2 the bubble beside it.
    Input(usize, u32, WPARAM, LPARAM),
    Front,
    Island,
    Shot,
}
thread_local! {
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
    static INPUTS: RefCell<Vec<isize>> = const { RefCell::new(vec![]) };
}
fn push(e: Event) {
    EVENTS.with_borrow_mut(|q| q.push_back(e));
}
extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(n) = INPUTS.with_borrow(|i| i.iter().position(|i| *i == h.0 as isize)) {
        match m {
            WM_CHAR | WM_KEYDOWN | WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEWHEEL | WM_DISPLAYCHANGE | WM_DPICHANGED | WM_BACK..=WM_PROCS => {
                push(Event::Input(n, m, w, l));
                return LRESULT(0);
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as _),
            WM_SETCURSOR => return pointer::answer(),
            WM_INPUT if snap::is_shot(l) => push(Event::Shot),
            _ if m == snap::message() => push(Event::Shot),
            WM_CLOSE => {
                unsafe { PostQuitMessage(0) };
                return LRESULT(0);
            }
            _ if n == 0 && m == config::changed_message() => push(Event::Input(n, m, w, l)),
            _ => {}
        }
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}
extern "system" fn winevent(_: HWINEVENTHOOK, e: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    if e == EVENT_OBJECT_LOCATIONCHANGE {
        if object == OBJID_WINDOW.0 && !h.is_invalid() {
            push(Event::Island);
        }
    } else {
        push(Event::Front);
    }
}

/// Room for a menu under any title with another one beside it, in dips.
const ROOM: (f32, f32) = (1300.0, 720.0);
/// Between a menu and the one beside it.
const BESIDE: f32 = 6.0;

struct Names {
    line: Line,
    name: String,
    titles: Vec<String>,
}

struct App {
    cfg: Config,
    sk: bool,
    screen: Screen,
    line: Surface,
    line_in: HWND,
    menu: Bubble,
    side: Bubble,

    apps: Apps,
    front: Front,
    titles: Vec<(String, Of)>,
    /// Titles of programs as they were read last, to show them at once.
    known: HashMap<String, Vec<Title>>,
    /// The program in front may have changed; look then.
    look_at: Option<Instant>,
    /// Its titles are being read; until then the old ones would be wrong.
    until: Option<Instant>,

    now: Names,
    old: Option<Names>,
    fade: f32,
    len: Spring,
    show: Spring,
    feels: Feels<Spot>,
    /// Where the pointer is in the line.
    over: Option<f32>,

    open: Option<Spot>,
    /// A menu of the program that is being read, and whether it goes beside the menu.
    asked: Option<(isize, usize, bool)>,
    /// Row of the menu whose submenu is open, and one that the pointer has come to.
    of: Option<usize>,
    next: Option<(Option<usize>, Instant)>,
    /// Submenus open in the bubble beside, the last one shows.
    levels: Vec<(String, Vec<Row>)>,
    quit: Quit,
    /// What was in front before the filter got the keyboard, and half of a sign that needs two.
    before: Option<HWND>,
    wide: Option<u16>,
    pressed: bool,

    reader: Sender<Ask>,
    said: read::Slot,
    procs: Sender<quit::Order>,
    listed: quit::Slot,

    island: Option<(isize, HWINEVENTHOOK)>,
    hook: HWINEVENTHOOK,
    watch: fullscreen::Watch,
    room: State,
    watched: Instant,
    slow: Instant,
    last: Instant,
    screen_at: Option<Instant>,
    exposed: Option<Instant>,
    reduced: bool,
    up: bool,
    /// Switched off in the settings: goes away and ends.
    leaving: bool,
}

/// Keys as a person would press them.
fn press(combo: &[VIRTUAL_KEY]) {
    let key = |k: VIRTUAL_KEY, up: bool| {
        // Without this mark the arrows count as those of the number pad.
        let far = [VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_HOME, VK_END, VK_DELETE].contains(&k);
        let mut f = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
        if far {
            f |= KEYEVENTF_EXTENDEDKEY;
        }
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, wScan: unsafe { MapVirtualKeyW(k.0 as u32, MAPVK_VK_TO_VSC) } as u16, dwFlags: f, ..Default::default() } } }
    };
    let all: Vec<INPUT> = combo.iter().map(|k| key(*k, false)).chain(combo.iter().rev().map(|k| key(*k, true))).collect();
    unsafe { SendInput(&all, size_of::<INPUT>() as i32) };
}

/// The name of the person, as on the sign-in screen where Windows knows it.
fn user() -> String {
    let (mut b, mut n) = ([0u16; 256], 256);
    let ok = unsafe { GetUserNameExW(NameDisplay, Some(PWSTR(b.as_mut_ptr())), &mut n) };
    let s = if ok { String::from_utf16_lossy(&b[..(n as usize).min(b.len())]) } else { String::new() };
    let s = s.trim().to_string();
    if s.is_empty() { std::env::var("USERNAME").unwrap_or_default() } else { s }
}

fn shutdown_right() {
    unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t).is_err() {
            return;
        }
        let mut p = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
        p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
        if LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut p.Privileges[0].Luid).is_ok() {
            let _ = AdjustTokenPrivileges(t, false, Some(&p), 0, None, None);
        }
        let _ = CloseHandle(t);
    }
}
fn power(p: Power, owner: HWND) {
    crate::log(&format!("app menu: {p:?}"));
    shutdown_right();
    let owner = owner.0 as isize;
    std::thread::spawn(move || unsafe {
        let done = match p {
            Power::Lock => LockWorkStation(),
            // Programs are asked, so one with unsaved work can still stop it.
            Power::Restart => ExitWindowsEx(EWX_REBOOT, SHTDN_REASON_FLAG_PLANNED),
            Power::Off => ExitWindowsEx(EWX_POWEROFF | EWX_HYBRID_SHUTDOWN, SHTDN_REASON_FLAG_PLANNED),
            Power::LogOut => ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_FLAG_PLANNED),
            Power::Sleep => {
                // The movement of the hand after the click would wake it again.
                std::thread::sleep(Duration::from_millis(600));
                let mut c = SYSTEM_POWER_CAPABILITIES::default();
                if GetPwrCapabilities(&mut c) && !c.SystemS3 {
                    // Newer notebooks sleep whenever the screen is off.
                    PostMessageW(Some(HWND(owner as _)), WM_SYSCOMMAND, WPARAM(SC_MONITORPOWER as usize), LPARAM(2))
                } else if SetSuspendState(false, false, false) {
                    Ok(())
                } else {
                    Err(Error::from_thread())
                }
            }
        };
        if let Err(e) = done {
            crate::log(&format!("app menu: {p:?}: {e}"));
        }
    });
}

impl App {
    fn new(w: [HWND; 6]) -> Result<App> {
        let cfg = Config::load();
        crate::set_language(&cfg.lang);
        let sk = crate::slovak();
        let mut anim = BOOL(1);
        let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anim as *mut _ as _), Default::default()) };
        let (said, listed) = (read::Slot::default(), quit::Slot::default());
        let now = Instant::now();
        let none = || Names { line: line::layout(0.0, &[], 0.0), name: String::new(), titles: vec![] };
        let mut a = App {
            sk,
            screen: Screen::read(),
            line: Surface::new(w[0]),
            line_in: w[1],
            menu: Bubble::new(w[2], w[3]),
            side: Bubble::new(w[4], w[5]),
            apps: Apps::none(),
            front: Front::default(),
            titles: vec![],
            known: HashMap::new(),
            look_at: Some(now),
            until: None,
            now: none(),
            old: None,
            fade: 1.0,
            len: Spring::at(44.0),
            show: Spring::at(0.0),
            feels: Default::default(),
            over: None,
            open: None,
            asked: None,
            of: None,
            next: None,
            levels: vec![],
            quit: Quit::new(sk),
            before: None,
            wide: None,
            pressed: false,
            reader: read::start(w[1], WM_SAID, said.clone()),
            said,
            procs: quit::start(w[1], WM_PROCS, listed.clone()),
            listed,
            island: None,
            hook: unsafe { SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(winevent), 0, 0, WINEVENT_OUTOFCONTEXT) },
            watch: Default::default(),
            room: State::Shown,
            watched: now,
            slow: now,
            last: now,
            screen_at: None,
            exposed: None,
            reduced: !anim.as_bool(),
            up: false,
            leaving: false,
            cfg,
        };
        a.accent();
        a.arrange()?;
        a.follow_island();
        a.style();
        Ok(a)
    }

    fn accent(&mut self) {
        #[cfg(feature = "shots")]
        if let Some(c) = std::env::var("ULTRA_TEST_ACCENT").ok().and_then(|v| u32::from_str_radix(&v, 16).ok()) {
            return set_accent([(c >> 16) as u8, (c >> 8) as u8, c as u8]);
        }
        if let Some(c) = crate::status::accent() {
            set_accent(c);
        }
    }
    fn hidden(&self) -> bool {
        self.leaving || self.cfg.fullscreen_hide && self.room != State::Shown
    }
    fn top(&self) -> f32 {
        if self.cfg.attached { 0.0 } else { crate::TOP }
    }

    // --- windows

    fn arrange(&mut self) -> Result<()> {
        let s = self.screen;
        // The line ends before the middle, where the island is.
        let area = |w: f32, h: f32| RECT { right: s.m.left + ((w * s.s).ceil() as i32).min(width(s.m)), bottom: s.m.top + ((h * s.s).ceil() as i32).min(height(s.m)), ..s.m };
        self.line.place(area(s.w() / 2.0, crate::TOP + LINE + 24.0), s.s)?;
        self.menu.surface.place(area(ROOM.0, ROOM.1), s.s)?;
        self.side.surface.place(area(ROOM.0, ROOM.1), s.s)?;
        self.relayout(false);
        Ok(())
    }
    fn surfaces(&mut self) -> [&mut Surface; 3] {
        [&mut self.line, &mut self.menu.surface, &mut self.side.surface]
    }
    /// Glass reads the desktop, so its own windows must be left out of the picture.
    fn style(&mut self) {
        self.exposed = None;
        capture::stop();
        let mode = capture::affinity(self.cfg.glass);
        let ok = self.surfaces().into_iter().all(|s| unsafe { SetWindowDisplayAffinity(s.hwnd, mode) }.is_ok()) || !capture::hides();
        if !self.cfg.glass {
            self.surfaces().into_iter().for_each(|s| s.light.to = 0.0);
        } else if self.room != State::Shown {
            // Reading a moving game back would hold up both of us.
            if !self.hidden() {
                self.surfaces().into_iter().for_each(|s| s.plain());
            }
        } else if ok {
            let _ = unsafe { DwmFlush() };
            self.mask();
            capture::start(self.line_in, WM_BACK, vec![(self.line.area, self.line.slot.clone()), (self.menu.surface.area, self.menu.surface.slot.clone())]);
        }
        self.surfaces().into_iter().for_each(|s| s.dirty = true);
    }
    fn mask(&self) {
        capture::set_active(self.up as u32 | (self.menu.visible() as u32) << 1);
    }
    fn background(&mut self, n: usize) {
        if n == 0 {
            let r = self.rect();
            self.line.take_near(r);
            return;
        }
        // Both lie in one place.
        let px = self.menu.surface.slot.lock().unwrap().clone();
        *self.side.surface.slot.lock().unwrap() = px;
        for b in [&mut self.menu, &mut self.side] {
            let r = b.target();
            b.surface.take_near(r);
            if b.show.x < 0.3 {
                b.surface.light = Spring::at(b.surface.light.to);
            }
        }
    }

    // --- the line

    /// The glass of the line, in dips of its window.
    fn rect(&self) -> [f32; 4] {
        [crate::TOP, self.top(), self.len.x, LINE]
    }
    /// How far to the right it may go. An island that has made room for a window keeps its place,
    /// so that nothing moves when it comes out again.
    fn limit(&self) -> f32 {
        let mut r = RECT::default();
        let island = self.island.is_some_and(|i| unsafe { GetWindowRect(HWND(i.0 as _), &mut r).is_ok() } && width(r) > 1);
        let mid = self.screen.w() / 2.0;
        if island { ((r.left - self.screen.m.left) as f32 / self.screen.s).min(mid) - crate::GAP } else { mid - crate::HALF }
    }
    /// `fresh`: another program, so the texts change into each other.
    fn relayout(&mut self, fresh: bool) {
        let Some(ink) = &self.line.ink else { return };
        let titles: Vec<String> = self.titles.iter().map(|t| t.0.clone()).collect();
        let w: Vec<f32> = titles.iter().map(|t| ink.g.text_width(t, 12.5, 500)).collect();
        let line = line::layout(ink.g.text_width(&self.front.name, 13.0, 700), &w, self.limit() - crate::TOP);
        if line == self.now.line && titles == self.now.titles && self.front.name == self.now.name {
            return;
        }
        let new = Names { line, name: self.front.name.clone(), titles };
        let old = std::mem::replace(&mut self.now, new);
        if fresh && !self.reduced {
            (self.old, self.fade) = (Some(old), 0.0);
        }
        self.len.aim(self.now.line.len, 2.0);
        self.line.dirty = true;
        self.tell();
        self.place_input();
    }
    /// Tells the bar where its own icons have to stop.
    fn tell(&self) {
        let end = if self.hidden() { 0 } else { self.screen.m.left + ((crate::TOP + self.now.line.len) * self.screen.s).ceil() as i32 };
        let _ = unsafe { SetPropW(self.line_in, END, Some(HANDLE(end as isize as _))) };
    }
    /// Up to the corner of the screen, so that nobody has to aim.
    fn place_input(&self) {
        #[cfg(feature = "shots")]
        if std::env::var_os("ULTRA_NO_INPUT").is_some() {
            return;
        }
        unsafe {
            if self.hidden() {
                let _ = ShowWindow(self.line_in, SW_HIDE);
                return;
            }
            let (s, m) = (self.screen.s, self.screen.m);
            let _ = SetWindowPos(self.line_in, Some(HWND_TOPMOST), m.left, m.top, ((crate::TOP + self.now.line.len) * s) as i32, ((self.top() + LINE) * s) as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }
    fn follow_island(&mut self) {
        let want = unsafe { FindWindowW(w!("UltraIslandInput"), None) }.ok().map(|h| h.0 as isize);
        if self.island.map(|i| i.0) != want {
            unsafe {
                if let Some((_, k)) = self.island.take() {
                    let _ = UnhookWinEvent(k);
                }
                if let Some(h) = want {
                    let mut pid = 0;
                    let tid = GetWindowThreadProcessId(HWND(h as _), Some(&mut pid));
                    self.island = Some((h, SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(winevent), pid, tid, WINEVENT_OUTOFCONTEXT)));
                }
            }
        }
        self.relayout(false);
    }

    // --- the program in front

    fn look(&mut self) {
        self.look_at = None;
        self.apps.refresh();
        let h = unsafe { GetForegroundWindow() };
        let Some(new) = Front::of(h, &self.apps, self.sk) else { return };
        let same = new.hwnd == self.front.hwnd && new.name == self.front.name;
        if same || new.hwnd == 0 {
            self.front = new;
            return;
        }
        // The menu belongs to what was there before.
        if self.open.is_some_and(|o| o != Spot::Logo) {
            self.close();
        }
        self.asked = None;
        let known = self.known.get(&new.exe).cloned();
        let read = new.may_read() && !new.exe.is_empty();
        self.front = new;
        if read {
            let _ = self.reader.send(Ask::Titles(self.front.hwnd, self.front.exe.clone(), self.front.automation()));
        }
        match known {
            Some(t) => self.set_titles(&t, true),
            None if read => {
                self.titles.clear();
                self.until = Some(Instant::now() + Duration::from_millis(350));
                self.relayout(true);
            }
            None => self.set_titles(&[], true),
        }
    }
    /// The program's own titles and our Window, or only ours if it has none.
    fn set_titles(&mut self, theirs: &[Title], fresh: bool) {
        self.until = None;
        let new = if theirs.is_empty() {
            built::titles(self.front.kind, self.sk)
        } else {
            let mut v: Vec<(String, Of)> = theirs.iter().map(|(s, i, menu)| (s.clone(), Of::Theirs(*i, *menu))).collect();
            if !theirs.iter().any(|t| built::is_window(&t.0)) {
                v.push((built::title(Of::Window, self.sk).into(), Of::Window));
            }
            v
        };
        if new != self.titles {
            self.titles = new;
            self.relayout(fresh);
        }
    }
    fn hear(&mut self) {
        let said = std::mem::take(&mut *self.said.lock().unwrap());
        for s in said {
            match s {
                Say::Titles(h, t) if h == self.front.hwnd => {
                    if t.is_empty() { self.known.remove(&self.front.exe) } else { self.known.insert(self.front.exe.clone(), t.clone()) };
                    if self.open.is_none() || self.titles.is_empty() {
                        self.set_titles(&t, false);
                    }
                }
                Say::Rows(h, i, rows) => {
                    let Some((_, _, beside)) = self.asked.filter(|a| (a.0, a.1) == (h, i)) else { continue };
                    self.asked = None;
                    match rows {
                        Some(r) if beside => self.fill_side(r),
                        Some(r) => self.fill(r),
                        None => {
                            // Not this program then. It gets our own menus from now on.
                            self.known.remove(&self.front.exe);
                            self.close();
                            self.set_titles(&[], true);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // --- menus

    /// The rows of a title; `None` while the program is asked.
    fn rows_of(&mut self, n: usize, beside: bool) -> Option<Vec<Row>> {
        let from = self.titles.get(n)?.1;
        if let Of::Theirs(i, _) = from {
            self.asked = Some((self.front.hwnd, i, beside));
            let _ = self.reader.send(Ask::Open(self.front.hwnd, i));
            return None;
        }
        Some(built::menu(from, &self.front, self.sk))
    }
    fn open(&mut self, spot: Spot) {
        self.close_side();
        self.asked = None;
        self.open = Some(spot);
        self.line.dirty = true;
        // Titles of windows change all the time.
        self.apps.refresh();
        if let Some(a) = self.apps.list.iter().find(|a| a.windows.contains(&self.front.hwnd)) {
            self.front.windows = a.windows.iter().take(9).copied().collect();
        }
        let rows = match spot {
            Spot::Logo => {
                let frozen = self.apps.list.iter().filter(|a| a.windows.iter().any(|w| unsafe { IsHungAppWindow(HWND(*w as _)) }.as_bool())).count();
                Some(built::system(&user(), frozen, self.sk))
            }
            Spot::Name => Some(built::app(&self.front, self.sk)),
            Spot::More => Some(self.titles.iter().enumerate().skip(self.now.line.hidden()).map(|(n, t)| Row::new(&t.0, Do::Title(n))).collect()),
            Spot::Title(n) => {
                if let Some((s, Of::Theirs(i, false))) = self.titles.get(n).cloned() {
                    // A button in their menu bar, without a menu.
                    self.close();
                    let _ = self.reader.send(Ask::Choose(self.front.hwnd, vec![i], s));
                    return;
                }
                self.rows_of(n, false)
            }
        };
        if let Some(r) = rows {
            self.fill(r);
        }
    }
    fn fill(&mut self, rows: Vec<Row>) {
        let Some((x, _)) = self.open.and_then(|o| self.now.line.place(o)) else { return };
        self.menu.open_at(Body::Menu(rows), &self.quit, (crate::TOP + x, self.top() + LINE + 6.0), None);
        self.mask();
    }
    fn beside(&mut self, body: Body) {
        let Some(n) = self.of else { return };
        let r = self.menu.target();
        let at = (r[0] + r[2] + BESIDE, self.menu.row_top(n) - 7.0);
        self.side.open_at(body, &self.quit, at, Some(r[0] - BESIDE));
    }
    fn fill_side(&mut self, rows: Vec<Row>) {
        self.levels = vec![(String::new(), rows)];
        self.lay();
    }
    /// Shows the last level; a deeper one starts with the way back.
    fn lay(&mut self) {
        let Some((name, rows)) = self.levels.last() else { return };
        let mut rows = rows.clone();
        if self.levels.len() > 1 {
            rows.splice(0..0, [Row::new(&format!("\u{2039}  {name}"), Do::Never), Row::line()]);
        }
        self.beside(Body::Menu(rows));
    }
    /// Opens what belongs to a row beside the menu.
    fn open_row(&mut self, n: usize) {
        if self.of == Some(n) {
            return;
        }
        let Some(row) = self.menu.rows().get(n).cloned() else { return };
        let quit = self.of.is_some() && self.side.body == Body::Quit;
        if quit {
            self.leave_quit();
        }
        self.asked = None;
        (self.of, self.menu.keep) = (Some(n), Some(n));
        self.menu.surface.dirty = true;
        match row.act {
            Do::Quit => {
                self.quit = Quit::new(self.sk);
                let _ = self.procs.send(quit::Order::Watch(true));
                self.beside(Body::Quit);
            }
            Do::Title(t) => match self.rows_of(t, true) {
                Some(r) => self.fill_side(r),
                None => self.side.close(),
            },
            _ => self.fill_side(row.sub),
        }
    }
    fn leave_quit(&mut self) {
        let _ = self.procs.send(quit::Order::Watch(false));
        self.typing(false);
    }
    fn close_side(&mut self) {
        if self.side.open() && self.side.body == Body::Quit {
            self.leave_quit();
        }
        (self.of, self.next, self.menu.keep) = (None, None, None);
        self.levels.clear();
        self.side.close();
    }
    fn close(&mut self) {
        self.close_side();
        (self.open, self.asked) = (None, None);
        self.menu.close();
        self.line.dirty = true;
    }
    /// The filter takes the keyboard and gives it back.
    fn typing(&mut self, on: bool) {
        if on == self.quit.typing {
            return;
        }
        self.quit.typing = on;
        self.side.surface.dirty = true;
        unsafe {
            if on {
                self.before = Some(GetForegroundWindow());
                let _ = SetForegroundWindow(self.side.input);
                let _ = SetFocus(Some(self.side.input));
            } else if let Some(h) = self.before.take() {
                if GetForegroundWindow() == self.side.input {
                    let _ = SetForegroundWindow(h);
                }
            }
        }
    }

    fn do_it(&mut self, act: Do, text: &str) {
        match act {
            Do::None | Do::Quit | Do::Title(_) => return,
            Do::Ask(p) => {
                self.close_side();
                return self.fill(built::sure(p, self.sk));
            }
            Do::Never => return self.open(Spot::Logo),
            _ => {}
        }
        self.close();
        let f = self.front.clone();
        let h = HWND(f.hwnd as _);
        let ours = |a: &apps::App| a.windows.contains(&f.hwnd);
        let all = || if f.windows.is_empty() { vec![f.hwnd] } else { f.windows.clone() };
        match act {
            Do::Keys(list) => unsafe {
                let from = GetForegroundWindow();
                if front::pid_of(from.0 as isize) != f.pid && f.kind != front::Kind::Desk {
                    let _ = SetForegroundWindow(h);
                    std::thread::sleep(Duration::from_millis(40));
                    // Never into another program.
                    if front::pid_of(GetForegroundWindow().0 as isize) != f.pid {
                        return;
                    }
                }
                list.iter().for_each(|c| press(c));
            },
            Do::Open(s) => apps::open(&s),
            Do::Settings => {
                let exe = std::env::current_exe().unwrap_or_default();
                // The common program has the settings inside, the standalone one lies next to them.
                let near = exe.with_file_name("UltraSettings.exe");
                let r = if near.exists() { std::process::Command::new(near).spawn() } else { std::process::Command::new(exe).arg("--settings").spawn() };
                if let Err(e) = r {
                    crate::log(&format!("settings window: {e}"));
                }
            }
            Do::Power(p) => power(p, self.line_in),
            Do::New => apps::open(&f.open),
            Do::Where => {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", f.exe)).spawn();
            }
            Do::Hide => all().into_iter().for_each(apps::minimize),
            Do::HideOthers => self.apps.list.iter().filter(|a| f.kind == front::Kind::Desk || !ours(a)).flat_map(|a| a.windows.clone()).filter(|w| !unsafe { IsIconic(HWND(*w as _)) }.as_bool()).for_each(apps::minimize),
            Do::CloseAll => all().into_iter().for_each(apps::close),
            Do::CloseOne => apps::close(f.hwnd),
            Do::Minimize => apps::show(h, SW_MINIMIZE),
            Do::Zoom => apps::show(h, if f.zoomed() { SW_RESTORE } else { SW_MAXIMIZE }),
            Do::Half(left) => self.half(h, left),
            Do::Show(w) => apps::activate(w),
            Do::Theirs(way) => {
                let _ = self.reader.send(Ask::Choose(f.hwnd, way, text.into()));
            }
            _ => {}
        }
    }
    fn half(&self, h: HWND, left: bool) {
        unsafe {
            if IsZoomed(h).as_bool() || IsIconic(h).as_bool() {
                apps::show(h, SW_RESTORE);
                std::thread::sleep(Duration::from_millis(60));
            }
            let mut m = Screen::at(POINT::default()).m;
            let (mut r, f) = (RECT::default(), block::frame(h));
            let _ = GetWindowRect(h, &mut r);
            let mid = POINT { x: (f.left + f.right) / 2, y: (f.top + f.bottom) / 2 };
            let on = Screen::at(mid).m;
            if width(on) > 0 {
                m = on;
            }
            let to = block::work(m);
            let half = width(to) / 2;
            let x = if left { to.left } else { to.right - half };
            // The invisible borders reach over the edge.
            let _ = SetWindowPos(h, None, x - (f.left - r.left), to.top - (f.top - r.top), half + width(r) - width(f), height(to) + height(r) - height(f), SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }

    // --- input

    fn input(&mut self, n: usize, m: u32, w: WPARAM, l: LPARAM) -> Result<()> {
        match m {
            WM_BACK => self.background(w.0),
            WM_SAID => self.hear(),
            WM_PROCS => {
                if let Some(v) = self.listed.lock().unwrap().take() {
                    let inside = self.side.inside;
                    self.quit.take(v, inside);
                    self.side.refit(&self.quit);
                }
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED => self.screen_at = Some(Instant::now() + Duration::from_millis(400)),
            _ if m == config::changed_message() => self.reload()?,
            WM_CHAR | WM_KEYDOWN if n == 2 && self.quit.typing => self.key(m, w),
            WM_MOUSEWHEEL => {
                let d = (w.0 >> 16) as i16 as f32 / 120.0 * 62.0;
                [&mut self.menu, &mut self.side][(n == 2) as usize].wheel(d);
            }
            WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONUP => self.mouse(n, m, l),
            _ => {}
        }
        Ok(())
    }
    fn mouse(&mut self, n: usize, m: u32, l: LPARAM) {
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        if m == WM_MOUSELEAVE {
            if n == 0 { self.over = None } else { [&mut self.menu, &mut self.side][n - 1].inside = false }
        } else {
            let h = [self.line_in, self.menu.input, self.side.input][n];
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, ..Default::default() };
            let _ = unsafe { TrackMouseEvent(&mut t) };
            let (x, y) = (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
            if n == 0 {
                self.over = Some(x as f32 / self.screen.s - crate::TOP);
            } else {
                // The place at the time of the message; the pointer itself may be further by now.
                let mut r = RECT::default();
                let _ = unsafe { GetWindowRect(h, &mut r) };
                [&mut self.menu, &mut self.side][n - 1].point(POINT { x: r.left + x, y: r.top + y });
            }
        }
        [&mut self.line, &mut self.menu.surface, &mut self.side.surface][n].dirty = true;
        let spot = self.over.filter(|_| n == 0).and_then(|x| self.now.line.at(x));
        let hot = [&self.menu, &self.side][(n == 2) as usize].hot(&self.quit).map(|h| h.0).filter(|_| n > 0);
        match m {
            WM_MOUSEMOVE if self.open.is_some() && spot.is_some() && spot != self.open => self.open(spot.unwrap()),
            WM_LBUTTONDOWN => {
                if n == 0 {
                    // A second click closes it, but only when the button comes up on it again.
                    self.pressed = self.open.is_some() && spot == self.open;
                    if let Some(s) = spot.filter(|_| !self.pressed) {
                        self.open(s);
                    }
                } else if n == 2 {
                    if let Some(h) = hot {
                        self.side.feels.down(h);
                    }
                    if self.side.body == Body::Quit {
                        self.typing(hot == Some(Hit::Field));
                        if hot == Some(Hit::Field) {
                            let Some(i) = &self.side.surface.ink else { return };
                            let to = self.quit.field.letter(i, self.side.pointer.0 - 12.0, self.side.target()[2] - 24.0);
                            self.quit.field.go(to, false);
                        }
                    }
                }
            }
            WM_LBUTTONUP => {
                self.side.feels.up();
                if n == 0 && std::mem::take(&mut self.pressed) {
                    self.close();
                } else if let Some(h) = hot {
                    self.pick(n == 2, h);
                }
            }
            _ => {}
        }
        let hand = spot.is_some() || hot.is_some_and(|h| !matches!(h, Hit::Proc(_)));
        pointer::shape(if hot == Some(Hit::Field) { IDC_IBEAM } else if hand { IDC_HAND } else { IDC_ARROW });
    }
    fn pick(&mut self, beside: bool, h: Hit) {
        match h {
            Hit::Row(n) => {
                let Some(row) = (if beside { &self.side } else { &self.menu }).rows().get(n).cloned() else { return };
                if !row.opens() {
                    if beside && row.act == Do::Never {
                        self.levels.pop();
                        return self.lay();
                    }
                    self.do_it(row.act, &row.text);
                } else if beside {
                    self.levels.push((row.text, row.sub));
                    self.lay();
                } else {
                    self.open_row(n);
                }
            }
            Hit::Tab(p) => {
                self.quit.tab(p);
                self.side.top();
                self.side.refit(&self.quit);
            }
            Hit::Kill(k) => self.quit.ask(Some(k)),
            Hit::No(_) => self.quit.ask(None),
            Hit::Yes(k) => {
                if let Some(p) = self.quit.end(k) {
                    let _ = self.procs.send(quit::Order::Kill(p));
                }
            }
            Hit::Field | Hit::Proc(_) => {}
        }
    }
    fn key(&mut self, m: u32, w: WPARAM) {
        let was = self.quit.field.string();
        if m == WM_CHAR {
            let u = w.0 as u16;
            match (self.wide.take(), u) {
                (_, 0xd800..=0xdbff) => self.wide = Some(u),
                (Some(h), 0xdc00..=0xdfff) => self.quit.field.insert(&String::from_utf16_lossy(&[h, u])),
                // Shortcuts arrive as control characters.
                (_, 0..=0x1f | 0x7f) => {}
                _ => self.quit.field.insert(&String::from_utf16_lossy(&[u])),
            }
        } else {
            let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
            // The right Alt of our keyboards counts as Ctrl with Alt.
            self.quit.field.key(self.side.input, VIRTUAL_KEY(w.0 as u16), down(VK_CONTROL) && !down(VK_MENU), down(VK_SHIFT));
        }
        if self.quit.field.string() != was {
            self.quit.again();
            self.side.top();
            self.side.refit(&self.quit);
        }
        self.side.surface.dirty = true;
    }

    fn reload(&mut self) -> Result<()> {
        let new = Config::load();
        let old = std::mem::replace(&mut self.cfg, new);
        if old == self.cfg {
            return Ok(());
        }
        crate::set_language(&self.cfg.lang);
        self.sk = crate::slovak();
        if old.accent != self.cfg.accent {
            self.accent();
        }
        let gone = !(self.cfg.bar && self.cfg.app_menu);
        if gone != self.leaving {
            self.leaving = gone;
            self.visibility();
        }
        if old.lang != self.cfg.lang {
            self.close();
            self.front = Front::default();
            self.look();
        }
        if old.attached != self.cfg.attached {
            self.close();
            self.place_input();
        }
        if (old.glass, old.fullscreen_hide) != (self.cfg.glass, self.cfg.fullscreen_hide) {
            self.style();
        }
        self.surfaces().into_iter().for_each(|s| s.dirty = true);
        Ok(())
    }
    fn visibility(&mut self) {
        if self.hidden() {
            self.close();
        }
        self.show.aim(!self.hidden() as u8 as f32, 2.0);
        self.line.dirty = true;
        self.place_input();
        self.tell();
    }

    // --- animation

    /// Submenus follow the pointer.
    fn follow(&mut self, now: Instant) -> Option<Duration> {
        let over = self.menu.hot(&self.quit).and_then(|h| if let Hit::Row(n) = h.0 { Some(n) } else { None })?;
        let next = self.menu.rows().get(over)?.opens().then_some(over);
        if next == self.of {
            self.next = None;
            return None;
        }
        let since = self.next.filter(|s| s.0 == next).map_or(now, |s| s.1);
        self.next = Some((next, since));
        // The way into an open submenu may lead over other rows, and what is typed is not lost for that.
        let pause = Duration::from_millis(match (self.of, self.quit.typing) {
            (Some(_), true) => 700,
            (Some(_), _) => 220,
            _ => 90,
        });
        if let Some(left) = pause.checked_sub(now - since).filter(|d| !d.is_zero()) {
            return Some(left);
        }
        match next {
            Some(n) => self.open_row(n),
            None => self.close_side(),
        }
        None
    }
    /// A click anywhere else or Esc closes the menu.
    fn outside(&mut self) {
        let [left, right, escape] = crate::pressed();
        if !left && !right && !escape {
            return;
        }
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let h = unsafe { WindowFromPoint(p) };
        if escape || ![self.line_in, self.menu.input, self.side.input].contains(&h) {
            self.close();
        }
    }

    fn tick(&mut self) -> Result<Duration> {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.05);
        self.last = now;
        let mut wait = Duration::from_millis(1000);
        if now - self.slow >= Duration::from_secs(1) {
            self.slow = now;
            self.accent();
            self.follow_island();
            // Another part, or a program, may have got in front without a word.
            self.look();
        }
        if self.look_at.is_some_and(|t| now >= t) {
            self.look();
        }
        if self.until.is_some_and(|t| now >= t) {
            self.set_titles(&[], false);
        }
        let poll = if self.room == State::Shown { Duration::from_secs(1) } else { fullscreen::POLL };
        if now - self.watched >= poll {
            self.watched = now;
            let room = self.watch.check(self.screen.m, RECT::default(), false);
            if room != self.room {
                self.room = room;
                self.visibility();
                self.style();
            }
        }
        if self.screen_at.is_some_and(|t| now >= t) {
            let new = Screen::read();
            if self.room != State::Shown {
                self.screen_at = Some(now + Duration::from_millis(500));
            } else {
                self.screen_at = None;
                if new != self.screen {
                    self.close();
                    self.screen = new;
                    self.arrange()?;
                    self.place_input();
                    self.style();
                }
            }
        }
        if self.exposed.is_some_and(|t| now >= t) {
            self.style();
        }
        if self.open.is_some() {
            self.outside();
            wait = Duration::from_millis(40);
            if let Some(d) = self.follow(now) {
                wait = wait.min(d);
            }
        } else if self.show.to < 1.0 && !self.hidden() && self.look_at.is_none() {
            self.visibility();
        }

        // --- movement
        let r = self.reduced;
        let hot = self.over.and_then(|x| self.now.line.at(x));
        let mut moving = [self.feels.step(dt, r, self.now.line.cells.iter().map(|c| (c.0, false)), hot), false, false];
        if r {
            for s in [&mut self.len, &mut self.show, &mut self.line.light] {
                moving[0] |= s.x != s.to;
                *s = Spring::at(s.to);
            }
            (self.fade, self.old) = (1.0, None);
        } else {
            moving[0] |= self.len.step(dt, 260.0, 29.0, 0.05);
            moving[0] |= self.show.step(dt, 210.0, 25.0, 0.003);
            moving[0] |= self.line.light.step(dt, 120.0, 22.0, 0.004);
            if self.fade < 1.0 {
                self.fade = (self.fade + dt / 0.26).min(1.0);
                moving[0] = true;
            } else {
                self.old = None;
            }
        }
        moving[1] = self.menu.step(dt, r, &mut self.quit);
        moving[2] = self.side.step(dt, r, &mut self.quit);
        if let Some(d) = self.quit.wait().filter(|_| self.side.open()) {
            wait = wait.min(d);
            self.side.surface.dirty = true;
        }

        // --- pictures
        let up = self.show.x > 0.01 || self.show.to > 0.0;
        if up != self.up {
            self.up = up;
            let _ = unsafe { ShowWindow(self.line.hwnd, if up { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
        }
        if self.leaving && !up {
            unsafe { PostQuitMessage(0) };
        }
        self.menu.show_window();
        self.side.show_window();
        self.mask();
        let on = [self.up, self.menu.visible(), self.side.visible()];
        for s in self.surfaces() {
            if let Some(d) = s.settle() {
                wait = wait.min(d);
            }
        }
        let dirty = self.surfaces().map(|s| s.dirty);
        let draw: Vec<usize> = (0..3).filter(|i| on[*i] && (moving[*i] || dirty[*i])).collect();
        for (k, i) in draw.iter().enumerate() {
            // Only the last one waits for the display.
            if let Err(e) = self.draw(*i, k + 1 == draw.len()) {
                crate::log(&format!("app menu, render {i}: {e}, restarting graphics"));
                std::thread::sleep(Duration::from_millis(300));
                for s in self.surfaces() {
                    s.build()?;
                }
                self.style();
                return Ok(Duration::ZERO);
            }
            self.surfaces()[*i].dirty = false;
        }
        if (0..3).any(|i| on[i] && moving[i]) {
            return Ok(Duration::from_millis(4).saturating_sub(now.elapsed()));
        }
        for t in [self.look_at, self.until, self.screen_at, self.exposed].into_iter().flatten() {
            wait = wait.min(t.saturating_duration_since(now) + Duration::from_millis(1));
        }
        Ok(wait.min(poll))
    }

    fn draw(&self, n: usize, sync: bool) -> Result<()> {
        let glass = self.cfg.glass as u8 as f32;
        if n > 0 {
            return [&self.menu, &self.side][n - 1].draw(&self.quit, glass, sync);
        }
        let r = self.rect();
        // Comes from the upper edge.
        let k = 0.6 + 0.4 * self.show.x;
        let v = View::around(k, (r[0] + 30.0, 0.0));
        let shape = Shape { rect: [v.x + r[0] * k, v.y + r[1] * k, r[2] * k, r[3] * k], r: LINE / 2.0 * k, attached: self.cfg.attached, alpha: self.show.x, tint: 0.35 };
        self.line.frame(shape, glass, sync, |i, light| {
            i.view(v);
            let c = fg(light);
            use windows::Win32::Graphics::Direct2D::{Common::D2D_RECT_F, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};
            unsafe { i.g.d2d.PushAxisAlignedClip(&D2D_RECT_F { left: r[0], top: r[1], right: r[0] + r[2] - 2.0, bottom: r[1] + r[3] }, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
            let mut new = self.fade;
            let mut logo = self.show.x;
            if let Some(o) = &self.old {
                o.line.draw(i, r[1], r[0], &o.name, &o.titles, &Default::default(), None, c, (1.0 - new / 0.45).max(0.0) * self.show.x, logo);
                (new, logo) = (((new - 0.35) / 0.65).max(0.0), 0.0);
            }
            self.now.line.draw(i, r[1], r[0], &self.now.name, &self.now.titles, &self.feels, self.open, c, new * self.show.x, logo);
            unsafe { i.g.d2d.PopAxisAlignedClip() };
        })
    }
}

fn run(parent: u32) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        DisableProcessWindowsGhosting();
        OleInitialize(None)?;
        let inst = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        // Its pictures and menus are found by the class of the line only.
        let glass = w!("UltraAppMenuGlass");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst.into(), lpszClassName: glass, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        let base = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED;
        let mut style = base | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP;
        if cfg!(feature = "shots") {
            // Wine shows neither layered nor composed Direct3D windows.
            style &= !WS_EX_NOREDIRECTIONBITMAP;
            if std::env::var_os("ULTRA_TEST_CLICKS").is_none() {
                style &= !WS_EX_LAYERED;
            }
        }
        let mut w = [HWND::default(); 6];
        for (n, name) in [w!("Ultra App Menu"), w!("Ultra App Menu List"), w!("Ultra App Menu Side")].into_iter().enumerate() {
            let render = CreateWindowExW(style, glass, name, WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)?;
            let input = CreateWindowExW(base, if n == 0 { CLASS } else { glass }, name, WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)?;
            let _ = SetLayeredWindowAttributes(render, COLORREF(0), 255, LWA_ALPHA);
            SetLayeredWindowAttributes(input, COLORREF(0), 1, LWA_ALPHA)?;
            INPUTS.with_borrow_mut(|i| i.push(input.0 as isize));
            (w[n * 2], w[n * 2 + 1]) = (render, input);
        }
        let line = w[1].0 as isize;
        // It lives exactly as long as the bar.
        let bar = OpenProcess(PROCESS_SYNCHRONIZE, false, parent)?.0 as isize;
        std::thread::spawn(move || {
            WaitForSingleObject(HANDLE(bar as _), INFINITE);
            let _ = PostMessageW(Some(HWND(line as _)), WM_CLOSE, WPARAM(0), LPARAM(0));
        });
        let _ = snap::listen(w[1]);
        let mut app = App::new(w)?;
        let result = (|| -> Result<()> {
            loop {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_QUIT {
                        return Ok(());
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                while let Some(e) = EVENTS.with_borrow_mut(|e| e.pop_front()) {
                    match e {
                        Event::Input(n, m, w, l) => app.input(n, m, w, l)?,
                        // Windows passes through several on its way to the next one.
                        Event::Front => app.look_at = Some(Instant::now() + Duration::from_millis(30)),
                        Event::Island => app.relayout(false),
                        Event::Shot => {
                            if capture::hides() && app.cfg.glass && !app.hidden() {
                                capture::stop();
                                app.surfaces().into_iter().for_each(|s| drop(SetWindowDisplayAffinity(s.hwnd, WDA_NONE)));
                                app.exposed = Some(Instant::now() + Duration::from_secs_f32(snap::SECONDS));
                            }
                        }
                    }
                }
                let wait = app.tick()?;
                if !wait.is_zero() {
                    MsgWaitForMultipleObjectsEx(None, wait.as_millis() as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                }
            }
        })();
        capture::stop();
        let _ = UnhookWinEvent(app.hook);
        let _ = RemovePropW(app.line_in, END);
        result
    }
}
pub fn main(parent: u32) {
    std::panic::set_hook(Box::new(|p| crate::log(&format!("app menu, crash: {p}"))));
    if let Err(e) = run(parent) {
        crate::log(&format!("app menu stopped: {e}"));
        std::process::exit(1);
    }
}
