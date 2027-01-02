//! Ultra Trash: empties the Recycle Bin with several threads, without counting it first, and
//! shows it in a panel of liquid glass. Runs only while the panel is needed. See README.md.

mod bins;
#[allow(dead_code)]
#[path = "../../island/src/capture.rs"]
mod capture;
#[path = "../../ui/accent.rs"]
mod accent;
#[path = "../../ui/controls.rs"]
mod controls;
#[allow(dead_code)]
#[path = "../../bar/src/draw.rs"]
mod draw;
#[allow(dead_code)]
#[path = "../../island/src/gfx.rs"]
mod gfx;
mod icons;
#[allow(dead_code)]
#[path = "../../bar/src/icons.rs"]
mod lucide;
mod measure;
#[cfg(feature = "shots")]
mod shots;
#[allow(dead_code)]
#[path = "../../island/src/slide.rs"]
mod slide;
#[allow(dead_code)]
#[path = "../../bar/src/surface.rs"]
mod surface;
mod view;
mod wipe;
mod words;

use bins::Entry;
use controls::Feels;
use draw::{Spring, View};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    io::Write,
    path::PathBuf,
    sync::{atomic::Ordering::Relaxed, mpsc::*, Arc},
    time::{Duration, Instant},
};
use surface::{height, width, Surface};
use view::{Button, Stage, MARGIN, W};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Globalization::GetUserDefaultLocaleName,
        Graphics::Gdi::*,
        System::{Com::*, LibraryLoader::GetModuleHandleW, Power::*, Threading::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};
use wipe::Progress;

const CLASS: PCWSTR = w!("UltraTrash");
const WM_BACKGROUND: u32 = WM_APP + 1;
/// From another start of this program: come to the front.
const WM_FRONT: u32 = WM_APP + 2;
const PATIENCE: Duration = Duration::from_millis(90);
/// Enter that opened the panel, still held or repeated, must not answer its question.
const CARE: Duration = Duration::from_millis(500);

pub fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories");
    let _ = std::fs::create_dir_all(&d);
    d
}
/// Never with names of files, which may be private.
pub fn log(s: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("trash.log")) {
        let _ = writeln!(f, "{s}");
    }
}

struct Event {
    m: u32,
    w: WPARAM,
    l: LPARAM,
}
thread_local! {
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
    /// The pointer is on a button.
    static HAND: Cell<bool> = const { Cell::new(false) };
}
extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_KEYDOWN | WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_CLOSE | WM_DISPLAYCHANGE | WM_BACKGROUND | WM_FRONT => {
            EVENTS.with_borrow_mut(|q| q.push_back(Event { m, w, l }));
            LRESULT(0)
        }
        WM_SETCURSOR if l.0 as u32 & 0xffff == HTCLIENT => {
            if let Ok(c) = unsafe { LoadCursorW(None, if HAND.get() { IDC_HAND } else { IDC_ARROW }) } {
                unsafe { SetCursor(Some(c)) };
            }
            LRESULT(1)
        }
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}

/// A run of the threads that delete.
struct Job {
    p: Arc<Progress>,
    entries: Arc<Vec<Entry>>,
    end: Receiver<()>,
    start: Instant,
    /// Speed now and then: when it was last looked at, how many were gone, and how fast.
    seen: (Instant, u64, f32),
}

struct App {
    hwnd: HWND,
    sk: bool,
    glass: bool,
    surf: Surface,
    monitor: RECT,
    stage: Stage,
    found: Option<Receiver<Vec<Entry>>>,
    entries: Vec<Entry>,
    job: Option<Job>,
    open: bool,
    opened: Instant,
    /// Until the first picture of the desktop is here.
    waiting: Option<Instant>,
    show: Spring,
    tall: Spring,
    /// Contents fade in anew with each stage.
    fresh: Spring,
    bar: Spring,
    feels: Feels<Button>,
    over: Option<Button>,
    held: Option<Button>,
    /// When a panel with nothing to answer goes away by itself.
    until: Option<Instant>,
    quit: bool,
}

impl App {
    fn turn(&mut self, s: Stage) {
        self.stage = s;
        self.tall.to = self.stage.height();
        self.fresh = Spring { x: 0.0, v: 0.0, to: 1.0 };
        (self.over, self.held) = (None, None);
        let short = matches!(self.stage, Stage::Nothing | Stage::Done { left: 0, .. });
        self.until = short.then(|| Instant::now() + Duration::from_millis(3200));
        self.surf.dirty = true;
    }

    fn appear(&mut self) -> Result<()> {
        unsafe {
            if !self.open {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let mon = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY);
                let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                let _ = GetMonitorInfoW(mon, &mut m);
                let (mut dx, mut dy) = (96, 96);
                let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
                self.monitor = m.rcMonitor;
                let s = dx as f32 / 96.0;
                // Tall enough for every stage, so that the window itself never changes.
                let (w, h) = (((W + 2.0 * MARGIN) * s) as i32, ((180.0 + 2.0 * MARGIN) * s) as i32);
                let (x, y) = (m.rcMonitor.left + (width(m.rcMonitor) - w) / 2, m.rcMonitor.top + (height(m.rcMonitor) - h) * 2 / 5);
                self.surf.place(RECT { left: x, top: y, right: x + w, bottom: y + h }, s)?;
                (self.open, self.opened, self.waiting) = (true, Instant::now(), Some(Instant::now()));
                self.show = Spring::at(0.0);
                self.tall = Spring::at(self.stage.height());
                self.surf.plain();
                self.draw(false)?;
                let _ = ShowWindow(self.hwnd, SW_SHOW);
                self.watch_background();
            }
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
            let _ = SetForegroundWindow(self.hwnd);
            let _ = SetFocus(Some(self.hwnd));
        }
        Ok(())
    }
    fn watch_background(&mut self) {
        let seen = self.glass && (unsafe { SetWindowDisplayAffinity(self.hwnd, capture::affinity(true)) }.is_ok() || !capture::hides());
        if seen {
            capture::start(self.hwnd, WM_BACKGROUND, vec![(self.surf.area, self.surf.slot.clone())]);
            capture::set_active(1);
        } else {
            self.waiting = self.waiting.map(|t| t - PATIENCE);
        }
    }
    fn vanish(&mut self) {
        (self.open, self.waiting, self.until) = (false, None, None);
        self.show.to = 0.0;
        capture::stop();
        capture::set_active(0);
    }

    fn begin(&mut self) {
        // Only what was in the bin when the question was asked.
        let entries = Arc::new(std::mem::take(&mut self.entries));
        let p = Arc::new(Progress::default());
        let (tx, end) = channel();
        let (e, q) = (entries.clone(), p.clone());
        std::thread::spawn(move || {
            // The computer must not fall asleep in the middle.
            unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
            wipe::wipe(&e, &q, wipe::threads());
            unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
            let _ = tx.send(());
        });
        let now = Instant::now();
        self.job = Some(Job { p, entries, end, start: now, seen: (now, 0, 0.0) });
        self.bar = Spring::at(0.0);
        let s = self.working();
        self.turn(s);
    }
    fn working(&mut self) -> Stage {
        let Some(j) = &mut self.job else { return Stage::Nothing };
        let items = j.p.files.load(Relaxed);
        let past = j.seen.0.elapsed().as_secs_f32();
        if past >= 0.5 {
            let now = (items - j.seen.1) as f32 / past;
            let calm = if j.seen.2 == 0.0 { now } else { j.seen.2 * 0.6 + now * 0.4 };
            j.seen = (Instant::now(), items, calm);
        }
        // Two digits are enough to read, and more would only flicker.
        let speed = j.seen.2 as u64;
        let round = 10u64.pow(speed.max(1).ilog10().saturating_sub(1));
        let name = j.entries.get(j.p.now.load(Relaxed)).map(|e| e.name.clone()).unwrap_or_default();
        Stage::Working { share: j.p.share(), name, items, bytes: j.p.bytes.load(Relaxed), speed: speed / round * round, stopping: j.p.stop.load(Relaxed) }
    }
    /// Shows how far it is; at the end how it went.
    fn watch(&mut self) -> Result<()> {
        if let Some(r) = &self.found {
            match r.try_recv() {
                Err(TryRecvError::Empty) => return Ok(()),
                r => self.entries = r.unwrap_or_default(),
            }
            self.found = None;
            let there = self.entries.iter().filter(|e| e.exists).count() as u64;
            let s = if there == 0 { Stage::Nothing } else { Stage::Ask { entries: there, bytes: self.entries.iter().map(|e| e.size).sum() } };
            self.turn(s);
        }
        let Some(j) = &self.job else { return Ok(()) };
        if j.end.try_recv() == Err(TryRecvError::Empty) {
            let s = self.working();
            if s != self.stage {
                if let Stage::Working { share, .. } = s {
                    self.bar.to = share;
                }
                self.stage = s;
                self.surf.dirty = true;
            }
            return Ok(());
        }
        let Some(j) = self.job.take() else { return Ok(()) };
        let (p, secs) = (&j.p, j.start.elapsed().as_secs_f32());
        let (items, bytes) = (p.files.load(Relaxed), p.bytes.load(Relaxed));
        let left = (j.entries.len() - p.entries.load(Relaxed)) as u64;
        let stopped = p.stop.load(Relaxed) && left > 0;
        log(&format!("{items} items, {bytes} bytes in {secs:.1} s, {:.0}/s, {} threads, {left} entries left, {} errors{}", items as f32 / secs, wipe::threads(), p.kept.load(Relaxed), if stopped { ", stopped" } else { "" }));
        for (c, n) in p.errors.lock().unwrap().iter() {
            log(&format!("error {c:08x}: {n} times"));
        }
        tell_windows();
        let s = if stopped { Stage::Stopped { items, bytes } } else { Stage::Done { items, bytes, secs, left } };
        let hidden = !self.open;
        self.turn(s);
        if hidden {
            // A good end needs nobody; anything else has to be seen.
            if left == 0 { self.quit = true } else { self.appear()? }
        }
        Ok(())
    }

    fn act(&mut self, b: Button) {
        match b {
            Button::Empty => self.begin(),
            Button::Stop => {
                if let Some(j) = &self.job {
                    j.p.stop.store(true, Relaxed);
                }
            }
            Button::Show => {
                show_bin();
                self.vanish();
            }
            Button::No | Button::Hide | Button::Close => self.vanish(),
        }
    }
    fn event(&mut self, e: Event) -> Result<()> {
        let at = || ((e.l.0 as i16) as f32 / self.surf.s - MARGIN, ((e.l.0 >> 16) as i16) as f32 / self.surf.s - MARGIN);
        match e.m {
            WM_FRONT => self.appear()?,
            WM_BACKGROUND if self.open => {
                self.surf.take_background([MARGIN, MARGIN, W, self.tall.to]);
                if self.waiting.take().is_some() {
                    self.surf.light.x = self.surf.light.to;
                    self.show.aim(1.0, 0.0);
                }
            }
            WM_DISPLAYCHANGE if self.open => {
                self.vanish();
                self.appear()?;
            }
            WM_CLOSE => self.vanish(),
            _ if !self.open => {}
            WM_MOUSEMOVE => {
                let o = self.stage.at(at());
                if o != self.over {
                    (self.over, self.surf.dirty) = (o, true);
                }
            }
            WM_LBUTTONDOWN => {
                self.held = self.stage.at(at());
                if let Some(b) = self.held {
                    self.feels.down(b);
                }
                self.surf.dirty = true;
            }
            WM_LBUTTONUP => {
                let b = self.stage.at(at());
                self.feels.up();
                if let Some(b) = self.held.take().filter(|h| Some(*h) == b) {
                    self.act(b);
                }
                self.surf.dirty = true;
            }
            WM_KEYDOWN => {
                let again = e.l.0 >> 30 & 1 == 1;
                match (VIRTUAL_KEY(e.w.0 as u16), &self.stage) {
                    (VK_RETURN, Stage::Ask { .. }) if !again && self.opened.elapsed() > CARE => self.act(Button::Empty),
                    (VK_RETURN, Stage::Done { .. } | Stage::Stopped { .. } | Stage::Nothing) if !again => self.vanish(),
                    // While it works this only puts the panel away.
                    (VK_ESCAPE, _) => self.vanish(),
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn step(&mut self, dt: f32) -> bool {
        if self.waiting.is_some_and(|t| t.elapsed() >= PATIENCE) {
            self.waiting = None;
            self.show.aim(1.0, 0.0);
        }
        if self.until.is_some_and(|t| Instant::now() > t) {
            self.vanish();
        }
        let mut busy = if self.open { self.show.step(dt, 420.0, 27.0, 0.002) } else { self.show.step(dt, 700.0, 53.0, 0.01) };
        busy |= self.tall.step(dt, 380.0, 31.0, 0.2);
        busy |= self.fresh.step(dt, 240.0, 31.0, 0.004);
        busy |= self.bar.step(dt, 60.0, 16.0, 0.001);
        busy |= self.surf.light.step(dt, 120.0, 22.0, 0.01);
        busy | self.feels.step(dt, false, self.stage.buttons().into_iter().map(|b| (b.0, false)), self.over)
    }
    fn draw(&mut self, sync: bool) -> Result<()> {
        self.surf.dirty = false;
        if HAND.replace(self.over.is_some()) != self.over.is_some() {
            // Asks for the cursor again without waiting for the pointer to move.
            let _ = unsafe { PostMessageW(Some(self.hwnd), WM_SETCURSOR, WPARAM(self.hwnd.0 as usize), LPARAM(HTCLIENT as isize)) };
        }
        let far = if self.open { 0.90 } else { 0.95 };
        let (k, a) = (far + (1.0 - far) * self.show.x, (self.show.x * if self.open { 1.6 } else { 1.0 }).clamp(0.0, 1.0));
        let h = self.tall.x;
        let at = View { k, x: MARGIN + W / 2.0 * (1.0 - k), y: MARGIN + h / 2.0 * (1.0 - k) };
        self.surf.frame(view::shape(k, h, a), self.glass as u8 as f32, sync, |i, light| {
            i.view(at);
            view::draw(i, &self.stage, self.sk, light, self.bar.x, &self.feels, at, self.fresh.x.clamp(0.0, 1.0));
        })
    }
}

/// The icon of the bin and open windows learn about it.
fn tell_windows() {
    windows_core::link!("shell32.dll" "system" fn SHUpdateRecycleBinIcon());
    unsafe { SHUpdateRecycleBinIcon() };
}
fn show_bin() {
    // Our own file manager has a page for it, unless it is off or this program is alone.
    let cfg = std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default();
    let off = cfg.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).any(|(n, v)| n.trim() == "files" && v.trim() == "0");
    if !off && !cfg!(feature = "standalone") && std::env::current_exe().and_then(|e| std::process::Command::new(e).args(["--files", "bin"]).spawn()).is_ok() {
        return;
    }
    let r = unsafe { ShellExecuteW(None, w!("open"), w!("shell:RecycleBinFolder"), None, None, SW_SHOWNORMAL) };
    if r.0 as isize <= 32 {
        log(&format!("open the bin: {}", r.0 as isize));
    }
}

/// Language and style from the settings file that all parts share.
fn settings() -> (bool, bool) {
    let s = std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default();
    let get = |k: &str| s.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).filter(|(n, _)| n.trim() == k).map(|(_, v)| v.trim()).last();
    let mut b = [0u16; 85];
    unsafe { GetUserDefaultLocaleName(&mut b) };
    let sk = match get("lang") {
        Some("sk") => true,
        Some("en") => false,
        _ => b[..2] == [b's' as u16, b'k' as u16],
    };
    (sk, get("style") != Some("solid"))
}
/// The same shade as in the search.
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

fn entries() -> Vec<Entry> {
    // Tests of the panel use a made-up drive.
    #[cfg(feature = "shots")]
    return std::env::var("ULTRA_TEST_DRIVE").ok().and_then(|d| bins::Bin::open(&format!(r"\??\{d}\"), "S-1-5-21-1-2-3-1001")).map(|b| Arc::new(b).entries().0).unwrap_or_default();
    #[cfg(not(feature = "shots"))]
    bins::all()
}

fn make() -> Result<App> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hi, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: CLASS, ..Default::default() });
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP, CLASS, w!("Ultra Trash"), WS_POPUP, 0, 0, 10, 10, None, None, Some(hi), None)?;
        let (tx, found) = channel();
        std::thread::spawn(move || tx.send(entries()));
        let (sk, glass) = settings();
        if let Some(c) = accent_color() {
            draw::set_accent(c);
        }
        let zero = Spring::at(0.0);
        let mut a = App {
            hwnd,
            sk,
            glass,
            surf: Surface::new(hwnd),
            monitor: RECT::default(),
            stage: Stage::Reading,
            found: Some(found),
            entries: vec![],
            job: None,
            open: false,
            opened: Instant::now(),
            waiting: None,
            show: zero,
            tall: Spring::at(Stage::Reading.height()),
            fresh: Spring::at(1.0),
            bar: zero,
            feels: Default::default(),
            over: None,
            held: None,
            until: None,
            quit: false,
        };
        a.appear()?;
        Ok(a)
    }
}

fn run(a: &mut App) -> Result<()> {
    let (mut last, mut visible, mut lost) = (Instant::now(), true, 0);
    loop {
        let mut m = MSG::default();
        unsafe {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        while let Some(e) = EVENTS.with_borrow_mut(|q| q.pop_front()) {
            a.event(e)?;
        }
        a.watch()?;
        let dt = last.elapsed().as_secs_f32().min(0.033);
        last = Instant::now();
        let busy = a.step(dt);
        let now = a.open || a.show.x > 0.0;
        if now && (busy || a.surf.dirty) {
            match a.draw(true) {
                Ok(()) => lost = 0,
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
            let _ = unsafe { ShowWindow(a.hwnd, SW_HIDE) };
        }
        visible = now;
        if a.quit || !now && a.job.is_none() {
            return Ok(());
        }
        if !(now && busy) && EVENTS.with_borrow(|q| q.is_empty()) {
            let rest = if a.found.is_some() || a.waiting.is_some() { 8 } else if a.job.is_some() { 100 } else { a.until.map_or(1000, |t| t.saturating_duration_since(Instant::now()).as_millis() as u32 + 1) };
            unsafe { MsgWaitForMultipleObjectsEx(None, rest, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
            last = Instant::now() - Duration::from_millis(8);
        }
    }
}

pub fn main(args: &[String]) {
    match args.iter().map(|a| a.as_str()).collect::<Vec<_>>()[..] {
        #[cfg(feature = "shots")]
        ["--shots", dir] => return shots::run(dir).unwrap(),
        ["--measure", ref n @ ..] => {
            if let Err(e) = measure::run(n.first().and_then(|n| n.parse().ok()).unwrap_or(10_000).clamp(200, 200_000)) {
                log(&format!("measure: {e}"));
            }
            return;
        }
        _ => {}
    }
    std::panic::set_hook(Box::new(|p| log(&format!("crash: {p}"))));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        // Two at once would only be in each other's way; the running one comes to the front.
        let Ok(_one) = CreateMutexW(None, false, w!("Local\\UltraTrash")) else { return };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(h) = FindWindowW(CLASS, None) {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                let _ = AllowSetForegroundWindow(pid);
                let _ = PostMessageW(Some(h), WM_FRONT, WPARAM(0), LPARAM(0));
            }
            return;
        }
    }
    let mut a = match make() {
        Ok(a) => a,
        Err(e) => {
            log(&format!("no panel, Windows does it: {e}"));
            // With its own question and progress.
            let _ = unsafe { SHEmptyRecycleBinW(None, None, 0) };
            return;
        }
    };
    if let Err(e) = run(&mut a) {
        log(&format!("stopped: {e}"));
        // What was begun is finished also without a panel.
        if let Some(j) = a.job.take() {
            let _ = j.end.recv();
            tell_windows();
        }
    }
    capture::stop();
}
