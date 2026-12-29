//! With the feature `fake` this program can stand in for `wireguard.exe`: the same arguments and services, no network.
//! A VPN named `Zle` starts and ends at once.
use crate::sys::*;
use std::{sync::OnceLock, thread::sleep, time::Duration};
use windows::{core::{HSTRING, PWSTR}, Win32::System::Services::*};

static STOP: OnceLock<()> = OnceLock::new();
fn report(h: SERVICE_STATUS_HANDLE, state: SERVICE_STATUS_CURRENT_STATE) {
    let s = SERVICE_STATUS { dwServiceType: SERVICE_WIN32_OWN_PROCESS, dwCurrentState: state, dwControlsAccepted: SERVICE_ACCEPT_STOP, ..Default::default() };
    let _ = unsafe { SetServiceStatus(h, &s) };
}
unsafe extern "system" fn control(_: u32) {
    let _ = STOP.set(());
}
unsafe extern "system" fn main(_: u32, _: *mut PWSTR) {
    let Ok(h) = RegisterServiceCtrlHandlerW(&HSTRING::from("x"), Some(control)) else { return };
    report(h, SERVICE_START_PENDING);
    sleep(Duration::from_millis(700));
    if !std::env::args().any(|a| a.contains("Zle")) {
        report(h, SERVICE_RUNNING);
        while STOP.get().is_none() {
            sleep(Duration::from_millis(20));
        }
    }
    report(h, SERVICE_STOPPED);
}
pub fn run(what: &str, arg: &str) -> Res<()> {
    unsafe {
        let scm = Sc(step("scm", OpenSCManagerW(None, None, SC_MANAGER_ALL_ACCESS))?);
        match what {
            "/tunnelservice" => {
                let mut n = wide("x");
                let t = [SERVICE_TABLE_ENTRYW { lpServiceName: PWSTR(n.as_mut_ptr()), lpServiceProc: Some(main) }, Default::default()];
                step("run", StartServiceCtrlDispatcherW(t.as_ptr()))
            }
            "/installtunnelservice" => {
                let name = arg.rsplit('\\').next().and_then(|n| n.strip_suffix(".conf.dpapi")).ok_or("path")?;
                let me = std::env::current_exe().map_err(|e| e.to_string())?;
                let c = HSTRING::from(format!("\"{}\" /tunnelservice \"{arg}\"", me.display()));
                let s = Sc(step("create", CreateServiceW(scm.0, &HSTRING::from(format!("WireGuardTunnel${name}")), None, SERVICE_ALL_ACCESS, SERVICE_WIN32_OWN_PROCESS, SERVICE_AUTO_START, SERVICE_ERROR_NORMAL, &c, None, None, None, None, None))?);
                step("start", StartServiceW(s.0, None))
            }
            _ => {
                let s = service_named(&format!("WireGuardTunnel${arg}"), SERVICE_ALL_ACCESS)?.ok_or("none")?;
                let _ = ControlService(s.0, SERVICE_CONTROL_STOP, &mut SERVICE_STATUS::default());
                step("delete", DeleteService(s.0))
            }
        }
    }
}
