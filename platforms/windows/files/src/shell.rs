//! What the shell of Windows does for us: icons, opening, its own menu, dragging and the clipboard.
use std::{
    cell::RefCell,
    collections::VecDeque,
    path::Path,
    sync::{Condvar, Mutex, Once},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Gdi::*, Imaging::*},
        System::{Com::*, DataExchange::RegisterClipboardFormatW, Memory::*, Ole::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

pub type Res<T> = std::result::Result<T, String>;
pub fn text(e: Error) -> String {
    let m = e.message();
    if m.trim().is_empty() { format!("{:#010x}", e.code().0) } else { m }
}

/// Runs `f` on a thread of its own the way the shell wants its callers. Many of its parts fail elsewhere.
pub fn sta<T: Send + 'static>(f: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    std::thread::spawn(move || unsafe {
        OleInitialize(None).map_err(text)?;
        let r = f();
        OleUninitialize();
        r
    })
    .join()
    .unwrap_or_else(|_| Err("stopped".into()))
}

pub fn take(p: PWSTR) -> String {
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as _)) };
    s
}
pub fn item(path: &str) -> Result<IShellItem> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(path), None) }
}
/// Several things at once, all from the places where they are. What is gone by now is left out.
fn array(paths: &[String]) -> Result<IShellItemArray> {
    unsafe {
        let mut ids = vec![];
        for p in paths {
            let mut id = std::ptr::null_mut();
            if SHParseDisplayName(&HSTRING::from(p), None, &mut id, 0, None).is_ok() {
                ids.push(id as *const _);
            }
        }
        let r = if ids.is_empty() { Err(ERROR_FILE_NOT_FOUND.into()) } else { SHCreateShellItemArrayFromIDLists(&ids) };
        ids.iter().for_each(|p| CoTaskMemFree(Some(*p as _)));
        r
    }
}

// Icons

/// A picture as a BMP with transparency, which the page shows without any decoder of ours.
fn bmp(w: u32, h: u32, px: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(138 + px.len());
    out.extend(b"BM");
    out.extend((138 + px.len() as u32).to_le_bytes());
    out.extend([0; 4]);
    out.extend(138u32.to_le_bytes());
    // BITMAPV5HEADER, rows from the top, four channels by masks
    out.extend(124u32.to_le_bytes());
    out.extend((w as i32).to_le_bytes());
    out.extend((-(h as i32)).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend(3u32.to_le_bytes());
    out.extend((px.len() as u32).to_le_bytes());
    out.extend([0; 16]);
    for m in [0x00ff_0000u32, 0x0000_ff00, 0x0000_00ff, 0xff00_0000, 0x7352_4742] {
        out.extend(m.to_le_bytes());
    }
    out.resize(138, 0);
    out.extend(px);
    out
}

/// Where the wallpaper lies: the picture glass is made of when Windows does not blur by itself.
#[derive(serde::Serialize)]
pub struct Wall {
    path: String,
    colour: String,
    how: &'static str,
    /// The monitor: left, top, width, height.
    screen: [i32; 4],
    /// The page in it.
    at: [i32; 2],
}
pub fn wall(window: isize) -> Res<Wall> {
    sta(move || unsafe {
        let h = HWND(window as _);
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
        let r = m.rcMonitor;
        let mut at = POINT::default();
        let _ = ClientToScreen(h, &mut at);
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).map_err(text)?;
        let [red, green, blue, _] = d.GetBackgroundColor().map_err(text)?.0.to_le_bytes();
        let mut path = String::new();
        for i in 0..d.GetMonitorDevicePathCount().map_err(text)? {
            let Ok(id) = d.GetMonitorDevicePathAt(i) else { continue };
            if d.GetMonitorRECT(PCWSTR(id.0)).is_ok_and(|x| x == r) {
                path = d.GetWallpaper(PCWSTR(id.0)).map(take).unwrap_or_default();
            }
            CoTaskMemFree(Some(id.0 as _));
        }
        let how = match d.GetPosition().map_err(text)? {
            DWPOS_FIT => "fit",
            DWPOS_CENTER | DWPOS_TILE => "center",
            DWPOS_STRETCH => "stretch",
            _ => "fill",
        };
        Ok(Wall { path, colour: format!("#{red:02x}{green:02x}{blue:02x}"), how, screen: [r.left, r.top, r.right - r.left, r.bottom - r.top], at: [at.x, at.y] })
    })
}
/// The wallpaper, small: only its light is needed.
fn wallpaper(path: &str) -> Result<Vec<u8>> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let pic = f.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        pic.GetSize(&mut w, &mut h)?;
        let k = (320.0 / w.max(h).max(1) as f32).min(1.0);
        let (w, h) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
        let small = f.CreateBitmapScaler()?;
        small.Initialize(&pic, w, h, WICBitmapInterpolationModeFant)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&small, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut px = vec![0u8; (w * h * 4) as usize];
        c.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
        Ok(bmp(w, h, &px))
    }
}

/// The same for another window of ours, as a picture any page can show.
pub fn wall_picture(path: String) -> Res<Vec<u8>> {
    sta(move || wallpaper(&path).map_err(text))
}

/// The picture of a file, or only its icon, at most `side` pixels large.
fn picture(path: &str, side: i32, only_icon: bool) -> Result<Vec<u8>> {
    if let Some(p) = path.strip_prefix("wall:") {
        return wallpaper(p);
    }
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        let h = f.GetImage(SIZE { cx: side, cy: side }, if only_icon { SIIGBF_ICONONLY } else { SIIGBF_RESIZETOFIT })?;
        let read = || -> Result<_> {
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let b = wic.CreateBitmapFromHBITMAP(h, HPALETTE::default(), WICBitmapUsePremultipliedAlpha)?;
            let (mut w, mut he) = (0, 0);
            b.GetSize(&mut w, &mut he)?;
            let mut px = vec![0u8; (w * he * 4) as usize];
            b.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
            if px.chunks_exact(4).all(|p| p[3] == 0) {
                px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
            }
            for p in px.chunks_exact_mut(4).filter(|p| p[3] != 0 && p[3] != 255) {
                let a = p[3] as u32;
                (0..3).for_each(|i| p[i] = (p[i] as u32 * 255 / a).min(255) as u8);
            }
            Ok(bmp(w, he, &px))
        };
        let r = read();
        let _ = DeleteObject(h.into());
        r
    }
}

/// The shell sometimes refuses at first, while it is still taking the icon out. What has none gets that of its kind.
fn sure_picture(path: &str, side: i32, only_icon: bool) -> Option<Vec<u8>> {
    if path.starts_with("wall:") {
        return picture(path, side, only_icon).ok();
    }
    for wait in [0, 60, 200] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        if let Ok(b) = picture(path, side, only_icon) {
            return Some(b);
        }
        if !Path::new(path).exists() {
            return None;
        }
    }
    kind_icon(path).ok()
}
fn kind_icon(path: &str) -> Result<Vec<u8>> {
    unsafe {
        let mut i = SHFILEINFOW::default();
        SHGetFileInfoW(&HSTRING::from(path), windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL, Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON | SHGFI_USEFILEATTRIBUTES);
        if i.hIcon.is_invalid() {
            return Err(ERROR_FILE_NOT_FOUND.into());
        }
        let read = || -> Result<_> {
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let b = wic.CreateBitmapFromHICON(i.hIcon)?;
            let (mut w, mut h) = (0, 0);
            b.GetSize(&mut w, &mut h)?;
            let mut px = vec![0u8; (w * h * 4) as usize];
            b.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
            Ok(bmp(w, h, &px))
        };
        let r = read();
        let _ = DestroyIcon(i.hIcon);
        r
    }
}

type Answer = Box<dyn FnOnce(Option<Vec<u8>>) + Send>;
struct Job {
    path: String,
    side: i32,
    only_icon: bool,
    done: Answer,
}
static JOBS: Mutex<VecDeque<Job>> = Mutex::new(VecDeque::new());
static MORE: Condvar = Condvar::new();
/// Pictures are made on a few threads, those asked for last first: they are the ones in view.
pub fn picture_later(path: String, side: i32, only_icon: bool, done: Answer) {
    static START: Once = Once::new();
    START.call_once(|| {
        for _ in 0..4 {
            std::thread::spawn(|| {
                let _ = unsafe { OleInitialize(None) };
                loop {
                    let mut l = JOBS.lock().unwrap();
                    let j = loop {
                        match l.pop_back() {
                            Some(j) => break j,
                            None => l = MORE.wait(l).unwrap(),
                        }
                    };
                    drop(l);
                    (j.done)(sure_picture(&j.path, j.side, j.only_icon));
                }
            });
        }
    });
    JOBS.lock().unwrap().push_back(Job { path, side, only_icon, done });
    MORE.notify_one();
}

/// "PDF document", as Windows calls files of this extension.
pub fn kind(ext: &str) -> String {
    let mut i = SHFILEINFOW::default();
    unsafe { SHGetFileInfoW(&HSTRING::from(format!("x{ext}")), windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL, Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES) };
    String::from_utf16_lossy(&i.szTypeName).trim_end_matches('\0').to_string()
}

// Opening

/// Where a shortcut leads.
pub fn target(link: &str) -> Option<String> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(link), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        let s = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0)?]);
        (!s.is_empty()).then_some(s)
    }
}

/// `verb` is empty for what a double click does. A folder comes back, to be shown by us.
pub fn open(path: &str, verb: &str) -> Res<Option<String>> {
    if verb.is_empty() {
        if Path::new(path).is_dir() {
            return Ok(Some(path.into()));
        }
        if path.to_lowercase().ends_with(".lnk") {
            if let Some(t) = target(path).filter(|t| Path::new(t).is_dir()) {
                return Ok(Some(t));
            }
        }
    }
    execute(path, "", verb).map(|_| None)
}
/// Starts a file, and gives back the process if one was made.
pub fn execute(file: &str, args: &str, verb: &str) -> Res<HANDLE> {
    let (f, a, v) = (HSTRING::from(file), HSTRING::from(args), HSTRING::from(verb));
    let dir = HSTRING::from(Path::new(file).parent().filter(|_| file.contains(":\\") || file.starts_with("\\\\")).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default());
    let mut i = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_NOCLOSEPROCESS | if verb == "properties" { SEE_MASK_INVOKEIDLIST } else { 0 },
        lpFile: PCWSTR(f.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    if !args.is_empty() {
        i.lpParameters = PCWSTR(a.as_ptr());
    }
    if !verb.is_empty() {
        i.lpVerb = PCWSTR(v.as_ptr());
    }
    if !dir.is_empty() {
        i.lpDirectory = PCWSTR(dir.as_ptr());
    }
    match unsafe { ShellExecuteExW(&mut i) } {
        // The user said no to a question of Windows.
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => Err(String::new()),
        r => r.map(|_| i.hProcess).map_err(text),
    }
}

// The menu of Windows, with what other programs have added to it

thread_local!(static MENU: RefCell<Option<IContextMenu3>> = const { RefCell::new(None) });
unsafe extern "system" fn menu_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        if matches!(m, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM | WM_MENUCHAR) {
            // Cloned, as the menu may send messages itself while it answers.
            if let Some(c) = MENU.with_borrow(|c| c.clone()) {
                let mut r = LRESULT(0);
                if c.HandleMenuMsg2(m, w, l, Some(&mut r)).is_ok() {
                    return if m == WM_MENUCHAR { r } else { LRESULT((m != WM_INITMENUPOPUP) as isize) };
                }
            }
        }
        DefSubclassProc(h, m, w, l)
    }
}
/// Shows it at the pointer. Without `paths` it is the menu of the folder itself.
/// Gives back the name of a command that only the window of files can carry out, such as `rename`.
pub fn menu(h: HWND, folder: &str, paths: &[String]) -> Res<String> {
    unsafe {
        let run = || -> Result<String> {
            let c: IContextMenu = if paths.is_empty() { item(folder)?.BindToHandler(None, &BHID_SFViewObject)? } else { array(paths)?.BindToHandler(None, &BHID_SFUIObject)? };
            let m = CreatePopupMenu()?;
            let shown = (|| {
                c.QueryContextMenu(m, 0, 1, 0x7fff, CMF_NORMAL | CMF_CANRENAME | CMF_EXPLORE).ok()?;
                MENU.set(c.cast().ok());
                let _ = SetWindowSubclass(h, Some(menu_proc), 7, 0);
                let mut p = POINT::default();
                GetCursorPos(&mut p)?;
                let _ = SetForegroundWindow(h);
                let n = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, p.x, p.y, h, None).0;
                let _ = RemoveWindowSubclass(h, Some(menu_proc), 7);
                if n <= 0 {
                    return Ok(String::new());
                }
                let mut b = [0u16; 64];
                let _ = c.GetCommandString((n - 1) as usize, GCS_VERBW, None, PSTR(b.as_mut_ptr() as _), b.len() as u32);
                let verb = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]).to_lowercase();
                if matches!(verb.as_str(), "rename" | "delete" | "cut" | "copy" | "paste") {
                    return Ok(verb);
                }
                let id = (n - 1) as usize;
                let i = CMINVOKECOMMANDINFOEX {
                    cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
                    fMask: 0x4000 | CMIC_MASK_PTINVOKE,
                    hwnd: h,
                    lpVerb: PCSTR(id as _),
                    lpVerbW: PCWSTR(id as _),
                    nShow: SW_SHOWNORMAL.0,
                    ptInvoke: p,
                    ..Default::default()
                };
                c.InvokeCommand(&i as *const _ as *const CMINVOKECOMMANDINFO)?;
                Ok(String::new())
            })();
            MENU.set(None);
            let _ = DestroyMenu(m);
            shown
        };
        run().map_err(text)
    }
}
/// A command of the menu by its name, without showing it.
pub fn command(path: &str, verb: PCSTR) -> Res<()> {
    let run = || unsafe {
        let c: IContextMenu = item(path)?.BindToHandler(None, &BHID_SFUIObject)?;
        let m = CreatePopupMenu()?;
        let r = c.QueryContextMenu(m, 0, 1, 0x7fff, CMF_NORMAL).ok().and_then(|_| {
            c.InvokeCommand(&CMINVOKECOMMANDINFO { cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32, lpVerb: verb, nShow: SW_SHOWNORMAL.0, ..Default::default() })
        });
        let _ = DestroyMenu(m);
        r
    };
    run().map_err(text)
}

// Dragging and the clipboard

/// Returns when the user has let go. The window under the pointer does the rest, ours too.
pub fn drag(h: HWND, paths: &[String]) -> Res<()> {
    let run = || unsafe {
        let d: IDataObject = array(paths)?.BindToHandler(None, &BHID_DataObject)?;
        SHDoDragDrop(Some(h), &d, None, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK).map(|_| ())
    };
    run().map_err(text)
}

fn effect_format() -> FORMATETC {
    FORMATETC { cfFormat: unsafe { RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT) } as u16, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 }
}
pub fn clip_set(paths: &[String], cut: bool) -> Res<()> {
    let run = || unsafe {
        let d: IDataObject = array(paths)?.BindToHandler(None, &BHID_DataObject)?;
        let m = GlobalAlloc(GMEM_MOVEABLE, 4)?;
        *(GlobalLock(m) as *mut u32) = if cut { DROPEFFECT_MOVE.0 } else { DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0 };
        let _ = GlobalUnlock(m);
        // The data object owns the memory from here on.
        d.SetData(&effect_format(), &STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: m }, pUnkForRelease: Default::default() }, true)?;
        OleSetClipboard(&d)?;
        OleFlushClipboard()
    };
    run().map_err(text)
}
/// Files in the clipboard, and whether they were cut.
pub fn clip_get() -> Res<(Vec<String>, bool)> {
    let run = || unsafe {
        let d = OleGetClipboard()?;
        let l: IShellItemArray = SHCreateShellItemArrayFromDataObject(&d)?;
        let paths = (0..l.GetCount()?).filter_map(|i| l.GetItemAt(i).ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok().map(take)).collect();
        let mut cut = false;
        if let Ok(mut s) = d.GetData(&effect_format()) {
            let p = GlobalLock(s.u.hGlobal) as *const u32;
            if !p.is_null() {
                cut = *p & DROPEFFECT_MOVE.0 != 0;
                let _ = GlobalUnlock(s.u.hGlobal);
            }
            ReleaseStgMedium(&mut s);
        }
        Result::Ok((paths, cut))
    };
    // Text or a picture there is no error.
    Ok(run().unwrap_or_default())
}
pub fn clip_clear() -> Res<()> {
    unsafe { OleSetClipboard(None) }.map_err(text)
}

/// What only the shell can list, such as computers in the network: name, path, is a folder.
pub fn list(path: &str) -> Res<Vec<(String, String)>> {
    let run = || unsafe {
        let all: IEnumShellItems = item(path)?.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = vec![];
        loop {
            let mut one = [None];
            if all.Next(&mut one, None).is_err() {
                break;
            }
            let Some(i) = one[0].take() else { break };
            if let (Ok(n), Ok(p)) = (i.GetDisplayName(SIGDN_NORMALDISPLAY), i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)) {
                out.push((take(n), take(p)));
            }
        }
        Result::Ok(out)
    };
    run().map_err(text)
}
