//! Where received files go. Names come from strangers, so nothing of them is trusted.
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// One part of a path that Windows takes as a plain name.
fn part(s: &str) -> Option<String> {
    let s = crate::wire::shown(s, 400);
    let mut s: String = s.chars().map(|c| if "<>:\"|?*/\\".contains(c) { '_' } else { c }).collect();
    // Long names keep their ending.
    let units = |s: &str| s.encode_utf16().count();
    if units(&s) > 180 {
        let end: String = s.rsplit_once('.').map(|e| e.1).filter(|e| units(e) < 20).map(|e| format!(".{e}")).unwrap_or_default();
        while units(&s) > 180 - units(&end) {
            s.pop();
        }
        s += &end;
    }
    let s = s.trim_end_matches(['.', ' ']).trim_start().to_string();
    if s.is_empty() {
        return None;
    }
    let base = s.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let port = |p: &str| base.strip_prefix(p).is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c)));
    let taken = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&base.as_str()) || port("COM") || port("LPT");
    Some(if taken { format!("_{s}") } else { s })
}
/// The folders and the name of a file; never empty and never a way out of the folder.
pub fn clean(name: &str) -> Vec<String> {
    let mut v: Vec<String> = name.split(['/', '\\']).filter_map(part).collect();
    if v.len() > 12 {
        v.drain(..v.len() - 12);
    }
    if v.is_empty() {
        v.push("file".into());
    }
    v
}

fn numbered(name: &str, n: u32) -> String {
    match name.rsplit_once('.') {
        _ if n == 1 => name.into(),
        Some((a, e)) if !a.is_empty() => format!("{a} ({n}).{e}"),
        _ => format!("{name} ({n})"),
    }
}
/// Makes a new folder, with a number where the name is taken.
pub fn folder(dir: &Path, name: &str) -> io::Result<PathBuf> {
    for n in 1..10_000 {
        let p = dir.join(if n == 1 { name.to_string() } else { format!("{name} ({n})") });
        match fs::create_dir(&p) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            r => return r.map(|_| p),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}
/// Gives a finished file its name without ever taking the place of another.
pub fn settle(from: &Path, dir: &Path, name: &str) -> io::Result<PathBuf> {
    for n in 1..10_000 {
        let p = dir.join(numbered(name, n));
        // Takes the name first, so that two at once cannot both have it.
        match fs::OpenOptions::new().write(true).create_new(true).open(&p) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            r => drop(r?),
        }
        return match fs::rename(from, &p) {
            Ok(()) => {
                mark(&p);
                Ok(p)
            }
            Err(e) => {
                let _ = fs::remove_file(&p);
                Err(e)
            }
        };
    }
    Err(io::ErrorKind::AlreadyExists.into())
}
/// Windows then warns before a received program is started, as with a download.
fn mark(_p: &Path) {
    #[cfg(windows)]
    {
        let mut s = _p.as_os_str().to_os_string();
        s.push(":Zone.Identifier");
        // Not on FAT, which has no room for it.
        let _ = fs::write(s, "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_inside() {
        let c = |s| clean(s).join("|");
        assert_eq!(c("../../a/../b.txt"), "a|b.txt");
        assert_eq!(c("C:\\Windows\\x.dll"), "C_|Windows|x.dll");
        assert_eq!(c("..."), "file");
        assert_eq!(c("con.txt"), "_con.txt");
        assert_eq!(c("com1"), "_com1");
        assert_eq!(c("a.txt:Zone.Identifier"), "a.txt_Zone.Identifier");
        assert_eq!(c("a. ./ b?.png "), "a|b_.png");
        let long = clean(&("č".repeat(300) + ".jpeg"));
        assert!(long[0].ends_with(".jpeg") && long[0].encode_utf16().count() <= 180);
    }
    #[test]
    fn nothing_is_replaced() {
        let d = std::env::temp_dir().join(format!("ultra-drop-names-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        for (i, want) in ["a.b.txt", "a.b (2).txt", "a.b (3).txt"].iter().enumerate() {
            fs::write(d.join("part"), i.to_string()).unwrap();
            assert_eq!(settle(&d.join("part"), &d, "a.b.txt").unwrap(), d.join(want));
            assert_eq!(fs::read_to_string(d.join(want)).unwrap(), i.to_string());
        }
        assert_eq!(folder(&d, "x.y").unwrap(), d.join("x.y"));
        assert_eq!(folder(&d, "x.y").unwrap(), d.join("x.y (2)"));
        fs::remove_dir_all(d).unwrap();
    }
}
