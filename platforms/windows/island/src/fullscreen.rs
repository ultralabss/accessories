//! When the parts make room for a game or another program that fills the screen, and what
//! brings them back. Every part asks for itself with the same rule, so they agree without
//! messages between them. Only asks Windows about the foreground window: no hooks, no injection.
//!
//! - The Windows key opens Start. `leave` then minimizes the program, as its icon on the
//!   taskbar would, and with no program in full screen everything is shown again.
//! - Alt with a pointer the game has let go brings back the part it is moved to. Not over
//!   exclusive full screen: nothing of ours would be seen there, only be in the way of clicks.
use std::time::{Duration, Instant};
use windows::{core::{w, PWSTR, PCWSTR}, Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::Threading::*,
    UI::{Accessibility::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
}};

/// How often to ask while the answer is not `Shown`; otherwise once a second is enough.
pub const POLL: Duration = Duration::from_millis(50);
/// A part does not vanish the moment the pointer slips off it.
const LINGER: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum State {
    #[default]
    Shown,
    Hidden,
    /// Out over the full screen program for as long as the pointer stays.
    Called,
}

#[derive(Clone, Copy)]
enum Kind {
    Game,
    Shot,
    Start,
}

#[derive(Default)]
pub struct Watch {
    /// Window that fills the screen.
    game: Option<isize>,
    /// Last window that filled the screen and what it was, so its program is looked up once.
    seen: Option<(isize, Kind)>,
    out: Option<Instant>,
    ready: bool,
    exclusive: Option<bool>,
    /// Program that was in full screen when Start opened.
    leaving: Option<isize>,
}

impl Watch {
    /// `zone` is the part up to the edge of the screen, `hold` keeps it out while something
    /// of it is open.
    pub fn check(&mut self, monitor: RECT, zone: RECT, hold: bool) -> State {
        let front = unsafe { GetForegroundWindow() };
        let id = front.0 as isize;
        let game = if front.is_invalid() {
            // Between two windows there is none for a moment, or for long once the game has ended.
            self.game.filter(|g| fills(HWND(*g as _), monitor))
        } else if fills(front, monitor) {
            if self.seen.is_none_or(|t| t.0 != id) {
                self.seen = Some((id, if crate::snap::tool_in_front() { Kind::Shot } else if start(front) { Kind::Start } else { Kind::Game }));
            }
            match self.seen {
                // A screenshot shows what was there before it.
                Some((_, Kind::Shot)) => self.game,
                Some((_, Kind::Start)) => None,
                _ => Some(id),
            }
        } else if unsafe { MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST) != MonitorFromRect(&monitor, MONITOR_DEFAULTTONEAREST) } {
            // Work on another monitor leaves the game where it is.
            self.game.filter(|g| fills(HWND(*g as _), monitor))
        } else {
            None
        };
        if game.is_none() && self.game.is_some() && start(front) {
            self.leaving = self.game;
        }
        let (alt, at) = if game.is_some() { (unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } < 0, pointer()) } else { (false, None) };
        // Asked only when it matters, and again for every use, as a game can change it any time.
        let exclusive = game.is_some_and(|g| (alt || self.out.is_some()) && exclusive(g));
        if alt && self.exclusive != Some(exclusive) {
            self.exclusive = Some(exclusive);
            crate::log(if exclusive { "exclusive full screen, Alt does nothing" } else { "full screen window, Alt works" });
        }
        self.ready = alt && at.is_some() && !exclusive;
        let inside = at.is_some_and(|p| p.x >= zone.left && p.x < zone.right && p.y >= zone.top && p.y < zone.bottom);
        self.step(game, exclusive, alt, inside, hold, Instant::now())
    }

    /// To be called after `check` while the setting is on: the Windows key ends the full screen.
    /// Harmless when another part has already done it.
    pub fn leave(&mut self, monitor: RECT) {
        if let Some(h) = self.leaving.take().map(|h| HWND(h as _)).filter(|h| fills(*h, monitor)) {
            // Without waiting for the program, and Start keeps the keyboard.
            let _ = unsafe { ShowWindowAsync(h, SW_SHOWMINNOACTIVE) };
        }
    }

    /// Alt is held over a program in full screen and the pointer is free: something may be called.
    #[allow(dead_code)]
    pub fn ready(&self) -> bool {
        self.ready
    }

    /// The program that fills the screen.
    #[allow(dead_code)]
    pub fn program(&self) -> Option<isize> {
        self.game
    }

    fn step(&mut self, game: Option<isize>, exclusive: bool, alt: bool, inside: bool, hold: bool, now: Instant) -> State {
        let Some(g) = game else {
            (self.game, self.out) = (None, None);
            return State::Shown;
        };
        if self.game != Some(g) {
            (self.game, self.out) = (Some(g), None);
        }
        if exclusive {
            self.out = None;
        } else if inside && alt || self.out.is_some_and(|_| inside || hold) {
            self.out = Some(now + LINGER);
        }
        if self.out.is_some_and(|t| now < t) {
            State::Called
        } else {
            self.out = None;
            State::Hidden
        }
    }
}

thread_local! {
    /// Another window came to the front, or the one there began or ceased to cover its monitor.
    static CHANGED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static COVERS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// Tells of the change at once: a video in a browser goes to full screen without another window
/// coming to the front. Windows reports it from outside (out of context), nothing is loaded into
/// the program, and only its one thread is listened to, as the whole system would report every
/// movement of the mouse.
#[allow(dead_code)]
#[derive(Default)]
pub struct Follow {
    front: HWINEVENTHOOK,
    moves: Option<(u32, HWINEVENTHOOK)>,
    until: Option<Instant>,
}
#[allow(dead_code)]
impl Follow {
    /// To be asked in every round of the loop. `Some(true)` when something has just changed,
    /// `Some(false)` shortly after, as some programs change their style after their size.
    pub fn look(&mut self, now: Instant) -> Option<bool> {
        unsafe {
            if self.front.is_invalid() {
                self.front = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(changed), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
            }
            let mut pid = 0;
            let front = GetForegroundWindow();
            let tid = GetWindowThreadProcessId(front, Some(&mut pid));
            if tid != 0 && pid != GetCurrentProcessId() && self.moves.is_none_or(|m| m.0 != tid) {
                if let Some((_, k)) = self.moves.take() {
                    if !k.is_invalid() {
                        let _ = UnhookWinEvent(k);
                    }
                }
                // A program that does not say who it is, is left alone as well.
                let hook = if path(front).is_none_or(|p| guarded(&p)) { Default::default() } else {
                    // Wine knows no hooks for a single thread.
                    [tid, 0].into_iter().map(|t| SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(changed), pid, t, WINEVENT_OUTOFCONTEXT)).find(|k| !k.is_invalid()).unwrap_or_default()
                };
                self.moves = Some((tid, hook));
            }
        }
        if CHANGED.take() {
            self.until = Some(now + SETTLE);
            return Some(true);
        }
        self.until = self.until.filter(|t| now < *t);
        self.until.map(|_| false)
    }
    /// The change is so recent that it is worth asking again soon.
    pub fn settling(&self) -> bool {
        self.until.is_some()
    }
}
const SETTLE: Duration = Duration::from_millis(400);

extern "system" fn changed(_: HWINEVENTHOOK, e: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 || child != 0 || e != EVENT_SYSTEM_FOREGROUND && h != unsafe { GetForegroundWindow() } {
        return;
    }
    let (mut r, mut m) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
    let ok = unsafe { GetWindowRect(h, &mut r).is_ok() && GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() };
    let covers = ok && covers(r, m.rcMonitor);
    if COVERS.replace(covers) != covers || e == EVENT_SYSTEM_FOREGROUND {
        CHANGED.set(true);
    }
}
fn covers(r: RECT, m: RECT) -> bool {
    r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
}

/// Property of the bar's window with the program over which its picture did not reach the screen.
const UNSEEN: PCWSTR = w!("UltraUnseenOver");
const BAR: PCWSTR = w!("UltraBarInput");

/// Whether a program has the screen for itself, so that no other window is visible.
fn exclusive(game: isize) -> bool {
    unsafe {
        SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN)
            // What the bar has found out for itself, should Windows not say so.
            || FindWindowW(BAR, None).is_ok_and(|b| GetPropW(b, UNSEEN).0 as isize == game)
    }
}
/// Remembers that for all parts, until the program is no longer in full screen.
#[allow(dead_code)]
pub fn set_unseen(bar: HWND, game: Option<isize>) {
    unsafe {
        match game {
            Some(g) => drop(SetPropW(bar, UNSEEN, Some(HANDLE(g as _)))),
            None => drop(RemovePropW(bar, UNSEEN)),
        }
    }
}

/// The pointer, unless a game has hidden it or holds it in place.
fn pointer() -> Option<POINT> {
    unsafe {
        let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        GetCursorInfo(&mut c).ok()?;
        let mut r = RECT::default();
        GetClipCursor(&mut r).ok()?;
        (c.flags.0 & CURSOR_SHOWING.0 != 0 && r.right - r.left > 64 && r.bottom - r.top > 64).then_some(c.ptScreenPos)
    }
}

fn fills(h: HWND, m: RECT) -> bool {
    unsafe {
        let mut r = RECT::default();
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || GetWindowRect(h, &mut r).is_err() {
            return false;
        }
        if !covers(r, m) {
            return false;
        }
        // Maximized with a title bar is an ordinary window, even where no strip is reserved.
        if GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 && IsZoomed(h).as_bool() {
            return false;
        }
        let (mut pid, mut cloaked) = (0, 0u32);
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        let mut b = [0u16; 64];
        let n = GetClassNameW(h, &mut b).max(0) as usize;
        pid != GetCurrentProcessId() && cloaked == 0 && !shell(&String::from_utf16_lossy(&b[..n]))
    }
}

/// Desktop, taskbar, Start, search, task view, the Alt+Tab list and our screenshots also fill the screen.
fn shell(class: &str) -> bool {
    matches!(class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame" | "TaskSwitcherWnd" | "ForegroundStaging" | "UltraShot" | "UltraSwitch")
}

/// Start, which may hand the keyboard to search at once; that has another name in Windows 10.
pub fn start(h: HWND) -> bool {
    path(h).is_some_and(|p| ["\\startmenuexperiencehost.exe", "\\searchhost.exe", "\\searchapp.exe"].iter().any(|t| p.ends_with(t)))
}
/// The games of Riot come with an anticheat in the kernel; not even their windows are listened to.
fn guarded(path: &str) -> bool {
    ["\\riot games\\", "\\riot vanguard\\", "valorant"].iter().any(|t| path.contains(t))
}
/// The same for a window, also one that does not fill the screen.
#[allow(dead_code)]
pub fn guarded_window(h: HWND) -> bool {
    path(h).is_some_and(|p| guarded(&p))
}
/// Program of a window, in lower case.
fn path(h: HWND) -> Option<String> {
    unsafe {
        let mut b = [0u16; 512];
        let (mut pid, mut n) = (0, 512);
        GetWindowThreadProcessId(h, Some(&mut pid));
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        ok.then(|| String::from_utf16_lossy(&b[..n as usize]).to_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use super::{State::*, *};

    #[test]
    fn listens_to_all_but_guarded_games() {
        assert!(guarded(r"c:\riot games\valorant\live\shootergame\binaries\win64\valorant-win64-shipping.exe") && !guarded(r"c:\program files\opera\opera.exe"));
        let m = RECT { left: 0, top: 0, right: 3440, bottom: 1440 };
        assert!(covers(m, m) && covers(RECT { left: -8, top: -8, right: 3448, bottom: 1448 }, m) && !covers(RECT { bottom: 1385, ..m }, m));
    }

    #[test]
    fn makes_room_and_comes_back() {
        let (mut w, t) = (Watch::default(), Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        assert_eq!(w.step(None, false, false, true, false, at(0)), Shown);
        // A game starts right under the pointer.
        assert_eq!(w.step(Some(1), false, false, true, false, at(50)), Hidden);
        // Alt alone, or the pointer alone, is not enough.
        assert_eq!(w.step(Some(1), false, true, false, false, at(100)), Hidden);
        assert_eq!(w.step(Some(1), false, false, true, false, at(150)), Hidden);
        // Together they are, and the part stays for the pointer without Alt.
        assert_eq!(w.step(Some(1), false, true, true, false, at(200)), Called);
        assert_eq!(w.step(Some(1), false, false, true, false, at(5000)), Called);
        assert_eq!(w.step(Some(1), false, false, false, false, at(5300)), Called);
        assert_eq!(w.step(Some(1), false, false, false, true, at(5350)), Called);
        assert_eq!(w.step(Some(1), false, false, false, false, at(5800)), Hidden);
        assert_eq!(w.step(Some(1), false, false, true, false, at(5850)), Hidden);
        // Clicking the game in the dock brings it back without the dock in the way.
        assert_eq!(w.step(None, false, false, true, false, at(6000)), Shown);
        assert_eq!(w.step(Some(1), false, false, true, false, at(6050)), Hidden);
        // Another program in full screen puts away what was called.
        assert_eq!(w.step(Some(1), false, true, true, false, at(6100)), Called);
        assert_eq!(w.step(Some(2), false, false, true, false, at(6150)), Hidden);
        // In exclusive full screen Alt does nothing, and what is out goes at once.
        assert_eq!(w.step(Some(2), false, true, true, false, at(6200)), Called);
        assert_eq!(w.step(Some(2), true, true, true, true, at(6250)), Hidden);
        assert_eq!(w.step(Some(2), true, true, true, false, at(6300)), Hidden);
    }
}
