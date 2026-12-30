//! How much each process sends and receives. Windows tells only administrators, as a stream of
//! events (ETW) from its own network code; nothing is put in between.
use std::{
    collections::HashMap,
    sync::Mutex,
};
use windows::{
    core::*,
    Win32::System::Diagnostics::Etw::*,
};

const NAME: &str = "UltraTasksNet";
/// Microsoft-Windows-Kernel-Network
const SOURCE: GUID = GUID::from_u128(0x7dd42a49_5329_4832_8dfd_43d979153a88);
static SUM: Mutex<Option<HashMap<u32, u64>>> = Mutex::new(None);

#[derive(Default)]
pub struct Net(Option<CONTROLTRACE_HANDLE>);

/// The description of the session with room for its name behind it.
#[repr(C)]
struct Props {
    p: EVENT_TRACE_PROPERTIES,
    name: [u16; 64],
}
fn props() -> Props {
    let mut p = Props { p: Default::default(), name: [0; 64] };
    p.p.Wnode.BufferSize = size_of::<Props>() as u32;
    p.p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
    p.p.Wnode.ClientContext = 1;
    p.p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
    p.p.FlushTimer = 1;
    p.p.LoggerNameOffset = std::mem::offset_of!(Props, name) as u32;
    p
}

/// Process and bytes of one event; both begin every one of them.
fn read(id: u16, data: &[u8]) -> Option<(u32, u64)> {
    // Sent and received over TCP and UDP, version 4 and 6 of the internet protocol.
    if !matches!(id, 10 | 11 | 26 | 27 | 42 | 43 | 58 | 59) {
        return None;
    }
    let n = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
    Some((n(0)?, n(4)? as u64))
}
unsafe extern "system" fn event(e: *mut EVENT_RECORD) {
    unsafe {
        let e = &*e;
        if e.UserData.is_null() {
            return;
        }
        let data = std::slice::from_raw_parts(e.UserData as *const u8, e.UserDataLength as usize);
        if let Some((pid, n)) = read(e.EventHeader.EventDescriptor.Id, data) {
            *SUM.lock().unwrap().get_or_insert_default().entry(pid).or_default() += n;
        }
    }
}

fn stop() {
    // By name, so that one left behind by a crash goes too.
    let _ = unsafe { ControlTraceW(CONTROLTRACE_HANDLE::default(), &HSTRING::from(NAME), &mut props().p, EVENT_TRACE_CONTROL_STOP) };
}

impl Net {
    pub fn on(&self) -> bool {
        self.0.is_some()
    }
    pub fn start(&mut self) {
        stop();
        let mut h = CONTROLTRACE_HANDLE::default();
        let mut go = || unsafe {
            StartTraceW(&mut h, &HSTRING::from(NAME), &mut props().p).ok()?;
            EnableTraceEx2(h, &SOURCE, EVENT_CONTROL_CODE_ENABLE_PROVIDER.0, TRACE_LEVEL_INFORMATION as u8, 0, 0, 0, None).ok()
        };
        if let Err(e) = go() {
            crate::log(&format!("network of programs: {e}"));
            return stop();
        }
        self.0 = Some(h);
        std::thread::spawn(|| unsafe {
            let mut name: Vec<u16> = NAME.encode_utf16().chain([0]).collect();
            let mut l = EVENT_TRACE_LOGFILEW { LoggerName: PWSTR(name.as_mut_ptr()), ..Default::default() };
            l.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
            l.Anonymous2.EventRecordCallback = Some(event);
            let t = OpenTraceW(&mut l);
            if t.Value != u64::MAX {
                // Until the session is stopped.
                let _ = ProcessTrace(&[t], None, None);
                let _ = CloseTrace(t);
            }
        });
    }
    /// Bytes since the last call.
    pub fn take(&mut self) -> HashMap<u32, u64> {
        SUM.lock().unwrap().take().unwrap_or_default()
    }
}
/// The session would go on without us.
pub fn end() {
    stop();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events() {
        let d = [7, 0, 0, 0, 0xdc, 5, 0, 0, 1, 2, 3, 4];
        assert_eq!(read(10, &d), Some((7, 1500)));
        assert_eq!(read(12, &d), None);
        assert_eq!(read(11, &d[..6]), None);
    }
}
