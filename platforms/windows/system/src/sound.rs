//! Speakers and microphones: which one is used and how loud.
use crate::{number, on, output, say, text, Res};
use serde_json::{json, Value};
use windows::Win32::{
    Media::Audio::{Endpoints::IAudioEndpointVolume, *},
    System::Com::{StructuredStorage::PropVariantToStringAlloc, *},
};
use windows::Win32::Foundation::PROPERTYKEY;
use windows_core::{Result, GUID, HSTRING, PWSTR};

const NAME: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };

unsafe fn string(p: PWSTR) -> String {
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as _));
    s
}
fn all() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}
fn volume(d: &IMMDevice) -> Result<IAudioEndpointVolume> {
    unsafe { d.Activate(CLSCTX_ALL, None) }
}

fn list(way: EDataFlow) -> Result<Value> {
    unsafe {
        let en = all()?;
        let now = en.GetDefaultAudioEndpoint(way, eConsole).and_then(|d| d.GetId()).map(|p| string(p)).unwrap_or_default();
        let c = en.EnumAudioEndpoints(way, DEVICE_STATE_ACTIVE)?;
        let mut v = vec![];
        let (mut level, mut mute) = (None, false);
        for i in 0..c.GetCount()? {
            let d = c.Item(i)?;
            let id = string(d.GetId()?);
            let name = d.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&NAME)).and_then(|p| PropVariantToStringAlloc(&p)).map(|p| string(p)).unwrap_or_default();
            if id == now {
                if let Ok(a) = volume(&d) {
                    level = a.GetMasterVolumeLevelScalar().ok().map(|v| (v * 100.0).round() as u32);
                    mute = a.GetMute().is_ok_and(|m| m.as_bool());
                }
            }
            v.push(json!({ "id": id, "name": name }));
        }
        Ok(json!({ "devices": v, "now": now, "volume": level, "mute": mute }))
    }
}

pub fn read() -> Res<Value> {
    Ok(json!({ "out": list(eRender).map_err(say)?, "in": list(eCapture).map_err(say)? }))
}

pub fn set(name: &str, v: &Value) -> Res<()> {
    let (what, way) = match name.split_once('_') {
        Some((what, "out")) => (what, eRender),
        Some((what, "in")) => (what, eCapture),
        _ => return Err("unknown setting".into()),
    };
    let now = || unsafe { all()?.GetDefaultAudioEndpoint(way, eConsole) }.and_then(|d| volume(&d));
    match what {
        "device" => {
            let id = text(v)?;
            // Only a device that is there.
            unsafe { all().and_then(|e| e.GetDevice(&HSTRING::from(id))) }.map_err(say)?;
            output::choose(id).map_err(say)
        }
        "volume" => {
            let n = number(v, 0, 100)?;
            let a = now().map_err(say)?;
            unsafe { a.SetMasterVolumeLevelScalar(n as f32 / 100.0, std::ptr::null()) }.map_err(say)
        }
        "mute" => {
            let off = on(v)?;
            let a = now().map_err(say)?;
            unsafe { a.SetMute(off, std::ptr::null()) }.map_err(say)
        }
        _ => Err("unknown setting".into()),
    }
}
