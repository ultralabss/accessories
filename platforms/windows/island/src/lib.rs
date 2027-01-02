//! Ultra Island: a Dynamic Island for Windows 11 
mod audio;
#[path = "../../viewer/src/types.rs"]
mod viewer;
#[path = "../../text/src/types.rs"]
mod text;
mod capture;
mod config;
mod discord;
mod icons;
mod lyrics;
#[path = "../../drop/src/account/web.rs"]
#[allow(dead_code)]
mod web;
mod files;
mod fullscreen;
mod gfx;
mod guests;
mod headset;
mod media;
mod news;
mod notify;
mod privacy;
#[cfg(feature = "shots")]
mod shots;
mod shelf;
mod slide;
mod under;
mod snap;
mod sound;
mod system;
mod view;
mod micmute;
mod vpn;

use gfx::{Consts, Gfx, Target};
use config::Config;
use fullscreen::{State, POLL};
use media::Cmd;
use shelf::Shelf;
use slide::{Act, Slide, Way};
use sound::Sound;
use serde_json::json;
use std::{
    cell::RefCell,
    collections::VecDeque,
    io::Write,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicIsize, Ordering},
        mpsc::Sender,
    },
    time::{Duration, Instant},
};
use view::{Action, Mode, Model, Pen, CANVAS, TOP};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Globalization::*,
        Graphics::{Dwm::DwmFlush, Gdi::*},
        System::{DataExchange::AddClipboardFormatListener, LibraryLoader::GetModuleHandleW, Ole::OleInitialize, Power::*, SystemInformation::GetLocalTime, Threading::{CreateMutexW, WaitForSingleObject}},
        UI::{Accessibility::{SetWinEventHook, HWINEVENTHOOK}, Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

/// After a full screen, until the glass looks at the desktop again.
const CALM: Duration = Duration::from_millis(250);
const WM_BACKGROUND: u32 = WM_APP + 1;
const WM_MEDIA: u32 = WM_APP + 2;
const WM_VOLUME: u32 = WM_APP + 3;
const WM_AUDIODEV: u32 = WM_APP + 4;
const WM_TRAY: u32 = WM_APP + 5;
const WM_APPBAR: u32 = WM_APP + 6;
const WM_THUMB: u32 = WM_APP + 7;
const WM_HEADSET: u32 = WM_APP + 8;
const WM_LOAD: u32 = WM_APP + 9;
const WM_PRIVACY: u32 = WM_APP + 10;
const WM_SHOT: u32 = WM_APP + 11;
const WM_DISCORD: u32 = WM_APP + 12;
const WM_LYRICS: u32 = WM_APP + 13;
const WM_TOAST: u32 = WM_APP + 14;

pub fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn log(s: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("island.log")) {
        let _ = writeln!(f, "{s}");
    }
}

// The window procedure only queues; the main loop owns all state, so nested
// messages (menus, SetWindowPos) can never re-enter it.
enum Event {
    Island(u32, WPARAM, LPARAM),
    Shot,
    Drop(files::Drop),
}
thread_local!(static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) });
static INPUT: AtomicIsize = AtomicIsize::new(0);
/// Something took the mouse, which is how every drag begins.
static CAPTURED: AtomicBool = AtomicBool::new(false);
/// Ended by the user in the menu, not by a newer copy or by Windows.
static QUIT: AtomicBool = AtomicBool::new(false);

fn push(e: Event) {
    EVENTS.with_borrow_mut(|q| q.push_back(e));
}

extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if h.0 as isize == INPUT.load(Ordering::Relaxed) {
        match m {
            WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_RBUTTONUP | WM_MOUSEWHEEL | WM_CAPTURECHANGED | WM_DISPLAYCHANGE | WM_DPICHANGED | WM_POWERBROADCAST | WM_TIMECHANGE | WM_HOTKEY | WM_CLIPBOARDUPDATE | WM_BACKGROUND..=WM_TOAST => {
                push(Event::Island(m, w, l));
                return LRESULT((m == WM_POWERBROADCAST) as _);
            }
            WM_INPUT => {
                if snap::is_shot(l) {
                    push(Event::Shot);
                }
            }
            WM_COPYDATA => return LRESULT(news::take(h, l)),
            _ if m == snap::message() => push(Event::Shot),
            WM_SETCURSOR if l.0 as u32 & 0xffff == HTCLIENT => {
                point();
                return LRESULT(1);
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as _),
            WM_CLOSE | WM_ENDSESSION => {
                unsafe { PostQuitMessage(0) };
                return LRESULT(0);
            }
            _ if m == taskbar_created() || m == reopen() || m == connect() || m == focus() || m == guests::message() || m == leave() || m == config::changed_message() => push(Event::Island(m, w, l)),
            _ => {}
        }
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}
/// Whether a click where the pointer is does something.
static HAND: AtomicBool = AtomicBool::new(false);
fn point() {
    unsafe {
        let _ = SetCursor(LoadCursorW(None, if HAND.load(Ordering::Relaxed) { IDC_HAND } else { IDC_ARROW }).ok());
    }
}
extern "system" fn on_capture(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    CAPTURED.store(true, Ordering::Relaxed);
}
/// The picture Windows hangs on the pointer while files are dragged.
fn drag_image() -> bool {
    unsafe { FindWindowW(w!("SysDragImage"), None).is_ok_and(|h| IsWindowVisible(h).as_bool()) }
}
/// Also true for a click that began and ended since the last question.
fn clicked() -> bool {
    unsafe { [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].into_iter().fold(false, |b, k| GetAsyncKeyState(k.0 as i32) != 0 || b) }
}
fn button_down() -> bool {
    unsafe { [VK_LBUTTON, VK_RBUTTON].into_iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0) }
}
/// The helpers count what was open before the restart; sent back to them it opens that again.
const REOPEN: PCWSTR = w!("UltraAccessories.Reopen");
/// How long it is offered; the settings have the same button for later.
const OFFER: Duration = Duration::from_secs(20);
/// How long a new picture of the screen waits for the pointer.
const SHOWN_SHOT: Duration = Duration::from_millis(6500);
fn reopen() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(REOPEN) })
}
fn taskbar_created() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

const MICROPHONE: PCWSTR = w!("UltraAccessories.Microphone");

/// The search plans a restart and carries it out; here is only the countdown. It sends the seconds
/// that are left (0: nothing is planned) and what comes then; back go 0 to ask, 1 to cancel, 2 for
/// five minutes more.
const LEAVE: PCWSTR = w!("UltraAccessories.Leave");
const SEARCH: PCWSTR = w!("UltraSearch");
fn leave() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(LEAVE) })
}
/// From the settings: 1 asks Discord whether we may see the call, 2 forgets that permission.
fn connect() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.Discord")) })
}
/// The helpers keep the modes of silence and write which one is on; sent to them with 1 it ends.
const FOCUS: PCWSTR = w!("UltraAccessories.Mode");
const HELPERS: PCWSTR = w!("UltraHelpers");
fn focus() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(FOCUS) })
}
/// The mode that is on, and whether it wants silence.
fn read_focus() -> Option<(view::Focus, bool)> {
    unsafe { FindWindowW(HELPERS, None).ok()? };
    parse_focus(&std::fs::read_to_string(data_dir().join("mode.txt")).ok()?)
}
fn parse_focus(s: &str) -> Option<(view::Focus, bool)> {
    let get = |k: &str| s.trim_start_matches('\u{feff}').lines().find_map(|l| l.split_once('=').filter(|p| p.0.trim() == k).map(|p| p.1.trim()));
    let id = get("id").filter(|i| !i.is_empty())?.to_string();
    let rgb = get("color").and_then(|c| u32::from_str_radix(c.strip_prefix('#')?, 16).ok()).unwrap_or(0x8e7bff);
    let color = [rgb >> 16, rgb >> 8, rgb].map(|v| (v & 255) as f32 / 255.0);
    Some((view::Focus { id, name: get("name").unwrap_or("").chars().take(60).collect(), icon: icons::of_mode(get("icon").unwrap_or("")), color }, get("silent") == Some("1")))
}
/// 1 while the screen is shared, for the mode that is meant for it.
const SHARING: PCWSTR = w!("UltraAccessories.Sharing");

/// From here on it cannot be overlooked.
const SOON: f32 = 60.0;

/// Sends a registered message to the top bar; false when there is none.
fn tell_bar(name: PCWSTR, w: usize) -> bool {
    tell(w!("UltraBarInput"), Some(w!("Ultra Bar input")), name, w)
}
fn tell(class: PCWSTR, title: Option<PCWSTR>, name: PCWSTR, w: usize) -> bool {
    unsafe {
        let Ok(h) = FindWindowW(class, title.unwrap_or(PCWSTR::null())) else { return false };
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        // It may open a menu, which has to come to the front.
        let _ = AllowSetForegroundWindow(pid);
        PostMessageW(Some(h), RegisterWindowMessageW(name), WPARAM(w), LPARAM(0)).is_ok()
    }
}

#[derive(Clone, Copy)]
pub struct Spring {
    pub x: f32,
    v: f32,
    pub to: f32,
}
impl Spring {
    pub fn at(x: f32) -> Self {
        Spring { x, v: 0.0, to: x }
    }
    pub fn step(&mut self, dt: f32, k: f32, damp: f32) -> bool {
        let n = (dt / 0.004).ceil().max(1.0);
        for _ in 0..n as u32 {
            self.v += ((self.to - self.x) * k - self.v * damp) * dt / n;
            self.x += self.v * dt / n;
        }
        if (self.to - self.x).abs() < 0.02 && self.v.abs() < 0.5 {
            (self.x, self.v) = (self.to, 0.0);
            return false;
        }
        true
    }
}

fn local_time() -> (String, [String; 3]) {
    let mut b = [0u16; 96];
    unsafe {
        let n = GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, None, None, Some(&mut b));
        let t = String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]);
        let locale = if slovak() { w!("sk-SK") } else { w!("en-GB") };
        let mut part = |f: PCWSTR| {
            let n = GetDateFormatEx(locale, ENUM_DATE_FORMATS_FLAGS(0), None, f, Some(&mut b), PCWSTR::null());
            String::from_utf16_lossy(&b[..(n - 1).max(0) as usize])
        };
        let month = part(w!("MMM"));
        let mut c = month.trim_end_matches('.').chars();
        let month = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
        (t, [part(w!("d'.'")), month, part(w!("yyyy"))])
    }
}
fn battery() -> Option<(u8, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()? };
    (s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then_some((s.BatteryLifePercent, s.ACLineStatus == 1))
}
static SLOVAK: AtomicBool = AtomicBool::new(false);
pub fn slovak() -> bool {
    SLOVAK.load(Ordering::Relaxed)
}
fn set_language(lang: &str) {
    let mut b = [0u16; 85];
    unsafe { GetUserDefaultLocaleName(&mut b) };
    let sk = match lang {
        "sk" => true,
        "en" => false,
        _ => b[0] == b's' as u16 && b[1] == b'k' as u16,
    };
    SLOVAK.store(sk, Ordering::Relaxed);
}

struct App {
    render: HWND,
    input: HWND,
    gfx: Gfx,
    d: Model,
    audio: Option<audio::Audio>,
    audio_try: Instant,
    peak_at: Instant,
    peak: f32,
    cfg: Config,
    clipboard: Option<Instant>,
    /// Running since, and seconds collected before that.
    stopwatch: Option<(Option<Instant>, f32)>,
    ringing: bool,
    /// The low level was announced: headphones, this computer.
    low: (bool, bool),
    headset_seen: Instant,
    /// Stays open until then without the pointer, for example while files are dragged.
    hold: Option<Instant>,
    /// Watches where a drag goes; false once it turned out to carry no files.
    drag: Option<bool>,
    /// Pressed on a file: where, and what to drag out.
    grip: Option<((f32, f32), Action)>,
    /// Pressed on the dots: where and when. Held or moved, it splits the island.
    dots: Option<((f32, f32), Instant)>,
    /// The page the island was split on.
    pick: Option<Mode>,
    /// Seen by screen capture until then.
    exposed: Option<Instant>,
    minute: (u8, u8),
    /// Last reading, also while it is turned off in the settings.
    headset: Option<(u8, bool)>,
    media_tx: Sender<Cmd>,
    media_slot: media::Slot,
    bg_slot: capture::Slot,
    bg: Vec<u8>,
    /// Window rectangle in screen pixels and pixels per dip.
    area: RECT,
    scale: f32,

    mode: Mode,
    prev: Mode,
    /// 0..1 progress of the change from `prev` to `mode`.
    fade: f32,
    size: [Spring; 3],
    art: [Spring; 4],
    glass: Spring,
    light: Spring,
    tint: Spring,
    /// 0 floating .. 1 joined to the screen edge
    attach: Spring,
    /// 0 on screen .. 1 above it
    away: Spring,
    /// 1 while a strip of it stays in sight when it is away
    peek: Spring,
    /// A window lies under it, and the place it takes at rest.
    covered: bool,
    span: (i32, i32),
    looked: Instant,
    doubt: under::Doubt,
    /// The pointer that calls it from the edge, and until when it waits for it.
    edge: under::Edge,
    called: Option<Instant>,
    /// 1 while the mouse button holds the island down
    press: Spring,
    /// 0 the small island is inside the main one .. 100 beside it
    split: Spring,
    /// Size of the small island, and 1 while it lists the programs that use the microphone.
    side: [Spring; 2],
    tip: Spring,
    /// The same for the one on the left, which shows VPNs.
    left_split: Spring,
    left: [Spring; 2],
    left_tip: Spring,
    /// Moves the list beside the music.
    roll: Spring,
    /// How brightly the microphone is lit.
    voice: Spring,
    /// Their processes, and what the top bar was told about them.
    pids: Vec<u32>,
    /// Connected VPNs and since when.
    vpn: Vec<(String, Option<u64>)>,
    /// When they began to take turns.
    turns: Option<Instant>,
    told: isize,
    /// 1 while the screen is shared
    pour: Spring,
    /// 1 while only a planned restart gives the colour
    warm: Spring,
    /// 0 one island .. 100 a part for every page
    spread: Spring,
    /// How much each part is lit under the pointer.
    lit: [Spring; view::MOST],
    /// Pages that float beside the open one: where, and how big (0 none .. 100).
    orbs: [[Spring; 3]; view::MOST],
    /// 1 while Alt divides the island into zones.
    zones: Spring,
    /// Alt was up since the island has opened.
    alt: bool,
    discord: discord::Control,
    guests: guests::Guests,
    /// The channel of the call and since when.
    call: Option<(String, Instant)>,
    /// The song whose words were looked for, and the line that is sung.
    asked: (String, String),
    line: Option<usize>,
    /// The mode that is on wants no sounds.
    silent: bool,
    shares: bool,

    expanded: Option<Mode>,
    transient: Option<(Mode, Instant)>,
    /// Until when it offers to reopen what was open before the restart.
    offer: Option<Instant>,
    /// When the computer restarts and the like, and the window that will do it.
    leave: Option<(Instant, u8, isize)>,
    /// Until when its buttons are out.
    leave_out: Option<Instant>,
    warned: bool,
    /// Until when the last picture of the screen is there.
    shot: Option<Instant>,
    hover: bool,
    /// When the pointer entered or left; acted upon after a short delay.
    hover_since: Option<Instant>,
    /// Notifications that wait, the one that is shown and until when.
    toasts: VecDeque<notify::Note>,
    toast: Option<notify::Note>,
    toast_end: Instant,
    pointer: (f32, f32),
    /// How far the hit area extends past the left side of the island, dips.
    hit_x: f32,
    timer: Option<(Instant, f32)>,
    art_id: u32,
    /// Tells when something covers the whole screen and when the island is called back.
    watch: fullscreen::Watch,
    follow: fullscreen::Follow,
    /// When the glass looks at the desktop again after a full screen.
    style_at: Option<Instant>,
    screen: State,
    checked: Instant,
    /// The picture is hidden, after the island has left the screen.
    off: bool,
    /// The window for the mouse is there.
    input_on: bool,
    /// Moves the island over a program in full screen, instead of the springs.
    slide: Slide,
    /// The screen has changed; looked at when it has settled.
    moved: Option<Instant>,
    reduced: bool,
    dirty: bool,
    phase: f32,
    last: Instant,
}

impl App {
    fn new(render: HWND, input: HWND) -> Result<App> {
        let (area, scale) = place();
        unsafe {
            SetWindowPos(render, Some(HWND_TOPMOST), area.left, area.top, area.right - area.left, area.bottom - area.top, SWP_NOACTIVATE)?;
        }
        let gfx = Gfx::new(Target::Window(render), (area.right - area.left) as u32, (area.bottom - area.top) as u32)?;
        let media_slot = media::Slot::default();
        let audio = audio::Audio::new(input, WM_VOLUME, WM_AUDIODEV).map_err(|e| log(&format!("audio: {e}"))).ok();
        let (volume, muted) = audio.as_ref().and_then(|a| a.volume()).unwrap_or((0.5, false));
        let cfg = Config::load();
        set_language(&cfg.lang);
        let (time, date) = local_time();
        let (glass, cfg_attached, cfg_edge) = (cfg.glass, cfg.attached as u8 as f32, cfg.edge as u8 as f32);
        headset::ENABLED.store(cfg.headset, std::sync::atomic::Ordering::Relaxed);
        headset::start(input, WM_HEADSET);
        system::start(input, WM_LOAD);
        privacy::start(input, WM_PRIVACY);
        let discord = discord::start(input, WM_DISCORD, discord_app(&cfg));
        let shelf = Shelf::new(input, WM_THUMB, cfg.hotkey.clone());
        let mut anim = BOOL(1);
        let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anim as *mut _ as _), Default::default()) };
        let mut app = App {
            render,
            input,
            gfx,
            d: Model { sk: slovak(), time, date, battery: battery(), glass, attached: cfg.attached, bubbles: cfg.bubbles, shelf, volume, muted, alarms: cfg.alarms.clone(), setting: (7, 0), word_turn: 1.0, ..Default::default() },
            cfg,
            clipboard: None,
            stopwatch: None,
            ringing: false,
            low: (false, false),
            headset_seen: Instant::now(),
            hold: None,
            drag: None,
            grip: None,
            dots: None,
            pick: None,
            exposed: None,
            minute: {
                let t = unsafe { GetLocalTime() };
                (t.wHour as u8, t.wMinute as u8)
            },
            audio,
            audio_try: Instant::now() + Duration::from_secs(5),
            peak_at: Instant::now(),
            peak: 0.0,
            headset: None,
            media_tx: media::start(input, WM_MEDIA, media_slot.clone()),
            media_slot,
            bg_slot: Default::default(),
            bg: vec![],
            area,
            scale,
            mode: Mode::Compact,
            prev: Mode::Compact,
            fade: 0.0,
            size: [Spring::at(20.0), Spring::at(20.0), Spring::at(10.0)],
            art: [Spring::at(-68.0), Spring::at(6.0), Spring::at(20.0), Spring::at(6.0)],
            glass: Spring::at(glass as u8 as f32),
            light: Spring::at(0.0),
            tint: Spring::at(0.0),
            attach: Spring::at(cfg_attached),
            away: Spring::at(cfg_edge),
            peek: Spring::at(0.0),
            covered: false,
            span: (0, 0),
            looked: Instant::now(),
            doubt: Default::default(),
            edge: Default::default(),
            called: None,
            press: Spring::at(0.0),
            split: Spring::at(0.0),
            side: [Spring::at(71.3), Spring::at(view::SIDE_H)],
            tip: Spring::at(0.0),
            left_split: Spring::at(0.0),
            left: [Spring::at(62.0), Spring::at(view::SIDE_H)],
            left_tip: Spring::at(0.0),
            roll: Spring::at(0.0),
            voice: Spring::at(0.0),
            pour: Spring::at(0.0),
            warm: Spring::at(0.0),
            pids: vec![],
            vpn: vec![],
            turns: None,
            told: 0,
            spread: Spring::at(0.0),
            lit: [Spring::at(0.0); view::MOST],
            orbs: [[Spring::at(0.0); 3]; view::MOST],
            zones: Spring::at(0.0),
            alt: false,
            discord,
            guests: Default::default(),
            call: None,
            asked: Default::default(),
            line: None,
            silent: false,
            shares: false,
            expanded: None,
            transient: None,
            offer: None,
            leave: None,
            leave_out: None,
            warned: false,
            shot: None,
            hover: false,
            hover_since: None,
            toasts: Default::default(),
            toast: None,
            toast_end: Instant::now(),
            pointer: (-1.0, -1.0),
            hit_x: 0.0,
            timer: None,
            art_id: 0,
            watch: Default::default(),
            follow: Default::default(),
            style_at: None,
            screen: State::Shown,
            checked: Instant::now(),
            off: false,
            input_on: true,
            slide: Slide::default(),
            moved: None,
            reduced: !anim.as_bool(),
            dirty: true,
            phase: 0.0,
            last: Instant::now(),
        };
        app.apply_style();
        app.take_focus(false);
        notify::start(input, WM_TOAST);
        #[cfg(feature = "shots")]
        app.take_media();
        app.retarget();
        app.register_hotkey();
        app.tray(NIM_ADD);
        app.appbar(ABM_NEW);
        unsafe {
            let _ = ShowWindow(render, SW_SHOWNOACTIVATE);
            let _ = ShowWindow(input, SW_SHOWNOACTIVATE);
        }
        Ok(app)
    }

    fn apply_style(&mut self) {
        self.glass.to = self.d.glass as u8 as f32;
        (self.exposed, self.style_at) = (None, None);
        capture::stop();
        // Reading the picture of a running game would slow both down, so over one the glass is plain.
        let read = self.d.glass && self.screen == State::Shown;
        // Glass reads the desktop, so its own windows must be left out of the picture.
        let affinity = capture::affinity(read);
        let ok = unsafe {
            // The input window is practically invisible, so only the drawn one matters.
            let _ = SetWindowDisplayAffinity(self.input, affinity);
            SetWindowDisplayAffinity(self.render, affinity).is_ok() || !capture::hides()
        };
        if ok && read && capture::hides() {
            // The next pictures of the desktop are already without the island.
            for _ in 0..2 {
                let _ = unsafe { DwmFlush() };
            }
        }
        if !ok {
            log("window cannot be excluded from capture, glass runs without refraction");
        }
        if read && ok {
            capture::start(self.input, WM_BACKGROUND, vec![(self.area, self.bg_slot.clone())]);
        }
        if self.screen == State::Called {
            self.plain();
        }
        if !self.d.glass {
            self.light.to = 0.0;
        }
        self.dirty = true;
    }

    fn set_style(&mut self, glass: bool) {
        if self.d.glass != glass {
            self.d.glass = glass;
config::set("style", if glass { "glass" } else { "solid" });
            self.cfg.glass = glass;
            self.apply_style();
        }
    }

    /// Applies what the settings window (or this program) has written.
    fn reload(&mut self) -> Result<()> {
        let new = Config::load();
        let old = std::mem::replace(&mut self.cfg, new.clone());
        if new == old {
            return Ok(());
        }
        set_language(&new.lang);
        self.d.sk = slovak();
        (self.d.time, self.d.date) = local_time();
        self.d.alarms = new.alarms.clone();
        if new.glass != old.glass {
            self.d.glass = new.glass;
            self.apply_style();
        }
        if new.hotkey != old.hotkey {
            self.d.shelf.hotkey = new.hotkey.clone();
            self.register_hotkey();
        }
        if new.music != old.music {
            self.take_media();
        }
        // The reader notices within a minute, the island at once.
        headset::ENABLED.store(new.headset, Ordering::Relaxed);
        self.d.headset = self.headset.filter(|_| new.headset);
        if (new.mic, new.sharing, new.vpn) != (old.mic, old.sharing, old.vpn) {
            self.take_privacy();
        }
        if new.sounds != old.sounds {
            self.play(Sound::Charge);
        }
        (self.d.attached, self.d.bubbles) = (new.attached, new.bubbles);
        if (new.call, &new.discord) != (old.call, &old.discord) {
            if new.discord.is_empty() && !old.discord.is_empty() {
                self.discord.send(discord::Cmd::Forget);
            }
            self.discord.send(discord::Cmd::App(discord_app(&new)));
            self.take_call();
        }
        self.allow_toasts();
        self.check_screen(true);
        self.retarget();
        Ok(())
    }

    /// Whether notifications are looked for at all.
    fn allow_toasts(&mut self) {
        notify::ON.store(self.cfg.notify && !self.silent, Ordering::Relaxed);
        notify::DISCORD.store(self.cfg.notify_discord, Ordering::Relaxed);
        if !self.cfg.notify {
            self.toasts.clear();
            self.toast = None;
        }
    }

    fn register_hotkey(&mut self) {
        unsafe {
            let _ = UnregisterHotKey(Some(self.input), 1);
            if let Some((mods, key)) = config::parse_hotkey(&self.cfg.hotkey) {
                if let Err(e) = RegisterHotKey(Some(self.input), 1, mods, key) {
                    log(&format!("hotkey {}: {e}", self.cfg.hotkey));
                }
            }
        }
    }

    fn hidden(&self) -> bool {
        self.screen == State::Hidden
    }

    /// Follows what is on the screen: leaves for a game or a film and returns when it is called.
    fn check_screen(&mut self, now: bool) {
        if !now && self.checked.elapsed() < POLL {
            return;
        }
        self.checked = Instant::now();
        let (s, cx) = (self.scale, (self.area.left + self.area.right) / 2);
        let hw = (self.size[0].to.max(240.0) / 2.0 * s) as i32;
        let zone = RECT { left: cx - hw, top: self.area.top, right: cx + hw, bottom: self.area.top + ((self.top() + self.size[1].to) * s) as i32 };
        let busy = self.expanded.is_some() || self.pick.is_some();
        let new = if self.cfg.fullscreen_hide {
            let m = monitor();
            let new = self.watch.check(m, zone, busy);
            self.watch.leave(m);
            new
        } else {
            State::Shown
        };
        let old = std::mem::replace(&mut self.screen, new);
        if new == old {
            return;
        }
        if new == State::Hidden {
            (self.expanded, self.hover, self.hover_since, self.hold, self.dots) = (None, false, None, None, None);
            self.press.to = 0.0;
        }
        // Over the program the slide has its own ways; it begins once the usual animation has left.
        if new == State::Shown && self.slide.active() {
            if !self.slide.end(None) {
                // Out of sight by itself before the picture goes back to its place.
                self.away = Spring::at(1.0);
                let _ = self.draw();
            }
            slide::home(&self.gfx);
        } else if self.slides() {
            return self.retarget();
        }
        if old == State::Hidden {
            if std::mem::take(&mut self.off) {
                // A slide leaves the picture aside; it goes back with nothing in sight yet.
                self.away = Spring::at(1.0);
                let _ = self.draw();
                slide::home(&self.gfx);
            }
            self.raise(self.render);
        }
        if new == State::Shown && self.d.glass {
            // Graphics made just now would hold up the program that is still changing its size.
            self.style_at = Some(Instant::now() + CALM);
            self.dirty = true;
        } else {
            self.apply_style();
        }
        self.retarget();
    }

    fn raise(&self, h: HWND) {
        // What covers the screen can be topmost as well.
        let _ = unsafe { SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
    }

    /// Whether Windows moves the finished picture, as it does over a program in full screen.
    fn slides(&self) -> bool {
        self.screen != State::Shown && !self.reduced && self.gfx.slides() && (self.slide.active() || self.off)
    }

    fn step_slide(&mut self, now: Instant) -> Result<()> {
        if self.slides() {
            let way = Way { vertical: true, far: -(TOP + self.size[1].to + 26.0) * self.scale };
            match self.slide.step(&self.gfx, way, self.screen == State::Called, self.watch.ready(), now) {
                Act::Show => {
                    self.plain();
                    self.retarget();
                    self.settle();
                    self.off = false;
                    self.draw()?;
                    self.raise(self.render);
                }
                Act::Hide => {
                    self.off = true;
                    self.away = Spring::at(1.0);
                    let _ = unsafe { ShowWindow(self.render, SW_HIDE) };
                }
                Act::Keep => {}
            }
        }
        // It takes the mouse only while it is in its place, never on the way or while it is gone.
        let on = match self.screen {
            // While a window is under it, not even the edge may take a click from that.
            State::Shown => !self.covered || self.shown(),
            State::Called => !self.slide.active() && !self.off || self.slide.here(),
            State::Hidden => false,
        };
        if on != self.input_on {
            self.input_on = on;
            if on { self.raise(self.input) } else { let _ = unsafe { ShowWindow(self.input, SW_HIDE) }; }
        }
        Ok(())
    }

    /// Glass without the desktop behind it.
    fn plain(&mut self) {
        self.gfx.has_bg = false;
        self.bg.clear();
        self.light = Spring::at(0.0);
    }

    /// Ends every animation at once.
    fn settle(&mut self) {
        for s in self.size.iter_mut().chain(&mut self.art).chain([&mut self.glass, &mut self.light, &mut self.tint, &mut self.attach, &mut self.away, &mut self.peek, &mut self.press, &mut self.split, &mut self.spread, &mut self.tip, &mut self.voice, &mut self.pour, &mut self.warm, &mut self.left_split, &mut self.left_tip, &mut self.roll]).chain(&mut self.lit).chain(&mut self.side).chain(&mut self.left) {
            self.dirty |= s.x != s.to;
            *s = Spring::at(s.to);
        }
        self.fade = 1.0;
    }

    /// The shortcut: keeps what is selected in Explorer or was just copied, else opens or closes the files.
    fn stash(&mut self) {
        if self.hidden() {
            return;
        }
        let mut f = files::explorer_selection();
        if f.is_empty() && self.clipboard.is_some_and(|t| t.elapsed().as_secs() < 90) {
            f = files::from_clipboard(self.input, &Shelf::clip_dir());
        }
        // The same copied thing is taken only once.
        self.clipboard = None;
        if !f.is_empty() {
            self.stash_files(f);
        } else if self.expanded == Some(Mode::Files) {
            self.expanded = None;
            self.hold = None;
            self.retarget();
        } else {
            self.open_files(6.0);
        }
    }

    /// Shows the files and stays open for a while even without the pointer.
    fn open_files(&mut self, secs: f32) {
        if self.ringing {
            return;
        }
        self.hold = Some(Instant::now() + Duration::from_secs_f32(secs));
        if self.expanded != Some(Mode::Files) {
            self.d.shelf.refresh();
            self.expanded = Some(Mode::Files);
            self.transient = None;
            self.retarget();
        }
        self.dirty = true;
    }

    fn drop(&mut self, d: files::Drop) {
        use files::Drop::*;
        match d {
            Over => {
                self.d.shelf.over = true;
                self.open_files(1.0);
            }
            Refused => {
                self.drag = Some(false);
                self.hold = Some(Instant::now());
                self.d.shelf.over = false;
            }
            Leave => {
                self.hold = Some(Instant::now() + Duration::from_millis(500));
                self.d.shelf.over = false;
                self.dirty = true;
            }
            Files(f) => {
                self.d.shelf.over = false;
                self.stash_files(f);
            }
        }
    }

    /// Opens the files as soon as something is dragged to the middle of the top edge.
    fn follow_drag(&mut self) {
        if CAPTURED.swap(false, Ordering::Relaxed) && self.drag.is_none() {
            self.drag = Some(true);
        }
        if self.drag.is_none() {
            return;
        }
        if !button_down() {
            self.drag = None;
            return;
        }
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let a = self.area;
        let near = p.x >= a.left && p.x < a.right && p.y >= a.top && p.y < a.top + if self.waits() && !self.shown() { 2 } else { (44.0 * self.scale) as i32 };
        if near && self.drag == Some(true) && self.expanded != Some(Mode::Files) && !self.hidden() && drag_image() {
            self.open_files(1.0);
        }
    }

    /// Lets a screenshot see the island. The glass keeps its last picture of the desktop meanwhile.
    fn expose(&mut self) {
        if self.d.glass && self.screen == State::Shown && capture::hides() {
            capture::stop();
            unsafe {
                let _ = SetWindowDisplayAffinity(self.render, WDA_NONE);
                let _ = SetWindowDisplayAffinity(self.input, WDA_NONE);
            }
            self.style_at = None;
            self.exposed = Some(Instant::now() + Duration::from_secs_f32(snap::SECONDS));
        }
    }

    fn save_alarms(&mut self) {
        self.d.alarms.sort();
        self.d.alarms.dedup();
        self.cfg.alarms = self.d.alarms.clone();
        config::set("alarms", &config::alarm_list(&self.d.alarms));
        self.retarget();
    }

    fn ring(&mut self, text: String) {
        self.d.ring = text;
        self.expanded = None;
        self.hover_since = None;
        self.flash(Mode::Ring, 60.0);
        // A game in front hides the island, so do not loop a sound that has no visible off switch.
        self.ringing = true;
        sound::play(self.cfg.sounds.unwrap_or(sound::Kit::Glass), Sound::Timer, !self.hidden());
    }

    fn play(&self, s: Sound) {
        // Never over an alarm, nor into a game that hides the island.
        if let Some(kit) = self.cfg.sounds.filter(|_| !self.ringing && !self.silent && !self.hidden()) {
            sound::play(kit, s, false);
        }
    }

    fn stash_files(&mut self, f: Vec<std::path::PathBuf>) {
        let new = self.d.shelf.add(f);
        self.open_files(2.6);
        if new {
            self.play(Sound::Drop);
        }
    }

    fn silence(&mut self) {
        if std::mem::take(&mut self.ringing) {
            sound::stop();
        }
    }

    fn sync_stopwatch(&mut self) {
        let was = self.d.stopwatch.is_some();
        self.d.stopwatch = self.stopwatch.map(|(since, acc)| (acc + since.map_or(0.0, |t| t.elapsed().as_secs_f32()), since.is_some()));
        if was != self.d.stopwatch.is_some() {
            self.retarget();
        }
        self.dirty = true;
    }

    fn relocate(&mut self) -> Result<()> {
        let (area, scale) = place();
        (self.area, self.scale) = (area, scale);
        unsafe { SetWindowPos(self.render, Some(HWND_TOPMOST), area.left, area.top, area.right - area.left, area.bottom - area.top, SWP_NOACTIVATE)? };
        self.rebuild()?;
        self.apply_style();
        self.retarget();
        Ok(())
    }

    fn rebuild(&mut self) -> Result<()> {
        // A window can hold only one composition target, so release the old one first.
        // Direct2D bitmaps belong to the old device as well.
        if self.slide.active() && !self.slide.end(None) {
            self.off = true;
            self.away = Spring::at(1.0);
            let _ = unsafe { ShowWindow(self.render, SW_HIDE) };
        }
        self.d.art = None;
        if let Some(t) = &mut self.d.toast {
            t.icon.bmp = None;
        }
        if let Some(s) = &mut self.d.shot {
            s.bmp = None;
        }
        self.d.call.iter_mut().flat_map(|c| &mut c.people).for_each(|p| p.bmp = None);
        self.d.shelf.forget_bitmaps();
        self.gfx.release();
        self.gfx = Gfx::new(Target::Window(self.render), (self.area.right - self.area.left) as u32, (self.area.bottom - self.area.top) as u32)?;
        self.load_art();
        self.load_faces();
        if let (Some(t), Some(i)) = (&mut self.d.toast, self.toast.as_ref().and_then(|t| t.icon.as_ref())) {
            t.icon.bmp = self.gfx.bitmap(i.0, i.1, &i.2).ok();
        }
        if let Some(s) = &mut self.d.shot {
            s.bmp = self.gfx.bitmap(s.px.0, s.px.1, &s.px.2).ok();
        }
        self.dirty = true;
        Ok(())
    }

    fn load_art(&mut self) {
        self.d.art = self.d.media.as_ref().and_then(|m| m.art.as_ref()).and_then(|a| self.gfx.decode(a, 192).ok());
    }

    fn load_faces(&mut self) {
        for p in self.d.call.iter_mut().flat_map(|c| &mut c.people).filter(|p| p.bmp.is_none() && !p.avatar.is_empty()) {
            p.bmp = discord::face(&p.id, &p.avatar).and_then(|f| self.gfx.bitmap(f.0, f.1, &f.2).ok());
        }
    }

    /// The call as Discord tells it or, without its permission, that it uses the microphone.
    fn take_call(&mut self) {
        let (state, voice) = discord::now();
        let now = Instant::now();
        let was = self.d.call.take();
        let uses = self.d.mic.iter().any(|n| n.starts_with("Discord"));
        self.d.call = match voice.filter(|v| v.channel.is_some()) {
            _ if !self.cfg.call => None,
            Some(v) => {
                let id = v.channel.unwrap_or_default();
                if self.call.as_ref().is_none_or(|c| c.0 != id) {
                    self.call = Some((id, now));
                }
                let mut old: Vec<view::Face> = was.map_or(vec![], |c| c.people);
                let people: Vec<view::Face> = v
                    .people
                    .into_iter()
                    .map(|p| {
                        // Its picture and light stay with a person.
                        let was = old.iter().position(|o| o.id == p.id).map(|i| old.swap_remove(i)).unwrap_or_default();
                        let bmp = was.bmp.filter(|_| was.avatar == p.avatar);
                        view::Face { me: p.id == v.me, id: p.id, name: p.name, avatar: p.avatar, bmp, speaks: p.speaks, glow: was.glow, mute: p.mute, deaf: p.deaf }
                    })
                    .collect();
                let name = if v.name.is_empty() { people.iter().filter(|p| !p.me).take(3).map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ") } else { v.name };
                Some(view::Call { name, people, mute: v.mute, deaf: v.deaf, known: true, ..Default::default() })
            }
            None if uses && state != discord::State::Ok => {
                let ask = matches!(state, discord::State::Ask | discord::State::Denied | discord::State::Error | discord::State::Waiting);
                Some(view::Call { ask, waiting: state == discord::State::Waiting, ..Default::default() })
            }
            None => None,
        };
        if !self.d.call.as_ref().is_some_and(|c| c.known) {
            self.call = None;
        }
        self.time_call(now);
        self.tell_guests(state);
        self.load_faces();
        self.retarget();
    }
    /// Our widgets show the same.
    fn tell_guests(&self, state: discord::State) {
        if !self.guests.any() {
            return;
        }
        let state = if self.cfg.call { state.name() } else { "off" };
        let call = self.d.call.as_ref().filter(|c| c.known);
        let faces = call.map_or(vec![], |c| c.people.iter().map(|p| (p.id.clone(), p.avatar.clone())).collect());
        let since = self.call.as_ref().and_then(|c| std::time::SystemTime::now().checked_sub(c.1.elapsed())).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        let call = call.map(|c| {
            let people: Vec<_> = c.people.iter().map(|p| json!({"id": p.id, "avatar": p.avatar, "name": p.name, "me": p.me, "speaks": p.speaks, "mute": p.mute, "deaf": p.deaf})).collect();
            json!({"name": c.name, "since": since, "mute": c.mute, "deaf": c.deaf, "people": people})
        });
        self.guests.news(json!({"state": state, "call": call}), faces);
    }
    /// From the island and from a widget.
    fn act_call(&mut self, a: Action) {
        let Some(c) = &mut self.d.call else { return };
        self.dirty = true;
        // Discord confirms it a moment later.
        self.discord.send(match a {
            Action::CallMute if c.deaf => {
                // As in Discord itself: speaking again means hearing again.
                (c.deaf, c.mute) = (false, false);
                self.discord.send(discord::Cmd::Deaf(false));
                discord::Cmd::Mute(false)
            }
            Action::CallMute => {
                c.mute = !c.mute;
                discord::Cmd::Mute(c.mute)
            }
            Action::CallDeaf => {
                c.deaf = !c.deaf;
                discord::Cmd::Deaf(c.deaf)
            }
            _ => discord::Cmd::Leave,
        });
    }
    fn guest(&mut self, what: usize, from: isize) {
        if !guests::ours(from) {
            return;
        }
        let known = self.d.call.as_ref().is_some_and(|c| c.known);
        match what {
            0 => {
                self.guests.add(from);
                self.tell_guests(discord::now().0);
            }
            1 if known => self.act_call(Action::CallMute),
            2 if known => self.act_call(Action::CallDeaf),
            3 if known => self.act_call(Action::CallLeave),
            4 if self.cfg.call => self.discord.send(discord::Cmd::Connect),
            5 => self.guests.drop(from),
            _ => {}
        }
    }
    fn time_call(&mut self, now: Instant) {
        if let (Some(c), Some((_, since))) = (&mut self.d.call, &self.call) {
            let secs = (now - *since).as_secs_f32().floor();
            self.dirty |= secs != c.secs && matches!(self.mode, Mode::Call | Mode::Main);
            c.secs = secs;
        }
    }

    /// A mode of silence was turned on or off; `news` says so.
    fn take_focus(&mut self, news: bool) {
        let new = read_focus();
        self.silent = new.as_ref().is_some_and(|f| f.1);
        self.allow_toasts();
        let new = new.map(|f| f.0);
        let old = std::mem::replace(&mut self.d.focus, new.clone());
        let id = |f: &Option<view::Focus>| f.as_ref().map(|f| f.id.clone());
        if news && id(&old) != id(&new) {
            self.d.focus_news = match (new, old) {
                (Some(f), _) => Some((f, true)),
                (None, f) => f.map(|f| (f, false)),
            };
            self.transient = self.transient.filter(|t| t.0 != Mode::Focus);
            self.flash(Mode::Focus, 2.5);
        }
        self.retarget();
    }

    /// Finds the words of the song while its page is open, and the line that is sung now. Returns
    /// when the next one comes.
    fn follow_words(&mut self) -> Option<Duration> {
        let m = self.d.media.as_ref().filter(|_| self.cfg.lyrics)?;
        let lines = lyrics::known(&m.title, &m.artist);
        if self.mode != Mode::Music {
            return None;
        }
        if lines.is_none() && (&self.asked.0, &self.asked.1) != (&m.title, &m.artist) {
            self.asked = (m.title.clone(), m.artist.clone());
            lyrics::find(self.input, WM_LYRICS, m.title.clone(), m.artist.clone(), m.duration);
        }
        let lines = lines.flatten();
        let Some(lines) = lines else {
            if self.d.words.take().is_some() {
                self.line = None;
                self.retarget();
            }
            return None;
        };
        // A little ahead, as the change takes a moment.
        let at = m.now() + 0.2;
        let n = lines.partition_point(|l| l.0 <= at);
        let text = |i: Option<usize>| i.and_then(|i| lines.get(i)).map_or(String::new(), |l| l.1.clone());
        let words = [text(n.checked_sub(2)), text(n.checked_sub(1)), text(Some(n))];
        if self.d.words.as_ref() != Some(&words) {
            let next = self.d.words.is_some() && self.line.is_some_and(|l| n == l + 1);
            self.d.word_turn = if next && !self.reduced { 0.0 } else { 1.0 };
            self.line = Some(n);
            let first = self.d.words.replace(words).is_none();
            self.dirty = true;
            if first {
                self.retarget();
            }
        }
        lines.get(n).filter(|_| self.d.media.as_ref().is_some_and(|m| m.playing)).map(|l| Duration::from_secs_f64((l.0 - at).clamp(0.01, 60.0)))
    }

    /// Distance of the content from the top of the screen.
    fn top(&self) -> f32 {
        if self.cfg.attached { 0.0 } else { TOP }
    }

    /// Whether the island is on screen; always, unless it waits behind the screen edge.
    fn shown(&self) -> bool {
        match self.screen {
            State::Hidden => return false,
            State::Called => return true,
            State::Shown => {}
        }
        !self.waits() || self.called.is_some() || self.expanded.is_some() || self.transient.is_some() || self.offer.is_some() || self.leave_out.is_some() || self.shot.is_some() || self.toast.is_some() || self.hover || self.hover_since.is_some()
    }

    /// Whether it is away until something happens.
    fn waits(&self) -> bool {
        self.cfg.edge || self.covered
    }

    /// Makes room for a window under it and comes back when it is called or the place is free.
    fn check_under(&mut self, news: bool, now: Instant) {
        if self.cfg.edge || self.screen != State::Shown {
            (self.covered, self.doubt, self.called) = (false, Default::default(), None);
            return;
        }
        if news || now - self.looked >= LOOK {
            self.looked = now;
            let deep = ((self.top() + view::SIDE_H) * self.scale) as i32;
            let new = under::covered(RECT { left: self.span.0, top: self.area.top, right: self.span.1, bottom: self.area.top + deep });
            // One look can meet a window that is only passing by, or not in its place yet.
            if self.doubt.step(self.covered, new, news, new && !self.covered && under::landing(), now) {
                self.covered = new;
                self.called = None;
                self.retarget();
            }
        }
        let mut p = POINT::default();
        if self.covered && !self.shown() {
            let _ = unsafe { GetCursorPos(&mut p) };
            let at = p.y <= self.area.top && p.x >= self.span.0 && p.x < self.span.1;
            if self.edge.step(at, clicked(), now) {
                self.edge = Default::default();
                self.called = Some(now + Duration::from_millis(1500));
                self.retarget();
            }
        } else if let Some(until) = self.called {
            // Windows says nothing about a pointer that stood there before the window did.
            if !self.hover && self.input_on && unsafe { GetCursorPos(&mut p).is_ok() && WindowFromPoint(p) == self.input } {
                self.hover = true;
                self.pointer = ((p.x - self.area.left) as f32 / self.scale - (CANVAS.0 - self.size[0].to) / 2.0, (p.y - self.area.top) as f32 / self.scale - self.top());
                self.track();
            }
            if self.hover || now >= until {
                self.called = None;
                self.retarget();
            }
        }
    }

    fn wanted(&self) -> Mode {
        match (self.expanded, self.transient) {
            // Something that rings wins over everything else.
            (_, Some((Mode::Ring, _))) => Mode::Ring,
            (Some(m), _) => m,
            (_, Some((m, _))) => m,
            _ if self.leave_out.is_some() => Mode::Leave,
            _ if self.toast.is_some() => Mode::Toast,
            _ if self.shot.is_some() => Mode::Shot,
            _ if self.offer.is_some() => Mode::Offer,
            _ => Mode::Compact,
        }
    }

    /// Aims all springs and the invisible input window at the current state.
    fn retarget(&mut self) {
        // The open page may have lost what it was about.
        if self.expanded == Some(Mode::Call) && self.d.call.is_none() || self.expanded == Some(Mode::Music) && self.d.media.is_none() {
            self.expanded = Some(Mode::Main);
        }
        let m = self.wanted();
        if m != self.mode {
            // From any page, so that the numbers are there before the user gets to them.
            system::watch(view::expanded(m));
            self.prev = self.mode;
            self.mode = m;
            self.fade = 0.0;
        }
        self.roll.to = if view::expanded(m) { self.roll.to.min(view::roll_max(&self.d)) } else { 0.0 };
        self.d.roll = self.d.roll.min(view::roll_max(&self.d));
        let (w, h, r) = view::size(m, &self.d);
        for (s, to) in self.size.iter_mut().zip([w, h, r]) {
            s.to = to;
        }
        if let Some(a) = view::art_rect(m, &self.d) {
            let to = [a[0] - w / 2.0, a[1], a[2], a[3]];
            let snap = view::art_rect(self.prev, &self.d).is_none();
            for (s, to) in self.art.iter_mut().zip(to) {
                if snap { *s = Spring::at(to) } else { s.to = to }
            }
        }
        let orbs = view::orbs(m, &self.d);
        for (i, o) in self.orbs.iter_mut().enumerate() {
            match orbs.iter().find(|(p, _)| view::place_of(*p) == i) {
                Some((_, (x, y))) => {
                    if o[2].x <= 0.0 {
                        // It comes out of the end of the island it will float beside.
                        (o[0], o[1]) = (Spring::at(x.signum() * (self.size[0].x / 2.0 - view::ORB)), Spring::at(*y));
                    }
                    (o[0].to, o[1].to, o[2].to) = (*x, *y, 100.0);
                }
                // And goes back into it.
                None => (o[0].to, o[2].to) = (o[0].to.signum() * (w / 2.0 - view::ORB), 0.0),
            }
        }
        self.zones.to = (self.d.zones && view::expanded(m)) as u8 as f32;
        let side = view::side(m, &self.d);
        let left = view::left(m, &self.d);
        (self.d.tip, self.d.vpn_tip) = (self.on_side(), self.on_left());
        let (left_w, left_h) = view::left_size(&self.d);
        if left || self.left_split.x > 0.0 {
            for (s, to) in self.left.iter_mut().zip([left_w, left_h]) {
                if self.left_split.x < 1.0 { *s = Spring::at(to) } else { s.to = to }
            }
        }
        self.left_tip.to = self.d.vpn_tip as u8 as f32;
        // Only the island itself stays in sight over a window.
        let tucked = self.covered && !self.shown();
        self.left_split.to = if left && !tucked { 100.0 } else { 0.0 };
        let (side_w, side_h) = view::side_size(&self.d);
        if side || self.split.x > 0.0 {
            for (s, to) in self.side.iter_mut().zip([side_w, side_h]) {
                // It comes out in its right size.
                if self.split.x < 1.0 { *s = Spring::at(to) } else { s.to = to }
            }
        }
        self.tip.to = self.d.tip as u8 as f32;
        self.pour.to = (self.d.sharing || self.d.leave.is_some()) as u8 as f32;
        // Colourless again, it keeps the hue until it is gone.
        if self.pour.to > 0.0 {
            self.warm.to = !self.d.sharing as u8 as f32;
            if self.pour.x == 0.0 {
                self.warm.x = self.warm.to;
            }
        }
        self.split.to = if side && !tucked { 100.0 } else { 0.0 };
        self.spread.to = if m == Mode::Pick { 100.0 } else { 0.0 };
        self.tint.to = view::expanded(m) as u8 as f32;
        self.attach.to = self.cfg.attached as u8 as f32;
        self.peek.to = (self.covered && self.screen == State::Shown) as u8 as f32;
        self.away.to = (!self.shown() && !self.slide.active()) as u8 as f32;
        capture::set_active((self.shown() || self.away.x < 1.0) as u32);
        // The hit area reaches the top screen edge, so a fast flick upwards also lands on it.
        // While the island is away, only a thin strip of the edge listens for the pointer.
        let (s, cx) = (self.scale, (self.area.left + self.area.right) as f32 / 2.0);
        let hw = if self.cfg.edge && m == Mode::Compact { w.max(240.0) } else { w };
        // Pages that float beside it.
        let far = |way: f32| orbs.iter().map(|(_, c)| c.0 * way + view::ORB / 2.0).fold(0.0, f32::max);
        let deep = h.max(if side { side_h } else { 0.0 }).max(if left { left_h } else { 0.0 });
        let hh = if self.shown() { ((self.top() + deep) * s) as i32 } else { (1.5 * s).ceil() as i32 };
        let right = if side { (w / 2.0 + side_gap(self.attach.to) + side_w).max(hw / 2.0) } else { (hw / 2.0).max(far(1.0)) };
        let before = if left { (w / 2.0 + side_gap(self.attach.to) + left_w).max(hw / 2.0) } else { (hw / 2.0).max(far(-1.0)) };
        unsafe {
            let _ = SetWindowPos(self.input, Some(HWND_TOPMOST), (cx - before * s) as i32, self.area.top, ((before + right) * s) as i32, hh, SWP_NOACTIVATE);
        }
        self.hit_x = before - w / 2.0;
        if m == Mode::Compact {
            self.span = ((cx - before * s) as i32, (cx + right * s) as i32);
        }
        self.measure_light();
        self.dirty = true;
    }

    /// Whether the pointer is over the small island with the microphone.
    fn on_side(&self) -> bool {
        self.hover && view::mic_on(&self.d) && view::side(self.mode, &self.d) && self.pointer.0 > view::size(self.mode, &self.d).0 + 2.0
    }

    /// Whether the pointer is over the small island with the VPN.
    fn on_left(&self) -> bool {
        self.hover && view::left(self.mode, &self.d) && self.pointer.0 < -2.0
    }

    fn take_privacy(&mut self) {
        let new = privacy::latest();
        if self.shares != !new.share.is_empty() {
            self.shares = !self.shares;
            unsafe {
                if self.shares {
                    let _ = SetPropW(self.input, SHARING, Some(HANDLE(1 as _)));
                } else {
                    let _ = RemovePropW(self.input, SHARING);
                }
            }
        }
        let sharing = self.cfg.sharing && !new.share.is_empty();
        let started = sharing && !self.d.sharing;
        self.d.sharing = sharing;
        self.d.mic = if self.cfg.mic { new.mic } else { vec![] };
        let muted = self.cfg.mic && new.muted;
        let turned = std::mem::replace(&mut self.d.mic_muted, muted) != muted;
        self.d.tip_w = view::tip_width(&self.gfx, &self.d);
        self.vpn = if self.cfg.vpn { new.vpn } else { vec![] };
        self.d.vpn = self.vpn.iter().map(|v| v.0.clone()).collect();
        self.time_vpn();
        self.pids = new.pids;
        self.take_call();
        if (started || turned) && self.waits() {
            // One that waits behind the edge comes to say it.
            self.flash(Mode::Compact, 3.0);
        }
    }

    /// Writes how long the VPNs are connected; true when that changed.
    fn time_vpn(&mut self) -> bool {
        let now = vpn::now();
        let new: Vec<String> = self.vpn.iter().map(|v| vpn::length(v.1, now)).collect();
        let changed = new != self.d.vpn_time;
        self.d.vpn_time = new;
        self.d.vpn_tip_w = view::vpn_tip_width(&self.gfx, &self.d);
        changed
    }

    /// Tells the top bar which of its icons the island shows instead: 1 the microphone of Windows,
    /// 2 Discord.
    fn tell(&mut self) {
        let seen = !self.d.mic.is_empty() && !self.off && self.shown();
        let v = if seen { 1 + 2 * self.d.mic.iter().any(|n| n.starts_with("Discord")) as isize } else { 0 };
        if v != self.told {
            self.told = v;
            let _ = unsafe { SetPropW(self.input, MICROPHONE, Some(HANDLE(v as _))) };
            tell_bar(MICROPHONE, 0);
        }
    }

    /// Opens the menu that a program using the microphone has in the tray; the bar draws it.
    fn mic_menu(&self) -> bool {
        let row = view::tip_row(&self.d, self.pointer.1).or_else(|| self.d.mic.iter().position(|n| n.starts_with("Discord"))).unwrap_or(0);
        self.pids.get(row).is_some_and(|p| tell_bar(w!("UltraAccessories.TrayMenu"), *p as usize))
    }

    /// Picks dark or light glass from the brightness of the desktop behind.
    fn measure_light(&mut self) {
        if !self.d.glass {
            return;
        }
        let s = self.scale;
        if let Some(l) = brightness(&self.bg, (self.gfx.w, self.gfx.h), (self.size[0].to * s, self.size[1].to * s), Some(self.top() * s)) {
            self.light.to = l.unwrap_or(self.light.to);
        }
    }

    fn flash(&mut self, m: Mode, secs: f32) {
        if self.expanded.is_none() && (m == Mode::Ring || !self.transient.is_some_and(|t| t.0 == Mode::Ring)) {
            self.transient = Some((m, Instant::now() + Duration::from_secs_f32(secs)));
            self.retarget();
        }
    }

    fn hot(&self) -> Option<Action> {
        if !self.hover {
            return None;
        }
        view::buttons(self.mode, &self.d).into_iter().find(|(_, r)| self.pointer.0 >= r[0] && self.pointer.0 < r[0] + r[2] && self.pointer.1 >= r[1] && self.pointer.1 < r[1] + r[3]).map(|b| b.0)
    }

    /// Shows the hand over what can be clicked.
    fn show_hand(&self) {
        // The resting island opens wherever it is clicked.
        let hand = self.hover && (self.expanded.is_none() && !matches!(self.mode, Mode::Offer | Mode::Leave | Mode::Shot | Mode::Toast) || self.pick.is_some() || self.dots.is_some() || view::on_dots(self.mode, &self.d, self.pointer) || self.hot().is_some());
        if HAND.swap(hand, Ordering::Relaxed) != hand && self.hover {
            point();
        }
    }

    fn expand(&mut self) {
        let from = self.mode;
        self.transient = None;
        self.hover_since = None;
        self.alt = false;
        // What goes on right now, unless the overview is wanted every time.
        self.expanded = Some(match &self.d {
            _ if self.cfg.overview => Mode::Main,
            d if d.call.as_ref().is_some_and(|c| c.known) => Mode::Call,
            d if d.media.as_ref().is_some_and(|m| m.playing) => Mode::Music,
            _ => Mode::Main,
        });
        // And what the pointer is at, when there is a choice.
        if let Some(m) = view::pointed(from, &self.d, self.pointer.0).filter(|_| !self.cfg.overview) {
            self.expanded = Some(m);
        }
        let from = view::size(from, &self.d).0;
        self.retarget();
        // The pointer keeps its place although the island is sized anew.
        self.pointer.0 += (view::size(self.mode, &self.d).0 - from) / 2.0;
    }

    /// Splits the island into its pages, to let go of the mouse over one of them.
    fn split_pages(&mut self) {
        self.dots = None;
        self.pick = self.expanded;
        self.press.to = 0.0;
        self.go(Mode::Pick);
        self.aim();
    }

    fn go(&mut self, m: Mode) {
        self.act(Action::Page(m));
    }

    /// Lights the part under the pointer.
    fn aim(&mut self) {
        let at = view::part_at(&self.d, self.pointer).filter(|_| self.mode == Mode::Pick);
        for (i, s) in self.lit.iter_mut().enumerate() {
            let to = (at == Some(i)) as u8 as f32;
            self.dirty |= s.to != to;
            s.to = to;
        }
    }

    /// Joins the parts again, into the page the mouse was let go over or, without one, the former.
    fn join_pages(&mut self, chosen: bool) {
        let Some(from) = self.pick.take() else { return };
        if self.expanded != Some(Mode::Pick) {
            return;
        }
        let at = view::part_at(&self.d, self.pointer).filter(|_| chosen && self.mode == Mode::Pick);
        self.go(at.and_then(|i| view::pages(&self.d).get(i).copied()).unwrap_or(from));
        // The pointer can now be beside the smaller island, which should not close it at once.
        self.hold = Some(Instant::now() + Duration::from_secs(2));
        self.hover_since = None;
        let mut p = POINT::default();
        self.hover = unsafe { GetCursorPos(&mut p).is_ok() && WindowFromPoint(p) == self.input };
        if self.hover {
            self.track();
        }
    }

    /// While Alt is held, every page has an equally wide zone and the pointer chooses. It has to be
    /// pressed after the island has opened, as it may be held for something else. Returns whether
    /// to look again soon.
    fn follow_alt(&mut self, now: Instant) -> bool {
        let can = self.expanded.is_some_and(|m| m != Mode::Pick) && view::expanded(self.mode) && self.dots.is_none() && !self.hidden();
        let down = can && unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } < 0;
        if !down && self.d.zones {
            self.d.zones = false;
            // The pointer may be outside by now.
            self.hover_since = (!self.hover).then_some(now);
            self.retarget();
        }
        if !can || !(self.hover || self.d.zones) {
            return false;
        }
        self.alt |= !down;
        if down && self.alt {
            let mut p = POINT::default();
            let _ = unsafe { GetCursorPos(&mut p) };
            let x = (p.x as f32 - (self.area.left + self.area.right) as f32 / 2.0) / self.scale;
            let to = view::zone_at(&self.d, x);
            if !self.d.zones {
                self.d.zones = true;
                // Without another key the program in front would open its menu when Alt is let go.
                let key = |f| INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: f, ..Default::default() } };
                let keys = [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP].map(|f| windows::Win32::UI::Input::KeyboardAndMouse::INPUT { r#type: INPUT_KEYBOARD, Anonymous: key(f) });
                unsafe { SendInput(&keys, size_of_val(&keys[0]) as i32) };
                self.retarget();
            }
            if view::page_of(self.mode) != to {
                self.go(to);
            }
        }
        true
    }

    /// Asks to be told when the pointer leaves.
    fn track(&self) {
        let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.input, dwHoverTime: 0 };
        let _ = unsafe { TrackMouseEvent(&mut t) };
    }

    /// Hands files over to another program; returns when the user lets go.
    fn drag_out(&mut self, list: &[PathBuf]) {
        self.press = Spring::at(0.0);
        if let Err(e) = files::drag_out(self.input, list) {
            log(&format!("drag: {e}"));
        }
        self.hover = false;
        self.open_files(1.5);
    }

    fn act(&mut self, a: Action) {
        let cmd = match a {
            Action::Prev => Cmd::Prev,
            Action::Next => Cmd::Next,
            Action::Toggle => Cmd::Toggle,
            Action::Seek => {
                let Some(m) = &mut self.d.media else { return };
                m.position = ((self.pointer.0 - view::SEEK.0) / view::SEEK.1).clamp(0.0, 1.0) as f64 * m.duration;
                m.stamp = media::unix_like_now();
                self.dirty = true;
                Cmd::Seek(m.position)
            }
            Action::Timer(min) => {
                let s = min as f32 * 60.0;
                self.timer = Some((Instant::now() + Duration::from_secs_f32(s), s));
                return self.sync_timer();
            }
            Action::AddMinute => {
                if let Some((end, total)) = &mut self.timer {
                    *end += Duration::from_secs(60);
                    *total += 60.0;
                }
                return self.sync_timer();
            }
            Action::CancelTimer => {
                self.timer = None;
                return self.sync_timer();
            }
            Action::File(_) | Action::AllFiles => return,
            Action::Mute => return privacy::toggle_mute(),
            Action::CallMute | Action::CallDeaf | Action::CallLeave => return self.act_call(a),
            Action::CallSetup => {
                if self.d.call.as_ref().is_some_and(|c| c.ask) {
                    return self.discord.send(discord::Cmd::Connect);
                }
                return open_settings();
            }
            Action::FocusOff => {
                if !tell(HELPERS, None, FOCUS, 1) {
                    self.d.focus = None;
                    self.retarget();
                }
                return;
            }
            Action::LeaveOpen => return self.show_leave(6.0),
            Action::LeaveLater | Action::LeaveCancel => {
                let what = if a == Action::LeaveCancel { 1 } else { 2 };
                if !tell(SEARCH, None, LEAVE, what) {
                    log("leave: nobody is there who planned it");
                    self.set_leave(None);
                }
                return;
            }
            Action::Dismiss if self.mode == Mode::Leave => {
                self.leave_out = None;
                self.hover_since = None;
                return self.retarget();
            }
            Action::Dismiss if self.mode == Mode::Shot => {
                self.shot = None;
                self.hover_since = None;
                return self.retarget();
            }
            Action::ToastOpen | Action::Dismiss if self.mode == Mode::Toast => {
                if let Some(t) = self.toast.take().filter(|_| a == Action::ToastOpen) {
                    notify::open(t.id, t.aumid);
                }
                self.hover_since = None;
                return self.retarget();
            }
            Action::Reopen | Action::Dismiss | Action::ToastOpen => {
                if a == Action::Reopen && !tell(w!("UltraHelpers"), None, REOPEN, 1) {
                    log("reopen: nobody is there to do it");
                }
                self.offer = None;
                self.hover_since = None;
                return self.retarget();
            }
            Action::ShotPicture | Action::ShotEdit | Action::ShotText | Action::ShotPin | Action::ShotSend => {
                if let Some(s) = &self.d.shot {
                    let what: &[&str] = match a {
                        Action::ShotText => &["--shot", "--read"],
                        Action::ShotPin => &["--shot", "--pin"],
                        Action::ShotSend => &["--drop"],
                        _ => &["--shot", "--edit"],
                    };
                    news::start(what, &s.path);
                }
                self.shot = None;
                self.hover_since = None;
                return self.retarget();
            }
            Action::RemoveFile(i) => {
                self.d.shelf.remove(i);
                self.dirty = true;
                return;
            }
            Action::ClearFiles => {
                self.d.shelf.clear();
                self.dirty = true;
                return;
            }
            Action::StopwatchToggle => {
                self.stopwatch = Some(match self.stopwatch {
                    None => (Some(Instant::now()), 0.0),
                    Some((None, acc)) => (Some(Instant::now()), acc),
                    Some((Some(t), acc)) => (None, acc + t.elapsed().as_secs_f32()),
                });
                return self.sync_stopwatch();
            }
            Action::StopwatchReset => {
                self.stopwatch = None;
                return self.sync_stopwatch();
            }
            Action::Shift(h, m) => {
                self.d.setting = ((self.d.setting.0 as i32 + h).rem_euclid(24) as u8, (self.d.setting.1 as i32 + m).rem_euclid(60) as u8);
                self.dirty = true;
                return;
            }
            Action::AddAlarm => {
                self.d.alarms.push(self.d.setting);
                return self.save_alarms();
            }
            Action::RemoveAlarm(i) => {
                self.d.alarms.remove(i);
                return self.save_alarms();
            }
            Action::Page(p) | Action::Open(p) => {
                if p == Mode::Files {
                    self.d.shelf.refresh();
                }
                let from = view::size(self.mode, &self.d).0;
                self.expanded = Some(p);
                self.retarget();
                // The pointer keeps its place although the island is sized anew.
                self.pointer.0 += (view::size(self.mode, &self.d).0 - from) / 2.0;
                return;
            }
        };
        let _ = self.media_tx.send(cmd);
    }

    /// Shows the planned restart with its buttons, also instead of an open page.
    fn show_leave(&mut self, secs: f32) {
        (self.expanded, self.hover_since, self.hold) = (None, None, None);
        if self.transient.is_some_and(|t| t.0 != Mode::Ring) {
            self.transient = None;
        }
        self.leave_out = Some(Instant::now() + Duration::from_secs_f32(secs));
        let from = view::size(self.mode, &self.d).0;
        self.retarget();
        self.pointer.0 += (view::size(self.mode, &self.d).0 - from) / 2.0;
    }

    /// Shows notifications one after another, a shorter while when more of them wait.
    fn follow_toasts(&mut self, now: Instant) {
        // The program in front fills the screen or a page is open: what has waited too long is no news.
        self.toasts.retain(|n| now - n.came < Duration::from_secs(20));
        let more = !self.toasts.is_empty();
        if let Some(t) = &self.toast {
            let over = self.hover && self.mode == Mode::Toast && !self.on_side() && !self.on_left();
            if over != self.d.toast.as_ref().is_some_and(|t| t.open) {
                if let Some(d) = &mut self.d.toast {
                    d.open = over;
                }
                if !over {
                    self.toast_end = now + Duration::from_millis(1500);
                }
                return self.retarget();
            }
            let rest = self.toast_end.saturating_duration_since(now);
            // Nobody who watches the shared screen should read one that came just before.
            let gone = self.shares && !t.title.is_empty() && self.d.toast.as_ref().is_some_and(|d| !d.private);
            if !gone && (over || !rest.is_zero() && !(more && rest < Duration::from_millis(2500))) {
                return;
            }
            self.toast = None;
            if !more {
                return self.retarget();
            }
        }
        if !more || self.expanded.is_some() || self.transient.is_some() || self.hidden() || self.silent {
            if self.silent {
                self.toasts.clear();
            }
            return;
        }
        let Some(n) = self.toasts.pop_front() else { return };
        let bmp = n.icon.as_ref().and_then(|i| self.gfx.bitmap(i.0, i.1, &i.2).ok());
        self.d.toast = Some(view::Toast::new(&self.gfx, &n, bmp, self.shares, self.d.sk));
        self.toast = Some(n);
        self.toast_end = now + Duration::from_secs(5);
        self.fade = 0.0;
        self.retarget();
    }

    /// News from the search: when the computer restarts, or that it does not.
    fn set_leave(&mut self, new: Option<(Instant, u8, isize)>) {
        let was = std::mem::replace(&mut self.leave, new);
        self.warned = false;
        self.sync_leave(Instant::now());
        match new {
            None => self.leave_out = None,
            // Says that it was understood; an answer to a question changes nothing.
            Some((end, ..)) if !self.warned && self.expanded.is_none() && was.is_none_or(|w| w.0.max(end) - w.0.min(end) > Duration::from_secs(3)) => {
                self.leave_out = Some(Instant::now() + Duration::from_secs(4));
            }
            _ => {}
        }
        self.retarget();
    }

    /// Counts down; near the end it comes out by itself and stays until it is sent away.
    fn sync_leave(&mut self, now: Instant) {
        if self.leave.is_some_and(|(end, _, h)| now > end + Duration::from_secs(20) || !unsafe { IsWindow(Some(HWND(h as _))) }.as_bool()) {
            // Whoever would do it is gone, or a program has stopped it.
            (self.leave, self.leave_out) = (None, None);
        }
        let new = self.leave.map(|(end, kind, _)| (end.saturating_duration_since(now).as_secs_f32(), kind));
        let look = |l: Option<(f32, u8)>| l.map(|l| (l.0.ceil() as u32, l.1));
        if look(new) == look(self.d.leave) {
            return;
        }
        let shape = |l: Option<(f32, u8)>| l.map(|l| (l.0.ceil() >= 3600.0, l.1));
        let other = shape(new) != shape(self.d.leave);
        self.d.leave = new;
        self.dirty = true;
        if new.is_some_and(|l| l.0 <= SOON) && !self.warned {
            self.warned = true;
            self.play(Sound::Low);
            let end = self.leave.map_or(now, |l| l.0);
            self.show_leave((end - now).as_secs_f32() + 20.0);
        } else if other {
            self.retarget();
        }
    }

    fn sync_timer(&mut self) {
        let was = self.d.timer.is_some();
        let now = Instant::now();
        if self.timer.is_some_and(|(end, _)| end <= now) {
            self.timer = None;
            self.d.timer = None;
            self.ring(if self.d.sk { "Čas vypršal" } else { "Time's up" }.into());
        }
        self.d.timer = self.timer.map(|(end, total)| ((end - now).as_secs_f32(), total));
        if was != self.d.timer.is_some() {
            self.retarget();
        }
        self.dirty = true;
    }

    fn event(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Result<()> {
        match m {
            WM_MOUSEMOVE => {
                let (x, y) = ((l.0 & 0xffff) as i16 as f32, ((l.0 >> 16) & 0xffff) as i16 as f32);
                let before = self.hot();
                self.pointer = (x / self.scale - self.hit_x, y / self.scale - self.top());
                if !self.hover {
                    self.hover = true;
                    self.hover_since = Some(Instant::now());
                    self.track();
                    if self.waits() {
                        self.retarget();
                    }
                }
                self.dirty |= before != self.hot();
                if (self.on_side(), self.on_left()) != (self.d.tip, self.d.vpn_tip) {
                    if !self.on_side() && !self.on_left() {
                        // Back over the island itself, which opens as when the pointer has just come.
                        self.hover_since = Some(Instant::now());
                    }
                    self.retarget();
                }
                if w.0 & 1 == 0 {
                    self.grip = None;
                }
                if self.dots.is_some_and(|(p, _)| (p.0 - self.pointer.0).hypot(p.1 - self.pointer.1) > 5.0) {
                    self.split_pages();
                } else if self.pick.is_some() {
                    self.aim();
                }
                if let Some((_, a)) = self.grip.filter(|g| (g.0 .0 - self.pointer.0).hypot(g.0 .1 - self.pointer.1) > 5.0) {
                    self.grip = None;
                    if a == Action::ShotPicture {
                        let list: Vec<_> = self.d.shot.iter().map(|s| s.path.clone()).collect();
                        self.press = Spring::at(0.0);
                        if let Err(e) = files::drag_out(self.input, &list) {
                            log(&format!("drag: {e}"));
                        }
                        self.hover = false;
                        self.shot = Some(Instant::now() + Duration::from_millis(1200));
                        return Ok(());
                    }
                    let all = &self.d.shelf.items;
                    let list: Vec<PathBuf> = match a {
                        Action::File(i) => all.get(i).map(|i| i.path.clone()).into_iter().collect(),
                        _ => all.iter().map(|i| i.path.clone()).collect(),
                    };
                    self.drag_out(&list);
                }
            }
            // The mouse is held and everything it does still arrives here.
            WM_MOUSELEAVE if self.dots.is_some() || self.pick.is_some() => {}
            WM_CAPTURECHANGED => {
                // Taken away by something else; letting go normally has already finished this.
                self.dots = None;
                self.press.to = 0.0;
                self.join_pages(false);
            }
            WM_MOUSELEAVE => {
                self.hover = false;
                self.press.to = 0.0;
                self.hover_since = Some(Instant::now());
                self.dirty = true;
                if self.d.tip || self.d.vpn_tip {
                    self.retarget();
                }
            }
            // The second press of a quick pair arrives as a double click.
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                // The island gives way only when it is pressed itself, not a button on or beside it.
                let button = self.hot().is_some() || self.on_side() || self.on_left() || view::on_strip_mic(self.mode, &self.d, self.pointer.0) || view::on_leave(self.mode, &self.d, self.pointer.0);
                self.press.to = !button as u8 as f32;
                self.dirty = true;
                if self.expanded.is_some() && view::on_dots(self.mode, &self.d, self.pointer) {
                    self.dots = Some((self.pointer, Instant::now()));
                    unsafe { SetCapture(self.input) };
                }
                self.grip = self.hot().filter(|a| matches!(a, Action::File(_) | Action::AllFiles | Action::ShotPicture)).map(|a| (self.pointer, a));
                if let (WM_LBUTTONDBLCLK, Some(Action::File(i))) = (m, self.hot()) {
                    if let Some(i) = self.d.shelf.items.get(i) {
                        files::open(&i.path);
                    }
                }
            }
            WM_LBUTTONUP => {
                self.press.to = 0.0;
                self.grip = None;
                if self.pick.is_some() {
                    self.join_pages(true);
                    let _ = unsafe { ReleaseCapture() };
                    return Ok(());
                }
                if self.dots.take().is_some() {
                    let _ = unsafe { ReleaseCapture() };
                    self.track();
                }
                if self.expanded.is_none() && (self.on_side() || view::on_strip_mic(self.mode, &self.d, self.pointer.0)) {
                    privacy::toggle_mute();
                } else if self.expanded.is_none() {
                    if matches!(self.mode, Mode::Offer | Mode::Leave | Mode::Shot | Mode::Toast) {
                        // Only its buttons do something.
                        if let Some(a) = self.hot() {
                            self.act(a);
                        }
                    } else if self.mode == Mode::Ring {
                        self.silence();
                        self.transient = None;
                        self.retarget();
                    } else if view::on_leave(self.mode, &self.d, self.pointer.0) {
                        self.show_leave(6.0);
                    } else {
                        self.expand();
                    }
                } else if let Some(a) = self.hot() {
                    self.act(a);
                }
            }
            WM_MOUSEWHEEL => {
                let up = ((w.0 >> 16) as i16) > 0;
                let step = if up { 1 } else { -1 };
                if self.mode == Mode::Clock && (107.0..143.0).contains(&self.pointer.1) && self.pointer.0 < 182.0 {
                    // Over the alarm being set: one hour or one minute at a time.
                    self.act(if self.pointer.0 < 100.0 { Action::Shift(step, 0) } else { Action::Shift(0, step) });
                } else if self.mode == Mode::Files && self.d.shelf.items.len() > shelf::SHOWN && self.pointer.1 > 40.0 {
                    self.d.shelf.scroll(-step);
                    self.dirty = true;
                } else if view::on_list(self.mode, &self.d, self.pointer) && view::roll_max(&self.d) > 0.0 {
                    self.roll.to = (self.roll.to - step as f32).clamp(0.0, view::roll_max(&self.d));
                    self.dirty = true;
                } else if let Some(i) = view::pages(&self.d).iter().position(|p| *p == self.mode) {
                    let all = view::pages(&self.d);
                    self.act(Action::Page(all[(i as i32 - step).clamp(0, all.len() as i32 - 1) as usize]));
                }
            }
            WM_RBUTTONUP if self.on_side() && self.mic_menu() => {}
            WM_RBUTTONUP => self.menu(),
            WM_TRAY if matches!(l.0 as u32 & 0xffff, WM_RBUTTONUP | WM_LBUTTONUP) => self.menu(),
            WM_BACKGROUND => {
                let px = self.bg_slot.lock().unwrap().take();
                if let Some(px) = px.filter(|_| self.d.glass && self.screen == State::Shown && self.exposed.is_none()) {
                    self.gfx.set_background(&px);
                    self.bg = px;
                    self.measure_light();
                    self.dirty = true;
                }
            }
            WM_MEDIA => self.take_media(),
            WM_LOAD => {
                self.d.load = system::latest();
                self.dirty |= self.mode == Mode::System;
            }
            WM_THUMB => {
                self.d.shelf.take_thumbs();
                self.dirty = true;
            }
            WM_HEADSET => {
                self.headset = headset::unpack(w);
                self.d.devices = headset::DEVICES.lock().unwrap().clone();
                let was = self.d.headset;
                self.d.headset = self.headset.filter(|_| self.cfg.headset);
                self.retarget();
                let now = Instant::now();
                let mut s = sound::battery(was, self.d.headset, &mut self.low.0);
                if matches!(s, Some(Sound::Charge | Sound::Low)) {
                    self.flash(Mode::Headset, 2.8);
                }
                if self.d.headset.is_some() {
                    // A short radio dropout is not a new connection.
                    if was.is_none() && now - self.headset_seen > Duration::from_secs(30) {
                        s = Some(Sound::Connect);
                    }
                    self.headset_seen = now;
                }
                if let Some(s) = s {
                    self.play(s);
                }
                self.dirty = true;
            }
            WM_SHOT => match news::next() {
                Some(news::News::Picture(mut s)) => {
                    s.bmp = self.gfx.bitmap(s.px.0, s.px.1, &s.px.2).ok();
                    self.d.shot = Some(s);
                    self.shot = Some(Instant::now() + SHOWN_SHOT);
                    // What was told about the one before.
                    self.transient = self.transient.filter(|t| t.0 != Mode::Note);
                    self.retarget();
                }
                Some(news::News::Text(s)) => {
                    self.d.note = s;
                    self.flash(Mode::Note, 3.2);
                }
                None => {}
            },
            WM_PRIVACY if w.0 == 0 => self.take_privacy(),
            WM_PRIVACY => {
                self.voice.to = l.0 as f32 / 100.0;
                self.dirty |= view::mic_on(&self.d);
            }
            WM_DISCORD => self.take_call(),
            WM_LYRICS => self.dirty = true,
            WM_TOAST => self.toasts.extend(notify::take()),
            WM_HOTKEY => self.stash(),
            WM_CLIPBOARDUPDATE => self.clipboard = Some(Instant::now()),
            WM_VOLUME => {
                let (v, mute) = (w.0 as f32 / 1000.0, l.0 != 0);
                if (v - self.d.volume).abs() > 0.0015 || mute != self.d.muted {
                    (self.d.volume, self.d.muted) = (v, mute);
                    self.dirty = true;
                    if self.cfg.volume {
                        self.flash(Mode::Volume, 1.6);
                    }
                }
            }
            WM_AUDIODEV => {
                if let Some(a) = &mut self.audio {
                    a.reconnect();
                    if let Some((v, m)) = a.volume() {
                        (self.d.volume, self.d.muted) = (v, m);
                    }
                }
            }
            WM_POWERBROADCAST if w.0 as u32 == PBT_APMPOWERSTATUSCHANGE => {
                let old = self.d.battery;
                self.d.battery = battery();
                let s = sound::battery(old, self.d.battery, &mut self.low.1);
                if let (Some((_, a)), Some((_, b)), true) = (old, self.d.battery, self.cfg.power) {
                    if a != b || s == Some(Sound::Low) {
                        self.flash(Mode::Power, 2.8);
                    }
                    if let Some(s) = s {
                        self.play(s);
                    }
                }
                self.dirty = true;
            }
            // A game that changes the mode of the screen often does it twice in a row.
            WM_DISPLAYCHANGE | WM_DPICHANGED => self.moved = Some(Instant::now() + Duration::from_millis(400)),
            WM_APPBAR if w.0 as u32 == ABN_FULLSCREENAPP => {
                self.check_screen(true);
            }
            _ if m == config::changed_message() => self.reload()?,
            _ if m == leave() => {
                let from = unsafe { FindWindowW(SEARCH, None) }.unwrap_or_default().0 as isize;
                let end = Instant::now() + Duration::from_secs(w.0.min(7 * 86_400) as u64);
                self.set_leave((w.0 > 0 && (1..=3).contains(&l.0)).then_some((end, l.0 as u8, from)));
            }
            _ if m == connect() => self.discord.send(if w.0 == 2 { discord::Cmd::Forget } else { discord::Cmd::Connect }),
            _ if m == guests::message() => self.guest(w.0, l.0),
            _ if m == focus() => self.take_focus(true),
            _ if m == reopen() => {
                self.d.offer = w.0.min(999);
                self.offer = (w.0 > 0).then(|| Instant::now() + OFFER);
                self.retarget();
            }
            _ if m == taskbar_created() => {
                self.tray(NIM_ADD);
                self.appbar(ABM_NEW);
            }
            _ => self.dirty = true,
        }
        Ok(())
    }

    fn take_media(&mut self) {
        let new = self.media_slot.lock().unwrap().clone().filter(|_| self.cfg.music);
        #[cfg(feature = "shots")]
        let new = std::env::var("ULTRA_TEST_MEDIA").ok().map(|t| {
            static SINCE: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
            let stamp = *SINCE.get_or_init(|| {
                lyrics::pretend(&t, "Aurora Lane");
                media::unix_like_now()
            });
            media::Media { title: t, artist: "Aurora Lane".into(), playing: true, duration: 214.0, stamp, ..Default::default() }
        }).or(new);
        let title = |m: &Option<media::Media>| m.as_ref().map(|m| (m.title.clone(), m.artist.clone()));
        let changed = title(&new) != title(&self.d.media);
        let first = self.d.media.is_none();
        let playing = new.as_ref().is_some_and(|m| m.playing);
        let id = new.as_ref().map_or(0, |m| m.art_id);
        self.d.media = new;
        if id != self.art_id || (self.d.art.is_none() && self.d.media.is_some()) {
            self.art_id = id;
            self.load_art();
        }
        self.retarget();
        if changed && playing && !first {
            self.flash(Mode::Track, 2.6);
        }
    }

    fn menu(&mut self) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return };
            let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(menu, MF_STRING | check(self.d.glass), 1, w!("Liquid Glass"));
            let _ = AppendMenuW(menu, MF_STRING | check(!self.d.glass), 2, w!("Solid"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let kit = self.cfg.sounds;
            let _ = AppendMenuW(menu, MF_STRING | check(kit == Some(sound::Kit::Glass)), 6, if self.d.sk { w!("Zvuky: sklo") } else { w!("Sounds: glass") });
            let _ = AppendMenuW(menu, MF_STRING | check(kit == Some(sound::Kit::Soft)), 7, if self.d.sk { w!("Zvuky: jemné") } else { w!("Sounds: soft") });
            let _ = AppendMenuW(menu, MF_STRING | check(kit.is_none()), 8, if self.d.sk { w!("Bez zvukov") } else { w!("No sounds") });
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            // The combined program carries the settings window inside.
            let exe = std::env::current_exe().unwrap_or_default();
            let whole = exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("UltraAccessories.exe"));
            let settings = Some(exe.with_file_name("UltraSettings.exe")).filter(|p| whole || p.exists());
            let _ = AppendMenuW(menu, MF_STRING, 4, if self.d.sk { w!("Otvoriť súbory") } else { w!("Open files") });
            if settings.is_some() {
                let _ = AppendMenuW(menu, MF_STRING, 5, if self.d.sk { w!("Nastavenia…") } else { w!("Settings…") });
            }
            let _ = AppendMenuW(menu, MF_STRING, 3, if self.d.sk { w!("Ukončiť Ultra Island") } else { w!("Quit Ultra Island") });
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = SetForegroundWindow(self.input);
            let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, self.input, None);
            let _ = DestroyMenu(menu);
            match id.0 {
                1 => self.set_style(true),
                2 => self.set_style(false),
                3 => {
                    QUIT.store(true, Ordering::Relaxed);
                    PostQuitMessage(0);
                }
                4 => self.open_files(6.0),
                // The program hears of its own change and plays a sample.
                6 => config::set("sounds", sound::Kit::name(Some(sound::Kit::Glass))),
                7 => config::set("sounds", sound::Kit::name(Some(sound::Kit::Soft))),
                8 => config::set("sounds", sound::Kit::name(None)),
                5 => open_settings(),
                _ => {}
            }
        }
    }

    fn tray(&self, op: NOTIFY_ICON_MESSAGE) {
        unsafe {
            let inst = GetModuleHandleW(None).unwrap_or_default();
            let icon = LoadImageW(Some(inst.into()), PCWSTR(1 as _), IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_SHARED).map(|h| HICON(h.0)).unwrap_or_default();
            let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.input, uID: 1, uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP, uCallbackMessage: WM_TRAY, hIcon: icon, ..Default::default() };
            for (d, s) in n.szTip.iter_mut().zip("Ultra Island".encode_utf16()) {
                *d = s;
            }
            let _ = Shell_NotifyIconW(op, &n);
        }
    }

    /// Registered only to be told when an app goes full screen; reserves no space.
    fn appbar(&self, op: u32) {
        let mut a = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.input, uCallbackMessage: WM_APPBAR, ..Default::default() };
        unsafe { SHAppBarMessage(op, &mut a) };
    }

    fn bars_visible(&self) -> bool {
        self.d.media.is_some() && matches!(self.mode, Mode::Compact | Mode::Track | Mode::Main) && !(self.mode == Mode::Compact && (self.d.timer.is_some() || self.d.stopwatch.is_some()))
    }

    /// Advances everything and draws if needed. Returns how long the loop may sleep.
    fn tick(&mut self) -> Result<Duration> {
        self.show_hand();
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.05);

        let (time, date) = local_time();
        if time != self.d.time || date != self.d.date {
            (self.d.time, self.d.date) = (time, date);
            self.dirty = true;
        }
        let t = unsafe { GetLocalTime() };
        let hms = [t.wHour as u8, t.wMinute as u8, t.wSecond as u8];
        self.dirty |= hms != self.d.hms && self.mode == Mode::Main;
        self.d.hms = hms;
        let minute = (t.wHour as u8, t.wMinute as u8);
        if minute != self.minute {
            self.minute = minute;
            if self.time_vpn() {
                self.retarget();
            }
            if let Some(i) = self.d.alarms.iter().position(|a| *a == minute) {
                self.d.alarms.remove(i);
                self.save_alarms();
                self.ring(format!("{} {:02}:{:02}", if self.d.sk { "Budík" } else { "Alarm" }, minute.0, minute.1));
            }
        }
        if self.stopwatch.is_some_and(|s| s.0.is_some()) {
            self.sync_stopwatch();
        }
        if self.timer.is_some() {
            let before = self.d.timer.map(|t| t.0.ceil() as i32);
            let after = self.timer.map(|(e, _)| (e.saturating_duration_since(now)).as_secs_f32().ceil() as i32);
            if before != after || after == Some(0) {
                self.sync_timer();
            }
        }
        if self.leave.is_some() {
            self.sync_leave(now);
        }
        self.follow_drag();
        // Sound may not be ready yet when Windows has just started.
        if self.audio.is_none() && now >= self.audio_try {
            self.audio_try = now + Duration::from_secs(10);
            self.audio = audio::Audio::new(self.input, WM_VOLUME, WM_AUDIODEV).ok();
            if let Some(v) = self.audio.as_ref().and_then(|a| a.volume()) {
                (self.d.volume, self.d.muted) = v;
            }
        }
        if self.moved.is_some_and(|t| now >= t) && self.hidden() {
            // A game has a mode of its own; building everything anew for it would slow down both ways.
            self.moved = Some(now + Duration::from_millis(500));
        } else if self.moved.is_some_and(|t| now >= t) {
            self.moved = None;
            if place() != (self.area, self.scale) {
                self.relocate()?;
            }
        }
        let news = if self.cfg.fullscreen_hide { self.follow.look(now) } else { None };
        self.check_screen(news == Some(true));
        if self.style_at.is_some_and(|t| t <= now) {
            self.apply_style();
        }
        self.check_under(news == Some(true), now);
        self.step_slide(now)?;
        let alt = self.follow_alt(now);
        self.time_call(now);
        let words_in = self.follow_words();
        if self.dots.is_some_and(|(_, t)| now - t >= HOLD) {
            self.split_pages();
        }
        if let Some(until) = self.exposed {
            if snap::tool_in_front() {
                self.exposed = Some(now + Duration::from_millis(1500));
            } else if now >= until {
                self.apply_style();
            }
        }
        if self.hold.is_some_and(|t| now >= t) {
            self.hold = None;
            self.d.shelf.over = false;
            if !self.hover && self.expanded.is_some() {
                self.expanded = None;
                self.retarget();
            }
        }
        if let Some(since) = self.hover_since {
            let wait = if self.hover { 0.16 } else { 0.35 };
            if (now - since).as_secs_f32() >= wait {
                self.hover_since = None;
                if self.on_side() || self.on_left() {
                    // Here it only says who listens or which VPN it is.
                } else if self.hover && self.expanded.is_none() && !matches!(self.mode, Mode::Ring | Mode::Offer | Mode::Leave | Mode::Shot | Mode::Note | Mode::Toast) && self.cfg.hover && !self.waits() {
                    // An island that waits behind the edge only shows itself; a click opens it.
                    if view::on_leave(self.mode, &self.d, self.pointer.0) {
                        self.show_leave(3.0);
                    } else {
                        self.expand();
                    }
                } else if !self.hover && self.hold.is_none() && !self.d.zones {
                    self.expanded = None;
                    self.retarget();
                }
            }
        }
        if self.offer.is_some_and(|t| now >= t) {
            // Not while the pointer is on its way to the button.
            self.offer = (self.hover && self.mode == Mode::Offer).then(|| now + Duration::from_secs(2));
            self.retarget();
        }
        if self.leave_out.is_some_and(|t| now >= t) {
            self.leave_out = (self.hover && self.mode == Mode::Leave).then(|| now + Duration::from_secs(2));
            self.retarget();
        }
        if self.shot.is_some_and(|t| now >= t) {
            self.shot = (self.hover && self.mode == Mode::Shot).then(|| now + Duration::from_secs(2));
            self.retarget();
        }
        self.follow_toasts(now);
        if self.transient.is_some_and(|(_, until)| now >= until) {
            self.transient = None;
            self.silence();
            self.retarget();
        }

        let mut moving = false;
        if self.reduced {
            self.settle();
        } else {
            for s in &mut self.size {
                moving |= s.step(dt, 330.0, 27.0);
            }
            // Loose enough to swing past its rest once or twice.
            moving |= self.press.step(dt, 620.0, 17.0);
            moving |= self.split.step(dt, 190.0, 19.0);
            moving |= self.left_split.step(dt, 190.0, 19.0);
            moving |= self.spread.step(dt, 260.0, 23.0);
            for s in self.side.iter_mut().chain(&mut self.left) {
                moving |= s.step(dt, 330.0, 27.0);
            }
            for o in &mut self.orbs {
                moving |= o[0].step(dt, 260.0, 24.0) | o[1].step(dt, 260.0, 24.0) | o[2].step(dt, 260.0, 27.0);
            }
            for s in &mut self.art {
                moving |= s.step(dt, 330.0, 30.0);
            }
            for s in [&mut self.glass, &mut self.light, &mut self.tint, &mut self.attach, &mut self.away, &mut self.peek, &mut self.tip, &mut self.left_tip, &mut self.roll, &mut self.voice, &mut self.pour, &mut self.warm, &mut self.zones].into_iter().chain(&mut self.lit) {
                // Unit range, so settle on a finer threshold than sizes do.
                let d = (s.to - s.x) * (1.0 - (-dt * 11.0).exp());
                s.x += d;
                if (s.to - s.x).abs() < 0.004 { s.x = s.to } else { moving = true }
            }
        }
        if self.fade < 1.0 {
            self.fade = if self.reduced { 1.0 } else { (self.fade + dt / 0.30).min(1.0) };
            moving = true;
        }

        // Who speaks lights up at once and goes out slowly.
        for p in self.d.call.iter_mut().flat_map(|c| &mut c.people) {
            let to = p.speaks as u8 as f32;
            if p.glow != to {
                let d = (to - p.glow) * (1.0 - (-dt * if p.speaks { 22.0 } else { 8.0 }).exp());
                p.glow = if (to - p.glow).abs() < 0.01 || self.reduced { to } else { p.glow + d };
                moving = true;
            }
        }
        if self.d.word_turn < 1.0 {
            self.d.word_turn = (self.d.word_turn + dt / 0.32).min(1.0);
            moving = true;
        }

        let playing = self.d.media.as_ref().is_some_and(|m| m.playing);
        let mut bars = false;
        if self.bars_visible() && !self.hidden() && self.away.x < 1.0 {
            // Every reading asks the sound service of Windows, so not with every frame.
            if playing && now >= self.peak_at {
                self.peak_at = now + Duration::from_millis(40);
                self.peak = self.audio.as_ref().map_or(0.0, |a| a.peak()).powf(0.7);
            }
            let peak = if playing { self.peak } else { 0.0 };
            self.phase += dt;
            for (i, b) in self.d.bars.iter_mut().enumerate() {
                let q = i as f32;
                let wave = 0.55 + 0.45 * (self.phase * (7.0 + 1.7 * q) + q * 1.9).sin() * (self.phase * 2.3 + q).cos();
                let to = if self.reduced { 0.45 * playing as u8 as f32 } else { (peak * wave).clamp(0.0, 1.0) };
                let k = if to > *b { 24.0 } else { 9.0 };
                let step = (to - *b) * (1.0 - (-dt * k).exp());
                *b += step;
                bars |= step.abs() > 0.0015;
            }
        }

        (self.d.voice, self.d.roll) = (self.voice.x, self.roll.x);
        self.last = now;
        // Several VPNs take turns on their line.
        let mut turn_in = None;
        if self.mode == Mode::Main && self.d.vpn.len() > 1 {
            let since = self.turns.get_or_insert(now).elapsed().as_secs_f32();
            let (n, left) = ((since / TURN).floor(), TURN - since % TURN);
            let change = if left < TURNING && !self.reduced { 1.0 - left / TURNING } else { 0.0 };
            let turn = n % self.d.vpn.len() as f32 + change * change * (3.0 - 2.0 * change);
            self.dirty |= turn != self.d.vpn_turn;
            self.d.vpn_turn = turn;
            moving |= change > 0.0;
            turn_in = Some(Duration::from_secs_f32((left - if self.reduced { 0.0 } else { TURNING }).max(0.004)));
        } else if self.turns.take().is_some() || self.d.vpn_turn != 0.0 {
            self.d.vpn_turn = 0.0;
        }
        let away = self.away.x >= 1.0 && self.away.to >= 1.0;
        capture::set_active(!away as u32);
        if away && self.screen == State::Hidden && !self.off && !self.slide.active() {
            self.off = true;
            let _ = unsafe { ShowWindow(self.render, SW_HIDE) };
        }
        news::HIDDEN.store(self.screen == State::Hidden, Ordering::Relaxed);
        // Away it needs nothing more than a strip that does not change.
        let (hidden, gone) = (self.off || away, self.off || away && self.peek.x <= 0.0);
        self.tell();
        privacy::watch(!hidden, self.screen != State::Hidden);
        // On its way it stays as it was drawn, so that nothing waits for a busy graphics card.
        let still = self.slide.active() && !self.slide.here();
        let draw = !gone && !still && (moving || bars || self.dirty);
        if draw {
            self.dirty = false;
        }
        if self.mode == Mode::Files {
            for i in &mut self.d.shelf.items {
                if let (None, Some((w, h, px))) = (&i.bmp, &i.px) {
                    i.bmp = self.gfx.bitmap(*w, *h, px).ok();
                }
            }
        }
        if let Err(e) = if draw { self.draw() } else { Ok(()) } {
            log(&format!("render: {e}, restarting graphics"));
            std::thread::sleep(Duration::from_millis(300));
            self.rebuild()?;
            self.apply_style();
        }

        if moving && !gone {
            // Present waits for the display; this is only a floor for when it does not.
            return Ok(Duration::from_millis(4).saturating_sub(now.elapsed()));
        }
        // Sleep until the next thing that has to change on screen.
        let mut wait = Duration::from_secs(1).max(Duration::from_millis(60_050 - (media::unix_like_now() * 1000.0) as u64 % 60_000));
        if playing && self.bars_visible() && !hidden {
            wait = Duration::from_millis(if self.reduced { 500 } else { 33 });
        }
        if self.mode == Mode::Music && playing && !hidden {
            wait = wait.min(Duration::from_millis(500));
            self.dirty = true;
        }
        if let Some((end, _)) = self.timer {
            let left = end.saturating_duration_since(now);
            wait = wait.min(Duration::from_millis(left.subsec_millis() as u64 + 5));
        }
        if let Some((end, ..)) = self.leave {
            let left = end.saturating_duration_since(now);
            wait = wait.min(Duration::from_millis(left.subsec_millis() as u64 + 5));
        }
        if let Some(t) = self.leave_out {
            wait = wait.min(t.saturating_duration_since(now));
        }
        if let Some(t) = words_in.filter(|_| !hidden) {
            wait = wait.min(t);
        }
        if let Some((_, since)) = self.call.as_ref().filter(|_| !hidden && matches!(self.mode, Mode::Call | Mode::Main)) {
            wait = wait.min(Duration::from_millis(1005 - (now - *since).subsec_millis() as u64));
        }
        if self.mode == Mode::Main && !hidden {
            // The clock there has a hand for seconds.
            wait = wait.min(Duration::from_millis(1003 - t.wMilliseconds.min(999) as u64));
        }
        if alt {
            wait = wait.min(Duration::from_millis(30));
        }
        if let Some(t) = turn_in.filter(|_| !hidden) {
            wait = wait.min(t);
        }
        if self.drag.is_some() {
            wait = wait.min(Duration::from_millis(30));
        }
        if self.cfg.fullscreen_hide {
            wait = wait.min(if self.screen == State::Shown && news.is_none() { Duration::from_secs(1) } else { POLL });
        }
        if !self.cfg.edge && self.screen == State::Shown {
            wait = wait.min(LOOK);
            if self.covered && (hidden || self.called.is_some()) {
                let mut p = POINT::default();
                let _ = unsafe { GetCursorPos(&mut p) };
                wait = wait.min(Duration::from_millis(if p.y < self.area.top + 150 { 40 } else { 150 }));
            }
        }
        if let Some(t) = self.style_at {
            wait = wait.min(t.saturating_duration_since(now));
        }
        if let Some(t) = self.moved {
            wait = wait.min(t.saturating_duration_since(now));
        }
        if let Some(t) = self.slide.wait(now) {
            wait = wait.min(t);
        }
        if let Some((_, t)) = self.dots {
            wait = wait.min((t + HOLD).saturating_duration_since(now));
        }
        if self.exposed.is_some() {
            wait = wait.min(Duration::from_millis(300));
        }
        if let Some(t) = self.hold {
            wait = wait.min(t.saturating_duration_since(now));
        }
        if let Some((secs, true)) = self.d.stopwatch.filter(|_| !hidden) {
            wait = wait.min(Duration::from_millis(if self.mode == Mode::Clock { 100 } else { ((1.0 - secs.fract()) * 1000.0) as u64 + 5 }));
        }
        if let Some(t) = self.offer {
            wait = wait.min(t.saturating_duration_since(now));
        }
        if self.toast.is_some() || !self.toasts.is_empty() {
            wait = wait.min(self.toast_end.saturating_duration_since(now).clamp(Duration::from_millis(50), Duration::from_millis(200)));
        }
        if let Some((_, until)) = self.transient {
            wait = wait.min(until.saturating_duration_since(now));
        }
        if self.hover_since.is_some() {
            wait = wait.min(Duration::from_millis(16));
        }
        Ok(wait)
    }

    fn draw(&self) -> Result<()> {
        let hot = self.hot();
        let [w, h, r] = self.size.map(|s| s.x);
        draw_island(
            &self.gfx,
            &self.d,
            Look { scale: self.scale, w, h, r, glass: self.glass.x, light: self.light.x * self.glass.x, tint: self.tint.x, attach: self.attach.x, away: self.away.x, peek: self.peek.x, press: self.press.x, split: self.split.x, side: self.side.map(|s| s.x), tip: self.tip.x, left_split: self.left_split.x, left: self.left.map(|s| s.x), left_tip: self.left_tip.x, pour: self.pour.x, warm: self.warm.x, spread: self.spread.x, lit: self.lit.map(|s| s.x), orbs: self.orbs.map(|o| o.map(|s| s.x)), zones: self.zones.x, art: self.art.map(|s| s.x), mode: self.mode, prev: self.prev, fade: self.fade, hot },
            true,
        )
    }
}

/// The combined program carries the settings window inside.
fn open_settings() {
    let exe = std::env::current_exe().unwrap_or_default();
    if exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("UltraAccessories.exe")) {
        if let Err(e) = std::process::Command::new(&exe).arg("--settings").spawn() {
            log(&format!("settings window: {e}"));
        }
    } else {
        let p = exe.with_file_name("UltraSettings.exe");
        if p.exists() {
            files::open(&p);
        }
    }
}
/// What the reader of Discord is given: no number while the call is turned off.
fn discord_app(c: &Config) -> Option<String> {
    c.call.then(|| c.discord.clone())
}

/// Holding the mouse this long on the dots splits the island; anything shorter is a click.
const HOLD: Duration = Duration::from_millis(180);
/// How often to look for windows under the island.
const LOOK: Duration = Duration::from_millis(300);
/// What stays in sight over them.
const PEEK: f32 = 5.0;
/// Seconds for which each of several VPNs is shown, and of them the change to the next.
const TURN: f32 = 3.0;
const TURNING: f32 = 0.35;

pub struct Look {
    scale: f32,
    spread: f32,
    lit: [f32; view::MOST],
    /// Where the other pages float, and how big they are (0 none .. 100).
    orbs: [[f32; 3]; view::MOST],
    zones: f32,
    split: f32,
    side: [f32; 2],
    tip: f32,
    left_split: f32,
    left: [f32; 2],
    left_tip: f32,
    pour: f32,
    warm: f32,
    attach: f32,
    away: f32,
    peek: f32,
    press: f32,
    w: f32,
    h: f32,
    r: f32,
    glass: f32,
    light: f32,
    tint: f32,
    art: [f32; 4],
    mode: Mode,
    prev: Mode,
    fade: f32,
    hot: Option<Action>,
}

/// Space between the two islands; attached ones also need room for their curved corners.
fn side_gap(attach: f32) -> f32 {
    8.0 + 14.0 * attach
}

pub fn draw_island(gfx: &Gfx, d: &Model, k: Look, sync: bool) -> Result<()> {
    let (s, cx) = (k.scale, CANVAS.0 / 2.0);
    let top = TOP * (1.0 - k.attach);
    let y = top - k.away * (k.h + TOP + 26.0 + (top - PEEK - TOP - 26.0) * k.peek);
    // An attached island continues above the screen, which leaves its upper corners out of sight.
    let up = k.attach * 40.0;
    // Pressed, it shrinks by about the same distance whatever its size: towards its
    // middle, or towards the screen edge when attached.
    let zoom = 1.0 - k.press * (9.0 / k.w).min(0.06);
    let pivot = (y + k.h / 2.0) * (1.0 - k.attach);
    // The small island grows out of the right end of the main one.
    let (split, [side_w, side_h]) = (k.split / 100.0, k.side);
    // Writing on the coloured glass is always white.
    let light = k.light * (1.0 - k.pour);
    let side_x = cx + k.w / 2.0 - side_w + (side_w + side_gap(k.attach)) * split;
    // The small ones keep their place at the top while the main one grows.
    let side_y = y;
    let grow = |split: f32| if split > 0.01 { 0.7 + 0.3 * split.min(1.0) } else { 0.0 };
    let neck = |split: f32| (6.0 + 12.0 * (1.0 - split).clamp(0.0, 1.0)) * (split * 4.0).clamp(0.0, 1.0) * s;
    let grown = grow(split);
    // Another one out of the left end.
    let (lsplit, [left_w, left_h]) = (k.left_split / 100.0, k.left);
    let left_x = cx - k.w / 2.0 - (left_w + side_gap(k.attach)) * lsplit;
    let lgrown = grow(lsplit);
    // Split into pages, it draws back into one place and leaves the others to the other parts.
    let apart = k.spread / 100.0;
    let all = view::pages(d);
    let (n, mine) = (all.len() as f32, (all.len() - 1) / 2);
    let part_w = (view::size(Mode::Pick, d).0 - (n - 1.0) * side_gap(k.attach)) / n;
    let part_step = part_w + side_gap(k.attach);
    let part_x = |i: usize| part_step * (i as f32 - (n - 1.0) / 2.0);
    let mid_w = k.w + (part_w - k.w) * apart;
    let mid_x = part_x(mine) * apart;
    // The strip that stays over a window has a colour of its own, seen on dark and on light ones.
    let low = (k.peek * k.away).clamp(0.0, 1.0);
    let hue: [f32; 3] = std::array::from_fn(|i| [0.46, 0.47, 0.52][i] + (view::PURPLE[i] + (view::AMBER[i] - view::PURPLE[i]) * k.warm - [0.46, 0.47, 0.52][i]) * k.pour);
    let mut c = Consts {
        c2: [(cx + (side_x + side_w / 2.0 - cx) * zoom) * s, (pivot + (side_y + (side_h - up) / 2.0 - pivot) * zoom) * s],
        h2: [side_w / 2.0 * s * zoom * grown, (side_h + up) / 2.0 * s * zoom * grown],
        r2: view::SIDE_H / 2.0 * s * zoom * grown,
        blend: neck(split),
        c3: [(cx + (left_x + left_w / 2.0 - cx) * zoom) * s, (pivot + (side_y + (left_h - up) / 2.0 - pivot) * zoom) * s],
        h3: [left_w / 2.0 * s * zoom * lgrown, (left_h + up) / 2.0 * s * zoom * lgrown],
        r3: view::SIDE_H / 2.0 * s * zoom * lgrown,
        blend3: neck(lsplit),
        c: [(cx + mid_x * zoom) * s, (pivot + (y + (k.h - up) / 2.0 - pivot) * zoom) * s],
        h: [mid_w / 2.0 * s * zoom, (k.h + up) / 2.0 * s * zoom],
        fillet: k.attach * (1.0 - k.away) * 9.0 * s,
        r: k.r.min(k.h / 2.0).min(k.w / 2.0) * s * zoom,
        s,
        glass: k.glass * (1.0 - low),
        low,
        light,
        tint: k.tint,
        pour: [hue[0], hue[1], hue[2], k.pour * (0.62 - 0.26 * k.tint) + (1.0 - k.pour) * 0.8 * low],
        ..Default::default()
    };
    if apart > 0.01 {
        for (i, o) in (0..all.len()).filter(|i| *i != mine).zip(&mut c.more) {
            *o = [(cx + part_x(i) * zoom) * s, c.c[1], part_w / 2.0 * s * zoom, c.h[1]];
        }
        c.round = c.r;
        c.blend = 24.0 * (apart * (1.0 - apart)).max(0.0) * s;
    } else if k.orbs.iter().any(|o| o[2] > 1.0) {
        let mut on_way = 0.0f32;
        for (o, [x, oy, big]) in c.more.iter_mut().zip(k.orbs).filter(|(_, o)| o[2] > 1.0) {
            let half = view::ORB / 2.0 * (0.5 + 0.5 * big / 100.0).min(1.1) * s * zoom;
            *o = [(cx + x * zoom) * s, (pivot + (y + oy - pivot) * zoom) * s, half, half];
            on_way = on_way.max(1.0 - big / 100.0);
        }
        c.round = view::ORB * s;
        c.blend = (2.0 + 20.0 * on_way.clamp(0.0, 1.0)) * s;
    }
    gfx.frame(c, sync, |g| {
        g.zoom(s, zoom, (cx, pivot));
        // The old content leaves quickly, the new one follows; the artwork glides between them.
        let (out, inn) = ((1.0 - k.fade * 3.0).max(0.0), ((k.fade - 0.25) / 0.75).max(0.0));
        let pen = |m: Mode, a: f32| Pen { g, x: cx - view::size(m, d).0 / 2.0, y, a, light };
        if k.prev != k.mode {
            pen(k.prev, out).draw(k.prev, d, None);
        }
        pen(k.mode, inn).draw(k.mode, d, k.hot);
        let weight = |f: &dyn Fn(Mode) -> bool| match (f(k.prev), f(k.mode)) {
            (true, true) => 1.0,
            (_, true) => inn,
            (true, _) => out,
            _ => 0.0,
        };
        let row = |a: f32| Pen { g, x: cx, y, a, light };
        let a = weight(&|m| m == Mode::Pick);
        if a > 0.0 {
            row(a).parts(part_step, part_w, d, &k.lit);
        }
        let a = weight(&view::expanded);
        if a > 0.0 {
            let lit: Vec<f32> = all.iter().enumerate().map(|(i, p)| {
                let on = |m: Mode| if m == Mode::Pick { k.lit[i] } else { (view::page_of(m) == *p) as u8 as f32 };
                on(k.prev) + (on(k.mode) - on(k.prev)) * k.fade
            }).collect();
            // Without the row the other pages float beside the island.
            let rows = if d.bubbles { k.zones } else { 1.0 } * (1.0 - apart * 4.0).max(0.0);
            let step = view::STEP + (view::ZONES / n - view::STEP) * k.zones;
            row(a * rows).icons(step, k.zones, d, &lit, k.hot);
            let rest = (1.0 - apart * 4.0).max(0.0) * (1.0 - k.zones * 2.0).max(0.0);
            if k.prev != k.mode && view::expanded(k.prev) {
                row(out * rest).marks(k.prev, d);
                row(inn * rest).marks(k.mode, d);
            } else {
                row(a * rest).marks(k.mode, d);
            }
        }
        for p in [Mode::Main, Mode::Call, Mode::Music, Mode::System, Mode::Files] {
            let [x, oy, big] = k.orbs[view::place_of(p)];
            let a = ((big - 45.0) / 45.0).clamp(0.0, 1.0);
            if a > 0.0 {
                Pen { g, x: cx, y, a, light }.orb(p, (x, oy), d, k.hot == Some(Action::Page(p)));
            }
        }
        let (from, to) = (view::art_rect(k.prev, d).is_some(), view::art_rect(k.mode, d).is_some());
        let a = match (from, to) {
            (true, true) => 1.0,
            (_, true) => inn,
            (true, _) => out,
            _ => 0.0,
        };
        if a > 0.0 {
            Pen { g, x: cx, y, a, light }.art(k.art, d);
        }
        let a = ((split - 0.55) / 0.4).clamp(0.0, 1.0);
        if a > 0.0 {
            Pen { g, x: side_x, y: side_y, a, light }.small(side_w, k.tip, d);
        }
        let a = ((lsplit - 0.55) / 0.4).clamp(0.0, 1.0);
        if a > 0.0 {
            Pen { g, x: left_x, y: side_y, a, light }.small_left(left_w, k.left_tip, d);
        }
    })
}

/// 1 for a bright desktop, 0 for a dark one, `None` inside when it is in between and
/// should stay as it is. The area is centred, vertically too unless `top` is given.
fn brightness(bg: &[u8], (w, h): (u32, u32), (iw, ih): (f32, f32), top: Option<f32>) -> Option<Option<f32>> {
    let (w, h, iw, ih) = (w as usize, h as usize, iw as usize, ih as usize);
    if bg.len() != w * h * 4 {
        return None;
    }
    let (x0, y0) = ((w - iw.min(w)) / 2, top.map_or((h - ih.min(h)) / 2, |t| t as usize));
    let (mut sum, mut n) = (0.0f32, 0.0f32);
    for y in (y0..(y0 + ih).min(h)).step_by(6) {
        for x in (x0..(x0 + iw).min(w)).step_by(6) {
            let p = &bg[(y * w + x) * 4..];
            sum += 0.0722 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.2126 * p[2] as f32;
            n += 255.0;
        }
    }
    let l = sum / n.max(1.0);
    Some(if l > 0.62 { Some(1.0) } else if l < 0.52 { Some(0.0) } else { None })
}

/// Top centre of the primary monitor.
/// The screen the island lives on.
fn monitor() -> RECT {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), &mut mi) };
    mi.rcMonitor
}

fn place() -> (RECT, f32) {
    unsafe {
        let mon = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let s = dx as f32 / 96.0;
        let (w, h) = ((CANVAS.0 * s) as i32, (CANVAS.1 * s) as i32);
        let m = monitor();
        let x = m.left + (m.right - m.left - w) / 2;
        (RECT { left: x, top: m.top, right: x + w, bottom: m.top + h }, s)
    }
}

fn run() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        OleInitialize(None)?;
        #[cfg(feature = "shots")]
        if let Some(dir) = std::env::args().nth(1) {
            return shots::run(&dir);
        }
        // A newly started copy takes over from the running one, so an update needs no manual quit.
        let running = CreateMutexW(None, false, w!("UltraAccessories.Island"))?;
        if WaitForSingleObject(running, 0) == WAIT_TIMEOUT {
            if let Ok(old) = FindWindowW(None, w!("Ultra Island input")) {
                let _ = PostMessageW(Some(old), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            if WaitForSingleObject(running, 4000) == WAIT_TIMEOUT {
                return Ok(());
            }
        }
        let _ = std::fs::remove_file(data_dir().join("island.log"));
        log(concat!("Ultra Island ", env!("CARGO_PKG_VERSION")));

        let inst = GetModuleHandleW(None)?;
        let class = w!("UltraIsland");
        for name in [class, w!("UltraIslandInput")] {
            RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(wndproc), hInstance: inst.into(), lpszClassName: name, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        }
        let base = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED;
        // Drawing happens in a click-through window; a second, invisible one of the
        // island's exact size takes the mouse, so nothing around it is ever blocked.
        let mut style = base | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP;
        if cfg!(feature = "shots") {
            // Wine shows neither layered nor composed Direct3D windows.
            style &= !(WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP);
        }
        let render = CreateWindowExW(style, class, w!("Ultra Island"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)?;
        let input = CreateWindowExW(base, w!("UltraIslandInput"), w!("Ultra Island input"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)?;
        let _ = SetLayeredWindowAttributes(render, COLORREF(0), 255, LWA_ALPHA);
        SetLayeredWindowAttributes(input, COLORREF(0), 1, LWA_ALPHA)?;
        INPUT.store(input.0 as isize, Ordering::Relaxed);

        if let Err(e) = files::accept_drops(input, |d| push(Event::Drop(d))) {
            log(&format!("drag and drop: {e}"));
        }
        if let Err(e) = snap::listen(input) {
            log(&format!("screenshot keys: {e}"));
        }
        SetWinEventHook(EVENT_SYSTEM_CAPTURESTART, EVENT_SYSTEM_CAPTURESTART, None, Some(on_capture), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        let _ = AddClipboardFormatListener(input);

        let mut app = App::new(render, input)?;
        // Something may be planned from before.
        tell(SEARCH, None, LEAVE, 0);
        'main: loop {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'main;
                }
                DispatchMessageW(&msg);
            }
            while let Some(e) = EVENTS.with_borrow_mut(|e| e.pop_front()) {
                match e {
                    Event::Island(m, w, l) => app.event(m, w, l)?,
                    Event::Shot => app.expose(),
                    Event::Drop(d) => app.drop(d),
                }
            }
            let wait = app.tick()?;
            if !wait.is_zero() {
                MsgWaitForMultipleObjectsEx(None, wait.as_millis() as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
        capture::stop();
        app.silence();
        app.tray(NIM_DELETE);
        app.appbar(ABM_REMOVE);
        Ok(())
    }
}

/// Runs until the end; true when the user chose to quit in the menu.
pub fn main() -> bool {
    std::panic::set_hook(Box::new(|p| log(&format!("crash: {p}"))));
    if let Err(e) = run() {
        log(&format!("stopped: {e}"));
        let m = HSTRING::from(format!("Ultra Island: {e}"));
        unsafe { MessageBoxW(None, &m, w!("Ultra Island"), MB_ICONERROR) };
    }
    QUIT.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_of_silence_from_the_helpers() {
        let (f, silent) = parse_focus("\u{feff}id=work\r\nname=Práca\r\nicon=briefcase\r\ncolor=#ff8000\r\nuntil=0\r\nsilent=1\r\n").unwrap();
        assert!(silent && f.id == "work" && f.name == "Práca" && f.icon == icons::of_mode("briefcase") && f.color[0] == 1.0 && f.color[2] == 0.0);
        assert!(parse_focus("id=\nname=\n").is_none() && parse_focus("").is_none());
    }
}
