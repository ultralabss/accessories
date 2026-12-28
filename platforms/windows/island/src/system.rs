//! Processor, memory and network load, sampled only while they are on screen.
use std::time::Instant;
use windows::Win32::{
    Foundation::FILETIME,
    NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp},
    System::{SystemInformation::*, Threading::GetSystemTimes},
};

#[derive(Clone, Copy, Default)]
pub struct Load {
    pub cpu: f32,
    pub ram: f32,
    pub ram_used: u64,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
}

pub struct Sampler {
    at: Instant,
    /// Idle and total processor time.
    cpu: (u64, u64),
    net: (u64, u64),
}

fn cpu() -> (u64, u64) {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    let _ = unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) };
    let n = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    // Kernel time already includes idle time.
    (n(idle), n(kernel) + n(user))
}

/// Bytes received and sent by the real network cards since start.
fn net() -> (u64, u64) {
    let mut sum = (0, 0);
    unsafe {
        let mut t = std::ptr::null_mut();
        if GetIfTable2(&mut t).is_ok() {
            for r in std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize) {
                // Bit 0 marks hardware, so VPNs and virtual switches are not counted twice.
                if r.OperStatus == IfOperStatusUp && r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 {
                    sum = (sum.0 + r.InOctets, sum.1 + r.OutOctets);
                }
            }
            FreeMibTable(t as _);
        }
    }
    sum
}

impl Sampler {
    pub fn new() -> Sampler {
        Sampler { at: Instant::now(), cpu: cpu(), net: net() }
    }

    pub fn age(&self) -> f32 {
        self.at.elapsed().as_secs_f32()
    }

    pub fn sample(&mut self) -> Load {
        let new = Sampler::new();
        let secs = (new.at - self.at).as_secs_f64().max(0.05);
        let total = new.cpu.1.saturating_sub(self.cpu.1).max(1);
        let idle = new.cpu.0.saturating_sub(self.cpu.0);
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let _ = unsafe { GlobalMemoryStatusEx(&mut m) };
        let l = Load {
            cpu: (1.0 - idle as f32 / total as f32).clamp(0.0, 1.0),
            ram: m.dwMemoryLoad as f32 / 100.0,
            ram_used: m.ullTotalPhys - m.ullAvailPhys,
            down: new.net.0.saturating_sub(self.net.0) as f64 / secs,
            up: new.net.1.saturating_sub(self.net.1) as f64 / secs,
        };
        *self = new;
        l
    }
}
