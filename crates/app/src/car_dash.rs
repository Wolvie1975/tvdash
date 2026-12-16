//! Car dash screensaver pure gauge math & state refresh (Part A & Part B).

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{AmbientState, CarDash, Dash, DashTick, DeckNowPlaying, DeckUi, InfoState, LaptopWindow, SleepState};

/// Gauge scale for a runtime: `(scale_max_min, step_min)`.
pub fn gauge_scale(runtime_secs: u32) -> (u32, u32) {
    let mins = (runtime_secs as f32 / 60.0).ceil().max(1.0) as u32;
    let step = match mins {
        0..=30 => 5,
        31..=60 => 10,
        61..=120 => 20,
        121..=180 => 30,
        _ => 60,
    };
    (mins.div_ceil(step) * step, step)
}

/// Needle position `0.0..=1.0`, clamped.
pub fn frac(pos_secs: u32, scale_max_min: u32) -> f32 {
    let max_secs = (scale_max_min.max(1) as f32) * 60.0;
    (pos_secs as f32 / max_secs).clamp(0.0, 1.0)
}

/// Where the END tick goes (`0.0..=1.0`).
pub fn end_frac(runtime_secs: u32, scale_max_min: u32) -> f32 {
    frac(runtime_secs, scale_max_min)
}

/// Red zone `(from, to)` in `0.0..=1.0`: last 5 minutes, or last 10% under 10 minutes.
pub fn red_zone(runtime_secs: u32, scale_max_min: u32) -> (f32, f32) {
    if runtime_secs == 0 {
        return (0.0, 0.0);
    }
    let to = end_frac(runtime_secs, scale_max_min);
    let from_secs = if runtime_secs < 600 {
        ((runtime_secs as f32) * 0.9).round() as u32
    } else {
        runtime_secs.saturating_sub(300)
    };
    (frac(from_secs, scale_max_min), to)
}

/// Gauge label strings from `0` to `scale_max` by `step`.
pub fn labels(scale_max: u32, step: u32) -> Vec<String> {
    let step = step.max(1);
    (0..=scale_max).step_by(step as usize).map(|v| v.to_string()).collect()
}

/// Analog hour hand fraction `0.0..=1.0` on a 12-hour dial.
pub fn clock_frac(hour: u32, minute: u32) -> f32 {
    ((hour % 12) as f32 + (minute % 60) as f32 / 60.0) / 12.0
}

/// Duration formatted as `m:ss` under 1 h or `h:mm:ss` from 1 h.
pub fn time_text(secs: u32) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// `(is_day, rain_soon)` for Car dash: day theme from `Weather.is_day` (night when no weather),
/// rain light on when any of the next 8 hours has ≥ 50 % chance of precipitation.
pub fn weather_flags(weather: Option<&tvdash_core::models::Weather>) -> (bool, bool) {
    match weather {
        Some(w) => (w.is_day, w.hourly.iter().take(8).any(|h| h.precip_pct.unwrap_or(0) >= 50)),
        None => (false, false),
    }
}

/// Populate `CarDash` global for both TV Up-Next/Clock mode and Deck Live Playback mode.
pub fn refresh(laptop: &LaptopWindow) {
    let cd = laptop.global::<CarDash>();
    let amb = laptop.global::<AmbientState>();
    let np = laptop.global::<DeckNowPlaying>();
    let info = laptop.global::<InfoState>();
    let dash = laptop.global::<Dash>();
    let sleep = laptop.global::<SleepState>();
    let is_deck = laptop.global::<DeckUi>().get_active();

    let use_live = is_deck && np.get_active() && np.get_duration_s() > 0;
    let use_up_next = !use_live && !amb.get_up_next_title().is_empty() && amb.get_up_next_duration_s() > 0;

    if use_live || use_up_next {
        let (dur_s, pos_s, title, sub, is_movie) = if use_live {
            (
                np.get_duration_s().max(1) as u32,
                np.get_position_s().max(0) as u32,
                np.get_title().to_string(),
                np.get_subtitle().to_string(),
                false,
            )
        } else {
            (
                amb.get_up_next_duration_s().max(1) as u32,
                amb.get_up_next_offset_s().max(0) as u32,
                amb.get_up_next_title().to_string(),
                amb.get_up_next_line().to_string(),
                amb.get_up_next_is_movie(),
            )
        };
        let (scale_max, step) = gauge_scale(dur_s);
        let lbls = labels(scale_max, step);
        let n = (lbls.len().saturating_sub(1)).max(1);
        let ticks: Vec<DashTick> = lbls
            .into_iter()
            .enumerate()
            .map(|(i, label)| {
                let f = i as f32 / n as f32;
                DashTick { frac: f, major: true, label: label.into(), red: false }
            })
            .collect();
        let (rz_from, rz_to) = red_zone(dur_s, scale_max);
        cd.set_mode("up-next".into());
        cd.set_left_label(if is_movie { "MOVIE · MIN" } else if use_live { "PLAYING · MIN" } else { "UP NEXT · MIN" }.into());
        cd.set_left_ticks(ModelRc::new(VecModel::from(ticks)));
        cd.set_left_needle(frac(pos_s, scale_max));
        cd.set_left_has_end(true);
        cd.set_left_end(end_frac(dur_s, scale_max));
        cd.set_left_red_from(rz_from);
        cd.set_left_red_to(rz_to);
        cd.set_left_value(time_text(pos_s).into());
        cd.set_left_sub(format!("{} left", time_text(dur_s.saturating_sub(pos_s))).into());
        cd.set_lower_kicker(if use_live { "ON THE MONITOR" } else { "UP NEXT" }.into());
        cd.set_lower_title(title.into());
        cd.set_lower_line(if sub.is_empty() {
            format!("resume at {}", time_text(pos_s))
        } else {
            format!("{sub} · {}", time_text(pos_s))
        }.into());
        cd.set_has_poster(amb.get_up_next_has_poster());
        cd.set_poster(amb.get_up_next_poster());
    } else {
        let ticks: Vec<DashTick> = (0..=12)
            .map(|h| DashTick {
                frac: h as f32 / 12.0,
                major: h % 2 == 0,
                label: if h % 2 == 0 { h.to_string().into() } else { "".into() },
                red: false,
            })
            .collect();
        let hh: u32 = dash.get_clock_hh().parse().unwrap_or(12);
        let mm: u32 = dash.get_clock_mm().parse().unwrap_or(0);
        cd.set_mode("clock".into());
        cd.set_left_label("CLOCK · HOURS".into());
        cd.set_left_ticks(ModelRc::new(VecModel::from(ticks)));
        cd.set_left_needle(clock_frac(hh, mm));
        cd.set_left_has_end(false);
        cd.set_left_end(1.0);
        cd.set_left_red_from(0.0);
        cd.set_left_red_to(0.0);
        cd.set_left_value(format!("{}:{}", dash.get_clock_hh(), dash.get_clock_mm()).into());
        cd.set_left_sub(dash.get_clock_ampm());
        cd.set_lower_kicker("TODAY".into());
        cd.set_lower_title(info.get_condition());
        cd.set_lower_line(info.get_card_line());
        cd.set_has_poster(false);
    }

    // Right gauge (Leaf)
    let leaf_state = info.get_leaf_state().to_string();
    cd.set_leaf_state(leaf_state.clone().into());
    cd.set_leaf_needle(if matches!(leaf_state.as_str(), "charging" | "done") {
        info.get_leaf_now()
    } else {
        0.0
    });
    cd.set_leaf_target(info.get_leaf_target());
    cd.set_leaf_value(if matches!(leaf_state.as_str(), "charging" | "done") {
        info.get_leaf_centre()
    } else {
        "—".into()
    });
    cd.set_leaf_sub(match leaf_state.as_str() {
        "charging" => format!("⚡ full ~{}", info.get_leaf_stop_time()).into(),
        "done" => "Turn the charger off".into(),
        "idle" => "No charge set".into(),
        "offline" => "Leaf offline".into(),
        _ => "Leaf not set up".into(),
    });

    // Centre clock + lights
    cd.set_clock(format!("{}:{}", dash.get_clock_hh(), dash.get_clock_mm()).into());
    let ampm = dash.get_clock_ampm();
    let wx = if dash.get_weather_on() { format!(" · {}", dash.get_weather_temp()) } else { String::new() };
    cd.set_clock_sub(format!("{}{}{}", if ampm.is_empty() { String::new() } else { format!("{ampm} · ") }, dash.get_date_text(), wx).into());
    let (is_day, rain_soon) = crate::bridge::car_dash_weather();
    cd.set_day(is_day);
    cd.set_light_playing(is_deck && np.get_active());
    cd.set_light_charging(leaf_state == "charging");
    cd.set_light_sleep(sleep.get_active());
    cd.set_light_rain(rain_soon);
    cd.set_light_alert(info.get_has_alert());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_matches_spec_table() {
        assert_eq!(gauge_scale(22 * 60), (25, 5));
        assert_eq!(gauge_scale(54 * 60), (60, 10));
        assert_eq!(gauge_scale(48 * 60), (50, 10));
        assert_eq!(gauge_scale(112 * 60), (120, 20));
        assert_eq!(gauge_scale(170 * 60), (180, 30));
        assert_eq!(gauge_scale(200 * 60), (240, 60));
        assert_eq!(gauge_scale(60 * 60), (60, 10));
        assert_eq!(gauge_scale(1), (5, 5));
    }

    #[test]
    fn red_zone_and_clock_and_time_text() {
        let (f, t) = red_zone(54 * 60, 60);
        assert!((f - 49.0 / 60.0).abs() < 1e-4);
        assert!((t - 54.0 / 60.0).abs() < 1e-4);

        let (sf, st) = red_zone(8 * 60, 10);
        assert!((sf - 7.2 / 10.0).abs() < 1e-3);
        assert!((st - 8.0 / 10.0).abs() < 1e-4);

        assert!((clock_frac(18, 9) - 6.15 / 12.0).abs() < 1e-5);
        assert_eq!(time_text(31 * 60 + 12), "31:12");
        assert_eq!(time_text(3600 + 14 * 60 + 5), "1:14:05");
    }

    #[test]
    fn weather_flags_day_and_rain_light() {
        use chrono::NaiveDate;
        use tvdash_core::models::{HourWeather, Weather};

        assert_eq!(weather_flags(None), (false, false));

        let at = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap().and_hms_opt(12, 0, 0).unwrap();
        let hr = |pct: Option<u8>| HourWeather { at, temp: 50.0, code: 0, is_day: true, precip_pct: pct };
        let mut w = Weather {
            temperature: 50.0,
            code: 0,
            condition: "Clear".into(),
            high: None,
            low: None,
            feels_like: None,
            is_day: true,
            wind: None,
            humidity: None,
            hourly: vec![hr(Some(10)), hr(Some(49)), hr(None), hr(Some(20))],
            daily: vec![],
        };
        assert_eq!(weather_flags(Some(&w)), (true, false));

        // 50% within next 8 hours lights up rain; 9th hour (index 8) does not.
        w.hourly = vec![hr(Some(10)); 8];
        w.hourly.push(hr(Some(90)));
        assert_eq!(weather_flags(Some(&w)), (true, false));

        w.hourly[7] = hr(Some(50));
        w.is_day = false;
        assert_eq!(weather_flags(Some(&w)), (false, true));
    }
}
