//! Small helpers around Windows calls.
use std::path::PathBuf;
use windows::{
    core::{HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        Security::{Authorization::*, *},
        System::Services::*,
    },
};

pub type Res<T> = Result<T, String>;

pub const SERVICE: &str = "UltraAccessoriesVpn";
pub const PIPE: &str = r"\\.\pipe\UltraAccessoriesVpn";
/// What the user may do with the pipe: read and write, but not make further ends of it.
pub const PIPE_RIGHTS: u32 = 0x12019b;
/// Name of the network adapter while a tunnel is up.
pub const ADAPTER: &str = "Ultra VPN";
/// Accounts that may use the service, and its version.
pub const KEY: &str = r"Software\Ultra Accessories\VPN";
/// Goes up when the installed copy has to be replaced; the user is asked for administrator rights then.
pub const VERSION: u32 = 1;

pub fn text(e: windows::core::Error) -> String {
    let m = e.message();
    if m.is_empty() { format!("0x{:08X}", e.code().0) } else { m }
}
/// Names the step that failed, for the functions that return a number.
pub fn ok(what: &str, code: u32) -> Res<()> {
    if code == 0 { Ok(()) } else { Err(format!("{what}: {}", text(windows::core::Error::from_hresult(WIN32_ERROR(code).to_hresult())))) }
}
pub fn step<T>(what: &str, r: windows::core::Result<T>) -> Res<T> {
    r.map_err(|e| format!("{what}: {}", text(e)))
}

pub struct Handle(pub HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
pub struct Sc(pub SC_HANDLE);
impl Drop for Sc {
    fn drop(&mut self) {
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

pub fn programs() -> Res<PathBuf> {
    // Not from the environment, which the user can change for a program that asks for administrator rights.
    use windows::Win32::UI::Shell::*;
    unsafe {
        let p = step("Program Files", SHGetKnownFolderPath(&FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, None))?;
        let s = p.to_string();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0.cast()));
        Ok(PathBuf::from(s.map_err(|e| e.to_string())?))
    }
}
/// Only administrators can write there, unlike in ProgramData, so nobody else can put a program or a VPN into it.
pub fn folder() -> Res<PathBuf> {
    Ok(programs()?.join(r"Ultra Accessories\VPN"))
}

/// The account a token belongs to.
pub fn token_sid(token: HANDLE) -> Res<String> {
    unsafe {
        // Aligned for TOKEN_USER, with room for the longest SID.
        let mut buf = [0u64; 32];
        let mut len = 0;
        step("account", GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr().cast()), size_of_val(&buf) as u32, &mut len))?;
        let mut s = PWSTR::null();
        step("account", ConvertSidToStringSidW((*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut s))?;
        let out = s.to_string().unwrap_or_default();
        LocalFree(Some(HLOCAL(s.0.cast())));
        Ok(out)
    }
}
/// Whether the account is an administrator, also while the token has those rights switched off.
pub fn is_admin(token: HANDLE) -> bool {
    unsafe {
        let mut len = 0;
        let _ = GetTokenInformation(token, TokenGroups, None, 0, &mut len);
        let mut buf = vec![0u64; (len as usize).div_ceil(8).max(2)];
        if GetTokenInformation(token, TokenGroups, Some(buf.as_mut_ptr().cast()), size_of_val(&buf[..]) as u32, &mut len).is_err() {
            return false;
        }
        let g = buf.as_ptr().cast::<TOKEN_GROUPS>();
        let list = std::slice::from_raw_parts((&raw const (*g).Groups).cast::<SID_AND_ATTRIBUTES>(), (*g).GroupCount as usize);
        list.iter().any(|g| IsWellKnownSid(g.Sid, WinBuiltinAdministratorsSid).as_bool())
    }
}
pub fn my_sid() -> Res<String> {
    use windows::Win32::System::Threading::*;
    unsafe {
        let mut t = HANDLE::default();
        step("account", OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t))?;
        token_sid(Handle(t).0)
    }
}
/// The text ends up in rules of access, so it may hold nothing but a SID.
pub fn is_sid(s: &str) -> bool {
    s.starts_with("S-1-") && s.len() < 190 && s[4..].split('-').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// Rules of access written as text.
pub struct Rules(pub PSECURITY_DESCRIPTOR);
impl Rules {
    pub fn new(sddl: &str) -> Res<Rules> {
        let mut p = PSECURITY_DESCRIPTOR::default();
        step("access rules", unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(sddl), SDDL_REVISION_1, &mut p, None) })?;
        Ok(Rules(p))
    }
}
impl Drop for Rules {
    fn drop(&mut self) {
        unsafe { LocalFree(Some(HLOCAL(self.0 .0))) };
    }
}

/// Opens our service; `None` when it is not installed.
pub fn service(access: u32) -> Res<Option<Sc>> {
    service_named(SERVICE, access)
}
pub fn service_named(name: &str, access: u32) -> Res<Option<Sc>> {
    unsafe {
        let scm = Sc(step("services", OpenSCManagerW(None, None, SC_MANAGER_CONNECT))?);
        match OpenServiceW(scm.0, &HSTRING::from(name), access) {
            Ok(s) => Ok(Some(Sc(s))),
            Err(e) if e.code() == ERROR_SERVICE_DOES_NOT_EXIST.to_hresult() => Ok(None),
            Err(e) => Err(format!("service: {}", text(e))),
        }
    }
}
pub fn status(s: &Sc) -> Res<SERVICE_STATUS_PROCESS> {
    let mut b = [0u64; size_of::<SERVICE_STATUS_PROCESS>().div_ceil(8)];
    let mut n = 0;
    unsafe {
        let bytes = std::slice::from_raw_parts_mut(b.as_mut_ptr().cast::<u8>(), size_of_val(&b));
        step("service state", QueryServiceStatusEx(s.0, SC_STATUS_PROCESS_INFO, Some(bytes), &mut n))?;
        Ok(b.as_ptr().cast::<SERVICE_STATUS_PROCESS>().read())
    }
}
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn pcw(v: &[u16]) -> PCWSTR {
    PCWSTR(v.as_ptr())
}
