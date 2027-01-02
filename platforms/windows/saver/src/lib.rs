//! Ultra Saver: words of the song that plays, large over the whole screen, when nobody is at the computer. See README.md.
#![cfg_attr(not(windows), allow(dead_code))]
mod words;
#[cfg(windows)]
mod app;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/audio.rs"]
mod audio;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/gfx.rs"]
mod gfx;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/lyrics.rs"]
mod lyrics;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/media.rs"]
mod media;
#[cfg(windows)]
mod paint;
#[cfg(windows)]
mod scene;
#[cfg(all(windows, feature = "shots"))]
mod shots;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../island/src/slide.rs"]
mod slide;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "../../drop/src/account/web.rs"]
mod web;

#[cfg(windows)]
pub use app::main;
#[cfg(windows)]
use app::log;
