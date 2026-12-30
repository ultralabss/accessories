//! How a pinned picture looks: round corners, a soft shadow, and three buttons while the pointer
//! is over it. Pixels are blue, green, red and alpha, already multiplied by it, as Windows wants
//! them for a window that lets others shine through.
use crate::pick::At;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Button {
    Edit,
    Copy,
    Close,
}
pub const BUTTONS: [Button; 3] = [Button::Edit, Button::Copy, Button::Close];
/// Room around the picture for the shadow, in dips.
pub const MARGIN: f32 = 22.0;
const ROUND: f32 = 10.0;
const SIDE: f32 = 28.0;

/// Lines of the icons on a 24 x 24 grid.
fn lines(b: Button) -> &'static [[f32; 4]] {
    match b {
        Button::Close => &[[7.0, 7.0, 17.0, 17.0], [17.0, 7.0, 7.0, 17.0]],
        Button::Copy => &[[9.5, 9.5, 19.0, 9.5], [19.0, 9.5, 19.0, 19.0], [19.0, 19.0, 9.5, 19.0], [9.5, 19.0, 9.5, 9.5], [15.0, 5.5, 5.5, 5.5], [5.5, 5.5, 5.5, 15.0]],
        Button::Edit => &[[5.0, 19.0, 6.0, 14.8], [6.0, 14.8, 15.6, 5.2], [15.6, 5.2, 18.8, 8.4], [18.8, 8.4, 9.2, 18.0], [9.2, 18.0, 5.0, 19.0]],
    }
}
fn tick() -> &'static [[f32; 4]] {
    &[[6.5, 12.5, 10.5, 16.5], [10.5, 16.5, 17.5, 8.0]]
}

/// Sizes in pixels for a picture of `w` x `h` on a monitor with `s` pixels in a dip.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Card {
    pub w: i32,
    pub h: i32,
    pub s: f32,
}
impl Card {
    pub fn margin(&self) -> i32 {
        (MARGIN * self.s).round() as i32
    }
    /// The whole window.
    pub fn size(&self) -> (i32, i32) {
        (self.w + 2 * self.margin(), self.h + 2 * self.margin())
    }
    /// The middle of a button; none where the picture is too small for it.
    pub fn button(&self, b: Button) -> Option<(f32, f32)> {
        let step = (SIDE + 6.0) * self.s;
        let n = BUTTONS.iter().rev().position(|x| *x == b).unwrap() as f32;
        let m = self.margin() as f32;
        let (x, y) = (m + self.w as f32 - (7.0 + SIDE / 2.0) * self.s - n * step, m + (7.0 + SIDE / 2.0) * self.s);
        (x - m >= (4.0 + SIDE / 2.0) * self.s && self.h as f32 >= (SIDE + 10.0) * self.s).then_some((x, y))
    }
    pub fn at(&self, (x, y): At) -> Option<Button> {
        BUTTONS.into_iter().find(|b| self.button(*b).is_some_and(|c| (x as f32 + 0.5 - c.0).hypot(y as f32 + 0.5 - c.1) <= (SIDE / 2.0 + 2.0) * self.s))
    }
    pub fn on(&self, (x, y): At) -> bool {
        let m = self.margin();
        x >= m && y >= m && x < m + self.w && y < m + self.h
    }

    /// The picture with its corners and shadow. `px` has the size of the picture.
    pub fn base(&self, px: &[u8]) -> Vec<u8> {
        let (tw, th) = self.size();
        let (m, s) = (self.margin(), self.s);
        let r = (ROUND * s).min(self.w.min(self.h) as f32 / 4.0);
        let mut out = vec![0u8; (tw * th * 4) as usize];
        let (hw, hh) = (self.w as f32 / 2.0, self.h as f32 / 2.0);
        let edge = |x: f32, y: f32| {
            let (qx, qy) = ((x - m as f32 - hw).abs() - hw + r, (y - m as f32 - hh).abs() - hh + r);
            qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
        };
        let near = r.ceil() as i32 + 1;
        for y in 0..th {
            let row = (y * tw * 4) as usize;
            let inside = y >= m && y < m + self.h;
            // Rows in the middle are copied; only their ends are worked out.
            let whole = if y >= m + near && y < m + self.h - near && self.w > 2 * near { m + near..m + self.w - near } else { 0..0 };
            if !whole.is_empty() {
                let (o, i, n) = (row + whole.start as usize * 4, (((y - m) * self.w + near) * 4) as usize, whole.len() * 4);
                out[o..o + n].copy_from_slice(&px[i..i + n]);
                out[o..o + n].chunks_exact_mut(4).for_each(|p| p[3] = 255);
            }
            for x in 0..tw {
                if whole.contains(&x) {
                    continue;
                }
                let (u, v) = (x as f32 + 0.5, y as f32 + 0.5);
                let d = edge(u, v);
                let dark = 0.36 * (1.0 - (edge(u, v - 4.0 * s) + 3.0 * s) / ((MARGIN - 3.0) * s)).clamp(0.0, 1.0).powi(2);
                let a = if inside && x >= m && x < m + self.w { (0.5 - d).clamp(0.0, 1.0) } else { 0.0 };
                // A hairline, so that a white picture on white has an end.
                let line = (0.16 * (1.0 - (d - 0.5).abs()).clamp(0.0, 1.0)).max(dark * (1.0 - a));
                let o = row + x as usize * 4;
                if a > 0.0 {
                    let i = (((y - m) * self.w + x - m) * 4) as usize;
                    (0..3).for_each(|k| out[o + k] = (px[i + k] as f32 * a) as u8);
                }
                out[o + 3] = ((a + line * (1.0 - a)) * 255.0) as u8;
            }
        }
        out
    }

    /// Draws the buttons over it: how much they are there, the one under the pointer, and whether
    /// the copy has just been made.
    pub fn buttons(&self, px: &mut [u8], show: f32, hot: Option<Button>, copied: bool) {
        if show <= 0.01 {
            return;
        }
        let (tw, th) = self.size();
        let s = self.s;
        for b in BUTTONS {
            let Some((cx, cy)) = self.button(b) else { continue };
            let k = 0.8 + 0.2 * show;
            let r = SIDE / 2.0 * s * k;
            let n = r.ceil() as i32 + 2;
            let icon = if b == Button::Copy && copied { tick() } else { lines(b) };
            let g = 16.0 / 24.0 * s * k;
            let back = if hot == Some(b) { 0.34 } else { 0.13 };
            for y in (cy as i32 - n).max(0)..(cy as i32 + n).min(th) {
                for x in (cx as i32 - n).max(0)..(cx as i32 + n).min(tw) {
                    let (u, v) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                    let d = u.hypot(v) - r;
                    let a = (0.5 - d).clamp(0.0, 1.0) * 0.82 * show;
                    if a <= 0.0 {
                        continue;
                    }
                    let (gx, gy) = (u / g + 12.0, v / g + 12.0);
                    let far = icon.iter().map(|l| away((gx, gy), *l)).fold(f32::MAX, f32::min) * g;
                    let ink = (0.8 * s - far + 0.5).clamp(0.0, 1.0);
                    // Light along the rim, as on our glass.
                    let rim = 0.3 * (1.0 - (d + 0.8 * s).abs() / s).clamp(0.0, 1.0);
                    let c = (back + rim).min(1.0) * (1.0 - ink) + ink;
                    let o = ((y * tw + x) * 4) as usize;
                    let a = a + (1.0 - a) * ink * show * (a > 0.0) as u8 as f32;
                    (0..3).for_each(|k| px[o + k] = (px[o + k] as f32 * (1.0 - a) + c * 255.0 * a) as u8);
                    px[o + 3] = (px[o + 3] as f32 * (1.0 - a) + 255.0 * a) as u8;
                }
            }
        }
    }
}
fn away(p: (f32, f32), [a, b, c, d]: [f32; 4]) -> f32 {
    let (x, y) = (c - a, d - b);
    let t = (((p.0 - a) * x + (p.1 - b) * y) / (x * x + y * y)).clamp(0.0, 1.0);
    (p.0 - a - t * x).hypot(p.1 - b - t * y)
}

/// The size at which a picture appears: as it is, or smaller where it would take most of the monitor.
pub fn first((w, h): (i32, i32), room: (i32, i32)) -> f32 {
    (room.0 as f32 * 0.6 / w as f32).min(room.1 as f32 * 0.6 / h as f32).min(1.0)
}
/// Sizes the wheel may reach: neither lost nor larger than a texture may be.
pub fn limits((w, h): (i32, i32), s: f32) -> (f32, f32) {
    let (short, long) = (w.min(h) as f32, w.max(h) as f32);
    let most = (6000.0 / long).min(4.0);
    ((40.0 * s / short).min(1.0).min(most), most)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_is_whole_with_round_corners() {
        let c = Card { w: 200, h: 120, s: 1.0 };
        let px: Vec<u8> = (0..200 * 120).flat_map(|i| [(i % 200) as u8, (i / 200) as u8, 90, 0]).collect();
        let out = c.base(&px);
        let (tw, th) = c.size();
        assert_eq!((tw, th, out.len()), (244, 164, 244 * 164 * 4));
        let at = |x: i32, y: i32| <[u8; 4]>::try_from(&out[((y * tw + x) * 4) as usize..][..4]).unwrap();
        for (x, y) in [(40, 40), (22, 80), (221, 80), (100, 22), (100, 141), (31, 31)] {
            assert_eq!(at(x, y), [(x - 22) as u8, (y - 22) as u8, 90, 255], "{x} {y}");
        }
        // The corner is only shadow; the window ends in nothing.
        assert!(at(22, 22)[..3] == [0, 0, 0] && at(22, 22)[3] < 120);
        assert!((0..tw).all(|x| at(x, 0)[3] == 0) && (0..th).all(|y| at(0, y)[3] < 3));
        // Never more colour than there is alpha.
        assert!(out.chunks_exact(4).all(|p| p[..3].iter().all(|v| *v <= p[3])));
    }

    #[test]
    fn buttons_are_where_they_are_drawn() {
        let c = Card { w: 200, h: 120, s: 1.5 };
        let mut out = c.base(&vec![0; 200 * 120 * 4]);
        let old = out.clone();
        c.buttons(&mut out, 1.0, None, false);
        for b in BUTTONS {
            let (x, y) = c.button(b).unwrap();
            let at = (x as i32, y as i32);
            assert_eq!(c.at(at), Some(b));
            assert!(c.on(at));
        }
        for (n, p) in out.chunks_exact(4).enumerate() {
            let at = (n as i32 % c.size().0, n as i32 / c.size().0);
            assert!(p == &old[n * 4..n * 4 + 4] || c.at(at).is_some(), "{at:?}");
            assert!(p[..3].iter().all(|v| *v <= p[3]));
        }
        assert_eq!(c.at((60, 100)), None);
        // A small picture keeps the cross only.
        let c = Card { w: 60, h: 50, s: 1.0 };
        assert!(c.button(Button::Close).is_some() && c.button(Button::Edit).is_none());
    }

    #[test]
    fn sizes() {
        assert_eq!(first((400, 300), (1920, 1080)), 1.0);
        assert!((first((3840, 2160), (1920, 1080)) - 0.3).abs() < 1e-6);
        let (a, b) = limits((1000, 500), 1.0);
        assert!((a - 0.08).abs() < 1e-6 && b == 4.0);
        assert_eq!(limits((20, 10), 1.0), (1.0, 4.0));
    }
}
