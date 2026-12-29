//! Messages over the pipe: the length in four bytes, then JSON.
use serde::{de::DeserializeOwned, Serialize};
use std::io::{Error, ErrorKind, Read, Result, Write};
use zeroize::Zeroizing;

const MOST: usize = 256 * 1024;

pub fn send(w: &mut impl Write, m: &impl Serialize) -> Result<()> {
    // Can hold a private key; room in advance, so that growing leaves no copies behind.
    let mut b = Zeroizing::new(Vec::with_capacity(16 * 1024));
    b.extend([0; 4]);
    serde_json::to_writer(&mut *b, m)?;
    let n = b.len() - 4;
    if n > MOST {
        return Err(ErrorKind::InvalidData.into());
    }
    b[..4].copy_from_slice(&(n as u32).to_le_bytes());
    w.write_all(&b)
}
pub fn receive<T: DeserializeOwned>(r: &mut impl Read) -> Result<T> {
    let mut n = [0; 4];
    r.read_exact(&mut n)?;
    let n = u32::from_le_bytes(n) as usize;
    if n > MOST {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut b = Zeroizing::new(vec![0; n]);
    r.read_exact(&mut b)?;
    // Without the original text, which could contain a key.
    serde_json::from_slice(&b).map_err(|_| Error::from(ErrorKind::InvalidData))
}
