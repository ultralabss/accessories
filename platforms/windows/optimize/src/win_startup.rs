//! Reads and changes what starts with Windows, and measures the load.
use super::*;
use crate::startup::*;
use windows::{
    Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation},
    Win32::{Storage::FileSystem::*, System::{Environment::ExpandEnvironmentStringsW, SystemInformation::GetSystemTimeAsFileTime}},
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const STORE_TASKS: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";

struct Found {
    place: Place,
    /// As Windows knows it.
    key: String,
    /// For people, when the program does not say.
    label: String,
    exe: String,
    on: bool,
    group: Option<String>,
    also: bool,
}

fn approved_key(place: Place) -> Option<(&'static Key, String)> {
    let (root, sub) = match place {
        Place::User => (CURRENT_USER, "Run"),
        Place::Machine => (LOCAL_MACHINE, "Run"),
        Place::Machine32 => (LOCAL_MACHINE, "Run32"),
        Place::Folder => (CURRENT_USER, "StartupFolder"),
        Place::Common => (LOCAL_MACHINE, "StartupFolder"),
        Place::Task | Place::Store => return None,
    };
    Some((root, format!(r"{APPROVED}\{sub}")))
}
fn is_on(place: Place, key: &str) -> bool {
    let v = approved_key(place).and_then(|(root, path)| root.open(path).and_then(|k| k.get_value(key)).ok());
    approved(v.as_deref())
}
fn expand(s: &str) -> String {
    let mut b = [0u16; 2048];
    let n = unsafe { ExpandEnvironmentStringsW(&HSTRING::from(s), Some(&mut b)) } as usize;
    if n == 0 || n > b.len() { s.into() } else { String::from_utf16_lossy(&b[..n - 1]) }
}
fn windows_dir() -> String {
    fonts_dir().parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

fn run_entries(place: Place, out: &mut Vec<Found>) {
    let (root, path) = match place {
        Place::User => (CURRENT_USER, RUN),
        Place::Machine => (LOCAL_MACHINE, RUN),
        _ => (LOCAL_MACHINE, RUN32),
    };
    let Ok(k) = root.open(path) else { return };
    let names: Vec<String> = k.values().map(|v| v.map(|v| v.0).collect()).unwrap_or_default();
    for key in names.into_iter().filter(|n| !n.is_empty()) {
        let Ok(command) = k.get_string(&key) else { continue };
        out.push(Found { place, exe: program(&expand(&command)), on: is_on(place, &key), label: key.clone(), key, group: None, also: false });
    }
}
fn target(link: &std::path::Path) -> Option<String> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        windows::core::Interface::cast::<IPersistFile>(&l).ok()?.Load(&HSTRING::from(link), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        Some(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0)?]))
    }
}
fn folder_entries(place: Place, out: &mut Vec<Found>) {
    let id = if place == Place::Folder { &FOLDERID_Startup } else { &FOLDERID_CommonStartup };
    let dir = unsafe {
        let Ok(p) = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) else { return };
        let s = p.to_string();
        CoTaskMemFree(Some(p.0.cast()));
        s.unwrap_or_default()
    };
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (key, path) = (f.file_name().to_string_lossy().into_owned(), f.path());
        if key.eq_ignore_ascii_case("desktop.ini") || !path.is_file() {
            continue;
        }
        let exe = if key.to_lowercase().ends_with(".lnk") { target(&path).unwrap_or_default() } else { path.to_string_lossy().into_owned() };
        let label = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        out.push(Found { place, on: is_on(place, &key), label, key, exe, group: None, also: false });
    }
}
/// Tasks of other companies that run a program at sign-in.
fn task_entries(s: &Windows, out: &mut Vec<Found>) {
    fn look(f: &ITaskFolder, depth: u8, out: &mut Vec<Found>) -> windows::core::Result<()> {
        unsafe {
            let tasks = f.GetTasks(0)?;
            for i in 1..=tasks.Count()? {
                let _ = (|| {
                    let t = tasks.get_Item(&VARIANT::from(i))?;
                    let d = t.Definition()?;
                    let triggers = d.Triggers()?;
                    let (mut n, mut kind) = (0, TASK_TRIGGER_TYPE2::default());
                    triggers.Count(&mut n)?;
                    let logins = (1..=n).filter(|i| triggers.get_Item(*i).and_then(|t| t.Type(&mut kind)).is_ok() && kind == TASK_TRIGGER_LOGON).count() as i32;
                    if logins == 0 {
                        return Ok(());
                    }
                    let action: IExecAction = windows::core::Interface::cast(&d.Actions()?.get_Item(1)?)?;
                    let mut path = BSTR::new();
                    action.Path(&mut path)?;
                    let key = t.Path()?.to_string();
                    // Makers keep their tasks in a folder of their own.
                    let group = key[1..].split_once('\\').and_then(|(f, _)| maker(f));
                    out.push(Found { place: Place::Task, group, also: n > logins, key, label: t.Name()?.to_string(), exe: program(&expand(&path.to_string())), on: t.Enabled()?.as_bool() });
                    windows::core::Result::Ok(())
                })();
            }
            let folders = f.GetFolders(0)?;
            for i in 1..=folders.Count()? {
                let sub = folders.get_Item(&VARIANT::from(i))?;
                if depth > 0 && !sub.Path()?.to_string().eq_ignore_ascii_case(r"\Microsoft") {
                    let _ = look(&sub, depth - 1, out);
                }
            }
            Ok(())
        }
    }
    if let Some(f) = s.scheduler().and_then(|t| unsafe { t.GetFolder(&BSTR::from(r"\")) }.ok()) {
        let _ = look(&f, 3, out);
    }
}
struct Package {
    family: String,
    full: String,
    id: String,
    name: String,
    dir: String,
}
impl Package {
    /// The text itself, or the one the app keeps under a name for each language.
    fn text(&self, s: &str) -> String {
        let Some(name) = s.strip_prefix("ms-resource:") else { return s.into() };
        let path = if name.contains('/') { name.trim_start_matches('/').to_string() } else { format!("Resources/{name}") };
        let mut b = [0u16; 256];
        let ask = HSTRING::from(format!("@{{{}?ms-resource://{}/{path}}}", self.full, self.id));
        match unsafe { SHLoadIndirectString(&ask, &mut b, None) } {
            Ok(()) => String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]),
            Err(_) => String::new(),
        }
    }
}
fn store_entries(out: &mut Vec<Found>) {
    let Ok(all) = CURRENT_USER.open(STORE_TASKS) else { return };
    let mut found = vec![];
    for family in all.keys().into_iter().flatten() {
        let Ok(k) = all.open(&family) else { continue };
        for task in k.keys().into_iter().flatten() {
            // 0 off, 1 off by the user, 2 on; 3 and 4 are decided by the organization.
            if let Ok(state @ 0..=2) = k.open(&task).and_then(|k| k.get_u32("State")) {
                found.push((family.clone(), task, state == 2));
            }
        }
    }
    if found.is_empty() {
        return;
    }
    let packages = (|| {
        let all = PackageManager::new()?.FindPackagesByUserSecurityId(&HSTRING::new())?;
        windows::core::Result::Ok(
            all.into_iter()
                .filter_map(|p| {
                    let id = p.Id().ok()?;
                    Some(Package {
                        family: id.FamilyName().ok()?.to_string(),
                        full: id.FullName().ok()?.to_string(),
                        id: id.Name().ok()?.to_string(),
                        name: p.DisplayName().ok()?.to_string(),
                        dir: p.InstalledPath().ok()?.to_string(),
                    })
                })
                .collect::<Vec<_>>(),
        )
    })()
    .unwrap_or_default();
    for (family, task, on) in found {
        // Keys of removed apps stay behind.
        let Some(p) = packages.iter().find(|p| p.family == family) else { continue };
        let tasks = declared(&std::fs::read_to_string(format!(r"{}\AppxManifest.xml", p.dir)).unwrap_or_default());
        let mine = tasks.iter().find(|t| t.task == task);
        // Left over from an older version of the app. Windows does not start it.
        if mine.is_none() && !tasks.is_empty() {
            continue;
        }
        let own = mine.map(|t| p.text(&t.name)).filter(|n| !n.is_empty());
        // With several tasks each has its own program; one alone stands for the whole app.
        let exe = mine.filter(|t| tasks.len() > 1 && !t.exe.is_empty()).map_or("*", |t| &t.exe);
        let name = if tasks.len() > 1 { own.unwrap_or(task.clone()) } else { p.name.clone() };
        out.push(Found { place: Place::Store, key: format!(r"{family}\{task}"), label: name, exe: format!(r"{}\{exe}", p.dir), on, group: Some(p.name.clone()), also: false });
    }
}
fn entries(s: &Windows, only: Option<Place>) -> Vec<Found> {
    let mut out = vec![];
    let want = |p| only.is_none_or(|o| o == p);
    for p in [Place::User, Place::Machine, Place::Machine32] {
        if want(p) {
            run_entries(p, &mut out);
        }
    }
    for p in [Place::Folder, Place::Common] {
        if want(p) {
            folder_entries(p, &mut out);
        }
    }
    if want(Place::Task) {
        task_entries(s, &mut out);
    }
    if want(Place::Store) {
        store_entries(&mut out);
    }
    // Our own switch is on the first page of the settings.
    let own = std::env::current_exe().ok().and_then(|p| Some(p.file_name()?.to_string_lossy().to_lowercase())).unwrap_or_default();
    out.retain(|f| !f.exe.to_lowercase().ends_with(&format!(r"\{own}")));
    out
}

/// What the program says about itself, such as `FileDescription`.
pub fn about(exe: &str, what: &str) -> Option<String> {
    unsafe {
        let file = HSTRING::from(exe);
        let len = GetFileVersionInfoSizeW(&file, None);
        if len == 0 {
            return None;
        }
        let mut data = vec![0u8; len as usize];
        GetFileVersionInfoW(&file, None, len, data.as_mut_ptr().cast()).ok()?;
        let (mut p, mut n) = (std::ptr::null_mut(), 0);
        if !VerQueryValueW(data.as_ptr().cast(), w!(r"\VarFileInfo\Translation"), &mut p, &mut n).as_bool() || n < 4 {
            return None;
        }
        let lang = p.cast::<[u16; 2]>().read_unaligned();
        let what = HSTRING::from(format!(r"\StringFileInfo\{:04x}{:04x}\{what}", lang[0], lang[1]));
        if !VerQueryValueW(data.as_ptr().cast(), &what, &mut p, &mut n).as_bool() || n < 2 {
            return None;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p.cast::<u16>(), n as usize - 1));
        let s = s.trim_matches(['\0', ' ']).to_string();
        (!s.is_empty() && s.len() < 60).then_some(s)
    }
}

fn snapshot() -> Vec<Process> {
    // Aligned as Windows wants it. New processes may start between the two calls, hence the room and the tries.
    let mut buf = vec![0u64; 1 << 17];
    for _ in 0..5 {
        let mut need = 0;
        let r = unsafe { NtQuerySystemInformation(SystemProcessInformation, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut need) };
        if r.is_ok() {
            return processes(unsafe { std::slice::from_raw_parts(buf.as_ptr().cast(), (need as usize).min(buf.len() * 8)) });
        }
        buf.resize(buf.len().max(need as usize / 8) * 2, 0);
    }
    vec![]
}
fn path_of(pid: u32) -> String {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        if r.is_ok() { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() }
    }
}
fn clock() -> u64 {
    let t = unsafe { GetSystemTimeAsFileTime() };
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}

/// Takes a second, because the load is measured over that time.
pub fn startup() -> Res<Startup> {
    let s = system()?;
    let found = entries(&s, None);
    let (before, t) = (snapshot(), clock());
    std::thread::sleep(std::time::Duration::from_secs(1));
    let after = snapshot();
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as u64;
    let mut all = loads(&before, after, (clock() - t) * cores);
    for (p, _) in &mut all {
        p.path = path_of(p.pid);
    }
    let windows = windows_dir();
    let exes: Vec<&str> = found.iter().map(|f| f.exe.as_str()).collect();
    let owners: Vec<_> = all.iter().map(|(p, _)| owner(&p.path, &exes)).collect();
    let mut out: Vec<Entry> = found
        .into_iter()
        .enumerate()
        .map(|(i, f)| {
            let mine: Vec<_> = all.iter().zip(&owners).filter(|x| *x.1 == Some(i)).map(|x| x.0).collect();
            let store = f.place == Place::Store;
            Entry {
                id: id(f.place, &f.key),
                name: if store { f.label } else { title(&f.label, about(&f.exe, "FileDescription"), &f.exe) },
                file: f.exe.rsplit('\\').next().unwrap_or_default().into(),
                group: f.group.or_else(|| about(&f.exe, "CompanyName").and_then(|c| maker(&c))),
                missing: !store && f.exe.contains('\\') && !std::path::Path::new(&f.exe).exists(),
                also: f.also,
                on: f.on,
                locked: f.also || !store && protected(&f.key, &f.exe, &windows),
                key: f.key,
                admin: f.place.admin(),
                running: !mine.is_empty(),
                cpu: mine.iter().map(|x| x.1).sum(),
                memory_mb: (mine.iter().map(|x| x.0.memory).sum::<u64>() >> 20) as u32,
            }
        })
        .collect();
    out.sort_by_key(|e| (e.locked, e.name.to_lowercase()));
    let mut m = PERFORMANCE_INFORMATION::default();
    let _ = unsafe { K32GetPerformanceInfo(&mut m, size_of::<PERFORMANCE_INFORMATION>() as u32) };
    let mb = |pages: usize| ((pages * m.PageSize) >> 20) as u32;
    Ok(Startup { memory_mb: mb(m.PhysicalTotal), memory_free_mb: mb(m.PhysicalAvailable), busy: busiest(&all), cpu: all.iter().map(|x| x.1).sum::<f32>().min(100.), entries: out })
}

/// Changes only an entry that exists now and is not protected, whoever asks.
fn change(s: &Windows, id: &str, on: bool) -> Res<()> {
    let (place, key) = parse_id(id).ok_or("unknown entry")?;
    let f = entries(s, Some(place)).into_iter().find(|f| f.key == key).ok_or("the entry is gone")?;
    if f.also || place != Place::Store && protected(&f.key, &f.exe, &windows_dir()) {
        return Err("Windows needs this one".into());
    }
    match place {
        Place::Task => s.set_task(&key, on),
        Place::Store => CURRENT_USER.options().write().open(format!(r"{STORE_TASKS}\{key}")).and_then(|k| k.set_u32("State", if on { 2 } else { 1 })).map_err(text),
        _ => {
            let (root, path) = approved_key(place).ok_or("unknown entry")?;
            // As Task Manager writes it: a state and, when off, since when.
            let mut v = [0u8; 12];
            v[0] = if on { 2 } else { 3 };
            if !on {
                v[4..].copy_from_slice(&clock().to_le_bytes());
            }
            root.create(path).and_then(|k| k.set_bytes(&key, Type::Bytes, &v)).map_err(text)
        }
    }
}
/// Asks for administrator rights at most once, and first, so that saying no changes nothing.
pub fn set_startup(ids: &[String], on: bool) -> Res<()> {
    let (mut admin, mut own) = (vec![], vec![]);
    for id in ids {
        if parse_id(id).ok_or("unknown entry")?.0.admin() { admin.push(id.as_str()) } else { own.push(id) }
    }
    let mut errors = vec![];
    if !admin.is_empty() {
        errors = run_admin(&format!("startup {} {}", if on { "on" } else { "off" }, admin.join(",")))?;
    }
    let s = system()?;
    errors.extend(own.into_iter().filter_map(|id| change(&s, id, on).err()));
    if errors.is_empty() { Ok(()) } else { Err(errors.join("; ")) }
}
/// The same exit codes as `elevated`.
pub fn elevated_startup(on: bool, ids: &[&str]) -> i32 {
    if !unsafe { IsUserAnAdmin() }.as_bool() {
        return 5;
    }
    let (Ok(store), Ok(s)) = (LOCAL_MACHINE.create(super::STORE), system()) else { return 7 };
    report(&store, ids.iter().filter_map(|id| change(&s, id, on).err()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_itself() {
        let a = snapshot();
        let me = a.iter().find(|p| p.pid == std::process::id()).expect("this process");
        assert!(me.name.to_lowercase().ends_with(".exe") && me.memory > 0, "{me:?}");
        assert!(path_of(me.pid).to_lowercase().ends_with(&me.name.to_lowercase()));
    }

    /// See `real_registry`.
    #[test]
    fn real_startup() {
        if std::env::var_os("ULTRA_OPTIMIZE_REAL").is_none() {
            return;
        }
        let exe = r"C:\Program Files\Ultra Test\a b.exe";
        for (root, path, name) in [(CURRENT_USER, RUN, "Ultra Test U"), (LOCAL_MACHINE, RUN, "Ultra Test M")] {
            root.create(path).unwrap().set_string(name, format!("\"{exe}\" --min")).unwrap();
        }
        LOCAL_MACHINE.create(RUN).unwrap().set_string("SecurityHealth", r"%windir%\system32\SecurityHealthSystray.exe").unwrap();
        let s = system().unwrap();
        let get = |n: &str| startup().unwrap().entries.into_iter().find(|e| e.name == n).unwrap();
        for (place, name) in [(Place::User, "Ultra Test U"), (Place::Machine, "Ultra Test M")] {
            let e = get(name);
            assert!(e.missing && e.key == name && e.file == "a b.exe" && e.group.is_none());
            assert!(e.on && !e.locked && !e.running && e.admin == (place == Place::Machine) && e.id == id(place, name), "{e:?}");
            change(&s, &e.id, false).unwrap();
            assert!(!get(name).on);
            change(&s, &e.id, true).unwrap();
            assert!(get(name).on);
        }
        assert!(get("SecurityHealth").locked);
        assert!(change(&s, &id(Place::Machine, "SecurityHealth"), false).is_err());
        assert!(change(&s, &id(Place::Machine, "Missing"), false).is_err());
        for (root, path, name) in [(CURRENT_USER, RUN, "Ultra Test U"), (LOCAL_MACHINE, RUN, "Ultra Test M"), (LOCAL_MACHINE, RUN, "SecurityHealth")] {
            root.create(path).unwrap().remove_value(name).unwrap();
        }
    }
}
