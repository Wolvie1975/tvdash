//! Information (docs/windows/windows-build-spec.md §5.3): the next 12 hours on one chart, with the
//! temperature, the chance of rain and Leaf's charge, and the five days after today. `fill` runs from
//! `bridge::info` with the data. Places are on the 1920 × 1080 design; `information.slint` has the same.

use chrono::{NaiveDateTime, TimeDelta, Timelike};
use slint::{ComponentHandle, Model};
use tvdash_core::config::ClockFormat;
use tvdash_core::models::{HourWeather, Weather};
use tvdash_widgets::weather::{condition, weather_glyph};

use super::pages::{leaf_note, target};
use crate::bridge::info::{Facts, degrees, format_hour, sky, temp_path};
use crate::model::update;
use crate::nav::Target;
use crate::{InfoState, LaptopWindow, WindowsDayItem, WindowsHourItem, WindowsState, words};

const HOURS: usize = 12;
/// The middle of the first hour, and from one to the next.
const FIRST_X: f32 = 186.3;
const HOUR_W: f32 = 140.67;
const CHART_W: f32 = HOUR_W * (HOURS - 1) as f32;
/// The heights the lines have.
const TEMP_H: f32 = 136.0;
const LEAF_H: f32 = 163.0;
/// A bar at 100 %, and the smallest one.
const RAIN_H: f32 = 230.0;
const MIN_BAR: f32 = 8.0;
/// From here on it says that it rains.
const WET: u8 = 50;
/// The Leaf line's height stands for at least this many percent.
const LEAF_RANGE: f32 = 20.0;

/// The current hour and the 11 after it.
fn axis(now: NaiveDateTime) -> [NaiveDateTime; HOURS] {
    let hour = now.date().and_hms_opt(now.hour(), 0, 0).unwrap_or(now);
    std::array::from_fn(|i| hour + TimeDelta::hours(i as i64))
}

/// Where `at` is, from the middle of the first hour.
fn place(axis: &[NaiveDateTime; HOURS], at: NaiveDateTime) -> f32 {
    (at - axis[0]).num_seconds() as f32 / 3600.0 * HOUR_W
}

/// A charge that's going on, in percent.
#[derive(Debug, Clone, Copy)]
struct Charge {
    now: NaiveDateTime,
    pct: f32,
    target: f32,
    stop: NaiveDateTime,
}

impl Charge {
    /// Straight from now to the target, then flat.
    fn at(&self, at: NaiveDateTime) -> f32 {
        if at >= self.stop {
            return self.target;
        }
        let whole = (self.stop - self.now).num_seconds().max(1) as f32;
        let part = ((at - self.now).num_seconds() as f32 / whole).clamp(0.0, 1.0);
        self.pct + (self.target - self.pct) * part
    }

    /// The line, from now to the last hour. The target is at the top.
    fn path(&self, axis: &[NaiveDateTime; HOURS]) -> String {
        let y = |at| (self.target - self.at(at)) / (self.target - self.pct).max(LEAF_RANGE) * LEAF_H;
        let end = axis[HOURS - 1];
        let mut out = format!("M{:.1} {:.1}", place(axis, self.now).min(CHART_W), y(self.now));
        if self.stop > self.now && self.stop < end {
            out += &format!(" L{:.1} {:.1}", place(axis, self.stop), y(self.stop));
        }
        if self.now < end {
            out += &format!(" L{CHART_W:.1} {:.1}", y(end));
        }
        out
    }
}

/// The forecast for each hour. By time, not by position: it may have been fetched before the hour changed.
fn hours<'a>(w: Option<&'a Weather>, axis: &[NaiveDateTime; HOURS]) -> [Option<&'a HourWeather>; HOURS] {
    axis.map(|at| w?.hourly.iter().find(|h| h.at == at))
}

fn wet(h: &Option<&HourWeather>) -> bool {
    h.and_then(|h| h.precip_pct).is_some_and(|p| p >= WET)
}

/// "Drizzle from 11 PM to 2 AM."
fn weather_line(w: Option<&Weather>, axis: &[NaiveDateTime; HOURS], clock: ClockFormat) -> String {
    let Some(w) = w else { return words::WEATHER_UNAVAILABLE.to_owned() };
    let hours = hours(Some(w), axis);
    let label = |i: usize| format_hour((axis[0] + TimeDelta::hours(i as i64)).hour(), clock);
    if hours.iter().all(|h| h.is_none_or(|h| h.precip_pct.is_none())) {
        return format!("{}, {}.", w.condition, degrees(w.temperature));
    }
    let Some(first) = hours.iter().position(wet) else { return format!("Dry until {}.", label(HOURS)) };
    let what = hours[first]
        .filter(|h| matches!(weather_glyph(h.code, h.is_day), "rain" | "drizzle" | "snow" | "sleet" | "storm"))
        .and_then(|h| condition(h.code).split(',').next())
        .unwrap_or("Rain");
    let end = (first..HOURS).find(|i| !wet(&hours[*i]));
    match (first, end) {
        (0, Some(end)) => format!("{what} until {}.", label(end)),
        (0, None) => format!("{what} until after {}.", label(HOURS - 1)),
        (_, Some(end)) => format!("{what} from {} to {}.", label(first), label(end)),
        (_, None) => format!("{what} from {}.", label(first)),
    }
}

/// "Leaf full by 6:10 AM." Nothing when it isn't set up.
fn leaf_line(state: &str, target: f32, stop: &str) -> String {
    match state {
        "charging" => leaf_note(state, target, stop).map(|n| n + ".").unwrap_or_default(),
        "done" => format!("Leaf is done at {}%.", (target * 100.0).round()),
        "idle" => "The Leaf isn't charging.".to_owned(),
        "offline" => "The Leaf can't be reached.".to_owned(),
        _ => String::new(),
    }
}

fn items(w: Option<&Weather>, leaf: Option<&Charge>, axis: &[NaiveDateTime; HOURS], clock: ClockFormat) -> Vec<WindowsHourItem> {
    let temps = temps(w, axis);
    let hours = hours(w, axis);
    (0..HOURS)
        .map(|i| {
            let rain = hours[i].and_then(|h| h.precip_pct).map(|p| p.min(100));
            WindowsHourItem {
                id: format!("hour:{}", axis[i].hour()).into(),
                label: format_hour(axis[i].hour(), clock).into(),
                temp: temps[i].map(degrees).unwrap_or_default().into(),
                rain: rain.map(|p| format!("Rain {p}%")).unwrap_or_default().into(),
                leaf: leaf.map(|c| format!("Leaf {}%", c.at(axis[i]).round())).unwrap_or_default().into(),
                bar: rain.filter(|p| *p > 0).map_or(0.0, |p| (f32::from(p) / 100.0 * RAIN_H).max(MIN_BAR)),
                wet: wet(&hours[i]),
            }
        })
        .collect()
}

/// The first one is what it is now.
fn temps(w: Option<&Weather>, axis: &[NaiveDateTime; HOURS]) -> Vec<Option<f64>> {
    let hours = hours(w, axis);
    (0..HOURS).map(|i| if i == 0 { w.map(|w| w.temperature) } else { hours[i].map(|h| h.temp) }).collect()
}

/// The five days after today.
fn days(w: &Weather, now: NaiveDateTime) -> Vec<WindowsDayItem> {
    let next = w.daily.iter().filter(|d| d.date > now.date()).take(5);
    next.map(|d| WindowsDayItem {
        name: d.date.format("%A").to_string().into(),
        line: condition(d.code).into(),
        glyph: weather_glyph(d.code, true).into(),
        hi: degrees(d.high).into(),
        lo: degrees(d.low).into(),
    })
    .collect()
}

/// Fill the page. `InfoState` must be up to date.
pub(super) fn fill(laptop: &LaptopWindow, facts: &Facts) {
    let &Facts { weather: w, now, leaf_stop, alert_until, clock } = facts;
    let (ws, info) = (laptop.global::<WindowsState>(), laptop.global::<InfoState>());
    let axis = axis(now);
    let state = info.get_leaf_state();
    let (pct, target) = (info.get_leaf_now() * 100.0, info.get_leaf_target() * 100.0);
    let charge = leaf_stop.filter(|_| state == "charging").map(|stop| Charge { now, pct, target, stop });

    ws.set_inf_sky(w.map_or_else(|| sky("cloud", false), |w| sky(weather_glyph(w.code, w.is_day), w.is_day)).into());
    ws.set_inf_weather(weather_line(w, &axis, clock).into());
    ws.set_inf_leaf(leaf_line(&state, info.get_leaf_target(), &info.get_leaf_stop_time()).into());
    ws.set_inf_until(alert_until.into());
    update(ws.get_inf_hours(), items(w, charge.as_ref(), &axis, clock), |m| ws.set_inf_hours(m));
    update(ws.get_inf_days(), w.map(|w| days(w, now)).unwrap_or_default(), |m| ws.set_inf_days(m));
    ws.set_inf_temp_path(temp_path(&temps(w, &axis), CHART_W, TEMP_H).into());
    ws.set_inf_leaf_path(charge.map(|c| c.path(&axis)).unwrap_or_default().into());
    ws.set_inf_now_x(FIRST_X + place(&axis, now));
}

/// The arrows go by name. `mod.rs` has where.
pub(super) fn targets(laptop: &LaptopWindow) -> Vec<Target> {
    let (hours, info) = (laptop.global::<WindowsState>().get_inf_hours(), laptop.global::<InfoState>());
    if hours.row_count() == 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    if info.get_has_alert() {
        out.push(target("advisory", 144.0, 118.0, 700.0, 42.0));
    }
    // Without it there is nothing to check.
    if info.get_leaf_state() != "off" {
        out.push(target("check", 1535.0, 185.0, 241.0, 56.0));
    }
    out.extend(hours.iter().enumerate().map(|(i, h)| target(h.id, 120.0 + i as f32 * HOUR_W, 744.0, 132.7, 142.0)));
    out
}

/// On this hour, so OK right after opening the page never contacts the car.
pub(super) fn start(laptop: &LaptopWindow) -> String {
    laptop.global::<WindowsState>().get_inf_hours().row_data(0).map(|h| h.id.to_string()).unwrap_or_default()
}

/// OK or a click on `id`.
pub(super) fn activate(laptop: &LaptopWindow, id: &str) {
    match id {
        "advisory" => crate::bridge::weather_alerts::open_active(laptop),
        "check" => laptop.global::<InfoState>().invoke_check_leaf(),
        // An hour says all it has.
        _ => debug_assert!(id.starts_with("hour:"), "nothing for {id}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use tvdash_core::models::DayWeather;

    fn at(d: u32, h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap().and_hms_opt(h, m, 0).unwrap()
    }

    /// From 7 PM on the 26th, an hour before the page's first one.
    fn weather(rain: &[u8], code: u8) -> Weather {
        let hour = |i: usize| HourWeather {
            at: at(26, 19, 0) + TimeDelta::hours(i as i64),
            temp: 40.0 - i as f64,
            code,
            is_day: false,
            precip_pct: Some(i.checked_sub(1).and_then(|i| rain.get(i)).copied().unwrap_or(5)),
        };
        let day = |i: u32| DayWeather { date: at(26 + i, 0, 0).date(), high: 44.4, low: 29.0, code: 61, precip_pct: None };
        Weather {
            temperature: 41.2, code: 3, condition: "Overcast".into(), high: None, low: None, feels_like: None, is_day: false,
            wind: None, humidity: None, hourly: (0..20).map(hour).collect(), daily: (0..6).map(day).collect(),
        }
    }

    #[test]
    fn what_the_weather_does() {
        let axis = axis(at(26, 20, 42));
        let line = |rain: &[u8], code| weather_line(Some(&weather(rain, code)), &axis, ClockFormat::H12);
        assert_eq!(line(&[5, 10, 20, 60, 70, 65, 30], 51), "Drizzle from 11 PM to 2 AM.");
        assert_eq!(line(&[80, 80, 20, 60], 73), "Snow until 10 PM.");
        assert_eq!(line(&[80; 12], 96), "Thunderstorm until after 7 AM.");
        assert_eq!(line(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 50, 50], 3), "Rain from 6 AM.");
        assert_eq!(line(&[], 61), "Dry until 8 AM.");
        let mut w = weather(&[], 3);
        w.hourly.clear();
        assert_eq!(weather_line(Some(&w), &axis, ClockFormat::H12), "Overcast, 41°.");
        assert_eq!(weather_line(None, &axis, ClockFormat::H12), words::WEATHER_UNAVAILABLE);
    }

    #[test]
    fn what_leaf_does() {
        assert_eq!(leaf_line("charging", 1.0, "6:10 AM"), "Leaf full by 6:10 AM.");
        assert_eq!(leaf_line("charging", 0.8, "6:10 AM"), "Leaf 80% by 6:10 AM.");
        assert_eq!(leaf_line("done", 0.8, "6:10 AM"), "Leaf is done at 80%.");
        assert_eq!(leaf_line("off", 0.0, ""), "");
        for state in ["idle", "offline"] {
            assert!(!leaf_line(state, 0.0, "").is_empty());
        }
    }

    #[test]
    fn hours_go_by_time() {
        let axis = axis(at(26, 20, 42));
        let c = Charge { now: at(26, 20, 42), pct: 82.0, target: 100.0, stop: at(27, 6, 12) };
        let h = items(Some(&weather(&[5, 10, 60], 51)), Some(&c), &axis, ClockFormat::H12);
        assert_eq!(h.len(), 12);
        assert_eq!((h[0].id.as_str(), h[0].label.as_str(), h[0].temp.as_str(), h[0].rain.as_str(), h[0].leaf.as_str()), ("hour:20", "8 PM", "41°", "Rain 5%", "Leaf 82%"));
        assert_eq!((h[1].temp.as_str(), h[2].wet, h[1].wet), ("38°", true, false));
        assert_eq!((h[0].bar, h[11].id.as_str(), h[11].leaf.as_str()), (11.5, "hour:7", "Leaf 100%"));
        // Every hour has its own name, also past midnight.
        assert_eq!(h.iter().map(|h| h.id.clone()).collect::<std::collections::HashSet<_>>().len(), 12);
        // Without anything the hours are still there.
        let h = items(None, None, &axis, ClockFormat::H24);
        assert_eq!((h[4].label.as_str(), h[4].temp.as_str(), h[4].leaf.as_str(), h[4].bar), ("00:00", "", "", 0.0));

        let d = days(&weather(&[], 3), at(26, 20, 42));
        assert_eq!((d.len(), d[0].name.as_str(), d[0].hi.as_str(), d[4].name.as_str()), (5, "Sunday", "44°", "Thursday"));
    }

    #[test]
    fn the_leaf_line() {
        let axis = axis(at(26, 20, 30));
        let c = |pct, stop| Charge { now: at(26, 20, 30), pct, target: 80.0, stop };
        // Half an hour in, up to the target, then flat.
        assert_eq!(c(40.0, at(27, 0, 0)).path(&axis), "M70.3 163.0 L562.7 0.0 L1547.4 0.0");
        // Still going at the last hour (7 AM): half of the way.
        assert_eq!(c(40.0, at(27, 17, 30)).path(&axis), "M70.3 163.0 L1547.4 81.5");
        // A few percent aren't a steep climb.
        assert_eq!(c(75.0, at(26, 21, 0)).path(&axis), "M70.3 40.8 L140.7 0.0 L1547.4 0.0");
        let c = c(40.0, at(27, 0, 30));
        assert_eq!((c.at(at(26, 20, 0)), c.at(at(26, 22, 30)), c.at(at(27, 5, 0))), (40.0, 60.0, 80.0));
    }
}
