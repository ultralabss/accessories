//! Mouse and keyboard.
use crate::{number, on, say, Res};
use serde_json::{json, Value};
use std::ffi::c_void;
use windows::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

const KEEP: SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(SPIF_UPDATEINIFILE.0 | SPIF_SENDCHANGE.0);

fn get(what: SYSTEM_PARAMETERS_INFO_ACTION) -> Option<u32> {
    let mut n = 0u32;
    unsafe { SystemParametersInfoW(what, 0, Some(&mut n as *mut u32 as _), Default::default()) }.ok()?;
    Some(n)
}
/// Some settings are given as a number, others where a pointer would be.
fn put(what: SYSTEM_PARAMETERS_INFO_ACTION, n: u32, p: Option<*mut c_void>) -> Res<()> {
    unsafe { SystemParametersInfoW(what, n, p, KEEP) }.map_err(say)
}
fn acceleration() -> Option<[i32; 3]> {
    let mut m = [0i32; 3];
    unsafe { SystemParametersInfoW(SPI_GETMOUSE, 0, Some(m.as_mut_ptr() as _), Default::default()) }.ok()?;
    Some(m)
}

pub fn read() -> Res<Value> {
    Ok(json!({
        "speed": get(SPI_GETMOUSESPEED),
        "left": unsafe { GetSystemMetrics(SM_SWAPBUTTON) } == 0,
        "lines": get(SPI_GETWHEELSCROLLLINES),
        "acceleration": acceleration().map(|m| m[2] != 0),
        "double": unsafe { GetDoubleClickTime() },
        "delay": get(SPI_GETKEYBOARDDELAY),
        "rate": get(SPI_GETKEYBOARDSPEED),
        "touchpad": touchpad(),
    }))
}
/// A precision touchpad has its own page in Windows.
fn touchpad() -> bool {
    windows_registry::CURRENT_USER.open(r"Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad\Status").and_then(|k| k.get_u32("Enabled")).is_ok()
}

pub fn set(name: &str, v: &Value) -> Res<()> {
    match name {
        "speed" => put(SPI_SETMOUSESPEED, 0, Some(number(v, 1, 20)? as usize as _)),
        "left" => put(SPI_SETMOUSEBUTTONSWAP, !on(v)? as u32, None),
        "lines" => put(SPI_SETWHEELSCROLLLINES, number(v, 1, 100)?, None),
        "acceleration" => {
            // The values of Windows' own switch.
            let mut m = if on(v)? { [6, 10, 1] } else { [0, 0, 0] };
            put(SPI_SETMOUSE, 0, Some(m.as_mut_ptr() as _))
        }
        "double" => put(SPI_SETDOUBLECLICKTIME, number(v, 200, 900)?, None),
        "delay" => put(SPI_SETKEYBOARDDELAY, number(v, 0, 3)?, None),
        "rate" => put(SPI_SETKEYBOARDSPEED, number(v, 0, 31)?, None),
        _ => Err("unknown setting".into()),
    }
}
