//! The bubble that belongs to an item: its name, window previews or a small panel.
use crate::{
    bar::{degrees, fg, Model},
    draw::*,
    icons,
    surface::{Shape, Surface},
    weather::{describe, Weather},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::MARGINS, WindowsAndMessaging::*},
    },
};

/// A line of a menu; without text it is a dividing line.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Item {
    pub id: u32,
    pub text: String,
    /// Ticked.
    pub on: bool,
    /// Cannot be chosen.
    pub off: bool,
    pub sub: Vec<Item>,
}
impl Item {
    pub fn new(id: u32, text: &str, on: bool) -> Item {
        Item { id, text: text.into(), on, ..Default::default() }
    }
}
const ROW: f32 = 28.0;
const LINE: f32 = 9.0;
/// Top and height of every line of a menu.
fn rows(list: &[Item]) -> impl Iterator<Item = (f32, f32)> + '_ {
    let mut y = 7.0;
    list.iter().map(move |i| {
        let h = if i.text.is_empty() { LINE } else { ROW };
        y += h;
        (y - h, h)
    })
}

#[derive(Clone, PartialEq, Debug)]
pub enum Content {
    Menu(Vec<Item>),
    Label(String),
    /// Window, title and width divided by height; the name of the program.
    Preview(Vec<(isize, String, f32)>, String),
    Control,
    Bluetooth,
    Outputs,
    Weather,
    Vpn,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Wifi,
    NetSettings,
    Bluetooth,
    /// The list of devices.
    Devices,
    Vpn,
    /// Inside the page of the VPN.
    InVpn(crate::vpn::Act),
    Airplane,
    Night,
    Mic,
    Dark,
    Access,
    Share,
    Shot,
    Volume,
    /// The list of sound outputs.
    Outputs,
    Output(usize),
    SoundSettings,
    Back,
    Settings,
    Lock,
    BluetoothSettings,
    LocationSettings,
    Item(usize),
    Window(usize),
    Close(usize),
}
/// Direction in which the bubble opens.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dir {
    Down,
    Up,
    Right,
    Left,
}

const THUMB: f32 = 112.0;
const SHADOW: f32 = 22.0;
/// Left end and length of the volume slider.
const TRACK: (f32, f32) = (50.0, 206.0);

impl Content {
    pub fn is_panel(&self) -> bool {
        matches!(self, Content::Control | Content::Bluetooth | Content::Outputs | Content::Weather | Content::Vpn | Content::Menu(_))
    }
    /// Width, height and corner radius.
    pub fn size(&self, m: &Model, text: impl Fn(&str, f32, i32) -> f32) -> (f32, f32, f32) {
        match self {
            Content::Menu(l) => {
                let w = l.iter().map(|i| text(&i.text, 12.5, 500)).fold(0.0, f32::max);
                ((w + 68.0).clamp(150.0, 360.0), rows(l).map(|r| r.1).sum::<f32>() + 14.0, 16.0)
            }
            Content::Label(s) => (text(s, 12.5, 600).min(340.0) + 24.0, 28.0, 14.0),
            Content::Preview(w, _) => (w.iter().map(|w| thumb_width(w.2) + 10.0).sum::<f32>() + 10.0, THUMB + 42.0, 18.0),
            Content::Vpn => m.vpn.size(),
            Content::Control => (320.0, 334.0, 26.0),
            Content::Outputs => (300.0, 104.0 + 36.0 * m.status.outputs.len().clamp(1, 6) as f32, 24.0),
            Content::Bluetooth => (264.0, 104.0 + 30.0 * m.status.devices.len().clamp(1, 6) as f32, 24.0),
            Content::Weather if matches!(m.weather, Some(Weather::Ready(_))) => (308.0, 184.0, 26.0),
            Content::Weather => (264.0, 104.0, 24.0),
        }
    }
    /// Everything that reacts to a click, relative to the bubble.
    pub fn buttons(&self, m: &Model) -> Vec<(Act, [f32; 4])> {
        match self {
            Content::Label(_) => vec![],
            Content::Vpn => m.vpn.buttons().into_iter().map(|(a, r)| (Act::InVpn(a), r)).collect(),
            // As wide as the widest bubble; the pointer is inside anyway.
            Content::Menu(l) => rows(l).enumerate().filter(|(n, _)| !l[*n].text.is_empty() && !l[*n].off).map(|(n, (y, h))| (Act::Item(n), [0.0, y, 360.0, h])).collect(),
            Content::Preview(w, _) => {
                let mut x = 10.0;
                let mut v = vec![];
                for (i, w) in w.iter().enumerate() {
                    let tw = thumb_width(w.2);
                    v.push((Act::Close(i), [x + tw - 22.0, THUMB + 13.0, 22.0, 22.0]));
                    v.push((Act::Window(i), [x - 4.0, 4.0, tw + 8.0, THUMB + 34.0]));
                    x += tw + 10.0;
                }
                v
            }
            Content::Control => {
                let t = |c: f32, r: f32| [12.0 + c * 152.0, 12.0 + r * 60.0, 144.0, 52.0];
                let more = |c: f32, r: f32| [12.0 + c * 152.0 + 116.0, 12.0 + r * 60.0, 28.0, 52.0];
                let s = |c: f32, r: f32| [12.0 + c * 76.0, 132.0 + r * 72.0, 68.0, 64.0];
                // What lies on top of another button comes before it.
                vec![
                    (Act::NetSettings, more(0.0, 0.0)), (Act::Wifi, t(0.0, 0.0)), (Act::Devices, more(1.0, 0.0)), (Act::Bluetooth, t(1.0, 0.0)),
                    (Act::Vpn, t(0.0, 1.0)), (Act::Airplane, t(1.0, 1.0)),
                    (Act::Night, s(0.0, 0.0)), (Act::Dark, s(1.0, 0.0)), (Act::Mic, s(2.0, 0.0)), (Act::Access, s(3.0, 0.0)),
                    (Act::Share, s(0.0, 1.0)), (Act::Shot, s(1.0, 1.0)), (Act::Lock, s(2.0, 1.0)), (Act::Settings, s(3.0, 1.0)),
                    (Act::Outputs, [270.0, 280.0, 38.0, 42.0]), (Act::Volume, [12.0, 280.0, 296.0, 42.0]),
                ]
            }
            Content::Bluetooth => {
                let h = self.size(m, |_, _, _| 0.0).1;
                vec![(Act::Back, [8.0, 11.0, 28.0, 28.0]), (Act::Bluetooth, [206.0, 12.0, 44.0, 26.0]), (Act::BluetoothSettings, [12.0, h - 46.0, 240.0, 34.0])]
            }
            Content::Outputs => {
                let (n, h) = (m.status.outputs.len().min(6), self.size(m, |_, _, _| 0.0).1);
                let mut v = vec![(Act::Back, [8.0, 11.0, 28.0, 28.0]), (Act::SoundSettings, [12.0, h - 46.0, 276.0, 34.0])];
                v.extend((0..n).map(|i| (Act::Output(i), [8.0, 46.0 + 36.0 * i as f32, 284.0, 34.0])));
                v
            }
            Content::Weather if m.weather == Some(Weather::NoPlace) => vec![(Act::LocationSettings, [12.0, 58.0, 240.0, 34.0])],
            Content::Weather => vec![],
        }
    }
}

fn thumb_width(aspect: f32) -> f32 {
    (THUMB * aspect).clamp(84.0, 210.0)
}

/// Live picture of another window, painted by Windows itself.
struct Thumb {
    host: HWND,
    id: isize,
}
impl Drop for Thumb {
    fn drop(&mut self) {
        unsafe {
            let _ = DwmUnregisterThumbnail(self.id);
            let _ = DestroyWindow(self.host);
        }
    }
}

pub struct Pop {
    pub surface: Surface,
    pub input: HWND,
    pub content: Content,
    rect: [Spring; 4],
    r: Spring,
    pub show: Spring,
    /// Fades new content in after a change.
    fade: f32,
    /// Fades the live pictures in, which come once the bubble rests.
    live: f32,
    dir: Dir,
    thumbs: Vec<Thumb>,
    pub pointer: (f32, f32),
    pub inside: bool,
    shown: bool,
}

pub const THUMB_CLASS: PCWSTR = w!("UltraBarThumb");

impl Pop {
    pub fn new(render: HWND, input: HWND) -> Pop {
        Pop { surface: Surface::new(render), input, content: Content::Label(String::new()), rect: [Spring::at(0.0); 4], r: Spring::at(14.0), show: Spring::at(0.0), fade: 1.0, live: 0.0, dir: Dir::Up, thumbs: vec![], pointer: (0.0, 0.0), inside: false, shown: false }
    }
    pub fn visible(&self) -> bool {
        self.show.x > 0.01 || self.show.to > 0.0
    }
    /// The large transparent window exists on screen only while there is something in it.
    pub fn show_window(&mut self, allowed: bool) {
        let want = allowed && self.visible();
        if want != self.shown {
            self.shown = want;
            let _ = unsafe { ShowWindow(self.surface.hwnd, if want { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
            self.surface.dirty = true;
        }
    }
    pub fn open(&self) -> bool {
        self.show.to > 0.0
    }

    /// Opens beside `at` (window dips); an open bubble glides there and changes its content.
    pub fn open_at(&mut self, content: Content, m: &Model, at: (f32, f32), dir: Dir, soft: bool) {
        let Some(ink) = &self.surface.ink else { return };
        let (w, h, r) = content.size(m, |s, z, b| ink.g.text_width(s, z, b));
        let (cw, ch) = (ink.g.w as f32 / self.surface.s, ink.g.h as f32 / self.surface.s);
        let keep = |v: f32, size: f32, room: f32| v.min(room - size - 8.0).max(8.0);
        let (x, y) = match dir {
            Dir::Down => (keep(at.0 - w / 2.0, w, cw), at.1),
            Dir::Up => (keep(at.0 - w / 2.0, w, cw), at.1 - h),
            Dir::Right => (at.0, keep(at.1 - h / 2.0, h, ch)),
            Dir::Left => (at.0 - w, keep(at.1 - h / 2.0, h, ch)),
        };
        let fresh = self.show.x < 0.05 || dir != self.dir;
        for (s, to) in self.rect.iter_mut().zip([x, y, w, h]) {
            if fresh { *s = Spring::at(to) } else { s.to = to }
        }
        if fresh { self.r = Spring::at(r) } else { self.r.to = r }
        self.dir = dir;
        if content != self.content || fresh {
            if std::mem::discriminant(&content) != std::mem::discriminant(&self.content) || fresh || matches!(content, Content::Preview(..)) {
                self.fade = 0.0;
            }
            self.thumbs.clear();
            self.content = content;
        }
        // A panel draws back a little before it opens; a name just appears.
        self.show.aim(1.0, if soft { 0.0 } else { 4.0 });
        self.surface.dirty = true;
        self.place_input();
    }

    pub fn close(&mut self) {
        if self.open() {
            self.show.aim(0.0, 0.0);
            self.thumbs.clear();
            self.inside = false;
            self.surface.dirty = true;
            let _ = unsafe { ShowWindow(self.input, SW_HIDE) };
        }
    }

    /// Whether a point on the screen is on the bubble or within `near` dips of it.
    pub fn holds(&self, p: POINT, near: f32) -> bool {
        let (r, n) = (self.px(self.target()), (near * self.surface.s) as i32);
        self.open() && p.x >= r[0] - n && p.x < r[0] + r[2] + n && p.y >= r[1] - n && p.y < r[1] + r[3] + n
    }
    pub fn is_menu(&self) -> bool {
        self.open() && matches!(self.content, Content::Menu(_))
    }

    pub fn target(&self) -> [f32; 4] {
        self.rect.map(|s| s.to)
    }

    fn place_input(&self) {
        // A name lets the pointer through.
        if matches!(self.content, Content::Label(_)) {
            let _ = unsafe { ShowWindow(self.input, SW_HIDE) };
            return;
        }
        let r = self.px(self.target());
        let _ = unsafe { SetWindowPos(self.input, Some(HWND_TOPMOST), r[0], r[1], r[2], r[3], SWP_NOACTIVATE | SWP_SHOWWINDOW) };
    }
    fn px(&self, r: [f32; 4]) -> [i32; 4] {
        let (s, a) = (self.surface.s, self.surface.area);
        [a.left + (r[0] * s).round() as i32, a.top + (r[1] * s).round() as i32, (r[2] * s).round() as i32, (r[3] * s).round() as i32]
    }

    /// The action under the pointer.
    pub fn hot(&self, m: &Model) -> Option<(Act, [f32; 4])> {
        let p = self.pointer;
        self.content.buttons(m).into_iter().find(|(_, r)| self.inside && p.0 >= r[0] && p.0 < r[0] + r[2] && p.1 >= r[1] && p.1 < r[1] + r[3])
    }

    /// Volume for a pointer on the slider.
    pub fn slider(&self) -> f32 {
        ((self.pointer.0 - TRACK.0) / TRACK.1).clamp(0.0, 1.0)
    }

    fn make_thumbs(&mut self, glass: bool) {
        let Content::Preview(list, _) = &self.content else { return };
        let mut x = 10.0;
        for (h, _, aspect) in list {
            let tw = thumb_width(*aspect);
            let r = self.px([self.rect[0].to + x, self.rect[1].to + 10.0, tw, THUMB]);
            x += tw + 10.0;
            let make = || unsafe {
                let inst = GetModuleHandleW(None)?;
                let host = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, THUMB_CLASS, None, WS_POPUP, r[0], r[1], r[2], r[3], None, None, Some(inst.into()), None)?;
                // Black counts as transparent once the frame covers the whole window.
                let _ = DwmExtendFrameIntoClientArea(host, &MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 });
                let round = DWMWCP_ROUND;
                let _ = DwmSetWindowAttribute(host, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
                let none = DWMWA_COLOR_NONE;
                let _ = DwmSetWindowAttribute(host, DWMWA_BORDER_COLOR, &none as *const _ as _, 4);
                if glass {
                    let _ = SetWindowDisplayAffinity(host, WDA_EXCLUDEFROMCAPTURE);
                }
                match DwmRegisterThumbnail(host, HWND(*h as _)) {
                    Ok(id) => Result::Ok(Thumb { host, id }),
                    Err(e) => {
                        let _ = DestroyWindow(host);
                        Err(e)
                    }
                }
            };
            match make() {
                Ok(t) => {
                    let size = unsafe { DwmQueryThumbnailSourceSize(t.id) }.unwrap_or(SIZE { cx: 16, cy: 9 });
                    // The whole window, centred in its place.
                    let k = (r[2] as f32 / size.cx.max(1) as f32).min(r[3] as f32 / size.cy.max(1) as f32);
                    let (w, h) = ((size.cx as f32 * k) as i32, (size.cy as f32 * k) as i32);
                    let (x, y) = ((r[2] - w) / 2, (r[3] - h) / 2);
                    let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY, rcDestination: RECT { left: x, top: y, right: x + w, bottom: y + h }, fVisible: true.into(), opacity: 0, ..Default::default() };
                    unsafe {
                        let _ = DwmUpdateThumbnailProperties(t.id, &p);
                        let _ = ShowWindow(t.host, SW_SHOWNOACTIVATE);
                    }
                    self.thumbs.push(t);
                }
                Err(e) => crate::log(&format!("preview: {e}")),
            }
        }
    }

    /// Advances the animation; true while something moves.
    pub fn step(&mut self, dt: f32, reduced: bool, glass: bool) -> bool {
        if !self.visible() {
            return false;
        }
        let mut moving = false;
        if reduced {
            for s in self.rect.iter_mut().chain([&mut self.r, &mut self.show, &mut self.surface.light]) {
                moving |= s.x != s.to;
                *s = Spring::at(s.to);
            }
            (self.fade, self.live) = (1.0, 1.0);
        } else {
            for s in self.rect.iter_mut().chain([&mut self.r]) {
                moving |= s.step(dt, 420.0, 34.0, 0.05);
            }
            let (k, damp) = if self.open() { (330.0, 25.0) } else { (420.0, 41.0) };
            moving |= self.show.step(dt, k, damp, 0.003);
            moving |= self.surface.light.step(dt, 120.0, 22.0, 0.004);
            if self.fade < 1.0 {
                self.fade = (self.fade + dt / 0.16).min(1.0);
                moving = true;
            }
            if self.live < 1.0 && !self.thumbs.is_empty() {
                self.live = (self.live + dt / 0.16).min(1.0);
                moving = true;
            }
        }
        let still = self.rect.iter().all(|s| (s.x - s.to).abs() < 1.5) && self.show.x > 0.9;
        if self.open() && still && self.thumbs.is_empty() && matches!(self.content, Content::Preview(..)) {
            self.make_thumbs(glass);
            self.live = 0.0;
            moving = true;
        }
        if moving {
            for t in &self.thumbs {
                let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_OPACITY, opacity: (self.live * 255.0) as u8, ..Default::default() };
                let _ = unsafe { DwmUpdateThumbnailProperties(t.id, &p) };
            }
        }
        moving
    }

    pub fn shape(&self) -> (Shape, View) {
        let [x, y, w, h] = self.rect.map(|s| s.x);
        let base = if matches!(self.content, Content::Label(_)) { 0.8 } else { 0.55 };
        let k = base + (1.0 - base) * self.show.x;
        // Grows out of the item it belongs to.
        let from = match self.dir {
            Dir::Down => (x + w / 2.0, y - 8.0),
            Dir::Up => (x + w / 2.0, y + h + 8.0),
            Dir::Right => (x - 8.0, y + h / 2.0),
            Dir::Left => (x + w + 8.0, y + h / 2.0),
        };
        let v = View::around(k, from);
        let shape = Shape { rect: [v.x + x * k, v.y + y * k, w * k, h * k], r: self.r.x * k, alpha: (self.show.x * 1.6).clamp(0.0, 1.0), tint: if matches!(self.content, Content::Label(_)) { 0.3 } else { 1.0 }, attached: false };
        (shape, View { k, x: v.x + x * k, y: v.y + y * k })
    }

    pub fn draw(&self, m: &Model, glass: f32, dark: bool, sync: bool) -> Result<()> {
        let (shape, view) = self.shape();
        let hot = self.hot(m).map(|h| h.0);
        let (w, h) = (self.rect[2].x, self.rect[3].x);
        self.surface.frame(shape, glass, sync, |i, light| {
            i.view(view);
            draw(i, &self.content, m, (w, h), hot, light, self.fade.max(0.0), dark);
        })
    }

    /// Room this bubble needs around itself for its shadow.
    pub fn margin() -> f32 {
        SHADOW
    }
}

pub fn draw(i: &Ink, content: &Content, m: &Model, (w, h): (f32, f32), hot: Option<Act>, light: f32, a: f32, dark: bool) {
    let c = fg(light);
    let t = |s: &'static str, e: &'static str| if m.sk { s } else { e };
    let over = |act: Act| if hot == Some(act) { 0.07 } else { 0.0 };
    let button = |act: Act, r: [f32; 4], s: &str| {
        i.g.rrect(r, r[3] / 2.0, c, (0.10 + over(act)) * a);
        i.g.text(s, [r[0] + 6.0, r[1], r[2] - 12.0, r[3]], 12.0, 600, 0, c, 0.92 * a);
    };
    let buttons = content.buttons(m);
    let at = |act: Act| buttons.iter().find(|b| b.0 == act).map_or([0.0; 4], |b| b.1);
    let back = || {
        i.g.rrect(at(Act::Back), 14.0, c, 2.0 * over(Act::Back) * a);
        i.icon(icons::CHEVRON_LEFT, (21.0, 25.0), 16.0, 1.8, c, 0.9 * a);
    };
    match content {
        Content::Vpn => crate::vpn::draw(i, &m.vpn, if let Some(Act::InVpn(a)) = hot { Some(a) } else { None }, c, BLUE, a),
        Content::Label(s) => i.g.text(s, [10.0, 0.0, w - 20.0, h], 12.5, 600, 0, c, 0.96 * a),
        Content::Menu(l) => {
            for (n, (item, (y, h))) in l.iter().zip(rows(l)).enumerate() {
                if item.text.is_empty() {
                    i.g.rrect([14.0, y + h / 2.0 - 0.5, w - 28.0, 1.0], 0.5, c, 0.16 * a);
                    continue;
                }
                let on = hot == Some(Act::Item(n));
                if on {
                    i.g.rrect([6.0, y, w - 12.0, h], 9.0, BLUE, a);
                }
                let c = if on { WHITE } else { c };
                let a = if item.off { 0.4 } else { 0.96 } * a;
                if item.on {
                    i.icon(icons::CHECK, (21.0, y + h / 2.0), 13.0, 2.2, c, a);
                }
                i.g.text(&item.text, [34.0, y, w - 64.0, h], 12.5, 500, -1, c, a);
                if !item.sub.is_empty() {
                    i.icon(icons::CHEVRON_RIGHT, (w - 20.0, y + h / 2.0), 14.0, 1.8, c, 0.8 * a);
                }
            }
        }
        Content::Preview(list, name) => {
            for (n, (_, title, _)) in list.iter().enumerate() {
                let (r, x) = (at(Act::Window(n)), at(Act::Close(n)));
                let on = hot == Some(Act::Window(n)) || hot == Some(Act::Close(n));
                i.g.rrect(r, 14.0, c, if on { 0.12 } else { 0.0 } * a);
                i.g.rrect([r[0] + 4.0, 10.0, r[2] - 8.0, THUMB], 8.0, c, 0.08 * a);
                let s = if list.len() == 1 { name } else { title };
                let side = if on { 24.0 } else { 6.0 };
                i.g.text(s, [r[0] + side, THUMB + 13.0, r[2] - 2.0 * side, 22.0], 12.0, 600, 0, c, 0.95 * a);
                if on {
                    i.g.rrect([x[0] + 1.0, x[1] + 1.0, 20.0, 20.0], 10.0, c, if hot == Some(Act::Close(n)) { 0.24 } else { 0.10 } * a);
                    let (cx, cy) = (x[0] + 11.0, x[1] + 11.0);
                    i.icon("M18 6L6 18M6 6l12 12", (cx, cy), 13.0, 1.5, c, 0.9 * a);
                }
            }
        }
        Content::Control => {
            let st = &m.status;
            let tile = |act: Act, icon: &'static str, name: &str, on: Option<bool>, note: &str, more: Option<Act>| {
                let room = if more.is_some() { 76.0 } else { 54.0 };
                let r = at(act);
                i.g.rrect(r, 17.0, c, (0.09 + over(act)) * a);
                let o = on == Some(true);
                let mid = (r[0] + 26.0, r[1] + 26.0);
                i.g.rrect([mid.0 - 16.0, mid.1 - 16.0, 32.0, 32.0], 16.0, if o { BLUE } else { c }, if o { 1.0 } else { 0.13 } * a);
                i.icon(icon, mid, 16.0, 1.7, if o { WHITE } else { c }, a);
                i.g.text(name, [r[0] + 49.0, r[1] + 9.0, r[2] - room, 18.0], 12.5, 600, -1, c, 0.96 * a);
                i.g.text(note, [r[0] + 49.0, r[1] + 26.0, r[2] - room, 16.0], 11.0, 400, -1, c, 0.62 * a);
                if let Some(m) = more {
                    let q = at(m);
                    i.g.rrect([q[0] + 1.0, q[1] + 12.0, 24.0, 28.0], 9.0, c, over(m) * 2.0 * a);
                    i.icon(icons::CHEVRON_RIGHT, (q[0] + 13.0, q[1] + 26.0), 15.0, 1.7, c, 0.75 * a);
                }
            };
            let onoff = |o: Option<bool>| match o {
                Some(true) => t("Zapnuté", "On"),
                Some(false) => t("Vypnuté", "Off"),
                None => t("Nedostupné", "Not available"),
            };
            if st.wifi.is_some() {
                tile(Act::Wifi, icons::WIFI, "Wi-Fi", st.wifi, onoff(st.wifi), Some(Act::NetSettings));
            } else {
                let on = st.net != crate::status::Net::None;
                tile(Act::Wifi, m.net_icon(), t("Sieť", "Network"), Some(on), if on { "Ethernet" } else { t("Odpojené", "Offline") }, Some(Act::NetSettings));
            }
            let note = match (st.bluetooth, st.devices.first()) {
                (Some(true), Some((d, true))) => d.as_str(),
                (b, _) => onoff(b),
            };
            tile(Act::Bluetooth, m.bluetooth_icon(), "Bluetooth", st.bluetooth, note, Some(Act::Devices));
            let own = m.vpn.state.active.as_ref().map(|a| (m.vpn.state.name().unwrap_or("VPN"), a));
            let below = own.map(|(n, a)| if a.phase == ultra_vpn::model::Phase::Connected { n.to_string() } else { crate::vpn::status(a, m.sk) });
            tile(Act::Vpn, icons::SHIELD_CHECK, "VPN", Some(own.is_some() || st.vpn.is_some()), below.as_deref().or(st.vpn.as_deref()).unwrap_or(t("Nepripojené", "Not connected")), None);
            tile(Act::Airplane, icons::PLANE, t("Lietadlo", "Airplane"), st.airplane, onoff(st.airplane), None);
            let small = |act: Act, icon: &'static str, name: &str, on: bool| {
                let r = at(act);
                i.g.rrect(r, 16.0, if on { BLUE } else { c }, if on { 1.0 } else { 0.09 + over(act) } * a);
                let ink = if on { WHITE } else { c };
                i.icon(icon, (r[0] + r[2] / 2.0, r[1] + 24.0), 20.0, 1.6, ink, 0.95 * a);
                i.g.text(name, [r[0] - 2.0, r[1] + 42.0, r[2] + 4.0, 14.0], 10.0, 600, 0, ink, 0.88 * a);
            };
            let mic = st.mic_muted.map(|m| !m);
            small(Act::Night, icons::SUNSET, t("Nočné svetlo", "Night light"), false);
            small(Act::Dark, icons::MOON, t("Tmavý režim", "Dark mode"), dark);
            small(Act::Mic, if mic == Some(true) { icons::MIC } else { icons::MIC_OFF }, t("Mikrofón", "Mic"), mic == Some(true));
            small(Act::Access, icons::PERSON, t("Prístupnosť", "Accessibility"), false);
            small(Act::Share, icons::SHARE, t("Zdieľanie", "Sharing"), false);
            small(Act::Shot, icons::CAMERA, t("Snímka", "Screenshot"), false);
            small(Act::Lock, icons::LOCK, t("Zamknúť", "Lock"), false);
            small(Act::Settings, icons::SETTINGS, t("Nastavenia", "Settings"), false);

            let r = at(Act::Volume);
            i.g.rrect(r, 17.0, c, 0.09 * a);
            i.icon(m.volume_icon(), (r[0] + 21.0, r[1] + 21.0), 17.0, 1.6, c, 0.95 * a);
            let v = m.volume.map_or(0.0, |v| if v.1 { 0.0 } else { v.0 });
            let bar = [TRACK.0, r[1] + 17.5, TRACK.1, 7.0];
            i.g.rrect(bar, 3.5, c, 0.18 * a);
            i.g.rrect([bar[0], bar[1], (bar[2] * v).max(7.0), 7.0], 3.5, c, 0.92 * a);
            let k = if hot == Some(Act::Volume) { 9.5 } else { 8.0 };
            i.g.rrect([bar[0] + (bar[2] - 8.0) * v + 4.0 - k, bar[1] + 3.5 - k, 2.0 * k, 2.0 * k], k, [0.0; 3], 0.18 * a);
            i.g.rrect([bar[0] + (bar[2] - 8.0) * v + 5.0 - k, bar[1] + 4.5 - k, 2.0 * k - 2.0, 2.0 * k - 2.0], k, WHITE, a);
            let r = at(Act::Outputs);
            i.g.rrect([r[0] + 3.0, r[1] + 6.0, 30.0, 30.0], 10.0, c, (0.10 + 2.0 * over(Act::Outputs)) * a);
            i.icon(icons::SPEAKER, (r[0] + 18.0, r[1] + 21.0), 16.0, 1.6, c, 0.95 * a);
        }
        Content::Bluetooth => {
            let on = m.status.bluetooth == Some(true);
            back();
            i.g.text("Bluetooth", [38.0, 12.0, 150.0, 26.0], 14.0, 600, -1, c, a);
            let r = at(Act::Bluetooth);
            i.g.rrect(r, 13.0, if on { BLUE } else { c }, if on { 1.0 } else { 0.22 } * a);
            i.g.rrect([r[0] + if on { 20.0 } else { 2.0 }, r[1] + 2.0, 22.0, 22.0], 11.0, WHITE, a);
            if m.status.devices.is_empty() {
                let s = if on { t("Žiadne spárované zariadenie", "No paired device") } else { t("Vypnuté", "Off") };
                i.g.text(s, [16.0, 48.0, w - 32.0, 30.0], 12.5, 400, -1, c, 0.62 * a);
            }
            for (n, (d, on)) in m.status.devices.iter().take(6).enumerate() {
                let y = 48.0 + 30.0 * n as f32;
                i.icon(icons::BLUETOOTH, (25.0, y + 15.0), 15.0, 1.6, if *on { BLUE } else { c }, if *on { 1.0 } else { 0.5 } * a);
                i.g.text(d, [42.0, y, w - if *on { 128.0 } else { 58.0 }, 30.0], 12.5, if *on { 600 } else { 500 }, -1, c, if *on { 0.95 } else { 0.62 } * a);
                if *on {
                    i.g.text(t("Pripojené", "Connected"), [w - 84.0, y, 68.0, 30.0], 11.5, 500, 1, c, 0.62 * a);
                }
            }
            button(Act::BluetoothSettings, at(Act::BluetoothSettings), t("Nastavenia Bluetooth", "Bluetooth settings"));
        }
        Content::Outputs => {
            back();
            i.g.text(t("Výstup zvuku", "Sound output"), [38.0, 12.0, 220.0, 26.0], 14.0, 600, -1, c, a);
            if m.status.outputs.is_empty() {
                i.g.text(t("Žiadne zariadenie", "No device"), [16.0, 48.0, w - 32.0, 30.0], 12.5, 400, -1, c, 0.62 * a);
            }
            for (n, o) in m.status.outputs.iter().take(6).enumerate() {
                let r = at(Act::Output(n));
                i.g.rrect(r, 11.0, c, (if o.on { 0.10 } else { 0.0 } + over(Act::Output(n))) * a);
                i.icon(icons::SPEAKER, (r[0] + 19.0, r[1] + 17.0), 16.0, 1.5, if o.on { BLUE } else { c }, 0.95 * a);
                i.g.text(&o.name, [r[0] + 38.0, r[1], r[2] - 72.0, r[3]], 12.5, 600, -1, c, 0.95 * a);
                if o.on {
                    i.icon(icons::CHECK, (r[0] + r[2] - 18.0, r[1] + 17.0), 15.0, 2.0, BLUE, a);
                }
            }
            button(Act::SoundSettings, at(Act::SoundSettings), t("Nastavenia zvuku", "Sound settings"));
        }
        Content::Weather => match &m.weather {
            Some(Weather::Ready(hours)) => {
                let (icon, text) = describe(&hours[0].symbol, m.sk);
                i.g.text(&degrees(hours[0].temp), [18.0, 12.0, 120.0, 46.0], 36.0, 300, -1, c, a);
                i.icon(icon, (w - 40.0, 36.0), 34.0, 2.0, c, a);
                i.g.text(text, [18.0, 56.0, w - 36.0, 20.0], 13.0, 600, -1, c, 0.9 * a);
                i.g.rrect([18.0, 84.0, w - 36.0, 1.0], 0.5, c, 0.16 * a);
                let step = (w - 28.0) / 6.0;
                for (n, x) in hours.iter().skip(1).take(6).enumerate() {
                    let left = 14.0 + step * n as f32;
                    i.g.text(&format!("{:02}", x.hour), [left, 91.0, step, 16.0], 11.0, 500, 0, c, 0.62 * a);
                    i.icon(describe(&x.symbol, m.sk).0, (left + step / 2.0, 119.0), 18.0, 1.5, c, 0.95 * a);
                    i.g.text(&degrees(x.temp), [left, 132.0, step, 18.0], 12.5, 600, 0, c, 0.95 * a);
                }
                i.g.text("MET Norway, CC BY 4.0", [18.0, h - 26.0, w - 36.0, 16.0], 10.0, 400, -1, c, 0.5 * a);
            }
            Some(Weather::NoPlace) => {
                i.g.text(t("Počasie nevie, kde si", "The weather needs your location"), [16.0, 14.0, w - 32.0, 32.0], 12.5, 600, 0, c, 0.95 * a);
                button(Act::LocationSettings, at(Act::LocationSettings), t("Povoliť polohu", "Allow location"));
            }
            s => {
                let s = if *s == Some(Weather::Failed) { t("Predpoveď sa nepodarilo načítať", "The forecast could not be loaded") } else { t("Načítavam predpoveď…", "Loading the forecast…") };
                i.g.text(s, [16.0, 0.0, w - 32.0, h], 12.5, 600, 0, c, 0.9 * a);
            }
        },
    }
}

pub fn register_class(proc: WNDPROC) -> Result<()> {
    unsafe {
        RegisterClassW(&WNDCLASSW { lpfnWndProc: proc, hInstance: GetModuleHandleW(None)?.into(), lpszClassName: THUMB_CLASS, hCursor: LoadCursorW(None, IDC_ARROW)?, hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_lie_inside_their_bubble() {
        let mut m = Model::default();
        m.status.devices = vec![("AirPods".into(), true); 9];
        m.status.outputs = vec![Default::default(); 9];
        m.weather = Some(Weather::NoPlace);
        let wins = vec![(1, "a".into(), 1.7), (2, "b".into(), 0.4), (3, "c".into(), 9.0)];
        for c in [Content::Control, Content::Outputs, Content::Bluetooth, Content::Weather, Content::Preview(wins, "App".into())] {
            let (w, h, _) = c.size(&m, |_, _, _| 50.0);
            let b = c.buttons(&m);
            assert!(!b.is_empty());
            for (act, r) in b {
                assert!(r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= w && r[1] + r[3] <= h, "{act:?} {r:?} in {w}x{h}");
            }
        }
    }
}
