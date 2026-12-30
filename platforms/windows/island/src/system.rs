//! Load and temperatures, sampled by a background thread once at the start and then only while the island is open.
use std::{
    collections::HashMap,
    sync::{Condvar, Mutex},
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Wdk::Graphics::Direct3D::*,
    Win32::{
        Foundation::*,
        Graphics::Dxgi::*,
        NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp},
        Storage::FileSystem::GetDiskFreeSpaceExW,
        System::{Performance::*, SystemInformation::*, Threading::GetSystemTimes},
        UI::WindowsAndMessaging::PostMessageW,
    },
};

#[derive(Clone, Copy, Default)]
pub struct Load {
    pub cpu: f32,
    pub gpu: Option<f32>,
    /// Degrees Celsius; missing where Windows does not know them.
    pub cpu_temp: Option<f32>,
    pub gpu_temp: Option<f32>,
    /// Clock of the processor right now, GHz.
    pub ghz: Option<f32>,
    pub ram: f32,
    pub ram_used: u64,
    /// Used part of the system drive and free bytes.
    pub disk: f32,
    pub disk_free: u64,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
}

static LAST: Mutex<Option<Load>> = Mutex::new(None);
static WANTED: Mutex<bool> = Mutex::new(false);
static WAKE: Condvar = Condvar::new();
/// Milliseconds between samples.
#[allow(dead_code)] // the widgets look less often
pub static PACE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1000);

/// The newest sample.
pub fn latest() -> Load {
    LAST.lock().unwrap().unwrap_or_default()
}

pub fn watch(on: bool) {
    let mut w = WANTED.lock().unwrap();
    if *w != on {
        *w = on;
        WAKE.notify_one();
    }
}

/// Posts `msg` after every sample.
pub fn start(hwnd: HWND, msg: u32) {
    let hwnd = hwnd.0 as isize;
    std::thread::spawn(move || {
        let mut zones = Zones::default();
        // The first sample is taken right away, so that the page never starts empty.
        let mut first = true;
        loop {
            drop(WAKE.wait_while(WANTED.lock().unwrap(), |on| !*on && !first).unwrap());
            // Opened anew each time, so that nothing runs or stays open in the meantime.
            let mut s = Sampler::new();
            let mut pause = Duration::from_millis(250);
            loop {
                let (on, _) = WAKE.wait_timeout_while(WANTED.lock().unwrap(), pause, |on| *on || first).unwrap();
                if !*on && !first {
                    break;
                }
                drop(on);
                *LAST.lock().unwrap() = Some(s.sample(&mut zones));
                let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), msg, WPARAM(0), LPARAM(0)) };
                pause = Duration::from_millis(PACE.load(std::sync::atomic::Ordering::Relaxed));
                first = false;
            }
        }
    });
}

/// Windows has no real sensor for the processor, only the zones the board reports.
/// Many boards report a number that never moves, so a zone counts after it has changed.
#[derive(Default)]
struct Zones {
    first: HashMap<String, f64>,
    alive: Vec<String>,
}
impl Zones {
    fn update(&mut self, now: &[(String, f64)]) -> Option<f32> {
        for (name, v) in now {
            let first = *self.first.entry(name.clone()).or_insert(*v);
            if (first - v).abs() > 0.05 && !self.alive.contains(name) {
                self.alive.push(name.clone());
            }
        }
        now.iter().filter(|(n, v)| self.alive.contains(n) && (15.0..=115.0).contains(v)).map(|z| z.1 as f32).max_by(f32::total_cmp)
    }
}

/// Without the second flag a processor that runs above its rated clock would show only 100 %.
const FORMAT: PDH_FMT = PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000);

/// The clock of the whole processor, the number that Task Manager shows. The share needs two
/// samples, so the first time it is the rated clock.
fn ghz(clock: &[(String, f64)], speed: &[(String, f64)]) -> Option<f32> {
    let total = |v: &[(String, f64)]| v.iter().find(|v| v.0.eq_ignore_ascii_case("_Total")).map(|v| v.1).filter(|v| *v > 0.0);
    Some((total(clock)? * total(speed).unwrap_or(100.0) / 100_000.0) as f32)
}

/// Performance counters of Windows.
struct Counters {
    query: PDH_HQUERY,
    gpu: PDH_HCOUNTER,
    zones: PDH_HCOUNTER,
    /// Rated clock in MHz, and the share of it that is really reached.
    clock: PDH_HCOUNTER,
    speed: PDH_HCOUNTER,
}
impl Counters {
    fn new() -> Option<Counters> {
        unsafe {
            let mut c = Counters { query: Default::default(), gpu: Default::default(), zones: Default::default(), clock: Default::default(), speed: Default::default() };
            if PdhOpenQueryW(None, 0, &mut c.query) != 0 {
                return None;
            }
            PdhAddEnglishCounterW(c.query, w!("\\GPU Engine(*)\\Utilization Percentage"), 0, &mut c.gpu);
            PdhAddEnglishCounterW(c.query, w!("\\Thermal Zone Information(*)\\High Precision Temperature"), 0, &mut c.zones);
            PdhAddEnglishCounterW(c.query, w!("\\Processor Information(*)\\Processor Frequency"), 0, &mut c.clock);
            PdhAddEnglishCounterW(c.query, w!("\\Processor Information(*)\\% Processor Performance"), 0, &mut c.speed);
            PdhCollectQueryData(c.query);
            Some(c)
        }
    }
}
impl Drop for Counters {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

pub fn values(c: PDH_HCOUNTER) -> Vec<(String, f64)> {
    unsafe {
        let (mut size, mut n) = (0, 0);
        if c.is_invalid() || PdhGetFormattedCounterArrayW(c, FORMAT, &mut size, &mut n, None) != PDH_MORE_DATA {
            return vec![];
        }
        // The names lie behind the array in the same buffer.
        let mut buf = vec![0u64; size as usize / 8 + 1];
        let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        if PdhGetFormattedCounterArrayW(c, FORMAT, &mut size, &mut n, Some(items)) != 0 {
            return vec![];
        }
        std::slice::from_raw_parts(items, n as usize).iter().filter(|i| i.FmtValue.CStatus <= PDH_CSTATUS_NEW_DATA).map(|i| (i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue)).collect()
    }
}

/// Tells which processes let the graphics card encode video.
pub struct Encoders(PDH_HQUERY, PDH_HCOUNTER);
impl Encoders {
    pub fn new() -> Option<Encoders> {
        let mut e = Encoders(Default::default(), Default::default());
        unsafe {
            if PdhOpenQueryW(None, 0, &mut e.0) != 0 {
                return None;
            }
            PdhAddEnglishCounterW(e.0, w!("\\GPU Engine(*)\\Utilization Percentage"), 0, &mut e.1);
            PdhCollectQueryData(e.0);
        }
        Some(e)
    }
    /// Those that did so since the last call.
    pub fn busy(&self) -> Vec<u32> {
        unsafe { PdhCollectQueryData(self.0) };
        encoding(&values(self.1))
    }
    /// Percent of the busiest part of the graphics card for each process since the last call.
    #[allow(dead_code)] // for the task manager, which shares this file
    pub fn loads(&self) -> HashMap<u32, f32> {
        unsafe { PdhCollectQueryData(self.0) };
        per_process(&values(self.1))
    }
}
impl Drop for Encoders {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.0) };
    }
}
fn encoding(all: &[(String, f64)]) -> Vec<u32> {
    all.iter().filter(|(n, v)| *v > 0.0 && n.to_lowercase().contains("encode")).filter_map(|(n, _)| n.split('_').nth(1)?.parse().ok()).collect()
}

fn per_process(all: &[(String, f64)]) -> HashMap<u32, f32> {
    let mut parts: HashMap<&str, f64> = HashMap::new();
    for (name, v) in all.iter().filter(|v| v.1 > 0.0) {
        *parts.entry(name).or_default() += v;
    }
    let mut out: HashMap<u32, f32> = HashMap::new();
    for (name, v) in parts {
        if let Some(pid) = name.split('_').nth(1).and_then(|p| p.parse().ok()) {
            let most = out.entry(pid).or_default();
            *most = most.max(v.min(100.0) as f32);
        }
    }
    out
}

/// Load of the busiest part of one graphics card, counted over all programs.
fn gpu_load(all: &[(String, f64)], luid: LUID) -> Option<f32> {
    let card = format!("luid_0x{:08x}_0x{:08x}_", luid.HighPart, luid.LowPart);
    let mut parts: HashMap<&str, f64> = HashMap::new();
    for (name, v) in all {
        // pid_4_luid_0x00000000_0x0000d1f2_phys_0_eng_3_engtype_3d
        if let Some(at) = name.to_lowercase().find(&card) {
            *parts.entry(&name[at..]).or_default() += v;
        }
    }
    parts.values().copied().max_by(f64::total_cmp).map(|v| (v / 100.0).clamp(0.0, 1.0) as f32)
}

/// The card with the most memory of its own.
fn main_gpu() -> Option<LUID> {
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        (0..).map_while(|i| f.EnumAdapters1(i).ok()).filter_map(|a| a.GetDesc1().ok()).filter(|d| d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0).max_by_key(|d| d.DedicatedVideoMemory).map(|d| d.AdapterLuid)
    }
}

/// The same number Task Manager shows; integrated graphics have none.
fn gpu_temp(luid: LUID) -> Option<f32> {
    unsafe {
        let mut open = D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: luid, ..Default::default() };
        D3DKMTOpenAdapterFromLuid(&mut open).ok().ok()?;
        let mut data = D3DKMT_ADAPTER_PERFDATA::default();
        let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: open.hAdapter, Type: KMTQAITYPE_ADAPTERPERFDATA, pPrivateDriverData: &mut data as *mut _ as _, PrivateDriverDataSize: size_of_val(&data) as u32 };
        let r = D3DKMTQueryAdapterInfo(&mut q);
        let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: open.hAdapter });
        r.ok().ok()?;
        (data.Temperature > 0).then_some(data.Temperature as f32 / 10.0)
    }
}

struct Sampler {
    at: Instant,
    /// Idle and total processor time.
    cpu: (u64, u64),
    net: (u64, u64),
    counters: Option<Counters>,
    gpu: Option<LUID>,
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
    fn new() -> Sampler {
        Sampler { at: Instant::now(), cpu: cpu(), net: net(), counters: Counters::new(), gpu: main_gpu() }
    }

    fn sample(&mut self, zones: &mut Zones) -> Load {
        let (at, cpu, net) = (Instant::now(), cpu(), net());
        let secs = (at - self.at).as_secs_f64().max(0.05);
        let total = cpu.1.saturating_sub(self.cpu.1).max(1);
        let idle = cpu.0.saturating_sub(self.cpu.0);
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let (mut size, mut free) = (0u64, 0u64);
        let root = HSTRING::from(format!("{}\\", std::env::var("SystemDrive").unwrap_or("C:".into())));
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
            let _ = GetDiskFreeSpaceExW(&root, None, Some(&mut size), Some(&mut free));
        }
        let (mut gpu, mut cpu_temp, mut clock) = (None, None, None);
        if let Some(c) = &self.counters {
            unsafe { PdhCollectQueryData(c.query) };
            gpu = self.gpu.and_then(|g| gpu_load(&values(c.gpu), g));
            // Tenths of a kelvin.
            let now: Vec<_> = values(c.zones).into_iter().map(|(n, v)| (n, v / 10.0 - 273.15)).collect();
            cpu_temp = zones.update(&now);
            clock = ghz(&values(c.clock), &values(c.speed));
        }
        let l = Load {
            cpu: (1.0 - idle as f32 / total as f32).clamp(0.0, 1.0),
            gpu,
            cpu_temp,
            gpu_temp: self.gpu.and_then(gpu_temp),
            ghz: clock,
            ram: m.dwMemoryLoad as f32 / 100.0,
            ram_used: m.ullTotalPhys - m.ullAvailPhys,
            disk: 1.0 - free as f32 / size.max(1) as f32,
            disk_free: free,
            down: net.0.saturating_sub(self.net.0) as f64 / secs,
            up: net.1.saturating_sub(self.net.1) as f64 / secs,
        };
        (self.at, self.cpu, self.net) = (at, cpu, net);
        l
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busiest_engine_of_the_right_card() {
        let v = |pid: u32, low: &str, eng: &str, x: f64| (format!("pid_{pid}_luid_0x00000000_0x{low}_phys_0_eng_{eng}"), x);
        let all = [v(4, "0000D1F2", "0_engtype_3D", 20.0), v(9, "0000D1F2", "0_engtype_3D", 15.0), v(9, "0000D1F2", "4_engtype_VideoDecode", 30.0), v(9, "0000AAAA", "0_engtype_3D", 99.0)];
        assert_eq!(gpu_load(&all, LUID { LowPart: 0xD1F2, HighPart: 0 }), Some(0.35));
        assert_eq!(gpu_load(&all, LUID { LowPart: 1, HighPart: 0 }), None);
    }

    #[test]
    fn encoding_processes() {
        let v = |n: &str, x: f64| (n.to_string(), x);
        let all = [v("pid_26912_luid_0x00000000_0x0000D1F2_phys_0_eng_6_engtype_VideoEncode", 6.3), v("pid_4_luid_0x00000000_0x0000D1F2_phys_0_eng_6_engtype_VideoEncode", 0.0), v("pid_9_luid_0x00000000_0x0000D1F2_phys_0_eng_0_engtype_3D", 50.0)];
        assert_eq!(encoding(&all), [26912]);
    }

    #[test]
    fn busiest_part_of_each_process() {
        let v = |n: &str, x: f64| (n.to_string(), x);
        let m = per_process(&[v("pid_7_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 20.0), v("pid_7_luid_0x0_0x1_phys_0_eng_4_engtype_Copy", 30.0), v("pid_9_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 0.0)]);
        assert_eq!(m, HashMap::from([(7, 30.0)]));
    }

    #[test]
    fn clock_is_the_share_of_the_rated_one() {
        let v = |x: f64| vec![("0,0".to_string(), 1.0), ("_Total".to_string(), x)];
        assert_eq!(ghz(&v(3600.0), &v(125.0)), Some(4.5));
        assert_eq!(ghz(&v(3600.0), &[]), Some(3.6));
        assert_eq!(ghz(&[], &v(125.0)), None);
    }

    #[test]
    fn zones_that_never_move_are_ignored() {
        let mut z = Zones::default();
        let at = |a: f64, b: f64| [("board".to_string(), a), ("cpu".to_string(), b)];
        assert_eq!(z.update(&at(27.8, 45.0)), None);
        assert_eq!(z.update(&at(27.8, 47.0)), Some(47.0));
        assert_eq!(z.update(&at(27.8, 45.0)), Some(45.0));
    }
}
