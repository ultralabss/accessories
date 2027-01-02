//! The file manager. In the single exe it is `UltraAccessories.exe --files [place or folder]`.
pub mod model;

#[cfg(windows)]
mod apps;
#[cfg(windows)]
mod archives;
#[cfg(windows)]
mod bin;
#[cfg(windows)]
pub mod defaults;
#[cfg(windows)]
mod holders;
#[cfg(windows)]
mod map;
#[cfg(windows)]
pub mod ops;
#[cfg(windows)]
pub mod places;
#[cfg(windows)]
pub mod shell;
#[cfg(windows)]
mod updates;
#[cfg(windows)]
#[path = "../../viewer/src/types.rs"]
mod viewer;
#[cfg(windows)]
#[path = "../../text/src/types.rs"]
mod text;
#[cfg(windows)]
mod window;
#[cfg(windows)]
mod backdrop;
/// The blur of Windows behind a window, for every window of ours.
#[cfg(windows)]
pub use backdrop::backdrop;
#[cfg(windows)]
pub use window::main;

#[cfg(all(test, windows))]
mod tests {
    use crate::{apps, bin, holders, map, ops, places, shell};
    use std::{fs, path::PathBuf};

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ultra-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("a")).unwrap();
        fs::create_dir_all(d.join("b")).unwrap();
        fs::write(d.join("a").join("čaj.txt"), "1").unwrap();
        // The temporary folder may be given in its short form (RUNNER~1); Windows answers with the long one.
        d.canonicalize().unwrap().to_string_lossy().trim_start_matches(r"\\?\").into()
    }
    /// Wine has neither file operations nor the clipboard format; there only the rest is tried.
    fn wine() -> bool {
        use windows::{core::{s, w}, Win32::System::LibraryLoader::*};
        unsafe { GetProcAddress(GetModuleHandleW(w!("ntdll.dll")).unwrap(), s!("wine_get_version")) }.is_some()
    }
    fn s(p: PathBuf) -> String {
        p.to_string_lossy().into_owned()
    }

    /// One test, as all changes share one way back.
    #[test]
    fn changes_and_the_way_back() {
        if wine() {
            return;
        }
        let d = dir("ops");
        let (one, b) = (d.join("a").join("čaj.txt"), d.join("b"));
        let go = |k, p: &PathBuf, to: &PathBuf, clash: &str| ops::start(1, k, vec![s(p.clone())], s(to.clone()), clash.into(), |_, _, _| {});
        // Copy, and take it back
        assert_eq!(go(ops::Kind::Copy, &one, &b, "").unwrap(), [s(b.join("čaj.txt"))]);
        assert!(one.exists() && b.join("čaj.txt").exists());
        assert_eq!(ops::clashes(&[s(one.clone())], &s(b.clone())), ["čaj.txt"]);
        // A second one beside it, asked for by the short name where the temporary folder has one
        let short = std::env::temp_dir().join(d.file_name().unwrap()).join("a").join("čaj.txt");
        let two = go(ops::Kind::Copy, &short, &b, "both").unwrap();
        assert!(two.len() == 1 && two[0] != s(b.join("čaj.txt")) && PathBuf::from(&two[0]).exists(), "{two:?}");
        // Replace
        fs::write(&one, "22").unwrap();
        go(ops::Kind::Copy, &one, &b, "replace").unwrap();
        assert_eq!(fs::read_to_string(b.join("čaj.txt")).unwrap(), "22");
        // Rename
        let new = ops::rename(s(one.clone()), "káva.txt".into()).unwrap();
        assert!(PathBuf::from(&new).exists() && !one.exists());
        assert!(ops::undo().unwrap() && one.exists() && !PathBuf::from(&new).exists());
        assert_eq!(ops::rename(s(one.clone()), "a?".into()), Err("name".into()));
        // Move a folder, never into itself
        assert_eq!(go(ops::Kind::Move, &d.join("a"), &d.join("a"), ""), Err("inside".into()));
        go(ops::Kind::Move, &d.join("a"), &b, "").unwrap();
        assert!(b.join("a").join("čaj.txt").exists() && !one.exists());
        assert!(ops::undo().unwrap() && one.exists());
        // Into the bin and out of it again
        if ops::has_bin(&s(one.clone())) {
            let r = go(ops::Kind::Trash, &one, &b, "").unwrap();
            assert!(!one.exists() && r.len() == 1 && r[0].contains("$R"), "{r:?}");
            assert!(ops::undo().unwrap() && one.exists() && fs::read_to_string(&one).unwrap() == "22");
            assert!(!PathBuf::from(&r[0]).exists() && !PathBuf::from(r[0].replace("$R", "$I").replacen("$Iecycle", "$Recycle", 1)).exists(), "{r:?}");
        }
        // Make
        let n = ops::make(s(b.clone()), "New".into(), true).unwrap();
        assert_eq!(ops::make(s(b.clone()), "New".into(), true).unwrap(), n.clone() + " 2");
        go(ops::Kind::Delete, &PathBuf::from(&n), &b, "").unwrap();
        assert!(!PathBuf::from(&n).exists());
        assert!(!ops::has_bin("\\\\server\\x"));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn reading() {
        let d = dir("read");
        let l = places::list(&s(d.join("a"))).unwrap();
        assert!(l.len() == 1 && l[0].n == "čaj.txt" && l[0].s == 1 && !l[0].d && l[0].m > 1_600_000_000_000);
        assert_eq!(places::list(&s(d.join("none"))).err(), Some("gone".into()));
        let mut found = vec![];
        places::search(&s(d.clone()), "CAJ txt", false, |i, _| { found.extend(i); true });
        assert_eq!(found.iter().map(|i| i.n.as_str()).collect::<Vec<_>>(), ["čaj.txt"]);
        let c = places::drives().into_iter().find(|d| d.path == "C:\\").unwrap();
        assert!(c.total > 0 && c.ready);
        assert!(places::pc().memory > 0);
        let t = std::time::Instant::now();
        println!("recent files {}, {} ms", places::recents(200).len(), t.elapsed().as_millis());
        assert_eq!(places::pins(&["apps".into(), "downloads".into(), s(d.join("gone"))]).iter().map(|p| p.gone).collect::<Vec<_>>(), [false, false, true]);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_shell() {
        let d = dir("shell");
        let f = s(d.join("a").join("čaj.txt"));
        let g = f.clone();
        // Set only on request: it takes the place of what the user has copied.
        if std::env::var_os("ULTRA_TEST_CLIPBOARD").is_some() {
            assert_eq!(shell::sta(move || { shell::clip_set(&[g], true)?; shell::clip_get() }).unwrap(), (vec![f.clone()], true));
        }
        let (tx, rx) = std::sync::mpsc::channel();
        shell::picture_later(f, 32, true, Box::new(move |b| tx.send(b).unwrap()));
        let b = rx.recv().unwrap().expect("an icon");
        assert!(b.starts_with(b"BM") && b.len() > 138 && b[138..].iter().any(|x| *x != 0));
        fs::write(std::env::temp_dir().join("ultra-icon.bmp"), b).unwrap();
        let dir = s(d.join("a"));
        assert_eq!(shell::open(&dir, "").unwrap(), Some(dir));
        fs::remove_dir_all(d).unwrap();
    }

    /// A made-up bin in the temporary folder, never the real one.
    #[test]
    fn the_bin() {
        let d = dir("bin");
        let b = d.join("$Recycle.Bin").join("S-1-5-21-1-2-3-1001");
        fs::create_dir_all(b.join("$RAAAAAA")).unwrap();
        fs::write(b.join("$RAAAAAA").join("x"), "123").unwrap();
        for (n, text) in [("$RBBBBBB.txt", "12"), ("$RCCCCCC.txt", "nobody knows me"), ("$RDDDDDD.txt", "1234")] {
            fs::write(b.join(n), text).unwrap();
        }
        let was = d.join("zmazaný priečinok");
        let note = |id: &str, size: u64, path: PathBuf| {
            let mut n = [2u64, size, 133_000_000_000_000_000].map(u64::to_le_bytes).concat();
            n.extend((s(path.clone()).encode_utf16().count() as u32 + 1).to_le_bytes());
            n.extend(s(path).encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
            fs::write(b.join(format!("$I{id}")), n).unwrap();
        };
        note("AAAAAA", 3, was.join("projekt"));
        note("BBBBBB.txt", 2, was.join("čaj.txt"));
        note("DDDDDD.txt", 4, d.join("a").join("čaj.txt"));
        let mut l = bin::read(&b);
        l.sort_by(|a, b| a.p.cmp(&b.p));
        assert_eq!(l.iter().map(|t| (t.n.as_str(), t.d, t.s, t.from.clone())).collect::<Vec<_>>(), [("projekt", true, 3, s(was.clone())), ("čaj.txt", false, 2, s(was.clone())), ("čaj.txt", false, 4, s(d.join("a")))]);
        assert!(l[0].t > 1_600_000_000_000);
        // Nothing outside a bin
        assert!(bin::delete(0, vec![s(d.join("a").join("čaj.txt"))], |_, _, _| {}).is_err() && bin::restore(0, vec![s(d.join("a"))], |_, _, _| {}).is_err());
        if !wine() {
            // The folder they were in is gone too; where the name is taken both stay.
            let back = bin::restore(0, l.iter().map(|t| t.p.clone()).collect(), |_, _, _| {}).unwrap();
            assert!(back.len() == 3 && was.join("projekt").join("x").exists() && fs::read_to_string(was.join("čaj.txt")).unwrap() == "12", "{back:?}");
            assert!(fs::read_to_string(d.join("a").join("čaj.txt")).unwrap() == "1" && fs::read_dir(d.join("a")).unwrap().count() == 2);
            assert!(bin::read(&b).is_empty() && !b.join("$IAAAAAA").exists());
            fs::write(b.join("$REEEEEE.txt"), "1").unwrap();
            note("EEEEEE.txt", 1, was.join("e.txt"));
            bin::delete(0, vec![s(b.join("$REEEEEE.txt"))], |_, _, _| {}).unwrap();
            assert!(!b.join("$REEEEEE.txt").exists() && !b.join("$IEEEEEE.txt").exists());
        }
        fs::remove_dir_all(d).unwrap();
    }

    /// The bin of Windows itself, so only on a machine of GitHub that belongs to nobody, and only asked for by name.
    /// It leaves two things in the bin for the panel that empties it (.github/workflows/windows-files.yml).
    #[test]
    #[ignore = "works with the real Recycle Bin"]
    fn the_real_bin() {
        if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") || std::env::var("RUNNER_ENVIRONMENT").as_deref() != Ok("github-hosted") {
            panic!("the real bin of a person is never touched by a test");
        }
        let d = dir("real-bin");
        let stays = d.join("zostáva.txt");
        fs::write(&stays, "outside").unwrap();
        fs::create_dir_all(d.join("projekt").join("vnútri")).unwrap();
        fs::write(d.join("projekt").join("vnútri").join("x.txt"), "12345").unwrap();
        for n in ["späť.txt", "preč.txt", "ostane v koši.txt"] {
            fs::write(d.join(n), n).unwrap();
        }
        let gone = |n: &str| s(d.join(n));
        let names = ["projekt", "späť.txt", "preč.txt", "ostane v koši.txt", "a"];
        ops::start(1, ops::Kind::Trash, names.iter().map(|n| gone(n)).collect(), String::new(), String::new(), |_, _, _| {}).unwrap();
        let mine = || bin::all().unwrap().items.into_iter().filter(|t| t.from.eq_ignore_ascii_case(&s(d.clone()))).collect::<Vec<_>>();
        let find = |n: &str| mine().into_iter().find(|t| t.n == n);
        // Read as Windows wrote it
        let l = mine();
        println!("in the bin: {l:?}");
        assert!(l.len() == 5 && names.iter().all(|n| !d.join(n).exists() && l.iter().any(|t| t.n == *n)));
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
        assert!(l.iter().all(|t| (now - t.t).abs() < 120_000));
        let (f, t) = (find("projekt").unwrap(), find("späť.txt").unwrap());
        assert!(f.d && f.s == 5 && !t.d && t.s == "späť.txt".len() as u64);
        // Back, a folder with what is in it; where the name is taken again both stay
        fs::write(d.join("späť.txt"), "new").unwrap();
        let back = bin::restore(2, vec![f.p.clone(), t.p.clone()], |_, _, _| {}).unwrap();
        println!("back: {back:?}");
        assert!(back.len() == 2 && back.iter().all(|p| std::path::Path::new(p).exists()));
        assert_eq!(fs::read_to_string(d.join("projekt").join("vnútri").join("x.txt")).unwrap(), "12345");
        assert_eq!(fs::read_to_string(d.join("späť.txt")).unwrap(), "new");
        assert!(back.iter().any(|p| fs::read_to_string(p).is_ok_and(|x| x == "späť.txt")));
        assert!(find("projekt").is_none() && find("späť.txt").is_none() && !std::path::Path::new(&f.p).exists());
        // For good, only that one
        let t = find("preč.txt").unwrap();
        bin::delete(3, vec![t.p.clone()], |_, _, _| {}).unwrap();
        let note = t.p.replace("\\$R", "\\$I");
        assert!(note != t.p && !std::path::Path::new(&t.p).exists() && !std::path::Path::new(&note).exists() && !d.join("preč.txt").exists());
        // Nothing outside the bin
        assert!(bin::delete(4, vec![s(stays.clone())], |_, _, _| {}).is_err() && bin::restore(5, vec![s(stays.clone())], |_, _, _| {}).is_err());
        assert_eq!(fs::read_to_string(&stays).unwrap(), "outside");
        let mut left: Vec<_> = mine().into_iter().map(|t| t.n).collect();
        left.sort();
        assert_eq!(left, ["a", "ostane v koši.txt"]);
    }

    #[test]
    fn who_holds_it() {
        let d = dir("held");
        let f = d.join("a").join("čaj.txt");
        assert!(holders::find(vec![s(d.clone())]).unwrap().is_empty());
        // A program that keeps the folder as its place to work
        let mut c = std::process::Command::new("cmd.exe").args(["/c", "set /p x="]).stdin(std::process::Stdio::piped()).current_dir(d.join("a")).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(700));
        let l = holders::find(vec![s(d.clone())]).unwrap();
        println!("held by {l:?}");
        // It has no window to ask, so it has to be ended.
        let h = l.iter().find(|h| holders::ids(h).contains(&c.id())).unwrap();
        assert!(h.kind == "app" && holders::close(h.exe.clone(), holders::processes_of(h), true).unwrap());
        c.wait().unwrap();
        assert!(f.exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn leftovers() {
        let root = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap());
        let (a, b) = (root.join("Ultra Testovací Program"), root.join("Ultra Testovací Program 2"));
        fs::create_dir_all(a.join("x")).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(a.join("x").join("y"), "123").unwrap();
        let l = apps::leftovers(&crate::model::Trace { name: "Ultra Testovací Program 1.2 (x64)".into(), ..Default::default() });
        fs::remove_dir_all(&a).unwrap();
        fs::remove_dir_all(&b).unwrap();
        assert_eq!(l.iter().map(|l| (l.path.clone(), l.bytes)).collect::<Vec<_>>(), [(s(a), 3)]);
    }

    #[test]
    fn the_map() {
        let d = dir("map");
        fs::write(d.join("a").join("big.bin"), vec![1; 70_000]).unwrap();
        fs::write(d.join("small.bin"), vec![1; 30_000]).unwrap();
        map::start(&s(d.clone()), false, true);
        let look = |p: PathBuf| serde_json::to_value(map::level(&s(p))).unwrap();
        for _ in 0..200 {
            if look(d.clone())["done"] == true {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let l = look(d.clone());
        assert!(l["done"] == true && l["size"] == 100_001 && l["count"] == 3, "{l}");
        assert!(l["tiles"][0]["n"] == "a" && l["tiles"][0]["s"] == 70_001 && l["tiles"][0]["k"][0][0] == "big.bin" && l["tiles"][1]["n"] == "small.bin", "{l}");
        assert_eq!(look(d.join("a"))["tiles"][0]["n"], "big.bin");
        fs::remove_file(d.join("a").join("big.bin")).unwrap();
        map::forget(&[s(d.join("a").join("big.bin")), s(d.join("small.bin"))]);
        assert_eq!(look(d.clone())["size"], 30_001);
        assert_eq!(map::size(&d, std::time::Instant::now() + std::time::Duration::from_secs(5)), 30_001);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn programs() {
        // Numbers only: what is installed is nobody's business.
        match apps::list() {
            Ok(l) => println!("programs {}, from the store {}, removable {}, of Windows {}, not in Start {}", l.len(), l.iter().filter(|a| a.store).count(), l.iter().filter(|a| !a.remove.is_empty()).count(), l.iter().filter(|a| a.remove.is_empty()).count(), l.iter().filter(|a| !a.open.starts_with("shell:")).count()),
            Err(e) => assert!(wine(), "{e}"),
        }
    }
}
