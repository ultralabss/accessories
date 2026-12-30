//! Keeps the windows of locked programs minimized and asks when somebody opens one. Windows tells
//! about windows from outside (out of context); nothing is put into other programs, they are not
//! stopped and their files are not touched. When this process ends, nothing is locked any more.
use crate::{
    model::{Again, Guard, Seen},
    panel::{Goal, Panel},
    programs,
    store::Store,
    view::What,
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
        Graphics::Dwm::*,
        System::{RemoteDesktop::*, SystemInformation::GetTickCount},
        UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

/// On windows that are locked; the dock shows no preview of them.
pub const MARK: PCWSTR = w!("UltraLocked");

thread_local!(static SEEN: RefCell<Vec<(u32, isize)>> = const { RefCell::new(vec![]) });
unsafe extern "system" fn winevent(_: HWINEVENTHOOK, e: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object == OBJID_WINDOW.0 && child == 0 && !h.is_invalid() {
        SEEN.with_borrow_mut(|s| s.push((e, h.0 as isize)));
    }
}

pub struct Watch {
    guard: Guard,
    store: Store,
    hooks: Vec<HWINEVENTHOOK>,
    /// Process and key of windows that were looked at.
    known: HashMap<isize, (u32, Option<String>)>,
    /// Windows held down, and whether they come back when the program is unlocked.
    held: HashMap<isize, bool>,
    /// Since when a window that is held down has been up all the same.
    up: HashMap<isize, Instant>,
    /// Programs that cannot be held down.
    left: HashSet<String>,
    /// Looks once more, as programs show, name and move their windows bit by bit.
    later: Vec<(Instant, isize)>,
    /// What the panel asks for: key and window.
    asked: Option<(String, isize)>,
    refused: Option<(String, Instant)>,
    held_at: Instant,
    tick: Instant,
    /// When the windows held down are looked at even though Windows has said nothing.
    glance: Instant,
}
const GLANCE: Duration = Duration::from_secs(1);
/// A window that stays up this long, as with administrator rights, is left alone instead of asking for ever.
const STUBBORN: Duration = Duration::from_secs(6);
/// A window that comes to the front this soon after one went down did not get there by the user.
const JOLT: Duration = Duration::from_millis(1200);

impl Watch {
    pub fn new(hwnd: HWND) -> Watch {
        let events = [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZEEND), (EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW), (EVENT_OBJECT_UNCLOAKED, EVENT_OBJECT_UNCLOAKED)];
        let hooks = events.iter().map(|(a, b)| unsafe { SetWinEventHook(*a, *b, None, Some(winevent), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) }).collect();
        if let Err(e) = unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) } {
            crate::log(&format!("no news when Windows is locked: {e}"));
        }
        let mut w = Watch { guard: Guard::default(), store: Store::default(), hooks, known: Default::default(), held: Default::default(), up: Default::default(), left: Default::default(), later: vec![], asked: None, refused: None, held_at: Instant::now(), tick: Instant::now(), glance: Instant::now() };
        w.reload();
        w
    }
    /// Reads what is locked. False when nothing is.
    pub fn reload(&mut self) -> bool {
        self.store = Store::load();
        let on = self.store.active();
        let keys: Vec<String> = self.store.apps.iter().filter(|_| on).map(|a| a.key.clone()).collect();
        let new = self.guard.set(keys.into_iter(), self.store.again);
        self.lock(|k| new.iter().any(|n| n == k));
        let held: Vec<isize> = self.held.keys().copied().collect();
        for h in held {
            if !self.key(HWND(h as _)).is_some_and(|k| self.guard.has(&k)) {
                self.free(h, false);
            }
        }
        on
    }

    fn key(&mut self, h: HWND) -> Option<String> {
        let pid = programs::pid(h);
        // Handles are used again, so the process has to match too.
        if let Some((p, k)) = self.known.get(&(h.0 as isize)) {
            if *p == pid && k.is_some() {
                return k.clone();
            }
        }
        let k = programs::of_window(h).filter(|(k, exe)| programs::never(k, exe).is_none()).map(|k| k.0);
        self.known.insert(h.0 as isize, (pid, k.clone()));
        k
    }
    /// Down with the open windows of these programs, without a question.
    fn lock(&mut self, which: impl Fn(&str) -> bool) {
        for h in programs::windows() {
            if self.key(h).is_some_and(|k| which(&k)) && !unsafe { IsIconic(h) }.as_bool() {
                self.hold(h, false);
            }
        }
    }
    fn hold(&mut self, h: HWND, back: bool) {
        let id = h.0 as isize;
        self.held.insert(id, back || self.held.get(&id) == Some(&true));
        self.held_at = Instant::now();
        unsafe {
            let _ = SetPropW(h, MARK, Some(HANDLE(1 as _)));
            still(h, true);
            // Windows refuses this for programs with administrator rights, but lets their own menu's command through.
            if !ShowWindowAsync(h, SW_MINIMIZE).as_bool() {
                let _ = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
            }
        }
        for ms in [120, 500, 1500] {
            self.later.push((Instant::now() + Duration::from_millis(ms), id));
        }
    }
    fn free(&mut self, id: isize, back: bool) {
        let h = HWND(id as _);
        let was = self.held.remove(&id);
        unsafe {
            let _ = RemovePropW(h, MARK);
            still(h, false);
            if back && was == Some(true) && IsIconic(h).as_bool() && !ShowWindowAsync(h, SW_RESTORE).as_bool() {
                let _ = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(SC_RESTORE as usize), LPARAM(0));
            }
        }
    }

    /// A window that can be seen now.
    fn look(&mut self, h: HWND, panel: &mut Panel) {
        if !programs::is_window(h) || unsafe { IsIconic(h) }.as_bool() {
            return;
        }
        let Some(key) = self.key(h).filter(|k| self.guard.locked(k) && !self.left.contains(k)) else { return };
        let id = h.0 as isize;
        let again = self.held.contains_key(&id);
        if self.up.entry(id).or_insert_with(Instant::now).elapsed() > STUBBORN {
            crate::log("a window cannot be held down, its program is left open");
            if self.asked.take_if(|a| a.0 == key).is_some() {
                panel.end(false);
                panel.outcome = None;
            }
            self.left.insert(key);
            return self.free(id, false);
        }
        // A person is there and has not just said no. What a program opens on its own waits below.
        let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, ..Default::default() };
        let _ = unsafe { GetLastInputInfo(&mut i) };
        let there = unsafe { GetTickCount() }.wrapping_sub(i.dwTime) < 10_000;
        let no = self.refused.as_ref().is_some_and(|(k, t)| *k == key && t.elapsed() < Duration::from_secs(if again { 2 } else { 20 }));
        self.hold(h, true);
        match &self.asked {
            Some((k, _)) if *k == key => panel.front(),
            _ if !there || no => {}
            _ => {
                let Some(app) = self.store.apps.iter().find(|a| a.key == key) else { return };
                // The panel comes on the monitor where the window was.
                if let Err(e) = panel.begin(What::Open(app.name.clone()), Goal::Confirm, &app.source, h) {
                    crate::log(&format!("no panel: {e}"));
                }
                self.asked = Some((key, id));
            }
        }
    }

    /// What happened since the last time. False when nothing is locked any more.
    pub fn step(&mut self, panel: &mut Panel) -> bool {
        for (e, id) in SEEN.with_borrow_mut(std::mem::take) {
            let h = HWND(id as _);
            self.look(h, panel);
            if e == EVENT_OBJECT_SHOW && self.known.get(&id).is_some_and(|k| k.1.is_none()) || e == EVENT_OBJECT_UNCLOAKED {
                self.later.push((Instant::now() + Duration::from_millis(200), id));
            }
            // The user has gone on to something else.
            if e == EVENT_SYSTEM_FOREGROUND && panel.open && !panel.asking() && self.held_at.elapsed() > JOLT && programs::is_window(h) && !self.held.contains_key(&id) {
                panel.end(false);
            }
        }
        let now = Instant::now();
        let due: Vec<isize> = self.later.iter().filter(|l| l.0 <= now).map(|l| l.1).collect();
        self.later.retain(|l| l.0 > now);
        for id in due {
            self.look(HWND(id as _), panel);
            if self.held.contains_key(&id) && !self.later.iter().any(|l| l.1 == id) {
                still(HWND(id as _), false);
            }
        }
        if let Some(right) = panel.outcome.take() {
            if let Some((key, id)) = self.asked.take() {
                if right {
                    self.open(&key, id);
                } else {
                    self.refused = Some((key, now));
                }
            }
            // A reset may have been asked for, or stopped.
            self.store = Store::load();
        }
        if now >= self.glance && !self.held.is_empty() {
            self.glance = now + GLANCE;
            self.up.retain(|h, _| unsafe { IsWindow(Some(HWND(*h as _))).as_bool() && !IsIconic(HWND(*h as _)).as_bool() });
            let up: Vec<isize> = self.held.keys().copied().filter(|h| !unsafe { IsIconic(HWND(*h as _)) }.as_bool()).collect();
            up.into_iter().for_each(|h| self.look(HWND(h as _), panel));
        }
        if now >= self.tick {
            self.tick = now + self.pace();
            self.known.retain(|h, _| unsafe { IsWindow(Some(HWND(*h as _))) }.as_bool());
            self.held.retain(|h, _| unsafe { IsWindow(Some(HWND(*h as _))) }.as_bool());
            if self.guard.unlocked() {
                let seen = self.seen();
                let locked = self.guard.look(now, |k| seen.get(k).copied().unwrap_or(Seen::Closed));
                if !locked.is_empty() {
                    self.mark(&locked);
                }
            }
            if self.store.reset.is_some() && !self.reload() {
                return false;
            }
        }
        true
    }
    /// Minimized windows of a program that has just locked by itself.
    fn mark(&mut self, keys: &[String]) {
        for h in programs::windows() {
            if self.key(h).is_some_and(|k| keys.contains(&k)) {
                let _ = unsafe { SetPropW(h, MARK, Some(HANDLE(1 as _))) };
                self.held.entry(h.0 as isize).or_insert(false);
            }
        }
    }
    fn open(&mut self, key: &str, id: isize) {
        self.guard.unlock(key);
        self.up.clear();
        self.later.clear();
        let all: Vec<isize> = self.held.keys().copied().collect();
        for h in all {
            if self.key(HWND(h as _)).as_deref() == Some(key) {
                self.free(h, true);
            }
        }
        let _ = unsafe { SetForegroundWindow(HWND(id as _)) };
        self.tick = Instant::now() + self.pace();
    }
    /// What the windows of every program look like.
    fn seen(&mut self) -> HashMap<String, Seen> {
        let mut out = HashMap::new();
        for (h, away) in programs::all_windows() {
            if let Some(k) = self.key(h) {
                let s = if away || unsafe { IsIconic(h) }.as_bool() { Seen::Minimized } else { Seen::Open };
                let e = out.entry(k).or_insert(s);
                if s == Seen::Open {
                    *e = s;
                }
            }
        }
        out
    }
    fn pace(&self) -> Duration {
        Duration::from_secs(if self.guard.unlocked() { if self.guard.again == Again::Close { 2 } else { 5 } } else { 30 })
    }
    /// Windows was locked, or the user is gone in another way.
    pub fn lock_all(&mut self) {
        self.guard.lock_all();
        let keys: Vec<String> = self.store.apps.iter().map(|a| a.key.clone()).collect();
        self.lock(|k| keys.iter().any(|n| n == k));
        self.mark(&keys);
    }
    /// Milliseconds until it wants to be looked at again.
    pub fn rest(&self) -> u32 {
        let next = self.later.iter().map(|l| l.0).min();
        let tick = (self.guard.unlocked() || self.store.reset.is_some()).then_some(self.tick);
        let glance = (!self.held.is_empty()).then_some(self.glance);
        next.into_iter().chain(tick).chain(glance).min().map_or(u32::MAX, |t| t.saturating_duration_since(Instant::now()).as_millis() as u32 + 1)
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        for k in self.hooks.drain(..) {
            let _ = unsafe { UnhookWinEvent(k) };
        }
        // Windows stay minimized; a click opens them as always.
        let all: Vec<isize> = self.held.keys().copied().collect();
        all.into_iter().for_each(|h| self.free(h, false));
    }
}

/// Without the movement of Windows, during which the window could be read.
fn still(h: HWND, on: bool) {
    let on = BOOL::from(on);
    let _ = unsafe { DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as _, 4) };
}
