//! Our widgets may show the call as well, as Discord lets only one program in. A window of theirs
//! sends the registered message `UltraAccessories.DiscordWidget` with itself in `lParam`:
//! 0 it wants to be told, 1 mute, 2 deafen, 3 leave the call, 4 ask Discord, 5 enough.
//! It gets `WM_COPYDATA`: 1 what there is, as JSON, and 2 the picture of a person once it is there,
//! a line of JSON and the pixels (premultiplied BGRA).
//!
//! Who is in a call is nobody else's business, so only windows of this very program are told.
//! All of it is sent from a thread of its own, the island never waits for a widget.
use crate::discord;
use serde_json::{json, Value};
use std::sync::{
    mpsc::{channel, Receiver, Sender},
    OnceLock,
};
use windows::{
    core::{w, PWSTR},
    Win32::{
        Foundation::*,
        System::{DataExchange::COPYDATASTRUCT, Threading::*},
        UI::WindowsAndMessaging::*,
    },
};

pub fn message() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.DiscordWidget")) })
}
/// Belongs to a process of the same program.
pub fn ours(h: isize) -> bool {
    unsafe {
        let (mut pid, mut b, mut n) = (0, [0u16; 1024], 1024);
        GetWindowThreadProcessId(HWND(h as _), Some(&mut pid));
        if pid == 0 {
            return false;
        }
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        let path = String::from_utf16_lossy(&b[..n as usize]);
        r.is_ok() && std::env::current_exe().is_ok_and(|own| own.to_string_lossy().eq_ignore_ascii_case(&path))
    }
}

/// Person and picture.
type Face = (String, String);
enum Order {
    Add(isize),
    Drop(isize),
    News(Value, Vec<Face>),
}
struct Guest {
    hwnd: isize,
    /// Those it has a picture of.
    faces: Vec<Face>,
}
#[derive(Default)]
pub struct Guests(Option<Sender<Order>>);
impl Guests {
    /// Exists from the first widget on.
    pub fn add(&mut self, h: isize) {
        let tx = self.0.get_or_insert_with(|| {
            let (tx, rx) = channel();
            std::thread::spawn(move || serve(rx));
            tx
        });
        let _ = tx.send(Order::Add(h));
    }
    pub fn drop(&self, h: isize) {
        self.send(Order::Drop(h));
    }
    pub fn any(&self) -> bool {
        self.0.is_some()
    }
    pub fn news(&self, state: Value, faces: Vec<Face>) {
        self.send(Order::News(state, faces));
    }
    fn send(&self, o: Order) {
        if let Some(tx) = &self.0 {
            let _ = tx.send(o);
        }
    }
}

fn serve(rx: Receiver<Order>) {
    let mut all: Vec<Guest> = vec![];
    let mut last: Option<(Value, Vec<Face>)> = None;
    while let Ok(first) = rx.recv() {
        let mut fresh = vec![];
        let mut news = false;
        // Only the newest state counts.
        for o in std::iter::once(first).chain(rx.try_iter()) {
            match o {
                Order::Add(h) => {
                    all.retain(|g| g.hwnd != h);
                    all.push(Guest { hwnd: h, faces: vec![] });
                    fresh.push(h);
                }
                Order::Drop(h) => all.retain(|g| g.hwnd != h),
                Order::News(v, f) => {
                    news |= last.as_ref().is_none_or(|l| l.0 != v);
                    last = Some((v, f));
                }
            }
        }
        let Some((state, faces)) = &last else { continue };
        // Numbers of windows are used again, so this is looked at each time.
        all.retain(|g| ours(g.hwnd));
        for g in &mut all {
            if news || fresh.contains(&g.hwnd) {
                tell(g.hwnd, 1, state.to_string().as_bytes());
            }
            g.faces.retain(|f| faces.contains(f));
            for f in faces {
                if g.faces.contains(f) {
                    continue;
                }
                if let Some(p) = discord::face(&f.0, &f.1) {
                    let mut b = format!("{}\n", json!({"id": f.0, "avatar": f.1, "w": p.0, "h": p.1})).into_bytes();
                    b.extend(&p.2);
                    if tell(g.hwnd, 2, &b) {
                        g.faces.push(f.clone());
                    }
                }
            }
        }
    }
}
fn tell(h: isize, what: usize, b: &[u8]) -> bool {
    let d = COPYDATASTRUCT { dwData: what, cbData: b.len() as u32, lpData: b.as_ptr() as _ };
    unsafe { SendMessageTimeoutW(HWND(h as _), WM_COPYDATA, WPARAM(0), LPARAM(&d as *const _ as _), SMTO_ABORTIFHUNG, 1000, None).0 != 0 }
}
