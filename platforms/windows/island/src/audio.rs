//! Master volume changes and the output level that drives the music bars.
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Media::Audio::{Endpoints::*, *},
        System::Com::*,
        UI::WindowsAndMessaging::PostMessageW,
    },
};

#[implement(IAudioEndpointVolumeCallback)]
struct OnVolume(isize, u32);
impl IAudioEndpointVolumeCallback_Impl for OnVolume_Impl {
    fn OnNotify(&self, d: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if let Some(d) = unsafe { d.as_ref() } {
            let v = (d.fMasterVolume * 1000.0).round() as usize;
            let _ = unsafe { PostMessageW(Some(HWND(self.0 as _)), self.1, WPARAM(v), LPARAM(d.bMuted.0 as _)) };
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct OnDevice(isize, u32);
impl IMMNotificationClient_Impl for OnDevice_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if flow == eRender && role == eMultimedia {
            let _ = unsafe { PostMessageW(Some(HWND(self.0 as _)), self.1, WPARAM(0), LPARAM(0)) };
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

struct Endpoint {
    vol: IAudioEndpointVolume,
    cb: IAudioEndpointVolumeCallback,
    meter: IAudioMeterInformation,
}
impl Drop for Endpoint {
    fn drop(&mut self) {
        let _ = unsafe { self.vol.UnregisterControlChangeNotify(&self.cb) };
    }
}

pub struct Audio {
    en: IMMDeviceEnumerator,
    _dev_cb: IMMNotificationClient,
    ep: Option<Endpoint>,
    hwnd: isize,
    vol_msg: u32,
}

impl Audio {
    pub fn new(hwnd: HWND, vol_msg: u32, dev_msg: u32) -> Result<Audio> {
        unsafe {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let cb: IMMNotificationClient = OnDevice(hwnd.0 as isize, dev_msg).into();
            en.RegisterEndpointNotificationCallback(&cb)?;
            let mut a = Audio { en, _dev_cb: cb, ep: None, hwnd: hwnd.0 as isize, vol_msg };
            a.reconnect();
            Ok(a)
        }
    }
    pub fn reconnect(&mut self) {
        self.ep = None;
        let make = || unsafe {
            let d = self.en.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let vol: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None)?;
            let meter: IAudioMeterInformation = d.Activate(CLSCTX_ALL, None)?;
            let cb: IAudioEndpointVolumeCallback = OnVolume(self.hwnd, self.vol_msg).into();
            vol.RegisterControlChangeNotify(&cb)?;
            Result::Ok(Endpoint { vol, cb, meter })
        };
        match make() {
            Ok(e) => self.ep = Some(e),
            Err(e) => crate::log(&format!("audio: {e}")),
        }
    }
    /// Volume 0..1 and mute.
    pub fn volume(&self) -> Option<(f32, bool)> {
        let e = self.ep.as_ref()?;
        unsafe { Some((e.vol.GetMasterVolumeLevelScalar().ok()?, e.vol.GetMute().ok()?.as_bool())) }
    }
    #[allow(dead_code)] // the bar shares this file and sets the volume from its panel
    pub fn set_volume(&self, v: f32) {
        if let Some(e) = &self.ep {
            unsafe {
                let _ = e.vol.SetMasterVolumeLevelScalar(v, std::ptr::null());
                let _ = e.vol.SetMute(v <= 0.0, std::ptr::null());
            }
        }
    }
    #[allow(dead_code)]
    pub fn set_mute(&self, on: bool) {
        if let Some(e) = &self.ep {
            let _ = unsafe { e.vol.SetMute(on, std::ptr::null()) };
        }
    }
    pub fn peak(&self) -> f32 {
        self.ep.as_ref().and_then(|e| unsafe { e.meter.GetPeakValue().ok() }).unwrap_or(0.0)
    }
}
