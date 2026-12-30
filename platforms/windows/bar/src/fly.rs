//! Windows leaving for the edges of the monitor when the desktop is shown, and coming back.
//!
//! The windows themselves are minimized and restored, without the movement of Windows. What flies
//! are live pictures of them (DWM thumbnails) on one clear window of ours, so a slow program
//! cannot make it stutter and a window can never get stuck outside. `away.rs` decides, this only
//! draws and does the minimizing at the right moment.
use crate::apps;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{Foundation::*, Graphics::Dwm::*, System::LibraryLoader::GetModuleHandleW, UI::Controls::MARGINS, UI::WindowsAndMessaging::*},
};

/// How long one window is on its way out and in.
const OUT: f32 = 0.42;
const BACK: f32 = 0.50;
/// The last one starts this much later than the first.
const SPREAD: f32 = 0.09;
/// Longest time until the windows are back in their places after a flight.
pub const HOME: Duration = Duration::from_millis(((BACK + SPREAD) * 1000.0) as u64 + 80);

/// One window: where it is in the host, how far it has to go and when it starts (0 to 1).
#[derive(Clone, Copy)]
struct Bird {
    h: isize,
    id: isize,
    rect: RECT,
    way: (f32, f32),
    late: f32,
}
struct Flight {
    birds: Vec<Bird>,
    /// 0 in its place, 1 outside; also what a new flight starts from if this one is cut short.
    at: Mutex<Vec<f32>>,
}
pub struct Fly {
    host: HWND,
    flight: Arc<Flight>,
    /// Ends the thread under way.
    stop: Arc<AtomicBool>,
}
impl Drop for Fly {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for b in &self.flight.birds {
            let _ = unsafe { DwmUnregisterThumbnail(b.id) };
        }
        let _ = unsafe { DestroyWindow(self.host) };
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
fn put(b: &Bird, k: f32) {
    // A little smaller on the way, as if it went off into the distance.
    let s = 1.0 - 0.10 * k;
    let (w, h) = ((b.rect.right - b.rect.left) as f32, (b.rect.bottom - b.rect.top) as f32);
    let (x, y) = (b.rect.left as f32 + b.way.0 * k + w * (1.0 - s) / 2.0, b.rect.top as f32 + b.way.1 * k + h * (1.0 - s) / 2.0);
    let r = RECT { left: x.round() as i32, top: y.round() as i32, right: (x + w * s).round() as i32, bottom: (y + h * s).round() as i32 };
    let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY, rcDestination: r, fVisible: true.into(), opacity: 255, ..Default::default() };
    let _ = unsafe { DwmUpdateThumbnailProperties(b.id, &p) };
}
fn pid_of(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p
}
/// The lowest of our own windows that lie above all others: dock, bar and island stay in front.
fn lowest() -> HWND {
    let mut found = HWND_TOPMOST;
    unsafe {
        let mut h = GetTopWindow(None).unwrap_or_default();
        while !h.is_invalid() && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 {
            if IsWindowVisible(h).as_bool() && crate::class(h).starts_with("Ultra") {
                found = h;
            }
            h = GetWindow(h, GW_HWNDNEXT).unwrap_or_default();
        }
    }
    found
}
/// Waits for the next picture of the screen.
fn frame() {
    let t = Instant::now();
    if unsafe { DwmFlush() }.is_err() || t.elapsed() < Duration::from_millis(1) {
        std::thread::sleep(Duration::from_millis(6));
    }
}

impl Flight {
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
                let mut at = self.at.lock().unwrap();
                for (i, b) in self.birds.iter().enumerate() {
                    at[i] = from[i] + (goal - from[i]) * bezier((t - b.late * SPREAD) / time, curve);
                    if there[i] {
                        put(b, at[i]);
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
            let inst = GetModuleHandleW(None)?;
            // One line short of the monitor, or Windows may take it for a program in full screen.
            let host = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, crate::pop::THUMB_CLASS, None, WS_POPUP, m.left, m.top, m.right - m.left, m.bottom - m.top - 1, None, None, Some(inst.into()), None)?;
            // Black counts as transparent once the frame covers the whole window.
            let _ = DwmExtendFrameIntoClientArea(host, &MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 });
            for (what, v) in [(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND.0 as u32), (DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE), (DWMWA_TRANSITIONS_FORCEDISABLED, 1)] {
                let _ = DwmSetWindowAttribute(host, what, &v as *const _ as _, 4);
            }
            let mut seed = windows::Win32::System::SystemInformation::GetTickCount() | 1;
            let mut birds = vec![];
            // The later a picture is made, the higher it lies.
            for h in all.iter().rev().map(|h| HWND(*h as _)) {
                if crate::peek::locked(h.0 as isize) || crate::peek::hands_off(&crate::traymenu::file_of(pid_of(h))) {
                    continue;
                }
                let Ok(id) = DwmRegisterThumbnail(host, h) else { continue };
                let (mut whole, mut seen) = (RECT::default(), RECT::default());
                let _ = GetWindowRect(h, &mut whole);
                if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut seen as *mut _ as _, size_of::<RECT>() as u32).is_err() {
                    seen = whole;
                }
                // With or without the unseen border for the pointer, whichever Windows gives us.
                let off = |r: &RECT, s: SIZE| (r.right - r.left - s.cx).abs() + (r.bottom - r.top - s.cy).abs();
                let r = match DwmQueryThumbnailSourceSize(id) {
                    Ok(s) if off(&whole, s) < off(&seen, s) => whole,
                    _ => seen,
                };
                let rect = RECT { left: r.left - m.left, top: r.top - m.top, right: r.right - m.left, bottom: r.bottom - m.top };
                let by = (dice(&mut seed), dice(&mut seed));
                birds.push(Bird { h: h.0 as isize, id, rect, way: way(r, m, by), late: dice(&mut seed) });
            }
            if birds.is_empty() {
                let _ = DestroyWindow(host);
                return Err(E_NOTIMPL.into());
            }
            let at = Mutex::new(vec![0.0; birds.len()]);
            birds.iter().for_each(|b| put(b, 0.0));
            Ok(Fly { host, flight: Arc::new(Flight { birds, at }), stop: Default::default() })
        }
    }
    /// Shows the pictures right below that window.
    fn show(&self, under: HWND) {
        let _ = unsafe { SetWindowPos(self.host, Some(under), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
    }
    fn run(&mut self, job: impl FnOnce(&Flight, &AtomicBool) + Send + 'static) {
        self.stop.store(true, Ordering::Relaxed);
        self.stop = Default::default();
        let (f, stop) = (self.flight.clone(), self.stop.clone());
        std::thread::spawn(move || job(&f, &stop));
    }
    /// Minimizes the windows behind their pictures and sends those off.
    pub fn out(&mut self, all: Vec<isize>) {
        let host = self.host.0 as isize;
        self.show(lowest());
        self.run(move |f, stop| {
            // The pictures have to be on the screen first.
            frame();
            frame();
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
            }
        });
    }
    /// Lets the pictures come back, then the windows behind them. They stay until this is dropped.
    /// `under`: the window that is in front already.
    pub fn back(&mut self, all: Vec<(isize, SHOW_WINDOW_CMD)>, under: Option<isize>) {
        // A window somebody has opened again meanwhile is there itself.
        for b in self.flight.birds.iter().filter(|b| !all.iter().any(|a| a.0 == b.h)) {
            let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE, fVisible: false.into(), ..Default::default() };
            let _ = unsafe { DwmUpdateThumbnailProperties(b.id, &p) };
        }
        let there: Vec<bool> = self.flight.birds.iter().map(|b| all.iter().any(|a| a.0 == b.h)).collect();
        self.show(under.map_or_else(lowest, |u| HWND(u as _)));
        self.run(move |f, stop| {
            f.go(false, &there, stop);
            // Also when it was cut short: no window may stay behind.
            for (h, how) in all.iter().rev() {
                quiet(*h, true);
                apps::show(HWND(*h as _), *how);
            }
            let start = Instant::now();
            while all.iter().any(|a| iconic(a.0)) && start.elapsed() < Duration::from_millis(400) {
                std::thread::sleep(Duration::from_millis(10));
            }
            all.iter().for_each(|a| quiet(a.0, false));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_starts_and_ends_gently() {
        let c = [0.5, 0.0, 0.55, 1.0];
        assert_eq!((bezier(-1.0, c), bezier(0.0, c), bezier(1.0, c), bezier(3.0, c)), (0.0, 0.0, 1.0, 1.0));
        assert!(bezier(0.1, c) < 0.05 && bezier(0.9, c) > 0.95);
        assert!((1..100).all(|i| bezier(i as f32 / 100.0, c) >= bezier((i - 1) as f32 / 100.0, c)));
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
