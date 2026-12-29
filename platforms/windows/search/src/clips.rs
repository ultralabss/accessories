//! What was copied, newest first. Kept only in memory: it is gone when the program ends, and
//! nothing is written down or sent. Passwords and other content whose program asks not to be
//! remembered are left out, with the same marks that Windows' own history respects.
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*},
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

const TEXT: u32 = 13;
const DIB: u32 = 8;
const FILES: u32 = 15;
const MOST: usize = 60;
/// One thing, and all of them together, in bytes.
const ONE: usize = 40 << 20;
const ALL: usize = 96 << 20;

#[derive(Clone, PartialEq, Debug)]
pub enum Kind {
    Text(String),
    /// Width and height.
    Picture(u32, u32),
    Files(Vec<String>),
}
#[derive(Clone)]
pub struct Clip {
    pub id: u32,
    pub kind: Kind,
    pub at: Instant,
    format: u32,
    /// The content as the clipboard had it.
    data: Arc<Vec<u8>>,
}
impl Clip {
    /// The picture as a file, for decoding.
    pub fn bmp(&self) -> Option<Vec<u8>> {
        matches!(self.kind, Kind::Picture(..)).then(|| bmp(&self.data)).flatten()
    }
}
#[derive(Default)]
pub struct Clips {
    pub list: Vec<Clip>,
    next: u32,
}
impl Clips {
    fn add(&mut self, kind: Kind, format: u32, data: Vec<u8>) {
        // The same again only moves up.
        let id = match self.list.iter().position(|c| c.format == format && *c.data == data) {
            Some(i) => self.list.remove(i).id,
            None => {
                self.next += 1;
                self.next
            }
        };
        self.list.insert(0, Clip { id, kind, at: Instant::now(), format, data: Arc::new(data) });
        let mut sum = 0;
        let fits = self.list.iter().take(MOST).take_while(|c| { sum += c.data.len(); sum <= ALL }).count();
        self.list.truncate(fits.max(1));
    }
}
pub type Shelf = Arc<Mutex<Clips>>;

static ON: AtomicBool = AtomicBool::new(false);
pub fn enable(on: bool, shelf: &Shelf) {
    ON.store(on, Ordering::Relaxed);
    if !on {
        shelf.lock().unwrap().list.clear();
    }
}

fn dib_size(d: &[u8]) -> Option<(u32, u32)> {
    let n = |at: usize| Some(i32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?));
    (n(0)? >= 40).then_some(())?;
    Some((n(4)?.unsigned_abs(), n(8)?.unsigned_abs())).filter(|z| z.0 > 0 && z.1 > 0)
}
/// Puts the header of a file before a picture from the clipboard.
fn bmp(d: &[u8]) -> Option<Vec<u8>> {
    dib_size(d)?;
    let n = |at: usize| Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?));
    let (header, bits, method, used) = (n(0)?, u16::from_le_bytes(d[14..16].try_into().ok()?), n(16)?, n(32)?);
    let colours = if used > 0 { used.min(256) } else if bits <= 8 { 1 << bits } else { 0 };
    let masks = if header == 40 { match method { 3 => 12, 6 => 16, _ => 0 } } else { 0 };
    let start = 14u32.checked_add(header)?.checked_add(masks + colours * 4)?;
    let mut f = b"BM".to_vec();
    f.extend((14 + d.len() as u32).to_le_bytes());
    f.extend([0; 4]);
    f.extend(start.to_le_bytes());
    f.extend(d);
    Some(f)
}

struct Open;
impl Open {
    /// Another program may be holding it for a moment.
    fn new(h: HWND) -> Option<Open> {
        for _ in 0..8 {
            if unsafe { OpenClipboard(Some(h)) }.is_ok() {
                return Some(Open);
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        None
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

fn bytes(format: u32, most: usize) -> Option<Vec<u8>> {
    unsafe {
        let m = HGLOBAL(GetClipboardData(format).ok()?.0);
        let n = GlobalSize(m);
        if n == 0 || n > most {
            return None;
        }
        let p = GlobalLock(m) as *const u8;
        if p.is_null() {
            return None;
        }
        let v = std::slice::from_raw_parts(p, n).to_vec();
        let _ = GlobalUnlock(m);
        Some(v)
    }
}

/// Whether the program that copied asks not to have it remembered.
fn secret() -> bool {
    unsafe {
        let has = |n: PCWSTR| IsClipboardFormatAvailable(RegisterClipboardFormatW(n)).is_ok();
        let no = |n: PCWSTR| {
            let f = RegisterClipboardFormatW(n);
            IsClipboardFormatAvailable(f).is_ok() && bytes(f, 64).is_none_or(|b| b.iter().take(4).all(|b| *b == 0))
        };
        has(w!("ExcludeClipboardContentFromMonitorProcessing")) || has(w!("Clipboard Viewer Ignore")) || no(w!("CanIncludeInClipboardHistory"))
    }
}

fn utf16(b: &[u8]) -> String {
    let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    String::from_utf16_lossy(&u)
}

fn read(h: HWND) -> Option<(Kind, u32, Vec<u8>)> {
    let _open = Open::new(h)?;
    if secret() {
        return None;
    }
    unsafe {
        if IsClipboardFormatAvailable(FILES).is_ok() {
            let d = HDROP(GetClipboardData(FILES).ok()?.0);
            let names = (0..DragQueryFileW(d, u32::MAX, None).min(200)).map(|i| {
                let mut b = [0u16; 1024];
                let n = DragQueryFileW(d, i, Some(&mut b)) as usize;
                String::from_utf16_lossy(&b[..n])
            });
            return Some((Kind::Files(names.collect()), FILES, bytes(FILES, ONE)?));
        }
        if IsClipboardFormatAvailable(TEXT).is_ok() {
            let mut b = bytes(TEXT, 2 << 20)?;
            let s = utf16(&b);
            // What follows the end is whatever the memory held before.
            b.truncate((s.encode_utf16().count() + 1) * 2);
            return (!s.trim().is_empty()).then_some((Kind::Text(s), TEXT, b));
        }
        if IsClipboardFormatAvailable(DIB).is_ok() {
            let b = bytes(DIB, ONE)?;
            let (w, h) = dib_size(&b)?;
            return Some((Kind::Picture(w, h), DIB, b));
        }
    }
    None
}

static SHELF: Mutex<Option<(Shelf, isize, u32)>> = Mutex::new(None);
extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_CLIPBOARDUPDATE && ON.load(Ordering::Relaxed) {
        if let (Some((kind, format, data)), Some((shelf, main, msg))) = (read(h), SHELF.lock().unwrap().as_ref()) {
            shelf.lock().unwrap().add(kind, format, data);
            let _ = unsafe { PostMessageW(Some(HWND(*main as _)), *msg, WPARAM(0), LPARAM(0)) };
        }
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// Listens on its own thread, because some programs take long to hand their content over.
pub fn start(main: HWND, msg: u32, shelf: Shelf) {
    *SHELF.lock().unwrap() = Some((shelf, main.0 as isize, msg));
    std::thread::spawn(|| unsafe {
        let run = || -> Result<()> {
            let hi: HINSTANCE = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: w!("UltraSearchClips"), ..Default::default() });
            let h = CreateWindowExW(Default::default(), w!("UltraSearchClips"), None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi), None)?;
            AddClipboardFormatListener(h)?;
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                DispatchMessageW(&m);
            }
            Ok(())
        };
        if let Err(e) = run() {
            crate::log(&format!("clipboard: {e}"));
        }
    });
}

fn put(h: HWND, format: u32, data: &[u8]) -> bool {
    let Some(_open) = Open::new(h) else { return false };
    unsafe {
        let _ = EmptyClipboard();
        let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, data.len()) else { return false };
        let p = GlobalLock(m) as *mut u8;
        if p.is_null() {
            return false;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
        let _ = GlobalUnlock(m);
        // Windows owns the memory from here on.
        SetClipboardData(format, Some(HANDLE(m.0))).is_ok()
    }
}
pub fn copy(h: HWND, s: &str) {
    let b: Vec<u8> = s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    put(h, TEXT, &b);
}
pub fn paste(h: HWND) -> Option<String> {
    let _open = Open::new(h)?;
    bytes(TEXT, 2 << 20).map(|b| utf16(&b))
}
/// Puts it back on the clipboard and, once `to` has the keyboard again, pastes it there.
pub fn restore(h: HWND, c: &Clip, to: Option<HWND>) {
    if !put(h, c.format, &c.data) {
        return crate::log("the clipboard is held by another program");
    }
    let Some(to) = to.map(|t| t.0 as isize) else { return };
    std::thread::spawn(move || unsafe {
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(700) {
            std::thread::sleep(Duration::from_millis(20));
            // Keys still held would make another shortcut of it.
            let held = [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN, VK_RETURN, VK_LBUTTON].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0);
            if GetForegroundWindow().0 as isize == to && !held {
                std::thread::sleep(Duration::from_millis(40));
                let key = |k, up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } } };
                SendInput(&[key(VK_CONTROL, false), key(VK_V, false), key(VK_V, true), key(VK_CONTROL, true)], size_of::<INPUT>() as i32);
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_again_moves_up_and_old_ones_go() {
        let mut c = Clips::default();
        for s in ["a", "b", "a"] {
            c.add(Kind::Text(s.into()), TEXT, s.into());
        }
        assert_eq!(c.list.iter().map(|c| c.id).collect::<Vec<_>>(), [1, 2]);
        for i in 0..100u32 {
            c.add(Kind::Text(i.to_string()), TEXT, i.to_le_bytes().into());
        }
        assert_eq!(c.list.len(), MOST);
        c.add(Kind::Picture(1, 1), DIB, vec![0; ALL + 1]);
        assert_eq!(c.list.len(), 1);
    }

    /// Replaces what is on the clipboard, so it runs only when asked for by name.
    #[test]
    #[ignore]
    fn secrets_are_not_read() {
        let h = HWND::default();
        copy(h, "ahoj");
        assert_eq!(read(h).map(|r| r.0), Some(Kind::Text("ahoj".into())));
        for (name, value, kept) in [(w!("ExcludeClipboardContentFromMonitorProcessing"), 1u32, false), (w!("Clipboard Viewer Ignore"), 1, false), (w!("CanIncludeInClipboardHistory"), 0, false), (w!("CanIncludeInClipboardHistory"), 1, true)] {
            copy(h, "heslo");
            unsafe {
                let open = Open::new(h);
                let m = GlobalAlloc(GMEM_MOVEABLE, 4).unwrap();
                *(GlobalLock(m) as *mut u32) = value;
                let _ = GlobalUnlock(m);
                SetClipboardData(RegisterClipboardFormatW(name), Some(HANDLE(m.0))).unwrap();
                drop(open);
            }
            assert_eq!(read(h).is_some(), kept);
        }
    }

    #[test]
    fn pictures_get_their_header() {
        let mut d = vec![0u8; 40 + 16];
        d[0] = 40;
        (d[4], d[8], d[14]) = (2, 2, 32);
        let f = bmp(&d).unwrap();
        assert_eq!((&f[..2], f[10], f.len()), (&b"BM"[..], 54, 70));
        d[16] = 3;
        assert_eq!(bmp(&d).unwrap()[10], 66);
        assert_eq!((bmp(&d[..20]), dib_size(&[1, 2])), (None, None));
    }
}
