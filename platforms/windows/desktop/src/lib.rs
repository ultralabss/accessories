//! The icons on the desktop: anywhere, on the grid, or in an order that is kept. See README.md.
#![cfg_attr(not(windows), allow(dead_code))]
mod config;
#[cfg(all(windows, feature = "fake"))]
mod fake;
#[cfg(windows)]
mod facts;
#[cfg(windows)]
mod keep;
mod layout;
#[cfg(windows)]
mod menu;
#[cfg(windows)]
mod view;
#[cfg(all(test, windows, not(feature = "fake")))]
mod wine;

#[cfg(windows)]
pub use app::*;

#[cfg(windows)]
mod app {
    use crate::{
        config::{self, Config},
        facts::{self, Added},
        keep,
        layout::{order, Snapshot, Sort, ALL, AUTO_ARRANGE, SNAP},
        menu,
        view::{self, View},
    };
    use std::{
        cell::RefCell,
        path::PathBuf,
        time::{Duration, Instant},
    };
    use windows::{
        core::*,
        Win32::{
            Foundation::*,
            System::{Com::*, LibraryLoader::*},
            UI::{Shell::*, WindowsAndMessaging::*},
        },
    };

    /// The window that stands for the program: receives messages, `WM_CLOSE` quits.
    pub const INPUT: PCWSTR = w!("UltraDesktopInput");
    const FILES: u32 = WM_APP + 1;
    const TIMER: usize = 1;

    pub fn data_dir() -> PathBuf {
        let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories");
        let _ = std::fs::create_dir_all(&d);
        d
    }
    pub fn log(s: &str) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("desktop.log")) {
            let _ = writeln!(f, "{s}");
        }
    }
    fn message(name: PCWSTR) -> u32 {
        unsafe { RegisterWindowMessageW(name) }
    }
    /// The number of the chosen line in `ALL`, from the menu.
    const CHOSEN: PCWSTR = w!("UltraAccessories.DesktopSort");
    /// A newer copy takes over; the layout of Windows stays in its note.
    const HAND_OVER: PCWSTR = w!("UltraAccessories.DesktopHandOver");
    const SETTINGS: PCWSTR = w!("UltraAccessories.SettingsChanged");
    /// Widgets came, went or moved.
    const AREAS: PCWSTR = w!("UltraAccessories.WidgetAreas");

    enum Event {
        Chosen(Sort),
        Settings,
        /// Something appeared, vanished or changed.
        Files,
        /// Windows may have moved the icons: other resolution or another free area.
        Moved,
        Widgets,
        Explorer,
        Tick,
        Quit { back: bool },
    }
    thread_local!(static ENDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    thread_local!(static QUEUE: RefCell<Vec<Event>> = const { RefCell::new(vec![]) });

    extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        thread_local!(static IDS: [u32; 5] = [CHOSEN, HAND_OVER, SETTINGS, w!("TaskbarCreated"), AREAS].map(message));
        let e = match m {
            WM_TIMER => Event::Tick,
            FILES => Event::Files,
            WM_DISPLAYCHANGE => Event::Moved,
            WM_SETTINGCHANGE if w.0 as u32 == SPI_SETWORKAREA.0 => Event::Moved,
            WM_CLOSE => Event::Quit { back: true },
            // Windows is shutting down, and Explorer with it. The next start goes on from here.
            WM_ENDSESSION if w.0 != 0 => {
                ENDING.set(true);
                Event::Quit { back: false }
            }
            _ => {
                let id = IDS.with(|i| i.iter().position(|i| *i == m));
                match id {
                    Some(0) => match ALL.get(w.0) {
                        Some(a) => Event::Chosen(a.0),
                        None => return LRESULT(0),
                    },
                    Some(1) => Event::Quit { back: false },
                    Some(2) => Event::Settings,
                    Some(3) => Event::Explorer,
                    Some(4) => Event::Widgets,
                    _ => return unsafe { DefWindowProcW(h, m, w, l) },
                }
            }
        };
        QUEUE.with_borrow_mut(|q| q.push(e));
        LRESULT(0)
    }

    struct App {
        input: HWND,
        command: String,
        cfg: Config,
        view: Option<View>,
        /// How many icons there were at the last look, and for how many looks. Explorer fills the desktop step by step.
        seen: (i32, u32),
        ready: bool,
        /// Put the icons in place at this time. With `true`, all of them and not only the order.
        due: Option<(Instant, bool)>,
        saved: Option<Snapshot>,
        front: bool,
        /// Failed tries to reach Explorer in a row.
        failed: u32,
        added: Added,
    }

    impl App {
        fn menu(&self) {
            let check = data_dir().join("check.ico");
            let _ = std::fs::write(&check, include_bytes!("../assets/check.ico"));
            if let Err(e) = menu::add(&self.command, self.cfg.sort, &check.to_string_lossy()) {
                log(&format!("menu: {e}"));
            }
        }
        fn start(&mut self) {
            self.menu();
            self.again();
        }
        /// Waits for Explorer, then goes on.
        fn again(&mut self) {
            (self.view, self.ready, self.seen, self.due) = (None, false, (-1, 0), None);
            self.timer(500);
        }
        fn timer(&self, ms: u32) {
            unsafe { SetTimer(Some(self.input), TIMER, ms, None) };
        }
        fn stop(&mut self) {
            let _ = unsafe { KillTimer(Some(self.input), TIMER) };
            (self.view, self.ready, self.due) = (None, false, None);
        }
        fn later(&mut self, ms: u64, all: bool) {
            if self.ready {
                let all = all || self.due.is_some_and(|d| d.1);
                self.due = Some((Instant::now() + Duration::from_millis(ms), all));
                self.timer(250);
            }
        }

        fn save(&mut self, v: &View) -> Result<()> {
            let s = v.snapshot()?;
            // Explorer on its way out shows nothing.
            if self.saved.as_ref() != Some(&s) && !s.at.is_empty() {
                keep::save_ours(&s);
                self.saved = Some(s);
            }
            Ok(())
        }
        /// `all`: also those that the user placed.
        fn arrange(&mut self, v: &View, all: bool) -> Result<()> {
            let t = Instant::now();
            if all {
                self.saved = keep::load_ours(view::screen());
                if let Some(s) = &self.saved {
                    v.place(&v.grid(None)?.back(&s.at, &v.snapshot()?.at), s.flags)?;
                }
            }
            if let Some(sort) = self.cfg.sort.filter(|s| s.orders()) {
                let mut l = facts::collect(&v.items()?, sort, &self.added);
                order(&mut l, sort, facts::names);
                let n = v.place(&v.grid(self.cfg.dock)?.without(&v.widgets()).lay(l.into_iter().map(|i| i.id)), SNAP)?;
                log(&format!("{}: {n} moved, {} ms", sort.key(), t.elapsed().as_millis()));
            }
            // An order went around them already.
            let widgets = v.widgets();
            if !widgets.is_empty() && !self.cfg.sort.is_some_and(|s| s.orders()) {
                let now = v.snapshot()?;
                let to = v.grid(self.cfg.dock)?.without(&widgets).uncover(&now.at, &widgets);
                // Where Windows lines them up itself they would only jump back.
                if !to.is_empty() && now.flags & AUTO_ARRANGE == 0 {
                    log(&format!("{} icons gave way to widgets", v.place(&to, now.flags)?));
                }
            }
            self.save(v)
        }
        fn choose(&mut self, v: &View, sort: Sort) -> Result<()> {
            match sort {
                Sort::None => {
                    v.place(&Default::default(), 0)?;
                }
                Sort::Grid => {
                    let g = v.grid(self.cfg.dock)?.without(&v.widgets());
                    v.place(&g.snap(&v.snapshot()?.at), SNAP)?;
                }
                _ => {}
            }
            log(&format!("chosen: {}", sort.key()));
            self.arrange(v, false)
        }

        fn tick(&mut self) -> Result<()> {
            let v = match self.view.take() {
                Some(v) => v,
                None => View::open()?,
            };
            if !self.ready {
                let n = v.count()?;
                self.seen = (n, if n == self.seen.0 { self.seen.1 + 1 } else { 0 });
                // An empty desktop is possible, but more likely Explorer is not there yet.
                if self.seen.1 >= if n == 0 { 20 } else { 2 } {
                    if !keep::remember(&v) {
                        self.stop();
                        return Ok(());
                    }
                    self.added.note(v.items()?.iter().map(|i| i.1.as_str()), false);
                    log(&v.describe());
                    self.arrange(&v, true)?;
                    self.ready = true;
                    self.timer(5000);
                }
            } else if let Some((t, all)) = self.due {
                if Instant::now() >= t && !v.busy() {
                    self.due = None;
                    self.timer(5000);
                    self.arrange(&v, all)?;
                }
            } else {
                // Once more after leaving it. While a game or a program is in front this asks for nothing.
                let front = view::in_front();
                if (front || self.front) && !v.busy() {
                    let sorted = self.cfg.sort.is_some_and(|s| s.orders());
                    if sorted && self.saved.as_ref() != Some(&v.snapshot()?) {
                        // Dragged out of the order: it goes back, as on a Mac.
                        self.arrange(&v, false)?;
                    } else {
                        self.save(&v)?;
                    }
                }
                self.front = front;
            }
            self.view = Some(v);
            self.failed = 0;
            Ok(())
        }

        fn event(&mut self, e: Event) -> Result<()> {
            match e {
                Event::Tick => self.tick()?,
                Event::Settings => {
                    let c = Config::parse(&std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default());
                    let old = std::mem::replace(&mut self.cfg, c);
                    if old.on && !c.on {
                        self.leave();
                        keep::leave(false);
                    } else if !old.on && c.on {
                        self.start();
                    } else if c.on && c.sort != old.sort {
                        self.menu();
                        if let (Some(s), true, Some(v)) = (c.sort, self.ready, self.view.take()) {
                            self.due = None;
                            self.choose(&v, s)?;
                            self.view = Some(v);
                        }
                    } else if c.on && c.dock != old.dock {
                        self.later(500, false);
                    }
                }
                Event::Chosen(s) if self.cfg.on => {
                    let p = data_dir().join("island.cfg");
                    let new = std::fs::read(&p).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(vec![]) } else { Err(e) });
                    if let Err(e) = new.and_then(|t| config::write(&p, &config::with(&String::from_utf8_lossy(&t), "desktop_sort", s.key()))) {
                        log(&format!("island.cfg: {e}"));
                    }
                    let _ = unsafe { PostMessageW(Some(HWND_BROADCAST), message(SETTINGS), WPARAM(0), LPARAM(0)) };
                    self.cfg.sort = Some(s);
                    self.menu();
                    if let (true, Some(v)) = (self.ready, self.view.take()) {
                        self.due = None;
                        self.choose(&v, s)?;
                        self.view = Some(v);
                    }
                }
                Event::Files if self.cfg.on => {
                    if let (true, Some(v)) = (self.ready, &self.view) {
                        self.added.note(v.items()?.iter().map(|i| i.1.as_str()), true);
                        if self.cfg.sort.is_some_and(|s| s.orders()) {
                            self.later(800, false);
                        }
                    }
                }
                // The last saved positions come back once Windows is done.
                Event::Moved => self.later(1500, true),
                Event::Widgets if self.cfg.on => self.later(300, false),
                Event::Explorer if self.cfg.on => self.again(),
                _ => {}
            }
            Ok(())
        }
        /// Keeps our layout for the next time.
        fn leave(&mut self) {
            if let (true, None, Some(v)) = (self.ready, self.due, self.view.take()) {
                if let Err(e) = self.save(&v) {
                    log(&format!("not saved: {e}"));
                }
            }
            self.stop();
        }
    }

    fn input() -> Result<HWND> {
        unsafe {
            let over = message(HAND_OVER);
            for _ in 0..100 {
                let Ok(h) = FindWindowW(INPUT, None) else { break };
                let _ = PostMessageW(Some(h), over, WPARAM(0), LPARAM(0));
                std::thread::sleep(Duration::from_millis(50));
            }
            let i: HINSTANCE = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_raw), hInstance: i, lpszClassName: INPUT, ..Default::default() });
            CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, INPUT, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(i), None)
        }
    }
    unsafe extern "system" fn proc_raw(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        proc(h, m, w, l)
    }

    /// Asks to be told about changes on the user's and the shared desktop.
    fn watch(input: HWND) {
        for f in [&FOLDERID_Desktop, &FOLDERID_PublicDesktop] {
            let Ok(p) = (unsafe { SHGetKnownFolderIDList(f, 0, None) }) else { continue };
            let id = view::Id(p);
            let what = SHCNE_CREATE.0 | SHCNE_DELETE.0 | SHCNE_MKDIR.0 | SHCNE_RMDIR.0 | SHCNE_RENAMEITEM.0 | SHCNE_RENAMEFOLDER.0 | SHCNE_UPDATEITEM.0 | SHCNE_UPDATEDIR.0;
            unsafe { SHChangeNotifyRegister(input, SHCNRF_InterruptLevel | SHCNRF_ShellLevel, what as i32, FILES, 1, &SHChangeNotifyEntry { pidl: id.0, fRecursive: false.into() }) };
        }
    }

    fn run(prefix: &[&str]) -> Result<()> {
        unsafe {
            view::aware();
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let input = input()?;
            keep::start_guard(prefix);
            watch(input);
            let exe = std::env::current_exe().unwrap_or_default();
            let command = format!("\"{}\" {}", exe.display(), prefix.iter().copied().chain(["--sort"]).collect::<Vec<_>>().join(" "));
            let cfg = Config::parse(&std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default());
            let mut a = App { input, command, cfg, view: None, seen: (-1, 0), ready: false, due: None, saved: None, front: false, failed: 0, added: Added::load() };
            if cfg.on {
                a.start();
            } else {
                // Left behind by a crash that took the guard with it.
                keep::leave(false);
            }
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                DispatchMessageW(&m);
                for e in QUEUE.take() {
                    if let Event::Quit { back } = e {
                        if ENDING.get() {
                            a.stop();
                        }
                        a.leave();
                        if back {
                            keep::leave(true);
                        }
                        let _ = DestroyWindow(input);
                        return Ok(());
                    }
                    if let Err(e) = a.event(e) {
                        a.failed += 1;
                        if a.failed <= 3 {
                            log(&format!("Explorer: {e}"));
                        }
                        a.again();
                        if a.failed > 60 {
                            a.timer(10_000);
                        }
                    }
                }
            }
            Ok(())
        }
    }

    /// Notes the layout of Windows before the bar takes its strip. Call it before the other parts start.
    /// It takes a moment and gives up after two seconds.
    pub fn remember() {
        let (done, wait) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            view::aware_thread();
            let cfg = Config::parse(&std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default());
            if cfg.on && unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok() {
                // At sign-in the desktop is still empty; then the note is made later.
                if let Some(v) = View::open().ok().filter(|v| v.count().is_ok_and(|n| n > 0)) {
                    keep::remember(&v);
                }
            }
            if cfg!(debug_assertions) {
                eprintln!("{:?} icons kept", std::thread::current().id()); // TRACE
            }
            let _ = done.send(());
        });
        let _ = wait.recv_timeout(Duration::from_secs(2));
    }

    /// `prefix` holds the arguments with which the program that contains this one gets here again.
    pub fn main(prefix: &[&str], args: &[String]) {
        match args.iter().map(|a| a.as_str()).collect::<Vec<_>>()[..] {
            ["--guard", pid] => return keep::guard(pid.parse().unwrap_or(0)),
            ["--restore"] => return keep::by_hand(),
            ["--sort", value] => {
                if let (Some(n), Ok(h)) = (ALL.iter().position(|a| a.1 == value), unsafe { FindWindowW(INPUT, None) }) {
                    let _ = unsafe { PostMessageW(Some(h), message(CHOSEN), WPARAM(n), LPARAM(0)) };
                }
                return;
            }
            _ => {}
        }
        let _ = std::fs::rename(data_dir().join("desktop.log"), data_dir().join("desktop.old.log"));
        std::panic::set_hook(Box::new(|p| log(&format!("crash: {p}"))));
        if let Err(e) = run(prefix) {
            log(&format!("stopped: {e}"));
        }
    }
}
