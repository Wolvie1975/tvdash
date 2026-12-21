//! Googlebook Information (spec §6.3, board GbookInfo): current conditions in a sunny shape,
//! Tonight's hourly columns, the next 5 days, and Leaf as a tall battery pill.
//! The only focus target on the page is Leaf's **Check now** (`info:check`).

use chrono::{DateTime, Utc};
use chrono_tz::America::Chicago;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::Target;
use crate::focus::Rect;
use crate::{Display, GbDayRow, GbHourCol, GbInfo, InfoState, LaptopWindow};

const CHECK: Rect = Rect { x: 1490.0, y: 810.0, w: 216.0, h: 80.0 };
/// Tonight's bars fill 35–75 % of their track, coolest to warmest (board).
const BAR_MIN: f32 = 0.35;
const BAR_SPAN: f32 = 0.40;
/// Rain at or above this shows in the rain colour.
const WET_PCT: i32 = 50;

/// Plain-words condition for a weather glyph (the 5-day rows).
pub fn condition(glyph: &str) -> &'static str {
    match glyph {
        "clear" | "clear-day" | "clear-night" => "Sunny",
        "partly" | "partly-cloudy" | "partly-day" | "partly-night" => "Partly sunny",
        "cloud" | "cloudy" => "Cloudy",
        "fog" => "Fog",
        "rain" | "showers" | "drizzle" => "Rain",
        "snow" => "Snow",
        "storm" | "thunder" => "Storms",
        _ => "—",
    }
}

/// Bar heights (0–1 of the track) for the hourly temperatures.
pub fn bar_fracs(temps: &[f32]) -> Vec<f32> {
    let lo = temps.iter().copied().fold(f32::INFINITY, f32::min);
    let hi = temps.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = (hi - lo).max(1.0);
    temps.iter().map(|t| BAR_MIN + BAR_SPAN * (t - lo) / span).collect()
}

/// "Last checked 8:31 PM" in Central Time.
pub fn last_checked(at: Option<DateTime<Utc>>, h12: bool) -> String {
    let Some(at) = at else { return String::new() };
    let t = at.with_timezone(&Chicago);
    let time = if h12 { t.format("%-I:%M %p").to_string() } else { t.format("%H:%M").to_string() };
    format!("Last checked {time}")
}

/// The line under the pill: state first, then the existing Leaf text.
pub fn leaf_line(state: &str, headline: &str, line2: &str) -> String {
    match state {
        "charging" if !line2.is_empty() => format!("Charging · {line2}"),
        "charging" => "Charging".into(),
        "done" => headline.to_string(),
        _ if line2.is_empty() => headline.to_string(),
        _ => format!("{headline} · {line2}"),
    }
}

fn temp_of(t: &str) -> f32 {
    t.trim_end_matches('°').parse::<f32>().unwrap_or(0.0)
}

/// Fill `GbInfo` and return the page's focus targets.
pub fn sync(laptop: &LaptopWindow) -> Vec<Target> {
    let gi = laptop.global::<GbInfo>();
    let info = laptop.global::<InfoState>();

    // Tonight: 8 hourly columns.
    let hours: Vec<_> = (0..info.get_hours().row_count()).filter_map(|i| info.get_hours().row_data(i)).take(8).collect();
    let fracs = bar_fracs(&hours.iter().map(|h| temp_of(&h.temp)).collect::<Vec<_>>());
    let labels = super::home::short_hours(&hours.iter().map(|h| h.label.to_string()).collect::<Vec<_>>());
    let cols: Vec<GbHourCol> = hours
        .iter()
        .zip(labels)
        .zip(fracs)
        .map(|((h, hour), frac)| GbHourCol {
            hour: hour.into(),
            temp: h.temp.clone(),
            rain: format!("{}%", h.precip).into(),
            wet: h.precip >= WET_PCT,
            frac,
            cond: condition(&h.glyph).into(),
        })
        .collect();
    gi.set_hours(ModelRc::new(VecModel::from(cols)));

    // Next 5 days.
    let days: Vec<GbDayRow> = (0..info.get_days().row_count())
        .filter_map(|i| info.get_days().row_data(i))
        .take(5)
        .map(|d| GbDayRow { day: d.label, cond: condition(&d.glyph).into(), hi: d.hi, lo: d.lo })
        .collect();
    gi.set_days(ModelRc::new(VecModel::from(days)));
    gi.set_advisory(if info.get_has_alert() {
        let until = info.get_alert_until();
        if until.is_empty() { info.get_alert_event().to_string() } else { format!("{} · {until}", info.get_alert_event()) }
    } else {
        String::new()
    }
    .into());

    // Leaf.
    let state = info.get_leaf_state();
    let has_leaf = state != "off";
    gi.set_has_leaf(has_leaf);
    gi.set_leaf_line(leaf_line(&state, &info.get_leaf_headline(), &info.get_leaf_line2()).into());
    gi.set_leaf_checked(last_checked(crate::bridge::leaf_last_ok(), laptop.global::<Display>().get_h12()).into());

    if has_leaf { vec![Target { id: "info:check".into(), rect: CHECK }] } else { Vec::new() }
}

pub fn activate(laptop: &LaptopWindow, id: &str) {
    if id == "info:check" {
        laptop.global::<InfoState>().invoke_check_leaf();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn bars_span_coolest_to_warmest() {
        let f = bar_fracs(&[41.0, 40.0, 38.0, 36.0]);
        assert!((f[0] - 0.75).abs() < 1e-5);
        assert!((f[3] - 0.35).abs() < 1e-5);
        // A flat night stays at the bottom, not divided by zero.
        assert_eq!(bar_fracs(&[40.0, 40.0]), vec![0.35, 0.35]);
    }

    #[test]
    fn conditions_read_like_the_board() {
        assert_eq!(condition("rain"), "Rain");
        assert_eq!(condition("partly-day"), "Partly sunny");
        assert_eq!(condition("cloud"), "Cloudy");
    }

    #[test]
    fn last_checked_is_central_time() {
        // 02:31 UTC = 8:31 PM CST the evening before.
        let at = Utc.with_ymd_and_hms(2026, 12, 22, 2, 31, 0).unwrap();
        assert_eq!(last_checked(Some(at), true), "Last checked 8:31 PM");
        assert_eq!(last_checked(Some(at), false), "Last checked 20:31");
        assert_eq!(last_checked(None, true), "");
    }

    #[test]
    fn leaf_line_leads_with_state() {
        assert_eq!(leaf_line("charging", "Stop at 6:10 AM", "2 h left · to 80%"), "Charging · 2 h left · to 80%");
        assert_eq!(leaf_line("done", "Turn the charger off", "80% reached at 6:10 AM"), "Turn the charger off");
        assert_eq!(leaf_line("idle", "No charge set", "Start one on your phone"), "No charge set · Start one on your phone");
    }
}
