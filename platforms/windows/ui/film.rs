//! Pictures for the animations of the README, one after another and not in real time, so they look the same on every
//! computer. Each part draws its scenes with its own code; `scripts/media` puts them over the wallpaper and packs them.
//! Included by a part under its feature `shots`.
#![allow(dead_code)]
use crate::gfx::decode_pixels;
use std::io::Write;

pub const FPS: u32 = 30;
pub const DT: f32 = 1.0 / FPS as f32;

pub struct Film {
    /// What lies behind everything, BGRA.
    pub wall: Vec<u8>,
    pub size: (u32, u32),
    /// Pixels of one dip.
    pub s: f32,
    out: std::io::BufWriter<std::fs::File>,
    /// Premultiplied BGRA, as the renderer reads it back.
    px: Vec<u8>,
    pub n: u32,
}
impl Film {
    /// Draws in front of `<dir>/<back>.png` and leaves only what is in front of it in `<dir>/<name>.bgra`.
    pub fn new(dir: &str, back: &str, name: &str, s: f32) -> Film {
        let file = std::fs::read(format!("{dir}/{back}.png")).expect("no background");
        let (w, h, wall) = decode_pixels(&file, None).expect("background");
        let out = std::fs::File::create(format!("{dir}/{name}.bgra")).expect("no place for the film");
        Film { wall, size: (w, h), s, out: std::io::BufWriter::with_capacity(1 << 22, out), px: vec![0; (w * h * 4) as usize], n: 0 }
    }
    /// Width and height in dips.
    pub fn dips(&self) -> (f32, f32) {
        (self.size.0 as f32 / self.s, self.size.1 as f32 / self.s)
    }
    /// Seconds since the beginning.
    pub fn t(&self) -> f32 {
        self.n as f32 * DT
    }
    /// Puts a picture `w` pixels wide on the stage.
    pub fn put(&mut self, px: &[u8], w: usize, at: (i32, i32)) {
        for (n, p) in px.chunks_exact(4).enumerate() {
            if p[3] > 0 || p[0] > 0 || p[1] > 0 || p[2] > 0 {
                self.over(at.0 + (n % w) as i32, at.1 + (n / w) as i32, [p[0], p[1], p[2], p[3]]);
            }
        }
    }
    fn over(&mut self, x: i32, y: i32, p: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.size.0 as i32 || y >= self.size.1 as i32 {
            return;
        }
        let b = &mut self.px[((y as u32 * self.size.0 + x as u32) * 4) as usize..][..4];
        for k in 0..4 {
            b[k] = (p[k] as u32 + b[k] as u32 * (255 - p[3] as u32) / 255).min(255) as u8;
        }
    }
    /// The pointer with its tip at a place in dips.
    pub fn arrow(&mut self, (x, y): (f32, f32)) {
        let (x, y, k) = (x * self.s, y * self.s, 0.9 + 0.35 * self.s);
        let shape: Vec<_> = ARROW.iter().map(|p| [x + p.0 * k, y + p.1 * k]).collect();
        let (l, t) = (x as i32 - 4, y as i32 - 4);
        for py in t..t + (20.0 * k) as i32 + 8 {
            for px in l..l + (13.0 * k) as i32 + 8 {
                let (mut inside, mut near) = (0.0, 0.0);
                for k in 0..16 {
                    let p = [px as f32 + (k % 4) as f32 / 4.0 + 0.125, py as f32 + (k / 4) as f32 / 4.0 + 0.125];
                    let (i, d) = side(&shape, p);
                    inside += i as u8 as f32 / 16.0;
                    near += (i || d < 1.7) as u8 as f32 / 16.0;
                }
                if near > 0.0 {
                    let v = (255.0 * inside) as u8;
                    self.over(px, py, [v, v, v, (near * 255.0) as u8]);
                }
            }
        }
    }
    /// Whole pixels of an area in dips.
    pub fn area(&self, r: [f32; 4]) -> [i32; 4] {
        r.map(|v| (v * self.s).round() as i32)
    }
    /// The wallpaper behind a window, for its glass.
    pub fn behind(&self, [l, t, w, h]: [i32; 4]) -> Vec<u8> {
        let mut v = Vec::with_capacity((w * h * 4) as usize);
        for y in t..t + h {
            for x in l..l + w {
                let i = (y.clamp(0, self.size.1 as i32 - 1) as u32 * self.size.0 + x.clamp(0, self.size.0 as i32 - 1) as u32) as usize * 4;
                v.extend_from_slice(&self.wall[i..i + 4]);
            }
        }
        v
    }
    /// Writes the frame and begins the next.
    pub fn next(&mut self) {
        self.out.write_all(&self.px).expect("no room for the film");
        self.px.fill(0);
        self.n += 1;
        // For one picture the rest is not needed.
        if std::env::var("ULTRA_FRAMES").is_ok_and(|n| n.parse() == Ok(self.n)) {
            self.out.flush().expect("no room for the film");
            std::process::exit(0);
        }
    }
}

const ARROW: [(f32, f32); 7] = [(0.0, 0.0), (0.0, 16.4), (3.8, 12.8), (6.3, 18.4), (8.9, 17.3), (6.5, 11.8), (11.7, 11.6)];
/// Whether a point lies in a shape, and how far it is from its line.
fn side(shape: &[[f32; 2]], p: [f32; 2]) -> (bool, f32) {
    let (mut inside, mut near) = (false, f32::MAX);
    for (n, a) in shape.iter().enumerate() {
        let b = shape[(n + 1) % shape.len()];
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        let d = [b[0] - a[0], b[1] - a[1]];
        let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0.0, 1.0);
        near = near.min((p[0] - a[0] - d[0] * t).hypot(p[1] - a[1] - d[1] * t));
    }
    (inside, near)
}

/// Where a hand is at `t`: it rests at each place from its time on and leaves so that it arrives at the next in time.
pub fn hand(t: f32, stops: &[(f32, f32, f32)]) -> (f32, f32) {
    let Some(n) = stops.iter().position(|s| s.0 > t) else { return stops.last().map_or((0.0, 0.0), |s| (s.1, s.2)) };
    let to = stops[n];
    let from = stops[n.saturating_sub(1)];
    let way = (to.1 - from.1).hypot(to.2 - from.2);
    // Farther takes longer, but never more than there is.
    let long = (0.22 + way / 900.0).min(to.0 - from.0).max(0.001);
    let k = ((t - (to.0 - long)) / long).clamp(0.0, 1.0);
    let k = k * k * k * (k * (k * 6.0 - 15.0) + 10.0);
    (from.1 + (to.1 - from.1) * k, from.2 + (to.2 - from.2) * k)
}
