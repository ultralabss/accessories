//! The box: icons of the programs in a row, the name of the chosen one, and below it the windows
//! of that program when they are asked for.
use crate::{apps::Pixels, config::Kind, draw::*, lucide, order::Pick, stage, surface::Shape, wheel::{self, Wheel}};
use windows::Win32::Graphics::Direct2D::{Common::D2D_RECT_F, ID2D1Bitmap1, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};

/// Around the box inside its window, for the shadow and the way in.
pub const MARGIN: f32 = 40.0;
const PAD: f32 = 18.0;
const RADIUS: f32 = 30.0;
/// One icon with the space around it, at most and at least.
const BIG: f32 = 98.0;
const SMALL: f32 = 66.0;
const ROWS: usize = 3;
/// The same for the picture of a window, its height by width, and the width from which on
/// another row is not needed.
const BIG_PICTURE: f32 = 224.0;
const SMALL_PICTURE: f32 = 132.0;
const FLAT: f32 = 0.66;
const FINE: f32 = 178.0;
/// No more programs than pictures are kept.
const MOST: usize = 24;
const NAME: f32 = 30.0;
/// The windows with the space above them.
pub const WINDOWS: f32 = 156.0;
pub const PICTURE: f32 = 106.0;
const GAP: f32 = 14.0;
/// The box is never wider than this, nor narrower than the other.
const WIDEST: f32 = 1240.0;
const LEAST: f32 = 240.0;

/// Everything above, between and below the rows.
const REST: f32 = 2.0 * (MARGIN + PAD) + NAME + WINDOWS;

/// Size of the window the box is drawn in. Always the same on one monitor, as the renderer is
/// made anew for another size.
pub fn area(monitor: (f32, f32), kind: Kind) -> (f32, f32) {
    let icons = match kind {
        Kind::Icons => ROWS as f32 * SMALL,
        Kind::Previews => 2.0 * FINE * FLAT * 1.2,
        Kind::Wheel => return monitor,
    };
    ((monitor.0 * 0.94).min(WIDEST + 2.0 * MARGIN), (REST + icons).min(monitor.1))
}

/// Where everything is, in dips of the window. The box grows from its middle to the sides.
#[derive(Clone, Default, Debug)]
pub struct Plan {
    pub cell: f32,
    /// Height of a row; as high as wide for icons.
    pub tall: f32,
    pub previews: bool,
    pub wheel: Option<Wheel>,
    /// How far the windows are out, which makes the cylinder smaller, and the height of the screen.
    pub out: f32,
    high: f32,
    per_row: usize,
    count: usize,
    middle: f32,
    room: f32,
}
impl Plan {
    /// `size` is that of the window.
    pub fn new(count: usize, (width, height): (f32, f32), kind: Kind) -> Plan {
        let room = (width - 2.0 * (MARGIN + PAD)).max(SMALL);
        let high = (height - REST).max(SMALL_PICTURE * FLAT);
        if kind == Kind::Previews {
            return Plan::pictures(count, width, room, high);
        }
        if kind == Kind::Wheel {
            let count = count.min(MOST);
            return Plan { cell: width, tall: height, previews: true, wheel: Some(Wheel::new(count, (width, height))), high: height, per_row: count.max(1), count, middle: width / 2.0, room, ..Default::default() };
        }
        let fit = ((room / SMALL) as usize).max(1);
        let count = count.min(fit * ROWS);
        let (cell, per_row) = if count <= fit { ((room / count.max(1) as f32).min(BIG), count.max(1)) } else { (SMALL, count.div_ceil(count.div_ceil(fit))) };
        Plan { cell, tall: cell, per_row, count, middle: width / 2.0, room, ..Default::default() }
    }
    /// As few rows as leave the pictures large enough to tell the windows apart.
    fn pictures(count: usize, middle: f32, room: f32, high: f32) -> Plan {
        let across = ((room / SMALL_PICTURE) as usize).max(1);
        let rows = ((high / (SMALL_PICTURE * FLAT)) as usize).clamp(1, ROWS);
        let count = count.min(across * rows).min(MOST);
        let size = |r: usize| {
            let per_row = count.div_ceil(r).max(1);
            ((room / per_row as f32).min(high / r as f32 / FLAT).min(BIG_PICTURE), per_row)
        };
        let all = (1..=rows).map(size).filter(|s| s.1 <= across);
        let (cell, per_row) = all.clone().find(|s| s.0 >= FINE).or_else(|| all.max_by(|a, b| a.0.total_cmp(&b.0))).unwrap_or(size(rows));
        Plan { cell, tall: cell * FLAT, previews: true, per_row, count, middle: middle / 2.0, room, ..Default::default() }
    }
    /// How many programs there is room for.
    pub fn count(&self) -> usize {
        self.count
    }
    fn rows(&self) -> usize {
        self.count.div_ceil(self.per_row.max(1)).max(1)
    }
    /// Of the cylinder it is the place in front, where the chosen one comes.
    pub fn icon(&self, n: usize) -> [f32; 4] {
        if let Some(w) = &self.wheel {
            return w.front();
        }
        let (row, col) = (n / self.per_row, n % self.per_row);
        let here = (self.count - row * self.per_row).min(self.per_row) as f32;
        [self.middle - here * self.cell / 2.0 + col as f32 * self.cell, MARGIN + PAD + row as f32 * self.tall, self.cell, self.tall]
    }
    /// Without the windows.
    pub fn height(&self) -> f32 {
        2.0 * PAD + self.rows() as f32 * self.tall + NAME - 6.0
    }
    /// The cylinder as large as the windows below it leave it.
    pub fn drum(&self) -> Option<Wheel> {
        let w = self.wheel?;
        let z = (w.bottom() - WINDOWS * self.out.max(0.0) - wheel::HEAD) / (w.bottom() - wheel::HEAD);
        Some(w.zoom(z))
    }
    fn name_top(&self) -> f32 {
        if self.wheel.is_some() {
            return self.high - wheel::FOOT + 30.0 - WINDOWS * self.out.max(0.0);
        }
        MARGIN + PAD + self.rows() as f32 * self.tall
    }
    fn cards_top(&self) -> f32 {
        self.name_top() + NAME + 10.0
    }
    /// Width of the box, given that of the windows in a row or 0.
    pub fn width(&self, windows: f32) -> f32 {
        if self.wheel.is_some() {
            return self.cell;
        }
        (self.per_row as f32 * self.cell).max(windows.min(self.room)).max(LEAST) + 2.0 * PAD
    }
    pub fn shape(&self, k: f32, w: f32, windows: f32, alpha: f32) -> Shape {
        if self.wheel.is_some() {
            // No box: it lies far outside, so that only what is drawn is seen.
            return Shape { rect: [-9999.0, -9999.0, 1.0, 1.0], alpha, ..Default::default() };
        }
        let h = self.height() + WINDOWS * windows;
        let c = self.centre();
        Shape { rect: [c.0 - w * k / 2.0, c.1 + (MARGIN - c.1) * k, w * k, h * k], r: RADIUS * k, attached: false, alpha, tint: 1.0 }
    }
    /// What the box grows from.
    pub fn centre(&self) -> (f32, f32) {
        if self.wheel.is_some() {
            return (self.middle, self.high / 2.0);
        }
        (self.middle, MARGIN + self.height() / 2.0)
    }
    /// How far the row of windows can be moved.
    pub fn deepest(&self, row: f32) -> f32 {
        (row - self.room).max(0.0)
    }
    pub fn scroll_to(&self, card: [f32; 2], row: f32, now: f32) -> f32 {
        let least = card[0] + card[1] + 30.0 - self.room;
        now.clamp(least.min(card[0]), (card[0] - 30.0).max(least)).clamp(0.0, self.deepest(row))
    }
    /// A window's picture, given its place in the row.
    pub fn card(&self, card: [f32; 2], row: f32, scroll: f32) -> [f32; 4] {
        [self.middle - row.min(self.room) / 2.0 + card[0] - scroll, self.cards_top(), card[1], PICTURE]
    }
    /// What is at a point: a program, or one of the windows shown. `turn` is that of the cylinder.
    pub fn at(&self, p: (f32, f32), turn: f32, cards: Option<(&[[f32; 2]], f32)>) -> Option<Hit> {
        let inside = |r: [f32; 4]| p.0 >= r[0] && p.0 < r[0] + r[2] && p.1 >= r[1] && p.1 < r[1] + r[3];
        let app = if let Some(w) = self.drum() { w.hit(p, turn) } else { (0..self.count).find(|n| inside(self.icon(*n))) };
        if let Some(n) = app {
            return Some(Hit::App(n));
        }
        let (cards, scroll) = cards?;
        let row = span(cards);
        let clear = p.0 >= self.middle - self.room / 2.0 && p.0 < self.middle + self.room / 2.0;
        cards.iter().position(|c| clear && inside({ let r = self.card(*c, row, scroll); [r[0] - GAP / 2.0, r[1] - 6.0, r[2] + GAP, r[3] + 34.0] })).map(Hit::Window)
    }
    /// Above the name.
    pub fn on_icons(&self, p: (f32, f32)) -> bool {
        if self.wheel.is_some() {
            return p.1 < self.name_top();
        }
        p.1 >= MARGIN && p.1 < self.name_top() && (p.0 - self.middle).abs() < self.width(0.0) / 2.0
    }
    /// The line with the name opens the windows.
    pub fn on_name(&self, p: (f32, f32)) -> bool {
        p.1 >= self.name_top() && p.1 < self.name_top() + NAME && (p.0 - self.middle).abs() < self.width(0.0).min(420.0 * if self.wheel.is_some() { 1.0 } else { 9.0 }) / 2.0
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    App(usize),
    Window(usize),
}

/// Left edge and width of every picture in the row, from width by height of the windows.
pub fn row(ratios: &[f32]) -> Vec<[f32; 2]> {
    let mut x = 0.0;
    ratios
        .iter()
        .map(|r| {
            let w = (PICTURE * r).clamp(84.0, 220.0);
            x += w + GAP;
            [x - w - GAP, w]
        })
        .collect()
}
pub fn span(cards: &[[f32; 2]]) -> f32 {
    cards.last().map_or(0.0, |c| c[0] + c[1])
}

pub struct Card {
    pub at: [f32; 2],
    pub title: String,
    pub icon: String,
    /// The window's key among the pictures.
    pub key: isize,
}

pub struct Look<'a> {
    pub plan: &'a Plan,
    /// Icon and name of each program, how many windows it has and the one used last.
    pub apps: &'a [(String, String, usize, isize)],
    pub cards: &'a [Card],
    pub pick: Pick,
    /// Behind the chosen icon and the chosen window.
    pub mark: [f32; 3],
    pub mark2: [f32; 2],
    pub scroll: f32,
    /// How far the windows are out.
    pub shown: f32,
    pub width: f32,
    /// Of the cylinder, in pictures.
    pub turn: f32,
    pub sk: bool,
}
/// Finished pictures for the cylinder: one of each program, the frame and the shade, and what is
/// behind it with the colour of the chosen program.
pub struct Faces<'a> {
    pub back: Option<ID2D1Bitmap1>,
    pub tone: [f32; 3],
    /// How large everything but the back is on its way in and out.
    pub zoom: f32,
    pub face: &'a dyn Fn(usize) -> Option<ID2D1Bitmap1>,
    pub frame: Option<ID2D1Bitmap1>,
    pub shade: Option<ID2D1Bitmap1>,
}

/// `2 okná`, `5 okien`.
pub fn windows(n: usize, sk: bool) -> String {
    match (sk, n) {
        (true, 2..=4) => format!("{n} okná"),
        (true, _) => format!("{n} okien"),
        _ => format!("{n} windows"),
    }
}

/// Shortens a text until it fits.
fn fit(i: &Ink, s: &str, w: f32, size: f32, weight: i32) -> String {
    if i.g.text_width(s, size, weight) <= w {
        return s.into();
    }
    let c: Vec<char> = s.chars().collect();
    let cut = |n: usize| c[..n].iter().collect::<String>().trim_end().to_string() + "…";
    let (mut a, mut b) = (0, c.len());
    while a < b {
        let m = (a + b).div_ceil(2);
        if i.g.text_width(&cut(m), size, weight) <= w { a = m } else { b = m - 1 }
    }
    cut(a)
}

/// `pic` finds the icon of a program, `peek` the picture of a window and whether it is sharp.
pub fn draw(i: &Ink, v: &Look, light: f32, pic: &dyn Fn(&str) -> Option<ID2D1Bitmap1>, peek: &dyn Fn(isize) -> Option<(ID2D1Bitmap1, bool)>, faces: Option<Faces>) {
    let ink = 1.0 - 0.94 * light;
    let c = [ink, ink, ink + 0.01 * light];
    let (g, p) = (&i.g, v.plan);
    let [mx, my, ms] = v.mark;
    // As high as its row, also while it still glides to another size.
    let mt = ms * p.tall / p.cell.max(1.0);
    let soft = if p.previews { 17.0 } else { p.cell * 0.24 };
    let in_windows = v.pick.window.is_some();
    // The chosen one lies in a piece of glass of its own, quieter while a window is chosen.
    let strong = 1.0 - 0.45 * v.shown.clamp(0.0, 1.0) * in_windows as u8 as f32;
    if let Some((w, f)) = p.drum().zip(faces) {
        let r = w.front();
        i.view(View::around(1.0, (0.0, 0.0)));
        stage::draw(i, (p.cell, p.high), f.back.as_ref(), f.tone, (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0), v.turn);
        i.view(View::around(f.zoom, p.centre()));
        w.draw(i, v.turn, c, f.face, f.frame, f.shade);
    } else {
        g.rrect([mx + 2.0, my + 2.0, ms - 4.0, mt - 4.0], soft, c, (0.15 - 0.04 * light) * strong);
        g.rrect_line([mx + 2.5, my + 2.5, ms - 5.0, mt - 5.0], soft - 0.5, 1.0, c, 0.13 * strong);
    }
    for (n, a) in v.apps.iter().enumerate().filter(|_| p.wheel.is_none()) {
        let r = p.icon(n);
        if p.previews {
            let on = v.pick.app == n;
            preview(i, [r[0] + 9.0, r[1] + 9.0, r[2] - 18.0, r[3] - 18.0], pic(&a.0), &a.1, peek(a.3), if on { 1.0 } else { 0.86 });
            continue;
        }
        let m = r[2] * 0.12;
        let at = [r[0] + m, r[1] + m, r[2] - 2.0 * m, r[3] - 2.0 * m];
        match pic(&a.0) {
            Some(b) => i.picture(&b, at, 1.0),
            // Until the icon is there.
            None => {
                g.rrect(at, at[2] * 0.24, c, 0.12);
                g.text(&first(&a.1), at, at[2] * 0.42, 600, 0, c, 0.7);
            }
        }
    }
    if let Some(a) = v.apps.get(v.pick.app) {
        // Larger where there is a whole screen.
        let (big, small) = if p.wheel.is_some() { (20.0, 16.0) } else { (14.0, 13.0) };
        let more = if a.2 > 1 { format!("  {}", windows(a.2, v.sk)) } else { String::new() };
        let arrow = if a.2 > 1 { 18.0 } else { 0.0 };
        let side = g.text_width(&more, small, 400);
        let inner = v.width - 2.0 * PAD;
        let name = fit(i, &a.1, inner - side - arrow, big, 600);
        let own = g.text_width(&name, big, 600);
        let w = own + side + arrow;
        // Under its icon as far as the box reaches, and in the middle where there are more rows.
        let x = if p.rows() > 1 || p.wheel.is_some() { p.middle } else { mx + ms / 2.0 } - w / 2.0;
        let x = x.clamp(p.middle - inner / 2.0, (p.middle + inner / 2.0 - w).max(p.middle - inner / 2.0));
        let y = p.name_top() + 3.0;
        g.text(&name, [x, y, own + 4.0, 26.0], big, 600, -1, c, 0.95);
        if a.2 > 1 {
            g.text(&more, [x + own, y, side + 4.0, 26.0], small, 400, -1, c, 0.6);
            i.icon(if in_windows { lucide::CHEVRON_UP } else { lucide::CHEVRON_DOWN }, (x + w - 8.0, y + 13.5), 13.0, 2.0, c, 0.6);
        }
    }
    let a = ((v.shown - 0.3) / 0.7).clamp(0.0, 1.0);
    if a <= 0.004 {
        return;
    }
    let ats: Vec<[f32; 2]> = v.cards.iter().map(|c| c.at).collect();
    let whole = span(&ats);
    let deep = p.deepest(whole) > 0.0;
    let low = if p.wheel.is_some() { p.high } else { MARGIN + p.height() + WINDOWS * v.shown };
    let clip = D2D_RECT_F { left: p.middle - v.width / 2.0 + if deep { 8.0 } else { 0.0 }, top: 0.0, right: p.middle + v.width / 2.0 - if deep { 8.0 } else { 0.0 }, bottom: low };
    unsafe { g.d2d.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
    let drop = (1.0 - a) * -8.0;
    if in_windows {
        let r = p.card(v.mark2, whole, v.scroll);
        g.rrect([r[0] - 5.0, r[1] + drop - 5.0, r[2] + 10.0, r[3] + 10.0], 15.0, active(), 0.95 * a);
    }
    for (n, w) in v.cards.iter().enumerate() {
        let r = p.card(w.at, whole, v.scroll);
        let r = [r[0], r[1] + drop, r[2], r[3]];
        g.rrect(r, 11.0, [0.12; 3], a);
        let sharp = match peek(w.key) {
            Some((b, sharp)) => {
                i.cover(&b, r, 11.0, a);
                sharp
            }
            None => false,
        };
        // A minimized window cannot be asked for a picture; its icon says at least whose it is.
        if let Some(b) = pic(&w.icon).filter(|_| !sharp) {
            i.picture(&b, [r[0] + r[2] / 2.0 - 21.0, r[1] + r[3] / 2.0 - 21.0, 42.0, 42.0], a);
        }
        let on = v.pick.window == Some(n);
        let title = fit(i, &w.title, r[2] - 4.0, 12.0, if on { 600 } else { 400 });
        g.text(&title, [r[0], r[1] + r[3] + 8.0, r[2], 18.0], 12.0, if on { 600 } else { 400 }, 0, c, a * if on { 0.95 } else { 0.62 });
    }
    unsafe { g.d2d.PopAxisAlignedClip() };
}

/// The window a program was used in last, with its icon in the corner.
fn preview(i: &Ink, r: [f32; 4], icon: Option<ID2D1Bitmap1>, name: &str, peek: Option<(ID2D1Bitmap1, bool)>, a: f32) {
    i.g.rrect(r, 10.0, [0.12; 3], a);
    let sharp = peek.is_some_and(|(b, sharp)| {
        i.cover(&b, r, 10.0, a);
        sharp
    });
    if let Some(b) = icon {
        // Minimized, locked, or not painted yet: the icon in the middle says whose it is.
        let s = if sharp { 30.0 } else { 46.0f32.min(r[3] * 0.6) };
        let at = if sharp { [r[0] + r[2] - s - 5.0, r[1] + r[3] - s - 5.0, s, s] } else { [r[0] + (r[2] - s) / 2.0, r[1] + (r[3] - s) / 2.0, s, s] };
        i.picture(&b, at, 1.0);
    } else if !sharp {
        i.g.text(&first(name), r, r[3] * 0.4, 600, 0, [1.0; 3], 0.7);
    }
}
fn first(name: &str) -> String {
    name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()
}

/// Size and visibility of the box on its way in and out.
pub fn pose(x: f32, open: bool) -> (f32, f32) {
    let far = if open { 0.92 } else { 0.96 };
    (far + (1.0 - far) * x, (x * if open { 1.6 } else { 1.0 }).clamp(0.0, 1.0))
}

/// The same for the cylinder, which comes from afar and leaves past the viewer.
pub fn pose_full(x: f32, open: bool) -> (f32, f32) {
    let t = x.clamp(0.0, 1.0);
    (if open { 0.84 + 0.16 * x } else { 1.0 + 0.10 * (1.0 - t) }, t * t * (3.0 - 2.0 * t))
}

/// A picture of nothing but the colours of an icon.
pub fn stand_in(icon: Option<&Pixels>) -> Pixels {
    icon.map_or_else(|| (1, 1, vec![60, 60, 60, 255]), crate::peek::wash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_fill_the_room() {
        let size = area((1920.0, 1080.0), Kind::Icons);
        let w = size.0;
        assert_eq!(w, WIDEST + 2.0 * MARGIN);
        for n in 1..120 {
            let p = Plan::new(n, size, Kind::Icons);
            assert!(p.count() == n || n > 50, "{n}");
            assert!(p.cell >= SMALL && p.cell <= BIG && p.rows() <= ROWS);
            let all: Vec<_> = (0..p.count()).map(|n| p.icon(n)).collect();
            let half = p.width(0.0) / 2.0;
            assert!(half * 2.0 <= w - 2.0 * MARGIN + 0.1, "{n}: {half}");
            for (k, r) in all.iter().enumerate() {
                assert!(r[0] >= w / 2.0 - half - 0.1 && r[0] + r[2] <= w / 2.0 + half + 0.1);
                assert!(r[1] + r[3] <= MARGIN + p.height());
                assert_eq!(p.at((r[0] + 5.0, r[1] + 5.0), 0.0, None), Some(Hit::App(k)));
            }
            assert!(p.height() + WINDOWS + 2.0 * MARGIN <= size.1 + 0.1, "{n}");
        }
        // Even a small screen has room for something.
        assert!(Plan::new(30, area((640.0, 480.0), Kind::Icons), Kind::Icons).count() >= 20);
    }

    #[test]
    fn pictures_fill_the_room() {
        for monitor in [(1920.0, 1080.0), (3440.0, 1440.0), (1280.0, 720.0), (1024.0, 600.0)] {
            let size = area(monitor, Kind::Previews);
            for n in 1..60 {
                let p = Plan::new(n, size, Kind::Previews);
                assert!(p.count() == n || n > 12, "{monitor:?} {n} {p:?}");
                assert!(p.cell >= SMALL_PICTURE - 0.1 && p.cell <= BIG_PICTURE && p.rows() <= ROWS, "{monitor:?} {n} {p:?}");
                assert!(p.height() + WINDOWS + 2.0 * MARGIN <= size.1 + 0.1, "{monitor:?} {n} {p:?}");
                let half = p.width(0.0) / 2.0;
                for k in 0..p.count() {
                    let r = p.icon(k);
                    assert!(r[0] >= size.0 / 2.0 - half - 0.1 && r[0] + r[2] <= size.0 / 2.0 + half + 0.1);
                    assert_eq!(p.at((r[0] + 5.0, r[1] + 5.0), 0.0, None), Some(Hit::App(k)));
                }
            }
        }
        // Six fit beside each other, seven are nicer in two rows.
        let size = area((1920.0, 1080.0), Kind::Previews);
        assert_eq!((Plan::new(6, size, Kind::Previews).rows(), Plan::new(8, size, Kind::Previews).rows()), (1, 2));
    }

    #[test]
    fn the_cylinder_has_the_whole_screen() {
        for monitor in [(1920.0, 1080.0), (3440.0, 1440.0), (1280.0, 720.0), (1024.0, 600.0)] {
            assert_eq!(area(monitor, Kind::Wheel), monitor);
            for n in 1..40 {
                let mut p = Plan::new(n, monitor, Kind::Wheel);
                assert_eq!(p.count(), n.min(MOST));
                for out in [0.0, 1.0] {
                    p.out = out;
                    // The name is under the picture in front, the windows are under the name.
                    assert!(p.drum().unwrap().bottom() < p.name_top(), "{monitor:?} {n} {out}");
                    assert!(p.name_top() + NAME < monitor.1);
                }
                assert!(p.cards_top() + PICTURE + 26.0 < monitor.1, "{monitor:?} {n}");
            }
        }
    }

    #[test]
    fn windows_in_a_row() {
        let p = Plan::new(5, (1000.0, 500.0), Kind::Icons);
        let few = row(&[1.6, 0.5, 9.0]);
        assert!(few[0] == [0.0, 169.6] && few[1] == [169.6 + GAP, 84.0] && (few[2][0] - 281.6).abs() < 0.01 && few[2][1] == 220.0);
        assert_eq!(p.deepest(span(&few)), 0.0);
        let r = p.card(few[1], span(&few), 0.0);
        assert_eq!(p.at((r[0] + 3.0, r[1] + 3.0), 0.0, Some((&few, 0.0))), Some(Hit::Window(1)));
        assert_eq!(p.at((r[0] + 3.0, r[1] + 3.0), 0.0, None), None);
        // More than fit: the chosen one is always in sight.
        let many = row(&[1.6; 12]);
        let all = span(&many);
        let mut s = 0.0;
        for c in many.iter().chain(many.iter().rev()) {
            s = p.scroll_to(*c, all, s);
            let r = p.card(*c, all, s);
            assert!(r[0] >= 500.0 - p.room / 2.0 - 0.1 && r[0] + r[2] <= 500.0 + p.room / 2.0 + 0.1, "{c:?} {s}");
        }
        assert!(p.scroll_to(many[11], all, 0.0) == p.deepest(all));
        assert_eq!((windows(3, true).as_str(), windows(5, true).as_str(), windows(2, false).as_str()), ("3 okná", "5 okien", "2 windows"));
    }
}
