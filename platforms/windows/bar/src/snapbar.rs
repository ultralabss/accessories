//! Switches off the bar of layouts Windows shows for a window dragged to the top, for as long as
//! we run. The user's own setting is kept in `snapbar.restore` and put back the same way as the
//! taskbar, also after a crash.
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
