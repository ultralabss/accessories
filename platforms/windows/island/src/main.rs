//! Ultra Island: a Dynamic Island for Windows 11 (prototype).
#![windows_subsystem = "windows"]

mod audio;
mod capture;
mod gfx;
mod media;
#[cfg(feature = "shots")]
mod shots;
mod view;

use gfx::{Consts, Gfx, Target};
use media::Cmd;
use std::{
    cell::RefCell,
    collections::VecDeque,
    io::Write,
    path::PathBuf,
    sync::{
        atomic::{AtomicIsize, Ordering},
        mpsc::Sender,
    },
    time::{Duration, Instant},
};
use view::{Action, Mode, Model, Pen, CANVAS, TOP};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Globalization::*,
        Graphics::Gdi::*,
        System::{Com::*, Diagnostics, LibraryLoader::GetModuleHandleW, Power::*, Threading::CreateMutexW},
        UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

const WM_BACKGROUND: u32 = WM_APP + 1;
const WM_MEDIA: u32 = WM_APP + 2;
const WM_VOLUME: u32 = WM_APP + 3;
const WM_AUDIODEV: u32 = WM_APP + 4;
const WM_TRAY: u32 = WM_APP + 5;
const WM_APPBAR: u32 = WM_APP + 6;

fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn log(s: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("island.log")) {
        let _ = writeln!(f, "{s}");
    }
}

// The window procedure only queues; the main loop owns all state, so nested
// messages (menus, SetWindowPos) can never re-enter it.
thread_local!(static EVENTS: RefCell<VecDeque<(u32, WPARAM, LPARAM)>> = const { RefCell::new(VecDeque::new()) });
static INPUT: AtomicIsize = AtomicIsize::new(0);

extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if h.0 as isize == INPUT.load(Ordering::Relaxed) {
        match m {
            WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONUP | WM_RBUTTONUP | WM_MOUSEWHEEL | WM_DISPLAYCHANGE | WM_DPICHANGED | WM_POWERBROADCAST | WM_TIMECHANGE | WM_BACKGROUND..=WM_APPBAR => {
                EVENTS.with_borrow_mut(|e| e.push_back((m, w, l)));
                return LRESULT((m == WM_POWERBROADCAST) as _);
            }
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as _),
            WM_CLOSE | WM_ENDSESSION => {
                unsafe { PostQuitMessage(0) };
                return LRESULT(0);
            }
            _ if m == taskbar_created() => EVENTS.with_borrow_mut(|e| e.push_back((m, w, l))),
            _ => {}
        }
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}
fn taskbar_created() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

#[derive(Clone, Copy)]
struct Spring {
    x: f32,
    v: f32,
    to: f32,
}
impl Spring {
    fn at(x: f32) -> Self {
        Spring { x, v: 0.0, to: x }
    }
    fn step(&mut self, dt: f32, k: f32, damp: f32) -> bool {
        let n = (dt / 0.004).ceil().max(1.0);
        for _ in 0..n as u32 {
            self.v += ((self.to - self.x) * k - self.v * damp) * dt / n;
            self.x += self.v * dt / n;
        }
        if (self.to - self.x).abs() < 0.02 && self.v.abs() < 0.5 {
            (self.x, self.v) = (self.to, 0.0);
            return false;
        }
        true
    }
}

fn local_time() -> (String, String) {
    let mut b = [0u16; 96];
    unsafe {
        let n = GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, None, None, Some(&mut b));
        let t = String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]);
        let n = GetDateFormatEx(PCWSTR::null(), ENUM_DATE_FORMATS_FLAGS(0), None, if slovak() { w!("dddd, d. MMMM") } else { w!("dddd, d MMMM") }, Some(&mut b), PCWSTR::null());
        (t, String::from_utf16_lossy(&b[..(n - 1).max(0) as usize]))
    }
}
fn battery() -> Option<(u8, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()? };
    (s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then_some((s.BatteryLifePercent, s.ACLineStatus == 1))
}
fn slovak() -> bool {
    let mut b = [0u16; 85];
    unsafe { GetUserDefaultLocaleName(&mut b) };
    b[0] == b's' as u16 && b[1] == b'k' as u16
}

struct App {
    render: HWND,
    input: HWND,
    gfx: Gfx,
    d: Model,
    audio: Option<audio::Audio>,
    media_tx: Sender<Cmd>,
    media_slot: media::Slot,
    bg_slot: capture::Slot,
    bg: Vec<u8>,
    /// Window rectangle in screen pixels and pixels per dip.
    area: RECT,
    scale: f32,

    mode: Mode,
    prev: Mode,
    /// 0..1 progress of the change from `prev` to `mode`.
    fade: f32,
    size: [Spring; 3],
    art: [Spring; 4],
    glass: Spring,
    light: Spring,
    tint: Spring,

    expanded: Option<Mode>,
    transient: Option<(Mode, Instant)>,
    hover: bool,
    /// When the pointer entered or left; acted upon after a short delay.
    hover_since: Option<Instant>,
    pointer: (f32, f32),
    timer: Option<(Instant, f32)>,
    art_id: u32,
    fullscreen: bool,
    reduced: bool,
    dirty: bool,
    phase: f32,
    last: Instant,
}

impl App {
    fn new(render: HWND, input: HWND) -> Result<App> {
        let (area, scale) = place();
        unsafe {
            SetWindowPos(render, Some(HWND_TOPMOST), area.left, area.top, area.right - area.left, area.bottom - area.top, SWP_NOACTIVATE)?;
        }
        let gfx = Gfx::new(Target::Window(render), (area.right - area.left) as u32, (area.bottom - area.top) as u32)?;
        let media_slot = media::Slot::default();
        let audio = audio::Audio::new(input, WM_VOLUME, WM_AUDIODEV).map_err(|e| log(&format!("audio: {e}"))).ok();
        let (volume, muted) = audio.as_ref().and_then(|a| a.volume()).unwrap_or((0.5, false));
        let (time, date) = local_time();
        let glass = !std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default().contains("style=solid");
        let mut anim = BOOL(1);
        let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anim as *mut _ as _), Default::default()) };
        let mut app = App {
            render,
            input,
            gfx,
            d: Model { sk: slovak(), time, date, battery: battery(), volume, muted, media: None, art: None, bars: [0.0; 5], timer: None, glass },
            audio,
            media_tx: media::start(input, WM_MEDIA, media_slot.clone()),
            media_slot,
            bg_slot: Default::default(),
            bg: vec![],
            area,
            scale,
            mode: Mode::Compact,
            prev: Mode::Compact,
            fade: 0.0,
            size: [Spring::at(20.0), Spring::at(20.0), Spring::at(10.0)],
            art: [Spring::at(-68.0), Spring::at(6.0), Spring::at(20.0), Spring::at(6.0)],
            glass: Spring::at(glass as u8 as f32),
            light: Spring::at(0.0),
            tint: Spring::at(0.0),
            expanded: None,
            transient: None,
            hover: false,
            hover_since: None,
            pointer: (-1.0, -1.0),
            timer: None,
            art_id: 0,
            fullscreen: false,
            reduced: !anim.as_bool(),
            dirty: true,
            phase: 0.0,
            last: Instant::now(),
        };
        app.apply_style();
        app.retarget();
        app.tray(NIM_ADD);
        app.appbar(ABM_NEW);
        unsafe {
            let _ = ShowWindow(render, SW_SHOWNOACTIVATE);
            let _ = ShowWindow(input, SW_SHOWNOACTIVATE);
        }
        Ok(app)
    }

    fn apply_style(&mut self) {
        self.glass.to = self.d.glass as u8 as f32;
        capture::stop();
        // Glass reads the desktop, so its own windows must be left out of the picture.
        let affinity = if self.d.glass { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
        let ok = unsafe {
            // The input window is practically invisible, so only the drawn one matters.
            let _ = SetWindowDisplayAffinity(self.input, affinity);
            SetWindowDisplayAffinity(self.render, affinity).is_ok()
        };
        if !ok {
            log("window cannot be excluded from capture, glass runs without refraction");
        }
        if self.d.glass && ok && !self.fullscreen {
            capture::start(self.input, WM_BACKGROUND, self.area, self.bg_slot.clone());
        }
        if !self.d.glass {
            self.light.to = 0.0;
        }
        self.dirty = true;
    }

    fn set_style(&mut self, glass: bool) {
        if self.d.glass != glass {
            self.d.glass = glass;
            let _ = std::fs::write(data_dir().join("island.cfg"), if glass { "style=glass\n" } else { "style=solid\n" });
            self.apply_style();
        }
    }

    fn relocate(&mut self) -> Result<()> {
        let (area, scale) = place();
        (self.area, self.scale) = (area, scale);
        unsafe { SetWindowPos(self.render, Some(HWND_TOPMOST), area.left, area.top, area.right - area.left, area.bottom - area.top, SWP_NOACTIVATE)? };
        self.rebuild()?;
        self.apply_style();
        self.retarget();
        Ok(())
    }

    fn rebuild(&mut self) -> Result<()> {
        // A window can hold only one composition target, so release the old one first.
        // Direct2D bitmaps belong to the old device as well.
        self.d.art = None;
        self.gfx.release();
        self.gfx = Gfx::new(Target::Window(self.render), (self.area.right - self.area.left) as u32, (self.area.bottom - self.area.top) as u32)?;
        self.load_art();
        self.dirty = true;
        Ok(())
    }

    fn load_art(&mut self) {
        self.d.art = self.d.media.as_ref().and_then(|m| m.art.as_ref()).and_then(|a| self.gfx.decode(a, 192).ok());
    }

    fn wanted(&self) -> Mode {
        match (self.expanded, self.transient) {
            (Some(Mode::Player), _) if self.d.media.is_none() => Mode::Home,
            (Some(m), _) => m,
            (_, Some((m, _))) => m,
            _ => Mode::Compact,
        }
    }

    /// Aims all springs and the invisible input window at the current state.
    fn retarget(&mut self) {
        let m = self.wanted();
        if m != self.mode {
            self.prev = self.mode;
            self.mode = m;
            self.fade = 0.0;
        }
        let (w, h, r) = view::size(m, &self.d);
        for (s, to) in self.size.iter_mut().zip([w, h, r]) {
            s.to = to;
        }
        if let Some(a) = view::art_rect(m, &self.d) {
            let to = [a[0] - w / 2.0, a[1], a[2], a[3]];
            let snap = view::art_rect(self.prev, &self.d).is_none();
            for (s, to) in self.art.iter_mut().zip(to) {
                if snap { *s = Spring::at(to) } else { s.to = to }
            }
        }
        self.tint.to = matches!(m, Mode::Player | Mode::Home) as u8 as f32;
        // The hit area reaches the top screen edge, so a fast flick upwards also lands on it.
        let (s, cx) = (self.scale, (self.area.left + self.area.right) as f32 / 2.0);
        unsafe {
            let _ = SetWindowPos(
                self.input,
                Some(HWND_TOPMOST),
                (cx - w / 2.0 * s) as i32,
                self.area.top,
                (w * s) as i32,
                ((TOP + h) * s) as i32,
                SWP_NOACTIVATE,
            );
        }
        self.measure_light();
        self.dirty = true;
    }

    /// Picks dark or light glass from the brightness of the desktop behind.
    fn measure_light(&mut self) {
        let (w, h) = (self.gfx.w as usize, self.gfx.h as usize);
        if !self.d.glass || self.bg.len() != w * h * 4 {
            return;
        }
        let s = self.scale;
        let (iw, ih) = ((self.size[0].to * s) as usize, (self.size[1].to * s) as usize);
        let (x0, y0) = ((w - iw.min(w)) / 2, (TOP * s) as usize);
        let (mut sum, mut n) = (0.0f32, 0.0f32);
        for y in (y0..(y0 + ih).min(h)).step_by(6) {
            for x in (x0..(x0 + iw).min(w)).step_by(6) {
                let p = &self.bg[(y * w + x) * 4..];
                sum += 0.0722 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.2126 * p[2] as f32;
                n += 255.0;
            }
        }
        let l = sum / n.max(1.0);
        if l > 0.62 {
            self.light.to = 1.0;
        } else if l < 0.52 {
            self.light.to = 0.0;
        }
    }

    fn flash(&mut self, m: Mode, secs: f32) {
        if self.expanded.is_none() {
            self.transient = Some((m, Instant::now() + Duration::from_secs_f32(secs)));
            self.retarget();
        }
    }

    fn hot(&self) -> Option<Action> {
        if !self.hover {
            return None;
        }
        view::buttons(self.mode, &self.d).into_iter().find(|(_, r)| self.pointer.0 >= r[0] && self.pointer.0 < r[0] + r[2] && self.pointer.1 >= r[1] && self.pointer.1 < r[1] + r[3]).map(|b| b.0)
    }

    fn expand(&mut self) {
        self.transient = None;
        self.hover_since = None;
        self.expanded = Some(if self.d.media.is_some() { Mode::Player } else { Mode::Home });
        self.retarget();
    }

    fn act(&mut self, a: Action) {
        let cmd = match a {
            Action::Prev => Cmd::Prev,
            Action::Next => Cmd::Next,
            Action::Toggle => Cmd::Toggle,
            Action::Seek => {
                let Some(m) = &mut self.d.media else { return };
                m.position = ((self.pointer.0 - 66.0) / 248.0).clamp(0.0, 1.0) as f64 * m.duration;
                m.stamp = media::unix_like_now();
                self.dirty = true;
                Cmd::Seek(m.position)
            }
            Action::Timer(min) => {
                let s = min as f32 * 60.0;
                self.timer = Some((Instant::now() + Duration::from_secs_f32(s), s));
                return self.sync_timer();
            }
            Action::AddMinute => {
                if let Some((end, total)) = &mut self.timer {
                    *end += Duration::from_secs(60);
                    *total += 60.0;
                }
                return self.sync_timer();
            }
            Action::CancelTimer => {
                self.timer = None;
                return self.sync_timer();
            }
            Action::Style => return self.set_style(!self.d.glass),
            Action::Page(p) => {
                self.expanded = Some(p);
                return self.retarget();
            }
        };
        let _ = self.media_tx.send(cmd);
    }

    fn sync_timer(&mut self) {
        let was = self.d.timer.is_some();
        let now = Instant::now();
        if self.timer.is_some_and(|(end, _)| end <= now) {
            self.timer = None;
            self.expanded = None;
            unsafe {
                let _ = Diagnostics::Debug::MessageBeep(MB_ICONINFORMATION);
            }
            self.d.timer = None;
            self.flash(Mode::TimerDone, 12.0);
        }
        self.d.timer = self.timer.map(|(end, total)| ((end - now).as_secs_f32(), total));
        if was != self.d.timer.is_some() {
            self.retarget();
        }
        self.dirty = true;
    }

    fn event(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Result<()> {
        match m {
            WM_MOUSEMOVE => {
                let (x, y) = ((l.0 & 0xffff) as i16 as f32, ((l.0 >> 16) & 0xffff) as i16 as f32);
                let before = self.hot();
                self.pointer = (x / self.scale, y / self.scale - TOP);
                if !self.hover {
                    self.hover = true;
                    self.hover_since = Some(Instant::now());
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.input, dwHoverTime: 0 };
                    unsafe { TrackMouseEvent(&mut t)? };
                }
                self.dirty |= before != self.hot();
            }
            WM_MOUSELEAVE => {
                self.hover = false;
                self.hover_since = Some(Instant::now());
                self.dirty = true;
            }
            WM_LBUTTONUP => {
                if self.expanded.is_none() {
                    if self.mode == Mode::TimerDone {
                        self.transient = None;
                        self.retarget();
                    } else {
                        self.expand();
                    }
                } else if let Some(a) = self.hot() {
                    self.act(a);
                }
            }
            WM_MOUSEWHEEL => {
                if self.expanded.is_some() && self.d.media.is_some() {
                    self.expanded = Some(if ((w.0 >> 16) as i16) > 0 { Mode::Player } else { Mode::Home });
                    self.retarget();
                }
            }
            WM_RBUTTONUP => self.menu(),
            WM_TRAY if matches!(l.0 as u32 & 0xffff, WM_RBUTTONUP | WM_LBUTTONUP) => self.menu(),
            WM_BACKGROUND => {
                let px = self.bg_slot.lock().unwrap().take();
                if let Some(px) = px.filter(|_| self.d.glass) {
                    self.gfx.set_background(&px);
                    self.bg = px;
                    self.measure_light();
                    self.dirty = true;
                }
            }
            WM_MEDIA => {
                let new = self.media_slot.lock().unwrap().clone();
                let title = |m: &Option<media::Media>| m.as_ref().map(|m| (m.title.clone(), m.artist.clone()));
                let changed = title(&new) != title(&self.d.media);
                let first = self.d.media.is_none();
                let playing = new.as_ref().is_some_and(|m| m.playing);
                let id = new.as_ref().map_or(0, |m| m.art_id);
                self.d.media = new;
                if id != self.art_id || (self.d.art.is_none() && self.d.media.is_some()) {
                    self.art_id = id;
                    self.load_art();
                }
                self.retarget();
                if changed && playing && !first {
                    self.flash(Mode::Track, 2.6);
                }
            }
            WM_VOLUME => {
                let (v, mute) = (w.0 as f32 / 1000.0, l.0 != 0);
                if (v - self.d.volume).abs() > 0.0015 || mute != self.d.muted {
                    (self.d.volume, self.d.muted) = (v, mute);
                    self.dirty = true;
                    self.flash(Mode::Volume, 1.6);
                }
            }
            WM_AUDIODEV => {
                if let Some(a) = &mut self.audio {
                    a.reconnect();
                    if let Some((v, m)) = a.volume() {
                        (self.d.volume, self.d.muted) = (v, m);
                    }
                }
            }
            WM_POWERBROADCAST if w.0 as u32 == PBT_APMPOWERSTATUSCHANGE => {
                let old = self.d.battery;
                self.d.battery = battery();
                if let (Some((_, a)), Some((_, b))) = (old, self.d.battery) {
                    if a != b {
                        self.flash(Mode::Power, 2.8);
                    }
                }
                self.dirty = true;
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED => self.relocate()?,
            WM_APPBAR if w.0 as u32 == ABN_FULLSCREENAPP => {
                self.fullscreen = l.0 != 0;
                unsafe {
                    for h in [self.render, self.input] {
                        let _ = ShowWindow(h, if self.fullscreen { SW_HIDE } else { SW_SHOWNOACTIVATE });
                    }
                }
                self.apply_style();
                self.retarget();
            }
            _ if m == taskbar_created() => {
                self.tray(NIM_ADD);
                self.appbar(ABM_NEW);
            }
            _ => self.dirty = true,
        }
        Ok(())
    }

    fn menu(&mut self) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return };
            let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(menu, MF_STRING | check(self.d.glass), 1, w!("Liquid Glass"));
            let _ = AppendMenuW(menu, MF_STRING | check(!self.d.glass), 2, w!("Solid"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, 3, if self.d.sk { w!("Ukončiť Ultra Island") } else { w!("Quit Ultra Island") });
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = SetForegroundWindow(self.input);
            let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, self.input, None);
            let _ = DestroyMenu(menu);
            match id.0 {
                1 => self.set_style(true),
                2 => self.set_style(false),
                3 => PostQuitMessage(0),
                _ => {}
            }
        }
    }

    fn tray(&self, op: NOTIFY_ICON_MESSAGE) {
        unsafe {
            let inst = GetModuleHandleW(None).unwrap_or_default();
            let icon = LoadImageW(Some(inst.into()), PCWSTR(1 as _), IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_SHARED).map(|h| HICON(h.0)).unwrap_or_default();
            let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.input, uID: 1, uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP, uCallbackMessage: WM_TRAY, hIcon: icon, ..Default::default() };
            for (d, s) in n.szTip.iter_mut().zip("Ultra Island".encode_utf16()) {
                *d = s;
            }
            let _ = Shell_NotifyIconW(op, &n);
        }
    }

    /// Registered only to be told when an app goes full screen; reserves no space.
    fn appbar(&self, op: u32) {
        let mut a = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.input, uCallbackMessage: WM_APPBAR, ..Default::default() };
        unsafe { SHAppBarMessage(op, &mut a) };
    }

    fn bars_visible(&self) -> bool {
        self.d.media.is_some() && matches!(self.mode, Mode::Compact | Mode::Track | Mode::Player) && !(self.mode == Mode::Compact && self.d.timer.is_some())
    }

    /// Advances everything and draws if needed. Returns how long the loop may sleep.
    fn tick(&mut self) -> Result<Duration> {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.05);

        let (time, date) = local_time();
        if time != self.d.time || date != self.d.date {
            (self.d.time, self.d.date) = (time, date);
            self.dirty = true;
        }
        if self.timer.is_some() {
            let before = self.d.timer.map(|t| t.0.ceil() as i32);
            let after = self.timer.map(|(e, _)| (e.saturating_duration_since(now)).as_secs_f32().ceil() as i32);
            if before != after || after == Some(0) {
                self.sync_timer();
            }
        }
        if let Some(since) = self.hover_since {
            let wait = if self.hover { 0.16 } else { 0.35 };
            if (now - since).as_secs_f32() >= wait {
                self.hover_since = None;
                if self.hover && self.expanded.is_none() && self.mode != Mode::TimerDone {
                    self.expand();
                } else if !self.hover && self.expanded.is_some() {
                    self.expanded = None;
                    self.retarget();
                }
            }
        }
        if self.transient.is_some_and(|(_, until)| now >= until) {
            self.transient = None;
            self.retarget();
        }

        let mut moving = false;
        if self.reduced {
            for s in self.size.iter_mut().chain(&mut self.art).chain([&mut self.glass, &mut self.light, &mut self.tint]) {
                self.dirty |= s.x != s.to;
                *s = Spring::at(s.to);
            }
        } else {
            for s in &mut self.size {
                moving |= s.step(dt, 330.0, 27.0);
            }
            for s in &mut self.art {
                moving |= s.step(dt, 330.0, 30.0);
            }
            for s in [&mut self.glass, &mut self.light, &mut self.tint] {
                // Unit range, so settle on a finer threshold than sizes do.
                let d = (s.to - s.x) * (1.0 - (-dt * 11.0).exp());
                s.x += d;
                if (s.to - s.x).abs() < 0.004 { s.x = s.to } else { moving = true }
            }
        }
        if self.fade < 1.0 {
            self.fade = if self.reduced { 1.0 } else { (self.fade + dt / 0.30).min(1.0) };
            moving = true;
        }

        let playing = self.d.media.as_ref().is_some_and(|m| m.playing);
        let mut bars = false;
        if self.bars_visible() && !self.fullscreen {
            let peak = if playing { self.audio.as_ref().map_or(0.0, |a| a.peak()).powf(0.7) } else { 0.0 };
            self.phase += dt;
            for (i, b) in self.d.bars.iter_mut().enumerate() {
                let q = i as f32;
                let wave = 0.55 + 0.45 * (self.phase * (7.0 + 1.7 * q) + q * 1.9).sin() * (self.phase * 2.3 + q).cos();
                let to = if self.reduced { 0.45 * playing as u8 as f32 } else { (peak * wave).clamp(0.0, 1.0) };
                let k = if to > *b { 24.0 } else { 9.0 };
                let step = (to - *b) * (1.0 - (-dt * k).exp());
                *b += step;
                bars |= step.abs() > 0.0015;
            }
        }

        self.last = now;
        if self.fullscreen {
            return Ok(Duration::from_millis(500));
        }
        if moving || bars || self.dirty {
            self.dirty = false;
            if let Err(e) = self.draw() {
                log(&format!("render: {e}, restarting graphics"));
                std::thread::sleep(Duration::from_millis(300));
                self.rebuild()?;
                self.apply_style();
            }
        }

        if moving || self.dirty {
            // Present waits for the display; this is only a floor for when it does not.
            return Ok(Duration::from_millis(4).saturating_sub(now.elapsed()));
        }
        // Sleep until the next thing that has to change on screen.
        let mut wait = Duration::from_secs(1).max(Duration::from_millis(60_050 - (media::unix_like_now() * 1000.0) as u64 % 60_000));
        if playing && self.bars_visible() {
            wait = Duration::from_millis(if self.reduced { 500 } else { 33 });
        }
        if self.mode == Mode::Player && playing {
            wait = wait.min(Duration::from_millis(500));
            self.dirty = true;
        }
        if let Some((end, _)) = self.timer {
            let left = end.saturating_duration_since(now);
            wait = wait.min(Duration::from_millis(left.subsec_millis() as u64 + 5));
        }
        if let Some((_, until)) = self.transient {
            wait = wait.min(until.saturating_duration_since(now));
        }
        if self.hover_since.is_some() {
            wait = wait.min(Duration::from_millis(16));
        }
        Ok(wait)
    }

    fn draw(&self) -> Result<()> {
        let hot = self.hot();
        let [w, h, r] = self.size.map(|s| s.x);
        draw_island(
            &self.gfx,
            &self.d,
            Look { scale: self.scale, w, h, r, glass: self.glass.x, light: self.light.x * self.glass.x, tint: self.tint.x, art: self.art.map(|s| s.x), mode: self.mode, prev: self.prev, fade: self.fade, hot },
        )
    }
}

pub struct Look {
    scale: f32,
    w: f32,
    h: f32,
    r: f32,
    glass: f32,
    light: f32,
    tint: f32,
    art: [f32; 4],
    mode: Mode,
    prev: Mode,
    fade: f32,
    hot: Option<Action>,
}

pub fn draw_island(gfx: &Gfx, d: &Model, k: Look) -> Result<()> {
    let (s, cx) = (k.scale, CANVAS.0 / 2.0);
    let c = Consts {
        c: [cx * s, (TOP + k.h / 2.0) * s],
        h: [k.w / 2.0 * s, k.h / 2.0 * s],
        r: k.r.min(k.h / 2.0).min(k.w / 2.0) * s,
        s,
        glass: k.glass,
        light: k.light,
        tint: k.tint,
        ..Default::default()
    };
    gfx.frame(c, |g| {
        // The old content leaves quickly, the new one follows; the artwork glides between them.
        let (out, inn) = ((1.0 - k.fade * 3.0).max(0.0), ((k.fade - 0.25) / 0.75).max(0.0));
        let pen = |m: Mode, a: f32| Pen { g, x: cx - view::size(m, d).0 / 2.0, y: TOP, a, light: k.light };
        if k.prev != k.mode {
            pen(k.prev, out).draw(k.prev, d, None);
        }
        pen(k.mode, inn).draw(k.mode, d, k.hot);
        let (from, to) = (view::art_rect(k.prev, d).is_some(), view::art_rect(k.mode, d).is_some());
        let a = match (from, to) {
            (true, true) => 1.0,
            (_, true) => inn,
            (true, _) => out,
            _ => 0.0,
        };
        if a > 0.0 {
            Pen { g, x: cx, y: TOP, a, light: k.light }.art(k.art, d);
        }
    })
}

/// Top centre of the primary monitor.
fn place() -> (RECT, f32) {
    unsafe {
        let mon = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let s = dx as f32 / 96.0;
        let (w, h) = ((CANVAS.0 * s) as i32, (CANVAS.1 * s) as i32);
        let m = mi.rcMonitor;
        let x = m.left + (m.right - m.left - w) / 2;
        (RECT { left: x, top: m.top, right: x + w, bottom: m.top + h }, s)
    }
}

fn run() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        #[cfg(feature = "shots")]
        if let Some(dir) = std::env::args().nth(1) {
            return shots::run(&dir);
        }
        let _mutex = CreateMutexW(None, true, w!("UltraAccessories.Island"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        let _ = std::fs::remove_file(data_dir().join("island.log"));
        log(concat!("Ultra Island ", env!("CARGO_PKG_VERSION")));

        let inst = GetModuleHandleW(None)?;
        let class = w!("UltraIsland");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst.into(), lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        let base = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED;
        // Drawing happens in a click-through window; a second, invisible one of the
        // island's exact size takes the mouse, so nothing around it is ever blocked.
        let mut style = base | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP;
        if cfg!(feature = "shots") {
            // Wine shows neither layered nor composed Direct3D windows.
            style &= !(WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP);
        }
        let render = CreateWindowExW(style, class, w!("Ultra Island"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)?;
        let input = CreateWindowExW(base, class, w!("Ultra Island input"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)?;
        let _ = SetLayeredWindowAttributes(render, COLORREF(0), 255, LWA_ALPHA);
        SetLayeredWindowAttributes(input, COLORREF(0), 1, LWA_ALPHA)?;
        INPUT.store(input.0 as isize, Ordering::Relaxed);

        let mut app = App::new(render, input)?;
        'main: loop {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'main;
                }
                DispatchMessageW(&msg);
            }
            while let Some((m, w, l)) = EVENTS.with_borrow_mut(|e| e.pop_front()) {
                app.event(m, w, l)?;
            }
            let wait = app.tick()?;
            if !wait.is_zero() {
                MsgWaitForMultipleObjectsEx(None, wait.as_millis() as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
        capture::stop();
        app.tray(NIM_DELETE);
        app.appbar(ABM_REMOVE);
        Ok(())
    }
}

fn main() {
    std::panic::set_hook(Box::new(|p| log(&format!("crash: {p}"))));
    if let Err(e) = run() {
        log(&format!("stopped: {e}"));
        let m = HSTRING::from(format!("Ultra Island: {e}"));
        unsafe { MessageBoxW(None, &m, w!("Ultra Island"), MB_ICONERROR) };
    }
}
