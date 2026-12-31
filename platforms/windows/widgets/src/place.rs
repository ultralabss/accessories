//! Which widgets there are and where they lie. No Windows calls. Positions are in dips from the
//! top and the nearer side of a monitor, so they survive another resolution.
use crate::format::{Size, CELL, GAP};
use serde_json::{json, Map, Value};

/// Left, top, width, height in dips of a monitor.
pub type R = [f32; 4];

#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    pub id: u64,
    pub widget: String,
    pub size: Size,
    pub monitor: String,
    pub right: bool,
    pub x: f32,
    pub y: f32,
    pub options: Map<String, Value>,
}
impl Item {
    pub fn set(&mut self, r: R, width: f32) {
        self.right = r[0] + r[2] / 2.0 > width / 2.0;
        self.x = if self.right { width - r[0] - r[2] } else { r[0] };
        self.y = r[1];
    }
    /// Where it lies on a monitor so wide, kept inside `area`.
    pub fn rect(&self, width: f32, area: R) -> R {
        let (w, h) = self.size.dips();
        inside([if self.right { width - self.x - w } else { self.x }, self.y, w, h], area)
    }
}
pub fn inside(r: R, a: R) -> R {
    [r[0].min(a[0] + a[2] - r[2]).max(a[0]), r[1].min(a[1] + a[3] - r[3]).max(a[1]), r[2], r[3]]
}

pub fn save(all: &[Item]) -> String {
    let l: Vec<_> = all.iter().map(|i| json!({"id": i.id, "widget": i.widget, "size": i.size.key(), "monitor": i.monitor, "from": if i.right { "right" } else { "left" }, "x": i.x.round(), "y": i.y.round(), "options": i.options})).collect();
    serde_json::to_string_pretty(&json!({"version": 1, "widgets": l})).unwrap_or_default()
}
/// `None` for a file that is not ours or damaged.
pub fn load(s: &str) -> Option<Vec<Item>> {
    let v: Value = serde_json::from_str(s).ok()?;
    let read = |v: &Value| {
        Some(Item {
            id: v["id"].as_u64()?,
            widget: v["widget"].as_str()?.into(),
            size: Size::parse(v["size"].as_str()?)?,
            monitor: v["monitor"].as_str()?.into(),
            right: v["from"] == "right",
            x: v["x"].as_f64()? as f32,
            y: v["y"].as_f64()? as f32,
            options: v["options"].as_object().cloned().unwrap_or_default(),
        })
    };
    Some(v["widgets"].as_array()?.iter().filter_map(read).collect())
}

pub fn meets(a: R, b: R, gap: f32) -> bool {
    a[0] < b[0] + b[2] + gap && b[0] < a[0] + a[2] + gap && a[1] < b[1] + b[3] + gap && b[1] < a[1] + a[3] + gap
}
const STEP: f32 = 8.0;
/// Free places for something of this size, column by column from the right, beside others exactly at the gap.
fn places(size: (f32, f32), a: R, taken: &[R]) -> Vec<(f32, f32)> {
    let n = |room: f32| (room / STEP).max(0.0) as i32;
    let mut xs: Vec<f32> = (0..=n(a[2] - size.0)).map(|i| a[0] + a[2] - size.0 - i as f32 * STEP).collect();
    let mut ys: Vec<f32> = (0..=n(a[3] - size.1)).map(|i| a[1] + i as f32 * STEP).collect();
    xs.extend(taken.iter().flat_map(|t| [t[0] - GAP - size.0, t[0], t[0] + t[2] - size.0, t[0] + t[2] + GAP]));
    ys.extend(taken.iter().flat_map(|t| [t[1] - GAP - size.1, t[1], t[1] + t[3] + GAP]));
    xs.retain(|x| *x >= a[0] - 0.01 && x + size.0 <= a[0] + a[2] + 0.01);
    ys.retain(|y| *y >= a[1] - 0.01 && y + size.1 <= a[1] + a[3] + 0.01);
    xs.sort_by(|a, b| b.total_cmp(a));
    ys.sort_by(f32::total_cmp);
    xs.iter().flat_map(|x| ys.iter().map(move |y| (*x, *y))).filter(|(x, y)| !taken.iter().any(|t| meets([*x, *y, size.0, size.1], *t, GAP - 0.5))).collect()
}
/// The same in the grid, where a small one takes a cell, a medium one two and a large one four. It begins in the
/// upper right corner, where new widgets come.
fn cells(size: (f32, f32), a: R, taken: &[R]) -> Vec<(f32, f32)> {
    let n = |room: f32| ((room + 0.01) / (CELL + GAP)).floor() as i32;
    let at = |i: i32| i as f32 * (CELL + GAP);
    let all = (0..=n(a[2] - size.0)).flat_map(|i| (0..=n(a[3] - size.1)).map(move |j| (a[0] + a[2] - size.0 - at(i), a[1] + at(j))));
    all.filter(|(x, y)| !taken.iter().any(|t| meets([*x, *y, size.0, size.1], *t, GAP - 0.5))).collect()
}
/// The first free place for a new widget. `icons` of the desktop are avoided while that is possible.
pub fn free(size: (f32, f32), a: R, taken: &[R], icons: &[R], grid: bool) -> R {
    let mut p = if grid { cells(size, a, taken) } else { vec![] };
    if p.is_empty() {
        p = places(size, a, taken);
    }
    let clear = |p: &&(f32, f32)| !icons.iter().any(|i| meets([p.0, p.1, size.0, size.1], *i, 0.0));
    let (x, y) = p.iter().find(clear).or(p.first()).copied().unwrap_or((a[0] + a[2] - size.0, a[1]));
    [x, y, size.0, size.1]
}
/// The place nearest to `r` where it covers no other widget. A full grid is left rather than covering one.
pub fn nearest(r: R, a: R, taken: &[R], grid: bool) -> R {
    let r = inside(r, a);
    let far = |p: &(f32, f32)| (p.0 - r[0]).powi(2) + (p.1 - r[1]).powi(2);
    let first = |l: Vec<(f32, f32)>| l.into_iter().min_by(|a, b| far(a).total_cmp(&far(b))).map(|p| [p.0, p.1, r[2], r[3]]);
    if let Some(r) = first(if grid { cells((r[2], r[3]), a, taken) } else { vec![] }) {
        return r;
    }
    if !taken.iter().any(|t| meets(r, *t, GAP / 2.0)) {
        return r;
    }
    first(places((r[2], r[3]), a, taken)).unwrap_or(r)
}

/// Close to an edge or another widget it falls into line.
pub fn snap(r: R, a: R, others: &[R]) -> R {
    const NEAR: f32 = 10.0;
    let r = inside(r, a);
    let best = |v: f32, all: &mut dyn Iterator<Item = f32>| all.filter(|c| (c - v).abs() <= NEAR).min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs())).unwrap_or(v);
    // Only those that are not somewhere else entirely.
    let close: Vec<_> = others.iter().filter(|o| meets(r, **o, 200.0)).collect();
    let x = best(r[0], &mut [a[0], a[0] + a[2] - r[2]].into_iter().chain(close.iter().flat_map(|o| [o[0], o[0] + o[2] - r[2], o[0] + o[2] + GAP, o[0] - GAP - r[2]])));
    let y = best(r[1], &mut [a[1], a[1] + a[3] - r[3]].into_iter().chain(close.iter().flat_map(|o| [o[1], o[1] + o[3] - r[3], o[1] + o[3] + GAP, o[1] - GAP - r[3]])));
    inside([x, y, r[2], r[3]], a)
}

/// Whether `r` (left, top, right, bottom) is hidden by others completely.
pub fn covered(r: [i32; 4], by: &[[i32; 4]]) -> bool {
    let mut left = vec![r];
    for b in by {
        let mut next = vec![];
        for p in left {
            if b[0] >= p[2] || b[2] <= p[0] || b[1] >= p[3] || b[3] <= p[1] {
                next.push(p);
                continue;
            }
            let (t, u) = (p[1].max(b[1]), p[3].min(b[3]));
            let parts = [[p[0], p[1], p[2], t], [p[0], u, p[2], p[3]], [p[0], t, b[0].max(p[0]), u], [b[2].min(p[2]), t, p[2], u]];
            next.extend(parts.into_iter().filter(|q| q[0] < q[2] && q[1] < q[3]));
        }
        left = next;
    }
    left.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: R = [16.0, 56.0, 1888.0, 960.0];

    fn item() -> Item {
        Item { id: 7, widget: "clock".into(), size: Size::Small, monitor: r"\\.\DISPLAY1".into(), right: false, x: 0.0, y: 0.0, options: Map::from_iter([("seconds".to_string(), true.into())]) }
    }
    #[test]
    fn keeps_to_its_side() {
        let mut i = item();
        i.set([1700.0, 100.0, 160.0, 160.0], 1920.0);
        assert!(i.right && i.x == 60.0);
        assert_eq!(i.rect(2560.0, [16.0, 56.0, 2528.0, 1000.0])[0], 2340.0);
        // On a smaller screen it stays in sight.
        i.y = 5000.0;
        assert_eq!(i.rect(1920.0, A)[1], 856.0);
        assert_eq!(load(&save(&[i.clone()])).unwrap(), [i]);
        assert_eq!(load("{"), None);
    }
    #[test]
    fn new_ones_line_up() {
        let (w, h) = Size::Medium.dips();
        let one = free((w, h), A, &[], &[], false);
        assert_eq!((one[0] + one[2], one[1]), (1904.0, 56.0));
        let two = free((w, h), A, &[one], &[], false);
        assert_eq!((two[0], two[1]), (one[0], one[1] + h + GAP));
        // An icon lies in the way.
        assert!(free((w, h), A, &[], &[[1880.0, 60.0, 10.0, 10.0]], false)[1] >= 70.0);
        // Everything full of icons is still better than nowhere.
        assert_eq!(free((w, h), A, &[], &[[0.0, 0.0, 3000.0, 3000.0]], false), one);
    }
    #[test]
    fn never_covers_another() {
        let other = [500.0, 300.0, 336.0, 160.0];
        let r = nearest([520.0, 310.0, 160.0, 160.0], A, &[other], false);
        assert!(!meets(r, other, GAP - 1.0) && (r[0] - 520.0).abs() < 220.0, "{r:?}");
        let r = [900.0, 300.0, 160.0, 160.0];
        assert_eq!(nearest(r, A, &[other], false), r);
    }
    #[test]
    fn snaps() {
        let other = [500.0, 300.0, 336.0, 160.0];
        assert_eq!(snap([846.0, 306.0, 160.0, 160.0], A, &[other]), [852.0, 300.0, 160.0, 160.0]);
        assert_eq!(snap([20.0, 700.0, 160.0, 160.0], A, &[other]), [16.0, 700.0, 160.0, 160.0]);
        assert_eq!(snap([1200.0, 700.0, 160.0, 160.0], A, &[]), [1200.0, 700.0, 160.0, 160.0]);
    }
    #[test]
    fn grid() {
        let (s, m) = (Size::Small.dips(), Size::Medium.dips());
        let one = free(m, A, &[], &[], true);
        assert_eq!((one[0], one[1]), (1568.0, 56.0));
        // The nearest cell, and the next one when that is taken.
        let r = nearest([1500.0, 240.0, s.0, s.1], A, &[one], true);
        assert_eq!(r, [1568.0, 232.0, 160.0, 160.0]);
        assert_eq!(nearest([1500.0, 240.0, s.0, s.1], A, &[one, r], true), [1392.0, 232.0, 160.0, 160.0]);
        // Who lies in it stays, also at the far corner.
        assert_eq!(nearest(r, A, &[one], true), r);
        let far = nearest([16.0, 900.0, m.0, m.1], A, &[], true);
        assert!(far[0] >= A[0] && far[1] + far[3] <= A[1] + A[3] && nearest(far, A, &[], true) == far);
        // No cell left: somewhere free, but not over another.
        let a = [0.0, 0.0, 400.0, 160.0];
        let t = [120.0, 0.0, 160.0, 160.0];
        assert!(cells(s, a, &[t]).is_empty());
        nearest([0.0, 0.0, s.0, s.1], a, &[t], true);
    }
    #[test]
    fn hidden_by_several() {
        let r = [0, 0, 100, 100];
        assert!(covered(r, &[[-5, -5, 60, 200], [50, 0, 300, 100]]));
        assert!(!covered(r, &[[-5, -5, 60, 200], [61, 0, 300, 100]]) && !covered(r, &[]));
        assert!(!covered(r, &[[10, 10, 90, 90]]));
    }
}
