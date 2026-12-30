//! What a file is by its name, which files belong together, and names that Windows takes.
use crate::{span, Res, Why};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pack {
    None,
    Gz,
    Bz,
    Xz,
    Zst,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Zip,
    Seven,
    Rar,
    Tar(Pack),
    /// One packed file without a list.
    One(Pack),
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Whole,
    /// `.001`, cut without regard to what is inside.
    Cut(usize),
    /// `.z01`; the `.zip` is the last one.
    Z(usize),
    /// `.part1.rar`, `.r00`: every part is an archive that knows of the next one.
    Volume,
}

const ENDS: &[(&str, Kind)] = &[
    (".tar.gz", Kind::Tar(Pack::Gz)),
    (".tgz", Kind::Tar(Pack::Gz)),
    (".tar.bz2", Kind::Tar(Pack::Bz)),
    (".tbz2", Kind::Tar(Pack::Bz)),
    (".tbz", Kind::Tar(Pack::Bz)),
    (".tar.xz", Kind::Tar(Pack::Xz)),
    (".txz", Kind::Tar(Pack::Xz)),
    (".tar.zst", Kind::Tar(Pack::Zst)),
    (".tzst", Kind::Tar(Pack::Zst)),
    (".tar", Kind::Tar(Pack::None)),
    (".zip", Kind::Zip),
    (".7z", Kind::Seven),
    (".rar", Kind::Rar),
    (".gz", Kind::One(Pack::Gz)),
    (".bz2", Kind::One(Pack::Bz)),
    (".xz", Kind::One(Pack::Xz)),
    (".zst", Kind::One(Pack::Zst)),
];
/// The end of a name without regard to its case. Only ASCII is compared, so the place is right in the name itself.
fn cut<'a>(n: &'a str, end: &str) -> Option<&'a str> {
    let i = n.len().checked_sub(end.len()).filter(|i| *i > 0 && n.is_char_boundary(*i))?;
    n[i..].eq_ignore_ascii_case(end).then(|| &n[..i])
}
/// Digits at the end after `before`.
fn numbered<'a>(n: &'a str, before: &str, len: std::ops::RangeInclusive<usize>) -> Option<(&'a str, usize)> {
    let digits = n.bytes().rev().take_while(u8::is_ascii_digit).count();
    let (rest, d) = n.split_at(n.len() - digits);
    Some((cut(rest, before).filter(|_| len.contains(&digits))?, d.parse().ok()?))
}
/// Kind, the name without what makes it an archive, and which part it is.
fn read(n: &str) -> Option<(Kind, &str, Part)> {
    let whole = |n| ENDS.iter().find_map(|(e, k)| Some((*k, cut(n, e)?)));
    if let Some((k, stem)) = whole(n) {
        return Some(match numbered(stem, ".part", 1..=5) {
            Some((s, _)) if k == Kind::Rar => (k, s, Part::Volume),
            _ => (k, stem, Part::Whole),
        });
    }
    if let Some((rest, i)) = numbered(n, ".", 3..=3) {
        let (k, stem) = whole(rest)?;
        return (i > 0).then_some((k, stem, Part::Cut(i)));
    }
    if let Some((s, i)) = numbered(n, ".z", 2..=3).filter(|p| p.1 > 0) {
        return Some((Kind::Zip, s, Part::Z(i)));
    }
    numbered(n, ".r", 2..=2).map(|(s, _)| (Kind::Rar, s, Part::Volume))
}
/// Whether a file is an archive, or a part of one, by its name.
pub fn known(n: &str) -> bool {
    read(n).is_some()
}

/// All files of one archive.
#[derive(Clone, PartialEq, Debug)]
pub struct Set {
    pub kind: Kind,
    /// The name for a folder with what is inside.
    pub stem: String,
    pub files: Vec<PathBuf>,
    pub(crate) split_zip: bool,
}
fn text(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}
/// Finds the other parts beside `path`, whichever of them it is. A part that is known to be missing is an error.
pub fn set(path: &Path) -> Res<Set> {
    let n = text(path);
    let (kind, stem, part) = read(&n).ok_or(Why::Unknown)?;
    if !path.exists() {
        return Err(Why::Gone);
    }
    let dir = path.parent().unwrap_or(Path::new(""));
    let beside: Vec<String> = std::fs::read_dir(dir)?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    // `f` tells the number of a part. All from 1 to the last must be there.
    let parts = |f: &dyn Fn(&str) -> Option<usize>, name: &dyn Fn(usize) -> String| {
        let mut l: Vec<_> = beside.iter().filter_map(|b| Some((f(b)?, dir.join(b)))).collect();
        l.sort();
        l.dedup_by_key(|p| p.0);
        match l.iter().enumerate().find(|(i, p)| p.0 != i + 1) {
            Some((i, _)) => Err(Why::Missing(name(i + 1))),
            None => Ok(l.into_iter().map(|p| p.1).collect::<Vec<_>>()),
        }
    };
    let mut s = Set { kind, stem: stem.trim_end_matches([' ', '.']).into(), files: vec![path.into()], split_zip: false };
    match (kind, part) {
        (_, Part::Cut(_)) => {
            let front = &n[..n.len() - 3];
            let name = |i| format!("{front}{i:03}");
            s.files = parts(&|b| b.get(..front.len()).filter(|f| f.to_lowercase() == front.to_lowercase()).and_then(|_| b[front.len()..].parse().ok()).filter(|i| *i > 0 && b.len() == n.len()), &name)?;
            if short(kind, &s.files)? {
                return Err(Why::Missing(name(s.files.len() + 1)));
            }
        }
        (Kind::Zip, _) => {
            let low = stem.to_lowercase();
            let name = |i| format!("{stem}.z{i:02}");
            let z = |b: &str| match read(b) {
                Some((Kind::Zip, s, Part::Z(i))) if s.to_lowercase() == low => Some(i),
                _ => None,
            };
            let last = beside.iter().find(|b| matches!(read(b), Some((Kind::Zip, s, Part::Whole)) if s.to_lowercase() == low)).map(|b| dir.join(b));
            let last = last.ok_or_else(|| Why::Missing(format!("{stem}.zip")))?;
            // A ZIP of its own may lie beside parts of an older one.
            let all = span::disks(&mut span::Span::open(std::slice::from_ref(&last))?)?.unwrap_or(1) as usize;
            s.files = vec![last];
            if all > 1 {
                let mut l = parts(&z, &name)?;
                if l.len() + 1 < all {
                    return Err(Why::Missing(name(l.len() + 1)));
                }
                l.truncate(all - 1);
                l.append(&mut s.files);
                s.files = l;
                s.split_zip = true;
            }
        }
        (Kind::Rar, _) => {
            use rars::volume_name;
            s.files = volume_name::find_set(path);
            for (i, f) in s.files.iter().enumerate() {
                if let Some(v) = volume_name::parse(f).filter(|v| v.index.is_some_and(|x| x != i)) {
                    let first = |n: &str| match v.naming {
                        volume_name::VolumeNaming::Part => format!("{n}.part{:0w$}.rar", i + 1, w = v.width),
                        _ if i == 0 => format!("{n}.rar"),
                        _ => format!("{n}.r{:02}", i - 1),
                    };
                    return Err(Why::Missing(first(stem)));
                }
            }
        }
        _ => {}
    }
    Ok(s)
}
/// Whether an archive cut into pieces goes on behind the last one that is there.
fn short(kind: Kind, files: &[PathBuf]) -> Res<bool> {
    let mut s = span::Span::open(files)?;
    Ok(match kind {
        Kind::Seven => {
            let b = s.peek_at(0, 32)?;
            let n = |i: usize| b.get(i..i + 8).map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()));
            b.starts_with(b"7z\xbc\xaf\x27\x1c") && s.len() < n(12).saturating_add(n(20)).saturating_add(32)
        }
        Kind::Zip => span::disks(&mut s)?.is_none(),
        _ => false,
    })
}

/// A path from an archive as one that may be written: only below the folder, only names that Windows takes.
/// Nothing for what is not to be written at all.
pub fn clean(path: &str) -> Option<String> {
    let mut out: Vec<String> = vec![];
    for (i, p) in path.split(['/', '\\']).enumerate() {
        if p.is_empty() || p == "." || p == ".." || i == 0 && p.len() == 2 && p.ends_with(':') {
            continue;
        }
        let mut s: String = p.chars().map(|c| if c < ' ' || "<>:\"|?*".contains(c) { '_' } else { c }).collect();
        let keep = s.trim_end_matches([' ', '.']).len();
        s.replace_range(keep.., &"_".repeat(s.len() - keep));
        let stem = s.split('.').next().unwrap_or("").trim_end().to_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || ["COM", "LPT"].iter().any(|d| stem.strip_prefix(d).is_some_and(|r| matches!(r, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")));
        if device {
            s.insert(0, '_');
        }
        while s.encode_utf16().count() > 250 {
            s.pop();
        }
        out.push(s);
    }
    // What a Mac adds for itself
    if out.first().is_some_and(|f| f == "__MACOSX") || out.last().is_none_or(|l| l == ".DS_Store") {
        return None;
    }
    Some(out.join("/"))
}
/// `name`, or `name 2`, `name 3`… until it is free.
pub fn free(name: &str, folder: bool, taken: impl Fn(&str) -> bool) -> String {
    let (stem, end) = match name.rfind('.') {
        Some(i) if i > 0 && !folder => name.split_at(i),
        _ => (name, ""),
    };
    std::iter::once(name.to_string()).chain((2..).map(|i| format!("{stem} {i}{end}"))).find(|n| !taken(n)).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        let r = |n| read(n).map(|(k, s, p)| (k, s.to_string(), p));
        assert_eq!(r("Fotky.ZIP"), Some((Kind::Zip, "Fotky".into(), Part::Whole)));
        assert_eq!(r("a.tar.gz"), Some((Kind::Tar(Pack::Gz), "a".into(), Part::Whole)));
        assert_eq!(r("film.part02.rar"), Some((Kind::Rar, "film".into(), Part::Volume)));
        assert_eq!(r("film.r07"), Some((Kind::Rar, "film".into(), Part::Volume)));
        assert_eq!(r("žlto.7z.003"), Some((Kind::Seven, "žlto".into(), Part::Cut(3))));
        assert_eq!(r("a.z01"), Some((Kind::Zip, "a".into(), Part::Z(1))));
        for n in ["a.txt", "a.001", "zip", ".zip", "a.docx", "a.jar", "a.7z.000", "č", "a.z", "r01"] {
            assert_eq!(r(n), None, "{n}");
        }
    }

    #[test]
    fn nothing_leaves_the_folder() {
        let c = |p| clean(p).unwrap_or_default();
        assert_eq!(c("../../a/./b.txt"), "a/b.txt");
        assert_eq!(c("C:\\Windows\\x.dll"), "Windows/x.dll");
        assert_eq!(c("/etc/passwd"), "etc/passwd");
        assert_eq!(c("a:b/čo?.txt"), "a_b/čo_.txt");
        assert_eq!(c("nul.txt/com1/LPT¹/console"), "_nul.txt/_com1/_LPT¹/console");
        assert_eq!(c("a./b "), "a_/b_");
        assert_eq!((clean(".."), clean("__MACOSX/a"), clean("x/.DS_Store"), clean("")), (None, None, None, None));
        assert_eq!(free("a.tar", false, |n| n != "a 3.tar"), "a 3.tar");
        assert_eq!(free("v1.2", true, |n| n == "v1.2"), "v1.2 2");
    }
}
