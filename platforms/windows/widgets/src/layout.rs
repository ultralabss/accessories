//! Turns a description and values into things to draw. No Windows calls. Two results can be
//! compared, so a widget is drawn again only when it would look different.
use crate::{
    data::{Scope, Template},
    format::{tone, Axis, Kind, Node, Tone, REPEAT},
};
use std::f32::consts::TAU;

/// Everything in dips from the corner of the widget.
#[derive(Clone, PartialEq, Debug)]
pub enum Op {
    Text { s: String, r: [f32; 4], size: f32, weight: i32, align: i32, tone: Tone },
    Icon { name: String, at: (f32, f32), size: f32, tone: Tone, full: bool },
    Picture { key: String, r: [f32; 4], round: f32, cover: bool },
    /// Can be pressed; `glow` is how much it shows that, in percent.
    Press { act: String, r: [f32; 4], round: f32, glow: u8 },
    /// Upper left corner and height.
    Digits { s: String, at: (f32, f32), h: f32, tone: Tone },
    /// The right part of the widget from here on, as a panel of its own.
    Side { x: f32, size: (f32, f32) },
    Dashes { from: (f32, f32), to: (f32, f32), tone: Tone },
    Fill { r: [f32; 4], round: f32, tone: Tone },
    Arc { at: (f32, f32), r: f32, sweep: f32, thick: f32, tone: Tone },
    Line { points: Vec<(f32, f32)>, thick: f32, tone: Tone },
    /// The area below a line, a wash of its colour.
    Under { points: Vec<(f32, f32)>, tone: Tone },
}

pub trait Measure {
    fn width(&self, s: &str, size: f32, weight: i32) -> f32;
}

/// Between the edge of a widget and its contents.
pub const PAD: f32 = 18.0;
/// Radius of the corners of a widget.
pub const ROUND: f32 = 30.0;
/// A repeated template may hold another one, so all are counted together.
const MOST: usize = 1500;

struct Out<'a> {
    ops: Vec<Op>,
    m: &'a dyn Measure,
    size: (f32, f32),
}
type R = [f32; 4];

pub fn build(n: &Node, s: Scope, size: (f32, f32), m: &dyn Measure) -> Vec<Op> {
    let mut o = Out { ops: vec![], m, size };
    o.arrange(n, s, [PAD, PAD, size.0 - 2.0 * PAD, size.1 - 2.0 * PAD], -1, 0);
    o.ops
}

fn color(t: &Template, s: Scope) -> Tone {
    tone(&t.fill(s)).unwrap_or(Tone::Primary)
}
/// A part of `len` inside a longer one.
fn put(at: f32, room: f32, len: f32, align: i32) -> f32 {
    at + (room - len) * (align + 1) as f32 / 2.0
}
fn line(size: f32) -> f32 {
    (size * 1.32).ceil()
}

impl Out<'_> {
    /// The children that are there now, each with what `item` means in it.
    fn kids<'n, 's>(kids: &'n [Node], each: &Option<crate::format::Each>, s: Scope<'s>) -> Vec<(&'n Node, Scope<'s>)> {
        let all: Vec<_> = match each {
            None => kids.iter().map(|k| (k, s)).collect(),
            Some(e) => e.list.list(s).iter().skip(e.skip).take(e.take.min(REPEAT)).map(|v| (&kids[0], Scope { item: Some(v), ..s })).collect(),
        };
        all.into_iter().filter(|(k, s)| k.when.as_ref().is_none_or(|w| w.holds(*s))).collect()
    }

    /// The room it would like to have. `wide` is what there is, for texts of more lines.
    fn natural(&self, n: &Node, s: Scope, wide: f32) -> (f32, f32) {
        let inner = n.width.unwrap_or(wide) - 2.0 * n.pad[1];
        let (w, h) = match &n.kind {
            Kind::Group { axis, kids, gap, each, .. } => {
                let k = Self::kids(kids, each, s);
                let z: Vec<_> = k.iter().map(|(k, s)| self.natural(k, *s, inner)).collect();
                let gaps = gap * z.len().saturating_sub(1) as f32;
                let sum = |f: fn(&(f32, f32)) -> f32| z.iter().map(f).sum::<f32>() + gaps;
                let most = |f: fn(&(f32, f32)) -> f32| z.iter().map(f).fold(0.0, f32::max);
                match axis {
                    Axis::Row => (sum(|z| z.0), most(|z| z.1)),
                    Axis::Column => (most(|z| z.0), sum(|z| z.1)),
                    Axis::Stack => (most(|z| z.0), most(|z| z.1)),
                }
            }
            Kind::Text { text, size, weight, lines, .. } => {
                let t = text.fill(s);
                // A little more, or rounding would put dots at its end.
                let w = (self.m.width(&t, *size, *weight) + 1.0).ceil();
                let rows = if *lines > 1 && w > inner { self.wrap(&t, inner, *lines, *size, *weight).len() } else { 1 };
                (if rows > 1 { inner } else { w }, line(*size) * rows as f32)
            }
            Kind::Icon { size, .. } | Kind::Picture { size, .. } => (*size, *size),
            Kind::Bar { thick, .. } => (0.0, *thick),
            _ => (0.0, 0.0),
        };
        (n.width.unwrap_or(w + 2.0 * n.pad[1]), n.height.unwrap_or(h + 2.0 * n.pad[0]))
    }

    fn wrap(&self, t: &str, room: f32, most: usize, size: f32, weight: i32) -> Vec<String> {
        let mut v: Vec<String> = vec![];
        for w in t.split_whitespace() {
            let last = v.len() == most;
            match v.last_mut() {
                Some(l) if last || self.m.width(&format!("{l} {w}"), size, weight) <= room => *l = format!("{l} {w}"),
                _ => v.push(w.into()),
            }
        }
        v
    }

    fn arrange(&mut self, n: &Node, s: Scope, r: R, align: i32, valign: i32) {
        if self.ops.len() > MOST || r[2] <= 0.0 || r[3] <= 0.0 {
            return;
        }
        let (align, valign) = (n.align.unwrap_or(align), n.valign.unwrap_or(valign));
        let r = if n.edge { [r[0], r[1], self.size.0 - r[0], r[3]] } else { r };
        if let Some(f) = &n.fill {
            self.ops.push(Op::Fill { r, round: n.round.min(r[2] / 2.0).min(r[3] / 2.0), tone: color(f, s) });
        }
        if let Some(p) = &n.press {
            self.ops.push(Op::Press { act: p.fill(s), r, round: n.round.min(r[2] / 2.0).min(r[3] / 2.0), glow: 0 });
        }
        let r = [r[0] + n.pad[1], r[1] + n.pad[0], r[2] - 2.0 * n.pad[1], r[3] - 2.0 * n.pad[0]];
        match &n.kind {
            Kind::Group { axis, kids, gap, each, side } => {
                if *side {
                    self.ops.push(Op::Side { x: r[0] - n.pad[1], size: self.size });
                }
                let k = Self::kids(kids, each, s);
                match axis {
                    Axis::Stack => k.iter().for_each(|(k, s)| {
                        // Something with a size of its own keeps it.
                        let (w, h) = (k.width.unwrap_or(r[2]), k.height.unwrap_or(r[3]));
                        self.arrange(k, *s, [put(r[0], r[2], w, k.align.unwrap_or(align)), put(r[1], r[3], h, k.valign.unwrap_or(valign)), w, h], align, valign);
                    }),
                    _ => self.flow(*axis == Axis::Row, &k, *gap, r, (n.align.unwrap_or(-1), n.valign.unwrap_or(-1)), align, n.valign.unwrap_or(0)),
                }
            }
            Kind::Text { text, size, weight, color: c, lines } => {
                let t = text.fill(s);
                let rows = if *lines > 1 { self.wrap(&t, r[2], *lines, *size, *weight) } else { vec![t] };
                let h = line(*size);
                let top = put(r[1], r[3], h * rows.len() as f32, valign);
                for (i, t) in rows.into_iter().enumerate().filter(|t| !t.1.trim().is_empty()) {
                    self.ops.push(Op::Text { s: t, r: [r[0], top + h * i as f32, r[2], h], size: *size, weight: *weight, align, tone: color(c, s) });
                }
            }
            Kind::Icon { name, size, color: c, full } => {
                let at = (put(r[0], r[2], *size, align) + size / 2.0, put(r[1], r[3], *size, valign) + size / 2.0);
                self.ops.push(Op::Icon { name: name.fill(s), at, size: *size, tone: color(c, s), full: *full });
            }
            Kind::Picture { key, size, cover } => {
                let r = if *cover { r } else { [put(r[0], r[2], *size, align), put(r[1], r[3], *size, valign), *size, *size] };
                self.ops.push(Op::Picture { key: key.fill(s), r, round: n.round, cover: *cover })
            }
            Kind::Digits { text, color: c } => {
                let t = text.fill(s);
                let wide = crate::digits::width(&t).max(1.0);
                let h = r[3].min(r[2] / wide);
                self.ops.push(Op::Digits { s: t, at: (put(r[0], r[2], wide * h, align), put(r[1], r[3], h, valign)), h, tone: color(c, s) });
            }
            Kind::Ticks { at } => self.ticks(at.number(s).unwrap_or(0.0)),
            Kind::Ring { value, color: c, thick, inside } => {
                let d = r[2].min(r[3]);
                let (x, y) = (put(r[0], r[2], d, align), put(r[1], r[3], d, valign));
                let (at, rad) = ((x + d / 2.0, y + d / 2.0), (d - thick) / 2.0);
                self.ops.push(Op::Arc { at, r: rad, sweep: 1.0, thick: *thick, tone: Tone::Track });
                // One percent is more than can be seen.
                let v = (value.number(s).unwrap_or(0.0).clamp(0.0, 1.0) * 200.0).round() / 200.0;
                if v > 0.0 {
                    self.ops.push(Op::Arc { at, r: rad, sweep: v, thick: *thick, tone: color(c, s) });
                }
                if let Some(k) = inside {
                    let room = d - 2.0 * thick;
                    let h = self.natural(k, s, room).1.min(room);
                    self.arrange(k, s, [x + thick, put(y + thick, room, h, 0), room, h], 0, 0);
                }
            }
            Kind::Bar { from, value, color: c, thick } => {
                let y = put(r[1], r[3], *thick, valign);
                self.ops.push(Op::Fill { r: [r[0], y, r[2], *thick], round: thick / 2.0, tone: if from.is_some() { Tone::Shade(6) } else { Tone::Track } });
                let v = |e: &crate::data::Expr| e.number(s).unwrap_or(0.0).clamp(0.0, 1.0);
                let (a, b) = (from.as_ref().map_or(0.0, v), v(value));
                if b > a {
                    let w = ((b - a) * r[2]).max(*thick);
                    let x = (r[0] + a * r[2]).min(r[0] + r[2] - w);
                    self.ops.push(Op::Fill { r: [x, y, w.round(), *thick], round: thick / 2.0, tone: color(c, s) });
                }
            }
            Kind::Graph { lines, max, columns, scale, times } => {
                let all: Vec<_> = lines.iter().map(|(e, c)| (e.numbers(s), color(c, s))).collect();
                let top = max.as_ref().and_then(|m| m.number(s)).unwrap_or_else(|| all.iter().flat_map(|l| &l.0).fold(0.0, |a: f32, b| a.max(*b))).max(1e-6);
                let r = self.grid(s, r, scale, times);
                for (v, tone) in all {
                    let n = v.len();
                    let h = |v: f32| ((v / top).clamp(0.0, 1.0) * (r[3] - 1.0) * 2.0).round() / 2.0;
                    if *columns {
                        let step = r[2] / n.max(1) as f32;
                        for (i, v) in v.iter().enumerate().filter(|v| h(*v.1) > 0.0) {
                            let w = (step - 2.0).clamp(1.0, 24.0);
                            self.ops.push(Op::Fill { r: [r[0] + step * i as f32 + (step - w) / 2.0, r[1] + r[3] - h(*v), w, h(*v)], round: (w / 2.0).min(4.0).min(h(*v) / 2.0), tone });
                        }
                    } else if n > 1 {
                        let p: Vec<_> = v.iter().enumerate().map(|(i, v)| (r[0] + r[2] * i as f32 / (n - 1) as f32, r[1] + r[3] - 1.0 - h(*v))).collect();
                        let mut under = p.clone();
                        under.extend([(r[0] + r[2], r[1] + r[3]), (r[0], r[1] + r[3])]);
                        self.ops.push(Op::Under { points: under, tone });
                        self.ops.push(Op::Line { points: p, thick: 2.0, tone });
                    }
                }
            }
            Kind::Watch { seconds, numbers } => self.watch(s, r, seconds.holds(s), *numbers, (align, valign)),
            Kind::Space => {}
        }
    }

    /// One after another. `free` says where they lie when room is left and nothing grows into it.
    #[allow(clippy::too_many_arguments)]
    fn flow(&mut self, row: bool, k: &[(&Node, Scope)], gap: f32, r: R, free: (i32, i32), align: i32, valign: i32) {
        let along = |z: (f32, f32)| if row { z.0 } else { z.1 };
        let room = along((r[2], r[3])) - gap * k.len().saturating_sub(1) as f32;
        let mut len: Vec<f32> = k.iter().map(|(n, s)| if n.grow > 0.0 && if row { n.width } else { n.height }.is_none() { 0.0 } else { along(self.natural(n, *s, r[2])) }).collect();
        let grow: f32 = k.iter().map(|k| k.0.grow).sum();
        let used: f32 = len.iter().sum();
        let mut at = if row { r[0] } else { r[1] };
        if used > room && row {
            // Texts give way, longest first, so that short numbers stay whole.
            let soft: Vec<usize> = (0..k.len()).filter(|i| k[*i].0.width.is_none() && matches!(k[*i].0.kind, Kind::Text { .. } | Kind::Group { .. })).collect();
            let mut over = used - room;
            while over > 0.5 {
                let most = soft.iter().map(|i| len[*i]).fold(0.0, f32::max);
                let top: Vec<_> = soft.iter().filter(|i| len[**i] > most - 0.5).collect();
                let next = soft.iter().map(|i| len[*i]).filter(|l| *l <= most - 0.5).fold(0.0, f32::max);
                if top.is_empty() || most <= 0.0 {
                    break;
                }
                let cut = (most - next).min(over / top.len() as f32).max(0.1);
                top.iter().for_each(|i| len[**i] -= cut);
                over -= cut * top.len() as f32;
            }
        } else if grow > 0.0 {
            let left = (room - used).max(0.0);
            k.iter().zip(&mut len).for_each(|(k, l)| *l += left * k.0.grow / grow);
        } else {
            at = put(at, room.max(used), used, if row { free.0 } else { free.1 });
        }
        for ((n, s), l) in k.iter().zip(len) {
            let c = if row {
                let h = n.height.unwrap_or(r[3]);
                [at, put(r[1], r[3], h, valign), l.max(0.0), h]
            } else {
                let w = n.width.unwrap_or(r[2]);
                [put(r[0], r[2], w, n.align.unwrap_or(align)), at, w, l]
            };
            self.arrange(n, *s, c, align, valign);
            at += l + gap;
        }
    }

    /// The lines of a graph with what is written beside and below them; returns the room inside.
    fn grid(&mut self, s: Scope, r: R, scale: &[Template], times: &[(f32, Template)]) -> R {
        const SIZE: f32 = 10.5;
        let words: Vec<_> = scale.iter().map(|t| t.fill(s)).collect();
        let side = words.iter().map(|t| self.m.width(t, SIZE, 600)).fold(0.0, f32::max);
        let half = if words.is_empty() { 0.0 } else { line(SIZE) / 2.0 };
        // The first label stands beside the topmost line, half of it above.
        let r = [r[0], r[1] + half, (r[2] - if side > 0.0 { side.ceil() + 6.0 } else { 0.0 }).max(1.0), (r[3] - half - if times.is_empty() { half } else { line(SIZE) + 2.0 }).max(1.0)];
        let n = words.len().max(2) - 1;
        for i in if words.is_empty() { n..=n } else { 0..=n } {
            let y = (r[1] + r[3] * i as f32 / n as f32).round() - 0.5;
            self.ops.push(Op::Line { points: vec![(r[0], y), (r[0] + r[2], y)], thick: 1.0, tone: Tone::Shade(17) });
            if let Some(t) = words.get(i) {
                self.ops.push(Op::Text { s: t.clone(), r: [r[0] + r[2] + 5.0, y - half, side + 4.0, 2.0 * half], size: SIZE, weight: 600, align: -1, tone: Tone::Secondary });
            }
        }
        for (at, t) in times {
            let x = (r[0] + r[2] * at).round() + 0.5;
            self.ops.push(Op::Dashes { from: (x, r[1]), to: (x, r[1] + r[3] + 14.0), tone: Tone::Shade(20) });
            self.ops.push(Op::Text { s: t.fill(s), r: [x + 4.0, r[1] + r[3] + 2.0, 60.0, line(SIZE)], size: SIZE, weight: 600, align: -1, tone: Tone::Secondary });
        }
        r
    }

    /// Lines along the edge of the widget. The one at `now` is the strongest, the longer ago the fainter.
    fn ticks(&mut self, now: f32) {
        const IN: f32 = 7.5;
        const LONG: f32 = 6.6;
        let (w, h) = (self.size.0 / 2.0, self.size.1 / 2.0);
        let rad = ROUND - IN;
        // Distance to the rounded edge that lies `IN` inside.
        let far = |x: f32, y: f32| {
            let q = (x.abs() - (w - IN - rad), y.abs() - (h - IN - rad));
            q.0.max(0.0).hypot(q.1.max(0.0)) + q.0.max(q.1).min(0.0) - rad
        };
        // On a ray from a point on the middle line of a wide one, so that they are evenly spread.
        let flat = w - h;
        let around = TAU * h * 1.17 + 4.0 * flat;
        for i in 0..60 {
            let mut l = i as f32 / 60.0 * around;
            let round = TAU * h * 1.17 / 2.0;
            // From the middle at the top, clockwise: half the flat part, a round end, and so on.
            let (x0, turn) = 'at: {
                if l < flat {
                    break 'at (l, 0.0);
                }
                l -= flat;
                if l < round {
                    break 'at (flat, l / round / 2.0);
                }
                l -= round;
                if l < 2.0 * flat {
                    break 'at (flat - l, 0.5);
                }
                l -= 2.0 * flat;
                if l < round {
                    break 'at (-flat, 0.5 + l / round / 2.0);
                }
                (-flat + l - round, 0.0)
            };
            let d = ((turn * TAU).sin(), -(turn * TAU).cos());
            let (mut a, mut b) = (0.0, w + h);
            for _ in 0..18 {
                let m = (a + b) / 2.0;
                if far(x0 + d.0 * m, d.1 * m) < 0.0 { a = m } else { b = m }
            }
            let at = |l: f32| (w + x0 + d.0 * l, h + d.1 * l);
            let age = (now - i as f32).rem_euclid(60.0) / 60.0;
            self.ops.push(Op::Line { points: vec![at(a - 1.0), at(a - LONG)], thick: 2.0, tone: Tone::Shade((100.0 - 90.0 * age).round() as u8) });
        }
    }

    fn watch(&mut self, s: Scope, r: R, seconds: bool, numbers: bool, (align, valign): (i32, i32)) {
        let get = |k: &str| s.data["clock"][k].as_f64().unwrap_or(0.0) as f32;
        let (h, m, sec) = (get("hour"), get("minute"), get("second"));
        let d = r[2].min(r[3]);
        let (x, y, rad) = (put(r[0], r[2], d, align) + d / 2.0, put(r[1], r[3], d, valign) + d / 2.0, d / 2.0);
        let at = |turn: f32, l: f32| (x + l * (turn * TAU).sin(), y - l * (turn * TAU).cos());
        for i in 0..60 {
            let big = i % 5 == 0;
            if numbers && big || !big && d < 100.0 {
                continue;
            }
            let t = i as f32 / 60.0;
            let l = if big { 0.09 } else { 0.05 };
            self.ops.push(Op::Line { points: vec![at(t, rad * 0.98), at(t, rad * (0.98 - l))], thick: if big { d / 62.0 } else { d / 140.0 }, tone: if big { Tone::Secondary } else { Tone::Faint } });
        }
        if numbers {
            let size = d * 0.105;
            for i in 1..=12 {
                let c = at(i as f32 / 12.0, rad * 0.86);
                self.ops.push(Op::Text { s: i.to_string(), r: [c.0 - 20.0, c.1 - line(size) / 2.0, 40.0, line(size)], size, weight: 600, align: 0, tone: Tone::Primary });
            }
        }
        let reach = if numbers { 0.72 } else { 0.84 };
        // With a second hand the minute hand creeps along; without one it waits for the minute.
        let minute = (m + if seconds { sec / 60.0 } else { 0.0 }) / 60.0;
        self.ops.push(Op::Line { points: vec![(x, y), at((h % 12.0 + m / 60.0) / 12.0, rad * 0.50)], thick: d / 24.0, tone: Tone::Primary });
        self.ops.push(Op::Line { points: vec![(x, y), at(minute, rad * reach)], thick: d / 32.0, tone: Tone::Primary });
        if seconds {
            self.ops.push(Op::Line { points: vec![at(sec / 60.0 + 0.5, rad * 0.16), at(sec / 60.0, rad * 0.88)], thick: (d / 90.0).max(1.2), tone: Tone::Orange });
        }
        let (dot, tone) = (d / if seconds { 17.0 } else { 14.0 }, if seconds { Tone::Orange } else { Tone::Primary });
        self.ops.push(Op::Fill { r: [x - dot / 2.0, y - dot / 2.0, dot, dot], round: dot / 2.0, tone });
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::format::{Def, Size};
    use serde_json::json;

    /// Every letter half as wide as it is high.
    pub struct Half;
    impl Measure for Half {
        fn width(&self, s: &str, size: f32, _: i32) -> f32 {
            s.chars().count() as f32 * size / 2.0
        }
    }
    fn ops(node: &str) -> Vec<Op> {
        let d = Def::parse(&format!(r#"{{"format":1,"id":"a","name":"A","icon":"clock","sizes":{{"small":{node}}}}}"#), false).unwrap();
        let data = json!({"system": {"cpu": 0.5, "history": {"cpu": [0.0, 0.5, 1.0]}}, "weather": {"hours": [{"t": 1}, {"t": 2}, {"t": 3}]}, "clock": {"hour": 3, "minute": 0, "second": 30}});
        build(d.node(Size::Small).unwrap(), Scope { data: &data, options: &json!({}), item: None, sk: false }, (136.0, 136.0), &Half)
    }
    fn rects(o: &[Op]) -> Vec<(&str, [f32; 4])> {
        o.iter().filter_map(|o| if let Op::Text { s, r, .. } = o { Some((s.as_str(), *r)) } else { None }).collect()
    }

    #[test]
    fn rows_share_the_room() {
        // 100 dips inside; the text needs 2 * 10 / 2 + 1.
        let o = ops(r#"{"row":[{"text":"ab","size":10},{"space":true},{"text":"cd","size":10,"width":30}]}"#);
        assert_eq!(rects(&o).iter().map(|r| (r.0, r.1[0], r.1[2])).collect::<Vec<_>>(), [("ab", 18.0, 11.0), ("cd", 88.0, 30.0)]);
        let o = ops(r#"{"column":[{"text":"a","size":10}],"valign":"bottom","align":"right"}"#);
        assert_eq!(rects(&o)[0].1, [18.0, 104.0, 100.0, 14.0]);
    }
    #[test]
    fn long_texts_give_way_to_short_ones() {
        let o = ops(r#"{"row":[{"text":"a very long name of something","size":10},{"text":"12:30","size":10}],"gap":4}"#);
        let r = rects(&o);
        assert!((r[1].1[2] - 26.0).abs() < 0.01 && (r[1].1[0] + r[1].1[2] - 118.0).abs() < 0.6, "{r:?}");
    }
    #[test]
    fn repeats_and_wraps() {
        let o = ops(r#"{"row":[{"text":"{item.t}","grow":1}],"each":"weather.hours","skip":1,"take":5}"#);
        assert_eq!(rects(&o), [("2", [18.0, 0.0, 50.0, 18.0]), ("3", [68.0, 0.0, 50.0, 18.0])].map(|(s, r)| (s, [r[0], 18.0 + (100.0 - r[3]) / 2.0, r[2], r[3]])));
        let o = ops(r#"{"column":[{"text":"one two three four five six","size":10,"lines":2}]}"#);
        assert_eq!(rects(&o).iter().map(|r| r.0).collect::<Vec<_>>(), ["one two three four", "five six"]);
    }
    #[test]
    fn what_can_be_pressed() {
        let o = ops(r#"{"row":[{"text":"a","press":"steam.play:{item.t}","round":9,"grow":1}],"each":"weather.hours","take":2}"#);
        let p: Vec<_> = o.iter().filter_map(|o| if let Op::Press { act, r, .. } = o { Some((act.as_str(), r[0])) } else { None }).collect();
        assert_eq!(p, [("steam.play:1", 18.0), ("steam.play:2", 68.0)]);
    }
    #[test]
    fn shapes() {
        let o = ops(r#"{"bar":"system.cpu","thick":10}"#);
        assert!(matches!(o[1], Op::Fill { r: [_, _, w, _], .. } if w == 50.0));
        let o = ops(r#"{"graph":"system.history.cpu","max":1}"#);
        assert!(matches!(&o[2], Op::Line { points, .. } if points.len() == 3 && points[2].1 < points[0].1 && points[2].0 == 118.0));
        // Half past the minute the hand points down.
        let o = ops(r#"{"clock":true,"seconds":true}"#);
        assert!(o.iter().any(|o| matches!(o, Op::Line { points, tone: Tone::Orange, .. } if points[1].1 > 100.0)));
        assert!(ops(r#"{"text":"x","when":"system.none"}"#).len() == 1, "the outermost element is always there");
    }
}
