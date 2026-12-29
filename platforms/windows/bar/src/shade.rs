//! Darker than the monitor can go. Below `LOW` on the slider the monitor is at its own minimum
//! and a black window, which lets every click through, takes over. It belongs to this program, so
//! however that ends the picture is normal again, and it is never remembered. Pictures of the
//! screen and shared screens do not have it.
use crate::draw::Spring;
use std::time::{Duration, Instant};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        UI::{Input::*, Shell::*, WindowsAndMessaging::*},
    },
};

/// Where the monitor's own range ends.
pub const LOW: f32 = 0.3;
/// Never quite black, so that the slider can still be found.
const MOST: f32 = 0.94;
/// Where Esc leads, and how long that takes.
const BACK: f32 = 0.6;
const RISE: f32 = 1.2;

/// Brightness of the monitor and strength of the shade for a place of the slider.
pub fn split(v: f32) -> (f32, f32) {
    (((v - LOW) / (1.0 - LOW)).clamp(0.0, 1.0), ((LOW - v) / LOW).clamp(0.0, 1.0) * MOST)
}
/// The place of the slider for what the monitor says; `now` is where it stands.
pub fn join(hard: f32, now: Option<f32>) -> f32 {
    match now {
        // Someone may have used the buttons of the monitor.
        Some(v) if v < LOW && hard < 0.03 => v,
        _ => LOW + (1.0 - LOW) * hard,
    }
}

pub struct Shade {
    h: HWND,
    dark: Spring,
    alpha: u8,
    rect: RECT,
    placed: Option<Instant>,
    rise: Option<(f32, Instant)>,
}
impl Shade {
    /// `h` is a layered window with a black background that lets clicks through.
    pub fn new(h: HWND) -> Shade {
        unsafe {
            // Without this Windows takes it for a program in full screen and holds back messages.
            let _ = SetPropW(h, w!("NonRudeHWND"), Some(HANDLE(1 as _)));
            if let Err(e) = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE) {
                crate::log(&format!("the shade can be seen in pictures of the screen: {e}"));
            }
        }
        Shade { h, dark: Spring::at(0.0), alpha: 0, rect: RECT::default(), placed: None, rise: None }
    }
    /// The slider was moved.
    pub fn stop(&mut self) {
        self.rise = None;
    }
    pub fn rising(&self) -> bool {
        self.rise.is_some()
    }
    /// Esc was pressed; does something only where it is dark.
    pub fn escape(&mut self, v: Option<f32>, now: Instant) {
        if let Some(v) = v.filter(|v| *v < LOW && self.rise.is_none()) {
            self.rise = Some((v, now));
        }
    }
    /// Where the slider is on its way back.
    pub fn climb(&mut self, now: Instant) -> Option<f32> {
        let (from, since) = self.rise?;
        let t = ((now - since).as_secs_f32() / RISE).min(1.0);
        if t >= 1.0 {
            self.rise = None;
        }
        Some(from + (BACK - from) * t * t * (3.0 - 2.0 * t))
    }

    /// Follows the slider at `v`; `free` while nothing may lie over the program in front.
    /// Returns when to come again.
    pub fn step(&mut self, v: Option<f32>, screen: RECT, free: bool, reduced: bool, dt: f32, now: Instant) -> Option<Duration> {
        let to = if free { 0.0 } else { v.map_or(0.0, |v| split(v).1) };
        self.dark.to = to;
        // A game must not wait for it.
        let moving = if reduced || free || self.rise.is_some() {
            self.dark = Spring::at(to);
            self.rise.is_some()
        } else {
            self.dark.step(dt, 160.0, 26.0, 0.002)
        };
        let alpha = (self.dark.x.clamp(0.0, MOST) * 255.0).round() as u8;
        unsafe {
            if alpha != self.alpha {
                let _ = SetLayeredWindowAttributes(self.h, COLORREF(0), alpha, LWA_ALPHA);
            }
            if alpha == 0 {
                if self.placed.take().is_some() {
                    let _ = ShowWindow(self.h, SW_HIDE);
                }
            } else if self.rect != screen || self.placed.is_none_or(|t| now - t > Duration::from_secs(1)) {
                // Windows that came later may lie above it.
                let _ = SetWindowPos(self.h, Some(HWND_TOPMOST), screen.left, screen.top, screen.right - screen.left, screen.bottom - screen.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                (self.rect, self.placed) = (screen, Some(now));
            }
        }
        self.alpha = alpha;
        if moving { Some(Duration::from_millis(8)) } else { (alpha > 0).then_some(Duration::from_secs(1)) }
    }
}

/// Whether this `WM_INPUT` is Esc going down.
pub fn is_escape(l: LPARAM) -> bool {
    let mut r = RAWINPUT::default();
    let mut n = size_of::<RAWINPUT>() as u32;
    let got = unsafe { GetRawInputData(HRAWINPUT(l.0 as _), RID_INPUT, Some(&mut r as *mut _ as _), &mut n, size_of::<RAWINPUTHEADER>() as u32) };
    if got == u32::MAX || r.header.dwType != RIM_TYPEKEYBOARD.0 {
        return false;
    }
    let k = unsafe { r.data.keyboard };
    k.VKey == 0x1b && k.Flags as u32 & RI_KEY_BREAK == 0
}

/// A game that has the screen for itself, or one that is left alone altogether.
pub fn game() -> bool {
    let own = unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN);
    own || crate::peek::hands_off(&crate::apps::program(unsafe { GetForegroundWindow() }.0 as isize))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_step_between_monitor_and_shade() {
        assert_eq!((split(1.0), split(LOW)), ((1.0, 0.0), (0.0, 0.0)));
        assert_eq!(split(0.0), (0.0, MOST));
        for v in [0.3, 0.45, 0.8, 1.0] {
            assert!((join(split(v).0, None) - v).abs() < 0.001);
        }
        // The monitor stays at its minimum, so the slider does not jump up.
        assert_eq!(join(0.0, Some(0.1)), 0.1);
        assert!(join(0.5, Some(0.1)) > 0.6);
    }

    #[test]
    fn esc_brightens_slowly_and_only_where_it_is_dark() {
        let (mut s, t) = (Shade::new(HWND::default()), Instant::now());
        s.escape(Some(0.4), t);
        assert!(s.climb(t).is_none());
        s.escape(Some(0.1), t);
        let mut last = 0.1;
        for n in 1..=12 {
            let v = s.climb(t + Duration::from_millis(n * 100)).unwrap();
            assert!(v > last && v - last < 0.09, "{last} {v}");
            last = v;
        }
        assert!((last - BACK).abs() < 0.001 && !s.rising());
    }
}
