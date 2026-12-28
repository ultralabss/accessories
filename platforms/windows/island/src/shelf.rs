//! The side drawer that holds files for a while. It remembers where files are;
//! only pictures taken from the clipboard are stored by the drawer itself.
use crate::{
    files,
    gfx::{Consts, Gfx, Target},
    view::Pen,
    Spring,
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Direct2D::ID2D1Bitmap1,
        System::Com::*,
        UI::{Controls::WM_MOUSELEAVE, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const PANEL_W: f32 = 236.0;
const PAD: f32 = 16.0;
const ROW: f32 = 54.0;
const HEAD: f32 = 46.0;
const MAX_ROWS: f32 = 6.0;
/// Window size in dips; one side touches the screen edge.
pub const CANVAS: (f32, f32) = (PANEL_W + PAD * 2.0, HEAD + ROW * MAX_ROWS + 10.0 + PAD * 2.0);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Clear,
    Remove(usize),
    Row(usize),
    Head,
}

pub struct Item {
    pub path: PathBuf,
    pub name: String,
    pub info: String,
    pub px: Option<(u32, u32, Vec<u8>)>,
    pub bmp: Option<ID2D1Bitmap1>,
}

type Thumbs = Arc<Mutex<Vec<(PathBuf, (u32, u32, Vec<u8>))>>>;

pub struct Shelf {
    pub hwnd: HWND,
    pub area: RECT,
    pub scale: f32,
    pub gfx: Option<Gfx>,
    pub items: Vec<Item>,
    pub bg: Vec<u8>,
    open: bool,
    slide: Spring,
    height: Spring,
    pub light: Spring,
    scroll: f32,
    close_at: Option<Instant>,
    pointer: Option<(f32, f32)>,
    pressed: Option<(f32, f32)>,
    thumbs: Thumbs,
    notify: (isize, u32),
    pub hotkey: String,
    pub left: bool,
    pub dirty: bool,
}

fn dir() -> PathBuf {
    crate::data_dir().join("shelf")
}
fn list_file() -> PathBuf {
    crate::data_dir().join("shelf.txt")
}

fn human(n: u64) -> String {
    let (mut v, mut u) = (n as f64, 0);
    while v >= 1000.0 && u < 4 {
        v /= 1024.0;
        u += 1;
    }
    let s = if u == 0 || v >= 10.0 { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{} {}", if crate::slovak() { s.replace('.', ",") } else { s }, ["B", "kB", "MB", "GB", "TB"][u])
}

impl Item {
    pub fn new(path: &Path) -> Option<Item> {
        let m = std::fs::metadata(path).ok()?;
        let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
        let info = if m.is_dir() { if crate::slovak() { "Priečinok" } else { "Folder" }.into() } else { human(m.len()) };
        Some(Item { path: path.into(), name, info, px: None, bmp: None })
    }
}

impl Shelf {
    pub fn new(hwnd: HWND, notify: HWND, msg: u32, area: RECT, scale: f32, hotkey: String, left: bool) -> Shelf {
        let mut s = Shelf {
            hwnd,
            area,
            scale,
            gfx: None,
            items: vec![],
            bg: vec![],
            open: false,
            slide: Spring::at(CANVAS.0),
            height: Spring::at(0.0),
            light: Spring::at(0.0),
            scroll: 0.0,
            close_at: None,
            pointer: None,
            pressed: None,
            thumbs: Default::default(),
            notify: (notify.0 as isize, msg),
            hotkey,
            left,
            dirty: false,
        };
        let old = std::fs::read_to_string(list_file()).unwrap_or_default();
        s.insert(old.lines().map(PathBuf::from).collect());
        s.height = Spring::at(s.height.to);
        s
    }

    /// Follows a change of the display or of the settings.
    pub fn relocate(&mut self, area: RECT, scale: f32) {
        (self.area, self.scale) = (area, scale);
        self.reset();
        self.bg.clear();
        if self.open {
            self.show(3.0);
        }
    }

    /// Drops everything that belongs to the graphics device.
    pub fn reset(&mut self) {
        self.items.iter_mut().for_each(|i| i.bmp = None);
        if let Some(mut g) = self.gfx.take() {
            g.release();
        }
    }

    pub fn visible(&self) -> bool {
        self.open || self.slide.x < CANVAS.0 - 0.5
    }

    fn insert(&mut self, files: Vec<PathBuf>) -> usize {
        let mut new = vec![];
        for f in files {
            if !self.items.iter().any(|i| i.path == f) {
                if let Some(i) = Item::new(&f) {
                    self.items.push(i);
                    new.push(f);
                }
            }
        }
        let n = new.len();
        if n > 0 {
            // Thumbnails can take long, for example for files kept in the cloud.
            let (out, side, (h, m)) = (self.thumbs.clone(), (40.0 * self.scale) as i32, self.notify);
            std::thread::spawn(move || {
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                for f in new {
                    if let Ok(t) = files::thumbnail(&f, side) {
                        out.lock().unwrap().push((f, t));
                        let _ = unsafe { PostMessageW(Some(HWND(h as _)), m, WPARAM(0), LPARAM(0)) };
                    }
                }
            });
        }
        self.resize();
        n
    }

    pub fn take_thumbs(&mut self) {
        for (p, t) in self.thumbs.lock().unwrap().drain(..) {
            if let Some(i) = self.items.iter_mut().find(|i| i.path == p) {
                (i.px, i.bmp) = (Some(t), None);
            }
        }
        self.dirty = true;
    }

    fn resize(&mut self) {
        self.height.to = if self.items.is_empty() { 158.0 } else { HEAD + ROW * (self.items.len() as f32).min(MAX_ROWS) + 10.0 };
        self.scroll = self.scroll.clamp(0.0, (self.items.len() as f32 - MAX_ROWS).max(0.0) * ROW);
        self.dirty = true;
    }

    fn save(&self) {
        let s: String = self.items.iter().map(|i| format!("{}\n", i.path.display())).collect();
        if let Err(e) = std::fs::write(list_file(), s) {
            crate::log(&format!("shelf: {e}"));
        }
    }

    /// Returns whether anything new was taken.
    pub fn add(&mut self, files: Vec<PathBuf>) -> bool {
        let new = self.insert(files) > 0;
        if new {
            self.scroll = f32::MAX;
            self.resize();
            self.save();
        }
        self.show(2.6);
        new
    }

    /// Opens the drawer; it closes by itself after `secs` unless the pointer is inside.
    pub fn show(&mut self, secs: f32) {
        if !self.open {
            // Files can be moved or deleted while the drawer is closed.
            self.items.retain(|i| i.path.exists());
            self.resize();
            if !self.visible() {
                self.height = Spring::at(self.height.to);
            }
        }
        self.open = true;
        self.slide.to = 0.0;
        self.close_at = Some(Instant::now() + Duration::from_secs_f32(secs));
        if self.gfx.is_none() {
            let (w, h) = ((self.area.right - self.area.left) as u32, (self.area.bottom - self.area.top) as u32);
            match Gfx::new(Target::Window(self.hwnd), w, h) {
                Ok(mut g) => {
                    g.set_background(&self.bg);
                    self.gfx = Some(g);
                    self.items.iter_mut().for_each(|i| i.bmp = None);
                }
                Err(e) => crate::log(&format!("shelf: {e}")),
            }
        }
        unsafe {
            let a = self.area;
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), a.left, a.top, a.right - a.left, a.bottom - a.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        self.dirty = true;
    }

    pub fn hide(&mut self) {
        self.open = false;
        self.slide.to = CANVAS.0;
        self.close_at = None;
    }

    pub fn toggle(&mut self) {
        if self.open { self.hide() } else { self.show(6.0) }
    }

    pub fn clip_dir() -> PathBuf {
        dir()
    }

    fn remove(&mut self, i: usize) {
        let it = self.items.remove(i);
        if it.path.starts_with(dir()) {
            files::recycle(&it.path);
        }
    }

    pub fn hit(&self, p: (f32, f32)) -> Option<Hit> {
        hit(p, self.items.len(), self.height.x, self.scroll)
    }

    pub fn event(&mut self, m: u32, w: WPARAM, l: LPARAM) {
        let pos = ((l.0 & 0xffff) as i16 as f32 / self.scale, ((l.0 >> 16) & 0xffff) as i16 as f32 / self.scale);
        match m {
            WM_MOUSEMOVE => {
                if self.pointer.is_none() {
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                    let _ = unsafe { TrackMouseEvent(&mut t) };
                }
                let before = self.pointer.and_then(|p| self.hit(p));
                self.pointer = Some(pos);
                self.dirty |= before != self.hit(pos);
                if w.0 & 1 == 0 {
                    self.pressed = None;
                }
                if let Some(from) = self.pressed.filter(|f| (f.0 - pos.0).hypot(f.1 - pos.1) > 5.0) {
                    self.pressed = None;
                    let list: Vec<PathBuf> = match self.hit(from) {
                        Some(Hit::Row(i)) => vec![self.items[i].path.clone()],
                        Some(Hit::Head) => self.items.iter().map(|i| i.path.clone()).collect(),
                        _ => return,
                    };
                    if let Err(e) = files::drag_out(self.hwnd, &list) {
                        crate::log(&format!("drag: {e}"));
                    }
                    self.pointer = None;
                    self.close_at = Some(Instant::now() + Duration::from_secs(2));
                    self.dirty = true;
                }
            }
            WM_MOUSELEAVE => {
                self.pointer = None;
                self.pressed = None;
                self.close_at = Some(Instant::now() + Duration::from_millis(900));
                self.dirty = true;
            }
            WM_LBUTTONDOWN => self.pressed = Some(pos),
            WM_LBUTTONUP => {
                let same = self.pressed.take().is_some_and(|p| self.hit(p) == self.hit(pos));
                match self.hit(pos).filter(|_| same) {
                    Some(Hit::Remove(i)) => self.remove(i),
                    Some(Hit::Clear) => (0..self.items.len()).rev().for_each(|i| self.remove(i)),
                    _ => return,
                }
                self.resize();
                self.save();
            }
            WM_LBUTTONDBLCLK => {
                if let Some(Hit::Row(i)) = self.hit(pos) {
                    files::open(&self.items[i].path);
                }
            }
            WM_MOUSEWHEEL => {
                self.scroll -= (w.0 >> 16) as i16 as f32 / 120.0 * ROW;
                self.resize();
            }
            _ => {}
        }
    }

    /// Returns whether it is still moving.
    pub fn tick(&mut self, dt: f32, reduced: bool) -> bool {
        if self.open && self.pointer.is_none() && self.close_at.is_some_and(|t| t <= Instant::now()) {
            self.hide();
        }
        if !self.visible() {
            return false;
        }
        let mut moving = false;
        if reduced {
            for s in [&mut self.slide, &mut self.height, &mut self.light] {
                self.dirty |= s.x != s.to;
                *s = Spring::at(s.to);
            }
        } else {
            moving |= self.slide.step(dt, 300.0, 32.0);
            moving |= self.height.step(dt, 330.0, 30.0);
            let d = (self.light.to - self.light.x) * (1.0 - (-dt * 11.0).exp());
            self.light.x += d;
            if (self.light.to - self.light.x).abs() < 0.004 { self.light.x = self.light.to } else { moving = true }
        }
        if !self.visible() {
            // Closed: give the graphics memory back.
            self.reset();
            self.pointer = None;
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            return false;
        }
        moving
    }

    pub fn wait(&self) -> Option<Duration> {
        self.close_at.filter(|_| self.open && self.pointer.is_none()).map(|t| t.saturating_duration_since(Instant::now()))
    }

    pub fn draw(&mut self, glass: f32) -> Result<()> {
        self.dirty = false;
        let Some(g) = &self.gfx else { return Ok(()) };
        for i in &mut self.items {
            if let (None, Some((w, h, px))) = (&i.bmp, &i.px) {
                i.bmp = g.bitmap(*w, *h, px).ok();
            }
        }
        let hot = self.pointer.and_then(|p| self.hit(p));
        draw(g, &self.items, &self.hotkey, State { scale: self.scale, slide: if self.left { -self.slide.x } else { self.slide.x }, h: self.height.x, scroll: self.scroll, glass, light: self.light.x * glass, hot })
    }
}

fn top(h: f32) -> f32 {
    (CANVAS.1 - h) / 2.0
}

fn hit(p: (f32, f32), n: usize, h: f32, scroll: f32) -> Option<Hit> {
    let (x, y) = (p.0 - PAD, p.1 - top(h));
    if n == 0 || !(0.0..PANEL_W).contains(&x) || !(0.0..h).contains(&y) {
        return None;
    }
    if y < HEAD {
        return Some(if x > PANEL_W - 76.0 { Hit::Clear } else { Hit::Head });
    }
    let i = ((y - HEAD + scroll) / ROW) as usize;
    (i < n && y < h - 8.0).then_some(if x > PANEL_W - 38.0 { Hit::Remove(i) } else { Hit::Row(i) })
}

pub struct State {
    pub scale: f32,
    pub slide: f32,
    pub h: f32,
    pub scroll: f32,
    pub glass: f32,
    pub light: f32,
    pub hot: Option<Hit>,
}

pub fn draw(g: &Gfx, items: &[Item], hotkey: &str, k: State) -> Result<()> {
    let (s, sk) = (k.scale, crate::slovak());
    let (x, y) = (PAD + k.slide, top(k.h));
    let c = Consts { c: [(x + PANEL_W / 2.0) * s, (y + k.h / 2.0) * s], h: [PANEL_W / 2.0 * s, k.h / 2.0 * s], r: 26.0 * s, s, glass: k.glass, light: k.light, tint: 1.0, ..Default::default() };
    g.frame(c, true, |g| {
        let p = Pen { g, x, y, a: 1.0, light: k.light };
        if items.is_empty() {
            p.text(if sk { "Drawer je prázdny" } else { "The drawer is empty" }, [16.0, 34.0, PANEL_W - 32.0, 22.0], 14.0, 600, 0, 1.0);
            p.text(if sk { "Pretiahni súbor na island" } else { "Drag a file onto the island" }, [12.0, 62.0, PANEL_W - 24.0, 18.0], 12.0, 400, 0, 0.7);
            if !hotkey.is_empty() {
                p.text(if sk { "alebo ho označ a stlač" } else { "or select it and press" }, [12.0, 80.0, PANEL_W - 24.0, 18.0], 12.0, 400, 0, 0.7);
                p.fill([48.0, 106.0, PANEL_W - 96.0, 26.0], 13.0, p.ink(), 0.13);
                p.text(hotkey, [48.0, 106.0, PANEL_W - 96.0, 26.0], 12.0, 600, 0, 1.0);
            }
            return;
        }
        for (i, it) in items.iter().enumerate() {
            let ry = HEAD + ROW * i as f32 - k.scroll;
            // Rows are a whole step apart, so a hidden one never shows partly.
            if ry < HEAD - 1.0 || ry + ROW > HEAD + ROW * MAX_ROWS + 1.0 {
                continue;
            }
            let row = matches!(k.hot, Some(Hit::Row(n) | Hit::Remove(n)) if n == i);
            if row {
                p.fill([7.0, ry, PANEL_W - 14.0, ROW - 2.0], 15.0, p.ink(), 0.11);
            }
            let t = [15.0, ry + 6.0, 40.0, 40.0];
            match &it.bmp {
                Some(b) => g.image(b, p.at(t), 9.0, 1.0),
                None => p.fill(t, 9.0, p.ink(), 0.14),
            }
            let w = PANEL_W - 64.0 - if row { 38.0 } else { 14.0 };
            p.text(&it.name, [64.0, ry + 8.0, w, 19.0], 13.0, 600, -1, 1.0);
            p.text(&it.info, [64.0, ry + 26.0, w, 17.0], 11.5, 400, -1, 0.65);
            if row {
                let on = k.hot == Some(Hit::Remove(i));
                p.cross((PANEL_W - 24.0, ry + 26.0), if on { 1.0 } else { 0.6 });
            }
        }
        p.text(&format!("Drawer · {}", items.len()), [18.0, 12.0, 130.0, 24.0], 14.0, 600, -1, 1.0);
        let on = k.hot == Some(Hit::Clear);
        p.text(if sk { "Vyčistiť" } else { "Clear" }, [PANEL_W - 86.0, 12.0, 70.0, 24.0], 12.0, 500, 1, if on { 1.0 } else { 0.65 });
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits_follow_scroll() {
        let h = HEAD + ROW * MAX_ROWS + 10.0;
        let at = |x: f32, y: f32| (PAD + x, top(h) + y);
        assert_eq!(hit(at(20.0, 10.0), 8, h, 0.0), Some(Hit::Head));
        assert_eq!(hit(at(220.0, 10.0), 8, h, 0.0), Some(Hit::Clear));
        assert_eq!(hit(at(20.0, HEAD + 1.0), 8, h, 0.0), Some(Hit::Row(0)));
        assert_eq!(hit(at(20.0, HEAD + 1.0), 8, h, ROW * 2.0), Some(Hit::Row(2)));
        assert_eq!(hit(at(PANEL_W - 10.0, HEAD + ROW + 1.0), 8, h, 0.0), Some(Hit::Remove(1)));
        assert_eq!(hit(at(-5.0, 10.0), 8, h, 0.0), None);
        assert_eq!(hit(at(20.0, 60.0), 0, 158.0, 0.0), None);
    }
}
