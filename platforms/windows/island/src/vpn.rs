//! Names of the VPNs that are connected, whichever program made them: their network adapters are up.
use std::collections::HashMap;
use windows::{
    core::w,
    Win32::{
        NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp, Rras::*},
        Networking::WinSock::AF_UNSPEC,
        System::{Registry::*, SystemInformation::GetSystemTimeAsFileTime},
    },
};

/// Words in the descriptions of adapters that only VPNs have.
const KINDS: [&str; 20] = [
    "vpn", "wireguard", "wintun", "tap-windows", "tap-win32", "ovpn", "nordlynx", "tailscale", "mullvad", "proton", "cloudflare warp", "anyconnect", "cisco secure client", "fortinet", "pangp", "globalprotect",
    "juniper", "pulse secure", "check point", "softether",
];
/// The connection of Windows itself, which can also be a modem or a telephone line.
const PPP: u32 = 23;

/// The adapter of our own VPN. It is up before the server has answered.
const OURS: &str = "Ultra VPN";
/// The name of our VPN, which the VPN program leaves here once it is really connected.
fn ours() -> Option<String> {
    let (mut b, mut n) = ([0u16; 256], 512);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Ultra Accessories\\VPN"), w!("Connected"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) }.is_ok().then(|| text(&b)).filter(|s| !s.is_empty())
}

fn is_vpn(description: &str) -> bool {
    let d = description.to_lowercase();
    KINDS.iter().any(|k| d.contains(k))
}

/// WireGuard names its adapter after the VPN. Others keep a number from Windows, so the product is shown.
fn name(alias: &str, description: &str) -> String {
    let d = description.to_lowercase();
    if ["tap-windows", "tap-win32", "ovpn", "openvpn"].iter().any(|k| d.contains(k)) {
        return "OpenVPN".into();
    }
    let plain = alias.trim_end_matches(|c: char| c.is_ascii_digit() || " #*".contains(c));
    let numbered = ["Ethernet", "Local Area Connection", "Pripojenie lokálnej siete", ""].contains(&plain);
    if numbered { description.into() } else { alias.into() }
}

fn text(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())])
}

/// Seconds since 1601, as Windows counts them.
pub fn now() -> u64 {
    let f = unsafe { GetSystemTimeAsFileTime() };
    (((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64) / 10_000_000
}

/// When the network adapters got their addresses, which a VPN does as it connects.
fn addressed() -> HashMap<u32, u64> {
    let mut all = HashMap::new();
    unsafe {
        let mut t = std::ptr::null_mut();
        if GetUnicastIpAddressTable(AF_UNSPEC, &mut t).is_ok() {
            for r in std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize) {
                let at = r.CreationTimeStamp.max(0) as u64 / 10_000_000;
                // Anything older than ten years or from the future is not a time.
                if at + 315_000_000 > now() && at <= now() + 60 {
                    all.entry(r.InterfaceIndex).and_modify(|a: &mut u64| *a = (*a).min(at)).or_insert(at);
                }
            }
            FreeMibTable(t as _);
        }
    }
    all
}

/// How long ago that was, in minutes, hours or days.
pub fn length(since: Option<u64>, now: u64) -> String {
    let Some(m) = since.map(|s| now.saturating_sub(s) / 60) else { return String::new() };
    let two = |a: u64, x: &str, b: u64, y: &str| if b > 0 { format!("{a} {x} {b} {y}") } else { format!("{a} {x}") };
    match m {
        0 => "< 1 min".into(),
        1..60 => format!("{m} min"),
        60..1440 => two(m / 60, "h", m % 60, "min"),
        _ => two(m / 1440, "d", m / 60 % 24, "h"),
    }
}

/// Names, and since when they are connected.
pub fn connected() -> Vec<(String, Option<u64>)> {
    let (mut all, mut dialled) = (vec![], false);
    let mut times = None;
    unsafe {
        let mut t = std::ptr::null_mut();
        if GetIfTable2(&mut t).is_ok() {
            for r in std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize) {
                // Bit 1 marks filters, which repeat the adapter they sit on.
                if r.OperStatus != IfOperStatusUp || r.InterfaceAndOperStatusFlags._bitfield & 2 != 0 {
                    continue;
                }
                let mut since = || times.get_or_insert_with(addressed).get(&r.InterfaceIndex).copied();
                let (d, alias) = (text(&r.Description), text(&r.Alias));
                if r.Type == PPP {
                    dialled = true;
                } else if alias.starts_with(OURS) {
                    all.extend(ours().map(|n| (n, since())));
                } else if is_vpn(&d) {
                    all.push((name(&alias, &d), since()));
                }
            }
            FreeMibTable(t as _);
        }
    }
    if dialled {
        all.extend(windows_own());
    }
    all.sort_by_key(|n| n.0.to_lowercase());
    all.dedup_by(|a, b| a.0 == b.0);
    all
}

/// VPNs from the settings of Windows.
fn windows_own() -> Vec<(String, Option<u64>)> {
    let one = size_of::<RASCONNW>() as u32;
    let mut v = vec![RASCONNW { dwSize: one, ..Default::default() }; 8];
    let (mut size, mut n) = (one * v.len() as u32, 0);
    if unsafe { RasEnumConnectionsW(Some(v.as_mut_ptr()), &mut size, &mut n) } != 0 {
        return vec![];
    }
    // The fields are packed, so they are copied out first.
    v[..(n as usize).min(8)].iter().filter_map(|c| {
        let (kind, name) = (c.szDeviceType, c.szEntryName);
        text(&kind).eq_ignore_ascii_case("vpn").then(|| {
            let mut s = RAS_STATS { dwSize: size_of::<RAS_STATS>() as u32, ..Default::default() };
            let ok = unsafe { RasGetConnectionStatistics(c.hrasconn, &mut s) } == 0;
            (text(&name), ok.then(|| now() - s.dwConnectDuration as u64 / 1000))
        })
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_vpns_from_other_adapters() {
        for yes in ["WireGuard Tunnel", "TAP-Windows Adapter V9", "OpenVPN Data Channel Offload", "NordLynx Tunnel", "Wintun Userspace Tunnel"] {
            assert!(is_vpn(yes), "{yes}");
        }
        for no in ["Intel(R) Ethernet Controller I225-V", "Hyper-V Virtual Ethernet Adapter", "VirtualBox Host-Only Ethernet Adapter", "Bluetooth Device (Personal Area Network)", "Realtek 8852CE WiFi 6E", "WAN Miniport (IKEv2)"] {
            assert!(!is_vpn(no), "{no}");
        }
    }

    #[test]
    fn shows_a_name_people_know() {
        assert_eq!(name("Praca", "WireGuard Tunnel"), "Praca");
        assert_eq!(name("Local Area Connection 2", "TAP-Windows Adapter V9"), "OpenVPN");
        assert_eq!(name("Ethernet 4", "Fortinet SSL VPN Virtual Ethernet Adapter"), "Fortinet SSL VPN Virtual Ethernet Adapter");
    }

    #[test]
    fn says_simply_how_long() {
        let at = |s: u64| length(Some(1000), 1000 + s);
        assert_eq!([5, 60, 3600, 3900, 86_400, 93_700].map(at), ["< 1 min", "1 min", "1 h", "1 h 5 min", "1 d", "1 d 2 h"]);
        assert_eq!(length(Some(1000), 900), "< 1 min");
        assert_eq!(length(None, 900), "");
    }

    #[test]
    fn asks_windows_without_trouble() {
        connected();
        windows_own();
    }
}
