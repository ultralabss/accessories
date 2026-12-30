//! Alt+Tab without a hook: `RegisterHotKey` takes it before the switcher of Windows does, which
//! is a plain request to Windows and puts nothing into other programs. As long as a program
//! fills the screen, or a game with an anticheat in the kernel is in front, the keys are given
//! back, so there Alt+Tab is that of Windows, as if this program did not run.
use crate::fullscreen;
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const NEXT: i32 = 1;
const BACK: i32 = 2;
const WINDOW: i32 = 3;
const WINDOW_BACK: i32 = 4;
const CANCEL: i32 = 5;
const CANCEL_BACK: i32 = 6;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    App { back: bool },
    Window { back: bool },
    Cancel,
}
pub fn read(id: usize) -> Option<Key> {
    Some(match id as i32 {
        NEXT | BACK => Key::App { back: id as i32 == BACK },
        WINDOW | WINDOW_BACK => Key::Window { back: id as i32 == WINDOW_BACK },
        CANCEL | CANCEL_BACK => Key::Cancel,
        _ => return None,
    })
}

#[derive(Default)]
pub struct Keys {
    tab: bool,
    /// The key above Tab, which differs between keyboard layouts.
    above: Option<u32>,
    esc: bool,
    refused: bool,
}
impl Keys {
    /// Takes or gives back Alt+Tab, and Alt with the key above Tab.
    pub fn want(&mut self, h: HWND, tab: bool, above: bool) {
        if tab != self.tab {
            self.tab = tab && take(h, NEXT, VK_TAB.0 as u32, MOD_ALT) && take(h, BACK, VK_TAB.0 as u32, MOD_ALT | MOD_SHIFT);
            if !self.tab {
                give(h, &[NEXT, BACK]);
            }
            if tab && !self.tab && !std::mem::replace(&mut self.refused, true) {
                crate::log("another program has Alt+Tab");
            }
        }
        let key = (above && self.tab).then(key_above_tab).flatten();
        if key != self.above {
            give(h, &[WINDOW, WINDOW_BACK]);
            self.above = key.filter(|k| take(h, WINDOW, *k, MOD_ALT) && take(h, WINDOW_BACK, *k, MOD_ALT | MOD_SHIFT));
        }
    }
    /// Alt+Esc of Windows would send the window in front to the back; while the box is open it
    /// only closes it.
    pub fn open(&mut self, h: HWND, open: bool) {
        if open != self.esc {
            self.esc = open;
            if open {
                take(h, CANCEL, VK_ESCAPE.0 as u32, MOD_ALT);
                take(h, CANCEL_BACK, VK_ESCAPE.0 as u32, MOD_ALT | MOD_SHIFT);
            } else {
                give(h, &[CANCEL, CANCEL_BACK]);
            }
        }
    }
    pub fn end(&mut self, h: HWND) {
        give(h, &[NEXT, BACK, WINDOW, WINDOW_BACK, CANCEL, CANCEL_BACK]);
        *self = Keys::default();
    }
}
fn take(h: HWND, id: i32, k: u32, m: HOT_KEY_MODIFIERS) -> bool {
    unsafe { RegisterHotKey(Some(h), id, m, k) }.is_ok()
}
fn give(h: HWND, ids: &[i32]) {
    for id in ids {
        let _ = unsafe { UnregisterHotKey(Some(h), *id) };
    }
}
/// In the layout of the program in front.
fn key_above_tab() -> Option<u32> {
    let k = unsafe { MapVirtualKeyExW(0x29, MAPVK_VSC_TO_VK, Some(GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)))) };
    (k != 0).then_some(k)
}

pub fn alt_held() -> bool {
    unsafe { GetAsyncKeyState(VK_MENU.0 as i32) < 0 }
}

/// Finds out whether Alt+Tab belongs to Windows now. What is known of a window is kept, so that
/// asking again costs nothing and its program is opened only once.
#[derive(Default)]
pub struct Judge {
    watch: fullscreen::Watch,
    guarded: Option<(isize, bool)>,
}
impl Judge {
    pub fn leave_alone(&mut self) -> bool {
        unsafe {
            let front = GetForegroundWindow();
            if !front.is_invalid() && self.guarded.is_none_or(|g| g.0 != front.0 as isize) {
                self.guarded = Some((front.0 as isize, fullscreen::guarded_window(front)));
            }
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(front, MONITOR_DEFAULTTOPRIMARY), &mut m);
            self.watch.check(m.rcMonitor, RECT::default(), false);
            self.watch.program().is_some() || self.guarded.is_some_and(|g| g.1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_is_known() {
        assert_eq!(read(1), Some(Key::App { back: false }));
        assert_eq!(read(4), Some(Key::Window { back: true }));
        assert_eq!((read(5), read(6), read(7)), (Some(Key::Cancel), Some(Key::Cancel), None));
    }
}
