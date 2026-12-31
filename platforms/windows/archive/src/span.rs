//! Several files read, or written, as one.
use crate::{Res, Why};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

enum Source {
    File(File),
    /// The end of a split ZIP, written anew.
    Memory(Vec<u8>),
}
pub struct Span {
    parts: Vec<(u64, u64, Source)>,
    len: u64,
    at: u64,
}
impl Span {
    pub fn open(files: &[PathBuf]) -> Res<Span> {
        let mut s = Span { parts: vec![], len: 0, at: 0 };
        for p in files {
            let f = open(p)?;
            let n = f.metadata()?.len();
            s.push(n, Source::File(f));
        }
        Ok(s)
    }
    fn push(&mut self, n: u64, what: Source) {
        if n > 0 {
            self.parts.push((self.len, n, what));
            self.len += n;
        }
    }
    pub fn len(&self) -> u64 {
        self.len
    }
    /// Up to `n` bytes from `at`.
    pub fn peek_at(&mut self, at: u64, n: u64) -> io::Result<Vec<u8>> {
        let mut b = vec![];
        self.seek(SeekFrom::Start(at))?;
        self.take(n).read_to_end(&mut b)?;
        self.at = 0;
        Ok(b)
    }
}
impl Read for Span {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let i = self.parts.partition_point(|p| p.0 + p.1 <= self.at);
        let Some((start, len, what)) = self.parts.get_mut(i) else { return Ok(0) };
        let (from, n) = (self.at - *start, b.len().min((*start + *len - self.at) as usize));
        let n = match what {
            Source::File(f) => {
                f.seek(SeekFrom::Start(from))?;
                f.read(&mut b[..n])?
            }
            Source::Memory(m) => {
                b[..n].copy_from_slice(&m[from as usize..][..n]);
                n
            }
        };
        self.at += n as u64;
        Ok(n)
    }
}
impl Seek for Span {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let to = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(n) => self.len.checked_add_signed(n),
            SeekFrom::Current(n) => self.at.checked_add_signed(n),
        };
        self.at = to.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}
/// Opens a file to be read; one that another program holds is told apart.
pub fn open(p: &Path) -> Res<File> {
    File::open(p).map_err(|e| match e.raw_os_error() {
        Some(32 | 33) if cfg!(windows) => Why::Held(p.to_string_lossy().into()),
        _ => e.into(),
    })
}

const END: [u8; 4] = *b"PK\x05\x06";
fn u16_(b: &[u8], i: usize) -> u64 {
    b.get(i..i + 2).map_or(0, |b| u16::from_le_bytes(b.try_into().unwrap()) as u64)
}
fn u32_(b: &[u8], i: usize) -> u64 {
    b.get(i..i + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()) as u64)
}
fn u64_(b: &[u8], i: usize) -> u64 {
    b.get(i..i + 8).map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()))
}
/// How many parts a ZIP says it has, from its end; `None` when this is not the end of one.
pub fn disks(s: &mut Span) -> Res<Option<u64>> {
    Ok(end(s)?.map(|e| e.disk + 1))
}
struct End {
    disk: u64,
    from_disk: u64,
    size: u64,
    offset: u64,
}
fn end(s: &mut Span) -> Res<Option<End>> {
    let from = s.len.saturating_sub(65_557);
    let b = s.peek_at(from, 65_557)?;
    let Some(i) = (0..b.len().saturating_sub(21)).rev().find(|i| b[*i..].starts_with(&END) && i + 22 + u16_(&b, i + 20) as usize <= b.len()) else { return Ok(None) };
    let e = End { disk: u16_(&b, i + 4), from_disk: u16_(&b, i + 6), size: u32_(&b, i + 12), offset: u32_(&b, i + 16) };
    // The larger form stands before it, behind a pointer.
    if i >= 20 && b[i - 20..].starts_with(b"PK\x06\x07") && (e.size == 0xffff_ffff || e.offset == 0xffff_ffff || e.disk == 0xffff || e.from_disk == 0xffff || u16_(&b, i + 10) == 0xffff) {
        let (disk, at) = (u32_(&b, i - 16), u64_(&b, i - 12));
        let start = if s.parts.len() as u64 > disk { s.parts[disk as usize].0 } else { 0 };
        let b = s.peek_at(start.saturating_add(at), 56)?;
        if b.starts_with(b"PK\x06\x06") {
            return Ok(Some(End { disk: u32_(&b, 16), from_disk: u32_(&b, 20), size: u64_(&b, 40), offset: u64_(&b, 48) }));
        }
    }
    Ok(Some(e))
}
/// `name.z01`, `name.z02`, `name.zip` as one ZIP. In its list every place is counted within one part; the list is
/// written anew behind the last part, with places counted from the start of all.
pub fn split_zip(files: &[PathBuf]) -> Res<Span> {
    let mut s = Span::open(files)?;
    let starts: Vec<u64> = s.parts.iter().map(|p| p.0).collect();
    let e = end(&mut s)?.ok_or(Why::Damaged)?;
    let start = |disk: u64| starts.get(disk as usize).copied().ok_or(Why::Damaged);
    if e.disk as usize + 1 != starts.len() || e.size > 1 << 30 {
        return Err(Why::Damaged);
    }
    let list = s.peek_at(start(e.from_disk)?.saturating_add(e.offset), e.size)?;
    let (mut new, mut i, mut count) = (Vec::with_capacity(list.len() + 1024), 0, 0u64);
    while list[i.min(list.len())..].starts_with(b"PK\x01\x02") {
        let h = &list[i..];
        let (name, extra, comment) = (u16_(h, 28) as usize, u16_(h, 30) as usize, u16_(h, 32) as usize);
        if h.len() < 46 + name + extra + comment {
            return Err(Why::Damaged);
        }
        let (mut packed, mut size, mut disk, mut at) = (u32_(h, 20), u32_(h, 24), u16_(h, 34), u32_(h, 42));
        let (mut rest, mut kept) = (&h[46 + name..][..extra], vec![]);
        while rest.len() >= 4 {
            let n = (4 + u16_(rest, 2) as usize).min(rest.len());
            if u16_(rest, 0) == 1 {
                let mut j = 4;
                for v in [&mut size, &mut packed, &mut at] {
                    if *v == 0xffff_ffff && j + 8 <= n {
                        *v = u64_(rest, j);
                        j += 8;
                    }
                }
                if disk == 0xffff && j + 4 <= n {
                    disk = u32_(rest, j);
                }
            } else {
                kept.extend_from_slice(&rest[..n]);
            }
            rest = &rest[n..];
        }
        at = at.checked_add(start(disk)?).ok_or(Why::Damaged)?;
        let large = [packed, size, at].iter().any(|v| *v >= 0xffff_ffff);
        if large {
            kept.extend([1, 0, 24, 0]);
            [size, packed, at].iter().for_each(|v| kept.extend(v.to_le_bytes()));
        }
        let small = |v: u64| if large { u32::MAX } else { v as u32 }.to_le_bytes();
        if kept.len() > u16::MAX as usize {
            return Err(Why::Damaged);
        }
        new.extend_from_slice(&h[..20]);
        new.extend(small(packed));
        new.extend(small(size));
        new.extend_from_slice(&h[28..30]);
        new.extend((kept.len() as u16).to_le_bytes());
        new.extend_from_slice(&h[32..34]);
        new.extend([0, 0]);
        new.extend_from_slice(&h[36..42]);
        new.extend(small(at));
        new.extend_from_slice(&h[46..46 + name]);
        new.extend(kept);
        new.extend_from_slice(&h[46 + name + extra..][..comment]);
        count += 1;
        i += 46 + name + extra + comment;
    }
    let (from, size) = (s.len, new.len() as u64);
    if count >= 0xffff || from >= 0xffff_ffff {
        let at = from + size;
        new.extend(*b"PK\x06\x06");
        new.extend(44u64.to_le_bytes());
        new.extend([45, 0, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        [count, count, size, from].iter().for_each(|v| new.extend(v.to_le_bytes()));
        new.extend(*b"PK\x06\x07");
        new.extend(0u32.to_le_bytes());
        new.extend(at.to_le_bytes());
        new.extend(1u32.to_le_bytes());
    }
    new.extend(END);
    new.extend([0; 4]);
    (0..2).for_each(|_| new.extend((count.min(0xffff) as u16).to_le_bytes()));
    new.extend((size.min(0xffff_ffff) as u32).to_le_bytes());
    new.extend((from.min(0xffff_ffff) as u32).to_le_bytes());
    new.extend([0, 0]);
    s.push(new.len() as u64, Source::Memory(new));
    Ok(s)
}

/// One stream written into files of `part` bytes: `name.001`, `name.002`…; with 0 into `name` alone.
pub struct Parts {
    name: PathBuf,
    part: u64,
    files: Vec<File>,
    at: u64,
    len: u64,
}
impl Parts {
    pub fn create(name: &Path, part: u64) -> io::Result<Parts> {
        let mut p = Parts { name: name.into(), part, files: vec![], at: 0, len: 0 };
        p.more()?;
        Ok(p)
    }
    fn path(&self, i: usize) -> PathBuf {
        let mut n = self.name.clone().into_os_string();
        if self.part > 0 {
            n.push(format!(".{:03}", i + 1));
        }
        n.into()
    }
    fn more(&mut self) -> io::Result<()> {
        self.files.push(File::options().read(true).write(true).create_new(true).open(self.path(self.files.len()))?);
        Ok(())
    }
    /// Closes the files. A single part loses its number.
    pub fn finish(mut self) -> io::Result<Vec<PathBuf>> {
        self.flush()?;
        let l: Vec<_> = (0..self.files.len()).map(|i| self.path(i)).collect();
        self.files.clear();
        if self.part > 0 && l.len() == 1 {
            std::fs::rename(&l[0], &self.name)?;
            return Ok(vec![self.name]);
        }
        Ok(l)
    }
}
impl Write for Parts {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let (i, from, room) = if self.part == 0 { (0, self.at, b.len() as u64) } else { ((self.at / self.part) as usize, self.at % self.part, self.part - self.at % self.part) };
        while self.files.len() <= i {
            self.more()?;
        }
        self.files[i].seek(SeekFrom::Start(from))?;
        let n = self.files[i].write(&b[..b.len().min(room as usize)])?;
        self.at += n as u64;
        self.len = self.len.max(self.at);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.files.iter_mut().try_for_each(|f| f.flush())
    }
}
impl Read for Parts {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let (i, from, room) = if self.part == 0 { (0, self.at, b.len() as u64) } else { ((self.at / self.part) as usize, self.at % self.part, self.part - self.at % self.part) };
        let Some(f) = self.files.get_mut(i) else { return Ok(0) };
        f.seek(SeekFrom::Start(from))?;
        let most = (b.len() as u64).min(room) as usize;
        let n = f.read(&mut b[..most])?;
        self.at += n as u64;
        Ok(n)
    }
}
impl Seek for Parts {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let to = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(n) => self.len.checked_add_signed(n),
            SeekFrom::Current(n) => self.at.checked_add_signed(n),
        };
        self.at = to.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}
