//! A click beside the dock or on the empty desktop clears the desktop. The next one there or on the
//! dock, Esc, and going to any program bring every window back, that program on top. Windows itself
//! minimizes and restores them, so none can get lost if we end meanwhile; `fly.rs` shows them
//! leave and come.
use crate::{apps, fly::{self, Fly}};
use std::time::{Duration, Instant};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

#[derive(Clone, Copy)]
struct Gone {
    h: isize,
    rect: RECT,
    zoomed: bool,
    /// The free part of its monitor then.
    work: RECT,
}

#[derive(Default)]
pub struct Away {
    /// Front window first.
    gone: Vec<Gone>,
    monitor: isize,
    since: Option<Instant>,
    /// Windows still there after the first request get one more, the other way.
    again: bool,
    /// Program to end up on top.
    top: Option<isize>,
    /// Start or our search was open just now, so an Esc was meant for it.
    other: Option<Instant>,
    /// Places and order are checked once the windows are back, at most a few times.
    back: Option<(Vec<Gone>, Instant, u32)>,
    /// The pictures on their way, and when they are to go after the windows are back.
    fly: Option<Fly>,
    land: Option<Instant>,
}

extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
    let v = unsafe { &mut *(l.0 as *mut Vec<isize>) };
    if apps::is_app(h) {
        v.push(h.0 as isize);
    }
    true.into()
}
fn iconic(h: isize) -> bool {
    unsafe { IsIconic(HWND(h as _)).as_bool() }
}
fn alive(h: isize) -> bool {
    unsafe { IsWindow(Some(HWND(h as _))).as_bool() }
}
fn place(h: isize) -> RECT {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(HWND(h as _), &mut r) };
    r
}

fn work(h: isize) -> RECT {
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(MonitorFromWindow(HWND(h as _), MONITOR_DEFAULTTONEAREST), &mut m) };
    m.rcWork
}

fn topmost(h: HWND) -> bool {
    unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
}

/// Whether Esc was pressed, and whether it only ended a menu or the renaming of an icon, or
/// belongs to Start or search, which close themselves with it.
fn escaped() -> (bool, bool) {
    unsafe {
        let esc = GetAsyncKeyState(VK_ESCAPE.0 as i32) != 0;
        let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        if GetGUIThreadInfo(0, &mut i).is_err() {
            return (esc, false);
        }
        let class = |h| {
            let mut b = [0u16; 64];
            let n = GetClassNameW(h, &mut b).max(0) as usize;
            String::from_utf16_lossy(&b[..n])
        };
        let menu = i.flags.0 & (GUI_INMENUMODE | GUI_POPUPMENUMODE).0 != 0;
        (esc, menu || class(i.hwndFocus) == "Edit" || ["Windows.UI.Core.CoreWindow", "UltraSearch", "UltraSwitch"].contains(&class(i.hwndActive).as_str()))
    }
}

impl Away {
    pub fn active(&self) -> bool {
        self.since.is_some()
    }

    /// Clears the monitor. The desktop gets the keyboard, so clicks there change nothing.
    /// `flying`: with the movement to the edges.
    pub fn send(&mut self, monitor: RECT, flying: bool) {
        let mut all: Vec<isize> = vec![];
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize));
            let here = MonitorFromRect(&monitor, MONITOR_DEFAULTTOPRIMARY);
            all.retain(|h| !iconic(*h) && MonitorFromWindow(HWND(*h as _), MONITOR_DEFAULTTONEAREST) == here);
            (self.back, self.land, self.fly) = (None, None, None);
            self.monitor = here.0 as isize;
            self.gone = all.iter().map(|h| Gone { h: *h, rect: place(*h), zoomed: IsZoomed(HWND(*h as _)).as_bool(), work: work(*h) }).collect();
            if self.gone.is_empty() {
                return;
            }
            if let Ok(d) = FindWindowW(w!("Progman"), None) {
                let _ = SetForegroundWindow(d);
            }
            if flying {
                let list: Vec<isize> = self.gone.iter().map(|g| g.h).collect();
                match Fly::new(&list, monitor) {
                    Ok(mut f) => {
                        f.out(list);
                        self.fly = Some(f);
                    }
                    Err(e) => crate::log(&format!("windows cannot fly: {e}")),
                }
            }
            if self.fly.is_none() {
                for g in self.gone.iter().rev() {
                    apps::show(HWND(g.h as _), SW_SHOWMINNOACTIVE);
                }
            }
        }
        // Forgets an Esc from before.
        let _ = unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) };
        (self.since, self.again) = (Some(Instant::now()), true);
    }

    pub fn bring_back(&mut self, top: Option<isize>) {
        // Called back at once, some may not even have left.
        let early = self.fly.is_some() && self.since.is_some_and(|t| t.elapsed() < Duration::from_millis(500));
        (self.since, self.top) = (None, top);
        let list: Vec<Gone> = self.gone.drain(..).filter(|g| alive(g.h) && (early || iconic(g.h))).collect();
        let how = |g: &Gone| if g.zoomed { SW_SHOWMAXIMIZED } else { SW_SHOWNOACTIVATE };
        let mut wait = Duration::from_millis(300);
        if let Some(f) = &mut self.fly {
            f.back(list.iter().map(|g| (g.h, how(g))).collect(), top.filter(|t| !iconic(*t)));
            wait = fly::HOME;
        } else {
            for g in list.iter().rev() {
                apps::show(HWND(g.h as _), how(g));
            }
        }
        self.back = Some((list, Instant::now() + wait, 0));
    }
    /// Everything back in place before we end.
    pub fn end(&mut self) {
        self.fly = None;
        if self.active() {
            self.bring_back(None);
        } else if let Some((list, ..)) = self.back.take() {
            for g in list.iter().rev().filter(|g| alive(g.h) && iconic(g.h)) {
                apps::show(HWND(g.h as _), if g.zoomed { SW_SHOWMAXIMIZED } else { SW_SHOWNOACTIVATE });
            }
        }
    }

    /// Time until the next `step`, if something is under way.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        let key = self.since.map(|_| Duration::from_millis(50));
        self.back.as_ref().map(|b| b.1).or(self.land).map(|t| t.saturating_duration_since(now) + Duration::from_millis(1)).or(key)
    }

    pub fn step(&mut self, now: Instant) {
        if self.land.is_some_and(|t| now >= t) {
            (self.land, self.fly) = (None, None);
        }
        if let Some(t) = self.since {
            self.gone.retain(|g| alive(g.h));
            if self.again && now - t > Duration::from_millis(400) {
                self.again = false;
                for g in self.gone.iter().filter(|g| !iconic(g.h)) {
                    crate::log(&format!("stays in front of the desktop: {}", apps::program(g.h)));
                    apps::ask(HWND(g.h as _), SW_MINIMIZE);
                }
            }
            let front = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) };
            // Minimizing takes a moment, in which the old window may still be in front.
            // They may close before we look, so what was open at the last look counts as well.
            let (esc, theirs) = escaped();
            if theirs {
                self.other = Some(now);
            }
            let theirs = self.other.is_some_and(|t| now - t < Duration::from_millis(250));
            let settled = now - t > Duration::from_millis(700);
            if self.gone.is_empty() {
                (self.since, self.fly) = (None, None);
            } else if settled && apps::is_app(front) && !iconic(front.0 as isize) && self.monitor == unsafe { MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST) }.0 as isize {
                self.bring_back(Some(front.0 as isize));
            } else if esc && !theirs {
                self.bring_back(None);
            }
        }
        let Some((list, at, tries)) = &mut self.back else { return };
        if now < *at {
            return;
        }
        list.retain(|g| alive(g.h));
        if list.iter().any(|g| iconic(g.h)) && *tries < 12 {
            (*at, *tries) = (now + Duration::from_millis(60), *tries + 1);
            return;
        }
        list.retain(|g| !iconic(g.h));
        // They come back in any order, each at its own pace.
        let first = self.top.take().filter(|h| alive(*h)).or(list.first().map(|g| g.h));
        let mut above = None;
        if let Some(h) = first {
            apps::activate(h);
            above = Some(HWND(h as _)).filter(|h| !topmost(*h));
        }
        for g in list.iter() {
            unsafe {
                let h = HWND(g.h as _);
                let r = g.rect;
                // Windows puts a maximized one back over the whole free part, also where it had made
                // room for the title bar of `../frames`.
                if place(g.h) != r && (!g.zoomed || (IsZoomed(h).as_bool() && work(g.h) == g.work)) {
                    let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
                }
                // One that always stays on top must not pull the others up with it.
                if topmost(h) || first == Some(g.h) {
                    continue;
                }
                if let Some(a) = above {
                    let _ = SetWindowPos(h, Some(a), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
                }
                above = Some(h);
            }
        }
        self.back = None;
        self.land = self.fly.as_ref().map(|f| {
            f.placed();
            now + fly::CLEAR
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{atomic::{AtomicU32, Ordering::Relaxed}, mpsc};

    static MINIMIZED: AtomicU32 = AtomicU32::new(0);
    static PAINTED: AtomicU32 = AtomicU32::new(0);

    /// A program that needs its time to paint.
    extern "system" fn program(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe {
            match m {
                WM_PAINT => {
                    PAINTED.fetch_add(1, Relaxed);
                    let mut p = PAINTSTRUCT::default();
                    let dc = BeginPaint(h, &mut p);
                    std::thread::sleep(Duration::from_millis(12));
                    for i in 0..20 {
                        let _ = TextOutW(dc, 10, i * 22, &[b'a' as u16 + i as u16; 50]);
                    }
                    let _ = EndPaint(h, &p);
                    return LRESULT(0);
                }
                WM_SIZE if w.0 == SIZE_MINIMIZED as usize => drop(MINIMIZED.fetch_add(1, Relaxed)),
                _ => {}
            }
            DefWindowProcW(h, m, w, l)
        }
    }
    fn open(n: i32) -> isize {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || unsafe {
            let class = WNDCLASSW { lpfnWndProc: Some(program), lpszClassName: w!("TestProgram"), hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0), ..Default::default() };
            RegisterClassW(&class);
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), class.lpszClassName, w!("Program"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 40 + n * 45, 30 + n * 30, 520, 380, None, None, None, None).unwrap();
            tx.send(h.0 as isize).unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                DispatchMessageW(&m);
            }
        });
        rx.recv().unwrap()
    }
    fn pump() {
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&m) };
        }
    }

    /// Needs a desktop with its compositor, so only on a real Windows: `-- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn the_desktop_again_and_again() {
        fly::tests::classes();
        let all: Vec<isize> = (0..8).map(open).collect();
        let m = RECT { left: 0, top: 0, right: unsafe { GetSystemMetrics(SM_CXSCREEN) }, bottom: unsafe { GetSystemMetrics(SM_CYSCREEN) } };
        std::thread::sleep(Duration::from_millis(800));
        let before: Vec<RECT> = all.iter().map(|h| place(*h)).collect();
        for pause in [200u64, 500, 900, 1500] {
            let mut a = Away::default();
            (MINIMIZED.store(0, Relaxed), PAINTED.store(0, Relaxed));
            let (mut late, mut call, mut still, mut lost) = (vec![], Duration::ZERO, vec![], 0);
            for _ in 0..12 {
                let out = !a.active();
                let t = Instant::now();
                if out { a.send(m, true) } else { a.bring_back(None) }
                call = call.max(t.elapsed());
                lost += a.fly.is_none() as i32;
                // When the pictures turn, and the longest they stand although they have a way to go.
                let (mut first, mut last, mut since, mut worst) = (None, a.fly.as_ref().map_or(0.0, |f| f.far()), t, Duration::ZERO);
                while t.elapsed() < Duration::from_millis(pause) {
                    let s = Instant::now();
                    a.step(s);
                    pump();
                    call = call.max(s.elapsed());
                    if let Some(f) = a.fly.as_ref().map(|f| f.far()) {
                        if f != last {
                            if first.is_none() && (f > last) == out {
                                first = Some(t.elapsed());
                            } else if first.is_some() {
                                worst = worst.max(since.elapsed());
                            }
                            (last, since) = (f, Instant::now());
                        }
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                late.push(first.map_or(-1, |f| f.as_millis() as i32));
                still.push(worst.as_millis() as i32);
            }
            println!("every {pause} ms: {lost} without a flight, turned after {late:?} ms, longest stand {still:?} ms, slowest call {call:?}, minimized {} times, painted {} times", MINIMIZED.load(Relaxed), PAINTED.load(Relaxed));
            if a.active() {
                a.bring_back(None);
            }
            let t = Instant::now();
            while t.elapsed() < Duration::from_secs(4) {
                a.step(Instant::now());
                pump();
                std::thread::sleep(Duration::from_millis(5));
            }
            let after: Vec<RECT> = all.iter().map(|h| place(*h)).collect();
            assert!(all.iter().all(|h| !iconic(*h)) && a.fly.is_none(), "somebody stayed away");
            assert_eq!(before, after);
        }
    }
}
