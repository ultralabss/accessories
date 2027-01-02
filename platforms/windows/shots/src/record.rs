//! Recording: a window that takes orders (`UltraRecord`), a thread that takes the pictures, and the
//! finished file. The island shows the state and its buttons; where there is none, `stand.rs` does.
use crate::{
    encode::{Shape, Turn, Writer},
    overlay::Sounds,
    output, peek,
    pick::Area,
    sound::{self, now},
    stand::{Hit, Stand},
    t,
    track::{self, Clock, Mixer},
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Foundation::TypedEventHandler,
    Graphics::{Capture::*, DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat}, SizeInt32},
    Security::Authorization::AppCapabilityAccess::AppCapabilityAccessStatus,
    Win32::{
        Foundation::*,
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            Dwm::DwmFlush,
            Dxgi::IDXGIDevice,
            Gdi::*,
        },
        System::{
            Com::*,
            LibraryLoader::GetModuleHandleW,
            Power::*,
            WinRT::{
                Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess},
                Graphics::Capture::IGraphicsCaptureItemInterop,
            },
        },
        UI::WindowsAndMessaging::*,
    },
};

/// Exists while something is recorded. Other parts send it `message()`: 0 asks for the state,
/// 1 pauses or goes on, 2 stops.
pub const CLASS: PCWSTR = w!("UltraRecord");
const EDGE: PCWSTR = w!("UltraRecordEdge");
pub fn message() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.Record")) })
}
/// The recording, if there is one.
pub fn window() -> Option<HWND> {
    unsafe { FindWindowW(CLASS, None).ok() }
}

#[derive(Clone, Copy, Debug)]
pub enum What {
    /// A part of the desktop; the monitor with most of it is recorded.
    Area(Area),
    Screen(Area),
    Window(isize),
}

/// Shared by the window and the thread.
struct Shared {
    clock: Arc<Mutex<Clock>>,
    /// Ends the pictures; the sound has its own, as it starts anew with each try.
    stop: AtomicBool,
    /// The file is closed, or there is none.
    done: AtomicBool,
}
static SHARED: OnceLock<Shared> = OnceLock::new();
fn shared() -> &'static Shared {
    SHARED.get_or_init(|| Shared { clock: Default::default(), stop: AtomicBool::new(false), done: AtomicBool::new(false) })
}

// ---- The pictures

/// The device the pictures come and are encoded with.
fn device() -> Result<ID3D11Device> {
    let mut last = Error::from(E_FAIL);
    for (kind, more) in [(D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_VIDEO_SUPPORT), (D3D_DRIVER_TYPE_HARDWARE, Default::default()), (D3D_DRIVER_TYPE_WARP, Default::default())] {
        let mut d = None;
        match unsafe { D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | more, Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut d), None, None) } {
            Ok(()) => {
                let d = d.unwrap();
                // The encoder uses it from threads of its own.
                let _ = unsafe { d.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true) };
                return Ok(d);
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Windows gives pictures of a monitor or a window, only when something in them changed.
struct Source {
    wrap: IDirect3DDevice,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    closed: Arc<AtomicBool>,
    size: SizeInt32,
    /// The part of it that is recorded; all of it for a window, whose size may change.
    part: Option<[i32; 4]>,
    window: Option<isize>,
    /// What is recorded at first, in pixels.
    first: (i32, i32),
}
const FORMAT: DirectXPixelFormat = DirectXPixelFormat::B8G8R8A8UIntNormalized;
impl Source {
    fn new(d: &ID3D11Device, what: What) -> Result<Source> {
        unsafe {
            let wrap: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&d.cast::<IDXGIDevice>()?)?.cast()?;
            let interop: IGraphicsCaptureItemInterop = windows_core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
            let (item, part, window): (GraphicsCaptureItem, _, _) = match what {
                What::Window(h) => (interop.CreateForWindow(HWND(h as _))?, None, Some(h)),
                What::Area(a) | What::Screen(a) => {
                    let r = crate::screen::rect(a);
                    let m = MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST);
                    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                    GetMonitorInfoW(m, &mut i).ok()?;
                    let o = i.rcMonitor;
                    let a = a.cut(crate::screen::area(o));
                    let part = [a.0[0] - o.left, a.0[1] - o.top, a.0[2] - o.left, a.0[3] - o.top];
                    (interop.CreateForMonitor(m)?, Some(part), None)
                }
            };
            let size = item.Size()?;
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&wrap, FORMAT, 2, size)?;
            let session = pool.CreateCaptureSession(&item)?;
            // The coloured line of Windows around what is captured; Windows 10 always shows it.
            let _ = GraphicsCaptureAccess::RequestAccessAsync(GraphicsCaptureAccessKind::Borderless).and_then(|r| r.join()).map(|s| s == AppCapabilityAccessStatus::Allowed);
            let _ = session.SetIsBorderRequired(false);
            let _ = session.SetIsCursorCaptureEnabled(true);
            let closed = Arc::new(AtomicBool::new(false));
            let c = closed.clone();
            item.Closed(&TypedEventHandler::new(move |_, _| {
                c.store(true, Relaxed);
                Ok(())
            }))?;
            session.StartCapture()?;
            let first = part.map_or((size.Width, size.Height), |p| (p[2] - p[0], p[3] - p[1]));
            Ok(Source { wrap, pool, session, closed, size, part, window, first })
        }
    }
    /// What it showed last, given to `f` with its whole size and the recorded part.
    fn newest(&mut self, f: impl FnOnce(&ID3D11Texture2D, (u32, u32), [i32; 4]) -> Result<()>) -> Result<bool> {
        unsafe {
            let mut last = None;
            while let Ok(x) = self.pool.TryGetNextFrame() {
                if let Some(old) = last.replace(x) {
                    let _ = old.Close();
                }
            }
            let Some(x) = last else { return Ok(false) };
            let t: ID3D11Texture2D = x.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
            let mut d = D3D11_TEXTURE2D_DESC::default();
            t.GetDesc(&mut d);
            let is = x.ContentSize()?;
            let (w, h) = (d.Width as i32, d.Height as i32);
            let all = Area([0, 0, is.Width.min(w), is.Height.min(h)]);
            let part = self.part.map_or(all, |p| Area(p).cut(all));
            // While the app lock holds the window, its contents stay out of the video.
            let hidden = self.window.is_some_and(peek::locked);
            let r = if hidden || part.w() < 2 || part.h() < 2 { Ok(false) } else { f(&t, (d.Width, d.Height), part.0).map(|_| true) };
            let _ = x.Close();
            if (is.Width, is.Height) != (self.size.Width, self.size.Height) && is.Width > 0 && is.Height > 0 {
                self.size = is;
                self.pool.Recreate(&self.wrap, FORMAT, 2, is)?;
            }
            r
        }
    }
    fn gone(&self) -> bool {
        self.closed.load(Relaxed) || self.window.is_some_and(|h| !unsafe { IsWindow(Some(HWND(h as _))) }.as_bool())
    }
}
impl Drop for Source {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

/// One way of making the video: by the graphics card or the processor.
#[derive(Clone, Copy, Debug)]
struct Way {
    card: bool,
    hard: bool,
}
const WAYS: [Way; 3] = [Way { card: true, hard: true }, Way { card: true, hard: false }, Way { card: false, hard: false }];
/// A way that fails this early is given up for the next one.
const EARLY: f64 = 1.5;
/// Sound needs a moment to arrive.
const LATE: f64 = 0.3;

/// Records until it is stopped; the length in seconds.
fn video(what: What, sounds: Sounds, fps: u32, way: Way, path: &Path) -> Result<f64> {
    let s = shared();
    let d = device()?;
    let mut src = Source::new(&d, what)?;
    let size = track::fit(src.first.0, src.first.1);
    let (mut turn, mut frame) = Turn::new(&d, size, way.card)?;
    let fps = if way.hard { fps } else { fps.min(30) };
    let sources: Vec<bool> = [sounds.system.then_some(false), sounds.mic.then_some(true)].into_iter().flatten().collect();
    let w = Writer::new(path, Shape { size, fps, sound: !sources.is_empty(), hard: way.hard }, way.card.then_some(&d))?;
    let began = Instant::now();
    while !src.newest(|t, whole, part| turn.draw(t, whole, part, &mut frame))? {
        if s.stop.load(Relaxed) {
            return Ok(0.0);
        }
        if src.gone() || began.elapsed() > Duration::from_secs(8) {
            return Err(Error::new(E_FAIL, "no picture came"));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let mixer = Arc::new(Mutex::new(Mixer::new(sources.len())));
    let quiet = Arc::new(AtomicBool::new(false));
    s.clock.lock().unwrap().go(now());
    let ears: Vec<_> = sources.iter().enumerate().map(|(n, mic)| sound::listen(*mic, n, mixer.clone(), s.clock.clone(), quiet.clone())).collect();
    crate::log(&format!("video {}x{}, {fps} in a second, {way:?}, {what:?}", size.0, size.1));

    let mut run = || -> Result<()> {
        let (mut next, mut heard) = (0i64, Instant::now());
        while !s.stop.load(Relaxed) && !src.gone() {
            let (running, total) = {
                let c = s.clock.lock().unwrap();
                (c.running(), c.total(now()))
            };
            if running {
                src.newest(|t, whole, part| turn.draw(t, whole, part, &mut frame))?;
                let n = (total * fps as f64) as i64;
                if n >= next {
                    w.picture(&frame, n)?;
                    next = n + 1;
                }
            } else {
                // What changes in a pause is not recorded, only the last of it is shown after.
                src.newest(|t, whole, part| turn.draw(t, whole, part, &mut frame))?;
            }
            if !sources.is_empty() && heard.elapsed() > Duration::from_millis(100) {
                heard = Instant::now();
                let (at, v) = mixer.lock().unwrap().take(total - LATE);
                w.sound(at, &v)?;
            }
            let wait = if running { (next as f64 / fps as f64 - s.clock.lock().unwrap().total(now())).clamp(0.001, 0.05) } else { 0.03 };
            std::thread::sleep(Duration::from_secs_f64(wait));
        }
        Ok(())
    };
    let r = run();
    let total = {
        let mut c = s.clock.lock().unwrap();
        c.pause(now());
        c.total(now())
    };
    // The last words are still on their way.
    if r.is_ok() && !ears.is_empty() {
        std::thread::sleep(Duration::from_millis(60));
    }
    quiet.store(true, Relaxed);
    ears.into_iter().for_each(|e| drop(e.join()));
    if let Err(e) = &r {
        crate::log(&format!("the video stopped after {total:.1} s: {e}"));
        if total < EARLY {
            return Err(e.clone());
        }
    }
    let (at, v) = mixer.lock().unwrap().take(total);
    let _ = w.sound(at, &v);
    drop(src);
    w.finish()?;
    Ok(total)
}

/// Tries the ways one after another.
fn work(what: What, sounds: Sounds, fps: u32, path: &Path) -> Result<f64> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        // The screen does not go dark meanwhile.
        SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED);
    }
    let mut last = Error::from(E_FAIL);
    for way in WAYS {
        match video(what, sounds, fps, way, path) {
            Ok(s) => return Ok(s),
            Err(e) => {
                crate::log(&format!("video, {way:?}: {e}"));
                let _ = std::fs::remove_file(path);
                let mut c = shared().clock.lock().unwrap();
                // Something went wrong at the end, and trying again would record something else.
                if c.total(now()) >= EARLY || shared().stop.load(Relaxed) {
                    return Err(e);
                }
                *c = Clock::default();
                last = e;
            }
        }
    }
    Err(last)
}

// ---- The window

thread_local! {
    static EVENTS: RefCell<VecDeque<(isize, u32, WPARAM, LPARAM)>> = const { RefCell::new(VecDeque::new()) };
}
extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        // Windows is ending; the file has to be closed before.
        WM_QUERYENDSESSION => {
            shared().stop.store(true, Relaxed);
            let t = Instant::now();
            while !shared().done.load(Relaxed) && t.elapsed() < Duration::from_secs(4) {
                std::thread::sleep(Duration::from_millis(20));
            }
            LRESULT(1)
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSELEAVE | WM_CLOSE | WM_DISPLAYCHANGE => {
            EVENTS.with_borrow_mut(|q| q.push_back((h.0 as isize, m, w, l)));
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as _),
        WM_SETCURSOR if l.0 as u16 as u32 == HTCLIENT => crate::pointer::answer(),
        _ if m == message() => {
            EVENTS.with_borrow_mut(|q| q.push_back((h.0 as isize, m, w, l)));
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}
pub const WM_MOUSELEAVE: u32 = 0x2a3;

/// A red line around a recorded area, just outside of it and so never in the video.
struct Edges {
    h: Vec<HWND>,
    shown: f32,
}
impl Edges {
    fn new(a: Area, s: f32) -> Result<Edges> {
        unsafe {
            let hi: HINSTANCE = GetModuleHandleW(None)?.into();
            let n = (2.0 * s).round().max(2.0) as i32;
            let [l, t, r, b] = a.0;
            let h = [[l - n, t - n, r + n, t], [l - n, b, r + n, b + n], [l - n, t, l, b], [r, t, r + n, b]]
                .into_iter()
                .map(|[x, y, r, b]| {
                    let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED, EDGE, w!(""), WS_POPUP, x, y, r - x, b - y, None, None, Some(hi), None)?;
                    SetLayeredWindowAttributes(h, COLORREF(0), 0, LWA_ALPHA)?;
                    let _ = ShowWindow(h, SW_SHOWNA);
                    Ok(h)
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(Edges { h, shown: 0.0 })
        }
    }
    /// True while it changes.
    fn step(&mut self, to: f32, dt: f32) -> bool {
        if self.shown == to {
            return false;
        }
        let d = to - self.shown;
        self.shown = if d.abs() < 0.01 { to } else { self.shown + d * (dt * 12.0).min(1.0) };
        for h in &self.h {
            let _ = unsafe { SetLayeredWindowAttributes(*h, COLORREF(0), (self.shown * 255.0) as u8, LWA_ALPHA) };
        }
        true
    }
}
impl Drop for Edges {
    fn drop(&mut self) {
        self.h.iter().for_each(|h| drop(unsafe { DestroyWindow(*h) }));
    }
}

/// What the island is told.
#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    None,
    Runs,
    Paused,
    Saving,
}
fn island() -> Option<HWND> {
    unsafe { FindWindowW(w!("UltraIslandInput"), None).ok() }
}
fn say(s: State, total: f64) {
    if let Some(h) = island() {
        let _ = unsafe { PostMessageW(Some(h), message(), WPARAM(s as usize), LPARAM((total * 1000.0) as isize)) };
    }
}

/// Records and gives the file away.
pub fn run(what: What, sounds: Sounds, fps: u32, near: (Area, f32), show: bool) -> Result<()> {
    let path = output::film()?;
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hi, lpszClassName: CLASS, ..Default::default() });
        // 0x3b45ff is the red of `tools::RED`, blue first.
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(edgeproc), hInstance: hi, hbrBackground: CreateSolidBrush(COLORREF(0x3b45ff)), lpszClassName: EDGE, ..Default::default() });
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP, CLASS, w!("Ultra Record"), WS_POPUP, 0, 0, 10, 10, None, None, Some(hi), None)?;
        // What was chosen over is really gone from the screen.
        for _ in 0..3 {
            let _ = DwmFlush();
        }
        let s = shared();
        let (tx, rx) = std::sync::mpsc::channel();
        let (file, me) = (path.clone(), h.0 as isize);
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(|| work(what, sounds, fps, &file)).unwrap_or_else(|_| Err(E_FAIL.into()));
            s.done.store(true, Relaxed);
            let _ = tx.send(r);
            let _ = PostMessageW(Some(HWND(me as _)), WM_NULL, WPARAM(0), LPARAM(0));
        });
        let mut edges = if let What::Area(a) = what { Edges::new(a, near.1).ok() } else { None };
        let mut stand: Option<Stand> = None;
        let mut state = State::None;
        let (mut last, mut looked) = (Instant::now(), None::<Instant>);
        let result = loop {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
            let mut orders = vec![];
            while let Some((_, m, w, l)) = EVENTS.with_borrow_mut(|q| q.pop_front()) {
                if m == message() {
                    orders.push(w.0);
                } else if m == WM_CLOSE {
                    orders.push(2);
                } else if let Some(x) = stand.as_mut().and_then(|b| b.event(m, l)) {
                    orders.push(if x == Hit::Stop { 2 } else { 1 });
                }
            }
            for o in orders {
                let mut c = s.clock.lock().unwrap();
                match o {
                    0 => say(state, c.total(now())),
                    1 if c.running() => c.pause(now()),
                    1 if c.started() && !s.stop.load(Relaxed) => c.go(now()),
                    2 => s.stop.store(true, Relaxed),
                    _ => {}
                }
            }
            if let Ok(r) = rx.try_recv() {
                break r;
            }
            let (total, new) = {
                let c = s.clock.lock().unwrap();
                let new = match (c.started(), c.running()) {
                    (false, _) => State::None,
                    _ if s.stop.load(Relaxed) => State::Saving,
                    (_, true) => State::Runs,
                    _ => State::Paused,
                };
                (c.total(now()), new)
            };
            if new != state {
                state = new;
                say(state, total);
            }
            // Only where no island shows it; it may also end or start meanwhile.
            if looked.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
                looked = Some(Instant::now());
                if island().is_some() {
                    if let Some(mut b) = stand.take() {
                        b.hide();
                    }
                } else if stand.is_none() && state != State::None {
                    stand = Stand::new(h, near).inspect_err(|e| crate::log(&format!("bar of the recording: {e}"))).ok();
                }
            }
            let dt = last.elapsed().as_secs_f32().min(0.033);
            last = Instant::now();
            let lit = match state {
                State::Runs => 1.0,
                State::Paused => 0.4,
                _ => 0.0,
            };
            let mut busy = edges.as_mut().is_some_and(|e| e.step(lit, dt));
            if let Some(b) = &mut stand {
                busy |= b.step(dt, state == State::Paused, state == State::Saving, total)?;
            }
            if busy {
                let _ = DwmFlush();
            } else {
                MsgWaitForMultipleObjectsEx(None, 100, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                last = Instant::now() - Duration::from_millis(8);
            }
        };
        if let Some(mut b) = stand.take() {
            b.hide();
        }
        drop(edges);
        let r = finish(result, &path, show);
        let _ = DestroyWindow(h);
        r
    }
}
extern "system" fn edgeproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

fn finish(r: Result<f64>, path: &PathBuf, show: bool) -> Result<()> {
    // Stopped before the first picture is a change of mind.
    let empty = matches!(r, Ok(s) if s <= 0.0);
    say(State::None, 0.0);
    match r {
        Ok(s) if !empty => {
            output::appeared(path);
            if let Err(e) = output::copy_file(path) {
                crate::log(&format!("clipboard: {e}"));
            }
            crate::log(&format!("video of {s:.1} s saved"));
            if show && !output::tell(output::News::Video, &format!("{}\n{}", path.to_string_lossy(), s.round() as u64)) {
                output::reveal(path);
            }
            Ok(())
        }
        r => {
            let _ = std::fs::remove_file(path);
            if empty {
                return Ok(());
            }
            let m = t("Video sa nepodarilo nahrať.", "The video could not be recorded.");
            unsafe { MessageBoxW(None, &HSTRING::from(m), w!("Ultra Accessories"), MB_ICONINFORMATION | MB_SETFOREGROUND) };
            r.map(drop)
        }
    }
}
