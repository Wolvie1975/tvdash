use chrono::{TimeDelta, Timelike};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use tvdash_widgets::weather::condition;

use crate::{
    InfoState, LaptopWindow, MaterialDay, MaterialHour, MaterialState, MaterialWeather, TvUi,
    bridge::{self, info::{Facts, degrees, forecast_hours, format_hour, line_ys, temp_path, weather_headline}},
    focus::Rect, nav::Target,
};

const CHART_HEIGHT: f32 = 168.0;
const CHART_PAD: f32 = 70.0;

fn weather<const N: usize>(facts: &Facts<'_>, width: f32) -> MaterialWeather {
    let Some(weather) = facts.weather else { return MaterialWeather::default() };
    let start = facts.now.date().and_hms_opt(facts.now.hour(), 0, 0).unwrap_or(facts.now);
    let axis: [_; N] = std::array::from_fn(|i| start + TimeDelta::hours(i as i64));
    let hours = forecast_hours(Some(weather), &axis);
    let temps: [_; N] = std::array::from_fn(|i| {
        if i == 0 { Some(weather.temperature) } else { hours[i].map(|hour| hour.temp) }
    });
    let lowest = temps.iter().enumerate().filter_map(|(i, t)| t.map(|t| (i, t)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let summary = lowest.map_or_else(String::new, |(i, temp)| {
        if i > 0 && temp < weather.temperature - 0.5 {
            format!("Down to {} by {}.", degrees(temp), format_hour(axis[i].hour(), facts.clock))
        } else {
            format!("{} now.", degrees(weather.temperature))
        }
    });
    let summary = if hours.iter().any(|hour| hour.and_then(|hour| hour.precip_pct).is_some_and(|p| p > 0)) {
        format!("{summary} Rain chance is in blue.")
    } else { summary };
    let y = line_ys(&temps, CHART_HEIGHT);
    let cells: Vec<_> = (0..N).map(|i| MaterialHour {
        id: format!("hour:{}", axis[i].hour()).into(),
        label: if i == 0 { "Now".into() } else { format_hour(axis[i].hour(), facts.clock).into() },
        temp: temps[i].map(degrees).unwrap_or_default().into(),
        y: y[i].unwrap_or_default(),
        chance: hours[i].and_then(|hour| hour.precip_pct).unwrap_or(0).min(100).into(),
    }).collect();
    MaterialWeather {
        headline: weather_headline(Some(weather), &axis, facts.clock).trim_end_matches('.').into(),
        summary: summary.into(),
        hours: ModelRc::new(VecModel::from(cells)),
        temp_path: temp_path(&temps, width - 2.0 * CHART_PAD, CHART_HEIGHT).into(),
    }
}

pub(super) fn fill(laptop: &LaptopWindow, facts: &Facts<'_>) {
    let state = laptop.global::<MaterialState>();
    state.set_weather_narrow(weather::<9>(facts, 1196.0));
    state.set_weather_wide(weather::<12>(facts, 1708.0));
    let days = facts.weather.into_iter().flat_map(|w| &w.daily)
        .filter(|day| day.date >= facts.now.date()).take(5)
        .map(|day| {
            let today = day.date == facts.now.date();
            MaterialDay {
                label: if today { crate::words::TODAY.into() } else { day.date.format("%a").to_string().into() },
                high: degrees(day.high).into(),
                low: degrees(day.low).into(),
                condition: condition(day.code).into(),
                today,
            }
        }).collect::<Vec<_>>();
    crate::model::update(state.get_weather_days(), days, |model| state.set_weather_days(model));
}

fn leaf_panel(laptop: &LaptopWindow) -> bool {
    !laptop.global::<TvUi>().get_corner_active() && laptop.global::<InfoState>().get_leaf_state() != "off"
}

fn chart(laptop: &LaptopWindow) -> (MaterialWeather, f32) {
    let state = laptop.global::<MaterialState>();
    if leaf_panel(laptop) || laptop.global::<TvUi>().get_corner_active() {
        (state.get_weather_narrow(), 1196.0)
    } else {
        (state.get_weather_wide(), 1708.0)
    }
}

pub(super) fn targets(laptop: &LaptopWindow) -> Vec<Target> {
    let (forecast, width) = chart(laptop);
    let hours = forecast.hours;
    let info = laptop.global::<InfoState>();
    let mut targets = Vec::new();
    let mut add = |id: &str, x, y, w, h| targets.push(Target { id: id.into(), rect: Rect { x, y, w, h } });
    if info.get_has_alert() {
        add("advisory", 224.0, 158.0, width - 88.0, 42.0);
    }
    if !info.get_has_weather() {
        add("retry-weather", 224.0, 320.0, 200.0, 76.0);
    } else {
        let step = (width - 2.0 * CHART_PAD) / hours.row_count().saturating_sub(1).max(1) as f32;
        for (i, hour) in hours.iter().enumerate() {
            add(&hour.id, 180.0 + CHART_PAD + step * i as f32 - 49.0, 630.0, 98.0, 76.0);
        }
    }
    if leaf_panel(laptop) {
        add("check-leaf", 1440.0, 916.0, 408.0, 88.0);
    }
    targets
}

pub(super) fn start(laptop: &LaptopWindow) -> String {
    if leaf_panel(laptop) {
        "check-leaf".into()
    } else if laptop.global::<InfoState>().get_has_weather() {
        chart(laptop).0.hours.row_data(0).map(|hour| hour.id.to_string()).unwrap_or_else(|| "status".into())
    } else {
        "retry-weather".into()
    }
}

pub(super) fn activate(laptop: &LaptopWindow, id: &str) {
    let info = laptop.global::<InfoState>();
    match id {
        "advisory" => bridge::weather_alerts::open_active(laptop),
        "retry-weather" => info.invoke_check_weather(),
        "check-leaf" => info.invoke_check_leaf(),
        _ => {}
    }
}
