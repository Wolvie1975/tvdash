use slint::{ComponentHandle, Model};
use tvdash_core::{
    AppEvent, Command, Layout,
    config::DashboardUi,
    events::PlayerStatus,
    models::{PlayState, SourceKind},
};

use crate::{
    LaptopWindow, MaterialState, Scoreboard, TvUi, TvWindow, bridge,
    shell_tv::Tab, tv_nav,
};

fn window() -> (LaptopWindow, TvWindow, tokio::sync::mpsc::UnboundedReceiver<Command>) {
    let (laptop, tv) = bridge::tests::windows();
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    crate::callbacks::wire(&laptop, tx.clone());
    bridge::set_command_sender(tx);
    bridge::display::refresh_dashboard_choices(&laptop, DashboardUi::Material);
    tv_nav::init(&laptop, Layout::Tv);
    tv_nav::go_home(&laptop);
    (laptop, tv, rx)
}

#[test]
fn corner_playback_uses_a_different_hero_and_opens_next_up_details() {
    let (laptop, tv, mut commands) = window();
    let send = |event| bridge::apply_for_test(&laptop, &tv, event);
    let state = laptop.global::<MaterialState>();
    let ui = laptop.global::<TvUi>();
    let item = |key, name| bridge::tests::item(SourceKind::Plex, key, name);
    let current = item("m1", "Playing title");
    let alternate = item("m2", "Other title");
    let next = item("m3", "Following title");
    send(AppEvent::ContinueWatching(SourceKind::Plex, vec![current.clone(), alternate, next]));
    ui.set_video_on(true);
    send(AppEvent::Player(Some(PlayerStatus {
        item: current.clone(),
        state: PlayState::Playing,
        position_ms: 3_600_000,
        duration_ms: current.duration_ms,
    })));
    assert_eq!(state.get_hero().title, "Other title");
    assert_eq!(state.get_next_up().iter().map(|card| card.key.to_string()).collect::<Vec<_>>(), ["m3"]);
    while commands.try_recv().is_ok() {}
    state.invoke_activate("up:m3".into());
    assert!(std::iter::from_fn(|| commands.try_recv().ok()).any(|cmd| matches!(cmd, Command::OpenMovie(key) if key == "m3")));
}

#[test]
fn score_summary_refresh_preserves_the_shared_scoreboard_and_focused_game() {
    let (laptop, tv, mut commands) = window();
    let send = |event| bridge::apply_for_test(&laptop, &tv, event);
    let state = laptop.global::<MaterialState>();
    let scoreboard = laptop.global::<Scoreboard>();
    let ui = laptop.global::<TvUi>();
    tv_nav::set_sports_visible(&laptop, true);
    tv_nav::go_home(&laptop);

    let first = bridge::tests::scores(2, 1, 0);
    let day = first.day.clone();
    assert!(std::iter::from_fn(|| commands.try_recv().ok()).any(|cmd| matches!(cmd, Command::LoadScoreSummary { day: requested } if requested == day)));
    let mut filtered = bridge::tests::scores(0, 0, 1);
    filtered.day.clone_from(&filtered.prev_day);
    filtered.show = "c:hockey|nhl".into();
    filtered.is_today = false;
    send(AppEvent::Scoreboard(Ok(filtered.clone())));
    send(AppEvent::ScoreSummary { day: day.clone(), result: Ok(first.clone()) });
    assert_eq!(scoreboard.get_day(), filtered.day);
    assert_eq!(scoreboard.get_show(), filtered.show);
    assert_eq!(scoreboard.get_final_cards().row_count(), 1);

    state.invoke_hover("score".into());
    let away = state.get_score().away;
    state.invoke_rotate_score();
    assert_eq!(state.get_score().away, away);
    state.invoke_hover("clock".into());
    state.invoke_rotate_score();
    let next = state.get_score().away;
    assert_ne!(next, away);
    send(AppEvent::ScoreSummary { day, result: Ok(first) });
    assert_eq!(state.get_score().away, next);

    ui.set_video_on(true);
    tv_nav::switch_tab(&laptop, Tab::Library);
    state.invoke_activate("score".into());
    assert_eq!(ui.get_screen(), "sports");
    assert!(state.get_selected_game().valid);
    state.invoke_activate("game-back".into());
    assert_eq!(ui.get_screen(), "library");
}

#[test]
fn apps_start_on_last_used_and_keep_focus_when_the_grid_reflows() {
    use std::collections::BTreeMap;
    use slint::{SharedString, platform::Key};
    use tvdash_core::config::StreamingSite;

    let (laptop, tv, mut commands) = window();
    let send = |event| bridge::apply_for_test(&laptop, &tv, event);
    let state = laptop.global::<MaterialState>();
    let site = |index| StreamingSite {
        name: format!("Site {index:02}"),
        url: format!("https://site-{index}.example"),
        hidden: index == 1,
        ..Default::default()
    };
    send(AppEvent::Sites((1..=15).map(site).collect()));
    send(AppEvent::Streaming(BTreeMap::from([("Site 15".into(), chrono::Utc::now())])));
    tv_nav::switch_tab(&laptop, Tab::Apps);
    assert_eq!(state.get_apps().row_count(), 14);
    assert_eq!(state.get_apps().row_data(0).unwrap().name, "Site 15");
    assert_eq!(state.get_focus_id(), "app:site-15");
    for _ in 0..3 {
        assert!(tv_nav::key(&laptop, &SharedString::from(Key::DownArrow)));
    }
    assert_eq!(state.get_apps_first_row(), 1);
    let focus = state.get_focus_id();
    laptop.global::<TvUi>().set_video_on(true);
    tv_nav::sync(&laptop);
    assert_eq!(state.get_focus_id(), focus);
    let index = bridge::site_index_by_id(focus.strip_prefix("app:").unwrap()).unwrap();
    while commands.try_recv().is_ok() {}
    assert!(tv_nav::key(&laptop, "\n"));
    assert!(std::iter::from_fn(|| commands.try_recv().ok()).any(|cmd| matches!(cmd, Command::OpenSite(got) if got == index)));
    state.invoke_activate("add".into());
    assert!(laptop.global::<crate::SiteEditor>().get_open());
}

#[test]
fn information_focus_follows_available_weather_and_leaf_controls() {
    use chrono::Timelike;
    use tvdash_core::models::{DayWeather, HourWeather, Weather};

    let (laptop, tv, mut commands) = window();
    let state = laptop.global::<MaterialState>();
    let info = laptop.global::<crate::InfoState>();
    tv_nav::switch_tab(&laptop, Tab::Information);
    assert_eq!(state.get_focus_id(), "retry-weather");
    while commands.try_recv().is_ok() {}
    assert!(tv_nav::key(&laptop, "\n"));
    assert!(std::iter::from_fn(|| commands.try_recv().ok()).any(|cmd| matches!(cmd, Command::CheckWeather)));

    let now = chrono::Utc::now().with_timezone(&chrono_tz::America::Chicago).naive_local();
    let hour = now.date().and_hms_opt(now.hour(), 0, 0).unwrap();
    let weather = Weather {
        temperature: 41.0, code: 3, condition: "Cloudy".into(),
        high: Some(42.0), low: Some(34.0), feels_like: None, is_day: true, wind: None, humidity: None,
        hourly: (0..12).map(|i| HourWeather {
            at: hour + chrono::TimeDelta::hours(i),
            temp: 41.0 - i as f64,
            code: 3, is_day: true, precip_pct: Some(if i == 2 { 70 } else { 0 }),
        }).collect(),
        daily: (0..5).map(|i| DayWeather {
            date: now.date() + chrono::TimeDelta::days(i),
            high: 42.0, low: 34.0, code: 3, precip_pct: Some(0),
        }).collect(),
    };
    bridge::apply_for_test(&laptop, &tv, AppEvent::Weather(Some(weather)));
    assert_eq!(state.get_weather_wide().hours.row_count(), 12);
    assert_eq!(state.get_weather_narrow().hours.row_count(), 9);
    assert_eq!(state.get_weather_narrow().hours.row_data(2).unwrap().chance, 70);
    assert_eq!(state.get_weather_days().row_count(), 5);
    assert!(state.get_focus_id().starts_with("hour:"));

    info.set_leaf_state("charging".into());
    tv_nav::go_home(&laptop);
    tv_nav::switch_tab(&laptop, Tab::Information);
    assert_eq!(state.get_focus_id(), "check-leaf");
    while commands.try_recv().is_ok() {}
    assert!(tv_nav::key(&laptop, "\n"));
    assert!(std::iter::from_fn(|| commands.try_recv().ok()).any(|cmd| matches!(cmd, Command::CheckLeaf)));

    laptop.global::<TvUi>().set_video_on(true);
    tv_nav::sync(&laptop);
    assert!(state.get_focus_id().starts_with("hour:"));
}
