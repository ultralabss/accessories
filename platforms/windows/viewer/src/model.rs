//! What needs no Windows: which files are ours, parts of files, turning a JPEG, what is remembered.
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs, io, path::Path};

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Picture,
    Video,
}
/// A type of file the viewer opens.
pub struct Type {
    pub ext: &'static str,
    pub kind: Kind,
    /// Counted among the defaults; the rest are only offered in "Open with".
    pub main: bool,
    /// What the page gets. Empty where the page cannot show it and Windows has to read it.
    pub mime: &'static str,
}
const fn t(ext: &'static str, kind: Kind, main: bool, mime: &'static str) -> Type {
    Type { ext, kind, main, mime }
}
use Kind::*;
pub const TYPES: &[Type] = &[
    t("jpg", Picture, true, "image/jpeg"),
    t("jpeg", Picture, true, "image/jpeg"),
    t("png", Picture, true, "image/png"),
    t("webp", Picture, true, "image/webp"),
    t("gif", Picture, true, "image/gif"),
    t("heic", Picture, true, ""),
    t("bmp", Picture, true, "image/bmp"),
    t("jfif", Picture, false, "image/jpeg"),
    t("avif", Picture, false, "image/avif"),
    t("svg", Picture, false, "image/svg+xml"),
    t("ico", Picture, false, "image/x-icon"),
    t("heif", Picture, false, ""),
    t("tif", Picture, false, ""),
    t("tiff", Picture, false, ""),
    t("jxl", Picture, false, ""),
    t("dng", Picture, false, ""),
    t("cr2", Picture, false, ""),
    t("cr3", Picture, false, ""),
    t("nef", Picture, false, ""),
    t("arw", Picture, false, ""),
    t("mp4", Video, true, "video/mp4"),
    t("mov", Video, true, "video/mp4"),
    t("mkv", Video, true, "video/x-matroska"),
    t("webm", Video, true, "video/webm"),
    t("m4v", Video, false, "video/mp4"),
    t("ogv", Video, false, "video/ogg"),
];
pub fn kind(path: &str) -> Option<&'static Type> {
    let (stem, ext) = path.rsplit(['\\', '/']).next()?.rsplit_once('.')?;
    TYPES.iter().find(|t| !stem.is_empty() && t.ext.eq_ignore_ascii_case(ext))
}

/// Undoes `encodeURIComponent`.
pub fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let hex = |n: usize| b.get(n).and_then(|c| (*c as char).to_digit(16));
        if let (b'%', Some(a), Some(c)) = (b[i], hex(i + 1), hex(i + 2)) {
            out.push((a * 16 + c) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The first and last byte asked for by a `Range` header, at most `most` bytes. `Err` is a range outside the file.
pub fn range(header: &str, size: u64, most: u64) -> Result<Option<(u64, u64)>, ()> {
    let Some((a, b)) = header.trim().strip_prefix("bytes=").and_then(|r| r.split(',').next()).and_then(|r| r.trim().split_once('-')) else { return Ok(None) };
    let (from, to) = match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(a), Ok(b)) if a <= b => (a, b),
        (Ok(a), Err(_)) if b.is_empty() => (a, u64::MAX),
        // The last bytes
        (Err(_), Ok(n)) if a.is_empty() && n > 0 => (size.saturating_sub(n), u64::MAX),
        _ => return Ok(None),
    };
    if from >= size {
        return Err(());
    }
    Ok(Some((from, to.min(size - 1).min(from.saturating_add(most - 1)))))
}

/// What is inside a video, from the names in its beginning and end: Windows needs an extension for HEVC,
/// and some kinds of sound it does not play at all.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Inside {
    pub hevc: bool,
    pub sound: bool,
}
pub fn inside(b: &[u8]) -> Inside {
    let has = |l: &[&[u8]]| l.iter().any(|n| b.windows(n.len()).any(|w| w == *n));
    Inside {
        hevc: has(&[b"hvc1", b"hev1", b"dvh1", b"dvhe", b"V_MPEGH/ISO/HEVC"]),
        sound: has(&[b"mp4a", b"ac-3", b"ec-3", b"Opus", b"alac", b"dtsc", b"dtsh", b"sowt", b"twos", b"lpcm", b"A_AAC", b"A_AC3", b"A_EAC3", b"A_DTS", b"A_OPUS", b"A_VORBIS", b"A_FLAC", b"A_MPEG", b"A_PCM", b"A_TRUEHD", b"vorbis"]),
    }
}

// Turning a JPEG without packing it again: only the note on which side is up changes.

/// The note on how a picture lies, after a quarter turn to the right.
fn turned(o: u16) -> u16 {
    [0, 6, 7, 8, 5, 2, 3, 4, 1][o as usize]
}
#[derive(Debug, PartialEq)]
pub enum Turn {
    /// Write these bytes at this place.
    Patch(u64, [u8; 2]),
    /// Put a new part with the note at this place.
    Insert(usize, Vec<u8>),
}
/// How to turn a JPEG by quarters to the right. `None` if the file is not as expected; then it stays as it is.
pub fn turn(b: &[u8], quarters: u32) -> Option<Turn> {
    let by = |mut o: u16| {
        (0..quarters % 4).for_each(|_| o = turned(o));
        o
    };
    if !b.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let (mut at, mut after) = (2, 2);
    loop {
        let (mark, len) = (b.get(at..at + 2)?, u16::from_be_bytes(b.get(at + 2..at + 4)?.try_into().ok()?) as usize);
        if mark[0] != 0xff || len < 2 {
            return None;
        }
        let end = at + 2 + len;
        match mark[1] {
            0xe0 => after = end,
            0xe1 if b.get(at + 4..at + 10) == Some(b"Exif\0\0") => {
                let base = at + 10;
                let tiff = b.get(base..end)?;
                let little = match tiff.get(..4)? {
                    [b'I', b'I', 42, 0] => true,
                    [b'M', b'M', 0, 42] => false,
                    _ => return None,
                };
                let u16_ = |i: usize| tiff.get(i..i + 2).map(|x| [x[0], x[1]]).map(|x| if little { u16::from_le_bytes(x) } else { u16::from_be_bytes(x) });
                let u32_ = |i: usize| tiff.get(i..i + 4).map(|x| [x[0], x[1], x[2], x[3]]).map(|x| if little { u32::from_le_bytes(x) } else { u32::from_be_bytes(x) });
                let first = u32_(4)? as usize;
                for n in 0..u16_(first)? as usize {
                    let e = first + 2 + n * 12;
                    if u16_(e)? == 0x112 {
                        if u16_(e + 2)? != 3 || u32_(e + 4)? != 1 {
                            return None;
                        }
                        // Some programs write 0 for "not known".
                        let o = by(match u16_(e + 8)? { 0 => 1, o @ 1..=8 => o, _ => return None });
                        return Some(Turn::Patch((base + e + 8) as u64, if little { o.to_le_bytes() } else { o.to_be_bytes() }));
                    }
                }
                // There is a note on the picture, but not this one, and no room for it.
                return None;
            }
            // The picture itself begins, or its tables: there was no note.
            0xda | 0xdb | 0xc0..=0xc2 => break,
            _ => {}
        }
        at = end;
    }
    let mut p = vec![0xff, 0xe1, 0, 34];
    p.extend(b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01");
    p.extend(by(1).to_be_bytes());
    p.extend([0; 6]);
    Some(Turn::Insert(after, p))
}

// What is remembered

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Memory {
    pub volume: f64,
    pub muted: bool,
    pub strip: bool,
    pub info: bool,
    /// Where a video was left: seconds, and when.
    pub left: HashMap<String, (f64, u64)>,
}
impl Default for Memory {
    fn default() -> Self {
        Memory { volume: 1.0, muted: false, strip: false, info: false, left: HashMap::new() }
    }
}
impl Memory {
    pub fn load(p: &Path) -> Memory {
        fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self, p: &Path) -> io::Result<()> {
        if let Some(d) = p.parent() {
            fs::create_dir_all(d)?;
        }
        let new = p.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&new, serde_json::to_vec(self)?)?;
        fs::rename(&new, p)
    }
    /// A video seen to its end begins anew the next time. The oldest are forgotten.
    pub fn leave(&mut self, path: &str, at: f64, long: f64, now: u64) {
        let key = path.to_lowercase();
        if long < 60.0 || at < 10.0 || at > long - (long * 0.04).clamp(5.0, 60.0) {
            self.left.remove(&key);
            return;
        }
        self.left.insert(key, (at, now));
        while self.left.len() > 300 {
            let Some(old) = self.left.iter().min_by_key(|(_, v)| v.1).map(|(k, _)| k.clone()) else { break };
            self.left.remove(&old);
        }
    }
}

/// How a folder is sorted in the file manager: by what, and whether downwards.
pub fn order(files_json: &[u8], dir: &str, downloads: &str, pictures: &str) -> (String, bool) {
    let key = |s: &str| s.to_lowercase().trim_end_matches('\\').to_string();
    let dir = key(dir);
    let v: serde_json::Value = serde_json::from_slice(files_json).unwrap_or_default();
    let v = &v["views"][&dir];
    match v["by"].as_str() {
        Some(by) if !by.is_empty() => (by.into(), v["down"].as_bool().unwrap_or(false)),
        // As the file manager begins there
        _ if dir == key(downloads) => ("created".into(), true),
        _ if dir == key(pictures) => ("modified".into(), true),
        _ => ("name".into(), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types() {
        assert_eq!(kind(r"C:\a.b\x.JPG").unwrap().kind, Picture);
        assert_eq!(kind("x.mkv").unwrap().kind, Video);
        assert!(kind(r"C:\a.png\x").is_none() && kind(".jpg").is_none() && kind("a.exe").is_none());
    }
    #[test]
    fn address() {
        assert_eq!(decode("C%3A%5C%C4%8Daj%20100%25.png"), "C:\\čaj 100%.png");
        assert_eq!(decode("a%zz%"), "a%zz%");
    }
    #[test]
    fn ranges() {
        assert_eq!(range("bytes=0-", 100, 10), Ok(Some((0, 9))));
        assert_eq!(range("bytes=95-", 100, 10), Ok(Some((95, 99))));
        assert_eq!(range("bytes=5-7", 100, 10), Ok(Some((5, 7))));
        assert_eq!(range("bytes=-3", 100, 10), Ok(Some((97, 99))));
        assert_eq!(range("bytes=100-", 100, 10), Err(()));
        assert_eq!(range("bytes=0-", 0, 10), Err(()));
        assert_eq!(range("bytes=9-3", 100, 10), Ok(None));
        assert_eq!(range("lines=1", 100, 10), Ok(None));
    }
    #[test]
    fn what_is_inside() {
        assert_eq!(inside(b"..hvc1...mp4a"), Inside { hevc: true, sound: true });
        assert_eq!(inside(b"avc1"), Inside::default());
    }
    #[test]
    fn four_turns_are_none() {
        for o in 1..=8 {
            assert_eq!((0..4).fold(o, |o, _| turned(o)), o);
        }
        assert_eq!((turned(1), turned(6), turned(3), turned(8)), (6, 3, 8, 1));
    }
    fn apply(b: &[u8], q: u32) -> Vec<u8> {
        let mut b = b.to_vec();
        match turn(&b, q).unwrap() {
            Turn::Patch(at, v) => b[at as usize..at as usize + 2].copy_from_slice(&v),
            Turn::Insert(at, v) => drop(b.splice(at..at, v)),
        }
        b
    }
    #[test]
    fn jpeg_without_a_note_gets_one_and_then_keeps_it() {
        let plain = [0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2, 0xff, 0xdb, 0, 3, 9, 0xff, 0xda, 0, 2, 7, 7];
        let one = apply(&plain, 1);
        assert_eq!(one.len(), plain.len() + 36);
        assert_eq!(&one[..8], &plain[..8]);
        assert_eq!(&one[44..], &plain[8..]);
        assert!(matches!(turn(&one, 1), Some(Turn::Patch(_, [0, 3]))));
        assert!(matches!(turn(&apply(&one, 2), 1), Some(Turn::Patch(_, [0, 1]))));
    }
    #[test]
    fn what_is_no_jpeg_stays() {
        assert_eq!(turn(b"\x89PNG", 1), None);
        assert_eq!(turn(&[0xff, 0xd8, 0xff, 0xe1, 0xff], 1), None);
        // A note without the side
        let mut b = vec![0xff, 0xd8, 0xff, 0xe1, 0, 22];
        b.extend(b"Exif\0\0II*\0\x08\0\0\0\0\0");
        b.extend([0; 4]);
        assert_eq!(turn(&b, 1), None);
    }
    #[test]
    fn places_in_videos() {
        let mut m = Memory::default();
        m.leave("C:\\A.mp4", 50.0, 600.0, 1);
        assert_eq!(m.left["c:\\a.mp4"], (50.0, 1));
        m.leave("c:\\a.mp4", 595.0, 600.0, 2);
        assert!(m.left.is_empty());
        m.leave("short", 20.0, 40.0, 2);
        assert!(m.left.is_empty());
        (0..302).for_each(|i| m.leave(&i.to_string(), 50.0, 600.0, i));
        assert!(m.left.len() == 300 && !m.left.contains_key("0") && m.left.contains_key("301"));
    }
    #[test]
    fn order_of_the_file_manager() {
        let j = br#"{"views":{"c:\\x":{"mode":"list","by":"size","down":true,"lay":""}}}"#;
        let o = |d| order(j, d, r"C:\U\Downloads", r"C:\U\Pictures");
        assert_eq!(o(r"C:\X\"), ("size".into(), true));
        assert_eq!(o(r"C:\u\downloads"), ("created".into(), true));
        assert_eq!(o(r"C:\y"), ("name".into(), false));
    }
}
