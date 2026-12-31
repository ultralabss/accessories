//! A line of text to type into: the text itself, its keys, the clipboard and its picture.
//! Included with `#[path]` by a crate that has the bar's `draw.rs`.
use crate::draw::*;
use windows::Win32::{
    Foundation::*,
    Graphics::Direct2D::{Common::D2D_RECT_F, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE},
    System::{DataExchange::*, Memory::*, Ole::CF_UNICODETEXT},
    UI::Input::KeyboardAndMouse::*,
};

pub const SIZE: f32 = 12.5;
const PAD: f32 = 10.0;

#[derive(Default, Clone, PartialEq)]
pub struct Field {
    text: Vec<char>,
    caret: usize,
    /// The other end of the selection.
    anchor: usize,
    /// Shown as dots and never copied.
    pub secret: bool,
    /// Signs it takes; 0 is the usual number.
    pub most: usize,
}
/// Without the text, which can be a secret.
impl std::fmt::Debug for Field {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Field({})", self.text.len())
    }
}
impl Drop for Field {
    fn drop(&mut self) {
        if self.secret {
            self.text.iter_mut().for_each(|c| unsafe { std::ptr::write_volatile(c, '\0') });
        }
    }
}
impl Field {
    pub fn new(s: &str) -> Field {
        let mut f = Field::default();
        f.insert(s);
        f
    }
    pub fn string(&self) -> String {
        self.text.iter().collect()
    }
    fn shown(&self, to: usize) -> String {
        if self.secret { "•".repeat(to) } else { self.text[..to].iter().collect() }
    }
    fn range(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }
    /// Replaces the selection.
    pub fn insert(&mut self, s: &str) {
        let (a, b) = self.range();
        let new: Vec<char> = s.trim_end_matches(['\r', '\n']).chars().map(|c| if c == '\n' || c == '\t' { ' ' } else { c }).filter(|c| !c.is_control()).take(if self.most == 0 { 300 } else { self.most }.saturating_sub(self.text.len() - (b - a))).collect();
        self.caret = a + new.len();
        self.anchor = self.caret;
        self.text.splice(a..b, new);
    }
    fn word(&self, from: usize, back: bool) -> usize {
        let gap = |c: char| !c.is_alphanumeric();
        let mut i = from;
        if back {
            while i > 0 && gap(self.text[i - 1]) {
                i -= 1;
            }
            while i > 0 && !gap(self.text[i - 1]) {
                i -= 1;
            }
        } else {
            while i < self.text.len() && !gap(self.text[i]) {
                i += 1;
            }
            while i < self.text.len() && gap(self.text[i]) {
                i += 1;
            }
        }
        i
    }
    pub fn go(&mut self, to: usize, extend: bool) {
        self.caret = to.min(self.text.len());
        if !extend {
            self.anchor = self.caret;
        }
    }
    pub fn all(&mut self) {
        (self.anchor, self.caret) = (0, self.text.len());
    }
    fn target(&self, back: bool, word: bool) -> usize {
        match (back, word) {
            (_, true) => self.word(self.caret, back),
            (true, _) => self.caret.saturating_sub(1),
            _ => (self.caret + 1).min(self.text.len()),
        }
    }
    /// A pressed key; `h` is the window that owns the clipboard meanwhile. False if the key means nothing here.
    pub fn key(&mut self, h: HWND, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        // Words of a secret would tell where its signs are.
        let word = ctrl && !self.secret;
        let (a, b) = self.range();
        match k {
            VK_LEFT | VK_RIGHT => {
                let back = k == VK_LEFT;
                // Without Shift a selection ends at its edge.
                let to = if a != b && !shift && !word { if back { a } else { b } } else { self.target(back, word) };
                self.go(to, shift);
            }
            VK_HOME => self.go(0, shift),
            VK_END => self.go(usize::MAX, shift),
            VK_BACK | VK_DELETE => {
                if a == b {
                    self.anchor = self.target(k == VK_BACK, word);
                }
                self.insert("");
            }
            VK_A if ctrl => self.all(),
            VK_C | VK_X if ctrl => {
                if a != b && !self.secret {
                    copy(h, &self.text[a..b].iter().collect::<String>());
                    if k == VK_X {
                        self.insert("");
                    }
                }
            }
            VK_V if ctrl => {
                if let Some(s) = paste(h) {
                    self.insert(s.trim());
                }
            }
            _ => return false,
        }
        true
    }

    fn shift(&self, i: &Ink, room: f32) -> f32 {
        (i.g.text_width(&self.shown(self.caret), SIZE, 500) - room).max(0.0)
    }
    /// The place in the text under `x`, counted from the left end of the box of width `w`.
    pub fn letter(&self, i: &Ink, x: f32, w: f32) -> usize {
        let x = x - PAD + self.shift(i, w - 2.0 * PAD);
        let at = |n: usize| i.g.text_width(&self.shown(n), SIZE, 500);
        (1..=self.text.len()).find(|n| (at(n - 1) + at(*n)) / 2.0 > x).map_or(self.text.len(), |n| n - 1)
    }
    /// `caret`: whether it has the keyboard; `tint`: colour of the selection, the caret and the frame.
    pub fn draw(&self, i: &Ink, r: [f32; 4], hint: &str, look: Look) {
        let Look { ink: c, tint, a, focus, wrong, caret } = look;
        let g = &i.g;
        g.rrect(r, r[3] / 2.0, c, if focus { 0.12 } else { 0.08 } * a);
        if wrong || focus {
            g.rrect_line([r[0] + 0.5, r[1] + 0.5, r[2] - 1.0, r[3] - 1.0], r[3] / 2.0 - 0.5, 1.2, if wrong { RED } else { tint }, 0.9 * a);
        }
        let room = r[2] - 2.0 * PAD;
        let x = r[0] + PAD;
        if self.text.is_empty() {
            g.text(hint, [x, r[1], room, r[3]], SIZE, 400, -1, c, 0.38 * a);
        }
        unsafe { g.d2d.PushAxisAlignedClip(&D2D_RECT_F { left: x - 1.0, top: r[1], right: x + room + 1.0, bottom: r[1] + r[3] }, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
        let off = if focus { self.shift(i, room) } else { 0.0 };
        let at = |n: usize| x - off + g.text_width(&self.shown(n), SIZE, 500);
        let (from, to) = self.range();
        if focus && from != to {
            g.rrect([at(from), r[1] + 5.0, at(to) - at(from), r[3] - 10.0], 3.0, tint, 0.5 * a);
        }
        g.text(&self.shown(self.text.len()), [x - off, r[1], if focus { room + off + 900.0 } else { room }, r[3]], SIZE, 500, -1, c, 0.95 * a);
        if focus && caret {
            g.rrect([at(self.caret), r[1] + 6.0, 1.5, r[3] - 12.0], 0.75, tint, a);
        }
        unsafe { g.d2d.PopAxisAlignedClip() };
    }
}
#[derive(Clone, Copy)]
pub struct Look {
    pub ink: [f32; 3],
    pub tint: [f32; 3],
    pub a: f32,
    pub focus: bool,
    pub wrong: bool,
    /// The caret blinks; false while it is away.
    pub caret: bool,
}
pub const RED: [f32; 3] = [1.0, 0.27, 0.23];

pub fn copy(h: HWND, s: &str) -> bool {
    let u: Vec<u16> = s.encode_utf16().chain([0]).collect();
    unsafe {
        if OpenClipboard(Some(h)).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let mut done = false;
        if let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, u.len() * 2) {
            let p = GlobalLock(m) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(u.as_ptr(), p, u.len());
                let _ = GlobalUnlock(m);
                // Windows owns the memory from here on.
                done = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(m.0))).is_ok();
            }
        }
        let _ = CloseClipboard();
        done
    }
}
pub fn paste(h: HWND) -> Option<String> {
    unsafe {
        OpenClipboard(Some(h)).ok()?;
        let s = (|| {
            let m = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?.0);
            let p = GlobalLock(m) as *const u16;
            if p.is_null() {
                return None;
            }
            let all = std::slice::from_raw_parts(p, (GlobalSize(m) / 2).min(4000));
            let s = String::from_utf16_lossy(&all[..all.iter().position(|c| *c == 0).unwrap_or(all.len())]);
            let _ = GlobalUnlock(m);
            Some(s)
        })();
        let _ = CloseClipboard();
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing() {
        let k = |f: &mut Field, k, ctrl, shift| f.key(HWND::default(), k, ctrl, shift);
        let mut f = Field::new("ahoj svet\r\n");
        k(&mut f, VK_BACK, true, false);
        assert_eq!(f.string(), "ahoj ");
        k(&mut f, VK_HOME, false, true);
        f.insert("Čau");
        assert_eq!((f.string().as_str(), f.caret), ("Čau", 3));
        k(&mut f, VK_LEFT, false, false);
        k(&mut f, VK_DELETE, false, false);
        assert_eq!(f.string(), "Ča");
        k(&mut f, VK_A, true, false);
        f.insert(&"x".repeat(1000));
        assert_eq!(f.text.len(), 300);
        // A full field can still be replaced.
        f.all();
        f.insert("abc");
        assert_eq!(f.string(), "abc");
        assert!(!k(&mut f, VK_RETURN, false, false));
        f.secret = true;
        assert_eq!((f.shown(3).as_str(), format!("{f:?}").as_str()), ("•••", "Field(3)"));
    }
}
