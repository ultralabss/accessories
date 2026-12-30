//! The connection in use, Wi-Fi and its known networks.
use crate::{bluetooth, on, say, text, wlan, Res};
use serde_json::{json, Value};
use windows::{
    Devices::Radios::RadioKind,
    Networking::Connectivity::NetworkInformation,
    Win32::{Foundation::*, NetworkManagement::IpHelper::*, Networking::WinSock::*},
};

struct Adapter {
    id: String,
    name: String,
    ip: Vec<String>,
    gateway: Vec<String>,
    dns: Vec<String>,
    mac: String,
    speed: u64,
}
unsafe fn address(a: &SOCKET_ADDRESS) -> Option<String> {
    let s = a.lpSockaddr;
    if s.is_null() {
        return None;
    }
    match (*s).sa_family {
        AF_INET => Some(std::net::Ipv4Addr::from((*(s as *const SOCKADDR_IN)).sin_addr.S_un.S_addr.to_ne_bytes()).to_string()),
        AF_INET6 => Some(std::net::Ipv6Addr::from((*(s as *const SOCKADDR_IN6)).sin6_addr.u.Byte).to_string()),
        _ => None,
    }
}
fn adapters() -> Vec<Adapter> {
    let mut v = vec![];
    let mut size = 32 * 1024u32;
    for _ in 0..4 {
        // As numbers of eight bytes, for the alignment.
        let mut buf = vec![0u64; size as usize / 8 + 1];
        let first = buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
        let r = unsafe { GetAdaptersAddresses(AF_UNSPEC.0 as u32, GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST, None, Some(first), &mut size) };
        if r == ERROR_BUFFER_OVERFLOW.0 {
            continue;
        }
        if r != 0 {
            break;
        }
        let mut p = first as *const IP_ADAPTER_ADDRESSES_LH;
        unsafe {
            while let Some(a) = p.as_ref() {
                let mut n = Adapter {
                    id: a.AdapterName.to_string().unwrap_or_default(),
                    name: a.Description.to_string().unwrap_or_default(),
                    ip: vec![], gateway: vec![], dns: vec![],
                    mac: a.PhysicalAddress[..(a.PhysicalAddressLength as usize).min(8)].iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":"),
                    speed: if a.TransmitLinkSpeed == u64::MAX { 0 } else { a.TransmitLinkSpeed },
                };
                let mut u = a.FirstUnicastAddress;
                while let Some(x) = u.as_ref() {
                    n.ip.extend(address(&x.Address));
                    u = x.Next;
                }
                let mut g = a.FirstGatewayAddress;
                while let Some(x) = g.as_ref() {
                    n.gateway.extend(address(&x.Address));
                    g = x.Next;
                }
                let mut d = a.FirstDnsServerAddress;
                while let Some(x) = d.as_ref() {
                    n.dns.extend(address(&x.Address));
                    d = x.Next;
                }
                // The older kind of address, which people type, comes first.
                for l in [&mut n.ip, &mut n.gateway, &mut n.dns] {
                    l.sort_by_key(|a| a.contains(':'));
                }
                v.push(n);
                p = a.Next;
            }
        }
        break;
    }
    v
}

pub fn read() -> Res<Value> {
    let mut now = Value::Null;
    // Nothing when offline.
    if let Ok(p) = NetworkInformation::GetInternetConnectionProfile() {
        let id = p.NetworkAdapter().and_then(|a| a.NetworkAdapterId()).map(|g| format!("{{{g:?}}}")).unwrap_or_default();
        now = json!({ "name": p.ProfileName().map(|n| n.to_string()).unwrap_or_default(), "wifi": p.IsWlanConnectionProfile().unwrap_or(false) });
        if let Some(a) = adapters().iter().find(|a| a.id.eq_ignore_ascii_case(&id)) {
            now["adapter"] = json!(a.name);
            now["ip"] = json!(a.ip.first());
            now["gateway"] = json!(a.gateway.first());
            now["dns"] = json!(a.dns.iter().take(2).collect::<Vec<_>>());
            now["mac"] = json!(a.mac);
            now["speed"] = json!(a.speed);
        }
    }
    let wifi = bluetooth::radio(RadioKind::WiFi);
    let list = if wifi == Some(true) { wlan::list() } else { vec![] };
    Ok(json!({
        "now": now,
        "wifi": wifi,
        "networks": list.iter().take(12).map(|n| json!({ "name": n.name, "signal": n.signal, "on": n.on, "known": n.profile.is_some() })).collect::<Vec<_>>(),
    }))
}

pub fn set(name: &str, v: &Value) -> Res<()> {
    match name {
        "wifi" => bluetooth::switch(RadioKind::WiFi, on(v)?),
        "join" => {
            let want = text(v)?;
            let p = wlan::list().into_iter().find(|n| n.name == want).and_then(|n| n.profile).ok_or("the network is gone")?;
            if wlan::join(&p) { Ok(()) } else { Err(say(windows_core::Error::from_thread())) }
        }
        _ => Err("unknown setting".into()),
    }
}
