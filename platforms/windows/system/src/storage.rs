//! Drives and how full they are, and the bin.
use crate::Res;
use serde_json::{json, Value};
use windows::Win32::{Storage::FileSystem::*, UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO}};
use windows_core::{HSTRING, PCWSTR};

// From winbase.h.
const REMOVABLE: u32 = 2;
const FIXED: u32 = 3;

pub fn read() -> Res<Value> {
    let bits = unsafe { GetLogicalDrives() };
    let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_uppercase();
    let drives: Vec<Value> = (0..26u8).filter(|i| bits & 1 << i != 0).filter_map(|i| {
        let letter = format!("{}:", (b'A' + i) as char);
        let root = HSTRING::from(format!("{letter}\\"));
        let root = PCWSTR(root.as_ptr());
        unsafe {
            let kind = GetDriveTypeW(root);
            if kind != FIXED && kind != REMOVABLE {
                return None;
            }
            let (mut total, mut free) = (0, 0);
            // An empty card reader has a letter too.
            GetDiskFreeSpaceExW(root, None, Some(&mut total), Some(&mut free)).ok()?;
            let mut name = [0; 64];
            let _ = GetVolumeInformationW(root, Some(&mut name), None, None, None, None);
            Some(json!({ "letter": letter, "name": crate::os::wide(&name), "total": total, "free": free, "system": letter == system, "removable": kind == REMOVABLE }))
        }
    }).collect();
    let mut bin = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as _, ..Default::default() };
    let known = unsafe { SHQueryRecycleBinW(None, &mut bin) }.is_ok();
    // Copied out, because the structure is packed on some computers.
    let (size, items) = (bin.i64Size, bin.i64NumItems);
    Ok(json!({ "drives": drives, "bin": known.then(|| json!({ "size": size, "items": items })) }))
}
