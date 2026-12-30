//! Notices that a screenshot is about to be taken. Glass has to be left out of screen
//! capture because it reads the desktop itself, so it lets itself be seen just then.
//! Only the screenshot keys are looked at; nothing about other keys is kept.
use std::sync::atomic::{AtomicU8, Ordering};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::Threading::*,
        UI::{Input::KeyboardAndMouse::*, Input::*, WindowsAndMessaging::*},
    },
};

/// How long the overlay of Windows may take to freeze the picture.
pub const SECONDS: f32 = 3.5;

/// Asks for `WM_INPUT` also while other windows have the focus.
pub fn listen(hwnd: HWND) -> Result<()> {
    let d = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd };
    unsafe { RegisterRawInputDevices(&[d], size_of::<RAWINPUTDEVICE>() as u32) }
}

/// Bits: Windows key, Shift.
static HELD: AtomicU8 = AtomicU8::new(0);

/// Reads one `WM_INPUT`; true for Print Screen, and for Win+Shift before the S comes.
pub fn is_shot(l: LPARAM) -> bool {
    let mut r = RAWINPUT::default();
    let mut n = size_of::<RAWINPUT>() as u32;
    let got = unsafe { GetRawInputData(HRAWINPUT(l.0 as _), RID_INPUT, Some(&mut r as *mut _ as _), &mut n, size_of::<RAWINPUTHEADER>() as u32) };
    if got == u32::MAX || r.header.dwType != RIM_TYPEKEYBOARD.0 {
        return false;
    }
    let k = unsafe { r.data.keyboard };
    pressed(VIRTUAL_KEY(k.VKey), k.Flags as u32 & RI_KEY_BREAK == 0)
}

fn pressed(key: VIRTUAL_KEY, down: bool) -> bool {
    let bit = match key {
        VK_SNAPSHOT => return true,
        VK_LWIN | VK_RWIN => 1,
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT => 2,
        _ => return false,
    };
    let held = if down { HELD.fetch_or(bit, Ordering::Relaxed) | bit } else { HELD.fetch_and(!bit, Ordering::Relaxed) & !bit };
    down && held == 3
}

/// Our own screenshots say it themselves, as they need no key.
pub fn message() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.Shot")) })
}
/// The windows that listen to the keys and to that message.
const LISTEN: [PCWSTR; 3] = [w!("UltraIslandInput"), w!("UltraBarInput"), w!("UltraAppMenu")];
/// Tells all glass to let itself be seen. False when there is none.
#[allow(dead_code)]
pub fn announce() -> bool {
    unsafe {
        let mut any = false;
        for class in LISTEN {
            let mut h = HWND::default();
            while let Ok(n) = FindWindowExW(None, Some(h), class, None) {
                any |= PostMessageW(Some(n), message(), WPARAM(0), LPARAM(0)).is_ok();
                h = n;
            }
        }
        any
    }
}

/// Whether a screenshot program is in front.
pub fn tool_in_front() -> bool {
    unsafe {
        let front = GetForegroundWindow();
        let mut c = [0u16; 32];
        let n = GetClassNameW(front, &mut c).max(0) as usize;
        // Ours, see `shots/src/overlay.rs`.
        if String::from_utf16_lossy(&c[..n]) == "UltraShot" {
            return true;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(front, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let (mut b, mut n) = ([0u16; 512], 512);
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        let path = String::from_utf16_lossy(&b[..n as usize]).to_lowercase();
        ok && ["\\snippingtool.exe", "\\screenclippinghost.exe", "\\sharex.exe", "\\greenshot.exe", "\\lightshot.exe"].iter().any(|t| path.ends_with(t))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_screenshot_keys() {
        assert!(!pressed(VK_S, true) && !pressed(VK_SHIFT, true) && !pressed(VK_SHIFT, false) && !pressed(VK_LWIN, true));
        assert!(pressed(VK_SHIFT, true));
        assert!(!pressed(VK_LWIN, false) && !pressed(VK_SHIFT, false));
        assert!(pressed(VK_SNAPSHOT, false));
    }
}
