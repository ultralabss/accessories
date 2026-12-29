//! While all of the internet goes through the tunnel: rules that keep names and IPv6 from going around it.
//! They belong to a session that Windows ends together with this process, so they can never stay behind.
use crate::{model::Profile, sys::*};
use std::{ffi::c_void, ptr::null_mut};
use windows::{
    core::{GUID, HSTRING, PWSTR},
    Win32::{Foundation::HANDLE, NetworkManagement::WindowsFilteringPlatform::*},
};

const LAYER: GUID = GUID::from_u128(0x6f1b7c0e_52a4_4d0b_9a1c_7d5b3e8f2c41);

pub struct Rules(HANDLE);
impl Drop for Rules {
    fn drop(&mut self) {
        unsafe { FwpmEngineClose0(self.0) };
    }
}
impl Rules {
    pub fn new(luid: u64, p: &Profile) -> Res<Rules> {
        let mut name = wide(ADAPTER);
        let display = FWPM_DISPLAY_DATA0 { name: PWSTR(name.as_mut_ptr()), description: PWSTR::null() };
        let session = FWPM_SESSION0 { displayData: display, flags: FWPM_SESSION_FLAG_DYNAMIC, txnWaitTimeoutInMSec: 5000, ..Default::default() };
        unsafe {
            let mut h = HANDLE::default();
            // 10: RPC_C_AUTHN_WINNT.
            ok("firewall", FwpmEngineOpen0(None, 10, None, Some(&session), &mut h))?;
            let r = Rules(h);
            ok("firewall", FwpmTransactionBegin0(h, 0))?;
            let layer = FWPM_SUBLAYER0 { subLayerKey: LAYER, displayData: display, weight: u16::MAX, ..Default::default() };
            ok("firewall", FwpmSubLayerAdd0(h, &layer, None))?;
            r.fill(display, luid, p)?;
            ok("firewall", FwpmTransactionCommit0(h))?;
            Ok(r)
        }
    }
    unsafe fn fill(&self, name: FWPM_DISPLAY_DATA0, luid: u64, p: &Profile) -> Res<()> {
        let mut luid = luid;
        let through = FWPM_FILTER_CONDITION0 {
            fieldKey: FWPM_CONDITION_IP_LOCAL_INTERFACE,
            matchType: FWP_MATCH_EQUAL,
            conditionValue: FWP_CONDITION_VALUE0 { r#type: FWP_UINT64, Anonymous: FWP_CONDITION_VALUE0_0 { uint64: &mut luid } },
        };
        let loopback = FWPM_FILTER_CONDITION0 {
            fieldKey: FWPM_CONDITION_FLAGS,
            matchType: FWP_MATCH_FLAGS_ALL_SET,
            conditionValue: FWP_CONDITION_VALUE0 { r#type: FWP_UINT32, Anonymous: FWP_CONDITION_VALUE0_0 { uint32: FWP_CONDITION_FLAG_IS_LOOPBACK } },
        };
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut app = App(null_mut());
        ok("firewall", FwpmGetAppIdFromFileName0(&HSTRING::from(exe.as_os_str()), &mut app.0))?;
        // The encrypted packets themselves, whatever port or kind of address the server has.
        let ours = FWPM_FILTER_CONDITION0 {
            fieldKey: FWPM_CONDITION_ALE_APP_ID,
            matchType: FWP_MATCH_EQUAL,
            conditionValue: FWP_CONDITION_VALUE0 { r#type: FWP_BYTE_BLOB_TYPE, Anonymous: FWP_CONDITION_VALUE0_0 { byteBlob: app.0 } },
        };
        let port = FWPM_FILTER_CONDITION0 {
            fieldKey: FWPM_CONDITION_IP_REMOTE_PORT,
            matchType: FWP_MATCH_EQUAL,
            conditionValue: FWP_CONDITION_VALUE0 { r#type: FWP_UINT16, Anonymous: FWP_CONDITION_VALUE0_0 { uint16: 53 } },
        };
        for layer in [FWPM_LAYER_ALE_AUTH_CONNECT_V4, FWPM_LAYER_ALE_AUTH_CONNECT_V6] {
            for c in [through, loopback, ours] {
                self.add(name, layer, 15, true, &mut [c])?;
            }
            if !p.dns.is_empty() {
                // Windows asks all connections at once and would tell the usual provider every name.
                self.add(name, layer, 10, false, &mut [port])?;
            }
        }
        if p.full(false) && !(p.full(true) && p.address.iter().any(|a| a.ip.is_ipv6())) {
            // The tunnel carries IPv4 only: IPv6 stays inside the home network.
            let mut near = [(0xfe80u16, 10), (0xfc00, 7), (0xff00, 8)].map(|(a, len)| {
                let mut v = FWP_V6_ADDR_AND_MASK { prefixLength: len, ..Default::default() };
                v.addr[..2].copy_from_slice(&a.to_be_bytes());
                v
            });
            for n in &mut near {
                let c = FWPM_FILTER_CONDITION0 {
                    fieldKey: FWPM_CONDITION_IP_REMOTE_ADDRESS,
                    matchType: FWP_MATCH_EQUAL,
                    conditionValue: FWP_CONDITION_VALUE0 { r#type: FWP_V6_ADDR_MASK, Anonymous: FWP_CONDITION_VALUE0_0 { v6AddrMask: n } },
                };
                self.add(name, FWPM_LAYER_ALE_AUTH_CONNECT_V6, 5, true, &mut [c])?;
            }
            self.add(name, FWPM_LAYER_ALE_AUTH_CONNECT_V6, 1, false, &mut [])?;
        }
        Ok(())
    }
    unsafe fn add(&self, name: FWPM_DISPLAY_DATA0, layer: GUID, weight: u8, allow: bool, when: &mut [FWPM_FILTER_CONDITION0]) -> Res<()> {
        let f = FWPM_FILTER0 {
            displayData: name,
            layerKey: layer,
            subLayerKey: LAYER,
            weight: FWP_VALUE0 { r#type: FWP_UINT8, Anonymous: FWP_VALUE0_0 { uint8: weight } },
            numFilterConditions: when.len() as u32,
            filterCondition: if when.is_empty() { null_mut() } else { when.as_mut_ptr() },
            action: FWPM_ACTION0 { r#type: if allow { FWP_ACTION_PERMIT } else { FWP_ACTION_BLOCK }, ..Default::default() },
            ..Default::default()
        };
        ok("firewall", FwpmFilterAdd0(self.0, &f, None, None))
    }
}
struct App(*mut FWP_BYTE_BLOB);
impl Drop for App {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { FwpmFreeMemory0(&mut self.0 as *mut _ as *mut *mut c_void) };
        }
    }
}
