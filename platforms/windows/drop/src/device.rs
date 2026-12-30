//! This computer as a device: a name, a kind and a key of its own, made once after the install. The
//! same device is what others nearby see and what an Ultra Labs account lists. Works without an account.
use crate::{tls::Me, wire::shown};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::ErrorKind,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Laptop,
    Mac,
    Phone,
    /// A page in a browser; never a device itself.
    Browser,
    /// Also what a newer version may add.
    #[default]
    #[serde(other)]
    Desktop,
}

/// `device.json`. Nothing in it is secret.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Device {
    /// SHA-256 of its certificate; empty before the device is made.
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// Seconds since 1970.
    pub created: u64,
}

/// What a server needs to know that a request comes from this device.
#[derive(Clone, Debug, Serialize)]
pub struct Proof {
    /// PEM. The device's `id` is the SHA-256 of its DER form.
    pub certificate: String,
    /// ECDSA P-256 with SHA-256 over `PROOF` and the challenge, ASN.1, in hexadecimal.
    pub signature: String,
}
/// Stands before a challenge, so that a signature is good for nothing else.
pub const PROOF: &str = "Ultra Accessories device\n";
const LONGEST: usize = 40;

/// Only reads: the device, or what it would be. For pages shown before it is made.
#[cfg(windows)]
pub fn look() -> Device {
    read(&crate::system::dir()).unwrap_or_else(fresh)
}
/// This device; made if it is not there yet.
#[cfg(windows)]
pub fn me() -> Result<Device, String> {
    open(&crate::data_dir()).map(|d| d.0)
}
/// Gives it another name and tells the parts that run.
#[cfg(windows)]
pub fn rename(name: &str) -> Result<Device, String> {
    let d = rename_in(&crate::data_dir(), name)?;
    crate::system::tell();
    Ok(d)
}
/// Signs what a server asks, to add this device to an account.
#[cfg(windows)]
pub fn prove(challenge: &str) -> Result<Proof, String> {
    open(&crate::data_dir())?.1.prove(challenge)
}

fn fresh() -> Device {
    #[cfg(windows)]
    let (name, kind) = (crate::system::computer(), if crate::system::laptop() { Kind::Laptop } else { Kind::Desktop });
    #[cfg(not(windows))]
    let (name, kind) = ("Linux".to_string(), Kind::Desktop);
    Device { id: String::new(), name, kind, created: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs()) }
}
fn read(dir: &Path) -> Option<Device> {
    serde_json::from_slice::<Device>(&fs::read(dir.join("device.json")).ok()?).ok().filter(|d| !d.name.is_empty())
}
/// Whole or not at all.
pub(crate) fn write(path: &Path, b: &[u8]) -> Result<(), String> {
    let new = path.with_extension("new");
    fs::write(&new, b).and_then(|_| fs::rename(&new, path)).map_err(|e| e.to_string())
}
fn save(dir: &Path, d: &Device) -> Result<(), String> {
    write(&dir.join("device.json"), &serde_json::to_vec(d).map_err(|e| e.to_string())?)
}
/// Several of our processes may come at the same time; the first one makes the device.
fn alone(dir: &Path) -> Result<fs::File, String> {
    let f = fs::create_dir_all(dir).and_then(|_| fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("device.lock"))).map_err(|e| e.to_string())?;
    f.lock().map_err(|e| e.to_string())?;
    Ok(f)
}
/// The key is tied to the Windows account, so a copied folder is not a second device with the same
/// identity. Where it cannot be read, a new device begins, under the old name.
pub(crate) fn open(dir: &Path) -> Result<(Device, Me), String> {
    let _one = alone(dir)?;
    ready(dir)
}
fn ready(dir: &Path) -> Result<(Device, Me), String> {
    let path = dir.join("device.key");
    let old = match fs::read(&path) {
        Ok(b) => tied(&b, false).and_then(|p| Me::from_pem(&p)).ok(),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        // Perhaps only for now, so it is not thrown away.
        Err(e) => return Err(e.to_string()),
    };
    let me = match old {
        Some(m) => m,
        None => {
            let pem = Me::create()?;
            write(&path, &tied(pem.as_bytes(), true)?)?;
            // The unprotected key of version 33.
            let _ = fs::remove_file(dir.join("drop.pem"));
            Me::from_pem(pem.as_bytes())?
        }
    };
    let mut d = read(dir).unwrap_or_else(fresh);
    if d.id != me.fingerprint {
        d = Device { id: me.fingerprint.clone(), created: fresh().created, ..d };
        save(dir, &d)?;
    }
    Ok((d, me))
}
pub fn rename_in(dir: &Path, name: &str) -> Result<Device, String> {
    let name = shown(name, LONGEST);
    if name.is_empty() {
        return Err("an empty name".into());
    }
    let _one = alone(dir)?;
    let mut d = ready(dir)?.0;
    d.name = name;
    save(dir, &d)?;
    Ok(d)
}

/// Locks to this Windows account, or unlocks.
#[cfg(windows)]
fn tied(b: &[u8], lock: bool) -> Result<Vec<u8>, String> {
    use windows::Win32::{Foundation::*, Security::Cryptography::*};
    let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if lock { CryptProtectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) } else { CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) }.map_err(|e| e.to_string())?;
        let v = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(to.pbData as _)));
        Ok(v)
    }
}
/// Elsewhere this program is only tested.
#[cfg(not(windows))]
fn tied(b: &[u8], _: bool) -> Result<Vec<u8>, String> {
    Ok(b.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("ultra-device-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn made_once_and_renamed() {
        let d = dir("once");
        // Several processes at the same time
        let ids: Vec<_> = std::thread::scope(|t| (0..6).map(|_| t.spawn(|| open(&d).unwrap().0.id)).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).collect());
        assert!(ids[0].len() == 64 && ids.iter().all(|i| *i == ids[0]));
        let r = rename_in(&d, "  Herný\u{202e} počítač\n").unwrap();
        assert_eq!((r.name.as_str(), &r.id), ("Herný počítač", &ids[0]));
        assert!(rename_in(&d, " \n").is_err());
        assert_eq!(open(&d).unwrap().0, r);
        if cfg!(windows) {
            assert!(!String::from_utf8_lossy(&fs::read(d.join("device.key")).unwrap()).contains("PRIVATE"));
        }
        // A key from elsewhere: another device, the name stays.
        fs::write(d.join("device.key"), "x").unwrap();
        let n = open(&d).unwrap().0;
        assert!(n.id != r.id && n.name == r.name);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn unknown_kinds() {
        let k = |s: &str| serde_json::from_str::<Kind>(s).unwrap();
        assert_eq!([k("\"laptop\""), k("\"mac\""), k("\"fridge\"")], [Kind::Laptop, Kind::Mac, Kind::Desktop]);
        assert_eq!(serde_json::to_string(&Kind::Phone).unwrap(), "\"phone\"");
    }
    #[test]
    fn a_server_can_check_it() {
        use ring::signature::{UnparsedPublicKey, ECDSA_P256_SHA256_ASN1};
        use rustls::pki_types::{pem::PemObject, CertificateDer};
        let d = dir("proof");
        let (dev, me) = open(&d).unwrap();
        let p = me.prove("abc").unwrap();
        assert!(!p.certificate.contains("PRIVATE"));
        let cert = CertificateDer::from_pem_slice(p.certificate.as_bytes()).unwrap();
        assert_eq!(crate::tls::fingerprint(&cert), dev.id);
        // An uncompressed point after the name of its curve is the public key.
        let curve = [6, 8, 0x2a, 0x86, 0x48, 0xce, 0x3d, 3, 1, 7, 3, 66, 0];
        let at = cert.windows(curve.len()).position(|w| w == curve).unwrap() + curve.len();
        let key = UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, &cert[at..at + 65]);
        let sig: Vec<u8> = (0..p.signature.len()).step_by(2).map(|n| u8::from_str_radix(&p.signature[n..n + 2], 16).unwrap()).collect();
        assert!(key.verify(b"Ultra Accessories device\nabc", &sig).is_ok() && key.verify(b"abc", &sig).is_err());
        fs::remove_dir_all(d).unwrap();
    }
}
