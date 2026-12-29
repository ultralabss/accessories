//! Stands in for the desktop of Explorer, for tests in Wine: `ULTRA_TEST_SHELL=FakeShell`. Wine cannot read menus
//! of other processes and does not report them, so it runs inside of the bar and `deskmenu.rs` looks for them.

use windows::{
    core::*,
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
};
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let s = HMENU(w.0 as _);
        if m == WM_INITMENUPOPUP && GetMenuItemCount(Some(s)) == 1 && GetMenuItemID(s, 0) == 20 {
            for (i, t) in [(21, w!("&Folder")), (22, w!("Shortcut")), (23, w!("Text Document"))] {
                let _ = AppendMenuW(s, MF_STRING, i, t);
            }
            let d = CreatePopupMenu().unwrap();
            let _ = AppendMenuW(d, MF_STRING, 31, w!("Deep one"));
            let _ = AppendMenuW(s, MF_POPUP, d.0 as usize, w!("More"));
        }
        if m == WM_RBUTTONUP || m == WM_CONTEXTMENU {
            let sub = |v: &[(usize, PCWSTR)]| {
                let x = CreatePopupMenu().unwrap();
                for (i, t) in v {
                    AppendMenuW(x, if t.is_null() { MF_SEPARATOR } else { MF_STRING }, *i, *t).unwrap();
                }
                x
            };
            let sort = sub(&[
                (40, w!("None")),
                (41, w!("Snap to Grid")),
                (0, PCWSTR::null()),
                (42, w!("Name")),
                (43, w!("Kind")),
                (44, w!("Date Last Opened")),
                (45, w!("Date Added")),
                (46, w!("Date Modified")),
                (47, w!("Date Created")),
                (48, w!("Size")),
                (49, w!("Tags")),
                (0, PCWSTR::null()),
                (50, w!("A-Z")),
                (51, w!("Z-A")),
            ]);
            let _ = CheckMenuItem(sort, 40, MF_CHECKED.0);
            let view = sub(&[(60, w!("Large icons")), (61, w!("Medium icons"))]);
            let twin = sub(&[(70, w!("Name"))]);
            let new = sub(&[(20, w!("Loading"))]);
            let menu = CreatePopupMenu().unwrap();
            for (x, t) in [(sort, w!("Sort By")), (view, w!("View")), (twin, w!("Sort by"))] {
                AppendMenuW(menu, MF_POPUP, x.0 as usize, t).unwrap();
            }
            AppendMenuW(menu, MF_STRING, 2, w!("Refresh")).unwrap();
            AppendMenuW(menu, MF_SEPARATOR, 0, None).unwrap();
            AppendMenuW(menu, MF_STRING | MF_GRAYED, 3, w!("Paste")).unwrap();
            AppendMenuW(menu, MF_STRING, 4, w!("NVIDIA Control Panel")).unwrap();
            AppendMenuW(menu, MF_SEPARATOR, 0, None).unwrap();
            AppendMenuW(menu, MF_POPUP, new.0 as usize, w!("New")).unwrap();
            AppendMenuW(menu, MF_SEPARATOR, 0, None).unwrap();
            AppendMenuW(menu, MF_STRING, 5, w!("Display settings")).unwrap();
            AppendMenuW(menu, MF_STRING, 6, w!("Personalize")).unwrap();
            let dc = GetDC(None);
            for (pos, c) in [(6, 0x40c040u32), (10, 0xe09030), (11, 0x4060f0)] {
                let (mem, b) = (CreateCompatibleDC(Some(dc)), CreateCompatibleBitmap(dc, 16, 16));
                let o = SelectObject(mem, b.into());
                FillRect(
                    mem,
                    &RECT {
                        left: 0,
                        top: 0,
                        right: 16,
                        bottom: 16,
                    },
                    CreateSolidBrush(COLORREF(c)),
                );
                SelectObject(mem, o);
                SetMenuItemInfoW(
                    menu,
                    pos,
                    true,
                    &MENUITEMINFOW {
                        cbSize: size_of::<MENUITEMINFOW>() as u32,
                        fMask: MIIM_BITMAP,
                        hbmpItem: b,
                        ..Default::default()
                    },
                )
                .unwrap();
            }
            let mut p = POINT::default();
            GetCursorPos(&mut p).unwrap();
            if m == WM_CONTEXTMENU {
                p = POINT {
                    x: (l.0 & 0xffff) as i32,
                    y: (l.0 >> 16) as i32,
                };
            }
            let _ = SetForegroundWindow(h);
            let n = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, h, None);
            crate::log(&format!("stand-in: chosen {}", n.0));
            return LRESULT(0);
        }
        if m == WM_PAINT {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            for y in 0..30 {
                for x in 0..40 {
                    FillRect(
                        dc,
                        &RECT {
                            left: x * 40,
                            top: y * 40,
                            right: x * 40 + 40,
                            bottom: y * 40 + 40,
                        },
                        CreateSolidBrush(COLORREF(
                            ((x * 6) as u32) | (((y * 7) as u32) << 8) | (if (x + y) % 2 == 0 { 0x900000 } else { 0x500000 }),
                        )),
                    );
                }
            }
            let _ = EndPaint(h, &ps);
            return LRESULT(0);
        }
        DefWindowProcW(h, m, w, l)
    }
}
pub fn main() {
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc),
            lpszClassName: w!("FakeShell"),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap(),
            ..Default::default()
        });
        CreateWindowExW(
            WS_EX_NOACTIVATE,
            w!("FakeShell"),
            None,
            WS_POPUP | WS_VISIBLE,
            0,
            0,
            1270,
            890,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            DispatchMessageW(&m);
        }
    }
}
