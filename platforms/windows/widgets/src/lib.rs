//! Ultra Widgets: widgets on the desktop, described without any code. See README.md and FORMAT.md.
#![cfg_attr(not(windows), allow(dead_code))]
mod data;
mod defs;
mod forecast;
mod format;
mod layout;
mod names;
mod place;
mod sample;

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
mod paint;
#[cfg(all(windows, feature = "shots"))]
mod shots;

#[cfg(windows)]
pub fn log(_: &str) {}
#[cfg(windows)]
pub fn data_dir() -> std::path::PathBuf { ".".into() }
#[cfg(windows)]
pub fn main(_: &[&str], args: &[String]) {
    #[cfg(feature = "shots")]
    if args.first().is_some_and(|a| a == "--shots") {
        return shots::run(&args[1]).unwrap();
    }
}
