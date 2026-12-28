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
pub type Slot = Arc<Mutex<Option<Vec<u8>>>>;

pub fn stop() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
}

/// `area` is in screen pixels and has to lie on one monitor.
pub fn start(hwnd: HWND, msg: u32, area: RECT, slot: Slot) {
    let gen = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let hwnd = hwnd.0 as isize;
    std::thread::spawn(move || {
        let alive = || GENERATION.load(Ordering::SeqCst) == gen;
        let mut last_err = HRESULT(0);
        while alive() {
            if let Err(e) = run(HWND(hwnd as _), msg, area, &slot, &alive) {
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

fn run(hwnd: HWND, msg: u32, area: RECT, slot: &Slot, alive: &dyn Fn() -> bool) -> Result<()> {
    unsafe {
        let (adapter, output, screen) = find_output(area)?;
        let (dev, ctx) = create_device(Some(&adapter.cast()?))?;
        let dup = output.DuplicateOutput(&dev)?;
        crate::log("desktop capture: running");
        let (w, h) = ((area.right - area.left) as u32, (area.bottom - area.top) as u32);
        let (x, y) = ((area.left - screen.left) as u32, (area.top - screen.top) as u32);
        let st = staging(&dev, w, h)?;
        let region = D3D11_BOX { left: x, top: y, front: 0, right: x + w, bottom: y + h, back: 1 };
        let (mut last, mut cur) = (Vec::new(), Vec::new());
        while alive() {
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut res = None;
            match dup.AcquireNextFrame(1000, &mut info, &mut res) {
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => continue,
                r => r?,
            }
            // Mouse-only updates carry no new picture.
            let fresh = info.LastPresentTime != 0 || last.is_empty();
            let read = (|| -> Result<bool> {
                if !fresh {
                    return Ok(false);
                }
                let tex: ID3D11Texture2D = res.as_ref().ok_or(Error::from(E_FAIL))?.cast()?;
                ctx.CopySubresourceRegion(&st, 0, 0, 0, 0, &tex, 0, Some(&region));
                read_staging(&ctx, &st, w, h, &mut cur)?;
                Ok(true)
            })();
            drop(res);
            dup.ReleaseFrame()?;
            // Our own redraws also wake us up, but leave these pixels untouched.
            if read? && cur != last {
                *slot.lock().unwrap() = Some(cur.clone());
                std::mem::swap(&mut cur, &mut last);
                let _ = PostMessageW(Some(hwnd), msg, WPARAM(0), LPARAM(0));
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        Ok(())
    }
}
