//! Switches off the bar of layouts Windows shows for a window dragged to the top, for as long as
//! we run. The user's own setting is kept in `snapbar.restore` and put back the same way as the
//! taskbar, also after a crash.
//!
//! Explorer may read that setting only when it starts, so while a window is dragged Windows'
//! arranging of windows is switched off altogether. That counts at once, is never written to the
//! user's profile, and leaves Win+arrows alone outside a drag.
use std::path::PathBuf;
use windows::{
    core::*,
    Win32::{Foundation::*, System::Registry::*, UI::WindowsAndMessaging::*},
};

const KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced");
const NAME: PCWSTR = w!("EnableSnapBar");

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
pub fn restore() {
    resume();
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
            restore();
            assert_eq!((get(), marker().exists()), (old, false));
        }
        set(None);
    }
}
