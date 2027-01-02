//! Draws moments of a made-up song into files, for visual review.
//! `--shots <folder> [width height from to pictures-a-second [cover.png]]`
use crate::{app, paint::*, scene::*};
use windows::core::Result;

pub fn run(dir: &str, args: &[String]) -> Result<()> {
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok()? };
    let n = |i: usize, or: f64| args.get(i).and_then(|v| v.parse().ok()).unwrap_or(or);
    let (w, h, from, to, rate) = (n(0, 1920.0) as u32, n(1, 1080.0) as u32, n(2, 0.0), n(3, 24.0), n(4, 1.0));
    let (mut now, lines) = app::sample(args.get(6).is_none_or(|l| l != "en"));
    let c = Canvas::new(Out::Memory, w, h)?;
    let mut s = Scene::new(&c);
    let own = args.get(5).filter(|p| *p != "-").map(|p| std::fs::read(p).expect("cover"));
    let sample = app::sample_cover();
    s.play(Song::new(&c, &now, own.as_deref().map_or(Cover::Pixels(192, 192, &sample), Cover::File), Some(&lines)));
    let (mut next, mut count) = (from, 0);
    // Steps as on a screen, so that movements are the same.
    while now.at < to {
        now.at += 1.0 / 60.0;
        let level = 0.35 + 0.25 * (now.at as f32 * 7.0).sin().max(0.0);
        s.over = Some(Button::Toggle);
        s.step(&c, 1.0 / 60.0, now.clone(), level, args.len() > 7);
        if now.at >= next {
            next += 1.0 / rate;
            c.frame(0, |c| s.back(c), |c| s.front(c))?;
            let mut f = format!("P6 {w} {h} 255\n").into_bytes();
            c.read()?.chunks_exact(4).for_each(|p| f.extend([p[2], p[1], p[0]]));
            std::fs::write(format!("{dir}/{count:04}.ppm"), f).expect("file");
            count += 1;
        }
    }
    Ok(())
}
