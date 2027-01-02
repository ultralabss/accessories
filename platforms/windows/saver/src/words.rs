//! Which word is sung when and where it stands. Nothing here draws, so it runs and is tested anywhere.

/// What one word looks like at the size 1, measured from where it begins on its baseline.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ink {
    pub left: f32,
    pub right: f32,
    /// Above the baseline, so mostly negative.
    pub top: f32,
    pub bottom: f32,
}
/// Where a word is put: the beginning of its baseline and its size. The middle of the line is 0, 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub size: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    /// Rows as wide as each other, so short ones are tall.
    Block,
    /// Small words, and a large one from edge to edge.
    Poster,
}

const SPACE: f32 = 0.24;
/// Between rows, as a part of the height of the picture.
const GAP: f32 = 0.022;

/// A small spread of numbers, the same for the same song every time.
pub fn mix(mut n: u64) -> u64 {
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}
pub fn seed(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// Words of a line. Scripts without spaces are cut into short pieces.
pub fn split(line: &str) -> Vec<String> {
    let mut v = vec![];
    for w in line.split_whitespace() {
        let c: Vec<char> = w.chars().collect();
        if c.len() > 4 && c.iter().filter(|c| matches!(**c as u32, 0x0E00..=0x0EFF | 0x3040..=0x30FF | 0x3400..=0x9FFF)).count() * 2 > c.len() {
            v.extend(c.chunks(4).map(|c| c.iter().collect::<String>()));
        } else if let Some(last) = v.last_mut().filter(|_| !w.chars().any(char::is_alphanumeric)) {
            // A dash on its own stays with the word before.
            last.push(' ');
            last.push_str(w);
        } else {
            v.push(w.to_string());
        }
    }
    v
}
/// Written from the right, where words next to each other would stand in the wrong order.
pub fn from_right(s: &str) -> bool {
    s.chars().any(|c| matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF))
}

/// When each word begins. Only the beginning of a line is known, so long words get more of the time to the next one.
pub fn times(words: &[String], start: f64, end: f64) -> Vec<f64> {
    let need: Vec<f64> = words.iter().map(|w| 0.13 + 0.065 * w.chars().count() as f64).collect();
    let all: f64 = need.iter().sum::<f64>().max(0.01);
    // A line sung in two seconds may be followed by ten of music.
    let k = ((end - start) * 0.86 / all).clamp(0.2, 1.7);
    let mut t = start;
    need.iter().map(|n| { let now = t; t += n * k; now }).collect()
}

fn width(row: &[Ink]) -> f32 {
    let Some(a) = row.first() else { return 0.0 };
    row.iter().map(|i| i.right + SPACE).sum::<f32>() - a.left - SPACE
}
fn rise(row: &[Ink]) -> f32 {
    -row.iter().map(|i| i.top).fold(0.0, f32::min)
}
fn fall(row: &[Ink]) -> f32 {
    row.iter().map(|i| i.bottom).fold(0.0, f32::max)
}

/// Puts rows of given sizes under each other, from x = 0, and returns the height.
fn stack(ink: &[Ink], rows: &[(usize, f32)], gap: f32, out: &mut Vec<Place>) -> f32 {
    let (mut n, mut y) = (0, 0.0);
    for (i, &(many, size)) in rows.iter().enumerate() {
        let row = &ink[n..n + many];
        // Accents may use most of the space between rows, or they would tear the rows apart, but never the letters above.
        let accent = (rise(row) - 0.72).max(0.0) * size;
        y += rise(row) * size + if i > 0 { gap - accent.min(gap * 0.6) } else { 0.0 };
        let mut x = -row[0].left * size;
        for w in row {
            out.push(Place { x, y, size });
            x += (w.right + SPACE) * size;
        }
        y += fall(row) * size;
        n += many;
    }
    y
}
/// Moves everything so that its middle is 0, 0, and makes it smaller where it would not fit.
fn centre(out: &mut [Place], (w, h): (f32, f32), (most_w, most_h): (f32, f32)) -> (f32, f32) {
    let k = (most_w / w.max(1.0)).min(most_h / h.max(1.0)).min(1.0);
    for p in out.iter_mut() {
        *p = Place { x: (p.x - w / 2.0) * k, y: (p.y - h / 2.0) * k, size: p.size * k };
    }
    (w * k, h * k)
}

/// Places for the words of a line in a picture `vw` x `vh`, and the size of it all.
pub fn place(ink: &[Ink], look: Look, one: bool, vw: f32, vh: f32) -> (Vec<Place>, (f32, f32)) {
    if ink.is_empty() {
        return (vec![], (0.0, 0.0));
    }
    match look {
        Look::Block => block(ink, one, vw, vh),
        Look::Poster => poster(ink, vw, vh).unwrap_or_else(|| block(ink, one, vw, vh)),
    }
}

/// Tries every way to break the line into rows and takes the one that fills the picture best.
fn block(ink: &[Ink], one: bool, vw: f32, vh: f32) -> (Vec<Place>, (f32, f32)) {
    let (high, gap) = (vh * 0.68, vh * GAP);
    // Long lines are tried by pairs or more of words, or there would be too many ways.
    let step = if one { 1 } else { ink.len().div_ceil(11) };
    let units: Vec<usize> = (0..ink.len()).step_by(step).map(|i| step.min(ink.len() - i)).collect();
    let ways = 1u32 << (units.len() - 1).min(20);
    let mut best: Option<(f32, f32, Vec<usize>)> = None;
    for way in if one { ways - 1..ways } else { 0..ways } {
        let mut rows = vec![units[0]];
        for (i, u) in units[1..].iter().enumerate() {
            if one || way >> i & 1 == 1 { rows.push(*u) } else { *rows.last_mut().unwrap() += u }
        }
        let (mut n, mut each) = (0, vec![]);
        for r in &rows {
            let row = &ink[n..n + r];
            each.push((1.0 / width(row).max(0.05), rise(row) + fall(row)));
            n += r;
        }
        for share in [0.30, 0.38, 0.48, 0.60, 0.74] {
            let w = vw * share;
            let h = each.iter().map(|e| e.0 * w * e.1).sum::<f32>() + gap * (rows.len() - 1) as f32;
            let (small, large) = each.iter().fold((f32::MAX, 0f32), |a, e| (a.0.min(e.0), a.1.max(e.0)));
            let k = (high / h).min(1.0);
            let bad = (h / high - 0.9).abs() * if h > high { 1.6 } else { 2.2 } + (0.055 * vh - small * w * k).max(0.0) / vh * 40.0
                - (large / small).min(3.2) * 0.16
                + share * 0.5;
            if best.as_ref().is_none_or(|b| bad < b.0) {
                best = Some((bad, w, rows.clone()));
            }
        }
    }
    let (_, w, rows) = best.unwrap();
    let mut rest = ink;
    let rows: Vec<(usize, f32)> = rows.into_iter().map(|r| { let (row, more) = rest.split_at(r); rest = more; (r, w / width(row).max(0.05)) }).collect();
    let mut out = vec![];
    let h = stack(ink, &rows, gap, &mut out);
    let all = centre(&mut out, (w, h), (vw * 0.8, high));
    (out, all)
}

fn poster(ink: &[Ink], vw: f32, vh: f32) -> Option<(Vec<Place>, (f32, f32))> {
    let (last, before) = ink.split_last()?;
    let own = width(&[*last]);
    if before.len() < 2 || !(1.1..5.5).contains(&own) {
        return None;
    }
    let tall = rise(&[*last]) + fall(&[*last]);
    let size = (vw * 0.72 / own).min(vh * 0.42 / tall);
    let (w, small) = (own * size, (size * 0.30).clamp(vh * 0.075, vh * 0.12));
    let mut rows: Vec<(usize, f32)> = vec![];
    let mut from = 0;
    for i in 0..before.len() {
        if rows.is_empty() || width(&before[from..=i]) * small > w * 0.98 {
            rows.push((0, small));
            from = i;
        }
        rows.last_mut().unwrap().0 += 1;
    }
    // On a high and narrow screen the large word would be no larger than the others.
    if rows.len() > 3 || size < small * 1.7 {
        return None;
    }
    rows.push((1, size));
    let mut out = vec![];
    let h = stack(ink, &rows, vh * GAP * 1.5, &mut out);
    let all = centre(&mut out, (w, h), (vw * 0.8, vh * 0.68));
    Some((out, all))
}

/// From where a line comes: 1, 0 is from the right, 0, -1 from above.
pub type Way = (f32, f32);
/// Where the lines lie on one large sheet, over which the view travels. Each turn is another way than the
/// last one, mostly, and never straight back, so a line never comes to lie on one that is still to be seen.
/// `middle` is where the lines stand on the screen, `floor` where the player ends, both as parts of `vh`.
pub fn route(sizes: &[(f32, f32)], seed: u64, vw: f32, vh: f32, middle: f32, floor: f32) -> Vec<((f32, f32), Way)> {
    const WAYS: [Way; 4] = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];
    let mut out: Vec<((f32, f32), Way)> = vec![];
    for (i, &(w, h)) in sizes.iter().enumerate() {
        let Some(&((x, y), last)) = out.last() else {
            out.push(((0.0, 0.0), WAYS[0]));
            continue;
        };
        let (lw, lh) = sizes[i - 1];
        let r = mix(seed.wrapping_add(i as u64 * 31));
        // The lower one of two lines is out of the player's way while the upper one is sung.
        let put = |d: Way| {
            let below = vh * (floor - middle) + if d.1 > 0.0 { h } else { lh } / 2.0;
            let up = ((h + lh) / 2.0 + vh * 0.10).max(below);
            let aside = (((r >> 20) % 100) as f32 / 100.0 - 0.5) * vw * 0.16;
            if d.1 == 0.0 { (x + d.0 * ((w + lw) / 2.0 + vw * 0.13), y) } else { (x + aside, y + d.1 * up) }
        };
        let free = |p: (f32, f32)| (i.saturating_sub(4)..i - 1).all(|n| {
            let (o, (ow, oh)) = (out[n].0, sizes[n]);
            (p.0 - o.0).abs() > (w + ow) / 2.0 + vw * 0.03 || (p.1 - o.1).abs() > (h + oh) / 2.0 + vh * 0.03
        });
        let straight = r % 5 == 0;
        let fits = |d: &Way, straight: bool| (d.0 * last.0 + d.1 * last.1 >= 0.0) && (straight || *d != last) && free(put(*d));
        // The side nothing has come from for the longest time, so that all four take turns.
        let mut turned: Vec<Way> = (0..4).map(|k| WAYS[(k + (r >> 8) as usize % 4) % 4]).collect();
        turned.sort_by_key(|d| out.iter().skip(1).rposition(|o| o.1 == *d).map_or(0, |n| n + 1));
        let way = Some(last).filter(|d| straight && fits(d, true)).or_else(|| turned.iter().copied().find(|d| fits(d, false))).unwrap_or(last);
        out.push((put(way), way));
    }
    out
}

/// From one line to the next: slow at first, then fast, a hair too far and back.
pub fn glide(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let p = t.powf(1.7);
    1.0 - (1.0 - p).powi(4) + 0.02 * (std::f32::consts::PI * ((t - 0.5) / 0.5).clamp(0.0, 1.0)).sin()
}
/// 0 to 1, soft at both ends.
pub fn soft(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How light a colour is to the eye, 0..1.
pub fn light(c: [f32; 3]) -> f32 {
    let l = c.map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
    0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2]
}
/// The colour with as much white as it needs to be at least so light.
pub fn at_least(c: [f32; 3], least: f32) -> [f32; 3] {
    (0..=20).map(|i| c.map(|v| v + (1.0 - v) * i as f32 / 20.0)).find(|c| light(*c) >= least).unwrap_or([1.0; 3])
}
/// How strong a glow in this colour may be: as blue as you like, but yellow would swallow the words.
pub fn dim(c: [f32; 3]) -> f32 {
    (0.34 / light(c).max(0.01)).sqrt().min(1.0)
}

/// A light and a second colour of a picture given as BGRA, each 0..1. Grey ones keep their faint tone,
/// no picture at all gets the violet of the night.
pub fn colours(px: &[u8]) -> ([f32; 3], [f32; 3]) {
    const PLAIN: ([f32; 3], [f32; 3]) = ([0.64, 0.64, 0.92], [0.42, 0.44, 0.72]);
    // Twelve kinds of colour around the wheel: how much there is, and its sum.
    let mut bins = [(0f32, [0f32; 3]); 12];
    for p in px.chunks_exact(4) {
        let c = [p[2], p[1], p[0]].map(|v| v as f32 / 255.0);
        let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        let d = hi - lo;
        if d < 0.08 {
            continue;
        }
        let h = if hi == c[0] { (c[1] - c[2]) / d } else if hi == c[1] { 2.0 + (c[2] - c[0]) / d } else { 4.0 + (c[0] - c[1]) / d };
        let b = &mut bins[((h * 2.0).rem_euclid(12.0) as usize).min(11)];
        let much = d * d.max(0.2) / hi.max(0.2);
        b.0 += much;
        (0..3).for_each(|i| b.1[i] += c[i] * much);
    }
    // Brings all to the same light, whatever the picture is like.
    let even = |b: (f32, [f32; 3])| {
        let c = b.1.map(|v| v / b.0);
        let hi = c[0].max(c[1]).max(c[2]).max(0.01);
        c.map(|v| (v / hi * 0.92).max(0.30))
    };
    let first = (0..12).max_by(|a, b| bins[*a].0.total_cmp(&bins[*b].0)).unwrap();
    if bins[first].0 <= px.len() as f32 / 4.0 * 0.012 {
        let n = (px.len() / 4) as f32;
        if n < 1.0 {
            return PLAIN;
        }
        let c = px.chunks_exact(4).fold([0f32; 3], |a, p| [a[0] + p[2] as f32, a[1] + p[1] as f32, a[2] + p[0] as f32]).map(|v| v / n);
        let hi = c[0].max(c[1]).max(c[2]).max(1.0);
        let c = c.map(|v| (1.0 - (1.0 - v / hi) * 2.5).max(0.55) * 0.86);
        return (c, c.map(|v| v * 0.7));
    }
    let a = even(bins[first]);
    let other = (0..12).filter(|i| { let d = (*i as i32 - first as i32).rem_euclid(12); (2..=10).contains(&d) }).max_by(|a, b| bins[*a].0.total_cmp(&bins[*b].0)).unwrap();
    let b = if bins[other].0 > bins[first].0 * 0.12 { even(bins[other]) } else { a.map(|v| v * v * 0.9) };
    (a, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ink(words: &str) -> Vec<Ink> {
        words.split(' ').map(|w| Ink { left: 0.05, right: w.len() as f32 * 0.62, top: -0.7, bottom: 0.0 }).collect()
    }
    fn words(s: &str) -> Vec<String> {
        split(s)
    }

    #[test]
    fn cuts_into_words() {
        assert_eq!(words("one - two  three"), ["one -", "two", "three"]);
        assert_eq!(words("君の名前を呼ぶ"), ["君の名前", "を呼ぶ"]);
        assert!(words("  ").is_empty() && from_right("שלום") && !from_right("Žofia"));
    }
    #[test]
    fn sung_before_the_next_line() {
        let w = words("light up every window tonight");
        let t = times(&w, 10.0, 13.0);
        assert!(t[0] == 10.0 && t.windows(2).all(|t| t[0] < t[1]) && t[4] < 13.0);
        // Long music after it does not make the words slow.
        assert!(times(&w, 10.0, 60.0)[4] < 14.0);
    }
    #[test]
    fn fits_the_picture() {
        for s in ["hey", "oh oh", "light up every window tonight", "a b c d e f g h i j k l m n o p q r s t u v w x y z and some more of them", "incomprehensibilities"] {
            for look in [Look::Block, Look::Poster] {
                for (vw, vh) in [(1920.0, 1080.0), (2580.0, 1080.0), (1080.0, 1920.0)] {
                    for one in [false, true] {
                        let i = ink(s);
                        let (p, (w, h)) = place(&i, look, one, vw, vh);
                        assert_eq!(p.len(), i.len());
                        assert!(w <= vw * 0.801 && h <= vh * 0.681 && h > 0.0, "{s} {look:?} {w} {h}");
                        for (p, i) in p.iter().zip(&i) {
                            let e = 1.0;
                            assert!(p.x + i.left * p.size >= -w / 2.0 - e && p.x + i.right * p.size <= w / 2.0 + e, "{s} {look:?}");
                            assert!(p.y + i.top * p.size >= -h / 2.0 - e && p.y <= h / 2.0 + e);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn rows_of_a_block_are_as_wide_as_each_other() {
        let i = ink("stay with me until the morning");
        let (p, (w, _)) = place(&i, Look::Block, false, 1920.0, 1080.0);
        let ends: Vec<f32> = p.iter().zip(&i).enumerate().filter(|(n, (a, _))| p.get(n + 1).is_none_or(|b| b.y != a.y)).map(|(_, (a, i))| a.x + i.right * a.size).collect();
        assert!(ends.len() > 1 && ends.iter().all(|e| (e - w / 2.0).abs() < 1.0), "{ends:?}");
    }
    #[test]
    fn accents_stay_off_the_row_above() {
        let mut i = ink("stay with me until dawn");
        i.iter_mut().for_each(|i| i.top = -0.95);
        for look in [Look::Block, Look::Poster] {
            let (p, _) = place(&i, look, false, 1920.0, 1080.0);
            for (n, a) in p.iter().enumerate() {
                assert!(p[..n].iter().zip(&i).all(|(b, w)| b.y == a.y || b.y + w.bottom * b.size < a.y + i[n].top * a.size), "{look:?}");
            }
        }
    }
    #[test]
    fn moves_a_hair_too_far() {
        let all: Vec<f32> = (0..=100).map(|i| glide(i as f32 / 100.0)).collect();
        let most = all.iter().cloned().fold(0.0, f32::max);
        assert!(all[0] == 0.0 && (all[100] - 1.0).abs() < 1e-3 && most > 1.003 && most < 1.025 && all[10] < 0.1, "{most}");
    }
    #[test]
    fn lines_come_from_all_sides_and_never_on_each_other() {
        let mut all = [0; 4];
        for seed in 0..60u64 {
            for (vw, vh) in [(1920.0, 1080.0), (1080.0, 1920.0)] {
                let sizes: Vec<_> = (0..40).map(|i| { let r = mix(seed * 100 + i); (vw * (0.3 + (r % 50) as f32 / 100.0), vh * (0.1 + (r / 50 % 58) as f32 / 100.0)) }).collect();
                let at = route(&sizes, seed, vw, vh, 0.435, 0.97);
                for (k, side) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)].into_iter().enumerate() {
                    let n = at.iter().skip(1).filter(|a| a.1 == side).count();
                    all[k] += n;
                    assert!(n >= 2, "{seed} {side:?}");
                }
                for i in 1..at.len() {
                    for n in i.saturating_sub(4)..i {
                        let (a, b) = (at[i].0, at[n].0);
                        assert!((a.0 - b.0).abs() >= (sizes[i].0 + sizes[n].0) / 2.0 || (a.1 - b.1).abs() >= (sizes[i].1 + sizes[n].1) / 2.0, "{seed} {i} {n}");
                    }
                    assert!(at[i].1 != (-at[i - 1].1 .0, -at[i - 1].1 .1) || i == 1);
                }
            }
        }
        println!("right, left, down, up: {all:?}");
    }
    #[test]
    fn words_stand_out_of_every_colour() {
        for h in 0..36 {
            let c = [0.0, 4.0, 2.0].map(|o| (((h as f32 / 6.0 + o) % 6.0 - 3.0).abs() - 1.0).clamp(0.30, 0.92));
            let behind = light(c.map(|v| 0.05 + (v - 0.05) * 0.46 * dim(c)));
            let ratio = |least| (light(at_least(c, least)) + 0.05) / (behind + 0.05);
            assert!(ratio(0.74) > 4.5, "{c:?} {}", ratio(0.74));
        }
    }
    #[test]
    fn colours_of_a_cover() {
        let red = [20u8, 30, 200, 255].repeat(50);
        let (a, _) = colours(&red);
        assert!(a[0] > 0.9 && a[1] < 0.4);
        let grey = [90u8, 90, 90, 255].repeat(50);
        let (g, _) = colours(&grey);
        assert!(g[0] == g[1] && g[1] == g[2] && g[0] > 0.8);
        let (sepia, _) = colours(&[96u8, 104, 112, 255].repeat(50));
        assert!(sepia[0] > sepia[1] && sepia[1] > sepia[2]);
        assert!(colours(&[]).0[2] > 0.9);
        let two = [red, [200u8, 60, 20, 255].repeat(20)].concat();
        let (a, b) = colours(&two);
        assert!(a[0] > a[2] && b[2] > b[0]);
    }
}
