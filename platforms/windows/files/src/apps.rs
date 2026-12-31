//! Installed programs, and removing them.
use crate::{
    model::{self, Entry, Trace},
    shell::{self, take, text, Res},
};
use serde::Serialize;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Management::Deployment::PackageManager,
    Win32::{
        Foundation::*,
        System::Threading::*,
        UI::Shell::*,
    },
};
use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

#[derive(Serialize, Clone)]
pub struct App {
    pub name: String,
    /// What opens it and gives its icon.
    pub open: String,
    pub exe: String,
    pub version: String,
    pub publisher: String,
    pub bytes: u64,
    /// `yyyymmdd`
    pub date: String,
    pub store: bool,
    /// How to remove it: `key:…` in the registry or `pkg:…`; empty when it belongs to Windows.
    pub remove: String,
}

const KEYS: [(&str, bool, &str); 3] = [
    ("HKLM", true, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
    ("HKLM", true, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
    ("HKCU", false, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
];
fn entries() -> Vec<Entry> {
    let mut out = vec![];
    for (short, machine, path) in KEYS {
        let root = if machine { LOCAL_MACHINE } else { CURRENT_USER };
        let Ok(k) = root.open(path) else { continue };
        for id in k.keys().into_iter().flatten() {
            let Ok(e) = k.open(&id) else { continue };
            let s = |n: &str| e.get_string(n).unwrap_or_default().trim().to_string();
            let name = s("DisplayName");
            // Parts of other programs, and updates.
            if name.is_empty() || e.get_u32("SystemComponent") == Ok(1) || !s("ParentKeyName").is_empty() || (s("UninstallString") + &s("QuietUninstallString")).is_empty() || e.get_u32("NoRemove") == Ok(1) {
                continue;
            }
            out.push(Entry { key: format!("{short}\\{path}\\{id}"), name, version: s("DisplayVersion"), publisher: s("Publisher"), dir: s("InstallLocation"), icon: s("DisplayIcon"), command: s("UninstallString"), quiet: s("QuietUninstallString"), bytes: e.get_u32("EstimatedSize").unwrap_or(0) as u64 * 1024, date: s("InstallDate") });
        }
    }
    out
}
fn entry(key: &str) -> Option<Entry> {
    entries().into_iter().find(|e| e.key == key)
}

struct Start {
    name: String,
    id: String,
    exe: String,
}
/// Everything in Start's list, programs from the Store included.
fn start() -> Result<Vec<Start>> {
    const TARGET: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25), pid: 2 };
    unsafe {
        let f = shell::item("shell:AppsFolder")?;
        let all: IEnumShellItems = f.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = vec![];
        loop {
            let mut one = [None];
            if all.Next(&mut one, None).is_err() {
                break;
            }
            let Some(i) = one[0].take() else { break };
            if let (Ok(n), Ok(id)) = (i.GetDisplayName(SIGDN_NORMALDISPLAY), i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)) {
                let exe = i.cast::<IShellItem2>().and_then(|i| i.GetString(&TARGET)).map(take).unwrap_or_default();
                out.push(Start { name: take(n), id: take(id), exe });
            }
        }
        Ok(out)
    }
}
/// Entries that Start also only shows inside a program's folder.
fn minor(s: &Start) -> bool {
    let (n, id, exe) = (s.name.to_lowercase(), s.id.to_lowercase(), s.exe.to_lowercase());
    ["uninstall", "odinštal", "readme", "release notes", "documentation", "website", "changelog"].iter().any(|w| n.contains(w))
        || [".txt", ".url", ".html", ".htm", ".chm", ".pdf"].iter().any(|e| id.ends_with(e) || exe.ends_with(e))
        || id.starts_with("http")
}

pub fn list() -> Res<Vec<App>> {
    shell::sta(|| {
        let entries = entries();
        let mut used = HashSet::new();
        // Family names of packages the user may remove.
        let mut packages = std::collections::HashMap::new();
        let _ = (|| {
            for p in PackageManager::new()?.FindPackagesByUserSecurityId(&HSTRING::new())? {
                let Ok(id) = p.Id() else { continue };
                let system = p.SignatureKind().is_ok_and(|k| k == windows::ApplicationModel::PackageSignatureKind::System) || p.IsFramework().unwrap_or(false);
                let v = id.Version().map(|v| format!("{}.{}.{}", v.Major, v.Minor, v.Build)).unwrap_or_default();
                packages.insert(id.FamilyName()?.to_string().to_lowercase(), (system, v, p.PublisherDisplayName().map(|s| s.to_string()).unwrap_or_default(), id.FamilyName()?.to_string()));
            }
            Result::Ok(())
        })();
        let mut out = vec![];
        for s in start().map_err(text)?.into_iter().filter(|s| !minor(s) && !s.name.is_empty()) {
            let open = format!("shell:AppsFolder\\{}", s.id);
            if let Some((system, version, publisher, family)) = s.id.split_once('!').and_then(|(f, _)| packages.get(&f.to_lowercase())) {
                let remove = if *system { String::new() } else { format!("pkg:{family}") };
                out.push(App { name: s.name, open, exe: String::new(), version: version.clone(), publisher: publisher.clone(), bytes: 0, date: String::new(), store: true, remove });
                continue;
            }
            // Tools of Windows have no entry of their own, whatever their names look like.
            let windows = s.exe.to_lowercase().starts_with(r"c:\windows\");
            let e = if windows { None } else { model::entry_of(&s.name, &s.exe, &entries) };
            let e = e.map(|i| { used.insert(i); entries[i].clone() }).unwrap_or_default();
            out.push(App { name: s.name, open, exe: s.exe, version: e.version, publisher: e.publisher, bytes: e.bytes, date: e.date, store: false, remove: if e.key.is_empty() { String::new() } else { format!("key:{}", e.key) } });
        }
        // Installed, but not in Start: games and drivers, for example.
        for (i, e) in entries.into_iter().enumerate().filter(|(i, _)| !used.contains(i)) {
            let _ = i;
            let icon = e.icon.rsplit_once(',').filter(|(_, n)| n.trim().parse::<i32>().is_ok()).map_or(e.icon.as_str(), |p| p.0).trim().trim_matches('"').to_string();
            let icon = if Path::new(&icon).is_file() { icon } else { String::new() };
            out.push(App { name: e.name, exe: String::new(), open: icon, version: e.version, publisher: e.publisher, bytes: e.bytes, date: e.date, store: false, remove: format!("key:{}", e.key) });
        }
        out.sort_by_cached_key(|a| a.name.to_lowercase());
        out.dedup_by(|a, b| a.name == b.name && a.open == b.open && a.remove == b.remove);
        Ok(out)
    })
}

/// What to remember of a program before it goes. Programs from the Store leave nothing behind.
pub fn trace(what: &str, name: &str, exe: &str) -> Option<Trace> {
    let e = entry(what.strip_prefix("key:")?)?;
    Some(Trace { name: if name.is_empty() { e.name } else { name.into() }, publisher: e.publisher, dir: e.dir.trim().trim_matches('"').trim_end_matches('\\').into(), exe: exe.into() })
}
#[derive(Serialize)]
pub struct Left {
    pub path: String,
    pub bytes: u64,
}
/// Folders a removed program has left. Only folders, and only where its name leaves no doubt.
pub fn leftovers(t: &Trace) -> Vec<Left> {
    let names = model::trace_names(t);
    if names.is_empty() {
        return vec![];
    }
    let rest = entries();
    let mut others: Vec<String> = rest.iter().flat_map(|e| model::trace_names(&Trace { name: e.name.clone(), ..Default::default() })).collect();
    for s in shell::sta(|| start().map_err(text)).unwrap_or_default() {
        // A shortcut that has stayed behind does not count.
        if s.exe.is_empty() || Path::new(&s.exe).exists() {
            others.extend(model::trace_names(&Trace { name: s.name, ..Default::default() }));
        }
    }
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let mut roots: Vec<PathBuf> = ["LOCALAPPDATA", "APPDATA", "ProgramData", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"].iter().filter_map(|k| env(k)).map(PathBuf::from).collect();
    if let Some(l) = env("LOCALAPPDATA").map(PathBuf::from) {
        roots.push(l.join("Programs"));
        roots.push(l.with_file_name("LocalLow"));
    }
    let real = |p: &Path| p.symlink_metadata().is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink());
    let mut found: Vec<PathBuf> = vec![];
    let mut look = |dir: &Path, deep: bool| {
        let mut deeper = vec![];
        for p in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| real(p)) {
            let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if model::is_trace(&n, &names, &others) {
                found.push(p);
            } else if deep && model::is_publisher(&n, &t.publisher) {
                deeper.push(p);
            }
        }
        deeper
    };
    for r in &roots {
        for p in look(r, true) {
            look(&p, false);
        }
    }
    // Where it was installed, also on another drive.
    let dir = PathBuf::from(&t.dir);
    if t.dir.matches('\\').count() >= 2 && real(&dir) && dir.file_name().is_some_and(|n| model::is_trace(&n.to_string_lossy(), &names, &others)) {
        found.push(dir);
    }
    // Never a folder that something installed still lives in.
    let low = |p: &str| format!("{}\\", p.trim().trim_matches('"').trim_end_matches('\\').to_lowercase());
    let lived: Vec<String> = rest.iter().flat_map(|e| [low(&e.dir), low(e.icon.split(',').next().unwrap_or("")), low(&model::split_command(&e.command, |p| Path::new(p).is_file()).0)]).filter(|p| p.len() > 4).collect();
    let end = Instant::now() + Duration::from_secs(4);
    found.sort();
    found.dedup_by(|a, b| a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase());
    found.into_iter().map(|p| p.to_string_lossy().into_owned()).filter(|p| !lived.iter().any(|l| l.starts_with(&low(p)))).map(|p| Left { bytes: crate::map::size(Path::new(&p), end), path: p }).collect()
}

/// Removes a program and returns when it is gone. True: gone. False: the user stopped its own window.
pub fn remove(what: &str) -> Res<bool> {
    if let Some(family) = what.strip_prefix("pkg:") {
        let run = || -> Result<()> {
            let m = PackageManager::new()?;
            for p in m.FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &HSTRING::from(family))? {
                m.RemovePackageAsync(&p.Id()?.FullName()?)?.join()?.ExtendedErrorCode()?.ok()?;
            }
            Ok(())
        };
        return run().map(|_| true).map_err(text);
    }
    let key = what.strip_prefix("key:").ok_or("?")?.to_string();
    let e = entry(&key).ok_or("gone")?;
    let (exe, args) = model::uninstall_command(&e, |p| Path::new(p).is_file()).ok_or("no command")?;
    let p = shell::sta(move || shell::execute(&exe, &args, "").map(|h| h.0 as usize))?;
    if p != 0 {
        unsafe {
            WaitForSingleObject(HANDLE(p as _), INFINITE);
            let _ = CloseHandle(HANDLE(p as _));
        }
    }
    // Many uninstallers go on from a copy of themselves after the first one has ended.
    for _ in 0..240 {
        if entry(&key).is_none() {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(false)
}
