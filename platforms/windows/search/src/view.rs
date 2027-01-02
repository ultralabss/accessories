//! What the box shows: where everything is and how it is drawn.
use crate::{controls::*, draw::*, field::Field, icons, lucide, surface::Shape};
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
/// The Windows look has one height under its field, whatever it shows.
pub const TALL: f32 = 640.0;
/// Its line with the filters, and the width of the list beside the details.
const TABS: f32 = 44.0;
const LANE: f32 = 304.0;
/// Left and right edge of its panels.
const EDGE: f32 = 14.0;
/// Panel with the details, from the top of the body.
const PANE: [f32; 4] = [EDGE + LANE + 10.0, 2.0, W - 2.0 * EDGE - LANE - 10.0, TALL - TABS - EDGE];
const PART: f32 = 36.0;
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
    Clip(u64),
    ClearClips,
    /// Pastes a text shortcut; the rest makes and changes them (`snips.rs`).
    Snip(u64),
    NewSnip,
    /// Its name, or its text.
    EditSnip(u64, bool),
    /// The text as typed, or from the clipboard's history.
    SnipText,
    SnipFrom(u64),
    /// True if another one gives way.
    SaveSnip(bool),
    DropSnip(u64),
    /// Starts it, or stops it when it runs.
    Service(String, bool),
    Install(String),
    EmptyBin,
    /// Goes on typing with this.
    Type(String),
    Registry(String),
    /// Another filter of the results.
    Tab(usize),
    Group(usize),
    /// Groups or the alphabet.
    Sort,
    /// The menu of the power button, a restart in so many minutes, and none after all.
    Leave,
    RestartIn(u32),
    KeepOn,
}
impl Do {
    /// Ends or deletes something, so it wants to be asked for twice.
    pub fn risky(&self) -> bool {
        match self {
            Do::Power(p) => p.risky(),
            Do::ClearClips | Do::DropSnip(_) => true,
            Do::SaveSnip(over) => *over,
            Do::Service(_, running) => *running,
            // The common program has a panel that asks.
            Do::EmptyBin => cfg!(feature = "standalone"),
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
    /// Small pictures of what is inside.
    Many(Vec<String>),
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
            Do::Snip(_) => Some(crate::lucide::PENCIL),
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
    /// The first result, a picture alone, a heading that opens more, and a button in the body.
    Best,
    Mini,
    Section,
    Chip,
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
            Form::Best => [x + 14.0, y + 14.0, 38.0, 38.0],
            Form::Mini => [x + 13.0, y + 13.0, w - 26.0, w - 26.0],
            Form::Section | Form::Chip => [x, y, 0.0, 0.0],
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
    /// Height of what stands above the body, and the whole height if it does not follow the body.
    pub top: f32,
    pub tall: f32,
    /// Width of the rows, if they leave room for the details.
    lane: Option<f32>,
    pub tabs: Vec<(String, [f32; 4])>,
    cards: Vec<[f32; 4]>,
    /// Place, text, size and weight; centred if it is under a card.
    labels: Vec<([f32; 4], String, f32, i32)>,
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
            let w = self.lane.map_or(W - 2.0 * PAD, |l| l);
            let (form, h) = if matches!(&item.pic, Pic::Shell(p) if p.starts_with("clip:")) { (Form::Photo, PHOTO) } else { (Form::Row, ROW) };
            self.cells.push(Cell { item, rect: [PAD, self.body, w, h], form });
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
    /// The first page of the Windows look: pinned programs, then groups or all by name.
    pub fn start(pinned: Vec<Item>, title: &str, (sort, width): (Item, f32), groups: Vec<(String, Vec<Item>)>, all: Vec<(String, Vec<Item>)>) -> Layout {
        let mut l = Layout { body: 4.0, ..Default::default() };
        if !pinned.is_empty() {
            l = l.panel("", pinned);
        }
        let y = l.body;
        l.cards.push([EDGE, y, W - 2.0 * EDGE, 44.0]);
        l.labels.push(([EDGE + 20.0, y, 300.0, 44.0], title.into(), 14.5, 600));
        l.cells.push(Cell { item: sort, rect: [W - EDGE - 8.0 - width, y + 7.0, width, 30.0], form: Form::Chip });
        l.body += 44.0 + 12.0;
        let w = (W - 2.0 * EDGE - 3.0 * 12.0) / 4.0;
        let one = 66.0;
        let y = l.body;
        for (n, (name, items)) in groups.into_iter().enumerate() {
            let (x, y) = (EDGE + (n % 4) as f32 * (w + 12.0), y + (n / 4) as f32 * (w + 32.0));
            l.cards.push([x, y, w, w]);
            l.labels.push(([x, y + w + 3.0, w, 22.0], name, 12.5, 500));
            let side = (w - 2.0 * one) / 2.0;
            for (k, item) in items.into_iter().enumerate() {
                l.cells.push(Cell { item, rect: [x + side + (k % 2) as f32 * one, y + side + (k / 2) as f32 * one, one, one], form: Form::Mini });
            }
            l.body = y + w + 32.0;
        }
        for (name, items) in all {
            l = l.rows(&name, items);
        }
        l.end()
    }
    /// Tiles on a panel of their own.
    pub fn panel(mut self, head: &str, items: Vec<Item>) -> Layout {
        if !head.is_empty() {
            self.head(head);
        }
        let w = (W - 2.0 * EDGE - 20.0) / 7.0;
        let rows = items.len().div_ceil(7);
        let y = self.body;
        self.cards.push([EDGE, y, W - 2.0 * EDGE, rows as f32 * 88.0 + 14.0]);
        for (i, item) in items.into_iter().enumerate() {
            self.cells.push(Cell { item, rect: [EDGE + 10.0 + (i % 7) as f32 * w, y + 5.0 + (i / 7) as f32 * 88.0, w, 88.0], form: Form::Tile });
        }
        self.body = y + rows as f32 * 88.0 + 14.0 + 10.0;
        self
    }
    /// Gives it the height of the Windows look, and its footer the place inside its panel.
    pub fn still(mut self) -> Layout {
        self.tall = TALL;
        for c in &mut self.cells {
            c.rect[0] += match c.form { Form::Button => 8.0, Form::Round => -8.0, _ => 0.0 };
        }
        self
    }
    /// Results of the Windows look: filters, and beside the list a place for details. Parts have
    /// a name, how many there are in all, and the filter that shows them.
    pub fn split(best: (&str, Vec<Item>), parts: Vec<(&str, String, Option<usize>, Vec<Item>)>) -> Layout {
        let mut l = Layout { lane: Some(LANE), top: TABS, ..Default::default() };
        if !best.1.is_empty() {
            l.head(best.0);
        }
        for item in best.1 {
            l.cells.push(Cell { item, rect: [PAD, l.body, LANE, 66.0], form: Form::Best });
            l.body += 66.0;
        }
        for (name, count, tab, items) in parts.into_iter().filter(|p| !p.3.is_empty()) {
            match tab {
                Some(t) => {
                    let item = Item { name: name.into(), detail: count, pic: Pic::Line(""), act: Do::Tab(t) };
                    l.cells.push(Cell { item, rect: [PAD, l.body + 8.0, LANE, 34.0], form: Form::Section });
                    l.body += 40.0;
                }
                None => l.head(name),
            }
            l = l.rows("", items);
        }
        l.end()
    }
    /// The filters, the first place being the arrow back.
    pub fn filters(mut self, names: &[&str], measure: impl Fn(&str) -> f32) -> Layout {
        self.tabs = vec![(String::new(), [EDGE, 2.0, 32.0, 32.0])];
        let mut x = EDGE + 40.0;
        for n in names {
            let w = measure(n) + 24.0;
            self.tabs.push(((*n).into(), [x, 3.0, w, 30.0]));
            x += w + 6.0;
        }
        self
    }
    pub fn split_up(&self) -> bool {
        self.lane.is_some()
    }
    /// The filter under a point of the box, 0 being the arrow.
    pub fn tab_at(&self, p: (f32, f32)) -> Option<usize> {
        self.tabs.iter().position(|(_, r)| p.0 >= r[0] - 3.0 && p.0 < r[0] + r[2] + 3.0 && p.1 >= FIELD && p.1 < FIELD + TABS)
    }

    pub fn list(parts: Vec<(&str, Vec<Item>)>) -> Layout {
        parts.into_iter().fold(Layout::default(), |l, (name, items)| l.rows(name, items)).end()
    }

    /// Height of the visible part of the body, `most` being what the screen allows.
    pub fn seen(&self, most: f32) -> f32 {
        if self.tall > 0.0 {
            let foot = if self.foot { FOOT } else { 0.0 };
            return (self.tall.min(most + FOOT) - self.top - foot).max(60.0);
        }
        self.body.min(BODY).min(most)
    }
    pub fn height(&self, most: f32) -> f32 {
        FIELD + self.top + self.seen(most) + if self.foot { FOOT } else { 0.0 }
    }
    /// The cell at a point of the box, and whether the point is on its second button.
    pub fn at(&self, p: (f32, f32), scroll: f32, most: f32) -> Option<(usize, bool)> {
        let (seen, head) = (self.seen(most), FIELD + self.top);
        self.cells.iter().enumerate().find_map(|(i, c)| {
            let (y, inside) = if c.fixed() { (p.1 - head - seen, p.1 >= head + seen) } else { (p.1 - head + scroll, p.1 >= head && p.1 < head + seen) };
            let r = c.rect;
            let hit = inside && p.0 >= r[0] && p.0 < r[0] + r[2] && y >= r[1] && y < r[1] + r[3];
            hit.then(|| (i, if self.split_up() { matches!(c.form, Form::Row | Form::Best) && p.0 >= r[0] + r[2] - 36.0 } else { matches!(c.form, Form::Row | Form::Photo) && c.item.side().is_some() && p.0 >= r[0] + r[2] - SIDE - 34.0 && p.0 < r[0] + r[2] - SIDE }))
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

/// Details of the selected result: what can be done with it, and what is known about it.
#[derive(Clone, PartialEq)]
pub struct Pane {
    pub item: Item,
    /// The second value: does the second thing there is.
    pub parts: Vec<(Item, bool)>,
    pub facts: Vec<(String, String)>,
    /// A picture is shown larger than an icon.
    pub photo: bool,
}
impl Pane {
    fn first(&self) -> f32 {
        if self.photo { 262.0 } else { 172.0 }
    }
    fn part(&self, n: usize) -> [f32; 4] {
        [PANE[0] + 10.0, PANE[1] + self.first() + n as f32 * PART, PANE[2] - 20.0, PART]
    }
    /// The action under a point of the box.
    pub fn at(&self, p: (f32, f32)) -> Option<usize> {
        let y = p.1 - FIELD - TABS;
        (0..self.parts.len()).find(|n| {
            let r = self.part(*n);
            p.0 >= r[0] && p.0 < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]
        })
    }
}

/// The round buttons beside the field.
pub const TOOLS: usize = 4;
/// Not made yet, only shown.
pub const LATER: usize = 2;
const TOOL: f32 = 34.0;
fn tool(n: usize) -> [f32; 4] {
    [W - 13.0 - TOOL - (TOOLS - 1 - n) as f32 * 41.0, (FIELD - TOOL) / 2.0, TOOL, TOOL]
}
/// The button under a point of the box.
pub fn tool_at(p: (f32, f32)) -> Option<usize> {
    (0..TOOLS).find(|n| {
        let r = tool(*n);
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
    /// The line with the filters was there already.
    has_tabs: bool,
    cards: Vec<[f32; 4]>,
    labels: Vec<([f32; 4], String, f32, i32)>,
}
fn lerp(a: f32, b: f32, m: f32) -> f32 {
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
            pic[1] += l.top - scroll;
        }
        match self.from.get(n) {
            Some(f) if m < 1.0 => Shown { pic: std::array::from_fn(|k| lerp(f.pic[k], pic[k], m)), a: lerp(f.a, 1.0, late(f.a, m)), text: lerp(f.text, 1.0, late(f.text, m)), along: f.along },
            _ => Shown { pic, a: 1.0, text: 1.0, along: true },
        }
    }
    fn head(&self, l: &Layout, n: usize, scroll: f32, m: f32) -> (f32, f32) {
        let y = l.heads[n].0 + l.top - scroll;
        match self.heads.get(n) {
            Some(f) if m < 1.0 => (lerp(f.0, y, m), lerp(f.1, 1.0, late(f.1, m))),
            _ => (y, 1.0),
        }
    }
    /// `was` is how the old content came, `m` how far that got. `dir` tells from which side the
    /// new one comes, 0 for the same page.
    pub fn new(was: &Morph, m: f32, old: &Layout, old_scroll: f32, new: &Layout, scroll: f32, dir: f32) -> Morph {
        let seen = |s: &Shown| s.pic[1] > -PHOTO && s.pic[1] < TALL;
        let now: Vec<Shown> = (0..old.cells.len()).map(|n| was.shown(old, n, old_scroll, m)).collect();
        let place: std::collections::HashMap<String, usize> = old.cells.iter().enumerate().rev().filter(|c| c.1.fixed() || seen(&now[c.0])).map(|(n, c)| (format!("{:?}{}", c.item.act, c.fixed()), n)).collect();
        let mut kept = vec![None; old.cells.len()];
        let from = new
            .cells
            .iter()
            .map(|c| {
                let mut to = c.pic();
                if !c.fixed() {
                    to[1] += new.top - scroll;
                }
                let twin = place.get(&format!("{:?}{}", c.item.act, c.fixed())).filter(|n| kept[**n].is_none() && (c.fixed() || (-PHOTO..TALL).contains(&to[1])));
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
        let heads = new.heads.iter().map(|(y, s)| old.heads.iter().position(|h| h.1 == *s).map_or((y + new.top - scroll, 0.0), |n| were[n])).collect();
        let gone = old.heads.iter().zip(&were).filter(|(h, _)| !new.heads.iter().any(|n| n.1 == h.1)).map(|(h, w)| (w.0, w.1, h.1.clone())).collect();
        // Where they are seen; those that stay do not fade.
        let up = |mut r: [f32; 4], l: &Layout, s: f32| {
            r[1] += l.top - s;
            r
        };
        let cards = old.cards.iter().map(|c| up(*c, old, old_scroll)).collect();
        let labels = old.labels.iter().map(|l| (up(l.0, old, old_scroll), l.1.clone(), l.2, l.3)).collect();
        let has_tabs = !old.tabs.is_empty();
        Morph { has_tabs, from, ghosts, heads, gone, foot: old.foot, dir, cards, labels }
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
    /// The buttons beside the field, the one under the pointer, and what the box is drawn with.
    pub tools: &'a Feels<usize>,
    pub over: Option<usize>,
    pub view: View,
    /// The Windows look: chosen filter and the one under the pointer, row under the pointer,
    /// details with the action that is marked, and how far they have come.
    pub start: bool,
    pub tab: usize,
    pub tab_over: Option<usize>,
    pub hot: Option<usize>,
    pub pane: Option<&'a Pane>,
    pub part: Option<usize>,
    pub shown: f32,
}

pub fn ink_color(light: f32) -> [f32; 3] {
    let v = 1.0 - 0.94 * light;
    [v, v, v + 0.01 * light]
}

/// `down` moves it below its place.
pub fn shape(k: f32, h: f32, alpha: f32, down: f32) -> Shape {
    let c = (MARGIN + W / 2.0, MARGIN + h / 2.0 + down);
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

    if v.start {
        let r = [12.0, 10.0, tool(0)[0] - 24.0, FIELD - 20.0];
        card(i, r, 20.0, c, light, 1.3);
    }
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
        g.rrect([upto(a), 17.0, upto(b) - upto(a), 27.0], 4.0, active(), 0.55);
    }
    g.text(&s, [TEXT - off, 10.0, ROOM + off + 400.0, FIELD - 20.0], 20.0, 400, -1, c, 0.96);
    if v.caret {
        g.rrect([upto(v.field.caret), 18.0, 2.0, 25.0], 1.0, active(), 1.0);
    }
    unclip();
    let kit = Kit { i, view: v.view, c, a: 1.0 };
    for (n, p) in [icons::STORE, icons::FILES, icons::ZAP, icons::CLIPBOARD].into_iter().enumerate() {
        kit.round(tool(n), p, &v.tools.get(n), n == LATER);
    }

    let seen = v.l.seen(v.most);
    if !v.start && (v.l.body > 9.0 || v.empty.is_some()) {
        g.rrect([18.0, FIELD - 0.5, W - 36.0, 1.0], 0.0, c, 0.10);
    }

    // The body, cut where the glass ends while its height is still changing.
    let m = v.fresh;
    let foot = FOOT * lerp(v.morph.foot as u8 as f32, v.l.foot as u8 as f32, m);
    let top = FIELD + v.l.top;
    if !v.l.tabs.is_empty() {
        tabs(i, v, c);
    }
    clip([0.0, top, W, (v.h - top - foot).max(0.0)]);
    let kept = |r: &[f32; 4], l: &[[f32; 4]]| l.contains(r);
    let rise = late(0.0, m);
    let before = if m < 0.5 { (1.0 - 2.5 * m).max(0.0) } else { 0.0 };
    let now: Vec<[f32; 4]> = v.l.cards.iter().map(|r| [r[0], r[1] + v.l.top - v.scroll, r[2], r[3]]).collect();
    let paint = |r: &[f32; 4], x: f32, a: f32| card(i, [r[0] + x, r[1] + FIELD, r[2], r[3]], if r[3] < 60.0 { r[3] / 2.0 } else { 24.0 }, c, light, a);
    let label = |l: &([f32; 4], String, f32, i32), x: f32, y: f32, a: f32| g.text(&l.1, [l.0[0] + x, l.0[1] + y + FIELD, l.0[2], l.0[3]], l.2, l.3, if l.2 > 13.0 { -1 } else { 0 }, c, 0.92 * a);
    if before > 0.0 {
        for r in v.morph.cards.iter().filter(|r| !kept(r, &now)) {
            paint(r, -v.morph.dir * FAR * m, before);
        }
        for l in v.morph.labels.iter() {
            if !v.l.labels.iter().any(|n| n.1 == l.1) {
                label(l, -v.morph.dir * FAR * m, 0.0, before);
            }
        }
    }
    for r in &now {
        if r[1] < v.h && r[1] + r[3] > 0.0 {
            let (x, a) = if m >= 1.0 || kept(r, &v.morph.cards) { (0.0, 1.0) } else { (v.morph.dir * FAR * (1.0 - m), rise) };
            paint(r, x, a);
        }
    }
    for l in &v.l.labels {
        let (x, a) = if m >= 1.0 || v.morph.labels.iter().any(|n| n.1 == l.1) { (0.0, 1.0) } else { (v.morph.dir * FAR * (1.0 - m), rise) };
        label(l, x, v.l.top - v.scroll, a);
    }
    if let Some(r) = v.hot.filter(|h| v.sel != Some(*h)).and_then(|h| v.l.cells.get(h)).map(|c| c.rect) {
        g.rrect([r[0], r[1] + top - v.scroll, r[2], r[3]], 12.0, c, 0.06);
    }
    let selected = v.sel.and_then(|s| v.l.cells.get(s));
    if v.mark.1 > 0.0 && selected.is_some_and(|c| !c.fixed()) {
        let r = v.mark.0;
        g.rrect([r[0], r[1] + top - v.scroll, r[2], r[3]], 14.0, c, (0.13 - 0.05 * light) * v.mark.1);
        if v.l.split_up() {
            g.rrect([r[0] + 1.0, r[1] + top - v.scroll + r[3] / 2.0 - 10.0, 3.0, 20.0], 1.5, active(), v.mark.1);
        }
    }
    if let Some(e) = v.empty {
        g.text(e, [0.0, top, W, (v.h - top - foot).max(1.0)], 14.0, 400, 0, c, 0.55 * m);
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
        let y = top + 4.0 + v.scroll / (v.l.body - seen) * (seen - h - 8.0);
        let x = if v.l.split_up() { PAD + LANE + 3.0 } else { W - 7.0 };
        g.rrect([x, y, 3.0, h], 1.5, c, 0.28);
    }
    if let Some(p) = v.pane.filter(|_| v.l.split_up()) {
        pane(i, v, c, light, p, top, pic);
    }
    unclip();

    // The footer.
    let a = foot / FOOT;
    if a > 0.0 {
        let y = v.h - FOOT;
        if v.start {
            card(i, [EDGE, y + 2.0, W - 2.0 * EDGE, FOOT - 8.0], (FOOT - 8.0) / 2.0, c, light, a);
        } else {
            g.rrect([18.0, y - 0.5, W - 36.0, 1.0], 0.0, c, 0.10 * a);
        }
        let y = if v.start { y - 2.0 } else { y };
        for w in v.morph.ghosts.iter().filter(|w| w.cell.fixed() && m < 0.5) {
            foot_cell(i, v, c, &w.cell, false, y, w.at.a * out, pic);
        }
        let mut name = None;
        for (n, cell) in v.l.cells.iter().enumerate().filter(|c| c.1.fixed()) {
            let on = v.sel == Some(n);
            foot_cell(i, v, c, cell, on, y, v.morph.shown(v.l, n, 0.0, m).a, pic);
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
        let r = tool(n);
        let x = (r[0] + r[2] / 2.0 - w / 2.0).min(W - w - 8.0);
        let back = lerp(0.16, 0.98, light);
        g.rrect([x, FIELD - 5.0, w, 26.0], 13.0, [back; 3], 0.96);
        g.rrect_line([x, FIELD - 5.0, w, 26.0], 13.0, 1.0, c, 0.12);
        g.text(names[n], [x, FIELD - 5.0, w, 26.0], 12.5, 500, 0, c, 0.92);
    }
}

/// A panel in the glass of the Windows look.
fn card(i: &Ink, r: [f32; 4], rad: f32, c: [f32; 3], light: f32, a: f32) {
    i.g.rrect(r, rad, lerp3([0.0; 3], WHITE, light), (0.16 + 0.10 * light) * a.min(1.0));
    i.g.rrect_line([r[0] + 0.5, r[1] + 0.5, r[2] - 1.0, r[3] - 1.0], rad - 0.5, 1.0, if light > 0.5 { WHITE } else { c }, (0.13 + 0.45 * light) * a);
}
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|k| lerp(a[k], b[k], t))
}

fn tabs(i: &Ink, v: &Look, c: [f32; 3]) {
    let a = if v.morph.has_tabs { 1.0 } else { late(0.0, v.fresh) };
    for (n, (name, r)) in v.l.tabs.iter().enumerate() {
        let r = [r[0], r[1] + FIELD, r[2], r[3]];
        let (on, over) = (n > 0 && v.tab + 1 == n, v.tab_over == Some(n));
        if n > 0 || over {
            i.g.piece(r, r[3] / 2.0, active(), if on { POUR } else { 0.0 }, over as u8 as f32, a);
        }
        if n == 0 {
            i.icon(icons::ARROW_LEFT, (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0), 18.0, 1.8, c, 0.85 * a);
        } else {
            i.g.text(name, r, 12.5, 600, 0, if on { on_active() } else { c }, if on { 1.0 } else { 0.85 } * a);
        }
    }
}

fn pane(i: &Ink, v: &Look, c: [f32; 3], light: f32, p: &Pane, top: f32, pic: &dyn Fn(&str) -> Option<ID2D1Bitmap1>) {
    let g = &i.g;
    let r = [PANE[0], PANE[1] + top, PANE[2], (v.h - top - EDGE - PANE[1]).min(PANE[3])];
    let come = if v.morph.has_tabs { 1.0 } else { late(0.0, v.fresh) };
    card(i, r, 20.0, c, light, come);
    let a = v.shown.clamp(0.0, 1.0) * come;
    let mid = r[0] + r[2] / 2.0;
    let big = if p.photo { [r[0] + 16.0, r[1] + 16.0, r[2] - 32.0, 158.0] } else { [mid - 34.0, r[1] + 24.0, 68.0, 68.0] };
    match &p.item.pic {
        Pic::Shell(k) => match pic(k) {
            Some(b) => i.picture(&b, big, a),
            None => g.rrect(big, 18.0, c, 0.07 * a),
        },
        Pic::Line(k) | Pic::Ring(k, _) => {
            g.rrect(big, 18.0, c, 0.12 * a);
            i.icon(k, (mid, big[1] + 34.0), 34.0, 2.0, c, 0.9 * a);
        }
        Pic::Many(_) => {}
    }
    let y = r[1] + p.first();
    g.text(&p.item.name, [r[0] + 16.0, y - 70.0, r[2] - 32.0, 26.0], 17.0, 600, 0, c, 0.96 * a);
    g.text(&p.item.detail, [r[0] + 16.0, y - 45.0, r[2] - 32.0, 18.0], 12.0, 400, 0, c, 0.6 * a);
    let rule = |y: f32| g.rrect([r[0] + 16.0, y, r[2] - 32.0, 1.0], 0.0, c, 0.12 * a);
    rule(y - 10.0);
    for (n, (item, _)) in p.parts.iter().enumerate() {
        let q = p.part(n);
        let q = [q[0], q[1] + top, q[2], q[3]];
        let on = v.part == Some(n);
        if on {
            g.rrect(q, 11.0, c, (0.13 - 0.05 * light) * a);
        }
        if let Pic::Line(k) = item.pic {
            i.icon(k, (q[0] + 20.0, q[1] + q[3] / 2.0), 16.0, 1.8, c, 0.85 * a);
        }
        let name = if on && v.armed { again(v.sk) } else { &item.name };
        g.text(name, [q[0] + 42.0, q[1], q[2] - 50.0, q[3]], 13.5, 500, -1, c, 0.95 * a);
    }
    let y = y + p.parts.len() as f32 * PART + 10.0;
    if !p.facts.is_empty() {
        rule(y);
    }
    for (n, (name, what)) in p.facts.iter().enumerate() {
        let y = y + 12.0 + n as f32 * 26.0;
        g.text(name, [r[0] + 20.0, y, 84.0, 22.0], 12.0, 500, -1, c, 0.55 * a);
        g.text(what, [r[0] + 106.0, y, r[2] - 122.0, 22.0], 12.0, 500, -1, c, 0.9 * a);
    }
}

/// A tile or a row. `at` is where its picture is; `bare` leaves the picture to the new content.
fn body_cell(i: &Ink, v: &Look, c: [f32; 3], cell: &Cell, n: Option<usize>, at: Shown, bare: bool, pic: &dyn Fn(&str) -> Option<ID2D1Bitmap1>) {
    let g = &i.g;
    let (a, item) = (at.a, &cell.item);
    let to = [at.pic[0], at.pic[1] + FIELD, at.pic[2], at.pic[3]];
    if !bare {
        match &item.pic {
            Pic::Line("") => {}
            Pic::Line(p) => {
                g.rrect(to, to[2] * 0.26, c, 0.12 * a);
                i.icon(p, (to[0] + to[2] / 2.0, to[1] + to[3] / 2.0), to[2] * 0.56, 1.7, c, 0.9 * a);
            }
            Pic::Many(l) => {
                g.rrect(to, 12.0, c, 0.08 * a);
                g.rrect_line(to, 12.0, 1.0, c, 0.12 * a);
                let k = (to[2] - 13.0) / 2.0;
                for (n, p) in l.iter().take(4).enumerate() {
                    let q = [to[0] + 5.0 + (n % 2) as f32 * (k + 3.0), to[1] + 5.0 + (n / 2) as f32 * (k + 3.0), k, k];
                    match pic(p) {
                        Some(b) => i.picture(&b, q, a),
                        None => g.rrect(q, 4.0, c, 0.1 * a),
                    }
                }
            }
            Pic::Ring(p, k) => {
                let (m, r) = ((to[0] + to[2] / 2.0, to[1] + to[3] / 2.0), to[2] / 2.0 - 1.5);
                g.arc(m, r, 0.0, 1.0, 3.0, c, 0.14 * a);
                let hot = if *k >= 90 { [1.0, 0.4, 0.35] } else { active() };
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
        r[1] + FIELD + v.l.top - v.scroll
    };
    let a = a * at.text;
    let hot = n.is_some() && v.hot == n;
    match cell.form {
        Form::Mini => return,
        Form::Chip => {
            g.rrect([r[0], y, r[2], r[3]], r[3] / 2.0, c, if n.is_some() && v.sel == n { 0.0 } else { 0.07 } * a);
            g.rrect_line([r[0], y, r[2], r[3]], r[3] / 2.0, 1.0, c, 0.16 * a);
            g.text(&item.name, [r[0] + 14.0, y, r[2] - 40.0, r[3]], 12.5, 500, -1, c, 0.92 * a);
            return i.icon(icons::SORT, (r[0] + r[2] - 18.0, y + r[3] / 2.0), 13.0, 1.8, c, 0.8 * a);
        }
        Form::Section => {
            let w = g.text_width(&item.name, 13.5, 600);
            let n = g.text_width(&item.detail, 12.0, 500);
            g.rrect_line([r[0] + 4.5, y + 2.5, w + n + 38.0, 29.0], 14.5, 1.0, c, 0.22 * a);
            g.text(&item.name, [r[0] + 18.0, y, w + 4.0, r[3]], 13.5, 600, -1, c, 0.95 * a);
            g.text(&item.detail, [r[0] + 26.0 + w, y, n + 4.0, r[3]], 12.0, 500, -1, c, 0.6 * a);
            return i.icon(icons::CHEVRON_RIGHT, (r[0] + r[2] - 18.0, y + r[3] / 2.0), 14.0, 1.8, c, if hot { 0.95 } else { 0.6 } * a);
        }
        _ => {}
    }
    if cell.form == Form::Tile {
        g.text(&item.name, [r[0] + 6.0, y + 61.0, r[2] - 12.0, 22.0], 12.5, 500, 0, c, 0.92 * a);
        return;
    }
    let on = n.is_some() && v.sel == n;
    let left = own[0] - cell.rect[0] + own[2] + 12.0;
    let split = v.l.split_up();
    let end = if split { 34.0 } else if on { SIDE + 36.0 } else { 16.0 };
    let ask = on && v.armed;
    let detail = if ask { again(v.sk) } else { &item.detail };
    let room = r[2] - left - end;
    let top = y + (r[3] - ROW) / 2.0;
    if split && hot && !on {
        i.icon(icons::CHEVRON_RIGHT, (r[0] + r[2] - 18.0, y + r[3] / 2.0), 14.0, 1.8, c, 0.8 * a);
    }
    if detail.is_empty() {
        g.text(&item.name, [r[0] + left, top, room, ROW], 14.5, 500, -1, c, 0.95 * a);
    } else {
        g.text(&item.name, [r[0] + left, top + 5.0, room, 21.0], 14.5, 500, -1, c, 0.95 * a);
        g.text(detail, [r[0] + left, top + 25.0, room, 17.0], 11.5, 400, -1, if ask { [1.0, 0.45, 0.4] } else { c }, if ask { a } else { 0.55 * a });
    }
    if on && !split {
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

fn foot_cell(i: &Ink, v: &Look, c: [f32; 3], cell: &Cell, on: bool, y: f32, a: f32, pic: &dyn Fn(&str) -> Option<ID2D1Bitmap1>) {
    let r = [cell.rect[0], cell.rect[1] + y, cell.rect[2], cell.rect[3]];
    let warn = on && v.armed;
    let mid = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    if on {
        i.g.rrect(r, r[3] / 2.0, if warn { [0.95, 0.25, 0.22] } else { c }, if warn { 0.9 } else { 0.14 } * a);
    }
    let p = match &cell.item.pic {
        Pic::Line(p) => *p,
        // The user's picture.
        Pic::Shell(k) => {
            match pic(k) {
                Some(b) => i.g.image(&b, [r[0] + 5.0, mid.1 - 12.0, 24.0, 24.0], 12.0, a),
                None => i.icon(icons::USER, (r[0] + 18.0, mid.1), 15.0, 1.8, c, 0.85 * a),
            }
            return i.g.text(&cell.item.name, [r[0] + 38.0, r[1], r[2] - 44.0, r[3]], 13.0, 500, -1, c, 0.92 * a);
        }
        _ => return,
    };
    if cell.form == Form::Button {
        let c = if warn { WHITE } else { c };
        i.icon(p, (r[0] + 18.0, mid.1), 15.0, 1.8, c, 0.85 * a);
        i.g.text(if warn { if v.sk { "Naozaj?" } else { "Sure?" } } else { &cell.item.name }, [r[0] + 33.0, r[1], r[2] - 40.0, r[3]], 13.0, 500, -1, c, 0.9 * a);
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
