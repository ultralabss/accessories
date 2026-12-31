//! Whether a window of a program lies under the island, which then makes room for it, and the
//! pointer that waits at the very top of the screen to call the island back.
use std::time::{Duration, Instant};
use windows::{core::{w, BOOL}, Win32::{
    Foundation::*,
    Graphics::Dwm::*,
    UI::WindowsAndMessaging::*,
}};

/// How long the pointer has to stay at the edge; a click on a tab there is over sooner.
const STAY: Duration = Duration::from_millis(500);

/// Whether any window reaches into the area.
pub fn covered(area: RECT) -> bool {
    struct Look {
        area: RECT,
        found: bool,
    }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let look = unsafe { &mut *(l.0 as *mut Look) };
        look.found = counts(h) && unsafe { bounds(h) }.is_some_and(|r| meets(r, look.area));
        (!look.found).into()
    }
    let mut l = Look { area, found: false };
    // It reports an error when it is stopped early.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut l as *mut _ as _)) };
    l.found
}

fn meets(a: RECT, b: RECT) -> bool {
    a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
}

/// What people know as a window: with a frame, even when the program draws its own over it.
/// Pictures that programs keep over the whole screen, as recorders and games do, have none.
fn counts(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return false;
        }
        let (style, ex) = (GetWindowLongW(h, GWL_STYLE) as u32, GetWindowLongW(h, GWL_EXSTYLE) as u32);
        if !framed(style, ex) {
            return false;
        }
        // Windows of other desktops and sleeping apps are there, but not seen.
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        cloaked == 0
    }
}
fn framed(style: u32, ex: u32) -> bool {
    (style & WS_CAPTION.0 == WS_CAPTION.0 || style & WS_THICKFRAME.0 != 0) && ex & (WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0) == 0
}

/// The seen part of a window; its size also counts invisible borders.
unsafe fn bounds(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() || r.right <= r.left {
            GetWindowRect(h, &mut r).ok()?;
        }
    }
    (r.right > r.left && r.bottom > r.top).then_some(r)
}

/// The pointer at the top edge.
/// A window has to stay under the island for this long before it makes room. Windows that come
/// back from the desktop stand in their old place first and are moved below the top row then.
const REST: Duration = Duration::from_millis(600);

/// The dock covers returning windows with a still picture until they are in their places.
pub fn landing() -> bool {
    unsafe { FindWindowW(w!("UltraBarStill"), None).is_ok_and(|h| IsWindowVisible(h).as_bool()) }
}

/// Since when the looks have said something else than what is shown.
#[derive(Default)]
pub struct Doubt(Option<Instant>);
impl Doubt {
    /// Whether to believe the new look. `news`: something has just changed, so a free place is
    /// free at once. `landing`: windows are still on their way.
    pub fn step(&mut self, covered: bool, new: bool, news: bool, landing: bool, now: Instant) -> bool {
        if new == covered || landing {
            self.0 = None;
            return false;
        }
        let known = self.0.is_some();
        let since = *self.0.get_or_insert(now);
        let sure = if new { now - since >= REST } else { news || known };
        if sure {
            self.0 = None;
        }
        sure
    }
}

#[derive(Default)]
pub struct Edge {
    since: Option<Instant>,
    /// It clicked there, so it is busy with what is under the island until it goes away.
    busy: bool,
}
impl Edge {
    /// True once it has waited long enough.
    pub fn step(&mut self, at: bool, pressed: bool, now: Instant) -> bool {
        self.busy = pressed || self.busy && at;
        if !at || self.busy {
            self.since = None;
            return false;
        }
        now - *self.since.get_or_insert(now) >= STAY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_at_the_edge_does_not_call() {
        let (mut e, t) = (Edge::default(), Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        // Just passing.
        assert!(!e.step(true, false, at(0)) && !e.step(true, false, at(300)) && !e.step(false, false, at(350)));
        // Clicking a tab, and staying there afterwards.
        assert!(!e.step(true, false, at(400)) && !e.step(true, true, at(600)) && !e.step(true, false, at(700)) && !e.step(true, false, at(5000)));
        // Coming there with the button held, as with a dragged window.
        assert!(!e.step(false, true, at(5100)) && !e.step(true, true, at(5200)) && !e.step(true, false, at(5300)) && !e.step(true, false, at(6000)));
        assert!(!e.step(false, false, at(6100)));
        // Waiting there.
        assert!(!e.step(true, false, at(6200)) && !e.step(true, false, at(6600)) && e.step(true, false, at(6700)));
    }

    #[test]
    fn returning_windows_do_not_hide_it() {
        let (mut d, t) = (Doubt::default(), Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        // Restored in the old place, brought to the front, moved away.
        assert!(!d.step(false, true, true, false, at(0)) && !d.step(false, true, true, false, at(300)) && !d.step(false, false, false, false, at(500)));
        // Under the still picture it does not matter for how long, and the time starts after it.
        assert!(!d.step(false, true, true, true, at(1000)) && !d.step(false, true, false, true, at(3000)));
        assert!(!d.step(false, true, false, false, at(3300)) && !d.step(false, true, false, false, at(3600)));
        // One that stays does hide it.
        assert!(d.step(false, true, false, false, at(3900)));
        // A free place counts at once after a change, otherwise at the second look.
        assert!(d.step(true, false, true, false, at(4000)));
        assert!(!d.step(true, false, false, false, at(5000)) && d.step(true, false, false, false, at(5300)));
    }

    #[test]
    fn only_framed_windows_count() {
        let normal = WS_CAPTION.0 | WS_THICKFRAME.0 | WS_VISIBLE.0;
        assert!(framed(normal, 0) && framed(WS_POPUP.0 | WS_THICKFRAME.0, 0));
        assert!(!framed(WS_POPUP.0 | WS_VISIBLE.0, 0), "desktop, overlays, menus");
        assert!(!framed(normal, WS_EX_TRANSPARENT.0) && !framed(normal, WS_EX_NOACTIVATE.0));
        let r = |left, top, right, bottom| RECT { left, top, right, bottom };
        assert!(meets(r(0, 0, 1000, 800), r(400, 0, 600, 40)));
        assert!(!meets(r(0, 48, 1000, 800), r(400, 0, 600, 40)), "below the strip that is kept free");
        assert!(!meets(r(600, 0, 1000, 800), r(400, 0, 600, 40)), "beside it");
    }
}
