//! The island process, start with Windows, and messages between the two programs.
use std::{path::Path, sync::OnceLock};
use tauri::{Emitter, WebviewWindow};
use windows::{
    core::w,
    Win32::{
        Foundation::*,
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};
use windows_registry::CURRENT_USER;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager remembers that the user turned a start entry off.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NAME: &str = "Ultra Island";

fn changed() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.SettingsChanged")) })
}
pub fn broadcast() {
    let _ = unsafe { PostMessageW(Some(HWND_BROADCAST), changed(), WPARAM(0), LPARAM(0)) };
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, window: usize) -> LRESULT {
    if m == changed() {
        // The box lives as long as the program, which ends with this window.
        let _ = unsafe { &*(window as *const WebviewWindow) }.emit("changed", ());
    }
    unsafe { DefSubclassProc(h, m, w, l) }
}
/// Tells the page when the island has changed the settings.
pub fn watch(w: &WebviewWindow) -> Result<(), Box<dyn std::error::Error>> {
    let h = HWND(w.hwnd()?.0 as _);
    let data = Box::into_raw(Box::new(w.clone())) as usize;
    let _ = unsafe { SetWindowSubclass(h, Some(proc), 1, data) };
    Ok(())
}

fn window() -> Option<HWND> {
    unsafe { FindWindowW(w!("UltraIslandInput"), None) }.ok()
}
pub fn running() -> bool {
    window().is_some()
}
pub fn stop() -> Result<(), String> {
    let Some(h) = window() else { return Ok(()) };
    unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) }.map_err(|e| e.message())
}

pub fn autostart() -> bool {
    let entry = CURRENT_USER.open(RUN).and_then(|k| k.get_string(NAME)).is_ok();
    let off = CURRENT_USER.open(APPROVED).and_then(|k| k.get_value(NAME)).is_ok_and(|v| v.first().is_some_and(|b| b & 1 == 1));
    entry && !off
}
/// `None` removes the entry.
pub fn set_autostart(exe: Option<&Path>) -> Result<(), String> {
    let run = CURRENT_USER.create(RUN).map_err(|e| e.message())?;
    if let Ok(k) = CURRENT_USER.options().read().write().open(APPROVED) {
        let _ = k.remove_value(NAME);
    }
    match exe {
        Some(p) => run.set_string(NAME, format!("\"{}\"", p.display())).map_err(|e| e.message()),
        None if run.get_string(NAME).is_ok() => run.remove_value(NAME).map_err(|e| e.message()),
        None => Ok(()),
    }
}

pub fn hotkey_free(m: u32, k: u32) -> bool {
    unsafe {
        let ok = RegisterHotKey(None, 1, HOT_KEY_MODIFIERS(m), k).is_ok();
        if ok {
            let _ = UnregisterHotKey(None, 1);
        }
        ok
    }
}

/// The system backdrop needs Windows 11 22H2; the older blur makes moving the window slow.
pub fn glass() -> bool {
    windows_version::OsVersion::current().build >= 22621
}

pub fn accent() -> Option<String> {
    let [r, g, b, _] = CURRENT_USER.open(r"Software\Microsoft\Windows\DWM").and_then(|k| k.get_u32("AccentColor")).ok()?.to_le_bytes();
    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}
