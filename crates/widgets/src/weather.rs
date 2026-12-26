//! Open-Meteo forecast (no API key). Refreshed every 10 minutes.

use std::time::Duration;

use chrono::{NaiveDate, NaiveDateTime, Timelike};
use serde::Deserialize;
use tvdash_core::{
    config::Units,
    models::{DayWeather, HourWeather, Place, Weather},
};

use crate::{Result, WidgetError};

pub const REFRESH: Duration = Duration::from_secs(10 * 60);
pub const DEFAULT_BASE: &str = "https://api.open-meteo.com";
pub const GEOCODING_BASE: &str = "https://geocoding-api.open-meteo.com";

/// `None` when no location is configured (0, 0 is the default placeholder).
pub fn location(lat: f64, lon: f64) -> Option<(f64, f64)> {
    (lat != 0.0 || lon != 0.0).then_some((lat, lon))
}

pub async fn fetch(
    http: &reqwest::Client,
    base: &str,
    (lat, lon): (f64, f64),
    units: Units,
    timezone: &str,
) -> Result<Weather> {
    let unit = match units {
        Units::Fahrenheit => "fahrenheit",
        Units::Celsius => "celsius",
    };
    let wind_unit = match units {
        Units::Fahrenheit => "mph",
        Units::Celsius => "kmh",
    };
    let tz = if timezone.is_empty() { "auto" } else { timezone };
    let resp = http
        .get(format!("{}/v1/forecast", base.trim_end_matches('/')))
        .query(&[
            ("latitude", lat.to_string()),
            ("longitude", lon.to_string()),
            (
                "current",
                "temperature_2m,apparent_temperature,weather_code,is_day,wind_speed_10m,relative_humidity_2m".into(),
            ),
            (
                "hourly",
                "temperature_2m,weather_code,is_day,precipitation_probability".into(),
            ),
            ("forecast_hours", "72".into()),
            (
                "daily",
                "temperature_2m_max,temperature_2m_min,weather_code,precipitation_probability_max".into(),
            ),
            ("forecast_days", "6".into()),
            ("temperature_unit", unit.into()),
            ("wind_speed_unit", wind_unit.into()),
            ("timezone", tz.into()),
        ])
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(WidgetError::Status(status.as_u16()));
    }
    let f: Forecast = resp.json().await?;
    Ok(parse_forecast(f))
}

fn parse_dt(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M")
        .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S"))
        .ok()
}

fn parse_forecast(f: Forecast) -> Weather {
    let cur_hour = parse_dt(&f.current.time)
        .and_then(|dt| dt.date().and_hms_opt(dt.hour(), 0, 0));

    let mut hourly = Vec::new();
    for (i, time_str) in f.hourly.time.iter().enumerate() {
        let Some(at) = parse_dt(time_str) else { continue };
        if let Some(ch) = cur_hour
            && at < ch
        {
            continue;
        }
        let Some(Some(temp)) = f.hourly.temperature_2m.get(i).copied() else { continue };
        let code = f.hourly.weather_code.get(i).copied().flatten().unwrap_or(f.current.weather_code);
        let is_day = f.hourly.is_day.get(i).copied().flatten().unwrap_or(1) != 0;
        let precip_pct = f
            .hourly
            .precipitation_probability
            .get(i)
            .copied()
            .flatten()
            .map(|p| p.clamp(0, 100) as u8);
        hourly.push(HourWeather {
            at,
            temp,
            code,
            is_day,
            precip_pct,
        });
        if hourly.len() >= 72 {
            break;
        }
    }

    let mut daily = Vec::new();
    for (i, date_str) in f.daily.time.iter().enumerate() {
        let Ok(date) = NaiveDate::parse_from_str(date_str, "%Y-%m-%d") else { continue };
        let Some(Some(high)) = f.daily.temperature_2m_max.get(i).copied() else { continue };
        let Some(Some(low)) = f.daily.temperature_2m_min.get(i).copied() else { continue };
        let code = f.daily.weather_code.get(i).copied().flatten().unwrap_or(f.current.weather_code);
        let precip_pct = f
            .daily
            .precipitation_probability_max
            .get(i)
            .copied()
            .flatten()
            .map(|p| p.clamp(0, 100) as u8);
        daily.push(DayWeather {
            date,
            high,
            low,
            code,
            precip_pct,
        });
        // Today and the 5 after it.
        if daily.len() >= 6 {
            break;
        }
    }

    Weather {
        temperature: f.current.temperature_2m,
        code: f.current.weather_code,
        condition: condition(f.current.weather_code).into(),
        high: f.daily.temperature_2m_max.first().copied().flatten(),
        low: f.daily.temperature_2m_min.first().copied().flatten(),
        feels_like: f.current.apparent_temperature,
        is_day: f.current.is_day.unwrap_or(1) != 0,
        wind: f.current.wind_speed_10m,
        humidity: f.current.relative_humidity_2m.map(|h| h.clamp(0, 100) as u8),
        hourly,
        daily,
    }
}

/// Places matching a name (Open-Meteo geocoding, no key), best match first.
pub async fn geocode(http: &reqwest::Client, base: &str, name: &str) -> Result<Vec<Place>> {
    #[derive(Deserialize)]
    struct Resp {
        #[serde(default)]
        results: Vec<Raw>,
    }
    #[derive(Deserialize)]
    struct Raw {
        name: String,
        latitude: f64,
        longitude: f64,
        #[serde(default)]
        admin1: Option<String>,
        #[serde(default)]
        country: Option<String>,
        #[serde(default)]
        timezone: Option<String>,
    }
    let resp = http
        .get(format!("{}/v1/search", base.trim_end_matches('/')))
        .query(&[("name", name.trim()), ("count", "8"), ("language", "en"), ("format", "json")])
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(WidgetError::Status(status.as_u16()));
    }
    let r: Resp = resp.json().await?;
    Ok(r.results
        .into_iter()
        .map(|p| {
            let label = [Some(p.name.clone()), p.admin1, p.country]
                .into_iter()
                .flatten()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            Place { label, latitude: p.latitude, longitude: p.longitude, timezone: p.timezone.unwrap_or_default() }
        })
        .collect())
}

/// WMO weather interpretation codes, as used by Open-Meteo.
pub fn condition(code: u8) -> &'static str {
    match code {
        0 => "Clear",
        1 => "Mainly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 | 53 | 55 => "Drizzle",
        56 | 57 => "Freezing drizzle",
        61 => "Light rain",
        63 => "Rain",
        65 => "Heavy rain",
        66 | 67 => "Freezing rain",
        71 => "Light snow",
        73 => "Snow",
        75 => "Heavy snow",
        77 => "Snow grains",
        80..=82 => "Showers",
        85 | 86 => "Snow showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm, hail",
        _ => "—",
    }
}

/// Icon glyph id for a WMO weather code + day/night flag.
pub fn weather_glyph(code: u8, is_day: bool) -> &'static str {
    match code {
        0 | 1 => if is_day { "clear-day" } else { "clear-night" },
        2 => if is_day { "partly-day" } else { "partly-night" },
        3 => "cloud",
        45 | 48 => "fog",
        51 | 53 | 55 => "drizzle",
        56 | 57 | 66 | 67 => "sleet",
        61 | 63 | 65 | 80..=82 => "rain",
        71 | 73 | 75 | 77 | 85 | 86 => "snow",
        95 | 96 | 99 => "storm",
        _ => "cloud",
    }
}

#[derive(Debug, Deserialize)]
struct Forecast {
    current: Current,
    #[serde(default)]
    hourly: Hourly,
    #[serde(default)]
    daily: Daily,
}

#[derive(Debug, Deserialize)]
struct Current {
    #[serde(default)]
    time: String,
    temperature_2m: f64,
    #[serde(default)]
    apparent_temperature: Option<f64>,
    weather_code: u8,
    #[serde(default)]
    is_day: Option<u8>,
    #[serde(default)]
    wind_speed_10m: Option<f64>,
    #[serde(default)]
    relative_humidity_2m: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
struct Hourly {
    #[serde(default)]
    time: Vec<String>,
    #[serde(default)]
    temperature_2m: Vec<Option<f64>>,
    #[serde(default)]
    weather_code: Vec<Option<u8>>,
    #[serde(default)]
    is_day: Vec<Option<u8>>,
    #[serde(default)]
    precipitation_probability: Vec<Option<i64>>,
}

#[derive(Debug, Default, Deserialize)]
struct Daily {
    #[serde(default)]
    time: Vec<String>,
    #[serde(default)]
    temperature_2m_max: Vec<Option<f64>>,
    #[serde(default)]
    temperature_2m_min: Vec<Option<f64>>,
    #[serde(default)]
    weather_code: Vec<Option<u8>>,
    #[serde(default)]
    precipitation_probability_max: Vec<Option<i64>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_forecast() {
        let f: Forecast = serde_json::from_str(
            r#"{"latitude":41.9,"current":{"time":"2026-11-11T21:00","temperature_2m":48.3,"apparent_temperature":43.1,"weather_code":2,"is_day":0,"wind_speed_10m":11.5,"relative_humidity_2m":72},
                "hourly":{"time":["2026-11-11T20:00","2026-11-11T21:00","2026-11-11T22:00"],"temperature_2m":[49.0,48.3,46.1],"weather_code":[2,2,3],"is_day":[0,0,0],"precipitation_probability":[10,20,45]},
                "daily":{"time":["2026-11-11","2026-11-12"],"temperature_2m_max":[55.1,52.0],"temperature_2m_min":[39.0,35.5],"weather_code":[2,61],"precipitation_probability_max":[20,70]}}"#,
        )
        .unwrap();
        let w = parse_forecast(f);
        assert_eq!((w.temperature, w.code, w.is_day), (48.3, 2, false));
        assert_eq!((w.feels_like, w.wind, w.humidity), (Some(43.1), Some(11.5), Some(72)));
        // 20:00 is before current.time (21:00), so hourly starts at 21:00
        assert_eq!(w.hourly.len(), 2);
        assert_eq!(w.hourly[0].at.hour(), 21);
        assert_eq!(w.hourly[1].precip_pct, Some(45));
        assert_eq!(w.daily.len(), 2);
        assert_eq!(w.daily[1].code, 61);
    }

    #[test]
    fn glyph_day_and_night() {
        assert_eq!(weather_glyph(0, true), "clear-day");
        assert_eq!(weather_glyph(0, false), "clear-night");
        assert_eq!(weather_glyph(2, true), "partly-day");
        assert_eq!(weather_glyph(2, false), "partly-night");
        assert_eq!(weather_glyph(45, true), "fog");
        assert_eq!(weather_glyph(53, true), "drizzle");
        assert_eq!(weather_glyph(66, false), "sleet");
        assert_eq!(weather_glyph(61, true), "rain");
        assert_eq!(weather_glyph(73, false), "snow");
        assert_eq!(weather_glyph(95, true), "storm");
    }

    #[test]
    fn wmo_codes() {
        assert_eq!(condition(0), "Clear");
        assert_eq!(condition(81), "Showers");
        assert_eq!(condition(99), "Thunderstorm, hail");
        assert_eq!(condition(200), "—");
    }

    #[test]
    fn unset_location() {
        assert_eq!(location(0.0, 0.0), None);
        assert_eq!(location(41.88, -87.63), Some((41.88, -87.63)));
    }
}
