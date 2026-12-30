//! Pictures and videos. In the single exe it is `UltraAccessories.exe --view <path>`.
pub mod model;
mod types;

#[cfg(windows)]
pub mod defaults;
#[cfg(windows)]
mod media;
#[cfg(windows)]
mod window;
#[cfg(windows)]
pub use types::on;
#[cfg(windows)]
pub use window::{main, slovak};
