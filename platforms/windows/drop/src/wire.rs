//! What devices tell each other: version 2 of the open LocalSend protocol
//! (https://github.com/localsend/protocol), so that its free apps for Mac, iPhone, Android and
//! Linux can send to us and receive from us.
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, net::Ipv4Addr};

pub const PORT: u16 = 53317;
pub const GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 167);
pub const API: &str = "/api/localsend/v2/";
/// Ours, so that two computers with this program know each other.
pub const MODEL: &str = "Ultra Drop";

fn https() -> String {
    "https".into()
}
/// A device about itself. In answers `port` and `protocol` are missing.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub alias: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub device_model: Option<String>,
    #[serde(default)]
    pub device_type: Option<String>,
    #[serde(default)]
    pub fingerprint: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default = "https")]
    pub protocol: String,
    #[serde(default)]
    pub download: bool,
    /// Only over multicast: the sender wants to hear from the others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub announce: Option<bool>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct File {
    pub id: String,
    pub file_name: String,
    pub size: u64,
    #[serde(default)]
    pub file_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// The text itself when a message is sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Offer {
    pub info: Info,
    pub files: HashMap<String, File>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Accepted {
    pub session_id: String,
    /// A token for each file that is wanted.
    pub files: HashMap<String, String>,
}

/// A rough type from the ending; others use it to pick a picture or the photo library.
pub fn kind(name: &str) -> &'static str {
    match name.rsplit_once('.').map(|e| e.1.to_lowercase()).as_deref() {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("heic") => "image/heic",
        Some("svg") => "image/svg+xml",
        Some("mp4" | "m4v") => "video/mp4",
        Some("mov") => "video/quicktime",
        Some("mkv") => "video/x-matroska",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("m4a") => "audio/mp4",
        Some("pdf") => "application/pdf",
        Some("txt" | "md" | "log") => "text/plain",
        Some("zip") => "application/zip",
        _ => "application/octet-stream",
    }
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
    fn reads_what_others_send() {
        let i: Info = serde_json::from_str(r#"{"alias":"Nice Orange","version":"2.0","deviceModel":null,"deviceType":"mobile","fingerprint":"AB","port":53317,"protocol":"https","download":true,"announce":true,"new":1}"#).unwrap();
        assert!(i.announce == Some(true) && i.device_model.is_none() && i.port == PORT);
        // An answer has no port, and very old ones no more than a name.
        assert_eq!(serde_json::from_str::<Info>(r#"{"alias":"x"}"#).unwrap().protocol, "https");
        assert!(!serde_json::to_string(&Info::default()).unwrap().contains("announce"));
        let o: Offer = serde_json::from_str(r#"{"info":{"alias":"x"},"files":{"a":{"id":"a","fileName":"b.png","size":3,"fileType":"image/png","sha256":null,"metadata":{"modified":"2021-01-01T12:34:56Z"}}}}"#).unwrap();
        assert_eq!(o.files["a"].file_name, "b.png");
    }
    #[test]
    fn queries_and_names() {
        let q = query("sessionId=a%2Fb&token=%C4%8D&bad&x=%zz");
        assert!(q["sessionId"] == "a/b" && q["token"] == "č" && q["x"] == "%zz");
        assert_eq!(query(&format!("k={}", encode("a b/č&=")))["k"], "a b/č&=");
        assert_eq!(shown("a\u{202e}gpj.exe\n", 99), "agpj.exe");
    }
}
