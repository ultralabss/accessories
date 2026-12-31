//! The dock, the bar and the control centre in the animations of the README, see `../ui/film.rs`. Panels and tips are
//! the ones of the program; the dock and the bar move and are drawn as in `App::step` and `App::draw`.
use crate::{badge::Badge, bar, config::Edge, dock::*, draw::*, film_kit::*, gfx::*, pop::*, status::*, surface::*, tray::Icon, weather::*};
use std::{collections::HashMap, sync::Arc};
use windows::{core::Result, Win32::Foundation::*};

const SIZE: f32 = 48.0;
/// Our own programs, so that no picture shows the mark of somebody else.
const APPS: [(&str, &str); 7] = [("files", "Files"), ("view", "Ultra View"), ("shot", "Screenshots"), ("tasks", "Tasks"), ("drop", "uDrop"), ("settings", "Settings"), ("setup", "Setup")];

struct Play {
    film: Film,
    m: bar::Model,
    dock: Surface,
    line: Surface,
    panel: Pop,
    tip: Pop,
    cells: Vec<Cell>,
    len: f32,
    icons: HashMap<String, crate::apps::Pixels>,
    show: Spring,
    /// The look of Windows: one bar as wide as the screen.
    full: bool,
    hot: Option<bar::Hit>,
    warm: Spring,
    over: Option<usize>,
    since: f32,
    held: bool,
    hand: (f32, f32),
}

fn model(win: bool, icons: &HashMap<String, crate::apps::Pixels>, cover: &crate::apps::Pixels) -> bar::Model {
    let hour = |hour, temp, s: &str| Hour { hour, temp, symbol: s.into() };
    bar::Model {
        tray: ["drop", "shot", "view"].iter().enumerate().map(|(n, k)| Icon { hwnd: n as isize, uid: 1, tip: k.to_string(), px: Some(icons[*k].clone()), ..Default::default() }).collect(),
        tray_menu: win,
        win_panel: win,
        player: win.then(|| bar::Player { app: "Music".into(), icon: Some(Arc::new(icons["view"].clone())), art: Some(Arc::new(cover.clone())), title: "Midnight City Lights".into(), artist: "Aurora Lane".into(), playing: true, rev: 1 }),
        status: Status {
            net: Net::Wifi, wifi: Some(true), bluetooth: Some(true), mic_muted: Some(false), dark: true, airplane: Some(false),
            networks: [("Home", 92, true, true), ("Office", 60, true, false), ("Coffee shop", 48, false, false)].map(|(n, signal, known, on)| crate::wlan::Network { name: n.into(), signal, profile: known.then(|| n.into()), on }).into(),
            devices: vec![("Headphones".into(), true), ("Mouse".into(), true), ("Game controller".into(), false)],
            outputs: ["Headphones", "Monitor", "Speakers"].iter().enumerate().map(|(i, n)| crate::output::Output { id: i.to_string(), name: n.to_string(), on: i == 0 }).collect(),
            ..Default::default()
        },
        volume: Some((0.42, false)),
        mix: crate::mixer::Mix { routes: true, apps: [("Ultra View", 0.8, false), ("uDrop", 0.45, false)].map(|(n, volume, muted)| crate::mixer::App { key: n.into(), name: n.into(), volume, muted, to: None }).into() },
        mix_icons: [("Ultra View", "view"), ("uDrop", "drop")].map(|(n, k)| (n.to_string(), Arc::new(icons[k].clone()))).into(),
        bright: Some(0.7),
        weather: Some(Weather::Ready(vec![hour(20, 4.0, "partlycloudy_night"), hour(21, 3.0, "clearsky_night"), hour(22, 3.0, "clearsky_night"), hour(23, 2.0, "fog"), hour(0, 1.0, "cloudy"), hour(1, 1.0, "lightsnow"), hour(2, 2.0, "rain")])),
        date: "Mon 28 12".into(),
        time: "20:51".into(),
        vpn: crate::vpn::Menu::new(false),
        ..Default::default()
    }
}

impl Play {
    fn new(dir: &str, back: &str, name: &str, s: f32, full: bool) -> Result<Play> {
        let film = Film::new(dir, back, name, s);
        let (w, h) = film.dips();
        let open = |f: &Film, a: [f32; 4]| -> Result<Surface> {
            let [l, t, w, h] = f.area(a);
            let mut g = Gfx::new(Target::Offscreen, w as u32, h as u32)?;
            g.set_background(&f.behind([l, t, w, h]));
            let mut s = Surface::new(HWND::default());
            (s.area, s.s, s.ink) = (RECT { left: l, top: t, right: l + w, bottom: t + h }, f.s, Some(Ink::new(g, f.s)));
            Ok(s)
        };
        let picture = |n: &str| decode_pixels(&std::fs::read(format!("{dir}/{n}.png")).unwrap_or_else(|_| panic!("{n}.png")), None).unwrap();
        let mut icons: HashMap<String, _> = APPS.iter().map(|a| (a.0.to_string(), picture(a.0))).collect();
        icons.insert("bin".into(), picture("bin"));
        let mut cells = vec![Cell::new(Kind::Start, "start".into(), String::new())];
        cells.extend(APPS[..6].iter().enumerate().map(|(n, a)| Cell::new(Kind::App(n), a.0.into(), a.0.into())));
        cells.extend([Cell::new(Kind::Divider, "|".into(), String::new()), Cell::new(Kind::Bin, "bin".into(), "bin".into())]);
        cells.iter_mut().for_each(|c| c.grow = Spring::at(1.0));
        (cells[1].running, cells[1].active, cells[2].running, cells[4].running) = (1, true, 1, 1);
        for (n, b) in [(5, Badge::Count(3)), (3, Badge::Dot)] {
            (cells[n].badge, cells[n].pop) = (Some(b), Spring::at(1.0));
        }
        let (mut panel, mut tip) = (Pop::new(HWND::default(), HWND::default()), Pop::new(HWND::default(), HWND::default()));
        panel.surface = open(&film, [w - 420.0, 0.0, 420.0, h])?;
        tip.surface = open(&film, [0.0, h - 300.0, w, 300.0])?;
        for (n, p) in [(1, "win-files"), (2, "win-view"), (4, "win-tasks")] {
            if let Ok(f) = std::fs::read(format!("{dir}/{p}.png")) {
                let p = decode_pixels(&f, None)?;
                tip.peeks.put(n, Some(p.clone()), crate::peek::wash(&p));
            }
        }
        let len = arrange(&mut cells, SIZE, true);
        let m = model(full, &icons, &picture("cover"));
        Ok(Play { dock: open(&film, [0.0, h - 174.0, w, 174.0])?, line: open(&film, if full { [0.0, h - 174.0, w, 174.0] } else { [w / 2.0, 0.0, w / 2.0, 64.0] })?, film, m, panel, tip, cells, len, icons, show: Spring::at(1.0), full, hot: None, warm: Spring::at(0.0), over: None, since: 0.0, held: false, hand: (0.0, 0.0) })
    }
    /// Takes over the film of another look.
    fn after(mut self, last: Play) -> Play {
        (self.film, self.show, self.hand) = (last.film, Spring::at(0.0), last.hand);
        self.show.to = 1.0;
        self
    }
    fn off(&self, s: &Surface) -> (f32, f32) {
        (s.area.left as f32 / s.s, s.area.top as f32 / s.s)
    }
    fn open(&mut self, c: Content) {
        let o = self.off(&self.panel.surface);
        let (w, h) = self.film.dips();
        let (at, dir) = if self.full { ((w - 190.0, h - SIZE - PAD * 2.0 - 10.0), Dir::Up) } else { ((w - 180.0, 48.0), Dir::Down) };
        self.panel.open_at(c, &self.m, (at.0 - o.0, at.1 - o.1), dir, false);
    }
    /// The middle of a button of a panel, which need not be open yet.
    fn spot(&self, c: Content, a: Act) -> (f32, f32) {
        let (w, h) = self.film.dips();
        let z = c.size(&self.m, |_, _, _| 0.0);
        let x = (w - if self.full { 190.0 } else { 180.0 } - z.0 / 2.0).min(w - z.0 - 8.0);
        let y = if self.full { h - SIZE - PAD * 2.0 - 10.0 - z.1 } else { 48.0 };
        let r = c.buttons(&self.m).into_iter().find(|b| b.0 == a).expect("no such button").1;
        (x + r[0] + r[2] / 2.0, y + r[1] + r[3] / 2.0)
    }
    /// The button of the control centre in the bar.
    fn button(&self) -> (f32, f32) {
        let (w, h) = self.film.dips();
        let form = if self.full { bar::Form::Row(SIZE + PAD * 2.0) } else { bar::Form::Line };
        let l = bar::layout(&self.m, form, w / 2.0 - 60.0, |s, z, b| self.line.ink.as_ref().unwrap().g.text_width(s, z, b));
        let r = l.items.iter().find(|i| i.0 == bar::Hit::Control).expect("no control centre").1;
        (w - 8.0 - l.size.0 + r[0] + r[2] / 2.0, if self.full { h - PAD - SIZE / 2.0 } else { 24.0 })
    }
    /// The place of the volume `v` in the control centre.
    fn volume(&self, v: f32) -> (f32, f32) {
        let (whole, part) = (self.spot(Content::Control, Act::Outputs), self.spot(Content::Control, Act::Volume));
        let (x, wide) = crate::controls::track([whole.0 - 148.0, 0.0, 296.0, crate::controls::SLIDER]);
        (x + wide * v, part.1)
    }
    fn stand(&self) -> (Lens, Stand) {
        let (w, _) = self.film.dips();
        (lens(&self.cells, SIZE, self.len), Stand { edge: Edge::Bottom, mid: w / 2.0, depth: 174.0, size: SIZE, gap: if self.full { 0.0 } else { GAP }, pad: PAD, full: self.full.then_some(w) })
    }
    fn press(&mut self) {
        self.held = true;
        self.panel.press(&self.m);
        if let Some(c) = self.over.map(|n| &mut self.cells[n]) {
            c.press.to = 1.0;
        }
    }
    fn release(&mut self) {
        self.held = false;
        self.cells.iter_mut().for_each(|c| c.press.to = 0.0);
        if let Some(c) = self.over.map(|n| &mut self.cells[n]) {
            c.running = 1;
            c.hop.v = 13.0;
        }
        if self.hot.is_some() {
            return if self.panel.open() { self.panel.close() } else { self.open(Content::Control) };
        }
        let act = self.panel.release(&self.m);
        let s = &mut self.m.status;
        match act {
            Some(Act::Bluetooth) => s.bluetooth = s.bluetooth.map(|b| !b),
            Some(Act::Wifi) => s.wifi = s.wifi.map(|b| !b),
            Some(Act::Awake) => self.m.awake = !self.m.awake,
            Some(Act::Airplane) => s.airplane = s.airplane.map(|b| !b),
            Some(Act::Mic) => s.mic_muted = s.mic_muted.map(|b| !b),
            Some(Act::Devices) => self.open(Content::Bluetooth),
            Some(Act::Outputs) => self.open(Content::Outputs),
            Some(Act::Output(n)) => s.outputs.iter_mut().enumerate().for_each(|(i, o)| o.on = i == n),
            Some(Act::Back) => self.open(Content::Control),
            _ => {}
        }
    }
    /// One frame with the pointer at a place on the stage. `clicks` are the times the button goes down and up.
    fn frame(&mut self, at: (f32, f32), clicks: &[(f32, f32)], arrow: bool) -> Result<()> {
        let (t, h) = (self.film.t(), self.film.dips().1);
        self.hand = at;
        // What is under the pointer.
        let (l, st) = self.stand();
        let near = at.1 > h - st.gap - st.thick() - 6.0;
        let over = l.cells.iter().position(|(x, k)| near && (at.0 - st.mid - x).abs() < SIZE * k / 2.0 + 3.0).filter(|n| self.cells[*n].kind != Kind::Divider);
        if over != self.over {
            (self.over, self.since) = (over, t);
            for (n, c) in self.cells.iter_mut().enumerate() {
                let on = over == Some(n);
                c.mag.aim(on as u8 as f32, if on && !self.full { 3.5 } else { 0.0 });
            }
        }
        if self.full {
            self.cells.iter_mut().for_each(|c| c.mag = Spring::at(0.0));
        }
        let b = self.button();
        self.hot = ((at.0 - b.0).abs() < 14.0 && (at.1 - b.1).abs() < 16.0).then_some(bar::Hit::Control);
        let o = self.off(&self.panel.surface);
        let r = self.panel.target();
        self.panel.pointer = (at.0 - o.0 - r[0], at.1 - o.1 - r[1]);
        let p = self.panel.pointer;
        self.panel.inside = self.panel.open() && p.0 >= 0.0 && p.1 >= 0.0 && p.0 < r[2] && p.1 < r[3];
        // The name at once, windows a little later.
        let o = self.off(&self.tip.surface);
        match over {
            Some(n) if n > 0 && t - self.since > 0.12 => {
                let x = st.mid + l.cells[n].0;
                let y = h - st.gap - PAD - SIZE * (1.0 + GROW) - 12.0;
                let name = APPS.get(n - 1).map_or("Bin", |a| a.1).to_string();
                let c = if t - self.since > 0.45 && self.tip.peeks.get(n as isize).is_some() { Content::Preview(vec![(n as isize, name.clone(), 1.6)], name) } else { Content::Label(name) };
                if self.tip.content != c || !self.tip.open() {
                    self.tip.open_at(c, &self.m, (x - o.0, y - o.1), Dir::Up, true);
                }
            }
            _ => self.tip.close(),
        }
        for (down, up) in clicks {
            if (t - down).abs() < DT / 2.0 {
                self.press();
            }
            if (t - up).abs() < DT / 2.0 {
                self.release();
            }
        }
        if self.held && self.panel.held == Some(Act::Volume) {
            self.m.volume = Some((self.panel.slider(&self.m), false));
        }
        // Everything moves on.
        self.show.step(DT, 210.0, 21.0, 0.002);
        self.warm.to = self.hot.is_some() as u8 as f32;
        self.warm.step(DT, 420.0, 38.0, 0.01);
        for c in &mut self.cells {
            c.press.step(DT, 700.0, 26.0, 0.004);
            if c.mag.to > 0.0 { c.mag.step(DT, 340.0, 27.0, 0.003) } else { c.mag.step(DT, 260.0, 31.0, 0.003) };
            c.hop.step(DT, 500.0, 40.0, 0.004);
        }
        self.tip.step(DT, false, false, &self.m);
        self.panel.step(DT, false, false, &self.m);
        self.draw()?;
        for s in [&self.dock, &self.line].into_iter().chain(self.tip.visible().then_some(&self.tip.surface)).chain(self.panel.visible().then_some(&self.panel.surface)) {
            self.film.put(&s.ink.as_ref().unwrap().g.read_back()?, width(s.area) as usize, (s.area.left, s.area.top));
        }
        if arrow {
            self.film.arrow(at);
        }
        self.film.next();
        Ok(())
    }
    fn draw(&self) -> Result<()> {
        let (w, _) = self.film.dips();
        let show = self.show.x;
        let slid = View { k: 1.0, x: 0.0, y: (1.0 - show) * (SIZE + PAD * 2.0 + 6.0) };
        let (l, st) = self.stand();
        let r = st.glass(&l);
        let v = if self.full { slid } else { View::around(0.6 + 0.4 * show, (r[0] + r[2] / 2.0, st.depth)) };
        let on = |v: View, r: [f32; 4]| [v.x + r[0] * v.k, v.y + r[1] * v.k, r[2] * v.k, r[3] * v.k];
        let round = if self.full { 0.0 } else { (SIZE * 0.24 + PAD).max(20.0) };
        self.dock.frame(Shape { rect: on(v, r), r: round * v.k, attached: false, alpha: show, tint: 0.0 }, 1.0, true, |ink, li| {
            ink.view(v);
            crate::dock::draw(&self.dock, ink, &Scene { cells: &self.cells, lens: &l, stand: st, icons: &self.icons, drag: None }, li)
        })?;
        let measure = |s: &str, z, b| self.line.ink.as_ref().unwrap().g.text_width(s, z, b);
        let form = if self.full { bar::Form::Row(st.thick()) } else { bar::Form::Line };
        let l = bar::layout(&self.m, form, w / 2.0 - 60.0, measure);
        let long = l.size.0;
        let r = if self.full { [w - long - 8.0, st.depth - st.thick(), long, st.thick()] } else { [w / 2.0 - long - 8.0, 8.0, long, bar::LINE] };
        let v = if self.full { slid } else { View::around(0.6 + 0.4 * show, (r[0] + r[2] / 2.0, 0.0)) };
        let rect = if self.full { [-900.0, -900.0, 2.0, 2.0] } else { on(v, r) };
        self.line.frame(Shape { rect, r: bar::LINE / 2.0 * v.k, attached: false, alpha: show, tint: 0.35 }, 1.0, true, |ink, li| {
            ink.view(v);
            bar::draw(&self.line, ink, &self.m, &l, &[], form, (r[0], r[1]), Some((bar::Hit::Control, self.warm.x)), li, 1.0)
        })?;
        if self.tip.visible() {
            self.tip.draw(&self.m, 1.0, true)?;
        }
        if self.panel.visible() {
            self.panel.draw(&self.m, 1.0, true)?;
        }
        Ok(())
    }
}

pub fn run(dir: &str, scene: &str) -> Result<()> {
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    match scene {
        // The whole desktop: over the icons, then up to the control centre.
        "desk" => {
            let mut p = Play::new(dir, "desk", "desk-bar", 1.1, false)?;
            let (w, h) = p.film.dips();
            let (row, x) = (h - 38.0, |p: &Play, n: usize| w / 2.0 + p.cells[n].at.x);
            let away = (w * 0.62, h * 0.55);
            let open = p.button();
            let (low, high) = (p.volume(0.42), p.volume(0.78));
            let tile = p.spot(Content::Control, Act::Awake);
            // The island opens below it, see its own film.
            let isle = w / 2.0;
            let stops = [(0.0, away.0, away.1), (0.8, isle + 20.0, 26.0), (1.1, isle + 20.0, 26.0), (1.8, isle + 10.0, 128.0), (2.7, isle + 10.0, 128.0), (3.6, x(&p, 1), row), (4.7, x(&p, 1), row), (4.95, x(&p, 2), row), (5.2, x(&p, 3), row), (5.45, x(&p, 4), row), (5.7, x(&p, 5), row), (6.0, x(&p, 5), row), (6.7, open.0, open.1), (7.0, open.0, open.1), (7.5, tile.0, tile.1), (7.9, tile.0, tile.1), (8.3, low.0, low.1), (8.4, low.0, low.1), (9.2, high.0, high.1), (9.5, high.0, high.1), (10.1, open.0, open.1), (10.3, open.0, open.1), (11.0, away.0, away.1), (99.0, away.0, away.1)];
            let clicks = [(6.8, 6.9), (7.6, 7.7), (8.4, 9.4), (10.2, 10.3)];
            while p.film.n < 11 * FPS + 10 {
                let at = hand(p.film.t(), &stops);
                p.frame(at, &clicks, true)?;
            }
        }
        // The control centre from close by.
        "glass" => {
            let mut p = Play::new(dir, "glass", "glass", 1.3, false)?;
            let (w, h) = p.film.dips();
            let open = p.button();
            let away = (w - 400.0, h * 0.6);
            let (a, b, c) = (p.volume(0.42), p.volume(0.85), p.volume(0.6));
            let (tile, mic, more) = (p.spot(Content::Control, Act::Awake), p.spot(Content::Control, Act::Mic), p.spot(Content::Control, Act::Devices));
            let more = (more.0 + 26.0, more.1);
            let back = p.spot(Content::Bluetooth, Act::Back);
            let key = p.spot(Content::Bluetooth, Act::Bluetooth);
            let stops = [(0.0, away.0, away.1), (0.7, open.0, open.1), (1.0, open.0, open.1), (1.6, tile.0, tile.1), (1.9, tile.0, tile.1), (2.3, mic.0, mic.1), (2.6, mic.0, mic.1), (3.0, a.0, a.1), (3.1, a.0, a.1), (3.8, b.0, b.1), (4.4, c.0, c.1), (4.7, c.0, c.1), (5.3, more.0, more.1), (5.6, more.0, more.1), (6.4, key.0, key.1), (6.6, key.0, key.1), (7.3, key.0, key.1), (7.9, back.0, back.1), (8.2, back.0, back.1), (9.2, open.0, open.1), (9.4, open.0, open.1), (10.1, away.0, away.1), (99.0, away.0, away.1)];
            let clicks = [(0.8, 0.9), (1.7, 1.8), (2.4, 2.5), (3.1, 4.5), (5.4, 5.5), (6.5, 6.6), (7.2, 7.3), (8.0, 8.1), (9.3, 9.4)];
            while p.film.n < 10 * FPS + 10 {
                let at = hand(p.film.t(), &stops);
                p.frame(at, &clicks, true)?;
            }
        }
        // The look of the Mac, then that of Windows.
        "looks" => {
            let mut p = Play::new(dir, "looks", "looks", 0.92, false)?;
            for win in [false, true, false] {
                if win != p.full {
                    let next = Play::new(dir, "looks", "looks-spare", 0.92, win)?;
                    p = next.after(p);
                }
                let (w, h) = p.film.dips();
                let away = (w * 0.36, h * 0.5);
                let open = p.button();
                let from = p.film.t();
                let long = if p.film.n == 0 { 3.6 } else if win { 4.4 } else { 0.8 };
                let stops = [(from, p.hand.0.max(away.0), if p.hand.1 > 0.0 { p.hand.1 } else { away.1 }), (from + 0.9, open.0, open.1), (from + 1.4, open.0, open.1), (from + 2.0, w - 200.0, h * 0.52), (from + 2.6, w - 200.0, h * 0.52), (from + long - 0.3, away.0, away.1), (from + 99.0, away.0, away.1)];
                let clicks = [(from + 1.0, from + 1.1)];
                while p.film.t() < from + long - 0.001 {
                    let t = p.film.t();
                    if t > from + long - 0.8 && from + long < 8.1 {
                        p.panel.close();
                    }
                    if t > from + long - 0.45 && from + long < 8.1 {
                        p.show.to = 0.0;
                    }
                    let at = if long < 1.0 { away } else { hand(t, &stops) };
                    p.frame(at, if long < 1.0 { &[] } else { &clicks }, true)?;
                }
            }
        }
        _ => eprintln!("no such scene: {scene}"),
    }
    Ok(())
}
