//! The settings of Windows, for the pages "Windows" in the settings window.
//!
//! `read(page)` says what is set now, `set(what, value)` changes one thing. Only names listed here do
//! anything, and every value is checked. Nothing here needs administrator rights, and nothing is kept:
//! Windows itself is the only place where a setting lives.
use serde_json::Value;

#[cfg(windows)]
mod about;
#[cfg(windows)]
mod access;
#[cfg(windows)]
mod bluetooth;
#[cfg(windows)]
mod display;
#[cfg(windows)]
mod input;
#[cfg(windows)]
mod look;
#[cfg(windows)]
mod network;
#[cfg(windows)]
#[path = "../../bar/src/output.rs"]
#[allow(dead_code)]
mod output;
#[cfg(windows)]
mod power;
#[cfg(windows)]
mod sound;
#[cfg(windows)]
mod storage;
#[cfg(windows)]
#[path = "../../bar/src/wlan.rs"]
mod wlan;

pub mod rules;

type Res<T> = Result<T, String>;

/// Pages of Windows that open from ours. Nothing else can be opened.
pub const LINKS: [&str; 31] = [
    "https://ultra-labs.eu",
    "https://discord.com/developers/applications",
    "ms-settings:",
    "ms-settings:about",
    "ms-settings:apps-volume",
    "ms-settings:bluetooth",
    "ms-settings:colors",
    "ms-settings:dateandtime",
    "ms-settings:defaultapps",
    "ms-settings:devices-touchpad",
    "ms-settings:display",
    "ms-settings:easeofaccess",
    "ms-settings:gaming-gamemode",
    "ms-settings:lockscreen",
    "ms-settings:network",
    "ms-settings:network-ethernet",
    "ms-settings:network-proxy",
    "ms-settings:network-wifi",
    "ms-settings:nightlight",
    "ms-settings:notifications",
    "ms-settings:optionalfeatures",
    "ms-settings:printers",
    "ms-settings:privacy",
    "ms-settings:recovery",
    "ms-settings:regionlanguage",
    "ms-settings:signinoptions",
    "ms-settings:sound",
    "ms-settings:storagerecommendations",
    "ms-settings:windowsupdate",
    "ms-settings:yourinfo",
    "windowsdefender:",
];

#[cfg(windows)]
mod os {
    use super::*;
    use windows::Win32::{Foundation::*, System::Com::*, UI::{Shell::ShellExecuteW, WindowsAndMessaging::*}};
    use windows_core::{w, HSTRING, PCWSTR};

    /// Each call comes on some thread of the window's pool.
    fn com() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    }

    pub fn read(page: &str) -> Res<Value> {
        com();
        match page {
            "network" => network::read(),
            "bluetooth" => bluetooth::read(),
            "display" => display::read(),
            "sound" => sound::read(),
            "look" => look::read(),
            "wallpaper" => look::wallpaper(),
            "notify" => access::notify(),
            "input" => input::read(),
            "power" => power::read(),
            "storage" => storage::read(),
            "privacy" => access::privacy(),
            "about" => about::read(),
            _ => Err(format!("unknown page {page}")),
        }
    }

    pub fn set(what: &str, value: &Value) -> Res<()> {
        com();
        let (page, name) = what.split_once('.').ok_or("unknown setting")?;
        match page {
            "network" => network::set(name, value),
            "bluetooth" => bluetooth::set(name, value),
            "display" => display::set(name, value),
            "sound" => sound::set(name, value),
            "look" => look::set(name, value),
            "notify" => access::set_notify(name, value),
            "input" => input::set(name, value),
            "power" => power::set(name, value),
            "privacy" => access::set_privacy(name, value),
            _ => Err(format!("unknown setting {what}")),
        }
    }

    pub fn open(link: &str) -> Res<()> {
        let link = LINKS.iter().find(|l| **l == link).ok_or("unknown page")?;
        let to = HSTRING::from(*link);
        let r = unsafe { ShellExecuteW(None, w!("open"), PCWSTR(to.as_ptr()), None, None, SW_SHOWNORMAL) };
        if r.0 as isize > 32 { Ok(()) } else { Err(windows_core::Error::from_thread().message()) }
    }

    /// Tells every program that a setting of this kind has changed. A program that hangs is not waited for.
    pub fn tell(area: &str) {
        let area = HSTRING::from(area);
        unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(area.as_ptr() as _), SMTO_ABORTIFHUNG, 200, None) };
    }
    pub fn wide(s: &[u16]) -> String {
        String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())])
    }
}
#[cfg(not(windows))]
mod os {
    use super::*;
    pub fn read(_: &str) -> Res<Value> {
        Err("only on Windows".into())
    }
    pub fn set(_: &str, _: &Value) -> Res<()> {
        Err("only on Windows".into())
    }
    pub fn open(_: &str) -> Res<()> {
        Err("only on Windows".into())
    }
}
/// What a page shows. Takes a moment, so not for the thread of the window.
pub use os::{open, read, set};

#[cfg(windows)]
fn say(e: windows_core::Error) -> String {
    let m = e.message();
    if m.is_empty() { format!("{:#010x}", e.code().0) } else { m }
}
#[cfg(windows)]
fn text(v: &Value) -> Res<&str> {
    v.as_str().ok_or_else(|| "invalid value".into())
}
#[cfg(windows)]
fn on(v: &Value) -> Res<bool> {
    v.as_bool().ok_or_else(|| "invalid value".into())
}
/// A whole number within bounds.
#[cfg(windows)]
fn number(v: &Value, from: u32, to: u32) -> Res<u32> {
    v.as_u64().map(|n| n as u32).filter(|n| (from..=to).contains(n)).ok_or_else(|| "invalid value".into())
}
