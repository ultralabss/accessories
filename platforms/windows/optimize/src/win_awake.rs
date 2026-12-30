//! Who keeps the PC awake. Windows tells that only to administrators, so `powercfg` runs in our administrator process.
use super::*;
use crate::awake::{read, Awake, Sleep};
use std::os::windows::process::CommandExt;
use windows::Win32::{
    Globalization::{MultiByteToWideChar, CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS},
    System::Power::{CallNtPowerInformation, SystemPowerPolicyCurrent, SYSTEM_POWER_POLICY},
};

const FOUND: &str = "Awake";

pub fn sleep_after() -> Sleep {
    let mut p = SYSTEM_POWER_POLICY::default();
    let r = unsafe { CallNtPowerInformation(SystemPowerPolicyCurrent, None, 0, Some((&raw mut p).cast()), size_of_val(&p) as u32) };
    if r.is_ok() { Sleep { screen_after: p.VideoTimeout, sleep_after: p.IdleTimeout } } else { Sleep::default() }
}

pub fn awake() -> Res<Vec<Awake>> {
    let errors = run_admin(crate::AWAKE)?;
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    let out = LOCAL_MACHINE.open(STORE).and_then(|k| k.get_string(FOUND)).map_err(text)?;
    read(&out).ok_or_else(|| out.trim().into())
}

/// The same exit codes as `elevated`.
pub fn elevated_awake() -> i32 {
    if !unsafe { IsUserAnAdmin() }.as_bool() {
        return 5;
    }
    let Ok(store) = LOCAL_MACHINE.create(STORE) else { return 7 };
    let done = requests().and_then(|out| store.set_string(FOUND, out).map_err(text));
    report(&store, done.err().into_iter().collect())
}
fn requests() -> Res<String> {
    let mut dir = [0u16; 260];
    let n = unsafe { GetSystemWindowsDirectoryW(Some(&mut dir)) } as usize;
    let exe = PathBuf::from(String::from_utf16_lossy(&dir[..n])).join(r"System32\powercfg.exe");
    let out = std::process::Command::new(exe).arg("/requests").creation_flags(CREATE_NO_WINDOW.0).output().map_err(|e| e.to_string())?;
    let bytes = if out.stdout.is_empty() { out.stderr } else { out.stdout };
    let mut wide = vec![0; bytes.len()];
    let n = unsafe { MultiByteToWideChar(CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), &bytes, Some(&mut wide)) };
    Ok(String::from_utf16_lossy(&wide[..n.max(0) as usize]).replace('\0', ""))
}
