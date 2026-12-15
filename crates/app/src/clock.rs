//! Live clock for both windows. Runs on the UI thread via a Slint timer.

use std::{cell::Cell, time::Duration};

use chrono::{Local, NaiveDateTime, Timelike, Utc};
use slint::{ComponentHandle, Timer, TimerMode};
use tvdash_core::config::{ClockFormat, GeneralConfig};

use crate::{LaptopWindow, TvWindow};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockText {
    pub hh: String,
    pub mm: String,
    pub ss: String,
    pub ampm: String,
    pub year: String,
    /// "Wednesday, November 11" (TV).
    pub date: String,
    /// "Wednesday" and "November 11" (laptop header, two lines).
    pub weekday: String,
    pub weekday_upper: String,
    pub month_day: String,
    pub short_date: String,
    /// "Wed Nov 11" (GNOME top bar).
    pub abbr_date: String,
}

pub fn clock_text(now: NaiveDateTime, format: ClockFormat) -> ClockText {
    let hh = match format {
        ClockFormat::H24 => now.format("%H"),
        ClockFormat::H12 => now.format("%-I"),
    };
    let ampm = match format {
        ClockFormat::H12 => now.format("%p").to_string(),
        ClockFormat::H24 => String::new(),
    };
    let weekday = now.format("%A").to_string();
    let short_date = now.format("%b %d").to_string().to_uppercase();
    ClockText {
        hh: hh.to_string(),
        mm: now.format("%M").to_string(),
        ss: now.format("%S").to_string(),
        ampm,
        year: now.format("%Y").to_string(),
        date: now.format("%A, %B %-d").to_string(),
        weekday_upper: weekday.to_uppercase(),
        weekday,
        month_day: now.format("%B %-d").to_string(),
        short_date,
        abbr_date: now.format("%a %b %-d").to_string(),
    }
}

thread_local! {
    /// (12/24 h, seconds), changeable from Settings › Display.
    static FORMAT: Cell<(ClockFormat, bool)> = const { Cell::new((ClockFormat::H24, false)) };
    /// Time zone (None = system local), changes with the weather location.
    static TZ: Cell<Option<chrono_tz::Tz>> = const { Cell::new(None) };
}

/// Change the time zone the clocks show.
pub fn set_tz(tz: Option<chrono_tz::Tz>) {
    TZ.set(tz);
}

/// Change the clock format; the next tick (≤ 0.5 s) shows it.
pub fn set_format(format: ClockFormat, seconds: bool) {
    FORMAT.set((format, seconds));
}

/// Now, in the clock's zone (the weather location's, or system local).
pub fn now_local() -> NaiveDateTime {
    match TZ.get() {
        Some(tz) => Utc::now().with_timezone(&tz).naive_local(),
        None => Local::now().naive_local(),
    }
}

/// "CST", or "" when the zone has no abbreviation (system local often prints an offset).
pub fn zone_abbrev() -> String {
    let s = match TZ.get() {
        Some(tz) => Utc::now().with_timezone(&tz).format("%Z").to_string(),
        None => Local::now().format("%Z").to_string(),
    };
    if s.starts_with('+') || s.starts_with('-') { String::new() } else { s }
}

/// Current (12/24 h, seconds) setting.
pub fn format() -> (ClockFormat, bool) {
    FORMAT.get()
}

/// Start the clock. Keep the returned timer alive for as long as it should tick.
pub fn start(laptop: &LaptopWindow, tv: &TvWindow, general: &GeneralConfig) -> Timer {
    set_tz(general.tz());
    set_format(general.clock, general.seconds);
    let laptop = laptop.as_weak();
    let tv = tv.as_weak();
    let mut last: Option<ClockText> = None;
    let mut last_second: Option<u32> = None;
    let mut last_half_min: Option<i64> = None;

    let mut tick = move || {
        let now = match TZ.get() {
            Some(tz) => Utc::now().with_timezone(&tz).naive_local(),
            None => Local::now().naive_local(),
        };
        // The screensaver clock always shows seconds, so it's refreshed every
        // second (it does nothing unless the screensaver or its picker is up).
        let second_changed = last_second != Some(now.second());
        last_second = Some(now.second());
        let half_min = Utc::now().timestamp() / 30;
        let half_min_changed = last_half_min != Some(half_min);
        last_half_min = Some(half_min);
        let refresh_face = |laptop: &slint::Weak<LaptopWindow>| {
            if let Some(l) = laptop.upgrade() {
                if half_min_changed {
                    crate::bridge::info::on_30s_tick(&l);
                }
                if second_changed {
                    crate::clock_face::refresh(&l);
                }
            }
        };
        let (format, seconds) = FORMAT.get();
        let mut text = clock_text(now, format);
        if !seconds {
            text.ss.clear(); // dashboard clocks only redraw once a minute
        }
        if last.as_ref() == Some(&text) {
            refresh_face(&laptop);
            return;
        }
        let minute_changed = last.as_ref().is_none_or(|l| l.mm != text.mm);
        if let Some(l) = laptop.upgrade() {
            let dash = l.global::<crate::Dash>();
            dash.set_clock_ss(text.ss.as_str().into());
            dash.set_show_seconds(seconds);
            dash.set_clock_hh(text.hh.as_str().into());
            dash.set_clock_mm(text.mm.as_str().into());
            dash.set_clock_ampm(text.ampm.as_str().into());
            dash.set_clock_year(text.year.as_str().into());
            dash.set_weekday(text.weekday.as_str().into());
            dash.set_weekday_upper(text.weekday_upper.as_str().into());
            dash.set_date_text(text.month_day.as_str().into());
            dash.set_date_short(text.short_date.as_str().into());
            l.global::<crate::GnomeNav>().set_date_line(text.abbr_date.as_str().into());
        }
        if let Some(t) = tv.upgrade() {
            t.set_clock_hh(text.hh.as_str().into());
            t.set_clock_mm(text.mm.as_str().into());
            t.set_clock_ampm(text.ampm.as_str().into());
            t.set_date_text(text.date.as_str().into());
            t.set_clock_ss(text.ss.as_str().into());
            t.set_show_seconds(seconds);
        }
        if minute_changed && let (Some(l), Some(t)) = (laptop.upgrade(), tv.upgrade()) {
            crate::bridge::on_minute(&l, &t);
            crate::saver::on_minute(&l);
        }
        last = Some(text);
        refresh_face(&laptop);
    };

    tick();
    let timer = Timer::default();
    // Poll twice a second so the minute flips within ~0.5 s of the real change.
    timer.start(TimerMode::Repeated, Duration::from_millis(500), tick);
    timer
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at(h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 11, 11).unwrap().and_hms_opt(h, m, 5).unwrap()
    }

    #[test]
    fn formats_24h() {
        let t = clock_text(at(7, 4), ClockFormat::H24);
        assert_eq!((t.hh.as_str(), t.mm.as_str()), ("07", "04"));
        assert_eq!(t.date, "Wednesday, November 11");
        assert_eq!((t.weekday.as_str(), t.month_day.as_str()), ("Wednesday", "November 11"));
        assert_eq!((t.weekday_upper.as_str(), t.short_date.as_str()), ("WEDNESDAY", "NOV 11"));
        assert_eq!(t.abbr_date, "Wed Nov 11");
    }

    #[test]
    fn formats_12h() {
        let t = clock_text(at(19, 30), ClockFormat::H12);
        assert_eq!((t.hh.as_str(), t.mm.as_str()), ("7", "30"));
    }
}
