//! The bubble above the dock: it listens, writes, or says what went wrong.
use crate::{draw::*, lucide, surface::Shape};

pub const H: f32 = 46.0;
/// The widest it can get.
pub const W: f32 = 420.0;
/// Room for the shadow and for the bounce.
pub const MARGIN: f32 = 30.0;
const PAD: f32 = 8.0;
const SIGN: f32 = 30.0;
/// How many moments of loudness are shown, newest on the right.
pub const BARS: usize = 21;
const STEP: f32 = 6.0;

#[derive(Clone, PartialEq, Debug)]
pub enum Stage {
    Listen,
    Write,
    /// A short message, with a sign of trouble where `true`.
    Say(String, bool),
}

/// Text beside the sign; while it listens the voice is shown instead.
fn words(s: &Stage, sk: bool) -> &str {
    match s {
        Stage::Listen => "",
        Stage::Write => if sk { "Píšem…" } else { "Writing…" },
        Stage::Say(t, _) => t,
    }
}
pub fn width(i: &Ink, s: &Stage, sk: bool) -> f32 {
    match s {
        Stage::Listen => PAD + SIGN + 12.0 + BARS as f32 * STEP + 14.0,
        _ => (PAD + SIGN + 11.0 + i.g.text_width(words(s, sk), 13.5, 560).ceil() + 20.0).min(W),
    }
}

pub fn shape(k: f32, w: f32, alpha: f32) -> Shape {
    let (sw, sh) = (w * k, H * k);
    Shape { rect: [MARGIN + (W - sw) / 2.0, MARGIN + (H - sh) / 2.0, sw, sh], r: H / 2.0 * k, attached: false, alpha, tint: 0.0 }
}

/// `voice` holds the loudness from 0 to 1, `time` seconds, `a` how visible the contents are.
#[allow(clippy::too_many_arguments)]
pub fn draw(i: &Ink, s: &Stage, sk: bool, light: f32, w: f32, voice: &[f32; BARS], time: f32, a: f32) {
    let c = [1.0 - light; 3];
    let x = MARGIN + (W - w) / 2.0;
    let mid = MARGIN + H / 2.0;
    let sign = [x + PAD, mid - SIGN / 2.0, SIGN, SIGN];
    let at = (x + PAD + SIGN / 2.0, mid);
    let left = x + PAD + SIGN;
    match s {
        Stage::Listen => {
            let now = voice[BARS - 1];
            let grow = 3.5 * now;
            i.g.rrect([sign[0] - grow, sign[1] - grow, SIGN + 2.0 * grow, SIGN + 2.0 * grow], SIGN / 2.0 + grow, active(), 0.28 * a);
            i.g.rrect(sign, SIGN / 2.0, active(), a);
            i.icon(lucide::MIC, at, 16.0, 1.6, on_active(), a);
            for (n, v) in voice.iter().enumerate() {
                let h = 3.0 + 21.0 * v;
                let edge = ((n as f32 + 1.0) / 5.0).min(1.0);
                i.g.rrect([left + 12.0 + n as f32 * STEP, mid - h / 2.0, 3.0, h], 1.5, c, (0.35 + 0.6 * v) * edge * a);
            }
        }
        Stage::Write => {
            i.g.rrect(sign, SIGN / 2.0, c, 0.12 * a);
            for n in 0..3 {
                let up = ((time * 5.0 - n as f32 * 0.75).sin().max(0.0)).powi(2);
                i.g.rrect([at.0 - 9.5 + n as f32 * 7.5, mid - 2.0 - 3.0 * up, 4.0, 4.0], 2.0, c, (0.55 + 0.4 * up) * a);
            }
        }
        Stage::Say(_, bad) => {
            i.g.rrect(sign, SIGN / 2.0, c, 0.12 * a);
            i.icon(if *bad { lucide::MIC_OFF } else { lucide::MIC }, at, 16.0, 1.6, c, 0.95 * a);
        }
    }
    let t = words(s, sk);
    if !t.is_empty() {
        i.g.text(t, [left + 11.0, mid - 10.0, w, 20.0], 13.5, 560, -1, c, 0.95 * a);
    }
}

/// Loudness as the ear takes it, for the bars.
pub fn seen(level: f32) -> f32 {
    ((20.0 * level.max(1e-6).log10() + 52.0) / 38.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn silence_is_flat_and_speech_is_seen() {
        assert_eq!(super::seen(0.0), 0.0);
        assert!(super::seen(0.05) > 0.5 && super::seen(1.0) == 1.0);
    }
}
