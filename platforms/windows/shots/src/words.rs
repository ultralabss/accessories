//! Text found in a picture. No Windows here.
use crate::paint::Picture;
use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Word {
    pub t: String,
    /// Left, top, width, height.
    pub r: [f32; 4],
}
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Line {
    pub words: Vec<Word>,
}
impl Line {
    fn top(&self) -> f32 {
        self.words.iter().map(|w| w.r[1]).fold(f32::MAX, f32::min)
    }
    fn bottom(&self) -> f32 {
        self.words.iter().map(|w| w.r[1] + w.r[3]).fold(f32::MIN, f32::max)
    }
    fn left(&self) -> f32 {
        self.words.first().map_or(0.0, |w| w.r[0])
    }
}

/// The recogniser needs letters of some height and at least 40 pixels each way: a small picture is
/// drawn twice as large, one that is too large smaller. Returns also how many times.
pub fn prepare(p: &Picture, most: i32) -> (Picture, f32) {
    let long = p.w.max(p.h).max(1);
    let k = if long > most {
        most as f32 / long as f32
    } else if long * 2 <= most && long < 2200 {
        2.0
    } else {
        1.0
    };
    let mut q = if k == 1.0 { p.clone() } else { scale(p, ((p.w as f32 * k) as i32).max(1), ((p.h as f32 * k) as i32).max(1)) };
    let (w, h) = (q.w.max(40), q.h.max(40));
    if (w, h) != (q.w, q.h) {
        // The colour of the first corner around it.
        let c: [u8; 4] = q.px[..4].try_into().unwrap();
        let mut px = c.repeat((w * h) as usize);
        for y in 0..q.h {
            let n = (q.w * 4) as usize;
            px[(y * w * 4) as usize..][..n].copy_from_slice(&q.px[y as usize * n..][..n]);
        }
        q = Picture { at: q.at, w, h, px };
    }
    q.px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
    (q, k)
}
/// Between the four nearest pixels.
fn scale(p: &Picture, w: i32, h: i32) -> Picture {
    let (kx, ky) = (p.w as f32 / w as f32, p.h as f32 / h as f32);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    let near = |v: f32, n: i32| {
        let v = v.clamp(0.0, (n - 1) as f32);
        (v as usize, (v as usize + 1).min(n as usize - 1), v.fract())
    };
    for y in 0..h {
        let (y0, y1, fy) = near((y as f32 + 0.5) * ky - 0.5, p.h);
        for x in 0..w {
            let (x0, x1, fx) = near((x as f32 + 0.5) * kx - 0.5, p.w);
            let at = |x: usize, y: usize, c: usize| p.px[(y * p.w as usize + x) * 4 + c] as f32;
            for c in 0..4 {
                let (a, b) = (at(x0, y0, c) * (1.0 - fx) + at(x1, y0, c) * fx, at(x0, y1, c) * (1.0 - fx) + at(x1, y1, c) * fx);
                px.push((a * (1.0 - fy) + b * fy + 0.5) as u8);
            }
        }
    }
    Picture { at: p.at, w, h, px }
}

/// Lines from the top down, those at one height from the left; Windows gives them in blocks.
pub fn order(mut all: Vec<Line>) -> Vec<Line> {
    all.retain(|l| !l.words.is_empty());
    all.sort_by(|a, b| a.top().total_cmp(&b.top()));
    let mut out: Vec<Line> = vec![];
    while !all.is_empty() {
        let (t, b) = (all[0].top(), all[0].bottom());
        let mid = |l: &Line| (l.top() + l.bottom()) / 2.0;
        let (mut row, rest): (Vec<Line>, Vec<Line>) = all.into_iter().partition(|l| mid(l) >= t && mid(l) <= b);
        row.sort_by(|a, b| a.left().total_cmp(&b.left()));
        out.extend(row);
        all = rest;
    }
    out
}

/// What is copied: words with spaces, lines below each other, parts of one row with a space.
pub fn text(all: &[Line]) -> String {
    let mut s = String::new();
    let mut last: Option<&Line> = None;
    for l in all {
        if let Some(p) = last {
            let mid = (l.top() + l.bottom()) / 2.0;
            let same = mid >= p.top() && mid <= p.bottom() && l.left() > p.left();
            // A wide gap is an empty line in the text, too.
            let gap = l.top() - p.bottom() > (p.bottom() - p.top()) * 1.1;
            s.push_str(if same { " " } else if gap { "\n\n" } else { "\n" });
        }
        s.push_str(&l.words.iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" "));
        last = Some(l);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(x: f32, y: f32, s: &str) -> Line {
        Line { words: s.split(' ').enumerate().map(|(n, t)| Word { t: t.into(), r: [x + n as f32 * 50.0, y, 40.0, 10.0] }).collect() }
    }

    #[test]
    fn reads_in_the_order_of_the_eye() {
        let all = order(vec![line(300.0, 11.0, "12,50 €"), line(0.0, 60.0, "Ďalší odsek"), line(0.0, 10.0, "Čaj zelený"), line(0.0, 24.0, "Káva"), line(300.0, 25.0, "9 €")]);
        assert_eq!(text(&all), "Čaj zelený 12,50 €\nKáva 9 €\n\nĎalší odsek");
        assert_eq!(text(&order(vec![Line::default()])), "");
    }

    #[test]
    fn small_pictures_are_enlarged() {
        let p = Picture { at: (0, 0), w: 100, h: 12, px: vec![50; 4800] };
        let (q, k) = prepare(&p, 2600);
        assert_eq!((q.w, q.h, k, q.px.len()), (200, 40, 2.0, 200 * 40 * 4));
        assert!(q.px.chunks_exact(4).all(|c| c == [50, 50, 50, 255]));
        let p = Picture { at: (0, 0), w: 5200, h: 10, px: vec![9; 5200 * 40] };
        let (q, k) = prepare(&p, 2600);
        assert_eq!((q.w, q.h, k), (2600, 40, 0.5));
        assert_eq!(prepare(&Picture { at: (0, 0), w: 2400, h: 50, px: vec![0; 480000] }, 10000).1, 1.0);
    }
}
