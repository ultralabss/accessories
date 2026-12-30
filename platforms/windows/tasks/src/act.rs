//! What can be done with a process, and services.
use crate::model::{Group, Proc};
use std::os::windows::process::CommandExt;
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*, Imaging::*},
        System::{Com::*, Services::*, Threading::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Trouble {
    /// Administrator rights would help.
    Rights,
    /// Windows or the program itself forbids it to everybody.
    Guarded,
    /// The PC would stop at once.
    Vital,
    Gone,
    Other(i32),
}
type Res<T> = std::result::Result<T, Trouble>;
fn why(e: Error, admin: bool) -> Trouble {
    match e.code() {
        E_ACCESSDENIED if admin => Trouble::Guarded,
        E_ACCESSDENIED => Trouble::Rights,
        c if c == ERROR_INVALID_PARAMETER.to_hresult() => Trouble::Gone,
        c => Trouble::Other(c.0),
    }
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
/// Opens a process if it is still the one that was shown.
fn open(p: &Proc, rights: PROCESS_ACCESS_RIGHTS, admin: bool) -> Res<Handle> {
    unsafe {
        let h = Handle(OpenProcess(rights | PROCESS_QUERY_LIMITED_INFORMATION, false, p.pid).map_err(|e| why(e, admin))?);
        let mut t = [FILETIME::default(); 4];
        let [born, a, b, c] = &mut t;
        GetProcessTimes(h.0, born, a, b, c).map_err(|e| why(e, admin))?;
        let born = (t[0].dwHighDateTime as i64) << 32 | t[0].dwLowDateTime as i64;
        if born != p.born { Err(Trouble::Gone) } else { Ok(h) }
    }
}

/// Ends all of them; the first trouble is told, but the others are still ended.
pub fn end(all: &[Proc], admin: bool) -> Res<()> {
    windows_core::link!("ntdll.dll" "system" fn NtQueryInformationProcess(h: HANDLE, what: i32, out: *mut core::ffi::c_void, len: u32, used: *mut u32) -> NTSTATUS);
    let mut r = Ok(());
    for p in all {
        let one = || {
            let h = open(p, PROCESS_TERMINATE, admin)?;
            let mut vital = 0u32;
            unsafe {
                // What `IsProcessCritical` asks (ProcessBreakOnTermination), which Wine does not have.
                if NtQueryInformationProcess(h.0, 29, &mut vital as *mut _ as _, 4, std::ptr::null_mut()).is_ok() && vital != 0 {
                    return Err(Trouble::Vital);
                }
                TerminateProcess(h.0, 1).map_err(|e| why(e, admin))
            }
        };
        match one() {
            // Often the first one takes the others with it.
            Ok(()) | Err(Trouble::Gone) => {}
            Err(e) => r = r.and(Err(e)),
        }
    }
    r
}
/// Asks the windows to close, as their own cross does; a program may still ask about unsaved work.
pub fn close(g: &Group) {
    for w in g.procs.iter().flat_map(|p| &p.wins) {
        let _ = unsafe { PostMessageW(Some(HWND(*w as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}
pub fn hold(all: &[Proc], on: bool, admin: bool) -> Res<()> {
    windows_core::link!("ntdll.dll" "system" fn NtSuspendProcess(h: HANDLE) -> NTSTATUS);
    windows_core::link!("ntdll.dll" "system" fn NtResumeProcess(h: HANDLE) -> NTSTATUS);
    all.iter().try_for_each(|p| {
        let h = open(p, PROCESS_SUSPEND_RESUME, admin)?;
        unsafe { if on { NtSuspendProcess(h.0) } else { NtResumeProcess(h.0) } }.ok().map_err(|e| why(e, admin))
    })
}
/// Windows' efficiency mode: low priority on the slower cores at a lower clock.
pub fn calm(all: &[Proc], on: bool, admin: bool) -> Res<()> {
    all.iter().try_for_each(|p| {
        let h = open(p, PROCESS_SET_INFORMATION, admin)?;
        let s = PROCESS_POWER_THROTTLING_STATE { Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION, ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED, StateMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 } };
        unsafe {
            SetPriorityClass(h.0, if on { IDLE_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS }).map_err(|e| why(e, admin))?;
            // Windows 10 knows only the priority.
            let _ = SetProcessInformation(h.0, ProcessPowerThrottling, &s as *const _ as _, size_of_val(&s) as u32);
        }
        Ok(())
    })
}
pub fn is_calm(p: &Proc) -> bool {
    open(p, PROCESS_QUERY_LIMITED_INFORMATION, true).is_ok_and(|h| unsafe { GetPriorityClass(h.0) } == IDLE_PRIORITY_CLASS.0)
}

/// Through the Explorer that already runs, so that nothing gets our administrator rights.
fn explorer(arg: &str) {
    let _ = std::process::Command::new(format!(r"{}\explorer.exe", std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into()))).raw_arg(arg).spawn();
}
pub fn show(path: &str) {
    explorer(&format!("/select,\"{path}\""));
}
pub fn look_up(file: &str) {
    let q: String = file.bytes().map(|b| if b.is_ascii_alphanumeric() || b == b'.' || b == b'-' { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    explorer(&format!("\"https://www.google.com/search?q={q}\""));
}
pub fn restart_explorer(g: &Group, admin: bool) -> Res<()> {
    // Windows starts its shell again by itself; it does not after a clean end, hence the hard one.
    end(&g.procs, admin)?;
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(2500));
        if unsafe { FindWindowW(w!("Progman"), None) }.is_err() {
            explorer("");
        }
    });
    Ok(())
}

/// Starts this program again with administrator rights. `Ok(false)` if the user refuses.
pub fn elevate(owner: Option<HWND>) -> Result<bool> {
    let exe = HSTRING::from(std::env::current_exe().map_err(|_| Error::from(E_FAIL))?.as_os_str());
    let args = HSTRING::from("--tasks --admin");
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI, hwnd: owner.unwrap_or_default(), lpVerb: w!("runas"), lpFile: PCWSTR(exe.as_ptr()), lpParameters: PCWSTR(args.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
    match unsafe { ShellExecuteExW(&mut i) } {
        Ok(()) => Ok(true),
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => Ok(false),
        Err(e) => Err(e),
    }
}

// --- Services

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Service {
    pub key: String,
    pub name: String,
    pub on: bool,
    /// On its way to the other state.
    pub busy: bool,
    pub pid: u32,
    pub stoppable: bool,
}
struct Sc(SC_HANDLE);
impl Drop for Sc {
    fn drop(&mut self) {
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}
pub fn services() -> Vec<Service> {
    unsafe {
        let Ok(m) = OpenSCManagerW(None, None, SC_MANAGER_ENUMERATE_SERVICE) else { return vec![] };
        let m = Sc(m);
        let (mut need, mut n, mut next) = (0, 0, 0);
        let _ = EnumServicesStatusExW(m.0, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, None, &mut need, &mut n, Some(&mut next), None);
        let mut buf = vec![0u64; need as usize / 8 + 1024];
        next = 0;
        let bytes = std::slice::from_raw_parts_mut(buf.as_mut_ptr() as *mut u8, buf.len() * 8);
        if EnumServicesStatusExW(m.0, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, Some(bytes), &mut need, &mut n, Some(&mut next), None).is_err() {
            return vec![];
        }
        let list = std::slice::from_raw_parts(buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, n as usize);
        let mut v: Vec<Service> = list
            .iter()
            .map(|s| {
                let t = &s.ServiceStatusProcess;
                Service {
                    key: s.lpServiceName.to_string().unwrap_or_default(),
                    name: s.lpDisplayName.to_string().unwrap_or_default(),
                    on: matches!(t.dwCurrentState, SERVICE_RUNNING | SERVICE_START_PENDING | SERVICE_PAUSED),
                    busy: matches!(t.dwCurrentState, SERVICE_START_PENDING | SERVICE_STOP_PENDING),
                    pid: t.dwProcessId,
                    stoppable: t.dwControlsAccepted & SERVICE_ACCEPT_STOP != 0,
                }
            })
            .collect();
        v.sort_by_key(|s| (!s.on, s.name.to_lowercase()));
        v
    }
}
pub fn switch(key: &str, on: bool, admin: bool) -> Res<()> {
    unsafe {
        let m = Sc(OpenSCManagerW(None, None, SC_MANAGER_CONNECT).map_err(|e| why(e, admin))?);
        let s = Sc(OpenServiceW(m.0, &HSTRING::from(key), if on { SERVICE_START } else { SERVICE_STOP }).map_err(|e| why(e, admin))?);
        if on {
            StartServiceW(s.0, None).map_err(|e| why(e, admin))
        } else {
            let mut st = SERVICE_STATUS::default();
            ControlService(s.0, SERVICE_CONTROL_STOP, &mut st).map_err(|e| why(e, admin))
        }
    }
}

// --- Pictures

pub type Pixels = (u32, u32, Vec<u8>);
/// The icon of a program, premultiplied BGRA.
pub fn icon(path: &str) -> Option<Pixels> {
    unsafe {
        let mut p = [0u16; 260];
        if path.encode_utf16().count() >= 260 {
            return None;
        }
        path.encode_utf16().enumerate().for_each(|(i, c)| p[i] = c);
        let mut found = [HICON::default()];
        if PrivateExtractIconsW(&p, 0, 48, 48, Some(&mut found), None, 0) != 1 || found[0].is_invalid() {
            return None;
        }
        let read = || -> Result<Pixels> {
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let to = wic.CreateFormatConverter()?;
            to.Initialize(&wic.CreateBitmapFromHICON(found[0])?, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let (mut w, mut h) = (0, 0);
            to.GetSize(&mut w, &mut h)?;
            let mut px = vec![0; (w * h * 4) as usize];
            to.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
            Ok((w, h, px))
        };
        let r = read();
        let _ = DestroyIcon(found[0]);
        r.ok()
    }
}

/// The wallpaper, very small, which makes it a blur once it is drawn large.
pub fn wallpaper() -> Option<Pixels> {
    unsafe {
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).ok()?;
        let p = d.GetWallpaper(None).or_else(|_| d.GetWallpaper(PCWSTR(d.GetMonitorDevicePathAt(0)?.0))).ok()?;
        let file = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        if file.is_empty() {
            return None;
        }
        small(&file).ok()
    }
}
pub fn small(file: &str) -> Result<Pixels> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let pic = f.CreateDecoderFromFilename(&HSTRING::from(file), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let s = f.CreateBitmapScaler()?;
        let (w, h) = (16, 10);
        s.Initialize(&pic, w, h, WICBitmapInterpolationModeFant)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&s, &GUID_WICPixelFormat32bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut b = vec![0u8; (w * h * 4) as usize];
        c.CopyPixels(std::ptr::null(), w * 4, &mut b)?;
        Ok((w, h, b))
    }
}
/// Shadow and round corners from Windows for a window without its frame.
pub fn frame(h: HWND, dark: bool) {
    unsafe {
        let m = windows::Win32::UI::Controls::MARGINS { cyBottomHeight: 1, ..Default::default() };
        let _ = DwmExtendFrameIntoClientArea(h, &m);
        let d = BOOL::from(dark);
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &d as *const _ as _, 4);
        let r = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &r as *const _ as _, 4);
        let _ = RedrawWindow(Some(h), None, None, RDW_FRAME | RDW_INVALIDATE);
    }
}
