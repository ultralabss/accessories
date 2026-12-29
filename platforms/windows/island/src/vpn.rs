//! Names of the VPNs that are connected, whichever program made them: their network adapters are up.
use windows::{
    core::w,
    Win32::{
        NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp, Rras::*},
        System::Registry::*,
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

pub fn connected() -> Vec<String> {
    let (mut all, mut dialled) = (vec![], false);
    unsafe {
        let mut t = std::ptr::null_mut();
        if GetIfTable2(&mut t).is_ok() {
            for r in std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize) {
                // Bit 1 marks filters, which repeat the adapter they sit on.
                if r.OperStatus != IfOperStatusUp || r.InterfaceAndOperStatusFlags._bitfield & 2 != 0 {
                    continue;
                }
                let (d, alias) = (text(&r.Description), text(&r.Alias));
                if r.Type == PPP {
                    dialled = true;
                } else if alias.starts_with(OURS) {
                    all.extend(ours());
                } else if is_vpn(&d) {
                    all.push(name(&alias, &d));
                }
            }
            FreeMibTable(t as _);
        }
    }
    if dialled {
        all.extend(windows_own());
    }
    all.sort_by_key(|n| n.to_lowercase());
    all.dedup();
    all
}

/// VPNs from the settings of Windows.
fn windows_own() -> Vec<String> {
    let one = size_of::<RASCONNW>() as u32;
    let mut v = vec![RASCONNW { dwSize: one, ..Default::default() }; 8];
    let (mut size, mut n) = (one * v.len() as u32, 0);
    if unsafe { RasEnumConnectionsW(Some(v.as_mut_ptr()), &mut size, &mut n) } != 0 {
        return vec![];
    }
    // The fields are packed, so they are copied out first.
    v[..(n as usize).min(8)].iter().filter_map(|c| {
        let (kind, name) = (c.szDeviceType, c.szEntryName);
        text(&kind).eq_ignore_ascii_case("vpn").then(|| text(&name))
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
    fn asks_windows_without_trouble() {
        connected();
        windows_own();
    }
}
