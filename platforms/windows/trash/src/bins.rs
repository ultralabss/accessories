//! Finds the Recycle Bins of the signed-in user and what is in them.
//!
//! A bin is the folder `$Recycle.Bin\<SID of the user>` of a drive. Each deleted thing is a pair
//! there: `$Rxxxxxx.ext`, the thing itself, and `$Ixxxxxx.ext`, a note with its old name and size.
use crate::wipe::{list, open, File, LIST};
use std::{
    collections::HashSet,
    sync::{atomic::AtomicBool, Arc},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Security::{Authorization::ConvertSidToStringSidW, *},
        Storage::FileSystem::*,
        System::{Diagnostics::Debug::*, Threading::*, WindowsProgramming::*},
    },
};

pub struct Bin {
    pub file: File,
    /// The file system does not know the newer way of deleting.
    pub old: AtomicBool,
}

/// One deleted thing, as Windows shows it.
pub struct Entry {
    pub bin: Arc<Bin>,
    /// `$R…`
    pub data: Box<[u16]>,
    /// `$I…`
    pub note: Box<[u16]>,
    pub exists: bool,
    pub folder: bool,
    /// With everything inside, as Windows noted it when it was deleted.
    pub size: u64,
    /// Its name before.
    pub name: String,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

impl Bin {
    /// The bin of a user on a drive given as an NT path such as `\??\C:\`.
    pub fn open(root: &str, sid: &str) -> Option<Bin> {
        let mut at = open(None, &wide(root), LIST, true).ok()?;
        for name in ["$Recycle.Bin", sid] {
            at = open(Some(&at), &wide(name), LIST, true).ok()?;
            // Opened as itself; a bin that is a link is not one.
            if info(&at)?.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                return None;
            }
        }
        Some(Bin { file: at, old: AtomicBool::new(false) })
    }

    /// Reads the entries; also how many things lie here without a note, which nobody can see.
    pub fn entries(self: &Arc<Bin>) -> (Vec<Entry>, usize) {
        let (mut data, mut notes) = (std::collections::HashMap::new(), vec![]);
        let r = list(&self.file, |f| {
            if f.name.len() < 3 || f.name[0] != b'$' as u16 {
                return;
            }
            match (f.name[1] as u8 as char).to_ascii_uppercase() {
                'R' => drop(data.insert(f.name[2..].to_vec(), (f.name, f.attributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0 && !f.link, f.size))),
                'I' if !f.folder() => notes.push(f.name),
                _ => {}
            }
        });
        if let Err(e) = r {
            crate::log(&format!("reading a bin: {e}"));
        }
        let mut out = vec![];
        for note in notes {
            let thing = data.remove(&note[2..]);
            let (size, name) = self.note(&note).unwrap_or_default();
            let exists = thing.is_some();
            let (data, folder, own) = thing.unwrap_or_else(|| {
                let mut d = note.clone();
                d[1] = b'R' as u16;
                (d, false, 0)
            });
            out.push(Entry { bin: self.clone(), data, note, exists, folder, size: if !exists { 0 } else if folder { size } else { own }, name });
        }
        (out, data.len())
    }
    fn note(&self, name: &[u16]) -> Option<(u64, String)> {
        let f = open(Some(&self.file), name, FILE_READ_DATA.0, false).ok()?;
        let (mut b, mut n) = ([0u8; 2048], 0);
        unsafe { ReadFile(f.0, Some(&mut b), Some(&mut n), None) }.ok()?;
        parse(&b[..n as usize])
    }
}

/// Size and name from a note. Its first number is the version: before Windows 10 the path had a
/// fixed length, since then its length comes first.
fn parse(b: &[u8]) -> Option<(u64, String)> {
    let num = |at: usize| Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?));
    let from = match num(0)? {
        1 => 24,
        2 => 28,
        _ => return None,
    };
    let path: Vec<u16> = b.get(from..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    let path = String::from_utf16_lossy(&path);
    Some((num(8)?.min(i64::MAX as u64 / 1024), path.rsplit('\\').next().unwrap_or("").into()))
}

fn info(f: &File) -> Option<BY_HANDLE_FILE_INFORMATION> {
    let mut i = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(f.0, &mut i) }.ok()?;
    Some(i)
}

pub fn sid() -> Result<String> {
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t)?;
        let t = File(t);
        let (mut b, mut n) = ([0u64; 64], 0);
        GetTokenInformation(t.0, TokenUser, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, &mut n)?;
        let mut s = PWSTR::null();
        ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s)?;
        let r = s.to_string();
        LocalFree(Some(HLOCAL(s.0 as _)));
        Ok(r?)
    }
}

/// Drives with a letter and those attached to a folder, not network ones.
fn roots() -> Vec<String> {
    let mut out = vec![];
    unsafe {
        // No question about an empty card reader.
        SetErrorMode(SEM_FAILCRITICALERRORS);
        let local = |p: &str| [DRIVE_FIXED, DRIVE_REMOVABLE].contains(&GetDriveTypeW(&HSTRING::from(p)));
        let letters = GetLogicalDrives();
        out.extend((0..26u8).filter(|n| letters >> n & 1 == 1).map(|n| format!("{}:\\", (b'A' + n) as char)).filter(|p| local(p)).map(|p| format!(r"\??\{p}")));
        let mut b = [0u16; 64];
        if let Ok(h) = FindFirstVolumeW(&mut b) {
            loop {
                let name = String::from_utf16_lossy(&b).trim_end_matches('\0').split('\0').next().unwrap_or("").to_string();
                let (mut paths, mut n) = ([0u16; 1024], 0);
                // A partition without any place is not for the user.
                let _ = GetVolumePathNamesForVolumeNameW(&HSTRING::from(&name), Some(&mut paths), &mut n);
                if let Some(rest) = name.strip_prefix(r"\\?\").filter(|_| paths[0] != 0 && local(&name)) {
                    out.push(format!(r"\??\{rest}"));
                }
                b = [0; 64];
                if FindNextVolumeW(h, &mut b).is_err() {
                    break;
                }
            }
            let _ = FindVolumeClose(h);
        }
    }
    out
}

/// Everything in the bins of the signed-in user.
pub fn all() -> Vec<Entry> {
    let sid = match sid() {
        Ok(s) => s,
        Err(e) => {
            crate::log(&format!("who is signed in: {e}"));
            return vec![];
        }
    };
    let (mut seen, mut out, mut lost) = (HashSet::new(), vec![], 0);
    for root in roots() {
        let Some(bin) = Bin::open(&root, &sid) else { continue };
        // The same drive has a letter and a name of its own.
        let Some(i) = info(&bin.file) else { continue };
        if seen.insert((i.dwVolumeSerialNumber, i.nFileIndexHigh, i.nFileIndexLow)) {
            let (e, l) = Arc::new(bin).entries();
            out.extend(e);
            lost += l;
        }
    }
    crate::log(&format!("bins: {}, entries: {}, without a note: {lost}", seen.len(), out.len()));
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::wipe::*;
    use std::{fs, path::{Path, PathBuf}, sync::atomic::Ordering::Relaxed};

    /// A made-up drive with a made-up bin, away from the real one.
    pub struct Drive(pub PathBuf);
    pub const SID: &str = "S-1-5-21-1-2-3-1001";
    impl Drive {
        pub fn new(name: &str) -> Drive {
            let d = std::env::temp_dir().join(format!("ultra-trash-test-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(d.join("$Recycle.Bin").join(SID)).unwrap();
            Drive(d)
        }
        pub fn bin(&self) -> PathBuf {
            self.0.join("$Recycle.Bin").join(SID)
        }
        pub fn open(&self) -> Arc<Bin> {
            Arc::new(Bin::open(&format!(r"\??\{}\", self.0.display()), SID).unwrap())
        }
        pub fn note(&self, id: &str, size: u64, path: &str) {
            let mut b = [2u64, size, 0].map(u64::to_le_bytes).concat();
            b.extend((path.len() as u32 + 1).to_le_bytes());
            b.extend(path.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
            fs::write(self.bin().join(format!("$I{id}")), b).unwrap();
        }
        fn names(&self) -> Vec<String> {
            let mut v: Vec<_> = fs::read_dir(self.bin()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            v.sort();
            v
        }
    }
    impl Drop for Drive {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn tree(d: &Path, depth: u32) {
        fs::create_dir_all(d).unwrap();
        for n in 0..40 {
            fs::write(d.join(format!("súbor {n}.js")), [0; 10]).unwrap();
        }
        if depth > 0 {
            (0..3).for_each(|n| tree(&d.join(format!("priečinok{n}")), depth - 1));
        }
    }
    fn run(d: &Drive, threads: usize) -> Progress {
        let p = Progress::default();
        wipe(&d.open().entries().0, &p, threads);
        p
    }

    #[test]
    fn empties_everything_with_a_note() {
        for threads in [1, 8] {
            let d = Drive::new(&format!("all{threads}"));
            tree(&d.bin().join("$RAAAAAA"), 3);
            // One folder with more files than one portion, one empty folder.
            fs::create_dir(d.bin().join("$RAAAAAA").join("veľa")).unwrap();
            (0..1500).for_each(|n| fs::write(d.bin().join("$RAAAAAA").join("veľa").join(n.to_string()), "x").unwrap());
            fs::create_dir(d.bin().join("$REEEEEE")).unwrap();
            fs::write(d.bin().join("$RBBBBBB.txt"), [0; 500]).unwrap();
            let mut r = fs::metadata(d.bin().join("$RBBBBBB.txt")).unwrap().permissions();
            r.set_readonly(true);
            fs::set_permissions(d.bin().join("$RBBBBBB.txt"), r).unwrap();
            d.note("AAAAAA", 17500, r"C:\Projekt\node_modules");
            d.note("BBBBBB.txt", 500, r"C:\poznámky.txt");
            d.note("CCCCCC", 9, r"C:\už nie je");
            d.note("EEEEEE", 0, r"C:\prázdny");
            // Not ours to judge: no note, and the picture of the folder.
            fs::write(d.bin().join("$RDDDDDD.txt"), "x").unwrap();
            fs::write(d.bin().join("desktop.ini"), "x").unwrap();
            let (e, lost) = d.open().entries();
            assert_eq!((e.len(), lost), (4, 1));
            assert!(e.iter().any(|e| e.name == "node_modules" && e.folder && e.size == 17500));
            assert!(e.iter().any(|e| !e.exists && e.size == 0));
            drop(e);
            let p = run(&d, threads);
            // 40 folders of 40 files, their folders, the large one, the empty one and the text.
            assert_eq!((p.files.load(Relaxed), p.kept.load(Relaxed), p.entries.load(Relaxed)), (1600 + 40 + 1501 + 1 + 1, 0, 4));
            assert_eq!((p.bytes.load(Relaxed), p.share()), (16000 + 1500 + 500, 1.0));
            assert_eq!(d.names(), ["$RDDDDDD.txt", "desktop.ini"]);
        }
    }

    #[test]
    fn stopped_leaves_a_whole_bin() {
        let d = Drive::new("stop");
        (0..20).for_each(|n| {
            tree(&d.bin().join(format!("$RAAAA{n:02}")), 1);
            d.note(&format!("AAAA{n:02}"), 1600, r"C:\a");
        });
        let e = d.open().entries().0;
        let p = Progress::default();
        std::thread::scope(|s| {
            s.spawn(|| {
                while p.files.load(Relaxed) < 700 {
                    std::hint::spin_loop();
                }
                p.stop.store(true, Relaxed);
            });
            wipe(&e, &p, 4);
        });
        drop(e);
        let left = d.open().entries();
        // Whatever is still there has its note, and the rest can be deleted later.
        assert!(!left.0.is_empty() && left.0.len() < 20, "{}", left.0.len());
        assert!(left.1 == 0 && left.0.iter().all(|e| e.exists));
        assert_eq!(left.0.len() + p.entries.load(Relaxed), 20);
        drop(left);
        assert_eq!(run(&d, 4).kept.load(Relaxed), 0);
        assert!(d.names().is_empty());
    }

    #[test]
    fn a_file_in_use_stays_with_its_note() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = Drive::new("used");
        tree(&d.bin().join("$RAAAAAA"), 1);
        d.note("AAAAAA", 1600, r"C:\a");
        let f = d.bin().join("$RAAAAAA").join("priečinok1").join("súbor 7.js");
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(&f).unwrap();
        let p = run(&d, 8);
        assert_eq!((p.kept.load(Relaxed), p.entries.load(Relaxed)), (1, 0));
        assert!(p.share() < 1.0);
        assert_eq!(d.names(), ["$IAAAAAA", "$RAAAAAA"]);
        assert_eq!(fs::read_dir(f.parent().unwrap()).unwrap().count(), 1);
        drop(held);
        run(&d, 8);
        assert!(d.names().is_empty());
    }

    #[test]
    fn never_follows_links() {
        let d = Drive::new("link");
        let out = d.0.join("vonku");
        tree(&out, 1);
        fs::create_dir(d.bin().join("$RAAAAAA")).unwrap();
        let links = [d.bin().join("$RAAAAAA").join("odkaz"), d.bin().join("$RBBBBBB")];
        for l in &links {
            // Needs a right that not every computer gives.
            if let Err(e) = std::os::windows::fs::symlink_dir(&out, l) {
                eprintln!("no links here: {e}");
                return;
            }
        }
        d.note("AAAAAA", 0, r"C:\a");
        d.note("BBBBBB", 0, r"C:\b");
        assert_eq!(run(&d, 4).kept.load(Relaxed), 0);
        assert!(d.names().is_empty());
        assert_eq!(fs::read_dir(&out).unwrap().count(), 43);
        // A bin that is itself a link is not opened.
        fs::remove_dir(d.bin()).unwrap();
        std::os::windows::fs::symlink_dir(&out, d.bin()).unwrap();
        assert!(Bin::open(&format!(r"\??\{}\", d.0.display()), SID).is_none());
    }

    #[test]
    fn notes_of_both_versions() {
        let mut old = [1u64, 77, 0].map(u64::to_le_bytes).concat();
        old.extend(r"C:\x\staré.txt".encode_utf16().chain([0; 40]).flat_map(u16::to_le_bytes));
        assert_eq!(parse(&old), Some((77, "staré.txt".into())));
        assert_eq!(parse(&[2, 0, 0]), None);
        assert_eq!(parse(&[9; 60]), None);
    }
}
