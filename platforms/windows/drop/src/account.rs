//! The Ultra Labs account this device belongs to, if any. Signing in is not here yet: it needs the
//! server described in README.md, and writes its answer with `save`.
use crate::device::Kind;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::Path};

/// `account.json`
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Account {
    pub name: String,
    /// An address of a picture, or the picture itself as `data:`.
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
}

/// `None` while nobody is signed in.
#[cfg(windows)]
pub fn state() -> Option<Account> {
    read(&crate::system::dir())
}
/// After signing in, and whenever the server says that the devices changed.
#[cfg(windows)]
pub fn save(a: &Account) -> Result<(), String> {
    write(&crate::data_dir(), a)?;
    crate::system::tell();
    Ok(())
}
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn read(dir: &Path) -> Option<Account> {
    serde_json::from_slice(&std::fs::read(dir.join("account.json")).ok()?).ok()
}
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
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
        let a = Account { name: "Jana".into(), picture: None, devices: vec![Own { id: "ab".into(), name: "Notebook".into(), kind: Kind::Laptop }] };
        write(&d, &a).unwrap();
        assert_eq!(read(&d).as_ref(), Some(&a));
        assert!(a.ids().contains("AB"));
        // A server may say less or more.
        std::fs::write(d.join("account.json"), r#"{"name":"Jana","devices":[{"id":"a","name":"b","since":3}],"plan":"free"}"#).unwrap();
        assert_eq!(read(&d).unwrap().devices[0].kind, Kind::Desktop);
        std::fs::remove_dir_all(d).unwrap();
    }
}
