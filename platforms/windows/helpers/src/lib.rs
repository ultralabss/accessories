//! Small fixes of how Windows behaves, each with a switch of its own. See README.md.
#![cfg_attr(not(windows), allow(dead_code))]
mod config;
mod downloads;
#[cfg(windows)]
#[path = "../../island/src/fullscreen.rs"]
#[allow(dead_code)]
mod fullscreen;
#[cfg(windows)]
#[path = "../../switch/src/judge.rs"]
mod judge;
#[cfg(windows)]
#[path = "../../island/src/snap.rs"]
#[allow(dead_code)]
mod snap;
#[cfg(windows)]
#[path = "../../switch/src/tap.rs"]
mod tap;
pub mod modes;
#[cfg(windows)]
mod corners;
#[cfg(windows)]
mod focus;
#[cfg(windows)]
mod keyboards;
#[cfg(windows)]
#[path = "../../island/src/micmute.rs"]
mod micmute;
#[cfg(windows)]
mod places;
#[cfg(windows)]
mod session;
#[cfg(windows)]
mod shot;
#[cfg(windows)]
mod sound;
#[cfg(windows)]
mod unzip;
#[cfg(windows)]
mod win;

#[cfg(windows)]
pub use app::main;
#[cfg(windows)]
use app::{data_dir, log};

#[cfg(windows)]
mod app {
    use crate::{
        config::{Act, Config},
        corners::{self, Corners},
        focus::{self, Guard},
        keyboards::{self, Cleaner, Memory},
        modes::{self, Modes},
        places::Places,
        session, shot, sound,
        unzip::Unzip,
    };
    use std::{
        cell::RefCell,
        path::PathBuf,
        sync::{atomic::Ordering::SeqCst, mpsc::Sender},
        time::{Duration, Instant},
    };
    use windows::{
        core::*,
        Win32::{
            Foundation::*,
            System::{Com::*, LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount, Threading::SetProcessShutdownParameters},
            UI::{Accessibility::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
        },
    };

    /// The window that stands for the program: receives messages, `WM_CLOSE` quits.
    const INPUT: PCWSTR = w!("UltraHelpers");
    const MIC: i32 = 1;
    const SIGNAL: i32 = 2;
    const SHOT: i32 = 3;
    const PRINT: i32 = 4;
    const MODE: i32 = 5;
    const WIN_S: i32 = 6;
    /// How often the windows and keyboards are looked at.
    const LOOK: Duration = Duration::from_secs(5);
    /// Nobody is here: what moves now is not the user's doing.
    const IDLE: u32 = 60_000;
    /// A window needs a moment to pass the keyboard to its field.
    const FOCUS: Duration = Duration::from_millis(150);

    pub fn data_dir() -> PathBuf {
        let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories");
        let _ = std::fs::create_dir_all(&d);
        d
    }
    pub fn log(s: &str) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("helpers.log")) {
            let _ = writeln!(f, "{s}");
        }
    }

    enum Event {
        Settings,
        /// The bar is about to change the sound device, because the user chose one.
        SoundChosen,
        /// The user wants what was open before the restart.
        Reopen,
        Screens,
        Front(isize),
        /// A window was moved or resized by hand.
        Moved,
        Key((u16, bool, bool), u32),
        Hotkey(i32),
        /// What the settings, the bar or the island want of the modes.
        Mode(usize, usize),
        Quit,
    }
    thread_local!(static QUEUE: RefCell<Vec<Event>> = const { RefCell::new(vec![]) });
    fn push(e: Event) {
        QUEUE.with_borrow_mut(|q| q.push(e));
    }
    fn changed() -> u32 {
        thread_local!(static ID: u32 = unsafe { RegisterWindowMessageW(w!("UltraAccessories.SettingsChanged")) });
        ID.with(|i| *i)
    }

    fn chosen() -> u32 {
        thread_local!(static ID: u32 = unsafe { RegisterWindowMessageW(w!("UltraAccessories.SoundChosen")) });
        ID.with(|i| *i)
    }

    extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match m {
            WM_INPUT => {
                if let Some(k) = focus::read(l) {
                    push(Event::Key(k, unsafe { GetMessageTime() } as u32));
                }
            }
            WM_HOTKEY => push(Event::Hotkey(w.0 as i32)),
            WM_DISPLAYCHANGE => push(Event::Screens),
            WM_CLOSE => {
                session::quit();
                push(Event::Quit);
                return LRESULT(0);
            }
            WM_QUERYENDSESSION => {
                session::ENDING.store(true, SeqCst);
                return LRESULT(1);
            }
            // A program refused, Windows goes on.
            WM_ENDSESSION if w.0 == 0 => session::ENDING.store(false, SeqCst),
            WM_ENDSESSION => {
                // Only a moment is left.
                keyboards::free_shortcuts();
                shot::free_print();
                push(Event::Quit);
            }
            _ if m == changed() => push(Event::Settings),
            _ if m == session::message() => {
                // 0 only asks how many things there are.
                if w.0 == 1 {
                    push(Event::Reopen);
                }
                return LRESULT(session::COUNT.load(SeqCst) as _);
            }
            _ if m == modes::message() => push(Event::Mode(w.0, l.0 as usize)),
            _ if m == chosen() => push(Event::SoundChosen),
            _ => {}
        }
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    extern "system" fn event(_: HWINEVENTHOOK, e: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
        if object == OBJID_WINDOW.0 && child == 0 && !h.is_invalid() {
            push(if e == EVENT_SYSTEM_FOREGROUND { Event::Front(h.0 as isize) } else { Event::Moved });
        }
    }
    /// Told from outside, nothing is loaded into other programs.
    fn hook(e: u32) -> HWINEVENTHOOK {
        unsafe { SetWinEventHook(e, e, None, Some(event), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) }
    }

    struct App {
        input: HWND,
        cfg: Config,
        places: Places,
        guard: Option<Guard>,
        memory: Option<Memory>,
        cleaner: Option<Cleaner>,
        corners: Corners,
        sound: Option<Sender<sound::Cmd>>,
        session: Option<Sender<()>>,
        unzip: Option<Unzip>,
        modes: Modes,
        win_s: shot::WinS,
        look: Instant,
        typed: Option<Instant>,
    }

    impl App {
        /// `old` is `None` at the start.
        fn apply(&mut self, old: Option<Config>) {
            let c = self.cfg.clone();
            unsafe {
                if old.as_ref().is_none_or(|o| o.mic_hotkey != c.mic_hotkey) {
                    let _ = UnregisterHotKey(Some(self.input), MIC);
                    if let Some((m, k)) = c.mic_hotkey {
                        if let Err(e) = RegisterHotKey(Some(self.input), MIC, HOT_KEY_MODIFIERS(m) | MOD_NOREPEAT, k) {
                            log(&format!("microphone shortcut: {e}"));
                        }
                    }
                }
                if old.as_ref().is_none_or(|o| o.mode_hotkey != c.mode_hotkey) {
                    let _ = UnregisterHotKey(Some(self.input), MODE);
                    if let Some((m, k)) = c.mode_hotkey {
                        if let Err(e) = RegisterHotKey(Some(self.input), MODE, HOT_KEY_MODIFIERS(m) | MOD_NOREPEAT, k) {
                            log(&format!("mode shortcut: {e}"));
                        }
                    }
                }
                if old.as_ref().is_none_or(|o| o.shot != c.shot) {
                    let _ = UnregisterHotKey(Some(self.input), SHOT);
                    if let Some((m, k)) = c.shot {
                        if let Err(e) = RegisterHotKey(Some(self.input), SHOT, HOT_KEY_MODIFIERS(m) | MOD_NOREPEAT, k) {
                            log(&format!("screenshot shortcut: {e}"));
                        }
                    }
                }
                // At the start also what a crash has left behind.
                if old.as_ref().is_none_or(|o| o.shot_print != c.shot_print) {
                    let _ = UnregisterHotKey(Some(self.input), PRINT);
                    if c.shot_print {
                        shot::take_print();
                        if let Err(e) = RegisterHotKey(Some(self.input), PRINT, MOD_NOREPEAT, VK_SNAPSHOT.0 as u32) {
                            log(&format!("print screen: {e}"));
                        }
                    } else {
                        shot::free_print();
                    }
                }
                if c.focus_keep != self.guard.is_some() {
                    if c.focus_keep {
                        if let Err(e) = RegisterHotKey(Some(self.input), SIGNAL, HOT_KEY_MODIFIERS(0), focus::SIGNAL.0 as u32) {
                            log(&format!("signal: {e}"));
                        }
                        let mut g = Guard::default();
                        g.front(GetForegroundWindow().0 as isize, Instant::now());
                        self.guard = Some(g);
                    } else {
                        let _ = UnregisterHotKey(Some(self.input), SIGNAL);
                        self.guard = None;
                    }
                    focus::listen(self.input, c.focus_keep);
                }
            }
            if c.reopen != self.session.is_some() {
                self.session = c.reopen.then(session::start);
            }
            if c.unzip != self.unzip.is_some() {
                self.unzip = c.unzip.then(|| Unzip::start(c.unzip_bin));
            }
            if let Some(u) = &self.unzip {
                u.bin(c.unzip_bin);
            }
            if !c.reopen {
                session::forget();
            }
            if !c.win_return {
                self.places = Places::default();
            }
            match (c.keys_app, self.memory.is_some()) {
                (true, false) => self.memory = Some(Memory::start()),
                (false, true) => self.memory.take().into_iter().for_each(Memory::stop),
                _ => {}
            }
            if c.keys_clean != self.cleaner.is_some() {
                self.cleaner = c.keys_clean.then(Cleaner::default);
            }
            // At the start also what a crash has left behind.
            if old.as_ref().is_none_or(|o| o.keys_fixed != c.keys_fixed) {
                if c.keys_fixed { keyboards::fix_shortcuts() } else { keyboards::free_shortcuts() }
            }
            if self.sound.is_none() && (c.sound_keep || c.mic_keep || c.mic_hotkey.is_some()) {
                self.sound = Some(sound::start());
            }
            if let Some(s) = &self.sound {
                let _ = s.send(sound::Cmd::Keep(c.sound_keep, c.mic_keep));
            }
            self.look = Instant::now();
        }
        fn event(&mut self, e: Event) {
            let now = Instant::now();
            match e {
                Event::Settings => {
                    self.modes.settings();
                    let c = read();
                    if c != self.cfg {
                        let old = std::mem::replace(&mut self.cfg, c);
                        self.apply(Some(old));
                    }
                }
                Event::SoundChosen => {
                    if let Some(s) = &self.sound {
                        let _ = s.send(sound::Cmd::Chosen);
                    }
                }
                Event::Reopen => {
                    if let Some(s) = &self.session {
                        let _ = s.send(());
                    }
                }
                Event::Screens if self.cfg.win_return => self.places.changed(now),
                Event::Moved if self.cfg.win_return => {
                    self.places.by_hand();
                    self.places.note(now);
                }
                Event::Front(h) => {
                    self.modes.front(h);
                    if let Some(g) = &mut self.guard {
                        g.front(h, now);
                    }
                    self.typed = self.memory.as_ref().map(|_| now + FOCUS);
                }
                Event::Key((k, right, down), t) => {
                    if let Some(g) = &mut self.guard {
                        g.typing.key(k, right, down, t);
                    }
                }
                Event::Hotkey(SIGNAL) => {
                    if let Some(g) = &mut self.guard {
                        g.give_back();
                    }
                }
                Event::Hotkey(SHOT | PRINT | WIN_S) => shot::start(),
                Event::Hotkey(MODE) => self.modes.toggle(),
                Event::Mode(w, l) => self.modes.message(w, l),
                Event::Hotkey(MIC) => {
                    if let Some(s) = &self.sound {
                        let _ = s.send(sound::Cmd::ToggleMic);
                    }
                }
                _ => {}
            }
        }
        fn step(&mut self, now: Instant) {
            if cfg!(feature = "poll") {
                thread_local!(static LAST: std::cell::Cell<isize> = const { std::cell::Cell::new(0) });
                let h = unsafe { GetForegroundWindow() }.0 as isize;
                if LAST.replace(h) != h {
                    self.event(Event::Front(h));
                }
            }
            self.modes.poll(now);
            self.win_s.want(self.input, WIN_S, self.cfg.shot_win);
            if self.places.wait(now) == Some(Duration::ZERO) {
                self.places.step(now);
            }
            if self.typed.is_some_and(|t| now >= t) {
                self.typed = None;
                self.remember();
            }
            if now >= self.look {
                self.look = now + LOOK;
                if unsafe { GetTickCount() }.wrapping_sub(focus::last_input()) < IDLE {
                    if self.cfg.win_return {
                        self.places.note(now);
                    }
                    self.remember();
                    if let Some(c) = &mut self.cleaner {
                        c.look();
                    }
                }
            }
            if self.corners_on() {
                if let Some(a) = self.corners.poll(&self.cfg.corners, now) {
                    corners::act(a, self.input);
                }
            }
        }
        fn remember(&mut self) {
            if let Some(m) = &mut self.memory {
                m.look();
            }
        }
        fn corners_on(&self) -> bool {
            self.cfg.corners.iter().any(|c| *c != Act::None)
        }
        /// Until something has to be done, `None` when only an event can bring it.
        fn wait(&self, now: Instant) -> Option<Duration> {
            let looks = self.cfg.win_return || self.memory.is_some() || self.cleaner.is_some();
            [self.cfg.shot_win.then_some(shot::LOOK), self.places.wait(now), self.modes.wait(now), self.typed.map(|t| t.saturating_duration_since(now)), looks.then(|| self.look.saturating_duration_since(now)), (self.corners_on() || cfg!(feature = "poll")).then_some(corners::POLL)].into_iter().flatten().min()
        }
        /// Windows gets everything back as it was.
        fn stop(mut self) {
            self.unzip = None;
            self.modes.stop();
            self.memory.take().into_iter().for_each(Memory::stop);
            keyboards::free_shortcuts();
            shot::free_print();
            self.win_s.want(self.input, WIN_S, false);
            unsafe {
                for id in [SHOT, PRINT, MODE] {
                    let _ = UnregisterHotKey(Some(self.input), id);
                }
                let _ = UnregisterHotKey(Some(self.input), MIC);
                let _ = UnregisterHotKey(Some(self.input), SIGNAL);
            }
        }
    }

    fn read() -> Config {
        Config::parse(&std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default())
    }

    fn run() -> Result<()> {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            // To hear of the end before other programs close.
            let _ = SetProcessShutdownParameters(0x3ff, 0);
            // A newer copy takes over once the running one has put its changes back.
            for _ in 0..40 {
                let Ok(h) = FindWindowW(INPUT, None) else { break };
                let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                std::thread::sleep(Duration::from_millis(50));
            }
            let module: HINSTANCE = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: module, lpszClassName: INPUT, ..Default::default() });
            // Not a message-only window: these get no broadcasts.
            let input = CreateWindowExW(WS_EX_TOOLWINDOW, INPUT, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(module), None)?;
            let hooks = [EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MOVESIZEEND].map(hook);
            let mut a = App { input, cfg: read(), places: Places::default(), guard: None, memory: None, cleaner: None, corners: Corners::default(), sound: None, session: None, unzip: None, modes: Modes::start(input), win_s: Default::default(), look: Instant::now(), typed: None };
            a.apply(None);
            loop {
                let wait = a.wait(Instant::now()).map_or(u32::MAX, |d| d.as_millis() as u32 + 1);
                MsgWaitForMultipleObjectsEx(None, wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                for e in QUEUE.take() {
                    if let Event::Quit = e {
                        a.stop();
                        for h in hooks {
                            let _ = UnhookWinEvent(h);
                        }
                        let _ = DestroyWindow(input);
                        return Ok(());
                    }
                    a.event(e);
                }
                a.step(Instant::now());
            }
        }
    }

    /// `--restore` gives back by hand what a crash has left changed.
    pub fn main(args: &[String]) {
        if args.first().is_some_and(|a| a == "--restore") {
            keyboards::free_shortcuts();
            return shot::free_print();
        }
        let _ = std::fs::rename(data_dir().join("helpers.log"), data_dir().join("helpers.old.log"));
        std::panic::set_hook(Box::new(|p| log(&format!("crash: {p}"))));
        if let Err(e) = run() {
            log(&format!("stopped: {e}"));
        }
    }
}
