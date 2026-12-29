//! Files the island holds for a while. It remembers where they are; only pictures
//! taken from the clipboard are stored by the island itself.
use crate::files;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use windows::Win32::{Foundation::*, Graphics::Direct2D::ID2D1Bitmap1, System::Com::*, UI::WindowsAndMessaging::PostMessageW};

pub struct Item {
    pub path: PathBuf,
    pub name: String,
    pub info: String,
    pub px: Option<(u32, u32, Vec<u8>)>,
    pub bmp: Option<ID2D1Bitmap1>,
}

type Thumbs = Arc<Mutex<Vec<(PathBuf, (u32, u32, Vec<u8>))>>>;

#[derive(Default)]
pub struct Shelf {
    pub items: Vec<Item>,
    /// First item on screen.
    pub first: usize,
    /// A file is being dragged over the island.
    pub over: bool,
    pub hotkey: String,
    thumbs: Thumbs,
    notify: (isize, u32),
}

/// Items that fit beside each other.
pub const SHOWN: usize = 5;

fn dir() -> PathBuf {
    crate::data_dir().join("shelf")
}
fn list_file() -> PathBuf {
    crate::data_dir().join("shelf.txt")
}

pub fn human(n: u64) -> String {
    let (mut v, mut u) = (n as f64, 0);
    while v >= 1000.0 && u < 4 {
        v /= 1024.0;
        u += 1;
    }
    let s = if u == 0 || v >= 10.0 { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{} {}", if crate::slovak() { s.replace('.', ",") } else { s }, ["B", "kB", "MB", "GB", "TB"][u])
}

impl Item {
    pub fn new(path: &Path) -> Option<Item> {
        let m = std::fs::metadata(path).ok()?;
        let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
        let info = if m.is_dir() { if crate::slovak() { "Priečinok" } else { "Folder" }.into() } else { human(m.len()) };
        Some(Item { path: path.into(), name, info, px: None, bmp: None })
    }
}

impl Shelf {
    pub fn new(notify: HWND, msg: u32, hotkey: String) -> Shelf {
        let mut s = Shelf { notify: (notify.0 as isize, msg), hotkey, ..Default::default() };
        let old = std::fs::read_to_string(list_file()).unwrap_or_default();
        s.insert(old.lines().map(PathBuf::from).collect());
        s.first = 0;
        s
    }

    /// Bitmaps belong to one graphics device.
    pub fn forget_bitmaps(&mut self) {
        self.items.iter_mut().for_each(|i| i.bmp = None);
    }

    fn insert(&mut self, files: Vec<PathBuf>) -> usize {
        let mut new = vec![];
        for f in files {
            if !self.items.iter().any(|i| i.path == f) {
                if let Some(i) = Item::new(&f) {
                    self.items.push(i);
                    new.push(f);
                }
            }
        }
        let n = new.len();
        if n > 0 {
            // Thumbnails can take long, for example for files kept in the cloud.
            let (out, (h, m)) = (self.thumbs.clone(), self.notify);
            std::thread::spawn(move || {
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                for f in new {
                    if let Ok(t) = files::thumbnail(&f, 128) {
                        out.lock().unwrap().push((f, t));
                        let _ = unsafe { PostMessageW(Some(HWND(h as _)), m, WPARAM(0), LPARAM(0)) };
                    }
                }
            });
            self.scroll(i32::MAX);
        }
        n
    }

    pub fn take_thumbs(&mut self) {
        for (p, t) in self.thumbs.lock().unwrap().drain(..) {
            if let Some(i) = self.items.iter_mut().find(|i| i.path == p) {
                (i.px, i.bmp) = (Some(t), None);
            }
        }
    }

    pub fn scroll(&mut self, by: i32) {
        self.first = (self.first as i32).saturating_add(by).clamp(0, self.items.len().saturating_sub(SHOWN) as i32) as usize;
    }

    fn save(&self) {
        let s: String = self.items.iter().map(|i| format!("{}\n", i.path.display())).collect();
        if let Err(e) = std::fs::write(list_file(), s) {
            crate::log(&format!("shelf: {e}"));
        }
    }

    /// Returns whether anything new was taken.
    pub fn add(&mut self, files: Vec<PathBuf>) -> bool {
        let new = self.insert(files) > 0;
        if new {
            self.save();
        }
        new
    }

    /// Leaves out files that were moved or deleted meanwhile.
    pub fn refresh(&mut self) {
        self.items.retain(|i| i.path.exists());
        self.scroll(0);
    }

    pub fn clip_dir() -> PathBuf {
        dir()
    }

    pub fn remove(&mut self, i: usize) {
        let it = self.items.remove(i);
        if it.path.starts_with(dir()) {
            files::recycle(&it.path);
        }
        self.scroll(0);
        self.save();
    }

    pub fn clear(&mut self) {
        (0..self.items.len()).rev().for_each(|i| self.remove(i));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolls_within_the_items() {
        let item = || Item { path: "x".into(), name: String::new(), info: String::new(), px: None, bmp: None };
        let mut s = Shelf { items: (0..7).map(|_| item()).collect(), ..Default::default() };
        s.scroll(i32::MAX);
        assert_eq!(s.first, 2);
        s.scroll(-9);
        assert_eq!(s.first, 0);
        s.items.truncate(3);
        s.scroll(1);
        assert_eq!(s.first, 0);
    }
}
