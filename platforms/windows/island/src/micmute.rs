//! Mutes the microphone for the whole system. Windows itself holds the state, so every part of the
//! app, and Windows' own settings, agree without messages. Needs COM on the calling thread and
//! nothing else of the island, so other programs can include this file by its path.
#![allow(dead_code)]
use windows::{
    core::*,
    Win32::{
        Media::Audio::{Endpoints::IAudioEndpointVolume, *},
        System::{Com::*, Registry::*},
    },
};

/// Devices that were muted here; unmuting leaves alone one the user had muted before.
const NOTE: (PCWSTR, PCWSTR) = (w!("Software\\Ultra Accessories\\Microphone"), w!("Muted"));

struct Device {
    id: String,
    vol: IAudioEndpointVolume,
    muted: bool,
}
fn devices() -> Result<Vec<Device>> {
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let all = en.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        let one = |i| {
            let d = all.Item(i)?;
            let vol: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None)?;
            let p = d.GetId()?;
            let id = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            Result::Ok(Device { id, muted: vol.GetMute()?.as_bool(), vol })
        };
        Ok((0..all.GetCount()?).filter_map(|i| one(i).ok()).collect())
    }
}

/// Whether nothing can be heard: every recording device in use by Windows is muted.
/// `None` without any.
pub fn muted() -> Option<bool> {
    all(&devices().ok()?.iter().map(|d| d.muted).collect::<Vec<_>>())
}
pub fn all(muted: &[bool]) -> Option<bool> {
    (!muted.is_empty()).then(|| muted.iter().all(|m| *m))
}

/// Mutes or unmutes; the answer is the state afterwards.
pub fn set(on: bool) -> Option<bool> {
    let all = devices().ok()?;
    let which = choose(&all.iter().map(|d| (d.id.as_str(), d.muted)).collect::<Vec<_>>(), on, &note());
    for i in &which {
        let _ = unsafe { all[*i].vol.SetMute(on, std::ptr::null()) };
    }
    if on {
        // Together with those from before, should another microphone have come in between.
        let mut ids = note();
        ids.retain(|o| all.iter().any(|d| d.id == *o && d.muted));
        ids.extend(which.iter().map(|i| all[*i].id.clone()));
        ids.sort();
        ids.dedup();
        write(&ids);
    } else {
        write(&[]);
    }
    muted()
}
/// Unmutes only what was muted here.
pub fn give_back() {
    if !note().is_empty() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        set(false);
    }
}
pub fn toggle() -> Option<bool> {
    set(!muted()?)
}

/// Devices to change, by their place in the list.
fn choose(all: &[(&str, bool)], on: bool, ours: &[String]) -> Vec<usize> {
    let differ = |only: bool| all.iter().enumerate().filter(|(_, d)| d.1 != on && (!only || ours.iter().any(|o| o == d.0))).map(|d| d.0).collect::<Vec<_>>();
    if on {
        return differ(false);
    }
    // Muted elsewhere, for example in the settings of Windows: then all of them.
    Some(differ(true)).filter(|v| !v.is_empty()).unwrap_or_else(|| differ(false))
}

fn note() -> Vec<String> {
    let (mut b, mut n) = (vec![0u16; 4096], 8192);
    let ok = unsafe { RegGetValueW(HKEY_CURRENT_USER, NOTE.0, NOTE.1, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) }.is_ok();
    b.truncate(if ok { b.iter().position(|c| *c == 0).unwrap_or(0) } else { 0 });
    String::from_utf16_lossy(&b).split(';').filter(|s| !s.is_empty()).map(String::from).collect()
}
fn write(ids: &[String]) {
    let s: Vec<u16> = ids.join(";").encode_utf16().chain([0]).collect();
    let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, NOTE.0, NOTE.1, REG_SZ.0, Some(s.as_ptr() as _), s.len() as u32 * 2) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muted_means_nothing_can_be_heard() {
        assert_eq!([all(&[]), all(&[true, false]), all(&[true, true])], [None, Some(false), Some(true)]);
    }

    #[test]
    fn leaves_alone_what_the_user_muted() {
        let v = |s: &str| vec![s.to_string()];
        assert_eq!(choose(&[("a", false), ("b", true)], true, &[]), [0]);
        assert_eq!(choose(&[("a", true), ("b", true)], false, &v("a")), [0]);
        // Muted in Windows, or the one we muted is gone.
        assert_eq!(choose(&[("a", true), ("b", true)], false, &[]), [0, 1]);
        assert_eq!(choose(&[("b", true)], false, &v("a")), [0]);
    }

    #[test]
    fn remembers_devices() {
        let old = note();
        write(&["{0.0.1}.{x}".into(), "y".into()]);
        assert_eq!(note(), ["{0.0.1}.{x}", "y"]);
        write(&old);
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        muted();
    }
}
