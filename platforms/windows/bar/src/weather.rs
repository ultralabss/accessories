//! Weather from MET Norway (api.met.no, CC BY 4.0). Only a position rounded to about
//! a kilometre is sent, at most every half an hour.
use crate::icons;
use std::{
    sync::{
        mpsc::{channel, Sender},
        Arc, Mutex,
    },
    time::Duration,
};
use windows::{
    core::*,
    Devices::Geolocation::*,
    Win32::{
        Foundation::*,
        Networking::WinHttp::*,
        System::{Com::*, SystemInformation::*, Time::*},
        UI::WindowsAndMessaging::PostMessageW,
    },
};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Hour {
    /// Local hour of the day.
    pub hour: u16,
    pub temp: f32,
    pub symbol: String,
}
#[derive(Clone, Default, PartialEq, Debug)]
pub enum Weather {
    #[default]
    Waiting,
    /// Windows does not tell where we are.
    NoPlace,
    Failed,
    Ready(Vec<Hour>),
}
pub type Slot = Arc<Mutex<Weather>>;

/// Icon and wording for a symbol code such as `partlycloudy_night`.
pub fn describe(code: &str, sk: bool) -> (&'static str, &'static str) {
    let night = code.ends_with("_night");
    let base = code.split('_').next().unwrap_or("");
    let pick = |i, s, e| (i, if sk { s } else { e });
    match base {
        "clearsky" => pick(if night { icons::MOON } else { icons::SUN }, "Jasno", "Clear"),
        "fair" => pick(if night { icons::MOON } else { icons::SUN }, "Prevažne jasno", "Mostly clear"),
        "partlycloudy" => pick(if night { icons::CLOUD_MOON } else { icons::CLOUD_SUN }, "Polooblačno", "Partly cloudy"),
        "fog" => pick(icons::CLOUD_FOG, "Hmla", "Fog"),
        b if b.contains("thunder") => pick(icons::CLOUD_LIGHTNING, "Búrky", "Thunderstorms"),
        b if b.contains("snow") => pick(icons::CLOUD_SNOW, "Sneženie", "Snow"),
        b if b.contains("sleet") => pick(icons::CLOUD_SNOW, "Dážď so snehom", "Sleet"),
        b if b.starts_with("light") && b.contains("rain") => pick(icons::CLOUD_DRIZZLE, "Slabý dážď", "Light rain"),
        b if b.contains("rain") => pick(icons::CLOUD_RAIN, "Dážď", "Rain"),
        _ => pick(icons::CLOUD, "Zamračené", "Cloudy"),
    }
}

/// Year, month, day and hour of a time such as `2026-12-29T13:00:00Z`.
fn utc(s: &str) -> Option<SYSTEMTIME> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<u16>().ok();
    Some(SYSTEMTIME { wYear: n(0, 4)?, wMonth: n(5, 7)?, wDay: n(8, 10)?, wHour: n(11, 13)?, ..Default::default() })
}

fn parse(json: &[u8], now: SYSTEMTIME, local: impl Fn(SYSTEMTIME) -> u16) -> Option<Vec<Hour>> {
    let v: serde_json::Value = serde_json::from_slice(json).ok()?;
    let key = |t: &SYSTEMTIME| (t.wYear, t.wMonth, t.wDay, t.wHour);
    let hours: Vec<Hour> = v["properties"]["timeseries"]
        .as_array()?
        .iter()
        .filter_map(|e| {
            let t = utc(e["time"].as_str()?)?;
            if key(&t) < key(&now) {
                return None;
            }
            let d = &e["data"];
            let symbol = ["next_1_hours", "next_6_hours"].iter().find_map(|k| d[*k]["summary"]["symbol_code"].as_str())?;
            Some(Hour { hour: local(t), temp: d["instant"]["details"]["air_temperature"].as_f64()? as f32, symbol: symbol.into() })
        })
        .take(7)
        .collect();
    (!hours.is_empty()).then_some(hours)
}

fn local_hour(t: SYSTEMTIME) -> u16 {
    let mut l = SYSTEMTIME::default();
    let _ = unsafe { SystemTimeToTzSpecificLocalTime(None, &t, &mut l) };
    l.wHour
}

pub fn locate() -> Result<(f64, f64)> {
    if Geolocator::RequestAccessAsync()?.join()? != GeolocationAccessStatus::Allowed {
        return Err(E_ACCESSDENIED.into());
    }
    let g = Geolocator::new()?;
    let near: windows::Foundation::IReference<u32> = windows::Foundation::PropertyValue::CreateUInt32(5000)?.cast()?;
    g.SetDesiredAccuracyInMeters(&near)?;
    let p = g.GetGeopositionAsync()?.join()?.Coordinate()?.Point()?.Position()?;
    Ok((p.Latitude, p.Longitude))
}

pub fn download(path: &str) -> Result<Vec<u8>> {
    struct Handle(*mut core::ffi::c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                let _ = unsafe { WinHttpCloseHandle(self.0) };
            }
        }
    }
    let open = |h: *mut core::ffi::c_void| if h.is_null() { Err(Error::from_thread()) } else { Ok(Handle(h)) };
    unsafe {
        let s = open(WinHttpOpen(w!("UltraAccessories/0.1"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        let c = open(WinHttpConnect(s.0, w!("api.met.no"), 443, 0))?;
        let r = open(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(path), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        if code != 200 {
            return Err(Error::new(E_FAIL, format!("HTTP {code}")));
        }
        let mut out = vec![];
        loop {
            let (mut b, mut n) = ([0u8; 16384], 0);
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            if n == 0 || out.len() > 4 << 20 {
                return Ok(out);
            }
            out.extend_from_slice(&b[..n as usize]);
        }
    }
}

fn fetch(place: Option<(f64, f64)>) -> Weather {
    let Some((lat, lon)) = place.or_else(|| locate().map_err(|e| crate::log(&format!("location: {e}"))).ok()) else { return Weather::NoPlace };
    match download(&format!("/weatherapi/locationforecast/2.0/compact?lat={lat:.2}&lon={lon:.2}")) {
        Ok(b) => match parse(&b, unsafe { GetSystemTime() }, local_hour) {
            Some(h) => Weather::Ready(h),
            None => Weather::Failed,
        },
        Err(e) => {
            crate::log(&format!("weather: {e}"));
            Weather::Failed
        }
    }
}

/// What to show and from where; `None` turns the weather off, `Some(None)` asks Windows for the place.
pub type Order = Option<Option<(f64, f64)>>;

pub fn start(owner: HWND, msg: u32, slot: Slot) -> Sender<Order> {
    let (tx, rx) = channel::<Order>();
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut order: Order = None;
        loop {
            let mut wait = Duration::from_secs(86_400);
            if let Some(place) = order {
                let new = fetch(place);
                wait = Duration::from_secs(if matches!(new, Weather::Ready(_)) { 1800 } else { 300 });
                let mut s = slot.lock().unwrap();
                // A short outage keeps the last forecast.
                if !(new == Weather::Failed && matches!(*s, Weather::Ready(_))) {
                    *s = new;
                }
                drop(s);
                let _ = unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0)) };
            }
            match rx.recv_timeout(wait) {
                Ok(o) => order = o,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_forecast() {
        let e = |t: &str, temp: f32, block: &str| format!(r#"{{"time":"{t}","data":{{"instant":{{"details":{{"air_temperature":{temp}}}}},"{block}":{{"summary":{{"symbol_code":"lightrain"}}}}}}}}"#);
        let json = format!(r#"{{"properties":{{"timeseries":[{},{},{}]}}}}"#, e("2026-12-28T22:00:00Z", 1.0, "next_1_hours"), e("2026-12-28T23:00:00Z", -2.4, "next_1_hours"), e("2026-12-29T00:00:00Z", 3.0, "next_6_hours"));
        let now = SYSTEMTIME { wYear: 2026, wMonth: 12, wDay: 28, wHour: 23, wMinute: 40, ..Default::default() };
        let h = parse(json.as_bytes(), now, |t| (t.wHour + 1) % 24).unwrap();
        assert_eq!((h.len(), h[0].hour, h[0].temp, h[1].hour), (2, 0, -2.4, 1));
        assert_eq!(describe(&h[0].symbol, true).1, "Slabý dážď");
        assert_eq!(parse(b"<html>", now, |_| 0), None);
    }

    #[test]
    fn symbols() {
        assert_eq!(describe("clearsky_night", false), (icons::MOON, "Clear"));
        assert_eq!(describe("rainshowersandthunder_day", false).1, "Thunderstorms");
        assert_eq!(describe("heavysnow", false).1, "Snow");
        assert_eq!(describe("something new", false).1, "Cloudy");
    }
}
