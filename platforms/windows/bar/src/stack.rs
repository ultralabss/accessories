//! What the end of the dock shows: whether the bin holds something, and the newest downloads.
//!
//! Windows tells when the folder of the downloads or the bin of the system drive changes; the
//! bins of other drives are looked at now and then, so nothing of ours is open there and they can
//! be taken out.
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Security::{Authorization::ConvertSidToStringSidW, *},
        Storage::FileSystem::*,
        System::{Com::*, Threading::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

/// Most files the fan shows.
pub const MOST: usize = 11;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct File {
    pub path: PathBuf,
    pub name: String,
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Stack {
    pub full: bool,
    pub folder: PathBuf,
    /// The newest first.
    pub files: Vec<File>,
    /// All there are.
    pub count: usize,
}
pub type Slot = Arc<Mutex<Stack>>;

fn wide(p: &Path) -> HSTRING {
    HSTRING::from(p.as_os_str())
}
pub fn downloads() -> Option<PathBuf> {
    // Tests have a folder of their own.
    #[cfg(feature = "shots")]
    if let Some(p) = std::env::var_os("ULTRA_TEST_DOWNLOADS") {
        return Some(p.into());
    }
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}
fn sid() -> Option<String> {
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).ok()?;
        let mut b = [0u64; 32];
        let mut n = 0;
        let r = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, &mut n);
        let _ = CloseHandle(t);
        r.ok()?;
        let mut s = PWSTR::null();
        ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s).ok()?;
        let out = s.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(s.0 as _)));
        out
    }
}
/// The user's bins, that of the system drive first.
fn bins() -> Vec<PathBuf> {
    let Some(sid) = sid() else { return vec![] };
    let system = std::env::var("SystemDrive").unwrap_or("C:".into()).to_uppercase();
    let all = unsafe { GetLogicalDrives() };
    let mut list: Vec<String> = (0..26u8).filter(|n| all & 1 << n != 0).map(|n| format!("{}:", (b'A' + n) as char)).filter(|d| unsafe { GetDriveTypeW(&HSTRING::from(format!("{d}\\"))) } == 3).collect();
    list.sort_by_key(|d| *d != system);
    list.into_iter().map(|d| PathBuf::from(format!("{d}\\$Recycle.Bin\\{sid}"))).collect()
}
/// Whether a bin holds something: Windows keeps a note `$I…` for every entry.
fn holds(bin: &Path) -> bool {
    std::fs::read_dir(bin).is_ok_and(|d| d.flatten().any(|e| e.file_name().to_string_lossy().to_uppercase().starts_with("$I")))
}

/// What is still being fetched or not meant for the user.
fn unfinished(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with('.') || n.starts_with("~$") || n == "desktop.ini" || [".crdownload", ".part", ".partial", ".download", ".opdownload", ".tmp"].iter().any(|e| n.ends_with(e))
}
fn newest(folder: &Path) -> (Vec<File>, usize) {
    use std::os::windows::fs::MetadataExt;
    let mut all: Vec<(SystemTime, File)> = vec![];
    for e in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        // The metadata of the listing, so no file is opened.
        let Ok(m) = e.metadata() else { continue };
        if unfinished(&name) || m.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM).0 != 0 {
            continue;
        }
        // Since when it lies here, not how old its contents are.
        all.push((m.created().unwrap_or(SystemTime::UNIX_EPOCH), File { path: e.path(), name }));
    }
    let n = all.len();
    all.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    (all.into_iter().take(MOST).map(|f| f.1).collect(), n)
}

/// Looks after both; `msg` comes to `owner` after every change.
pub fn start(owner: HWND, msg: u32, slot: Slot) {
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let watch = |p: &Path| unsafe { FindFirstChangeNotificationW(&wide(p), false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME) }.ok();
        let mut seen: Option<Stack> = None;
        loop {
            // Drives come and go, and a bin is made only when it is needed.
            let (folder, bins) = (downloads().unwrap_or_default(), bins());
            let handles: Vec<HANDLE> = [Some(folder.as_path()), bins.first().map(|b| b.as_path())].into_iter().flatten().filter_map(watch).collect();
            for _ in 0..30 {
                let (files, count) = newest(&folder);
                let now = Stack { full: bins.iter().any(|b| holds(b)), folder: folder.clone(), files, count };
                if seen.as_ref() != Some(&now) {
                    seen = Some(now.clone());
                    *slot.lock().unwrap() = now;
                    if unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0)) }.is_err() {
                        return;
                    }
                }
                if handles.is_empty() {
                    std::thread::sleep(Duration::from_secs(20));
                    continue;
                }
                let r = unsafe { WaitForMultipleObjects(&handles, false, 20_000) };
                if let Some(h) = handles.get(r.0.wrapping_sub(WAIT_OBJECT_0.0) as usize) {
                    // Changes seldom come alone.
                    std::thread::sleep(Duration::from_millis(350));
                    if unsafe { FindNextChangeNotification(*h) }.is_err() {
                        break;
                    }
                }
            }
            for h in handles {
                let _ = unsafe { FindCloseChangeNotification(h) };
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_finished_files() {
        let at = std::env::temp_dir().join(format!("ultra-stack-{}", std::process::id()));
        std::fs::create_dir_all(at.join("folder")).unwrap();
        for n in ["a.txt", "b.png", "c.zip.crdownload", "desktop.ini"] {
            std::thread::sleep(Duration::from_millis(30));
            std::fs::write(at.join(n), n).unwrap();
        }
        let (l, n) = newest(&at);
        assert_eq!(n, 3);
        assert_eq!(l.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["b.png", "a.txt", "folder"]);
        assert!(!holds(&at));
        std::fs::write(at.join("$IABCDEF.txt"), "").unwrap();
        assert!(holds(&at) && !holds(&at.join("none")));
        std::fs::remove_dir_all(at).unwrap();
        assert!(sid().is_some_and(|s| s.starts_with("S-1-")));
    }
}
