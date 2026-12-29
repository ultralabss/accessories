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
        let s = self.0.entry((screen.left, screen.top)).or_insert_with(|| load(screen).map_err(|e| crate::log(&format!("wallpaper: {e}"))).ok());
        (0..n * n).map(|i| s.as_ref().map_or([0; 3], |s| s.at(x + i % n, y + i / n))).collect()
    }
}

impl Small {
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
    fn wide_monitor_cuts_top_and_bottom() {
        let r = seen((3840.0, 2160.0), (3440.0, 1440.0), DWPOS_FILL);
        assert!((r[2] - 3840.0).abs() < 0.1 && r[0].abs() < 0.1 && (r[3] - 1607.4).abs() < 0.1 && r[1] > 200.0);
        // Fitted, there is background at the sides.
        assert!(seen((3840.0, 2160.0), (3440.0, 1440.0), DWPOS_FIT)[0] < 0.0);
    }
}
