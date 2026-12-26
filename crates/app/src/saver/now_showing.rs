//! Now showing: the slides and the clock.

use std::time::Duration;

use chrono::{NaiveDateTime, TimeDelta, Timelike};
use slint::{ComponentHandle, SharedString, Timer, TimerMode};
use tvdash_core::config::ClockFormat;
use tvdash_core::models::{MediaItem, MediaKind};

use crate::{Dash, LaptopWindow, Saver, SleepState};
use super::{marquee, RenderedSlide, RT};

pub(super) fn activate_now_showing(laptop: &LaptopWindow, slides_count: usize) {
    RT.with_borrow_mut(|rt| {
        rt.face = "now-showing".into();
        rt.timers.clear();
        rt.fade_timer = None;
    });
    laptop.global::<Saver>().set_active_face("now-showing".into());
    apply_current_slide(laptop);

    // 600 ms bulb chase timer (dims 1 of 3 groups at a time)
    let bulb_timer = Timer::default();
    let weak = laptop.as_weak();
    bulb_timer.start(TimerMode::Repeated, Duration::from_millis(600), move || {
        let Some(l) = weak.upgrade() else { return };
        let phase = RT.with_borrow_mut(|rt| {
            if !rt.active {
                return None;
            }
            rt.bulb_phase = (rt.bulb_phase + 1) % 3;
            Some(rt.bulb_phase)
        });
        if let Some(p) = phase {
            l.global::<Saver>().set_bulb_phase(p);
        }
    });

    let mut timers = vec![bulb_timer];

    // 1 s rotation timer when there are at least 2 slides
    if slides_count > 1 {
        let rot_timer = Timer::default();
        let weak = laptop.as_weak();
        rot_timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
            let Some(l) = weak.upgrade() else { return };
            advance_ns_rotation(&l);
        });
        timers.push(rot_timer);
    }

    RT.with_borrow_mut(|rt| rt.timers = timers);
}

fn advance_ns_rotation(laptop: &LaptopWindow) {
    let should_swap = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.ns_slides.len() <= 1 {
            return false;
        }
        rt.ns_elapsed_secs += 1;
        let dur = rt.ns_slides[rt.ns_idx].duration_secs;
        if rt.ns_elapsed_secs >= dur {
            rt.ns_elapsed_secs = 0;
            rt.ns_idx = (rt.ns_idx + 1) % rt.ns_slides.len();
            true
        } else {
            false
        }
    });
    if !should_swap {
        return;
    }
    // 250 ms fade out -> swap text -> fade back in.
    laptop.global::<Saver>().set_ns_board_opacity(0.0);
    let weak = laptop.as_weak();
    let fade = Timer::default();
    fade.start(TimerMode::SingleShot, Duration::from_millis(250), move || {
        let Some(l) = weak.upgrade() else { return };
        if !RT.with_borrow(|rt| rt.active) {
            return;
        }
        apply_current_slide(&l);
        l.global::<Saver>().set_ns_board_opacity(1.0);
    });
    RT.with_borrow_mut(|rt| {
        rt.fade_timer = Some(fade);
    });
}

pub(super) fn refresh_shared(laptop: &LaptopWindow) {
    let now = crate::clock::now_local();
    let (fmt, _) = crate::clock::format();
    let (time, ampm, date) = format_clock_parts(now, fmt);

    let dash = laptop.global::<Dash>();
    let temp = dash.get_weather_temp().to_string();
    let cond = dash.get_weather_condition().to_string();
    let weather_on = dash.get_weather_on();

    let sl = laptop.global::<SleepState>();
    let phase = sl.get_phase();
    let sleep_text = if sl.get_active() && (phase == "counting" || phase == "warn") {
        let lbl = sl.get_label().to_string();
        (!lbl.is_empty()).then(|| format!("Sleep in {lbl}"))
    } else if sl.get_active() && phase == "end_of_item" {
        Some("Sleep at end of episode".to_string())
    } else {
        None
    };

    let weather = format_weather_line(
        if weather_on { &temp } else { "" },
        if weather_on { &cond } else { "" },
        sleep_text.as_deref(),
    );

    let saver = laptop.global::<Saver>();
    RT.with_borrow_mut(|rt| {
        if rt.last_time != time {
            rt.last_time = time.clone();
            saver.set_time(SharedString::from(time));
        }
        if rt.last_ampm != ampm {
            rt.last_ampm = ampm.clone();
            saver.set_ampm(SharedString::from(ampm));
        }
        if rt.last_date != date {
            rt.last_date = date.clone();
            saver.set_date_line(SharedString::from(date));
        }
        if rt.last_weather != weather {
            rt.last_weather = weather.clone();
            saver.set_weather_line(SharedString::from(weather));
        }
    });
}

pub(super) fn apply_current_slide(laptop: &LaptopWindow) {
    let slide = RT.with_borrow(|rt| rt.ns_slides.get(rt.ns_idx).cloned());
    let saver = laptop.global::<Saver>();
    let Some(slide) = slide else {
        saver.set_ns_title("".into());
        saver.set_ns_title_px(112.0);
        saver.set_ns_line2("".into());
        saver.set_ns_line3("".into());
        saver.set_ns_booth_top("".into());
        saver.set_ns_booth_mid("".into());
        saver.set_ns_booth_bot("".into());
        return;
    };
    let now = crate::clock::now_local();
    let (fmt, _) = crate::clock::format();
    let r = render_slide(&slide.item, now, fmt);
    saver.set_ns_title(r.title.into());
    saver.set_ns_title_px(r.title_px);
    saver.set_ns_line2(r.line2.into());
    saver.set_ns_line3(r.line3.into());
    saver.set_ns_booth_top(r.booth_top.into());
    saver.set_ns_booth_mid(r.booth_mid.into());
    saver.set_ns_booth_bot(r.booth_bot.into());
}

/// Format `(time, ampm, date_line)` for the screensaver header.
pub(crate) fn format_clock_parts(now: NaiveDateTime, fmt: ClockFormat) -> (String, String, String) {
    let (h, m) = (now.hour(), now.minute());
    let time = match fmt {
        ClockFormat::H24 => format!("{h:02}:{m:02}"),
        ClockFormat::H12 => {
            let h12 = match h % 12 {
                0 => 12,
                x => x,
            };
            format!("{h12}:{m:02}")
        }
    };
    let ampm = match fmt {
        ClockFormat::H12 => if h >= 12 { "PM" } else { "AM" }.to_string(),
        ClockFormat::H24 => String::new(),
    };
    let date = now.format("%A, %B %-d").to_string();
    (time, ampm, date)
}

/// Format `now + mins_left` in the active 12/24 h format (`7:37 PM` or `19:37`).
pub(crate) fn format_end_time(now: NaiveDateTime, mins_left: u32, fmt: ClockFormat) -> String {
    let end = now + TimeDelta::minutes(mins_left as i64);
    let (time, ampm, _) = format_clock_parts(end, fmt);
    if ampm.is_empty() { time } else { format!("{time} {ampm}") }
}

/// Format full runtime without "left" (`1 h 52 m`, `45 m`, `2 h`).
pub(crate) fn format_full_length(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, 0) => String::new(),
        (0, m) => format!("{m} m"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} m"),
    }
}

/// `"34° and cloudy"` plus optional `"Sleep in 42 min"`.
pub(crate) fn format_weather_line(temp: &str, cond: &str, sleep: Option<&str>) -> String {
    let temp = temp.trim();
    let cond = cond.trim().to_lowercase();
    let weather = match (temp.is_empty(), cond.is_empty()) {
        (false, false) => format!("{temp} and {cond}"),
        (false, true) => temp.to_string(),
        (true, _) => String::new(),
    };
    let mut parts = Vec::new();
    if !weather.is_empty() {
        parts.push(weather);
    }
    if let Some(s) = sleep.filter(|s| !s.is_empty()) {
        parts.push(s.to_string());
    }
    parts.join("  ·  ")
}

pub(super) fn render_slide(item: &MediaItem, now: NaiveDateTime, fmt: ClockFormat) -> RenderedSlide {
    let title_upper = item.title.to_uppercase();
    let title_px = marquee::title_px(item.title.chars().count());

    let line2 = match item.kind {
        MediaKind::Episode => {
            let mut parts = Vec::new();
            if let Some(ep) = item.episode_label.as_deref().filter(|s| !s.is_empty()) {
                parts.push(ep.to_string());
            }
            if let Some(sub) = item.subtitle.as_deref().filter(|s| !s.is_empty()) {
                parts.push(sub.to_string());
            }
            parts.join(" · ").to_uppercase()
        }
        _ => item.extra.cast.iter().take(2).cloned().collect::<Vec<_>>().join("  ·  ").to_uppercase(),
    };

    let runtime_secs = (item.duration_ms.unwrap_or(0) / 1000) as u32;
    let resume_secs = (item.resume_ms.unwrap_or(0) / 1000) as u32;
    let mins_left = marquee::minutes_left(runtime_secs, resume_secs);

    let line3 = if runtime_secs > 0 {
        let end = format_end_time(now, mins_left, fmt);
        marquee::out_by(resume_secs, &end).to_uppercase()
    } else {
        String::new()
    };

    let (booth_top, booth_mid) = if resume_secs > 0 {
        let paused_min = (resume_secs / 60).max(1);
        let mid = if runtime_secs > 0 { marquee::left_text(mins_left) } else { String::new() };
        (format!("Paused at {paused_min} min"), mid)
    } else {
        let full_min = runtime_secs.div_ceil(60);
        ("Ready when you are".to_string(), format_full_length(full_min))
    };

    let mut bot_parts = Vec::new();
    if let Some(r) = item.extra.content_rating.as_deref().filter(|s| !s.is_empty()) {
        bot_parts.push(r.to_string());
    }
    if let Some(g) = item.extra.genres.first().filter(|s| !s.is_empty()) {
        bot_parts.push(g.clone());
    }
    if let Some(y) = item.extra.year {
        bot_parts.push(y.to_string());
    }
    let booth_bot = bot_parts.join("  ·  ");

    RenderedSlide { title: title_upper, title_px, line2, line3, booth_top, booth_mid, booth_bot }
}

pub(super) fn format_runtime(ms: Option<u64>) -> String {
    let Some(ms) = ms.filter(|&m| m > 0) else { return "— not listed —".into() };
    let mins = ms / 60_000;
    let h = mins / 60;
    let m = mins % 60;
    if h > 0 { format!("{h} h {m} min") } else { format!("{m} min") }
}
