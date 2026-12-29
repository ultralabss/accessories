//! Razer Barracuda receivers.
//!
//! Only read commands are sent. The one exception is the temporary "remote
//! mode", which makes some receivers pass them on to the headset.
use super::{hid::Hid, Level};
use std::{
    sync::atomic::{AtomicU8, Ordering},
    time::{Duration, Instant},
};
use windows::{core::*, Win32::Foundation::*};

pub const VENDOR: u16 = 0x1532;
const REPORT: usize = 64;
const LINK: u8 = 0x20;
const BATTERY: u8 = 0x21;
const CABLE: u8 = 0x2A;

/// How a receiver wraps the commands in USB reports.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bridge {
    /// Report 2, answers follow a two-byte header.
    Plain,
    /// Same as `Plain`, with a checksum and an explicit acknowledgement.
    Checked,
    /// Report 1, needs a greeting first.
    Greeted,
    /// Barracuda X Chroma: one addressed request and one reply per report.
    Chroma,
}

pub fn bridge(product: u16) -> Option<Bridge> {
    Some(match product {
        0x0584 => Bridge::Plain,            // Barracuda
        0x0550 => Bridge::Checked,          // Barracuda X (2022)
        0x0552 | 0x053A => Bridge::Greeted, // Barracuda X (2022) other receiver, Barracuda Pro
        0x0574 => Bridge::Chroma,           // Barracuda X Chroma
        _ => return None,
    })
}

impl Bridge {
    pub fn page(self) -> u16 {
        if self == Bridge::Chroma { 0xFF14 } else { 0xFF00 }
    }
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

/// Whether the link differs from the last full reading. A headset that is linked but gives no
/// level is not asked again and again.
fn changed(link: bool, on: bool, since: Duration) -> bool {
    link != on && (on || since >= Duration::from_secs(2))
}

pub struct Receiver {
    hid: Hid,
    bridge: Bridge,
    seq: u8,
    stream: Vec<u8>,
}

impl Receiver {
    pub fn new(hid: Hid, bridge: Bridge) -> Receiver {
        Receiver { hid, bridge, seq: 0, stream: vec![] }
    }

    fn send(&mut self, group: u8, body: &[u8]) -> Result<()> {
        self.seq = self.seq % 127 + 1;
        let r = request(self.bridge, group, self.seq, body);
        if self.bridge != Bridge::Checked {
            return self.hid.write(&r);
        }
        for _ in 0..5 {
            self.hid.write(&r)?;
            match self.hid.input_report(2)?[1] {
                b'O' => return Ok(()),
                b'F' => std::thread::sleep(Duration::from_millis(50)),
                _ => break,
            }
        }
        Err(ERROR_BUSY.into())
    }

    fn wait<T>(&mut self, ms: u64, pick: impl Fn(&[u8]) -> Option<T>) -> Result<Option<T>> {
        let (bridge, stream) = (self.bridge, &mut self.stream);
        self.hid.wait(ms, |r| {
            stream.extend_from_slice(payload(bridge, r));
            frames(stream).iter().find_map(|f| pick(f))
        })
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
        self.hid.write(&chroma_request(target, register))?;
        self.hid.wait(700, |r| chroma_value(r, target, register))
    }

    /// Returns when the headset has gone or come back, or the time is up. Listens to whatever
    /// the receiver sends by itself, and asks the receiver alone, not the headset, once a second.
    pub fn watch(&self, on: bool, until: Instant) -> Result<()> {
        const EVERY: Duration = Duration::from_secs(1);
        /// So that the log shows what this receiver tells without being asked.
        static NOTED: AtomicU8 = AtomicU8::new(0);
        let (start, mut asked) = (Instant::now(), Instant::now());
        while Instant::now() < until && super::ENABLED.load(Ordering::Relaxed) {
            if let Some(news) = self.hid.read(until.min(asked + EVERY))? {
                if NOTED.load(Ordering::Relaxed) < 12 {
                    NOTED.fetch_add(1, Ordering::Relaxed);
                    crate::log(&format!("receiver says {:02X?}", &news[..news.len().min(18)]));
                }
                // Some send many in a row.
                if asked.elapsed() < Duration::from_millis(200) {
                    continue;
                }
            }
            asked = Instant::now();
            if self.chroma(RECEIVER, LINK)?.is_some_and(|l| changed(l != 0, on, start.elapsed())) {
                crate::log(if on { "receiver: headset gone" } else { "receiver: headset here" });
                break;
            }
        }
        Ok(())
    }

    pub fn battery(&mut self) -> Result<Option<Level>> {
        if self.bridge == Bridge::Chroma {
            if self.chroma(RECEIVER, LINK)? == Some(0) {
                return Ok(None);
            }
            let Some(p) = self.chroma(HEADSET, BATTERY)?.filter(|p| *p <= 100) else { return Ok(None) };
            return Ok(Some((p, self.chroma(HEADSET, CABLE)? == Some(1))));
        }
        if self.bridge == Bridge::Greeted {
            self.hid.write(&[1, 0x40])?;
            self.hid.wait(500, |r| r.starts_with(&[1, 0x40]).then_some(()))?;
        }
        if self.remote(true)?.is_some_and(|status| status != 0) {
            return Ok(None);
        }
        let got = self.query();
        let _ = self.remote(false);
        got
    }

    fn query(&mut self) -> Result<Option<Level>> {
        // Without this check the receiver could repeat the last value of a headset that is off.
        if self.get(LINK, 600)? == Some(0) {
            return Ok(None);
        }
        let Some(p) = self.get(BATTERY, 1500)?.filter(|p| *p <= 100) else { return Ok(None) };
        Ok(Some((p, self.get(CABLE, 600)? == Some(1))))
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
    fn link() {
        let s = Duration::from_secs;
        assert!(changed(false, true, s(0)) && changed(true, false, s(2)));
        assert!(!changed(true, false, s(1)) && !changed(true, true, s(5)) && !changed(false, false, s(5)));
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
}
