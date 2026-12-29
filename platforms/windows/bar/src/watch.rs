//! Notes when the main thread stands still or the program keeps the processor busy, and where.
//!
//! The guard, see `taskbar.rs`, ends a dock that no longer answers. Without this the log would not
//! say what it was waiting for.
use std::{
    sync::{
        atomic::{AtomicU32, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{CloseHandle, FILETIME},
    System::Diagnostics::ToolHelp::*,
    System::Threading::{GetCurrentProcess, GetCurrentThreadId, GetProcessTimes, GetThreadTimes, OpenThread, THREAD_QUERY_LIMITED_INFORMATION},
};

/// What the main thread is at, a detail, and since when; none while it waits for something to do.
static AT: Mutex<Option<(&str, u32, Instant)>> = Mutex::new(None);

/// Pictures drawn since the last look, for the bar, the dock, the previews, the panels, submenus and the menu of the desktop with its submenu.
static DRAWN: [AtomicU32; 7] = [const { AtomicU32::new(0) }; 7];
pub fn drew(n: usize) {
    DRAWN[n].fetch_add(1, Ordering::Relaxed);
}

pub fn at(step: &'static str, detail: u32) {
    *AT.lock().unwrap_or_else(|e| e.into_inner()) = Some((step, detail, Instant::now()));
}
pub fn idle() {
    *AT.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn seconds(kernel: FILETIME, user: FILETIME) -> f64 {
    [kernel, user].iter().map(|t| ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64) as f64 / 1e7).sum()
}
/// Processor time of the main thread and of all threads.
fn used(main: windows::Win32::Foundation::HANDLE) -> (f64, f64) {
    let (mut a, mut b, mut k, mut u) = Default::default();
    unsafe {
        let one = GetThreadTimes(main, &mut a, &mut b, &mut k, &mut u).map_or(0.0, |_| seconds(k, u));
        let all = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u).map_or(0.0, |_| seconds(k, u));
        (one, all)
    }
}

fn threads() -> u32 {
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return 0 };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more && e.th32ProcessID != std::process::id() {
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
        if more { e.cntThreads } else { 0 }
    }
}

/// To be called on the main thread.
pub fn start() {
    let id = unsafe { GetCurrentThreadId() };
    std::thread::spawn(move || {
        let Ok(main) = (unsafe { OpenThread(THREAD_QUERY_LIMITED_INFORMATION, false, id) }) else { return };
        // The step it was found stuck in, and the processor time by then.
        let mut stuck: Option<(Instant, (f64, f64))> = None;
        let (mut from, mut was, mut quiet) = (Instant::now(), used(main), Instant::now());
        let (mut most, mut count_at) = (0, Instant::now() + Duration::from_secs(30));
        loop {
            std::thread::sleep(Duration::from_secs(1));
            if Instant::now() >= count_at {
                count_at = Instant::now() + Duration::from_secs(120);
                let n = threads();
                if most == 0 || n > most + 40 {
                    crate::log(&format!("{n} threads"));
                    most = n;
                }
            }
            let now = *AT.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((since, cpu)) = stuck {
                if now.is_none_or(|n| n.2 != since) {
                    let end = used(main);
                    crate::log(&format!("goes on after {:.0} s, processor time {:.1} s here, {:.1} s in all", since.elapsed().as_secs_f32(), end.0 - cpu.0, end.1 - cpu.1));
                    stuck = None;
                }
            } else if let Some((step, detail, since)) = now.filter(|n| n.2.elapsed() > Duration::from_secs(3)) {
                crate::log(&format!("stands still for 3 s at: {step} {detail:#x}"));
                stuck = Some((since, used(main)));
            }
            let span = from.elapsed().as_secs_f64();
            if span >= 10.0 {
                let end = used(main);
                let (one, all) = ((end.0 - was.0) / span, (end.1 - was.1) / span);
                let drawn = DRAWN.each_ref().map(|d| d.swap(0, Ordering::Relaxed));
                // Little while nobody does anything is worth knowing too.
                if all > 0.08 && Instant::now() >= quiet {
                    crate::log(&format!("busy: {all:.2} processor cores for {span:.0} s, {one:.2} of them the main thread, pictures {drawn:?}"));
                    quiet = Instant::now() + Duration::from_secs(300);
                }
                (from, was) = (Instant::now(), end);
            }
        }
    });
}
