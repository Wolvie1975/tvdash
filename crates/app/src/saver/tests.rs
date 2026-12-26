use chrono::NaiveDateTime;
use tvdash_core::config::ClockFormat;
use tvdash_core::models::MediaKind;

use super::*;
use chrono::NaiveDate;
use tvdash_core::models::{MediaExtra, SourceKind};

fn dt(h: u32, m: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 15).unwrap().and_hms_opt(h, m, 0).unwrap()
}

#[test]
fn weather_line_joins_sleep_without_empty_separators() {
    assert_eq!(format_weather_line("34°", "Cloudy", None), "34° and cloudy");
    assert_eq!(
        format_weather_line("34°", "Cloudy", Some("Sleep in 42 min")),
        "34° and cloudy  ·  Sleep in 42 min"
    );
    assert_eq!(format_weather_line("", "", Some("Sleep in 42 min")), "Sleep in 42 min");
    assert_eq!(format_weather_line("", "", None), "");
}

#[test]
fn renders_paused_movie_and_unstarted_episode() {
    let movie = MediaItem {
        source: SourceKind::Plex,
        id: "1".into(),
        kind: MediaKind::Movie,
        title: "The Last Ferry".into(),
        subtitle: None,
        episode_label: None,
        duration_ms: Some(112 * 60 * 1000),
        resume_ms: Some(24 * 60 * 1000),
        poster: None,
        summary: None,
        extra: MediaExtra {
            year: Some(2019),
            genres: vec!["Mystery".into()],
            cast: vec!["June Okafor".into(), "Theo Lind".into(), "Extra".into()],
            content_rating: Some("PG-13".into()),
            ..Default::default()
        },
    };
    let r = render_slide(&movie, dt(18, 9), ClockFormat::H12);
    assert_eq!(r.title, "THE LAST FERRY");
    assert_eq!(r.title_px, 112.0);
    assert_eq!(r.line2, "JUNE OKAFOR  ·  THEO LIND");
    assert_eq!(r.line3, "RESUME NOW, OUT BY 7:37 PM");
    assert_eq!(r.booth_top, "Paused at 24 min");
    assert_eq!(r.booth_mid, "1 h 28 m left");
    assert_eq!(r.booth_bot, "PG-13  ·  Mystery  ·  2019");

    // 24 h format & unstarted episode
    let ep = MediaItem {
        source: SourceKind::Plex,
        id: "2".into(),
        kind: MediaKind::Episode,
        title: "Severance".into(),
        subtitle: Some("Woe's Hollow".into()),
        episode_label: Some("S2 · E4".into()),
        duration_ms: Some(50 * 60 * 1000),
        resume_ms: None,
        poster: None,
        summary: None,
        extra: MediaExtra { year: Some(2025), ..Default::default() },
    };
    let r2 = render_slide(&ep, dt(18, 9), ClockFormat::H24);
    assert_eq!(r2.line2, "S2 · E4 · WOE'S HOLLOW");
    assert_eq!(r2.line3, "START NOW, OUT BY 18:59");
    assert_eq!(r2.booth_top, "Ready when you are");
    assert_eq!(r2.booth_mid, "50 m");
    assert_eq!(r2.booth_bot, "2025");
}

#[test]
fn guess_tiles_shrink_to_fit_24_letters() {
    let short = guess::tiles("The Last Ferry", guess::stage(0));
    assert_eq!(guess_tile_layout(&short), (124.0, 12.0, 36.0, 96.0));

    let long = guess::tiles("ABCDEFGHIJKLMNOPQRSTUVWX", guess::stage(0));
    let (tw, gap, _sw, font) = guess_tile_layout(&long);
    assert!(tw >= 60.0 && gap >= 10.0 && font >= 46.0);
    assert!(24.0 * tw + 23.0 * gap <= 1760.5);
}

#[test]
fn guess_countdown_and_length_formatting() {
    assert_eq!(guess_countdown_text(guess::stage(31)), ("Guess the movie", "Next clue in 14 s".into()));
    assert_eq!(guess_countdown_text(guess::stage(66)), ("Guess the movie", "Answer in 9 s".into()));
    assert_eq!(guess_countdown_text(guess::stage(75)), ("It was…", "Next movie in 20 s".into()));
    assert_eq!(format_guess_length(Some(112 * 60 * 1000)), "1 h 52 min");
    assert_eq!(format_guess_length(Some(48 * 60 * 1000)), "48 min");
    assert_eq!(format_guess_length(None), "Not listed");
}

#[test]
fn stack_clock_bitmap_and_labels() {
    let (c1, px1) = clock_bitmap_cells("6:09");
    assert_eq!(px1, 42);
    assert!(c1.iter().all(|c| (0..13).contains(&c.col) && (0..5).contains(&c.row)));

    let (c2, px2) = clock_bitmap_cells("12:34");
    assert_eq!(px2, 33);
    assert!(c2.iter().all(|c| (0..17).contains(&c.col) && (0..5).contains(&c.row)));

    assert_eq!(rows_cleared_label(14, 14), "rows cleared today");
    assert_eq!(rows_cleared_label(14, 18), "rows cleared tonight");
    assert_eq!(rows_cleared_label(1, 20), "row cleared tonight");

    let (t, long) = truncate_stack_title("A Very Long Movie Title That Needs Two Lines");
    assert!(long && t.ends_with('…'));
}
