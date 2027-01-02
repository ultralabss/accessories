//! The keys that take a picture of the screen; the picture itself is made by another part, `--shot`.
use crate::{judge::Judge, keyboards::NOTE, tap};
use std::time::{Duration, Instant};
use windows::Win32::{
    Foundation::HWND,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::AllowSetForegroundWindow},
};
use windows_registry::CURRENT_USER;

/// Starts choosing an area. The key was pressed here, so only we can let it come to the front.
pub fn start() {
    match std::env::current_exe().and_then(|e| std::process::Command::new(e).args(["--shot", "area"]).spawn()) {
        Ok(c) => drop(unsafe { AllowSetForegroundWindow(c.id()) }),
        Err(e) => crate::log(&format!("screenshot: {e}")),
    }
}

/// Belongs to no key; the search, Alt+Tab and the guard of typing have others.
const SIGNAL: VIRTUAL_KEY = VIRTUAL_KEY(0x9b);
const BOTH: HOT_KEY_MODIFIERS = HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_SHIFT.0);
/// How often to look whom the keys belong to; a change of the window in front asks at once.
pub const LOOK: Duration = Duration::from_secs(1);
/// How often the hook is put in place anew.
const RENEW: Duration = Duration::from_secs(30);

/// Win+Shift+S. Explorer holds it, so a keyboard hook takes the S, as Alt+Tab does in `../../switch`:
/// never while a program fills the screen or a game with an anticheat runs.
#[derive(Default)]
pub struct WinS {
    judge: Judge,
    tap: Option<(tap::Tap, Instant)>,
    /// It was asked for and nothing could give it; not tried again and again.
    failed: bool,
    said: bool,
}
impl WinS {
    pub fn want(&mut self, h: HWND, id: i32, on: bool) {
        let ours = on && !self.judge.leave_alone();
        if !ours {
            if let Some(t) = self.tap.take() {
                // Returns once the hook is gone.
                drop(t);
                let _ = unsafe { UnregisterHotKey(Some(h), id) };
            }
            self.failed &= on;
        } else if let Some((t, since)) = &mut self.tap {
            if since.elapsed() > RENEW {
                t.renew();
                *since = Instant::now();
            }
        } else if !self.failed {
            match self.take(h, id) {
                Ok(t) => {
                    self.tap = Some((t, Instant::now()));
                    if !std::mem::replace(&mut self.said, true) {
                        crate::log("Win+Shift+S is taken by the hook");
                    }
                }
                Err(e) => {
                    self.failed = true;
                    let _ = unsafe { UnregisterHotKey(Some(h), id) };
                    crate::log(&format!("Win+Shift+S stays with Windows: {e}"));
                }
            }
        }
    }
    fn take(&self, h: HWND, id: i32) -> windows_core::Result<tap::Tap> {
        unsafe { RegisterHotKey(Some(h), id, BOTH, SIGNAL.0 as u32)? };
        tap::Tap::start(tap::Chord { key: VK_S, modifiers: BOTH, either: HOT_KEY_MODIFIERS(0), signal: SIGNAL, repeat: false })
    }
}

const KEYS: &str = r"Control Panel\Keyboard";
/// Whether Print Screen opens the tool of Windows; without the value it does so on Windows 11.
const NAME: &str = "PrintScreenKeyForSnippingEnabled";
/// What a note says when there was no value.
const NONE: u32 = 2;

/// Windows leaves Print Screen to us.
pub fn take_print() {
    let go = || -> windows_registry::Result<()> {
        let (k, n) = (CURRENT_USER.create(KEYS)?, CURRENT_USER.create(NOTE)?);
        if n.get_u32(NAME).is_err() {
            n.set_u32(NAME, k.get_u32(NAME).map_or(NONE, |v| v.min(1)))?;
        }
        k.set_u32(NAME, 0)
    };
    if let Err(e) = go() {
        crate::log(&format!("print screen: {e}"));
    }
}
/// Gives it back, if it was taken.
pub fn free_print() {
    let Ok(n) = CURRENT_USER.options().read().write().open(NOTE) else { return };
    let Ok(old) = n.get_u32(NAME) else { return };
    let go = || -> windows_registry::Result<()> {
        let k = CURRENT_USER.create(KEYS)?;
        if old == NONE { drop(k.remove_value(NAME)) } else { k.set_u32(NAME, old)? }
        n.remove_value(NAME)
    };
    if let Err(e) = go() {
        crate::log(&format!("print screen: {e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn print_screen_comes_back_as_it_was() {
        let k = CURRENT_USER.create(KEYS).unwrap();
        let before = k.get_u32(NAME).ok();
        for old in [None, Some(1), Some(0)] {
            match old {
                Some(v) => k.set_u32(NAME, v).unwrap(),
                None => drop(k.remove_value(NAME)),
            }
            take_print();
            // Once more, as after a crash: the first value stays noted.
            take_print();
            assert_eq!(k.get_u32(NAME).ok(), Some(0));
            free_print();
            assert_eq!(k.get_u32(NAME).ok(), old);
            free_print();
            assert_eq!(k.get_u32(NAME).ok(), old);
        }
        match before {
            Some(v) => k.set_u32(NAME, v).unwrap(),
            None => drop(k.remove_value(NAME)),
        }
    }
}
