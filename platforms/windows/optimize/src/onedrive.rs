//! Brings the Desktop, Documents and Pictures back from OneDrive's folder to the disk.
//!
//! Everything is copied and nothing is deleted or overwritten: what OneDrive has stays there. Only when every file has
//! a copy does Windows get the new place of the folder, so whatever stops this leaves the PC as it was.
use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Mutex, PoisonError,
    },
    time::Duration,
};

#[derive(serde::Serialize, Clone, Debug, Default)]
pub struct Folder {
    /// `desktop`, `documents`, `pictures`, `music`, `videos`, `screenshots` or `camera`.
    pub id: &'static str,
    pub from: PathBuf,
    pub to: PathBuf,
    pub files: u32,
    /// Still to be copied.
    pub bytes: u64,
    /// Files that are only on the internet and have to be downloaded first, and their size.
    pub cloud: u32,
    pub cloud_bytes: u64,
    /// Files that get another name, because the disk has a different one with theirs.
    pub renamed: u32,
    /// Links to other places. They are not followed and stay in OneDrive only.
    pub links: u32,
}
#[derive(serde::Serialize, Clone, Copy, Debug, Default)]
pub struct Progress {
    pub done: u64,
    pub bytes: u64,
}
#[derive(serde::Serialize, Clone, Debug, Default)]
pub struct OneDrive {
    /// Those that lie in OneDrive's folder now.
    pub folders: Vec<Folder>,
    pub free: u64,
    pub need: u64,
    /// An organization orders the folders into OneDrive.
    pub managed: bool,
    /// While files are being copied.
    pub progress: Option<Progress>,
}

/// Copies one file and says how much of it is done; stops when that returns `false`.
pub type Copier = fn(&Path, &Path, &mut dyn FnMut(u64) -> bool) -> io::Result<()>;

struct Job {
    from: PathBuf,
    to: PathBuf,
    len: u64,
}
#[derive(Default)]
struct Plan {
    dirs: Vec<PathBuf>,
    jobs: Vec<Job>,
}

const PART: &str = ".ultra-part";

#[cfg(windows)]
fn in_cloud(m: &fs::Metadata) -> bool {
    // Offline, recall on open, recall on data access.
    std::os::windows::fs::MetadataExt::file_attributes(m) & (0x1000 | 0x4_0000 | 0x40_0000) != 0
}
#[cfg(not(windows))]
fn in_cloud(_: &fs::Metadata) -> bool {
    false
}
/// A copy keeps the size and the time of the last change. Reading the files would download them.
fn same(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    let near = |a: std::time::SystemTime, b| a.duration_since(b).unwrap_or_else(|e| e.duration()) <= Duration::from_secs(2);
    a.is_file() && b.is_file() && a.len() == b.len() && matches!((a.modified(), b.modified()), (Ok(a), Ok(b)) if near(a, b))
}
fn renamed(name: &str, n: u32, dir: bool) -> String {
    let mark = if n == 1 { " (OneDrive)".to_string() } else { format!(" (OneDrive {n})") };
    match name.rsplit_once('.').filter(|(stem, _)| !dir && !stem.is_empty()) {
        Some((stem, end)) => format!("{stem}{mark}.{end}"),
        None => format!("{name}{mark}"),
    }
}

/// Compares the two places. Only names, sizes and times are read.
fn plan(f: &mut Folder) -> io::Result<Plan> {
    (f.files, f.bytes, f.cloud, f.cloud_bytes, f.renamed, f.links) = Default::default();
    let mut p = Plan::default();
    let mut claimed = HashSet::new();
    let mut dirs = vec![(f.from.clone(), f.to.clone())];
    while let Some((from, to)) = dirs.pop() {
        let top = from == f.from;
        let mut entries = fs::read_dir(&from)?.collect::<io::Result<Vec<_>>>()?;
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            // Not the metadata of what a link leads to.
            let m = e.metadata()?;
            let name = e.file_name();
            if m.is_symlink() {
                f.links += 1;
                continue;
            }
            // Holds the look of the folder itself; the one on the disk has its own.
            if top && name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let mut n = 0;
            let (target, there) = loop {
                let target = if n == 0 { to.join(&name) } else { to.join(renamed(&name.to_string_lossy(), n, m.is_dir())) };
                n += 1;
                if claimed.contains(&target.to_string_lossy().to_lowercase()) {
                    continue;
                }
                match fs::symlink_metadata(&target) {
                    Err(e) if e.kind() == io::ErrorKind::NotFound => break (target, false),
                    Err(e) => return Err(e),
                    Ok(t) if m.is_dir() && t.is_dir() || same(&m, &t) => break (target, true),
                    Ok(_) => {}
                }
            };
            claimed.insert(target.to_string_lossy().to_lowercase());
            if m.is_dir() {
                if !there {
                    p.dirs.push(target.clone());
                }
                dirs.push((e.path(), target));
                continue;
            }
            f.files += 1;
            if !there {
                f.renamed += (n > 1) as u32;
                f.bytes += m.len();
                if in_cloud(&m) {
                    f.cloud += 1;
                    f.cloud_bytes += m.len();
                }
                p.jobs.push(Job { from: e.path(), to: target, len: m.len() });
            }
        }
    }
    Ok(p)
}
/// What would happen.
pub fn preview(folders: &mut [Folder]) -> Result<(), String> {
    folders.iter_mut().try_for_each(|f| plan(f).map(drop).map_err(|e| format!("{}: {e}", f.from.display())))
}
/// Files that are only on the internet are downloaded into OneDrive's folder first, so they need room twice.
pub fn need(folders: &[Folder]) -> u64 {
    folders.iter().map(|f| f.bytes + f.cloud_bytes).sum()
}

static MOVING: Mutex<Option<OneDrive>> = Mutex::new(None);
/// There is only one move at a time, so tests take turns.
#[cfg(test)]
pub static TURN: Mutex<()> = Mutex::new(());
static STOP: AtomicBool = AtomicBool::new(false);
fn moving() -> std::sync::MutexGuard<'static, Option<OneDrive>> {
    MOVING.lock().unwrap_or_else(PoisonError::into_inner)
}
pub fn now() -> Option<OneDrive> {
    moving().clone()
}
pub fn stop() {
    STOP.store(true, Relaxed);
}
struct Done;
impl Drop for Done {
    fn drop(&mut self) {
        *moving() = None;
    }
}

/// `switch` tells Windows the new places; it is called only once everything has been copied.
pub fn bring_back(mut o: OneDrive, copier: Copier, switch: impl FnOnce(&[Folder]) -> Result<(), String>) -> Result<(), String> {
    {
        let mut m = moving();
        if m.is_some() {
            return Err("already copying".into());
        }
        STOP.store(false, Relaxed);
        o.progress = Some(Progress { done: 0, bytes: o.folders.iter().map(|f| f.bytes).sum() });
        *m = Some(o.clone());
    }
    let _done = Done;
    // Again until nothing has changed under our hands.
    let mut complete = false;
    for _ in 0..4 {
        if !copy(&mut o.folders, copier)? {
            complete = true;
            break;
        }
    }
    if !complete {
        return Err("files".into());
    }
    if STOP.load(Relaxed) {
        return Err("stopped".into());
    }
    switch(&o.folders)?;
    // What was saved to the old place in the last moment.
    copy(&mut o.folders, copier).map(drop)
}
/// Whether there was anything to copy.
fn copy(folders: &mut [Folder], copier: Copier) -> Result<bool, String> {
    let mut any = false;
    let mut failed: Vec<String> = vec![];
    for f in folders {
        let at = |e: io::Error| format!("{}: {e}", f.from.display());
        let to = f.to.clone();
        let p = plan(&mut Folder { ..f.clone() }).map_err(at)?;
        any |= !p.jobs.is_empty() || !p.dirs.is_empty();
        fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
        for d in &p.dirs {
            fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        for j in &p.jobs {
            match one(j, copier) {
                Ok(()) => {}
                Err(_) if STOP.load(Relaxed) => return Err("stopped".into()),
                Err(e) => failed.push(format!("{}: {e}", j.from.display())),
            }
        }
    }
    if failed.is_empty() {
        return Ok(any);
    }
    let more = if failed.len() > 3 { format!(" (+{})", failed.len() - 3) } else { String::new() };
    failed.truncate(3);
    Err(failed.join("; ") + &more)
}
fn one(j: &Job, copier: Copier) -> io::Result<()> {
    if STOP.load(Relaxed) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    // Under another name until it is whole, so that a power cut leaves no half of a file behind.
    let mut part = j.to.clone().into_os_string();
    part.push(PART);
    let part = PathBuf::from(part);
    let mut last = 0;
    let mut tell = |n: u64| {
        if let Some(p) = moving().as_mut().and_then(|m| m.progress.as_mut()) {
            p.done += n.saturating_sub(last);
            // Files that were added meanwhile.
            p.bytes = p.bytes.max(p.done);
        }
        last = last.max(n);
        !STOP.load(Relaxed)
    };
    let r = copier(&j.from, &part, &mut tell).and_then(|_| {
        tell(j.len);
        if fs::symlink_metadata(&j.to).is_ok() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        fs::rename(&part, &j.to)
    });
    if r.is_err() {
        let _ = fs::remove_file(&part);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copier(from: &Path, to: &Path, tell: &mut dyn FnMut(u64) -> bool) -> io::Result<()> {
        let n = fs::copy(from, to)?;
        fs::File::options().write(true).open(to)?.set_modified(fs::metadata(from)?.modified()?)?;
        if tell(n) { Ok(()) } else { Err(io::ErrorKind::Interrupted.into()) }
    }
    fn put(p: PathBuf, s: &str) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, s).unwrap();
    }
    fn tree(p: &Path) -> Vec<String> {
        let mut out = vec![];
        let mut dirs = vec![p.to_path_buf()];
        while let Some(d) = dirs.pop() {
            for e in fs::read_dir(d).unwrap().flatten() {
                if e.path().is_dir() {
                    dirs.push(e.path());
                } else {
                    let name = e.path().strip_prefix(p).unwrap().to_string_lossy().replace('\\', "/");
                    out.push(format!("{name}={}", fs::read_to_string(e.path()).unwrap()));
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn copies_all_and_overwrites_nothing() {
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("ultra-onedrive-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (from, to) = (dir.join("cloud"), dir.join("disk"));
        put(from.join("a.txt"), "cloud");
        put(from.join("same.txt"), "same");
        put(from.join("a (OneDrive).txt"), "other");
        put(from.join("desktop.ini"), "x");
        put(from.join("deep/er/b.txt"), "b");
        put(from.join("deep/desktop.ini"), "kept");
        put(from.join("clash/c.txt"), "c");
        fs::create_dir_all(from.join("empty")).unwrap();
        put(to.join("a.txt"), "on the disk");
        put(to.join("clash"), "a file");
        copier(&from.join("same.txt"), &to.join("same.txt"), &mut |_| true).unwrap();
        let before = tree(&from);
        let folder = || Folder { id: "desktop", from: from.clone(), to: to.clone(), ..Default::default() };
        let look = || {
            let mut f = [folder()];
            preview(&mut f).unwrap();
            OneDrive { folders: f.into(), ..Default::default() }
        };
        let o = look();
        assert_eq!((o.folders[0].files, o.folders[0].renamed, o.folders[0].bytes, need(&o.folders)), (6, 1, 16, 16));
        assert_eq!(tree(&to).len(), 3, "a preview changes nothing");

        // One file that cannot be read: no switch.
        fn fails(a: &Path, b: &Path, t: &mut dyn FnMut(u64) -> bool) -> io::Result<()> {
            if a.ends_with("b.txt") { Err(io::Error::other("offline")) } else { copier(a, b, t) }
        }
        let e = bring_back(o, fails, |_| panic!("not yet")).unwrap_err();
        assert!(e.contains("b.txt: offline"), "{e}");
        // Stopped by the user.
        fn stops(a: &Path, b: &Path, t: &mut dyn FnMut(u64) -> bool) -> io::Result<()> {
            stop();
            copier(a, b, t)
        }
        assert_eq!(bring_back(look(), stops, |_| panic!("not yet")).unwrap_err(), "stopped");
        assert!(now().is_none());

        // The next try goes on where the last one ended, and takes what is saved in the last moment.
        let late = from.join("late.txt");
        bring_back(look(), copier, |f| {
            assert_eq!(f.len(), 1);
            put(late.clone(), "late");
            Ok(())
        })
        .unwrap();
        let after = tree(&to);
        assert_eq!(after, ["a (OneDrive 2).txt=cloud", "a (OneDrive).txt=other", "a.txt=on the disk", "clash (OneDrive)/c.txt=c", "clash=a file", "deep/desktop.ini=kept", "deep/er/b.txt=b", "late.txt=late", "same.txt=same"]);
        assert!(to.join("empty").is_dir());
        fs::remove_file(late).unwrap();
        assert_eq!(tree(&from), before, "OneDrive keeps everything");
        assert_eq!(look().folders[0].bytes, 0);
        fs::remove_dir_all(dir).unwrap();
    }
}
