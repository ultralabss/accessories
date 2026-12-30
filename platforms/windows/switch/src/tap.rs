//! Windows 11 keeps Alt+Tab for itself and refuses `RegisterHotKey` for it. Then a low level
//! keyboard hook takes the Tab away while Alt is held, and presses a key without a meaning in its
//! place, which is our hotkey: so everything else works as with a hotkey, and Windows lets our box
//! take the keyboard.
//!
//! The hook is there only while Alt+Tab is ours. `keys::Judge` decides that: never while a program
//! fills the screen, and not at all as long as a game with an anticheat runs. It lives on a thread
//! of its own, looks at nothing but Tab, keeps nothing, and is loaded into no other program.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::channel,
};
use windows::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

/// Belongs to no key; the search and the page Behaviour have others.
pub const SIGNAL: VIRTUAL_KEY = VIRTUAL_KEY(0x9a);
const WM_RENEW: u32 = WM_APP + 1;

/// Tab was taken, so its release is too.
static TAKEN: AtomicBool = AtomicBool::new(false);

fn held(k: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(k.0 as i32) < 0 }
}
/// Ctrl+Alt+Tab, AltGr and shortcuts with the Windows key stay with Windows.
fn ours(key: u32, alt: bool, ctrl: bool, win: bool) -> bool {
    key == VK_TAB.0 as u32 && alt && !ctrl && !win
}

extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
        if k.vkCode == VK_TAB.0 as u32 {
            if k.flags.0 & LLKHF_UP.0 != 0 {
                if TAKEN.swap(false, Ordering::Relaxed) {
                    return LRESULT(1);
                }
            } else if ours(k.vkCode, k.flags.0 & LLKHF_ALTDOWN.0 != 0 || held(VK_MENU), held(VK_CONTROL), held(VK_LWIN) || held(VK_RWIN)) && signal() {
                TAKEN.store(true, Ordering::Relaxed);
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}
/// False when it could not be pressed; the Tab then goes on to Windows.
fn signal() -> bool {
    let one = |up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: SIGNAL, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } } };
    unsafe { SendInput(&[one(false), one(true)], size_of::<INPUT>() as i32) == 2 }
}

/// The hook while it exists.
pub struct Tap {
    thread: u32,
    done: Option<std::thread::JoinHandle<()>>,
}
impl Tap {
    pub fn start() -> windows::core::Result<Tap> {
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
    fn only_alt_and_tab() {
        let tab = VK_TAB.0 as u32;
        assert!(ours(tab, true, false, false));
        assert!(!ours(tab, false, false, false) && !ours(tab, true, true, false) && !ours(tab, true, false, true) && !ours(0x41, true, false, false));
    }
}
