//! The icons of the desktop, through the interfaces Windows offers to other programs (`IFolderView2`).
//! Nothing is loaded into Explorer.
use crate::{
    config::Edge,
    layout::{Grid, Layout, Rect, Snapshot, AUTO_ARRANGE, SNAP},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::Com::*,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::Common::ITEMIDLIST, Shell::*, WindowsAndMessaging::*},
    },
};

/// An item identifier that frees itself.
pub struct Id(pub *mut ITEMIDLIST);
impl Drop for Id {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0 as _)) };
    }
}
pub fn text(p: PWSTR) -> String {
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as _)) };
    s
}

pub struct View {
    v: Icons,
    pub hwnd: HWND,
}

/// Positions are in real pixels.
pub fn aware() {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}
pub fn aware_thread() {
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}
pub fn screen() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) }
}
pub fn class(h: HWND) -> String {
    let mut b = [0; 64];
    let n = unsafe { GetClassNameW(h, &mut b) } as usize;
    String::from_utf16_lossy(&b[..n])
}
/// The user is at the desktop, so icons may be moving.
pub fn in_front() -> bool {
    cfg!(feature = "fake") || matches!(class(unsafe { GetForegroundWindow() }).as_str(), "Progman" | "WorkerW")
}

unsafe extern "system" fn monitor(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
    unsafe {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(m, &mut i).as_bool() {
            let out = &mut *(l.0 as *mut Vec<(bool, HMONITOR, RECT)>);
            out.push((i.dwFlags & MONITORINFOF_PRIMARY != 0, m, i.rcWork));
        }
    }
    true.into()
}

#[cfg(not(feature = "fake"))]
use windows::Win32::System::Variant::VARIANT as Variant;
#[cfg(not(feature = "fake"))]
type Icons = IFolderView2;
#[cfg(feature = "fake")]
type Icons = crate::fake::Icons;

impl View {
    #[cfg(feature = "fake")]
    pub fn open() -> Result<View> {
        Ok(View { v: crate::fake::Icons::open()?, hwnd: unsafe { GetDesktopWindow() } })
    }
    #[cfg(not(feature = "fake"))]
    pub fn open() -> Result<View> {
        unsafe {
            let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
            let mut h = 0;
            let d = all.FindWindowSW(&Variant::from(CSIDL_DESKTOP as i32), &Variant::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
            let b: IShellBrowser = d.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
            Self::of(&b.QueryActiveShellView()?)
        }
    }
    #[cfg_attr(feature = "fake", allow(dead_code))]
    #[allow(clippy::useless_conversion)]
    pub fn of(s: &IShellView) -> Result<View> {
        Ok(View { v: s.cast::<IFolderView2>()?.into(), hwnd: unsafe { s.GetWindow() }? })
    }
    pub fn count(&self) -> Result<i32> {
        unsafe { self.v.ItemCount(SVGIO_ALLVIEW) }
    }
    /// Every icon with its full name. One that vanishes meanwhile is left out.
    pub fn items(&self) -> Result<Vec<(Id, String)>> {
        let mut out = vec![];
        for i in 0..self.count()? {
            unsafe {
                let Ok(p) = self.v.Item(i) else { continue };
                let id = Id(p);
                if let Ok(n) = SHGetNameFromIDList(id.0, SIGDN_DESKTOPABSOLUTEPARSING) {
                    out.push((id, text(n)));
                }
            }
        }
        Ok(out)
    }
    fn at(&self, items: &[(Id, String)]) -> Layout {
        items.iter().filter_map(|(id, n)| unsafe { self.v.GetItemPosition(id.0) }.ok().map(|p| (n.clone(), (p.x, p.y)))).collect()
    }
    pub fn flags(&self) -> Result<u32> {
        Ok(unsafe { self.v.GetCurrentFolderFlags()? } & (AUTO_ARRANGE | SNAP))
    }
    pub fn snapshot(&self) -> Result<Snapshot> {
        Ok(Snapshot { screen: screen(), flags: self.flags()?, at: self.at(&self.items()?) })
    }

    /// For the log: how this Windows measures its desktop.
    pub fn describe(&self) -> String {
        let (mut cell, mut mode, mut icon) = (POINT::default(), FOLDERVIEWMODE::default(), 0);
        unsafe {
            let _ = self.v.GetSpacing(&mut cell);
            let _ = self.v.GetViewModeAndIconSize(&mut mode, &mut icon);
        }
        let first: Vec<_> = self.snapshot().map(|s| s.at.into_values().take(4).collect()).unwrap_or_default();
        format!("screen {:?}, {:?} icons of {icon} px, cell {}x{}, switches {:?}, some at {first:?}", screen(), self.count(), cell.x, cell.y, self.flags())
    }

    /// The places of our widgets, which note them for us.
    pub fn widgets(&self) -> Vec<Rect> {
        if unsafe { FindWindowW(w!("UltraWidgets"), None) }.is_err() {
            return vec![];
        }
        let s = std::fs::read_to_string(crate::data_dir().join("widgets.areas.txt")).unwrap_or_default();
        s.lines()
            .filter_map(|l| {
                let n: Vec<i32> = l.split('\t').filter_map(|n| n.parse().ok()).collect();
                let [left, top, right, bottom] = n[..] else { return None };
                let mut p = POINT { x: left, y: top };
                let _ = unsafe { ScreenToClient(self.hwnd, &mut p) };
                Some(Rect { left: p.x, top: p.y, right: p.x + right - left, bottom: p.y + bottom - top })
            })
            .collect()
    }
    /// The part of the desktop where icons are not covered by the bars.
    pub fn grid(&self, dock: Option<(Edge, i32)>) -> Result<Grid> {
        let mut all: Vec<(bool, HMONITOR, RECT)> = vec![];
        let (mut cell, mut mode, mut icon) = (POINT::default(), FOLDERVIEWMODE::default(), 48);
        unsafe {
            let _ = EnumDisplayMonitors(None, None, Some(monitor), LPARAM(&mut all as *mut _ as _));
            self.v.GetSpacing(&mut cell)?;
            self.v.GetViewModeAndIconSize(&mut mode, &mut icon)?;
        }
        all.sort_by_key(|m| (!m.0, m.2.left, m.2.top));
        let areas: Vec<_> = all
            .iter()
            .map(|(main, m, r)| {
                let mut p = POINT { x: r.left, y: r.top };
                let _ = unsafe { ScreenToClient(self.hwnd, &mut p) };
                let mut a = Rect { left: p.x, top: p.y, right: p.x + r.right - r.left, bottom: p.y + r.bottom - r.top };
                if let Some((edge, size)) = dock.filter(|_| *main) {
                    let (mut x, mut y) = (96, 96);
                    let _ = unsafe { GetDpiForMonitor(*m, MDT_EFFECTIVE_DPI, &mut x, &mut y) };
                    // The dock's own padding and its distance from the edge.
                    let d = (size + 32) * y as i32 / 96;
                    match edge {
                        Edge::Left => a.left += d,
                        Edge::Right => a.right -= d,
                        Edge::Bottom => a.bottom -= d,
                    }
                }
                a
            })
            .collect();
        Ok(Grid::new(&areas, (cell.x, cell.y), icon))
    }

    /// Moves the icons of `to`, then sets Windows' own switches to `flags`.
    /// Both are off during the move, or Windows would push the icons elsewhere.
    pub fn place(&self, to: &Layout, flags: u32) -> Result<usize> {
        let items = self.items()?;
        let now = self.at(&items);
        let moved: Vec<_> = items.iter().filter_map(|(id, n)| to.get(n).filter(|p| now.get(n) != Some(p)).map(|p| (id.0 as *const ITEMIDLIST, POINT { x: p.0, y: p.1 }))).collect();
        let both = AUTO_ARRANGE | SNAP;
        unsafe {
            if !moved.is_empty() {
                if self.flags()? != 0 {
                    self.v.SetCurrentFolderFlags(both, 0)?;
                }
                let (ids, points): (Vec<_>, Vec<_>) = moved.into_iter().unzip();
                let r = self.v.SelectAndPositionItems(ids.len() as u32, ids.as_ptr(), Some(points.as_ptr()), SVSI_POSITIONITEM.0 as u32);
                self.v.SetCurrentFolderFlags(both, flags)?;
                r?;
                let now = self.at(&items);
                let off = to.iter().filter(|(n, p)| now.get(*n).is_some_and(|q| (p.0 - q.0).abs() > 2 || (p.1 - q.1).abs() > 2)).count();
                if off > 0 {
                    crate::log(&format!("Windows put {off} of {} elsewhere", to.len()));
                }
                return Ok(ids.len());
            }
            if self.flags()? != flags {
                self.v.SetCurrentFolderFlags(both, flags)?;
            }
        }
        Ok(0)
    }

    /// A name is being typed or something is held with the mouse; moving icons now would end that.
    pub fn busy(&self) -> bool {
        unsafe {
            let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            if cfg!(feature = "fake") {
                return false;
            }
            let typing = GetGUIThreadInfo(GetWindowThreadProcessId(self.hwnd, None), &mut g).is_ok() && class(g.hwndFocus).eq_ignore_ascii_case("Edit");
            typing || [VK_LBUTTON, VK_RBUTTON].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0)
        }
    }
}
