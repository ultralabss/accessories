//! Software drawing into premultiplied BGRA pictures. They are small, so no graphics device is needed.
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::*}};

pub type Rgb = [u8; 3];

pub struct Pic {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

fn pack(c: Rgb, a: f32) -> u32 {
    let a = a.clamp(0.0, 1.0);
    let k = |v: u8| (v as f32 * a + 0.5) as u32;
    (((a * 255.0 + 0.5) as u32) << 24) | k(c[0]) << 16 | k(c[1]) << 8 | k(c[2])
}
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}
/// Light colours need dark text.
pub fn bright(c: Rgb) -> bool {
    0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32 > 140.0
}

impl Pic {
    pub fn new(w: i32, h: i32) -> Pic {
        let (w, h) = (w.max(1), h.max(1));
        Pic { w, h, px: vec![0; (w * h) as usize] }
    }
    pub fn rgb(&self) -> Vec<Rgb> {
        self.px.iter().map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect()
    }
    /// Left, top, right, bottom.
    pub fn block(&mut self, b: [i32; 4], c: Rgb) {
        for y in b[1].max(0)..b[3].min(self.h) {
            self.px[(y * self.w + b[0].clamp(0, self.w)) as usize..(y * self.w + b[2].clamp(b[0].clamp(0, self.w), self.w)) as usize].fill(pack(c, 1.0));
        }
    }
    /// Unseen, but catches the mouse.
    pub fn catcher(w: i32, h: i32) -> Pic {
        let mut p = Pic::new(w, h);
        p.px.fill(1 << 24);
        p
    }
    pub fn fill(&mut self, c: Rgb) {
        self.px.fill(pack(c, 1.0));
    }
    fn over(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || a <= 0.0 {
            return;
        }
        let d = &mut self.px[(y * self.w + x) as usize];
        let (s, k) = (pack(c, a), 1.0 - a.min(1.0));
        *d = (0..4).fold(0, |o, i| o | (((s >> (8 * i) & 255) as f32 + (*d >> (8 * i) & 255) as f32 * k + 0.5) as u32).min(255) << (8 * i));
    }
    /// Draws where `dist`, the distance to a shape's edge in pixels, is negative.
    fn shape(&mut self, b: [f32; 4], c: Rgb, a: f32, dist: impl Fn(f32, f32) -> f32) {
        for y in b[1].floor() as i32 - 1..=b[3].ceil() as i32 {
            for x in b[0].floor() as i32 - 1..=b[2].ceil() as i32 {
                self.over(x, y, c, (0.5 - dist(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0) * a);
            }
        }
    }
    pub fn dot(&mut self, x: f32, y: f32, r: f32, c: Rgb, a: f32) {
        self.shape([x - r, y - r, x + r, y + r], c, a, |px, py| (px - x).hypot(py - y) - r);
    }
    pub fn line(&mut self, p: [f32; 2], q: [f32; 2], w: f32, c: Rgb, a: f32) {
        let r = w / 2.0;
        let b = [p[0].min(q[0]) - r, p[1].min(q[1]) - r, p[0].max(q[0]) + r, p[1].max(q[1]) + r];
        let d = [q[0] - p[0], q[1] - p[1]];
        self.shape(b, c, a, |x, y| {
            let t = (((x - p[0]) * d[0] + (y - p[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0.0, 1.0);
            (x - p[0] - d[0] * t).hypot(y - p[1] - d[1] * t) - r
        });
    }
    /// Leaves a gap to see the colour underneath, not reaching the edges.
    pub fn clear_columns(&mut self, from: i32, to: i32) {
        for y in 2..self.h - 3 {
            for x in from.max(0)..to.min(self.w) {
                self.px[(y * self.w + x) as usize] = 0;
            }
        }
    }
    /// Cuts the upper corners round, as Windows does with the window under it.
    pub fn round_top(&mut self, r: f32, left: bool, right: bool) {
        let n = r.ceil() as i32;
        for y in 0..n.min(self.h) {
            for i in 0..n.min(self.w) {
                let k = 1.0 - outside(i as f32 + 0.5, y as f32 + 0.5, r);
                for x in [(left, i), (right, self.w - 1 - i)].iter().filter(|s| s.0).map(|s| s.1) {
                    let d = &mut self.px[(y * self.w + x) as usize];
                    *d = (0..4).fold(0, |o, b| o | (((*d >> (8 * b) & 255) as f32 * k + 0.5) as u32) << (8 * b));
                }
            }
        }
    }
    pub fn round(&mut self, r: f32) {
        self.round_top(r, true, true);
        self.px.reverse();
        self.round_top(r, true, true);
        self.px.reverse();
    }
    /// Below row `y`, what lies outside of the upper corners of a window that begins there, and its thin border.
    pub fn join(&mut self, y: i32, r: f32, c: Rgb) {
        for x in 0..self.w {
            for i in 0..self.h - y {
                let a = if i == 0 { 1.0 } else { outside(x.min(self.w - 1 - x) as f32 + 0.5, i as f32 + 0.5, r) };
                self.px[((y + i) * self.w + x) as usize] = pack(c, a);
            }
        }
    }
    /// One line of text, centred at `mid` and shortened to stay between `from` and `to`.
    pub fn text(&mut self, s: &str, size: f32, mid: i32, from: i32, to: i32, c: Rgb, a: f32) {
        let mut t: Vec<u16> = s.encode_utf16().collect();
        if t.is_empty() || to - from < 24 {
            return;
        }
        unsafe {
            let dc = CreateCompatibleDC(None);
            let font = CreateFontW(-(size.round() as i32), 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe UI"));
            let old_font = SelectObject(dc, font.into());
            let mut m = RECT::default();
            DrawTextW(dc, &mut t, &mut m, DT_SINGLELINE | DT_NOPREFIX | DT_CALCRECT);
            let w = (m.right - m.left).min(to - from);
            let left = (mid - w / 2).clamp(from, to - w);
            if let Some((bmp, bits)) = dib(w, self.h) {
                let old = SelectObject(dc, bmp.into());
                SetTextColor(dc, COLORREF(0xffffff));
                SetBkMode(dc, TRANSPARENT);
                let mut r = RECT { left: 0, top: 0, right: w, bottom: self.h };
                DrawTextW(dc, &mut t, &mut r, DT_SINGLELINE | DT_NOPREFIX | DT_VCENTER | DT_END_ELLIPSIS);
                let _ = GdiFlush();
                // White on black, so any channel is the coverage.
                let cover = std::slice::from_raw_parts(bits, (w * self.h) as usize);
                for y in 0..self.h {
                    for x in 0..w {
                        self.over(left + x, y, c, (cover[(y * w + x) as usize] >> 8 & 255) as f32 / 255.0 * a);
                    }
                }
                SelectObject(dc, old);
                let _ = DeleteObject(bmp.into());
            }
            SelectObject(dc, old_font);
            let _ = DeleteObject(font.into());
            let _ = DeleteDC(dc);
        }
    }
}

/// How much of a pixel lies outside a quarter circle of radius `r` in the upper left corner.
pub fn outside(x: f32, y: f32, r: f32) -> f32 {
    if x >= r || y >= r { 0.0 } else { ((r - x).hypot(r - y) - r + 0.5).clamp(0.0, 1.0) }
}

/// What covers one corner of a window: `n` × `n` pixels of the desktop outside the curve.
pub fn corner(n: i32, r: f32, right: bool, bottom: bool, desk: &[Rgb]) -> Pic {
    let mut p = Pic::new(n, n);
    for y in 0..n {
        for x in 0..n {
            let (cx, cy) = (if right { n - 1 - x } else { x }, if bottom { n - 1 - y } else { y });
            let i = (y * n + x) as usize;
            p.px[i] = pack(desk[i], outside(cx as f32 + 0.5, cy as f32 + 0.5, r));
        }
    }
    p
}

/// Colour and strength of glass all over a window. It changes slowly, so it is kept for every 16th pixel, premultiplied.
#[derive(Default)]
pub struct Sheet {
    w: usize,
    px: Vec<[f32; 4]>,
}
const STEP: usize = 16;

impl Sheet {
    /// `tint` gives a colour and how strong it is, for a place in the window.
    pub fn new(size: (i32, i32), s: f32, tint: impl Fn(f32, f32) -> ([f32; 3], f32)) -> Sheet {
        let (w, h) = (size.0.max(1) as usize / STEP + 2, size.1.max(1) as usize / STEP + 2);
        let px = (0..w * h).map(|i| {
            let (x, y) = ((i % w * STEP) as f32, (i / w * STEP) as f32);
            let (c, a) = tint(x, y);
            // White light from the upper left on top.
            let light = 0.05 * (-y / s / 70.0).exp() + 0.04 * (1.0 - x / size.0 as f32 - y / size.1 as f32).max(0.0);
            let k = |v: f32| light + a * v * (1.0 - light);
            [k(c[0]), k(c[1]), k(c[2]), k(1.0)]
        });
        Sheet { w, px: px.collect() }
    }
    fn at(&self, x: i32, y: i32) -> [f32; 4] {
        let (x, y) = (x.max(0) as usize, y.max(0) as usize);
        let i = (y / STEP * self.w + x / STEP).min(self.px.len() - self.w - 2);
        let (u, v) = ((x % STEP) as f32 / STEP as f32, (y % STEP) as f32 / STEP as f32);
        let p = &self.px;
        std::array::from_fn(|k| (p[i][k] * (1.0 - u) + p[i + 1][k] * u) * (1.0 - v) + (p[i + self.w][k] * (1.0 - u) + p[i + self.w + 1][k] * u) * v)
    }
    pub fn over(&self, x: i32, y: i32, c: Rgb) -> Rgb {
        if self.px.is_empty() {
            return c;
        }
        let g = self.at(x, y);
        std::array::from_fn(|i| (g[i] * 255.0 + c[i] as f32 * (1.0 - g[3])).round() as u8)
    }
    /// Takes the glass off a pixel again.
    pub fn without(&self, x: i32, y: i32, c: Rgb) -> Rgb {
        if self.px.is_empty() {
            return c;
        }
        let g = self.at(x, y);
        std::array::from_fn(|i| ((c[i] as f32 - g[i] * 255.0) / (1.0 - g[3])).round().clamp(0.0, 255.0) as u8)
    }
}

/// The picture of the glass with a thin bright line on its edge, strongest at the upper left and the
/// lower right, and a soft glow inside. `dots` are the middles of our buttons, which stay clear.
pub fn glass(sheet: &Sheet, size: (i32, i32), r: f32, s: f32, dots: &[(f32, f32)]) -> Pic {
    let mut p = Pic::new(size.0, size.1);
    let (w, h) = (size.0 as f32, size.1 as f32);
    let band = (16.0 * s) as i32;
    // Keeps slow changes of colour from showing steps.
    const NOISE: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    let width = p.w as usize;
    let line = |y: i32, row: &mut [u32]| {
        for x0 in (0..size.0).step_by(STEP) {
            let (a, b) = (sheet.at(x0, y), sheet.at(x0 + STEP as i32, y));
            let end = (x0 + STEP as i32).min(size.0);
            let noise = &NOISE[(y & 3) as usize];
            if x0 >= band && y >= band && end <= size.0 - band && y < size.1 - band {
                // Most of the window, so in whole numbers.
                let k = |v: f32| (v * 255.0 * 65536.0) as u32;
                let mut c: [u32; 4] = std::array::from_fn(|i| k(a[i]));
                let step: [u32; 4] = std::array::from_fn(|i| k(b[i]).wrapping_sub(c[i]).cast_signed().div_euclid(STEP as i32) as u32);
                for (i, d) in row[x0 as usize..end as usize].iter_mut().enumerate() {
                    let n = (noise[i & 3] as u32) << 12 | 1 << 11;
                    let v = c.map(|v| (v + n) >> 16);
                    *d = v[3] << 24 | v[0] << 16 | v[1] << 8 | v[2];
                    c = std::array::from_fn(|i| c[i].wrapping_add(step[i]));
                }
                continue;
            }
            for x in x0..end {
                let t = (x - x0) as f32 / STEP as f32;
                let mut c: [f32; 4] = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t);
                if x < band || y < band || x >= size.0 - band || y >= size.1 - band {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    // How deep inside the rounded rectangle.
                    let (qx, qy) = ((px - w / 2.0).abs() - w / 2.0 + r, (py - h / 2.0).abs() - h / 2.0 + r);
                    let d = r - qx.max(0.0).hypot(qy.max(0.0)) - qx.max(qy).min(0.0);
                    let inside = d.clamp(0.0, 1.0);
                    let d = d.max(0.0) / s;
                    let light = 0.5 + 0.5 * (1.0 - px / w - py / h).clamp(-1.0, 1.0).abs();
                    let e = (0.5 * (1.0 - (d - 0.9).max(0.0)).clamp(0.0, 1.0) + 0.12 * (-d / 3.5).exp()) * light;
                    c = c.map(|v| (e + v * (1.0 - e)) * inside);
                }
                let n = (noise[(x & 3) as usize] as f32 + 0.5) / 16.0;
                let k = |v: f32| ((v * 255.0 + n) as u32).min(255);
                row[x as usize] = k(c[3]) << 24 | k(c[0]) << 16 | k(c[1]) << 8 | k(c[2]);
            }
        }
    };
    // A maximized window has millions of pixels.
    let part = (size.1 as usize / 4 + 1).max(64);
    std::thread::scope(|t| {
        for (i, rows) in p.px.chunks_mut(width * part).enumerate() {
            let line = &line;
            t.spawn(move || rows.chunks_mut(width).enumerate().for_each(|(y, row)| line((i * part + y) as i32, row)));
        }
    });
    let q = 6.0 * s;
    for &(mx, my) in dots {
        for y in ((my - q - 1.0) as i32).max(0)..((my + q + 2.0) as i32).min(p.h) {
            for x in ((mx - q - 1.0) as i32).max(0)..((mx + q + 2.0) as i32).min(p.w) {
                let k = ((x as f32 + 0.5 - mx).hypot(y as f32 + 0.5 - my) - q + 0.5).clamp(0.0, 1.0);
                let d = &mut p.px[(y * p.w + x) as usize];
                *d = (0..4).fold(0, |o, i| o | (((*d >> (8 * i) & 255) as f32 * k) as u32) << (8 * i));
            }
        }
    }
    p
}

/// A top-down 32 bit picture GDI can draw into.
pub fn dib(w: i32, h: i32) -> Option<(HBITMAP, *mut u32)> {
    let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut bits = std::ptr::null_mut();
    let b = unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
    Some((b, bits as *mut u32))
}

/// A picture of a part of the screen.
pub fn screen_picture(x: i32, y: i32, w: i32, h: i32) -> Option<Pic> {
    unsafe {
        let (bmp, bits) = dib(w, h)?;
        let from = GetDC(None);
        let dc = CreateCompatibleDC(Some(from));
        let old = SelectObject(dc, bmp.into());
        let ok = BitBlt(dc, 0, 0, w, h, Some(from), x, y, SRCCOPY).is_ok();
        let _ = GdiFlush();
        let px = ok.then(|| std::slice::from_raw_parts(bits, (w * h) as usize).iter().map(|p| p | 0xff << 24).collect());
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        ReleaseDC(None, from);
        let _ = DeleteObject(bmp.into());
        px.map(|px| Pic { w, h, px })
    }
}
pub fn screen(x: i32, y: i32, w: i32, h: i32) -> Option<Vec<Rgb>> {
    screen_picture(x, y, w, h).map(|p| p.rgb())
}

/// The colour most pixels are close to; a symbol or letter in between does not count.
pub fn main_colour(px: &[Rgb]) -> Option<Rgb> {
    let mut v = px.to_vec();
    v.sort_by_key(|c| c.iter().map(|x| *x as u32).sum::<u32>());
    v.get(v.len() / 2).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_comes_off_again() {
        let size = (300, 200);
        let sheet = Sheet::new(size, 1.0, |x, _| ([0.3, 0.4, 1.0], 0.1 + x / 3000.0));
        let p = glass(&sheet, size, 8.0, 1.0, &[(250.0, 60.0)]);
        assert_eq!((p.px[0], p.px[60 * 300 + 250]), (0, 0));
        let g = p.px[(100 * 300 + 170) as usize];
        // Colours never exceed the coverage, and white text stays light.
        assert!((0..3).all(|i| g >> (8 * i) & 255 <= g >> 24));
        let over = |c: u8| -> Rgb { [16, 8, 0].map(|i| ((g >> i & 255) as f32 + c as f32 * (1.0 - (g >> 24) as f32 / 255.0)).round() as u8) };
        assert!(over(255).iter().all(|c| *c > 200));
        let back = sheet.without(170, 100, over(32));
        assert!(back.iter().all(|c| c.abs_diff(32) <= 1), "{back:?}");
    }

    #[test]
    fn corners_cover_only_the_outside() {
        let desk = vec![[10, 20, 30]; 144];
        let p = corner(12, 12.0, false, false, &desk);
        assert_eq!(p.px[0], 0xff0a141e);
        assert_eq!(p.px[143], 0);
        // The lower right one is the same, turned.
        let q = corner(12, 12.0, true, true, &desk);
        assert!(p.px.iter().eq(q.px.iter().rev()));
    }

    #[test]
    fn colour_of_a_bar_with_a_symbol() {
        let mut px = vec![[32, 32, 32]; 20];
        px.extend([[255, 255, 255]; 6]);
        px.extend([[0, 0, 0]; 3]);
        assert_eq!(main_colour(&px), Some([32, 32, 32]));
        assert_eq!(main_colour(&[]), None);
    }
}
