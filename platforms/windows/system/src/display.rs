//! Screens: resolution, refresh rate, direction, scale and HDR.
//!
//! A new resolution, rate or direction is only tried first: the screen could stay black. Windows undoes a
//! change of this kind when the program ends, and we undo it after `WAIT` unless the user keeps it.
//!
//! Scale has no documented way per screen. The two requests here are what Windows' own settings send; they
//! have been the same since Windows 10. When they fail, the page shows no scale and the rest works.
use crate::{number, on, os::wide, rules, say, text, Res};
use serde_json::{json, Value};
use std::{sync::Mutex, time::Duration};
use windows::Win32::{Devices::Display::*, Foundation::*, Graphics::Gdi::*};
use windows_core::{HSTRING, PCWSTR};

const WAIT: Duration = Duration::from_secs(15);
/// The screen with a change that is only tried, and which try it is.
static TRIED: Mutex<(Option<String>, u32)> = Mutex::new((None, 0));

#[repr(C)]
struct GetScale {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    min: i32,
    now: i32,
    max: i32,
}
#[repr(C)]
struct SetScale {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    to: i32,
}
/// Since Windows 11 24H2, which tells HDR from other wide colors.
#[repr(C)]
struct Color2 {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    bits: u32,
    encoding: i32,
    depth: u32,
    mode: i32,
}
#[repr(C)]
struct Color {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    bits: u32,
    encoding: i32,
    depth: u32,
}
#[repr(C)]
struct SetBits {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    bits: u32,
}
fn header<T>(kind: i32, adapter: LUID, id: u32) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
    DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(kind), size: size_of::<T>() as u32, adapterId: adapter, id }
}
fn ask(h: &mut DISPLAYCONFIG_DEVICE_INFO_HEADER) -> bool {
    unsafe { DisplayConfigGetDeviceInfo(h) == 0 }
}

fn paths() -> Vec<DISPLAYCONFIG_PATH_INFO> {
    unsafe {
        let (mut p, mut m) = (0, 0);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut p, &mut m).is_err() {
            return vec![];
        }
        let (mut ps, mut ms) = (vec![DISPLAYCONFIG_PATH_INFO::default(); p as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize]);
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut p, ps.as_mut_ptr(), &mut m, ms.as_mut_ptr(), None).is_err() {
            return vec![];
        }
        ps.truncate(p as usize);
        ps
    }
}
/// The path of a screen by its name, such as `\\.\DISPLAY1`.
fn path(screen: &str) -> Option<DISPLAYCONFIG_PATH_INFO> {
    paths().into_iter().find(|p| {
        let mut n = DISPLAYCONFIG_SOURCE_DEVICE_NAME { header: header::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(1, p.sourceInfo.adapterId, p.sourceInfo.id), ..Default::default() };
        ask(&mut n.header) && wide(&n.viewGdiDeviceName) == screen
    })
}
fn scale(p: &DISPLAYCONFIG_PATH_INFO) -> Option<GetScale> {
    let mut s = GetScale { header: header::<GetScale>(-3, p.sourceInfo.adapterId, p.sourceInfo.id), min: 0, now: 0, max: 0 };
    ask(&mut s.header).then_some(s)
}
/// Whether HDR is on; `None` when the screen has none.
fn hdr(p: &DISPLAYCONFIG_PATH_INFO) -> Option<bool> {
    let (a, id) = (p.targetInfo.adapterId, p.targetInfo.id);
    let mut c = Color2 { header: header::<Color2>(15, a, id), bits: 0, encoding: 0, depth: 0, mode: 0 };
    if ask(&mut c.header) {
        return (c.bits & 1 << 4 != 0).then_some(c.bits & 1 << 5 != 0);
    }
    let mut c = Color { header: header::<Color>(9, a, id), bits: 0, encoding: 0, depth: 0 };
    (ask(&mut c.header) && c.bits & 1 != 0).then_some(c.bits & 2 != 0)
}

fn name16(s: &str) -> HSTRING {
    HSTRING::from(s)
}
fn mode(screen: &HSTRING, which: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    let mut m = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    unsafe { EnumDisplaySettingsW(PCWSTR(screen.as_ptr()), which, &mut m) }.as_bool().then_some(m)
}
fn turn(m: &DEVMODEW) -> u32 {
    unsafe { m.Anonymous1.Anonymous2.dmDisplayOrientation.0 }
}
fn modes(screen: &HSTRING, now: &DEVMODEW) -> Vec<(u32, u32, Vec<u32>)> {
    let all = (0..).map_while(|i| mode(screen, ENUM_DISPLAY_SETTINGS_MODE(i))).map(|m| (m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency));
    rules::modes(all, (now.dmPelsWidth, now.dmPelsHeight))
}

/// Screens that show something, by name.
fn screens() -> Vec<(String, bool)> {
    let mut v = vec![];
    for i in 0.. {
        let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as _, ..Default::default() };
        if !unsafe { EnumDisplayDevicesW(None, i, &mut d, 0) }.as_bool() {
            break;
        }
        if d.StateFlags.contains(DISPLAY_DEVICE_ATTACHED_TO_DESKTOP) {
            v.push((wide(&d.DeviceName), d.StateFlags.contains(DISPLAY_DEVICE_PRIMARY_DEVICE)));
        }
    }
    v
}

pub fn read() -> Res<Value> {
    let list: Vec<Value> = screens().into_iter().filter_map(|(id, main)| {
        let s = name16(&id);
        let now = mode(&s, ENUM_CURRENT_SETTINGS)?;
        let p = path(&id);
        let mut n = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
        if let Some(p) = &p {
            n.header = header::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(2, p.targetInfo.adapterId, p.targetInfo.id);
            ask(&mut n.header);
        }
        let at = unsafe { now.Anonymous1.Anonymous2.dmPosition };
        let scale = p.as_ref().and_then(scale).and_then(|s| rules::scales(s.min, s.now, s.max));
        Some(json!({
            "id": id, "main": main, "name": wide(&n.monitorFriendlyDeviceName),
            "x": at.x, "y": at.y, "w": now.dmPelsWidth, "h": now.dmPelsHeight, "hz": now.dmDisplayFrequency, "turn": turn(&now),
            "modes": modes(&s, &now).iter().map(|m| json!([m.0, m.1, m.2])).collect::<Vec<_>>(),
            "scale": scale.as_ref().map(|s| s.0), "scales": scale.map(|s| s.1),
            "hdr": p.as_ref().and_then(hdr),
        }))
    }).collect();
    let tried = TRIED.lock().unwrap().0.clone();
    Ok(json!({ "screens": list, "tried": tried, "wait": WAIT.as_secs() }))
}

fn apply(screen: &HSTRING, m: Option<&DEVMODEW>, how: CDS_TYPE) -> Res<()> {
    let r = unsafe { ChangeDisplaySettingsExW(PCWSTR(screen.as_ptr()), m.map(|m| m as *const _), None, how, None) };
    match r {
        DISP_CHANGE_SUCCESSFUL => Ok(()),
        r => Err(format!("the screen refused it ({})", r.0)),
    }
}
/// Without a mode Windows takes what is stored for the screen.
fn back(screen: &str) -> Res<()> {
    apply(&name16(screen), None, CDS_TYPE(0))
}
/// Shows the change, and takes it back when nobody keeps it.
fn attempt(screen: &str, m: DEVMODEW) -> Res<()> {
    let s = name16(screen);
    let mut t = TRIED.lock().unwrap();
    if t.0.as_deref().is_some_and(|other| other != screen) {
        return Err("another change is waiting".into());
    }
    apply(&s, Some(&m), CDS_TEST)?;
    // Temporary: gone with this program, whatever happens to it.
    apply(&s, Some(&m), CDS_FULLSCREEN)?;
    t.0 = Some(screen.into());
    t.1 += 1;
    let turn = t.1;
    drop(t);
    let screen = screen.to_string();
    std::thread::spawn(move || {
        std::thread::sleep(WAIT);
        let mut t = TRIED.lock().unwrap();
        if t.1 == turn && t.0.take().is_some() {
            let _ = back(&screen);
        }
    });
    Ok(())
}

pub fn set(name: &str, v: &Value) -> Res<()> {
    if name == "keep" {
        let keep = on(v)?;
        let mut t = TRIED.lock().unwrap();
        // Already taken back.
        let Some(screen) = t.0.take() else { return Ok(()) };
        if !keep {
            return back(&screen);
        }
        let s = name16(&screen);
        let m = mode(&s, ENUM_CURRENT_SETTINGS).ok_or("the screen is gone")?;
        // Stored first, then taken from there, so that it no longer ends with this program.
        apply(&s, Some(&m), CDS_UPDATEREGISTRY | CDS_NORESET)?;
        return back(&screen);
    }
    let id = text(&v["id"])?;
    if !screens().iter().any(|s| s.0 == id) {
        return Err("the screen is gone".into());
    }
    let s = name16(id);
    let to = &v["to"];
    let mut now = mode(&s, ENUM_CURRENT_SETTINGS).ok_or("the screen is gone")?;
    match name {
        "size" => {
            let (w, h) = (number(&to[0], 1, 32768)?, number(&to[1], 1, 32768)?);
            let all = modes(&s, &now);
            let m = all.iter().find(|m| (m.0, m.1) == (w, h)).ok_or("invalid value")?;
            (now.dmPelsWidth, now.dmPelsHeight) = (w, h);
            now.dmDisplayFrequency = rules::near(&m.2, now.dmDisplayFrequency).ok_or("invalid value")?;
            now.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
            attempt(id, now)
        }
        "hz" => {
            let hz = number(to, 1, 1000)?;
            if !modes(&s, &now).iter().any(|m| (m.0, m.1) == (now.dmPelsWidth, now.dmPelsHeight) && m.2.contains(&hz)) {
                return Err("invalid value".into());
            }
            now.dmDisplayFrequency = hz;
            now.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
            attempt(id, now)
        }
        "turn" => {
            let to = number(to, 0, 3)?;
            // On its side the screen is as high as it was wide.
            if (to + turn(&now)) % 2 == 1 {
                (now.dmPelsWidth, now.dmPelsHeight) = (now.dmPelsHeight, now.dmPelsWidth);
            }
            now.Anonymous1.Anonymous2.dmDisplayOrientation = DEVMODE_DISPLAY_ORIENTATION(to);
            now.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYORIENTATION;
            attempt(id, now)
        }
        "scale" => {
            let p = path(id).ok_or("the screen is gone")?;
            let g = scale(&p).ok_or("not in this Windows")?;
            let to = rules::scale_step(g.min, g.max, number(to, 100, 500)?).ok_or("invalid value")?;
            let x = SetScale { header: header::<SetScale>(-4, p.sourceInfo.adapterId, p.sourceInfo.id), to };
            done(unsafe { DisplayConfigSetDeviceInfo(&x.header) })
        }
        "hdr" => {
            let p = path(id).ok_or("the screen is gone")?;
            let bits = on(to)? as u32;
            let x = |kind| SetBits { header: header::<SetBits>(kind, p.targetInfo.adapterId, p.targetInfo.id), bits };
            // The newer request first; older Windows does not know it.
            if unsafe { DisplayConfigSetDeviceInfo(&x(16).header) } == 0 {
                return Ok(());
            }
            done(unsafe { DisplayConfigSetDeviceInfo(&x(10).header) })
        }
        _ => Err("unknown setting".into()),
    }
}
fn done(r: i32) -> Res<()> {
    if r == 0 { Ok(()) } else { Err(say(WIN32_ERROR(r as u32).to_hresult().into())) }
}
