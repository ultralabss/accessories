//! What was copied, newest first, without a limit. `vault.rs` keeps it on this computer, encrypted
//! for the signed-in account; nothing is sent. Passwords and other content whose program asks not
//! to be remembered are left out, with the same marks that Windows' own history respects.
use crate::{
    gfx,
    vault::{self, Entry, Key, Kind, Vault, SMALL},
};
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, Sender},
        Arc, Mutex,
    },
    time::{Duration, Instant, SystemTime},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::{Com::*, DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*},
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

const TEXT: u32 = 13;
const DIB: u32 = 8;
const FILES: u32 = 15;
/// One thing in bytes, and what may wait in memory if the disk does not take it.
const ONE: usize = 256 << 20;
const ALL: usize = 256 << 20;
/// Letters of a text that are searched.
const SEEN: usize = 2000;

#[derive(Default)]
pub struct Clips {
    pub list: Vec<Entry>,
    /// Bytes on the disk.
    pub size: u64,
    key: Option<Key>,
    last: u64,
}
pub fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}
impl Clips {
    /// Takes the content in and says what to write.
    fn add(&mut self, kind: Kind, format: u32, names: (String, String), n: (u32, u32), data: Vec<u8>) -> Op {
        let hash = vault::hash(format, &data);
        // Never the same twice, so that the order holds after a restart.
        let time = now().max(self.last + 1);
        self.last = time;
        // The same again only moves up.
        if let Some(i) = self.list.iter().position(|c| c.hash == hash) {
            let mut c = self.list.remove(i);
            c.time = time;
            let id = c.id;
            self.list.insert(0, c);
            return Op::Touch(id, time);
        }
        let e = Entry { id: time, time, kind, format, hash, first: names.0, hay: names.1, n, data: Some(Arc::new(data)) };
        self.list.insert(0, e.clone());
        let mut sum = 0;
        self.list.retain(|c| {
            let n = c.data.as_ref().map_or(0, |d| d.len());
            sum += if n > SMALL { n } else { 0 };
            n <= SMALL || sum <= ALL || c.id == e.id
        });
        Op::Add(e)
    }
    /// Puts what the disk had behind what has been copied since.
    fn join(&mut self, old: Vec<Entry>) {
        let have: HashSet<[u8; 16]> = self.list.iter().map(|c| c.hash).collect();
        self.last = self.last.max(old.iter().map(|e| e.id).max().unwrap_or(0));
        self.list.extend(old.into_iter().filter(|e| !have.contains(&e.hash)));
    }
}
pub type Shelf = Arc<Mutex<Clips>>;

enum Op {
    Open,
    Close,
    Add(Entry),
    Touch(u64, u64),
    Remove(u64),
    /// Everything until then.
    Clear(u64),
    Flush(Sender<()>),
}
static WRITER: Mutex<Option<Sender<Op>>> = Mutex::new(None);
fn write(o: Op) {
    if let Some(w) = WRITER.lock().unwrap().as_ref() {
        let _ = w.send(o);
    }
}
/// Not in the folder that travels with the account to other computers.
fn dir() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"Ultra Accessories\clipboard")
}
fn open(dir: &std::path::Path) -> Option<(Vault, Vec<Entry>)> {
    use std::io::ErrorKind::InvalidData;
    let mut moved = false;
    // The version before this one may still be on its way out.
    for _ in 0..30 {
        match Vault::open(dir) {
            Ok(v) => return Some(v),
            Err(e) if e.kind() == InvalidData && !moved => {
                // Windows no longer unlocks the key, as after a password reset by somebody else.
                crate::log("clipboard: the old history cannot be unlocked, a new one begins");
                let aside = dir.with_extension("unreadable");
                let _ = std::fs::remove_dir_all(&aside);
                let _ = std::fs::rename(dir, aside);
                moved = true;
            }
            Err(e) => {
                crate::log(&format!("clipboard history: {e}"));
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
    None
}
/// The only one who writes to the disk, so that copying and the box never wait for it.
fn writer(rx: Receiver<Op>, shelf: Shelf, dir: PathBuf, tell: impl Fn()) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut v: Option<Vault> = None;
    let begin = |shelf: &Shelf| {
        let start = Instant::now();
        let (v, old) = open(&dir)?;
        crate::log(&format!("clipboard: {} remembered, {} ms", old.len(), start.elapsed().as_millis()));
        let mut s = shelf.lock().unwrap();
        s.key = Some(v.key.clone());
        s.join(old);
        Some(v)
    };
    for op in rx {
        let r = match (op, &mut v) {
            (Op::Open, None) => {
                v = begin(&shelf);
                Ok(())
            }
            (Op::Close, _) => {
                v = None;
                let mut s = shelf.lock().unwrap();
                s.list.clear();
                s.key = None;
                Ok(())
            }
            (Op::Clear(until), _) => {
                shelf.lock().unwrap().list.retain(|c| c.id > until);
                // Its files have to be closed first.
                drop(v.take());
                let r = vault::erase(&dir);
                v = begin(&shelf);
                r
            }
            (Op::Flush(done), _) => {
                let _ = done.send(());
                continue;
            }
            (Op::Add(e), Some(v)) => {
                let small = (e.kind == Kind::Picture).then(|| gfx::decode_pixels(&bmp(e.data.as_ref()?)?, Some(240)).ok()).flatten();
                v.add(&e, small).map(|filed| {
                    if let Some(c) = shelf.lock().unwrap().list.iter_mut().find(|c| filed && c.id == e.id) {
                        c.data = None;
                    }
                })
            }
            (Op::Touch(id, time), Some(v)) => v.touch(id, time),
            (Op::Remove(id), Some(v)) => v.remove(id),
            _ => continue,
        };
        if let Err(e) = r {
            crate::log(&format!("clipboard history: {e}"));
        }
        shelf.lock().unwrap().size = v.as_ref().map_or(0, |v| v.size());
        tell();
    }
}

static ON: AtomicBool = AtomicBool::new(false);
/// Switched off, nothing is remembered or shown, but what is on the disk waits.
pub fn enable(on: bool) {
    if ON.swap(on, Ordering::Relaxed) != on {
        write(if on { Op::Open } else { Op::Close });
    }
}
pub fn remove(shelf: &Shelf, id: u64) {
    shelf.lock().unwrap().list.retain(|c| c.id != id);
    write(Op::Remove(id));
}
pub fn clear(shelf: &Shelf) {
    let mut s = shelf.lock().unwrap();
    s.list.clear();
    s.size = 0;
    let last = s.last;
    drop(s);
    write(Op::Clear(last.max(now())));
}
/// Waits a moment until everything is on the disk.
pub fn flush() {
    let (tx, rx) = channel();
    write(Op::Flush(tx));
    let _ = rx.recv_timeout(Duration::from_secs(3));
}
fn data(shelf: &Shelf, id: u64) -> Option<(u32, Arc<Vec<u8>>)> {
    let s = shelf.lock().unwrap();
    let c = s.list.iter().find(|c| c.id == id)?;
    if let Some(d) = &c.data {
        return Some((c.format, d.clone()));
    }
    let (format, key) = (c.format, s.key.clone()?);
    drop(s);
    key.data(id).inspect_err(|e| crate::log(&format!("clipboard history: {e}"))).ok().map(|d| (format, Arc::new(d)))
}
/// The small picture of a copied one.
pub fn thumb(shelf: &Shelf, id: u64) -> Option<(u32, u32, Vec<u8>)> {
    let key = shelf.lock().unwrap().key.clone();
    key.and_then(|k| k.thumb(id).ok()).or_else(|| gfx::decode_pixels(&bmp(&data(shelf, id)?.1)?, Some(240)).ok())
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

type Copied = (Kind, u32, (String, String), (u32, u32), Vec<u8>);
fn seen(s: &str) -> String {
    crate::find::fold(&s.chars().take(SEEN).collect::<String>())
}
fn read(h: HWND) -> Option<Copied> {
    let _open = Open::new(h)?;
    if secret() {
        return None;
    }
    unsafe {
        if IsClipboardFormatAvailable(FILES).is_ok() {
            let d = HDROP(GetClipboardData(FILES).ok()?.0);
            let n = DragQueryFileW(d, u32::MAX, None);
            let names: Vec<String> = (0..n.min(200))
                .map(|i| {
                    let mut b = [0u16; 1024];
                    let n = DragQueryFileW(d, i, Some(&mut b)) as usize;
                    let path = String::from_utf16_lossy(&b[..n]);
                    path.trim_end_matches('\\').rsplit('\\').next().unwrap_or("").to_string()
                })
                .collect();
            return Some((Kind::Files, FILES, (names.first()?.clone(), seen(&names.join(" "))), (n, 0), bytes(FILES, ONE)?));
        }
        if IsClipboardFormatAvailable(TEXT).is_ok() {
            let mut b = bytes(TEXT, ONE)?;
            let s = utf16(&b);
            // What follows the end is whatever the memory held before.
            b.truncate((s.encode_utf16().count() + 1) * 2);
            let first = s.lines().map(str::trim).find(|l| !l.is_empty())?.chars().take(200).collect();
            return Some((Kind::Text, TEXT, (first, seen(&s)), (s.chars().count() as u32, 0), b));
        }
        if IsClipboardFormatAvailable(DIB).is_ok() {
            let b = bytes(DIB, ONE)?;
            let (w, h) = dib_size(&b)?;
            return Some((Kind::Picture, DIB, Default::default(), (w, h), b));
        }
    }
    None
}

static SHELF: Mutex<Option<(Shelf, isize, u32)>> = Mutex::new(None);
extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_CLIPBOARDUPDATE && ON.load(Ordering::Relaxed) {
        if let (Some((kind, format, names, n, data)), Some((shelf, main, msg))) = (read(h), SHELF.lock().unwrap().as_ref()) {
            let op = shelf.lock().unwrap().add(kind, format, names, n, data);
            write(op);
            let _ = unsafe { PostMessageW(Some(HWND(*main as _)), *msg, WPARAM(0), LPARAM(0)) };
        }
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// Before `enable`.
pub fn prepare(main: HWND, msg: u32, shelf: Shelf) {
    let (tx, rx) = channel();
    *WRITER.lock().unwrap() = Some(tx);
    let main = main.0 as isize;
    std::thread::spawn(move || writer(rx, shelf, dir(), || drop(unsafe { PostMessageW(Some(HWND(main as _)), msg, WPARAM(0), LPARAM(0)) })));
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

/// `quiet` asks histories, ours and that of Windows, not to remember it.
fn put(h: HWND, format: u32, data: &[u8], quiet: bool) -> bool {
    let Some(_open) = Open::new(h) else { return false };
    unsafe {
        let _ = EmptyClipboard();
        let give = |format: u32, data: &[u8]| {
            let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, data.len()) else { return false };
            let p = GlobalLock(m) as *mut u8;
            if p.is_null() {
                return false;
            }
            std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
            let _ = GlobalUnlock(m);
            // Windows owns the memory from here on.
            SetClipboardData(format, Some(HANDLE(m.0))).is_ok()
        };
        // First, so that nobody sees the content without its mark.
        (!quiet || give(RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")), &[1, 0, 0, 0])) && give(format, data)
    }
}
pub fn copy(h: HWND, s: &str) {
    put(h, TEXT, &wide(s), false);
}
fn wide(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}
/// The whole of a copied text.
pub fn text(shelf: &Shelf, id: u64) -> Option<String> {
    data(shelf, id).filter(|d| d.0 == TEXT).map(|d| utf16(&d.1))
}
pub fn paste(h: HWND) -> Option<String> {
    let _open = Open::new(h)?;
    bytes(TEXT, 2 << 20).map(|b| utf16(&b))
}
/// Puts it back on the clipboard and, once `to` has the keyboard again, pastes it there.
pub fn restore(shelf: &Shelf, id: u64, to: Option<HWND>) {
    let shelf = shelf.clone();
    // Reading a large picture takes a moment.
    send(move || data(&shelf, id), false, to)
}
/// The same with a text that no history is to remember.
pub fn insert(s: &str, to: Option<HWND>) {
    let b = wide(s);
    send(move || Some((TEXT, b.into())), true, to)
}
fn send(what: impl FnOnce() -> Option<(u32, Arc<Vec<u8>>)> + Send + 'static, quiet: bool, to: Option<HWND>) {
    let to = to.map(|t| t.0 as isize);
    std::thread::spawn(move || unsafe {
        let Some((format, b)) = what() else { return };
        // The clipboard wants a window of the thread that fills it.
        let Ok(h) = CreateWindowExW(Default::default(), w!("STATIC"), None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) else { return };
        let done = put(h, format, &b, quiet);
        let _ = DestroyWindow(h);
        if !done {
            return crate::log("the clipboard is held by another program");
        }
        let Some(to) = to else { return };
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

    fn text(c: &mut Clips, s: &str) -> Op {
        c.add(Kind::Text, TEXT, (s.into(), s.into()), (1, 0), s.into())
    }

    #[test]
    fn the_same_again_moves_up_and_nothing_goes() {
        let mut c = Clips::default();
        for s in ["a", "b", "a"] {
            text(&mut c, s);
        }
        assert_eq!(c.list.iter().map(|c| c.first.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        for i in 0..5000 {
            text(&mut c, &i.to_string());
        }
        assert_eq!(c.list.len(), 5002);
        assert!(c.list.windows(2).all(|w| w[0].id != w[1].id));
    }

    #[test]
    fn comes_back_after_a_restart() {
        let d = std::env::temp_dir().join(format!("ultra-clips-{}", std::process::id()));
        let _ = vault::erase(&d);
        let run = |first: bool, ops: &dyn Fn(&Shelf, &Sender<Op>)| {
            let (tx, rx) = channel();
            let shelf = Shelf::default();
            if !first {
                // Copied before the disk was read.
                text(&mut shelf.lock().unwrap(), "druhe");
            }
            let (s, d) = (shelf.clone(), d.clone());
            let t = std::thread::spawn(move || writer(rx, s, d, || {}));
            tx.send(Op::Open).unwrap();
            ops(&shelf, &tx);
            drop(tx);
            t.join().unwrap();
            shelf
        };
        let long = "x".repeat(SMALL * 3);
        let a = run(true, &|s, tx| {
            for t in ["prve", "druhe", &long, "prve"] {
                let op = text(&mut s.lock().unwrap(), t);
                tx.send(op).unwrap();
            }
            let mut dib = vec![90u8; 40 + 100 * 80 * 4];
            dib[..40].fill(0);
            (dib[0], dib[4], dib[8], dib[12], dib[14]) = (40, 100, 80, 1, 32);
            let op = s.lock().unwrap().add(Kind::Picture, DIB, Default::default(), (100, 80), dib);
            tx.send(op).unwrap();
        });
        let picture = a.lock().unwrap().list[0].id;
        let key = a.lock().unwrap().key.clone().unwrap();
        assert_eq!(key.thumb(picture).map(|t| (t.0, t.1)).unwrap(), (100, 80));
        a.lock().unwrap().list.remove(0);
        let id = a.lock().unwrap().list[1].id;
        assert!(a.lock().unwrap().list[1].data.is_none());
        assert_eq!(data(&a, id).unwrap().1.as_slice(), long.as_bytes());
        let b = run(false, &|_, _| {});
        let s = b.lock().unwrap();
        assert_eq!(s.list.iter().map(|c| c.first.chars().take(5).collect::<String>()).collect::<Vec<_>>(), ["druhe", "", "prve", "xxxxx"]);
        assert!(s.size > 0);
        drop(s);
        let c = run(true, &|_, tx| tx.send(Op::Clear(now())).unwrap());
        assert!(c.lock().unwrap().list.is_empty() && !d.join(format!("{id}.data")).exists());
        vault::erase(&d).unwrap();
    }

    /// Replaces what is on the clipboard, so it runs only when asked for by name.
    #[test]
    #[ignore]
    fn secrets_are_not_read() {
        let h = HWND::default();
        copy(h, "ahoj");
        assert_eq!(read(h).map(|r| (r.0, r.2 .0)), Some((Kind::Text, "ahoj".into())));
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
