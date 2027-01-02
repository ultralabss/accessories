//! "Do not disturb" of Windows and the programs it lets through.
//!
//! Windows has no documented way to switch it. Its own bell uses the server `QuietHoursSettings`, and so do we; seen working
//! by others on Windows 11 up to build 26300. Should it go one day, `Quiet::works` is false and the rest of a mode goes on.
//! What was set before is noted in a file first, so that it comes back even after a crash.
#![allow(non_snake_case)]
use super::file;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    ffi::c_void,
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        mpsc::{channel, RecvTimeoutError, Sender},
        Arc,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{Foundation::*, System::Com::*, UI::WindowsAndMessaging::*},
};
use windows_registry::CURRENT_USER;

const SERVER: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);
const OPEN: &str = "Microsoft.QuietHoursProfile.Unrestricted";
const PRIORITY: &str = "Microsoft.QuietHoursProfile.PriorityOnly";
/// Programs that have ever sent a notification.
const SENDERS: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const NOTE: &str = "modes.quiet.json";

#[interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
unsafe trait ISettings: IUnknown {
    unsafe fn get_UserSelectedProfile(&self, id: *mut PWSTR) -> HRESULT;
    unsafe fn put_UserSelectedProfile(&self, id: PCWSTR) -> HRESULT;
    unsafe fn GetProfile(&self, id: PCWSTR, out: *mut *mut c_void) -> HRESULT;
}
#[interface("e813fe81-62b6-417d-b951-9d2e08486ac1")]
unsafe trait IProfile: IUnknown {
    unsafe fn get_DisplayName(&self, v: *mut PWSTR) -> HRESULT;
    unsafe fn get_ProfileId(&self, v: *mut PWSTR) -> HRESULT;
    unsafe fn GetSetting(&self, n: i32, v: *mut i32) -> HRESULT;
    unsafe fn PutSetting(&self, n: i32, v: i32) -> HRESULT;
    unsafe fn get_IsCustomizable(&self, v: *mut BOOL) -> HRESULT;
    unsafe fn GetAllowedContacts(&self, n: *mut u32, v: *mut *mut PWSTR) -> HRESULT;
    unsafe fn AddAllowedContact(&self, v: PCWSTR) -> HRESULT;
    unsafe fn RemoveAllowedContact(&self, v: PCWSTR) -> HRESULT;
    unsafe fn GetAllowedApps(&self, n: *mut u32, v: *mut *mut PWSTR) -> HRESULT;
    unsafe fn AddAllowedApp(&self, v: PCWSTR) -> HRESULT;
    unsafe fn RemoveAllowedApp(&self, v: PCWSTR) -> HRESULT;
}

fn taken(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as _)) };
    s
}
/// Tells the test where it is, as a call may never come back.
fn trace(_s: &str) {
    #[cfg(test)]
    eprintln!("{:?} {_s}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() % 1_000_000);
}
struct Bell(ISettings);
impl Bell {
    fn open() -> Result<Bell> {
        trace("open");
        unsafe { CoCreateInstance(&SERVER, None, CLSCTX_LOCAL_SERVER) }.map(Bell)
    }
    fn profile(&self) -> Result<String> {
        let mut p = PWSTR::null();
        trace("get");
        unsafe { self.0.get_UserSelectedProfile(&mut p) }.ok()?;
        Ok(taken(p))
    }
    fn priority(&self) -> Result<IProfile> {
        let mut p = std::ptr::null_mut();
        trace("list");
        unsafe { self.0.GetProfile(PCWSTR(HSTRING::from(PRIORITY).as_ptr()), &mut p) }.ok()?;
        if p.is_null() { Err(E_POINTER.into()) } else { Ok(unsafe { IProfile::from_raw(p) }) }
    }
}
fn allowed(p: &IProfile) -> Result<BTreeSet<String>> {
    let (mut n, mut list) = (0u32, std::ptr::null_mut::<PWSTR>());
    unsafe { p.GetAllowedApps(&mut n, &mut list) }.ok()?;
    if list.is_null() {
        return Ok(BTreeSet::new());
    }
    let v = (0..n as usize).map(|i| taken(unsafe { *list.add(i) })).filter(|s| !s.is_empty()).collect();
    unsafe { CoTaskMemFree(Some(list as _)) };
    Ok(v)
}
/// The server of Windows is quick to fall over when one order follows another (seen on a real Windows: a new list, then the
/// profile at once). It comes back with the next connection, so every try has its own and a little more time.
fn tries<T>(mut f: impl FnMut() -> Result<T>) -> Result<T> {
    let mut r = f();
    for n in 1..4 {
        if r.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(250 * n));
        r = f();
    }
    r
}
/// Lets it get over the order before.
fn rest() {
    std::thread::sleep(Duration::from_millis(250));
}
fn choose(id: &str) -> Result<()> {
    tries(|| {
        if Bell::open()?.profile()? != id {
            trace("put");
            unsafe { Bell::open()?.0.put_UserSelectedProfile(PCWSTR(HSTRING::from(id).as_ptr())) }.ok()?;
            rest();
            if Bell::open()?.profile()? != id {
                return Err(E_FAIL.into());
            }
        }
        Ok(())
    })
}
/// Changes only what differs. One program Windows does not take must not stop the others.
fn allow(want: &BTreeSet<String>) -> Result<()> {
    let same = |a: &str, all: &BTreeSet<String>| all.iter().any(|b| a.eq_ignore_ascii_case(b));
    let differ = |now: &BTreeSet<String>| (now.iter().filter(|a| !same(a, want)).cloned().collect::<Vec<_>>(), want.iter().filter(|a| !same(a, now)).cloned().collect::<Vec<_>>());
    let mut left = 0;
    for _ in 0..3 {
        let p = tries(|| Bell::open()?.priority())?;
        let (out, new) = differ(&allowed(&p)?);
        left = out.len() + new.len();
        if left == 0 {
            return Ok(());
        }
        for a in &out {
            trace("remove");
            let _ = unsafe { p.RemoveAllowedApp(PCWSTR(HSTRING::from(a).as_ptr())) };
        }
        for a in &new {
            trace("add");
            let _ = unsafe { p.AddAllowedApp(PCWSTR(HSTRING::from(a).as_ptr())) };
        }
        rest();
    }
    let (out, new) = differ(&tries(|| allowed(&Bell::open()?.priority()?))?);
    if out.len() + new.len() > 0 {
        crate::log(&format!("modes: {} of {left} programs were not taken into the list", out.len() + new.len()));
    }
    Ok(())
}
#[cfg(test)]
/// How strict Windows is now: 0 lets everything through. Only read, and `None` where it cannot be.
fn level() -> Option<u32> {
    type F = unsafe extern "system" fn(*const u64, *const c_void, *const c_void, *mut u32, *mut c_void, *mut u32) -> NTSTATUS;
    /// `WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED`
    const NAME: u64 = 0x0d83063ea3bf1c75;
    use windows::Win32::System::LibraryLoader::*;
    unsafe {
        let f: F = std::mem::transmute(GetProcAddress(GetModuleHandleW(w!("ntdll.dll")).ok()?, s!("NtQueryWnfStateData"))?);
        let (mut stamp, mut v, mut n) = (0u32, 0u32, 4u32);
        (f(&NAME, std::ptr::null(), std::ptr::null(), &mut stamp, &mut v as *mut _ as _, &mut n).is_ok() && n == 4).then_some(v)
    }
}

/// Who comes through.
#[derive(Clone, PartialEq, Debug)]
pub enum Who {
    Only(Vec<String>),
    /// All who are known but these.
    Except(Vec<String>),
}
impl Who {
    fn list(&self) -> BTreeSet<String> {
        match self {
            Who::Only(v) => v.iter().cloned().collect(),
            Who::Except(v) => {
                let all = CURRENT_USER.open(SENDERS).ok().and_then(|k| Some(k.keys().ok()?.collect::<Vec<_>>())).unwrap_or_default();
                all.into_iter().filter(|a| !v.iter().any(|b| a.eq_ignore_ascii_case(b))).collect()
            }
        }
    }
}

/// How it was before us.
#[derive(Serialize, Deserialize)]
struct Before {
    profile: String,
    /// `None` when the list could not be read, so it was not changed.
    apps: Option<BTreeSet<String>>,
}

enum Cmd {
    Set(Option<Who>),
    End,
}
pub struct Quiet {
    tx: Sender<Cmd>,
    thread: Option<JoinHandle<()>>,
    works: Arc<AtomicBool>,
}

/// One step of the worker: brings Windows to `want`.
fn bring(want: &Option<Who>) -> Result<()> {
    let note: Option<Before> = file::read(NOTE).and_then(|s| serde_json::from_str(&s).ok());
    match want {
        None => {
            let Some(b) = note else { return Ok(()) };
            // First quiet ends, so that changing the list lets nothing through too early or too late.
            if tries(|| Bell::open()?.profile())? == PRIORITY && b.profile != PRIORITY {
                choose(&b.profile)?;
            }
            if let Some(a) = &b.apps {
                allow(a)?;
            }
            file::remove(NOTE);
        }
        Some(who) => {
            let now = tries(|| Bell::open()?.profile())?;
            let list = tries(|| allowed(&Bell::open()?.priority()?));
            let before = note.unwrap_or_else(|| Before { profile: now.clone(), apps: list.as_ref().ok().cloned() });
            file::write(NOTE, &serde_json::to_string(&before).unwrap_or_default()).map_err(|_| Error::from(E_ACCESSDENIED))?;
            match &list {
                Ok(_) if before.apps.is_some() => allow(&who.list())?,
                Ok(_) => {}
                Err(e) => crate::log(&format!("modes: list of programs: {e}")),
            }
            if now != PRIORITY {
                choose(PRIORITY)?;
            }
        }
    }
    Ok(())
}

impl Quiet {
    /// Puts right what a crash has left. When the user switches it off in Windows, `owner` gets `message`.
    pub fn start(owner: HWND, message: u32) -> Quiet {
        let (tx, rx) = channel();
        let works = Arc::new(AtomicBool::new(true));
        let (ok, owner) = (works.clone(), owner.0 as isize);
        let thread = std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
            let mut want: Option<Who> = None;
            // Done, so a change from now on is somebody else's.
            let mut done = false;
            let mut fails = 0;
            let mut renew = Instant::now();
            loop {
                let wait = if want.is_some() || fails == 1 { Duration::from_secs(5) } else { Duration::from_secs(86_400) };
                let mut end = false;
                match rx.recv_timeout(wait) {
                    Ok(Cmd::Set(w)) => {
                        // Changes that came meanwhile replace each other.
                        want = w;
                        while let Ok(c) = rx.try_recv() {
                            match c {
                                Cmd::Set(w) => want = w,
                                Cmd::End => end = true,
                            }
                        }
                        (done, fails) = (false, 0);
                    }
                    Ok(Cmd::End) | Err(RecvTimeoutError::Disconnected) => end = true,
                    Err(RecvTimeoutError::Timeout) => {}
                }
                if end {
                    (want, done) = (None, false);
                }
                if done && want.is_some() {
                    if Bell::open().and_then(|b| b.profile()).is_ok_and(|p| p == OPEN) {
                        crate::log("modes: switched off in Windows");
                        // The list of programs still has to come back.
                        (want, done) = (None, false);
                        let _ = unsafe { PostMessageW(Some(HWND(owner as _)), message, WPARAM(0), LPARAM(0)) };
                    } else if renew.elapsed() < Duration::from_secs(60) || matches!(want, Some(Who::Only(_))) {
                        // A program that sends its first notification is let through within a minute.
                        continue;
                    }
                }
                // Two rounds of tries are enough; then Windows is left alone until the next order of the user.
                if fails < 2 && (!done || want.is_some()) || end {
                    renew = Instant::now();
                    match bring(&want) {
                        Ok(()) => (done, fails) = (true, 0),
                        Err(e) => {
                            fails += 1;
                            if fails == 1 {
                                crate::log(&format!("modes: do not disturb: {e}"));
                            }
                        }
                    }
                    if want.is_some() {
                        ok.store(fails == 0, SeqCst);
                    }
                }
                if end {
                    return;
                }
            }
        });
        Quiet { tx, thread: Some(thread), works }
    }
    pub fn set(&self, who: Option<Who>) {
        let _ = self.tx.send(Cmd::Set(who));
    }
    /// False when Windows refused the last time.
    pub fn works(&self) -> bool {
        self.works.load(SeqCst)
    }
    /// Gives Windows back what it had, but does not wait forever for it.
    pub fn stop(mut self) {
        let _ = self.tx.send(Cmd::End);
        let t = Instant::now();
        while self.thread.as_ref().is_some_and(|h| !h.is_finished()) && t.elapsed() < Duration::from_secs(4) {
            std::thread::sleep(Duration::from_millis(20));
        }
        drop(self.thread.take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a real Windows only: `cargo test -- --ignored quiet`. Everything is put back.
    #[test]
    #[ignore]
    fn there_and_back() {
        let _ = unsafe { CoInitializeEx(None, if std::env::var_os("ULTRA_MTA").is_some() { COINIT_MULTITHREADED } else { COINIT_APARTMENTTHREADED }) };
        let now = || tries(|| { let b = Bell::open()?; Ok((b.profile()?, allowed(&b.priority()?)?)) }).unwrap();
        let app = "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".to_string();
        // Something to bring back.
        allow(&BTreeSet::from(["Microsoft.WindowsAlarms_8wekyb3d8bbwe!App".to_string()])).unwrap();
        let before = now();
        println!("before: {before:?} {:?}", level());
        // A few times, as it does not fail every time.
        for _ in 0..4 {
            bring(&Some(Who::Only(vec![app.clone()]))).unwrap();
            println!("on: {:?} {:?}", now(), level());
            assert_eq!(now(), (PRIORITY.to_string(), BTreeSet::from([app.clone()])));
            assert_ne!(level(), Some(0));
            bring(&Some(Who::Except(vec![]))).unwrap();
            println!("all but none: {:?}", now());
            bring(&None).unwrap();
            println!("off: {:?} {:?}", now(), level());
            assert_eq!(now(), before);
        }
    }

    /// Measures how quickly Windows takes changes of the list, from slow to quick.
    #[test]
    #[ignore]
    fn pace() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let apps: Vec<HSTRING> = ["ScreenSketch", "WindowsAlarms", "WindowsCalculator", "Paint", "WindowsNotepad"].iter().map(|a| HSTRING::from(format!("Microsoft.{a}_8wekyb3d8bbwe!App"))).collect();
        for ms in [800, 300, 100, 30, 10, 0] {
            let t = Instant::now();
            let r = (|| {
                let b = Bell::open()?;
                let opened = t.elapsed();
                let p = b.priority()?;
                for add in [true, false] {
                    for a in &apps {
                        let a = PCWSTR(a.as_ptr());
                        unsafe { if add { p.AddAllowedApp(a) } else { p.RemoveAllowedApp(a) } }.ok()?;
                        std::thread::sleep(Duration::from_millis(ms));
                    }
                }
                std::thread::sleep(Duration::from_millis(1500));
                unsafe { b.0.put_UserSelectedProfile(PCWSTR(HSTRING::from(PRIORITY).as_ptr())) }.ok()?;
                unsafe { b.0.put_UserSelectedProfile(PCWSTR(HSTRING::from(OPEN).as_ptr())) }.ok()?;
                std::thread::sleep(Duration::from_millis(1000));
                Ok::<_, Error>((opened, b.profile()?, allowed(&p)?))
            })();
            eprintln!("PACE {ms} ms: {r:?} after {:?}", t.elapsed());
        }
    }
}
