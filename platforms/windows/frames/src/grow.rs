//! A window grows into its maximized place and shrinks back, as on a Mac.
//!
//! Nobody can animate another program's window from outside, so for a quarter of a second pictures
//! take its place: what it looked like before, turning into what it looks like now. Windows
//! scales and mixes them itself (DWM thumbnails), nothing is redrawn. While it grows, a still
//! picture of the desktop hides the real window, which is already large underneath.
use crate::{keep, layer::*, paint, probe, strip};
use std::time::Instant;
use windows::{
    core::*,
    Win32::{Foundation::*, Graphics::Dwm::*, System::LibraryLoader::*, UI::WindowsAndMessaging::*},
};

pub const CLASS: PCWSTR = w!("UltraFrameStage");
const TIME: f32 = 0.30;

pub struct Stage {
    pub hwnd: HWND,
    pub thumb: isize,
}
impl Stage {
    pub fn new(m: RECT, source: HWND) -> Result<Stage> {
        unsafe {
            let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP;
            let hwnd = CreateWindowExW(ex, CLASS, None, WS_POPUP, m.left, m.top, m.right - m.left, m.bottom - m.top, None, None, Some(GetModuleHandleW(None)?.into()), None)?;
            let mut s = Stage { hwnd, thumb: 0 };
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
            s.thumb = DwmRegisterThumbnail(hwnd, source)?;
            Ok(s)
        }
    }
    pub fn set(&self, to: RECT, from: Option<RECT>, opacity: f32) -> Result<()> {
        let mut p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY | DWM_TNP_VISIBLE, rcDestination: to, opacity: (opacity.clamp(0.0, 1.0) * 255.0) as u8, fVisible: true.into(), ..Default::default() };
        if let Some(r) = from {
            (p.dwFlags, p.rcSource) = (p.dwFlags | DWM_TNP_RECTSOURCE, r);
        }
        unsafe { DwmUpdateThumbnailProperties(self.thumb, &p) }
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        unsafe {
            if self.thumb != 0 {
                let _ = DwmUnregisterThumbnail(self.thumb);
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Bigger,
    Smaller,
    /// Into the program's icon in the dock.
    Away,
}

pub struct Grow {
    pub target: HWND,
    way: Way,
    from: RECT,
    to: RECT,
    /// Upper left corner of the monitor; stages use its coordinates.
    base: (i32, i32),
    still: Layer,
    was: Stage,
    now: Option<Stage>,
    /// The old window without our glass, which then lies over old and new alike.
    bare: Option<Layer>,
    glass: Option<(Layer, Stage)>,
    start: Instant,
    /// When the program has taken its new size.
    settled: Option<Instant>,
    /// Room for our title bar above the window.
    low: i32,
}

fn shift(r: RECT, b: (i32, i32)) -> RECT {
    RECT { left: r.left - b.0, top: r.top - b.1, right: r.right - b.0, bottom: r.bottom - b.1 }
}
/// Fast start, long soft end.
fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}
fn between(a: RECT, b: RECT, t: f32) -> RECT {
    let f = |a: i32, b: i32| (a as f32 + (b - a) as f32 * t).round() as i32;
    RECT { left: f(a.left, b.left), top: f(a.top, b.top), right: f(a.right, b.right), bottom: f(a.bottom, b.bottom) }
}

/// Draws the glass for a place.
pub type Paint<'a> = &'a mut dyn FnMut(RECT) -> paint::Pic;

/// Never seen itself, only the source of a picture.
fn source(at: RECT, p: paint::Pic) -> Result<Layer> {
    let mut l = Layer::new(false)?;
    let on = BOOL::from(true);
    unsafe { DwmSetWindowAttribute(l.hwnd, DWMWA_CLOAK, &on as *const _ as _, 4)? };
    l.draw(at.left, at.top, p, 255);
    l.show(true);
    Ok(l)
}
fn failed(why: &str) -> Error {
    crate::log(why);
    E_FAIL.into()
}
fn common(a: RECT, b: RECT) -> RECT {
    RECT { left: a.left.max(b.left), top: a.top.max(b.top), right: a.right.min(b.right), bottom: a.bottom.min(b.bottom) }
}

/// The middle of the program's icon, asked from the dock.
fn icon(h: HWND) -> Option<RECT> {
    unsafe {
        let dock = FindWindowW(w!("UltraBarInput"), None).ok()?;
        let mut r = 0usize;
        let ok = SendMessageTimeoutW(dock, RegisterWindowMessageW(w!("UltraAccessories.DockIcon")), WPARAM(h.0 as usize), LPARAM(0), SMTO_ABORTIFHUNG, 50, Some(&mut r));
        let (x, y) = ((r & 0xffff) as i16 as i32, (r >> 16 & 0xffff) as i16 as i32);
        (ok.0 != 0 && r != 0).then_some(RECT { left: x, top: y, right: x, bottom: y })
    }
}

impl Grow {
    /// Maximizes or restores the window. With an error the caller leaves the change to Windows.
    pub fn size(target: HWND, low: i32, glass: Option<Paint>) -> Result<Grow> {
        let info = probe::monitor(target);
        let full = RECT { top: info.rcWork.top + low, ..info.rcWork };
        if unsafe { IsZoomed(target) }.as_bool() { Self::start(target, Way::Smaller, common(restored(target)?, info.rcMonitor), low, glass) } else { Self::start(target, Way::Bigger, full, low, glass) }
    }
    /// Minimizes it into the dock, if there is one that knows its icon.
    pub fn away(target: HWND) -> Result<Grow> {
        let i = icon(target).ok_or(Error::from(E_NOTIMPL))?;
        let (f, half) = (probe::frame(target), (22.0 * probe::scale(target)) as i32);
        // As wide as the icon and in the shape of the window.
        let high = half * (f.bottom - f.top) / (f.right - f.left).max(1);
        Self::start(target, Way::Away, RECT { left: i.left - half, top: i.top - high, right: i.left + half, bottom: i.top + high }, 0, None)
    }

    fn start(target: HWND, way: Way, to: RECT, low: i32, glass: Option<Paint>) -> Result<Grow> {
        unsafe {
            let m = probe::monitor(target).rcMonitor;
            // A window may hang over the side; only what is on the screen has a picture.
            let from = common(probe::frame(target), m);
            let large = |r: RECT| r.right - r.left > 40 && r.bottom - r.top > 40;
            if !large(from) || way != Way::Away && !large(to) {
                return Err(failed(&format!("no place for an animation: {from:?} {to:?}")));
            }
            let (w, h) = (m.right - m.left, m.bottom - m.top);
            let shot = paint::screen_picture(m.left, m.top, w, h).ok_or_else(|| failed("no picture of the screen"))?;
            let mut still = Layer::new(false)?;
            still.draw(m.left, m.top, shot, 255);
            if way != Way::Bigger {
                // Only needed as the source of the old picture.
                let on = BOOL::from(true);
                DwmSetWindowAttribute(still.hwnd, DWMWA_CLOAK, &on as *const _ as _, 4)?;
            }
            let base = (m.left, m.top);
            // Without these the old picture keeps its glass and the new one gets it in the end.
            let glazed = glass.and_then(|draw| {
                let mut p = probe::print(target, from.right - from.left, from.bottom - from.top)?;
                if probe::rounds() && way == Way::Bigger {
                    p.round(8.0 * probe::scale(target));
                }
                let end = RECT { top: to.top - low, ..to };
                let g = source(end, draw(end)).ok()?;
                let s = Stage::new(m, g.hwnd).ok()?;
                s.set(shift(RECT { top: from.top - low, ..from }, base), None, 1.0).ok()?;
                Some((source(from, p).ok()?, (g, s)))
            }).filter(|_| probe::frame(target) == from);
            let (bare, glass) = glazed.unzip();
            let was = Stage::new(m, bare.as_ref().map_or(still.hwnd, |b| b.hwnd))?;
            let part = if bare.is_some() { None } else { Some(shift(from, base)) };
            was.set(shift(from, base), part, 1.0)?;
            let now = if way == Way::Away { None } else { Some(Stage::new(m, target)?) };
            if let Some(n) = &now {
                n.set(shift(from, base), None, 0.0)?;
            }
            still.show(true);
            for s in [Some(&was), now.as_ref(), glass.as_ref().map(|g| &g.1)].into_iter().flatten() {
                let _ = ShowWindow(s.hwnd, SW_SHOWNOACTIVATE);
            }
            let mut g = Grow { target, way, from, to, base, still, was, now, bare, glass, start: Instant::now(), settled: None, low };
            let all: Vec<_> = g.layers().into_iter().chain(g.over()).collect();
            stack(target, &all);
            // The pictures have to be on the screen before the window under them changes.
            DwmFlush()?;
            keep::transitions(target, false);
            let cmd = match way {
                Way::Bigger => SW_MAXIMIZE,
                Way::Smaller => SW_RESTORE,
                Way::Away => SW_MINIMIZE,
            };
            crate::command(target, cmd);
            g.start = Instant::now();
            Ok(g)
        }
    }

    pub fn layers(&self) -> Vec<HWND> {
        [Some(self.still.hwnd), Some(self.was.hwnd), self.now.as_ref().map(|n| n.hwnd)].into_iter().flatten().collect()
    }
    /// Lies over the buttons as well.
    pub fn over(&self) -> Option<HWND> {
        self.glass.as_ref().map(|g| g.1.hwnd)
    }
    pub fn grows(&self) -> bool {
        self.way == Way::Bigger
    }
    /// Our buttons ride along while the window changes its size.
    pub fn carries(&self) -> bool {
        self.way != Way::Away
    }

    /// One frame: where the window seems to be now; `None` once it is over.
    pub fn step(&mut self) -> Option<RECT> {
        let t = self.start.elapsed().as_secs_f32();
        if !unsafe { IsWindow(Some(self.target)) }.as_bool() || t > 1.0 {
            return None;
        }
        let gone = unsafe { IsIconic(self.target) }.as_bool();
        if self.way == Way::Away {
            if !gone && self.settled.is_none() {
                // A program that asks first, or does not want to.
                return (t < 0.4).then_some(self.from);
            }
            let s = self.settled.get_or_insert_with(Instant::now).elapsed().as_secs_f32() / TIME;
            // Slowly off, quickly in, and gone just before it arrives.
            let k = s.min(1.0).powi(2) * (3.0 - 2.0 * s.min(1.0));
            let r = between(self.from, self.to, k);
            let _ = self.was.set(shift(r, self.base), Some(shift(self.from, self.base)), 1.0 - ((k - 0.55) / 0.45).max(0.0));
            return (s < 1.0).then_some(r);
        }
        if gone {
            return None;
        }
        let now = common(probe::frame(self.target), probe::monitor(self.target).rcMonitor);
        // Still hidden, it makes room at once, so that nothing jumps in the end.
        let ready = self.low == 0 || now == self.from || !strip::lower(self.target, self.low, false, || true) || t > 0.15;
        if self.settled.is_none() && now != self.from && ready {
            self.settled = Some(Instant::now());
            // The program may end up elsewhere than expected, for instance with a largest size.
            self.to = now;
        }
        // A program that does not follow must not leave a picture standing.
        let Some(s) = self.settled else { return (t < 0.6).then_some(self.from) };
        let r = between(self.from, self.to, ease(t / TIME));
        // It needs a moment to draw itself in the new size.
        let mixed = ((s.elapsed().as_secs_f32() - 0.03) / 0.13).clamp(0.0, 1.0);
        let at = shift(r, self.base);
        self.was.set(at, if self.bare.is_some() { None } else { Some(shift(self.from, self.base)) }, 1.0).ok()?;
        if let Some((_, g)) = &self.glass {
            g.set(RECT { top: at.top - self.low, ..at }, None, 1.0).ok()?;
        }
        self.now.as_ref()?.set(at, None, mixed).ok()?;
        (t < TIME || mixed < 1.0).then_some(r)
    }
}
impl Drop for Grow {
    fn drop(&mut self) {
        keep::transitions(self.target, true);
    }
}

/// Where the window goes when it is no longer maximized.
fn restored(h: HWND) -> Result<RECT> {
    unsafe {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(h, &mut p)?;
        let (r, i) = (p.rcNormalPosition, probe::monitor(h));
        // Kept in coordinates of the work area.
        let (dx, dy) = (i.rcWork.left - i.rcMonitor.left, i.rcWork.top - i.rcMonitor.top);
        // Without the invisible borders; the true place follows as soon as the window is there.
        let b = (8.0 * probe::scale(h)) as i32;
        let r = RECT { left: r.left + dx + b, top: r.top + dy, right: r.right + dx - b, bottom: r.bottom + dy - b };
        Ok(r)
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_and_ends_in_place() {
        let (a, b) = (RECT { left: 10, top: 20, right: 300, bottom: 400 }, RECT { left: 0, top: 0, right: 1920, bottom: 1000 });
        assert_eq!((between(a, b, ease(0.0)), between(a, b, ease(1.4))), (a, b));
        assert!(ease(0.3) > 0.7);
    }
}
