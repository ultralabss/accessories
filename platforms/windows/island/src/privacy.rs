//! Which programs listen to the microphone, whether sound comes in, who shares the screen, and VPNs.
//! Nothing is recorded: Windows itself says who has a recording open and how loud it is.
use std::{
    collections::HashMap,
    ops::Range,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Sender},
        Mutex,
    },
    time::{Duration, Instant},
};
use crate::system::Encoders;
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Media::Audio::{Endpoints::*, *},
        Storage::FileSystem::*,
        System::{Com::*, Diagnostics::ToolHelp::*, Registry::*, SystemInformation::GetSystemTimeAsFileTime, Threading::*},
        UI::WindowsAndMessaging::PostMessageW,
    },
};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Use {
    /// Names of programs that have the microphone open.
    pub mic: Vec<String>,
    /// One process of each of them.
    pub pids: Vec<u32>,
    /// The microphone is muted for the whole system.
    pub muted: bool,
    /// Programs that share the screen.
    pub share: Vec<String>,
    /// Connected VPNs and since when, in seconds.
    pub vpn: Vec<(String, Option<u64>)>,
}

static NOW: Mutex<Use> = Mutex::new(Use { mic: vec![], pids: vec![], muted: false, share: vec![], vpn: vec![] });
static POKE: Mutex<Option<Sender<()>>> = Mutex::new(None);
static TOGGLE: AtomicBool = AtomicBool::new(false);
static HEARD: AtomicBool = AtomicBool::new(true);
static WATCHED: AtomicBool = AtomicBool::new(true);

/// Mutes the microphone for the whole system, or ends that.
pub fn toggle_mute() {
    TOGGLE.store(true, Ordering::Relaxed);
    if let Some(p) = &*POKE.lock().unwrap() {
        let _ = p.send(());
    }
}

/// Windows changed the volume of a microphone or muted it.
#[implement(IAudioEndpointVolumeCallback)]
struct OnMute(Sender<()>);
impl IAudioEndpointVolumeCallback_Impl for OnMute_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

pub fn latest() -> Use {
    NOW.lock().unwrap().clone()
}
/// Whether the voice can be seen, and whether anything can: not while a game hides the island.
pub fn watch(voice: bool, any: bool) {
    HEARD.store(voice, Ordering::Relaxed);
    WATCHED.store(any, Ordering::Relaxed);
}

const LOOK: Duration = Duration::from_secs(1);
const LISTEN: Duration = Duration::from_millis(60);

/// Posts `msg` with 0 when the programs change, with 1 and the brightness in percent as the voice does.
pub fn start(hwnd: HWND, msg: u32) {
    let hwnd = hwnd.0 as isize;
    std::thread::spawn(move || {
        let post = |w: usize, l: isize| {
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), msg, WPARAM(w), LPARAM(l)) };
        };
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let (tx, rx) = channel();
        *POKE.lock().unwrap() = Some(tx.clone());
        #[cfg(feature = "shots")]
        let mut fake = false;
        let (mut mics, mut found) = (vec![], None::<Instant>);
        let (mut names, mut shares, mut voice) = (Names::default(), Shares::default(), Voice::default());
        let (mut looked, mut open, mut lit) = (None::<Instant>, vec![], 0);
        loop {
            if TOGGLE.swap(false, Ordering::Relaxed) {
                crate::micmute::toggle();
                #[cfg(feature = "shots")]
                {
                    fake = !fake;
                }
            }
            if looked.is_none_or(|t| t.elapsed() >= LOOK) {
                looked = Some(Instant::now());
                if found.is_none_or(|t| t.elapsed() >= Duration::from_secs(5)) {
                    found = Some(Instant::now());
                    mics = microphones(&tx).unwrap_or_default();
                }
                open.clear();
                let mut mic = vec![];
                for (i, m) in mics.iter().enumerate() {
                    let pids = m.listeners().unwrap_or_default();
                    if !pids.is_empty() {
                        open.push(i);
                    }
                    mic.extend(pids.into_iter().filter_map(|p| Some((names.of(p)?, p))));
                }
                mic.sort_by_key(|n| (n.0.to_lowercase(), n.1));
                mic.dedup_by(|a, b| a.0 == b.0);
                let (mic, pids) = mic.into_iter().unzip();
                let muted = crate::micmute::all(&mics.iter().map(|m| unsafe { m.vol.GetMute() }.is_ok_and(|m| m.as_bool())).collect::<Vec<_>>()) == Some(true);
                let mut new = Use { mic, pids, muted, share: shares.look(), vpn: crate::vpn::connected() };
                #[cfg(feature = "shots")]
                if let Ok(t) = std::env::var("ULTRA_TEST_PRIVACY") {
                    (new.mic, new.pids, new.share) = (t.split(',').map(String::from).collect(), vec![7; 9], vec![t]);
                    new.muted = fake;
                    new.vpn = vec![("Praca".into(), Some(crate::vpn::now() - 3890)), ("Domov".into(), None)];
                }
                let mut old = NOW.lock().unwrap();
                // The start is worked out anew each time and can differ by a second.
                for v in &mut new.vpn {
                    let was = old.vpn.iter().find(|o| o.0 == v.0).and_then(|o| o.1);
                    if v.1.zip(was).is_some_and(|(a, b)| a.abs_diff(b) < 5) {
                        v.1 = was;
                    }
                }
                if *old != new {
                    *old = new;
                    drop(old);
                    post(0, 0);
                }
            }
            let hear = !open.is_empty() && !NOW.lock().unwrap().muted && HEARD.load(Ordering::Relaxed);
            let peak = if hear { open.iter().filter_map(|i| mics.get(*i)).map(|m| unsafe { m.meter.GetPeakValue() }.unwrap_or(0.0)).fold(0.0, f32::max) } else { 0.0 };
            let now = if hear { voice.hear(peak) } else { 0 };
            if now != lit {
                lit = now;
                post(1, lit as isize);
            }
            if rx.recv_timeout(if hear { LISTEN } else { LOOK }).is_ok() {
                // Moving a slider sends many at once.
                while rx.try_recv().is_ok() {}
                looked = None;
            }
        }
    });
}

struct Mic {
    sessions: IAudioSessionManager2,
    meter: IAudioMeterInformation,
    vol: IAudioEndpointVolume,
    cb: IAudioEndpointVolumeCallback,
}
impl Drop for Mic {
    fn drop(&mut self) {
        let _ = unsafe { self.vol.UnregisterControlChangeNotify(&self.cb) };
    }
}
fn microphones(tx: &Sender<()>) -> Result<Vec<Mic>> {
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let all = en.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        let one = |i| {
            let d = all.Item(i)?;
            let (vol, cb): (IAudioEndpointVolume, IAudioEndpointVolumeCallback) = (d.Activate(CLSCTX_ALL, None)?, OnMute(tx.clone()).into());
            vol.RegisterControlChangeNotify(&cb)?;
            Result::Ok(Mic { sessions: d.Activate(CLSCTX_ALL, None)?, meter: d.Activate(CLSCTX_ALL, None)?, vol, cb })
        };
        Ok((0..all.GetCount()?).filter_map(|i| one(i).ok()).collect())
    }
}
impl Mic {
    /// Processes that record from it right now.
    fn listeners(&self) -> Result<Vec<u32>> {
        unsafe {
            let all = self.sessions.GetSessionEnumerator()?;
            let one = |i| {
                let s = all.GetSession(i).ok()?;
                (s.GetState().ok()? == AudioSessionStateActive).then_some(())?;
                // Shared by several processes it still names one of them, with a success code that is not S_OK.
                s.cast::<IAudioSessionControl2>().ok()?.GetProcessId().ok().filter(|p| *p != 0)
            };
            Ok((0..all.GetCount()?).filter_map(one).collect())
        }
    }
}

/// Tells speech from the noise that every microphone has.
#[derive(Default)]
struct Voice {
    noise: f32,
    /// Readings for which it stays lit between words.
    left: u8,
    last: u8,
}
impl Voice {
    fn hear(&mut self, peak: f32) -> u8 {
        // The noise is learned slowly upwards and at once downwards.
        self.noise = if peak < self.noise { self.noise + (peak - self.noise) * 0.3 } else { (self.noise + 0.00006).min(0.03) };
        let over = peak / (self.noise * 3.0).max(0.012);
        if over >= 1.0 {
            self.left = 6;
            self.last = if over > 8.0 { 100 } else if over > 3.0 { 80 } else { 60 };
        } else {
            self.left = self.left.saturating_sub(1);
        }
        if self.left > 0 { self.last } else { 0 }
    }
}

struct Closed(HANDLE);
impl Drop for Closed {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
fn process(pid: u32) -> Option<Closed> {
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok().map(Closed)
}
/// Process ids and names of their files.
fn processes() -> Vec<(u32, String)> {
    let mut v = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map(Closed) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s.0, &mut e).is_ok();
        while more {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            v.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..n])));
            more = Process32NextW(s.0, &mut e).is_ok();
        }
    }
    v
}

/// Names of programs as people know them.
#[derive(Default)]
struct Names(HashMap<String, String>);
impl Names {
    fn of(&mut self, pid: u32) -> Option<String> {
        if pid == std::process::id() {
            return None;
        }
        let path = process(pid).and_then(|p| unsafe {
            let (mut b, mut n) = ([0u16; 1024], 1024);
            QueryFullProcessImageNameW(p.0, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).ok()?;
            Some(String::from_utf16_lossy(&b[..n as usize]))
        });
        // Protected programs still show the name of their file.
        let path = path.or_else(|| processes().into_iter().find(|p| p.0 == pid).map(|p| p.1))?;
        Some(self.0.entry(path.clone()).or_insert_with(|| description(&path).unwrap_or_else(|| stem(&path).into())).clone())
    }
}
fn stem(path: &str) -> &str {
    let f = path.rsplit(['\\', '#']).next().unwrap_or(path);
    f.rsplit_once('.').map_or(f, |f| f.0)
}
fn description(path: &str) -> Option<String> {
    unsafe {
        let p = HSTRING::from(path);
        let n = GetFileVersionInfoSizeW(&p, None);
        (n > 0).then_some(())?;
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(&p, None, n, b.as_mut_ptr() as _).ok()?;
        let (mut at, mut len) = (std::ptr::null_mut(), 0);
        VerQueryValueW(b.as_ptr() as _, w!("\\VarFileInfo\\Translation"), &mut at, &mut len).ok().ok()?;
        (len >= 4).then_some(())?;
        let lang = std::slice::from_raw_parts(at as *const u16, 2);
        let key = HSTRING::from(format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", lang[0], lang[1]));
        VerQueryValueW(b.as_ptr() as _, &key, &mut at, &mut len).ok().ok()?;
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(at as *const u16, len as usize));
        let s = s.trim_end_matches('\0').trim();
        (!s.is_empty()).then(|| s.to_string())
    }
}

/// Programs that share a screen with others: the start of the file or package name, and the name
/// to show. The others that look at the screen record it or only want its colours.
const SHARERS: [(&str, &str); 24] = [
    ("discord", "Discord"), ("vesktop", "Discord"), ("ms-teams", "Teams"), ("msteams", "Teams"), ("teams", "Teams"), ("zoom", "Zoom"), ("slack", "Slack"), ("91750d7e.slack", "Slack"),
    ("webex", "Webex"), ("skype", "Skype"), ("telegram", "Telegram"), ("whatsapp", "WhatsApp"), ("5319275a.whatsapp", "WhatsApp"), ("signal", "Signal"), ("element", "Element"), ("anydesk", "AnyDesk"),
    ("teamviewer", "TeamViewer"), ("firefox", "Firefox"), ("chrome", "Chrome"), ("msedge", "Edge"), ("brave", "Brave"), ("opera", "Opera"), ("vivaldi", "Vivaldi"), ("arc", "Arc"),
];
fn sharer(file: &str) -> Option<&'static str> {
    let f = file.to_lowercase();
    // A name counts only as a whole word, so that "signal" is not "signalrgb".
    SHARERS.iter().find(|s| f.strip_prefix(s.0).is_some_and(|r| s.0.contains('.') || !r.starts_with(|c: char| c.is_ascii_alphanumeric()) || matches!(r, "canary" | "ptb" | "development"))).map(|s| s.1)
}
/// These draw live pictures of all screens while one is being chosen, which Windows reports as well.
fn chooses(name: &str) -> bool {
    matches!(name, "Chrome" | "Edge" | "Brave" | "Opera" | "Vivaldi" | "Arc")
}

/// One program that looks at the screen. All times are in seconds.
#[derive(Default)]
struct Look {
    ended: f64,
    /// The capture follows right after another one: the choice was made.
    chosen: bool,
    start: f64,
    on: bool,
}
impl Look {
    /// `stop` is missing while the program looks.
    fn step(&mut self, now: f64, start: f64, stop: Option<f64>, chooses: bool) -> bool {
        if start != self.start {
            // Seen running until now, the last one ended about when this began.
            let ended = if self.ended < self.start { start } else { self.ended };
            self.chosen = self.start > 0.0 && start - ended <= 8.0;
            self.start = start;
        }
        match stop {
            // A single picture is over sooner than this.
            None => self.on |= now - start >= if chooses && !self.chosen { 60.0 } else { 1.5 },
            Some(stop) => {
                self.ended = stop;
                // Another window or screen was picked: it starts again at once.
                self.on &= now - stop < 2.5;
            }
        }
        self.on
    }
}

/// Newer builds of Windows no longer keep those notes where a program can read them. There a
/// sharing program is known by its threads: one that runs the part of Windows that captures screens,
/// or one that takes the sound of what is shared. Browsers also capture while a screen is being
/// chosen, so with them the graphics card has to encode video at the same time.
#[derive(Default)]
struct Streams {
    /// Processes that have loaded it, and where; it stays loaded until they end.
    able: Vec<(u32, Range<usize>)>,
    /// Programs with a capture that was seen only once so far: maybe just a preview.
    maybe: Vec<&'static str>,
    /// The others, the one that waits longest for its next check first.
    rest: Vec<u32>,
    encoders: Option<Encoders>,
    /// Programs that share, and for how many looks nothing was encoded.
    on: Vec<(&'static str, u8)>,
}
/// A still picture needs no encoding for a while, others only change the window.
fn quiet(name: &str) -> u8 {
    if chooses(name) { 3 } else { 2 }
}
/// Processes that are checked in one look.
const CHECKS: usize = 5;
impl Streams {
    fn look(&mut self) {
        let all: Vec<(u32, &str)> = processes().iter().filter_map(|(p, f)| Some((*p, sharer(stem(f))?))).collect();
        self.able.retain(|p| all.iter().any(|a| a.0 == p.0));
        // A browser can have dozens of processes and listing what one has loaded is slow: a few at a time.
        self.rest.retain(|p| all.iter().any(|a| a.0 == *p));
        let new: Vec<u32> = all.iter().map(|a| a.0).filter(|p| !self.able.iter().any(|a| a.0 == *p) && !self.rest.contains(p)).collect();
        self.rest.splice(0..0, new);
        for p in self.rest.drain(..self.rest.len().min(CHECKS)).collect::<Vec<_>>() {
            match capturer(p) {
                Some(at) => self.able.push((p, at)),
                None => self.rest.push(p),
            }
        }
        if self.able.is_empty() {
            self.encoders = None;
            self.update(vec![]);
            return;
        }
        let name = |p: u32| all.iter().find(|a| a.0 == p).map(|a| a.1);
        let (mut sure, mut maybe) = (vec![], vec![]);
        for (pid, sign) in signs(&self.able) {
            let Some(n) = name(pid) else { continue };
            if sign == Sign::Sound && !chooses(n) { sure.push(n) } else { maybe.push(n) }
        }
        // Browsers capture in one process and encode in another.
        let browser = maybe.iter().any(|n| chooses(n));
        let busy: Vec<&str> = match &self.encoders {
            Some(e) if browser => e.busy().into_iter().filter_map(name).collect(),
            // The first look only starts the measurement.
            _ => {
                self.encoders = browser.then(Encoders::new).flatten();
                vec![]
            }
        };
        self.update(self.judge(sure, &maybe, &busy));
        self.maybe = maybe;
    }
    fn judge(&self, sure: Vec<&'static str>, maybe: &[&'static str], busy: &[&str]) -> Vec<&'static str> {
        let known = |n: &&'static str| if chooses(n) { busy.contains(n) } else { self.maybe.contains(n) };
        sure.into_iter().chain(maybe.iter().copied().filter(known)).collect()
    }
    fn update(&mut self, now: Vec<&'static str>) {
        for s in &mut self.on {
            s.1 = if now.contains(&s.0) { 0 } else { s.1 + 1 };
        }
        self.on.retain(|s| {
            let stay = s.1 < quiet(s.0);
            if !stay {
                crate::log(&format!("screen: {} stopped", s.0));
            }
            stay
        });
        for n in now {
            if !self.on.iter().any(|s| s.0 == n) {
                crate::log(&format!("screen: {n} shares it, seen by its threads"));
                self.on.push((n, 0));
            }
        }
    }
}
#[derive(PartialEq, Debug)]
enum Sign {
    Picture,
    Sound,
}
#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    fn NtQueryInformationThread(thread: HANDLE, class: i32, into: *mut core::ffi::c_void, size: u32, used: *mut u32) -> i32;
}
const START_ADDRESS: i32 = 9;

/// Threads of these processes that show a running capture. Only their names and where they began.
fn signs(of: &[(u32, Range<usize>)]) -> Vec<(u32, Sign)> {
    let mut v = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0).map(Closed) else { return v };
        let mut e = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let mut more = Thread32First(s.0, &mut e).is_ok();
        while more {
            if let Some((pid, at)) = of.iter().find(|p| p.0 == e.th32OwnerProcessID) {
                if let Ok(t) = OpenThread(THREAD_QUERY_INFORMATION, false, e.th32ThreadID).map(Closed) {
                    let mut start = 0usize;
                    if NtQueryInformationThread(t.0, START_ADDRESS, &mut start as *mut _ as _, size_of::<usize>() as u32, std::ptr::null_mut()) >= 0 && at.contains(&start) {
                        v.push((*pid, Sign::Picture));
                    }
                    if let Ok(n) = GetThreadDescription(t.0) {
                        if String::from_utf16_lossy(n.as_wide()).starts_with("Soundshare") {
                            v.push((*pid, Sign::Sound));
                        }
                        LocalFree(Some(HLOCAL(n.0 as _)));
                    }
                }
            }
            more = Thread32Next(s.0, &mut e).is_ok();
        }
    }
    v
}
/// Where the process has the part of Windows that captures screens.
fn capturer(pid: u32) -> Option<Range<usize>> {
    unsafe {
        let s = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid).map(Closed).ok()?;
        let mut e = MODULEENTRY32W { dwSize: size_of::<MODULEENTRY32W>() as u32, ..Default::default() };
        let mut more = Module32FirstW(s.0, &mut e).is_ok();
        while more {
            let n = e.szModule.iter().position(|c| *c == 0).unwrap_or(e.szModule.len());
            if String::from_utf16_lossy(&e.szModule[..n]).eq_ignore_ascii_case("GraphicsCapture.dll") {
                let at = e.modBaseAddr as usize;
                return Some(at..at + e.modBaseSize as usize);
            }
            more = Module32NextW(s.0, &mut e).is_ok();
        }
    }
    None
}

#[derive(Default)]
struct Shares {
    streams: Streams,
    /// Every other look is enough for those.
    odd: bool,
    looks: HashMap<String, Look>,
    others: Vec<String>,
}
impl Shares {
    fn look(&mut self) -> Vec<String> {
        let now = seconds(unsafe { GetSystemTimeAsFileTime() });
        let mut on = vec![];
        let mut running = None;
        self.odd = !self.odd;
        // Nothing is measured while a game hides the island.
        if self.odd && WATCHED.load(Ordering::Relaxed) {
            self.streams.look();
        }
        on.extend(self.streams.on.iter().map(|s| s.0.to_string()));
        for (file, start, stop) in captures() {
            let Some(name) = sharer(&file) else {
                if stop.is_none() && !self.others.contains(&file) {
                    crate::log(&format!("screen: {file} looks at it, not counted as sharing"));
                    self.others.push(file);
                }
                continue;
            };
            // After a crash the note of Windows stays open, so the program must have been there at the time.
            let stop = stop.or_else(|| (!running.get_or_insert_with(processes).iter().any(|p| stem(&p.1).eq_ignore_ascii_case(&file) && born(p.0).is_none_or(|b| b <= start)) && !file.contains('_')).then_some(start));
            let l = self.looks.entry(file).or_default();
            let was = l.on;
            if l.step(now, start, stop, chooses(name)) {
                on.push(name.to_string());
            }
            if was != l.on {
                crate::log(&format!("screen: {name} {}", if l.on { "shares it" } else { "stopped" }));
            }
        }
        on.sort();
        on.dedup();
        on
    }
}
fn seconds(f: FILETIME) -> f64 {
    (((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64) as f64 / 1e7
}
fn born(pid: u32) -> Option<f64> {
    let p = process(pid)?;
    let (mut born, mut x) = (FILETIME::default(), [FILETIME::default(); 3]);
    let [a, b, c] = &mut x;
    unsafe { GetProcessTimes(p.0, &mut born, a, b, c) }.ok()?;
    Some(seconds(born))
}

struct Key(HKEY);
impl Key {
    fn open(at: HKEY, path: &str) -> Option<Key> {
        let mut k = HKEY::default();
        unsafe { RegOpenKeyExW(at, &HSTRING::from(path), None, KEY_READ, &mut k) }.is_ok().then_some(Key(k))
    }
    fn children(&self) -> Vec<String> {
        (0..).map_while(|i| {
            let (mut b, mut n) = ([0u16; 512], 512);
            unsafe { RegEnumKeyExW(self.0, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None) }.is_ok().then(|| String::from_utf16_lossy(&b[..n as usize]))
        }).collect()
    }
    fn time(&self, name: PCWSTR) -> Option<u64> {
        let (mut v, mut n) = (0u64, 8);
        unsafe { RegGetValueW(self.0, None, name, RRF_RT_REG_QWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) }.is_ok().then_some(v)
    }
}
impl Drop for Key {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// What Windows notes about programs that capture the screen: the file or package name, when it
/// last began and, unless it still runs, when it ended. The newest note of every name.
fn captures() -> Vec<(String, f64, Option<f64>)> {
    let mut all: HashMap<String, (f64, Option<f64>)> = HashMap::new();
    for kind in ["graphicsCaptureProgrammatic", "graphicsCaptureWithoutBorder"] {
        let base = format!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\{kind}");
        for (path, files) in [(base.clone(), false), (base + "\\NonPackaged", true)] {
            let Some(k) = Key::open(HKEY_CURRENT_USER, &path) else { continue };
            for c in k.children().into_iter().filter(|c| c != "NonPackaged") {
                let Some(e) = Key::open(k.0, &c) else { continue };
                let (Some(start), Some(stop)) = (e.time(w!("LastUsedTimeStart")), e.time(w!("LastUsedTimeStop"))) else { continue };
                if start == 0 {
                    continue;
                }
                let new = (start as f64 / 1e7, (stop != 0).then_some(stop as f64 / 1e7));
                let old = all.entry(if files { stem(&c).to_lowercase() } else { c.to_lowercase() }).or_insert(new);
                // One that still runs wins over an older or a finished one.
                if (new.1.is_none(), new.0) > (old.1.is_none(), old.0) {
                    *old = new;
                }
            }
        }
    }
    all.into_iter().map(|(n, (a, b))| (n, a, b)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sharing_is_told_from_choosing() {
        // An ordinary program: at once, and off soon after the end.
        let mut l = Look::default();
        assert!(!l.step(100.5, 100.0, None, false));
        assert!(l.step(102.0, 100.0, None, false));
        assert!(l.step(131.0, 100.0, Some(130.0), false));
        assert!(l.step(132.0, 131.5, None, false), "another window was picked");
        assert!(!l.step(143.0, 131.5, Some(140.0), false));
        // A single picture never counts.
        assert!(!l.step(201.0, 200.0, Some(200.1), false));

        // A browser: the list of screens first, then the real thing.
        let mut l = Look::default();
        assert!(!l.step(110.0, 100.0, None, true));
        assert!(!l.step(111.0, 100.0, Some(110.5), true));
        assert!(!l.step(114.0, 113.5, None, true));
        assert!(l.step(115.5, 113.5, None, true));
        // Only the list, closed without a choice.
        let mut l = Look::default();
        l.step(110.0, 100.0, None, true);
        assert!(!l.step(130.0, 100.0, Some(111.0), true));
        assert!(!l.step(140.0, 135.0, None, true));
    }

    #[test]
    fn a_still_screen_is_still_shared() {
        let mut s = Streams::default();
        s.update(vec!["Discord"]);
        s.update(vec![]);
        assert_eq!(s.on.len(), 1);
        s.update(vec!["Discord", "Discord"]);
        assert_eq!(s.on, [("Discord", 0)]);
        (0..2).for_each(|_| s.update(vec![]));
        assert!(s.on.is_empty());
    }

    #[test]
    fn a_capture_has_to_last() {
        let mut s = Streams::default();
        assert!(s.judge(vec![], &["Discord", "Chrome"], &[]).is_empty());
        s.maybe = vec!["Discord", "Chrome"];
        assert_eq!(s.judge(vec![], &["Discord", "Chrome"], &[]), ["Discord"]);
        assert_eq!(s.judge(vec![], &["Chrome"], &["Chrome", "Edge"]), ["Chrome"]);
        assert_eq!(Streams::default().judge(vec!["Discord"], &[], &[]), ["Discord"]);
    }

    #[test]
    fn threads_are_found_by_name_and_start() {
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let t = std::thread::spawn(move || {
            let _ = unsafe { SetThreadDescription(GetCurrentThread(), w!("Soundshare.Evnt")) };
            let _ = wait.recv();
        });
        std::thread::sleep(Duration::from_millis(200));
        let v = signs(&[(std::process::id(), 0..usize::MAX)]);
        drop(go);
        t.join().unwrap();
        assert!(v.contains(&(std::process::id(), Sign::Picture)));
        assert!(v.contains(&(std::process::id(), Sign::Sound)));
        assert!(capturer(std::process::id()).is_none());
    }

    #[test]
    fn only_known_programs_share() {
        assert_eq!(sharer("Discord"), Some("Discord"));
        assert_eq!(sharer("discordcanary"), Some("Discord"));
        assert_eq!(sharer("MSTeams_8wekyb3d8bbwe"), Some("Teams"));
        assert_eq!(sharer("91750D7E.Slack_8she8kybcnzg4"), Some("Slack"));
        for no in ["signalrgb", "obs64", "medal", "archive", "ultraaccessories", "SnippingTool"] {
            assert_eq!(sharer(no), None, "{no}");
        }
        assert_eq!(stem("C:#Users#a#AppData#Local#Discord#app-1.0.9#Discord.exe"), "Discord");
    }

    #[test]
    fn voice_stands_out_of_the_noise() {
        let mut v = Voice::default();
        assert!((0..600).all(|i| v.hear(0.004 + 0.002 * (i % 3) as f32) == 0));
        assert!(v.hear(0.2) >= 80);
        // Lit through a short pause, dark after a longer one.
        assert!(v.hear(0.004) > 0);
        assert_eq!((0..8).map(|_| v.hear(0.004)).last(), Some(0));
    }
}
