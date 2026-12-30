//! While the user types, another program may not take the keyboard. Windows has no permitted way
//! to forbid it from outside, so the window is given back at once and the other one blinks.
//! Of the keys only the time of the last one is kept, and whether it was writing.
use crate::win;
use std::time::{Duration, Instant};
use windows::Win32::{
    Foundation::*,
    System::Diagnostics::ToolHelp::*,
    UI::{Input::KeyboardAndMouse::*, Input::*, WindowsAndMessaging::*},
};

/// Writing means a key within this time.
const WRITING: u32 = 1500;
/// Belongs to no key. We own it as a hotkey, and who receives a hotkey may change the window in front.
pub const SIGNAL: VIRTUAL_KEY = VIRTUAL_KEY(0x99);

#[derive(Default)]
pub struct Typing {
    /// Last key that writes, unless a key that does something came after it.
    wrote: Option<u32>,
    /// Last key of any kind, down or up.
    any: u32,
    ctrl: bool,
    alt: bool,
    altgr: bool,
    win: bool,
}

impl Typing {
    /// `time` is in milliseconds since the start of Windows.
    pub fn key(&mut self, vk: u16, right: bool, down: bool, time: u32) {
        self.any = time;
        match VIRTUAL_KEY(vk) {
            VK_CONTROL => self.ctrl = down,
            VK_MENU if right => self.altgr = down,
            VK_MENU => self.alt = down,
            VK_LWIN | VK_RWIN => self.win = down,
            VK_SHIFT | VK_CAPITAL => return,
            _ if !down => return,
            _ => {}
        }
        if !down {
            return;
        }
        // The right Alt writes characters and comes together with Ctrl.
        let held = self.win || self.alt || self.ctrl && !self.altgr;
        let modifier = matches!(VIRTUAL_KEY(vk), VK_CONTROL | VK_MENU);
        if modifier && !self.alt {
            return;
        }
        let writes = matches!(vk, 0x08 | 0x20 | 0x25..=0x28 | 0x2e | 0x30..=0x39 | 0x41..=0x5a | 0x60..=0x6f | 0xba..=0xc0 | 0xdb..=0xdf | 0xe2 | 0xe5 | 0xe7);
        self.wrote = (writes && !held).then_some(time);
    }
    /// `input` is the last input of any kind: a mouse used after the last key means the user acted.
    pub fn writing(&self, now: u32, input: u32) -> bool {
        self.wrote.is_some_and(|t| now.wrapping_sub(t) < WRITING) && input.wrapping_sub(self.any) as i32 <= 40
    }
}

pub fn listen(h: HWND, on: bool) {
    let d = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE }, hwndTarget: if on { h } else { HWND::default() } };
    if let Err(e) = unsafe { RegisterRawInputDevices(&[d], size_of::<RAWINPUTDEVICE>() as u32) } {
        crate::log(&format!("keyboard: {e}"));
    }
}
/// Key, whether it is a right one, and whether it goes down.
pub fn read(l: LPARAM) -> Option<(u16, bool, bool)> {
    let mut r = RAWINPUT::default();
    let mut n = size_of::<RAWINPUT>() as u32;
    let got = unsafe { GetRawInputData(HRAWINPUT(l.0 as _), RID_INPUT, Some(&mut r as *mut _ as _), &mut n, size_of::<RAWINPUTHEADER>() as u32) };
    if got == u32::MAX || r.header.dwType != RIM_TYPEKEYBOARD.0 {
        return None;
    }
    let k = unsafe { r.data.keyboard };
    (k.VKey != 0xff && k.VKey != SIGNAL.0).then_some((k.VKey, k.Flags as u32 & RI_KEY_E0 != 0, k.Flags as u32 & RI_KEY_BREAK == 0))
}
pub fn last_input() -> u32 {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetLastInputInfo(&mut i) };
    i.dwTime
}

/// Program that started this one.
fn parent(pid: u32) -> u32 {
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return 0 };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = 0;
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more {
            if e.th32ProcessID == pid {
                found = e.th32ParentProcessID;
                break;
            }
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
        found
    }
}

#[derive(Default)]
pub struct Guard {
    pub typing: Typing,
    /// The program the user works in.
    front: isize,
    /// To be given the keyboard again.
    back: isize,
    /// Programs sent away lately. One that insists is let through, or the two would fight.
    sent: Vec<(isize, Instant)>,
}

impl Guard {
    /// Another window came to the front.
    pub fn front(&mut self, h: isize, now: Instant) {
        let was = self.front;
        if h == was || h == 0 {
            return;
        }
        self.sent.retain(|s| now - s.1 < Duration::from_secs(10));
        let tick = unsafe { windows::Win32::System::SystemInformation::GetTickCount() };
        let twice = self.sent.iter().filter(|s| s.0 == h).count() >= 2;
        if was != 0 && !twice && self.typing.writing(tick, last_input()) && stolen(was, h) {
            self.sent.push((h, now));
            self.back = was;
            // The hotkey arrives as a message, and with it the right to change the front window.
            unsafe {
                let one = |up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: SIGNAL, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } } };
                SendInput(&[one(false), one(true)], size_of::<INPUT>() as i32);
            }
            return;
        }
        self.front = h;
    }
    /// Answers our hotkey.
    pub fn give_back(&mut self) {
        let to = std::mem::take(&mut self.back);
        let from = unsafe { GetForegroundWindow() }.0 as isize;
        if to == 0 || !win::alive(to) || from == to {
            return;
        }
        unsafe {
            if !SetForegroundWindow(win::hwnd(to)).as_bool() {
                SwitchToThisWindow(win::hwnd(to), true);
            }
            let f = FLASHWINFO { cbSize: size_of::<FLASHWINFO>() as u32, hwnd: win::hwnd(from), dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG, uCount: 0, dwTimeout: 0 };
            let _ = FlashWindowEx(&f);
        }
        let name = |h| win::path(win::owner(h).1).and_then(|p| p.rsplit('\\').next().map(String::from)).unwrap_or_default();
        crate::log(&format!("{} wanted the keyboard, {} keeps it", name(from), name(to)));
    }
}

/// Whether `h` came by itself and not because of what the user does in `was`.
fn stolen(was: isize, h: isize) -> bool {
    let ((_, a), (_, b)) = (win::owner(was), win::owner(h));
    if a == b || a == 0 || b == 0 || !win::alive(was) || win::iconic(was) || win::full(was) || win::full(h) {
        return false;
    }
    let visible = unsafe { IsWindowVisible(win::hwnd(was)).as_bool() && IsWindowEnabled(win::hwnd(was)).as_bool() };
    // Start, the list of windows and our own search are opened by the user.
    if !visible || win::shell(&win::class(was)) || win::shell(&win::class(h)) {
        return false;
    }
    let (Some(from), Some(to)) = (win::path(a), win::path(b)) else { return false };
    let system = ["\\consent.exe", "\\lockapp.exe", "\\logonui.exe", "\\credentialuibroker.exe", "\\shellexperiencehost.exe", "\\startmenuexperiencehost.exe", "\\searchhost.exe", "\\textinputhost.exe", "\\screenclippinghost.exe", "\\snippingtool.exe"];
    from != to && !win::guarded(&from) && !win::guarded(&to) && !system.iter().any(|s| to.ends_with(s)) && parent(b) != a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_writing() {
        let mut t = Typing::default();
        let press = |t: &mut Typing, vk: VIRTUAL_KEY, at| {
            t.key(vk.0, false, true, at);
            t.key(vk.0, false, false, at + 60);
        };
        assert!(!t.writing(100, 100));
        press(&mut t, VK_A, 1000);
        assert!(t.writing(1100, 1060) && !t.writing(2600, 1060));
        // The mouse was used after the last key: the user went there.
        assert!(!t.writing(1400, 1300));
        // Enter opens things.
        press(&mut t, VK_RETURN, 1200);
        assert!(!t.writing(1300, 1260));
        // Big letters are writing, shortcuts are not.
        t.key(VK_SHIFT.0, false, true, 2000);
        press(&mut t, VK_A, 2010);
        assert!(t.writing(2100, 2070));
        t.key(VK_CONTROL.0, false, true, 3000);
        press(&mut t, VK_A, 3010);
        assert!(!t.writing(3080, 3070));
        t.key(VK_CONTROL.0, false, false, 3100);
        // The right Alt comes with a Ctrl of its own.
        t.key(VK_CONTROL.0, false, true, 4000);
        t.key(VK_MENU.0, true, true, 4000);
        press(&mut t, VK_V, 4010);
        assert!(t.writing(4100, 4070));
        t.key(VK_CONTROL.0, false, false, 4100);
        t.key(VK_MENU.0, true, false, 4100);
        press(&mut t, VK_A, 5000);
        t.key(VK_MENU.0, false, true, 5100);
        press(&mut t, VK_TAB, 5110);
        assert!(!t.writing(5200, 5170));
        // The clock of Windows starts again after 49 days.
        let mut t = Typing::default();
        t.key(VK_A.0, false, true, u32::MAX - 10);
        assert!(t.writing(20, u32::MAX - 10));
    }
}
