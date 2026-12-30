//! Volume and output of every program that makes sound, looked after by a thread of its own and
//! only while somebody looks at the list.
//!
//! The volume is documented (`ISimpleAudioVolume`). For the output of a single program Windows has
//! only what its own volume mixer uses, `Windows.Media.Internal.AudioPolicyConfig`; tools such as
//! EarTrumpet rely on it since Windows 10. Windows remembers both by itself. Should the interface
//! ever go, `Mix::routes` is false and the caller opens the volume mixer of Windows instead.
#![allow(non_snake_case)]
use std::{
    collections::HashMap,
    ffi::c_void,
    sync::{
        mpsc::{channel, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    time::Duration,
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Media::Audio::*,
        Storage::FileSystem::*,
        System::{Com::*, Threading::*, WinRT::*},
        UI::WindowsAndMessaging::PostMessageW,
    },
};

/// More would not fit on small screens, together with the devices above them.
pub const MOST: usize = 6;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct App {
    /// Path of the program.
    pub key: String,
    pub name: String,
    pub volume: f32,
    pub muted: bool,
    /// Id of its own output; `None` goes where everything goes.
    pub to: Option<String>,
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Mix {
    pub apps: Vec<App>,
    /// Whether Windows lets us choose an output for a single program.
    pub routes: bool,
}
pub type Slot = Arc<Mutex<Mix>>;

pub enum Cmd {
    /// Somebody looks at the list, or no longer does.
    Watch(bool),
    Volume(String, f32),
    Mute(String, bool),
    /// Program and id of the device, `None` for the one all others use.
    Output(String, Option<String>),
}

struct Session {
    pid: u32,
    volume: ISimpleAudioVolume,
    active: bool,
}
/// The sessions of a program; browsers and chats have several, in several processes.
struct Group {
    app: App,
    sessions: Vec<Session>,
}

#[interface("ab3d4648-e242-459f-b02f-541c70306324")]
unsafe trait IPolicy: IUnknown {
    unsafe fn GetIids(&self) -> HRESULT;
    unsafe fn GetRuntimeClassName(&self) -> HRESULT;
    unsafe fn GetTrustLevel(&self) -> HRESULT;
    unsafe fn s01(&self) -> HRESULT;
    unsafe fn s02(&self) -> HRESULT;
    unsafe fn s03(&self) -> HRESULT;
    unsafe fn s04(&self) -> HRESULT;
    unsafe fn s05(&self) -> HRESULT;
    unsafe fn s06(&self) -> HRESULT;
    unsafe fn s07(&self) -> HRESULT;
    unsafe fn s08(&self) -> HRESULT;
    unsafe fn s09(&self) -> HRESULT;
    unsafe fn s10(&self) -> HRESULT;
    unsafe fn s11(&self) -> HRESULT;
    unsafe fn s12(&self) -> HRESULT;
    unsafe fn s13(&self) -> HRESULT;
    unsafe fn s14(&self) -> HRESULT;
    unsafe fn s15(&self) -> HRESULT;
    unsafe fn s16(&self) -> HRESULT;
    unsafe fn s17(&self) -> HRESULT;
    unsafe fn s18(&self) -> HRESULT;
    unsafe fn s19(&self) -> HRESULT;
    /// The device is a string of the Windows Runtime; none clears the choice.
    unsafe fn SetPersistedDefaultAudioEndpoint(&self, pid: u32, flow: EDataFlow, role: ERole, device: *mut c_void) -> HRESULT;
    unsafe fn GetPersistedDefaultAudioEndpoint(&self, pid: u32, flow: EDataFlow, role: ERole, device: *mut *mut c_void) -> HRESULT;
}
/// The same interface before Windows 10 21H2.
const OLDER: GUID = GUID::from_u128(0x2a59116d_6c4f_45e0_a74f_707e3fef9258);

fn policy() -> Result<IPolicy> {
    unsafe {
        let f: IActivationFactory = RoGetActivationFactory(&HSTRING::from("Windows.Media.Internal.AudioPolicyConfig"))?;
        f.cast().or_else(|_| {
            let mut p = std::ptr::null_mut();
            f.query(&OLDER, &mut p).ok()?;
            Ok(IPolicy::from_raw(p))
        })
    }
}
/// The form in which that interface wants a device, and back.
fn packed(id: &str) -> String {
    format!(r"\\?\SWD#MMDEVAPI#{id}#{{e6327cad-dcec-4949-ae8a-991e976a795b}}")
}
fn unpacked(s: &str) -> Option<String> {
    let s = s.strip_prefix(r"\\?\SWD#MMDEVAPI#").unwrap_or(s);
    Some(s.rsplit_once('#').map_or(s, |s| s.0).to_string()).filter(|s| !s.is_empty())
}
fn route(p: &IPolicy, pid: u32) -> Option<String> {
    let mut s = HSTRING::new();
    // An empty string is a null pointer, which the call fills.
    unsafe { p.GetPersistedDefaultAudioEndpoint(pid, eRender, eMultimedia, &mut s as *mut HSTRING as _) }.ok().ok()?;
    unpacked(&s.to_string())
}
fn send(p: &IPolicy, pid: u32, to: Option<&str>) -> Result<()> {
    let s = to.map(|t| HSTRING::from(packed(t))).unwrap_or_default();
    for role in [eConsole, eMultimedia] {
        unsafe { p.SetPersistedDefaultAudioEndpoint(pid, eRender, role, std::mem::transmute_copy(&s)) }.ok()?;
    }
    Ok(())
}

fn path(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        ok.then(|| String::from_utf16_lossy(&b[..n as usize]))
    }
}
/// What the program calls itself, or the name of its file.
fn title(path: &str) -> String {
    let own = || unsafe {
        let p = HSTRING::from(path);
        let n = GetFileVersionInfoSizeW(&p, None);
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(&p, None, n, b.as_mut_ptr() as _).ok()?;
        let (mut at, mut len) = (std::ptr::null_mut(), 0);
        if !VerQueryValueW(b.as_ptr() as _, w!(r"\VarFileInfo\Translation"), &mut at, &mut len).as_bool() || len < 4 {
            return None;
        }
        let lang = *(at as *const [u16; 2]);
        let key = HSTRING::from(format!(r"\StringFileInfo\{:04x}{:04x}\FileDescription", lang[0], lang[1]));
        if !VerQueryValueW(b.as_ptr() as _, &key, &mut at, &mut len).as_bool() || len < 2 {
            return None;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(at as *const u16, len as usize));
        Some(s.trim_matches(['\0', ' ']).to_string()).filter(|s| !s.is_empty())
    };
    own().unwrap_or_else(|| {
        let file = path.rsplit('\\').next().unwrap_or(path);
        file.strip_suffix(".exe").unwrap_or(file).to_string()
    })
}

/// All sessions there are, on every output.
fn sessions() -> Result<Vec<Session>> {
    let mut v = vec![];
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let all = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for d in 0..all.GetCount()? {
            // A device may go while we ask.
            let list = all.Item(d).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)).and_then(|m| m.GetSessionEnumerator());
            let Ok(list) = list else { continue };
            for i in 0..list.GetCount().unwrap_or(0) {
                let one = || -> Result<Option<Session>> {
                    let s: IAudioSessionControl2 = list.GetSession(i)?.cast()?;
                    let (state, pid) = (s.GetState()?, s.GetProcessId()?);
                    // Windows' own sounds have no process.
                    if state == AudioSessionStateExpired || pid == 0 || s.IsSystemSoundsSession() == S_OK {
                        return Ok(None);
                    }
                    Ok(Some(Session { pid, volume: s.cast()?, active: state == AudioSessionStateActive }))
                };
                v.extend(one().ok().flatten());
            }
        }
    }
    Ok(v)
}

/// Programs in the order in which they were first seen, the ones playing now before the rest.
fn order(list: &mut Vec<Group>, seen: &mut Vec<String>) {
    let mut new: Vec<(bool, String, String)> = list.iter().filter(|g| !seen.contains(&g.app.key)).map(|g| (!g.sessions.iter().any(|s| s.active), g.app.name.to_lowercase(), g.app.key.clone())).collect();
    new.sort();
    seen.extend(new.into_iter().map(|n| n.2));
    list.sort_by_key(|g| seen.iter().position(|s| *s == g.app.key));
    list.truncate(MOST);
}

#[derive(Default)]
struct Worker {
    groups: Vec<Group>,
    seen: Vec<String>,
    names: HashMap<String, String>,
    policy: Option<IPolicy>,
    own: String,
}
impl Worker {
    fn read(&mut self) {
        let mut paths: HashMap<u32, Option<String>> = HashMap::new();
        let mut list: Vec<Group> = vec![];
        for s in sessions().unwrap_or_default() {
            let Some(key) = paths.entry(s.pid).or_insert_with(|| path(s.pid)).clone().filter(|p| !p.eq_ignore_ascii_case(&self.own)) else { continue };
            match list.iter_mut().find(|g| g.app.key.eq_ignore_ascii_case(&key)) {
                Some(g) => g.sessions.push(s),
                None => {
                    let name = self.names.entry(key.clone()).or_insert_with(|| title(&key)).clone();
                    list.push(Group { app: App { key, name, ..Default::default() }, sessions: vec![s] });
                }
            }
        }
        order(&mut list, &mut self.seen);
        for g in &mut list {
            // The one that plays speaks for all.
            g.sessions.sort_by_key(|s| !s.active);
            let s = &g.sessions[0];
            g.app.volume = unsafe { s.volume.GetMasterVolume() }.unwrap_or(1.0);
            g.app.muted = g.sessions.iter().all(|s| unsafe { s.volume.GetMute() }.is_ok_and(|m| m.as_bool()));
            g.app.to = self.policy.as_ref().and_then(|p| route(p, s.pid));
        }
        self.groups = list;
    }
    fn apply(&self, c: Cmd) {
        let (Cmd::Volume(key, _) | Cmd::Mute(key, _) | Cmd::Output(key, _)) = &c else { return };
        let Some(g) = self.groups.iter().find(|g| g.app.key == *key) else { return };
        let r = match &c {
            Cmd::Volume(_, v) => g.sessions.iter().try_for_each(|s| unsafe { s.volume.SetMasterVolume(*v, std::ptr::null()) }),
            Cmd::Mute(_, on) => g.sessions.iter().try_for_each(|s| unsafe { s.volume.SetMute(*on, std::ptr::null()) }),
            Cmd::Output(_, to) => {
                let mut pids: Vec<u32> = g.sessions.iter().map(|s| s.pid).collect();
                pids.dedup();
                let r = self.policy.as_ref().map_or(Ok(()), |p| pids.iter().try_for_each(|pid| send(p, *pid, to.as_deref())));
                if r.is_ok() {
                    let now = self.policy.as_ref().and_then(|p| route(p, pids[0]));
                    crate::log(&format!("sound of {}: {}", g.app.name, if now == *to { "output changed" } else { "Windows kept the old output" }));
                }
                r
            }
            Cmd::Watch(_) => Ok(()),
        };
        if let Err(e) = r {
            crate::log(&format!("sound of {}: {e}", g.app.name));
        }
    }
}

/// `msg` is posted after every look at the programs; the result is in the slot.
pub fn start(owner: HWND, msg: u32, slot: Slot) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let owner = owner.0 as isize;
    #[cfg(feature = "shots")]
    if std::env::var_os("ULTRA_TEST_MIX").is_some() {
        std::thread::spawn(move || pretend(owner, msg, slot, rx));
        return tx;
    }
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut w = Worker { own: std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(), ..Default::default() };
        let (mut watched, mut tried) = (false, false);
        loop {
            let next = if watched { rx.recv_timeout(Duration::from_millis(500)) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
            let mut c = match next {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(_) => return,
            };
            while let Some(now) = c.take() {
                c = rx.try_recv().ok();
                match now {
                    Cmd::Watch(on) => {
                        watched = on;
                        if on {
                            w.seen.clear();
                        } else {
                            // Holds on to nothing of the programs meanwhile.
                            w.groups.clear();
                        }
                        if on && !std::mem::replace(&mut tried, true) {
                            w.policy = policy().map_err(|e| crate::log(&format!("output of a single program: {e}"))).ok();
                        }
                    }
                    // Of a slider on the move only the last place counts.
                    Cmd::Volume(k, _) if matches!(&c, Some(Cmd::Volume(next, _)) if *next == k) => {}
                    now => w.apply(now),
                }
            }
            if watched {
                w.read();
                *slot.lock().unwrap() = Mix { apps: w.groups.iter().map(|g| g.app.clone()).collect(), routes: w.policy.is_some() };
                let _ = unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0)) };
            }
        }
    });
    tx
}

/// Stands in for Windows, for trying the list under Wine; `bar.log` has what it was told.
#[cfg(feature = "shots")]
fn pretend(owner: isize, msg: u32, slot: Slot, rx: std::sync::mpsc::Receiver<Cmd>) {
    let mut apps: Vec<App> = ["Spotify", "Discord"].map(|n| App { key: format!(r"C:\windows\{n}.exe"), name: n.into(), volume: 0.5, ..Default::default() }).into();
    for c in rx {
        let mut say = |k: &str, what: String, f: &dyn Fn(&mut App)| {
            crate::log(&format!("mixer: {} {what}", k.rsplit('\\').next().unwrap()));
            apps.iter_mut().filter(|a| a.key == k).for_each(f);
        };
        match &c {
            Cmd::Volume(k, v) => say(k, format!("{v:.2}"), &|a| a.volume = *v),
            Cmd::Mute(k, on) => say(k, format!("mute {on}"), &|a| a.muted = *on),
            Cmd::Output(k, to) => say(k, format!("to {to:?}"), &|a| a.to = to.clone()),
            Cmd::Watch(on) => crate::log(&format!("mixer: watched {on}")),
        }
        *slot.lock().unwrap() = Mix { apps: apps.clone(), routes: true };
        let _ = unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_are_wrapped_and_unwrapped() {
        let id = "{0.0.0.00000000}.{4a1b2c3d-0000-1111-2222-333344445555}";
        assert_eq!(packed(id), r"\\?\SWD#MMDEVAPI#{0.0.0.00000000}.{4a1b2c3d-0000-1111-2222-333344445555}#{e6327cad-dcec-4949-ae8a-991e976a795b}");
        assert_eq!(unpacked(&packed(id)).as_deref(), Some(id));
        assert_eq!(unpacked(""), None);
    }

    #[test]
    fn the_list_does_not_jump() {
        let of = |names: &[&str]| names.iter().map(|n| Group { app: App { key: n.to_string(), name: n.to_string(), ..Default::default() }, sessions: vec![] }).collect::<Vec<_>>();
        let names = |l: &[Group]| l.iter().map(|g| g.app.key.clone()).collect::<Vec<_>>();
        let (mut seen, mut l) = (vec![], of(&["Spotify", "Discord"]));
        order(&mut l, &mut seen);
        assert_eq!(names(&l), ["Discord", "Spotify"]);
        // A new one goes to the end, and one that comes back to its place.
        let mut l = of(&["Chrome", "Spotify"]);
        order(&mut l, &mut seen);
        assert_eq!(names(&l), ["Spotify", "Chrome"]);
        let mut l = of(&["Chrome", "Spotify", "Discord", "a", "b", "c", "d"]);
        order(&mut l, &mut seen);
        assert_eq!(names(&l), ["Discord", "Spotify", "Chrome", "a", "b", "c"]);
    }

    /// Needs real Windows with a sound device; Wine 9 cannot list who makes sound.
    #[test]
    #[ignore]
    fn turns_a_program_down() {
        let name = title(&path(std::process::id()).unwrap());
        let _playing = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let c: IAudioClient = en.GetDefaultAudioEndpoint(eRender, eMultimedia).unwrap().Activate(CLSCTX_ALL, None).unwrap();
            c.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 1_000_000, 0, c.GetMixFormat().unwrap(), None).unwrap();
            c.Start().unwrap();
            c
        };
        let mut w = Worker { policy: policy().inspect_err(|e| println!("no outputs: {e}")).ok(), ..Default::default() };
        w.read();
        let app = |w: &Worker| w.groups.iter().map(|g| g.app.clone()).find(|a| a.name == name).expect("in the list");
        let (key, before) = (app(&w).key, app(&w).volume);
        w.apply(Cmd::Volume(key.clone(), 0.25));
        w.apply(Cmd::Mute(key.clone(), true));
        w.read();
        assert!((app(&w).volume - 0.25).abs() < 0.01 && app(&w).muted);
        w.apply(Cmd::Volume(key.clone(), before));
        w.apply(Cmd::Mute(key, false));
        w.read();
        assert!(app(&w).volume == before && !app(&w).muted);
    }

    #[test]
    fn a_program_is_called_by_its_name() {
        assert_eq!(title(r"C:\Nowhere\Player.exe"), "Player");
        assert!(path(std::process::id()).is_some_and(|p| p.to_lowercase().ends_with(".exe")));
    }
}
