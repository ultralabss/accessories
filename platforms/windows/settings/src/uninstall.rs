//! Takes the program out of Windows again. It is a single file without an installer, so it does this itself:
//!
//! - `enter` puts it among the installed apps of Windows, where people look for the way out
//! - `--uninstall` opens the settings on the question
//! - `--uninstall --now` closes all parts, which put Windows back, removes what is ours and at last this file;
//!   `--undo` also gives back what the optimization changed, `--all` also deletes settings and data
//!
//! Without `--all` the settings stay for another time. What is on the computer only because of us always goes.
use crate::{install::{bad, busy, close, old, parts, patient, run, Held, WORK}, os};
use std::{fs, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command, time::{Duration, Instant}};
use windows::{core::{w, HSTRING}, Win32::UI::WindowsAndMessaging::*};
use windows_registry::CURRENT_USER;

const ENTRY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Ultra Accessories";
const OURS: &str = r"Software\Ultra Accessories";
/// What the optimization needs to give back what it changed.
const OPTIMIZE: &str = "Optimize";
/// Where WebView2 keeps what belongs to our windows.
const WINDOWS: [&str; 6] = ["settings", "setup", "files", "viewer", "text", "shots"];
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn text(sk: &'static str, en: &'static str) -> &'static str {
    // Asked once: the setting may be deleted before the last message.
    static SK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *SK.get_or_init(os::slovak) { sk } else { en }
}
fn say(t: &str, icon: MESSAGEBOX_STYLE) {
    unsafe { MessageBoxW(None, &HSTRING::from(t), w!("Ultra Accessories"), MB_OK | MB_SETFOREGROUND | icon) };
}

/// Among the installed apps. Each version may be in another folder, so the entry follows the one in use.
pub fn enter() {
    let Ok(me) = std::env::current_exe() else { return };
    let go = || -> windows_registry::Result<()> {
        let k = CURRENT_USER.create(ENTRY)?;
        let exe = me.display();
        k.set_string("DisplayName", "Ultra Accessories")?;
        k.set_string("DisplayVersion", env!("CARGO_PKG_VERSION"))?;
        k.set_string("Publisher", "Ultra Labs")?;
        k.set_string("DisplayIcon", format!("\"{exe}\",0"))?;
        k.set_string("UninstallString", format!("\"{exe}\" --uninstall"))?;
        k.set_string("QuietUninstallString", format!("\"{exe}\" --uninstall --now --undo --quiet"))?;
        k.set_u32("NoModify", 1)?;
        k.set_u32("NoRepair", 1)?;
        k.set_u32("EstimatedSize", fs::metadata(&me).map_or(0, |m| (m.len() / 1024) as u32))
    };
    let _ = go();
}

pub fn main(args: &[String]) {
    let has = |a: &str| args.iter().any(|x| x == a);
    if !has("--now") {
        if tauri::webview_version().is_ok() {
            let _ = crate::start("--settings uninstall");
            return;
        }
        // The settings cannot open without WebView2, but everybody must be able to leave.
        let ask = text(
            "Odinštalovať Ultra Accessories?\n\nWindows sa vráti do pôvodného stavu, aj s tým, čo zmenila optimalizácia. Tvoje nastavenia ostanú v priečinku %APPDATA%\\Ultra Accessories.",
            "Uninstall Ultra Accessories?\n\nWindows goes back to how it was, also what the optimization changed. Your settings stay in the folder %APPDATA%\\Ultra Accessories.",
        );
        if unsafe { MessageBoxW(None, &HSTRING::from(ask), w!("Ultra Accessories"), MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND) } != IDYES {
            return;
        }
        return go(true, false, false);
    }
    go(has("--undo"), has("--all"), has("--quiet"));
}

fn go(undo: bool, all: bool, quiet: bool) {
    let tell = |t: &str, icon| if !quiet { say(t, icon) };
    text("", "");
    let Ok(me) = std::env::current_exe() else { return };
    // Not while an update changes the same file.
    let Some(_work) = Held::take(WORK, Duration::from_secs(5)) else {
        return tell(text("Práve sa sťahuje alebo inštaluje nová verzia. Skús to o chvíľu znova.", "A new version is being downloaded or installed. Try again in a moment."), MB_ICONINFORMATION);
    };
    if busy(&parts(&me)) {
        return tell(text("Ešte sa kopírujú alebo posielajú súbory. Počkaj, kým sa to dokončí, a skús to znova.", "Files are still being copied or sent. Wait until that is done and try again."), MB_ICONINFORMATION);
    }
    if !close(&me, Duration::from_secs(20)) {
        let _ = run(&me, "--resume");
        return tell(text("Niektoré naše okno sa nezavrelo, preto sa nič neodinštalovalo. Zavri ho a skús to znova.", "One of our windows did not close, so nothing was uninstalled. Close it and try again."), MB_ICONINFORMATION);
    }
    // Asks for administrator rights. Later there would be nothing left to remove the service with.
    if ultra_vpn::client::uninstall_now().is_err() {
        let _ = run(&me, "--resume");
        return tell(text("Služba VPN sa nedala odstrániť, preto sa nič neodinštalovalo. Windows si na to pýta povolenie správcu. Skús to znova a povoľ ho.", "The VPN service could not be removed, so nothing was uninstalled. Windows asks for administrator rights for that. Try again and allow them."), MB_ICONWARNING);
    }
    // Every part has put back its own changes as it closed. This is for what a crash may have left.
    for part in ["--bar", "--desktop", "--frames", "--helpers"] {
        restore(&me, part);
    }
    ultra_island::unmute();
    let undone = !undo || ultra_optimize::undo().is_ok();
    ultra_viewer::defaults::leave(true);
    ultra_text::defaults::leave(true);
    let _ = os::set_autostart(false);
    let _ = CURRENT_USER.remove_tree(ENTRY);
    if all && ultra_drop::account::state().is_some() {
        // Takes this computer off the account. Without the internet it does not wait for long.
        let (done, wait) = std::sync::mpsc::channel();
        std::thread::spawn(move || done.send(ultra_drop::account::sign_out().is_ok()));
        let _ = wait.recv_timeout(Duration::from_secs(8));
    }
    forget(all && ultra_optimize::state().is_ok_and(|s| s.changed == 0));
    let clean = tidy(all);
    for f in [old(&me), bad(&me), me.with_extension("new")] {
        let _ = fs::remove_file(f);
    }
    let mut t = text("Ultra Accessories je odinštalované a Windows je opäť ako predtým.", "Ultra Accessories is uninstalled and Windows is as it was before.").to_string();
    if !undone {
        t += text("\n\nNiektoré zmeny z optimalizácie sa nedali vrátiť. Ak appku znova otvoríš, dajú sa vrátiť v nej.", "\n\nSome changes of the optimization could not be undone. If you get the app again, you can undo them there.");
    }
    if !all {
        t += text("\n\nTvoje nastavenia ostali v priečinku %APPDATA%\\Ultra Accessories pre prípad, že sa vrátiš.", "\n\nYour settings are still in the folder %APPDATA%\\Ultra Accessories in case you come back.");
    } else if !clean {
        t += text("\n\nNiektoré súbory boli ešte otvorené a ostali v priečinku %LOCALAPPDATA%\\Ultra Accessories.", "\n\nSome files were still open and are left in the folder %LOCALAPPDATA%\\Ultra Accessories.");
    }
    tell(&t, MB_ICONINFORMATION);
    vanish(&me);
}

fn restore(me: &Path, part: &str) {
    let Ok(mut c) = Command::new(me).args([part, "--restore"]).spawn() else { return };
    let start = Instant::now();
    while matches!(c.try_wait(), Ok(None)) && start.elapsed() < Duration::from_secs(15) {
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Our notes in the registry. Those of the optimization stay as long as something can be given back.
fn forget(optimize: bool) {
    let names: Vec<String> = CURRENT_USER.open(OURS).and_then(|k| k.keys().map(|k| k.collect())).unwrap_or_default();
    for n in names {
        let at = format!(r"{OURS}\{n}");
        if optimize || !n.eq_ignore_ascii_case(OPTIMIZE) || empty(&at) {
            let _ = CURRENT_USER.remove_tree(at);
        }
    }
    if empty(OURS) {
        let _ = CURRENT_USER.remove_tree(OURS);
    }
}
fn empty(key: &str) -> bool {
    CURRENT_USER.open(key).is_ok_and(|k| k.keys().is_ok_and(|mut k| k.next().is_none()) && k.values().is_ok_and(|mut v| v.next().is_none()))
}

/// A folder from the environment; never a relative one, as it is deleted from.
fn base(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute())
}
/// What goes: whole folders, or only what is of no use without the program.
fn doomed(roaming: Option<&Path>, local: Option<&Path>, all: bool) -> Vec<PathBuf> {
    let mut v = vec![];
    if let Some(r) = roaming.map(|r| r.join("Ultra Accessories")) {
        // Whoever comes back must not find programs locked by a code they have forgotten.
        v.push(if all { r } else { r.join("lock.dat") });
    }
    if let Some(l) = local {
        v.extend(WINDOWS.iter().map(|w| l.join(format!("com.ultralabs.accessories.{w}"))));
        let o = l.join("Ultra Accessories");
        if all {
            v.push(o);
        } else {
            v.extend(["update", "dictation", "shots", "WebView2Loader.dll"].map(|n| o.join(n)));
        }
    }
    v
}
fn tidy(all: bool) -> bool {
    let (r, l) = (base("APPDATA"), base("LOCALAPPDATA"));
    let mut clean = true;
    for p in doomed(r.as_deref(), l.as_deref(), all) {
        // WebView2 lets go of its files a moment after our windows.
        clean &= patient(|| match fs::symlink_metadata(&p) {
            Err(_) => Ok(()),
            Ok(m) if m.is_dir() => fs::remove_dir_all(&p),
            Ok(_) => fs::remove_file(&p),
        }).is_ok();
    }
    clean
}

/// A running program cannot delete its own file, so Windows' command line does it once this one has ended.
fn vanish(me: &Path) {
    let Some(system) = base("SystemRoot").map(|r| r.join("System32")) else { return };
    // The path goes in by the environment, so nothing in it is taken for a command. From the folder of Windows, as
    // `ping` would otherwise be looked for beside the program first, where anything may have been downloaded.
    let _ = Command::new(system.join("cmd.exe"))
        .raw_arg(r#"/d /v:off /c for /l %i in (1,1,30) do @if exist "%ULTRA_GONE%" (ping -n 2 127.0.0.1 >nul & del /f /q "%ULTRA_GONE%")"#)
        .env("ULTRA_GONE", me.to_string_lossy().trim_start_matches(r"\\?\"))
        .current_dir(&system)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_stay_unless_asked() {
        let (r, l) = (Path::new(r"C:\R"), Path::new(r"C:\L"));
        let some = doomed(Some(r), Some(l), false);
        assert!(some.contains(&r.join(r"Ultra Accessories\lock.dat")) && some.contains(&l.join(r"Ultra Accessories\dictation")));
        assert!(!some.contains(&r.join("Ultra Accessories")) && !some.contains(&l.join("Ultra Accessories")));
        // History and shortcuts are the user's.
        assert!(!some.iter().any(|p| p.ends_with("clipboard") || p.ends_with("shortcuts")));
        let all = doomed(Some(r), Some(l), true);
        assert!(all.contains(&r.join("Ultra Accessories")) && all.contains(&l.join("Ultra Accessories")));
        // Nothing but ours, whatever the environment says.
        for p in some.iter().chain(&all) {
            assert!(p.to_string_lossy().to_lowercase().contains("ultra"), "{p:?}");
        }
        assert!(doomed(None, None, true).is_empty());
    }
}
