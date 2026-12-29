//! Network, keyboard layout, Bluetooth, microphone and dark mode, read on a background thread.
use std::{
    sync::{
        mpsc::{channel, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    time::Duration,
};
use windows::{
    core::*,
    Devices::{Bluetooth::*, Enumeration::*, Radios::*},
    Win32::{
        Foundation::*,
        Globalization::*,
        Media::Audio::{Endpoints::*, *},
        NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp},
        System::{Com::*, Power::*, Registry::*},
        UI::{Input::KeyboardAndMouse::GetKeyboardLayout, WindowsAndMessaging::*},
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
    pub devices: Vec<String>,
    /// Microphone switched off; `None` without a microphone.
    pub mic_muted: Option<bool>,
    pub dark: bool,
}

pub enum Cmd {
    Wifi(bool),
    Bluetooth(bool),
    MicMute(bool),
    Dark(bool),
    /// A panel opened: read everything now.
    Look,
}

pub type Slot = Arc<Mutex<Status>>;

fn net() -> Net {
    // The interface a packet to the internet would take, so virtual adapters do not count.
    let mut best = 0;
    if unsafe { GetBestInterface(0x0808_0808, &mut best) } != 0 {
        return Net::None;
    }
    let mut row = MIB_IF_ROW2 { InterfaceIndex: best, ..Default::default() };
    if unsafe { GetIfEntry2(&mut row) }.is_err() || row.OperStatus != IfOperStatusUp {
        return Net::None;
    }
    if row.Type == IF_TYPE_IEEE80211 { Net::Wifi } else { Net::Cable }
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
fn devices() -> Result<Vec<String>> {
    let mut names = vec![];
    for sel in [BluetoothDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected)?, BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected)?] {
        for d in DeviceInformation::FindAllAsyncAqsFilter(&sel)?.join()? {
            let n = d.Name()?.to_string();
            if !n.is_empty() && !names.contains(&n) {
                names.push(n);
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
        let (mut s, mut round) = (Status::default(), 0u32);
        loop {
            // The network often, the rest rarely; opening a panel asks for all of it.
            s.net = net();
            if round % 6 == 0 {
                let list = radios().unwrap_or_default();
                (s.wifi, s.bluetooth) = (radio(&list, RadioKind::WiFi), radio(&list, RadioKind::Bluetooth));
                s.devices = if s.bluetooth == Some(true) { devices().unwrap_or_default() } else { vec![] };
                s.mic_muted = mic().and_then(|m| unsafe { m.GetMute() }).ok().map(|m| m.as_bool());
                s.dark = dark();
            }
            let changed = std::mem::replace(&mut *slot.lock().unwrap(), s.clone()) != s;
            if changed {
                let _ = unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0)) };
            }
            let r = match rx.recv_timeout(Duration::from_secs(5)) {
                Err(RecvTimeoutError::Timeout) => {
                    round += 1;
                    continue;
                }
                Err(_) => return,
                Ok(Cmd::Look) => Ok(()),
                Ok(Cmd::Wifi(on)) => switch(RadioKind::WiFi, on),
                Ok(Cmd::Bluetooth(on)) => switch(RadioKind::Bluetooth, on),
                Ok(Cmd::MicMute(on)) => mic().and_then(|m| unsafe { m.SetMute(on, std::ptr::null()) }),
                Ok(Cmd::Dark(on)) => {
                    set_dark(on);
                    Ok(())
                }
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
    unsafe {
        let tid = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let id = GetKeyboardLayout(tid).0 as usize as u32 & 0xffff;
        if id == 0 {
            return None;
        }
        let mut b = [0u16; 9];
        let n = GetLocaleInfoW(id, LOCALE_SISO639LANGNAME2, Some(&mut b));
        (n > 1).then(|| String::from_utf16_lossy(&b[..n as usize - 1]).to_uppercase())
    }
}
/// Whether there is anything to switch between.
pub fn layouts() -> usize {
    unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayoutList(None).max(0) as usize }
}

/// Percent and charging, on computers with a battery.
pub fn battery() -> Option<(u8, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()? };
    (s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then_some((s.BatteryLifePercent, s.ACLineStatus == 1))
}
