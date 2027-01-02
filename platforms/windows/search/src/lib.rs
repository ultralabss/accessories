//! Ultra Search: one glass box in the middle of the screen that finds programs, files and
//! settings. The Windows key and the search button of the top bar open it instead of Start.
#![allow(clippy::too_many_arguments)]

mod calc;
#[path = "../../viewer/src/types.rs"]
mod viewer;
#[path = "../../text/src/types.rs"]
mod text;
mod clips;
#[path = "../../island/src/capture.rs"]
mod capture;
mod config;
mod field;
mod files;
mod find;
#[allow(dead_code)]
#[path = "../../island/src/fullscreen.rs"]
mod fullscreen;
#[allow(dead_code)]
#[path = "../../island/src/gfx.rs"]
mod gfx;
mod groups;
mod icons;
mod key;
#[allow(dead_code)]
#[path = "../../bar/src/icons.rs"]
mod lucide;
mod pages;
mod plan;
mod power;
mod programs;
mod settings;
#[cfg(feature = "shots")]
mod shots;
#[allow(dead_code)]
#[path = "../../island/src/slide.rs"]
mod slide;
#[path = "../../island/src/snap.rs"]
mod snap;
#[allow(dead_code)]
#[path = "../../bar/src/apps.rs"]
mod apps;
#[allow(dead_code)]
#[path = "../../bar/src/draw.rs"]
mod draw;
#[path = "../../ui/accent.rs"]
mod accent;
#[path = "../../ui/controls.rs"]
mod controls;
#[path = "../../ui/pointer.rs"]
mod pointer;
mod snips;
mod start;
#[allow(dead_code)]
#[path = "../../bar/src/surface.rs"]
mod surface;
mod tools;
mod vault;
mod view;

use config::Config;
use draw::{Spring, View};
use field::Field;
use files::{Found, Index, Root};
use programs::{Program, Usage};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, Sender},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use surface::{height, width, Surface};
use pages::{line, Mode, Places, Thing};
use view::{Do, Item, Layout, Look, Morph, Pic, Power, MARGIN, W};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Globalization::GetUserDefaultLocaleName,
        Graphics::Gdi::*,
        System::{Com::*, LibraryLoader::GetModuleHandleW, Power::SetSuspendState, Shutdown::LockWorkStation, Threading::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

/// The box. `WM_CLOSE` to a window of this class quits the program.
pub const CLASS: PCWSTR = w!("UltraSearch");
const WM_BACKGROUND: u32 = WM_APP + 1;
const WM_ICON: u32 = WM_APP + 2;
const WM_NEWS: u32 = WM_APP + 3;
const WM_CLIPS: u32 = WM_APP + 5;
const HOTKEY: i32 = 1;
/// The clipboard's history is laid out by so many.
const SCREENFUL: usize = 150;
/// How long to wait for the first picture of the desktop.
const PATIENCE: Duration = Duration::from_millis(90);

pub fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn log(s: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("search.log")) {
        let _ = writeln!(f, "{s}");
    }
}
/// Sent, not posted, by the bar and the dock: opens or closes the box. Answers 0 while the
/// search is switched off, 1 otherwise.
pub fn toggle_message() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.Search")) })
}

static SLOVAK: AtomicBool = AtomicBool::new(false);
static ON: AtomicBool = AtomicBool::new(false);
pub fn slovak() -> bool {
    SLOVAK.load(Ordering::Relaxed)
}
fn t(sk: &'static str, en: &'static str) -> &'static str {
    if slovak() { sk } else { en }
}
fn set_language(lang: &str) {
    let mut b = [0u16; 85];
    unsafe { GetUserDefaultLocaleName(&mut b) };
    SLOVAK.store(lang == "sk" || lang != "en" && b[0] == b's' as u16 && b[1] == b'k' as u16, Ordering::Relaxed);
}

// The window procedure only queues; the main loop owns all state, so nested messages never re-enter it.
struct Event {
    m: u32,
    w: WPARAM,
    l: LPARAM,
    ctrl: bool,
    shift: bool,
}
thread_local! {
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
}

extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let push = || {
        let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        EVENTS.with_borrow_mut(|q| q.push_back(Event { m, w, l, ctrl: down(VK_CONTROL), shift: down(VK_SHIFT) }));
    };
    match m {
        WM_CHAR | WM_KEYDOWN | WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_RBUTTONUP | WM_MOUSEWHEEL | WM_ACTIVATE | WM_HOTKEY | WM_BACKGROUND | WM_ICON | WM_NEWS | WM_CLIPS | key::WM_SHOT => {
            push();
            // Windows gives the keyboard to the window on activation.
            if m == WM_ACTIVATE { unsafe { DefWindowProcW(h, m, w, l) } } else { LRESULT(0) }
        }
        // Alt+F4 closes the box, not the program.
        WM_SYSCOMMAND if w.0 & 0xfff0 == SC_CLOSE as usize => {
            push();
            LRESULT(0)
        }
        WM_SETCURSOR if l.0 as u16 as u32 == HTCLIENT => pointer::answer(),
        // Alt with a letter would only beep.
        WM_SYSCHAR => LRESULT(0),
        WM_DISPLAYCHANGE => {
            push();
            LRESULT(0)
        }
        WM_CLOSE => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ if m == toggle_message() => {
            let on = ON.load(Ordering::Relaxed);
            if on {
                push();
            }
            LRESULT(on as isize)
        }
        // Whoever turns the computer off before its time does not want it restarted later.
        WM_ENDSESSION => {
            if w.0 != 0 {
                plan::remove();
            }
            LRESULT(0)
        }
        _ if m == plan::message() || m == config::changed_message() => {
            push();
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}

/// What the other threads have found.
#[derive(Default)]
struct News {
    programs: Option<(Vec<Program>, HashMap<String, u32>)>,
    recent: Option<Vec<PathBuf>>,
    /// The question and its files.
    files: Option<(String, Vec<Found>)>,
    places: Option<Places>,
    extras: Option<(Vec<(String, String)>, Vec<String>)>,
    folder: Option<(PathBuf, Vec<Thing>)>,
    services: Option<Vec<tools::Service>>,
    store: Option<(String, Option<Vec<tools::Package>>)>,
}
type Board = Arc<Mutex<News>>;

enum Ask {
    /// Programs and files opened lately.
    Lists,
    /// What the answer is marked with, the query, and the folder to stay in.
    Find(String, String, Option<PathBuf>, files::Kind),
    Folder(PathBuf),
    Services,
}
/// Answers questions one after another; of several searches only the last one counts.
fn librarian(owner: isize, rx: Receiver<Ask>, board: Board, shelf: Arc<Mutex<Vec<Arc<Index>>>>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let tell = || drop(unsafe { PostMessageW(Some(HWND(owner as _)), WM_NEWS, WPARAM(0), LPARAM(0)) });
    while let Ok(first) = rx.recv() {
        let (mut lists, mut find, mut folder, mut services) = (false, None, None, false);
        for a in std::iter::once(first).chain(rx.try_iter()) {
            match a {
                Ask::Lists => lists = true,
                Ask::Find(k, q, u, kind) => find = Some((k, q, u, kind)),
                Ask::Folder(p) => folder = Some(p),
                Ask::Services => services = true,
            }
        }
        if let Some(p) = folder {
            let l = pages::folder(&p);
            board.lock().unwrap().folder = Some((p, l));
            tell();
        }
        if services {
            let l = tools::services();
            board.lock().unwrap().services = Some(l);
            tell();
        }
        if let Some((k, q, under, kind)) = find {
            let all = shelf.lock().unwrap().clone();
            let f = files::search(&all, &q, under.as_deref(), kind, if kind == files::Kind::All { 40 } else { 60 });
            board.lock().unwrap().files = Some((k, f));
            tell();
        }
        if lists {
            let r = programs::recent(3);
            board.lock().unwrap().recent = Some(r);
            tell();
            let p = programs::list();
            board.lock().unwrap().programs = Some((p, programs::windows_counts()));
            tell();
            let (p, e) = (pages::places(), (tools::terminals(), tools::remotes()));
            let mut b = board.lock().unwrap();
            (b.places, b.extras) = (Some(p), Some(e));
            drop(b);
            tell();
        }
    }
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default())
}
/// The user's folder first, then all built-in disks.
fn roots() -> Vec<Root> {
    let mut r = vec![Root { path: home(), system: false }];
    let own = std::env::var("SystemDrive").unwrap_or("C:".into());
    for c in 'A'..='Z' {
        let d = format!("{c}:\\");
        if unsafe { windows::Win32::Storage::FileSystem::GetDriveTypeW(&HSTRING::from(&d)) } == 3 {
            r.push(Root { system: own.starts_with(c), path: d.into() });
        }
    }
    r
}
/// Keeps the index. On every message that finds it older than a moment, it looks which folders
/// have changed and reads only those.
fn collector(rx: Receiver<()>, shelf: Arc<Mutex<Vec<Arc<Index>>>>) {
    const OLD: Duration = Duration::from_secs(20);
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST);
    }
    // Something to search in while the disks are read.
    *shelf.lock().unwrap() = vec![Arc::new(Index::read(&[Root { path: home(), system: false }], 3))];
    let mut x = Arc::new(Index::default());
    let mut turn = 0;
    loop {
        let start = Instant::now();
        // The first time gives way to other programs at the disk too.
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), if turn == 0 { THREAD_MODE_BACKGROUND_BEGIN } else { THREAD_PRIORITY_LOWEST }) };
        let (new, read) = Index::update(&x, &roots(), 30);
        if turn == 0 {
            let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END) };
        }
        x = Arc::new(new);
        if turn < 5 {
            log(&format!("files: {}, {read} folders read, {} ms", x.len(), start.elapsed().as_millis()));
        }
        turn += 1;
        // Switched off meanwhile.
        if rx.try_recv() == Err(std::sync::mpsc::TryRecvError::Disconnected) {
            return;
        }
        *shelf.lock().unwrap() = vec![x.clone()];
        let done = Instant::now();
        loop {
            if rx.recv().is_err() {
                return;
            }
            if done.elapsed() > OLD {
                break;
            }
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Page {
    Home,
    All,
    Results,
    Store,
    /// Quick places, or a folder.
    Files(Option<PathBuf>),
    Clip,
    /// Text shortcuts, one of them, and where its text and name are typed.
    Snips,
    Snip(u64),
    SnipText,
    SnipName,
    Services,
    Load,
    /// Programs of one group, in the Windows look.
    Group(usize),
}
impl Page {
    /// Its button beside the field.
    fn tool(&self) -> Option<usize> {
        match self {
            Page::Store => Some(0),
            Page::Files(_) => Some(1),
            Page::Clip => Some(3),
            _ => None,
        }
    }
    /// Typing on these stays there.
    fn own(&self) -> bool {
        !matches!(self, Page::Home | Page::All | Page::Results | Page::Group(_))
    }
}

struct App {
    hwnd: HWND,
    cfg: Config,
    surf: Surface,
    monitor: RECT,
    /// Part of the monitor the box may use.
    room: RECT,
    open: bool,
    /// Waits for the first picture of the desktop.
    waiting: Option<Instant>,
    before: HWND,
    show: Spring,
    tall: Spring,
    mark: [Spring; 4],
    marked: Spring,
    scroll: Spring,
    /// The way to the present content from the one before.
    fresh: Spring,
    morph: Morph,
    /// From which side the next content comes.
    dir: f32,
    /// The buttons beside the field.
    tools: controls::Feels<usize>,
    over: Option<usize>,
    field: Field,
    page: Page,
    l: Layout,
    sel: Option<usize>,
    side: bool,
    armed: Option<Instant>,
    typed: Instant,
    caret: bool,
    pointer: Option<(f32, f32)>,
    selecting: bool,
    /// The glass may be seen by a screenshot until then.
    exposed: Option<Instant>,
    programs: Vec<Program>,
    counts: HashMap<String, u32>,
    recent: Vec<PathBuf>,
    found: (String, Vec<Found>),
    windows: Vec<(isize, String, String)>,
    places: Places,
    terminals: Vec<(String, String)>,
    remotes: Vec<String>,
    folder: (PathBuf, Vec<Thing>),
    services: Vec<tools::Service>,
    store: (String, Option<Vec<tools::Package>>),
    shop: Sender<String>,
    clips: clips::Shelf,
    snips: snips::Snips,
    draft: snips::Draft,
    /// How much of the clipboard's history is laid out, and whether there is more.
    shown: usize,
    more: bool,
    meter: tools::Meter,
    load: tools::Load,
    measured: Instant,
    usage: Usage,
    board: Board,
    ask: Sender<Ask>,
    look: Option<Sender<()>>,
    shelf: Arc<Mutex<Vec<Arc<Index>>>>,
    asked: Option<Instant>,
    icons: Sender<String>,
    icon_slot: apps::IconSlot,
    pics: HashMap<String, (u32, u32, Vec<u8>)>,
    wanted: RefCell<HashSet<String>>,
    /// One picture for all files with the same ending.
    endings: HashMap<String, String>,
    win: start::State,
    menu: power::Menu,
    plan: Option<plan::Plan>,
}

/// Averages a picture down to about `side` pixels, so that hundreds of them stay small.
fn shrink((w, h, px): apps::Pixels, side: u32) -> apps::Pixels {
    let k = (w.max(h) as f32 / side as f32).max(1.0);
    if k <= 1.0 {
        return (w, h, px);
    }
    let (nw, nh) = (((w as f32 / k).round() as u32).max(1), ((h as f32 / k).round() as u32).max(1));
    let mut out = Vec::with_capacity((nw * nh * 4) as usize);
    for y in 0..nh {
        let (y0, y1) = (y * h / nh, ((y + 1) * h).div_ceil(nh).min(h));
        for x in 0..nw {
            let (x0, x1) = (x * w / nw, ((x + 1) * w).div_ceil(nw).min(w));
            let mut s = [0u32; 4];
            for v in y0..y1 {
                for u in x0..x1 {
                    let p = ((v * w + u) * 4) as usize;
                    for k in 0..4 {
                        s[k] += px[p + k] as u32;
                    }
                }
            }
            let n = (y1 - y0) * (x1 - x0);
            out.extend(s.map(|v| ((v + n / 2) / n) as u8));
        }
    }
    (nw, nh, out)
}

fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn power_items() -> [(Power, &'static str, &'static str, &'static str, &'static str); 7] {
    [
        (Power::Lock, icons::LOCK, "Zamknúť", "Lock", "lock"),
        (Power::Sleep, lucide::MOON, "Uspať", "Sleep", "spanok"),
        (Power::Restart, icons::RESTART, "Reštartovať", "Restart", "reboot"),
        (Power::Off, icons::POWER, "Vypnúť", "Shut down", "vypnut pocitac turn off"),
        (Power::Leave, icons::LOG_OUT, "Odhlásiť sa", "Sign out", "log out"),
        (Power::Hibernate, lucide::MOON, "Hibernovať", "Hibernate", "hibernacia"),
        (Power::Firmware, icons::CPU, "Reštartovať do BIOSu (UEFI)", "Restart to UEFI firmware", "bios uefi firmware"),
    ]
}
fn power_item(p: &(Power, &'static str, &'static str, &'static str, &'static str)) -> Item {
    Item { name: t(p.2, p.3).into(), detail: t("Počítač", "Computer").into(), pic: Pic::Line(p.1), act: Do::Power(p.0) }
}

/// By the name on screen, or by the start of a word of the one in the other language.
fn by_name(q: &str, sk: &str, en: &str) -> Option<i32> {
    let (own, other) = if slovak() { (sk, en) } else { (en, sk) };
    find::score(q, &find::fold(own)).max(find::score(q, &find::fold(other)).filter(|s| *s >= 600))
}

impl App {
    fn program_item(&self, p: &Program) -> Item {
        Item { name: p.name.clone(), detail: t("Aplikácia", "App").into(), pic: Pic::Shell(p.open()), act: Do::Program(p.open()) }
    }
    fn file_item(&mut self, path: PathBuf, dir: bool) -> Item {
        let whole = path.to_string_lossy().to_string();
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        // These carry a picture of their own.
        let key = if !dir && ["exe", "lnk", "ico", "url", "scr", "msi"].contains(&ext.as_str()) { whole.clone() } else { self.endings.entry(if dir { "\\".into() } else { ext }).or_insert(whole).clone() };
        let parent = path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        let own = home().to_string_lossy().to_string();
        let detail = match parent.strip_prefix(&own) {
            Some("") => own.rsplit('\\').next().unwrap_or("").to_string(),
            Some(rest) => rest.trim_start_matches('\\').replace('\\', " › "),
            None => parent.replace('\\', " › ").trim_end_matches(" › ").into(),
        };
        Item { name: path.file_name().unwrap_or_default().to_string_lossy().into(), detail, pic: Pic::Shell(key), act: Do::File(path) }
    }

    /// Programs for the first page: the most used ones, the rest by name.
    fn favourites(&self) -> Vec<Item> {
        self.ranked().into_iter().take(if self.cfg.windows_look { 14 } else { 12 }).map(|p| self.program_item(p)).collect()
    }
    fn ranked(&self) -> Vec<&Program> {
        let worth = |p: &Program| {
            let seen = |k: &str| self.counts.get(k).copied().unwrap_or(0);
            self.usage.boost(&p.open()) as u32 * 4 + seen(&p.id.to_lowercase()).max(seen(&p.name.to_lowercase())).min(2000)
        };
        let mut l: Vec<(u32, &Program)> = self.programs.iter().filter(|p| !p.minor()).map(|p| (worth(p), p)).collect();
        l.sort_by_key(|p| std::cmp::Reverse(p.0));
        l.into_iter().map(|p| p.1).collect()
    }

    /// Everything that is known at once; files come a moment later.
    fn results(&mut self) -> Layout {
        let typed = self.field.string();
        let (mode, rest) = pages::mode(&typed);
        let by_web = self.cfg.web;
        let web = |s: &str| if by_web && !s.is_empty() { vec![Item { name: s.into(), detail: t("Hľadať na webe", "Search the web").into(), pic: Pic::Line(icons::GLOBE), act: Do::Web(s.into()) }] } else { vec![] };
        let sum = |s: &str| calc::eval(s).map(|r| Item { name: r.clone(), detail: t("Enter skopíruje výsledok", "Enter copies the result").into(), pic: Pic::Line(icons::CALCULATOR), act: Do::Copy(r) });
        let q = find::fold(rest.trim());
        match mode {
            Mode::All | Mode::Settings => {}
            Mode::Run => return Layout::list(vec![("", self.run_items(rest))]),
            Mode::Web => return Layout::list(vec![("", web(rest))]),
            Mode::Sum => return Layout::list(vec![("", sum(rest).into_iter().collect())]),
            Mode::Registry => return self.registry_layout(rest),
            Mode::Windows => {
                let mut l = self.window_items(&q);
                l.sort_by_key(|i| -i.0);
                return Layout::list(vec![(t("Okná", "Windows"), l.into_iter().map(|i| i.1).collect())]);
            }
        }
        let mut top: Vec<(i32, Item)> = vec![];
        let mut list: Vec<(i32, Item)> = self
            .programs
            .iter()
            .filter_map(|p| {
                let s = find::score(&q, &p.folded).max(find::score(&q, &p.exe).map(|s| s - 20))?;
                Some((s + self.usage.boost(&p.open()) - if p.minor() { 250 } else { 0 }, self.program_item(p)))
            })
            .collect();
        list.sort_by_key(|i| -i.0);
        let mut pages: Vec<(i32, Item)> = settings::PAGES
            .iter()
            .filter_map(|p| {
                let s = by_name(&q, p.sk, p.en).max(p.also.split(' ').filter_map(|w| w.starts_with(&q).then_some(600)).next()).max(find::score(&q, p.also).filter(|_| q.contains(' ')).map(|s| s.min(550)))?;
                Some((s - 60 + self.usage.boost(p.open), Item { name: t(p.sk, p.en).into(), detail: t("Nastavenia", "Settings").into(), pic: Pic::Line(p.icon), act: Do::Page(p.open.into()) }))
            })
            .chain(power_items().iter().filter_map(|p| Some((by_name(&q, p.2, p.3).max(find::score(&q, p.4))? - 60, power_item(p)))))
            .collect();
        if mode == Mode::Settings {
            if q.is_empty() {
                pages = settings::PAGES.iter().map(|p| (0, Item { name: t(p.sk, p.en).into(), detail: t("Nastavenia", "Settings").into(), pic: Pic::Line(p.icon), act: Do::Page(p.open.into()) })).collect();
            }
            pages.sort_by_key(|i| -i.0);
            return Layout::list(vec![(t("Nastavenia", "Settings"), pages.into_iter().map(|i| i.1).collect())]);
        }
        pages.extend(self.doors(&q));
        pages.sort_by_key(|i| -i.0);
        let mut wins = self.window_items(&q);
        wins.sort_by_key(|i| -i.0);
        let mut others = self.place_items(&q);
        others.sort_by_key(|i| -i.0);
        // The last answer stays until the new one is here, without what no longer fits.
        let found: Vec<Found> = if self.cfg.files { self.found.1.clone() } else { vec![] };
        let same = self.found.0 == self.question();
        let mut docs: Vec<(i32, Item)> = vec![];
        for f in found {
            let name = find::fold(&f.path.file_name().unwrap_or_default().to_string_lossy());
            if same || find::score(&q, &name).is_some() {
                let s = f.score - 160 + self.usage.boost(&f.path.to_string_lossy());
                docs.push((s, self.file_item(f.path, f.dir)));
            }
        }
        docs.sort_by_key(|i| -i.0);
        let split = self.cfg.windows_look;
        if !split {
            for (l, n) in [(&mut list, 6), (&mut pages, 5), (&mut wins, 4), (&mut others, 4), (&mut docs, 8)] {
                l.truncate(n);
            }
        }
        // The best of all goes first, on its own.
        if split {
        } else if let Some(best) = [&mut list, &mut wins, &mut pages, &mut others, &mut docs].into_iter().filter(|l| !l.is_empty()).max_by_key(|l| l[0].0) {
            top.push(best.remove(0));
        }
        let (whole, mut snips) = self.snip_items(&q);
        let mut first: Vec<Item> = whole.into_iter().collect();
        first.extend(sum(&typed));
        first.extend(self.plan_items(&q));
        first.extend(self.time_items(&q));
        if let Some(a) = pages::address(typed.trim()) {
            first.push(Item { name: typed.trim().into(), detail: t("Otvoriť stránku", "Open the page").into(), pic: Pic::Line(icons::GLOBE), act: Do::Link(a) });
        }
        if let Some(i) = self.command(typed.trim()) {
            first.push(i);
        }
        let items = |l: Vec<(i32, Item)>| l.into_iter().map(|i| i.1).collect::<Vec<_>>();
        first.extend(items(top));
        let web = web(typed.trim());
        if split {
            return self.split_results(first, snips, list, wins, pages, others, docs, web);
        }
        snips.truncate(4);
        Layout::list(vec![("", first), (t("Textové skratky", "Text shortcuts"), items(snips)), (t("Aplikácie", "Apps"), items(list)), (t("Okná", "Windows"), items(wins)), (t("Nastavenia a nástroje", "Settings and tools"), items(pages)), (t("Pripojenia", "Connections"), items(others)), (t("Súbory", "Files"), items(docs)), ("Web", web)])
    }
    /// A path, or a Windows tool typed by its file name that Start's list does not have.
    fn command(&mut self, s: &str) -> Option<Item> {
        if s.get(1..3) == Some(":\\") && s.is_char_boundary(1) {
            let p = PathBuf::from(s);
            return p.exists().then(|| {
                let dir = p.is_dir();
                let mut i = self.file_item(p, dir);
                if i.name.is_empty() {
                    i.name = s.into();
                }
                i
            });
        }
        if s.len() < 3 || !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') {
            return None;
        }
        let q = s.to_lowercase();
        let stem = q.trim_end_matches(".exe").trim_end_matches(".msc");
        if self.programs.iter().any(|p| p.exe == stem) {
            return None;
        }
        let dir = PathBuf::from(std::env::var_os("WINDIR")?).join("System32");
        let p = [q.clone(), format!("{q}.msc"), format!("{q}.exe")].iter().filter(|n| n.ends_with(".exe") || n.ends_with(".msc")).map(|n| dir.join(n)).find(|p| p.is_file())?;
        let path = p.to_string_lossy().to_string();
        Some(Item { name: p.file_name()?.to_string_lossy().into(), detail: t("Nástroj Windowsu", "Windows tool").into(), pic: Pic::Shell(path.clone()), act: Do::Program(path) })
    }

    /// Lays the page out again. `keep` leaves the selection where it is.
    fn fill(&mut self, keep: bool) {
        let act = self.sel.and_then(|s| self.l.cells.get(s)).map(|c| c.item.act.clone());
        let (from, dir) = (self.scroll.x, std::mem::take(&mut self.dir));
        let look = self.cfg.windows_look;
        if !keep {
            self.shown = SCREENFUL;
        }
        self.more = false;
        let mut new = match self.page.clone() {
            Page::Home if look => self.start_page(),
            Page::Group(n) => self.group_page(n),
            Page::Home => {
                let recent: Vec<Item> = self.recent.clone().into_iter().map(|p| self.file_item(p, false)).collect();
                let all = Item { name: t("Všetky aplikácie", "All apps").into(), detail: String::new(), pic: Pic::Line(lucide::LAYOUT_GRID), act: Do::All };
                let w = self.surf.ink.as_ref().map_or(140.0, |i| i.g.text_width(&all.name, 13.0, 500) + 48.0);
                Layout::home(slovak(), self.favourites(), recent, (all, w), App::power_buttons())
            }
            Page::All => Layout::list(vec![(t("Všetky aplikácie", "All apps"), self.programs.iter().map(|p| self.program_item(p)).collect())]),
            Page::Results => self.results(),
            Page::Store => self.store_page(),
            Page::Files(p) => self.files_page(p),
            Page::Clip => self.clip_page(),
            Page::Snips => self.snips_page(),
            Page::Snip(id) => self.snip_page(id),
            Page::SnipText => self.snip_text_page(),
            Page::SnipName => self.snip_name_page(),
            Page::Services => self.services_page(),
            Page::Load => self.load_page(),
        };
        // Room for the words that tell why there is nothing.
        if new.cells.is_empty() {
            new.body = 74.0;
        }
        if look {
            new = new.still();
        }
        let old = std::mem::replace(&mut self.l, new);
        self.sel = match (keep, act) {
            // The same program may be in more places.
            (true, Some(o)) => self.sel.filter(|s| self.l.cells.get(*s).is_some_and(|c| c.item.act == o)).or_else(|| self.l.cells.iter().position(|c| c.item.act == o)),
            _ => None,
        };
        if self.sel.is_none() && self.page != Page::Home && !self.l.cells.is_empty() {
            self.sel = Some(0);
        }
        if !keep {
            self.scroll = Spring::at(0.0);
            self.armed = None;
        }
        self.scroll.to = self.scroll.to.clamp(0.0, self.deepest());
        (self.win.hot, self.win.tab_over) = (None, None);
        self.aim(!keep);
        // Numbers alone may change where they are.
        let moved = old.cells.len() != self.l.cells.len() || old.cells.iter().zip(&self.l.cells).any(|(a, b)| a.item.act != b.item.act || a.rect != b.rect);
        if !self.open || self.show.x <= 0.0 {
            (self.morph, self.fresh) = (Morph::default(), Spring::at(1.0));
        } else if moved || from != self.scroll.x || dir != 0.0 {
            self.morph = Morph::new(&self.morph, self.fresh.x.clamp(0.0, 1.0), &old, from, &self.l, self.scroll.x, dir);
            self.fresh = Spring { x: 0.0, v: 0.0, to: 1.0 };
        }
        let h = self.l.height(self.most());
        if self.open && self.show.x > 0.0 { self.tall.aim(h, 1.5) } else { self.tall = Spring::at(h) }
        self.surf.dirty = true;
    }
    fn empty(&self) -> Option<&'static str> {
        if !self.l.cells.is_empty() {
            return None;
        }
        let typed = !self.field.text.is_empty();
        Some(match &self.page {
            Page::Clip if !self.cfg.clip => t("História schránky je vypnutá v nastaveniach", "Clipboard history is off in settings"),
            Page::Clip if !typed => t("Čo skopírujete, objaví sa tu", "What you copy appears here"),
            Page::SnipText => t("Text, ktorý sa vloží", "The text to be pasted"),
            Page::SnipName => t("Tento názov potom napíšete do hľadania", "You will type this name in the search"),
            Page::Services if self.services.is_empty() => t("Načítavam…", "Loading…"),
            Page::Results if pages::mode(&self.field.string()).1.is_empty() => t("Píšte ďalej", "Keep typing"),
            _ => t("Nič sa nenašlo", "Nothing found"),
        })
    }
    /// What the index is asked for now. Its answer carries the same words.
    fn question(&self) -> String {
        let q = find::fold(self.field.string().trim());
        match &self.page {
            Page::Files(Some(p)) => format!("{}|{q}", p.display()),
            Page::Results if self.kind() != files::Kind::All => format!("{:?}|{q}", self.kind()),
            _ => q,
        }
    }
    /// Sends out for what the page needs.
    fn inquire(&mut self) {
        let typed = self.field.string();
        let q = find::fold(typed.trim());
        match &self.page {
            Page::Results if self.cfg.files && pages::mode(&typed).0 == Mode::All => drop(self.ask.send(Ask::Find(self.question(), q, None, self.kind()))),
            Page::Files(p) if !q.is_empty() => drop(self.ask.send(Ask::Find(self.question(), q, p.clone(), files::Kind::All))),
            Page::Store if !typed.trim().is_empty() => drop(self.shop.send(typed.trim().into())),
            _ => {}
        }
    }
    /// Goes to another content. `clear` drops what was typed.
    fn turn(&mut self, page: Page, clear: bool) {
        // From the side on which its button is; back from the left.
        let place = |p: &Page| match p {
            Page::Home | Page::Results => 0,
            Page::Files(f) => 20 + f.as_ref().map_or(0, |f| f.components().count()),
            Page::Snip(_) | Page::SnipText => 51,
            Page::SnipName => 52,
            p => 10 * (p.tool().unwrap_or(4) + 1),
        };
        self.field.long = page == Page::SnipText;
        self.dir = if place(&page) < place(&self.page) { -1.0 } else { 1.0 };
        if clear {
            self.field.clear();
        }
        self.win.tab = 0;
        self.page = if page == Page::Home && !self.field.string().trim().is_empty() { Page::Results } else { page };
        self.inquire();
        match &self.page {
            Page::Files(Some(p)) if self.folder.0 != *p => {
                // Shown once it is read, which is at once unless the disk sleeps.
                let _ = self.ask.send(Ask::Folder(p.clone()));
                return;
            }
            // Again, because it may have changed.
            Page::Files(Some(p)) => drop(self.ask.send(Ask::Folder(p.clone()))),
            Page::Services => drop(self.ask.send(Ask::Services)),
            Page::Load => self.measure(),
            _ => {}
        }
        self.fill(false);
    }
    /// A quick place leads back to the list of them, not to the folder it lies in.
    fn places_hold(&self, p: &Path) -> bool {
        self.places.has(p)
    }
    fn measure(&mut self) {
        (self.load, self.measured) = (self.meter.read(), Instant::now());
    }
    /// One step back. False on the first page.
    fn back(&mut self) -> bool {
        match self.page.clone() {
            Page::Home => return false,
            Page::Files(Some(p)) if self.places_hold(&p) => self.turn(Page::Files(None), true),
            Page::Files(Some(p)) => self.turn(Page::Files(p.parent().map(Path::to_path_buf)), true),
            Page::Snip(_) | Page::SnipText | Page::SnipName => self.turn(Page::Snips, true),
            _ => self.turn(Page::Home, true),
        }
        true
    }
    /// What the height of the screen leaves for the body.
    fn most(&self) -> f32 {
        ((height(self.room) as f32 / self.surf.s) - 2.0 * MARGIN - view::FIELD - view::FOOT).max(120.0)
    }
    fn deepest(&self) -> f32 {
        (self.l.body - self.l.seen(self.most())).max(0.0)
    }
    /// Sends the highlight to the selected cell.
    fn aim(&mut self, jump: bool) {
        self.surf.dirty = true;
        self.detail();
        let Some(r) = self.sel.and_then(|s| self.l.cells.get(s)).filter(|c| !c.fixed()).map(|c| c.rect) else {
            self.marked = Spring::at(0.0);
            return;
        };
        for (s, v) in self.mark.iter_mut().zip(r) {
            if jump || self.marked.to == 0.0 { *s = Spring::at(v) } else { s.to = v }
        }
        self.marked.to = 1.0;
    }
    fn select(&mut self, i: usize, follow: bool) {
        if self.sel != Some(i) {
            (self.sel, self.side, self.armed) = (Some(i), false, None);
            self.aim(false);
        }
        if let Some(c) = self.l.cells.get(i).filter(|c| follow && !c.fixed()) {
            let (r, seen) = (c.rect, self.l.seen(self.most()));
            // The heading above the first rows comes along.
            let top = if r[1] < 40.0 { 0.0 } else { r[1] - 8.0 };
            self.scroll.to = self.scroll.to.clamp((r[1] + r[3] + 8.0 - seen).max(0.0), top.max(r[1] + r[3] + 8.0 - seen).max(0.0)).clamp(0.0, self.deepest());
        }
    }

    fn toggle(&mut self) -> Result<()> {
        if self.open {
            self.close(true);
            return Ok(());
        }
        unsafe {
            let front = GetForegroundWindow();
            // Opened again while still on its way out, it may be in front itself.
            if front != self.hwnd {
                self.before = front;
            }
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let mon = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY);
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut m);
            let (mut dx, mut dy) = (96, 96);
            let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            self.monitor = m.rcMonitor;
            self.room = if self.cfg.windows_look { start::above_dock(m.rcMonitor, m.rcWork) } else { m.rcMonitor };
            self.surf.s = dx as f32 / 96.0;
            self.place(self.surf.s)?;
        }
        (self.open, self.page, self.waiting, self.side, self.armed) = (true, Page::Home, Some(Instant::now()), false, None);
        self.win.tab = 0;
        self.menu = Default::default();
        self.field = Field::default();
        self.typed = Instant::now();
        self.windows = tools::windows();
        if let Some(c) = accent_color() {
            draw::set_accent(c);
        }
        self.tools = Default::default();
        self.over = None;
        // The pointer selects something only once it moves.
        self.pointer = None;
        self.selecting = false;
        (self.show, self.fresh, self.sel) = (Spring::at(0.0), Spring::at(1.0), None);
        self.surf.plain();
        self.fill(false);
        self.draw(false)?;
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
            if !SetForegroundWindow(self.hwnd).as_bool() {
                log("the keyboard stayed with another window");
            }
            let _ = SetFocus(Some(self.hwnd));
        }
        self.watch_background();
        if self.asked.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
            self.asked = Some(Instant::now());
            let _ = self.ask.send(Ask::Lists);
            if let Some(l) = &self.look {
                let _ = l.send(());
            }
        }
        Ok(())
    }
    fn place(&mut self, s: f32) -> Result<()> {
        let (m, start) = (self.room, self.cfg.windows_look);
        let most = ((height(m) as f32 / s) - 2.0 * MARGIN - view::FIELD - view::FOOT).clamp(120.0, if start { view::TALL - view::FOOT } else { view::BODY });
        let (w, h) = ((((W + 2.0 * MARGIN) * s) as i32).min(width(m)), (((view::FIELD + most + view::FOOT + 2.0 * MARGIN) * s) as i32).min(height(m)));
        let (x, y) = (m.left + (width(m) - w) / 2, if start { m.bottom - h + ((MARGIN - start::GAP) * s) as i32 } else { m.top + (height(m) - h) / 2 });
        self.surf.place(RECT { left: x, top: y, right: x + w, bottom: y + h }, s)
    }
    fn watch_background(&mut self) {
        let hidden = self.cfg.glass && self.exposed.is_none() && (unsafe { SetWindowDisplayAffinity(self.hwnd, capture::affinity(true)) }.is_ok() || !capture::hides());
        if hidden && self.open {
            capture::start(self.hwnd, WM_BACKGROUND, vec![(self.surf.area, self.surf.slot.clone())]);
            capture::set_active(1);
        } else {
            capture::stop();
            capture::set_active(0);
            // Without a picture behind it there is nothing to wait for.
            self.waiting = self.waiting.map(|t| t - PATIENCE);
        }
    }
    /// `back` returns the keyboard to where it was.
    fn close(&mut self, back: bool) {
        if !self.open {
            return;
        }
        (self.open, self.waiting) = (false, None);
        self.show.to = 0.0;
        capture::stop();
        capture::set_active(0);
        if back && !self.before.is_invalid() {
            let _ = unsafe { SetForegroundWindow(self.before) };
        }
    }

    fn typing(&mut self) {
        self.typed = Instant::now();
        let page = match &self.page {
            p if p.own() => p.clone(),
            _ if self.field.string().trim().is_empty() => Page::Home,
            _ => Page::Results,
        };
        if page != Page::Results {
            self.win.tab = 0;
        }
        self.win.part = None;
        self.page = page;
        self.inquire();
        self.fill(false);
    }

    /// Does what the selected cell stands for. `side` is its second button.
    fn go(&mut self, i: usize, side: bool) {
        let Some(item) = self.l.cells.get(i).map(|c| c.item.clone()) else { return };
        self.act(item, side)
    }
    fn act(&mut self, item: Item, side: bool) {
        if item.act.risky() && self.armed.is_none() {
            self.armed = Some(Instant::now());
            self.surf.dirty = true;
            return;
        }
        if let Some(id) = item.id() {
            self.usage.count(&id);
        }
        match item.act {
            Do::Program(p) => run_shell(if side { "runas" } else { "open" }, p, None),
            Do::File(p) if side && self.cfg.own_files => show_here(p),
            Do::File(p) if side => run_shell("open", "explorer.exe".into(), Some(format!("/select,\"{}\"", p.display()))),
            Do::File(p) if self.cfg.own_files => open_here(p),
            Do::File(p) => open_file(p),
            Do::Web(q) => run_shell("open", format!("https://www.google.com/search?q={}", encode(&q)), None),
            Do::Link(a) | Do::Page(a) if self.cfg.own_files && !side && a == "shell:RecycleBinFolder" => {
                std::thread::spawn(move || {
                    if !own_files(&["bin"]) {
                        run_shell("open", a, None);
                    }
                });
            }
            Do::Link(a) | Do::Page(a) => run_shell("open", a, None),
            Do::Copy(s) => {
                clips::copy(self.hwnd, &s);
                return self.close(true);
            }
            Do::Run(p, a) if self.cfg.own_files && !side && a.is_empty() && p == "explorer.exe" => open_here(PathBuf::new()),
            Do::Run(p, _) if self.cfg.own_tasks && !side && p == "taskmgr.exe" => {
                if let Err(e) = std::env::current_exe().and_then(|e| std::process::Command::new(e).arg("--tasks").spawn()) {
                    log(&format!("tasks: {e}"));
                    run_shell("open", p, None);
                }
            }
            Do::Run(p, a) => run_shell(if side { "runas" } else { "open" }, p, (!a.is_empty()).then_some(a)),
            Do::Dir(p) if side && self.cfg.own_files => open_here(p),
            Do::Dir(p) if side => run_shell("open", p.to_string_lossy().into(), None),
            Do::Install(id) => run_shell("open", "cmd.exe".into(), Some(format!("/k winget install --id {id} -e --source winget"))),
            Do::Registry(p) => {
                // The editor opens where it was closed last.
                if let Ok(k) = windows_registry::CURRENT_USER.create(r"Software\Microsoft\Windows\CurrentVersion\Applets\Regedit") {
                    let _ = k.set_string("LastKey", &p);
                }
                run_shell("open", "regedit.exe".into(), None);
            }
            Do::Service(n, running) => {
                let does = match (running, side) {
                    (true, true) => format!("/c net stop \"{n}\" /y & net start \"{n}\""),
                    (true, false) => format!("/c net stop \"{n}\" /y"),
                    _ => format!("/c net start \"{n}\""),
                };
                run_hidden("runas", "cmd.exe".into(), does);
            }
            Do::EmptyBin if !cfg!(feature = "standalone") => {
                if let Err(e) = std::env::current_exe().and_then(|e| std::process::Command::new(e).arg("--empty-bin").spawn()) {
                    log(&format!("recycle bin: {e}"));
                }
            }
            Do::EmptyBin => drop(std::thread::spawn(|| {
                if let Err(e) = unsafe { SHEmptyRecycleBinW(None, None, SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI) } {
                    log(&format!("recycle bin: {e}"));
                }
            })),
            Do::Window(h) if side => {
                apps::close(h);
                self.windows.retain(|w| w.0 != h);
                return self.fill(true);
            }
            Do::Window(h) => apps::activate(h),
            Do::Clip(id) if side => return self.forget(id),
            Do::Clip(id) => {
                let to = Some(self.before).filter(|b| !b.is_invalid());
                self.close(true);
                return clips::restore(&self.clips, id, to);
            }
            Do::Snip(id) if side => {
                self.draft = Default::default();
                return self.turn(Page::Snip(id), true);
            }
            Do::Snip(id) => {
                let to = Some(self.before).filter(|b| !b.is_invalid());
                let s = self.snips.get(id).map(|s| snips::fill_in(&s.text, tools::now()));
                self.close(true);
                return s.into_iter().for_each(|s| clips::insert(&s, to));
            }
            a @ (Do::NewSnip | Do::EditSnip(..) | Do::SnipText | Do::SnipFrom(_) | Do::SaveSnip(_) | Do::DropSnip(_)) => return self.snip_act(a),
            Do::ClearClips => {
                self.armed = None;
                clips::clear(&self.clips);
                return self.clipped();
            }
            // These stay in the box.
            Do::All => return self.turn(Page::All, false),
            Do::Tab(n) => return self.filter(n),
            Do::Group(n) => return self.turn(Page::Group(n), true),
            Do::Sort => {
                self.win.resort();
                return self.fill(true);
            }
            Do::Leave => return self.leave(),
            Do::RestartIn(m) => {
                self.plan_restart(m);
                return self.close(true);
            }
            Do::KeepOn => {
                self.unplan();
                return self.fill(false);
            }
            Do::Go(p) => return self.turn(p, true),
            Do::Up => {
                self.back();
                return;
            }
            Do::Dir(p) => return self.turn(Page::Files(Some(p)), true),
            Do::Type(s) => {
                self.field.clear();
                self.field.insert(&s);
                return self.typing();
            }
            Do::Power(p) => power(p),
        }
        self.close(false);
    }

    /// Takes one thing out of the clipboard's history.
    fn forget(&mut self, id: u64) {
        clips::remove(&self.clips, id);
        self.clipped();
    }
    /// The history has changed.
    fn clipped(&mut self) {
        let shelf = self.clips.lock().unwrap();
        let have: HashSet<u64> = shelf.list.iter().filter(|c| c.kind == vault::Kind::Picture).map(|c| c.id).collect();
        let gone = |k: &String| k.strip_prefix("clip:").and_then(|n| n.parse().ok()).is_some_and(|n| !have.contains(&n));
        self.pics.retain(|k, _| !gone(k));
        self.wanted.borrow_mut().retain(|k| !gone(k));
        drop(shelf);
        if self.page == Page::Clip {
            let at = self.sel;
            let scroll = self.scroll;
            self.fill(true);
            self.scroll = scroll;
            self.scroll.to = self.scroll.to.clamp(0.0, self.deepest());
            // What was under the pointer or the keys is gone: the next one takes its place.
            if let Some(n) = at.filter(|_| self.sel == Some(0) && !self.l.cells.is_empty()) {
                self.select(n.min(self.l.cells.len() - 1), false);
            }
        }
    }

    fn key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) {
        self.typed = Instant::now();
        self.surf.dirty = true;
        let seen = self.l.seen(self.most());
        if self.split_key(k, ctrl, shift) {
            return;
        }
        match k {
            VK_ESCAPE if self.page == Page::Home => self.close(true),
            // First what was typed, then the page, then the box.
            VK_ESCAPE if self.field.text.is_empty() => self.turn(Page::Home, true),
            VK_ESCAPE => {
                self.field.clear();
                self.typing();
            }
            VK_1 | VK_2 | VK_4 if ctrl => self.tap((k.0 - VK_1.0) as usize),
            VK_BACK if self.field.text.is_empty() => {
                self.back();
            }
            VK_DELETE if self.page == Page::Clip && self.field.text.is_empty() => {
                if let Some(Do::Clip(id)) = self.sel.and_then(|s| self.l.cells.get(s)).map(|c| c.item.act.clone()) {
                    self.forget(id);
                }
            }
            VK_S if ctrl && self.page == Page::Clip => {
                if let Some(Do::Clip(id)) = self.sel.and_then(|s| self.l.cells.get(s)).map(|c| c.item.act.clone()) {
                    self.snip_from(id);
                }
            }
            VK_RETURN if shift && self.field.long => {
                self.field.insert("\n");
                self.typing();
            }
            VK_RETURN => {
                if let Some(s) = self.sel {
                    let side = ctrl && self.l.cells.get(s).is_some_and(|c| c.item.side().is_some());
                    self.go(s, side);
                }
            }
            VK_DOWN | VK_UP | VK_TAB => {
                let down = k == VK_DOWN || k == VK_TAB && !shift;
                match self.sel {
                    None if !self.l.cells.is_empty() => self.select(0, true),
                    Some(s) if k == VK_TAB => {
                        let n = self.l.cells.len();
                        self.select(if down { (s + 1) % n } else { (s + n - 1) % n }, true)
                    }
                    Some(s) => match self.l.next(s, 0.0, if down { 1.0 } else { -1.0 }) {
                        Some(n) => self.select(n, true),
                        // Up from the first row leads back to the field.
                        None if !down && self.page == Page::Home => {
                            self.sel = None;
                            self.aim(false);
                        }
                        None => {}
                    },
                    None => {}
                }
            }
            VK_NEXT | VK_PRIOR => {
                let d = if k == VK_NEXT { 1.0 } else { -1.0 };
                let mut s = self.sel.unwrap_or(0);
                for _ in 0..(seen / 48.0) as usize - 1 {
                    s = self.l.next(s, 0.0, d).unwrap_or(s);
                }
                self.select(s, true);
            }
            // With nothing typed the arrows move among the tiles.
            VK_LEFT | VK_RIGHT if self.field.text.is_empty() && self.sel.is_some() => {
                if let Some(n) = self.l.next(self.sel.unwrap(), if k == VK_RIGHT { 1.0 } else { -1.0 }, 0.0) {
                    self.select(n, true);
                }
            }
            VK_LEFT | VK_RIGHT => self.field.step(k == VK_LEFT, ctrl, shift),
            VK_HOME => self.field.go(0, shift),
            VK_END => self.field.go(usize::MAX, shift),
            VK_BACK | VK_DELETE => {
                let had = self.field.text.len();
                self.field.delete(k == VK_BACK, ctrl);
                if had != self.field.text.len() {
                    self.typing();
                }
            }
            VK_A if ctrl => {
                self.field.go(0, false);
                self.field.go(usize::MAX, true);
            }
            VK_C | VK_X if ctrl => {
                let s = self.field.selected();
                if !s.is_empty() {
                    clips::copy(self.hwnd, &s);
                    if k == VK_X {
                        self.field.insert("");
                        self.typing();
                    }
                }
            }
            VK_V if ctrl => {
                if let Some(s) = clips::paste(self.hwnd) {
                    self.field.insert(s.trim_end_matches(['\r', '\n']));
                    self.typing();
                }
            }
            _ => {}
        }
    }

    /// A button beside the field: to its page, or from it back.
    fn tap(&mut self, n: usize) {
        if self.page.tool() == Some(n) {
            return self.turn(Page::Home, false);
        }
        match n {
            0 => self.turn(Page::Store, false),
            1 => self.turn(Page::Files(None), false),
            3 => self.turn(Page::Clip, false),
            _ => {}
        }
    }

    /// A point of the window as a point of the box, in dips.
    fn point(&self, l: LPARAM) -> (f32, f32) {
        ((l.0 as i16) as f32 / self.surf.s - MARGIN, ((l.0 >> 16) as i16) as f32 / self.surf.s - MARGIN)
    }
    fn pointed(&mut self, p: (f32, f32)) {
        let was = self.pointer.replace(p);
        if was.is_none_or(|w| w == p) {
            return;
        }
        if self.selecting {
            if let Some(n) = self.surf.ink.as_ref().map(|i| view::letter(i, &self.field, p.0)) {
                self.field.go(n, true);
                self.surf.dirty = true;
            }
            return;
        }
        let over = view::tool_at(p);
        if over != self.over {
            (self.over, self.surf.dirty) = (over, true);
        }
        self.hover(p);
        self.shape(p);
        if self.l.split_up() {
            return;
        }
        if let Some((i, side)) = self.l.at(p, self.scroll.x, self.most()) {
            self.select(i, false);
            if self.side != side {
                (self.side, self.surf.dirty) = (side, true);
            }
        }
    }

    fn event(&mut self, e: Event, wide: &mut Option<u16>) -> Result<()> {
        match e.m {
            WM_HOTKEY if ON.load(Ordering::Relaxed) => self.toggle()?,
            m if m == toggle_message() => self.toggle()?,
            m if m == config::changed_message() => self.reload(),
            m if m == plan::message() => self.plan_asked(e.w.0),
            WM_BACKGROUND if self.open => {
                self.surf.take_background([MARGIN, MARGIN, W, self.tall.to]);
                if self.waiting.take().is_some() {
                    self.surf.light.x = self.surf.light.to;
                    self.show.aim(1.0, 0.0);
                }
            }
            WM_ICON => {
                let side = (if self.cfg.windows_look { 68.0 } else { 44.0 } * self.surf.s).ceil() as u32;
                for (what, px) in self.icon_slot.lock().unwrap().drain(..) {
                    let side = if what.starts_with("photo:") { u32::MAX } else if what.starts_with("clip:") { side * 5 / 2 } else { side };
                    self.pics.insert(what, shrink(px, side));
                }
                // Of a long history only the pictures near the visible ones stay.
                if self.pics.keys().filter(|k| k.starts_with("clip:")).count() > 80 {
                    let at = self.scroll.x;
                    let near: HashSet<String> = self.l.cells.iter().filter(|c| (c.rect[1] - at).abs() < 2000.0).filter_map(|c| if let Pic::Shell(k) = &c.item.pic { Some(k.clone()) } else { None }).collect();
                    let keep = |k: &str| !k.starts_with("clip:") || near.contains(k);
                    self.pics.retain(|k, _| keep(k));
                    self.wanted.borrow_mut().retain(|k| keep(k));
                    self.surf.keep(keep);
                }
                self.surf.dirty = true;
            }
            WM_NEWS => self.news(),
            WM_CLIPS => self.clipped(),
            // Only where the window is hidden from captures.
            key::WM_SHOT if !capture::hides() => {}
            key::WM_SHOT => {
                self.exposed = Some(Instant::now() + Duration::from_secs_f32(snap::SECONDS));
                let _ = unsafe { SetWindowDisplayAffinity(self.hwnd, WDA_NONE) };
                if self.open {
                    self.watch_background();
                }
            }
            WM_DISPLAYCHANGE | WM_SYSCOMMAND => self.close(false),
            // Asked again, because the message may be about the time before it was opened anew.
            WM_ACTIVATE => {
                if e.w.0 & 0xffff == 0 && unsafe { GetForegroundWindow() } != self.hwnd {
                    self.close(false);
                }
            }
            _ if !self.open => {}
            WM_KEYDOWN if self.menu.open() => self.menu_key(VIRTUAL_KEY(e.w.0 as u16), e.l.0 >> 30 & 1 == 1),
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_RBUTTONUP if self.menu.open() => self.menu_mouse(e.m, self.point(e.l)),
            WM_CHAR | WM_MOUSEWHEEL if self.menu.open() => {}
            WM_CHAR => {
                let u = e.w.0 as u16;
                let s = match (wide.take(), u) {
                    (_, 0xd800..=0xdbff) => {
                        *wide = Some(u);
                        return Ok(());
                    }
                    (Some(h), 0xdc00..=0xdfff) => String::from_utf16_lossy(&[h, u]),
                    // Shortcuts arrive as control characters.
                    (_, 0..=0x1f | 0x7f) => return Ok(()),
                    _ => String::from_utf16_lossy(&[u]),
                };
                // A space at the beginning would search for nothing.
                if !(s == " " && self.field.text.is_empty()) {
                    self.field.insert(&s);
                    self.typing();
                }
            }
            WM_KEYDOWN => self.key(VIRTUAL_KEY(e.w.0 as u16), e.ctrl, e.shift),
            WM_MOUSEMOVE => self.pointed(self.point(e.l)),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let p = self.point(e.l);
                let k = self.tall.x;
                if p.0 < 0.0 || p.1 < 0.0 || p.0 > W || p.1 > k {
                    self.close(true);
                } else if let Some(n) = view::tool_at(p) {
                    if n != view::LATER {
                        self.tools.down(n);
                        self.surf.dirty = true;
                    }
                } else if p.1 < view::FIELD {
                    if e.m == WM_LBUTTONDBLCLK {
                        self.field.go(0, false);
                        self.field.go(usize::MAX, true);
                    } else if let Some(n) = self.surf.ink.as_ref().map(|i| view::letter(i, &self.field, p.0)) {
                        self.field.go(n, e.shift);
                        self.selecting = true;
                        unsafe { SetCapture(self.hwnd) };
                    }
                    self.typed = Instant::now();
                    self.surf.dirty = true;
                }
            }
            WM_LBUTTONUP | WM_RBUTTONUP => {
                self.tools.up();
                if std::mem::take(&mut self.selecting) {
                    let _ = unsafe { ReleaseCapture() };
                } else if let Some(n) = view::tool_at(self.point(e.l)) {
                    if e.m == WM_LBUTTONUP {
                        self.tap(n);
                    }
                } else if self.split_click(self.point(e.l), e.m == WM_RBUTTONUP) {
                } else if let Some((i, side)) = self.l.at(self.point(e.l), self.scroll.x, self.most()) {
                    self.select(i, false);
                    // The right button does the second thing there is.
                    let second = self.l.cells[i].item.side().is_some();
                    if e.m == WM_LBUTTONUP || second {
                        self.go(i, side || e.m == WM_RBUTTONUP);
                    }
                }
            }
            WM_MOUSEWHEEL => {
                let d = (e.w.0 >> 16) as i16 as f32 / 120.0;
                self.scroll.to = (self.scroll.to - d * 96.0).clamp(0.0, self.deepest());
            }
            _ => {}
        }
        Ok(())
    }

    fn news(&mut self) {
        let n = std::mem::take(&mut *self.board.lock().unwrap());
        let mut again = false;
        if let Some((p, c)) = n.programs {
            again |= p != self.programs;
            (self.programs, self.counts) = (p, c);
        }
        if let Some(r) = n.recent {
            again |= r != self.recent;
            self.recent = r;
        }
        if let Some(f) = n.files {
            again |= matches!(self.page, Page::Results | Page::Files(_)) && f.0 == self.question();
            self.found = f;
        }
        if let Some(p) = n.places {
            again |= self.page == Page::Files(None) && p != self.places;
            self.places = p;
        }
        if let Some(e) = n.extras {
            (self.terminals, self.remotes) = e;
        }
        if let Some(l) = n.services {
            again |= self.page == Page::Services;
            self.services = l;
        }
        if let Some(s) = n.store {
            again |= self.page == Page::Store;
            self.store = s;
        }
        if let Some(f) = n.folder {
            if self.page == Page::Files(Some(f.0.clone())) && f != self.folder {
                let other = f.0 != self.folder.0;
                self.folder = f;
                if other {
                    self.fill(false);
                } else {
                    again = true;
                }
            }
        }
        if again {
            // Whoever has not chosen anything yet gets the best answer, not the first that came.
            let chosen = matches!(self.page, Page::Home | Page::All) || self.sel.is_some_and(|s| s > 0);
            let (scroll, armed) = (self.scroll, self.armed);
            self.fill(chosen);
            if chosen {
                (self.scroll, self.armed) = (scroll, armed);
                self.scroll.to = self.scroll.to.clamp(0.0, self.deepest());
            }
        }
        // Ready before the box opens for the first time.
        if !self.open {
            for c in &self.l.cells {
                self.want(&c.item.pic);
            }
        }
    }
    fn want(&self, p: &Pic) {
        if let Pic::Many(l) = p {
            return l.iter().for_each(|p| self.want(&Pic::Shell(p.clone())));
        }
        if let Pic::Shell(p) = p {
            if !self.pics.contains_key(p) && self.wanted.borrow_mut().insert(p.clone()) {
                if let Some(f) = p.strip_prefix("photo:") {
                    return start::decode(f, p.clone(), self.icon_slot.clone(), self.hwnd);
                }
                if let Some(id) = p.strip_prefix("clip:") {
                    let (clips, id) = (self.clips.clone(), id.parse().unwrap_or(0));
                    let (slot, owner, p) = (self.icon_slot.clone(), self.hwnd.0 as isize, p.clone());
                    std::thread::spawn(move || unsafe {
                        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                        if let Some(px) = clips::thumb(&clips, id) {
                            slot.lock().unwrap().push((p, px));
                            let _ = PostMessageW(Some(HWND(owner as _)), WM_ICON, WPARAM(0), LPARAM(0));
                        }
                        CoUninitialize();
                    });
                    return;
                }
                let _ = self.icons.send(p.clone());
            }
        }
    }

    fn reload(&mut self) {
        let old = std::mem::replace(&mut self.cfg, Config::load());
        if old != self.cfg {
            self.apply();
            if self.open {
                self.watch_background();
            }
            self.fill(true);
        }
    }
    fn apply(&mut self) {
        set_language(&self.cfg.lang);
        ON.store(self.cfg.on, Ordering::Relaxed);
        key::enable(self.cfg.on && self.cfg.key);
        clips::enable(self.cfg.on && self.cfg.clip);
        if !self.cfg.on {
            self.close(true);
        }
        match (self.cfg.on && self.cfg.files, self.look.is_some()) {
            (true, false) => {
                let (tx, rx) = channel();
                let shelf = self.shelf.clone();
                self.look = Some(tx);
                std::thread::spawn(move || collector(rx, shelf));
            }
            (false, true) => {
                // The thread ends with its channel, and the names go.
                self.look = None;
                *self.shelf.lock().unwrap() = vec![];
                self.found = Default::default();
            }
            _ => {}
        }
        if self.cfg.on && self.asked.is_none() {
            self.asked = Some(Instant::now());
            let _ = self.ask.send(Ask::Lists);
        }
    }

    /// Moves everything on. True while something still moves.
    fn step(&mut self, dt: f32) -> bool {
        if self.waiting.is_some_and(|t| t.elapsed() >= PATIENCE) {
            self.waiting = None;
            self.show.aim(1.0, 0.0);
        }
        let mut busy = if self.open { self.show.step(dt, 420.0, 27.0, 0.002) } else { self.show.step(dt, 700.0, 53.0, 0.01) };
        busy |= self.tall.step(dt, 380.0, 31.0, 0.2);
        for m in &mut self.mark {
            busy |= m.step(dt, 700.0, 46.0, 0.2);
        }
        busy |= self.marked.step(dt, 500.0, 45.0, 0.01);
        busy |= self.scroll.step(dt, 320.0, 36.0, 0.2);
        busy |= self.fresh.step(dt, 240.0, 31.0, 0.004);
        busy |= self.win.shown.step(dt, 300.0, 34.0, 0.004);
        busy |= self.menu.step(dt);
        self.plan_due();
        let on = self.page.tool();
        busy |= self.tools.step(dt, false, (0..view::TOOLS).map(|n| (n, on == Some(n))), self.over);
        if self.open && self.page == Page::Load && self.measured.elapsed() >= Duration::from_secs(1) {
            self.measure();
            self.fill(true);
        }
        // The rest of a long history comes before its end is seen.
        if self.more && self.page == Page::Clip && self.scroll.to > self.deepest() - 1500.0 {
            self.shown += SCREENFUL;
            self.fill(true);
        }
        busy |= self.surf.light.step(dt, 120.0, 22.0, 0.01);
        if busy && self.scroll.v != 0.0 {
            // What passes under a resting pointer gets selected, as in every list.
            if let Some((i, _)) = self.pointer.filter(|_| self.scroll.to != self.scroll.x).and_then(|p| self.l.at(p, self.scroll.x, self.most())) {
                if self.l.split_up() {
                    self.win.hot = Some(i);
                } else if !self.l.cells[i].fixed() && self.wheel() {
                    self.select(i, false);
                }
            }
        }
        if self.armed.is_some_and(|t| t.elapsed() > Duration::from_secs(4)) {
            self.armed = None;
            self.surf.dirty = true;
        }
        let caret = self.open && self.typed.elapsed().as_millis() / 530 % 2 == 0;
        if caret != self.caret {
            self.caret = caret;
            self.surf.dirty = true;
        }
        if self.exposed.is_some_and(|t| Instant::now() > t) {
            self.exposed = None;
            if self.open {
                self.watch_background();
            }
        }
        busy
    }
    /// The list was moved by the wheel, not by the keys.
    fn wheel(&self) -> bool {
        self.typed.elapsed() > Duration::from_millis(600)
    }
    /// How long nothing will happen by itself.
    fn rest(&self) -> u32 {
        let mut d = u32::MAX;
        if self.open {
            d = 530 - (self.typed.elapsed().as_millis() % 530) as u32;
        }
        if self.open && self.page == Page::Load {
            d = d.min(1001 - self.measured.elapsed().as_millis().min(1000) as u32);
        }
        if let Some(p) = self.plan {
            // Looked at now and then, because the computer may sleep meanwhile.
            d = d.min(p.left().min(30_000) as u32 + 1);
        }
        if self.waiting.is_some() {
            d = d.min(8);
        }
        if let Some(t) = self.exposed {
            d = d.min(t.saturating_duration_since(Instant::now()).as_millis() as u32 + 1);
        }
        d
    }

    fn draw(&mut self, sync: bool) -> Result<()> {
        self.surf.dirty = false;
        for c in self.l.cells.iter().filter(|c| c.fixed() || c.rect[1] + c.rect[3] > self.scroll.x - 60.0 && c.rect[1] < self.scroll.x + view::TALL + 60.0) {
            self.want(&c.item.pic);
        }
        if let Some(p) = &self.win.pane {
            self.want(&p.item.pic);
        }
        let hint = self.hint();
        // In the Windows look it comes from below.
        let (k, a, down) = if self.cfg.windows_look { start::pose(self.show.x, self.open) } else { let (k, a) = pose(self.show.x, self.open); (k, a, 0.0) };
        let at = View { k, x: MARGIN + W / 2.0 * (1.0 - k), y: MARGIN + down + self.tall.x / 2.0 * (1.0 - k) };
        let look = Look {
            sk: slovak(),
            field: &self.field,
            hint: &hint,
            caret: self.caret,
            l: &self.l,
            scroll: self.scroll.x,
            sel: self.sel,
            mark: (self.mark.map(|m| m.x), self.marked.x),
            side: self.side,
            armed: self.armed.is_some(),
            h: self.tall.x,
            most: self.most(),
            morph: &self.morph,
            fresh: self.fresh.x.clamp(0.0, 1.0),
            tools: &self.tools,
            over: self.over,
            view: at,
            empty: self.empty(),
            start: self.cfg.windows_look,
            tab: self.win.tab,
            tab_over: self.win.tab_over,
            hot: self.win.hot,
            pane: self.win.pane.as_ref(),
            part: self.win.part,
            shown: self.win.shown.x,
        };
        let s = &self.surf;
        let pic = |p: &str| self.pics.get(p).and_then(|px| s.bitmap(p, 0, px));
        s.frame(view::shape(k, self.tall.x, a, down), if self.cfg.glass { 1.0 } else { 0.0 }, sync, |i, light| {
            i.view(at);
            view::draw(i, &look, light, &pic);
            self.menu.draw(i, view::ink_color(light), light, self.tall.x, self.plan);
        })
    }
}

/// The colour chosen in our settings or in Windows, there its lighter shade when it would be lost on dark glass, as in
/// the bar.
fn accent_color() -> Option<[u8; 3]> {
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    if let Some(c) = accent::chosen(&std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default()) {
        return Some(c);
    }
    let s = UISettings::new().ok()?;
    let get = |k| s.GetColorValue(k).ok().map(|c| [c.R, c.G, c.B]);
    let c = get(UIColorType::Accent)?;
    let bright = 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32;
    if bright < 60.0 { get(UIColorType::AccentLight1) } else { Some(c) }
}

/// Size and visibility of the box on its way in and out.
fn pose(x: f32, open: bool) -> (f32, f32) {
    // It grows from a little further away than it shrinks to.
    let far = if open { 0.90 } else { 0.95 };
    (far + (1.0 - far) * x, (x * if open { 1.6 } else { 1.0 }).clamp(0.0, 1.0))
}

/// A picture or video in our viewer, anything else as the shell would.
fn open_file(p: PathBuf) {
    std::thread::spawn(move || {
        let _ = unsafe { AllowSetForegroundWindow(u32::MAX) };
        let p = p.to_string_lossy().to_string();
        if !viewer::view(&p) && !text::edit(&p) {
            run_shell("open", p, None);
        }
    });
}
/// Opens a folder in our own file manager, which nothing stands for as its first page, and a file
/// as the shell would.
fn open_here(p: PathBuf) {
    std::thread::spawn(move || {
        let whole = p.to_string_lossy().to_string();
        if !whole.is_empty() && !p.is_dir() {
            return open_file(p);
        }
        if !own_files(&[if whole.is_empty() { "home" } else { &whole }]) {
            run_shell("open", if whole.is_empty() { "explorer.exe".into() } else { whole }, None);
        }
    });
}
/// Shows a thing selected in its folder there.
fn show_here(p: PathBuf) {
    std::thread::spawn(move || {
        if !own_files(&["--select", &p.to_string_lossy()]) {
            run_shell("open", "explorer.exe".into(), Some(format!("/select,\"{}\"", p.display())));
        }
    });
}
fn own_files(args: &[&str]) -> bool {
    // Its window may come to the front.
    let _ = unsafe { AllowSetForegroundWindow(u32::MAX) };
    std::env::current_exe().and_then(|e| std::process::Command::new(e).arg("--files").args(args).spawn()).inspect_err(|e| log(&format!("files: {e}"))).is_ok()
}
/// Starts something without holding up the animation.
fn run_shell(verb: &'static str, what: String, args: Option<String>) {
    shell(verb, what, args, SW_SHOWNORMAL)
}
/// The same without its window.
fn run_hidden(verb: &'static str, what: String, args: String) {
    shell(verb, what, Some(args), SW_HIDE)
}
fn shell(verb: &'static str, what: String, args: Option<String>, show: SHOW_WINDOW_CMD) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        // What starts may come to the front.
        let _ = AllowSetForegroundWindow(u32::MAX);
        let (v, w, a) = (HSTRING::from(verb), HSTRING::from(&what), args.map(HSTRING::from));
        let dir = std::path::Path::new(&what).parent().filter(|p| p.is_dir()).map(|p| HSTRING::from(p.as_os_str()));
        let r = ShellExecuteW(None, &v, &w, a.as_ref().map_or(PCWSTR::null(), |a| PCWSTR(a.as_ptr())), dir.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())), show);
        if r.0 as isize <= 32 {
            // Without the name, which may be private.
            log(&format!("{verb}: {}", r.0 as isize));
        }
        // Some programs are started by the shell only after the call returns.
        std::thread::sleep(Duration::from_secs(5));
        CoUninitialize();
    });
}
fn power(p: Power) {
    if cfg!(feature = "shots") {
        return log(&format!("power: {p:?}"));
    }
    let shutdown = |a: &[&str]| {
        use std::os::windows::process::CommandExt;
        if let Err(e) = std::process::Command::new("shutdown.exe").args(a).creation_flags(CREATE_NO_WINDOW.0).spawn() {
            log(&format!("shutdown: {e}"));
        }
    };
    match p {
        Power::Lock => drop(unsafe { LockWorkStation() }),
        // Returns only after the computer has woken up.
        Power::Sleep => drop(std::thread::spawn(|| unsafe { SetSuspendState(false, false, false) })),
        Power::Restart => shutdown(&["/r", "/t", "0"]),
        Power::Off => shutdown(&["/s", "/t", "0"]),
        Power::Leave => shutdown(&["/l"]),
        Power::Hibernate => shutdown(&["/h"]),
        // Windows wants an administrator for this one.
        Power::Firmware => run_hidden("runas", "shutdown.exe".into(), "/r /fw /t 0".into()),
    }
}

fn run() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        // A new version takes over from the running one.
        for _ in 0..40 {
            let Ok(old) = FindWindowW(CLASS, None) else { break };
            let _ = PostMessageW(Some(old), WM_CLOSE, WPARAM(0), LPARAM(0));
            std::thread::sleep(Duration::from_millis(50));
        }
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(wndproc), hInstance: hi, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: CLASS, ..Default::default() });
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP, CLASS, w!("Ultra Search"), WS_POPUP, 0, 0, 10, 10, None, None, Some(hi), None)?;
        if RegisterHotKey(Some(hwnd), HOTKEY, HOT_KEY_MODIFIERS(0), key::SIGNAL.0 as u32).is_err() {
            log("the signal key is taken");
        }
        let board = Board::default();
        let shelf: Arc<Mutex<Vec<Arc<Index>>>> = Default::default();
        let (ask, rx) = channel();
        let (o, b, s) = (hwnd.0 as isize, board.clone(), shelf.clone());
        std::thread::spawn(move || librarian(o, rx, b, s));
        let (shop, rx) = channel();
        let (o, b) = (hwnd.0 as isize, board.clone());
        std::thread::spawn(move || pages::shopper(o, rx, b));
        let icon_slot = apps::IconSlot::default();
        let icons = apps::icon_loader(hwnd, WM_ICON, icon_slot.clone());
        let zero = Spring::at(0.0);
        let mut a = App {
            hwnd,
            cfg: Config::load(),
            surf: Surface::new(hwnd),
            monitor: RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) },
            room: RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) },
            open: false,
            waiting: None,
            before: HWND::default(),
            show: zero,
            tall: Spring::at(300.0),
            mark: [zero; 4],
            marked: zero,
            scroll: zero,
            fresh: Spring::at(1.0),
            morph: Morph::default(),
            dir: 0.0,
            tools: Default::default(),
            over: None,
            field: Field::default(),
            page: Page::Home,
            l: Layout::default(),
            sel: None,
            side: false,
            armed: None,
            typed: Instant::now(),
            caret: false,
            pointer: None,
            selecting: false,
            exposed: None,
            programs: vec![],
            counts: HashMap::new(),
            recent: vec![],
            found: Default::default(),
            windows: vec![],
            places: Places::default(),
            terminals: vec![],
            remotes: vec![],
            folder: Default::default(),
            services: vec![],
            store: Default::default(),
            shop,
            clips: Default::default(),
            snips: snips::Snips::open(snips::dir()),
            draft: Default::default(),
            shown: SCREENFUL,
            more: false,
            meter: Default::default(),
            load: Default::default(),
            measured: Instant::now(),
            usage: Usage::load(),
            board,
            ask,
            look: None,
            shelf,
            asked: None,
            icons,
            icon_slot,
            pics: HashMap::new(),
            wanted: Default::default(),
            endings: HashMap::new(),
            win: start::State::load(),
            menu: Default::default(),
            plan: None,
        };
        // The renderer is made ahead, so that the first opening is as quick as the others.
        a.surf.s = GetDpiForSystem() as f32 / 96.0;
        a.place(a.surf.s)?;
        if let Some(i) = &a.surf.ink {
            let _ = i.g.prepare_tiles();
        }
        clips::prepare(hwnd, WM_CLIPS, a.clips.clone());
        a.plan = plan::read();
        if a.plan.is_none() {
            plan::remove();
        }
        plan::tell(a.plan);
        a.apply();
        a.fill(false);
        key::start(hwnd);
        clips::start(hwnd, WM_CLIPS, a.clips.clone());

        let mut last = Instant::now();
        let (mut visible, mut wide) = (false, None);
        let mut lost = 0;
        loop {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    capture::stop();
                    clips::flush();
                    let _ = UnregisterHotKey(Some(hwnd), HOTKEY);
                    return Ok(());
                }
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            while let Some(e) = EVENTS.with_borrow_mut(|q| q.pop_front()) {
                a.event(e, &mut wide)?;
            }
            let dt = last.elapsed().as_secs_f32().min(0.033);
            last = Instant::now();
            let busy = a.step(dt);
            let now = a.open || a.show.x > 0.0;
            if now && (busy || a.surf.dirty) {
                match a.draw(true) {
                    Ok(()) => lost = 0,
                    // A driver update or a graphics card that went to sleep.
                    Err(e) => {
                        log(&format!("drawing: {e}"));
                        lost += 1;
                        if lost > 5 {
                            return Err(e);
                        }
                        std::thread::sleep(Duration::from_millis(200));
                        a.surf.build()?;
                        a.watch_background();
                    }
                }
            }
            if visible && !now {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            visible = now;
            if !(now && busy) && EVENTS.with_borrow(|q| q.is_empty()) {
                MsgWaitForMultipleObjectsEx(None, a.rest(), QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                // The time asleep is not a step of an animation.
                last = Instant::now() - Duration::from_millis(8);
            }
        }
    }
}

pub fn main(args: &[String]) {
    match args.iter().map(|a| a.as_str()).collect::<Vec<_>>()[..] {
        #[cfg(feature = "shots")]
        ["--shots", dir] => return shots::run(dir).unwrap(),
        _ => {}
    }
    let _ = std::fs::remove_file(data_dir().join("search.log"));
    std::panic::set_hook(Box::new(|p| log(&format!("crash: {p}"))));
    if let Err(e) = run() {
        log(&format!("stopped: {e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_shrink_evenly() {
        let (w, h, px) = shrink((100, 50, [10, 20, 30, 255].repeat(5000)), 20);
        assert_eq!((w, h, px.len()), (20, 10, 800));
        assert!(px.chunks(4).all(|p| p == [10, 20, 30, 255]));
        assert_eq!(shrink((8, 8, vec![1; 256]), 20).0, 8);
    }

    #[test]
    fn questions_for_the_web() {
        assert_eq!(encode("čo je C++?"), "%C4%8Do%20je%20C%2B%2B%3F");
    }
}
