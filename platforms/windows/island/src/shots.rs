//! Renders every state over pictures from a folder, for visual review.
use crate::{
    draw_island,
    gfx::*,
    headset::{Device, Kind},
    media::Media,
    shelf::Item,
    view::*,
    Look,
};
use windows::core::Result;

pub fn run(dir: &str) -> Result<()> {
    let art = std::fs::read(format!("{dir}/art.png")).ok();
    // Without a name of the background all of them.
    let only = std::env::args().nth(2);
    for bg in ["dark", "light", "photo"].into_iter().filter(|b| only.as_ref().is_none_or(|o| o == b)) {
        let data = std::fs::read(format!("{dir}/{bg}.png")).expect("background");
        let (w, h, px) = decode_pixels(&data, None)?;
        let scale = w as f32 / CANVAS.0;
        let mut g = Gfx::new(Target::Offscreen, w, h)?;
        g.set_background(&px);
        let media = Media { title: "Midnight City Lights".into(), artist: "Aurora Lane".into(), playing: true, duration: 214.0, position: 83.0, stamp: crate::media::unix_like_now(), ..Default::default() };
        let mut d = Model { sk: true, time: "20:51".into(), date: ["28.", "Dec", "2026"].map(Into::into), hms: [20, 51, 8], volume: 0.62, bars: [0.5, 0.9, 0.65, 1.0, 0.4], glass: true, load: crate::system::Load { cpu: 0.27, gpu: Some(0.82), cpu_temp: Some(54.0), gpu_temp: Some(78.0), ghz: Some(4.24), ram: 0.61, ram_used: 10_300_000_000, disk: 0.43, disk_free: 530_000_000_000, down: 3_400_000.0, up: 182_000.0 }, setting: (7, 0), ring: "Budík 07:00".into(), word_turn: 1.0, ..Default::default() };
        let cases = [
            ("idle", Mode::Compact, false, false),
            ("music", Mode::Compact, true, false),
            ("timer", Mode::Compact, true, true),
            ("track", Mode::Track, true, false),
            ("volume", Mode::Volume, false, false),
            ("power", Mode::Power, false, false),
            ("done", Mode::Ring, false, false),
            ("player", Mode::Main, true, false),
            ("home", Mode::Main, false, false),
            ("hometimer", Mode::Main, false, true),
            ("audio", Mode::Main, true, false),
            ("audio-track", Mode::Track, true, false),
            ("dev1", Mode::Main, true, false),
            ("dev2", Mode::Main, true, false),
            ("dev3", Mode::Main, false, false),
            ("dev5", Mode::Main, true, false),
            ("files", Mode::Files, true, false),
            ("files-over", Mode::Files, true, false),
            ("files-none", Mode::Files, true, false),
            ("system2", Mode::System, true, false),
            ("clocktimer", Mode::Clock, true, true),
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
            ("hs-charge-mic", Mode::Headset, true, false),
            ("att-music", Mode::Compact, true, false),
            ("att-player", Mode::Main, true, false),
            ("pick", Mode::Pick, true, false),
            ("pick-home", Mode::Pick, false, false),
            ("pick-a", Mode::Pick, true, false),
            ("pick-b", Mode::Pick, true, false),
            ("pick-c", Mode::Pick, true, false),
            ("att-pick", Mode::Pick, true, false),
            ("mic", Mode::Compact, false, false),
            ("mic-on-hs", Mode::Compact, true, false),
            ("mic-tip", Mode::Compact, true, false),
            ("att-mic-tip-share", Mode::Compact, false, false),
            ("share", Mode::Compact, false, false),
            ("vpn", Mode::Compact, false, false),
            ("vpn-mic-hs", Mode::Compact, true, false),
            ("vpn-half", Mode::Compact, true, false),
            ("vpn-vtip", Mode::Compact, true, false),
            ("vpn-vtip-share", Mode::Compact, true, false),
            ("peek-music", Mode::Compact, true, false),
            ("peek-share", Mode::Compact, true, false),
            ("att-peek", Mode::Compact, false, false),
            ("muted", Mode::Compact, true, false),
            ("muted-hs", Mode::Compact, true, false),
            ("muted-tip", Mode::Compact, true, false),
            ("muted-mic-tip", Mode::Compact, true, false),
            ("muted-main", Mode::Main, true, false),
            ("muted-system", Mode::System, true, false),
            ("offer", Mode::Offer, true, false),
            ("offer-vpn-mic", Mode::Offer, true, false),
            ("shot", Mode::Shot, true, false),
            ("shot-tall", Mode::Shot, true, false),
            ("note", Mode::Note, true, false),
            ("note-none", Mode::Note, true, false),
            ("note-box", Mode::Note, true, false),
            ("leave", Mode::Leave, true, false),
            ("leave-idle", Mode::Compact, false, false),
            ("leave-music", Mode::Compact, true, false),
            ("leave-share", Mode::Compact, true, false),
            ("leave-share-mic-hs-vpn", Mode::Compact, true, true),
            ("leave-long-share", Mode::Compact, false, false),
            ("leave-long-off", Mode::Compact, true, false),
            ("leave-nap", Mode::Compact, false, false),
            ("leave-long-main-mic", Mode::Main, true, false),
            ("leave-share-system", Mode::System, true, false),
            ("share-timer", Mode::Compact, true, true),
            ("att-vpn-share-mic", Mode::Compact, true, false),
            ("vpn-share-mic-main", Mode::Main, true, false),
            ("many-vpn-mic", Mode::Main, true, false),
            ("many-vpn-mic-half", Mode::Main, true, false),
            ("many-vpn-mic-end", Mode::Main, false, false),
            ("solo-mic", Mode::Main, true, false),
            ("system-vpn-mic", Mode::System, true, false),
            ("share-mic-on", Mode::Compact, true, true),
            ("share-mic-on-main", Mode::Main, true, false),
            ("song", Mode::Music, true, false),
            ("song-words", Mode::Music, true, false),
            ("song-words-turn", Mode::Music, true, false),
            ("call-page", Mode::Call, true, false),
            ("call-crowd", Mode::Call, true, false),
            ("call-new-mic", Mode::Call, true, false),
            ("call-rest", Mode::Compact, true, false),
            ("call-crowd-share-mic-hs-vpn", Mode::Compact, true, true),
            ("att-call-vpn-mic-hs", Mode::Compact, true, false),
            ("att-vpn-mic-hs-idle", Mode::Compact, false, false),
            ("dev3-call-vpn-mic-focus-share", Mode::Main, true, false),
            ("call-pick", Mode::Pick, true, false),
            ("call-orbs", Mode::Call, true, false),
            ("song-words-orbs", Mode::Music, true, false),
            ("att-orbs-call-song", Mode::System, true, false),
            ("call-zones", Mode::Call, true, false),
            ("call-files-zones-orbs", Mode::Files, true, false),
            ("focus", Mode::Focus, true, false),
            ("toast-vpn-mic-hs", Mode::Toast, true, false),
            ("toast-open", Mode::Toast, true, false),
            ("toast-short", Mode::Toast, true, false),
            ("toast-private-share", Mode::Toast, true, false),
            ("track-vpn-mic-hs", Mode::Track, true, false),
        ];
        for (name, mode, m, t) in cases {
            d.media = m.then(|| media.clone());
            if let Some(m) = d.media.as_mut().filter(|_| name.starts_with("audio")) {
                (m.title, m.artist) = ("Hlasová správa z chatu".into(), String::new());
            }
            let all = [("Razer Barracuda X Chroma", 84, false, Kind::Audio), ("AirPods Pro", 70, false, Kind::Audio), ("Puzdro", 15, true, Kind::Case), ("MX Master 3", 12, false, Kind::Mouse), ("Klávesnica", 55, false, Kind::Keyboard)];
            let n = if name.starts_with("many") { 3 } else { name.strip_prefix("dev").map_or(0, |n| n[..1].parse().unwrap()) };
            d.roll = if name.ends_with("half") { 1.4 } else if name.ends_with("end") { 3.0 } else { 0.0 };
            d.devices = all[..n].iter().map(|a| Device { name: a.0.into(), level: (a.1, a.2), kind: a.3 }).collect();
            let item = |name: &str, info: &str, pic: bool| Item { path: name.into(), name: name.into(), info: info.into(), px: None, bmp: art.as_ref().filter(|_| pic).and_then(|a| g.decode(a, 128).ok()) };
            d.shelf.items = if name.starts_with("files") && name != "files-none" {
                vec![item("Obrázok 20-51-07.png", "1,2 MB", true), item("Faktúra december 2026 final.pdf", "184 kB", false), item("Projekty", "Priečinok", false), item("Prezentácia.pptx", "8,4 MB", false), item("foto.jpg", "3,1 MB", true), item("x", "1 B", false)]
            } else {
                vec![]
            };
            if mode == Mode::Toast {
                let n = crate::notify::Note { id: 1, app: "Discord".into(), aumid: "x".into(), title: "Zuzana (#herna, Ultra)".into(), body: if name == "toast-short" { "Ideš hrať?" } else { "Čau, o koľkej dnes začíname? Marek vraj príde až po deviatej, tak som myslela, že zatiaľ dáme jednu hru vo dvojici a potom sa pridá aj on s Ďurom." }.into(), icon: None, came: std::time::Instant::now() };
                let mut t = crate::view::Toast::new(&g, &n, None, name.contains("private"), true);
                t.open = name == "toast-open";
                d.toast = Some(t);
            }
            d.shelf.over = name == "files-over";
            d.shelf.hotkey = "Win+Shift+Z".into();
            d.load.gpu_temp = (name != "system2").then_some(78.0);
            d.load.cpu_temp = (name != "system2").then_some(54.0);
            d.art = art.as_ref().filter(|_| m).and_then(|a| g.decode(a, 192).ok());
            d.timer = t.then_some((872.0, 1500.0));
            let clock = matches!(name, "watch" | "clock" | "clocktimer");
            d.stopwatch = clock.then_some((83.4, true));
            d.alarms = if clock { vec![(7, 0), (8, 30), (13, 45)] } else { vec![] };
            d.battery = (name != "hs-idle" && !matches!(name, "player" | "solo-mic" | "dev1" | "dev2" | "dev3" | "audio" | "home")).then_some((76, mode == Mode::Power));
            d.headset = match name {
                "hs-low" => Some((8, false)),
                "hs-full" => Some((100, true)),
                "hs-weak" => Some((20, false)),
                "hs-charge" | "hs-charge-mic" | "hs-idle" => Some((23, true)),
                _ => name.contains("hs").then_some((84, false)),
            };
            d.mic = if name.contains("mic") { vec!["Discord".into(), "Google Chrome".into(), "Medal".into()] } else { vec![] };
            d.leave = name.starts_with("leave").then_some((if name.contains("long") { 5058.0 } else { 872.0 }, if name.contains("off") { 2 } else if name.contains("nap") { 3 } else { 1 }));
            d.offer = if name == "offer" { 5 } else { 1 };
            d.shot = name.starts_with("shot").then(|| {
                let (w, h) = if name == "shot-tall" { (60, 200) } else { (320, 180) };
                let px: Vec<u8> = (0..w * h).flat_map(|i| if i / w < h / 9 { [236, 230, 228, 255] } else if (i / w / 14) % 2 == 0 && i % w > w / 8 && i % w < w * 5 / 8 { [120, 112, 104, 255] } else { [252, 250, 250, 255] }).collect();
                Shot { path: "a.png".into(), size: "1 280 × 720".into(), bmp: g.bitmap(w, h, &px).ok(), px: (w, h, px), send: name == "shot" }
            });
            d.note = if name == "note-box" { "Rozbalené\nfotky z Vianoc 2026".into() } else if name == "note" { "Faktúra č. 2026-118, Kaviareň Pod lipou".into() } else { String::new() };
            (d.attached, d.bubbles, d.zones) = (name.starts_with("att"), name.contains("orbs"), name.contains("zones"));
            d.words = name.contains("words").then(|| ["Mesto spí a my ideme ďalej".into(), "Svetlá nad riekou horia do rána".into(), "a nikto nevie, kam sa vraciame".into()]);
            d.word_turn = if name.ends_with("turn") { 0.4 } else { 1.0 };
            let mode_on = Focus { id: "focus".into(), name: "Sústredenie".into(), icon: crate::icons::of_mode("target"), color: [0.55, 0.48, 1.0] };
            d.focus = name.contains("focus").then(|| mode_on.clone());
            d.focus_news = Some((mode_on, true));
            d.call = name.contains("call").then(|| {
                let all = ["Zuzana", "Marek Kováč", "ja", "Ďuro", "Peter", "Lucia", "Tomáš", "Eva"];
                let n = if name.contains("crowd") { 8 } else { 4 };
                let people = all[..n].iter().enumerate().map(|(i, p)| Face { id: format!("{}", i * 7919), name: p.to_string(), me: i == 2, glow: (i == 1) as u8 as f32, speaks: i == 1, mute: i == 0, deaf: i == 3, bmp: art.as_ref().filter(|_| i == 1).and_then(|a| g.decode(a, 64).ok()), ..Default::default() }).collect();
                Call { name: if name.contains("new") { String::new() } else { "Herňa".into() }, secs: 754.0, people, mute: name.contains("crowd"), known: !name.contains("new"), ask: true, ..Default::default() }
            });
            d.mic_muted = name.contains("muted");
            d.voice = name.contains("mic-on") as u8 as f32;
            (d.tip, d.sharing) = (name.contains("tip"), name.contains("share"));
            d.tip_w = tip_width(&g, &d);
            d.vpn = if name.contains("vpn") { if name.contains("vtip") || name.starts_with("many") { vec!["ultralabs-mgmt".into(), "Domov".into()] } else { vec!["Praca".into()] } } else { vec![] };
            d.vpn_time = d.vpn.iter().enumerate().map(|(i, _)| ["23 h 48 min", "12 min"][i].into()).collect();
            d.vpn_turn = if name == "many-vpn-mic-end" { 1.0 } else { 0.0 };
            d.vpn_tip = name.contains("vtip");
            d.tip &= !d.vpn_tip;
            d.vpn_tip_w = vpn_tip_width(&g, &d);
            for (style, glass) in [("glass", 1.0), ("solid", 0.0)] {
                d.glass = glass > 0.5;
                let (sw, sh, r) = size(mode, &d);
                let a = art_rect(mode, &d).unwrap_or_default();
                let light = if bg == "light" { glass } else { 0.0 };
                let tint = expanded(mode) as u8 as f32;
                let hot = match mode {
                    Mode::Main => Some(Action::Toggle),
                    Mode::Files => Some(Action::RemoveFile(1)),
                    _ => None,
                };
                draw_island(&g, &d, Look { scale, w: sw, h: sh, r, glass, light, tint, attach: name.starts_with("att") as u8 as f32, away: name.contains("peek") as u8 as f32, peek: name.contains("peek") as u8 as f32, press: 0.0, spread: match name { "pick-a" => 15.0, "pick-b" => 40.0, "pick-c" => 75.0, _ if mode == Mode::Pick => 100.0, _ => 0.0 }, lit: [0.0, 0.0, (mode == Mode::Pick) as u8 as f32, 0.0, 0.0], orbs: { let mut o = [[0.0; 3]; MOST]; orbs(mode, &d).into_iter().for_each(|(p, c)| o[place_of(p)] = [c.0, c.1, 100.0]); o }, zones: d.zones as u8 as f32, split: match name { "hs-a" => 25.0, "hs-b" => 50.0, "hs-c" => 75.0, _ if side(mode, &d) => 100.0, _ => 0.0 }, side: [side_size(&d).0, side_size(&d).1], tip: d.tip as u8 as f32, left_split: match name { "vpn-half" => 40.0, _ if left(mode, &d) => 100.0, _ => 0.0 }, left: [left_size(&d).0, left_size(&d).1], left_tip: d.vpn_tip as u8 as f32, pour: (d.sharing || d.leave.is_some()) as u8 as f32, warm: !d.sharing as u8 as f32, art: [a[0] - sw / 2.0, a[1], a[2], a[3]], mode, prev: mode, fade: 1.0, hot }, true)?;
                save(&g, &px, &format!("{dir}/out-{bg}-{style}-{name}.ppm"))?;
            }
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
