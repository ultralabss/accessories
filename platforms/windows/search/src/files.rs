//! Names of the user's files, read from the disks and kept in memory. Contents are never read
//! and nothing is written down. Windows' own index is not used: it may be off, and it leaves
//! out other disks.
use crate::find;
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const MOST: usize = 400_000;
const ROOT: u32 = u32::MAX;

struct Entry {
    parent: u32,
    at: u32,
    len: u16,
    depth: u8,
    dir: bool,
    /// Days since 1970.
    day: u16,
}
#[derive(Default)]
pub struct Index {
    names: String,
    list: Vec<Entry>,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Found {
    pub path: PathBuf,
    pub dir: bool,
    pub score: i32,
}

fn day(t: SystemTime) -> u16 {
    (t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) / 86400).min(u16::MAX as u64) as u16
}

/// Folders full of files that no person has made.
fn boring(name: &str) -> bool {
    name.starts_with(['.', '$']) || ["AppData", "node_modules", "__pycache__", "steamapps", "WindowsApps", "WpSystem", "System Volume Information"].iter().any(|b| name.eq_ignore_ascii_case(b))
}
/// On the disk with Windows, folders at the top that belong to it.
fn system(name: &str) -> bool {
    ["Windows", "Windows.old", "Program Files", "Program Files (x86)", "ProgramData", "Users", "Recovery", "PerfLogs", "MSOCache", "Intel", "AMD", "NVIDIA"].iter().any(|b| name.eq_ignore_ascii_case(b))
}

#[cfg(windows)]
fn skip(m: &std::fs::Metadata) -> (bool, bool) {
    use std::os::windows::fs::MetadataExt;
    let a = m.file_attributes();
    // Hidden or system; and folders whose list the cloud would have to send first.
    (a & 0x6 != 0, a & (0x40000 | 0x400000) != 0)
}
#[cfg(not(windows))]
fn skip(_: &std::fs::Metadata) -> (bool, bool) {
    (false, false)
}

pub struct Root {
    pub path: PathBuf,
    /// The disk with Windows, where some folders are left out.
    pub system: bool,
}

impl Index {
    fn add(&mut self, parent: u32, name: &str, depth: u8, dir: bool, day: u16) -> Option<u32> {
        if self.list.len() >= MOST || name.len() > u16::MAX as usize {
            return None;
        }
        self.list.push(Entry { parent, at: self.names.len() as u32, len: name.len() as u16, depth, dir, day });
        self.names.push_str(name);
        Some(self.list.len() as u32 - 1)
    }

    /// Reads the folders level by level, so that what does not fit is what lies deepest.
    pub fn read(roots: &[Root], deepest: u8) -> Index {
        let mut x = Index::default();
        let mut todo = VecDeque::new();
        for r in roots {
            if let Some(i) = x.add(ROOT, &r.path.to_string_lossy(), 0, true, 0) {
                todo.push_back((i, r.path.clone(), r.system, 0u8));
            }
        }
        while let Some((parent, path, top, depth)) = todo.pop_front() {
            if x.list.len() >= MOST {
                break;
            }
            for e in std::fs::read_dir(&path).into_iter().flatten().flatten() {
                // Neither needs another question to the disk on Windows.
                let (Ok(t), Ok(m)) = (e.file_type(), e.metadata()) else { continue };
                let (hidden, away) = skip(&m);
                let name = e.file_name();
                let Some(name) = name.to_str().filter(|n| !hidden && !t.is_symlink() && !boring(n)) else { continue };
                if top && t.is_dir() && system(name) {
                    continue;
                }
                let Some(i) = x.add(parent, name, depth + 1, t.is_dir(), m.modified().map_or(0, day)) else { break };
                if t.is_dir() && !away && depth + 1 < deepest {
                    todo.push_back((i, e.path(), false, depth + 1));
                }
            }
        }
        x.names.shrink_to_fit();
        x.list.shrink_to_fit();
        x
    }

    fn name(&self, e: &Entry) -> &str {
        &self.names[e.at as usize..e.at as usize + e.len as usize]
    }
    fn path(&self, i: usize) -> PathBuf {
        let e = &self.list[i];
        if e.parent == ROOT { PathBuf::from(self.name(e)) } else { self.path(e.parent as usize).join(self.name(e)) }
    }

    /// The best `n` for a folded query.
    pub fn search(&self, q: &str, n: usize, today: u16) -> Vec<Found> {
        let mut best: Vec<(i32, usize)> = vec![];
        let mut name = String::new();
        for (i, e) in self.list.iter().enumerate().filter(|e| e.1.parent != ROOT) {
            find::fold_into(self.name(e), &mut name);
            // With and without the ending.
            let bare = name.rfind('.').filter(|d| *d > 0 && !e.dir).map(|d| &name[..d]);
            let Some(s) = find::score(q, &name).max(bare.and_then(|b| find::score(q, b).map(|s| s - 5))) else { continue };
            let s = s + match today.saturating_sub(e.day) {
                0..=7 => 45,
                8..=31 => 25,
                32..=180 => 10,
                _ => 0,
            } - 4 * e.depth as i32;
            if best.len() < n || s > best[n - 1].0 {
                best.insert(best.partition_point(|b| b.0 >= s), (s, i));
                best.truncate(n);
            }
        }
        best.into_iter().map(|(score, i)| Found { path: self.path(i), dir: self.list[i].dir, score }).collect()
    }
    pub fn len(&self) -> usize {
        self.list.len()
    }
}

pub fn today() -> u16 {
    day(SystemTime::now())
}

/// Joins the answers of more indexes and leaves out what has been deleted meanwhile.
pub fn search(all: &[std::sync::Arc<Index>], q: &str, n: usize) -> Vec<Found> {
    let mut out: Vec<Found> = all.iter().flat_map(|x| x.search(q, n * 2, today())).collect();
    out.sort_by_key(|f| -f.score);
    let mut seen = std::collections::HashSet::new();
    out.into_iter().filter(|f| seen.insert(f.path.clone()) && f.path.exists()).take(n).collect()
}

/// Where new files usually appear.
pub fn fresh(home: &Path) -> Vec<Root> {
    ["Desktop", "Downloads", "Documents", "Pictures", r"Pictures\Screenshots", "Videos"].iter().map(|d| Root { path: home.join(d), system: false }).filter(|r| r.path.is_dir()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_names_and_builds_paths() {
        let d = std::env::temp_dir().join(format!("ultra-search-{}", std::process::id()));
        for p in ["Dokumenty/Faktúry/Faktúra december.pdf", "node_modules/faktura.js", "Windows/faktura.dll", "sub/Windows/faktura.txt", "sub/other.txt", ".git/faktura"] {
            std::fs::create_dir_all(d.join(p).parent().unwrap()).unwrap();
            std::fs::write(d.join(p), "").unwrap();
        }
        let roots = [Root { path: d.clone(), system: true }];
        let x = std::sync::Arc::new(Index::read(&roots, 20));
        let names = |q: &str| search(&[x.clone(), x.clone()], q, 9).iter().map(|f| f.path.file_name().unwrap().to_string_lossy().to_string()).collect::<Vec<_>>();
        assert_eq!(names("faktura"), ["faktura.txt", "Faktúra december.pdf"]);
        assert_eq!(names("faktury"), ["Faktúry"]);
        std::fs::remove_file(d.join("sub/other.txt")).unwrap();
        assert!(names("other").is_empty());
        assert_eq!(Index::read(&roots, 1).search("faktura", 9, today()), []);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn stays_quick() {
        let mut x = Index::default();
        for i in 0..200_000 {
            x.add(ROOT - 1, &format!("IMG_{i} Dovolenka pri mori {}.jpg", i * 7), 3, false, 0);
        }
        x.list.truncate(200_000);
        let t = std::time::Instant::now();
        let mut n = String::new();
        let hits = x.list.iter().filter(|e| { find::fold_into(x.name(e), &mut n); find::score("dovolenka 77", &n).is_some() }).count();
        assert!(hits > 0 && t.elapsed().as_millis() < 1500, "{:?}", t.elapsed());
    }
}
