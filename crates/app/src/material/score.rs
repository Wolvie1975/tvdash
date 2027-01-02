use std::{cell::RefCell, time::{Duration, Instant}};

use chrono::Utc;
use slint::ComponentHandle;
use tvdash_core::{
    config::ClockFormat,
    models::{ScoreboardGame, ScoreboardPage},
};

use crate::{
    Display, LaptopWindow, MaterialScore, MaterialState, Scoreboard, SportsSettings, TvUi,
    scoreboard_view, settings, shell_tv::{ShellState, Tab}, tv_nav,
};

#[derive(Default)]
struct Summary {
    day: String,
    pending: bool,
    asked: Option<Instant>,
    retry: bool,
    live: Vec<ScoreboardGame>,
    upcoming: Option<ScoreboardGame>,
    selected: usize,
    origin: Option<(ShellState, Option<settings::Bookmark>)>,
}

thread_local! {
    static SUMMARY: RefCell<Summary> = RefCell::default();
}

pub(super) fn update(laptop: &LaptopWindow, minute: bool) {
    let tv = laptop.global::<TvUi>();
    let visible = !tv.get_video_full() && !tv.get_screen().ends_with("_picker")
        && (tv.get_screen() == "home" || tv.get_corner_active());
    if !visible || !laptop.global::<SportsSettings>().get_tab_visible() {
        return;
    }
    let day = tvdash_events::format::today_central().to_string();
    let now = Utc::now().timestamp();
    let (load, new_day) = SUMMARY.with_borrow_mut(|state| {
        let new_day = state.day != day;
        if new_day {
            state.day.clone_from(&day);
            state.live.clear();
            state.upcoming = None;
            state.pending = false;
            state.asked = None;
        }
        let due = state.upcoming.as_ref().and_then(|game| game.starts_at_utc).is_some_and(|start| start <= now);
        let old = state.asked.is_none_or(|at| at.elapsed() >= Duration::from_secs(if minute { 45 } else { 60 }));
        let load = !state.pending && old && (state.asked.is_none() || state.retry || !state.live.is_empty() || due);
        if load {
            state.pending = true;
            state.asked = Some(Instant::now());
        }
        (load, new_day)
    });
    if new_day {
        publish(laptop);
    }
    if load {
        laptop.global::<Scoreboard>().invoke_load_summary(day.into());
    }
}

pub(super) fn received(laptop: &LaptopWindow, day: &str, result: &Result<ScoreboardPage, String>) {
    SUMMARY.with_borrow_mut(|state| {
        if state.day != day {
            return;
        }
        state.pending = false;
        state.retry = result.is_err();
        let Ok(page) = result else { return };
        let current = state.live.get(state.selected).map(|game| game.event_id.clone());
        let games = || page.groups.iter().flat_map(|group| &group.games);
        state.live = games().filter(|game| game.status == "live").cloned().collect();
        state.upcoming = games().filter(|game| matches!(game.status.as_str(), "upcoming" | "scheduled" | "pre"))
            .min_by_key(|game| game.starts_at_utc.filter(|_| !game.time_tbd).unwrap_or(i64::MAX)).cloned();
        state.selected = current.as_ref().and_then(|id| state.live.iter().position(|game| game.event_id == *id)).unwrap_or(0);
    });
    publish(laptop);
}

fn view(laptop: &LaptopWindow, game: &ScoreboardGame) -> MaterialScore {
    let now = Utc::now().with_timezone(&chrono_tz::America::Chicago);
    let clock = if laptop.global::<Display>().get_h12() { ClockFormat::H12 } else { ClockFormat::H24 };
    let (status, _) = scoreboard_view::status_text(game, now, clock);
    let live = game.status == "live";
    MaterialScore {
        valid: true,
        live,
        status: if live && status != "LIVE" { format!("Live · {status}").into() }
            else if live { "Live".into() } else { status.into() },
        channel: game.broadcasts.as_str().into(),
        away: game.away_name.as_str().into(),
        away_total: game.away_score.as_str().into(),
        away_leads: game.away_leading,
        home: game.home_name.as_str().into(),
        home_total: game.home_score.as_str().into(),
        home_leads: game.home_leading,
    }
}

fn publish(laptop: &LaptopWindow) {
    let state = laptop.global::<MaterialState>();
    SUMMARY.with_borrow(|summary| {
        state.set_has_live_games(!summary.live.is_empty());
        let game = summary.live.get(summary.selected).or(summary.upcoming.as_ref());
        state.set_score(game.map(|game| view(laptop, game)).unwrap_or_default());
    });
}

pub(super) fn rotate(laptop: &LaptopWindow) {
    let focus = laptop.global::<MaterialState>().get_focus_id();
    if focus == "score" || !laptop.global::<SportsSettings>().get_tab_visible() {
        return;
    }
    let rotated = SUMMARY.with_borrow_mut(|summary| {
        if summary.live.len() < 2 {
            return false;
        }
        summary.selected = (summary.selected + 1) % summary.live.len();
        true
    });
    if rotated {
        publish(laptop);
    }
}

pub(super) fn open(laptop: &LaptopWindow) -> bool {
    if !laptop.global::<SportsSettings>().get_tab_visible() {
        return false;
    }
    let game = SUMMARY.with_borrow(|state| state.live.get(state.selected).or(state.upcoming.as_ref()).cloned());
    let Some(game) = game else { return false };
    let origin = (tv_nav::with_shell(|shell| shell.clone()), settings::bookmark(laptop));
    tv_nav::switch_tab(laptop, Tab::Sports);
    SUMMARY.with_borrow_mut(|state| state.origin = Some(origin));
    laptop.global::<MaterialState>().set_selected_game(view(laptop, &game));
    tv_nav::sync(laptop);
    true
}

pub(super) fn back(laptop: &LaptopWindow) -> bool {
    let origin = SUMMARY.with_borrow_mut(|state| state.origin.take());
    let Some((origin, bookmark)) = origin else { return false };
    clear(laptop);
    tv_nav::with_shell(|shell| *shell = origin);
    tv_nav::sync(laptop);
    if let Some(bookmark) = bookmark {
        settings::restore(laptop, bookmark);
        if laptop.global::<TvUi>().get_corner_active() {
            super::nav::point_at(laptop, "score");
        }
    }
    true
}

pub(super) fn clear(laptop: &LaptopWindow) {
    SUMMARY.with_borrow_mut(|state| state.origin = None);
    laptop.global::<MaterialState>().set_selected_game(MaterialScore::default());
}
