//! Drive the real windows headless (Slint's testing backend) through events
//! and check what the pages would show.

use slint::Model;
use tvdash_core::models::{
    MediaKind, PlayState, RgbaImage, ScheduleChoice, ScoreboardChoice, ScoreboardGame, ScoreboardGroup, ScoreboardPage, SportsDayGroup,
    SportsEventsPage, SportsGame, SportsLeagueGroup,
};

use super::*;

pub(crate) fn windows() -> (LaptopWindow, TvWindow) {
    i_slint_backend_testing::init_no_event_loop();
    make_windows()
}

fn make_windows() -> (LaptopWindow, TvWindow) {
    let (l, t) = (LaptopWindow::new().unwrap(), TvWindow::new().unwrap());
    let sites = vec!["Netflix".to_string(), "Hulu".to_string()];
    init(
        &l,
        UiConfig {
            tz: Some(chrono_tz::America::Chicago),
            clock: ClockFormat::H24,
            location: String::new(),
            seconds: false,
            paths: vec!["Log file: /tmp/tvdash.log".into()],
            units: Units::Fahrenheit,
            theme: ThemeMode::Dark,
            layout_setting: tvdash_core::LayoutSetting::Tv,
            dashboard_ui: tvdash_core::config::DashboardUi::Metro,
            metro_accent: tvdash_core::config::MetroAccent::Blue,
            cinematic_accent: tvdash_core::config::CinematicAccent::Amber,
            backdrop_motion: tvdash_core::config::BackdropMotion::Gentle,
            tv_connected: true,
            sites: sites
                .into_iter()
                .map(|name| StreamingSite { url: format!("https://{name}.example"), name, ..Default::default() })
                .collect(),
            browse_sort_tv: "title_asc".into(),
            browse_sort_movies: "title_asc".into(),
        },
    );
    (l, t)
}

fn send(l: &LaptopWindow, t: &TvWindow, e: AppEvent) {
    STATE.with_borrow_mut(|s| apply(s, l, t, e));
}

const TEAMS: [&str; 8] = ["Broncos", "Chiefs", "Golden Knights", "Bills", "49ers", "Jets", "Canucks", "Lions"];

/// Today's scores: live games `l0`, `l1` and so on, then upcoming ones `u0` and final ones `f0`.
pub(crate) fn scores(live: usize, upcoming: usize, finals: usize) -> ScoreboardPage {
    let now = Utc::now().timestamp();
    let game = |status: &str, i: usize| {
        let id = format!("{}{i}", &status[..1]);
        let scored = status != "upcoming";
        let score = |points: &str| if scored { points.to_owned() } else { String::new() };
        let periods = |points: [&str; 2]| if scored { points.map(str::to_owned).to_vec() } else { vec![] };
        ScoreboardGame {
            key: id.clone(), sport: "football".into(), league: "nfl".into(), away_team_id: String::new(), home_team_id: String::new(),
            league_label: "NFL".into(), status: status.into(), status_text: String::new(), period: Some(2),
            display_clock: Some("8:12".into()), starts_at_utc: Some(now + i as i64), time_tbd: false, neutral_site: false,
            venue: "Highmark Stadium".into(), broadcasts: "CBS".into(), last_observed_at_utc: Some(now), away_periods: periods(["7", "10"]),
            home_periods: periods(["0", "14"]), header_text: String::new(), away_name: TEAMS[i % 8].into(), away_rank: None,
            away_score: score("17"), away_winner: false, away_leading: false, away_logo_url: Some(format!("https://x/{id}.png")),
            away_initials: "AWA".into(), home_name: TEAMS[(i + 3) % 8].into(), home_rank: None, home_score: score("14"),
            home_winner: false, home_leading: false, home_logo_url: None, home_initials: "HOM".into(), details_text: String::new(),
            warning_text: String::new(), source_url: Some(format!("https://x/{id}")), event_id: id,
        }
    };
    let group = |status: &str, n: usize| ScoreboardGroup {
        title: status.into(), subtitle: String::new(), is_live: status == "live", games: (0..n).map(|i| game(status, i)).collect(),
    };
    let choice = |value: &str, label: &str| ScoreboardChoice { value: value.into(), label: label.into(), group: String::new() };
    let today = Utc::now().with_timezone(&chrono_tz::America::Chicago).date_naive();
    ScoreboardPage {
        day: today.to_string(),
        prev_day: (today - chrono::TimeDelta::days(1)).to_string(),
        next_day: (today + chrono::TimeDelta::days(1)).to_string(),
        is_today: true,
        choices: vec![choice("", "All sports"), choice("c:football|nfl", "NFL"), choice("c:hockey|nhl", "NHL")],
        groups: vec![group("live", live), group("upcoming", upcoming), group("final", finals)],
        ..Default::default()
    }
}

/// The schedule from today, with so many games on each day. They are numbered from 1.
pub(crate) fn schedule(days: &[usize]) -> SportsEventsPage {
    let today = Utc::now().with_timezone(&chrono_tz::America::Chicago).date_naive();
    let mut id = 0;
    let mut game = || {
        id += 1;
        SportsGame {
            starts_at_utc: None, id, sport: "Hockey".into(), is_neutral: false, away_name: TEAMS[id as usize % 8].into(),
            away_label: String::new(), away_logo_url: None, away_initials: "AWA".into(), home_name: TEAMS[(id as usize + 3) % 8].into(),
            home_label: String::new(), home_logo_url: None, home_initials: "HOM".into(), time_text: "Time TBD".into(), is_tbd: true,
            city: "Vancouver, BC".into(), venue: "Rogers Arena".into(), tv: "ESPN+".into(), radio: String::new(),
            stats_url: Some("https://x/stats".into()), stream_url: None, audio_url: Some(String::new()),
            details_url: Some("https://x/details".into()),
        }
    };
    let day = |(i, n): (usize, &usize)| SportsDayGroup {
        date_heading: tvdash_events::format::format_day_heading(today + chrono::TimeDelta::days(i as i64)),
        leagues: vec![SportsLeagueGroup { league: "NHL".into(), games: (0..*n).map(|_| game()).collect() }],
    };
    SportsEventsPage {
        choices: vec![ScheduleChoice { value: String::new(), label: "All schedules".into() }],
        days: days.iter().enumerate().map(day).collect(),
        ..Default::default()
    }
}

pub(crate) fn item(source: SourceKind, id: &str, title: &str) -> MediaItem {
    MediaItem {
        source,
        id: id.into(),
        kind: MediaKind::Movie,
        title: title.into(),
        subtitle: Some("1999".into()),
        episode_label: None,
        duration_ms: Some(7_200_000),
        resume_ms: Some(3_600_000),
        poster: Some("p".into()),
        summary: None,
        extra: Default::default(),
    }
}

#[test]
fn a_collection_opened_from_a_movie_starts_on_it_and_ok_opens_it() {
    use slint::platform::Key;
    use tvdash_core::models::{CollectionDetail, CollectionInfo};

    let (l, t) = windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    crate::callbacks::wire(&l, tx.clone());
    super::set_command_sender(tx);
    let tile = || l.global::<crate::TvUi>().get_focused_tile();
    let mut ok = || {
        while rx.try_recv().is_ok() {}
        crate::tv_nav::key(&l, "\n");
        let mut opened = None;
        while let Ok(c) = rx.try_recv() {
            if let Command::OpenMovie(k) = c {
                opened = Some(k);
            }
        }
        opened
    };
    // The 14th of 15 movies, and where it is among the page's tiles.
    for (ui, at, opens) in
        [("metro", 16, "m14"), ("orbit", 13, "m14"), ("cinematic", 13, "m14"), ("ps5", 15, "m14")]
    {
        l.global::<Display>().set_dashboard_ui(ui.into());
        crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
        crate::tv_nav::open_collection_from_movie(&l, "m14".into());
        let items: Vec<_> = (1..=15).map(|i| item(SourceKind::Plex, &format!("m{i}"), &format!("Film {i:02}"))).collect();
        let detail = CollectionDetail {
            collection: CollectionInfo {
                rating_key: "c1".into(),
                title: "Collection".into(),
                child_count: 15,
                watched_count: 1,
                smart: false,
                thumb: None,
                summary: None,
                min_year: None,
                max_year: None,
                total_duration_ms: 108_000_000,
            },
            items,
            watched_keys: vec!["m1".into()],
            up_next_key: Some("m2".into()),
        };
        apply_for_test(&l, &t, AppEvent::CollectionDetail(Ok(detail)));
        assert_eq!(tile(), at, "{ui}");
        assert_eq!(ok().as_deref(), Some(opens), "{ui}");
        assert_eq!(l.global::<crate::TvUi>().get_screen(), "movie", "{ui}");

        // Back returns to the same place, and the next one over opens the next movie.
        crate::tv_nav::key(&l, &slint::SharedString::from(Key::Escape));
        assert_eq!(tile(), at, "{ui}");
        let (arrow, opens) = match ui {
            "orbit" => (Key::DownArrow, "m15"),
            _ => (Key::LeftArrow, "m13"),
        };
        crate::tv_nav::key(&l, &slint::SharedString::from(arrow));
        assert_eq!(ok().as_deref(), Some(opens), "{ui}");
    }
    // Leave nothing behind for the next test on this thread.
    crate::tv_nav::go_home(&l);
}

#[test]
fn cinematic_browse_fetches_f_beyond_all_picks_and_ignores_late_replies() {
    let (l, t) = windows();
    l.global::<Display>().set_dashboard_ui("cinematic".into());
    set_media_tab(&l, "movies");
    let results = l.global::<Browse>();
    let reply = |cmd, title| {
        let Command::BrowseLetter { request_id, is_tv, letter, sort, genre } = cmd else { unreachable!() };
        send(
            &l,
            &t,
            AppEvent::BrowseItems {
                request_id,
                is_tv,
                letter,
                sort,
                genre,
                items: vec![item(SourceKind::Plex, title, title)],
                total: 100,
                letter_counts: vec![("F".into(), 1)],
            },
        );
    };

    reply(request_browse(&l).unwrap(), "Arrival");
    browse::set_letter_immediate(&l, 7); // F
    let f = request_browse(&l).expect("F needs its own request even when All is cached");
    assert!(matches!(&f, Command::BrowseLetter { is_tv: false, letter, .. } if letter == "F"));
    reply(f, "The Fugitive");
    assert_eq!(results.get_items().row_data(0).unwrap().title, "The Fugitive");

    browse::set_letter_immediate(&l, 8); // G
    let g = request_browse(&l).unwrap();
    browse::set_letter_immediate(&l, 7);
    assert!(request_browse(&l).is_none());
    reply(g, "Gravity");
    assert_eq!(results.get_items().row_data(0).unwrap().title, "The Fugitive");
}

#[test]
#[cfg(feature = "ui-cinematic")]
fn cinematic_browse_hover_follows_the_row_and_ignores_late_art() {
    use slint::{LogicalPosition, LogicalSize, platform::WindowEvent};
    let (l, t) = windows();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    l.global::<Display>().set_dashboard_ui("cinematic".into());
    crate::callbacks::wire(&l, tx);
    crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
    crate::tv_nav::switch_tab(&l, crate::shell_tv::Tab::Library);
    l.global::<crate::Library>().set_browse_all(true);
    browse::set_letter_immediate(&l, 7);
    STATE.with_borrow_mut(|s| {
        s.browse_current_items = (0..16).map(|i| item(SourceKind::Plex, &i.to_string(), &format!("Film {i}"))).collect();
        browse::rebuild(s, &l);
    });
    crate::tv_nav::sync(&l);
    l.show().unwrap();
    l.window().set_size(LogicalSize::new(1920.0, 1080.0));
    let tick = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(150));
    tick();
    tick();
    let results = l.global::<Browse>();
    assert_eq!(results.get_preview_key(), "0");
    let position = LogicalPosition::new(1220.0, 296.0);
    l.window().dispatch_event(WindowEvent::PointerMoved { position });
    tick();
    assert_eq!(results.get_preview_key(), "1");
    let art = |id: &str, width| {
        send(&l, &t, AppEvent::Backdrop {
            source: SourceKind::Plex,
            item_id: id.into(),
            image: RgbaImage { width, height: 1, pixels: vec![255; width as usize * 4] },
        });
    };
    art("1", 2);
    art("0", 1);
    assert_eq!(results.get_preview_art().size().width, 2);
    // Keep the same screen row under the pointer while moving through the results.
    let scroll = |delta_y| {
        l.window().dispatch_event(WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y });
        tick();
    };
    scroll(-60.0);
    assert_eq!(results.get_preview_key(), "2");
    scroll(-60.0);
    assert_eq!(results.get_preview_key(), "3");
    l.window().dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(1220.0, 920.0) });
    tick();
    assert_eq!(results.get_preview_key(), "15");
    l.hide().unwrap();
}

#[test]
fn browse_uses_the_tv_letter_and_keeps_movies_separate() {
    let (l, _t) = windows();
    l.global::<Display>().set_dashboard_ui("cinematic".into());
    set_media_tab(&l, "tv");
    l.global::<crate::Library>().set_browse_all(true);
    browse::set_letter_immediate(&l, 7);
    assert!(matches!(request_browse(&l), Some(Command::BrowseLetter { is_tv: true, letter, .. }) if letter == "F"));
    set_media_tab(&l, "movies");
    assert!(matches!(request_browse(&l), Some(Command::BrowseLetter { is_tv: false, letter, .. }) if letter.is_empty()));
}

fn account(l: &LaptopWindow, id: &str) -> AccountRow {
    let rows = l.global::<Accounts>().get_accounts();
    rows.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("no row {id}"))
}

#[test]
fn setup_flow_advances_on_success() {
    let (l, t) = windows();
    let setup = l.global::<Setup>();
    send(&l, &t, AppEvent::Account(SourceKind::Plex, AccountStatus::NotSetUp));
    send(&l, &t, AppEvent::ShowSetup);
    assert_eq!(l.global::<Nav>().get_page(), "setup");
    assert_eq!((setup.get_step(), setup.get_plex_state().as_str()), (0, "idle"));

    // Plex: code shown on the setup page and in Settings; success moves on.
    send(&l, &t, AppEvent::SignIn(SourceKind::Plex, SignInState::Code("WXYZ".into())));
    assert_eq!((setup.get_plex_state().as_str(), setup.get_plex_code().as_str()), ("code", "WXYZ"));
    assert_eq!(account(&l, "plex").status, "Code WXYZ");
    send(&l, &t, AppEvent::SignIn(SourceKind::Plex, SignInState::Done));
    send(&l, &t, AppEvent::Account(SourceKind::Plex, AccountStatus::Connected));
    send(&l, &t, AppEvent::Server(SourceKind::Plex, Some("http://10.0.0.5:32400".into())));
    assert_eq!(setup.get_step(), 1);
    assert_eq!(setup.get_plex_state(), "done");
    assert!(setup.get_plex_message().contains("10.0.0.5"));
    assert_eq!((account(&l, "plex").state.as_str(), account(&l, "plex").secondary.as_str()), ("ok", "Sign out"));
}

#[test]
fn tv_card_follows_playback_browser_and_theme() {
    let (l, t) = windows();
    let dash = l.global::<Dash>();
    assert_eq!(dash.get_tv().mode, "idle");
    assert_eq!(dash.get_streaming_sites().row_count(), 2);
    assert_eq!(dash.get_streaming_sites().row_data(0).unwrap().monogram, "N");

    // Something to resume: the card offers it, tinted from its poster.
    send(&l, &t, AppEvent::ContinueWatching(SourceKind::Plex, vec![item(SourceKind::Plex, "p1", "Plex Film")]));
    let tv = dash.get_tv();
    assert_eq!((tv.mode.as_str(), tv.label.as_str(), tv.source.as_str()), ("next", "CURRENTLY PLAYING", "Plex"));
    assert_eq!((tv.at_text.as_str(), tv.left_text.as_str()), ("Stopped at 1:00:00", "1 h left"));
    let before = dash.get_tint().card;
    let red = RgbaImage { width: 2, height: 2, pixels: [200, 30, 30, 255].repeat(4) };
    send(&l, &t, AppEvent::Poster { source: SourceKind::Plex, item_id: "p1".into(), image: red });
    assert!(dash.get_tv().has_poster);
    assert_ne!(dash.get_tint().card, before, "tint follows the poster");

    // Playback wins over "up next"; the browser shows when mpv isn't running.
    let status = PlayerStatus {
        item: item(SourceKind::Plex, "p2", "Plex Show"),
        state: PlayState::Paused,
        position_ms: 754_000,
        duration_ms: Some(2_700_000),
    };
    send(&l, &t, AppEvent::Player(Some(status)));
    let tv = dash.get_tv();
    assert_eq!((tv.mode.as_str(), tv.title.as_str(), tv.paused), ("playing", "Plex Show", true));
    assert_eq!(tv.at_text, "12:34 / 45:00");
    assert!(tv.left_text.starts_with("32 min left · ends "));
    assert_eq!(t.get_message(), "Starting Plex Show…");
    send(&l, &t, AppEvent::Player(None));
    send(&l, &t, AppEvent::Browser(Some("Hulu".into())));
    let tv = dash.get_tv();
    assert_eq!((tv.mode.as_str(), tv.monogram.as_str()), ("streaming", "H"));
    send(&l, &t, AppEvent::Browser(None));
    assert_eq!(dash.get_tv().mode, "next");
    assert_eq!(t.get_message(), "");

    // Theme: laptop switches, tiles and tint follow; the TV stays dark.
    let dark_tile = dash.get_streaming_sites().row_data(0).unwrap().bg;
    set_theme(&l, ThemeMode::Stone);
    assert_eq!(l.global::<Theme>().get_mode(), UiTheme::Stone);
    assert_ne!(dash.get_streaming_sites().row_data(0).unwrap().bg, dark_tile);
    assert_eq!(t.global::<Theme>().get_mode(), UiTheme::Dark);
}

#[test]
fn hidden_sites_leave_the_dashboard_only() {
    let (l, t) = windows();
    let site = |name: &str, hidden| StreamingSite {
        name: name.into(),
        url: "https://x.example".into(),
        hidden,
        ..Default::default()
    };
    send(&l, &t, AppEvent::Sites(vec![site("Netflix", false), site("Hulu", true), site("Max", false)]));
    let tiles = l.global::<Dash>().get_streaming_sites();
    let got: Vec<(i32, String)> = tiles.iter().map(|t| (t.index, t.name.to_string())).collect();
    assert_eq!(got, [(0, "Netflix".to_string()), (2, "Max".into())], "tiles keep config positions");
    let rows = l.global::<Accounts>().get_sites();
    assert_eq!(rows.row_count(), 3);
    assert!(rows.row_data(1).unwrap().hidden);
    assert_eq!(sites().len(), 3);
}

#[test]
fn weather_states_and_diagnostics() {
    let (l, t) = windows();
    let dash = l.global::<Dash>();
    // Failing before any data: shown as unavailable with the reason.
    send(&l, &t, AppEvent::Health { service: Service::Weather, result: Err("HTTP 502".into()) });
    assert!(dash.get_weather_on() && dash.get_weather_warn());
    assert_eq!(dash.get_weather_note(), "Unavailable: HTTP 502");

    let w = Weather {
        temperature: 51.0,
        code: 2,
        condition: "Partly cloudy".into(),
        high: None,
        low: None,
        feels_like: None,
        is_day: true,
        wind: None,
        humidity: None,
        hourly: Vec::new(),
        daily: Vec::new(),
    };
    send(&l, &t, AppEvent::Weather(Some(w)));
    send(&l, &t, AppEvent::Health { service: Service::Weather, result: Ok("51 Partly cloudy".into()) });
    assert!(!dash.get_weather_warn() && !dash.get_weather_stale());
    assert_eq!((dash.get_weather_temp().as_str(), dash.get_weather_note().as_str()), ("51°F", ""));

    // Old data: dimmed with its age; a later failure adds the amber dot.
    STATE.with_borrow_mut(|s| s.weather.as_mut().unwrap().1 -= chrono::TimeDelta::minutes(25));
    send(&l, &t, AppEvent::Health { service: Service::Weather, result: Err("timed out".into()) });
    assert!(dash.get_weather_stale() && dash.get_weather_warn());
    assert_eq!(dash.get_weather_note(), "Updated 25 min ago");

    // Diagnostics: one row per service; the newest result decides the dot.
    let rows = l.global::<Diagnostics>().get_rows();
    let weather = rows.iter().find(|r| r.name == "Weather (Open-Meteo)").unwrap();
    assert_eq!(weather.state, "warn");
    assert!(weather.last_error.ends_with("timed out") && weather.last_ok.ends_with("51 Partly cloudy"));
    assert_eq!(rows.iter().find(|r| r.name == "Plex").unwrap().state, "off");
    send(&l, &t, AppEvent::KeyringStatus(Ok(())));
    let rows = l.global::<Diagnostics>().get_rows();
    assert_eq!(rows.iter().find(|r| r.name == "GNOME Keyring").unwrap().state, "ok");
    assert_eq!(l.global::<Diagnostics>().get_paths().row_count(), 1);

    // Display settings: the reading keeps its units until the new fetch arrives.
    set_display(&l, Units::Celsius, ClockFormat::H12, true);
    assert_eq!(dash.get_weather_temp(), "51°F");
}

#[test]
fn location_search_pick_and_timezone() {
    use tvdash_core::models::Place;
    let (l, t) = windows();
    let d = l.global::<Display>();
    let place =
        |label: &str, tz: &str| Place { label: label.into(), latitude: 1.0, longitude: 2.0, timezone: tz.into() };
    d.set_place_query("chic".into());
    // Results for an older query are ignored.
    send(&l, &t, AppEvent::Places { query: "ch".into(), result: Ok(vec![place("Old", "")]) });
    assert_eq!(d.get_places().row_count(), 0);
    send(
        &l,
        &t,
        AppEvent::Places {
            query: "chic".into(),
            result: Ok(vec![place("Chicago, Illinois, United States", "America/Chicago"), place("Chico", "")]),
        },
    );
    assert_eq!(d.get_places().row_count(), 2);
    assert_eq!(super::place(0).unwrap().label, "Chicago, Illinois, United States");
    send(&l, &t, AppEvent::Places { query: "chic".into(), result: Ok(vec![]) });
    assert!(d.get_place_message().contains("No place called “chic”"));

    // Picked: name shown, results cleared, clocks follow the place's zone.
    STATE.with_borrow_mut(|s| s.tz = None);
    send(
        &l,
        &t,
        AppEvent::Location { name: "Chicago, Illinois, United States".into(), timezone: "America/Chicago".into() },
    );
    assert_eq!(d.get_location_name(), "Chicago, Illinois, United States");
    assert_eq!((d.get_places().row_count(), d.get_place_query().as_str()), (0, ""));
    assert_eq!(STATE.with_borrow(|s| s.tz), Some(chrono_tz::America::Chicago));
}

#[test]
fn library_filter_search_and_detail() {
    let (l, t) = windows();
    let lib = l.global::<Library>();
    send(&l, &t, AppEvent::ContinueWatching(SourceKind::Plex, vec![item(SourceKind::Plex, "p1", "Plex Film")]));
    send(&l, &t, AppEvent::RecentlyAdded(SourceKind::Plex, vec![item(SourceKind::Plex, "p2", "New One")]));
    // Default media-tab is "movies", so Movie items are shown immediately; switching to "tv" filters them out.
    assert_eq!((lib.get_continue_watching().row_count(), lib.get_recently_added().row_count()), (1, 1));
    set_media_tab(&l, "tv");
    assert_eq!((lib.get_continue_watching().row_count(), lib.get_recently_added().row_count()), (0, 0));
    set_media_tab(&l, "movies");
    assert_eq!((lib.get_continue_watching().row_count(), lib.get_recently_added().row_count()), (1, 1));
    assert_eq!(l.global::<Dash>().get_cw_state(), "empty");
    set_cw_filter(&l, "movies".into());
    assert_eq!(l.global::<Dash>().get_cw_state(), "items");

    set_filter(&l, "plex");
    let cw = lib.get_continue_watching();
    assert_eq!((cw.row_count(), cw.row_data(0).unwrap().title.as_str()), (1, "Plex Film"));

    // Search: stale results for an old query are ignored.
    assert!(start_search(&l, " film "));
    assert!(lib.get_searching());
    assert_eq!(lib.get_results_title(), "RESULTS FOR “FILM”");
    send(&l, &t, AppEvent::SearchResults { query: "old".into(), items: vec![item(SourceKind::Plex, "x", "Stale")] });
    assert_eq!(lib.get_results().row_count(), 0);
    let found = vec![item(SourceKind::Plex, "p1", "Plex Film")];
    send(&l, &t, AppEvent::SearchResults { query: "film".into(), items: found });
    assert!(!lib.get_searching());
    assert_eq!(lib.get_results().row_count(), 1);

    // Detail panel, then its poster arrives.
    select(&l, "results", 0);
    assert!(lib.get_detail_open());
    let d = lib.get_detail();
    assert_eq!((d.title.as_str(), d.badge.as_str(), d.can_resume), ("Plex Film", "PLEX", true));
    assert_eq!(d.meta, "Movie · 2 h · 1 h left");
    assert!(!d.has_poster);
    let image = RgbaImage { width: 1, height: 1, pixels: vec![255; 4] };
    send(&l, &t, AppEvent::Poster { source: SourceKind::Plex, item_id: "p1".into(), image });
    assert!(lib.get_detail().has_poster);
    assert!(lib.get_results().row_data(0).unwrap().has_poster);
    assert_eq!(selected().unwrap().id, "p1");
    clear_search(&l);
    assert_eq!(lib.get_results_title(), "");
}

#[test]
fn expired_states_and_streaming_sites() {
    let (l, t) = windows();
    let dash = l.global::<Dash>();
    send(&l, &t, AppEvent::Account(SourceKind::Plex, AccountStatus::Expired));
    // Expired → On the TV card, not the Continue Watching banners.
    assert_eq!(dash.get_tv_prompts().row_count(), 1);
    assert_eq!(dash.get_prompts().row_count(), 0);
    let plex = account(&l, "plex");
    assert_eq!(
        (plex.state.as_str(), plex.primary.as_str(), plex.primary_id.as_str()),
        ("warn", "Reconnect", "sign-in")
    );

    send(&l, &t, AppEvent::Streaming(BTreeMap::from([("Netflix".to_string(), Utc::now())])));
    let sites = l.global::<Accounts>().get_sites();
    assert_eq!(sites.row_data(0).unwrap().status, "Set up · opened today");
    assert_eq!(sites.row_data(1).unwrap().status, "Not signed in yet");
}

#[test]
fn backdrop_cache_caps_at_40_and_emits_forget_images() {
    let (l, t) = windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    super::set_command_sender(tx);
    let img = RgbaImage { width: 1, height: 1, pixels: vec![255; 4] };

    for i in 0..=40 {
        send(
            &l,
            &t,
            AppEvent::Backdrop {
                source: SourceKind::Plex,
                item_id: format!("b{i}"),
                image: img.clone(),
            },
        );
    }

    super::STATE.with_borrow(|s| {
        assert_eq!(s.backdrops.len(), crate::image_cache::BACKDROP_CAP);
        assert!(!s.backdrops.contains(&(SourceKind::Plex, "b0".into())));
        assert!(!s.backdrop_hues.contains_key(&(SourceKind::Plex, "b0".into())));
        assert!(s.backdrops.contains(&(SourceKind::Plex, "b40".into())));
    });

    match rx.try_recv().expect("expected ForgetImages command") {
        tvdash_core::Command::ForgetImages { posters, backdrops, logos } => {
            assert!(posters.is_empty());
            assert_eq!(backdrops, vec![(SourceKind::Plex, "b0".into())]);
            assert!(logos.is_empty());
        }
        other => panic!("unexpected command: {other:?}"),
    }
    assert!(rx.try_recv().is_err(), "expected exactly one ForgetImages command");
}

/// Orbit and Cinematic Home: the second button is Episodes for a show and Details for a movie.
#[test]
fn the_hero_has_its_page() {
    let (l, t) = windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    crate::callbacks::wire(&l, tx.clone());
    super::set_command_sender(tx);
    crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
    let mut ep = item(SourceKind::Plex, "e1", "Some Show");
    ep.kind = MediaKind::Episode;
    for ui in ["orbit", "cinematic"] {
        l.global::<Display>().set_dashboard_ui(ui.into());
        for (hero, page) in [(ep.clone(), "show"), (item(SourceKind::Plex, "m1", "Film"), "movie")] {
            crate::tv_nav::go_home(&l);
            apply_for_test(&l, &t, AppEvent::ContinueWatching(SourceKind::Plex, vec![hero]));
            assert_eq!(l.global::<crate::HomeState>().get_hero_page(), page, "{ui}");
            while rx.try_recv().is_ok() {}
            match ui {
                "cinematic" => l.global::<crate::CinematicState>().invoke_activate("page".into()),
                _ => l.global::<crate::OrbitState>().invoke_activate("page".into()),
            }
            let sent: Vec<Command> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
            assert!(sent.iter().any(|c| match c {
                Command::OpenShow(k) => page == "show" && k == "e1",
                Command::OpenMovie(k) => page == "movie" && k == "m1",
                _ => false,
            }), "{ui} {page}: {sent:?}");
        }
    }
    // Leave nothing behind for the next test on this thread.
    apply_for_test(&l, &t, AppEvent::ContinueWatching(SourceKind::Plex, vec![]));
    crate::tv_nav::go_home(&l);
}

#[test]
fn float_library_by_remote() {
    use slint::platform::Key;
    use tvdash_core::models::LibraryShelves;
    let (l, t) = windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    l.global::<Display>().set_dashboard_ui("float".into());
    crate::callbacks::wire(&l, tx.clone());
    super::set_command_sender(tx);
    crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
    let (fs, lib) = (l.global::<crate::FloatState>(), l.global::<Library>());
    let key = |k: Key| crate::tv_nav::key(&l, &slint::SharedString::from(k));
    let ok = || crate::tv_nav::key(&l, "\n");
    let at = || fs.get_page_focus().to_string();
    let shown = || fs.get_lib_posters().row_count();
    let wait = |ms| i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
    let films = |p: &str, n: usize| -> Vec<MediaItem> {
        (0..n).map(|i| item(SourceKind::Plex, &format!("{p}{i}"), &format!("{p} {i:02}"))).collect()
    };
    let mut commands = || std::iter::from_fn(|| rx.try_recv().ok()).collect::<Vec<_>>();

    // Opened before anything is loaded: focus goes to the first poster once it's there.
    for kind in SOURCES {
        send(&l, &t, AppEvent::RecentlyAdded(kind, vec![]));
        send(&l, &t, AppEvent::ContinueWatching(kind, vec![]));
    }
    set_media_tab(&l, "movies");
    crate::tv_nav::switch_tab(&l, crate::shell_tv::Tab::Library);
    apply_for_test(&l, &t, AppEvent::ContinueWatching(SourceKind::Plex, films("m", 24)));
    let shelves = LibraryShelves { recently_released: films("r", 3), total_count: 40, ..Default::default() };
    apply_for_test(&l, &t, AppEvent::LibraryShelves(shelves));
    assert_eq!((at().as_str(), fs.get_lib_title().as_str()), ("poster:m0", "m 00"));
    assert_eq!((shown(), fs.get_lib_see_all()), (9, 24));
    let chips: Vec<_> = fs.get_lib_chips().iter().map(|c| (c.shelf, c.count)).collect();
    assert_eq!(chips, [(0, 24), (2, 3)]);

    // See all keeps the place, going in and out.
    for _ in 0..9 {
        key(Key::RightArrow);
    }
    assert_eq!(at(), "see-all");
    ok();
    assert_eq!((fs.get_lib_all(), shown(), at().as_str()), (true, 24, "poster:m8"));
    key(Key::DownArrow);
    assert_eq!((at().as_str(), fs.get_lib_scroll()), ("poster:m18", 0.0));
    ok();
    assert_eq!(l.global::<crate::TvUi>().get_screen(), "movie");
    assert!(commands().iter().any(|c| matches!(c, Command::OpenMovie(k) if k == "m18")));
    key(Key::Escape);
    assert_eq!((fs.get_lib_all(), at().as_str()), (true, "poster:m18"));
    key(Key::DownArrow);
    assert_eq!((at().as_str(), fs.get_lib_scroll()), ("poster:m23", 248.0));
    key(Key::Escape);
    assert_eq!((fs.get_lib_all(), at().as_str(), fs.get_lib_title().as_str()), (false, "see-all", "m 23"));

    // Focusing a shelf opens it; the pointer has to rest on it.
    key(Key::UpArrow);
    assert_eq!(at(), "chip:0");
    fs.invoke_hover("chip:2".into());
    assert_eq!((at().as_str(), fs.get_lib_shelf()), ("chip:2", 0));
    wait(360);
    assert_eq!((at().as_str(), fs.get_lib_shelf(), shown()), ("chip:2", 2, 3));
    key(Key::LeftArrow);
    assert_eq!((at().as_str(), fs.get_lib_shelf()), ("chip:0", 0));
    key(Key::RightArrow);
    key(Key::DownArrow);
    assert_eq!((at().as_str(), fs.get_lib_title().as_str()), ("poster:r0", "r 00"));
    // Down goes to the dock, Back to the tabs and then Home.
    key(Key::DownArrow);
    assert_eq!((at().as_str(), fs.get_focus_id().as_str()), ("", "dock:library"));
    key(Key::Escape);
    assert_eq!(at(), "poster:r0");
    key(Key::Escape);
    assert_eq!(at(), "tab:movies");
    key(Key::RightArrow);
    key(Key::RightArrow);
    assert_eq!(at(), "tab:browse");

    // Browse all: the picks, then a letter once focus rests on it.
    commands();
    ok();
    let reply = |cmd: &Command, items: Vec<MediaItem>, counts: &[(&str, u32)]| {
        let Command::BrowseLetter { request_id, is_tv, letter, sort, genre } = cmd.clone() else { unreachable!() };
        let letter_counts = counts.iter().map(|(l, n)| (l.to_string(), *n)).collect();
        let e = AppEvent::BrowseItems { request_id, is_tv, letter, sort, genre, items, total: 40, letter_counts };
        apply_for_test(&l, &t, e);
    };
    let mut asked = || commands().into_iter().find(|c| matches!(c, Command::BrowseLetter { .. }));
    assert_eq!((at().as_str(), shown()), ("br:back", 0));
    reply(&asked().unwrap(), films("b", 10), &[("B", 0), ("M", 12)]);
    assert_eq!((at().as_str(), shown()), ("poster:b0", 10));
    assert_eq!(fs.get_lib_line(), "10 random picks, new each visit");
    for _ in 0..5 {
        key(Key::RightArrow);
    }
    assert_eq!(at(), "br:bar");
    key(Key::DownArrow);
    assert_eq!(l.global::<Browse>().get_letter(), 14); // M, past the empty letters
    assert!(asked().is_none());
    wait(260);
    reply(&asked().unwrap(), films("M", 12), &[]);
    assert_eq!((at().as_str(), shown(), fs.get_lib_line().as_str()), ("br:bar", 12, "1 of 12"));
    key(Key::LeftArrow);
    assert_eq!(at(), "poster:M0");
    key(Key::Escape);
    assert_eq!((lib.get_browse_all(), at().as_str()), (false, "tab:browse"));
    key(Key::Escape);
    assert_eq!(l.global::<crate::TvUi>().get_screen(), "home");

    // TV: the bar counts episodes, from the show each one belongs to.
    let mut ep = item(SourceKind::Plex, "e1", "Some Show");
    ep.kind = MediaKind::Episode;
    ep.episode_label = Some("S2 · E5".into());
    ep.extra.show_key = Some("s1".into());
    crate::tv_nav::switch_tab(&l, crate::shell_tv::Tab::Library);
    lib.invoke_set_media_tab("tv".into());
    apply_for_test(&l, &t, AppEvent::ContinueWatching(SourceKind::Plex, vec![ep.clone()]));
    assert!(commands().iter().any(|c| matches!(c, Command::LoadShows(k) if *k == ["s1"])));
    assert_eq!(fs.get_lib_posters().row_data(0).unwrap().progress, 0.0);
    let mut show = item(SourceKind::Plex, "s1", "Some Show");
    show.kind = MediaKind::Series;
    (show.extra.leaf_count, show.extra.viewed_leaf_count) = (Some(20), Some(5));
    apply_for_test(&l, &t, AppEvent::Shows(vec![show]));
    assert_eq!(fs.get_lib_posters().row_data(0).unwrap().progress, 0.25);
    assert_eq!(fs.get_lib_line(), "5 of 20 episodes watched");
    assert_eq!(fs.get_lib_buttons().row_data(0).unwrap().label, "Resume S2 E5");

    // Every button does something: on the landing, in See all and in Browse all.
    assert!(crate::float::press_all(&l) >= 6);
    crate::tv_nav::switch_tab(&l, crate::shell_tv::Tab::Home);
    crate::tv_nav::switch_tab(&l, crate::shell_tv::Tab::Library);
    fs.invoke_activate("tab:browse".into());
    assert!(crate::float::press_all(&l) >= 4);

    // Leave nothing behind for the next test on this thread.
    apply_for_test(&l, &t, AppEvent::ContinueWatching(SourceKind::Plex, vec![]));
    lib.invoke_set_media_tab("movies".into());
    crate::tv_nav::go_home(&l);
}

#[test]
fn float_movie_and_show_by_remote() {
    use slint::platform::Key;
    use tvdash_core::events::{CollectionLink, ExtraItem, ExtraKind, MovieDetail, Person};
    use tvdash_core::models::{EpisodeInfo, SeasonInfo, ShowDetail};
    let (l, t) = windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    l.global::<Display>().set_dashboard_ui("float".into());
    crate::callbacks::wire(&l, tx.clone());
    super::set_command_sender(tx);
    crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
    let (fs, lib) = (l.global::<crate::FloatState>(), l.global::<Library>());
    let key = |k: Key| crate::tv_nav::key(&l, &slint::SharedString::from(k));
    let ok = || crate::tv_nav::key(&l, "\n");
    let at = || fs.get_page_focus().to_string();
    let screen = || l.global::<crate::TvUi>().get_screen().to_string();
    let rows = || fs.get_det_rows().row_count();
    let mut commands = || std::iter::from_fn(|| rx.try_recv().ok()).collect::<Vec<_>>();
    let person = |i: usize| Person { name: format!("Person {i}"), role: "Role".into(), thumb: None };

    // Movie: Back until it's loaded, then Resume.
    crate::tv_nav::switch_tab(&l, crate::shell_tv::Tab::Library);
    lib.invoke_open_movie("m1".into());
    assert_eq!((screen().as_str(), at().as_str(), fs.get_det_back().as_str()), ("movie", "back", "‹ Library"));
    let film = item(SourceKind::Plex, "m1", "Some Film");
    let detail = MovieDetail {
        item: film.clone(),
        summary: "What it is about.".into(),
        year: Some(2013),
        content_rating: Some("PG-13".into()),
        audience_rating: None,
        genres: vec!["Action".into(), "Sci-Fi".into()],
        duration_ms: 146 * 60_000,
        view_offset_ms: 60 * 60_000,
        view_count: 0,
        last_viewed_at: None,
        resolution: Some("4K".into()),
        hdr: None,
        audio: Some("5.1".into()),
        crew: vec![person(0)],
        cast: (1..10).map(person).collect(),
        collections: vec!["Some Films".into()],
        art: None,
        thumb: None,
        primary_extra_key: None,
    };
    apply_for_test(&l, &t, AppEvent::MovieDetail(Box::new(detail.clone())));
    assert_eq!((at().as_str(), rows(), fs.get_det_tabs().row_count()), ("btn:play", 10, 1));
    assert_eq!(fs.get_det_line(), "2013 · PG-13 · 2 h 26 min · Action, Sci-Fi · 4K · 5.1");
    assert!(!fs.get_det_has_collection());

    // The trailer brings its button and a second tab.
    let extra = ExtraItem { item: item(SourceKind::Plex, "x1", "Teaser"), kind: ExtraKind::Trailer, duration_ms: Some(120_000) };
    apply_for_test(&l, &t, AppEvent::MovieExtras { movie_key: "m1".into(), extras: vec![extra.clone()] });
    let link = CollectionLink {
        key: "c1".into(),
        title: "Some Films".into(),
        position: 1,
        total: 5,
        watched: 2,
        next_unwatched: None,
        poster: None,
        first: vec![film],
    };
    commands();
    apply_for_test(&l, &t, AppEvent::MovieCollection { movie_key: "m1".into(), link: Some(link) });
    assert!(commands().iter().any(|c| matches!(c, Command::FetchPosters(p) if p.len() == 1)));
    assert_eq!((fs.get_det_buttons().row_count(), fs.get_det_tabs().row_count()), (3, 2));
    assert_eq!(fs.get_det_collection_note(), "2 of 5 watched");
    for _ in 0..3 {
        key(Key::RightArrow);
    }
    assert_eq!(at(), "row:0");
    for _ in 0..8 {
        key(Key::DownArrow);
    }
    assert_eq!((at().as_str(), fs.get_det_scroll()), ("row:8", 176.0));
    key(Key::LeftArrow);
    assert_eq!(at(), "btn:trailer");
    key(Key::RightArrow);
    assert_eq!(at(), "row:8");
    for _ in 0..9 {
        key(Key::UpArrow);
    }
    assert_eq!((at().as_str(), fs.get_det_scroll()), ("tab:cast", 0.0));
    key(Key::RightArrow);
    assert_eq!((at().as_str(), fs.get_det_tab().as_str(), rows()), ("tab:extras", "extras", 1));
    key(Key::DownArrow);
    ok();
    assert!(commands().iter().any(|c| matches!(c, Command::PlayExtra(k) if k == "x1")));

    // The collection and back again.
    key(Key::LeftArrow);
    key(Key::DownArrow);
    assert_eq!(at(), "collection");
    ok();
    assert_eq!(screen(), "collection");
    assert!(commands().iter().any(|c| matches!(c, Command::OpenCollection(k) if k == "c1")));
    key(Key::Escape);
    assert_eq!((screen().as_str(), at().as_str()), ("movie", "collection"));
    key(Key::Escape);
    assert_eq!(screen(), "library");

    // Every button on a Movie page does something.
    lib.invoke_open_movie("m1".into());
    apply_for_test(&l, &t, AppEvent::MovieDetail(Box::new(detail)));
    assert!(crate::float::press_all(&l) >= 12);
    crate::tv_nav::switch_tab(&l, crate::shell_tv::Tab::Library);

    // Show: the next episode is highlighted with the one before it on top.
    let season = |i: u32| SeasonInfo {
        rating_key: format!("k{i}"),
        index: i,
        title: format!("Season {i}"),
        leaf_count: 12,
        viewed_leaf_count: 0,
        thumb: None,
        summary: None,
        year: None,
    };
    let episode = |s: u32, i: u32| EpisodeInfo {
        rating_key: format!("k{s}e{i}"),
        index: i,
        season_index: s,
        title: format!("Part {i}"),
        summary: None,
        duration_ms: Some(43 * 60_000),
        view_offset_ms: (i == 3).then_some(17 * 60_000),
        view_count: 0,
        thumb: None,
        originally_available_at: None,
    };
    let answer = |s: u32| AppEvent::SeasonEpisodes {
        season_key: format!("k{s}"),
        result: Ok((1..=12).map(|i| episode(s, i)).collect()),
    };
    lib.invoke_open_show("s1".into());
    assert_eq!((screen().as_str(), at().as_str(), fs.get_det_line().as_str()), ("show", "back", "Loading…"));
    let mut show = item(SourceKind::Plex, "s1", "Some Show");
    show.kind = MediaKind::Series;
    let detail = ShowDetail {
        item: show,
        seasons: (0..=3).map(season).collect(),
        up_next_season_key: Some("k2".into()),
        up_next_episode: Some(episode(2, 3)),
    };
    apply_for_test(&l, &t, AppEvent::ShowDetail(Ok(detail)));
    assert_eq!((at().as_str(), fs.get_det_empty().as_str()), ("btn:play", "Loading episodes…"));
    assert_eq!(fs.get_det_buttons().row_data(0).unwrap().label, "Resume S2 E3");
    assert_eq!((fs.get_det_next().as_str(), fs.get_det_note().as_str()), ("S2 E3 · Part 3", "26 min left"));
    assert_eq!(fs.get_det_seasons().row_data(3).unwrap().title, "Specials");
    assert!(commands().iter().any(|c| matches!(c, Command::LoadShowPeople(k) if k == "s1")));
    apply_for_test(&l, &t, answer(2));
    assert_eq!((rows(), fs.get_det_scroll(), fs.get_det_empty().as_str()), (12, 110.0, ""));
    assert!(fs.get_det_rows().row_data(2).unwrap().next);
    key(Key::RightArrow);
    key(Key::RightArrow);
    assert_eq!((at().as_str(), fs.get_det_scroll()), ("row:k2e3", 110.0));

    // A season loads after a rest; an answer for the one before comes too late.
    key(Key::LeftArrow);
    assert_eq!(at(), "season:k2");
    commands();
    key(Key::DownArrow);
    assert_eq!((at().as_str(), fs.get_det_season().as_str()), ("season:k3", "k2"));
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(260));
    assert_eq!((at().as_str(), fs.get_det_season().as_str(), rows()), ("season:k3", "k3", 0));
    assert!(commands().iter().any(|c| matches!(c, Command::LoadSeasonEpisodes(k) if k == "k3")));
    apply_for_test(&l, &t, answer(2));
    assert_eq!(rows(), 0);
    apply_for_test(&l, &t, answer(3));
    assert_eq!((rows(), fs.get_det_scroll()), (12, 0.0));
    // The pointer only highlights a season.
    fs.invoke_hover("season:k1".into());
    assert_eq!((at().as_str(), fs.get_det_season().as_str()), ("season:k1", "k3"));
    key(Key::DownArrow);
    key(Key::DownArrow);
    key(Key::RightArrow);
    assert_eq!(at(), "row:k3e1");
    ok();
    assert!(commands().iter().any(|c| matches!(c, Command::PlayRatingKey { rating_key, resume: false } if rating_key == "k3e1")));

    // Cast and extras come later, each with a tab; focus stays.
    apply_for_test(&l, &t, AppEvent::ShowPeople { show_key: "s1".into(), people: (0..3).map(person).collect() });
    apply_for_test(&l, &t, AppEvent::ShowExtras { show_key: "s1".into(), extras: vec![extra] });
    assert_eq!((at().as_str(), fs.get_det_tabs().row_count(), fs.get_det_season().as_str()), ("row:k3e1", 3, "k3"));
    key(Key::UpArrow);
    assert_eq!(at(), "tab:episodes");
    key(Key::RightArrow);
    assert_eq!((at().as_str(), rows(), fs.get_det_seasons().row_count()), ("tab:cast", 3, 0));
    assert!(crate::float::press_all(&l) >= 6);

    // It failed to load.
    lib.invoke_open_show("s2".into());
    apply_for_test(&l, &t, AppEvent::ShowDetail(Err("no".into())));
    assert_eq!((fs.get_det_tabs().row_count(), fs.get_det_title().as_str()), (0, ""));
    assert!(fs.get_det_line().starts_with("Couldn't load"));
    crate::tv_nav::go_home(&l);
}

#[test]
fn float_collections_by_remote() {
    use slint::platform::Key;
    use tvdash_core::models::{CollectionDetail, CollectionInfo, LibraryShelves};
    let (l, t) = windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    l.global::<Display>().set_dashboard_ui("float".into());
    crate::callbacks::wire(&l, tx.clone());
    super::set_command_sender(tx);
    crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
    let fs = l.global::<crate::FloatState>();
    let key = |k: Key| crate::tv_nav::key(&l, &slint::SharedString::from(k));
    let ok = || crate::tv_nav::key(&l, "\n");
    let at = || fs.get_page_focus().to_string();
    let screen = || l.global::<crate::TvUi>().get_screen().to_string();
    let mut opened = || {
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter_map(|c| match c {
                Command::OpenCollection(k) | Command::OpenMovie(k) => Some(k),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let info = |id: &str, title: &str, n: usize| CollectionInfo {
        rating_key: id.into(),
        title: title.into(),
        child_count: n as u32,
        watched_count: 0,
        smart: false,
        thumb: None,
        summary: None,
        min_year: None,
        max_year: None,
        total_duration_ms: 0,
    };
    // One every 2 years from 1960; the first `seen` are watched.
    let answer = |id: &str, title: &str, n: usize, seen: usize| {
        let items = (0..n)
            .map(|i| {
                let mut m = item(SourceKind::Plex, &format!("{id}m{i}"), &format!("Film {i:02}"));
                m.resume_ms = None;
                m.extra.year = Some(1960 + 2 * i as u32);
                m.extra.view_count = Some(u32::from(i < seen));
                m
            })
            .collect();
        let d = CollectionDetail { collection: info(id, title, n), items, watched_keys: vec![], up_next_key: None };
        apply_for_test(&l, &t, AppEvent::CollectionDetail(Ok(d)));
    };

    // A–Z without the article; the first one loads at once.
    set_media_tab(&l, "movies");
    crate::tv_nav::switch_tab(&l, crate::shell_tv::Tab::Collections);
    let collections = vec![info("b", "The Beta", 14), info("a", "Alpha", 3)];
    apply_for_test(&l, &t, AppEvent::LibraryShelves(LibraryShelves { collections, ..Default::default() }));
    assert_eq!((at().as_str(), fs.get_col_note().as_str()), ("col:a", "2 · A–Z"));
    assert!(opened().contains(&"a".to_string()));
    answer("a", "Alpha", 3, 1);
    assert_eq!(fs.get_col_line(), "3 movies · 1960–1964 · 1 watched");
    assert_eq!(fs.get_col_rows().row_data(1).unwrap().note, "1962 · Up next");

    // The panel keeps its content until the next collection is there, or until focus goes in.
    key(Key::RightArrow);
    assert_eq!((at().as_str(), fs.get_col_title().as_str()), ("col:b", "Alpha"));
    assert!(opened().is_empty());
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(260));
    assert_eq!(opened(), ["b"]);
    key(Key::RightArrow);
    assert_eq!((at().as_str(), fs.get_col_title().as_str(), fs.get_col_rows().row_count()), ("cs:open", "The Beta", 0));
    answer("b", "The Beta", 14, 3);
    assert_eq!((at().as_str(), fs.get_col_rows().row_count(), fs.get_col_row_scroll()), ("cs:open", 14, 204.0));
    key(Key::DownArrow);
    assert_eq!(at(), "movie:bm3");
    key(Key::LeftArrow);
    assert_eq!(at(), "col:b");

    // The page opens on the next movie.
    ok();
    assert_eq!((screen().as_str(), at().as_str()), ("collection", "item:bm3"));
    assert_eq!((fs.get_col_back().as_str(), fs.get_col_note().as_str()), ("‹ Collections", "3 of 14 watched"));
    assert_eq!((fs.get_col_tag().as_str(), fs.get_col_pos().as_str()), ("Up next", "4 of 14"));

    // Decades scroll to their first movie.
    key(Key::UpArrow);
    assert_eq!((at().as_str(), fs.get_col_title().as_str()), ("dec:1960", "Film 03"));
    key(Key::RightArrow);
    assert_eq!((at().as_str(), fs.get_col_title().as_str(), fs.get_col_scroll()), ("dec:1970", "Film 05", 0.0));
    key(Key::RightArrow);
    assert_eq!((at().as_str(), fs.get_col_title().as_str(), fs.get_col_scroll()), ("dec:1980", "Film 10", 274.0));
    assert!(fs.get_col_decades().row_data(2).unwrap().selected);
    key(Key::DownArrow);
    assert_eq!(at(), "item:bm10");
    opened();
    ok();
    assert_eq!((screen().as_str(), opened()), ("movie", vec!["bm10".to_string()]));
    key(Key::Escape);
    assert_eq!((screen().as_str(), at().as_str(), opened()), ("collection", "item:bm10", vec!["b".to_string()]));

    // Hide watched and the order keep the movie in the panel.
    key(Key::UpArrow);
    key(Key::UpArrow);
    key(Key::UpArrow);
    assert_eq!(at(), "back");
    key(Key::RightArrow);
    key(Key::RightArrow);
    ok();
    assert_eq!((at().as_str(), fs.get_col_posters().row_count(), fs.get_col_hide().as_str()), ("hide", 11, "Show watched"));
    assert_eq!((fs.get_col_title().as_str(), fs.get_col_pos().as_str()), ("Film 04", "5 of 14"));
    key(Key::LeftArrow);
    ok();
    assert_eq!((fs.get_col_order().as_str(), fs.get_col_decades().row_count(), fs.get_col_top()), ("Order: A–Z", 0, 130.0));

    // Another collection from a movie's page, then back twice: the first one again.
    answer("a", "Alpha", 3, 1);
    l.global::<Library>().invoke_open_collection("a".into());
    assert_eq!((fs.get_col_heading().as_str(), at().as_str()), ("Alpha", "item:am1"));
    key(Key::Escape);
    assert_eq!((screen().as_str(), fs.get_col_heading().as_str()), ("collection", "The Beta"));
    key(Key::Escape);
    assert_eq!((screen().as_str(), at().as_str()), ("collections", "col:b"));

    // Every button does something, there and on a collection's page.
    assert!(crate::float::press_all(&l) >= 3);
    answer("b", "The Beta", 14, 3);
    l.global::<Library>().invoke_open_collection("b".into());
    assert!(crate::float::press_all(&l) >= 17);

    // Leave nothing behind for the next test on this thread.
    l.global::<Library>().set_collections(Default::default());
    crate::tv_nav::go_home(&l);
}

#[test]
fn settings_by_remote_in_every_dashboard() {
    use slint::platform::Key;
    let (l, _t) = windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    crate::callbacks::wire(&l, tx.clone());
    super::set_command_sender(tx);
    let st = l.global::<crate::SettingsState>();
    let tv = l.global::<crate::TvUi>();
    let key = |k: Key| crate::tv_nav::key(&l, &slint::SharedString::from(k));
    let ok = || crate::tv_nav::key(&l, "\n");
    let at = || st.get_focus_id().to_string();
    let value = |id: &str| st.get_rows().iter().find(|r| r.id == id).map(|r| r.value.to_string()).unwrap_or_default();
    let site = |i: i32, name: &str| crate::SiteRow { index: i, name: name.into(), ..Default::default() };

    for (ui, menu, extra) in [
        ("metro", Key::UpArrow, "x:accent"),
        ("ps5", Key::UpArrow, "x:theme"),
        ("orbit", Key::UpArrow, "x:theme"),
        ("float", Key::DownArrow, "x:theme"),
        ("beam", Key::DownArrow, "x:theme"),
        ("cinematic", Key::UpArrow, "x:accent"),
        // It has one look.
        ("windows", Key::UpArrow, ""),
    ] {
        l.global::<Display>().set_dashboard_ui(ui.into());
        crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
        l.global::<Accounts>().set_sites(slint::ModelRc::new(slint::VecModel::from(vec![site(0, "Netflix"), site(1, "Hulu")])));
        crate::tv_nav::switch_tab(&l, crate::shell_tv::Tab::Settings);
        assert_eq!((at().as_str(), st.get_section().as_str(), st.get_cards().row_count()), ("card:display", "", 8), "{ui}");

        // Every card opens, every option can be reached by ▼, and Back returns to its card.
        for (i, section) in ["display", "accounts", "sites", "sports", "server", "diagnostics", "changelog"].into_iter().enumerate() {
            assert_eq!(at(), format!("card:{section}"), "{ui}");
            ok();
            assert_eq!(st.get_section(), section, "{ui}");
            key(Key::UpArrow);
            let rows = st.get_rows().iter().filter(|r| !r.id.is_empty() && r.kind != "field").map(|r| r.id.to_string()).collect::<Vec<_>>();
            let mut seen = vec![at()];
            for _ in 0..300 {
                if tv.get_bar_focused() {
                    break;
                }
                let before = at();
                key(Key::DownArrow);
                if at() == before {
                    break;
                }
                seen.push(at());
            }
            for id in &rows {
                assert!(seen.contains(id), "{ui} {section}: {id} not in {seen:?}");
            }
            if tv.get_bar_focused() {
                // Down from the last row reaches the bottom menu.
                assert!(matches!(ui, "float" | "beam") && at().is_empty(), "{ui}");
                key(if ui == "beam" { Key::UpArrow } else { Key::Escape });
                assert!(!tv.get_bar_focused());
            }
            key(Key::Escape);
            assert_eq!((at(), st.get_section().as_str()), (format!("card:{section}"), ""), "{ui}");
            key(Key::RightArrow);
            if i == 3 {
                // The second row of cards.
                key(Key::DownArrow);
                for _ in 0..3 {
                    key(Key::LeftArrow);
                }
            }
        }

        // Quit asks first, on Cancel.
        assert_eq!(at(), "card:quit", "{ui}");
        ok();
        if ui == "float" {
            assert!(l.global::<crate::FloatState>().get_quit_open());
        } else {
            assert_eq!((tv.get_confirm_quit(), at().as_str()), (true, "quit:cancel"), "{ui}");
            key(Key::RightArrow);
            assert_eq!(at(), "quit:ok");
            key(Key::LeftArrow);
        }
        ok();
        assert_eq!((tv.get_confirm_quit(), at().as_str()), (false, "card:quit"), "{ui}");
        assert!(!l.global::<crate::FloatState>().get_quit_open());

        // Its own accent, clock, temperature and place, in every one.
        st.invoke_activate("card:display".into());
        if !extra.is_empty() {
            key(Key::DownArrow);
            assert_eq!(at(), extra, "{ui}");
            let before = value(extra);
            ok();
            assert_eq!(at(), extra);
            assert_ne!(value(extra), before, "{ui}: {extra}");
        }
        for id in ["d:time", "wx:units"] {
            if id == "wx:units" {
                key(Key::Escape);
                st.invoke_activate("card:accounts".into());
            }
            let before = value(id);
            st.invoke_activate(id.into());
            assert_ne!(value(id), before, "{ui}: {id}");
        }
        st.invoke_activate("wx:edit".into());
        assert_eq!((at().as_str(), st.get_field()), ("field", true), "{ui}");
        st.set_field_text("Lawrence".into());
        while rx.try_recv().is_ok() {}
        st.invoke_activate(st.get_field_save());
        assert!(matches!(rx.try_recv(), Ok(Command::FindPlace(p)) if p == "Lawrence"), "{ui}");
        // Back closes the field first.
        key(Key::Escape);
        assert_eq!((at().as_str(), st.get_field()), ("wx:edit", false), "{ui}");
        key(Key::Escape);

        // A site keeps focus while it moves.
        st.invoke_activate("card:sites".into());
        key(Key::DownArrow);
        assert_eq!(at(), "site-edit:0");
        key(Key::LeftArrow);
        key(Key::LeftArrow);
        assert_eq!(at(), "site-down:0");
        while rx.try_recv().is_ok() {}
        ok();
        assert!(matches!(rx.try_recv(), Ok(Command::MoveSite { from: 0, to: 1 })));
        assert_eq!(at(), "site-up:1", "{ui}");

        // The picker opens from Display and comes back to the same row.
        key(Key::Escape);
        st.invoke_activate("card:display".into());
        ok();
        assert_eq!(tv.get_screen(), "dashboard_picker", "{ui}");
        key(Key::Escape);
        assert_eq!((tv.get_screen().as_str(), at().as_str()), ("settings", "d:ui"), "{ui}");

        // The dashboard's menu, and back to the card that had focus.
        key(Key::Escape);
        if matches!(ui, "float" | "beam") {
            key(Key::DownArrow);
        }
        let card = at();
        key(menu);
        assert_eq!((tv.get_bar_focused(), at().as_str()), (true, ""), "{ui}");
        key(match ui {
            "float" | "ps5" => Key::Escape,
            "beam" => Key::UpArrow,
            _ => Key::DownArrow,
        });
        assert_eq!((tv.get_bar_focused(), at()), (false, card), "{ui}");

        // Leaving the page closes the section.
        st.invoke_activate("card:server".into());
        crate::tv_nav::go_home(&l);
        crate::tv_nav::switch_tab(&l, crate::shell_tv::Tab::Settings);
        assert_eq!((st.get_section().as_str(), at().as_str()), ("", "card:display"), "{ui}");
        crate::tv_nav::go_home(&l);
    }
    l.global::<Accounts>().set_sites(Default::default());
    set_theme(&l, ThemeMode::Dark);
    l.global::<Display>().set_celsius(false);
    l.global::<Display>().set_h12(false);
}

#[test]
fn settings_stop_asks_twice_and_the_wheel_scrolls() {
    let (l, _t) = windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    crate::callbacks::wire(&l, tx.clone());
    super::set_command_sender(tx);
    l.global::<Display>().set_dashboard_ui("metro".into());
    crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
    let st = l.global::<crate::SettingsState>();
    let srv = l.global::<crate::Server>();
    let stream = |i: i32| crate::ServerStreamRow {
        title: format!("Movie {i}").into(),
        session_id: format!("s{i}").into(),
        ..Default::default()
    };
    srv.set_streams_detail(slint::ModelRc::new(slint::VecModel::from((0..12).map(stream).collect::<Vec<_>>())));
    crate::tv_nav::switch_tab(&l, crate::shell_tv::Tab::Settings);
    st.invoke_activate("card:server".into());
    let label = |id: &str| st.get_buttons().iter().find(|b| b.id == id).map(|b| b.label.to_string()).unwrap_or_default();
    while rx.try_recv().is_ok() {}
    st.invoke_activate("srv:stop:s3".into());
    assert_eq!(label("srv:stop:s3"), "Press again to stop");
    assert!(rx.try_recv().is_err());
    // Somewhere else and back: it asks again.
    st.invoke_hover("srv:stop:s4".into());
    assert_eq!(label("srv:stop:s3"), "Stop");
    st.invoke_activate("srv:stop:s3".into());
    assert!(rx.try_recv().is_err());
    st.invoke_activate("srv:stop:s3".into());
    assert!(rx.try_recv().is_ok());

    // The wheel scrolls without moving focus, one row per notch.
    st.invoke_wheel(4000.0);
    crate::tv_nav::key(&l, &slint::SharedString::from(slint::platform::Key::Escape));
    st.invoke_activate("card:server".into());
    let on = st.get_focus_id();
    assert_eq!(st.get_scroll(), 0.0);
    st.invoke_wheel(-30.0);
    assert_eq!(st.get_scroll(), 0.0);
    st.invoke_wheel(-30.0);
    assert!(st.get_scroll() > 0.0);
    assert_eq!(st.get_focus_id(), on);
    // A refresh leaves it there.
    let scroll = st.get_scroll();
    crate::tv_nav::sync(&l);
    assert_eq!(st.get_scroll(), scroll);
    srv.set_streams_detail(Default::default());
    crate::tv_nav::go_home(&l);
}

/// Windows that `save` can draw to a file.
pub(crate) fn offscreen() -> (LaptopWindow, TvWindow) {
    use slint::platform::{Platform, WindowAdapter, software_renderer::{MinimalSoftwareWindow, RepaintBufferType}};
    use std::rc::Rc;
    struct Offscreen;
    impl Platform for Offscreen {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
            // One per window: tvdash has two.
            let w = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
            w.set_size(slint::PhysicalSize::new(1920, 1080));
            Ok(w)
        }
    }
    slint::platform::set_platform(Box::new(Offscreen)).unwrap();
    make_windows()
}

pub(crate) fn save(l: &LaptopWindow, file: &std::path::Path) {
    for _ in 0..3 {
        slint::platform::update_timers_and_animations();
        std::thread::sleep(Duration::from_millis(150));
    }
    let p = l.window().take_snapshot().unwrap();
    image::save_buffer(file, p.as_bytes(), p.width(), p.height(), image::ExtendedColorType::Rgba8).unwrap();
}

/// Settings as PNGs, drawn offscreen, for a look at every dashboard's colors:
/// SNAP_DIR=/some/dir SNAP_UI=metro tvdash-test-binary --ignored settings_snapshots
#[test]
#[ignore = "writes PNGs to SNAP_DIR; run with --ignored"]
fn settings_snapshots() {
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let ui = std::env::var("SNAP_UI").unwrap_or("metro".into());
    let (l, _t) = offscreen();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    crate::callbacks::wire(&l, tx.clone());
    super::set_command_sender(tx);
    l.global::<Display>().set_dashboard_ui(ui.as_str().into());
    super::display::refresh_dashboard_choices(&l, crate::dashboards::current(&l).info().ui);
    crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
    l.global::<crate::Intro>().set_stage(crate::IntroStage::Done);
    let site = |i: i32, name: &str, hidden: bool| crate::SiteRow {
        index: i,
        name: name.into(),
        url: format!("https://www.{}.example", name.to_lowercase()).into(),
        hidden,
        ..Default::default()
    };
    let sites = ["Netflix", "Hulu", "Max", "Peacock", "Prime", "Tubi", "YouTube", "Paramount", "Apple"];
    let sites = sites.iter().enumerate().map(|(i, n)| site(i as i32, n, i == 2)).collect::<Vec<_>>();
    l.global::<Accounts>().set_sites(slint::ModelRc::new(slint::VecModel::from(sites)));
    let st = l.global::<crate::SettingsState>();
    let key = |k: slint::platform::Key| crate::tv_nav::key(&l, &slint::SharedString::from(k));
    crate::tv_nav::switch_tab(&l, crate::shell_tv::Tab::Settings);
    l.show().unwrap();
    let save = |name: &str| save(&l, &dir.join(format!("{ui}-{name}.png")));
    save("cards");
    st.invoke_activate("card:display".into());
    save("display");
    st.invoke_activate("back".into());
    st.invoke_activate("card:accounts".into());
    st.invoke_activate("wx:edit".into());
    save("accounts");
    key(slint::platform::Key::Escape);
    st.invoke_activate("back".into());
    st.invoke_activate("card:sites".into());
    for _ in 0..8 {
        key(slint::platform::Key::DownArrow);
    }
    save("sites");
    st.invoke_activate("back".into());
    st.invoke_activate("card:sports".into());
    save("sports");
    st.invoke_activate("back".into());
    st.invoke_activate("card:changelog".into());
    save("changelog");
    st.invoke_activate("back".into());
    if ui != "float" {
        st.invoke_activate("card:quit".into());
        save("quit");
    }
}

/// The dashboards' previews as PNGs, in the picker and in the last step of setup:
/// SNAP_DIR=/some/dir tvdash-test-binary --ignored preview_snapshots
#[test]
#[ignore = "writes PNGs to SNAP_DIR; run with --ignored"]
fn preview_snapshots() {
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, _t) = offscreen();
    let ui = crate::dashboards::usable(crate::dashboards::current(&l).info().ui);
    super::display::refresh_dashboard_choices(&l, ui);
    crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
    l.global::<crate::Intro>().set_stage(crate::IntroStage::Done);
    crate::tv_nav::open_dashboard_picker(&l);
    l.show().unwrap();
    save(&l, &dir.join("previews-picker.png"));

    let fr = l.global::<crate::FirstRun>();
    fr.set_dashboards(l.global::<Display>().get_dashboard_choices());
    fr.set_dash_pick(ui.as_str().into());
    fr.set_intro_after_setup(crate::intro::Skin::from(ui).plays_after_setup());
    fr.set_page("look".into());
    fr.set_active(true);
    save(&l, &dir.join("previews-setup.png"));
}

#[test]
fn float_startup_can_be_skipped() {
    use crate::{FloatIntro, Intro, IntroStage, intro};
    use std::time::Instant;
    let (l, _t) = windows();
    l.global::<Display>().set_dashboard_ui("float".into());
    crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
    let stage = || l.global::<Intro>().get_stage();
    let fi = l.global::<FloatIntro>();
    let wait = |ms| i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(ms));
    let at_rest = || {
        assert_eq!(stage(), IntroStage::Done);
        assert!(!fi.get_panel() && !fi.get_dock_hide());
        assert_eq!((fi.get_hero_hide(), fi.get_next_hide(), fi.get_card_hide(), fi.get_art_grow()), (0.0, 0.0, 0.0, 0.0));
        assert!(fi.get_icons().iter().all(|i| (i.dy, i.grow, i.tint, i.hide) == (0.0, 0.0, 0.0, 0.0)));
    };

    // Without Home's data a key can't show Home yet; it's there as soon as the data is.
    intro::start(&l, intro::Skin::Float, &Default::default());
    wait(160);
    assert!(stage() == IntroStage::Logo && fi.get_panel() && fi.get_dock_hide());
    assert!(crate::tv_nav::key(&l, "\n"));
    assert_eq!(stage(), IntroStage::Hold);
    intro::mark_data_ready(&l);
    at_rest();
    // The skipped run's timers don't come back.
    wait(7000);
    wait(7000);
    at_rest();

    // During the logo, with data.
    intro::preview(&l, intro::Skin::Float);
    wait(160);
    assert_eq!(stage(), IntroStage::Logo);
    crate::tv_nav::key(&l, "\n");
    at_rest();

    // During the fold. The bar runs on the real clock, so pretend the logo began, with the data there, earlier.
    let fold = || {
        intro::preview(&l, intro::Skin::Float);
        wait(160);
        intro::with_gate(|g| {
            let mut g = g.borrow_mut();
            g.logo_started = Instant::now().checked_sub(Duration::from_secs(3));
            g.ready_at = g.logo_started;
        });
        wait(2010);
        assert_eq!(stage(), IntroStage::Reveal);
    };
    fold();
    crate::tv_nav::key(&l, "\n");
    at_rest();
    // Or left to finish.
    fold();
    wait(3710);
    at_rest();
}

/// What Sports says while loading, after a failure, and when a day or schedule is empty.
#[test]
fn sports_status_follows_loading_and_errors() {
    let (l, t) = windows();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    crate::callbacks::wire(&l, tx);
    let (sb, sp, st) = (l.global::<Scoreboard>(), l.global::<Sports>(), l.global::<crate::SportsStatus>());
    let scores = || [st.get_scores(), st.get_no_scores(), st.get_scores_error()].map(String::from);
    let schedule = || [st.get_schedule(), st.get_no_schedule(), st.get_schedule_error()].map(String::from);
    let page = |empty: &str| tvdash_core::models::ScoreboardPage { empty_message: empty.into(), ..Default::default() };

    assert_eq!(scores(), ["", "No games on this day", ""]);
    assert_eq!(schedule(), ["", "No competitions scheduled", ""]);

    sb.invoke_load("".into(), "".into(), false);
    assert_eq!(scores(), ["Loading scores…", "Loading scores…", ""]);
    apply_for_test(&l, &t, AppEvent::Scoreboard(Ok(page("Nothing stored."))));
    assert_eq!(scores(), ["", "Nothing stored.", ""]);
    apply_for_test(&l, &t, AppEvent::Scoreboard(Err("query failed".into())));
    assert_eq!(scores(), ["Scores unavailable", "Scores unavailable", "Scores are temporarily unavailable. Please retry."]);
    // Trying again takes the error away.
    sb.invoke_refresh();
    assert_eq!(scores(), ["Loading scores…", "Loading scores…", ""]);

    sp.invoke_load("".into(), 0);
    assert_eq!(schedule(), ["Loading schedule…", "Loading schedule…", ""]);
    apply_for_test(&l, &t, AppEvent::SportsEvents(Err("query failed".into())));
    assert_eq!(schedule(), ["Schedule unavailable", "Schedule unavailable", "query failed"]);
    apply_for_test(&l, &t, AppEvent::SportsEvents(Ok(Default::default())));
    assert_eq!(schedule(), ["", "No competitions scheduled", ""]);
}

/// In every dashboard Home's art is asked for once at the display's size, and the normal one doesn't
/// replace it. The Library's is only asked for where it fills the screen.
#[test]
fn full_screen_art_is_display_sized() {
    let (l, t) = windows();
    l.window().set_size(slint::PhysicalSize::new(3840, 2160));
    crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
    for ui in crate::dashboards::built_in() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        set_command_sender(tx);
        l.global::<Display>().set_dashboard_ui(ui.as_str().into());
        // A title of its own: what was asked for is remembered.
        let id = format!("full-{}", ui.as_str());
        let film = item(SourceKind::Plex, &id, "Film");
        let watching = || send(&l, &t, AppEvent::ContinueWatching(SourceKind::Plex, vec![film.clone()]));
        let mut asked = || {
            std::iter::from_fn(|| rx.try_recv().ok())
                .filter(|c| matches!(c, Command::LoadFullBackdrop { item, width: 3840, height: 2160 } if item.id == id))
                .count()
        };
        watching();
        watching();
        assert_eq!(asked(), 1, "{ui:?}");

        let image = |width: u32| RgbaImage { width, height: 1, pixels: vec![255; width as usize * 4] };
        let shown = || l.global::<crate::HomeState>().get_whats_on().art.size().width;
        let normal = || AppEvent::Backdrop { source: SourceKind::Plex, item_id: id.clone(), image: image(2) };
        send(&l, &t, normal());
        watching();
        assert_eq!(shown(), 2, "{ui:?}");
        send(&l, &t, AppEvent::FullBackdrop { source: SourceKind::Plex, item_id: id.clone(), image: image(4) });
        assert_eq!(shown(), 4, "{ui:?}");
        send(&l, &t, normal());
        watching();
        assert_eq!(shown(), 4, "{ui:?}");
        assert_eq!(asked(), 0, "{ui:?}");
    }
    // Leave nothing behind for the next test on this thread.
    l.window().set_size(slint::PhysicalSize::new(1280, 720));
    send(&l, &t, AppEvent::ContinueWatching(SourceKind::Plex, vec![]));
}

/// Moving on before the art settles fetches nothing large; resting on a title does.
#[test]
fn large_art_waits_until_focus_rests() {
    let (l, _t) = windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    set_command_sender(tx);
    l.window().set_size(slint::PhysicalSize::new(3840, 2160));
    crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
    let wait = |ms| i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
    let mut asked = || {
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter_map(|c| if let Command::LoadFullBackdrop { item, .. } = c { Some(item.id) } else { None })
            .collect::<Vec<_>>()
    };
    for id in ["rest-1", "rest-2"] {
        full_art::rest_on(&l, &item(SourceKind::Plex, id, "Film"));
        wait(200);
    }
    assert!(asked().is_empty());
    // Asking again for the same title doesn't start the wait over.
    full_art::rest_on(&l, &item(SourceKind::Plex, "rest-2", "Film"));
    wait(250);
    assert_eq!(asked(), ["rest-2"]);

    // Two screens: this window is the control panel.
    crate::tv_nav::init(&l, tvdash_core::Layout::Dual);
    full_art::rest_on(&l, &item(SourceKind::Plex, "rest-3", "Film"));
    wait(500);
    assert!(asked().is_empty());
    // Leave nothing behind for the next test on this thread.
    l.window().set_size(slint::PhysicalSize::new(1280, 720));
    crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
}

/// Above 1440p posters are fetched larger, and it's said once each way.
#[test]
fn a_4k_window_asks_for_larger_posters() {
    let (l, _t) = windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
    set_command_sender(tx);
    let mut asked = |w, h| {
        l.window().set_size(slint::PhysicalSize::new(w, h));
        crate::tv_nav::sync(&l);
        crate::tv_nav::sync(&l);
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter_map(|c| if let Command::LargePosters(on) = c { Some(on) } else { None })
            .collect::<Vec<_>>()
    };
    asked(1280, 720);
    assert!(asked(2560, 1440).is_empty());
    assert_eq!(asked(3840, 2160), [true]);
    assert_eq!(asked(1920, 1080), [false]);
}
