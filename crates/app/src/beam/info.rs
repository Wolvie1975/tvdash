//! Information uses the full forecast since the shared hourly row only covers eight hours.
use std::cell::RefCell;

use chrono::{Datelike, Timelike};
use slint::Model;
use tvdash_core::config::ClockFormat;
use tvdash_widgets::weather::{condition, weather_glyph};

use super::*;
use crate::bridge::{info::{Facts, format_hour}, weather_alerts};
use crate::nav::{Target, page::{Landing, PageFocus}};
use crate::{InfoDay, InfoHour, InfoState};

const LEAF: &str = "info:leaf";
const ALERT: &str = "info:advisory";

thread_local! {
    static PAGE: RefCell<PageFocus<Tab>> = RefCell::default();
}

fn hour(h: u32, clock: ClockFormat) -> String {
    match (clock, h) {
        (ClockFormat::H12, 0) => "Midnight".into(),
        (ClockFormat::H12, 12) => "Noon".into(),
        _ => format_hour(h, clock),
    }
}

pub(super) fn fill(l: &LaptopWindow, facts: &Facts) {
    let state = l.global::<BeamState>();
    let mut hours = Vec::new();
    let mut days = Vec::new();
    let mut outlook = String::new();
    if let Some(w) = facts.weather {
        let future = w.hourly.iter().filter(|h| h.at > facts.now);
        for h in future.clone().filter(|h| h.at.hour() % 2 == 0).take(5) {
            hours.push(InfoHour {
                label: hour(h.at.hour(), facts.clock).into(),
                temp: format!("{}°", h.temp.round() as i64).into(),
                glyph: weather_glyph(h.code, h.is_day).into(),
                precip: h.precip_pct.unwrap_or_default() as i32,
                now: false,
            });
        }
        for d in w.daily.iter().filter(|d| d.date > facts.now.date()).take(5) {
            days.push(InfoDay {
                label: d.date.weekday().to_string().into(),
                glyph: weather_glyph(d.code, true).into(),
                hi: format!("{}°", d.high.round() as i64).into(),
                lo: format!("{}°", d.low.round() as i64).into(),
                today: false,
            });
        }
        if let Some(h) = future.take(12).find(|h| {
            matches!(weather_glyph(h.code, h.is_day), "rain" | "snow" | "sleet" | "storm" | "drizzle")
                && h.precip_pct.is_none_or(|p| p >= 50)
        }) {
            outlook = format!("{} from {}", condition(h.code), hour(h.at.hour(), facts.clock));
        }
    }
    if !state.get_hours().iter().eq(hours.iter().cloned()) {
        state.set_hours(ModelRc::new(VecModel::from(hours)));
    }
    if !state.get_days().iter().eq(days.iter().cloned()) {
        state.set_days(ModelRc::new(VecModel::from(days)));
    }
    state.set_outlook(outlook.into());
}

pub(super) fn leave() {
    PAGE.with_borrow_mut(|p| p.leave());
}

pub(super) fn sync(l: &LaptopWindow) {
    let info = l.global::<InfoState>();
    let mut targets = Vec::new();
    if info.get_leaf_state() != "off" {
        targets.push(Target { id: LEAF.into(), rect: Rect { x: 1200., y: 90., w: 480., h: 480. } });
    }
    if info.get_has_alert() {
        targets.push(Target { id: ALERT.into(), rect: Rect { x: 120., y: 72., w: 440., h: 58. } });
    }
    let from = tv_nav::focused_tile();
    let (idx, id) = PAGE.with_borrow_mut(|p| {
        let entered = p.enter("info", Tab::Information, from);
        let idx = p.land(Tab::Information, targets, Landing {
            from, entered, start: LEAF, want: None, gone: [Some(ALERT), None],
        }, |_| false);
        (idx, p.focus.focused_id().unwrap_or_default().to_owned())
    });
    tv_nav::set_focused_tile(l, idx);
    l.global::<BeamState>().set_focus_id(if tv_nav::dock_focused() { "".into() } else { id.into() });
}

pub(super) fn point(l: &LaptopWindow, id: &str, click: bool) {
    let Some(idx) = PAGE.with_borrow_mut(|p| {
        let idx = p.focus.position(id)?;
        p.used();
        Some(idx)
    }) else { return };
    if tv_nav::dock_focused() || tv_nav::focused_tile() != idx {
        tv_nav::hover_tile(l, idx);
    }
    if click {
        match id {
            LEAF => l.global::<InfoState>().invoke_check_leaf(),
            ALERT => weather_alerts::open_active(l),
            _ => {}
        }
    }
}

pub(super) fn key(l: &LaptopWindow, text: &str) -> Option<bool> {
    let id = l.global::<BeamState>().get_focus_id();
    if is_back(text) || (id.is_empty() && is_ok(text)) {
        return Some(Beam.open_menu(l));
    }
    if is_ok(text) {
        point(l, &id, true);
        return Some(true);
    }
    match decode_dir(text)? {
        Dir::Left | Dir::Up => point(l, ALERT, false),
        Dir::Right => point(l, LEAF, false),
        Dir::Down if id == ALERT && l.global::<InfoState>().get_leaf_state() != "off" => point(l, LEAF, false),
        Dir::Down => return Some(Beam.open_menu(l)),
    }
    Some(true)
}
