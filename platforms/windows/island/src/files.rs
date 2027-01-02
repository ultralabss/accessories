//! Files in and out: Explorer selection, clipboard, drag and drop, thumbnails.
use std::{
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Gdi::*, Imaging::*},
        System::{
            Com::*,
            DataExchange::*,
            Ole::*,
            SystemServices::MODIFIERKEYS_FLAGS,
            Variant::VARIANT,
        },
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

fn wide(p: &Path) -> HSTRING {
    HSTRING::from_wide(&p.as_os_str().encode_wide().collect::<Vec<_>>())
}

fn paths(items: &IShellItemArray) -> Vec<PathBuf> {
    unsafe {
        (0..items.GetCount().unwrap_or(0))
            .filter_map(|i| {
                let s = items.GetItemAt(i).ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
                let p = PathBuf::from(std::ffi::OsString::from_wide(s.as_wide()));
                CoTaskMemFree(Some(s.0 as _));
                Some(p)
            })
            .collect()
    }
}

/// Files selected in the Explorer window (or on the desktop) that has the focus.
pub fn explorer_selection() -> Vec<PathBuf> {
    unsafe {
        let front = GetForegroundWindow();
        let mut b = [0u16; 32];
        let n = GetClassNameW(front, &mut b) as usize;
        let class = String::from_utf16_lossy(&b[..n]);
        let desktop = matches!(class.as_str(), "Progman" | "WorkerW");
        if !desktop && class != "CabinetWClass" {
            return vec![];
        }
        let selected = |d: IDispatch| -> Result<Vec<PathBuf>> {
            let browser: IShellBrowser = d.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
            // Every tab reports the same window; only the active one is visible.
            if !desktop && !IsWindowVisible(browser.GetWindow()?).as_bool() {
                return Ok(vec![]);
            }
            let view: IFolderView2 = browser.QueryActiveShellView()?.cast()?;
            Ok(paths(&view.GetSelection(false)?))
        };
        let run = || -> Result<Vec<PathBuf>> {
            let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
            if desktop {
                let mut h = 0;
                return selected(all.FindWindowSW(&VARIANT::from(0i32), &VARIANT::default(), SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?);
            }
            for i in 0..all.Count()? {
                let Ok(d) = all.Item(&VARIANT::from(i)) else { continue };
                if d.cast::<IWebBrowserApp>().and_then(|w| w.HWND()).is_ok_and(|h| h.0 as isize == front.0 as isize) {
                    let v = selected(d).unwrap_or_default();
                    if !v.is_empty() {
                        return Ok(v);
                    }
                }
            }
            Ok(vec![])
        };
        run().unwrap_or_else(|e| {
            crate::log(&format!("explorer selection: {e}"));
            vec![]
        })
    }
}

fn hdrop_paths(h: HDROP) -> Vec<PathBuf> {
    unsafe {
        (0..DragQueryFileW(h, u32::MAX, None))
            .map(|i| {
                let mut b = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
                let n = DragQueryFileW(h, i, Some(&mut b)) as usize;
                PathBuf::from(std::ffi::OsString::from_wide(&b[..n]))
            })
            .collect()
    }
}

/// Copied files, or a copied picture such as a screenshot, saved into `dir`.
pub fn from_clipboard(owner: HWND, dir: &Path) -> Vec<PathBuf> {
    unsafe {
        if OpenClipboard(Some(owner)).is_err() {
            return vec![];
        }
        let out = if let Ok(h) = GetClipboardData(CF_HDROP.0 as u32) {
            hdrop_paths(HDROP(h.0))
        } else if let Ok(h) = GetClipboardData(CF_BITMAP.0 as u32) {
            let mut t = [0u16; 32];
            let n = windows::Win32::Globalization::GetTimeFormatEx(PCWSTR::null(), Default::default(), None, w!("HH-mm-ss"), Some(&mut t));
            let base = format!("{} {}", if crate::slovak() { "Obrázok" } else { "Image" }, String::from_utf16_lossy(&t[..(n - 1).max(0) as usize]));
            let _ = std::fs::create_dir_all(dir);
            let p = (1..).map(|i| dir.join(if i == 1 { format!("{base}.png") } else { format!("{base} ({i}).png") })).find(|p| !p.exists()).unwrap();
            match save_png(HBITMAP(h.0), &p) {
                Ok(()) => vec![p],
                Err(e) => {
                    crate::log(&format!("clipboard picture: {e}"));
                    vec![]
                }
            }
        } else {
            vec![]
        };
        let _ = CloseClipboard();
        out
    }
}

fn save_png(h: HBITMAP, to: &Path) -> Result<()> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bmp = wic.CreateBitmapFromHBITMAP(h, HPALETTE::default(), WICBitmapIgnoreAlpha)?;
        let stream = wic.CreateStream()?;
        stream.InitializeFromFilename(&wide(to), GENERIC_WRITE.0)?;
        let enc = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        enc.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or(Error::from(E_FAIL))?;
        frame.Initialize(None)?;
        frame.WriteSource(&bmp, std::ptr::null())?;
        frame.Commit()?;
        enc.Commit()
    }
}

/// Thumbnail or icon as premultiplied BGRA. Needs COM on the calling thread.
pub fn thumbnail(p: &Path, side: i32) -> Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&wide(p), None)?;
        let h = f.GetImage(SIZE { cx: side, cy: side }, SIIGBF_RESIZETOFIT)?;
        let read = || -> Result<_> {
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let bmp = wic.CreateBitmapFromHBITMAP(h, HPALETTE::default(), WICBitmapUsePremultipliedAlpha)?;
            let (mut w, mut he) = (0, 0);
            bmp.GetSize(&mut w, &mut he)?;
            let mut px = vec![0u8; (w * he * 4) as usize];
            bmp.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
            if px.iter().all(|b| *b == 0) {
                return Err(E_FAIL.into());
            }
            if px.chunks_exact(4).all(|p| p[3] == 0) {
                px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
            }
            Ok((w, he, px))
        };
        let r = read();
        let _ = DeleteObject(h.into());
        r
    }
}

/// Lets the user drag these files into another app. Returns when they let go.
pub fn drag_out(hwnd: HWND, files: &[PathBuf]) -> Result<bool> {
    unsafe {
        let mut ids = vec![];
        for f in files {
            let mut id = std::ptr::null_mut();
            if SHParseDisplayName(&wide(f), None, &mut id, 0, None).is_ok() {
                ids.push(id);
            }
        }
        if ids.is_empty() {
            return Ok(false);
        }
        let run = || -> Result<bool> {
            let list: Vec<_> = ids.iter().map(|p| *p as *const _).collect();
            let data: IDataObject = SHCreateShellItemArrayFromIDLists(&list)?.BindToHandler(None, &BHID_DataObject)?;
            // Never offers a move, so the originals always stay where they are.
            Ok(SHDoDragDrop(Some(hwnd), &data, None, DROPEFFECT_COPY | DROPEFFECT_LINK)? != DROPEFFECT_NONE)
        };
        let r = run();
        ids.iter().for_each(|p| CoTaskMemFree(Some(*p as _)));
        r
    }
}

pub fn open(p: &Path) {
    let path = p.to_string_lossy();
    if crate::viewer::view(&path) || crate::text::edit(&path) {
        return;
    }
    unsafe { ShellExecuteW(None, w!("open"), &wide(p), None, None, SW_SHOWNORMAL) };
}

/// Shows a file in its folder.
pub fn reveal(p: &Path) {
    let args = HSTRING::from(format!("/select,\"{}\"", p.display()));
    unsafe { ShellExecuteW(None, None, w!("explorer.exe"), &args, None, SW_SHOWNORMAL) };
}

/// Moves a file this program created to the Recycle Bin.
pub fn recycle(p: &Path) {
    let mut from: Vec<u16> = p.as_os_str().encode_wide().collect();
    from.extend([0, 0]);
    let mut op = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(from.as_ptr()), fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16, ..Default::default() };
    unsafe { SHFileOperationW(&mut op) };
}

pub enum Drop {
    /// Repeated while the pointer moves.
    Over,
    /// Something that is not a file.
    Refused,
    Leave,
    Files(Vec<PathBuf>),
}

/// Accepts files dragged onto a window and hands them to `sink`.
#[implement(IDropTarget)]
pub struct DropTarget {
    sink: fn(Drop),
    ok: std::cell::Cell<bool>,
}

pub fn accept_drops(hwnd: HWND, sink: fn(Drop)) -> Result<()> {
    let t: IDropTarget = DropTarget { sink, ok: Default::default() }.into();
    unsafe { RegisterDragDrop(hwnd, &t) }
}

const HDROP_FORMAT: FORMATETC = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };

impl DropTarget_Impl {
    fn effect(&self, e: *mut DROPEFFECT) {
        if let Some(e) = unsafe { e.as_mut() } {
            // The island only remembers where a file is, which is a link.
            *e = if !self.ok.get() {
                DROPEFFECT_NONE
            } else if e.contains(DROPEFFECT_LINK) {
                DROPEFFECT_LINK
            } else {
                *e & DROPEFFECT_COPY
            };
        }
    }
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        self.ok.set(d.as_ref().is_some_and(|d| unsafe { d.QueryGetData(&HDROP_FORMAT) } == S_OK));
        self.effect(e);
        (self.sink)(if self.ok.get() { Drop::Over } else { Drop::Refused });
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        self.effect(e);
        if self.ok.get() {
            (self.sink)(Drop::Over);
        }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        (self.sink)(Drop::Leave);
        Ok(())
    }
    fn Drop(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        self.effect(e);
        if let Some(d) = d.as_ref().filter(|_| self.ok.get()) {
            unsafe {
                let mut m = d.GetData(&HDROP_FORMAT)?;
                let files = hdrop_paths(HDROP(m.u.hGlobal.0));
                ReleaseStgMedium(&mut m);
                (self.sink)(Drop::Files(files));
            }
        }
        Ok(())
    }
}
