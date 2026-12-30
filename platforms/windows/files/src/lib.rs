//! The file manager. In the single exe it is `UltraAccessories.exe --files [place or folder]`.
pub mod model;

#[cfg(windows)]
mod apps;
#[cfg(windows)]
pub mod ops;
#[cfg(windows)]
pub mod places;
#[cfg(windows)]
pub mod shell;
#[cfg(windows)]
mod window;
#[cfg(windows)]
pub use window::main;

#[cfg(all(test, windows))]
mod tests {
    use crate::{apps, ops, places, shell};
    use std::{fs, path::PathBuf};

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ultra-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("a")).unwrap();
        fs::create_dir_all(d.join("b")).unwrap();
        fs::write(d.join("a").join("čaj.txt"), "1").unwrap();
        d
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
        // A second one beside it
        let two = go(ops::Kind::Copy, &one, &b, "both").unwrap();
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

    #[test]
    fn programs() {
        // Numbers only: what is installed is nobody's business.
        match apps::list() {
            Ok(l) => println!("programs {}, from the store {}, removable {}, of Windows {}, not in Start {}", l.len(), l.iter().filter(|a| a.store).count(), l.iter().filter(|a| !a.remove.is_empty()).count(), l.iter().filter(|a| a.remove.is_empty()).count(), l.iter().filter(|a| !a.open.starts_with("shell:")).count()),
            Err(e) => assert!(wine(), "{e}"),
        }
    }
}
