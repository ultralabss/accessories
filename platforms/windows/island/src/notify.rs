//! New notifications of Windows. A program without a package may read them but is not told about new
//! ones, so they are looked for. Nothing is kept or sent anywhere.
use std::{
    collections::HashSet,
    ffi::c_void,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use windows::{
    core::*,
    UI::Notifications::{Management::*, *},
    Win32::{
        Foundation::*,
        Storage::EnhancedStorage::PKEY_AppUserModel_ID,
        System::{Com::*, LibraryLoader::*},
        UI::{
            Shell::{PropertiesSystem::*, *},
            WindowsAndMessaging::*,
        },
    },
};

pub struct Note {
    pub id: u32,
    pub app: String,
    /// What Windows knows the program by.
    pub aumid: String,
    pub title: String,
    pub body: String,
    pub icon: Option<(u32, u32, Vec<u8>)>,
    pub came: Instant,
}

/// Turned on in the settings, and nothing asks for silence.
pub static ON: AtomicBool = AtomicBool::new(false);
pub static DISCORD: AtomicBool = AtomicBool::new(true);
static NEW: Mutex<Vec<Note>> = Mutex::new(vec![]);

pub fn take() -> Vec<Note> {
    std::mem::take(&mut NEW.lock().unwrap())
}

pub fn is_discord(aumid: &str) -> bool {
    aumid.to_ascii_lowercase().contains("discord")
}

/// Do Not Disturb of Windows; `false` where it cannot be read. See `../../helpers/src/modes/quiet.rs`.
fn quiet() -> bool {
    type F = unsafe extern "system" fn(*const u64, *const c_void, *const c_void, *mut u32, *mut c_void, *mut u32) -> NTSTATUS;
    /// `WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED`
    const NAME: u64 = 0x0d83063ea3bf1c75;
    unsafe {
        let Some(f) = GetModuleHandleW(w!("ntdll.dll")).ok().and_then(|m| GetProcAddress(m, s!("NtQueryWnfStateData"))) else { return false };
        let f: F = std::mem::transmute(f);
        let (mut stamp, mut v, mut n) = (0u32, 0u32, 4u32);
        f(&NAME, std::ptr::null(), std::ptr::null(), &mut stamp, &mut v as *mut _ as _, &mut n).is_ok() && n == 4 && v != 0
    }
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(600).collect()
}

fn read(n: &UserNotification, id: u32) -> Option<Note> {
    let b = n.Notification().and_then(|n| n.Visual()).and_then(|v| v.GetBinding(&KnownNotificationBindings::ToastGeneric()?)).and_then(|b| b.GetTextElements());
    let mut texts: Vec<String> = b.map(|b| b.into_iter().filter_map(|t| t.Text().ok()).map(|t| one_line(&t.to_string())).filter(|t| !t.is_empty()).collect()).unwrap_or_default();
    let info = n.AppInfo().ok();
    let aumid = info.as_ref().and_then(|a| a.AppUserModelId().ok()).map_or(String::new(), |s| s.to_string());
    let app = info.and_then(|a| a.DisplayInfo().ok()?.DisplayName().ok()).map_or(String::new(), |s| s.to_string());
    let app = if app.is_empty() { "Windows".into() } else { app };
    if texts.is_empty() {
        return None;
    }
    let title = texts.remove(0);
    Some(Note { id, app, aumid, title, body: texts.join(" "), icon: None, came: Instant::now() })
}

/// Those that were not there the last time; after a pause none of them, as they are no news.
fn look(known: &mut Option<HashSet<u32>>) -> Result<Vec<Note>> {
    let l = UserNotificationListener::Current()?;
    let s = l.GetAccessStatus()?;
    if s != UserNotificationListenerAccessStatus::Allowed {
        return Err(Error::new(E_ACCESSDENIED, format!("access {}", s.0)));
    }
    let all: Vec<_> = l.GetNotificationsAsync(NotificationKinds::Toast)?.join()?.into_iter().filter_map(|n| Some((n.Id().ok()?, n))).collect();
    let ids = all.iter().map(|n| n.0).collect();
    let Some(old) = known.replace(ids) else { return Ok(vec![]) };
    let mut new: Vec<_> = all.iter().filter(|n| !old.contains(&n.0)).filter_map(|(id, n)| read(n, *id)).collect();
    new.sort_by_key(|n| n.id);
    Ok(new)
}

/// Stands in for Windows while it is tried out: lines `program|title|text` of a file.
#[cfg(feature = "shots")]
fn tried(known: &mut Option<HashSet<u32>>) -> Option<Vec<Note>> {
    let s = std::fs::read_to_string(std::env::var("ULTRA_TEST_NOTES").ok()?).unwrap_or_default();
    let old = known.replace((0..s.lines().count() as u32).collect()).unwrap_or_default();
    let notes = s.lines().enumerate().filter(|(i, _)| !old.contains(&(*i as u32))).map(|(i, l)| {
        let p: Vec<_> = l.split('|').collect();
        Note { id: i as u32, app: p[0].into(), aumid: p[0].into(), title: p[1].into(), body: p[2].into(), icon: None, came: Instant::now() }
    });
    Some(notes.collect())
}

pub fn start(owner: HWND, msg: u32) {
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let (mut known, mut said) = (None, String::new());
        loop {
            std::thread::sleep(Duration::from_millis(1000));
            if !ON.load(Ordering::Relaxed) || crate::news::HIDDEN.load(Ordering::Relaxed) || quiet() {
                known = None;
                continue;
            }
            #[cfg(feature = "shots")]
            let new = tried(&mut known).map_or_else(|| look(&mut known), Ok);
            #[cfg(not(feature = "shots"))]
            let new = look(&mut known);
            let (mut new, say) = new.map_or_else(|e| (vec![], e.message()), |v| (v, "read".into()));
            if say != said {
                crate::log(&format!("notifications: {say}"));
                said = say;
            }
            new.retain(|n| DISCORD.load(Ordering::Relaxed) || !is_discord(&n.aumid));
            if new.is_empty() {
                continue;
            }
            for n in &mut new {
                n.icon = crate::files::thumbnail(Path::new(&place(&n.aumid)), 96).ok().filter(|_| !n.aumid.is_empty());
            }
            NEW.lock().unwrap().extend(new);
            let _ = unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0)) };
        }
    });
}

fn place(aumid: &str) -> String {
    format!("shell:AppsFolder\\{aumid}")
}

/// Brings the program to the front or starts it, and takes the notification away from Windows, as a
/// click on its own does. Where exactly it leads to is known to Windows only.
pub fn open(id: u32, aumid: String) {
    struct Find(String, HWND);
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let f = &mut *(l.0 as *mut Find);
        if !IsWindowVisible(h).as_bool() {
            return true.into();
        }
        let name = SHGetPropertyStoreForWindow::<IPropertyStore>(h).and_then(|s| s.GetValue(&PKEY_AppUserModel_ID)).map_or(String::new(), |v| v.to_string());
        if name.eq_ignore_ascii_case(&f.0) {
            f.1 = h;
        }
        f.1.is_invalid().into()
    }
    if !aumid.is_empty() {
        let mut f = Find(aumid, HWND::default());
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&mut f as *mut _ as isize));
            if f.1.is_invalid() {
                ShellExecuteW(None, w!("open"), &HSTRING::from(place(&f.0)), None, None, SW_SHOWNORMAL);
            } else {
                if IsIconic(f.1).as_bool() {
                    let _ = ShowWindowAsync(f.1, SW_RESTORE);
                }
                let _ = SetForegroundWindow(f.1);
            }
        }
    }
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let _ = UserNotificationListener::Current().and_then(|l| l.RemoveNotification(id));
    });
}
