//! Stored VPNs: one encrypted file each, which only Windows itself on this computer can read.
use crate::{model::*, sys::*};
use std::{fs, path::PathBuf};
use windows::{core::w, Win32::{Foundation::*, Security::Cryptography::*}};
use zeroize::Zeroizing;

/// Folder of one account.
fn dir(sid: &str) -> Res<PathBuf> {
    if !is_sid(sid) {
        return Err("account".into());
    }
    Ok(folder()?.join("Data").join(sid))
}
fn crypt(data: &[u8], lock: bool) -> Res<Zeroizing<Vec<u8>>> {
    let i = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as _ };
    let mut o = CRYPT_INTEGER_BLOB::default();
    unsafe {
        step("encryption", if lock { CryptProtectData(&i, w!("Ultra VPN"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o) } else { CryptUnprotectData(&i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o) })?;
        let s = std::slice::from_raw_parts_mut(o.pbData, o.cbData as usize);
        let v = Zeroizing::new(s.to_vec());
        zeroize::Zeroize::zeroize(s);
        LocalFree(Some(HLOCAL(o.pbData.cast())));
        Ok(v)
    }
}
pub fn load(sid: &str) -> Vec<Profile> {
    let files = dir(sid).ok().and_then(|d| fs::read_dir(d).ok()).into_iter().flatten().flatten();
    let mut v: Vec<Profile> = files.filter(|f| f.path().extension().is_some_and(|e| e == "vpn")).filter_map(|f| serde_json::from_slice(&*crypt(&fs::read(f.path()).ok()?, false).ok()?).ok()).collect();
    v.sort_by_key(|p| (p.name.to_lowercase(), p.id.clone()));
    v
}
fn write(path: PathBuf, data: &[u8]) -> Res<()> {
    let part = path.with_extension("part");
    fs::create_dir_all(path.parent().unwrap()).and_then(|_| fs::write(&part, data)).and_then(|_| fs::rename(&part, &path)).map_err(|e| e.to_string())
}
pub fn save(sid: &str, p: &Profile) -> Res<()> {
    let json = Zeroizing::new(serde_json::to_vec(p).map_err(|e| e.to_string())?);
    write(dir(sid)?.join(format!("{}.vpn", p.id)), &crypt(&json, true)?)
}
pub fn remove(sid: &str, id: &str) -> Res<()> {
    if !is_id(id) {
        return Err("id".into());
    }
    fs::remove_file(dir(sid)?.join(format!("{id}.vpn"))).map_err(|e| e.to_string())
}
pub fn last(sid: &str) -> String {
    dir(sid).ok().and_then(|d| fs::read_to_string(d.join("last")).ok()).filter(|s| is_id(s)).unwrap_or_default()
}
pub fn set_last(sid: &str, id: &str) {
    let _ = dir(sid).and_then(|d| write(d.join("last"), id.as_bytes()));
}
