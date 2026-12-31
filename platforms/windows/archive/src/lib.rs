//! Opens and makes archives. In the single exe the work is done by `UltraAccessories.exe --archive`, a process of its own:
//! what comes from the internet may be broken on purpose, and a crash there must not take a window with it.
//! Others start it through `worker::ask`. See README.md.
pub mod make;
pub mod name;
mod out;
pub mod read;
mod span;
mod sys;
pub mod worker;

use std::{fmt, io};

/// Why it did not work. As text it is what the page gets: one word, for some with `|` and a name behind it.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// It is locked and no password was given.
    Password,
    /// The password does not fit.
    Wrong,
    /// This part of a set is not there.
    Missing(String),
    Damaged,
    /// Something the program does not know.
    Unknown,
    Space,
    Stopped,
    Gone,
    /// Another program has this file open.
    Held(String),
    Other(String),
}
impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Why::Password => f.write_str("password"),
            Why::Wrong => f.write_str("wrong"),
            Why::Missing(n) => write!(f, "missing|{n}"),
            Why::Damaged => f.write_str("damaged"),
            Why::Unknown => f.write_str("unknown"),
            Why::Space => f.write_str("space"),
            Why::Stopped => f.write_str("stopped"),
            Why::Gone => f.write_str("gone"),
            Why::Held(n) => write!(f, "held|{n}"),
            Why::Other(s) => f.write_str(s),
        }
    }
}
impl std::error::Error for Why {}
impl From<io::Error> for Why {
    fn from(e: io::Error) -> Why {
        if let Some(w) = e.get_ref().and_then(|e| e.downcast_ref::<Why>()) {
            return w.clone();
        }
        match e.kind() {
            io::ErrorKind::StorageFull => Why::Space,
            io::ErrorKind::NotFound => Why::Gone,
            io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidData | io::ErrorKind::InvalidInput => Why::Damaged,
            // Only the system has numbers for its errors; the rest is what the readers of archives say.
            _ if e.raw_os_error().is_none() => Why::Damaged,
            _ => Why::Other(e.to_string()),
        }
    }
}
impl From<Why> for io::Error {
    fn from(w: Why) -> io::Error {
        io::Error::other(w)
    }
}
pub type Res<T> = Result<T, Why>;
