//! A still picture lying over part of a monitor, which lets every click through, and what it
//! takes to make one: pixels of the screen, and the same out of focus. The window belongs to the
//! thread that makes it, which has to `pump` while it is there.
use std::ffi::c_void;
use windows::{
    core::*,
    Win32::{Foundation::*, Graphics::Gdi::*, Storage::Xps::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*},
};

/// Left out of the glass of the dock, as if it was not there. The island (`../island`) does not hide for
/// windows below one that is visible, so nothing else may have this name.
pub const UNSEEN: PCWSTR = w!("UltraBarStill");
/// Holds the picture of a window that is away, beside all monitors.
pub const KEPT: PCWSTR = w!("UltraBarKept");
/// Seen through the glass like any other window.
pub const SEEN: PCWSTR = w!("UltraReveal");

pub fn register_classes() -> Result<()> {
    for name in [UNSEEN, KEPT, SEEN] {
        unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(crate::plainproc), hInstance: GetModuleHandleW(None)?.into(), lpszClassName: name, hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() });
        }
    }
    Ok(())
}

/// Answers what others ask the windows of this thread.
pub fn pump() {
    let mut m = MSG::default();
    while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
        unsafe { DispatchMessageW(&m) };
    }
}

fn size(r: RECT) -> (usize, usize) {
    ((r.right - r.left).max(1) as usize, (r.bottom - r.top).max(1) as usize)
}

/// A bitmap in memory with its pixels, four bytes each, top row first.
struct Sheet {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    px: *mut u8,
    len: usize,
}
impl Sheet {
    fn new(r: RECT) -> Result<Sheet> {
        let (w, h) = size(r);
        unsafe {
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut px: *mut c_void = std::ptr::null_mut();
            match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut px, None, 0) {
                Ok(bmp) => Ok(Sheet { dc, bmp, old: SelectObject(dc, bmp.into()), px: px as _, len: w * h * 4 }),
                Err(e) => {
                    let _ = DeleteDC(dc);
                    Err(e)
                }
            }
        }
    }
    fn px(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.px, self.len) }
    }
}
impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// What the screen shows there now.
pub fn grab(r: RECT) -> Result<Vec<u8>> {
    let mut s = Sheet::new(r)?;
    unsafe {
        let screen = GetDC(None);
        let done = BitBlt(s.dc, 0, 0, r.right - r.left, r.bottom - r.top, Some(screen), r.left, r.top, SRCCOPY);
        ReleaseDC(None, screen);
        done?;
        let _ = GdiFlush();
    }
    Ok(s.px().to_vec())
}

/// That part of `px`, `w` wide, which counts from the corner of the picture and lies inside of it.
pub fn part(px: &[u8], w: usize, r: RECT) -> Vec<u8> {
    let (rw, rh) = size(r);
    let mut out = Vec::with_capacity(rw * rh * 4);
    for y in r.top as usize..r.top as usize + rh {
        let at = (y * w + r.left as usize) * 4;
        out.extend_from_slice(&px[at..at + rw * 4]);
    }
    out.chunks_exact_mut(4).for_each(|p| p[3] = 255);
    out
}
/// What a window shows in that part of the screen, also behind others. It paints itself, which may
/// take a while, so never on the main thread.
pub fn window(h: HWND, r: RECT) -> Option<Vec<u8>> {
    let mut all = RECT::default();
    unsafe {
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || IsHungAppWindow(h).as_bool() {
            return None;
        }
        GetWindowRect(h, &mut all).ok()?;
        if r.left < all.left || r.top < all.top || r.right > all.right || r.bottom > all.bottom || r.right <= r.left || r.bottom <= r.top {
            return None;
        }
        let mut s = Sheet::new(all).ok()?;
        // 2: with what programs draw by the graphics card.
        if !PrintWindow(h, s.dc, PRINT_WINDOW_FLAGS(2)).as_bool() {
            return None;
        }
        let _ = GdiFlush();
        let w = size(all).0;
        Some(part(s.px(), w, RECT { left: r.left - all.left, top: r.top - all.top, right: r.right - all.left, bottom: r.bottom - all.top }))
    }
}
/// How much there is to see: 0 if everything has one colour.
pub fn detail(px: &[u8], w: usize) -> f32 {
    const N: usize = 96;
    let h = px.len() / 4 / w.max(1);
    let at: Vec<f32> = (0..N * N)
        .filter_map(|i| px.get(((i / N * 2 + 1) * h / (2 * N) * w + (i % N * 2 + 1) * w / (2 * N)) * 4..)?.get(..3))
        .map(|p| p[0] as f32 * 0.11 + p[1] as f32 * 0.59 + p[2] as f32 * 0.3)
        .collect();
    let mean = at.iter().sum::<f32>() / at.len().max(1) as f32;
    at.iter().map(|v| (v - mean).abs()).sum::<f32>() / at.len().max(1) as f32
}
/// Half as wide and high.
pub fn half(px: &[u8], w: usize) -> (Vec<u8>, usize) {
    let (h, hw) = (px.len() / 4 / w, w / 2);
    let mut out = Vec::with_capacity(px.len() / 4);
    for y in 0..h / 2 {
        let (a, b) = (&px[y * 2 * w * 4..], &px[(y * 2 + 1) * w * 4..]);
        for x in 0..hw {
            let i = x * 8;
            out.extend((0..4).map(|c| ((a[i + c] as u32 + a[i + 4 + c] as u32 + b[i + c] as u32 + b[i + 4 + c] as u32) / 4) as u8));
        }
    }
    (out, hw)
}

/// Makes everything solid inside of the rectangles and clear outside. They count from the
/// corner of the picture.
pub fn cut(px: &mut [u8], w: usize, keep: &[RECT]) {
    for (y, row) in px.chunks_exact_mut(w * 4).enumerate() {
        let y = y as i32;
        let mut here: Vec<(usize, usize)> = keep.iter().filter(|r| y >= r.top && y < r.bottom).map(|r| (r.left.clamp(0, w as i32) as usize, r.right.clamp(0, w as i32) as usize)).collect();
        here.sort_unstable();
        // Whole stretches at once: this is done for the whole screen.
        let mut done = 0;
        for (a, b) in here {
            let a = a.max(done);
            row[done * 4..a * 4].fill(0);
            if b > a {
                row[a * 4..b * 4].chunks_exact_mut(4).for_each(|p| p[3] = 255);
            }
            done = b.max(a);
        }
        row[done * 4..].fill(0);
    }
}

/// How many pixels become one before it is softened.
const COARSE: usize = 8;
/// Out of focus and darker. What lies in `holes` takes the colours around it, so our own dock
/// leaves no smear of itself.
pub fn soften(px: &[u8], w: usize, h: usize, holes: &[RECT], light: f32) -> Vec<u8> {
    let (sw, sh) = (w.div_ceil(COARSE), h.div_ceil(COARSE));
    let mut small = vec![[0f32; 3]; sw * sh];
    // Places with a colour of their own; the others take that of the nearest one.
    let (mut known, mut order) = (vec![false; sw * sh], Vec::with_capacity(sw * sh));
    for sy in 0..sh {
        for sx in 0..sw {
            let (x0, y0) = (sx * COARSE, sy * COARSE);
            let (x1, y1) = ((x0 + COARSE).min(w), (y0 + COARSE).min(h));
            let hit = holes.iter().any(|r| r.left < x1 as i32 && r.right > x0 as i32 && r.top < y1 as i32 && r.bottom > y0 as i32);
            if !hit {
                known[sy * sw + sx] = true;
                order.push(sy * sw + sx);
            }
            let mut sum = [0u32; 3];
            let mut n = 0;
            for y in (y0..y1).step_by(2) {
                for p in px[(y * w + x0) * 4..(y * w + x1) * 4].chunks_exact(8) {
                    (0..3).for_each(|c| sum[c] += p[c] as u32);
                    n += 1;
                }
            }
            small[sy * sw + sx] = sum.map(|s| s as f32 / n.max(1) as f32 * light);
        }
    }
    let mut n = 0;
    while let Some(&i) = order.get(n) {
        n += 1;
        let (x, y) = (i % sw, i / sw);
        for (there, j) in [(y > 0, i.wrapping_sub(sw)), (y + 1 < sh, i + sw), (x > 0, i.wrapping_sub(1)), (x + 1 < sw, i + 1)] {
            if there && !known[j] {
                known[j] = true;
                small[j] = small[i];
                order.push(j);
            }
        }
    }
    let mut next = small.clone();
    for _ in 0..3 {
        run(&small, &mut next, sw, sh, 1, sw);
        run(&next, &mut small, sh, sw, sw, 1);
    }
    let along = |n: usize, most: usize| {
        let at = ((n as f32 + 0.5) / COARSE as f32 - 0.5).clamp(0.0, (most - 1) as f32);
        let a = at as usize;
        (a, (a + 1).min(most - 1), at - a as f32)
    };
    let cols: Vec<_> = (0..w).map(|x| along(x, sw)).collect();
    let mut out = vec![255u8; w * h * 4];
    let mut line = vec![[0f32; 3]; sw];
    for (y, row) in out.chunks_exact_mut(w * 4).enumerate() {
        let (a, b, t) = along(y, sh);
        for (x, l) in line.iter_mut().enumerate() {
            let (p, q) = (small[a * sw + x], small[b * sw + x]);
            (0..3).for_each(|c| l[c] = p[c] + (q[c] - p[c]) * t);
        }
        for (p, (a, b, t)) in row.chunks_exact_mut(4).zip(&cols) {
            (0..3).for_each(|c| p[c] = (line[*a][c] + (line[*b][c] - line[*a][c]) * t + 0.5) as u8);
        }
    }
    out
}
/// Mean of the neighbours along lines of `n`, `lines` of them, `step` apart and `skip` between lines.
fn run(from: &[[f32; 3]], to: &mut [[f32; 3]], n: usize, lines: usize, step: usize, skip: usize) {
    const R: usize = 3;
    for l in 0..lines {
        let at = |i: isize| l * skip + i.clamp(0, n as isize - 1) as usize * step;
        let mut sum = [0f64; 3];
        for i in -(R as isize)..=R as isize {
            (0..3).for_each(|c| sum[c] += from[at(i)][c] as f64);
        }
        for i in 0..n as isize {
            to[at(i)] = sum.map(|s| (s / (2 * R + 1) as f64) as f32);
            (0..3).for_each(|c| sum[c] += from[at(i + R as isize + 1)][c] as f64 - from[at(i - R as isize)][c] as f64);
        }
    }
}

pub struct Still {
    pub h: HWND,
    strength: u8,
}
impl Still {
    /// The pixels are ready for see-through ones (colours never above the last byte).
    /// Still hidden, and at strength 0.
    pub fn new(r: RECT, px: &[u8], class: PCWSTR) -> Result<Still> {
        let mut s = Sheet::new(r)?;
        if s.len != px.len() {
            return Err(E_INVALIDARG.into());
        }
        s.px().copy_from_slice(px);
        unsafe {
            let inst = GetModuleHandleW(None)?;
            let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, None, WS_POPUP, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, Some(inst.into()), None)?;
            // Dropping it cleans up from here on.
            let still = Still { h, strength: 0 };
            let (at, from) = (POINT { x: r.left, y: r.top }, POINT::default());
            let size = SIZE { cx: r.right - r.left, cy: r.bottom - r.top };
            UpdateLayeredWindow(h, None, Some(&at), Some(&size), Some(s.dc), Some(&from), COLORREF(0), Some(&blend(0)), ULW_ALPHA)?;
            Ok(still)
        }
    }
    /// Shows it right below that window.
    pub fn show(&self, under: HWND) {
        let _ = unsafe { SetWindowPos(self.h, Some(under), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
    }
    /// 0 clear to 1 as it is.
    pub fn strength(&mut self, v: f32) {
        let v = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        if v != self.strength {
            self.strength = v;
            let _ = unsafe { UpdateLayeredWindow(self.h, None, None, None, None, None, COLORREF(0), Some(&blend(v)), ULW_ALPHA) };
        }
    }
}
impl Drop for Still {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.h) };
    }
}
fn blend(v: u8) -> BLENDFUNCTION {
    BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: v, AlphaFormat: AC_SRC_ALPHA as u8 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_windows_are_covered() {
        let mut px = vec![200u8; 10 * 4 * 4];
        cut(&mut px, 10, &[RECT { left: -5, top: 1, right: 3, bottom: 9 }]);
        let at = |x: usize, y: usize| &px[(y * 10 + x) * 4..][..4];
        assert_eq!((at(0, 1), at(2, 3)), (&[200, 200, 200, 255][..], &[200, 200, 200, 255][..]));
        assert_eq!((at(0, 0), at(3, 1)), (&[0; 4][..], &[0; 4][..]));
        // One over the other, one inside of another, one beside the picture.
        let mut px = vec![9u8; 10 * 4];
        cut(&mut px, 10, &[(5, 7), (1, 4), (2, 3), (3, 6), (12, 15)].map(|(a, b)| RECT { left: a, top: 0, right: b, bottom: 1 }));
        assert_eq!(px.chunks(4).map(|p| p[3]).collect::<Vec<_>>(), [0, 255, 255, 255, 255, 255, 255, 0, 0, 0]);
    }

    #[test]
    fn an_empty_window_is_told_from_a_painted_one() {
        let (w, h) = (300, 200);
        let mut px = [30, 30, 30, 255].repeat(w * h);
        assert!(detail(&px, w) < 0.01);
        // Text on a third of it.
        (0..w * h).filter(|i| i / w < 70 && i % 5 < 2).for_each(|i| px[i * 4..i * 4 + 3].fill(230));
        assert!(detail(&px, w) > 5.0);
        let (small, sw) = half(&px, w);
        assert_eq!((sw, small.len()), (150, 150 * 100 * 4));
        let p = part(&px, w, RECT { left: 5, top: 69, right: 8, bottom: 71 });
        assert_eq!((p.len(), p[0], p[8], p[12]), (3 * 2 * 4, 230, 30, 30));
    }

    #[test]
    fn our_own_windows_leave_no_smear() {
        // Grey, with a white dock at the bottom.
        let (w, h) = (403, 301);
        let mut px = vec![100u8; w * h * 4];
        px[w * 160 * 4..].fill(255);
        let dock = RECT { left: 0, top: 160, right: w as i32, bottom: h as i32 };
        let out = soften(&px, w, h, &[dock], 1.0);
        assert!(out.chunks_exact(4).all(|p| (99..=101).contains(&p[0]) && p[3] == 255));
        // Without that it does, and all of it a hole still gives a picture.
        assert!(soften(&px, w, h, &[], 1.0)[w * 150 * 4] > 120);
        assert!(soften(&px, w, h, &[RECT { left: 0, top: 0, right: 999, bottom: 999 }], 0.5)[0] > 45);
    }

    #[test]
    fn an_edge_becomes_soft() {
        let (w, h) = (640, 80);
        let mut px = vec![0u8; w * h * 4];
        px.chunks_exact_mut(4).enumerate().filter(|(i, _)| i % w >= 320).for_each(|(_, p)| p.fill(255));
        let out = soften(&px, w, h, &[], 1.0);
        let row: Vec<i32> = (0..w).map(|x| out[(40 * w + x) * 4] as i32).collect();
        assert!(row[100] < 3 && row[540] > 252 && (110..145).contains(&row[320]));
        assert!(row.windows(2).all(|p| (0..=4).contains(&(p[1] - p[0]))));
    }

    #[test]
    fn a_still_fades_in_and_lets_clicks_through() {
        register_classes().unwrap();
        let r = RECT { left: 300, top: 200, right: 500, bottom: 320 };
        let mut s = Still::new(r, &[40, 90, 200, 255].repeat(200 * 120), UNSEEN).unwrap();
        s.show(HWND_TOPMOST);
        for v in [0.5, 1.0] {
            s.strength(v);
            assert!(unsafe { UpdateLayeredWindow(s.h, None, None, None, None, None, COLORREF(0), Some(&blend((v * 255.0) as u8)), ULW_ALPHA) }.is_ok());
        }
        pump();
        assert!(unsafe { WindowFromPoint(POINT { x: 400, y: 260 }) } != s.h);
        assert!(Still::new(r, &[0; 8], UNSEEN).is_err());
        // A picture for the eye, when asked for: raw pixels of the size in the second one.
        if let (Ok(p), Ok(size)) = (std::env::var("ULTRA_TEST_SOFT"), std::env::var("ULTRA_TEST_SIZE")) {
            let (w, h) = size.split_once('x').map(|(w, h)| (w.parse::<usize>().unwrap(), h.parse::<usize>().unwrap())).unwrap();
            let px = std::fs::read(&p).unwrap();
            let t = std::time::Instant::now();
            let out = soften(&px, w, h, &[RECT { left: 0, top: h as i32 - 90, right: w as i32, bottom: h as i32 }], 0.72);
            println!("{:?}", t.elapsed());
            std::fs::write(format!("{p}.out"), out).unwrap();
        }
    }
}
