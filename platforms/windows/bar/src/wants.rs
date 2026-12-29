//! What the user has switched, until Windows has done it. The last choice shows at once; Windows
//! is asked only when the clicking pauses, for one thing at a time, and only if anything is left
//! to change.
use crate::status::{Cmd, Status};
use std::time::{Duration, Instant};

const PAUSE: Duration = Duration::from_millis(300);
/// How long Windows may still report the old state after it has done a change.
const LAG: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    Wifi,
    Bluetooth,
    Mic,
    Dark,
    Airplane,
    Hotspot,
}
use What::*;
impl What {
    fn get(self, s: &Status) -> Option<bool> {
        match self {
            Wifi => s.wifi,
            Bluetooth => s.bluetooth,
            Mic => s.mic_muted,
            Dark => Some(s.dark),
            Airplane => s.airplane,
            Hotspot => s.hotspot,
        }
    }
    fn set(self, s: &mut Status, on: bool) {
        match self {
            Wifi => s.wifi = Some(on),
            Bluetooth => s.bluetooth = Some(on),
            Mic => s.mic_muted = Some(on),
            Dark => s.dark = on,
            Airplane => s.airplane = Some(on),
            Hotspot => s.hotspot = Some(on),
        }
    }
    fn cmd(self, on: bool) -> Cmd {
        match self {
            Wifi => Cmd::Wifi(on),
            Bluetooth => Cmd::Bluetooth(on),
            Mic => Cmd::MicMute(on),
            Dark => Cmd::Dark(on),
            Airplane => Cmd::Airplane(on),
            Hotspot => Cmd::Hotspot(on),
        }
    }
}

struct Want {
    what: What,
    on: bool,
    /// How it is once everything asked for is done.
    base: bool,
    clicked: Instant,
    done: Option<Instant>,
}
#[derive(Default)]
pub struct Wants {
    list: Vec<Want>,
    /// How many changes were asked for, and the one under way.
    asked: u32,
    under_way: Option<What>,
}

impl Wants {
    /// Switches `what` to the other side of what `s` shows; false if there is no such thing.
    pub fn flip(&mut self, what: What, s: &mut Status, now: Instant) -> bool {
        let Some(old) = what.get(s) else { return false };
        what.set(s, !old);
        match self.list.iter_mut().find(|w| w.what == what) {
            Some(w) => (w.on, w.clicked) = (!old, now),
            None => self.list.push(Want { what, on: !old, base: old, clicked: now, done: None }),
        }
        true
    }

    /// Puts the choices over `s`, which is how Windows says it is.
    pub fn cover(&mut self, s: &mut Status, now: Instant) {
        if s.done == self.asked {
            if let Some(w) = self.under_way.take() {
                self.list.iter_mut().filter(|x| x.what == w).for_each(|x| x.done = Some(now));
            }
        }
        let busy = self.under_way;
        self.list.retain(|w| w.on != w.base || busy == Some(w.what) || w.what.get(s).is_some_and(|x| x != w.on) && w.done.is_some_and(|t| now - t < LAG));
        for w in &self.list {
            if w.what.get(s).is_some() {
                w.what.set(s, w.on);
            }
        }
    }

    /// The next change to ask for, if it is time.
    pub fn step(&mut self, now: Instant) -> Option<Cmd> {
        if self.under_way.is_some() {
            return None;
        }
        let w = self.list.iter_mut().find(|w| w.on != w.base && now - w.clicked >= PAUSE)?;
        (w.base, w.done) = (w.on, None);
        self.under_way = Some(w.what);
        self.asked = self.asked.wrapping_add(1);
        Some(w.what.cmd(w.on))
    }

    /// Whether the picture has to be made anew, as Windows did not do what was asked for.
    pub fn late(&self, now: Instant) -> bool {
        self.under_way.is_none() && self.list.iter().any(|w| w.on == w.base && w.done.is_none_or(|t| now - t >= LAG))
    }
    /// Time until `step` or `late` has something to say.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        if self.under_way.is_some() {
            return None;
        }
        let at = |w: &Want| if w.on != w.base { w.clicked + PAUSE } else { w.done.map_or(now, |t| t + LAG) };
        self.list.iter().map(|w| at(w).saturating_duration_since(now) + Duration::from_millis(1)).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows with a Bluetooth radio that takes its time.
    fn windows(on: bool) -> Status {
        Status { bluetooth: Some(on), ..Default::default() }
    }
    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn only_the_last_of_many_clicks_counts() {
        let (mut w, t) = (Wants::default(), Instant::now());
        let (mut real, mut shown) = (windows(false), windows(false));
        for n in 0..7 {
            assert!(w.flip(Bluetooth, &mut shown, t + ms(n * 100)));
            assert_eq!(shown.bluetooth, Some(n % 2 == 0));
            assert!(w.step(t + ms(n * 100 + 50)).is_none());
        }
        assert!(matches!(w.step(t + ms(900)), Some(Cmd::Bluetooth(true))));
        // Clicked again while Windows is at it: nothing more until it is done.
        w.flip(Bluetooth, &mut shown, t + ms(1000));
        assert!(w.step(t + ms(2000)).is_none() && w.wait(t + ms(2000)).is_none());
        shown = real.clone();
        w.cover(&mut shown, t + ms(2100));
        assert_eq!(shown.bluetooth, Some(false));
        (real.bluetooth, real.done) = (Some(true), 1);
        shown = real.clone();
        w.cover(&mut shown, t + ms(2200));
        assert_eq!(shown.bluetooth, Some(false));
        assert!(matches!(w.step(t + ms(2200)), Some(Cmd::Bluetooth(false))));
        (real.bluetooth, real.done) = (Some(false), 2);
        w.cover(&mut real, t + ms(3000));
        assert!(w.list.is_empty() && w.wait(t + ms(3000)).is_none());
    }

    #[test]
    fn there_and_back_asks_for_nothing() {
        let (mut w, t, mut s) = (Wants::default(), Instant::now(), windows(true));
        w.flip(Bluetooth, &mut s, t);
        w.flip(Bluetooth, &mut s, t + ms(100));
        assert!(w.step(t + ms(900)).is_none() && w.late(t + ms(900)));
        w.cover(&mut s, t + ms(900));
        assert!(w.list.is_empty() && s.bluetooth == Some(true));
        assert!(!w.flip(Wifi, &mut s, t));
    }

    #[test]
    fn an_old_report_does_not_flicker_but_a_refusal_shows() {
        let (mut w, t, mut s) = (Wants::default(), Instant::now(), windows(false));
        w.flip(Bluetooth, &mut s, t);
        assert!(w.step(t + ms(300)).is_some());
        let refused = Status { done: 1, ..windows(false) };
        s = refused.clone();
        w.cover(&mut s, t + ms(500));
        assert_eq!((s.bluetooth, w.late(t + ms(600))), (Some(true), false));
        assert!(w.late(t + ms(4600)));
        s = refused;
        w.cover(&mut s, t + ms(4600));
        assert_eq!(s.bluetooth, Some(false));
    }
}
