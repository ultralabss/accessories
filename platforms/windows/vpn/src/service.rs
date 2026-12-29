//! The service: runs as Windows itself, holds the tunnel and the stored VPNs. It starts when the menus need it
//! and ends, with the tunnel, ten seconds after the last of them is gone.
use crate::{model::*, others::wireguard, pipe, store, sys::*, tunnel::Tunnel};
use std::{
    collections::HashMap,
    ffi::c_void,
    fs::File,
    os::windows::io::FromRawHandle,
    sync::{mpsc::*, Mutex, OnceLock},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    core::{HSTRING, PWSTR},
    Win32::{
        Foundation::*,
        Security::*,
        Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAGS_AND_ATTRIBUTES, PIPE_ACCESS_DUPLEX},
        System::{Pipes::*, Services::*, Threading::*},
    },
};

/// How long the internet stays in the tunnel when the program that holds it is gone. Enough for its restart.
const GRACE: Duration = Duration::from_secs(10);
/// How long a server may take to answer the first time; then the usual connection comes back.
const PATIENCE: Duration = Duration::from_secs(15);
/// A living tunnel makes a new handshake every two minutes, so an older one means silence.
const SILENCE: u64 = 190 * 10_000_000;
const PIPES: u32 = 16;

enum Do {
    Up(String, Profile),
    /// Down, if the tunnel belongs to this account.
    Down(String),
    Stop,
}
struct Now {
    sid: String,
    active: Active,
}
#[derive(Default)]
struct Shared {
    now: Option<Now>,
    /// Why the last attempt of an account ended.
    ended: HashMap<String, Trouble>,
    /// Open connections of every account.
    holders: HashMap<String, u32>,
    /// When the last connection of an account closed.
    left: HashMap<String, Instant>,
    /// Attempts wanted so far; an older one gives up.
    wanted: u64,
}
static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
static JOBS: OnceLock<Mutex<Sender<Do>>> = OnceLock::new();
static HANDLE_: OnceLock<isize> = OnceLock::new();

fn shared<T>(f: impl FnOnce(&mut Shared) -> T) -> T {
    f(SHARED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default())
}
fn job(d: Do) {
    if let Some(j) = JOBS.get() {
        let _ = j.lock().unwrap_or_else(|e| e.into_inner()).send(d);
    }
}
/// 100 ns since 1601, as the driver counts.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64 / 100 + 116_444_736_000_000_000
}

fn report(state: SERVICE_STATUS_CURRENT_STATE, wait: u32) {
    if let Some(h) = HANDLE_.get() {
        let s = SERVICE_STATUS { dwServiceType: SERVICE_WIN32_OWN_PROCESS, dwCurrentState: state, dwControlsAccepted: if state == SERVICE_RUNNING { SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN } else { 0 }, dwWaitHint: wait, ..Default::default() };
        let _ = unsafe { SetServiceStatus(SERVICE_STATUS_HANDLE(*h as _), &s) };
    }
}
unsafe extern "system" fn control(c: u32, _: u32, _: *mut c_void, _: *mut c_void) -> u32 {
    match c {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
            report(SERVICE_STOP_PENDING, 15_000);
            shared(|s| s.wanted += 1);
            job(Do::Stop);
            0
        }
        SERVICE_CONTROL_INTERROGATE => 0,
        _ => ERROR_CALL_NOT_IMPLEMENTED.0,
    }
}
unsafe extern "system" fn service_main(_: u32, _: *mut PWSTR) {
    let Ok(h) = RegisterServiceCtrlHandlerExW(&HSTRING::from(SERVICE), Some(control), None) else { return };
    let _ = HANDLE_.set(h.0 as isize);
    report(SERVICE_START_PENDING, 5000);
    let (tx, rx) = channel();
    let _ = JOBS.set(Mutex::new(tx));
    if let Ok(first) = listen(true) {
        let first = first.0 as isize;
        thread::spawn(move || accept(HANDLE(first as _)));
        report(SERVICE_RUNNING, 0);
        hold(rx);
    }
    report(SERVICE_STOPPED, 0);
}
pub fn main() -> i32 {
    let mut name = wide(SERVICE);
    let table = [SERVICE_TABLE_ENTRYW { lpServiceName: PWSTR(name.as_mut_ptr()), lpServiceProc: Some(service_main) }, SERVICE_TABLE_ENTRYW::default()];
    unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) }.map_or(1, |_| 0)
}

/// Accounts allowed at installation.
fn accounts() -> Vec<String> {
    let mut v: Vec<String> = windows_registry::LOCAL_MACHINE.open(KEY).and_then(|k| k.get_multi_string("Accounts")).unwrap_or_default();
    v.retain(|s| is_sid(s));
    v
}
fn listen(first: bool) -> Res<HANDLE> {
    let mut sddl = "D:P(A;;GA;;;SY)".to_string();
    for a in accounts() {
        sddl += &format!("(A;;0x{PIPE_RIGHTS:x};;;{a})");
    }
    let rules = Rules::new(&sddl)?;
    let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: rules.0 .0, bInheritHandle: false.into() };
    let mode = PIPE_ACCESS_DUPLEX | if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { FILE_FLAGS_AND_ATTRIBUTES(0) };
    let h = unsafe { CreateNamedPipeW(&HSTRING::from(PIPE), mode, PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, PIPES, 65536, 65536, 0, Some(&sa)) };
    if h.is_invalid() { Err(text(windows::core::Error::from_thread())) } else { Ok(h) }
}
fn accept(mut h: HANDLE) {
    loop {
        let came = unsafe { ConnectNamedPipe(h, None) };
        if came.is_ok() || came.is_err_and(|e| e.code() == ERROR_PIPE_CONNECTED.to_hresult()) {
            let pipe = unsafe { File::from_raw_handle(h.0) };
            let raw = h.0 as isize;
            thread::spawn(move || serve(pipe, raw));
        } else {
            let _ = unsafe { CloseHandle(h) };
        }
        h = loop {
            match listen(false) {
                Ok(h) => break h,
                // All ends are taken.
                Err(_) => thread::sleep(Duration::from_millis(200)),
            }
        };
    }
}
/// The account, and whether it is an administrator.
fn caller(h: HANDLE) -> Res<(String, bool)> {
    unsafe {
        step("account", ImpersonateNamedPipeClient(h))?;
        let mut t = HANDLE::default();
        let r = OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, true, &mut t);
        if RevertToSelf().is_err() {
            // Never go on under a borrowed identity.
            std::process::abort();
        }
        step("account", r)?;
        let t = Handle(t);
        Ok((token_sid(t.0)?, is_admin(t.0)))
    }
}
fn serve(mut p: File, h: isize) {
    // Windows tells who is calling only after the first message was read.
    let Ok(mut request) = pipe::receive::<Request>(&mut p) else { return };
    let Ok((sid, admin)) = caller(HANDLE(h as _)) else { return };
    shared(|s| {
        *s.holders.entry(sid.clone()).or_default() += 1;
        s.left.remove(&sid);
    });
    loop {
        let trouble = answer(&sid, admin, request).err();
        if pipe::send(&mut p, &Reply { state: state(&sid, admin), trouble }).is_err() {
            break;
        }
        match pipe::receive(&mut p) {
            Ok(r) => request = r,
            Err(_) => break,
        }
    }
    shared(|s| {
        if let Some(n) = s.holders.get_mut(&sid) {
            *n -= 1;
            if *n == 0 {
                s.holders.remove(&sid);
                s.left.insert(sid.clone(), Instant::now());
            }
        }
    });
}
fn state(sid: &str, admin: bool) -> State {
    let profiles = store::load(sid).iter().map(Profile::summary).collect();
    let last = store::last(sid);
    let others = wireguard::list(admin);
    shared(|s| State { version: VERSION, profiles, last, active: s.now.as_ref().filter(|n| n.sid == sid).map(|n| n.active.clone()), ended: s.ended.remove(sid), others })
}
fn answer(sid: &str, admin: bool, r: Request) -> Result<(), Trouble> {
    let find = |id: &str| store::load(sid).into_iter().find(|p| p.id == id);
    let connect = |p: Profile| {
        store::set_last(sid, &p.id);
        shared(|s| {
            s.wanted += 1;
            s.ended.remove(sid);
            // Seen at once; the work follows.
            s.now = Some(Now { sid: sid.into(), active: Active { id: p.id.clone(), phase: Phase::Connecting, seconds: 0, received: 0, sent: 0 } });
        });
        job(Do::Up(sid.into(), p));
    };
    let mine = |id: Option<&str>| shared(|s| s.now.as_ref().is_some_and(|n| n.sid == sid && id.is_none_or(|i| n.active.id == i)));
    let down = || {
        shared(|s| {
            s.wanted += 1;
            s.now = None;
        });
        job(Do::Down(sid.into()));
    };
    match r {
        Request::State => {}
        Request::Connect(id) => connect(find(&id).ok_or(Trouble::Missing)?),
        Request::Disconnect => {
            shared(|s| s.ended.remove(sid));
            if mine(None) {
                down();
            }
        }
        Request::Save(d) => {
            let old = if d.id.is_empty() { None } else { Some(find(&d.id).ok_or(Trouble::Missing)?) };
            let p = d.check(old.as_ref()).map_err(Trouble::Form)?;
            store::save(sid, &p).map_err(Trouble::Storage)?;
            // A VPN in use starts over with what has changed.
            if mine(Some(&p.id)) && old.as_ref().is_some_and(|o| Profile { name: p.name.clone(), ..o.clone() } != p) {
                connect(p);
            }
        }
        Request::Remove(id) => {
            if mine(Some(&id)) {
                down();
            }
            store::remove(sid, &id).map_err(Trouble::Storage)?;
        }
        Request::WireGuard(name, on) => {
            if !admin {
                return Err(Trouble::Other(name));
            }
            wireguard::switch(&name, on)?;
        }
    }
    Ok(())
}

struct Up {
    sid: String,
    profile: Profile,
    tunnel: Tunnel,
    since: Instant,
    answered: Option<Instant>,
}
/// The only place where a tunnel begins and ends.
fn hold(jobs: Receiver<Do>) {
    let mut up: Option<Up> = None;
    let begin = Instant::now();
    loop {
        match jobs.recv_timeout(Duration::from_millis(500)) {
            Ok(Do::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            Ok(Do::Down(sid)) => {
                if up.as_ref().is_some_and(|u| u.sid == sid) {
                    up = None;
                }
            }
            Ok(Do::Up(sid, profile)) => {
                up = None;
                let mine = shared(|s| s.wanted);
                // Asked for something else meanwhile; that job is already waiting.
                let active = |s: &Shared| s.now.as_ref().is_some_and(|n| n.sid == sid && n.active.id == profile.id);
                if !shared(|s| active(s)) {
                    continue;
                }
                let r = Tunnel::resolve(&profile).and_then(|ends| {
                    if shared(|s| s.wanted != mine) { Err(Trouble::Silent) } else { Tunnel::up(&profile, &ends).map_err(Trouble::Tunnel) }
                });
                match r {
                    _ if shared(|s| s.wanted != mine) => {}
                    Ok(tunnel) => up = Some(Up { sid, profile, tunnel, since: Instant::now(), answered: None }),
                    Err(t) => fail(&sid, t),
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        // Silence of the programs that hold it: a crash, or the end of the app.
        let (gone, end) = shared(|s| {
            let long = |t: &Instant| t.elapsed() > GRACE;
            (up.as_ref().is_some_and(|u| s.left.get(&u.sid).is_some_and(long)), s.holders.is_empty() && s.left.values().all(long) && long(&begin))
        });
        if gone {
            up = None;
            shared(|s| s.now = None);
        }
        if end {
            return;
        }
        if up.as_mut().is_some_and(|u| !watch(u)) {
            let u = up.take().unwrap();
            let sid = u.sid.clone();
            drop(u);
            fail(&sid, Trouble::Silent);
        }
    }
}
fn fail(sid: &str, t: Trouble) {
    shared(|s| {
        s.now = None;
        s.ended.insert(sid.into(), t);
    })
}
/// Updates what the menus see; false when the server never answered.
fn watch(u: &mut Up) -> bool {
    let t = u.tunnel.traffic().unwrap_or_default();
    if t.handshake != 0 && u.answered.is_none() {
        u.answered = Some(Instant::now());
        u.tunnel.settle(&u.profile);
    }
    let phase = match u.answered {
        None if u.since.elapsed() > PATIENCE => return false,
        None => Phase::Connecting,
        Some(_) if now().saturating_sub(t.handshake) > SILENCE => Phase::Stalled,
        Some(_) => Phase::Connected,
    };
    shared(|s| {
        if let Some(n) = s.now.as_mut().filter(|n| n.sid == u.sid && n.active.id == u.profile.id) {
            n.active = Active { id: u.profile.id.clone(), phase, seconds: u.answered.map_or(0, |a| a.elapsed().as_secs()), received: t.received, sent: t.sent };
        }
    });
    true
}
