//! When the screen and the computer go to sleep, and the power mode.
use crate::{number, rules, say, text, Res};
use serde_json::{json, Value};
use windows::Win32::{Foundation::*, System::{LibraryLoader::*, Power::*}};
use windows_core::{s, w, GUID, PCSTR};

const VIDEO: GUID = GUID::from_u128(0x7516b95f_f776_4464_8c53_06167f40cc99);
const SCREEN_OFF: GUID = GUID::from_u128(0x3c0bc021_c8a8_4e07_a973_6b14cbcb2b7e);
const SLEEP: GUID = GUID::from_u128(0x238c9fa8_0aad_41ed_83f4_97be242c8f20);
const SLEEP_AFTER: GUID = GUID::from_u128(0x29f6c1db_86da_48c5_9fdb_f2b67b1f44da);
const BALANCED: GUID = GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e);
/// The middle mode has no name of its own.
const MODES: [(&str, GUID); 3] = [
    ("saver", GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a)),
    ("balanced", GUID::zeroed()),
    ("fast", GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238)),
];

fn ok(r: WIN32_ERROR) -> Res<()> {
    if r == ERROR_SUCCESS { Ok(()) } else { Err(say(r.to_hresult().into())) }
}

fn scheme() -> Res<GUID> {
    unsafe {
        let mut p = std::ptr::null_mut();
        ok(PowerGetActiveScheme(None, &mut p))?;
        let g = *p;
        let _ = LocalFree(Some(HLOCAL(p as _)));
        Ok(g)
    }
}

type Get = unsafe extern "system" fn(*mut GUID) -> u32;
type Set = unsafe extern "system" fn(*const GUID) -> u32;
/// These came with Windows 11, so they are looked up and may be missing.
fn find(name: PCSTR) -> Option<unsafe extern "system" fn() -> isize> {
    unsafe { GetProcAddress(LoadLibraryExW(w!("powrprof.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?, name) }
}

fn plugged() -> (bool, Option<u8>) {
    let mut s = SYSTEM_POWER_STATUS::default();
    let known = unsafe { GetSystemPowerStatus(&mut s) }.is_ok();
    // 128: no battery, 255: unknown.
    let battery = known && s.BatteryFlag & 128 == 0 && s.BatteryFlag != 255;
    (!known || s.ACLineStatus != 0, battery.then_some(s.BatteryLifePercent.min(100)))
}

fn mode(ac: bool) -> Option<&'static str> {
    // Another plan, such as High performance, has no modes.
    if scheme().ok()? != BALANCED {
        return None;
    }
    let f = find(if ac { s!("PowerGetUserConfiguredACPowerMode") } else { s!("PowerGetUserConfiguredDCPowerMode") })?;
    let mut g = GUID::zeroed();
    let f: Get = unsafe { std::mem::transmute(f) };
    if unsafe { f(&mut g) } != 0 {
        return None;
    }
    Some(MODES.iter().find(|m| m.1 == g).map_or("balanced", |m| m.0))
}

fn after(scheme: &GUID, group: &GUID, what: &GUID, ac: bool) -> Option<u32> {
    let mut n = 0;
    let r = unsafe {
        if ac { PowerReadACValueIndex(None, Some(scheme), Some(group), Some(what), &mut n) } else { WIN32_ERROR(PowerReadDCValueIndex(None, Some(scheme), Some(group), Some(what), &mut n)) }
    };
    (r == ERROR_SUCCESS).then(|| rules::minutes(n))
}

pub fn read() -> Res<Value> {
    let g = scheme()?;
    let (ac, battery) = plugged();
    let times = |ac| json!({ "screen": after(&g, &VIDEO, &SCREEN_OFF, ac), "sleep": after(&g, &SLEEP, &SLEEP_AFTER, ac), "mode": mode(ac) });
    Ok(json!({ "plugged": ac, "battery": battery, "ac": times(true), "dc": battery.map(|_| times(false)) }))
}

pub fn set(name: &str, v: &Value) -> Res<()> {
    let (what, ac) = match name.split_once('_') {
        Some((what, "ac")) => (what, true),
        Some((what, "dc")) => (what, false),
        _ => return Err("unknown setting".into()),
    };
    if what == "mode" {
        let m = MODES.iter().find(|m| Some(m.0) == v.as_str()).ok_or("invalid value")?;
        text(v)?;
        let f = find(if ac { s!("PowerSetUserConfiguredACPowerMode") } else { s!("PowerSetUserConfiguredDCPowerMode") }).ok_or("not in this Windows")?;
        let f: Set = unsafe { std::mem::transmute(f) };
        return ok(WIN32_ERROR(unsafe { f(&m.1) }));
    }
    let (group, what) = match what {
        "screen" => (VIDEO, SCREEN_OFF),
        "sleep" => (SLEEP, SLEEP_AFTER),
        _ => return Err("unknown setting".into()),
    };
    let seconds = number(v, 0, 24 * 60)? * 60;
    let g = scheme()?;
    unsafe {
        ok(if ac { PowerWriteACValueIndex(None, &g, Some(&group), Some(&what), seconds) } else { WIN32_ERROR(PowerWriteDCValueIndex(None, &g, Some(&group), Some(&what), seconds)) })?;
        // Only now does it take effect.
        ok(PowerSetActiveScheme(None, Some(&g)))
    }
}
