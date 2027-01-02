//! The dock turns into the gallery of widgets. That is a window of `../widgets`, which begins as
//! glass exactly where ours lies, right below it, and grows from there. We only tell where the glass
//! is, stop drawing it, let the icons go and take both back in the end.
//!
//! The registered message `UltraAccessories.DockGallery` to `UltraBarInput`, `lParam` the gallery:
//! 0 where the glass is at rest (x, y, width, height, 16 bits each; 0 when no dock is in sight),
//! 1 its corners in pixels and its edge (from bit 16: 0 bottom, 1 left, 2 right; bit 18: bright glass), 2 our window, 3 the
//! gallery lies there from now on, 4 it is on its way back, 5 it has landed. We send it 6: it is to go back now.
use crate::{config::Edge, draw::Spring};
use std::cell::Cell;
use windows::{
    core::w,
    Win32::{
        Foundation::{HWND, LPARAM, RECT, WPARAM},
        UI::WindowsAndMessaging::{IsWindow, PostMessageW, RegisterWindowMessageW},
    },
};

#[derive(Clone, Copy, PartialEq)]
pub struct Rest {
    pub glass: RECT,
    pub round: u32,
    pub edge: Edge,
    pub light: bool,
    pub hwnd: isize,
}
thread_local!(static REST: Cell<Option<Rest>> = const { Cell::new(None) });

pub fn message() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.DockGallery")) })
}
/// `None` while no dock is in sight.
pub fn rests(r: Option<Rest>) {
    REST.set(r);
}
/// The questions are answered at once, without waiting for the next picture.
pub fn answer(what: usize) -> isize {
    REST.get().map_or(0, |r| match what {
        0 => pack(r.glass) as isize,
        1 => (r.round & 0xffff | (r.edge as u32) << 16 | (r.light as u32) << 18) as isize,
        2 => r.hwnd,
        _ => 0,
    })
}
fn pack(r: RECT) -> u64 {
    [r.left, r.top, r.right - r.left, r.bottom - r.top].iter().enumerate().map(|(n, v)| (*v as u16 as u64) << (16 * n)).sum()
}

/// Asks the gallery to turn into the dock again.
pub fn recall(who: isize) {
    let _ = unsafe { PostMessageW(Some(HWND(who as _)), message(), WPARAM(6), LPARAM(0)) };
}

pub struct Lend {
    /// The gallery, and whether the place of the dock is its own.
    who: isize,
    out: bool,
    /// The gallery draws the glass.
    pub bare: bool,
    /// 0 the icons are there .. 1 gone
    pub away: Spring,
}
impl Lend {
    pub fn new() -> Lend {
        Lend { who: 0, out: false, bare: false, away: Spring::at(0.0) }
    }
    /// The place of the dock belongs to the gallery.
    pub fn out(&self) -> bool {
        self.out
    }
    /// The gallery, until it has landed.
    pub fn guest(&self) -> Option<isize> {
        self.bare.then_some(self.who)
    }
    /// True when something has changed.
    pub fn tell(&mut self, what: usize, who: isize) -> bool {
        match what {
            3 if unsafe { IsWindow(Some(HWND(who as _))) }.as_bool() => {
                (self.who, self.out, self.bare) = (who, true, true);
                self.away.aim(1.0, 2.0);
            }
            4 if self.out && self.who == who => {
                self.out = false;
                self.away.aim(0.0, 0.0);
            }
            5 if self.bare && self.who == who => self.end(),
            _ => return false,
        }
        true
    }
    fn end(&mut self) {
        (self.out, self.bare) = (false, false);
        self.away.aim(0.0, 0.0);
    }
    /// Takes everything back from a gallery that is no more.
    pub fn check(&mut self) -> bool {
        let lost = self.bare && !unsafe { IsWindow(Some(HWND(self.who as _))) }.as_bool();
        if lost {
            self.end();
        }
        lost
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_fit_into_a_number() {
        let glass = RECT { left: -1200, top: 1300, right: -700, bottom: 1364 };
        rests(Some(Rest { glass, round: 24, edge: Edge::Right, light: true, hwnd: 77 }));
        let n = answer(0) as u64;
        assert_eq!([0, 16, 32, 48].map(|s| (n >> s) as u16 as i16), [-1200, 1300, 500, 64]);
        assert_eq!((answer(1) & 0xffff, answer(1) >> 16, answer(2)), (24, 2 | 4, 77));
        rests(None);
        assert_eq!(answer(0), 0);
    }
}
