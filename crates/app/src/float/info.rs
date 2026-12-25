//! Float Information (docs/float-dock/float-dock-build-spec.md §9): the sky, the weather now, the next
//! 5 days, and one timeline of 15 points (now + 14 hours) with temperature, rain and Leaf.
//! `fill` runs from `bridge::info` with the data; everything is placed here in 1920 × 1080 design px.

use std::fmt::Write;

use chrono::{Datelike, NaiveDateTime, TimeDelta, Timelike};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use tvdash_core::config::ClockFormat;
use tvdash_core::models::Weather;
use tvdash_widgets::weather::weather_glyph;

use super::Target;
use crate::focus::Rect;
use crate::{FloatInfoPoint, FloatState, InfoDay, InfoState, LaptopWindow};

const POINTS: usize = 15;
const STEP: f32 = 112.0;
const AXIS_W: f32 = STEP * (POINTS - 1) as f32;
/// A flat night doesn't look dramatic: the line's height stands for at least this many degrees.
const MIN_RANGE: f64 = 10.0;
const MIN_RAIN: u8 = 20;

/// The pill sizes itself to its text; focus only needs the place.
const ADVISORY: Rect = Rect { x: 439.0, y: 226.0, w: 456.0, h: 56.0 };
const LEAF: Rect = Rect { x: 150.0, y: 692.0, w: 1618.0, h: 58.0 };

/// Where the weather layers sit in the card.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Layers {
    line_y: f32,
    line_h: f32,
    rain_base: f32,
    rain_h: f32,
    hours_y: f32,
}

/// Without Leaf the weather uses the whole card.
fn layers(leaf: bool) -> Layers {
    if leaf {
        Layers { line_y: 405.0, line_h: 120.0, rain_base: 616.0, rain_h: 60.0, hours_y: 646.0 }
    } else {
        Layers { line_y: 415.0, line_h: 215.0, rain_base: 752.0, rain_h: 80.0, hours_y: 788.0 }
    }
}

fn has_leaf(state: &str) -> bool {
    matches!(state, "charging" | "done" | "offline")
}

/// Now, then the next 14 full hours.
fn axis(now: NaiveDateTime) -> [NaiveDateTime; POINTS] {
    let hour = now.date().and_hms_opt(now.hour(), 0, 0).unwrap_or(now);
    std::array::from_fn(|i| if i == 0 { now } else { hour + TimeDelta::hours(i as i64) })
}

/// Where `at` is on the axis: 0 now, 1 the last hour, more than 1 past it. "Now" and the next hour are
/// a full step apart whatever the minute, so it's placed between its two labels.
fn axis_frac(axis: &[NaiveDateTime; POINTS], at: NaiveDateTime) -> f32 {
    let steps = (POINTS - 1) as f32;
    if at <= axis[0] {
        return 0.0;
    }
    let secs = |a: NaiveDateTime, b: NaiveDateTime| (b - a).num_seconds() as f32;
    match axis.iter().position(|t| at <= *t) {
        Some(i) => (i as f32 - 1.0 + secs(axis[i - 1], at) / secs(axis[i - 1], axis[i])) / steps,
        None => 1.0 + secs(axis[POINTS - 1], at) / 3600.0 / steps,
    }
}

/// Each temperature's distance from the top of a line `h` high.
fn line_ys(temps: &[Option<f64>], h: f32) -> Vec<Option<f32>> {
    let known = || temps.iter().flatten().copied();
    let (lo, hi) = (known().fold(f64::INFINITY, f64::min), known().fold(f64::NEG_INFINITY, f64::max));
    let span = (hi - lo).max(MIN_RANGE);
    let top = (hi + lo + span) / 2.0;
    temps.iter().map(|t| t.map(|t| ((top - t) / span * f64::from(h)) as f32)).collect()
}

/// The smooth temperature line in a `w` × `h` box. Every bend is flat at its hour, so the line never
/// goes above or below the temperatures themselves. Hours without one are skipped.
fn temp_path(temps: &[Option<f64>], w: f32, h: f32) -> String {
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
fn sky(glyph: &str, is_day: bool) -> String {
    let kind = match glyph {
        "clear-day" | "clear-night" => "clear",
        "rain" | "drizzle" | "sleet" | "storm" => "rain",
        "snow" => "snow",
        _ => "cloudy",
    };
    format!("{kind}-{}", if is_day { "day" } else { "night" })
}

fn degrees(t: f64) -> String {
    format!("{}°", t.round() as i64)
}

/// "Feels like 36° · Wind 9 mph · Humidity 71%"
fn joined(parts: &[String]) -> String {
    parts.iter().filter(|s| !s.is_empty()).map(String::as_str).collect::<Vec<_>>().join(" · ")
}

fn points(
    w: Option<&Weather>,
    axis: &[NaiveDateTime; POINTS],
    l: Layers,
    clock: ClockFormat,
) -> (Vec<FloatInfoPoint>, String) {
    // By time, not by position: the forecast may have been fetched before the hour changed.
    let hour = |i: usize| {
        let at = axis[i].date().and_hms_opt(axis[i].hour(), 0, 0)?;
        w?.hourly.iter().find(|h| h.at == at)
    };
    let temps: Vec<Option<f64>> =
        (0..POINTS).map(|i| if i == 0 { w.map(|w| w.temperature) } else { hour(i).map(|h| h.temp) }).collect();
    let ys = line_ys(&temps, l.line_h);
    let points = (0..POINTS)
        .map(|i| {
            let rain = hour(i).and_then(|h| h.precip_pct).filter(|p| *p >= MIN_RAIN);
            FloatInfoPoint {
                label: if i == 0 { "Now".into() } else { crate::bridge::info::format_hour(axis[i].hour(), clock).into() },
                temp: temps[i].map(degrees).unwrap_or_default().into(),
                temp_y: l.line_y + ys[i].unwrap_or(0.0),
                rain: rain.map(|p| format!("{p}%")).unwrap_or_default().into(),
                rain_h: rain.map_or(0.0, |p| f32::from(p.min(100)) / 100.0 * l.rain_h),
            }
        })
        .collect();
    (points, temp_path(&temps, AXIS_W, l.line_h))
}

/// The 5 days after today.
fn next_days(w: &Weather, now: NaiveDateTime) -> Vec<InfoDay> {
    w.daily
        .iter()
        .filter(|d| d.date > now.date())
        .take(5)
        .map(|d| InfoDay {
            label: d.date.weekday().to_string().into(),
            glyph: weather_glyph(d.code, true).into(),
            hi: degrees(d.high).into(),
            lo: degrees(d.low).into(),
            ..Default::default()
        })
        .collect()
}

/// Keep the model when nothing changed, so a 30 s tick doesn't rebuild the page.
fn update<T: Clone + PartialEq + 'static>(old: ModelRc<T>, new: Vec<T>, set: impl FnOnce(ModelRc<T>)) {
    if old.row_count() != new.len() || !old.iter().eq(new.iter().cloned()) {
        set(ModelRc::new(VecModel::from(new)));
    }
}

/// Fill the page from the weather and Leaf's stop time. `InfoState` must be up to date. All times are
/// the weather location's.
pub fn fill(
    laptop: &LaptopWindow,
    w: Option<&Weather>,
    now: NaiveDateTime,
    stop_at: Option<NaiveDateTime>,
    alert_until: &str,
    clock: ClockFormat,
) {
    let fs = laptop.global::<FloatState>();
    let info = laptop.global::<InfoState>();

    fs.set_info_sky(w.map_or_else(|| sky("cloud", false), |w| sky(weather_glyph(w.code, w.is_day), w.is_day)).into());
    let feels = w.and_then(|w| w.feels_like).map(|f| format!("Feels like {}", degrees(f))).unwrap_or_default();
    fs.set_info_line1(joined(&[feels, info.get_wind().into(), info.get_humidity().into()]).into());
    let range = info.get_today_range();
    let range = if range.is_empty() { String::new() } else { format!("Today {range}") };
    fs.set_info_line2(joined(&[range, info.get_place().into()]).into());
    fs.set_info_alert_until(alert_until.into());
    update(fs.get_info_days(), w.map(|w| next_days(w, now)).unwrap_or_default(), |m| fs.set_info_days(m));

    let state = info.get_leaf_state();
    let leaf = has_leaf(&state);
    let l = layers(leaf);
    let axis = axis(now);
    let (points, path) = points(w, &axis, l, clock);
    update(fs.get_info_points(), points, |m| fs.set_info_points(m));
    fs.set_info_path(path.into());
    fs.set_info_line_y(l.line_y);
    fs.set_info_line_h(l.line_h);
    fs.set_info_rain_base(l.rain_base);
    fs.set_info_hours_y(l.hours_y);

    fs.set_info_leaf(leaf);
    let target = format!("{}%", (info.get_leaf_target() * 100.0).round() as i32);
    let (pill, label) = match state.as_str() {
        "charging" => (format!("Leaf {}", info.get_leaf_centre()), format!("{target} · {}", info.get_leaf_stop_time())),
        "done" => (format!("Leaf {target} · Done"), String::new()),
        _ => Default::default(),
    };
    fs.set_info_leaf_pill(pill.into());
    fs.set_info_leaf_label(label.into());
    let frac = stop_at.filter(|_| state == "charging").map_or(0.0, |at| axis_frac(&axis, at));
    fs.set_info_leaf_stop_frac(frac);

    super::info_changed(laptop);
}

fn targets(alert: bool, leaf: bool) -> Vec<Target> {
    let mut out = Vec::new();
    if alert {
        out.push(Target { id: "info:advisory".into(), rect: ADVISORY });
    }
    if leaf {
        out.push(Target { id: "info:leaf".into(), rect: LEAF });
    }
    out
}

/// The page's focus targets. None at all without an advisory and Leaf: then the dock has focus.
pub(super) fn page_targets(laptop: &LaptopWindow) -> Vec<Target> {
    let info = laptop.global::<InfoState>();
    targets(info.get_has_alert(), has_leaf(&info.get_leaf_state()))
}

/// OK or a click on a target.
pub(super) fn activate(laptop: &LaptopWindow, id: &str) {
    match id {
        "info:advisory" => crate::bridge::weather_alerts::open_active(laptop),
        "info:leaf" => laptop.global::<InfoState>().invoke_check_leaf(),
        _ => super::no_action(id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::focus::{self, Dir};
    use chrono::NaiveDate;
    use tvdash_core::models::{DayWeather, HourWeather};

    fn at(d: u32, h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap().and_hms_opt(h, m, 0).unwrap()
    }

    #[test]
    fn leaf_stop_is_placed_between_its_hours() {
        let axis = axis(at(23, 17, 5));
        assert_eq!((axis[1], axis[14]), (at(23, 18, 0), at(24, 7, 0)));
        let step = |t| axis_frac(&axis, t) * 14.0;
        assert_eq!((step(at(23, 16, 0)), step(at(23, 17, 5))), (0.0, 0.0));
        assert!((step(at(23, 18, 0)) - 1.0).abs() < 1e-4);
        assert!((step(at(23, 19, 10)) - (2.0 + 1.0 / 6.0)).abs() < 1e-4);
        assert!((step(at(24, 7, 0)) - 14.0).abs() < 1e-4);
        assert!((step(at(24, 9, 30)) - 16.5).abs() < 1e-4);
        // On the hour, "Now" is that hour.
        assert_eq!(super::axis(at(23, 17, 0))[1], at(23, 18, 0));
    }

    #[test]
    fn temperatures_scale_to_their_own_range() {
        // Equal: the middle, not a divide by zero.
        assert_eq!(line_ys(&[Some(40.0); 3], 120.0), vec![Some(60.0); 3]);
        assert_eq!(temp_path(&[Some(40.0); 2], 100.0, 120.0), "M0.0 60.0 C50.0 60.0 50.0 60.0 100.0 60.0");
        // 2° apart moves a fifth of the height.
        assert_eq!(line_ys(&[Some(41.0), Some(39.0)], 100.0), vec![Some(40.0), Some(60.0)]);
        // Below zero, over more than 10°.
        assert_eq!(line_ys(&[Some(-20.0), Some(5.0), Some(-7.5)], 100.0), vec![Some(100.0), Some(0.0), Some(50.0)]);
        // Nothing known, one point, and a gap.
        assert_eq!(temp_path(&[None, None], 100.0, 120.0), "");
        assert_eq!(temp_path(&[Some(1.0)], 100.0, 120.0), "M0.0 60.0");
        assert_eq!(temp_path(&[None, Some(3.0), None, Some(3.0)], 300.0, 100.0), "M100.0 50.0 C200.0 50.0 200.0 50.0 300.0 50.0");
    }

    fn weather(hours: Vec<HourWeather>, days: u32) -> Weather {
        Weather {
            temperature: 41.2,
            code: 3,
            condition: "Overcast".into(),
            high: Some(43.0),
            low: Some(33.0),
            feels_like: None,
            is_day: false,
            wind: None,
            humidity: None,
            hourly: hours,
            daily: (0..days)
                .map(|i| DayWeather { date: at(23 + i, 0, 0).date(), high: 44.0, low: 29.0, code: 61, precip_pct: None })
                .collect(),
        }
    }

    #[test]
    fn points_go_by_time() {
        // Fetched before 6 PM, shown at 6:02: the 5 PM row is over.
        let hours = (0..20)
            .map(|i| HourWeather {
                at: at(23, 17, 0) + TimeDelta::hours(i),
                temp: 40.0 - i as f64,
                code: 61,
                is_day: false,
                precip_pct: Some(if i == 1 { 19 } else { 50 }),
            })
            .collect();
        let w = weather(hours, 6);
        let now = at(23, 18, 2);
        let (p, path) = points(Some(&w), &axis(now), layers(true), ClockFormat::H12);
        assert_eq!(p.len(), 15);
        assert_eq!((p[0].label.as_str(), p[0].temp.as_str(), p[0].rain.as_str()), ("Now", "41°", ""));
        assert_eq!((p[1].label.as_str(), p[1].temp.as_str(), p[1].rain.as_str()), ("7 PM", "38°", "50%"));
        assert_eq!((p[1].rain_h, path.matches('C').count()), (30.0, 14));

        let days = next_days(&w, now);
        assert_eq!((days.len(), days[0].label.as_str(), days[4].label.as_str()), (5, "Thu", "Mon"));

        // No weather: the hours stay, for Leaf.
        let (p, path) = points(None, &axis(now), layers(true), ClockFormat::H12);
        assert_eq!((p[14].label.as_str(), p[14].temp.as_str(), path.as_str()), ("8 AM", "", ""));
    }

    #[test]
    fn rain_stays_under_the_line_and_all_inside_the_card() {
        for leaf in [true, false] {
            let l = layers(leaf);
            // The number above a full bar, about 24 high.
            assert!(l.rain_base - l.rain_h - 27.0 > l.line_y + l.line_h + 3.0, "{l:?}");
            // The temperature above the line, and the hours below.
            assert!(l.line_y - 44.0 >= 344.0 && l.hours_y + 14.0 <= if leaf { LEAF.y } else { 836.0 });
        }
    }

    #[test]
    fn skies() {
        assert_eq!(sky("storm", true), "rain-day");
        assert_eq!(sky("fog", false), "cloudy-night");
        assert_eq!(sky("partly-day", true), "cloudy-day");
        assert_eq!(sky("clear-night", false), "clear-night");
        assert_eq!(sky("snow", true), "snow-day");
    }

    #[test]
    fn every_target_can_be_reached() {
        let t = targets(true, true);
        let rects: Vec<Rect> = t.iter().map(|t| t.rect).collect();
        assert_eq!((focus::next(&rects, 0, Dir::Down), focus::next(&rects, 1, Dir::Up)), (Some(1), Some(0)));
        assert_eq!(focus::next(&rects, 1, Dir::Down), None);
        assert!(rects.iter().all(|r| r.y + r.h <= 842.0));
        assert!(targets(false, has_leaf("idle")).is_empty() && targets(false, has_leaf("off")).is_empty());
        assert_eq!(targets(false, has_leaf("offline"))[0].id, "info:leaf");
    }
}
