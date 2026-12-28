//! Receivers that answer a fixed question, one entry per protocol. Adding a
//! headset usually means adding a line here.
//!
//! The Barracuda X Chroma was checked on a real headset. The others follow public
//! descriptions of the protocols and wait for a user with the hardware.
use super::{hid::Hid, Level};
use windows::core::Result;

pub struct Ask {
    pub vendor: u16,
    pub products: &'static [u16],
    pub page: u16,
    /// Each request and how its reply starts.
    steps: &'static [(&'static [u8], &'static [u8])],
    /// Gets one reply per step. `None` when the headset is off.
    level: fn(&[Vec<u8>]) -> Option<Level>,
}

fn at(r: &[u8], i: usize) -> u8 {
    r.get(i).copied().unwrap_or(0)
}
fn percent(v: u8, charging: bool) -> Option<Level> {
    (v <= 100).then_some((v, charging))
}
/// A coarse battery scale from 0 to `max`.
fn scale(v: u8, max: u8, charging: bool) -> Option<Level> {
    Some(((v.min(max) as u32 * 100 / max as u32) as u8, charging))
}

const STEELSERIES: u16 = 0x1038;
const HYPERX: u16 = 0x03F0;
const CORSAIR: u16 = 0x1B1C;

pub static MODELS: &[Ask] = &[
    // Arctis 1, 1 Xbox, 7X, 7P
    Ask { vendor: STEELSERIES, products: &[0x12B3, 0x12B6, 0x12D7, 0x12D5], page: 0xFF43, steps: &[(&[0x06, 0x12], &[0x06, 0x12])], level: |r| if at(&r[0], 2) == 1 { None } else { percent(at(&r[0], 3), false) } },
    // Arctis 7, 7 (2019), Pro
    Ask { vendor: STEELSERIES, products: &[0x1260, 0x12AD, 0x1252, 0x1280], page: 0xFF43, steps: &[(&[0x06, 0x18], &[0x06, 0x18])], level: |r| percent(at(&r[0], 2), false) },
    // Arctis 7+
    Ask { vendor: STEELSERIES, products: &[0x220E, 0x2212, 0x2216, 0x2236], page: 0xFFC0, steps: &[(&[0, 0xB0], &[0xB0])], level: |r| if at(&r[0], 1) == 1 { None } else { scale(at(&r[0], 2), 4, at(&r[0], 3) == 1) } },
    // Arctis Nova 3P, 3X, 5, 5X
    Ask { vendor: STEELSERIES, products: &[0x2269, 0x226D, 0x2232, 0x2253], page: 0xFFC0, steps: &[(&[0, 0xB0], &[0xB0])], level: |r| if at(&r[0], 1) == 2 { None } else { percent(at(&r[0], 3), at(&r[0], 4) == 1) } },
    // Arctis Nova 7 family, first firmware with five steps
    Ask { vendor: STEELSERIES, products: &[0x2202, 0x2206, 0x220A, 0x223A, 0x227A, 0x22A4], page: 0xFFC0, steps: &[(&[0, 0xB0], &[0xB0])], level: |r| if at(&r[0], 3) == 0 { None } else { scale(at(&r[0], 2), 4, at(&r[0], 3) < 3) } },
    // Arctis Nova 7 family, percent
    Ask { vendor: STEELSERIES, products: &[0x22A1, 0x227E, 0x2258, 0x229E, 0x22AD, 0x22A9, 0x22A5, 0x22A7, 0x2298], page: 0xFFC0, steps: &[(&[0, 0xB0], &[0xB0])], level: |r| if at(&r[0], 3) == 0 { None } else { percent(at(&r[0], 2), at(&r[0], 3) < 3) } },
    // Arctis Nova Pro Wireless
    Ask { vendor: STEELSERIES, products: &[0x12E0, 0x12E5], page: 0xFFC0, steps: &[(&[0x06, 0xB0], &[0x06, 0xB0])], level: |r| if at(&r[0], 15) == 1 { None } else { scale(at(&r[0], 6), 8, at(&r[0], 15) == 2) } },
    // HyperX Cloud II Wireless
    Ask {
        vendor: HYPERX,
        products: &[0x0696, 0x018B],
        page: 0xFF90,
        steps: &[(&[0x06, 0xFF, 0xBB, 0x02], &[0x06, 0xFF, 0xBB, 0x02]), (&[0x06, 0xFF, 0xBB, 0x03], &[0x06, 0xFF, 0xBB, 0x03])],
        level: |r| percent(at(&r[0], 7), at(&r[1], 4) == 1),
    },
    // HyperX Cloud III S Wireless
    Ask {
        vendor: HYPERX,
        products: &[0x02CC],
        page: 0x01C0,
        steps: &[(&[0x0C, 2, 3, 1, 0, 0x02], &[0x0C, 2, 3, 1, 0, 0x02]), (&[0x0C, 2, 3, 1, 0, 0x06], &[0x0C, 2, 3, 1, 0, 0x06]), (&[0x0C, 2, 3, 1, 0, 0x48], &[0x0C, 2, 3, 1, 0, 0x48])],
        level: |r| if at(&r[0], 6) != 2 { None } else { percent(at(&r[1], 6), at(&r[2], 6) == 1) },
    },
    // Corsair Void, HS70, Virtuoso
    Ask {
        vendor: CORSAIR,
        products: &[0x1B1C, 0x1B27, 0x0A14, 0x0A16, 0x0A17, 0x0A1D, 0x0A1A, 0x1B2A, 0x1B23, 0x1B29, 0x0A55, 0x0A51, 0x0A52, 0x0A38, 0x0A4F, 0x0A2B, 0x0A75, 0x0A56],
        page: 0xFFC5,
        steps: &[(&[0xC9, 0x64], &[0x64])],
        // The top bit of the level tells that the microphone is up.
        level: |r| match at(&r[0], 4) {
            s @ (1 | 2 | 4 | 5) => percent(at(&r[0], 2) & 0x7F, s >= 4),
            _ => None,
        },
    },
];

impl Ask {
    pub fn read(&self, hid: &Hid) -> Result<Option<Level>> {
        let mut replies = vec![];
        for (request, start) in self.steps {
            hid.write(request)?;
            let Some(r) = hid.wait(700, |r| reply(r, start))? else { return Ok(None) };
            replies.push(r);
        }
        Ok((self.level)(&replies))
    }
}

/// A report that begins as expected. Reports without an id arrive with a zero in its place.
fn reply(r: &[u8], start: &[u8]) -> Option<Vec<u8>> {
    let r = if r.first() == Some(&0) { &r[1..] } else { r };
    r.starts_with(start).then(|| r.to_vec())
}

// Logitech headsets describe themselves (HID++ 2.0), so one reader covers them all.

pub const LOGITECH: u16 = 0x046D;
/// Product numbers Logitech gives to audio devices.
pub const LOGITECH_AUDIO: std::ops::RangeInclusive<u16> = 0x0A00..=0x0BFF;
pub const HIDPP_PAGE: u16 = 0xFF43;
/// Marks our requests; the reply repeats it.
const MARK: u8 = 0x0A;

fn call(hid: &Hid, feature: u8, function: u8, args: [u8; 2]) -> Result<Option<Vec<u8>>> {
    let head = [0x11, 0xFF, feature, function << 4 | MARK];
    let mut r = vec![0; 20];
    r[..4].copy_from_slice(&head);
    r[4..6].copy_from_slice(&args);
    hid.write(&r)?;
    // The outer value ends the wait, the inner one is missing after an error reply.
    let answer = hid.wait(700, |r| match r {
        [0x11, 0xFF, 0xFF, f, m, ..] if *f == feature && *m == head[3] => Some(None),
        _ if r.starts_with(&head) && r.len() >= 7 => Some(Some(r[4..].to_vec())),
        _ => None,
    })?;
    Ok(answer.flatten())
}

pub fn logitech(hid: &Hid) -> Result<Option<Level>> {
    // Battery features, the most exact first, and the function that reads each.
    for (feature, function) in [(0x1004u16, 1), (0x1000, 0), (0x1F20, 0), (0x1001, 0)] {
        let Some(found) = call(hid, 0, 0, feature.to_be_bytes())? else { return Ok(None) };
        if found[0] != 0 {
            return Ok(call(hid, found[0], function, [0, 0])?.and_then(|r| logitech_level(feature, &r)));
        }
    }
    Ok(None)
}

fn logitech_level(feature: u16, r: &[u8]) -> Option<Level> {
    let [a, b, c, ..] = *r else { return None };
    let volts = u16::from_be_bytes([a, b]);
    match feature {
        0x1004 | 0x1000 => (a > 0).then_some(a).and_then(|a| percent(a, (1..=3).contains(&c))),
        0x1F20 => (c & 1 != 0 && volts > 3000).then(|| (from_voltage(volts), c == 3)),
        _ => (volts > 3000).then(|| (from_voltage(volts), c & 0x80 != 0)),
    }
}

/// Rough state of a lithium cell from its voltage in millivolts.
fn from_voltage(mv: u16) -> u8 {
    const CURVE: [(u16, u16); 8] = [(3350, 0), (3680, 6), (3740, 18), (3780, 28), (3820, 42), (3880, 58), (4000, 80), (4150, 100)];
    match CURVE.iter().position(|p| mv < p.0) {
        Some(0) => 0,
        Some(i) => {
            let ((v0, p0), (v1, p1)) = (CURVE[i - 1], CURVE[i]);
            (p0 + (mv - v0) * (p1 - p0) / (v1 - v0)) as u8
        }
        None => 100,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(vendor: u16, product: u16, replies: &[&[u8]]) -> Option<Level> {
        let m = MODELS.iter().find(|m| m.vendor == vendor && m.products.contains(&product)).unwrap();
        assert_eq!(m.steps.len(), replies.len());
        let r: Vec<_> = replies.iter().zip(m.steps).map(|(r, s)| reply(r, s.1).expect("reply")).collect();
        (m.level)(&r)
    }

    #[test]
    fn levels() {
        assert_eq!(level(STEELSERIES, 0x12B3, &[&[6, 0x12, 3, 64]]), Some((64, false)));
        assert_eq!(level(STEELSERIES, 0x12B3, &[&[6, 0x12, 1, 64]]), None);
        assert_eq!(level(STEELSERIES, 0x220E, &[&[0, 0xB0, 0, 3, 1]]), Some((75, true)));
        assert_eq!(level(STEELSERIES, 0x2232, &[&[0, 0xB0, 3, 0, 41, 0]]), Some((41, false)));
        assert_eq!(level(STEELSERIES, 0x2202, &[&[0, 0xB0, 0, 2, 3]]), Some((50, false)));
        assert_eq!(level(STEELSERIES, 0x227E, &[&[0, 0xB0, 0, 88, 1]]), Some((88, true)));
        assert_eq!(level(HYPERX, 0x0696, &[&[6, 0xFF, 0xBB, 2, 0, 15, 200, 90], &[6, 0xFF, 0xBB, 3, 1]]), Some((90, true)));
        assert_eq!(level(CORSAIR, 0x0A14, &[&[0x64, 0, 0x80 | 55, 177, 1]]), Some((55, false)));
        assert_eq!(level(CORSAIR, 0x0A14, &[&[0x64, 0, 55, 177, 0]]), None);
        assert_eq!(reply(&[0, 0xB1, 1], &[0xB0]), None);
    }

    #[test]
    fn logitech_levels() {
        assert_eq!(logitech_level(0x1004, &[83, 4, 1, 0]), Some((83, true)));
        assert_eq!(logitech_level(0x1F20, &[0x0F, 0x0A, 1]), Some((50, false)));
        assert_eq!(logitech_level(0x1F20, &[0, 0, 0]), None);
        assert_eq!((from_voltage(3000), from_voltage(4000), from_voltage(4300)), (0, 80, 100));
    }

    #[test]
    fn every_product_once() {
        let mut all: Vec<_> = MODELS.iter().flat_map(|m| m.products.iter().map(|p| (m.vendor, *p))).collect();
        let n = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n);
    }
}
