//! Wireless networks in reach, and connecting to those Windows already knows.
use windows::{
    core::*,
    Win32::{
        Foundation::HANDLE,
        NetworkManagement::WiFi::*,
    },
};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Network {
    pub name: String,
    /// Percent.
    pub signal: u32,
    /// Windows' profile for it, if it was used before.
    pub profile: Option<String>,
    pub on: bool,
}

struct Client(HANDLE, GUID);
impl Client {
    fn new() -> Option<Client> {
        unsafe {
            let (mut v, mut h) = (0, HANDLE::default());
            if WlanOpenHandle(2, None, &mut v, &mut h) != 0 {
                return None;
            }
            let mut c = Client(h, GUID::zeroed());
            let mut list = std::ptr::null_mut();
            if WlanEnumInterfaces(h, None, &mut list) != 0 || list.is_null() {
                return None;
            }
            let any = (*list).dwNumberOfItems > 0;
            if any {
                c.1 = (*list).InterfaceInfo[0].InterfaceGuid;
            }
            WlanFreeMemory(list as _);
            any.then_some(c)
        }
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        unsafe { WlanCloseHandle(self.0, None) };
    }
}

/// Each name once, the connected one first, then the known ones by strength.
fn tidy(all: Vec<Network>) -> Vec<Network> {
    let mut v: Vec<Network> = vec![];
    for n in all.into_iter().filter(|n| !n.name.is_empty()) {
        match v.iter_mut().find(|x| x.name == n.name) {
            Some(x) => {
                x.signal = x.signal.max(n.signal);
                x.on |= n.on;
                x.profile = x.profile.take().or(n.profile);
            }
            None => v.push(n),
        }
    }
    v.sort_by_key(|n| (!n.on, n.profile.is_none(), std::cmp::Reverse(n.signal)));
    v
}

/// What Windows has heard lately; asks it to listen again. Nothing without Wi-Fi, or when
/// location is not allowed, which Windows 11 wants for this.
pub fn list() -> Vec<Network> {
    let Some(c) = Client::new() else { return vec![] };
    unsafe {
        WlanScan(c.0, &c.1, None, None, None);
        let mut list = std::ptr::null_mut();
        if WlanGetAvailableNetworkList(c.0, &c.1, 0, None, &mut list) != 0 || list.is_null() {
            return vec![];
        }
        let items = std::slice::from_raw_parts((&raw const (*list).Network) as *const WLAN_AVAILABLE_NETWORK, (*list).dwNumberOfItems as usize);
        let v = items.iter().map(|n| {
            let known = n.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0;
            Network {
                name: String::from_utf8_lossy(&n.dot11Ssid.ucSSID[..(n.dot11Ssid.uSSIDLength as usize).min(32)]).into(),
                signal: n.wlanSignalQuality,
                profile: known.then(|| String::from_utf16_lossy(n.strProfileName.split(|c| *c == 0).next().unwrap_or(&[]))),
                on: n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
            }
        });
        let v = tidy(v.collect());
        WlanFreeMemory(list as _);
        v
    }
}

pub fn join(profile: &str) -> bool {
    let Some(c) = Client::new() else { return false };
    let name = HSTRING::from(profile);
    let p = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(name.as_ptr()), dot11BssType: dot11_BSS_type_any, ..Default::default() };
    unsafe { WlanConnect(c.0, &c.1, &p, None) == 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_once() {
        let n = |name: &str, signal, profile: Option<&str>, on| Network { name: name.into(), signal, profile: profile.map(Into::into), on };
        let v = tidy(vec![n("Cafe", 90, None, false), n("Doma", 30, None, true), n("", 99, None, false), n("Praca", 50, Some("Praca"), false), n("Doma", 70, Some("Doma"), false)]);
        assert_eq!(v, [n("Doma", 70, Some("Doma"), true), n("Praca", 50, Some("Praca"), false), n("Cafe", 90, None, false)]);
    }
}
