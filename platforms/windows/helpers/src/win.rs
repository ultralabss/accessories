//! Questions about windows of other programs.
use windows::{
    core::PWSTR,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::Threading::*,
        UI::WindowsAndMessaging::*,
    },
};

pub fn hwnd(h: isize) -> HWND {
    HWND(h as _)
}
pub fn alive(h: isize) -> bool {
    unsafe { IsWindow(Some(hwnd(h))) }.as_bool()
}
pub fn owner(h: isize) -> (u32, u32) {
    let mut pid = 0;
    let tid = unsafe { GetWindowThreadProcessId(hwnd(h), Some(&mut pid)) };
    (tid, pid)
}
pub fn class(h: isize) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd(h), &mut b) }.max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}
/// Path of a program, in lower case.
pub fn path(pid: u32) -> Option<String> {
    unsafe {
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        ok.then(|| String::from_utf16_lossy(&b[..n as usize]).to_lowercase())
    }
}
pub fn rect(h: isize) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd(h), &mut r) }.ok().map(|_| r)
}
pub fn zoomed(h: isize) -> bool {
    unsafe { IsZoomed(hwnd(h)) }.as_bool()
}
pub fn iconic(h: isize) -> bool {
    unsafe { IsIconic(hwnd(h)) }.as_bool()
}
fn monitor(h: isize) -> Option<RECT> {
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(MonitorFromWindow(hwnd(h), MONITOR_DEFAULTTONEAREST), &mut m) }.as_bool().then_some(m.rcMonitor)
}
/// A game or a video: covers its monitor and is not a window with a title bar.
pub fn full(h: isize) -> bool {
    let (Some(r), Some(m)) = (rect(h), monitor(h)) else { return false };
    let title = unsafe { GetWindowLongW(hwnd(h), GWL_STYLE) } as u32 & WS_CAPTION.0 == WS_CAPTION.0;
    !iconic(h) && r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom && !(title && zoomed(h)) && !shell(&class(h))
}
/// Parts of Windows itself and our own, which never count as programs.
pub fn shell(class: &str) -> bool {
    matches!(
        class,
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "NotifyIconOverflowWindow" | "TopLevelWindowForOverflowXamlIsland" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame" | "TaskSwitcherWnd" | "ForegroundStaging" | "#32768"
    ) || class.starts_with("Ultra")
}
/// The windows of programs, front one first, also those on other virtual desktops.
pub fn programs() -> Vec<isize> {
    extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL {
        unsafe {
            let v = &mut *(l.0 as *mut Vec<isize>);
            let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
            // 1 is a program that hides itself, such as a sleeping one from the Store.
            if IsWindowVisible(h).as_bool() && ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) == 0 && cloaked & 1 == 0 && GetWindowTextLengthW(h) > 0 && !shell(&class(h.0 as isize)) {
                v.push(h.0 as isize);
            }
        }
        true.into()
    }
    let mut v: Vec<isize> = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize)) };
    v
}
/// The games of Riot come with an anticheat in the kernel; they are left alone completely.
pub fn guarded(path: &str) -> bool {
    ["\\riot games\\", "\\riot vanguard\\", "valorant"].iter().any(|t| path.contains(t))
}
