//! Windows leaving for the edges of the monitor when the desktop is shown, and coming back.
//!
//! The windows themselves are minimized and restored, without the movement of Windows. What flies
//! are live pictures of them (DWM thumbnails) on one clear window of ours, so a slow program
//! cannot make it stutter and a window can never get stuck outside. `away.rs` decides, this only
//! draws and does the minimizing at the right moment.
//!
//! Many programs throw their picture away while they are minimized, and are empty until they have
//! painted it again. So each window is photographed before it leaves, and comes back as that
//! picture (`Kept`), over the live one. Once they have landed, a still of the screen covers the
//! windows until they have something to show and stand where they belong, and then fades.
use crate::{
    apps,
    still::{self, Still},
};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
        mpsc, Arc, Mutex,
    },
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{Foundation::*, Graphics::Dwm::*, Graphics::Gdi::*, System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId}, UI::Controls::MARGINS, UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON}, UI::WindowsAndMessaging::*},
};

/// How long one window is on its way out and in.
const OUT: f32 = 0.42;
const BACK: f32 = 0.50;
/// The last one starts this much later than the first.
const SPREAD: f32 = 0.09;
/// Longest time until the windows are back in their places after a flight.
pub const HOME: Duration = Duration::from_millis(((BACK + SPREAD) * 1000.0) as u64 + 260);
/// From the windows being in their order until the still over them is gone, with some to spare.
pub const CLEAR: Duration = Duration::from_millis(1800);
/// The still comes over what looks the same, then waits for the programs and goes.
const COVER: f32 = 0.06;
const SETTLE: Duration = Duration::from_millis(180);
const FADE: f32 = 0.22;
/// The longest wait for programs that do not paint or do not hold still.
const PAINT: Duration = Duration::from_millis(1200);
/// A window has its place once it has not moved for this long.
const CALM: Duration = Duration::from_millis(130);
/// The windows wait this long at most for being photographed before they leave.
const PHOTO: Duration = Duration::from_millis(110);
/// Pictures are kept in full size up to this many bytes, the further ones back in half.
const ROOM: usize = 170 << 20;

/// One window: where it is in the host, how far it has to go and when it starts (0 to 1).
#[derive(Clone, Copy)]
struct Bird {
    h: isize,
    rect: RECT,
    way: (f32, f32),
    late: f32,
}
struct Flight {
    birds: Vec<Bird>,
    /// 0 in its place, 1 outside; also what a new flight starts from if this one is cut short.
    at: Mutex<Vec<f32>>,
    /// The live picture of each on the host, and the kept one over it or 0.
    ids: Mutex<Vec<[isize; 2]>>,
    /// How much there was to see in each before it left; none without a kept picture.
    detail: Mutex<Vec<Option<f32>>>,
    /// The thread that owns the windows with the kept pictures, and whether they are to go.
    keeper: AtomicU32,
    over: AtomicBool,
}
pub struct Fly {
    host: HWND,
    flight: Arc<Flight>,
    /// Ends the thread under way.
    stop: Arc<AtomicBool>,
    /// The windows are back in their order.
    placed: Arc<AtomicBool>,
    monitor: RECT,
}
impl Drop for Fly {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // All at once, not one after the other.
        let _ = unsafe { ShowWindow(self.host, SW_HIDE) };
        {
            // Under the lock, so the keeper either has not begun to add its own or is done.
            let mut ids = self.flight.ids.lock().unwrap();
            self.flight.over.store(true, Ordering::SeqCst);
            ids.drain(..).for_each(forget);
        }
        unsafe {
            let _ = DestroyWindow(self.host);
            match self.flight.keeper.load(Ordering::SeqCst) {
                0 => {}
                t => drop(PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0))),
            }
        }
    }
}

/// The curve of CSS: slow at first, then faster, and gently to its end.
fn bezier(t: f32, [x1, y1, x2, y2]: [f32; 4]) -> f32 {
    if t <= 0.0 || t >= 1.0 {
        return t.clamp(0.0, 1.0);
    }
    let on = |a: f32, b: f32, u: f32| 3.0 * a * u * (1.0 - u) * (1.0 - u) + 3.0 * b * u * u * (1.0 - u) + u * u * u;
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..18 {
        let u = (lo + hi) / 2.0;
        if on(x1, x2, u) < t { lo = u } else { hi = u }
    }
    on(y1, y2, (lo + hi) / 2.0)
}

/// How far `r` has to go until nothing of it is on the monitor: away from the middle, by chance if
/// it lies there, more to the sides than up or down. `by` is chance, twice 0 to 1.
fn way(r: RECT, m: RECT, by: (f32, f32)) -> (f32, f32) {
    let mid = |r: RECT| ((r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0);
    let (w, h) = ((m.right - m.left) as f32, (m.bottom - m.top) as f32);
    let (a, b) = (mid(r), mid(m));
    let (x, y) = ((a.0 - b.0) / w, (a.1 - b.1) / h);
    let turn = if x.hypot(y) < 0.06 { by.0 * std::f32::consts::TAU } else { y.atan2(x) + (by.0 - 0.5) * 1.3 };
    let (mut dx, dy) = (turn.cos(), turn.sin() * 0.7);
    if dx.abs() < 0.25 {
        dx = if by.1 < 0.5 { -0.25 } else { 0.25 };
    }
    // The first edge it has passed as a whole is enough.
    let tx = if dx > 0.0 { m.right - r.left } else { r.right - m.left } as f32 / dx.abs();
    let ty = if dy > 0.0 { m.bottom - r.top } else { r.bottom - m.top } as f32 / dy.abs().max(1e-3);
    let far = tx.min(ty) + 24.0;
    (dx * far, dy * far)
}

/// Chance that needs no library.
fn dice(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed % 1000) as f32 / 1000.0
}

fn quiet(h: isize, on: bool) {
    let on = BOOL::from(on);
    let _ = unsafe { DwmSetWindowAttribute(HWND(h as _), DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as _, 4) };
}
fn iconic(h: isize) -> bool {
    unsafe { IsIconic(HWND(h as _)).as_bool() }
}
fn forget(ids: [isize; 2]) {
    for id in ids.into_iter().filter(|i| *i != 0) {
        let _ = unsafe { DwmUnregisterThumbnail(id) };
    }
}
fn put(b: &Bird, ids: [isize; 2], k: f32, strength: f32) {
    // A little smaller on the way, as if it went off into the distance.
    let s = 1.0 - 0.10 * k;
    let (w, h) = ((b.rect.right - b.rect.left) as f32, (b.rect.bottom - b.rect.top) as f32);
    let (x, y) = (b.rect.left as f32 + b.way.0 * k + w * (1.0 - s) / 2.0, b.rect.top as f32 + b.way.1 * k + h * (1.0 - s) / 2.0);
    let r = RECT { left: x.round() as i32, top: y.round() as i32, right: (x + w * s).round() as i32, bottom: (y + h * s).round() as i32 };
    let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY, rcDestination: r, fVisible: true.into(), opacity: (strength * 255.0) as u8, ..Default::default() };
    for id in ids.into_iter().filter(|i| *i != 0) {
        let _ = unsafe { DwmUpdateThumbnailProperties(id, &p) };
    }
}
fn pid_of(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p
}
/// The lowest of our own windows that lie above all others: dock, bar and island stay in front.
pub fn lowest() -> HWND {
    let mut found = HWND_TOPMOST;
    unsafe {
        let mut h = GetTopWindow(None).unwrap_or_default();
        while !h.is_invalid() && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 {
            if IsWindowVisible(h).as_bool() && crate::class(h).starts_with("Ultra") {
                // What `reveal.rs` shows is meant to lie below.
                if crate::class(h) != "UltraReveal" {
                    found = h;
                }
            }
            h = GetWindow(h, GW_HWNDNEXT).unwrap_or_default();
        }
    }
    found
}
/// Waits for the next picture of the screen.
pub fn frame() {
    let t = Instant::now();
    if unsafe { DwmFlush() }.is_err() || t.elapsed() < Duration::from_millis(1) {
        std::thread::sleep(Duration::from_millis(6));
    }
}

/// A clear window over the monitor for pictures of others, still hidden.
fn stage(m: RECT, class: PCWSTR) -> Result<HWND> {
    unsafe {
        let inst = GetModuleHandleW(None)?;
        // One line short of the monitor, or Windows may take it for a program in full screen.
        let host = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, None, WS_POPUP, m.left, m.top, m.right - m.left, m.bottom - m.top - 1, None, None, Some(inst.into()), None)?;
        // Black counts as transparent once the frame covers the whole window.
        let _ = DwmExtendFrameIntoClientArea(host, &MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 });
        for (what, v) in [(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND.0 as u32), (DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE), (DWMWA_TRANSITIONS_FORCEDISABLED, 1)] {
            let _ = DwmSetWindowAttribute(host, what, &v as *const _ as _, 4);
        }
        Ok(host)
    }
}
/// Where a minimized window comes back to.
fn home(h: HWND, m: RECT) -> RECT {
    let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        let _ = GetWindowPlacement(h, &mut p);
        let work = if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() { mi.rcWork } else { m };
        if p.flags.0 & WPF_RESTORETOMAXIMIZED.0 != 0 {
            return work;
        }
        // These count from the free part of the monitor.
        let (x, y, r) = (work.left - m.left, work.top - m.top, p.rcNormalPosition);
        RECT { left: r.left + x, top: r.top + y, right: r.right + x, bottom: r.bottom + y }
    }
}
/// A live picture of the window on `host`, not visible yet, and its place there. Not of those
/// that are to be left alone.
fn picture(host: HWND, h: HWND, m: RECT) -> Option<(isize, RECT)> {
    if crate::peek::locked(h.0 as isize) || crate::peek::hands_off(&crate::traymenu::file_of(pid_of(h))) {
        return None;
    }
    unsafe {
        let id = DwmRegisterThumbnail(host, h).ok()?;
        let (mut whole, mut seen) = (RECT::default(), RECT::default());
        if iconic(h.0 as isize) {
            whole = home(h, m);
            seen = whole;
        } else {
            let _ = GetWindowRect(h, &mut whole);
            if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut seen as *mut _ as _, size_of::<RECT>() as u32).is_err() {
                seen = whole;
            }
        }
        // With or without the unseen border for the pointer, whichever Windows gives us.
        let off = |r: &RECT, s: SIZE| (r.right - r.left - s.cx).abs() + (r.bottom - r.top - s.cy).abs();
        let r = match DwmQueryThumbnailSourceSize(id) {
            Ok(s) if off(&whole, s) < off(&seen, s) => whole,
            _ => seen,
        };
        Some((id, RECT { left: r.left - m.left, top: r.top - m.top, right: r.right - m.left, bottom: r.bottom - m.top }))
    }
}
/// One window by itself, where it belongs, on a stage of its own.
pub struct Picture {
    host: HWND,
    id: isize,
    bird: Bird,
}
impl Picture {
    pub fn new(h: isize, m: RECT) -> Result<Picture> {
        let host = stage(m, still::SEEN)?;
        match picture(host, HWND(h as _), m) {
            Some((id, rect)) => Ok(Picture { host, id, bird: Bird { h, rect, way: (0.0, 0.0), late: 0.0 } }),
            None => {
                let _ = unsafe { DestroyWindow(host) };
                Err(Error::new(E_ACCESSDENIED, "no picture"))
            }
        }
    }
    /// `k` 0 in its size, 1 a little smaller.
    pub fn put(&self, k: f32, strength: f32) {
        put(&self.bird, [self.id, 0], k, strength);
    }
    pub fn show(&self, under: HWND) {
        let _ = unsafe { SetWindowPos(self.host, Some(under), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
    }
}
impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            let _ = ShowWindow(self.host, SW_HIDE);
            let _ = DwmUnregisterThumbnail(self.id);
            let _ = DestroyWindow(self.host);
        }
    }
}

/// A still of what the pictures show now, above them and visible.
fn cover(m: RECT, birds: Vec<RECT>, stop: &AtomicBool) -> Result<Still> {
    let m = RECT { bottom: m.bottom - 1, ..m };
    let mut px = still::grab(m)?;
    still::cut(&mut px, (m.right - m.left) as usize, &birds);
    let mut s = Still::new(m, &px, still::UNSEEN)?;
    s.show(lowest());
    fade(&mut s, true, COVER, stop);
    Ok(s)
}
fn fade(s: &mut Still, on: bool, time: f32, stop: &AtomicBool) {
    let start = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        let t = (start.elapsed().as_secs_f32() / time).min(1.0);
        s.strength(if on { t } else { 1.0 - t * t * (3.0 - 2.0 * t) });
        still::pump();
        frame();
        if t >= 1.0 {
            return;
        }
    }
}

fn hits(a: &RECT, b: &RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}
fn holds(a: &RECT, b: &RECT) -> bool {
    a.left <= b.left && a.top <= b.top && a.right >= b.right && a.bottom >= b.bottom
}
/// Those that nothing lies over can be copied from the screen; for the others each program is
/// asked. `birds` has the front one last, `over` is what of ours lies above them all.
fn in_sight(birds: &[RECT], over: &[RECT], m: RECT) -> Vec<bool> {
    let screen = RECT { left: 0, top: 0, right: m.right - m.left, bottom: m.bottom - m.top - 1 };
    (0..birds.len()).map(|i| holds(&screen, &birds[i]) && !birds[i + 1..].iter().chain(over).any(|o| hits(o, &birds[i]))).collect()
}
/// Places of all visible windows above the ordinary ones, on the host.
fn above(m: RECT, host: isize) -> Vec<RECT> {
    let mut out = vec![];
    unsafe {
        let mut h = GetTopWindow(None).unwrap_or_default();
        while !h.is_invalid() && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 {
            let mut r = RECT::default();
            if h.0 as isize != host && IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() {
                out.push(RECT { left: r.left - m.left, top: r.top - m.top, right: r.right - m.left, bottom: r.bottom - m.top });
            }
            h = GetWindow(h, GW_HWNDNEXT).unwrap_or_default();
        }
    }
    out
}
fn moved(r: RECT, m: RECT) -> RECT {
    RECT { left: r.left + m.left, top: r.top + m.top, right: r.right + m.left, bottom: r.bottom + m.top }
}
/// A picture of each window as it is now, as far as there is one within `PHOTO`.
fn photos(birds: &[Bird], m: RECT, host: isize) -> Vec<Option<Vec<u8>>> {
    let start = Instant::now();
    let rects: Vec<RECT> = birds.iter().map(|b| b.rect).collect();
    let sight = in_sight(&rects, &above(m, host), m);
    let mut out: Vec<Option<Vec<u8>>> = vec![None; birds.len()];
    let (tx, rx) = mpsc::channel();
    let mut asked = 0;
    // The front ones first; more than these nobody tells apart.
    for (i, b) in birds.iter().enumerate().rev().filter(|b| !sight[b.0]).take(14) {
        let (tx, h, r) = (tx.clone(), b.h, moved(b.rect, m));
        std::thread::spawn(move || drop(tx.send((i, still::window(HWND(h as _), r)))));
        asked += 1;
    }
    if sight.contains(&true) {
        let all = RECT { bottom: m.bottom - 1, ..m };
        if let Ok(px) = still::grab(all) {
            for (i, b) in birds.iter().enumerate().filter(|b| sight[b.0]) {
                let mut shut = 0;
                // Hidden from pictures of the screen: what is copied would be the one behind.
                if unsafe { GetWindowDisplayAffinity(HWND(b.h as _), &mut shut) }.is_err() || shut == 0 {
                    out[i] = Some(still::part(&px, (m.right - m.left) as usize, b.rect));
                }
            }
        }
    }
    while asked > 0 {
        let Ok((i, px)) = rx.recv_timeout(PHOTO.saturating_sub(start.elapsed())) else { break };
        out[i] = px;
        asked -= 1;
    }
    out
}

/// Counts down for each window that has something to show and has stopped moving.
fn watch(h: isize, rect: RECT, before: f32, left: Arc<AtomicUsize>, stop: Arc<AtomicBool>) {
    let place = || {
        let mut r = RECT::default();
        let _ = unsafe { GetWindowRect(HWND(h as _), &mut r) };
        r
    };
    let start = Instant::now();
    let (mut last, mut since, mut painted) = (place(), Instant::now(), false);
    while !stop.load(Ordering::Relaxed) && start.elapsed() < PAINT {
        let now = place();
        if now != last {
            (last, since) = (now, Instant::now());
        }
        if !painted {
            // Its own size if it has another place meanwhile.
            let seen = if holds(&now, &rect) { rect } else { now };
            painted = still::window(HWND(h as _), seen).is_some_and(|px| still::detail(&px, (seen.right - seen.left) as usize) >= before * 0.4);
        }
        if painted && since.elapsed() >= CALM {
            break;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    left.fetch_sub(1, Ordering::Relaxed);
}

impl Flight {
    /// Holds the pictures as windows beside all monitors, as only windows can be shown on the host,
    /// until the flight is over. They belong to this thread.
    fn keep(&self, host: isize, mut photos: Vec<Option<Vec<u8>>>, stop: &AtomicBool) {
        let mut m = MSG::default();
        // Makes the queue, so that the end of it cannot be missed.
        let _ = unsafe { PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE) };
        self.keeper.store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
        let edge = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
        let mut stills: Vec<Option<Still>> = (0..photos.len()).map(|_| None).collect();
        let mut room = ROOM;
        for i in (0..photos.len()).rev() {
            if self.over.load(Ordering::SeqCst) || stop.load(Ordering::Relaxed) {
                return;
            }
            let Some(mut px) = photos[i].take() else { continue };
            let r = self.birds[i].rect;
            let mut w = (r.right - r.left) as usize;
            if px.len() > room && w > 1 {
                (px, w) = still::half(&px, w);
            }
            room = room.saturating_sub(px.len());
            let h = (px.len() / 4 / w) as i32;
            match Still::new(RECT { left: edge - w as i32 - 64, top: 0, right: edge - 64, bottom: h }, &px, still::KEPT) {
                Ok(mut s) => {
                    s.strength(1.0);
                    s.show(HWND_BOTTOM);
                    stills[i] = Some(s);
                }
                Err(e) => crate::log(&format!("no kept picture of a window: {e}")),
            }
        }
        {
            let mut ids = self.ids.lock().unwrap();
            // Called back meanwhile: the live ones are on their way already.
            if self.over.load(Ordering::SeqCst) || stop.load(Ordering::Relaxed) {
                return;
            }
            let at = self.at.lock().unwrap().clone();
            // All anew, as the later one lies higher.
            let host = HWND(host as _);
            let live = |h: HWND| if h.is_invalid() { 0 } else { unsafe { DwmRegisterThumbnail(host, h) }.unwrap_or(0) };
            let new: Vec<[isize; 2]> = self.birds.iter().zip(&stills).map(|(b, s)| [HWND(b.h as _), s.as_ref().map_or(HWND::default(), |s| s.h)].map(live)).collect();
            for (i, n) in new.into_iter().enumerate() {
                put(&self.birds[i], n, at[i], 1.0);
                forget(std::mem::replace(&mut ids[i], n));
            }
        }
        while unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {
            unsafe { DispatchMessageW(&m) };
        }
    }
    /// False if it was cut short.
    fn go(&self, out: bool, there: &[bool], stop: &AtomicBool) -> bool {
        let from = self.at.lock().unwrap().clone();
        let (goal, time) = if out { (1.0, OUT) } else { (0.0, BACK) };
        let curve = if out { [0.5, 0.0, 0.55, 1.0] } else { [0.16, 0.9, 0.24, 1.0] };
        let start = Instant::now();
        loop {
            if stop.load(Ordering::Relaxed) {
                return false;
            }
            let t = start.elapsed().as_secs_f32();
            {
                let ids = self.ids.lock().unwrap();
                if ids.is_empty() {
                    return false;
                }
                let mut at = self.at.lock().unwrap();
                for (i, b) in self.birds.iter().enumerate() {
                    at[i] = from[i] + (goal - from[i]) * bezier((t - b.late * SPREAD) / time, curve);
                    if there[i] {
                        put(b, ids[i], at[i], 1.0);
                    }
                }
            }
            if t >= time + SPREAD {
                return true;
            }
            frame();
        }
    }
}

impl Fly {
    /// Pictures of the windows, the front one first, where they are now.
    pub fn new(all: &[isize], m: RECT) -> Result<Fly> {
        unsafe {
            let host = stage(m, crate::pop::THUMB_CLASS)?;
            let mut seed = windows::Win32::System::SystemInformation::GetTickCount() | 1;
            let (mut birds, mut ids) = (vec![], vec![]);
            // The later a picture is made, the higher it lies.
            for h in all.iter().rev().map(|h| HWND(*h as _)) {
                let Some((id, rect)) = picture(host, h, m) else { continue };
                let by = (dice(&mut seed), dice(&mut seed));
                ids.push([id, 0]);
                birds.push(Bird { h: h.0 as isize, rect, way: way(rect, RECT { left: 0, top: 0, right: m.right - m.left, bottom: m.bottom - m.top }, by), late: dice(&mut seed) });
            }
            if birds.is_empty() {
                let _ = DestroyWindow(host);
                return Err(E_NOTIMPL.into());
            }
            let at = Mutex::new(vec![0.0; birds.len()]);
            birds.iter().zip(&ids).for_each(|(b, i)| put(b, *i, 0.0, 1.0));
            let detail = Mutex::new(vec![None; birds.len()]);
            Ok(Fly { host, flight: Arc::new(Flight { birds, at, ids: Mutex::new(ids), detail, keeper: Default::default(), over: Default::default() }), stop: Default::default(), placed: Default::default(), monitor: m })
        }
    }
    /// Shows the pictures right below that window.
    fn show(&self, under: HWND) {
        let _ = unsafe { SetWindowPos(self.host, Some(under), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
    }
    fn run(&mut self, job: impl FnOnce(&Flight, &Arc<AtomicBool>) + Send + 'static) {
        self.stop.store(true, Ordering::Relaxed);
        self.stop = Default::default();
        let (f, stop) = (self.flight.clone(), self.stop.clone());
        std::thread::spawn(move || job(&f, &stop));
    }
    /// Minimizes the windows behind their pictures and sends those off.
    pub fn out(&mut self, all: Vec<isize>) {
        let (host, m) = (self.host.0 as isize, self.monitor);
        self.show(lowest());
        self.run(move |f, stop| {
            // The pictures have to be on the screen first.
            frame();
            frame();
            let mut photos = photos(&f.birds, m, host);
            for h in all.iter().rev() {
                quiet(*h, true);
                apps::show(HWND(*h as _), SW_SHOWMINNOACTIVE);
            }
            let start = Instant::now();
            while !all.iter().all(|h| iconic(*h)) && start.elapsed() < Duration::from_millis(160) {
                frame();
            }
            let done = f.go(true, &vec![true; f.birds.len()], stop);
            all.iter().for_each(|h| quiet(*h, false));
            if done {
                let _ = unsafe { ShowWindowAsync(HWND(host as _), SW_HIDE) };
                for ((p, b), d) in photos.iter_mut().zip(&f.birds).zip(f.detail.lock().unwrap().iter_mut()) {
                    *d = p.as_ref().map(|p| still::detail(p, (b.rect.right - b.rect.left) as usize));
                    // Programs that cannot paint themselves leave it empty; the live one is no worse.
                    if d.is_some_and(|d| d < 0.5) {
                        (*p, *d) = (None, None);
                    }
                }
                f.keep(host, photos, stop);
                // Its number may soon be that of another thread.
                f.keeper.store(0, Ordering::SeqCst);
            }
        });
    }
    /// Lets the pictures come back, then the windows behind them. They stay until this is dropped.
    /// `under`: the window that is in front already.
    pub fn back(&mut self, all: Vec<(isize, SHOW_WINDOW_CMD)>, under: Option<isize>) {
        // A window somebody has opened again meanwhile is there itself.
        self.stop.store(true, Ordering::Relaxed);
        let ids = self.flight.ids.lock().unwrap().clone();
        for id in self.flight.birds.iter().zip(ids).filter(|b| !all.iter().any(|a| a.0 == b.0.h)).flat_map(|b| b.1).filter(|i| *i != 0) {
            let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE, fVisible: false.into(), ..Default::default() };
            let _ = unsafe { DwmUpdateThumbnailProperties(id, &p) };
        }
        let there: Vec<bool> = self.flight.birds.iter().map(|b| all.iter().any(|a| a.0 == b.h)).collect();
        self.show(under.map_or_else(lowest, |u| HWND(u as _)));
        self.placed = Default::default();
        let (placed, m, host) = (self.placed.clone(), self.monitor, self.host.0 as isize);
        self.run(move |f, stop| {
            let mut still = None;
            if f.go(false, &there, stop) {
                // Their last places have to be on the screen before it is copied.
                frame();
                frame();
                match cover(m, f.birds.iter().zip(&there).filter(|b| *b.1).map(|b| b.0.rect).collect(), stop) {
                    Ok(s) => still = Some(s),
                    Err(e) => crate::log(&format!("no still over the windows that come back: {e}")),
                }
                if still.is_some() && !stop.load(Ordering::Relaxed) {
                    let _ = unsafe { ShowWindowAsync(HWND(host as _), SW_HIDE) };
                }
            }
            // Also when it was cut short: no window may stay behind.
            for (h, how) in all.iter().rev() {
                quiet(*h, true);
                apps::show(HWND(*h as _), *how);
            }
            let start = Instant::now();
            while all.iter().any(|a| iconic(a.0)) && start.elapsed() < Duration::from_millis(400) {
                still::pump();
                std::thread::sleep(Duration::from_millis(10));
            }
            all.iter().for_each(|a| quiet(a.0, false));
            let Some(mut s) = still else { return };
            // Until they are in their order, but not forever, then until they are painted. A click
            // means that somebody is at work already.
            let start = Instant::now();
            let click = || unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0;
            while !stop.load(Ordering::Relaxed) && !placed.load(Ordering::Relaxed) && start.elapsed() < Duration::from_millis(1500) {
                still::pump();
                std::thread::sleep(Duration::from_millis(10));
            }
            let left = Arc::new(AtomicUsize::new(0));
            let detail = f.detail.lock().unwrap().clone();
            for (i, b) in f.birds.iter().enumerate().filter(|b| there[b.0]) {
                // Nobody sees those behind another one.
                if f.birds[i + 1..].iter().zip(&there[i + 1..]).any(|o| *o.1 && holds(&o.0.rect, &b.rect)) {
                    continue;
                }
                left.fetch_add(1, Ordering::Relaxed);
                let (h, r, d, left, stop) = (b.h, moved(b.rect, m), detail[i].unwrap_or(0.0), left.clone(), stop.clone());
                std::thread::spawn(move || watch(h, r, d, left, stop));
            }
            let since = Instant::now();
            while !stop.load(Ordering::Relaxed) && !click() && since.elapsed() < PAINT && (since.elapsed() < SETTLE || left.load(Ordering::Relaxed) > 0) {
                still::pump();
                std::thread::sleep(Duration::from_millis(10));
            }
            if since.elapsed() >= PAINT {
                crate::log(&format!("{} windows were not ready in time after flying back", left.load(Ordering::Relaxed)));
            }
            fade(&mut s, false, FADE, stop);
        });
    }
    /// The windows are where they belong, so what covers them may go.
    pub fn placed(&self) {
        self.placed.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
impl Fly {
    /// How far out the pictures are together.
    pub fn far(&self) -> f32 {
        self.flight.at.lock().unwrap().iter().sum()
    }
}
#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn classes() {
        let _ = still::register_classes();
        unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(crate::plainproc), hInstance: GetModuleHandleW(None).unwrap().into(), lpszClassName: crate::pop::THUMB_CLASS, hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() });
        }
    }

    #[test]
    fn the_curve_starts_and_ends_gently() {
        let c = [0.5, 0.0, 0.55, 1.0];
        assert_eq!((bezier(-1.0, c), bezier(0.0, c), bezier(1.0, c), bezier(3.0, c)), (0.0, 0.0, 1.0, 1.0));
        assert!(bezier(0.1, c) < 0.05 && bezier(0.9, c) > 0.95);
        assert!((1..100).all(|i| bezier(i as f32 / 100.0, c) >= bezier((i - 1) as f32 / 100.0, c)));
    }

    #[test]
    fn only_windows_with_nothing_over_them_are_copied() {
        let r = |a, b, c, d| RECT { left: a, top: b, right: c, bottom: d };
        let m = r(100, 0, 1100, 801);
        let birds = [r(0, 0, 400, 400), r(300, 300, 600, 600), r(700, 100, 900, 700), r(950, 100, 1010, 300)];
        assert_eq!(in_sight(&birds, &[], m), [false, true, true, false]);
        assert_eq!(in_sight(&birds, &[r(200, 590, 800, 800)], m), [false, false, false, false]);
    }

    #[test]
    fn every_window_leaves_the_monitor() {
        let m = RECT { left: 1920, top: -100, right: 1920 + 2560, bottom: 1340 };
        let mut seed = 7;
        for r in [m, RECT { left: 1950, top: 0, right: 2400, bottom: 500 }, RECT { left: 4000, top: 900, right: 4470, bottom: 1330 }, RECT { left: 2900, top: 400, right: 3500, bottom: 800 }] {
            let mut sides = std::collections::HashSet::new();
            for _ in 0..200 {
                let (x, y) = way(r, m, (dice(&mut seed), dice(&mut seed)));
                let (x, y) = (x as i32, y as i32);
                assert!(r.left + x >= m.right || r.right + x <= m.left || r.top + y >= m.bottom || r.bottom + y <= m.top, "{r:?} {x} {y}");
                sides.insert((x > 0, y > 0));
            }
            if r == m {
                assert_eq!(sides.len(), 4);
            }
        }
        // One at the left goes to the left.
        assert!((0..50).all(|_| way(RECT { left: 1930, top: 500, right: 2400, bottom: 700 }, m, (dice(&mut seed), 0.4)).0 < 0.0));
    }
}
