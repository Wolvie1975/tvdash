//! Fills `InfoState` from `Weather`, `WeatherAlerts`, and `ChargeEvent` + 30 s tick (§B4).

use std::fmt::Write;

use chrono::{DateTime, NaiveDateTime, TimeDelta, Timelike, Utc};
use slint::{ComponentHandle, ModelRc, VecModel};
use tvdash_core::{
    config::{ClockFormat, Units},
    events::ChargeEvent,
    models::{HourWeather, Weather},
};
use tvdash_widgets::weather::{condition, weather_glyph};

use super::{LONG_TOAST_FOR, STATE, TOAST_FOR, UiState, show_toast};
use crate::{Display, InfoDay, InfoHour, InfoState, LaptopWindow, leaf};

pub fn on_charge(s: &mut UiState, laptop: &LaptopWindow, ev: ChargeEvent) {
    s.charge.apply(ev, Utc::now());
    refresh_leaf(s, laptop);
    check_leaf_alerts(s, laptop);
}

pub fn on_30s_tick(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| {
        refresh_leaf(s, laptop);
        check_leaf_alerts(s, laptop);
    });
}

/// Toasts (and emails, for "almost done" / "done") each Leaf alert once. Runs on every poll and
/// every 30 s tick, so a stop time crossed between polls is still announced.
fn check_leaf_alerts(s: &mut UiState, laptop: &LaptopWindow) {
    let alerts = s.leaf_alerts.step(&s.charge, Utc::now());
    let clock = s.clock.unwrap_or(ClockFormat::H12);
    for a in &alerts {
        if a.emails()
            && let Some((subject, body)) = leaf::alert_email(a, s.tz, clock)
            && let Some(tx) = &s.cmd_tx
        {
            let _ = tx.send(tvdash_core::events::Command::SendEmail { subject, body });
        }
    }
    // One toast slot: the last (most advanced) alert wins.
    if let Some(a) = alerts.last() {
        let (msg, long) = leaf::alert_toast(a, s.tz, clock);
        show_toast(s, laptop, msg, if long { LONG_TOAST_FOR } else { TOAST_FOR });
    }
}

pub fn refresh(s: &UiState, laptop: &LaptopWindow) {
    refresh_weather_and_alerts(s, laptop);
    refresh_leaf(s, laptop);
}

pub fn refresh_weather_and_alerts(s: &UiState, laptop: &LaptopWindow) {
    refresh_weather(s, laptop);
    refresh_dashboards(s, laptop);
}

/// What the Information pages are made of, besides `InfoState`. All times are the weather location's.
pub struct Facts<'a> {
    pub weather: Option<&'a Weather>,
    pub now: NaiveDateTime,
    /// When Leaf stops charging.
    pub leaf_stop: Option<NaiveDateTime>,
    pub alert_until: &'a str,
    pub clock: ClockFormat,
}

/// A dashboard's own Information page, from the weather and Leaf together (after `InfoState` is
/// filled). Also for the ones that aren't on screen, so it's there after switching.
fn refresh_dashboards(s: &UiState, laptop: &LaptopWindow) {
    let clock = s.clock.unwrap_or(ClockFormat::H12);
    let until = s
        .weather_alerts
        .active_alerts
        .first()
        .and_then(|a| a.ends.or(a.expires))
        .map(|dt| format_until(dt, s.tz, clock, "%A"))
        .unwrap_or_default();
    let stop_at = s.charge.last_session.as_ref().map(|c| local(c.stop_at, s.tz));
    let weather = s.weather.as_ref().map(|(w, _)| w);
    let facts = Facts { weather, now: local(Utc::now(), s.tz), leaf_stop: stop_at, alert_until: &until, clock };
    for dashboard in crate::dashboards::ALL {
        dashboard.information(laptop, &facts);
    }
}

fn refresh_weather(s: &UiState, laptop: &LaptopWindow) {
    let info = laptop.global::<InfoState>();
    let place = short_place(&laptop.global::<Display>().get_location_name());
    info.set_place(place.into());

    let clock = s.clock.unwrap_or(ClockFormat::H12);
    let wind_unit = match s.units.unwrap_or(Units::Fahrenheit) {
        Units::Fahrenheit => "mph",
        Units::Celsius => "km/h",
    };

    let active_alert = s.weather_alerts.active_alerts.first();
    let has_alert = active_alert.is_some();
    info.set_has_alert(has_alert);
    if let Some(a) = active_alert {
        info.set_alert_event(a.event.as_str().into());
        let until = a
            .ends
            .or(a.expires)
            .map(|dt| format_until(dt, s.tz, clock, "%a"))
            .unwrap_or_default();
        info.set_alert_until(until.into());
    } else {
        info.set_alert_event("".into());
        info.set_alert_until("".into());
    }

    let Some((w, _)) = &s.weather else {
        info.set_has_weather(false);
        info.set_temp("—".into());
        info.set_glyph("cloud".into());
        info.set_condition(crate::words::WEATHER_UNAVAILABLE.into());
        info.set_feels("".into());
        info.set_wind("".into());
        info.set_humidity("".into());
        info.set_today_range("".into());
        info.set_hours(ModelRc::default());
        info.set_days(ModelRc::default());
        info.set_card_line(if has_alert { "Advisory" } else { crate::words::WEATHER_UNAVAILABLE }.into());
        return;
    };

    info.set_has_weather(true);
    info.set_temp(format!("{}°", w.temperature.round() as i64).into());
    info.set_glyph(weather_glyph(w.code, w.is_day).into());
    info.set_condition(w.condition.as_str().into());
    info.set_feels(
        w.feels_like
            .map(|f| format!("Feels {}°", f.round() as i64))
            .unwrap_or_default()
            .into(),
    );
    info.set_wind(
        w.wind
            .map(|spd| format!("Wind {} {wind_unit}", spd.round() as i64))
            .unwrap_or_default()
            .into(),
    );
    info.set_humidity(
        w.humidity
            .map(|h| format!("Humidity {h}%"))
            .unwrap_or_default()
            .into(),
    );
    let today_range = match (w.high, w.low) {
        (Some(hi), Some(lo)) => format!("{}° / {}°", hi.round() as i64, lo.round() as i64),
        _ => String::new(),
    };
    info.set_today_range(today_range.into());
    info.set_card_line(card_line(&w.condition, has_alert).into());

    let hours: Vec<InfoHour> = w
        .hourly
        .iter()
        .take(8)
        .enumerate()
        .map(|(i, h)| {
            let label = if i == 0 {
                "Now".to_string()
            } else {
                format_hour(h.at.hour(), clock)
            };
            InfoHour {
                label: label.into(),
                temp: format!("{}°", h.temp.round() as i64).into(),
                glyph: weather_glyph(h.code, h.is_day).into(),
                precip: h.precip_pct.unwrap_or(0) as i32,
                now: i == 0,
            }
        })
        .collect();
    info.set_hours(ModelRc::new(VecModel::from(hours)));

    // The forecast has a 6th day for Float only.
    let daily = &w.daily[..w.daily.len().min(5)];
    let days: Vec<InfoDay> = daily
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let label = if i == 0 {
                "Today".to_string()
            } else {
                d.date.format("%a").to_string()
            };
            InfoDay {
                label: label.into(),
                glyph: weather_glyph(d.code, true).into(),
                hi: format!("{}°", d.high.round() as i64).into(),
                lo: format!("{}°", d.low.round() as i64).into(),
                today: i == 0,
            }
        })
        .collect();
    info.set_days(ModelRc::new(VecModel::from(days)));
}

/// A flat night doesn't look dramatic: the line's height stands for at least this many degrees.
const MIN_RANGE: f64 = 10.0;

/// Each temperature's distance from the top of a line `h` high.
pub fn line_ys(temps: &[Option<f64>], h: f32) -> Vec<Option<f32>> {
    let known = || temps.iter().flatten().copied();
    let (lo, hi) = (known().fold(f64::INFINITY, f64::min), known().fold(f64::NEG_INFINITY, f64::max));
    let span = (hi - lo).max(MIN_RANGE);
    let top = (hi + lo + span) / 2.0;
    temps.iter().map(|t| t.map(|t| ((top - t) / span * f64::from(h)) as f32)).collect()
}

/// The smooth temperature line in a `w` × `h` box. Every bend is flat at its hour, so the line never
/// goes above or below the temperatures themselves. Hours without one are skipped.
pub fn temp_path(temps: &[Option<f64>], w: f32, h: f32) -> String {
    let step = w / temps.len().saturating_sub(1).max(1) as f32;
    let mut out = String::new();
    let mut last: Option<(f32, f32)> = None;
    for (i, y) in line_ys(temps, h).into_iter().enumerate() {
        let Some(y) = y else { continue };
        let x = i as f32 * step;
        let _ = match last {
            None => write!(out, "M{x:.1} {y:.1}"),
            Some((px, py)) => {
                let mid = (px + x) / 2.0;
                write!(out, " C{mid:.1} {py:.1} {mid:.1} {y:.1} {x:.1} {y:.1}")
            }
        };
        last = Some((x, y));
    }
    out
}

/// One of the 8 bundled skies.
pub fn sky(glyph: &str, is_day: bool) -> String {
    let kind = match glyph {
        "clear-day" | "clear-night" => "clear",
        "rain" | "drizzle" | "sleet" | "storm" => "rain",
        "snow" => "snow",
        _ => "cloudy",
    };
    format!("{kind}-{}", if is_day { "day" } else { "night" })
}

pub fn degrees(t: f64) -> String {
    format!("{}°", t.round() as i64)
}

/// "light rain after midnight": the first hour before 6 AM with rain or snow at 50 % or more.
/// Nothing when that's the current hour, since the condition already says so.
pub fn rain_note(hours: &[HourWeather], now: NaiveDateTime, hm: impl Fn(u32) -> String) -> Option<String> {
    let six = now.date().and_hms_opt(6, 0, 0)?;
    let end = if now < six { six } else { six + TimeDelta::days(1) };
    let first = hours.iter().filter(|h| h.at + TimeDelta::hours(1) > now && h.at < end).find(|h| {
        h.precip_pct.is_some_and(|p| p >= 50)
            && matches!(weather_glyph(h.code, h.is_day), "rain" | "drizzle" | "snow" | "sleet" | "storm")
    })?;
    if first.at <= now {
        return None;
    }
    let what = condition(first.code).to_lowercase();
    Some(match first.at.hour() {
        0 => format!("{what} after midnight"),
        h => format!("{what} from {}", hm(h)),
    })
}

pub fn refresh_leaf(s: &UiState, laptop: &LaptopWindow) {
    let clock = s.clock.unwrap_or(ClockFormat::H12);
    let d = leaf::display(&s.charge, Utc::now(), s.tz, clock);
    let info = laptop.global::<InfoState>();
    info.set_leaf_state(d.state.into());
    info.set_leaf_start(d.start);
    info.set_leaf_now(d.now);
    info.set_leaf_target(d.target);
    info.set_leaf_time(d.time);
    info.set_leaf_centre(d.centre.into());
    info.set_leaf_centre_sub(d.centre_sub.into());
    // Offline estimates must stop at the last successful poll.
    let (value, time) = if matches!(d.state, "offline" | "idle") {
        last_reading(&s.charge, s.tz, clock).unwrap_or_default()
    } else {
        Default::default()
    };
    info.set_leaf_last_value(value.into());
    info.set_leaf_last_time(time.into());
    info.set_leaf_headline(d.headline.into());
    info.set_leaf_line2(d.line2.into());
    info.set_leaf_line3(d.line3.into());
    info.set_leaf_start_time(d.start_time.into());
    info.set_leaf_start_pct(d.start_pct.into());
    info.set_leaf_stop_time(d.stop_time.into());
    info.set_leaf_rate(d.rate.into());
    info.set_leaf_source(d.source.into());
    info.set_leaf_warning(d.warning.into());
    info.set_card_leaf(d.card_leaf.into());
    refresh_dashboards(s, laptop);
}

fn last_reading(state: &leaf::ChargeState, tz: Option<chrono_tz::Tz>, clock: ClockFormat) -> Option<(String, String)> {
    let at = state.last_ok?;
    state.last_session.as_ref()?;
    let mut saved = state.clone();
    saved.last_err = None;
    let value = leaf::display(&saved, at, tz, clock).centre;
    let local_at = local(at, tz);
    let time = crate::format::hm(local_at, clock);
    let when = if local_at.date() == local(Utc::now(), tz).date() {
        time
    } else {
        format!("{} {time}", local_at.format("%b %-d"))
    };
    Some((value, when))
}

pub fn card_line(condition: &str, has_alert: bool) -> String {
    if has_alert {
        if condition.is_empty() {
            "Advisory".into()
        } else {
            format!("{condition} · Advisory")
        }
    } else {
        condition.to_string()
    }
}

pub fn short_place(full: &str) -> String {
    let parts: Vec<&str> = full.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    match parts.as_slice() {
        [] => String::new(),
        [city] => (*city).to_string(),
        [city, region, ..] => format!("{city}, {}", state_abbrev(region).unwrap_or(region)),
    }
}

pub fn format_hour(hour: u32, clock: ClockFormat) -> String {
    match clock {
        ClockFormat::H24 => format!("{hour:02}:00"),
        ClockFormat::H12 => match hour {
            0 => "12 AM".into(),
            1..=11 => format!("{hour} AM"),
            12 => "12 PM".into(),
            h => format!("{} PM", h - 12),
        },
    }
}

/// Match hours by local time so a forecast still works after the clock passes an hour boundary.
pub fn forecast_hours<'a, const N: usize>(
    weather: Option<&'a Weather>,
    axis: &[NaiveDateTime; N],
) -> [Option<&'a tvdash_core::models::HourWeather>; N] {
    axis.map(|at| weather?.hourly.iter().find(|hour| hour.at == at))
}

pub fn wet_hour(hour: &Option<&tvdash_core::models::HourWeather>) -> bool {
    hour.and_then(|hour| hour.precip_pct).is_some_and(|chance| chance >= 50)
}

/// For example, "Drizzle from 11 PM to 2 AM."
pub fn weather_headline<const N: usize>(weather: Option<&Weather>, axis: &[NaiveDateTime; N], clock: ClockFormat) -> String {
    use chrono::{TimeDelta, Timelike};

    let Some(weather) = weather else { return crate::words::WEATHER_UNAVAILABLE.to_owned() };
    let hours = forecast_hours(Some(weather), axis);
    let label = |i: usize| format_hour((axis[0] + TimeDelta::hours(i as i64)).hour(), clock);
    if hours.iter().all(|hour| hour.is_none_or(|hour| hour.precip_pct.is_none())) {
        return format!("{}, {}.", weather.condition, degrees(weather.temperature));
    }
    let Some(first) = hours.iter().position(wet_hour) else { return format!("Dry until {}.", label(N)) };
    let what = hours[first]
        .filter(|hour| matches!(weather_glyph(hour.code, hour.is_day), "rain" | "drizzle" | "snow" | "sleet" | "storm"))
        .and_then(|hour| condition(hour.code).split(',').next())
        .unwrap_or("Rain");
    let end = (first..N).find(|i| !wet_hour(&hours[*i]));
    match (first, end) {
        (0, Some(end)) => format!("{what} until {}.", label(end)),
        (0, None) => format!("{what} until after {}.", label(N - 1)),
        (_, Some(end)) => format!("{what} from {} to {}.", label(first), label(end)),
        (_, None) => format!("{what} from {}.", label(first)),
    }
}

fn local(dt: DateTime<Utc>, tz: Option<chrono_tz::Tz>) -> NaiveDateTime {
    match tz {
        Some(z) => dt.with_timezone(&z).naive_local(),
        None => dt.with_timezone(&chrono::Local).naive_local(),
    }
}

/// "until 9 AM Thu"; `day` is the weekday's format (`%a` or `%A`).
fn format_until(dt: DateTime<Utc>, tz: Option<chrono_tz::Tz>, clock: ClockFormat, day: &str) -> String {
    let local = local(dt, tz);
    let day = local.date().format(day);
    let t = match clock {
        ClockFormat::H24 => local.format("%H:%M").to_string(),
        ClockFormat::H12 => {
            if local.minute() == 0 {
                local.format("%-I %p").to_string()
            } else {
                local.format("%-I:%M %p").to_string()
            }
        }
    };
    format!("until {t} {day}")
}

fn state_abbrev(name: &str) -> Option<&'static str> {
    Some(match name {
        "Alabama" => "AL", "Alaska" => "AK", "Arizona" => "AZ", "Arkansas" => "AR",
        "California" => "CA", "Colorado" => "CO", "Connecticut" => "CT", "Delaware" => "DE",
        "Florida" => "FL", "Georgia" => "GA", "Hawaii" => "HI", "Idaho" => "ID",
        "Illinois" => "IL", "Indiana" => "IN", "Iowa" => "IA", "Kansas" => "KS",
        "Kentucky" => "KY", "Louisiana" => "LA", "Maine" => "ME", "Maryland" => "MD",
        "Massachusetts" => "MA", "Michigan" => "MI", "Minnesota" => "MN", "Mississippi" => "MS",
        "Missouri" => "MO", "Montana" => "MT", "Nebraska" => "NE", "Nevada" => "NV",
        "New Hampshire" => "NH", "New Jersey" => "NJ", "New Mexico" => "NM", "New York" => "NY",
        "North Carolina" => "NC", "North Dakota" => "ND", "Ohio" => "OH", "Oklahoma" => "OK",
        "Oregon" => "OR", "Pennsylvania" => "PA", "Rhode Island" => "RI", "South Carolina" => "SC",
        "South Dakota" => "SD", "Tennessee" => "TN", "Texas" => "TX", "Utah" => "UT",
        "Vermont" => "VT", "Virginia" => "VA", "Washington" => "WA", "West Virginia" => "WV",
        "Wisconsin" => "WI", "Wyoming" => "WY", "District of Columbia" => "DC",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_leaf_stops_at_the_last_successful_poll() {
        use chrono::{TimeDelta, TimeZone};
        use tvdash_core::models::{ChargeBand, ChargeSession};
        let at = Utc.with_ymd_and_hms(2025, 1, 2, 14, 30, 0).unwrap();
        let mut state = leaf::ChargeState::default();
        assert_eq!(last_reading(&state, None, ClockFormat::H24), None);
        state.apply(ChargeEvent::Session {
            target_pct: 85,
            session: Some(ChargeSession {
                start_pct: 55, band: ChargeBand::Normal, minutes_per_pct: 2.,
                plugged_in_at: at - TimeDelta::minutes(20), needed_pct: 30, minutes: 60,
                stop_at: at + TimeDelta::minutes(40),
            }),
        }, at);
        state.apply(ChargeEvent::Error("offline".into()), at + TimeDelta::hours(1));
        let reading = last_reading(&state, Some(chrono_tz::UTC), ClockFormat::H24).unwrap();
        assert_eq!(reading, ("65%".into(), "Jan 2 14:30".into()));
    }

    #[test]
    fn card_line_formats_with_and_without_alert() {
        assert_eq!(card_line("Light snow", true), "Light snow · Advisory");
        assert_eq!(card_line("Light snow", false), "Light snow");
    }

    #[test]
    fn short_place_abbreviates_us_states() {
        assert_eq!(short_place("Raymore, Missouri, United States"), "Raymore, MO");
        assert_eq!(short_place("London, England, United Kingdom"), "London, England");
        assert_eq!(short_place(""), "");
    }
}
