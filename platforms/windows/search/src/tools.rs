//! What Microsoft's Command Palette can do beyond finding programs and files: open windows,
//! services, the Store's catalogue, Terminal profiles, the registry, remote computers, time.
use std::{os::windows::process::CommandExt, path::PathBuf, process::Command};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Storage::FileSystem::GetDiskFreeSpaceExW,
        System::{Services::*, SystemInformation::*, Threading::*},
        UI::WindowsAndMessaging::*,
    },
};
use windows_registry::{Key, Type, CLASSES_ROOT, CURRENT_USER, LOCAL_MACHINE, USERS};

/// Open windows with their titles and programs, the one used last first.
pub fn windows() -> Vec<(isize, String, String)> {
    extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        if crate::apps::is_app(h) {
            unsafe { &mut *(l.0 as *mut Vec<isize>) }.push(h.0 as isize);
        }
        true.into()
    }
    let mut l: Vec<isize> = vec![];
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut l as *mut _ as isize)) };
    l.into_iter().map(|h| (h, crate::apps::title(h), exe(HWND(h as _)).unwrap_or_default())).collect()
}
fn exe(h: HWND) -> Option<String> {
    unsafe {
        let (mut pid, mut b, mut n) = (0, [0u16; 1024], 1024);
        GetWindowThreadProcessId(h, Some(&mut pid));
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok()?;
        Some(String::from_utf16_lossy(&b[..n as usize]))
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Service {
    pub name: String,
    pub title: String,
    pub running: bool,
}
pub fn services() -> Vec<Service> {
    let read = || -> Result<Vec<Service>> {
        unsafe {
            let m = OpenSCManagerW(None, None, SC_MANAGER_ENUMERATE_SERVICE)?;
            let (mut need, mut n, mut at) = (0, 0, 0);
            let _ = EnumServicesStatusExW(m, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, None, &mut need, &mut n, Some(&mut at), None);
            // In words of eight bytes, as the list inside wants to lie.
            let mut b = vec![0u64; (need as usize + 8192) / 8];
            let raw = std::slice::from_raw_parts_mut(b.as_mut_ptr() as *mut u8, b.len() * 8);
            at = 0;
            let r = EnumServicesStatusExW(m, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, Some(raw), &mut need, &mut n, Some(&mut at), None);
            let _ = CloseServiceHandle(m);
            r?;
            let l = std::slice::from_raw_parts(b.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, n as usize);
            Ok(l.iter()
                .map(|s| Service { name: s.lpServiceName.to_string().unwrap_or_default(), title: s.lpDisplayName.to_string().unwrap_or_default(), running: s.ServiceStatusProcess.dwCurrentState == SERVICE_RUNNING })
                // The names go into a command later.
                .filter(|s| !s.name.is_empty() && !s.name.contains(['"', '%', '&', '|', '<', '>', '^']))
                .collect())
        }
    };
    let mut l = read().unwrap_or_else(|e| {
        crate::log(&format!("services: {e}"));
        vec![]
    });
    l.sort_by_cached_key(|s| crate::find::fold(&s.title));
    l
}

#[derive(Clone, PartialEq, Debug)]
pub struct Package {
    pub name: String,
    pub id: String,
    pub version: String,
}
/// Asks Windows' package manager. Takes a second or more.
pub fn winget(q: &str) -> std::result::Result<Vec<Package>, String> {
    let out = Command::new("winget.exe")
        .args(["search", "--source", "winget", "--count", "30", "--disable-interactivity", "--query"])
        .arg(q)
        .creation_flags(CREATE_NO_WINDOW.0)
        .output()
        .map_err(|e| e.to_string())?;
    Ok(packages(&String::from_utf8_lossy(&out.stdout)))
}
/// Reads the table that winget prints: a head, a line, and columns under the head's words.
fn packages(s: &str) -> Vec<Package> {
    let l: Vec<&str> = s.lines().map(|l| l.rsplit('\r').next().unwrap_or("")).collect();
    let Some(line) = l.iter().position(|l| l.len() > 9 && l.chars().all(|c| c == '-')) else { return vec![] };
    let Some(head) = line.checked_sub(1).map(|h| l[h].chars().collect::<Vec<_>>()) else { return vec![] };
    let at: Vec<usize> = (0..head.len()).filter(|i| head[*i] != ' ' && (*i == 0 || head[i - 1] == ' ')).collect();
    if at.len() < 3 {
        return vec![];
    }
    l[line + 1..]
        .iter()
        .filter_map(|r| {
            // Wide characters take two places in the table.
            let mut cols = [String::new(), String::new(), String::new()];
            let mut x = 0;
            for c in r.chars() {
                let k = at.iter().rposition(|a| *a <= x).unwrap_or(0);
                if k < 3 {
                    cols[k].push(c);
                }
                x += if matches!(c as u32, 0x1100..=0x115f | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xfe30..=0xfe6f | 0xff00..=0xff60 | 0x1f300..=0x1faff) { 2 } else { 1 };
            }
            let [name, id, version] = cols.map(|c| c.trim().to_string());
            // Goes into a command later; an id cut short ends with an ellipsis and is of no use.
            let plain = id.contains('.') && id.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c));
            (plain && !name.is_empty()).then_some(Package { name, id, version })
        })
        .collect()
}

/// Names and ids of the profiles of Windows Terminal.
pub fn terminals() -> Vec<(String, String)> {
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default());
    let s = [r"Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json", r"Microsoft\Windows Terminal\settings.json"].iter().find_map(|p| std::fs::read_to_string(local.join(p)).ok()).unwrap_or_default();
    profiles(&s)
}
fn profiles(s: &str) -> Vec<(String, String)> {
    let v: serde_json::Value = serde_json::from_str(&plain(s)).unwrap_or_default();
    let list = v["profiles"]["list"].as_array().or(v["profiles"].as_array()).cloned().unwrap_or_default();
    list.iter()
        .filter(|p| p["hidden"] != true)
        .filter_map(|p| Some((p["name"].as_str()?.to_string(), p["guid"].as_str()?.to_string())))
        .filter(|p| p.1.chars().all(|c| c.is_ascii_hexdigit() || "{}-".contains(c)))
        .collect()
}
/// Without comments and commas before a closing bracket, which people leave in that file.
fn plain(s: &str) -> String {
    let c: Vec<char> = s.trim_start_matches('\u{feff}').chars().collect();
    let (mut out, mut i, mut quoted) = (String::new(), 0, false);
    while i < c.len() {
        match (quoted, c[i], c.get(i + 1)) {
            (true, '\\', Some(n)) => {
                out.extend(['\\', *n]);
                i += 2;
                continue;
            }
            (_, '"', _) => quoted = !quoted,
            (false, '/', Some('/')) => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            (false, '/', Some('*')) => {
                i += 2;
                while i < c.len() && !(c[i - 1] == '*' && c[i] == '/' ) {
                    i += 1;
                }
                i += 1;
                continue;
            }
            (false, ']' | '}', _) => {
                let n = out.trim_end().len();
                if out[..n].ends_with(',') {
                    out.truncate(n - 1);
                }
            }
            _ => {}
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

/// Computers connected to before with Remote Desktop.
pub fn remotes() -> Vec<String> {
    let base = r"Software\Microsoft\Terminal Server Client";
    let mut l: Vec<String> = vec![];
    if let Ok(k) = CURRENT_USER.open(format!(r"{base}\Default")) {
        l.extend(k.values().into_iter().flatten().filter(|v| v.0.starts_with("MRU")).filter_map(|v| k.get_string(v.0).ok()));
    }
    if let Ok(k) = CURRENT_USER.open(format!(r"{base}\Servers")) {
        l.extend(k.keys().into_iter().flatten());
    }
    l.retain(|s| host(s));
    l.sort();
    l.dedup();
    l
}
/// A name or address of a computer, and nothing that could be an option.
pub fn host(s: &str) -> bool {
    !s.is_empty() && s.starts_with(|c: char| c.is_ascii_alphanumeric()) && s.chars().all(|c| c.is_ascii_alphanumeric() || ".-:_".contains(c))
}

/// A place in the registry: its keys, and names with values. `None` when it does not exist.
pub struct Place {
    pub path: String,
    pub keys: Vec<String>,
    pub values: Vec<(String, String)>,
}
pub fn registry(typed: &str) -> Option<Place> {
    let (root, rest) = typed.split_once('\\')?;
    let (root, key): (_, &Key) = match root.to_uppercase().as_str() {
        "HKCU" | "HKEY_CURRENT_USER" => ("HKEY_CURRENT_USER", CURRENT_USER),
        "HKLM" | "HKEY_LOCAL_MACHINE" => ("HKEY_LOCAL_MACHINE", LOCAL_MACHINE),
        "HKCR" | "HKEY_CLASSES_ROOT" => ("HKEY_CLASSES_ROOT", CLASSES_ROOT),
        "HKU" | "HKEY_USERS" => ("HKEY_USERS", USERS),
        _ => return None,
    };
    // The last part may still be on the way: then the keys that begin like it.
    let rest = rest.trim_start_matches('\\');
    let open = |p: &str| if p.is_empty() { key.open("").ok() } else { key.open(p).ok() };
    let (path, k, begin) = match open(rest.trim_end_matches('\\')) {
        Some(k) => (rest.trim_end_matches('\\'), k, String::new()),
        None => {
            let (up, last) = rest.rsplit_once('\\').unwrap_or(("", rest));
            (up, open(up)?, last.to_lowercase())
        }
    };
    let keys: Vec<String> = k.keys().ok()?.filter(|n| n.to_lowercase().starts_with(&begin)).take(200).collect();
    let values = if begin.is_empty() { k.values().ok()?.take(200).map(|(n, v)| (n, show(&v))).collect() } else { vec![] };
    Some(Place { path: if path.is_empty() { root.into() } else { format!("{root}\\{path}") }, keys, values })
}
fn show(v: &windows_registry::Value) -> String {
    match v.ty() {
        Type::U32 => u32::try_from(v.clone()).map_or(String::new(), |n| format!("{n} (0x{n:x})")),
        Type::U64 => u64::try_from(v.clone()).map_or(String::new(), |n| format!("{n} (0x{n:x})")),
        Type::String | Type::ExpandString | Type::MultiString => String::from_utf16_lossy(v.as_wide()).trim_end_matches('\0').replace('\0', " · "),
        _ => v.iter().take(40).map(|b| format!("{b:02x} ")).collect(),
    }
}

/// Year, month, day, weekday from Sunday, hour, minute, second.
pub fn now() -> [u32; 7] {
    let t = unsafe { GetLocalTime() };
    [t.wYear, t.wMonth, t.wDay, t.wDayOfWeek, t.wHour, t.wMinute, t.wSecond].map(u32::from)
}
/// Number of the week as calendars in Europe count it.
pub fn week([y, m, d, wd, ..]: [u32; 7]) -> u32 {
    let leap = |y: u32| y % 4 == 0 && y % 100 != 0 || y % 400 == 0;
    let day = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][m as usize - 1] + d + (m > 2 && leap(y)) as u32;
    let w = (day + 10 - if wd == 0 { 7 } else { wd }) / 7;
    let long = |y: u32| {
        let p = |y: u32| (y + y / 4 - y / 100 + y / 400) % 7;
        52 + (p(y) == 4 || p(y - 1) == 3) as u32
    };
    match w {
        0 => long(y - 1),
        w if w > long(y) => 1,
        w => w,
    }
}

/// Work of the processor since the last question, in percent; used and whole memory; free and
/// whole disk with Windows, in bytes.
#[derive(Default)]
pub struct Meter(u64, u64);
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Load {
    pub cpu: u32,
    pub ram: (u64, u64),
    pub disk: (u64, u64),
    pub up: u64,
}
impl Meter {
    pub fn read(&mut self) -> Load {
        let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let (mut free, mut all) = (0, 0);
        unsafe {
            let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
            let _ = GlobalMemoryStatusEx(&mut m);
            let _ = GetDiskFreeSpaceExW(w!("C:\\"), Some(&mut free), Some(&mut all), None);
        }
        let n = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
        // The kernel's time holds the idle time too.
        let (idle, busy) = (n(i), n(k) + n(u));
        let (di, db) = (idle.saturating_sub(self.0), busy.saturating_sub(self.1));
        *self = Meter(idle, busy);
        Load { cpu: (100 * db.saturating_sub(di) / db.max(1)) as u32, ram: (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys), disk: (free, all), up: unsafe { GetTickCount64() } / 60_000 }
    }
}

/// Splits what was typed after `>` into a program and the rest.
pub fn command(s: &str) -> (String, String) {
    let s = s.trim();
    if let Some((exe, rest)) = s.strip_prefix('"').and_then(|s| s.split_once('"')) {
        return (exe.into(), rest.trim().into());
    }
    // A path with spaces, written without quotes.
    if std::path::Path::new(s).exists() || s.to_lowercase().starts_with("shell:") {
        return (s.into(), String::new());
    }
    let (exe, rest) = s.split_once(' ').unwrap_or((s, ""));
    (exe.into(), rest.trim().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_table_of_winget() {
        let t = "\r   - \r   \\ \rName              Id                 Version Match     Source\n-----------------------------------------------------------\nSpotify           Spotify.Spotify    1.2.3             winget\n音楽 Player       Foo.Player         2       Tag: x    winget\nCut               Very.Long.Identif… 1.0               winget\n<bad>             a & del.x          1                 winget\n";
        let p = packages(t);
        assert_eq!(p.iter().map(|p| (p.name.as_str(), p.id.as_str(), p.version.as_str())).collect::<Vec<_>>(), [("Spotify", "Spotify.Spotify", "1.2.3"), ("音楽 Player", "Foo.Player", "2")]);
        assert!(packages("No package found matching input criteria.").is_empty() && packages("----------").is_empty());
    }

    #[test]
    fn reads_terminal_profiles() {
        let s = "\u{feff}{ // mine\n \"profiles\": { \"list\": [ {\"name\": \"Power//Shell\", \"guid\": \"{61c5-ab}\"}, /* old */ {\"name\":\"x\",\"guid\":\"{1}\",\"hidden\":true}, {\"name\":\"bad\",\"guid\":\"a b\"}, ], }, }";
        assert_eq!(profiles(s), [("Power//Shell".to_string(), "{61c5-ab}".to_string())]);
        assert!(profiles("{").is_empty());
    }

    #[test]
    fn weeks_of_the_year() {
        for (t, w) in [([2026, 12, 29, 2], 53), ([2027, 1, 1, 5], 53), ([2027, 1, 4, 1], 1), ([2024, 12, 30, 1], 1), ([2023, 1, 1, 0], 52), ([2024, 3, 3, 0], 9)] {
            assert_eq!(week([t[0], t[1], t[2], t[3], 0, 0, 0]), w, "{t:?}");
        }
    }

    #[test]
    fn commands_and_hosts() {
        assert_eq!(command("ping  8.8.8.8 -t"), ("ping".into(), "8.8.8.8 -t".into()));
        assert_eq!(command("\"C:\\a b\\c.exe\" /x"), ("C:\\a b\\c.exe".into(), "/x".into()));
        assert_eq!(command("shell:startup"), ("shell:startup".into(), "".into()));
        assert!(host("pc-1.local:3390") && !host("/admin") && !host("a b") && !host(""));
    }
}
