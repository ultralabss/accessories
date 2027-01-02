//! The two steps that need administrator rights.
use crate::{sys::*, wireguard::{dll, Library}};
use std::{fs, path::Path, thread::sleep, time::{Duration, Instant}};
use windows::{
    core::HSTRING,
    Win32::{Security::*, System::Services::*},
};
use windows_registry::LOCAL_MACHINE;

const EXE: &str = "UltraVpn.exe";
/// Exit code after which `note` holds the reason.
const FAILED: i32 = 3;

/// The caller cannot read our output, so the reason goes to the registry.
pub fn finish(r: Res<()>) -> i32 {
    match r {
        Ok(()) => 0,
        Err(e) => {
            let _ = LOCAL_MACHINE.create(KEY).and_then(|k| k.set_string("Error", &e));
            FAILED
        }
    }
}
pub fn note() -> String {
    LOCAL_MACHINE.open(KEY).and_then(|k| k.get_string("Error")).unwrap_or_default()
}

/// What stands in the way of using the service.
pub fn ready(sid: &str) -> bool {
    LOCAL_MACHINE.open(KEY).is_ok_and(|k| k.get_u32("Version").is_ok_and(|v| v == VERSION) && k.get_multi_string("Accounts").is_ok_and(|a| a.iter().any(|a| a == sid)))
        && matches!(service(SERVICE_QUERY_STATUS | SERVICE_START), Ok(Some(_)))
}

fn stop(s: &Sc) -> Res<()> {
    if status(s)?.dwCurrentState == SERVICE_STOPPED {
        return Ok(());
    }
    let _ = unsafe { ControlService(s.0, SERVICE_CONTROL_STOP, &mut SERVICE_STATUS::default()) };
    let start = Instant::now();
    while status(s)?.dwCurrentState != SERVICE_STOPPED {
        if start.elapsed() > Duration::from_secs(20) {
            return Err("the service does not stop".into());
        }
        sleep(Duration::from_millis(50));
    }
    Ok(())
}
/// The process lives a moment longer than the service, and its files with it.
fn patient(what: &str, f: impl Fn() -> std::io::Result<()>) -> Res<()> {
    let start = Instant::now();
    loop {
        match f() {
            Err(_) if start.elapsed() < Duration::from_secs(5) => sleep(Duration::from_millis(100)),
            r => return r.map_err(|e| format!("{what}: {e}")),
        }
    }
}
fn protect(dir: &Path, sddl: &str) -> Res<()> {
    let r = Rules::new(sddl)?;
    step("access rules", unsafe { SetFileSecurityW(&HSTRING::from(dir.as_os_str()), DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION, r.0) }.ok())
}

pub fn install(sid: &str) -> Res<()> {
    if !is_sid(sid) {
        return Err("account".into());
    }
    let dir = folder()?;
    let data = dir.join("Data");
    let dll = dll()?;
    let old = service(SERVICE_ALL_ACCESS)?;
    if let Some(s) = &old {
        stop(s)?;
    }
    fs::create_dir_all(&data).map_err(|e| e.to_string())?;
    // Only Windows and administrators; also over anything created below later.
    protect(&data, "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)")?;
    let exe = dir.join(EXE);
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    patient("program", || fs::copy(&me, &exe).map(|_| ()))?;
    patient("wireguard.dll", || fs::write(dir.join("wireguard.dll"), &dll))?;

    let key = LOCAL_MACHINE.create(KEY).map_err(text)?;
    let mut all: Vec<String> = key.get_multi_string("Accounts").unwrap_or_default();
    all.retain(|a| is_sid(a));
    if !all.iter().any(|a| a == sid) {
        all.push(sid.into());
    }
    let _ = key.remove_value("Error");

    let command = HSTRING::from(format!("\"{}\" --vpn service", exe.display()));
    let s = match old {
        Some(s) => {
            step("service", unsafe { ChangeServiceConfigW(s.0, SERVICE_WIN32_OWN_PROCESS, SERVICE_DEMAND_START, SERVICE_ERROR_NORMAL, &command, None, None, None, None, None, None) })?;
            s
        }
        None => unsafe {
            let scm = Sc(step("services", OpenSCManagerW(None, None, SC_MANAGER_CREATE_SERVICE | SC_MANAGER_CONNECT))?);
            Sc(step("service", CreateServiceW(scm.0, &HSTRING::from(SERVICE), &HSTRING::from("Ultra Accessories VPN"), SERVICE_ALL_ACCESS, SERVICE_WIN32_OWN_PROCESS, SERVICE_DEMAND_START, SERVICE_ERROR_NORMAL, &command, None, None, None, None, None))?)
        },
    };
    let mut text_ = wide("Holds the VPN connection of Ultra Accessories. Runs only while the app needs it.");
    let d = SERVICE_DESCRIPTIONW { lpDescription: windows::core::PWSTR(text_.as_mut_ptr()) };
    let _ = unsafe { ChangeServiceConfig2W(s.0, SERVICE_CONFIG_DESCRIPTION, Some((&raw const d).cast())) };
    // The user may start it and ask for its state, nothing else.
    let mut sddl = "D:(A;;0xf01ff;;;SY)(A;;0xf01ff;;;BA)".to_string();
    for a in &all {
        sddl += &format!("(A;;0x{:x};;;{a})", SERVICE_START | SERVICE_QUERY_STATUS);
    }
    step("service", unsafe { SetServiceObjectSecurity(s.0, DACL_SECURITY_INFORMATION, Rules::new(&sddl)?.0) })?;
    // Last, because it tells the menus that all is in place.
    key.set_multi_string("Accounts", &all.iter().map(String::as_str).collect::<Vec<_>>()).and_then(|_| key.set_u32("Version", VERSION)).map_err(text)
}

pub fn remove() -> Res<()> {
    let dir = folder()?;
    let ids: Vec<String> = fs::read_dir(dir.join("Data")).into_iter().flatten().flatten().flat_map(|a| fs::read_dir(a.path()).into_iter().flatten().flatten()).filter_map(|f| f.path().file_stem()?.to_str().map(String::from)).filter(|i| crate::model::is_id(i)).collect();
    if let Some(s) = service(SERVICE_ALL_ACCESS)? {
        stop(&s)?;
        step("service", unsafe { DeleteService(s.0) })?;
    }
    // The driver stays if the WireGuard program itself is installed.
    if !LOCAL_MACHINE.open(r"SYSTEM\CurrentControlSet\Services\WireGuardManager").is_ok() && cfg!(not(feature = "fake")) {
        if let Ok(l) = Library::load(&dir) {
            l.delete_driver();
        }
    }
    forget_networks(&ids);
    patient("files", || if dir.exists() { fs::remove_dir_all(&dir) } else { Ok(()) })?;
    // Other parts of the app may have their own things beside ours.
    if let Some(p) = dir.parent() {
        let _ = fs::remove_dir(p);
    }
    let _ = LOCAL_MACHINE.remove_tree(KEY);
    let (parent, _) = KEY.rsplit_once('\\').unwrap();
    if LOCAL_MACHINE.open(parent).is_ok_and(|k| k.keys().is_ok_and(|mut k| k.next().is_none()) && k.values().is_ok_and(|mut v| v.next().is_none())) {
        let _ = LOCAL_MACHINE.remove_tree(parent);
    }
    Ok(())
}
/// What Windows remembers about networks: settings of our adapters and the entry in its list of networks.
fn forget_networks(ids: &[String]) {
    for id in ids {
        let guid = format!("{{{}-{}-{}-{}-{}}}", &id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..]);
        for ip in ["Tcpip", "Tcpip6"] {
            let _ = LOCAL_MACHINE.remove_tree(format!(r"SYSTEM\CurrentControlSet\Services\{ip}\Parameters\Interfaces\{guid}"));
        }
    }
    const LIST: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\NetworkList";
    let below = |path: &str| -> Vec<String> { LOCAL_MACHINE.open(path).and_then(|k| k.keys().map(|k| k.collect())).unwrap_or_default() };
    let profiles = format!(r"{LIST}\Profiles");
    let ours: Vec<String> = below(&profiles).into_iter().filter(|g| {
        let name = LOCAL_MACHINE.open(format!(r"{profiles}\{g}")).and_then(|k| k.get_string("ProfileName")).unwrap_or_default();
        name == ADAPTER || name.strip_prefix(ADAPTER).is_some_and(|n| n.trim().parse::<u32>().is_ok())
    }).collect();
    for kind in ["Managed", "Unmanaged"] {
        let path = format!(r"{LIST}\Signatures\{kind}");
        for s in below(&path) {
            if LOCAL_MACHINE.open(format!(r"{path}\{s}")).and_then(|k| k.get_string("ProfileGuid")).is_ok_and(|g| ours.contains(&g)) {
                let _ = LOCAL_MACHINE.remove_tree(format!(r"{path}\{s}"));
            }
        }
    }
    for g in ours {
        let _ = LOCAL_MACHINE.remove_tree(format!(r"{profiles}\{g}"));
    }
}
