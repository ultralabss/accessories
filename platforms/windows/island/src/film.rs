//! The island in the animations of the README, see `../ui/film.rs`. It moves as in `App::step`.
use crate::{
    draw_island, film_kit::*,
    gfx::*,
    headset::{Device, Kind},
    media::Media,
    shelf::{Item, Shelf},
    view::*,
    Look, Spring,
};
use windows::core::Result;

struct Play {
    g: Gfx,
    film: Film,
    d: Model,
    at: [i32; 4],
    mode: Mode,
    prev: Mode,
    fade: f32,
    size: [Spring; 3],
    art: [Spring; 4],
    split: Spring,
    side: [Spring; 2],
    tint: Spring,
    press: Spring,
    hot: Option<Action>,
}

impl Play {
    fn new(dir: &str, back: &str, name: &str, s: f32) -> Result<Play> {
        let film = Film::new(dir, back, name, s);
        let at = film.area([(film.dips().0 - CANVAS.0) / 2.0, 0.0, CANVAS.0, CANVAS.1]);
        let mut g = Gfx::new(Target::Offscreen, at[2] as u32, at[3] as u32)?;
        g.set_background(&film.behind(at));
        let cover = std::fs::read(format!("{dir}/cover.png")).expect("cover");
        let photo = |n: &str| std::fs::read(format!("{dir}/{n}.png")).ok().and_then(|p| g.decode(&p, 128).ok());
        let item = |name: &str, info: &str, bmp| Item { path: name.into(), name: name.into(), info: info.into(), px: None, bmp };
        let items = vec![item("Aurora.jpg", "3.1 MB", photo("cover")), item("Invoice 118.pdf", "184 kB", photo("pdf")), item("Project", "Folder", photo("folder")), item("Slides.pptx", "8.4 MB", photo("slides")), item("Desktop.png", "1.2 MB", photo("wall"))];
        let device = |name: &str, level, kind| Device { name: name.into(), level: (level, false), kind };
        let media = Media { title: "Midnight City Lights".into(), artist: "Aurora Lane".into(), playing: true, duration: 214.0, position: 83.0, stamp: crate::media::unix_like_now(), ..Default::default() };
        let mut d = Model {
            sk: false, time: "20:51".into(), date: "Monday, 28 December".into(), battery: None, headset: Some((84, false)), offer: 0, shot: None, note: String::new(),
            mic: vec![], mic_muted: false, voice: 0.0, tip: false, tip_w: 0.0, roll: 0.0, sharing: false, vpn: vec![], vpn_time: vec![], vpn_turn: 0.0, vpn_tip: false, vpn_tip_w: 0.0,
            devices: vec![device("Headphones", 84, Kind::Audio), device("Mouse", 62, Kind::Mouse), device("Keyboard", 38, Kind::Keyboard)],
            shelf: Shelf::default(),
            volume: 0.35, muted: false, media: Some(media), art: g.decode(&cover, 192).ok(), bars: [0.3; 5], timer: None, glass: true, stopwatch: None,
            load: crate::system::Load { cpu: 0.27, gpu: Some(0.64), cpu_temp: Some(54.0), gpu_temp: Some(66.0), ghz: Some(4.24), ram: 0.51, ram_used: 10_300_000_000, disk: 0.43, disk_free: 530_000_000_000, down: 3_400_000.0, up: 182_000.0 },
            alarms: vec![], setting: (7, 0), ring: String::new(),
        };
        (d.shelf.items, d.shelf.hotkey) = (items, "Win+Shift+Z".into());
        let (w, h, r) = size(Mode::Compact, &d);
        let a = art_rect(Mode::Compact, &d).unwrap();
        let (sw, sh) = side_size(&d);
        Ok(Play { g, film, at, mode: Mode::Compact, prev: Mode::Compact, fade: 1.0, size: [w, h, r].map(Spring::at), art: [a[0] - w / 2.0, a[1], a[2], a[3]].map(Spring::at), split: Spring::at(100.0), side: [sw, sh].map(Spring::at), tint: Spring::at(0.0), press: Spring::at(0.0), hot: None, d })
    }
    fn go(&mut self, m: Mode) {
        if m == self.mode {
            return;
        }
        (self.prev, self.mode, self.fade) = (self.mode, m, 0.0);
        let (w, h, r) = size(m, &self.d);
        self.size.iter_mut().zip([w, h, r]).for_each(|(s, to)| s.to = to);
        if let Some(a) = art_rect(m, &self.d) {
            let snap = art_rect(self.prev, &self.d).is_none();
            for (s, to) in self.art.iter_mut().zip([a[0] - w / 2.0, a[1], a[2], a[3]]) {
                if snap { *s = Spring::at(to) } else { s.to = to }
            }
        }
        self.split.to = if side(m, &self.d) { 100.0 } else { 0.0 };
        self.tint.to = expanded(m) as u8 as f32;
    }
    /// One frame, with the pointer where it is given.
    fn frame(&mut self, hand: Option<(f32, f32)>) -> Result<()> {
        self.size.iter_mut().for_each(|s| { s.step(DT, 330.0, 27.0); });
        self.art.iter_mut().for_each(|s| { s.step(DT, 330.0, 30.0); });
        self.press.step(DT, 620.0, 17.0);
        self.split.step(DT, 190.0, 19.0);
        self.tint.x += (self.tint.to - self.tint.x) * (1.0 - (-DT * 11.0).exp());
        self.fade = (self.fade + DT / 0.30).min(1.0);
        let t = self.film.t();
        for (i, b) in self.d.bars.iter_mut().enumerate() {
            let q = i as f32;
            // Comes round to where it began every four seconds.
            let turn = |n: f32| (t * n * std::f32::consts::TAU / 4.0 + q * 1.9).sin();
            *b = (0.52 + 0.28 * turn(5.0 + q) + 0.2 * turn(9.0 - q)).clamp(0.12, 1.0);
        }
        if let Some(m) = &mut self.d.media {
            (m.position, m.stamp) = (83.0 + t as f64, crate::media::unix_like_now());
        }
        let ([w, h, r], side) = (self.size.map(|s| s.x), self.side.map(|s| s.x));
        let look = Look { scale: self.film.s, spread: 0.0, lit: [0.0; 3], split: self.split.x, side, tip: 0.0, left_split: 0.0, left: [0.0; 2], left_tip: 0.0, pour: 0.0, attach: 0.0, away: 0.0, peek: 0.0, press: self.press.x, w, h, r, glass: 1.0, light: 0.0, tint: self.tint.x, art: self.art.map(|s| s.x), mode: self.mode, prev: self.prev, fade: self.fade, hot: self.hot };
        draw_island(&self.g, &self.d, look, true)?;
        self.film.put(&self.g.read_back()?, self.at[2] as usize, (self.at[0], self.at[1]));
        if let Some(p) = hand {
            self.film.arrow(p);
        }
        self.film.next();
        Ok(())
    }
}

pub fn run(dir: &str, scene: &str) -> Result<()> {
    match scene {
        // Its part of the whole desktop: the music opens for a while.
        "desk" => {
            let mut p = Play::new(dir, "desk", "desk-island", 1.1)?;
            // The bar is beside it, so it stays narrow.
            p.d.devices.clear();
            while p.film.n < 340 {
                p.go(match p.film.t() { t if (1.0..3.0).contains(&t) => Mode::Main, _ => Mode::Compact });
                p.frame(None)?;
            }
        }
        // Everything it can be, one after another.
        "island" => {
            let mut p = Play::new(dir, "island", "island", 2.0)?;
            let (cx, dots) = (p.film.dips().0 / 2.0, TOP + 13.0);
            let hand_at = [(0.0, cx + 190.0, 190.0), (1.0, cx + 20.0, 26.0), (2.2, cx + 40.0, 130.0), (3.4, cx, dots), (5.5, cx + 16.0, dots), (7.8, cx + 250.0, 210.0), (12.0, cx + 190.0, 190.0)];
            while p.film.n < 12 * FPS {
                let t = p.film.t();
                p.go(match t {
                    t if t < 1.15 => Mode::Compact,
                    t if t < 3.55 => Mode::Main,
                    t if t < 5.65 => Mode::System,
                    t if t < 7.9 => Mode::Files,
                    t if t < 8.8 => Mode::Compact,
                    t if t < 10.6 => Mode::Volume,
                    _ => Mode::Compact,
                });
                if [1.05, 3.45, 5.55].iter().any(|c| (t - c).abs() < DT / 2.0) {
                    p.press.x = 0.9;
                }
                p.d.volume = 0.35 + 0.35 * ((t - 9.0) / 1.0).clamp(0.0, 1.0);
                p.frame(Some(hand(t, &hand_at)))?;
            }
        }
        _ => eprintln!("no such scene: {scene}"),
    }
    Ok(())
}
