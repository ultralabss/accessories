//! Tray icons, language, network, volume, weather, Bluetooth, search, control centre and clock.
use crate::{
    draw::*,
    icons,
    status::{Net, Status},
    surface::Surface,
    tray::Icon,
    weather::{self, Weather},
};

use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Chevron,
    Tray(usize),
    Lang,
    Net,
    Vpn,
    Volume,
    Battery,
    Weather,
    Bluetooth,
    /// The mode that is on; there is none otherwise.
    Mode,
    Search,
    Control,
    Clock,
}

/// How the bubble is built.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form {
    /// One low line at the top of the screen.
    Line,
    /// Beside a horizontal dock, as thick as the dock.
    Row(f32),
    /// Under a vertical dock, as wide as the dock.
    Column(f32),
}

#[derive(Default)]
pub struct Model {
    pub sk: bool,
    pub tray: Vec<Icon>,
    pub open: bool,
    pub lang: Option<String>,
    pub status: Status,
    pub volume: Option<(f32, bool)>,
    /// The programs that make sound, and the one whose outputs are shown.
    pub mix: crate::mixer::Mix,
    pub mix_of: String,
    /// Icons of those programs by their path.
    pub mix_icons: std::collections::HashMap<String, Arc<crate::apps::Pixels>>,
    /// The computer is kept from going to sleep.
    pub awake: bool,
    /// Chosen in `pop::AWAKE`, and the minutes left of it.
    pub awake_for: usize,
    pub awake_left: Option<u32>,
    pub modes: crate::modes::Modes,
    pub battery: Option<(u8, bool)>,
    /// `None` for a screen that cannot be set.
    pub bright: Option<f32>,
    /// `None` when turned off.
    pub weather: Option<Weather>,
    pub date: String,
    pub time: String,
    pub vpn: crate::vpn::Menu,
    /// How far the icon of the VPN is lit, 0..1.
    pub vpn_lit: f32,
    pub day: crate::day::Panel,
    /// The tray icons are in a menu behind the arrow.
    pub tray_menu: bool,
    /// The control centre is laid out like the one of Windows.
    pub win_panel: bool,
    /// What plays, only for that one.
    pub player: Option<Player>,
}
#[derive(Clone, Default)]
pub struct Player {
    pub app: String,
    /// The program's icon and the cover.
    pub icon: Option<Arc<crate::apps::Pixels>>,
    pub art: Option<Arc<crate::apps::Pixels>>,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub rev: u32,
}

impl Model {
    pub fn volume_icon(&self) -> &'static str {
        match self.volume {
            None | Some((_, true)) => icons::VOLUME_X,
            Some((v, _)) if v < 0.01 => icons::VOLUME,
            Some((v, _)) if v < 0.5 => icons::VOLUME_1,
            _ => icons::VOLUME_2,
        }
    }
    pub fn net_icon(&self) -> &'static str {
        match self.status.net {
            Net::Cable => icons::ETHERNET_PORT,
            Net::Wifi => icons::WIFI,
            Net::None if self.status.wifi.is_some() => icons::WIFI_OFF,
            Net::None => icons::UNPLUG,
        }
    }
    /// Our own VPN or that of another program; what the network says is known without asking.
    pub fn vpn_name(&self) -> Option<String> {
        self.vpn.tile().or_else(|| self.status.vpn.clone())
    }
    pub fn bluetooth_icon(&self) -> &'static str {
        match self.status.bluetooth {
            Some(true) if self.status.devices.iter().any(|d| d.1) => icons::BLUETOOTH_CONNECTED,
            Some(true) => icons::BLUETOOTH,
            _ => icons::BLUETOOTH_OFF,
        }
    }
    fn weather_now(&self) -> (&'static str, String) {
        match &self.weather {
            Some(Weather::Ready(h)) => (weather::describe(&h[0].symbol, self.sk).0, degrees(h[0].temp)),
            Some(Weather::NoPlace) => (icons::MAP_PIN, "?".into()),
            _ => (icons::CLOUD, "–°".into()),
        }
    }

    pub fn label(&self, h: Hit) -> String {
        let t = |s: &str, e: &str| if self.sk { s } else { e }.to_string();
        match h {
            Hit::Chevron if self.open => t("Skryť ikony", "Hide icons"),
            Hit::Chevron => t("Zobraziť ikony", "Show icons"),
            Hit::Tray(i) => self.tray.get(i).map_or(String::new(), |i| i.tip.lines().next().unwrap_or("").into()),
            Hit::Mode => self.modes.now().map_or(String::new(), |m| format!("{}: {}", t("Režim", "Mode"), m.name)),
            Hit::Lang => t("Rozloženie klávesnice", "Keyboard layout"),
            Hit::Net => match self.status.net {
                Net::Cable => "Ethernet".into(),
                Net::Wifi => "Wi-Fi".into(),
                Net::None => t("Bez pripojenia", "Not connected"),
            },
            Hit::Vpn => format!("VPN: {}", self.vpn_name().unwrap_or_else(|| t("nepripojené", "not connected"))),
            Hit::Volume => match self.volume {
                Some((v, false)) => format!("{} {} %", t("Hlasitosť", "Volume"), (v * 100.0).round()),
                _ => t("Zvuk je vypnutý", "Muted"),
            },
            Hit::Battery => self.battery.map_or(String::new(), |(p, c)| format!("{} {p} %{}", t("Batéria", "Battery"), if c { t(", nabíja sa", ", charging") } else { String::new() })),
            Hit::Weather => match &self.weather {
                Some(Weather::Ready(h)) => weather::describe(&h[0].symbol, self.sk).1.into(),
                Some(Weather::NoPlace) => t("Povoliť polohu pre počasie", "Allow location for the weather"),
                _ => t("Počasie", "Weather"),
            },
            Hit::Bluetooth => "Bluetooth".into(),
            Hit::Search => t("Hľadať", "Search"),
            Hit::Control => t("Ovládacie centrum", "Control centre"),
            Hit::Clock => t("Kalendár a oznámenia", "Calendar and notifications"),
        }
    }
}

pub fn degrees(t: f32) -> String {
    // Avoids "-0°".
    format!("{}°", (t.round() as i32)).replace('-', "\u{2212}")
}

pub struct Layout {
    pub size: (f32, f32),
    pub items: Vec<(Hit, [f32; 4])>,
}

pub const LINE: f32 = 32.0;

/// Places everything inside the bubble. `text` measures a line, `max` is the longest the bubble may be.
pub fn layout(m: &Model, form: Form, max: f32, text: impl Fn(&str, f32, i32) -> f32) -> Layout {
    let mut hits = vec![];
    let small = |h: Hit| (h, 26.0);
    let weather = m.weather.as_ref().map(|_| (Hit::Weather, 26.0 + text(&m.weather_now().1, 12.5, 600)));
    let clock = match form {
        Form::Line => text(&m.date, 12.5, 600) + 8.0 + text(&m.time, 12.5, 600) + 16.0,
        _ => text(&m.date, 11.0, 500).max(text(&m.time, 13.5, 600)) + 16.0,
    };
    let mut fixed = vec![];
    fixed.extend(m.modes.on.map(|_| small(Hit::Mode)));
    if m.lang.is_some() {
        fixed.push((Hit::Lang, 34.0));
    }
    fixed.extend([small(Hit::Net), small(Hit::Vpn), small(Hit::Volume)]);
    fixed.extend(m.battery.map(|_| (Hit::Battery, 30.0)));
    fixed.extend(weather);
    fixed.extend(m.status.bluetooth.map(|_| small(Hit::Bluetooth)));
    fixed.extend([small(Hit::Search), small(Hit::Control), (Hit::Clock, clock)]);

    if let Form::Column(t) = form {
        let cell = |h: Hit| match h {
            Hit::Clock => (true, 40.0),
            Hit::Weather => (true, 40.0),
            Hit::Lang | Hit::Battery => (false, 26.0),
            _ => (false, 26.0),
        };
        let height = |n: usize| {
            let mut all: Vec<Hit> = vec![];
            if !m.tray.is_empty() {
                all.push(Hit::Chevron);
                all.extend((0..n).map(Hit::Tray));
            }
            all.extend(fixed.iter().map(|f| f.0));
            all
        };
        let flow = |all: Vec<Hit>| {
            let (mut y, mut left, mut items) = (7.0, true, vec![]);
            let half = (t - 10.0) / 2.0;
            for h in all {
                let (wide, th) = cell(h);
                if wide {
                    if !left {
                        y += 26.0;
                    }
                    items.push((h, [4.0, y, t - 8.0, th]));
                    (y, left) = (y + th, true);
                } else {
                    items.push((h, [if left { 5.0 } else { 5.0 + half }, y, half, th]));
                    if !left {
                        y += th;
                    }
                    left = !left;
                }
            }
            if !left {
                y += 26.0;
            }
            Layout { size: (t, y + 7.0), items }
        };
        let mut n = if m.open { m.tray.len() } else { 0 };
        loop {
            let l = flow(height(n));
            if l.size.1 <= max || n == 0 {
                return l;
            }
            n -= 1;
        }
    }

    let (pad, th) = if let Form::Row(t) = form { (10.0, t) } else { (8.0, LINE) };
    let used: f32 = fixed.iter().map(|f| f.1).sum::<f32>() + pad * 2.0 + 20.0;
    if !m.tray.is_empty() {
        hits.push((Hit::Chevron, 20.0));
        if m.open {
            let room = ((max - used) / 26.0).max(0.0) as usize;
            hits.extend((0..m.tray.len().min(room)).map(|i| small(Hit::Tray(i))));
        }
    }
    hits.extend(fixed);
    let (ih, mut x) = (26.0, pad);
    let items = hits
        .into_iter()
        .map(|(h, w)| {
            let ih = if h == Hit::Clock && th > LINE { 40.0f32.min(th) } else { ih };
            let r = [x, (th - ih) / 2.0, w, ih];
            x += w;
            (h, r)
        })
        .collect();
    Layout { size: (x + pad, th), items }
}

/// Where the bar has only `room` up to the island, the first tray icons go on with the arrow on the
/// island's other side, where there is `beyond`. Gives both pieces, the second only if it is needed.
pub fn split(m: &Model, room: f32, beyond: f32, text: impl Fn(&str, f32, i32) -> f32) -> (Layout, Option<Layout>) {
    let full = layout(m, Form::Line, f32::MAX, &text);
    let n = m.tray.len();
    if !m.open || n == 0 || full.size.0 <= room {
        return (full, None);
    }
    let icons = 26.0 * n as f32;
    let rest = full.size.0 - icons - 20.0;
    // At least one goes over; an arrow alone would say little.
    let stay = (((room - rest) / 26.0).max(0.0) as usize).min(n - 1);
    let first = n - stay;
    let fit = (((beyond - 36.0) / 26.0).max(0.0) as usize).min(first);
    if fit == 0 {
        return (layout(m, Form::Line, room, text), None);
    }
    let x = |h: Hit| full.items.iter().find(|i| i.0 == h).map_or(0.0, |i| i.1[0]);
    // Moves a run of items to the start of a piece.
    let run = |keep: &dyn Fn(Hit) -> bool, from: f32, to: f32| -> Vec<(Hit, [f32; 4])> { full.items.iter().filter(|i| keep(i.0)).map(|(h, r)| (*h, [r[0] - from + to, r[1], r[2], r[3]])).collect() };
    let gone = 20.0 + 26.0 * first as f32;
    let main = run(&|h| h != Hit::Chevron && !matches!(h, Hit::Tray(i) if i < first), gone, 0.0);
    let mut over = run(&|h| h == Hit::Chevron, 0.0, 0.0);
    over.extend(run(&|h| matches!(h, Hit::Tray(i) if i < first && i >= first - fit), x(Hit::Tray(first - fit)), 28.0));
    (Layout { size: (full.size.0 - gone, LINE), items: main }, Some(Layout { size: (36.0 + 26.0 * fit as f32, LINE), items: over }))
}

/// The bar while its tray icons come out or go: `p` 0..1 is how far they are out, `len` how long
/// the glass is now. `right`: the end on the right stays where it is, else the one on the left.
/// The icons next to the end that moves go first, each as the glass reaches it.
pub fn folding(closed: &Layout, open: &Layout, p: f32, len: f32, right: bool, column: bool) -> (Layout, Vec<f32>) {
    // Some may be beyond the island, the first ones.
    let all: Vec<usize> = open.items.iter().filter_map(|i| if let Hit::Tray(n) = i.0 { Some(n) } else { None }).collect();
    let n = all.len();
    let first = all.first().copied().unwrap_or(0);
    let slip = if right && !column { len - open.size.0 } else { 0.0 };
    let items = open.items.iter().map(|(h, r)| {
        let mut r = *r;
        match (h, closed.items.iter().find(|i| i.0 == *h)) {
            (Hit::Tray(_), _) | (_, None) => r[0] += slip,
            (_, Some((_, c))) => r = std::array::from_fn(|i| c[i] + (r[i] - c[i]) * p),
        }
        (*h, r)
    });
    let out = std::iter::repeat_n(1.0, first).chain((0..n).map(|i| (p * n as f32 - if right && !column { n - 1 - i } else { i } as f32).clamp(0.0, 1.0))).collect();
    (Layout { size: if column { (open.size.0, len) } else { (len, open.size.1) }, items: items.collect() }, out)
}

pub fn tray_picture(s: &Surface, t: &Icon) -> Option<windows::Win32::Graphics::Direct2D::ID2D1Bitmap1> {
    let key = format!("{}:{}:{:x}", t.hwnd, t.uid, t.guid.unwrap_or(0));
    t.px.as_ref().and_then(|p| s.bitmap(&key, t.rev, p))
}
pub fn fg(light: f32) -> [f32; 3] {
    [1.0 - light; 3]
}

/// Draws the items; `out` is how far each tray icon has come out (all of them if empty), `at` is the upper left corner of the bubble.
pub fn draw(s: &Surface, i: &Ink, m: &Model, l: &Layout, out: &[f32], form: Form, at: (f32, f32), hot: Option<(Hit, f32)>, light: f32, a: f32) {
    let c = fg(light);
    for (h, r) in &l.items {
        let r = [at.0 + r[0], at.1 + r[1], r[2], r[3]];
        let mid = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        if let Some((_, k)) = hot.filter(|x| x.0 == *h) {
            i.g.rrect([r[0] + 1.0, r[1], r[2] - 2.0, r[3]], 9.0, c, 0.13 * k * a);
        }
        let icon = |p| i.icon(p, mid, 16.0, 1.5, c, 0.95 * a);
        match *h {
            Hit::Chevron if m.tray_menu => i.icon(if form == Form::Line { icons::CHEVRON_DOWN } else { icons::CHEVRON_UP }, mid, 15.0, 1.7, c, 0.85 * a),
            Hit::Chevron => i.icon(if m.open { icons::CHEVRON_RIGHT } else { icons::CHEVRON_LEFT }, mid, 14.0, 1.7, c, 0.7 * a),
            Hit::Tray(n) => {
                let k = out.get(n).copied().unwrap_or(1.0);
                // Gone before the glass touches it.
                let k = ((k - 0.3) / 0.7).max(0.0);
                if let Some(t) = m.tray.get(n).filter(|_| k > 0.0) {
                    if let Some(b) = tray_picture(s, t) {
                        let half = 8.0 * (0.45 + 0.55 * k);
                        i.picture(&b, [mid.0 - half, mid.1 - half, half * 2.0, half * 2.0], k * a);
                    }
                }
            }
            Hit::Lang => i.g.text(m.lang.as_deref().unwrap_or(""), r, 11.5, 600, 0, c, 0.95 * a),
            Hit::Mode => icon(m.modes.now().map_or(icons::MOON, |x| crate::signs::sign(&x.icon))),
            Hit::Net => icon(m.net_icon()),
            Hit::Vpn => {
                let k = m.vpn_lit.clamp(0.0, 1.0);
                if k > 0.01 {
                    // A lamp in the accent colour with a faint glow around it.
                    let disc = |half: f32, v: f32| i.g.rrect([mid.0 - half, mid.1 - half, half * 2.0, half * 2.0], half, active(), v * k * a);
                    disc(12.5, 0.16);
                    disc(11.5, 0.20);
                    disc(6.5 + 4.0 * k, 0.95);
                }
                let on = m.vpn_name().is_some();
                let to = on_active();
                let c = std::array::from_fn(|n| c[n] + (to[n] - c[n]) * k);
                i.icon(if on { icons::SHIELD_CHECK } else { icons::SHIELD }, mid, 16.0 - 2.0 * k, 1.5 + 0.2 * k, c, (0.55 + 0.45 * k) * a);
            }
            Hit::Volume => icon(m.volume_icon()),
            Hit::Battery => {
                let (p, charging) = m.battery.unwrap_or_default();
                let b = [mid.0 - 10.5, mid.1 - 5.5, 19.0, 11.0];
                i.g.rrect_line(b, 3.5, 1.1, c, 0.6 * a);
                i.g.rrect([b[0] + 20.2, mid.1 - 2.0, 1.6, 4.0], 0.8, c, 0.6 * a);
                let color = if charging { [0.20, 0.78, 0.35] } else if p <= 20 { [1.0, 0.27, 0.23] } else { c };
                i.g.rrect([b[0] + 1.8, b[1] + 1.8, 15.4 * (p as f32 / 100.0).max(0.08), 7.4], 2.0, color, a);
            }
            Hit::Weather => {
                let (p, t) = m.weather_now();
                if let Form::Column(_) = form {
                    i.icon(p, (mid.0, mid.1 - 8.0), 17.0, 1.5, c, 0.95 * a);
                    i.g.text(&t, [r[0], mid.1 + 1.0, r[2], 16.0], 12.0, 600, 0, c, 0.95 * a);
                } else {
                    i.icon(p, (r[0] + 13.0, mid.1), 16.0, 1.5, c, 0.95 * a);
                    i.g.text(&t, [r[0] + 23.0, r[1], r[2] - 20.0, r[3]], 12.5, 600, -1, c, 0.95 * a);
                }
            }
            Hit::Bluetooth => i.icon(m.bluetooth_icon(), mid, 16.0, 1.5, c, if m.status.bluetooth == Some(true) { 0.95 } else { 0.55 } * a),
            Hit::Search => i.icon(icons::SEARCH, mid, 15.0, 1.6, c, 0.95 * a),
            Hit::Control => icon(icons::SLIDERS_HORIZONTAL),
            Hit::Clock if form == Form::Line => {
                i.g.text(&m.date, [r[0] + 8.0, r[1], r[2], r[3]], 12.5, 600, -1, c, 0.95 * a);
                i.g.text(&m.time, [r[0], r[1], r[2] - 8.0, r[3]], 12.5, 600, 1, c, 0.95 * a);
            }
            Hit::Clock => {
                i.g.text(&m.time, [r[0], mid.1 - 17.0, r[2], 18.0], 13.5, 600, 0, c, a);
                i.g.text(&m.date, [r[0], mid.1 + 1.0, r[2], 15.0], 11.0, 500, 0, c, 0.75 * a);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(tray: usize) -> Model {
        Model { tray: vec![Icon::default(); tray], open: true, lang: Some("SLK".into()), weather: Some(Weather::Waiting), date: "Ut 29 12".into(), time: "00:52".into(), status: Status { bluetooth: Some(true), ..Default::default() }, ..Default::default() }
    }

    #[test]
    fn keeps_the_order_and_fits() {
        let m = model(30);
        let measure = |s: &str, z: f32, _| s.chars().count() as f32 * z * 0.55;
        let l = layout(&m, Form::Line, 520.0, measure);
        assert!(l.size.0 <= 520.0 && l.size.1 == LINE);
        let order: Vec<Hit> = l.items.iter().map(|i| i.0).filter(|h| !matches!(h, Hit::Tray(_))).collect();
        assert_eq!(order, [Hit::Chevron, Hit::Lang, Hit::Net, Hit::Vpn, Hit::Volume, Hit::Weather, Hit::Bluetooth, Hit::Search, Hit::Control, Hit::Clock]);
        for w in l.items.windows(2) {
            assert!((w[0].1[0] + w[0].1[2] - w[1].1[0]).abs() < 0.01);
        }
        let l = layout(&m, Form::Column(64.0), 400.0, measure);
        assert!(l.size.1 <= 400.0 && l.items.iter().all(|(_, r)| r[0] + r[2] <= 64.0 && r[1] + r[3] <= l.size.1));
    }

    #[test]
    fn tray_icons_go_one_after_another() {
        let measure = |s: &str, z: f32, _| s.chars().count() as f32 * z * 0.55;
        for form in [Form::Line, Form::Row(60.0), Form::Column(64.0)] {
            let column = form == Form::Column(64.0);
            let (open, closed) = (layout(&model(4), form, 900.0, measure), layout(&Model { open: false, ..model(4) }, form, 900.0, measure));
            let len = |l: &Layout| if column { l.size.1 } else { l.size.0 };
            for right in [false, true] {
                let at = |p: f32| folding(&closed, &open, p, len(&closed) + (len(&open) - len(&closed)) * p, right, column);
                let same = |a: &Layout, b: &Layout| b.items.iter().all(|(h, r)| a.items.iter().any(|(g, q)| g == h && (0..4).all(|i| (q[i] - r[i]).abs() < 0.01)));
                assert!(same(&at(1.0).0, &open) && at(1.0).1 == [1.0; 4]);
                assert!(same(&at(0.0).0, &closed) && at(0.0).1 == [0.0; 4]);
                let half = at(0.625).1;
                assert_eq!(half, if right && !column { [0.0, 0.5, 1.0, 1.0] } else { [1.0, 1.0, 0.5, 0.0] });
                if !column {
                    // An icon that is still whole lies under nothing else.
                    let l = at(0.5).0;
                    let x = |h: Hit| l.items.iter().find(|i| i.0 == h).unwrap().1[0];
                    let whole = if right { x(Hit::Tray(2)) - x(Hit::Chevron) - 20.0 } else { x(Hit::Lang) - x(Hit::Tray(1)) - 26.0 };
                    assert!(whole.abs() < 0.01, "{whole}");
                }
            }
        }
    }

    #[test]
    fn goes_on_beyond_the_island() {
        let measure = |s: &str, z: f32, _| s.chars().count() as f32 * z * 0.55;
        let m = model(9);
        let full = layout(&m, Form::Line, 2000.0, measure).size.0;
        assert!(split(&m, full, 500.0, measure).1.is_none());
        for room in [full - 1.0, full - 60.0, full - 150.0, 60.0] {
            for beyond in [500.0, 120.0] {
                let (a, b) = split(&m, room, beyond, measure);
                let b = b.unwrap();
                assert!(room < 100.0 || a.size.0 <= room, "{} in {room}", a.size.0);
                assert!(b.size.0 <= beyond && b.items[0].0 == Hit::Chevron && b.items.len() >= 2);
                // Together all icons in their order; only the first ones may be missing.
                let icons: Vec<usize> = b.items.iter().chain(&a.items).filter_map(|i| if let Hit::Tray(n) = i.0 { Some(n) } else { None }).collect();
                assert_eq!(icons, (9 - icons.len()..9).collect::<Vec<_>>());
                assert!(beyond < 200.0 || icons.len() == 9);
                for l in [&a, &b] {
                    assert!((l.items[0].1[0] - 8.0).abs() < 0.01);
                    assert!(l.items.windows(2).all(|w| (w[0].1[0] + w[0].1[2] - w[1].1[0]).abs() < 0.01));
                    let r = l.items.last().unwrap().1;
                    assert!((r[0] + r[2] + 8.0 - l.size.0).abs() < 0.01);
                }
            }
        }
        // No room on either side: as many as fit, as before.
        let (a, b) = split(&m, full - 60.0, 30.0, measure);
        assert!(b.is_none() && a.size.0 <= full - 60.0);
        assert!(split(&Model { open: false, ..model(9) }, 10.0, 500.0, measure).1.is_none());
    }

    #[test]
    fn temperatures() {
        assert_eq!((degrees(-0.3), degrees(-4.6), degrees(21.4)), ("0°".into(), "\u{2212}5°".into(), "21°".into()));
    }
}
