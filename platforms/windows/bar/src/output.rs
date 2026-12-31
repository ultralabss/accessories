//! Where sound goes: the list of devices and switching between them.
//!
//! Windows has no documented way to choose the default device. `IPolicyConfig` is what its own
//! sound settings use and what tools such as EarTrumpet have relied on since Windows 7. Should
//! it ever go, the caller opens the sound settings instead.
#![allow(non_snake_case)]
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Media::Audio::*,
        System::Com::{StructuredStorage::PropVariantToStringAlloc, *},
        UI::WindowsAndMessaging::{FindWindowW, PostMessageW, RegisterWindowMessageW},
    },
};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Output {
    pub id: String,
    pub name: String,
    pub on: bool,
}

const PKEY_NAME: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    unsafe fn GetMixFormat(&self) -> HRESULT;
    unsafe fn GetDeviceFormat(&self) -> HRESULT;
    unsafe fn ResetDeviceFormat(&self) -> HRESULT;
    unsafe fn SetDeviceFormat(&self) -> HRESULT;
    unsafe fn GetProcessingPeriod(&self) -> HRESULT;
    unsafe fn SetProcessingPeriod(&self) -> HRESULT;
    unsafe fn GetShareMode(&self) -> HRESULT;
    unsafe fn SetShareMode(&self) -> HRESULT;
    unsafe fn GetPropertyValue(&self) -> HRESULT;
    unsafe fn SetPropertyValue(&self) -> HRESULT;
    unsafe fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}

unsafe fn text(p: PWSTR) -> String {
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as _));
    s
}

pub fn list() -> Result<Vec<Output>> {
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let now = en.GetDefaultAudioEndpoint(eRender, eMultimedia).and_then(|d| d.GetId()).map(|p| text(p)).unwrap_or_default();
        let all = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut v = vec![];
        for i in 0..all.GetCount()? {
            let d = all.Item(i)?;
            let id = text(d.GetId()?);
            let name = d.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&PKEY_NAME)).and_then(|p| PropVariantToStringAlloc(&p)).map(|p| text(p)).unwrap_or_default();
            v.push(Output { on: id == now, id, name });
        }
        Ok(v)
    }
}

pub fn choose(id: &str) -> Result<()> {
    unsafe {
        let p: IPolicyConfig = CoCreateInstance(&POLICY, None, CLSCTX_ALL)?;
        let id = HSTRING::from(id);
        // Our guard against Windows switching devices by itself (`../helpers`) is to let this one be.
        if let Ok(guard) = FindWindowW(w!("UltraHelpers"), None) {
            let _ = PostMessageW(Some(guard), RegisterWindowMessageW(w!("UltraAccessories.SoundChosen")), WPARAM(0), LPARAM(0));
        }
        for role in [eConsole, eMultimedia, eCommunications] {
            p.SetDefaultEndpoint(PCWSTR(id.as_ptr()), role).ok()?;
        }
        Ok(())
    }
}
