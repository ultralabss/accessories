//! Windows 11 keeps Alt+Tab and Win+Shift+S for itself and refuses `RegisterHotKey` for them. Then a
//! low level keyboard hook takes the Tab (or S) away while the others are held, and presses a key
//! without a meaning in its place, which is our hotkey: so everything else works as with a hotkey,
//! and Windows lets our window take the keyboard. Shared with `../../helpers`, one in a process.
//!
//! The hook is there only while the keys are ours. `judge.rs` decides that: never while a program
//! fills the screen, and not at all as long as a game with an anticheat runs. It lives on a thread
//! of its own, looks at nothing but that one key, keeps nothing, and is loaded into no other program.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::channel,
    OnceLock,
};
use windows::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

/// What is taken from Windows, and what comes in its place.
#[derive(Clone, Copy)]
pub struct Chord {
    pub key: VIRTUAL_KEY,
    /// Held with it, and no others.
    pub modifiers: HOT_KEY_MODIFIERS,
    /// May be held too.
    pub either: HOT_KEY_MODIFIERS,
    /// A key without a meaning, registered as a hotkey with the same modifiers.
    pub signal: VIRTUAL_KEY,
    /// Again and again while the key is held.
    pub repeat: bool,
}
static CHORD: OnceLock<Chord> = OnceLock::new();

/// Belongs to no key; the search and the page Behaviour have others.
#[allow(dead_code)]
pub const SIGNAL: VIRTUAL_KEY = VIRTUAL_KEY(0x9a);
const WM_RENEW: u32 = WM_APP + 1;

/// The key was taken, so its release is too.
static TAKEN: AtomicBool = AtomicBool::new(false);

fn held(k: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(k.0 as i32) < 0 }
}
/// Anything else held with it, as in Ctrl+Alt+Tab or with AltGr, leaves the key to Windows.
fn ours(c: &Chord, now: HOT_KEY_MODIFIERS) -> bool {
    now.0 & !c.either.0 == c.modifiers.0
}
fn modifiers(alt: bool) -> HOT_KEY_MODIFIERS {
    let on = |yes: bool, m: HOT_KEY_MODIFIERS| if yes { m } else { HOT_KEY_MODIFIERS(0) };
    on(alt || held(VK_MENU), MOD_ALT) | on(held(VK_CONTROL), MOD_CONTROL) | on(held(VK_SHIFT), MOD_SHIFT) | on(held(VK_LWIN) || held(VK_RWIN), MOD_WIN)
}

extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
        if let Some(c) = CHORD.get().filter(|c| k.vkCode == c.key.0 as u32) {
            if k.flags.0 & LLKHF_UP.0 != 0 {
                if TAKEN.swap(false, Ordering::Relaxed) {
                    return LRESULT(1);
                }
            } else if !c.repeat && TAKEN.load(Ordering::Relaxed) {
                return LRESULT(1);
            } else if ours(c, modifiers(k.flags.0 & LLKHF_ALTDOWN.0 != 0)) && signal(c.signal) {
                TAKEN.store(true, Ordering::Relaxed);
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}
/// False when it could not be pressed; the key then goes on to Windows.
fn signal(key: VIRTUAL_KEY) -> bool {
    let one = |up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } } };
    unsafe { SendInput(&[one(false), one(true)], size_of::<INPUT>() as i32) == 2 }
}

/// The hook while it exists.
pub struct Tap {
    thread: u32,
    done: Option<std::thread::JoinHandle<()>>,
}
impl Tap {
    /// The first chord stays for as long as the program runs.
    pub fn start(chord: Chord) -> windows::core::Result<Tap> {
        let _ = CHORD.set(chord);
        let (tx, rx) = channel();
        let done = std::thread::spawn(move || unsafe {
            // Every key waits for this thread, so nothing else is done on it.
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            let mut m = MSG::default();
            // Makes the queue, before anyone writes to it.
            let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
            let place = || SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), GetModuleHandleW(None).ok().map(|h| h.into()), 0);
            TAKEN.store(false, Ordering::Relaxed);
            let mut now = match place() {
                Ok(h) => h,
                Err(e) => return drop(tx.send(Err(e))),
            };
            let _ = tx.send(Ok(GetCurrentThreadId()));
            while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                if m.message == WM_RENEW {
                    if let Ok(h) = place() {
                        let _ = UnhookWindowsHookEx(std::mem::replace(&mut now, h));
                    }
                }
            }
            let _ = UnhookWindowsHookEx(now);
        });
        match rx.recv() {
            Ok(Ok(thread)) => Ok(Tap { thread, done: Some(done) }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err(E_FAIL.into()),
        }
    }
    /// Windows silently drops a hook that was once too slow, as after a sleep.
    pub fn renew(&self) {
        let _ = unsafe { PostThreadMessageW(self.thread, WM_RENEW, WPARAM(0), LPARAM(0)) };
    }
}
/// Returns only once the hook is gone.
impl Drop for Tap {
    fn drop(&mut self) {
        let _ = unsafe { PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(d) = self.done.take() {
            let _ = d.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_with_its_modifiers() {
        let tab = Chord { key: VK_TAB, modifiers: MOD_ALT, either: MOD_SHIFT, signal: SIGNAL, repeat: true };
        assert!(ours(&tab, MOD_ALT) && ours(&tab, MOD_ALT | MOD_SHIFT));
        assert!(!ours(&tab, MOD_SHIFT) && !ours(&tab, MOD_ALT | MOD_CONTROL) && !ours(&tab, MOD_ALT | MOD_WIN));
        let s = Chord { key: VK_S, modifiers: MOD_WIN | MOD_SHIFT, either: HOT_KEY_MODIFIERS(0), signal: SIGNAL, repeat: false };
        assert!(ours(&s, MOD_WIN | MOD_SHIFT));
        assert!(!ours(&s, MOD_WIN) && !ours(&s, MOD_SHIFT) && !ours(&s, HOT_KEY_MODIFIERS(0)) && !ours(&s, MOD_WIN | MOD_SHIFT | MOD_CONTROL));
    }
}
