//! Battery of wireless headphones: known USB receivers, and for Bluetooth
//! whatever Windows knows about the headset.
//!
//! Commands go only to receivers whose protocol is known, and only ones that
//! read. Anything else is just listed, so that its owner can ask for support.
mod hid;
mod models;
mod razer;

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use windows::{
    core::*,
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, Properties::*},
        Foundation::*,
        UI::WindowsAndMessaging::PostMessageW,
    },
};

pub static ENABLED: AtomicBool = AtomicBool::new(true);

/// Percent and whether it charges.
pub type Level = (u8, bool);

/// The part of a reader that depends on the model.
enum Driver {
    Razer(razer::Bridge),
    Ask(&'static models::Ask),
    Logitech,
}

fn driver((vendor, product): hid::Id) -> Option<(Driver, u16)> {
    if vendor == razer::VENDOR {
        return razer::bridge(product).map(|b| (Driver::Razer(b), b.page()));
    }
    if vendor == models::LOGITECH && models::LOGITECH_AUDIO.contains(&product) {
        return Some((Driver::Logitech, models::HIDPP_PAGE));
    }
    models::MODELS.iter().find(|m| m.vendor == vendor && m.products.contains(&product)).map(|m| (Driver::Ask(m), m.page))
}

/// `None` when this interface is not the one that takes commands.
fn ask(path: &str, driver: Driver, page: u16) -> Result<Option<Option<Level>>> {
    let caps = hid::caps(path)?;
    if caps.page != page || caps.output < 2 || caps.input < 2 {
        return Ok(None);
    }
    // The other Logitech interface takes only short reports.
    if matches!(driver, Driver::Logitech) && caps.output < 20 || matches!(driver, Driver::Razer(_)) && (caps.input, caps.output) != (64, 64) {
        return Ok(None);
    }
    let hid = hid::Hid::open(path, caps)?;
    match driver {
        Driver::Razer(b) => razer::Receiver::new(hid, b).battery(),
        Driver::Ask(m) => m.read(&hid),
        Driver::Logitech => models::logitech(&hid),
    }
    .map(Some)
}

#[derive(Clone, PartialEq, Default)]
struct Reading {
    level: Option<Level>,
    /// `ok`, `off`, `error`, `unsupported` or `none`; `disabled` when turned off.
    state: &'static str,
    name: String,
    /// For the log.
    note: String,
}

fn read() -> Reading {
    let all = hid::interfaces();
    let sound = sound_devices();
    let name = |id: hid::Id| sound.iter().find(|d| d.0 == id).map_or_else(|| format!("{:04X}:{:04X}", id.0, id.1), |d| d.1.clone());
    let mut found = Reading { state: "none", ..Default::default() };
    for (id, path) in &all {
        let Some((d, page)) = driver(*id) else { continue };
        let note = format!("receiver {:04X}:{:04X}", id.0, id.1);
        match ask(path, d, page) {
            Ok(None) => {}
            Ok(Some(Some(level))) => return Reading { level: Some(level), state: "ok", name: name(*id), note: note + " answers" },
            Ok(Some(None)) => found = Reading { level: None, state: "off", name: name(*id), note: note + ": headset is off, out of range or silent" },
            Err(e) => found = Reading { level: None, state: "error", name: name(*id), note: format!("{note}: {e}") },
        }
    }
    if let Some((p, name)) = bluetooth() {
        return Reading { level: Some((p, false)), state: "ok", name, note: "Bluetooth headset".into() };
    }
    if found.state == "none" {
        // A sound device with its own control channel is most likely a wireless headset.
        let other = sound.iter().find(|d| driver(d.0).is_none() && all.iter().any(|(id, path)| *id == d.0 && hid::caps(path).is_ok_and(|c| c.page >= 0xFF00)));
        if let Some((id, name)) = other {
            return Reading { level: None, state: "unsupported", name: name.clone(), note: format!("no reader for {:04X}:{:04X}", id.0, id.1) };
        }
        found.note = "no headset".into();
    }
    found
}

/// What the settings window shows: `headset.txt` for the state and, for a request
/// for support, `headset-report.txt` with sound devices and their interfaces.
/// Serial numbers and Bluetooth addresses are left out.
fn publish(r: &Reading) {
    let (level, charging) = r.level.unzip();
    let text = format!("state={}\nname={}\nlevel={}\ncharging={}\n", r.state, r.name, level.map_or(String::new(), |l| l.to_string()), charging.unwrap_or(false) as u8);
    let mut report = format!("Ultra Island {}\nstate: {} ({})\n", env!("CARGO_PKG_VERSION"), r.state, r.note);
    let all = hid::interfaces();
    for (id, name) in sound_devices() {
        report += &format!("\n{name}  {:04X}:{:04X}\n", id.0, id.1);
        for (_, path) in all.iter().filter(|i| i.0 == id) {
            report += &match hid::caps(path) {
                Ok(c) => format!("  page {:04X} usage {:04X} in {} out {}\n", c.page, c.usage, c.input, c.output),
                Err(e) => format!("  {e}\n"),
            };
        }
    }
    for (file, text) in [("headset.txt", text), ("headset-report.txt", report)] {
        let (path, tmp) = (crate::data_dir().join(file), crate::data_dir().join(format!("{file}.new")));
        if let Err(e) = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)) {
            crate::log(&format!("{file}: {e}"));
        }
    }
}

/// Posts `msg` whenever the value changes; wparam is read by `unpack`.
pub fn start(hwnd: HWND, msg: u32) {
    let hwnd = hwnd.0 as isize;
    std::thread::spawn(move || {
        let mut last = Reading::default();
        loop {
            let new = if ENABLED.load(Ordering::Relaxed) { read() } else { Reading { state: "disabled", note: "off".into(), ..Default::default() } };
            if new.note != last.note {
                crate::log(&format!("headset: {}", new.note));
            }
            if new.level != last.level {
                let w = new.level.map_or(0, |(p, c)| 0x10000 | (c as usize) << 8 | p as usize);
                let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), msg, WPARAM(w), LPARAM(0)) };
            }
            if new != last {
                publish(&new);
                last = new;
            }
            // Often enough to notice the charging cable soon.
            std::thread::sleep(Duration::from_secs(10));
        }
    });
}

pub fn unpack(w: WPARAM) -> Option<Level> {
    (w.0 & 0x10000 != 0).then_some((w.0 as u8, w.0 & 0x100 != 0))
}

const NAME: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0), pid: 14 };
/// The name the device gives itself, in any language of Windows.
const OWN_NAME: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x540B947E_8B40_45BC_A8A2_6A0B894CBDA2), pid: 4 };
const BT_BATTERY: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5), pid: 2 };
const BT_CONNECTED: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83DA6326_97A6_4088_9453_A1923F573B29), pid: 15 };

/// Ids of the connected devices of one kind, upper case.
fn devices(filter: PCWSTR, kind: u32) -> Vec<String> {
    unsafe {
        let (mut n, flags) = (0, kind | CM_GETIDLIST_FILTER_PRESENT);
        if CM_Get_Device_ID_List_SizeW(&mut n, filter, flags) != CR_SUCCESS {
            return vec![];
        }
        let mut list = vec![0u16; n as usize + 1024];
        if CM_Get_Device_ID_ListW(filter, &mut list, flags) != CR_SUCCESS {
            return vec![];
        }
        hid::strings(&list).into_iter().map(|s| s.to_ascii_uppercase()).collect()
    }
}

/// USB sound devices and their names.
fn sound_devices() -> Vec<(hid::Id, String)> {
    let mut v: Vec<(hid::Id, String)> = vec![];
    for d in devices(w!("{4d36e96c-e325-11ce-bfc1-08002be10318}"), CM_GETIDLIST_FILTER_CLASS) {
        let Some(id) = hid::id(&d).filter(|id| !v.iter().any(|x| x.0 == *id)) else { continue };
        let name = text(&d, &OWN_NAME).or_else(|| text(&d, &NAME)).unwrap_or_else(|| "USB audio".into());
        v.push((id, name));
    }
    v
}

/// Battery and name of the first connected hands-free Bluetooth device.
fn bluetooth() -> Option<(u8, String)> {
    let ids = devices(w!("BTHENUM"), CM_GETIDLIST_FILTER_ENUMERATOR);
    ids.iter().filter(|id| id.starts_with("BTHENUM\\{0000111E-")).find_map(|id| {
        let level = byte(id, &BT_BATTERY)?;
        // The level stays after the headset disconnects, so ask the device itself.
        let device = ids.iter().find(|d| d.strip_prefix("BTHENUM\\DEV_").and_then(|a| a.get(..12)).is_some_and(|a| id.contains(a)))?;
        (byte(device, &BT_CONNECTED)? != 0 && level <= 100).then(|| (level, text(device, &NAME).unwrap_or_else(|| "Bluetooth".into())))
    })
}

fn property(id: &str, key: &DEVPROPKEY, out: &mut [u8]) -> Option<usize> {
    unsafe {
        let mut node = 0;
        if CM_Locate_DevNodeW(&mut node, &HSTRING::from(id), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS {
            return None;
        }
        let (mut kind, mut n) = (DEVPROPTYPE::default(), out.len() as u32);
        (CM_Get_DevNode_PropertyW(node, key, &mut kind, Some(out.as_mut_ptr()), &mut n, 0) == CR_SUCCESS).then_some(n as usize)
    }
}
fn byte(id: &str, key: &DEVPROPKEY) -> Option<u8> {
    let mut b = [0];
    property(id, key, &mut b).filter(|n| *n == 1).map(|_| b[0])
}
fn text(id: &str, key: &DEVPROPKEY) -> Option<String> {
    let mut b = [0u8; 512];
    let n = property(id, key, &mut b)?;
    let s: Vec<u16> = b[..n].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    // One line per value in the files, so a name must not break it.
    let s: String = String::from_utf16_lossy(&s).chars().filter(|c| !c.is_control()).collect();
    (!s.trim().is_empty()).then(|| s.trim().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths() {
        assert_eq!(hid::id(r"\\?\HID#VID_1532&PID_0584&MI_03#7&1#{4d1e55b2}"), Some((0x1532, 0x0584)));
        assert_eq!(hid::id("nothing"), None);
        assert_eq!(unpack(WPARAM(0x10000 | 0x100 | 57)), Some((57, true)));
        assert_eq!(unpack(WPARAM(0)), None);
        assert!(driver((0x1532, 0x0574)).is_some_and(|d| d.1 == 0xFF14));
        assert!(driver((0x1532, 0x0099)).is_none());
    }
}
