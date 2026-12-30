//! Takes archives out of themselves once they are downloaded, and puts them into the bin after that if the user wants.
use crate::{downloads::{Downloads, File}, log};
use std::{
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Arc,
    },
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use ultra_archive::{
    name,
    worker::{ask, Job},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::{Com::*, DataExchange::COPYDATASTRUCT, Threading::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

pub struct Unzip {
    bin: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    wake: isize,
    thread: Option<JoinHandle<()>>,
}
impl Unzip {
    pub fn start(bin: bool) -> Unzip {
        let (bin, stop) = (Arc::new(AtomicBool::new(bin)), Arc::new(AtomicBool::new(false)));
        let wake = unsafe { CreateEventW(None, true, false, None) }.unwrap_or_default().0 as isize;
        let (b, s) = (bin.clone(), stop.clone());
        let thread = std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            while !s.load(SeqCst) {
                if let Err(e) = watch(&b, &s, HANDLE(wake as _)) {
                    log(&format!("downloads: {e}"));
                    // The folder is on a drive that is gone, perhaps.
                    unsafe { WaitForSingleObject(HANDLE(wake as _), 60_000) };
                }
            }
        });
        Unzip { bin, stop, wake, thread: Some(thread) }
    }
    pub fn bin(&self, on: bool) {
        self.bin.store(on, SeqCst);
    }
}
impl Drop for Unzip {
    fn drop(&mut self) {
        self.stop.store(true, SeqCst);
        unsafe {
            let _ = SetEvent(HANDLE(self.wake as _));
            // The bin may be asking the user something; then it is left to itself.
            if let Some(t) = self.thread.take() {
                for _ in 0..40 {
                    if t.is_finished() {
                        let _ = CloseHandle(HANDLE(self.wake as _));
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        }
    }
}

fn folder() -> Result<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None)?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as _));
        Ok(s?.into())
    }
}
fn ms(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}
fn files(dir: &Path) -> Result<Vec<File>> {
    Ok(std::fs::read_dir(dir)?
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok().filter(|m| m.is_file())?;
            Some(File { name: e.file_name().into_string().ok()?, size: m.len(), time: ms(m.modified().ok()?) })
        })
        .collect())
}
/// The mark Windows and browsers put on what comes from the internet.
fn from_web(p: &Path) -> bool {
    let mut s = p.as_os_str().to_owned();
    s.push(":Zone.Identifier");
    std::fs::read(s).is_ok_and(|b| {
        let t = String::from_utf8_lossy(&b).replace(' ', "");
        t.contains("ZoneId=3") || t.contains("ZoneId=4")
    })
}
/// Nobody writes to it any more.
fn free(p: &Path) -> bool {
    std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0).open(p).is_ok()
}

fn watch(bin: &AtomicBool, stop: &Arc<AtomicBool>, wake: HANDLE) -> Result<()> {
    let dir = folder()?;
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    // First the notice, then the list, so nothing falls between.
    let change = unsafe { FindFirstChangeNotificationW(PCWSTR(wide.as_ptr()), false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE)? };
    struct End(HANDLE);
    impl Drop for End {
        fn drop(&mut self) {
            let _ = unsafe { FindCloseChangeNotification(self.0) };
        }
    }
    let _end = End(change);
    let mut d = Downloads::new(&files(&dir)?);
    loop {
        let wait = if d.waits(Instant::now()) { 700 } else { INFINITE };
        let r = unsafe { WaitForMultipleObjects(&[wake, change], false, wait) };
        if r == WAIT_FAILED {
            return Err(Error::from_thread());
        }
        if stop.load(SeqCst) {
            return Ok(());
        }
        if r.0 == WAIT_OBJECT_0.0 + 1 {
            unsafe { FindNextChangeNotification(change)? };
        }
        let now = Instant::now();
        for n in d.look(&files(&dir)?, now, ms(SystemTime::now()), name::known, |n| from_web(&dir.join(n))) {
            // Another part of the same archive may have been first.
            if !d.has(&n) {
                continue;
            }
            one(&dir, &n, &mut d, bin, stop);
            if stop.load(SeqCst) {
                return Ok(());
            }
        }
        // A download writes all the time; once in a while is enough to look.
        unsafe { WaitForSingleObject(wake, 500) };
    }
}

fn work(job: Job, stop: &AtomicBool) -> std::result::Result<serde_json::Value, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    ask(Command::new(exe).arg("--archive"), &job, true, &|| stop.load(SeqCst), &mut |_, _| {})
}
fn paths(v: serde_json::Value) -> Vec<PathBuf> {
    serde_json::from_value(v).unwrap_or_default()
}
fn one(dir: &Path, n: &str, d: &mut Downloads, bin: &AtomicBool, stop: &AtomicBool) {
    let path = dir.join(n);
    if !path.exists() || !free(&path) {
        return;
    }
    let own = |l: &[PathBuf]| l.iter().filter_map(|p| Some(p.file_name()?.to_str()?.to_string())).collect::<Vec<_>>();
    let parts = work(Job::Set { path: path.clone() }, stop).map(paths);
    let now = Instant::now();
    if let Ok(l) = &parts {
        // Someone still writes: it comes again with the next look.
        if own(l).iter().any(|p| d.moving(p, now)) || !l.iter().all(|p| free(p)) {
            return;
        }
    }
    let r = parts.and_then(|l| {
        let new = paths(work(Job::Unpack { path: path.clone(), to: dir.into(), password: String::new(), only: None }, stop)?);
        Ok((l, new))
    });
    match r {
        Ok((l, new)) => {
            d.finish(&own(&l));
            log(&format!("downloads: {} part(s) taken out", l.len()));
            say(["Rozbalené", "Extracted"], &own(&new).join(", "));
            if bin.load(SeqCst) {
                if let Err(e) = trash(&l) {
                    log(&format!("downloads: the bin: {e}"));
                }
            }
        }
        Err(e) if e == "stopped" => {}
        Err(e) if e.starts_with("missing") => d.missing(n, now),
        Err(e) if e.starts_with("held") => {}
        Err(e) => {
            // Its other parts would say the same.
            let l = name::set(&path).map_or(vec![n.to_string()], |s| own(&s.files));
            d.finish(&l);
            log(&format!("downloads: {}", e.split('|').next().unwrap_or_default()));
            say(
                match e.as_str() {
                    "password" | "wrong" => ["Archív je zamknutý heslom", "The archive needs a password"],
                    "space" => ["Na rozbalenie nie je miesto", "No space to extract"],
                    _ => ["Archív sa nedá rozbaliť", "Could not extract"],
                },
                n,
            );
        }
    }
}

/// Like Delete in File Explorer. Drives without a bin are left alone, or the archive would be gone for good.
fn trash(l: &[PathBuf]) -> Result<()> {
    unsafe {
        let root: Vec<u16> = l.first().map(|p| p.components().take(2).collect::<PathBuf>()).unwrap_or_default().as_os_str().encode_wide().chain([0]).collect();
        if GetDriveTypeW(PCWSTR(root.as_ptr())) != 3 {
            return Ok(());
        }
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        // Windows still warns when something is too large for the bin.
        op.SetOperationFlags(FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING | FOF_NOCONFIRMATION | FOF_SILENT)?;
        for p in l {
            let i: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(p.as_path()), None)?;
            op.DeleteItem(&i, None)?;
        }
        op.PerformOperations()
    }
}

/// A note in the island: a title and a line below it. Nothing where there is no island, or a game is on.
fn say(title: [&str; 2], line: &str) {
    let s = std::fs::read_to_string(crate::data_dir().join("island.cfg")).unwrap_or_default();
    let lang = s.lines().filter_map(|l| l.split_once('=')).filter(|l| l.0.trim() == "lang").map(|l| l.1.trim().to_string()).next_back().filter(|l| l != "auto").unwrap_or_else(|| {
        let mut b = [0u16; 85];
        let n = unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut b) };
        String::from_utf16_lossy(&b[..(n - 1).max(0) as usize])
    });
    let u: Vec<u16> = format!("{}\n{line}", title[usize::from(!lang.starts_with("sk"))]).encode_utf16().collect();
    unsafe {
        let Ok(h) = FindWindowW(w!("UltraIslandInput"), None) else { return };
        let d = COPYDATASTRUCT { dwData: 0x5504, cbData: (u.len() * 2) as u32, lpData: u.as_ptr() as _ };
        SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&d as *const _ as isize), SMTO_ABORTIFHUNG, 800, None);
    }
}
