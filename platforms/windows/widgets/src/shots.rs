//! Puts all widgets over a picture of a desktop, for visual review.
use crate::{defs, format::*, gfx::decode_pixels, paint::*, sample};
use windows::{core::Result, Win32::System::Com::*};

pub fn over(back: &mut [u8], wide: usize, px: &[u8], w: usize, x: usize, y: usize) {
    for (n, p) in px.chunks_exact(4).enumerate() {
        let i = ((y + n / w) * wide + x + n % w) * 4;
        if let Some(b) = back.get_mut(i..i + 4) {
            (0..3).for_each(|k| b[k] = (p[k] as u32 + b[k] as u32 * (255 - p[3] as u32) / 255).min(255) as u8);
        }
    }
}
pub fn save(path: String, w: u32, h: u32, px: &[u8]) {
    let mut f = format!("P6 {w} {h} 255\n").into_bytes();
    px.chunks_exact(4).for_each(|p| f.extend([p[2], p[1], p[0]]));
    std::fs::write(path, f).unwrap();
}

pub fn run(dir: &str) -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    const S: f32 = 2.0;
    let mut studio = Studio::new(S)?;
    let (cw, ch) = studio.canvas();
    for (back, sk) in [("dark", true), ("light", false)] {
        let (w, h, wall) = decode_pixels(&std::fs::read(format!("{dir}/{back}.png")).expect("background"), None)?;
        let light = (back == "light") as u8 as f32;
        let data = sample::data(sk);
        // Two pages of five widgets, each with its three sizes in a column pair.
        for (page, defs) in defs::all(sk).chunks(5).enumerate() {
            let mut out = wall.clone();
            for (n, d) in defs.iter().enumerate() {
                let options = serde_json::Value::Object(d.switches.iter().map(|s| (s.key.clone(), s.on.into())).collect());
                for (z, (x, y)) in SIZES.into_iter().zip([(0.0, 0.0), (0.0, CELL + GAP), (0.0, 2.0 * (CELL + GAP))]) {
                    let (x, y) = (((40.0 + n as f32 * 360.0 + x) * S) as usize, ((30.0 + y) * S) as usize);
                    let mut part = vec![0; (cw * ch * 4) as usize];
                    for (r, row) in part.chunks_exact_mut(cw as usize * 4).enumerate() {
                        let from = ((y + r).min(h as usize - 1) * w as usize + x.min((w as i32 - cw) as usize)) * 4;
                        row.copy_from_slice(&wall[from..from + cw as usize * 4]);
                    }
                    let glass = page == 0 || back == "light";
                    let p = studio.plate(Some(&part), z.dips(), 1.0, glass, light * glass as u8 as f32)?;
                    let ops = studio.ops(d, z, (&data, &options), sk);
                    let px = studio.finish(&p, &ops, z.dips(), z.dips(), 1.0, light * glass as u8 as f32, 1.0)?;
                    over(&mut out, w as usize, &px, p.w as usize, x, y);
                }
            }
            save(format!("{dir}/out-{back}-{page}.ppm"), w, h, &out);
        }
    }
    Ok(())
}
