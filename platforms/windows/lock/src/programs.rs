//! Programs that can be locked, and which program a window belongs to.
use crate::model::{self, Never};
use serde::Serialize;
use std::{path::Path, sync::OnceLock};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*, Imaging::*},
        System::{Com::{StructuredStorage::PropVariantToStringAlloc, *}, LibraryLoader::*, Threading::*},
        UI::{Shell::{PropertiesSystem::*, *}, WindowsAndMessaging::*},
    },
};

const AUMID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };
const DESCRIPTION: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x0cef7d53_fa64_11d1_a203_0000f81fedee), pid: 3 };
const TARGET: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25), pid: 2 };
const ARGUMENTS: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x436f2667_14e2_4feb_b30a_146c53b5b674), pid: 100 };

pub fn never(key: &str, exe: &str) -> Option<Never> {
    let me = std::env::current_exe().unwrap_or_default();
    model::never(key, exe, &std::env::var("WINDIR").unwrap_or(r"C:\Windows".into()), &me.to_string_lossy(), |p| Path::new(p).exists())
}

/// A window a person works with, not a menu, a hint or a message in the corner.
pub fn is_window(h: HWND) -> bool {
    kind(h) == Some(false)
}
/// The same with whether Windows hides it, as on another desktop.
fn kind(h: HWND) -> Option<bool> {
    unsafe {
        let (style, ex) = (GetWindowLongW(h, GWL_STYLE) as u32, GetWindowLongW(h, GWL_EXSTYLE) as u32);
        if style & WS_CHILD.0 != 0 || !IsWindowVisible(h).as_bool() {
            return None;
        }
        let listed = ex & WS_EX_APPWINDOW.0 != 0;
        if !listed && (ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE).0 != 0 || GetWindow(h, GW_OWNER).is_ok_and(|o| IsWindowVisible(o).as_bool())) {
            return None;
        }
        let (mut cloaked, mut r) = (0u32, RECT::default());
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        let _ = GetWindowRect(h, &mut r);
        (IsIconic(h).as_bool() || r.right - r.left > 60 && r.bottom - r.top > 40).then_some(cloaked != 0)
    }
}

pub fn pid(h: HWND) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
    p
}
fn process_id(p: HANDLE) -> Option<String> {
    type F = unsafe extern "system" fn(HANDLE, *mut u32, *mut u16) -> u32;
    static ASK: OnceLock<Option<F>> = OnceLock::new();
    // Wine does not have it.
    let f = (*ASK.get_or_init(|| unsafe { GetProcAddress(GetModuleHandleW(w!("kernel32.dll")).ok()?, s!("GetApplicationUserModelId")).map(|p| std::mem::transmute::<_, F>(p)) }))?;
    let (mut b, mut n) = ([0u16; 512], 512);
    (unsafe { f(p, &mut n, b.as_mut_ptr()) } == 0).then(|| String::from_utf16_lossy(&b[..n.saturating_sub(1) as usize]))
}
/// Key of the program a process belongs to.
pub fn of_process(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 1024], 1024);
        let exe = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).map(|_| String::from_utf16_lossy(&b[..n as usize])).unwrap_or_default();
        let id = process_id(p);
        let _ = CloseHandle(p);
        model::key(id.as_deref(), &exe)
    }
}
/// Key and exe of the program behind a window. The process is only asked for its name.
pub fn of_window(h: HWND) -> Option<(String, String)> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid(h)).ok()?;
        let (mut b, mut n) = ([0u16; 1024], 1024);
        let exe = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).map(|_| String::from_utf16_lossy(&b[..n as usize])).unwrap_or_default();
        let id = process_id(p);
        let _ = CloseHandle(p);
        // Store apps share one host, only the window says which one it is.
        if exe.to_lowercase().ends_with(r"\applicationframehost.exe") {
            let id = SHGetPropertyStoreForWindow::<IPropertyStore>(h).ok().and_then(|s| {
                let p = PropVariantToStringAlloc(&s.GetValue(&AUMID).ok()?).ok()?;
                Some(take(p))
            });
            return Some((model::key(id.as_deref(), "")?, String::new()));
        }
        Some((model::key(id.as_deref(), &exe)?, exe))
    }
}
pub fn windows() -> Vec<HWND> {
    all_windows().into_iter().filter(|w| !w.1).map(|w| w.0).collect()
}
/// Also those on other desktops, marked with true. Store apps leave hidden windows behind when they
/// are closed, so theirs are not among them.
pub fn all_windows() -> Vec<(HWND, bool)> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        if let Some(away) = kind(h) {
            let mut b = [0u16; 32];
            let n = if away { unsafe { GetClassNameW(h, &mut b) } } else { 0 };
            if String::from_utf16_lossy(&b[..n as usize]) != "ApplicationFrameWindow" {
                unsafe { &mut *(l.0 as *mut Vec<(HWND, bool)>) }.push((h, away));
            }
        }
        true.into()
    }
    let mut v: Vec<(HWND, bool)> = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize)) };
    v
}

fn take(p: PWSTR) -> String {
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as _)) };
    s.trim().to_string()
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Program {
    pub key: String,
    pub name: String,
    pub source: String,
    /// A window of it is open.
    pub open: bool,
    /// `data:` address of its icon, or nothing.
    pub icon: String,
}

/// Everything in Start's list as name, id, file and its arguments.
fn start() -> Result<Vec<(String, String, String, String)>> {
    unsafe {
        let f: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let all: IEnumShellItems = f.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = vec![];
        loop {
            let mut one = [None];
            if all.Next(&mut one, None).is_err() {
                break;
            }
            let Some(i) = one[0].take() else { break };
            if let (Ok(n), Ok(id)) = (i.GetDisplayName(SIGDN_NORMALDISPLAY), i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)) {
                let i = i.cast::<IShellItem2>();
                let get = |k| i.as_ref().ok().and_then(|i| i.GetString(k).ok()).map(take).unwrap_or_default();
                out.push((take(n), take(id), get(&TARGET), get(&ARGUMENTS)));
            }
        }
        Ok(out)
    }
}
fn minor(name: &str) -> bool {
    let n = name.to_lowercase();
    ["uninstall", "odinštal", "readme", "release notes", "documentation", "website", "changelog"].iter().any(|w| n.contains(w))
}
/// Programs that can be locked: those with an open window first, then by name.
fn collect() -> Vec<Program> {
    let mut out: Vec<Program> = vec![];
    for (name, id, exe, args) in start().unwrap_or_else(|e| { crate::log(&format!("programs: {e}")); vec![] }) {
        let exe = model::target(&exe, &args);
        let file = exe.rsplit('\\').next().unwrap_or("").to_lowercase();
        // Web apps would lock the whole browser.
        let web = file.ends_with("_proxy.exe") || args.contains("--app-id=");
        let Some(key) = model::key(Some(&id), &exe).filter(|_| !web && !name.is_empty() && !minor(&name)) else { continue };
        if never(&key, &exe).is_none() && !out.iter().any(|p| p.key == key) {
            out.push(Program { key, name, source: format!("shell:AppsFolder\\{id}"), open: false, icon: String::new() });
        }
    }
    for (key, exe) in windows().into_iter().filter_map(of_window) {
        if let Some(p) = out.iter_mut().find(|p| p.key == key) {
            p.open = true;
        } else if !exe.is_empty() && never(&key, &exe).is_none() {
            let about = || unsafe { SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(&exe), None).and_then(|i| i.GetString(&DESCRIPTION)) }.map(take).ok().filter(|s| !s.is_empty());
            let name = about().unwrap_or_else(|| Path::new(&exe).file_stem().unwrap_or_default().to_string_lossy().into());
            out.push(Program { key, name, source: exe, open: true, icon: String::new() });
        }
    }
    out.sort_by_cached_key(|p| (!p.open, p.name.to_lowercase()));
    out
}
/// On a thread of its own, which the shell wants to be of the old kind.
fn sta<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> std::thread::Result<T> {
    std::thread::spawn(|| {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        f()
    })
    .join()
}
/// A game by where it lies or by the anticheat beside it.
pub fn is_game(exe: &str) -> bool {
    model::key(None, exe).is_some_and(|k| never(&k, exe) == Some(Never::Game))
}
/// The list without icons, which is quicker.
pub fn names() -> Vec<Program> {
    sta(collect).unwrap_or_default()
}
pub fn list() -> Vec<Program> {
    sta(|| {
        let mut l = collect();
        l.iter_mut().for_each(|p| p.icon = address(&p.source));
        l
    })
    .unwrap_or_default()
}
/// Icons for these sources, as addresses for a page.
pub fn addresses(sources: Vec<String>) -> Vec<String> {
    let n = sources.len();
    sta(move || sources.iter().map(|s| address(s)).collect()).unwrap_or(vec![String::new(); n])
}

pub type Pixels = (u32, u32, Vec<u8>);
/// Premultiplied BGRA.
pub fn icon(source: &str, side: i32) -> Result<Pixels> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(source), None)?;
        let h = f.GetImage(SIZE { cx: side, cy: side }, SIIGBF_ICONONLY)?;
        let read = || -> Result<Pixels> {
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let b = wic.CreateBitmapFromHBITMAP(h, HPALETTE::default(), WICBitmapUsePremultipliedAlpha)?;
            let (mut w, mut t) = (0, 0);
            b.GetSize(&mut w, &mut t)?;
            let mut px = vec![0u8; (w * t * 4) as usize];
            b.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
            if px.chunks_exact(4).all(|p| p[3] == 0) {
                px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
            }
            Ok((w, t, px))
        };
        let r = read();
        let _ = DeleteObject(h.into());
        r
    }
}
fn address(source: &str) -> String {
    let Ok((w, h, mut px)) = icon(source, 48) else { return String::new() };
    for p in px.chunks_exact_mut(4).filter(|p| p[3] != 0 && p[3] != 255) {
        let a = p[3] as u32;
        (0..3).for_each(|i| p[i] = (p[i] as u32 * 255 / a).min(255) as u8);
    }
    format!("data:image/bmp;base64,{}", base64(&bmp(w, h, &px)))
}
/// With a header that knows transparency, rows from the top.
fn bmp(w: u32, h: u32, px: &[u8]) -> Vec<u8> {
    let mut out = b"BM".to_vec();
    let long = |out: &mut Vec<u8>, v: &[u32]| v.iter().for_each(|v| out.extend(v.to_le_bytes()));
    long(&mut out, &[138 + px.len() as u32, 0, 138, 124, w, (h as i32).wrapping_neg() as u32, 1 | 32 << 16, 3, px.len() as u32, 0, 0, 0, 0, 0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000, 0x7352_4742]);
    out.resize(138, 0);
    out.extend(px);
    out
}
fn base64(b: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_of_icons() {
        assert_eq!(["", "M", "Ma", "Man"].map(|s| base64(s.as_bytes())), ["", "TQ==", "TWE=", "TWFu"]);
        let b = bmp(1, 2, &[1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!((b.len(), &b[..2], &b[138..], i32::from_le_bytes(b[22..26].try_into().unwrap())), (146, &b"BM"[..], &[1, 2, 3, 4, 5, 6, 7, 8][..], -2));
    }
}
