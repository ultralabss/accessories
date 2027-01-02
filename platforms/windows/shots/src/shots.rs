//! The overlay over a picture of a desktop, for visual review: `<dir>/<name>.png` becomes `out-*.ppm`.
use crate::{draw::*, gfx::*, overlay, paint::*, pick::*, surface::consts, tools::{self, Look, RED}};
use windows::core::Result;

pub fn run(dir: &str, s: f32) -> Result<()> {
    let bgs = ["dark", "light"];
    for back in bgs {
        let (w, h, px) = decode_pixels(&std::fs::read(format!("{dir}/{back}.png")).expect("background"), None)?;
        let src = Picture { at: (0, 0), w: w as i32, h: h as i32, px };
        let k = |x: f32, y: f32| ((x * w as f32) as i32, (y * h as f32) as i32);
        let ((l, t), (r, b)) = (k(0.22, 0.2), k(0.62, 0.62));
        for (name, mode, hole, round, lens, film) in [
            ("area", Mode::Area, true, 0.0, Some((r, b)), 0.0),
            ("ready", Mode::Area, false, 0.0, Some(k(0.8, 0.3)), 0.0),
            ("window", Mode::Window, true, 8.0 * s, None, 0.0),
            ("half", Mode::Window, true, 8.0 * s, None, 0.5),
            ("video", Mode::Window, true, 8.0 * s, None, 1.0),
            ("text", Mode::Text, true, 0.0, Some((r, b)), 0.0),
        ] {
            let drag = hole && lens.is_some();
            let a = Area([l, t, r, b]);
            let m = overlay::mask(&overlay::size_text(a), (12.5 * s).round() as i32)?;
            let lens = lens.map(|at| Lens { at, side: Scene::side(src.area(), s, at), label: drag.then_some(&m) });
            let c = active();
            let scene = Scene { src: &src, screen: src.area(), s, dim: 1.0, hole: a.0.map(|v| v as f32), round, lit: hole as u8 as f32, accent: if film > 0.9 { [RED[2], RED[1], RED[0]] } else { [c[2], c[1], c[0]] }, lens };
            let mut out = vec![0; src.px.len()];
            scene.draw(&mut out, src.area());
            if !drag {
                let probe = Ink::new(Gfx::new(Target::Offscreen, 64, 64)?, s);
                let plan = tools::Plan::new(|n| tools::measure(&probe, n));
                let (pw, ph) = plan.size();
                let (pw, ph) = ((pw * s) as i32, (ph * s) as i32);
                let y = ((48.0 - tools::MARGIN) * s) as i32;
                let at = Area([(w as i32 - pw) / 2, y, (w as i32 - pw) / 2 + pw, y + ph]);
                let mut g = Gfx::new(Target::Offscreen, at.w() as u32, at.h() as u32)?;
                g.set_background(&overlay::piece(&src, at));
                let i = Ink::new(g, s);
                let light = (back == "light") as u8 as f32;
                let look = Look { film, mark: Mode::ALL.iter().position(|m| *m == mode).unwrap() as f32, sound: true, mic: false };
                let mut feels = crate::controls::Feels::default();
                feels.step(0.0, false, [(tools::Hit::Sound, true)].into_iter(), None);
                i.g.frame(consts(plan.shape(1.0, film), s, 1.0, light), true, |_| plan.draw(&i, light, 1.0, &look, &feels))?;
                let bar = i.g.read_back()?;
                for (n, p) in bar.chunks(4).enumerate() {
                    let (x, y) = (at.0[0] + n as i32 % at.w(), at.0[1] + n as i32 / at.w());
                    let o = ((y * w as i32 + x) * 4) as usize;
                    (0..3).for_each(|k| out[o + k] = (p[k] as u32 + out[o + k] as u32 * (255 - p[3] as u32) / 255).min(255) as u8);
                }
            }
            let mut f = format!("P6 {w} {h} 255\n").into_bytes();
            out.chunks(4).for_each(|p| f.extend([p[2], p[1], p[0]]));
            std::fs::write(format!("{dir}/out-{back}-{name}.ppm"), f).unwrap();
        }
    }
    Ok(())
}
