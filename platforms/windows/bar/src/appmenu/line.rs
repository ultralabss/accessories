//! What stands in the line at the top left: the logo, the name of the program and its titles.
use crate::{bar::LINE, controls::Feels, draw::*};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    Logo,
    Name,
    Title(usize),
    /// Holds the titles that found no room.
    More,
}
/// Place and width of everything, in dips from the left end of the line.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Line {
    pub cells: Vec<(Spot, f32, f32)>,
    pub len: f32,
}

const LOGO: f32 = 34.0;
const MORE: f32 = 28.0;
/// On both sides of a text.
const PAD: f32 = 9.0;
const END: f32 = 5.0;

/// `name` and `titles` are widths of texts, `room` is how long the line may be.
pub fn layout(name: f32, titles: &[f32], room: f32) -> Line {
    let mut l = Line { cells: vec![(Spot::Logo, END, LOGO)], len: LOGO + 2.0 * END };
    let mut add = |spot, w: f32| {
        l.cells.push((spot, l.len - END, w));
        l.len += w;
    };
    // A long name gives way before the titles do, down to a few letters.
    let rest: f32 = titles.iter().map(|t| t + 2.0 * PAD).sum();
    let free = room - LOGO - 2.0 * END;
    let most = if titles.is_empty() { free } else { (free - rest).max(free - MORE).min((free - rest).max(140.0)) };
    let n = (name + 2.0 * PAD).min(most);
    if name <= 0.0 || n < 44.0 {
        return l;
    }
    add(Spot::Name, n);
    let mut left = free - n;
    let mut need = rest;
    for (i, t) in titles.iter().enumerate() {
        let w = t + 2.0 * PAD;
        // Not without a place for the rest.
        if need > left && w + MORE > left {
            if left >= MORE {
                add(Spot::More, MORE);
            }
            break;
        }
        add(Spot::Title(i), w);
        (left, need) = (left - w, need - w);
    }
    l
}

impl Line {
    pub fn at(&self, x: f32) -> Option<Spot> {
        let last = self.cells.last()?;
        let x = x.clamp(self.cells[0].1, last.1 + last.2 - 0.1);
        self.cells.iter().find(|c| x >= c.1 && x < c.1 + c.2).map(|c| c.0)
    }
    pub fn place(&self, s: Spot) -> Option<(f32, f32)> {
        self.cells.iter().find(|c| c.0 == s).map(|c| (c.1, c.2))
    }
    /// The first title that is not in the line.
    pub fn hidden(&self) -> usize {
        self.cells.iter().filter(|c| matches!(c.0, Spot::Title(_))).count()
    }
    /// Texts and marks; `open` is the title whose menu is open. The logo stays while the program changes.
    pub fn draw(&self, i: &Ink, y: f32, x: f32, name: &str, titles: &[String], feels: &Feels<Spot>, open: Option<Spot>, c: [f32; 3], a: f32, logo: f32) {
        for (s, at, w) in &self.cells {
            let (at, w) = (x + at, *w);
            let a = if *s == Spot::Logo { logo } else { a };
            let k = if open == Some(*s) { 0.24 } else { 0.13 * feels.get(*s).hover.x };
            i.g.rrect([at + 1.0, y + 4.0, w - 2.0, LINE - 8.0], 8.0, c, k * a);
            let text = [at + PAD - 2.0, y, w - 2.0 * PAD + 4.0, LINE];
            match s {
                Spot::Logo => {
                    let (m, z, gap) = ((at + w / 2.0, y + LINE / 2.0), 6.4, 1.3);
                    for (dx, dy) in [(-z - gap / 2.0, -z - gap / 2.0), (gap / 2.0, -z - gap / 2.0), (-z - gap / 2.0, gap / 2.0), (gap / 2.0, gap / 2.0)] {
                        i.g.rrect([m.0 + dx, m.1 + dy, z, z], 1.1, c, 0.96 * a);
                    }
                }
                Spot::Name => i.g.text(name, text, 13.0, 700, 0, c, 0.98 * a),
                Spot::Title(n) => i.g.text(titles.get(*n).map_or("", |t| t), text, 12.5, 500, 0, c, 0.94 * a),
                Spot::More => i.g.text("\u{2026}", [at, y - 2.0, w, LINE], 14.0, 700, 0, c, 0.9 * a),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_give_way() {
        let t = [30.0, 30.0, 40.0, 30.0];
        let l = layout(60.0, &t, 900.0);
        assert_eq!((l.cells.len(), l.hidden()), (6, 4));
        assert_eq!(l.len, 44.0 + 78.0 + 48.0 * 3.0 + 58.0);
        // From any width on it never grows past its room, and hidden titles always have a way in.
        for room in 50..900 {
            let l = layout(200.0, &t, room as f32);
            assert!(l.len <= room as f32 + 0.01, "{room}: {}", l.len);
            let named = l.place(Spot::Name).is_some();
            assert!(!named || l.hidden() == 4 || l.place(Spot::More).is_some(), "{room}: {l:?}");
        }
        // One pixel more or less does not make a menu for a single title that would have fitted.
        assert_eq!(layout(60.0, &t, l.len).hidden(), 4);
    }

    #[test]
    fn the_whole_line_can_be_hit() {
        let l = layout(60.0, &[30.0], 900.0);
        assert_eq!((l.at(-3.0), l.at(20.0), l.at(60.0), l.at(l.len)), (Some(Spot::Logo), Some(Spot::Logo), Some(Spot::Name), Some(Spot::Title(0))));
        assert_eq!(layout(0.0, &[], 900.0).at(500.0), Some(Spot::Logo));
    }
}
