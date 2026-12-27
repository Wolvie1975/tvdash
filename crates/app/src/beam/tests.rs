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
    save(&l, &dir.join("beam-home.png"));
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
