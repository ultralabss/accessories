//! One request over HTTPS, by the means of Windows, with its proxy and its certificates. Redirects are
//! not followed, as a token must not travel elsewhere. Plain HTTP only to this computer, for a
//! stand-in server.
use std::io;

pub struct Request<'a> {
    pub method: &'a str,
    pub url: &'a str,
    /// Lines `Name: value`.
    pub headers: Vec<String>,
    pub body: Vec<u8>,
}
pub struct Answer {
    pub status: u16,
    pub etag: Option<String>,
    pub kind: String,
    pub body: Vec<u8>,
}
const MOST: usize = 1 << 20;

pub struct Url<'a> {
    pub secure: bool,
    pub host: &'a str,
    pub port: u16,
    pub path: &'a str,
}
/// Only addresses that may be called at all.
pub fn parse(url: &str) -> Option<Url<'_>> {
    let (secure, rest) = match url.strip_prefix("https://") {
        Some(r) => (true, r),
        None => (false, url.strip_prefix("http://")?),
    };
    let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (at, path) = rest.split_at(cut);
    let (host, port) = match at.rsplit_once(':') {
        Some((h, p)) => (h, p.parse().ok()?),
        None => (at, if secure { 443 } else { 80 }),
    };
    let good = !host.is_empty() && host.bytes().all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b));
    let good = good && (secure || host == "127.0.0.1") && (path.is_empty() || path.starts_with('/')) && url.bytes().all(|b| b.is_ascii_graphic() && b != b'#');
    good.then_some(Url { secure, host, port, path: if path.is_empty() { "/" } else { path } })
}
/// Scheme, host and port.
pub fn origin(url: &str) -> Option<String> {
    let u = parse(url)?;
    Some(format!("{}://{}:{}", if u.secure { "https" } else { "http" }, u.host, u.port))
}

#[cfg(windows)]
pub fn send(q: &Request) -> io::Result<Answer> {
    use windows::{
        core::*,
        Win32::{Foundation::E_OUTOFMEMORY, Networking::WinHttp::*},
    };
    struct Handle(*mut core::ffi::c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
    let open = |h: *mut core::ffi::c_void| if h.is_null() { Err(Error::from_thread()) } else { Ok(Handle(h)) };
    let u = parse(q.url).ok_or(io::ErrorKind::InvalidInput)?;
    let run = || -> Result<Answer> {
        unsafe {
            // Nothing between us and this computer itself.
            let proxy = if u.secure { WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY } else { WINHTTP_ACCESS_TYPE_NO_PROXY };
            let s = open(WinHttpOpen(w!("UltraAccessories"), proxy, None, None, 0))?;
            WinHttpSetTimeouts(s.0, 10_000, 10_000, 20_000, 30_000)?;
            let c = open(WinHttpConnect(s.0, &HSTRING::from(u.host), u.port, 0))?;
            let r = open(WinHttpOpenRequest(c.0, &HSTRING::from(q.method), &HSTRING::from(u.path), None, None, std::ptr::null(), if u.secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }))?;
            WinHttpSetOption(Some(r.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_le_bytes()))?;
            WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&(WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION).to_le_bytes()))?;
            let h: Vec<u16> = q.headers.join("\r\n").encode_utf16().collect();
            let n = q.body.len() as u32;
            WinHttpSendRequest(r.0, (!h.is_empty()).then_some(&h[..]), (n > 0).then_some(q.body.as_ptr() as _), n, n, 0)?;
            WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
            let (mut code, mut n) = (0u32, 4u32);
            WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
            let text = |what: u32| {
                let mut b = [0u16; 512];
                let mut n = size_of_val(&b) as u32;
                WinHttpQueryHeaders(r.0, what, None, Some(b.as_mut_ptr() as _), &mut n, std::ptr::null_mut()).ok().map(|_| String::from_utf16_lossy(&b[..n as usize / 2]))
            };
            let (etag, kind) = (text(WINHTTP_QUERY_ETAG), text(WINHTTP_QUERY_CONTENT_TYPE).unwrap_or_default());
            let mut body = vec![];
            loop {
                let (mut b, mut n) = ([0u8; 16384], 0);
                WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
                if n == 0 {
                    return Ok(Answer { status: code as u16, etag, kind, body });
                }
                body.extend_from_slice(&b[..n as usize]);
                if body.len() > MOST {
                    return Err(E_OUTOFMEMORY.into());
                }
            }
        }
    };
    run().map_err(|e| io::Error::other(format!("{:#010x}", e.code().0)))
}
/// Elsewhere this program is only tested.
#[cfg(not(windows))]
pub fn send(q: &Request) -> io::Result<Answer> {
    use std::io::Write;
    let u = parse(q.url).filter(|u| !u.secure).ok_or(io::ErrorKind::InvalidInput)?;
    let mut tcp = std::net::TcpStream::connect((u.host, u.port))?;
    write!(tcp, "{} {} HTTP/1.1\r\nHost: {}:{}\r\nConnection: close\r\nContent-Length: {}\r\n", q.method, u.path, u.host, u.port, q.body.len())?;
    for h in &q.headers {
        write!(tcp, "{h}\r\n")?;
    }
    tcp.write_all(b"\r\n")?;
    tcp.write_all(&q.body)?;
    let mut w = crate::http::Wire::new(tcp);
    let h = w.answer()?;
    let get = |k: &str| h.get(k).map(str::to_string);
    Ok(Answer { status: h.status, etag: get("etag"), kind: get("content-type").unwrap_or_default(), body: w.whole(MOST)? })
}
