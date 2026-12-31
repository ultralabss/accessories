//! Keyboard layouts: every program remembers its own, the shortcuts that change them by mistake
//! are off, and layouts missing in Windows' own list go away.
use crate::win;
use std::{collections::HashMap, path::PathBuf};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::LibraryLoader::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
use windows_registry::{Type, Value, CURRENT_USER, LOCAL_MACHINE};

/// What was changed, to be given back also after a crash.
pub const NOTE: &str = r"Software\Ultra Accessories\Helpers";

// Every program its own layout

/// Windows then keeps one layout for each window instead of one for all. Only until sign-out.
fn separate() -> bool {
    let mut on = BOOL(0);
    let _ = unsafe { SystemParametersInfoW(SPI_GETTHREADLOCALINPUTSETTINGS, 0, Some(&mut on as *mut _ as _), Default::default()) };
    on.as_bool()
}
fn set_separate(on: bool) {
    let value = BOOL::from(on);
    // Microsoft's text can be read both ways: the value itself, or a pointer to it.
    for p in [on as usize as *mut _, &value as *const _ as *mut _] {
        let _ = unsafe { SystemParametersInfoW(SPI_SETTHREADLOCALINPUTSETTINGS, 0, Some(p), SPIF_SENDCHANGE) };
        if separate() == on {
            return;
        }
    }
    crate::log("keyboards: Windows refused a layout for each program");
}

/// Window with the keyboard, its thread and its program. Store programs sit inside a window of another one.
fn typing() -> Option<(isize, u32, String)> {
    let front = unsafe { GetForegroundWindow() }.0 as isize;
    if front == 0 || win::shell(&win::class(front)) {
        return None;
    }
    let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    let focus = unsafe { GetGUIThreadInfo(win::owner(front).0, &mut i) }.ok().map(|_| i.hwndFocus.0 as isize).filter(|h| *h != 0).unwrap_or(front);
    let (tid, pid) = win::owner(focus);
    let path = win::path(pid).filter(|p| !win::guarded(p))?;
    Some((focus, tid, path))
}

/// Programs and their layouts, one per line: `0x041b041b<tab>path`.
fn parse(s: &str) -> HashMap<String, u32> {
    s.lines().filter_map(|l| l.split_once('\t')).filter_map(|(k, p)| Some((p.to_string(), u32::from_str_radix(k.strip_prefix("0x")?, 16).ok()?))).collect()
}
fn write(m: &HashMap<String, u32>) -> String {
    let mut v: Vec<_> = m.iter().map(|(p, k)| format!("0x{k:08x}\t{p}\n")).collect();
    v.sort();
    v.concat()
}
fn file() -> PathBuf {
    crate::data_dir().join("keyboards.txt")
}

pub struct Memory {
    of: HashMap<String, u32>,
    /// Threads that already got theirs; Windows remembers these itself.
    met: Vec<u32>,
    was: bool,
}
impl Memory {
    pub fn start() -> Memory {
        let was = separate();
        if !was {
            set_separate(true);
        }
        Memory { of: parse(&std::fs::read_to_string(file()).unwrap_or_default()), met: vec![], was }
    }
    pub fn stop(self) {
        if !self.was {
            set_separate(false);
        }
    }
    /// A little after another window came to the front, and now and then.
    pub fn look(&mut self) {
        let Some((h, tid, path)) = typing() else { return };
        let now = unsafe { GetKeyboardLayout(tid) }.0 as usize as u32;
        if now == 0 {
            return;
        }
        if !self.met.contains(&tid) {
            if self.met.len() > 500 {
                self.met.clear();
            }
            self.met.push(tid);
            if let Some(k) = self.of.get(&path).copied().filter(|k| *k != now) {
                // A layout removed since then would only be ignored.
                if let Some(k) = all().into_iter().find(|a| a.0 as usize as u32 == k) {
                    let _ = unsafe { PostMessageW(Some(win::hwnd(h)), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(k.0 as isize)) };
                    return;
                }
            }
        }
        if self.of.get(&path) != Some(&now) {
            self.of.insert(path, now);
            let tmp = file().with_extension("tmp");
            if let Err(e) = std::fs::write(&tmp, write(&self.of)).and_then(|_| std::fs::rename(&tmp, file())) {
                crate::log(&format!("keyboards.txt: {e}"));
            }
        }
    }
}

// Alt + Shift and Ctrl + Shift

const TOGGLE: &str = r"Keyboard Layout\Toggle";
/// For the language, the layout, and the first of them in older programs. 3 is none.
const NAMES: [&str; 3] = ["Hotkey", "Language Hotkey", "Layout Hotkey"];

fn reread() {
    let _ = unsafe { SystemParametersInfoW(SPI_SETLANGTOGGLE, 0, None, Default::default()) };
}
pub fn fix_shortcuts() {
    let go = || -> windows_registry::Result<()> {
        let (t, n) = (CURRENT_USER.create(TOGGLE)?, CURRENT_USER.create(NOTE)?);
        if n.get_u32("Toggle").is_err() {
            for name in NAMES {
                match t.get_string(name) {
                    Ok(v) => n.set_string(name, v)?,
                    Err(_) => drop(n.remove_value(name)),
                }
            }
            // Last, so that an unfinished note does not count.
            n.set_u32("Toggle", 1)?;
        }
        for name in NAMES {
            t.set_string(name, "3")?;
        }
        Ok(())
    };
    match go() {
        Ok(()) => reread(),
        Err(e) => crate::log(&format!("shortcuts: {e}")),
    }
}
/// Gives the shortcuts back, if they were taken.
pub fn free_shortcuts() {
    let Ok(n) = CURRENT_USER.options().read().write().open(NOTE) else { return };
    if n.get_u32("Toggle").is_err() {
        return;
    }
    let go = || -> windows_registry::Result<()> {
        let t = CURRENT_USER.create(TOGGLE)?;
        for name in NAMES {
            match n.get_string(name) {
                Ok(v) => t.set_string(name, v)?,
                Err(_) => drop(t.remove_value(name)),
            }
            let _ = n.remove_value(name);
        }
        n.remove_value("Toggle")
    };
    match go() {
        Ok(()) => reread(),
        Err(e) => crate::log(&format!("shortcuts: {e}")),
    }
}

// Layouts that appeared by themselves

fn all() -> Vec<HKL> {
    let mut b = [HKL::default(); 64];
    let n = unsafe { GetKeyboardLayoutList(Some(&mut b)) }.clamp(0, 64) as usize;
    b[..n].to_vec()
}
/// `0409:00000409`: the language and the layout, as Windows writes it in its list.
fn name(k: u32) -> Option<String> {
    let high = k >> 16;
    let id = if high & 0xf000 != 0xf000 {
        format!("{high:08X}")
    } else {
        // A second layout of a language has a number of its own.
        let list = LOCAL_MACHINE.open(r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts").ok()?;
        let want = format!("{:04x}", high & 0xfff);
        let found = list.keys().ok()?.find(|s| list.open(s).and_then(|k| k.get_string("Layout Id")).is_ok_and(|i| i.eq_ignore_ascii_case(&want)))?;
        found.to_uppercase()
    };
    Some(format!("{:04X}:{id}", k & 0xffff))
}
/// What the settings of Windows show, in upper case. `None` when it cannot be read.
fn listed() -> Option<Vec<String>> {
    let p = CURRENT_USER.open(r"Control Panel\International\User Profile").ok()?;
    let l: Vec<String> = p.keys().ok()?.filter_map(|k| p.open(k).ok()).flat_map(|k| k.values().map(|v| v.map(|v: (String, Value)| (v.0, v.1.ty())).collect::<Vec<_>>()).unwrap_or_default()).filter(|v| v.1 == Type::U32 && v.0.contains(':')).map(|v| v.0.to_uppercase()).collect();
    (!l.is_empty()).then_some(l)
}
/// Loaded layouts, as number and name, that are in no list. Languages with an input method
/// of their own have a different kind of entry and are left alone.
fn extra(loaded: &[(u32, Option<String>)], listed: &[String], default: u32) -> Vec<(u32, String)> {
    let known = |n: &String| listed.contains(n);
    // Nothing recognized means that the list was read wrongly.
    if !loaded.iter().any(|l| l.1.as_ref().is_some_and(known)) {
        return vec![];
    }
    let method = |k: u32| listed.iter().any(|l| l.contains('{') && l.starts_with(&format!("{:04X}:", k & 0xffff)));
    loaded.iter().filter_map(|(k, n)| Some((*k, n.clone()?))).filter(|(k, n)| *k != default && !known(n) && !method(*k)).collect()
}

/// Every layout is tried only once, so that nothing repeats when Windows keeps it.
#[derive(Default)]
pub struct Cleaner {
    seen: Vec<HKL>,
    tried: Vec<u32>,
}
impl Cleaner {
    pub fn look(&mut self) {
        let now = all();
        if now == self.seen {
            return;
        }
        self.seen = now.clone();
        let Some(listed) = listed() else { return };
        let mut d = HKL::default();
        let _ = unsafe { SystemParametersInfoW(SPI_GETDEFAULTINPUTLANG, 0, Some(&mut d as *mut _ as _), Default::default()) };
        let loaded: Vec<_> = now.iter().map(|k| k.0 as usize as u32).map(|k| (k, name(k))).collect();
        for (k, name) in extra(&loaded, &listed, d.0 as usize as u32) {
            if self.tried.contains(&k) {
                continue;
            }
            self.tried.push(k);
            let h = now.iter().find(|h| h.0 as usize as u32 == k).copied().unwrap_or_default();
            let first = unsafe { UnloadKeyboardLayout(h) }.is_ok();
            let gone = || !all().contains(&h);
            let second = !gone() && uninstall(&name);
            crate::log(&format!("layout {name} is not in the list of Windows, removed: {} ({first}, {second})", gone()));
        }
        self.seen = all();
    }
}
/// The documented way, which has no import library.
fn uninstall(name: &str) -> bool {
    unsafe {
        let Ok(m) = LoadLibraryExW(w!("input.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return false };
        let ok = GetProcAddress(m, s!("InstallLayoutOrTip")).is_some_and(|f| {
            let f: extern "system" fn(PCWSTR, u32) -> BOOL = std::mem::transmute(f);
            let s = HSTRING::from(name);
            f(PCWSTR(s.as_ptr()), 1).as_bool()
        });
        let _ = FreeLibrary(m);
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_programs() {
        let m = parse("0x041b041b\tc:\\a b\\x.exe\nnonsense\n0xzz\tq\n");
        assert_eq!(m.len(), 1);
        assert_eq!(write(&m), "0x041b041b\tc:\\a b\\x.exe\n");
        assert_eq!(parse(&write(&m)), m);
    }

    #[test]
    fn finds_extra_layouts() {
        let (sk, us) = (0x041b_041b, 0x0409_0409);
        let l = |k: u32| (k, name(k));
        assert_eq!(name(sk).as_deref(), Some("041B:0000041B"));
        let list = vec!["041B:0000041B".to_string()];
        assert_eq!(extra(&[l(sk), l(us)], &list, sk), [(us, "0409:00000409".into())]);
        // The default one, a list that fits nothing, and an unknown layout.
        assert_eq!(extra(&[l(sk), l(us)], &list, us), []);
        assert_eq!(extra(&[l(us)], &list, sk), []);
        assert_eq!(extra(&[l(sk), (0xf0ff_0409, None)], &list, sk), []);
        // An input method, here Japanese.
        let ja = vec![list[0].clone(), "0411:{03B5835F-F03C-411B-9CE2-AA23E1171E36}{A76C93D9-5523-4E90-AAFA-4DB112F9AC76}".into()];
        assert_eq!(extra(&[l(sk), l(0x0411_0411)], &ja, sk), []);
    }

    #[test]
    fn gives_shortcuts_back() {
        // Left by a copy that was killed.
        free_shortcuts();
        let k = CURRENT_USER.create(TOGGLE).unwrap();
        let old = NAMES.map(|n| k.get_string(n).ok());
        k.set_string("Hotkey", "1").unwrap();
        let _ = k.remove_value("Layout Hotkey");
        fix_shortcuts();
        // Twice, as after a crash: the note keeps the first state.
        fix_shortcuts();
        assert!(NAMES.iter().all(|n| k.get_string(n).as_deref() == Ok("3")));
        free_shortcuts();
        assert_eq!(k.get_string("Hotkey").as_deref(), Ok("1"));
        assert!(k.get_string("Layout Hotkey").is_err());
        free_shortcuts();
        assert_eq!(k.get_string("Hotkey").as_deref(), Ok("1"));
        for (n, v) in NAMES.iter().zip(old) {
            match v {
                Some(v) => k.set_string(n, v).unwrap(),
                None => drop(k.remove_value(n)),
            }
        }
    }
}
