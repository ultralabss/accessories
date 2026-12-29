//! Keyboard layouts: which there are, and switching to one of them at once. Windows' own switcher
//! (Win+Space) opens a window of Explorer first, which can take seconds.
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Globalization::*,
        System::{Com::*, Registry::*},
        UI::{Input::KeyboardAndMouse::*, TextServices::*, WindowsAndMessaging::*},
    },
};

fn wide(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
}
/// The language is the lower half.
fn language(k: isize) -> u32 {
    k as u32 & 0xffff
}
fn locale(id: u32, what: u32) -> Option<String> {
    let mut b = [0u16; 128];
    (unsafe { GetLocaleInfoW(id, what, Some(&mut b)) } > 1).then(|| wide(&b))
}
/// Three letters, such as SLK.
pub fn short(k: isize) -> Option<String> {
    locale(language(k), LOCALE_SISO639LANGNAME2).map(|s| s.to_uppercase())
}

/// The layout the program in front types with.
pub fn current() -> isize {
    unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)).0 as isize }
}
pub fn all() -> Vec<isize> {
    if cfg!(feature = "shots") && std::env::var_os("ULTRA_TEST_KEYS").is_some() {
        return vec![0x041b_041b, 0x0409_0409, 0x0405_0405];
    }
    let mut b = [HKL::default(); 32];
    let n = unsafe { GetKeyboardLayoutList(Some(&mut b)) }.clamp(0, 32) as usize;
    b[..n].iter().map(|k| k.0 as isize).collect()
}

fn text(key: HKEY, sub: &str, name: PCWSTR) -> Option<String> {
    let mut b = [0u16; 200];
    let mut n = size_of_val(&b) as u32;
    unsafe { RegGetValueW(key, &HSTRING::from(sub), name, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) }.ok().ok()?;
    Some(wide(&b))
}
/// The name of the layout itself, such as "Slovak (QWERTY)".
fn layout(k: isize) -> Option<String> {
    const LIST: &str = r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts";
    let high = (k as u32) >> 16;
    let name = |id: &str| text(HKEY_LOCAL_MACHINE, &format!("{LIST}\\{id}"), w!("Layout Text"));
    if high & 0xf000 != 0xf000 {
        return name(&format!("{high:08X}"));
    }
    // A second layout of a language has a number of its own.
    let id = format!("{:04x}", high & 0xfff);
    unsafe {
        let mut key = HKEY::default();
        RegOpenKeyExW(HKEY_LOCAL_MACHINE, &HSTRING::from(LIST), None, KEY_READ, &mut key).ok().ok()?;
        let mut found = None;
        for n in 0.. {
            let (mut b, mut len) = ([0u16; 64], 64);
            if RegEnumKeyExW(key, n, Some(PWSTR(b.as_mut_ptr())), &mut len, None, None, None, None).is_err() {
                break;
            }
            let sub = wide(&b);
            if text(key, &sub, w!("Layout Id")).is_some_and(|i| i.eq_ignore_ascii_case(&id)) {
                found = name(&sub);
                break;
            }
        }
        let _ = RegCloseKey(key);
        found
    }
}
/// Names for a menu: the language, and the layout as well where a language has several.
pub fn names(list: &[isize]) -> Vec<String> {
    let one = |k: &isize| {
        let n = locale(language(*k), LOCALE_SLOCALIZEDLANGUAGENAME).or_else(|| short(*k)).unwrap_or_default();
        let mut c = n.chars();
        let n = c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect());
        let several = list.iter().filter(|o| language(**o) == language(*k)).count() > 1;
        match layout(*k).filter(|_| several || n.is_empty()) {
            Some(l) if n.is_empty() => l,
            Some(l) => format!("{n} – {l}"),
            None => n,
        }
    };
    list.iter().map(one).collect()
}

/// Asks the window in front, which obeys at once, and then Windows for all others, as its own
/// switcher does. The second way also reaches programs with administrator rights.
pub fn choose(k: isize) {
    let hkl = HKL(k as _);
    unsafe {
        let front = GetForegroundWindow();
        let mut i = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let focus = GetGUIThreadInfo(GetWindowThreadProcessId(front, None), &mut i).ok().map(|_| i.hwndFocus).filter(|h| !h.is_invalid());
        let _ = PostMessageW(Some(focus.unwrap_or(front)), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(k));
        // The user may want every program to keep a layout of its own.
        let mut own = BOOL(0);
        let _ = SystemParametersInfoW(SPI_GETTHREADLOCALINPUTSETTINGS, 0, Some(&mut own as *mut _ as _), Default::default());
        if own.as_bool() {
            return;
        }
    }
    let hkl = hkl.0 as isize;
    crate::aside::run(move || unsafe {
        let r = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)
            .and_then(|m| m.ActivateProfile(TF_PROFILETYPE_KEYBOARDLAYOUT, language(hkl) as u16, &GUID::zeroed(), &GUID::zeroed(), HKL(hkl as _), TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE));
        if let Err(e) = r {
            crate::log(&format!("keyboard layout: {e}"));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_have_names() {
        // Slovak, and US twice, once with the layout of the United Kingdom.
        let l = [0x041b_041b, 0x0409_0409, 0x0809_0409];
        let n = names(&l);
        assert_eq!(short(l[0]).as_deref(), Some("SLK"));
        assert!(!n[0].is_empty() && !n[0].contains('–'), "{n:?}");
        // Wine does not know the names of layouts.
        if layout(l[1]).is_some() {
            assert!(n[1].contains('–') && n[1] != n[2], "{n:?}");
        }
        assert!(!all().is_empty());
    }

    /// A window of ours changes at once.
    #[test]
    fn asks_the_window() {
        let k = all()[0];
        choose(k);
        assert!(crate::aside::finish(std::time::Duration::from_secs(5)));
    }
}
