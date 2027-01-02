//! The Ultra Labs account this device belongs to, if any. The app is whole without one.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
mod link;
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
mod web;

pub use link::Fail;
#[cfg(windows)]
use link::Link;
use crate::device::Kind;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::Path};

/// `account.json`
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Account {
    pub name: String,
    /// The picture itself as `data:`.
    #[serde(default)]
    pub picture: Option<String>,
    /// All devices of the account, this one too.
    #[serde(default)]
    pub devices: Vec<Own>,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Own {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: Kind,
    /// This computer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub current: bool,
    /// When the server last heard of it, as it says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<serde_json::Value>,
}
impl Own {
    pub fn new(id: String, name: String, kind: Kind) -> Own {
        Own { id, name, kind, current: false, seen: None }
    }
}

/// Where accounts live, by the keys `account_issuer` and `account_api` of `island.cfg`. There is no public
/// server yet, so they are absent and signing in is not offered.
#[cfg(windows)]
fn link() -> Option<Link> {
    let (issuer, api) = servers()?;
    Some(Link { dir: crate::data_dir(), issuer, api })
}
/// Whether signing in can be offered.
#[cfg(windows)]
pub fn available() -> bool {
    servers().is_some()
}
#[cfg(windows)]
fn servers() -> Option<(String, String)> {
    let (issuer, api) = crate::system::servers()?;
    let (a, b) = (web::parse(&issuer)?, web::parse(&api)?);
    // The token is not to be sent more weakly than it came.
    let good = b.secure || !a.secure;
    good.then_some((issuer, api))
}
/// `None` while nobody is signed in. Only reads a file.
#[cfg(windows)]
pub fn state() -> Option<Account> {
    read(&crate::system::dir())
}
/// Tells the other parts when something is not as it was. Not on every call, as they may call in turn.
#[cfg(windows)]
fn with<T>(f: impl FnOnce(&Link) -> Result<T, Fail>) -> Result<T, Fail> {
    let l = link().ok_or(Fail::Offline)?;
    let now = || (state(), crate::device::look().name);
    let before = now();
    let r = f(&l);
    if now() != before {
        crate::system::tell();
    }
    r
}
/// Opens the browser and waits for up to five minutes; `stop` ends the waiting. All of these block.
#[cfg(windows)]
pub fn sign_in(stop: &std::sync::atomic::AtomicBool) -> Result<Account, Fail> {
    with(|l| l.sign_in(&crate::system::browse, stop, crate::system::settings().sk))
}
#[cfg(windows)]
pub fn sign_out() -> Result<(), Fail> {
    with(Link::sign_out)
}
/// What changed on the server. `Ok(None)` while nobody is signed in.
#[cfg(windows)]
pub fn refresh() -> Result<Option<Account>, Fail> {
    if !crate::system::dir().join("session.key").exists() {
        return Ok(None);
    }
    with(Link::refresh)
}
#[cfg(windows)]
pub fn rename(id: &str, name: &str) -> Result<Option<Account>, Fail> {
    with(|l| l.rename(id, name))
}
/// Takes a device off the account; this one is signed out.
#[cfg(windows)]
pub fn remove(id: &str) -> Result<Option<Account>, Fail> {
    with(|l| l.remove(id))
}
fn read(dir: &Path) -> Option<Account> {
    serde_json::from_slice(&std::fs::read(dir.join("account.json")).ok()?).ok()
}
fn write(dir: &Path, a: &Account) -> Result<(), String> {
    crate::device::write(&dir.join("account.json"), &serde_json::to_vec(a).map_err(|e| e.to_string())?)
}
impl Account {
    pub fn ids(&self) -> HashSet<String> {
        self.devices.iter().map(|d| d.id.to_uppercase()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_in_a_file() {
        let d = std::env::temp_dir().join(format!("ultra-account-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(read(&d), None);
        let a = Account { name: "Jana".into(), picture: None, devices: vec![Own::new("ab".into(), "Notebook".into(), Kind::Laptop)] };
        write(&d, &a).unwrap();
        assert_eq!(read(&d).as_ref(), Some(&a));
        assert!(a.ids().contains("AB"));
        // A server may say less or more.
        std::fs::write(d.join("account.json"), r#"{"name":"Jana","devices":[{"id":"a","name":"b","since":3}],"plan":"free"}"#).unwrap();
        assert_eq!(read(&d).unwrap().devices[0].kind, Kind::Desktop);
        std::fs::remove_dir_all(d).unwrap();
    }
}
