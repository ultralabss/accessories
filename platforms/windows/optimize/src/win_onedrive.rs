//! Which folders lie in OneDrive, copying with Windows' own function, and telling Windows the new place.
use super::*;
use crate::onedrive::{Folder, OneDrive};
use std::path::Path;
use windows::Win32::{
    Storage::FileSystem::{CopyFileExW, GetDiskFreeSpaceExW, SetFileAttributesW, COPYFILE_FLAGS, FILE_FLAGS_AND_ATTRIBUTES, COPYPROGRESSROUTINE_PROGRESS, LPPROGRESS_ROUTINE_CALLBACK_REASON, PROGRESS_CANCEL, PROGRESS_CONTINUE},
    System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED},
};

/// The last two usually lie in Pictures.
const FOLDERS: [(&str, &windows::core::GUID); 7] = [
    ("desktop", &FOLDERID_Desktop),
    ("documents", &FOLDERID_Documents),
    ("pictures", &FOLDERID_Pictures),
    ("music", &FOLDERID_Music),
    ("videos", &FOLDERID_Videos),
    ("screenshots", &FOLDERID_Screenshots),
    ("camera", &FOLDERID_CameraRoll),
];

fn place(id: &windows::core::GUID, flags: KNOWN_FOLDER_FLAG) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, flags | KF_FLAG_DONT_VERIFY, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        s.map(PathBuf::from)
    }
}
/// Paths of Windows do not tell capitals apart.
fn inside(path: &Path, dir: &Path) -> Option<PathBuf> {
    let mut rest = path.components();
    for d in dir.components() {
        if rest.next()?.as_os_str().to_string_lossy().to_lowercase() != d.as_os_str().to_string_lossy().to_lowercase() {
            return None;
        }
    }
    Some(rest.as_path().into()).filter(|r: &PathBuf| !r.as_os_str().is_empty())
}
fn roots() -> Vec<PathBuf> {
    const ACCOUNTS: &str = r"Software\Microsoft\OneDrive\Accounts";
    let accounts = CURRENT_USER.open(ACCOUNTS).and_then(|k| Ok(k.keys()?.collect::<Vec<_>>())).unwrap_or_default();
    let mut all: Vec<PathBuf> = accounts.iter().filter_map(|a| CURRENT_USER.open(format!(r"{ACCOUNTS}\{a}")).and_then(|k| k.get_string("UserFolder")).ok()).map(PathBuf::from).collect();
    // Still there after OneDrive was uninstalled.
    all.extend(["OneDrive", "OneDriveConsumer", "OneDriveCommercial"].iter().filter_map(std::env::var_os).map(PathBuf::from));
    all.retain(|p| p.is_absolute());
    all
}
fn in_onedrive(p: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|r| inside(p, r).is_some())
}

pub fn folders() -> OneDrive {
    let roots = roots();
    let mut all: Vec<Folder> = vec![];
    for (id, guid) in FOLDERS {
        let (Some(from), Some(to)) = (place(guid, KF_FLAG_DEFAULT), place(guid, KF_FLAG_DEFAULT_PATH)) else { continue };
        if in_onedrive(&from, &roots) && !in_onedrive(&to, &roots) && !all.iter().any(|f| inside(&from, &f.from).is_some() || f.from == from) {
            all.push(Folder { id, from, to, ..Default::default() });
        }
    }
    let policy = LOCAL_MACHINE.open(r"SOFTWARE\Policies\Microsoft\OneDrive").ok();
    let set = |name: &str| policy.as_ref().is_some_and(|k| k.get_value(name).is_ok());
    let managed = set("KFMSilentOptIn") || policy.as_ref().is_some_and(|k| k.get_u32("KFMBlockOptOut").is_ok_and(|n| n != 0));
    OneDrive { folders: all, managed, ..Default::default() }
}
pub fn free(at: &Path) -> Res<u64> {
    // The folder itself may not exist yet.
    let there = at.ancestors().find(|p| p.is_dir()).ok_or("no such disk")?;
    let mut free = 0;
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(there), Some(&mut free), None, None) }.map_err(text)?;
    Ok(free)
}

fn long(p: &Path) -> HSTRING {
    let s = p.to_string_lossy();
    if s.as_bytes().get(1) == Some(&b':') { HSTRING::from(format!(r"\\?\{s}")) } else { HSTRING::from(p) }
}
type Tell<'a> = &'a mut dyn FnMut(u64) -> bool;
/// Windows downloads a file that is only in the cloud when it is read; that needs OneDrive running.
fn copier(from: &Path, to: &Path, tell: Tell) -> std::io::Result<()> {
    unsafe extern "system" fn step(_: i64, done: i64, _: i64, _: i64, _: u32, _: LPPROGRESS_ROUTINE_CALLBACK_REASON, _: HANDLE, _: HANDLE, data: *const core::ffi::c_void) -> COPYPROGRESSROUTINE_PROGRESS {
        let tell = unsafe { &mut *(data as *mut Tell) };
        // Cancel, which also deletes the unfinished copy.
        if tell(done.max(0) as u64) { PROGRESS_CONTINUE } else { PROGRESS_CANCEL }
    }
    let mut tell = tell;
    let to = long(to);
    unsafe {
        CopyFileExW(&long(from), &to, Some(step), Some((&raw mut tell).cast()), None, COPYFILE_FLAGS(0)).map_err(|e| std::io::Error::other(super::text(e)))?;
        // Without OneDrive's marks: read-only, hidden, system and archive remain.
        let now = windows::Win32::Storage::FileSystem::GetFileAttributesW(&to);
        if now != u32::MAX && now & !0x27 != 0 {
            let _ = SetFileAttributesW(&to, FILE_FLAGS_AND_ATTRIBUTES(if now & 0x27 == 0 { 0x80 } else { now & 0x27 }));
        }
    }
    Ok(())
}

pub fn give_back(o: OneDrive) -> Res<()> {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    // Sleep would cut the download.
    unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
    let r = crate::onedrive::bring_back(o, copier, switch);
    unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    r
}
fn switch(moved: &[Folder]) -> Res<()> {
    let roots = roots();
    let mut errors = vec![];
    let mut set = |id: &str, guid: &windows::core::GUID, to: &Path| {
        let r = unsafe { SHSetKnownFolderPath(guid, 0, None, &HSTRING::from(to)) }.map_err(text);
        // Some programs hold on to the place; then Windows says yes but does nothing.
        match r {
            Err(e) => errors.push(format!("{id}: {e}")),
            Ok(()) if place(guid, KF_FLAG_DEFAULT).is_some_and(|p| in_onedrive(&p, &roots)) => errors.push(format!("{id}: Windows kept the old place")),
            Ok(()) => {}
        }
    };
    // Where the inner ones lie, before their parent moves.
    let inner: Vec<_> = FOLDERS.iter().filter_map(|(id, guid)| {
        let at = place(guid, KF_FLAG_DEFAULT)?;
        moved.iter().find_map(|f| inside(&at, &f.from).map(|rest| (*id, *guid, f.to.join(rest))))
    }).collect();
    for f in moved {
        if let Some((_, guid)) = FOLDERS.iter().find(|x| x.0 == f.id) {
            set(f.id, guid, &f.to);
        }
    }
    for (id, guid, to) in inner {
        // Most follow their parent by themselves.
        if to.is_dir() && place(guid, KF_FLAG_DEFAULT).is_some_and(|p| in_onedrive(&p, &roots)) {
            set(id, guid, &to);
        }
    }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    if errors.is_empty() { Ok(()) } else { Err(errors.join("; ")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_and_a_copy() {
        assert_eq!(inside(Path::new(r"C:\Users\a\OneDrive\Plocha"), Path::new(r"c:\users\A\onedrive")), Some("Plocha".into()));
        assert_eq!(inside(Path::new(r"C:\Users\a\OneDrive2\x"), Path::new(r"C:\Users\a\OneDrive")), None);
        assert_eq!(inside(Path::new(r"C:\a"), Path::new(r"C:\a")), None);
        let dir = std::env::temp_dir().join(format!("ultra-copy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a"), dir.join("b"));
        std::fs::write(&a, vec![7; 300_000]).unwrap();
        let mut done = 0;
        copier(&a, &b, &mut |n| { done = n; true }).unwrap();
        assert_eq!(std::fs::read(&b).unwrap().len(), 300_000);
        assert_eq!(std::fs::metadata(&a).unwrap().modified().unwrap(), std::fs::metadata(&b).unwrap().modified().unwrap());
        assert!(free(&dir.join("not/yet")).unwrap() > 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Changes the place of the Desktop of the account, so only for a throwaway Windows or Wine.
    /// Wine has no `SHSetKnownFolderPath`, so what comes after the copying is not tested.
    #[test]
    fn finds_a_folder_in_onedrive() {
        if std::env::var_os("ULTRA_OPTIMIZE_REAL").is_none() {
            return;
        }
        let _turn = crate::onedrive::TURN.lock();
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let home = place(&FOLDERID_Desktop, KF_FLAG_DEFAULT_PATH).unwrap();
        let cloud = home.parent().unwrap().join("OneDrive");
        std::fs::create_dir_all(cloud.join("Plocha")).unwrap();
        std::fs::write(cloud.join(r"Plocha\from the cloud.txt"), "x").unwrap();
        CURRENT_USER.create(r"Software\Microsoft\OneDrive\Accounts\Personal").unwrap().set_string("UserFolder", cloud.to_str().unwrap()).unwrap();
        assert!(folders().folders.is_empty());
        let shell = CURRENT_USER.create(r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders").unwrap();
        let before = shell.get_value("Desktop").unwrap();
        shell.set_string("Desktop", cloud.join("Plocha").to_str().unwrap()).unwrap();
        let o = crate::onedrive();
        shell.set_value("Desktop", &before).unwrap();
        let o = o.unwrap();
        assert_eq!((o.folders.len(), o.folders[0].id, o.folders[0].files, &o.folders[0].to), (1, "desktop", 1, &home));
        crate::onedrive::bring_back(o, copier, |_| Ok(())).unwrap();
        assert!(home.join("from the cloud.txt").is_file() && cloud.join(r"Plocha\from the cloud.txt").is_file());
        std::fs::remove_file(home.join("from the cloud.txt")).unwrap();
        std::fs::remove_dir_all(cloud).unwrap();
        CURRENT_USER.remove_tree(r"Software\Microsoft\OneDrive\Accounts\Personal").unwrap();
    }
}
