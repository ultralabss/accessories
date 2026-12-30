//! Battery of wireless headphones: known USB receivers, and for Bluetooth
//! whatever Windows knows about the headset.
//!
//! Commands go only to receivers whose protocol is known, and only ones that
//! read. Anything else is just listed, so that its owner can ask for support.
mod airpods;
mod hid;
mod models;
mod razer;

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, Properties::*},
        Foundation::*,
        System::Com::*,
        UI::WindowsAndMessaging::PostMessageW,
    },
};

pub static ENABLED: AtomicBool = AtomicBool::new(true);

/// Percent and whether it charges.
pub type Level = (u8, bool);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Audio,
    Mouse,
    Keyboard,
    Gamepad,
    Case,
    Computer,
    Other,
}
impl Kind {
    fn guess(name: &str) -> Kind {
        let n = name.to_lowercase();
        let has = |w: &[&str]| w.iter().any(|w| n.contains(w));
        if has(&["mouse", "myš"]) {
            Kind::Mouse
        } else if has(&["keyboard", "keys", "kláves"]) {
            Kind::Keyboard
        } else if has(&["controller", "gamepad", "joy-con", "dualsense", "dualshock"]) {
            Kind::Gamepad
        } else if has(&["buds", "pods", "headphone", "headset", "earphone"]) {
            Kind::Audio
        } else {
            Kind::Other
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Device {
    pub name: String,
    pub level: Level,
    pub kind: Kind,
}

/// Everything connected that reported its battery; headphones first.
pub static DEVICES: Mutex<Vec<Device>> = Mutex::new(vec![]);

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
    devices: Vec<Device>,
}

fn read(listener: &mut Option<airpods::Listener>, link: &mut Option<Link>) -> Reading {
    let mut r = receiver(link);
    let mut devices = bluetooth(listener);
    // Headphones first; the order is stable otherwise.
    devices.sort_by_key(|d| (d.kind != Kind::Audio) as u8);
    if let Some(level) = r.level {
        // One headset can be connected both ways at once; the receiver knows more about it.
        if let Some(i) = devices.iter().position(|d| d.kind == Kind::Audio && same(&d.name, d.level, &r.name, level)) {
            devices.remove(i);
        }
    }
    match (r.level, devices.first().filter(|d| d.kind == Kind::Audio)) {
        (Some(level), _) => devices.insert(0, Device { name: r.name.clone(), level, kind: Kind::Audio }),
        (None, Some(d)) => r = Reading { level: Some(d.level), state: "ok", name: d.name.clone(), note: "Bluetooth headset".into(), ..Default::default() },
        _ => {}
    }
    r.devices = devices;
    r
}

/// Whether two connections lead to one headset: the same model with about the same battery.
/// Two headsets of one model stay apart as long as their batteries differ.
fn same(a: &str, x: Level, b: &str, y: Level) -> bool {
    let plain = |s: &str| {
        let s = s.to_lowercase().replace("2.4ghz", " ").replace("2.4 ghz", " ").replace("2.4", " ");
        let words = s.split(|c: char| !c.is_alphanumeric()).filter(|w| !matches!(*w, "" | "razer" | "steelseries" | "logitech" | "hyperx" | "corsair" | "bt" | "bluetooth" | "ble" | "le" | "wireless" | "headset" | "headphones" | "stereo" | "dongle" | "usb"));
        words.collect::<Vec<_>>().join(" ")
    };
    // Bluetooth often tells the level only in steps of ten.
    !plain(a).is_empty() && plain(a) == plain(b) && x.0.abs_diff(y.0) <= 20
}

/// A receiver that knows by itself whether its headset is there: its path and the last answer.
type Link = (String, bool);

/// The time between two readings, cut short when the receiver loses or finds its headset.
fn pause(link: &Option<Link>) {
    // Often enough to notice the charging cable soon.
    let until = Instant::now() + Duration::from_secs(10);
    if let Some((path, on)) = link {
        let watched = hid::caps(path).and_then(|c| hid::Hid::open(path, c)).and_then(|h| razer::Receiver::new(h, razer::Bridge::Chroma).watch(*on, until));
        if watched.is_ok() {
            return;
        }
        // Most likely unplugged; looks again soon.
        return std::thread::sleep(Duration::from_secs(1));
    }
    std::thread::sleep(until.saturating_duration_since(Instant::now()));
}

/// Headphones with their own USB receiver.
fn receiver(link: &mut Option<Link>) -> Reading {
    *link = None;
    let all = hid::interfaces();
    let sound = sound_devices();
    let name = |id: hid::Id| sound.iter().find(|d| d.0 == id).map_or_else(|| format!("{:04X}:{:04X}", id.0, id.1), |d| d.1.clone());
    let mut found = Reading { state: "none", ..Default::default() };
    for (id, path) in &all {
        let Some((d, page)) = driver(*id) else { continue };
        let watched = matches!(d, Driver::Razer(razer::Bridge::Chroma));
        let note = format!("receiver {:04X}:{:04X}", id.0, id.1);
        let answer = ask(path, d, page);
        if let (true, Ok(Some(level))) = (watched, &answer) {
            *link = Some((path.clone(), level.is_some()));
        }
        match answer {
            Ok(None) => {}
            Ok(Some(Some(level))) => return Reading { level: Some(level), state: "ok", name: name(*id), note: note + " answers", ..Default::default() },
            Ok(Some(None)) => found = Reading { level: None, state: "off", name: name(*id), note: note + ": headset is off, out of range or silent", ..Default::default() },
            Err(e) => found = Reading { level: None, state: "error", name: name(*id), note: format!("{note}: {e}"), ..Default::default() },
        }
    }
    if found.state == "none" {
        // A sound device with its own control channel is most likely a wireless headset.
        let other = sound.iter().find(|d| driver(d.0).is_none() && all.iter().any(|(id, path)| *id == d.0 && hid::caps(path).is_ok_and(|c| c.page >= 0xFF00)));
        if let Some((id, name)) = other {
            return Reading { level: None, state: "unsupported", name: name.clone(), note: format!("no reader for {:04X}:{:04X}", id.0, id.1), ..Default::default() };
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

/// For the widgets, which show the batteries of everything that is connected.
fn tell(all: &[Device]) {
    let line = |d: &Device| format!("{}\t{}\t{}\t{}\n", format!("{:?}", d.kind).to_lowercase(), d.level.0, d.level.1 as u8, d.name.replace(['\t', '\n', '\r'], " "));
    let (path, tmp) = (crate::data_dir().join("devices.txt"), crate::data_dir().join("devices.txt.new"));
    if let Err(e) = std::fs::write(&tmp, all.iter().map(line).collect::<String>()).and_then(|_| std::fs::rename(&tmp, path)) {
        crate::log(&format!("devices.txt: {e}"));
    }
}

/// Posts `msg` whenever the value changes; wparam is read by `unpack`.
pub fn start(hwnd: HWND, msg: u32) {
    let hwnd = hwnd.0 as isize;
    std::thread::spawn(move || {
        // For the Bluetooth listener.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut last = Reading::default();
        // What an earlier run left there is out of date.
        tell(&[]);
        let (mut listener, mut link) = (None, None);
        loop {
            let new = if ENABLED.load(Ordering::Relaxed) { read(&mut listener, &mut link) } else { Reading { state: "disabled", note: "off".into(), ..Default::default() } };
            if new.note != last.note {
                crate::log(&format!("headset: {}", new.note));
            }
            if new.level != last.level || new.devices != last.devices {
                tell(&new.devices);
                *DEVICES.lock().unwrap() = new.devices.clone();
                let w = new.level.map_or(0, |(p, c)| 0x10000 | (c as usize) << 8 | p as usize);
                let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), msg, WPARAM(w), LPARAM(0)) };
            }
            if new != last {
                publish(&new);
                last = new;
            }
            pause(&link.take());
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

/// Everything connected over Bluetooth whose level Windows knows, and AirPods.
fn bluetooth(listener: &mut Option<airpods::Listener>) -> Vec<Device> {
    let ids: Vec<String> = [w!("BTHENUM"), w!("BTHLE"), w!("BTHLEDEVICE")].into_iter().flat_map(|e| devices(e, CM_GETIDLIST_FILTER_ENUMERATOR)).collect();
    let (mut found, mut apple): (Vec<Device>, _) = (vec![], false);
    for device in &ids {
        let Some(address) = address(device) else { continue };
        // The level stays after a device disconnects, so ask whether it is here.
        if byte(device, &BT_CONNECTED).unwrap_or(0) == 0 {
            continue;
        }
        let mine: Vec<_> = ids.iter().filter(|id| id.contains(address)).collect();
        let name = text(device, &NAME).unwrap_or_else(|| "Bluetooth".into());
        let model = mine.iter().find_map(|id| u16::from_str_radix(id.split_once("VID&0001004C_PID&")?.1.get(..4)?, 16).ok());
        if let Some(model) = model {
            apple = true;
            let v = airpods::devices(model, &name);
            if !v.is_empty() {
                found.extend(v);
                continue;
            }
        }
        // Both radios of one device may be listed.
        if found.iter().any(|d| d.name == name) {
            continue;
        }
        if let Some(level) = mine.iter().find_map(|id| byte(id, &BT_BATTERY)).filter(|l| *l <= 100) {
            let kind = if mine.iter().any(|id| id.starts_with("BTHENUM\\{0000111E-")) { Kind::Audio } else { Kind::guess(&name) };
            found.push(Device { name, level: (level, false), kind });
        }
    }
    if !apple {
        *listener = None;
    } else if listener.is_none() {
        *listener = airpods::Listener::start().map_err(|e| crate::log(&format!("AirPods: {e}"))).ok();
    }
    found
}

/// Address inside the id of a Bluetooth device itself, not of one of its services.
fn address(id: &str) -> Option<&str> {
    let a = id.strip_prefix("BTHENUM\\DEV_").or_else(|| id.strip_prefix("BTHLE\\DEV_"))?.get(..12)?;
    a.bytes().all(|b| b.is_ascii_hexdigit()).then_some(a)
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
    fn one_headset_connected_twice() {
        let at = |l| (l, false);
        assert!(same("Razer Barracuda X Chroma (BT)", at(95), "Barracuda X Chroma", at(95)));
        assert!(same("Barracuda X Chroma", at(90), "Razer Barracuda X Chroma 2.4GHz", (97, true)));
        assert!(!same("Barracuda X Chroma", at(40), "Barracuda X Chroma", at(95)), "two of them");
        assert!(!same("Arctis Nova 7", at(50), "Arctis Nova 5", at(50)));
        assert!(!same("Bluetooth", at(50), "USB headset", at(50)));
    }

    #[test]
    fn paths() {
        assert_eq!(hid::id(r"\\?\HID#VID_1532&PID_0584&MI_03#7&1#{4d1e55b2}"), Some((0x1532, 0x0584)));
        assert_eq!(hid::id("nothing"), None);
        assert_eq!(unpack(WPARAM(0x10000 | 0x100 | 57)), Some((57, true)));
        assert_eq!(unpack(WPARAM(0)), None);
        assert!(driver((0x1532, 0x0574)).is_some_and(|d| d.1 == 0xFF14));
        assert!(driver((0x1532, 0x0099)).is_none());
        assert_eq!(address("BTHENUM\\DEV_AABBCCDDEEFF\\7&1&0&BLUETOOTHDEVICE_AABBCCDDEEFF"), Some("AABBCCDDEEFF"));
        assert_eq!(address("BTHENUM\\{0000111E-0000-1000-8000-00805F9B34FB}_VID&0001004C_PID&200E\\7&1&0&AABBCCDDEEFF_C00000000"), None);
        assert_eq!((Kind::guess("MX Master 3 Mouse"), Kind::guess("Xbox Wireless Controller"), Kind::guess("Pixel 9")), (Kind::Mouse, Kind::Gamepad, Kind::Other));
    }
}
