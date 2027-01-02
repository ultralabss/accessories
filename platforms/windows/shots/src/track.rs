//! The sums of a video: its time, size, sound and colours. No Windows here. Times are seconds.

/// Recorded time, which stands still in a pause.
#[derive(Default, Debug)]
pub struct Clock {
    /// Where each stretch of recording began and ended, by the clock of the computer.
    runs: Vec<(f64, Option<f64>)>,
}
impl Clock {
    pub fn go(&mut self, now: f64) {
        if !self.running() {
            self.runs.push((now, None));
        }
    }
    pub fn pause(&mut self, now: f64) {
        if let Some((from, end @ None)) = self.runs.last_mut() {
            *end = Some(now.max(*from));
        }
    }
    pub fn running(&self) -> bool {
        self.runs.last().is_some_and(|r| r.1.is_none())
    }
    pub fn started(&self) -> bool {
        !self.runs.is_empty()
    }
    /// How much is recorded up to a moment.
    pub fn total(&self, now: f64) -> f64 {
        self.runs.iter().map(|(a, b)| (b.unwrap_or(f64::MAX).min(now) - a).max(0.0)).sum()
    }
    /// Where a moment is in the video; nowhere when it was in a pause.
    pub fn place(&self, t: f64) -> Option<f64> {
        self.runs.iter().any(|(a, b)| t >= *a && b.is_none_or(|b| t < b)).then(|| self.total(t))
    }
}

pub const RATE: u32 = 48_000;
/// Packets come a little early or late; only a larger difference is a real gap.
const LOOSE: i64 = RATE as i64 / 25;

/// One source of sound, two channels. Windows sends nothing while it is silent, so each packet
/// says when it belongs.
#[derive(Default)]
pub struct Track {
    /// What is not taken yet, and the place of its first frame.
    v: std::collections::VecDeque<[f32; 2]>,
    from: i64,
}
impl Track {
    /// `at` is the place of the first frame in the video.
    pub fn push(&mut self, at: f64, s: &[[f32; 2]]) {
        let end = self.from + self.v.len() as i64;
        let at = (at * RATE as f64).round() as i64;
        let mut s = s;
        if at > end + LOOSE {
            self.v.resize((at - self.from) as usize, [0.0; 2]);
        } else if at < end - LOOSE {
            s = &s[s.len().min((end - at) as usize)..];
        }
        self.v.extend(s);
    }
    /// Adds everything before `to` to `out`, which begins where the last one ended.
    fn mix(&mut self, to: i64, out: &mut [[f32; 2]]) {
        let n = self.v.len().min(out.len());
        for (o, s) in out.iter_mut().zip(self.v.drain(..n)) {
            (0..2).for_each(|k| o[k] += s[k]);
        }
        self.from = to;
    }
}
/// The sound of all sources up to a place in the video, as 16 bit numbers.
pub struct Mixer {
    pub tracks: Vec<Track>,
    at: i64,
}
impl Mixer {
    pub fn new(n: usize) -> Mixer {
        Mixer { tracks: (0..n).map(|_| Track::default()).collect(), at: 0 }
    }
    /// The first frame and the samples of both channels.
    pub fn take(&mut self, until: f64) -> (i64, Vec<i16>) {
        let (at, to) = (self.at, (until * RATE as f64) as i64);
        if to <= at {
            return (at, vec![]);
        }
        let mut out = vec![[0f32; 2]; (to - at) as usize];
        self.tracks.iter_mut().for_each(|t| t.mix(to, &mut out));
        self.at = to;
        (at, out.iter().flatten().map(|v| (soft(*v) * 32767.0) as i16).collect())
    }
}
/// Two loud sources together bend instead of crackling.
fn soft(v: f32) -> f32 {
    let a = v.abs();
    if a <= 0.8 { v } else { v.signum() * (0.8 + 0.2 * ((a - 0.8) / 0.2).tanh()) }
}

/// The size of the video: even, not larger than graphics cards encode and not too small for them.
pub fn fit(w: i32, h: i32) -> (u32, u32) {
    let (a, b) = (w.max(1) as f64, h.max(1) as f64);
    let less = (4096.0 / a.max(b)).min((4096.0 * 2304.0 / (a * b)).sqrt());
    let more = (160.0 / a.min(b)).min(less).max(1.0);
    let k = if less < 1.0 { less } else { more };
    // Halves of a pixel would blur the letters, so an odd edge loses one.
    let even = |v: f64| ((v * k + 0.001) as u32 & !1).max(64);
    (even(a), even(b))
}
/// Where a picture lies in the video, in its middle with the same proportions: left, top, right, bottom.
pub fn inside(w: i32, h: i32, (vw, vh): (u32, u32)) -> [i32; 4] {
    let (vw, vh) = (vw as i32, vh as i32);
    // What lost only the odd pixel is not scaled.
    if (0..2).contains(&(w - vw)) && (0..2).contains(&(h - vh)) {
        return [0, 0, vw, vh];
    }
    let k = (vw as f64 / w.max(1) as f64).min(vh as f64 / h.max(1) as f64);
    let (a, b) = (((w as f64 * k).round() as i32).clamp(2, vw) & !1, ((h as f64 * k).round() as i32).clamp(2, vh) & !1);
    let (x, y) = ((vw - a) / 2 & !1, (vh - b) / 2 & !1);
    [x, y, x + a, y + b]
}
/// Bits in a second; letters on a screen need more than a film.
pub fn bits((w, h): (u32, u32), fps: u32) -> u32 {
    (w as f64 * h as f64 * fps as f64 * 0.1).clamp(3e6, 50e6) as u32
}
/// `3:07`, `1:02:45`
pub fn time(s: f64) -> String {
    let s = s as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// A part of a BGRA picture into the brightness and colours of a video, by the processor; used where
/// the graphics card cannot do it. `part` is left, top, right, bottom in the picture `w` wide.
pub fn nv12(px: &[u8], w: i32, part: [i32; 4], out: &mut [u8], (vw, vh): (u32, u32)) {
    let (vw, vh) = (vw as usize, vh as usize);
    let (luma, chroma) = out.split_at_mut(vw * vh);
    luma.fill(16);
    chroma.fill(128);
    let (pw, ph) = (part[2] - part[0], part[3] - part[1]);
    let r = inside(pw, ph, (vw as u32, vh as u32));
    let (rw, rh) = (r[2] - r[0], r[3] - r[1]);
    let same = (0..2).contains(&(pw - rw)) && (0..2).contains(&(ph - rh));
    // Which pixel of the picture each column and row shows.
    let of = |n: i32, size: i32, from: i32| (0..n).map(|i| (from + if same { i } else { ((i as i64 * 2 + 1) * size as i64 / (n as i64 * 2)) as i32 }) as usize).collect::<Vec<_>>();
    let (xs, ys) = (of(rw, pw, part[0]), of(rh, ph, part[1]));
    let at = |x: usize, y: usize| {
        let i = (ys[y] * w as usize + xs[x]) * 4;
        [px[i + 2] as i32, px[i + 1] as i32, px[i] as i32]
    };
    let (l, t) = (r[0] as usize, r[1] as usize);
    for y in 0..rh as usize {
        let row = &mut luma[(t + y) * vw + l..][..rw as usize];
        for (x, o) in row.iter_mut().enumerate() {
            let [r, g, b] = at(x, y);
            *o = (16 + ((11966 * r + 40254 * g + 4064 * b + 32768) >> 16)) as u8;
        }
    }
    for y in (0..rh as usize).step_by(2) {
        let row = &mut chroma[(t + y) / 2 * vw + l..][..rw as usize];
        for (x, o) in row.chunks_exact_mut(2).enumerate() {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| at(x * 2 + a, y + b));
            let [r, g, b] = std::array::from_fn(|k| four.iter().map(|p| p[k]).sum::<i32>());
            o[0] = (128 + ((-6596 * r - 22189 * g + 28784 * b + 131072) >> 18)) as u8;
            o[1] = (128 + ((28784 * r - 26145 * g - 2639 * b + 131072) >> 18)) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_is_cut_out() {
        let mut c = Clock::default();
        assert!(!c.started() && c.total(5.0) == 0.0 && c.place(1.0).is_none());
        c.go(10.0);
        c.go(11.0);
        assert_eq!((c.total(12.5), c.place(12.5), c.place(9.0)), (2.5, Some(2.5), None));
        c.pause(13.0);
        c.pause(14.0);
        assert!(!c.running() && c.started());
        assert_eq!((c.total(20.0), c.place(15.0), c.place(12.0)), (3.0, None, Some(2.0)));
        c.go(20.0);
        assert_eq!((c.total(21.0), c.place(21.0)), (4.0, Some(4.0)));
    }

    #[test]
    fn sound_lands_where_it_belongs() {
        let mut m = Mixer::new(2);
        let s = |v: f32, n: usize| vec![[v, -v]; n];
        // Ten milliseconds, a little late the second time; then silence, which sends nothing.
        m.tracks[0].push(0.0, &s(0.5, 480));
        m.tracks[0].push(0.012, &s(0.5, 480));
        m.tracks[0].push(0.5, &s(0.25, 480));
        m.tracks[1].push(0.5, &s(0.25, 480));
        let (at, v) = m.take(0.1);
        assert_eq!((at, v.len()), (0, 9600));
        assert!(v[0] == 16383 && v[1] == -16383 && v[959 * 2] == 16383 && v[960 * 2] == 0);
        let (at, v) = m.take(1.0);
        assert_eq!((at, v.len()), (4800, 86400));
        let k = (24000 - 4800) * 2;
        assert!(v[k - 2] == 0 && v[k] == 16383 && v[k + 960] == 0);
        assert!(m.take(0.9).1.is_empty());
        // What comes after its time is over is left out, and the next one is in its place.
        m.tracks[0].push(0.9, &s(0.5, 480));
        m.tracks[0].push(1.0, &s(0.5, 480));
        let v = m.take(1.02).1;
        assert!(v[0] == 16383 && v[479 * 2] == 16383 && v[481 * 2] == 0);
    }

    #[test]
    fn loud_sounds_do_not_overflow() {
        assert_eq!(soft(-0.5), -0.5);
        assert!(soft(2.0) <= 1.0 && soft(2.0) > 0.99 && soft(-9.0) >= -1.0);
    }

    #[test]
    fn sizes_a_card_can_encode() {
        assert_eq!(fit(1920, 1080), (1920, 1080));
        assert_eq!(fit(1921, 1081), (1920, 1080));
        assert_eq!(fit(5120, 1440), (4096, 1152));
        assert_eq!(fit(2160, 3840), (2160, 3840));
        assert_eq!(fit(40, 30), (212, 160));
        let (w, h) = fit(5, 1000);
        assert!(w >= 64 && h <= 4096, "{w} {h}");
        for (w, h) in [(7680, 4320), (3, 3), (10000, 20), (801, 333)] {
            let (a, b) = fit(w, h);
            assert!(a % 2 == 0 && b % 2 == 0 && a <= 4096 && b <= 4096 && a * b <= 4096 * 2304 + 8192, "{w} {h}: {a} {b}");
        }
    }

    #[test]
    fn lies_in_the_middle() {
        assert_eq!(inside(1921, 1081, (1920, 1080)), [0, 0, 1920, 1080]);
        assert_eq!(inside(400, 400, (800, 400)), [200, 0, 600, 400]);
        assert_eq!(inside(1600, 400, (800, 400)), [0, 100, 800, 300]);
    }

    #[test]
    fn reads_times() {
        assert_eq!((time(0.9), time(187.0), time(3765.2)), ("0:00".into(), "3:07".into(), "1:02:45".into()));
        assert_eq!(bits((1920, 1080), 60), 12_441_600);
    }

    #[test]
    fn colours_of_a_video() {
        // White, black, red and blue in 2 x 2 blocks, with a column before them that is left out.
        let mut px = vec![];
        for y in 0..4 {
            px.extend([1, 2, 3, 0]);
            for x in 0..4 {
                px.extend(match (x / 2, y / 2) {
                    (0, 0) => [255, 255, 255, 0],
                    (1, 0) => [0, 0, 0, 0],
                    (0, 1) => [0, 0, 255, 0],
                    _ => [255u8, 0, 0, 0],
                });
            }
        }
        let mut out = vec![0; 24];
        nv12(&px, 5, [1, 0, 5, 4], &mut out, (4, 4));
        assert_eq!(out[..4], [235, 235, 16, 16]);
        assert_eq!(out[8..12], [63, 63, 32, 32]);
        assert_eq!(out[16..], [128, 128, 128, 128, 102, 240, 240, 118]);
        // Twice as large, and with black on both sides.
        let mut out = vec![0; 16 * 8 * 3 / 2];
        nv12(&px, 5, [1, 0, 5, 4], &mut out, (16, 8));
        assert_eq!(out[..16], [16, 16, 16, 16, 235, 235, 235, 235, 16, 16, 16, 16, 16, 16, 16, 16]);
    }
}
