//! Splits a long recording at pauses, so that most of it is already text when the user stops.

pub const RATE: usize = 16_000;
/// Shorter pieces lose context and words get worse; much longer ones only cost memory.
const LEAST: usize = 12 * RATE;
const GOOD: usize = 20 * RATE;
const MOST: usize = 32 * RATE;
const FRAME: usize = RATE / 50;
/// A pause between sentences, in frames.
const PAUSE: usize = 16;

fn level(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// Where to cut what was not recognised yet; `None` while it is better to wait.
pub fn at(x: &[f32]) -> Option<usize> {
    if x.len() < GOOD {
        return None;
    }
    let x = &x[..x.len().min(MOST)];
    let l: Vec<f32> = x.chunks_exact(FRAME).map(level).collect();
    let from = LEAST / FRAME;
    // The latest of the quietest places.
    let mean = |i: usize| l[i..i + PAUSE].iter().sum::<f32>() / PAUSE as f32;
    let (i, quiet) = (from..=l.len() - PAUSE).map(|i| (i, mean(i))).fold((from, f32::MAX), |a, b| if b.1 <= a.1 { b } else { a });
    let speech = l.iter().sum::<f32>() / l.len() as f32;
    (quiet < speech * 0.25 || x.len() >= MOST).then_some((i + PAUSE / 2) * FRAME)
}

#[derive(PartialEq, Debug)]
pub enum Heard {
    /// Not a single sound: the microphone is muted or not allowed.
    Dead,
    Quiet,
    Speech,
}
pub fn heard(x: &[f32]) -> Heard {
    let top = x.chunks(FRAME).map(level).fold(0.0, f32::max);
    if top < 1e-5 {
        Heard::Dead
    } else if top < 1.5e-3 {
        Heard::Quiet
    } else {
        Heard::Speech
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speech(secs: f32) -> Vec<f32> {
        (0..(secs * RATE as f32) as usize).map(|i| (i as f32 * 0.3).sin() * 0.2).collect()
    }

    #[test]
    fn waits_for_a_pause() {
        assert_eq!(at(&speech(10.0)), None);
        assert_eq!(at(&speech(25.0)), None);
        let mut x = speech(15.0);
        x.extend(vec![0.001; RATE / 2]);
        x.extend(speech(8.0));
        let c = at(&x).unwrap() as f32 / RATE as f32;
        assert!((15.0..15.5).contains(&c), "{c}");
    }
    #[test]
    fn without_a_pause_it_cuts_in_the_end() {
        let c = at(&speech(33.0)).unwrap();
        assert!(c >= LEAST && c <= 33 * RATE);
    }
    #[test]
    fn tells_silence_from_speech() {
        assert_eq!(heard(&[]), Heard::Dead);
        assert_eq!(heard(&vec![0.0; 9000]), Heard::Dead);
        assert_eq!(heard(&vec![0.0005; 9000]), Heard::Quiet);
        assert_eq!(heard(&speech(0.5)), Heard::Speech);
    }
}
