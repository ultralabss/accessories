//! Tries on a throwaway Windows or in Wine, with `ULTRA_DESKTOP_REAL=1`: they put files on the desktop and write to the registry.
use crate::{facts::{self, Added}, keep, layout::*, menu, view::View};
use windows::{core::*, Win32::{Foundation::*, System::Com::*, System::Ole::OleInitialize, UI::{Shell::*, WindowsAndMessaging::*}}};

/// A window that shows the desktop folder, since Wine has no icons on its desktop.
fn view() -> View {
    unsafe {
        let _ = OleInitialize(None);
        let b: IExplorerBrowser = CoCreateInstance(&ExplorerBrowser, None, CLSCTX_INPROC_SERVER).unwrap();
        let w = CreateWindowExW(Default::default(), w!("STATIC"), None, WS_OVERLAPPEDWINDOW | WS_VISIBLE, 0, 0, 900, 700, None, None, None, None).unwrap();
        b.Initialize(w, &RECT { left: 0, top: 0, right: 900, bottom: 700 }, Some(&FOLDERSETTINGS { ViewMode: FVM_ICON.0 as u32, fFlags: 0 })).unwrap();
        b.BrowseToIDList(SHGetKnownFolderIDList(&FOLDERID_Desktop, 0, None).unwrap(), 0).unwrap();
        let s: IShellView = b.GetCurrentView().unwrap();
        std::mem::forget(b);
        View::of(&s).unwrap()
    }
}

#[test]
fn desktop() {
    if std::env::var_os("ULTRA_DESKTOP_REAL").is_none() {
        return;
    }
    menu::add("\"C:\\a b\\x.exe\" --desktop --sort", Some(Sort::Size), "C:\\check.ico").unwrap();
    assert!(menu::exists());
    let k = windows_registry::CURRENT_USER.open(r"Software\Classes\DesktopBackground\Shell\UltraAccessories.SortBy\shell\09size").unwrap();
    assert_eq!((k.get_string("Icon").unwrap(), k.open("command").unwrap().get_string("").unwrap()), ("C:\\check.ico".into(), "\"C:\\a b\\x.exe\" --desktop --sort size".into()));
    menu::remove();
    assert!(!menu::exists());

    let dir = std::path::PathBuf::from(std::env::var_os("USERPROFILE").unwrap()).join("Desktop");
    for (n, size) in [("b10.txt", 10), ("b9.txt", 900), ("a.png", 50)] {
        std::fs::write(dir.join(n), vec![0; size]).unwrap();
    }
    let _ = std::fs::create_dir(dir.join("zfolder"));
    let v = view();
    let mut added = Added::load();
    let items = v.items().unwrap();
    println!("{:?}", items.iter().map(|i| &i.1).collect::<Vec<_>>());
    added.note(items.iter().map(|i| i.1.as_str()), false);
    for (sort, want) in [(Sort::Name, "zfolder a.png b9.txt b10.txt"), (Sort::Az, "a.png b9.txt b10.txt zfolder"), (Sort::Size, "b9.txt a.png b10.txt zfolder"), (Sort::Tags, ""), (Sort::Opened, ""), (Sort::Kind, ""), (Sort::Added, "")] {
        let mut l = facts::collect(&items, sort, &added);
        order(&mut l, sort, facts::names);
        let got = l.iter().map(|i| i.id.rsplit('\\').next().unwrap()).filter(|n| ["zfolder", "a.png", "b9.txt", "b10.txt"].contains(n)).collect::<Vec<_>>().join(" ");
        println!("{sort:?}: {got}");
        assert!(want.is_empty() || got == want);
    }
    println!("{}", v.describe());
    let g = v.grid(None).unwrap();
    println!("{} places", g.places.len());
    let free: Layout = items.iter().enumerate().map(|(i, (_, n))| (n.clone(), (13 + 97 * i as i32, 31 + 71 * i as i32))).collect();
    println!("place: {:?}", v.place(&free, 0));
    println!("snapshot: {:?}", v.snapshot());
    let _ = keep::load_ours((1, 1));
}
