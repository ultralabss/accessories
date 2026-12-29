//! What the desktop looks like behind a corner.
use crate::{paint::{self, Rgb}, probe};
use std::collections::HashMap;
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Imaging::*,
        System::Com::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

/// The wallpaper of one monitor, much smaller than it is.
struct Small {
    screen: RECT,
    w: i32,
    h: i32,
    px: Vec<Rgb>,
}

#[derive(Default)]
pub struct Wall(HashMap<(i32, i32), Option<Small>>);

fn desktop_at(x: i32, y: i32) -> bool {
    unsafe {
        let h = GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT);
        matches!(probe::class(h).as_str(), "Progman" | "WorkerW" | "#32769")
    }
}

impl Wall {
    pub fn forget(&mut self) {
        self.0.clear();
    }

    fn file(&mut self, screen: RECT) -> &Option<Small> {
        self.0.entry((screen.left, screen.top)).or_insert_with(|| load(screen).map_err(|e| crate::log(&format!("wallpaper: {e}"))).ok())
    }
    pub fn tint(&mut self, screen: RECT) -> Tint {
        self.file(screen).as_ref().map_or_else(|| Small { screen, w: 1, h: 1, px: vec![[128; 3]] }.tint(), |s| s.tint())
    }

    /// `n` × `n` pixels for a corner at `x`, `y`. Beside a strip kept free for the bar or the dock
    /// the desktop itself is in sight, and what is seen there is continued into the corner. That
    /// suits any wallpaper, moving ones too. Elsewhere there is nothing to compare it with, so the
    /// wallpaper file is close enough.
    pub fn corner(&mut self, x: i32, y: i32, n: i32, right: bool, bottom: bool, screen: RECT) -> Vec<Rgb> {
        let row = if bottom { y + n + 1 } else { y - 2 };
        let col = if right { x + n + 1 } else { x - 2 };
        let at = |v: Vec<Rgb>, across: bool| (0..n * n).map(|i| v[(if across { i % n } else { i / n }) as usize]).collect();
        if row > screen.top && row < screen.bottom - 1 && desktop_at(x, row) && desktop_at(x + n - 1, row) {
            if let Some(v) = paint::screen(x, row, n, 1) {
                return at(v, true);
            }
        }
        if col > screen.left && col < screen.right - 1 && desktop_at(col, y) && desktop_at(col, y + n - 1) {
            if let Some(v) = paint::screen(col, y, 1, n) {
                return at(v, false);
            }
        }
        let s = self.file(screen);
        (0..n * n).map(|i| s.as_ref().map_or([0; 3], |s| s.at(x + i % n, y + i / n))).collect()
    }
}

/// The wallpaper of a monitor so blurred that only its light is left.
pub struct Tint {
    screen: RECT,
    /// 0 to 1, `GRID` across and down.
    px: Vec<[f32; 3]>,
    /// The brightest place.
    top: f32,
}
const GRID: (i32, i32) = (12, 8);

fn light(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2])
}

impl Tint {
    /// Colour at full brightness and how strong the glass is there.
    pub fn at(&self, x: f32, y: f32) -> ([f32; 3], f32) {
        let (sw, sh) = ((self.screen.right - self.screen.left) as f32, (self.screen.bottom - self.screen.top) as f32);
        let u = ((x - self.screen.left as f32) / sw * GRID.0 as f32 - 0.5).clamp(0.0, GRID.0 as f32 - 1.001);
        let v = ((y - self.screen.top as f32) / sh * GRID.1 as f32 - 0.5).clamp(0.0, GRID.1 as f32 - 1.001);
        let (i, fu, fv) = ((v as i32 * GRID.0 + u as i32) as usize, u.fract(), v.fract());
        let (p, n) = (&self.px, GRID.0 as usize);
        let c: [f32; 3] = std::array::from_fn(|k| (p[i][k] * (1.0 - fu) + p[i + 1][k] * fu) * (1.0 - fv) + (p[i + n][k] * (1.0 - fu) + p[i + n + 1][k] * fu) * fv);
        let top = light(c).max(0.004);
        // Dark wallpapers have colour too; it only has to be brought up.
        let vivid = c.map(|v| (1.0 - (1.0 - v / top) * 1.25).clamp(0.0, 1.0));
        let colour = 1.0 - vivid[0].min(vivid[1]).min(vivid[2]);
        (vivid, (0.10 + 0.14 * colour) * (0.6 + 0.4 * (top / self.top).min(1.0)))
    }
}

impl Small {
    fn tint(&self) -> Tint {
        let n = (GRID.0 * GRID.1) as usize;
        let mut sum = vec![([0f32; 3], 0f32); n];
        for i in 0..self.w.max(GRID.0) * self.h.max(GRID.1) {
            let (w, h) = (self.w.max(GRID.0), self.h.max(GRID.1));
            let (x, y) = (i % w, i / w);
            let c = self.px[(y * self.h / h * self.w + x * self.w / w) as usize];
            let s = &mut sum[(y * GRID.1 / h * GRID.0 + x * GRID.0 / w) as usize];
            (0..3).for_each(|k| s.0[k] += c[k] as f32 / 255.0);
            s.1 += 1.0;
        }
        let mut px: Vec<_> = sum.iter().map(|(c, n)| c.map(|v| v / n)).collect();
        for _ in 0..3 {
            let old = px.clone();
            for (i, p) in (0..).zip(px.iter_mut()) {
                let near = |dx: i32, dy: i32| old[((i / GRID.0 + dy).clamp(0, GRID.1 - 1) * GRID.0 + (i % GRID.0 + dx).clamp(0, GRID.0 - 1)) as usize];
                *p = std::array::from_fn(|k| (-1..2).flat_map(|y| (-1..2).map(move |x| (x, y))).map(|(x, y)| near(x, y)[k]).sum::<f32>() / 9.0);
            }
        }
        Tint { screen: self.screen, top: px.iter().map(|c| light(*c)).fold(0.004, f32::max), px }
    }

    fn at(&self, x: i32, y: i32) -> Rgb {
        let (sw, sh) = (self.screen.right - self.screen.left, self.screen.bottom - self.screen.top);
        let u = ((x - self.screen.left) * self.w / sw.max(1)).clamp(0, self.w - 1);
        let v = ((y - self.screen.top) * self.h / sh.max(1)).clamp(0, self.h - 1);
        self.px[(v * self.w + u) as usize]
    }
}

/// Part of the picture seen on a monitor: left, top, width, height.
fn seen(pic: (f32, f32), screen: (f32, f32), pos: DESKTOP_WALLPAPER_POSITION) -> [f32; 4] {
    let k = match pos {
        DWPOS_FILL | DWPOS_SPAN => (screen.0 / pic.0).max(screen.1 / pic.1),
        DWPOS_FIT => (screen.0 / pic.0).min(screen.1 / pic.1),
        DWPOS_CENTER | DWPOS_TILE => 1.0,
        _ => return [0.0, 0.0, pic.0, pic.1],
    };
    let (w, h) = (screen.0 / k, screen.1 / k);
    if pos == DWPOS_TILE { [0.0, 0.0, w, h] } else { [(pic.0 - w) / 2.0, (pic.1 - h) / 2.0, w, h] }
}

fn load(screen: RECT) -> Result<Small> {
    unsafe {
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let back = d.GetBackgroundColor()?.0.to_le_bytes();
        let back = [back[0], back[1], back[2]];
        let mut file = String::new();
        for i in 0..d.GetMonitorDevicePathCount()? {
            let id = d.GetMonitorDevicePathAt(i)?;
            if d.GetMonitorRECT(PCWSTR(id.0)).is_ok_and(|r| r == screen) {
                let p = d.GetWallpaper(PCWSTR(id.0))?;
                file = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as _));
            }
            CoTaskMemFree(Some(id.0 as _));
        }
        if file.is_empty() {
            return Ok(Small { screen, w: 1, h: 1, px: vec![back] });
        }
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let pic = f.CreateDecoderFromFilename(&HSTRING::from(file), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut iw, mut ih) = (0, 0);
        pic.GetSize(&mut iw, &mut ih)?;
        let (w, h) = ((iw / 8).clamp(1, 480), (ih / 8).clamp(1, 480));
        let small = f.CreateBitmapScaler()?;
        small.Initialize(&pic, w, h, WICBitmapInterpolationModeFant)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&small, &GUID_WICPixelFormat32bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut b = vec![0u8; (w * h * 4) as usize];
        c.CopyPixels(std::ptr::null(), w * 4, &mut b)?;
        let [l, t, vw, vh] = seen((iw as f32, ih as f32), ((screen.right - screen.left) as f32, (screen.bottom - screen.top) as f32), d.GetPosition()?);
        let (ow, oh) = (256, 144);
        let px = (0..ow * oh).map(|i| {
            let x = ((l + vw * ((i % ow) as f32 + 0.5) / ow as f32) * w as f32 / iw as f32).floor() as i32;
            let y = ((t + vh * ((i / ow) as f32 + 0.5) / oh as f32) * h as f32 / ih as f32).floor() as i32;
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                return back;
            }
            let p = ((y * w as i32 + x) * 4) as usize;
            [b[p + 2], b[p + 1], b[p]]
        });
        Ok(Small { screen, w: ow, h: oh, px: px.collect() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dark_blue_wallpaper_gives_blue_glass() {
        let t = Small { screen: RECT { left: 0, top: 0, right: 3440, bottom: 1440 }, w: 2, h: 1, px: vec![[4, 6, 20], [20, 30, 100]] }.tint();
        let ((c, a), (_, b)) = (t.at(100.0, 700.0), t.at(3400.0, 700.0));
        assert!(c[2] > 0.99 && c[0] < 0.2 && a > 0.1 && b > a, "{c:?} {a} {b}");
    }

    #[test]
    fn wide_monitor_cuts_top_and_bottom() {
        let r = seen((3840.0, 2160.0), (3440.0, 1440.0), DWPOS_FILL);
        assert!((r[2] - 3840.0).abs() < 0.1 && r[0].abs() < 0.1 && (r[3] - 1607.4).abs() < 0.1 && r[1] > 200.0);
        // Fitted, there is background at the sides.
        assert!(seen((3840.0, 2160.0), (3440.0, 1440.0), DWPOS_FIT)[0] < 0.0);
    }
}
