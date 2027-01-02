//! The bubble that belongs to an item: its name, window previews or a small panel.
use crate::{
    modes::FOR,
    bar::{degrees, fg, Model},
    controls::{self, *},
    draw::*,
    icons,
    peek::{Peeks, Pixels},
    surface::{Shape, Surface, Tile},
    weather::{describe, Weather},
};
use std::{collections::HashMap, sync::Arc};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::MARGINS, Input::KeyboardAndMouse, WindowsAndMessaging::*},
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
    /// Has a submenu that is not read yet.
    pub more: bool,
    /// In front of the text.
    pub icon: Option<Arc<Pixels>>,
}
impl Item {
    pub fn new(id: u32, text: &str, on: bool) -> Item {
        Item { id, text: text.into(), on, ..Default::default() }
    }
    /// A submenu of a few short entries opens beside the menu while the pointer is on its row.
    /// A larger one, or one with submenus of its own, takes the menu's place after a click.
    pub fn small(&self) -> bool {
        (1..=8).contains(&self.sub.len()) && self.sub.iter().all(|i| i.sub.is_empty() && i.text.chars().count() <= 28)
    }
}
const ROW: f32 = 28.0;
const LINE: f32 = 9.0;
/// Between a menu and its submenu.
const BESIDE: f32 = 6.0;
/// Side of the picture in front of a row.
const PICTURE: f32 = 16.0;
/// Where the text of the rows begins: all move in when one has a picture.
fn indent(list: &[Item]) -> f32 {
    if list.iter().any(|i| i.icon.is_some()) { 40.0 } else { 34.0 }
}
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
    Network,
    Outputs,
    /// How long the computer stays awake.
    Awake,
    /// The modes and how long the chosen one stays.
    Modes,
    /// The outputs of the program `Model::mix_of`.
    AppOutput,
    Weather,
    Vpn,
    /// Notifications, watch and calendar, and the page that adds calendars.
    Day,
    Calendars,
    /// The icons behind the arrow of the bar.
    Tray,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Wifi,
    /// The list of networks.
    Network,
    Join(usize),
    NetSettings,
    Bluetooth,
    /// The list of devices.
    Devices,
    Vpn,
    /// Inside the page of the VPN.
    InVpn(crate::vpn::Act),
    /// Inside the panel of the clock.
    InDay(crate::day::Act),
    VpnMenu,
    Airplane,
    Night,
    /// Keeps the computer from going to sleep.
    Awake,
    /// Opens the choice of how long, and one of `AWAKE`.
    AwakeMenu,
    AwakeFor(usize),
    /// Turns the last mode on, or the present one off; opens the list, one of it, and how long.
    Mode,
    ModeMenu,
    ModeOn(usize),
    ModeFor(usize),
    ModeSettings,
    /// The task manager.
    Tasks,
    Share,
    Mic,
    Dark,
    Access,
    Shot,
    Volume,
    Mute,
    Bright,
    /// The list of sound outputs.
    Outputs,
    Output(usize),
    /// Volume, sound at all, and the list of outputs of a program.
    AppVolume(usize),
    AppMute(usize),
    AppTo(usize),
    /// 0 is where everything goes, then the outputs.
    AppOutput(usize),
    SoundSettings,
    Back,
    Settings,
    Lock,
    BluetoothSettings,
    LocationSettings,
    Item(usize),
    Window(usize),
    Close(usize),
    Tray(usize),
    Play,
    Prev,
    Next,
}
/// Direction in which the bubble opens.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dir {
    Down,
    Up,
    Right,
    Left,
}

pub const THUMB: f32 = 112.0;
const SHADOW: f32 = 22.0;
/// Places in the control centre: a wide tile, a small one, a slider.
fn wide(c: f32, r: f32) -> [f32; 4] {
    [12.0 + c * 152.0, 12.0 + r * 60.0, 144.0, 52.0]
}
/// The wide tiles, icon and body of each; the last one goes across.
const WIDE: [(Act, Act); 7] = [(Act::Wifi, Act::Network), (Act::Bluetooth, Act::Devices), (Act::Vpn, Act::VpnMenu), (Act::Airplane, Act::Airplane), (Act::Awake, Act::AwakeMenu), (Act::Tasks, Act::Tasks), (Act::Mode, Act::ModeMenu)];
fn wide_at(n: usize) -> [f32; 4] {
    let [x, y, w, h] = wide((n % 2) as f32, (n / 2) as f32);
    [x, y, if n + 1 == WIDE.len() { 296.0 } else { w }, h]
}
/// Where the small tiles begin.
const UNDER: f32 = 252.0;
fn small(c: f32, r: f32) -> [f32; 4] {
    [12.0 + c * 76.0, UNDER + r * (SMALL + GAP), 68.0, SMALL]
}
/// The control centre like that of Windows: width, height of the card of the player and of a row
/// with a slider.
const WIN: f32 = 344.0;
const CARD: f32 = 160.0;
const THICK: f32 = 52.0;
/// Where the box below the card begins, and the place of a tile in it.
fn below(m: &Model) -> f32 {
    if m.player.is_some() { CARD + 10.0 } else { 0.0 }
}
fn cell(m: &Model, n: usize) -> [f32; 4] {
    [22.0 + 104.0 * (n % 3) as f32, below(m) + 24.0 + 88.0 * (n / 3) as f32, 92.0, 46.0]
}
/// The line between its tiles and its sliders.
fn cut(m: &Model) -> f32 {
    across_at(m)[1] + 62.0
}
/// The mode has a tile across all columns, below the others.
fn across_at(m: &Model) -> [f32; 4] {
    [22.0, below(m) + 20.0 + 88.0 * CELLS.len().div_ceil(3) as f32 + 2.0, 300.0, 52.0]
}
/// The same as in the look of the Mac, in the same order. Icon and body of each tile.
const CELLS: [(Act, Act); 12] = [(Act::Wifi, Act::Network), (Act::Bluetooth, Act::Devices), (Act::Vpn, Act::VpnMenu), (Act::Airplane, Act::Airplane), (Act::Awake, Act::AwakeMenu), (Act::Tasks, Act::Tasks), (Act::Night, Act::Night), (Act::Dark, Act::Dark), (Act::Mic, Act::Mic), (Act::Access, Act::Access), (Act::Share, Act::Share), (Act::Shot, Act::Shot)];
/// How long the computer can be kept awake, in minutes; `None` until it is switched off.
pub const AWAKE: [Option<u32>; 7] = [None, Some(15), Some(30), Some(60), Some(120), Some(300), Some(480)];
fn remaining(min: u32, sk: bool) -> String {
    let time = if min < 60 { format!("{min} min") } else if min % 60 == 0 { format!("{} h", min / 60) } else { format!("{} h {} min", min / 60, min % 60) };
    if sk { format!("Ešte {time}") } else { format!("{time} left") }
}
/// The line with the lock and the settings at the bottom of it.
const FOOT: f32 = 48.0;
/// The menu behind the arrow: how many icons are in a row, and their size.
fn across(m: &Model) -> usize {
    match m.tray.len() {
        n @ 0..=4 => n.max(3),
        5..=12 => 4,
        n => (n as f32).sqrt().ceil().min(8.0) as usize,
    }
}
const PLACE: f32 = 42.0;

/// Brightness only where it can be set.
fn sliders(m: &Model) -> (Option<[f32; 4]>, [f32; 4]) {
    if m.win_panel {
        let at = |n: f32| [12.0, cut(m) + 6.0 + THICK * n, WIN - 24.0, THICK];
        return if m.bright.is_some() { (Some(at(0.0)), at(1.0)) } else { (None, at(0.0)) };
    }
    let at = |n: f32| [12.0, UNDER + 2.0 * (SMALL + GAP) + n * (SLIDER + GAP), 296.0, SLIDER];
    if m.bright.is_some() { (Some(at(0.0)), at(1.0)) } else { (None, at(0.0)) }
}
/// The slider above the sound devices.
const OUT: [f32; 4] = [6.0, 22.0, 288.0, SLIDER];
/// Lists of outputs show this many.
const DEVICES: usize = 6;
fn devices(m: &Model) -> usize {
    m.status.outputs.len().min(DEVICES)
}
/// The place of program `n` below the devices, and how many there is room for.
fn level(m: &Model, n: usize) -> [f32; 4] {
    [8.0, 86.0 + 36.0 * devices(m).max(1) as f32 + 28.0 + LEVEL * n as f32, 284.0, LEVEL]
}
fn levels(m: &Model) -> usize {
    m.mix.apps.len().min(if devices(m) > 4 { 4 } else { crate::mixer::MOST })
}
fn icon_part(r: [f32; 4]) -> [f32; 4] {
    [r[0], r[1], controls::ICON, r[3]]
}
/// The choices of how long, below the modes; the one after the last is where they end.
fn mode_time(m: &Model, n: usize) -> [f32; 4] {
    [8.0, 48.0 + 34.0 * m.modes.list.len().max(1) as f32 + 14.0 + 34.0 * n as f32, 248.0, 32.0]
}
/// Lines of the list of networks: the cable, then what is in the air.
fn lines(m: &Model) -> usize {
    (m.status.net == crate::status::Net::Cable) as usize + m.status.networks.len().min(6)
}

impl Content {
    pub fn is_panel(&self) -> bool {
        matches!(self, Content::Control | Content::Bluetooth | Content::Network | Content::Outputs | Content::AppOutput | Content::Awake | Content::Modes | Content::Weather | Content::Vpn | Content::Day | Content::Calendars | Content::Tray | Content::Menu(_))
    }
    /// Width, height and corner radius.
    pub fn size(&self, m: &Model, text: impl Fn(&str, f32, i32) -> f32) -> (f32, f32, f32) {
        match self {
            Content::Menu(l) => {
                let w = l.iter().map(|i| text(&i.text, 12.5, 500)).fold(0.0, f32::max);
                ((w + 34.0 + indent(l)).clamp(150.0, 360.0), rows(l).map(|r| r.1).sum::<f32>() + 14.0, 16.0)
            }
            Content::Label(s) => (text(s, 12.5, 600).min(340.0) + 24.0, 28.0, 14.0),
            Content::Preview(w, _) => (w.iter().map(|w| thumb_width(w.2) + 10.0).sum::<f32>() + 10.0, THUMB + 42.0, 18.0),
            Content::Vpn => m.vpn.size(),
            Content::Day | Content::Calendars => m.day.size(*self == Content::Calendars),
            Content::Tray => (PLACE * across(m) as f32 + 16.0, PLACE * m.tray.len().max(1).div_ceil(across(m)) as f32 + 34.0, 18.0),
            Content::Control if m.win_panel => (WIN, sliders(m).1[1] + THICK + 6.0 + FOOT, 22.0),
            Content::Control => (320.0, sliders(m).1[1] + SLIDER + 12.0, 28.0),
            Content::Network => (264.0, 104.0 + 32.0 * lines(m).max(1) as f32, 24.0),
            Content::Outputs => (300.0, if levels(m) > 0 { level(m, levels(m))[1] + 6.0 } else { 90.0 + 36.0 * devices(m).max(1) as f32 } + 54.0, 24.0),
            Content::Awake => (264.0, 58.0 + 34.0 * AWAKE.len() as f32, 24.0),
            Content::Modes => (264.0, mode_time(m, FOR)[1] + 6.0 + if m.modes.refused { 36.0 } else { 0.0 } + 48.0, 24.0),
            Content::AppOutput => (300.0, 60.0 + 36.0 * (devices(m) + 1) as f32, 24.0),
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
            Content::Day | Content::Calendars => m.day.buttons(*self == Content::Calendars).into_iter().map(|(a, r)| (Act::InDay(a), r)).collect(),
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
            Content::Tray => (0..m.tray.len()).map(|n| (Act::Tray(n), [8.0 + PLACE * (n % across(m)) as f32, 8.0 + PLACE * (n / across(m)) as f32, PLACE, PLACE])).collect(),
            Content::Control if m.win_panel => {
                let mut v = vec![];
                if m.player.is_some() {
                    v.extend([Act::Prev, Act::Play, Act::Next].into_iter().enumerate().map(|(n, a)| (a, [102.0 + 58.0 * n as f32, CARD - 50.0, 44.0, 40.0])));
                }
                for (n, (icon, body)) in CELLS.into_iter().enumerate() {
                    let r = cell(m, n);
                    if icon != body {
                        v.push((icon, [r[0], r[1], r[2] / 2.0, r[3]]));
                    }
                    v.push((body, r));
                }
                let r = across_at(m);
                v.extend([(Act::Mode, icon_part(r)), (Act::ModeMenu, r)]);
                let (bright, s) = sliders(m);
                let on = |r: [f32; 4]| [r[0] + 38.0, r[1] + 6.0, r[2] - 76.0, r[3] - 12.0];
                v.extend(bright.map(|r| (Act::Bright, on(r))));
                v.extend([(Act::Volume, on(s)), (Act::Mute, [s[0] - 2.0, s[1] + 8.0, 38.0, 36.0]), (Act::Outputs, [s[0] + s[2] - 38.0, s[1] + 8.0, 42.0, 36.0])]);
                v.extend([(Act::Lock, WIN - 92.0), (Act::Settings, WIN - 50.0)].map(|(a, x)| (a, [x, s[1] + THICK + 12.0, 38.0, 36.0])));
                v
            }
            Content::Control => {
                // What lies on top of another button comes before it.
                let mut v = vec![];
                for (n, (icon, body)) in WIDE.into_iter().enumerate() {
                    let r = wide_at(n);
                    if icon != body {
                        v.push((icon, icon_part(r)));
                    }
                    v.push((body, r));
                }
                for (n, act) in [Act::Night, Act::Dark, Act::Mic, Act::Access, Act::Share, Act::Shot, Act::Lock, Act::Settings].into_iter().enumerate() {
                    v.push((act, small((n % 4) as f32, (n / 4) as f32)));
                }
                let (bright, sound) = sliders(m);
                v.extend(bright.map(|r| (Act::Bright, slides(r))));
                v.extend([(Act::Volume, slides(sound)), (Act::Outputs, sound)]);
                v
            }
            Content::Network => {
                let h = self.size(m, |_, _, _| 0.0).1;
                let mut v = vec![(Act::Back, [8.0, 11.0, 28.0, 28.0]), (Act::NetSettings, [12.0, h - 46.0, 240.0, 34.0])];
                if m.status.wifi.is_some() {
                    v.push((Act::Wifi, [206.0, 12.0, 44.0, 26.0]));
                }
                let first = lines(m) - m.status.networks.len().min(6);
                v.extend((0..m.status.networks.len().min(6)).map(|i| (Act::Join(i), [8.0, 46.0 + 32.0 * (first + i) as f32, 248.0, 30.0])));
                v
            }
            Content::Bluetooth => {
                let h = self.size(m, |_, _, _| 0.0).1;
                vec![(Act::Back, [8.0, 11.0, 28.0, 28.0]), (Act::Bluetooth, [206.0, 12.0, 44.0, 26.0]), (Act::BluetoothSettings, [12.0, h - 46.0, 240.0, 34.0])]
            }
            Content::Outputs => {
                let (n, h) = (devices(m), self.size(m, |_, _, _| 0.0).1);
                let mut v = vec![(Act::Back, [8.0, 11.0, 28.0, 28.0]), (Act::SoundSettings, [12.0, h - 46.0, 276.0, 34.0])];
                if m.volume.is_some() {
                    v.extend([(Act::Mute, [242.0, 12.0, 44.0, 26.0]), (Act::Volume, slides(OUT))]);
                }
                v.extend((0..n).map(|i| (Act::Output(i), [8.0, 86.0 + 36.0 * i as f32, 284.0, 34.0])));
                for i in 0..levels(m) {
                    let (slide, more) = controls::level_parts(level(m, i));
                    v.extend([(Act::AppMute(i), controls::portrait(level(m, i))), (Act::AppVolume(i), slide), (Act::AppTo(i), more)]);
                }
                v
            }
            Content::Awake => {
                let mut v = vec![(Act::Back, [8.0, 11.0, 28.0, 28.0]), (Act::Awake, [206.0, 12.0, 44.0, 26.0])];
                v.extend((0..AWAKE.len()).map(|i| (Act::AwakeFor(i), [8.0, 48.0 + 34.0 * i as f32, 248.0, 32.0])));
                v
            }
            Content::Modes => {
                let h = self.size(m, |_, _, _| 0.0).1;
                let mut v = vec![(Act::Back, [8.0, 11.0, 28.0, 28.0]), (Act::Mode, [206.0, 12.0, 44.0, 26.0]), (Act::ModeSettings, [12.0, h - 46.0, 240.0, 34.0])];
                v.extend((0..m.modes.list.len()).map(|i| (Act::ModeOn(i), [8.0, 48.0 + 34.0 * i as f32, 248.0, 32.0])));
                v.extend((0..FOR).map(|i| (Act::ModeFor(i), mode_time(m, i))));
                v
            }
            Content::AppOutput => {
                let mut v = vec![(Act::Back, [8.0, 11.0, 28.0, 28.0])];
                v.extend((0..=devices(m)).map(|i| (Act::AppOutput(i), [8.0, 48.0 + 36.0 * i as f32, 284.0, 34.0])));
                v
            }
            Content::Weather if m.weather == Some(Weather::NoPlace) => vec![(Act::LocationSettings, [12.0, 58.0, 240.0, 34.0])],
            Content::Weather => vec![],
        }
    }
}

/// Which buttons are switched on.
pub fn lit(act: Act, m: &Model, dark: bool) -> bool {
    let st = &m.status;
    match act {
        Act::Wifi => st.wifi.unwrap_or(st.net != crate::status::Net::None),
        Act::Bluetooth => st.bluetooth == Some(true),
        Act::Vpn => m.vpn.on() || st.vpn.is_some(),
        Act::InVpn(a) => m.vpn.lit(a),
        Act::Airplane => st.airplane == Some(true),
        Act::Dark => dark,
        Act::Mute => m.volume.is_some_and(|v| !v.1),
        Act::Mic => st.mic_muted == Some(false),
        Act::Awake => m.awake,
        Act::Mode => m.modes.on.is_some(),
        Act::AppMute(i) => m.mix.apps.get(i).is_some_and(|a| !a.muted),
        _ => false,
    }
}
/// A device without the name of its driver, which stands in brackets.
fn short(name: &str) -> &str {
    name.split(" (").next().unwrap_or("")
}
/// Pictures of a window in a preview and how far the sharp one has come in.
pub type Still = (Option<windows::Win32::Graphics::Direct2D::ID2D1Bitmap1>, Option<windows::Win32::Graphics::Direct2D::ID2D1Bitmap1>, f32);

/// Wide enough for a maximized window and for one across an ultrawide screen.
fn thumb_width(aspect: f32) -> f32 {
    (THUMB * aspect).clamp(84.0, 290.0)
}
/// The part of a window that fills a place of `w` by `h`, cut like `Ink::cover` cuts the picture
/// under it: the two must lie exactly over each other.
fn filling(size: SIZE, w: i32, h: i32) -> RECT {
    let (cx, cy) = (size.cx.max(1) as f32, size.cy.max(1) as f32);
    let k = (w as f32 / cx).max(h as f32 / cy).max(1e-6);
    let (sw, sh) = (((w as f32 / k).round()).clamp(1.0, cx) as i32, ((h as f32 / k).round()).clamp(1.0, cy) as i32);
    let (x, y) = ((size.cx.max(1) - sw) / 2, (size.cy.max(1) - sh) / 2);
    RECT { left: x, top: y, right: x + sw, bottom: y + sh }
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
    /// One box of glass, or loose tiles.
    boxed: Spring,
    /// What a panel showed before, its size and buttons, until it has faded.
    old: Option<(Content, (f32, f32), Feels<Act>)>,
    feels: Feels<Act>,
    /// The slider that is held; the pointer may leave it.
    pub held: Option<Act>,
    /// Stays marked while the pointer is elsewhere: the row a submenu beside this one belongs to.
    pub keep: Option<Act>,
    down: Option<Act>,
    /// A switch that is held, where it was taken and whether it has been dragged since.
    pull: Option<(Act, [f32; 4], f32, bool)>,
    /// Latest pictures of windows, and how sharp each is already. A second look starts sharp.
    pub peeks: Peeks,
    clear: HashMap<isize, f32>,
    pub pointer: (f32, f32),
    pub inside: bool,
    shown: bool,
}

pub const THUMB_CLASS: PCWSTR = w!("UltraBarThumb");

impl Pop {
    pub fn new(render: HWND, input: HWND) -> Pop {
        Pop { surface: Surface::new(render), input, content: Content::Label(String::new()), rect: [Spring::at(0.0); 4], r: Spring::at(14.0), show: Spring::at(0.0), fade: 1.0, live: 0.0, dir: Dir::Up, thumbs: vec![], boxed: Spring::at(1.0), old: None, feels: Default::default(), held: None, keep: None, down: None, pull: None, peeks: Default::default(), clear: Default::default(), pointer: (0.0, 0.0), inside: false, shown: false }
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
                self.old = (!fresh && content.is_panel() && self.content.is_panel()).then(|| (self.content.clone(), (self.rect[2].x, self.rect[3].x), self.feels.clone()));
            }
            self.thumbs.clear();
            // Known by their address, which another picture may get once they are gone.
            self.surface.keep(|k| !k.starts_with("row:"));
            self.content = content;
        }
        let boxed = (self.content != Content::Control) as u8 as f32;
        if fresh { self.boxed = Spring::at(boxed) } else { self.boxed.to = boxed }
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
            if self.held.take().is_some() | self.pull.take().is_some() {
                let _ = unsafe { KeyboardAndMouse::ReleaseCapture() };
            }
            self.down = None;
            self.feels.up();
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

    /// Opens as the submenu of row `n` of `menu`, its first line level with the row, on whichever
    /// side has room. False if neither has.
    pub fn open_beside(&mut self, menu: &Pop, n: usize, m: &Model) -> bool {
        let (Content::Menu(list), Some(ink)) = (&menu.content, &self.surface.ink) else { return false };
        let (Some(item), Some((y, _))) = (list.get(n), rows(list).nth(n)) else { return false };
        let content = Content::Menu(item.sub.clone());
        let (w, h, _) = content.size(m, |s, z, b| ink.g.text_width(s, z, b));
        let (r, room, mid) = (menu.target(), ink.g.w as f32 / self.surface.s - 8.0, h / 2.0 - 7.0);
        let (right, left) = (r[0] + r[2] + BESIDE, r[0] - BESIDE);
        let (x, dir) = if right + w <= room { (right, Dir::Right) } else if left - w >= 8.0 { (left, Dir::Left) } else { return false };
        self.open_at(content, m, (x, r[1] + y + mid), dir, true);
        true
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

    /// Value for the pointer on a slider; all of them lie in one column.
    pub fn slider(&self, m: &Model) -> f32 {
        let r = match self.held {
            Some(Act::AppVolume(i)) => level(m, i),
            _ if self.content == Content::Outputs => OUT,
            _ => sliders(m).1,
        };
        slid(r, self.pointer.0)
    }
    /// How far a dragged switch is on.
    fn pulled(&self, r: [f32; 4]) -> f32 {
        ((self.pointer.0 - r[0] - 13.0) / (r[2] - 26.0)).clamp(0.0, 1.0)
    }
    /// Something is held, so the pointer may be anywhere.
    pub fn holding(&self) -> bool {
        self.held.is_some() || self.pull.is_some()
    }
    /// The button went down on whatever is under the pointer.
    pub fn press(&mut self, m: &Model) -> Option<Act> {
        let hot = self.hot(m);
        self.down = hot.map(|h| h.0);
        if let Some((a, r)) = hot {
            self.feels.down(a);
            if (r[2], r[3]) == SWITCH {
                self.pull = Some((a, r, self.pointer.0, false));
                unsafe { KeyboardAndMouse::SetCapture(self.input) };
            }
            if matches!(a, Act::Volume | Act::Bright | Act::AppVolume(_)) {
                self.held = Some(a);
                // Goes on when the pointer slips off.
                unsafe { KeyboardAndMouse::SetCapture(self.input) };
            }
        }
        self.surface.dirty = true;
        self.down
    }
    /// Let go: the button, if the pointer is still on the one it went down on.
    pub fn release(&mut self, m: &Model) -> Option<Act> {
        self.feels.up();
        self.surface.dirty = true;
        let down = self.down.take();
        let (held, pull) = (self.held.take(), self.pull.take());
        if held.is_some() || pull.is_some() {
            let _ = unsafe { KeyboardAndMouse::ReleaseCapture() };
            let (p, r) = (self.pointer, self.target());
            self.inside = p.0 >= 0.0 && p.1 >= 0.0 && p.0 < r[2] && p.1 < r[3];
            match pull {
                // Dragged: it stays on the side it was let go on.
                Some((a, r, _, true)) => return ((self.pulled(r) > 0.5) != lit(a, m, m.status.dark)).then_some(a),
                Some(_) => {}
                None => return None,
            }
        }
        self.hot(m).map(|h| h.0).filter(|a| down == Some(*a))
    }
    /// Forgets the pictures of windows that are gone.
    pub fn forget(&mut self, alive: impl Fn(isize) -> bool) {
        self.peeks.retain(&alive);
        self.clear.retain(|h, _| alive(*h));
        self.surface.keep(|k| !k.starts_with("pee") || k[5..].parse().is_ok_and(|h| self.peeks.get(h).is_some()));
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
                    let _ = SetWindowDisplayAffinity(host, crate::capture::affinity(true));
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
                    let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_VISIBLE | DWM_TNP_OPACITY, rcDestination: RECT { left: 0, top: 0, right: r[2], bottom: r[3] }, rcSource: filling(size, r[2], r[3]), fVisible: true.into(), opacity: 0, ..Default::default() };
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
    pub fn step(&mut self, dt: f32, reduced: bool, glass: bool, m: &Model) -> bool {
        if !self.visible() {
            return false;
        }
        // While a slider is held it stays the one under the pointer.
        let hot = self.held.or(self.pull.map(|p| p.0)).or(self.hot(m).map(|h| h.0)).or(self.keep);
        let now = self.content.buttons(m).into_iter().map(|b| (b.0, lit(b.0, m, m.status.dark)));
        let mut moving = self.feels.step(dt, reduced, now, hot);
        if let Some((a, r, from, moved)) = &mut self.pull {
            *moved |= (self.pointer.0 - *from).abs() > 3.0;
            if let (a, r, true) = (*a, *r, *moved) {
                let v = self.pulled(r);
                self.feels.pull(a, v);
                moving = true;
            }
        }
        if let Content::Preview(list, _) = &self.content {
            for h in list.iter().map(|w| w.0).filter(|h| self.peeks.get(*h).is_some_and(|p| p.sharp.is_some())) {
                let v = self.clear.entry(h).or_insert(0.0);
                if *v < 1.0 {
                    *v = if reduced { 1.0 } else { (*v + dt / 0.28).min(1.0) };
                    moving = true;
                }
            }
        }
        if reduced {
            for s in self.rect.iter_mut().chain([&mut self.boxed, &mut self.r, &mut self.show, &mut self.surface.light]) {
                moving |= s.x != s.to;
                *s = Spring::at(s.to);
            }
            (self.fade, self.live, self.old) = (1.0, 1.0, None);
        } else {
            for s in self.rect.iter_mut().chain([&mut self.r]) {
                moving |= s.step(dt, 420.0, 34.0, 0.05);
            }
            let (k, damp) = if self.open() { (330.0, 25.0) } else { (420.0, 41.0) };
            moving |= self.show.step(dt, k, damp, 0.003);
            moving |= self.boxed.step(dt, 260.0, 32.0, 0.004);
            moving |= self.surface.light.step(dt, 120.0, 22.0, 0.004);
            if self.fade < 1.0 {
                self.fade = (self.fade + dt / if self.old.is_some() { 0.30 } else { 0.16 }).min(1.0);
                moving = true;
            } else {
                self.old = None;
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

    pub fn draw(&self, m: &Model, glass: f32, sync: bool) -> Result<()> {
        let (shape, view) = self.shape();
        let (w, h) = (self.rect[2].x, self.rect[3].x);
        let still: Vec<Still> = match &self.content {
            Content::Preview(l, _) => l.iter().map(|(h, ..)| {
                let Some(p) = self.peeks.get(*h) else { return (None, None, 0.0) };
                let pic = |k: &str, px| self.surface.bitmap(&format!("{k}{h}"), p.rev, px);
                (p.sharp.as_ref().and_then(|s| pic("peek:", s)), pic("peed:", &p.dim), self.clear.get(h).copied().unwrap_or(0.0))
            }).collect(),
            Content::Menu(l) if l.iter().any(|i| i.icon.is_some()) => l.iter().map(|i| {
                (i.icon.as_ref().and_then(|p| self.surface.bitmap(&format!("row:{:p}", Arc::as_ptr(p)), 0, p)), None, 1.0)
            }).collect(),
            Content::Tray => m.tray.iter().map(|t| (crate::bar::tray_picture(&self.surface, t), None, 1.0)).collect(),
            Content::Control => m.player.iter().filter(|_| m.win_panel).map(|p| {
                let pic = |k: &str, px: &Option<Arc<Pixels>>| px.as_ref().and_then(|x| self.surface.bitmap(k, p.rev, x));
                (pic("player", &p.icon), pic("cover", &p.art), 1.0)
            }).collect(),
            Content::Outputs => m.mix.apps.iter().map(|x| (m.mix_icons.get(&x.key).and_then(|p| self.surface.bitmap(&format!("app:{}", x.key), 0, p)), None, 1.0)).collect(),
            Content::Day => m.day.pictures(|k, p| self.surface.bitmap(&format!("note:{k}"), 0, p)).into_iter().map(|b| (b, None, 1.0)).collect(),
            _ => vec![],
        };
        let paint = |i: &Ink, light: f32| {
            // The old goes first, then the new comes.
            let mut new = self.fade.max(0.0);
            if let Some((c, size, f)) = &self.old {
                i.view(view);
                draw(i, view, c, m, *size, f, light, (1.0 - new / 0.45).max(0.0), &[]);
                new = ((new - 0.35) / 0.65).max(0.0);
            }
            i.view(view);
            draw(i, view, &self.content, m, (w, h), &self.feels, light, new, &still);
        };
        let boxed = self.boxed.x.clamp(0.0, 1.0);
        if boxed >= 1.0 {
            return self.surface.frame(shape, glass, sync, paint);
        }
        let mut list = tiles(m, if self.content == Content::Control { Some(&self.feels) } else { None }, view, 1.0);
        stretch(&mut list, view, (w, h), Content::Control.size(m, |_, _, _| 0.0));
        self.surface.frame_tiles(shape, glass, boxed, &list, sync, paint)
    }

    /// Room this bubble needs around itself for its shadow.
    pub fn margin() -> f32 {
        SHADOW
    }
}

/// Fits the tiles into a panel that is still changing its size.
pub fn stretch(list: &mut [Tile], v: View, (w, h): (f32, f32), (fw, fh, _): (f32, f32, f32)) {
    let (kx, ky) = (w / fw, h / fh);
    for t in list {
        let [x, y, tw, th] = t.rect;
        t.rect = [v.x + (x - v.x) * kx, v.y + (y - v.y) * ky, tw * kx, th * ky];
    }
}
/// The glass of the control centre.
/// Without `f`, on their way from or to a box, they only show what is switched on.
pub fn tiles(m: &Model, f: Option<&Feels<Act>>, view: View, a: f32) -> Vec<Tile> {
    let still;
    let f = match f {
        Some(f) => f,
        None => {
            let mut f = Feels::default();
            f.step(0.0, true, Content::Control.buttons(m).into_iter().map(|b| (b.0, lit(b.0, m, m.status.dark))), None);
            still = f;
            &still
        }
    };
    let mut v = vec![];
    if m.win_panel {
        // The card and the box; what is in them is drawn on them.
        let (w, h, r) = Content::Control.size(m, |_, _, _| 0.0);
        let piece = |y: f32, h: f32| Tile { r: r * view.k, ..glass([0.0, y, w, h], &Feel { press: Spring::at(0.0), on: Spring::at(0.0), hover: Spring::at(0.0) }, 0.0, view, a) };
        if m.player.is_some() {
            v.push(piece(0.0, CARD));
        }
        v.push(piece(below(m), h - below(m)));
        return v;
    }
    for (n, (_, act)) in WIDE.into_iter().enumerate() {
        v.push(glass(wide_at(n), &f.get(act), 0.0, view, a));
    }
    for (act, r) in Content::Control.buttons(m) {
        if r[3] == SMALL {
            let f = f.get(act);
            v.push(glass(r, &f, f.on.x, view, a));
        }
    }
    let (bright, sound) = sliders(m);
    // Holding a slider does not press its tile.
    let calm = |act| Feel { hover: Spring::at(0.0), ..f.get(act) };
    v.extend(bright.map(|r| glass(r, &calm(Act::Back), 0.0, view, a)));
    v.push(glass(sound, &calm(Act::Outputs), 0.0, view, a));
    v
}

pub fn draw(i: &Ink, view: View, content: &Content, m: &Model, (w, h): (f32, f32), f: &Feels<Act>, light: f32, a: f32, still: &[Still]) {
    let c = fg(light);
    let t = |s: &'static str, e: &'static str| if m.sk { s } else { e };
    let kit = Kit { i, view, c, a };
    let hot = |act: Act| f.get(act).hover.to > 0.0;
    let buttons = content.buttons(m);
    let at = |act: Act| buttons.iter().find(|b| b.0 == act).map_or([0.0; 4], |b| b.1);
    let button = |act: Act, s: &str| kit.button(at(act), s, &f.get(act));
    let head = |s: &str| {
        kit.back(at(Act::Back), &f.get(Act::Back));
        i.g.text(s, [42.0, 12.0, 160.0, 26.0], 14.0, 600, -1, c, a);
    };
    let now = m.modes.now();
    let mode_left = m.modes.left.map(|n| remaining(n, m.sk));
    let mode_tile = |r: [f32; 4], icon: &Feel, body: &Feel| {
        // The sign of what the switch would turn on is there already.
        let sign = now.or(m.modes.list.get(m.modes.last)).map_or(icons::MOON, |x| crate::signs::sign(&x.icon));
        let note = mode_left.as_deref().unwrap_or(if now.is_some() { t("Zapnutý", "On") } else { t("Vypnutý", "Off") });
        kit.wide(r, sign, now.map_or(t("Režim", "Mode"), |x| &x.name), note, icon, body);
    };
    match content {
        Content::Vpn => crate::vpn::draw(&kit, &m.vpn, |a| f.get(Act::InVpn(a))),
        Content::Day | Content::Calendars => {
            let pictures: Vec<_> = still.iter().map(|s| s.0.clone()).collect();
            crate::day::draw(&kit, &m.day, *content == Content::Calendars, &pictures, |a| f.get(Act::InDay(a)))
        }
        Content::Label(s) => i.g.text(s, [10.0, 0.0, w - 20.0, h], 12.5, 600, 0, c, 0.96 * a),
        Content::Menu(l) => {
            let left = indent(l);
            for (n, (item, (y, h))) in l.iter().zip(rows(l)).enumerate() {
                if item.text.is_empty() {
                    i.g.rrect([14.0, y + h / 2.0 - 0.5, w - 28.0, 1.0], 0.5, c, 0.16 * a);
                    continue;
                }
                let on = hot(Act::Item(n));
                if on {
                    i.g.piece([6.0, y, w - 12.0, h], 9.0, accent(), POUR, 0.0, a);
                }
                let c = if on { on_accent() } else { c };
                let a = if item.off { 0.4 } else { 0.96 } * a;
                if item.on {
                    i.icon(icons::CHECK, (left - 13.0, y + h / 2.0), 13.0, 2.2, c, a);
                } else if let Some((Some(b), ..)) = still.get(n) {
                    i.picture(b, [left - 25.0, y + (h - PICTURE) / 2.0, PICTURE, PICTURE], a);
                }
                i.g.text(&item.text, [left, y, w - left - 30.0, h], 12.5, 500, -1, c, a);
                if item.more || !item.sub.is_empty() {
                    i.icon(icons::CHEVRON_RIGHT, (w - 20.0, y + h / 2.0), 14.0, 1.8, c, 0.8 * a);
                }
            }
        }
        Content::Preview(list, name) => {
            for (n, (_, title, _)) in list.iter().enumerate() {
                let (r, x) = (at(Act::Window(n)), at(Act::Close(n)));
                let on = hot(Act::Window(n)) || hot(Act::Close(n));
                i.g.rrect(r, 14.0, c, if on { 0.12 } else { 0.0 } * a);
                let p = [r[0] + 4.0, 10.0, r[2] - 8.0, THUMB];
                match still.get(n) {
                    Some((sharp, Some(dim), k)) => {
                        i.cover(dim, p, 8.0, a);
                        if let Some(s) = sharp {
                            i.cover(s, p, 8.0, k * a);
                        }
                    }
                    _ => i.g.rrect(p, 8.0, c, 0.08 * a),
                }
                let s = if list.len() == 1 { name } else { title };
                let side = if on { 24.0 } else { 6.0 };
                i.g.text(s, [r[0] + side, THUMB + 13.0, r[2] - 2.0 * side, 22.0], 12.0, 600, 0, c, 0.95 * a);
                if on {
                    i.g.rrect([x[0] + 1.0, x[1] + 1.0, 20.0, 20.0], 10.0, c, if hot(Act::Close(n)) { 0.24 } else { 0.10 } * a);
                    let (cx, cy) = (x[0] + 11.0, x[1] + 11.0);
                    i.icon("M18 6L6 18M6 6l12 12", (cx, cy), 13.0, 1.5, c, 0.9 * a);
                }
            }
        }
        Content::Tray => {
            for (n, t) in m.tray.iter().enumerate() {
                let (r, f) = (at(Act::Tray(n)), f.get(Act::Tray(n)));
                let k = f.hover.x.clamp(0.0, 1.0);
                i.g.rrect([r[0] + 2.0, r[1] + 2.0, r[2] - 4.0, r[3] - 4.0], 10.0, c, 0.13 * k * a);
                if let Some((Some(b), ..)) = still.get(n) {
                    let half = 9.0 + k - 1.5 * f.press.x;
                    i.picture(b, [r[0] + r[2] / 2.0 - half, r[1] + r[3] / 2.0 - half, half * 2.0, half * 2.0], a);
                }
                i.g.text(t.tip.lines().next().unwrap_or(""), [10.0, h - 26.0, w - 20.0, 18.0], 11.0, 500, 0, c, 0.8 * k * a);
            }
            let rest = m.tray.iter().enumerate().map(|(n, _)| f.get(Act::Tray(n)).hover.x).fold(0.0, f32::max).clamp(0.0, 1.0);
            i.g.text(t("Ikony aplikácií", "App icons"), [10.0, h - 26.0, w - 20.0, 18.0], 11.0, 500, 0, c, 0.5 * (1.0 - rest) * a);
        }
        Content::Control if m.win_panel => {
            let st = &m.status;
            if let Some(p) = &m.player {
                let (icon, art) = still.first().map_or((None, None), |s| (s.0.as_ref(), s.1.as_ref()));
                let left = if let Some(b) = icon {
                    i.picture(b, [22.0, 15.0, 22.0, 22.0], a);
                    52.0
                } else {
                    22.0
                };
                i.g.text(&p.app, [left, 14.0, w - left - 22.0, 24.0], 15.0, 500, -1, c, 0.96 * a);
                let r = [22.0, 48.0, 66.0, 66.0];
                match art {
                    Some(b) => i.cover(b, r, 7.0, a),
                    None => i.g.rrect(r, 7.0, c, 0.12 * a),
                }
                i.g.text(&p.title, [104.0, 52.0, w - 124.0, 26.0], 16.0, 500, -1, c, 0.98 * a);
                i.g.text(&p.artist, [104.0, 78.0, w - 124.0, 22.0], 13.5, 500, -1, c, 0.8 * a);
                for act in [Act::Prev, Act::Play, Act::Next] {
                    let (r, f) = (at(act), f.get(act));
                    let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
                    i.g.rrect(r, 10.0, c, 0.11 * f.hover.x * a);
                    let k = 1.0 - 0.14 * f.press.x;
                    let bar = |dx: f32, w: f32, h: f32| i.g.rrect([x + (dx - w / 2.0) * k, y - h / 2.0 * k, w * k, h * k], 1.6, c, 0.96 * a);
                    match act {
                        Act::Prev => {
                            bar(-10.0, 3.0, 20.0);
                            i.icon(icons::PLAY_BACK, (x + 1.5 * k, y), 30.0 * k, 5.5, c, 0.96 * a);
                        }
                        Act::Next => {
                            bar(10.0, 3.0, 20.0);
                            i.icon(icons::PLAY, (x - 1.5 * k, y), 30.0 * k, 5.5, c, 0.96 * a);
                        }
                        _ if p.playing => {
                            bar(-5.5, 7.0, 22.0);
                            bar(5.5, 7.0, 22.0);
                        }
                        _ => i.icon(icons::PLAY, (x + 1.0, y), 36.0 * k, 6.5, c, 0.96 * a),
                    }
                }
            }
            let cable = st.net == crate::status::Net::Cable;
            let wifi = st.networks.iter().find(|n| n.on).map_or("Wi-Fi", |n| n.name.as_str());
            let vpn = m.vpn.tile();
            let vpn = vpn.as_deref().or(st.vpn.as_deref()).filter(|_| lit(Act::Vpn, m, false)).unwrap_or("VPN");
            let blue = st.devices.first().filter(|d| d.1 && st.bluetooth == Some(true)).map_or("Bluetooth", |d| d.0.as_str());
            let left = m.awake_left.map(|n| remaining(n, m.sk));
            for (n, (icon, body)) in CELLS.into_iter().enumerate() {
                let (picture, name) = match icon {
                    Act::Wifi if st.wifi.is_none() || cable && st.wifi != Some(true) => (m.net_icon(), if cable { "Ethernet" } else { t("Sieť", "Network") }),
                    Act::Wifi => (icons::WIFI, wifi),
                    Act::Bluetooth => (icons::BLUETOOTH, blue),
                    Act::Airplane => (icons::PLANE, t("Režim lietadlo", "Flight mode")),
                    Act::Night => (icons::SUNSET, t("Nočné svetlo", "Night light")),
                    Act::Vpn => (icons::SHIELD_CHECK, vpn),
                    Act::Dark => (icons::MOON, t("Tmavý režim", "Dark mode")),
                    Act::Mic => (if st.mic_muted == Some(false) { icons::MIC } else { icons::MIC_OFF }, t("Mikrofón", "Microphone")),
                    Act::Shot => (icons::CAMERA, t("Snímka obrazovky", "Screenshot")),
                    Act::Access => (icons::PERSON, t("Prístupnosť", "Accessibility")),
                    Act::Awake => (icons::COFFEE, left.as_deref().unwrap_or(t("Nezaspať", "Keep awake"))),
                    Act::Share => (icons::SHARE, t("Zdieľanie", "Sharing")),
                    _ => (icons::ACTIVITY, t("Správca úloh", "Task Manager")),
                };
                let more = f.get(body);
                kit.cell(cell(m, n), picture, name, &f.get(icon), (icon != body).then_some(&more), icon == Act::Access);
            }
            let (icon, body) = (f.get(Act::Mode), f.get(Act::ModeMenu));
            i.g.piece(across_at(m), 13.0, active(), 0.0, body.hover.x.max(icon.hover.x), a);
            mode_tile(across_at(m), &icon, &body);
            i.g.rrect([0.0, cut(m), w, 1.0], 0.0, c, 0.13 * a);
            let (bright, s) = sliders(m);
            if let (Some(r), Some(v)) = (bright, m.bright) {
                kit.thick(r, v, &f.get(Act::Bright));
                i.icon(icons::SUN, (r[0] + 17.0, r[1] + r[3] / 2.0), 19.0, 1.6, c, 0.94 * a);
            }
            kit.thick(s, m.volume.map_or(0.0, |v| if v.1 { 0.0 } else { v.0 }), &f.get(Act::Volume));
            kit.bare(at(Act::Mute), m.volume_icon(), 19.0, 1.6, &f.get(Act::Mute));
            let (r, o) = (at(Act::Outputs), f.get(Act::Outputs));
            kit.bare(r, "", 0.0, 1.0, &o);
            let y = r[1] + r[3] / 2.0;
            i.icon(icons::SPEAKER, (r[0] + 15.0, y), 18.0, 1.6, c, 0.94 * a);
            i.icon(icons::CHEVRON_RIGHT, (r[0] + 32.0 + 2.0 * o.hover.x, y), 14.0, 1.7, c, 0.85 * a);
            i.g.rrect([0.0, h - FOOT, w, 1.0], 0.0, c, 0.13 * a);
            for (act, picture) in [(Act::Lock, icons::LOCK), (Act::Settings, icons::SETTINGS)] {
                kit.bare(at(act), picture, 18.0, 1.6, &f.get(act));
            }
        }
        Content::Control => {
            let st = &m.status;
            let onoff = |o: Option<bool>| match o {
                Some(true) => t("Zapnuté", "On"),
                Some(false) => t("Vypnuté", "Off"),
                None => t("Nedostupné", "Not available"),
            };
            let tile = |icon: Act, body: Act, picture, name: &str, note: &str| kit.wide(at(body), picture, name, note, &f.get(icon), &f.get(body));
            if st.wifi.is_some() {
                let net = st.networks.iter().find(|n| n.on).map_or(onoff(st.wifi), |n| n.name.as_str());
                tile(Act::Wifi, Act::Network, icons::WIFI, "Wi-Fi", if st.wifi == Some(true) { net } else { onoff(st.wifi) });
            } else {
                let on = st.net != crate::status::Net::None;
                tile(Act::Wifi, Act::Network, m.net_icon(), t("Sieť", "Network"), if on { "Ethernet" } else { t("Odpojené", "Offline") });
            }
            let note = match (st.bluetooth, st.devices.first()) {
                (Some(true), Some((d, true))) => d.as_str(),
                (b, _) => onoff(b),
            };
            tile(Act::Bluetooth, Act::Devices, m.bluetooth_icon(), "Bluetooth", note);
            let below = m.vpn.tile();
            tile(Act::Vpn, Act::VpnMenu, icons::SHIELD_CHECK, "VPN", below.as_deref().or(st.vpn.as_deref()).unwrap_or(t("Nepripojené", "Not connected")));
            kit.plain(at(Act::Airplane), icons::PLANE, t("Lietadlo", "Airplane"), onoff(st.airplane), &f.get(Act::Airplane));
            let left = m.awake_left.map(|n| remaining(n, m.sk));
            tile(Act::Awake, Act::AwakeMenu, icons::COFFEE, t("Nezaspať", "Keep awake"), left.as_deref().unwrap_or(onoff(Some(m.awake))));
            kit.plain(at(Act::Tasks), icons::ACTIVITY, t("Úlohy", "Tasks"), t("Správca úloh", "Task Manager"), &f.get(Act::Tasks));
            mode_tile(at(Act::ModeMenu), &f.get(Act::Mode), &f.get(Act::ModeMenu));
            let small = |act: Act, picture, name: &str| kit.small(at(act), picture, name, &f.get(act));
            small(Act::Night, icons::SUNSET, t("Nočné svetlo", "Night light"));
            small(Act::Dark, icons::MOON, t("Tmavý režim", "Dark mode"));
            small(Act::Mic, if st.mic_muted == Some(false) { icons::MIC } else { icons::MIC_OFF }, t("Mikrofón", "Mic"));
            small(Act::Access, icons::PERSON, t("Prístupnosť", "Accessibility"));
            small(Act::Share, icons::SHARE, t("Zdieľanie", "Sharing"));
            small(Act::Shot, icons::CAMERA, t("Snímka", "Screenshot"));
            small(Act::Lock, icons::LOCK, t("Zamknúť", "Lock"));
            small(Act::Settings, icons::SETTINGS, t("Nastavenia", "Settings"));
            let (bright, sound) = sliders(m);
            if let (Some(r), Some(v)) = (bright, m.bright) {
                kit.slider(r, t("Jas", "Brightness"), (icons::SUN_DIM, icons::SUN), v, &f.get(Act::Bright), None);
            }
            let v = m.volume.map_or(0.0, |v| if v.1 { 0.0 } else { v.0 });
            let less = if m.volume.is_some_and(|v| !v.1) { icons::VOLUME } else { icons::VOLUME_X };
            let to = m.status.outputs.iter().find(|o| o.on).map_or("", |o| short(&o.name));
            kit.slider(sound, t("Zvuk", "Sound"), (less, icons::VOLUME_2), v, &f.get(Act::Volume), Some((&f.get(Act::Outputs), to)));
        }
        Content::Bluetooth => {
            let on = m.status.bluetooth == Some(true);
            head("Bluetooth");
            kit.switch(at(Act::Bluetooth), &f.get(Act::Bluetooth));
            if m.status.devices.is_empty() {
                let s = if on { t("Žiadne spárované zariadenie", "No paired device") } else { t("Vypnuté", "Off") };
                i.g.text(s, [16.0, 48.0, w - 32.0, 30.0], 12.5, 400, -1, c, 0.62 * a);
            }
            for (n, (d, on)) in m.status.devices.iter().take(6).enumerate() {
                kit.row([8.0, 48.0 + 30.0 * n as f32, w - 16.0, 30.0], icons::BLUETOOTH, d, if *on { t("Pripojené", "Connected") } else { "" }, *on, &f.get(Act::Item(n)));
            }
            button(Act::BluetoothSettings, t("Nastavenia Bluetooth", "Bluetooth settings"));
        }
        Content::Network => {
            let st = &m.status;
            head(if st.wifi.is_some() { "Wi-Fi" } else { t("Sieť", "Network") });
            if st.wifi.is_some() {
                kit.switch(at(Act::Wifi), &f.get(Act::Wifi));
            }
            let on = t("Pripojené", "Connected");
            if st.net == crate::status::Net::Cable {
                kit.row([8.0, 46.0, w - 16.0, 30.0], icons::ETHERNET_PORT, "Ethernet", on, true, &f.get(Act::Item(0)));
            }
            if lines(m) == 0 {
                let s = match st.wifi {
                    Some(true) => t("Žiadna sieť v dosahu", "No network in reach"),
                    Some(false) => t("Vypnuté", "Off"),
                    None => t("Odpojené", "Offline"),
                };
                i.g.text(s, [16.0, 48.0, w - 32.0, 30.0], 12.5, 400, -1, c, 0.62 * a);
            }
            for (n, x) in st.networks.iter().take(6).enumerate() {
                kit.row(at(Act::Join(n)), icons::WIFI, &x.name, if x.on { on } else if x.profile.is_some() { t("Známa", "Known") } else { "" }, x.on, &f.get(Act::Join(n)));
            }
            button(Act::NetSettings, t("Nastavenia siete", "Network settings"));
        }
        Content::Outputs => {
            head(t("Zvuk", "Sound"));
            if let Some((v, off)) = m.volume {
                kit.switch(at(Act::Mute), &f.get(Act::Mute));
                kit.slider(OUT, "", (if off { icons::VOLUME_X } else { icons::VOLUME }, icons::VOLUME_2), if off { 0.0 } else { v }, &f.get(Act::Volume), None);
            }
            if m.status.outputs.is_empty() {
                i.g.text(t("Žiadne zariadenie", "No device"), [16.0, 88.0, w - 32.0, 30.0], 12.5, 400, -1, c, 0.62 * a);
            }
            for (n, o) in m.status.outputs.iter().take(DEVICES).enumerate() {
                let r = at(Act::Output(n));
                kit.row(r, icons::SPEAKER, &o.name, if o.on { TICK } else { "" }, o.on, &f.get(Act::Output(n)));
            }
            if levels(m) > 0 {
                let y = level(m, 0)[1] - 25.0;
                i.g.rrect([16.0, y, w - 32.0, 1.0], 0.5, c, 0.13 * a);
                i.g.text(t("Aplikácie", "Apps"), [16.0, y + 5.0, w - 32.0, 18.0], 11.5, 600, -1, c, 0.62 * a);
            }
            for (n, x) in m.mix.apps.iter().take(levels(m)).enumerate() {
                let (r, icon) = (level(m, n), f.get(Act::AppMute(n)));
                // Only one of its own is worth a word.
                let to = x.to.as_ref().and_then(|id| m.status.outputs.iter().find(|o| o.id.eq_ignore_ascii_case(id))).map_or("", |o| short(&o.name));
                kit.level(r, &x.name, to, if x.muted { 0.0 } else { x.volume }, &f.get(Act::AppVolume(n)), Some((at(Act::AppTo(n)), &f.get(Act::AppTo(n)))));
                let p = controls::portrait(r);
                kit.bounce(p, &icon, || {
                    i.g.rrect(p, 9.0, c, 0.11 * icon.hover.x * a);
                    let seen = (0.35 + 0.65 * icon.on.x.clamp(0.0, 1.0)) * a;
                    match still.get(n) {
                        Some((Some(b), ..)) => i.picture(b, [p[0] + 4.0, p[1] + 4.0, 24.0, 24.0], seen),
                        _ => i.icon(icons::SPEAKER, (p[0] + 16.0, p[1] + 16.0), 18.0, 1.6, c, seen),
                    }
                    let off = 1.0 - icon.on.x.clamp(0.0, 1.0);
                    i.g.rrect([p[0] + 17.0, p[1] + 17.0, 15.0, 15.0], 7.5, mix(c, [1.0; 3], 0.0).map(|v| 1.0 - v), 0.8 * off * a);
                    i.icon(icons::VOLUME_X, (p[0] + 24.5, p[1] + 24.5), 11.0, 1.8, c, off * a);
                });
            }
            button(Act::SoundSettings, t("Nastavenia zvuku", "Sound settings"));
        }
        Content::Awake => {
            head(t("Nezaspať", "Keep awake"));
            kit.switch(at(Act::Awake), &f.get(Act::Awake));
            for (n, time) in AWAKE.into_iter().enumerate() {
                let on = m.awake_for == n;
                let name = match time {
                    None => t("Kým to nevypnem", "Until I switch it off").to_string(),
                    Some(k) if k < 60 => t("{} minút", "{} minutes").replace("{}", &k.to_string()),
                    Some(60) => t("1 hodinu", "1 hour").into(),
                    Some(k) => t(if k < 300 { "{} hodiny" } else { "{} hodín" }, "{} hours").replace("{}", &(k / 60).to_string()),
                };
                // How much of it is left, beside the one that runs.
                let left = m.awake_left.filter(|_| on && m.awake).map(|n| remaining(n, m.sk));
                kit.row(at(Act::AwakeFor(n)), if time.is_none() { icons::COFFEE } else { icons::CLOCK }, &name, left.as_deref().unwrap_or(if on && m.awake { TICK } else { "" }), on && m.awake, &f.get(Act::AwakeFor(n)));
            }
        }
        Content::Modes => {
            head(t("Režimy", "Modes"));
            kit.switch(at(Act::Mode), &f.get(Act::Mode));
            if m.modes.list.is_empty() {
                i.g.text(t("Režimy sa ešte načítavajú", "Modes are not ready yet"), [16.0, 48.0, w - 32.0, 30.0], 12.5, 400, -1, c, 0.62 * a);
            }
            for (n, x) in m.modes.list.iter().enumerate() {
                let on = m.modes.on == Some(n);
                kit.row(at(Act::ModeOn(n)), crate::signs::sign(&x.icon), &x.name, if on { mode_left.as_deref().unwrap_or(TICK) } else { "" }, on, &f.get(Act::ModeOn(n)));
            }
            i.g.rrect([16.0, mode_time(m, 0)[1] - 8.0, w - 32.0, 1.0], 0.5, c, 0.13 * a);
            for (n, name) in [t("Kým ho nevypnem", "Until I turn it off"), t("Na 1 hodinu", "For 1 hour"), if m.modes.late { t("Do rána", "Until morning") } else { t("Do večera", "Until evening") }].into_iter().enumerate() {
                let on = m.modes.time == n && (m.modes.on.is_none() || m.modes.by_hand);
                kit.row(at(Act::ModeFor(n)), [icons::CHECK, icons::CLOCK, icons::SUNSET][n], name, if on { TICK } else { "" }, false, &f.get(Act::ModeFor(n)));
            }
            if m.modes.refused {
                let r = [16.0, mode_time(m, FOR)[1], w - 32.0, 16.0];
                i.g.text(t("Windows nedovolil stíšiť oznámenia,", "Windows did not let us quiet"), r, 11.5, 500, -1, c, 0.75 * a);
                i.g.text(t("ostatné z režimu funguje.", "notifications, the rest works."), [r[0], r[1] + 15.0, r[2], r[3]], 11.5, 500, -1, c, 0.75 * a);
            }
            button(Act::ModeSettings, t("Nastavenia režimov", "Mode settings"));
        }
        Content::AppOutput => {
            let app = m.mix.apps.iter().find(|x| x.key == m.mix_of);
            kit.back(at(Act::Back), &f.get(Act::Back));
            i.g.text(app.map_or("", |x| &x.name), [42.0, 12.0, w - 58.0, 26.0], 14.0, 600, -1, c, a);
            let own = app.and_then(|x| x.to.as_ref()).and_then(|id| m.status.outputs.iter().position(|o| o.id.eq_ignore_ascii_case(id)));
            let first = (icons::VOLUME_2, t("Ako celý počítač", "Same as the computer"));
            let list = std::iter::once(first).chain(m.status.outputs.iter().take(DEVICES).map(|o| (icons::SPEAKER, o.name.as_str())));
            for (n, (picture, name)) in list.enumerate() {
                let on = own.map_or(0, |o| o + 1) == n;
                kit.row(at(Act::AppOutput(n)), picture, name, if on { TICK } else { "" }, on, &f.get(Act::AppOutput(n)));
            }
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
                button(Act::LocationSettings, t("Povoliť polohu", "Allow location"));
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
    fn the_live_picture_fills_its_place() {
        let of = |cx, cy, w, h| { let r = filling(SIZE { cx, cy }, w, h); (r.left, r.top, r.right, r.bottom) };
        // A maximized window above the dock is shown whole.
        assert_eq!(thumb_width(1920.0 / 980.0).round(), 219.0);
        assert_eq!(of(1920, 980, 219, 112), (2, 0, 1918, 980));
        // Too tall or too wide: cut at both sides alike, never smaller than its place.
        assert_eq!(of(400, 1000, 84, 112), (0, 233, 400, 766));
        assert_eq!(of(4000, 1000, 290, 112), (705, 0, 3294, 1000));
        assert_eq!(of(0, 0, 84, 112), (0, 0, 1, 1));
    }
    #[test]
    fn small_submenus_open_beside() {
        let of = |n: usize, text: &str| Item { sub: (0..n).map(|i| Item::new(i as u32, text, false)).collect(), ..Item::new(0, "x", false) };
        assert!(of(3, "30 minutes").small() && of(8, "1 hour").small());
        assert!(!of(0, "").small() && !of(9, "1 hour").small() && !of(3, "A name that goes on and on and on").small());
        assert!(!Item { sub: vec![of(2, "deeper")], ..Default::default() }.small());
    }

    #[test]
    fn buttons_lie_inside_their_bubble() {
        let mut m = Model::default();
        m.status.devices = vec![("AirPods".into(), true); 9];
        m.status.outputs = vec![Default::default(); 9];
        m.status.networks = vec![Default::default(); 9];
        m.bright = Some(0.5);
        m.mix.apps = vec![Default::default(); 6];
        m.weather = Some(Weather::NoPlace);
        let wins = vec![(1, "a".into(), 1.7), (2, "b".into(), 0.4), (3, "c".into(), 9.0)];
        m.tray = vec![Default::default(); 7];
        let (w, h, _) = Content::Tray.size(&m, |_, _, _| 50.0);
        assert!(Content::Tray.buttons(&m).iter().all(|(_, r)| r[0] + r[2] <= w && r[1] + r[3] <= h));
        for player in [None, Some(Default::default())] {
            let m = Model { win_panel: true, bright: Some(0.5), player, ..Default::default() };
            let (w, h, _) = Content::Control.size(&m, |_, _, _| 50.0);
            let b = Content::Control.buttons(&m);
            assert!(b.iter().all(|(_, r)| r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= w && r[1] + r[3] <= h));
            let at = |a: Act| b.iter().find(|b| b.0 == a).unwrap().1;
            assert!(at(Act::Bright)[1] + at(Act::Bright)[3] <= at(Act::Volume)[1] && at(Act::Mute)[0] + 38.0 <= at(Act::Volume)[0] + 2.0);
        }
        for c in [Content::Control, Content::Network, Content::Outputs, Content::AppOutput, Content::Awake, Content::Bluetooth, Content::Weather, Content::Preview(wins, "App".into())] {
            let (w, h, _) = c.size(&m, |_, _, _| 50.0);
            let b = c.buttons(&m);
            assert!(!b.is_empty());
            for (act, r) in b {
                assert!(r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= w && r[1] + r[3] <= h, "{act:?} {r:?} in {w}x{h}");
            }
        }
    }
}
