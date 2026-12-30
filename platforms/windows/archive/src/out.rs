//! Writing what comes out of an archive, and how far it is.
use crate::{name, sys, Res, Why};
use std::{
    collections::HashSet,
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        Arc, Mutex,
    },
    time::{Duration, UNIX_EPOCH},
};

pub type Tell = Box<dyn Fn(u64, u64) + Send + Sync>;
/// Counts bytes, and stops the work when it is told to or the drive fills up.
pub struct Meter {
    done: AtomicU64,
    pub total: AtomicU64,
    looked: AtomicU64,
    /// Without a list of sizes the packed bytes are counted instead of those written.
    pub by_input: AtomicBool,
    fail: Mutex<Option<Why>>,
    stop: Arc<AtomicBool>,
    root: PathBuf,
    tell: Tell,
}
/// So much stays free on a drive.
const SPARE: u64 = 200 << 20;
const LOOK: u64 = 64 << 20;
impl Meter {
    pub fn new(root: &Path, stop: Arc<AtomicBool>, tell: Tell) -> Arc<Meter> {
        Arc::new(Meter { done: 0.into(), total: 0.into(), looked: 0.into(), by_input: false.into(), fail: Mutex::default(), stop, root: root.into(), tell })
    }
    pub fn fail(&self, w: Why) -> io::Error {
        self.fail.lock().unwrap().get_or_insert(w.clone());
        w.into()
    }
    /// The first reason of our own: libraries wrap it, or turn it into one of theirs.
    pub fn failed(&self) -> Option<Why> {
        self.fail.lock().unwrap().clone()
    }
    pub fn check(&self) -> io::Result<()> {
        if self.stop.load(Relaxed) { Err(self.fail(Why::Stopped)) } else { Ok(()) }
    }
    /// The space that will be needed, as far as it is known before.
    pub fn needs(&self, n: u64) -> Res<()> {
        self.total.store(n, Relaxed);
        if n.saturating_add(SPARE) > sys::free(&self.root) { Err(Why::Space) } else { Ok(()) }
    }
    pub fn count(&self, n: u64) -> io::Result<()> {
        self.check()?;
        let d = self.done.fetch_add(n, Relaxed) + n;
        (self.tell)(d, self.total.load(Relaxed));
        Ok(())
    }
    /// Looks now and then whether the drive still has room: sizes in a list may be a lie.
    pub fn space(&self, n: u64) -> io::Result<()> {
        if self.looked.fetch_add(n, Relaxed) % LOOK + n >= LOOK && sys::free(&self.root) < SPARE { Err(self.fail(Why::Space)) } else { Ok(()) }
    }
    pub fn wrote(&self, n: u64) -> io::Result<()> {
        self.space(n)?;
        if self.by_input.load(Relaxed) { self.check() } else { self.count(n) }
    }
    pub fn read(&self, n: u64) -> io::Result<()> {
        if self.by_input.load(Relaxed) { self.count(n) } else { Ok(()) }
    }
}
/// The packed side, counted.
pub struct Input<R>(pub R, pub Arc<Meter>);
impl<R: Read> Read for Input<R> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = self.0.read(b)?;
        self.1.read(n as u64)?;
        Ok(n)
    }
}

/// A file being written. It gets its time when it is done.
pub struct Saved {
    file: File,
    time: Option<i64>,
    meter: Arc<Meter>,
}
impl Write for Saved {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = self.file.write(b).map_err(|e| self.meter.fail(e.into()))?;
        self.meter.wrote(n as u64)?;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl Drop for Saved {
    fn drop(&mut self) {
        if let Some(t) = self.time.filter(|t| *t > 0) {
            let _ = self.file.set_modified(UNIX_EPOCH + Duration::from_millis(t as u64));
        }
    }
}

pub struct Out {
    root: PathBuf,
    /// Only these, and what is in them; their names begin after `strip`.
    only: Option<HashSet<String>>,
    strip: String,
    taken: HashSet<String>,
    /// Where the archive came from, as Windows notes it for files from the internet.
    mark: Option<Vec<u8>>,
    pub meter: Arc<Meter>,
}
impl Out {
    pub fn new(root: &Path, only: Option<Vec<String>>, strip: &str, mark: Option<Vec<u8>>, meter: Arc<Meter>) -> Out {
        Out { root: root.into(), only: only.map(|l| l.into_iter().collect()), strip: strip.into(), taken: HashSet::new(), mark, meter }
    }
    /// Where something of the archive goes, or nothing when it is not wanted. `path` is a clean one.
    pub fn wants(&self, path: &str) -> bool {
        let Some(l) = &self.only else { return true };
        l.contains(path) || path.match_indices('/').any(|(i, _)| l.contains(&path[..i]))
    }
    pub fn all(&self) -> bool {
        self.only.is_none()
    }
    fn place(&self, path: &str) -> String {
        path.strip_prefix(&self.strip).unwrap_or(path).trim_start_matches('/').into()
    }
    pub fn folder(&mut self, path: &str) -> io::Result<()> {
        std::fs::create_dir_all(self.root.join(self.place(path))).map_err(|e| self.meter.fail(e.into()))
    }
    pub fn file(&mut self, path: &str, time: Option<i64>) -> io::Result<Saved> {
        self.meter.check()?;
        let p = self.place(path);
        // Two that differ only in case, or not at all
        let (dir, n) = p.rsplit_once('/').map_or((String::new(), p.as_str()), |(d, n)| (format!("{d}/"), n));
        let n = name::free(n, false, |n| self.taken.contains(&format!("{dir}{n}").to_lowercase()));
        let p = format!("{dir}{n}");
        self.taken.insert(p.to_lowercase());
        let to = self.root.join(p);
        let make = || {
            std::fs::create_dir_all(to.parent().unwrap())?;
            let file = File::options().write(true).create_new(true).open(&to)?;
            if let Some(m) = &self.mark {
                let mut s = to.clone().into_os_string();
                s.push(":Zone.Identifier");
                let _ = std::fs::write(s, m);
            }
            Ok(file)
        };
        let file = make().map_err(|e: io::Error| self.meter.fail(e.into()))?;
        Ok(Saved { file, time, meter: self.meter.clone() })
    }
}
/// The note Windows keeps with a file that was downloaded.
pub fn mark(p: &Path) -> Option<Vec<u8>> {
    let mut s = p.as_os_str().to_owned();
    s.push(":Zone.Identifier");
    let mut b = vec![];
    if cfg!(windows) {
        File::open(s).ok()?.take(16 << 10).read_to_end(&mut b).ok()?;
    }
    // 3 is the internet, 4 is not to be trusted.
    let t = String::from_utf8_lossy(&b);
    (t.contains("ZoneId=3") || t.contains("ZoneId=4")).then_some(b)
}
