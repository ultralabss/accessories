//! The song on the screen: its lines beside each other, the light that follows the words, and the player below.
use crate::{
    gfx::decode_pixels,
    paint::*,
    words::{self, Look, Place},
};
use std::rc::Rc;
use windows::{core::Result, Win32::Graphics::Direct2D::ID2D1Bitmap1};

/// What is played now.
#[derive(Clone, Default)]
pub struct Now {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub at: f64,
    /// 0 when the player does not say.
    pub length: f64,
}
pub enum Cover<'a> {
    None,
    /// PNG or JPEG.
    File(&'a [u8]),
    #[allow(dead_code)]
    Pixels(u32, u32, &'a [u8]),
}

struct Word {
    shape: Rc<Shape>,
    at: Place,
    start: f64,
}
struct Line {
    start: f64,
    words: Vec<Word>,
    size: (f32, f32),
    /// Its middle, on the sheet of all lines, and the way from the one before.
    x: f32,
    y: f32,
    way: words::Way,
    /// Whether it is the one sung or next to it, 0..1.
    near: f32,
    /// The largest word again, only as an outline behind.
    ghost: Option<(Rc<Shape>, f32)>,
    /// 0 waits or is over, 1 is sung.
    on: f32,
    /// Made when it is over.
    past: Option<ID2D1Bitmap1>,
}
pub struct Song {
    pub title: String,
    pub artist: String,
    lines: Vec<Line>,
    cover: Option<ID2D1Bitmap1>,
    main: Rgb,
    other: Rgb,
    bars: Vec<f32>,
}

const BARS: usize = 72;
/// Around the blurred picture of a line.
const EDGE: f32 = 60.0;
/// The middle of the words, as a part of the height.
const MIDDLE: f32 = 0.435;
/// Below the player.
const FLOOR: f32 = 0.97;
/// Without words for so long the title comes back.
const QUIET: f64 = 7.0;

/// A title without what is added for shops and videos.
fn short(title: &str) -> String {
    let cut = [" (", " [", " - "].iter().filter_map(|c| title.find(c)).filter(|i| *i > 0).min().unwrap_or(title.len());
    let t = title[..cut].trim();
    if t.is_empty() { title.trim().into() } else { t.into() }
}

impl Song {
    pub fn new(c: &Canvas, now: &Now, cover: Cover, lyrics: Option<&[(f64, String)]>) -> Song {
        let (px, colours) = match cover {
            Cover::File(b) => match decode_pixels(b, Some(256)) {
                Ok(p) => (Some(p.clone()), words::colours(&p.2)),
                Err(_) => (None, words::colours(&[])),
            },
            Cover::Pixels(w, h, p) => (Some((w, h, p.to_vec())), words::colours(p)),
            Cover::None => (None, words::colours(&[])),
        };
        let seed = words::seed(&format!("{}\n{}", now.title, now.artist));
        let mut s = Song {
            title: now.title.clone(),
            artist: now.artist.clone(),
            lines: vec![],
            cover: px.and_then(|(w, h, p)| c.picture(w, h, &p)),
            main: colours.0,
            other: colours.1,
            bars: (0..BARS as u64).map(|i| {
                let r = |n: u64| (words::mix(seed ^ (n * 7919)) % 1000) as f32 / 1000.0;
                (0.30 + 0.45 * r(i / 5) + 0.35 * (r(i + 1000) - 0.5)).clamp(0.14, 1.0)
            }).collect(),
        };
        // The title stands before the first line and where nobody sings for long.
        let title = short(&now.title);
        let mut plan: Vec<(f64, f64, String, bool)> = vec![(f64::MIN, f64::MIN, title.clone(), true)];
        let lyrics = lyrics.unwrap_or(&[]);
        for (i, (t, text)) in lyrics.iter().enumerate() {
            let end = lyrics.get(i + 1).map_or(if now.length > *t { now.length } else { t + 6.0 }, |n| n.0);
            let bare = !text.chars().any(char::is_alphanumeric);
            if !bare {
                plan.push((*t, end, text.clone(), false));
            } else if end - t > QUIET && plan.last().is_some_and(|p| !p.3) {
                plan.push((*t, end, title.clone(), true));
            }
        }
        let mut last = None;
        for (i, (start, end, text, is_title)) in plan.into_iter().enumerate() {
            let r = words::mix(seed.wrapping_add(i as u64));
            let text = if !is_title && r % 5 == 0 { text } else { text.to_uppercase() };
            let list: Vec<(String, Rc<Shape>)> = words::split(&text).into_iter().filter_map(|w| c.shape(&w).map(|s| (w, s))).collect();
            if list.is_empty() {
                continue;
            }
            let ink: Vec<_> = list.iter().map(|w| w.1.ink).collect();
            let right = words::from_right(&text);
            let look = if is_title || right || r / 7 % 5 < 3 || last == Some(Look::Poster) { Look::Block } else { Look::Poster };
            last = Some(look);
            let (places, size) = words::place(&ink, look, right, c.vw, c.vh);
            let names: Vec<String> = list.iter().map(|w| w.0.clone()).collect();
            let times = words::times(&names, start, end);
            let ghost = list.iter().zip(&places).max_by(|a, b| (a.1.size * a.0 .1.ink.right).total_cmp(&(b.1.size * b.0 .1.ink.right))).map(|(w, _)| (w.1.clone(), (c.vw * 1.25 / w.1.ink.right.max(0.3)).min(c.vh * 0.62)));
            let words = list.into_iter().zip(places).zip(times).map(|((w, at), start)| Word { shape: w.1, at, start }).collect();
            s.lines.push(Line { start, words, size, x: 0.0, y: 0.0, way: (1.0, 0.0), near: 0.0, ghost, on: 0.0, past: None });
        }
        let sizes: Vec<_> = s.lines.iter().map(|l| l.size).collect();
        for (l, ((x, y), way)) in s.lines.iter_mut().zip(words::route(&sizes, seed, c.vw, c.vh, MIDDLE, FLOOR)) {
            (l.x, l.y, l.way) = (x, y, way);
        }
        s
    }
    /// The line for a moment. It comes a little before it is sung, but not before the last one is over.
    fn line(&self, t: f64) -> usize {
        let n = self.lines.partition_point(|l| l.start <= t + 0.5).max(1) - 1;
        let Some(l) = self.lines.get(n).filter(|l| n > 0 && l.start > t) else { return n };
        let before = self.lines[n - 1].words.last().map_or(f64::MIN, |w| w.start);
        let early = ((l.start - before) * 0.55).clamp(0.0, 0.5);
        if l.start - early <= t { n } else { n - 1 }
    }
}

struct Move {
    from: (f32, f32),
    to: (f32, f32),
    /// How fast it was when the last one was left, so that the turn is a curve and no corner.
    speed: (f32, f32),
    t: f32,
    secs: f32,
}
pub struct Scene {
    song: Option<Song>,
    next: Option<Song>,
    /// How much of the song is to be seen.
    a: f32,
    now: Now,
    cur: usize,
    at: Move,
    /// While a line is sung, the view leans towards where the next one will come from.
    lean: (f32, f32),
    /// The light, on the screen.
    spot: (f32, f32),
    level: f32,
    main: Rgb,
    other: Rgb,
    /// How much of the buttons is to be seen.
    pub buttons: f32,
    pub over: Option<Button>,
    clock: f32,
    /// When the title was last written.
    title: f32,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Button {
    Prev,
    Toggle,
    Next,
    Close,
}

impl Scene {
    pub fn new(c: &Canvas) -> Scene {
        let (main, other) = words::colours(&[]);
        Scene { song: None, next: None, a: 0.0, now: Now::default(), cur: 0, at: Move { from: (0.0, 0.0), to: (0.0, 0.0), speed: (0.0, 0.0), t: 1.0, secs: 1.0 }, lean: (0.0, 0.0), spot: (c.vw / 2.0, c.vh * MIDDLE), level: 0.0, main, other, buttons: 0.0, over: None, clock: 0.0, title: 0.0 }
    }
    /// Shows another song, or the same one with its words, once the old one has faded.
    pub fn play(&mut self, s: Song) {
        self.next = Some(s);
    }
    pub fn colours(&self) -> (Rgb, Rgb) {
        (self.main, self.other)
    }

    pub fn step(&mut self, c: &Canvas, dt: f32, now: Now, level: f32, buttons: bool) {
        self.clock += dt;
        self.now = now;
        let near = |v: &mut f32, to: f32, rate: f32| *v += (to - *v) * (1.0 - (-dt * rate).exp());
        let rate = if level > self.level { 22.0 } else { 5.0 };
        near(&mut self.level, level, rate);
        self.buttons = (self.buttons + if buttons { dt / 0.18 } else { -dt / 0.35 }).clamp(0.0, 1.0);
        if self.next.is_some() {
            self.a = (self.a - dt / 0.35).max(0.0);
            if self.a <= 0.0 || self.song.is_none() {
                self.song = self.next.take();
                self.title = self.clock;
                let s = self.song.as_ref().unwrap();
                self.cur = s.line(self.now.at);
                let (to, way) = s.lines.get(self.cur).map_or(((0.0, 0.0), (1.0, 0.0)), |l| ((l.x, l.y), l.way));
                let d = c.vw * 0.12;
                self.at = Move { from: (to.0 - way.0 * d, to.1 - way.1 * d), to, speed: (0.0, 0.0), t: 0.0, secs: 0.9 };
                self.lean = (0.0, 0.0);
            }
        } else {
            self.a = (self.a + dt / 0.5).min(1.0);
        }
        let Some(s) = &mut self.song else { return };
        for i in 0..3 {
            near(&mut self.main[i], s.main[i], 1.7);
            near(&mut self.other[i], s.other[i], 1.3);
        }
        let n = s.line(self.now.at);
        let before = place(&self.at);
        self.at.t += dt;
        let now_at = place(&self.at);
        let to = s.lines.get(n + 1).map_or((0.0, 0.0), |l| (l.way.0 * 30.0, l.way.1 * 30.0));
        if self.at.t > self.at.secs {
            near(&mut self.lean.0, to.0, 0.45);
            near(&mut self.lean.1, to.1, 0.45);
        }
        if n != self.cur && n < s.lines.len() {
            let here = (now_at.0 + self.lean.0, now_at.1 + self.lean.1);
            let to = (s.lines[n].x, s.lines[n].y);
            // After a jump in the song only the last piece of the way is shown.
            let (dx, dy) = (here.0 - to.0, here.1 - to.1);
            let k = if n == self.cur + 1 { 1.0 } else { (c.vw * 1.1 / dx.hypot(dy).max(1.0)).min(1.0) };
            let speed = if n == self.cur + 1 { ((now_at.0 - before.0) / dt.max(0.001), (now_at.1 - before.1) / dt.max(0.001)) } else { (0.0, 0.0) };
            self.at = Move { from: (to.0 + dx * k, to.1 + dy * k), to, speed, t: 0.0, secs: 0.9 };
            self.lean = (0.0, 0.0);
            self.cur = n;
            if s.lines[n].start == f64::MIN {
                self.title = self.clock;
            }
        }
        for (i, l) in s.lines.iter_mut().enumerate() {
            let to = if i == n { 1.0 } else { 0.0 };
            if l.on != to {
                l.on = (l.on + if to > l.on { dt / 0.45 } else { -dt / 0.55 }).clamp(0.0, 1.0);
            }
            let beside = i + 1 >= n && i <= n + 1;
            l.near = (l.near + if beside { dt / 0.5 } else { -dt / 0.7 }).clamp(0.0, 1.0);
            if i < n && i + 2 >= n && l.past.is_none() {
                l.past = blur(c, l).ok();
            } else if i + 4 < n || i > n + 4 {
                l.past = None;
            }
        }
        // The light goes to the word that is sung, and wanders when there is none.
        let (mut x, mut y) = (c.vw / 2.0 + (self.clock * 0.31).sin() * c.vw * 0.12, c.vh * (MIDDLE + 0.08 * (self.clock * 0.23).cos()));
        let here = place(&self.at);
        let here = (here.0 + self.lean.0, here.1 + self.lean.1);
        if let Some(l) = s.lines.get(n).filter(|l| l.start > f64::MIN) {
            if let Some(w) = l.words.iter().rev().find(|w| w.start <= self.now.at) {
                let i = w.shape.ink;
                x = c.vw / 2.0 + l.x - here.0 + w.at.x + (i.left + i.right) / 2.0 * w.at.size;
                y = c.vh * MIDDLE + l.y - here.1 + w.at.y + (i.top + i.bottom) / 2.0 * w.at.size;
            }
        }
        near(&mut self.spot.0, x.clamp(0.0, c.vw), 4.5);
        near(&mut self.spot.1, y.clamp(0.0, c.vh), 4.5);
        // Nothing stands at the same place for hours.
        c.shift.set(((self.clock / 47.0).sin() * 9.0, (self.clock / 61.0).cos() * 7.0 - 7.0));
    }

    pub fn back(&self, c: &Canvas) {
        backdrop(c, self.main, self.other, Some((self.spot, self.level)), self.clock);
    }
    pub fn front(&self, c: &Canvas) {
        if let Some(s) = &self.song {
            self.words(c, s);
            self.player(c, s);
        }
        if self.buttons > 0.0 {
            let (r, a) = (rect(c, Button::Close), self.buttons);
            let on = self.over == Some(Button::Close);
            c.round(r, r[2] / 2.0, [1.0; 3], a * if on { 0.20 } else { 0.10 });
            let (x, y, d) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, 6.5);
            c.line((x - d, y - d), (x + d, y + d), 2.0, [1.0; 3], a * 0.9);
            c.line((x - d, y + d), (x + d, y - d), 2.0, [1.0; 3], a * 0.9);
        }
    }

    fn words(&self, c: &Canvas, s: &Song) {
        let here = place(&self.at);
        let here = (here.0 + self.lean.0, here.1 + self.lean.1);
        // In the colours of the cover, but always light enough to be read.
        let lit = words::at_least(self.main, 0.74);
        let Some(light) = c.glow(self.spot, c.vw * 0.5, &[(0.0, lit, 0.96), (0.45, words::at_least(self.main, 0.52), 0.92), (1.0, words::at_least(self.other, 0.36), 0.84)]) else { return };
        let wire = blend(self.main, [1.0; 3], 0.8);
        let t = self.now.at;
        for (i, l) in s.lines.iter().enumerate() {
            if l.near <= 0.0 {
                continue;
            }
            let (mx, my) = (c.vw / 2.0 + l.x - here.0, c.vh * MIDDLE + l.y - here.1);
            // Behind everything and slower, so it seems to be far away.
            if let Some((g, size)) = l.ghost.as_ref().filter(|_| l.on > 0.0) {
                let x = c.vw / 2.0 + (l.x - here.0) * 0.35 - (g.ink.left + g.ink.right) / 2.0 * size - (self.clock * 0.11).sin() * 40.0;
                c.word(g, (x, c.vh * 1.0 + (l.y - here.1) * 0.35 - g.ink.bottom * size), *size, None, 0.0, (1.2, wire, 0.055 * l.on * self.a));
            }
            if mx + l.size.0 / 2.0 + EDGE < 0.0 || mx - l.size.0 / 2.0 > c.vw + EDGE || my + l.size.1 / 2.0 + EDGE < 0.0 || my - l.size.1 / 2.0 > c.vh + EDGE {
                continue;
            }
            let over = i < self.cur;
            // The player stays free when a line leaves downwards or comes from there.
            let seen = l.near * self.a * (1.0 - words::soft((my + l.size.1 / 2.0 - c.vh * 0.86) / (c.vh * 0.18)));
            if let Some(p) = l.past.as_ref().filter(|_| over) {
                c.stamp(p, [mx - l.size.0 / 2.0 - EDGE, my - l.size.1 / 2.0 - EDGE, l.size.0 + 2.0 * EDGE, l.size.1 + 2.0 * EDGE], 0.16 * (1.0 - l.on) * seen);
            }
            for (n, w) in l.words.iter().enumerate() {
                // The title needs nobody to sing it.
                let since = if l.start == f64::MIN { self.clock - self.title - 0.25 - n as f32 * 0.12 } else { (t - w.start) as f32 };
                let k = words::soft(since / 0.26);
                // Each word comes from the side its line came from.
                let far = (1.0 - k) * (w.at.size * 0.12).min(22.0);
                let (x, y) = (mx + w.at.x + l.way.0 * far, my + w.at.y + l.way.1 * far);
                let shown = if over { l.on } else { 1.0 } * seen;
                if k < 1.0 && !over {
                    c.word(&w.shape, (x, y), w.at.size, None, 0.022 * (1.0 - k) * shown * (0.5 + 0.5 * l.on), (1.2, wire, (0.05 + 0.08 * l.on) * (1.0 - k) * shown));
                }
                if k > 0.0 && (i == self.cur || over) {
                    let fresh = (1.0 - since / 0.8).clamp(0.0, 1.0).powi(2) * 0.45;
                    c.word(&w.shape, (x, y), w.at.size, Some((&light, k * shown)), fresh * k * shown, (1.3, wire, 0.62 * k * shown));
                }
            }
        }
    }

    fn player(&self, c: &Canvas, s: &Song) {
        let (white, a, b) = ([1.0; 3], self.a, self.buttons);
        let [x, y, w, h] = strip(c);
        c.round([x, y, h, h], 15.0, blend(self.main, [0.1; 3], 0.7), a);
        match &s.cover {
            Some(p) => c.cover(p, [x, y, h, h], 15.0, a),
            None => c.text("♪", [x, y, h, h], 30.0, 0, white, a * 0.7),
        }
        let (left, right) = (x + h + 18.0, x + w);
        let wide = right - left - 128.0 * b;
        c.text(&s.title, [left, y - 1.0, wide, 24.0], 18.0, -1, white, a * 0.95);
        c.text(&s.artist, [left, y + 22.0, wide, 20.0], 14.5, -1, white, a * 0.55);
        for k in [Button::Prev, Button::Toggle, Button::Next] {
            let r = rect(c, k);
            let (mx, my) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
            let on = self.over == Some(k);
            c.round(r, r[2] / 2.0, white, a * b * if on { 0.22 } else { 0.11 });
            let o = a * b * 0.95;
            match k {
                Button::Toggle if self.now.playing => {
                    c.round([mx - 5.0, my - 6.0, 3.6, 12.0], 1.2, white, o);
                    c.round([mx + 1.4, my - 6.0, 3.6, 12.0], 1.2, white, o);
                }
                Button::Toggle => c.arrow((mx, my), 6.5, 1.0, white, o),
                k => {
                    let way = if k == Button::Next { 1.0 } else { -1.0 };
                    c.arrow((mx - way, my), 5.0, way, white, o);
                    c.round([mx + way * 5.0 - 0.9, my - 5.0, 1.8, 10.0], 0.9, white, o);
                }
            }
        }
        if self.now.length < 1.0 {
            return;
        }
        let (my, side) = (y + h - 11.0, 46.0);
        let time = |t: f64| { let t = t.max(0.0) as u32; if t < 3600 { format!("{}:{:02}", t / 60, t % 60) } else { format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60) } };
        c.text(&time(self.now.at), [left, my - 9.0, side, 18.0], 13.0, -1, white, a * 0.6);
        c.text(&time(self.now.length), [right - side, my - 9.0, side, 18.0], 13.0, 1, white, a * 0.6);
        let (from, each) = (left + side, (right - left - side * 2.0) / BARS as f32);
        let done = (self.now.at / self.now.length) as f32 * BARS as f32;
        for (i, v) in s.bars.iter().enumerate() {
            // The bars at the moment that is played move with the sound.
            let close = (1.0 - (i as f32 + 0.5 - done).abs() / 4.0).max(0.0);
            let tall = (18.0 * (v + close * self.level * 0.9)).clamp(3.0, 26.0);
            let played = (done - i as f32).clamp(0.0, 1.0);
            c.round([from + i as f32 * each, my - tall / 2.0, each * 0.52, tall], each * 0.26, blend(white, lighter(self.main), 0.35), a * (0.22 + 0.70 * played));
        }
    }
}

fn lighter(c: Rgb) -> Rgb {
    blend(c, [1.0; 3], 0.5)
}
fn place(m: &Move) -> (f32, f32) {
    let (k, rest) = (words::glide(m.t / m.secs), (1.0 - m.t / m.secs).max(0.0));
    let on = |from: f32, to: f32, v: f32| from + (to - from) * k + v * m.t * rest * rest * rest;
    (on(m.from.0, m.to.0, m.speed.0), on(m.from.1, m.to.1, m.speed.1))
}
/// The player.
fn strip(c: &Canvas) -> [f32; 4] {
    let w = (c.vw * 0.86).min(560.0);
    [(c.vw - w) / 2.0, c.vh * 0.885, w, 68.0]
}
pub fn rect(c: &Canvas, b: Button) -> [f32; 4] {
    let [x, y, w, _] = strip(c);
    let at = |n: f32| [x + w - 112.0 + n * 39.0, y + 2.0, 34.0, 34.0];
    match b {
        Button::Prev => at(0.0),
        Button::Toggle => at(1.0),
        Button::Next => at(2.0),
        Button::Close => [c.vw - 76.0, 36.0, 40.0, 40.0],
    }
}
/// The button at a point of the window in pixels.
pub fn hit(c: &Canvas, x: i32, y: i32) -> Option<Button> {
    let (dx, dy) = c.shift.get();
    let (x, y) = (x as f32 / c.s - dx, y as f32 / c.s - dy);
    [Button::Prev, Button::Toggle, Button::Next, Button::Close].into_iter().find(|b| {
        let r = rect(c, *b);
        x >= r[0] - 3.0 && y >= r[1] - 3.0 && x <= r[0] + r[2] + 3.0 && y <= r[1] + r[3] + 3.0
    })
}

/// The dark with soft light in the colours of the cover. Alone on the other screens.
pub fn backdrop(c: &Canvas, main: Rgb, other: Rgb, light: Option<((f32, f32), f32)>, clock: f32) {
    c.fall(blend([0.085, 0.086, 0.098], main, 0.09), blend([0.018, 0.018, 0.024], other, 0.05));
    let soft = |rgb: Rgb, a: f32| [(0.0, rgb, a), (0.35, rgb, a * 0.55), (0.7, rgb, a * 0.14), (1.0, rgb, 0.0)];
    let wide = c.vw.max(c.vh);
    let (x, y) = (c.vw * (0.16 + 0.07 * (clock * 0.07).sin()), c.vh * (0.95 + 0.08 * (clock * 0.05).cos()));
    c.glow((x, y), wide * 0.55, &soft(other, 0.34 * words::dim(other))).inspect(|b| c.flood(b));
    let (at, level) = light.unwrap_or(((c.vw * 0.6, c.vh * 0.3), 0.0));
    c.glow(at, wide * (0.44 + 0.05 * level), &soft(main, (0.34 + 0.12 * level) * words::dim(main))).inspect(|b| c.flood(b));
}

fn blur(c: &Canvas, l: &Line) -> Result<ID2D1Bitmap1> {
    let (w, h) = (l.size.0 + 2.0 * EDGE, l.size.1 + 2.0 * EDGE);
    c.blurred(w, h, |c, k| {
        for o in &l.words {
            c.word(&o.shape, ((o.at.x + w / 2.0) * k, (o.at.y + h / 2.0) * k), o.at.size * k, None, 0.9, (1.0, [1.0; 3], 0.0));
        }
    })
}
