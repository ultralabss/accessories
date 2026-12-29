//! Battery of AirPods and Beats from what they broadcast. Windows gets no level from
//! them, and the broadcast is public, so it counts only while the same model is
//! connected to this computer.
use super::{Device, Kind};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Devices::Bluetooth::Advertisement::*,
    Foundation::TypedEventHandler,
    Storage::Streams::DataReader,
};

const APPLE: u16 = 0x004C;
/// Weaker signals most likely belong to somebody else.
const NEAR: i16 = -72;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Status {
    pub model: u16,
    pub level: (u8, bool),
    pub case: Option<(u8, bool)>,
}

struct Heard {
    at: Instant,
    signal: i16,
    status: Status,
}
static HEARD: Mutex<Vec<Heard>> = Mutex::new(vec![]);

/// Reads the part after the company number.
pub fn parse(b: &[u8]) -> Option<Status> {
    if b.len() < 8 || b[0] != 0x07 || b[1] != 0x19 || b[2] != 0x01 {
        return None;
    }
    let (pods, case, flags) = ([b[6] & 15, b[6] >> 4], b[7] & 15, b[7] >> 4);
    let level = |n: u8| (n <= 10).then_some(n * 10);
    let model = u16::from_le_bytes([b[3], b[4]]);
    if pods[1] == 0 && case == 0 {
        // Headphones in one piece have no second side and no case.
        return Some(Status { model, level: (level(pods[0])?, flags & 1 != 0), case: None });
    }
    // Which side is which depends on another flag, but the levels only need to be paired
    // with "this one charges", and the flags follow the same order.
    let sides: Vec<_> = pods.iter().enumerate().filter_map(|(i, n)| Some((level(*n)?, flags & (1 << i) != 0))).collect();
    let used = sides.iter().filter(|s| !s.1).min();
    let level_now = used.or(sides.iter().min()).copied()?;
    Some(Status { model, level: level_now, case: level(case).map(|c| (c, flags & 4 != 0)) })
}

fn hear(status: Status, signal: i16) {
    if signal < NEAR {
        return;
    }
    let mut all = HEARD.lock().unwrap();
    all.retain(|h| h.at.elapsed() < Duration::from_secs(60));
    match all.iter_mut().find(|h| h.status.model == status.model) {
        // A clearly weaker one of the same model is another pair.
        Some(h) if signal < h.signal - 12 && h.at.elapsed() < Duration::from_secs(20) => {}
        Some(h) => *h = Heard { at: Instant::now(), signal, status },
        None => all.push(Heard { at: Instant::now(), signal, status }),
    }
}

/// Listens only while it exists.
pub struct Listener(BluetoothLEAdvertisementWatcher);

impl Listener {
    pub fn start() -> Result<Listener> {
        let w = BluetoothLEAdvertisementWatcher::new()?;
        w.AdvertisementFilter()?.Advertisement()?.ManufacturerData()?.Append(&{
            let d = BluetoothLEManufacturerData::new()?;
            d.SetCompanyId(APPLE)?;
            d
        })?;
        w.Received(&TypedEventHandler::new(|_, e: Ref<BluetoothLEAdvertisementReceivedEventArgs>| {
            let Some(e) = e.as_ref() else { return Ok(()) };
            for d in e.Advertisement()?.ManufacturerData()? {
                if d.CompanyId()? == APPLE {
                    let data = d.Data()?;
                    let mut b = vec![0; data.Length()? as usize];
                    DataReader::FromBuffer(&data)?.ReadBytes(&mut b)?;
                    if let Some(s) = parse(&b) {
                        hear(s, e.RawSignalStrengthInDBm()?);
                    }
                }
            }
            Ok(())
        }))?;
        w.Start()?;
        Ok(Listener(w))
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.0.Stop();
    }
}

/// The connected headphones of this model and their case.
pub fn devices(model: u16, name: &str) -> Vec<Device> {
    let all = HEARD.lock().unwrap();
    let Some(h) = all.iter().find(|h| h.status.model == model && h.at.elapsed() < Duration::from_secs(60)) else { return vec![] };
    let mut v = vec![Device { name: name.into(), level: h.status.level, kind: Kind::Audio }];
    if let Some(case) = h.status.case {
        v.push(Device { name: if crate::slovak() { "Puzdro" } else { "Case" }.into(), level: case, kind: Kind::Case });
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broadcasts() {
        // Pods 90 and 80 %, both in use; the case is known.
        let s = parse(&[0x07, 0x19, 0x01, 0x0E, 0x20, 0x2B, 0x98, 0x05, 0, 0]).unwrap();
        assert_eq!((s.model, s.level, s.case), (0x200E, (80, false), Some((50, false))));
        // One pod charges in the case, so the other one counts.
        assert_eq!(parse(&[0x07, 0x19, 0x01, 0x0E, 0x20, 0x2B, 0x93, 0x57, 0, 0]).unwrap(), Status { model: 0x200E, level: (90, false), case: Some((70, true)) });
        // The case is closed away: 15 means unknown.
        assert_eq!(parse(&[0x07, 0x19, 0x01, 0x0E, 0x20, 0x2B, 0xF6, 0x0F, 0, 0]).unwrap().case, None);
        // Over-ear, charging at 20 %.
        assert_eq!(parse(&[0x07, 0x19, 0x01, 0x0A, 0x20, 0x00, 0x02, 0x90, 0x04, 0x10]).unwrap(), Status { model: 0x200A, level: (20, true), case: None });
        assert_eq!(parse(&[0x10, 0x05, 0x01, 0, 0, 0, 0, 0]), None);
        assert_eq!(parse(&[0x07, 0x19]), None);
    }
}
