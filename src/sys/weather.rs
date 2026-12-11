use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeatherLocation {
    pub city: String,
    pub region: String,
    pub country: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeatherKind {
    ClearDay,
    ClearNight,
    PartlyCloudyDay,
    PartlyCloudyNight,
    Cloudy,
    Fog,
    Drizzle,
    Rain,
    Showers,
    Snow,
    Thunderstorm,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HourlyForecast {
    pub label: String,
    pub temp_c: i32,
    pub kind: WeatherKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyForecast {
    #[serde(default)]
    pub iso_date: String,
    pub label: String,
    pub low_c: i32,
    pub high_c: i32,
    pub kind: WeatherKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherSnapshot {
    pub city: String,
    pub region: String,
    pub temp_c: i32,
    pub feels_like_c: i32,
    pub high_c: i32,
    pub low_c: i32,
    pub humidity_pct: u8,
    pub wind_kmh: u16,
    pub condition: String,
    pub kind: WeatherKind,
    #[serde(default)]
    pub wmo_code: u32,
    pub is_day: bool,
    #[serde(default)]
    pub utc_offset_secs: i32,
    #[serde(default)]
    pub current_hour_iso: String,
    pub hourly: Vec<HourlyForecast>,
    #[serde(default)]
    pub daily: Vec<DailyForecast>,
    pub updated_unix: u64,
    pub has_data: bool,
    pub loading: bool,
    pub error: Option<String>,
    #[serde(default)]
    pub is_custom_location: bool,
}

impl Default for WeatherSnapshot {
    fn default() -> Self {
        Self {
            city: String::new(),
            region: String::new(),
            temp_c: 0,
            feels_like_c: 0,
            high_c: 0,
            low_c: 0,
            humidity_pct: 0,
            wind_kmh: 0,
            condition: String::new(),
            kind: WeatherKind::ClearDay,
            wmo_code: 0,
            is_day: true,
            utc_offset_secs: 0,
            current_hour_iso: String::new(),
            hourly: Vec::new(),
            daily: Vec::new(),
            updated_unix: 0,
            has_data: false,
            loading: false,
            error: None,
            is_custom_location: false,
        }
    }
}

pub fn wmo_symbolic_icon(code: u32, is_day: bool) -> &'static str {
    match code {
        0 => {
            if is_day {
                "weather-clear-symbolic"
            } else {
                "weather-clear-night-symbolic"
            }
        }
        1 | 2 => "weather-few-clouds-symbolic",
        3 | 45 | 48 => "weather-overcast-symbolic",
        51..=67 | 80..=82 => "weather-showers-symbolic",
        71..=77 | 85 | 86 => "weather-snow-symbolic",
        95..=99 => "weather-storm-symbolic",
        _ => "weather-overcast-symbolic",
    }
}

pub fn map_wmo_code(code: u16, is_day: bool) -> (WeatherKind, &'static str) {
    match code {
        0 => (
            if is_day {
                WeatherKind::ClearDay
            } else {
                WeatherKind::ClearNight
            },
            "Clear",
        ),
        1 | 2 => (
            if is_day {
                WeatherKind::PartlyCloudyDay
            } else {
                WeatherKind::PartlyCloudyNight
            },
            "Partly Cloudy",
        ),
        3 => (WeatherKind::Cloudy, "Overcast"),
        45 | 48 => (WeatherKind::Fog, "Foggy"),
        51..=57 => (WeatherKind::Drizzle, "Drizzle"),
        61..=67 => (WeatherKind::Rain, "Rain"),
        71..=77 | 85 | 86 => (WeatherKind::Snow, "Snow"),
        80..=82 => (WeatherKind::Showers, "Showers"),
        95..=99 => (WeatherKind::Thunderstorm, "Thunderstorm"),
        _ => (WeatherKind::Cloudy, "Cloudy"),
    }
}

pub fn format_short_hour(iso_time: &str) -> String {
    let hour_part = iso_time
        .split('T')
        .nth(1)
        .and_then(|t| t.get(..2))
        .and_then(|h| h.parse::<u8>().ok());
    match hour_part {
        Some(0) => "12 AM".to_string(),
        Some(h @ 1..=11) => format!("{h} AM"),
        Some(12) => "12 PM".to_string(),
        Some(h @ 13..=23) => format!("{} PM", h - 12),
        _ => iso_time.to_string(),
    }
}

pub fn short_weekday_from_iso(iso_date: &str) -> &'static str {
    let date_part = iso_date.split('T').next().unwrap_or(iso_date);
    let mut parts = date_part.split('-');
    let (Some(y), Some(m), Some(d)) = (
        parts.next().and_then(|s| s.parse::<i32>().ok()),
        parts.next().and_then(|s| s.parse::<i32>().ok()),
        parts.next().and_then(|s| s.parse::<i32>().ok()),
    ) else {
        return "---";
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return "---";
    }
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if m < 3 { y - 1 } else { y };
    let dow = (y + y / 4 - y / 100 + y / 400 + T[(m - 1) as usize] + d).rem_euclid(7);
    match dow {
        0 => "Sun",
        1 => "Mon",
        2 => "Tue",
        3 => "Wed",
        4 => "Thu",
        5 => "Fri",
        6 => "Sat",
        _ => "---",
    }
}

fn json_f64(val: Option<&Value>) -> Option<f64> {
    let v = val?;
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
}

pub fn parse_geocoding_payload(body: &str) -> Result<Vec<WeatherLocation>, String> {
    let v: Value = serde_json::from_str(body).map_err(|e| format!("geocoding json: {e}"))?;
    let Some(results_val) = v.get("results") else {
        return Ok(Vec::new());
    };
    if results_val.is_null() {
        return Ok(Vec::new());
    }
    let results = results_val
        .as_array()
        .ok_or("geocoding results is not an array")?;

    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for entry in results {
        let Some(city) = entry
            .get("name")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let Some(lat) = json_f64(entry.get("latitude")).filter(|x| x.is_finite()) else {
            continue;
        };
        let Some(lon) = json_f64(entry.get("longitude")).filter(|x| x.is_finite()) else {
            continue;
        };

        let region = entry
            .get("admin1")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        let country = entry
            .get("country")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .unwrap_or("")
            .to_string();

        let key = format!(
            "{}|{}|{}",
            city.to_ascii_lowercase(),
            region.to_ascii_lowercase(),
            country.to_ascii_lowercase()
        );
        if !seen.insert(key) {
            continue;
        }

        out.push(WeatherLocation {
            city: city.to_string(),
            region,
            country,
            lat,
            lon,
        });
        if out.len() >= 5 {
            break;
        }
    }

    Ok(out)
}

pub fn parse_open_meteo_payload(
    body: &str,
    city: &str,
    region: &str,
    updated_unix: u64,
) -> Result<WeatherSnapshot, String> {
    let v: Value = serde_json::from_str(body).map_err(|e| format!("open-meteo json: {e}"))?;
    let current = v.get("current").ok_or("open-meteo missing current")?;

    let temp_c = current
        .get("temperature_2m")
        .and_then(|x| x.as_f64())
        .ok_or("missing temperature_2m")?
        .round() as i32;
    let feels_like_c = current
        .get("apparent_temperature")
        .and_then(|x| x.as_f64())
        .map(|x| x.round() as i32)
        .unwrap_or(temp_c);
    let humidity_pct = current
        .get("relative_humidity_2m")
        .and_then(|x| x.as_f64())
        .map(|x| x.round().clamp(0.0, 100.0) as u8)
        .unwrap_or(0);
    let wind_kmh = current
        .get("wind_speed_10m")
        .and_then(|x| x.as_f64())
        .map(|x| x.round().clamp(0.0, u16::MAX as f64) as u16)
        .unwrap_or(0);
    let wmo = current
        .get("weather_code")
        .and_then(|x| x.as_u64())
        .unwrap_or(0) as u16;
    let is_day = current
        .get("is_day")
        .and_then(|x| x.as_i64())
        .map(|x| x != 0)
        .unwrap_or(true);
    let utc_offset_secs = v
        .get("utc_offset_seconds")
        .and_then(|x| x.as_i64())
        .unwrap_or(0)
        .clamp(i32::MIN as i64, i32::MAX as i64) as i32;

    let (kind, condition_label) = map_wmo_code(wmo, is_day);

    let daily = v.get("daily");
    let high_c = daily
        .and_then(|d| d.get("temperature_2m_max"))
        .and_then(|a| a.as_array())
        .and_then(|a| a.first())
        .and_then(|x| x.as_f64())
        .map(|x| x.round() as i32)
        .unwrap_or(temp_c);
    let low_c = daily
        .and_then(|d| d.get("temperature_2m_min"))
        .and_then(|a| a.as_array())
        .and_then(|a| a.first())
        .and_then(|x| x.as_f64())
        .map(|x| x.round() as i32)
        .unwrap_or(temp_c);

    let current_hour_iso = current
        .get("time")
        .and_then(|x| x.as_str())
        .and_then(|s| s.get(..13))
        .unwrap_or("")
        .to_string();

    let mut hourly_out = Vec::new();
    if let Some(hourly) = v.get("hourly") {
        let times = hourly.get("time").and_then(|x| x.as_array());
        let temps = hourly.get("temperature_2m").and_then(|x| x.as_array());
        let codes = hourly.get("weather_code").and_then(|x| x.as_array());
        let days = hourly.get("is_day").and_then(|x| x.as_array());

        if let (Some(times), Some(temps)) = (times, temps) {
            let start_idx = if !current_hour_iso.is_empty() {
                times
                    .iter()
                    .position(|t| {
                        t.as_str()
                            .is_some_and(|s| s.starts_with(current_hour_iso.as_str()))
                    })
                    .unwrap_or(0)
            } else {
                0
            };

            let count = times.len().min(temps.len());
            for (offset, idx) in (start_idx..count).take(5).enumerate() {
                let time_str = times[idx].as_str().unwrap_or("");
                let h_temp = temps[idx]
                    .as_f64()
                    .map(|x| x.round() as i32)
                    .unwrap_or(temp_c);
                let h_code = codes
                    .and_then(|c| c.get(idx))
                    .and_then(|x| x.as_u64())
                    .unwrap_or(wmo as u64) as u16;
                let h_is_day = days
                    .and_then(|d| d.get(idx))
                    .and_then(|x| x.as_i64())
                    .map(|x| x != 0)
                    .unwrap_or(is_day);

                let (h_kind, _) = map_wmo_code(h_code, h_is_day);
                let label = if offset == 0 {
                    "Now".to_string()
                } else {
                    format_short_hour(time_str)
                };

                hourly_out.push(HourlyForecast {
                    label,
                    temp_c: h_temp,
                    kind: h_kind,
                });
            }
        }
    }

    let mut daily_out = Vec::new();
    if let Some(d) = daily {
        let times = d.get("time").and_then(|x| x.as_array());
        let mins = d.get("temperature_2m_min").and_then(|x| x.as_array());
        let maxs = d.get("temperature_2m_max").and_then(|x| x.as_array());
        let codes = d.get("weather_code").and_then(|x| x.as_array());

        if let (Some(times), Some(mins), Some(maxs)) = (times, mins, maxs) {
            let count = times.len().min(mins.len()).min(maxs.len()).min(6);
            for idx in 0..count {
                let date_str = times[idx].as_str().unwrap_or("");
                let d_low = mins[idx]
                    .as_f64()
                    .map(|x| x.round() as i32)
                    .unwrap_or(temp_c);
                let d_high = maxs[idx]
                    .as_f64()
                    .map(|x| x.round() as i32)
                    .unwrap_or(temp_c);
                let d_code = codes
                    .and_then(|c| c.get(idx))
                    .and_then(|x| x.as_u64())
                    .unwrap_or(wmo as u64) as u16;
                let (d_kind, _) = map_wmo_code(d_code, true);
                let iso_date = date_str.split('T').next().unwrap_or(date_str).to_string();
                let label = if idx == 0 {
                    "Today".to_string()
                } else {
                    short_weekday_from_iso(date_str).to_string()
                };
                daily_out.push(DailyForecast {
                    iso_date,
                    label,
                    low_c: d_low,
                    high_c: d_high,
                    kind: d_kind,
                });
            }
        }
    }

    Ok(WeatherSnapshot {
        city: city.to_string(),
        region: region.to_string(),
        temp_c,
        feels_like_c,
        high_c,
        low_c,
        humidity_pct,
        wind_kmh,
        condition: condition_label.to_string(),
        kind,
        wmo_code: wmo as u32,
        is_day,
        utc_offset_secs,
        current_hour_iso,
        hourly: hourly_out,
        daily: daily_out,
        updated_unix,
        has_data: true,
        loading: false,
        error: None,
        is_custom_location: false,
    })
}

pub fn parse_ipwhois(body: &str) -> Result<WeatherLocation, String> {
    let v: Value = serde_json::from_str(body).map_err(|e| format!("ipwho.is json: {e}"))?;
    if v.get("success").and_then(|s| s.as_bool()) != Some(true) {
        return Err("ipwho.is lookup unsuccessful".into());
    }
    let lat = json_f64(v.get("latitude")).ok_or("ipwho.is missing latitude")?;
    let lon = json_f64(v.get("longitude")).ok_or("ipwho.is missing longitude")?;
    let region = v
        .get("region")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_string();
    let country = v
        .get("country")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_string();
    let city = v
        .get("city")
        .and_then(|s| s.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(if region.is_empty() { "Local" } else { &region })
        .to_string();
    Ok(WeatherLocation {
        city,
        region,
        country,
        lat,
        lon,
    })
}

#[cfg(target_os = "linux")]
pub fn fetch_weather_blocking(custom: Option<&WeatherLocation>) -> Result<WeatherSnapshot, String> {
    use std::process::Command;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn http_get(url: &str) -> Result<String, String> {
        let output = Command::new("curl")
            .args(["-fsSL", "--max-time", "8", url])
            .output()
            .map_err(|e| format!("curl launch failed: {e}"))?;
        if !output.status.success() {
            return Err(format!("curl failed with {}", output.status));
        }
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    let (loc, is_custom) = match custom {
        Some(c) => (c.clone(), true),
        None => {
            let body = http_get("https://ipwho.is/")?;
            (parse_ipwhois(&body)?, false)
        }
    };

    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m,is_day&hourly=temperature_2m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=6",
        loc.lat, loc.lon
    );
    let body = http_get(&url)?;
    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut snap = parse_open_meteo_payload(&body, &loc.city, &loc.region, now_unix)?;
    snap.is_custom_location = is_custom;
    Ok(snap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_open_meteo_payload_parses_current_hourly_and_daily() {
        let payload = r#"{
            "utc_offset_seconds": 28800,
            "current": {
                "time": "2026-12-12T14:00",
                "temperature_2m": 30.6,
                "apparent_temperature": 35.1,
                "relative_humidity_2m": 74,
                "weather_code": 2,
                "wind_speed_10m": 12.4,
                "is_day": 1
            },
            "hourly": {
                "time": ["2026-12-12T13:00", "2026-12-12T14:00", "2026-12-12T15:00", "2026-12-12T16:00"],
                "temperature_2m": [29.8, 30.6, 31.2, 30.1],
                "weather_code": [1, 2, 80, 3],
                "is_day": [1, 1, 1, 1]
            },
            "daily": {
                "time": ["2026-12-12", "2026-12-13"],
                "temperature_2m_max": [32.4, 31.0],
                "temperature_2m_min": [25.2, 24.8],
                "weather_code": [2, 95]
            }
        }"#;

        let snap = parse_open_meteo_payload(payload, "Singapore", "Central", 1_765_548_000)
            .expect("valid open-meteo payload");

        assert!(snap.has_data);
        assert_eq!(snap.city, "Singapore");
        assert_eq!(snap.temp_c, 31);
        assert_eq!(snap.feels_like_c, 35);
        assert_eq!(snap.humidity_pct, 74);
        assert_eq!(snap.wind_kmh, 12);
        assert_eq!(snap.high_c, 32);
        assert_eq!(snap.low_c, 25);
        assert_eq!(snap.condition, "Partly Cloudy");
        assert_eq!(snap.kind, WeatherKind::PartlyCloudyDay);
        assert_eq!(snap.hourly.len(), 3);
        assert_eq!(snap.hourly[0].label, "Now");
        assert_eq!(snap.hourly[1].label, "3 PM");
        assert_eq!(snap.hourly[1].kind, WeatherKind::Showers);
        assert_eq!(snap.daily.len(), 2);
        assert_eq!(snap.daily[0].label, "Today");
        assert_eq!(snap.daily[1].label, "Sun");
        assert_eq!(snap.daily[1].kind, WeatherKind::Thunderstorm);
    }

    #[test]
    fn parse_geocoding_payload_dedupes_and_limits_results() {
        let payload = r#"{
            "results": [
                {"name": "Tokyo", "latitude": 35.6895, "longitude": 139.6917, "admin1": "Tokyo", "country": "Japan"},
                {"name": "Tokyo", "latitude": 35.6895, "longitude": 139.6917, "admin1": "Tokyo", "country": "Japan"},
                {"name": "London", "latitude": 51.5085, "longitude": -0.1257, "admin1": "England", "country": "United Kingdom"}
            ]
        }"#;

        let locs = parse_geocoding_payload(payload).expect("valid geocoding");
        assert_eq!(locs.len(), 2);
        assert_eq!(locs[0].city, "Tokyo");
        assert_eq!(locs[1].country, "United Kingdom");
    }

    #[test]
    fn wmo_symbolic_icon_maps_all_weather_groups_cleanly() {
        assert_eq!(wmo_symbolic_icon(0, true), "weather-clear-symbolic");
        assert_eq!(wmo_symbolic_icon(0, false), "weather-clear-night-symbolic");
        assert_eq!(wmo_symbolic_icon(1, true), "weather-few-clouds-symbolic");
        assert_eq!(wmo_symbolic_icon(2, false), "weather-few-clouds-symbolic");
        assert_eq!(wmo_symbolic_icon(3, true), "weather-overcast-symbolic");
        assert_eq!(wmo_symbolic_icon(45, true), "weather-overcast-symbolic");
        assert_eq!(wmo_symbolic_icon(61, true), "weather-showers-symbolic");
        assert_eq!(wmo_symbolic_icon(80, false), "weather-showers-symbolic");
        assert_eq!(wmo_symbolic_icon(73, true), "weather-snow-symbolic");
        assert_eq!(wmo_symbolic_icon(95, true), "weather-storm-symbolic");
        assert_eq!(wmo_symbolic_icon(99, false), "weather-storm-symbolic");
    }
}
