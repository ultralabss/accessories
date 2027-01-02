//! The Recycle Bin of the signed-in user: what is in it, putting things back and deleting them for good.
//!
//! On every drive it is the folder `$Recycle.Bin\<SID>`. Each thing there is `$Rxxxxxx.ext`, with a note `$Ixxxxxx.ext`
//! that holds its size, when it was deleted and where it was. Emptying all of it is the work of `../trash`.
use crate::{
    model, ops,
    places::millis,
    shell::{text, Res},
};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};
use windows::{
    core::{HSTRING, PWSTR},
    Win32::{
        Foundation::*,
        Security::{Authorization::ConvertSidToStringSidW, *},
        Storage::FileSystem::*,
        System::Threading::*,
    },
};

#[derive(Serialize, Debug)]
pub struct Thing {
    /// Its name and folder before, and where it lies now.
    pub n: String,
    pub from: String,
    pub p: String,
    pub d: bool,
    /// With everything inside, as Windows noted it.
    pub s: u64,
    pub m: i64,
    /// When it was deleted.
    pub t: i64,
}
#[derive(Serialize)]
pub struct Drive {
    pub path: String,
    /// The bin on it, also when there is none yet.
    pub dir: String,
    pub total: u64,
    pub free: u64,
}
#[derive(Serialize)]
pub struct Bin {
    pub items: Vec<Thing>,
    pub drives: Vec<Drive>,
}

fn sid() -> Res<String> {
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).map_err(text)?;
        let (mut b, mut n) = ([0u64; 64], 0);
        let r = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, &mut n);
        let _ = CloseHandle(t);
        r.map_err(text)?;
        let mut s = PWSTR::null();
        ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s).map_err(text)?;
        let out = s.to_string();
        LocalFree(Some(HLOCAL(s.0 as _)));
        out.map_err(|e| e.to_string())
    }
}
fn drives() -> Res<Vec<Drive>> {
    let sid = sid()?;
    let all = unsafe { GetLogicalDrives() };
    Ok((0..26u8)
        .filter(|n| all >> n & 1 == 1)
        .map(|n| format!("{}:\\", (b'A' + n) as char))
        // Memory sticks and network drives have no bin.
        .filter(|p| unsafe { GetDriveTypeW(&HSTRING::from(p)) } == 3)
        .map(|path| {
            let (mut free, mut total) = (0, 0);
            let _ = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(&path), Some(&mut free), Some(&mut total), None) };
            Drive { dir: format!("{path}$Recycle.Bin\\{sid}"), path, total, free }
        })
        .collect())
}
/// The note of a thing in a bin; nothing for any other path, so nothing outside a bin is ever touched here.
fn note(p: &Path) -> Option<PathBuf> {
    let rest = p.file_name()?.to_str()?.strip_prefix("$R")?;
    let dir = p.parent()?;
    dir.parent()?.file_name()?.eq_ignore_ascii_case("$Recycle.Bin").then(|| dir.join(format!("$I{rest}")))
}
/// What lies in one bin. Things without a note are not shown, as Windows does.
pub fn read(dir: &Path) -> Vec<Thing> {
    let all: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("$R")).collect();
    let one = |e: &fs::DirEntry| {
        let (p, m) = (e.path(), e.metadata().ok()?);
        let (size, t, was) = model::bin_note(&fs::read(note(&p)?).ok()?)?;
        let (from, n) = was.rsplit_once('\\')?;
        let from = if from.ends_with(':') { format!("{from}\\") } else { from.into() };
        Some(Thing { n: n.into(), from, d: m.is_dir(), s: if m.is_dir() { size } else { m.len() }, m: millis(m.modified()), t, p: p.to_string_lossy().into_owned() })
    };
    // Each note is a file of its own; with many of them several are read at once.
    std::thread::scope(|s| {
        let l: Vec<_> = all.chunks(all.len().div_ceil(6).max(200)).map(|c| s.spawn(move || c.iter().filter_map(one).collect::<Vec<_>>())).collect();
        l.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    })
}
pub fn all() -> Res<Bin> {
    let drives = drives()?;
    Ok(Bin { items: drives.iter().flat_map(|d| read(Path::new(&d.dir))).collect(), drives })
}

fn tell_windows() {
    windows_core::link!("shell32.dll" "system" fn SHUpdateRecycleBinIcon());
    unsafe { SHUpdateRecycleBinIcon() };
}
/// The notes of things that are not in the bin any more.
fn clean(paths: &[String]) {
    for p in paths.iter().map(Path::new).filter(|p| p.symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)) {
        if let Some(n) = note(p) {
            let _ = fs::remove_file(n);
        }
    }
}
/// Puts things back where they were and gives their paths there. Nothing is overwritten.
pub fn restore(id: u32, paths: Vec<String>, tell: impl Fn(u32, u32, &str) + Send + 'static) -> Res<Vec<String>> {
    // Where they were comes from the notes, not from the page.
    let l: Vec<_> = paths.iter().filter_map(|p| Some((p.clone(), model::bin_note(&fs::read(note(Path::new(p))?).ok()?)?.2))).collect();
    if l.is_empty() {
        return Err("gone".into());
    }
    let r = ops::restore(id, l, tell);
    clean(&paths);
    tell_windows();
    r
}
/// Deletes things in the bin for good.
pub fn delete(id: u32, paths: Vec<String>, tell: impl Fn(u32, u32, &str) + Send + 'static) -> Res<()> {
    if paths.iter().any(|p| note(Path::new(p)).is_none()) {
        return Err("?".into());
    }
    let r = ops::start(id, ops::Kind::Delete, paths.clone(), String::new(), String::new(), tell);
    clean(&paths);
    tell_windows();
    r.map(drop)
}
