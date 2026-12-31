//! Holding a dragged window at an edge of the screen gives it its place there.
//!
//! Windows maximizes a window only when the pointer reaches the very edge, which the bar's strip
//! prevents, so the top is ours. Left and right are left to Windows, except where its own
//! snapping is switched off.
use crate::{block, config::Edge, draw::*, surface::*};
use std::time::{Duration, Instant};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::*,
    },
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side {
    Top,
    Left,
    Right,
}
/// How long the pointer stays at the edge first, so that passing by does nothing.
const HOLD: Duration = Duration::from_millis(180);
/// The same for a window that was at the top from the start.
const LONG: Duration = Duration::from_millis(700);
const GAP: f32 = 6.0;

fn target(side: Side, free: RECT) -> RECT {
    let mid = (free.left + free.right) / 2;
    match side {
        Side::Top => free,
        Side::Left => RECT { right: mid, ..free },
        Side::Right => RECT { left: mid, ..free },
    }
}
/// The edge the pointer is at. `top` is the highest place it can reach.
fn at(p: POINT, screen: RECT, top: Option<i32>, sides: bool) -> Option<Side> {
    if p.x < screen.left || p.x >= screen.right || p.y < screen.top || p.y >= screen.bottom {
        None
    } else if sides && p.x <= screen.left + 1 {
        Some(Side::Left)
    } else if sides && p.x >= screen.right - 2 {
        Some(Side::Right)
    } else {
        top.filter(|t| p.y <= t + 2).map(|_| Side::Top)
    }
}
/// Whether Windows itself snaps windows at the edges.
fn windows_snaps() -> bool {
    [SPI_GETWINARRANGING, SPI_GETDOCKMOVING].iter().all(|a| {
        let mut on = BOOL(1);
        let _ = unsafe { SystemParametersInfoW(*a, 0, Some(&mut on as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
        on.as_bool()
    })
}

pub struct Edges {
    surface: Surface,
    show: Spring,
    rect: [Spring; 4],
    screen: RECT,
    free: RECT,
    /// Whether the top and the sides are ours.
    ours: (bool, bool),
    ready: bool,
    /// The pointer has been away from the top since the drag began.
    away: bool,
    held: Option<(Side, POINT, Instant)>,
    on: Option<Side>,
    drawn: bool,
}

impl Edges {
    pub fn new(hwnd: HWND) -> Edges {
        Edges { surface: Surface::new(hwnd), show: Spring::at(0.0), rect: [Spring::at(0.0); 4], screen: RECT::default(), free: RECT::default(), ours: (false, false), ready: false, away: false, held: None, on: None, drawn: false }
    }

    /// A window starts to be moved.
    pub fn prepare(&mut self, free: RECT, screen: RECT, edge: Edge) {
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        (self.free, self.screen) = (free, screen);
        // Beside a dock on the left or right only Windows knows the free width.
        if edge != Edge::Bottom && unsafe { GetMonitorInfoW(MonitorFromRect(&free, MONITOR_DEFAULTTOPRIMARY), &mut mi) }.as_bool() {
            (self.free.left, self.free.right) = (mi.rcWork.left, mi.rcWork.right);
        }
        // Windows' own is off during a drag, also where windows may go up to the edge.
        self.ours = (true, !windows_snaps());
        (self.ready, self.away, self.held, self.on) = (true, false, None, None);
    }

    /// Follows the pointer. True while a window is moved.
    pub fn follow(&mut self, now: Instant, s: f32) -> Result<bool> {
        let Some((h, limit)) = block::moving() else {
            self.close();
            return Ok(false);
        };
        // Windows that cannot be maximized have no place at the edges either.
        if !self.ready || unsafe { GetWindowLongW(h, GWL_STYLE) as u32 & WS_MAXIMIZEBOX.0 == 0 } {
            return Ok(true);
        }
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        self.away |= p.y > limit + (12.0 * s) as i32;
        let side = at(p, self.screen, self.ours.0.then_some(limit), self.ours.1);
        let still = |q: POINT| (p.x - q.x).abs() < 5 && (p.y - q.y).abs() < 5;
        self.held = match (side, self.held) {
            (Some(a), Some((b, q, t))) if a == b && (self.away || still(q)) => Some((b, q, t)),
            (Some(a), _) => Some((a, p, now)),
            _ => None,
        };
        let wait = if self.away || side != Some(Side::Top) { HOLD } else { LONG };
        // Once out, it follows the edge until the pointer leaves.
        let on = self.held.filter(|(_, _, t)| self.on.is_some() || now - *t >= wait).map(|h| h.0);
        if on != self.on {
            self.on = on;
            match on {
                Some(side) => self.open(h, side, s)?,
                None => self.show.aim(0.0, 0.0),
            }
        }
        Ok(true)
    }
    fn open(&mut self, h: HWND, side: Side, s: f32) -> Result<()> {
        if self.free != self.surface.area || s != self.surface.s || self.surface.ink.is_none() {
            self.surface.place(self.free, s)?;
        }
        let (a, m) = (self.free, GAP);
        let rel = |r: RECT| [(r.left - a.left) as f32 / s, (r.top - a.top) as f32 / s, width(r) as f32 / s, height(r) as f32 / s];
        // It grows out of the window.
        if self.show.x < 0.05 {
            self.rect = rel(block::frame(h)).map(Spring::at);
        }
        let t = rel(target(side, self.free));
        for (r, to) in self.rect.iter_mut().zip([t[0] + m, t[1] + m, t[2] - 2.0 * m, t[3] - 2.0 * m]) {
            r.aim(to, 0.0);
        }
        self.show.aim(1.0, 0.0);
        // Right below the dragged window.
        for after in [HWND_NOTOPMOST, h] {
            let _ = unsafe { SetWindowPos(self.surface.hwnd, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        }
        Ok(())
    }
    fn close(&mut self) {
        if self.show.to > 0.0 {
            self.show.aim(0.0, 0.0);
        }
    }

    /// The window was let go; the edge it was held at.
    pub fn drop(&mut self) -> Option<Side> {
        self.close();
        (self.ready, self.held) = (false, None);
        self.on.take()
    }
    /// Puts a window in its place. Its visible frame fills the half.
    pub fn put(&self, h: HWND, side: Side) {
        let to = target(side, self.free);
        unsafe {
            if side == Side::Top {
                crate::apps::show(h, SW_MAXIMIZE);
                return;
            }
            let (mut r, f) = (RECT::default(), block::frame(h));
            let _ = GetWindowRect(h, &mut r);
            // The invisible borders reach over the edge.
            let (x, y) = (to.left - (f.left - r.left), to.top - (f.top - r.top));
            let (w, h2) = (width(to) + width(r) - width(f), height(to) + height(r) - height(f));
            let _ = SetWindowPos(h, None, x, y, w, h2, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
    pub fn exclude(&self, on: bool) {
        let _ = unsafe { SetWindowDisplayAffinity(self.surface.hwnd, crate::capture::affinity(on)) };
    }

    /// Advances and draws; true while something moves.
    pub fn step(&mut self, dt: f32, reduced: bool) -> bool {
        let mut moving = false;
        for s in self.rect.iter_mut().chain([&mut self.show]) {
            if reduced {
                moving |= s.x != s.to;
                *s = Spring::at(s.to);
            } else {
                moving |= s.step(dt, 300.0, 30.0, 0.003);
            }
        }
        let on = self.show.to > 0.0 || self.show.x > 0.01;
        if on && (moving || !self.drawn) {
            if let Err(e) = self.draw() {
                crate::log(&format!("edges: {e}"));
                self.surface.ink = None;
                self.show = Spring::at(0.0);
                self.ready = false;
            }
        }
        if on != self.drawn {
            self.drawn = on;
            let _ = unsafe { ShowWindow(self.surface.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
            if !on {
                // As large as the screen, so not kept for nothing.
                self.surface.ink = None;
            }
        }
        moving
    }
    fn draw(&self) -> Result<()> {
        let r = self.rect.map(|s| s.x);
        let a = self.show.x.clamp(0.0, 1.0);
        self.surface.frame(shape(), 0.0, true, |i, _| paint(i, r, a))
    }
}
/// No glass, the windows behind stay as they are, only lighter: the glass lies out of sight.
fn shape() -> Shape {
    Shape { rect: [-900.0, -900.0, 9.0, 9.0], r: 1.0, attached: false, alpha: 1.0, tint: 0.0 }
}
fn paint(i: &Ink, r: [f32; 4], a: f32) {
    i.g.rrect(r, 14.0, WHITE, 0.20 * a);
    i.g.rrect_line([r[0] + 0.75, r[1] + 0.75, r[2] - 1.5, r[3] - 1.5], 13.5, 1.5, WHITE, 0.55 * a);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "shots")]
    #[test]
    fn lets_the_windows_behind_through() {
        use crate::gfx::{Gfx, Target};
        let i = Ink::new(Gfx::new(Target::Offscreen, 200, 100).unwrap(), 1.0);
        let r = [20.0, 20.0, 100.0, 60.0];
        i.g.frame(consts(shape(), 1.0, 0.0, 0.0), false, |_| paint(&i, r, 1.0)).unwrap();
        let px = i.g.read_back().unwrap();
        let alpha = |x: usize, y: usize| px[(y * 200 + x) * 4 + 3];
        assert_eq!((alpha(10, 10), alpha(170, 50)), (0, 0));
        assert!((45..58).contains(&alpha(70, 50)), "{}", alpha(70, 50));
    }

    #[test]
    fn edges_and_their_places() {
        let screen = RECT { left: 0, top: 0, right: 3440, bottom: 1440 };
        let free = RECT { top: 55, bottom: 1357, ..screen };
        let p = |x, y| POINT { x, y };
        // The title is held 12 px under the top of the window.
        assert_eq!(at(p(900, 67), screen, Some(67), true), Some(Side::Top));
        assert_eq!(at(p(900, 90), screen, Some(67), true), None);
        assert_eq!(at(p(900, 67), screen, None, true), None);
        assert_eq!((at(p(0, 67), screen, Some(67), true), at(p(3439, 700), screen, Some(67), true)), (Some(Side::Left), Some(Side::Right)));
        assert_eq!((at(p(0, 700), screen, Some(67), false), at(p(-5, 60), screen, Some(67), true)), (None, None));
        let (l, r) = (target(Side::Left, free), target(Side::Right, free));
        assert!(l.right == r.left && width(l) + width(r) == 3440 && l.bottom == 1357 && target(Side::Top, free) == free);
    }
}
