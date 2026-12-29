//! The choice of layouts for a window that is dragged to the top.
//!
//! Windows shows its own at the very edge of the screen, which the pointer cannot reach while
//! the bar's strip is kept free, and nothing can move it. This one comes out below the strip.
use crate::{block, config::Edge, draw::*, surface::*};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::*,
    },
};

/// Parts of the free space: left, top, right, bottom.
type Zone = [f32; 4];
const T: f32 = 1.0 / 3.0;
const FULL: &[Zone] = &[[0.0, 0.0, 1.0, 1.0]];
const COMMON: [&[Zone]; 5] = [
    &[[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 1.0, 1.0]],
    &[[0.0, 0.0, 2.0 * T, 1.0], [2.0 * T, 0.0, 1.0, 1.0]],
    &[[0.0, 0.0, T, 1.0], [T, 0.0, 2.0 * T, 1.0], [2.0 * T, 0.0, 1.0, 1.0]],
    &[[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 1.0, 0.5], [0.5, 0.5, 1.0, 1.0]],
    &[[0.0, 0.0, 0.5, 0.5], [0.5, 0.0, 1.0, 0.5], [0.0, 0.5, 0.5, 1.0], [0.5, 0.5, 1.0, 1.0]],
];
/// For wide screens.
const WIDE: &[Zone] = &[[0.0, 0.0, 0.25, 1.0], [0.25, 0.0, 0.75, 1.0], [0.75, 0.0, 1.0, 1.0]];

const TILE: (f32, f32) = (92.0, 56.0);
const PAD: f32 = 12.0;
const GAP: f32 = 12.0;
const SHADOW: f32 = 22.0;

fn choices(free: RECT) -> Vec<Vec<Zone>> {
    let mut v = vec![FULL.to_vec()];
    v.extend(COMMON.iter().map(|l| l.to_vec()));
    if width(free) > 2 * height(free) {
        v.push(WIDE.to_vec());
    } else if width(free) < height(free) {
        // On a screen on its side columns become rows.
        v.iter_mut().flatten().for_each(|z| *z = [z[1], z[0], z[3], z[2]]);
    }
    v
}
/// A zone inside its tile, relative to the bubble.
fn tile(n: usize, z: &Zone) -> [f32; 4] {
    let x = PAD + n as f32 * (TILE.0 + GAP);
    [x + z[0] * TILE.0 + 1.5, PAD + z[1] * TILE.1 + 1.5, (z[2] - z[0]) * TILE.0 - 3.0, (z[3] - z[1]) * TILE.1 - 3.0]
}
fn target(z: &Zone, free: RECT) -> RECT {
    let x = |v: f32| free.left + (v * width(free) as f32).round() as i32;
    let y = |v: f32| free.top + (v * height(free) as f32).round() as i32;
    RECT { left: x(z[0]), top: y(z[1]), right: x(z[2]), bottom: y(z[3]) }
}

pub struct Layouts {
    surface: Surface,
    show: Spring,
    list: Vec<Vec<Zone>>,
    /// Layout and zone under the pointer.
    hot: Option<(usize, usize)>,
    free: RECT,
    drawn: bool,
}

impl Layouts {
    pub fn new(hwnd: HWND) -> Layouts {
        Layouts { surface: Surface::new(hwnd), show: Spring::at(0.0), list: vec![], hot: None, free: RECT::default(), drawn: false }
    }
    fn size(&self) -> (f32, f32) {
        let n = self.list.len() as f32;
        (n * TILE.0 + (n - 1.0) * GAP + 2.0 * PAD, TILE.1 + 2.0 * PAD)
    }
    fn place(&mut self, top: i32, s: f32) -> Result<()> {
        let (w, h) = self.size();
        let (w, h) = (((w + 2.0 * SHADOW) * s).ceil() as i32, ((h + 2.0 * SHADOW) * s).ceil() as i32);
        let left = (self.free.left + self.free.right - w) / 2;
        let top = top - (SHADOW * s) as i32;
        let area = RECT { left, top, right: left + w, bottom: top + h };
        if area != self.surface.area || s != self.surface.s || self.surface.ink.is_none() {
            self.surface.place(area, s)?;
        }
        Ok(())
    }

    /// A window starts to be moved: everything is made ready, so that it can come out at once.
    pub fn prepare(&mut self, free: RECT, edge: Edge, s: f32) -> Result<()> {
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        self.free = free;
        // Beside a dock on the left or right only Windows knows the free width.
        if edge != Edge::Bottom && unsafe { GetMonitorInfoW(MonitorFromRect(&free, MONITOR_DEFAULTTOPRIMARY), &mut mi) }.as_bool() {
            (self.free.left, self.free.right) = (mi.rcWork.left, mi.rcWork.right);
        }
        self.list = choices(self.free);
        self.hot = None;
        self.place(self.free.top, s)
    }

    /// Follows the pointer. True while a window is moved.
    pub fn follow(&mut self, s: f32) -> Result<bool> {
        let Some((h, limit)) = block::moving() else {
            self.close();
            return Ok(false);
        };
        let sized = unsafe { GetWindowLongW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0 };
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        if self.list.is_empty() || !sized || self.free.top >= p.y + (40.0 * s) as i32 {
            return Ok(true);
        }
        let on = p.x >= self.free.left && p.x < self.free.right;
        if self.show.to == 0.0 {
            if on && p.y <= limit + 2 {
                // Just below the pointer, so nothing is chosen by accident.
                self.place((p.y + (16.0 * s) as i32).max(self.free.top + (8.0 * s) as i32), s)?;
                self.show.aim(1.0, 0.0);
            }
        } else {
            let a = self.surface.area;
            let near = (40.0 * s) as i32;
            if p.y > limit + 2 && (p.x < a.left - near || p.x > a.right + near || p.y > a.bottom + near) {
                self.close();
            }
        }
        let was = self.hot;
        self.hot = if self.show.to > 0.0 { self.at(p, s) } else { None };
        self.surface.dirty |= was != self.hot;
        Ok(true)
    }
    fn at(&self, p: POINT, s: f32) -> Option<(usize, usize)> {
        let a = self.surface.area;
        let (x, y) = ((p.x - a.left) as f32 / s - SHADOW, (p.y - a.top) as f32 / s - SHADOW);
        self.list.iter().enumerate().find_map(|(n, l)| {
            let i = l.iter().position(|z| {
                let r = tile(n, z);
                x >= r[0] - 1.5 && x < r[0] + r[2] + 1.5 && y >= r[1] - 1.5 && y < r[1] + r[3] + 1.5
            });
            i.map(|i| (n, i))
        })
    }
    pub fn close(&mut self) {
        if self.show.to > 0.0 {
            self.show.aim(0.0, 0.0);
        }
    }

    /// The window was let go; where it goes if that was over a zone.
    pub fn drop(&mut self) -> Option<RECT> {
        self.close();
        self.hot.take().map(|(n, i)| target(&self.list[n][i], self.free))
    }

    pub fn free(&self) -> RECT {
        self.free
    }
    pub fn exclude(&self, on: bool) {
        let _ = unsafe { SetWindowDisplayAffinity(self.surface.hwnd, if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }) };
    }

    /// Advances and draws; true while something moves.
    pub fn step(&mut self, dt: f32, reduced: bool) -> bool {
        let mut moving = false;
        if reduced {
            moving |= self.show.x != self.show.to;
            self.show = Spring::at(self.show.to);
        } else {
            moving |= self.show.step(dt, 330.0, 27.0, 0.003);
        }
        let on = self.show.to > 0.0 || self.show.x > 0.01;
        if on && (moving || self.surface.dirty || !self.drawn) {
            self.surface.dirty = false;
            if let Err(e) = self.draw() {
                crate::log(&format!("layouts: {e}"));
                // Made anew with the next window that is moved.
                self.surface.ink = None;
                self.show = Spring::at(0.0);
                self.list.clear();
            }
        }
        if on != self.drawn {
            self.drawn = on;
            unsafe {
                let _ = if on {
                    SetWindowPos(self.surface.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW).is_ok()
                } else {
                    ShowWindow(self.surface.hwnd, SW_HIDE).as_bool()
                };
            }
        }
        moving
    }
    fn draw(&self) -> Result<()> {
        let (w, h) = self.size();
        let k = 0.75 + 0.25 * self.show.x;
        let v = View::around(k, (SHADOW + w / 2.0, SHADOW));
        let shape = Shape { rect: [v.x + SHADOW * k, v.y + SHADOW * k, w * k, h * k], r: 20.0 * k, attached: false, alpha: (self.show.x * 1.6).clamp(0.0, 1.0), tint: 1.0 };
        self.surface.frame(shape, 1.0, true, |i, _| {
            i.view(View { k, x: v.x + SHADOW * k, y: v.y + SHADOW * k });
            self.paint(i);
        })
    }
    fn paint(&self, i: &Ink) {
        for (n, l) in self.list.iter().enumerate() {
            for (m, z) in l.iter().enumerate() {
                let r = tile(n, z);
                let on = self.hot == Some((n, m));
                let near = self.hot.is_some_and(|h| h.0 == n);
                i.g.rrect(r, 5.0, if on { BLUE } else { WHITE }, if on { 1.0 } else if near { 0.30 } else { 0.20 });
            }
        }
    }
}

/// Puts a window where its visible frame fills `to`.
pub fn put(h: HWND, to: RECT, free: RECT) {
    unsafe {
        if to == free {
            let _ = ShowWindowAsync(h, SW_MAXIMIZE);
            return;
        }
        let (mut r, f) = (RECT::default(), block::frame(h));
        let _ = GetWindowRect(h, &mut r);
        // The invisible borders reach over the edge of the zone.
        let (x, y) = (to.left - (f.left - r.left), to.top - (f.top - r.top));
        let (w, h2) = (width(to) + width(r) - width(f), height(to) + height(r) - height(f));
        let _ = SetWindowPos(h, None, x, y, w, h2, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_fill_the_free_space() {
        for free in [RECT { left: 0, top: 55, right: 3440, bottom: 1357 }, RECT { left: 0, top: 44, right: 1080, bottom: 1833 }, RECT { left: 70, top: 44, right: 1919, bottom: 1079 }] {
            for l in choices(free) {
                let area: i64 = l.iter().map(|z| target(z, free)).map(|r| width(r) as i64 * height(r) as i64).sum();
                assert_eq!(area, width(free) as i64 * height(free) as i64, "{l:?}");
            }
        }
    }
}
