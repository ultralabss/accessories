//! Ultra Shots: a picture of an area, a window or the whole screen, marking it up, and the text in
//! it. In the single exe it is `UltraAccessories.exe --shot`. See README.md.
#![cfg_attr(not(windows), allow(dead_code))]
mod card;
mod config;
mod paint;
mod pick;
mod track;
mod words;

#[cfg(windows)]
#[path = "../../ui/accent.rs"]
mod accent;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../bar/src/apps.rs"]
mod apps;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/capture.rs"]
mod capture;
#[cfg(windows)]
#[path = "../../ui/controls.rs"]
mod controls;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../bar/src/draw.rs"]
mod draw;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/fullscreen.rs"]
mod fullscreen;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/gfx.rs"]
mod gfx;
#[cfg(windows)]
#[path = "../../bar/src/icons.rs"]
#[allow(dead_code)]
mod icons;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../bar/src/peek.rs"]
mod peek;
#[cfg(windows)]
#[path = "../../ui/pointer.rs"]
mod pointer;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/slide.rs"]
mod slide;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/snap.rs"]
mod snap;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../bar/src/surface.rs"]
mod surface;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod encode;
#[cfg(windows)]
mod ocr;
#[cfg(windows)]
mod output;
#[cfg(windows)]
mod overlay;
#[cfg(windows)]
mod pics;
#[cfg(windows)]
mod pin;
#[cfg(windows)]
mod record;
#[cfg(windows)]
mod screen;
#[cfg(all(windows, feature = "shots"))]
mod shots;
#[cfg(windows)]
mod sound;
#[cfg(windows)]
mod stand;
#[cfg(windows)]
mod tools;
#[cfg(windows)]
mod window;

#[cfg(windows)]
pub use app::main;
#[cfg(windows)]
pub use ocr::{add_slovak, reads};
#[cfg(windows)]
use app::{data_dir, log, slovak, t};

/// What `peek.rs` needs of the bar's file of this name.
#[cfg(windows)]
mod block {
    use windows::Win32::{Foundation::*, Graphics::Dwm::*, UI::WindowsAndMessaging::*};
    /// A window without its invisible borders.
    pub fn frame(h: HWND) -> RECT {
        let mut r = RECT::default();
        unsafe {
            if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() || r == RECT::default() {
                let _ = GetWindowRect(h, &mut r);
            }
        }
        r
    }
}
