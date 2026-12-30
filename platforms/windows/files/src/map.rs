//! What takes the space of a drive: folders with their sizes, read once and kept while a window shows them.
use crate::places::millis;
use serde::Serialize;
use std::{
    collections::HashMap,
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst},
        Arc, Mutex,
    },
    time::{Duration, Instant, SystemTime},
};
use windows::{
    core::HSTRING,
    Win32::{Storage::FileSystem::*, System::Threading::*},
};

/// Files of a folder kept by name; the rest is only counted.
const FILES: usize = 40;

#[derive(Default)]
struct Dir {
    name: String,
    up: usize,
    /// With all that is below.
    size: u64,
    count: u64,
    dirs: Vec<usize>,
    files: Vec<(String, u64)>,
}
struct Map {
    root: String,
    dirs: Mutex<Vec<Dir>>,
    done: AtomicBool,
    stop: AtomicBool,
    /// Folders Windows did not let us into.
    shut: AtomicU64,
    /// When somebody last looked, in milliseconds: nobody waits for a map whose window is gone.
    seen: Mutex<Instant>,
    at: i64,
}
static MAPS: Mutex<Vec<Arc<Map>>> = Mutex::new(vec![]);

#[derive(Serialize)]
pub struct Tile {
    n: String,
    p: String,
    d: bool,
    s: u64,
    /// Files in it
    c: u64,
    /// The largest things in a folder: name, size, is a folder.
    k: Vec<(String, u64, bool)>,
}
#[derive(Serialize)]
pub struct Level {
    size: u64,
    count: u64,
    tiles: Vec<Tile>,
    /// What is too small to be shown: how many, how much.
    rest: (u64, u64),
    done: bool,
    /// Ended before it was ready.
    stopped: bool,
    shut: u64,
    /// When it was read.
    at: i64,
}

fn norm(p: &str) -> String {
    if p.len() == 2 { format!("{p}\\") } else if p.len() > 3 { p.trim_end_matches('\\').into() } else { p.into() }
}
/// The path below `root`, or nothing when it lies elsewhere.
fn below<'a>(p: &'a str, root: &str) -> Option<&'a str> {
    let r = root.trim_end_matches('\\');
    let head = p.get(..r.len())?;
    let rest = &p[r.len()..];
    (head.to_lowercase() == r.to_lowercase() && (rest.is_empty() || rest.starts_with('\\'))).then(|| rest.trim_matches('\\'))
}

/// What a file really takes. Files that are only in the cloud take nothing.
fn weight(path: &Path, m: &fs::Metadata) -> u64 {
    let a = m.file_attributes();
    if a & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0 | FILE_ATTRIBUTE_OFFLINE.0) != 0 {
        return 0;
    }
    if a & (FILE_ATTRIBUTE_SPARSE_FILE.0 | FILE_ATTRIBUTE_COMPRESSED.0) != 0 {
        let mut high = 0;
        let low = unsafe { GetCompressedFileSizeW(&HSTRING::from(path), Some(&mut high)) };
        if low != u32::MAX {
            return (high as u64) << 32 | low as u64;
        }
    }
    m.len()
}

impl Map {
    /// One folder: its files are added to all above it, so the map is right at any moment.
    fn read(&self, at: usize, path: &Path) -> Vec<(usize, PathBuf)> {
        let Ok(l) = fs::read_dir(path) else {
            self.shut.fetch_add(1, SeqCst);
            return vec![];
        };
        let (mut files, mut dirs, mut size, mut count) = (vec![], vec![], 0, 0);
        for e in l.flatten() {
            let Ok(m) = e.metadata() else { continue };
            // Links lead to what is counted elsewhere.
            if m.file_type().is_symlink() {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if m.is_dir() {
                dirs.push((name, e.path()));
            } else {
                let s = weight(&e.path(), &m);
                size += s;
                count += 1;
                files.push((name, s));
            }
        }
        files.sort_by_key(|f| std::cmp::Reverse(f.1));
        files.truncate(FILES);
        files.shrink_to_fit();
        let mut all = self.dirs.lock().unwrap();
        let next = dirs
            .into_iter()
            .map(|(name, p)| {
                all.push(Dir { name, up: at, ..Default::default() });
                let i = all.len() - 1;
                all[at].dirs.push(i);
                (i, p)
            })
            .collect();
        all[at].files = files;
        change(&mut all, at, |d| {
            d.size += size;
            d.count += count;
        });
        next
    }
    fn find(all: &[Dir], rest: &str) -> Option<usize> {
        rest.split('\\').filter(|s| !s.is_empty()).try_fold(0, |at, s| {
            let s = s.to_lowercase();
            all[at].dirs.iter().copied().find(|d| all[*d].name.to_lowercase() == s)
        })
    }
}
fn change(all: &mut [Dir], mut at: usize, f: impl Fn(&mut Dir)) {
    loop {
        f(&mut all[at]);
        if at == 0 {
            break;
        }
        at = all[at].up;
    }
}

fn holding(path: &str) -> Option<Arc<Map>> {
    MAPS.lock().unwrap().iter().filter(|m| below(path, &m.root).is_some()).max_by_key(|m| m.root.len()).cloned()
}
/// Reads `path` unless a map already holds it. `again` reads anew, `gentle` is for disks that turn.
pub fn start(path: &str, again: bool, gentle: bool) {
    let path = norm(path);
    if let Some(m) = holding(&path) {
        *m.seen.lock().unwrap() = Instant::now();
        if !again && !m.stop.load(SeqCst) {
            return;
        }
    }
    let root = Dir { name: path.clone(), ..Default::default() };
    let map = Arc::new(Map { root: path.clone(), dirs: Mutex::new(vec![root]), done: false.into(), stop: false.into(), shut: 0.into(), seen: Mutex::new(Instant::now()), at: millis(Ok(SystemTime::now())) });
    {
        let mut l = MAPS.lock().unwrap();
        // What it covers is out of date, and what covers it too.
        l.retain(|m| {
            let keep = below(&m.root, &path).is_none() && below(&path, &m.root).is_none();
            if !keep {
                m.stop.store(true, SeqCst);
            }
            keep
        });
        while l.len() > 2 {
            l.remove(0).stop.store(true, SeqCst);
        }
        l.push(map.clone());
    }
    let todo = Arc::new(Mutex::new(vec![(0usize, PathBuf::from(&path))]));
    let busy = Arc::new(AtomicUsize::new(0));
    let n = if gentle { 2 } else { std::thread::available_parallelism().map_or(4, |n| n.get() / 2).clamp(2, 8) };
    for _ in 0..n {
        let (map, todo, busy) = (map.clone(), todo.clone(), busy.clone());
        std::thread::spawn(move || {
            let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
            loop {
                if map.stop.load(SeqCst) {
                    return;
                }
                let one = {
                    let mut t = todo.lock().unwrap();
                    let one = t.pop();
                    if one.is_some() {
                        busy.fetch_add(1, SeqCst);
                    }
                    one
                };
                match one {
                    Some((at, p)) => {
                        let next = map.read(at, &p);
                        todo.lock().unwrap().extend(next);
                        busy.fetch_sub(1, SeqCst);
                        if at % 64 == 0 && map.seen.lock().unwrap().elapsed() > Duration::from_secs(90) {
                            map.stop.store(true, SeqCst);
                        }
                    }
                    None if busy.load(SeqCst) == 0 && todo.lock().unwrap().is_empty() => {
                        map.done.store(true, SeqCst);
                        return;
                    }
                    None => std::thread::sleep(Duration::from_millis(2)),
                }
            }
        });
    }
}

/// One folder of the map as it is known now. Nothing when it is not there (yet).
pub fn level(path: &str) -> Option<Level> {
    let path = norm(path);
    let m = holding(&path)?;
    *m.seen.lock().unwrap() = Instant::now();
    let (done, stopped) = (m.done.load(SeqCst), m.stop.load(SeqCst));
    let all = m.dirs.lock().unwrap();
    let at = Map::find(&all, below(&path, &m.root)?)?;
    let d = &all[at];
    let join = |n: &str| format!("{}\\{n}", path.trim_end_matches('\\'));
    let mut tiles: Vec<Tile> = d
        .dirs
        .iter()
        .map(|i| {
            let x = &all[*i];
            Tile { n: x.name.clone(), p: join(&x.name), d: true, s: x.size, c: x.count, k: vec![] }
        })
        .chain(d.files.iter().map(|(n, s)| Tile { n: n.clone(), p: join(n), d: false, s: *s, c: 1, k: vec![] }))
        .collect();
    tiles.sort_by_key(|t| std::cmp::Reverse(t.s));
    // Under half a percent nobody could see or hit it.
    let shown = tiles.iter().take(48).take_while(|t| t.s > 0 && t.s * 250 > d.size).count();
    tiles.truncate(shown);
    let by: HashMap<&str, usize> = d.dirs.iter().map(|i| (all[*i].name.as_str(), *i)).collect();
    for t in tiles.iter_mut().filter(|t| t.d) {
        let x = &all[by[t.n.as_str()]];
        let mut k: Vec<_> = x.dirs.iter().map(|i| (all[*i].name.clone(), all[*i].size, true)).chain(x.files.iter().map(|f| (f.0.clone(), f.1, false))).collect();
        k.sort_by_key(|k| std::cmp::Reverse(k.1));
        k.truncate(10);
        k.retain(|k| k.1 * 40 > x.size);
        t.k = k;
    }
    let rest = (d.count - tiles.iter().map(|t| t.c).sum::<u64>().min(d.count), d.size - tiles.iter().map(|t| t.s).sum::<u64>().min(d.size));
    Some(Level { size: d.size, count: d.count, tiles, rest, done, stopped, shut: m.shut.load(SeqCst), at: m.at })
}

/// Takes things off the map that are no longer there.
pub fn forget(paths: &[String]) {
    for p in paths.iter().filter(|p| Path::new(p).symlink_metadata().is_err()) {
        let p = norm(p);
        let Some((up, name)) = p.rsplit_once('\\') else { continue };
        for m in MAPS.lock().unwrap().iter() {
            let mut all = m.dirs.lock().unwrap();
            let Some(at) = below(&norm(up), &m.root).and_then(|r| Map::find(&all, r)) else { continue };
            let low = name.to_lowercase();
            let (mut size, mut count) = (0, 0);
            if let Some(i) = all[at].dirs.iter().position(|d| all[*d].name.to_lowercase() == low) {
                let d = all[at].dirs.remove(i);
                (size, count) = (all[d].size, all[d].count);
            } else if let Some(i) = all[at].files.iter().position(|f| f.0.to_lowercase() == low) {
                (size, count) = (all[at].files.remove(i).1, 1);
            }
            change(&mut all, at, |d| {
                d.size = d.size.saturating_sub(size);
                d.count = d.count.saturating_sub(count);
            });
        }
    }
}

/// The size of one folder, as far as it can be read in the time given.
pub fn size(path: &Path, end: Instant) -> u64 {
    let (mut todo, mut sum) = (vec![path.to_path_buf()], 0);
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.file_type().is_symlink() {
                continue;
            }
            if m.is_dir() { todo.push(e.path()) } else { sum += weight(&e.path(), &m) }
        }
        if Instant::now() > end {
            break;
        }
    }
    sum
}
