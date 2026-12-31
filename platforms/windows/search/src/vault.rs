//! The clipboard's history on the disk. Everything is encrypted with AES-256-GCM under a random
//! key, which Windows keeps for the signed-in account (DPAPI): another account, or the disk in
//! another computer, cannot read it.
//!
//! `history` holds records one after another: length, nonce, tag, ciphertext. A deleted one is
//! overwritten with zeros in its place. Large contents lie in files of their own.
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions},
    io::{Error, Read, Result, Seek, SeekFrom, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};
use windows::Win32::{
    Foundation::{LocalFree, HLOCAL, NTSTATUS},
    Security::Cryptography::*,
};

/// What fits beside its description in `history`.
pub const SMALL: usize = 4096;
/// Large things are not kept once the disk has less than this left.
const SPARE: u64 = 1 << 30;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Text,
    Picture,
    Files,
}
/// One copied thing as the list needs it.
#[derive(Clone, PartialEq, Debug)]
pub struct Entry {
    /// Milliseconds since 1970 when it was first copied, never the same twice.
    pub id: u64,
    /// The same for the last time.
    pub time: u64,
    pub kind: Kind,
    pub format: u32,
    pub hash: [u8; 16],
    /// First line, or the first file's name.
    pub first: String,
    /// What is searched, folded.
    pub hay: String,
    /// Letters, files, or width and height.
    pub n: (u32, u32),
    /// The content as the clipboard had it, or nothing if it lies in a file.
    pub data: Option<std::sync::Arc<Vec<u8>>>,
}

fn check(s: NTSTATUS) -> Result<()> {
    s.ok().map_err(|e| Error::other(e.to_string()))
}
fn random<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0; N];
    check(unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) })?;
    Ok(b)
}
pub fn hash(format: u32, data: &[u8]) -> [u8; 16] {
    let mut h = [0u8; 32];
    let mut out = [0u8; 16];
    // Hashed twice, so that the format need not be copied in front of a large picture.
    unsafe {
        let _ = BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut h);
        let mut again = h.to_vec();
        again.extend(format.to_le_bytes());
        let _ = BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, &again, &mut h);
    }
    out.copy_from_slice(&h[..16]);
    out
}
/// Hands the key to Windows to lock or unlock for this account.
fn dpapi(b: &[u8], lock: bool) -> Result<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if lock { CryptProtectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) } else { CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) }.map_err(|e| Error::other(e.to_string()))?;
        let v = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(to.pbData as _)));
        Ok(v)
    }
}

/// The unlocked key. Reads contents from any thread.
#[derive(Clone)]
pub struct Key {
    dir: PathBuf,
    key: [u8; 32],
}
impl Key {
    fn crypt(&self, nonce: &[u8; 12], tag: &mut [u8; 16], from: &[u8], lock: bool) -> Result<Vec<u8>> {
        let mut h = BCRYPT_KEY_HANDLE::default();
        let mut out = vec![0u8; from.len()];
        let mut n = 0;
        let mut info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO { cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32, dwInfoVersion: 1, pbNonce: nonce.as_ptr() as _, cbNonce: 12, pbTag: tag.as_mut_ptr(), cbTag: 16, ..Default::default() };
        unsafe {
            check(BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut h, None, &self.key, 0))?;
            let p = Some(&mut info as *mut _ as *const _);
            let r = if lock { BCryptEncrypt(h, Some(from), p, None, Some(&mut out), &mut n, BCRYPT_FLAGS(0)) } else { BCryptDecrypt(h, Some(from), p, None, Some(&mut out), &mut n, BCRYPT_FLAGS(0)) };
            let _ = BCryptDestroyKey(h);
            check(r)?;
        }
        Ok(out)
    }
    pub fn lock(&self, b: &[u8]) -> Result<Vec<u8>> {
        let (nonce, mut tag) = (random::<12>()?, [0; 16]);
        let c = self.crypt(&nonce, &mut tag, b, true)?;
        Ok([&nonce[..], &tag, &c].concat())
    }
    pub fn unlock(&self, b: &[u8]) -> Result<Vec<u8>> {
        if b.len() < 28 {
            return Err(Error::other("too short"));
        }
        let mut tag = b[12..28].try_into().unwrap();
        self.crypt(b[..12].try_into().unwrap(), &mut tag, &b[28..], false)
    }
    fn file(&self, id: u64, what: &str) -> PathBuf {
        self.dir.join(format!("{id}.{what}"))
    }
    fn read(&self, id: u64, what: &str) -> Result<Vec<u8>> {
        miniz_oxide::inflate::decompress_to_vec(&self.unlock(&fs::read(self.file(id, what))?)?).map_err(|e| Error::other(e.to_string()))
    }
    pub fn data(&self, id: u64) -> Result<Vec<u8>> {
        self.read(id, "data")
    }
    /// The small picture of a picture.
    pub fn thumb(&self, id: u64) -> Result<(u32, u32, Vec<u8>)> {
        let mut b = self.read(id, "thumb")?;
        let n = |at: usize| b.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
        let (Some(w), Some(h)) = (n(0), n(4)) else { return Err(Error::other("too short")) };
        b.drain(..8);
        if b.len() as u64 != w as u64 * h as u64 * 4 {
            return Err(Error::other("wrong size"));
        }
        Ok((w, h, b))
    }
    /// Written under another name first, so that a half of it never counts.
    fn write(&self, id: u64, what: &str, b: &[u8]) -> Result<u64> {
        let b = self.lock(&miniz_oxide::deflate::compress_to_vec(b, 1))?;
        let tmp = self.file(id, "new");
        fs::write(&tmp, &b).and_then(|_| fs::rename(&tmp, self.file(id, what))).inspect_err(|_| drop(fs::remove_file(&tmp)))?;
        Ok(b.len() as u64)
    }
}

pub struct Vault {
    pub key: Key,
    log: File,
    end: u64,
    /// Where the records of each thing are.
    at: HashMap<u64, Vec<(u64, u32)>>,
    files: HashMap<u64, u64>,
}

const ADD: u8 = 1;
const TIME: u8 = 2;

fn pack(e: &Entry) -> Vec<u8> {
    let mut b = vec![ADD];
    b.extend(e.id.to_le_bytes());
    b.extend(e.time.to_le_bytes());
    b.push(e.kind as u8);
    b.extend(e.format.to_le_bytes());
    b.extend(e.hash);
    b.extend(e.n.0.to_le_bytes());
    b.extend(e.n.1.to_le_bytes());
    for s in [e.first.as_bytes(), e.hay.as_bytes()] {
        b.extend((s.len() as u32).to_le_bytes());
        b.extend(s);
    }
    if let Some(d) = &e.data {
        b.extend(d.iter());
    }
    b
}
fn unpack(b: &[u8]) -> Option<Entry> {
    let mut b = b;
    let mut take = |n: usize| {
        let (a, rest) = b.split_at_checked(n)?;
        b = rest;
        Some(a)
    };
    take(1)?;
    let id = u64::from_le_bytes(take(8)?.try_into().ok()?);
    let time = u64::from_le_bytes(take(8)?.try_into().ok()?);
    let kind = match take(1)?[0] {
        0 => Kind::Text,
        1 => Kind::Picture,
        _ => Kind::Files,
    };
    let format = u32::from_le_bytes(take(4)?.try_into().ok()?);
    let hash = take(16)?.try_into().ok()?;
    let n = (u32::from_le_bytes(take(4)?.try_into().ok()?), u32::from_le_bytes(take(4)?.try_into().ok()?));
    let k = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
    let first = String::from_utf8(take(k)?.into()).ok()?;
    let k = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
    let hay = String::from_utf8(take(k)?.into()).ok()?;
    Some(Entry { id, time, kind, format, hash, first, hay, n, data: (!b.is_empty()).then(|| b.to_vec().into()) })
}

/// The key kept in this folder, or a new one.
pub fn unlocked(dir: &Path) -> Result<Key> {
    let file = dir.join("key");
    let key = match fs::read(&file) {
        // Told apart from a file that is only busy.
        Ok(b) => dpapi(&b, false).ok().and_then(|k| k.try_into().ok()).ok_or(Error::from(std::io::ErrorKind::InvalidData))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let k = random::<32>()?;
            let tmp = dir.join("key.new");
            fs::write(&tmp, dpapi(&k, true)?)?;
            fs::rename(tmp, file)?;
            k
        }
        Err(e) => return Err(e),
    };
    Ok(Key { dir: dir.into(), key })
}

impl Vault {
    /// Opens it, or makes a new one, and returns what is in it from the newest.
    pub fn open(dir: &Path) -> Result<(Vault, Vec<Entry>)> {
        fs::create_dir_all(dir)?;
        let key = unlocked(dir)?;
        // Only one program may write.
        let open = |p: &Path| OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(1).open(p);
        let path = dir.join("history");
        let mut log = open(&path)?;
        let mut all = vec![];
        log.read_to_end(&mut all)?;
        let (mut list, mut times, mut at): (Vec<Entry>, HashMap<u64, u64>, HashMap<u64, Vec<(u64, u32)>>) = Default::default();
        let (mut end, mut waste) = (0usize, 0);
        while let Some(h) = all.get(end..end + 4) {
            let n = u32::from_le_bytes(h.try_into().unwrap()) as usize;
            // Cut off while it was being written.
            let Some(b) = all.get(end + 4..end + 4 + n) else { break };
            let place = (end as u64, n as u32);
            end += 4 + n;
            // Zeros take no time to recognise.
            let plain = if b.iter().take(28).all(|b| *b == 0) { None } else { key.unlock(b).ok() };
            match plain.as_deref() {
                Some([ADD, ..]) => {
                    if let Some(e) = unpack(plain.as_deref().unwrap()) {
                        at.entry(e.id).or_default().push(place);
                        list.push(e);
                    }
                }
                Some([TIME, rest @ ..]) if rest.len() == 16 => {
                    let n = |at: usize| u64::from_le_bytes(rest[at..at + 8].try_into().unwrap());
                    times.insert(n(0), n(8));
                    at.entry(n(0)).or_default().push(place);
                    waste += 1;
                }
                _ => waste += 1,
            }
        }
        for e in &mut list {
            e.time = times.get(&e.id).copied().unwrap_or(e.time);
        }
        list.sort_by_key(|e| std::cmp::Reverse(e.time));
        // Files without a record, and records without their file.
        let known: HashSet<u64> = list.iter().map(|e| e.id).collect();
        let mut files: HashMap<u64, u64> = HashMap::new();
        let mut whole = HashSet::new();
        for f in fs::read_dir(dir)?.flatten() {
            let name = f.file_name().to_string_lossy().to_string();
            let Some((Ok(id), what)) = name.split_once('.').map(|(a, b)| (a.parse::<u64>(), b)) else { continue };
            if !known.contains(&id) || what == "new" {
                let _ = fs::remove_file(f.path());
                continue;
            }
            *files.entry(id).or_default() += f.metadata().map_or(0, |m| m.len());
            if what == "data" {
                whole.insert(id);
            }
        }
        list.retain(|e| e.data.is_some() || whole.contains(&e.id));
        let mut v = Vault { key, log, end: end as u64, at, files };
        v.log.set_len(v.end)?;
        if waste > 500 && waste > list.len() {
            v.tidy(&path, &list, open)?;
        }
        Ok((v, list))
    }
    /// Writes `history` anew without what is gone.
    fn tidy(&mut self, path: &Path, list: &[Entry], open: impl Fn(&Path) -> Result<File>) -> Result<()> {
        let tmp = path.with_extension("new");
        let _ = fs::remove_file(&tmp);
        let mut n = Vault { key: self.key.clone(), log: open(&tmp)?, end: 0, at: HashMap::new(), files: std::mem::take(&mut self.files) };
        for e in list.iter().rev() {
            n.append(e.id, &pack(e))?;
        }
        n.log.sync_all()?;
        // Neither may be open while one takes the other's place.
        let nul = File::open("NUL")?;
        drop(std::mem::replace(&mut n.log, nul.try_clone()?));
        drop(std::mem::replace(&mut self.log, nul));
        fs::rename(&tmp, path)?;
        n.log = open(path)?;
        *self = n;
        Ok(())
    }
    fn append(&mut self, id: u64, plain: &[u8]) -> Result<()> {
        let b = self.key.lock(plain)?;
        let r = [&(b.len() as u32).to_le_bytes()[..], &b].concat();
        self.log.seek(SeekFrom::Start(self.end))?;
        if let Err(e) = self.log.write_all(&r) {
            let _ = self.log.set_len(self.end);
            return Err(e);
        }
        self.at.entry(id).or_default().push((self.end, b.len() as u32));
        self.end += r.len() as u64;
        Ok(())
    }
    /// `e.data` is the whole content; `thumb` a small picture of it. True if it now lies in a file.
    pub fn add(&mut self, e: &Entry, thumb: Option<(u32, u32, Vec<u8>)>) -> Result<bool> {
        let data = e.data.as_ref().ok_or(Error::other("nothing"))?;
        let large = data.len() > SMALL;
        if large {
            if free(&self.key.dir).is_some_and(|f| f < SPARE + data.len() as u64) {
                return Err(Error::other("the disk is almost full"));
            }
            let mut n = self.key.write(e.id, "data", data)?;
            if let Some((w, h, px)) = thumb {
                n += self.key.write(e.id, "thumb", &[&w.to_le_bytes()[..], &h.to_le_bytes(), &px].concat())?;
            }
            self.files.insert(e.id, n);
        }
        let r = if large { self.append(e.id, &pack(&Entry { data: None, ..e.clone() })) } else { self.append(e.id, &pack(e)) };
        if r.is_err() {
            self.forget_files(e.id);
        }
        r.map(|_| large)
    }
    pub fn touch(&mut self, id: u64, time: u64) -> Result<()> {
        // Nothing to move up if it could not be stored.
        if !self.at.contains_key(&id) {
            return Ok(());
        }
        self.append(id, &[&[TIME][..], &id.to_le_bytes(), &time.to_le_bytes()].concat())
    }
    fn forget_files(&mut self, id: u64) {
        if self.files.remove(&id).is_some() {
            for w in ["data", "thumb"] {
                let _ = fs::remove_file(self.key.file(id, w));
            }
        }
    }
    pub fn remove(&mut self, id: u64) -> Result<()> {
        self.forget_files(id);
        for (at, n) in self.at.remove(&id).unwrap_or_default() {
            self.log.seek(SeekFrom::Start(at + 4))?;
            self.log.write_all(&vec![0; n as usize])?;
        }
        Ok(())
    }
    pub fn size(&self) -> u64 {
        self.end + self.files.values().sum::<u64>()
    }
}
/// Deletes everything, the key first: whatever survives on the disk cannot be read any more.
pub fn erase(dir: &Path) -> Result<()> {
    for d in [dir.to_path_buf(), dir.with_extension("unreadable")] {
        let _ = fs::remove_file(d.join("key"));
        match fs::remove_dir_all(&d) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}
fn free(dir: &Path) -> Option<u64> {
    let mut n = 0;
    unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(&windows::core::HSTRING::from(dir.as_os_str()), Some(&mut n), None, None) }.ok()?;
    Some(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u64, data: &[u8]) -> Entry {
        Entry { id, time: id, kind: Kind::Text, format: 13, hash: hash(13, data), first: format!("prvý {id}"), hay: "prvy".into(), n: (3, 4), data: Some(data.to_vec().into()) }
    }
    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ultra-vault-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }
    fn ids(l: &[Entry]) -> Vec<u64> {
        l.iter().map(|e| e.id).collect()
    }

    #[test]
    fn survives_and_forgets() {
        let d = dir("a");
        let big = b"tajne heslo ".repeat(1000);
        let (mut v, l) = Vault::open(&d).unwrap();
        assert!(l.is_empty());
        assert!(!v.add(&entry(1, b"tajne heslo"), None).unwrap());
        assert!(v.add(&entry(2, &big), Some((1, 1, vec![1, 2, 3, 4]))).unwrap());
        v.add(&entry(3, b"x"), None).unwrap();
        v.touch(1, 9).unwrap();
        // Nobody else may write meanwhile.
        assert!(Vault::open(&d).is_err());
        drop(v);
        for f in fs::read_dir(&d).unwrap().flatten() {
            let b = fs::read(f.path()).unwrap();
            assert!(!b.windows(5).any(|w| w == b"tajne"), "{:?}", f.path());
        }
        let (mut v, l) = Vault::open(&d).unwrap();
        assert_eq!(ids(&l), [1, 3, 2]);
        assert_eq!((l[0].first.as_str(), l[0].data.as_ref().unwrap().as_slice(), &l[2].data), ("prvý 1", &b"tajne heslo"[..], &None));
        assert_eq!((v.key.data(2).unwrap(), v.key.thumb(2).unwrap()), (big, (1, 1, vec![1, 2, 3, 4])));
        let before = v.end;
        v.remove(1).unwrap();
        v.remove(2).unwrap();
        assert_eq!((v.end, v.size(), v.key.data(2).is_err()), (before, before, true));
        drop(v);
        // The last record is only half written.
        let p = d.join("history");
        let b = fs::read(&p).unwrap();
        fs::write(&p, [&b[..], &[200, 0, 0, 0, 1, 2]].concat()).unwrap();
        fs::write(d.join("77.data"), "left over").unwrap();
        let (mut v, l) = Vault::open(&d).unwrap();
        assert_eq!((ids(&l), d.join("77.data").exists()), (vec![3], false));
        v.add(&entry(4, b"y"), None).unwrap();
        drop(v);
        assert_eq!(ids(&Vault::open(&d).unwrap().1), [4, 3]);
        erase(&d).unwrap();
        assert!(!d.exists());
        erase(&d).unwrap();
    }

    #[test]
    fn many_open_quickly_and_waste_goes() {
        let d = dir("b");
        let (mut v, _) = Vault::open(&d).unwrap();
        for i in 1..=20_000u64 {
            v.add(&entry(i, format!("skopírovaná vec číslo {i}").as_bytes()), None).unwrap();
        }
        drop(v);
        let t = std::time::Instant::now();
        let (mut v, l) = Vault::open(&d).unwrap();
        println!("20000 opened in {} ms", t.elapsed().as_millis());
        assert_eq!((l.len(), l[0].id), (20_000, 20_000));
        let before = v.end;
        for i in 11..=20_000 {
            v.remove(i).unwrap();
        }
        v.touch(5, 99_999).unwrap();
        drop(v);
        let (mut v, l) = Vault::open(&d).unwrap();
        assert_eq!((ids(&l), v.end < before / 100), (vec![5, 10, 9, 8, 7, 6, 4, 3, 2, 1], true));
        v.add(&entry(100_000, b"z"), None).unwrap();
        v.remove(10).unwrap();
        drop(v);
        assert_eq!(ids(&Vault::open(&d).unwrap().1), [100_000, 5, 9, 8, 7, 6, 4, 3, 2, 1]);
        erase(&d).unwrap();
    }

    #[test]
    fn a_foreign_key_does_not_open() {
        let d = dir("c");
        drop(Vault::open(&d).unwrap());
        fs::write(d.join("key"), "nonsense").unwrap();
        assert_eq!(Vault::open(&d).err().map(|e| e.kind()), Some(std::io::ErrorKind::InvalidData));
        erase(&d).unwrap();
    }
}
