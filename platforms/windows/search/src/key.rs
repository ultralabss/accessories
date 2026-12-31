//! The Windows key opens the search. No hook: raw input tells when the key goes down, and one
//! key without a meaning pressed meanwhile keeps Windows from opening Start on release. Every
//! shortcut with the Windows key still works, and without this program Start opens as always.
use crate::{fullscreen, snap};
use std::{
    sync::atomic::{AtomicBool, AtomicIsize, Ordering},
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::*},
        UI::{Input::KeyboardAndMouse::*, Input::*, WindowsAndMessaging::*},
    },
};

/// Belongs to no key; the main window has it as a hotkey, which lets it take the keyboard.
pub const SIGNAL: VIRTUAL_KEY = VIRTUAL_KEY(0x97);
/// Keeps Start closed. Another key than the signal, which would come too early.
const MASK: VIRTUAL_KEY = VIRTUAL_KEY(0x98);
/// Told to the main window when a screenshot is about to be taken.
pub const WM_SHOT: u32 = WM_APP + 20;

static ON: AtomicBool = AtomicBool::new(false);
static MAIN: AtomicIsize = AtomicIsize::new(0);

pub fn enable(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

#[derive(Default)]
struct Tap {
    held: Option<Instant>,
    clean: bool,
}
#[derive(PartialEq, Debug)]
enum Got {
    Nothing,
    /// The key went down.
    Down,
    /// It was pressed and released on its own.
    Tapped,
}
impl Tap {
    fn key(&mut self, win: bool, down: bool, now: Instant) -> Got {
        match (win, down) {
            (true, true) => {
                // A held key repeats. After Win+L the release never comes, so a long pause is a new press.
                let again = self.held.is_some_and(|t| now - t < Duration::from_millis(1300));
                self.held = Some(now);
                if again {
                    return Got::Nothing;
                }
                self.clean = true;
                Got::Down
            }
            (true, false) => {
                let tapped = self.held.take().is_some() && self.clean;
                self.clean = false;
                if tapped { Got::Tapped } else { Got::Nothing }
            }
            _ => {
                self.clean = false;
                Got::Nothing
            }
        }
    }
}

fn press(k: VIRTUAL_KEY) {
    let one = |up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } } };
    unsafe { SendInput(&[one(false), one(true)], size_of::<INPUT>() as i32) };
}

/// A program fills the screen: the key then belongs to the rule in `fullscreen.rs`.
fn game() -> bool {
    unsafe {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY), &mut m);
        let mut w = fullscreen::Watch::default();
        w.check(m.rcMonitor, RECT::default(), false);
        w.program().is_some()
    }
}

extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    thread_local! { static TAP: std::cell::RefCell<Tap> = Default::default(); }
    if m == WM_INPUT {
        unsafe {
            let mut r = RAWINPUT::default();
            let mut n = size_of::<RAWINPUT>() as u32;
            let got = GetRawInputData(HRAWINPUT(l.0 as _), RID_INPUT, Some(&mut r as *mut _ as _), &mut n, size_of::<RAWINPUTHEADER>() as u32);
            if got != u32::MAX && r.header.dwType == RIM_TYPEKEYBOARD.0 {
                let k = r.data.keyboard;
                let (key, down) = (VIRTUAL_KEY(k.VKey), k.Flags as u32 & RI_KEY_BREAK == 0);
                let win = matches!(key, VK_LWIN | VK_RWIN);
                // Programs that press the Windows key themselves mean Start.
                let real = !r.header.hDevice.is_invalid() || cfg!(feature = "shots");
                if key != SIGNAL && key != MASK && (real || !win) {
                    match TAP.with_borrow_mut(|t| t.key(win, down, Instant::now())) {
                        Got::Down if ON.load(Ordering::Relaxed) => {
                            let other = [VK_CONTROL, VK_MENU, VK_SHIFT].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0);
                            if other || game() {
                                TAP.with_borrow_mut(|t| t.clean = false);
                            } else {
                                press(MASK);
                            }
                        }
                        // The hotkey of the main window, see `SIGNAL`.
                        Got::Tapped if ON.load(Ordering::Relaxed) => press(SIGNAL),
                        _ => {}
                    }
                }
            }
        }
        if snap::is_shot(l) {
            let _ = unsafe { PostMessageW(Some(HWND(MAIN.load(Ordering::Relaxed) as _)), WM_SHOT, WPARAM(0), LPARAM(0)) };
        }
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// On its own thread, so that drawing never makes the key late.
pub fn start(main: HWND) {
    MAIN.store(main.0 as isize, Ordering::Relaxed);
    std::thread::spawn(|| unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let run = || -> Result<()> {
            let hi: HINSTANCE = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: w!("UltraSearchKeys"), ..Default::default() });
            let h = CreateWindowExW(Default::default(), w!("UltraSearchKeys"), None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi), None)?;
            snap::listen(h)?;
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                DispatchMessageW(&m);
            }
            Ok(())
        };
        if let Err(e) = run() {
            crate::log(&format!("keys: {e}"));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_lone_press_counts() {
        let (mut t, s) = (Tap::default(), Instant::now());
        let at = |ms| s + Duration::from_millis(ms);
        assert_eq!(t.key(true, true, at(0)), Got::Down);
        assert_eq!(t.key(true, true, at(500)), Got::Nothing);
        assert_eq!(t.key(true, false, at(550)), Got::Tapped);
        // Win+E
        assert_eq!(t.key(true, true, at(600)), Got::Down);
        t.key(false, true, at(650));
        t.key(false, false, at(700));
        assert_eq!(t.key(true, false, at(750)), Got::Nothing);
        // Win+L keeps the release for itself.
        t.key(true, true, at(1000));
        t.key(false, true, at(1050));
        assert_eq!(t.key(true, true, at(60_000)), Got::Down);
        assert_eq!(t.key(true, false, at(60_050)), Got::Tapped);
        assert_eq!(t.key(true, false, at(60_100)), Got::Nothing);
    }
}
