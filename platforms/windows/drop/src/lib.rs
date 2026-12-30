//! uDrop: sends files to devices on the same network that run our app, and with a page
//! for phones without it. See README.md.

pub mod account;
pub mod device;
pub mod engine;
mod http;
mod names;
mod tls;
#[allow(dead_code)]
#[path = "../../trash/src/words.rs"]
mod units;
pub mod web;
mod wire;

#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/capture.rs"]
mod capture;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../settings/src/config.rs"]
mod config;
#[cfg(windows)]
#[path = "../../ui/accent.rs"]
mod accent;
#[cfg(windows)]
#[path = "../../ui/controls.rs"]
mod controls;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../bar/src/draw.rs"]
mod draw;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/gfx.rs"]
mod gfx;
#[cfg(windows)]
mod icons;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../bar/src/icons.rs"]
mod lucide;
#[cfg(windows)]
mod net;
#[cfg(windows)]
mod panel;
#[cfg(windows)]
#[path = "../../ui/pointer.rs"]
mod pointer;
#[cfg(all(windows, feature = "shots"))]
mod shots;
#[cfg(windows)]
mod system;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/slide.rs"]
mod slide;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../bar/src/surface.rs"]
mod surface;
#[cfg(windows)]
mod view;
#[cfg(any(windows, test))]
#[cfg_attr(not(windows), allow(unused_imports))]
mod words;

#[cfg(windows)]
pub use panel::main;
#[cfg(windows)]
pub(crate) use system::{data_dir, log};
#[cfg(not(windows))]
#[allow(dead_code)]
pub(crate) fn log(_: &str) {}
