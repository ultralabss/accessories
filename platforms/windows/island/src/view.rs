//! What the island shows: sizes, drawing and clickable areas for every state.
use crate::{
    gfx::Gfx,
    headset::{Device, Kind},
    media::Media,
    shelf::{human, Shelf, SHOWN},
};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

/// Distance of a floating island from the top of the screen, dips.
pub const TOP: f32 = 8.0;
/// Size of the transparent window the island moves in, dips.
pub const CANVAS: (f32, f32) = (840.0, 284.0);
/// Height of the small island beside the main one.
pub const SIDE_H: f32 = 32.0;

const GREEN: [f32; 3] = [0.20, 0.82, 0.38];
const ORANGE: [f32; 3] = [1.0, 0.62, 0.10];
const RED: [f32; 3] = [1.0, 0.30, 0.26];
/// Poured into the glass while the screen is shared.
pub const PURPLE: [f32; 3] = [0.50, 0.20, 0.95];
/// The same while a restart is planned.
pub const AMBER: [f32; 3] = [0.86, 0.36, 0.02];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Compact,
    Track,
    Volume,
    Power,
    /// The headphones started to charge.
    Headset,
    /// What was open before the restart can be opened again.
    Offer,
    /// The planned restart, with buttons to put it off.
    Leave,
    /// A picture of the screen has just been taken.
    Shot,
    /// What came of the text in it.
    Note,
    Ring,
    /// Music, or the time when nothing plays, and batteries of connected devices.
    Main,
    System,
    Files,
    /// Timer, stopwatch and alarms; opened by the clock button of the main page.
    Clock,
    /// Split into one part per page while the mouse is held on the dots.
    Pick,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Prev,
    Toggle,
    Next,
    Seek,
    Timer(u32),
    AddMinute,
    CancelTimer,
    StopwatchToggle,
    StopwatchReset,
    /// Hours and minutes to move the alarm being set by.
    Shift(i32, i32),
    AddAlarm,
    RemoveAlarm(usize),
    Page(Mode),
    File(usize),
    RemoveFile(usize),
    /// The heading, by which all files can be dragged at once.
    AllFiles,
    ClearFiles,
    /// The microphone, for the whole system.
    Mute,
    Reopen,
    LeaveOpen,
    LeaveLater,
    LeaveCancel,
    Dismiss,
    /// The small picture, which can be dragged away, and what else to do with it.
    ShotPicture,
    ShotEdit,
    ShotText,
    ShotPin,
    ShotSend,
}

/// The last picture of the screen.
pub struct Shot {
    pub path: std::path::PathBuf,
    /// Its size in words.
    pub size: String,
    /// Small, in the ratio of the whole.
    pub px: (u32, u32, Vec<u8>),
    pub bmp: Option<ID2D1Bitmap1>,
    /// Sending to devices nearby is turned on.
    pub send: bool,
}

pub struct Model {
    pub sk: bool,
    pub time: String,
    pub date: String,
    pub battery: Option<(u8, bool)>,
    /// Battery of the headphones.
    pub headset: Option<(u8, bool)>,
    /// How many things were open before the restart.
    pub offer: usize,
    /// Seconds until the computer restarts (1), shuts down (2) or sleeps (3), and which of them.
    pub leave: Option<(f32, u8)>,
    pub shot: Option<Shot>,
    /// The text that was copied from the screen, or none; a title and a line when it has two lines.
    pub note: String,
    /// Programs that use the microphone, and how brightly its icon is lit by the voice.
    pub mic: Vec<String>,
    /// It is muted for the whole system.
    pub mic_muted: bool,
    pub voice: f32,
    /// The pointer is over the small island, which then names those programs.
    pub tip: bool,
    /// Width it needs for that.
    pub tip_w: f32,
    /// How far the list beside the music has moved, in lines.
    pub roll: f32,
    /// The screen is shared.
    pub sharing: bool,
    /// Connected VPNs, shown by a small island on the left, with the same as above.
    pub vpn: Vec<String>,
    /// How long each of them is connected; empty when nobody knows.
    pub vpn_time: Vec<String>,
    /// The one whose turn it is on the page, with a fraction while the next one comes.
    pub vpn_turn: f32,
    pub vpn_tip: bool,
    pub vpn_tip_w: f32,
    /// Everything connected that has a battery.
    pub devices: Vec<Device>,
    pub shelf: Shelf,
    pub volume: f32,
    pub muted: bool,
    pub media: Option<Media>,
    pub art: Option<ID2D1Bitmap1>,
    pub bars: [f32; 5],
    /// Seconds left and total seconds.
    pub timer: Option<(f32, f32)>,
    pub glass: bool,
    /// Seconds and whether it runs.
    pub stopwatch: Option<(f32, bool)>,
    pub load: crate::system::Load,
    pub alarms: Vec<(u8, u8)>,
    /// Time shown in the alarm editor.
    pub setting: (u8, u8),
    /// Heading of the ringing state.
    pub ring: String,
}

pub const MAX_ALARMS: usize = 4;

impl Model {
    /// One decimal, with the local decimal mark.
    fn num(&self, v: f64) -> String {
        let s = format!("{v:.1}");
        if self.sk { s.replace('.', ",") } else { s }
    }
    fn t<'a>(&self, sk: &'a str, en: &'a str) -> &'a str {
        if self.sk { sk } else { en }
    }
}

/// Pages keep this much room for the dots above their content.
const DOTS: f32 = 8.0;
/// Parts of the main page: music or time, and the batteries.
const LEFT: f32 = 380.0;
const RIGHT: f32 = 184.0;

/// One line beside the music.
enum Line<'a> {
    Mic,
    Vpn,
    /// Name, level, whether it charges, and what it is.
    Battery(&'a str, u8, bool, Kind),
}
/// So many are seen at once; the wheel shows the others.
const LINES: usize = 3;
/// Whether the microphone has something to say: programs use it or it is muted.
pub fn mic_on(d: &Model) -> bool {
    d.mic_muted || !d.mic.is_empty()
}
fn lines(d: &Model) -> Vec<Line<'_>> {
    let mut v = vec![];
    if mic_on(d) {
        v.push(Line::Mic);
    }
    if !d.vpn.is_empty() {
        v.push(Line::Vpn);
    }
    v.extend(d.devices.iter().map(|b| Line::Battery(short(&b.name), b.level.0, b.level.1, b.kind)));
    if let Some((p, c)) = d.battery {
        v.push(Line::Battery(d.t("Počítač", "Computer"), p, c, Kind::Computer));
    }
    v
}
/// How far the list beside the music can move, in lines.
pub fn roll_max(d: &Model) -> f32 {
    lines(d).len().saturating_sub(LINES) as f32
}
/// Whether the pointer is over that list.
pub fn on_list(m: Mode, (x, _): (f32, f32)) -> bool {
    m == Mode::Main && x > LEFT
}
/// As many names as fit, and the number of the others.
fn some(g: &Gfx, all: &[String], w: f32) -> String {
    for n in (2..=all.len()).rev() {
        let s = all[..n].join(", ") + &if n < all.len() { format!(" +{}", all.len() - n) } else { String::new() };
        if g.text_width(&s, 13.0, 600) <= w {
            return s;
        }
    }
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [one, rest @ ..] => {
            // The number stays in sight even after a long name.
            let more = format!(" +{}", rest.len());
            let mut n = one.chars().count();
            loop {
                let s: String = if n < one.chars().count() { one.chars().take(n).collect::<String>().trim_end().to_string() + "…" } else { one.clone() } + &more;
                if n < 4 || g.text_width(&s, 13.0, 600) <= w {
                    return s;
                }
                n -= 1;
            }
        }
    }
}

pub fn size(m: Mode, d: &Model) -> (f32, f32, f32) {
    match m {
        Mode::Compact => {
            let w = match (d.media.is_some(), d.timer.is_some() || d.stopwatch.is_some(), d.battery.is_some()) {
                // Beside the note about sharing only the cover and what moves next to it.
                (true, true, _) if tight(d) => 126.0,
                (true, false, _) if tight(d) => 68.0,
                (true, true, _) => 164.0,
                (true, false, _) => 156.0,
                (false, true, _) => 158.0,
                (_, _, true) => 146.0,
                _ => 92.0,
            };
            (w + notes_width(d), 32.0, 16.0)
        }
        Mode::Track => (300.0, 56.0, 28.0),
        Mode::Volume => (264.0, 40.0, 20.0),
        Mode::Power => (250.0, 40.0, 20.0),
        Mode::Headset => (264.0, 40.0, 20.0),
        Mode::Leave => (if d.sk { 352.0 } else { 366.0 }, 52.0, 26.0),
        Mode::Offer => (if d.sk { 304.0 } else { 312.0 }, 52.0, 26.0),
        Mode::Shot => (shot_buttons(d).last().map_or(300.0, |b| b.1[0] + b.1[2] + 12.0), 92.0, 26.0),
        Mode::Note => (264.0, 48.0, 24.0),
        Mode::Ring => (250.0, 48.0, 24.0),
        Mode::Main => (if lines(d).is_empty() { LEFT } else { LEFT + RIGHT }, if d.media.is_some() { 168.0 } else { 160.0 }, 34.0),
        Mode::System => (480.0, 178.0, 34.0),
        Mode::Files => (480.0, 172.0, 34.0),
        Mode::Clock => (LEFT, if d.alarms.is_empty() { 214.0 } else { 254.0 }, 34.0),
        Mode::Pick => (536.0, 104.0, 30.0),
    }
}

/// Room for the note about the shared screen in the resting island.
fn share_width(d: &Model) -> f32 {
    if !d.sharing { 0.0 } else if d.sk { 158.0 } else { 134.0 }
}

/// Room for the planned restart after it. Beside the shared screen its icon and the time are enough.
fn leave_width(d: &Model) -> f32 {
    let Some((left, kind)) = d.leave else { return 0.0 };
    let hours = if left.ceil() >= 3600.0 { 17.0 } else { 0.0 };
    hours + if d.sharing { 80.0 } else { 86.0 + if d.sk { [70.0, 74.0, 74.0] } else { [66.0, 82.0, 58.0] }[(kind.clamp(1, 3) - 1) as usize] }
}
fn notes_width(d: &Model) -> f32 {
    share_width(d) + leave_width(d)
}
/// Notes leave less room for the music.
fn tight(d: &Model) -> bool {
    d.sharing || d.leave.is_some()
}
/// Whether the pointer is over the planned restart in the resting island.
pub fn on_leave(m: Mode, d: &Model, x: f32) -> bool {
    m == Mode::Compact && d.leave.is_some() && (share_width(d)..notes_width(d)).contains(&x)
}
fn leave_name(d: &Model) -> &str {
    match d.leave {
        Some((_, 2)) => d.t("Vypnutie za", "Shutdown in"),
        Some((_, 3)) => d.t("Spánok za", "Sleep in"),
        _ => d.t("Reštart za", "Restart in"),
    }
}
/// Where the pages show it, beside the dots and the microphone.
fn leave_mark(d: &Model) -> f32 {
    if mic_on(d) { 70.0 } else { 46.0 }
}

/// Room for the charging mark beside the headphones.
const BOLT: f32 = 10.0;

/// Size of the small island with the microphone and the battery of the headphones.
pub fn side_size(d: &Model) -> (f32, f32) {
    if d.tip && mic_on(d) {
        return (d.tip_w, list_height(&d.mic) + ROW);
    }
    let headset = d.headset.map(|h| 56.5 + 7.4 * h.0.to_string().len() as f32 + if h.1 { BOLT } else { 0.0 });
    let w = match (!mic_on(d), headset) {
        (true, h) => h.unwrap_or(71.3),
        (false, Some(h)) => h + 21.0,
        (false, None) => 36.0,
    };
    (w, SIDE_H)
}

/// Height of a program in the list, and how many fit.
const ROW: f32 = 20.0;
const ROWS: usize = 6;

/// The program at a height of the open list.
pub fn tip_row(d: &Model, y: f32) -> Option<usize> {
    let i = ((y - SIDE_H + 3.0) / ROW).floor();
    (d.tip && i >= 0.0 && (i as usize) < d.mic.len().min(ROWS)).then_some(i as usize)
}

/// Where the small picture goes, and the buttons beside it.
const PICTURE: [f32; 4] = [12.0, 12.0, 112.0, 68.0];
fn shot_buttons(d: &Model) -> Vec<(Action, [f32; 4])> {
    let mut x = PICTURE[0] + PICTURE[2] + 12.0;
    let mut v = vec![];
    for (a, w) in [(Action::ShotEdit, if d.sk { 76.0 } else { 54.0 }), (Action::ShotText, 56.0), (Action::ShotPin, if d.sk { 76.0 } else { 50.0 }), (Action::ShotSend, 66.0)] {
        if a != Action::ShotSend || d.shot.as_ref().is_some_and(|s| s.send) {
            v.push((a, [x, 49.0, w, 30.0]));
            x += w + 6.0;
        }
    }
    v
}
/// The picture itself inside that place, with the ratio it has.
fn picture_rect(s: &Shot) -> [f32; 4] {
    let (w, h) = (s.px.0.max(1) as f32, s.px.1.max(1) as f32);
    let k = (PICTURE[2] / w).min(PICTURE[3] / h);
    let (w, h) = ((w * k).max(6.0), (h * k).max(6.0));
    [PICTURE[0] + (PICTURE[2] - w) / 2.0, PICTURE[1] + (PICTURE[3] - h) / 2.0, w, h]
}
/// Told in passing: it opens nothing under the pointer, and the small islands wait.
fn aside(m: Mode) -> bool {
    matches!(m, Mode::Offer | Mode::Leave | Mode::Shot | Mode::Note)
}

/// Whether the small island for VPNs is out on the left.
pub fn left(m: Mode, d: &Model) -> bool {
    !expanded(m) && !aside(m) && !d.vpn.is_empty()
}
pub fn left_size(d: &Model) -> (f32, f32) {
    if d.vpn_tip && !d.vpn.is_empty() { (d.vpn_tip_w, list_height(&d.vpn)) } else { (62.0, SIDE_H) }
}
fn vpn_title(d: &Model) -> &str {
    d.t("VPN je pripojená", "VPN connected")
}
pub fn vpn_tip_width(g: &Gfx, d: &Model) -> f32 {
    let time = d.vpn_time.iter().take(ROWS).map(|t| g.text_width(t, 12.0, 500)).fold(0.0, f32::max);
    list_width(g, vpn_title(d), &d.vpn) + if time > 0.0 { time + 14.0 } else { 0.0 }
}
fn list_height(all: &[String]) -> f32 {
    SIDE_H + 6.0 + ROW * all.len().min(ROWS) as f32
}
fn list_width(g: &Gfx, title: &str, all: &[String]) -> f32 {
    all.iter().take(ROWS).map(|n| g.text_width(n, 12.5, 600)).fold(g.text_width(title, 11.5, 500), f32::max).min(148.0) + 50.0
}

fn tip_title(d: &Model) -> &str {
    match (d.mic_muted, d.mic.is_empty()) {
        (true, true) => d.t("Mikrofón je stlmený", "Microphone is muted"),
        (true, _) => d.t("Stlmený mikrofón pre", "Microphone muted for"),
        _ => d.t("Mikrofón používa", "Microphone used by"),
    }
}
/// How many windows and folders, in the right form.
fn things(d: &Model) -> String {
    let n = d.offer;
    let word = match n {
        1 => d.t("vec", "item"),
        2..=4 => d.t("veci", "items"),
        _ => d.t("vecí", "items"),
    };
    format!("{n} {word}")
}

fn tip_hint(d: &Model) -> &str {
    if d.mic_muted { d.t("Kliknutím ho zapneš", "Click to unmute") } else { d.t("Kliknutím ho stlmíš", "Click to mute") }
}
pub fn tip_width(g: &Gfx, d: &Model) -> f32 {
    list_width(g, tip_title(d), &d.mic).max(g.text_width(tip_hint(d), 11.5, 500) + 50.0)
}

/// Whether the small island is out beside this state. The pages show its contents themselves, and
/// it waits while the big one tells about the headphones, so that their battery is not there twice.
pub fn side(m: Mode, d: &Model) -> bool {
    !expanded(m) && m != Mode::Headset && !aside(m) && (d.headset.is_some() || mic_on(d))
}

/// Artwork place inside a state, so that it can glide from one to another.
pub fn art_rect(m: Mode, d: &Model) -> Option<[f32; 4]> {
    d.media.as_ref()?;
    match m {
        Mode::Compact => Some([notes_width(d) + 6.0, 6.0, 20.0, 6.0]),
        Mode::Track => Some([9.0, 9.0, 38.0, 12.0]),
        Mode::Main => Some([18.0, 18.0 + DOTS, 62.0, 15.0]),
        _ => None,
    }
}

/// Pages of the expanded island, left to right.
pub const PAGES: [Mode; 3] = [Mode::Main, Mode::System, Mode::Files];

/// Whether this state is an expanded one.
pub fn expanded(m: Mode) -> bool {
    matches!(m, Mode::Clock | Mode::Pick) || PAGES.contains(&m)
}

/// Whether a point of the expanded island lies on the row with the dots.
pub fn on_dots(m: Mode, d: &Model, (x, y): (f32, f32)) -> bool {
    expanded(m) && m != Mode::Pick && (x - size(m, d).0 / 2.0).abs() < 40.0 && (0.0..18.0).contains(&y)
}

/// The part of the split island under the pointer; none once it is far above or below.
pub fn part_at(d: &Model, (x, y): (f32, f32)) -> Option<usize> {
    let (w, h, _) = size(Mode::Pick, d);
    let n = PAGES.len() as f32;
    (-40.0..h + 60.0).contains(&y).then(|| (x / w * n).clamp(0.0, n - 1.0) as usize)
}

/// Every clickable area of a state.
pub fn buttons(m: Mode, d: &Model) -> Vec<(Action, [f32; 4])> {
    let mut v = inner_buttons(m, d);
    if expanded(m) && m != Mode::Pick {
        v.iter_mut().for_each(|b| b.1[1] += DOTS);
        for (i, p) in PAGES.iter().enumerate() {
            v.push((Action::Page(*p), [size(m, d).0 / 2.0 + 16.0 * (i as f32 - PAGES.len() as f32 / 2.0), 0.0, 16.0, 18.0]));
        }
        if d.leave.is_some() {
            v.push((Action::LeaveOpen, [size(m, d).0 / 2.0 + leave_mark(d) - 10.0, 0.0, 76.0, 22.0]));
        }
        if mic_on(d) && m != Mode::Main {
            v.push((Action::Mute, [size(m, d).0 / 2.0 + 35.0, 0.0, 22.0, 22.0]));
        } else if mic_on(d) && d.roll < 0.5 {
            // Its line is the first one.
            let (n, step) = devices_step(lines(d).len());
            v.push((Action::Mute, [LEFT + 12.0, DOTS + (size(m, d).1 - DOTS) / 2.0 - 3.0 - step * (d.roll + (n - 1.0) / 2.0) - 20.0, RIGHT - 24.0, 40.0]));
        }
    }
    v
}
/// How many lines are seen at once, and the distance between them.
fn devices_step(all: usize) -> (f32, f32) {
    (all.min(LINES) as f32, if all >= LINES { 45.0 } else { 52.0 })
}

const TILE: f32 = 88.0;

/// Place of the n-th visible file.
fn tile(n: usize) -> [f32; 4] {
    [20.0 + TILE * n as f32, 38.0, TILE, 112.0]
}

fn inner_buttons(m: Mode, d: &Model) -> Vec<(Action, [f32; 4])> {
    let mut v = vec![];
    match m {
        Mode::Main => {
            if d.media.is_some() {
                v.push((Action::Prev, [112.0, 110.0, 40.0, 40.0]));
                v.push((Action::Toggle, [168.0, 108.0, 44.0, 44.0]));
                v.push((Action::Next, [228.0, 110.0, 40.0, 40.0]));
                v.push((Action::Page(Mode::Clock), [18.0, 114.0, 32.0, 32.0]));
                if d.media.as_ref().is_some_and(|m| m.duration > 1.0) {
                    v.push((Action::Seek, [64.0, 88.0, 252.0, 18.0]));
                }
            } else {
                timer_buttons(&mut v, d, 104.0);
                v.push((Action::Page(Mode::Clock), [326.0, 104.0, 32.0, 32.0]));
            }
        }
        Mode::Leave => {
            let w = size(m, d).0;
            v.push((Action::LeaveLater, [w - 190.0, 11.0, 68.0, 30.0]));
            v.push((Action::LeaveCancel, [w - 116.0, 11.0, 72.0, 30.0]));
            v.push((Action::Dismiss, [w - 40.0, 12.0, 28.0, 28.0]));
        }
        Mode::Offer => {
            let w = size(m, d).0;
            v.push((Action::Reopen, [w - 126.0, 11.0, 82.0, 30.0]));
            v.push((Action::Dismiss, [w - 40.0, 12.0, 28.0, 28.0]));
        }
        Mode::Shot => {
            v.push((Action::Dismiss, [size(m, d).0 - 38.0, 10.0, 28.0, 28.0]));
            v.extend(shot_buttons(d));
            v.push((Action::ShotPicture, PICTURE));
        }
        Mode::Files => {
            let s = &d.shelf;
            if !s.items.is_empty() {
                v.push((Action::ClearFiles, [size(m, d).0 - 92.0, 6.0, 76.0, 26.0]));
                v.push((Action::AllFiles, [16.0, 6.0, 180.0, 26.0]));
            }
            for (n, i) in (s.first..s.items.len()).take(SHOWN).enumerate() {
                let t = tile(n);
                // The small cross lies over the file, so it has to be found first.
                v.push((Action::RemoveFile(i), [t[0] + 62.0, t[1] - 2.0, 24.0, 24.0]));
                v.push((Action::File(i), t));
            }
        }
        Mode::Clock => {
            v.push((Action::StopwatchToggle, [322.0, 20.0, 40.0, 40.0]));
            if d.stopwatch.is_some() {
                v.push((Action::StopwatchReset, [274.0, 20.0, 40.0, 40.0]));
            }
            for (x, a) in [(18.0, (-1, 0)), (72.0, (1, 0)), (106.0, (0, -5)), (160.0, (0, 5))] {
                v.push((Action::Shift(a.0, a.1), [x, 110.0, 22.0, 30.0]));
            }
            if d.alarms.len() < MAX_ALARMS {
                v.push((Action::AddAlarm, [252.0, 109.0, 110.0, 32.0]));
            }
            for i in 0..d.alarms.len() {
                v.push((Action::RemoveAlarm(i), [18.0 + 87.0 * i as f32, 152.0, 82.0, 28.0]));
            }
            timer_buttons(&mut v, d, clock_timer(d) + 8.0);
        }
        _ => {}
    }
    v
}

/// Where the timer starts below the alarms.
fn clock_timer(d: &Model) -> f32 {
    if d.alarms.is_empty() { 152.0 } else { 192.0 }
}

fn timer_buttons(v: &mut Vec<(Action, [f32; 4])>, d: &Model, y: f32) {
    if d.timer.is_some() {
        v.push((Action::AddMinute, [130.0, y, 68.0, 32.0]));
        v.push((Action::CancelTimer, [204.0, y, 74.0, 32.0]));
    } else {
        for (i, n) in [5, 15, 25].into_iter().enumerate() {
            v.push((Action::Timer(n), [22.0 + 80.0 * i as f32, y, 74.0, 32.0]));
        }
    }
}

pub fn clock(s: f32) -> String {
    let s = s.max(0.0) as u32;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// Leaves out the maker, so that the model fits.
fn short(name: &str) -> &str {
    ["Razer ", "SteelSeries ", "Logitech ", "HyperX ", "Corsair "].iter().find_map(|m| name.strip_prefix(m)).unwrap_or(name)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// A drawing pen placed at the top-left corner of one state.
pub struct Pen<'a> {
    pub g: &'a Gfx,
    pub x: f32,
    pub y: f32,
    pub a: f32,
    /// 0 white ink .. 1 black ink
    pub light: f32,
}

impl Pen<'_> {
    pub fn ink(&self) -> [f32; 3] {
        mix([1.0; 3], [0.04, 0.04, 0.06], self.light)
    }
    fn accent(&self, c: [f32; 3]) -> [f32; 3] {
        mix(c, c.map(|v| v * 0.52), self.light)
    }
    pub fn at(&self, r: [f32; 4]) -> [f32; 4] {
        [r[0] + self.x, r[1] + self.y, r[2], r[3]]
    }
    pub fn text(&self, s: &str, r: [f32; 4], size: f32, weight: i32, align: i32, a: f32) {
        self.g.text(s, self.at(r), size, weight, align, self.ink(), a * self.a);
    }
    pub fn fill(&self, r: [f32; 4], rad: f32, c: [f32; 3], a: f32) {
        self.g.rrect(self.at(r), rad, c, a * self.a);
    }
    fn poly(&self, p: &[(f32, f32)], round: f32, a: f32) {
        let p: Vec<_> = p.iter().map(|p| (p.0 + self.x, p.1 + self.y)).collect();
        self.g.poly(&p, round, self.ink(), a * self.a);
    }
    fn arc(&self, c: (f32, f32), r: f32, from: f32, sweep: f32, w: f32, col: [f32; 3], a: f32) {
        self.g.arc((c.0 + self.x, c.1 + self.y), r, from, sweep, w, col, a * self.a);
    }

    pub fn cross(&self, c: (f32, f32), a: f32) {
        for s in [-1.0, 1.0] {
            self.poly(&[(c.0 - 4.1, c.1 - 3.0 * s), (c.0 - 3.0, c.1 - 4.1 * s), (c.0 + 4.1, c.1 + 3.0 * s), (c.0 + 3.0, c.1 + 4.1 * s)], 0.0, a);
        }
    }

    fn stopwatch(&self, c: (f32, f32), r: f32, secs: f32, a: f32) {
        self.arc(c, r, 0.0, 1.0, 1.6, self.ink(), a);
        self.fill([c.0 - 1.4, c.1 - r - 3.0, 2.8, 2.0], 0.6, self.ink(), a);
        let q = secs.floor() / 60.0 * std::f32::consts::TAU;
        let (x, y) = (q.sin(), -q.cos());
        self.poly(&[(c.0 - y * 0.7, c.1 + x * 0.7), (c.0 + x * 4.2 - y * 0.7, c.1 + y * 4.2 + x * 0.7), (c.0 + x * 4.2 + y * 0.7, c.1 + y * 4.2 - x * 0.7), (c.0 + y * 0.7, c.1 - x * 0.7)], 0.0, a);
    }

    fn bars(&self, x: f32, cy: f32, max: f32, d: &Model) {
        for (i, b) in d.bars.iter().enumerate() {
            let h = 3.0 + (max - 3.0) * b;
            self.fill([x + i as f32 * 4.5, cy - h / 2.0, 2.6, h], 1.3, self.ink(), 0.92);
        }
    }

    fn battery(&self, x: f32, cy: f32, pct: u8, charging: bool) {
        let c = if charging { self.accent(GREEN) } else if pct <= 20 { self.accent(RED) } else { self.ink() };
        let r = self.at([x, cy - 5.5, 22.0, 11.0]);
        self.g.rrect_line(r, 3.6, 1.0, self.ink(), 0.45 * self.a);
        self.fill([x + 23.2, cy - 2.0, 1.6, 4.0], 0.8, self.ink(), 0.45);
        self.fill([x + 2.0, cy - 3.5, (18.0 * pct as f32 / 100.0).max(2.0), 7.0], 1.9, c, 1.0);
    }

    fn headphones(&self, x: f32, cy: f32, c: [f32; 3]) {
        self.arc((x, cy + 0.5), 5.4, 0.75, 0.5, 1.5, c, 1.0);
        for s in [-1.0, 1.0] {
            self.fill([x + s * 5.0 - 1.7, cy, 3.4, 5.6], 1.5, c, 1.0);
        }
    }

    fn bolt(&self, (x, y): (f32, f32), c: [f32; 3]) {
        let p = [(1.4, -6.0), (-3.6, 1.0), (-0.4, 1.0), (-1.4, 6.0), (3.6, -1.2), (0.4, -1.2)].map(|p| (x + p.0 + self.x, y + p.1 + self.y));
        self.g.poly(&p, 0.5, c, self.a);
    }

    /// A microphone that glows with the voice.
    pub fn mic(&self, (x, y): (f32, f32), voice: f32, muted: bool) {
        let voice = if muted { 0.0 } else { voice };
        let c = mix(self.ink(), self.accent(GREEN), voice);
        let a = 0.7 + 0.3 * voice;
        self.fill([x - 11.0, y - 11.0, 22.0, 22.0], 11.0, self.accent(GREEN), 0.26 * voice);
        self.fill([x - 2.7, y - 7.4, 5.4, 9.6], 2.7, c, a);
        self.arc((x, y - 0.6), 4.9, 0.25, 0.5, 1.4, c, a);
        self.fill([x - 0.7, y + 4.0, 1.4, 2.6], 0.4, c, a);
        self.fill([x - 3.0, y + 6.0, 6.0, 1.4], 0.7, c, a);
        if muted {
            let line: Vec<_> = [(-7.6, -6.4), (-6.4, -7.6), (7.6, 6.4), (6.4, 7.6)].iter().map(|p| (p.0 + x + self.x, p.1 + y + self.y)).collect();
            self.g.poly(&line, 0.6, self.accent(RED), self.a);
        }
    }

    /// A screen from which something goes out.
    fn screen(&self, (x, y): (f32, f32)) {
        self.g.rrect_line(self.at([x - 7.5, y - 5.5, 15.0, 10.0]), 2.4, 1.4, self.ink(), self.a);
        self.fill([x - 3.2, y + 6.0, 6.4, 1.4], 0.7, self.ink(), 1.0);
        self.poly(&[(x - 2.8, y - 0.4), (x + 2.8, y - 0.4), (x, y - 3.4)], 0.4, 1.0);
        self.fill([x - 0.7, y - 0.8, 1.4, 3.2], 0.5, self.ink(), 1.0);
    }

    /// What the computer is going to do.
    fn leaving(&self, (x, y): (f32, f32), kind: u8) {
        match kind {
            2 => {
                self.arc((x, y + 0.6), 5.6, 0.12, 0.76, 1.6, self.ink(), 1.0);
                self.fill([x - 0.8, y - 7.0, 1.6, 6.4], 0.8, self.ink(), 1.0);
            }
            3 => {
                self.arc((x, y), 5.6, 0.20, 0.72, 1.6, self.ink(), 1.0);
                self.arc((x + 3.4, y - 3.4), 4.6, 0.36, 0.53, 1.6, self.ink(), 1.0);
            }
            _ => {
                self.arc((x, y), 5.6, 0.08, 0.8, 1.6, self.ink(), 1.0);
                self.poly(&[(x - 3.0, y - 8.0), (x + 1.8, y - 5.7), (x - 2.3, y - 2.5)], 0.4, 1.0);
            }
        }
    }

    /// The small island, `w` wide. `tip` runs to 1 as it opens into the list of programs.
    pub fn small(&self, w: f32, tip: f32, d: &Model) {
        let mic = mic_on(d);
        if mic {
            self.mic((18.0, SIDE_H / 2.0), d.voice, d.mic_muted);
        }
        Pen { a: self.a * (1.0 - tip * 2.5).max(0.0), ..*self }.headset(w - 12.0, SIDE_H / 2.0, 12.0, d);
        if mic {
            self.list(w, tip, tip_title(d), &d.mic, &[]);
            let p = Pen { a: self.a * ((tip - 0.4) / 0.6).max(0.0), ..*self };
            p.text(tip_hint(d), [35.0, SIDE_H - 3.0 + ROW * d.mic.len().min(ROWS) as f32, w - 46.0, ROW], 11.5, 500, -1, 0.6);
        }
    }

    fn list(&self, w: f32, tip: f32, title: &str, all: &[String], times: &[String]) {
        let p = Pen { a: self.a * ((tip - 0.4) / 0.6).max(0.0), ..*self };
        if p.a > 0.0 {
            p.text(title, [35.0, 0.0, w - 46.0, SIDE_H], 11.5, 500, -1, 0.7);
            for (i, n) in all.iter().take(ROWS).enumerate() {
                let y = SIDE_H - 3.0 + ROW * i as f32;
                let time = times.get(i).filter(|t| !t.is_empty());
                let room = time.map_or(0.0, |t| self.g.text_width(t, 12.0, 500) + 12.0);
                p.text(n, [35.0, y, w - 46.0 - room, ROW], 12.5, 600, -1, 1.0);
                if let Some(t) = time {
                    p.text(t, [w - 12.0 - room, y, room, ROW], 12.0, 500, 1, 0.7);
                }
            }
        }
    }

    fn lock(&self, (x, y): (f32, f32)) {
        self.fill([x - 5.2, y - 1.4, 10.4, 7.8], 2.2, self.accent(GREEN), 1.0);
        self.arc((x, y - 2.4), 3.3, 0.75, 0.5, 1.5, self.accent(GREEN), 1.0);
        for s in [-1.0, 1.0] {
            self.fill([x + s * 3.3 - 0.75, y - 2.6, 1.5, 2.0], 0.0, self.accent(GREEN), 1.0);
        }
    }

    /// The small island on the left, as above.
    pub fn small_left(&self, w: f32, tip: f32, d: &Model) {
        self.lock((18.0, SIDE_H / 2.0));
        Pen { a: self.a * (1.0 - tip * 2.5).max(0.0), ..*self }.text("VPN", [28.0, 0.0, 30.0, SIDE_H], 12.0, 600, -1, 1.0);
        self.list(w, tip, vpn_title(d), &d.vpn, &d.vpn_time);
    }

    /// What the pages show beside the dots. `main` is 1 on the page that has a list of the rest.
    pub fn marks(&self, main: f32, d: &Model) {
        if d.sharing {
            self.screen((-46.0, 11.0));
        }
        if let Some((left, kind)) = d.leave {
            let x = leave_mark(d);
            self.leaving((x, 11.0), kind);
            self.text(&clock(left.ceil()), [x + 12.0, 1.0, 60.0, 20.0], 12.0, 600, -1, 1.0);
        }
        let this = Pen { a: self.a * (1.0 - main), ..*self };
        if mic_on(d) {
            this.mic((46.0, 11.0), d.voice, d.mic_muted);
        }
        if !d.vpn.is_empty() {
            this.lock((if d.sharing { -70.0 } else { -46.0 }, 10.0));
        }
    }

    /// Headphones and their battery, ending at `right`.
    pub fn headset(&self, right: f32, cy: f32, size: f32, d: &Model) {
        let Some((p, charging)) = d.headset else { return };
        let c = self.level(p, charging);
        let digits = p.to_string().len() as f32;
        let mut x = right - size * (0.62 * digits + 1.15) - 13.0;
        if charging {
            self.bolt((x + 3.6, cy), c);
            x -= BOLT;
        }
        self.headphones(x, cy, c);
        self.text(&format!("{p} %"), [right - 60.0, cy - 10.0, 60.0, 20.0], size, 600, 1, 1.0);
    }

    fn level(&self, p: u8, charging: bool) -> [f32; 3] {
        if charging { self.accent(GREEN) } else if p <= 20 { self.accent(RED) } else { self.ink() }
    }

    /// Outline of a rounded box around a centre.
    fn frame(&self, (cx, cy): (f32, f32), w: f32, h: f32, rad: f32, line: f32) {
        self.g.rrect_line(self.at([cx - w / 2.0, cy - h / 2.0, w, h]), rad, line, self.ink(), self.a);
    }

    fn device(&self, (x, y): (f32, f32), kind: Kind) {
        let dot = |dx: f32, dy: f32, w: f32, h: f32| self.fill([x + dx - w / 2.0, y + dy - h / 2.0, w, h], w.min(h) / 2.0, self.ink(), 1.0);
        match kind {
            Kind::Audio => self.headphones(x, y, self.ink()),
            Kind::Mouse => {
                self.frame((x, y), 9.0, 13.0, 4.5, 1.4);
                dot(0.0, -2.8, 1.4, 3.0);
            }
            Kind::Keyboard => {
                self.frame((x, y), 15.0, 10.0, 2.6, 1.4);
                [-3.6, 0.0, 3.6].into_iter().for_each(|dx| dot(dx, -1.8, 1.5, 1.5));
                dot(0.0, 1.8, 6.0, 1.4);
            }
            Kind::Gamepad => {
                self.frame((x, y), 15.0, 10.0, 4.8, 1.4);
                dot(-3.4, 0.0, 4.2, 1.3);
                dot(-3.4, 0.0, 1.3, 4.2);
                dot(3.4, 0.0, 2.0, 2.0);
            }
            Kind::Case => {
                self.frame((x, y), 13.0, 10.0, 3.6, 1.4);
                self.fill([x - 6.0, y - 1.6, 12.0, 1.2], 0.0, self.ink(), 1.0);
                dot(0.0, 1.8, 1.6, 1.6);
            }
            Kind::Computer => {
                self.frame((x, y - 1.2), 11.5, 8.0, 1.8, 1.4);
                dot(0.0, 4.4, 15.0, 1.6);
            }
            Kind::Other => {
                dot(0.0, 0.0, 3.2, 3.2);
                self.arc((x, y), 6.0, 0.0, 1.0, 1.4, self.ink(), 0.9);
            }
        }
    }

    /// Beside the music: who uses the microphone, VPNs and batteries, as rings around their icons.
    fn devices(&self, x: f32, h: f32, d: &Model, hot: Option<Action>) {
        let all = lines(d);
        self.fill([x, 14.0, 1.0, h - 28.0], 0.5, self.ink(), 0.16);
        let (n, step) = devices_step(all.len());
        for (i, v) in all.iter().enumerate() {
            let at = i as f32 - d.roll;
            // A line fades while it leaves the list.
            let p = Pen { a: self.a * (at + 1.0).min(LINES as f32 - at).clamp(0.0, 1.0), ..*self };
            if p.a <= 0.0 {
                continue;
            }
            let (cx, cy) = (x + 32.0, h / 2.0 - 3.0 + step * (at - (n - 1.0) / 2.0));
            let ring = |c: [f32; 3], part: f32| {
                p.arc((cx, cy), 16.0, 0.0, 1.0, 3.2, p.ink(), 0.16);
                p.arc((cx, cy), 16.0, 0.0, part, 3.2, c, 1.0);
            };
            let (above, below) = ([x + 58.0, cy - 17.0, RIGHT - 72.0, 17.0], [x + 58.0, cy - 1.0, RIGHT - 72.0, 18.0]);
            match v {
                Line::Mic => {
                    p.arc((cx, cy), 16.0, 0.0, 1.0, 3.2, mix(p.ink(), p.accent(GREEN), d.voice), 0.16 + 0.84 * d.voice);
                    if hot == Some(Action::Mute) {
                        p.fill([cx - 16.0, cy - 16.0, 32.0, 32.0], 16.0, p.ink(), 0.13);
                    }
                    p.mic((cx, cy), d.voice, d.mic_muted);
                    p.text(d.t("Mikrofón", "Microphone"), above, 12.0, 500, -1, 0.75);
                    if d.mic_muted {
                        p.text(d.t("Stlmený", "Muted"), below, 13.0, 600, -1, 1.0);
                    } else {
                        p.text(&some(p.g, &d.mic, below[2]), below, 13.0, 600, -1, 1.0);
                    }
                }
                Line::Vpn => {
                    ring(p.accent(GREEN), 1.0);
                    p.lock((cx, cy - 1.0));
                    if d.vpn.len() > 1 {
                        let (bx, by) = (cx + 12.0, cy - 12.0);
                        p.fill([bx - 7.5, by - 7.5, 15.0, 15.0], 7.5, p.accent(GREEN), 1.0);
                        p.g.text(&d.vpn.len().to_string(), p.at([bx - 7.5, by - 7.5, 15.0, 15.0]), 10.0, 700, 0, mix([0.02, 0.12, 0.05], [1.0; 3], p.light), p.a);
                    }
                    // The one before leaves upwards while the next one comes from below.
                    let (now, part) = (d.vpn_turn.floor(), d.vpn_turn.fract());
                    for (which, dy, a) in [(now, -7.0 * part, 1.0 - part * 2.0), (now + 1.0, 7.0 * (1.0 - part), part * 2.0 - 1.0)] {
                        let p = Pen { a: p.a * a.max(0.0), y: p.y + dy, ..p };
                        let i = which as usize % d.vpn.len();
                        if p.a > 0.0 {
                            let time = d.vpn_time.get(i).filter(|t| !t.is_empty());
                            p.text(&time.map_or("VPN".into(), |t| format!("VPN · {t}")), above, 12.0, 500, -1, 0.75);
                            p.text(&d.vpn[i], below, 13.0, 600, -1, 1.0);
                        }
                    }
                }
                Line::Battery(name, level, charging, kind) => {
                    ring(p.accent(if *charging || *level > 20 { GREEN } else { RED }), *level as f32 / 100.0);
                    p.device((cx, cy), *kind);
                    p.text(name, above, 12.0, 500, -1, 0.75);
                    p.text(&format!("{level} %"), below, 13.0, 600, -1, 1.0);
                    if *charging {
                        p.bolt((below[0] + 13.0 * (0.62 * level.to_string().len() as f32 + 1.15) + 7.0, below[1] + 9.0), p.accent(GREEN));
                    }
                }
            }
        }
        if all.len() > LINES {
            let (track, share) = (h - 44.0, LINES as f32 / all.len() as f32);
            self.fill([x + RIGHT - 9.0, 20.0, 3.0, track], 1.5, self.ink(), 0.10);
            self.fill([x + RIGHT - 9.0, 20.0 + track * (1.0 - share) * d.roll / roll_max(d), 3.0, track * share], 1.5, self.ink(), 0.45);
        }
    }

    /// Chip, graphics card, memory and drive, in this order.
    fn part(&self, (x, y): (f32, f32), which: usize) {
        let bar = |dx: f32, dy: f32, w: f32, h: f32| self.fill([x + dx - w / 2.0, y + dy - h / 2.0, w, h], 0.5, self.ink(), 1.0);
        match which {
            0 => {
                self.frame((x, y), 10.0, 10.0, 2.4, 1.4);
                bar(0.0, 0.0, 3.6, 3.6);
                for k in [-2.6, 2.6] {
                    for e in [-6.8, 6.8] {
                        bar(k, e, 1.3, 2.4);
                        bar(e, k, 2.4, 1.3);
                    }
                }
            }
            1 => {
                self.frame((x + 0.6, y), 15.0, 10.0, 2.2, 1.4);
                bar(-8.0, 0.6, 1.4, 12.0);
                self.arc((x + 0.6, y), 2.5, 0.0, 1.0, 1.3, self.ink(), 1.0);
            }
            2 => {
                self.frame((x, y - 1.0), 16.0, 8.0, 1.6, 1.4);
                [-4.0, 0.0, 4.0].into_iter().for_each(|dx| bar(dx, -1.0, 1.8, 3.4));
                [-4.8, -1.6, 1.6, 4.8].into_iter().for_each(|dx| bar(dx, 4.6, 1.4, 2.0));
            }
            _ => {
                self.frame((x, y), 15.0, 10.0, 2.6, 1.4);
                bar(-2.0, 1.8, 6.0, 1.3);
                bar(4.0, 1.8, 1.9, 1.9);
            }
        }
    }

    fn dial(&self, (x, y): (f32, f32)) {
        self.arc((x, y), 6.8, 0.0, 1.0, 1.5, self.ink(), 1.0);
        self.fill([x - 0.75, y - 4.2, 1.5, 5.0], 0.7, self.ink(), 1.0);
        self.fill([x - 0.75, y - 0.75, 4.2, 1.5], 0.7, self.ink(), 1.0);
    }

    fn timer_labels(&self, m: Mode, d: &Model) {
        for (act, r) in inner_buttons(m, d) {
            match act {
                Action::Timer(n) => self.text(&format!("{n} min"), r, 13.0, 600, 0, 1.0),
                Action::AddMinute => {
                    self.text("+1 min", r, 13.0, 600, 0, 1.0);
                    if let Some((left, total)) = d.timer {
                        let (c, y) = (self.accent(ORANGE), r[1] + 16.0);
                        self.arc((36.0, y), 11.0, 0.0, 1.0, 3.0, c, 0.25);
                        self.arc((36.0, y), 11.0, 0.0, left / total, 3.0, c, 1.0);
                        self.g.text(&clock(left.ceil()), self.at([58.0, y - 16.0, 100.0, 32.0]), 20.0, 600, -1, c, self.a);
                    }
                }
                Action::CancelTimer => self.text(d.t("Zrušiť", "Cancel"), r, 13.0, 600, 0, 1.0),
                Action::Page(Mode::Clock) => self.dial((r[0] + 16.0, r[1] + 16.0)),
                _ => {}
            }
        }
    }

    fn speaker(&self, x: f32, cy: f32, level: f32, muted: bool) {
        self.poly(&[(x, cy - 2.6), (x + 3.4, cy - 2.6), (x + 7.6, cy - 6.2), (x + 7.6, cy + 6.2), (x + 3.4, cy + 2.6), (x, cy + 2.6)], 1.2, 1.0);
        if muted {
            let ink = self.ink();
            for s in [-1.0, 1.0] {
                // Two crossing strokes, drawn as thin quads.
                self.g.poly(
                    &[(x + 10.4, cy - 2.7 * s), (x + 11.4, cy - 3.5 * s), (x + 16.6, cy + 2.7 * s), (x + 15.6, cy + 3.5 * s)].map(|p| (p.0 + self.x, p.1 + self.y)),
                    0.0,
                    ink,
                    self.a,
                );
            }
        } else {
            for (i, r) in [3.8f32, 7.2].into_iter().enumerate() {
                let on = level > 0.01 + 0.5 * i as f32;
                self.arc((x + 8.4, cy), r, 0.125, 0.25, 1.5, self.ink(), if on { 1.0 } else { 0.25 });
            }
        }
    }

    /// An arrow into a tray.
    fn tray(&self, (x, y): (f32, f32)) {
        self.fill([x - 11.0, y + 7.0, 22.0, 2.4], 1.2, self.ink(), 1.0);
        self.fill([x - 11.0, y + 1.0, 2.4, 8.0], 1.2, self.ink(), 1.0);
        self.fill([x + 8.6, y + 1.0, 2.4, 8.0], 1.2, self.ink(), 1.0);
        self.fill([x - 1.2, y - 12.0, 2.4, 10.0], 1.2, self.ink(), 1.0);
        self.poly(&[(x - 5.2, y - 5.0), (x + 5.2, y - 5.0), (x, y + 1.6)], 1.0, 1.0);
    }

    fn note(&self, x: f32, y: f32, s: f32) {
        self.fill([x + s * 0.18, y + s * 0.62, s * 0.28, s * 0.22], s * 0.11, self.ink(), 0.9);
        self.fill([x + s * 0.40, y + s * 0.18, s * 0.07, s * 0.56], s * 0.03, self.ink(), 0.9);
        self.poly(&[(x + s * 0.40, y + s * 0.18), (x + s * 0.74, y + s * 0.28), (x + s * 0.74, y + s * 0.42), (x + s * 0.40, y + s * 0.32)], 0.0, 0.9);
    }

    pub fn art(&self, r: [f32; 4], d: &Model) {
        let q = [r[0], r[1], r[2], r[2]];
        match &d.art {
            Some(b) => self.g.image(b, self.at(q), r[3], self.a),
            None => {
                self.fill(q, r[3], self.ink(), 0.14);
                self.note(r[0], r[1], r[2]);
            }
        }
    }

    /// `hot` is the button under the pointer.
    pub fn draw(&self, m: Mode, d: &Model, hot: Option<Action>) {
        if self.a <= 0.004 {
            return;
        }
        match m {
            _ if expanded(m) => Pen { y: self.y + DOTS, ..*self }.content(m, d, hot),
            _ => self.content(m, d, hot),
        }
    }

    /// The dots, `step` apart around x = 0. They stay in place when the height of the page
    /// changes. `on` says how much each of them is lit.
    pub fn dots(&self, step: f32, on: [f32; 3]) {
        for (i, on) in on.into_iter().enumerate() {
            let (x, r) = (step * (i as f32 - 1.0), 2.5);
            self.fill([x - r, 9.5 - r, 2.0 * r, 2.0 * r], r, self.ink(), 0.3 + 0.65 * on);
        }
    }

    /// Icons and names of the pages in the split island, laid out like the dots.
    pub fn parts(&self, step: f32, w: f32, d: &Model, on: [f32; 3]) {
        let (_, h, r) = size(Mode::Pick, d);
        for (i, on) in on.into_iter().enumerate() {
            let (x, y) = (step * (i as f32 - 1.0), 46.0);
            self.fill([x - w / 2.0 + 5.0, 5.0, w - 10.0, h - 10.0], r - 5.0, self.ink(), 0.15 * on);
            let name = match PAGES[i] {
                Mode::System => {
                    self.arc((x, y), 12.0, 0.0, 1.0, 3.4, self.ink(), 0.25);
                    self.arc((x, y), 12.0, 0.0, 0.68, 3.4, self.accent(GREEN), 1.0);
                    d.t("Prehľad", "Overview")
                }
                Mode::Files => {
                    self.tray((x, y));
                    d.t("Súbory", "Files")
                }
                _ if d.media.is_some() => {
                    self.note(x - 19.0, y - 19.0, 40.0);
                    d.t("Hudba", "Music")
                }
                _ => {
                    self.arc((x, y), 12.0, 0.0, 1.0, 1.8, self.ink(), 1.0);
                    self.fill([x - 0.9, y - 7.2, 1.8, 8.1], 0.9, self.ink(), 1.0);
                    self.fill([x - 0.9, y - 0.9, 6.6, 1.8], 0.9, self.ink(), 1.0);
                    d.t("Domov", "Home")
                }
            };
            self.text(name, [x - w / 2.0, 70.0, w, 20.0], 13.0, 600, 0, 0.75 + 0.25 * on);
        }
    }

    fn content(&self, m: Mode, d: &Model, hot: Option<Action>) {
        let (w, h, _) = size(m, d);
        for (act, r) in inner_buttons(m, d) {
            let on = hot == Some(act);
            match act {
                Action::Seek | Action::AllFiles | Action::ClearFiles | Action::RemoveFile(_) | Action::ShotPicture => {}
                Action::File(_) if !on => {}
                Action::File(_) => self.fill(r, 16.0, self.ink(), 0.10),
                Action::Page(_) if d.media.is_some() && !on => {}
                Action::Prev | Action::Next | Action::Toggle | Action::Shift(..) | Action::Dismiss => {
                    if on {
                        self.fill(r, r[2].min(r[3]) / 2.0, self.ink(), 0.13);
                    }
                }
                _ => self.fill(r, r[3] / 2.0, self.ink(), if on { 0.24 } else { 0.12 }),
            }
        }
        match m {
            // Drawn apart, as its parts move.
            Mode::Pick => {}
            Mode::Compact => {
                let share = share_width(d);
                if d.sharing {
                    self.screen((21.0, h / 2.0));
                    self.text(d.t("Zdieľaš obrazovku", "Sharing screen"), [36.0, 0.0, share - 40.0, h], 13.0, 600, -1, 1.0);
                    self.fill([share, 9.0, 1.0, h - 18.0], 0.5, self.ink(), 0.25);
                }
                let off = notes_width(d);
                if let Some((left, kind)) = d.leave {
                    self.leaving((share + 20.0, h / 2.0), kind);
                    let t = clock(left.ceil());
                    let s = if d.sharing { t } else { format!("{} {t}", leave_name(d)) };
                    self.text(&s, [share + 34.0, 0.0, off - share - 36.0, h], 13.0, 600, -1, 1.0);
                    self.fill([off, 9.0, 1.0, h - 18.0], 0.5, self.ink(), 0.25);
                }
                // The rest is laid out as if it were alone.
                let w = w - off;
                let this = Pen { x: self.x + off, ..*self };
                let from = if tight(d) { 30.0 } else { 60.0 };
                match (&d.media, d.timer.map(|t| t.0).or(d.stopwatch.map(|t| t.0))) {
                    (None, None) => {
                        if let Some((p, c)) = d.battery {
                            this.text(&d.time, [13.0, 0.0, 70.0, h], 13.0, 600, -1, 1.0);
                            this.text(&format!("{p}"), [60.0, 0.0, w - 60.0 - 41.0, h], 12.0, 500, 1, 0.8);
                            this.battery(w - 37.0, h / 2.0, p, c);
                        } else {
                            this.text(&d.time, [0.0, 0.0, w, h], 13.0, 600, 0, 1.0);
                        }
                    }
                    (None, Some(_)) => this.text(&d.time, [13.0, 0.0, 70.0, h], 13.0, 600, -1, 1.0),
                    (Some(_), None) => this.bars(w - 34.0, h / 2.0, 15.0, d),
                    _ => {}
                }
                if let Some((left, total)) = d.timer {
                    let c = this.accent(ORANGE);
                    this.arc((w - 18.0, h / 2.0), 6.5, 0.0, 1.0, 2.2, c, 0.25);
                    this.arc((w - 18.0, h / 2.0), 6.5, 0.0, left / total, 2.2, c, 1.0);
                    this.g.text(&clock(left.ceil()), this.at([from, 0.0, w - from - 31.0, h]), 13.0, 600, 1, c, this.a);
                } else if let Some((secs, on)) = d.stopwatch {
                    let a = if on { 1.0 } else { 0.55 };
                    this.stopwatch((w - 18.0, h / 2.0 + 1.0), 6.0, secs, a);
                    this.text(&clock(secs), [from, 0.0, w - from - 31.0, h], 13.0, 600, 1, a);
                }
            }
            Mode::Track => {
                if let Some(m) = &d.media {
                    // Plain audio often has no author; its name then takes the middle.
                    let one = m.artist.trim().is_empty();
                    self.text(&m.title, [58.0, if one { 0.0 } else { 10.0 }, w - 58.0 - 52.0, if one { h } else { 19.0 }], 13.5, 600, -1, 1.0);
                    self.text(&m.artist, [58.0, 28.0, w - 58.0 - 52.0, 18.0], 12.0, 400, -1, 0.68);
                    self.bars(w - 42.0, h / 2.0, 18.0, d);
                }
            }
            Mode::Volume => {
                let v = if d.muted { 0.0 } else { d.volume };
                self.speaker(16.0, h / 2.0, v, d.muted);
                let bw = w - 44.0 - 58.0;
                self.fill([44.0, h / 2.0 - 3.0, bw, 6.0], 3.0, self.ink(), 0.20);
                self.fill([44.0, h / 2.0 - 3.0, bw * v, 6.0], 3.0, self.ink(), 1.0);
                self.text(&format!("{} %", (v * 100.0).round()), [w - 58.0, 0.0, 44.0, h], 12.5, 600, 1, 1.0);
            }
            Mode::Power => {
                let (p, c) = d.battery.unwrap_or((100, true));
                self.text(if c { d.t("Nabíja sa", "Charging") } else { d.t("Na batérii", "On battery") }, [18.0, 0.0, 130.0, h], 13.0, 600, -1, 1.0);
                self.text(&format!("{p} %"), [120.0, 0.0, w - 120.0 - 52.0, h], 13.0, 600, 1, 1.0);
                self.battery(w - 43.0, h / 2.0, p, c);
            }
            Mode::Headset => {
                let (p, c) = d.headset.unwrap_or((100, true));
                self.headphones(24.0, h / 2.0, self.ink());
                self.text(if c { d.t("Nabíja sa", "Charging") } else { d.t("Slabá batéria", "Low battery") }, [42.0, 0.0, 110.0, h], 13.0, 600, -1, 1.0);
                self.text(&format!("{p} %"), [134.0, 0.0, w - 134.0 - 52.0, h], 13.0, 600, 1, 1.0);
                self.battery(w - 43.0, h / 2.0, p, c);
            }
            Mode::Leave => {
                self.leaving((27.0, h / 2.0), d.leave.map_or(1, |l| l.1));
                self.text(leave_name(d), [48.0, 8.0, w - 240.0, 17.0], 12.0, 500, -1, 0.75);
                self.text(&clock(d.leave.map_or(0.0, |l| l.0.ceil())), [48.0, 23.0, w - 240.0, 21.0], 16.0, 650, -1, 1.0);
                self.text("+5 min", [w - 190.0, 11.0, 68.0, 30.0], 13.0, 600, 0, 1.0);
                self.text(d.t("Zrušiť", "Cancel"), [w - 116.0, 11.0, 72.0, 30.0], 13.0, 600, 0, 1.0);
                self.cross((w - 26.0, h / 2.0), 0.8);
            }
            Mode::Offer => {
                // An arrow that goes back round a window.
                self.arc((28.0, h / 2.0), 8.5, 0.08, 0.8, 1.8, self.ink(), 1.0);
                self.poly(&[(23.6, h / 2.0 - 11.6), (30.2, h / 2.0 - 8.6), (24.6, h / 2.0 - 4.2)], 0.5, 1.0);
                self.text(d.t("Obnoviť prácu?", "Reopen your work?"), [50.0, 8.0, w - 180.0, 19.0], 13.5, 600, -1, 1.0);
                self.text(&things(d), [50.0, 26.0, w - 180.0, 17.0], 12.0, 400, -1, 0.68);
                self.text(d.t("Obnoviť", "Reopen"), [w - 126.0, 11.0, 82.0, 30.0], 13.0, 600, 0, 1.0);
                self.cross((w - 26.0, h / 2.0), 0.8);
            }
            Mode::Shot => {
                if let Some(s) = &d.shot {
                    let r = picture_rect(s);
                    let on = hot == Some(Action::ShotPicture);
                    // Under the pointer it comes a little closer.
                    let n = if on { 1.5 } else { 0.0 };
                    let r = [r[0] - n, r[1] - n, r[2] + 2.0 * n, r[3] + 2.0 * n];
                    let rad = 9.0f32.min(r[2].min(r[3]) / 4.0);
                    self.fill([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], rad + 1.0, self.ink(), if on { 0.5 } else { 0.22 });
                    if let Some(b) = &s.bmp {
                        self.g.image(b, self.at(r), rad, self.a);
                    }
                    let x = PICTURE[0] + PICTURE[2] + 12.0;
                    self.text(d.t("Snímka je v schránke", "Screenshot copied"), [x + 1.0, 9.0, w - x - 40.0, 19.0], 13.5, 600, -1, 1.0);
                    self.text(&s.size, [x + 1.0, 27.0, w - x - 40.0, 17.0], 12.0, 400, -1, 0.68);
                }
                for (a, r) in shot_buttons(d) {
                    let name = match a {
                        Action::ShotEdit => d.t("Upraviť", "Edit"),
                        Action::ShotText => "Text",
                        Action::ShotPin => d.t("Pripnúť", "Pin"),
                        _ => "uDrop",
                    };
                    self.text(name, r, 13.0, 600, 0, 1.0);
                }
                self.cross((w - 24.0, 24.0), 0.8);
            }
            Mode::Note if d.note.contains('\n') => {
                // A box with a lid
                self.fill([18.0, h / 2.0 - 9.5, 20.0, 6.5], 2.0, self.ink(), 1.0);
                for x in [19.5, 34.5] {
                    self.fill([x, h / 2.0 - 1.6, 2.0, 11.0], 1.0, self.ink(), 1.0);
                }
                self.fill([19.5, h / 2.0 + 7.6, 17.0, 2.0], 1.0, self.ink(), 1.0);
                self.fill([25.0, h / 2.0 + 0.8, 6.0, 2.0], 1.0, self.ink(), 1.0);
                let (title, line) = d.note.split_once('\n').unwrap_or_default();
                self.text(title, [48.0, 6.0, w - 64.0, 19.0], 13.5, 600, -1, 1.0);
                self.text(line, [48.0, 24.0, w - 64.0, 17.0], 12.0, 400, -1, 0.68);
            }
            Mode::Note => {
                let none = d.note.is_empty();
                // Lines of a text between the corners of a frame.
                for (x, y) in [(19.0, 15.0), (19.0, h - 17.0), (30.0, 15.0), (30.0, h - 17.0)] {
                    self.fill([x, y, 6.0, 2.0], 1.0, self.ink(), 1.0);
                }
                for x in [19.0, 34.0] {
                    self.fill([x, 15.0, 2.0, 5.5], 1.0, self.ink(), 1.0);
                    self.fill([x, h - 20.5, 2.0, 5.5], 1.0, self.ink(), 1.0);
                }
                self.fill([23.0, h / 2.0 - 3.4, 9.0, 2.0], 1.0, self.ink(), if none { 0.4 } else { 1.0 });
                self.fill([23.0, h / 2.0 + 1.4, 6.0, 2.0], 1.0, self.ink(), if none { 0.4 } else { 1.0 });
                if none {
                    self.text(d.t("Nenašiel sa žiadny text", "No text was found"), [48.0, 0.0, w - 64.0, h], 13.5, 600, -1, 1.0);
                } else {
                    self.text(d.t("Text je v schránke", "Text copied"), [48.0, 6.0, w - 64.0, 19.0], 13.5, 600, -1, 1.0);
                    self.text(&d.note, [48.0, 24.0, w - 64.0, 17.0], 12.0, 400, -1, 0.68);
                }
            }
            Mode::Ring => {
                let c = self.accent(ORANGE);
                self.arc((28.0, h / 2.0), 8.5, 0.0, 1.0, 2.4, c, 1.0);
                self.fill([26.9, h / 2.0 - 5.0, 2.2, 6.0], 1.1, c, 1.0);
                self.fill([26.9, h / 2.0 - 1.0, 5.4, 2.2], 1.1, c, 1.0);
                self.text(&d.ring, [48.0, 0.0, w - 70.0, h], 14.0, 600, -1, 1.0);
            }
            Mode::Main => {
                if w > LEFT {
                    self.devices(LEFT, h - DOTS, d, hot);
                }
                self.timer_labels(m, d);
                let w = LEFT;
                if let Some(m) = &d.media {
                    self.text(&m.title, [94.0, if m.artist.trim().is_empty() { 36.0 } else { 25.0 }, w - 94.0 - 56.0, 25.0], 16.5, 600, -1, 1.0);
                    self.text(&m.artist, [94.0, 50.0, w - 94.0 - 56.0, 20.0], 13.0, 400, -1, 0.68);
                    self.bars(w - 42.0, 48.0, 22.0, d);
                    if m.duration > 1.0 {
                        let (now, k) = (m.now(), (m.now() / m.duration) as f32);
                        let t = if hot == Some(Action::Seek) { 7.0 } else { 5.0 };
                        self.fill([66.0, 97.0 - t / 2.0, 248.0, t], t / 2.0, self.ink(), 0.20);
                        self.fill([66.0, 97.0 - t / 2.0, (248.0 * k).max(t), t], t / 2.0, self.ink(), 0.95);
                        self.text(&clock(now as f32), [18.0, 88.0, 44.0, 18.0], 11.0, 500, -1, 0.7);
                        self.text(&format!("-{}", clock((m.duration - now) as f32)), [318.0, 88.0, 44.0, 18.0], 11.0, 500, 1, 0.7);
                    }
                    let y = 130.0;
                    for (cx, s) in [(132.0, -1.0), (248.0, 1.0)] {
                        for o in [-8.0, 0.5] {
                            self.poly(&[(cx + s * o, y - 6.5), (cx + s * (o + 8.0), y), (cx + s * o, y + 6.5)], 1.6, 1.0);
                        }
                    }
                    if m.playing {
                        self.fill([182.0, y - 9.0, 5.4, 18.0], 1.8, self.ink(), 1.0);
                        self.fill([192.6, y - 9.0, 5.4, 18.0], 1.8, self.ink(), 1.0);
                    } else {
                        self.poly(&[(184.0, y - 9.0), (199.5, y), (184.0, y + 9.0)], 2.0, 1.0);
                    }
                } else {
                    self.text(&d.time, [20.0, 14.0, 220.0, 50.0], 40.0, 600, -1, 1.0);
                    self.text(&d.date, [22.0, 65.0, 260.0, 20.0], 13.0, 400, -1, 0.7);
                }
            }
            Mode::Files => {
                let s = &d.shelf;
                if s.items.is_empty() || s.over {
                    let y = if s.items.is_empty() { 12.0 } else { 34.0 };
                    self.g.rrect_line(self.at([13.0, y, w - 26.0, h - DOTS - 13.0 - y]), 22.0, 1.4, self.ink(), if s.over { 0.9 } else { 0.28 } * self.a);
                }
                if s.items.is_empty() {
                    self.tray((w / 2.0, 52.0));
                    self.text(d.t("Sem pusti súbory", "Drop files here"), [20.0, 72.0, w - 40.0, 22.0], 14.5, 600, 0, 1.0);
                    if !s.hotkey.is_empty() {
                        self.text(&format!("{} {}", d.t("alebo ich označ a stlač", "or select them and press"), s.hotkey), [20.0, 95.0, w - 40.0, 18.0], 12.0, 400, 0, 0.7);
                    }
                } else {
                    self.text(&format!("{} · {}", d.t("Súbory", "Files"), s.items.len()), [24.0, 8.0, 170.0, 22.0], 14.0, 600, -1, 1.0);
                    self.text(d.t("Vyčistiť", "Clear"), [w - 100.0, 8.0, 76.0, 22.0], 12.0, 500, 1, if hot == Some(Action::ClearFiles) { 1.0 } else { 0.65 });
                    for (n, i) in (s.first..s.items.len()).take(SHOWN).enumerate() {
                        let (it, t) = (&s.items[i], tile(n));
                        let pic = [t[0] + 18.0, t[1] + 12.0, 52.0, 52.0];
                        match &it.bmp {
                            Some(b) => self.g.image(b, self.at(pic), 11.0, self.a),
                            None => self.fill(pic, 11.0, self.ink(), 0.14),
                        }
                        self.text(&it.name, [t[0] + 5.0, t[1] + 69.0, t[2] - 10.0, 17.0], 11.5, 600, 0, 1.0);
                        self.text(&it.info, [t[0] + 5.0, t[1] + 85.0, t[2] - 10.0, 15.0], 10.5, 400, 0, 0.65);
                        if matches!(hot, Some(Action::File(k) | Action::RemoveFile(k)) if k == i) {
                            self.cross((t[0] + 74.0, t[1] + 10.0), if hot == Some(Action::RemoveFile(i)) { 1.0 } else { 0.6 });
                        }
                    }
                    // More files wait on this side.
                    for (more, x, k) in [(s.first > 0, 9.0, -1.0), (s.first + SHOWN < s.items.len(), w - 9.0, 1.0)] {
                        if more {
                            self.poly(&[(x - 2.0 * k, 78.0), (x + 2.6 * k, 83.0), (x - 2.0 * k, 88.0)], 1.0, 0.7);
                        }
                    }
                }
            }
            Mode::Clock => {
                let (secs, on) = d.stopwatch.unwrap_or((0.0, false));
                self.text(d.t("Stopky", "Stopwatch"), [20.0, 14.0, 120.0, 18.0], 12.0, 500, -1, 0.7);
                self.text(&format!("{}{}{}", clock(secs), d.t(",", "."), (secs * 10.0) as u32 % 10), [20.0, 32.0, 200.0, 40.0], 30.0, 600, -1, 1.0);
                if on {
                    self.fill([336.0, 33.0, 4.2, 14.0], 1.4, self.ink(), 1.0);
                    self.fill([343.8, 33.0, 4.2, 14.0], 1.4, self.ink(), 1.0);
                } else {
                    self.poly(&[(337.0, 33.0), (349.5, 40.0), (337.0, 47.0)], 1.6, 1.0);
                }
                if d.stopwatch.is_some() {
                    self.cross((294.0, 40.0), 1.0);
                }
                self.fill([20.0, 79.0, w - 40.0, 1.0], 0.5, self.ink(), 0.14);
                self.text(d.t("Budík", "Alarm"), [20.0, 88.0, 120.0, 18.0], 12.0, 500, -1, 0.7);
                self.text(&format!("{:02}", d.setting.0), [40.0, 107.0, 32.0, 36.0], 24.0, 600, 0, 1.0);
                self.text(":", [94.0, 105.0, 12.0, 36.0], 24.0, 600, 0, 0.7);
                self.text(&format!("{:02}", d.setting.1), [128.0, 107.0, 32.0, 36.0], 24.0, 600, 0, 1.0);
                for (act, r) in inner_buttons(m, d) {
                    match act {
                        Action::Shift(a, b) => {
                            let (x, y, s) = (r[0] + 11.0, r[1] + 15.0, (a + b).signum() as f32);
                            self.poly(&[(x - 2.4 * s, y - 4.5), (x + 3.0 * s, y), (x - 2.4 * s, y + 4.5)], 1.2, 1.0);
                        }
                        Action::AddAlarm => self.text(d.t("Nastaviť", "Set"), r, 13.0, 600, 0, 1.0),
                        Action::RemoveAlarm(i) => {
                            let (h, m) = d.alarms[i];
                            self.text(&format!("{h:02}:{m:02}"), [r[0] + 11.0, r[1], 44.0, r[3]], 13.0, 600, -1, 1.0);
                            self.cross((r[0] + 67.0, r[1] + 14.0), if hot == Some(act) { 1.0 } else { 0.55 });
                        }
                        _ => {}
                    }
                }
                self.fill([20.0, clock_timer(d) - 1.0, w - 40.0, 1.0], 0.5, self.ink(), 0.14);
                self.timer_labels(m, d);
            }
            Mode::System => {
                let l = &d.load;
                let gb = d.num(l.ram_used as f64 / (1u64 << 30) as f64);
                let temp = |t: Option<f32>| t.map(|t| format!("{t:.0} °C"));
                let free = format!("{} {}", human(l.disk_free), d.t("voľné", "free"));
                let parts = [
                    (d.t("Procesor", "CPU"), Some(l.cpu), temp(l.cpu_temp).or(l.ghz.map(|v| format!("{} GHz", d.num(v as f64)))), l.cpu_temp),
                    (d.t("Grafika", "GPU"), l.gpu, temp(l.gpu_temp), l.gpu_temp),
                    (d.t("Pamäť", "Memory"), Some(l.ram), Some(format!("{gb} GB")), None),
                    (d.t("Disk", "Disk"), Some(l.disk), Some(free), None),
                ];
                for (i, (name, v, below, t)) in parts.into_iter().enumerate() {
                    let cx = w / 2.0 + 112.0 * (i as f32 - 1.5);
                    let c = |bad: bool, warm: bool| self.accent(if bad { RED } else if warm { ORANGE } else { GREEN });
                    let k = v.unwrap_or(0.0);
                    self.arc((cx, 48.0), 31.0, 0.0, 1.0, 5.0, self.ink(), 0.16);
                    self.arc((cx, 48.0), 31.0, 0.0, k, 5.0, c(k > 0.9, k > 0.75), 1.0);
                    self.part((cx, 38.0), i);
                    self.text(&v.map_or("–".into(), |v| format!("{:.0} %", v * 100.0)), [cx - 30.0, 47.0, 60.0, 20.0], 13.0, 600, 0, 1.0);
                    self.text(name, [cx - 54.0, 86.0, 108.0, 18.0], 12.5, 600, 0, 1.0);
                    let r = [cx - 54.0, 103.0, 108.0, 17.0];
                    match (t, below) {
                        (Some(t), Some(s)) if t >= 75.0 => self.g.text(&s, self.at(r), 12.0, 600, 0, c(t >= 88.0, true), self.a),
                        (_, s) => self.text(s.as_deref().unwrap_or(d.t("teplota –", "temp –")), r, 12.0, 500, 0, 0.7),
                    }
                }
                for (x, up, v) in [(w / 2.0 - 92.0, false, l.down), (w / 2.0 + 20.0, true, l.up)] {
                    let (s, c) = (if up { -1.0 } else { 1.0 }, 141.0);
                    self.fill([x - 0.8, c - 5.0, 1.6, 9.0], 0.8, self.ink(), 0.75);
                    self.poly(&[(x - 3.8, c + 0.8 * s), (x + 3.8, c + 0.8 * s), (x, c + 5.4 * s)], 0.0, 0.75);
                    let (n, u) = if v >= 1e6 { (d.num(v / 1e6), "MB/s") } else { (format!("{:.0}", v / 1e3), "kB/s") };
                    self.text(&format!("{n} {u}"), [x + 9.0, c - 10.0, 90.0, 20.0], 12.0, 600, -1, 0.85);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_battery_is_told_once() {
        let mut d = Model { sk: true, time: String::new(), date: String::new(), battery: None, headset: None, offer: 0, leave: None, shot: None, note: String::new(), mic: vec![], mic_muted: false, voice: 0.0, tip: false, tip_w: 0.0, roll: 0.0, sharing: false, vpn: vec![], vpn_time: vec![], vpn_turn: 0.0, vpn_tip: false, vpn_tip_w: 0.0, devices: vec![], shelf: Shelf::default(), volume: 0.0, muted: false, media: None, art: None, bars: [0.0; 5], timer: None, glass: true, stopwatch: None, load: Default::default(), alarms: vec![], setting: (7, 0), ring: String::new() };
        (d.headset, d.mic) = (Some((85, true)), vec!["Discord".into()]);
        assert!(side(Mode::Compact, &d));
        assert!(!side(Mode::Headset, &d));
        assert!(side(Mode::Track, &d));
    }

    #[test]
    fn a_planned_restart_fits_beside_the_shared_screen() {
        let mut d = Model { sk: true, time: String::new(), date: String::new(), battery: None, headset: None, offer: 0, leave: None, shot: None, note: String::new(), mic: vec![], mic_muted: false, voice: 0.0, tip: false, tip_w: 0.0, roll: 0.0, sharing: false, vpn: vec![], vpn_time: vec![], vpn_turn: 0.0, vpn_tip: false, vpn_tip_w: 0.0, devices: vec![], shelf: Shelf::default(), volume: 0.0, muted: false, media: None, art: None, bars: [0.0; 5], timer: None, glass: true, stopwatch: None, load: Default::default(), alarms: vec![], setting: (7, 0), ring: String::new() };
        assert!(!on_leave(Mode::Compact, &d, 10.0));
        let bare = size(Mode::Compact, &d).0;
        d.sharing = true;
        let share = size(Mode::Compact, &d).0 - bare;
        for (left, kind) in [(872.0, 1), (7200.0, 1), (30.0, 2), (3600.0, 3)] {
            d.leave = Some((left, kind));
            assert!(!on_leave(Mode::Compact, &d, share - 1.0) && on_leave(Mode::Compact, &d, share + 1.0));
            assert!(!on_leave(Mode::Compact, &d, size(Mode::Compact, &d).0 - 20.0) && !on_leave(Mode::Main, &d, share + 1.0));
        }
        for sk in [true, false] {
            d.sk = sk;
            let b = buttons(Mode::Leave, &d);
            assert_eq!(b.len(), 3);
            assert!(b.windows(2).all(|p| p[0].1[0] + p[0].1[2] <= p[1].1[0]) && b[0].1[0] > 150.0);
        }
    }

    #[test]
    fn buttons_of_a_screenshot_stay_apart() {
        for (sk, send) in [(true, true), (true, false), (false, true), (false, false)] {
            let mut d = Model { sk, time: String::new(), date: String::new(), battery: None, headset: Some((50, false)), offer: 0, leave: None, shot: None, note: String::new(), mic: vec![], mic_muted: false, voice: 0.0, tip: false, tip_w: 0.0, roll: 0.0, sharing: false, vpn: vec!["a".into()], vpn_time: vec![], vpn_turn: 0.0, vpn_tip: false, vpn_tip_w: 0.0, devices: vec![], shelf: Shelf::default(), volume: 0.0, muted: false, media: None, art: None, bars: [0.0; 5], timer: None, glass: true, stopwatch: None, load: Default::default(), alarms: vec![], setting: (7, 0), ring: String::new() };
            d.shot = Some(Shot { path: "a".into(), size: String::new(), px: (400, 20, vec![]), bmp: None, send });
            let (w, h, _) = size(Mode::Shot, &d);
            let all = buttons(Mode::Shot, &d);
            assert_eq!(all.iter().any(|b| b.0 == Action::ShotSend), send);
            assert!(!side(Mode::Shot, &d) && !left(Mode::Shot, &d));
            for (n, (a, r)) in all.iter().enumerate() {
                assert!(r[0] >= 8.0 && r[1] >= 8.0 && r[0] + r[2] <= w - 8.0 && r[1] + r[3] <= h - 8.0, "{a:?}");
                assert!(all[..n].iter().all(|(_, q)| r[0] >= q[0] + q[2] || q[0] >= r[0] + r[2] || r[1] >= q[1] + q[3] || q[1] >= r[1] + r[3]), "{a:?}");
            }
            let r = picture_rect(d.shot.as_ref().unwrap());
            assert!(r[2] <= PICTURE[2] && r[3] == 6.0);
        }
    }

    #[test]
    fn parts_follow_the_pointer() {
        let d = Model { sk: true, time: String::new(), date: String::new(), battery: None, headset: None, offer: 0, leave: None, shot: None, note: String::new(), mic: vec![], mic_muted: false, voice: 0.0, tip: false, tip_w: 0.0, roll: 0.0, sharing: false, vpn: vec![], vpn_time: vec![], vpn_turn: 0.0, vpn_tip: false, vpn_tip_w: 0.0, devices: vec![], shelf: Shelf::default(), volume: 0.0, muted: false, media: None, art: None, bars: [0.0; 5], timer: None, glass: true, stopwatch: None, load: Default::default(), alarms: vec![], setting: (7, 0), ring: String::new() };
        let (w, h, _) = size(Mode::Pick, &d);
        let at = |x: f32, y: f32| part_at(&d, (x, y));
        assert_eq!([at(-200.0, 9.0), at(10.0, 9.0), at(w / 2.0, h), at(w + 300.0, 9.0)], [Some(0), Some(0), Some(1), Some(2)]);
        assert_eq!(at(w / 2.0, h + 61.0), None);
        assert!(on_dots(Mode::Main, &d, (size(Mode::Main, &d).0 / 2.0, 9.0)));
        assert!(!on_dots(Mode::Compact, &d, (46.0, 9.0)));
    }
}
