//! The keys that take a picture of the screen; the picture itself is made by another part, `--shot`.
use crate::keyboards::NOTE;
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows_registry::CURRENT_USER;

/// Starts choosing an area. The key was pressed here, so only we can let it come to the front.
pub fn start() {
    match std::env::current_exe().and_then(|e| std::process::Command::new(e).args(["--shot", "area"]).spawn()) {
        Ok(c) => drop(unsafe { AllowSetForegroundWindow(c.id()) }),
        Err(e) => crate::log(&format!("screenshot: {e}")),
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
