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
        let mut d = Model { sk: true, time: "20:51".into(), date: "pondelok, 28. december".into(), battery: Some((76, false)), headset: None, volume: 0.62, muted: false, media: None, art: None, bars: [0.5, 0.9, 0.65, 1.0, 0.4], timer: None, glass: true, stopwatch: None, load: crate::system::Load { cpu: 0.27, ram: 0.61, ram_used: 10_300_000_000, down: 3_400_000.0, up: 182_000.0 }, alarms: vec![], setting: (7, 0), ring: "Budík 07:00".into() };
        let cases = [
            ("idle", Mode::Compact, false, false),
            ("music", Mode::Compact, true, false),
            ("timer", Mode::Compact, true, true),
            ("track", Mode::Track, true, false),
            ("volume", Mode::Volume, false, false),
            ("power", Mode::Power, false, false),
            ("done", Mode::Ring, false, false),
            ("player", Mode::Player, true, false),
            ("home", Mode::Home, false, false),
            ("hometimer", Mode::Home, true, true),
            ("watch", Mode::Compact, true, false),
            ("clock", Mode::Clock, true, false),
            ("system", Mode::System, true, false),
            ("hs-music", Mode::Compact, true, false),
            ("hs-low", Mode::Compact, true, false),
            ("hs-full", Mode::Compact, true, false),
            ("hs-idle", Mode::Compact, false, false),
            ("hs-pc", Mode::Compact, false, false),
            ("hs-a", Mode::Compact, true, false),
            ("hs-b", Mode::Compact, true, false),
            ("hs-c", Mode::Compact, true, false),
            ("hs-timer", Mode::Compact, true, true),
            ("hs-track", Mode::Track, true, false),
            ("att-hs", Mode::Compact, true, false),
            ("hs-charge", Mode::Headset, true, false),
            ("hs-weak", Mode::Headset, true, false),
            ("hs-home", Mode::Home, false, false),
            ("att-music", Mode::Compact, true, false),
            ("att-player", Mode::Player, true, false),
        ];
        for (name, mode, m, t) in cases {
            d.media = m.then(|| media.clone());
            d.art = art.as_ref().filter(|_| m).and_then(|a| g.decode(a, 192).ok());
            d.timer = t.then_some((872.0, 1500.0));
            let clock = matches!(name, "watch" | "clock");
            d.stopwatch = clock.then_some((83.4, true));
            d.alarms = if clock { vec![(7, 0), (8, 30), (13, 45)] } else { vec![] };
            d.battery = (name != "hs-idle").then_some((76, mode == Mode::Power));
            d.headset = match name {
                "hs-low" => Some((8, false)),
                "hs-full" => Some((100, true)),
                "hs-weak" => Some((20, false)),
                "hs-charge" | "hs-idle" | "hs-home" => Some((23, true)),
                _ => name.contains("hs").then_some((84, false)),
            };
            for (style, glass) in [("glass", 1.0), ("solid", 0.0)] {
                d.glass = glass > 0.5;
                let (sw, sh, r) = size(mode, &d);
                let a = art_rect(mode, &d).unwrap_or_default();
                let light = if bg == "light" { glass } else { 0.0 };
                let tint = pages(&d).contains(&mode) as u8 as f32;
                let hot = (mode == Mode::Player).then_some(Action::Toggle);
                draw_island(&g, &d, Look { scale, w: sw, h: sh, r, glass, light, tint, attach: name.starts_with("att") as u8 as f32, away: 0.0, press: 0.0, split: match name { "hs-a" => 25.0, "hs-b" => 50.0, "hs-c" => 75.0, _ if side(mode, &d) => 100.0, _ => 0.0 }, art: [a[0] - sw / 2.0, a[1], a[2], a[3]], mode, prev: mode, fade: 1.0, hot }, true)?;
                save(&g, &px, &format!("{dir}/out-{bg}-{style}-{name}.ppm"))?;
            }
        }
        shelf(dir, bg, &data)?;
    }
    Ok(())
}

fn shelf(dir: &str, bg: &str, data: &[u8]) -> Result<()> {
    use crate::shelf::*;
    let scale = 2.0;
    let (w, h) = ((CANVAS.0 * scale) as u32, (CANVAS.1 * scale) as u32);
    let (bw, _, src) = decode_pixels(data, None)?;
    let px: Vec<u8> = (0..h).flat_map(|y| (0..w).map(move |x| (((y % 472) * bw + x) * 4) as usize)).flat_map(|i| src[i..i + 4].to_vec()).collect();
    let mut g = Gfx::new(Target::Offscreen, w, h)?;
    g.set_background(&px);
    let item = |name: &str, info: &str, art: bool| Item { path: name.into(), name: name.into(), info: info.into(), px: None, bmp: std::fs::read(format!("{dir}/art.png")).ok().filter(|_| art).and_then(|a| g.decode(&a, 96).ok()) };
    let items = [item("Obrázok 20-51-07.png", "1,2 MB", true), item("Faktúra december 2026 final.pdf", "184 kB", false), item("Projekty", "Priečinok", false)];
    for (style, glass) in [("glass", 1.0), ("solid", 0.0)] {
        for (name, items, h, hot) in [("drawer", &items[..], 218.0, Some(Hit::Row(1))), ("empty", &items[..0], 158.0, None)] {
            let light = if bg == "light" { glass } else { 0.0 };
            draw(&g, items, "Win+Shift+Z", State { scale, slide: 0.0, h, scroll: 0.0, glass, light, hot })?;
            save(&g, &px, &format!("{dir}/out-{bg}-{style}-{name}.ppm"))?;
        }
    }
    Ok(())
}

/// Puts the frame over its background.
fn save(g: &Gfx, px: &[u8], to: &str) -> Result<()> {
    let mut f = format!("P6 {} {} 255\n", g.w, g.h).into_bytes();
    f.extend(g.read_back()?.chunks(4).zip(px.chunks(4)).flat_map(|(o, b)| {
        let k = 255 - o[3] as u32;
        [2, 1, 0].map(|i| (o[i] as u32 + b[i] as u32 * k / 255).min(255) as u8)
    }));
    std::fs::write(to, f).unwrap();
    Ok(())
}
