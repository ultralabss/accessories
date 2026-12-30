//! New versions of installed programs, through winget, the package manager that comes with Windows.
use crate::{
    model::{self, Update},
    places::millis,
    shell::Res,
};
use serde::{Deserialize, Serialize};
use std::{os::windows::process::CommandExt, path::Path, process::Command, time::SystemTime};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Known {
    /// When winget was asked, 0 for never.
    pub at: i64,
    pub list: Vec<Update>,
}
const FRESH: i64 = 6 * 3_600_000;

fn winget(args: &[&str]) -> Res<(i32, String)> {
    let out = Command::new("winget.exe").args(args).arg("--disable-interactivity").creation_flags(CREATE_NO_WINDOW.0).output().map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { "winget".into() } else { e.to_string() })?;
    Ok((out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned()))
}
pub fn known(file: &Path) -> Known {
    std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn save(file: &Path, k: &Known) {
    let _ = serde_json::to_vec(k).map(|b| std::fs::write(file, b));
}
/// What is known, asked anew when it is older than six hours or `again`.
pub fn list(file: &Path, again: bool) -> Res<Known> {
    let old = known(file);
    let now = millis(Ok(SystemTime::now()));
    if !again && (0..FRESH).contains(&(now - old.at)) {
        return Ok(old);
    }
    let (code, out) = winget(&["upgrade", "--source", "winget"])?;
    let mut list = model::updates(&out);
    // No table is right when there is nothing new; without the network it is an error.
    if list.is_empty() && !matches!(code as u32, 0 | 0x8A15_002B) {
        return Err(last(&out));
    }
    // Older versions of winget cut long ids; the export has them whole.
    if list.iter().any(|u| u.id.ends_with('…')) {
        let f = std::env::temp_dir().join(format!("ultra-winget-{}.json", std::process::id()));
        let _ = winget(&["export", "--source", "winget", "-o", &f.to_string_lossy()]);
        let ids = model::exported(&std::fs::read_to_string(&f).unwrap_or_default());
        let _ = std::fs::remove_file(f);
        list.retain_mut(|u| model::whole_id(&mut u.id, &ids));
    }
    let k = Known { at: now, list };
    save(file, &k);
    Ok(k)
}
fn last(out: &str) -> String {
    out.lines().filter_map(|l| l.rsplit('\r').next()).map(str::trim).rfind(|l| l.chars().filter(|c| c.is_alphabetic()).count() > 3).unwrap_or("winget").into()
}
/// Installs the new version. Gives back `restart` when Windows must start again to finish it.
pub fn install(file: &Path, id: &str) -> Res<&'static str> {
    if !model::good_id(id) {
        return Err("?".into());
    }
    let (code, out) = winget(&["upgrade", "--id", id, "--exact", "--source", "winget", "--silent", "--accept-package-agreements", "--accept-source-agreements"])?;
    let r = match code as u32 {
        0 | 0x8A15_002B | 0x8A15_010D | 0x8A15_010E => Ok(""),
        0x8A15_0109 | 0x8A15_010B => Ok("restart"),
        0x8A15_0101 | 0x8A15_0103 | 0x8A15_0111 => Err("running".into()),
        // The user said no to the question of Windows.
        0x8A15_010C => Err("no".into()),
        _ => Err(last(&out)),
    };
    if r.is_ok() {
        let mut k = known(file);
        k.list.retain(|u| u.id != id);
        save(file, &k);
    }
    r
}
