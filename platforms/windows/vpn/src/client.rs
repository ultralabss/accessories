//! What the menus use. Every call returns at once; the work happens on a thread, which then calls `changed`.
use crate::{install, model::*, pipe, sys::*};
use std::{
    fs::{File, OpenOptions},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    sync::{mpsc::*, Mutex, OnceLock},
    thread::sleep,
    time::{Duration, Instant},
};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::*,
        Storage::FileSystem::SECURITY_IDENTIFICATION,
        System::{Pipes::GetNamedPipeServerProcessId, Services::*, Threading::*},
        UI::{Shell::*, WindowsAndMessaging::SW_HIDE},
    },
};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct View {
    /// False until the stored VPNs are known; without the service there are none.
    pub known: bool,
    pub profiles: Vec<Summary>,
    pub last: String,
    pub active: Option<Active>,
    pub trouble: Option<Trouble>,
    /// A request is on its way.
    pub busy: bool,
    /// Goes up with every form that was saved.
    pub saved: u32,
}
impl View {
    pub fn on(&self) -> bool {
        self.active.is_some()
    }
    pub fn name(&self) -> Option<&str> {
        let a = self.active.as_ref()?;
        self.profiles.iter().find(|p| p.id == a.id).map(|p| p.name.as_str())
    }
}

enum Do {
    Watch(bool),
    Ask(Request),
    Clear,
    Uninstall,
}
static VIEW: Mutex<Option<View>> = Mutex::new(None);
static JOBS: OnceLock<Mutex<Sender<Do>>> = OnceLock::new();

pub fn view() -> View {
    VIEW.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}
/// Once, when the program starts. Does not start the service.
pub fn start(changed: impl Fn() + Send + 'static) {
    let (tx, rx) = channel();
    if JOBS.set(Mutex::new(tx)).is_ok() {
        std::thread::spawn(move || Worker { pipe: None, watching: false, used: Instant::now(), changed: Box::new(changed) }.run(rx));
    }
}
fn job(d: Do) {
    if let Some(j) = JOBS.get() {
        if matches!(d, Do::Ask(_) | Do::Uninstall) {
            // Seen by the caller at once; the worker ends it.
            VIEW.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().busy = true;
        }
        let _ = j.lock().unwrap_or_else(|e| e.into_inner()).send(d);
    }
}
/// While a menu shows the VPN: loads the list and follows the traffic.
pub fn watch(on: bool) {
    job(Do::Watch(on));
}
pub fn connect(id: &str) {
    job(Do::Ask(Request::Connect(id.into())));
}
pub fn disconnect() {
    job(Do::Ask(Request::Disconnect));
}
/// Switches the VPN used last on or off; false when there is none and the menu should open instead.
pub fn toggle() -> bool {
    let v = view();
    if v.on() {
        disconnect();
    } else if let Some(p) = v.profiles.iter().find(|p| p.id == v.last).or(v.profiles.first()) {
        connect(&p.id);
    } else {
        return false;
    }
    true
}
/// The first one asks for administrator rights.
pub fn save(d: Draft) {
    job(Do::Ask(Request::Save(d)));
}
pub fn remove(id: &str) {
    job(Do::Ask(Request::Remove(id.into())));
}
/// The message was read.
pub fn clear_trouble() {
    job(Do::Clear);
}
/// Removes the service, all VPNs and the driver; asks for administrator rights.
pub fn uninstall() {
    job(Do::Uninstall);
}

struct Worker {
    /// Open as long as the tunnel should live.
    pipe: Option<File>,
    watching: bool,
    used: Instant,
    changed: Box<dyn Fn() + Send>,
}
impl Worker {
    fn run(mut self, jobs: Receiver<Do>) {
        // After a crash of this program its tunnel is still there for a while.
        let running = service(SERVICE_QUERY_STATUS).ok().flatten().is_some_and(|s| status(&s).is_ok_and(|s| s.dwCurrentState == SERVICE_RUNNING));
        if running {
            self.ask(&Request::State, false);
        }
        loop {
            let v = view();
            let wait = match &v.active {
                Some(a) if self.watching || a.phase == Phase::Connecting => 500,
                Some(_) => 5000,
                None if self.pipe.is_some() => 2000,
                None => 86_400_000,
            };
            match jobs.recv_timeout(Duration::from_millis(wait)) {
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {
                    if v.active.is_some() {
                        self.ask(&Request::State, false);
                    } else if !self.watching && self.used.elapsed() > Duration::from_secs(5) {
                        // Lets the service end.
                        self.pipe = None;
                    }
                }
                Ok(Do::Watch(on)) => {
                    self.watching = on;
                    if on {
                        self.look();
                    }
                }
                Ok(Do::Clear) => self.set(|v| v.trouble = None),
                Ok(Do::Uninstall) => {
                    self.set(|v| (v.busy, v.trouble) = (true, None));
                    self.pipe = None;
                    let r = elevate("remove");
                    self.set(|v| *v = View { known: true, trouble: r.err(), saved: v.saved, ..if v.trouble.is_none() && installed() { v.clone() } else { View::default() } });
                    self.set(|v| v.busy = false);
                }
                Ok(Do::Ask(r)) => {
                    let save = matches!(r, Request::Save(_));
                    self.set(|v| (v.busy, v.trouble) = (true, None));
                    let done = match if save { prepare() } else { Ok(()) } {
                        Ok(()) => self.ask(&r, true),
                        Err(t) => {
                            self.set(|v| v.trouble = Some(t));
                            false
                        }
                    };
                    self.set(|v| {
                        v.busy = false;
                        v.saved += (save && done) as u32;
                    });
                }
            }
        }
    }
    fn set(&self, f: impl FnOnce(&mut View)) {
        let mut g = VIEW.lock().unwrap_or_else(|e| e.into_inner());
        let v = g.get_or_insert_default();
        let old = v.clone();
        f(v);
        let new = *v != old;
        drop(g);
        if new {
            (self.changed)();
        }
    }
    fn look(&mut self) {
        if installed() {
            self.ask(&Request::State, false);
        } else {
            self.set(|v| v.known = true);
        }
    }
    /// True when the service did what was asked. `asked`: by the user, so a failure is worth showing.
    fn ask(&mut self, r: &Request, asked: bool) -> bool {
        self.used = Instant::now();
        for again in [true, false] {
            if self.pipe.is_none() {
                match open() {
                    Ok(p) => self.pipe = Some(p),
                    Err(t) => {
                        // Without the service there is no tunnel.
                        self.set(|v| {
                            v.active = None;
                            if asked { v.trouble = Some(t) }
                        });
                        return false;
                    }
                }
            }
            let p = self.pipe.as_mut().unwrap();
            match pipe::send(p, r).and_then(|_| pipe::receive::<Reply>(p)) {
                Ok(a) => {
                    let done = a.trouble.is_none();
                    self.set(|v| {
                        (v.known, v.profiles, v.last, v.active) = (true, a.state.profiles, a.state.last, a.state.active);
                        if let Some(t) = a.trouble.or(a.state.ended) { v.trouble = Some(t) }
                    });
                    return done;
                }
                // The service ended meanwhile; once more with a new one.
                Err(_) => self.pipe = None,
            }
            if !again {
                break;
            }
        }
        self.set(|v| {
            v.active = None;
            if asked { v.trouble = Some(Trouble::Service(String::new())) }
        });
        false
    }
}

fn installed() -> bool {
    my_sid().is_ok_and(|s| install::ready(&s))
}
fn prepare() -> Result<(), Trouble> {
    if installed() { Ok(()) } else { elevate("install") }
}
/// Runs this program with administrator rights for one step and waits for it.
fn elevate(what: &str) -> Result<(), Trouble> {
    let fail = |s: String| Trouble::Service(s);
    let exe = HSTRING::from(std::env::current_exe().map_err(|e| fail(e.to_string()))?.as_os_str());
    let args = HSTRING::from(format!("--vpn {what} {}", my_sid().map_err(fail)?));
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, lpVerb: w!("runas"), lpFile: windows::core::PCWSTR(exe.as_ptr()), lpParameters: windows::core::PCWSTR(args.as_ptr()), nShow: SW_HIDE.0, ..Default::default() };
    unsafe {
        match ShellExecuteExW(&mut i) {
            Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => return Err(Trouble::Refused),
            Err(e) => return Err(fail(text(e))),
            Ok(()) => {}
        }
        let p = Handle(i.hProcess);
        WaitForSingleObject(p.0, INFINITE);
        let mut code = 1;
        let _ = GetExitCodeProcess(p.0, &mut code);
        if code == 0 { Ok(()) } else { Err(fail(install::note())) }
    }
}
/// Starts the service if needed and connects to it.
fn open() -> Result<File, Trouble> {
    let fail = |s: String| Trouble::Service(s);
    let s = service(SERVICE_START | SERVICE_QUERY_STATUS).map_err(fail)?.ok_or(Trouble::Missing)?;
    let start = Instant::now();
    loop {
        let now = status(&s).map_err(fail)?;
        if now.dwCurrentState == SERVICE_STOPPED {
            match unsafe { StartServiceW(s.0, None) } {
                Err(e) if e.code() != ERROR_SERVICE_ALREADY_RUNNING.to_hresult() => return Err(fail(text(e))),
                _ => {}
            }
        } else if now.dwCurrentState == SERVICE_RUNNING {
            // It may learn who we are, but not act in our name.
            if let Ok(f) = OpenOptions::new().access_mode(PIPE_RIGHTS).security_qos_flags(SECURITY_IDENTIFICATION.0).open(PIPE) {
                // Another program could wait behind the same name for a private key.
                let mut pid = 0;
                let known = unsafe { GetNamedPipeServerProcessId(HANDLE(f.as_raw_handle()), &mut pid) }.is_ok() && pid != 0 && status(&s).is_ok_and(|s| s.dwProcessId == pid);
                if known {
                    return Ok(f);
                }
                return Err(fail("pipe".into()));
            }
        }
        if start.elapsed() > Duration::from_secs(10) {
            return Err(fail("the service does not answer".into()));
        }
        sleep(Duration::from_millis(30));
    }
}
