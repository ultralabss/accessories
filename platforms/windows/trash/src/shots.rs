//! Puts the panel over a picture of a desktop, for visual review.
use crate::{controls::Feels, draw::*, gfx::*, surface::consts, view::*};
use windows::core::Result;

const S: f32 = 2.0;

pub fn run(dir: &str) -> Result<()> {
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok()? };
    let gb = 1u64 << 30;
    let cases = [
        ("1-ask", Stage::Ask { entries: 143, bytes: 327 * gb / 10 }, true),
        ("2-work", Stage::Working { share: 0.43, name: "node_modules".into(), items: 512_704, bytes: 14 * gb, speed: 23_000, stopping: false }, true),
        ("3-done", Stage::Done { items: 1_186_948, bytes: 327 * gb / 10, secs: 52.0, left: 0 }, true),
        ("4-left", Stage::Done { items: 1_186_948, bytes: 327 * gb / 10, secs: 125.0, left: 3 }, true),
        ("5-stop", Stage::Stopped { items: 512_704, bytes: 14 * gb }, true),
        ("6-en", Stage::Done { items: 1_186_948, bytes: 327 * gb / 10, secs: 125.0, left: 1 }, false),
        ("7-en", Stage::Stopped { items: 1_186_948, bytes: 327 * gb / 10 }, false),
    ];
    for back in ["dark", "light"] {
        let (w, h, px) = decode_pixels(&std::fs::read(format!("{dir}/{back}.png")).expect("background"), None)?;
        let light = (back == "light") as u8 as f32;
        for (name, s, sk) in &cases {
            let mut g = Gfx::new(Target::Offscreen, w, h)?;
            g.set_background(&px);
            let i = Ink::new(g, S);
            let mut feels = Feels::default();
            feels.step(0.0, false, s.buttons().into_iter().map(|b| (b.0, false)), None);
            let view = View { k: 1.0, x: MARGIN, y: MARGIN };
            i.g.frame(consts(shape(1.0, s.height(), 1.0), S, 1.0, light), true, |_| {
                i.view(view);
                draw(&i, s, *sk, light, if let Stage::Working { share, .. } = s { *share } else { 0.0 }, &feels, view, 1.0);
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
