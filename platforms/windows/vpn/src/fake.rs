//! Stands in for `tunnel.rs` with the feature `fake`: nothing changes in the network.
//! A server at port 1 never answers, one named `missing.test` does not exist.
use crate::{model::*, sys::*, wireguard::Traffic};
use std::{net::SocketAddr, thread::sleep, time::{Duration, Instant}};

pub struct Tunnel(Instant, bool);
impl Tunnel {
    pub fn resolve(p: &Profile) -> Result<Vec<SocketAddr>, Trouble> {
        if p.peers[0].endpoint.starts_with("missing.test") { Err(Trouble::Name) } else { Ok(vec![]) }
    }
    pub fn up(p: &Profile, _: &[SocketAddr]) -> Res<Tunnel> {
        sleep(Duration::from_millis(600));
        Ok(Tunnel(Instant::now(), !p.peers[0].endpoint.ends_with(":1")))
    }
    pub fn traffic(&self) -> Option<Traffic> {
        let ms = self.0.elapsed().as_millis() as u64;
        Some(if self.1 && ms > 800 { Traffic { sent: ms * 40, received: ms * 900, handshake: crate::service::now() } } else { Traffic::default() })
    }
    pub fn settle(&self, _: &Profile) {}
}
