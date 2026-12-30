//! Archives of the well-known programs, read by us, and ours read by them. Needs `7z`, `rar`, `unrar`, `zip`, `unzip`
//! and `tar`; what is not installed is skipped with a word about it.
#![cfg(unix)]
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{atomic::AtomicBool, Arc},
};
use ultra_archive::{make, name, read, Res, Why};

fn temp(n: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ultra-archive-{n}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}
/// Bytes that hardly pack, always the same.
fn noise(n: usize, mut x: u64) -> Vec<u8> {
    (0..n).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x as u8 }).collect()
}
fn sample(d: &Path) -> PathBuf {
    let s = d.join("Vianoce 2026");
    fs::create_dir_all(s.join("prázdny")).unwrap();
    fs::create_dir_all(s.join("a/b")).unwrap();
    fs::write(s.join("a/b/čaj ľščťžýáíé.txt"), "dobrý deň\n".repeat(5000)).unwrap();
    fs::write(s.join("a/foto.jpg"), noise(700_000, 7)).unwrap();
    fs::write(s.join("dáta.bin"), noise(900_000, 99)).unwrap();
    fs::write(s.join("nič.txt"), "").unwrap();
    s
}
/// Names with their content.
fn tree(d: &Path) -> Vec<(String, Vec<u8>)> {
    fn go(d: &Path, r: &Path, l: &mut Vec<(String, Vec<u8>)>) {
        for e in fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            l.push((p.strip_prefix(r).unwrap().to_string_lossy().into(), if p.is_dir() { vec![] } else { fs::read(&p).unwrap() }));
            if p.is_dir() {
                go(&p, r, l);
            }
        }
    }
    let mut l = vec![];
    go(d, d, &mut l);
    l.sort();
    l
}
fn run(dir: &Path, c: &str) -> bool {
    let p = c.split(' ').next().unwrap();
    if !Command::new("which").arg(p).stdout(Stdio::null()).status().unwrap().success() {
        eprintln!("skipped, no {p}: {c}");
        return false;
    }
    let o = Command::new("sh").args(["-c", c]).env("LC_ALL", "C.UTF-8").current_dir(dir).output().unwrap();
    assert!(o.status.success(), "{c}\n{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    true
}
fn unpack(p: &Path, to: &Path, password: &str, only: Option<Vec<String>>) -> Res<Vec<PathBuf>> {
    fs::create_dir_all(to).unwrap();
    let r = read::unpack(&name::set(p)?, to, read::How { password: password.into(), only }, Arc::new(AtomicBool::new(false)), Box::new(|_, _| {}), |_| {});
    if r.is_err() {
        assert_eq!(fs::read_dir(to).unwrap().count(), 0, "something stayed behind");
    }
    r
}

#[test]
fn others_archives() {
    let d = temp("read");
    let s = sample(&d);
    let want = tree(&s);
    // Command, file to open, password
    let all = [
        ("zip -qr1 one.zip Vianoce*", "one.zip", ""),
        ("zip -qr -s 400k split.zip Vianoce*", "split.zip", ""),
        ("zip -qr -s 400k middle.zip Vianoce*", "middle.z02", ""),
        ("zip -qr -P heslo old.zip Vianoce*", "old.zip", "heslo"),
        ("7z a -bd aes.zip -pheslo -mem=AES256 Vianoce*", "aes.zip", "heslo"),
        ("7z a -bd lzma.zip -mm=LZMA Vianoce*", "lzma.zip", ""),
        ("7z a -bd d64.zip -mm=Deflate64 Vianoce*", "d64.zip", ""),
        ("7z a -bd cut.zip -v500k Vianoce*", "cut.zip.002", ""),
        ("7z a -bd one.7z Vianoce*", "one.7z", ""),
        ("7z a -bd ppmd.7z -m0=PPMd Vianoce*", "ppmd.7z", ""),
        ("7z a -bd bcj.7z -mf=BCJ2 Vianoce*", "bcj.7z", ""),
        ("7z a -bd cut.7z -v500k Vianoce*", "cut.7z.001", ""),
        ("7z a -bd locked.7z -pheslo Vianoce*", "locked.7z", "heslo"),
        ("7z a -bd names.7z -pheslo -mhe=on Vianoce*", "names.7z", "heslo"),
        ("rar a -idq one.rar Vianoce*", "one.rar", ""),
        ("rar a -idq -s solid.rar Vianoce*", "solid.rar", ""),
        ("rar a -idq -v500k vol.rar Vianoce*", "vol.part1.rar", ""),
        ("rar a -idq -v500k last.rar Vianoce*", "last.part3.rar", ""),
        ("rar a -idq -s -v500k -pheslo volp.rar Vianoce*", "volp.part2.rar", "heslo"),
        ("rar a -idq -hpheslo names.rar Vianoce*", "names.rar", "heslo"),
        ("tar cf one.tar Vianoce*", "one.tar", ""),
        ("tar czf one.tar.gz Vianoce*", "one.tar.gz", ""),
        ("tar cjf one.tbz2 Vianoce*", "one.tbz2", ""),
        ("tar cJf one.tar.xz Vianoce*", "one.tar.xz", ""),
        ("tar --zstd -cf one.tar.zst Vianoce*", "one.tar.zst", ""),
    ];
    for (c, f, password) in all {
        if !run(&d, c) {
            continue;
        }
        let (p, to) = (d.join(f), d.join("out"));
        let l = read::list(&name::set(&p).unwrap(), password).unwrap_or_else(|e| panic!("{c}: {e}"));
        assert_eq!(l.entries.iter().filter(|e| !e.d).count(), 4, "{c}");
        assert_eq!((l.size, l.locked), (want.iter().map(|w| w.1.len() as u64).sum(), !password.is_empty()), "{c}");
        let e = l.entries.iter().find(|e| e.n.ends_with("čaj ľščťžýáíé.txt")).unwrap_or_else(|| panic!("{c}: {:?}", l.entries));
        let real = s.join("a/b/čaj ľščťžýáíé.txt").metadata().unwrap().modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
        assert!((e.m - real).abs() <= 2000, "{c}: {} {real}", e.m);
        let r = unpack(&p, &to, password, None).unwrap_or_else(|e| panic!("{c}: {e}"));
        assert_eq!(r, [to.join("Vianoce 2026")], "{c}");
        assert!(tree(&r[0]) == want, "{c}: other content");
        fs::remove_dir_all(&to).unwrap();
        if !password.is_empty() {
            assert_eq!(unpack(&p, &to, "", None), Err(Why::Password), "{c}");
            assert_eq!(unpack(&p, &to, "zle", None), Err(Why::Wrong), "{c}");
        }
        // One folder and one file from inside, without the way to them
        let only = vec!["Vianoce 2026/a".to_string(), "Vianoce 2026/dáta.bin".into()];
        let mut r = unpack(&p, &to, password, Some(only)).unwrap_or_else(|e| panic!("{c}: {e}"));
        r.sort();
        assert_eq!(r, [to.join("a"), to.join("dáta.bin")], "{c}");
        assert!(tree(&to).len() == 5 && fs::read(to.join("dáta.bin")).unwrap() == want.iter().find(|w| w.0 == "dáta.bin").unwrap().1, "{c}");
        fs::remove_dir_all(&to).unwrap();
        println!("read  {c}");
    }
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn parts_that_are_missing() {
    let d = temp("missing");
    sample(&d);
    let to = d.join("out");
    for (c, open, gone, told) in [
        ("rar a -idq -v500k a.rar Vianoce*", "a.part1.rar", "a.part2.rar", "a.part2.rar"),
        ("rar a -idq -v500k b.rar Vianoce*", "b.part1.rar", "b.part4.rar", "b.part4.rar"),
        ("rar a -idq -v500k c.rar Vianoce*", "c.part3.rar", "c.part1.rar", "c.part1.rar"),
        ("7z a -bd a.7z -v500k Vianoce*", "a.7z.001", "a.7z.002", "a.7z.002"),
        ("7z a -bd b.7z -v500k Vianoce*", "b.7z.001", "b.7z.004", "b.7z.004"),
        ("7z a -bd a.zip -v500k Vianoce*", "a.zip.001", "a.zip.004", "a.zip.004"),
        ("zip -qr -s 400k s.zip Vianoce*", "s.zip", "s.z02", "s.z02"),
        ("zip -qr -s 400k t.zip Vianoce*", "t.z01", "t.zip", "t.zip"),
    ] {
        if run(&d, c) {
            fs::remove_file(d.join(gone)).unwrap_or_else(|e| panic!("{c}: {e}"));
            assert_eq!(unpack(&d.join(open), &to, "", None), Err(Why::Missing(told.into())), "{c}");
        }
    }
    // The first part all alone, as while the others are still being downloaded
    for (from, name, told) in [("a.part1.rar", "x.part1.rar", "x.part2.rar"), ("b.part1.rar", "old.rar", "old.r00"), ("a.7z.001", "x.7z.001", "x.7z.002")] {
        if d.join(from).exists() {
            fs::rename(d.join(from), d.join(name)).unwrap();
            assert_eq!(unpack(&d.join(name), &to, "", None), Err(Why::Missing(told.into())), "{name}");
        }
    }
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn ours_read_by_others() {
    let d = temp("make");
    let s = sample(&d);
    let want = tree(&s);
    for (kind, password, part) in [("zip", "", 0), ("zip", "heslo ž", 0), ("zip", "", 500_000), ("7z", "", 0), ("7z", "heslo ž", 0), ("7z", "heslo ž", 500_000), ("zip", "", 50_000_000)] {
        let to = d.join("made");
        fs::create_dir_all(&to).unwrap();
        let plan = make::Plan { kind: kind.into(), name: "Moje fotky".into(), password: password.into(), part };
        let go = || make::make(&[s.clone()], &to, &plan, Arc::new(AtomicBool::new(false)), Box::new(|_, _| {}), |_| {}).unwrap();
        let l = go();
        assert_eq!(l.len(), if part == 500_000 { 4 } else { 1 }, "{kind} {part}");
        assert_eq!(l[0], to.join(format!("Moje fotky.{kind}{}", if part == 500_000 { ".001" } else { "" })));
        // A second one beside it
        assert!(go()[0].file_name().unwrap().to_string_lossy().starts_with("Moje fotky 2."));
        let first = l[0].to_string_lossy().into_owned();
        if run(&d, &format!("7z x -bd -oseven '-p{password}' '{first}'")) {
            assert!(tree(&d.join("seven/Vianoce 2026")) == want, "{kind} {password} {part}: 7z");
            fs::remove_dir_all(d.join("seven")).unwrap();
        }
        if kind == "zip" && password.is_empty() && part != 500_000 && run(&d, &format!("unzip -q -d un '{first}'")) {
            assert!(tree(&d.join("un/Vianoce 2026")) == want, "{kind}: unzip");
            fs::remove_dir_all(d.join("un")).unwrap();
        }
        let r = unpack(&l[0], &d.join("own"), password, None).unwrap();
        assert!(tree(&r[0]) == want, "{kind} {password} {part}: own");
        for x in ["own", "made"] {
            fs::remove_dir_all(d.join(x)).unwrap();
        }
    }
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn loose_files_get_a_folder_and_names_stay_free() {
    let d = temp("loose");
    fs::write(d.join("a.txt"), "1").unwrap();
    fs::write(d.join("b.txt"), "2").unwrap();
    let plan = make::Plan { kind: "zip".into(), name: "Dva".into(), password: String::new(), part: 0 };
    let z = make::make(&[d.join("a.txt"), d.join("b.txt")], &d, &plan, Arc::default(), Box::new(|_, _| {}), |_| {}).unwrap();
    assert_eq!(unpack(&z[0], &d.join("o"), "", None).unwrap(), [d.join("o/Dva")]);
    assert_eq!(unpack(&z[0], &d.join("o"), "", None).unwrap(), [d.join("o/Dva 2")]);
    assert_eq!(tree(&d.join("o/Dva")), [("a.txt".into(), b"1".to_vec()), ("b.txt".into(), b"2".to_vec())]);
    // One packed file without a list
    if run(&d, "gzip -k a.txt") {
        assert_eq!(unpack(&d.join("a.txt.gz"), &d.join("g"), "", None).unwrap(), [d.join("g/a.txt")]);
        assert_eq!(fs::read(d.join("g/a.txt/a.txt")).unwrap(), b"1");
    }
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn broken_and_hostile() {
    let d = temp("bad");
    sample(&d);
    let to = d.join("out");
    for c in ["zip -qr x.zip Vianoce*", "7z a -bd x.7z Vianoce*", "rar a -idq x.rar Vianoce*", "tar czf x.tar.gz Vianoce*"] {
        if !run(&d, c) {
            continue;
        }
        let f = d.join(c.split(' ').find(|w| w.starts_with("x.")).unwrap());
        let good = fs::read(&f).unwrap();
        // Cut in half, and one byte changed in the middle
        fs::write(&f, &good[..good.len() / 2]).unwrap();
        assert!(matches!(unpack(&f, &to, "", None), Err(Why::Damaged | Why::Missing(_))), "{c}: {:?}", unpack(&f, &to, "", None));
        let mut b = good.clone();
        b[good.len() / 2] ^= 0x55;
        fs::write(&f, &b).unwrap();
        assert_eq!(unpack(&f, &to, "", None), Err(Why::Damaged), "{c}");
        // Something else under this name
        fs::write(&f, b"<html>404</html>").unwrap();
        assert!(matches!(unpack(&f, &to, "", None), Err(Why::Damaged | Why::Unknown)), "{c}");
        fs::write(&f, b"").unwrap();
        assert!(matches!(unpack(&f, &to, "", None), Err(Why::Damaged | Why::Unknown)), "{c} empty");
    }
    // Names that want out, and a link through which the next file would leave
    let mut t = tar::Builder::new(fs::File::create(d.join("evil.tar")).unwrap());
    let mut put = |n: &str, link: Option<&str>| {
        let mut h = tar::Header::new_gnu();
        h.as_old_mut().name[..n.len()].copy_from_slice(n.as_bytes());
        h.set_mode(0o644);
        h.set_size(if link.is_some() { 0 } else { 3 });
        if let Some(l) = link {
            h.set_entry_type(tar::EntryType::Symlink);
            h.set_link_name(l).unwrap();
        }
        h.set_cksum();
        t.append(&h, if link.is_some() { &b""[..] } else { b"abc" }).unwrap();
    };
    put("../../out1.txt", None);
    put("/out2.txt", None);
    put("way", Some("/tmp"));
    put("way/out3.txt", None);
    put("A.txt", None);
    put("a.txt", None);
    drop(put);
    t.finish().unwrap();
    let r = unpack(&d.join("evil.tar"), &to, "", None).unwrap();
    assert_eq!(tree(&r[0]).iter().map(|t| t.0.as_str()).collect::<Vec<_>>(), ["A.txt", "a 2.txt", "out1.txt", "out2.txt", "way", "way/out3.txt"]);
    assert!(!r[0].join("way").is_symlink());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn stopped() {
    let d = temp("stop");
    let s = sample(&d);
    let stop = Arc::new(AtomicBool::new(false));
    let plan = make::Plan { kind: "7z".into(), name: "x".into(), password: String::new(), part: 0 };
    let s2 = stop.clone();
    let r = make::make(&[s], &d, &plan, stop, Box::new(move |_, _| s2.store(true, std::sync::atomic::Ordering::Relaxed)), |_| {});
    assert_eq!((r, fs::read_dir(&d).unwrap().count()), (Err(Why::Stopped), 1));
    fs::remove_dir_all(d).unwrap();
}

/// The process of its own, as the others use it.
#[test]
fn the_worker() {
    use ultra_archive::worker::{ask, Job};
    let d = temp("worker");
    let s = sample(&d);
    let exe = || Command::new(env!("CARGO_BIN_EXE_UltraArchive"));
    let mut steps = 0;
    let made = ask(&mut exe(), &Job::Make { paths: vec![s], to: d.clone(), name: "w".into(), kind: "zip".into(), password: "x".into(), part: 0 }, false, &|| false, &mut |_, _| steps += 1).unwrap();
    assert_eq!(made[0], d.join("w.zip").to_string_lossy().as_ref());
    assert!(steps > 0);
    let to = d.join("o");
    fs::create_dir(&to).unwrap();
    let job = |p: &str| Job::Unpack { path: d.join("w.zip"), to: to.clone(), password: p.into(), only: None };
    assert_eq!(ask(&mut exe(), &job(""), true, &|| false, &mut |_, _| {}), Err("password".into()));
    assert_eq!(ask(&mut exe(), &job("x"), true, &|| true, &mut |_, _| {}).err().as_deref().unwrap_or("stopped"), "stopped");
    let _ = fs::remove_dir_all(&to);
    fs::create_dir(&to).unwrap();
    assert_eq!(ask(&mut exe(), &job("x"), true, &|| false, &mut |_, _| {}).unwrap()[0], to.join("Vianoce 2026").to_string_lossy().as_ref());
    // A crash is an answer too.
    assert_eq!(ask(&mut Command::new("false"), &job("x"), false, &|| false, &mut |_, _| {}), Err("damaged".into()));
    fs::remove_dir_all(d).unwrap();
}
