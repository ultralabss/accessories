//! Ultra Bar: a dock and a top bar for Windows 11 in the style of the Ultra Island.
#![allow(clippy::too_many_arguments)]

mod appmenu;
mod agenda;
mod links;
mod apps;
mod aside;
mod away;
mod deskclick;
/// Which VPNs are connected, as the island finds out.
#[path = "../../island/src/vpn.rs"]
#[allow(dead_code)]
mod adapters;
#[allow(dead_code)]
#[path = "../../island/src/audio.rs"]
mod audio;
mod badge;
mod bar;
mod block;
mod brightness;
#[path = "../../island/src/capture.rs"]
mod capture;
mod config;
#[path = "../../ui/controls.rs"]
mod controls;
mod deskmenu;
mod deskpop;
#[cfg(feature = "shots")]
mod fakeshell;
mod day;
mod ics;
mod dock;
mod draw;
#[path = "../../island/src/fullscreen.rs"]
mod fullscreen;
#[allow(dead_code)]
#[path = "../../island/src/gfx.rs"]
mod gfx;
mod icons;
mod lend;
#[allow(dead_code)]
#[path = "../../island/src/media.rs"]
mod media;
mod edges;
mod fan;
mod fly;
mod reveal;
mod still;
mod stack;
mod shade;
mod snapbar;
mod sound;
mod keys;
mod mixer;
mod modes;
#[path = "../../ui/modes.rs"]
mod signs;
mod output;
mod peek;
mod pop;
#[cfg(feature = "shots")]
mod shots;
#[path = "../../island/src/slide.rs"]
mod slide;
#[path = "../../island/src/snap.rs"]
mod snap;
mod status;
mod surface;
mod taskbar;
mod steam;
mod tray;
mod traymenu;
mod vpn;
mod wants;
mod watch;
#[path = "../../ui/accent.rs"]
mod accent;
#[path = "../../ui/pointer.rs"]
mod pointer;
#[path = "../../ui/field.rs"]
mod field;
mod weather;
mod wlan;

use apps::Apps;
use bar::{Form, Hit, Layout};
use config::{Config, Edge, Place};
use dock::{Cell, Kind, Lens, Stand};
use draw::Spring;
use fullscreen::State;
use pop::{Act, Content, Dir, Item, Pop};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    io::Write,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    time::{Duration, Instant},
};
use wlan::Network;
use wants::What;
use surface::{height, width, Shape, Surface};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Globalization::*,
        Graphics::{Dwm::DwmFlush, Gdi::*},
        System::{LibraryLoader::GetModuleHandleW, Ole::OleInitialize, Power, Shutdown::LockWorkStation, Threading::*},
        UI::{Accessibility::*, Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

/// `WM_CLOSE` to a window of this class quits the program and brings the taskbar back.
pub const CLASS: PCWSTR = w!("UltraBarInput");

const WM_BACKGROUND: u32 = WM_APP + 1;
const WM_VOLUME: u32 = WM_APP + 2;
const WM_AUDIODEV: u32 = WM_APP + 3;
const WM_TRAYICONS: u32 = WM_APP + 4;
const WM_ICON: u32 = WM_APP + 5;
const WM_STATUS: u32 = WM_APP + 6;
const WM_WEATHER: u32 = WM_APP + 7;
const WM_TRAYMENU: u32 = WM_APP + 8;
const WM_VPN: u32 = WM_APP + 9;
const WM_BRIGHT: u32 = WM_APP + 10;
const WM_PEEK: u32 = WM_APP + 11;
const WM_DESKMENU: u32 = WM_APP + 12;
const WM_APPBAR: u32 = WM_APP + 13;
const WM_STACK: u32 = WM_APP + 14;
const WM_MEDIA: u32 = WM_APP + 15;
const WM_NOTES: u32 = WM_APP + 16;
const WM_DAYS: u32 = WM_APP + 17;
const WM_BADGE: u32 = WM_APP + 18;
const WM_MIXER: u32 = WM_APP + 19;
/// A click on the empty desktop, the place in LPARAM.
const WM_DESKTOP: u32 = WM_APP + 20;
/// After a full screen, until the glass looks at the desktop again.
const CALM: Duration = Duration::from_millis(250);

pub fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn log(s: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("bar.log")) {
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let _ = writeln!(f, "{:02}:{:02}:{:02} {s}", t.wHour, t.wMinute, t.wSecond);
    }
}
/// The island shows a microphone, or no longer does; what exactly is a property of its window.
fn microphone_message() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.Microphone")) })
}
/// The island asks for the menu of the tray icon of a program (its process), at the pointer.
fn tray_menu_message() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.TrayMenu")) })
}
/// Opens the panel of the clock (WPARAM 0) or of the weather (1), for the widgets.
fn panel_message() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.BarPanel")) })
}
/// What the shell tells windows that ask for it; `HSHELL_FLASH` is a redraw with the top bit set.
fn shell_message() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("SHELLHOOK")) })
}
const HSHELL_FLASH: usize = 0x8006;
pub fn taskbar_created() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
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

#[derive(Clone, Copy, PartialEq, Debug)]
enum Win {
    Bar,
    Dock,
    Tip,
    Panel,
    /// A small submenu beside a menu of the panel.
    Side,
    /// The strip on both sides of the dock.
    Row,
    /// The downloads spread out.
    Fan,
}
// Window procedures only queue; the main loop owns all state, so nested messages never re-enter it.
enum Event {
    Input(Win, u32, WPARAM, LPARAM),
    Thumb(isize, u32, LPARAM),
    Window(u32, isize),
    Shot,
    Escape,
}
thread_local! {
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
    /// Window, x and y of its icon in the dock.
    static ICONS: RefCell<Vec<(isize, i32, i32)>> = const { RefCell::new(vec![]) };
    /// Windows that take clicks without doing anything.
    /// Input window that comes to the front with the next click, see `take_front`.
    static TAKES: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
    static QUIET: RefCell<Vec<isize>> = const { RefCell::new(vec![]) };
    static INPUTS: RefCell<Vec<(isize, Win)>> = const { RefCell::new(vec![]) };
}
/// Sent to the window of class `CLASS` with a window as WPARAM: the middle of its program's icon
/// in the dock, x in bits 0 to 15 and y in 16 to 31, both signed, with bit 32 set; 0 without one.
fn icon_message() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.DockIcon")) })
}
/// Left and right button and Esc, down now or pressed since the last call.
fn pressed() -> [bool; 3] {
    [VK_LBUTTON, VK_RBUTTON, VK_ESCAPE].map(|k| unsafe { GetAsyncKeyState(k.0 as i32) } != 0)
}
fn class(h: HWND) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut b) }.max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}
fn push(e: Event) {
    EVENTS.with_borrow_mut(|q| q.push_back(e));
}

extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(win) = INPUTS.with_borrow(|i| i.iter().find(|i| i.0 == h.0 as isize).map(|i| i.1)) {
        match m {
            WM_CHAR | WM_KEYDOWN | WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_MOUSEWHEEL | WM_DISPLAYCHANGE | WM_DPICHANGED | WM_TIMECHANGE | WM_BACKGROUND..=WM_DAYS | WM_MIXER | WM_DESKTOP => {
                push(Event::Input(win, m, w, l));
                return LRESULT(0);
            }
            WM_MOUSEACTIVATE => return LRESULT(if TAKES.get() == h.0 as isize { MA_ACTIVATE } else { MA_NOACTIVATE } as _),
            WM_SETCURSOR => return pointer::answer(),
            _ if m == snap::message() => push(Event::Shot),
            WM_INPUT => {
                if snap::is_shot(l) {
                    push(Event::Shot);
                } else if shade::is_escape(l) {
                    push(Event::Escape);
                }
            }
            WM_CLOSE => {
                unsafe { PostQuitMessage(0) };
                return LRESULT(0);
            }
            WM_ENDSESSION if w.0 != 0 => {
                // The process ends when this returns, so the taskbar has to be back by then.
                if win == Win::Bar {
                    tray::stop();
                    snapbar::restore(true);
                    taskbar::restore();
                }
                return LRESULT(0);
            }
            // Bit 32 tells an answer from none.
            _ if win == Win::Bar && m == icon_message() => {
                let p = ICONS.with_borrow(|i| i.iter().find(|i| i.0 == w.0 as isize).copied());
                return LRESULT(p.map_or(0, |(_, x, y)| 1 << 32 | (y as u16 as isize) << 16 | x as u16 as isize));
            }
            _ if win == Win::Bar && m == lend::message() => {
                if w.0 < 3 {
                    return LRESULT(lend::answer(w.0));
                }
                push(Event::Input(win, m, w, l));
                return LRESULT(1);
            }
            _ if win == Win::Bar && (m == taskbar_created() || m == config::changed_message() || m == microphone_message() || m == tray_menu_message() || m == panel_message() || m == modes::message() || m == shell_message() && w.0 == HSHELL_FLASH) => push(Event::Input(win, m, w, l)),
            _ => {}
        }
    }
    if m == WM_MOUSEACTIVATE && QUIET.with_borrow(|q| q.contains(&(h.0 as isize))) {
        return LRESULT(MA_NOACTIVATE as _);
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}
extern "system" fn plainproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}
extern "system" fn thumbproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONUP | WM_MBUTTONUP => {
            push(Event::Thumb(h.0 as isize, m, l));
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as _),
        WM_SETCURSOR => pointer::answer(),
        WM_CLOSE => LRESULT(0),
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}
extern "system" fn winevent(_: HWINEVENTHOOK, e: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 || child != 0 || h.is_invalid() {
        return;
    }
    // Controls inside windows come and go all the time.
    if e >= EVENT_OBJECT_CREATE && unsafe { GetWindowLongW(h, GWL_STYLE) } as u32 & WS_CHILD.0 != 0 {
        return;
    }
    push(Event::Window(e, h.0 as isize));
}

/// Path of a program in the list of those that make sound.
fn app_key(m: &bar::Model, i: usize) -> Option<String> {
    m.mix.apps.get(i).map(|x| x.key.clone())
}

fn date_time(format: &str) -> (String, String) {
    let mut b = [0u16; 96];
    let text = |b: &[u16], n: i32| String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]);
    unsafe {
        let locale = if slovak() { w!("sk-SK") } else { w!("en-GB") };
        let n = GetDateFormatEx(locale, ENUM_DATE_FORMATS_FLAGS(0), None, &HSTRING::from(format), Some(&mut b), PCWSTR::null());
        let d = text(&b, n);
        let n = GetTimeFormatEx(locale, TIME_FORMAT_FLAGS(0), None, w!("HH:mm"), Some(&mut b));
        let mut c = d.chars();
        // Day names start in lower case in Slovak, a label does not.
        (c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()), text(&b, n))
    }
}

/// A monitor, mostly the primary one.
#[derive(Clone, Copy, PartialEq)]
struct Screen {
    m: RECT,
    s: f32,
}
impl Screen {
    fn read() -> Screen {
        Screen::at(POINT::default())
    }
    /// The monitor at a point.
    fn at(p: POINT) -> Screen {
        unsafe {
            let mon = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY);
            let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            Screen { m: mi.rcMonitor, s: x as f32 / 96.0 }
        }
    }
    fn w(&self) -> f32 {
        width(self.m) as f32 / self.s
    }
    fn h(&self) -> f32 {
        height(self.m) as f32 / self.s
    }
    /// A strip `depth` dips deep along one edge.
    fn along(&self, e: Edge, depth: f32) -> RECT {
        let d = (depth * self.s).ceil() as i32;
        match e {
            Edge::Bottom => RECT { top: self.m.bottom - d.min(height(self.m)), ..self.m },
            Edge::Left => RECT { right: self.m.left + d.min(width(self.m)), ..self.m },
            Edge::Right => RECT { left: self.m.right - d.min(width(self.m)), ..self.m },
        }
    }
    fn top(&self, from: f32, depth: f32) -> RECT {
        RECT { left: self.m.left + (from * self.s) as i32, bottom: self.m.top + (depth * self.s).ceil() as i32, ..self.m }
    }
}

/// Space between the upper edge and a floating bubble; the island uses the same.
const TOP: f32 = 8.0;
/// Where the bar's window begins, right of the middle of the screen, unless it also has something
/// to show on the other side of the island.
const HALF: f32 = 40.0;
/// Between the bar and the island.
const GAP: f32 = 8.0;
/// From the bar to the corner of the screen in a dock as wide as the screen.
const EDGE: f32 = 8.0;

/// The piece of the bar on the other side of the island.
struct Tail {
    layout: Layout,
    /// Its right end in the bar's window.
    end: Spring,
    len: Spring,
    show: Spring,
}
impl Tail {
    fn rect(&self, top: f32) -> [f32; 4] {
        [self.end.x - self.len.x, top, self.len.x, bar::LINE]
    }
}

/// Opens or closes our own search; without it, or with it switched off, Windows gets the keys.
fn search_or(keys: &[VIRTUAL_KEY]) {
    unsafe {
        if let Ok(h) = FindWindowW(w!("UltraSearch"), None) {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid);
            let mut done = 0;
            SendMessageTimeoutW(h, RegisterWindowMessageW(w!("UltraAccessories.Search")), WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 200, Some(&mut done));
            if done == 1 {
                return;
            }
        }
    }
    tray::keys(keys);
}

/// Whose menu is open.
enum Menu {
    Ours,
    /// Key of an icon in the dock and the windows its program had.
    App(String, Vec<isize>),
    /// The icon, and whether a left click brings its menu.
    Tray(tray::Icon, bool),
    /// The keyboard layouts.
    Keys(Vec<isize>),
    /// Stands in for a menu that cannot be read.
    Short(tray::Icon),
    Bin,
    Downloads(Vec<PathBuf>),
}
struct OpenMenu {
    menu: Menu,
    win: Win,
    at: ((f32, f32), Dir),
    items: Vec<Item>,
    /// Submenus gone into.
    path: Vec<usize>,
}

/// What the pointer holds.
enum Hold {
    None,
    Cell { i: usize, from: (f32, f32), moved: bool },
    /// Resizing by the divider: size and pointer distance at the start.
    Divider { size: f32, from: f32 },
}

struct App {
    cfg: Config,
    screen: Screen,
    bar: Surface,
    bar_in: HWND,
    dock: Surface,
    dock_in: HWND,
    /// Names and previews at the dock, panels at the bar.
    tip: Pop,
    panel: Pop,
    side: Pop,
    d: bar::Model,
    layout: Layout,
    tail: Option<Tail>,
    /// Where the island was when the bar was laid out.
    beside: Option<(f32, f32)>,
    /// The same of the menu on the left.
    menu_end: f32,
    /// The bar's window reaches across the island, and whether it should.
    wide: (bool, bool),
    /// What `place_inputs` last cut the bar's input window to.
    cut: std::cell::Cell<Option<[i32; 6]>>,
    /// The bar without and with its tray icons, while they go in or come out.
    fold: Option<(Layout, Layout)>,
    bar_x: Spring,
    bar_len: Spring,
    bar_show: Spring,
    hot: Option<(Hit, Spring)>,
    pressed: Option<Hit>,
    bar_since: Option<Instant>,

    apps: Apps,
    cells: Vec<Cell>,
    size: f32,
    dock_len: Spring,
    dock_mid: Spring,
    dock_show: Spring,
    pointer: (f32, f32),
    over_dock: bool,
    over: Option<(String, Instant)>,
    left_at: Option<Instant>,
    /// The last window in front and whether it is Start or search.
    fronted: (isize, bool),
    /// The button went down on the dock while Start was in front.
    took: bool,
    hold: Hold,
    started: HashMap<String, Instant>,
    badges: badge::Badges,
    /// What the widget of unread messages was told last.
    unread: Option<String>,
    /// Whether notifications are read for the badges.
    counting: bool,
    /// When Windows' bar of layouts gets its place back after a drag.
    bar_back: Option<Instant>,
    recent: Vec<isize>,
    icons: HashMap<String, apps::Pixels>,
    icon_slot: apps::IconSlot,
    icon_tx: Sender<String>,
    asked: Vec<String>,
    fan: fan::Fan,
    media_slot: media::Slot,
    /// Only once the control centre shows what plays.
    media_tx: Option<Sender<media::Cmd>>,
    /// Program and cover of what plays: icon in `icons`, number of the cover.
    media_of: (String, u32),
    /// The bin and the downloads.
    stack: stack::Stack,
    stack_slot: stack::Slot,

    sound_tx: Sender<sound::Cmd>,
    mix_slot: mixer::Slot,
    mix_tx: Sender<mixer::Cmd>,
    /// The programs that make sound are on screen, and when we last changed something there.
    mix_seen: bool,
    mix_at: Option<Instant>,
    status_slot: status::Slot,
    status_tx: Sender<status::Cmd>,
    /// Where the pointer has just moved.
    moved: Option<Win>,
    shade: shade::Shade,
    /// A game that wants nothing over it, looked up once a second.
    game: bool,
    /// Switches clicked and not yet carried out.
    wants: wants::Wants,
    /// Sound switched on or off by a click, and when.
    muted: Option<(bool, Instant)>,
    bright_tx: Sender<brightness::Cmd>,
    peek_slot: peek::Slot,
    peek_tx: Sender<(Vec<isize>, i32)>,
    weather_slot: weather::Slot,
    weather_tx: Sender<weather::Order>,
    strips: [taskbar::Strip; 2],
    hooks: Vec<HWINEVENTHOOK>,
    island: Option<(isize, HWINEVENTHOOK)>,
    real_taskbar: isize,
    refresh_at: Option<Instant>,
    push_at: Option<(Instant, isize)>,
    /// What was free before the dock went to another edge, and when to look again, how often.
    room_for: Option<(RECT, Instant, u8)>,
    /// Windows that were minimized then.
    room_later: (RECT, Vec<isize>),
    /// Windows there have been, and when to look whether a new one lies on the dock.
    seen: Option<HashSet<isize>>,
    fresh: Vec<(Instant, isize)>,
    /// How often in a row Windows did not know our strips, and the window moved last with how often.
    forgot: u32,
    kept: (isize, u32),
    /// The display mode has changed; looked at once it has settled.
    screen_at: Option<Instant>,
    /// Item of the bar the panel belongs to.
    /// The client was told that the VPN is in sight.
    notes_slot: agenda::NoteSlot,
    notes_tx: Sender<agenda::Tell>,
    days_slot: agenda::DaySlot,
    days_tx: Sender<agenda::Order>,
    day_seen: bool,
    vpn_seen: bool,
    /// The VPN's icon in the bar lights up while one is connected.
    vpn_lit: Spring,
    /// The window in front before the form took the keyboard.
    vpn_before: Option<HWND>,
    /// First half of a character that takes two messages.
    vpn_wide: Option<u16>,
    panel_at: Hit,
    menu: Option<OpenMenu>,
    /// Row of the menu that the submenu beside it belongs to.
    side_of: Option<usize>,
    /// What the pointer has just moved to, and when: that row, or none.
    side_next: Option<(Option<usize>, Instant)>,
    /// Tray icon whose menu was asked for.
    desk: deskpop::DeskPop,
    tray_icon: Option<tray::Icon>,
    tray_tx: Sender<traymenu::Cmd>,
    tray_slot: traymenu::Slot,
    /// Icon the bubble beside the dock belongs to.
    tip_of: Option<String>,
    /// The icon clicked last. No name or preview there until the pointer has been elsewhere.
    clicked: Option<String>,
    /// Quick settings of Windows came up: when to go on, and whether they were sent away.
    quick: Option<(Instant, bool)>,
    edges: edges::Edges,
    /// Windows' own arranging is off for a drag, and the button was last seen down then.
    paused: Option<Instant>,
    /// Windows of Explorer that came up during drags, for the log.
    came: Vec<String>,
    /// What a program in full screen means for the bar and for the dock.
    room: [State; 2],
    watch: [fullscreen::Watch; 2],
    follow: fullscreen::Follow,
    /// When the glass looks at the desktop again after a full screen.
    style_at: Option<Instant>,
    watched: Instant,
    pace: Pace,
    /// In charge of the bar and the dock while they are out over a program in full screen.
    slide: [slide::Slide; 2],
    /// The last one of `note_large`.
    large: (isize, RECT),
    row: HWND,
    row_down: bool,
    away: away::Away,
    reveal: reveal::Reveal,
    lend: lend::Lend,
    awake_until: Option<Instant>,
    /// The window in front and its class, as of the last look.
    before: (isize, String),
    /// When a menu, a panel or the search was closed by a click.
    shut: Option<Instant>,
    /// This press only brings the windows back.
    swallow: bool,
    proof: [Proof; 2],
    /// Windows has told us before which of our pictures reached the screen.
    counts: bool,
    /// Whether the windows of the bar and the dock are on screen, also while they leave.
    up: [bool; 2],
    exposed: Option<Instant>,
    reduced: bool,
    slow: Instant,
    last: Instant,
}

impl App {
    fn new(w: [HWND; 17], shade: HWND) -> Result<App> {
        let [bar, bar_in, dock, dock_in, tip, tip_in, panel, panel_in, side, side_in, edges, desk, desk_in, desk_side, desk_side_in, fan, fan_in] = w;
        let cfg = Config::load();
        set_language(&cfg.lang);
        let mut anim = BOOL(1);
        let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anim as *mut _ as _), Default::default()) };
        let icon_slot = apps::IconSlot::default();
        let status_slot = status::Slot::default();
        let tray_slot = traymenu::Slot::default();
        let peek_slot = peek::Slot::default();
        let weather_slot = weather::Slot::default();
        let (notes_slot, days_slot) = (agenda::NoteSlot::default(), agenda::DaySlot::default());
        let mix_slot = mixer::Slot::default();
        let stack_slot = stack::Slot::default();
        stack::start(bar_in, WM_STACK, stack_slot.clone());
        let mut a = App {
            screen: Screen::read(),
            bar: Surface::new(bar),
            bar_in,
            dock: Surface::new(dock),
            dock_in,
            tip: Pop::new(tip, tip_in),
            panel: Pop::new(panel, panel_in),
            side: Pop::new(side, side_in),
            side_of: None,
            side_next: None,
            desk: deskpop::DeskPop::new([desk, desk_in, desk_side, desk_side_in], bar_in, WM_DESKMENU, 5),
            d: bar::Model { sk: slovak(), vpn: vpn::Menu::new(slovak()), day: day::Panel::new(slovak()), open: cfg.tray_open && !cfg.tray_menu, tray_menu: cfg.tray_menu, win_panel: cfg.win_panel, battery: status::battery(), lang: status::language(), ..Default::default() },
            layout: Layout { size: (0.0, bar::LINE), items: vec![] },
            tail: None,
            beside: None,
            menu_end: 0.0,
            wide: (false, false),
            cut: Default::default(),
            fold: None,
            bar_x: Spring::at(0.0),
            bar_len: Spring::at(0.0),
            bar_show: Spring::at(0.0),
            hot: None,
            pressed: None,
            bar_since: None,
            apps: Apps::load(),
            cells: vec![],
            size: cfg.size,
            dock_len: Spring::at(0.0),
            dock_mid: Spring::at(0.0),
            dock_show: Spring::at(0.0),
            pointer: (0.0, 0.0),
            over_dock: false,
            over: None,
            left_at: None,
            fronted: (0, false),
            took: false,
            hold: Hold::None,
            started: Default::default(),
            badges: Default::default(),
            unread: None,
            counting: false,
            bar_back: None,
            recent: vec![],
            icons: Default::default(),
            icon_tx: apps::icon_loader(bar_in, WM_ICON, icon_slot.clone()),
            icon_slot,
            asked: vec![],
            fan: fan::Fan::new(fan, fan_in),
            media_slot: Default::default(),
            media_tx: None,
            media_of: Default::default(),
            stack: Default::default(),
            stack_slot,
            sound_tx: sound::start(bar_in, WM_VOLUME, WM_AUDIODEV),
            mix_tx: mixer::start(bar_in, WM_MIXER, mix_slot.clone()),
            mix_slot,
            mix_seen: false,
            mix_at: None,
            moved: None,
            shade: shade::Shade::new(shade),
            game: false,
            wants: Default::default(),
            muted: None,
            status_tx: status::start(bar_in, WM_STATUS, status_slot.clone()),
            status_slot,
            bright_tx: brightness::start(bar_in, WM_BRIGHT),
            peek_tx: peek::start(bar_in, WM_PEEK, peek_slot.clone()),
            peek_slot,
            weather_tx: weather::start(bar_in, WM_WEATHER, weather_slot.clone()),
            weather_slot,
            strips: [taskbar::Strip::new(bar_in, WM_APPBAR), taskbar::Strip::new(dock_in, WM_APPBAR)],
            hooks: vec![],
            island: None,
            real_taskbar: 0,
            refresh_at: None,
            push_at: None,
            room_for: None,
            room_later: (RECT::default(), vec![]),
            seen: None,
            fresh: vec![],
            forgot: 0,
            kept: (0, 0),
            screen_at: None,
            panel_at: Hit::Control,
            notes_tx: agenda::notes(bar_in, WM_NOTES, notes_slot.clone()),
            notes_slot,
            days_tx: agenda::days(bar_in, WM_DAYS, days_slot.clone()),
            days_slot,
            day_seen: false,
            vpn_seen: false,
            vpn_lit: Spring::at(0.0),
            vpn_before: None,
            vpn_wide: None,
            menu: None,
            tray_icon: None,
            tray_tx: traymenu::start(bar_in, WM_TRAYMENU, tray_slot.clone()),
            tray_slot,
            tip_of: None,
            clicked: None,
            quick: None,
            edges: edges::Edges::new(edges),
            paused: None,
            came: vec![],
            room: Default::default(),
            watch: Default::default(),
            follow: Default::default(),
            style_at: None,
            watched: Instant::now(),
            pace: Pace::default(),
            slide: Default::default(),
            large: Default::default(),
            row: HWND::default(),
            row_down: false,
            away: Default::default(),
            reveal: Default::default(),
            lend: lend::Lend::new(),
            awake_until: None,
            before: Default::default(),
            shut: None,
            swallow: false,
            proof: Default::default(),
            counts: false,
            up: [false; 2],
            exposed: None,
            reduced: !anim.as_bool(),
            slow: Instant::now(),
            last: Instant::now(),
            cfg,
        };
        a.d.modes.read();
        a.order_weather();
        a.follow_media();
        a.watch_windows();
        a.apps.refresh();
        a.sync_cells(true);
        a.taskbar_mode();
        a.arrange_all()?;
        a.apply_style();
        Ok(a)
    }

    // --- settings and layout

    fn hidden(&self) -> bool {
        !self.bar_on() && !self.dock_on()
    }
    fn bar_on(&self) -> bool {
        // Beside the dock it gives way together with it.
        self.cfg.bar && !(self.room[0] == State::Hidden && self.cfg.fullscreen_hide) && !(self.lend.out() && self.cfg.place == Place::Dock)
    }
    fn dock_on(&self) -> bool {
        self.cfg.dock && !(self.room[1] == State::Hidden && self.cfg.fullscreen_hide)
    }
    /// A program fills the screen, whether or not something of ours is out over it.
    fn full(&self) -> bool {
        self.room[0] != State::Shown
    }
    fn form(&self) -> Form {
        match (self.cfg.place, self.cfg.edge) {
            (Place::Dock, Edge::Bottom) => Form::Row(self.size + dock::PAD * 2.0),
            (Place::Dock, _) => Form::Column(self.size + self.pad() * 2.0),
            _ => Form::Line,
        }
    }
    fn vertical(&self) -> bool {
        self.cfg.edge != Edge::Bottom
    }
    /// Length of the screen edge the dock stands on.
    fn edge_len(&self) -> f32 {
        if self.vertical() { self.screen.h() } else { self.screen.w() }
    }
    fn top(&self) -> f32 {
        if self.cfg.attached { 0.0 } else { TOP }
    }
    fn pad(&self) -> f32 {
        dock::pad(self.size, self.cfg.bar && self.cfg.place == Place::Dock && self.vertical())
    }
    /// Between the edge of the screen and the dock.
    fn gap(&self) -> f32 {
        if self.cfg.full { 0.0 } else { dock::GAP }
    }
    /// The bar lies in the glass of a dock as wide as the screen.
    fn inside(&self) -> bool {
        self.cfg.full && self.cfg.dock && self.cfg.place == Place::Dock
    }
    /// What other windows keep clear of.
    fn dock_room(&self) -> f32 {
        let bar = if let Form::Column(t) = self.form() { self.gap() + t } else { 0.0 };
        self.dock_reach().max(bar) + if self.cfg.full { 0.0 } else { 4.0 }
    }
    fn dock_reach(&self) -> f32 {
        self.gap() + self.size + self.pad() * 2.0
    }
    fn dock_depth(&self) -> f32 {
        // Enough for the largest size, so dragging the divider needs no new window.
        self.gap() + dock::PAD_MOST * 2.0 + config::SIZES.1 * (1.0 + dock::GROW) + 24.0
    }
    fn stand(&self) -> Stand {
        Stand { edge: self.cfg.edge, mid: self.dock_mid.x, depth: self.dock_depth(), size: self.size, gap: self.gap(), pad: self.pad(), full: self.cfg.full.then(|| self.edge_len()) }
    }

    /// Windows, reserved strips and capture, after anything that changes where things are.
    fn arrange_all(&mut self) -> Result<()> {
        let sc = self.screen;
        self.fit();
        let depth = self.dock_depth();
        // Enough for a full panel of the clock; on a small screen it shows less.
        let pop_room = (780.0 + Pop::margin()).min(sc.h() - TOP - bar::LINE);
        let (bar_area, panel_area) = if self.cfg.place == Place::Dock {
            (sc.along(self.cfg.edge, depth), sc.along(self.cfg.edge, depth + pop_room))
        } else {
            let was = self.bar_left();
            // Wine cannot rebuild a window, so tests may start with the wide one.
            self.wide.0 = self.wide.1 || cfg!(feature = "shots") && std::env::var_os("ULTRA_WIDE").is_some();
            let from = self.bar_left();
            // Everything stays where it is on the screen.
            for x in [Some(&mut self.bar_x), self.tail.as_mut().map(|t| &mut t.end)].into_iter().flatten() {
                (x.x, x.to) = (x.x + was - from, x.to + was - from);
            }
            (sc.top(from, TOP + bar::LINE + 24.0), sc.top(from, TOP + bar::LINE + pop_room))
        };
        if self.cfg.bar {
            self.bar.place(bar_area, sc.s)?;
            self.panel.surface.place(panel_area, sc.s)?;
            self.side.surface.place(panel_area, sc.s)?;
            if let Some(i) = self.bar.ink.as_ref().filter(|_| self.wide.0) {
                i.g.prepare_tiles()?;
            }
            if let Some(i) = &self.panel.surface.ink {
                i.g.prepare_tiles()?;
            }
        }
        if self.cfg.dock {
            self.dock.place(sc.along(self.cfg.edge, depth), sc.s)?;
            // The longest menu above the dock, or four of the widest previews beside it.
            self.tip.surface.place(sc.along(self.cfg.edge, depth + if self.vertical() { 1220.0 } else { 260.0 }), sc.s)?;
        }
        if let Err(e) = self.desk.arrange(self.cfg.desk_glass, sc) {
            log(&format!("desktop menu: {e}"));
        }
        self.relayout();
        self.show_windows();
        self.reserve();
        self.follow_island();
        Ok(())
    }

    fn reserve(&mut self) {
        let sc = self.screen;
        // A game in full screen does not need the strips moved, so they stay as they are.
        // As deep as the island, which stays there wherever the bar goes.
        let top = (self.cfg.top && (self.cfg.bar || self.cfg.dock)).then(|| (ABE_TOP, sc.top(0.0, self.top() + bar::LINE + 4.0)));
        let edge = match self.cfg.edge {
            Edge::Bottom => ABE_BOTTOM,
            Edge::Left => ABE_LEFT,
            Edge::Right => ABE_RIGHT,
        };
        let side = self.cfg.dock.then(|| (edge, self.dock_strip()));
        self.strips[0].set(top);
        self.strips[1].set(side);
        self.place_row();
    }

    fn dock_strip(&self) -> RECT {
        self.screen.along(self.cfg.edge, self.dock_room())
    }
    /// Makes room for a dock that has come to another edge, once Windows has moved the free part
    /// of the screen. Later, windows may go under it.
    fn clear_dock(&mut self, now: Instant) {
        let Some((old, at, tries)) = self.room_for.filter(|r| r.1 <= now) else { return };
        if self.full() || block::animated() || tries > 0 && block::work(self.screen.m) == old {
            self.room_for = Some((old, at + Duration::from_millis(120), tries.saturating_sub(1)));
            return;
        }
        self.room_for = None;
        let all: Vec<isize> = self.apps.list.iter().flat_map(|a| a.windows.clone()).collect();
        self.room_later = (old, all.into_iter().filter(|h| !self.give_room(*h, old)).collect());
    }
    fn give_room(&self, h: isize, old: RECT) -> bool {
        let strip = (self.cfg.dock && self.cfg.block).then(|| self.dock_strip());
        block::make_room(HWND(h as _), strip, self.cfg.edge, self.free(), self.screen.m, old)
    }

    /// Screen without the strips.
    fn free(&self) -> RECT {
        let mut r = self.screen.m;
        let px = |d: f32| (d * self.screen.s).ceil() as i32;
        if self.cfg.top && (self.cfg.bar || self.cfg.dock) {
            r.top += px(self.top() + bar::LINE + 4.0);
        }
        // Beside a dock on the left or right only maximized windows keep their distance.
        if self.cfg.dock && self.cfg.edge == Edge::Bottom {
            r.bottom -= px(self.dock_room());
        }
        r
    }

    /// Whether Windows itself moves the bar (0) or the dock (1) in and out just now.
    fn slides(&self, n: usize) -> bool {
        let s = [&self.bar, &self.dock][n];
        // What is still leaving in the usual way does so to the end.
        self.full() && self.cfg.fullscreen_hide && !self.reduced && (self.slide[n].active() || !self.up[n]) && s.ink.as_ref().is_some_and(|i| i.g.slides())
    }

    /// The mouse belongs to the game until our picture has really reached the screen.
    fn prove(&mut self, n: usize, now: Instant) {
        let Proof::Open { before, since } = self.proof[n] else { return };
        if !self.slide[n].here() {
            return;
        }
        let s = [&self.bar, &self.dock][n];
        let since = since.unwrap_or(now);
        self.proof[n] = Proof::Open { before, since: Some(since) };
        let seen = s.ink.as_ref().and_then(|i| i.g.shown()).is_some_and(|c| c.0 != before);
        let late = now - since > Duration::from_millis(250);
        if seen || late && !self.counts {
            self.proof[n] = Proof::Done;
            if [self.bar_on(), self.dock_on()][n] {
                let input = [self.bar_in, self.dock_in][n];
                let _ = unsafe { SetWindowPos(input, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
            }
        } else if late {
            self.proof[n] = Proof::Done;
            log("our picture does not reach the screen, Alt does nothing until this program leaves it");
            fullscreen::set_unseen(self.bar_in, self.watch[n].program());
        } else {
            // Something new to show, so that there is something to count.
            [&mut self.bar, &mut self.dock][n].dirty = true;
        }
    }

    /// Before the graphics are made anew: what was sliding goes and may be called again.
    fn end_slides(&mut self) {
        for (n, h) in [self.bar.hwnd, self.dock.hwnd].into_iter().enumerate() {
            if self.slide[n].active() {
                self.slide[n].end(None);
                self.up[n] = false;
                *[&mut self.bar_show, &mut self.dock_show][n] = Spring::at(0.0);
                let _ = unsafe { ShowWindow(h, SW_HIDE) };
            }
        }
    }

    /// Slides over a program in full screen, or ends them once it is gone.
    fn step_slides(&mut self, now: Instant) -> Result<()> {
        for n in 0..2 {
            if !self.slides(n) {
                if self.slide[n].active() {
                    let s = [&self.bar, &self.dock][n];
                    let here = self.slide[n].end(s.ink.as_ref().map(|i| &i.g));
                    let on = [self.bar_on(), self.dock_on()][n];
                    let show = if n == 0 { &mut self.bar_show } else { &mut self.dock_show };
                    *show = Spring::at((here && on) as u8 as f32);
                    show.aim(on as u8 as f32, 2.0);
                    [&mut self.bar, &mut self.dock][n].dirty = true;
                }
                continue;
            }
            let on = [self.bar_on(), self.dock_on()][n];
            let form = self.form();
            let s = [&self.bar, &self.dock][n];
            let (w, h) = (width(s.area) as f32, height(s.area) as f32);
            // Two rows stay inside, so that Windows keeps composing the window.
            let way = match (n, form, self.cfg.edge) {
                (0, Form::Line, _) => slide::Way { vertical: true, far: 2.0 - h },
                (_, _, Edge::Bottom) => slide::Way { vertical: true, far: h - 2.0 },
                (_, _, Edge::Left) => slide::Way { vertical: false, far: 2.0 - w },
                (_, _, Edge::Right) => slide::Way { vertical: false, far: w - 2.0 },
            };
            let (g, hwnd) = (&s.ink.as_ref().unwrap().g, s.hwnd);
            let ready = self.watch[n].ready() && [self.cfg.bar, self.cfg.dock][n];
            match self.slide[n].step(g, way, on, ready, now) {
                slide::Act::Show => {
                    *[&mut self.bar_show, &mut self.dock_show][n] = Spring::at(1.0);
                    self.up[n] = true;
                    [&mut self.bar, &mut self.dock][n].plain();
                    self.draw(n, false)?;
                    unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW)? };
                    if self.inside() && self.up[0] {
                        // The bar lies on the glass of the dock.
                        unsafe { SetWindowPos(self.bar.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE)? };
                    }
                }
                slide::Act::Hide => {
                    self.up[n] = false;
                    *[&mut self.bar_show, &mut self.dock_show][n] = Spring::at(0.0);
                    let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
                }
                slide::Act::Keep => {}
            }
            self.prove(n, now);
        }
        Ok(())
    }

    fn show_windows(&mut self) {
        let on = [self.bar_on(), self.dock_on()];
        for (n, (h, input)) in [(self.bar.hwnd, self.bar_in), (self.dock.hwnd, self.dock_in)].into_iter().enumerate().rev() {
            unsafe {
                if on[n] && self.slides(n) {
                    // Takes the mouse only once it is seen, see `prove`.
                    let s = [&self.bar, &self.dock][n];
                    self.proof[n] = Proof::Open { before: s.ink.as_ref().and_then(|i| i.g.shown()).map_or(0, |c| c.0), since: None };
                } else if on[n] {
                    // One still under way is brought back by `step_slides`.
                    if let Some(i) = [&self.bar, &self.dock][n].ink.as_ref().filter(|_| !self.slide[n].active()) {
                        slide::home(&i.g);
                    }
                    for h in [h, input] {
                        // A game may have put itself above everything else in the meantime.
                        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                    }
                    self.up[n] = true;
                } else {
                    // The picture follows once it has slid away, see `tick`.
                    let _ = ShowWindow(input, SW_HIDE);
                }
            }
        }
        if !on[0] {
            self.panel.close();
        }
        if !on[1] {
            self.fan.close();
            self.tip.close();
        }
        for (n, show) in [&mut self.bar_show, &mut self.dock_show].into_iter().enumerate() {
            if !self.slide[n].active() {
                show.aim(on[n] as u8 as f32, 2.0);
            }
        }
    }

    /// Glass reads the desktop, so its own windows must be left out of the picture.
    fn apply_style(&mut self) {
        (self.exposed, self.style_at) = (None, None);
        capture::stop();
        let mode = capture::affinity(self.cfg.glass);
        let ok = self.affinity(mode) || !capture::hides();
        self.edges.exclude(self.cfg.glass);
        if !self.cfg.glass {
            for s in [&mut self.bar, &mut self.dock, &mut self.tip.surface, &mut self.panel.surface, &mut self.side.surface, &mut self.desk.menu.surface, &mut self.desk.side.surface] {
                s.light.to = 0.0;
            }
        } else if !ok {
            log("windows cannot be excluded from capture, glass runs without refraction");
        } else if self.full() {
            // Reading a moving game back from the graphics card would hold up both of us. Without
            // a picture the glass is plain, and Windows itself shows the game through it.
            if !self.hidden() {
                self.plain_glass();
            }
        } else if !self.hidden() && (self.cfg.bar || self.cfg.dock) {
            if capture::hides() {
                // The next pictures of the desktop are already without us.
                for _ in 0..2 {
                    let _ = unsafe { DwmFlush() };
                }
            }
            let all = [&self.bar, &self.dock, &self.tip.surface, &self.panel.surface, &self.side.surface];
            // Unused ones have no size; a harmless corner stands in, their bit is never set.
            let spare = RECT { left: self.screen.m.left, top: self.screen.m.top, right: self.screen.m.left + 1, bottom: self.screen.m.top + 1 };
            let desk = (self.desk.captured().unwrap_or(spare), self.desk.menu.surface.slot.clone());
            let areas = all.iter().map(|s| (if s.ink.is_some() { s.area } else { spare }, s.slot.clone())).chain([desk]).collect();
            self.capture_mask();
            capture::start(self.bar_in, WM_BACKGROUND, areas);
        }
        self.dirty_all();
    }
    fn plain_glass(&mut self) {
        for s in [&mut self.bar, &mut self.dock, &mut self.tip.surface, &mut self.panel.surface, &mut self.side.surface, &mut self.desk.menu.surface, &mut self.desk.side.surface] {
            s.plain();
        }
    }
    fn affinity(&self, mode: WINDOW_DISPLAY_AFFINITY) -> bool {
        [self.bar.hwnd, self.dock.hwnd, self.tip.surface.hwnd, self.panel.surface.hwnd, self.side.surface.hwnd, self.desk.menu.surface.hwnd, self.desk.side.surface.hwnd, self.fan.surface.hwnd].into_iter().all(|h| unsafe { SetWindowDisplayAffinity(h, mode) }.is_ok())
    }
    fn capture_mask(&self) {
        let on = [self.bar_on(), self.dock_on(), self.dock_on() && self.tip.visible(), self.bar_on() && self.panel.visible(), self.bar_on() && self.side.visible(), self.desk.looks()];
        capture::set_active(on.iter().enumerate().map(|(i, b)| (*b as u32) << i).sum());
    }
    /// A screenshot is being taken: be visible in it.
    fn expose(&mut self) {
        // Usually it always is.
        if capture::hides() && self.cfg.glass && !self.hidden() {
            capture::stop();
            self.affinity(WDA_NONE);
            self.style_at = None;
            self.exposed = Some(Instant::now() + Duration::from_secs_f32(snap::SECONDS));
        }
    }
    fn dirty_all(&mut self) {
        for s in [&mut self.bar, &mut self.dock, &mut self.tip.surface, &mut self.panel.surface, &mut self.side.surface, &mut self.desk.menu.surface, &mut self.desk.side.surface] {
            s.dirty = true;
        }
    }

    fn reload(&mut self) -> Result<()> {
        let new = Config::load();
        let old = std::mem::replace(&mut self.cfg, new.clone());
        if new == old {
            return Ok(());
        }
        set_language(&new.lang);
        self.d.sk = slovak();
        self.d.vpn.sk = slovak();
        self.d.day.sk = slovak();
        if let Some(c) = status::accent().filter(|_| new.accent != old.accent) {
            draw::set_accent(c);
            self.dirty_all();
        }
        let open = new.tray_open && !new.tray_menu;
        if self.d.open != open && !self.d.tray.is_empty() {
            // Filled by the layout that follows.
            let none = || Layout { size: (0.0, 0.0), items: vec![] };
            self.fold = Some((none(), none()));
        }
        self.d.open = open;
        if (new.tray_menu, new.win_panel) != (old.tray_menu, old.win_panel) {
            self.panel.close();
        }
        (self.d.tray_menu, self.d.win_panel) = (new.tray_menu, new.win_panel);
        self.follow_media();
        self.size = new.size;
        if new.tray_glass != old.tray_glass {
            self.d.tray = tray::icons(new.tray_glass);
        }
        if (new.weather, new.weather_place) != (old.weather, old.weather_place) {
            self.order_weather();
        }
        let moved = (new.edge, new.place, new.dock, new.bar, new.attached, new.full) != (old.edge, old.place, old.dock, old.bar, old.attached, old.full);
        if moved {
            self.fan.close();
            self.tip.close();
            self.panel.close();
            // What comes to another place grows again there, the other one stays as it is.
            let beside = (new.place == Place::Dock) != (old.place == Place::Dock);
            if beside || (new.edge, new.full) != (old.edge, old.full) && new.place == Place::Dock {
                self.bar_show = Spring::at(0.0);
            }
            if beside || (new.edge, new.full) != (old.edge, old.full) {
                self.dock_show = Spring::at(0.0);
            }
        }
        if (new.hide_taskbar, new.dock, new.block) != (old.hide_taskbar, old.dock, old.block) {
            self.taskbar_mode();
        }
        self.sync_cells(false);
        if (new.edge, new.dock, new.full, new.top) != (old.edge, old.dock, old.full, old.top) {
            // From the first of several quick changes on.
            let was = self.room_for.map_or_else(|| block::work(self.screen.m), |r| r.0);
            self.room_for = Some((was, Instant::now() + Duration::from_millis(120), 8));
        }
        self.arrange_all()?;
        if moved || new.glass != old.glass || new.fullscreen_hide != old.fullscreen_hide || new.desk_glass != old.desk_glass {
            self.apply_style();
        }
        self.dirty_all();
        Ok(())
    }

    /// Asks Windows what plays, for the control centre that shows it.
    fn follow_media(&mut self) {
        if self.cfg.win_panel && self.media_tx.is_none() {
            self.media_tx = Some(media::start(self.bar_in, WM_MEDIA, self.media_slot.clone()));
        }
        self.take_media();
    }
    fn take_media(&mut self) {
        let new = self.media_slot.lock().unwrap().clone().filter(|_| self.cfg.win_panel);
        let was = self.d.player.is_some();
        self.d.player = new.map(|m| {
            let old = self.d.player.take().unwrap_or_default();
            // The dock knows most of them by a proper name.
            let exe = |p: &str| p.rsplit('\\').next().unwrap_or("").to_lowercase();
            let known = self.apps.list.iter().find(|a| a.id.aumid.as_deref() == Some(&m.app) || exe(&a.id.exe) == m.app.to_lowercase() && !m.app.is_empty());
            let (app, icon) = known.map_or_else(|| (player_name(&m.app), format!("shell:AppsFolder\\{}", m.app)), |a| (a.name.clone(), a.open.clone()));
            if !m.app.is_empty() && !self.asked.contains(&icon) {
                self.asked.push(icon.clone());
                let _ = self.icon_tx.send(icon.clone());
            }
            let art = if self.media_of.1 == m.art_id && old.art.is_some() == m.art.is_some() { old.art } else { m.art.as_ref().and_then(|a| gfx::decode_pixels(a, Some(256)).ok()).map(std::sync::Arc::new) };
            let same = self.media_of == (icon.clone(), m.art_id);
            let picture = if same && old.icon.is_some() { old.icon } else { self.icons.get(&icon).cloned().map(std::sync::Arc::new) };
            self.media_of = (icon, m.art_id);
            bar::Player { app, icon: picture, art, title: m.title, artist: m.artist, playing: m.playing, rev: old.rev + 1 }
        });
        self.panel.surface.dirty = true;
        if was != self.d.player.is_some() && self.panel.content == Content::Control {
            self.refit();
        }
    }

    /// Puts the badges on the icons.
    fn mark(&mut self) {
        let front = self.front();
        let on = self.cfg.dock && self.cfg.badges && !self.d.modes.badges_off;
        let all = if self.cfg.badges && !self.d.modes.badges_off { self.badges.look(&self.apps.list, front) } else { Default::default() };
        let note = badge::note(&self.apps.list, on.then_some(&all));
        if self.unread.as_ref() != Some(&note) {
            self.unread = Some(note.clone());
            aside::run(move || {
                let (p, tmp) = (data_dir().join("unread.txt"), data_dir().join("unread.tmp"));
                let _ = std::fs::write(&tmp, note).and_then(|_| std::fs::rename(&tmp, &p));
            });
        }
        for c in &mut self.cells {
            let new = if let Kind::App(i) = c.kind { all.get(&i).cloned() } else { None };
            if new.is_some() as u8 as f32 != c.pop.to || new.is_some() && new != c.badge {
                c.mark(new);
                self.dock.dirty = true;
            }
        }
        // A game needs nobody asking Windows all the time.
        let count = self.cfg.dock && self.cfg.badges && !self.full();
        if count != self.counting {
            self.counting = count;
            let _ = self.notes_tx.send(agenda::Tell::Count(count));
        }
    }

    /// The Windows taskbar may go only while there is a dock to replace it.
    fn taskbar_mode(&mut self) {
        taskbar::AWAY.store(self.cfg.dock && self.cfg.hide_taskbar, Ordering::Relaxed);
        if self.cfg.dock && self.cfg.hide_taskbar {
            aside::run(taskbar::hide);
        } else {
            aside::run(taskbar::restore);
        }
        tray::TASKS.store(self.cfg.dock && self.cfg.hide_taskbar, Ordering::Relaxed);
        if self.cfg.block && snapbar::exists() { snapbar::hide() } else { snapbar::restore(false) }
        self.real_taskbar = taskbar::real().map_or(0, |h| h.0 as isize);
    }

    fn order_weather(&mut self) {
        self.d.weather = self.cfg.weather.then(|| self.weather_slot.lock().unwrap().clone());
        let _ = self.weather_tx.send(self.cfg.weather.then_some(self.cfg.weather_place));
    }

    /// Follows the island only while the bar shares the top of the screen with it.
    fn follow_island(&mut self) {
        let want = (self.cfg.bar && self.cfg.place != Place::Dock).then(|| unsafe { FindWindowW(w!("UltraIslandInput"), None) }.ok()).flatten().map(|h| h.0 as isize);
        if self.island.map(|i| i.0) != want {
            unsafe {
                if let Some((_, k)) = self.island.take() {
                    let _ = UnhookWinEvent(k);
                }
                if let Some(h) = want {
                    let mut pid = 0;
                    let tid = GetWindowThreadProcessId(HWND(h as _), Some(&mut pid));
                    let k = SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(winevent), pid, tid, WINEVENT_OUTOFCONTEXT);
                    self.island = Some((h, k));
                }
            }
            self.relayout();
        }
    }

    fn fit(&mut self) {
        let icons = self.cells.iter().filter(|c| c.grow.to > 0.0 && c.kind != Kind::Divider).count();
        let dividers = self.cells.iter().filter(|c| c.kind == Kind::Divider).count();
        let bar = if self.cfg.bar && self.cfg.place == Place::Dock { self.bar_len.to + dock::GAP } else { 0.0 };
        // A vertical dock keeps clear of the bar at the top.
        let corner = if self.vertical() && self.cfg.place != Place::Dock { 2.0 * (TOP + bar::LINE + 8.0) } else { 0.0 };
        let want = if let Hold::Divider { .. } = self.hold { self.size } else { self.cfg.size };
        self.size = dock::fit(want, icons, dividers, self.edge_len() - bar - corner - 24.0 - if self.cfg.zoom { dock::swell(want) } else { 0.0 });
    }

    /// Left and right end of the island and its bubbles on the screen. What is still moving there
    /// moves to this place, which the island knows first.
    fn island_ends(&self) -> Option<(f32, f32)> {
        let mut r = RECT::default();
        unsafe { GetWindowRect(HWND(self.island?.0 as _), &mut r) }.ok()?;
        let at = |x: i32| (x - self.screen.m.left) as f32 / self.screen.s;
        (r.right > r.left).then(|| (at(r.left), at(r.right)))
    }
    /// Where the menu of the program in front ends, which begins in the upper left corner.
    fn app_menu_end(&self) -> f32 {
        let at = unsafe { FindWindowW(w!("UltraAppMenu"), None).map_or(0, |h| GetPropW(h, w!("UltraAccessories.AppMenu")).0 as isize) };
        if at > 0 { (at as i32 - self.screen.m.left) as f32 / self.screen.s } else { 0.0 }
    }
    /// Left edge of the bar's window at the top of the screen.
    fn bar_left(&self) -> f32 {
        if self.wide.0 { 0.0 } else { self.screen.w() / 2.0 + HALF }
    }

    /// Resting places of the dock and the bar.
    fn relayout(&mut self) {
        let size = self.size;
        self.relayout_once();
        // Beside the dock, the bar's shape depends on the icon size and the other way round.
        if size != self.size && self.cfg.place == Place::Dock {
            self.relayout_once();
        }
    }

    fn relayout_once(&mut self) {
        let form = self.form();
        let half = self.screen.w() / 2.0;
        // Without an island its usual place stays free.
        self.beside = self.island_ends();
        let island = self.beside.unwrap_or(if self.cfg.place == Place::Corner { (half - 142.0, half + 142.0) } else { (half - 46.0, half + 46.0) });
        self.menu_end = self.app_menu_end();
        let beyond = island.0 - GAP - if self.menu_end > 0.0 { self.menu_end + GAP } else { 8.0 };
        let from = self.bar_left();
        let max = match form {
            Form::Line => 2.0 * half - 8.0 - (island.1 + GAP).max(half + HALF),
            Form::Row(_) => half * 0.9,
            Form::Column(_) => self.screen.h() * 0.5,
        };
        if let Some(ink) = &self.bar.ink {
            let measure = |s: &str, z: f32, b| ink.g.text_width(s, z, b);
            let mut over = None;
            if form == Form::Line {
                // An open island with something beside it, and all icons out.
                let was = std::mem::replace(&mut self.d.open, true);
                self.wide.1 = !self.d.tray.is_empty() && !self.d.tray_menu && bar::layout(&self.d, form, f32::MAX, measure).size.0 > half - 300.0;
                self.d.open = was;
                (self.layout, over) = if self.wide.0 { bar::split(&self.d, max, beyond, measure) } else { (bar::layout(&self.d, form, max, measure), None) };
            } else {
                self.wide.1 = false;
                self.layout = bar::layout(&self.d, form, max, measure);
            }
            let end = island.0 - GAP - from;
            match (over, &mut self.tail) {
                (Some(l), Some(t)) if t.show.x > 0.0 => {
                    t.end.to = end;
                    t.len.to = l.size.0;
                    t.show.to = 1.0;
                    t.layout = l;
                }
                (Some(l), _) => self.tail = Some(Tail { end: Spring::at(end), len: Spring::at(l.size.0), show: Spring { to: 1.0, ..Spring::at(0.0) }, layout: l }),
                (None, Some(t)) => {
                    t.end.to = end;
                    t.show.to = 0.0;
                }
                _ => {}
            }
            if self.fold.is_some() {
                let was = std::mem::replace(&mut self.d.open, false);
                let closed = bar::layout(&self.d, form, max, measure);
                self.d.open = true;
                let open = if self.wide.0 && form == Form::Line { bar::split(&self.d, max, beyond, measure).0 } else { bar::layout(&self.d, form, max, measure) };
                self.fold = Some((closed, open));
                self.d.open = was;
            }
        }
        let long = if let Form::Column(_) = form { self.layout.size.1 } else { self.layout.size.0 };
        let first = self.bar_len.x == 0.0 || self.bar_show.x == 0.0;
        self.bar_len.to = long;
        self.fit();
        let len = dock::arrange(&mut self.cells, self.size, self.dock_len.x == 0.0);
        let mid = self.edge_len() / 2.0;
        let beside = self.cfg.bar && self.cfg.place == Place::Dock;
        self.dock_len.to = len;
        self.dock_mid.to = match (beside, self.cfg.full) {
            // In the middle of the screen as long as the bar at the end leaves room for that.
            (true, true) => mid.min(2.0 * mid - long - 2.0 * EDGE - len / 2.0),
            (true, false) => mid - (long + dock::GAP) / 2.0,
            _ => mid,
        };
        let snap_dock = self.dock_show.x == 0.0;
        if snap_dock {
            self.dock_len = Spring::at(self.dock_len.to);
            self.dock_mid = Spring::at(self.dock_mid.to);
        }
        // Along the edge at the dock, else from the left side of the bar's window.
        self.bar_x.to = match self.cfg.place {
            Place::Dock if self.cfg.full => 2.0 * mid - long - EDGE,
            Place::Dock => self.dock_mid.to + len / 2.0 + dock::GAP,
            Place::Corner => 2.0 * half - from - 8.0 - long,
            Place::Island => {
                (island.1 + GAP - from).min(2.0 * half - from - 8.0 - long).max(half + HALF + 4.0 - from)
            }
        };
        if first {
            self.bar_len = Spring::at(self.bar_len.to);
            self.bar_x = Spring::at(self.bar_x.to);
        }
        self.bar.dirty = true;
        self.dock.dirty = true;
    }

    /// Rectangle of the bar's bubble in its window.
    fn bar_rect(&self, x: f32, len: f32) -> [f32; 4] {
        match self.form() {
            Form::Line => [x, self.top(), len, bar::LINE],
            _ => {
                let st = self.stand();
                let thick = if let Form::Column(t) = self.form() { t } else { st.thick() };
                let r = st.rect(x, x + len, self.gap(), self.gap() + thick);
                // `rect` counts from the middle of the dock, `x` from the start of the edge.
                if self.vertical() { [r[0], r[1] - st.mid, r[2], r[3]] } else { [r[0] - st.mid, r[1], r[2], r[3]] }
            }
        }
    }

    // --- programs

    fn watch_windows(&mut self) {
        let groups = [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND), (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND), (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE), (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED)];
        self.hooks = groups.iter().map(|(a, b)| unsafe { SetWinEventHook(*a, *b, None, Some(winevent), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) }).collect();
    }

    /// Brings the places of the dock in line with the programs, keeping those that exist.
    fn sync_cells(&mut self, first: bool) {
        let front = self.front();
        let held = if let Hold::Cell { i, .. } = self.hold { self.cells.get(i).map(|c| c.key.clone()) } else { None };
        let mut old: Vec<Cell> = std::mem::take(&mut self.cells);
        let mut want = vec![(Kind::Start, "start".to_string(), String::new())];
        want.extend(self.apps.list.iter().enumerate().map(|(i, a)| (Kind::App(i), format!("{}|{}", a.id.aumid.as_deref().unwrap_or(""), a.id.exe).to_lowercase(), a.open.clone())));
        if self.cfg.downloads || self.cfg.bin {
            want.push((Kind::Divider, "divider".into(), String::new()));
        }
        if self.cfg.downloads {
            let icon = self.stack.files.first().map_or("shell:Downloads".into(), |f| fan::key(&f.path));
            want.push((Kind::Downloads, "downloads".into(), icon));
        }
        if self.cfg.bin {
            want.push((Kind::Bin, "bin".into(), if self.stack.full { "bin:full" } else { "bin:empty" }.into()));
        }
        let keys: Vec<String> = want.iter().map(|w| w.1.clone()).collect();
        let mut out: Vec<Cell> = vec![];
        for (kind, key, icon) in want {
            // What disappears shrinks at its old place before the next one that stays.
            while old.first().is_some_and(|c| !keys.contains(&c.key)) {
                out.push(old.remove(0));
            }
            let mut c = match old.iter().position(|c| c.key == key) {
                Some(i) => old.remove(i),
                None => Cell::new(kind.clone(), key, icon.clone()),
            };
            c.kind = kind;
            c.show(icon);
            c.grow.to = 1.0;
            if first {
                c.grow = Spring::at(1.0);
            }
            if let Kind::App(i) = c.kind {
                let a = &self.apps.list[i];
                if c.running == 0 && !a.windows.is_empty() {
                    self.started.remove(&c.key);
                }
                c.running = a.windows.len();
                c.active = a.windows.contains(&front);
            }
            if !c.icon.is_empty() && !self.asked.contains(&c.icon) {
                self.asked.push(c.icon.clone());
                let _ = self.icon_tx.send(c.icon.clone());
            }
            if c.icon == "bin:empty" && !self.asked.iter().any(|a| a == "bin:full") {
                // Ready for the moment something goes in.
                self.asked.push("bin:full".into());
                let _ = self.icon_tx.send("bin:full".into());
            }
            out.push(c);
        }
        for mut c in old {
            c.grow.to = 0.0;
            out.push(c);
        }
        for c in out.iter_mut().filter(|c| !keys.contains(&c.key)) {
            c.grow.to = 0.0;
            c.running = 0;
        }
        self.cells = out;
        if let Hold::Cell { i, .. } = &mut self.hold {
            // The held icon may have moved, or its program may have ended.
            match self.cells.iter().position(|c| Some(&c.key) == held.as_ref() && c.grow.to > 0.0) {
                Some(n) => *i = n,
                None => self.hold = Hold::None,
            }
        }
        self.ask_files();
        self.dock.dirty = true;
    }

    /// The window in front, as it appears in the list of programs.
    fn front(&self) -> isize {
        unsafe {
            let h = GetForegroundWindow();
            let r = GetAncestor(h, GA_ROOTOWNER);
            if self.apps.list.iter().any(|a| a.windows.contains(&(h.0 as isize))) { h.0 as isize } else { r.0 as isize }
        }
    }

    /// Start keeps the keyboard while it is open, also after the Windows key has ended a full
    /// screen, and Windows then lets no program come to the front that asks for it. Only a real
    /// click on a window does. So for that one click the dock is an ordinary window: Start closes,
    /// and what the click opens comes to the front.
    fn take_front(&mut self) {
        let icon = self.over_dock && self.cfg.dock && !self.away.active() && self.cell_at(&self.lens()).is_some_and(|i| !matches!(self.cells[i].kind, Kind::Start | Kind::Divider));
        let take = icon && unsafe {
            let h = GetForegroundWindow();
            h.is_invalid() || IsIconic(h).as_bool() || {
                if self.fronted.0 != h.0 as isize {
                    self.fronted = (h.0 as isize, class(h) == "Windows.UI.Core.CoreWindow" || fullscreen::start(h));
                }
                self.fronted.1
            }
        };
        let to = if take { self.dock_in.0 as isize } else { 0 };
        if TAKES.replace(to) != to {
            unsafe {
                let ex = GetWindowLongPtrW(self.dock_in, GWL_EXSTYLE);
                let quiet = WS_EX_NOACTIVATE.0 as isize;
                SetWindowLongPtrW(self.dock_in, GWL_EXSTYLE, if take { ex & !quiet } else { ex | quiet });
            }
        }
    }

    fn refresh_apps(&mut self) {
        self.apps.refresh();
        self.sync_cells(false);
        self.mark();
        self.relayout();
        let apps = &self.apps.list;
        self.tip.forget(|h| apps.iter().any(|a| a.windows.contains(&h)));
    }

    fn launch(&mut self, i: usize) {
        log(&format!("started from the dock: {}", self.apps.list[i].name));
        let a = &self.apps.list[i];
        // Beside our file manager the Explorer has a place of its own only for its own windows.
        if a.is_explorer() { apps::run(&a.open) } else { apps::open(&a.open) }
        if let Some(c) = self.cells.iter().find(|c| c.kind == Kind::App(i)) {
            self.started.insert(c.key.clone(), Instant::now());
        }
    }

    /// The pictures for the fan, also when the downloads come into the dock only now.
    fn ask_files(&mut self) {
        for k in self.stack.files.iter().map(|f| fan::key(&f.path)).filter(|_| self.cfg.downloads) {
            if !self.asked.contains(&k) {
                self.asked.push(k.clone());
                let _ = self.icon_tx.send(k);
            }
        }
    }
    /// The bin or the downloads have changed.
    fn restack(&mut self) {
        let new = self.stack_slot.lock().unwrap().clone();
        let old = std::mem::replace(&mut self.stack, new);
        let keys: Vec<String> = self.stack.files.iter().map(|f| fan::key(&f.path)).collect();
        let first = old.folder.as_os_str().is_empty();
        self.sync_cells(false);
        if let (Some(c), false) = (self.cells.iter_mut().find(|c| c.kind == Kind::Downloads), first || self.reduced) {
            // A file has arrived: it hops once.
            if self.stack.files.first().is_some_and(|f| !old.files.contains(f)) {
                c.hop.v = 13.0;
            }
        }
        let used = |k: &str| !k.starts_with("file:") || keys.iter().any(|x| x == k) || self.cells.iter().any(|c| c.was == k);
        self.asked.retain(|k| used(k));
        self.icons.retain(|k, _| used(k));
        self.dock.keep(used);
        self.relayout();
    }
    /// Middle of an enlarged icon on the screen, and from there to the edge of the dock.
    fn fan_foot(&self, i: usize) -> ((i32, i32), f32) {
        let k = if self.cfg.zoom { 1.0 + dock::GROW } else { 1.0 };
        let mid = self.gap() + self.pad() + self.size * k / 2.0;
        let x = self.dock.area.left as f32 + (self.dock_mid.x + self.cells[i].at.to) * self.screen.s;
        ((x.round() as i32, self.screen.m.bottom - (mid * self.screen.s).round() as i32), self.size * k / 2.0 + dock::PAD)
    }
    /// Spreads the downloads out, or puts them back.
    fn spread(&mut self, i: usize) {
        if self.fan.is_open() {
            return self.fan.close();
        }
        if self.stack.files.is_empty() {
            return apps::folder(&self.stack.folder);
        }
        if self.vertical() {
            // Beside the dock there is no room for a curve.
            let all = &self.stack.files;
            let sk = self.d.sk;
            let mut items: Vec<Item> = all.iter().enumerate().map(|(n, f)| Item { icon: self.icons.get(&fan::key(&f.path)).map(|p| std::sync::Arc::new(p.clone())), ..Item::new(10 + n as u32, &f.name, false) }).collect();
            items.push(Item::default());
            items.push(Item::new(1, &fan::more(self.stack.count - all.len(), sk), false));
            let paths = all.iter().map(|f| f.path.clone()).collect();
            let at = self.tip_at(i);
            self.tip_of = Some(self.cells[i].key.clone());
            return self.popup(Win::Tip, at, items, Menu::Downloads(paths));
        }
        let (at, reach) = self.fan_foot(i);
        pressed();
        if let Err(e) = self.fan.open(&self.stack, at, reach, self.screen.m, self.screen.s, self.d.sk) {
            log(&format!("downloads: {e}"));
        }
    }

    fn click(&mut self, i: usize) {
        self.tip.close();
        self.clicked = Some(self.cells[i].key.clone());
        self.over = None;
        if self.cells[i].kind != Kind::Downloads {
            self.fan.close();
        }
        match self.cells[i].kind {
            Kind::Start => search_or(&[VK_LWIN]),
            Kind::Bin => apps::open("shell:RecycleBinFolder"),
            Kind::Downloads => self.spread(i),
            Kind::Divider => {}
            Kind::App(n) => {
                let w = self.apps.list[n].windows.clone();
                // What was in front before Start is there to be seen again, not to go.
                let front = if self.took { 0 } else { self.front() };
                match w.iter().position(|h| *h == front) {
                    _ if w.is_empty() => self.launch(n),
                    Some(_) if w.len() == 1 && !unsafe { IsIconic(HWND(w[0] as _)) }.as_bool() => apps::minimize(w[0]),
                    // Several windows take turns.
                    Some(k) => apps::activate(w[(k + 1) % w.len()]),
                    None => {
                        let last = self.recent.iter().find(|h| w.contains(h)).copied().unwrap_or(w[0]);
                        apps::activate(last);
                        // The program comes as a whole, its other windows behind the last one used.
                        self.raise(last, &w);
                    }
                }
            }
        }
    }

    fn raise(&self, first: isize, all: &[isize]) {
        let rank = |h: &isize| self.recent.iter().position(|r| r == h).unwrap_or(usize::MAX);
        let mut rest: Vec<isize> = all.iter().copied().filter(|h| *h != first && !unsafe { IsIconic(HWND(*h as _)) }.as_bool()).collect();
        rest.sort_by_key(rank);
        let _ = unsafe { SetWindowPos(HWND(first as _), Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
        let mut above = HWND(first as _);
        for h in rest {
            let h = HWND(h as _);
            if unsafe { SetWindowPos(h, Some(above), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) }.is_ok() {
                above = h;
            }
        }
    }

    /// Where the icon of every window is on screen, for others who ask, see `icon_message`.
    fn note_icons(&self) {
        let (l, st, a) = (self.lens(), self.stand(), self.dock.area);
        let mut v = vec![];
        if self.cfg.dock && self.dock_on() {
            for (c, (at, k)) in self.cells.iter().zip(&l.cells) {
                if let Kind::App(n) = c.kind {
                    let r = st.rect(*at, *at, st.gap + st.pad, st.gap + st.pad + self.size * k);
                    let p = (a.left + ((r[0] + r[2] / 2.0) * self.screen.s) as i32, a.top + ((r[1] + r[3] / 2.0) * self.screen.s) as i32);
                    v.extend(self.apps.list.get(n).into_iter().flat_map(|p| &p.windows).map(|h| (*h, p.0, p.1)));
                }
            }
        }
        ICONS.set(v);
    }

    // --- pointer

    /// Pointer along the dock, measured from its middle, and distance from the screen edge.
    fn along(&self) -> (f32, f32) {
        let (x, y) = self.pointer;
        match self.cfg.edge {
            Edge::Bottom => (x - self.dock_mid.x, self.dock_depth() - y),
            Edge::Left => (y - self.dock_mid.x, x),
            Edge::Right => (y - self.dock_mid.x, self.dock_depth() - x),
        }
    }
    fn lens(&self) -> Lens {
        dock::lens(&self.cells, self.size, self.dock_len.x)
    }
    /// Enlarges the icon the pointer rests on, not every one it passes, and none while something
    /// is dragged. Returns how long until the next one is due.
    fn aim_zoom(&mut self) -> Option<Duration> {
        /// From rest the pointer has to mean it; from icon to icon the dock follows at once.
        const REST: Duration = Duration::from_millis(85);
        const NEXT: Duration = Duration::from_millis(28);
        let drags = matches!(self.hold, Hold::Divider { .. } | Hold::Cell { moved: true, .. });
        // Drawing waits until the slide is over.
        let sliding = self.sliding();
        let on = self.cfg.zoom && !drags && !sliding && (self.over_dock || matches!(self.hold, Hold::Cell { .. }));
        // On its preview or menu the pointer is still with the icon.
        let from = self.tip_of.as_ref().filter(|_| self.tip.open() && !matches!(self.tip.content, Content::Label(_)));
        let owner = from.and_then(|k| self.cells.iter().position(|c| c.key == *k && c.grow.to > 0.0));
        let to = match owner {
            Some(i) if self.cfg.zoom && !drags && !sliding && (!self.over_dock || self.tip.is_menu()) => Some(i),
            _ if on => self.over_index(),
            _ => None,
        };
        let warm = self.cells.iter().any(|c| c.mag.to > 0.0);
        if let (Some(i), Some((_, since))) = (to, &self.over) {
            let left = if warm { NEXT } else { REST }.saturating_sub(since.elapsed());
            if owner != Some(i) && self.cells[i].mag.to == 0.0 && !left.is_zero() {
                return Some(left);
            }
        }
        for (i, c) in self.cells.iter_mut().enumerate() {
            // Gives way a little before it grows.
            c.mag.aim((to == Some(i)) as u8 as f32, if to == Some(i) { 3.5 } else { 0.0 });
        }
        None
    }
    fn cell_at(&self, l: &Lens) -> Option<usize> {
        let (p, far) = self.along();
        self.cells.iter().enumerate().position(|(i, c)| {
            let (at, k) = l.cells[i];
            let half = if c.kind == Kind::Divider { 7.0 } else { self.size * k / 2.0 + 4.0 };
            c.grow.to > 0.0 && (p - at).abs() <= half && far <= self.gap() + self.pad() + self.size * k + 6.0
        })
    }

    /// The gallery of widgets has taken the place of the dock, or has given it back.
    fn lent(&mut self) {
        if self.lend.out() {
            (self.over, self.over_dock, self.hold) = (None, false, Hold::None);
            self.tip.close();
            self.fan.close();
        }
        self.show_windows();
        self.dirty_all();
    }
    /// The glass as it is when nothing is enlarged, for the gallery.
    fn resting(&self) -> Option<lend::Rest> {
        // Nobody can begin at a dock that is just coming or going.
        if !self.dock_on() || self.full() || !self.up[1] || self.slide[1].active() || self.dock_show.x < 0.95 {
            return None;
        }
        let (a, s) = (self.dock.area, self.screen.s);
        let r = self.stand().glass(&Lens { cells: vec![], from: -self.dock_len.to / 2.0, to: self.dock_len.to / 2.0 });
        let px = |o: i32, v: f32| o + (v * s).round() as i32;
        let g = RECT { left: px(a.left, r[0]).max(a.left), top: px(a.top, r[1]).max(a.top), right: px(a.left, r[0] + r[2]).min(a.right), bottom: px(a.top, r[1] + r[3]).min(a.bottom) };
        Some(lend::Rest { glass: g, round: (self.round() * s).round() as u32, edge: self.cfg.edge, light: self.dock.light.to > 0.5, hwnd: self.dock.hwnd.0 as isize })
    }
    /// Corners of the dock's glass.
    fn round(&self) -> f32 {
        if self.cfg.full { 0.0 } else { (self.size * 0.24 + dock::PAD).max(20.0) }
    }

    /// The strip of the dock beside it, below all windows and just above the desktop.
    fn place_row(&self) {
        unsafe {
            if self.cfg.dock && self.cfg.desktop && !self.cfg.full && !self.full() {
                let r = self.screen.along(self.cfg.edge, self.dock_reach());
                let _ = SetWindowPos(self.row, Some(HWND_BOTTOM), r.left, r.top, width(r), height(r), SWP_NOACTIVATE | SWP_SHOWWINDOW);
            } else {
                let _ = ShowWindow(self.row, SW_HIDE);
            }
        }
    }
    /// A click on the dock while the windows are away: on a program it goes to that program,
    /// anywhere else it does nothing more.
    fn come_back(&mut self) {
        let app = self.cell_at(&self.lens()).and_then(|i| if let Kind::App(n) = self.cells[i].kind { Some(n) } else { None });
        let top = app.and_then(|n| {
            let w = &self.apps.list[n].windows;
            self.recent.iter().find(|h| w.contains(h)).or(w.first()).copied()
        });
        self.away.bring_back(top);
        if let (Some(n), None) = (app, top) {
            self.launch(n);
        }
    }
    /// Sends the windows of a monitor away, or brings back those that are.
    fn show_desktop(&mut self, m: RECT) {
        if self.away.active() { self.away.bring_back(None) } else { self.away.send(m, !self.reduced) }
    }
    fn desktop_clicked(&mut self, l: LPARAM) {
        // The click that closed a menu or the search was meant for that.
        if self.shut.is_some_and(|t| t.elapsed() < Duration::from_millis(700)) {
            return;
        }
        let p = POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 };
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if unsafe { GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi) }.as_bool() {
            self.show_desktop(mi.rcMonitor);
        }
    }
    /// Resting on a preview shows its window large.
    fn reveal_care(&mut self, now: Instant) -> Option<Duration> {
        let over = match (&self.tip.content, self.tip.hot(&self.d)) {
            (Content::Preview(l, _), Some((Act::Window(i) | Act::Close(i), _))) if self.tip.open() && self.tip.inside => l.get(i).map(|w| w.0),
            _ => None,
        };
        let ours = [self.tip.input, self.dock_in, self.bar_in];
        self.reveal.step(over, now, self.reduced, || {
            let island = unsafe { FindWindowW(w!("UltraIslandInput"), None) }.ok();
            ours.into_iter().chain(island).filter(|h| unsafe { IsWindowVisible(*h) }.as_bool()).map(|h| {
                let mut r = RECT::default();
                let _ = unsafe { GetWindowRect(h, &mut r) };
                r
            }).collect()
        })
    }
    /// Clicks on the desktop are looked for only while it is in front.
    fn watch_desktop(&mut self) {
        let h = unsafe { GetForegroundWindow() };
        if self.before.0 != h.0 as isize {
            let class = class(h);
            if ["Windows.UI.Core.CoreWindow", "UltraSearch", "UltraSwitch"].contains(&self.before.1.as_str()) {
                self.shut = Some(Instant::now());
            }
            self.before = (h.0 as isize, class);
        }
        deskclick::watch(self.cfg.desktop && (self.cfg.dock || self.cfg.bar) && deskclick::is_desktop(&self.before.1), self.bar_in, WM_DESKTOP);
    }
    /// The last few pixels at the end of a dock as wide as the screen show the desktop, like those
    /// of the taskbar.
    fn corner(&self) -> bool {
        let (x, y) = self.pointer;
        self.cfg.full && self.cfg.dock && self.cfg.desktop && if self.vertical() { y } else { x } >= self.edge_len() - EDGE
    }
    fn row_event(&mut self, m: u32) {
        match m {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => self.row_down = true,
            WM_LBUTTONUP if std::mem::take(&mut self.row_down) => {
                self.tip.close();
                self.show_desktop(self.screen.m)
            }
            WM_RBUTTONUP => self.menu(Win::Tip),
            _ => {}
        }
    }

    fn dock_event(&mut self, m: u32, w: WPARAM) -> Result<()> {
        match m {
            WM_MOUSEMOVE => {
                self.track(self.dock_in);
                self.over_dock = true;
                // Windows coming and going under the pointer are not a visit elsewhere.
                if self.left_at.take().is_some_and(|t| t.elapsed() > Duration::from_millis(300)) {
                    self.clicked = None;
                }
                self.take_front();
                let _ = self.aim_zoom();
                let (p, far) = self.along();
                match &mut self.hold {
                    Hold::Cell { i, from, moved } => {
                        let i = *i;
                        let d = (self.pointer.0 - from.0).hypot(self.pointer.1 - from.1);
                        if d > 7.0 && matches!(self.cells[i].kind, Kind::App(_)) {
                            *moved = true;
                        }
                        if *moved {
                            self.tip.close();
                            self.drag_to(i, p);
                        }
                    }
                    Hold::Divider { size, from } => {
                        self.size = (*size + (far - *from)).clamp(config::SIZES.0, config::SIZES.1);
                        self.relayout();
                    }
                    Hold::None => self.hover_dock(),
                }
                self.dock.dirty = true;
            }
            WM_MOUSELEAVE => {
                self.over_dock = false;
                self.over = None;
                self.left_at = Some(Instant::now());
                self.take_front();
                let _ = self.aim_zoom();
                self.dock.dirty = true;
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if self.away.active() => self.swallow = true,
            WM_LBUTTONUP if std::mem::take(&mut self.swallow) => {
                self.tip.close();
                self.clicked = self.over.take().map(|o| o.0);
                self.come_back();
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.took = TAKES.get() != 0;
                if let Some(i) = self.cell_at(&self.lens()) {
                    let far = self.along().1;
                    self.hold = if self.cells[i].kind == Kind::Divider { Hold::Divider { size: self.size, from: far } } else { Hold::Cell { i, from: self.pointer, moved: false } };
                    self.cells[i].press.aim(1.0, 0.0);
                    let _ = self.aim_zoom();
                    unsafe { SetCapture(self.dock_in) };
                    self.dock.dirty = true;
                }
            }
            WM_LBUTTONUP if self.corner() && matches!(self.hold, Hold::None) => {
                self.tip.close();
                self.show_desktop(self.screen.m);
            }
            WM_LBUTTONUP => {
                let _ = unsafe { ReleaseCapture() };
                for c in &mut self.cells {
                    // Swells past its size on release.
                    c.press.aim(0.0, 0.0);
                }
                match std::mem::replace(&mut self.hold, Hold::None) {
                    Hold::Cell { i, moved: false, .. } => {
                        if self.cell_at(&self.lens()) == Some(i) {
                            self.click(i);
                        }
                    }
                    Hold::Cell { i, .. } => self.drop_cell(i),
                    Hold::Divider { .. } => config::set("dock_size", &format!("{}", self.size.round())),
                    Hold::None => {}
                }
                let _ = self.aim_zoom();
                self.relayout();
            }
            WM_MBUTTONUP => {
                if let Some(Kind::App(n)) = self.cell_at(&self.lens()).map(|i| self.cells[i].kind.clone()) {
                    self.launch(n);
                }
            }
            WM_MOUSEWHEEL if unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 => {
                let up = ((w.0 >> 16) as i16) > 0;
                config::set("dock_size", &format!("{}", (self.cfg.size + if up { 4.0 } else { -4.0 }).clamp(config::SIZES.0, config::SIZES.1)));
            }
            WM_RBUTTONUP => {
                self.tip.close();
                self.fan.close();
                self.over = None;
                match self.cell_at(&self.lens()) {
                    Some(i) if matches!(self.cells[i].kind, Kind::App(_)) => self.app_menu(i),
                    Some(i) if matches!(self.cells[i].kind, Kind::Bin) => {
                        let sk = self.d.sk;
                        let items = vec![Item::new(1, if sk { "Otvoriť" } else { "Open" }, false), Item::default(), Item::new(2, if sk { "Vyprázdniť Kôš…" } else { "Empty Recycle Bin…" }, false)];
                        let at = self.tip_at(i);
                        self.tip_of = Some(self.cells[i].key.clone());
                        self.popup(Win::Tip, at, items, Menu::Bin);
                    }
                    Some(i) if matches!(self.cells[i].kind, Kind::Downloads) => {
                        let items = vec![Item::new(1, if self.d.sk { "Otvoriť Stiahnuté súbory" } else { "Open Downloads" }, false)];
                        let at = self.tip_at(i);
                        self.tip_of = Some(self.cells[i].key.clone());
                        self.popup(Win::Tip, at, items, Menu::Downloads(vec![]));
                    }
                    _ => self.menu(Win::Tip),
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn fan_event(&mut self, m: u32) {
        match m {
            WM_MOUSEMOVE => self.track(self.fan.input),
            WM_MOUSELEAVE => self.fan.pointer = (-999.0, 0.0),
            WM_LBUTTONUP => {
                if let Some(p) = self.fan.choose() {
                    if p.is_dir() { apps::folder(&p) } else { apps::open(&p.to_string_lossy()) }
                }
            }
            WM_RBUTTONUP => self.fan.close(),
            _ => {}
        }
    }

    fn drag_to(&mut self, i: usize, p: f32) {
        let Kind::App(n) = self.cells[i].kind else { return };
        let to = dock::slot(&self.cells, i, p);
        if to != n {
            let a = self.apps.list.remove(n);
            self.apps.list.insert(to.min(self.apps.list.len()), a);
            let key = self.cells[i].key.clone();
            self.sync_cells(false);
            self.relayout();
            if let Hold::Cell { i, .. } = &mut self.hold {
                *i = self.cells.iter().position(|c| c.key == key).unwrap_or(0);
            }
        }
    }

    fn drop_cell(&mut self, i: usize) {
        let Kind::App(n) = self.cells[i].kind else { return };
        let far = self.along().1;
        if far > self.dock_reach() + self.size * 0.9 {
            // Pulled out of the dock, as on a Mac.
            self.apps.list[n].pinned = false;
        } else if self.apps.list.iter().skip(n + 1).any(|a| a.pinned) {
            // Put among the kept ones, so it is kept too.
            self.apps.list[n].pinned = true;
        }
        self.keep_order();
    }

    /// Kept programs first, then the others, and saves.
    fn keep_order(&mut self) {
        self.apps.list.sort_by_key(|a| !a.pinned);
        self.apps.save();
        self.refresh_apps();
    }

    /// The dock is on its way in or out over a program in full screen.
    fn sliding(&self) -> bool {
        self.slide[1].active() && !self.slide[1].here()
    }

    /// A hand over everything that can be clicked.
    fn point(&self, win: Win) {
        let pop = |p: &Pop| match p.hot(&self.d) {
            Some((Act::InVpn(vpn::Act::Focus(_)) | Act::InDay(day::Act::Focus), _)) => IDC_IBEAM,
            Some(_) => IDC_HAND,
            None => IDC_ARROW,
        };
        pointer::shape(match win {
            Win::Bar if self.bar_hit().is_some() => IDC_HAND,
            Win::Dock => match (&self.hold, self.cell_at(&self.lens()).map(|i| &self.cells[i].kind)) {
                (Hold::Divider { .. }, _) | (Hold::None, Some(Kind::Divider)) => if self.vertical() { IDC_SIZEWE } else { IDC_SIZENS },
                (Hold::Cell { .. }, _) | (_, Some(_)) => IDC_HAND,
                _ => IDC_ARROW,
            },
            // Something held may be pulled past its edge.
            Win::Tip | Win::Panel | Win::Side if self.pop_of(win).holding() => IDC_HAND,
            Win::Tip | Win::Panel | Win::Side => pop(self.pop_of(win)),
            Win::Fan if self.fan.hit().is_some() => IDC_HAND,
            Win::Bar | Win::Row | Win::Fan => IDC_ARROW,
        });
    }
    fn pop_of(&self, win: Win) -> &Pop {
        match win {
            Win::Tip => &self.tip,
            Win::Side => &self.side,
            _ => &self.panel,
        }
    }

    fn hover_dock(&mut self) {
        if self.sliding() || self.tip.is_menu() || self.fan.is_open() {
            return;
        }
        let l = self.lens();
        // Between two icons it stays with the last one.
        let (p, _) = self.along();
        let last = self.over_index().filter(|i| (p - l.cells[*i].0).abs() < self.size * l.cells[*i].1 / 2.0 + 9.0);
        let at = self.cell_at(&l).or(last);
        let key = at.filter(|i| self.cells[*i].kind != Kind::Divider).map(|i| self.cells[i].key.clone());
        if self.over.as_ref().map(|o| &o.0) != key.as_ref() {
            self.over = key.map(|k| (k, Instant::now()));
            if let Some(i) = at.filter(|i| self.cells[*i].kind == Kind::Downloads && !self.vertical() && !self.fan.visible() && !self.stack.files.is_empty()) {
                let (at, reach) = self.fan_foot(i);
                if let Err(e) = self.fan.prepare(&self.stack, at, reach, self.screen.m, self.screen.s) {
                    log(&format!("downloads: {e}"));
                }
            }
            if self.over.is_none() {
                self.tip.close();
            } else if !self.still_clicked() {
                self.clicked = None;
                self.peek();
                if self.tip.open() {
                    self.show_name();
                }
            }
        }
    }

    /// Whether the pointer has not gone to another icon since a click.
    fn still_clicked(&self) -> bool {
        self.clicked.is_some() && self.clicked.as_ref() == self.over.as_ref().map(|o| &o.0)
    }
    fn over_index(&self) -> Option<usize> {
        let (k, _) = self.over.as_ref()?;
        // One that is just leaving no longer has a program behind it.
        self.cells.iter().position(|c| c.key == *k && c.grow.to > 0.0)
    }
    /// Point just outside the dock beside an icon, in the window of the names.
    fn tip_at(&self, i: usize) -> ((f32, f32), Dir) {
        // Where it will be once it has grown, so the bubble comes out at its final place.
        self.beside_dock(self.dock_mid.x + self.cells[i].at.to, if self.cfg.zoom { 1.0 + dock::GROW } else { 1.0 })
    }
    /// The same for any place `p` along the dock, beside an icon of the given scale.
    fn beside_dock(&self, p: f32, k: f32) -> ((f32, f32), Dir) {
        let far = self.gap() + self.pad() + self.size * k + 12.0;
        let depth = height(self.tip.surface.area) as f32 / self.screen.s;
        let wide = width(self.tip.surface.area) as f32 / self.screen.s;
        match self.cfg.edge {
            Edge::Bottom => ((p, depth - far), Dir::Up),
            Edge::Left => ((far, p), Dir::Right),
            Edge::Right => ((wide - far, p), Dir::Left),
        }
    }
    fn name(&self, i: usize) -> String {
        match self.cells[i].kind {
            Kind::Start => "Štart".into(),
            Kind::Downloads => if self.d.sk { "Stiahnuté súbory" } else { "Downloads" }.into(),
            Kind::Bin => if self.d.sk { "Kôš" } else { "Recycle Bin" }.into(),
            Kind::App(n) => self.apps.list[n].name.clone(),
            Kind::Divider => String::new(),
        }
    }
    fn show_name(&mut self) {
        let Some(i) = self.over_index() else { return };
        let (at, dir) = self.tip_at(i);
        let name = self.name(i);
        self.tip_of = Some(self.cells[i].key.clone());
        // Going from preview to preview needs no name in between.
        if self.cfg.preview && matches!(self.tip.content, Content::Preview(..)) && self.has_windows(i) {
            return self.show_preview();
        }
        self.tip.open_at(Content::Label(name), &self.d, at, dir, true);
        self.capture_mask();
    }
    /// Has the windows of the program under the pointer painted for its preview.
    fn peek(&mut self) {
        let Some(i) = self.over_index() else { return };
        let Kind::App(n) = self.cells[i].kind else { return };
        let a = &self.apps.list[n];
        // Games are left alone, above all those with an anticheat.
        if !self.cfg.preview || self.full() || peek::hands_off(&a.id.exe) {
            return;
        }
        let list: Vec<isize> = a.windows.iter().take(4).copied().filter(|h| !peek::locked(*h) && block::frame(HWND(*h as _)) != self.screen.m).collect();
        if !list.is_empty() {
            let _ = self.peek_tx.send((list, (pop::THUMB * self.screen.s).round() as i32));
        }
    }
    fn has_windows(&self, i: usize) -> bool {
        matches!(self.cells[i].kind, Kind::App(n) if !self.apps.list[n].windows.is_empty())
    }
    fn show_preview(&mut self) {
        let Some(i) = self.over_index() else { return };
        let Kind::App(n) = self.cells[i].kind else { return };
        let a = &self.apps.list[n];
        // Neither a picture nor a title of a locked program.
        if a.windows.iter().any(|h| peek::locked(*h)) {
            let (at, dir) = self.tip_at(i);
            self.tip.open_at(Content::Label(self.name(i)), &self.d, at, dir, true);
            return self.capture_mask();
        }
        let list = a.windows.iter().take(4).map(|h| {
            let r = block::frame(HWND(*h as _));
            let minimized = unsafe { IsIconic(HWND(*h as _)) }.as_bool();
            // A minimized one has the shape of its last picture.
            let last = self.tip.peeks.get(*h).and_then(|p| p.sharp.as_ref()).map_or(1.6, |p| p.0 as f32 / p.1.max(1) as f32);
            let k = if minimized || height(r) <= 0 { last } else { width(r) as f32 / height(r) as f32 };
            (*h, apps::title(*h), k)
        });
        let c = Content::Preview(list.collect(), a.name.clone());
        let none: Vec<isize> = a.windows.iter().take(4).copied().filter(|h| self.tip.peeks.get(*h).is_none()).collect();
        if let Some(icon) = self.icons.get(&self.cells[i].key).filter(|_| !none.is_empty()) {
            let wash = peek::wash(icon);
            none.into_iter().for_each(|h| self.tip.peeks.put(h, None, wash.clone()));
        }
        let (at, dir) = self.tip_at(i);
        self.tip.open_at(c, &self.d, at, dir, true);
        self.capture_mask();
    }

    fn track(&self, h: HWND) {
        let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
        let _ = unsafe { TrackMouseEvent(&mut t) };
    }

    fn bar_hit(&self) -> Option<Hit> {
        let r = self.bar_rect(self.bar_x.x, self.bar_len.x);
        let (x, y) = (self.pointer.0 - r[0], self.pointer.1 - r[1]);
        let line = self.form() == Form::Line || self.inside() && !self.vertical();
        // The whole height of a line counts, up to the edge of the screen.
        let over = |l: &Layout, x: f32| l.items.iter().find(|(_, r)| x >= r[0] && x < r[0] + r[2] && (line || (y >= r[1] && y < r[1] + r[3]))).map(|i| i.0);
        over(&self.layout, x).or_else(|| {
            let t = self.tail.as_ref().filter(|t| t.show.to > 0.0)?;
            over(&t.layout, self.pointer.0 - t.rect(0.0)[0])
        })
    }
    fn anchor(&self, h: Hit) -> ((f32, f32), Dir) {
        // The sign of a mode goes away with it, its list stays open beside the control centre.
        let h = if self.d.tray_menu && matches!(h, Hit::Tray(_)) { Hit::Chevron } else if h == Hit::Mode && self.d.modes.on.is_none() { Hit::Control } else { h };
        let find = |l: &Layout| l.items.iter().find(|i| i.0 == h).map(|i| i.1);
        let tail = self.tail.as_ref().filter(|t| t.show.to > 0.0).and_then(|t| Some((find(&t.layout)?, [t.end.to - t.len.to, self.top(), t.len.to, bar::LINE])));
        let (i, r) = tail.unwrap_or_else(|| (find(&self.layout).unwrap_or_default(), self.bar_rect(self.bar_x.to, self.bar_len.to)));
        let mid = (r[0] + i[0] + i[2] / 2.0, r[1] + i[1] + i[3] / 2.0);
        let a = self.panel.surface.area;
        let (w, h) = (width(a) as f32 / self.screen.s, height(a) as f32 / self.screen.s);
        let far = self.dock_reach() + 10.0;
        match (self.form(), self.cfg.edge) {
            (Form::Line, _) => ((mid.0, self.top() + bar::LINE + 8.0), Dir::Down),
            (_, Edge::Bottom) => ((mid.0, h - far), Dir::Up),
            (_, Edge::Left) => ((far, mid.1), Dir::Right),
            (_, Edge::Right) => ((w - far, mid.1), Dir::Left),
        }
    }

    fn bar_event(&mut self, m: u32, w: WPARAM) {
        match m {
            WM_MOUSEMOVE => {
                self.track(self.bar_in);
                let h = self.bar_hit();
                if self.hot.map(|h| h.0) != h {
                    self.hot = h.map(|h| (h, Spring { x: 0.0, v: 0.0, to: 1.0 }));
                    self.bar_since = h.map(|_| Instant::now());
                    if !self.panel.content.is_panel() || !self.panel.open() {
                        if self.panel.open() && h.is_some() {
                            self.show_bar_label();
                        } else {
                            self.panel.close();
                        }
                    }
                    self.bar.dirty = true;
                }
            }
            WM_MOUSELEAVE => {
                self.hot = None;
                self.bar_since = None;
                if !self.panel.content.is_panel() {
                    self.panel.close();
                }
                self.bar.dirty = true;
            }
            WM_LBUTTONDOWN => self.pressed = self.bar_hit(),
            WM_LBUTTONDBLCLK => {
                if let Some(Hit::Tray(i)) = self.bar_hit() {
                    self.tray_double(i);
                }
            }
            WM_LBUTTONUP => {
                let h = self.bar_hit();
                if h.is_none() && self.corner() {
                    self.show_desktop(self.screen.m)
                } else if h.is_some() && self.pressed.take() == h {
                    self.bar_click(h.unwrap());
                }
            }
            WM_RBUTTONUP => match self.bar_hit() {
                Some(Hit::Tray(i)) if self.d.tray.len() > i => {
                    self.panel.close();
                    self.open_tray_menu(self.d.tray[i].clone());
                }
                _ => self.menu(Win::Panel),
            },
            WM_MOUSEWHEEL if self.bar_hit() == Some(Hit::Volume) => {
                let step = ((w.0 >> 16) as i16) as f32 / 120.0 * 0.02;
                self.set_volume(self.d.volume.map_or(0.5, |v| v.0) + step);
            }
            _ => {}
        }
    }

    fn tray_click(&mut self, icon: tray::Icon) {
        if self.cfg.tray_glass {
            self.tray_icon = Some(icon.clone());
            traymenu::click(icon, &self.tray_tx);
        } else {
            tray::click(&icon, false, false);
        }
    }
    fn tray_double(&mut self, i: usize) {
        let Some(i) = self.d.tray.get(i) else { return };
        if self.cfg.tray_glass && steam::ready(i) {
            // The first click has brought our menu, or is about to.
            self.tray_icon = None;
            self.panel.close();
            steam::window();
        } else {
            tray::click(i, false, true);
        }
    }
    fn open_tray_menu(&mut self, icon: tray::Icon) {
        self.tray_icon = Some(icon.clone());
        if self.cfg.tray_glass { drop(self.tray_tx.send(traymenu::Cmd::Open(icon))) } else { tray::click(&icon, true, false) }
    }

    fn show_bar_label(&mut self) {
        let Some((h, _)) = self.hot else { return };
        let s = self.d.label(h);
        if s.is_empty() {
            return self.panel.close();
        }
        let (at, dir) = self.anchor(h);
        self.panel.open_at(Content::Label(s), &self.d, at, dir, true);
        self.capture_mask();
    }

    /// Tells the pages that can get long how high they may be.
    fn page_room(&mut self, h: Hit) {
        let ((_, y), dir) = self.anchor(h);
        let all = height(self.panel.surface.area) as f32 / self.screen.s;
        self.d.vpn.room = match dir {
            Dir::Down => all - y - 12.0,
            Dir::Up => y - 12.0,
            _ => all - 16.0,
        };
        self.d.day.room = self.d.vpn.room;
    }
    fn open_panel(&mut self, h: Hit, c: Content) {
        if c == Content::Day && !(self.panel.open() && self.panel.content == Content::Calendars) {
            self.d.day.begin(agenda::today());
            self.day_time();
        }
        if matches!(c, Content::Control | Content::Modes) {
            self.d.modes.look();
        }
        self.page_room(h);
        let _ = self.status_tx.send(if c == Content::Network { status::Cmd::Networks } else { status::Cmd::Look });
        let _ = self.bright_tx.send(brightness::Cmd::Look);
        let (at, dir) = self.anchor(h);
        self.panel_at = h;
        // Forgets the click that opened it.
        pressed();
        self.panel.open_at(c, &self.d, at, dir, false);
        self.capture_mask();
    }

    /// Fits an open panel to what it shows now.
    fn refit(&mut self) {
        if self.panel.open() && self.panel.content.is_panel() {
            self.page_room(self.panel_at);
            let (at, dir) = self.anchor(self.panel_at);
            self.panel.open_at(self.panel.content.clone(), &self.d, at, dir, true);
        }
    }

    fn bar_click(&mut self, h: Hit) {
        // A menu still on its way is no longer wanted.
        self.tray_icon = None;
        self.bar_since = None;
        let toggle = |a: &mut App, c: Content| {
            if a.panel.open() && a.panel.content.is_panel() && a.panel_at == h {
                return a.panel.close();
            }
            a.open_panel(h, c);
        };
        let keys = self.panel.is_menu() && matches!(&self.menu, Some(OpenMenu { menu: Menu::Keys(_), .. }));
        match h {
            Hit::Vpn => toggle(self, Content::Vpn),
            Hit::Net if self.cfg.own_panel => toggle(self, Content::Control),
            Hit::Control | Hit::Battery => toggle(self, Content::Control),
            Hit::Volume => toggle(self, Content::Outputs),
            Hit::Bluetooth => toggle(self, Content::Bluetooth),
            Hit::Mode => toggle(self, Content::Modes),
            Hit::Weather => toggle(self, Content::Weather),
            Hit::Clock => toggle(self, Content::Day),
            Hit::Chevron if self.cfg.tray_menu => toggle(self, Content::Tray),
            _ => self.panel.close(),
        }
        match h {
            Hit::Chevron if self.cfg.tray_menu => {}
            Hit::Chevron => config::set("bar_tray", if self.d.open { "closed" } else { "open" }),
            Hit::Tray(i) => {
                let Some(icon) = self.d.tray.get(i).cloned() else { return };
                let same = |t: &tray::Icon| (t.hwnd, t.uid) == (icon.hwnd, icon.uid);
                let again = self.panel.is_menu() && self.menu.as_ref().is_some_and(|m| matches!(&m.menu, Menu::Tray(t, true) if same(t)));
                self.panel.close();
                if !again {
                    self.tray_click(icon);
                }
            }
            Hit::Lang if !keys => {
                let (list, now) = (keys::all(), keys::current());
                let mut items: Vec<Item> = keys::names(&list).iter().enumerate().map(|(n, s)| Item::new(10 + n as u32, s, list[n] == now)).collect();
                items.push(Item::new(0, "", false));
                items.push(Item::new(1, if self.d.sk { "Nastavenia klávesnice…" } else { "Keyboard settings…" }, false));
                let at = self.anchor(h);
                self.panel_at = h;
                self.popup(Win::Panel, at, items, Menu::Keys(list));
            }
            Hit::Net if !self.cfg.own_panel => apps::open("ms-availablenetworks:"),
            Hit::Search => search_or(&[VK_LWIN, VK_S]),
            _ => {}
        }
    }

    fn set_volume(&mut self, v: f32) {
        let _ = self.sound_tx.send(sound::Cmd::Set(v.clamp(0.0, 1.0)));
    }

    fn set_bright(&mut self, v: f32) {
        let before = self.d.bright.replace(v).map(|v| shade::split(v).0);
        let hard = shade::split(v).0;
        if before != Some(hard) {
            let _ = self.bright_tx.send(brightness::Cmd::Set(hard));
        }
        self.panel.surface.dirty = true;
    }

    fn slide_to(&mut self, a: Act, v: f32) {
        if a == Act::Bright {
            self.shade.stop();
            self.set_bright(v);
        } else if let Act::AppVolume(i) = a {
            if let Some(x) = self.d.mix.apps.get_mut(i) {
                x.volume = v;
                if std::mem::take(&mut x.muted) {
                    let _ = self.mix_tx.send(mixer::Cmd::Mute(x.key.clone(), false));
                }
                let _ = self.mix_tx.send(mixer::Cmd::Volume(x.key.clone(), v));
                self.mix_at = Some(Instant::now());
            }
        } else {
            self.set_volume(v);
        }
        self.panel.surface.dirty = true;
    }

    fn pop(&mut self, win: Win) -> &mut Pop {
        match win {
            Win::Tip => &mut self.tip,
            Win::Side => &mut self.side,
            _ => &mut self.panel,
        }
    }
    fn pop_event(&mut self, win: Win, m: u32) {
        let pop = match win {
            Win::Tip => &mut self.tip,
            Win::Side => &mut self.side,
            _ => &mut self.panel,
        };
        match m {
            WM_MOUSEMOVE => {
                pop.inside = true;
                self.left_at = None;
                let (held, v) = (pop.held, pop.slider(&self.d));
                pop.surface.dirty = true;
                let h = pop.input;
                self.track(h);
                if let Some(a) = held {
                    self.slide_to(a, v);
                }
            }
            WM_MOUSELEAVE => {
                pop.inside = false;
                pop.surface.dirty = true;
                if win == Win::Tip {
                    self.left_at = Some(Instant::now());
                }
            }
            WM_RBUTTONUP => {
                if let Some((Act::Tray(n), _)) = pop.hot(&self.d) {
                    if let Some(i) = self.d.tray.get(n).cloned() {
                        self.open_tray_menu(i);
                    }
                }
            }
            WM_LBUTTONDBLCLK if pop.content == Content::Tray => {
                if let Some((Act::Tray(n), _)) = pop.hot(&self.d) {
                    self.tray_double(n);
                }
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                pop.press(&self.d);
                if let (Some(a), v) = (pop.held, pop.slider(&self.d)) {
                    self.slide_to(a, v);
                }
            }
            WM_LBUTTONUP | WM_MBUTTONUP => {
                // The live pictures only report the end of a click.
                let act = if m == WM_LBUTTONUP && !matches!(pop.content, Content::Preview(..)) { pop.release(&self.d) } else { pop.hot(&self.d).map(|h| h.0) };
                match (m, act) {
                    (WM_MBUTTONUP, Some(Act::Window(i))) => self.act(Act::Close(i)),
                    (_, Some(Act::Item(n))) if win == Win::Side => self.pick_beside(n),
                    (_, Some(a)) => self.act(a),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn act(&mut self, a: Act) {
        let window = |s: &App, i: usize| match &s.tip.content {
            Content::Preview(l, _) => l.get(i).map(|w| w.0),
            _ => None,
        };
        let st = self.d.status.clone();
        let mut order = None;
        match a {
            Act::Wifi => {
                if !self.wants.flip(What::Wifi, &mut self.d.status, Instant::now()) {
                    apps::open("ms-settings:network");
                } else if self.panel.content == Content::Network {
                    let _ = self.status_tx.send(status::Cmd::Networks);
                }
            }
            Act::Bluetooth => _ = self.wants.flip(What::Bluetooth, &mut self.d.status, Instant::now()),
            Act::Mic => _ = self.wants.flip(What::Mic, &mut self.d.status, Instant::now()),
            Act::Dark => _ = self.wants.flip(What::Dark, &mut self.d.status, Instant::now()),
            Act::Volume | Act::Bright | Act::AppVolume(_) => {}
            Act::Mute => {
                if let Some((_, off)) = &mut self.d.volume {
                    *off = !*off;
                    let off = *off;
                    self.muted = Some((off, Instant::now()));
                    let _ = self.sound_tx.send(sound::Cmd::Mute(off));
                }
            }
            Act::Network => self.open_panel(self.panel_at, Content::Network),
            Act::Join(i) => match st.networks.get(i) {
                Some(n) if n.on => {}
                Some(Network { profile: Some(p), .. }) => order = Some(status::Cmd::Join(p.clone())),
                // Windows asks for the password.
                _ => {
                    apps::open("ms-settings:network-wifi");
                    self.panel.close();
                }
            },
            Act::Settings => apps::open("ms-settings:"),
            Act::NetSettings => apps::open(if st.wifi == Some(true) { "ms-settings:network-wifi" } else { "ms-settings:network" }),
            Act::Devices => self.open_panel(self.panel_at, Content::Bluetooth),
            Act::Outputs => self.open_panel(self.panel_at, Content::Outputs),
            Act::Back if self.panel.content == Content::AppOutput => self.open_panel(self.panel_at, Content::Outputs),
            Act::Back => self.open_panel(Hit::Control, Content::Control),
            // Without a VPN of its own there is nothing to switch.
            Act::Vpn if ultra_vpn::client::view().busy || ultra_vpn::client::toggle() => {}
            Act::Vpn | Act::VpnMenu => self.open_panel(self.panel_at, Content::Vpn),
            Act::InVpn(a) => {
                let (h, x) = (self.panel.input, self.panel.pointer.0);
                let then = self.d.vpn.act(a, self.panel.surface.ink.as_ref(), h, x);
                self.vpn_then(then);
            }
            Act::InDay(a) => {
                let x = self.panel.pointer.0;
                let then = self.d.day.act(a, self.panel.surface.ink.as_ref(), x);
                if let day::Act::Open(id) = a {
                    let _ = self.notes_tx.send(agenda::Tell::Remove(id));
                }
                self.day_then(then);
            }
            Act::Airplane => {
                if !self.wants.flip(What::Airplane, &mut self.d.status, Instant::now()) {
                    apps::open("ms-settings:network-airplanemode");
                }
            }
            Act::Share => apps::open("ms-settings:crossdevice"),
            Act::Tasks => apps::task_manager(self.cfg.tasks),
            Act::Awake => self.keep_awake(!self.d.awake),
            Act::AwakeMenu => self.open_panel(self.panel_at, Content::Awake),
            Act::AwakeFor(n) => {
                self.d.awake_for = n;
                self.keep_awake(true);
            }
            Act::Mode => {
                let to = if self.d.modes.on.is_none() { Some(self.d.modes.last) } else { None };
                self.turn_mode(to);
            }
            Act::ModeMenu => self.open_panel(self.panel_at, Content::Modes),
            // The one that is on goes off.
            Act::ModeOn(n) => self.turn_mode(Some(n).filter(|_| self.d.modes.on != Some(n))),
            Act::ModeFor(n) => {
                self.d.modes.time = n;
                if self.d.modes.on.is_some() {
                    self.turn_mode(self.d.modes.on);
                }
            }
            Act::ModeSettings => apps::settings("modes"),
            Act::Play | Act::Prev | Act::Next => {
                if let Some(tx) = &self.media_tx {
                    let _ = tx.send(match a {
                        Act::Prev => media::Cmd::Prev,
                        Act::Next => media::Cmd::Next,
                        _ => media::Cmd::Toggle,
                    });
                }
                if let (Act::Play, Some(p)) = (a, &mut self.d.player) {
                    p.playing = !p.playing;
                }
            }
            // Its menu takes the place of the icons; a window that comes instead closes them.
            Act::Tray(n) => {
                if let Some(i) = self.d.tray.get(n).cloned() {
                    self.tray_click(i);
                }
            }
            Act::Night => apps::open("ms-settings:nightlight"),
            Act::Access => apps::open("ms-settings:easeofaccess"),
            Act::Shot => apps::shot(),
            Act::SoundSettings => apps::open("ms-settings:sound"),
            Act::Output(i) => {
                if let Some(o) = st.outputs.get(i) {
                    self.d.status.outputs.iter_mut().enumerate().for_each(|(n, o)| o.on = n == i);
                    order = Some(status::Cmd::Output(o.id.clone()));
                }
            }
            Act::AppMute(i) => {
                if let Some(x) = self.d.mix.apps.get_mut(i) {
                    x.muted = !x.muted;
                    let _ = self.mix_tx.send(mixer::Cmd::Mute(x.key.clone(), x.muted));
                    self.mix_at = Some(Instant::now());
                }
            }
            Act::AppTo(i) => match app_key(&self.d, i) {
                Some(key) if self.d.mix.routes => {
                    self.d.mix_of = key;
                    self.open_panel(self.panel_at, Content::AppOutput);
                }
                // Windows' own list of them.
                _ => {
                    apps::open("ms-settings:apps-volume");
                    self.panel.close();
                }
            },
            Act::AppOutput(n) => {
                let to = n.checked_sub(1).and_then(|n| st.outputs.get(n)).map(|o| o.id.clone());
                let key = self.d.mix_of.clone();
                if let Some(x) = self.d.mix.apps.iter_mut().find(|x| x.key == key) {
                    x.to = to.clone();
                }
                let _ = self.mix_tx.send(mixer::Cmd::Output(key, to));
                self.mix_at = Some(Instant::now());
            }
            Act::Lock => {
                let _ = unsafe { LockWorkStation() };
            }
            Act::BluetoothSettings => apps::open("ms-settings:bluetooth"),
            Act::LocationSettings => apps::open("ms-settings:privacy-location"),
            Act::Item(i) => self.pick(i),
            Act::Window(i) => {
                if let Some(h) = window(self, i) {
                    apps::activate(h);
                    self.reveal.end(true);
                }
                self.tip.close();
            }
            Act::Close(i) => {
                if let Some(h) = window(self, i) {
                    apps::close(h);
                }
                self.tip.close();
            }
        }
        if let Some(o) = order {
            let _ = self.status_tx.send(o);
        }
        if matches!(a, Act::Settings | Act::ModeSettings | Act::Share | Act::Tasks | Act::NetSettings | Act::Night | Act::Access | Act::Shot | Act::SoundSettings | Act::Lock | Act::BluetoothSettings | Act::LocationSettings) || (a == Act::Wifi && st.wifi.is_none()) || (a == Act::Airplane && st.airplane.is_none()) {
            self.panel.close();
        }
        self.panel.surface.dirty = true;
        self.bar.dirty = true;
    }

    // --- the clock

    /// Shows the present second; how long it lasts.
    fn day_time(&mut self) -> Duration {
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        if self.d.day.time(agenda::minutes(&t).div_euclid(ics::DAY), t.wHour as u32, t.wMinute as u32, t.wSecond as u32) {
            self.refit();
        }
        self.panel.surface.dirty = true;
        Duration::from_millis(1002u64.saturating_sub(t.wMilliseconds as u64))
    }
    /// Follows the programs that make sound only while they can be seen.
    fn mix_care(&mut self) {
        let seen = self.panel.open() && matches!(self.panel.content, Content::Outputs | Content::AppOutput);
        if seen != self.mix_seen {
            self.mix_seen = seen;
            let _ = self.mix_tx.send(mixer::Cmd::Watch(seen));
        }
    }
    fn mix_icons(&mut self) {
        for k in self.d.mix.apps.iter().map(|x| x.key.clone()).collect::<Vec<_>>() {
            if self.d.mix_icons.contains_key(&k) {
                continue;
            }
            if let Some(p) = self.icons.get(&k) {
                self.d.mix_icons.insert(k, std::sync::Arc::new(p.clone()));
            } else if !self.asked.contains(&k) {
                self.asked.push(k.clone());
                let _ = self.icon_tx.send(k);
            }
        }
    }
    fn turn_mode(&mut self, to: Option<usize>) {
        if to.is_some_and(|n| n >= self.d.modes.list.len()) {
            return;
        }
        self.d.modes.turn(to);
        self.mode_changed();
    }
    /// The sign in the bar comes or goes, and the badges with it.
    fn mode_changed(&mut self) {
        self.relayout();
        self.refit();
        self.mark();
        self.panel.surface.dirty = true;
        self.bar.dirty = true;
    }
    /// Counts the minutes of a mode while they can be seen.
    fn mode_care(&mut self) -> Option<Duration> {
        if self.d.modes.until == 0 || !self.panel.open() {
            return None;
        }
        if self.d.modes.count() {
            self.panel.surface.dirty = true;
        }
        Some(Duration::from_secs(5))
    }
    /// For the chosen time, until it is switched off or the program ends; neither the computer nor the screen goes to
    /// sleep by itself. Windows ties this to the thread that asks.
    fn keep_awake(&mut self, on: bool) {
        self.d.awake = on;
        let more = if on { Power::ES_SYSTEM_REQUIRED | Power::ES_DISPLAY_REQUIRED } else { Default::default() };
        if unsafe { Power::SetThreadExecutionState(Power::ES_CONTINUOUS | more) }.0 == 0 {
            log("Windows does not let us keep the computer awake");
            self.d.awake = false;
        }
        self.awake_until = pop::AWAKE[self.d.awake_for].filter(|_| self.d.awake).map(|m| Instant::now() + Duration::from_secs(m as u64 * 60));
        self.awake_care(Instant::now());
    }
    /// Ends it in time and counts the minutes. Returns when to look again.
    fn awake_care(&mut self, now: Instant) -> Option<Duration> {
        let left = self.awake_until.map(|t| t.saturating_duration_since(now));
        if left.is_some_and(|l| l.is_zero()) {
            log("the computer may sleep again");
            self.keep_awake(false);
            return None;
        }
        let min = left.map(|l| l.as_secs().div_ceil(60) as u32);
        if self.d.awake_left != min {
            self.d.awake_left = min;
            self.panel.surface.dirty = true;
        }
        // At the next full minute, which is also when it ends.
        left.map(|l| Duration::from_millis((l.as_millis() as u64 - 1) % 60_000 + 1))
    }
    /// Asks for notifications and calendars only while they can be seen.
    fn day_care(&mut self) -> Option<Duration> {
        let seen = self.panel.open() && matches!(self.panel.content, Content::Day | Content::Calendars);
        if seen != self.day_seen {
            self.day_seen = seen;
            let _ = self.notes_tx.send(agenda::Tell::Watch(seen));
            if seen { _ = self.days_tx.send(agenda::Order::Look(agenda::today())) } else { self.d.day.close() }
        }
        seen.then(|| self.day_time())
    }
    fn day_icons(&mut self) {
        for k in self.d.day.wanted().collect::<Vec<_>>() {
            if self.d.day.icons.contains_key(&k) {
                continue;
            }
            if let Some(p) = self.icons.get(&k) {
                self.d.day.icons.insert(k, std::sync::Arc::new(p.clone()));
            } else if !self.asked.contains(&k) {
                self.asked.push(k.clone());
                let _ = self.icon_tx.send(k);
            }
        }
    }
    fn day_then(&mut self, then: day::Then) {
        match then {
            day::Then::Nothing => {}
            day::Then::Open(what) => {
                // A program that runs comes to the front, another one starts.
                let runs = self.apps.list.iter().find(|a| a.id.aumid.as_deref().is_some_and(|i| day::icon_key(i) == what)).and_then(|a| a.windows.first().copied());
                match runs {
                    Some(h) => apps::activate(h),
                    None => apps::open(&what),
                }
                return self.panel.close();
            }
            day::Then::Tell(t) => {
                if matches!(t, agenda::Tell::Ask) {
                    apps::open("ms-settings:privacy-notifications");
                }
                let _ = self.notes_tx.send(t);
            }
            day::Then::Order(o) => _ = self.days_tx.send(o),
            day::Then::Turn(page) => return self.open_panel(self.panel_at, if page { Content::Calendars } else { Content::Day }),
        }
        self.refit();
    }

    // --- VPN

    fn vpn_then(&mut self, then: vpn::Then) {
        match then {
            vpn::Then::Nothing => {}
            vpn::Then::Reopen => {
                if self.panel.content == Content::Vpn {
                    self.refit();
                }
            }
            vpn::Then::Control => self.open_panel(self.panel_at, Content::Control),
            vpn::Then::Close => self.panel.close(),
            vpn::Then::Windows => {
                apps::open("ms-settings:network-vpn");
                self.panel.close();
            }
        }
        self.panel.surface.dirty = true;
    }
    /// Follows the VPN while it is in sight, and gives its form the keyboard, which our windows never take otherwise.
    fn vpn_care(&mut self) -> Option<Duration> {
        let open = self.panel.open();
        let seen = open && matches!(self.panel.content, Content::Control | Content::Vpn);
        if seen != self.vpn_seen {
            self.vpn_seen = seen;
            self.d.vpn.rest(seen);
            ultra_vpn::client::watch(seen);
        }
        let calendars = open && self.panel.content == Content::Calendars;
        let typing = calendars || open && self.panel.content == Content::Vpn && self.d.vpn.typing();
        if typing != self.vpn_before.is_some() {
            unsafe {
                if typing {
                    self.vpn_before = Some(GetForegroundWindow());
                    let _ = SetForegroundWindow(self.panel.input);
                    let _ = SetFocus(Some(self.panel.input));
                } else if let Some(h) = self.vpn_before.take() {
                    if GetForegroundWindow() == self.panel.input {
                        let _ = SetForegroundWindow(h);
                    }
                }
            }
        }
        if typing {
            self.panel.surface.dirty = true;
            return if calendars { Some(day::wait()) } else { self.d.vpn.wait() };
        }
        let left = self.d.vpn.ages();
        if left == Some(Duration::ZERO) {
            self.d.vpn.age();
            self.bar.dirty = true;
        }
        left
    }
    /// For the text fields of the VPN and of the calendars.
    fn vpn_key(&mut self, m: u32, w: WPARAM) {
        let calendars = self.panel.content == Content::Calendars;
        let mut write = |s: &str| if calendars { self.d.day.character(s) } else { self.d.vpn.character(s) };
        if m == WM_CHAR {
            let u = w.0 as u16;
            match (self.vpn_wide.take(), u) {
                (_, 0xd800..=0xdbff) => self.vpn_wide = Some(u),
                (Some(h), 0xdc00..=0xdfff) => write(&String::from_utf16_lossy(&[h, u])),
                // Shortcuts arrive as control characters.
                (_, 0..=0x1f | 0x7f) => {}
                _ => write(&String::from_utf16_lossy(&[u])),
            }
        } else {
            let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
            // The right Alt of our keyboards counts as Ctrl with Alt.
            let (k, ctrl, shift) = (VIRTUAL_KEY(w.0 as u16), down(VK_CONTROL) && !down(VK_MENU), down(VK_SHIFT));
            if calendars {
                let then = self.d.day.key(self.panel.input, k, ctrl, shift);
                self.day_then(then);
            } else {
                let then = self.d.vpn.key(self.panel.input, k, ctrl, shift);
                self.vpn_then(then);
            }
        }
        self.panel.surface.dirty = true;
    }

    // --- menus

    /// Opens a menu of ours at a point of the bar's or dock's window.
    fn popup(&mut self, win: Win, at: ((f32, f32), Dir), items: Vec<Item>, menu: Menu) {
        self.close_side();
        let pop = if win == Win::Tip { &mut self.tip } else { &mut self.panel };
        pop.open_at(Content::Menu(items.clone()), &self.d, at.0, at.1, true);
        self.menu = Some(OpenMenu { menu, win, at, items, path: vec![] });
        self.capture_mask();
        pressed();
    }
    /// Opens and closes the small submenu beside a menu as the pointer goes over its rows.
    fn submenu(&mut self, now: Instant) -> Option<Duration> {
        let list = match (&self.menu, &self.panel.content) {
            (Some(m), Content::Menu(l)) if m.win == Win::Panel && self.panel.is_menu() => l,
            _ => {
                self.close_side();
                return None;
            }
        };
        // Beside the rows, in the submenu above all, everything stays as it is.
        let over = self.panel.hot(&self.d).and_then(|h| if let Act::Item(n) = h.0 { Some(n) } else { None });
        let next = over.map(|n| list.get(n).is_some_and(|i| i.small()).then_some(n)).filter(|n| *n != self.side_of);
        let Some(next) = next else {
            self.side_next = None;
            return None;
        };
        let since = self.side_next.filter(|s| s.0 == next).map_or(now, |s| s.1);
        self.side_next = Some((next, since));
        // The way into an open submenu may lead over other rows.
        let pause = Duration::from_millis(if self.side_of.is_some() { 220 } else { 90 });
        if let Some(left) = pause.checked_sub(now - since).filter(|d| !d.is_zero()) {
            return Some(left);
        }
        match next {
            Some(n) => _ = self.open_side(n),
            None => self.close_side(),
        }
        None
    }
    fn open_side(&mut self, n: usize) -> bool {
        self.side_next = None;
        if !self.side.open_beside(&self.panel, n, &self.d) {
            // A click still opens it in place.
            return false;
        }
        self.side_of = Some(n);
        self.panel.keep = Some(Act::Item(n));
        self.capture_mask();
        true
    }
    fn close_side(&mut self) {
        (self.side_of, self.side_next, self.panel.keep) = (None, None, None);
        self.side.close();
    }
    /// A choice in the submenu beside the menu.
    fn pick_beside(&mut self, k: usize) {
        let (Some(n), Some(mut m)) = (self.side_of, self.menu.take()) else { return };
        m.path.push(if m.path.is_empty() { n } else { n - 2 });
        m.path.push(k);
        self.choose(m);
    }
    fn pick(&mut self, n: usize) {
        if self.menu.as_ref().is_some_and(|m| m.win == Win::Panel) && matches!(&self.panel.content, Content::Menu(l) if l.get(n).is_some_and(|i| i.small())) && (self.side_of == Some(n) || self.open_side(n)) {
            return;
        }
        self.close_side();
        let Some(mut m) = self.menu.take() else { return };
        let back = !m.path.is_empty();
        if back && n == 0 {
            m.path.pop();
        } else {
            m.path.push(if back { n - 2 } else { n });
        }
        // The list the path leads to, or the item itself.
        let mut list = &m.items;
        let mut item = None;
        for i in &m.path {
            let Some(x) = list.get(*i) else { return };
            (item, list) = (Some(x), &x.sub);
        }
        if m.path.is_empty() || !list.is_empty() {
            let mut show = list.clone();
            if let Some(x) = item {
                show.splice(0..0, [Item::new(0, &format!("‹  {}", x.text), false), Item::default()]);
            }
            let pop = if m.win == Win::Tip { &mut self.tip } else { &mut self.panel };
            pop.open_at(Content::Menu(show), &self.d, m.at.0, m.at.1, true);
            self.menu = Some(m);
            return;
        }
        self.choose(m);
    }
    /// Does what the item at the end of the path stands for.
    fn choose(&mut self, mut m: OpenMenu) {
        let mut at = (&m.items, None);
        for i in &m.path {
            let Some(x) = at.0.get(*i) else { return };
            at = (&x.sub, Some(x.id));
        }
        let id = at.1.unwrap_or(0);
        self.close_side();
        if m.win == Win::Tip { self.tip.close() } else { self.panel.close() }
        if let (Menu::Tray(icon, _) | Menu::Short(icon), [n]) = (&m.menu, &m.path[..]) {
            // The last entries belong to the icons this one stands for.
            if let Some(i) = (n + icon.also.len()).checked_sub(m.items.len()).and_then(|k| icon.also.get(k)) {
                self.tray_icon = Some(i.clone());
                return traymenu::click(i.clone(), &self.tray_tx);
            }
        }
        match m.menu {
            Menu::Bin if id == 1 => apps::open("shell:RecycleBinFolder"),
            Menu::Downloads(files) => {
                let to = (id as usize).checked_sub(10).and_then(|n| files.get(n)).unwrap_or(&self.stack.folder);
                if to.is_dir() { apps::folder(to) } else { apps::open(&to.to_string_lossy()) }
            }
            // It asks before anything is deleted.
            Menu::Bin => {
                if let Err(e) = std::env::current_exe().and_then(|e| std::process::Command::new(e).arg("--empty-bin").spawn()) {
                    log(&format!("empty the bin: {e}"));
                }
            }
            Menu::Tray(icon, left) => {
                if !icon.also.is_empty() {
                    m.items.truncate(m.items.len() - icon.also.len() - 1);
                }
                let _ = self.tray_tx.send(traymenu::Cmd::Choose(icon, left, m.items, m.path));
            }
            Menu::Short(icon) if id == 2 => tray::click(&icon, true, false),
            Menu::Short(icon) => tray::open(&icon),
            Menu::Ours => self.menu_choice(id),
            Menu::Keys(_) if id == 1 => apps::open("ms-settings:regionlanguage"),
            Menu::Keys(list) => {
                if let Some(k) = (id as usize).checked_sub(10).and_then(|n| list.get(n)) {
                    keys::choose(*k);
                    self.set_lang(keys::short(*k));
                }
            }
            Menu::App(key, windows) => {
                if let Some(n) = self.cells.iter().find(|c| c.key == key).and_then(|c| if let Kind::App(n) = c.kind { Some(n) } else { None }) {
                    self.app_choice(n, id, &windows);
                }
            }
        }
    }

    fn app_menu(&mut self, i: usize) {
        let Kind::App(n) = self.cells[i].kind else { return };
        let a = self.apps.list[n].clone();
        let sk = self.d.sk;
        let titles: Vec<String> = a.windows.iter().take(5).map(|h| if peek::locked(*h) { a.name.clone() } else { apps::title(*h) }).collect();
        let mut items: Vec<(u32, &str, bool)> = titles.iter().enumerate().map(|(k, t)| (100 + k as u32, if t.is_empty() { "–" } else { t.as_str() }, false)).collect();
        if !items.is_empty() {
            items.push((0, "", false));
        }
        // Most of our own programs have a single window.
        let single = a.own().is_some_and(|o| o.key != "files" && o.key != "shot") && !a.windows.is_empty();
        if !single {
            items.push((1, if a.windows.is_empty() { if sk { "Otvoriť" } else { "Open" } } else if sk { "Nové okno" } else { "New window" }, false));
        }
        if a.own().is_some_and(|o| o.key == "files") {
            items.push((5, if sk { "Prieskumník Windowsu" } else { "File Explorer of Windows" }, false));
        }
        if a.own().is_none_or(|o| o.key != "setup") {
            items.push((2, if sk { "Ponechať v docku" } else { "Keep in dock" }, a.pinned));
        }
        if !a.windows.is_empty() {
            items.push((0, "", false));
            items.push((3, if a.windows.len() > 1 { if sk { "Zavrieť všetky okná" } else { "Close all windows" } } else if sk { "Zavrieť" } else { "Close" }, false));
        }
        let items = items.iter().map(|i| Item::new(i.0, i.1, i.2)).collect();
        let (key, at) = (self.cells[i].key.clone(), self.tip_at(i));
        self.tip_of = Some(key.clone());
        self.popup(Win::Tip, at, items, Menu::App(key, a.windows));
    }
    fn app_choice(&mut self, n: usize, id: u32, windows: &[isize]) {
        match id {
            1 => self.launch(n),
            2 => {
                self.apps.list[n].pinned ^= true;
                self.keep_order();
            }
            3 => windows.iter().for_each(|h| apps::close(*h)),
            5 => apps::run("explorer.exe"),
            k if k >= 100 => windows.get(k as usize - 100).into_iter().for_each(|h| apps::activate(*h)),
            _ => {}
        }
    }

    /// The menu of the dock and the bar. Everything else is in the settings window.
    fn menu(&mut self, win: Win) {
        let c = &self.cfg;
        let t = |s: &'static str, e: &'static str| if self.d.sk { s } else { e };
        let items = [
            (10, t("Správca úloh", "Task Manager"), false),
            (0, "", false),
            (3, t("Zväčšovať ikony pod myšou", "Magnify icons"), c.zoom),
            (4, t("Náhľady okien", "Window previews"), c.preview),
            (9, t("Klik na plochu ukáže plochu", "Click on the desktop shows it"), c.desktop),
            (5, t("Nepúšťať okná na lištu", "Keep windows off the bar"), c.block),
            (0, "", false),
            (11, t("Zobraziť Stiahnuté", "Show Downloads"), c.downloads),
            (12, t("Zobraziť kôš", "Show Bin"), c.bin),
            (0, "", false),
            (7, t("Nastavenia…", "Settings…"), false),
            (8, t("Ukončiť dock a lištu", "Quit the dock and bar"), false),
        ];
        let items = items.iter().map(|i| Item::new(i.0, i.1, i.2)).collect();
        let (x, y) = self.pointer;
        let at = if win == Win::Panel {
            let at = self.anchor(Hit::Clock);
            match at.1 {
                Dir::Down | Dir::Up => ((x, at.0 .1), at.1),
                _ => ((at.0 .0, y), at.1),
            }
        } else {
            self.tip_of = None;
            self.beside_dock(if self.vertical() { y } else { x }, 1.0)
        };
        self.popup(win, at, items, Menu::Ours);
    }
    fn menu_choice(&mut self, id: u32) {
        let c = self.cfg.clone();
        let settings = std::env::current_exe().ok();
        let flag = |k: &str, on: bool| config::set(k, if on { "0" } else { "1" });
        match id {
            3 => flag("dock_zoom", c.zoom),
            4 => flag("dock_preview", c.preview),
            11 => flag("dock_downloads", c.downloads),
            12 => flag("dock_bin", c.bin),
            9 => flag("dock_desktop", c.desktop),
            5 => flag("block", c.block),
            7 => {
                // The common program has the settings inside, the standalone one lies next to them.
                let near = settings.as_ref().map(|p| p.with_file_name("UltraSettings.exe")).filter(|p| p.exists());
                let r = match (near, settings) {
                    (Some(p), _) => std::process::Command::new(p).spawn(),
                    (_, Some(p)) => std::process::Command::new(p).arg("--settings").spawn(),
                    _ => return,
                };
                if let Err(e) = r {
                    log(&format!("settings window: {e}"));
                }
            }
            10 => apps::task_manager(c.tasks),
            8 => unsafe { PostQuitMessage(0) },
            _ => {}
        }
    }

    // --- events

    fn input(&mut self, win: Win, m: u32, w: WPARAM, l: LPARAM) -> Result<()> {
        if matches!(m, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_MOUSEWHEEL) {
            self.moved = Some(win);
            // Input windows change their size all the time, so take the position on the screen.
            let mut p = POINT::default();
            let _ = unsafe { GetCursorPos(&mut p) };
            let area = match win {
                Win::Bar => self.bar.area,
                Win::Dock => self.dock.area,
                Win::Tip => self.tip.surface.area,
                Win::Panel => self.panel.surface.area,
                Win::Side => self.side.surface.area,
                Win::Row => RECT::default(),
                Win::Fan => self.fan.surface.area,
            };
            let at = ((p.x - area.left) as f32 / self.screen.s, (p.y - area.top) as f32 / self.screen.s);
            match win {
                Win::Tip | Win::Panel | Win::Side => {
                    let pop = self.pop(win);
                    let r = pop.target();
                    pop.pointer = (at.0 - r[0], at.1 - r[1]);
                }
                Win::Fan => self.fan.pointer = at,
                _ => self.pointer = at,
            }
        }
        match m {
            WM_BACKGROUND => {
                if self.cfg.glass && self.exposed.is_none() && !self.full() {
                    match w.0 {
                        0 => {
                            let r = self.bar_rect(self.bar_x.to, self.bar_len.to);
                            self.bar.take_near(r);
                        }
                        1 => {
                            let r = self.stand().glass(&Lens { cells: vec![], from: -self.dock_len.to / 2.0, to: self.dock_len.to / 2.0 });
                            self.dock.take_near(r);
                        }
                        2 => {
                            let r = self.tip.target();
                            self.tip.surface.take_near(r);
                        }
                        3 => {
                            let r = self.panel.target();
                            self.panel.surface.take_near(r);
                        }
                        5 => self.desk.background(&self.d),
                        _ => {
                            let r = self.side.target();
                            self.side.surface.take_near(r);
                        }
                    }
                }
            }
            WM_VOLUME => {
                // Answers to the clicks before the last one do not count any more.
                let off = self.muted.filter(|m| m.1.elapsed() < Duration::from_millis(600)).map_or(l.0 != 0, |m| m.0);
                self.d.volume = (w.0 != sound::NONE).then_some((w.0 as f32 / 1000.0, off));
                self.bar.dirty = true;
                self.panel.surface.dirty = true;
            }
            WM_DESKMENU => {
                self.desk.hear(&self.d, self.cfg.glass && self.exposed.is_none() && !self.full() && !self.hidden());
                self.capture_mask();
            }
            WM_AUDIODEV => _ = self.sound_tx.send(sound::Cmd::Renew),
            _ if m == microphone_message() && !tray::look_elsewhere() => {}
            _ if m == panel_message() => {
                if self.bar_on() {
                    self.bar_click(if w.0 == 1 && self.cfg.weather { Hit::Weather } else { Hit::Clock });
                }
            }
            _ if m == modes::message() => {
                let old = self.d.modes.clone();
                self.d.modes.read();
                if old != self.d.modes {
                    self.mode_changed();
                }
            }
            _ if m == tray_menu_message() => {
                // Another process of the same program may use the microphone.
                let name = traymenu::name_of(w.0 as u32);
                if let Some(icon) = tray::all().into_iter().find(|i| !name.is_empty() && tray::owner(i) == name) {
                    self.panel.close();
                    self.open_tray_menu(icon);
                }
            }
            _ if m == WM_TRAYICONS || m == microphone_message() => {
                self.d.tray = tray::icons(self.cfg.tray_glass);
                self.relayout();
                if self.panel.content == Content::Tray {
                    self.refit();
                }
            }
            WM_TRAYMENU => {
                let read = self.tray_slot.lock().unwrap().take();
                // Only for the icon clicked last.
                let read = read.filter(|r| self.tray_icon.as_ref().is_some_and(|i| (i.hwnd, i.uid) == (r.0.hwnd, r.0.uid)));
                if let (Some((icon, left, items)), true) = (read, self.bar_on()) {
                    // The icon may have moved meanwhile, or gone. One the island stands in for has its menu at the pointer.
                    let same = |t: &tray::Icon| (t.hwnd, t.uid) == (icon.hwnd, icon.uid);
                    let at = self.d.tray.iter().position(same).map(|i| self.anchor(Hit::Tray(i))).or_else(|| {
                        let mut p = POINT::default();
                        let _ = unsafe { GetCursorPos(&mut p) };
                        let a = self.panel.surface.area;
                        tray::all().iter().any(same).then_some((((p.x - a.left) as f32 / self.screen.s, self.top() + bar::LINE + 8.0), Dir::Down))
                    });
                    if let Some(at) = at {
                        let sk = self.d.sk;
                        let more = |mut items: Vec<Item>| {
                            if !icon.also.is_empty() {
                                items.push(Item::default());
                            }
                            for a in &icon.also {
                                let tip = a.tip.lines().next().unwrap_or("").trim();
                                let new = !tip.is_empty() && Some(tip) != icon.tip.lines().next().map(str::trim);
                                items.push(Item::new(0, if new { tip } else if sk { "Otvoriť druhú ikonku" } else { "Open the second icon" }, false));
                            }
                            items
                        };
                        match items {
                            Some(items) => self.popup(Win::Panel, at, more(items), Menu::Tray(icon, left)),
                            None => {
                                let name = icon.tip.lines().next().unwrap_or("").trim().to_string();
                                let mut items = vec![Item::new(1, if sk { "Otvoriť" } else { "Open" }, false), Item::new(2, if sk { "Pôvodné menu programu" } else { "The program's own menu" }, false)];
                                if !name.is_empty() {
                                    items.splice(0..0, [Item { off: true, ..Item::new(0, &name, false) }, Item::default()]);
                                }
                                self.popup(Win::Panel, at, more(items), Menu::Short(icon));
                            }
                        }
                    }
                }
            }
            WM_ICON => {
                self.icons.extend(self.icon_slot.lock().unwrap().drain(..));
                if self.d.player.as_ref().is_some_and(|p| p.icon.is_none()) {
                    self.take_media();
                }
                self.day_icons();
                self.mix_icons();
                self.panel.surface.dirty = true;
                self.dock.dirty = true;
                self.fan.surface.dirty = true;
            }
            WM_MOUSEWHEEL if win == Win::Panel && self.panel.content == Content::Vpn => {
                self.d.vpn.wheel((w.0 >> 16) as i16 > 0);
                self.panel.surface.dirty = true;
            }
            WM_MOUSEWHEEL if win == Win::Panel && self.panel.content == Content::Day => {
                let y = self.panel.pointer.1;
                if let Some(then) = self.d.day.wheel((w.0 >> 16) as i16 > 0, y) {
                    self.day_then(then);
                }
                self.panel.surface.dirty = true;
            }
            WM_NOTES => {
                let new = self.notes_slot.lock().unwrap().clone();
                if let agenda::Notes::Ready(n) = &new {
                    self.badges.notes(n.clone());
                    self.mark();
                }
                self.d.day.update_notes(new);
                self.day_icons();
                self.panel.surface.dirty = true;
                self.refit();
            }
            WM_DAYS => {
                let new = self.days_slot.lock().unwrap().clone();
                if self.d.day.update_days(new) && self.panel.open() && self.panel.content == Content::Calendars {
                    self.open_panel(self.panel_at, Content::Day);
                }
                self.panel.surface.dirty = true;
                self.refit();
            }
            WM_CHAR | WM_KEYDOWN => {
                if win == Win::Panel && self.vpn_before.is_some() {
                    self.vpn_key(m, w);
                }
            }
            WM_VPN => {
                let then = self.d.vpn.update(ultra_vpn::client::view());
                self.vpn_then(then);
                self.panel.surface.dirty = true;
                self.bar.dirty = true;
            }
            WM_STATUS => {
                self.d.status = self.status_slot.lock().unwrap().clone();
                self.wants.cover(&mut self.d.status, Instant::now());
                if let Some(c) = self.d.status.accent {
                    draw::set_accent(c);
                    self.dirty_all();
                }
                self.panel.surface.dirty = true;
                self.relayout();
                self.refit();
            }
            WM_DESKTOP => self.desktop_clicked(l),
            WM_MIXER => {
                // Windows may still tell what was before our own change; it is asked again soon.
                let ours = matches!(self.panel.held, Some(Act::AppVolume(_))) || self.mix_at.is_some_and(|t| t.elapsed() < Duration::from_millis(400));
                let new = self.mix_slot.lock().unwrap().clone();
                if !ours && new != self.d.mix {
                    self.d.mix = new;
                    self.mix_icons();
                    self.panel.surface.dirty = true;
                    self.refit();
                }
            }
            WM_BRIGHT => {
                if self.panel.held != Some(Act::Bright) && !self.shade.rising() {
                    self.d.bright = (w.0 != usize::MAX).then_some(shade::join(w.0 as f32 / 1000.0, self.d.bright));
                    self.panel.surface.dirty = true;
                    self.refit();
                }
            }
            WM_PEEK => {
                let new = std::mem::take(&mut *self.peek_slot.lock().unwrap());
                new.into_iter().for_each(|(h, sharp, dim)| self.tip.peeks.put(h, Some(sharp), dim));
                self.tip.surface.dirty = true;
            }
            WM_WEATHER => {
                if self.cfg.weather {
                    self.d.weather = Some(self.weather_slot.lock().unwrap().clone());
                    self.panel.surface.dirty = true;
                    self.relayout();
                }
            }
            WM_APPBAR if w.0 as u32 == ABN_FULLSCREENAPP => self.check_fullscreen(),
            WM_APPBAR => {}
            WM_STACK => self.restack(),
            WM_MEDIA => self.take_media(),
            WM_DISPLAYCHANGE | WM_DPICHANGED if win == Win::Bar => {
                self.screen_at = Some(Instant::now() + Duration::from_millis(400));
                self.check_fullscreen();
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED => {}
            _ if m == config::changed_message() => self.reload()?,
            _ if m == lend::message() => {
                if self.lend.tell(w.0, l.0) {
                    self.lent();
                }
            }
            _ if m == shell_message() => {
                self.badges.flash(l.0);
                self.mark();
            }
            WM_BADGE => self.mark(),
            _ if m == taskbar_created() => {
                // We send this message ourselves once, so look whether the taskbar is really a new one.
                let now = taskbar::real().map_or(0, |h| h.0 as isize);
                if now != 0 && now != self.real_taskbar {
                    self.desk.ask(deskmenu::Ask::Explorer);
                    self.taskbar_mode();
                    self.strips.iter_mut().for_each(|s| s.again());
                }
            }
            _ => match win {
                Win::Bar => self.bar_event(m, w),
                Win::Dock => self.dock_event(m, w)?,
                Win::Row => self.row_event(m),
                Win::Fan => self.fan_event(m),
                _ => self.pop_event(win, m),
            },
        }
        Ok(())
    }

    fn check_fullscreen(&mut self) {
        self.watched = Instant::now();
        let mut zones = [self.bar_in, self.dock_in].map(|h| {
            let mut r = RECT::default();
            let _ = unsafe { GetWindowRect(h, &mut r) };
            r
        });
        if self.cfg.place == Place::Dock && self.cfg.bar {
            // Side by side they are one thing.
            let mut both = RECT::default();
            let _ = unsafe { UnionRect(&mut both, &zones[0], &zones[1]) };
            zones = [both; 2];
        }
        let panel = self.panel.open() && self.panel.content.is_panel();
        let tip = self.tip.open() || self.fan.is_open() || !matches!(self.hold, Hold::None);
        let hold = if self.cfg.place == Place::Dock { [panel || tip; 2] } else { [panel, tip] };
        // The game's own mode, while it has one.
        let m = if self.screen_at.is_some() { Screen::read().m } else { self.screen.m };
        let room = [0, 1].map(|i| self.watch[i].check(m, zones[i], hold[i]));
        if self.cfg.fullscreen_hide {
            self.watch[0].leave(m);
        }
        if room != self.room {
            let was = (self.hidden(), self.bar_on(), self.dock_on());
            let full = self.full();
            self.room = room;
            if full != self.full() {
                log(if full { "full screen ends" } else { "full screen begins" });
                self.place_row();
            }
            if full && !self.full() {
                fullscreen::set_unseen(self.bar_in, None);
            }
            if was != (self.hidden(), self.bar_on(), self.dock_on()) {
                self.show_windows();
                self.dirty_all();
            }
            if full && !self.full() && self.cfg.glass {
                // Graphics made just now would hold up the program that is still changing its size.
                // Until then the glass shows what was there before.
                self.style_at = Some(Instant::now() + CALM);
            } else if was.0 != self.hidden() || full != self.full() {
                self.apply_style();
            }
            if !self.room.contains(&State::Called) {
                self.pace.report();
            }
        }
    }

    /// Notes a window in front that is about as large as the screen, but does not count as full screen: when
    /// the dock lies over a game, this says why.
    fn note_large(&mut self) {
        let (h, m, mut r) = (unsafe { GetForegroundWindow() }, self.screen.m, RECT::default());
        if self.full() || unsafe { GetWindowRect(h, &mut r) }.is_err() || width(r) * 10 < width(m) * 9 || height(r) * 10 < height(m) * 9 {
            return;
        }
        let style = unsafe { GetWindowLongW(h, GWL_STYLE) } as u32;
        // Those with a title bar are ordinary ones.
        if style & WS_CAPTION.0 == WS_CAPTION.0 || self.large == (h.0 as isize, r) {
            return;
        }
        self.large = (h.0 as isize, r);
        log(&format!("large, but not full screen: {} {}, {r:?}, style {style:x}", apps::program(h.0 as isize), class(h)));
    }

    /// Looks once a second whether what should be on the desktop really is.
    fn keep_shown(&mut self) {
        let on = [self.bar_on(), self.dock_on()];
        let lost = (0..2).any(|n| {
            let (h, show) = [(self.bar.hwnd, &self.bar_show), (self.dock.hwnd, &self.dock_show)][n];
            on[n] && !self.slides(n) && !self.slide[n].active() && (!self.up[n] || show.to < 1.0 || !unsafe { IsWindowVisible(h) }.as_bool())
        });
        if lost {
            log("a part was missing and is shown again");
            self.show_windows();
            self.dirty_all();
        }
    }

    /// A game in full screen changes the display mode and changes it back. Rebuilding everything
    /// for that would disturb both switches, so only a mode that stays counts.
    fn new_screen(&mut self, now: Instant) -> Result<()> {
        let new = Screen::read();
        if new == self.screen {
            self.screen_at = None;
            if !self.strips_hold() {
                self.strips.iter_mut().for_each(|s| s.again());
            }
        } else if self.full() {
            self.screen_at = Some(now + Duration::from_millis(500));
        } else {
            self.screen_at = None;
            log(&format!("screen {:?}, scale {}", new.m, new.s));
            self.end_slides();
            self.screen = new;
            self.bar_show = Spring::at(0.0);
            self.dock_show = Spring::at(0.0);
            self.arrange_all()?;
            self.apply_style();
        }
        Ok(())
    }
    /// New and maximized windows end above (beside) the dock.
    fn keep_off(&mut self, h: isize, new: bool) {
        if !(self.cfg.dock && self.cfg.block) || self.full() || block::animated() {
            return;
        }
        // One that does not obey is not asked again and again.
        let go = self.kept.0 != h || self.kept.1 < 3;
        let covers = block::keep_off(HWND(h as _), self.dock_strip(), self.cfg.edge, self.free(), self.screen.m, new, go);
        self.kept = if covers { (h, if self.kept.0 == h { self.kept.1 + 1 } else { 1 }) } else { (0, 0) };
    }
    fn look_at_new(&mut self, now: Instant) {
        let all: HashSet<isize> = self.apps.list.iter().flat_map(|a| a.windows.iter().copied()).collect();
        if let Some(seen) = &self.seen {
            for h in all.difference(seen) {
                // Some take their place only after a moment. The window look has the first word
                // about those that open maximized.
                self.fresh.extend([250, 1000].map(|ms| (now + Duration::from_millis(ms), *h)));
            }
        }
        self.seen = Some(all);
    }
    /// Explorer sometimes gives the room of our strips back to the windows.
    fn check_strips(&mut self) {
        if self.full() || self.strips_hold() {
            if self.forgot >= 2 && !self.full() {
                log("our strips are free again");
            }
            self.forgot = 0;
            return;
        }
        self.forgot += 1;
        if [2, 5, 20, 120].contains(&self.forgot) {
            log(&format!("Windows does not keep our strips free, asked again: {:?}", block::work(self.screen.m)));
            self.strips.iter_mut().for_each(|s| s.anew());
        }
    }

    /// Whether Windows still keeps other windows out of our strips.
    fn strips_hold(&self) -> bool {
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = unsafe { GetMonitorInfoW(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), &mut mi) };
        let mut r = RECT::default();
        self.strips.iter().filter_map(|s| s.rect()).all(|s| !unsafe { IntersectRect(&mut r, &s, &mi.rcWork) }.as_bool())
    }

    fn window_event(&mut self, e: u32, h: isize) {
        let now = Instant::now();
        let hwnd = HWND(h as _);
        match e {
            EVENT_OBJECT_LOCATIONCHANGE => {
                if self.island.is_some_and(|i| i.0 == h) {
                    self.relayout();
                }
                return;
            }
            EVENT_SYSTEM_MOVESIZESTART if self.cfg.block && !self.full() => {
                let free = self.free();
                block::begin(hwnd, free, self.screen.m);
                if block::moving().is_some() {
                    if snapbar::pause() {
                        self.paused = Some(now);
                    }
                    self.edges.prepare(free, self.screen.m, self.cfg.edge);
                }
                return;
            }
            EVENT_SYSTEM_MOVESIZEEND => {
                self.bar_back = Some(now + Duration::from_millis(600));
                if self.paused.take().is_some() {
                    snapbar::resume();
                }
                // Esc ends it as well, with the button still down and the window back in its place.
                let to = self.edges.drop().filter(|_| !block::dragging());
                block::end();
                if let Some(side) = to {
                    self.recent.retain(|r| *r != h);
                    self.recent.insert(0, h);
                    self.edges.put(hwnd, side);
                    return;
                }
                // After Windows has finished snapping.
                self.push_at = Some((now + Duration::from_millis(180), h));
                return;
            }
            // Win+A and whatever else opens them, except where our panel could not be seen.
            EVENT_SYSTEM_FOREGROUND if self.cfg.own_panel && self.bar_on() && !self.full() && class(hwnd) == "ControlCenterWindow" => {
                self.quick.get_or_insert((now, false));
                return;
            }
            EVENT_OBJECT_SHOW | EVENT_OBJECT_UNCLOAKED if block::moving().is_some() => {
                // Says how the layouts still get on the screen, should they.
                let c = class(hwnd);
                if self.cfg.block && snapbar::is_bar(&c) {
                    snapbar::send_away(hwnd);
                }
                if !self.came.contains(&c) && self.came.len() < 20 && !c.starts_with("Ultra") {
                    log(&format!("came up during a drag: {c}"));
                    self.came.push(c);
                }
            }
            EVENT_SYSTEM_FOREGROUND => {
                self.recent.retain(|r| *r != h);
                self.recent.insert(0, h);
                self.recent.truncate(64);
                if self.panel.open() && self.panel.content == Content::Tray {
                    self.panel.close();
                }
                self.check_fullscreen();
                self.take_front();
                if let Some(l) = status::language() {
                    self.set_lang(Some(l));
                }
                self.push_at = Some((now + Duration::from_millis(250), h));
                self.refresh_at = Some(now);
                return;
            }
            _ => {}
        }
        if h == self.real_taskbar && self.cfg.dock && self.cfg.hide_taskbar {
            taskbar::keep_hidden();
        }
        self.refresh_at.get_or_insert(now + Duration::from_millis(90));
    }

    fn set_lang(&mut self, l: Option<String>) {
        // With a single layout there is nothing to tell.
        let l = l.filter(|_| status::layouts() > 1);
        if l != self.d.lang {
            self.d.lang = l;
            self.relayout();
        }
    }

    // --- animation

    /// Advances everything and draws what changed. Returns how long the loop may sleep.
    fn tick(&mut self) -> Result<Duration> {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.05);
        self.last = now;
        let mut wait = Duration::from_secs(1);
        let due = |t: Instant| t.saturating_duration_since(now);

        let (date, time) = date_time(&self.cfg.date);
        if date != self.d.date || time != self.d.time {
            (self.d.date, self.d.time) = (date, time);
            self.relayout();
        }
        if (now - self.slow).as_secs_f32() >= 1.0 {
            self.slow = now;
            if let l @ Some(_) = status::language() {
                self.set_lang(l);
            }
            let b = status::battery();
            if b != self.d.battery {
                self.d.battery = b;
                self.relayout();
            }
            if self.cfg.dock && self.cfg.hide_taskbar {
                taskbar::keep_hidden();
            }
            self.check_fullscreen();
            if self.lend.check() {
                self.lent();
            }
            self.game = self.d.bright.is_some_and(|v| v < shade::LOW) && shade::game();
            self.keep_shown();
            self.note_large();
            self.check_strips();
            self.mark();
            let front = unsafe { GetForegroundWindow() }.0 as isize;
            if !self.fresh.iter().any(|f| f.1 == front) {
                self.keep_off(front, false);
            }
            appmenu::keep(self.cfg.bar && self.cfg.app_menu);
            if self.wide.0 != self.wide.1 && !(cfg!(feature = "shots") && std::env::var_os("ULTRA_WIDE").is_some()) {
                self.arrange_all()?;
                self.apply_style();
            }
            if tray::look_elsewhere() {
                self.d.tray = tray::icons(self.cfg.tray_glass);
                self.relayout();
            }
            self.follow_island();
            // Should a movement have gone unnoticed.
            if self.cfg.bar && self.cfg.place != Place::Dock && (self.island_ends() != self.beside || self.d.open && self.app_menu_end() != self.menu_end) {
                self.relayout();
            }
        }
        if self.refresh_at.is_some_and(|t| t <= now) {
            self.refresh_at = None;
            watch::at("windows", 0);
            self.refresh_apps();
            self.look_at_new(now);
            // Windows that were minimized when the dock moved, now that they are back.
            let (old, late) = std::mem::take(&mut self.room_later);
            self.room_later = (old, late.into_iter().filter(|h| !self.give_room(*h, old)).collect());
            watch::at("tick", 1);
        }
        let news = self.follow.look(now);
        if self.full() || news.is_some() {
            if news == Some(true) || self.watched.elapsed() >= fullscreen::POLL {
                self.check_fullscreen();
            }
            wait = wait.min(fullscreen::POLL);
        }
        if let Some(t) = self.style_at {
            if t <= now {
                self.apply_style();
            } else {
                wait = wait.min(due(t));
            }
        }
        if self.full() || self.slide.iter().any(|s| s.active()) {
            self.step_slides(now)?;
            for w in self.slide.iter().filter_map(|s| s.wait(now)) {
                wait = wait.min(w);
            }
            if self.proof.iter().any(|p| matches!(p, Proof::Open { since: Some(_), .. })) {
                wait = wait.min(Duration::from_millis(8));
            }
        }
        if self.screen_at.is_some_and(|t| t <= now) {
            self.new_screen(now)?;
        }
        if let Some((t, sent)) = self.quick.filter(|q| q.0 <= now) {
            let held = unsafe { GetAsyncKeyState(VK_LWIN.0 as i32) < 0 || GetAsyncKeyState(VK_RWIN.0 as i32) < 0 };
            self.quick = if sent {
                if self.panel.open() && self.panel.content.is_panel() { self.panel.close() } else { self.open_panel(Hit::Control, Content::Control) }
                None
            } else if held && now - t < Duration::from_secs(2) {
                // Esc together with the Windows key would mean something else.
                wait = wait.min(Duration::from_millis(10));
                Some((t, false))
            } else {
                tray::keys(&[VK_ESCAPE]);
                Some((now + Duration::from_millis(90), true))
            };
        }
        if let Some(r) = self.room_for {
            self.clear_dock(now);
            wait = wait.min(due(self.room_for.map_or(r.1, |r| r.1)));
        }
        if self.fresh.iter().any(|f| f.0 <= now) {
            let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.fresh).into_iter().partition(|f| f.0 <= now);
            // Only the second look is meant for maximized ones.
            for (_, h) in due {
                if later.iter().any(|l| l.1 == h) && unsafe { IsZoomed(HWND(h as _)) }.as_bool() {
                    continue;
                }
                self.keep_off(h, true);
            }
            self.fresh = later;
        }
        if let Some((_, h)) = self.push_at.filter(|p| p.0 <= now) {
            self.push_at = None;
            if block::animated() {
                self.push_at = Some((now + Duration::from_millis(100), h));
            } else if self.cfg.block && !self.full() {
                block::push_out(HWND(h as _), self.free(), self.screen.m);
            }
        }
        if let Some(t) = &mut self.paused {
            // In case the end of the drag goes unreported.
            if block::dragging() {
                *t = now;
            } else if now - *t > Duration::from_secs(1) {
                self.paused = None;
                snapbar::resume();
            }
            wait = wait.min(Duration::from_millis(200));
        }
        if let Some(t) = self.bar_back {
            // Explorer has put it away by then.
            if t <= now && block::moving().is_none() {
                self.bar_back = None;
                snapbar::come_back();
            }
            wait = wait.min(Duration::from_millis(100));
        }
        if block::check() {
            wait = wait.min(Duration::from_millis(40));
            if self.edges.follow(now, self.screen.s)? {
                snapbar::keep_away();
                wait = wait.min(Duration::from_millis(12));
            }
        }
        if let Some(t) = self.exposed {
            if snap::tool_in_front() {
                self.exposed = Some(now + Duration::from_millis(1500));
            } else if t <= now {
                self.apply_style();
            }
            wait = wait.min(Duration::from_millis(150));
        }

        if let Some(w) = self.aim_zoom() {
            wait = wait.min(w + Duration::from_millis(1));
        }
        // The name comes after a moment, the preview after a longer rest.
        if self.tip.open() && !matches!(self.tip.content, Content::Label(_)) {
            // The live pictures are windows of their own, so leaving ours says nothing.
            let mut p = POINT::default();
            let _ = unsafe { GetCursorPos(&mut p) };
            let inside = self.tip.holds(p, 3.0);
            if self.tip.inside && !inside {
                self.left_at = Some(now);
            }
            self.tip.inside = inside;
            wait = wait.min(Duration::from_millis(40));
        }
        if self.tip.is_menu() {
            // Stays until something is chosen or clicked elsewhere, see below.
        } else if let (Some((_, since)), Some(i)) = (self.over.clone().filter(|_| !self.tip.inside && !self.still_clicked()), self.over_index()) {
            let t = (now - since).as_secs_f32();
            let preview = self.cfg.preview && self.has_windows(i);
            let shown = self.tip.open() && matches!(self.tip.content, Content::Preview(..));
            if !self.tip.open() && t >= 0.09 {
                self.show_name();
            }
            if preview && !shown {
                if t >= 0.6 { self.show_preview() } else { wait = wait.min(Duration::from_millis(16)) }
            } else if !self.tip.open() {
                wait = wait.min(Duration::from_millis(16));
            }
        } else if self.tip.open() && !self.over_dock && !self.tip.inside {
            let grace = if matches!(self.tip.content, Content::Label(_)) { 0.05 } else { 0.3 };
            if self.left_at.is_none_or(|t| (now - t).as_secs_f32() >= grace) { self.tip.close() } else { wait = wait.min(Duration::from_millis(20)) }
        }
        if let Some(since) = self.bar_since {
            if (now - since).as_secs_f32() >= 0.45 {
                self.bar_since = None;
                if !self.panel.open() {
                    self.show_bar_label();
                }
            } else {
                wait = wait.min(Duration::from_millis(30));
            }
        }
        self.mix_care();
        if let Some(d) = self.day_care() {
            wait = wait.min(d);
        }
        if let Some(d) = self.vpn_care() {
            wait = wait.min(d);
        }
        if self.tip.is_menu() || self.fan.is_open() || self.panel.open() && self.panel.content.is_panel() {
            // Our windows never get the focus, so a click elsewhere has to be looked for.
            let [left, right, escape] = pressed();
            let mut p = POINT::default();
            let _ = unsafe { GetCursorPos(&mut p) };
            let at = unsafe { WindowFromPoint(p) };
            if escape || (left || right) && !self.panel.holding() && ( at != self.panel.input && at != self.side.input && at != self.tip.input && at != self.bar_in) {
                self.shut = Some(now);
                self.panel.close();
                if at != self.fan.input && at != self.dock_in || escape {
                    self.fan.close();
                }
                if self.tip.is_menu() {
                    self.tip.close();
                }
            }
            wait = wait.min(Duration::from_millis(50));
        }

        if self.menu.as_ref().is_some_and(|m| !if m.win == Win::Tip { self.tip.is_menu() } else { self.panel.is_menu() }) {
            self.menu = None;
        }
        if let Some(w) = self.submenu(now) {
            wait = wait.min(w);
        }
        if let Some(v) = self.shade.climb(now) {
            self.set_bright(v);
        }
        if let Some(w) = self.shade.step(self.d.bright, self.screen.m, self.game, self.reduced, dt, now) {
            wait = wait.min(w);
        }
        if let Some(w) = self.desk.tick(now, &self.d) {
            wait = wait.min(w);
        }
        if let Some(w) = self.moved.take() {
            self.point(w);
        }
        if let Some(c) = self.wants.step(now) {
            let _ = self.status_tx.send(c);
        } else if self.wants.late(now) {
            self.d.status = self.status_slot.lock().unwrap().clone();
            self.wants.cover(&mut self.d.status, now);
            self.dirty_all();
        }
        if let Some(w) = self.wants.wait(now) {
            wait = wait.min(w);
        }
        if let Some(w) = self.awake_care(now) {
            wait = wait.min(w);
        }
        if let Some(w) = self.mode_care() {
            wait = wait.min(w);
        }
        self.watch_desktop();
        if let Some(w) = self.reveal_care(now) {
            wait = wait.min(w);
        }
        self.away.guest = self.lend.guest();
        self.away.step(now);
        if let Some(w) = self.away.wait(now) {
            wait = wait.min(w);
        }

        for s in [&mut self.bar, &mut self.dock, &mut self.tip.surface, &mut self.panel.surface, &mut self.side.surface, &mut self.desk.menu.surface, &mut self.desk.side.surface] {
            if let Some(w) = s.settle() {
                wait = wait.min(w);
            }
        }
        let mut moving = [false; 7];
        let r = self.reduced;
        let go = |s: &mut Spring, k: f32, d: f32, eps: f32| {
            if r {
                let m = s.x != s.to;
                *s = Spring::at(s.to);
                m
            } else {
                s.step(dt, k, d, eps)
            }
        };
        // Slower with tray icons on their way, so they can be seen to go one by one.
        // Out of the island's way at once, back at leisure.
        let line = self.cfg.place != Place::Dock;
        let (k, damp) = if self.fold.is_some() { (150.0, 23.0) } else if line && self.bar_x.to > self.bar_x.x { (1100.0, 66.0) } else { (300.0, 28.0) };
        moving[0] |= go(&mut self.bar_x, k, damp, 0.05);
        moving[0] |= go(&mut self.bar_len, k, damp, 0.05);
        if self.bar_len.x == self.bar_len.to {
            self.fold = None;
        }
        if let Some(t) = &mut self.tail {
            let (k, damp) = if t.end.to < t.end.x { (1100.0, 66.0) } else { (300.0, 28.0) };
            moving[0] |= go(&mut t.end, k, damp, 0.05);
            moving[0] |= go(&mut t.len, k, damp, 0.05);
            moving[0] |= go(&mut t.show, 330.0, 30.0, 0.003);
            if t.show.x == 0.0 && t.show.to == 0.0 {
                self.tail = None;
            }
        }
        moving[0] |= go(&mut self.bar_show, 210.0, 21.0, 0.002);
        self.vpn_lit.to = (self.d.vpn_name().is_some() && !self.d.vpn.joining()) as u8 as f32;
        moving[0] |= go(&mut self.vpn_lit, 190.0, 22.0, 0.004);
        self.d.vpn_lit = self.vpn_lit.x;
        moving[0] |= go(&mut self.bar.light, 120.0, 22.0, 0.004);
        if let Some((_, s)) = &mut self.hot {
            moving[0] |= go(s, 420.0, 38.0, 0.01);
        }
        moving[1] |= go(&mut self.dock_len, 300.0, 27.0, 0.05);
        moving[1] |= go(&mut self.dock_mid, k, damp - 1.0, 0.05);
        moving[1] |= go(&mut self.dock_show, 210.0, 21.0, 0.002);
        // Quickly out of the way, and back once the glass has become small again.
        let (k, damp) = if self.lend.away.to > 0.0 { (520.0, 46.0) } else { (150.0, 25.0) };
        moving[1] |= go(&mut self.lend.away, k, damp, 0.004);
        moving[1] |= go(&mut self.dock.light, 120.0, 22.0, 0.004);
        self.started.retain(|_, t| (now - *t).as_secs_f32() < 9.0);
        for c in &mut self.cells {
            moving[1] |= go(&mut c.grow, 280.0, 24.0, 0.003);
            moving[1] |= go(&mut c.at, 330.0, 29.0, 0.05);
            moving[1] |= go(&mut c.press, 700.0, 26.0, 0.004);
            // A little too large before it settles.
            moving[1] |= go(&mut c.pop, 420.0, 24.0, 0.004);
            if self.icons.contains_key(&c.icon) {
                c.swap.to = 1.0;
            }
            moving[1] |= go(&mut c.swap, 190.0, 24.0, 0.004);
            // Lands with a trace of a swing, goes back without one.
            moving[1] |= if c.mag.to > 0.0 { go(&mut c.mag, 340.0, 27.0, 0.003) } else { go(&mut c.mag, 260.0, 31.0, 0.003) };
            if let Some(t) = self.started.get(&c.key).filter(|_| !r) {
                // On the way down to its place from wherever it is when the window comes.
                c.hop = Spring { x: hop((now - *t).as_secs_f32()), v: 0.0, to: 0.0 };
                moving[1] = true;
            } else {
                moving[1] |= go(&mut c.hop, 500.0, 40.0, 0.004);
            }
        }
        let gone = self.cells.len();
        let stays = |c: &Cell| c.grow.to > 0.0 || c.grow.x > 0.02;
        if let Hold::Cell { i, .. } = &mut self.hold {
            *i -= self.cells.iter().take(*i).filter(|c| !stays(c)).count();
        }
        self.cells.retain(stays);
        moving[1] |= gone != self.cells.len();
        moving[2] = self.tip.step(dt, r, self.cfg.glass && self.exposed.is_none(), &self.d);
        moving[3] = self.d.vpn.step(dt, r);
        moving[3] |= self.d.day.step(dt, r);
        moving[3] |= self.panel.step(dt, r, self.cfg.glass, &self.d);
        moving[4] = self.side.step(dt, r, self.cfg.glass, &self.d);
        moving[5] = self.desk.menu.step(dt, r, self.cfg.glass, &self.d);
        moving[6] = self.desk.side.step(dt, r, self.cfg.glass, &self.d);
        let fan = self.fan.step(dt, r);
        if self.fan.visible() || fan {
            // The dock moves with it, so that one waits for the display.
            if let Err(e) = self.fan.draw(&self.icons, self.cfg.glass as u8 as f32, true) {
                log(&format!("downloads: {e}"));
                self.fan.close();
            }
        }
        self.capture_mask();
        let mut out = [self.bar_on(), self.dock_on()];
        self.panel.show_window(out[0]);
        self.side.show_window(out[0]);
        self.desk.menu.show_window(true);
        self.desk.side.show_window(true);
        self.tip.show_window(out[1]);
        for (n, (h, show)) in [(self.bar.hwnd, self.bar_show.x), (self.dock.hwnd, self.dock_show.x)].into_iter().enumerate() {
            out[n] |= self.up[n] && show > 0.01;
            if self.slide[n].active() {
                out[n] = self.up[n];
                continue;
            }
            if self.up[n] && !out[n] {
                self.up[n] = false;
                let _ = unsafe { ShowWindow(h, SW_HIDE) };
            }
        }

        let on = [out[0], out[1], self.dock_on() && (self.tip.visible() || moving[2]), self.bar_on() && (self.panel.visible() || moving[3]), self.bar_on() && (self.side.visible() || moving[4]), self.desk.menu.visible() || moving[5], self.desk.side.visible() || moving[6]];
        let dirty = [self.bar.dirty, self.dock.dirty, self.tip.surface.dirty, self.panel.surface.dirty, self.side.surface.dirty, self.desk.menu.surface.dirty, self.desk.side.surface.dirty];
        let mut draw: Vec<usize> = (0..7).filter(|i| on[*i] && (moving[*i] || dirty[*i])).collect();
        // Magnification moves the bubble beside the dock as well.
        if draw.contains(&1) && self.cfg.place == Place::Dock && on[0] && !draw.contains(&0) {
            draw.push(0);
        }
        self.place_inputs();
        lend::rests(self.resting());
        if moving[1] || self.dock.dirty {
            self.note_icons();
        }
        for (n, i) in draw.iter().enumerate() {
            // Only the last one waits for the display.
            watch::drew(*i);
            watch::at("picture", *i as u32);
            if let Err(e) = self.draw(*i, n + 1 == draw.len()) {
                log(&format!("render {i}: {e}, restarting graphics"));
                self.end_slides();
                std::thread::sleep(Duration::from_millis(300));
                for s in [&mut self.bar, &mut self.dock, &mut self.tip.surface, &mut self.panel.surface, &mut self.side.surface, &mut self.desk.menu.surface, &mut self.desk.side.surface] {
                    if s.ink.is_some() {
                        s.build()?;
                    }
                }
                self.apply_style();
                return Ok(Duration::ZERO);
            }
            match i {
                0 => self.bar.dirty = false,
                1 => self.dock.dirty = false,
                2 => self.tip.surface.dirty = false,
                3 => self.panel.surface.dirty = false,
                5 => self.desk.menu.surface.dirty = false,
                6 => self.desk.side.surface.dirty = false,
                _ => self.side.surface.dirty = false,
            }
        }
        if !self.counts && !self.full() {
            self.counts = [&self.bar, &self.dock].iter().any(|s| s.ink.as_ref().and_then(|i| i.g.shown()).is_some_and(|c| c.0 > 0));
        }
        let mut busy = (0..7).any(|i| on[i] && moving[i]);
        busy |= self.edges.step(dt, r) || fan;
        if self.room.contains(&State::Called) {
            let shown = self.dock.ink.as_ref().and_then(|i| i.g.shown());
            self.pace.frame(moving[1], shown);
        }
        if busy {
            return Ok(Duration::from_millis(4).saturating_sub(now.elapsed()));
        }
        for t in [self.refresh_at, self.screen_at, self.room_for.map(|r| r.1), self.quick.filter(|q| q.1).map(|q| q.0), self.push_at.map(|p| p.0), self.fresh.iter().map(|f| f.0).min()].into_iter().flatten() {
            wait = wait.min(due(t) + Duration::from_millis(1));
        }
        Ok(wait)
    }

    /// The invisible windows that take the mouse are exactly as large as what is drawn.
    fn place_inputs(&self) {
        #[cfg(feature = "shots")]
        if std::env::var_os("ULTRA_NO_INPUT").is_some() {
            // Without a compositor these windows are opaque and would hide the picture.
            return;
        }
        let s = self.screen.s;
        let put = |h: HWND, a: RECT, r: [f32; 4]| unsafe {
            let new = RECT { left: a.left + (r[0] * s) as i32, top: a.top + (r[1] * s) as i32, right: a.left + ((r[0] + r[2]) * s) as i32, bottom: a.top + ((r[1] + r[3]) * s) as i32 };
            let mut old = RECT::default();
            let _ = GetWindowRect(h, &mut old);
            if old != new {
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), new.left, new.top, width(new), height(new), SWP_NOACTIVATE);
            }
        };
        if self.cfg.bar {
            let mut r = self.bar_rect(self.bar_place(), self.bar_len.x);
            if self.inside() && !self.vertical() {
                // Into the corner of the screen.
                r[2] += EDGE;
            }
            if self.form() == Form::Line {
                // Up to the edge of the screen, so the pointer need not be aimed.
                r = [r[0], 0.0, r[2], r[1] + r[3]];
            }
            let tail = self.tail.as_ref().filter(|t| t.show.to > 0.0).map(|t| t.rect(0.0));
            let mut cut = None;
            if let Some(t) = tail {
                // One window for both pieces, with a hole for the island.
                let px = |d: f32| (d * s) as i32;
                cut = Some([0, px(t[2]), px(r[0] - t[0]), px(r[0] + r[2] - t[0]), px(r[3]), 0]);
                r = [t[0], 0.0, r[0] + r[2] - t[0], r[3]];
            }
            put(self.bar_in, self.bar.area, r);
            if cut != self.cut.get() {
                self.cut.set(cut);
                unsafe {
                    let hole = cut.map(|c| {
                        let (a, b) = (CreateRectRgn(c[0], 0, c[1], c[4]), CreateRectRgn(c[2], 0, c[3], c[4]));
                        CombineRgn(Some(a), Some(a), Some(b), RGN_OR);
                        let _ = DeleteObject(b.into());
                        a
                    });
                    // Windows owns the region from now on.
                    SetWindowRgn(self.bar_in, hole, false);
                }
            }
        }
        if self.cfg.dock {
            let l = self.lens();
            let st = self.stand();
            let far = if self.over_dock && self.cfg.zoom && (!self.cfg.full || self.over.is_some()) { st.gap + st.pad + self.size * (1.0 + dock::GROW) + 4.0 } else { st.gap + st.thick() };
            let (from, to) = match st.full {
                // Up to the bar, which has a window of its own.
                Some(all) => (-st.mid, if self.inside() && self.cfg.bar { self.bar_x.x } else { all } - st.mid),
                None => (l.from, l.to),
            };
            put(self.dock_in, self.dock.area, if self.lend.out() { [0.0; 4] } else { st.rect(from, to, 0.0, far) });
        }
    }

    /// Start of the bar, pushed along by a magnified dock.
    fn bar_place(&self) -> f32 {
        if self.cfg.place == Place::Dock && self.cfg.dock && !self.cfg.full {
            self.bar_x.x + (self.lens().to - self.dock_len.x / 2.0)
        } else {
            self.bar_x.x
        }
    }

    /// Pushed out over its edge of the screen, all the way at 0.
    fn slid_in(&self, show: f32) -> draw::View {
        let d = (1.0 - show) * (self.size + self.pad() * 2.0 + 6.0);
        match self.cfg.edge {
            Edge::Bottom => draw::View { k: 1.0, x: 0.0, y: d },
            Edge::Left => draw::View { k: 1.0, x: -d, y: 0.0 },
            Edge::Right => draw::View { k: 1.0, x: d, y: 0.0 },
        }
    }

    fn draw(&self, i: usize, sync: bool) -> Result<()> {
        let glass = self.cfg.glass as u8 as f32;
        match i {
            0 => {
                let form = self.form();
                let k = 0.6 + 0.4 * self.bar_show.x;
                let r = self.bar_rect(self.bar_place(), self.bar_len.x);
                // Comes in from its own edge of the screen.
                let from = match (form, self.cfg.edge) {
                    (Form::Line, _) => (r[0] + r[2] / 2.0, 0.0),
                    (_, Edge::Bottom) => (r[0] + r[2] / 2.0, r[1] + r[3] + 8.0),
                    (_, Edge::Left) => (0.0, r[1] + r[3] / 2.0),
                    _ => (r[0] + r[2] + 8.0, r[1] + r[3] / 2.0),
                };
                let v = if self.inside() { self.slid_in(self.bar_show.x) } else { draw::View::around(k, from) };
                let k = v.k;
                let shape = Shape { rect: [v.x + r[0] * k, v.y + r[1] * k, r[2] * k, r[3] * k], r: if form == Form::Line { bar::LINE / 2.0 } else { 20.0 } * k, attached: self.cfg.attached && form == Form::Line, alpha: self.bar_show.x, tint: 0.35 };
                // While the length changes, everything stays put at the end that does not move.
                let right = self.cfg.place == Place::Corner || self.inside() && !self.vertical();
                let slip = if right { self.bar_len.x - self.bar_len.to } else { 0.0 };
                let at = if self.vertical() && form != Form::Line { (r[0], r[1]) } else { (r[0] + slip, r[1]) };
                let folding = match &self.fold {
                    Some((closed, open)) => {
                        let column = matches!(form, Form::Column(_));
                        let len = |l: &Layout| if column { l.size.1 } else { l.size.0 };
                        let (a, b) = (len(closed), len(open));
                        let p = if b > a { (self.bar_len.x - a) / (b - a) } else { self.d.open as u8 as f32 };
                        let (l, out) = bar::folding(closed, open, p, self.bar_len.x, right, column);
                        (Some(l), out)
                    }
                    None => (None, vec![]),
                };
                let at = if self.fold.is_some() { (r[0], r[1]) } else { at };
                let hot = self.hot.map(|h| (h.0, h.1.x));
                let main = |ink: &draw::Ink, light: f32| {
                    ink.view(v);
                    let (l, out) = &folding;
                    bar::draw(&self.bar, ink, &self.d, l.as_ref().unwrap_or(&self.layout), out, form, at, hot, light, 1.0);
                };
                // In a dock as wide as the screen it has no glass of its own.
                let shape = if self.inside() { Shape { rect: [-900.0, -900.0, 2.0, 2.0], ..shape } } else { shape };
                let Some(t) = &self.tail else { return self.bar.frame(shape, glass, sync, main) };
                // Two pieces, with the island between them.
                let show = t.show.x.max(0.0);
                let tr = t.rect(self.top());
                let tv = draw::View::around((0.7 + 0.3 * t.show.x) * k, (tr[0] + tr[2], tr[1] + tr[3] / 2.0));
                let up = if self.cfg.attached { 40.0 } else { 0.0 };
                let tile = |r: [f32; 4], alpha: f32| surface::Tile { rect: [r[0], r[1] - up, r[2], r[3] + up], r: bar::LINE / 2.0, fill: 0.0, alpha, glow: 0.0 };
                let list = [tile(shape.rect, self.bar_show.x), tile([tv.x + tr[0] * tv.k, tv.y + tr[1] * tv.k, tr[2] * tv.k, tr[3] * tv.k], show * self.bar_show.x)];
                // No blur around them.
                let none = Shape { rect: [-900.0, -900.0, 2.0, 2.0], alpha: 1.0, ..shape };
                self.bar.frame_tiles(none, glass, 0.0, &list, sync, |ink, light| {
                    main(ink, light);
                    ink.view(tv);
                    bar::draw(&self.bar, ink, &self.d, &t.layout, &[], form, (tr[0] + t.len.x - t.len.to, tr[1]), hot, light, show.min(1.0));
                })
            }
            1 => {
                let lens = self.lens();
                let stand = self.stand();
                let r = stand.glass(&lens);
                let k = 0.6 + 0.4 * self.dock_show.x;
                let from = match self.cfg.edge {
                    Edge::Bottom => (r[0] + r[2] / 2.0, stand.depth),
                    Edge::Left => (0.0, r[1] + r[3] / 2.0),
                    Edge::Right => (stand.depth, r[1] + r[3] / 2.0),
                };
                // One as long as the edge slides in instead of growing.
                let v = if self.cfg.full { self.slid_in(self.dock_show.x) } else { draw::View::around(k, from) };
                let k = v.k;
                let shape = Shape { rect: [v.x + r[0] * k, v.y + r[1] * k, r[2] * k, r[3] * k], r: self.round() * k, attached: false, alpha: self.dock_show.x, tint: 0.0 };
                let more = dock::bulge(&self.cells, &lens, &stand).filter(|_| self.cfg.curve && !self.lend.bare);
                let more = more.map(|b| ([v.x + b.rect[0] * k, v.y + b.rect[1] * k, b.rect[2] * k, b.rect[3] * k], b.r * k, b.blend * k));
                // The gallery draws the glass just now.
                let shape = if self.lend.bare { Shape { rect: [-900.0, -900.0, 2.0, 2.0], ..shape } } else { shape };
                let gone = self.lend.away.x.clamp(0.0, 1.0);
                let v = draw::View::around(1.0 - 0.1 * gone, (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0)).within(v);
                let drag = match self.hold {
                    Hold::Cell { i, moved: true, .. } => Some((i, self.pointer)),
                    _ => None,
                };
                self.dock.frame_with(shape, more, glass, sync, |ink, light| {
                    ink.view(v);
                    dock::draw(&self.dock, ink, &dock::Scene { cells: &self.cells, lens: &lens, stand, icons: &self.icons, drag, alpha: 1.0 - gone }, light);
                })
            }
            2 => self.tip.draw(&self.d, glass, sync),
            3 => self.panel.draw(&self.d, glass, sync),
            5 => self.desk.menu.draw(&self.d, glass, sync),
            6 => self.desk.side.draw(&self.d, glass, sync),
            _ => self.side.draw(&self.d, glass, sync),
        }
    }
}

/// Whether a part that came out over a program in full screen can be seen there.
#[derive(Clone, Copy, Default)]
enum Proof {
    #[default]
    Done,
    /// Count of pictures on screen before it came out, and since when it should be visible.
    Open { before: u32, since: Option<Instant> },
}

/// How smoothly we move over a program in full screen, for the log.
#[derive(Default)]
struct Pace {
    last: Option<Instant>,
    n: u32,
    sum: f32,
    worst: f32,
    /// Last picture on screen and its refresh; then pictures, refreshes and the longest standstill.
    seen: Option<(u32, u32)>,
    shown: (u32, u32, u32),
}
impl Pace {
    fn frame(&mut self, moving: bool, shown: Option<(u32, u32)>) {
        let now = Instant::now();
        if let Some(t) = self.last {
            let ms = (now - t).as_secs_f32() * 1000.0;
            (self.n, self.sum, self.worst) = (self.n + 1, self.sum + ms, self.worst.max(ms));
            if let (Some(a), Some(b)) = (self.seen, shown) {
                let (p, r) = (b.0.wrapping_sub(a.0), b.1.wrapping_sub(a.1));
                // Counters start again after a mode change.
                if p > 0 && r < 10_000 {
                    self.shown = (self.shown.0 + 1, self.shown.1 + r, self.shown.2.max(r));
                }
            }
        }
        if !moving {
            self.seen = None;
        } else if self.seen.map(|s| s.0) != shown.map(|s| s.0) {
            self.seen = shown;
        }
        self.last = moving.then_some(now);
    }
    fn report(&mut self) {
        let p = std::mem::take(self);
        if p.n > 10 {
            log(&format!("over full screen: {} frames, {:.1} ms each, slowest {:.1} ms; on screen {} in {} refreshes, longest {}", p.n, p.sum / p.n as f32, p.worst, p.shown.0, p.shown.1, p.shown.2));
        }
    }
}

/// A name for a program the dock does not know, from what it calls itself towards Windows.
fn player_name(app: &str) -> String {
    let s = app.rsplit('!').next().unwrap_or(app);
    let s = if s == "App" { app.split('_').next().unwrap_or(app) } else { s };
    let s = s.strip_suffix(".exe").unwrap_or(s);
    s.rsplit(['.', '\\']).next().unwrap_or(s).to_string()
}

/// Jumps of an icon whose program is starting: up quickly, down and again, lower with time.
fn hop(t: f32) -> f32 {
    let (n, x) = ((t / 0.62).floor(), (t / 0.62).fract());
    // A short crouch comes before every jump.
    let y = if x < 0.12 { -0.05 * (x / 0.12 * std::f32::consts::PI).sin() } else { let q = (x - 0.12) / 0.88; 4.0 * q * (1.0 - q) };
    y * 0.42 * if n < 4.0 { 1.0 } else { 0.0 }
}

fn run(prefix: &[&str]) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // Should we ever hang, Windows would put a black copy in place of our invisible input windows.
        DisableProcessWindowsGhosting();
        OleInitialize(None)?;
        // A newly started copy takes over from the running one, so an update needs no manual quit.
        let running = CreateMutexW(None, false, w!("UltraAccessories.Bar"))?;
        if WaitForSingleObject(running, 0) == WAIT_TIMEOUT {
            if let Ok(old) = FindWindowW(CLASS, None) {
                let _ = PostMessageW(Some(old), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            if WaitForSingleObject(running, 9000) == WAIT_TIMEOUT {
                return Ok(());
            }
        }
        // The previous run stays readable after a restart.
        let _ = std::fs::rename(data_dir().join("bar.log"), data_dir().join("bar.old.log"));
        log(concat!("Ultra Bar ", env!("CARGO_PKG_VERSION")));
        taskbar::start_guard(prefix);
        taskbar::guard_hidden();
        appmenu::prepare(prefix);
        // Little work, but a game must not keep it waiting.
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);

        let inst = GetModuleHandleW(None)?;
        let class = w!("UltraBar");
        for name in [class, CLASS] {
            RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(wndproc), hInstance: inst.into(), lpszClassName: name, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        }
        pop::register_class(Some(thumbproc))?;
        still::register_classes()?;
        let base = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED;
        let mut style = base | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP;
        if cfg!(feature = "shots") {
            // Wine shows neither layered nor composed Direct3D windows.
            style &= !WS_EX_NOREDIRECTIONBITMAP;
            if std::env::var_os("ULTRA_TEST_CLICKS").is_none() {
                style &= !WS_EX_LAYERED;
            }
        }
        let mut wins = [HWND::default(); 17];
        // The input window of the bar comes first in the search for the class, see `CLASS`.
        for (n, (win, name)) in [(Win::Bar, w!("Ultra Bar")), (Win::Dock, w!("Ultra Dock")), (Win::Tip, w!("Ultra Preview")), (Win::Panel, w!("Ultra Panel")), (Win::Side, w!("Ultra Submenu"))].into_iter().enumerate() {
            // Drawing happens in a click-through window, an invisible one of the exact size takes the mouse.
            let render = CreateWindowExW(style, class, name, WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)?;
            // The island looks for the bar by this name.
            let (class, name) = if win == Win::Bar { (CLASS, w!("Ultra Bar input")) } else { (class, name) };
            let input = CreateWindowExW(base, class, name, WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)?;
            let _ = SetLayeredWindowAttributes(render, COLORREF(0), 255, LWA_ALPHA);
            SetLayeredWindowAttributes(input, COLORREF(0), 1, LWA_ALPHA)?;
            INPUTS.with_borrow_mut(|i| i.push((input.0 as isize, win)));
            (wins[n * 2], wins[n * 2 + 1]) = (render, input);
        }
        wins[10] = CreateWindowExW(style, class, w!("Ultra Layouts"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)?;
        let _ = SetLayeredWindowAttributes(wins[10], COLORREF(0), 255, LWA_ALPHA);
        for (n, name) in [w!("Ultra Desktop Menu"), w!("Ultra Desktop Submenu")].into_iter().enumerate() {
            let render = CreateWindowExW(style, class, name, WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)?;
            let input = CreateWindowExW(base, class, name, WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)?;
            let _ = SetLayeredWindowAttributes(render, COLORREF(0), 255, LWA_ALPHA);
            SetLayeredWindowAttributes(input, COLORREF(0), 1, LWA_ALPHA)?;
            // It only keeps clicks from what lies below; `deskpop.rs` looks for the mouse itself.
            QUIET.with_borrow_mut(|q| q.push(input.0 as isize));
            (wins[11 + n * 2], wins[12 + n * 2]) = (render, input);
        }
        for (n, (win, name)) in [(Win::Fan, w!("Ultra Downloads"))].into_iter().enumerate() {
            let render = CreateWindowExW(style, class, name, WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)?;
            let input = CreateWindowExW(base, class, name, WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)?;
            let _ = SetLayeredWindowAttributes(render, COLORREF(0), 255, LWA_ALPHA);
            SetLayeredWindowAttributes(input, COLORREF(0), 1, LWA_ALPHA)?;
            INPUTS.with_borrow_mut(|i| i.push((input.0 as isize, win)));
            (wins[15 + n * 2], wins[16 + n * 2]) = (render, input);
        }
        if let Err(e) = snap::listen(wins[1]) {
            log(&format!("screenshot keys: {e}"));
        }

        let row = CreateWindowExW(base & !WS_EX_TOPMOST, class, w!("Ultra Dock Row"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)?;
        SetLayeredWindowAttributes(row, COLORREF(0), 1, LWA_ALPHA)?;
        INPUTS.with_borrow_mut(|i| i.push((row.0 as isize, Win::Row)));

        #[cfg(feature = "shots")]
        if std::env::var_os("ULTRA_TEST_SHELL").is_some() {
            std::thread::spawn(fakeshell::main);
            std::thread::sleep(Duration::from_millis(500));
        }
        watch::start();
        watch::at("start", 0);
        let black = w!("UltraShade");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plainproc), hInstance: inst.into(), lpszClassName: black, hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() });
        let shade = CreateWindowExW(base | WS_EX_TRANSPARENT, black, w!("Ultra Shade"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)?;

        let mut app = App::new(wins, shade)?;
        let bar_in = wins[1].0 as isize;
        ultra_vpn::client::start(move || {
            let _ = PostMessageW(Some(HWND(bar_in as _)), WM_VPN, WPARAM(0), LPARAM(0));
        });
        app.row = row;
        app.place_row();
        // Only now, so that the taskbar and the strips were set up without a detour.
        tray::start(wins[1], WM_TRAYICONS, WM_BADGE);
        // Tells of windows that ask for attention.
        let _ = RegisterShellHookWindow(wins[1]);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), &mut mi);
        log(&format!("screen {:?}, free for windows {:?}, scale {}", mi.rcMonitor, mi.rcWork, app.screen.s));

        let result = (|| -> Result<()> {
            loop {
                watch::at("messages", 0);
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_QUIT {
                        return Ok(());
                    }
                    watch::at("message", msg.message);
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                while let Some(e) = EVENTS.with_borrow_mut(|e| e.pop_front()) {
                    match &e {
                        Event::Input(_, m, ..) => watch::at("input", *m),
                        Event::Window(e, _) => watch::at("window event", *e),
                        _ => watch::at("event", 0),
                    }
                    match e {
                        Event::Input(win, m, w, l) => app.input(win, m, w, l)?,
                        Event::Window(e, h) => app.window_event(e, h),
                        Event::Shot => app.expose(),
                        Event::Escape => app.shade.escape(app.d.bright, Instant::now()),
                        Event::Thumb(h, m, l) => {
                            if m == WM_MOUSEMOVE {
                                app.track(HWND(h as _));
                            }
                            app.input(Win::Tip, m, WPARAM(0), l)?;
                        }
                    }
                }
                watch::at("tick", 0);
                let wait = app.tick()?;
                if !wait.is_zero() {
                    watch::idle();
                    MsgWaitForMultipleObjectsEx(None, wait.as_millis() as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                }
            }
        })();
        // Everything as it was before us, should this fail the guard does it. The strips go
        // before the taskbar comes, or it would lie beside them.
        block::end();
        tray::stop();
        snapbar::restore(false);
        app.strips.iter_mut().for_each(|s| s.set(None));
        taskbar::AWAY.store(false, Ordering::Relaxed);
        aside::run(taskbar::restore);
        if !aside::finish(Duration::from_secs(8)) {
            log("Explorer does not answer, the guard puts the taskbar back");
        }
        app.away.end();
        block::give_back();
        capture::stop();
        for h in app.hooks.drain(..).chain(app.island.take().map(|i| i.1)) {
            let _ = UnhookWinEvent(h);
        }
        result
    }
}

/// Starts the dock and the bar. `prefix` are the arguments with which the running program
/// gets here again, `args` what follows them.
pub fn main(prefix: &[&str], args: &[String]) {
    match args.iter().map(|a| a.as_str()).collect::<Vec<_>>()[..] {
        ["--guard", pid] => return taskbar::guard(pid.parse().unwrap_or(0), prefix),
        ["--menu", pid] => return appmenu::main(pid.parse().unwrap_or(0)),
        ["--restore"] => {
            snapbar::restore(false);
            return taskbar::restore();
        }
        #[cfg(feature = "shots")]
        ["--shots-menu", dir] => return appmenu::shots::run(dir).unwrap(),
        #[cfg(feature = "shots")]
        ["--shots", dir] => return shots::run(dir).unwrap(),
        _ => {}
    }
    std::panic::set_hook(Box::new(|p| log(&format!("crash: {p}"))));
    if let Err(e) = run(prefix) {
        log(&format!("stopped: {e}"));
        if taskbar::may_restart() {
            // The guard starts it again.
            std::process::exit(1);
        }
        let m = HSTRING::from(format!("Ultra Bar: {e}"));
        unsafe { MessageBoxW(None, &m, w!("Ultra Bar"), MB_ICONERROR) };
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn players_have_a_name() {
        for (id, name) in [("Spotify.exe", "Spotify"), ("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "Spotify"), ("Chrome", "Chrome"), ("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", "ZuneMusic"), ("Tidal.Music_x!App", "Music")] {
            assert_eq!(super::player_name(id), name);
        }
    }

    #[test]
    fn hops_end_on_the_ground() {
        assert!(super::hop(0.35) > 0.35 && super::hop(0.04) < 0.0 && super::hop(3.0) == 0.0);
    }
}
