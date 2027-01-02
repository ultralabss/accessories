//! Reads the part of the desktop behind the island, only when it really changes.
//!
//! The picture comes from the magnifier of Windows (second half of this file), which can leave
//! our own windows out while everybody else, such as a shared screen, still sees them. Should
//! it not work on a computer, the windows are hidden from every capture instead, as only then
//! the glass does not see itself.
use crate::gfx::{create_device, read_staging, staging};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc, Mutex,
    },
    cell::RefCell,
    path::PathBuf,
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Gdi::HRGN,
        System::LibraryLoader::GetModuleHandleW,
        Graphics::{
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
        UI::WindowsAndMessaging::*,
    },
};

/// Raised on every restart; a thread whose number is out of date ends itself.
static GENERATION: AtomicU32 = AtomicU32::new(0);
/// Bit per area that is on screen now. Nothing is read while all are zero.
static ACTIVE: AtomicU32 = AtomicU32::new(0);
pub type Slot = Arc<Mutex<Option<Vec<u8>>>>;

pub fn set_active(mask: u32) {
    ACTIVE.store(mask, Ordering::Relaxed);
}

/// Areas that lie elsewhere from now on.
static MOVED: Mutex<Vec<(usize, RECT)>> = Mutex::new(vec![]);
/// An area is about to move: look every few milliseconds instead of sleeping while nothing changes.
#[allow(dead_code)]
pub static EAGER: AtomicBool = AtomicBool::new(false);
/// Moves an area to another place on the same monitor, without a new start. Its size stays.
/// The next picture always comes, also when it is the same.
#[allow(dead_code)]
pub fn move_area(i: usize, to: RECT) {
    MOVED.lock().unwrap().push((i, to));
}

pub fn stop() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    settled();
}

/// The magnifier is no use here, or it has already ended this program once.
static HIDE: AtomicBool = AtomicBool::new(false);
/// It has worked before, so when it stops it is for a moment, as behind a locked screen.
static WORKED: AtomicBool = AtomicBool::new(false);
static REFUSED: AtomicBool = AtomicBool::new(false);
/// Our windows are left out for certain.
static CHECKED: AtomicBool = AtomicBool::new(false);

/// What a window with glass has to be set to, so that the glass does not see itself.
pub fn affinity(glass: bool) -> WINDOW_DISPLAY_AFFINITY {
    if glass && hides() { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }
}

/// Whether our windows are missing from pictures others take of the screen.
pub fn hides() -> bool {
    HIDE.load(Ordering::SeqCst)
}

/// Goes back to the way that hides our windows from every capture.
fn hide(why: &str) {
    crate::log(&format!("magnifier: {why}, windows are hidden from capture"));
    HIDE.store(true, Ordering::SeqCst);
    // Also those not on the screen yet, or their glass would later see itself.
    for h in ours(false).into_iter().filter(|h| unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(*h, Some(&mut pid));
        pid == std::process::id()
    }) {
        let _ = unsafe { SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE) };
    }
}

/// Areas are in screen pixels and have to lie on one monitor. A process can duplicate
/// a monitor only once, so all windows share this thread. The message carries the index.
pub fn start(hwnd: HWND, msg: u32, areas: Vec<(RECT, Slot)>) {
    let gen = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let hwnd = hwnd.0 as isize;
    MOVED.lock().unwrap().clear();
    std::thread::spawn(move || {
        let alive = || GENERATION.load(Ordering::SeqCst) == gen;
        let mut last_err = HRESULT(0);
        while alive() {
            let eye = if hides() { None } else { Eye::open(HWND(hwnd as _), &areas, &alive) };
            if !alive() {
                return;
            }
            if let Err(e) = run(eye, HWND(hwnd as _), msg, &areas, &alive) {
                if e.code() != last_err {
                    crate::log(&format!("desktop capture: {e}"));
                    last_err = e.code();
                }
                // Lost on UAC prompts, mode changes and GPU resets.
                std::thread::sleep(Duration::from_millis(700));
            }
        }
    });
}

fn find_output(area: RECT) -> Result<(IDXGIAdapter1, IDXGIOutput1, RECT)> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut a = 0;
        while let Ok(ad) = factory.EnumAdapters1(a) {
            a += 1;
            let mut o = 0;
            while let Ok(out) = ad.EnumOutputs(o) {
                o += 1;
                let d = out.GetDesc()?;
                let r = d.DesktopCoordinates;
                if area.left >= r.left && area.right <= r.right && area.top >= r.top && area.bottom <= r.bottom {
                    if d.Rotation != DXGI_MODE_ROTATION_IDENTITY && d.Rotation != DXGI_MODE_ROTATION_UNSPECIFIED {
                        return Err(Error::new(E_NOTIMPL, "rotated display"));
                    }
                    return Ok((ad, out.cast()?, r));
                }
            }
        }
        Err(DXGI_ERROR_NOT_FOUND.into())
    }
}

struct Region {
    /// Not filled already by another one in the same place.
    copy: bool,
    st: ID3D11Texture2D,
    src: D3D11_BOX,
    w: u32,
    h: u32,
    last: Vec<u8>,
    cur: Vec<u8>,
}

fn run(mut eye: Option<Eye>, hwnd: HWND, msg: u32, areas: &[(RECT, Slot)], alive: &dyn Fn() -> bool) -> Result<()> {
    unsafe {
        let (adapter, output, screen) = find_output(areas[0].0)?;
        let (dev, ctx) = create_device(Some(&adapter.cast()?))?;
        let mut dup = None;
        crate::log("desktop capture: running");
        let mut regions = vec![];
        for (a, _) in areas {
            let (w, h) = ((a.right - a.left) as u32, (a.bottom - a.top) as u32);
            let (x, y) = ((a.left - screen.left) as u32, (a.top - screen.top) as u32);
            // Two windows in one place share the picture.
            let same = regions.iter().find(|r: &&Region| (r.src.left, r.src.top, r.w, r.h) == (x, y, w, h)).map(|r| r.st.clone());
            regions.push(Region { copy: same.is_none(), st: same.map_or_else(|| staging(&dev, w, h), Ok)?, src: D3D11_BOX { left: x, top: y, front: 0, right: x + w, bottom: y + h, back: 1 }, w, h, last: vec![], cur: vec![] });
        }
        let mut first = true;
        let mut seen = 0;
        while alive() {
            let mask = ACTIVE.load(Ordering::Relaxed);
            for (i, a) in std::mem::take(&mut *MOVED.lock().unwrap()) {
                let Some(r) = regions.get_mut(i) else { continue };
                let (x, y) = ((a.left - screen.left) as u32, (a.top - screen.top) as u32);
                r.src = D3D11_BOX { left: x, top: y, right: x + r.w, bottom: y + r.h, ..r.src };
                r.last.clear();
                seen &= !(1 << i);
                EAGER.store(false, Ordering::Relaxed);
                match &mut eye {
                    Some(e) => e.glasses[i].0 = a,
                    // Only a new duplication starts with the whole screen.
                    None => dup = None,
                }
            }
            if mask == 0 {
                // Nothing of ours may hold the screen while a game takes it over.
                (seen, dup) = (0, None);
                std::thread::sleep(Duration::from_millis(30));
                continue;
            }
            if eye.is_some() && hides() {
                eye = None;
                (seen, dup) = (0, None);
            }
            if dup.is_none() {
                // A still desktop sends no frames; a new duplication starts with a full one.
                match output.DuplicateOutput(&dev) {
                    Ok(d) => (dup, first) = (Some(d), true),
                    // Only a few programs may have one at a time. It just tells when to look,
                    // so without it the magnifier looks ten times a second.
                    Err(_) if eye.is_some() => {}
                    Err(e) => return Err(e),
                }
            } else if !first && eye.is_none() {
                // Every area is copied with every frame, so one that comes in later has its
                // picture ready. A new duplication here would make the others flicker.
                for (i, r) in regions.iter_mut().enumerate().filter(|r| (mask & !seen) >> r.0 & 1 != 0) {
                    read_staging(&ctx, &r.st, r.w, r.h, &mut r.cur)?;
                    *areas[i].1.lock().unwrap() = Some(r.cur.clone());
                    std::mem::swap(&mut r.cur, &mut r.last);
                    let _ = PostMessageW(Some(hwnd), msg, WPARAM(i), LPARAM(0));
                }
            }
            let fresh_areas = mask & !seen;
            seen = mask;
            let on = |i: usize| mask >> i & 1 != 0;
            if let Some(eye) = &mut eye {
                eye.pump();
                // What comes into sight does not wait for the desktop to change.
                eye.due |= fresh_areas;
                if eye.next.is_none_or(|t| Instant::now() >= t) {
                    let due = std::mem::take(&mut eye.due) & mask;
                    for (i, r) in regions.iter_mut().enumerate().filter(|r| due >> r.0 & 1 != 0) {
                        eye.look(i, &mut r.cur)?;
                        // Our own redraws also wake us up, but leave these pixels untouched.
                        if r.cur != r.last {
                            *areas[i].1.lock().unwrap() = Some(r.cur.clone());
                            std::mem::swap(&mut r.cur, &mut r.last);
                            let _ = PostMessageW(Some(hwnd), msg, WPARAM(i), LPARAM(0));
                            eye.same = 0;
                        } else {
                            eye.same += 1;
                        }
                    }
                    if due != 0 {
                        // Behind something of ours that only moves by itself, look less often.
                        eye.next = Some(Instant::now() + Duration::from_millis(if eye.same > 6 { 80 } else { 12 }));
                        eye.check(mask);
                    }
                }
            }
            let Some(dup) = &dup else {
                if let Some(eye) = &mut eye {
                    eye.due = u32::MAX;
                }
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut res = None;
            match dup.AcquireNextFrame(eye.as_ref().filter(|e| e.due != 0).map_or(if EAGER.load(Ordering::Relaxed) { 5 } else { 100 }, |_| 15), &mut info, &mut res) {
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => continue,
                r => r?,
            }
            // Mouse-only updates carry no new picture.
            let fresh = info.LastPresentTime != 0 || first;
            if let (Some(eye), true) = (&mut eye, fresh) {
                eye.due |= if first { u32::MAX } else { touched(dup, &info, &regions) };
            }
            let mut changed = 0;
            let read = (|| -> Result<()> {
                // Most of the screen changes somewhere else, and reading back is the costly part.
                changed = if first { u32::MAX } else if fresh && eye.is_none() { touched(dup, &info, &regions) } else { 0 };
                if fresh && eye.is_none() && changed != 0 {
                    let tex: ID3D11Texture2D = res.as_ref().ok_or(Error::from(E_FAIL))?.cast()?;
                    for (_, r) in regions.iter().enumerate().filter(|r| r.1.copy && changed >> r.0 & 1 != 0) {
                        ctx.CopySubresourceRegion(&r.st, 0, 0, 0, 0, &tex, 0, Some(&r.src));
                    }
                    for (_, r) in regions.iter_mut().enumerate().filter(|r| on(r.0) && changed >> r.0 & 1 != 0) {
                        read_staging(&ctx, &r.st, r.w, r.h, &mut r.cur)?;
                    }
                }
                Ok(())
            })();
            drop(res);
            dup.ReleaseFrame()?;
            read?;
            if fresh {
                first = false;
                if eye.is_some() {
                    continue;
                }
                for (i, r) in regions.iter_mut().enumerate().filter(|r| on(r.0) && changed >> r.0 & 1 != 0) {
                    // Our own redraws also wake us up, but leave these pixels untouched.
                    if r.cur != r.last {
                        *areas[i].1.lock().unwrap() = Some(r.cur.clone());
                        std::mem::swap(&mut r.cur, &mut r.last);
                        let _ = PostMessageW(Some(hwnd), msg, WPARAM(i), LPARAM(0));
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        Ok(())
    }
}

/// Bit per area in which the frame differs from the one before.
fn touched(dup: &IDXGIOutputDuplication, info: &DXGI_OUTDUPL_FRAME_INFO, regions: &[Region]) -> u32 {
    let mut rects = vec![];
    let size = info.TotalMetadataBufferSize as usize;
    unsafe {
        let mut n = 0;
        let mut dirty = vec![RECT::default(); size / size_of::<RECT>() + 1];
        let mut moved = vec![DXGI_OUTDUPL_MOVE_RECT::default(); size / size_of::<DXGI_OUTDUPL_MOVE_RECT>() + 1];
        if size == 0 || dup.GetFrameDirtyRects((dirty.len() * size_of::<RECT>()) as u32, dirty.as_mut_ptr(), &mut n).is_err() {
            return u32::MAX;
        }
        rects.extend_from_slice(&dirty[..n as usize / size_of::<RECT>()]);
        if dup.GetFrameMoveRects((moved.len() * size_of::<DXGI_OUTDUPL_MOVE_RECT>()) as u32, moved.as_mut_ptr(), &mut n).is_err() {
            return u32::MAX;
        }
        for m in &moved[..n as usize / size_of::<DXGI_OUTDUPL_MOVE_RECT>()] {
            let (d, p) = (m.DestinationRect, m.SourcePoint);
            rects.extend([d, RECT { left: p.x, top: p.y, right: p.x + d.right - d.left, bottom: p.y + d.bottom - d.top }]);
        }
    }
    let meet = |b: &D3D11_BOX| rects.iter().any(|r| r.left < b.right as i32 && r.right > b.left as i32 && r.top < b.bottom as i32 && r.bottom > b.top as i32);
    regions.iter().enumerate().map(|(i, r)| (meet(&r.src) as u32) << i).sum()
}

// ---- The magnifier ----

#[repr(C)]
#[derive(Clone, Copy)]
struct Header {
    width: u32,
    height: u32,
    format: GUID,
    stride: u32,
    offset: u32,
    size: usize,
}
type Seen = unsafe extern "system" fn(HWND, *mut u8, Header, *mut u8, Header, RECT, RECT, HRGN) -> BOOL;

// Declared here, so that the programs that share this file need no other setting for it.
#[link(name = "magnification", kind = "raw-dylib")]
unsafe extern "system" {
    fn MagInitialize() -> BOOL;
    fn MagUninitialize() -> BOOL;
    fn MagSetWindowSource(hwnd: HWND, rect: RECT) -> BOOL;
    fn MagSetWindowFilterList(hwnd: HWND, mode: u32, count: i32, windows: *mut HWND) -> BOOL;
    fn MagSetImageScalingCallback(hwnd: HWND, callback: Option<Seen>) -> BOOL;
}
const EXCLUDE: u32 = 0;

/// Only one thread at a time may use the magnifier; a new one waits for the old one to end.
static ONE: Mutex<()> = Mutex::new(());
/// File that stays behind when the magnifier brings the program down.
static TRYING: Mutex<Option<PathBuf>> = Mutex::new(None);

thread_local! {
    /// Size and pixels of the last picture.
    static PICTURE: RefCell<(u32, u32, Vec<u8>)> = const { RefCell::new((0, 0, vec![])) };
}

/// How often this version has ended while trying, from the file it left behind.
fn tries(note: &str) -> Option<u32> {
    let (version, n) = note.split_once(' ')?;
    (version == env!("CARGO_PKG_VERSION")).then(|| n.trim().parse().ok())?
}

fn settled() {
    if let Some(p) = TRYING.lock().unwrap().take() {
        let _ = std::fs::remove_file(p);
    }
}

unsafe extern "system" fn seen(_: HWND, data: *mut u8, h: Header, _: *mut u8, _: Header, _: RECT, _: RECT, _: HRGN) -> BOOL {
    PICTURE.with_borrow_mut(|p| {
        p.2.clear();
        (p.0, p.1) = (h.width, h.height);
        let row = h.width as usize * 4;
        // Four bytes a pixel, in the order the glass wants them.
        if !data.is_null() && h.stride as usize >= row && h.size >= h.stride as usize * h.height as usize {
            for y in 0..h.height as usize {
                p.2.extend_from_slice(unsafe { std::slice::from_raw_parts(data.add(h.offset as usize + y * h.stride as usize), row) });
            }
        }
    });
    true.into()
}

/// What the glass does not see: our windows, and what other programs lay over everything only to
/// be looked at, such as the numbers of a graphics card. That would lie under our writing.
fn unseen() -> Vec<HWND> {
    unsafe extern "system" fn each(h: HWND, list: LPARAM) -> BOOL {
        let mut b = [0u16; 32];
        let n = unsafe { GetClassNameW(h, &mut b) }.max(0) as usize;
        let class = String::from_utf16_lossy(&b[..n]);
        // Read from Windows' own list, the program that has the window is not asked.
        if unsafe { IsWindowVisible(h) }.as_bool() && (mine(&class) || overlay(&class, WINDOW_EX_STYLE(unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32))) {
            unsafe { (*(list.0 as *mut Vec<HWND>)).push(h) };
        }
        true.into()
    }
    let mut list = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut list as *mut _ as _)) };
    list
}
/// Always on top and open to the mouse everywhere. The buttons on windows are ours and stay.
fn overlay(class: &str, ex: WINDOW_EX_STYLE) -> bool {
    !class.starts_with("Ultra") && ex.contains(WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_LAYERED)
}

/// Our windows, of all parts of the app; the buttons of other windows stay.
fn ours(visible: bool) -> Vec<HWND> {
    unsafe extern "system" fn each(h: HWND, list: LPARAM) -> BOOL {
        let mut b = [0u16; 32];
        let n = unsafe { GetClassNameW(h, &mut b) }.max(0) as usize;
        if mine(&String::from_utf16_lossy(&b[..n])) {
            unsafe { (*(list.0 as *mut Vec<HWND>)).push(h) };
        }
        true.into()
    }
    let mut list = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut list as *mut _ as _)) };
    if visible {
        list.retain(|h: &HWND| unsafe { IsWindowVisible(*h) }.as_bool());
    }
    list
}
fn mine(class: &str) -> bool {
    ["UltraIsland", "UltraBar", "UltraAppMenu", "UltraSearch", "UltraSwitch", "UltraTrash", "UltraDrop", "UltraWidgetPanel"].iter().any(|c| class.starts_with(c))
}

struct Eye {
    host: HWND,
    /// Area and the window that looks at it.
    glasses: Vec<(RECT, HWND)>,
    out: Vec<HWND>,
    /// Areas that wait for a new picture, and when the next one may be taken.
    due: u32,
    next: Option<Instant>,
    /// Pictures in a row without a change.
    same: u32,
    since: Instant,
    /// When to compare next, and how often nothing of ours was found.
    check_at: Instant,
    blind: u32,
    _one: std::sync::MutexGuard<'static, ()>,
}

impl Eye {
    /// `None` when it does not work here; `hides` says so from then on.
    fn open(owner: HWND, areas: &[(RECT, Slot)], alive: &dyn Fn() -> bool) -> Option<Eye> {
        let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        if !alive() {
            return None;
        }
        let mut class = [0u16; 32];
        let n = unsafe { GetClassNameW(owner, &mut class) }.max(0) as usize;
        let mark = crate::data_dir().join(format!("{}.trying", String::from_utf16_lossy(&class[..n])));
        if TRYING.lock().unwrap().is_none() {
            // Once may be chance, such as a computer that was switched off just then. A new version may try again.
            let before = std::fs::read_to_string(&mark).ok().and_then(|v| tries(&v)).unwrap_or(0);
            if before >= 2 {
                hide("the program ended twice while trying it");
                return None;
            }
            let _ = std::fs::write(&mark, format!("{} {}", env!("CARGO_PKG_VERSION"), before + 1));
            *TRYING.lock().unwrap() = Some(mark);
        }
        if !unsafe { MagInitialize() }.as_bool() {
            settled();
            hide("not available");
            return None;
        }
        // From here on dropping it cleans up.
        let mut eye = Eye { host: HWND::default(), glasses: vec![], out: vec![], due: 0, next: None, same: 0, since: Instant::now(), check_at: Instant::now() + Duration::from_secs(3), blind: 0, _one: one };
        let mut error = String::new();
        let mut tries = 0;
        while tries < 4 {
            match eye.prepare(areas) {
                Ok(()) => {
                    if !WORKED.swap(true, Ordering::SeqCst) {
                        crate::log("magnifier: running, windows stay visible to others");
                    }
                    return Some(eye);
                }
                Err(e) => error = e.to_string(),
            }
            if !alive() {
                return None;
            }
            tries += !WORKED.load(Ordering::SeqCst) as u32;
            std::thread::sleep(Duration::from_millis(500));
        }
        drop(eye);
        settled();
        hide(&error);
        None
    }

    fn prepare(&mut self, areas: &[(RECT, Slot)]) -> Result<()> {
        unsafe {
            if self.host.is_invalid() {
                let inst = GetModuleHandleW(None)?;
                self.host = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Static"), w!("Ultra Lens"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None)?;
                for (a, _) in areas {
                    let h = CreateWindowExW(Default::default(), w!("Magnifier"), None, WS_CHILD | WS_VISIBLE, 0, 0, a.right - a.left, a.bottom - a.top, Some(self.host), None, Some(inst.into()), None)?;
                    self.glasses.push((*a, h));
                    if !MagSetImageScalingCallback(h, Some(seen)).as_bool() {
                        return Err(Error::new(E_FAIL, "no pictures"));
                    }
                }
            }
            let mut px = vec![];
            // Areas not in use are a pixel in the corner.
            let used: Vec<_> = (0..self.glasses.len()).filter(|i| self.glasses[*i].0.right - self.glasses[*i].0.left > 8).collect();
            used.into_iter().try_for_each(|i| self.look(i, &mut px))
        }
    }

    fn pump(&self) {
        if self.since.elapsed() > Duration::from_secs(5) {
            settled();
        }
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&m) };
        }
    }

    /// Takes the picture of one area without our windows.
    fn look(&mut self, i: usize, into: &mut Vec<u8>) -> Result<()> {
        let now = unseen();
        if now != self.out || self.next.is_none() {
            self.out = now;
            let mut list = self.out.clone();
            self.glasses.iter().for_each(|g| self.leave_out(g.1, &mut list));
        }
        self.take(i, into)
    }
    fn leave_out(&self, glass: HWND, list: &mut [HWND]) {
        if !unsafe { MagSetWindowFilterList(glass, EXCLUDE, list.len() as i32, list.as_mut_ptr()) }.as_bool() && !REFUSED.swap(true, Ordering::SeqCst) {
            crate::log(&format!("magnifier: refused a list of {}: {}", list.len(), Error::from_thread()));
        }
    }
    fn take(&self, i: usize, into: &mut Vec<u8>) -> Result<()> {
        let (a, h) = self.glasses[i];
        PICTURE.with_borrow_mut(|p| p.2.clear());
        if !unsafe { MagSetWindowSource(h, a) }.as_bool() {
            return Err(Error::from_thread());
        }
        PICTURE.with_borrow_mut(|p| {
            let (w, h) = ((a.right - a.left) as u32, (a.bottom - a.top) as u32);
            if (p.0, p.1) != (w, h) || p.2.len() != w as usize * h as usize * 4 {
                return Err(Error::new(E_UNEXPECTED, format!("picture {}x{} of {w}x{h}, {} bytes", p.0, p.1, p.2.len())));
            }
            std::mem::swap(&mut p.2, into);
            Ok(())
        })
    }

    /// Until it succeeds once, when everything is on the screen: with our windows the picture has to be another.
    /// If it is not, they are not left out and the glass would see itself.
    fn check(&mut self, mask: u32) {
        if CHECKED.load(Ordering::SeqCst) || Instant::now() < self.check_at || self.out.is_empty() {
            return;
        }
        self.check_at = Instant::now() + Duration::from_secs(1);
        settled();
        let differs = (0..self.glasses.len()).filter(|i| mask >> i & 1 != 0).any(|i| {
            let (mut without, mut with) = (vec![], vec![]);
            let ok = self.take(i, &mut without).is_ok();
            // Only the window nobody sees: an empty list may be refused, and then nothing would differ.
            self.leave_out(self.glasses[i].1, &mut [self.host]);
            let ok = ok && self.take(i, &mut with).is_ok();
            self.leave_out(self.glasses[i].1, &mut self.out.clone());
            !ok || with != without
        });
        // One of ours may just be fading or on its way out.
        self.blind += 1;
        if differs {
            CHECKED.store(true, Ordering::SeqCst);
        } else if self.blind >= 4 {
            hide("does not leave our windows out");
        }
    }
}

impl Drop for Eye {
    fn drop(&mut self) {
        unsafe {
            if !self.host.is_invalid() {
                let _ = DestroyWindow(self.host);
            }
            let _ = MagUninitialize();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_out_only_our_glass() {
        assert!(["UltraIsland", "UltraIslandInput", "UltraBar", "UltraBarThumb", "UltraSearch"].iter().all(|c| mine(c)));
        assert!(["UltraFrameStage", "Chrome_WidgetWin_1", "Static"].iter().all(|c| !mine(c)));
    }

    #[test]
    fn leaves_out_what_only_lies_over_everything() {
        let all = WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_LAYERED;
        assert!(overlay("CEF-OSC-WIDGET", all | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW));
        assert!(!overlay("UltraFrame", all));
        // A window that is used, or one that lies among the others.
        assert!(!overlay("Any", WS_EX_TOPMOST | WS_EX_LAYERED) && !overlay("Any", WS_EX_TRANSPARENT | WS_EX_LAYERED));
    }

    #[test]
    fn one_bad_end_is_no_proof() {
        let v = env!("CARGO_PKG_VERSION");
        assert_eq!([tries(v), tries(&format!("{v} 1")), tries(&format!("{v} 2")), tries("0.0.1 2")], [None, Some(1), Some(2), None]);
    }

    #[test]
    fn hides_windows_that_are_not_shown_yet() {
        extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: w!("UltraBarTest"), ..Default::default() });
            let h = CreateWindowExW(WS_EX_TOOLWINDOW, w!("UltraBarTest"), None, WS_POPUP, 0, 0, 9, 9, None, None, None, None).unwrap();
            assert!(ours(false).contains(&h) && !ours(true).contains(&h));
            let _ = DestroyWindow(h);
        }
    }

    #[test]
    fn copies_the_picture_row_by_row() {
        let mut px: Vec<u8> = (0..2 * 12).collect();
        let h = Header { width: 2, height: 2, format: GUID::zeroed(), stride: 12, offset: 0, size: 24 };
        let none = Default::default();
        unsafe { let _ = seen(HWND::default(), px.as_mut_ptr(), h, std::ptr::null_mut(), h, none, none, HRGN::default()); }
        PICTURE.with_borrow(|p| assert_eq!((p.0, p.1, &p.2[..]), (2, 2, &[0, 1, 2, 3, 4, 5, 6, 7, 12, 13, 14, 15, 16, 17, 18, 19][..])));
        let short = Header { size: 20, ..h };
        unsafe { let _ = seen(HWND::default(), px.as_mut_ptr(), short, std::ptr::null_mut(), short, none, none, HRGN::default()); }
        PICTURE.with_borrow(|p| assert!(p.2.is_empty()));
    }
}
