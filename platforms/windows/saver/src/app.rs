//! Waits until nobody is at the computer and music plays, then covers the screens until somebody is.
use crate::{
    audio::Audio,
    lyrics,
    media::{self, Cmd, Media},
    paint::*,
    scene::{self, Button, Cover, Now, Scene, Song},
};
use std::{
    cell::RefCell,
    path::PathBuf,
    sync::mpsc::Sender,
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Globalization::GetUserDefaultLocaleName,
        Graphics::Gdi::*,
        System::{Com::*, LibraryLoader::GetModuleHandleW, Power::*, StationsAndDesktops::*, SystemInformation::GetTickCount, SystemServices::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

/// The hidden window; `WM_CLOSE` ends the program.
const CLASS: PCWSTR = w!("UltraSaver");
const STAGE: PCWSTR = w!("UltraSaverStage");
const MEDIA: u32 = WM_APP + 1;
const LYRICS: u32 = WM_APP + 2;
const VOLUME: u32 = WM_APP + 3;
const DEVICE: u32 = WM_APP + 4;
/// A paused song keeps the screen for so long.
const PAUSED: Duration = Duration::from_secs(40);
/// A pointer that moved by less was only touched by the table.
const TOUCH: i32 = 8;

fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories");
    let _ = std::fs::create_dir_all(&d);
    d
}
/// Never with names of songs.
pub fn log(s: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("saver.log")) {
        let _ = writeln!(f, "{s}");
    }
}

#[derive(Clone, PartialEq, Debug)]
struct Config {
    on: bool,
    after: Duration,
    /// Windows does not turn the screen off meanwhile.
    awake: bool,
    lyrics: bool,
    sk: bool,
}
impl Config {
    fn read() -> Config {
        let s = std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default();
        let get = |k: &str| s.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).filter(|(n, _)| n.trim() == k).map(|(_, v)| v.trim()).last();
        let mut b = [0u16; 85];
        unsafe { GetUserDefaultLocaleName(&mut b) };
        Config {
            on: get("saver") == Some("1"),
            after: Duration::from_secs(60 * get("saver_after").and_then(|v| v.parse().ok()).filter(|n| (1..=60).contains(n)).unwrap_or(3)),
            awake: get("saver_awake") == Some("1"),
            lyrics: get("lyrics") != Some("0"),
            sk: match get("lang") {
                Some("sk") => true,
                Some("en") => false,
                _ => b[..2] == [b's' as u16, b'k' as u16],
            },
        }
    }
}

/// A song of our own, for trying it out while nothing plays.
pub fn sample(sk: bool) -> (Now, Vec<(f64, String)>) {
    let (title, lines) = if sk {
        ("Nočné mesto", ["Svetlá v oknách pomaly zhasínajú", "a mesto dýcha potichu", "Zostaň so mnou až do rána", "", "Hudba hrá", "a my sme jediní hore"])
    } else {
        ("Night City", ["Lights in the windows are fading slowly", "and the city is breathing low", "Stay with me until the morning", "", "Music plays", "and we are the only ones awake"])
    };
    let at = [3.5, 7.5, 11.0, 15.0, 15.5, 18.5];
    (Now { title: title.into(), artist: "Ultra Accessories".into(), playing: true, at: 0.0, length: 24.0 }, at.into_iter().zip(lines.map(String::from)).collect())
}
/// Its cover: a moon over hills.
pub fn sample_cover() -> Vec<u8> {
    const N: i32 = 192;
    (0..N * N).flat_map(|i| {
        let (x, y) = ((i % N) as f32 / N as f32, (i / N) as f32 / N as f32);
        let hills = [0.66 + 0.06 * (x * 9.0).sin(), 0.80 + 0.05 * (x * 7.0 + 2.0).sin()];
        let moon = (1.0 - ((x - 0.62).hypot(y - 0.34) - 0.15) * N as f32).clamp(0.0, 1.0);
        let c = if y > hills[1] { [0.07, 0.05, 0.16] } else if y > hills[0] { [0.17, 0.12, 0.34] } else { [0.34 + 0.45 * y, 0.26 + 0.25 * y, 0.66 + 0.2 * y] };
        let c = if y > hills[0] { c } else { [0, 1, 2].map(|k| c[k] + (1.0 - c[k]) * moon * 0.9) };
        [(c[2] * 255.0) as u8, (c[1] * 255.0) as u8, (c[0] * 255.0) as u8, 255]
    }).collect()
}

enum Event {
    Close,
    Settings,
    /// From the settings window: show it now.
    Show,
    Lyrics,
    Device,
    /// The screen was turned off, or other screens are connected.
    Screen,
    Leave,
    Click(i32, i32),
}
thread_local!(static QUEUE: RefCell<Vec<Event>> = const { RefCell::new(vec![]) });
thread_local!(static OVER: std::cell::Cell<Option<Button>> = const { std::cell::Cell::new(None) });
thread_local!(static POINTER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
fn push(e: Event) {
    QUEUE.with_borrow_mut(|q| q.push(e));
}
fn message(name: PCWSTR) -> u32 {
    unsafe { RegisterWindowMessageW(name) }
}
fn messages() -> (u32, u32) {
    thread_local!(static IDS: (u32, u32) = (message(w!("UltraAccessories.SettingsChanged")), message(w!("UltraAccessories.Saver"))));
    IDS.with(|i| *i)
}

extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_CLOSE => {
            push(Event::Close);
            return LRESULT(0);
        }
        WM_ENDSESSION if w.0 != 0 => push(Event::Close),
        LYRICS => push(Event::Lyrics),
        DEVICE => push(Event::Device),
        WM_DISPLAYCHANGE => push(Event::Screen),
        WM_POWERBROADCAST if w.0 as u32 == PBT_POWERSETTINGCHANGE => {
            let s = unsafe { &*(l.0 as *const POWERBROADCAST_SETTING) };
            if s.PowerSetting == GUID_CONSOLE_DISPLAY_STATE && s.Data[0] == 0 {
                push(Event::Screen);
            }
        }
        _ if m == messages().0 => push(Event::Settings),
        _ if m == messages().1 => push(Event::Show),
        _ => {}
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}
extern "system" fn stage(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        // Louder, quieter, the next song: nobody wants to go back to work.
        WM_KEYDOWN | WM_SYSKEYDOWN if !(VK_VOLUME_MUTE.0..=VK_MEDIA_PLAY_PAUSE.0).contains(&(w.0 as u16)) && w.0 != 0xE8 => push(Event::Leave),
        WM_LBUTTONDOWN => push(Event::Click(l.0 as i16 as i32, (l.0 >> 16) as i16 as i32)),
        WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_MOUSEWHEEL => push(Event::Leave),
        WM_CLOSE => push(Event::Leave),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as _),
        WM_SETCURSOR => unsafe {
            let shape = POINTER.get().then(|| LoadCursorW(None, if OVER.get().is_some() { IDC_HAND } else { IDC_ARROW }).ok()).flatten();
            SetCursor(shape);
            return LRESULT(1);
        },
        WM_ERASEBKGND => return LRESULT(1),
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    LRESULT(0)
}

fn last_input() -> u32 {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        let _ = GetLastInputInfo(&mut i);
    }
    i.dwTime
}
fn cursor() -> POINT {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    p
}
/// A film, a call with a picture or a presentation asks Windows to leave the screen on. Players of music do not.
fn watched() -> bool {
    let mut s = 0u32;
    let r = unsafe { CallNtPowerInformation(SystemExecutionState, None, 0, Some(&mut s as *mut _ as _), 4) };
    r.is_ok() && s & ES_DISPLAY_REQUIRED.0 != 0
}
/// The program in front has a whole screen for itself.
fn full() -> bool {
    unsafe {
        let h = GetForegroundWindow();
        let (mut r, mut m) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
        if h.is_invalid() || GetWindowRect(h, &mut r).is_err() || !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() {
            return false;
        }
        let z = m.rcMonitor;
        if r.left > z.left || r.top > z.top || r.right < z.right || r.bottom < z.bottom || (GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 && IsZoomed(h).as_bool()) {
            return false;
        }
        let mut b = [0u16; 64];
        let n = GetClassNameW(h, &mut b).max(0) as usize;
        !matches!(String::from_utf16_lossy(&b[..n]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "ForegroundStaging" | "UltraSwitch")
    }
}
/// The user has locked Windows, or it asks for a password.
fn locked() -> bool {
    unsafe {
        let Ok(d) = OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) else { return true };
        let (mut b, mut n) = ([0u16; 32], 0);
        let ok = GetUserObjectInformationW(HANDLE(d.0), UOI_NAME, Some(b.as_mut_ptr() as _), 64, Some(&mut n));
        let _ = CloseDesktop(d);
        ok.is_ok() && !String::from_utf16_lossy(&b).trim_end_matches('\0').eq_ignore_ascii_case("default")
    }
}
fn plugged() -> bool {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.is_ok() && s.ACLineStatus != 0
}
/// The screens, the main one first.
fn screens() -> Vec<RECT> {
    extern "system" fn add(_: HMONITOR, _: HDC, r: *mut RECT, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<RECT>)).push(*r) };
        true.into()
    }
    let mut v: Vec<RECT> = vec![];
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut v as *mut _ as _)) };
    v.sort_by_key(|r| (r.left, r.top) != (0, 0));
    v
}

/// What plays: a player, or our own song.
struct Source {
    slot: media::Slot,
    tx: Sender<Cmd>,
}
impl Source {
    fn start(h: HWND) -> Source {
        let slot = media::Slot::default();
        Source { tx: media::start(h, MEDIA, slot.clone()), slot }
    }
    fn get(&self) -> Option<Media> {
        self.slot.lock().unwrap().clone()
    }
    fn plays(&self) -> bool {
        self.slot.lock().unwrap().as_ref().is_some_and(|m| m.playing)
    }
}

/// The windows over the screens while it is shown.
struct Show {
    windows: Vec<(HWND, Canvas)>,
    scene: Scene,
    /// Began by a click in the settings, not because nobody is here.
    asked: bool,
    sample: Option<(Now, Vec<(f64, String)>)>,
    began: Instant,
    audio: Option<Audio>,
    /// Title, artist, number of the cover and whether the words are in it.
    song: (String, String, u32, bool),
    paused: Option<Instant>,
    /// The window that had the keyboard.
    front: HWND,
    got_front: bool,
    input: u32,
    at: POINT,
    moved: Option<Instant>,
    leaving: bool,
    fade: f32,
    checked: Instant,
    /// The colours the other screens were last drawn in.
    others: Option<(Rgb, Rgb)>,
    every: u32,
}

impl Show {
    fn new(input: HWND, asked: bool, sample: Option<(Now, Vec<(f64, String)>)>, awake: bool) -> Result<Show> {
        let front = unsafe { GetForegroundWindow() };
        let mut windows = vec![];
        for r in screens() {
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let made = (|| unsafe {
                let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP, STAGE, w!("Ultra Saver"), WS_POPUP, r.left, r.top, w, h, None, None, Some(GetModuleHandleW(None)?.into()), None)?;
                match Canvas::new(Out::Window(hwnd), w as u32, h as u32) {
                    Ok(c) => Ok((hwnd, c)),
                    Err(e) => {
                        let _ = DestroyWindow(hwnd);
                        Err(e)
                    }
                }
            })();
            match made {
                Ok(m) => windows.push(m),
                Err(e) if windows.is_empty() => return Err(e),
                Err(e) => log(&format!("another screen: {e}")),
            }
        }
        let Some((first, c)) = windows.first() else { return Err(E_FAIL.into()) };
        let mut every = 1;
        unsafe {
            // Sixty pictures a second are enough, whatever the screen can do.
            let mut d = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
            if EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut d).as_bool() {
                every = ((d.dmDisplayFrequency as f32 / 60.0 + 0.2) as u32).clamp(1, 4);
            }
        }
        let scene = Scene::new(c);
        let first = *first;
        let s = Show { windows, scene, asked, sample, began: Instant::now(), audio: Audio::new(input, VOLUME, DEVICE).ok(), song: Default::default(), paused: None, front, got_front: false, input: 0, at: cursor(), moved: None, leaving: false, fade: 0.0, checked: Instant::now(), others: None, every };
        unsafe {
            for (h, _) in &s.windows {
                let _ = ShowWindow(*h, SW_SHOWNOACTIVATE);
            }
            // Windows gives the keyboard only to a program that was used last; a key nobody knows is enough.
            let key = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: f, ..Default::default() } } };
            SendInput(&[key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32);
            let _ = SetForegroundWindow(first);
            if awake && plugged() {
                SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED);
            }
        }
        Ok(s)
    }
    fn leave(&mut self) {
        // The click that started it is still on its way.
        if self.began.elapsed() > Duration::from_millis(if self.asked { 700 } else { 150 }) {
            self.leaving = true;
        }
    }
    fn main(&self) -> &Canvas {
        &self.windows[0].1
    }
    fn click(&mut self, x: i32, y: i32, src: &Source) {
        let b = scene::hit(self.main(), x, y).filter(|_| self.scene.buttons > 0.3);
        let cmd = match b {
            Some(Button::Prev) => Cmd::Prev,
            Some(Button::Next) => Cmd::Next,
            Some(Button::Toggle) => Cmd::Toggle,
            _ => return self.leave(),
        };
        match &mut self.sample {
            Some((n, _)) => match b {
                Some(Button::Toggle) => n.playing = !n.playing,
                _ => n.at = 0.0,
            },
            None => drop(src.tx.send(cmd)),
        }
    }
    /// What the user does; a key that went to another window counts as well.
    fn watch(&mut self) {
        let now = Instant::now();
        let (p, t) = (cursor(), last_input());
        let same = (p.x, p.y) == (self.at.x, self.at.y);
        if self.input == 0 {
            (self.input, self.at) = (t, p);
        }
        let mine = unsafe { GetForegroundWindow() } == self.windows[0].0;
        if self.began.elapsed() < Duration::from_millis(600) {
            self.got_front |= mine;
            (self.input, self.at) = (t, p);
            return;
        }
        if self.got_front && !mine {
            // Something else was called up, by the user most likely.
            return self.leave();
        }
        if !same && ((p.x - self.at.x).abs().max((p.y - self.at.y).abs()) > TOUCH || self.moved.is_some()) {
            self.moved = Some(now);
            self.at = p;
        } else if same && t != self.input && !mine {
            self.leave();
        }
        self.input = t;
        let shown = self.moved.is_some_and(|m| m.elapsed() < Duration::from_millis(2600));
        if !shown {
            self.moved = None;
        }
        let over = if shown {
            let mut q = p;
            let _ = unsafe { ScreenToClient(self.windows[0].0, &mut q) };
            scene::hit(self.main(), q.x, q.y)
        } else {
            None
        };
        self.scene.over = over;
        // Windows asks for the shape only when the pointer moves.
        if POINTER.replace(shown) != shown || OVER.replace(over) != over {
            unsafe {
                if self.windows.iter().any(|w| w.0 == WindowFromPoint(p)) {
                    let _ = SendMessageW(self.windows[0].0, WM_SETCURSOR, None, None);
                }
            }
        }
    }
    /// Takes the song that plays and asks for its words.
    fn listen(&mut self, src: &Source, input: HWND, cfg: &Config, dt: f32) -> Now {
        if let Some((n, lines)) = &mut self.sample {
            if n.playing {
                n.at += dt as f64;
            }
            if n.at > n.length {
                n.at = 0.0;
            }
            let (now, lines) = (n.clone(), lines.clone());
            if self.song.0.is_empty() {
                self.song.0 = now.title.clone();
                let song = Song::new(self.main(), &now, Cover::Pixels(192, 192, &sample_cover()), Some(&lines));
                self.scene.play(song);
            }
            return now;
        }
        let Some(m) = src.get() else {
            // Between two songs some players are gone for a moment.
            self.paused.get_or_insert_with(Instant::now);
            return Now::default();
        };
        let now = Now { title: m.title.clone(), artist: m.artist.clone(), playing: m.playing, at: m.now(), length: m.duration };
        if now.playing {
            self.paused = None;
        } else {
            self.paused.get_or_insert_with(Instant::now);
        }
        let new = (&self.song.0, &self.song.1) != (&now.title, &now.artist);
        let words = if cfg.lyrics { lyrics::known(&now.title, &now.artist).flatten() } else { None };
        if new && cfg.lyrics && lyrics::known(&now.title, &now.artist).is_none() {
            lyrics::find(input, LYRICS, now.title.clone(), now.artist.clone(), now.length);
        }
        if new || self.song.2 != m.art_id || self.song.3 != words.is_some() {
            if new {
                self.main().forget();
            }
            self.song = (now.title.clone(), now.artist.clone(), m.art_id, words.is_some());
            let cover = m.art.as_ref().map_or(Cover::None, |a| Cover::File(a));
            let song = Song::new(self.main(), &now, cover, words.as_ref().map(|w| w.as_slice()));
            self.scene.play(song);
        }
        now
    }
    /// One picture. False when it is over.
    fn step(&mut self, src: &Source, input: HWND, cfg: &Config, dt: f32) -> Result<bool> {
        self.watch();
        let now = self.listen(src, input, cfg, dt);
        if self.paused.is_some_and(|p| p.elapsed() > PAUSED) {
            self.leaving = true;
        }
        if self.checked.elapsed() > Duration::from_secs(1) {
            self.checked = Instant::now();
            if locked() {
                return Ok(false);
            }
            for (h, _) in &self.windows {
                // Our own bubbles like to be on top as well.
                let _ = unsafe { SetWindowPos(*h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
            }
        }
        self.fade = (self.fade + if self.leaving { -dt / 0.28 } else { dt / 0.7 }).clamp(0.0, 1.0);
        if self.leaving && self.fade <= 0.0 {
            return Ok(false);
        }
        // Loud music is not always 1, quiet one is not nothing.
        let level = if self.sample.is_some() { 0.35 + 0.25 * (now.at as f32 * 7.0).sin().max(0.0) } else { self.audio.as_ref().map_or(0.0, |a| a.peak().sqrt()) };
        let (main, rest) = self.windows.split_first().unwrap();
        self.scene.step(&main.1, dt, now, if self.scene_plays() { level } else { 0.0 }, self.moved.is_some() && !self.leaving);
        let (a, b) = self.scene.colours();
        // The other screens are drawn only while the colours blend from one song to the next.
        let close = |x: Rgb, y: Rgb| (0..3).all(|i| (x[i] - y[i]).abs() < 0.004);
        let fresh = self.others.is_none_or(|(x, y)| !close(x, a) || !close(y, b));
        if fresh {
            self.others = Some((a, b));
        }
        for (_, c) in rest {
            c.opacity(crate::words::soft(self.fade));
            if fresh {
                c.frame(0, |c| scene::backdrop(c, a, b, None, 0.0), |_| {})?;
            }
        }
        main.1.opacity(crate::words::soft(self.fade));
        main.1.frame(self.every, |c| self.scene.back(c), |c| self.scene.front(c))?;
        Ok(true)
    }
    fn scene_plays(&self) -> bool {
        self.sample.as_ref().is_none_or(|s| s.0.playing) && self.paused.is_none()
    }
}
impl Drop for Show {
    fn drop(&mut self) {
        unsafe {
            SetThreadExecutionState(ES_CONTINUOUS);
            if GetForegroundWindow() == self.windows[0].0 && IsWindow(Some(self.front)).as_bool() {
                let _ = SetForegroundWindow(self.front);
            }
            for (h, c) in self.windows.drain(..) {
                drop(c);
                let _ = DestroyWindow(h);
            }
        }
        POINTER.set(false);
        OVER.set(None);
    }
}

fn pump() -> Vec<Event> {
    let mut m = MSG::default();
    unsafe {
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    QUEUE.take()
}
fn rest(ms: u32) {
    unsafe { MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
}

/// Shows it until somebody comes back. False when the program is to end.
fn show(input: HWND, src: &Source, cfg: &mut Config, asked: bool) -> bool {
    if asked {
        // What plays is known a moment after the program has started.
        let end = Instant::now() + Duration::from_millis(1500);
        while !src.plays() && Instant::now() < end {
            for e in pump() {
                if let Event::Close = e {
                    return false;
                }
            }
            rest(30);
        }
    }
    let sample = (asked && !src.plays()).then(|| sample(cfg.sk));
    let mut s = match Show::new(input, asked, sample, cfg.awake) {
        Ok(s) => s,
        Err(e) => {
            log(&format!("cannot be shown: {e}"));
            return true;
        }
    };
    let mut last = Instant::now();
    loop {
        for e in pump() {
            match e {
                Event::Close => return false,
                Event::Settings => *cfg = Config::read(),
                Event::Leave => s.leave(),
                Event::Click(x, y) => s.click(x, y, src),
                // The notice of the state of the screen comes once at the start, too, but never as off.
                Event::Screen if s.began.elapsed() > Duration::from_secs(1) => return true,
                Event::Device => {
                    if let Some(a) = &mut s.audio {
                        a.reconnect();
                    }
                }
                _ => {}
            }
        }
        let dt = last.elapsed().as_secs_f32().min(0.2);
        last = Instant::now();
        match s.step(src, input, cfg, dt) {
            Ok(true) => {}
            Ok(false) => return true,
            Err(e) => {
                log(&format!("drawing ended: {e}"));
                return true;
            }
        }
        // Where nothing waits for the screen.
        if last.elapsed() < Duration::from_millis(3) {
            rest(8);
        }
    }
}

fn run(now: bool) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let mut cfg = Config::read();
        if now {
            if let Ok(h) = FindWindowW(CLASS, None) {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                let _ = AllowSetForegroundWindow(pid);
                return PostMessageW(Some(h), messages().1, WPARAM(0), LPARAM(0));
            }
        } else {
            // A newer copy takes over.
            for _ in 0..40 {
                let Ok(h) = FindWindowW(CLASS, None) else { break };
                let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                std::thread::sleep(Duration::from_millis(50));
            }
            if !cfg.on {
                return Ok(());
            }
        }
        let module: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: module, lpszClassName: CLASS, ..Default::default() });
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(stage), hInstance: module, lpszClassName: STAGE, ..Default::default() });
        // Not a message-only window: these get no broadcasts.
        let input = CreateWindowExW(WS_EX_TOOLWINDOW, CLASS, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(module), None)?;
        let _ = RegisterPowerSettingNotification(HANDLE(input.0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        if now {
            show(input, &Source::start(input), &mut cfg, true);
            return Ok(());
        }
        let mut src: Option<Source> = None;
        // Nobody is here only since it was closed.
        let mut closed = GetTickCount();
        loop {
            let mut asked = false;
            for e in pump() {
                match e {
                    Event::Close => return Ok(()),
                    Event::Settings => {
                        cfg = Config::read();
                        if !cfg.on {
                            return Ok(());
                        }
                    }
                    Event::Show => asked = true,
                    _ => {}
                }
            }
            let t = GetTickCount();
            let idle = Duration::from_millis(t.wrapping_sub(last_input()).min(t.wrapping_sub(closed)) as u64);
            // Players are asked only when it is nearly time, and not by a computer in use.
            let near = idle + Duration::from_secs(5) >= cfg.after;
            if near || asked {
                src.get_or_insert_with(|| Source::start(input));
            }
            let time = idle >= cfg.after && src.as_ref().is_some_and(Source::plays) && !watched() && !full() && !locked();
            if let Some(s) = src.as_ref().filter(|_| time || asked) {
                if !show(input, s, &mut cfg, asked) || !cfg.on {
                    return Ok(());
                }
                closed = GetTickCount();
                continue;
            }
            rest(if near { 2000 } else { (cfg.after - idle).as_millis().clamp(1000, 60_000) as u32 });
        }
    }
}

/// `--now`: shows it at once, with our own song where nothing plays. Nothing: waits, and ends at once where it is off.
pub fn main(args: &[String]) {
    std::panic::set_hook(Box::new(|p| log(&format!("crash: {p}"))));
    #[cfg(feature = "shots")]
    if let [a, dir, rest @ ..] = args {
        if a == "--shots" {
            return crate::shots::run(dir, rest).unwrap();
        }
    }
    if let Err(e) = run(args.first().is_some_and(|a| a == "--now")) {
        log(&format!("stopped: {e}"));
    }
}
