//! Looking into archives and taking things out.
use crate::{
    name::{self, clean, Kind, Pack, Set},
    out::{mark, Input, Meter, Out, Saved, Tell},
    span::{self, Span},
    sys, Res, Why,
};
use serde::Serialize;
use std::{
    borrow::Cow,
    io::{self, BufReader, Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Arc,
    },
};

/// One thing in an archive.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Entry {
    /// Clean, with `/` between folders.
    pub n: String,
    pub d: bool,
    pub s: u64,
    /// Milliseconds since 1970, 0 when it is not known.
    pub m: i64,
}
#[derive(Serialize, Clone, Debug, Default)]
pub struct Contents {
    pub entries: Vec<Entry>,
    /// Bytes of all files; 0 when a list of sizes is missing.
    pub size: u64,
    /// Bytes of the archive with all its parts.
    pub packed: u64,
    /// Taking files out needs a password.
    pub locked: bool,
    pub files: Vec<PathBuf>,
    /// There is more than the list shows.
    pub more: bool,
}
/// The page need not show more than so many.
const LIST: usize = 100_000;

type Zip = zip::ZipArchive<BufReader<Span>>;

fn zip_why(e: zip::result::ZipError) -> Why {
    use zip::result::ZipError::*;
    match e {
        Io(e) => e.into(),
        InvalidPassword => Why::Wrong,
        UnsupportedArchive(t) if t.to_lowercase().contains("password") => Why::Password,
        UnsupportedArchive(_) | CompressionMethodNotSupported(_) => Why::Unknown,
        _ => Why::Damaged,
    }
}
fn seven_why(e: sevenz_rust2::Error) -> Why {
    use sevenz_rust2::Error::*;
    match e {
        Io(e, _) | FileOpen(e, _) => e.into(),
        PasswordRequired => Why::Password,
        MaybeBadPassword(_) => Why::Wrong,
        UnsupportedVersion { .. } | ExternalUnsupported | UnsupportedCompressionMethod(_) | Unsupported(_) | MaxMemLimited { .. } => Why::Unknown,
        _ => Why::Damaged,
    }
}
/// The name of part `i`, counted from 0, as the first one is named.
fn rar_part(files: &[PathBuf], i: usize) -> Why {
    let p = files.first().and_then(|f| match rars::volume_name::parse(f)?.naming {
        rars::volume_name::VolumeNaming::Part => rars::volume_name::part_style(f, i, rars::volume_name::part_width(f)?),
        _ => rars::volume_name::old_style(f, i),
    });
    Why::Missing(p.and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or_default())
}
fn rar_why(e: rars::Error, files: &[PathBuf]) -> Why {
    use rars::ErrorKind::*;
    if let rars::Error::InVolume { index, source } = &e {
        if matches!(**source, rars::Error::MissingVolume) {
            return rar_part(files, *index);
        }
    }
    if matches!(e.root_cause(), rars::Error::MissingVolume) {
        return Why::Missing(String::new());
    }
    match e.kind() {
        PasswordRequired => Why::Password,
        BadPassword => Why::Wrong,
        UnsupportedFormat | UnsupportedFeature | ResourceLimit => Why::Unknown,
        Cancelled => Why::Stopped,
        _ => Why::Damaged,
    }
}

fn open_zip(set: &Set) -> Res<Zip> {
    let s = if set.split_zip { span::split_zip(&set.files)? } else { Span::open(&set.files)? };
    zip::ZipArchive::new(BufReader::with_capacity(64 << 10, s)).map_err(zip_why)
}
/// Without the flag for UTF-8 a name may be in anything; UTF-8 is hardly ever met by chance.
fn zip_name(raw: &[u8], told: Option<Cow<str>>) -> String {
    match std::str::from_utf8(raw) {
        Ok(s) => s.into(),
        Err(_) => sys::dos(raw).or(told.map(Cow::into_owned)).unwrap_or_else(|| String::from_utf8_lossy(raw).into()),
    }
}
fn zip_time<R: Read>(f: &zip::read::ZipFile<R>) -> Option<i64> {
    use zip::extra_fields::ExtraField::*;
    let own = f.extra_data_fields().find_map(|x| match x {
        Ntfs(t) => Some((t.mtime() / 10_000) as i64 - sys::EPOCH),
        ExtendedTimestamp(t) => t.mod_time().map(|t| t as i32 as i64 * 1000),
        _ => None,
    });
    own.or_else(|| f.last_modified().and_then(|t| sys::from_dos(t.datepart(), t.timepart())))
}
fn seven(set: &Set, password: &str) -> Res<sevenz_rust2::ArchiveReader<BufReader<Span>>> {
    let mut r = sevenz_rust2::ArchiveReader::new(BufReader::with_capacity(64 << 10, Span::open(&set.files)?), password.into()).map_err(seven_why)?;
    r.set_thread_count(std::thread::available_parallelism().map_or(1, |n| n.get().min(8)) as u32);
    Ok(r)
}
fn seven_time(e: &sevenz_rust2::ArchiveEntry) -> Option<i64> {
    e.has_last_modified_date.then(|| (u64::from(e.last_modified_date) / 10_000) as i64 - sys::EPOCH)
}
fn rar(set: &Set, password: &str) -> Res<Vec<rars::Archive>> {
    let o = rars::ArchiveReadOptions::with_optional_password((!password.is_empty()).then_some(password.as_bytes()));
    // Told apart from one that is damaged.
    set.files.iter().try_for_each(|f| span::open(f).map(drop))?;
    set.files.iter().map(|f| rars::ArchiveReader::read_path_with_options(f, o).map_err(|e| rar_why(e, &set.files))).collect()
}
fn rar_name(raw: &[u8], unicode: bool, how: Option<rars::filename::LegacyNameEncoding>) -> String {
    rars::filename::decoded_name(raw, unicode, how).map_or_else(|_| String::from_utf8_lossy(raw).into(), |n| String::from_utf8_lossy(&n).into_owned())
}
fn rar_time(t: Option<rars::Timestamp>) -> Option<i64> {
    let t = std::time::SystemTime::try_from(t?).ok()?;
    Some(t.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64)
}
/// What lies under a packing, read from the beginning.
fn unpacked<'a>(p: Pack, r: impl Read + 'a) -> io::Result<Box<dyn Read + 'a>> {
    let r = BufReader::with_capacity(64 << 10, r);
    Ok(match p {
        Pack::None => Box::new(r),
        Pack::Gz => Box::new(flate2::bufread::MultiGzDecoder::new(r)),
        Pack::Bz => Box::new(bzip2::bufread::MultiBzDecoder::new(r)),
        Pack::Xz => Box::new(lzma_rust2::XzReader::new(r, true)),
        Pack::Zst => {
            let mut d = zstd::stream::read::Decoder::with_buffer(r)?;
            // Archives made with `--long`
            d.window_log_max(31)?;
            Box::new(d)
        }
    })
}

/// What is in an archive.
pub fn list(set: &Set, password: &str) -> Res<Contents> {
    let mut c = Contents { files: set.files.clone(), ..Default::default() };
    c.packed = set.files.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
    let add = |c: &mut Contents, n: &str, d: bool, s: u64, m: Option<i64>| {
        if let Some(n) = clean(n) {
            c.size = c.size.saturating_add(if d { 0 } else { s });
            if c.entries.len() < LIST { c.entries.push(Entry { n, d, s: if d { 0 } else { s }, m: m.unwrap_or(0).max(0) }) } else { c.more = true }
        }
    };
    match set.kind {
        Kind::Zip => {
            let mut z = open_zip(set)?;
            for i in 0..z.len() {
                let f = z.by_index_raw(i).map_err(zip_why)?;
                c.locked |= f.encrypted();
                add(&mut c, &zip_name(f.name_raw(), f.name().ok()), f.is_dir(), f.size(), zip_time(&f));
            }
        }
        Kind::Seven => {
            let r = seven(set, password)?;
            let a = r.archive();
            for (i, e) in a.files.iter().enumerate().filter(|e| !e.1.is_anti_item) {
                c.locked |= a.is_file_encrypted(i);
                add(&mut c, &e.name, e.is_directory, e.size, seven_time(e));
            }
        }
        Kind::Rar => {
            let a = rar(set, password)?;
            let how = rars::detect_volume_legacy_name_encoding(&a);
            for m in rars::volume_members(&a).map_err(|e| rar_why(e, &set.files))? {
                c.locked |= m.meta.is_encrypted;
                add(&mut c, &rar_name(&m.meta.name, m.name_is_unicode(), how), m.meta.is_directory, m.meta.unpacked_size, rar_time(m.meta.modification_time()));
            }
        }
        Kind::Tar(p) => {
            let mut t = tar::Archive::new(unpacked(p, Span::open(&set.files)?)?);
            for e in t.entries()? {
                let e = e?;
                let (h, k) = (e.header(), e.header().entry_type());
                if k.is_dir() || k.is_file() || k.is_contiguous() || k.is_gnu_sparse() {
                    let time = h.mtime().ok().map(|t| t as i64 * 1000);
                    add(&mut c, &String::from_utf8_lossy(&e.path_bytes()), k.is_dir(), e.size(), time);
                }
            }
        }
        Kind::One(p) => {
            // Whether it can be read at all
            unpacked(p, Span::open(&set.files)?)?.read_exact(&mut [0]).or_else(|e| if e.kind() == io::ErrorKind::UnexpectedEof { Ok(()) } else { Err(e) })?;
            add(&mut c, &set.stem, false, 0, None);
        }
    }
    Ok(c)
}

fn save(r: &mut (impl Read + ?Sized), w: &mut Saved) -> io::Result<()> {
    let mut b = vec![0; 128 << 10];
    loop {
        match r.read(&mut b)? {
            0 => return Ok(()),
            n => w.write_all(&b[..n])?,
        }
    }
}
/// Writes the wanted things of an archive below the folder of `out`.
fn extract(set: &Set, password: &str, out: &mut Out) -> Res<()> {
    let meter = out.meter.clone();
    let no_password = password.is_empty();
    match set.kind {
        Kind::Zip => {
            let mut z = open_zip(set)?;
            let (mut need, mut todo) = (0u64, vec![]);
            for i in 0..z.len() {
                let f = z.by_index_raw(i).map_err(zip_why)?;
                let Some(n) = clean(&zip_name(f.name_raw(), f.name().ok())).filter(|n| out.wants(n)) else { continue };
                if f.is_symlink() {
                    continue;
                }
                if f.encrypted() && no_password {
                    return Err(Why::Password);
                }
                need = need.saturating_add(f.size());
                todo.push((i, n, f.is_dir(), zip_time(&f), f.encrypted()));
            }
            meter.needs(need)?;
            for (i, n, dir, time, locked) in todo {
                if dir {
                    out.folder(&n)?;
                    continue;
                }
                let mut go = || -> Res<()> {
                    let mut f = z.by_index_with_options(i, zip::read::ZipReadOptions::new().password(locked.then_some(password.as_bytes()))).map_err(zip_why)?;
                    Ok(save(&mut f, &mut out.file(&n, time)?)?)
                };
                // With a wrong password the old way of locking shows only as nonsense inside.
                go().map_err(|e| if locked && matches!(e, Why::Damaged | Why::Other(_)) { Why::Wrong } else { e })?;
            }
        }
        Kind::Seven => {
            let mut r = seven(set, password)?;
            let a = r.archive();
            let locked = (0..a.files.len()).any(|i| a.is_file_encrypted(i));
            if locked && no_password {
                return Err(Why::Password);
            }
            meter.needs(a.files.iter().filter(|e| !e.is_directory && clean(&e.name).is_some_and(|n| out.wants(&n))).fold(0, |n, e| n.saturating_add(e.size)))?;
            let r = r.for_each_entries(|e, r| {
                let n = clean(&e.name).filter(|n| !e.is_anti_item && out.wants(n));
                match n {
                    Some(n) if e.is_directory => out.folder(&n)?,
                    Some(n) => save(r, &mut out.file(&n, seven_time(e))?)?,
                    None => out.meter.check()?,
                }
                Ok(true)
            });
            r.map_err(|e| meter.failed().unwrap_or_else(|| match seven_why(e) {
                Why::Damaged | Why::Other(_) if locked => Why::Wrong,
                w => w,
            }))?;
        }
        Kind::Rar => {
            let a = rar(set, password)?;
            // Told before the work, not at its end.
            if a.last().and_then(|a| a.has_next_volume()) == Some(true) {
                return Err(rar_part(&set.files, a.len()));
            }
            let how = rars::detect_volume_legacy_name_encoding(&a);
            let (mut need, mut dirs, mut links) = (0u64, vec![], std::collections::HashSet::new());
            for m in rars::volume_members(&a).map_err(|e| rar_why(e, &set.files))? {
                let Some(n) = clean(&rar_name(&m.meta.name, m.name_is_unicode(), how)).filter(|n| out.wants(n)) else { continue };
                if m.meta.is_directory {
                    dirs.push(n);
                } else if m.meta.is_redirection {
                    links.insert(n);
                } else {
                    if m.meta.is_encrypted && no_password {
                        return Err(Why::Password);
                    }
                    need = need.saturating_add(m.meta.unpacked_size);
                }
            }
            meter.needs(need)?;
            dirs.iter().try_for_each(|d| out.folder(d))?;
            let o = rars::ArchiveReadOptions::with_optional_password((!no_password).then_some(password.as_bytes()));
            let mut target = |raw: &[u8], unicode: bool, dir: bool, time| -> rars::Result<Option<Box<dyn Write>>> {
                let n = clean(&rar_name(raw, unicode, how)).filter(|n| !dir && out.wants(n) && !links.contains(n));
                Ok(match n {
                    Some(n) => Some(Box::new(out.file(&n, time)?)),
                    None => {
                        out.meter.check()?;
                        None
                    }
                })
            };
            let r = match &a[..] {
                // Alone and not solid, what is not wanted need not be read.
                [one] if !one.has_solid_flag() => one
                    .extract_with_control(o, |m| {
                        use rars::ExtractionDecision::*;
                        Ok(target(&m.meta.name, m.name_is_unicode(), m.meta.is_directory || m.meta.is_redirection, rar_time(m.meta.modification_time()))?.map_or(Skip, Extract))
                    })
                    .map(drop),
                _ => rars::extract_volumes_to_with_options(&a, o, |m| Ok(target(&m.name, m.name_is_unicode, m.is_directory, rar_time(m.modified))?.unwrap_or_else(|| Box::new(io::sink())))),
            };
            r.map_err(|e| meter.failed().unwrap_or_else(|| rar_why(e, &set.files)))?;
        }
        Kind::Tar(p) => {
            let s = Span::open(&set.files)?;
            meter.by_input.store(true, Relaxed);
            // At least as much as it has packed
            meter.needs(s.len())?;
            let mut t = tar::Archive::new(unpacked(p, Input(s, meter.clone()))?);
            for e in t.entries()? {
                let mut e = e?;
                let k = e.header().entry_type();
                let Some(n) = clean(&String::from_utf8_lossy(&e.path_bytes())).filter(|n| out.wants(n)) else { continue };
                if k.is_dir() {
                    out.folder(&n)?;
                } else if k.is_file() || k.is_contiguous() || k.is_gnu_sparse() {
                    let time = e.header().mtime().ok().map(|t| t as i64 * 1000);
                    save(&mut e, &mut out.file(&n, time)?)?;
                }
            }
            // Its checksum stands behind the end of the list.
            io::copy(&mut t.into_inner(), &mut io::sink())?;
        }
        Kind::One(p) => {
            let s = Span::open(&set.files)?;
            meter.by_input.store(true, Relaxed);
            meter.needs(s.len())?;
            let n = clean(&set.stem).unwrap_or("file".into());
            let time = set.files[0].metadata()?.modified().ok().and_then(|t| Some(t.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64));
            save(&mut unpacked(p, Input(s, meter.clone()))?, &mut out.file(&n, time)?)?;
        }
    }
    Ok(())
}

/// A hidden folder for work in progress, gone again with what is in it unless it was renamed.
pub(crate) struct Staging(pub PathBuf);
const STAGING: &str = "~ultra-";
impl Staging {
    pub fn new(dir: &Path) -> Res<Staging> {
        // What a crash or a power cut has left
        for e in std::fs::read_dir(dir)?.flatten().filter(|e| e.file_name().to_string_lossy().strip_prefix(STAGING).is_some_and(|r| r.split('-').all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))) {
            if e.metadata().is_ok_and(|m| m.is_dir() && m.modified().is_ok_and(|t| t.elapsed().is_ok_and(|a| a.as_secs() > 86_400))) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
        for i in 0.. {
            let p = dir.join(format!("{STAGING}{}-{i}", std::process::id()));
            match std::fs::create_dir(&p) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && i < 99 => {}
                r => {
                    r?;
                    sys::hide(&p, true);
                    return Ok(Staging(p));
                }
            }
        }
        unreachable!()
    }
}
impl Drop for Staging {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
/// Gives a finished thing its place. Never over something that is there.
pub(crate) fn settle(from: &Path, dir: &Path, wanted: &str) -> Res<PathBuf> {
    let folder = from.is_dir();
    let mut tries = 0;
    loop {
        let to = dir.join(name::free(wanted, folder, |n| dir.join(n).symlink_metadata().is_ok()));
        match std::fs::rename(from, &to) {
            Ok(()) => return Ok(to),
            // Protection against viruses looks at new files for a moment and holds them.
            Err(e) if tries >= 25 => return Err(e.into()),
            Err(_) => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        }
    }
}

#[derive(Default)]
pub struct How {
    pub password: String,
    /// Only these things, all from one folder of the archive. They come without a folder around them.
    pub only: Option<Vec<String>>,
}
/// Takes everything out into a new folder in `dir`, named after the archive or after the only folder in it.
/// Nothing appears before all is done, and nothing stays when it fails. Gives back what is new.
/// `begun` gets the hidden folder of the work, for whoever ends this process by force.
pub fn unpack(set: &Set, dir: &Path, how: How, stop: Arc<AtomicBool>, tell: Tell, begun: impl FnOnce(&Path)) -> Res<Vec<PathBuf>> {
    let s = Staging::new(dir)?;
    begun(&s.0);
    let meter = Meter::new(&s.0, stop, tell);
    let strip = how.only.as_ref().and_then(|l| l.first()).and_then(|f| f.rfind('/').map(|i| f[..=i].to_string())).unwrap_or_default();
    let mut out = Out::new(&s.0, how.only, &strip, mark(&set.files[0]), meter.clone());
    extract(set, &how.password, &mut out).map_err(|e| meter.failed().unwrap_or(e))?;
    meter.check()?;
    let top: Vec<PathBuf> = std::fs::read_dir(&s.0)?.flatten().map(|e| e.path()).collect();
    let own = |p: &PathBuf| p.file_name().unwrap().to_string_lossy().into_owned();
    if !out.all() {
        return top.iter().map(|p| settle(p, dir, &own(p))).collect();
    }
    if let [one] = &top[..] {
        if one.is_dir() {
            return Ok(vec![settle(one, dir, &own(one))?]);
        }
    }
    let to = settle(&s.0, dir, &clean(&set.stem).unwrap_or("Archive".into()))?;
    sys::hide(&to, false);
    Ok(vec![to])
}
