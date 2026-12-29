//! Slides a part in and out over a program in full screen. Windows moves the finished picture
//! itself (DirectComposition), so nothing has to be drawn while the game keeps the graphics
//! card busy. Drawing into or hooking the game is never needed.
use crate::gfx::Gfx;
use std::time::{Duration, Instant};

/// A game that had the screen for itself needs a moment until Windows puts it together with
/// other windows. That jolt is over before anything of ours moves.
const SETTLE: Duration = Duration::from_millis(90);
const OVER: f32 = 0.024;
const IN: (f32, f32) = (0.30, 0.16);
const OUT: (f32, f32) = (0.07, 0.20);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Keep,
    /// Draw the part once, completely, and show its window.
    Show,
    Hide,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
enum Stage {
    #[default]
    Away,
    /// Window on screen, picture outside of it.
    Parked(Instant),
    In(Instant),
    Here,
    Out(Instant),
}

/// Direction and distance (pixels, signed) from the place of the part to where it is out of sight.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub vertical: bool,
    pub far: f32,
}

#[derive(Default)]
pub struct Slide {
    stage: Stage,
}

impl Slide {
    /// Whether the slide and not the usual animation is in charge of the window.
    pub fn active(&self) -> bool {
        self.stage != Stage::Away
    }
    /// In sight and at rest.
    pub fn here(&self) -> bool {
        self.stage == Stage::Here
    }

    /// `ready` is a sign that the part may be called soon, see `fullscreen::Watch::ready`.
    pub fn step(&mut self, g: &Gfx, way: Way, called: bool, ready: bool, now: Instant) -> Act {
        let (next, act) = self.next(called, ready, now);
        if next != self.stage {
            match next {
                Stage::Parked(_) if act == Act::Show => g.offset(way.vertical, way.far),
                Stage::In(_) => {
                    g.glide(way.vertical, &curve_in(way.far));
                    watch_compositor(Duration::from_secs_f32(IN.0 + IN.1));
                }
                Stage::Out(_) => g.glide(way.vertical, &curve_out(way.far)),
                _ => {}
            }
            self.stage = next;
        }
        act
    }

    fn next(&self, called: bool, ready: bool, now: Instant) -> (Stage, Act) {
        let after = |s: (f32, f32)| now + Duration::from_secs_f32(s.0 + s.1);
        match self.stage {
            Stage::Away if called || ready => (Stage::Parked(now), Act::Show),
            Stage::Parked(t) if called && now - t >= SETTLE => (Stage::In(after(IN)), Act::Keep),
            Stage::Parked(_) if !called && !ready => (Stage::Away, Act::Hide),
            Stage::In(t) if now >= t => (Stage::Here, Act::Keep),
            Stage::Here if !called => (Stage::Out(after(OUT)), Act::Keep),
            Stage::Out(t) if now >= t => (Stage::Parked(now), Act::Keep),
            s => (s, Act::Keep),
        }
    }

    /// When `step` has to be called next, if something is under way.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        match self.stage {
            Stage::Parked(t) => Some((t + SETTLE).saturating_duration_since(now).max(Duration::from_millis(10))),
            Stage::In(t) | Stage::Out(t) => Some(t.saturating_duration_since(now) + Duration::from_millis(1)),
            _ => None,
        }
    }

    /// Back to the usual animation, with the picture at its place. True when it was in sight.
    pub fn end(&mut self, g: Option<&Gfx>) -> bool {
        let was = std::mem::take(&mut self.stage);
        if let Some(g) = g {
            home(g);
        }
        matches!(was, Stage::In(_) | Stage::Here)
    }
}

/// Puts the picture back at its place. A slide that ends out of sight leaves it aside, so this
/// comes before a window is shown in the usual way.
pub fn home(g: &Gfx) {
    g.offset(false, 0.0);
    g.offset(true, 0.0);
}

/// Piece of a motion: start and length in seconds, then a + bt + ct² + dt³ from its start.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub from: f32,
    pub secs: f32,
    pub k: [f32; 4],
}

/// Curve through two values with the given speeds.
fn piece(from: f32, secs: f32, a: f32, va: f32, b: f32, vb: f32) -> Piece {
    let d = b - a;
    Piece { from, secs, k: [a, va, (3.0 * d / secs - 2.0 * va - vb) / secs, (va + vb - 2.0 * d / secs) / (secs * secs)] }
}

/// Quickly in, a little too far, and softly back.
fn curve_in(far: f32) -> [Piece; 2] {
    let over = -far * OVER;
    [piece(0.0, IN.0, far, (over - far) * 3.0 / IN.0, over, 0.0), piece(IN.0, IN.1, over, 0.0, 0.0, 0.0)]
}

/// A small step the other way first, then out faster and faster.
fn curve_out(far: f32) -> [Piece; 2] {
    let back = -far * OVER;
    [piece(0.0, OUT.0, 0.0, 0.0, back, 0.0), piece(OUT.0, OUT.1, back, 0.0, far, (far - back) * 2.0 / OUT.1)]
}

/// Notes how evenly Windows itself puts the screen together meanwhile. Uneven here means that
/// no window can move smoothly, whoever draws it.
fn watch_compositor(time: Duration) {
    std::thread::spawn(move || {
        let start = Instant::now();
        let (mut last, mut n, mut worst) = (None::<Instant>, 0, 0.0f32);
        let mut first = start;
        while start.elapsed() < time {
            if unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.is_err() {
                return;
            }
            let now = Instant::now();
            match last {
                Some(t) => (n, worst) = (n + 1, worst.max((now - t).as_secs_f32() * 1000.0)),
                None => first = now,
            }
            last = Some(now);
            if n > 2000 {
                return;
            }
        }
        if let Some(t) = last.filter(|_| n > 0) {
            crate::log(&format!("slide: Windows composed {n} frames, {:.1} ms each, slowest {worst:.1} ms", (t - first).as_secs_f32() * 1000.0 / n as f32));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motion_has_no_jumps() {
        for far in [172.0f32, -62.0] {
            for (c, a, b) in [(curve_in(far), far, 0.0), (curve_out(far), 0.0, far)] {
                let at = |p: &Piece, t: f32| p.k[0] + t * (p.k[1] + t * (p.k[2] + t * p.k[3]));
                let v = |p: &Piece, t: f32| p.k[1] + t * (2.0 * p.k[2] + t * 3.0 * p.k[3]);
                assert!((at(&c[0], 0.0) - a).abs() < 0.01 && (at(&c[1], c[1].secs) - b).abs() < 0.05);
                assert!((at(&c[0], c[0].secs) - c[1].k[0]).abs() < 0.05 && v(&c[0], c[0].secs).abs() < 1.0);
                assert!((c[0].from + c[0].secs - c[1].from).abs() < 1e-6);
                // Never further out than where it starts or ends.
                for p in c {
                    assert!((0..=20).all(|i| at(&p, p.secs * i as f32 / 20.0) / far < 1.001));
                }
            }
        }
    }

    #[test]
    fn waits_for_the_game_then_slides() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let mut s = Slide::default();
        let mut go = |c, r, ms| {
            let (n, a) = s.next(c, r, at(ms));
            s.stage = n;
            (a, s.here())
        };
        assert_eq!(go(false, false, 0), (Act::Keep, false));
        // Alt goes down: the window comes out unseen, and goes when nothing follows.
        assert_eq!(go(false, true, 10), (Act::Show, false));
        assert_eq!(go(false, false, 60), (Act::Hide, false));
        assert_eq!(go(true, true, 100), (Act::Show, false));
        assert_eq!(go(true, true, 150), (Act::Keep, false));
        assert_eq!(go(true, false, 200), (Act::Keep, false));
        assert_eq!(go(true, false, 700), (Act::Keep, true));
        assert_eq!(go(false, false, 2000), (Act::Keep, false));
        assert_eq!(go(false, false, 2400), (Act::Keep, false));
        assert_eq!(go(false, false, 2410), (Act::Hide, false));
    }
}
