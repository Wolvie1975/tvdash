use super::*;
use slint::platform::Key;

#[test]
fn sweep_stops_at_outer_rays_and_back_centres_it() {
    let step = |i, key: Key| preview_section(i, slint::SharedString::from(key).as_str()).unwrap();
    assert_eq!(step(0, Key::LeftArrow), 0);
    assert_eq!(step(6, Key::RightArrow), 6);
    assert_eq!(step(3, Key::RightArrow), 4);
    assert_eq!(step(4, Key::DownArrow), 5);
    assert_eq!(step(1, Key::UpArrow), 2);
    for i in 0..7 {
        assert_eq!(step(i, Key::Escape), 3);
    }
    assert_eq!(preview_section(3, "a"), None);
}

#[test]
fn sports_ray_remains_reachable_with_shared_tab_disabled() {
    let (l, _tv) = crate::bridge::tests::windows();
    l.global::<crate::Display>().set_dashboard_ui(INFO.ui.as_str().into());
    crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
    crate::tv_nav::set_sports_visible(&l, false);
    crate::tv_nav::go_home(&l);
    let tv = l.global::<TvUi>();
    let state = l.global::<BeamState>();
    let press = |key: Key| assert!(tv.invoke_key(key.into()));
    press(Key::RightArrow);
    press(Key::RightArrow);
    assert_eq!(INFO.tabs[state.get_section() as usize], Tab::Sports);
    assert!(!l.global::<crate::SportsSettings>().get_tab_visible());
    press(Key::Escape);
    assert_eq!(INFO.tabs[state.get_section() as usize], Tab::Home);
}

/// Render a flat test image so the mask edges are easy to inspect without a media server.
#[test]
#[cfg(feature = "ui-beam")]
#[ignore = "writes PNGs to SNAP_DIR"]
fn beam_home_snapshots() {
    use crate::bridge::tests::{offscreen, save};
    use crate::{Dash, Display, InfoState, Intro, IntroStage, WhatsOn};

    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, _tv) = offscreen();
    l.global::<Display>().set_dashboard_ui(INFO.ui.as_str().into());
    l.global::<Intro>().set_stage(IntroStage::Done);
    crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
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
    let cards = [[218, 133, 60], [188, 217, 226], [44, 60, 99]].map(|rgb| crate::UpNextCard {
        thumb: swatch(rgb),
        has_thumb: true,
        ..Default::default()
    });
    l.global::<HomeState>().set_up_next(slint::ModelRc::new(slint::VecModel::from(cards.to_vec())));
    l.global::<HomeState>().set_whats_on(WhatsOn {
        has_item: true,
        has_art: true,
        art: swatch([90, 168, 139]),
        progress: 0.4,
        title: "Eyes of the Beholder".into(),
        subtitle: "Grimm · S3 E10".into(),
        status: "26 min left · ends 9:08".into(),
        ..Default::default()
    });
    save(&l, &dir.join("beam-home.png"));
    l.global::<BeamState>().set_section(5);
    save(&l, &dir.join("beam-sports-ray.png"));
}
