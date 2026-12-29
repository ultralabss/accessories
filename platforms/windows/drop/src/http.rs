//! The little of HTTP/1.1 that devices need to talk, on both sides, with a limit on everything.
use std::io::{self, BufRead, BufReader, Read, Write};

const HEAD: usize = 16 << 10;
fn bad(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}

#[derive(Debug, Default)]
pub struct Head {
    /// Method and target of a request; empty in an answer.
    pub method: String,
    pub path: String,
    pub query: String,
    pub status: u16,
    headers: Vec<(String, String)>,
}
impl Head {
    pub fn get(&self, k: &str) -> Option<&str> {
        self.headers.iter().find(|h| h.0.eq_ignore_ascii_case(k)).map(|h| h.1.as_str())
    }
    fn body(&self) -> io::Result<Kind> {
        let all = |k: &str| self.headers.iter().filter(|h| h.0.eq_ignore_ascii_case(k)).map(|h| h.1.trim().to_string()).collect::<Vec<_>>();
        // Two ways to say the length, or two lengths, are how requests get smuggled.
        match (&all("transfer-encoding")[..], &all("content-length")[..]) {
            ([], []) => Ok(if self.method.is_empty() && !matches!(self.status, 204 | 304) { Kind::End } else { Kind::Length(0) }),
            ([], [n]) if n.bytes().all(|b| b.is_ascii_digit()) => n.parse().map(Kind::Length).map_err(|_| bad("length")),
            ([t], []) if t.eq_ignore_ascii_case("chunked") => Ok(Kind::Chunked { left: 0, first: true }),
            _ => Err(bad("length")),
        }
    }
    pub fn closes(&self) -> bool {
        self.get("connection").is_some_and(|c| c.eq_ignore_ascii_case("close"))
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Length(u64),
    Chunked { left: u64, first: bool },
    /// Until the connection closes; only in answers.
    End,
}

/// A connection that keeps what it read too far.
pub struct Wire<S: Read + Write> {
    s: BufReader<S>,
    body: Kind,
}
impl<S: Read + Write> Wire<S> {
    pub fn new(s: S) -> Self {
        Wire { s: BufReader::with_capacity(128 << 10, s), body: Kind::Length(0) }
    }
    pub fn raw(&self) -> &S {
        self.s.get_ref()
    }

    fn head(&mut self) -> io::Result<Option<Vec<u8>>> {
        let mut b = vec![];
        loop {
            let from = b.len();
            if (&mut self.s).take((HEAD - from) as u64).read_until(b'\n', &mut b)? == 0 {
                return if b.is_empty() { Ok(None) } else { Err(bad("head")) };
            }
            if b[from..] == *b"\r\n" || b[from..] == *b"\n" {
                return Ok(Some(b));
            }
        }
    }
    fn fields(h: &[httparse::Header]) -> Vec<(String, String)> {
        h.iter().map(|h| (h.name.to_string(), String::from_utf8_lossy(h.value).into_owned())).collect()
    }
    /// The next request; nothing when the other side has hung up.
    pub fn request(&mut self) -> io::Result<Option<Head>> {
        let Some(b) = self.head()? else { return Ok(None) };
        let mut h = [httparse::EMPTY_HEADER; 48];
        let mut r = httparse::Request::new(&mut h);
        r.parse(&b).map_err(|_| bad("request"))?;
        let (path, query) = r.path.unwrap_or("").split_once('?').unwrap_or((r.path.unwrap_or(""), ""));
        let head = Head { method: r.method.unwrap_or("").into(), path: path.into(), query: query.into(), status: 0, headers: Self::fields(r.headers) };
        self.body = head.body()?;
        if head.get("expect").is_some_and(|e| e.eq_ignore_ascii_case("100-continue")) {
            self.s.get_mut().write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
        }
        Ok(Some(head))
    }
    pub fn answer(&mut self) -> io::Result<Head> {
        loop {
            let b = self.head()?.ok_or(io::ErrorKind::UnexpectedEof)?;
            let mut h = [httparse::EMPTY_HEADER; 48];
            let mut r = httparse::Response::new(&mut h);
            r.parse(&b).map_err(|_| bad("answer"))?;
            let head = Head { status: r.code.unwrap_or(0), headers: Self::fields(r.headers), ..Default::default() };
            if head.status >= 200 {
                self.body = head.body()?;
                return Ok(head);
            }
        }
    }

    /// The rest of a body of at most `most` bytes.
    pub fn whole(&mut self, most: usize) -> io::Result<Vec<u8>> {
        let mut b = vec![];
        self.take(most as u64 + 1).read_to_end(&mut b)?;
        if b.len() > most { Err(bad("too long")) } else { Ok(b) }
    }
    /// Whether all of the body was read, so that another request can follow.
    pub fn clear(&mut self) -> bool {
        // A little is cheaper to read than a new connection.
        io::copy(&mut self.take(64 << 10), &mut io::sink()).is_ok() && self.body == Kind::Length(0)
    }

    pub fn respond(&mut self, status: u16, kind: &str, more: &str, body: &[u8]) -> io::Result<()> {
        let why = match status {
            200 => "OK",
            204 => "No Content",
            403 => "Forbidden",
            404 => "Not Found",
            409 => "Conflict",
            _ => "Status",
        };
        let length = if status == 204 { String::new() } else { format!("Content-Type: {kind}\r\nContent-Length: {}\r\n", body.len()) };
        let mut out = format!("HTTP/1.1 {status} {why}\r\n{length}{more}\r\n").into_bytes();
        out.extend(body);
        let s = self.s.get_mut();
        s.write_all(&out)?;
        s.flush()
    }
    pub fn json(&mut self, status: u16, v: &impl serde::Serialize) -> io::Result<()> {
        self.respond(status, "application/json", "", &serde_json::to_vec(v)?)
    }
    /// Begins a request; the body of `length` bytes follows through `out`.
    pub fn ask(&mut self, host: &str, target: &str, kind: &str, length: u64) -> io::Result<()> {
        write!(self.s.get_mut(), "POST {target} HTTP/1.1\r\nHost: {host}\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\n\r\n")
    }
    pub fn out(&mut self) -> &mut S {
        self.s.get_mut()
    }
}
impl<S: Read + Write> Read for Wire<S> {
    /// The body of the last head.
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if b.is_empty() {
            return Ok(0);
        }
        let mut part = |left: u64, s: &mut BufReader<S>| {
            let most = b.len().min(left.min(usize::MAX as u64) as usize);
            let n = s.read(&mut b[..most])?;
            if n == 0 { Err(io::Error::from(io::ErrorKind::UnexpectedEof)) } else { Ok(n) }
        };
        match self.body {
            Kind::Length(0) => Ok(0),
            Kind::Length(left) => {
                let n = part(left, &mut self.s)?;
                self.body = Kind::Length(left - n as u64);
                Ok(n)
            }
            Kind::End => self.s.read(b),
            Kind::Chunked { mut left, first } => {
                if left == 0 {
                    let line = |s: &mut BufReader<S>| -> io::Result<String> {
                        let mut l = vec![];
                        s.take(256).read_until(b'\n', &mut l)?;
                        l.pop_if(|b| *b == b'\n').ok_or_else(|| bad("chunk"))?;
                        l.pop_if(|b| *b == b'\r');
                        String::from_utf8(l).map_err(|_| bad("chunk"))
                    };
                    if !first && !line(&mut self.s)?.is_empty() {
                        return Err(bad("chunk"));
                    }
                    let l = line(&mut self.s)?;
                    let n = l.split(';').next().unwrap_or("").trim();
                    if n.is_empty() || n.len() > 15 || !n.bytes().all(|b| b.is_ascii_hexdigit()) {
                        return Err(bad("chunk"));
                    }
                    left = u64::from_str_radix(n, 16).map_err(|_| bad("chunk"))?;
                    if left == 0 {
                        for _ in 0..16 {
                            if line(&mut self.s)?.is_empty() {
                                self.body = Kind::Length(0);
                                return Ok(0);
                            }
                        }
                        return Err(bad("trailer"));
                    }
                }
                let n = part(left, &mut self.s)?;
                self.body = Kind::Chunked { left: left - n as u64, first: false };
                Ok(n)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(io::Cursor<Vec<u8>>, Vec<u8>);
    impl Read for Fake {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            // In small pieces, as a network may.
            let n = b.len().min(3);
            self.0.read(&mut b[..n])
        }
    }
    impl Write for Fake {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.1.write(b)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    fn wire(s: &str) -> Wire<Fake> {
        Wire::new(Fake(io::Cursor::new(s.as_bytes().to_vec()), vec![]))
    }

    #[test]
    fn several_requests_on_one_connection() {
        let mut w = wire("POST /a?b=c HTTP/1.1\r\nContent-Length: 5\r\n\r\nhelloPOST /d HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\nA;x=1\r\n0123456789\r\n0\r\nT: 1\r\n\r\nGET /e HTTP/1.1\r\n\r\n");
        let h = w.request().unwrap().unwrap();
        assert!((h.path.as_str(), h.query.as_str()) == ("/a", "b=c") && w.whole(5).unwrap() == b"hello");
        assert_eq!(w.request().unwrap().unwrap().path, "/d");
        assert_eq!(w.whole(99).unwrap(), b"abc0123456789");
        assert!(w.clear());
        assert_eq!(w.request().unwrap().unwrap().path, "/e");
        assert!(w.request().unwrap().is_none());
    }
    #[test]
    fn what_is_wrong_is_refused() {
        for h in ["Content-Length: 5\r\nContent-Length: 6", "Content-Length: 5\r\nTransfer-Encoding: chunked", "Content-Length: +5", "Transfer-Encoding: gzip"] {
            assert!(wire(&format!("POST / HTTP/1.1\r\n{h}\r\n\r\nhello")).request().is_err(), "{h}");
        }
        assert!(wire(&format!("GET / HTTP/1.1\r\nA: {}", "x".repeat(HEAD))).request().is_err());
        for b in ["-1\r\n", "zz\r\n", "3\r\nabcd\r\n", "\r\n"] {
            let mut w = wire(&format!("POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n{b}"));
            w.request().unwrap();
            assert!(w.whole(99).is_err(), "{b}");
        }
        let mut w = wire("POST / HTTP/1.1\r\nContent-Length: 5\r\n\r\nhel");
        w.request().unwrap();
        assert!(w.whole(99).is_err());
        let mut w = wire("POST / HTTP/1.1\r\nContent-Length: 5\r\n\r\nhello");
        w.request().unwrap();
        assert!(w.whole(4).is_err());
    }
}
