//! Text files in tabs. In the single exe it is `UltraAccessories.exe --text [paths]`.
pub mod encode;
pub mod json;
pub mod markdown;
pub mod session;
pub mod shape;
mod types;
pub mod xml;
pub mod yaml;

#[cfg(windows)]
pub mod defaults;
#[cfg(windows)]
mod window;
#[cfg(windows)]
pub use types::on;
#[cfg(windows)]
pub use window::{main, slovak};
