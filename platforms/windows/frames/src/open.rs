//! Programs that start maximized get an ordinary window instead.
use crate::{keep, probe};
use windows::{
    core::*,
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
};

/// Where the window goes, in the coordinates of the work area. Keeps what the program had unless
/// that is as good as maximized or partly out of reach.
fn place(had: RECT, work: (i32, i32), s: f32) -> RECT {
    let (w, h) = (had.right - had.left, had.bottom - had.top);
    let fits = had.left >= -10 && had.top >= 0 && had.right <= work.0 + 10 && had.bottom <= work.1;
    if fits && w > 200 && h > 150 && (w < work.0 * 9 / 10 || h < work.1 * 9 / 10) {
        return had;
    }
    let dips = |v: f32| (v * s) as i32;
    let (w, h) = ((work.0 * 7 / 10).min(dips(1400.0)), (work.1 * 8 / 10).min(dips(950.0)));
    let (x, y) = ((work.0 - w) / 2, (work.1 - h) / 2);
    RECT { left: x, top: y, right: x + w, bottom: y + h }
}

pub fn shrink(h: HWND) -> Result<()> {
    unsafe {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        GetWindowPlacement(h, &mut p)?;
        let w = probe::monitor(h).rcWork;
        p.rcNormalPosition = place(p.rcNormalPosition, (w.right - w.left, w.bottom - w.top), probe::scale(h));
        p.showCmd = if GetForegroundWindow() == h { SW_SHOWNORMAL.0 } else { SW_SHOWNOACTIVATE.0 } as u32;
        p.flags = WPF_ASYNCWINDOWPLACEMENT;
        keep::transitions(h, false);
        // The other way shows its remembered size for a moment. Wine knows only that one.
        SetWindowPlacement(h, &p).or_else(|_| {
            let r = p.rcNormalPosition;
            ShowWindowAsync(h, SHOW_WINDOW_CMD(p.showCmd as i32)).ok()?;
            SetWindowPos(h, None, w.left + r.left, w.top + r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_sensible_size() {
        let r = |a, b, c, d| RECT { left: a, top: b, right: c, bottom: d };
        assert_eq!(place(r(100, 50, 1300, 900), (3440, 1302), 1.25), r(100, 50, 1300, 900));
        // Remembered as large as the screen, or lying under the dock.
        for had in [r(0, 0, 3440, 1302), r(100, 700, 1300, 1390)] {
            let p = place(had, (3440, 1302), 1.25);
            assert_eq!((p.right - p.left, p.bottom - p.top), (1750, 1041));
            assert!(p.left > 0 && p.top > 0 && p.bottom < 1302);
        }
    }
}
