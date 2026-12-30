//! What this computer is.
use crate::{os::wide, Res};
use serde_json::{json, Value};
use windows::Win32::{Graphics::Gdi::*, System::SystemInformation::*};
use windows_registry::LOCAL_MACHINE;

pub fn read() -> Res<Value> {
    let win = LOCAL_MACHINE.open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").map_err(|e| e.message())?;
    let s = |name: &str| win.get_string(name).unwrap_or_default();
    let build = windows_version::OsVersion::current().build;
    // Windows 11 still calls itself 10 there.
    let mut name = s("ProductName");
    if build >= 22000 {
        name = name.replace("Windows 10", "Windows 11");
    }
    let bios = LOCAL_MACHINE.open(r"HARDWARE\DESCRIPTION\System\BIOS").ok();
    let board = |name: &str| bios.as_ref().and_then(|k| k.get_string(name).ok()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && !s.contains("O.E.M") && !s.contains("System "));
    let cpu = LOCAL_MACHINE.open(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0").and_then(|k| k.get_string("ProcessorNameString")).unwrap_or_default();
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as _, ..Default::default() };
    let mut kb = 0;
    // What is built in; the other number is without what the hardware keeps for itself.
    let memory = unsafe {
        if GetPhysicallyInstalledSystemMemory(&mut kb).is_ok() { kb * 1024 } else { let _ = GlobalMemoryStatusEx(&mut m); m.ullTotalPhys }
    };
    Ok(json!({
        "name": std::env::var("COMPUTERNAME").unwrap_or_default(),
        "windows": name,
        "version": s("DisplayVersion"),
        "build": format!("{build}.{}", win.get_u32("UBR").unwrap_or(0)),
        "maker": board("SystemManufacturer").or_else(|| board("BaseBoardManufacturer")),
        "model": board("SystemProductName").or_else(|| board("BaseBoardProduct")),
        "cpu": cpu.trim(),
        "memory": memory,
        "gpus": gpus(),
        "up": unsafe { GetTickCount64() } / 1000,
    }))
}

fn gpus() -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for i in 0.. {
        let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as _, ..Default::default() };
        if !unsafe { EnumDisplayDevicesW(None, i, &mut d, 0) }.as_bool() {
            break;
        }
        let name = wide(&d.DeviceString);
        if !name.is_empty() && !v.contains(&name) && !d.StateFlags.contains(DISPLAY_DEVICE_MIRRORING_DRIVER) {
            v.push(name);
        }
    }
    v
}
