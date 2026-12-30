//! The pointer pushed into a corner of the screen does something, as on a Mac.
use crate::{config::Act, win};
use std::time::{Duration, Instant};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::{Com::*, Shutdown::LockWorkStation},
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

pub const POLL: Duration = Duration::from_millis(50);
/// Long enough not to happen on the way to a close button.
const HOLD: Duration = Duration::from_millis(250);
/// How far the pointer has to go before a corner works again.
const AWAY: i32 = 40;
/// The screen goes off only once the hand is still, or the mouse would turn it on again.
const STILL: Duration = Duration::from_millis(700);

type Rect4 = [i32; 4];

/// The corner the pointer is in: 0 to 3 as in the settings. Corners where another monitor
/// goes on do not stop the pointer, so they do not count.
fn corner(p: (i32, i32), screens: &[Rect4], near: i32) -> Option<usize> {
    let any = |x: i32, y: i32| screens.iter().any(|s| x >= s[0] && x < s[2] && y >= s[1] && y < s[3]);
    let s = screens.iter().find(|s| p.0 >= s[0] && p.0 < s[2] && p.1 >= s[1] && p.1 < s[3])?;
    let (left, right) = (p.0 - s[0] <= near, s[2] - 1 - p.0 <= near);
    let (top, bottom) = (p.1 - s[1] <= near, s[3] - 1 - p.1 <= near);
    if !(left || right) || !(top || bottom) {
        return None;
    }
    let (x, y) = (if left { s[0] } else { s[2] - 1 }, if top { s[1] } else { s[3] - 1 });
    let free = !any(if left { x - 1 } else { x + 1 }, y) && !any(x, if top { y - 1 } else { y + 1 });
    free.then_some(!left as usize + 2 * !top as usize)
}

#[derive(Default)]
pub struct Corners {
    since: Option<(usize, Instant)>,
    /// Done; the pointer has to leave first.
    used: Option<(i32, i32)>,
    dark: Option<((i32, i32), Instant)>,
}

impl Corners {
    fn step(&mut self, p: (i32, i32), busy: bool, screens: &[Rect4], acts: &[Act; 4], now: Instant) -> Option<Act> {
        if let Some((at, t)) = self.dark {
            if (p.0 - at.0).abs() > AWAY || (p.1 - at.1).abs() > AWAY {
                self.dark = None;
            } else if p != at {
                self.dark = Some((p, now));
            } else if now - t >= STILL {
                self.dark = None;
                return Some(Act::ScreenOff);
            }
        }
        if let Some(u) = self.used {
            if (p.0 - u.0).abs() < AWAY && (p.1 - u.1).abs() < AWAY {
                return None;
            }
            self.used = None;
        }
        let Some(c) = corner(p, screens, 1).filter(|c| !busy && acts[*c] != Act::None) else {
            self.since = None;
            return None;
        };
        let t = match self.since {
            Some((k, t)) if k == c => t,
            _ => {
                self.since = Some((c, now));
                now
            }
        };
        if now - t < HOLD {
            return None;
        }
        (self.since, self.used) = (None, Some(p));
        if acts[c] == Act::ScreenOff {
            self.dark = Some((p, now));
            return None;
        }
        Some(acts[c])
    }
    pub fn poll(&mut self, acts: &[Act; 4], now: Instant) -> Option<Act> {
        let mut p = POINT::default();
        unsafe { GetCursorPos(&mut p) }.ok()?;
        let screens: Vec<Rect4> = monitors();
        // The questions about buttons and games are asked only in a corner.
        let busy = corner((p.x, p.y), &screens, 1).is_some() && unsafe {
            [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0) || win::full(GetForegroundWindow().0 as isize)
        };
        self.step((p.x, p.y), busy, &screens, acts, now)
    }
}

/// Only where they are, as this is asked many times a second.
fn monitors() -> Vec<Rect4> {
    thread_local!(static LAST: std::cell::RefCell<(Option<Instant>, Vec<Rect4>)> = const { std::cell::RefCell::new((None, vec![])) });
    LAST.with_borrow_mut(|(t, v)| {
        if t.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            *v = crate::places::screens().into_iter().map(|s| s.1).collect();
            *t = Some(Instant::now());
        }
        v.clone()
    })
}

fn keys(k: &[VIRTUAL_KEY]) {
    let one = |k: VIRTUAL_KEY, up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } } };
    let all: Vec<INPUT> = k.iter().map(|k| one(*k, false)).chain(k.iter().rev().map(|k| one(*k, true))).collect();
    unsafe { SendInput(&all, size_of::<INPUT>() as i32) };
}

pub fn act(a: Act, input: HWND) {
    match a {
        Act::None => {}
        // Explorer may be busy, so it is asked from aside.
        Act::Desktop => drop(std::thread::spawn(|| unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            if let Err(e) = CoCreateInstance::<_, IShellDispatch4>(&Shell, None, CLSCTX_ALL).and_then(|s| s.ToggleDesktop()) {
                crate::log(&format!("desktop: {e}"));
            }
        })),
        Act::Windows => keys(&[VK_LWIN, VK_TAB]),
        Act::Search => unsafe {
            if let Ok(h) = FindWindowW(w!("UltraSearch"), None) {
                let _ = AllowSetForegroundWindow(win::owner(h.0 as isize).1);
                let mut done = 0;
                SendMessageTimeoutW(h, RegisterWindowMessageW(w!("UltraAccessories.Search")), WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 200, Some(&mut done));
                if done == 1 {
                    return;
                }
            }
            keys(&[VK_LWIN, VK_S]);
        },
        Act::Lock => {
            if let Err(e) = unsafe { LockWorkStation() } {
                crate::log(&format!("lock: {e}"));
            }
        }
        Act::ScreenOff => unsafe {
            DefWindowProcW(input, WM_SYSCOMMAND, WPARAM(SC_MONITORPOWER as usize), LPARAM(2));
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO: [Rect4; 2] = [[0, 0, 1920, 1080], [1920, 0, 3840, 1080]];

    #[test]
    fn finds_corners() {
        assert_eq!(corner((0, 0), &TWO, 1), Some(0));
        assert_eq!(corner((3839, 0), &TWO, 1), Some(1));
        assert_eq!(corner((1, 1079), &TWO, 1), Some(2));
        assert_eq!(corner((3839, 1079), &TWO, 1), Some(3));
        // Between two monitors, on an edge and in the middle.
        for p in [(1919, 0), (1920, 1079), (900, 0), (0, 500), (500, 500)] {
            assert_eq!(corner(p, &TWO, 1), None, "{p:?}");
        }
        // A lower monitor to the right leaves the upper one its corner.
        assert_eq!(corner((1919, 0), &[TWO[0], [1920, 300, 3840, 1380]], 1), Some(1));
    }

    #[test]
    fn acts_once() {
        let (mut c, t) = (Corners::default(), Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        let acts = [Act::Desktop, Act::None, Act::ScreenOff, Act::Lock];
        assert_eq!(c.step((0, 0), false, &TWO, &acts, at(0)), None);
        // Only passing by.
        assert_eq!(c.step((300, 0), false, &TWO, &acts, at(100)), None);
        assert_eq!(c.step((0, 0), false, &TWO, &acts, at(200)), None);
        assert_eq!(c.step((0, 1), false, &TWO, &acts, at(460)), Some(Act::Desktop));
        assert_eq!(c.step((0, 0), false, &TWO, &acts, at(2000)), None);
        assert_eq!(c.step((90, 90), false, &TWO, &acts, at(2100)), None);
        // With a button held, or over a game, nothing happens.
        assert_eq!(c.step((0, 0), true, &TWO, &acts, at(2200)), None);
        assert_eq!(c.step((0, 0), true, &TWO, &acts, at(2900)), None);
        assert_eq!(c.step((3839, 0), false, &TWO, &acts, at(3000)), None);
        assert_eq!(c.step((3839, 0), false, &TWO, &acts, at(4000)), None);
        // The screen waits for the hand.
        assert_eq!(c.step((0, 1079), false, &TWO, &acts, at(5000)), None);
        assert_eq!(c.step((0, 1079), false, &TWO, &acts, at(5300)), None);
        assert_eq!(c.step((3, 1079), false, &TWO, &acts, at(5600)), None);
        assert_eq!(c.step((3, 1079), false, &TWO, &acts, at(6200)), None);
        assert_eq!(c.step((3, 1079), false, &TWO, &acts, at(6350)), Some(Act::ScreenOff));
        assert_eq!(c.step((3, 1079), false, &TWO, &acts, at(9000)), None);
    }
}
