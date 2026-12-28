//! Renders every state over pictures from a folder, for visual review.
use crate::{draw_island, gfx::*, media::Media, view::*, Look};
use windows::core::Result;

pub fn run(dir: &str) -> Result<()> {
    let art = std::fs::read(format!("{dir}/art.png")).ok();
    for bg in ["dark", "light", "photo"] {
        let data = std::fs::read(format!("{dir}/{bg}.png")).expect("background");
        let (w, h, px) = decode_pixels(&data, None)?;
        let scale = w as f32 / CANVAS.0;
        let mut g = Gfx::new(Target::Offscreen, w, h)?;
        g.set_background(&px);
        let media = Media { title: "Midnight City Lights".into(), artist: "Aurora Lane".into(), playing: true, duration: 214.0, position: 83.0, stamp: crate::media::unix_like_now(), ..Default::default() };
        let mut d = Model { sk: true, time: "20:51".into(), date: "pondelok, 28. december".into(), battery: Some((76, false)), volume: 0.62, muted: false, media: None, art: None, bars: [0.5, 0.9, 0.65, 1.0, 0.4], timer: None, glass: true };
        let cases = [
            ("idle", Mode::Compact, false, false),
            ("music", Mode::Compact, true, false),
            ("timer", Mode::Compact, true, true),
            ("track", Mode::Track, true, false),
            ("volume", Mode::Volume, false, false),
            ("power", Mode::Power, false, false),
            ("done", Mode::TimerDone, false, false),
            ("player", Mode::Player, true, false),
            ("home", Mode::Home, false, false),
            ("hometimer", Mode::Home, true, true),
        ];
        for (name, mode, m, t) in cases {
            d.media = m.then(|| media.clone());
            d.art = art.as_ref().filter(|_| m).and_then(|a| g.decode(a, 192).ok());
            d.timer = t.then_some((872.0, 1500.0));
            d.battery = Some((76, mode == Mode::Power));
            for (style, glass) in [("glass", 1.0), ("solid", 0.0)] {
                d.glass = glass > 0.5;
                let (sw, sh, r) = size(mode, &d);
                let a = art_rect(mode, &d).unwrap_or_default();
                let light = if bg == "light" { glass } else { 0.0 };
                let tint = matches!(mode, Mode::Player | Mode::Home) as u8 as f32;
                let hot = (mode == Mode::Player).then_some(Action::Toggle);
                draw_island(&g, &d, Look { scale, w: sw, h: sh, r, glass, light, tint, art: [a[0] - sw / 2.0, a[1], a[2], a[3]], mode, prev: mode, fade: 1.0, hot })?;
                let out = g.read_back()?;
                let mix: Vec<u8> = out.chunks(4).zip(px.chunks(4)).flat_map(|(o, b)| {
                    let k = 255 - o[3] as u32;
                    [2, 1, 0].map(|i| (o[i] as u32 + b[i] as u32 * k / 255).min(255) as u8)
                }).collect();
                let mut f = format!("P6 {w} {h} 255\n").into_bytes();
                f.extend(mix);
                std::fs::write(format!("{dir}/out-{bg}-{style}-{name}.ppm"), f).unwrap();
            }
        }
    }
    Ok(())
}
