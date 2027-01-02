//! New versions of this program. `update.txt` of the newest release on GitHub says which one it is: its first line is
//! an Ed25519 signature of the rest, the rest is JSON (`Release`). It carries the SHA-256 of the exe, so nothing but
//! what the holder of the key has signed is ever started. Asking says nothing about the user or the computer.
//! The steps that need Windows are in `install.rs`.
use ring::{digest, signature};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

const FEED: &str = "https://github.com/ultralabss/accessories/releases/latest/download/update.txt";
const HOME: &str = "https://github.com/ultralabss/accessories/releases/download/";
const KEYS: &str = include_str!("../update.keys");
/// Signed in front of the text, so that a signature for something else never fits.
const LABEL: &[u8] = b"Ultra Accessories update\n";
const HERE: &str = env!("CARGO_PKG_VERSION");
const FILE: &str = "UltraAccessories.exe";
const NEWS: &str = "update.txt";
const NOTE: &str = "state.json";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
    /// What is new, a sentence each.
    #[serde(default)]
    pub sk: Vec<String>,
    #[serde(default)]
    pub en: Vec<String>,
}
/// What is remembered between two looks.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Note {
    /// Seconds since 1970 of the last answer.
    pub checked: u64,
    /// `net`, `disk`, `changed`, `busy` or `open`; empty while all is well.
    pub fault: String,
    /// A version that did not start; it is not offered again.
    pub failed: String,
    /// The version the user has been told about.
    pub told: String,
}
#[derive(Serialize)]
pub struct State {
    /// This build knows whose signature to trust.
    possible: bool,
    /// Something is being asked, downloaded or installed now.
    working: bool,
    /// The newer version, and how much of it is here.
    next: Option<Release>,
    done: u64,
    ready: bool,
    /// What this version brought, if it came as an update.
    here: Option<Release>,
    note: Note,
}

fn number(v: &str) -> Option<[u32; 3]> {
    let mut p = v.split('.').map(|n| n.bytes().all(|b| b.is_ascii_digit()).then(|| n.parse().ok()).flatten());
    let n = [p.next()??, p.next()??, p.next()??];
    p.next().is_none().then_some(n)
}
fn newer(a: &str, than: &str) -> bool {
    matches!((number(a), number(than)), (Some(a), Some(b)) if a > b)
}
fn bytes(hex: &str) -> Option<Vec<u8>> {
    let h = hex.trim().as_bytes();
    if h.len() % 2 != 0 {
        return None;
    }
    h.chunks(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect()
}
fn keys(text: &str) -> Vec<Vec<u8>> {
    text.lines().filter(|l| !l.starts_with('#')).filter_map(bytes).filter(|k| k.len() == 32).collect()
}
/// Those of this build. A test build takes one more, and its files from a folder.
fn trusted() -> Vec<Vec<u8>> {
    let mut k = keys(KEYS);
    if let Some(t) = testing("ULTRA_UPDATE_KEY") {
        k.extend(keys(&t));
    }
    k
}
fn testing(name: &str) -> Option<String> {
    if cfg!(debug_assertions) { std::env::var(name).ok() } else { None }
}

/// The release, if one of the keys has signed it and it makes sense.
fn open(text: &[u8], keys: &[Vec<u8>]) -> Option<Release> {
    let cut = text.iter().position(|b| *b == b'\n')?;
    let (sign, body) = (bytes(std::str::from_utf8(&text[..cut]).ok()?)?, &text[cut + 1..]);
    let signed = [LABEL, body].concat();
    if !keys.iter().any(|k| signature::UnparsedPublicKey::new(&signature::ED25519, k).verify(&signed, &sign).is_ok()) {
        return None;
    }
    let r: Release = serde_json::from_slice(body).ok()?;
    (number(&r.version).is_some() && r.url.starts_with(HOME) && !r.url.contains("..") && (1..1 << 29).contains(&r.size) && bytes(&r.sha256).is_some_and(|h| h.len() == 32)).then_some(r)
}
pub fn hash(p: &Path) -> std::io::Result<String> {
    let (mut f, mut h, mut b) = (File::open(p)?, digest::Context::new(&digest::SHA256), vec![0u8; 1 << 20]);
    loop {
        match f.read(&mut b)? {
            0 => return Ok(h.finish().as_ref().iter().map(|b| format!("{b:02x}")).collect()),
            n => h.update(&b[..n]),
        }
    }
}

pub fn dir() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Ultra Accessories").join("update")
}
pub fn note(d: &Path) -> Note {
    fs::read(d.join(NOTE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
/// Changes what is remembered. A failure to write only means asking again.
pub fn keep(d: &Path, f: impl FnOnce(&mut Note)) {
    let mut n = note(d);
    f(&mut n);
    let _ = fs::create_dir_all(d);
    let tmp = d.join("state.tmp");
    let _ = fs::write(&tmp, serde_json::to_vec(&n).unwrap_or_default()).and_then(|()| fs::rename(tmp, d.join(NOTE)));
}
fn part(d: &Path, r: &Release) -> PathBuf {
    d.join(format!("{}.part", r.sha256))
}
/// The newer version that is known here, and its file once it is whole.
fn known(d: &Path, keys: &[Vec<u8>], here: &str) -> Option<(Release, Option<PathBuf>)> {
    let r = open(&fs::read(d.join(NEWS)).ok()?, keys).filter(|r| newer(&r.version, here) && r.version != note(d).failed)?;
    let f = d.join(FILE);
    let whole = fs::metadata(&f).is_ok_and(|m| m.len() == r.size);
    Some((r, whole.then_some(f)))
}
/// What can be installed. Its content is checked right before that.
pub fn waiting() -> Option<(Release, PathBuf)> {
    known(&dir(), &trusted(), HERE).and_then(|(r, f)| Some((r, f?)))
}
pub fn possible() -> bool {
    !trusted().is_empty()
}
pub fn state(working: bool) -> State {
    let d = dir();
    let k = known(&d, &trusted(), HERE);
    let ready = k.as_ref().is_some_and(|k| k.1.is_some());
    let done = k.as_ref().map_or(0, |(r, _)| if ready { r.size } else { fs::metadata(part(&d, r)).map_or(0, |m| m.len().min(r.size)) });
    let here = fs::read(d.join(NEWS)).ok().and_then(|b| open(&b, &trusted())).filter(|r| r.version == HERE);
    State { possible: possible(), working, here, next: k.map(|k| k.0), done, ready, note: note(&d) }
}

/// Downloads from a byte on, until the sink says no.
type Get<'a> = &'a dyn Fn(&str, u64, &mut dyn FnMut(&[u8]) -> bool) -> Result<(), String>;

/// Asks for the newest version and brings it here. `go` says whether to carry on; what is here already stays.
/// `Err` is a word for `Note::fault`.
fn bring(d: &Path, keys: &[Vec<u8>], here: &str, get: Get, go: &dyn Fn() -> bool) -> Result<(), &'static str> {
    let disk = |_: std::io::Error| "disk";
    fs::create_dir_all(d).map_err(disk)?;
    let mut text = vec![];
    match get(FEED, 0, &mut |b| {
        text.extend_from_slice(b);
        text.len() < 1 << 16 && go()
    }) {
        // Nothing has been released yet.
        Err(e) if e == "answer 404" => return Ok(()),
        Err(_) => return Err("net"),
        Ok(()) if !go() => return Ok(()),
        Ok(()) => {}
    }
    let r = open(&text, keys).ok_or("changed")?;
    let file = d.join(FILE);
    // An older offer must not take the place of a newer one either.
    if known(d, keys, here).is_some_and(|(k, _)| newer(&k.version, &r.version)) {
        return Ok(());
    }
    let same = known(d, keys, here).is_some_and(|(k, f)| k.sha256 == r.sha256 && f.is_some());
    if same && hash(&file).is_ok_and(|h| h == r.sha256) {
        // Only the words may have changed.
        return fs::write(d.join(NEWS), &text).map_err(disk);
    }
    // Also parts of versions that are out of date.
    for f in fs::read_dir(d).map_err(disk)?.flatten().map(|f| f.path()) {
        if f == file || f.extension().is_some_and(|e| e == "part") && f != part(d, &r) {
            fs::remove_file(f).map_err(disk)?;
        }
    }
    if !newer(&r.version, here) || r.version == note(d).failed {
        return Ok(());
    }
    fs::write(d.join(NEWS), &text).map_err(disk)?;
    let p = part(d, &r);
    let mut have = fs::metadata(&p).map_or(0, |m| m.len());
    if have < r.size {
        let mut out = fs::OpenOptions::new().create(true).append(true).open(&p).map_err(disk)?;
        let mut full = false;
        let got = get(&r.url, have, &mut |b| {
            have += b.len() as u64;
            full = std::io::Write::write_all(&mut out, b).is_err();
            !full && have <= r.size && go()
        });
        if full {
            return Err("disk");
        }
        if !go() {
            return Ok(());
        }
        if got.is_err() || have < r.size {
            return Err("net");
        }
        out.sync_all().map_err(disk)?;
    }
    if have != r.size || hash(&p).map_err(disk)? != r.sha256 {
        let _ = fs::remove_file(&p);
        return Err("changed");
    }
    fs::rename(&p, &file).map_err(disk)
}

/// Asks once and remembers how it went.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn look(net: Get, go: &dyn Fn() -> bool) {
    let d = dir();
    let folder = testing("ULTRA_UPDATE_FROM");
    let get = |url: &str, from: u64, sink: &mut dyn FnMut(&[u8]) -> bool| match &folder {
        Some(f) => {
            let b = fs::read(Path::new(f).join(url.rsplit('/').next().unwrap_or_default())).map_err(|_| "answer 404")?;
            b[from as usize..].chunks(1 << 17).all(sink);
            Ok(())
        }
        None => net(url, from, sink),
    };
    let r = bring(&d, &trusted(), HERE, &get, go);
    if go() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs());
        keep(&d, |n| {
            n.fault = r.err().unwrap_or_default().into();
            if r.is_ok() {
                n.checked = now;
            }
        });
    }
}

/// Where the new version goes: in place of this one, so that everything that points to it still fits. Whoever keeps
/// every version in a folder of its own, `v52`, gets the next folder beside it.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn target(me: &Path, here: &str, next: &str) -> PathBuf {
    let major = |v: &str| number(v).map(|n| format!("v{}", n[0]));
    let own = me.parent().filter(|d| d.file_name().is_some_and(|n| Some(n.to_string_lossy().to_lowercase()) == major(here)));
    own.and_then(|d| Some(d.parent()?.join(major(next)?).join(me.file_name()?))).filter(|p| !p.exists()).unwrap_or_else(|| me.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use std::cell::{Cell, RefCell};

    fn pair(n: u8) -> (Ed25519KeyPair, Vec<Vec<u8>>) {
        let k = Ed25519KeyPair::from_seed_unchecked(&[n; 32]).unwrap();
        let p = vec![k.public_key().as_ref().to_vec()];
        (k, p)
    }
    fn hex(b: &[u8]) -> String {
        b.iter().map(|b| format!("{b:02x}")).collect()
    }
    fn feed(k: &Ed25519KeyPair, version: &str, exe: &[u8]) -> Vec<u8> {
        let r = Release { version: version.into(), url: format!("{HOME}v/{FILE}"), size: exe.len() as u64, sha256: hex(digest::digest(&digest::SHA256, exe).as_ref()), sk: vec![], en: vec![] };
        let body = serde_json::to_vec(&r).unwrap();
        [hex(k.sign(&[LABEL, &body].concat()).as_ref()).as_bytes(), b"\n", &body].concat()
    }

    #[test]
    fn versions() {
        assert!(newer("53.0.0", "52.9.9") && newer("52.0.10", "52.0.9") && newer("100.0.0", "99.0.0"));
        assert!(!newer("52.0.0", "52.0.0") && !newer("51.9.0", "52.0.0") && !newer("53", "52.0.0") && !newer("+53.0.0", "52.0.0") && !newer("53.0.0.1", "52.0.0"));
    }

    #[test]
    fn only_what_is_signed() {
        let ((k, p), (_, other)) = (pair(1), pair(2));
        let f = feed(&k, "53.0.0", b"new");
        assert_eq!(open(&f, &p).unwrap().version, "53.0.0");
        assert!(open(&f, &other).is_none() && open(&f, &[]).is_none() && open(b"", &p).is_none() && open(b"00\n{}", &p).is_none());
        for i in 0..f.len() {
            let mut g = f.clone();
            g[i] ^= 1;
            assert!(open(&g, &p).is_none(), "byte {i}");
        }
        // Signed, but from elsewhere.
        let body = String::from_utf8(f.split(|b| *b == b'\n').nth(1).unwrap().to_vec()).unwrap().replace("ultralabss", "someone");
        let g = format!("{}\n{body}", hex(k.sign(&[LABEL, body.as_bytes()].concat()).as_ref()));
        assert!(open(g.as_bytes(), &p).is_none());
        // Signed without the label.
        let body = &f[f.iter().position(|b| *b == b'\n').unwrap() + 1..];
        assert!(open(&[hex(k.sign(body).as_ref()).as_bytes(), b"\n", body].concat(), &p).is_none());
    }

    #[test]
    fn brings_and_resumes() {
        let d = std::env::temp_dir().join(format!("ultra-update-{}", std::process::id()));
        let (k, p) = pair(3);
        let exe: Vec<u8> = (0..300_000u32).map(|n| (n % 251) as u8).collect();
        let news = RefCell::new(Some(feed(&k, "53.0.0", &exe)));
        let (served, cut, asked) = (RefCell::new(exe.clone()), Cell::new(100_000), RefCell::new(vec![]));
        let get = |url: &str, from: u64, sink: &mut dyn FnMut(&[u8]) -> bool| {
            if url == FEED {
                return news.borrow().as_ref().map(|n| { sink(n); }).ok_or("answer 404".to_string());
            }
            asked.borrow_mut().push(from);
            let s = served.borrow();
            s[from as usize..].chunks(50_000).take(cut.get() / 50_000).all(sink);
            Ok(())
        };
        let run = |here: &str| bring(&d, &p, here, &get, &|| true);

        assert_eq!(run("52.0.0"), Err("net"));
        assert!(matches!(known(&d, &p, "52.0.0"), Some((_, None))));
        cut.set(1 << 30);
        assert_eq!(run("52.0.0"), Ok(()));
        assert_eq!(*asked.borrow(), [0, 100_000]);
        let f = known(&d, &p, "52.0.0").unwrap().1.unwrap();
        assert_eq!(fs::read(&f).unwrap(), exe);
        // Nothing is downloaded twice, unless the file is damaged.
        run("52.0.0").unwrap();
        assert_eq!(asked.borrow().len(), 2);
        let mut bad = exe.clone();
        bad[9] ^= 1;
        fs::write(&f, &bad).unwrap();
        run("52.0.0").unwrap();
        assert_eq!((asked.borrow().len(), fs::read(&f).unwrap() == exe), (3, true));

        // Another file than the signed one is thrown away, a longer one too.
        *news.borrow_mut() = Some(feed(&k, "54.0.0", &exe[1..]));
        for wrong in [bad[1..].to_vec(), exe.clone()] {
            *served.borrow_mut() = wrong;
            assert_eq!(run("52.0.0"), Err("changed"));
            assert!(matches!(known(&d, &p, "52.0.0"), Some((_, None))));
        }
        // An older feed does not take back a newer offer.
        *news.borrow_mut() = Some(feed(&k, "53.0.0", &exe));
        run("52.0.0").unwrap();
        assert_eq!(known(&d, &p, "52.0.0").unwrap().0.version, "54.0.0");
        // Once it is installed nothing is offered, and what is left goes away.
        *news.borrow_mut() = Some(feed(&k, "54.0.0", &exe[1..]));
        fs::write(&f, "x").unwrap();
        run("54.0.0").unwrap();
        assert!(known(&d, &p, "54.0.0").is_none() && !f.exists());
        // What did not start is not offered again.
        keep(&d, |n| n.failed = "54.0.0".into());
        assert!(known(&d, &p, "52.0.0").is_none());
        *news.borrow_mut() = None;
        assert_eq!(run("52.0.0"), Ok(()));
        *news.borrow_mut() = Some(b"<html>".to_vec());
        assert_eq!(run("52.0.0"), Err("changed"));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn place_of_the_new_one() {
        let d = std::env::temp_dir().join(format!("ultra-place-{}", std::process::id()));
        let at = |s: &str| d.join(s).join("U.exe");
        assert_eq!(target(&at("V52"), "52.0.0", "53.0.0"), at("v53"));
        assert_eq!(target(&at("v51"), "52.0.0", "53.0.0"), at("v51"));
        assert_eq!(target(&at("tools"), "52.0.0", "53.0.0"), at("tools"));
        assert_eq!(target(&at("v52"), "52.0.0", "52.1.0"), at("v52"));
        fs::create_dir_all(d.join("v53")).unwrap();
        fs::write(at("v53"), "").unwrap();
        assert_eq!(target(&at("v52"), "52.0.0", "53.0.0"), at("v52"));
        fs::remove_dir_all(&d).unwrap();
    }
}
