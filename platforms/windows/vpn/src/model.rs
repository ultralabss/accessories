//! A VPN as the user fills it in, as it is stored, and what the service and the menus say to each other.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::{
    fmt,
    net::{IpAddr, SocketAddr},
};
use zeroize::{Zeroize, Zeroizing};

/// A secret key; never printed and wiped from memory after use.
#[derive(Clone, PartialEq, Eq)]
pub struct Key(pub [u8; 32]);
impl Key {
    pub fn parse(s: &str) -> Option<Key> {
        let mut v = STANDARD.decode(s.trim()).ok()?;
        let k = <[u8; 32]>::try_from(v.as_slice()).ok().map(Key);
        v.zeroize();
        k
    }
    pub fn text(&self) -> String {
        STANDARD.encode(self.0)
    }
    pub fn random() -> Key {
        let mut k = [0; 32];
        getrandom::fill(&mut k).expect("random numbers from the system");
        // Clamped like the keys WireGuard's own tools make.
        k[0] &= 248;
        k[31] = (k[31] & 127) | 64;
        Key(k)
    }
    /// The public key that belongs to this private key.
    pub fn public(&self) -> String {
        STANDARD.encode(x25519_dalek::PublicKey::from(&x25519_dalek::StaticSecret::from(self.0)).as_bytes())
    }
}
impl Drop for Key {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}
impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Key(…)")
    }
}
impl Serialize for Key {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.text())
    }
}
impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Key, D::Error> {
        let mut s = String::deserialize(d)?;
        let k = Key::parse(&s).ok_or_else(|| serde::de::Error::custom("key"));
        s.zeroize();
        k
    }
}

/// An address with the length of its network, such as `10.0.0.2/32`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Net {
    pub ip: IpAddr,
    pub len: u8,
}
impl Net {
    pub fn parse(s: &str) -> Option<Net> {
        let (ip, len) = s.trim().split_once('/').map_or((s.trim(), None), |(a, b)| (a, Some(b)));
        let ip: IpAddr = ip.parse().ok()?;
        let max = if ip.is_ipv4() { 32 } else { 128 };
        let len = match len {
            Some(l) if l.bytes().all(|b| b.is_ascii_digit()) => l.parse().ok().filter(|l| *l <= max)?,
            Some(_) => return None,
            None => max,
        };
        Some(Net { ip, len })
    }
    /// The network without the bits of a single machine.
    pub fn base(self) -> Net {
        let ip = match self.ip {
            IpAddr::V4(a) => IpAddr::V4((u32::from(a) & u32::MAX.checked_shl(32 - self.len as u32).unwrap_or(0)).into()),
            IpAddr::V6(a) => IpAddr::V6((u128::from(a) & u128::MAX.checked_shl(128 - self.len as u32).unwrap_or(0)).into()),
        };
        Net { ip, len: self.len }
    }
}
impl fmt::Display for Net {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}/{}", self.ip, self.len)
    }
}
impl Serialize for Net {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for Net {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Net, D::Error> {
        Net::parse(&String::deserialize(d)?).ok_or_else(|| serde::de::Error::custom("network"))
    }
}

/// The server at the other end.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Peer {
    pub key: String,
    pub preshared: Option<Key>,
    /// Name or address, and port.
    pub endpoint: String,
    pub allowed: Vec<Net>,
    pub keepalive: u16,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub key: Key,
    pub address: Vec<Net>,
    pub dns: Vec<IpAddr>,
    /// 0: from the connection below.
    pub mtu: u16,
    /// The form makes one; files made elsewhere can bring more.
    pub peers: Vec<Peer>,
}
impl Profile {
    /// Whether all traffic of a kind goes through the tunnel, in one piece or in two halves.
    pub fn full(&self, v6: bool) -> bool {
        let has = |s: &str| self.peers.iter().flat_map(|p| &p.allowed).any(|n| Some(n.base()) == Net::parse(s));
        if v6 { has("::/0") || (has("::/1") && has("8000::/1")) } else { has("0.0.0.0/0") || (has("0.0.0.0/1") && has("128.0.0.0/1")) }
    }
    pub fn summary(&self) -> Summary {
        let p = self.peers.first();
        let list = |n: &[Net]| n.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ");
        Summary {
            id: self.id.clone(),
            name: self.name.clone(),
            public_key: self.key.public(),
            address: list(&self.address),
            dns: self.dns.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(", "),
            mtu: self.mtu,
            server_key: p.map(|p| p.key.clone()).unwrap_or_default(),
            has_preshared: p.is_some_and(|p| p.preshared.is_some()),
            endpoint: p.map(|p| p.endpoint.clone()).unwrap_or_default(),
            allowed: p.map(|p| list(&p.allowed)).unwrap_or_default(),
            keepalive: p.map_or(0, |p| p.keepalive),
            full: self.full(false),
        }
    }
}

/// What the menus may know about a stored VPN: everything but its secrets.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Default)]
pub struct Summary {
    pub id: String,
    pub name: String,
    pub public_key: String,
    pub address: String,
    pub dns: String,
    pub mtu: u16,
    pub server_key: String,
    pub has_preshared: bool,
    pub endpoint: String,
    pub allowed: String,
    pub keepalive: u16,
    /// All of the internet goes through it.
    pub full: bool,
}

/// The form as typed.
#[derive(Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Draft {
    /// Empty for a new VPN.
    pub id: String,
    pub name: String,
    /// Empty keeps the stored one.
    pub private_key: Zeroizing<String>,
    pub address: String,
    pub dns: String,
    pub server_key: String,
    /// Empty keeps the stored one, `-` removes it.
    pub preshared: Zeroizing<String>,
    pub endpoint: String,
    pub allowed: String,
    pub keepalive: String,
    pub mtu: String,
}
pub const EVERYTHING: &str = "0.0.0.0/0, ::/0";
impl Draft {
    /// An empty form with a fresh key and the usual values.
    pub fn fresh() -> Draft {
        Draft { private_key: Key::random().text().into(), allowed: EVERYTHING.into(), dns: "1.1.1.1".into(), keepalive: "25".into(), ..Default::default() }
    }
    pub fn edit(s: &Summary) -> Draft {
        let num = |n: u16| if n == 0 { String::new() } else { n.to_string() };
        Draft {
            id: s.id.clone(),
            name: s.name.clone(),
            address: s.address.clone(),
            dns: s.dns.clone(),
            server_key: s.server_key.clone(),
            endpoint: s.endpoint.clone(),
            allowed: s.allowed.clone(),
            keepalive: num(s.keepalive),
            mtu: num(s.mtu),
            ..Default::default()
        }
    }
    /// The public key of the private key in the form, to be given to the server.
    pub fn public_key(&self) -> Option<String> {
        Key::parse(&self.private_key).map(|k| k.public())
    }

    /// The finished VPN, or every field that has to be corrected. `old` is the stored one with this id.
    pub fn check(&self, old: Option<&Profile>) -> Result<Profile, Vec<Field>> {
        let mut bad = vec![];
        let mut must = |ok: bool, f: Field| if !ok { bad.push(f) };
        let nets = |s: &str| list(s).map(Net::parse).collect::<Option<Vec<_>>>();

        let name: String = self.name.trim().chars().filter(|c| !c.is_control()).take(40).collect();
        must(!name.is_empty(), Field::Name);
        let key = if self.private_key.trim().is_empty() { old.map(|o| o.key.clone()) } else { Key::parse(&self.private_key) };
        must(key.is_some(), Field::PrivateKey);
        let address = nets(&self.address).filter(|a| !a.is_empty() && a.iter().all(|a| !a.ip.is_unspecified()));
        must(address.is_some(), Field::Address);
        let dns = list(&self.dns).map(|d| d.parse().ok()).collect::<Option<Vec<IpAddr>>>();
        must(dns.is_some(), Field::Dns);
        let peer = Key::parse(&self.server_key).filter(|k| k.0 != [0; 32]);
        must(peer.is_some(), Field::ServerKey);
        let last = old.and_then(|o| o.peers.first());
        let preshared = match self.preshared.trim() {
            "" => Some(last.and_then(|p| p.preshared.clone())),
            "-" => Some(None),
            s => Key::parse(s).map(Some),
        };
        must(preshared.is_some(), Field::Preshared);
        let endpoint = endpoint(&self.endpoint);
        must(endpoint.is_some(), Field::Endpoint);
        let allowed = nets(&self.allowed).filter(|a| !a.is_empty());
        must(allowed.is_some(), Field::Allowed);
        let num = |s: &str| if s.trim().is_empty() { Some(0) } else { s.trim().parse::<u16>().ok() };
        let keepalive = num(&self.keepalive);
        must(keepalive.is_some(), Field::Keepalive);
        let mtu = num(&self.mtu).filter(|m| *m == 0 || (1280..=9000).contains(m));
        must(mtu.is_some(), Field::Mtu);

        match (key, address, dns, peer, preshared, endpoint, allowed, keepalive, mtu) {
            (Some(key), Some(address), Some(dns), Some(peer), Some(preshared), Some(endpoint), Some(allowed), Some(keepalive), Some(mtu)) if bad.is_empty() => {
                let mut peers = vec![Peer { key: peer.text(), preshared, endpoint, allowed: allowed.into_iter().map(Net::base).collect(), keepalive }];
                // The form shows the first server only; the others stay.
                peers.extend(old.iter().flat_map(|o| o.peers.iter().skip(1).cloned()));
                Ok(Profile { id: old.map_or_else(new_id, |o| o.id.clone()), name, key, address, dns, mtu, peers })
            }
            _ => Err(bad),
        }
    }
}

fn list(s: &str) -> impl Iterator<Item = &str> {
    s.split([',', ';', ' ']).map(str::trim).filter(|s| !s.is_empty())
}
/// Name or address with a port; WireGuard's usual one is added when it is missing.
fn endpoint(s: &str) -> Option<String> {
    let s = s.trim();
    if let Ok(a) = s.parse::<SocketAddr>() {
        return (a.port() != 0).then(|| a.to_string());
    }
    if let Ok(ip) = s.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>() {
        return Some(SocketAddr::new(ip, 51820).to_string());
    }
    let (host, port) = s.split_once(':').unwrap_or((s, "51820"));
    let port: u16 = port.parse().ok().filter(|p| *p != 0)?;
    let label = |l: &str| !l.is_empty() && l.len() < 64 && !l.starts_with('-') && l.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_');
    // Only digits and dots is a mistyped address.
    let numeric = host.chars().all(|c| c.is_ascii_digit() || c == '.');
    (host.len() < 254 && !numeric && host.trim_end_matches('.').split('.').all(label)).then(|| format!("{host}:{port}"))
}
/// Also names the file and the network adapter, so it is always 32 hexadecimal digits.
fn new_id() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("random numbers from the system");
    b.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn is_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub enum Field {
    Name,
    PrivateKey,
    Address,
    Dns,
    ServerKey,
    Preshared,
    Endpoint,
    Allowed,
    Keepalive,
    Mtu,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub enum Trouble {
    /// The user refused administrator rights.
    Refused,
    /// The service could not be installed or started.
    Service(String),
    /// Fields of the form that are wrong.
    Form(Vec<Field>),
    /// The name of the server was not found.
    Name,
    /// The server never answered.
    Silent,
    /// Windows refused a part of the tunnel.
    Tunnel(String),
    Storage(String),
    Missing,
    /// A VPN of another program did not come up; its name.
    Other(String),
    /// Windows could not connect one of its own.
    Dial(String),
}

/// Programs whose VPNs we show too.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub enum App {
    /// VPNs set up in Windows itself.
    Windows,
    WireGuard,
    OpenVpn,
    OpenVpnConnect,
}
impl App {
    pub fn name(self) -> &'static str {
        match self {
            App::Windows => "Windows",
            App::WireGuard => "WireGuard",
            App::OpenVpn => "OpenVPN",
            App::OpenVpnConnect => "OpenVPN Connect",
        }
    }
}
/// What a program lets us do.
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub enum Reach {
    /// Switch its VPN on and off.
    Full,
    /// Nothing before an administrator has agreed.
    Ask,
    /// Only open it.
    Open,
}
/// A VPN of another program, or with an empty `id` the program itself.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Other {
    pub app: App,
    pub id: String,
    pub name: String,
    pub reach: Reach,
    pub phase: Option<Phase>,
    /// Since it was switched on, if the program lets us know.
    pub seconds: Option<u64>,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub enum Phase {
    Connecting,
    Connected,
    /// Was connected, but the server stopped answering.
    Stalled,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Active {
    pub id: String,
    pub phase: Phase,
    /// Seconds since the first answer.
    pub seconds: u64,
    pub received: u64,
    pub sent: u64,
}

#[derive(Serialize, Deserialize)]
pub enum Request {
    State,
    Connect(String),
    Disconnect,
    Save(Draft),
    Remove(String),
    /// Switches a VPN of the WireGuard program.
    WireGuard(String, bool),
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug, Default)]
pub struct State {
    pub version: u32,
    pub profiles: Vec<Summary>,
    /// The VPN used last.
    pub last: String,
    pub active: Option<Active>,
    /// Why the last attempt to connect ended; told once.
    pub ended: Option<Trouble>,
    /// VPNs of the WireGuard program.
    pub others: Vec<Other>,
}
#[derive(Serialize, Deserialize)]
pub struct Reply {
    pub state: State,
    /// Set when the request itself failed.
    pub trouble: Option<Trouble>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> Draft {
        Draft { name: " Domov ".into(), address: "10.0.0.2/32, fd00::2".into(), server_key: Key([7; 32]).text(), endpoint: "vpn.example.com".into(), ..Draft::fresh() }
    }

    #[test]
    fn keys() {
        // A pair made by WireGuard's own `wg`.
        let a = Key::parse("WNlFS6hKXWxhRv/cDkUd0POk7c4/xiwM1AuKgsBujkU=").unwrap();
        assert_eq!(a.public(), "loVSWh+3DIMR6Le2LYzsBTXuiv7/lp2q7VKm1nvmXQY=");
        assert!(Key::parse("abc").is_none() && Key::parse(&(a.text() + "A")).is_none());
        assert_eq!(format!("{a:?}"), "Key(…)");
        assert_ne!(Key::random(), Key::random());
    }

    #[test]
    fn nets() {
        let n = |s: &str| Net::parse(s).map(|n| n.base().to_string());
        assert_eq!(n("10.1.2.3/8").unwrap(), "10.0.0.0/8");
        assert_eq!(n("1.2.3.4/0").unwrap(), "0.0.0.0/0");
        assert_eq!(n("fd00:1::5/16").unwrap(), "fd00::/16");
        assert_eq!(n("::1").unwrap(), "::1/128");
        for bad in ["1.2.3.4/33", "1.2.3/8", "::/129", "1.2.3.4/+8", "", "x"] {
            assert!(n(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn endpoints() {
        for (s, want) in [("vpn.example.com", Some("vpn.example.com:51820")), ("a.b:443", Some("a.b:443")), ("1.2.3.4", Some("1.2.3.4:51820")), ("fd00::1", Some("[fd00::1]:51820")), ("[fd00::1]:7", Some("[fd00::1]:7")), ("1.2.3", None), ("1.2.3.999:5", None), ("a:0", None), ("a:99999", None), ("a b", None), ("http://a", None), ("", None)] {
            assert_eq!(endpoint(s).as_deref(), want, "{s}");
        }
    }

    #[test]
    fn form() {
        let p = draft().check(None).unwrap();
        assert_eq!((p.name.as_str(), p.peers[0].endpoint.as_str(), p.peers[0].keepalive), ("Domov", "vpn.example.com:51820", 25));
        assert!(is_id(&p.id) && p.full(false) && p.full(true));
        assert_eq!(serde_json::from_str::<Profile>(&serde_json::to_string(&p).unwrap()).unwrap(), p);

        let empty = Draft::default().check(None).unwrap_err();
        assert_eq!(empty, [Field::Name, Field::PrivateKey, Field::Address, Field::ServerKey, Field::Endpoint, Field::Allowed]);

        // An edit without keys keeps them, and further servers too.
        let mut old = p.clone();
        old.peers[0].preshared = Some(Key([9; 32]));
        old.peers.push(Peer { key: Key([8; 32]).text(), ..old.peers[0].clone() });
        let mut d = Draft::edit(&old.summary());
        d.name = "Práca".into();
        d.allowed = "10.0.0.0/8".into();
        let new = d.check(Some(&old)).unwrap();
        assert_eq!((&new.id, &new.key, &new.peers[0].preshared, new.peers.len()), (&old.id, &old.key, &old.peers[0].preshared, 2));
        assert!(!new.summary().full || new.peers[1].allowed.len() == 2);
        d.preshared = String::from("-").into();
        assert_eq!(d.check(Some(&old)).unwrap().peers[0].preshared, None);
    }

    #[test]
    fn halves() {
        let mut d = draft();
        d.allowed = "0.0.0.0/1,128.0.0.0/1".into();
        let p = d.check(None).unwrap();
        assert!(p.full(false) && !p.full(true));
    }

    #[test]
    fn summary_has_no_secrets() {
        let mut d = draft();
        d.preshared = Key([9; 32]).text().into();
        let p = d.check(None).unwrap();
        let s = serde_json::to_string(&p.summary()).unwrap();
        assert!(!s.contains(&p.key.text()) && !s.contains(&Key([9; 32]).text()));
    }
}
