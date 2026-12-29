//! What the box shows: where everything is and how it is drawn.
use crate::{draw::*, field::Field, icons, lucide, surface::Shape};
use std::path::PathBuf;
use windows::Win32::Graphics::Direct2D::{Common::D2D_RECT_F, ID2D1Bitmap1, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE};

pub const W: f32 = 680.0;
pub const FIELD: f32 = 60.0;
pub const FOOT: f32 = 50.0;
/// Space around the box for its shadow and for the bounce.
pub const MARGIN: f32 = 40.0;
pub const RADIUS: f32 = 26.0;
/// The part between the field and the footer is never higher.
pub const BODY: f32 = 440.0;
const ROW: f32 = 48.0;
const HEAD: f32 = 30.0;
const PAD: f32 = 10.0;
const COLUMNS: usize = 6;
const TILE: (f32, f32) = ((W - 2.0 * PAD) / COLUMNS as f32, 94.0);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Power {
    Lock,
    Sleep,
    Restart,
    Off,
    Leave,
}
impl Power {
    /// Ends what is open, so it wants to be asked for twice.
    pub fn risky(self) -> bool {
        matches!(self, Power::Restart | Power::Off | Power::Leave)
    }
}
#[derive(Clone, PartialEq, Debug)]
pub enum Do {
    /// A program: something the shell opens, also with administrator rights.
    Program(String),
    File(PathBuf),
    Page(String),
    Web(String),
    Copy(String),
    Power(Power),
    All,
}
#[derive(Clone, PartialEq, Debug)]
pub enum Pic {
    /// What the shell draws for this path.
    Shell(String),
    Line(&'static str),
}
#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    pub name: String,
    pub detail: String,
    pub pic: Pic,
    pub act: Do,
}
impl Item {
    /// What its use is counted under.
    pub fn id(&self) -> Option<String> {
        match &self.act {
            Do::Program(p) | Do::Page(p) => Some(p.clone()),
            Do::File(p) => Some(p.to_string_lossy().into()),
            _ => None,
        }
    }
    /// The second thing that can be done with it.
    pub fn side(&self) -> Option<&'static str> {
        match self.act {
            Do::Program(_) => Some(icons::SHIELD),
            Do::File(_) => Some(icons::FOLDER),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form {
    Tile,
    Row,
    /// Text button and round buttons of the footer.
    Button,
    Round,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Cell {
    pub item: Item,
    /// In the body, or in the footer for its buttons.
    pub rect: [f32; 4],
    pub form: Form,
}
impl Cell {
    pub fn fixed(&self) -> bool {
        matches!(self.form, Form::Button | Form::Round)
    }
}

#[derive(Default, Clone)]
pub struct Layout {
    pub cells: Vec<Cell>,
    pub heads: Vec<(f32, String)>,
    pub body: f32,
    pub foot: bool,
}
impl Layout {
    fn head(&mut self, s: &str) {
        self.heads.push((self.body, s.into()));
        self.body += HEAD;
    }
    fn rows(&mut self, items: Vec<Item>) {
        for item in items {
            self.cells.push(Cell { item, rect: [PAD, self.body, W - 2.0 * PAD, ROW], form: Form::Row });
            self.body += ROW;
        }
    }
    /// The footer: `left` with a text, the others as round buttons from the right.
    fn footer(&mut self, left: Item, width: f32, right: Vec<Item>) {
        self.foot = true;
        self.cells.push(Cell { item: left, rect: [PAD + 2.0, 9.0, width, 32.0], form: Form::Button });
        let n = right.len();
        for (i, item) in right.into_iter().enumerate() {
            self.cells.push(Cell { item, rect: [W - PAD - 4.0 - (n - i) as f32 * 38.0 + 6.0, 9.0, 32.0, 32.0], form: Form::Round });
        }
    }
    /// Before anything is typed.
    pub fn home(sk: bool, programs: Vec<Item>, recent: Vec<Item>, left: (Item, f32), right: Vec<Item>) -> Layout {
        let mut l = Layout { body: 2.0, ..Default::default() };
        if !programs.is_empty() {
            l.head(if sk { "Aplikácie" } else { "Apps" });
            let y = l.body;
            for (i, item) in programs.into_iter().enumerate() {
                l.cells.push(Cell { item, rect: [PAD + (i % COLUMNS) as f32 * TILE.0, y + (i / COLUMNS) as f32 * TILE.1, TILE.0, TILE.1], form: Form::Tile });
                l.body = y + (i / COLUMNS + 1) as f32 * TILE.1;
            }
        }
        if !recent.is_empty() {
            l.body += 4.0;
            l.head(if sk { "Naposledy otvorené" } else { "Recent" });
            l.rows(recent);
        }
        l.body += 6.0;
        l.footer(left.0, left.1, right);
        l
    }
    pub fn list(parts: Vec<(&str, Vec<Item>)>) -> Layout {
        let mut l = Layout::default();
        for (name, items) in parts.into_iter().filter(|p| !p.1.is_empty()) {
            if name.is_empty() {
                l.body += 8.0;
            } else {
                l.head(name);
            }
            l.rows(items);
        }
        l.body += 8.0;
        l
    }

    /// Height of the visible part of the body, `most` being what the screen allows.
    pub fn seen(&self, most: f32) -> f32 {
        self.body.min(BODY).min(most)
    }
    pub fn height(&self, most: f32) -> f32 {
        FIELD + self.seen(most) + if self.foot { FOOT } else { 0.0 }
    }
    /// The cell at a point of the box, and whether the point is on its second button.
    pub fn at(&self, p: (f32, f32), scroll: f32, most: f32) -> Option<(usize, bool)> {
        let seen = self.seen(most);
        self.cells.iter().enumerate().find_map(|(i, c)| {
            let (y, inside) = if c.fixed() { (p.1 - FIELD - seen, p.1 >= FIELD + seen) } else { (p.1 - FIELD + scroll, p.1 >= FIELD && p.1 < FIELD + seen) };
            let r = c.rect;
            let hit = inside && p.0 >= r[0] && p.0 < r[0] + r[2] && y >= r[1] && y < r[1] + r[3];
            hit.then(|| (i, c.form == Form::Row && c.item.side().is_some() && p.0 >= r[0] + r[2] - SIDE - 34.0 && p.0 < r[0] + r[2] - SIDE))
        })
    }
    /// The nearest cell in a direction of the arrow keys.
    pub fn next(&self, from: usize, dx: f32, dy: f32) -> Option<usize> {
        // The footer lies below everything.
        let mid = |c: &Cell| (c.rect[0] + c.rect[2] / 2.0, c.rect[1] + c.rect[3] / 2.0 + if c.fixed() { self.body } else { 0.0 });
        let a = self.cells.get(from)?;
        let (x, y) = mid(a);
        let far = |c: &Cell| {
            let (u, v) = mid(c);
            let (along, beside) = if dx != 0.0 { ((u - x) * dx, (v - y).abs()) } else { ((v - y) * dy, (u - x).abs()) };
            // Left and right stay in the line.
            (along > 1.0 && (dx == 0.0 || beside < 2.0)).then_some(if dx == 0.0 { along * 20.0 + beside } else { along })
        };
        self.cells.iter().enumerate().filter_map(|(i, c)| Some((far(c)?, i))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|b| b.1)
    }
}
/// Room for the Enter sign at the end of a selected row.
const SIDE: f32 = 40.0;

pub struct Look<'a> {
    pub sk: bool,
    pub field: &'a Field,
    pub caret: bool,
    pub l: &'a Layout,
    pub scroll: f32,
    /// Selected cell, where its highlight is on the way, and how much of it is visible.
    pub sel: Option<usize>,
    pub mark: ([f32; 4], f32),
    /// The pointer is on the second button of the selected row.
    pub side: bool,
    /// Asked for once, waiting for the second time.
    pub armed: bool,
    pub h: f32,
    pub most: f32,
    /// Fades new content in.
    pub fresh: f32,
    pub empty: Option<&'a str>,
}

fn ink_color(light: f32) -> [f32; 3] {
    let v = 1.0 - 0.94 * light;
    [v, v, v + 0.01 * light]
}

pub fn shape(k: f32, h: f32, alpha: f32) -> Shape {
    let c = (MARGIN + W / 2.0, MARGIN + h / 2.0);
    Shape { rect: [c.0 - W * k / 2.0, c.1 - h * k / 2.0, W * k, h * k], r: RADIUS * k, attached: false, alpha, tint: 1.0 }
}

/// Where the text starts, given the caret, so that the caret stays in sight.
pub fn shift(i: &Ink, f: &Field) -> f32 {
    let before: String = f.text[..f.caret].iter().collect();
    (i.g.text_width(&before, 20.0, 400) - ROOM).max(0.0)
}
const TEXT: f32 = 54.0;
const ROOM: f32 = W - TEXT - 40.0;
/// The place in the text under a point of the box.
pub fn letter(i: &Ink, f: &Field, x: f32) -> usize {
    let x = x - TEXT + shift(i, f);
    let w = |n: usize| i.g.text_width(&f.text[..n].iter().collect::<String>(), 20.0, 400);
    (1..=f.text.len()).find(|n| (w(n - 1) + w(*n)) / 2.0 > x).map_or(f.text.len(), |n| n - 1)
}

pub fn draw(i: &Ink, v: &Look, light: f32, pic: &dyn Fn(&str) -> Option<ID2D1Bitmap1>) {
    let c = ink_color(light);
    let g = &i.g;
    let clip = |r: [f32; 4]| unsafe { g.d2d.PushAxisAlignedClip(&D2D_RECT_F { left: r[0], top: r[1], right: r[0] + r[2], bottom: r[1] + r[3] }, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
    let unclip = || unsafe { g.d2d.PopAxisAlignedClip() };

    // The field.
    i.icon(lucide::SEARCH, (32.0, FIELD / 2.0), 20.0, 2.0, c, 0.75);
    let line = [TEXT, 10.0, ROOM + 6.0, FIELD - 20.0];
    if v.field.text.is_empty() {
        let hint = if v.sk { "Hľadať aplikácie, súbory a nastavenia" } else { "Search apps, files and settings" };
        // Beside the caret.
        let line = [TEXT + 4.0, line[1], line[2], line[3]];
        g.text(hint, line, 20.0, 400, -1, c, 0.42);
    }
    clip([TEXT - 1.0, 0.0, ROOM + 6.0, FIELD]);
    let s = v.field.string();
    let off = shift(i, v.field);
    let upto = |n: usize| TEXT - off + g.text_width(&v.field.text[..n].iter().collect::<String>(), 20.0, 400);
    let (a, b) = v.field.range();
    if a != b {
        g.rrect([upto(a), 17.0, upto(b) - upto(a), 27.0], 4.0, BLUE, 0.55);
    }
    g.text(&s, [TEXT - off, 10.0, ROOM + off + 400.0, FIELD - 20.0], 20.0, 400, -1, c, 0.96);
    if v.caret {
        g.rrect([upto(v.field.caret), 18.0, 2.0, 25.0], 1.0, BLUE, 1.0);
    }
    unclip();

    let seen = v.l.seen(v.most);
    if v.l.body > 9.0 || v.empty.is_some() {
        g.rrect([18.0, FIELD - 0.5, W - 36.0, 1.0], 0.0, c, 0.10);
    }

    // The body, cut where the glass ends while its height is still changing.
    let foot = if v.l.foot { FOOT } else { 0.0 };
    clip([0.0, FIELD, W, (v.h - FIELD - foot).clamp(0.0, seen.max(v.h - FIELD - foot))]);
    let up = FIELD - v.scroll + (1.0 - v.fresh) * 6.0;
    let selected = v.sel.and_then(|s| v.l.cells.get(s));
    if v.mark.1 > 0.0 && selected.is_some_and(|c| !c.fixed()) {
        let r = v.mark.0;
        g.rrect([r[0], r[1] + FIELD - v.scroll, r[2], r[3]], 14.0, c, (0.13 - 0.05 * light) * v.mark.1);
    }
    if let Some(e) = v.empty {
        g.text(e, [0.0, up, W, (v.h - FIELD).max(1.0)], 14.0, 400, 0, c, 0.55 * v.fresh);
    }
    for (y, s) in &v.l.heads {
        g.text(s, [PAD + 12.0, up + y + 6.0, W, HEAD - 8.0], 12.0, 600, -1, c, 0.5 * v.fresh);
    }
    for (n, cell) in v.l.cells.iter().enumerate().filter(|c| !c.1.fixed()) {
        let r = cell.rect;
        let y = r[1] + up;
        if y + r[3] < FIELD || y > v.h {
            continue;
        }
        let a = v.fresh;
        let on = v.sel == Some(n);
        let paint = |to: [f32; 4]| match &cell.item.pic {
            Pic::Line(p) => {
                g.rrect(to, to[2] * 0.26, c, 0.12 * a);
                i.icon(p, (to[0] + to[2] / 2.0, to[1] + to[3] / 2.0), to[2] * 0.56, 1.7, c, 0.9 * a);
            }
            Pic::Shell(p) => match pic(p) {
                Some(b) => i.picture(&b, to, a),
                None => g.rrect(to, to[2] * 0.26, c, 0.07 * a),
            },
        };
        if cell.form == Form::Tile {
            paint([r[0] + r[2] / 2.0 - 22.0, y + 12.0, 44.0, 44.0]);
            g.text(&cell.item.name, [r[0] + 6.0, y + 61.0, r[2] - 12.0, 22.0], 12.5, 500, 0, c, 0.92 * a);
            continue;
        }
        paint([r[0] + 10.0, y + 9.0, 30.0, 30.0]);
        let end = if on { SIDE + 36.0 } else { 16.0 };
        let ask = on && v.armed;
        let detail = if ask { again(v.sk) } else { &cell.item.detail };
        let room = r[2] - 52.0 - end;
        if detail.is_empty() {
            g.text(&cell.item.name, [r[0] + 52.0, y, room, ROW], 14.5, 500, -1, c, 0.95 * a);
        } else {
            g.text(&cell.item.name, [r[0] + 52.0, y + 5.0, room, 21.0], 14.5, 500, -1, c, 0.95 * a);
            g.text(detail, [r[0] + 52.0, y + 25.0, room, 17.0], 11.5, 400, -1, if ask { [1.0, 0.45, 0.4] } else { c }, if ask { a } else { 0.55 * a });
        }
        if on {
            let m = (r[0] + r[2] - 24.0, y + ROW / 2.0);
            i.icon(icons::ENTER, m, 15.0, 1.8, c, 0.5 * a);
            if let Some(s) = cell.item.side() {
                let m = (r[0] + r[2] - SIDE - 17.0, m.1);
                if v.side {
                    g.rrect([m.0 - 15.0, m.1 - 15.0, 30.0, 30.0], 9.0, c, 0.14);
                }
                i.icon(s, m, 16.0, 1.8, c, if v.side { 1.0 } else { 0.6 } * a);
            }
        }
    }
    // Only where there is more than fits.
    if v.l.body > seen + 1.0 {
        let h = (seen * seen / v.l.body).max(28.0);
        let y = FIELD + 4.0 + v.scroll / (v.l.body - seen) * (seen - h - 8.0);
        g.rrect([W - 7.0, y, 3.0, h], 1.5, c, 0.28);
    }
    unclip();

    if !v.l.foot {
        return;
    }
    let y = v.h - FOOT;
    g.rrect([18.0, y - 0.5, W - 36.0, 1.0], 0.0, c, 0.10);
    let mut name = None;
    for (n, cell) in v.l.cells.iter().enumerate().filter(|c| c.1.fixed()) {
        let r = [cell.rect[0], cell.rect[1] + y, cell.rect[2], cell.rect[3]];
        let on = v.sel == Some(n);
        let warn = on && v.armed;
        let mid = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        if on {
            g.rrect(r, r[3] / 2.0, if warn { [0.95, 0.25, 0.22] } else { c }, if warn { 0.9 } else { 0.14 });
        }
        if cell.form == Form::Button {
            if let Pic::Line(p) = cell.item.pic {
                i.icon(p, (r[0] + 18.0, mid.1), 15.0, 1.8, c, 0.85);
            }
            g.text(&cell.item.name, [r[0] + 33.0, r[1], r[2] - 40.0, r[3]], 13.0, 500, -1, c, 0.9);
        } else {
            if let Pic::Line(p) = cell.item.pic {
                i.icon(p, mid, 16.0, 1.8, if warn { WHITE } else { c }, if on { 1.0 } else { 0.75 });
            }
            if on {
                name = Some(if warn { format!("{}? {}", cell.item.name, again(v.sk)) } else { cell.item.name.clone() });
            }
        }
    }
    if let (Some(s), Some(first)) = (name, v.l.cells.iter().find(|c| c.form == Form::Round)) {
        g.text(&s, [first.rect[0] - 290.0, y + 9.0, 278.0, 32.0], 12.5, 500, 1, c, 0.7);
    }
}

fn again(sk: bool) -> &'static str {
    if sk { "Potvrďte ešte raz" } else { "Confirm once more" }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(n: usize) -> Item {
        Item { name: n.to_string(), detail: String::new(), pic: Pic::Line(""), act: if n < 20 { Do::Program(n.to_string()) } else { Do::All } }
    }

    #[test]
    fn arrows_and_pointer_agree() {
        let l = Layout::home(true, (0..8).map(item).collect(), vec![item(10), item(11)], (item(20), 150.0), vec![item(21), item(22)]);
        // Second row of tiles has only two; the footer follows the recent files.
        assert_eq!((l.next(0, 1.0, 0.0), l.next(5, 1.0, 0.0), l.next(1, 0.0, 1.0), l.next(1, 0.0, -1.0)), (Some(1), None, Some(7), None));
        assert_eq!((l.next(5, 0.0, 1.0), l.next(7, 0.0, 1.0), l.next(8, 0.0, 1.0)), (Some(7), Some(8), Some(9)));
        assert!(l.cells[l.next(9, 0.0, 1.0).unwrap()].fixed());
        for (n, c) in l.cells.iter().enumerate() {
            let y = FIELD + c.rect[1] + 2.0 + if c.fixed() { l.seen(999.0) } else { 0.0 };
            assert_eq!(l.at((c.rect[0] + 2.0, y), 0.0, 999.0), Some((n, false)));
        }
        let r = l.cells[8].rect;
        assert_eq!(l.at((r[0] + r[2] - SIDE - 10.0, FIELD + r[1] + 20.0), 0.0, 999.0), Some((8, true)));
        // What is scrolled under the footer cannot be hit.
        assert_eq!(l.at((r[0] + 9.0, FIELD + r[1] + 20.0), 0.0, 100.0).filter(|c| c.0 == 8), None);
    }
}
