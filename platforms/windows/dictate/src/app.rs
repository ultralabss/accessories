//! The running dictation: the shortcut, the recording, the bubble and the text.
use crate::{
    accent, audio, capture,
    config::Config,
    cut::{self, Heard},
    data_dir,
    draw::{self, Spring},
    engine::Engine,
    fetch::{self, Fault},
    insert, log, note,
    surface::{height, width, Surface},
    view::{self, Stage, BARS, H, MARGIN, W},
    words,
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        mpsc::*,
        Arc,
    },
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Globalization::GetUserDefaultLocaleName,
        Graphics::Gdi::*,
        System::{Com::*, LibraryLoader::GetModuleHandleW},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

/// The bubble. `WM_CLOSE` to a window of this class quits the program.
pub const CLASS: PCWSTR = w!("UltraDictate");
const WM_BACKGROUND: u32 = WM_APP + 1;
/// Something came from the thread that recognises or downloads.
const WM_NEWS: u32 = WM_APP + 2;
const SPEAK: i32 = 1;
const CANCEL: i32 = 2;
/// Held at least this long, the shortcut records only while it is held.
const HOLD: Duration = Duration::from_millis(450);
/// One recording at most; whoever forgot about it does not fill the memory.
const LONGEST: usize = 10 * 60 * cut::RATE;
/// The model takes 1.3 GB of memory, so it stays only for a while after the last use.
const REST: Duration = Duration::from_secs(180);
const PATIENCE: Duration = Duration::from_millis(90);
/// Between two bars of the voice.
const BEAT: Duration = Duration::from_millis(55);

thread_local!(static EVENTS: RefCell<VecDeque<(u32, WPARAM)>> = const { RefCell::new(VecDeque::new()) });
fn changed() -> u32 {
    thread_local!(static ID: u32 = unsafe { RegisterWindowMessageW(w!("UltraAccessories.SettingsChanged")) });
    ID.with(|i| *i)
}
extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_HOTKEY | WM_CLOSE | WM_DISPLAYCHANGE | WM_BACKGROUND | WM_NEWS => {
            EVENTS.with_borrow_mut(|q| q.push_back((m, w)));
            LRESULT(0)
        }
        _ => {
            if m == changed() {
                EVENTS.with_borrow_mut(|q| q.push_back((m, w)));
            }
            unsafe { DefWindowProcW(h, m, w, l) }
        }
    }
}

enum Ask {
    /// The user began to speak: have the model ready.
    Wake,
    /// Which recording, and a piece of it.
    Piece(u64, Vec<f32>),
    /// Nothing more comes from this recording.
    End(u64),
}
enum News {
    Text(u64, String),
    End(u64),
    NoModel,
}

/// The thread that owns the model. `dropped` is the last recording that was cancelled.
fn brain(asks: Receiver<Ask>, news: Sender<News>, tell: impl Fn() + Send + 'static, dropped: Arc<AtomicU64>) {
    std::thread::spawn(move || {
        let mut engine: Option<Engine> = None;
        loop {
            let ask = match asks.recv_timeout(if engine.is_some() { REST } else { Duration::from_secs(86_400) }) {
                Ok(a) => a,
                Err(RecvTimeoutError::Timeout) => {
                    engine = None;
                    continue;
                }
                Err(_) => return,
            };
            if engine.is_none() {
                let t = Instant::now();
                match Engine::load(&fetch::dir()) {
                    Ok(e) => engine = Some(e),
                    Err(e) => {
                        log(&format!("model: {e}"));
                        let _ = news.send(News::NoModel);
                        tell();
                        continue;
                    }
                }
                log(&format!("model loaded in {:.1} s", t.elapsed().as_secs_f32()));
            }
            let e = engine.as_ref().unwrap();
            let _ = news.send(match ask {
                Ask::Wake => continue,
                Ask::Piece(n, _) if n <= dropped.load(Relaxed) => continue,
                Ask::Piece(n, x) => {
                    let t = Instant::now();
                    let s = e.text(&x);
                    log(&format!("{:.1} s of speech in {:.2} s", x.len() as f32 / cut::RATE as f32, t.elapsed().as_secs_f32()));
                    News::Text(n, s)
                }
                Ask::End(n) => News::End(n),
            });
            tell();
        }
    });
}

struct Recording {
    n: u64,
    tape: Arc<audio::Tape>,
    /// How much of it was already handed over.
    sent: usize,
    /// The window that gets the text.
    to: HWND,
    began: Instant,
    /// Still held since the beginning.
    held: bool,
    /// Nothing more is recorded, the text is awaited.
    over: bool,
    text: Vec<String>,
}

struct Download {
    end: Receiver<std::result::Result<bool, Fault>>,
    done: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    noted: Instant,
}

struct App {
    hwnd: HWND,
    cfg: Config,
    sk: bool,
    surf: Surface,
    stage: Stage,
    open: bool,
    waiting: Option<Instant>,
    until: Option<Instant>,
    show: Spring,
    wide: Spring,
    fresh: Spring,
    voice: [f32; BARS],
    beat: Instant,
    born: Instant,
    count: u64,
    rec: Option<Recording>,
    down: Option<Download>,
    asks: Sender<Ask>,
    news: Receiver<News>,
    dropped: Arc<AtomicU64>,
    quit: bool,
    /// The library was already downloaded again.
    repaired: bool,
}

impl App {
    fn t(&self, sk: &'static str, en: &'static str) -> &'static str {
        if self.sk { sk } else { en }
    }

    // --- settings and the download

    fn apply(&mut self, first: bool) {
        let c = read();
        if !c.on {
            self.quit = true;
            return;
        }
        if first || c.key != self.cfg.key {
            unsafe {
                let _ = UnregisterHotKey(Some(self.hwnd), SPEAK);
                if let Some((m, k)) = c.key {
                    if let Err(e) = RegisterHotKey(Some(self.hwnd), SPEAK, HOT_KEY_MODIFIERS(m) | MOD_NOREPEAT, k) {
                        log(&format!("shortcut: {e}"));
                    }
                }
            }
        }
        self.sk = slovak(&c.lang);
        self.cfg = c;
        if let Some(c) = accent_color() {
            draw::set_accent(c);
        }
        self.surf.dirty = true;
    }
    fn fetch(&mut self) {
        if fetch::ready(&fetch::dir()) || self.down.is_some() {
            return;
        }
        let (tx, end) = channel();
        let (done, stop) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicBool::new(false)));
        let (d, s, h) = (done.clone(), stop.clone(), self.hwnd.0 as isize);
        std::thread::spawn(move || {
            let mut r = Err(Fault::Net);
            // A short loss of the connection is nobody's concern.
            for pause in [2, 5, 15, 30, 0] {
                r = fetch::all(&fetch::dir(), fetch::get, |n| {
                    d.store(n, Relaxed);
                    !s.load(Relaxed)
                });
                if r != Err(Fault::Net) || s.load(Relaxed) {
                    break;
                }
                std::thread::sleep(Duration::from_secs(pause));
            }
            let _ = tx.send(r);
            let _ = unsafe { PostMessageW(Some(HWND(h as _)), WM_NEWS, WPARAM(0), LPARAM(0)) };
        });
        self.down = Some(Download { end, done, stop, noted: Instant::now() - Duration::from_secs(9) });
    }
    fn watch_download(&mut self) {
        let Some(d) = &mut self.down else { return };
        match d.end.try_recv() {
            Err(TryRecvError::Empty) => {
                if d.noted.elapsed() > Duration::from_millis(400) {
                    d.noted = Instant::now();
                    note(d.done.load(Relaxed), "");
                }
            }
            r => {
                let done = d.done.load(Relaxed);
                self.down = None;
                match r {
                    Ok(Ok(true)) => {
                        let s = self.cfg.key.map_or(self.t("Diktovanie je pripravené", "Dictation is ready").to_string(), |k| format!("{}: {}", self.t("Diktovanie je pripravené", "Dictation is ready"), name(k)));
                        self.say(s, false);
                    }
                    Ok(Ok(false)) => {}
                    Ok(Err(f)) => note(done, match f { Fault::Net => "net", Fault::Disk => "disk", Fault::Changed => "changed" }),
                    Err(_) => note(done, "net"),
                }
            }
        }
    }

    // --- the bubble

    fn turn(&mut self, s: Stage) -> Result<()> {
        if !self.open {
            self.appear()?;
        }
        if s != self.stage {
            self.fresh = Spring { x: 0.0, v: 0.0, to: 1.0 };
        }
        self.stage = s;
        self.until = None;
        if let Some(i) = &self.surf.ink {
            let w = view::width(i, &self.stage, self.sk);
            if self.show.x < 0.05 { self.wide = Spring::at(w) } else { self.wide.to = w }
        }
        self.surf.dirty = true;
        Ok(())
    }
    fn say(&mut self, s: String, bad: bool) {
        // A recording in progress matters more.
        if self.rec.is_some() {
            return;
        }
        let long = Duration::from_millis(1800 + 45 * s.chars().count() as u64);
        if let Err(e) = self.turn(Stage::Say(s, bad)) {
            log(&format!("bubble: {e}"));
        }
        self.until = Some(Instant::now() + long);
    }
    fn appear(&mut self) -> Result<()> {
        unsafe {
            let mon = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut m);
            let (mut dx, mut dy) = (96, 96);
            let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let s = dx as f32 / 96.0;
            let (w, h) = (((W + 2.0 * MARGIN) * s) as i32, ((H + 2.0 * MARGIN) * s) as i32);
            // Above the dock also at its largest, and at the same place without one.
            let y = m.rcMonitor.bottom - (124.0 * s) as i32 - h + (MARGIN * s) as i32;
            let x = m.rcMonitor.left + (width(m.rcMonitor) - w) / 2;
            self.surf.place(RECT { left: x, top: y.max(m.rcMonitor.top), right: x + w, bottom: y.max(m.rcMonitor.top) + h }, s)?;
            (self.open, self.waiting) = (true, Some(Instant::now()));
            self.show.to = 0.0;
            self.surf.plain();
            self.draw(false)?;
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        let seen = self.cfg.glass && (unsafe { SetWindowDisplayAffinity(self.hwnd, capture::affinity(true)) }.is_ok() || !capture::hides());
        if seen {
            capture::start(self.hwnd, WM_BACKGROUND, vec![(self.surf.area, self.surf.slot.clone())]);
            capture::set_active(1);
        } else {
            self.waiting = self.waiting.map(|t| t - PATIENCE);
        }
        debug_assert!(height(self.surf.area) > 0);
        Ok(())
    }
    fn vanish(&mut self) {
        (self.open, self.waiting, self.until) = (false, None, None);
        self.show.to = 0.0;
        capture::stop();
        capture::set_active(0);
    }

    // --- recording

    fn begin(&mut self) {
        let d = fetch::dir();
        if !fetch::ready(&d) {
            self.fetch();
            let done = self.down.as_ref().map_or(0, |d| d.done.load(Relaxed)) * 100 / fetch::total();
            let s = if self.sk { format!("Slovenčina sa ešte sťahuje, {done} %") } else { format!("Slovak is still downloading, {done}%") };
            return self.say(s, false);
        }
        self.count += 1;
        let _ = self.asks.send(Ask::Wake);
        self.voice = [0.0; BARS];
        self.rec = Some(Recording { n: self.count, tape: audio::record(), sent: 0, to: unsafe { GetForegroundWindow() }, began: Instant::now(), held: true, over: false, text: vec![] });
        // Only while it listens, elsewhere Esc belongs to the programs.
        let _ = unsafe { RegisterHotKey(Some(self.hwnd), CANCEL, MOD_NOREPEAT, VK_ESCAPE.0 as u32) };
        if let Err(e) = self.turn(Stage::Listen) {
            log(&format!("bubble: {e}"));
        }
        // Showing the bubble for the first time takes a while; a key let go meanwhile was only tapped.
        if let Some((_, k)) = self.cfg.key {
            if let Some(r) = self.rec.as_mut() {
                r.held = unsafe { GetAsyncKeyState(k as i32) } < 0;
            }
        }
    }
    fn finish(&mut self) {
        let Some(r) = self.rec.as_mut().filter(|r| !r.over) else { return };
        r.over = true;
        r.tape.stop.store(true, Relaxed);
        let _ = unsafe { UnregisterHotKey(Some(self.hwnd), CANCEL) };
        // The recorder needs a moment for the last word.
        std::thread::sleep(Duration::from_millis(60));
        let x = std::mem::take(&mut *r.tape.samples.lock().unwrap());
        let trouble = r.tape.error.lock().unwrap().take();
        let heard = cut::heard(&x);
        if let Some(e) = trouble.filter(|_| x.is_empty()) {
            log(&format!("microphone: {e}"));
            let s = if audio::refused(&e) { self.t("Windows nepustí appky k mikrofónu", "Windows keeps apps from the microphone") } else { self.t("Mikrofón sa nenašiel", "No microphone found") };
            return self.drop_with(s);
        }
        if heard != Heard::Speech {
            let s = if heard == Heard::Dead { self.t("Mikrofón je stlmený", "The microphone is muted") } else { self.t("Nič nebolo počuť", "Nothing was heard") };
            return self.drop_with(s);
        }
        // Pressed by mistake.
        if x.len() < cut::RATE / 4 {
            return self.drop_with("");
        }
        if x.len() > r.sent {
            let _ = self.asks.send(Ask::Piece(r.n, x[r.sent..].to_vec()));
        }
        let _ = self.asks.send(Ask::End(r.n));
        if let Err(e) = self.turn(Stage::Write) {
            log(&format!("bubble: {e}"));
        }
    }
    /// Forgets the recording and what comes of it.
    fn drop_with(&mut self, why: &str) {
        if let Some(r) = self.rec.take() {
            r.tape.stop.store(true, Relaxed);
            self.dropped.store(r.n, Relaxed);
        }
        let _ = unsafe { UnregisterHotKey(Some(self.hwnd), CANCEL) };
        if why.is_empty() { self.vanish() } else { self.say(why.into(), true) }
    }
    fn listen(&mut self, now: Instant) {
        let key = self.cfg.key.map_or(0, |k| k.1);
        let Some(r) = self.rec.as_mut().filter(|r| !r.over) else { return };
        if r.held && unsafe { GetAsyncKeyState(key as i32) } >= 0 {
            r.held = false;
            if r.began.elapsed() >= HOLD {
                return self.finish();
            }
        }
        if now - self.beat < BEAT {
            return;
        }
        self.beat = now;
        self.voice.rotate_left(1);
        self.voice[BARS - 1] = view::seen(r.tape.level());
        self.surf.dirty = true;
        let (len, piece) = {
            let x = r.tape.samples.lock().unwrap();
            (x.len(), cut::at(&x[r.sent..]).map(|c| x[r.sent..r.sent + c].to_vec()))
        };
        if let Some(p) = piece {
            r.sent += p.len();
            let _ = self.asks.send(Ask::Piece(r.n, p));
        }
        if len > LONGEST || r.tape.error.lock().unwrap().is_some() {
            self.finish();
        }
    }
    fn hear(&mut self) {
        while let Ok(n) = self.news.try_recv() {
            match (n, &mut self.rec) {
                (News::Text(n, s), Some(r)) if r.n == n => r.text.push(s),
                (News::End(n), Some(r)) if r.n == n => {
                    let (s, to) = (words::tidy(&r.text), r.to);
                    self.rec = None;
                    if s.is_empty() {
                        self.say(self.t("Nerozumel som", "Nothing was understood").into(), true);
                    } else if insert::insert(&format!("{s} "), to, self.hwnd) {
                        self.vanish();
                    } else {
                        self.say(self.t("Text je v schránke, vlož ho cez Ctrl + V", "The text is in the clipboard, paste it with Ctrl + V").into(), false);
                    }
                }
                (News::NoModel, Some(_)) => {
                    self.drop_with(self.t("Diktovanie sa nedá spustiť", "Dictation cannot start"));
                    // Most likely an antivirus took the library. Once is enough to try.
                    if !std::mem::replace(&mut self.repaired, true) {
                        fetch::doubt(&fetch::dir());
                        self.fetch();
                    }
                }
                _ => {}
            }
        }
    }

    fn event(&mut self, m: u32, w: WPARAM) -> Result<()> {
        match m {
            WM_HOTKEY if w.0 as i32 == CANCEL => self.drop_with(""),
            WM_HOTKEY => match &self.rec {
                None => self.begin(),
                Some(r) if !r.over => self.finish(),
                _ => {}
            },
            WM_BACKGROUND if self.open => {
                let w = self.wide.to;
                self.surf.take_background([MARGIN + (W - w) / 2.0, MARGIN, w, H]);
                if self.waiting.take().is_some() {
                    self.surf.light.x = self.surf.light.to;
                    self.show.aim(1.0, 0.0);
                }
            }
            WM_DISPLAYCHANGE if self.open => {
                capture::stop();
                self.appear()?;
            }
            WM_CLOSE => self.quit = true,
            _ if m == changed() => self.apply(false),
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
        busy |= self.wide.step(dt, 380.0, 31.0, 0.2);
        busy |= self.fresh.step(dt, 240.0, 31.0, 0.004);
        busy |= self.surf.light.step(dt, 120.0, 22.0, 0.01);
        busy || self.open && self.stage == Stage::Write
    }
    fn draw(&mut self, sync: bool) -> Result<()> {
        self.surf.dirty = false;
        let far = if self.open { 0.82 } else { 0.92 };
        let k = far + (1.0 - far) * self.show.x;
        let a = (self.show.x * if self.open { 1.6 } else { 1.0 }).clamp(0.0, 1.0);
        let w = self.wide.x;
        self.surf.frame(view::shape(k, w, a), self.cfg.glass as u8 as f32, sync, |i, light| {
            i.view(draw::View::around(k, (MARGIN + W / 2.0, MARGIN + H / 2.0)));
            view::draw(i, &self.stage, self.sk, light, w, &self.voice, self.born.elapsed().as_secs_f32(), a * self.fresh.x.clamp(0.0, 1.0));
        })
    }
    fn stop(mut self) {
        if let Some(d) = &self.down {
            d.stop.store(true, Relaxed);
        }
        self.drop_with("");
        unsafe {
            let _ = UnregisterHotKey(Some(self.hwnd), SPEAK);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// `Win + Shift + D`
fn name((m, k): (u32, u32)) -> String {
    let mut p: Vec<String> = [(8, "Win"), (2, "Ctrl"), (1, "Alt"), (4, "Shift")].iter().filter(|(b, _)| m & b != 0).map(|(_, n)| n.to_string()).collect();
    p.push(if k >= 0x70 { format!("F{}", k - 0x6f) } else { char::from(k as u8).to_string() });
    p.join(" + ")
}
fn read() -> Config {
    Config::parse(&std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default())
}
fn slovak(lang: &str) -> bool {
    let mut b = [0u16; 85];
    unsafe { GetUserDefaultLocaleName(&mut b) };
    lang == "sk" || lang != "en" && b[..2] == [b's' as u16, b'k' as u16]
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

fn run() -> Result<()> {
    let hwnd = unsafe {
        // A newer copy takes over from the running one.
        for _ in 0..40 {
            let Ok(h) = FindWindowW(CLASS, None) else { break };
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
            std::thread::sleep(Duration::from_millis(50));
        }
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hi, lpszClassName: CLASS, ..Default::default() });
        // Clicks go through it and it never takes the keyboard from the program that waits for the text.
        CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED, CLASS, w!("Ultra Dictation"), WS_POPUP, 0, 0, 10, 10, None, None, Some(hi), None)?
    };
    let _ = unsafe { SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA) };
    let ((asks, a), (n, news)) = (channel(), channel());
    let dropped = Arc::new(AtomicU64::new(0));
    let h = hwnd.0 as isize;
    brain(a, n, move || { let _ = unsafe { PostMessageW(Some(HWND(h as _)), WM_NEWS, WPARAM(0), LPARAM(0)) }; }, dropped.clone());
    let now = Instant::now();
    let mut a = App { hwnd, cfg: read(), sk: true, surf: Surface::new(hwnd), stage: Stage::Listen, open: false, waiting: None, until: None, show: Spring::at(0.0), wide: Spring::at(200.0), fresh: Spring::at(1.0), voice: [0.0; BARS], beat: now, born: now, count: 0, rec: None, down: None, asks, news, dropped, quit: false, repaired: false };
    a.apply(true);
    a.fetch();
    let (mut last, mut visible, mut lost) = (now, false, 0);
    loop {
        let mut m = MSG::default();
        unsafe {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
        while let Some((m, w)) = EVENTS.with_borrow_mut(|q| q.pop_front()) {
            a.event(m, w)?;
        }
        if a.quit {
            a.stop();
            return Ok(());
        }
        a.listen(Instant::now());
        a.hear();
        a.watch_download();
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
                }
            }
        }
        if visible && !now {
            let _ = unsafe { ShowWindow(a.hwnd, SW_HIDE) };
        }
        visible = now;
        if !(now && busy) && EVENTS.with_borrow(|q| q.is_empty()) {
            let listening = a.rec.as_ref().is_some_and(|r| !r.over);
            let rest = if listening || a.waiting.is_some() { 15 } else if a.down.is_some() { 400 } else { a.until.map_or(u32::MAX, |t| t.saturating_duration_since(Instant::now()).as_millis() as u32 + 1) };
            unsafe { MsgWaitForMultipleObjectsEx(None, rest, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
            last = Instant::now() - Duration::from_millis(8);
        }
    }
}

pub fn main(args: &[String]) {
    match args.iter().map(|a| a.as_str()).collect::<Vec<_>>()[..] {
        #[cfg(feature = "shots")]
        ["--shots", dir] => return crate::shots::run(dir).unwrap(),
        // How fast this computer is, without a microphone: `--measure speech.wav`, 16 kHz, 16 bits, one channel.
        ["--measure", file] => return measure(file),
        _ => {}
    }
    if !read().on {
        return;
    }
    std::panic::set_hook(Box::new(|p| log(&format!("crash: {p}"))));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    }
    if let Err(e) = run() {
        log(&format!("stopped: {e}"));
    }
    capture::stop();
}

/// Writes the text and the times beside the recording.
fn measure(file: &str) {
    let Ok(b) = std::fs::read(file) else { return };
    let x: Vec<f32> = b.get(44..).unwrap_or_default().chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0).collect();
    let t = Instant::now();
    let out = match Engine::load(&fetch::dir()) {
        Ok(e) => {
            let (load, t) = (t.elapsed().as_secs_f32(), Instant::now());
            let (mut parts, mut from) = (vec![], 0);
            while let Some(c) = cut::at(&x[from..]) {
                parts.push(e.text(&x[from..from + c]));
                from += c;
            }
            parts.push(e.text(&x[from..]));
            format!("{}\n\n{:.1} s of speech in {:.2} s, {} parts, model loaded in {load:.1} s\n", words::tidy(&parts), x.len() as f32 / cut::RATE as f32, t.elapsed().as_secs_f32(), parts.len())
        }
        Err(e) => format!("{e}\n"),
    };
    let _ = std::fs::write(format!("{file}.txt"), out);
}
