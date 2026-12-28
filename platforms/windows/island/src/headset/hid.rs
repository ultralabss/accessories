//! Plain access to vendor HID interfaces: finding, opening, timed reads and writes.
use std::time::{Duration, Instant};
use windows::{
    core::*,
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*},
        Foundation::*,
        Storage::FileSystem::*,
        System::{Threading::*, IO::*},
    },
};

pub type Id = (u16, u16);

/// Vendor and product from an interface path or a device id.
pub fn id(path: &str) -> Option<Id> {
    let p = path.to_ascii_lowercase();
    let hex = |k: &str| p.find(k).and_then(|i| p.get(i + 4..i + 8)).and_then(|h| u16::from_str_radix(h, 16).ok());
    Some((hex("vid_")?, hex("pid_")?))
}

/// Splits a list of zero-terminated strings.
pub fn strings(list: &[u16]) -> Vec<String> {
    list.split(|c| *c == 0).take_while(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
}

/// Paths of all connected USB HID interfaces.
pub fn interfaces() -> Vec<(Id, String)> {
    unsafe {
        let hid = HidD_GetHidGuid();
        let mut n = 0;
        if CM_Get_Device_Interface_List_SizeW(&mut n, &hid, None, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        // A device may be plugged in between the two calls.
        let mut list = vec![0u16; n as usize + 1024];
        if CM_Get_Device_Interface_ListW(&hid, None, &mut list, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return vec![];
        }
        strings(&list).into_iter().filter_map(|p| Some((id(&p)?, p))).collect()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Caps {
    pub page: u16,
    pub usage: u16,
    pub input: usize,
    pub output: usize,
}

fn open(path: &str, access: u32) -> Result<Owned<HANDLE>> {
    unsafe { CreateFileW(&HSTRING::from(path), access, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).map(|h| Owned::new(h)) }
}

/// What an interface is for. Asks for no access, so it works on any of them.
pub fn caps(path: &str) -> Result<Caps> {
    unsafe {
        let file = open(path, 0)?;
        let mut data = PHIDP_PREPARSED_DATA::default();
        if !HidD_GetPreparsedData(*file, &mut data) {
            return Err(Error::from_thread());
        }
        let mut c = HIDP_CAPS::default();
        let ok = HidP_GetCaps(data, &mut c) == HIDP_STATUS_SUCCESS;
        let _ = HidD_FreePreparsedData(data);
        if !ok {
            return Err(E_FAIL.into());
        }
        Ok(Caps { page: c.UsagePage, usage: c.Usage, input: c.InputReportByteLength as usize, output: c.OutputReportByteLength as usize })
    }
}

pub struct Hid {
    file: Owned<HANDLE>,
    event: Owned<HANDLE>,
    pub caps: Caps,
}

impl Hid {
    pub fn open(path: &str, caps: Caps) -> Result<Hid> {
        unsafe {
            let file = open(path, GENERIC_READ.0 | GENERIC_WRITE.0)?;
            let event = Owned::new(CreateEventW(None, true, false, None)?);
            let _ = HidD_FlushQueue(*file);
            Ok(Hid { file, event, caps })
        }
    }

    /// Finishes an overlapped call. `None` on timeout.
    fn finish(&self, started: Result<()>, o: &OVERLAPPED, timeout: Duration) -> Result<Option<usize>> {
        unsafe {
            if let Err(e) = started {
                if e.code() != ERROR_IO_PENDING.to_hresult() {
                    return Err(e);
                }
            }
            if WaitForSingleObject(*self.event, timeout.as_millis() as u32) != WAIT_OBJECT_0 {
                let _ = CancelIoEx(*self.file, Some(o));
            }
            // Waits for the cancelled call too, because it still owns the buffer.
            let mut n = 0;
            match GetOverlappedResult(*self.file, o, &mut n, true) {
                Ok(()) => Ok(Some(n as usize)),
                Err(e) if e.code() == ERROR_OPERATION_ABORTED.to_hresult() => Ok(None),
                Err(e) => Err(e),
            }
        }
    }

    /// Sends one report, report id first, padded with zeros to the length Windows wants.
    pub fn write(&self, report: &[u8]) -> Result<()> {
        if report.len() > self.caps.output {
            return Err(ERROR_BAD_LENGTH.into());
        }
        let mut r = report.to_vec();
        r.resize(self.caps.output, 0);
        let mut o = OVERLAPPED { hEvent: *self.event, ..Default::default() };
        let started = unsafe { WriteFile(*self.file, Some(&r), None, Some(&mut o)) };
        self.finish(started, &o, Duration::from_millis(800))?.map(|_| ()).ok_or_else(|| ERROR_TIMEOUT.into())
    }

    /// The next report, report id first; `None` when `until` passes.
    pub fn read(&self, until: Instant) -> Result<Option<Vec<u8>>> {
        let mut r = vec![0; self.caps.input.max(1)];
        let mut o = OVERLAPPED { hEvent: *self.event, ..Default::default() };
        let started = unsafe { ReadFile(*self.file, Some(&mut r), None, Some(&mut o)) };
        let n = self.finish(started, &o, until.saturating_duration_since(Instant::now()))?;
        Ok(n.map(|n| {
            r.truncate(n);
            r
        }))
    }

    /// Reads until `pick` finds something or the time is up.
    pub fn wait<T>(&self, ms: u64, mut pick: impl FnMut(&[u8]) -> Option<T>) -> Result<Option<T>> {
        let until = Instant::now() + Duration::from_millis(ms);
        // A receiver may send other reports without a pause, so the clock is checked as well.
        while Instant::now() < until {
            let Some(r) = self.read(until)? else { break };
            if let Some(v) = pick(&r) {
                return Ok(Some(v));
            }
        }
        Ok(None)
    }

    pub fn input_report(&self, report_id: u8) -> Result<Vec<u8>> {
        let mut r = vec![0u8; self.caps.input.max(2)];
        r[0] = report_id;
        if unsafe { HidD_GetInputReport(*self.file, r.as_mut_ptr() as _, r.len() as u32) } { Ok(r) } else { Err(Error::from_thread()) }
    }
}
