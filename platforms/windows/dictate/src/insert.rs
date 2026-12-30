//! Puts the text into the program the user was in when they began to speak.
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Security::*,
        System::{DataExchange::*, Memory::*, Threading::*},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

/// Whether keys reach the program of this window: Windows keeps them from one with higher rights than ours.
fn reachable(h: HWND) -> bool {
    fn raised(p: HANDLE) -> Option<bool> {
        unsafe {
            let mut t = HANDLE::default();
            OpenProcessToken(p, TOKEN_QUERY, &mut t).ok()?;
            let t = Owned::new(t);
            let (mut e, mut n) = (TOKEN_ELEVATION::default(), 0);
            GetTokenInformation(*t, TokenElevation, Some(&mut e as *mut _ as _), size_of::<TOKEN_ELEVATION>() as u32, &mut n).ok()?;
            Some(e.TokenIsElevated != 0)
        }
    }
    unsafe {
        if raised(GetCurrentProcess()) == Some(true) {
            return true;
        }
        let mut id = 0;
        GetWindowThreadProcessId(h, Some(&mut id));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) else { return false };
        let p = Owned::new(p);
        raised(*p) == Some(false)
    }
}

/// Types the text, so the clipboard stays as it was. Where that is not possible it goes to the clipboard: `false`.
pub fn insert(s: &str, to: HWND, ours: HWND) -> bool {
    // Keys of the shortcut still held would make another shortcut of the text.
    let held = || [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0);
    for _ in 0..100 {
        if !held() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let there = || unsafe { GetForegroundWindow() } == to;
    if to.is_invalid() || held() || !there() || !reachable(to) {
        copy(s, ours);
        return false;
    }
    let u: Vec<u16> = s.encode_utf16().collect();
    let mut done = 0;
    while done < u.len() {
        // The user went elsewhere: the rest must not land there.
        if !there() {
            copy(s, ours);
            return false;
        }
        let mut n = (done + 40).min(u.len());
        // Never between the halves of one character.
        if n < u.len() && (0xdc00..0xe000).contains(&u[n]) {
            n -= 1;
        }
        let keys: Vec<INPUT> = u[done..n].iter().flat_map(|c| [false, true].map(|up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wScan: *c, dwFlags: KEYEVENTF_UNICODE | if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } } })).collect();
        if unsafe { SendInput(&keys, size_of::<INPUT>() as i32) } != keys.len() as u32 {
            copy(s, ours);
            return false;
        }
        done = n;
        // Slower programs lose keys that come all at once.
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    true
}

fn copy(s: &str, ours: HWND) {
    let b: Vec<u16> = s.encode_utf16().chain([0]).collect();
    for _ in 0..10 {
        unsafe {
            if OpenClipboard(Some(ours)).is_ok() {
                let _ = EmptyClipboard();
                if let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, b.len() * 2) {
                    let p = GlobalLock(m) as *mut u16;
                    if !p.is_null() {
                        std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
                        let _ = GlobalUnlock(m);
                        // 13 is Unicode text; Windows owns the memory from here on.
                        let _ = SetClipboardData(13, Some(HANDLE(m.0)));
                    }
                }
                let _ = CloseClipboard();
                return;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    crate::log("the clipboard is held by another program");
}
