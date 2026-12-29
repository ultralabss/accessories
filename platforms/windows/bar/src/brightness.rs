//! Brightness of the main screen: of a monitor over its cable (DDC/CI), of a laptop's own screen
//! through its driver. Monitors answer slowly, so all of it happens on its own thread.
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::{
    core::w,
    Win32::{
        Devices::Display::*,
        Foundation::*,
        Graphics::Gdi::*,
        Storage::FileSystem::*,
        System::IO::DeviceIoControl,
        UI::WindowsAndMessaging::PostMessageW,
    },
};

pub enum Cmd {
    Look,
    /// 0..1
    Set(f32),
}

enum Screen {
    Monitor(HANDLE, u32, u32),
    /// The driver behind `\\.\LCD`.
    Laptop(HANDLE),
}
// From ntddvdeo.h.
const QUERY: u32 = 0x0023_0498;
const SET: u32 = 0x0023_049C;

impl Screen {
    fn find() -> Option<Screen> {
        unsafe {
            let m = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
            let mut n = 0;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(m, &mut n).is_ok() && n > 0 {
                let mut list = vec![PHYSICAL_MONITOR::default(); n as usize];
                if GetPhysicalMonitorsFromHMONITOR(m, &mut list).is_ok() {
                    let mut found = None;
                    for p in list {
                        let (h, mut a, mut v, mut b) = (p.hPhysicalMonitor, 0, 0, 0);
                        if found.is_none() && GetMonitorBrightness(h, &mut a, &mut v, &mut b) != 0 && b > a {
                            found = Some(Screen::Monitor(h, a, b));
                        } else {
                            let _ = DestroyPhysicalMonitors(&[p]);
                        }
                    }
                    if found.is_some() {
                        return found;
                    }
                }
            }
            let h = CreateFileW(w!(r"\\.\LCD"), GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
            let s = Screen::Laptop(h);
            s.get().map(|_| s)
        }
    }
    fn get(&self) -> Option<f32> {
        unsafe {
            match self {
                Screen::Monitor(h, a, b) => {
                    let (mut x, mut v, mut y) = (0, 0, 0);
                    (GetMonitorBrightness(*h, &mut x, &mut v, &mut y) != 0).then(|| v.saturating_sub(*a) as f32 / (b - a) as f32)
                }
                Screen::Laptop(h) => {
                    // Which of the two counts, on mains and on battery, all in percent.
                    let (mut v, mut n) = ([0u8; 3], 0);
                    DeviceIoControl(*h, QUERY, None, 0, Some(v.as_mut_ptr() as _), 3, Some(&mut n), None).ok()?;
                    (n >= 3).then(|| if v[0] == 1 { v[2] } else { v[1] } as f32 / 100.0)
                }
            }
        }
    }
    fn set(&self, v: f32) -> bool {
        unsafe {
            match self {
                Screen::Monitor(h, a, b) => SetMonitorBrightness(*h, a + ((b - a) as f32 * v).round() as u32) != 0,
                Screen::Laptop(h) => {
                    let p = (v * 100.0).round() as u8;
                    let mut n = 0;
                    DeviceIoControl(*h, SET, Some([3u8, p, p].as_ptr() as _), 3, None, 0, Some(&mut n), None).is_ok()
                }
            }
        }
    }
}
impl Drop for Screen {
    fn drop(&mut self) {
        let _ = match self {
            Screen::Monitor(h, ..) => unsafe { DestroyPhysicalMonitor(*h) },
            Screen::Laptop(h) => unsafe { CloseHandle(*h) },
        };
    }
}

/// Of many movements of the slider only the last one counts.
fn latest(first: Cmd, rx: &Receiver<Cmd>) -> Cmd {
    rx.try_iter().fold(first, |a, b| if let (Cmd::Set(_), Cmd::Look) = (&a, &b) { a } else { b })
}

/// Posts `msg` with thousandths as WPARAM, or `usize::MAX` for a screen that cannot be set.
pub fn start(owner: HWND, msg: u32) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        let mut screen: Option<Screen> = None;
        while let Ok(c) = rx.recv() {
            match latest(c, &rx) {
                Cmd::Look => {
                    // Screens come and go, and then the old handle no longer answers.
                    let mut v = screen.as_ref().and_then(|s| s.get());
                    if v.is_none() {
                        screen = Screen::find();
                        v = screen.as_ref().and_then(|s| s.get());
                    }
                    // For a look at the slider where there is no monitor.
                    let v = v.or((cfg!(feature = "shots") && std::env::var_os("ULTRA_TEST_BRIGHT").is_some()).then_some(0.0));
                    let v = v.map_or(usize::MAX, |v| (v * 1000.0) as usize);
                    let _ = unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(v), LPARAM(0)) };
                }
                Cmd::Set(v) => {
                    if !screen.as_ref().is_some_and(|s| s.set(v)) {
                        crate::log("brightness could not be set");
                        screen = None;
                    }
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_movement_counts() {
        let (tx, rx) = channel();
        for v in [0.2, 0.3, 0.9] {
            tx.send(Cmd::Set(v)).unwrap();
        }
        tx.send(Cmd::Look).unwrap();
        assert!(matches!(latest(Cmd::Look, &rx), Cmd::Set(v) if v == 0.9));
        assert!(matches!(latest(Cmd::Look, &rx), Cmd::Look));
    }
}
