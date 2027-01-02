//! What lies behind the cylinder when it fills the screen: the wallpaper, blurred and darkened,
//! with soft light in the colours of the chosen program over it. Nothing of the screen is read for
//! it. It covers the open windows as it fades in, so they fade away.
use crate::{apps::Pixels, draw::*};
use std::sync::{Arc, Mutex};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            Imaging::*,
        },
        System::Com::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
use windows_numerics::Vector2;

/// The blur is computed this small and then drawn smoothly over the whole screen.
const GRID: (usize, usize) = (96, 54);
const SIZE: (usize, usize) = (480, 270);

pub type Slot = Arc<Mutex<Option<Pixels>>>;
/// Which picture it was made of: the file, when that was written, its place and the screen.
type Made = (String, Option<std::time::SystemTime>, i32, [i32; 4]);

/// Makes the picture for a monitor on a thread of its own, if the wallpaper is not the one of the
/// last time, and tells the window.
pub fn start(owner: HWND, msg: u32, screen: RECT, slot: Slot) {
    static LAST: Mutex<Option<Made>> = Mutex::new(None);
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        match load(screen, last.as_ref()) {
            Ok(Some((made, px))) => {
                *last = Some(made);
                *slot.lock().unwrap() = Some(px);
                let _ = unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0)) };
            }
            Ok(None) => {}
            Err(e) => crate::log(&format!("wallpaper: {e}")),
        }
    });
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

fn load(screen: RECT, last: Option<&Made>) -> Result<Option<(Made, Pixels)>> {
    unsafe {
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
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
        let pos = d.GetPosition()?;
        let back = d.GetBackgroundColor()?.0.to_le_bytes();
        let back = [back[2], back[1], back[0], 255];
        let written = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
        let made = (format!("{file}|{back:?}"), written, pos.0, [screen.left, screen.top, screen.right, screen.bottom]);
        if last == Some(&made) {
            return Ok(None);
        }
        if file.is_empty() {
            return Ok(Some((made, bake(&(1, 1, back.to_vec()), [0.0, 0.0, 1.0, 1.0], back))));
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
        let mut px = vec![0u8; (w * h * 4) as usize];
        c.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
        let s = seen((iw as f32, ih as f32), ((screen.right - screen.left) as f32, (screen.bottom - screen.top) as f32), pos);
        let part = [s[0] / iw as f32, s[1] / ih as f32, s[2] / iw as f32, s[3] / ih as f32];
        Ok(Some((made, bake(&(w, h, px), part, back))))
    }
}

/// Blurs the part of a picture that is seen, given as shares of it, and darkens it so that white
/// writing and the pictures stand out.
pub fn bake((w, h, px): &Pixels, part: [f32; 4], back: [u8; 4]) -> Pixels {
    let (gw, gh) = GRID;
    let mut grid: Vec<[f32; 3]> = (0..gw * gh)
        .map(|i| {
            // A few samples of each field.
            let mut sum = [0f32; 3];
            for s in 0..16 {
                let u = part[0] + part[2] * ((i % gw) as f32 + (s % 4) as f32 / 4.0 + 0.125) / gw as f32;
                let v = part[1] + part[3] * ((i / gw) as f32 + (s / 4) as f32 / 4.0 + 0.125) / gh as f32;
                let (x, y) = ((u * *w as f32).floor() as i64, (v * *h as f32).floor() as i64);
                let inside = x >= 0 && y >= 0 && x < *w as i64 && y < *h as i64;
                let p = if inside { &px[(y as usize * *w as usize + x as usize) * 4..][..3] } else { &back[..3] };
                (0..3).for_each(|k| sum[k] += p[k] as f32 / 255.0 / 16.0);
            }
            sum
        })
        .collect();
    for _ in 0..2 {
        for (dx, dy) in [(1i32, 0i32), (0, 1)] {
            let old = grid.clone();
            for (i, p) in grid.iter_mut().enumerate() {
                let at = |n: i32| old[((i / gw) as i32 + dy * n).clamp(0, gh as i32 - 1) as usize * gw + ((i % gw) as i32 + dx * n).clamp(0, gw as i32 - 1) as usize];
                *p = std::array::from_fn(|k| (-2..=2).map(|n| at(n)[k]).sum::<f32>() / 5.0);
            }
        }
    }
    let (ow, oh) = SIZE;
    // B-splines leave no trace of the fields.
    let spline = |t: f32| [(1.0 - t).powi(3), 3.0 * t.powi(3) - 6.0 * t * t + 4.0, -3.0 * t.powi(3) + 3.0 * t * t + 3.0 * t + 1.0, t.powi(3)].map(|v| v / 6.0);
    let out = (0..ow * oh).flat_map(|i| {
        let (x, y) = (((i % ow) as f32 + 0.5) / ow as f32, ((i / ow) as f32 + 0.5) / oh as f32);
        let (u, v) = (x * gw as f32 - 0.5, y * gh as f32 - 0.5);
        let (wu, wv) = (spline(u - u.floor()), spline(v - v.floor()));
        let mut c = [0f32; 3];
        for (b, wv) in wv.iter().enumerate() {
            for (a, wu) in wu.iter().enumerate() {
                let p = grid[(v.floor() as i32 - 1 + b as i32).clamp(0, gh as i32 - 1) as usize * gw + (u.floor() as i32 - 1 + a as i32).clamp(0, gw as i32 - 1) as usize];
                (0..3).for_each(|k| c[k] += p[k] * wu * wv);
            }
        }
        let lum = 0.0722 * c[0] + 0.7152 * c[1] + 0.2126 * c[2];
        let far = ((x - 0.5) * 2.0).powi(2) + ((y - 0.5) * 2.0).powi(2);
        let m = 0.62 / (1.0 + 0.65 * lum) * (1.0 - 0.24 * far.min(2.0));
        // Uneven by less than a step, or the soft changes would show as bands.
        let noise = ((i * 7919 + i / ow * 104729) % 1009) as f32 / 1009.0;
        let [b, g, r] = c.map(|v| ((lum + (v - lum) * 1.25).max(0.0) * m * 255.0 + noise).clamp(0.0, 255.0) as u8);
        [b, g, r, 255]
    });
    (ow as u32, oh as u32, out.collect())
}

/// The colour a picture is known by: of what is colourful in it, not the mean of everything.
pub fn tone((_, _, px): &Pixels) -> [f32; 3] {
    let (mut sum, mut n) = ([0f32; 3], 0.001f32);
    for p in px.chunks(4).step_by(7) {
        let (most, least) = (p[0].max(p[1]).max(p[2]) as f32, p[0].min(p[1]).min(p[2]) as f32);
        let w = (most - least) / 255.0;
        (0..3).for_each(|k| sum[k] += p[2 - k] as f32 / 255.0 * w);
        n += w;
    }
    // Nothing but greys: a cool white.
    if n < 0.02 * (px.len() / 28) as f32 { [0.55, 0.62, 0.75] } else { sum.map(|v| v / n) }
}

/// A round light that fades out softly.
fn glow(i: &Ink, at: (f32, f32), r: (f32, f32), c: [f32; 3], a: f32) {
    let stops = |pre: f32| [0.0f32, 0.2, 0.4, 0.6, 0.8, 1.0].map(|t| {
        let o = a * (1.0 - t * t).powi(2);
        let m = 1.0 - pre + pre * o;
        D2D1_GRADIENT_STOP { position: t, color: D2D1_COLOR_F { r: c[0] * m, g: c[1] * m, b: c[2] * m, a: o } }
    });
    let d = &i.g.d2d;
    unsafe {
        let all = d
            .CreateGradientStopCollection(&stops(0.0), D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_16BPC_FLOAT, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED)
            .and_then(|s| s.cast::<ID2D1GradientStopCollection>())
            // Wine has only the older way, and takes the colours as they are to be added.
            .or_else(|_| d.cast::<ID2D1RenderTarget>()?.CreateGradientStopCollection(&stops(1.0), D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP));
        let Ok(all) = all else { return };
        let look = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: Vector2 { X: at.0, Y: at.1 }, radiusX: r.0, radiusY: r.1, ..Default::default() };
        if let Ok(b) = d.CreateRadialGradientBrush(&look, None, &all) {
            d.FillRectangle(&D2D_RECT_F { left: at.0 - r.0, top: at.1 - r.1, right: at.0 + r.0, bottom: at.1 + r.1 }, &b);
        }
    }
}

/// `tone` is the colour of the chosen program, `front` the middle of its picture. The light
/// wanders a little as the cylinder turns.
pub fn draw(i: &Ink, (w, h): (f32, f32), back: Option<&ID2D1Bitmap1>, tone: [f32; 3], front: (f32, f32), turn: f32) {
    i.g.rrect([0.0, 0.0, w, h], 0.0, [0.05, 0.055, 0.09], 1.0);
    if let Some(b) = back {
        let all = D2D_RECT_F { left: 0.0, top: 0.0, right: w, bottom: h };
        unsafe { i.g.d2d.DrawBitmap(b, Some(&all), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None) };
    }
    let c = active();
    let (sin, cos) = (turn * 0.9).sin_cos();
    // Beside the colour of the system its neighbour, more to the violet.
    let next = [c[0] * 0.5 + 0.36, c[1] * 0.45 + 0.08, c[2] * 0.5 + 0.48];
    glow(i, (w * (0.12 + 0.05 * sin), h * (0.96 + 0.04 * cos)), (w * 0.55, h * 0.8), c, 0.30);
    glow(i, (w * (0.90 - 0.05 * cos), h * (0.06 + 0.05 * sin)), (w * 0.5, h * 0.75), next, 0.30);
    glow(i, front, (w * 0.5, h * 0.62), tone, 0.42);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_back_is_soft_and_dark() {
        // Left white, right black.
        let px: Vec<u8> = (0..100 * 50).flat_map(|i| if i % 100 < 50 { [255; 4] } else { [0, 0, 0, 255] }).collect();
        let b = bake(&(100, 50, px), [0.0, 0.0, 1.0, 1.0], [0; 4]);
        assert_eq!((b.0 as usize, b.1 as usize, b.2.len()), (SIZE.0, SIZE.1, SIZE.0 * SIZE.1 * 4));
        let row: Vec<u8> = (0..SIZE.0).map(|x| b.2[(135 * SIZE.0 + x) * 4]).collect();
        assert!(row[120] > 60 && row[120] < 115 && row[400] < 3, "{} {}", row[120], row[400]);
        // No step anywhere.
        assert!(row.windows(2).all(|p| p[0].abs_diff(p[1]) < 8));
    }

    #[test]
    fn known_by_its_colour() {
        // A red sign on white.
        let px: Vec<u8> = (0..700).flat_map(|i| if i % 5 == 0 { [20, 30, 220, 255] } else { [250, 250, 250, 255] }).collect();
        let c = tone(&(700, 1, px));
        assert!(c[0] > 0.8 && c[1] < 0.2, "{c:?}");
        assert_eq!(tone(&(70, 1, vec![128; 280])), [0.55, 0.62, 0.75]);
    }

    #[test]
    fn wide_monitor_cuts_top_and_bottom() {
        let r = seen((3840.0, 2160.0), (3440.0, 1440.0), DWPOS_FILL);
        assert!((r[2] - 3840.0).abs() < 0.1 && r[0].abs() < 0.1 && (r[3] - 1607.4).abs() < 0.1 && r[1] > 200.0);
    }
}
