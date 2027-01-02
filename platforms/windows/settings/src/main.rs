//! Ultra Accessories: every tool in one program. Each part runs as its own process,
//! so one can crash or restart without the others:
//!
//! - no argument: everything
//! - `--island`: Dynamic Island alone
//! - `--bar`: dock and top bar
//! - `--frames`: corners and buttons of other programs' windows
//! - `--desktop`: positions and order of the icons on the desktop
//! - `--search`: search box for the Windows key
//! - `--switch`: Alt+Tab with one icon for each program
//! - `--files [place or folder]`, `--files --select <path>`: file manager, only while a window of it is open
//! - `--view <path>`: a picture or video, only while a window of it is open
//! - `--text [files]`: text files in tabs, only while its window is open
//! - `--helpers`: small fixes of how Windows behaves
//! - `--archive`: opens or makes one archive for the file manager or the helpers, then ends; the job comes on its input
//! - `--empty-bin`: asks and empties the Recycle Bin, then ends
//! - `--drop [files]`: sends files to devices nearby; `--drop --background` waits hidden for others,
//!   and ends at once where it is switched off
//! - `--shot`: takes a picture of the screen, `--shot --edit <path>` marks one up; ends with its windows
//! - `--lock`: keeps chosen programs locked, and ends at once where none is; `--lock --ask …` asks one question
//! - `--dictate`: typing by voice; ends at once where it is off,
//! - `--saver [--now]`: words of the song that plays over the whole screen while nobody is here; ends at once where it is off
//! - `--widgets [--gallery]`: widgets on the desktop, and the window where they are added; ends at once where
//!   they are switched off
//! - `--settings`: settings window
//! - `--setup`: the first setup. It opens by itself before the first start, and until it is finished nothing else runs
//! - `--autostart`: everything, as Windows starts it at sign-in; `--updated` and `--resume` the same after an update
//! - `--uninstall`: the settings where it is asked; `--uninstall --now [--undo] [--all]` does it, see `uninstall.rs`
//! - `--update --background`, `--now` or `--install`: new versions of this program, see `install.rs`
#![windows_subsystem = "windows"]

mod config;
mod account;
mod lock;
mod modes;
#[cfg(windows)]
#[path = "windows.rs"]
mod os;
#[cfg(not(windows))]
#[path = "stub.rs"]
mod os;
mod settings;
mod update;
#[cfg(windows)]
mod install;
#[cfg(windows)]
mod older;
#[cfg(windows)]
mod uninstall;
#[cfg(all(windows, target_env = "gnu"))]
mod webview2;

/// Starts another part of this program.
fn start(part: &str) -> std::io::Result<()> {
    std::process::Command::new(std::env::current_exe()?).args(part.split(' ')).spawn().map(|_| ())
}

fn main() {
    // The VPN service, and its installation with administrator rights.
    if let Some(code) = ultra_vpn::run() {
        std::process::exit(code);
    }
    // The process with administrator rights for the optimization page; it opens nothing.
    if let Some(code) = ultra_optimize::elevated() {
        std::process::exit(code);
    }
    // TRACE
    #[cfg(windows)]
    if let (true, Some("--trial")) = (cfg!(debug_assertions), std::env::args().nth(1).as_deref()) {
        unsafe { windows::Win32::System::Diagnostics::Debug::SetUnhandledExceptionFilter(Some(fell)) };
        if std::env::args().nth(2).as_deref() == Some("kept") {
            let _ = unsafe { windows::Win32::System::Com::CoIncrementMTAUsage() };
        }
        for n in 0..400 {
            let t = std::thread::spawn(|| {
                os::viewer(true);
                os::text(true);
            });
            ultra_desktop::remember();
            let _ = t.join();
            if n % 50 == 0 {
                eprintln!("round {n}");
            }
        }
        eprintln!("trial over");
        return;
    }
    // Threads that never ask for COM borrow the apartment of those that do. Without this it goes away with the last of
    // them, under the feet of who still uses it: now and then the program fell like that as it started.
    #[cfg(windows)]
    let _ = unsafe { windows::Win32::System::Com::CoIncrementMTAUsage() };
    match std::env::args().nth(1).as_deref() {
        Some("--settings") => {
            #[cfg(windows)]
            if !os::webview() {
                return;
            }
            settings::main()
        }
        Some("--setup") => first(),
        #[cfg(windows)]
        Some("--bar") => ultra_bar::main(&["--bar"], &std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--frames") => ultra_frames::main(&["--frames"], &std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--desktop") => ultra_desktop::main(&["--desktop"], &std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--archive") => std::process::exit(ultra_archive::worker::main()),
        #[cfg(windows)]
        Some("--helpers") => ultra_helpers::main(&std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--search") => ultra_search::main(&std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--switch") => ultra_switch::main(&std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--files") if !os::webview() => {}
        #[cfg(windows)]
        Some("--files") => ultra_files::main(tauri::generate_context!("../files/tauri.conf.json"), &std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--view") => ultra_viewer::main(|| os::webview().then(|| tauri::generate_context!("../viewer/tauri.conf.json")), &std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--text") => ultra_text::main(|| os::webview().then(|| tauri::generate_context!("../text/tauri.conf.json")), &std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--shot") => ultra_shots::main(|| os::webview().then(|| tauri::generate_context!("../shots/tauri.conf.json")), &std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--empty-bin") => ultra_trash::main(&std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--tasks") => ultra_tasks::main(&std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--dictate") => ultra_dictate::main(&std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--drop") => ultra_drop::main(&std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--lock") => std::process::exit(ultra_lock::main(&std::env::args().skip(2).collect::<Vec<_>>())),
        #[cfg(windows)]
        Some("--saver") => ultra_saver::main(&std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--widgets") => ultra_widgets::main(&["--widgets"], &std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--update") => install::main(&std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--uninstall") => uninstall::main(&std::env::args().skip(2).collect::<Vec<_>>()),
        #[cfg(windows)]
        Some("--island") => island(),
        #[cfg(windows)]
        how => {
            if settings::setup_ahead() {
                return first();
            }
            // A settings window left open by an older version would come up instead of the new one.
            if cfg!(debug_assertions) {
                unsafe { windows::Win32::System::Diagnostics::Debug::SetUnhandledExceptionFilter(Some(fell)) };
            }
            step("close_settings");
            os::close_settings();
            step("autostart");
            os::refresh_autostart();
            step("enter");
            uninstall::enter();
            step("device");
            // This computer gets its name and key for others once; a new user's setup has done it already.
            if ultra_drop::device::look().id.is_empty() {
                std::thread::spawn(|| {
                    step("device begins");
                    if let Err(e) = ultra_drop::device::me() {
                        eprintln!("device: {e}");
                    }
                    step("device ends");
                });
            }
            // Windows learns where this version is, for pictures, videos and texts the user has given to us.
            std::thread::spawn(|| {
                step("viewer begins");
                os::viewer(ultra_viewer::on());
                step("text begins");
                os::text(ultra_text::on());
                step("text ends");
            });
            step("remember");
            // Before the bar takes its strip and Windows moves icons out of it.
            ultra_desktop::remember();
            step("parts");
            // First, so that locked programs that start with Windows are not open for long.
            let _ = start("--lock");
            let _ = start("--desktop");
            let _ = start("--bar");
            let _ = start("--frames");
            let _ = start("--search");
            let _ = start("--switch");
            let _ = start("--helpers");
            let _ = start("--drop --background");
            let _ = start("--widgets");
            let _ = start("--dictate");
            let _ = start("--saver");
            let _ = start("--update --background");
            // The installation was asked for in the settings, so they come back and say what is new.
            if matches!(how, Some("--updated" | "--resume")) {
                let _ = start("--settings about");
            }
            step("older");
            // Files left open by the version before give way to this one.
            let older = std::thread::spawn(|| older::replace(|| drop(start("--files home"))));
            if settings::on("island") {
                island();
            } else if !matches!(how, Some("--autostart" | "--updated" | "--resume")) && !settings::on("bar") && !settings::on("dock") {
                // Nothing of ours is on the screen, so this is the way back to the settings.
                settings::main();
            } else {
                let _ = older.join();
            }
        }
        #[cfg(not(windows))]
        _ => {}
    }
}

/// TRACE
fn step(s: &str) {
    if cfg!(debug_assertions) {
        eprintln!("{} {:?} {s}", std::process::id(), std::thread::current().id());
    }
}
#[cfg(windows)]
unsafe extern "system" fn fell(p: *const windows::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS) -> i32 {
    use windows::{core::PCWSTR, Win32::{Foundation::HMODULE, System::LibraryLoader::*}};
    extern "system" {
        fn RtlCaptureStackBackTrace(skip: u32, n: u32, to: *mut *mut core::ffi::c_void, hash: *mut u32) -> u16;
    }
    unsafe {
        let place = |a: usize| {
            let (mut m, mut b) = (HMODULE::default(), [0u16; 260]);
            let _ = GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, PCWSTR(a as _), &mut m);
            let n = GetModuleFileNameW(Some(m), &mut b) as usize;
            let name = if m.is_invalid() { "nowhere".into() } else { String::from_utf16_lossy(&b[..n]) };
            format!("{}+{:x}", name.rsplit('\\').next().unwrap_or_default(), a.wrapping_sub(m.0 as usize))
        };
        let r = &*(*p).ExceptionRecord;
        eprintln!("FELL {:?} {:x} at {} {:x?}", std::thread::current().id(), r.ExceptionCode.0, place(r.ExceptionAddress as usize), &r.ExceptionInformation[..2]);
        let mut f = [std::ptr::null_mut(); 48];
        let n = RtlCaptureStackBackTrace(0, 48, f.as_mut_ptr(), std::ptr::null_mut()) as usize;
        for a in &f[..n] {
            eprintln!("  {}", place(*a as usize));
        }
        eprintln!("{}", std::backtrace::Backtrace::force_capture());
    }
    0
}

/// The first setup, a window like the settings.
fn first() {
    #[cfg(windows)]
    if !os::webview() {
        return;
    }
    settings::setup()
}

/// Choosing Quit in the island's menu ends all parts.
#[cfg(windows)]
fn island() {
    if ultra_island::main() {
        os::close_settings();
        os::close_parts();
    }
}
