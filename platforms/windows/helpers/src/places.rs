//! Windows go back to their places after the monitors change: one sleeps, is unplugged, or a
//! game switches the resolution. For every arrangement of monitors the last places are noted
//! while it is calm, and put back when the same arrangement returns. Nothing but the place is
//! changed: a window minimized or maximized meanwhile stays so.
use crate::win;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use windows::{
    core::BOOL,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

/// Monitors by name, place and scale.
pub type Screens = Vec<(String, [i32; 4], u32)>;

pub fn screens() -> Screens {
    extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        unsafe {
            let v = &mut *(l.0 as *mut Screens);
            let mut i = MONITORINFOEXW::default();
            i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(m, &mut i as *mut _ as _).as_bool() {
                let (r, mut x, mut y) = (i.monitorInfo.rcMonitor, 0, 0);
                let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
                let n = i.szDevice.iter().position(|c| *c == 0).unwrap_or(i.szDevice.len());
                v.push((String::from_utf16_lossy(&i.szDevice[..n]), [r.left, r.top, r.right, r.bottom], x));
            }
        }
        true.into()
    }
    let mut v: Screens = vec![];
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut v as *mut _ as isize)) };
    v.sort();
    v
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pid: u32,
    rect: RECT,
    /// Where it goes when it is neither minimized nor maximized.
    normal: RECT,
    zoomed: bool,
    iconic: bool,
}

pub fn placement(h: isize) -> Option<WINDOWPLACEMENT> {
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    unsafe { GetWindowPlacement(win::hwnd(h), &mut p) }.ok().map(|_| p)
}
fn place(h: isize) -> Option<Place> {
    Some(Place { pid: win::owner(h).1, rect: win::rect(h)?, normal: placement(h)?.rcNormalPosition, zoomed: win::zoomed(h), iconic: win::iconic(h) })
}

/// What has to be done to a window: the place it returns to later, and the place now.
fn needs(was: &Place, now: &Place) -> (bool, bool) {
    if was.pid != now.pid {
        return (false, false);
    }
    let hidden = now.zoomed || now.iconic;
    (hidden && now.normal != was.normal, !now.iconic && !was.iconic && now.zoomed == was.zoomed && now.rect != was.rect)
}
fn put(h: isize, was: &Place) -> bool {
    let Some(now) = place(h) else { return false };
    let (later, at_once) = needs(was, &now);
    unsafe {
        if later {
            if let Some(mut p) = placement(h) {
                p.flags |= WPF_ASYNCWINDOWPLACEMENT;
                p.showCmd = if now.iconic { SW_SHOWMINNOACTIVE.0 as u32 } else { SW_SHOWNA.0 as u32 };
                p.rcNormalPosition = was.normal;
                let _ = SetWindowPlacement(win::hwnd(h), &p);
            }
        }
        if at_once {
            let r = was.rect;
            let _ = SetWindowPos(win::hwnd(h), None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
    later || at_once
}

/// After the last change Windows still moves windows for a while.
const CALM: Duration = Duration::from_millis(1200);
/// Then it is checked again, since a window that changes its scale also changes its size.
const AGAIN: [Duration; 2] = [Duration::from_millis(1500), Duration::from_millis(3000)];

#[derive(Default)]
pub struct Places {
    now: Screens,
    known: HashMap<Screens, HashMap<isize, Place>>,
    /// When to put the windows back, and how many times it was done.
    due: Option<(Instant, usize)>,
}

impl Places {
    /// Windows said that the monitors changed.
    pub fn changed(&mut self, now: Instant) {
        self.now = screens();
        self.due = Some((now + CALM, 0));
    }
    /// The user moves a window by hand; that counts more.
    pub fn by_hand(&mut self) {
        if self.due.is_some_and(|d| d.1 > 0) {
            self.due = None;
        }
    }
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        self.due.map(|d| d.0.saturating_duration_since(now))
    }
    /// Notes where the windows are, unless something is changing.
    pub fn note(&mut self, now: Instant) {
        let s = screens();
        if s != self.now {
            if self.now.is_empty() {
                self.now = s;
            } else {
                return self.changed(now);
            }
        }
        if self.due.is_some() || self.now.is_empty() {
            return;
        }
        let l = win::programs().into_iter().filter(|h| !win::full(*h)).filter_map(|h| Some((h, place(h)?))).filter(|(_, p)| win::path(p.pid).is_none_or(|p| !win::guarded(&p))).collect();
        // Changes of the monitors arrive as messages, so one may have come in between.
        if screens() == self.now {
            self.known.insert(self.now.clone(), l);
        }
    }
    pub fn step(&mut self, now: Instant) {
        let Some((at, times)) = self.due.filter(|d| now >= d.0) else { return };
        if screens() != self.now {
            return self.changed(now);
        }
        let mut moved = 0;
        if let Some(l) = self.known.get_mut(&self.now) {
            l.retain(|h, _| win::alive(*h));
            moved = l.iter().filter(|(h, p)| !win::full(**h) && put(**h, p)).count();
        }
        if moved > 0 {
            crate::log(&format!("{moved} windows put back"));
        }
        // An arrangement seen for the first time has nothing to return to.
        let known = self.known.contains_key(&self.now);
        self.due = AGAIN.get(times).filter(|_| known).map(|d| (at.max(now) + *d, times + 1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::w;

    const fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }

    #[test]
    fn only_places_change() {
        let was = Place { pid: 1, rect: r(2000, 0, 2500, 400), normal: r(2000, 0, 2500, 400), zoomed: false, iconic: false };
        let moved = Place { rect: r(0, 0, 500, 400), normal: r(0, 0, 500, 400), ..was };
        assert_eq!(needs(&was, &was), (false, false));
        assert_eq!(needs(&was, &moved), (false, true));
        // Minimized or maximized meanwhile: it stays, but opens where it was.
        assert_eq!(needs(&was, &Place { iconic: true, ..moved }), (true, false));
        assert_eq!(needs(&was, &Place { zoomed: true, ..moved }), (true, false));
        // Maximized on the other monitor.
        assert_eq!(needs(&Place { zoomed: true, ..was }, &Place { zoomed: true, ..moved }), (true, true));
        // The number of a window can be used again by another program.
        assert_eq!(needs(&was, &Place { pid: 2, ..moved }), (false, false));
    }

    #[test]
    fn a_real_window_returns() {
        unsafe {
            let h = CreateWindowExW(Default::default(), w!("STATIC"), w!("probe"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 40, 50, 300, 200, None, None, None, None).unwrap();
            let pump = || {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
            };
            pump();
            let (mut p, t, id) = (Places::default(), Instant::now(), h.0 as isize);
            let was = win::rect(id);
            p.note(t);
            assert!(p.known[&p.now].contains_key(&id));
            p.changed(t);
            SetWindowPos(h, None, 300, 300, 200, 100, SWP_NOZORDER).unwrap();
            // Nothing is noted while the monitors change.
            p.note(t);
            p.step(t);
            assert_ne!(win::rect(id), was);
            p.step(t + CALM);
            pump();
            assert_eq!(win::rect(id), was);
            assert!(p.due.is_some());
            p.step(t + CALM + AGAIN[0]);
            p.step(t + CALM + AGAIN[0] + AGAIN[1]);
            assert!(p.due.is_none());
            DestroyWindow(h).unwrap();
        }
    }
}
