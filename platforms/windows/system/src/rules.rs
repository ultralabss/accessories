//! What can be decided without asking Windows.

/// The steps of scaling Windows offers, in percent.
pub const SCALES: [u32; 12] = [100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500];

/// Windows counts scaling in steps from the one it recommends: the lowest, the present and the highest.
/// Returns the present scale and all possible ones.
pub fn scales(min: i32, now: i32, max: i32) -> Option<(u32, Vec<u32>)> {
    // 100 % is always the lowest, so the recommended step lies that far above it.
    let best = min.checked_neg()?;
    let at = |rel: i32| usize::try_from(best + rel).ok().filter(|i| *i < SCALES.len());
    let (now, top) = (at(now.clamp(min, max))?, at(max)?);
    Some((SCALES[now], SCALES[..=top].to_vec()))
}
/// The step for a scale, counted from the recommended one.
pub fn scale_step(min: i32, max: i32, scale: u32) -> Option<i32> {
    let rel = SCALES.iter().position(|s| *s == scale)? as i32 + min;
    (min..=max).contains(&rel).then_some(rel)
}

/// Refresh rates by resolution, the largest first. Tiny ones that only old programs use are left out.
pub fn modes(all: impl IntoIterator<Item = (u32, u32, u32)>, now: (u32, u32)) -> Vec<(u32, u32, Vec<u32>)> {
    let mut v: Vec<(u32, u32, Vec<u32>)> = vec![];
    for (w, h, hz) in all {
        if (w.max(h) < 1024 || w.min(h) < 720) && (w, h) != now {
            continue;
        }
        match v.iter_mut().find(|m| (m.0, m.1) == (w, h)) {
            Some(m) => m.2.push(hz),
            None => v.push((w, h, vec![hz])),
        }
    }
    for m in &mut v {
        m.2.sort_unstable_by(|a, b| b.cmp(a));
        m.2.dedup();
    }
    v.sort_by_key(|m| std::cmp::Reverse((m.0 as u64 * m.1 as u64, m.0)));
    v
}

/// The rate nearest to the one in use, for another resolution.
pub fn near(rates: &[u32], hz: u32) -> Option<u32> {
    rates.iter().copied().min_by_key(|r| (r.abs_diff(hz), std::cmp::Reverse(*r)))
}

/// Seconds as Windows' lists have them; 0 is never.
pub fn minutes(seconds: u32) -> u32 {
    seconds.div_ceil(60)
}

pub fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

/// The kind of a picture by its first bytes.
pub fn picture(b: &[u8]) -> Option<&'static str> {
    match b {
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [b'B', b'M', ..] => Some("image/bmp"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling() {
        // A 4K screen for which Windows recommends 150 %.
        assert_eq!(scales(-2, 0, 6), Some((150, SCALES[..=8].to_vec())));
        assert_eq!(scales(-2, -2, 6).unwrap().0, 100);
        assert_eq!(scales(0, 1, 3), Some((125, vec![100, 125, 150, 175])));
        assert_eq!(scale_step(-2, 6, 100), Some(-2));
        assert_eq!(scale_step(-2, 6, 200), Some(2));
        assert_eq!(scale_step(0, 3, 200), None);
        assert_eq!(scale_step(0, 3, 110), None);
        assert_eq!(scales(i32::MIN, 0, 0), None);
        assert_eq!(scales(0, 0, 40), None);
    }

    #[test]
    fn resolutions() {
        let m = modes([(640, 480, 60), (1920, 1080, 60), (2560, 1440, 60), (2560, 1440, 165), (2560, 1440, 60), (1080, 1920, 60)], (2560, 1440));
        assert_eq!(m, [(2560, 1440, vec![165, 60]), (1920, 1080, vec![60]), (1080, 1920, vec![60])]);
        assert_eq!(modes([(640, 480, 60)], (640, 480)).len(), 1);
        assert_eq!(near(&[165, 120, 60], 144), Some(165));
        assert_eq!(near(&[60], 165), Some(60));
        assert_eq!(near(&[], 60), None);
    }

    #[test]
    fn encodes() {
        for (a, b) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg==")] {
            assert_eq!(base64(a.as_bytes()), b);
        }
        assert_eq!((minutes(0), minutes(60), minutes(90)), (0, 1, 2));
        assert_eq!(picture(b"\xff\xd8\xff\xe0"), Some("image/jpeg"));
        assert_eq!(picture(b"<svg"), None);
    }
}
