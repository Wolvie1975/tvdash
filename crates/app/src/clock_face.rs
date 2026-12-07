//! The screensaver's clock faces (ported from SmartClock): face text, info strip, timeline.

use chrono::{Datelike, NaiveDateTime, NaiveTime, Timelike};
use slint::ComponentHandle;
use tvdash_core::config::{ClockFormat, Config, DisplayConfig, ScreensaverConfig};

use crate::{ClockFace, Dash, LaptopWindow, SleepState, TvUi};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceText {
    pub time_hm: String,
    pub time_ss: String,
    pub ampm: String,
    pub hour_label: String,
    pub minute_label: String,
    pub previous_minute: String,
    pub next_minute: String,
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
    pub date_label: String,
    pub week_label: String,
}

pub fn face_text(now: NaiveDateTime, format: ClockFormat) -> FaceText {
    let (h, m) = (now.hour(), now.minute());
    let shown = match format {
        ClockFormat::H24 => h,
        ClockFormat::H12 => match h % 12 {
            0 => 12,
            x => x,
        },
    };
    FaceText {
        time_hm: match format {
            ClockFormat::H24 => format!("{shown:02}:{m:02}"),
            ClockFormat::H12 => format!("{shown}:{m:02}"),
        },
        time_ss: format!("{:02}", now.second()),
        ampm: match format {
            ClockFormat::H12 => if h >= 12 { "PM" } else { "AM" }.into(),
            ClockFormat::H24 => String::new(),
        },
        hour_label: format!("{shown:02}"),
        minute_label: format!("{m:02}"),
        previous_minute: format!("{:02}", (m + 59) % 60),
        next_minute: format!("{:02}", (m + 1) % 60),
        hour: h as i32,
        minute: m as i32,
        second: now.second() as i32,
        date_label: now.format("%A, %-d %B %Y").to_string().to_uppercase(),
        week_label: format!("WEEK {}", now.iso_week().week()),
    }
}

/// Fraction of the day elapsed at `t` (0..1).
pub fn day_fraction(t: NaiveTime) -> f32 {
    t.num_seconds_from_midnight() as f32 / 86_400.0
}

/// Where a moment `secs_from_now` ahead lands on today's 24 h bar, wrapping past midnight.
pub fn marker_pos(now: NaiveDateTime, secs_from_now: i64) -> f32 {
    let at = now.time().num_seconds_from_midnight() as i64 + secs_from_now.max(0);
    at.rem_euclid(86_400) as f32 / 86_400.0
}

/// "34° CLOUDY · H 41° L 28°  ·  LEAF STOP 12:10 AM  ·  SLEEP · 42 MIN". Empty parts are skipped.
pub fn info_strip(weather: Option<(&str, &str, &str)>, sleep: Option<&str>, leaf: Option<&str>) -> String {
    let mut parts = Vec::new();
    if let Some((temp, condition, detail)) = weather {
        let mut w = format!("{temp} {condition}").trim().to_string();
        if !detail.is_empty() {
            w = format!("{w} · {detail}");
        }
        parts.push(w.to_uppercase());
    }
    if let Some(l) = leaf
        && !l.is_empty()
    {
        parts.push(l.to_uppercase());
    }
    if let Some(s) = sleep {
        parts.push(format!("SLEEP · {}", s.to_uppercase()));
    }
    parts.join("  ·  ")
}

fn hhmm_fraction(s: &str) -> Option<f32> {
    NaiveTime::parse_from_str(s.trim(), "%H:%M").ok().map(day_fraction)
}

/// Startup: the saved face, dim level and night band.
pub fn init(laptop: &LaptopWindow, config: &Config) {
    apply_face(laptop, &config.screensaver);
    laptop.global::<ClockFace>().set_night_dim(config.screensaver.dim());
    set_night_band(laptop, &config.display);
}

pub fn apply_face(laptop: &LaptopWindow, cfg: &ScreensaverConfig) {
    let cf = laptop.global::<ClockFace>();
    cf.set_face(cfg.face().into());
    cf.set_face_label(cfg.face_label().into());
}

/// Night-mode hours as fractions of the day, for the timeline band.
pub fn set_night_band(laptop: &LaptopWindow, display: &DisplayConfig) {
    let cf = laptop.global::<ClockFace>();
    match (display.night_mode, hhmm_fraction(&display.night_start), hhmm_fraction(&display.night_end)) {
        (true, Some(start), Some(end)) => {
            cf.set_night_start(start);
            cf.set_night_end(end);
            cf.set_night_band(true);
        }
        _ => cf.set_night_band(false),
    }
}

/// Fill everything the screensaver shows. Does nothing unless the screensaver or the picker is up.
pub fn refresh(laptop: &LaptopWindow) {
    let tv = laptop.global::<TvUi>();
    let dash = laptop.global::<Dash>();
    let deck_face = laptop.global::<crate::DeckUi>().get_active() && laptop.global::<crate::DeckUi>().get_page() == "face";
    if !(tv.get_ambient() || dash.get_screensaver_open() || tv.get_screen() == "clock_face_picker" || deck_face) {
        return;
    }
    let now = crate::clock::now_local();
    let (format, _) = crate::clock::format();
    let t = face_text(now, format);
    let cf = laptop.global::<ClockFace>();
    cf.set_time_hm(t.time_hm.into());
    cf.set_time_ss(t.time_ss.into());
    cf.set_ampm(t.ampm.into());
    cf.set_hour_label(t.hour_label.into());
    cf.set_minute_label(t.minute_label.into());
    cf.set_previous_minute(t.previous_minute.into());
    cf.set_next_minute(t.next_minute.into());
    cf.set_hour(t.hour);
    cf.set_minute(t.minute);
    cf.set_second(t.second);
    cf.set_show_seconds(true); // the screensaver always shows seconds
    cf.set_date_label(t.date_label.into());
    cf.set_week_label(t.week_label.into());
    cf.set_tz_label(crate::clock::zone_abbrev().into());
    cf.set_day_progress(day_fraction(now.time()));
    cf.set_night(crate::bridge::night_active());

    let (temp, cond, detail) =
        (dash.get_weather_temp().to_string(), dash.get_weather_condition().to_string(), dash.get_weather_detail().to_string());
    let weather = dash.get_weather_on().then_some((temp.as_str(), cond.as_str(), detail.as_str()));

    let sl = laptop.global::<SleepState>();
    let phase = sl.get_phase();
    let counting = sl.get_active() && (phase == "counting" || phase == "warn");
    let sleep_text = if counting {
        Some(sl.get_label().to_string())
    } else if sl.get_active() && phase == "end_of_item" {
        Some("end of episode".to_string())
    } else {
        None
    };
    let leaf = laptop.global::<crate::InfoState>().get_card_leaf().to_string();
    let leaf_opt = (!leaf.is_empty()).then_some(leaf.as_str());
    cf.set_info_strip(info_strip(weather, sleep_text.as_deref(), leaf_opt).into());

    cf.set_has_sleep_marker(counting);
    crate::car_dash::refresh(laptop);
    if counting {
        cf.set_sleep_pos(marker_pos(now, sl.get_left() as i64));
        cf.set_sleep_label(sl.get_ends_at());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at(h: u32, m: u32, s: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 11, 28).unwrap().and_hms_opt(h, m, s).unwrap()
    }

    #[test]
    fn h12_midnight_and_noon() {
        let t = face_text(at(0, 5, 9), ClockFormat::H12);
        assert_eq!((t.time_hm.as_str(), t.ampm.as_str()), ("12:05", "AM"));
        assert_eq!((t.hour_label.as_str(), t.hour), ("12", 0));
        assert_eq!(t.time_ss, "09");
        let t = face_text(at(12, 30, 0), ClockFormat::H12);
        assert_eq!((t.time_hm.as_str(), t.ampm.as_str()), ("12:30", "PM"));
    }

    #[test]
    fn h24_labels() {
        let t = face_text(at(19, 5, 0), ClockFormat::H24);
        assert_eq!((t.time_hm.as_str(), t.ampm.as_str()), ("19:05", ""));
        assert_eq!((t.hour_label.as_str(), t.hour), ("19", 19));
        assert_eq!(face_text(at(7, 4, 0), ClockFormat::H24).time_hm, "07:04");
    }

    #[test]
    fn tape_wraps() {
        let t = face_text(at(10, 59, 0), ClockFormat::H12);
        assert_eq!((t.previous_minute.as_str(), t.next_minute.as_str()), ("58", "00"));
        let t = face_text(at(10, 0, 0), ClockFormat::H12);
        assert_eq!(t.previous_minute, "59");
    }

    #[test]
    fn date_and_week() {
        let t = face_text(at(21, 0, 0), ClockFormat::H12);
        assert_eq!(t.date_label, "SATURDAY, 28 NOVEMBER 2026");
        assert_eq!(t.week_label, "WEEK 48");
    }

    #[test]
    fn marker_wraps_past_midnight() {
        assert!((marker_pos(at(12, 0, 0), 6 * 3600) - 0.75).abs() < 1e-6);
        assert!((marker_pos(at(23, 0, 0), 2 * 3600) - 1.0 / 24.0).abs() < 1e-6);
        assert_eq!(marker_pos(at(12, 0, 0), -50), 0.5);
    }

    #[test]
    fn strip_skips_empty_parts() {
        assert_eq!(info_strip(None, None, None), "");
        assert_eq!(info_strip(Some(("34°", "Cloudy", "")), None, None), "34° CLOUDY");
        assert_eq!(
            info_strip(Some(("34°", "Cloudy", "H 41° L 28°")), Some("42 min"), Some("Leaf stop 12:10 AM")),
            "34° CLOUDY · H 41° L 28°  ·  LEAF STOP 12:10 AM  ·  SLEEP · 42 MIN"
        );
        assert_eq!(info_strip(None, Some("42 min"), None), "SLEEP · 42 MIN");
    }
}
