//! VPNs of other programs: what is there, whether it is on and since when. See README, "Other programs".
//! WireGuard is asked by the service, because only Windows and administrators may see its VPNs; OpenVPN by the menus.
use crate::{model::*, sys::*};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom},
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
use windows::{
    core::{HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp, Rras::*},
        System::{Diagnostics::ToolHelp::*, Services::*, SystemInformation::{GetLocalTime, GetSystemDirectoryW}, Threading::*, Time::SystemTimeToFileTime},
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    },
};
use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

/// Starts a program as the user would.
fn start(exe: &Path, args: &str) {
    let (exe, args) = (HSTRING::from(exe.as_os_str()), HSTRING::from(args));
    // Can wait for a question of Windows.
    std::thread::spawn(move || {
        unsafe { ShellExecuteW(None, None, &exe, &args, PCWSTR::null(), SW_SHOWNORMAL) };
    });
}
/// Shows the program an entry belongs to.
pub fn show(o: &Other) {
    let exe = match o.app {
        App::Windows => return start(Path::new("ms-settings:network-vpn"), ""),
        App::WireGuard => wireguard::exe(),
        App::OpenVpn => openvpn::exe(),
        App::OpenVpnConnect => connect_exe(),
    };
    let Some(exe) = exe else { return };
    // OpenVPN lives beside the clock; its only window is the one of a connection.
    let args = if o.app == App::OpenVpn && o.phase.is_some() { format!("--command status \"{}\"", o.id) } else { String::new() };
    start(&exe, &args);
}
fn entry(app: App, name: &str, reach: Reach) -> Other {
    Other { app, id: String::new(), name: name.into(), reach, phase: None, seconds: None }
}

pub mod wireguard {
    use super::*;

    const ENDING: &str = ".conf.dpapi";
    pub fn exe() -> Option<PathBuf> {
        Some(programs().ok()?.join(r"WireGuard\wireguard.exe")).filter(|p| p.is_file())
    }
    /// The line shown as long as our service may not look.
    pub fn locked() -> Option<Other> {
        exe().map(|_| entry(App::WireGuard, "WireGuard", Reach::Ask))
    }
    fn configs() -> Res<PathBuf> {
        Ok(programs()?.join(r"WireGuard\Data\Configurations"))
    }
    /// The only names WireGuard itself allows.
    pub fn is_name(s: &str) -> bool {
        (1..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_=+.-".contains(&b))
    }
    /// Names from the files; what is in them stays unread.
    fn names() -> Vec<String> {
        let files = configs().and_then(|c| fs::read_dir(c).map_err(|e| e.to_string()));
        let mut v: Vec<String> = files.into_iter().flatten().flatten().filter_map(|f| f.file_name().to_str()?.strip_suffix(ENDING).map(String::from)).filter(|n| is_name(n)).collect();
        v.sort_by_key(|n| n.to_lowercase());
        v
    }
    fn tunnel(name: &str) -> (Option<Phase>, Option<u64>) {
        let Ok(Some(s)) = service_named(&format!("WireGuardTunnel${name}"), SERVICE_QUERY_STATUS) else { return (None, None) };
        match status(&s) {
            Ok(s) if s.dwCurrentState == SERVICE_RUNNING => (Some(Phase::Connected), age(s.dwProcessId)),
            Ok(s) if s.dwCurrentState == SERVICE_START_PENDING => (Some(Phase::Connecting), None),
            _ => (None, None),
        }
    }
    /// Seconds since a process started; for a tunnel, since it was switched on.
    fn age(pid: u32) -> Option<u64> {
        unsafe {
            let p = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
            let (mut from, mut x, mut y, mut z) = Default::default();
            GetProcessTimes(p.0, &mut from, &mut x, &mut y, &mut z).ok()?;
            Some(crate::service::now().saturating_sub(ticks(from)) / 10_000_000)
        }
    }
    /// In the service. WireGuard shows its VPNs to administrators only, and so do we.
    pub fn list(admin: bool) -> Vec<Other> {
        if exe().is_none() {
            return vec![];
        }
        let names = if admin { names() } else { vec![] };
        if names.is_empty() {
            return vec![entry(App::WireGuard, "WireGuard", Reach::Open)];
        }
        names.into_iter().map(|n| {
            let (phase, seconds) = tunnel(&n);
            Other { app: App::WireGuard, id: n.clone(), name: n, reach: Reach::Full, phase, seconds }
        }).collect()
    }
    /// In the service: what WireGuard itself does when its button is clicked, through its documented arguments.
    pub fn switch(name: &str, on: bool) -> Result<(), Trouble> {
        let exe = exe().ok_or(Trouble::Missing)?;
        let name = names().into_iter().find(|n| n == name).ok_or(Trouble::Missing)?;
        let there = matches!(service_named(&format!("WireGuardTunnel${name}"), SERVICE_QUERY_STATUS), Ok(Some(_)));
        if there && on && tunnel(&name).0.is_some() || !there && !on {
            return Ok(());
        }
        let bad = |_| Trouble::Other(name.clone());
        let mut c = Command::new(exe);
        if on {
            c.arg("/installtunnelservice").arg(configs().map_err(Trouble::Service)?.join(format!("{name}{ENDING}")));
        } else {
            c.arg("/uninstalltunnelservice").arg(&name);
        }
        let mut p = c.creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(bad)?;
        let start = Instant::now();
        loop {
            match p.try_wait().map_err(bad)? {
                Some(s) => return if s.success() { Ok(()) } else { Err(Trouble::Other(name)) },
                // It reports mistakes in a window, which nobody can see from here.
                None if start.elapsed() > Duration::from_secs(12) => {
                    let _ = p.kill();
                    return Err(Trouble::Other(name));
                }
                None => std::thread::sleep(Duration::from_millis(30)),
            }
        }
    }
}

pub mod openvpn {
    use super::*;

    const LM: &str = r"Software\OpenVPN";
    const CU: &str = r"Software\OpenVPN-GUI";
    /// Enough for a long day of messages.
    const MOST: u64 = 2 << 20;

    fn root() -> Option<PathBuf> {
        LOCAL_MACHINE.open(LM).ok()?.get_string("").ok().filter(|s| !s.is_empty()).map(PathBuf::from)
    }
    pub fn exe() -> Option<PathBuf> {
        root().map(|r| r.join(r"bin\openvpn-gui.exe")).filter(|p| p.is_file())
    }
    pub fn list() -> Vec<Other> {
        let (Some(root), Some(_)) = (root(), exe()) else { return vec![] };
        let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default());
        let own = |name: &str, usual: &str| CURRENT_USER.open(CU).and_then(|k| k.get_string(name)).ok().filter(|s| !s.is_empty() && !s.contains('%')).map_or_else(|| home.join(usual), PathBuf::from);
        let all = LOCAL_MACHINE.open(LM).and_then(|k| k.get_string("config_dir")).map_or_else(|_| root.join("config"), PathBuf::from);
        let v = read(&[own("config_dir", r"OpenVPN\config"), all], &own("log_dir", r"OpenVPN\log"), running());
        if v.is_empty() { vec![entry(App::OpenVpn, "OpenVPN", Reach::Open)] } else { v }
    }
    fn files(dir: &Path, deep: u8, v: &mut Vec<String>) {
        for f in fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(kind) = f.file_type() else { continue };
            if kind.is_dir() && deep > 0 {
                files(&f.path(), deep - 1, v);
            } else if let Some(n) = f.file_name().to_str() {
                // A dash in front would be taken for an option.
                if n.to_lowercase().ends_with(".ovpn") && !n.starts_with('-') && !v.iter().any(|o| o.eq_ignore_ascii_case(n)) {
                    v.push(n.into());
                }
            }
        }
    }
    pub fn read(configs: &[PathBuf], logs: &Path, running: bool) -> Vec<Other> {
        let mut names = vec![];
        configs.iter().for_each(|c| files(c, 3, &mut names));
        names.sort_by_key(|n| n.to_lowercase());
        names.into_iter().map(|id| {
            let name = id[..id.len() - 5].to_string();
            let (phase, seconds) = if running { log(&logs.join(format!("{name}.log"))) } else { (None, None) };
            Other { app: App::OpenVpn, id, name, reach: Reach::Full, phase, seconds }
        }).collect()
    }
    fn running() -> bool {
        unsafe {
            let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
            let s = Handle(s);
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(s.0, &mut e);
            while more.is_ok() {
                let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
                if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case("openvpn.exe") {
                    return true;
                }
                more = Process32NextW(s.0, &mut e);
            }
            false
        }
    }
    /// OpenVPN keeps its log open for writing as long as it runs.
    fn log(path: &Path) -> (Option<Phase>, Option<u64>) {
        const READ: u32 = 1;
        match OpenOptions::new().read(true).share_mode(READ).open(path) {
            Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION.0 as i32) => {}
            _ => return (None, None),
        }
        let text = || {
            let mut f = File::open(path).ok()?;
            let from = f.metadata().ok()?.len().saturating_sub(MOST);
            f.seek(SeekFrom::Start(from)).ok()?;
            let mut b = vec![];
            f.read_to_end(&mut b).ok()?;
            Some(String::from_utf8_lossy(&b).into_owned())
        };
        state(&text().unwrap_or_default(), local())
    }
    /// `now` in seconds of local time, as in the log.
    pub fn state(log: &str, now: u64) -> (Option<Phase>, Option<u64>) {
        let up = log.rfind("Initialization Sequence Completed");
        // Said before every new attempt.
        let down = log.rfind("process restarting");
        match up {
            Some(u) if down.is_none_or(|d| d < u) => {
                let line = log[..u].rsplit('\n').next().unwrap_or_default();
                (Some(Phase::Connected), time(line).map(|t| now.saturating_sub(t)))
            }
            _ => (Some(Phase::Connecting), None),
        }
    }
    /// `2026-12-29 03:10:00 ...`; older versions write it in words, then there is no time.
    pub fn time(line: &str) -> Option<u64> {
        let n = |a: usize, b: usize| line.get(a..b)?.parse::<u16>().ok();
        let t = SYSTEMTIME { wYear: n(0, 4)?, wMonth: n(5, 7)?, wDay: n(8, 10)?, wHour: n(11, 13)?, wMinute: n(14, 16)?, wSecond: n(17, 19)?, ..Default::default() };
        let mut f = FILETIME::default();
        unsafe { SystemTimeToFileTime(&t, &mut f) }.ok()?;
        Some(ticks(f) / 10_000_000)
    }
    fn local() -> u64 {
        let mut f = FILETIME::default();
        let _ = unsafe { SystemTimeToFileTime(&GetLocalTime(), &mut f) };
        ticks(f) / 10_000_000
    }
    /// The program does the work and asks for a password itself if it needs one.
    pub fn switch(id: &str, on: bool) {
        if let Some(exe) = exe() {
            start(&exe, &format!("--command {} \"{id}\"", if on { "connect" } else { "disconnect" }));
        }
    }
}

pub mod windows_own {
    use super::*;

    fn text(s: &[u16]) -> String {
        String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())])
    }
    /// Names with the file each is written in, those of the account and those of everybody.
    fn entries() -> Vec<(String, String)> {
        let empty = RASENTRYNAMEW { dwSize: size_of::<RASENTRYNAMEW>() as u32, ..Default::default() };
        let mut v = vec![empty; 16];
        for _ in 0..3 {
            let (mut size, mut n) = (size_of_val(&v[..]) as u32, 0);
            match unsafe { RasEnumEntriesW(None, None, Some(v.as_mut_ptr()), &mut size, &mut n) } {
                0 => return v[..n as usize].iter().map(|e| {
                    // The structure is packed.
                    let (name, file) = (e.szEntryName, e.szPhonebookPath);
                    (text(&name), text(&file))
                }).collect(),
                603 => v = vec![empty; size as usize / size_of::<RASENTRYNAMEW>() + 1],
                _ => break,
            }
        }
        vec![]
    }
    /// Connections there are, also those on their way.
    fn live() -> Vec<(String, Phase, Option<u64>)> {
        let mut c = [RASCONNW { dwSize: size_of::<RASCONNW>() as u32, ..Default::default() }; 8];
        let (mut size, mut n) = (size_of_val(&c) as u32, 0);
        if unsafe { RasEnumConnectionsW(Some(c.as_mut_ptr()), &mut size, &mut n) } != 0 {
            return vec![];
        }
        c[..n as usize].iter().map(|c| {
            let (name, h) = (c.szEntryName, c.hrasconn);
            let mut s = RASCONNSTATUSW { dwSize: size_of::<RASCONNSTATUSW>() as u32, ..Default::default() };
            let up = unsafe { RasGetConnectStatusW(h, &mut s) } == 0 && { s.rasconnstate } == RASCS_Connected;
            let mut t = RAS_STATS { dwSize: size_of::<RAS_STATS>() as u32, ..Default::default() };
            let timed = up && unsafe { RasGetConnectionStatistics(h, &mut t) } == 0;
            (text(&name), if up { Phase::Connected } else { Phase::Connecting }, timed.then_some(t.dwConnectDuration as u64 / 1000))
        }).collect()
    }
    pub fn list() -> Vec<Other> {
        let (live, mut names) = (live(), entries());
        names.sort_by_key(|n| n.0.to_lowercase());
        names.dedup_by(|a, b| a.0 == b.0);
        names.into_iter().map(|(name, _)| {
            let on = live.iter().find(|l| l.0 == name);
            Other { app: App::Windows, id: name.clone(), name, reach: Reach::Full, phase: on.map(|l| l.1), seconds: on.and_then(|l| l.2) }
        }).collect()
    }
    /// Takes as long as the connection needs. Uses the password Windows has stored; without one Windows asks in its own window.
    pub fn switch(name: &str, on: bool) -> Result<(), Trouble> {
        let bad = |e: std::io::Error| Trouble::Dial(e.to_string());
        let file = entries().into_iter().find(|e| e.0 == name).ok_or(Trouble::Missing)?.1;
        let tool = |exe: &str| Command::new(system().join(exe));
        let mut c = tool("rasdial.exe");
        c.arg(name).creation_flags(CREATE_NO_WINDOW.0);
        if on {
            c.arg(format!("/PHONEBOOK:{file}"));
        } else {
            c.arg("/DISCONNECT");
        }
        let code = c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).status().map_err(bad)?.code().unwrap_or(1) as u32;
        match code {
            0 => Ok(()),
            _ if !on => Err(Trouble::Dial(reason(code))),
            // Wrong or missing name and password, or a kind that needs its own window.
            691 | 703 | 798 | 86 | 1326 => tool("rasphone.exe").arg("-f").arg(&file).arg("-d").arg(name).spawn().map(|_| ()).map_err(bad),
            _ => Err(Trouble::Dial(reason(code))),
        }
    }
    fn reason(code: u32) -> String {
        let mut b = [0u16; 512];
        if unsafe { RasGetErrorStringW(code, &mut b) } == 0 { format!("{} ({code})", text(&b).trim()) } else { format!("({code})") }
    }
    fn system() -> PathBuf {
        let mut b = [0u16; 260];
        let n = unsafe { GetSystemDirectoryW(Some(&mut b)) } as usize;
        PathBuf::from(String::from_utf16_lossy(&b[..n.min(260)]))
    }
}

fn connect_exe() -> Option<PathBuf> {
    Some(programs().ok()?.join(r"OpenVPN Connect\OpenVPNConnect.exe")).filter(|p| p.is_file())
}
/// OpenVPN Connect tells nobody which of its VPNs is on; only its adapter shows that one is.
pub fn connect() -> Option<Other> {
    connect_exe()?;
    let mut on = false;
    unsafe {
        let mut t = std::ptr::null_mut();
        if GetIfTable2(&mut t).is_ok() {
            let rows = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
            on = rows.iter().any(|r| r.OperStatus == IfOperStatusUp && String::from_utf16_lossy(&r.Description).contains("OpenVPN Connect"));
            FreeMibTable(t.cast());
        }
    }
    Some(Other { phase: on.then_some(Phase::Connected), ..entry(App::OpenVpnConnect, "OpenVPN Connect", Reach::Open) })
}
fn ticks(f: FILETIME) -> u64 {
    (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(wireguard::is_name("Domov-2.a=b+c_d"));
        for bad in ["", "a b", "a/b", r"a\b", "á", "a\"", &"x".repeat(33)] {
            assert!(!wireguard::is_name(bad), "{bad}");
        }
    }
    #[test]
    fn openvpn_log() {
        let now = openvpn::time("2026-12-29 03:10:05 x").unwrap();
        let up = "2026-12-29 02:00:00 TCP/UDP\n2026-12-29 02:10:00 Initialization Sequence Completed\n";
        assert_eq!(openvpn::state(up, now), (Some(Phase::Connected), Some(3605)));
        let again = format!("{up}2026-12-29 03:00:00 SIGUSR1[soft,ping-restart] received, process restarting\n");
        assert_eq!(openvpn::state(&again, now), (Some(Phase::Connecting), None));
        assert_eq!(openvpn::state(&(again + up), now).0, Some(Phase::Connected));
        assert_eq!(openvpn::state("Tue Dec 29 02:10:00 2026 Initialization Sequence Completed", now), (Some(Phase::Connected), None));
        assert_eq!(openvpn::state("", now), (Some(Phase::Connecting), None));
    }
    #[test]
    fn openvpn_files() {
        let dir = std::env::temp_dir().join(format!("uvpn{}", std::process::id()));
        fs::create_dir_all(dir.join("c/praca")).unwrap();
        fs::write(dir.join("c/praca/Praca.ovpn"), "").unwrap();
        fs::write(dir.join("c/-x.ovpn"), "").unwrap();
        fs::write(dir.join("c/Domov.OVPN"), "").unwrap();
        fs::write(dir.join("Domov.log"), "2026-12-29 02:10:00 Initialization Sequence Completed\n").unwrap();
        let list = |running| openvpn::read(&[dir.join("c"), dir.join("none")], &dir, running);
        // As OpenVPN holds it.
        let held = OpenOptions::new().append(true).share_mode(1).open(dir.join("Domov.log")).unwrap();
        let v = list(true);
        assert_eq!(v.iter().map(|o| (o.name.as_str(), o.id.as_str(), o.phase)).collect::<Vec<_>>(), [("Domov", "Domov.OVPN", Some(Phase::Connected)), ("Praca", "Praca.ovpn", None)]);
        assert!(v[0].seconds.is_some() && list(false)[0].phase.is_none());
        drop(held);
        assert_eq!(list(true)[0].phase, None);
        fs::remove_dir_all(dir).unwrap();
    }
}
