//! From the start of the part to the finished picture.
use crate::{
    accent,
    config::{with, After, Config},
    draw, ocr, output,
    overlay::{self, Choice, Sounds, Start},
    paint::Picture,
    pick::{Area, Done, Mode},
    record::{self, What},
    screen, words,
};
use std::{
    ffi::OsStr,
    io::Write,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Globalization::GetUserDefaultLocaleName,
        Graphics::Dwm::DwmFlush,
        System::Com::*,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

pub fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn log(s: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("shots.log")) {
        let _ = writeln!(f, "{s}");
    }
}

static SLOVAK: AtomicBool = AtomicBool::new(false);
pub fn slovak() -> bool {
    SLOVAK.load(Ordering::Relaxed)
}
pub fn t(sk: &'static str, en: &'static str) -> &'static str {
    if slovak() { sk } else { en }
}
fn set_language(lang: &str) {
    let mut b = [0u16; 85];
    unsafe { GetUserDefaultLocaleName(&mut b) };
    SLOVAK.store(lang == "sk" || lang != "en" && b[0] == b's' as u16 && b[1] == b'k' as u16, Ordering::Relaxed);
}

/// The colour chosen in our settings, else that of Windows.
fn accent_color(cfg: &str) -> Option<[u8; 3]> {
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    accent::chosen(cfg).or_else(|| {
        let c = UISettings::new().ok()?.GetColorValue(UIColorType::Accent).ok()?;
        Some([c.R, c.G, c.B])
    })
}

fn take(mode: Mode, film: bool, now: bool, cfg: &Config) -> Result<()> {
    let screens = screen::monitors();
    let windows = screen::windows();
    let src = screen::freeze()?;
    let sounds = Sounds { system: cfg.sound, mic: cfg.mic };
    let choice = if mode == Mode::Screen && now {
        let at = screen::pointer();
        Some(Choice { what: Done::Screen(screens.iter().position(|s| s.0.has(at)).unwrap_or(0)), film: film.then_some(sounds) })
    } else {
        // Right under the island, or where it would be.
        let top = if cfg.attached { 40.0 } else { 48.0 };
        overlay::choose(&src, Start { mode, film, sounds, top }, &screens, &windows)?
    };
    let Some(Choice { what, film }) = choice else { return Ok(()) };
    if let Some(s) = film {
        drop(src);
        if s != sounds {
            remember(s);
        }
        return record(what, s, &screens, &windows, cfg);
    }
    let pic = match what {
        Done::Text(a) => return text(&src.crop(a)),
        Done::Area(a) => src.crop(a).solid(),
        Done::Screen(n) => src.crop(screens[n].0).solid(),
        Done::Window(n) => {
            let w = &windows[n];
            let whole = src.crop(w.area);
            // What reaches out of the screen or lies under another window has to be asked for.
            let cut = w.covered || (whole.w, whole.h) != (w.area.w(), w.area.h());
            cut.then(|| screen::alone(w.h)).flatten().unwrap_or(whole).solid().rounded(w.round)
        }
    };
    keep(&pic, cfg)
}
fn record(what: Done, sounds: Sounds, screens: &[(Area, f32)], windows: &[screen::Window], cfg: &Config) -> Result<()> {
    let (what, on) = match what {
        Done::Area(a) | Done::Text(a) => (What::Area(a), a),
        Done::Screen(n) => (What::Screen(screens[n].0), screens[n].0),
        // A game with an anticheat is never asked for anything; its part of the screen is.
        Done::Window(n) if crate::peek::hands_off(&crate::apps::program(windows[n].h)) => (What::Area(windows[n].area), windows[n].area),
        Done::Window(n) => (What::Window(windows[n].h), windows[n].area),
    };
    let near = screens.iter().max_by_key(|s| {
        let c = s.0.cut(on);
        c.w() as i64 * c.h() as i64
    });
    record::run(what, sounds, cfg.fps, *near.ok_or(Error::from(E_FAIL))?, cfg.after != After::Nothing)
}
/// The next video hears the same.
fn remember(s: Sounds) {
    let p = data_dir().join("island.cfg");
    let on = |b: bool| if b { "1" } else { "0" };
    let write = || {
        let old = match std::fs::read_to_string(&p) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            r => r?,
        };
        let part = p.with_extension("cfg.shot");
        std::fs::write(&part, with(&old, &[("video_sound", on(s.system)), ("video_mic", on(s.mic))]))?;
        std::fs::rename(&part, &p)
    };
    if let Err(e) = write() {
        log(&format!("island.cfg: {e}"));
    }
}
/// Copies and saves a picture, then shows it.
fn keep(pic: &Picture, cfg: &Config) -> Result<()> {
    let png = output::png(pic)?;
    if let Err(e) = output::copy(pic, &png) {
        log(&format!("clipboard: {e}"));
    }
    let path = output::save(&png, cfg.save)?;
    let shown = match cfg.after {
        After::Editor => false,
        After::Island => output::tell(output::News::Picture, &path.to_string_lossy()),
        After::Nothing => true,
    };
    if !shown {
        output::start(&[OsStr::new("--shot"), OsStr::new("--edit"), path.as_os_str()]);
    }
    output::tidy();
    Ok(())
}
/// The text of a picture that is there already.
fn read(path: &str) -> Result<()> {
    text(&output::read(&std::fs::read(path)?)?)
}
/// Reads the text of a picture into the clipboard.
fn text(pic: &Picture) -> Result<()> {
    let s = match ocr::read(pic) {
        Ok(l) => words::text(&l),
        Err(e) => {
            log(&format!("reading: {e}"));
            String::new()
        }
    };
    let news = if s.is_empty() {
        output::News::NoText
    } else {
        output::copy_text(&s)?;
        output::News::Text
    };
    if !output::tell(news, &s) && s.is_empty() {
        // Nobody to say it quietly.
        let m = t("V tejto časti sa nenašiel žiadny text.", "No text was found in this part.");
        unsafe { MessageBoxW(None, &HSTRING::from(m), w!("Ultra Accessories"), MB_ICONINFORMATION | MB_SETFOREGROUND) };
    }
    Ok(())
}

fn begin() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()
    }
}
fn run(args: &[String]) -> Result<()> {
    begin()?;
    unsafe {
        // The shortcut once more ends a video, or puts the choosing away.
        if let Some(h) = record::window() {
            return PostMessageW(Some(h), record::message(), WPARAM(2), LPARAM(0));
        }
        if let Ok(h) = FindWindowW(crate::overlay::CLASS, None) {
            return PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    let cfg = std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default();
    if let Some(c) = accent_color(&cfg) {
        draw::set_accent(c);
    }
    // The control center needs a moment to go away.
    if let Some(ms) = args.iter().position(|a| a == "--wait").and_then(|n| args.get(n + 1)?.parse().ok()) {
        std::thread::sleep(Duration::from_millis(std::cmp::min(ms, 3000)));
    }
    // Our glass is left out of pictures of the screen; it lets itself be seen now.
    if crate::snap::announce() {
        for _ in 0..3 {
            let _ = unsafe { DwmFlush() };
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    let has = |n: &str| args.iter().any(|a| a == n);
    take(args.first().and_then(|a| Mode::parse(a)).unwrap_or(Mode::Area), has("--video"), has("--now"), &Config::parse(&cfg))
}

/// What follows `--shot`: `area`, `window`, `screen` or `text`; with `--now` after `screen` nothing is
/// asked; `--video` begins with a video. `--edit <path>` opens the marking up, `--pin <path>` keeps a picture over other windows,
/// `--read <path>` copies its text.
/// `context` is the page of the editor; none where it cannot be shown.
pub fn main(context: impl FnOnce() -> Option<tauri::Context>, args: &[String]) {
    // The parts start each other as they stand in the single exe.
    let args = if args.first().is_some_and(|a| a == "--shot") { &args[1..] } else { args };
    #[cfg(feature = "shots")]
    if let [a, dir, s] = args {
        if a == "--pictures" {
            set_language("sk");
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
            return crate::shots::run(dir, s.parse().unwrap()).unwrap();
        }
    }
    set_language(&Config::parse(&std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default()).lang);
    // The log of the last times; it never grows large.
    if std::fs::metadata(data_dir().join("shots.log")).is_ok_and(|m| m.len() > 60_000) {
        let _ = std::fs::remove_file(data_dir().join("shots.log"));
    }
    std::panic::set_hook(Box::new(|p| log(&format!("crash: {p}"))));
    let r = match args {
        [a, p, ..] if a == "--edit" => {
            if let Some(c) = context() {
                crate::window::edit(c, p);
            }
            Ok(())
        }
        [a, p, ..] if a == "--pin" => begin().and_then(|_| crate::pin::run(p)),
        [a, p, ..] if a == "--read" => begin().and_then(|_| read(p)),
        _ => run(args),
    };
    if let Err(e) = r {
        log(&format!("stopped: {e}"));
    }
}
