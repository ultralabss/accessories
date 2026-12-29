//! Where icons go: the grid, the order, and layouts kept in files. No Windows calls, so it can be tested anywhere.
use std::{
    cmp::Ordering,
    collections::{BTreeMap, HashSet},
};

pub type Point = (i32, i32);

/// Windows' own switches: it lines the icons up by itself, and it rounds positions to its grid.
pub const AUTO_ARRANGE: u32 = 1;
pub const SNAP: u32 = 4;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort {
    None,
    Grid,
    Name,
    Kind,
    Opened,
    Added,
    Modified,
    Created,
    Size,
    Tags,
    Az,
    Za,
}
use Sort::*;

/// In the order of the menu: value in `island.cfg`, label.
pub const ALL: [(Sort, &str, &str); 12] = [
    (None, "none", "None"),
    (Grid, "grid", "Snap to Grid"),
    (Name, "name", "Name"),
    (Kind, "kind", "Kind"),
    (Opened, "opened", "Date Last Opened"),
    (Added, "added", "Date Added"),
    (Modified, "modified", "Date Modified"),
    (Created, "created", "Date Created"),
    (Size, "size", "Size"),
    (Tags, "tags", "Tags"),
    (Az, "az", "A\u{2013}Z"),
    (Za, "za", "Z\u{2013}A"),
];

impl Sort {
    pub fn parse(s: &str) -> Option<Sort> {
        ALL.iter().find(|a| a.1 == s).map(|a| a.0)
    }
    pub fn key(self) -> &'static str {
        ALL.iter().find(|a| a.0 == self).map_or("", |a| a.1)
    }
    /// Keeps the icons in an order, so a new file has to be sorted in.
    pub fn orders(self) -> bool {
        !matches!(self, None | Grid)
    }
}

/// What is known about one icon. Times are Windows file times.
#[derive(Default, Clone, Debug)]
pub struct Item {
    pub id: String,
    pub name: String,
    /// This PC, the Recycle Bin and the like. Always first.
    pub system: bool,
    pub folder: bool,
    pub kind: String,
    pub size: u64,
    pub opened: u64,
    pub added: u64,
    pub modified: u64,
    pub created: u64,
    pub tags: String,
}

/// Newest and largest first, as on a Mac. Equal ones go by name. Things without the value come last.
pub fn order(items: &mut [Item], sort: Sort, names: impl Fn(&str, &str) -> Ordering) {
    let by_name = |a: &Item, b: &Item| names(&a.name, &b.name).then_with(|| a.id.cmp(&b.id));
    let folders = |a: &Item, b: &Item| b.folder.cmp(&a.folder);
    let newest = |a: u64, b: u64| b.cmp(&a);
    items.sort_by(|a, b| {
        let first = b.system.cmp(&a.system);
        let by = match sort {
            None | Grid | Az => Ordering::Equal,
            Za => return first.then_with(|| by_name(b, a)),
            Name => folders(a, b),
            Kind => folders(a, b).then_with(|| names(&a.kind, &b.kind)),
            Opened => newest(a.opened, b.opened),
            Added => newest(a.added, b.added),
            Modified => newest(a.modified, b.modified),
            Created => newest(a.created, b.created),
            // Windows does not know the size of a folder without reading all of it.
            Size => a.folder.cmp(&b.folder).then(newest(a.size, b.size)),
            Tags => a.tags.is_empty().cmp(&b.tags.is_empty()).then_with(|| names(&a.tags, &b.tags)),
        };
        first.then(by).then_with(|| by_name(a, b))
    });
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// The places for icons, column by column, the main monitor first.
pub struct Grid {
    pub places: Vec<Point>,
    cell: Point,
}
impl Grid {
    pub fn new(areas: &[Rect], cell: Point, icon: i32) -> Grid {
        let cell = (cell.0.max(16), cell.1.max(16));
        // Windows centers the picture in its cell and leaves two pixels above it.
        let (dx, dy) = (((cell.0 - icon) / 2).max(0), 2);
        let mut places = vec![];
        for a in areas {
            let (cols, rows) = ((a.right - a.left) / cell.0, (a.bottom - a.top) / cell.1);
            for c in 0..cols.max(0) {
                places.extend((0..rows.max(0)).map(|r| (a.left + c * cell.0 + dx, a.top + r * cell.1 + dy)));
            }
        }
        Grid { places, cell }
    }
    fn nearest(&self, p: Point, taken: &HashSet<Point>) -> Option<Point> {
        self.places.iter().copied().filter(|q| !taken.contains(q)).min_by_key(|q| distance(p, *q))
    }
    pub fn close(&self, a: Point, b: Point) -> bool {
        (a.0 - b.0).abs() < self.cell.0 / 2 && (a.1 - b.1).abs() < self.cell.1 / 2
    }

    /// One place after the other. When there are more icons than places, the rest lies a little beside the first ones.
    pub fn lay(&self, ids: impl IntoIterator<Item = String>) -> Layout {
        let n = self.places.len();
        ids.into_iter().enumerate().filter(|_| n > 0).map(|(i, id)| (id, (self.places[i % n].0 + (i / n) as i32 * 12, self.places[i % n].1 + (i / n) as i32 * 12))).collect()
    }
    /// Every icon to its nearest free place. Those that already lie well choose first.
    pub fn snap(&self, now: &Layout) -> Layout {
        let free = HashSet::new();
        let mut all: Vec<_> = now.iter().map(|(id, p)| (self.nearest(*p, &free).map_or(0, |q| distance(*p, q)), id, *p)).collect();
        all.sort();
        let mut taken = HashSet::new();
        all.into_iter()
            .map(|(_, id, p)| {
                let q = self.nearest(p, &taken).unwrap_or(p);
                taken.insert(q);
                (id.clone(), q)
            })
            .collect()
    }
    /// `kept` for the icons that still exist. One that is not in it stays, unless it would then lie under another.
    pub fn back(&self, kept: &Layout, now: &Layout) -> Layout {
        let mut out: Layout = now.keys().filter_map(|id| kept.get(id).map(|p| (id.clone(), *p))).collect();
        for (id, p) in now.iter().filter(|(id, _)| !kept.contains_key(*id)) {
            let hit = |q: Point, out: &Layout| out.values().any(|o| self.close(*o, q));
            let q = if hit(*p, &out) { self.places.iter().copied().filter(|q| !hit(*q, &out)).min_by_key(|q| distance(*p, *q)).unwrap_or(*p) } else { *p };
            out.insert(id.clone(), q);
        }
        out
    }
}
fn distance(a: Point, b: Point) -> i64 {
    let (x, y) = ((a.0 - b.0) as i64, (a.1 - b.1) as i64);
    x * x + y * y
}

/// Icon by its full path or shell name.
pub type Layout = BTreeMap<String, Point>;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Snapshot {
    /// Of all monitors together. Positions mean nothing at another one.
    pub screen: Point,
    pub flags: u32,
    pub at: Layout,
}
impl Snapshot {
    pub fn text(&self) -> String {
        let mut s = format!("screen\t{}\t{}\t{}\n", self.screen.0, self.screen.1, self.flags);
        self.at.iter().for_each(|(id, p)| s += &format!("{}\t{}\t{id}\n", p.0, p.1));
        // Shows that the file was written to its end.
        s + "end\n"
    }
    pub fn parse(s: &str) -> Option<Snapshot> {
        let mut lines = s.strip_suffix("end\n")?.lines();
        let mut head = lines.next()?.strip_prefix("screen\t")?.split('\t').map(|n| n.parse::<i32>());
        let mut n = || head.next()?.ok();
        let mut out = Snapshot { screen: (n()?, n()?), flags: n()? as u32, at: Layout::new() };
        for l in lines {
            let mut p = l.splitn(3, '\t');
            let at = (p.next()?.parse().ok()?, p.next()?.parse().ok()?);
            out.at.insert(p.next()?.into(), at);
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, size: u64, folder: bool) -> Item {
        Item { id: name.into(), name: name.into(), size, folder, modified: size, ..Default::default() }
    }
    fn sorted(sort: Sort) -> String {
        let mut l = vec![item("b", 5, false), item("D", 0, true), item("a", 9, false), Item { system: true, ..item("trash", 0, true) }, Item { tags: "x".into(), ..item("c", 5, false) }];
        order(&mut l, sort, |a, b| a.to_lowercase().cmp(&b.to_lowercase()));
        l.iter().map(|i| i.name.as_str()).collect::<Vec<_>>().join(" ")
    }
    #[test]
    fn orders() {
        assert_eq!(sorted(Name), "trash D a b c");
        assert_eq!(sorted(Az), "trash a b c D");
        assert_eq!(sorted(Za), "trash D c b a");
        assert_eq!(sorted(Size), "trash a b c D");
        assert_eq!(sorted(Modified), "trash a b c D");
        assert_eq!(sorted(Tags), "trash c a b D");
    }

    fn grid() -> Grid {
        // Two columns of three, then a second monitor to the left with one of three.
        Grid::new(&[Rect { left: 0, top: 40, right: 190, bottom: 345 }, Rect { left: -100, top: 0, right: 0, bottom: 300 }], (90, 100), 48)
    }
    fn at(l: &[(&str, Point)]) -> Layout {
        l.iter().map(|(i, p)| (i.to_string(), *p)).collect()
    }
    #[test]
    fn columns() {
        let g = grid();
        assert_eq!(g.places.len(), 9);
        assert_eq!((g.places[0], g.places[1], g.places[3], g.places[6]), ((21, 42), (21, 142), (111, 42), (-79, 2)));
        let l = g.lay((0..10).map(|i| i.to_string()));
        assert_eq!((l["1"], l["9"]), ((21, 142), (33, 54)));
    }
    #[test]
    fn snaps_without_stacking() {
        let l = grid().snap(&at(&[("a", (30, 60)), ("b", (21, 42)), ("c", (120, 50))]));
        // `b` lies exactly on its place and keeps it.
        assert_eq!(l["b"], (21, 42));
        assert_eq!(l["c"], (111, 42));
        assert!(l["a"] != l["b"] && l["a"] != l["c"]);
        let crowd: Layout = (0..9).map(|i| (i.to_string(), (0, 0))).collect();
        assert_eq!(grid().snap(&crowd).values().collect::<HashSet<_>>().len(), 9);
    }
    #[test]
    fn comes_back() {
        let kept = at(&[("a", (77, 133)), ("gone", (21, 42))]);
        let l = grid().back(&kept, &at(&[("a", (21, 42)), ("new", (70, 130)), ("other", (111, 242))]));
        assert_eq!((l.len(), l["a"], l["other"]), (3, (77, 133), (111, 242)));
        assert!(!grid().close(l["new"], l["a"]));
    }
    #[test]
    fn files() {
        let s = Snapshot { screen: (2560, 1440), flags: 5, at: at(&[(r"C:\Users\x\Desktop\a b.txt", (-5, 7)), ("::{645F}", (1, 2))]) };
        assert_eq!(Snapshot::parse(&s.text()), Some(s.clone()));
        let t = s.text();
        assert_eq!(Snapshot::parse(&t[..t.len() - 9]), Option::None, "half a file is not used");
    }
    #[test]
    fn menu_values() {
        assert!(ALL.iter().all(|a| Sort::parse(a.1) == Some(a.0) && a.0.key() == a.1));
        assert_eq!(Sort::parse(""), Option::None);
    }
}
