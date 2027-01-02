use chrono::{Days, TimeDelta};
use slint::ComponentHandle;
use tvdash_widgets::weather;

use crate::{LaptopWindow, MaterialForecast, MaterialState, bridge::info::Facts, format};

pub(super) fn update(laptop: &LaptopWindow, facts: &Facts<'_>) {
    let forecast = facts.weather.map(|weather| {
        let chance = |percent: Option<u8>| percent.map(|value| format!("{value}% rain")).unwrap_or_default();
        let next_rain = weather.hourly.iter().find(|hour| {
            hour.at >= facts.now && hour.at <= facts.now + TimeDelta::hours(24)
                && matches!(hour.code, 51..=67 | 80..=82 | 95..=99)
        });
        let today = weather.daily.iter().find(|day| day.date == facts.now.date());
        let night = || weather.hourly.iter().filter(|hour| {
            !hour.is_day && hour.at >= facts.now && hour.at <= facts.now + TimeDelta::hours(20)
        });
        let tonight_low = night().map(|hour| hour.temp).reduce(f64::min).or(today.map(|day| day.low));
        let tonight_rain = night().filter_map(|hour| hour.precip_pct).max().or(today.and_then(|day| day.precip_pct));
        let tomorrow = facts.now.date().checked_add_days(Days::new(1))
            .and_then(|date| weather.daily.iter().find(|day| day.date == date));
        MaterialForecast {
            next_rain: next_rain.map(|hour| format!("Rain at {}", format::hm(hour.at, facts.clock))).unwrap_or_default().into(),
            tonight: tonight_low.map(|low| format!("{low:.0}° low")).unwrap_or_default().into(),
            tonight_extra: chance(tonight_rain).into(),
            tomorrow: tomorrow.map(|day| format!("{:.0}° / {:.0}°", day.high, day.low)).unwrap_or_default().into(),
            tomorrow_extra: tomorrow.map(|day| {
                let rain = chance(day.precip_pct);
                if rain.is_empty() { weather::condition(day.code).into() }
                else { format!("{} · {rain}", weather::condition(day.code)) }
            }).unwrap_or_default().into(),
            tomorrow_icon: tomorrow.map(|day| format::weather_icon(day.code)).unwrap_or("").into(),
        }
    }).unwrap_or_default();
    laptop.global::<MaterialState>().set_forecast(forecast);
}
