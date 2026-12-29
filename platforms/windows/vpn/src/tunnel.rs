//! A running tunnel: the adapter, its addresses, routes and DNS, and the rules against leaks.
//! Everything hangs on this process. When it ends in any way, Windows drops the adapter with its routes and the rules.
use crate::{filter, model::*, sys::*, wireguard::*};
use std::{
    collections::BTreeSet,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs},
    thread::sleep,
    time::{Duration, Instant},
};
use windows::{
    core::{GUID, PWSTR},
    Win32::{
        Foundation::*,
        NetworkManagement::{IpHelper::*, Ndis::NET_LUID_LH},
        Networking::WinSock::*,
    },
};

pub struct Tunnel {
    // Dropped in this order: DNS first, the rules, the adapter last.
    dns: Option<Dns>,
    _rules: Option<filter::Rules>,
    adapter: Adapter,
}

fn family(v6: bool) -> ADDRESS_FAMILY {
    if v6 { AF_INET6 } else { AF_INET }
}

impl Tunnel {
    /// Looks the servers up while the usual connection is still in use.
    pub fn resolve(p: &Profile) -> Result<Vec<SocketAddr>, Trouble> {
        p.peers.iter().map(|p| {
            let all: Vec<_> = p.endpoint.to_socket_addrs().map_err(|_| Trouble::Name)?.collect();
            // IPv6 only when there is nothing else: many home connections have it broken.
            all.iter().find(|a| a.is_ipv4()).or(all.first()).copied().ok_or(Trouble::Name)
        }).collect()
    }
    pub fn up(p: &Profile, ends: &[SocketAddr]) -> Res<Tunnel> {
        let adapter = Adapter::create(Library::load(&folder()?)?, &p.id)?;
        let luid = adapter.luid();
        adapter.configure(p, ends)?;
        // The rules come first, so nothing slips out between them and the routes.
        let rules = if p.full(false) || p.full(true) { Some(filter::Rules::new(unsafe { luid.Value }, p)?) } else { None };
        let mut t = Tunnel { dns: None, _rules: rules, adapter };
        t.adapter.up()?;
        for v6 in [false, true] {
            if p.address.iter().any(|a| a.ip.is_ipv6() == v6) {
                interface(luid, v6, p)?;
            }
        }
        for a in &p.address {
            address(luid, *a)?;
        }
        let has = |v6: bool| p.address.iter().any(|a| a.ip.is_ipv6() == v6);
        let nets: BTreeSet<(IpAddr, u8)> = p.peers.iter().flat_map(|p| &p.allowed).map(|n| (n.ip, n.len)).filter(|n| has(n.0.is_ipv6())).collect();
        for (ip, len) in nets {
            route(luid, Net { ip, len })?;
        }
        if !p.dns.is_empty() {
            t.dns = Some(Dns::set(luid, &p.dns)?);
        }
        Ok(t)
    }
    pub fn traffic(&self) -> Option<Traffic> {
        self.adapter.traffic()
    }
    /// The server has answered; from now on the keepalive is what the user chose.
    pub fn settle(&self, p: &Profile) {
        if p.peers.iter().any(|p| p.keepalive == 0) {
            let _ = self.adapter.keepalive(p);
        }
    }
}

/// The largest packet that fits into the usual connection, without the 80 bytes WireGuard adds.
fn mtu(luid: NET_LUID_LH) -> u32 {
    unsafe {
        let mut table = std::ptr::null_mut();
        if GetIpForwardTable2(AF_UNSPEC, &mut table).0 != 0 {
            return 1420;
        }
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let best = rows.iter().filter(|r| r.DestinationPrefix.PrefixLength == 0 && r.InterfaceLuid.Value != luid.Value).filter_map(|r| {
            let mut i = MIB_IPINTERFACE_ROW { Family: r.DestinationPrefix.Prefix.si_family, InterfaceLuid: r.InterfaceLuid, ..Default::default() };
            (GetIpInterfaceEntry(&mut i).0 == 0 && i.Connected).then_some((r.Metric.saturating_add(i.Metric), i.NlMtu))
        }).min();
        FreeMibTable(table.cast());
        best.map_or(1420, |b| b.1.clamp(1360, 9080) - 80)
    }
}

fn interface(luid: NET_LUID_LH, v6: bool, p: &Profile) -> Res<()> {
    unsafe {
        let mut row = MIB_IPINTERFACE_ROW::default();
        InitializeIpInterfaceEntry(&mut row);
        row.Family = family(v6);
        row.InterfaceLuid = luid;
        // Windows binds the protocols to a new adapter with a short delay.
        let start = Instant::now();
        let mut r = GetIpInterfaceEntry(&mut row);
        while r == ERROR_NOT_FOUND && start.elapsed() < Duration::from_secs(10) {
            sleep(Duration::from_millis(50));
            r = GetIpInterfaceEntry(&mut row);
        }
        ok("adapter address family", r.0)?;
        // Windows returns a value here that it does not take back.
        row.SitePrefixLength = 0;
        row.RouterDiscoveryBehavior = RouterDiscoveryDisabled;
        row.DadTransmits = 0;
        row.ManagedAddressConfigurationSupported = false;
        row.OtherStatefulConfigurationSupported = false;
        row.NlMtu = if p.mtu != 0 { p.mtu as u32 } else { mtu(luid) };
        if p.full(v6) {
            row.UseAutomaticMetric = false;
            row.Metric = 0;
        }
        ok("adapter settings", SetIpInterfaceEntry(&mut row).0)
    }
}
fn address(luid: NET_LUID_LH, a: Net) -> Res<()> {
    unsafe {
        let mut row = MIB_UNICASTIPADDRESS_ROW::default();
        InitializeUnicastIpAddressEntry(&mut row);
        row.InterfaceLuid = luid;
        row.Address = sockaddr(SocketAddr::new(a.ip, 0));
        row.OnLinkPrefixLength = a.len;
        row.DadState = IpDadStatePreferred;
        match CreateUnicastIpAddressEntry(&row) {
            ERROR_OBJECT_ALREADY_EXISTS => Ok(()),
            r => ok(&format!("address {a}"), r.0),
        }
    }
}
fn route(luid: NET_LUID_LH, n: Net) -> Res<()> {
    unsafe {
        let mut row = MIB_IPFORWARD_ROW2::default();
        InitializeIpForwardEntry(&mut row);
        row.InterfaceLuid = luid;
        row.DestinationPrefix = IP_ADDRESS_PREFIX { Prefix: sockaddr(SocketAddr::new(n.ip, 0)), PrefixLength: n.len };
        let none = if n.ip.is_ipv6() { IpAddr::V6(Ipv6Addr::UNSPECIFIED) } else { IpAddr::V4(Ipv4Addr::UNSPECIFIED) };
        row.NextHop = sockaddr(SocketAddr::new(none, 0));
        row.Metric = 0;
        match CreateIpForwardEntry2(&row) {
            ERROR_OBJECT_ALREADY_EXISTS => Ok(()),
            r => ok(&format!("route {n}"), r.0),
        }
    }
}

/// DNS servers of the adapter. They hold only for it, so they are of no effect once it is gone.
struct Dns(GUID);
impl Dns {
    fn set(luid: NET_LUID_LH, servers: &[IpAddr]) -> Res<Dns> {
        let mut g = GUID::zeroed();
        ok("DNS", unsafe { ConvertInterfaceLuidToGuid(&luid, &mut g) }.0)?;
        let dns = Dns(g);
        for v6 in [false, true] {
            let list = servers.iter().filter(|s| s.is_ipv6() == v6).map(|s| s.to_string()).collect::<Vec<_>>().join(",");
            if !list.is_empty() {
                dns.write(v6, &list)?;
            }
        }
        Ok(dns)
    }
    fn write(&self, v6: bool, list: &str) -> Res<()> {
        let mut list = wide(list);
        let s = DNS_INTERFACE_SETTINGS { Version: DNS_INTERFACE_SETTINGS_VERSION1, Flags: (DNS_SETTING_NAMESERVER | if v6 { DNS_SETTING_IPV6 } else { 0 }) as u64, NameServer: PWSTR(list.as_mut_ptr()), ..Default::default() };
        ok("DNS", unsafe { SetInterfaceDnsSettings(self.0, &s) }.0)
    }
}
impl Drop for Dns {
    fn drop(&mut self) {
        // Windows would keep them in the registry for the next time.
        let _ = self.write(false, "");
        let _ = self.write(true, "");
    }
}
