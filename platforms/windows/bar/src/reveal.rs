//! Resting on one of the previews shows that window where it belongs, large, with everything
//! else out of focus behind it. Nothing is moved, raised or restored before the click: what is
//! seen is a live picture of the window (a DWM thumbnail) over a softened still of the screen.
//!
//! All windows of this belong to a thread that lives as long as something is shown.
use crate::{
    fly,
    still::{self, Still},
};
use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    time::{Duration, Instant},
};
use windows::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

/// Rest on a preview until its window shows, and on the next one while another is shown.
const REST: Duration = Duration::from_millis(650);
const NEXT: Duration = Duration::from_millis(110);
/// Without a preview under the pointer for this long it ends.
const LEAVE: Duration = Duration::from_millis(140);
const IN: f32 = 0.24;
const OUT: f32 = 0.20;
/// How much of the light is left behind the window.
const LIGHT: f32 = 0.72;

enum Say {
    /// The window and what of ours lies on the screen.
    Show(isize, Vec<RECT>),
    /// `true`: it was clicked and is coming to the front, so wait for it.
    Hide(bool),
}

#[derive(Default)]
pub struct Reveal {
    tx: Option<Sender<Say>>,
    now: Option<isize>,
    rest: Option<(isize, Instant)>,
    left: Option<Instant>,
}
impl Reveal {
    /// `over`: the window whose preview is under the pointer. Returns when to come again.
    pub fn step(&mut self, over: Option<isize>, now: Instant, reduced: bool, ours: impl FnOnce() -> Vec<RECT>) -> Option<Duration> {
        let (due, wait) = self.decide(over, now);
        match due {
            Some(Some(h)) => self.show(h, ours(), reduced),
            Some(None) => self.end(false),
            None => {}
        }
        wait
    }
    /// What is to be shown from now on, if that changes.
    fn decide(&mut self, over: Option<isize>, now: Instant) -> (Option<Option<isize>>, Option<Duration>) {
        let Some(h) = over else {
            self.rest = None;
            if self.now.is_none() {
                return (None, None);
            }
            let gone = now - *self.left.get_or_insert(now);
            return if gone >= LEAVE { (Some(None), None) } else { (None, Some(LEAVE - gone)) };
        };
        self.left = None;
        if self.now == Some(h) {
            self.rest = None;
            return (None, None);
        }
        if self.rest.is_none_or(|r| r.0 != h) {
            self.rest = Some((h, now));
        }
        let (need, had) = (if self.now.is_some() { NEXT } else { REST }, now - self.rest.map_or(now, |r| r.1));
        if had < need {
            return (None, Some(need - had));
        }
        (self.now, self.rest) = (Some(h), None);
        (Some(Some(h)), None)
    }
    fn show(&mut self, h: isize, ours: Vec<RECT>, reduced: bool) {
        let say = Say::Show(h, ours);
        let left = match &self.tx {
            Some(tx) => tx.send(say).err().map(|e| e.0),
            None => Some(say),
        };
        if let Some(say) = left {
            let (tx, rx) = mpsc::channel();
            let _ = tx.send(say);
            std::thread::spawn(move || work(rx, reduced));
            self.tx = Some(tx);
        }
    }
    /// Back to how it was. `chosen`: the window was clicked and comes to the front by itself.
    pub fn end(&mut self, chosen: bool) {
        (self.rest, self.left) = (None, None);
        if self.now.take().is_some() {
            if let Some(tx) = &self.tx {
                let _ = tx.send(Say::Hide(chosen));
            }
        }
    }
}

enum What {
    /// All of a monitor out of focus.
    Blur(Still),
    Window(isize, fly::Picture),
}
struct Layer {
    what: What,
    monitor: isize,
    /// How far it is on its way in, straight in time.
    at: f32,
    there: bool,
}
impl Layer {
    fn paint(&mut self) {
        // Gently at both ends.
        let v = self.at * self.at * (3.0 - 2.0 * self.at);
        match &mut self.what {
            What::Blur(s) => s.strength(v),
            // Comes a little closer.
            What::Window(_, p) => p.put((1.0 - v) * 0.35, v),
        }
    }
}

fn monitor(h: isize) -> (isize, RECT) {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        // For a minimized window this is the one it comes back to.
        let m = MonitorFromWindow(HWND(h as _), MONITOR_DEFAULTTONEAREST);
        let _ = GetMonitorInfoW(m, &mut mi);
        (m.0 as isize, mi.rcMonitor)
    }
}

fn add(list: &mut Vec<Layer>, h: isize, ours: &[RECT]) -> windows::core::Result<()> {
    let (id, mut m) = monitor(h);
    // Not quite the whole monitor, or Windows may take it for a program in full screen.
    m.bottom -= 1;
    list.iter_mut().for_each(|l| l.there = l.monitor == id && matches!(l.what, What::Blur(_)));
    if let Some(l) = list.iter_mut().find(|l| matches!(l.what, What::Window(w, _) if w == h)) {
        l.there = true;
        return Ok(());
    }
    // The window first, so that there is no blur without one.
    let picture = fly::Picture::new(h, m)?;
    let under = fly::lowest();
    if !list.iter().any(|l| l.there) {
        let holes: Vec<RECT> = ours.iter().map(|r| RECT { left: r.left - m.left - 12, top: r.top - m.top - 12, right: r.right - m.left + 12, bottom: r.bottom - m.top + 12 }).collect();
        let (w, h) = ((m.right - m.left) as usize, (m.bottom - m.top) as usize);
        let still = Still::new(m, &still::soften(&still::grab(m)?, w, h, &holes, LIGHT), still::SEEN)?;
        still.show(under);
        list.push(Layer { what: What::Blur(still), monitor: id, at: 0.0, there: true });
    }
    picture.show(under);
    list.push(Layer { what: What::Window(h, picture), monitor: id, at: 0.0, there: true });
    Ok(())
}

fn work(rx: Receiver<Say>, reduced: bool) {
    let mut list: Vec<Layer> = vec![];
    let mut hold: Option<Instant> = None;
    let mut last = Instant::now();
    loop {
        let moving = hold.is_some() || list.iter().any(|l| l.at != l.there as u8 as f32);
        // At rest it only looks after its windows now and then.
        let said = match if moving { rx.try_recv().map_err(|e| e == mpsc::TryRecvError::Disconnected) } else { rx.recv_timeout(Duration::from_millis(50)).map_err(|e| e == RecvTimeoutError::Disconnected) } {
            Ok(s) => Some(s),
            Err(true) => Some(Say::Hide(false)),
            Err(false) => None,
        };
        match said {
            Some(Say::Show(h, ours)) => {
                hold = None;
                if let Err(e) = add(&mut list, h, &ours) {
                    crate::log(&format!("the window behind a preview cannot be shown: {e}"));
                    list.iter_mut().for_each(|l| l.there = false);
                }
                // Making them took a while, which is no part of the movement.
                last = Instant::now();
            }
            // Time for the window to come to the front and paint behind its picture.
            Some(Say::Hide(true)) => hold = Some(Instant::now() + Duration::from_millis(260)),
            Some(Say::Hide(false)) if hold.is_none() => list.iter_mut().for_each(|l| l.there = false),
            _ => {}
        }
        if hold.is_some_and(|t| Instant::now() >= t) {
            hold = None;
            list.iter_mut().for_each(|l| l.there = false);
        }
        still::pump();
        // A window that was closed meanwhile leaves nothing to look at.
        if list.iter().any(|l| l.there && matches!(l.what, What::Window(h, _) if !unsafe { IsWindow(Some(HWND(h as _))) }.as_bool())) {
            list.iter_mut().for_each(|l| l.there = false);
        }
        let dt = last.elapsed().as_secs_f32();
        last = Instant::now();
        for l in list.iter_mut().filter(|l| l.at != l.there as u8 as f32) {
            l.at = if reduced { l.there as u8 as f32 } else if l.there { (l.at + dt / IN).min(1.0) } else { (l.at - dt / OUT).max(0.0) };
            l.paint();
        }
        list.retain(|l| l.there || l.at > 0.0);
        if list.is_empty() {
            return;
        }
        if moving {
            fly::frame();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_longer_rest_shows_a_window() {
        let (mut r, t) = (Reveal::default(), Instant::now());
        let at = |ms: u64| t + Duration::from_millis(ms);
        assert_eq!(r.decide(Some(1), at(0)), (None, Some(REST)));
        // Passing over to the next one starts the wait anew.
        assert_eq!(r.decide(Some(2), at(600)), (None, Some(REST)));
        assert_eq!(r.decide(Some(2), at(700)).0, None);
        assert_eq!(r.decide(Some(2), at(1250)), (Some(Some(2)), None));
        assert_eq!(r.decide(Some(2), at(5000)), (None, None));
        // From there the others come sooner.
        assert_eq!(r.decide(Some(1), at(5010)), (None, Some(NEXT)));
        assert_eq!(r.decide(Some(1), at(5120)).0, Some(Some(1)));
    }

    #[test]
    fn the_gap_between_two_previews_is_no_end() {
        let (mut r, t) = (Reveal { now: Some(1), ..Default::default() }, Instant::now());
        let at = |ms: u64| t + Duration::from_millis(ms);
        assert_eq!(r.decide(None, at(0)), (None, Some(LEAVE)));
        assert_eq!(r.decide(Some(1), at(60)), (None, None));
        assert_eq!(r.decide(None, at(100)), (None, Some(LEAVE)));
        assert_eq!(r.decide(None, at(240)).0, Some(None));
        r.end(false);
        assert_eq!(r.decide(None, at(300)), (None, None));
    }
}
