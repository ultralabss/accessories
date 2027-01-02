//! Puts the bar, dock and panels over a picture of a desktop, for visual review.
use crate::{badge::Badge, bar, config::Edge, dock::*, draw::*, gfx::*, pop::*, status::*, surface::*, tray::Icon, weather::*};
use std::collections::HashMap;
use windows::{core::Result, Win32::Foundation::*};

const S: f32 = 1.5;

/// A plain coloured app icon.
pub fn app_icon(n: usize) -> (u32, u32, Vec<u8>) {
    let c = [[0x35, 0x9c, 0xff], [0x30, 0xc4, 0x6a], [0xff, 0x7a, 0x3c], [0xc0, 0x5c, 0xf0], [0xf2, 0x48, 0x5c], [0x28, 0xb8, 0xc8], [0xf5, 0xb8, 0x2e], [0x5a, 0x62, 0x70]][n % 8];
    let mut px = vec![0u8; 128 * 128 * 4];
    for y in 0..128 {
        for x in 0..128 {
            let q = |v: i32| ((v - 64).abs() as f32 - 28.0).max(0.0);
            let d = q(x).hypot(q(y)) - 30.0;
            let a = (0.5 - d).clamp(0.0, 1.0);
            let ring = ((x as f32 - 64.0).hypot(y as f32 - 64.0) - 20.0).abs() < 5.0;
            for k in 0..3 {
                let v = if ring { 255.0 } else { c[2 - k] as f32 * (1.12 - y as f32 / 420.0) };
                px[((y * 128 + x) * 4) as usize + k] = (v.min(255.0) * a) as u8;
            }
            px[((y * 128 + x) * 4) as usize + 3] = (a * 255.0) as u8;
        }
    }
    (128, 128, px)
}

pub struct Desk {
    w: u32,
    h: u32,
    back: Vec<u8>,
    px: Vec<u8>,
}
impl Desk {
    pub fn surface(&self, a: [f32; 4], light: f32) -> Result<Surface> {
        let area = RECT { left: (a[0] * S) as i32, top: (a[1] * S) as i32, right: ((a[0] + a[2]) * S) as i32, bottom: ((a[1] + a[3]) * S) as i32 };
        let mut s = Surface::new(HWND::default());
        let mut g = Gfx::new(Target::Offscreen, width(area) as u32, height(area) as u32)?;
        let mut cut = vec![];
        for y in area.top..area.bottom {
            let i = ((y as u32 * self.w + area.left as u32) * 4) as usize;
            cut.extend_from_slice(&self.back[i..i + width(area) as usize * 4]);
        }
        g.set_background(&cut);
        (s.area, s.s, s.ink, s.light) = (area, S, Some(Ink::new(g, S)), Spring::at(light));
        Ok(s)
    }
    pub fn open(dir: &str, back: &str) -> Result<Desk> {
        let (w, h, px) = decode_pixels(&std::fs::read(format!("{dir}/{back}.png")).expect("background"), None)?;
        Ok(Desk { w, h, back: px.clone(), px })
    }
    pub fn save(&self, to: &str) {
        let mut f = format!("P6 {} {} 255\n", self.w, self.h).into_bytes();
        f.extend(self.px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]));
        std::fs::write(to, f).unwrap();
    }
    pub fn put(&mut self, s: &Surface) -> Result<()> {
        let o = s.ink.as_ref().unwrap().g.read_back()?;
        let w = width(s.area) as usize;
        for (n, p) in o.chunks(4).enumerate() {
            let i = ((s.area.top as usize + n / w) * self.w as usize + s.area.left as usize + n % w) * 4;
            for k in 0..3 {
                self.px[i + k] = (p[k] as u32 + self.px[i + k] as u32 * (255 - p[3] as u32) / 255).min(255) as u8;
            }
        }
        Ok(())
    }
}

pub fn run(dir: &str) -> Result<()> {
    if let Some(c) = std::env::var("ULTRA_TEST_ACCENT").ok().and_then(|v| u32::from_str_radix(&v, 16).ok()) {
        set_accent([(c >> 16) as u8, (c >> 8) as u8, c as u8]);
    }
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    let hour = |hour, temp, s: &str| Hour { hour, temp, symbol: s.into() };
    let tray = (0..4).map(|i| Icon { hwnd: i, uid: 1, tip: "Discord".into(), px: Some(app_icon(i as usize + 3)), ..Default::default() }).collect();
    let model = |win: bool, tray: Vec<Icon>| bar::Model {
        sk: true,
        tray,
        vpn_lit: 1.0,
        open: !win,
        tray_menu: win,
        win_panel: win,
        player: win.then(|| bar::Player { app: "Spotify".into(), icon: Some(std::sync::Arc::new(app_icon(1))), art: Some(std::sync::Arc::new(app_icon(3))), title: "Threshold Glow".into(), artist: "Interwave".into(), playing: true, rev: 1 }),
        lang: Some("SLK".into()),
        status: Status { net: Net::Cable, wifi: Some(true), accent: None, done: 0,
            networks: [("Doma 5G", 92, true, true), ("Praca", 60, true, false), ("Kaviareň Hosť", 48, false, false)].map(|(n, signal, known, on)| crate::wlan::Network { name: n.into(), signal, profile: known.then(|| n.into()), on }).into(),
             bluetooth: Some(true), devices: vec![("AirPods Pro".into(), true), ("MX Master 3S".into(), true), ("Xbox Wireless Controller".into(), false)], mic_muted: Some(false), dark: true, vpn: Some("ultralabs-mgmt".into()), airplane: Some(false), outputs: ["Slúchadlá (Razer Barracuda X Chroma)", "LG ULTRAGEAR (NVIDIA High Definition Audio)", "Reproduktory (Realtek)"].iter().enumerate().map(|(i, n)| crate::output::Output { id: i.to_string(), name: n.to_string(), on: i == 0 }).collect() },
        volume: Some((0.62, false)),
        mix: crate::mixer::Mix { routes: true, apps: [("Spotify", 0.55, false, Some("2")), ("Discord", 0.9, false, Some("0")), ("Opera GX Internet Browser", 0.7, true, None), ("VALORANT", 0.4, false, None)].map(|(n, v, muted, to)| crate::mixer::App { key: n.into(), name: n.into(), volume: v, muted, to: to.map(Into::into) }).into() },
        mix_of: "Discord".into(),
        modes: crate::modes::Modes {
            list: [("target", "Sústredenie"), ("moon", "Nerušiť"), ("briefcase", "Práca"), ("person", "Čas pre seba"), ("gamepad", "Hranie"), ("bed", "Spánok"), ("screen", "Prezentácia"), ("book", "Štúdium")].map(|(i, n)| crate::modes::Mode { id: n.into(), icon: i.into(), name: n.into() }).into(),
            on: Some(0),
            until: 1,
            left: Some(47),
            by_hand: true,
            time: 1,
            ..Default::default()
        },
        awake: true,
        awake_for: 3,
        awake_left: Some(47),
        battery: None,
        bright: Some(0.4),
        weather: Some(Weather::Ready(vec![hour(0, -2.0, "partlycloudy_night"), hour(1, -2.4, "partlycloudy_night"), hour(2, -3.0, "clearsky_night"), hour(3, -3.0, "fog"), hour(4, -1.0, "cloudy"), hour(5, 0.4, "lightsnow"), hour(6, 1.0, "rain")])),
        date: "Ut 29 12".into(),
        time: "00:52".into(),
        vpn: crate::vpn::Menu::new(true),
        day: Default::default(),
        ..Default::default()
    };
    let mac = model(false, tray);
    let win = model(true, (0..7).map(|i| Icon { hwnd: i, uid: 1, tip: "Discord".into(), px: Some(app_icon(i as usize)), ..Default::default() }).collect());
    let m = &mac;
    let icons: HashMap<String, _> = (0..9).map(|i| (i.to_string(), app_icon(i))).collect();
    let item = |t: &str, on, off, sub: bool| crate::pop::Item { id: 0, text: t.into(), on, off, sub: if sub { vec![Default::default()] } else { vec![] }, ..Default::default() };
    let menu = vec![item("Razer Central", false, false, false), item("Razer Cortex", false, false, true), item("Razer Axon", true, false, false), item("", false, false, false), item("Check for Updates", false, true, false), item("Exit All Apps", false, false, false)];
    let cases: [(&str, Edge, bool, bool, bool, f32, Option<Content>); 14] = [
        ("modes", Edge::Bottom, false, false, true, 0.0, Some(Content::Modes)),
        ("appout", Edge::Bottom, false, false, true, 0.0, Some(Content::AppOutput)),
        ("awake", Edge::Bottom, false, false, true, 0.0, Some(Content::Awake)),
        ("win", Edge::Bottom, true, false, true, 0.0, Some(Content::Control)),
        ("wintray", Edge::Bottom, true, false, true, 0.0, Some(Content::Tray)),
        ("corner", Edge::Bottom, false, false, true, 1.0, Some(Content::Control)),
        ("rest", Edge::Bottom, false, false, true, 0.0, Some(Content::Weather)),
        ("solid", Edge::Bottom, false, false, false, 1.0, Some(Content::Bluetooth)),
        ("attached", Edge::Bottom, false, true, true, 0.0, Some(Content::Outputs)),
        ("dock", Edge::Bottom, true, false, true, 1.0, Some(Content::Control)),
        ("left", Edge::Left, true, false, true, 1.0, Some(Content::Network)),
        ("right", Edge::Right, true, false, true, 0.0, Some(Content::Menu(menu))),
        ("rightcorner", Edge::Right, false, false, true, 1.0, None),
        ("grow", Edge::Bottom, false, false, true, 0.5, None),
    ];
    // Every icon once, large enough to see a mistake.
    let sheet = Ink::new(Gfx::new(Target::Offscreen, 960, 400)?, 1.0);
    let all = [crate::icons::WIFI, crate::icons::WIFI_OFF, crate::icons::ETHERNET_PORT, crate::icons::UNPLUG, crate::icons::VOLUME_2, crate::icons::VOLUME_1, crate::icons::VOLUME, crate::icons::VOLUME_X, crate::icons::BLUETOOTH, crate::icons::BLUETOOTH_OFF, crate::icons::BLUETOOTH_CONNECTED, crate::icons::SEARCH, crate::icons::SLIDERS_HORIZONTAL, crate::icons::CHEVRON_LEFT, crate::icons::CHEVRON_RIGHT, crate::icons::SUN, crate::icons::MOON, crate::icons::CLOUD, crate::icons::CLOUD_SUN, crate::icons::CLOUD_MOON, crate::icons::CLOUD_RAIN, crate::icons::CLOUD_DRIZZLE, crate::icons::CLOUD_SNOW, crate::icons::CLOUD_LIGHTNING, crate::icons::CLOUD_FOG, crate::icons::MAP_PIN, crate::icons::MIC, crate::icons::MIC_OFF, crate::icons::LAYOUT_GRID, crate::icons::PLANE, crate::icons::SHIELD_CHECK, crate::icons::SUNSET, crate::icons::PERSON, crate::icons::SHARE, crate::icons::LOCK, crate::icons::SETTINGS, crate::icons::CHECK, crate::icons::SPEAKER, crate::icons::CAMERA];
    sheet.g.frame(consts(Shape { rect: [0.0, 0.0, 960.0, 400.0], r: 0.0, alpha: 1.0, ..Default::default() }, 1.0, 0.0, 0.0), true, |_| {
        for (n, p) in all.into_iter().enumerate() {
            sheet.icon(p, ((n % 10) as f32 * 96.0 + 48.0, (n / 10) as f32 * 96.0 + 48.0), 64.0, 4.0, WHITE, 1.0);
        }
    })?;
    let mut f = b"P6 960 400 255\n".to_vec();
    f.extend(sheet.g.read_back()?.chunks(4).flat_map(|p| [p[2], p[1], p[0]]));
    std::fs::write(format!("{dir}/out-icons.ppm"), f).unwrap();

    for back in ["dark", "light"] {
        let (w, h, px) = decode_pixels(&std::fs::read(format!("{dir}/{back}.png")).expect("background"), None)?;
        let light = (back == "light") as u8 as f32;
        let mut d = Desk { w, h, back: px.clone(), px };
        let mut left = 30.0;
        for (n, menu) in crate::vpn::Menu::samples().into_iter().enumerate() {
            let m = bar::Model { sk: true, vpn: menu, ..Default::default() };
            let (pw, ph, pr) = Content::Vpn.size(&m, |_, _, _| 0.0);
            // The one that rolls goes below.
            let (x, y) = if n == 4 { (30.0 + pw + 14.0, 330.0) } else { (left, 30.0) };
            let s = d.surface([x - 24.0, y - 24.0, pw + 48.0, ph + 48.0], light)?;
            let shape = Shape { rect: [24.0, 24.0, pw, ph], r: pr, attached: false, alpha: 1.0, tint: 1.0 };
            let hot = [Some(crate::vpn::Act::Row(2)), None, Some(crate::vpn::Act::Copy), None, None][n].map(Act::InVpn);
            let mut f = crate::controls::Feels::default();
            f.step(0.0, true, Content::Vpn.buttons(&m).into_iter().map(|b| (b.0, crate::pop::lit(b.0, &m, true))), hot);
            s.frame(shape, 1.0, true, |i, li| {
                let v = View { k: 1.0, x: 24.0, y: 24.0 };
                i.view(v);
                crate::pop::draw(i, v, &Content::Vpn, &m, (pw, ph), &f, li, 1.0, &[])
            })?;
            d.put(&s)?;
            left = x + pw + 14.0;
        }
        let mut f = format!("P6 {} {} 255\n", d.w, d.h).into_bytes();
        f.extend(d.px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]));
        std::fs::write(format!("{dir}/out-vpn-{back}.ppm"), f).unwrap();
        let _ = h;
    }
    for back in ["dark", "light"] {
        let mut d = Desk::open(dir, back)?;
        let light = (back == "light") as u8 as f32;
        for (n, day) in crate::day::Panel::samples().into_iter().enumerate() {
            let c = if n == 4 { Content::Calendars } else { Content::Day };
            let m = bar::Model { sk: true, day, ..Default::default() };
            let (pw, ph, pr) = c.size(&m, |_, _, _| 0.0);
            let (x, y) = [(20.0, 20.0), (380.0, 20.0), (740.0, 20.0), (1100.0, 20.0), (380.0, 520.0)][n];
            if (x + pw + 24.0) * S > d.w as f32 || (y + ph + 24.0) * S > d.h as f32 {
                continue;
            }
            let s = d.surface([x - 20.0, y - 20.0, pw + 40.0, ph + 40.0], light)?;
            let hot = [Some(crate::day::Act::Open(3)), Some(crate::day::Act::After), None, None, Some(crate::day::Act::Add)][n].map(Act::InDay);
            let mut f = crate::controls::Feels::default();
            f.step(0.0, true, c.buttons(&m).into_iter().map(|b| (b.0, false)), hot);
            let still: Vec<Still> = m.day.pictures(|k, p| s.bitmap(k, 0, p)).into_iter().map(|b| (b, None, 1.0)).collect();
            s.frame(Shape { rect: [20.0, 20.0, pw, ph], r: pr, attached: false, alpha: 1.0, tint: 1.0 }, 1.0, true, |i, li| {
                let v = View { k: 1.0, x: 20.0, y: 20.0 };
                i.view(v);
                crate::pop::draw(i, v, &c, &m, (pw, ph), &f, li, 1.0, &still)
            })?;
            d.put(&s)?;
        }
        d.save(&format!("{dir}/out-day-{back}.ppm"));
    }
    if std::env::var_os("ULTRA_DAY_SHOTS").is_some() {
        return Ok(());
    }
    if std::env::var_os("ULTRA_VPN_SHOTS").is_some() {
        return Ok(());
    }

    let only = std::env::var("ULTRA_ONLY").ok();
    for back in ["dark", "light"] {
        let (w, h, px) = decode_pixels(&std::fs::read(format!("{dir}/{back}.png")).expect("background"), None)?;
        let light = (back == "light") as u8 as f32;
        // The control centre on its way to the sound devices.
        let mut d = Desk { w, h, back: px.clone(), px: px.clone() };
        for (n, t) in [0.0f32, 0.12, 0.3, 0.5, 0.75, 0.97].into_iter().enumerate() {
            let s = d.surface([10.0 + 232.0 * (n % 6) as f32, 10.0, 400.0f32.min(w as f32 / S - 10.0 - 232.0 * n as f32), 480.0], light)?;
            let (a, b) = (Content::Control.size(&m, |_, _, _| 0.0), Content::Outputs.size(&m, |_, _, _| 0.0));
            let mid = |x: f32, y: f32| (x + (y - x) * t) * 0.65;
            let view = View { k: 0.65, x: 12.0, y: 12.0 };
            let (pw, ph) = (mid(a.0, b.0), mid(a.1, b.1));
            let shape = Shape { rect: [12.0, 12.0, pw, ph], r: mid(a.2, b.2), attached: false, alpha: 1.0, tint: 1.0 };
            let mut list = tiles(&m, None, view, 1.0);
            stretch(&mut list, view, (pw / 0.65, ph / 0.65), a);
            s.frame_tiles(shape, 1.0, t, &list, true, |i, li| {
                i.view(view);
                let c = if t < 0.4 { Content::Control } else { Content::Outputs };
                crate::pop::draw(i, view, &c, &m, (b.0, b.1), &crate::controls::Feels::default(), li, if t < 0.4 { 1.0 - t * 2.2 } else { t }, &[])
            })?;
            d.put(&s)?;
        }
        let mut f = format!("P6 {} {} 255\n", d.w, d.h).into_bytes();
        f.extend(d.px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]));
        std::fs::write(format!("{dir}/out-{back}-morph.ppm"), f).unwrap();
        // Tray icons on their way in, and names of every length on the small buttons.
        let mut d = Desk { w, h, back: px.clone(), px: px.clone() };
        for right in [true, false] {
            let ink = d.surface([0.0, 0.0, 10.0, 10.0], 0.0)?;
            let measure = |s: &str, z, b| ink.ink.as_ref().unwrap().g.text_width(s, z, b);
            let form = bar::Form::Line;
            let open = bar::layout(&m, form, 900.0, measure);
            let shut = bar::Model { open: false, tray: m.tray.clone(), lang: m.lang.clone(), status: m.status.clone(), weather: m.weather.clone(), date: m.date.clone(), time: m.time.clone(), ..Default::default() };
            let closed = bar::layout(&shut, form, 900.0, measure);
            for (n, p) in [1.0f32, 0.8, 0.55, 0.3, 0.1, 0.0].into_iter().enumerate() {
                let len = closed.size.0 + (open.size.0 - closed.size.0) * p;
                let x = if right { 20.0 + open.size.0 - len } else { 40.0 + open.size.0 };
                let s = d.surface([if right { 0.0 } else { 20.0 + open.size.0 }, 6.0 + 48.0 * n as f32, 460.0, 46.0], light)?;
                let r = [if right { x } else { 20.0 }, 8.0, len, bar::LINE];
                let (l, out) = bar::folding(&closed, &open, p, len, right, false);
                s.frame(Shape { rect: r, r: 16.0, attached: false, alpha: 1.0, tint: 0.35 }, 1.0, true, |i, li| {
                    i.view(View::NONE);
                    bar::draw(&s, i, &shut, &l, &out, form, (r[0], r[1]), None, li, 1.0)
                })?;
                d.put(&s)?;
            }
        }
        let names = ["Mikrofón", "Nočné svetlo", "Barrierefreiheit", "Zdieľanie s okolím", "Automatické nočné podsvietenie obrazovky"];
        for hover in [0.0f32, 0.5, 1.0] {
            let s = d.surface([20.0 + 430.0 * hover * 2.0, 310.0, 420.0, 100.0], light)?;
            let v = View { k: 1.0, x: 0.0, y: 0.0 };
            let mut f = crate::controls::Feels::default();
            f.step(0.0, true, [(0u8, false)].into_iter(), (hover > 0.0).then_some(0));
            let f = crate::controls::Feel { hover: Spring::at(hover), ..f.get(0) };
            let at = |n: usize| [12.0 + 76.0 * n as f32, 12.0, 68.0, crate::controls::SMALL];
            let list: Vec<_> = (0..names.len()).map(|n| crate::controls::glass(at(n), &f, 0.0, v, 1.0)).collect();
            s.frame_tiles(Shape { rect: [12.0, 12.0, 380.0, 70.0], r: 18.0, attached: false, alpha: 1.0, tint: 1.0 }, 1.0, 0.0, &list, true, |i, li| {
                i.view(v);
                let kit = crate::controls::Kit { i, view: v, c: bar::fg(li), a: 1.0 };
                names.iter().enumerate().for_each(|(n, s)| kit.small(at(n), [crate::icons::MIC, crate::icons::SUNSET, crate::icons::PERSON, crate::icons::SHARE, crate::icons::SUNSET][n], s, &f));
            })?;
            d.put(&s)?;
        }
        let mut f = format!("P6 {} {} 255\n", d.w, d.h).into_bytes();
        f.extend(d.px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]));
        std::fs::write(format!("{dir}/out-{back}-fold.ppm"), f).unwrap();
        // A small submenu beside its menu, held open by its row.
        let mut d = Desk { w, h, back: px.clone(), px: px.clone() };
        let t = |s: &str, on: bool| Item::new(0, s, on);
        let times = Item { sub: vec![t("30 minutes", false), t("1 hour", true), t("2 hours", false)], ..t("Keep awake on interval", false) };
        let menu = vec![times.clone(), Item { off: true, ..t("Keep awake until expiration date and time", false) }, t("Keep awake indefinitely", false), Item::default(), t("Keep screen on", true), t("Exit", false)];
        let mut x = 60.0;
        for (list, row) in [(menu, 0), (times.sub, 2)] {
            let c = Content::Menu(list);
            let s = d.surface([x - 24.0, 36.0, 420.0, 300.0], light)?;
            let (pw, ph, pr) = c.size(&m, |s_, z, b| s.ink.as_ref().unwrap().g.text_width(s_, z, b));
            let mut f = crate::controls::Feels::default();
            f.step(0.0, true, c.buttons(&m).into_iter().map(|b| (b.0, false)), Some(Act::Item(row)));
            s.frame(Shape { rect: [24.0, 24.0, pw, ph], r: pr, attached: false, alpha: 1.0, tint: 1.0 }, 1.0, true, |i, li| {
                let v = View { k: 1.0, x: 24.0, y: 24.0 };
                i.view(v);
                crate::pop::draw(i, v, &c, &m, (pw, ph), &f, li, 1.0, &[])
            })?;
            d.put(&s)?;
            x += pw + 6.0;
        }
        let mut f = format!("P6 {} {} 255\n", d.w, d.h).into_bytes();
        f.extend(d.px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]));
        std::fs::write(format!("{dir}/out-{back}-side.ppm"), f).unwrap();
        // The menu of the desktop with its submenu.
        let mut d = Desk { w, h, back: px.clone(), px: px.clone() };
        let pic = |s: &str, n: usize| Item { icon: Some(std::sync::Arc::new(app_icon(n))), ..t(s, false) };
        let more = |i: Item| Item { more: true, ..i };
        let order = ["None", "Snap to Grid", "", "Name", "Kind", "Date Last Opened", "Date Added", "Date Modified", "Date Created", "Size", "Tags", "", "A-Z", "Z-A"].iter().enumerate().map(|(n, s)| t(s, n == 0)).collect();
        let menu = vec![more(t("Sort By", false)), more(t("Zobraziť", false)), t("Obnoviť", false), Item::default(), Item { off: true, ..t("Prilepiť", false) }, Item { off: true, ..t("Prilepiť odkaz", false) }, Item::default(), pic("NVIDIA Control Panel", 1), more(t("Nové", false)), Item::default(), pic("Nastavenie obrazovky", 0), pic("Prispôsobiť", 3)];
        let mut x = 60.0;
        for (list, row) in [(menu, 0), (order, 3)] {
            let c = Content::Menu(list);
            let s = d.surface([x - 24.0, 36.0, 420.0, 460.0], light)?;
            let (pw, ph, pr) = c.size(&m, |s_, z, b| s.ink.as_ref().unwrap().g.text_width(s_, z, b));
            let mut f = crate::controls::Feels::default();
            f.step(0.0, true, c.buttons(&m).into_iter().map(|b| (b.0, false)), Some(Act::Item(row)));
            let still: Vec<Still> = if let Content::Menu(l) = &c { l.iter().enumerate().map(|(n, i)| (i.icon.as_ref().and_then(|p| s.bitmap(&n.to_string(), 0, p)), None, 1.0)).collect() } else { vec![] };
            s.frame(Shape { rect: [24.0, 24.0, pw, ph], r: pr, attached: false, alpha: 1.0, tint: 1.0 }, 1.0, true, |i, li| {
                let v = View { k: 1.0, x: 24.0, y: 24.0 };
                i.view(v);
                crate::pop::draw(i, v, &c, &m, (pw, ph), &f, li, 1.0, &still)
            })?;
            d.put(&s)?;
            x += pw + 6.0;
        }
        let mut f = format!("P6 {} {} 255\n", d.w, d.h).into_bytes();
        f.extend(d.px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]));
        std::fs::write(format!("{dir}/out-{back}-desk.ppm"), f).unwrap();
        for (name, edge, beside, attached, glass, z, panel) in &cases {
            let full = name.starts_with("win");
            if only.as_ref().is_some_and(|o| !name.starts_with(o.as_str())) {
                continue;
            }
            let m = if full { &win } else { m };
            let mut d = Desk { w, h, back: px.clone(), px: px.clone() };
            let (sw, sh, g) = (w as f32 / S, h as f32 / S, *glass as u8 as f32);
            let upright = *edge != Edge::Bottom;
            let long = if upright { sh } else { sw };
            // As small as it gets at the left, where the bar is the wider one.
            let (depth, size) = (174.0, if *edge == Edge::Left { 28.0f32 } else { 48.0 });
            let mut t = size + pad(size, upright && *beside) * 2.0;
            let form = match (beside, upright) {
                (false, _) => bar::Form::Line,
                (_, false) => bar::Form::Row(t),
                _ => bar::Form::Column(t),
            };
            let ink = d.surface([0.0, 0.0, 10.0, 10.0], 0.0)?;
            let measure = |s: &str, z, b| ink.ink.as_ref().unwrap().g.text_width(s, z, b);
            let l = bar::layout(&m, form, if upright && *beside { sh * 0.5 } else { sw / 2.0 - 150.0 }, measure);
            let bl = if upright && *beside { l.size.1 } else { l.size.0 };

            let mut cells = vec![Cell::new(Kind::Start, "s".into(), String::new())];
            cells.extend((0..8).map(|i| Cell::new(Kind::App(i), i.to_string(), i.to_string())));
            cells.push(Cell::new(Kind::Divider, "d".into(), String::new()));
            cells.push(Cell::new(Kind::Bin, "b".into(), "8".into()));
            cells.iter_mut().for_each(|c| c.grow = Spring::at(1.0));
            for i in [1, 2, 4, 8] {
                cells[i].running = 1;
            }
            cells[2].active = true;
            for (i, b) in [(2, Badge::Count(3)), (3, Badge::Count(128)), (5, Badge::Dot), (6, Badge::Count(12))] {
                (cells[i].badge, cells[i].pop) = (Some(b), Spring::at(1.0));
            }
            let size = fit(size, 10, 1, long - if *beside { bl + GAP } else { 0.0 } - 24.0 - swell(size));
            if !upright {
                t = size + PAD * 2.0;
            }
            let len = arrange(&mut cells, size, true);
            let mid = long / 2.0 - if *beside { (bl + GAP) / 2.0 } else { 0.0 };
            let stand = Stand { edge: *edge, mid, depth, size, gap: if full { 0.0 } else { GAP }, pad: pad(size, upright && *beside), full: full.then_some(long) };
            let (mid, stand) = if full { (long / 2.0, Stand { mid: long / 2.0, ..stand }) } else { (mid, stand) };
            // With the curved edge: which icon is enlarged, and the next one by how much instead.
            let curve = std::env::var("ULTRA_CURVE").ok();
            let (big, part) = curve.as_deref().and_then(|c| c.split_once(',')).map_or((4, 0.0), |(a, b)| (a.parse().unwrap_or(4), b.parse().unwrap_or(0.0)));
            cells[big].mag = Spring::at(*z * (1.0 - part));
            cells[(big + 1).min(8)].mag.x += *z * part;
            let lens = lens(&cells, size, len);
            let area = |dep: f32| match edge {
                Edge::Bottom => [0.0, sh - dep, sw, dep],
                Edge::Left => [0.0, 0.0, dep, sh],
                Edge::Right => [sw - dep, 0.0, dep, sh],
            };
            let s = d.surface(area(depth), light)?;
            let shape = Shape { rect: stand.glass(&lens), r: if full { 0.0 } else { (size * 0.24 + PAD).max(20.0) }, attached: false, alpha: 1.0, tint: 0.0 };
            let more = curve.as_ref().and_then(|_| crate::dock::bulge(&cells, &lens, &stand)).map(|b| (b.rect, b.r, b.blend));
            s.frame_with(shape, more, g, true, |i, li| {
                i.view(View::NONE);
                crate::dock::draw(&s, i, &Scene { cells: &cells, lens: &lens, stand, icons: &icons, drag: None, alpha: 1.0 }, li)
            })?;
            d.put(&s)?;

            // The bar and its panel.
            let from = mid + lens.to + GAP;
            let (barea, r) = match (beside, edge) {
                (false, _) => {
                    let y = if *attached { 0.0 } else { 8.0 };
                    ([sw / 2.0 + 40.0, 0.0, sw / 2.0 - 40.0, 64.0], [sw / 2.0 - 48.0 - bl, y, bl, bar::LINE])
                }
                (_, Edge::Bottom) if full => (area(depth), [sw - bl - 8.0, depth - t, bl, t]),
                (_, Edge::Bottom) => (area(depth), [from, depth - GAP - t, bl, t]),
                (_, Edge::Left) => (area(depth), [GAP, from, t, bl]),
                (_, Edge::Right) => (area(depth), [depth - GAP - t, from, t, bl]),
            };
            let s = d.surface(barea, light)?;
            let shape = Shape { rect: r, r: if form == bar::Form::Line { 16.0 } else { 20.0 }, attached: *attached, alpha: 1.0, tint: 0.35 };
            let shape = if full { Shape { rect: [-900.0, -900.0, 2.0, 2.0], ..shape } } else { shape };
            s.frame(shape, g, true, |i, li| {
                i.view(View::NONE);
                bar::draw(&s, i, &m, &l, &[], form, (r[0], r[1]), Some((bar::Hit::Control, 1.0)), li, 1.0)
            })?;
            d.put(&s)?;

            let mut pops = vec![];
            if let Some(c) = panel {
                let (pw, ph, pr) = c.size(&m, measure);
                let at = match (beside, edge) {
                    (false, _) => [sw - pw - 20.0, 48.0, pw, ph],
                    (_, Edge::Bottom) => [sw - pw - 60.0, sh - t - GAP - 10.0 - ph, pw, ph],
                    (_, Edge::Left) => [t + GAP + 10.0, sh - ph - 60.0, pw, ph],
                    _ => [sw - t - GAP - 10.0 - pw, sh - ph - 60.0, pw, ph],
                };
                pops.push((c.clone(), at, pr, Some(match c { Content::Tray => Act::Tray(5), Content::Control if full => Act::Devices, Content::Control => Act::Network, _ => Act::Back })));
            }
            if *z > 0.0 {
                let c = if *name == "corner" { Content::Preview(vec![(1, "Zápisnica.docx – Word".into(), 1.6), (2, "Faktúra 2026 december konečná – Word".into(), 1.3)], "Word".into()) } else { Content::Label("Prehliadač".into()) };
                let (pw, ph, pr) = c.size(&m, measure);
                let (a, k) = lens.cells[4];
                let far = GAP + PAD + size * k + 12.0;
                let at = match edge {
                    Edge::Bottom => [mid + a - pw / 2.0, sh - far - ph, pw, ph],
                    Edge::Left => [far, mid + a - ph / 2.0, pw, ph],
                    Edge::Right => [sw - far - pw, mid + a - ph / 2.0, pw, ph],
                };
                pops.push((c, at, pr, Some(Act::Window(0))));
            }
            for (c, at, pr, hot) in pops {
                let e = 24.0f32;
                let (x, y) = ((at[0] - e).max(0.0), (at[1] - e).max(0.0));
                let s = d.surface([x, y, (at[2] + 2.0 * e).min(sw - x), (at[3] + 2.0 * e).min(sh - y)], light)?;
                let label = matches!(c, Content::Label(_));
                let shape = Shape { rect: [at[0] - x, at[1] - y, at[2], at[3]], r: pr, attached: false, alpha: 1.0, tint: if label { 0.3 } else { 1.0 } };
                let view = View { k: 1.0, x: at[0] - x, y: at[1] - y };
                let mut f = crate::controls::Feels::default();
                f.step(1.0, true, c.buttons(&m).into_iter().map(|b| (b.0, lit(b.0, &m, true))), hot);
                if light > 0.5 || c == Content::Control {
                    // Held.
                    f.down(Act::Volume);
                    f.down(Act::Mute);
                    for _ in 0..60 {
                        f.step(0.01, false, c.buttons(&m).into_iter().map(|b| (b.0, lit(b.0, &m, true))), hot);
                    }
                }
                // The first picture has just begun to sharpen, the second is there.
                let px = app_icon(3);
                let still: Vec<Still> = if c == Content::Tray { m.tray.iter().map(|t| (bar::tray_picture(&s, t), None, 1.0)).collect() } else if full { vec![(s.bitmap("p", 0, &app_icon(1)), s.bitmap("q", 0, &app_icon(3)), 1.0)] } else { vec![] };
                let still: Vec<Still> = if full { still } else if c == Content::Outputs { [1, 3, 5].into_iter().map(|n| (s.bitmap(&format!("o{n}"), 0, &app_icon(n)), None, 1.0)).collect() } else { (0..2).map(|n| (s.bitmap("a", 0, &px), s.bitmap("b", 0, &crate::peek::wash(&px)), n as f32)).collect() };
                let paint = |i: &Ink, li: f32| {
                    i.view(view);
                    crate::pop::draw(i, view, &c, &m, (at[2], at[3]), &f, li, 1.0, &still)
                };
                if c == Content::Control { s.frame_tiles(shape, g, 0.0, &tiles(&m, Some(&f), view, 1.0), true, paint)? } else { s.frame(shape, g, true, paint)? }
                d.put(&s)?;
            }
            let mut f = format!("P6 {} {} 255\n", d.w, d.h).into_bytes();
            f.extend(d.px.chunks(4).flat_map(|p| [p[2], p[1], p[0]]));
            std::fs::write(format!("{dir}/out-{back}-{name}.ppm"), f).unwrap();
        }
    }
    Ok(())
}
