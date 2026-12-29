//! WireGuard client: a small service holds the tunnel, the menus ask it over a pipe.
//!
//! - `--vpn install <SID>`: with administrator rights; copies the program, sets up the service for that account
//! - `--vpn remove`: with administrator rights; removes the service, the stored VPNs and all traces
//! - `--vpn service`: started by Windows only

#![cfg_attr(feature = "fake", allow(dead_code))]

pub mod model;

#[cfg(windows)]
pub mod client;
#[cfg(windows)]
mod filter;
#[cfg(windows)]
mod install;
#[cfg(windows)]
mod others;
#[cfg(windows)]
mod pipe;
#[cfg(windows)]
mod service;
#[cfg(windows)]
mod store;
#[cfg(windows)]
mod sys;
#[cfg(all(windows, not(feature = "fake")))]
mod tunnel;
#[cfg(all(windows, feature = "fake"))]
#[path = "fake.rs"]
mod tunnel;
#[cfg(windows)]
mod wireguard;
#[cfg(all(windows, feature = "fake"))]
mod try_out;
#[cfg(all(windows, feature = "fake"))]
mod fake_wireguard;
#[cfg(all(windows, feature = "fake"))]
pub use try_out::try_out;

pub const LICENSE: &str = include_str!("../wireguard/LICENSE.txt");

/// Handles the arguments above; to be called before anything else in `main`. The result is the exit code.
#[cfg(windows)]
pub fn run() -> Option<i32> {
    let mut args = std::env::args().skip(1);
    let first = args.next();
    #[cfg(feature = "fake")]
    if let Some(a) = first.as_deref().filter(|a| a.ends_with("tunnelservice")) {
        return Some(fake_wireguard::run(a, &args.next().unwrap_or_default()).is_err() as i32);
    }
    if first.as_deref() != Some("--vpn") {
        return None;
    }
    Some(match (args.next().as_deref(), args.next()) {
        (Some("install"), Some(sid)) => install::finish(install::install(&sid)),
        (Some("remove"), _) => install::finish(install::remove()),
        (Some("service"), _) => service::main(),
        _ => 2,
    })
}
#[cfg(not(windows))]
pub fn run() -> Option<i32> {
    None
}
