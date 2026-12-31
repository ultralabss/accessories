//! The wallpaper as it is seen on a monitor, for the glass. Loaded on a thread and kept only as
//! long as something moves; at rest every widget has its finished picture.
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Gdi::*, Imaging::*},
        System::Com::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

pub struct Picture {
    screen: RECT,
    w: usize,
    h: usize,
    /// BGRA.
    px: Vec<u8>,
}
impl Picture {
    /// All of the screen as it is now, with `patch` lying at `at`; that may be empty.
    pub fn screen(at: RECT, patch: &[u8]) -> Option<Picture> {
        let n = |i| unsafe { GetSystemMetrics(i) };
        let (l, t, w, h) = (n(SM_XVIRTUALSCREEN), n(SM_YVIRTUALSCREEN), n(SM_CXVIRTUALSCREEN), n(SM_CYVIRTUALSCREEN));
        let screen = RECT { left: l, top: t, right: l + w, bottom: t + h };
        let mut px = crate::layer::screen(screen)?;
        let wide = (at.right - at.left) as usize * 4;
        let (from, to) = (at.left.max(l), at.right.min(l + w));
        if from < to && !patch.is_empty() {
            for (row, y) in patch.chunks_exact(wide).zip(at.top..at.bottom).filter(|r| r.1 >= t && r.1 < t + h) {
                let o = ((y - t) * w + from - l) as usize * 4;
                let n = (to - from) as usize * 4;
                let i = (from - at.left) as usize * 4;
                px[o..o + n].copy_from_slice(&row[i..i + n]);
            }
        }
        Some(Picture { screen, w: w as usize, h: h as usize, px })
    }
    /// `w` × `h` pixels from a place on the screen. Past the edge its last pixels go on.
    pub fn cut(&self, x: i32, y: i32, w: i32, h: i32) -> Vec<u8> {
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for r in y..y + h {
            let row = (r - self.screen.top).clamp(0, self.h as i32 - 1) as usize * self.w;
            for c in x..x + w {
                let i = (row + (c - self.screen.left).clamp(0, self.w as i32 - 1) as usize) * 4;
                out.extend_from_slice(&self.px[i..i + 4]);
            }
        }
        out
    }
}

/// How the picture lies: the part of it seen on the monitor (left, top, width, height in its own
/// pixels). It may reach past its edges, where the background colour is.
fn seen(pic: (f32, f32), screen: RECT, all: RECT, pos: DESKTOP_WALLPAPER_POSITION) -> [f32; 4] {
    let size = |r: RECT| ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let (s, t) = (size(screen), if pos == DWPOS_SPAN { size(all) } else { size(screen) });
    let k = match pos {
        DWPOS_FILL | DWPOS_SPAN => (t.0 / pic.0).max(t.1 / pic.1),
        DWPOS_FIT => (t.0 / pic.0).min(t.1 / pic.1),
        DWPOS_CENTER | DWPOS_TILE => 1.0,
        _ => return [0.0, 0.0, pic.0, pic.1],
    };
    let at = if pos == DWPOS_SPAN { ((screen.left - all.left) as f32, (screen.top - all.top) as f32) } else { (0.0, 0.0) };
    let mid = if pos == DWPOS_TILE { (0.0, 0.0) } else { ((pic.0 * k - t.0) / 2.0, (pic.1 * k - t.1) / 2.0) };
    [(at.0 + mid.0) / k, (at.1 + mid.1) / k, s.0 / k, s.1 / k]
}

struct Source {
    file: String,
    back: COLORREF,
    pos: DESKTOP_WALLPAPER_POSITION,
}
fn find(screen: RECT) -> Result<Source> {
    unsafe {
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let mut file = String::new();
        for i in 0..d.GetMonitorDevicePathCount()? {
            let id = d.GetMonitorDevicePathAt(i)?;
            if d.GetMonitorRECT(PCWSTR(id.0)).is_ok_and(|r| r == screen) {
                if let Ok(p) = d.GetWallpaper(PCWSTR(id.0)) {
                    file = p.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(p.0 as _));
                }
            }
            CoTaskMemFree(Some(id.0 as _));
        }
        Ok(Source { file, back: d.GetBackgroundColor()?, pos: d.GetPosition()? })
    }
}
/// The older way, where the shell does not answer.
fn find_old() -> Source {
    let mut b = [0u16; 520];
    let _ = unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, b.len() as u32, Some(b.as_mut_ptr() as _), Default::default()) };
    Source { file: String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]), back: COLORREF(unsafe { GetSysColor(COLOR_BACKGROUND) }), pos: DWPOS_FILL }
}
/// When the picture was last changed, also by a slide show, which tells nobody.
pub fn stamp() -> Option<std::time::SystemTime> {
    let p = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
    std::fs::metadata(p).ok()?.modified().ok()
}

pub fn load(screen: RECT) -> Result<Picture> {
    let s = find(screen).unwrap_or_else(|_| find_old());
    let (w, h) = ((screen.right - screen.left).max(1) as usize, (screen.bottom - screen.top).max(1) as usize);
    let [r, g, b, _] = s.back.0.to_le_bytes();
    let mut out = Picture { screen, w, h, px: [b, g, r, 255].repeat(w * h) };
    if s.file.is_empty() {
        return Ok(out);
    }
    unsafe {
        let all = RECT { left: GetSystemMetrics(SM_XVIRTUALSCREEN), top: GetSystemMetrics(SM_YVIRTUALSCREEN), right: GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN), bottom: GetSystemMetrics(SM_YVIRTUALSCREEN) + GetSystemMetrics(SM_CYVIRTUALSCREEN) };
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let pic = f.CreateDecoderFromFilename(&HSTRING::from(&s.file), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut iw, mut ih) = (0, 0);
        pic.GetSize(&mut iw, &mut ih)?;
        let [l, t, vw, vh] = seen((iw as f32, ih as f32), screen, all, s.pos);
        // What there is of the picture, and where it comes to lie.
        let (x0, y0) = (l.max(0.0).floor(), t.max(0.0).floor());
        let (x1, y1) = ((l + vw).min(iw as f32).ceil(), (t + vh).min(ih as f32).ceil());
        let (kx, ky) = (w as f32 / vw, h as f32 / vh);
        let (dw, dh) = (((x1 - x0) * kx).round() as u32, ((y1 - y0) * ky).round() as u32);
        if dw == 0 || dh == 0 {
            return Ok(out);
        }
        let clip = f.CreateBitmapClipper()?;
        clip.Initialize(&pic, &WICRect { X: x0 as i32, Y: y0 as i32, Width: (x1 - x0) as i32, Height: (y1 - y0) as i32 })?;
        let small = f.CreateBitmapScaler()?;
        small.Initialize(&clip, dw, dh, WICBitmapInterpolationModeFant)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&small, &GUID_WICPixelFormat32bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut b = vec![0u8; (dw * dh * 4) as usize];
        c.CopyPixels(std::ptr::null(), dw * 4, &mut b)?;
        b.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        let (ox, oy) = (((x0 - l) * kx).round() as i32, ((y0 - t) * ky).round() as i32);
        let tile = s.pos == DWPOS_TILE;
        for y in 0..h as i32 {
            let from = if tile { (y - oy).rem_euclid(dh as i32) } else { y - oy };
            if !(0..dh as i32).contains(&from) {
                continue;
            }
            for x in 0..w as i32 {
                let c = if tile { (x - ox).rem_euclid(dw as i32) } else { x - ox };
                if (0..dw as i32).contains(&c) {
                    let (i, j) = ((y as usize * w + x as usize) * 4, (from as usize * dw as usize + c as usize) * 4);
                    out.px[i..i + 4].copy_from_slice(&b[j..j + 4]);
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement() {
        let one = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let two = RECT { left: 1920, top: 0, right: 3840, bottom: 1080 };
        let all = RECT { right: 3840, ..one };
        // Twice as wide as the monitor: the middle is seen.
        assert_eq!(seen((3840.0, 1080.0), two, all, DWPOS_FILL), [960.0, 0.0, 1920.0, 1080.0]);
        assert_eq!(seen((3840.0, 1080.0), two, all, DWPOS_SPAN), [1920.0, 0.0, 1920.0, 1080.0]);
        assert_eq!(seen((1920.0, 540.0), one, all, DWPOS_FIT), [0.0, -270.0, 1920.0, 1080.0]);
        assert_eq!(seen((100.0, 100.0), one, all, DWPOS_STRETCH), [0.0, 0.0, 100.0, 100.0]);
    }
    #[test]
    fn past_the_edge() {
        let p = Picture { screen: RECT { left: 10, top: 0, right: 12, bottom: 1 }, w: 2, h: 1, px: vec![1, 1, 1, 255, 2, 2, 2, 255] };
        assert_eq!(p.cut(9, -1, 4, 1).iter().step_by(4).copied().collect::<Vec<_>>(), [1, 1, 2, 2]);
    }
}
