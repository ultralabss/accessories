//! What the island shows: sizes, drawing and clickable areas for every state.
use crate::{gfx::Gfx, media::Media};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

/// Distance from the top of the screen, dips.
pub const TOP: f32 = 8.0;
/// Size of the transparent window the island moves in, dips.
pub const CANVAS: (f32, f32) = (460.0, 236.0);

const GREEN: [f32; 3] = [0.20, 0.82, 0.38];
const ORANGE: [f32; 3] = [1.0, 0.62, 0.10];
const RED: [f32; 3] = [1.0, 0.30, 0.26];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Compact,
    Track,
    Volume,
    Power,
    TimerDone,
    Player,
    Home,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Prev,
    Toggle,
    Next,
    Seek,
    Timer(u32),
    AddMinute,
    CancelTimer,
    Style,
    Page(Mode),
}

pub struct Model {
    pub sk: bool,
    pub time: String,
    pub date: String,
    pub battery: Option<(u8, bool)>,
    pub volume: f32,
    pub muted: bool,
    pub media: Option<Media>,
    pub art: Option<ID2D1Bitmap1>,
    pub bars: [f32; 5],
    /// Seconds left and total seconds.
    pub timer: Option<(f32, f32)>,
    pub glass: bool,
}

impl Model {
    fn t<'a>(&self, sk: &'a str, en: &'a str) -> &'a str {
        if self.sk { sk } else { en }
    }
}

pub fn size(m: Mode, d: &Model) -> (f32, f32, f32) {
    match m {
        Mode::Compact => {
            let w = match (d.media.is_some(), d.timer.is_some(), d.battery.is_some()) {
                (true, true, _) => 164.0,
                (true, false, _) => 156.0,
                (false, true, _) => 158.0,
                (_, _, true) => 146.0,
                _ => 92.0,
            };
            (w, 32.0, 16.0)
        }
        Mode::Track => (300.0, 56.0, 28.0),
        Mode::Volume => (264.0, 40.0, 20.0),
        Mode::Power => (250.0, 40.0, 20.0),
        Mode::TimerDone => (250.0, 48.0, 24.0),
        Mode::Player => (380.0, 170.0, 34.0),
        Mode::Home => (380.0, if d.media.is_some() { 160.0 } else { 148.0 }, 34.0),
    }
}

/// Artwork place inside a state, so that it can glide from one to another.
pub fn art_rect(m: Mode, d: &Model) -> Option<[f32; 4]> {
    d.media.as_ref()?;
    match m {
        Mode::Compact => Some([6.0, 6.0, 20.0, 6.0]),
        Mode::Track => Some([9.0, 9.0, 38.0, 12.0]),
        Mode::Player => Some([18.0, 18.0, 62.0, 15.0]),
        _ => None,
    }
}

pub fn buttons(m: Mode, d: &Model) -> Vec<(Action, [f32; 4])> {
    let mut v = vec![];
    let (w, h, _) = size(m, d);
    match m {
        Mode::Player => {
            v.push((Action::Prev, [112.0, 110.0, 40.0, 40.0]));
            v.push((Action::Toggle, [168.0, 108.0, 44.0, 44.0]));
            v.push((Action::Next, [228.0, 110.0, 40.0, 40.0]));
            if d.media.as_ref().is_some_and(|m| m.duration > 1.0) {
                v.push((Action::Seek, [64.0, 88.0, 252.0, 18.0]));
            }
        }
        Mode::Home => {
            if d.timer.is_some() {
                v.push((Action::AddMinute, [160.0, 98.0, 74.0, 32.0]));
                v.push((Action::CancelTimer, [240.0, 98.0, 74.0, 32.0]));
            } else {
                for (i, n) in [5, 15, 25].into_iter().enumerate() {
                    v.push((Action::Timer(n), [22.0 + 80.0 * i as f32, 98.0, 74.0, 32.0]));
                }
            }
            v.push((Action::Style, [326.0, 98.0, 32.0, 32.0]));
        }
        _ => {}
    }
    if matches!(m, Mode::Player | Mode::Home) && d.media.is_some() {
        v.push((Action::Page(Mode::Player), [w / 2.0 - 16.0, h - 18.0, 16.0, 18.0]));
        v.push((Action::Page(Mode::Home), [w / 2.0, h - 18.0, 16.0, 18.0]));
    }
    v
}

pub fn clock(s: f32) -> String {
    let s = s.max(0.0) as u32;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// A drawing pen placed at the top-left corner of one state.
pub struct Pen<'a> {
    pub g: &'a Gfx,
    pub x: f32,
    pub y: f32,
    pub a: f32,
    /// 0 white ink .. 1 black ink
    pub light: f32,
}

impl Pen<'_> {
    fn ink(&self) -> [f32; 3] {
        mix([1.0; 3], [0.04, 0.04, 0.06], self.light)
    }
    fn accent(&self, c: [f32; 3]) -> [f32; 3] {
        mix(c, c.map(|v| v * 0.52), self.light)
    }
    fn at(&self, r: [f32; 4]) -> [f32; 4] {
        [r[0] + self.x, r[1] + self.y, r[2], r[3]]
    }
    fn text(&self, s: &str, r: [f32; 4], size: f32, weight: i32, align: i32, a: f32) {
        self.g.text(s, self.at(r), size, weight, align, self.ink(), a * self.a);
    }
    fn fill(&self, r: [f32; 4], rad: f32, c: [f32; 3], a: f32) {
        self.g.rrect(self.at(r), rad, c, a * self.a);
    }
    fn poly(&self, p: &[(f32, f32)], round: f32, a: f32) {
        let p: Vec<_> = p.iter().map(|p| (p.0 + self.x, p.1 + self.y)).collect();
        self.g.poly(&p, round, self.ink(), a * self.a);
    }
    fn arc(&self, c: (f32, f32), r: f32, from: f32, sweep: f32, w: f32, col: [f32; 3], a: f32) {
        self.g.arc((c.0 + self.x, c.1 + self.y), r, from, sweep, w, col, a * self.a);
    }

    fn bars(&self, x: f32, cy: f32, max: f32, d: &Model) {
        for (i, b) in d.bars.iter().enumerate() {
            let h = 3.0 + (max - 3.0) * b;
            self.fill([x + i as f32 * 4.5, cy - h / 2.0, 2.6, h], 1.3, self.ink(), 0.92);
        }
    }

    fn battery(&self, x: f32, cy: f32, pct: u8, charging: bool) {
        let c = if charging { self.accent(GREEN) } else if pct <= 20 { self.accent(RED) } else { self.ink() };
        let r = self.at([x, cy - 5.5, 22.0, 11.0]);
        self.g.rrect_line(r, 3.6, 1.0, self.ink(), 0.45 * self.a);
        self.fill([x + 23.2, cy - 2.0, 1.6, 4.0], 0.8, self.ink(), 0.45);
        self.fill([x + 2.0, cy - 3.5, (18.0 * pct as f32 / 100.0).max(2.0), 7.0], 1.9, c, 1.0);
    }

    fn speaker(&self, x: f32, cy: f32, level: f32, muted: bool) {
        self.poly(&[(x, cy - 2.6), (x + 3.4, cy - 2.6), (x + 7.6, cy - 6.2), (x + 7.6, cy + 6.2), (x + 3.4, cy + 2.6), (x, cy + 2.6)], 1.2, 1.0);
        if muted {
            let ink = self.ink();
            for s in [-1.0, 1.0] {
                // Two crossing strokes, drawn as thin quads.
                self.g.poly(
                    &[(x + 10.4, cy - 2.7 * s), (x + 11.4, cy - 3.5 * s), (x + 16.6, cy + 2.7 * s), (x + 15.6, cy + 3.5 * s)].map(|p| (p.0 + self.x, p.1 + self.y)),
                    0.0,
                    ink,
                    self.a,
                );
            }
        } else {
            for (i, r) in [3.8f32, 7.2].into_iter().enumerate() {
                let on = level > 0.01 + 0.5 * i as f32;
                self.arc((x + 8.4, cy), r, 0.125, 0.25, 1.5, self.ink(), if on { 1.0 } else { 0.25 });
            }
        }
    }

    fn note(&self, x: f32, y: f32, s: f32) {
        self.fill([x + s * 0.18, y + s * 0.62, s * 0.28, s * 0.22], s * 0.11, self.ink(), 0.9);
        self.fill([x + s * 0.40, y + s * 0.18, s * 0.07, s * 0.56], s * 0.03, self.ink(), 0.9);
        self.poly(&[(x + s * 0.40, y + s * 0.18), (x + s * 0.74, y + s * 0.28), (x + s * 0.74, y + s * 0.42), (x + s * 0.40, y + s * 0.32)], 0.0, 0.9);
    }

    pub fn art(&self, r: [f32; 4], d: &Model) {
        let q = [r[0], r[1], r[2], r[2]];
        match &d.art {
            Some(b) => self.g.image(b, self.at(q), r[3], self.a),
            None => {
                self.fill(q, r[3], self.ink(), 0.14);
                self.note(r[0], r[1], r[2]);
            }
        }
    }

    /// `hot` is the button under the pointer.
    pub fn draw(&self, m: Mode, d: &Model, hot: Option<Action>) {
        if self.a <= 0.004 {
            return;
        }
        let (w, h, _) = size(m, d);
        for (act, r) in buttons(m, d) {
            let on = hot == Some(act);
            match act {
                Action::Seek | Action::Page(_) => {}
                Action::Prev | Action::Next | Action::Toggle => {
                    if on {
                        self.fill(r, r[3] / 2.0, self.ink(), 0.13);
                    }
                }
                _ => self.fill(r, r[3] / 2.0, self.ink(), if on { 0.24 } else { 0.12 }),
            }
        }
        match m {
            Mode::Compact => {
                match (&d.media, d.timer) {
                    (None, None) => {
                        if let Some((p, c)) = d.battery {
                            self.text(&d.time, [13.0, 0.0, 70.0, h], 13.0, 600, -1, 1.0);
                            self.text(&format!("{p}"), [60.0, 0.0, w - 60.0 - 41.0, h], 12.0, 500, 1, 0.8);
                            self.battery(w - 37.0, h / 2.0, p, c);
                        } else {
                            self.text(&d.time, [0.0, 0.0, w, h], 13.0, 600, 0, 1.0);
                        }
                    }
                    (None, Some(_)) => self.text(&d.time, [13.0, 0.0, 70.0, h], 13.0, 600, -1, 1.0),
                    (Some(_), None) => self.bars(w - 34.0, h / 2.0, 15.0, d),
                    _ => {}
                }
                if let Some((left, total)) = d.timer {
                    let c = self.accent(ORANGE);
                    self.arc((w - 18.0, h / 2.0), 6.5, 0.0, 1.0, 2.2, c, 0.25);
                    self.arc((w - 18.0, h / 2.0), 6.5, 0.0, left / total, 2.2, c, 1.0);
                    self.g.text(&clock(left.ceil()), self.at([60.0, 0.0, w - 60.0 - 31.0, h]), 13.0, 600, 1, c, self.a);
                }
            }
            Mode::Track => {
                if let Some(m) = &d.media {
                    self.text(&m.title, [58.0, 10.0, w - 58.0 - 52.0, 19.0], 13.5, 600, -1, 1.0);
                    self.text(&m.artist, [58.0, 28.0, w - 58.0 - 52.0, 18.0], 12.0, 400, -1, 0.68);
                    self.bars(w - 42.0, h / 2.0, 18.0, d);
                }
            }
            Mode::Volume => {
                let v = if d.muted { 0.0 } else { d.volume };
                self.speaker(16.0, h / 2.0, v, d.muted);
                let bw = w - 44.0 - 58.0;
                self.fill([44.0, h / 2.0 - 3.0, bw, 6.0], 3.0, self.ink(), 0.20);
                self.fill([44.0, h / 2.0 - 3.0, bw * v, 6.0], 3.0, self.ink(), 1.0);
                self.text(&format!("{} %", (v * 100.0).round()), [w - 58.0, 0.0, 44.0, h], 12.5, 600, 1, 1.0);
            }
            Mode::Power => {
                let (p, c) = d.battery.unwrap_or((100, true));
                self.text(if c { d.t("Nabíja sa", "Charging") } else { d.t("Na batérii", "On battery") }, [18.0, 0.0, 130.0, h], 13.0, 600, -1, 1.0);
                self.text(&format!("{p} %"), [120.0, 0.0, w - 120.0 - 52.0, h], 13.0, 600, 1, 1.0);
                self.battery(w - 43.0, h / 2.0, p, c);
            }
            Mode::TimerDone => {
                let c = self.accent(ORANGE);
                self.arc((28.0, h / 2.0), 8.5, 0.0, 1.0, 2.4, c, 1.0);
                self.fill([26.9, h / 2.0 - 5.0, 2.2, 6.0], 1.1, c, 1.0);
                self.fill([26.9, h / 2.0 - 1.0, 5.4, 2.2], 1.1, c, 1.0);
                self.text(d.t("Čas vypršal", "Time's up"), [48.0, 0.0, w - 70.0, h], 14.0, 600, -1, 1.0);
            }
            Mode::Player => {
                if let Some(m) = &d.media {
                    self.text(&m.title, [94.0, 25.0, w - 94.0 - 56.0, 25.0], 16.5, 600, -1, 1.0);
                    self.text(&m.artist, [94.0, 50.0, w - 94.0 - 56.0, 20.0], 13.0, 400, -1, 0.68);
                    self.bars(w - 42.0, 48.0, 22.0, d);
                    if m.duration > 1.0 {
                        let (now, k) = (m.now(), (m.now() / m.duration) as f32);
                        let t = if hot == Some(Action::Seek) { 7.0 } else { 5.0 };
                        self.fill([66.0, 97.0 - t / 2.0, 248.0, t], t / 2.0, self.ink(), 0.20);
                        self.fill([66.0, 97.0 - t / 2.0, (248.0 * k).max(t), t], t / 2.0, self.ink(), 0.95);
                        self.text(&clock(now as f32), [18.0, 88.0, 44.0, 18.0], 11.0, 500, -1, 0.7);
                        self.text(&format!("-{}", clock((m.duration - now) as f32)), [318.0, 88.0, 44.0, 18.0], 11.0, 500, 1, 0.7);
                    }
                    let y = 130.0;
                    for (cx, s) in [(132.0, -1.0), (248.0, 1.0)] {
                        for o in [-8.0, 0.5] {
                            self.poly(&[(cx + s * o, y - 6.5), (cx + s * (o + 8.0), y), (cx + s * o, y + 6.5)], 1.6, 1.0);
                        }
                    }
                    if m.playing {
                        self.fill([182.0, y - 9.0, 5.4, 18.0], 1.8, self.ink(), 1.0);
                        self.fill([192.6, y - 9.0, 5.4, 18.0], 1.8, self.ink(), 1.0);
                    } else {
                        self.poly(&[(184.0, y - 9.0), (199.5, y), (184.0, y + 9.0)], 2.0, 1.0);
                    }
                }
            }
            Mode::Home => {
                self.text(&d.time, [20.0, 14.0, 220.0, 50.0], 40.0, 600, -1, 1.0);
                self.text(&d.date, [22.0, 63.0, 260.0, 20.0], 13.0, 400, -1, 0.7);
                if let Some((p, c)) = d.battery {
                    self.battery(w - 47.0, 39.0, p, c);
                    self.text(&format!("{p} %"), [w - 120.0, 29.0, 66.0, 20.0], 13.0, 600, 1, 1.0);
                }
                for (act, r) in buttons(m, d) {
                    match act {
                        Action::Timer(n) => self.text(&format!("{n} min"), r, 13.0, 600, 0, 1.0),
                        Action::AddMinute => self.text("+1 min", r, 13.0, 600, 0, 1.0),
                        Action::CancelTimer => self.text(d.t("Zrušiť", "Cancel"), r, 13.0, 600, 0, 1.0),
                        Action::Style => {
                            // Half-filled disc: switches between glass and solid.
                            let c = (r[0] + 16.0, r[1] + 16.0);
                            self.arc(c, 6.5, 0.0, 1.0, 1.5, self.ink(), 1.0);
                            if d.glass {
                                self.arc(c, 3.0, 0.0, 0.5, 6.0, self.ink(), 0.9);
                            } else {
                                self.fill([c.0 - 6.0, c.1 - 6.0, 12.0, 12.0], 6.0, self.ink(), 0.9);
                            }
                        }
                        _ => {}
                    }
                }
                if let Some((left, total)) = d.timer {
                    let c = self.accent(ORANGE);
                    self.arc((36.0, 114.0), 11.0, 0.0, 1.0, 3.0, c, 0.25);
                    self.arc((36.0, 114.0), 11.0, 0.0, left / total, 3.0, c, 1.0);
                    self.g.text(&clock(left.ceil()), self.at([58.0, 98.0, 100.0, 32.0]), 20.0, 600, -1, c, self.a);
                }
            }
        }
        if matches!(m, Mode::Player | Mode::Home) && d.media.is_some() {
            for (i, p) in [Mode::Player, Mode::Home].into_iter().enumerate() {
                let x = w / 2.0 - 8.0 + 16.0 * i as f32;
                self.fill([x - 2.5, h - 12.0, 5.0, 5.0], 2.5, self.ink(), if p == m { 0.95 } else { 0.3 });
            }
        }
    }
}
