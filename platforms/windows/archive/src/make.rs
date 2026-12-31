//! Making archives.
use crate::{
    out::{Meter, Tell},
    read::{settle, Staging},
    span::{self, Parts},
    sys, Res, Why,
};
use sevenz_rust2::encoder_options::{AesEncoderOptions, Lzma2Options};
use std::{
    fs::{File, Metadata},
    io::{self, BufWriter, Read, Write},
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Arc},
    time::UNIX_EPOCH,
};

pub struct Plan {
    /// `zip` or `7z`
    pub kind: String,
    /// Without its end.
    pub name: String,
    pub password: String,
    /// Bytes of one part, 0 for a single file.
    pub part: u64,
}
struct Thing {
    path: PathBuf,
    name: String,
    dir: bool,
    size: u64,
    time: i64,
}
fn time(m: &Metadata) -> i64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64)
}
/// Everything below, folders first. Links are left out: they could lead anywhere, also in a circle.
fn walk(path: &Path, name: String, l: &mut Vec<Thing>) -> Res<()> {
    let m = path.symlink_metadata()?;
    if m.is_symlink() {
        return Ok(());
    }
    if m.is_file() {
        l.push(Thing { path: path.into(), name, dir: false, size: m.len(), time: time(&m) });
    } else if m.is_dir() {
        l.push(Thing { path: path.into(), name: name.clone(), dir: true, size: 0, time: time(&m) });
        let mut all: Vec<_> = std::fs::read_dir(path)?.collect::<io::Result<_>>()?;
        all.sort_by_key(|e| e.file_name());
        for e in all {
            walk(&e.path(), format!("{name}/{}", e.file_name().to_string_lossy()), l)?;
        }
    }
    Ok(())
}

/// A file that is opened only when its turn comes, and counted.
struct Source {
    path: PathBuf,
    file: Option<File>,
    meter: Arc<Meter>,
}
impl Read for Source {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if self.file.is_none() {
            self.file = Some(span::open(&self.path).map_err(|w| self.meter.fail(w))?);
        }
        let n = self.file.as_mut().unwrap().read(b).map_err(|e| self.meter.fail(e.into()))?;
        self.meter.count(n as u64)?;
        Ok(n)
    }
}
/// So much of small files is packed together: better packed, and still quick to take one out.
const SOLID: u64 = 64 << 20;

/// Makes an archive of `paths` in `dir` and gives back its files.
pub fn make(paths: &[PathBuf], dir: &Path, plan: &Plan, stop: Arc<AtomicBool>, tell: Tell, begun: impl FnOnce(&Path)) -> Res<Vec<PathBuf>> {
    let mut l = vec![];
    for p in paths {
        walk(p, p.file_name().ok_or(Why::Unknown)?.to_string_lossy().into_owned(), &mut l)?;
    }
    let s = Staging::new(dir)?;
    begun(&s.0);
    let meter = Meter::new(&s.0, stop, tell);
    meter.total.store(l.iter().map(|t| t.size).sum(), std::sync::atomic::Ordering::Relaxed);
    let end = if plan.kind == "7z" { ".7z" } else { ".zip" };
    // With more parts than three digits have names for, others could not read it.
    if plan.part > 0 && meter.total.load(std::sync::atomic::Ordering::Relaxed) / plan.part >= 998 {
        return Err(Why::Other("parts".into()));
    }
    let to = Counted(Parts::create(&s.0.join(format!("a{end}")), plan.part)?, meter.clone());
    let done = if plan.kind == "7z" { seven(l, to, plan, &meter) } else { zip(l, to, plan, &meter) };
    let files = done.map_err(|e| meter.failed().unwrap_or(e))?.0.finish()?;
    meter.check()?;
    // All parts get the same name, a free one.
    let ends: Vec<String> = files.iter().map(|f| f.file_name().unwrap().to_string_lossy()[1..].to_string()).collect();
    let stem = crate::name::free(&plan.name, true, |n| ends.iter().any(|e| dir.join(format!("{n}{e}")).symlink_metadata().is_ok()));
    files.iter().zip(ends).map(|(f, e)| settle(f, dir, &format!("{stem}{e}"))).collect()
}
/// Watches the drive while writing.
struct Counted(Parts, Arc<Meter>);
impl Write for Counted {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = self.0.write(b).map_err(|e| self.1.fail(e.into()))?;
        self.1.space(n as u64)?;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
impl io::Seek for Counted {
    fn seek(&mut self, to: io::SeekFrom) -> io::Result<u64> {
        self.0.seek(to)
    }
}

/// Files that are packed already only cost time.
fn packed(name: &str) -> bool {
    let e = name.rsplit('.').next().unwrap_or("").to_lowercase();
    ["zip", "7z", "rar", "gz", "xz", "bz2", "zst", "jpg", "jpeg", "heic", "webp", "avif", "mp4", "mkv", "mov", "webm", "m4v", "mp3", "m4a", "aac", "ogg", "opus", "flac", "docx", "xlsx", "pptx", "apk", "jar", "msix"].contains(&e.as_str())
}
fn zip(l: Vec<Thing>, to: Counted, plan: &Plan, meter: &Arc<Meter>) -> Res<Counted> {
    use zip::{write::FullFileOptions, AesMode, CompressionMethod, DateTime, ZipWriter};
    let why = |e: zip::result::ZipError| match e {
        zip::result::ZipError::Io(e) => Why::from(e),
        e => Why::Other(e.to_string()),
    };
    let mut z = ZipWriter::new(BufWriter::with_capacity(256 << 10, to));
    for t in l {
        meter.check()?;
        let mut o = FullFileOptions::default().large_file(t.size >= 0xf000_0000).compression_method(if t.dir || packed(&t.name) { CompressionMethod::Stored } else { CompressionMethod::Deflated });
        if let Some(d) = sys::to_dos(t.time).and_then(|(d, t)| DateTime::try_from_msdos(d, t).ok()) {
            o = o.last_modified_time(d);
        }
        // The exact time, which does not depend on where the computer is.
        if let Ok(s) = u32::try_from(t.time / 1000).and_then(i32::try_from) {
            o = o.with_extended_timestamp(Some(s as u32), None, None).map_err(why)?;
        }
        if t.dir {
            z.add_directory(t.name, o).map_err(why)?;
            continue;
        }
        if !plan.password.is_empty() {
            o = o.with_aes_encryption(AesMode::Aes256, &plan.password);
        }
        z.start_file(t.name, o).map_err(why)?;
        let mut r = Source { path: t.path, file: None, meter: meter.clone() };
        let mut b = vec![0; 128 << 10];
        loop {
            match r.read(&mut b)? {
                0 => break,
                n => z.write_all(&b[..n])?,
            }
        }
    }
    z.finish().map_err(why)?.into_inner().map_err(|e| e.into_error().into())
}
fn seven(l: Vec<Thing>, to: Counted, plan: &Plan, meter: &Arc<Meter>) -> Res<Counted> {
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter, EncoderMethod, NtTime, SourceReader};
    let why = |e: sevenz_rust2::Error| match e {
        sevenz_rust2::Error::Io(e, _) => Why::from(e),
        e => Why::Other(e.to_string()),
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8)) as u32;
    let mut w = ArchiveWriter::new(to).map_err(why)?;
    let total: u64 = l.iter().map(|t| t.size).sum();
    // More threads need more memory, which small archives are not worth.
    let lzma = if total > SOLID { Lzma2Options::from_level_mt(5, threads, 16 << 20) } else { Lzma2Options::from_level(5) };
    let methods = |pack: bool| {
        let mut m = vec![];
        if !plan.password.is_empty() {
            m.push(AesEncoderOptions::new(plan.password.as_str().into()).into());
        }
        m.push(if pack { lzma.clone().into() } else { EncoderMethod::COPY.into() });
        m
    };
    // Names are locked too.
    w.set_encrypt_header(!plan.password.is_empty());
    let entry = |t: &Thing| {
        let mut e = if t.dir { ArchiveEntry::new_directory(&t.name) } else { ArchiveEntry::new_file(&t.name) };
        (e.has_last_modified_date, e.last_modified_date) = (true, NtTime::from((t.time + sys::EPOCH) as u64 * 10_000));
        e
    };
    let (mut some, mut rest) = (vec![], vec![]);
    for t in l {
        // Folders and empty files have no content.
        if t.dir || t.size == 0 {
            w.push_archive_entry::<&[u8]>(entry(&t), None).map_err(why)?;
        } else if packed(&t.name) {
            rest.push(t);
        } else {
            some.push(t);
        }
    }
    // Alike beside alike packs better.
    let end = |t: &Thing| t.name.rsplit('.').next().unwrap_or("").to_lowercase();
    some.sort_by_cached_key(end);
    for (l, pack) in [(some, true), (rest, false)] {
        w.set_content_methods(methods(pack));
        let (mut batch, mut size) = (vec![], 0);
        let mut l = l.into_iter().peekable();
        while let Some(t) = l.next() {
            size += t.size;
            batch.push(t);
            if size >= SOLID || l.peek().is_none() {
                meter.check()?;
                let entries = batch.iter().map(entry).collect();
                let from = batch.drain(..).map(|t| SourceReader::new(Source { path: t.path, file: None, meter: meter.clone() })).collect();
                w.push_archive_entries(entries, from).map_err(why)?;
                size = 0;
            }
        }
    }
    Ok(w.finish()?)
}
