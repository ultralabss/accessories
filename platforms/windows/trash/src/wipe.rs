//! Deletes the contents of a Recycle Bin with several threads and without counting them first.
//!
//! Everything is opened by its name in a folder that is already open, never by a whole path, and
//! links are opened as links. So nothing outside the bin can be reached, not even when somebody
//! swaps a folder for a link in the meantime.
use crate::bins::{Bin, Entry};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::*},
        Arc, Condvar, Mutex,
    },
};
use windows::{
    core::*,
    Wdk::{Foundation::OBJECT_ATTRIBUTES, Storage::FileSystem::*},
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::IO::IO_STATUS_BLOCK,
    },
};

/// Closed when it goes out of scope.
pub struct File(pub HANDLE);
unsafe impl Send for File {}
unsafe impl Sync for File {}
impl Drop for File {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub const LIST: u32 = FILE_LIST_DIRECTORY.0 | FILE_READ_ATTRIBUTES.0;
const PLAIN: NTCREATEFILE_CREATE_OPTIONS = NTCREATEFILE_CREATE_OPTIONS(FILE_SYNCHRONOUS_IO_NONALERT.0 | FILE_OPEN_REPARSE_POINT.0);
/// Set on links that lead elsewhere; other marks belong to cloud or compressed files.
const LEADS_AWAY: u32 = 0x2000_0000;

/// Opens what is called `name` in `parent`, or a whole NT path without one. A link is opened itself.
pub fn open(parent: Option<&File>, name: &[u16], access: u32, folder: bool) -> std::result::Result<File, NTSTATUS> {
    let len = (name.len() * 2) as u16;
    let s = UNICODE_STRING { Length: len, MaximumLength: len, Buffer: PWSTR(name.as_ptr() as _) };
    let a = OBJECT_ATTRIBUTES { Length: size_of::<OBJECT_ATTRIBUTES>() as u32, RootDirectory: parent.map_or(HANDLE::default(), |p| p.0), ObjectName: &s, Attributes: OBJ_CASE_INSENSITIVE, ..Default::default() };
    let (mut h, mut io) = (HANDLE::default(), IO_STATUS_BLOCK::default());
    let options = if folder { NTCREATEFILE_CREATE_OPTIONS(PLAIN.0 | FILE_DIRECTORY_FILE.0) } else { PLAIN };
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    let r = unsafe { NtCreateFile(&mut h, FILE_ACCESS_RIGHTS(access | SYNCHRONIZE.0), &a, &mut io, None, Default::default(), share, FILE_OPEN, options, None, 0) };
    if r.is_ok() { Ok(File(h)) } else { Err(r) }
}

pub struct Found {
    pub name: Box<[u16]>,
    pub attributes: u32,
    pub size: u64,
    /// A link to another place.
    pub link: bool,
}
impl Found {
    pub fn folder(&self) -> bool {
        self.attributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0
    }
}

/// Everything in an open folder.
pub fn list(dir: &File, mut each: impl FnMut(Found)) -> Result<()> {
    let mut buf = vec![0u64; 8192];
    loop {
        let bytes = buf.len() * 8;
        if let Err(e) = unsafe { GetFileInformationByHandleEx(dir.0, FileFullDirectoryInfo, buf.as_mut_ptr() as _, bytes as u32) } {
            let end = [ERROR_NO_MORE_FILES, ERROR_FILE_NOT_FOUND].iter().any(|c| e.code() == c.to_hresult());
            return if end { Ok(()) } else { Err(e) };
        }
        let mut at = 0;
        loop {
            // Windows keeps every record inside the buffer and aligned to eight bytes.
            let (i, name) = unsafe {
                let i = &*(buf.as_ptr().byte_add(at) as *const FILE_FULL_DIR_INFO);
                (i, std::slice::from_raw_parts(&raw const i.FileName as *const u16, i.FileNameLength as usize / 2))
            };
            if name != [b'.' as u16] && name != [b'.' as u16; 2] {
                // With this attribute the field holds the kind of the mark.
                let link = i.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 && i.EaSize & LEADS_AWAY != 0;
                each(Found { name: name.into(), attributes: i.FileAttributes, size: i.EndOfFile.max(0) as u64, link });
            }
            if i.NextEntryOffset == 0 {
                break;
            }
            at += i.NextEntryOffset as usize;
        }
    }
}

/// Marks an open file or folder for deletion; it is gone when the handle closes.
fn remove(bin: &Bin, f: &File) -> Result<()> {
    if !bin.old.load(Relaxed) {
        let how = FILE_DISPOSITION_INFO_EX { Flags: FILE_DISPOSITION_INFO_EX_FLAGS(FILE_DISPOSITION_FLAG_DELETE.0 | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS.0 | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE.0) };
        match unsafe { SetFileInformationByHandle(f.0, FileDispositionInfoEx, &how as *const _ as _, size_of_val(&how) as u32) } {
            Err(e) if [ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED, ERROR_INVALID_FUNCTION, ERROR_CALL_NOT_IMPLEMENTED].iter().any(|c| e.code() == c.to_hresult()) => bin.old.store(true, Relaxed),
            r => return r,
        }
    }
    // File systems other than NTFS.
    let how = FILE_DISPOSITION_INFO { DeleteFile: true };
    unsafe { SetFileInformationByHandle(f.0, FileDispositionInfo, &how as *const _ as _, size_of_val(&how) as u32) }
}

/// Deletes one file or link, or an empty folder. False means that it was already gone.
fn delete(bin: &Bin, parent: &File, name: &[u16]) -> std::result::Result<bool, u32> {
    let gone = |s: NTSTATUS| [STATUS_OBJECT_NAME_NOT_FOUND, STATUS_DELETE_PENDING].contains(&s);
    let f = match open(Some(parent), name, DELETE.0, false) {
        Ok(f) => f,
        Err(s) if gone(s) => return Ok(false),
        Err(s) => return Err(s.0 as u32),
    };
    let Err(e) = remove(bin, &f) else { return Ok(true) };
    drop(f);
    if bin.old.load(Relaxed) && e.code() == ERROR_ACCESS_DENIED.to_hresult() {
        // Read-only files have to be freed first there.
        if let Ok(f) = open(Some(parent), name, DELETE.0 | FILE_WRITE_ATTRIBUTES.0, false) {
            let plain = FILE_BASIC_INFO { FileAttributes: FILE_ATTRIBUTE_NORMAL.0, ..Default::default() };
            let free = unsafe { SetFileInformationByHandle(f.0, FileBasicInfo, &plain as *const _ as _, size_of_val(&plain) as u32) };
            if free.and_then(|_| remove(bin, &f)).is_ok() {
                return Ok(true);
            }
        }
    }
    Err(e.code().0 as u32)
}

/// What one entry counts for besides its bytes, so that small files move the progress too.
const WEIGHT: u64 = 1 << 16;

/// Seen by the window while the threads work.
#[derive(Default)]
pub struct Progress {
    /// Set to stop; what is left stays in the bin.
    pub stop: AtomicBool,
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    /// Files and folders that could not be deleted.
    pub kept: AtomicU64,
    /// Entries of the bin that are gone.
    pub entries: AtomicUsize,
    /// Which of them is worked on.
    pub now: AtomicUsize,
    /// Share of `total` that is done.
    done: AtomicU64,
    total: AtomicU64,
    /// How often each error came.
    pub errors: Mutex<HashMap<u32, u32>>,
}
impl Progress {
    pub fn share(&self) -> f32 {
        let t = self.total.load(Relaxed);
        if t == 0 { 0.0 } else { (self.done.load(Relaxed) as f64 / t as f64).clamp(0.0, 1.0) as f32 }
    }
    fn keep(&self, code: u32) {
        self.kept.fetch_add(1, Relaxed);
        *self.errors.lock().unwrap().entry(code).or_default() += 1;
    }
}

struct Item<'a> {
    e: &'a Entry,
    n: usize,
    /// Bytes deleted from it.
    got: AtomicU64,
}
struct Dir<'a> {
    /// Taken out when the folder is finished.
    file: Mutex<Option<Arc<File>>>,
    parent: Option<Arc<Dir<'a>>>,
    /// Parts that are not finished, reading its list included.
    left: AtomicUsize,
    /// Something inside could not be deleted.
    kept: AtomicBool,
    item: Arc<Item<'a>>,
}
type Name = (Box<[u16]>, u64);
enum Job<'a> {
    Entry(usize),
    Enter(Arc<Dir<'a>>, Box<[u16]>),
    Files(Arc<Dir<'a>>, Vec<Name>),
}
struct Work<'a> {
    entries: &'a [Entry],
    p: &'a Progress,
    jobs: Mutex<Vec<Job<'a>>>,
    more: Condvar,
    idle: AtomicU32,
    left: AtomicUsize,
}

/// Files handed over at once when another thread has nothing to do.
const PORTION: usize = 128;

impl<'a> Work<'a> {
    fn run(&self) {
        let mut q = self.jobs.lock().unwrap();
        while self.left.load(SeqCst) > 0 {
            // The last one first: it finishes a folder before the next, so few stay open.
            match q.pop() {
                Some(j) => {
                    drop(q);
                    self.job(j);
                    q = self.jobs.lock().unwrap();
                }
                None => {
                    self.idle.fetch_add(1, Relaxed);
                    q = self.more.wait(q).unwrap();
                    self.idle.fetch_sub(1, Relaxed);
                }
            }
        }
    }
    fn push(&self, jobs: impl IntoIterator<Item = Job<'a>>) {
        self.jobs.lock().unwrap().extend(jobs);
        self.more.notify_all();
    }
    fn stopped(&self) -> bool {
        self.p.stop.load(Relaxed)
    }

    fn job(&self, j: Job<'a>) {
        match j {
            Job::Entry(n) => {
                let e = &self.entries[n];
                self.p.now.store(n, Relaxed);
                let item = Arc::new(Item { e, n, got: AtomicU64::new(0) });
                if self.stopped() {
                    self.finish(&item, true);
                } else if !e.exists {
                    self.finish(&item, false);
                } else if e.folder {
                    self.enter(None, &e.data, item);
                } else {
                    let kept = !self.file(&item, &e.bin.file, &e.data, e.size);
                    self.finish(&item, kept);
                }
            }
            Job::Enter(d, name) => {
                let item = d.item.clone();
                self.enter(Some(d), &name, item);
            }
            Job::Files(d, names) => {
                self.files(&d, &names);
                self.leave(d);
            }
        }
    }

    /// True when it is gone.
    fn file(&self, item: &Item, dir: &File, name: &[u16], size: u64) -> bool {
        match delete(&item.e.bin, dir, name) {
            Ok(there) => {
                if there {
                    self.p.files.fetch_add(1, Relaxed);
                    self.p.bytes.fetch_add(size, Relaxed);
                }
                let old = item.got.fetch_add(size, Relaxed);
                let all = item.e.size;
                self.p.done.fetch_add((old + size).min(all) - old.min(all), Relaxed);
                true
            }
            Err(c) => {
                self.p.keep(c);
                false
            }
        }
    }
    fn files(&self, d: &Dir<'a>, names: &[Name]) {
        let Some(f) = d.file.lock().unwrap().clone() else { return };
        for (name, size) in names {
            if self.stopped() {
                d.kept.store(true, Relaxed);
                return;
            }
            if !self.file(&d.item, &f, name, *size) {
                d.kept.store(true, Relaxed);
            }
        }
    }

    fn enter(&self, parent: Option<Arc<Dir<'a>>>, name: &[u16], item: Arc<Item<'a>>) {
        let bin = &item.e.bin;
        self.p.now.store(item.n, Relaxed);
        // A closure, as the lock must not be held for longer.
        let up = parent.as_ref().and_then(|p| p.file.lock().unwrap().clone());
        let from = up.as_deref().unwrap_or(&bin.file);
        let opened = if self.stopped() { Err(None) } else { open(Some(from), name, LIST | DELETE.0, true).map_err(Some) };
        drop(up);
        let f = match opened {
            Ok(f) => Arc::new(f),
            Err(e) => {
                let gone = e.is_some_and(|e| e == STATUS_OBJECT_NAME_NOT_FOUND || e == STATUS_DELETE_PENDING);
                if let Some(e) = e.filter(|_| !gone) {
                    self.p.keep(e.0 as u32);
                }
                match parent {
                    Some(p) => {
                        p.kept.fetch_or(!gone, Relaxed);
                        self.leave(p);
                    }
                    None => self.finish(&item, !gone),
                }
                return;
            }
        };
        let (mut dirs, mut names) = (vec![], vec![]);
        let read = list(&f, |x| {
            let size = if x.folder() { 0 } else { x.size };
            if x.folder() && !x.link { dirs.push(x.name) } else { names.push((x.name, size)) }
        });
        let d = Arc::new(Dir { file: Mutex::new(Some(f)), parent, left: AtomicUsize::new(1 + dirs.len()), kept: AtomicBool::new(false), item });
        if let Err(e) = read {
            self.p.keep(e.code().0 as u32);
            d.kept.store(true, Relaxed);
        }
        if !dirs.is_empty() {
            self.push(dirs.into_iter().map(|n| Job::Enter(d.clone(), n)));
        }
        while names.len() > PORTION {
            let part = names.split_off(names.len() - PORTION);
            if self.idle.load(Relaxed) > 0 {
                d.left.fetch_add(1, SeqCst);
                self.push([Job::Files(d.clone(), part)]);
            } else {
                self.files(&d, &part);
            }
        }
        self.files(&d, &names);
        self.leave(d);
    }

    /// One part of a folder is finished; the last one deletes the folder and goes on above it.
    fn leave(&self, mut d: Arc<Dir<'a>>) {
        while d.left.fetch_sub(1, SeqCst) == 1 {
            let f = d.file.lock().unwrap().take();
            let mut kept = d.kept.load(SeqCst);
            if let Some(f) = f {
                if !kept {
                    match remove(&d.item.e.bin, &f) {
                        Ok(()) => drop(self.p.files.fetch_add(1, Relaxed)),
                        Err(e) => {
                            self.p.keep(e.code().0 as u32);
                            kept = true;
                        }
                    }
                }
                // Closing it is what deletes it. All others have given theirs back by now.
                drop(f);
            }
            match d.parent.clone() {
                Some(p) => {
                    p.kept.fetch_or(kept, SeqCst);
                    d = p;
                }
                None => return self.finish(&d.item, kept),
            }
        }
    }

    /// The note about an entry goes last: until then Windows shows what is left of it.
    fn finish(&self, item: &Item, kept: bool) {
        if !kept {
            if let Err(c) = delete(&item.e.bin, &item.e.bin.file, &item.e.note) {
                self.p.keep(c);
            }
            self.p.entries.fetch_add(1, Relaxed);
            let all = item.e.size;
            self.p.done.fetch_add(all - item.got.load(Relaxed).min(all) + WEIGHT, Relaxed);
        }
        if self.left.fetch_sub(1, SeqCst) == 1 {
            // Under the lock, so that nobody goes to sleep between looking and waiting.
            let _q = self.jobs.lock().unwrap();
            self.more.notify_all();
        }
    }
}

/// How many threads are worth it. More only wait for each other in the file system.
pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8)
}

/// Deletes these entries and nothing else; returns when it is done or stopped.
pub fn wipe(entries: &[Entry], p: &Progress, threads: usize) {
    p.total.store(entries.iter().map(|e| e.size + WEIGHT).sum(), Relaxed);
    if entries.is_empty() {
        return;
    }
    let w = Work { entries, p, jobs: Mutex::new((0..entries.len()).rev().map(Job::Entry).collect()), more: Condvar::new(), idle: AtomicU32::new(0), left: AtomicUsize::new(entries.len()) };
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| w.run());
        }
    });
}
