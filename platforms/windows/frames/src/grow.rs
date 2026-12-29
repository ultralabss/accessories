//! A window grows into its maximized place and shrinks back, as on a Mac.
//!
//! Nobody can animate another program's window from outside, so for a quarter of a second pictures
//! take its place: what it looked like before, turning into what it looks like now. Windows
//! scales and mixes them itself (DWM thumbnails), nothing is redrawn. While it grows, a still
//! picture of the desktop hides the real window, which is already large underneath.
use crate::{keep, layer::*, paint, probe};
use std::time::Instant;
use windows::{
    core::*,
    Win32::{Foundation::*, Graphics::Dwm::*, System::LibraryLoader::*, UI::WindowsAndMessaging::*},
};

pub const CLASS: PCWSTR = w!("UltraFrameStage");
const TIME: f32 = 0.30;

struct Stage {
    hwnd: HWND,
    thumb: isize,
}
impl Stage {
    fn new(m: RECT, source: HWND) -> Result<Stage> {
        unsafe {
            let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP;
            let hwnd = CreateWindowExW(ex, CLASS, None, WS_POPUP, m.left, m.top, m.right - m.left, m.bottom - m.top, None, None, Some(GetModuleHandleW(None)?.into()), None)?;
            let mut s = Stage { hwnd, thumb: 0 };
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
            s.thumb = DwmRegisterThumbnail(hwnd, source)?;
            Ok(s)
        }
    }
    fn set(&self, to: RECT, from: Option<RECT>, opacity: f32) -> Result<()> {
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

pub struct Grow {
    pub target: HWND,
    from: RECT,
    to: RECT,
    /// Upper left corner of the monitor; stages use its coordinates.
    base: (i32, i32),
    still: Layer,
    was: Stage,
    now: Stage,
    start: Instant,
    /// When the program has taken its new size.
    settled: Option<Instant>,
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

impl Grow {
    /// Maximizes or restores the window. With an error the caller leaves the change to Windows.
    pub fn start(target: HWND) -> Result<Grow> {
        unsafe {
            let bigger = !IsZoomed(target).as_bool();
            let (from, info) = (probe::frame(target), probe::monitor(target));
            let m = info.rcMonitor;
            let to = if bigger { info.rcWork } else { restored(target)? };
            // Where the window lies outside the monitor there would be nothing to show.
            let inside = |r: RECT| r.left >= m.left && r.top >= m.top && r.right <= m.right && r.bottom <= m.bottom && r.right - r.left > 40 && r.bottom - r.top > 40;
            if !inside(from) || !inside(to) {
                return Err(E_FAIL.into());
            }
            let (w, h) = (m.right - m.left, m.bottom - m.top);
            let shot = paint::screen_picture(m.left, m.top, w, h).ok_or(E_FAIL)?;
            let mut still = Layer::new(false)?;
            still.draw(m.left, m.top, shot, 255);
            if !bigger {
                // Only needed as the source of the old picture.
                let on = BOOL::from(true);
                DwmSetWindowAttribute(still.hwnd, DWMWA_CLOAK, &on as *const _ as _, 4)?;
            }
            let base = (m.left, m.top);
            let (was, now) = (Stage::new(m, still.hwnd)?, Stage::new(m, target)?);
            was.set(shift(from, base), Some(shift(from, base)), 1.0)?;
            now.set(shift(from, base), None, 0.0)?;
            still.show(true);
            for s in [&was, &now] {
                let _ = ShowWindow(s.hwnd, SW_SHOWNOACTIVATE);
            }
            stack(target, &[still.hwnd, was.hwnd, now.hwnd]);
            // The pictures have to be on the screen before the window under them changes.
            DwmFlush()?;
            if !keep::transitions(target, false) {
                return Err(E_FAIL.into());
            }
            let cmd = if bigger { SC_MAXIMIZE } else { SC_RESTORE };
            if let Err(e) = PostMessageW(Some(target), WM_SYSCOMMAND, WPARAM(cmd as usize), LPARAM(0)) {
                keep::transitions(target, true);
                return Err(e);
            }
            Ok(Grow { target, from, to, base, still, was, now, start: Instant::now(), settled: None })
        }
    }

    /// One frame; false once it is over.
    pub fn step(&mut self) -> bool {
        let t = self.start.elapsed().as_secs_f32();
        if !unsafe { IsWindow(Some(self.target)) }.as_bool() || unsafe { IsIconic(self.target) }.as_bool() {
            return false;
        }
        if self.settled.is_none() && probe::frame(self.target) != self.from {
            self.settled = Some(Instant::now());
            // The program may end up elsewhere than expected, for instance with a largest size.
            self.to = probe::frame(self.target);
        }
        // A program that does not follow must not leave a picture standing.
        let Some(s) = self.settled else { return t < 0.6 };
        stack(self.target, &[self.still.hwnd, self.was.hwnd, self.now.hwnd]);
        let r = shift(between(self.from, self.to, ease(t / TIME)), self.base);
        // It needs a moment to draw itself in the new size.
        let mixed = ((s.elapsed().as_secs_f32() - 0.03) / 0.13).clamp(0.0, 1.0);
        self.was.set(r, Some(shift(self.from, self.base)), 1.0).and_then(|_| self.now.set(r, None, mixed)).is_ok() && (t < TIME || mixed < 1.0) && t < 1.0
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
        let r = RECT { left: r.left + dx, top: r.top + dy, right: r.right + dx, bottom: r.bottom + dy };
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
