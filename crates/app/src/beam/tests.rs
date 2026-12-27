use super::*;
use crate::bridge::{self, tests as fixtures};
use slint::platform::Key;
use tvdash_core::{events::{AppEvent, Command}, models::SourceKind::Plex};

fn setup(l: &LaptopWindow) -> tokio::sync::mpsc::UnboundedReceiver<Command> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    l.global::<crate::Display>().set_dashboard_ui(INFO.ui.as_str().into());
    crate::callbacks::wire(l, tx.clone());
    bridge::set_command_sender(tx);
    tv_nav::init(l, tvdash_core::Layout::Tv);
    tv_nav::set_sports_visible(l, false);
    tv_nav::go_home(l);
    rx
}

#[test]
fn empty_home_and_sports_with_shared_tab_disabled() {
    let (l, _tv) = fixtures::windows();
    let _rx = setup(&l);
    let tv = l.global::<TvUi>();
    let state = l.global::<BeamState>();
    let press = |key: Key| assert!(tv.invoke_key(key.into()));
    assert_eq!(state.get_focus_id(), "ray:2");
    press(Key::RightArrow);
    press(Key::DownArrow);
    assert_eq!(INFO.tabs[state.get_section() as usize], Tab::Sports);
    press(Key::Return);
    assert_eq!(tv.get_screen(), "sports");
    assert!(!l.global::<crate::SportsSettings>().get_tab_visible());
    press(Key::Escape);
    assert!(tv.get_bar_focused());
    press(Key::RightArrow);
    press(Key::RightArrow);
    assert_eq!(state.get_section(), 6);
    press(Key::UpArrow);
    assert_eq!(state.get_section(), 5);
    press(Key::Escape);
    press(Key::Escape);
    assert_eq!(tv.get_screen(), "home");
    assert!(!tv.get_bar_focused());
}

#[test]
fn circles_follow_media_and_play_the_selected_title() {
    let (l, t) = fixtures::windows();
    let mut rx = setup(&l);
    let tv = l.global::<TvUi>();
    let state = l.global::<BeamState>();
    let press = |key: Key| assert!(tv.invoke_key(key.into()));
    let movie = |i| fixtures::item(Plex, &format!("m{i}"), &format!("Film {i}"));
    bridge::apply_for_test(&l, &t, AppEvent::RecentlyAdded(Plex, vec![movie(7)]));
    assert!(state.get_fallback());
    assert_eq!(state.get_focus_id(), "play");
    bridge::apply_for_test(&l, &t, AppEvent::ContinueWatching(Plex, (0..6).map(movie).collect()));
    assert!(!state.get_fallback());
    press(Key::DownArrow);
    press(Key::RightArrow);
    assert_eq!(state.get_selected(), 1);
    bridge::apply_for_test(&l, &t, AppEvent::ContinueWatching(Plex, vec![movie(1), movie(0)]));
    assert_eq!(state.get_selected(), 0);
    press(Key::Return);
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|c| matches!(c, Command::Play(m) if m.id == "m1")));
    press(Key::DownArrow);
    assert!(tv.get_bar_focused());
    press(Key::UpArrow);
    assert_eq!(state.get_focus_id(), "item:0");
    press(Key::Escape);
    assert_eq!(state.get_focus_id(), "play");
    press(Key::RightArrow);
    press(Key::Return);
    assert_eq!(tv.get_screen(), "movie");
    press(Key::Escape);
    assert_eq!(tv.get_screen(), "home");
    let (x, y) = crate::ring_geom::clock_polar(960., 1150., 620., -58.6);
    state.invoke_ray(x, y, false);
    assert_eq!(state.get_focus_id(), "ray:1");
    state.invoke_ray(x, y, true);
    assert_eq!(tv.get_screen(), "collections");
}

#[test]
fn lens_hit_testing_matches_the_drawn_order() {
    let (l, _t) = fixtures::windows();
    let _rx = setup(&l);
    let state = l.global::<BeamState>();
    Beam.open_menu(&l);
    for i in 0..7 {
        let (x, y) = crate::ring_geom::clock_polar(0., 0., 145., -90. + (i as f32 + 0.5) * 180. / 7.);
        state.invoke_lens(x, y, false);
        assert_eq!(state.get_section(), i);
    }
    state.invoke_lens(0., -140., true);
    assert_eq!(l.global::<TvUi>().get_screen(), "home");
    assert!(!tv_nav::dock_focused());
}

/// Render a flat test image so the mask edges are easy to inspect without a media server.
#[test]
#[cfg(feature = "ui-beam")]
#[ignore = "writes PNGs to SNAP_DIR"]
fn beam_home_snapshots() {
    use crate::bridge::tests::{offscreen, save};
    use crate::{Dash, InfoState, Intro, IntroStage, BeamTitle};

    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, _tv) = offscreen();
    let _rx = setup(&l);
    l.global::<Intro>().set_stage(IntroStage::Done);
    let dash = l.global::<Dash>();
    dash.set_clock_hh("8".into());
    dash.set_clock_mm("42".into());
    dash.set_date_text("December 25".into());
    dash.set_weather_on(true);
    dash.set_weather_temp("41°".into());
    dash.set_weather_condition("Cloudy".into());
    l.show().unwrap();
    save(&l, &dir.join("beam-empty.png"));

    let info = l.global::<InfoState>();
    info.set_leaf_state("charging".into());
    info.set_leaf_now(0.82);
    info.set_leaf_target(0.85);
    info.set_leaf_stop_time("12:10 AM".into());
    let swatch = |rgb: [u8; 3]| slint::Image::from_rgb8(slint::SharedPixelBuffer::clone_from_slice(&rgb, 1, 1));
    let cards = [[90, 168, 139], [218, 133, 60], [188, 217, 226], [44, 60, 99]].map(|rgb| BeamTitle {
        art: swatch(rgb),
        has_art: true,
        resume: true,
        title: "Eyes of the Beholder".into(),
        subtitle: "Grimm · S3 E10 · 26 min left · ends 9:08".into(),
        page: "show".into(),
    });
    let state = l.global::<BeamState>();
    state.set_titles(ModelRc::new(VecModel::from(cards.to_vec())));
    state.set_focus_id("play".into());
    state.set_section(3);
    state.set_fallback(false);
    let opening = l.global::<crate::BeamIntro>();
    opening.set_running(true);
    for ms in [250, 800, 1250, 1400, 1500, 1600, 1750, 1950, 2350, 3200] {
        let t = ms as f32;
        opening.set_frame(intro_frame::frame(t, Some(0.), (t >= 1150.).then_some(t - 1150.)));
        save(&l, &dir.join(format!("beam-intro-{ms:04}.png")));
    }
    let last = l.window().take_snapshot().unwrap();
    opening.set_running(false);
    opening.set_frame(Default::default());
    save(&l, &dir.join("beam-home.png"));
    assert!(last.as_bytes() == l.window().take_snapshot().unwrap().as_bytes(), "opening must end on Home");
    state.set_section(5);
    state.set_focus_id("ray:5".into());
    save(&l, &dir.join("beam-sports-ray.png"));
    tv_nav::focus_dock(&l);
    state.set_focus_id("".into());
    save(&l, &dir.join("beam-lens.png"));
}

fn app_sites(names: &[&str]) -> AppEvent {
    AppEvent::Sites(names.iter().map(|name| tvdash_core::config::StreamingSite {
        name: name.to_string(),
        url: "https://example.test/".into(),
        hidden: *name == "Hidden",
        ..Default::default()
    }).collect())
}

fn opened(names: &[&str]) -> AppEvent {
    let now = chrono::Utc::now() - chrono::TimeDelta::minutes(20);
    AppEvent::Streaming(names.iter().enumerate().map(|(i, name)| {
        (name.to_string(), now - chrono::TimeDelta::days(i as i64))
    }).collect())
}

#[test]
fn apps_follow_usage_and_launch_the_configured_site() {
    use slint::Model;

    let (l, t) = fixtures::windows();
    let mut rx = setup(&l);
    let tv = l.global::<TvUi>();
    let state = l.global::<BeamState>();
    let send = |event| bridge::apply_for_test(&l, &t, event);
    send(app_sites(&["Hidden", "YouTube", "My TV", "Netflix", "Hulu"]));
    send(opened(&["Netflix", "Hidden", "YouTube"]));
    state.invoke_point("ray:0".into(), true);
    assert_eq!(tv.get_screen(), "apps");
    let apps = state.get_apps();
    let names: Vec<_> = apps.iter().map(|a| a.tile.name.to_string()).collect();
    assert_eq!(names, ["Netflix", "YouTube", "Hulu", "My TV"]);
    assert_eq!(apps.row_data(0).unwrap().last_used, "20 min ago");
    assert!(apps.row_data(3).unwrap().last_used.is_empty());
    assert!(!apps.row_data(3).unwrap().tile.has_logo);
    assert!(tv.invoke_key(Key::RightArrow.into()));
    assert_eq!(state.get_focus_id(), "app:YouTube");
    send(opened(&["YouTube", "Netflix"]));
    assert_eq!(state.get_app_index(), 0);
    assert!(tv.invoke_key(Key::Return.into()));
    state.invoke_point("app:My TV".into(), true);
    let launched: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).filter_map(|c| match c {
        Command::OpenSite(i) => Some(i),
        _ => None,
    }).collect();
    assert_eq!(launched, [1, 2]);
    send(app_sites(&["Hidden"]));
    assert!(state.get_focus_id().is_empty());
    assert!(tv.invoke_key(Key::DownArrow.into()));
    assert!(tv.get_bar_focused());
    assert!(tv.invoke_key(Key::Escape.into()));
    assert_eq!(tv.get_screen(), "home");
}

#[test]
fn apps_scroll_vertically_and_keep_the_last_partial_row_reachable() {
    let (l, t) = fixtures::windows();
    let _rx = setup(&l);
    let names = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N"];
    bridge::apply_for_test(&l, &t, app_sites(&names));
    bridge::apply_for_test(&l, &t, opened(&names));
    tv_nav::switch_tab(&l, Tab::Apps);
    let tv = l.global::<TvUi>();
    let state = l.global::<BeamState>();
    let press = |key: Key| assert!(tv.invoke_key(key.into()));
    for _ in 0..6 {
        press(Key::RightArrow);
    }
    assert_eq!(state.get_app_index(), 5);
    press(Key::DownArrow);
    assert_eq!(state.get_app_index(), 11);
    press(Key::DownArrow);
    assert_eq!((state.get_app_index(), state.get_apps_top()), (13, 1));
    press(Key::RightArrow);
    assert_eq!(state.get_focus_id(), "app:N");
    press(Key::DownArrow);
    assert!(tv.get_bar_focused());
    press(Key::UpArrow);
    assert_eq!(state.get_focus_id(), "app:N");
    tv.invoke_scroll_panorama(60.);
    assert_eq!((state.get_app_index(), state.get_apps_top()), (7, 0));
    tv.invoke_scroll_panorama(-60.);
    assert_eq!(state.get_apps_top(), 1);
    press(Key::UpArrow);
    assert_eq!((state.get_app_index(), state.get_apps_top()), (1, 0));
    press(Key::Escape);
    assert!(tv.get_bar_focused());
}

#[test]
#[cfg(feature = "ui-beam")]
#[ignore = "writes PNGs to SNAP_DIR"]
fn beam_apps_snapshots() {
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, t) = fixtures::offscreen();
    let _rx = setup(&l);
    let names = ["YouTube TV", "Netflix", "Hulu", "YouTube", "Disney+", "Prime Video",
        "Apple TV", "YouTube Music", "Tubi", "Crunchyroll", "Fandango at Home", "Google Meet",
        "Local station", "Cinema"];
    bridge::apply_for_test(&l, &t, app_sites(&names));
    bridge::apply_for_test(&l, &t, opened(&names[..13]));
    tv_nav::switch_tab(&l, Tab::Apps);
    let dash = l.global::<crate::Dash>();
    dash.set_clock_hh("8".into());
    dash.set_clock_mm("42".into());
    dash.set_weather_on(true);
    dash.set_weather_temp("41°".into());
    l.show().unwrap();
    let state = l.global::<BeamState>();
    for (id, name) in [("Netflix", "apps"), ("YouTube Music", "music"), ("Cinema", "third-row")] {
        state.invoke_point(format!("app:{id}").into(), false);
        fixtures::save(&l, &dir.join(format!("beam-{name}.png")));
    }
}

fn advisory() -> AppEvent {
    AppEvent::WeatherAlerts(vec![tvdash_core::events::NwsAlert {
        id: "sample-wind".into(), event: "Wind Advisory".into(), headline: None,
        area: "Test".into(), severity: "Moderate".into(), effective: None, expires: None,
        ends: Some(chrono::Utc::now() + chrono::TimeDelta::hours(3)),
        instruction: Some("Sample advisory details".into()), description: None, message_type: "Alert".into(),
    }])
}

#[test]
fn information_handles_changing_targets_and_opens_details() {
    use tvdash_core::events::ChargeEvent;
    let (l, t) = fixtures::windows();
    let mut rx = setup(&l);
    let checks = std::rc::Rc::new(std::cell::Cell::new(0));
    let counter = checks.clone();
    l.global::<crate::InfoState>().on_poll_leaf(move || counter.set(counter.get() + 1));
    let tv = l.global::<TvUi>();
    let state = l.global::<BeamState>();
    let press = |key: Key| assert!(tv.invoke_key(key.into()));
    let send = |event| bridge::apply_for_test(&l, &t, event);
    state.invoke_point("ray:4".into(), true);
    assert_eq!(tv.get_screen(), "info");
    assert_eq!(state.get_focus_id(), "");
    press(Key::DownArrow);
    assert!(tv.get_bar_focused());
    press(Key::UpArrow);
    send(AppEvent::Charge(ChargeEvent::Session { target_pct: 85, session: None }));
    assert_eq!(state.get_focus_id(), "info:leaf");
    press(Key::Return);
    assert_eq!(checks.get(), 1);
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|cmd| matches!(cmd, Command::Refresh)));
    send(advisory());
    press(Key::LeftArrow);
    assert_eq!(state.get_focus_id(), "info:advisory");
    press(Key::RightArrow);
    assert_eq!(state.get_focus_id(), "info:leaf");
    send(AppEvent::Charge(ChargeEvent::Off));
    assert_eq!(state.get_focus_id(), "info:advisory");
    send(AppEvent::WeatherAlerts(vec![]));
    assert_eq!(state.get_focus_id(), "");
    send(advisory());
    state.invoke_point("info:advisory".into(), true);
    let alert = l.global::<crate::WeatherAlertState>();
    assert!(alert.get_visible() && alert.get_details_mode());
    assert_eq!(alert.get_instruction(), "Sample advisory details");
}

fn forecast(l: &LaptopWindow) {
    use chrono::{NaiveDate, TimeDelta};
    use crate::bridge::info::Facts;
    use tvdash_core::{config::ClockFormat, models::{DayWeather, HourWeather, Weather}};
    let now = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap().and_hms_opt(21, 12, 0).unwrap();
    let base = now.date().and_hms_opt(21, 0, 0).unwrap();
    let w = Weather {
        temperature: 41., condition: "Cloudy".into(), code: 3, high: Some(45.), low: Some(29.),
        feels_like: Some(36.), is_day: false, wind: None, humidity: None,
        hourly: (0..13).map(|i| HourWeather {
            at: base + TimeDelta::hours(i), temp: 40. - i as f64, code: if (2..=5).contains(&i) { 61 } else { 3 },
            is_day: false, precip_pct: Some(60),
        }).collect(),
        daily: (0..6).map(|i| DayWeather {
            date: now.date() + TimeDelta::days(i), high: 44. + i as f64, low: 28. + i as f64,
            code: [0, 3, 0, 1, 63, 0][i as usize], precip_pct: None,
        }).collect(),
    };
    Beam.information(l, &Facts {
        weather: Some(&w), now, leaf_stop: None, alert_until: "", clock: ClockFormat::H12,
    });
}

#[test]
fn forecast_crosses_midnight_and_excludes_today() {
    use slint::Model;
    let (l, _t) = fixtures::windows();
    forecast(&l);
    let state = l.global::<BeamState>();
    let hours: Vec<_> = state.get_hours().iter().map(|h| h.label.to_string()).collect();
    assert_eq!(hours, ["10 PM", "Midnight", "2 AM", "4 AM", "6 AM"]);
    assert_eq!(state.get_outlook(), "Light rain from 11 PM");
    let days: Vec<_> = state.get_days().iter().map(|d| d.label.to_string()).collect();
    assert_eq!(days, ["Sat", "Sun", "Mon", "Tue", "Wed"]);
}

#[test]
#[cfg(feature = "ui-beam")]
#[ignore = "writes PNGs to SNAP_DIR"]
fn beam_info_snapshots() {
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, _t) = fixtures::offscreen();
    let _rx = setup(&l);
    let dash = l.global::<crate::Dash>();
    dash.set_clock_hh("8".into());
    dash.set_clock_mm("42".into());
    dash.set_weather_on(true);
    dash.set_weather_temp("41°".into());
    tv_nav::switch_tab(&l, Tab::Information);
    l.show().unwrap();
    forecast(&l);
    let info = l.global::<crate::InfoState>();
    info.set_has_weather(true);
    info.set_temp("41°".into());
    info.set_condition("Cloudy".into());
    info.set_feels("Feels 36°".into());
    info.set_glyph("cloud".into());
    let save = |name| fixtures::save(&l, &dir.join(format!("beam-info-{name}.png")));
    save("weather");
    info.set_has_alert(true);
    info.set_alert_event("Wind advisory".into());
    info.set_alert_until("9 PM – 6 AM".into());
    info.set_leaf_state("charging".into());
    info.set_leaf_now(0.82);
    info.set_leaf_centre("82%".into());
    info.set_leaf_target(0.85);
    info.set_leaf_stop_time("12:10 AM".into());
    tv_nav::sync(&l);
    save("charging");
    l.global::<BeamState>().invoke_point("info:advisory".into(), false);
    save("advisory");
    info.set_leaf_state("offline".into());
    info.set_leaf_last_value("82%".into());
    info.set_leaf_last_time("Dec 24 8:20 PM".into());
    info.set_has_alert(false);
    tv_nav::sync(&l);
    save("offline");
    info.set_leaf_last_value("".into());
    info.set_leaf_last_time("".into());
    info.set_leaf_state("idle".into());
    save("idle");
    info.set_leaf_centre("85%".into());
    info.set_leaf_now(0.85);
    info.set_leaf_state("done".into());
    save("done");
}

fn library_films(n: usize) -> Vec<tvdash_core::models::MediaItem> {
    (0..n).map(|i| {
        let mut film = fixtures::item(Plex, &format!("m{i}"), &format!("Film {i}"));
        film.extra.year = Some(2024 - i as u32);
        film.extra.content_rating = Some("PG-13".into());
        film
    }).collect()
}

#[test]
fn library_follows_posters_after_a_rest_and_opens_the_current_one() {
    let (l, t) = fixtures::windows();
    let mut rx = setup(&l);
    let state = l.global::<BeamState>();
    let tv = l.global::<TvUi>();
    let press = |key: Key| assert!(tv.invoke_key(key.into()));
    let wait = |ms| i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
    tv_nav::switch_tab(&l, Tab::Library);
    bridge::apply_for_test(&l, &t, AppEvent::ContinueWatching(Plex, library_films(10)));
    assert_eq!(state.get_focus_id(), "play");
    assert!(state.get_feature().subtitle.contains("PG-13"));
    press(Key::RightArrow);
    assert_eq!(state.get_focus_id(), "details");
    press(Key::RightArrow);
    press(Key::RightArrow);
    assert_eq!(state.get_focus_id(), "poster:m1");
    wait(200);
    assert_eq!(state.get_feature().title, "Film 0");
    press(Key::DownArrow);
    wait(100);
    assert_eq!(state.get_feature().title, "Film 0");
    wait(160);
    assert_eq!(state.get_feature().title, "Film 4");
    press(Key::DownArrow);
    press(Key::DownArrow);
    assert_eq!(state.get_poster_top(), 1);
    assert_eq!(state.get_focus_id(), "poster:m9");
    press(Key::Return);
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|c| matches!(c, Command::OpenMovie(k) if k == "m9")));
    press(Key::Escape);
    assert_eq!(state.get_focus_id(), "poster:m9");
    press(Key::LeftArrow);
    assert_eq!(state.get_focus_id(), "play");
    press(Key::Return);
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|c| matches!(c,
        Command::PlayRatingKey { rating_key, resume: true } if rating_key == "m9")));
}

#[test]
fn library_skips_empty_shelves_and_switches_media() {
    let (l, t) = fixtures::windows();
    let _rx = setup(&l);
    let state = l.global::<BeamState>();
    let tv = l.global::<TvUi>();
    let press = |key: Key| assert!(tv.invoke_key(key.into()));
    tv_nav::switch_tab(&l, Tab::Library);
    bridge::apply_for_test(&l, &t, AppEvent::ContinueWatching(Plex, library_films(11)));
    bridge::apply_for_test(&l, &t, AppEvent::LibraryShelves(tvdash_core::models::LibraryShelves {
        recently_released: vec![fixtures::item(Plex, "r", "Release")],
        total_count: 1900, ..Default::default()
    }));
    assert_eq!(state.get_total(), "1,900");
    assert!(Beam.wheel(&l, -60.));
    assert_eq!(state.get_poster_top(), 1);
    press(Key::LeftArrow);
    press(Key::DownArrow);
    assert_eq!(state.get_focus_id(), "shelf:0");
    press(Key::DownArrow);
    assert_eq!(state.get_focus_id(), "shelf:2");
    assert_eq!(state.get_feature().title, "Release");
    press(Key::DownArrow);
    assert_eq!(state.get_focus_id(), "shelf:3");
    press(Key::DownArrow);
    assert!(tv.get_bar_focused());
    state.invoke_point("tv".into(), true);
    assert_eq!(l.global::<crate::Library>().get_media_tab(), "tv");
    assert_eq!(state.get_focus_id(), "tv");
    press(Key::Escape);
    assert!(tv.get_bar_focused());
    press(Key::Escape);
    assert_eq!(tv.get_screen(), "home");
}

#[test]
#[cfg(feature = "ui-beam")]
#[ignore = "writes PNGs to SNAP_DIR"]
fn beam_library_snapshots() {
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, t) = fixtures::offscreen();
    let _rx = setup(&l);
    tv_nav::switch_tab(&l, Tab::Library);
    l.show().unwrap();
    fixtures::save(&l, &dir.join("beam-library-empty.png"));
    bridge::apply_for_test(&l, &t, AppEvent::ContinueWatching(Plex, library_films(11)));
    bridge::apply_for_test(&l, &t, AppEvent::LibraryShelves(tvdash_core::models::LibraryShelves {
        recently_released: library_films(2), total_count: 1900, ..Default::default()
    }));
    let state = l.global::<BeamState>();
    fixtures::save(&l, &dir.join("beam-library.png"));
    state.invoke_point("poster:m10".into(), false);
    fixtures::save(&l, &dir.join("beam-library-scroll.png"));
}

#[test]
fn library_follows_late_series_art_and_keeps_the_episode_for_playback() {
    use tvdash_core::models::{MediaKind, RgbaImage};
    let (l, t) = fixtures::windows();
    let mut rx = setup(&l);
    let state = l.global::<BeamState>();
    tv_nav::switch_tab(&l, Tab::Library);
    state.invoke_point("tv".into(), true);
    let mut ep = fixtures::item(Plex, "episode", "Episode");
    ep.kind = MediaKind::Episode;
    ep.extra.show_key = Some("show".into());
    bridge::apply_for_test(&l, &t, AppEvent::ContinueWatching(Plex, vec![ep]));
    let mut series = fixtures::item(Plex, "show", "Series");
    series.kind = MediaKind::Series;
    bridge::apply_for_test(&l, &t, AppEvent::Shows(vec![series]));
    assert_eq!(state.get_feature().title, "Series");
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|c| matches!(c, Command::PrefetchBackdrop(m) if m.id == "show")));
    bridge::apply_for_test(&l, &t, AppEvent::Backdrop {
        source: Plex, item_id: "show".into(), image: RgbaImage { width: 1, height: 1, pixels: vec![255; 4] },
    });
    assert!(state.get_feature().has_art);
    state.invoke_point("play".into(), true);
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|c| matches!(c,
        Command::PlayRatingKey { rating_key, .. } if rating_key == "episode")));
}

fn browse_request(rx: &mut tokio::sync::mpsc::UnboundedReceiver<Command>, expected: &str) -> Command {
    let cmd = std::iter::from_fn(|| rx.try_recv().ok()).find(|c| matches!(c, Command::BrowseLetter { .. })).unwrap();
    assert!(matches!(&cmd, Command::BrowseLetter { letter, .. } if letter == expected));
    cmd
}

fn browse_response(cmd: Command, n: usize) -> AppEvent {
    let Command::BrowseLetter { request_id, is_tv, letter, sort, genre } = cmd else { unreachable!() };
    let mut items = library_films(n);
    for (i, item) in items.iter_mut().enumerate() {
        item.id = format!("{letter}{i}");
        item.title = format!("{letter}Film {i}");
        item.extra.genres = vec!["Action".into(), "Crime".into()];
        if is_tv { item.kind = tvdash_core::models::MediaKind::Series; }
    }
    items.reverse();
    let letter_counts = if letter.is_empty() {
        vec![("A".into(), 7), ("D".into(), 16), ("Z".into(), 1)]
    } else {
        vec![]
    };
    AppEvent::BrowseItems { request_id, is_tv, letter, sort, genre, items, total: 24, letter_counts }
}

#[test]
fn browse_prefetches_and_tracks_rows_in_both_directions() {
    use slint::Model;
    let (l, t) = fixtures::windows();
    let mut rx = setup(&l);
    tv_nav::switch_tab(&l, Tab::Library);
    let state = l.global::<BeamState>();
    let tv = l.global::<TvUi>();
    let press = |k: Key| assert!(tv.invoke_key(k.into()));
    let wait = |ms| i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
    let show = |cmd, n| bridge::apply_for_test(&l, &t, browse_response(cmd, n));
    let selected = || state.get_browse_cards().row_data(state.get_browse_index() as usize).unwrap().key.to_string();
    state.invoke_point("shelf:3".into(), true);
    show(browse_request(&mut rx, ""), 10);
    assert_eq!(selected(), "0");
    assert_eq!(state.get_browse_range(), "1–10 of 24 movies");
    press(Key::DownArrow);
    press(Key::DownArrow);
    assert_eq!(state.get_focus_id(), "fan");
    assert_eq!(state.get_letter(), 0);
    press(Key::RightArrow);
    assert_eq!(state.get_letter(), 2);
    wait(200);
    assert_eq!(selected(), "5");
    wait(60);
    let a = browse_request(&mut rx, "A");
    let d = browse_request(&mut rx, "D");
    // A later page arrives first. It cannot replace the current letter.
    show(d, 16);
    assert_eq!(state.get_letter(), 2);
    assert!(state.get_browse_loading());
    show(a, 7);
    press(Key::UpArrow);
    assert_eq!(selected(), "A0");
    press(Key::DownArrow);
    assert_eq!(selected(), "A5");
    press(Key::DownArrow);
    assert_eq!(selected(), "D0");
    assert_eq!(state.get_letter(), 5);
    assert_eq!(state.get_browse_range(), "1–5 of 16 movies");
    press(Key::UpArrow);
    assert_eq!(selected(), "A5");
    assert_eq!(state.get_letter(), 2);
    assert!(Beam.wheel(&l, -50.));
    assert_eq!(selected(), "D0");
    press(Key::LeftArrow);
    assert_eq!(state.get_focus_id(), "fan");
    press(Key::LeftArrow);
    assert_eq!(state.get_letter(), 2);
    press(Key::RightArrow);
    assert_eq!(state.get_letter(), 5);
    press(Key::Return);
    press(Key::RightArrow);
    press(Key::Return);
    assert_eq!(tv.get_screen(), "movie");
    press(Key::Escape);
    assert_eq!(selected(), "D1");
    assert!(tv.invoke_key("z".into()));
    show(browse_request(&mut rx, "Z"), 1);
    assert_eq!(selected(), "Z0");
    press(Key::DownArrow);
    assert!(tv.get_bar_focused());
    press(Key::UpArrow);
    press(Key::Escape);
    assert!(!state.get_browsing());
    assert_eq!(state.get_focus_id(), "shelf:3");
    press(Key::Return);
    let _new_visit = browse_request(&mut rx, "");
    assert_eq!(state.get_letter(), 0);
    assert!(state.get_browse_loading());
}

#[test]
fn browse_ignores_previous_media_and_visits() {
    let (l, t) = fixtures::windows();
    let mut rx = setup(&l);
    tv_nav::switch_tab(&l, Tab::Library);
    let state = l.global::<BeamState>();
    state.invoke_point("shelf:3".into(), true);
    let old = browse_request(&mut rx, "");
    state.invoke_point("tv".into(), true);
    let shows = browse_request(&mut rx, "");
    bridge::apply_for_test(&l, &t, browse_response(old, 10));
    assert!(state.get_browse_loading());
    bridge::apply_for_test(&l, &t, browse_response(shows, 3));
    assert_eq!(state.get_browse_range(), "1–3 of 24 shows");
    state.invoke_point("card:2".into(), true);
    assert_eq!(l.global::<TvUi>().get_screen(), "show");
    assert!(l.global::<TvUi>().invoke_key(Key::Escape.into()));
    state.invoke_point("letter:5".into(), true);
    let stale = browse_request(&mut rx, "D");
    state.invoke_point("back".into(), true);
    assert_eq!(state.get_focus_id(), "shelf:3");
    state.invoke_point("shelf:3".into(), true);
    bridge::apply_for_test(&l, &t, browse_response(stale, 16));
    assert!(state.get_browse_loading());
    tv_nav::go_home(&l);
    assert!(!state.get_browsing());
}

#[test]
#[cfg(feature = "ui-beam")]
#[ignore = "writes PNGs to SNAP_DIR"]
fn beam_browse_snapshots() {
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, t) = fixtures::offscreen();
    let mut rx = setup(&l);
    tv_nav::switch_tab(&l, Tab::Library);
    let state = l.global::<BeamState>();
    let show = |cmd, n| bridge::apply_for_test(&l, &t, browse_response(cmd, n));
    state.invoke_point("shelf:3".into(), true);
    show(browse_request(&mut rx, ""), 10);
    l.show().unwrap();
    fixtures::save(&l, &dir.join("beam-browse-all.png"));
    state.invoke_point("letter:5".into(), true);
    show(browse_request(&mut rx, "D"), 16);
    fixtures::save(&l, &dir.join("beam-browse-fan.png"));
    state.invoke_point("card:2".into(), false);
    fixtures::save(&l, &dir.join("beam-browse-grid.png"));
    tv_nav::focus_menu(&l);
    fixtures::save(&l, &dir.join("beam-browse-lens.png"));
}

fn movie_detail() -> tvdash_core::events::MovieDetail {
    use tvdash_core::events::{MovieDetail, Person};
    MovieDetail {
        item: fixtures::item(Plex, "m0", "The Last Crossing"),
        summary: "When the last ferry of the season leaves without them, two strangers set out on foot across a frozen lake. A distant signal changes their plans.".into(),
        year: Some(2024), content_rating: Some("PG-13".into()), audience_rating: None,
        genres: vec!["Adventure".into(), "Drama".into()], duration_ms: 7_200_000,
        view_offset_ms: 3_600_000, view_count: 0, last_viewed_at: None,
        resolution: None, hdr: None, audio: None,
        crew: vec![Person { name: "Alex Rivera".into(), role: "Director".into(), thumb: None }],
        cast: (1..8).map(|i| Person { name: format!("Performer {i}"), role: format!("Role {i}"), thumb: None }).collect(),
        collections: vec![], art: None, thumb: None, primary_extra_key: None,
    }
}

fn movie_extras() -> AppEvent {
    use tvdash_core::events::{ExtraItem, ExtraKind};
    AppEvent::MovieExtras {
        movie_key: "m0".into(),
        extras: (0..6).map(|i| ExtraItem {
            item: fixtures::item(Plex, &format!("x{i}"), &format!("On location, part {}", i+1)),
            kind: if i == 0 { ExtraKind::Trailer } else { ExtraKind::BehindTheScenes },
            duration_ms: Some(120_000),
        }).collect(),
    }
}

fn movie_collection() -> AppEvent {
    AppEvent::MovieCollection {
        movie_key: "m0".into(),
        link: Some(tvdash_core::events::CollectionLink {
            key: "c1".into(), title: "Crossings".into(), position: 1, total: 2, watched: 0,
            next_unwatched: None, poster: None, first: vec![],
        }),
    }
}

#[test]
fn movie_keeps_actions_and_scrolls_cast_and_extras() {
    use slint::Model;
    let (l, t) = fixtures::windows();
    let mut rx = setup(&l);
    let tv = l.global::<TvUi>();
    let state = l.global::<BeamState>();
    let press = |k: Key| assert!(tv.invoke_key(k.into()));
    let mut commands = || std::iter::from_fn(|| rx.try_recv().ok()).collect::<Vec<_>>();
    tv_nav::switch_tab(&l, Tab::Library);
    bridge::apply_for_test(&l, &t, AppEvent::ContinueWatching(Plex, library_films(3)));
    state.invoke_point("details".into(), true);
    assert!(state.get_movie_expand());
    bridge::apply_for_test(&l, &t, AppEvent::MovieDetail(Box::new(movie_detail())));
    assert_eq!(state.get_focus_id(), "play");
    press(Key::Return);
    assert!(commands().iter().any(|c| matches!(c, Command::Play(m) if m.resume_ms == Some(3_600_000))));
    press(Key::DownArrow);
    assert_eq!(state.get_focus_id(), "start");
    press(Key::Return);
    assert!(commands().iter().any(|c| matches!(c, Command::Play(m) if m.resume_ms.is_none())));
    press(Key::RightArrow);
    assert_eq!(state.get_focus_id(), "cast");
    bridge::apply_for_test(&l, &t, movie_extras());
    bridge::apply_for_test(&l, &t, movie_collection());
    assert_eq!(state.get_movie_actions().row_count(), 5);
    assert_eq!(state.get_movie_index(), 2);
    assert_eq!(state.get_focus_id(), "cast");
    press(Key::Return);
    assert_eq!(state.get_detail_count(), 8);
    for _ in 0..7 { press(Key::DownArrow); }
    assert_eq!(state.get_detail_first(), 3);
    assert_eq!(state.get_detail_rows().row_data(4).unwrap().subtitle, "Director");
    press(Key::DownArrow);
    assert!(tv.get_bar_focused());
    press(Key::UpArrow);
    press(Key::Escape);
    assert_eq!(state.get_focus_id(), "cast");
    press(Key::LeftArrow);
    press(Key::Return);
    assert!(commands().iter().any(|c| matches!(c, Command::PlayExtra(k) if k == "x0")));
    state.invoke_point("extras".into(), true);
    assert!(Beam.wheel(&l, -50.));
    press(Key::Return);
    assert!(commands().iter().any(|c| matches!(c, Command::PlayExtra(k) if k == "x1")));
    state.invoke_point("close".into(), true);
    assert_eq!(state.get_focus_id(), "extras");
    press(Key::LeftArrow);
    press(Key::Return);
    assert_eq!(tv.get_screen(), "collection");
    assert!(commands().iter().any(|c| matches!(c, Command::OpenCollection(k) if k == "c1")));
    press(Key::Escape);
    assert_eq!(state.get_focus_id(), "collection");
    press(Key::Escape);
    assert_eq!(tv.get_screen(), "library");
    assert_eq!(state.get_focus_id(), "details");
}

#[test]
fn movie_without_secondary_actions_reaches_the_lens() {
    use slint::Model;
    let (l, t) = fixtures::windows();
    let _rx = setup(&l);
    let tv = l.global::<TvUi>();
    let state = l.global::<BeamState>();
    l.global::<crate::Library>().invoke_open_movie("m0".into());
    let mut detail = movie_detail();
    detail.view_offset_ms = 0;
    detail.item.resume_ms = None;
    detail.cast.clear();
    detail.crew.clear();
    bridge::apply_for_test(&l, &t, AppEvent::MovieDetail(Box::new(detail)));
    assert_eq!(state.get_movie_actions().row_count(), 0);
    assert!(tv.invoke_key(Key::DownArrow.into()));
    assert!(tv.get_bar_focused());
    assert!(tv.invoke_key(Key::UpArrow.into()));
    assert_eq!(state.get_focus_id(), "play");
    state.invoke_point("back".into(), true);
    assert_eq!(tv.get_screen(), "home");
}

#[test]
#[cfg(feature = "ui-beam")]
#[ignore = "writes PNGs to SNAP_DIR"]
fn beam_movie_snapshots() {
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, t) = fixtures::offscreen();
    let _rx = setup(&l);
    tv_nav::switch_tab(&l, Tab::Library);
    let state = l.global::<BeamState>();
    bridge::apply_for_test(&l, &t, AppEvent::ContinueWatching(Plex, library_films(3)));
    bridge::apply_for_test(&l, &t, AppEvent::Backdrop {
        source: Plex, item_id: "m0".into(),
        image: tvdash_core::models::RgbaImage { width: 1, height: 1, pixels: vec![212, 132, 60, 255] },
    });
    l.show().unwrap();
    state.invoke_point("details".into(), true);
    bridge::apply_for_test(&l, &t, AppEvent::MovieDetail(Box::new(movie_detail())));
    bridge::apply_for_test(&l, &t, movie_extras());
    bridge::apply_for_test(&l, &t, movie_collection());
    // Draw the start of the transition before advancing the offscreen clock.
    let _ = l.window().take_snapshot().unwrap();
    for _ in 0..4 {
        std::thread::sleep(std::time::Duration::from_millis(110));
        slint::platform::update_timers_and_animations();
    }
    fixtures::save(&l, &dir.join("beam-movie.png"));
    state.invoke_point("cast".into(), false);
    fixtures::save(&l, &dir.join("beam-movie-fan.png"));
    state.invoke_point("cast".into(), true);
    fixtures::save(&l, &dir.join("beam-movie-people.png"));
    state.invoke_point("close".into(), true);
    state.invoke_point("extras".into(), true);
    fixtures::save(&l, &dir.join("beam-movie-extras.png"));
    tv_nav::focus_menu(&l);
    fixtures::save(&l, &dir.join("beam-movie-lens.png"));
}

fn show_episodes(season: u32) -> Vec<tvdash_core::models::EpisodeInfo> {
    (1..=19).map(|i| tvdash_core::models::EpisodeInfo {
        rating_key: format!("s{season}e{i}"), index: i, season_index: season,
        title: format!("Chapter {i}"), summary: None, duration_ms: Some(43 * 60_000),
        view_offset_ms: (season == 3 && i == 10).then_some(17 * 60_000),
        view_count: u32::from(i < 10), thumb: None, originally_available_at: None,
    }).collect()
}

fn show_detail(n: u32) -> tvdash_core::models::ShowDetail {
    use tvdash_core::models::{MediaKind, SeasonInfo, ShowDetail};
    let mut item = fixtures::item(Plex, "series", "Northwind");
    item.kind = MediaKind::Series;
    item.extra.year = Some(2011);
    item.extra.content_rating = Some("TV-14".into());
    item.extra.genres = vec!["Fantasy".into()];
    let seasons = (1..=n).map(|i| SeasonInfo {
        rating_key: format!("s{i}"), index: i, title: format!("Season {i}"),
        leaf_count: 19, viewed_leaf_count: if i < 3 { 19 } else { 0 },
        thumb: None, summary: None, year: Some(2010+i),
    }).collect();
    ShowDetail { item, seasons, up_next_season_key: Some("s3".into()), up_next_episode: Some(show_episodes(3)[9].clone()) }
}

fn load_show(l: &LaptopWindow, t: &crate::TvWindow, n: u32) {
    let send = |event| bridge::apply_for_test(l, t, event);
    send(AppEvent::ShowDetail(Ok(show_detail(n))));
    send(AppEvent::SeasonEpisodes { season_key: "s3".into(), result: Ok(show_episodes(3)) });
    send(AppEvent::ShowPeople { show_key: "series".into(), people: movie_detail().cast });
    let AppEvent::MovieExtras { extras, .. } = movie_extras() else { unreachable!() };
    send(AppEvent::ShowExtras { show_key: "series".into(), extras });
}

#[test]
fn show_grid_seasons_and_playback() {
    use slint::Model;
    let (l, t) = fixtures::windows();
    let mut rx = setup(&l);
    let tv = l.global::<TvUi>();
    let state = l.global::<BeamState>();
    let press = |k: Key| assert!(tv.invoke_key(k.into()));
    let wait = |ms| i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
    let mut commands = || std::iter::from_fn(|| rx.try_recv().ok()).collect::<Vec<_>>();
    l.global::<crate::Library>().invoke_open_show("series".into());
    load_show(&l, &t, 6);
    assert_eq!(state.get_focus_id(), "play");
    assert_eq!(state.get_show_meta(), "2011 – 2016 · TV-14 · Fantasy");
    assert!(state.get_next_time().starts_with("26 min left"));
    assert_eq!(state.get_seasons().row_count(), 6);
    assert_eq!(state.get_season_index(), 2);
    assert!(commands().iter().any(|c| matches!(c, Command::LoadShowPeople(id) if id == "series")));
    press(Key::RightArrow);
    assert_eq!(state.get_focus_id(), "episode:s3e10");
    press(Key::Return);
    assert!(commands().iter().any(|c| matches!(c, Command::PlayRatingKey { rating_key, resume: true } if rating_key == "s3e10")));
    press(Key::LeftArrow);
    press(Key::LeftArrow);
    assert_eq!(state.get_focus_id(), "play");
    press(Key::RightArrow);
    assert_eq!(state.get_focus_id(), "episode:s3e10");
    press(Key::LeftArrow);
    press(Key::LeftArrow);
    for _ in 0..4 { press(Key::DownArrow); }
    assert_eq!(state.get_focus_id(), "seasons");
    press(Key::RightArrow);
    wait(170);
    press(Key::RightArrow);
    wait(120);
    assert_eq!(state.get_season_index(), 4);
    assert!(!commands().iter().any(|c| matches!(c, Command::LoadSeasonEpisodes(_))));
    wait(140);
    assert!(commands().iter().any(|c| matches!(c, Command::LoadSeasonEpisodes(k) if k == "s5")));
    press(Key::UpArrow);
    let arrive = |n| bridge::apply_for_test(&l, &t, AppEvent::SeasonEpisodes {
        season_key: format!("s{n}"), result: Ok(show_episodes(n)),
    });
    arrive(4);
    assert_eq!(state.get_episode_count(), 0);
    arrive(5);
    assert_eq!(state.get_focus_id(), "episode:s5e1");
    press(Key::Return);
    assert!(commands().iter().any(|c| matches!(c, Command::PlayRatingKey { rating_key, resume: false } if rating_key == "s5e1")));
    press(Key::LeftArrow);
    press(Key::Return);
    assert!(commands().iter().any(|c| matches!(c, Command::PlayRatingKey { rating_key, resume: true } if rating_key == "s3e10")));
    assert!(Beam.wheel(&l, -60.));
    assert_eq!(state.get_episode_first(), 4);
    for _ in 0..4 { press(Key::DownArrow); }
    assert_eq!(state.get_focus_id(), "seasons");
    press(Key::DownArrow);
    assert!(tv.get_bar_focused());
    press(Key::UpArrow);
    state.invoke_point("cast".into(), true);
    assert_eq!(state.get_detail_count(), 7);
    press(Key::Escape);
    assert_eq!(state.get_focus_id(), "cast");
    state.invoke_point("extras".into(), true);
    press(Key::DownArrow);
    press(Key::Return);
    assert!(commands().iter().any(|c| matches!(c, Command::PlayExtra(k) if k == "x1")));
    press(Key::Escape);
    state.invoke_point("trailer".into(), true);
    assert!(commands().iter().any(|c| matches!(c, Command::PlayExtra(k) if k == "x0")));
    press(Key::Escape);
    assert_eq!(tv.get_screen(), "home");
}

#[test]
fn show_without_on_deck_plays_first_and_puts_specials_last() {
    use slint::Model;
    let (l, t) = fixtures::windows();
    let mut rx = setup(&l);
    l.global::<crate::Library>().invoke_open_show("series".into());
    let mut detail = show_detail(4);
    detail.up_next_episode = None;
    detail.seasons[0].index = 0;
    bridge::apply_for_test(&l, &t, AppEvent::ShowDetail(Ok(detail)));
    let state = l.global::<BeamState>();
    assert_eq!(state.get_seasons().row_data(3).unwrap().label, "Sp");
    state.invoke_point("play".into(), true);
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|c| matches!(c, Command::PlayFirstEpisode(k) if k == "series")));
    bridge::apply_for_test(&l, &t, AppEvent::SeasonEpisodes { season_key: "s3".into(), result: Err("offline".into()) });
    assert!(!state.get_episode_message().is_empty());
    state.invoke_point("back".into(), true);
    assert_eq!(l.global::<TvUi>().get_screen(), "home");
}

#[test]
#[cfg(feature = "ui-beam")]
#[ignore = "writes PNGs to SNAP_DIR"]
fn beam_show_snapshots() {
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, t) = fixtures::offscreen();
    let _rx = setup(&l);
    tv_nav::switch_tab(&l, Tab::Library);
    l.global::<crate::Library>().invoke_open_show("series".into());
    l.show().unwrap();
    let state = l.global::<BeamState>();
    for n in [6, 16, 60] {
        load_show(&l, &t, n);
        if n > 6 { state.invoke_point("season:s3".into(), true); }
        fixtures::save(&l, &dir.join(format!("beam-show-{n}.png")));
    }
    state.invoke_point("episode:s3e10".into(), false);
    fixtures::save(&l, &dir.join("beam-show-grid.png"));
    l.global::<crate::ShowPageState>().set_title("Northwind and the Lighthouse at the Edge of the World".into());
    tv_nav::focus_menu(&l);
    fixtures::save(&l, &dir.join("beam-show-lens.png"));
}

#[test]
#[cfg(feature = "ui-beam")]
#[ignore = "writes PNGs to SNAP_DIR"]
fn beam_media_tab_snapshots() {
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, _t) = fixtures::offscreen();
    let _rx = setup(&l);
    tv_nav::switch_tab(&l, Tab::Library);
    l.show().unwrap();
    let state = l.global::<BeamState>();
    for page in ["library", "browse"] {
        if page == "browse" { state.invoke_point("shelf:3".into(), true); }
        for (selected, focused) in [("movies", "tv"), ("tv", "movies")] {
            state.invoke_point(selected.into(), true);
            state.invoke_point(focused.into(), false);
            assert_eq!(l.global::<crate::Library>().get_media_tab(), selected);
            assert_eq!(state.get_focus_id(), focused);
            fixtures::save(&l, &dir.join(format!("beam-tabs-{page}-{focused}.png")));
        }
    }
}

fn collection(key: &str, title: &str) -> tvdash_core::models::CollectionInfo {
    tvdash_core::models::CollectionInfo {
        rating_key: key.into(), title: title.into(), child_count: 9, watched_count: 0,
        smart: false, thumb: None, summary: None, min_year: None, max_year: None, total_duration_ms: 0,
    }
}

fn collection_reply(key: &str) -> AppEvent {
    AppEvent::CollectionDetail(Ok(tvdash_core::models::CollectionDetail {
        collection: collection(key, key), items: library_films(9),
        watched_keys: vec!["m8".into()], up_next_key: Some("m0".into()),
    }))
}

#[test]
fn collections_wrap_wait_for_rest_and_play_only_the_selected_preview() {
    use slint::Model;
    let (l, t) = fixtures::windows();
    let mut rx = setup(&l);
    let mut commands = || std::iter::from_fn(|| rx.try_recv().ok()).collect::<Vec<_>>();
    let state = l.global::<BeamState>();
    let tv = l.global::<TvUi>();
    let press = |key: Key| assert!(tv.invoke_key(key.into()));
    let wait = |ms| i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
    tv_nav::switch_tab(&l, Tab::Collections);
    assert!(state.get_slide().key.is_empty());
    bridge::apply_for_test(&l, &t, AppEvent::LibraryShelves(tvdash_core::models::LibraryShelves {
        collections: vec![collection("b", "The Beta"), collection("z", "Zulu"), collection("a", "Alpha")],
        ..Default::default()
    }));
    assert_eq!(state.get_slide().key, "a");
    assert_eq!(state.get_previous_slide().key, "z");
    assert_eq!(state.get_following_slide().key, "b");
    press(Key::UpArrow);
    assert_eq!(state.get_slide().key, "z");
    wait(200);
    press(Key::DownArrow);
    wait(200);
    assert!(!commands().iter().any(|c| matches!(c, Command::OpenCollection(_))));
    wait(60);
    let requests = commands();
    assert!(requests.iter().any(|c| matches!(c, Command::OpenCollection(k) if k == "a")));
    assert!(requests.iter().any(|c| matches!(c, Command::PrefetchCollectionArt(k) if k == "a")));
    assert!(tv.invoke_key("B".into()));
    assert_eq!(state.get_slide().key, "b");
    press(Key::Return);
    bridge::apply_for_test(&l, &t, collection_reply("a"));
    assert_eq!(state.get_slide_movies().row_count(), 0);
    assert!(!commands().iter().any(|c| matches!(c, Command::PlayRatingKey { .. })));
    bridge::apply_for_test(&l, &t, collection_reply("b"));
    assert_eq!(state.get_slide().meta, "9 movies · 2016 – 2024 · 1 watched");
    assert_eq!(state.get_slide_movies().row_count(), 7);
    assert_eq!(state.get_slide_movies().row_data(6).unwrap().key, "m0");
    assert!(commands().iter().any(|c| matches!(c, Command::PlayRatingKey { rating_key, resume: true } if rating_key == "m0")));
    press(Key::RightArrow);
    assert_eq!(state.get_focus_id(), "open");
    press(Key::RightArrow);
    assert_eq!(state.get_slide().key, "z");
    tv.invoke_scroll_panorama(80.);
    assert_eq!(state.get_slide().key, "b");
    press(Key::Return);
    assert_eq!(tv.get_screen(), "collection");
    press(Key::Escape);
    assert_eq!(state.get_slide().key, "b");
    press(Key::Escape);
    assert!(tv.get_bar_focused());
}

#[test]
#[cfg(feature = "ui-beam")]
#[ignore = "writes PNGs to SNAP_DIR"]
fn beam_collections_snapshots() {
    use slint::Model;
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, t) = fixtures::offscreen();
    let _rx = setup(&l);
    tv_nav::switch_tab(&l, Tab::Collections);
    l.show().unwrap();
    let mut collections = vec![collection("a", "Alien"), collection("b", "Austin Powers"), collection("z", "Toy Story")];
    collections.extend((0..65).map(|i| collection(&format!("c{i}"), &format!("Collection {i}"))));
    bridge::apply_for_test(&l, &t, AppEvent::LibraryShelves(tvdash_core::models::LibraryShelves {
        collections, ..Default::default()
    }));
    let image = |r, g, b| tvdash_core::models::RgbaImage { width: 1, height: 1, pixels: vec![r,g,b,255] };
    for i in 0..65 {
        bridge::apply_for_test(&l, &t, AppEvent::Poster {
            source: Plex, item_id: format!("c{i}"), image: image((i * 47) as u8, 88, (i * 107) as u8),
        });
    }
    assert_eq!(l.global::<BeamState>().get_tray().row_count(), 60);
    bridge::apply_for_test(&l, &t, collection_reply("a"));
    bridge::apply_for_test(&l, &t, AppEvent::Backdrop { source: Plex, item_id: "a".into(), image: image(22, 58, 74) });
    fixtures::save(&l, &dir.join("beam-collections.png"));
}

fn one_collection(years: &[u32], next: usize) -> AppEvent {
    let mut items = library_films(years.len());
    for (i, t) in items.iter_mut().enumerate() {
        t.extra.year = Some(years[i]);
        t.resume_ms = None;
        if i == next { t.title = "The Man with the Golden Gun".into(); }
    }
    AppEvent::CollectionDetail(Ok(tvdash_core::models::CollectionDetail {
        collection: collection("films", "Science fiction"), items,
        watched_keys: vec!["m0".into(), "m1".into()], up_next_key: Some(format!("m{next}")),
    }))
}

#[test]
fn collection_pages_stay_within_the_step_and_return_to_the_movie() {
    use slint::Model;
    let (l, t) = fixtures::windows();
    let mut rx = setup(&l);
    let state = l.global::<BeamState>();
    let tv = l.global::<TvUi>();
    let press = |k: Key| assert!(tv.invoke_key(k.into()));
    let step = || state.get_steps().iter().find(|s| s.offset == 0).unwrap().label;
    tv_nav::switch_tab(&l, Tab::Collections);
    l.global::<crate::Library>().invoke_open_collection("films".into());
    bridge::apply_for_test(&l, &t, one_collection(&[1979, 1982, 1982, 1982, 1982, 1982, 1982, 1982, 1982, 1990], 3));
    assert_eq!(step(), "1982");
    assert_eq!(state.get_step_note(), "1–6 of 8 ▾");
    assert_eq!(state.get_focus_id(), "film:2");
    assert_eq!(state.get_film_meta(), "1982 · 2 h · PG-13 · next to watch");
    assert!(state.get_films().row_data(0).unwrap().watched);
    for _ in 0..6 { press(Key::RightArrow); }
    assert_eq!(state.get_focus_id(), "film:5");
    press(Key::DownArrow);
    assert_eq!(state.get_step_note(), "7–8 of 8");
    assert_eq!(state.get_films().row_count(), 2);
    press(Key::LeftArrow);
    assert_eq!(state.get_focus_id(), "film:0");
    tv.invoke_scroll_panorama(-80.);
    assert_eq!(step(), "1990");
    press(Key::DownArrow);
    assert!(tv.get_bar_focused());
    press(Key::UpArrow);
    assert!(!tv.get_bar_focused());
    press(Key::UpArrow);
    assert_eq!(state.get_step_note(), "7–8 of 8");
    press(Key::UpArrow);
    assert_eq!(state.get_step_note(), "1–6 of 8 ▾");
    state.invoke_point("step:-1".into(), true);
    assert_eq!(step(), "1979");
    press(Key::UpArrow);
    assert_eq!(state.get_focus_id(), "order");
    press(Key::Return);
    assert_eq!(step(), "1–6");
    press(Key::Return);
    assert_eq!(state.get_collection_order(), "collection");
    press(Key::DownArrow);
    press(Key::Return);
    assert!(state.get_hide_watched());
    assert_eq!(state.get_films().row_data(0).unwrap().card.key, "m2");
    press(Key::DownArrow);
    press(Key::Return);
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|c| matches!(c, Command::OpenMovie(k) if k == "m3")));
    press(Key::Escape);
    assert_eq!(tv.get_screen(), "collection");
    assert_eq!(state.get_focus_id(), "film:1");
    assert!(state.get_hide_watched());
}

#[test]
fn collection_opens_from_movie_in_decade_then_handles_small_and_empty_lists() {
    use slint::Model;
    let (l, t) = fixtures::windows();
    let _rx = setup(&l);
    let state = l.global::<BeamState>();
    bridge::float_collections::asked("films");
    tv_nav::open_collection_from_movie(&l, "m5".into());
    bridge::apply_for_test(&l, &t, one_collection(&[1960,1961,1962,1971,1974,1975,2002], 1));
    assert_eq!(state.get_steps().row_data(1).unwrap().label, "70s");
    assert_eq!(state.get_steps().row_data(2).unwrap().label, "00s");
    assert_eq!(state.get_focus_id(), "film:2");
    bridge::apply_for_test(&l, &t, one_collection(&[1960, 1971], 1));
    assert_eq!(state.get_steps().row_count(), 1);
    assert_eq!(state.get_steps().row_data(0).unwrap().label, "2");
    state.invoke_point("hide".into(), true);
    assert_eq!(state.get_films().row_count(), 0);
    assert_eq!(state.get_focus_id(), "hide");
    state.invoke_point("hide".into(), true);
    assert_eq!(state.get_films().row_count(), 2);
}

#[test]
#[cfg(feature = "ui-beam")]
#[ignore = "writes PNGs to SNAP_DIR"]
fn beam_collection_snapshots() {
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, t) = fixtures::offscreen();
    let _rx = setup(&l);
    tv_nav::switch_tab(&l, Tab::Collections);
    l.global::<crate::Library>().invoke_open_collection("films".into());
    l.show().unwrap();
    for i in 0..14 {
        bridge::apply_for_test(&l, &t, AppEvent::Poster {
            source: Plex, item_id: format!("m{i}"),
            image: tvdash_core::models::RgbaImage { width: 1, height: 1, pixels: vec![(i * 67) as u8, 98, (i * 113) as u8, 255] },
        });
    }
    bridge::apply_for_test(&l, &t, one_collection(&[1979,1980,1981,1982,1982,1982,1982,1982,1982,1982,1982,1983,1984,1985], 3));
    fixtures::save(&l, &dir.join("beam-years.png"));
    bridge::apply_for_test(&l, &t, one_collection(&[1960,1961,1970,1971,1972,1973,1974,1980,1990,2000], 3));
    fixtures::save(&l, &dir.join("beam-decades.png"));
}

fn sports_data(l: &LaptopWindow) {
    use crate::{Scoreboard, ScoreCard, ScoreSide, ScoreEmphasis, ScoreTone, Sports, SportsGameRow};
    let sb = l.global::<Scoreboard>();
    sb.set_choices(ModelRc::new(VecModel::from(vec![crate::ScoreboardChoiceData::default()])));
    sb.set_day_label("Friday, December 25, 2026".into());
    sb.set_prev_day("2026-12-24".into());
    sb.set_next_day("2026-12-26".into());
    let teams = [
        ("NFL", "Broncos", "Chiefs"), ("NBA", "Knicks", "Celtics"), ("NCAAB", "Kansas", "Baylor"),
        ("NBA", "Lakers", "Warriors"), ("NHL", "Blues", "Stars"), ("NBA", "Suns", "Nuggets"),
        ("NCAAF", "Tigers", "Bulldogs"), ("NBA", "Heat", "Magic"), ("NHL", "Wild", "Jets"),
        ("EPL", "Everton", "Leeds"), ("NFL", "Bears", "Packers"),
    ];
    let game = |i: usize| {
        let (league, away, home) = teams[i];
        let side = |name: &str, lead: bool| ScoreSide {
            full: name.into(), short: name.into(), initials: name[..3].to_uppercase().into(),
            total: if (3..7).contains(&i) { "" } else if lead { "41" } else { "38" }.into(),
            emphasis: if lead { ScoreEmphasis::Lead } else { ScoreEmphasis::Trail },
            team_color: if lead { slint::Color::from_rgb_u8(14, 72, 150) } else { slint::Color::from_rgb_u8(12, 100, 68) },
            ..Default::default()
        };
        ScoreCard {
            event_id: format!("g{i}").into(), league: league.into(), away: side(away, true), home: side(home, false),
            game_url: format!("https://example.org/game/{i}").into(),
            status: if i < 3 { "Q3 4:12" } else if i < 7 { "9:00 PM" } else { "Final" }.into(),
            tone: if i < 3 { ScoreTone::Live } else if i < 7 { ScoreTone::Upcoming } else { ScoreTone::Final },
            ..Default::default()
        }
    };
    sb.set_live_cards(ModelRc::new(VecModel::from((0..3).map(game).collect::<Vec<_>>())));
    sb.set_upcoming_cards(ModelRc::new(VecModel::from((3..7).map(game).collect::<Vec<_>>())));
    sb.set_final_cards(ModelRc::new(VecModel::from((7..11).map(game).collect::<Vec<_>>())));
    let sp = l.global::<Sports>();
    sp.set_choices(ModelRc::new(VecModel::from(vec![crate::SportsChoiceData::default()])));
    let mut games = vec![];
    for (day, count) in [("Saturday, December 26, 2026", 14), ("Sunday, December 27, 2026", 5), ("Monday, December 28, 2026", 2)] {
        for i in 0..count {
            let (league, away, home) = teams[i % teams.len()];
            games.push(SportsGameRow {
                day: day.into(), league: league.into(), matchup: format!("{away} vs {home}").into(),
                time: "11:00 A.M. CT".into(), location: "Chicago".into(), place: "ESPN".into(),
                url: format!("https://example.org/event/{i}").into(),
            });
        }
    }
    sp.set_games(ModelRc::new(VecModel::from(games)));
    l.global::<TvUi>().set_sports_tab("scoreboard".into());
    tv_nav::switch_tab(l, Tab::Sports);
}

#[test]
fn sports_filter_waits_and_follows_the_switch() {
    use slint::Model;
    let (l, _) = fixtures::windows();
    let mut rx = setup(&l);
    sports_data(&l);
    let state = l.global::<BeamState>();
    let tv = l.global::<TvUi>();
    let press = |k: Key| assert!(tv.invoke_key(k.into()));
    let wait = |ms| i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
    assert_eq!(state.get_focus_id(), "game:0");
    assert_eq!(state.get_scores().row_count(), 9);
    assert_eq!(state.get_sports_title(), "3 live");
    assert_eq!(state.get_sports_date(), "Today, Dec 25");
    press(Key::Return);
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|c| matches!(c, Command::OpenUrl { url, .. } if url.ends_with("/game/0"))));
    press(Key::DownArrow);
    press(Key::DownArrow);
    press(Key::DownArrow);
    assert_eq!(state.get_scores().row_data(0).unwrap().event_id, "g3");
    press(Key::LeftArrow);
    assert_eq!(state.get_focus_id(), "fan");
    press(Key::RightArrow);
    wait(150);
    press(Key::RightArrow);
    wait(150);
    assert_eq!(state.get_scores().row_count(), 8);
    wait(110);
    assert_eq!(state.get_scores().row_count(), 4);
    assert!(state.get_scores().iter().all(|g| g.league == "NBA"));
    press(Key::UpArrow);
    press(Key::UpArrow);
    press(Key::RightArrow);
    press(Key::Return);
    assert_eq!(tv.get_sports_tab(), "competitions");
    assert!(state.get_fixtures().row_count() > 0);
    assert!(state.get_fixtures().iter().all(|r| r.game.league == "NBA"));
    press(Key::LeftArrow);
    press(Key::Return);
    press(Key::DownArrow);
    press(Key::RightArrow);
    press(Key::Return);
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|c| matches!(c, Command::LoadScoreboard { day, .. } if day == "2026-12-26")));
}

#[test]
fn competitions_expand_page_and_restore_more() {
    use slint::Model;
    let (l, _) = fixtures::windows();
    let mut rx = setup(&l);
    sports_data(&l);
    let state = l.global::<BeamState>();
    let tv = l.global::<TvUi>();
    let press = |k: Key| assert!(tv.invoke_key(k.into()));
    state.invoke_point("competitions".into(), true);
    assert_eq!(state.get_fixtures().row_data(5).unwrap().more, 9);
    press(Key::DownArrow);
    for _ in 0..5 { press(Key::DownArrow); }
    press(Key::Return);
    assert!(state.get_expanded_day());
    assert_eq!(state.get_fixtures().row_count(), 10);
    press(Key::Return);
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|c| matches!(c, Command::OpenUrl { url, .. } if url.ends_with("/event/5"))));
    for _ in 0..5 { press(Key::DownArrow); }
    assert_eq!(state.get_fixtures().row_count(), 4);
    press(Key::Escape);
    assert!(!state.get_expanded_day());
    assert_eq!(state.get_focus_id(), "game:5");
    press(Key::DownArrow);
    assert_eq!(state.get_headings().row_data(0).unwrap(), "Monday, Dec 28");
    assert_eq!(state.get_fixtures().row_count(), 2);
    press(Key::UpArrow);
    assert_eq!(state.get_headings().row_count(), 2);
}

#[test]
#[cfg(feature = "ui-beam")]
#[ignore = "writes PNGs to SNAP_DIR"]
fn beam_sports_snapshots() {
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, _) = fixtures::offscreen();
    let _rx = setup(&l);
    sports_data(&l);
    l.show().unwrap();
    let state = l.global::<BeamState>();
    fixtures::save(&l, &dir.join("beam-scoreboard.png"));
    state.invoke_point("competitions".into(), false);
    fixtures::save(&l, &dir.join("beam-sports-switch.png"));
    state.invoke_point("competitions".into(), true);
    state.invoke_point("game:1".into(), false);
    fixtures::save(&l, &dir.join("beam-competitions.png"));
    state.invoke_point("game:5".into(), false);
    fixtures::save(&l, &dir.join("beam-more.png"));
    state.invoke_point("game:5".into(), true);
    fixtures::save(&l, &dir.join("beam-whole-day.png"));
}

#[test]
fn sports_ok_retries_the_empty_view() {
    let (l, t) = fixtures::windows();
    let mut rx = setup(&l);
    let tv = l.global::<TvUi>();
    let state = l.global::<BeamState>();
    tv.set_sports_tab("scoreboard".into());
    tv_nav::switch_tab(&l, Tab::Sports);
    bridge::apply_for_test(&l, &t, AppEvent::Scoreboard(Err("offline".into())));
    assert_eq!(state.get_focus_id(), "retry");
    while rx.try_recv().is_ok() {}
    assert!(tv.invoke_key(Key::Return.into()));
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|c| matches!(c, Command::LoadScoreboard { .. })));
    state.invoke_point("competitions".into(), true);
    bridge::apply_for_test(&l, &t, AppEvent::SportsEvents(Err("offline".into())));
    while rx.try_recv().is_ok() {}
    assert!(tv.invoke_key(Key::DownArrow.into()));
    assert_eq!(state.get_focus_id(), "retry");
    assert!(tv.invoke_key(Key::Return.into()));
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).any(|c| matches!(c, Command::LoadSportsEvents { .. })));
}

#[test]
fn opening_skips_before_data_and_during_reveal_and_returns_to_settings() {
    use crate::{BeamIntro, Intro, IntroStage, intro::{self, Skin}};
    use tvdash_core::config::StartupConfig;
    let (l, _) = fixtures::windows();
    let _rx = setup(&l);
    let tv = l.global::<TvUi>();
    let opening = l.global::<BeamIntro>();
    let stage = || l.global::<Intro>().get_stage();
    let wait = |ms| i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
    intro::start(&l, Skin::Beam, &StartupConfig { intro: "off".into(), ..Default::default() });
    assert_eq!(stage(), IntroStage::Done);
    assert!(!opening.get_running());
    intro::start(&l, Skin::Beam, &Default::default());
    wait(160);
    assert_eq!(stage(), IntroStage::Logo);
    wait(1160);
    assert_eq!(stage(), IntroStage::Hold);
    assert!(tv.invoke_key(Key::Return.into()));
    assert!(!opening.get_running());
    assert_eq!(stage(), IntroStage::Done);
    assert_eq!(tv.get_screen(), "home");
    wait(7000);
    assert_eq!(stage(), IntroStage::Done);

    tv_nav::switch_tab(&l, Tab::Settings);
    let st = l.global::<crate::SettingsState>();
    st.invoke_activate("card:display".into());
    st.invoke_activate("d:preview".into());
    assert!(opening.get_running());
    wait(160);
    wait(1160);
    assert_eq!(stage(), IntroStage::Reveal);
    assert!(tv.invoke_key(Key::Escape.into()));
    assert_eq!(stage(), IntroStage::Done);
    assert_eq!(tv.get_screen(), "settings");
    assert_eq!(st.get_section(), "display");
    assert_eq!(st.get_focus_id(), "d:preview");
    intro::preview(&l, Skin::Beam);
    wait(160);
    wait(1160);
    wait(2060);
    assert_eq!(stage(), IntroStage::Done);
    assert!(!opening.get_running());
    assert_eq!(opening.get_frame(), Default::default());
    tv_nav::go_home(&l);
    assert!(!opening.get_running());
}
