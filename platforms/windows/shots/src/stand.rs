//! The small bar of a recording where no island shows it: the time, pause and stop. It is the
//! window `UltraRecord` itself, and stays out of the video.
use crate::{
    controls::*,
    draw::*,
    gfx::Gfx,
    icons, pointer, screen,
    pick::Area,
    surface::{Shape, Surface},
    tools::RED,
    track,
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const MARGIN: f32 = 24.0;
const HIGH: f32 = 44.0;
const WIDE: f32 = 186.0;
const ROUND: f32 = 34.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Pause,
    Stop,
}
fn place(h: Hit) -> [f32; 4] {
    let x = MARGIN + WIDE - 5.0 - ROUND - if h == Hit::Pause { ROUND + 4.0 } else { 0.0 };
    [x, MARGIN + 5.0, ROUND, ROUND]
}
fn at((x, y): (f32, f32)) -> Option<Hit> {
    [Hit::Pause, Hit::Stop].into_iter().find(|h| {
        let r = place(*h);
        x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]
    })
}

pub struct Stand {
    surf: Surface,
    feels: Feels<Hit>,
    hot: Option<Hit>,
    down: Option<Hit>,
    show: Spring,
    paused: Spring,
    said: String,
    dirty: bool,
}
impl Stand {
    /// At the top of the monitor `near`.
    pub fn new(h: HWND, (m, s): (Area, f32)) -> Result<Stand> {
        let (w, t) = (((WIDE + 2.0 * MARGIN) * s) as i32, ((HIGH + 2.0 * MARGIN) * s) as i32);
        let (x, y) = (m.0[0] + (m.w() - w) / 2, m.0[1] + ((10.0 - MARGIN) * s) as i32);
        let mut surf = Surface::new(h);
        surf.place(screen::rect(Area([x, y, x + w, y + t])), s)?;
        surf.plain();
        unsafe {
            let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
            let _ = ShowWindow(h, SW_SHOWNA);
        }
        let mut show = Spring::at(0.0);
        show.to = 1.0;
        Ok(Stand { surf, feels: Default::default(), hot: None, down: None, show, paused: Spring::at(0.0), said: String::new(), dirty: true })
    }
    pub fn hide(&mut self) {
        let _ = unsafe { ShowWindow(self.surf.hwnd, SW_HIDE) };
        if let Some(i) = &mut self.surf.ink {
            i.g.release();
        }
    }
    /// A button that was clicked.
    pub fn event(&mut self, m: u32, l: LPARAM) -> Option<Hit> {
        let here = at((l.0 as i16 as f32 / self.surf.s, (l.0 >> 16) as i16 as f32 / self.surf.s));
        self.dirty = true;
        match m {
            WM_MOUSEMOVE => {
                self.hot = here;
                pointer::shape(if here.is_some() { IDC_HAND } else { IDC_ARROW });
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.surf.hwnd, dwHoverTime: 0 };
                let _ = unsafe { TrackMouseEvent(&mut t) };
            }
            crate::record::WM_MOUSELEAVE => self.hot = None,
            WM_LBUTTONDOWN => {
                self.down = here;
                here.into_iter().for_each(|h| self.feels.down(h));
                unsafe { SetCapture(self.surf.hwnd) };
            }
            WM_LBUTTONUP => {
                let _ = unsafe { ReleaseCapture() };
                self.feels.up();
                return self.down.take().filter(|d| here == Some(*d));
            }
            _ => {}
        }
        None
    }
    /// True while something moves.
    pub fn step(&mut self, dt: f32, paused: bool, saving: bool, total: f64) -> Result<bool> {
        let said = if saving { crate::t("Ukladá sa", "Saving").to_string() } else { track::time(total) };
        self.dirty |= said != self.said;
        self.said = said;
        self.paused.to = paused as u8 as f32;
        let mut busy = self.show.step(dt, 320.0, 26.0, 0.004);
        busy |= self.paused.step(dt, 380.0, 30.0, 0.004);
        busy |= self.feels.step(dt, false, [(Hit::Pause, paused), (Hit::Stop, false)].into_iter(), self.hot);
        if busy || self.dirty {
            self.dirty = false;
            self.draw()?;
        }
        Ok(busy)
    }
    fn draw(&self) -> Result<()> {
        let show = self.show.x;
        let v = View::around(0.9 + 0.1 * show, (MARGIN + WIDE / 2.0, MARGIN));
        let v = View { y: v.y - (1.0 - show) * 14.0, ..v };
        let shape = Shape { rect: [MARGIN * v.k + v.x, MARGIN * v.k + v.y, WIDE * v.k, HIGH * v.k], r: HIGH / 2.0 * v.k, attached: false, alpha: show.clamp(0.0, 1.0), tint: 1.0 };
        self.surf.frame(shape, 1.0, false, |i, light| {
            let a = show.clamp(0.0, 1.0);
            let ink = mix(WHITE, [0.09, 0.09, 0.11], light);
            i.view(v);
            let y = MARGIN + HIGH / 2.0;
            let p = self.paused.x.clamp(0.0, 1.0);
            dot(&i.g, (MARGIN + 21.0, y), 5.0, RED, a * (1.0 - 0.55 * p));
            i.g.text(&self.said, [MARGIN + 35.0, MARGIN, 80.0, HIGH - 1.0], 14.0, 600, -1, ink, a);
            for h in [Hit::Pause, Hit::Stop] {
                let (r, f) = (place(h), self.feels.get(h));
                i.view(pressed(r, &f).within(v));
                let c = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
                if h == Hit::Stop {
                    i.g.rrect(r, r[3] / 2.0, RED, (0.85 + 0.15 * f.hover.x) * a);
                    i.g.rrect([c.0 - 5.5, c.1 - 5.5, 11.0, 11.0], 2.5, WHITE, a);
                } else {
                    i.g.rrect(r, r[3] / 2.0, ink, (0.12 + 0.10 * f.hover.x) * a);
                    [-5.5, 1.5].into_iter().for_each(|x| i.g.rrect([c.0 + x, c.1 - 6.0, 4.0, 12.0], 1.4, ink, a * (1.0 - p)));
                    i.solid(icons::PLAY, c, 22.0, 1.4, ink, a * p);
                }
                i.view(v);
            }
        })
    }
}
fn dot(g: &Gfx, c: (f32, f32), r: f32, rgb: [f32; 3], a: f32) {
    g.rrect([c.0 - r, c.1 - r, 2.0 * r, 2.0 * r], r, rgb, a);
}
