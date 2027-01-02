//! What the menus use. Every call returns at once; the work happens on a thread, which then calls `changed`.
use crate::{install, model::*, others::{self, openvpn, windows_own, wireguard}, pipe, sys::*};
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
    /// Our service is on this computer.
    pub installed: bool,
    /// VPNs of other programs.
    pub others: Vec<Other>,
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

impl View {
    /// A VPN of another program that is on.
    pub fn other(&self) -> Option<&Other> {
        self.others.iter().find(|o| o.phase.is_some())
    }
}

enum Do {
    Other(Other, bool),
    Setup,
    /// A VPN of Windows, how it went.
    Dialled(String, Result<(), Trouble>),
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
        std::thread::spawn(move || Worker { pipe: None, watching: false, used: Instant::now(), want: None, sent: vec![], changed: Box::new(changed) }.run(rx));
    }
}
fn job(d: Do) {
    if let Some(j) = JOBS.get() {
        if matches!(d, Do::Ask(_) | Do::Uninstall | Do::Setup) {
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
/// Clicked: switches the VPN of another program, or does what has to come first. Nothing else is switched off: others may well be in use together.
pub fn switch_other(o: &Other) {
    match o.reach {
        Reach::Full => {
            let on = o.phase.is_none();
            if let Some(v) = VIEW.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                v.trouble = None;
                if let Some(o) = v.others.iter_mut().find(|x| (x.app, &x.id) == (o.app, &o.id)) {
                    (o.phase, o.seconds) = (on.then_some(Phase::Connecting), None);
                }
            }
            job(Do::Other(o.clone(), on));
        }
        // Asks for administrator rights.
        Reach::Ask => job(Do::Setup),
        Reach::Open => show_other(o),
    }
}
/// Opens the program itself.
pub fn show_other(o: &Other) {
    others::show(o);
}
/// Switches the VPN used last on or off; false when the menu should open instead.
pub fn toggle() -> bool {
    let v = view();
    if v.on() {
        disconnect();
    } else if v.other().is_some() {
        // Perhaps several, and not ours to end with one click.
        return false;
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

/// The same for the uninstaller, which waits for it. `Ok` also where there is nothing to remove.
pub fn uninstall_now() -> Result<(), Trouble> {
    if installed() || service(SERVICE_QUERY_STATUS).ok().flatten().is_some() { elevate("remove") } else { Ok(()) }
}

struct Worker {
    /// Open as long as the tunnel should live.
    pipe: Option<File>,
    watching: bool,
    used: Instant,
    /// A VPN of WireGuard on its way, and since when.
    want: Option<(String, Instant)>,
    /// What OpenVPN or Windows was told and may not have done yet.
    sent: Vec<(String, bool, Instant)>,
    changed: Box<dyn Fn() + Send>,
}
impl Worker {
    fn run(mut self, jobs: Receiver<Do>) {
        publish(None);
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
                None if self.want.is_some() || !self.sent.is_empty() => 500,
                None if self.watching && !v.others.is_empty() => 1000,
                None if self.pipe.is_some() => 2000,
                None => 86_400_000,
            };
            match jobs.recv_timeout(Duration::from_millis(wait)) {
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {
                    if v.active.is_some() || self.want.is_some() || !self.sent.is_empty() || self.watching && !v.others.is_empty() {
                        self.look();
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
                    self.set(|v| *v = View { known: true, others: v.others.clone(), trouble: r.err(), saved: v.saved, ..if v.trouble.is_none() && installed() { v.clone() } else { View::default() } });
                    self.set(|v| v.busy = false);
                    self.look();
                }
                Ok(Do::Dialled(name, r)) => {
                    self.sent.retain(|s| s.0 != name);
                    if let Err(t) = r {
                        self.set(|v| v.trouble = Some(t));
                    }
                    self.look();
                }
                Ok(Do::Setup) => {
                    let r = prepare();
                    self.set(|v| v.trouble = r.err());
                    self.look();
                    self.set(|v| v.busy = false);
                }
                Ok(Do::Other(o, on)) => {
                    self.switch(&o, on);
                    self.look();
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
        let up = |v: &View| v.active.as_ref().filter(|a| a.phase != Phase::Connecting).and_then(|_| v.name().map(String::from));
        let (was, is) = (up(&old), up(v));
        drop(g);
        if was != is {
            publish(is.as_deref());
        }
        if new {
            (self.changed)();
        }
    }
    fn look(&mut self) {
        if self.pipe.is_some() || installed() {
            self.ask(&Request::State, false);
        } else {
            self.set(|v| {
                (v.known, v.installed) = (true, false);
                v.others.retain(|o| o.app != App::WireGuard);
                v.others.splice(0..0, wireguard::locked());
            });
        }
        // The rest can be seen without the service.
        let mut rest: Vec<Other> = windows_own::list().into_iter().chain(openvpn::list()).chain(others::connect()).collect();
        self.sent.retain(|(id, on, since)| {
            let Some(o) = rest.iter_mut().find(|o| o.app != App::WireGuard && o.id == *id) else { return false };
            let long = if o.app == App::Windows { 90 } else { 5 };
            if o.phase.is_some() == *on || since.elapsed() > Duration::from_secs(long) {
                return false;
            }
            (o.phase, o.seconds) = (on.then_some(Phase::Connecting), None);
            true
        });
        self.set(|v| {
            v.others.retain(|o| o.app == App::WireGuard);
            v.others.extend(rest);
        });
        let Some((name, since)) = &self.want else { return };
        let phase = view().others.iter().find(|o| o.app == App::WireGuard && o.id == *name).and_then(|o| o.phase);
        match phase {
            Some(Phase::Connecting) if since.elapsed() < Duration::from_secs(30) => {}
            None => {
                // It ended by itself; without this it would try again with every start of Windows.
                let name = name.clone();
                self.want = None;
                self.ask(&Request::WireGuard(name.clone(), false), false);
                self.set(|v| v.trouble = Some(Trouble::Other(name)));
            }
            _ => self.want = None,
        }
    }
    fn switch(&mut self, o: &Other, on: bool) {
        match o.app {
            App::WireGuard => {
                self.want = None;
                if self.ask(&Request::WireGuard(o.id.clone(), on), true) && on {
                    self.want = Some((o.id.clone(), Instant::now()));
                }
            }
            App::Windows if !on => {
                if let Err(t) = windows_own::switch(&o.id, false) {
                    self.set(|v| v.trouble = Some(t));
                }
            }
            App::Windows | App::OpenVpn => {
                if o.app == App::OpenVpn {
                    openvpn::switch(&o.id, on);
                } else {
                    let id = o.id.clone();
                    std::thread::spawn(move || {
                        let r = windows_own::switch(&id, true);
                        job(Do::Dialled(id, r));
                    });
                }
                self.sent.retain(|s| s.0 != o.id);
                self.sent.push((o.id.clone(), on, Instant::now()));
            }
            App::OpenVpnConnect => {}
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
                        v.installed = true;
                        v.others.retain(|o| o.app != App::WireGuard);
                        v.others.splice(0..0, a.state.others);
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

/// For the other parts of the app: the name of our VPN while its server has answered, in the registry of the user.
/// Left behind by a crash, so it counts only while the adapter `ADAPTER` is up.
fn publish(name: Option<&str>) {
    use windows_registry::CURRENT_USER;
    let _ = match name {
        Some(n) => CURRENT_USER.create(KEY).and_then(|k| k.set_string("Connected", n)),
        None => CURRENT_USER.remove_tree(KEY),
    };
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
