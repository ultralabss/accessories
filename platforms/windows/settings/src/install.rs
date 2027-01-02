//! Looking for new versions in the background and putting one in place of this one:
//!
//! - `--update --background` waits, asks once a day and tells the user; ends where updates are off
//! - `--update --now` asks once
//! - `--update --install` closes all parts, changes the file and starts the new version. If that one crashes at once,
//!   the old one comes back.
//!
//! No part is ever ended by force. What does not close, or still copies files, stops the installation instead.
use crate::{older::{self, Process}, os, settings, update::{self, hash, keep}};
use std::{fs, path::{Path, PathBuf}, thread::sleep, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use windows::{
    core::{w, BOOL, PCWSTR},
    Win32::{
        Foundation::*,
        System::{DataExchange::COPYDATASTRUCT, Threading::*},
        UI::WindowsAndMessaging::*,
    },
};

/// Set to make the one in the background end.
const STOP: PCWSTR = w!(r"Local\UltraAccessories.Update.Stop");
/// Held by the one in the background.
const WATCH: PCWSTR = w!(r"Local\UltraAccessories.Update.Watch");
/// A look at it (`working`) holds it for an instant too, so whoever wants it waits a little.
/// Held while something is asked, downloaded or installed.
pub const WORK: PCWSTR = w!(r"Local\UltraAccessories.Update.Work");
/// The start of Windows is busy enough.
const FIRST: Duration = Duration::from_secs(if cfg!(debug_assertions) { 15 } else { 120 });
/// Between two looks at the clock. The computer may have slept in the meantime.
const PAUSE: Duration = Duration::from_secs(1800);
const DAY: u64 = 22 * 3600;
/// How long the new version is watched for a crash.
const TRIAL: Duration = Duration::from_secs(12);

pub struct Held(HANDLE);
impl Held {
    pub fn take(name: PCWSTR, wait: Duration) -> Option<Held> {
        let h = unsafe { CreateMutexW(None, false, name) }.ok()?;
        let r = unsafe { WaitForSingleObject(h, wait.as_millis() as u32) };
        // Abandoned: the one before crashed.
        if r == WAIT_OBJECT_0 || r == WAIT_ABANDONED {
            return Some(Held(h));
        }
        let _ = unsafe { CloseHandle(h) };
        None
    }
}
impl Drop for Held {
    fn drop(&mut self) {
        let _ = unsafe { ReleaseMutex(self.0) };
        let _ = unsafe { CloseHandle(self.0) };
    }
}
fn event() -> Option<HANDLE> {
    unsafe { CreateEventW(None, true, false, STOP) }.ok()
}
/// Ends the one in the background, which also gives up a download; it goes on another time.
pub fn stop() {
    unsafe {
        if let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, STOP) {
            let _ = SetEvent(e);
            let _ = CloseHandle(e);
        }
    }
}
pub fn working() -> bool {
    Held::take(WORK, Duration::ZERO).is_none()
}

/// A note in the island: a title and a line. False if it could not be shown now.
fn say(title: &str, line: &str) -> bool {
    let u: Vec<u16> = format!("{title}\n{line}").encode_utf16().collect();
    unsafe {
        let Ok(h) = FindWindowW(w!("UltraIslandInput"), None) else { return false };
        let d = COPYDATASTRUCT { dwData: 0x5504, cbData: (u.len() * 2) as u32, lpData: u.as_ptr() as _ };
        let mut r = 0;
        SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&d as *const _ as isize), SMTO_ABORTIFHUNG, 800, Some(&mut r));
        r == 1
    }
}
/// `53.0.0` is version 53 to people.
fn plain(v: &str) -> &str {
    v.strip_suffix(".0.0").unwrap_or(v)
}
fn tell() {
    let Some((r, _)) = update::waiting() else { return };
    if update::note(&update::dir()).told == r.version {
        return;
    }
    let v = plain(&r.version);
    let said = if os::slovak() { say(&format!("Verzia {v} je pripravená"), "Nainštaluješ ju v nastaveniach, O aplikácii") } else { say(&format!("Version {v} is ready"), "Install it in Settings, About") };
    if said {
        keep(&update::dir(), |n| n.told = r.version);
    }
}

pub fn main(args: &[String]) {
    match args.first().map(String::as_str) {
        Some("--background") => background(),
        Some("--now") => {
            if let Some(_work) = Held::take(WORK, Duration::from_millis(500)) {
                update::look(&fetch, &|| true);
            }
        }
        Some("--install") => {
            let Some(_work) = Held::take(WORK, Duration::from_secs(5)) else { return };
            let r = install();
            keep(&update::dir(), |n| n.fault = r.err().unwrap_or_default().into());
        }
        _ => {}
    }
}
/// The download the dictation uses: encrypted, follows GitHub's redirection, goes on from a byte.
fn fetch(url: &str, from: u64, sink: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), String> {
    ultra_dictate::fetch::get(url, from, sink)
}

fn background() {
    // The one of an older version makes way.
    let Some(_watch) = Held::take(WATCH, Duration::ZERO).or_else(|| {
        stop();
        Held::take(WATCH, Duration::from_secs(40))
    }) else { return };
    let Some(stop) = event() else { return };
    let _ = unsafe { ResetEvent(stop) };
    let over = |wait: Duration| unsafe { WaitForSingleObject(stop, wait.as_millis() as u32) } != WAIT_TIMEOUT;
    let mut wait = FIRST;
    while !over(wait) {
        wait = PAUSE;
        if let Ok(me) = std::env::current_exe() {
            // This version has run well for a while.
            let _ = fs::remove_file(old(&me));
            let _ = fs::remove_file(bad(&me));
        }
        if !settings::on("updates") || !update::possible() {
            return;
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs());
        // Also when the clock was set back.
        if now.abs_diff(update::note(&update::dir()).checked) > DAY {
            if let Some(_work) = Held::take(WORK, Duration::from_millis(500)) {
                update::look(&fetch, &|| !over(Duration::ZERO));
            }
        }
        tell();
    }
}

/// Beside what is downloaded; without paths of the user's files.
fn log(s: &str) {
    use std::io::Write;
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(update::dir().join("update.log")) {
        let _ = writeln!(f, "{} {s}", env!("CARGO_PKG_VERSION"));
    }
}
pub fn old(me: &Path) -> PathBuf {
    me.with_extension("old.exe")
}
pub fn bad(me: &Path) -> PathBuf {
    me.with_extension("bad.exe")
}
fn same(a: &str, b: &Path) -> bool {
    a.eq_ignore_ascii_case(b.to_string_lossy().trim_start_matches(r"\\?\"))
}
/// The other processes of this file. The service of the VPN runs from a copy and stays.
pub fn parts(exe: &Path) -> Vec<(u32, Process)> {
    let me = std::process::id();
    older::all().into_iter().filter(|(pid, _, name)| *pid != me && name.to_lowercase().ends_with(".exe")).filter_map(|(pid, _, _)| Process::open(pid).filter(|p| same(&p.exe(), exe)).map(|p| (pid, p))).collect()
}
/// Files are being copied, unpacked or sent.
pub fn busy(all: &[(u32, Process)]) -> bool {
    let carry: Vec<_> = all.iter().filter(|(_, p)| p.command().is_some_and(|c| older::runs(&c, &["--files", "--drop", "--archive", "--empty-bin"]))).collect();
    let before: Vec<_> = carry.iter().map(|(_, p)| p.work()).collect();
    if carry.is_empty() {
        return false;
    }
    sleep(Duration::from_secs(2));
    carry.iter().zip(before).any(|((_, p), b)| !p.ended(0) && matches!((b, p.work()), (Some(b), Some(n)) if n.0.saturating_sub(b.0) > 256 << 10))
}

unsafe extern "system" fn shut(h: HWND, to: LPARAM) -> BOOL {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if IsWindowVisible(h).as_bool() && (*(to.0 as *const Vec<u32>)).contains(&pid) {
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    true.into()
}
/// Asks all parts to end. The bar and the others put back what they changed in Windows first.
pub fn close(exe: &Path, wait: Duration) -> bool {
    stop();
    let _ = os::stop();
    os::close_parts();
    os::close_settings();
    let (start, mut asked) = (Instant::now(), false);
    loop {
        let left = parts(exe);
        if left.is_empty() {
            return true;
        }
        if start.elapsed() > wait {
            for (_, p) in &left {
                log(&format!("still open: {}", p.command().unwrap_or_default().rsplit(".exe").next().unwrap_or_default().split_whitespace().find(|a| a.starts_with("--")).unwrap_or("?")));
            }
            return false;
        }
        // What has only a window of its own: files, pictures, the task manager.
        if !asked && start.elapsed() > Duration::from_millis(1200) {
            asked = true;
            let pids: Vec<u32> = left.iter().map(|p| p.0).collect();
            let _ = unsafe { EnumWindows(Some(shut), LPARAM(&pids as *const _ as isize)) };
        }
        sleep(Duration::from_millis(150));
    }
}
pub fn run(exe: &Path, how: &str) -> std::io::Result<std::process::Child> {
    std::process::Command::new(exe).arg(how).spawn()
}
/// A scanner may hold a new file for a moment.
pub fn patient(f: impl Fn() -> std::io::Result<()>) -> std::io::Result<()> {
    let start = Instant::now();
    loop {
        match f() {
            Err(_) if start.elapsed() < Duration::from_secs(5) => sleep(Duration::from_millis(200)),
            r => return r,
        }
    }
}

fn install() -> Result<(), &'static str> {
    let disk = |e: std::io::Error| {
        log(&e.to_string());
        "disk"
    };
    let (r, file) = update::waiting().ok_or("changed")?;
    let me = std::env::current_exe().map_err(disk)?;
    let to = update::target(&me, env!("CARGO_PKG_VERSION"), &r.version);
    let new = to.with_extension("new");
    fs::create_dir_all(to.parent().ok_or("disk")?).map_err(disk)?;
    // Copied beside its place before anything closes: that fails where we may not write or no room is left.
    fs::copy(&file, &new).and_then(|_| fs::OpenOptions::new().write(true).open(&new)?.sync_all()).map_err(disk)?;
    // The copy is checked, not what it was made from.
    let sound = hash(&new).map_err(disk)? == r.sha256;
    if !sound || busy(&parts(&me)) {
        let _ = fs::remove_file(&new);
        if !sound {
            let _ = fs::remove_file(&file);
        }
        return Err(if sound { "busy" } else { "changed" });
    }
    if !close(&me, Duration::from_secs(20)) {
        let _ = fs::remove_file(&new);
        let _ = run(&me, "--resume");
        return Err("open");
    }
    let place = to == me;
    let swap = || -> std::io::Result<()> {
        if place {
            let _ = fs::remove_file(old(&me));
            // A running program can be renamed, not replaced.
            patient(|| fs::rename(&me, old(&me)))?;
        }
        patient(|| fs::rename(&new, &to)).inspect_err(|_| {
            if place {
                let _ = fs::rename(old(&me), &me);
            }
        })
    };
    if let Err(e) = swap() {
        let _ = fs::remove_file(&new);
        let _ = run(&me, "--resume");
        return Err(disk(e));
    }
    let trial = Instant::now();
    let crashed = match run(&to, "--updated") {
        Err(_) => true,
        Ok(mut c) => loop {
            match c.try_wait() {
                Ok(Some(s)) => break !s.success(),
                _ if trial.elapsed() > TRIAL => break false,
                _ => sleep(Duration::from_millis(200)),
            }
        },
    };
    if !crashed {
        let _ = fs::remove_file(&file);
        return Ok(());
    }
    // Its other parts may run although the first one does not.
    close(&to, Duration::from_secs(10));
    keep(&update::dir(), |n| n.failed = r.version.clone());
    if place {
        let _ = fs::remove_file(bad(&me));
        patient(|| fs::rename(&to, bad(&me))).and_then(|()| patient(|| fs::rename(old(&me), &me))).map_err(disk)?;
    }
    let _ = run(&me, "--resume");
    Ok(())
}
