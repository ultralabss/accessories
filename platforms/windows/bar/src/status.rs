//! Network, keyboard layout, Bluetooth, microphone, dark mode and sound outputs, read on a
//! background thread.
use crate::{
    output::{self, Output},
    wlan::{self, Network},
};
use std::{
    sync::{
        mpsc::{channel, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Networking::{Connectivity::NetworkInformation, NetworkOperators::*},
    Devices::{Bluetooth::*, Enumeration::*, Radios::*},
    Win32::{
        Foundation::*,
        Media::Audio::{Endpoints::*, *},
        NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp, Rras::*},
        System::{Com::*, Power::*, Registry::*},
        UI::WindowsAndMessaging::*,
    },
};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Net {
    #[default]
    None,
    Cable,
    Wifi,
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Status {
    pub net: Net,
    /// `None` without such a radio.
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    /// Paired Bluetooth devices and whether they are connected, those first.
    pub devices: Vec<(String, bool)>,
    /// Microphone switched off; `None` without a microphone.
    pub mic_muted: Option<bool>,
    pub dark: bool,
    /// Name of the connected VPN.
    pub vpn: Option<String>,
    /// Every radio is off; `None` without any radio.
    pub airplane: Option<bool>,
    /// Shares its connection; `None` where that is not possible or nobody has asked.
    pub hotspot: Option<bool>,
    pub outputs: Vec<Output>,
    /// Read only while somebody looks at the list.
    pub networks: Vec<Network>,
    /// The accent colour of Windows.
    pub accent: Option<[u8; 3]>,
    /// How many switches have been carried out, see `wants.rs`.
    pub done: u32,
}

pub enum Cmd {
    Wifi(bool),
    Bluetooth(bool),
    MicMute(bool),
    Dark(bool),
    /// All radios off, or those back on that were.
    Airplane(bool),
    Hotspot(bool),
    /// Whether the panel with the hotspot is in use.
    Tether(bool),
    /// Id of the device sound should go to.
    Output(String),
    /// The list of wireless networks was opened.
    Networks,
    /// Connect with a profile Windows knows.
    Join(String),
    /// A panel opened: read everything now.
    Look,
}

pub type Slot = Arc<Mutex<Status>>;

/// The way to the internet and, when that leads through a VPN, its name.
fn net() -> (Net, Option<String>) {
    // The interface a packet to the internet would take, so virtual adapters do not count.
    let mut best = 0;
    if unsafe { GetBestInterface(0x0808_0808, &mut best) } != 0 {
        return (Net::None, None);
    }
    let mut row = MIB_IF_ROW2 { InterfaceIndex: best, ..Default::default() };
    if unsafe { GetIfEntry2(&mut row) }.is_err() || row.OperStatus != IfOperStatusUp {
        return (Net::None, None);
    }
    // Programs such as WireGuard bring their own kind of adapter.
    let own = matches!(row.Type, IF_TYPE_PPP | IF_TYPE_PROP_VIRTUAL | IF_TYPE_TUNNEL).then(|| wide(&row.Alias));
    (if row.Type == IF_TYPE_IEEE80211 { Net::Wifi } else { Net::Cable }, own.or_else(vpn))
}
fn wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())])
}
/// A connection set up in Windows itself, which need not carry everything.
fn vpn() -> Option<String> {
    let mut c = [RASCONNW { dwSize: size_of::<RASCONNW>() as u32, ..Default::default() }; 4];
    let (mut size, mut n) = (size_of_val(&c) as u32, 0);
    let r = unsafe { RasEnumConnectionsW(Some(c.as_mut_ptr()), &mut size, &mut n) };
    // The structure is packed.
    let name = c[0].szEntryName;
    (r == 0 && n > 0).then(|| wide(&name))
}

fn radios() -> Result<Vec<Radio>> {
    Ok(Radio::GetRadiosAsync()?.join()?.into_iter().collect())
}
fn radio(list: &[Radio], kind: RadioKind) -> Option<bool> {
    let r = list.iter().find(|r| r.Kind() == Ok(kind))?;
    Some(r.State().ok()? == RadioState::On)
}
fn switch(kind: RadioKind, on: bool) -> Result<()> {
    Radio::RequestAccessAsync()?.join()?;
    for r in radios()?.iter().filter(|r| r.Kind() == Ok(kind)) {
        let a = r.SetStateAsync(if on { RadioState::On } else { RadioState::Off })?.join()?;
        if a != RadioAccessStatus::Allowed {
            crate::log(&format!("radio: access {}", a.0));
        }
    }
    Ok(())
}
/// Switches all radios off and notes which were on, or switches those on again.
fn airplane(off: bool, were: &mut Vec<RadioKind>) -> Result<()> {
    if off {
        *were = radios()?.iter().filter(|r| r.State() == Ok(RadioState::On)).filter_map(|r| r.Kind().ok()).collect();
    } else if were.is_empty() {
        // Not switched off by us, so there is nothing to remember.
        *were = radios()?.iter().filter_map(|r| r.Kind().ok()).collect();
    }
    let list = were.clone();
    if !off {
        were.clear();
    }
    list.into_iter().try_for_each(|k| switch(k, !off))
}
fn tethering() -> Result<NetworkOperatorTetheringManager> {
    NetworkOperatorTetheringManager::CreateFromConnectionProfile(&NetworkInformation::GetInternetConnectionProfile()?)
}
fn hotspot(on: bool) -> Result<()> {
    let t = tethering()?;
    let r = if on { t.StartTetheringAsync()? } else { t.StopTetheringAsync()? }.join()?.Status()?;
    if r != TetheringOperationStatus::Success {
        crate::log(&format!("hotspot: status {}", r.0));
        crate::apps::open("ms-settings:network-mobilehotspot");
    }
    Ok(())
}
fn devices() -> Result<Vec<(String, bool)>> {
    let mut names: Vec<(String, bool)> = vec![];
    let on = BluetoothConnectionStatus::Connected;
    for (on, sel) in [
        (true, BluetoothDevice::GetDeviceSelectorFromConnectionStatus(on)?),
        (true, BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(on)?),
        (false, BluetoothDevice::GetDeviceSelectorFromPairingState(true)?),
        (false, BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)?),
    ] {
        for d in DeviceInformation::FindAllAsyncAqsFilter(&sel)?.join()? {
            let n = d.Name()?.to_string();
            if !n.is_empty() && !names.iter().any(|x| x.0 == n) {
                names.push((n, on));
            }
        }
    }
    Ok(names)
}

fn mic() -> Result<IAudioEndpointVolume> {
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        en.GetDefaultAudioEndpoint(eCapture, eCommunications)?.Activate(CLSCTX_ALL, None)
    }
}

/// The accent colour from the shades Windows has made of it, four bytes each: three lighter ones
/// first, then the colour itself. Read from the registry, because asking Windows' own settings
/// object again and again costs a thread or more every time.
pub fn accent() -> Option<[u8; 3]> {
    let mut b = [0u8; 32];
    let mut n = b.len() as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent"), w!("AccentPalette"), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut n)) };
    if r.is_ok() && n >= 16 {
        return Some(shade(&b));
    }
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\DWM"), w!("AccentColor"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) };
    r.is_ok().then(|| [v as u8, (v >> 8) as u8, (v >> 16) as u8])
}
/// Dark colours would be lost on dark glass, so those get the lighter shade.
fn shade(b: &[u8; 32]) -> [u8; 3] {
    let at = |n: usize| [b[n * 4], b[n * 4 + 1], b[n * 4 + 2]];
    let c = at(3);
    let bright = 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32;
    if bright < 60.0 { at(2) } else { c }
}

const THEME: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
fn dark() -> bool {
    let (mut v, mut n) = (1u32, 4u32);
    let _ = unsafe { RegGetValueW(HKEY_CURRENT_USER, THEME, w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) };
    v == 0
}
fn set_dark(on: bool) {
    let v = !on as u32;
    unsafe {
        for name in [w!("AppsUseLightTheme"), w!("SystemUsesLightTheme")] {
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, THEME, name, REG_DWORD.0, Some(&v as *const _ as _), 4);
        }
        let area = w!("ImmersiveColorSet");
        let _ = SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(area.0 as _), SMTO_ABORTIFHUNG, 200, None);
    }
}

pub fn start(owner: HWND, msg: u32, slot: Slot) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let (mut s, mut round, mut were) = (Status::default(), 0u32, vec![]);
        let mut look: Option<Instant> = None;
        // Windows may report the old state right after a change, so it is read once more.
        let (mut again, mut tether) = (false, false);
        loop {
            // The network often, the rest rarely; opening a panel asks for all of it.
            (s.net, s.vpn) = net();
            // Looking for devices is work for several threads of Windows, so only every two minutes.
            if round % 24 == 0 {
                let list = radios().unwrap_or_default();
                (s.wifi, s.bluetooth) = (radio(&list, RadioKind::WiFi), radio(&list, RadioKind::Bluetooth));
                s.devices = if s.bluetooth == Some(true) { devices().unwrap_or_default() } else { vec![] };
                s.mic_muted = mic().and_then(|m| unsafe { m.GetMute() }).ok().map(|m| m.as_bool());
                s.dark = dark();
                s.hotspot = tether.then(|| tethering().and_then(|t| t.TetheringOperationalState()).ok().map(|s| s == TetheringOperationalState::On || s == TetheringOperationalState::InTransition)).flatten();
                s.airplane = (!list.is_empty()).then(|| list.iter().all(|r| r.State() != Ok(RadioState::On)));
                s.outputs = output::list().unwrap_or_default();
            }
            s.accent = accent();
            // For half a minute, in which new ones may still turn up.
            if look.is_some_and(|t| t.elapsed() < Duration::from_secs(30)) {
                s.networks = if s.wifi == Some(true) { wlan::list() } else { vec![] };
            }
            let changed = std::mem::replace(&mut *slot.lock().unwrap(), s.clone()) != s;
            if changed {
                let _ = unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0)) };
            }
            let r = match rx.recv_timeout(Duration::from_millis(if again { 1500 } else { 5000 })) {
                Err(RecvTimeoutError::Timeout) => {
                    round = if std::mem::take(&mut again) { 0 } else { round + 1 };
                    continue;
                }
                Err(_) => return,
                Ok(c) if matches!(c, Cmd::Wifi(_) | Cmd::Bluetooth(_) | Cmd::MicMute(_) | Cmd::Airplane(_) | Cmd::Hotspot(_) | Cmd::Dark(_)) => {
                    again = true;
                    s.done = s.done.wrapping_add(1);
                    match c {
                        Cmd::Wifi(on) => switch(RadioKind::WiFi, on),
                        Cmd::Bluetooth(on) => switch(RadioKind::Bluetooth, on),
                        Cmd::MicMute(on) => mic().and_then(|m| unsafe { m.SetMute(on, std::ptr::null()) }),
                        Cmd::Hotspot(on) => hotspot(on),
                        Cmd::Airplane(off) => airplane(off, &mut were),
                        Cmd::Dark(on) => {
                            set_dark(on);
                            Ok(())
                        }
                        _ => Ok(()),
                    }
                }
                Ok(Cmd::Look) => Ok(()),
                Ok(Cmd::Tether(on)) => {
                    tether = on;
                    Ok(())
                }
                Ok(Cmd::Networks) => {
                    look = Some(Instant::now());
                    Ok(())
                }
                Ok(Cmd::Join(p)) => {
                    look = Some(Instant::now());
                    if !wlan::join(&p) {
                        crate::apps::open("ms-settings:network-wifi");
                    }
                    Ok(())
                }
                Ok(Cmd::Output(id)) => output::choose(&id).inspect(|_| crate::log("sound output chosen in our panel")).inspect_err(|_| crate::apps::open("ms-settings:sound")),
                Ok(_) => Ok(()),
            };
            if let Err(e) = r {
                crate::log(&format!("switch: {e}"));
            }
            round = 0;
        }
    });
    tx
}

/// Three letters of the keyboard layout in use, such as SLK. `None` when Windows does not say.
pub fn language() -> Option<String> {
    let k = crate::keys::current();
    (k & 0xffff != 0).then(|| crate::keys::short(k)).flatten()
}
/// Whether there is anything to switch between.
pub fn layouts() -> usize {
    crate::keys::all().len()
}

/// Percent and charging, on computers with a battery.
pub fn battery() -> Option<(u8, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()? };
    (s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then_some((s.BatteryLifePercent, s.ACLineStatus == 1))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_dark_accent_gets_lighter() {
        let mut b = [0u8; 32];
        b[8..12].copy_from_slice(&[90, 80, 200, 255]);
        b[12..16].copy_from_slice(&[10, 10, 90, 255]);
        assert_eq!(super::shade(&b), [90, 80, 200]);
        b[12..16].copy_from_slice(&[0, 120, 212, 255]);
        assert_eq!(super::shade(&b), [0, 120, 212]);
    }
}
