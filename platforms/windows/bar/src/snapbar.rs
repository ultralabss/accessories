//! Switches off the bar of layouts Windows shows for a window dragged to the top, for as long as
//! we run. The user's own setting is kept in `snapbar.restore` and put back the same way as the
//! taskbar, also after a crash.
//!
//! Explorer reads that setting only when it starts, which at a logon is before us. So at the end
//! of a session it stays switched off where we start with Windows. Until Explorer has started
//! that way, the bar is moved off the screen whenever it comes up, and while a window is dragged Windows'
//! arranging of windows is switched off altogether. That counts at once, is never written to the
//! user's profile, and leaves Win+arrows alone outside a drag.
use std::{cell::Cell, path::PathBuf};
use windows::{
    core::*,
    Win32::{Foundation::*, System::Registry::*, UI::WindowsAndMessaging::*},
};

const KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced");
const NAME: PCWSTR = w!("EnableSnapBar");

/// Windows 10 has no such bar. Only its arranging of windows is switched off during a drag there.
pub fn exists() -> bool {
    windows_version::OsVersion::current().build >= 22000
}

fn marker() -> PathBuf {
    crate::data_dir().join("snapbar.restore")
}
fn get() -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, KEY, NAME, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) }.is_ok().then_some(v)
}
fn set(v: Option<u32>) -> bool {
    unsafe {
        let r = match v {
            Some(v) => RegSetKeyValueW(HKEY_CURRENT_USER, KEY, NAME, REG_DWORD.0, Some(&v as *const _ as _), 4),
            None => RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, NAME),
        };
        let area = w!("TraySettings");
        let _ = SendNotifyMessageW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(area.0 as _));
        r.is_ok()
    }
}

fn arranging() -> bool {
    let mut on = BOOL(1);
    let _ = unsafe { SystemParametersInfoW(SPI_GETWINARRANGING, 0, Some(&mut on as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    on.as_bool()
}
fn arrange(on: bool) -> bool {
    let _ = unsafe { SystemParametersInfoW(SPI_SETWINARRANGING, on as u32, Some(on as usize as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    arranging() == on
}
/// The user's own choice, which `pause` does not touch.
fn wanted() -> bool {
    let mut b = [0u16; 8];
    let mut n = size_of_val(&b) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!(r"Control Panel\Desktop"), w!("WindowArrangementActive"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) };
    r.is_err() || b[0] != b'0' as u16
}
/// A window starts to be dragged; true if there is something to give back.
pub fn pause() -> bool {
    if !arranging() {
        return false;
    }
    if !arrange(false) {
        crate::log("Windows keeps arranging windows during a drag");
    }
    true
}
pub fn resume() {
    if !arranging() && wanted() {
        arrange(true);
    }
}

thread_local! {
    /// The bar of layouts and where Explorer had put it.
    static SENT: Cell<Option<(isize, RECT)>> = const { Cell::new(None) };
}
/// Right of and below every screen.
fn outside() -> POINT {
    unsafe {
        POINT {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN) + 200,
            y: GetSystemMetrics(SM_YVIRTUALSCREEN) + GetSystemMetrics(SM_CYVIRTUALSCREEN) + 200,
        }
    }
}
fn shift(h: HWND, x: i32, y: i32) {
    // Explorer may be busy, nobody waits for it.
    let _ = unsafe { SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
}
/// Whether a window that came up during a drag is Windows' bar of layouts.
pub fn is_bar(class: &str) -> bool {
    exists() && class == "XamlExplorerHostIslandWindow"
}
/// Out of sight without hiding it, because Explorer itself keeps account of what it shows.
pub fn send_away(h: HWND) {
    let mut r = RECT::default();
    if unsafe { GetWindowRect(h, &mut r) }.is_err() || r.left >= outside().x {
        return;
    }
    if SENT.get().is_none_or(|s| s.0 != h.0 as isize) {
        come_back();
        SENT.set(Some((h.0 as isize, r)));
    }
    let p = outside();
    shift(h, p.x, p.y);
}
/// During a drag, should Explorer place it again.
pub fn keep_away() {
    if let Some((h, _)) = SENT.get() {
        send_away(HWND(h as _));
    }
}
/// After the drag: the window may serve Explorer for something else.
pub fn come_back() {
    let Some((h, at)) = SENT.take() else { return };
    let (h, mut r) = (HWND(h as _), RECT::default());
    if unsafe { GetWindowRect(h, &mut r) }.is_ok() && r.left >= outside().x {
        shift(h, at.left, at.top);
    }
}

/// Whether Windows starts us at the logon.
fn starts() -> bool {
    let has = |key: PCWSTR| {
        let mut b = [0u8; 1024];
        let mut n = b.len() as u32;
        unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("Ultra Accessories"), RRF_RT_ANY, None, Some(b.as_mut_ptr() as _), Some(&mut n)) }.is_ok().then_some(b[0])
    };
    has(w!(r"Software\Microsoft\Windows\CurrentVersion\Run")).is_some()
        // Odd where Task Manager has switched the entry off.
        && has(w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run")).is_none_or(|b| b & 1 == 0)
}

pub fn hide() {
    let old = get();
    if old == Some(0) || (!marker().exists() && std::fs::write(marker(), old.map_or("none".into(), |v| v.to_string())).is_err()) {
        return;
    }
    if !set(Some(0)) {
        crate::log("the bar of layouts stays");
        let _ = std::fs::remove_file(marker());
    }
}
/// `ends`: the session of Windows ends as well.
pub fn restore(ends: bool) {
    resume();
    come_back();
    if (ends || unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) } != 0) && starts() {
        return;
    }
    let Ok(old) = std::fs::read_to_string(marker()) else { return };
    // Unless the user has switched it on meanwhile.
    if get() != Some(0) || set(old.trim().parse().ok()) {
        let _ = std::fs::remove_file(marker());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arranges_again_after_a_drag() {
        if arranging() && arrange(false) {
            arrange(true);
            assert!(pause() && !arranging() && !pause());
            resume();
            assert!(arranging());
        } else {
            eprintln!("not settable here");
        }
    }

    #[test]
    fn gives_the_setting_back() {
        for old in [None, Some(1), Some(0)] {
            set(old);
            hide();
            assert_eq!(get(), Some(0));
            restore(false);
            assert_eq!((get(), marker().exists()), (old, false));
        }
        set(None);
    }

    #[test]
    fn stays_off_for_the_next_logon() {
        let run = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
        let name = w!("Ultra Accessories");
        if starts() {
            return;
        }
        set(None);
        hide();
        let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, run, name, REG_SZ.0, Some(w!("x").0 as _), 4) };
        restore(true);
        let kept = (get(), marker().exists());
        // The next run finds it off and still knows what it was.
        hide();
        let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, run, name) };
        restore(true);
        assert_eq!((kept, get(), marker().exists()), ((Some(0), true), None, false));
    }

    #[test]
    fn leaves_the_screen_and_comes_back() {
        let h = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WS_POPUP, 300, 0, 500, 90, None, None, None, None) }.unwrap();
        let left = || {
            let mut r = RECT::default();
            unsafe { GetWindowRect(h, &mut r) }.unwrap();
            (r.left, r.top, r.right - r.left)
        };
        send_away(h);
        assert_eq!(left(), (outside().x, outside().y, 500));
        shift(h, 310, 5);
        keep_away();
        assert_eq!(left().0, outside().x);
        come_back();
        assert_eq!(left(), (300, 0, 500));
        let _ = unsafe { DestroyWindow(h) };
    }
}
