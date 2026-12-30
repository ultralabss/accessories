//! Liquid glass for windows of Windows itself, such as File Explorer and Settings.
//!
//! Their background cannot be replaced from outside. Instead one picture lies over the whole window and lets
//! the mouse through: a tint from the blurred wallpaper, a sheen and light on the edge. It only adds light in
//! proportion, so text stays readable, and the window itself is not changed. It does not depend on Windows'
//! transparency effects, whose own blur is plain grey when they are off.
use crate::{layer::Layer, paint::{self, Rgb}, probe, wall::Tint};
use std::time::{Duration, Instant};
use windows::{
    core::*,
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
};

const FADE: f32 = 0.22;

/// What the picture depends on: place, scale, corner radius and the middles of our buttons.
#[derive(Clone, PartialEq)]
pub struct Shape {
    pub rect: RECT,
    pub s: f32,
    pub radius: f32,
    pub dots: Vec<(f32, f32)>,
}

pub struct Glass {
    layer: Layer,
    drawn: Option<Shape>,
    under: paint::Sheet,
    on: bool,
    at: Instant,
    /// Until then the screen may still show something else.
    pub steady_at: Instant,
}

/// Windows' own programs. Others may show pictures or video, where this would hurt.
pub fn wanted(h: HWND) -> bool {
    let name = match probe::class(h).as_str() {
        "CabinetWClass" => return true,
        // The frame belongs to one program for all, the content to the real one. It joins a moment later.
        "ApplicationFrameWindow" => unsafe { FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None) }.map(probe::program).unwrap_or_default(),
        _ => probe::program(h),
    };
    matches!(name.to_lowercase().as_str(), "systemsettings.exe" | "notepad.exe" | "calculatorapp.exe" | "calculator.exe" | "time.exe")
}

impl Glass {
    pub fn new() -> Result<Glass> {
        let now = Instant::now();
        Ok(Glass { layer: Layer::new(false)?, drawn: None, under: paint::Sheet::default(), on: false, at: now, steady_at: now })
    }
    fn changed(&mut self, ms: u64) {
        self.steady_at = Instant::now() + Duration::from_millis(ms);
    }
    pub fn turn(&mut self, on: bool) {
        if on != self.on {
            (self.on, self.at) = (on, Instant::now());
            self.changed(if on { 300 } else { 60 });
            if !on {
                self.layer.show(false);
            }
        }
    }
    /// There without fading in.
    pub fn at_once(&mut self) {
        self.on = true;
        self.at = Instant::now().checked_sub(Duration::from_secs(1)).unwrap_or(self.at);
        self.changed(60);
    }
    fn level(&self) -> f32 {
        (self.at.elapsed().as_secs_f32() / FADE).min(1.0)
    }
    pub fn fading(&self) -> bool {
        self.on && self.layer.alpha() < 255
    }
    /// The wallpaper has changed.
    pub fn forget(&mut self) {
        self.drawn = None;
    }
    pub fn shift(&mut self, dx: i32, dy: i32) {
        self.layer.place(self.layer.rect.left + dx, self.layer.rect.top + dy);
    }

    /// While `dragged` the picture only comes along; its tint follows when the window rests.
    pub fn follow(&mut self, to: Shape, dragged: bool, tint: impl FnOnce() -> Tint) {
        if !self.on {
            return;
        }
        let a = (self.level() * 255.0) as u8;
        let size = |r: RECT| (r.right - r.left, r.bottom - r.top);
        let same = self.drawn.as_ref().is_some_and(|d| *d == to);
        if dragged && self.drawn.as_ref().is_some_and(|d| size(d.rect) == size(to.rect)) {
            self.layer.place(to.rect.left, to.rect.top);
        } else if !same {
            let r = to.rect;
            let t = tint();
            self.under = paint::Sheet::new(size(r), to.s, |x, y| t.at(r.left as f32 + x, r.top as f32 + y));
            self.layer.draw(r.left, r.top, paint::glass(&self.under, size(r), to.radius, to.s, &to.dots), a.max(1));
            self.drawn = Some(to);
            self.changed(300);
        }
        self.layer.dim(a.max(1));
        self.layer.show(true);
    }
    pub fn layer(&self) -> &Layer {
        &self.layer
    }

    /// Whether `seen` is the colour `bg` with the glass rather than without.
    pub fn lies_on(&self, x: i32, y: i32, bg: Rgb, seen: Rgb) -> bool {
        let with = self.under.over(x - self.layer.rect.left, y - self.layer.rect.top, bg);
        let far = |c: Rgb| (0..3).map(|i| c[i].abs_diff(seen[i]) as u32).sum::<u32>();
        self.on && far(with) < far(bg)
    }
    /// What the window shows by itself, from pixels seen through the glass: a column at `x`, `y`.
    pub fn without(&self, x: i32, y: i32, px: &mut [Rgb]) {
        if self.on {
            for (i, p) in px.iter_mut().enumerate() {
                *p = self.under.without(x - self.layer.rect.left, y + i as i32 - self.layer.rect.top, *p);
            }
        }
    }
}
