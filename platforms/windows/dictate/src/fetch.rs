//! The model and the library that runs it: downloaded once, when the user turns dictation on.
//! Every file is pinned by its SHA-256, so nothing else can come in its place.
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub struct Item {
    pub name: &'static str,
    pub url: &'static str,
    pub size: u64,
    pub sha: &'static str,
}
const MODEL: &str = "https://huggingface.co/vibeide-dev/parakeet-tdt-0.6b-v3-sk-sherpa-onnx-int8/resolve/656db267f4e0d5b1335c78bc6aec1d37ca37c6ec/";
/// The library comes as a Python package, which is a zip archive.
const PACK: &str = "engine.zip";
pub const FILES: [Item; 5] = [
    Item { name: PACK, url: "https://files.pythonhosted.org/packages/17/1c/c257f40d17c228c627961f7d65fbb2aa4397c7393cb6779b99eeb32f9947/sherpa_onnx_core-2.0.4-py3-none-win_amd64.whl", size: 18_346_926, sha: "c4ae7a06bedc35b52f1278c2dbddd5d33758ae0573a11357bcf87577c8502574" },
    Item { name: "tokens.txt", url: "tokens.txt", size: 93_939, sha: "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d" },
    Item { name: "joiner.int8.onnx", url: "joiner.int8.onnx", size: 6_355_277, sha: "0d999f3ab9c46a64f35ed81eef45086d7bd14f408d73296fa1a424a7fa5ca2e0" },
    Item { name: "decoder.int8.onnx", url: "decoder.int8.onnx", size: 11_845_275, sha: "3a3dbd37acd24dad2f1a712743dcdcb0d60c013033273847c194d7d0464a6bf5" },
    Item { name: "encoder.int8.onnx", url: "encoder.int8.onnx", size: 652_282_294, sha: "d487c474a6de1a783c7198303088bcff0b200f31f953fdd5192fffd4a0ce0039" },
];
const LIBRARIES: [&str; 2] = ["onnxruntime.dll", "sherpa-onnx-c-api.dll"];
/// Written last; its text changes when the files do.
const DONE: &str = "ready-1";

pub fn total() -> u64 {
    FILES.iter().map(|f| f.size).sum()
}

/// Beside the clipboard and other data that are not settings.
pub fn dir() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Ultra Accessories").join("dictation")
}
pub fn ready(d: &Path) -> bool {
    d.join(DONE).exists()
}
/// The next `all` brings the library again; the model stays.
pub fn doubt(d: &Path) {
    let _ = fs::remove_file(d.join(DONE));
}
pub fn remove(d: &Path) -> std::io::Result<()> {
    match fs::remove_dir_all(d) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Fault {
    /// No connection, or it was lost; what is here already is kept.
    Net,
    Disk,
    /// The file on the server is not the one that was tried.
    Changed,
}

/// `get(url, from, sink)` downloads from a byte on. `tell` hears the bytes that are done and says whether to go on.
pub fn all(d: &Path, get: impl Fn(&str, u64, &mut dyn FnMut(&[u8]) -> bool) -> Result<(), String>, mut tell: impl FnMut(u64) -> bool) -> Result<bool, Fault> {
    let disk = |e: std::io::Error| {
        crate::log(&format!("dictation files: {e}"));
        Fault::Disk
    };
    fs::create_dir_all(d).map_err(disk)?;
    let mut before = 0;
    for f in &FILES {
        let (path, part) = (d.join(f.name), d.join(format!("{}.part", f.name)));
        if fs::metadata(&path).is_ok_and(|m| m.len() == f.size) {
            before += f.size;
            continue;
        }
        let mut have = fs::metadata(&part).map_or(0, |m| m.len());
        if have > f.size {
            fs::remove_file(&part).map_err(disk)?;
            have = 0;
        }
        // What is here from before counts from the beginning.
        if !tell(before + have) {
            return Ok(false);
        }
        if have < f.size {
            let mut out = OpenOptions::new().create(true).append(true).open(&part).map_err(disk)?;
            let url = if f.url.starts_with("https:") { f.url.into() } else { format!("{MODEL}{}", f.url) };
            let (mut wrong, mut go) = (None, true);
            let r = get(&url, have, &mut |b| {
                if have + b.len() as u64 > f.size {
                    wrong = Some(Fault::Changed);
                } else if let Err(e) = out.write_all(b) {
                    wrong = Some(disk(e));
                }
                have += b.len() as u64;
                go = tell(before + have.min(f.size));
                wrong.is_none() && go
            });
            if wrong == Some(Fault::Changed) {
                drop(out);
                let _ = fs::remove_file(&part);
            }
            if let Some(w) = wrong {
                return Err(w);
            }
            if !go {
                return Ok(false);
            }
            if let Err(e) = r {
                crate::log(&format!("download of {}: {e}", f.name));
                return Err(Fault::Net);
            }
            if have < f.size {
                return Err(Fault::Net);
            }
        }
        if hash(&part).map_err(disk)? != f.sha {
            crate::log(&format!("{} is not the file that was tried", f.name));
            let _ = fs::remove_file(&part);
            return Err(Fault::Changed);
        }
        if f.name == PACK {
            let z = fs::read(&part).map_err(disk)?;
            for l in LIBRARIES {
                let b = unpack(&z, &format!("sherpa_onnx/lib/{l}")).ok_or(Fault::Changed)?;
                fs::write(d.join(l), b).map_err(disk)?;
            }
            // Its size alone says next time that this step is done.
            File::create(&path).and_then(|n| n.set_len(f.size)).map_err(disk)?;
            fs::remove_file(&part).map_err(disk)?;
        } else {
            fs::rename(&part, &path).map_err(disk)?;
        }
        before += f.size;
        if !tell(before) {
            return Ok(false);
        }
    }
    fs::write(d.join(DONE), "").map_err(disk)?;
    let _ = fs::remove_file(d.join(PACK));
    Ok(true)
}

fn hash(p: &Path) -> std::io::Result<String> {
    let (mut f, mut h, mut b) = (File::open(p)?, Sha256::new(), vec![0u8; 1 << 20]);
    loop {
        match f.read(&mut b)? {
            0 => return Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect()),
            n => h.update(&b[..n]),
        }
    }
}

/// One file of a zip archive.
fn unpack(z: &[u8], name: &str) -> Option<Vec<u8>> {
    let n2 = |at: usize| Some(u16::from_le_bytes(z.get(at..at + 2)?.try_into().ok()?) as usize);
    let n4 = |at: usize| Some(u32::from_le_bytes(z.get(at..at + 4)?.try_into().ok()?) as usize);
    let end = (0..z.len().checked_sub(21)?).rev().take(66_000).find(|&i| z[i..].starts_with(b"PK\x05\x06"))?;
    let mut at = n4(end + 16)?;
    for _ in 0..n2(end + 10)? {
        if !z.get(at..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let (how, packed, size, len) = (n2(at + 10)?, n4(at + 20)?, n4(at + 24)?, n2(at + 28)?);
        if z.get(at + 46..at + 46 + len)? == name.as_bytes() {
            let local = n4(at + 42)?;
            let from = local + 30 + n2(local + 26)? + n2(local + 28)?;
            let data = z.get(from..from + packed)?;
            return match how {
                0 => Some(data.into()),
                8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, size).ok(),
                _ => None,
            };
        }
        at += 46 + len + n2(at + 30)? + n2(at + 32)?;
    }
    None
}

#[cfg(windows)]
pub fn get(url: &str, from: u64, sink: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), String> {
    use windows::{core::*, Win32::Networking::WinHttp::*};
    const AGAIN: u32 = 1;
    struct Handle(*mut core::ffi::c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
    let open = |h: *mut core::ffi::c_void| if h.is_null() { Err(Error::from_thread()) } else { Ok(Handle(h)) };
    let split = |u: &str| u.strip_prefix("https://").and_then(|u| u.split_once('/')).map(|(h, p)| (h.to_string(), format!("/{p}")));
    let mut to = split(url).ok_or("address")?;
    // Follows a redirection by itself, so that the range is asked for there too and never without encryption.
    let mut run = |to: &mut (String, String)| -> Result<u32> {
        unsafe {
            let s = open(WinHttpOpen(w!("UltraAccessories/1"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
            WinHttpSetTimeouts(s.0, 15_000, 15_000, 30_000, 30_000)?;
            let c = open(WinHttpConnect(s.0, &HSTRING::from(&to.0), 443, 0))?;
            let r = open(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(&to.1), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
            WinHttpSetOption(Some(r.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes()))?;
            let range: Vec<u16> = if from > 0 { format!("Range: bytes={from}-").encode_utf16().collect() } else { vec![] };
            WinHttpSendRequest(r.0, (!range.is_empty()).then_some(&range[..]), None, 0, 0, 0)?;
            WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
            let (mut code, mut n) = (0u32, 4u32);
            WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
            if matches!(code, 301 | 302 | 303 | 307 | 308) {
                let (mut b, mut n) = ([0u16; 8192], 16384u32);
                WinHttpQueryHeaders(r.0, WINHTTP_QUERY_LOCATION, None, Some(b.as_mut_ptr() as _), &mut n, std::ptr::null_mut())?;
                let l = String::from_utf16_lossy(&b[..n as usize / 2]);
                let next = if l.starts_with('/') && !l.starts_with("//") { Some((to.0.clone(), l)) } else { split(&l) };
                return Ok(match next {
                    Some(t) => {
                        *to = t;
                        AGAIN
                    }
                    None => code,
                });
            }
            // 206 is the rest of a file that was asked for.
            if code != if from > 0 { 206 } else { 200 } {
                return Ok(code);
            }
            let mut b = vec![0u8; 1 << 17];
            loop {
                let mut n = 0;
                WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
                if n == 0 || !sink(&b[..n as usize]) {
                    return Ok(0);
                }
            }
        }
    };
    for _ in 0..6 {
        match run(&mut to) {
            Ok(0) => return Ok(()),
            Ok(AGAIN) => {}
            Ok(code) => return Err(format!("answer {code}")),
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("too many redirections".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ultra-dictate-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn keeps_what_came_before_the_connection_was_lost() {
        let d = temp("lost");
        let some = |_: &str, from: u64, sink: &mut dyn FnMut(&[u8]) -> bool| {
            assert_eq!(from % 100, 0);
            sink(&[1; 100]);
            Err("lost".to_string())
        };
        assert_eq!(all(&d, some, |_| true), Err(Fault::Net));
        let mut seen = 0;
        assert_eq!(all(&d, some, |n| { seen = n; true }), Err(Fault::Net));
        assert_eq!(seen, 200);
        assert!(!ready(&d));
        remove(&d).unwrap();
        remove(&d).unwrap();
    }
    #[test]
    fn refuses_another_file() {
        let d = temp("other");
        let wrong = |_: &str, from: u64, sink: &mut dyn FnMut(&[u8]) -> bool| {
            for _ in 0..(FILES[0].size - from).div_ceil(1 << 20) + 1 {
                if !sink(&vec![0; 1 << 20]) {
                    break;
                }
            }
            Ok(())
        };
        assert_eq!(all(&d, wrong, |_| true), Err(Fault::Changed));
        assert!(!d.join("engine.zip.part").exists());
        remove(&d).unwrap();
    }
    #[test]
    fn stops_when_told() {
        let d = temp("stop");
        let slow = |_: &str, _: u64, sink: &mut dyn FnMut(&[u8]) -> bool| { sink(&[0; 10]); Ok(()) };
        assert_eq!(all(&d, slow, |_| false), Ok(false));
        remove(&d).unwrap();
    }
    /// With `ULTRA_WHEEL`, the real package.
    #[test]
    fn unpacks() {
        let Some(p) = std::env::var_os("ULTRA_WHEEL") else { return };
        let z = fs::read(p).unwrap();
        for l in LIBRARIES {
            assert!(unpack(&z, &format!("sherpa_onnx/lib/{l}")).unwrap().starts_with(b"MZ"));
        }
        assert!(unpack(&z, "nothing").is_none());
    }
}
