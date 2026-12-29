//! Tray icons, language, network, volume, weather, Bluetooth, search, control centre and clock.
use crate::{
    draw::*,
    icons,
    status::{Net, Status},
    surface::Surface,
    tray::Icon,
    weather::{self, Weather},
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Chevron,
    Tray(usize),
    Lang,
    Net,
    Volume,
    Battery,
    Weather,
    Bluetooth,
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
    pub battery: Option<(u8, bool)>,
    /// `None` for a screen that cannot be set.
    pub bright: Option<f32>,
    /// `None` when turned off.
    pub weather: Option<Weather>,
    pub date: String,
    pub time: String,
    pub vpn: crate::vpn::Menu,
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
            Hit::Lang => t("Rozloženie klávesnice", "Keyboard layout"),
            Hit::Net => match self.status.net {
                Net::Cable => "Ethernet".into(),
                Net::Wifi => "Wi-Fi".into(),
                Net::None => t("Bez pripojenia", "Not connected"),
            },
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
    if m.lang.is_some() {
        fixed.push((Hit::Lang, 34.0));
    }
    fixed.extend([small(Hit::Net), small(Hit::Volume)]);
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

pub fn fg(light: f32) -> [f32; 3] {
    let k = 1.0 - light * 0.92;
    [k, k, k + 0.01 * light]
}

/// Draws the items; `at` is the upper left corner of the bubble.
pub fn draw(s: &Surface, i: &Ink, m: &Model, l: &Layout, form: Form, at: (f32, f32), hot: Option<(Hit, f32)>, light: f32, a: f32) {
    let c = fg(light);
    for (h, r) in &l.items {
        let r = [at.0 + r[0], at.1 + r[1], r[2], r[3]];
        let mid = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        if let Some((_, k)) = hot.filter(|x| x.0 == *h) {
            i.g.rrect([r[0] + 1.0, r[1], r[2] - 2.0, r[3]], 9.0, c, 0.13 * k * a);
        }
        let icon = |p| i.icon(p, mid, 16.0, 1.5, c, 0.95 * a);
        match *h {
            Hit::Chevron => i.icon(if m.open { icons::CHEVRON_RIGHT } else { icons::CHEVRON_LEFT }, mid, 14.0, 1.7, c, 0.7 * a),
            Hit::Tray(n) => {
                if let Some(t) = m.tray.get(n) {
                    let key = format!("{}:{}:{:x}", t.hwnd, t.uid, t.guid.unwrap_or(0));
                    if let Some(b) = t.px.as_ref().and_then(|p| s.bitmap(&key, t.rev, p)) {
                        i.picture(&b, [mid.0 - 8.0, mid.1 - 8.0, 16.0, 16.0], a);
                    }
                }
            }
            Hit::Lang => i.g.text(m.lang.as_deref().unwrap_or(""), r, 11.5, 600, 0, c, 0.95 * a),
            Hit::Net => icon(m.net_icon()),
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
        assert_eq!(order, [Hit::Chevron, Hit::Lang, Hit::Net, Hit::Volume, Hit::Weather, Hit::Bluetooth, Hit::Search, Hit::Control, Hit::Clock]);
        for w in l.items.windows(2) {
            assert!((w[0].1[0] + w[0].1[2] - w[1].1[0]).abs() < 0.01);
        }
        let l = layout(&m, Form::Column(64.0), 400.0, measure);
        assert!(l.size.1 <= 400.0 && l.items.iter().all(|(_, r)| r[0] + r[2] <= 64.0 && r[1] + r[3] <= l.size.1));
    }

    #[test]
    fn temperatures() {
        assert_eq!((degrees(-0.3), degrees(-4.6), degrees(21.4)), ("0°".into(), "\u{2212}5°".into(), "21°".into()));
    }
}
