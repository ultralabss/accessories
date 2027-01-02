//! Looks which program is in front, for the widget of screen time. Runs only while there is one.
use crate::{data_dir, log, paint::PICTURES, usage::{self, Day, Games}};
use std::{
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Gdi::*, Imaging::*},
        System::{Com::{StructuredStorage::*, *}, Diagnostics::ToolHelp::*, Power::*, SystemInformation::*, Threading::*},
        UI::{Input::KeyboardAndMouse::*, Shell::{PropertiesSystem::*, *}, WindowsAndMessaging::*},
    },
};

pub static DAY: Mutex<Option<Day>> = Mutex::new(None);
/// Of two weeks, only while there is a widget of games.
pub static GAMES: Mutex<Option<Games>> = Mutex::new(None);
const PACE: Duration = Duration::from_secs(5);
/// Without a key or the mouse for this long nobody is there, unless a film plays.
const AWAY: u32 = 5 * 60 * 1000;

fn file() -> PathBuf {
    data_dir().join("screen.json")
}
/// There is a widget again: goes on where the day was left.
pub fn begin() {
    DAY.lock().unwrap().get_or_insert_with(|| std::fs::read_to_string(file()).ok().and_then(|s| Day::parse(&s)).unwrap_or_default());
}
fn games_file() -> PathBuf {
    data_dir().join("games.json")
}
pub fn begin_games() {
    GAMES.lock().unwrap().get_or_insert_with(|| std::fs::read_to_string(games_file()).ok().and_then(|s| Games::parse(&s)).unwrap_or_default());
}
pub fn forget_games() {
    *GAMES.lock().unwrap() = None;
    let _ = std::fs::remove_file(games_file());
}
/// The last widget of this kind was removed, so nothing is remembered either.
pub fn forget() {
    *DAY.lock().unwrap() = None;
    let _ = std::fs::remove_file(file());
}

fn present() -> bool {
    let mut l = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, ..Default::default() };
    if !unsafe { GetLastInputInfo(&mut l) }.as_bool() || unsafe { GetTickCount() }.wrapping_sub(l.dwTime) < AWAY {
        return true;
    }
    // Whatever plays a film asks Windows to leave the display on.
    let mut state = 0u32;
    let r = unsafe { CallNtPowerInformation(SystemExecutionState, None, 0, Some(&mut state as *mut _ as _), 4) };
    r.is_ok() && state & ES_DISPLAY_REQUIRED.0 != 0
}
fn text(p: PWSTR) -> Option<String> {
    let t = unsafe { p.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(p.0 as _)) };
    t.map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}
/// Games with an anti-cheat: their processes are left alone, the list of what runs is enough.
const GUARDED: [(&str, &str, &str); 3] = [
    ("valorant-win64-shipping.exe", VALORANT, "VALORANT"),
    ("valorant.exe", VALORANT, "VALORANT"),
    ("league of legends.exe", LEAGUE, "League of Legends"),
];
pub const LEAGUE: &str = "riot:league_of_legends";
pub const VALORANT: &str = "riot:valorant";
/// The file name of a program, without opening it.
fn listed(pid: u32) -> Option<String> {
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut r = Process32FirstW(all, &mut e);
        while r.is_ok() && e.th32ProcessID != pid {
            r = Process32NextW(all, &mut e);
        }
        let _ = CloseHandle(all);
        r.ok()?;
        Some(String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0)]).to_lowercase())
    }
}
/// `None` on the lock screen and where Windows does not tell.
fn front() -> Option<Option<(String, String)>> {
    const AUMID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };
    const ABOUT: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x0CEF7D53_FA64_11D1_A203_0000F81FEDEE), pid: 3 };
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() {
            return None;
        }
        let mut c = [0u16; 32];
        let n = GetClassNameW(h, &mut c).max(0) as usize;
        if matches!(String::from_utf16_lossy(&c[..n]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
            return Some(None);
        }
        let (mut pid, mut b, mut n) = (0, [0u16; 1024], 1024);
        GetWindowThreadProcessId(h, Some(&mut pid));
        let file = listed(pid)?;
        if let Some(g) = GUARDED.iter().find(|g| g.0 == file) {
            return Some(Some((g.1.into(), g.2.into())));
        }
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok()?;
        let path = String::from_utf16_lossy(&b[..n as usize]);
        let exe = path.rsplit('\\').next().unwrap_or("").to_lowercase();
        let item = |s: &str| SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(s), None);
        match exe.as_str() {
            "lockapp.exe" | "logonui.exe" => None,
            // Programs from the Store share one process.
            "applicationframehost.exe" => {
                let s: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
                let id = text(PropVariantToStringAlloc(&s.GetValue(&AUMID).ok()?).ok()?)?;
                let name = text(item(&format!(r"shell:AppsFolder\{id}")).ok()?.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?)?;
                Some(Some((format!("app:{id}"), name)))
            }
            _ => {
                let about = item(&path).ok().and_then(|i| i.GetString(&ABOUT).ok()).and_then(text);
                let name = about.unwrap_or_else(|| path.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").to_string());
                Some(Some((path, name)))
            }
        }
    }
}

/// One look at a time; tells when to come again and whether a new picture is there.
pub fn watch() -> impl FnMut() -> (Duration, bool) {
    let mut last: Option<Instant> = None;
    let mut saved = Instant::now();
    let mut failed: Vec<String> = vec![];
    let mut names: Vec<(isize, u32, Option<(String, String)>)> = vec![];
    move || {
        let gone = last.replace(Instant::now()).map(|l| l.elapsed()).unwrap_or_default();
        // It rested, or the computer slept.
        let secs = if gone > PACE * 3 { 0.0 } else { gone.as_secs_f32() };
        if secs > 0.0 && present() {
            // The same window as before is not asked again.
            let h = unsafe { GetForegroundWindow() };
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            let known = names.iter().find(|n| (n.0, n.1) == (h.0 as isize, pid)).map(|n| Some(n.2.clone()));
            let now = known.unwrap_or_else(|| {
                let f = front();
                if let Some(f) = &f {
                    names.truncate(30);
                    names.insert(0, (h.0 as isize, pid, f.clone()));
                }
                f
            });
            if let Some(app) = now {
                let t = unsafe { GetLocalTime() };
                let day = crate::data::day_of(t.wYear as i64, t.wMonth as i64, t.wDay as i64);
                if let (Some(g), Some(a)) = (GAMES.lock().unwrap().as_mut(), app.as_ref().filter(|a| usage::game(&a.0))) {
                    g.add(day, secs, &a.0, &a.1);
                }
                if let Some(d) = DAY.lock().unwrap().as_mut() {
                    d.add(day, t.wHour as usize, secs, app.as_ref().map(|a| (a.0.as_str(), a.1.as_str())));
                }
            }
        }
        let Some(d) = DAY.lock().unwrap().clone() else { return (PACE, false) };
        if saved.elapsed() > Duration::from_secs(60) {
            saved = Instant::now();
            keep();
        }
        let mut new = false;
        let t = unsafe { GetLocalTime() };
        let today = crate::data::day_of(t.wYear as i64, t.wMonth as i64, t.wDay as i64);
        let games: Vec<_> = GAMES.lock().unwrap().iter().flat_map(|g| g.top(today)).take(4).collect();
        for a in d.top(4).into_iter().chain(&games) {
            if failed.contains(&a.key) || PICTURES.lock().unwrap().iter().any(|p| p.0 == a.key) {
                continue;
            }
            match icon(&a.key) {
                Ok(p) => {
                    let mut all = PICTURES.lock().unwrap();
                    // Those of an earlier day are not needed any more.
                    all.retain(|p| crate::live::ours(&p.0) || d.apps.iter().chain(&games).any(|a| a.key == p.0));
                    all.push((a.key.clone(), p));
                    new = true;
                }
                Err(e) => {
                    log(&format!("icon {}: {:?}", a.key, e.code()));
                    failed.push(a.key.clone());
                }
            }
        }
        (PACE, new)
    }
}
/// At the end, so that the last minute is not lost.
pub fn keep() {
    let write = |p: PathBuf, s: String| {
        let tmp = p.with_extension("tmp");
        if let Err(e) = std::fs::write(&tmp, s).and_then(|_| std::fs::rename(&tmp, &p)) {
            log(&format!("{}: {e}", p.display()));
        }
    };
    if let Some(d) = DAY.lock().unwrap().as_ref() {
        write(file(), d.write());
    }
    if let Some(g) = GAMES.lock().unwrap().as_ref() {
        write(games_file(), g.write());
    }
}

pub fn icon(key: &str) -> Result<(u32, u32, Vec<u8>)> {
    let riot = |id: &str| format!(r"{}\Riot Games\Metadata\{id}.live\{id}.live.ico", std::env::var("PROGRAMDATA").unwrap_or_default());
    let what = key.strip_prefix("app:").map(|id| format!(r"shell:AppsFolder\{id}")).or_else(|| key.strip_prefix("riot:").map(riot)).unwrap_or(key.into());
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(what), None)?;
        let bmp = f.GetImage(SIZE { cx: 64, cy: 64 }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)?;
        let read = || -> Result<_> {
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let src = wic.CreateBitmapFromHBITMAP(bmp, HPALETTE::default(), WICBitmapUsePremultipliedAlpha)?;
            let (mut w, mut h) = (0, 0);
            src.GetSize(&mut w, &mut h)?;
            let mut px = vec![0; (w * h * 4) as usize];
            src.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
            if px.iter().all(|v| *v == 0) {
                return Err(E_FAIL.into());
            }
            if px.chunks(4).all(|p| p[3] == 0) {
                px.chunks_mut(4).for_each(|p| p[3] = 255);
            }
            Ok((w, h, px))
        };
        let r = read();
        let _ = DeleteObject(bmp.into());
        r
    }
}
