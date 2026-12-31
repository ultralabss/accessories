//! Which address of this computer a phone on the same Wi-Fi can reach.
use std::net::Ipv4Addr;
use windows::Win32::{Foundation::*, NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp}, Networking::WinSock::*};

/// The address on a cable or Wi-Fi that has a way out, so not the one of a VPN or a virtual machine.
pub fn address() -> Option<Ipv4Addr> {
    let mut size = 32 << 10;
    let mut b: Vec<u64> = vec![];
    for _ in 0..4 {
        b.resize(size as usize / 8 + 1, 0);
        let first = b.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
        match WIN32_ERROR(unsafe { GetAdaptersAddresses(AF_INET.0 as u32, GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER, None, Some(first), &mut size) }) {
            ERROR_SUCCESS => return unsafe { best(first) },
            ERROR_BUFFER_OVERFLOW => {}
            _ => return None,
        }
    }
    None
}
unsafe fn best(mut a: *const IP_ADAPTER_ADDRESSES_LH) -> Option<Ipv4Addr> {
    let mut found: Option<(u32, Ipv4Addr)> = None;
    while let Some(x) = unsafe { a.as_ref() } {
        a = x.Next;
        let real = matches!(x.IfType, IF_TYPE_ETHERNET_CSMACD | IF_TYPE_IEEE80211);
        if x.OperStatus != IfOperStatusUp || !real || x.FirstGatewayAddress.is_null() {
            continue;
        }
        let Some(u) = (unsafe { x.FirstUnicastAddress.as_ref() }) else { continue };
        let s = u.Address.lpSockaddr as *const SOCKADDR_IN;
        let ip = Ipv4Addr::from(u32::from_be(unsafe { (*s).sin_addr.S_un.S_addr }));
        if !ip.is_link_local() && found.is_none_or(|f| x.Ipv4Metric < f.0) {
            found = Some((x.Ipv4Metric, ip));
        }
    }
    found.map(|f| f.1)
}
