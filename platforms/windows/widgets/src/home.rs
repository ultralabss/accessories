//! Where the gallery comes from and goes back to: the glass of our dock. What is asked and told is
//! described in `../../bar/src/lend.rs`.
use crate::{capture, config::Edge, layer};
use std::time::{Duration, Instant};
use windows::{
    core::w,
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dock {
    input: isize,
    /// The window its icons are in.
    pub window: isize,
    /// Its glass at rest, in pixels.
    pub glass: RECT,
    pub round: f32,
    pub edge: Edge,
    /// 1 on bright glass with black writing.
    pub light: f32,
}

pub fn message() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.DockGallery")) })
}
/// `None` without a dock in sight, and when it does not answer at once.
pub fn dock() -> Option<Dock> {
    let bar = unsafe { FindWindowW(w!("UltraBarInput"), None) }.ok()?;
    let ask = |what: usize| unsafe {
        let mut out = 0usize;
        let ok = SendMessageTimeoutW(bar, message(), WPARAM(what), LPARAM(0), SMTO_ABORTIFHUNG, 200, Some(&mut out)).0 != 0;
        (ok && out != 0).then_some(out as u64)
    };
    let (g, look, window) = (ask(0)?, ask(1)?, ask(2)?);
    let (glass, round, edge, light) = read(g, look)?;
    Some(Dock { input: bar.0 as isize, window: window as isize, glass, round, edge, light })
}
fn read(glass: u64, look: u64) -> Option<(RECT, f32, Edge, f32)> {
    let [x, y, w, h] = [0, 16, 32, 48].map(|s| (glass >> s) as u16 as i16 as i32);
    let edge = match look >> 16 & 3 {
        1 => Edge::Left,
        2 => Edge::Right,
        _ => Edge::Bottom,
    };
    (w > 0 && h > 0).then_some((RECT { left: x, top: y, right: x + w, bottom: y + h }, (look & 0xffff) as f32, edge, (look >> 18 & 1) as f32))
}
#[derive(Clone, Copy)]
pub enum Tell {
    Here = 3,
    Returning = 4,
    Landed = 5,
}
impl Dock {
    pub fn tell(&self, what: Tell, me: HWND) {
        let _ = unsafe { PostMessageW(Some(HWND(self.input as _)), message(), WPARAM(what as usize), LPARAM(me.0 as isize)) };
    }
    /// Right below the icons, so that they are seen until they have gone.
    pub fn below(&self, me: HWND) {
        let _ = unsafe { SetWindowPos(me, Some(HWND(self.window as _)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }
}

/// What lies behind our own windows, the dock included, in an area of one monitor.
pub fn behind(owner: HWND, area: RECT) -> Option<Vec<u8>> {
    if !capture::hides() {
        let slot = capture::Slot::default();
        capture::start(owner, WM_NULL, vec![(area, slot.clone())]);
        capture::set_active(1);
        let began = Instant::now();
        let mut got = None;
        while got.is_none() && !capture::hides() && began.elapsed() < Duration::from_millis(300) {
            std::thread::sleep(Duration::from_millis(4));
            got = slot.lock().unwrap().take();
        }
        capture::stop();
        capture::set_active(0);
        let size = ((area.right - area.left) * (area.bottom - area.top) * 4) as usize;
        if let Some(px) = got.filter(|p| p.len() == size) {
            return Some(px);
        }
    }
    layer::screen(area)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_bar_packs() {
        let n = [-1200i32, 1300, 500, 64].iter().enumerate().map(|(n, v)| (*v as u16 as u64) << (16 * n)).sum();
        assert_eq!(read(n, 24 | 2 << 16 | 1 << 18), Some((RECT { left: -1200, top: 1300, right: -700, bottom: 1364 }, 24.0, Edge::Right, 1.0)));
        assert_eq!(read(0, 1), None);
    }
}
