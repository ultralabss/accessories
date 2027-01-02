//! What the island shows: sizes, drawing and clickable areas for every state.
use crate::{
    gfx::Gfx,
    icons::*,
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
/// And while it is recorded.
pub const FILM: [f32; 3] = [0.82, 0.06, 0.10];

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
    /// A notification of Windows.
    Toast,
    Ring,
    /// A mode of silence was turned on or off.
    Focus,
    /// What goes on, in small: music, a call, connected devices.
    Main,
    /// Who is in the call and who speaks.
    Call,
    /// The player with the words of the song.
    Music,
    System,
    Files,
    /// Timer, stopwatch and alarms; opened by the clock button of the overview.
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
    /// The song and its words over the whole screen.
    Whole,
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
    /// The same from a line of the overview.
    Open(Mode),
    CallMute,
    CallDeaf,
    CallLeave,
    /// Lets Discord ask whether we may see the call, or opens the settings.
    CallSetup,
    FocusOff,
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
    ToastOpen,
    Dismiss,
    /// The small picture, which can be dragged away, and what else to do with it.
    ShotPicture,
    ShotEdit,
    ShotText,
    ShotPin,
    ShotSend,
    /// The same for a recorded video.
    ShotOpen,
    ShotFolder,
    RecPause,
    RecStop,
}

/// A notification, its text cut into lines.
pub struct Toast {
    pub app: String,
    pub title: String,
    pub body: Vec<String>,
    pub icon: Face,
    /// The pointer is over it, which shows the whole text.
    pub open: bool,
    /// The screen is shared, so it only says who it is from.
    pub private: bool,
}
impl Toast {
    /// So many lines at first, and under the pointer.
    const LINES: (usize, usize) = (2, 7);
    const BODY: (f32, f32) = (62.0, TOAST - 62.0 - 18.0);

    pub fn new(g: &Gfx, n: &crate::notify::Note, bmp: Option<ID2D1Bitmap1>, private: bool, sk: bool) -> Toast {
        let (title, text) = match private {
            true => (n.app.clone(), if sk { "Nové oznámenie" } else { "New notification" }.to_string()),
            false => (n.title.clone(), n.body.clone()),
        };
        let mut body = vec![];
        let mut line = String::new();
        for word in text.split(' ').filter(|w| !w.is_empty()) {
            let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && body.len() + 1 < Self::LINES.1 && g.text_width(&longer, 12.5, 400) > Self::BODY.1 {
                body.push(std::mem::replace(&mut line, word.into()));
            } else {
                line = longer;
            }
        }
        body.extend(Some(line).filter(|l| !l.is_empty()));
        Toast { app: n.app.clone(), title, body, icon: Face { id: n.app.clone(), name: n.app.clone(), bmp, ..Default::default() }, open: false, private }
    }
    fn lines(&self) -> usize {
        self.body.len().min(if self.open { Self::LINES.1 } else { Self::LINES.0 })
    }
}
const TOAST: f32 = 360.0;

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
    /// It is a video.
    pub film: bool,
}
/// The screen is being recorded.
#[derive(Clone, Copy, PartialEq)]
pub struct Rec {
    pub secs: f32,
    /// 1 it runs, 2 it is paused, 3 it is being saved.
    pub state: u8,
}


/// Somebody in the call.
#[derive(Default)]
pub struct Face {
    pub id: String,
    pub name: String,
    pub avatar: String,
    pub bmp: Option<ID2D1Bitmap1>,
    pub speaks: bool,
    /// Follows `speaks` smoothly.
    pub glow: f32,
    pub mute: bool,
    pub deaf: bool,
    pub me: bool,
}
#[derive(Default)]
pub struct Call {
    pub name: String,
    pub secs: f32,
    pub people: Vec<Face>,
    pub mute: bool,
    pub deaf: bool,
    /// Discord lets us see it; otherwise we only know that it uses the microphone.
    pub known: bool,
    /// Discord can be asked; otherwise something is to be set first.
    pub ask: bool,
    /// The question is on the screen, in Discord.
    pub waiting: bool,
}
/// A mode of silence, such as work or sleep.
#[derive(Clone, Default)]
pub struct Focus {
    /// Stays the same when it is only renamed.
    pub id: String,
    pub name: String,
    pub icon: &'static str,
    pub color: [f32; 3],
}

#[derive(Default)]
pub struct Model {
    pub sk: bool,
    pub time: String,
    /// Day, short month and year.
    pub date: [String; 3],
    /// Hours, minutes and seconds.
    pub hms: [u8; 3],
    pub battery: Option<(u8, bool)>,
    /// Battery of the headphones.
    pub headset: Option<(u8, bool)>,
    /// How many things were open before the restart.
    pub offer: usize,
    /// Seconds until the computer restarts (1), shuts down (2) or sleeps (3), and which of them.
    pub leave: Option<(f32, u8)>,
    pub shot: Option<Shot>,
    pub rec: Option<Rec>,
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
    /// How far the lines of the overview have moved.
    pub roll: f32,
    /// The screen is shared.
    pub sharing: bool,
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
    pub toast: Option<Toast>,
    pub call: Option<Call>,
    /// The words sung before, now and next, and how far the change to them has come.
    pub words: Option<[String; 3]>,
    pub word_turn: f32,
    /// The mode that is on, and the one that has just been turned on or off.
    pub focus: Option<Focus>,
    pub focus_news: Option<(Focus, bool)>,
    /// Joined to the edge of the screen, where the small islands are a part of it.
    pub attached: bool,
    /// The other pages float beside the open one.
    pub bubbles: bool,
    /// Alt is held: the place of the pointer chooses the page.
    pub zones: bool,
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

/// Width of most pages.
const WIDE: f32 = 380.0;
/// Distance of the icons of the pages.
pub const STEP: f32 = 28.0;
/// Width of all zones together while Alt is held, the same on every page. Clear of the round
/// corners of the narrowest one.
pub const ZONES: f32 = WIDE - 56.0;

/// Whether something stands beside the icons of the pages.
fn marked(m: Mode, d: &Model) -> bool {
    d.leave.is_some() || d.rec.is_some() || m != Mode::Main && (d.sharing || mic_on(d) && !on_call(m, d))
}
fn on_call(m: Mode, d: &Model) -> bool {
    m == Mode::Call && d.call.is_some()
}
/// Whether the icons of the pages are above the content.
pub fn icon_row(d: &Model) -> bool {
    !d.bubbles || d.zones
}
/// Room above the content of a page.
fn head(m: Mode, d: &Model) -> f32 {
    if icon_row(d) || marked(m, d) { 18.0 } else { 4.0 }
}

/// One line of the overview, without the music, which has its own place.
enum Cell<'a> {
    Call,
    Timer,
    Watch,
    Share,
    Mic,
    Focus,
    /// Name, level, whether it charges, and what it is.
    Battery(&'a str, u8, bool, Kind),
}
/// Height of the heading of the overview and of its lines, with and without the space between.
const HEADING: f32 = 64.0;
const CELL: f32 = 32.0;
const NEXT: f32 = 38.0;
/// So many lines are seen at once; the wheel shows the others.
const LINES: usize = 4;

/// Whether the microphone has something to say: programs use it or it is muted.
pub fn mic_on(d: &Model) -> bool {
    d.mic_muted || !d.mic.is_empty()
}
fn cells(d: &Model) -> Vec<Cell<'_>> {
    let mut v = vec![];
    if d.call.as_ref().is_some_and(|c| c.known) {
        v.push(Cell::Call);
    }
    if d.timer.is_some() {
        v.push(Cell::Timer);
    }
    if d.stopwatch.is_some() {
        v.push(Cell::Watch);
    }
    if d.sharing {
        v.push(Cell::Share);
    }
    if mic_on(d) {
        v.push(Cell::Mic);
    }
    if d.focus.is_some() {
        v.push(Cell::Focus);
    }
    v.extend(d.devices.iter().map(|b| Cell::Battery(short(&b.name), b.level.0, b.level.1, b.kind)));
    if let Some((p, c)) = d.battery {
        v.push(Cell::Battery(d.t("Počítač", "Computer"), p, c, Kind::Computer));
    }
    v
}
/// Where the lines below the music begin, and how many of them are seen.
fn list_top(d: &Model) -> f32 {
    HEADING + if d.media.is_some() { NEXT } else { 0.0 }
}
fn list_rows(d: &Model) -> usize {
    LINES - d.media.is_some() as usize
}
/// Place of the n-th of them, two in a row; the last one may take the whole row.
fn cell(d: &Model, n: usize, all: usize) -> [f32; 4] {
    let w = (WIDE - 28.0 - 6.0) / 2.0;
    let y = list_top(d) + NEXT * ((n / 2) as f32 - d.roll);
    [14.0 + (w + 6.0) * (n % 2) as f32, y, if n + 1 == all && n % 2 == 0 { WIDE - 28.0 } else { w }, CELL]
}
/// How much of it is seen; it fades while it leaves the list.
fn cell_seen(d: &Model, n: usize) -> f32 {
    let at = (n / 2) as f32 - d.roll;
    (at + 1.0).min(list_rows(d) as f32 - at).clamp(0.0, 1.0)
}
fn cell_action(c: &Cell) -> Option<Action> {
    match c {
        Cell::Call => Some(Action::Open(Mode::Call)),
        Cell::Timer | Cell::Watch => Some(Action::Open(Mode::Clock)),
        Cell::Mic => Some(Action::Mute),
        Cell::Focus => Some(Action::FocusOff),
        Cell::Share | Cell::Battery(..) => None,
    }
}
/// How far these lines can move.
pub fn roll_max(d: &Model) -> f32 {
    cells(d).len().div_ceil(2).saturating_sub(list_rows(d)) as f32
}
/// Whether the pointer is over them.
pub fn on_list(m: Mode, d: &Model, (_, y): (f32, f32)) -> bool {
    m == Mode::Main && y > head(m, d) + HEADING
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
        Mode::Compact => (strip(d).iter().sum(), 32.0, 16.0),
        Mode::Track => (300.0, 56.0, 28.0),
        Mode::Volume => (264.0, 40.0, 20.0),
        Mode::Power => (250.0, 40.0, 20.0),
        Mode::Headset => (264.0, 40.0, 20.0),
        Mode::Leave => (if d.sk { 352.0 } else { 366.0 }, 52.0, 26.0),
        Mode::Offer => (if d.sk { 304.0 } else { 312.0 }, 52.0, 26.0),
        Mode::Shot => (shot_buttons(d).last().map_or(300.0, |b| b.1[0] + b.1[2] + 12.0), 92.0, 26.0),
        Mode::Note => (264.0, 48.0, 24.0),
        Mode::Toast => (TOAST, 32.0 + d.toast.as_ref().map_or(0.0, |t| (17.0 * t.lines() as f32).max(17.0)) + 7.0, 26.0),
        Mode::Ring => (250.0, 48.0, 24.0),
        Mode::Focus => (250.0, 40.0, 20.0),
        Mode::Main => {
            let rows = cells(d).len().div_ceil(2).min(list_rows(d));
            // With nothing to say there is room for a quick timer.
            let rows = if rows == 0 && d.media.is_none() { 1 } else { rows };
            (WIDE, head(m, d) + list_top(d) + NEXT * rows as f32 - (NEXT - CELL) + 13.0, 30.0)
        }
        Mode::Call => (WIDE, head(m, d) + if d.call.as_ref().is_some_and(|c| c.known) { 134.0 } else { 88.0 }, 30.0),
        Mode::Music => (WIDE, head(m, d) + if d.words.is_some() { 136.0 } else if d.media.as_ref().is_some_and(|m| m.duration > 1.0) { 88.0 } else { 64.0 }, 30.0),
        Mode::System => (480.0, head(m, d) + 170.0, 34.0),
        Mode::Files => (480.0, head(m, d) + 164.0, 34.0),
        Mode::Clock => (WIDE, head(m, d) + if d.alarms.is_empty() { 206.0 } else { 246.0 }, 34.0),
        Mode::Pick => (536.0 + 28.0 * (pages(d).len() as f32 - 3.0), 104.0, 30.0),
    }
}

/// Parts of the resting island from the left: recording, shared screen, planned restart, call, music or
/// time, and the microphone with the headphones. The last is here only when it is attached.
fn strip(d: &Model) -> [f32; 6] {
    let main = match (d.media.is_some(), d.timer.is_some() || d.stopwatch.is_some(), d.battery.is_some()) {
        // Beside a note only the cover and what moves next to it.
        (true, true, _) if tight(d) => 126.0,
        (true, false, _) if tight(d) => 68.0,
        (true, true, _) => 164.0,
        (true, false, _) => 156.0,
        (false, true, _) => 158.0,
        (_, _, true) => 146.0,
        _ => 92.0,
    };
    let side = if d.attached && (d.headset.is_some() || mic_on(d)) { side_width(d) } else { 0.0 };
    [rec_width(d), share_width(d), leave_width(d), call_width(d), main, side]
}
fn strip_at(d: &Model, part: usize) -> f32 {
    strip(d)[..part].iter().sum()
}
/// Whether the pointer is over the microphone of an attached resting island.
pub fn on_strip_mic(m: Mode, d: &Model, x: f32) -> bool {
    let at = strip_at(d, 5);
    m == Mode::Compact && d.attached && mic_on(d) && (at..at + 34.0).contains(&x)
}
/// So many of the others in the call are shown in the resting island.
const FEW: usize = 3;
/// Others in the call, those who are shown there.
fn others(d: &Model) -> impl Iterator<Item = &Face> {
    d.call.iter().filter(|c| c.known).flat_map(|c| c.people.iter().filter(|p| !p.me))
}
fn call_width(d: &Model) -> f32 {
    if !d.call.as_ref().is_some_and(|c| c.known) {
        return 0.0;
    }
    let n = others(d).count();
    34.0 + match n.min(FEW) {
        0 => 0.0,
        n => 26.0 + 13.0 * (n - 1) as f32,
    } + if n > FEW { 20.0 } else { 0.0 }
}

/// Room for the recording with its two buttons. Beside the shared screen the time is enough.
fn rec_width(d: &Model) -> f32 {
    match d.rec {
        None => 0.0,
        Some(r) if r.state == 3 => 104.0,
        Some(r) => rec_label(d) + if r.secs >= 3600.0 { 17.0 } else { 0.0 } + 140.0,
    }
}
fn rec_label(d: &Model) -> f32 {
    if d.sharing { 0.0 } else if d.sk { 74.0 } else { 66.0 }
}
/// Whether the pointer is over the recording, which opens nothing so that its buttons can be reached.
pub fn on_rec(m: Mode, d: &Model, x: f32) -> bool {
    m == Mode::Compact && (0.0..rec_width(d)).contains(&x)
}
/// Room for the note about the shared screen in the resting island.
fn share_width(d: &Model) -> f32 {
    if !d.sharing { 0.0 } else if d.sk { 158.0 } else { 142.0 }
}

/// Room for the planned restart after it. Beside the shared screen its icon and the time are enough.
fn leave_width(d: &Model) -> f32 {
    let Some((left, kind)) = d.leave else { return 0.0 };
    let hours = if left.ceil() >= 3600.0 { 17.0 } else { 0.0 };
    hours + if d.sharing { 80.0 } else { 86.0 + if d.sk { [70.0, 74.0, 74.0] } else { [66.0, 82.0, 58.0] }[(kind.clamp(1, 3) - 1) as usize] }
}
/// Colour of the glass.
pub fn hue(d: &Model) -> Option<[f32; 3]> {
    match () {
        _ if d.rec.is_some() => Some(FILM),
        _ if d.sharing => Some(PURPLE),
        _ => d.leave.map(|_| AMBER),
    }
}
/// Notes leave less room for the music.
fn tight(d: &Model) -> bool {
    d.sharing || d.rec.is_some() || d.leave.is_some() || d.call.as_ref().is_some_and(|c| c.known)
}
/// The page of the part of the resting island that is pointed at. Only a call makes a choice of it.
pub fn pointed(m: Mode, d: &Model, x: f32) -> Option<Mode> {
    if m != Mode::Compact || call_width(d) == 0.0 {
        return None;
    }
    let in_part = |p: usize| (strip_at(d, p)..strip_at(d, p + 1)).contains(&x);
    match () {
        _ if in_part(3) => Some(Mode::Call),
        _ if in_part(4) => Some(if d.media.is_some() { Mode::Music } else { Mode::Main }),
        _ => None,
    }
}
/// Whether the pointer is over the planned restart in the resting island.
pub fn on_leave(m: Mode, d: &Model, x: f32) -> bool {
    m == Mode::Compact && d.leave.is_some() && (strip_at(d, 2)..strip_at(d, 3)).contains(&x)
}
fn leave_name(d: &Model) -> &str {
    match d.leave {
        Some((_, 2)) => d.t("Vypnutie za", "Shutdown in"),
        Some((_, 3)) => d.t("Spánok za", "Sleep in"),
        _ => d.t("Reštart za", "Restart in"),
    }
}
/// Where the marks beside the icons of the pages begin.
fn mark_at(d: &Model) -> f32 {
    if icon_row(d) { STEP * pages(d).len() as f32 / 2.0 + 14.0 } else { 16.0 }
}
fn leave_mark(m: Mode, d: &Model) -> f32 {
    mark_at(d) + if m != Mode::Main && mic_on(d) && !on_call(m, d) { 24.0 } else { 0.0 }
}

/// Room for the charging mark beside the headphones.
const BOLT: f32 = 10.0;

/// Size of the small island with the microphone and the battery of the headphones.
pub fn side_size(d: &Model) -> (f32, f32) {
    if d.tip && mic_on(d) {
        return (d.tip_w, list_height(&d.mic) + ROW);
    }
    (side_width(d), SIDE_H)
}
fn side_width(d: &Model) -> f32 {
    let headset = d.headset.map(|h| 56.5 + 7.4 * h.0.to_string().len() as f32 + if h.1 { BOLT } else { 0.0 });
    match (!mic_on(d), headset) {
        (true, h) => h.unwrap_or(71.3),
        (false, Some(h)) => h + 21.0,
        (false, None) => 36.0,
    }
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
    let film = [(Action::ShotOpen, if d.sk { 76.0 } else { 58.0 }), (Action::ShotFolder, if d.sk { 84.0 } else { 66.0 }), (Action::ShotSend, 66.0)];
    let picture = [(Action::ShotEdit, if d.sk { 76.0 } else { 54.0 }), (Action::ShotText, 56.0), (Action::ShotPin, if d.sk { 76.0 } else { 50.0 }), (Action::ShotSend, 66.0)];
    for &(a, w) in if d.shot.as_ref().is_some_and(|s| s.film) { &film[..] } else { &picture } {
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
    !d.attached && !expanded(m) && m != Mode::Headset && !aside(m) && (d.headset.is_some() || mic_on(d))
}

/// Artwork place inside a state, so that it can glide from one to another.
pub fn art_rect(m: Mode, d: &Model) -> Option<[f32; 4]> {
    d.media.as_ref()?;
    match m {
        Mode::Compact => Some([strip_at(d, 4) + 6.0, 6.0, 20.0, 6.0]),
        Mode::Track => Some([9.0, 9.0, 38.0, 12.0]),
        Mode::Main => Some([18.0, head(m, d) + HEADING + 4.0, 24.0, 7.0]),
        Mode::Music => Some([18.0, head(m, d) + 6.0, 44.0, 12.0]),
        _ => None,
    }
}

/// Pages of the expanded island, left to right.
pub fn pages(d: &Model) -> Vec<Mode> {
    let mut v = vec![Mode::Main];
    if d.call.is_some() {
        v.push(Mode::Call);
    }
    if d.media.is_some() {
        v.push(Mode::Music);
    }
    v.extend([Mode::System, Mode::Files]);
    v
}
/// The most pages there can be, and a fixed place of each among them.
pub const MOST: usize = 5;
pub fn place_of(m: Mode) -> usize {
    match m {
        Mode::Call => 1,
        Mode::Music => 2,
        Mode::System => 3,
        Mode::Files => 4,
        _ => 0,
    }
}
/// The page whose icon is lit in a state; timers belong to the overview.
pub fn page_of(m: Mode) -> Mode {
    if m == Mode::Clock { Mode::Main } else { m }
}
pub fn icon_of(m: Mode) -> &'static str {
    match m {
        Mode::Call => PHONE,
        Mode::Music => MUSIC,
        Mode::System => GAUGE,
        Mode::Files => FOLDER,
        _ => OVERVIEW,
    }
}

/// Whether this state is an expanded one.
pub fn expanded(m: Mode) -> bool {
    matches!(m, Mode::Main | Mode::Call | Mode::Music | Mode::System | Mode::Files | Mode::Clock | Mode::Pick)
}

/// Size of a page that floats beside the open one.
pub const ORB: f32 = 40.0;
/// Centres of those, from the middle of the top of the open one.
pub fn orbs(m: Mode, d: &Model) -> Vec<(Mode, (f32, f32))> {
    if !expanded(m) || m == Mode::Pick || icon_row(d) {
        return vec![];
    }
    let all = pages(d);
    let open = all.iter().position(|p| *p == page_of(m)).unwrap_or(0);
    let edge = size(m, d).0 / 2.0 + if d.attached { 24.0 } else { 10.0 } + ORB / 2.0;
    // Clear of the edge of the screen, or they would grow together with it.
    let down = ORB / 2.0 + if d.attached { 11.0 } else { 2.0 };
    let spot = |k: usize, side: f32| (side * (edge + (k / 2) as f32 * (ORB + 8.0)), down + (k % 2) as f32 * (ORB + 8.0));
    let before = all[..open].iter().rev().enumerate().map(|(k, p)| (*p, spot(k, -1.0)));
    before.chain(all[open + 1..].iter().enumerate().map(|(k, p)| (*p, spot(k, 1.0)))).collect()
}

/// Whether a point of the expanded island lies on the icons of its pages.
pub fn on_dots(m: Mode, d: &Model, (x, y): (f32, f32)) -> bool {
    expanded(m) && m != Mode::Pick && icon_row(d) && !d.zones && (x - size(m, d).0 / 2.0).abs() < STEP * pages(d).len() as f32 / 2.0 && (0.0..22.0).contains(&y)
}
/// The page whose zone a point belongs to, counted from the middle of the island.
pub fn zone_at(d: &Model, x: f32) -> Mode {
    let all = pages(d);
    let n = all.len() as f32;
    all[((x / ZONES + 0.5) * n).clamp(0.0, n - 1.0) as usize]
}

/// The part of the split island under the pointer; none once it is far above or below.
pub fn part_at(d: &Model, (x, y): (f32, f32)) -> Option<usize> {
    let (w, h, _) = size(Mode::Pick, d);
    let n = pages(d).len() as f32;
    (-40.0..h + 60.0).contains(&y).then(|| (x / w * n).clamp(0.0, n - 1.0) as usize)
}

/// Every clickable area of a state.
pub fn buttons(m: Mode, d: &Model) -> Vec<(Action, [f32; 4])> {
    let mut v = inner_buttons(m, d);
    if expanded(m) && m != Mode::Pick {
        let (top, w) = (head(m, d), size(m, d).0);
        v.iter_mut().for_each(|b| b.1[1] += top);
        if icon_row(d) {
            let all = pages(d);
            let step = if d.zones { ZONES / all.len() as f32 } else { STEP };
            for (i, p) in all.iter().enumerate() {
                v.push((Action::Page(*p), [w / 2.0 + step * (i as f32 - all.len() as f32 / 2.0), 0.0, step, 22.0]));
            }
        }
        for (p, (x, y)) in orbs(m, d) {
            v.push((Action::Page(p), [w / 2.0 + x - ORB / 2.0, y - ORB / 2.0, ORB, ORB]));
        }
        if d.leave.is_some() && !d.zones {
            v.push((Action::LeaveOpen, [w / 2.0 + leave_mark(m, d) - 10.0, 0.0, 76.0, 22.0]));
        }
        if mic_on(d) && m != Mode::Main && !on_call(m, d) && !d.zones {
            v.push((Action::Mute, [w / 2.0 + mark_at(d) - 11.0, 0.0, 22.0, 22.0]));
        }
    }
    v
}

/// The bar of the song: where it begins and how long it is.
pub const SEEK: (f32, f32) = (58.0, 264.0);

const TILE: f32 = 88.0;

/// Place of the n-th visible file.
fn tile(n: usize) -> [f32; 4] {
    [20.0 + TILE * n as f32, 38.0, TILE, 112.0]
}

fn inner_buttons(m: Mode, d: &Model) -> Vec<(Action, [f32; 4])> {
    let mut v = vec![];
    match m {
        Mode::Main => {
            v.push((Action::Page(Mode::Clock), [WIDE - 48.0, 15.0, 32.0, 32.0]));
            if d.media.is_some() {
                v.push((Action::Toggle, [WIDE - 47.0, HEADING, CELL, CELL]));
                v.push((Action::Open(Mode::Music), [14.0, HEADING, WIDE - 28.0, CELL]));
            }
            let all = cells(d);
            if all.is_empty() && d.media.is_none() {
                let w = (WIDE - 28.0 - 12.0) / 3.0;
                v.extend([5, 15, 25].into_iter().enumerate().map(|(i, n)| (Action::Timer(n), [14.0 + (w + 6.0) * i as f32, HEADING, w, CELL])));
            }
            for (n, c) in all.iter().enumerate().filter(|(n, _)| cell_seen(d, *n) > 0.5) {
                v.extend(cell_action(c).map(|a| (a, cell(d, n, all.len()))));
            }
        }
        Mode::Music => {
            v.push((Action::Prev, [232.0, 12.0, 32.0, 32.0]));
            v.push((Action::Toggle, [266.0, 10.0, 36.0, 36.0]));
            v.push((Action::Next, [304.0, 12.0, 32.0, 32.0]));
            v.push((Action::Whole, [338.0, 14.0, 28.0, 28.0]));
            if d.media.as_ref().is_some_and(|m| m.duration > 1.0) {
                v.push((Action::Seek, [SEEK.0 - 2.0, 57.0, SEEK.1 + 4.0, 18.0]));
            }
        }
        Mode::Call => match &d.call {
            Some(c) if c.known => {
                for (i, a) in [Action::CallMute, Action::CallDeaf, Action::CallLeave].into_iter().enumerate() {
                    v.push((a, [246.0 + 41.0 * i as f32, 6.0, 36.0, 36.0]));
                }
            }
            Some(c) => {
                v.push((Action::Mute, [328.0, 6.0, 36.0, 36.0]));
                if !c.waiting {
                    v.push((Action::CallSetup, [WIDE - 16.0 - 92.0, 48.0, 92.0, 28.0]));
                }
            }
            None => {}
        },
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
        Mode::Compact if d.rec.is_some_and(|r| r.state != 3) => {
            let end = rec_width(d);
            v.push((Action::RecPause, [end - 62.0, 4.0, 24.0, 24.0]));
            v.push((Action::RecStop, [end - 33.0, 4.0, 24.0, 24.0]));
        }
        Mode::Toast => {
            v.push((Action::Dismiss, [TOAST - 36.0, 2.0, 28.0, 28.0]));
            v.push((Action::ToastOpen, [0.0, 0.0, TOAST, size(m, d).1]));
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

/// Colours for those who have no picture.
const TINTS: [[f32; 3]; 6] = [[0.35, 0.40, 0.95], [0.16, 0.62, 0.45], [0.88, 0.45, 0.14], [0.82, 0.27, 0.52], [0.55, 0.32, 0.86], [0.12, 0.55, 0.78]];

pub fn clock(s: f32) -> String {
    let s = s.max(0.0) as u32;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// Leaves out the maker, so that the model fits.
fn short(name: &str) -> &str {
    ["Razer ", "SteelSeries ", "Logitech ", "HyperX ", "Corsair "].iter().find_map(|m| name.strip_prefix(m)).unwrap_or(name)
}

/// So many people fit on the page of the call.
const SEATS: usize = 6;
fn call_name(d: &Model) -> &str {
    d.call.as_ref().map(|c| c.name.as_str()).filter(|n| !n.is_empty()).unwrap_or(d.t("Hovor v Discorde", "Discord call"))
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
    /// The red light of a camera; it blinks while it runs.
    fn recording(&self, (x, y): (f32, f32), r: Rec) {
        let a = if r.state == 1 && r.secs as u32 % 2 == 1 { 0.55 } else { 1.0 };
        self.fill([x - 5.0, y - 5.0, 10.0, 10.0], 5.0, self.ink(), a);
    }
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
            self.list(w, tip, tip_title(d), &d.mic);
            let p = Pen { a: self.a * ((tip - 0.4) / 0.6).max(0.0), ..*self };
            p.text(tip_hint(d), [35.0, SIDE_H - 3.0 + ROW * d.mic.len().min(ROWS) as f32, w - 46.0, ROW], 11.5, 500, -1, 0.6);
        }
    }

    fn list(&self, w: f32, tip: f32, title: &str, all: &[String]) {
        let p = Pen { a: self.a * ((tip - 0.4) / 0.6).max(0.0), ..*self };
        if p.a > 0.0 {
            p.text(title, [35.0, 0.0, w - 46.0, SIDE_H], 11.5, 500, -1, 0.7);
            for (i, n) in all.iter().take(ROWS).enumerate() {
                p.text(n, [35.0, SIDE_H - 3.0 + ROW * i as f32, w - 46.0, ROW], 12.5, 600, -1, 1.0);
            }
        }
    }

    /// What a page shows beside the icons of all pages.
    pub fn marks(&self, m: Mode, d: &Model) {
        let at = mark_at(d);
        if let Some((left, kind)) = d.leave {
            let x = leave_mark(m, d);
            self.leaving((x, 12.0), kind);
            self.text(&clock(left.ceil()), [x + 12.0, 2.0, 60.0, 20.0], 12.0, 600, -1, 1.0);
        }
        if let Some(r) = d.rec {
            // In the corner, apart from the pages.
            let x = 30.0 - size(m, d).0 / 2.0;
            self.recording((x, 13.0), r);
            self.text(&clock(r.secs), [x + 11.0, 3.0, 60.0, 20.0], 12.0, 600, -1, 1.0);
        }
        if m == Mode::Main {
            return;
        }
        if mic_on(d) && !on_call(m, d) {
            self.mic((at, 12.0), d.voice, d.mic_muted);
        }
        if d.sharing {
            self.screen((-at, 12.0));
        }
    }

    fn icon(&self, path: &'static str, c: (f32, f32), size: f32, weight: f32, full: bool, rgb: [f32; 3], a: f32) {
        self.g.icon(path, (c.0 + self.x, c.1 + self.y), size, weight, full, rgb, a * self.a);
    }

    /// Somebody in the call, with a green ring while they speak.
    /// The icon of a program, or its first letter.
    fn badge(&self, q: [f32; 4], f: &Face) {
        match &f.bmp {
            Some(b) => self.g.image(b, self.at(q), 0.0, self.a),
            None => {
                let n = f.id.bytes().fold(0usize, |n, b| n.wrapping_mul(31).wrapping_add(b as usize));
                self.fill(q, 9.0, TINTS[n % TINTS.len()], 1.0);
                let first: String = f.name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().collect();
                self.g.text(&first, self.at(q), 17.0, 600, 0, [1.0; 3], self.a);
            }
        }
    }
    fn face(&self, c: (f32, f32), r: f32, f: &Face) {
        let q = [c.0 - r, c.1 - r, 2.0 * r, 2.0 * r];
        match &f.bmp {
            Some(b) => self.g.image(b, self.at(q), r, self.a),
            None => {
                let n = f.id.bytes().fold(0usize, |n, b| n.wrapping_mul(31).wrapping_add(b as usize));
                self.fill(q, r, TINTS[n % TINTS.len()], 1.0);
                let first: String = f.name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().collect();
                self.g.text(&first, self.at(q), r * 0.95, 600, 0, [1.0; 3], self.a);
            }
        }
        let line = (r * 0.11).max(1.6);
        self.arc(c, r + line * 1.1, 0.0, 1.0, line, self.accent(GREEN), f.glow);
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

    /// The overview: the time, the music and a line for everything else that goes on.
    fn overview(&self, d: &Model, hot: Option<Action>) {
        let [day, month, year] = &d.date;
        self.text(day, [20.0, 2.0, 100.0, 25.0], 20.0, 650, -1, 1.0);
        self.text(month, [20.0, 26.0, 100.0, 16.0], 13.0, 600, -1, 0.85);
        self.text(year, [20.0, 41.0, 100.0, 16.0], 12.0, 500, -1, 0.6);
        self.watch((WIDE / 2.0, 32.0), 25.5, d.hms);
        let back = |p: &Pen, r: [f32; 4], on: bool| p.fill(r, 11.0, p.ink(), if on { 0.17 } else { 0.085 });
        if let Some(m) = &d.media {
            let r = [14.0, HEADING, WIDE - 28.0, CELL];
            back(self, r, hot == Some(Action::Open(Mode::Music)));
            let (x, y) = (50.0, r[1]);
            let room = WIDE - 47.0 - 32.0 - x;
            let w = self.g.text_width(&m.title, 13.0, 600).min(if m.artist.trim().is_empty() { room } else { room * 0.66 });
            self.text(&m.title, [x, y, w + 1.0, CELL], 13.0, 600, -1, 1.0);
            self.text(&m.artist, [x + w + 8.0, y, room - w - 8.0, CELL], 12.0, 400, -1, 0.65);
            self.bars(WIDE - 47.0 - 25.0, y + CELL / 2.0, 12.0, d);
            let b = [WIDE - 47.0, y, CELL, CELL];
            if hot == Some(Action::Toggle) {
                self.fill(b, CELL / 2.0, self.ink(), 0.15);
            }
            self.icon(if m.playing { PAUSE } else { PLAY }, (b[0] + CELL / 2.0, y + CELL / 2.0), 13.0, 0.8, true, self.ink(), 1.0);
        }
        let all = cells(d);
        for (n, v) in all.iter().enumerate() {
            let p = Pen { a: self.a * cell_seen(d, n), ..*self };
            if p.a <= 0.0 {
                continue;
            }
            let r = cell(d, n, all.len());
            back(&p, r, hot.is_some() && hot == cell_action(v));
            let (cx, cy, right) = (r[0] + 18.0, r[1] + CELL / 2.0, r[0] + r[2] - 12.0);
            let x = r[0] + 34.0;
            // A name on the left and what belongs to it on the right, which always fits.
            let both = |p: &Pen, a: &str, b: &str| {
                let w = if b.is_empty() { 0.0 } else { p.g.text_width(b, 12.0, 500) + 1.0 };
                p.text(b, [right - w, r[1], w, CELL], 12.0, 500, 1, 0.7);
                p.text(a, [x, r[1], right - x - if w > 0.0 { w + 8.0 } else { 0.0 }, CELL], 12.5, 600, -1, 1.0);
            };
            match v {
                Cell::Call => {
                    p.icon(PHONE, (cx, cy), 14.0, 0.6, true, p.accent(GREEN), 1.0);
                    let c = d.call.as_ref().unwrap();
                    both(&p, call_name(d), &clock(c.secs));
                }
                Cell::Timer => {
                    let (left, total) = d.timer.unwrap_or_default();
                    let c = p.accent(ORANGE);
                    p.arc((cx, cy), 7.0, 0.0, 1.0, 2.2, c, 0.25);
                    p.arc((cx, cy), 7.0, 0.0, left / total.max(1.0), 2.2, c, 1.0);
                    both(&p, d.t("Časovač", "Timer"), &clock(left.ceil()));
                }
                Cell::Watch => {
                    let (secs, _) = d.stopwatch.unwrap_or_default();
                    p.stopwatch((cx, cy + 1.0), 6.0, secs, 1.0);
                    both(&p, d.t("Stopky", "Stopwatch"), &clock(secs));
                }
                Cell::Share => {
                    p.screen((cx, cy));
                    both(&p, d.t("Zdieľaš obrazovku", "Sharing screen"), "");
                }
                Cell::Mic => {
                    p.mic((cx, cy), d.voice, d.mic_muted);
                    let muted = if d.mic_muted { d.t("Stlmený", "Muted") } else { "" };
                    let room = right - x - if d.mic_muted { p.g.text_width(muted, 12.0, 500) + 9.0 } else { 0.0 };
                    let names = if d.mic.is_empty() { d.t("Mikrofón", "Microphone").into() } else { some(p.g, &d.mic, room) };
                    both(&p, &names, muted);
                }
                Cell::Focus => {
                    let f = d.focus.clone().unwrap_or_default();
                    p.fill([cx - 10.0, cy - 10.0, 20.0, 20.0], 10.0, f.color, 1.0);
                    p.icon(f.icon, (cx, cy), 11.5, 1.3, false, [1.0; 3], 1.0);
                    both(&p, &f.name, if hot == Some(Action::FocusOff) { d.t("Vypnúť", "Turn off") } else { "" });
                }
                Cell::Battery(name, level, charging, kind) => {
                    p.device((cx, cy), *kind);
                    let t = format!("{level} %");
                    let w = p.g.text_width(&t, 12.0, 600) + 1.0;
                    let c = p.level(*level, *charging);
                    p.g.text(&t, p.at([right - w, r[1], w, CELL]), 12.0, 600, 1, c, p.a);
                    if *charging {
                        p.bolt((right - w - 6.0, cy), c);
                    }
                    p.text(name, [x, r[1], right - w - 8.0 - if *charging { BOLT } else { 0.0 } - x, CELL], 12.5, 600, -1, 1.0);
                }
            }
        }
        let max = roll_max(d);
        if max > 0.0 {
            let rows = list_rows(d) as f32;
            let (y, track) = (list_top(d) + 4.0, NEXT * rows - 14.0);
            let share = rows / (rows + max);
            self.fill([WIDE - 8.5, y, 3.0, track], 1.5, self.ink(), 0.10);
            self.fill([WIDE - 8.5, y + track * (1.0 - share) * d.roll / max, 3.0, track * share], 1.5, self.ink(), 0.45);
        }
    }

    /// A small clock with hands.
    fn watch(&self, c: (f32, f32), r: f32, [h, m, s]: [u8; 3]) {
        self.fill([c.0 - r, c.1 - r, 2.0 * r, 2.0 * r], r, self.ink(), 0.10);
        let hand = |turn: f32, from: f32, to: f32, w: f32, col: [f32; 3], a: f32| {
            let (y, x) = (turn * std::f32::consts::TAU).sin_cos();
            // Up is the beginning of the turn.
            let at = |l: f32, side: f32| (self.x + c.0 + y * l + x * side, self.y + c.1 - x * l + y * side);
            self.g.poly(&[at(from, -w / 2.0), at(to, -w / 2.0), at(to, w / 2.0), at(from, w / 2.0)], w * 0.45, col, a * self.a);
        };
        for i in 0..12 {
            let main = i % 3 == 0;
            hand(i as f32 / 12.0, r - if main { 6.0 } else { 4.5 }, r - 2.5, if main { 1.6 } else { 1.1 }, self.ink(), if main { 0.8 } else { 0.38 });
        }
        let minutes = m as f32 + s as f32 / 60.0;
        hand((h % 12) as f32 / 12.0 + minutes / 720.0, 0.0, r * 0.50, 3.0, self.ink(), 1.0);
        hand(minutes / 60.0, 0.0, r * 0.76, 2.2, self.ink(), 1.0);
        let c2 = self.accent(ORANGE);
        hand(s as f32 / 60.0, -5.0, r * 0.82, 1.1, c2, 1.0);
        self.fill([c.0 - 2.2, c.1 - 2.2, 4.4, 4.4], 2.2, c2, 1.0);
    }

    /// The player with smaller controls and two lines of the words.
    fn music(&self, d: &Model, hot: Option<Action>) {
        let Some(m) = &d.media else { return };
        let one = m.artist.trim().is_empty();
        self.text(&m.title, [74.0, if one { 16.0 } else { 7.0 }, 152.0, 22.0], 14.5, 600, -1, 1.0);
        self.text(&m.artist, [74.0, 28.0, 152.0, 18.0], 12.0, 400, -1, 0.68);
        for (i, x) in [(BACK, 248.0), (FORWARD, 320.0)] {
            self.icon(i, (x, 28.0), 15.0, 1.2, true, self.ink(), 1.0);
        }
        self.icon(if m.playing { PAUSE } else { PLAY }, (284.0 + if m.playing { 0.0 } else { 1.0 }, 28.0), 19.0, 0.8, true, self.ink(), 1.0);
        self.icon(EXPAND, (352.0, 28.0), 13.0, 1.5, false, self.ink(), if hot == Some(Action::Whole) { 1.0 } else { 0.7 });
        if m.duration > 1.0 {
            let (now, k) = (m.now(), (m.now() / m.duration) as f32);
            let t = if hot == Some(Action::Seek) { 6.0 } else { 4.0 };
            let (x, w, y) = (SEEK.0, SEEK.1, 66.0);
            self.fill([x, y - t / 2.0, w, t], t / 2.0, self.ink(), 0.20);
            self.fill([x, y - t / 2.0, (w * k.clamp(0.0, 1.0)).max(t), t], t / 2.0, self.ink(), 0.95);
            self.text(&clock(now as f32), [18.0, y - 9.0, 40.0, 18.0], 10.5, 500, -1, 0.7);
            self.text(&format!("-{}", clock((m.duration - now) as f32)), [322.0, y - 9.0, 40.0, 18.0], 10.5, 500, 1, 0.7);
        }
        if let Some([before, now, next]) = &d.words {
            // Every line moves up into the place of the one before it.
            let t = d.word_turn.clamp(0.0, 1.0);
            let w = WIDE - 36.0;
            let note = |s: &str| if s.trim().is_empty() { "♪".to_string() } else { s.to_string() };
            self.text(&note(before), [18.0, 82.0 - 18.0 * t, w, 22.0], 14.0, 650, 0, (1.0 - 2.0 * t).max(0.0));
            self.text(&note(now), [18.0, 82.0 + 20.0 * (1.0 - t), w, 22.0], 14.0, 650, 0, 0.45 + 0.55 * t);
            self.text(next, [18.0, 105.0 + 14.0 * (1.0 - t), w, 18.0], 12.0, 500, 0, 0.5 * t);
        }
    }

    /// A round button with an icon; `on` is red.
    fn round(&self, r: [f32; 4], icon: &'static str, on: bool, hot: bool, full: bool) {
        let rad = r[2] / 2.0;
        if on {
            self.fill(r, rad, RED, if hot { 1.0 } else { 0.86 });
        } else {
            self.fill(r, rad, self.ink(), if hot { 0.24 } else { 0.12 });
        }
        self.icon(icon, (r[0] + rad, r[1] + rad), 16.0, if full { 0.6 } else { 1.6 }, full, if on { [1.0; 3] } else { self.ink() }, 1.0);
    }

    fn call(&self, d: &Model, hot: Option<Action>) {
        let Some(c) = &d.call else { return };
        for (a, r) in inner_buttons(Mode::Call, d) {
            let on = hot == Some(a);
            match a {
                Action::CallMute => self.round(r, if c.mute || c.deaf { MIC_OFF } else { MIC }, c.mute || c.deaf, on, false),
                Action::Mute => self.round(r, if d.mic_muted { MIC_OFF } else { MIC }, d.mic_muted, on, false),
                Action::CallDeaf => self.round(r, if c.deaf { HEADPHONES_OFF } else { HEADPHONES }, c.deaf, on, false),
                Action::CallLeave => self.round(r, PHONE_OFF, true, on, false),
                _ => {
                    self.fill(r, r[3] / 2.0, self.ink(), if on { 0.24 } else { 0.12 });
                    self.text(if c.ask { d.t("Prepojiť", "Connect") } else { d.t("Nastaviť", "Set up") }, r, 12.5, 600, 0, 1.0);
                }
            }
        }
        self.text(call_name(d), [20.0, 5.0, 218.0, 21.0], 14.5, 600, -1, 1.0);
        if !c.known {
            self.text(d.t("Používa mikrofón", "Uses the microphone"), [20.0, 25.0, 218.0, 18.0], 12.0, 400, -1, 0.68);
            self.text(if c.waiting { d.t("Potvrď prepojenie v Discorde", "Confirm the connection in Discord") } else { d.t("Avatary a ovládanie hovoru", "Avatars and controls of the call") }, [20.0, 48.0, 250.0, 28.0], 12.5, 500, -1, 0.85);
            return;
        }
        let n = c.people.len();
        let word = match n {
            1 => d.t("človek", "person"),
            2..=4 => d.t("ľudia", "people"),
            _ => d.t("ľudí", "people"),
        };
        self.text(&format!("{} · {n} {word}", clock(c.secs)), [20.0, 25.0, 218.0, 18.0], 12.0, 400, -1, 0.68);
        // Whoever speaks is seen even among many.
        let fit = if n > SEATS { SEATS - 1 } else { n };
        let mut seen: Vec<&Face> = c.people.iter().take(fit).collect();
        for p in c.people.iter().skip(fit).filter(|p| p.speaks) {
            if let Some(q) = seen.iter_mut().rev().find(|q| !q.speaks) {
                *q = p;
            }
        }
        let (all, step) = (n.min(SEATS) as f32, 58.0);
        let at = |i: usize| WIDE / 2.0 + step * (i as f32 - (all - 1.0) / 2.0);
        for (i, p) in seen.iter().enumerate() {
            let (x, y) = (at(i), 75.0);
            self.face((x, y), 21.0, p);
            if p.mute || p.deaf {
                let (bx, by) = (x + 15.0, y + 15.0);
                self.fill([bx - 8.0, by - 8.0, 16.0, 16.0], 8.0, RED, 1.0);
                self.icon(if p.deaf { HEADPHONES_OFF } else { MIC_OFF }, (bx, by), 10.0, 1.2, false, [1.0; 3], 1.0);
            }
            self.text(&p.name, [x - step / 2.0 + 1.0, 103.0, step - 2.0, 17.0], 11.0, 500, 0, 0.75 + 0.25 * p.glow);
        }
        if n > SEATS {
            let x = at(SEATS - 1);
            self.fill([x - 21.0, 54.0, 42.0, 42.0], 21.0, self.ink(), 0.14);
            self.text(&format!("+{}", n - fit), [x - 21.0, 54.0, 42.0, 42.0], 14.0, 600, 0, 1.0);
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
                Action::Page(Mode::Clock) => self.icon(TIMER, (r[0] + 16.0, r[1] + 16.0), 17.0, 1.5, false, self.ink(), 1.0),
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
            _ if expanded(m) => Pen { y: self.y + head(m, d), ..*self }.content(m, d, hot),
            _ => self.content(m, d, hot),
        }
    }

    /// The icons of the pages, `step` apart around x = 0. They stay in place when the height of the
    /// page changes. `on` says how much each of them is lit, `zones` how far they stand in zones.
    pub fn icons(&self, step: f32, zones: f32, d: &Model, on: &[f32], hot: Option<Action>) {
        let all = pages(d);
        let n = all.len() as f32;
        for (i, (m, on)) in all.iter().zip(on).enumerate() {
            let x = step * (i as f32 - (n - 1.0) / 2.0);
            // In the zones the lit icon alone says which page it is.
            self.fill([x - 12.0, 3.0, 24.0, 18.0], 9.0, self.ink(), 0.16 * on * (1.0 - zones));
            let near = (hot == Some(Action::Page(*m))) as u8 as f32;
            self.icon(icon_of(*m), (x, 12.0), 12.0 + 3.0 * on * zones, 1.35 + 0.3 * on * zones, false, self.ink(), (0.42 + 0.58 * on).max(0.8 * near * (1.0 - zones)));
        }
    }

    /// Icons and names of the pages in the split island, laid out like those icons.
    pub fn parts(&self, step: f32, w: f32, d: &Model, on: &[f32]) {
        let (_, h, r) = size(Mode::Pick, d);
        let all = pages(d);
        for (i, (m, on)) in all.iter().zip(on).enumerate() {
            let x = step * (i as f32 - (all.len() as f32 - 1.0) / 2.0);
            self.fill([x - w / 2.0 + 5.0, 5.0, w - 10.0, h - 10.0], r - 5.0, self.ink(), 0.15 * on);
            self.icon(icon_of(*m), (x, 42.0), 26.0, 2.0, false, self.ink(), 1.0);
            let name = match m {
                Mode::Call => d.t("Hovor", "Call"),
                Mode::Music => d.t("Hudba", "Music"),
                Mode::System => d.t("Výkon", "Load"),
                Mode::Files => d.t("Súbory", "Files"),
                _ => d.t("Prehľad", "Overview"),
            };
            self.text(name, [x - w / 2.0, 68.0, w, 20.0], 13.0, 600, 0, 0.75 + 0.25 * on);
        }
    }

    /// An icon of a page that floats beside the open one.
    pub fn orb(&self, m: Mode, c: (f32, f32), d: &Model, hot: bool) {
        if hot {
            self.fill([c.0 - ORB / 2.0 + 3.0, c.1 - ORB / 2.0 + 3.0, ORB - 6.0, ORB - 6.0], ORB / 2.0 - 3.0, self.ink(), 0.16);
        }
        // Green while somebody is in a call, as it is the one thing that should not be forgotten.
        let col = if m == Mode::Call && d.call.as_ref().is_some_and(|c| c.known) { self.accent(GREEN) } else { self.ink() };
        self.icon(icon_of(m), c, 17.0, 1.6, false, col, 1.0);
    }

    fn content(&self, m: Mode, d: &Model, hot: Option<Action>) {
        let (w, h, _) = size(m, d);
        for (act, r) in inner_buttons(m, d) {
            let on = hot == Some(act);
            match act {
                _ if matches!(m, Mode::Main | Mode::Call) && !matches!(act, Action::Timer(_) | Action::Page(_)) => {}
                Action::Seek | Action::AllFiles | Action::ClearFiles | Action::RemoveFile(_) | Action::ShotPicture | Action::ToastOpen => {}
                Action::File(_) if !on => {}
                Action::File(_) => self.fill(r, 16.0, self.ink(), 0.10),
                Action::Page(_) if !on => {}
                Action::Prev | Action::Next | Action::Toggle | Action::Whole | Action::Shift(..) | Action::Dismiss => {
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
                let line = |x: f32| self.fill([x, 8.0, 1.0, h - 16.0], 0.5, self.ink(), 0.17);
                let [rec, share, leave, call, main, side] = strip(d);
                let mut x = 0.0;
                if let Some(r) = d.rec {
                    self.recording((18.0, h / 2.0), r);
                    if r.state == 3 {
                        self.text(d.t("Ukladá sa", "Saving"), [31.0, 0.0, rec - 36.0, h], 13.0, 600, -1, 1.0);
                    } else {
                        let (label, end) = (rec_label(d), rec - 62.0);
                        if label > 0.0 {
                            self.text(if r.state == 2 { d.t("Pauza", "Paused") } else { d.t("Nahráva sa", "Recording") }, [31.0, 0.0, label, h], 13.0, 600, -1, 1.0);
                        }
                        self.text(&clock(r.secs), [31.0 + label, 0.0, end - 31.0 - label - 7.0, h], 13.0, 600, 1, 1.0);
                        let c = (end + 12.0, h / 2.0);
                        if r.state == 2 {
                            self.poly(&[(c.0 - 3.0, c.1 - 4.6), (c.0 + 4.8, c.1), (c.0 - 3.0, c.1 + 4.6)], 1.0, 1.0);
                        } else {
                            self.fill([c.0 - 4.2, c.1 - 4.5, 3.0, 9.0], 1.0, self.ink(), 1.0);
                            self.fill([c.0 + 1.2, c.1 - 4.5, 3.0, 9.0], 1.0, self.ink(), 1.0);
                        }
                        self.fill([c.0 + 25.0, c.1 - 4.0, 8.0, 8.0], 2.0, self.ink(), 1.0);
                    }
                    x += rec;
                    line(x);
                }
                if d.sharing {
                    self.screen((x + 21.0, h / 2.0));
                    self.text(d.t("Zdieľaš obrazovku", "Sharing screen"), [x + 36.0, 0.0, share - 40.0, h], 13.0, 600, -1, 1.0);
                    x += share;
                    line(x);
                }
                if let Some((left, kind)) = d.leave {
                    self.leaving((x + 20.0, h / 2.0), kind);
                    let t = clock(left.ceil());
                    let s = if d.sharing { t } else { format!("{} {t}", leave_name(d)) };
                    self.text(&s, [x + 34.0, 0.0, leave - 36.0, h], 13.0, 600, -1, 1.0);
                    x += leave;
                    line(x);
                }
                if call > 0.0 {
                    self.icon(PHONE, (x + 18.0, h / 2.0), 13.0, 0.6, true, self.accent(GREEN), 1.0);
                    let n = others(d).count();
                    for (i, p) in others(d).take(FEW).enumerate() {
                        self.face((x + 42.0 + 13.0 * i as f32, h / 2.0), 9.0, p);
                    }
                    if n > FEW {
                        self.text(&format!("+{}", n - FEW), [x + call - 26.0, 0.0, 20.0, h], 11.0, 600, 0, 0.8);
                    }
                    x += call;
                    line(x);
                }
                if side > 0.0 {
                    line(x + main);
                    let mic = mic_on(d);
                    let p = Pen { x: self.x + x + main, ..*self };
                    if mic {
                        p.mic((18.0, h / 2.0), d.voice, d.mic_muted);
                    }
                    p.headset(side - 12.0, h / 2.0, 12.0, d);
                }
                let off = x;
                // The rest is laid out as if it were alone.
                let w = main;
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
                    if s.film {
                        let c = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
                        self.fill([c.0 - 13.0, c.1 - 13.0, 26.0, 26.0], 13.0, [0.0; 3], 0.5);
                        self.g.poly(&[(c.0 - 4.0, c.1 - 6.0), (c.0 + 6.5, c.1), (c.0 - 4.0, c.1 + 6.0)].map(|p| (self.x + p.0, self.y + p.1)), 1.0, [1.0; 3], self.a);
                    }
                    let x = PICTURE[0] + PICTURE[2] + 12.0;
                    self.text(if s.film { d.t("Video je v schránke", "Video copied") } else { d.t("Snímka je v schránke", "Screenshot copied") }, [x + 1.0, 9.0, w - x - 40.0, 19.0], 13.5, 600, -1, 1.0);
                    self.text(&s.size, [x + 1.0, 27.0, w - x - 40.0, 17.0], 12.0, 400, -1, 0.68);
                }
                for (a, r) in shot_buttons(d) {
                    let name = match a {
                        Action::ShotEdit => d.t("Upraviť", "Edit"),
                        Action::ShotText => "Text",
                        Action::ShotOpen => d.t("Otvoriť", "Open"),
                        Action::ShotFolder => d.t("Priečinok", "Folder"),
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
            Mode::Toast => {
                let Some(t) = &d.toast else { return };
                let top = 7.0 + 18.0;
                // In the middle as long as the text is short, then it stays where it was.
                self.badge([14.0, (size(m, d).1.min(73.0) - 34.0) / 2.0, 34.0, 34.0], &t.icon);
                let right = w - 42.0;
                let app = if t.private || t.app == t.title { 0.0 } else { self.g.text_width(&t.app, 11.0, 500).min(96.0) + 2.0 };
                self.text(&t.title, [Toast::BODY.0, 7.0, right - Toast::BODY.0 - app - if app > 0.0 { 8.0 } else { 0.0 }, 18.0], 13.5, 600, -1, 1.0);
                self.text(if app > 0.0 { &t.app } else { "" }, [right - app, 7.0, app, 18.0], 11.0, 500, 1, 0.55);
                let n = t.lines();
                for (i, l) in t.body.iter().take(n).enumerate() {
                    // What does not fit ends in dots.
                    let all = if i + 1 == n { t.body[i..].join(" ") } else { l.clone() };
                    self.text(&all, [Toast::BODY.0, top + 17.0 * i as f32, Toast::BODY.1, 17.0], 12.5, 400, -1, 0.78);
                }
                self.cross((w - 22.0, 16.0), if hot == Some(Action::Dismiss) { 1.0 } else { 0.6 });
            }
            Mode::Ring => {
                let c = self.accent(ORANGE);
                self.arc((28.0, h / 2.0), 8.5, 0.0, 1.0, 2.4, c, 1.0);
                self.fill([26.9, h / 2.0 - 5.0, 2.2, 6.0], 1.1, c, 1.0);
                self.fill([26.9, h / 2.0 - 1.0, 5.4, 2.2], 1.1, c, 1.0);
                self.text(&d.ring, [48.0, 0.0, w - 70.0, h], 14.0, 600, -1, 1.0);
            }
            Mode::Focus => {
                if let Some((f, on)) = &d.focus_news {
                    self.fill([12.0, h / 2.0 - 13.0, 26.0, 26.0], 13.0, if *on { f.color } else { self.ink() }, if *on { 1.0 } else { 0.18 });
                    self.icon(f.icon, (25.0, h / 2.0), 14.0, 1.5, false, if *on { [1.0; 3] } else { self.ink() }, 1.0);
                    let state = if *on { d.t("Zapnuté", "On") } else { d.t("Vypnuté", "Off") };
                    self.text(&f.name, [46.0, 0.0, w - 46.0 - 84.0, h], 13.5, 600, -1, 1.0);
                    self.text(state, [w - 84.0, 0.0, 66.0, h], 13.0, 500, 1, 0.75);
                }
            }
            Mode::Main => {
                self.overview(d, hot);
                self.timer_labels(m, d);
            }
            Mode::Music => self.music(d, hot),
            Mode::Call => self.call(d, hot),
            Mode::Files => {
                let s = &d.shelf;
                if s.items.is_empty() || s.over {
                    let y = if s.items.is_empty() { 12.0 } else { 34.0 };
                    self.g.rrect_line(self.at([13.0, y, w - 26.0, h - head(m, d) - 13.0 - y]), 22.0, 1.4, self.ink(), if s.over { 0.9 } else { 0.28 } * self.a);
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
        let mut d = Model { sk: true, glass: true, ..Default::default() };
        (d.headset, d.mic) = (Some((85, true)), vec!["Discord".into()]);
        assert!(side(Mode::Compact, &d));
        assert!(!side(Mode::Headset, &d));
        assert!(side(Mode::Track, &d));
    }

    #[test]
    fn a_planned_restart_fits_beside_the_shared_screen() {
        let mut d = Model { sk: true, glass: true, ..Default::default() };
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
            let mut d = Model { sk, glass: true, headset: Some((50, false)), ..Default::default() };
            d.shot = Some(Shot { path: "a".into(), size: String::new(), px: (400, 20, vec![]), bmp: None, send, film: !sk });
            let (w, h, _) = size(Mode::Shot, &d);
            let all = buttons(Mode::Shot, &d);
            assert_eq!(all.iter().any(|b| b.0 == Action::ShotSend), send);
            assert!(!side(Mode::Shot, &d));
            for (n, (a, r)) in all.iter().enumerate() {
                assert!(r[0] >= 8.0 && r[1] >= 8.0 && r[0] + r[2] <= w - 8.0 && r[1] + r[3] <= h - 8.0, "{a:?}");
                assert!(all[..n].iter().all(|(_, q)| r[0] >= q[0] + q[2] || q[0] >= r[0] + r[2] || r[1] >= q[1] + q[3] || q[1] >= r[1] + r[3]), "{a:?}");
            }
            let r = picture_rect(d.shot.as_ref().unwrap());
            assert!(r[2] <= PICTURE[2] && r[3] == 6.0);
        }
    }

    fn called(known: bool) -> Option<Call> {
        Some(Call { known, people: ["a", "b"].map(|i| Face { id: i.into(), me: i == "a", ..Default::default() }).into(), ..Default::default() })
    }

    #[test]
    fn what_is_pointed_at_opens() {
        let mut d = Model { media: Some(Default::default()), ..Default::default() };
        assert_eq!(pointed(Mode::Compact, &d, 20.0), None);
        (d.call, d.sharing) = (called(true), true);
        let at = |p: usize| strip_at(&d, p) + 10.0;
        assert_eq!([1, 3, 4].map(|p| pointed(Mode::Compact, &d, at(p))), [None, Some(Mode::Call), Some(Mode::Music)]);
        assert_eq!(pointed(Mode::Track, &d, at(3)), None);
    }

    #[test]
    fn pages_come_with_what_they_show() {
        let mut d = Model::default();
        assert_eq!(pages(&d), [Mode::Main, Mode::System, Mode::Files]);
        d.media = Some(Media::default());
        d.call = called(true);
        assert_eq!(pages(&d), [Mode::Main, Mode::Call, Mode::Music, Mode::System, Mode::Files]);
        assert_eq!([-900.0, -60.0, 0.0, 60.0, 900.0].map(|x| zone_at(&d, x)), [Mode::Main, Mode::Call, Mode::Music, Mode::System, Mode::Files]);
        // The others float on the sides where their icons would be.
        d.bubbles = true;
        let o = orbs(Mode::Call, &d);
        assert!(o.len() == 4 && o[0].0 == Mode::Main && o[0].1 .0 < 0.0 && o[1..].iter().all(|o| o.1 .0 > 0.0));
        assert!(!on_dots(Mode::Call, &d, (190.0, 9.0)));
        d.zones = true;
        assert!(orbs(Mode::Call, &d).is_empty());
    }

    #[test]
    fn buttons_of_the_pages_are_inside_and_apart() {
        let mut d = Model { media: Some(Media { duration: 100.0, ..Default::default() }), call: called(true), mic: vec!["Discord".into()], sharing: true, timer: Some((5.0, 9.0)), battery: Some((50, false)), ..Default::default() };
        for known in [true, false] {
            d.call = called(known);
            for m in [Mode::Main, Mode::Call, Mode::Music, Mode::System, Mode::Files, Mode::Clock] {
                let (w, h, _) = size(m, &d);
                for (a, r) in buttons(m, &d) {
                    assert!(r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= w && r[1] + r[3] <= h, "{m:?} {a:?} {r:?} {w} {h}");
                }
                assert!(h + TOP + 6.0 < CANVAS.1, "{m:?}");
            }
        }
        // More lines than fit can be rolled, the music stays.
        assert_eq!(roll_max(&d), 0.0);
        d.stopwatch = Some((1.0, true));
        d.focus = Some(Focus::default());
        d.call = called(true);
        assert_eq!(roll_max(&d), 1.0);
    }

    #[test]
    fn a_recording_has_its_buttons() {
        let mut d = Model { rec: Some(Rec { secs: 4000.0, state: 1 }), sharing: true, ..Default::default() };
        let (w, h, _) = size(Mode::Compact, &d);
        let all = buttons(Mode::Compact, &d);
        assert_eq!(all.iter().map(|b| b.0).collect::<Vec<_>>(), [Action::RecPause, Action::RecStop]);
        assert!(all.iter().all(|(_, r)| on_rec(Mode::Compact, &d, r[0]) && on_rec(Mode::Compact, &d, r[0] + r[2]) && r[1] + r[3] <= h && r[0] + r[2] < w));
        assert!(!on_rec(Mode::Main, &d, 9.0) && hue(&d) == Some(FILM));
        d.rec = Some(Rec { secs: 1.0, state: 3 });
        assert!(buttons(Mode::Compact, &d).is_empty());
    }

    #[test]
    fn attached_it_is_one_piece() {
        let mut d = Model { headset: Some((84, false)), mic: vec!["Discord".into()], ..Default::default() };
        let w = size(Mode::Compact, &d).0;
        assert!(side(Mode::Compact, &d));
        d.attached = true;
        assert!(!side(Mode::Compact, &d));
        let at = w + 18.0;
        assert!(on_strip_mic(Mode::Compact, &d, at) && !on_strip_mic(Mode::Compact, &d, at - 30.0));
        assert_eq!(size(Mode::Compact, &d).0, w + side_size(&d).0);
    }

    #[test]
    fn parts_follow_the_pointer() {
        let d = Model { sk: true, glass: true, ..Default::default() };
        let (w, h, _) = size(Mode::Pick, &d);
        let at = |x: f32, y: f32| part_at(&d, (x, y));
        assert_eq!([at(-200.0, 9.0), at(10.0, 9.0), at(w / 2.0, h), at(w + 300.0, 9.0)], [Some(0), Some(0), Some(1), Some(2)]);
        assert_eq!(at(w / 2.0, h + 61.0), None);
        assert!(on_dots(Mode::Main, &d, (size(Mode::Main, &d).0 / 2.0, 9.0)));
        assert!(!on_dots(Mode::Compact, &d, (46.0, 9.0)));
    }
}
