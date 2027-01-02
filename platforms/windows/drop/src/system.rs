//! What is asked of Windows: folders, settings, the clipboard, choosing files.
use crate::config;
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::mpsc::{channel, Receiver},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Globalization::GetUserDefaultLocaleName,
        System::{Com::*, Power::*, SystemInformation::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

/// Where all parts keep their files. A missing folder tells a new user, so reading must not make it.
pub fn dir() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories")
}
pub fn data_dir() -> PathBuf {
    let d = dir();
    let _ = std::fs::create_dir_all(&d);
    d
}
/// Never with names of files or devices, which may be private.
pub fn log(s: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("drop.log")) {
        let _ = writeln!(f, "{s}");
    }
}

/// From the file that all parts share.
pub struct Settings {
    pub sk: bool,
    pub glass: bool,
    /// Whether others see this computer; `None` when it was never used.
    pub on: Option<bool>,
    /// Folders open in our own file manager.
    pub files: bool,
}
pub fn settings() -> Settings {
    let m = config::parse(&config::read(&dir().join("island.cfg")).unwrap_or_default());
    let get = |k: &str| m.get(k).map(String::as_str);
    let mut b = [0u16; 85];
    unsafe { GetUserDefaultLocaleName(&mut b) };
    let sk = match get("lang") {
        Some("sk") => true,
        Some("en") => false,
        _ => b[..2] == [b's' as u16, b'k' as u16],
    };
    Settings { sk, glass: get("style") != Some("solid"), on: get("drop").map(|v| v == "1"), files: get("files") != Some("0") }
}
/// The servers for signing in and for the devices of accounts, if both are set.
pub fn servers() -> Option<(String, String)> {
    let c = config::parse(&config::read(&dir().join("island.cfg")).unwrap_or_default());
    Some((c.get("account_issuer")?.clone(), c.get("account_api")?.clone()))
}
/// Shows an address in the user's browser.
pub fn browse(url: &str) -> bool {
    let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL) };
    r.0 as usize > 32
}
/// The message of all parts that the settings are not what they were.
pub fn changed() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.SettingsChanged")) })
}
pub fn set_on(on: bool) {
    let v = [("drop".to_string(), if on { "1" } else { "0" }.to_string())];
    if let Err(e) = config::set(&data_dir().join("island.cfg"), &v) {
        log(&format!("settings: {e}"));
    }
    tell();
}
pub fn tell() {
    let _ = unsafe { PostMessageW(Some(HWND_BROADCAST), changed(), WPARAM(0), LPARAM(0)) };
}

/// The same shade as in the search.
pub fn accent_color() -> Option<[u8; 3]> {
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    if let Some(c) = crate::accent::chosen(&config::read(&data_dir().join("island.cfg")).unwrap_or_default()) {
        return Some(c);
    }
    let s = UISettings::new().ok()?;
    let get = |k| s.GetColorValue(k).ok().map(|c| [c.R, c.G, c.B]);
    let c = get(UIColorType::Accent)?;
    let bright = 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32;
    if bright < 60.0 { get(UIColorType::AccentLight1) } else { Some(c) }
}
pub fn animations() -> bool {
    let mut on = BOOL(1);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as _), Default::default()) };
    on.as_bool()
}

/// The name of this computer as it was written, not in capitals.
pub fn computer() -> String {
    let mut b = [0u16; 256];
    let mut n = b.len() as u32;
    let r = unsafe { GetComputerNameExW(ComputerNamePhysicalDnsHostname, Some(PWSTR(b.as_mut_ptr())), &mut n) };
    let s = if r.is_ok() { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() };
    if s.is_empty() { "Windows PC".into() } else { s }
}
/// By its maker, so a computer with a backup battery is not taken for a notebook.
pub fn laptop() -> bool {
    [PlatformRoleMobile, PlatformRoleSlate].contains(&unsafe { PowerDeterminePlatformRoleEx(POWER_PLATFORM_ROLE_V2) })
}
pub fn downloads() -> PathBuf {
    let known = unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) }.ok().and_then(|p| {
        let s = unsafe { p.to_string() }.ok();
        unsafe { CoTaskMemFree(Some(p.0 as _)) };
        s
    });
    known.map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Downloads"))
}

/// A game, a film or a presentation has the whole screen, so nothing may come over it.
pub fn full_screen() -> bool {
    matches!(unsafe { SHQueryUserNotificationState() }, Ok(QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE))
}

/// Shows a file in its folder.
pub fn show(p: &Path, own: bool) {
    if own {
        // Its window may come to the front.
        let _ = unsafe { AllowSetForegroundWindow(u32::MAX) };
        let run = std::env::current_exe().and_then(|e| std::process::Command::new(e).args(["--files", "--select"]).arg(p).spawn());
        match run {
            Ok(_) => return,
            Err(e) => log(&format!("files: {e}")),
        }
    }
    let p = p.to_path_buf();
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let r = SHParseDisplayNameSafe(&p).and_then(|id| {
            let r = SHOpenFolderAndSelectItems(id, None, 0);
            CoTaskMemFree(Some(id as _));
            r
        });
        if let Err(e) = r {
            log(&format!("show: {e}"));
        }
        CoUninitialize();
    });
}
#[allow(non_snake_case)]
unsafe fn SHParseDisplayNameSafe(p: &Path) -> Result<*const Common::ITEMIDLIST> {
    let mut id = std::ptr::null_mut();
    unsafe { SHParseDisplayName(&HSTRING::from(p.as_os_str()), None, &mut id, 0, None)? };
    Ok(id)
}

/// Text from the clipboard.
pub fn paste(h: HWND) -> String {
    use windows::Win32::System::{DataExchange::*, Memory::*, Ole::CF_UNICODETEXT};
    unsafe {
        if OpenClipboard(Some(h)).is_err() {
            return String::new();
        }
        let mut s = String::new();
        if let Ok(d) = GetClipboardData(CF_UNICODETEXT.0 as u32) {
            let m = HGLOBAL(d.0);
            let p = GlobalLock(m) as *const u16;
            if !p.is_null() {
                let b = std::slice::from_raw_parts(p, GlobalSize(m) / 2);
                s = String::from_utf16_lossy(b.split(|c| *c == 0).next().unwrap_or(&[]));
                let _ = GlobalUnlock(m);
            }
        }
        let _ = CloseClipboard();
        s
    }
}

/// Lets the user choose files, in a window of Windows on its own thread. Nothing comes when it was cancelled.
pub fn pick(owner: HWND, title: &'static str, wake: impl FnOnce() + Send + 'static) -> Receiver<Vec<PathBuf>> {
    let (tx, rx) = channel();
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        let r = unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            let r = choose(HWND(owner as _), title);
            CoUninitialize();
            r
        };
        let _ = tx.send(r.unwrap_or_default());
        wake();
    });
    rx
}
unsafe fn choose(owner: HWND, title: &str) -> Result<Vec<PathBuf>> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        d.SetOptions(d.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST)?;
        d.SetTitle(&HSTRING::from(title))?;
        d.Show(Some(owner))?;
        let list = d.GetResults()?;
        let mut v = vec![];
        for i in 0..list.GetCount()? {
            let p = list.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
            if let Ok(s) = p.to_string() {
                v.push(PathBuf::from(s));
            }
            CoTaskMemFree(Some(p.0 as _));
        }
        Ok(v)
    }
}

/// Files that were let go over the window, and where.
pub fn dropped(h: HDROP) -> (Vec<PathBuf>, POINT) {
    use std::os::windows::ffi::OsStringExt;
    unsafe {
        let n = DragQueryFileW(h, u32::MAX, None);
        let list = (0..n).map(|i| {
            let mut b = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
            let l = DragQueryFileW(h, i, Some(&mut b)) as usize;
            std::ffi::OsString::from_wide(&b[..l]).into()
        });
        let list = list.collect();
        let mut p = POINT::default();
        let _ = DragQueryPoint(h, &mut p);
        DragFinish(h);
        (list, p)
    }
}
