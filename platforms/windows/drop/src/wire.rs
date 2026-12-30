//! What our apps tell each other. The way in short: a hello over multicast, then HTTPS straight between
//! the two, `hello`, `offer`, `file` and `stop` under `API`. README.md has the whole of it.
use crate::device::Kind;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, net::Ipv4Addr};

pub const PORT: u16 = 45177;
/// Addresses for use inside one organisation or home; nothing else is known to use this one.
pub const GROUP: Ipv4Addr = Ipv4Addr::new(239, 255, 76, 85);
/// Its number goes up when an older version would no longer understand.
pub const API: &str = "/ultra/1/";
pub const VERSION: u32 = 1;

/// A device about itself.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Info {
    /// `VERSION`. A message without it is not ours.
    pub ultra: u32,
    /// Only a hint in the hello; what counts is the certificate.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: Kind,
    /// Where it listens.
    pub port: u16,
    /// It shows a code that can be written on another device.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub code: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct File {
    /// With folders, divided by `/`.
    pub name: String,
    pub size: u64,
}

#[derive(Serialize, Deserialize)]
pub struct Offer {
    pub from: Info,
    pub files: HashMap<String, File>,
}
#[derive(Serialize, Deserialize)]
pub struct Accepted {
    pub session: String,
    /// A token for each file that is wanted.
    pub files: HashMap<String, String>,
}

/// Undoes percent-encoding.
fn decode(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        let hex = |n: usize| b.get(n).and_then(|c| (*c as char).to_digit(16));
        match (b[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(a), Some(c)) => {
                out.push((a * 16 + c) as u8);
                i += 3;
            }
            (c, ..) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
pub fn query(q: &str) -> HashMap<String, String> {
    q.split('&').filter_map(|p| p.split_once('=')).map(|(k, v)| (decode(k), decode(v))).collect()
}
/// For values in a query.
pub fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// For a name shown to the user: one line, no signs that turn the writing around, not endless.
pub fn shown(s: &str, most: usize) -> String {
    let s: String = s.chars().filter(|c| !c.is_control() && !matches!(*c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')).take(most).collect();
    s.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_its_own() {
        let i: Info = serde_json::from_str(r#"{"ultra":1,"id":"AB","name":"Notebook","kind":"laptop","port":45177,"new":1}"#).unwrap();
        assert!(i.kind == Kind::Laptop && i.port == PORT);
        // Another program on the same address
        assert!(serde_json::from_str::<Info>(r#"{"alias":"x","fingerprint":"AB","port":53317,"protocol":"https"}"#).is_err());
    }
    #[test]
    fn queries_and_names() {
        let q = query("session=a%2Fb&token=%C4%8D&bad&x=%zz");
        assert!(q["session"] == "a/b" && q["token"] == "č" && q["x"] == "%zz");
        assert_eq!(query(&format!("k={}", encode("a b/č&=")))["k"], "a b/č&=");
        assert_eq!(shown("a\u{202e}gpj.exe\n", 99), "agpj.exe");
    }
}
