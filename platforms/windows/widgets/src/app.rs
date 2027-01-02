//! The widgets on the desktop: their windows, the mouse, and when they are drawn.
//!
//! They are a part of the desktop itself, see `desk.rs`. Nothing is gathered or drawn for a widget
//! that is hidden behind windows, and nothing at all while the display is off.
use crate::{
    config::{Config, Edge},
    defs,
    desk,
    draw::{self, Spring},
    format::{Def, Size, CELL, GAP},
    home,
    layer,
    layout::Op,
    live::{self, Riot},
    media,
    paint::{self, Plate, Studio, MARGIN, SWING},
    panel::{Gallery, Key, List, Menu, Screen},
    place::{self, Item, R},
    pointer, reminders, screen, sources, wall,
};
use serde_json::{json, Map, Value};
use std::{
    cell::RefCell,
    collections::BTreeSet,
    path::PathBuf,
    rc::Rc,
    sync::Mutex,
    time::{Duration, Instant, SystemTime},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Globalization::GetUserDefaultLocaleName,
        Graphics::{Dwm::*, Gdi::*},
        System::{Com::*, DataExchange::COPYDATASTRUCT, LibraryLoader::*, Power::*, SystemServices::*, Threading::*},
        UI::{Accessibility::*, Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

/// The window that stands for the program: receives messages, `WM_CLOSE` quits.
pub const INPUT: PCWSTR = w!("UltraWidgets");
const WIDGET: PCWSTR = w!("UltraWidget");
const PANEL: PCWSTR = w!("UltraWidgetPanel");
/// The next one is a look at the load of the computer.
const DATA: u32 = WM_APP + 1;
const LOAD: u32 = WM_APP + 2;
const WALL: u32 = WM_APP + 3;
/// Timers: the clock, a look at what covers us, a new layout.
const CLOCK: usize = 1;
const CHECK: usize = 2;
const LAYOUT: usize = 3;
const OPEN: PCWSTR = w!("UltraAccessories.WidgetGallery");
const SETTINGS: PCWSTR = w!("UltraAccessories.SettingsChanged");
/// To the bar: open the panel of the clock (0) or of the weather (1).
const BAR: PCWSTR = w!("UltraAccessories.BarPanel");
/// To the desktop icons: `widgets.areas.txt` is new.
const AREAS: PCWSTR = w!("UltraAccessories.WidgetAreas");

pub fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn log(s: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("widgets.log")) {
        let _ = writeln!(f, "{s}");
    }
}
fn message(name: PCWSTR) -> u32 {
    unsafe { RegisterWindowMessageW(name) }
}
/// A reader never sees half of the file.
fn write(name: &str, text: &str) {
    let p = data_dir().join(name);
    let tmp = p.with_extension("widgets.tmp");
    if let Err(e) = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &p)) {
        log(&format!("{name}: {e}"));
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mouse {
    Move,
    Leave,
    Down,
    Up,
    Right,
    /// Something else took the mouse away.
    Lost,
}
enum Event {
    Mouse(isize, Mouse, POINT),
    Timer(usize),
    Data,
    /// The island told something about the call.
    Call,
    Load,
    Wall,
    /// The wallpaper may be another one.
    Paper,
    Settings,
    Colour,
    Screens,
    Front,
    /// A window came back from the taskbar.
    Restored,
    Gallery,
    Key(u16),
    Char(u16),
    Wheel(f32),
    /// Our panel lost the focus.
    Away(isize),
    Display(bool),
    Woke,
    Quit(bool),
}
thread_local!(static QUEUE: RefCell<Vec<Event>> = const { RefCell::new(vec![]) });
/// Pictures that arrived: which monitor, and the picture.
static WALLS: Mutex<Vec<(usize, u32, Option<wall::Picture>)>> = Mutex::new(vec![]);

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    thread_local!(static IDS: [u32; 3] = [OPEN, SETTINGS, w!("TaskbarCreated")].map(message));
    let e = match m {
        WM_TIMER => Event::Timer(w.0),
        DATA => Event::Data,
        LOAD => Event::Load,
        WALL => Event::Wall,
        WM_COPYDATA => {
            let d = unsafe { &*(l.0 as *const COPYDATASTRUCT) };
            if d.lpData.is_null() || d.cbData > 1 << 20 || !live::hear(d.dwData, unsafe { std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize) }) {
                return LRESULT(0);
            }
            QUEUE.with_borrow_mut(|q| q.push(Event::Call));
            return LRESULT(1);
        }
        WM_DISPLAYCHANGE => Event::Screens,
        WM_SETTINGCHANGE if w.0 as u32 == SPI_SETWORKAREA.0 => Event::Screens,
        WM_SETTINGCHANGE if w.0 as u32 == SPI_SETDESKWALLPAPER.0 => Event::Paper,
        WM_DWMCOLORIZATIONCOLORCHANGED => Event::Colour,
        WM_TIMECHANGE => Event::Woke,
        WM_POWERBROADCAST => match w.0 as u32 {
            PBT_APMRESUMEAUTOMATIC => Event::Woke,
            PBT_APMPOWERSTATUSCHANGE => Event::Data,
            PBT_POWERSETTINGCHANGE => {
                let s = unsafe { &*(l.0 as *const POWERBROADCAST_SETTING) };
                Event::Display(s.Data[0] != 0)
            }
            _ => return LRESULT(1),
        },
        WM_CLOSE => Event::Quit(true),
        WM_ENDSESSION if w.0 != 0 => Event::Quit(false),
        _ => match IDS.with(|i| i.iter().position(|i| *i == m)) {
            Some(0) => Event::Gallery,
            Some(1) => Event::Settings,
            // Explorer has started anew, and with the old one our windows went.
            Some(2) => Event::Front,
            _ => return unsafe { DefWindowProcW(h, m, w, l) },
        },
    };
    QUEUE.with_borrow_mut(|q| q.push(e));
    LRESULT(0)
}
/// Widgets and panels.
unsafe extern "system" fn face(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let kind = match m {
        WM_MOUSEMOVE => Mouse::Move,
        WM_MOUSELEAVE => Mouse::Leave,
        WM_LBUTTONDOWN => Mouse::Down,
        WM_LBUTTONUP => Mouse::Up,
        WM_RBUTTONUP => Mouse::Right,
        WM_CAPTURECHANGED => Mouse::Lost,
        WM_SETCURSOR => return pointer::answer(),
        WM_MOUSEACTIVATE if class(h) == "UltraWidget" => return LRESULT(MA_NOACTIVATE as _),
        WM_KEYDOWN | WM_CHAR | WM_MOUSEWHEEL => {
            QUEUE.with_borrow_mut(|q| {
                q.push(match m {
                    WM_KEYDOWN => Event::Key(w.0 as u16),
                    WM_CHAR => Event::Char(w.0 as u16),
                    _ => Event::Wheel((w.0 >> 16) as i16 as f32 / 120.0),
                })
            });
            return LRESULT(0);
        }
        WM_ACTIVATE if w.0 & 0xffff == 0 => {
            QUEUE.with_borrow_mut(|q| q.push(Event::Away(h.0 as isize)));
            return LRESULT(0);
        }
        // Without a desktop to belong to, at least below everything.
        WM_WINDOWPOSCHANGING if class(h) == "UltraWidget" && !layer::inside(h) => {
            let p = unsafe { &mut *(l.0 as *mut WINDOWPOS) };
            if !p.flags.contains(SWP_NOZORDER) && p.hwndInsertAfter != HWND_TOPMOST {
                p.hwndInsertAfter = HWND_BOTTOM;
            }
            return LRESULT(0);
        }
        // The windows are about to come back: the dock first (`../bar/src/lend.rs`).
        _ if m == crate::home::message() => {
            if w.0 == 6 {
                QUEUE.with_borrow_mut(|q| q.push(Event::Restored));
            }
            return LRESULT(0);
        }
        // Only the program itself decides.
        WM_CLOSE => return LRESULT(0),
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    };
    if m == WM_MOUSEMOVE {
        let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
        let _ = unsafe { TrackMouseEvent(&mut t) };
    }
    // On the screen, because a dragged window moves away under the pointer.
    let p = unsafe { GetMessagePos() };
    QUEUE.with_borrow_mut(|q| q.push(Event::Mouse(h.0 as isize, kind, POINT { x: p as i16 as i32, y: (p >> 16) as i16 as i32 })));
    LRESULT(0)
}
extern "system" fn front(_: HWINEVENTHOOK, what: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    QUEUE.with_borrow_mut(|q| {
        if what == EVENT_SYSTEM_MINIMIZEEND {
            q.push(Event::Restored);
        }
        q.push(Event::Front)
    });
}
fn class(h: HWND) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut b) }.max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}
fn is_desktop(h: HWND) -> bool {
    matches!(class(h).as_str(), "Progman" | "WorkerW")
}
fn own(h: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid == unsafe { GetCurrentProcessId() }
}

/// The place of a window that hides what is behind it.
fn cover(h: HWND) -> Option<[i32; 4]> {
    unsafe {
        let (s, ex) = (GetWindowLongW(h, GWL_STYLE) as u32, GetWindowLongW(h, GWL_EXSTYLE) as u32);
        // Overlays such as our bar are mostly transparent.
        let thin = (WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE).0;
        if s & WS_VISIBLE.0 == 0 || s & WS_MINIMIZE.0 != 0 || ex & thin != 0 || is_desktop(h) {
            return None;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        let mut r = RECT::default();
        let known = cloaked == 0 && (DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_ok() || GetWindowRect(h, &mut r).is_ok());
        known.then_some([r.left, r.top, r.right, r.bottom])
    }
}
/// Those above the desktop `host`; while the desktop is shown the others lie below it.
fn covers(host: HWND) -> Vec<[i32; 4]> {
    extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let out = unsafe { &mut *(l.0 as *mut (HWND, Vec<[i32; 4]>)) };
        out.1.extend(cover(h));
        (h != out.0).into()
    }
    let mut out = (host, vec![]);
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut out as *mut _ as _)) };
    out.1
}

struct Monitor {
    name: String,
    rect: RECT,
    s: f32,
    /// Where widgets may lie, in dips from the corner of the monitor.
    area: R,
}
impl Monitor {
    fn width(&self) -> f32 {
        (self.rect.right - self.rect.left) as f32 / self.s
    }
    fn screen(&self) -> Screen {
        Screen { rect: self.rect, s: self.s }
    }
}
fn monitors(dock: Option<(Edge, f32)>) -> Vec<Monitor> {
    extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<HMONITOR>)).push(m) };
        true.into()
    }
    let mut all: Vec<HMONITOR> = vec![];
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut all as *mut _ as _)) };
    let mut out: Vec<(bool, Monitor)> = all
        .into_iter()
        .filter_map(|m| unsafe {
            let mut i = MONITORINFOEXW::default();
            i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            GetMonitorInfoW(m, &mut i as *mut _ as _).ok().ok()?;
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            let (r, w, s) = (i.monitorInfo.rcMonitor, i.monitorInfo.rcWork, x as f32 / 96.0);
            let main = i.monitorInfo.dwFlags & 1 != 0;
            // What the taskbar, or our own bars, keep for themselves.
            let mut e = [w.left - r.left, w.top - r.top, r.right - w.right, r.bottom - w.bottom].map(|v| v as f32 / s + GAP);
            if main {
                e[1] = e[1].max(40.0 + GAP);
                if let Some((edge, size)) = dock {
                    let k = match edge { Edge::Left => 0, Edge::Right => 2, Edge::Bottom => 3 };
                    e[k] = e[k].max(size + 32.0 + 4.0);
                }
            }
            let (mw, mh) = ((r.right - r.left) as f32 / s, (r.bottom - r.top) as f32 / s);
            let name = String::from_utf16_lossy(&i.szDevice[..i.szDevice.iter().position(|c| *c == 0).unwrap_or(0)]);
            Some((main, Monitor { name, rect: r, s, area: [e[0], e[1], mw - e[0] - e[2], mh - e[1] - e[3]] }))
        })
        .collect();
    out.sort_by_key(|m| (!m.0, m.1.rect.left, m.1.rect.top));
    out.into_iter().map(|m| m.1).collect()
}

/// Loads for one monitor.
enum Wall {
    None,
    Loading,
    /// `None`: there is no picture to be had.
    Ready(Option<Rc<wall::Picture>>, Instant),
}

struct Widget {
    item: Item,
    def: Rc<Def>,
    hwnd: HWND,
    /// The window of the desktop it is a part of, 0 before and without one.
    seat: isize,
    old_hwnd: Option<HWND>,
    mon: usize,
    /// Left, top, width and height in dips of the monitor.
    at: [Spring; 4],
    /// Grows when it appears, shrinks when it goes, and gives way when pressed.
    show: Spring,
    press: Spring,
    /// Share of the way from the look of the old size to the new one.
    old: Option<(Vec<Op>, (f32, f32))>,
    blend: f32,
    ops: Vec<Op>,
    plate: Plate,
    /// Place and size in pixels and scale the plate was made for.
    made: Option<([i32; 4], i32)>,
    back: paint::Back,
    dirty: bool,
    hidden: bool,
    leaving: bool,
    /// The part below the pointer, and whether it is pressed.
    hot: Option<(usize, bool)>,
    /// Its second hand moves.
    ticks: bool,
}
impl Widget {
    fn target(&self) -> R {
        self.at.map(|s| s.to)
    }
    fn go(&mut self, r: R) {
        for (s, v) in self.at.iter_mut().zip(r) {
            s.to = v;
        }
    }
    fn jump(&mut self, r: R) {
        self.at = r.map(Spring::at);
    }
    fn options(&self) -> Value {
        let mut m: Map<String, Value> = self.def.switches.iter().map(|s| (s.key.clone(), s.on.into())).collect();
        m.extend(self.item.options.clone());
        Value::Object(m)
    }
    fn uses(&self) -> BTreeSet<String> {
        self.def.uses(self.item.size)
    }
    /// Needs to know which program is in front.
    fn watches(&self) -> bool {
        let u = self.uses();
        ["screen", "valorant", "league", "games"].iter().any(|s| u.contains(*s))
    }
    /// Something in it moves on with the song.
    fn sings(&self) -> bool {
        let u = self.uses();
        u.contains("music") || u.contains("lyrics")
    }
    /// What can be pressed at a place inside, in dips.
    fn button(&self, at: (f32, f32)) -> Option<usize> {
        let (w, h) = self.item.size.dips();
        let at = (at.0 * w / self.at[2].x.max(1.0), at.1 * h / self.at[3].x.max(1.0));
        self.ops.iter().rposition(|o| matches!(o, Op::Press { act, r, .. } if !act.is_empty() && at.0 >= r[0] && at.1 >= r[1] && at.0 < r[0] + r[2] && at.1 < r[1] + r[3]))
    }
}
/// A window for a widget, a part of `host` if that takes it, and where it is then.
fn window(name: &str, more: WINDOW_EX_STYLE, host: Option<HWND>) -> Result<(HWND, isize)> {
    let make = |style, host| unsafe {
        let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOPARENTNOTIFY | more;
        CreateWindowExW(ex, WIDGET, &HSTRING::from(name), style, 0, 0, 1, 1, host, None, Some(GetModuleHandleW(None)?.into()), None)
    };
    if let Some(d) = host {
        match make(WS_CHILD, host) {
            Ok(h) => return Ok((h, d.0 as isize)),
            Err(e) => {
                log(&format!("the desktop refuses a widget: {:?}", e.code()));
                desk::refused(d);
            }
        }
    }
    Ok((make(WS_POPUP, None)?, 0))
}
impl Widget {
    /// Becomes a part of `host`, or an ordinary window below the others without one. That takes a new
    /// window: once a picture was pushed into one, Windows shows nothing of it in another place.
    fn sit(&mut self, host: Option<HWND>) {
        let Ok((h, seat)) = window(&self.def.name, Default::default(), host) else { return };
        let old = std::mem::replace(&mut self.hwnd, h);
        // The old one stays until the new one is drawn.
        if let Some(o) = self.old_hwnd.replace(old) {
            let _ = unsafe { DestroyWindow(o) };
        }
        (self.seat, self.dirty) = (seat, true);
    }
}
impl Drop for Widget {
    fn drop(&mut self) {
        for h in self.old_hwnd.take().into_iter().chain([self.hwnd]) {
            let _ = unsafe { DestroyWindow(h) };
        }
    }
}

/// A widget held with the mouse.
struct Hold {
    id: u64,
    /// Where the pointer has it, in dips.
    grip: (f32, f32),
    from: POINT,
    moved: bool,
    /// Pulled out of the gallery just now.
    fresh: bool,
    /// What a click does, if it began on a part that can be pressed.
    act: Option<String>,
}

struct App {
    input: HWND,
    prefix: Vec<String>,
    cfg: Config,
    sk: bool,
    still: bool,
    defs: Vec<Rc<Def>>,
    src: sources::Sources,
    monitors: Vec<Monitor>,
    walls: Vec<Wall>,
    /// Counts the changes of the wallpaper, so that an old picture is not taken for a new one.
    paper: u32,
    paper_at: Option<SystemTime>,
    studios: Vec<Studio>,
    widgets: Vec<Widget>,
    /// Of widgets this version does not know; they stay in the file.
    strange: Vec<Item>,
    hold: Option<Hold>,
    mark: Option<layer::Mark>,
    gallery: Option<Gallery>,
    menu: Option<Menu>,
    list: Option<List>,
    /// The first half of a sign that comes in two.
    half: Option<u16>,
    last: Instant,
    minute: u16,
    lit: bool,
    areas: String,
    quit: Option<Instant>,
}

fn language(lang: &str) -> bool {
    let mut b = [0u16; 85];
    unsafe { GetUserDefaultLocaleName(&mut b) };
    match lang {
        "sk" => true,
        "en" => false,
        _ => b[0] == b's' as u16 && b[1] == b'k' as u16,
    }
}
fn read_config() -> Config {
    Config::parse(&std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default())
}

impl App {
    fn timer(&self, id: usize, ms: u32) {
        unsafe { SetTimer(Some(self.input), id, ms.max(10), None) };
    }
    fn setup(&mut self) {
        self.sk = language(&self.cfg.lang);
        self.defs = defs::all(self.sk).into_iter().map(Rc::new).collect();
        self.src.setup(self.sk, self.cfg.place);
        live::WORDS.store(self.cfg.lyrics, std::sync::atomic::Ordering::Relaxed);
        let mut anim = BOOL(1);
        let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anim as *mut _ as _), Default::default()) };
        self.still = !anim.as_bool();
        if let Some(c) = self.cfg.accent.or_else(crate::accent_windows::read) {
            draw::set_accent(c);
        }
    }

    // --- which there are

    fn load(&mut self) {
        if let Ok(s) = std::fs::read_to_string(data_dir().join("reminders.json")) {
            self.src.list = reminders::parse(&s).unwrap_or_else(|| {
                log("reminders.json is damaged and was put aside");
                let _ = std::fs::rename(data_dir().join("reminders.json"), data_dir().join("reminders.damaged.json"));
                vec![]
            });
        }
        let items = match std::fs::read_to_string(data_dir().join("widgets.json")) {
            Ok(s) => place::load(&s).unwrap_or_else(|| {
                log("widgets.json is damaged and was put aside");
                let _ = std::fs::rename(data_dir().join("widgets.json"), data_dir().join("widgets.damaged.json"));
                vec![]
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => self.starters(),
            Err(e) => {
                log(&format!("widgets.json: {e}"));
                vec![]
            }
        };
        for i in items {
            match self.defs.iter().find(|d| d.id == i.widget && d.node(i.size).is_some()).cloned() {
                Some(d) => self.add(i, d, false),
                None => self.strange.push(i),
            }
        }
        self.arrange(true);
    }
    /// The first time: a few in the upper right corner.
    fn starters(&self) -> Vec<Item> {
        let Some(m) = self.monitors.first() else { return vec![] };
        let icons = self.icons(0);
        // Weather above, clock and load beside each other, the calendar below.
        let right = m.area[0] + m.area[2];
        let step = CELL + GAP;
        let list = [("weather", Size::Medium, 0.0, 0.0), ("digital", Size::Small, step, step), ("system", Size::Small, 0.0, step), ("calendar", Size::Medium, 0.0, 2.0 * step)];
        let mut places: Vec<R> = list.iter().map(|(_, s, x, y)| [right - x - s.dips().0, m.area[1] + y, s.dips().0, s.dips().1]).collect();
        let fits = places.iter().all(|r| place::inside(*r, m.area) == *r && !icons.iter().any(|i| place::meets(*r, *i, 0.0)));
        if !fits {
            places.clear();
            for l in &list {
                places.push(place::free(l.1.dips(), m.area, &places, &icons, self.cfg.grid));
            }
        }
        let item = |((w, size, ..), r): (&(&str, Size, f32, f32), R)| {
            let mut i = Item { id: 0, widget: w.to_string(), size: *size, monitor: m.name.clone(), right: true, x: 0.0, y: 0.0, options: Map::new() };
            i.set(r, m.width());
            i
        };
        list.iter().zip(places).map(item).zip(1..).map(|(i, id)| Item { id, ..i }).collect()
    }
    fn save(&self) {
        let all: Vec<_> = self.widgets.iter().filter(|w| !w.leaving).map(|w| w.item.clone()).chain(self.strange.iter().cloned()).collect();
        write("widgets.json", &place::save(&all));
    }
    /// `hand` is for one that is pulled over the desktop first.
    fn add(&mut self, item: Item, def: Rc<Def>, hand: bool) {
        let (hwnd, seat) = match window(&def.name, Default::default(), desk::host().filter(|_| !hand)) {
            Ok(h) => h,
            Err(e) => return log(&format!("window: {:?}", e.code())),
        };
        let mut show = Spring::at(0.0);
        show.to = 1.0;
        self.widgets.push(Widget {
            item, def, hwnd, seat, old_hwnd: None, mon: 0, at: [Spring::at(0.0); 4], show, press: Spring::at(0.0), old: None, blend: 1.0, ops: vec![],
            plate: Plate::default(), made: None, back: paint::DARK, dirty: true, hidden: false, leaving: false, hot: None, ticks: false,
        });
    }
    fn find(&self, id: u64) -> Option<usize> {
        self.widgets.iter().position(|w| w.item.id == id && !w.leaving)
    }
    fn next_id(&self) -> u64 {
        self.widgets.iter().map(|w| w.item.id).chain(self.strange.iter().map(|i| i.id)).max().unwrap_or(0) + 1
    }
    fn others(&self, mon: usize, id: u64) -> Vec<R> {
        self.widgets.iter().filter(|w| w.mon == mon && w.item.id != id && !w.leaving).map(|w| w.target()).collect()
    }
    /// The icons on the desktop as our part for them noted them, in dips of a monitor.
    fn icons(&self, mon: usize) -> Vec<R> {
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) };
        let (l, t) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN)) };
        let s = std::fs::read_to_string(data_dir().join(format!("desktop.ours.{w}x{h}.txt"))).unwrap_or_default();
        let m = &self.monitors[mon];
        let at = |l: &str| {
            let mut p = l.splitn(3, '\t');
            Some((p.next()?.parse::<i32>().ok()?, p.next()?.parse::<i32>().ok()?))
        };
        s.lines().filter_map(at).map(|(x, y)| [(x + l - m.rect.left) as f32 / m.s - 14.0, (y + t - m.rect.top) as f32 / m.s, 76.0, 90.0]).collect()
    }

    /// Gives every widget its place. With `jump` they are there at once.
    fn arrange(&mut self, jump: bool) {
        if self.monitors.is_empty() {
            return;
        }
        let mut taken: Vec<(usize, R)> = vec![];
        for w in self.widgets.iter_mut().filter(|w| !w.leaving) {
            let mon = self.monitors.iter().position(|m| m.name == w.item.monitor).unwrap_or(0);
            let m = &self.monitors[mon];
            let near: Vec<_> = taken.iter().filter(|t| t.0 == mon).map(|t| t.1).collect();
            // On a smaller screen they would come to lie over each other.
            let r = place::nearest(w.item.rect(m.width(), m.area), m.area, &near, self.cfg.grid);
            taken.push((mon, r));
            if jump || w.mon != mon {
                w.jump(r);
                w.made = None;
            } else {
                w.go(r);
            }
            w.mon = mon;
            w.dirty = true;
        }
        self.tell();
    }
    /// Where they lie now is where they belong from now on.
    fn keep(&mut self) {
        for w in self.widgets.iter_mut().filter(|w| !w.leaving) {
            let (m, r) = (&self.monitors[w.mon], w.target());
            // One of a monitor that is away just now goes back there.
            if w.item.monitor == m.name {
                w.item.set(r, m.width());
            }
        }
        self.save();
    }
    /// Tells the icons which places are ours.
    fn tell(&mut self) {
        let list: String = self.widgets.iter().filter(|w| !w.leaving).map(|w| {
            let (m, r) = (&self.monitors[w.mon], w.target());
            let p = |o: i32, v: f32| o + (v * m.s).round() as i32;
            format!("{}\t{}\t{}\t{}\n", p(m.rect.left, r[0]), p(m.rect.top, r[1]), p(m.rect.left, r[0] + r[2]), p(m.rect.top, r[1] + r[3]))
        }).collect();
        if list != self.areas {
            write("widgets.areas.txt", &list);
            self.areas = list;
            if let Ok(h) = unsafe { FindWindowW(w!("UltraDesktopInput"), None) } {
                let _ = unsafe { PostMessageW(Some(h), message(AREAS), WPARAM(0), LPARAM(0)) };
            }
        }
    }

    // --- the picture behind

    /// The wallpaper of a monitor; asks for it when it is not there yet.
    fn wall(&mut self, mon: usize) -> Option<Option<Rc<wall::Picture>>> {
        if !self.cfg.glass {
            return Some(None);
        }
        match &mut self.walls[mon] {
            Wall::Ready(p, used) => {
                *used = Instant::now();
                Some(p.clone())
            }
            Wall::Loading => None,
            w => {
                *w = Wall::Loading;
                let (r, h, n) = (self.monitors[mon].rect, self.input.0 as isize, self.paper);
                std::thread::spawn(move || {
                    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                    let p = wall::load(r).map_err(|e| log(&format!("wallpaper: {:?}", e.code()))).ok();
                    WALLS.lock().unwrap().push((mon, n, p));
                    let _ = unsafe { PostMessageW(Some(HWND(h as _)), WALL, WPARAM(0), LPARAM(0)) };
                });
                None
            }
        }
    }
    fn new_paper(&mut self) {
        self.paper += 1;
        self.paper_at = wall::stamp();
        self.walls = self.monitors.iter().map(|_| Wall::None).collect();
        for w in &mut self.widgets {
            w.made = None;
            w.dirty = true;
        }
    }
    /// Lets go of pictures that nobody needed for a while.
    fn drop_walls(&mut self) {
        for w in &mut self.walls {
            if matches!(w, Wall::Ready(_, t) if t.elapsed() > Duration::from_secs(8)) {
                *w = Wall::None;
            }
        }
    }

    // --- drawing

    fn studio(&mut self, s: f32) -> Result<usize> {
        if let Some(n) = self.studios.iter().position(|t| t.ink.s == s) {
            return Ok(n);
        }
        self.studios.push(Studio::new(s)?);
        Ok(self.studios.len() - 1)
    }
    /// Lays out again what `which` picks, and draws what looks different then.
    fn refresh(&mut self, which: impl Fn(&Widget) -> bool) {
        let mut needs = BTreeSet::new();
        let sees = |w: &Widget| !w.hidden && !w.leaving;
        self.widgets.iter().filter(|w| sees(w)).for_each(|w| needs.extend(w.uses()));
        if !self.lit {
            needs.clear();
        }
        let watch = self.lit && self.quit.is_none() && self.widgets.iter().any(|w| !w.leaving && w.watches());
        if watch && self.widgets.iter().any(|w| !w.leaving && w.uses().contains("games")) {
            screen::begin_games();
        }
        self.src.want(&needs, watch);
        if !self.lit {
            return;
        }
        let list: Vec<usize> = (0..self.widgets.len()).filter(|n| sees(&self.widgets[*n]) && which(&self.widgets[*n])).collect();
        let used: BTreeSet<String> = list.iter().flat_map(|n| self.widgets[*n].uses()).collect();
        let data = self.src.data(&used);
        for n in list {
            let s = self.monitors[self.widgets[n].mon].s;
            let Ok(t) = self.studio(s).map_err(|e| log(&format!("drawing: {:?}", e.code()))) else { return };
            let (w, t) = (&mut self.widgets[n], &self.studios[t]);
            let options = w.options();
            let ops = t.ops(&w.def, w.item.size, (&data, &options), self.sk);
            let back = paint::back(&w.def, (&data, &options), self.sk);
            if back != w.back {
                (w.back, w.made, w.dirty) = (back, None, true);
            }
            if w.ops.is_empty() || w.dirty {
                // The same clock a second later: does it look any different?
                let at = |s: i64| t.ops(&w.def, w.item.size, (&json!({"clock": {"now": 36_500 + s, "hour": 10, "minute": 8, "second": 20 + s}}), &options), self.sk);
                w.ticks = w.def.uses(w.item.size).contains("clock") && at(0) != at(1);
            }
            if ops != w.ops {
                // What is below the pointer may be something else now.
                let same = |n: usize| matches!((ops.get(n), w.ops.get(n)), (Some(Op::Press { r: a, .. }), Some(Op::Press { r: b, .. })) if a == b);
                w.hot = w.hot.filter(|h| same(h.0));
                (w.ops, w.dirty) = (ops, true);
            }
        }
        for n in 0..self.widgets.len() {
            if self.widgets[n].dirty && !self.widgets[n].hidden {
                self.paint(n);
            }
        }
        self.clock();
    }
    /// False while the picture behind it is not there yet.
    fn paint(&mut self, n: usize) -> bool {
        let m = &self.monitors[self.widgets[n].mon];
        let (s, mon, glass) = (m.s, self.widgets[n].mon, self.cfg.glass);
        let w = &self.widgets[n];
        let [x, y, bw, bh] = w.at.map(|v| v.x);
        let most = Size::Large.dips().0 + SWING;
        let (bw, bh) = (bw.clamp(40.0, most), bh.clamp(40.0, most));
        let k = (0.8 + 0.2 * w.show.x) * (1.0 - 0.035 * w.press.x);
        let (px, py) = (m.rect.left + ((x - MARGIN) * s).round() as i32, m.rect.top + ((y - MARGIN) * s).round() as i32);
        let now = ([px, py, (bw * s).round() as i32, (bh * s).round() as i32], (k * 1000.0).round() as i32);
        let Ok(t) = self.studio(s).map_err(|e| log(&format!("drawing: {:?}", e.code()))) else { return true };
        if self.widgets[n].made != Some(now) {
            match self.wall(mon) {
                Some(p) => {
                    let (t, w) = (&mut self.studios[t], &mut self.widgets[n]);
                    let (cw, ch) = t.canvas();
                    let px = p.map(|p| p.cut(px, py, cw, ch));
                    match t.plate(px.as_deref(), (bw, bh), k, glass, w.back) {
                        Ok(p) => (w.plate, w.made) = (p, Some(now)),
                        Err(e) => {
                            log(&format!("glass: {:?}", e.code()));
                            // The graphics card was reset; the next time everything is made anew.
                            self.studios.clear();
                            return true;
                        }
                    }
                }
                // Until then it takes its old glass along, if that fits.
                None if !self.widgets[n].made.is_some_and(|m| m.0[2..] == now.0[2..] && m.1 == now.1) => return false,
                None => {}
            }
        }
        let (t, w) = (&self.studios[t], &mut self.widgets[n]);
        // The old look goes before the new one comes.
        let (ops, size, a) = match &w.old {
            Some((o, z)) if w.blend < 0.4 => (o, *z, 1.0 - w.blend / 0.4),
            _ => (&w.ops, w.item.size.dips(), ((w.blend - 0.4) / 0.6).clamp(0.0, 1.0)),
        };
        let mut lit = None;
        if let (Some((i, down)), None) = (w.hot, &w.old) {
            let o = lit.insert(ops.clone());
            if let Some(Op::Press { glow, .. }) = o.get_mut(i) {
                *glow = if down { 20 } else { 10 };
            }
        }
        match t.finish(&w.plate, lit.as_ref().unwrap_or(ops), size, (bw, bh), k, paint::light_of(w.back), a) {
            Ok(px) => layer::push(w.hwnd, (now.0[0], now.0[1]), (w.plate.w, w.plate.h), &px, (w.show.x * 1.3).clamp(0.0, 1.0)),
            Err(e) => {
                log(&format!("contents: {:?}", e.code()));
                self.studios.clear();
                return true;
            }
        }
        w.dirty = false;
        if !unsafe { IsWindowVisible(w.hwnd) }.as_bool() {
            let _ = unsafe { SetWindowPos(w.hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW) };
        }
        if let Some(h) = w.old_hwnd.take() {
            let _ = unsafe { DestroyWindow(h) };
        }
        true
    }

    /// One step of everything that moves; false once all is at rest.
    fn step(&mut self) -> bool {
        let dt = self.last.elapsed().as_secs_f32().min(0.04);
        self.last = Instant::now();
        let still = self.still;
        let mut busy = false;
        let held = self.hold.as_ref().filter(|h| h.moved).map(|h| h.id);
        for n in 0..self.widgets.len() {
            let w = &mut self.widgets[n];
            let hold = held == Some(w.item.id);
            let mut moving = false;
            if still {
                for v in w.at.iter_mut().chain([&mut w.show, &mut w.press]) {
                    moving |= v.x != v.to;
                    *v = Spring::at(v.to);
                }
                moving |= w.blend < 1.0;
                w.blend = 1.0;
            } else {
                // In the hand it follows at once, on its own it swings to its place.
                let (k, d) = if hold { (2400.0, 80.0) } else { (260.0, 25.0) };
                for v in &mut w.at {
                    moving |= v.step(dt, k, d, 0.05);
                }
                moving |= w.show.step(dt, 300.0, 24.0, 0.002);
                moving |= w.press.step(dt, 520.0, 26.0, 0.002);
                if w.blend < 1.0 {
                    w.blend = (w.blend + dt / 0.36).min(1.0);
                    moving = true;
                }
            }
            if w.blend >= 1.0 {
                w.old = None;
            }
            // Where it cannot be seen it need not be drawn on its way.
            if moving && !w.hidden {
                w.dirty = true;
            }
            busy |= moving;
            if w.dirty && !w.hidden && !w.ops.is_empty() {
                self.paint(n);
            }
        }
        self.widgets.retain(|w| !w.leaving || w.show.x > 0.02 && !w.hidden);
        if let Some(m) = &mut self.mark {
            busy |= m.step(dt, still);
            if m.show.to == 0.0 && m.show.x <= 0.01 {
                self.mark = None;
            }
        }
        if let Some(g) = &mut self.gallery {
            if g.step(dt, still) {
                busy = true;
                let _ = g.draw().map_err(|e| log(&format!("gallery: {:?}", e.code())));
            }
            // Whatever became of the widget.
            g.waits &= self.hold.is_some();
            if g.gone() {
                hide(g.sheet.pane.hwnd);
                self.gallery = None;
            }
        }
        if let Some(m) = &mut self.menu {
            if m.step(dt, still) {
                busy = true;
                let _ = m.draw().map_err(|e| log(&format!("menu: {:?}", e.code())));
            }
            if m.sheet.gone() {
                hide(m.sheet.pane.hwnd);
                self.menu = None;
            }
        }
        if let Some(l) = &mut self.list {
            if l.step(dt, still) {
                busy = true;
                let _ = l.draw().map_err(|e| log(&format!("reminders: {:?}", e.code())));
            }
            if l.sheet.gone() {
                hide(l.sheet.pane.hwnd);
                self.list = None;
            }
        }
        busy
    }

    // --- when to look

    fn clock(&self) {
        let seconds = self.lit && self.widgets.iter().any(|w| !w.hidden && !w.leaving && (w.ticks || self.src.plays() && w.sings()));
        // A little late, so that the new second has surely begun.
        let next = sources::next(!seconds) + 15;
        // The next line of a song comes when it is sung.
        let line = if self.lit && self.widgets.iter().any(|w| !w.hidden && !w.leaving && w.uses().contains("lyrics")) { self.src.line() } else { None };
        self.timer(CLOCK, line.map_or(next, |l| next.min(l + 5)));
    }
    fn tick(&mut self) {
        self.check();
        let m = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wMinute;
        if self.minute == m {
            return self.refresh(|w| w.ticks || w.sings());
        }
        self.minute = m;
        // A slide show changes the picture without telling anybody.
        if self.cfg.glass && wall::stamp() != self.paper_at {
            self.new_paper();
        }
        self.drop_walls();
        self.refresh(|_| true);
    }
    /// Which widgets are in sight, and whether all are still a part of the desktop.
    fn check(&mut self) {
        let f = unsafe { GetForegroundWindow() };
        // A click on the desktop takes the focus from the gallery, so the program that comes after
        // it is only noticed here.
        if let Some(g) = &mut self.gallery {
            if own(f) || is_desktop(f) {
                g.front = true;
            } else if g.front && !f.is_invalid() {
                g.leave();
            }
        }
        let (host, mut moved) = (desk::host(), false);
        let hand = self.hold.as_ref().filter(|h| h.fresh).map(|h| h.id);
        for w in self.widgets.iter_mut().filter(|w| Some(w.item.id) != hand) {
            // With an old Explorer our windows ended too.
            let gone = !unsafe { IsWindow(Some(w.hwnd)) }.as_bool();
            if gone || w.seat != host.map_or(0, |h| h.0 as isize) {
                w.sit(host);
                moved = true;
            }
        }
        if let Some(h) = host {
            desk::above_icons(h, &self.widgets.iter().filter(|w| w.seat != 0).map(|w| w.hwnd).collect::<Vec<_>>());
        }
        let by = covers(host.map(|h| unsafe { GetAncestor(h, GA_ROOT) }).unwrap_or_default());
        let mut shown = false;
        for w in &mut self.widgets {
            let (m, r) = (&self.monitors[w.mon], w.target());
            let p = |o: i32, v: f32| o + (v * m.s) as i32;
            let r = [p(m.rect.left, r[0]), p(m.rect.top, r[1]), p(m.rect.left, r[0] + r[2]), p(m.rect.top, r[1] + r[3])];
            let hidden = place::covered(r, &by);
            shown |= w.hidden && !hidden;
            w.hidden = hidden;
        }
        if shown || moved {
            self.refresh(|_| true);
        }
    }

    // --- mouse

    fn monitor_at(&self, p: POINT) -> usize {
        self.monitors.iter().position(|m| p.x >= m.rect.left && p.x < m.rect.right && p.y >= m.rect.top && p.y < m.rect.bottom).unwrap_or(0)
    }
    fn drag(&mut self, p: POINT) {
        let Some(h) = &mut self.hold else { return };
        let mon = self.monitors.iter().position(|m| p.x >= m.rect.left && p.x < m.rect.right && p.y >= m.rect.top && p.y < m.rect.bottom).unwrap_or(0);
        let m = &self.monitors[mon];
        if !h.moved && ((p.x - h.from.x).abs().max((p.y - h.from.y).abs()) as f32) < 5.0 * m.s {
            return;
        }
        let first = !std::mem::replace(&mut h.moved, true);
        let (id, grip) = (h.id, h.grip);
        let Some(n) = self.find(id) else { return };
        if first {
            // The others lie below it.
            let w = &self.widgets[n];
            if w.seat != 0 {
                let _ = unsafe { SetWindowPos(w.hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
            }
        }
        let (w, h) = self.widgets[n].item.size.dips();
        let r = [(p.x - m.rect.left) as f32 / m.s - grip.0, (p.y - m.rect.top) as f32 / m.s - grip.1, w, h];
        let others = self.others(mon, id);
        // In the grid it follows the hand, and a frame shows the cell it will take.
        let r = if self.cfg.grid {
            let (r, s) = (place::inside(r, m.area), m.s);
            let to = place::nearest(r, m.area, &others, true);
            let at = (m.rect.left as f32 + to[0] * s, m.rect.top as f32 + to[1] * s);
            if first || self.mark.is_none() {
                self.mark = self.new_mark(self.widgets[n].hwnd);
            }
            if let Some(k) = &mut self.mark {
                k.to(at.0, at.1, (w, h), s);
            }
            r
        } else {
            place::snap(r, m.area, &others)
        };
        let w = &mut self.widgets[n];
        if w.mon != mon {
            w.mon = mon;
            w.made = None;
            w.jump(r);
            w.dirty = true;
        }
        w.press.to = 0.0;
        w.go(r);
        self.wall(mon);
    }
    /// Right below the widget in the hand.
    fn new_mark(&self, below: HWND) -> Option<layer::Mark> {
        let (h, _) = window("", WS_EX_TRANSPARENT, desk::host()).ok()?;
        let at = if layer::inside(h) && layer::inside(below) { below } else { HWND_TOP };
        let _ = unsafe { SetWindowPos(h, Some(at), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
        Some(layer::Mark::new(h))
    }
    fn drop(&mut self) {
        if let Some(m) = &mut self.mark {
            m.show.to = 0.0;
        }
        let Some(h) = self.hold.take() else { return };
        let Some(n) = self.find(h.id) else { return };
        self.widgets[n].press.to = 0.0;
        self.widgets[n].hot = None;
        self.widgets[n].dirty = true;
        if !h.moved {
            return;
        }
        let mon = self.widgets[n].mon;
        let others = self.others(mon, h.id);
        let (m, w) = (&self.monitors[mon], &mut self.widgets[n]);
        let r = place::nearest(w.target(), m.area, &others, self.cfg.grid);
        w.go(r);
        w.item.set(r, m.width());
        w.item.monitor = m.name.clone();
        if h.fresh {
            // It was above everything on its way.
            w.sit(desk::host());
        }
        self.save();
        self.tell();
        if h.fresh {
            let (m, r) = (&self.monitors[mon], r);
            let px = |o: i32, v: f32| o + (v * m.s) as i32;
            let (l, t, b, u) = (px(m.rect.left, r[0]), px(m.rect.top, r[1]), px(m.rect.left, r[0] + r[2]), px(m.rect.top, r[1] + r[3]));
            if let Some(g) = self.gallery.as_mut().filter(|g| g.waits) {
                let a = g.sheet.pane.area;
                let meets = l < a.right && b > a.left && t < a.bottom && u > a.top;
                // First this, as it also puts the window over the icons of the dock.
                let _ = unsafe { SetForegroundWindow(g.sheet.pane.hwnd) };
                g.again(meets.then_some(self.input));
            }
        }
    }
    fn mouse(&mut self, h: isize, k: Mouse, p: POINT) {
        let hwnd = HWND(h as _);
        // A widget pulled out of the gallery is in the hand of the gallery's window.
        if self.hold.is_some() {
            match k {
                Mouse::Move => return self.drag(p),
                Mouse::Up | Mouse::Lost => {
                    let _ = unsafe { ReleaseCapture() };
                    let click = self.hold.as_ref().filter(|h| !h.moved && k == Mouse::Up).map(|h| (h.id, h.act.clone()));
                    self.drop();
                    let Some((n, act)) = click.and_then(|(id, a)| Some((self.find(id)?, a))) else { return };
                    match act {
                        Some(a) => self.act(n, &a),
                        None => {
                            self.widgets[n].press.x = self.widgets[n].press.x.max(0.7);
                            if let Some(a) = self.widgets[n].def.click.clone() {
                                self.act(n, &a);
                            }
                        }
                    }
                    return;
                }
                _ => {}
            }
        }
        if self.gallery.as_ref().is_some_and(|g| g.sheet.pane.hwnd == hwnd) {
            return self.gallery_mouse(k, p);
        }
        if self.menu.as_ref().is_some_and(|m| m.sheet.pane.hwnd == hwnd) {
            return self.menu_mouse(k, p);
        }
        if self.list.as_ref().is_some_and(|l| l.sheet.pane.hwnd == hwnd) {
            return self.list_mouse(k, p);
        }
        let Some(n) = self.widgets.iter().position(|w| w.hwnd == hwnd && !w.leaving) else { return };
        let m = &self.monitors[self.widgets[n].mon];
        let (r, s) = (self.widgets[n].target(), m.s);
        let at = ((p.x - m.rect.left) as f32 / s - r[0], (p.y - m.rect.top) as f32 / s - r[1]);
        // Around it is only its shadow.
        let on = at.0 >= 0.0 && at.1 >= 0.0 && at.0 < r[2] && at.1 < r[3];
        match k {
            Mouse::Move | Mouse::Leave => {
                let on = on && k == Mouse::Move;
                let hot = if on { self.widgets[n].button(at).map(|b| (b, false)) } else { None };
                pointer::shape(if on { IDC_HAND } else { IDC_ARROW });
                let w = &mut self.widgets[n];
                if w.hot != hot {
                    (w.hot, w.dirty) = (hot, true);
                }
            }
            Mouse::Down if on => {
                let mon = self.widgets[n].mon;
                let w = &mut self.widgets[n];
                let b = w.button(at);
                let act = b.and_then(|b| if let Op::Press { act, .. } = &w.ops[b] { Some(act.clone()) } else { None });
                // Only the button gives way, not the whole widget.
                match b {
                    Some(b) => (w.hot, w.dirty) = (Some((b, true)), true),
                    None => w.press.to = 1.0,
                }
                self.hold = Some(Hold { id: w.item.id, grip: at, from: p, moved: false, fresh: false, act });
                unsafe { SetCapture(hwnd) };
                self.wall(mon);
            }
            Mouse::Right if on => self.open_menu(n, p),
            _ => {}
        }
    }
    /// Does what a widget, or a part of it, is there for.
    fn act(&mut self, n: usize, action: &str) {
        let bar = |what: usize| unsafe {
            let h = FindWindowW(w!("UltraBarInput"), None).ok()?;
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid);
            PostMessageW(Some(h), message(BAR), WPARAM(what), LPARAM(0)).ok()
        };
        let open = |what: &str| {
            let what = HSTRING::from(what);
            // It may take a moment.
            std::thread::spawn(move || unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                ShellExecuteW(None, None, &what, None, None, SW_SHOWNORMAL);
            });
        };
        let (what, with) = action.split_once(':').unwrap_or((action, ""));
        match what {
            "discord.open" => open("discord://-/"),
            "discord.mute" => live::tell(self.input, 1),
            "discord.deafen" => live::tell(self.input, 2),
            "discord.leave" => live::tell(self.input, 3),
            // Where the number of the app is missing, only the settings help.
            "discord.connect" => {
                let asks = live::SAID.lock().unwrap().as_ref().is_some_and(|s| ["ask", "denied", "error"].contains(&s["state"].as_str().unwrap_or("")));
                if asks {
                    live::tell(self.input, 4);
                } else if self.prefix.first().is_some_and(|p| p == "--widgets") {
                    let _ = std::env::current_exe().and_then(|e| std::process::Command::new(e).args(["--settings", "island_shows"]).spawn());
                }
            }
            "valorant.play" => live::play(Riot::Valorant),
            "valorant.status" => open(&format!("https://status.riotgames.com/valorant?region={}&locale=en_US", live::place(Riot::Valorant))),
            "league.play" => live::play(Riot::League),
            "league.status" => open(&format!("https://status.riotgames.com/lol?region={}&locale=en_US", live::place(Riot::League))),
            "steam.news" => {
                let id = live::POSTS.lock().unwrap().as_ref().map(|p| p.0);
                open(&id.map_or("steam://open/games".into(), |id| format!("https://store.steampowered.com/news/app/{id}")));
            }
            "steam.open" => open("steam://open/games"),
            "steam.play" => {
                let known = live::STEAM.lock().unwrap().as_ref().and_then(|s| s.0.as_ref().map(|g| g.iter().any(|g| g.id.to_string() == with)));
                if known == Some(true) {
                    open(&format!("steam://rungameid/{with}"));
                }
            }
            "music.toggle" => self.src.music(media::Cmd::Toggle),
            "music.previous" => self.src.music(media::Cmd::Prev),
            "music.next" => self.src.music(media::Cmd::Next),
            // Only what the bar itself has noted.
            "unread.open" => {
                let known = live::UNREAD.lock().unwrap().as_deref().and_then(crate::apps::badges).is_some_and(|l| l.iter().any(|b| b.key == with));
                if known {
                    open(with);
                }
            }
            "clock" => {
                if bar(0).is_none() {
                    open("ms-clock:");
                }
            }
            // The widget says that it does not know where we are, and here that can be changed.
            "weather" if self.src.lost() => open("ms-settings:privacy-location"),
            "weather" => {
                if bar(1).is_none() {
                    open("https://www.yr.no");
                }
            }
            "tasks" => {
                let whole = self.prefix.first().is_some_and(|p| p == "--widgets");
                let ours = || std::process::Command::new(std::env::current_exe()?).arg("--tasks").spawn();
                if !(whole && self.cfg.tasks && ours().is_ok()) {
                    open("taskmgr.exe");
                }
            }
            "network" => open("ms-settings:network-status"),
            "power" if self.widgets[n].uses().contains("devices") => open("ms-settings:bluetooth"),
            "power" => open("ms-settings:powersleep"),
            "reminders" => self.open_list(n),
            "files" => {
                let whole = self.prefix.first().is_some_and(|p| p == "--widgets");
                let ours = || std::process::Command::new(std::env::current_exe()?).arg("--files").spawn();
                if !(whole && self.cfg.files && ours().is_ok()) {
                    open("shell:MyComputerFolder");
                }
            }
            _ => {}
        }
    }

    // --- reminders

    fn open_list(&mut self, n: usize) {
        // The click that opens it may also have closed it just now.
        if let Some(l) = self.list.as_mut().filter(|l| !l.sheet.closing()) {
            return l.sheet.close();
        }
        if let Some(l) = self.list.take() {
            hide(l.sheet.pane.hwnd);
        }
        let (mon, by) = (self.widgets[n].mon, self.widgets[n].target());
        let made = self.panel().and_then(|h| List::new(h, &self.monitors[mon].screen(), by, &self.src.list, self.cfg.glass, self.sk).inspect_err(|_| hide(h)));
        match made {
            Ok(l) => {
                show(l.sheet.pane.hwnd);
                self.list = Some(l);
            }
            Err(e) => log(&format!("reminders: {:?}", e.code())),
        }
    }
    fn list_mouse(&mut self, k: Mouse, p: POINT) {
        let Some(l) = &mut self.list else { return };
        l.over(p);
        match k {
            Mouse::Move => pointer::shape(match l.sheet.hot {
                Some(Key::Write) => IDC_IBEAM,
                Some(_) => IDC_HAND,
                None => IDC_ARROW,
            }),
            Mouse::Leave => l.sheet.hot = None,
            Mouse::Down => {
                if l.sheet.press() == Some(Key::Write) {
                    l.aim(p);
                }
            }
            Mouse::Up => match l.sheet.release() {
                Some(Key::Close) => l.sheet.close(),
                Some(Key::Tick(id)) => {
                    l.tick(id);
                    self.list_changed();
                }
                _ => {}
            },
            _ => {}
        }
    }
    fn list_changed(&mut self) {
        let Some(l) = &self.list else { return };
        self.src.list = l.open();
        write("reminders.json", &reminders::write(&self.src.list));
        self.refresh(|w| w.uses().contains("reminders"));
    }
    /// A key for the list; false when it is not open.
    fn list_key(&mut self, k: VIRTUAL_KEY) -> bool {
        let Some(l) = self.list.as_mut().filter(|l| !l.sheet.closing()) else { return false };
        let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        match k {
            VK_ESCAPE => l.sheet.close(),
            VK_RETURN => {
                if l.add() {
                    self.list_changed();
                }
            }
            _ => {
                l.field.key(l.sheet.pane.hwnd, k, down(VK_CONTROL) && !down(VK_MENU), down(VK_SHIFT));
                l.typed();
            }
        }
        true
    }
    fn list_char(&mut self, c: u16) {
        let Some(l) = self.list.as_mut().filter(|l| !l.sheet.closing()) else { return };
        let signs: Vec<u16> = self.half.take().into_iter().chain([c]).collect();
        if (0xd800..0xdc00).contains(&c) {
            self.half = Some(c);
        } else if let Ok(s) = String::from_utf16(&signs) {
            if !s.chars().any(|c| c.is_control()) {
                l.field.insert(&s);
                l.typed();
            }
        }
    }

    // --- panels

    fn panel(&self) -> Result<HWND> {
        unsafe { CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, PANEL, w!("Widgety"), WS_POPUP, 0, 0, 1, 1, None, None, Some(GetModuleHandleW(None)?.into()), None) }
    }
    fn open_gallery(&mut self) {
        if self.gallery.as_ref().is_some_and(|g| g.waits) {
            return;
        }
        if let Some(g) = self.gallery.as_ref().filter(|g| !g.sheet.closing()) {
            let _ = unsafe { SetForegroundWindow(g.sheet.pane.hwnd) };
            return;
        }
        if let Some(g) = self.gallery.take() {
            hide(g.sheet.pane.hwnd);
        }
        if let Some(m) = &mut self.menu {
            m.sheet.close();
        }
        // It grows out of the dock. Where there is none, it comes up where the pointer is.
        let dock = home::dock();
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        if let Some(d) = &dock {
            p = POINT { x: (d.glass.left + d.glass.right) / 2, y: (d.glass.top + d.glass.bottom) / 2 };
        }
        let mon = self.monitor_at(p);
        self.wall(mon);
        let m = &self.monitors[mon];
        let base = m.area[1] + m.area[3] + GAP;
        let made = self.panel().and_then(|h| {
            let g = Gallery::new(h, self.input, &m.screen(), dock, base, self.defs.clone(), self.cfg.glass, self.sk);
            g.and_then(|mut g| g.first().map(|_| g)).inspect_err(|_| hide(h))
        });
        match made {
            Ok(mut g) => {
                // Coming to the front puts it over the icons of the dock for a moment, which nobody
                // is to see.
                cloak(g.sheet.pane.hwnd, true);
                show(g.sheet.pane.hwnd);
                g.arrive();
                cloak(g.sheet.pane.hwnd, false);
                g.front = own(unsafe { GetForegroundWindow() });
                self.gallery = Some(g);
            }
            Err(e) => log(&format!("gallery: {:?}", e.code())),
        }
    }
    fn gallery_mouse(&mut self, k: Mouse, p: POINT) {
        let Some(g) = &mut self.gallery else { return };
        match k {
            Mouse::Move => {
                // Pulled away from its place: it goes along as a real widget.
                if let Some(Key::Size(s)) = g.sheet.down.filter(|d| g.sheet.hot == Some(*d) || g.sheet.hot.is_none()) {
                    if self.hold.is_none() {
                        let from = g.pressed;
                        if (p.x - from.x).abs().max((p.y - from.y).abs()) as f32 > 6.0 * g.sheet.pane.s {
                            let (grip, def) = (g.grip(s, from), g.def().clone());
                            g.sheet.down = None;
                            g.sheet.release();
                            // The desktop is free for it, and the gallery comes again afterwards.
                            g.close();
                            g.waits = true;
                            let size = s.dips();
                            return self.pull(def, s, (grip.0 * size.0, grip.1 * size.1), p);
                        }
                    }
                }
                g.over(p);
                pointer::shape(if g.sheet.hot.is_some() { IDC_HAND } else { IDC_ARROW });
            }
            Mouse::Leave => g.sheet.hot = None,
            Mouse::Down => {
                g.over(p);
                g.pressed = p;
                if g.sheet.press().is_some() {
                    unsafe { SetCapture(g.sheet.pane.hwnd) };
                }
            }
            Mouse::Up => {
                g.over(p);
                let key = g.sheet.release();
                let _ = unsafe { ReleaseCapture() };
                match key {
                    Some(Key::Close) => g.close(),
                    Some(Key::Pick(n)) => g.pick(n),
                    Some(Key::Size(s)) => {
                        let def = g.def().clone();
                        let r = g.sheet.pane.area;
                        self.put(def, s, self.monitor_at(POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 }));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    fn new_item(&self, d: &Def, size: Size, mon: usize) -> Item {
        Item { id: self.next_id(), widget: d.id.clone(), size, monitor: self.monitors[mon].name.clone(), right: false, x: 0.0, y: 0.0, options: Map::new() }
    }
    /// Adds one at the first free place.
    fn put(&mut self, d: Rc<Def>, size: Size, mon: usize) {
        let mut i = self.new_item(&d, size, mon);
        let m = &self.monitors[mon];
        let r = place::free(size.dips(), m.area, &self.others(mon, i.id), &self.icons(mon), self.cfg.grid);
        i.set(r, m.width());
        self.add(i, d, false);
        self.settle(mon, r);
        self.save();
        self.tell();
    }
    fn settle(&mut self, mon: usize, r: R) {
        if let Some(w) = self.widgets.last_mut() {
            w.mon = mon;
            w.jump(r);
        }
        self.check();
        self.refresh(|_| true);
    }
    /// One that hangs on the pointer already.
    fn pull(&mut self, d: Rc<Def>, size: Size, grip: (f32, f32), p: POINT) {
        let mon = self.monitor_at(p);
        let i = self.new_item(&d, size, mon);
        let id = i.id;
        let (m, (w, h)) = (&self.monitors[mon], size.dips());
        let r = [(p.x - m.rect.left) as f32 / m.s - grip.0, (p.y - m.rect.top) as f32 / m.s - grip.1, w, h];
        self.add(i, d, true);
        let before = self.widgets.len();
        self.settle(mon, r);
        if let Some(w) = self.widgets.get_mut(before - 1) {
            w.hidden = false;
            w.show.x = 0.4;
            let _ = unsafe { SetWindowPos(w.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        }
        self.hold = Some(Hold { id, grip, from: p, moved: true, fresh: true, act: None });
        self.drag(p);
        self.refresh(|w| w.item.id == id);
    }

    fn open_menu(&mut self, n: usize, p: POINT) {
        if let Some(m) = self.menu.take() {
            hide(m.sheet.pane.hwnd);
        }
        let (mon, w) = (self.widgets[n].mon, &self.widgets[n]);
        let made = self.panel().and_then(|h| Menu::new(h, &self.monitors[mon].screen(), p, &w.item, w.def.clone(), self.cfg.glass, self.sk).inspect_err(|_| hide(h)));
        match made {
            Ok(m) => {
                show(m.sheet.pane.hwnd);
                self.menu = Some(m);
            }
            Err(e) => log(&format!("menu: {:?}", e.code())),
        }
        // Another size will need it.
        self.wall(mon);
    }
    fn menu_mouse(&mut self, k: Mouse, p: POINT) {
        let Some(m) = &mut self.menu else { return };
        match k {
            Mouse::Move => {
                m.over(p);
                pointer::shape(if m.sheet.hot.is_some() { IDC_HAND } else { IDC_ARROW });
            }
            Mouse::Leave => m.sheet.hot = None,
            Mouse::Down => {
                m.over(p);
                m.sheet.press();
            }
            Mouse::Up => {
                m.over(p);
                let (id, key) = (m.id, m.sheet.release());
                let Some(n) = self.widgets.iter().position(|w| w.item.id == id && !w.leaving) else { return m.sheet.close() };
                match key {
                    Some(Key::Size(s)) => {
                        m.size = s;
                        m.sheet.close();
                        self.resize(n, s);
                    }
                    Some(Key::Switch(i)) => {
                        m.on[i] = !m.on[i];
                        if let Some(k) = m.key(i) {
                            self.widgets[n].item.options.insert(k.into(), m.on[i].into());
                            self.widgets[n].dirty = true;
                            self.save();
                            self.refresh(|w| w.item.id == id);
                        }
                    }
                    Some(Key::Gallery) => self.open_gallery(),
                    Some(Key::Remove) => {
                        m.sheet.close();
                        self.remove(n);
                        self.save();
                        self.tell();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    fn remove(&mut self, n: usize) {
        let w = &mut self.widgets[n];
        w.leaving = true;
        w.show.aim(0.0, 3.0);
        // The last one that shows how long programs are used: nothing about it is kept any more.
        let was = self.widgets[n].watches();
        if was && self.quit.is_none() && !self.widgets.iter().any(|w| !w.leaving && w.watches()) {
            self.refresh(|_| false);
            screen::forget();
        }
        if self.quit.is_none() && self.widgets[n].uses().contains("games") && !self.widgets.iter().any(|w| !w.leaving && w.uses().contains("games")) {
            screen::forget_games();
        }
    }
    fn resize(&mut self, n: usize, size: Size) {
        let w = &self.widgets[n];
        if w.item.size == size {
            return;
        }
        let (mon, id, from) = (w.mon, w.item.id, w.target());
        let (nw, nh) = size.dips();
        // The side nearer to the edge of the screen stays where it is.
        let x = if w.item.right { from[0] + from[2] - nw } else { from[0] };
        let others = self.others(mon, id);
        let (m, w) = (&self.monitors[mon], &mut self.widgets[n]);
        let r = place::nearest([x, from[1], nw, nh], m.area, &others, self.cfg.grid);
        w.old = Some((std::mem::take(&mut w.ops), w.item.size.dips()));
        w.blend = 0.0;
        w.item.size = size;
        w.go(r);
        w.item.set(r, m.width());
        w.dirty = true;
        self.save();
        self.tell();
        self.refresh(|w| w.item.id == id);
    }

    fn event(&mut self, e: Event) {
        match e {
            Event::Mouse(h, k, p) => self.mouse(h, k, p),
            Event::Timer(CLOCK) => self.tick(),
            Event::Timer(CHECK) => {
                let _ = unsafe { KillTimer(Some(self.input), CHECK) };
                self.check();
            }
            Event::Timer(LAYOUT) => {
                let _ = unsafe { KillTimer(Some(self.input), LAYOUT) };
                self.monitors = monitors(self.cfg.dock);
                self.studios.clear();
                self.new_paper();
                self.arrange(false);
                self.check();
                self.refresh(|_| true);
            }
            Event::Data => self.refresh(|_| true),
            Event::Call => self.refresh(|w| w.uses().contains("discord")),
            Event::Load => {
                self.src.sampled();
                self.check();
                self.refresh(|w| w.uses().contains("system"));
            }
            Event::Wall => {
                for (mon, n, p) in WALLS.lock().unwrap().drain(..) {
                    if n == self.paper && mon < self.walls.len() {
                        self.walls[mon] = Wall::Ready(p.map(Rc::new), Instant::now());
                    }
                }
                self.last = Instant::now();
            }
            Event::Paper => {
                self.new_paper();
                self.refresh(|_| true);
            }
            Event::Settings => {
                let new = read_config();
                if !new.on {
                    QUEUE.with_borrow_mut(|q| q.push(Event::Quit(true)));
                    return;
                }
                let old = std::mem::replace(&mut self.cfg, new);
                if old != self.cfg {
                    self.setup();
                    for w in &mut self.widgets {
                        if let Some(d) = self.defs.iter().find(|d| d.id == w.item.widget) {
                            w.def = d.clone();
                        }
                        w.made = None;
                        w.dirty = true;
                    }
                    menu_entry(&self.prefix, self.sk);
                    if old.grid != self.cfg.grid {
                        if self.cfg.grid {
                            self.arrange(false);
                        }
                        self.keep();
                    }
                    if old.dock != self.cfg.dock {
                        self.timer(LAYOUT, 400);
                    }
                    self.refresh(|_| true);
                }
            }
            Event::Colour => {
                if let Some(c) = self.cfg.accent.or_else(crate::accent_windows::read) {
                    draw::set_accent(c);
                }
                self.widgets.iter_mut().for_each(|w| w.dirty = true);
                self.refresh(|_| true);
            }
            // Windows and our bars take a moment to agree.
            Event::Screens => self.timer(LAYOUT, 700),
            // Such as by a click on the empty desktop, which brings all of them back.
            Event::Restored => self.gallery.iter_mut().for_each(|g| g.leave()),
            Event::Front => {
                self.check();
                // Again when the windows have finished moving.
                self.timer(CHECK, 450);
            }
            Event::Gallery => self.open_gallery(),
            Event::Key(k) if self.list_key(VIRTUAL_KEY(k)) => {}
            Event::Char(c) => self.list_char(c),
            Event::Wheel(d) => {
                if let Some(l) = &mut self.list {
                    l.wheel(d);
                } else if let Some(g) = &mut self.gallery {
                    g.wheel(d);
                }
            }
            Event::Key(k) => match VIRTUAL_KEY(k) {
                VK_ESCAPE => {
                    if let Some(m) = &mut self.menu {
                        m.sheet.close();
                    } else if let Some(g) = &mut self.gallery {
                        g.close();
                    }
                }
                VK_UP | VK_DOWN => {
                    if let Some(g) = &mut self.gallery {
                        g.pick(if k == VK_DOWN.0 { g.at + 1 } else { g.at.wrapping_sub(1) });
                    }
                }
                _ => {}
            },
            Event::Away(h) => {
                if let Some(m) = self.menu.as_mut().filter(|m| m.sheet.pane.hwnd.0 as isize == h) {
                    m.sheet.close();
                }
                if let Some(l) = self.list.as_mut().filter(|l| l.sheet.pane.hwnd.0 as isize == h) {
                    l.sheet.close();
                }
                // The gallery stays while widgets are put on the desktop.
                let f = unsafe { GetForegroundWindow() };
                if let Some(g) = self.gallery.as_mut().filter(|g| g.sheet.pane.hwnd.0 as isize == h) {
                    if !f.is_invalid() && !own(f) && !is_desktop(f) {
                        g.leave();
                    }
                }
            }
            Event::Display(on) => {
                self.lit = on;
                self.refresh(|_| true);
            }
            Event::Woke => {
                self.src.again();
                self.minute = u16::MAX;
                self.tick();
            }
            _ => {}
        }
    }
}
fn show(h: HWND) {
    unsafe {
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
    }
}
fn cloak(h: HWND, on: bool) {
    let on = BOOL::from(on);
    let _ = unsafe { DwmSetWindowAttribute(h, DWMWA_CLOAK, &on as *const _ as _, 4) };
}
fn hide(h: HWND) {
    let _ = unsafe { DestroyWindow(h) };
}

// --- the entry in the menu of the desktop

const ENTRY: &str = r"Software\Classes\DesktopBackground\Shell\UltraAccessories.Widgets";
fn menu_entry(prefix: &[String], sk: bool) {
    let add = || -> windows_registry::Result<()> {
        let k = windows_registry::CURRENT_USER.create(ENTRY)?;
        k.set_string("MUIVerb", if sk { "Upraviť widgety" } else { "Edit Widgets" })?;
        k.set_string("Position", "Top")?;
        let exe = std::env::current_exe().unwrap_or_default();
        let part: String = prefix.iter().map(|p| format!("{p} ")).collect();
        k.create("command")?.set_string("", format!("\"{}\" {part}--gallery", exe.display()))
    };
    if let Err(e) = add() {
        log(&format!("menu of the desktop: {:?}", e.code()));
    }
}
fn clean() {
    let _ = windows_registry::CURRENT_USER.remove_tree(ENTRY);
    let _ = std::fs::remove_file(data_dir().join("widgets.areas.txt"));
    if let Ok(h) = unsafe { FindWindowW(w!("UltraDesktopInput"), None) } {
        let _ = unsafe { PostMessageW(Some(h), message(AREAS), WPARAM(0), LPARAM(0)) };
    }
}

fn run(prefix: &[&str], gallery: bool) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let cfg = read_config();
        // Another copy: a newer one takes over, a call for the gallery is passed on.
        if let Ok(h) = FindWindowW(INPUT, None) {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if gallery {
                let _ = AllowSetForegroundWindow(pid);
                return PostMessageW(Some(h), message(OPEN), WPARAM(0), LPARAM(0));
            }
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
            for _ in 0..60 {
                if FindWindowW(INPUT, None).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        if !cfg.on {
            clean();
            return Ok(());
        }
        let i: HINSTANCE = GetModuleHandleW(None)?.into();
        for (name, p) in [(INPUT, proc as unsafe extern "system" fn(_, _, _, _) -> _), (WIDGET, face), (PANEL, face)] {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(p), hInstance: i, lpszClassName: name, ..Default::default() });
        }
        let input = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, INPUT, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(i), None)?;
        let _ = RegisterPowerSettingNotification(input.into(), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        for (a, b) in [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND), (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND)] {
            SetWinEventHook(a, b, None, Some(front), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        let monitors = monitors(cfg.dock);
        let mut a = App {
            input,
            prefix: prefix.iter().map(|p| p.to_string()).filter(|p| p != "--").collect(),
            sk: true,
            still: false,
            defs: vec![],
            src: sources::Sources::new(input, DATA),
            walls: monitors.iter().map(|_| Wall::None).collect(),
            monitors,
            paper: 0,
            paper_at: wall::stamp(),
            studios: vec![],
            widgets: vec![],
            strange: vec![],
            hold: None,
            mark: None,
            gallery: None,
            menu: None,
            list: None,
            half: None,
            last: Instant::now(),
            minute: u16::MAX,
            lit: true,
            areas: String::new(),
            quit: None,
            cfg,
        };
        a.setup();
        menu_entry(&a.prefix, a.sk);
        a.load();
        // From now on what the user has is in the file, also when all are removed.
        a.save();
        a.tick();
        if gallery {
            a.open_gallery();
        }
        let mut m = MSG::default();
        let mut busy = true;
        loop {
            let began = Instant::now();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            for e in QUEUE.take() {
                if !busy {
                    a.last = Instant::now() - Duration::from_millis(8);
                    busy = true;
                }
                match e {
                    Event::Quit(true) if a.quit.is_none() => {
                        a.save();
                        screen::keep();
                        a.quit = Some(Instant::now());
                        (0..a.widgets.len()).for_each(|n| a.remove(n));
                        a.gallery.iter_mut().for_each(|g| {
                            g.waits = false;
                            g.close()
                        });
                        a.menu.iter_mut().for_each(|g| g.sheet.close());
                        a.list.iter_mut().for_each(|g| g.sheet.close());
                    }
                    Event::Quit(false) => {
                        a.save();
                        screen::keep();
                        return Ok(());
                    }
                    e if a.quit.is_none() => a.event(e),
                    _ => {}
                }
            }
            if busy {
                busy = a.step();
            }
            if a.quit.is_some_and(|t| !busy || t.elapsed() > Duration::from_millis(700)) {
                a.widgets.clear();
                clean();
                let _ = DestroyWindow(input);
                return Ok(());
            }
            if busy {
                // At the pace of the display, and never as fast as the processor can.
                let _ = DwmFlush();
                let left = Duration::from_millis(5).saturating_sub(began.elapsed());
                if !left.is_zero() {
                    std::thread::sleep(left);
                }
            } else if QUEUE.with_borrow(|q| q.is_empty()) {
                MsgWaitForMultipleObjectsEx(None, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
    }
}

/// `prefix` holds the arguments with which the program that contains this one gets here again.
pub fn main(prefix: &[&str], args: &[String]) {
    #[cfg(feature = "shots")]
    if args.first().is_some_and(|a| a == "--shots") {
        return crate::shots::run(&args[1]).unwrap();
    }
    let gallery = args.first().is_some_and(|a| a == "--gallery");
    if !gallery {
        let _ = std::fs::rename(data_dir().join("widgets.log"), data_dir().join("widgets.old.log"));
    }
    std::panic::set_hook(Box::new(|p| log(&format!("crash: {p}"))));
    if let Err(e) = run(prefix, gallery) {
        log(&format!("stopped: {:?}", e.code()));
    }
}
