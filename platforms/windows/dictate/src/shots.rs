//! Puts the bubble over a picture of a desktop, for visual review: 960 × 212 pixels, at 200 %.
use crate::{draw::*, gfx::*, surface::consts, view::*};
use windows::core::Result;

const S: f32 = 2.0;

pub fn run(dir: &str) -> Result<()> {
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok()? };
    let cases = [
        ("1-listen", Stage::Listen, true),
        ("2-write", Stage::Write, true),
        ("3-ready", Stage::Say("Diktovanie je pripravené: Win + Shift + D".into(), false), true),
        ("4-muted", Stage::Say("Mikrofón je stlmený".into(), true), true),
        ("5-en", Stage::Write, false),
    ];
    let voice: [f32; BARS] = std::array::from_fn(|n| 0.12 + 0.8 * ((n as f32 * 0.9).sin() * (n as f32 * 0.37).cos()).abs());
    for back in ["dark", "light"] {
        let (w, h, px) = decode_pixels(&std::fs::read(format!("{dir}/{back}.png")).expect("background"), None)?;
        let light = (back == "light") as u8 as f32;
        for (name, s, sk) in &cases {
            let mut g = Gfx::new(Target::Offscreen, w, h)?;
            g.set_background(&px);
            let i = Ink::new(g, S);
            let wide = width(&i, s, *sk);
            i.g.frame(consts(shape(1.0, wide, 1.0), S, 1.0, light), true, |_| {
                i.view(View::around(1.0, (MARGIN + W / 2.0, MARGIN + H / 2.0)));
                draw(&i, s, *sk, light, wide, &voice, 0.3, 1.0);
            })?;
            let o = i.g.read_back()?;
            let mut f = format!("P6 {w} {h} 255\n").into_bytes();
            for (p, b) in o.chunks(4).zip(px.chunks(4)) {
                f.extend([2, 1, 0].map(|k| (p[k] as u32 + b[k] as u32 * (255 - p[3] as u32) / 255).min(255) as u8));
            }
            std::fs::write(format!("{dir}/out-{back}-{name}.ppm"), f).unwrap();
        }
    }
    Ok(())
}
