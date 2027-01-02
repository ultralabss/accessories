//! What needs no Windows: the user's own data, matching programs with their uninstallers, recent files.
use serde::{Deserialize, Serialize};
use std::{cmp::Reverse, collections::HashMap, fs, io, path::Path};

/// Folders that Windows knows under a fixed id, and the page of programs.
pub const KNOWN: [&str; 7] = ["apps", "desktop", "downloads", "documents", "pictures", "music", "videos"];

/// `files.json`. What the page does not know stays as it is.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Prefs {
    /// An id from `KNOWN` or the path of a folder.
    pub pins: Vec<String>,
    /// Closed parts of the sidebar.
    pub closed: Vec<String>,
    pub side: u32,
    pub hidden: bool,
    /// `icons` or `list`, and how it is sorted, for each folder where that was changed.
    pub views: HashMap<String, View>,
    /// Size of the window, and of the icons.
    pub size: [u32; 2],
    pub icon: u32,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct View {
    pub mode: String,
    pub by: String,
    pub down: bool,
    /// How icons lie: `snap`, `none` or `sort`; empty where that was never chosen.
    #[serde(default)]
    pub lay: String,
}
impl Default for Prefs {
    fn default() -> Self {
        Prefs { pins: KNOWN.map(String::from).into(), closed: vec![], side: 216, hidden: false, views: HashMap::new(), size: [1080, 680], icon: 72 }
    }
}
impl Prefs {
    pub fn load(p: &Path) -> Prefs {
        fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self, p: &Path) -> io::Result<()> {
        write(p, &serde_json::to_vec_pretty(self)?)
    }
}

/// A note of the Recycle Bin: size, when it was deleted (milliseconds since 1970) and the path before. The first number is the
/// version: before Windows 10 the path had a fixed length, since then its length comes first.
pub fn bin_note(b: &[u8]) -> Option<(u64, i64, String)> {
    let num = |at: usize| Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?));
    let from = match num(0)? {
        1 => 24,
        2 => 28,
        _ => return None,
    };
    let path: Vec<u16> = b.get(from..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    Some((num(8)?.min(i64::MAX as u64 / 1024), (num(16)? / 10_000) as i64 - 11_644_473_600_000, String::from_utf16_lossy(&path)))
}

/// `places.json`: where icons lie, by folder and name. Column and row, so another size of icons keeps the picture.
pub type Spots = HashMap<String, [f64; 2]>;
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(transparent)]
pub struct Places(HashMap<String, Spots>);
fn key(folder: &str) -> String {
    folder.to_lowercase().trim_end_matches('\\').into()
}
impl Places {
    pub fn load(p: &Path) -> Places {
        fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self, p: &Path) -> io::Result<()> {
        write(p, &serde_json::to_vec(self)?)
    }
    pub fn of(&self, folder: &str) -> Spots {
        self.0.get(&key(folder)).cloned().unwrap_or_default()
    }
    pub fn set(&mut self, folder: &str, s: Spots) {
        if s.is_empty() { self.0.remove(&key(folder)) } else { self.0.insert(key(folder), s) };
    }
    /// A folder has a new name: what lies in it stays as it was, also deeper down. Says whether there was anything.
    pub fn renamed(&mut self, from: &str, to: &str) -> bool {
        let (from, to) = (key(from), key(to));
        let l: Vec<_> = self.0.keys().filter(|k| k.strip_prefix(&from).is_some_and(|r| r.is_empty() || r.starts_with('\\'))).cloned().collect();
        for k in &l {
            let s = self.0.remove(k).unwrap_or_default();
            self.0.insert(format!("{to}{}", &k[from.len()..]), s);
        }
        !l.is_empty()
    }
}
/// Replaces the file in one step, so another window never reads half of it.
fn write(p: &Path, b: &[u8]) -> io::Result<()> {
    if let Some(d) = p.parent() {
        fs::create_dir_all(d)?;
    }
    let new = p.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&new, b)?;
    fs::rename(new, p)
}

/// A picture (BMP of ours, four bytes a pixel, rows from the top) without its empty edges.
pub fn trim(b: Vec<u8>) -> Vec<u8> {
    const HEAD: usize = 138;
    let n = |i: usize| i32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    if b.len() < HEAD {
        return b;
    }
    let (w, h) = (n(18).max(0) as usize, (-n(22)).max(0) as usize);
    if w * h == 0 || b.len() != HEAD + w * h * 4 {
        return b;
    }
    let seen = |x: usize, y: usize| b[HEAD + (y * w + x) * 4 + 3] > 12;
    let (Some(top), Some(end)) = ((0..h).find(|y| (0..w).any(|x| seen(x, *y))), (0..h).rfind(|y| (0..w).any(|x| seen(x, *y)))) else { return b };
    let left = (0..w).find(|x| (top..=end).any(|y| seen(*x, y))).unwrap_or(0);
    let right = (0..w).rfind(|x| (top..=end).any(|y| seen(*x, y))).unwrap_or(w - 1);
    let (nw, nh) = (right - left + 1, end - top + 1);
    if (nw, nh) == (w, h) {
        return b;
    }
    let mut out = b[..HEAD].to_vec();
    for y in top..=end {
        out.extend(&b[HEAD + (y * w + left) * 4..HEAD + (y * w + right + 1) * 4]);
    }
    let size = (nw * nh * 4) as u32;
    out[2..6].copy_from_slice(&(HEAD as u32 + size).to_le_bytes());
    out[18..22].copy_from_slice(&(nw as i32).to_le_bytes());
    out[22..26].copy_from_slice(&(-(nh as i32)).to_le_bytes());
    out[34..38].copy_from_slice(&size.to_le_bytes());
    out
}

pub fn parse_cfg(text: &str) -> HashMap<String, String> {
    text.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().into(), v.trim().into())).collect()
}

/// A program listed under "installed apps" in the registry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    /// Where it is in the registry.
    pub key: String,
    pub name: String,
    pub version: String,
    pub publisher: String,
    pub dir: String,
    pub icon: String,
    pub command: String,
    pub quiet: String,
    pub bytes: u64,
    pub date: String,
}

/// Program and arguments of a command line. Some uninstallers are written down without quotes.
pub fn split_command(s: &str, exists: impl Fn(&str) -> bool) -> (String, String) {
    let s = s.trim();
    if let Some(r) = s.strip_prefix('"') {
        let (exe, args) = r.split_once('"').unwrap_or((r, ""));
        return (exe.into(), args.trim().into());
    }
    let ends = || s.char_indices().filter(|(_, c)| c.is_whitespace()).map(|(i, _)| i).chain([s.len()]);
    let at = ends().find(|i| exists(&s[..*i])).or_else(|| ends().find(|i| s[..*i].to_lowercase().ends_with(".exe"))).or_else(|| ends().next()).unwrap_or(0);
    (s[..at].into(), s[at..].trim().into())
}

/// The command that removes a program after our question, without asking a second time where it can.
pub fn uninstall_command(e: &Entry, exists: impl Fn(&str) -> bool) -> Option<(String, String)> {
    let id = e.key.rsplit('\\').next().unwrap_or("");
    let line = if e.quiet.is_empty() { &e.command } else { &e.quiet };
    let guid = id.len() == 38 && id.starts_with('{') && id.ends_with('}') && id[1..37].chars().all(|c| c == '-' || c.is_ascii_hexdigit());
    if guid && line.to_lowercase().contains("msiexec") {
        return Some(("msiexec.exe".into(), format!("/x {id} /passive /norestart")));
    }
    let (exe, args) = split_command(line, exists);
    (!exe.is_empty()).then_some((exe, args))
}

fn plain(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}
/// The name without a version, a number of bits and what stands in brackets.
fn short(s: &str) -> String {
    let s = s.split(['(', '[']).next().unwrap_or(s).to_lowercase();
    s.split_whitespace().filter(|w| !matches!(*w, "x64" | "x86" | "64-bit" | "32-bit" | "version") && !w.trim_start_matches('v').starts_with(|c: char| c.is_ascii_digit() && w.contains('.'))).map(plain).collect()
}
/// The folder `path` lies in, also when written with a slash at the end.
fn inside(path: &str, dir: &str) -> bool {
    let (path, dir) = (path.to_lowercase(), dir.trim().trim_matches('"').trim_end_matches('\\').to_lowercase());
    // Never a whole drive or the folder of all programs.
    dir.matches('\\').count() >= 2 && !dir.ends_with("\\common files") && !dir.starts_with("c:\\windows") && path.strip_prefix(&dir).is_some_and(|r| r.starts_with('\\'))
}

/// The entry that belongs to the program in Start's list called `name` with the file `exe`.
/// Only a sure match counts: it decides what is removed.
pub fn entry_of(name: &str, exe: &str, all: &[Entry]) -> Option<usize> {
    let named = |f: fn(&str) -> String| {
        let n = f(name);
        let mut l = all.iter().enumerate().filter(|(_, e)| !n.is_empty() && f(&e.name) == n);
        let first = l.next()?;
        l.next().is_none().then_some(first.0)
    };
    if let Some(i) = named(plain).or_else(|| named(short)) {
        return Some(i);
    }
    if exe.is_empty() {
        return None;
    }
    let one = |f: &dyn Fn(&Entry) -> bool| {
        let mut l = all.iter().enumerate().filter(|(_, e)| f(e));
        let first = l.next()?;
        l.next().is_none().then_some(first.0)
    };
    let icon = |e: &Entry| e.icon.split(',').next().unwrap_or("").trim_matches('"').eq_ignore_ascii_case(exe);
    one(&icon).or_else(|| one(&|e| inside(exe, &e.dir)))
}

/// What is remembered of a program before it is removed, to find what it leaves behind.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Trace {
    pub name: String,
    pub publisher: String,
    pub dir: String,
    pub exe: String,
}
/// Words that many programs or Windows itself use for their folders.
const COMMON: [&str; 46] = [
    "app", "apps", "application", "bin", "cache", "client", "common", "commonfiles", "config", "data", "desktop", "driver", "drivers", "game", "games", "google", "helper", "host", "install", "installer", "intel", "java", "launcher", "local", "main", "microsoft", "nvidia", "amd", "packages", "programs", "program", "python", "roaming", "runtime", "server", "service", "setup",
    "start", "system", "temp", "tools", "uninstall", "unins000", "update", "updater", "windows",
];
/// Names a folder of the program may have.
pub fn trace_names(t: &Trace) -> Vec<String> {
    let stem = t.exe.rsplit('\\').next().unwrap_or("").rsplit_once('.').map_or("", |p| p.0);
    let mut l = vec![short(&t.name), plain(&t.name), plain(stem)];
    l.retain(|n| n.chars().count() >= 3 && !COMMON.contains(&n.as_str()));
    l.sort();
    l.dedup();
    l
}
/// Whether a folder called `folder` belongs to the program alone. `others` are the names of all that is still installed.
pub fn is_trace(folder: &str, names: &[String], others: &[String]) -> bool {
    let f = plain(folder);
    let core = f.strip_suffix("updater").unwrap_or(&f);
    (names.contains(&f) || names.iter().any(|n| n == core)) && !others.iter().any(|o| *o == f || o == core)
}
/// The publisher's folder may hold those of its programs.
pub fn is_publisher(folder: &str, publisher: &str) -> bool {
    let end = ["inc", "llc", "ltd", "gmbh", "sro", "bv", "ab", "corp", "corporation", "software", "limited", "technologies"];
    let p = publisher.to_lowercase().replace('.', "");
    let words: Vec<_> = p.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !end.contains(w)).collect();
    let (f, p) = (plain(folder), words.concat());
    p.len() >= 2 && (f == p || f == plain(publisher))
}

/// A program winget has a newer version of.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Update {
    pub name: String,
    pub id: String,
    pub version: String,
    pub new: String,
}
pub fn good_id(id: &str) -> bool {
    id.contains('.') && !id.starts_with('-') && id.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
}
/// Reads the tables `winget upgrade` prints. Their heads are in the language of Windows, so only the order of the columns
/// counts: name, id, version, available. A second table lists what winget updates only when named; it is left out.
pub fn updates(s: &str) -> Vec<Update> {
    let l: Vec<&str> = s.lines().map(|l| l.rsplit('\r').next().unwrap_or("")).collect();
    let Some(line) = l.iter().position(|l| l.len() > 9 && l.chars().all(|c| c == '-')) else { return vec![] };
    let Some(head) = line.checked_sub(1).map(|h| l[h].chars().collect::<Vec<_>>()) else { return vec![] };
    let at: Vec<usize> = (0..head.len()).filter(|i| head[*i] != ' ' && (*i == 0 || head[i - 1] == ' ')).collect();
    if at.len() < 4 {
        return vec![];
    }
    l[line + 1..]
        .iter()
        // Below the table is a line with the number of updates.
        .take_while(|r| r.chars().count() > at[3])
        .filter_map(|r| {
            let mut cols = [const { String::new() }; 5];
            let mut x = 0;
            for c in r.chars() {
                let k = at.iter().rposition(|a| *a <= x).unwrap_or(0).min(4);
                cols[k].push(c);
                // Wide characters take two places in the table.
                x += if matches!(c as u32, 0x1100..=0x115f | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xfe30..=0xfe6f | 0xff00..=0xff60 | 0x1f300..=0x1faff) { 2 } else { 1 };
            }
            let [name, id, version, new, _] = cols.map(|c| c.trim().to_string());
            let cut = id.strip_suffix('…').is_some_and(|i| i.len() > 5);
            ((good_id(&id) || cut) && !name.is_empty() && new.starts_with(|c: char| c.is_ascii_alphanumeric())).then_some(Update { name, id, version, new })
        })
        .collect()
}
/// Ids in the file of `winget export`.
pub fn exported(s: &str) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(s.trim_start_matches('\u{feff}')).unwrap_or_default();
    v["Sources"].as_array().into_iter().flatten().flat_map(|s| s["Packages"].as_array().into_iter().flatten()).filter_map(|p| p["PackageIdentifier"].as_str().map(String::from)).collect()
}
/// Completes an id that was cut. False when it stays unknown.
pub fn whole_id(id: &mut String, all: &[String]) -> bool {
    let Some(head) = id.strip_suffix('…') else { return true };
    let mut l = all.iter().filter(|a| a.starts_with(head) && good_id(a));
    match (l.next(), l.next()) {
        (Some(a), None) => {
            *id = a.clone();
            true
        }
        _ => false,
    }
}

/// A file that something happened to lately.
#[derive(Clone, Debug, PartialEq)]
pub struct Recent {
    pub path: String,
    /// `downloaded`, `edited` or `opened`
    pub why: &'static str,
    /// Milliseconds since 1970.
    pub when: i64,
}
/// Each file once with the last thing that happened to it, newest first.
pub fn recents(all: Vec<Recent>, n: usize) -> Vec<Recent> {
    let mut by: HashMap<String, Recent> = HashMap::new();
    for r in all {
        let k = r.path.to_lowercase();
        // Saving a download counts as downloading, though it changes the file a moment later.
        if by.get(&k).is_none_or(|o| if (o.when - r.when).abs() < 120_000 { r.why == "downloaded" } else { r.when > o.when }) {
            by.insert(k, r);
        }
    }
    let mut l: Vec<_> = by.into_values().collect();
    l.sort_by(|a, b| Reverse(a.when).cmp(&Reverse(b.when)).then_with(|| a.path.cmp(&b.path)));
    l.truncate(n);
    l
}
/// Files that programs make for themselves.
pub fn worth_showing(name: &str) -> bool {
    let n = name.to_lowercase();
    !(n.starts_with(['.', '~']) || n == "desktop.ini" || n == "thumbs.db" || [".tmp", ".crdownload", ".part", ".partial", ".lnk", ".url", ".log", ".lock", ".db", ".db-wal", ".db-shm", ".ini"].iter().any(|e| n.ends_with(e)))
}

/// Lower case without the accents of European letters.
pub fn fold(s: &str) -> String {
    const FROM: &str = "áäâàãåăąčçćďđéěëêèęíïîìľĺłňñńóôöòõőøŕřšśşșťţțúůüûùűýÿžźż";
    const TO: &str = "aaaaaaaacccddeeeeeeiiiilllnnnooooooorrsssstttuuuuuuyyzzz";
    // Files from a Mac keep accents as characters of their own.
    s.chars().flat_map(char::to_lowercase).filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(|c| if c.is_ascii() { c } else { FROM.chars().position(|f| f == c).and_then(|i| TO.chars().nth(i)).unwrap_or(c) }).collect()
}

/// A name that is not taken: `New folder`, `New folder 2`, `text 2.txt`.
pub fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    };
    std::iter::once(name.to_string()).chain((2..).map(|i| format!("{stem} {i}{ext}"))).find(|n| !taken(n)).unwrap()
}

/// Why Windows would not take a name.
pub fn bad_name(n: &str) -> bool {
    let stem = n.split('.').next().unwrap_or("").trim_end().to_uppercase();
    n.is_empty() || n.encode_utf16().count() > 255 || n.ends_with([' ', '.']) || n.chars().any(|c| c < ' ' || "\\/:*?\"<>|".contains(c))
        || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| ('1'..='9').contains(&c)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, dir: &str) -> Entry {
        Entry { name: name.into(), dir: dir.into(), ..Default::default() }
    }

    #[test]
    fn notes_of_the_bin() {
        let text = |p: &str| p.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>();
        // 2027-01-02 13:00 UTC
        let at = (1_798_894_800_000u64 + 11_644_473_600_000) * 10_000;
        let new = [[2u64, 77, at].map(u64::to_le_bytes).concat(), 15u32.to_le_bytes().to_vec(), text(r"C:\x\čaj.txt")].concat();
        assert_eq!(bin_note(&new), Some((77, 1_798_894_800_000, r"C:\x\čaj.txt".into())));
        let old = [[1u64, 5, at].map(u64::to_le_bytes).concat(), text(r"D:\a"), vec![0; 40]].concat();
        assert_eq!(bin_note(&old).unwrap().2, r"D:\a");
        assert!(bin_note(&[2, 0, 0]).is_none() && bin_note(&[9; 60]).is_none());
    }
    #[test]
    fn commands_are_split() {
        let no = |_: &str| false;
        assert_eq!(split_command(r#""C:\A b\un.exe" /S x"#, no), (r"C:\A b\un.exe".into(), "/S x".into()));
        assert_eq!(split_command(r"C:\Program Files\A\un.exe /S", no), (r"C:\Program Files\A\un.exe".into(), "/S".into()));
        assert_eq!(split_command(r"C:\Run.exe files\un.exe /S", |p| p == r"C:\Run.exe files\un.exe"), (r"C:\Run.exe files\un.exe".into(), "/S".into()));
        assert_eq!(split_command("MsiExec.exe /X{1}", no), ("MsiExec.exe".into(), "/X{1}".into()));
        assert_eq!(split_command("", no), (String::new(), String::new()));
    }

    #[test]
    fn installers_of_windows_do_not_ask_again() {
        let id = "{90160000-007E-0000-1000-0000000FF1CE}";
        let mut e = Entry { key: format!("HKLM\\x\\{id}"), command: format!("MsiExec.exe /I{id}"), ..Default::default() };
        assert_eq!(uninstall_command(&e, |_| false), Some(("msiexec.exe".into(), format!("/x {id} /passive /norestart"))));
        e.command = r#""C:\x\un.exe""#.into();
        assert_eq!(uninstall_command(&e, |_| false).unwrap().0, r"C:\x\un.exe");
        e.quiet = r#""C:\x\un.exe" /S"#.into();
        assert_eq!(uninstall_command(&e, |_| false).unwrap().1, "/S");
        assert_eq!(uninstall_command(&Entry::default(), |_| false), None);
    }

    #[test]
    fn programs_find_their_uninstaller() {
        let l = [entry("7-Zip 24.08 (x64)", ""), entry("Discord", r"C:\Users\a\AppData\Local\Discord"), entry("Steam", r"C:\Program Files (x86)\Steam"), entry("Game", r"C:\Games\Game\"), entry("Bad", r"C:\Program Files"), entry("Twin", ""), entry("Twin", "")];
        assert_eq!(entry_of("7-Zip File Manager", r"C:\Program Files\7-Zip\7zFM.exe", &l), None);
        assert_eq!(entry_of("7-Zip", "", &l), Some(0));
        assert_eq!(entry_of("discord", "", &l), Some(1));
        assert_eq!(entry_of("Play it", r"c:\games\game\bin\x.exe", &l), Some(3));
        assert_eq!(entry_of("Other", r"C:\Program Files\Other\x.exe", &l), None);
        assert_eq!(entry_of("Twin", "", &l), None);
        assert_eq!(entry_of("", "", &l), None);
    }

    #[test]
    fn only_folders_of_the_program_are_left_over() {
        let t = |name: &str, publisher: &str, exe: &str| Trace { name: name.into(), publisher: publisher.into(), exe: exe.into(), dir: String::new() };
        let n = trace_names(&t("Razer Synapse 4.0 (x64)", "Razer Inc.", r"C:\x\RazerAppEngine.exe"));
        assert!(is_trace("Razer Synapse", &n, &[]) && is_trace("razerappengine", &n, &[]) && is_trace("razer-synapse-updater", &n, &[]));
        assert!(!is_trace("Razer", &n, &[]) && !is_trace("Microsoft", &n, &[]) && !is_trace("Synapse", &n, &[]));
        // Another program that is still there uses the same folder.
        assert!(!is_trace("Razer Synapse", &n, &["razersynapse".into()]));
        // Names that say nothing match nothing.
        assert!(trace_names(&t("Launcher", "", r"C:\a\update.exe")).is_empty());
        assert!(trace_names(&t("Go", "", "")).is_empty());
        assert!(is_publisher("Razer", "Razer Inc.") && is_publisher("Telegram FZ-LLC", "Telegram FZ-LLC") && !is_publisher("Other", "Razer Inc.") && !is_publisher("", ""));
    }

    #[test]
    fn the_table_of_updates() {
        let t = "\r   - \r   \\ \rNázov              Id                 Verzia  Dostupné  Zdroj\n--------------------------------------------------------------\nSpotify            Spotify.Spotify    1.2.3   1.2.4     winget\n音楽 Player        Foo.Player         2       3         winget\nCut                Very.Long.Identif… 1.0     1.1       winget\n<bad>              a & del.x          1       2         winget\n3 upgrades available.\n\nThe following packages have an upgrade available, but require explicit targeting:\nName    Id       Version Available\n----------------------------------\nDiscord Discord.Discord 1 2\n";
        let mut u = updates(t);
        assert_eq!(u.iter().map(|u| [&u.name[..], &u.id, &u.version, &u.new]).collect::<Vec<_>>(), [["Spotify", "Spotify.Spotify", "1.2.3", "1.2.4"], ["音楽 Player", "Foo.Player", "2", "3"], ["Cut", "Very.Long.Identif…", "1.0", "1.1"]]);
        let ids = exported(r#"{"Sources":[{"Packages":[{"PackageIdentifier":"Very.Long.Identifier"},{"PackageIdentifier":"A.B"}]}]}"#);
        assert!(whole_id(&mut u[2].id, &ids) && u[2].id == "Very.Long.Identifier");
        assert!(!whole_id(&mut "Nope.Nothing…".into(), &ids));
        assert!(updates("No installed package found.").is_empty() && updates("----------").is_empty() && !good_id("--id.x"));
    }

    #[test]
    fn recent_files_come_once() {
        let r = |path: &str, why, when| Recent { path: path.into(), why, when };
        let l = recents(vec![r("C:\\a", "downloaded", 1_000_000), r("c:\\A", "edited", 1_000_500), r("b", "edited", 5_000_000), r("b", "opened", 9_000_000), r("c", "edited", 1)], 2);
        assert_eq!(l, [r("b", "opened", 9_000_000), r("C:\\a", "downloaded", 1_000_000)]);
        assert!(worth_showing("Zmluva.pdf") && !worth_showing("~$x.docx") && !worth_showing("a.crdownload"));
    }

    #[test]
    fn accents_do_not_matter() {
        assert_eq!(fold("Žltučký KÔŇ"), "zltucky kon");
        assert_eq!(fold("ŤŽďÝáäóřșżł"), "tzdyaaorszl");
        assert_eq!(fold("c\u{30c}aj"), "caj");
    }

    #[test]
    fn names() {
        assert_eq!(free_name("a.txt", |n| n == "a.txt" || n == "a 2.txt"), "a 3.txt");
        assert_eq!(free_name("New", |_| false), "New");
        for n in ["", "a?", "a.", "con", "NUL.txt", "com1"] {
            assert!(bad_name(n), "{n}");
        }
        assert!(!bad_name("Console.txt") && !bad_name("čaj.č") && !bad_name("coma"));
    }

    #[test]
    fn places_follow_a_renamed_folder() {
        let mut p = Places::default();
        let s = Spots::from([("a.txt".into(), [1.5, 2.0])]);
        p.set(r"C:\Foto\", s.clone());
        p.set(r"C:\Foto\Leto", s.clone());
        p.set(r"C:\Fotografie", s.clone());
        assert!(p.renamed(r"C:\foto", r"C:\Obrázky"));
        assert_eq!((p.of(r"c:\obrázky"), p.of(r"C:\Obrázky\Leto"), p.of(r"C:\Fotografie")), (s.clone(), s.clone(), s));
        assert!(p.of(r"C:\Foto").is_empty() && !p.renamed(r"C:\x", r"C:\y"));
        p.set(r"C:\Fotografie", Spots::new());
        assert_eq!(p.0.len(), 2);
        assert!(serde_json::from_str::<View>(r#"{"mode":"icons","by":"name","down":false}"#).is_ok());
    }

    #[test]
    fn empty_edges_are_cut() {
        let (w, h) = (5usize, 4usize);
        let mut b = vec![0u8; 138 + w * h * 4];
        b[18..22].copy_from_slice(&(w as i32).to_le_bytes());
        b[22..26].copy_from_slice(&(-(h as i32)).to_le_bytes());
        assert_eq!(trim(b.clone()), b);
        for (x, y) in [(1, 1), (3, 2)] {
            b[138 + (y * w + x) * 4 + 3] = 255;
        }
        let t = trim(b);
        assert_eq!((t.len(), t[18], t[22] as i8, t[138 + 3], t[t.len() - 1]), (138 + 3 * 2 * 4, 3, -2, 255, 255));
        assert_eq!(trim(t.clone()), t);
    }

    #[test]
    fn preferences_survive() {
        let d = std::env::temp_dir().join(format!("ultra-files-{}", std::process::id()));
        let p = d.join("files.json");
        assert_eq!(Prefs::load(&p), Prefs::default());
        let mut x = Prefs::default();
        x.pins.push(r"C:\Práca".into());
        x.save(&p).unwrap();
        assert_eq!(Prefs::load(&p), x);
        fs::write(&p, r#"{"pins":["apps"]}"#).unwrap();
        assert_eq!(Prefs::load(&p).side, 216);
        fs::remove_dir_all(d).unwrap();
    }
}
