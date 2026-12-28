//! Battery of wireless headphones: Razer Barracuda through its USB receiver,
//! anything else through what Windows knows about Bluetooth headsets.
//!
//! Only read commands are sent to the receiver. The one exception is the
//! temporary "remote mode", which makes it pass them on to the headset.
use std::{
    collections::BTreeSet,
    ffi::c_void,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*, Properties::*},
        Foundation::*,
        Storage::FileSystem::*,
        System::{Threading::*, IO::*},
        UI::WindowsAndMessaging::PostMessageW,
    },
};

pub static ENABLED: AtomicBool = AtomicBool::new(true);

const REPORT: usize = 64;
const LINK: u8 = 0x20;
const BATTERY: u8 = 0x21;
const CABLE: u8 = 0x2A;

/// How a receiver wraps the commands in USB reports.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Bridge {
    /// Report 2, answers follow a two-byte header.
    Plain,
    /// Same as `Plain`, with a checksum and an explicit acknowledgement.
    Checked,
    /// Report 1, needs a greeting first.
    Greeted,
    /// Barracuda X Chroma: one addressed request and one reply per report.
    Chroma,
}

fn bridge(product: u16) -> Option<Bridge> {
    Some(match product {
        0x0584 => Bridge::Plain,            // Barracuda
        0x0550 => Bridge::Checked,          // Barracuda X (2022)
        0x0552 | 0x053A => Bridge::Greeted, // Barracuda X (2022) other receiver, Barracuda Pro
        0x0574 => Bridge::Chroma,           // Barracuda X Chroma
        _ => return None,
    })
}

/// Posts `msg` whenever the value changes; wparam is read by `unpack`.
pub fn start(hwnd: HWND, msg: u32) {
    let hwnd = hwnd.0 as isize;
    std::thread::spawn(move || {
        let (mut last, mut told) = (None, String::new());
        loop {
            let (value, state) = if ENABLED.load(Ordering::Relaxed) { read() } else { (None, "off".into()) };
            if state != told {
                crate::log(&format!("headset: {state}"));
                told = state;
            }
            if value != last {
                last = value;
                let w = value.map_or(0, |(p, c)| 0x10000 | (c as usize) << 8 | p as usize);
                let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), msg, WPARAM(w), LPARAM(0)) };
            }
            std::thread::park_timeout(Duration::from_secs(if value.is_some() { 60 } else { 15 }));
        }
    });
}

pub fn unpack(w: WPARAM) -> Option<(u8, bool)> {
    (w.0 & 0x10000 != 0).then_some((w.0 as u8, w.0 & 0x100 != 0))
}

/// Percent and charging, and a line for the log.
fn read() -> (Option<(u8, bool)>, String) {
    let (mut state, mut others) = (String::new(), BTreeSet::new());
    for path in razer_interfaces() {
        let Some(product) = product(&path) else { continue };
        let Some(bridge) = bridge(product) else {
            others.insert(format!("{product:04X}"));
            continue;
        };
        match Receiver::open(&path, bridge) {
            Ok(None) => {}
            Ok(Some(mut r)) => match r.battery() {
                Ok(Some(v)) => return (Some(v), format!("receiver {product:04X} answers")),
                Ok(None) => state = format!("receiver {product:04X}: headset is off or out of range"),
                Err(e) => state = format!("receiver {product:04X}: {e}"),
            },
            Err(e) => state = format!("receiver {product:04X}: {e}"),
        }
    }
    if let Some(p) = bluetooth() {
        return (Some((p, false)), "Bluetooth headset".into());
    }
    if state.is_empty() {
        state = "no supported headset".into();
        if !others.is_empty() {
            state += &format!(", other Razer devices: {}", others.into_iter().collect::<Vec<_>>().join(" "));
        }
    }
    (None, state)
}

fn product(path: &str) -> Option<u16> {
    let p = path.to_ascii_lowercase();
    let at = p.find("pid_")? + 4;
    u16::from_str_radix(p.get(at..at + 4)?, 16).ok()
}

fn razer_interfaces() -> Vec<String> {
    unsafe {
        let hid = HidD_GetHidGuid();
        let mut n = 0;
        if CM_Get_Device_Interface_List_SizeW(&mut n, &hid, None, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        // A device may be plugged in between the two calls.
        let mut list = vec![0u16; n as usize + 1024];
        if CM_Get_Device_Interface_ListW(&hid, None, &mut list, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        strings(&list).into_iter().filter(|p| p.to_ascii_lowercase().contains("vid_1532")).collect()
    }
}

/// Splits a list of zero-terminated strings.
fn strings(list: &[u16]) -> Vec<String> {
    list.split(|c| *c == 0).take_while(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
}

/// The checksum the receiver expects (CRC-16/XMODEM).
fn crc(data: &[u8]) -> u16 {
    data.iter().fold(0, |crc, b| (0..8).fold(crc ^ (*b as u16) << 8, |c, _| if c & 0x8000 != 0 { c << 1 ^ 0x1021 } else { c << 1 }))
}

/// One report carrying `50 41 group sequence body`.
fn request(bridge: Bridge, group: u8, seq: u8, body: &[u8]) -> [u8; REPORT] {
    let mut r = [0; REPORT];
    let at = if bridge == Bridge::Greeted { 3 } else { 5 };
    r[..3].copy_from_slice(&[if bridge == Bridge::Greeted { 1 } else { 2 }, 0x80, body.len() as u8 + 4]);
    r[at..at + 4].copy_from_slice(&[0x50, 0x41, group, seq]);
    r[at + 4..at + 4 + body.len()].copy_from_slice(body);
    if bridge == Bridge::Checked {
        let c = crc(&r).to_le_bytes();
        r[3..5].copy_from_slice(&c);
    }
    r
}

const RECEIVER: u8 = 0x00;
const HEADSET: u8 = 0x80;

/// Read request of the Chroma receiver. The top bit of `register` would turn it into a write.
fn chroma_request(target: u8, register: u8) -> [u8; REPORT] {
    let mut r = [0; REPORT];
    (r[0], r[2], r[6], r[9], r[10]) = (2, 0x60, 4, target, register & 0x7F);
    r[62] = r[..62].iter().fold(0, |a, b| a ^ b);
    r
}

/// Value from the reply to `chroma_request`; `None` for anything else the receiver reports.
fn chroma_value(r: &[u8], target: u8, register: u8) -> Option<u8> {
    match r {
        [2, 2, 0x60, _, _, _, _, _, 0x80, from, reg, 1, len, v, ..] if *from == target && *reg == register && *len > 0 => Some(*v),
        _ => None,
    }
}

/// The part of an answering report that belongs to the headset's stream.
fn payload(bridge: Bridge, r: &[u8]) -> &[u8] {
    let (head, len) = match (bridge, r) {
        (Bridge::Greeted, [1, 0x80, n, ..]) => (3, *n as usize),
        (Bridge::Plain | Bridge::Checked, [2, n, ..]) => (2, *n as usize),
        _ => return &[],
    };
    &r[head..(head + len).min(r.len())]
}

/// Takes complete `50 49` frames off the front of the stream. A frame may be
/// split between reports and a report may hold several.
fn frames(buf: &mut Vec<u8>) -> Vec<Vec<u8>> {
    let mut out = vec![];
    while let Some(at) = buf.windows(2).position(|w| w == [0x50, 0x49]) {
        buf.drain(..at);
        if buf.len() < 10 {
            return out;
        }
        let end = 10 + u16::from_le_bytes([buf[8], buf[9]]) as usize;
        if end > 1024 {
            buf.drain(..2);
            continue;
        }
        if buf.len() < end {
            return out;
        }
        out.push(buf.drain(..end).collect());
    }
    // Nothing usable, except perhaps the first half of a header.
    let half = buf.last() == Some(&0x50);
    buf.clear();
    if half {
        buf.push(0x50);
    }
    out
}

/// Value from the reply to a read of `register`.
fn value(frame: &[u8], register: u8) -> Option<u8> {
    match frame {
        [0x50, 0x49, 8, _, _, _, _, _, _, _, reg, 1, len, v, ..] if *reg == register && *len > 0 => Some(*v),
        _ => None,
    }
}

struct Receiver {
    file: Owned<HANDLE>,
    event: Owned<HANDLE>,
    bridge: Bridge,
    seq: u8,
    stream: Vec<u8>,
}

impl Receiver {
    /// `None` when this interface is not the one that takes commands.
    fn open(path: &str, bridge: Bridge) -> Result<Option<Receiver>> {
        let path = HSTRING::from(path);
        let open = |access: u32| unsafe { CreateFileW(&path, access, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).map(|h| Owned::new(h)) };
        unsafe {
            // Media-key interfaces belong to Windows, so look before asking for access.
            let look = open(0)?;
            let mut data = PHIDP_PREPARSED_DATA::default();
            if !HidD_GetPreparsedData(*look, &mut data) {
                return Err(Error::from_thread());
            }
            let mut caps = HIDP_CAPS::default();
            let ok = HidP_GetCaps(data, &mut caps) == HIDP_STATUS_SUCCESS;
            let _ = HidD_FreePreparsedData(data);
            if !ok || caps.UsagePage != (if bridge == Bridge::Chroma { 0xFF14 } else { 0xFF00 }) || caps.InputReportByteLength as usize != REPORT || caps.OutputReportByteLength as usize != REPORT {
                return Ok(None);
            }
            let file = open(GENERIC_READ.0 | GENERIC_WRITE.0)?;
            let event = Owned::new(CreateEventW(None, true, false, None)?);
            let _ = HidD_FlushQueue(*file);
            Ok(Some(Receiver { file, event, bridge, seq: 0, stream: vec![] }))
        }
    }

    /// Finishes an overlapped call. `false` on timeout.
    fn finish(&self, started: Result<()>, o: &OVERLAPPED, timeout: Duration) -> Result<bool> {
        unsafe {
            if let Err(e) = started {
                if e.code() != ERROR_IO_PENDING.to_hresult() {
                    return Err(e);
                }
            }
            if WaitForSingleObject(*self.event, timeout.as_millis() as u32) != WAIT_OBJECT_0 {
                let _ = CancelIoEx(*self.file, Some(o));
            }
            // Waits for the cancelled call too, because it still owns the buffer.
            let mut n = 0;
            match GetOverlappedResult(*self.file, o, &mut n, true) {
                Ok(()) => Ok(true),
                Err(e) if e.code() == ERROR_OPERATION_ABORTED.to_hresult() => Ok(false),
                Err(e) => Err(e),
            }
        }
    }

    fn write(&self, r: &[u8; REPORT]) -> Result<()> {
        let mut o = OVERLAPPED { hEvent: *self.event, ..Default::default() };
        let started = unsafe { WriteFile(*self.file, Some(r), None, Some(&mut o)) };
        if self.finish(started, &o, Duration::from_millis(800))? { Ok(()) } else { Err(ERROR_TIMEOUT.into()) }
    }

    fn read(&self, until: Instant) -> Result<Option<[u8; REPORT]>> {
        let mut r = [0; REPORT];
        let mut o = OVERLAPPED { hEvent: *self.event, ..Default::default() };
        let started = unsafe { ReadFile(*self.file, Some(&mut r), None, Some(&mut o)) };
        let done = self.finish(started, &o, until.saturating_duration_since(Instant::now()))?;
        Ok(done.then_some(r))
    }

    fn send(&mut self, group: u8, body: &[u8]) -> Result<()> {
        self.seq = self.seq % 127 + 1;
        let r = request(self.bridge, group, self.seq, body);
        if self.bridge != Bridge::Checked {
            return self.write(&r);
        }
        for _ in 0..5 {
            self.write(&r)?;
            let mut ack = [0u8; REPORT];
            ack[0] = 2;
            if !unsafe { HidD_GetInputReport(*self.file, ack.as_mut_ptr() as *mut c_void, REPORT as u32) } {
                return Err(Error::from_thread());
            }
            match ack[1] {
                b'O' => return Ok(()),
                b'F' => std::thread::sleep(Duration::from_millis(50)),
                _ => break,
            }
        }
        Err(ERROR_BUSY.into())
    }

    fn wait<T>(&mut self, timeout: u64, pick: impl Fn(&[u8]) -> Option<T>) -> Result<Option<T>> {
        let until = Instant::now() + Duration::from_millis(timeout);
        while Instant::now() < until {
            let Some(r) = self.read(until)? else { break };
            self.stream.extend_from_slice(payload(self.bridge, &r));
            if let Some(v) = frames(&mut self.stream).iter().find_map(|f| pick(f)) {
                return Ok(Some(v));
            }
        }
        Ok(None)
    }

    fn get(&mut self, register: u8, timeout: u64) -> Result<Option<u8>> {
        self.send(8, &[3, register, 0, 0])?;
        self.wait(timeout, |f| value(f, register))
    }

    fn remote(&mut self, on: bool) -> Result<Option<u8>> {
        self.send(0x0E, &[2, 0xE1, on as u8])?;
        self.wait(400, |f| (f.len() > 12 && f[10] == 0x0E).then(|| f[12]))
    }

    fn chroma(&self, target: u8, register: u8) -> Result<Option<u8>> {
        self.write(&chroma_request(target, register))?;
        let until = Instant::now() + Duration::from_millis(700);
        while let Some(r) = self.read(until)? {
            if let Some(v) = chroma_value(&r, target, register) {
                return Ok(Some(v));
            }
        }
        Ok(None)
    }

    fn battery(&mut self) -> Result<Option<(u8, bool)>> {
        if self.bridge == Bridge::Chroma {
            if self.chroma(RECEIVER, LINK)? == Some(0) {
                return Ok(None);
            }
            let Some(p) = self.chroma(HEADSET, BATTERY)?.filter(|p| *p <= 100) else { return Ok(None) };
            return Ok(Some((p, self.chroma(HEADSET, CABLE)? == Some(1))));
        }
        if self.bridge == Bridge::Greeted {
            let mut hello = [0; REPORT];
            hello[..2].copy_from_slice(&[1, 0x40]);
            self.write(&hello)?;
            let until = Instant::now() + Duration::from_millis(500);
            while let Some(r) = self.read(until)? {
                if r[..2] == [1, 0x40] {
                    break;
                }
            }
        }
        if self.remote(true)?.is_some_and(|status| status != 0) {
            return Ok(None);
        }
        let got = self.query();
        let _ = self.remote(false);
        got
    }

    fn query(&mut self) -> Result<Option<(u8, bool)>> {
        // Without this check the receiver could repeat the last value of a headset that is off.
        if self.get(LINK, 600)? == Some(0) {
            return Ok(None);
        }
        let Some(p) = self.get(BATTERY, 1500)?.filter(|p| *p <= 100) else { return Ok(None) };
        Ok(Some((p, self.get(CABLE, 600)? == Some(1))))
    }
}

const BT_BATTERY: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5), pid: 2 };
const BT_CONNECTED: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83DA6326_97A6_4088_9453_A1923F573B29), pid: 15 };

/// Battery of the first connected hands-free Bluetooth device.
fn bluetooth() -> Option<u8> {
    unsafe {
        let (filter, flags) = (w!("BTHENUM"), CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT);
        let mut n = 0;
        if CM_Get_Device_ID_List_SizeW(&mut n, filter, flags) != CR_SUCCESS {
            return None;
        }
        let mut list = vec![0u16; n as usize + 1024];
        if CM_Get_Device_ID_ListW(filter, &mut list, flags) != CR_SUCCESS {
            return None;
        }
        let ids: Vec<_> = strings(&list).into_iter().map(|s| s.to_ascii_uppercase()).collect();
        ids.iter().filter(|id| id.starts_with("BTHENUM\\{0000111E-")).find_map(|id| {
            let level = property(id, &BT_BATTERY)?;
            // The level stays after the headset disconnects, so ask the device itself.
            let device = ids.iter().find(|d| d.strip_prefix("BTHENUM\\DEV_").and_then(|a| a.get(..12)).is_some_and(|a| id.contains(a)))?;
            (property(device, &BT_CONNECTED)? != 0 && level <= 100).then_some(level)
        })
    }
}

/// A one-byte property of a device.
fn property(id: &str, key: &DEVPROPKEY) -> Option<u8> {
    unsafe {
        let mut node = 0;
        if CM_Locate_DevNodeW(&mut node, &HSTRING::from(id), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS {
            return None;
        }
        let (mut kind, mut v, mut n) = (DEVPROPTYPE::default(), 0u8, 1);
        (CM_Get_DevNode_PropertyW(node, key, &mut kind, Some(&mut v), &mut n, 0) == CR_SUCCESS && n == 1).then_some(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests() {
        assert_eq!(crc(b"123456789"), 0x31C3);
        let r = request(Bridge::Plain, 8, 0, &[3, BATTERY, 0, 0]);
        assert_eq!(r[..13], [2, 0x80, 8, 0, 0, 0x50, 0x41, 8, 0, 3, 0x21, 0, 0]);
        let r = request(Bridge::Greeted, 0x0E, 7, &[2, 0xE1, 1]);
        assert_eq!(r[..11], [1, 0x80, 7, 0x50, 0x41, 0x0E, 7, 2, 0xE1, 1, 0]);
        let mut r = request(Bridge::Checked, 8, 1, &[3, BATTERY, 0, 0]);
        let sent = u16::from_le_bytes([r[3], r[4]]);
        r[3..5].fill(0);
        assert_eq!(sent, crc(&r));
    }

    #[test]
    fn replies() {
        // An acknowledgement and the battery reply in one report, then a report split in two.
        let ack = [0x50, 0x49, 1, 0, 0, 0, 0, 1, 3, 0, 0x0E, 0x84, 0];
        let reply = [0x50, 0x49, 8, 0, 0, 0, 0, 1, 4, 0, BATTERY, 1, 1, 38];
        let mut r = vec![2, (ack.len() + reply.len()) as u8];
        r.extend([&ack[..], &reply[..]].concat());
        r.resize(REPORT, 0);
        let mut buf = payload(Bridge::Checked, &r).to_vec();
        let f = frames(&mut buf);
        assert_eq!(f, [ack.to_vec(), reply.to_vec()]);
        assert_eq!((value(&f[0], BATTERY), value(&f[1], BATTERY), value(&f[1], CABLE)), (None, Some(38), None));
        assert!(buf.is_empty());

        assert!(payload(Bridge::Greeted, &r).is_empty());
        buf.extend(&reply[..1]);
        assert!(frames(&mut buf).is_empty());
        buf.extend(&reply[1..9]);
        assert!(frames(&mut buf).is_empty());
        buf.extend(&reply[9..]);
        assert_eq!(frames(&mut buf), [reply.to_vec()]);
    }

    #[test]
    fn chroma() {
        let r = chroma_request(HEADSET, BATTERY);
        assert_eq!(r[..12], [2, 0, 0x60, 0, 0, 0, 4, 0, 0, 0x80, BATTERY, 0]);
        assert_eq!(r[62], 2 ^ 0x60 ^ 4 ^ 0x80 ^ BATTERY);
        let mut a = [0; REPORT];
        // Captured from a real headset at 23 %.
        a[..14].copy_from_slice(&[2, 2, 0x60, 0, 0, 0, 5, 0, 0x80, HEADSET, BATTERY, 1, 1, 23]);
        assert_eq!(chroma_value(&a, HEADSET, BATTERY), Some(23));
        assert_eq!(chroma_value(&a, HEADSET, CABLE), None);
        assert_eq!(chroma_value(&a, RECEIVER, BATTERY), None);
        a[1] = 5;
        assert_eq!(chroma_value(&a, HEADSET, BATTERY), None);
    }

    #[test]
    fn paths() {
        assert_eq!(product(r"\\?\HID#VID_1532&PID_0584&MI_03#7&1#{4d1e55b2}"), Some(0x0584));
        assert_eq!(product("nothing"), None);
        assert_eq!(unpack(WPARAM(0x10000 | 0x100 | 57)), Some((57, true)));
        assert_eq!(unpack(WPARAM(0)), None);
    }
}
