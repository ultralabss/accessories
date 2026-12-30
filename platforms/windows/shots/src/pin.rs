//! A picture that stays over the other windows: `--shot --pin <path>`. Drawn by the processor into
//! a layered window, so that a dozen of them cost nothing while nobody touches them.
use crate::{
    card::{self, Button, Card},
    draw::Spring,
    output,
    paint::Picture,
    pointer,
    screen::{self, Sheet},
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    ffi::OsStr,
    path::PathBuf,
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::DwmFlush, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

/// `WM_CLOSE` to every window of this class takes the pictures away.
pub const CLASS: PCWSTR = w!("UltraShotPin");

thread_local! {
    static EVENTS: RefCell<VecDeque<(u32, WPARAM, LPARAM)>> = const { RefCell::new(VecDeque::new()) };
}
extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_MOUSEWHEEL | WM_KEYDOWN | WM_CLOSE | WM_CAPTURECHANGED => {
            EVENTS.with_borrow_mut(|q| q.push_back((m, w, l)));
            LRESULT(0)
        }
        // These two may arrive while a function of Windows waits, so they are only noted as well.
        WM_MOUSELEAVE | WM_DPICHANGED => {
            EVENTS.with_borrow_mut(|q| q.push_back((m, w, LPARAM(0))));
            LRESULT(0)
        }
        WM_SETCURSOR if l.0 as u16 as u32 == HTCLIENT => pointer::answer(),
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}

struct Pin {
    h: HWND,
    path: PathBuf,
    pic: Picture,
    sheet: Sheet,
    /// Scaled, with its shadow; the buttons come over a copy of it.
    base: Vec<u8>,
    card: Card,
    /// The middle of the picture on the desktop.
    mid: (f32, f32),
    size: Spring,
    show: Spring,
    hover: Spring,
    clear: Spring,
    hot: Option<Button>,
    pressed: Option<Button>,
    /// Where the pointer took it, from its middle.
    held: Option<(f32, f32)>,
    over: bool,
    copied: Option<Instant>,
    dirty: bool,
    end: bool,
}

/// Any size of the picture, quickly and without steps.
fn scale(p: &Picture, w: i32, h: i32) -> Result<Vec<u8>> {
    if (w, h) == (p.w, p.h) {
        return Ok(p.px.clone());
    }
    let mut from = Sheet::new(p.w, p.h)?;
    from.px().copy_from_slice(&p.px);
    let mut to = Sheet::new(w, h)?;
    unsafe {
        SetStretchBltMode(to.dc, HALFTONE);
        let _ = SetBrushOrgEx(to.dc, 0, 0, None);
        StretchBlt(to.dc, 0, 0, w, h, Some(from.dc), 0, 0, p.w, p.h, SRCCOPY).ok()?;
    }
    Ok(to.px().to_vec())
}

impl Pin {
    fn window(&self) -> (i32, i32) {
        let (w, h) = self.card.size();
        ((self.mid.0 - w as f32 / 2.0).round() as i32, (self.mid.1 - h as f32 / 2.0).round() as i32)
    }
    fn rebuild(&mut self) -> Result<()> {
        let z = self.size.x.max(0.001);
        let c = Card { w: ((self.pic.w as f32 * z).round() as i32).max(1), h: ((self.pic.h as f32 * z).round() as i32).max(1), s: self.card.s };
        if c == self.card && !self.base.is_empty() {
            return Ok(());
        }
        self.card = c;
        self.base = c.base(&scale(&self.pic, c.w, c.h)?);
        let (w, h) = c.size();
        if (self.sheet.w, self.sheet.h) != (w, h) {
            self.sheet = Sheet::new(w, h)?;
        }
        Ok(())
    }
    fn draw(&mut self) -> Result<()> {
        self.rebuild()?;
        self.dirty = false;
        let px = self.sheet.px();
        px.copy_from_slice(&self.base);
        self.card.buttons(px, self.hover.x.clamp(0.0, 1.0), self.hot, self.copied.is_some());
        let (x, y) = self.window();
        let f = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (self.show.x.clamp(0.0, 1.0) * self.clear.x.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        unsafe {
            UpdateLayeredWindow(self.h, None, Some(&POINT { x, y }), Some(&SIZE { cx: self.sheet.w, cy: self.sheet.h }), Some(self.sheet.dc), Some(&POINT::default()), COLORREF(0), Some(&f), ULW_ALPHA)
        }
    }
    fn close(&mut self) {
        self.end = true;
        self.show.aim(0.0, 0.0);
    }
    fn copy(&mut self) {
        let r = std::fs::read(&self.path).map_err(Error::from).and_then(|png| output::copy(&self.pic, &png));
        match r {
            Ok(()) => (self.copied, self.dirty) = (Some(Instant::now()), true),
            Err(e) => crate::log(&format!("copy: {e}")),
        }
    }
    fn press(&mut self, b: Button) {
        match b {
            Button::Close => self.close(),
            Button::Copy => self.copy(),
            Button::Edit => {
                output::start(&[OsStr::new("--shot"), OsStr::new("--edit"), self.path.as_os_str()]);
                self.close();
            }
        }
    }
    fn event(&mut self, m: u32, w: WPARAM, l: LPARAM) {
        let at = (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
        let p = screen::pointer();
        match m {
            WM_CLOSE => self.close(),
            WM_MOUSEMOVE => {
                if let Some(d) = self.held {
                    self.mid = (p.0 as f32 - d.0, p.1 as f32 - d.1);
                    self.dirty = true;
                    return;
                }
                if !self.over {
                    self.over = true;
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.h, dwHoverTime: 0 };
                    let _ = unsafe { TrackMouseEvent(&mut t) };
                }
                self.look(at);
            }
            WM_MOUSELEAVE => {
                self.over = false;
                self.hover.aim(0.0, 0.0);
                if self.hot.take().is_some() {
                    self.dirty = true;
                }
            }
            WM_LBUTTONDOWN => {
                let _ = unsafe { SetFocus(Some(self.h)) };
                self.look(at);
                self.pressed = self.hot;
                if self.hot.is_none() && self.card.on(at) {
                    self.held = Some((p.0 as f32 - self.mid.0, p.1 as f32 - self.mid.1));
                }
                unsafe { SetCapture(self.h) };
            }
            WM_LBUTTONUP => {
                let _ = unsafe { ReleaseCapture() };
                self.held = None;
                self.look(at);
                if let Some(b) = self.pressed.take().filter(|b| self.hot == Some(*b)) {
                    self.press(b);
                }
            }
            WM_CAPTURECHANGED => self.held = None,
            WM_LBUTTONDBLCLK if self.card.at(at).is_none() && self.card.on(at) => self.close(),
            // The second press of a quick pair on a button counts as well.
            WM_LBUTTONDBLCLK => self.pressed = self.card.at(at),
            WM_MOUSEWHEEL => {
                let n = (w.0 >> 16) as i16 as f32 / 120.0;
                if w.0 & 8 != 0 {
                    self.clear.aim((self.clear.to + n * 0.1).clamp(0.2, 1.0), 0.0);
                } else {
                    let (a, b) = card::limits((self.pic.w, self.pic.h), self.card.s);
                    self.size.aim((self.size.to * 1.12f32.powf(n)).clamp(a, b), 0.0);
                }
            }
            WM_KEYDOWN => {
                let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
                match VIRTUAL_KEY(w.0 as u16) {
                    VK_ESCAPE | VK_DELETE => self.close(),
                    VK_C if ctrl => self.copy(),
                    k => {
                        let step = if unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0 { 10.0 } else { 1.0 };
                        let (x, y) = match k {
                            VK_LEFT => (-step, 0.0),
                            VK_RIGHT => (step, 0.0),
                            VK_UP => (0.0, -step),
                            VK_DOWN => (0.0, step),
                            _ => return,
                        };
                        self.mid = (self.mid.0 + x, self.mid.1 + y);
                        self.dirty = true;
                    }
                }
            }
            WM_DPICHANGED => {
                self.card.s = (w.0 as u16) as f32 / 96.0;
                self.base.clear();
                self.dirty = true;
            }
            _ => {}
        }
    }
    fn look(&mut self, at: (i32, i32)) {
        let on = self.card.on(at);
        self.hover.aim(on as u8 as f32, 0.0);
        let hot = self.card.at(at);
        if hot != self.hot {
            (self.hot, self.dirty) = (hot, true);
        }
        pointer::shape(if hot.is_some() { IDC_HAND } else if on { IDC_SIZEALL } else { IDC_ARROW });
    }
    fn step(&mut self, dt: f32, still: bool) -> bool {
        if still {
            for s in [&mut self.size, &mut self.show, &mut self.hover, &mut self.clear] {
                if s.x != s.to {
                    self.dirty = true;
                }
                *s = Spring::at(s.to);
            }
        }
        let a = self.size.step(dt, 420.0, 41.0, 0.0008);
        let b = self.show.step(dt, 300.0, 34.0, 0.004);
        let c = self.hover.step(dt, 340.0, 37.0, 0.004);
        let d = self.clear.step(dt, 300.0, 35.0, 0.004);
        if self.copied.is_some_and(|t| t.elapsed() > Duration::from_millis(1400)) {
            (self.copied, self.dirty) = (None, true);
        }
        a | b | c | d
    }
}

pub fn run(path: &str) -> Result<()> {
    unsafe {
        let pic = output::read(&std::fs::read(path)?)?.solid();
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(wndproc), hInstance: hi, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: CLASS, ..Default::default() });
        // Further ones beside those that are there.
        let mut others = 0;
        let mut h = FindWindowW(CLASS, None).unwrap_or_default();
        while !h.is_invalid() && others < 10 {
            others += 1;
            h = FindWindowExW(None, Some(h), CLASS, None).unwrap_or_default();
        }
        let p = screen::pointer();
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let mon = MonitorFromPoint(POINT { x: p.0, y: p.1 }, MONITOR_DEFAULTTOPRIMARY);
        let _ = GetMonitorInfoW(mon, &mut info);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let (s, r) = (dx as f32 / 96.0, info.rcWork);
        let off = others as f32 * 26.0 * s;
        let mid = ((r.left + r.right) as f32 / 2.0 + off, (r.top + r.bottom) as f32 / 2.0 + off);
        let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED, CLASS, w!("Ultra Shot Pin"), WS_POPUP, mid.0 as i32, mid.1 as i32, 10, 10, None, None, Some(hi), None)?;
        let mut anim = BOOL(1);
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anim as *mut _ as _), Default::default());
        let z = card::first((pic.w, pic.h), (r.right - r.left, r.bottom - r.top));
        let mut pin = Pin {
            h,
            path: path.into(),
            sheet: Sheet::new(1, 1)?,
            base: vec![],
            card: Card { w: 1, h: 1, s },
            mid,
            // It settles on the desk.
            size: Spring { x: z * 1.05, v: 0.0, to: z },
            show: Spring { x: 0.0, v: 0.0, to: 1.0 },
            hover: Spring::at(0.0),
            clear: Spring::at(1.0),
            pic,
            hot: None,
            pressed: None,
            held: None,
            over: false,
            copied: None,
            dirty: true,
            end: false,
        };
        pin.draw()?;
        let _ = ShowWindow(h, SW_SHOWNA);
        let mut last = Instant::now();
        loop {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
            while let Some((m, w, l)) = EVENTS.with_borrow_mut(|q| {
                while q.len() > 1 && q[0].0 == WM_MOUSEMOVE && q[1].0 == WM_MOUSEMOVE {
                    q.pop_front();
                }
                q.pop_front()
            }) {
                pin.event(m, w, l);
            }
            let dt = last.elapsed().as_secs_f32().min(0.033);
            last = Instant::now();
            let busy = pin.step(dt, !anim.as_bool());
            if busy || pin.dirty {
                pin.draw()?;
                let _ = DwmFlush();
            }
            if pin.end && pin.show.x < 0.03 {
                break;
            }
            if !busy && EVENTS.with_borrow(|q| q.is_empty()) {
                MsgWaitForMultipleObjectsEx(None, if pin.copied.is_some() { 100 } else { INFINITE_WAIT }, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                last = Instant::now() - Duration::from_millis(8);
            }
        }
        DestroyWindow(h)
    }
}
const INFINITE_WAIT: u32 = u32::MAX;
