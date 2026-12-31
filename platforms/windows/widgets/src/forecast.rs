//! Reads the forecast of MET Norway into what widgets show.
use crate::data::{day_of, weekday, DAYS_EN, DAYS_SK};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Seconds since 1970 of a time such as `2026-12-29T13:00:00Z`.
pub fn time(s: &str) -> Option<i64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    Some(day_of(n(0, 4)?, n(5, 7)?, n(8, 10)?) * 86_400 + n(11, 13)? * 3600 + n(14, 16)? * 60)
}

/// `now` in UTC; `local` turns such a time into ours. `describe` names the icon and the weather.
pub fn read(json: &[u8], now: i64, local: impl Fn(i64) -> i64, describe: impl Fn(&str) -> (String, String), sk: bool) -> Option<Value> {
    let v: Value = serde_json::from_slice(json).ok()?;
    struct Step {
        at: i64,
        temp: f64,
        wind: f64,
        wet: f64,
        rain: f64,
        symbol: String,
        hourly: bool,
    }
    let all: Vec<Step> = v["properties"]["timeseries"]
        .as_array()?
        .iter()
        .filter_map(|e| {
            let at = time(e["time"].as_str()?)?;
            let (d, i) = (&e["data"], &e["data"]["instant"]["details"]);
            let next = ["next_1_hours", "next_6_hours"].into_iter().find(|k| d[*k]["summary"]["symbol_code"].is_string())?;
            Some(Step {
                at: local(at),
                temp: i["air_temperature"].as_f64()?,
                wind: i["wind_speed"].as_f64().unwrap_or(0.0),
                wet: i["relative_humidity"].as_f64().unwrap_or(0.0),
                rain: d[next]["details"]["precipitation_amount"].as_f64().unwrap_or(0.0),
                symbol: d[next]["summary"]["symbol_code"].as_str()?.into(),
                hourly: next == "next_1_hours",
            })
        })
        .collect();
    let now = local(now);
    let from = all.iter().rposition(|s| s.at <= now).unwrap_or(0);
    let first = all.get(from)?;
    // An old forecast is worse than none.
    if (first.at - now).abs() > 7 * 3600 {
        return None;
    }
    let mut days: BTreeMap<i64, Vec<&Step>> = BTreeMap::new();
    for s in &all[from..] {
        days.entry(s.at.div_euclid(86_400)).or_default().push(s);
    }
    let today = now.div_euclid(86_400);
    let span = |l: &[&Step]| l.iter().fold((f64::MAX, f64::MIN), |a, s| (a.0.min(s.temp), a.1.max(s.temp)));
    // The last day often has a single hour.
    let days: Vec<_> = days.into_iter().filter(|(d, l)| *d == today || l.len() >= 3).take(7).collect();
    let (low, high) = days.iter().map(|d| span(&d.1)).fold((f64::MAX, f64::MIN), |a, b| (a.0.min(b.0), a.1.max(b.1)));
    let wide = (high - low).max(1.0);
    let short = |d: i64| {
        let w = if sk { DAYS_SK } else { DAYS_EN }[weekday(d)];
        if d == today { if sk { "Dnes" } else { "Today" }.to_string() } else { crate::data::capital(&w.chars().take(if sk { 2 } else { 3 }).collect::<String>()) }
    };
    let icon = |s: &str| describe(s).0;
    let list: Vec<_> = days
        .iter()
        .map(|(d, l)| {
            let (a, b) = span(l);
            // The weather around noon stands for the day.
            let noon = l.iter().min_by_key(|s| (s.at.rem_euclid(86_400) - 43_200).abs())?;
            Some(json!({"name": short(*d), "icon": icon(&noon.symbol), "low": a, "high": b, "from": (a - low) / wide, "to": (b - low) / wide, "rain": l.iter().map(|s| s.rain).sum::<f64>(), "text": describe(&noon.symbol).1}))
        })
        .collect::<Option<_>>()?;
    let hours: Vec<_> = all[from..].iter().filter(|s| s.hourly).take(24).enumerate().map(|(n, s)| json!({"name": if n == 0 { if sk { "Teraz" } else { "Now" }.to_string() } else { format!("{:02}", s.at.rem_euclid(86_400) / 3600) }, "icon": icon(&s.symbol), "temp": s.temp, "rain": s.rain})).collect();
    let (picture, words) = describe(&first.symbol);
    // The next wet hours, or the next wet day, in the words of the day.
    let wet = |s: &Step| if s.symbol.contains("snow") { 1 } else { 0 };
    let words_of = |k: usize| if sk { ["Dážď", "Sneženie"][k] } else { ["Rain", "Snow"][k] };
    let soon = all[from..].iter().take_while(|s| s.at < now + 12 * 3600).find(|s| s.rain >= 0.1);
    let millimetres = |v: f64| if sk { format!("{v:.1} mm").replace('.', ",") } else { format!("{v:.1} mm") };
    let rain = match soon {
        Some(s) if s.at <= now => {
            let end = all[from..].iter().find(|s| s.rain < 0.1 && s.hourly);
            let k = words_of(wet(s));
            match end {
                Some(e) => format!("{k} {} {:02}:00", if sk { "do" } else { "until" }, e.at.rem_euclid(86_400) / 3600),
                None => format!("{k}, {}", millimetres(days.first()?.1.iter().map(|s| s.rain).sum())),
            }
        }
        Some(s) => format!("{} {} {:02}:00", words_of(wet(s)), if sk { "od" } else { "from" }, s.at.rem_euclid(86_400) / 3600),
        None => days
            .iter()
            .skip(1)
            .map(|(d, l)| (*d, l.iter().map(|s| s.rain).sum::<f64>(), l.iter().find(|s| s.rain >= 0.1)))
            .find(|(_, mm, _)| *mm >= 0.5)
            .map_or_else(
                || if sk { "Najbližšie dni bez zrážok" } else { "Dry for the next days" }.into(),
                |(d, mm, s)| {
                    let k = words_of(s.map_or(0, |s| wet(s)));
                    let day = match (d - today, sk) {
                        (1, true) => "zajtra".into(),
                        (1, false) => "tomorrow".into(),
                        (_, true) => crate::data::date(d, "dddd", true).to_lowercase(),
                        _ => crate::data::date(d, "dddd", false),
                    };
                    format!("{k} {day}, {}", millimetres(mm))
                },
            ),
    };
    // The colour of the sky, dark enough for white writing.
    let sky = match picture.as_str() {
        "sun" | "sun-dim" => "#2f6cab",
        "moon" => "#1f2747",
        "cloud-sun" => "#3d5f88",
        "cloud-moon" => "#2a3350",
        _ => "#343c4a",
    };
    let (a, b) = span(&days.first()?.1);
    Some(json!({"ready": true, "temp": first.temp, "icon": picture, "text": words, "wind": first.wind * 3.6, "humidity": first.wet / 100.0, "low": a, "high": b, "hours": hours, "days": list, "rain": rain, "sky": sky}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_and_days() {
        let t0 = time("2026-12-30T00:00:00Z").unwrap();
        let steps: Vec<_> = (0..80)
            .map(|h| {
                let at = t0 + h * 3600;
                let (y, m, d) = crate::data::civil(at.div_euclid(86_400));
                let block = if h < 50 { "next_1_hours" } else { "next_6_hours" };
                json!({"time": format!("{y}-{m:02}-{d:02}T{:02}:00:00Z", at.rem_euclid(86_400) / 3600), "data": {"instant": {"details": {"air_temperature": h as f64 / 10.0, "wind_speed": 10.0}}, block: {"summary": {"symbol_code": "cloudy"}}}})
            })
            .collect();
        let j = json!({"properties": {"timeseries": steps}}).to_string();
        let v = read(j.as_bytes(), t0 + 5 * 3600 + 600, |t| t + 3600, |s| (s.into(), "Zamračené".into()), true).unwrap();
        assert_eq!((v["temp"].as_f64(), v["wind"].as_f64(), v["hours"][1]["name"].as_str()), (Some(0.5), Some(36.0), Some("07")));
        assert_eq!((v["days"][0]["name"].as_str(), v["days"][1]["name"].as_str()), (Some("Dnes"), Some("Št")));
        // Our midnight is an hour before that of the forecast.
        assert_eq!((v["days"][0]["high"].as_f64(), v["days"][1]["low"].as_f64()), (Some(2.2), Some(2.3)));
        assert_eq!(v["hours"].as_array().unwrap().len(), 24);
        assert!(read(j.as_bytes(), t0 + 40 * 86_400, |t| t, |_| Default::default(), true).is_none(), "too old");
        assert!(read(b"<html>", t0, |t| t, |_| Default::default(), true).is_none());
    }
}
