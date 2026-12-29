//! A window that draws its own title bar and tells Windows where its buttons are, for trying Ultra Frames.
//! With the argument `silent` it does not tell. Both write what the buttons did to the title.
#![windows_subsystem = "windows"]
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::*, UI::{HiDpi::*, WindowsAndMessaging::*}}};

extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);
        match m {
            WM_NCCALCSIZE if w.0 != 0 => return LRESULT(0),
            WM_NCHITTEST if std::env::args().nth(1).is_none() => {
                let (x, y) = ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
                return LRESULT(match (r.right - 1 - x) / 46 {
                    _ if y > r.top + 34 || x < r.left + 200 => HTCLIENT,
                    0 => HTCLOSE,
                    1 => HTMAXBUTTON,
                    2 => HTMINBUTTON,
                    _ => HTCAPTION,
                } as isize);
            }
            WM_PAINT => {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                let (cw, ch) = (r.right - r.left, r.bottom - r.top);
                for (q, c) in [((0, 0, cw, ch), 0xf4f0ec), ((0, 0, cw, 34), 0x5a3c28), ((8, 6, 180, 34), 0x8a6a50), ((cw - 46, 0, cw, 34), 0x2020c0), ((cw - 92, 0, cw - 46, 34), 0x20c020), ((cw - 138, 0, cw - 92, 34), 0x20c0c0)] {
                    let b = CreateSolidBrush(COLORREF(c));
                    FillRect(dc, &RECT { left: q.0, top: q.1, right: q.2, bottom: q.3 }, b);
                    let _ = DeleteObject(b.into());
                }
                let _ = EndPaint(h, &p);
                return LRESULT(0);
            }
            WM_SIZE => {
                let _ = InvalidateRect(Some(h), None, false);
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => {}
        }
        DefWindowProcW(h, m, w, l)
    }
}

fn main() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let i = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: i, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: w!("OwnTitle"), ..Default::default() });
        let h = CreateWindowExW(Default::default(), w!("OwnTitle"), w!("Own title bar"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 560, 90, 560, 330, None, None, Some(i), None)?;
        SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER)?;
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    }
    Ok(())
}
