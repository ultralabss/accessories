//! Bluetooth and the paired devices.
use crate::{on, say, text, Res};
use serde_json::{json, Value};
use windows::Devices::{Bluetooth::*, Enumeration::*, Radios::*};
use windows_core::{Result, HSTRING};

pub fn radio(kind: RadioKind) -> Option<bool> {
    let all = Radio::GetRadiosAsync().ok()?.join().ok()?;
    let r = all.into_iter().find(|r| r.Kind() == Ok(kind))?;
    Some(r.State().ok()? == RadioState::On)
}
pub fn switch(kind: RadioKind, on: bool) -> Res<()> {
    let go = || -> Result<bool> {
        Radio::RequestAccessAsync()?.join()?;
        let mut allowed = true;
        for r in Radio::GetRadiosAsync()?.join()?.into_iter().filter(|r| r.Kind() == Ok(kind)) {
            allowed &= r.SetStateAsync(if on { RadioState::On } else { RadioState::Off })?.join()? == RadioAccessStatus::Allowed;
        }
        Ok(allowed)
    };
    if go().map_err(say)? { Ok(()) } else { Err("Windows does not allow it".into()) }
}

struct Device {
    id: String,
    name: String,
    on: bool,
}
/// Headphones can be paired as two devices of one name, so each name comes once.
fn devices() -> Result<Vec<Device>> {
    let mut v: Vec<Device> = vec![];
    for (classic, sel) in [(true, BluetoothDevice::GetDeviceSelectorFromPairingState(true)?), (false, BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)?)] {
        for d in DeviceInformation::FindAllAsyncAqsFilter(&sel)?.join()? {
            let (id, name) = (d.Id()?, d.Name()?.to_string());
            let state = if classic { BluetoothDevice::FromIdAsync(&id).and_then(|a| a.join()).and_then(|b| b.ConnectionStatus()) } else { BluetoothLEDevice::FromIdAsync(&id).and_then(|a| a.join()).and_then(|b| b.ConnectionStatus()) };
            let on = state == Ok(BluetoothConnectionStatus::Connected);
            match v.iter_mut().find(|x| x.name == name) {
                Some(x) => x.on |= on,
                None if !name.is_empty() => v.push(Device { id: id.to_string(), name, on }),
                None => {}
            }
        }
    }
    v.sort_by_key(|d| (!d.on, d.name.to_lowercase()));
    Ok(v)
}

pub fn read() -> Res<Value> {
    let on = radio(RadioKind::Bluetooth);
    let list = if on == Some(true) { devices().map_err(say)? } else { vec![] };
    Ok(json!({ "on": on, "devices": list.iter().map(|d| json!({ "id": d.id, "name": d.name, "on": d.on })).collect::<Vec<_>>() }))
}

pub fn set(name: &str, v: &Value) -> Res<()> {
    match name {
        "on" => switch(RadioKind::Bluetooth, on(v)?),
        "forget" => {
            let id = text(v)?;
            // Only what the page has shown.
            let known = devices().map_err(say)?.into_iter().find(|d| d.id == id).ok_or("the device is gone")?;
            let mut left = false;
            for sel in [BluetoothDevice::GetDeviceSelectorFromPairingState(true), BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)] {
                let all = sel.and_then(|s| DeviceInformation::FindAllAsyncAqsFilter(&s)).and_then(|a| a.join()).map_err(say)?;
                for d in all.into_iter().filter(|d| d.Name().is_ok_and(|n| n == HSTRING::from(&known.name))) {
                    let r = d.Pairing().and_then(|p| p.UnpairAsync()).and_then(|a| a.join()).and_then(|r| r.Status()).map_err(say)?;
                    left |= r != DeviceUnpairingResultStatus::Unpaired && r != DeviceUnpairingResultStatus::AlreadyUnpaired;
                }
            }
            if left { Err("Windows could not remove it".into()) } else { Ok(()) }
        }
        _ => Err("unknown setting".into()),
    }
}
