//! Where a finished picture goes: a file, the clipboard, the island.
use crate::paint::Picture;
use std::{
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Imaging::*,
        System::{Com::*, DataExchange::*, Memory::*, SystemInformation::GetLocalTime},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

const DIB: u32 = 8;
const TEXT: u32 = 13;
const HDROP: u32 = 15;

fn wide(p: &Path) -> HSTRING {
    HSTRING::from_wide(&p.as_os_str().encode_wide().collect::<Vec<_>>())
}
fn wic() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

/// The picture as a PNG file in memory.
pub fn png(p: &Picture) -> Result<Vec<u8>> {
    unsafe {
        let wic = wic()?;
        let out = SHCreateMemStream(None).ok_or(Error::from(E_FAIL))?;
        let enc = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        enc.Initialize(&out, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        enc.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or(Error::from(E_FAIL))?;
        frame.Initialize(None)?;
        let (w, h) = (p.w as u32, p.h as u32);
        // Without a fourth channel where it says nothing.
        let holes = p.px.chunks_exact(4).any(|c| c[3] != 255);
        let bmp = wic.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppBGRA, w * 4, &p.px)?;
        frame.SetSize(w, h)?;
        let mut kind = if holes { GUID_WICPixelFormat32bppBGRA } else { GUID_WICPixelFormat24bppBGR };
        frame.SetPixelFormat(&mut kind)?;
        let src: IWICBitmapSource = if kind == GUID_WICPixelFormat32bppBGRA { bmp.cast()? } else { WICConvertBitmapSource(&kind, &bmp)? };
        frame.WriteSource(&src, std::ptr::null())?;
        frame.Commit()?;
        enc.Commit()?;
        let n = {
            let mut s = STATSTG::default();
            out.Stat(&mut s, STATFLAG_NONAME)?;
            s.cbSize as usize
        };
        out.Seek(0, STREAM_SEEK_SET, None)?;
        let mut v = vec![0u8; n];
        let mut got = 0;
        out.Read(v.as_mut_ptr() as _, n as u32, Some(&mut got)).ok()?;
        v.truncate(got as usize);
        Ok(v)
    }
}

/// Any picture Windows can read.
pub fn read(data: &[u8]) -> Result<Picture> {
    unsafe {
        let wic = wic()?;
        let s = SHCreateMemStream(Some(data)).ok_or(Error::from(E_FAIL))?;
        let f = wic.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let c = WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGRA, &f)?;
        let (mut w, mut h) = (0, 0);
        c.GetSize(&mut w, &mut h)?;
        let mut px = vec![0; w as usize * h as usize * 4];
        c.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
        Ok(Picture { at: (0, 0), w: w as i32, h: h as i32, px })
    }
}

/// Its width and height, without reading the rest.
pub fn size(data: &[u8]) -> Result<(u32, u32)> {
    unsafe {
        let s = SHCreateMemStream(Some(data)).ok_or(Error::from(E_FAIL))?;
        let f = wic()?.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        f.GetSize(&mut w, &mut h)?;
        Ok((w, h))
    }
}

fn known(id: &GUID, sub: &str) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_CREATE, None).ok()?;
        let d = PathBuf::from(std::ffi::OsString::from_wide(p.as_wide())).join(sub);
        CoTaskMemFree(Some(p.0 as _));
        std::fs::create_dir_all(&d).ok().map(|_| d)
    }
}
/// The folder where Windows puts screenshots too; it is made if there is none.
fn folder() -> Option<PathBuf> {
    known(&FOLDERID_Screenshots, "")
}
/// Where a new video goes.
pub fn film() -> Result<PathBuf> {
    let dir = known(&FOLDERID_Videos, crate::t("Nahrávky obrazovky", "Screen recordings")).ok_or(Error::from(E_ACCESSDENIED))?;
    Ok(free_as(&dir, &stamped(crate::t("Video", "Video")), "mp4"))
}
/// Pictures the user does not want to keep, so that they can still be dragged and changed.
fn passing() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Ultra Accessories").join("shots");
    let _ = std::fs::create_dir_all(&d);
    d
}
/// Throws those away after a day.
pub fn tidy() {
    let old = |m: std::fs::Metadata| m.modified().ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|d| d > Duration::from_secs(86400));
    for f in std::fs::read_dir(passing()).into_iter().flatten().flatten() {
        if f.metadata().is_ok_and(old) {
            let _ = std::fs::remove_file(f.path());
        }
    }
}
/// A name nothing has yet.
fn name(keep: bool) -> PathBuf {
    let dir = if keep { folder() } else { None }.unwrap_or_else(passing);
    free(&dir, &stamped(crate::t("Snímka", "Screenshot")))
}
fn stamped(what: &str) -> String {
    let (t, at) = (unsafe { GetLocalTime() }, crate::t("o", "at"));
    format!("{what} {}-{:02}-{:02} {at} {:02}.{:02}.{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}
/// `base.png`, or with a number when there is one already.
pub fn free(dir: &Path, base: &str) -> PathBuf {
    free_as(dir, base, "png")
}
fn free_as(dir: &Path, base: &str, kind: &str) -> PathBuf {
    (1..).map(|i| dir.join(if i == 1 { format!("{base}.{kind}") } else { format!("{base} ({i}).{kind}") })).find(|p| !p.exists()).unwrap()
}

/// Where a changed picture is saved: over a screenshot of ours, but beside any other file, which
/// is never overwritten. One that was not to be kept goes to the screenshots now.
pub fn place(from: &Path, more: bool) -> PathBuf {
    goes(from, more, &passing(), folder())
}
fn goes(from: &Path, more: bool, passing: &Path, folder: Option<PathBuf>) -> PathBuf {
    let dir = from.parent().unwrap_or(Path::new(""));
    let base = from.file_stem().unwrap_or_default().to_string_lossy();
    if dir == passing {
        return free(folder.as_deref().unwrap_or(passing), &base);
    }
    let ours = folder.is_some_and(|f| f == dir) && from.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
    if ours && !more { from.to_path_buf() } else { free(dir, &base) }
}
/// The old file stays whole if the disk is full.
pub fn write(to: &Path, png: &[u8]) -> std::io::Result<()> {
    let part = to.with_extension("png.part");
    std::fs::write(&part, png).and_then(|_| std::fs::rename(&part, to)).inspect_err(|_| drop(std::fs::remove_file(&part)))?;
    appeared(to);
    Ok(())
}
/// The folder shows a new file at once.
pub fn appeared(p: &Path) {
    unsafe { SHChangeNotify(SHCNE_CREATE, SHCNF_PATHW, Some(wide(p).as_ptr() as _), None) };
}
pub fn save(png: &[u8], keep: bool) -> Result<PathBuf> {
    let p = name(keep);
    write(&p, png)?;
    Ok(p)
}

/// Memory Windows takes over.
fn global(parts: &[&[u8]]) -> Result<HGLOBAL> {
    unsafe {
        let m = GlobalAlloc(GMEM_MOVEABLE, parts.iter().map(|p| p.len()).sum())?;
        let mut to = GlobalLock(m) as *mut u8;
        for p in parts {
            std::ptr::copy_nonoverlapping(p.as_ptr(), to, p.len());
            to = to.add(p.len());
        }
        let _ = GlobalUnlock(m);
        Ok(m)
    }
}
fn clip(all: &[(u32, HGLOBAL)]) -> Result<()> {
    unsafe {
        // Another program may be reading it just now.
        let mut open = OpenClipboard(None);
        for _ in 0..20 {
            if open.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
            open = OpenClipboard(None);
        }
        open?;
        let _ = EmptyClipboard();
        let r = all.iter().try_for_each(|(f, m)| SetClipboardData(*f, Some(HANDLE(m.0))).map(drop));
        let _ = CloseClipboard();
        r
    }
}
/// As a PNG, which keeps round corners, and plain for programs that do not know that.
pub fn copy(p: &Picture, png: &[u8]) -> Result<()> {
    let row = (p.w * 3 + 3) as usize & !3;
    let mut px = vec![0u8; row * p.h as usize];
    for y in 0..p.h as usize {
        let from = &p.px[y * p.w as usize * 4..][..p.w as usize * 4];
        let to = &mut px[(p.h as usize - 1 - y) * row..][..p.w as usize * 3];
        for (t, f) in to.chunks_exact_mut(3).zip(from.chunks_exact(4)) {
            // Holes come out white.
            let a = f[3] as u32;
            (0..3).for_each(|k| t[k] = ((f[k] as u32 * a + 255 * (255 - a)) / 255) as u8);
        }
    }
    let mut head = vec![];
    for v in [40u32, p.w as u32, p.h as u32, 1 | 24 << 16, 0, px.len() as u32, 0, 0, 0, 0] {
        head.extend(v.to_le_bytes());
    }
    clip(&[(unsafe { RegisterClipboardFormatW(w!("PNG")) }, global(&[png])?), (DIB, global(&[&head, &px])?)])
}
pub fn copy_text(s: &str) -> Result<()> {
    let b: Vec<u8> = s.replace('\n', "\r\n").encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    clip(&[(TEXT, global(&[&b])?)])
}

/// The file itself, as if it was copied in its folder.
pub fn copy_file(p: &Path) -> Result<()> {
    clip(&[(HDROP, global(&[&dropped(p)])?)])
}
/// How Windows lists files there: where the names begin, and that they have two bytes a letter.
fn dropped(p: &Path) -> Vec<u8> {
    let head = [20u32, 0, 0, 0, 1];
    head.into_iter().flat_map(u32::to_le_bytes).chain(p.as_os_str().encode_wide().chain([0, 0]).flat_map(u16::to_le_bytes)).collect()
}
/// Opens the folder with the file selected.
pub fn reveal(p: &Path) {
    unsafe {
        let item = ILCreateFromPathW(&wide(p));
        if !item.is_null() {
            if let Err(e) = SHOpenFolderAndSelectItems(item, None, 0) {
                crate::log(&format!("show: {e}"));
            }
            ILFree(Some(item));
        }
    }
}

/// What the island is told; its side is `island/src/lib.rs`.
#[derive(Clone, Copy)]
pub enum News {
    Picture = 0x5501,
    Text = 0x5502,
    /// Nothing to read was found.
    NoText = 0x5503,
    /// A path, and its seconds on another line.
    Video = 0x5505,
}
/// Tells the island. False when there is none; over a game it stays silent on purpose.
pub fn tell(what: News, s: &str) -> bool {
    unsafe {
        let Ok(h) = FindWindowW(w!("UltraIslandInput"), None) else { return false };
        let u: Vec<u16> = s.encode_utf16().collect();
        let d = COPYDATASTRUCT { dwData: what as usize, cbData: (u.len() * 2) as u32, lpData: u.as_ptr() as _ };
        let mut r = 0;
        SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&d as *const _ as isize), SMTO_ABORTIFHUNG, 800, Some(&mut r)).0 != 0 && (r == 1 || r == 2)
    }
}

/// Starts another part of this program and lets it come to the front.
pub fn start(args: &[&std::ffi::OsStr]) {
    let go = || std::process::Command::new(std::env::current_exe()?).args(args).spawn();
    match go() {
        Ok(c) => drop(unsafe { AllowSetForegroundWindow(c.id()) }),
        Err(e) => crate::log(&format!("start: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
        let p = Picture { at: (0, 0), w: 5, h: 3, px: (0..15u8).flat_map(|i| [i * 9, 100, 255 - i, 255]).collect() };
        let f = png(&p).unwrap();
        assert_eq!(f[..4], [0x89, b'P', b'N', b'G']);
        assert_eq!(f[25], 2, "no fourth channel");
        assert!(read(&f).unwrap() == p);
        let mut q = p.clone();
        q.px[3] = 0;
        let f = png(&q).unwrap();
        assert_eq!((f[25], read(&f).unwrap().px[3]), (6, 0));
        copy(&q, &f).unwrap();
        unsafe {
            OpenClipboard(None).unwrap();
            let m = HGLOBAL(GetClipboardData(DIB).unwrap().0);
            let b = std::slice::from_raw_parts(GlobalLock(m) as *const u8, 40 + 48);
            // Rows from the bottom; the hole is white.
            assert_eq!((&b[..12], &b[40 + 32..][..6]), (&[40, 0, 0, 0, 5, 0, 0, 0, 3, 0, 0, 0][..], &[255, 255, 255, 9, 100, 254][..]));
            let _ = GlobalUnlock(m);
            CloseClipboard().unwrap();
        }
    }

    #[test]
    fn a_file_on_the_clipboard() {
        let b = dropped(Path::new(r"C:\a.mp4"));
        assert_eq!((b[0], b[16], b.len()), (20, 1, 20 + 2 * 10));
        assert!(b[20] == b'C' && b.ends_with(&[b'4', 0, 0, 0, 0, 0]));
    }

    #[test]
    fn names_do_not_clash() {
        let d = std::env::temp_dir().join(format!("ultra-shots-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.png"), "1").unwrap();
        assert_eq!(free(&d, "a"), d.join("a (2).png"));
        assert_eq!(free(&d, "b"), d.join("b.png"));
        // Changed ones: over ours, beside others, and out of the passing ones.
        let (pass, f) = (d.join("pass"), Some(d.clone()));
        assert_eq!(goes(&d.join("a.png"), false, &pass, f.clone()), d.join("a.png"));
        assert_eq!(goes(&d.join("a.png"), true, &pass, f.clone()), d.join("a (2).png"));
        assert_eq!(goes(&d.join("x").join("a.png"), false, &pass, f.clone()), d.join("x").join("a.png"));
        std::fs::create_dir_all(d.join("x")).unwrap();
        std::fs::write(d.join("x").join("a.png"), "1").unwrap();
        assert_eq!(goes(&d.join("x").join("a.png"), false, &pass, f.clone()), d.join("x").join("a (2).png"));
        assert_eq!(goes(&d.join("x").join("foto.jpg"), false, &pass, f.clone()), d.join("x").join("foto.png"));
        assert_eq!(goes(&pass.join("a.png"), false, &pass, f), d.join("a (2).png"));
        write(&d.join("a.png"), b"2").unwrap();
        assert_eq!(std::fs::read(d.join("a.png")).unwrap(), b"2");
        let _ = std::fs::remove_dir_all(d);
    }
}
