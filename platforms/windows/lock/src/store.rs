//! `lock.dat`: the locked programs, how they open and the hash of the PIN. Windows encrypts it for
//! the signed-in account. A file that is missing or cannot be read means that nothing is locked,
//! so a damaged file never keeps the user out.
use crate::model::{self, Again};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use windows::Win32::{
    Foundation::{LocalFree, HLOCAL},
    Security::Cryptography::*,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Locked {
    pub key: String,
    pub name: String,
    /// Path or `shell:AppsFolder\…`, for the icon only.
    pub source: String,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Pin {
    salt: Vec<u8>,
    hash: Vec<u8>,
    rounds: u64,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    pub off: bool,
    pub apps: Vec<Locked>,
    pub again: Again,
    /// Windows Hello opens the programs. With a PIN as well, either of them does.
    pub hello: bool,
    pub pin: Option<Pin>,
    pub fails: u32,
    /// Seconds since 1970 before which no PIN is taken.
    pub until: u64,
    /// When everything is unlocked for good because the PIN was forgotten.
    pub reset: Option<u64>,
}

const ROUNDS: u64 = 600_000;
/// How long somebody who forgot the PIN waits.
pub const RESET: u64 = 3600;

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
fn path() -> PathBuf {
    crate::data_dir().join("lock.dat")
}
fn dpapi(b: &[u8], lock: bool) -> Result<Vec<u8>, String> {
    let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if lock { CryptProtectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) } else { CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) }.map_err(|e| e.to_string())?;
        let v = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(to.pbData as _)));
        Ok(v)
    }
}
fn derive(pin: &str, salt: &[u8], rounds: u64) -> Result<Vec<u8>, String> {
    let mut out = vec![0u8; 32];
    unsafe { BCryptDeriveKeyPBKDF2(BCRYPT_HMAC_SHA256_ALG_HANDLE, Some(pin.as_bytes()), Some(salt), rounds, &mut out, 0) }.ok().map_err(|e| e.to_string())?;
    Ok(out)
}
impl Pin {
    pub fn new(pin: &str) -> Result<Pin, String> {
        let mut salt = vec![0u8; 16];
        unsafe { BCryptGenRandom(None, &mut salt, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().map_err(|e| e.to_string())?;
        Ok(Pin { hash: derive(pin, &salt, ROUNDS)?, salt, rounds: ROUNDS })
    }
    pub fn is(&self, pin: &str) -> bool {
        derive(pin, &self.salt, self.rounds).is_ok_and(|h| h.len() == self.hash.len() && h.iter().zip(&self.hash).fold(0, |d, (a, b)| d | a ^ b) == 0)
    }
}

impl Store {
    pub fn load() -> Store {
        let Ok(b) = std::fs::read(path()) else { return Store::default() };
        match dpapi(&b, false).and_then(|b| serde_json::from_slice::<Store>(&b).map_err(|e| e.to_string())) {
            Ok(mut s) => {
                // The time is up for whoever forgot the PIN.
                if s.reset.is_some_and(|t| model::left(t, now(), RESET) == 0) {
                    s = Store::default();
                    if let Err(e) = s.save() {
                        crate::log(&format!("reset: {e}"));
                    }
                }
                s
            }
            Err(e) => {
                crate::log(&format!("lock.dat cannot be read, nothing is locked: {e}"));
                Store::default()
            }
        }
    }
    pub fn save(&self) -> Result<(), String> {
        let b = dpapi(&serde_json::to_vec(self).map_err(|e| e.to_string())?, true)?;
        let tmp = path().with_extension("dat.tmp");
        std::fs::write(&tmp, b).and_then(|_| std::fs::rename(&tmp, path())).map_err(|e| e.to_string())
    }
    /// Changes the newest state, so that two processes do not undo each other's work.
    pub fn change(f: impl FnOnce(&mut Store)) -> Result<Store, String> {
        let mut s = Store::load();
        f(&mut s);
        s.save()?;
        Ok(s)
    }
    /// Something is locked and there is a way to open it.
    pub fn active(&self) -> bool {
        !self.off && !self.apps.is_empty() && self.set_up()
    }
    pub fn set_up(&self) -> bool {
        self.hello || self.pin.is_some()
    }
    /// Minutes until the lock goes away for whoever forgot the PIN.
    pub fn minutes(&self) -> Option<u64> {
        self.reset.map(|t| model::left(t, now(), RESET).div_ceil(60))
    }
    pub fn wait(&self) -> u64 {
        model::left(self.until, now(), 300)
    }
}

/// How a PIN was taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Try {
    Right,
    Wrong,
    /// Too many wrong ones; seconds to wait.
    Wait(u64),
}
/// Takes a noticeable part of a second on purpose.
pub fn try_pin(pin: &str) -> Try {
    let s = Store::load();
    let Some(p) = &s.pin else { return Try::Wrong };
    if s.wait() > 0 {
        return Try::Wait(s.wait());
    }
    let right = p.is(pin);
    let r = Store::change(|s| {
        if right {
            // Whoever knows the PIN also stops a reset that somebody else has asked for.
            (s.fails, s.until, s.reset) = (0, 0, None);
        } else {
            s.fails += 1;
            s.until = now() + model::pause(s.fails);
        }
    });
    if let Err(e) = &r {
        crate::log(&format!("counting: {e}"));
    }
    match (right, r.map_or(0, |s| s.wait())) {
        (true, _) => Try::Right,
        (_, 0) => Try::Wrong,
        (_, n) => Try::Wait(n),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // One test, because the folder comes from a variable of the whole process.
    #[test]
    fn keeps_secrets_and_never_locks_out() {
        let d = std::env::temp_dir().join(format!("ultra-lock-{}", std::process::id()));
        std::env::set_var("APPDATA", &d);
        assert!(!Store::load().active());
        let app = Locked { key: r"exe:c:\a.exe".into(), name: "Tajná appka".into(), source: r"C:\a.exe".into() };
        // Without a way to open it nothing is locked.
        assert!(!Store::change(|s| s.apps.push(app.clone())).unwrap().active());
        let p = Pin::new("2580").unwrap();
        assert!(p.is("2580") && !p.is("2581") && Pin::new("2580").unwrap().hash != p.hash);
        assert!(Store::change(|s| s.pin = Some(p)).unwrap().active());
        assert_eq!(Store::load().apps, [app]);
        let raw = std::fs::read(path()).unwrap();
        assert!(!raw.windows(5).any(|w| w == b"Tajn\xc3" || w == b"a.exe"));

        assert_eq!(try_pin("1111"), Try::Wrong);
        assert_eq!(try_pin("2580"), Try::Right);
        for _ in 0..4 {
            assert_eq!(try_pin("1111"), Try::Wrong);
        }
        assert!(matches!(try_pin("1111"), Try::Wait(29..=30)));
        // Not even the right one now.
        assert!(matches!(try_pin("2580"), Try::Wait(_)));
        Store::change(|s| (s.until, s.reset) = (0, Some(now() + 60))).unwrap();
        assert!(Store::load().active());
        assert_eq!(try_pin("2580"), Try::Right);
        assert_eq!((Store::load().reset, Store::load().fails), (None, 0));
        Store::change(|s| s.reset = Some(now())).unwrap();
        assert!(!Store::load().active() && Store::load().pin.is_none() && Store::load().apps.is_empty());

        std::fs::write(path(), "nonsense").unwrap();
        assert!(!Store::load().active());
        std::fs::remove_dir_all(d).unwrap();
    }
}
