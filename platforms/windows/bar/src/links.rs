//! Calendars added by their private links: the file that keeps them, and their download. The widgets
//! share this file, but only read; the bar alone writes.
use crate::ics::{date_of, day_of, Calendar, DAY};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Networking::WinHttp::*,
        Security::Cryptography::*,
        System::{SystemInformation::GetLocalTime, Time::*},
    },
};

/// UTC to our own clock, both in minutes since 1970.
pub fn local(at: i64) -> i64 {
    let (y, m, d) = date_of(at.div_euclid(DAY));
    let t = at.rem_euclid(DAY);
    let utc = SYSTEMTIME { wYear: y as u16, wMonth: m as u16, wDay: d as u16, wHour: (t / 60) as u16, wMinute: (t % 60) as u16, ..Default::default() };
    let mut l = SYSTEMTIME::default();
    match unsafe { SystemTimeToTzSpecificLocalTime(None, &utc, &mut l) } {
        Ok(_) => minutes(&l),
        Err(_) => at,
    }
}
pub fn minutes(t: &SYSTEMTIME) -> i64 {
    day_of(t.wYear as i64, t.wMonth as i64, t.wDay as i64) * DAY + t.wHour as i64 * 60 + t.wMinute as i64
}
pub fn today() -> i64 {
    minutes(&unsafe { GetLocalTime() }).div_euclid(DAY)
}

pub struct Source {
    pub url: String,
    pub text: String,
    pub cal: Calendar,
}

/// The address to download from. The link is as good as a password to the calendar, so it never
/// goes over an open connection.
pub fn address(s: &str) -> Option<String> {
    let s = s.trim();
    let (kind, rest) = s.split_once("://")?;
    let ok = ["https", "webcal", "webcals"].iter().any(|k| kind.eq_ignore_ascii_case(k));
    let host = rest.split(['/', '?', '#']).next()?;
    (ok && host.contains('.') && !host.contains('@') && !s.contains(char::is_whitespace)).then(|| format!("https://{rest}"))
}

pub fn download(url: &str) -> Result<Vec<u8>> {
    struct Handle(*mut core::ffi::c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
    let open = |h: *mut core::ffi::c_void| if h.is_null() { Err(Error::from_thread()) } else { Ok(Handle(h)) };
    let rest = url.strip_prefix("https://").ok_or(E_INVALIDARG)?;
    let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(cut);
    let path = path.split('#').next().unwrap_or("");
    let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    let (host, port) = host.split_once(':').map_or((host, 443), |(h, p)| (h, p.parse().unwrap_or(443)));
    unsafe {
        let s = open(WinHttpOpen(w!("UltraAccessories/0.1"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(s.0, 10_000, 10_000, 20_000, 30_000)?;
        let c = open(WinHttpConnect(s.0, &HSTRING::from(host), port, 0))?;
        let r = open(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(path), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        if code != 200 {
            crate::log(&format!("calendar: HTTP {code}"));
            return Err(E_FAIL.into());
        }
        let mut out = vec![];
        loop {
            let (mut b, mut n) = ([0u8; 16384], 0);
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            if n == 0 {
                return Ok(out);
            }
            out.extend_from_slice(&b[..n as usize]);
            if out.len() > 32 << 20 {
                return Err(E_OUTOFMEMORY.into());
            }
        }
    }
}

/// Locks or unlocks for this account of Windows.
fn dpapi(b: &[u8], lock: bool) -> Result<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if lock { CryptProtectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to)? } else { CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to)? }
        let v = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(to.pbData as _)));
        Ok(v)
    }
}
pub fn path() -> std::path::PathBuf {
    crate::data_dir().join("calendars.dat")
}
/// `None` if there is a file that cannot be read.
pub fn load() -> Option<Vec<Source>> {
    let b = match std::fs::read(path()) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(vec![]),
        r => r.ok()?,
    };
    let v: Vec<(String, String)> = serde_json::from_slice(&dpapi(&b, false).ok()?).ok()?;
    Some(v.into_iter().filter_map(|(url, text)| Some(Source { cal: Calendar::parse(&text)?, url, text })).collect())
}
pub fn save(all: &[Source]) {
    let v: Vec<(&str, &str)> = all.iter().map(|s| (s.url.as_str(), s.text.as_str())).collect();
    let write = || -> std::result::Result<(), Box<dyn std::error::Error>> {
        let tmp = path().with_extension("new");
        std::fs::write(&tmp, dpapi(&serde_json::to_vec(&v)?, true)?)?;
        Ok(std::fs::rename(&tmp, path())?)
    };
    if let Err(e) = write() {
        crate::log(&format!("calendars: not saved, {e}"));
    }
}

pub fn host(url: &str) -> String {
    url.trim_start_matches("https://").split(['/', ':', '?']).next().unwrap_or("").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        assert_eq!(address(" webcal://p01.icloud.com/x?a=1 ").as_deref(), Some("https://p01.icloud.com/x?a=1"));
        assert_eq!(address("HTTPS://calendar.google.com/a.ics").as_deref(), Some("https://calendar.google.com/a.ics"));
        for bad in ["http://a.sk/x", "a.sk/x", "https://localhost/", "https://me@a.sk/", "https://a.sk/x y", ""] {
            assert_eq!(address(bad), None, "{bad}");
        }
        assert_eq!(host("https://a.sk:8/x"), "a.sk");
    }

    #[test]
    fn locked_file() {
        let b = dpapi(b"link", true).unwrap();
        assert!(b != b"link" && dpapi(&b, false).unwrap() == b"link");
    }
}
