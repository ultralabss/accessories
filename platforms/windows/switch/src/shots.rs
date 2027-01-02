//! Puts the box over a picture of a desktop, for visual review.
use crate::{config::Kind, stage, wheel, draw::*, gfx::*, order::Pick, surface::consts, view, view::*};
use windows::core::Result;

const S: f32 = 1.5;

fn app_icon(n: usize) -> (u32, u32, Vec<u8>) {
    let c = [[0x35, 0x9c, 0xff], [0x30, 0xc4, 0x6a], [0xff, 0x7a, 0x3c], [0xc0, 0x5c, 0xf0], [0xf2, 0x48, 0x5c], [0x28, 0xb8, 0xc8], [0xf5, 0xb8, 0x2e], [0x5a, 0x62, 0x70]][n % 8];
    let mut px = vec![0u8; 192 * 192 * 4];
    for y in 0..192i32 {
        for x in 0..192i32 {
            let q = |v: i32| ((v - 96).abs() as f32 - 46.0).max(0.0);
            let a = (0.5 - (q(x).hypot(q(y)) - 46.0)).clamp(0.0, 1.0);
            let ring = ((x as f32 - 96.0).hypot(y as f32 - 96.0) - 30.0).abs() < 8.0;
            let i = ((y * 192 + x) * 4) as usize;
            for k in 0..3 {
                px[i + k] = (if ring { 255.0 } else { c[2 - k] as f32 * (1.12 - y as f32 / 800.0) }.min(255.0) * a) as u8;
            }
            px[i + 3] = (a * 255.0) as u8;
        }
    }
    (192, 192, px)
}
/// A window with a title bar and some lines of text.
fn page(n: isize) -> (u32, u32, Vec<u8>) {
    let dark = n % 2 == 0;
    let px = (0..240 * 150).flat_map(|i| {
        let (x, y) = (i % 240, i / 240);
        let line = y > 24 && y % 14 < 5 && x > 16 && x < 100 + (y * 7 + n as i32 * 31) % 120;
        let v = if y < 16 { 60 } else if line { 130 } else if dark { 30 } else { 240 };
        [v, v, v, 255u8]
    });
    (240, 150, px.collect())
}

pub fn run(dir: &str) -> Result<()> {
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok()? };
    let names = ["Opera GX", "Discord", "Spotify", "Visual Studio Code", "Prieskumník", "Steam", "Nastavenia", "Poznámkový blok"];
    let list = |n: usize| (0..n).map(|k| (k.to_string(), names[k % 8].to_string(), [3, 1, 1, 7, 2, 1, 1, 1][k % 8], k as isize)).collect::<Vec<_>>();
    // Name, programs, choice, how far the windows are out, visibility.
    let cases = [
        ("apps", 8, Pick { app: 3, window: None }, 0.0, 1.0),
        ("windows", 8, Pick { app: 0, window: Some(1) }, 1.0, 1.0),
        ("way", 8, Pick { app: 0, window: Some(0) }, 0.55, 1.0),
        ("many", 8, Pick { app: 3, window: Some(6) }, 1.0, 1.0),
        ("one", 1, Pick { app: 0, window: None }, 0.0, 1.0),
        ("full", 26, Pick { app: 19, window: None }, 0.0, 1.0),
        ("coming", 5, Pick { app: 1, window: None }, 0.0, 0.4),
        ("previews", 6, Pick { app: 1, window: None }, 0.0, 1.0),
        ("previews-two", 11, Pick { app: 3, window: Some(1) }, 1.0, 1.0),
        ("wheel", 9, Pick { app: 1, window: None }, 0.0, 1.0),
        ("wheel-way", 9, Pick { app: 1, window: None }, 0.0, 1.0),
        ("wheel-two", 2, Pick { app: 1, window: None }, 0.0, 1.0),
        ("wheel-four", 4, Pick { app: 3, window: Some(1) }, 1.0, 1.0),
        ("wheel-coming", 9, Pick { app: 1, window: None }, 0.0, 0.5),
        ("wheel-full", 24, Pick { app: 5, window: None }, 0.0, 1.0),
        ("solid", 8, Pick { app: 3, window: None }, 0.0, 1.0),
    ];
    for back in ["dark", "light"] {
        let (w, h, px) = decode_pixels(&std::fs::read(format!("{dir}/{back}.png")).expect("background"), None)?;
        let light = (back == "light") as u8 as f32;
        for (name, n, pick, shown, x) in cases {
            let apps = list(n);
            let mut plan = Plan::new(n, (w as f32 / S, h as f32 / S), if name.starts_with("previews") { Kind::Previews } else if name.starts_with("wheel") { Kind::Wheel } else { Kind::Icons });
            plan.out = shown;
            let ats = view::row(&[1.6, 0.7, 1.9, 1.5, 1.7, 1.3, 1.6][..if pick.app == 0 { 3 } else { 7 }]);
            let titles = ["GitHub – ultralabss/accessories", "YouTube", "Dokumentácia Windows API", "main.rs", "Terminál", "README.md", "Nastavenia"];
            let cards: Vec<Card> = ats.iter().enumerate().map(|(k, at)| Card { at: *at, title: titles[k].into(), icon: apps[pick.app].0.clone(), key: k as isize }).collect();
            let r = plan.icon(pick.app);
            let mark2 = pick.window.map_or([0.0; 2], |k| ats[k]);
            let width = plan.width(if pick.window.is_some() { view::span(&ats) } else { 0.0 });
            let scroll = pick.window.map_or(0.0, |_| plan.scroll_to(mark2, view::span(&ats), 0.0));
            let look = Look { plan: &plan, apps: &apps, cards: &cards, pick, mark: [r[0], r[1], r[2]], mark2, scroll, shown, width, turn: if name == "wheel-way" { 1.42 } else { pick.app as f32 }, sk: true };
            let glass = (name != "solid" && plan.wheel.is_none()) as u8 as f32;
            let li = light * glass;
            let (k, a) = view::pose(x, true);
            let mut g = Gfx::new(Target::Offscreen, w, h)?;
            g.set_background(&px);
            let i = Ink::new(g, S);
            let bmp = |(w, h, px): (u32, u32, Vec<u8>)| i.g.bitmap(w, h, &px).ok();
            let scale = plan.wheel.map_or(1.0, |w| w.scale() * S);
            let face = |k: usize| {
                let icon = app_icon(k);
                let window = if k == 2 { view::stand_in(Some(&icon)) } else { page(k as isize) };
                wheel::face(&i, scale, &bmp(window)?, k != 2, bmp(icon).as_ref()).ok()
            };
            let (k, a) = if plan.wheel.is_some() { view::pose_full(x, true) } else { (k, a) };
            i.g.frame(consts(plan.shape(k, width, shown, a), S, glass, li), true, |_| {
                i.view(View::around(k, plan.centre()));
                view::draw(
                    &i,
                    &look,
                    li,
                    &|p| {
                        let (w, h, px) = app_icon(p.parse().unwrap());
                        i.g.bitmap(w, h, &px).ok()
                    },
                    // The third one is minimized.
                    &|k| {
                        let (w, h, px) = if k == 2 { view::stand_in(Some(&app_icon(pick.app))) } else { page(k) };
                        i.g.bitmap(w, h, &px).ok().map(|b| (b, k != 2))
                    },
                    plan.wheel.map(|_| view::Faces {
                        back: bmp(stage::bake(&(w, h, px.clone()), [0.0, 0.0, 1.0, 1.0], [0; 4])),
                        tone: stage::tone(&app_icon(pick.app)),
                        zoom: k,
                        face: &face,
                        frame: wheel::frame(&i, scale, active()).ok(),
                        shade: wheel::shade(&i, scale).ok(),
                    }),
                )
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
