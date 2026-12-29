//! Reads the part of the desktop behind the island, only when it really changes.
use crate::gfx::{create_device, read_staging, staging};
use std::{
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
        UI::WindowsAndMessaging::PostMessageW,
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

pub fn stop() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
}

/// Areas are in screen pixels and have to lie on one monitor. A process can duplicate
/// a monitor only once, so all windows share this thread. The message carries the index.
pub fn start(hwnd: HWND, msg: u32, areas: Vec<(RECT, Slot)>) {
    let gen = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let hwnd = hwnd.0 as isize;
    std::thread::spawn(move || {
        let alive = || GENERATION.load(Ordering::SeqCst) == gen;
        let mut last_err = HRESULT(0);
        while alive() {
            if let Err(e) = run(HWND(hwnd as _), msg, &areas, &alive) {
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
    st: ID3D11Texture2D,
    src: D3D11_BOX,
    w: u32,
    h: u32,
    last: Vec<u8>,
    cur: Vec<u8>,
}

fn run(hwnd: HWND, msg: u32, areas: &[(RECT, Slot)], alive: &dyn Fn() -> bool) -> Result<()> {
    unsafe {
        let (adapter, output, screen) = find_output(areas[0].0)?;
        let (dev, ctx) = create_device(Some(&adapter.cast()?))?;
        let mut dup = None;
        crate::log("desktop capture: running");
        let mut regions = vec![];
        for (a, _) in areas {
            let (w, h) = ((a.right - a.left) as u32, (a.bottom - a.top) as u32);
            let (x, y) = ((a.left - screen.left) as u32, (a.top - screen.top) as u32);
            regions.push(Region { st: staging(&dev, w, h)?, src: D3D11_BOX { left: x, top: y, front: 0, right: x + w, bottom: y + h, back: 1 }, w, h, last: vec![], cur: vec![] });
        }
        let mut first = true;
        let mut seen = 0;
        while alive() {
            let mask = ACTIVE.load(Ordering::Relaxed);
            if mask == 0 {
                // Nothing of ours may hold the screen while a game takes it over.
                (seen, dup) = (0, None);
                std::thread::sleep(Duration::from_millis(30));
                continue;
            }
            if dup.is_none() {
                // A still desktop sends no frames; a new duplication starts with a full one.
                dup = Some(output.DuplicateOutput(&dev)?);
                first = true;
            } else if !first {
                // Every area is copied with every frame, so one that comes in later has its
                // picture ready. A new duplication here would make the others flicker.
                for (i, r) in regions.iter_mut().enumerate().filter(|r| (mask & !seen) >> r.0 & 1 != 0) {
                    read_staging(&ctx, &r.st, r.w, r.h, &mut r.cur)?;
                    *areas[i].1.lock().unwrap() = Some(r.cur.clone());
                    std::mem::swap(&mut r.cur, &mut r.last);
                    let _ = PostMessageW(Some(hwnd), msg, WPARAM(i), LPARAM(0));
                }
            }
            seen = mask;
            let on = |i: usize| mask >> i & 1 != 0;
            let dup = dup.as_ref().unwrap();
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut res = None;
            match dup.AcquireNextFrame(100, &mut info, &mut res) {
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => continue,
                r => r?,
            }
            // Mouse-only updates carry no new picture.
            let fresh = info.LastPresentTime != 0 || first;
            let read = (|| -> Result<()> {
                if fresh {
                    let tex: ID3D11Texture2D = res.as_ref().ok_or(Error::from(E_FAIL))?.cast()?;
                    for r in &regions {
                        ctx.CopySubresourceRegion(&r.st, 0, 0, 0, 0, &tex, 0, Some(&r.src));
                    }
                    for (_, r) in regions.iter_mut().enumerate().filter(|r| on(r.0)) {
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
                for (i, r) in regions.iter_mut().enumerate().filter(|r| on(r.0)) {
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
