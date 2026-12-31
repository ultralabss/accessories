//! Small pictures of windows for the previews, shown until Windows' live ones are there.
//!
//! They are taken as soon as the pointer rests on an icon, so they are ready before the preview
//! opens, and kept until the window closes. A window is only asked to paint itself
//! (`PrintWindow`), on a thread of its own because it may take its time.
use std::{
    collections::HashMap,
    sync::{
        mpsc::{channel, Sender},
        Arc, Mutex,
    },
};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    Storage::Xps::*,
    UI::WindowsAndMessaging::*,
};

pub type Pixels = (u32, u32, Vec<u8>);
#[derive(Clone)]
pub struct Peek {
    /// None while there is only a stand-in from the icon.
    pub sharp: Option<Pixels>,
    /// The same tiny and blurred.
    pub dim: Pixels,
    /// Changes with every new picture.
    pub rev: u32,
    used: u64,
}
/// Pictures taken but not yet fetched: window, sharp and dim.
pub type Slot = Arc<Mutex<Vec<(isize, Pixels, Pixels)>>>;

/// The latest picture of each window.
#[derive(Default)]
pub struct Peeks {
    all: HashMap<isize, Peek>,
    time: u64,
}
/// More windows than anyone looks through; one picture is about 200 kB.
const MOST: usize = 24;
impl Peeks {
    pub fn get(&self, h: isize) -> Option<&Peek> {
        self.all.get(&h)
    }
    pub fn put(&mut self, h: isize, sharp: Option<Pixels>, dim: Pixels) {
        self.time += 1;
        let old = self.all.get_mut(&h);
        if let Some(o) = old {
            o.used = self.time;
            if o.sharp == sharp {
                return;
            }
        }
        let rev = self.all.get(&h).map_or(0, |o| o.rev + 1);
        self.all.insert(h, Peek { sharp, dim, rev, used: self.time });
        if self.all.len() > MOST {
            let last = self.all.iter().min_by_key(|p| p.1.used).map(|p| *p.0);
            last.map(|h| self.all.remove(&h));
        }
    }
    pub fn retain(&mut self, f: impl Fn(isize) -> bool) {
        self.all.retain(|h, _| f(*h));
    }
}

/// What stands in for a window nobody has a picture of: its icon, blurred until only the
/// colours are left.
pub fn wash((w, h, px): &Pixels) -> Pixels {
    let mut sum = [0u32; 4];
    px.chunks(4).for_each(|p| (0..4).for_each(|k| sum[k] += p[k] as u32));
    // Premultiplied, so this is the colour of what can be seen.
    let mean: [f32; 3] = std::array::from_fn(|k| sum[k] as f32 / sum[3].max(1) as f32 * 255.0);
    let full: Vec<u8> = px
        .chunks(4)
        .flat_map(|p| {
            let c = |k: usize| ((p[k] as f32 + mean[k] * (255 - p[3]) as f32 / 255.0) * 0.8).min(255.0) as u8;
            [c(0), c(1), c(2), 255]
        })
        .collect();
    let (w, h, d) = dim(&(*w, *h, full));
    dim_more(w, h, d)
}
fn dim_more(w: u32, h: u32, mut d: Vec<u8>) -> Pixels {
    for _ in 0..3 {
        d = dim(&(w, h, d)).2;
    }
    (w, h, d)
}

/// Halves until it is small, then softens; drawn large it is a blur.
fn dim((w, h, px): &Pixels) -> Pixels {
    let (w, h) = (*w as usize, *h as usize);
    let (tw, th) = (24.min(w), (24 * h / w.max(1)).clamp(1, h));
    let mut out = vec![0f32; tw * th * 3];
    for y in 0..th {
        for x in 0..tw {
            let (x0, x1) = (x * w / tw, ((x + 1) * w / tw).max(x * w / tw + 1));
            let (y0, y1) = (y * h / th, ((y + 1) * h / th).max(y * h / th + 1));
            for k in 0..3 {
                let sum: f32 = (y0..y1).flat_map(|v| (x0..x1).map(move |u| (u, v))).map(|(u, v)| px[(v * w + u) * 4 + k] as f32).sum();
                out[(y * tw + x) * 3 + k] = sum / ((x1 - x0) * (y1 - y0)) as f32;
            }
        }
    }
    let at = |v: &[f32], x: i32, y: i32, k: usize| v[(y.clamp(0, th as i32 - 1) as usize * tw + x.clamp(0, tw as i32 - 1) as usize) * 3 + k];
    let soft: Vec<u8> = (0..(tw * th) as i32)
        .flat_map(|i| {
            let (x, y) = (i % tw as i32, i / tw as i32);
            let c = |k| (-1..=1).flat_map(|v| (-1..=1).map(move |u| (u, v))).map(|(u, v)| at(&out, x + u, y + v, k)).sum::<f32>() / 9.0;
            [c(0) as u8, c(1) as u8, c(2) as u8, 255]
        })
        .collect();
    (tw as u32, th as u32, soft)
}

fn take(h: HWND, high: i32) -> Option<Pixels> {
    unsafe {
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || IsHungAppWindow(h).as_bool() {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(h, &mut r).ok()?;
        // Without the invisible borders.
        let f = crate::block::frame(h);
        let (w, hh, fw, fh) = (r.right - r.left, r.bottom - r.top, f.right - f.left, f.bottom - f.top);
        if w <= 0 || hh <= 0 || fw <= 0 || fh <= 0 {
            return None;
        }
        let tw = (high * fw / fh).clamp(1, high * 4);
        let screen = GetDC(None);
        let (a, b) = (CreateCompatibleDC(Some(screen)), CreateCompatibleDC(Some(screen)));
        let big = CreateCompatibleBitmap(screen, w, hh);
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: tw, biHeight: -high, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let small = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0);
        ReleaseDC(None, screen);
        let mut out = None;
        if let Ok(small) = small {
            let (oa, ob) = (SelectObject(a, big.into()), SelectObject(b, small.into()));
            if PrintWindow(h, a, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool() {
                SetStretchBltMode(b, HALFTONE);
                let _ = StretchBlt(b, 0, 0, tw, high, Some(a), f.left - r.left, f.top - r.top, fw, fh, SRCCOPY);
                let _ = GdiFlush();
                let mut px = std::slice::from_raw_parts(bits as *const u8, (tw * high * 4) as usize).to_vec();
                // Programs that cannot paint themselves leave it black.
                let any = px.chunks(4).any(|p| p[..3].iter().any(|v| *v > 8));
                px.chunks_mut(4).for_each(|p| p[3] = 255);
                out = any.then_some((tw as u32, high as u32, px));
            }
            SelectObject(a, oa);
            SelectObject(b, ob);
            let _ = DeleteObject(small.into());
        }
        let _ = DeleteObject(big.into());
        let _ = DeleteDC(a);
        let _ = DeleteDC(b);
        out
    }
}

/// The app lock keeps this window closed (`../lock`), so nothing of it is shown.
pub fn locked(h: isize) -> bool {
    !unsafe { GetPropW(HWND(h as _), windows::core::w!("UltraLocked")) }.is_invalid()
}
/// Programs whose windows are never asked for a picture.
pub fn hands_off(exe: &str) -> bool {
    let e = exe.to_lowercase();
    [r"\riot games\", "vanguard", "valorant"].iter().any(|s| e.contains(s))
}

/// Wants windows and the height of their pictures in px.
pub fn start(owner: HWND, msg: u32, slot: Slot) -> Sender<(Vec<isize>, i32)> {
    let (tx, rx) = channel::<(Vec<isize>, i32)>();
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        while let Ok(mut c) = rx.recv() {
            // The pointer may have passed several icons meanwhile.
            while let Ok(x) = rx.try_recv() {
                c = x;
            }
            for h in c.0 {
                let Some(sharp) = take(HWND(h as _), c.1) else { continue };
                let dim = dim(&sharp);
                slot.lock().unwrap().push((h, sharp, dim));
                let _ = unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0)) };
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_and_soft() {
        // Left black, right white.
        let px: Vec<u8> = (0..100 * 200).flat_map(|i| if i % 200 < 100 { [0, 0, 0, 255] } else { [255; 4] }).collect();
        let (w, h, d) = dim(&(200, 100, px));
        assert_eq!((w, h), (24, 12));
        let v: Vec<u8> = (0..24).map(|x| d[(5 * 24 + x) * 4]).collect();
        assert!(v[0] == 0 && v[23] == 255 && v[11] > 50 && v[12] < 200 && v[11] < v[12], "{v:?}");
        // Very flat windows must not end up empty.
        assert_eq!(dim(&(300, 2, vec![9; 2400])).1, 1);
        let w = wash(&(64, 64, vec![100; 64 * 64 * 4]));
        assert_eq!((w.0, w.1, w.2.len()), (24, 24, 24 * 24 * 4));
    }

    #[test]
    fn takes_a_picture_of_a_window() {
        use windows::core::w;
        extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe {
                if m == WM_ERASEBKGND {
                    let mut r = RECT::default();
                    let _ = GetClientRect(h, &mut r);
                    let b = CreateSolidBrush(COLORREF(0x0000ff));
                    FillRect(HDC(w.0 as _), &r, b);
                    let _ = DeleteObject(b.into());
                    return LRESULT(1);
                }
                DefWindowProcW(h, m, w, l)
            }
        }
        unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("PeekTest"), ..Default::default() });
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("PeekTest"), None, WS_POPUP | WS_VISIBLE, 0, 0, 320, 160, None, None, None, None).unwrap();
            let (w, t, px) = take(h, 40).unwrap();
            assert_eq!((w, t, &px[(20 * 80 + 40) * 4..][..4]), (80, 40, &[0, 0, 255, 255][..]));
            let _ = DestroyWindow(h);
        }
    }

    #[test]
    fn the_longest_unseen_goes_first() {
        let mut p = Peeks::default();
        let one = |v| (1, 1, vec![v; 4]);
        for h in 0..MOST as isize {
            p.put(h, None, one(0));
        }
        p.put(0, Some(one(1)), one(0));
        assert_eq!(p.get(0).unwrap().rev, 1);
        p.put(0, Some(one(1)), one(0));
        assert_eq!(p.get(0).unwrap().rev, 1, "the same picture is no new one");
        p.put(99, None, one(0));
        assert!(p.get(1).is_none() && p.get(0).is_some() && p.get(99).is_some());
    }
}
