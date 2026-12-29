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
/// A row with a picture from the clipboard.
const PHOTO: f32 = 76.0;
const COLUMNS: usize = 6;
const TILE: (f32, f32) = ((W - 2.0 * PAD) / COLUMNS as f32, 94.0);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Power {
    Lock,
    Sleep,
    Restart,
    Off,
    Leave,
    Hibernate,
    Firmware,
}
impl Power {
    fn risky(self) -> bool {
        !matches!(self, Power::Lock | Power::Sleep)
    }
}
#[derive(Clone, PartialEq, Debug)]
pub enum Do {
    /// A program: something the shell opens, also with administrator rights.
    Program(String),
    File(PathBuf),
    Page(String),
    Web(String),
    /// An address, for the program that opens such.
    Link(String),
    Copy(String),
    Power(Power),
    All,
    Go(crate::Page),
    /// The folder above.
    Up,
    Dir(PathBuf),
    /// A program with its arguments.
    Run(String, String),
    /// An open window.
    Window(isize),
    Clip(u32),
    ClearClips,
    /// Starts it, or stops it when it runs.
    Service(String, bool),
    Install(String),
    EmptyBin,
    /// Goes on typing with this.
    Type(String),
    Registry(String),
}
impl Do {
    /// Ends or deletes something, so it wants to be asked for twice.
    pub fn risky(&self) -> bool {
        match self {
            Do::Power(p) => p.risky(),
            Do::Service(_, running) => *running,
            Do::EmptyBin => true,
            _ => false,
        }
    }
}
#[derive(Clone, PartialEq, Debug)]
pub enum Pic {
    /// What the shell draws for this path.
    Shell(String),
    Line(&'static str),
    /// An icon in a ring that is full at 100.
    Ring(&'static str, u8),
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
            Do::File(_) | Do::Dir(_) => Some(icons::FOLDER),
            Do::Run(..) => Some(icons::SHIELD),
            Do::Window(_) => Some(icons::CROSS),
            Do::Clip(_) => Some(icons::TRASH),
            Do::Service(_, true) => Some(icons::RESTART),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Form {
    Tile,
    Row,
    Photo,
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
    /// Where its picture is.
    fn pic(&self) -> [f32; 4] {
        let [x, y, w, _] = self.rect;
        match self.form {
            Form::Tile => [x + w / 2.0 - 22.0, y + 12.0, 44.0, 44.0],
            Form::Row => [x + 10.0, y + 9.0, 30.0, 30.0],
            Form::Photo => [x + 10.0, y + 8.0, 92.0, 60.0],
            Form::Button => [x + 10.5, y + 8.5, 15.0, 15.0],
            Form::Round => [x + 8.0, y + 8.0, 16.0, 16.0],
        }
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
        if s.is_empty() {
            self.body += 8.0;
        } else {
            self.heads.push((self.body, s.into()));
            self.body += HEAD;
        }
    }
    pub fn rows(mut self, head: &str, items: Vec<Item>) -> Layout {
        if !items.is_empty() {
            self.head(head);
        }
        for item in items {
            let (form, h) = if matches!(&item.pic, Pic::Shell(p) if p.starts_with("clip:")) { (Form::Photo, PHOTO) } else { (Form::Row, ROW) };
            self.cells.push(Cell { item, rect: [PAD, self.body, W - 2.0 * PAD, h], form });
            self.body += h;
        }
        self
    }
    pub fn tiles(mut self, head: &str, items: Vec<Item>) -> Layout {
        if !items.is_empty() {
            self.body += 2.0;
            self.head(head);
        }
        let y = self.body;
        for (i, item) in items.into_iter().enumerate() {
            self.cells.push(Cell { item, rect: [PAD + (i % COLUMNS) as f32 * TILE.0, y + (i / COLUMNS) as f32 * TILE.1, TILE.0, TILE.1], form: Form::Tile });
            self.body = y + (i / COLUMNS + 1) as f32 * TILE.1;
        }
        self
    }
    pub fn end(mut self) -> Layout {
        self.body += 8.0;
        self
    }
    /// The footer: `left` with its width and a text, the others as round buttons from the right.
    pub fn footer(mut self, left: (Item, f32), right: Vec<Item>) -> Layout {
        self.foot = true;
        self.cells.push(Cell { item: left.0, rect: [PAD + 2.0, 9.0, left.1, 32.0], form: Form::Button });
        let n = right.len();
        for (i, item) in right.into_iter().enumerate() {
            self.cells.push(Cell { item, rect: [W - PAD - 4.0 - (n - i) as f32 * 38.0 + 6.0, 9.0, 32.0, 32.0], form: Form::Round });
        }
        self
    }
    /// Before anything is typed.
    pub fn home(sk: bool, programs: Vec<Item>, recent: Vec<Item>, left: (Item, f32), right: Vec<Item>) -> Layout {
        Layout::default().tiles(if sk { "Aplikácie" } else { "Apps" }, programs).rows(if sk { "Naposledy otvorené" } else { "Recent" }, recent).end().footer(left, right)
    }
    pub fn list(parts: Vec<(&str, Vec<Item>)>) -> Layout {
        parts.into_iter().fold(Layout::default(), |l, (name, items)| l.rows(name, items)).end()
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
            hit.then(|| (i, matches!(c.form, Form::Row | Form::Photo) && c.item.side().is_some() && p.0 >= r[0] + r[2] - SIDE - 34.0 && p.0 < r[0] + r[2] - SIDE))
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

/// The round buttons beside the field.
pub const TOOLS: usize = 4;
/// Not made yet, only shown.
pub const LATER: usize = 2;
const TOOL: f32 = 34.0;
fn tool(n: f32) -> [f32; 4] {
    [W - 13.0 - TOOL - (TOOLS as f32 - 1.0 - n) * 41.0, (FIELD - TOOL) / 2.0, TOOL, TOOL]
}
/// The button under a point of the box.
pub fn tool_at(p: (f32, f32)) -> Option<usize> {
    (0..TOOLS).find(|n| {
        let r = tool(*n as f32);
        p.0 >= r[0] - 3.0 && p.0 < r[0] + r[2] + 3.0 && p.1 >= 0.0 && p.1 < FIELD
    })
}

/// Where a cell is seen: its picture in the visible part, how visible it is, and its text.
#[derive(Clone, Copy)]
struct Shown {
    pic: [f32; 4],
    a: f32,
    text: f32,
    /// The text travels with the picture, because the form is the same.
    along: bool,
}
struct Ghost {
    cell: Cell,
    at: Shown,
    /// Its picture lives on in the new content.
    moved: bool,
}
/// The way from one content of the box to the next: what is in both moves to its new place, the
/// rest fades, and a new page comes from the side.
#[derive(Default)]
pub struct Morph {
    from: Vec<Shown>,
    ghosts: Vec<Ghost>,
    heads: Vec<(f32, f32)>,
    gone: Vec<(f32, f32, String)>,
    foot: bool,
    dir: f32,
}
fn mix(a: f32, b: f32, m: f32) -> f32 {
    a + (b - a) * m
}
/// What was not there waits until the old content is almost gone, so that they do not mix.
fn late(from: f32, m: f32) -> f32 {
    if from > 0.0 { m } else { ((m - 0.25) / 0.75).max(0.0) }
}
const FAR: f32 = 42.0;
impl Morph {
    /// Where cell `n` of the content is when `m` of the way is done.
    fn shown(&self, l: &Layout, n: usize, scroll: f32, m: f32) -> Shown {
        let c = &l.cells[n];
        let mut pic = c.pic();
        if !c.fixed() {
            pic[1] -= scroll;
        }
        match self.from.get(n) {
            Some(f) if m < 1.0 => Shown { pic: std::array::from_fn(|k| mix(f.pic[k], pic[k], m)), a: mix(f.a, 1.0, late(f.a, m)), text: mix(f.text, 1.0, late(f.text, m)), along: f.along },
            _ => Shown { pic, a: 1.0, text: 1.0, along: true },
        }
    }
    fn head(&self, l: &Layout, n: usize, scroll: f32, m: f32) -> (f32, f32) {
        let y = l.heads[n].0 - scroll;
        match self.heads.get(n) {
            Some(f) if m < 1.0 => (mix(f.0, y, m), mix(f.1, 1.0, late(f.1, m))),
            _ => (y, 1.0),
        }
    }
    /// `was` is how the old content came, `m` how far that got. `dir` tells from which side the
    /// new one comes, 0 for the same page.
    pub fn new(was: &Morph, m: f32, old: &Layout, old_scroll: f32, new: &Layout, scroll: f32, dir: f32) -> Morph {
        let seen = |s: &Shown| s.pic[1] > -PHOTO && s.pic[1] < BODY + 20.0;
        let now: Vec<Shown> = (0..old.cells.len()).map(|n| was.shown(old, n, old_scroll, m)).collect();
        let place: std::collections::HashMap<String, usize> = old.cells.iter().enumerate().rev().filter(|c| c.1.fixed() || seen(&now[c.0])).map(|(n, c)| (format!("{:?}{}", c.item.act, c.fixed()), n)).collect();
        let mut kept = vec![None; old.cells.len()];
        let from = new
            .cells
            .iter()
            .map(|c| {
                let mut to = c.pic();
                if !c.fixed() {
                    to[1] -= scroll;
                }
                let twin = place.get(&format!("{:?}{}", c.item.act, c.fixed())).filter(|n| kept[**n].is_none() && (c.fixed() || (-PHOTO..BODY).contains(&to[1])));
                match twin {
                    Some(&n) => {
                        let same = old.cells[n].form == c.form;
                        kept[n] = Some(same);
                        Shown { text: if same { now[n].text } else { 0.0 }, along: same, ..now[n] }
                    }
                    None => {
                        if !c.fixed() {
                            to[0] += dir * FAR;
                            to[1] += if dir == 0.0 { 7.0 } else { 0.0 };
                        }
                        Shown { pic: to, a: 0.0, text: 1.0, along: true }
                    }
                }
            })
            .collect();
        let ghosts = old.cells.iter().zip(&now).zip(&kept).filter(|((c, s), k)| **k != Some(true) && (c.fixed() || seen(s))).map(|((c, s), k)| Ghost { cell: c.clone(), at: *s, moved: k.is_some() }).collect();
        let were: Vec<(f32, f32)> = (0..old.heads.len()).map(|n| was.head(old, n, old_scroll, m)).collect();
        let heads = new.heads.iter().map(|(y, s)| old.heads.iter().position(|h| h.1 == *s).map_or((y - scroll, 0.0), |n| were[n])).collect();
        let gone = old.heads.iter().zip(&were).filter(|(h, _)| !new.heads.iter().any(|n| n.1 == h.1)).map(|(h, w)| (w.0, w.1, h.1.clone())).collect();
        Morph { from, ghosts, heads, gone, foot: old.foot, dir }
    }
}

pub struct Look<'a> {
    pub sk: bool,
    pub field: &'a Field,
    pub hint: &'a str,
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
    /// The way from the last content, and how much of it is done.
    pub morph: &'a Morph,
    pub fresh: f32,
    pub empty: Option<&'a str>,
    /// Where the disc behind the chosen button is, and how visible; the button under the pointer.
    pub tool: (f32, f32),
    pub over: Option<usize>,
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
const ROOM: f32 = W - TEXT - 192.0;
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
        // Beside the caret.
        let line = [TEXT + 4.0, line[1], line[2], line[3]];
        g.text(v.hint, line, 20.0, 400, -1, c, 0.42);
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
    tools(i, v, c, light);

    let seen = v.l.seen(v.most);
    if v.l.body > 9.0 || v.empty.is_some() {
        g.rrect([18.0, FIELD - 0.5, W - 36.0, 1.0], 0.0, c, 0.10);
    }

    // The body, cut where the glass ends while its height is still changing.
    let m = v.fresh;
    let foot = FOOT * mix(v.morph.foot as u8 as f32, v.l.foot as u8 as f32, m);
    clip([0.0, FIELD, W, (v.h - FIELD - foot).max(0.0)]);
    let selected = v.sel.and_then(|s| v.l.cells.get(s));
    if v.mark.1 > 0.0 && selected.is_some_and(|c| !c.fixed()) {
        let r = v.mark.0;
        g.rrect([r[0], r[1] + FIELD - v.scroll, r[2], r[3]], 14.0, c, (0.13 - 0.05 * light) * v.mark.1);
    }
    if let Some(e) = v.empty {
        g.text(e, [0.0, FIELD, W, (v.h - FIELD - foot).max(1.0)], 14.0, 400, 0, c, 0.55 * m);
    }
    let head = |s: &str, x: f32, y: f32, a: f32| g.text(s, [PAD + 12.0 + x, FIELD + y + 6.0, W, HEAD - 8.0], 12.0, 600, -1, c, 0.5 * a);
    // What leaves is gone in the first part of the way.
    let out = (1.0 - 2.5 * m).max(0.0);
    let aside = -v.morph.dir * FAR * m;
    if m < 0.5 {
        for (y, a, s) in &v.morph.gone {
            head(s, aside, *y, a * out);
        }
        for w in v.morph.ghosts.iter().filter(|w| !w.cell.fixed()) {
            let mut at = Shown { a: w.at.a * out, ..w.at };
            at.pic[0] += aside;
            body_cell(i, v, c, &w.cell, None, at, w.moved, pic);
        }
    }
    for (n, h) in v.l.heads.iter().enumerate() {
        let (y, a) = v.morph.head(v.l, n, v.scroll, m);
        head(&h.1, 0.0, y, a);
    }
    for (n, cell) in v.l.cells.iter().enumerate().filter(|c| !c.1.fixed()) {
        let at = v.morph.shown(v.l, n, v.scroll, m);
        if at.pic[1] < -PHOTO || at.pic[1] + FIELD > v.h {
            continue;
        }
        body_cell(i, v, c, cell, Some(n), at, false, pic);
    }
    // Only where there is more than fits.
    if v.l.body > seen + 1.0 {
        let h = (seen * seen / v.l.body).max(28.0);
        let y = FIELD + 4.0 + v.scroll / (v.l.body - seen) * (seen - h - 8.0);
        g.rrect([W - 7.0, y, 3.0, h], 1.5, c, 0.28);
    }
    unclip();

    // The footer.
    let a = foot / FOOT;
    if a > 0.0 {
        let y = v.h - FOOT;
        g.rrect([18.0, y - 0.5, W - 36.0, 1.0], 0.0, c, 0.10 * a);
        for w in v.morph.ghosts.iter().filter(|w| w.cell.fixed() && m < 0.5) {
            foot_cell(i, v, c, &w.cell, false, y, w.at.a * out);
        }
        let mut name = None;
        for (n, cell) in v.l.cells.iter().enumerate().filter(|c| c.1.fixed()) {
            let on = v.sel == Some(n);
            foot_cell(i, v, c, cell, on, y, v.morph.shown(v.l, n, 0.0, m).a);
            if on && cell.form == Form::Round {
                name = Some(if v.armed { format!("{}? {}", cell.item.name, again(v.sk)) } else { cell.item.name.clone() });
            }
        }
        if let (Some(s), Some(first)) = (name, v.l.cells.iter().find(|c| c.form == Form::Round)) {
            g.text(&s, [first.rect[0] - 290.0, y + 9.0, 278.0, 32.0], 12.5, 500, 1, c, 0.7);
        }
    }

    // What the button under the pointer is for, over everything else.
    if let Some(n) = v.over {
        let names = if v.sk { ["Obchod", "Súbory", "Akcie · čoskoro", "História schránky"] } else { ["Store", "Files", "Actions · soon", "Clipboard history"] };
        let w = g.text_width(names[n], 12.5, 500) + 22.0;
        let r = tool(n as f32);
        let x = (r[0] + r[2] / 2.0 - w / 2.0).min(W - w - 8.0);
        let back = mix(0.16, 0.98, light);
        g.rrect([x, FIELD - 5.0, w, 26.0], 13.0, [back; 3], 0.96);
        g.rrect_line([x, FIELD - 5.0, w, 26.0], 13.0, 1.0, c, 0.12);
        g.text(names[n], [x, FIELD - 5.0, w, 26.0], 12.5, 500, 0, c, 0.92);
    }
}

/// Round pieces of glass on the glass, with a disc that slides behind the chosen one.
fn tools(i: &Ink, v: &Look, c: [f32; 3], light: f32) {
    let g = &i.g;
    for n in 0..TOOLS {
        let r = tool(n as f32);
        let over = v.over == Some(n) && n != LATER;
        g.rrect(r, TOOL / 2.0, c, 0.09 - 0.03 * light + if over { 0.08 } else { 0.0 });
        // Light falls on the edge from above.
        g.rrect_line([r[0] + 0.5, r[1] + 0.5, r[2] - 1.0, r[3] - 1.0], TOOL / 2.0, 1.0, WHITE, 0.16 + 0.4 * light);
    }
    let (x, a) = v.tool;
    if a > 0.0 {
        g.rrect(tool(x), TOOL / 2.0, BLUE, 0.92 * a);
        let r = tool(x);
        g.rrect_line([r[0] + 0.5, r[1] + 0.5, r[2] - 1.0, r[3] - 1.0], TOOL / 2.0, 1.0, WHITE, 0.3 * a);
    }
    for (n, p) in [icons::STORE, icons::FILES, icons::ZAP, icons::CLIPBOARD].into_iter().enumerate() {
        let r = tool(n as f32);
        let on = a * (1.0 - (x - n as f32).abs()).max(0.0);
        let rgb = c.map(|k| mix(k, 1.0, on));
        i.icon(p, (r[0] + TOOL / 2.0, r[1] + TOOL / 2.0), 17.0, 1.8, rgb, if n == LATER { 0.28 } else { 0.85 });
    }
}

/// A tile or a row. `at` is where its picture is; `bare` leaves the picture to the new content.
fn body_cell(i: &Ink, v: &Look, c: [f32; 3], cell: &Cell, n: Option<usize>, at: Shown, bare: bool, pic: &dyn Fn(&str) -> Option<ID2D1Bitmap1>) {
    let g = &i.g;
    let (a, item) = (at.a, &cell.item);
    let to = [at.pic[0], at.pic[1] + FIELD, at.pic[2], at.pic[3]];
    if !bare {
        match &item.pic {
            Pic::Line(p) => {
                g.rrect(to, to[2] * 0.26, c, 0.12 * a);
                i.icon(p, (to[0] + to[2] / 2.0, to[1] + to[3] / 2.0), to[2] * 0.56, 1.7, c, 0.9 * a);
            }
            Pic::Ring(p, k) => {
                let (m, r) = ((to[0] + to[2] / 2.0, to[1] + to[3] / 2.0), to[2] / 2.0 - 1.5);
                g.arc(m, r, 0.0, 1.0, 3.0, c, 0.14 * a);
                let hot = if *k >= 90 { [1.0, 0.4, 0.35] } else { BLUE };
                g.arc(m, r, 0.0, *k as f32 / 100.0, 3.0, hot, a);
                i.icon(p, m, to[2] * 0.42, 1.7, c, 0.9 * a);
            }
            Pic::Shell(p) => match pic(p) {
                Some(b) if cell.form == Form::Photo => {
                    g.rrect(to, 9.0, c, 0.07 * a);
                    i.picture(&b, [to[0] + 3.0, to[1] + 3.0, to[2] - 6.0, to[3] - 6.0], a);
                }
                Some(b) => i.picture(&b, to, a),
                None => g.rrect(to, to[2].min(to[3]) * 0.26, c, 0.07 * a),
            },
        }
    }
    let mut r = cell.rect;
    let own = cell.pic();
    // Where the cell would be with its picture there.
    let y = if at.along {
        r[0] += at.pic[0] - own[0];
        r[1] + to[1] - own[1]
    } else {
        r[1] + FIELD - v.scroll
    };
    let a = a * at.text;
    if cell.form == Form::Tile {
        g.text(&item.name, [r[0] + 6.0, y + 61.0, r[2] - 12.0, 22.0], 12.5, 500, 0, c, 0.92 * a);
        return;
    }
    let on = n.is_some() && v.sel == n;
    let left = own[0] - cell.rect[0] + own[2] + 12.0;
    let end = if on { SIDE + 36.0 } else { 16.0 };
    let ask = on && v.armed;
    let detail = if ask { again(v.sk) } else { &item.detail };
    let room = r[2] - left - end;
    let top = y + (r[3] - ROW) / 2.0;
    if detail.is_empty() {
        g.text(&item.name, [r[0] + left, top, room, ROW], 14.5, 500, -1, c, 0.95 * a);
    } else {
        g.text(&item.name, [r[0] + left, top + 5.0, room, 21.0], 14.5, 500, -1, c, 0.95 * a);
        g.text(detail, [r[0] + left, top + 25.0, room, 17.0], 11.5, 400, -1, if ask { [1.0, 0.45, 0.4] } else { c }, if ask { a } else { 0.55 * a });
    }
    if on {
        let m = (r[0] + r[2] - 24.0, y + r[3] / 2.0);
        i.icon(icons::ENTER, m, 15.0, 1.8, c, 0.5 * a);
        if let Some(s) = item.side() {
            let m = (r[0] + r[2] - SIDE - 17.0, m.1);
            if v.side {
                g.rrect([m.0 - 15.0, m.1 - 15.0, 30.0, 30.0], 9.0, c, 0.14);
            }
            i.icon(s, m, 16.0, 1.8, c, if v.side { 1.0 } else { 0.6 } * a);
        }
    }
}

fn foot_cell(i: &Ink, v: &Look, c: [f32; 3], cell: &Cell, on: bool, y: f32, a: f32) {
    let r = [cell.rect[0], cell.rect[1] + y, cell.rect[2], cell.rect[3]];
    let warn = on && v.armed;
    let mid = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    if on {
        i.g.rrect(r, r[3] / 2.0, if warn { [0.95, 0.25, 0.22] } else { c }, if warn { 0.9 } else { 0.14 } * a);
    }
    let Pic::Line(p) = cell.item.pic else { return };
    if cell.form == Form::Button {
        i.icon(p, (r[0] + 18.0, mid.1), 15.0, 1.8, c, 0.85 * a);
        i.g.text(&cell.item.name, [r[0] + 33.0, r[1], r[2] - 40.0, r[3]], 13.0, 500, -1, c, 0.9 * a);
    } else {
        i.icon(p, mid, 16.0, 1.8, if warn { WHITE } else { c }, if on { 1.0 } else { 0.75 } * a);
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
    fn contents_change_without_a_jump() {
        let a = Layout::home(true, (0..8).map(item).collect(), vec![item(10)], (item(20), 150.0), vec![]);
        let b = Layout::list(vec![("", vec![item(3), item(15)]), ("x", vec![item(10)])]);
        let m = Morph::new(&Morph::default(), 1.0, &a, 0.0, &b, 0.0, 1.0);
        // At the start everything that stays is where it was, the rest is not seen.
        assert_eq!((m.shown(&b, 0, 0.0, 0.0).pic, m.shown(&b, 2, 0.0, 0.0).pic), (a.cells[3].pic(), a.cells[8].pic()));
        assert_eq!((m.shown(&b, 1, 0.0, 0.0).a, m.shown(&b, 1, 0.0, 1.0).pic), (0.0, b.cells[1].pic()));
        // The tile's text stays behind, the row goes over whole; seven tiles and the button fade.
        assert_eq!((m.ghosts.len(), m.ghosts.iter().filter(|g| g.moved).count()), (9, 1));
        // Interrupted half way, it goes on from there.
        let half = m.shown(&b, 0, 0.0, 0.5).pic;
        let back = Morph::new(&m, 0.5, &b, 0.0, &a, 0.0, -1.0);
        assert_eq!(back.shown(&a, 3, 0.0, 0.0).pic, half);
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
