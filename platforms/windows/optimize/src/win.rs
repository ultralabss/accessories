//! Windows itself: registry, services, scheduled tasks, apps, restore point and the administrator process.
use crate::{
    font, scope,
    engine::{run, Change, Part, Res, System},
    tweaks::Root,
    Load, Val,
};
use std::{cell::OnceCell, path::PathBuf};
use windows::{
    core::{w, BSTR, HSTRING, PCWSTR, PWSTR},
    Management::Deployment::{DeploymentOptions, PackageManager},
    Win32::{
        Foundation::*,
        Security::{Authorization::*, *},
        Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT},
        System::{Com::*, LibraryLoader::*, ProcessStatus::*, Registry::*, Restore::*, Search::*, Services::*, SystemInformation::GetSystemWindowsDirectoryW, TaskScheduler::*, Threading::*, Variant::VARIANT},
        UI::{Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_MOUSE}, Shell::*, WindowsAndMessaging::*},
    },
};
use windows_registry::{Key, Type, CURRENT_USER, LOCAL_MACHINE, USERS};

const STORE: &str = r"Software\Ultra Accessories\Optimize";

fn text(e: windows::core::Error) -> String {
    let m = e.message();
    if m.is_empty() { format!("0x{:08X}", e.code().0) } else { m }
}
fn missing(e: &windows::core::Error) -> bool {
    e.code() == ERROR_FILE_NOT_FOUND.to_hresult() || e.code() == ERROR_PATH_NOT_FOUND.to_hresult()
}

pub struct Windows {
    sid: String,
    /// The process with administrator rights, which may belong to another account than the user.
    elevated: bool,
    tasks: OnceCell<Option<ITaskService>>,
}

pub fn system() -> Res<Windows> {
    // Fails harmlessly when the thread already uses COM in another way.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    Ok(Windows { sid: sid().map_err(text)?, elevated: false, tasks: OnceCell::new() })
}

/// The account this process runs as.
fn sid() -> windows::core::Result<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        // Aligned for TOKEN_USER, with room for the longest SID.
        let mut buf = [0u64; 32];
        let mut len = 0;
        let r = GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr().cast()), size_of_val(&buf) as u32, &mut len);
        let _ = CloseHandle(token);
        r?;
        let mut s = PWSTR::null();
        ConvertSidToStringSidW((*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut s)?;
        let out = s.to_string().unwrap_or_default();
        LocalFree(Some(HLOCAL(s.0.cast())));
        Ok(out)
    }
}

impl Windows {
    fn place(&self, root: Root, path: &str) -> (&'static Key, String) {
        match root {
            Root::Machine => (LOCAL_MACHINE, path.into()),
            Root::UserPolicy if self.elevated => (USERS, format!(r"{}\{path}", self.sid)),
            Root::User | Root::UserPolicy => (CURRENT_USER, path.into()),
        }
    }
    /// Backups of admin changes lie below HKLM, so programs without rights cannot plant values there.
    fn store(&self, part: Part, key: &str) -> (&'static Key, String) {
        match part {
            Part::User => (CURRENT_USER, STORE.into()),
            Part::Admin if key.starts_with("policy") || key.contains("{user}") => (LOCAL_MACHINE, format!(r"{STORE}\{}", self.sid)),
            Part::Admin => (LOCAL_MACHINE, STORE.into()),
        }
    }
    fn scheduler(&self) -> Option<&ITaskService> {
        self.tasks
            .get_or_init(|| unsafe {
                let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER).ok()?;
                let none = VARIANT::default();
                s.Connect(&none, &none, &none, &none).ok()?;
                Some(s)
            })
            .as_ref()
    }
    fn for_user(&self, path: &str) -> Res<String> {
        if !path.contains("{user}") {
            return Ok(path.into());
        }
        unsafe {
            let mut sid = PSID::default();
            ConvertStringSidToSidW(&HSTRING::from(&self.sid), &mut sid).map_err(text)?;
            let (mut name, mut domain, mut kind) = ([0u16; 257], [0u16; 257], SID_NAME_USE::default());
            let (mut n, mut d) = (name.len() as u32, domain.len() as u32);
            let r = LookupAccountSidW(None, sid, Some(PWSTR(name.as_mut_ptr())), &mut n, Some(PWSTR(domain.as_mut_ptr())), &mut d, &mut kind);
            LocalFree(Some(HLOCAL(sid.0)));
            r.map_err(text)?;
            Ok(path.replace("{user}", &String::from_utf16_lossy(&name[..n as usize])))
        }
    }
    fn find_task(&self, path: &str) -> Option<IRegisteredTask> {
        unsafe { self.scheduler()?.GetFolder(&BSTR::from(r"\")).ok()?.GetTask(&BSTR::from(path)).ok() }
    }
}

fn copy_key(path: &str) -> String {
    format!("copy:{path}")
}

/// Deletes keys left without content, but never the first three levels.
fn prune(root: &Key, path: &str) {
    let mut path = path;
    while path.matches('\\').count() >= 3 {
        let empty = root.open(path).is_ok_and(|k| k.keys().is_ok_and(|mut i| i.next().is_none()) && k.values().is_ok_and(|mut i| i.next().is_none()));
        if !empty || unsafe { RegDeleteKeyW(HKEY(root.as_raw()), &HSTRING::from(path)) }.is_err() {
            return;
        }
        let Some((parent, _)) = path.rsplit_once('\\') else { return };
        path = parent;
    }
}

impl System for Windows {
    fn get(&self, root: Root, path: &str, name: &str) -> Res<Val> {
        let (root, path) = self.place(root, path);
        match root.open(&path).and_then(|k| k.get_value(name)) {
            Ok(v) => Ok(Val::Raw(v.ty().into(), v.to_vec())),
            Err(e) if missing(&e) => Ok(Val::Absent),
            Err(e) => Err(text(e)),
        }
    }
    fn put(&self, root: Root, path: &str, name: &str, v: &Val) -> Res<()> {
        let (root, path) = self.place(root, path);
        match v {
            Val::Raw(ty, bytes) => root.create(&path).and_then(|k| k.set_bytes(name, Type::from(*ty), bytes)).map_err(text),
            Val::Absent => {
                match root.options().read().write().open(&path).and_then(|k| k.remove_value(name)) {
                    Err(e) if !missing(&e) => return Err(text(e)),
                    _ => {}
                }
                prune(root, &path);
                Ok(())
            }
        }
    }
    fn service(&self, name: &str) -> Res<Option<u32>> {
        match LOCAL_MACHINE.open(format!(r"SYSTEM\CurrentControlSet\Services\{name}")).and_then(|k| k.get_u32("Start")) {
            Ok(n) => Ok(Some(n)),
            Err(e) if missing(&e) => Ok(None),
            Err(e) => Err(text(e)),
        }
    }
    fn set_service(&self, name: &str, start: u32) -> Res<()> {
        let done = unsafe {
            (|| {
                let scm = OpenSCManagerW(None, None, SC_MANAGER_CONNECT)?;
                let r = (|| {
                    let s = OpenServiceW(scm, &HSTRING::from(name), SERVICE_CHANGE_CONFIG | SERVICE_START | SERVICE_STOP)?;
                    let r = ChangeServiceConfigW(s, ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE), SERVICE_START_TYPE(start), SERVICE_ERROR(SERVICE_NO_CHANGE), None, None, None, None, None, None, None);
                    if r.is_ok() && start == 4 {
                        // When it does not stop now, it will not come back after the restart.
                        let _ = ControlService(s, SERVICE_CONTROL_STOP, &mut SERVICE_STATUS::default());
                    }
                    if r.is_ok() && start == 2 {
                        let _ = StartServiceW(s, None);
                    }
                    let _ = CloseServiceHandle(s);
                    r
                })();
                let _ = CloseServiceHandle(scm);
                r
            })()
        };
        // Some services refuse the manager but follow the registry after a restart.
        done.or_else(|_: windows::core::Error| LOCAL_MACHINE.options().write().open(format!(r"SYSTEM\CurrentControlSet\Services\{name}"))?.set_u32("Start", start)).map_err(text)
    }
    fn task(&self, path: &str) -> Res<Option<bool>> {
        let now = self.find_task(&self.for_user(path)?).and_then(|t| unsafe { t.Enabled() }.ok()).map(|b| b.as_bool());
        // The program has deleted what we turned off. We can still give it back.
        Ok(now.or_else(|| self.saved(Part::Admin, &copy_key(path)).map(|_| false)))
    }
    fn set_task(&self, path: &str, enabled: bool) -> Res<()> {
        let real = self.for_user(path)?;
        let copy = copy_key(path);
        match self.find_task(&real) {
            Some(t) => unsafe {
                if !enabled && real != path {
                    let xml = t.Xml().map_err(text)?.to_string();
                    // 4: only the access list, so that the program may still change its task.
                    let access = t.GetSecurityDescriptor(4).map_err(text)?.to_string();
                    self.save(Part::Admin, &copy, Some(&format!("{access}\n{xml}")))?;
                }
                t.SetEnabled(VARIANT_BOOL::from(enabled)).map_err(text)?;
            },
            None if enabled => {
                let saved = self.saved(Part::Admin, &copy).ok_or("the task is gone")?;
                let (access, xml) = saved.split_once('\n').ok_or("damaged backup")?;
                let exe = xml.split_once("<Command>").and_then(|x| x.1.split_once("</Command>")).map(|x| x.0.replace("&amp;", "&")).unwrap_or_default();
                // Uninstalled meanwhile: then there is nothing to start.
                if std::path::Path::new(exe.trim_matches('"')).is_file() {
                    let none = VARIANT::default();
                    let s = self.scheduler().ok_or("the task scheduler does not answer")?;
                    unsafe {
                        let f = s.GetFolder(&BSTR::from(r"\")).map_err(text)?;
                        f.RegisterTask(&BSTR::from(&real), &BSTR::from(xml), TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &VARIANT::from(BSTR::from(access))).map_err(text)?;
                    }
                }
            }
            None => return Err("the task is gone".into()),
        }
        if enabled && real != path { self.save(Part::Admin, &copy, None) } else { Ok(()) }
    }
    fn font(&self) -> Res<bool> {
        let Ok(k) = LOCAL_MACHINE.open(FONTS) else { return Ok(false) };
        let dir = fonts_dir();
        Ok(font::targets().iter().all(|t| k.get_string(&t.value).is_ok_and(|f| f.starts_with(font::PREFIX) && dir.join(f).is_file())))
    }
    fn set_font(&self, ours: bool) -> Res<()> {
        if ours { font_on() } else { font_off() }
    }
    fn scope(&self) -> Res<Option<bool>> {
        if matches!(self.service(INDEXER)?, None | Some(4)) {
            return Ok(None);
        }
        // An index that does not answer has not lost the rules.
        Ok(Some(our_rules().is_some() && within(3, || Catalog::open()?.excluded()).unwrap_or(true)))
    }
    fn set_scope(&self, ours: bool) -> Res<()> {
        if !ours && our_rules().is_none() {
            return Ok(());
        }
        within(60, move || if ours { rules_on() } else { rules_off() })
    }
    fn views(&self) -> bool {
        views::aside()
    }
    fn set_views(&self, aside: bool) -> Res<()> {
        views::set_aside(aside)
    }
    fn saved(&self, part: Part, key: &str) -> Option<String> {
        let (root, path) = self.store(part, key);
        root.open(path).and_then(|k| k.get_string(key)).ok()
    }
    fn save(&self, part: Part, key: &str, v: Option<&str>) -> Res<()> {
        let (root, path) = self.store(part, key);
        let k = root.create(path).map_err(text)?;
        match v {
            Some(v) => k.set_string(key, v).map_err(text),
            None => k.remove_value(key).or_else(|e| if missing(&e) { Ok(()) } else { Err(text(e)) }),
        }
    }
}

pub fn build() -> u32 {
    windows_version::OsVersion::current().build
}

// The administrator process

/// The window the user is in, when it is ours.
fn own_window() -> Option<HWND> {
    unsafe {
        let w = GetForegroundWindow();
        let mut process = 0;
        GetWindowThreadProcessId(w, Some(&mut process));
        (process == GetCurrentProcessId()).then_some(w)
    }
}
/// After its question about administrator rights Windows often activates another window.
fn to_front(w: HWND) {
    for _ in 0..10 {
        unsafe {
            if GetForegroundWindow() != w {
                // Only the program with the latest input may do this. An empty mouse event counts and does nothing else.
                SendInput(&[INPUT { r#type: INPUT_MOUSE, ..Default::default() }], size_of::<INPUT>() as i32);
                let _ = SetForegroundWindow(w);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
}

/// Runs this program again with administrator rights and waits for it.
pub fn ask_admin(change: Change, ids: &[&str]) -> Res<Vec<String>> {
    let verb = match change {
        Change::On => "on",
        Change::Off => "off",
        Change::Undo => "undo",
    };
    run_admin(&format!("{verb} {} {}", sid().map_err(text)?, ids.join(",")))
}
pub fn run_admin(args: &str) -> Res<Vec<String>> {
    let exe = HSTRING::from(std::env::current_exe().map_err(|e| e.to_string())?.as_path());
    let args = HSTRING::from(format!("--optimize {args}"));
    let window = own_window();
    let code = unsafe {
        let mut i = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            // Windows shows the question in front only for the active window.
            hwnd: window.unwrap_or_default(),
            lpVerb: w!("runas"),
            lpFile: PCWSTR(exe.as_ptr()),
            lpParameters: PCWSTR(args.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        let started = ShellExecuteExW(&mut i);
        // Now, not after the work: by then the user may be in another program.
        if let Some(w) = window {
            to_front(w);
        }
        started.map_err(|e| if e.code() == ERROR_CANCELLED.to_hresult() { "cancelled".into() } else { text(e) })?;
        WaitForSingleObject(i.hProcess, INFINITE);
        let mut code = 1;
        let r = GetExitCodeProcess(i.hProcess, &mut code);
        let _ = CloseHandle(i.hProcess);
        r.map_err(text)?;
        code
    };
    match code {
        0 => Ok(vec![]),
        3 => Ok(LOCAL_MACHINE.open(STORE).and_then(|k| k.get_multi_string("Errors")).unwrap_or_default()),
        n => Err(format!("administrator process failed ({n})")),
    }
}

/// Exit codes: 0 done, 3 done with errors listed in the registry, others: nothing was changed.
pub fn elevated(change: Change, sid: &str, ids: &[&str]) -> i32 {
    if !unsafe { IsUserAnAdmin() }.as_bool() {
        return 5;
    }
    // The user is signed in, so their part of the registry is loaded.
    if USERS.open(sid).is_err() {
        return 6;
    }
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let Ok(store) = LOCAL_MACHINE.create(STORE) else { return 7 };
    // Before the first change, and always before the font, which every program depends on.
    if change == Change::On && (restore_point().is_none() || ids.contains(&"font")) {
        let _ = store.set_u32("RestorePoint", create_restore_point().is_some() as u32);
    }
    let s = Windows { sid: sid.into(), elevated: true, tasks: OnceCell::new() };
    report(&store, run(ids, change, Part::Admin, &s))
}
fn report(store: &Key, errors: Vec<String>) -> i32 {
    if errors.is_empty() {
        let _ = store.remove_value("Errors");
        return 0;
    }
    let _ = store.set_multi_string("Errors", &errors.iter().map(String::as_str).collect::<Vec<_>>());
    3
}

pub fn restore_point() -> Option<bool> {
    LOCAL_MACHINE.open(STORE).and_then(|k| k.get_u32("RestorePoint")).ok().map(|n| n == 1)
}

/// `None` when system protection is off or fails. The library is loaded only here and only from System32:
/// next to the program, in Downloads, anybody could put a file of that name.
fn create_restore_point() -> Option<()> {
    type Set = unsafe extern "system" fn(*const RESTOREPOINTINFOW, *mut STATEMGRSTATUS) -> windows::core::BOOL;
    unsafe {
        allow_restore_service().ok()?;
        let dll = LoadLibraryExW(w!("srclient.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let set: Set = std::mem::transmute(GetProcAddress(dll, windows::core::s!("SRSetRestorePointW"))?);
        let mut info = RESTOREPOINTINFOW { dwEventType: BEGIN_SYSTEM_CHANGE, dwRestorePtType: MODIFY_SETTINGS, ..Default::default() };
        let mut name = [0u16; 256];
        for (to, c) in name.iter_mut().zip("Ultra Accessories".encode_utf16()) {
            *to = c;
        }
        info.szDescription = name;
        let mut st = STATEMGRSTATUS::default();
        if !set(&info, &mut st).as_bool() {
            return None;
        }
        info.dwEventType = END_SYSTEM_CHANGE;
        info.llSequenceNumber = st.llSequenceNumber;
        let _ = set(&info, &mut st);
        Some(())
    }
}

/// The restore service calls back into this process; COM refuses it without this.
unsafe fn allow_restore_service() -> windows::core::Result<()> {
    // Local execute for: local service, network service, this user, system, administrators.
    let mut from = PSECURITY_DESCRIPTOR::default();
    ConvertStringSecurityDescriptorToSecurityDescriptorW(w!("O:BAG:BAD:(A;;3;;;LS)(A;;3;;;NS)(A;;3;;;PS)(A;;3;;;SY)(A;;3;;;BA)"), SDDL_REVISION_1, &mut from, None)?;
    // COM wants the form with pointers instead of offsets. `from` is never freed, because these point into it.
    let (mut dacl, mut owner, mut group) = (std::ptr::null_mut(), PSID::default(), PSID::default());
    let (mut present, mut default) = (false.into(), false.into());
    GetSecurityDescriptorDacl(from, &mut present, &mut dacl, &mut default)?;
    GetSecurityDescriptorOwner(from, &mut owner, &mut default)?;
    GetSecurityDescriptorGroup(from, &mut group, &mut default)?;
    let mut sd = SECURITY_DESCRIPTOR::default();
    let p = PSECURITY_DESCRIPTOR((&raw mut sd).cast());
    InitializeSecurityDescriptor(p, 1)?;
    SetSecurityDescriptorDacl(p, true, Some(dacl), false)?;
    SetSecurityDescriptorOwner(p, Some(owner), false)?;
    SetSecurityDescriptorGroup(p, Some(group), false)?;
    CoInitializeSecurity(Some(p), -1, None, None, RPC_C_AUTHN_LEVEL_PKT_PRIVACY, RPC_C_IMP_LEVEL_IDENTIFY, None, EOLE_AUTHENTICATION_CAPABILITIES(EOAC_DISABLE_AAA.0 | EOAC_NO_CUSTOM_MARSHAL.0), None)
}

/// Lets open programs notice what they can without a restart.
pub fn tell_windows() {
    unsafe {
        for what in [w!("ImmersiveColorSet"), w!("Policy")] {
            SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(what.as_ptr() as isize), SMTO_ABORTIFHUNG, 100, None);
        }
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

// The Windows index

const INDEXER: &str = "WSearch";
const RULES: &str = "IndexRules";

/// An indexer that hangs must not hang the settings too.
fn within<T: Send + 'static>(seconds: u64, f: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let _ = tx.send(f());
    });
    rx.recv_timeout(std::time::Duration::from_secs(seconds)).unwrap_or_else(|_| Err("the Windows index does not answer".into()))
}

struct Catalog(ISearchCatalogManager, ISearchCrawlScopeManager);
impl Catalog {
    fn open() -> Res<Self> {
        unsafe {
            let m: ISearchManager = CoCreateInstance(&CSearchManager, None, CLSCTX_LOCAL_SERVER).map_err(text)?;
            let c = m.GetCatalog(w!("SystemIndex")).map_err(text)?;
            let s = c.GetCrawlScopeManager().map_err(text)?;
            Ok(Catalog(c, s))
        }
    }
    /// The service needs a while after its start.
    fn wait() -> Res<Self> {
        for _ in 0..20 {
            if let Ok(c) = Self::open() {
                return Ok(c);
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        Self::open()
    }
    fn bases(&self) -> Res<Vec<String>> {
        let mut all = vec![];
        unsafe {
            let rules = self.1.EnumerateScopeRules().map_err(text)?;
            loop {
                let (mut one, mut n) = ([None], 0);
                rules.Next(&mut one, &mut n).map_err(text)?;
                let Some(r) = one[0].take().filter(|_| n == 1) else { break };
                if r.IsIncluded().map_err(text)?.as_bool() {
                    let p = r.PatternOrURL().map_err(text)?;
                    all.extend(p.to_string().ok());
                    CoTaskMemFree(Some(p.0.cast()));
                }
            }
        }
        Ok(scope::bases(all))
    }
    fn excluded(&self) -> Res<bool> {
        scope::excluded(self, &self.bases()?)
    }
}
impl scope::Rules for Catalog {
    fn covers(&self, url: &str) -> Res<bool> {
        unsafe { self.1.IncludedInCrawlScope(&HSTRING::from(url)) }.map(|b| b.as_bool()).map_err(text)
    }
    fn add(&self, url: &str) -> Res<()> {
        unsafe { self.1.AddUserScopeRule(&HSTRING::from(url), false, false, 0) }.map_err(text)
    }
}

/// The rules we added; `None` when the switch is off.
fn our_rules() -> Option<Vec<String>> {
    LOCAL_MACHINE.open(STORE).and_then(|k| k.get_multi_string(RULES)).ok()
}
fn rules_on() -> Res<()> {
    let store = LOCAL_MACHINE.create(STORE).map_err(text)?;
    let c = Catalog::wait()?;
    let bases = c.bases()?;
    let mut all = our_rules().unwrap_or_default();
    // Nothing is kept by the indexer before SaveAll, so a failure here leaves it as it was.
    scope::exclude(&c, &bases, &mut all)?;
    all.sort_unstable();
    all.dedup();
    store.set_multi_string(RULES, &all.iter().map(String::as_str).collect::<Vec<_>>()).map_err(text)?;
    unsafe { c.1.SaveAll() }.map_err(text)
}
fn rules_off() -> Res<()> {
    let c = Catalog::wait()?;
    for r in our_rules().unwrap_or_default() {
        // The user may have removed it already.
        let _ = unsafe { c.1.RemoveScopeRule(&HSTRING::from(r)) };
    }
    unsafe { c.1.SaveAll() }.map_err(text)?;
    LOCAL_MACHINE.options().write().open(STORE).and_then(|k| k.remove_value(RULES)).map_err(text)
}

pub fn index() -> Option<crate::Index> {
    let start = LOCAL_MACHINE.open(format!(r"SYSTEM\CurrentControlSet\Services\{INDEXER}")).and_then(|k| k.get_u32("Start"));
    if !matches!(start, Ok(2 | 3)) {
        return None;
    }
    let look = || unsafe {
        let c = Catalog::open()?.0;
        let (mut status, mut why) = Default::default();
        c.GetCatalogStatus(&mut status, &mut why).map_err(text)?;
        let (mut a, mut b, mut urgent) = (0, 0, 0);
        c.NumberOfItemsToIndex(&mut a, &mut b, &mut urgent).map_err(text)?;
        Ok(crate::Index {
            status: match status {
                CATALOG_STATUS_IDLE => "idle",
                CATALOG_STATUS_PAUSED => "paused",
                _ => "working",
            },
            items: c.NumberOfItems().map_err(text)?.max(0) as u32,
            waiting: [a, b, urgent].iter().map(|n| (*n).max(0) as u32).sum(),
        })
    };
    Some(within(3, look).unwrap_or(crate::Index { status: "silent", items: 0, waiting: 0 }))
}

/// The same exit codes as `elevated`.
pub fn elevated_rebuild() -> i32 {
    if !unsafe { IsUserAnAdmin() }.as_bool() {
        return 5;
    }
    let Ok(store) = LOCAL_MACHINE.create(STORE) else { return 7 };
    let done = restart_indexer().and_then(|_| within(60, || unsafe { Catalog::wait()?.0.Reset() }.map_err(text)));
    report(&store, done.err().into_iter().collect())
}
/// Also frees one that hangs.
fn restart_indexer() -> Res<()> {
    unsafe {
        let scm = OpenSCManagerW(None, None, SC_MANAGER_CONNECT).map_err(text)?;
        let r = (|| {
            let s = OpenServiceW(scm, &HSTRING::from(INDEXER), SERVICE_START | SERVICE_STOP | SERVICE_QUERY_STATUS)?;
            let mut now = SERVICE_STATUS::default();
            let _ = ControlService(s, SERVICE_CONTROL_STOP, &mut now);
            for _ in 0..60 {
                if QueryServiceStatus(s, &mut now).is_err() || now.dwCurrentState == SERVICE_STOPPED {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            let r = StartServiceW(s, None);
            let _ = CloseServiceHandle(s);
            // One that did not stop can still take the order to rebuild.
            r.or_else(|e| if e.code() == ERROR_SERVICE_ALREADY_RUNNING.to_hresult() { Ok(()) } else { Err(e) })
        })();
        let _ = CloseServiceHandle(scm);
        r.map_err(text)
    }
}

// The system font

const FONTS: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts";
const FONT_STORE: &str = r"Software\Ultra Accessories\Optimize\Font";

fn fonts_dir() -> PathBuf {
    let mut b = [0u16; 260];
    let n = unsafe { GetSystemWindowsDirectoryW(Some(&mut b)) } as usize;
    PathBuf::from(String::from_utf16_lossy(&b[..n])).join("Fonts")
}
/// For the case that Windows cannot be used with the new font: a double click on this file in safe mode brings the old one back.
fn rescue_file() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        Some(PathBuf::from(s?).join("Ultra Accessories").join("original-font.reg"))
    }
}
/// Files in use go at the next start of Windows.
fn delete_font_files(keep: Option<&str>) {
    for f in std::fs::read_dir(fonts_dir()).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if name.starts_with(font::PREFIX) && !keep.is_some_and(|k| name.starts_with(k)) && std::fs::remove_file(f.path()).is_err() {
            let _ = unsafe { MoveFileExW(&HSTRING::from(f.path().as_path()), None, MOVEFILE_DELAY_UNTIL_REBOOT) };
        }
    }
}

fn font_on() -> Res<()> {
    let k = LOCAL_MACHINE.options().read().write().open(FONTS).map_err(text)?;
    let store = LOCAL_MACHINE.create(FONT_STORE).map_err(text)?;
    let all = font::targets();
    // A new name each time: older files may be in use, or waiting to be deleted at the next start.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let prefix = format!("{}{now:x}-", font::PREFIX);
    // All files first. The registry changes only when every one of them is in place.
    let write = || {
        let faces = font::Faces::open().ok_or("the font is damaged")?;
        for t in &all {
            let data = faces.build(t).ok_or("the font is damaged")?;
            std::fs::write(fonts_dir().join(format!("{prefix}{}", t.file)), data).map_err(|e| e.to_string())?;
        }
        Res::Ok(())
    };
    if let Err(e) = write() {
        for t in &all {
            let _ = std::fs::remove_file(fonts_dir().join(format!("{prefix}{}", t.file)));
        }
        return Err(e);
    }
    let point = || {
        for t in &all {
            let old = k.get_string(&t.value).ok().filter(|f| !f.starts_with(font::PREFIX));
            if store.get_string(&t.value).is_err() {
                // Empty: there was no such entry.
                store.set_string(&t.value, old.as_deref().unwrap_or_default()).map_err(text)?;
            }
        }
        if let Some(p) = rescue_file() {
            let mut reg = format!("\u{feff}Windows Registry Editor Version 5.00\r\n\r\n[HKEY_LOCAL_MACHINE\\{FONTS}]\r\n");
            for t in &all {
                let old = store.get_string(&t.value).unwrap_or_default().replace('\\', r"\\");
                reg += &if old.is_empty() { format!("\"{}\"=-\r\n", t.value) } else { format!("\"{}\"=\"{old}\"\r\n", t.value) };
            }
            let _ = p.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(p, reg.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>());
        }
        for t in &all {
            k.set_string(&t.value, format!("{prefix}{}", t.file)).map_err(text)?;
        }
        Res::Ok(())
    };
    point().inspect_err(|_| {
        let _ = font_off();
    })?;
    delete_font_files(Some(&prefix));
    Ok(())
}

fn font_off() -> Res<()> {
    let k = LOCAL_MACHINE.options().read().write().open(FONTS).map_err(text)?;
    let store = LOCAL_MACHINE.options().read().write().open(FONT_STORE).ok();
    for t in font::targets() {
        if !k.get_string(&t.value).is_ok_and(|f| f.starts_with(font::PREFIX)) {
            continue;
        }
        let old = store.as_ref().and_then(|s| s.get_string(&t.value).ok()).unwrap_or_else(|| t.default.unwrap_or_default().into());
        if old.is_empty() { k.remove_value(&t.value) } else { k.set_string(&t.value, old) }.map_err(text)?;
    }
    // Only now is nothing left that needs these.
    delete_font_files(None);
    let _ = LOCAL_MACHINE.remove_tree(FONT_STORE);
    if let Some(p) = rescue_file() {
        let _ = std::fs::remove_file(&p);
        // Stays when something else is in it.
        let _ = p.parent().map(std::fs::remove_dir);
    }
    Ok(())
}

// Apps

const REMOVED: &str = r"Software\Ultra Accessories\Optimize\Apps";

const COPILOT: &str = "Microsoft.Copilot";
/// Newer Copilot is an ordinary desktop program instead of a Store package.
fn desktop_copilot() -> bool {
    LOCAL_MACHINE.open(r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Copilot").is_ok()
}
fn open(what: &str) -> Res<()> {
    let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, SW_SHOWNORMAL) };
    if r.0 as isize > 32 { Ok(()) } else { Err(text(windows::core::Error::from_thread())) }
}

/// Names of the Store packages of this user.
pub fn installed() -> Vec<String> {
    let mut all: Vec<String> = (|| {
        let all = PackageManager::new()?.FindPackagesByUserSecurityId(&HSTRING::new())?;
        windows::core::Result::Ok(all.into_iter().filter_map(|p| Some(p.Id().ok()?.Name().ok()?.to_string())).collect())
    })()
    .unwrap_or_default();
    if desktop_copilot() {
        all.push(COPILOT.into());
    }
    all
}
pub fn removed() -> Vec<String> {
    CURRENT_USER.open(REMOVED).and_then(|k| Ok(k.values()?.map(|v| v.0).collect())).unwrap_or_default()
}
pub fn remove_app(package: &str) -> Res<()> {
    system()?;
    (|| {
        let m = PackageManager::new()?;
        for p in m.FindPackagesByUserSecurityId(&HSTRING::new())? {
            let id = p.Id()?;
            if id.Name()? != package {
                continue;
            }
            CURRENT_USER.create(REMOVED)?.set_string(package, id.FamilyName()?.to_string())?;
            m.RemovePackageAsync(&id.FullName()?)?.join()?.ExtendedErrorCode()?.ok()?;
        }
        windows::core::Result::Ok(())
    })()
    .map_err(text)?;
    if package == COPILOT && desktop_copilot() { open("ms-settings:appsfeatures") } else { Ok(()) }
}
pub fn restore_app(package: &str) -> Res<bool> {
    system()?;
    let k = CURRENT_USER.options().read().write().open(REMOVED).map_err(text)?;
    let family = k.get_string(package).map_err(text)?;
    // Windows often keeps the files, and then this works without internet.
    let done = (|| {
        let m = PackageManager::new()?;
        m.RegisterPackageByFamilyNameAndOptionalPackagesAsync(&HSTRING::from(&family), None, DeploymentOptions::None, None, None)?.join()?.ExtendedErrorCode()?.ok()
    })();
    if done.is_ok() {
        let _ = k.remove_value(package);
        return Ok(false);
    }
    open(&format!("ms-windows-store://pdp/?PFN={family}")).map(|_| true)
}

#[path = "win_views.rs"]
mod views;
#[path = "win_awake.rs"]
mod awake;
pub use awake::{awake, elevated_awake, sleep_after};
#[path = "win_onedrive.rs"]
mod onedrive;
pub use onedrive::{folders, free, give_back};
#[path = "win_startup.rs"]
mod startup;
pub use startup::{about, elevated_startup, set_startup, startup};

// Load

pub fn load() -> Load {
    let mut p = PERFORMANCE_INFORMATION::default();
    let _ = unsafe { K32GetPerformanceInfo(&mut p, size_of::<PERFORMANCE_INFORMATION>() as u32) };
    let used = p.PhysicalTotal.saturating_sub(p.PhysicalAvailable) as u64 * p.PageSize as u64;
    Load { processes: p.ProcessCount, memory_mb: (used >> 20) as u32 }
}
pub fn load_before() -> Option<Load> {
    let k = CURRENT_USER.open(STORE).ok()?;
    Some(Load { processes: k.get_u32("ProcessesBefore").ok()?, memory_mb: k.get_u32("MemoryBefore").ok()? })
}
pub fn remember_load(l: Option<Load>) {
    let Ok(k) = CURRENT_USER.create(STORE) else { return };
    let _ = match l {
        Some(l) => k.set_u32("ProcessesBefore", l.processes).and(k.set_u32("MemoryBefore", l.memory_mb)),
        None => k.remove_value("ProcessesBefore").and(k.remove_value("MemoryBefore")),
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{engine::{status, Status}, tweaks::TWEAKS};

    /// Changes the real registry of the account and machine, so only for a throwaway Windows or Wine:
    /// `ULTRA_OPTIMIZE_REAL=1 cargo test`.
    #[test]
    fn real_registry() {
        if std::env::var_os("ULTRA_OPTIMIZE_REAL").is_none() {
            return;
        }
        let user = system().unwrap();
        let admin = Windows { sid: sid().unwrap(), elevated: true, tasks: OnceCell::new() };
        assert!(user.for_user("a {user}").is_ok_and(|p| p.len() > 2 && !p.contains('{')));
        let ids: Vec<&str> = TWEAKS.iter().map(|t| t.id).collect();
        let look = || TWEAKS.iter().flat_map(|t| t.actions).map(|a| match a {
            crate::tweaks::Action::Reg { root, path, name, .. } => format!("{:?}", user.get(*root, path, name)),
            crate::tweaks::Action::Item { path, name, .. } => format!("{:?}", user.get(Root::User, path, name)),
            crate::tweaks::Action::Service { name, .. } => format!("{:?}", user.service(name)),
            crate::tweaks::Action::Task(p) => format!("{:?}", user.task(p)),
            crate::tweaks::Action::Views => format!("{:?}", views::look()),
            crate::tweaks::Action::Scope => format!("{:?}", our_rules()),
            crate::tweaks::Action::Font => format!("{:?}", LOCAL_MACHINE.open(FONTS).unwrap().values().unwrap().filter(|v| v.0.contains("Segoe UI")).collect::<Vec<_>>()),
        }).collect::<Vec<_>>();
        // As on real Windows; Wine has no Segoe UI.
        LOCAL_MACHINE.create(FONTS).unwrap().set_string("Segoe UI Bold (TrueType)", "segoeuib.ttf").unwrap();
        LOCAL_MACHINE.create(FONTS).unwrap().set_string("Segoe UI (TrueType)", "segoeui.ttf").unwrap();
        views::sample();
        let before = look();
        assert_eq!(run(&ids, Change::On, Part::Admin, &admin), Vec::<String>::new());
        assert_eq!(run(&ids, Change::On, Part::User, &user), Vec::<String>::new());
        for t in TWEAKS {
            assert!(matches!(status(t, &user).unwrap(), Status::On | Status::Missing), "{}", t.id);
        }
        assert_ne!(before, look());
        // Windows takes one face back: the switch is broken, and turning it on again or undoing repairs it.
        let k = LOCAL_MACHINE.create(FONTS).unwrap();
        k.set_string("Segoe UI Bold (TrueType)", "segoeuib.ttf").unwrap();
        let f = crate::tweaks::find("font").unwrap();
        assert_eq!(status(f, &user).unwrap(), Status::Broken);
        assert!(run(&["font"], Change::On, Part::Admin, &admin).is_empty());
        assert_eq!(status(f, &user).unwrap(), Status::On);
        assert!(rescue_file().unwrap().is_file());
        let ours = || std::fs::read_dir(fonts_dir()).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().starts_with(font::PREFIX)).count();
        assert_eq!(ours(), 32);
        k.set_string("Segoe UI Bold (TrueType)", "segoeuib.ttf").unwrap();
        assert!(run(&ids, Change::Undo, Part::Admin, &admin).is_empty());
        assert!(run(&ids, Change::Undo, Part::User, &user).is_empty());
        assert_eq!(before, look());
        assert!(CURRENT_USER.open(r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}").is_err(), "empty keys are gone");
        assert_eq!(ours(), 0);
        assert!(!rescue_file().unwrap().exists());
        assert!(load().processes > 0 && load().memory_mb > 0);
    }
}
