//! The newest downloads, spread out from their place in the dock along a curve.
use crate::{draw::*, icons, stack::*, surface::*};
use windows::{
    core::*,
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
};
use windows_numerics::Matrix3x2;

/// Distance between two files, and the size of their pictures.
const STEP: f32 = 58.0;
const ICON: f32 = 44.0;
/// How far the curve leans over at its longest, and how far the last row is turned.
const LEAN: f32 = 122.0;
const TURN: f32 = 0.27;
const PILL: f32 = 25.0;
/// Room for the names on the left, and for the lean on the right.
const LEFT: f32 = 430.0;
const RIGHT: f32 = 200.0;
/// Between the dock and the middle of the first file.
const FOOT: f32 = 34.0;

struct Row {
    /// None for the one that opens the folder.
    file: Option<File>,
    text: String,
    /// Width of the name.
    wide: f32,
    /// 0 in the dock .. 1 at its place
    out: Spring,
    hot: Spring,
}

pub struct Fan {
    pub surface: Surface,
    pub input: HWND,
    rows: Vec<Row>,
    folder: std::path::PathBuf,
    open: bool,
    /// Where its file lies in the dock, in this window.
    from: (f32, f32),
    /// From the middle of that file to the edge of the dock.
    reach: f32,
    pub pointer: (f32, f32),
    shown: bool,
}

/// Place and turn of row `n`, seen from the first one; `n` may lie between two. A short fan leans
/// less, but it is the same curve.
fn place(n: f32) -> (f32, f32, f32) {
    let k = (n / (MOST as f32)).max(0.0);
    (LEAN * k.powf(1.6), -STEP * n, TURN * k)
}
/// How many files fit above the dock in `high` dips.
fn fits(high: f32) -> usize {
    ((high - FOOT - ICON) / STEP).max(1.0) as usize
}
fn turned(a: f32, at: (f32, f32), k: f32, s: f32) -> Matrix3x2 {
    let (c, n) = (a.cos() * k, a.sin() * k);
    Matrix3x2 { M11: c * s, M12: n * s, M21: -n * s, M22: c * s, M31: at.0 * s, M32: at.1 * s }
}

impl Fan {
    pub fn new(hwnd: HWND, input: HWND) -> Fan {
        Fan { surface: Surface::new(hwnd), input, rows: vec![], folder: Default::default(), open: false, from: (0.0, 0.0), reach: 0.0, pointer: (-999.0, 0.0), shown: false }
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn visible(&self) -> bool {
        self.rows.iter().any(|r| r.out.x > 0.004)
    }

    /// Makes the window for the files above the point `at` of the screen (pixels, the middle of the
    /// icon in the dock), `reach` dips above which the dock ends. Done while the pointer is still on
    /// its way, as the graphics take a moment. Returns how many files fit.
    pub fn prepare(&mut self, stack: &Stack, at: (i32, i32), reach: f32, screen: RECT, s: f32) -> Result<usize> {
        let px = |d: f32| (d * s).round() as i32;
        let high = (at.1 - screen.top) as f32 / s - reach - 60.0;
        let n = stack.files.len().min(fits(high).saturating_sub(1)).max(1);
        let area = RECT { left: at.0 - px(LEFT), top: at.1 - px(reach + FOOT + n as f32 * STEP + 70.0), right: at.0 + px(RIGHT), bottom: screen.bottom };
        self.surface.place(area, s)?;
        self.surface.plain();
        self.from = (LEFT, (at.1 - area.top) as f32 / s);
        self.reach = reach;
        Ok(n)
    }
    /// Opens it.
    pub fn open(&mut self, stack: &Stack, at: (i32, i32), reach: f32, screen: RECT, s: f32, sk: bool) -> Result<()> {
        let n = self.prepare(stack, at, reach, screen, s)?;
        let area = self.surface.area;
        let Some(ink) = &self.surface.ink else { return Ok(()) };
        let more = stack.count.saturating_sub(n.min(stack.files.len()));
        let last = self::more(more, sk);
        let files = stack.files.iter().take(n).map(|f| (Some(f.clone()), f.name.clone())).chain([(None, last)]);
        self.rows = files.map(|(file, text)| Row { wide: ink.g.text_width(&text, 13.0, 500).min(LEFT - 90.0), file, text, out: Spring::at(0.0), hot: Spring::at(0.0) }).collect();
        self.folder = stack.folder.clone();
        self.open = true;
        self.pointer = (-999.0, 0.0);
        self.surface.dirty = true;
        self.shown = true;
        unsafe {
            SetWindowPos(self.input, Some(HWND_TOPMOST), area.left, area.top, width(area), at.1 - (reach * s).round() as i32 - area.top, SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
            SetWindowPos(self.surface.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
        }
        Ok(())
    }
    pub fn close(&mut self) {
        if std::mem::take(&mut self.open) {
            let _ = unsafe { ShowWindow(self.input, SW_HIDE) };
        }
    }

    /// Middle, turn and size of a row now.
    fn at(&self, n: usize) -> (f32, f32, f32, f32) {
        let p = self.rows[n].out.x;
        let (x, y, a) = place(n as f32 * p);
        let foot = self.reach + FOOT;
        // From the middle of the icon in the dock, first up and then along the curve.
        (self.from.0 + x, self.from.1 - foot * p.min(1.0) + y, a * p.min(1.0), 0.55 + 0.45 * p)
    }
    /// The file, or none for the folder, below a point.
    pub fn hit(&self) -> Option<usize> {
        if !self.open {
            return None;
        }
        (0..self.rows.len()).find(|n| {
            let (x, y, a, _) = self.at(*n);
            let (dx, dy) = (self.pointer.0 - x, self.pointer.1 - y);
            let (u, v) = (dx * a.cos() + dy * a.sin(), dy * a.cos() - dx * a.sin());
            let left = -ICON / 2.0 - 10.0 - self.rows[*n].wide - 26.0;
            u <= ICON / 2.0 + 4.0 && (u >= -ICON / 2.0 - 10.0 && v.abs() <= ICON / 2.0 + 4.0 || u >= left && v.abs() <= PILL / 2.0 + 4.0)
        })
    }
    /// What a click there opens.
    pub fn choose(&mut self) -> Option<std::path::PathBuf> {
        let n = self.hit();
        let to = n.map(|n| self.rows[n].file.as_ref().map_or_else(|| self.folder.clone(), |f| f.path.clone()));
        self.close();
        to
    }

    /// All leave the dock together and stay in their order, the far ones a little slower; true while something moves.
    pub fn step(&mut self, dt: f32, reduced: bool) -> bool {
        let (hot, open) = (self.hit(), self.open);
        let mut moving = false;
        for (n, r) in self.rows.iter_mut().enumerate() {
            r.out.to = open as u8 as f32;
            r.hot.to = (hot == Some(n)) as u8 as f32;
            if reduced {
                moving |= r.out.x != r.out.to || r.hot.x != r.hot.to;
                (r.out, r.hot) = (Spring::at(r.out.to), Spring::at(r.hot.to));
            } else {
                let k = if open { 230.0 - 7.0 * n as f32 } else { 420.0 };
                moving |= r.out.step(dt, k, if open { 24.0 } else { 40.0 }, 0.002);
                moving |= r.hot.step(dt, 420.0, 38.0, 0.01);
            }
        }
        if !open && !moving && self.shown {
            self.shown = false;
            self.rows.clear();
            let _ = unsafe { ShowWindow(self.surface.hwnd, SW_HIDE) };
        }
        moving
    }

    pub fn draw(&self, icons_: &std::collections::HashMap<String, crate::apps::Pixels>, glass: f32, sync: bool) -> Result<()> {
        let none = Shape { rect: [-900.0, -900.0, 2.0, 2.0], alpha: 1.0, ..Default::default() };
        self.surface.frame(none, glass, sync, |i, _| {
            let old = &i.g.d2d;
            for (n, r) in self.rows.iter().enumerate().rev() {
                let p = r.out.x;
                if p < 0.01 {
                    continue;
                }
                let (x, y, a, k) = self.at(n);
                unsafe { old.SetTransform(&turned(a, (x, y), k * (1.0 + 0.05 * r.hot.x), self.surface.s)) };
                let see = (p * 3.0).min(1.0);
                // The names come once the files are nearly there.
                let name = ((p - 0.55) / 0.45).clamp(0.0, 1.0);
                let half = ICON / 2.0;
                match &r.file {
                    Some(f) => match icons_.get(&key(&f.path)).and_then(|px| self.surface.bitmap(&key(&f.path), 0, px).map(|b| (b, px))) {
                        Some((b, px)) => {
                            let k = (ICON / px.0 as f32).min(ICON / px.1 as f32);
                            let (w, h) = (px.0 as f32 * k, px.1 as f32 * k);
                            let t = [-w / 2.0, -h / 2.0, w, h];
                            if photo(&f.path) {
                                i.g.rrect([t[0] - 0.5, t[1] + 1.0, t[2] + 1.0, t[3] + 1.0], 5.0, [0.0; 3], 0.28 * see);
                                i.cover(&b, t, 4.5, see);
                            } else {
                                i.picture(&b, t, see);
                            }
                        }
                        None => i.g.rrect([-half + 5.0, -half, ICON - 10.0, ICON], 6.0, WHITE, 0.16 * see),
                    },
                    None => {
                        i.g.rrect([-half, -half, ICON, ICON], half, [0.10, 0.10, 0.11], 0.86 * see);
                        i.g.rrect_line([-half, -half, ICON, ICON], half, 1.0, WHITE, 0.18 * see);
                        // Drawn upright, as icons do not turn.
                        unsafe { old.SetTransform(&turned(0.0, (x, y), k * (1.0 + 0.05 * r.hot.x), self.surface.s)) };
                        i.icon(icons::FORWARD, (0.0, -1.0), 23.0, 2.0, WHITE, 0.8 * see);
                        unsafe { old.SetTransform(&turned(a, (x, y), k * (1.0 + 0.05 * r.hot.x), self.surface.s)) };
                    }
                }
                let w = r.wide + 24.0;
                let t = [-half - 9.0 - w + 10.0 * (1.0 - name), -PILL / 2.0, w, PILL];
                let lit = 0.12 + 0.10 * r.hot.x;
                i.g.rrect(t, PILL / 2.0, [lit, lit, lit + 0.012], 0.88 * name);
                i.g.rrect_line(t, PILL / 2.0, 0.8, WHITE, (0.18 + 0.14 * r.hot.x) * name);
                i.g.text(&r.text, [t[0] + 12.0, t[1], r.wide + 1.0, PILL], 13.0, 500, -1, WHITE, 0.95 * name);
            }
        })
    }
}

/// The entry that opens the folder.
pub fn more(count: usize, sk: bool) -> String {
    match (count, sk) {
        (0, true) => "Otvoriť v Súboroch".to_string(),
        (0, false) => "Open in Files".to_string(),
        (m, true) => format!("Ešte {m} v Súboroch"),
        (m, false) => format!("{m} more in Files"),
    }
}
/// The name under which the loader of icons knows the picture of a file.
pub fn key(p: &std::path::Path) -> String {
    format!("file:{}", p.display())
}
/// Files whose picture is their content.
pub fn photo(p: &std::path::Path) -> bool {
    crate::apps::pictured(&p.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_leans_more_and_more() {
        let l: Vec<_> = (0..=MOST).map(|n| place(n as f32)).collect();
        assert_eq!(l[0], (0.0, 0.0, 0.0));
        assert!((l[MOST].0 - LEAN).abs() < 0.1);
        assert!(l.windows(3).all(|w| w[2].0 - w[1].0 > w[1].0 - w[0].0 && w[1].1 < w[0].1 && w[2].2 > w[1].2));
        assert_eq!((fits(20.0), fits(900.0)), (1, 14));
    }
}
