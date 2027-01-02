//! Ultra Widgets: widgets on the desktop, described without any code. See README.md and FORMAT.md.
#![cfg_attr(not(windows), allow(dead_code))]
mod apps;
mod art;
mod config;
mod data;
mod defs;
mod devices;
mod digits;
mod events;
mod forecast;
mod format;
#[allow(dead_code)]
#[path = "../../bar/src/ics.rs"]
mod ics;
mod layout;
mod names;
mod place;
mod places;
mod reminders;
mod sample;
mod usage;

#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../bar/src/draw.rs"]
mod draw;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/gfx.rs"]
mod gfx;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../bar/src/icons.rs"]
mod icons;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/capture.rs"]
mod capture;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/slide.rs"]
mod slide;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../bar/src/surface.rs"]
mod surface;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../ui/controls.rs"]
mod controls;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../ui/field.rs"]
mod field;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../ui/pointer.rs"]
mod pointer;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../bar/src/links.rs"]
mod links;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../bar/src/weather.rs"]
mod weather;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/system.rs"]
mod system;
#[cfg(windows)]
mod accent_windows;
#[path = "../../ui/accent.rs"]
mod accent;
#[cfg(windows)]
mod app;
#[cfg(windows)]
mod desk;
#[cfg(windows)]
mod home;
#[cfg(windows)]
mod layer;
#[cfg(windows)]
mod live;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/media.rs"]
mod media;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/lyrics.rs"]
mod lyrics;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../drop/src/account/web.rs"]
mod web;
#[cfg(windows)]
mod paint;
#[cfg(windows)]
mod panel;
#[cfg(windows)]
mod screen;
#[cfg(windows)]
mod sources;
#[cfg(windows)]
mod wall;

#[cfg(windows)]
pub use app::{data_dir, log, main};
#[cfg(all(windows, feature = "shots"))]
mod shots;

