//! Every page by remote, and OK on every button. The same walk also writes pictures.

use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel, platform::Key};
use tvdash_core::events::{AppEvent, CollectionLink, Command, MovieDetail};
use tvdash_core::models::{
    CollectionDetail, CollectionInfo, EpisodeInfo, LibraryShelves, MediaKind, SeasonInfo, ShowDetail, SourceKind,
};

use super::press_all;
use crate::bridge::{self, apply_for_test, tests as fixtures};
use crate::shell_tv::Tab;
use crate::*;

fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

#[test]
fn by_remote() {
    let (l, t) = fixtures::windows();
    walk(&l, &t, &|_| {});
}

/// SNAP_DIR=/some/dir tvdash-test-binary --ignored cinematic_snapshots
#[test]
#[ignore = "writes PNGs to SNAP_DIR; run with --ignored"]
fn cinematic_snapshots() {
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, t) = fixtures::offscreen();
    l.global::<Intro>().set_stage(IntroStage::Done);
    l.show().unwrap();
    walk(&l, &t, &|name| fixtures::save(&l, &dir.join(format!("cine-{name}.png"))));
}

fn walk(l: &LaptopWindow, t: &TvWindow, look: &dyn Fn(&str)) {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    l.global::<Display>().set_dashboard_ui("cinematic".into());
    crate::callbacks::wire(l, tx.clone());
    bridge::set_command_sender(tx);
    crate::tv_nav::init(l, tvdash_core::Layout::Tv);
    crate::tv_nav::set_sports_visible(l, true);
    let (cs, tv, lib) = (l.global::<CinematicState>(), l.global::<TvUi>(), l.global::<Library>());
    let send = |e| apply_for_test(l, t, e);
    let key = |k: Key| crate::tv_nav::key(l, &SharedString::from(k));
    let keys = |ks: &[Key]| ks.iter().for_each(|k| assert!(key(*k), "{k:?}"));
    let ok = || assert!(crate::tv_nav::key(l, "\n"));
    // The focused button, or "#n" for item n of the list.
    let at = || {
        if cs.get_list_focus() { format!("#{}", cs.get_sel()) } else { cs.get_focus_id().to_string() }
    };
    let screen = || tv.get_screen().to_string();
    let mut sent = || std::iter::from_fn(|| rx.try_recv().ok()).collect::<Vec<_>>();
    use Key::{DownArrow as Down, Escape, LeftArrow as Left, RightArrow as Right, UpArrow as Up};
    let film = |i: u32| {
        let mut m = fixtures::item(SourceKind::Plex, &format!("m{i}"), &format!("Film {i:02}"));
        m.extra.year = Some(1960 + i);
        m
    };
    let films = |n: u32| (0..n).map(film).collect::<Vec<_>>();

    // Home: buttons, then the line below them. The weather isn't there without weather.
    crate::tv_nav::go_home(l);
    bridge::set_media_tab(l, "movies");
    send(AppEvent::ContinueWatching(SourceKind::Plex, films(12)));
    l.global::<Dash>().set_weather_on(false);
    crate::tv_nav::sync(l);
    assert_eq!((at().as_str(), screen().as_str()), ("play", "home"));
    look("home");
    let dash = l.global::<Dash>();
    dash.set_weather_on(true);
    dash.set_weather_temp("41°".into());
    dash.set_weather_condition("Cloudy".into());
    let info = l.global::<InfoState>();
    info.set_leaf_state("idle".into());
    info.set_leaf_centre("82%".into());
    crate::tv_nav::sync(l);
    keys(&[Right]);
    assert_eq!(at(), "page");
    keys(&[Left, Down]);
    assert_eq!(at(), "weather");
    keys(&[Right]);
    assert_eq!(at(), "leaf");
    look("home-leaf");
    ok();
    assert_eq!(screen(), "info");
    crate::tv_nav::go_home(l);
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::Play(m) if m.id == "m0")));
    assert!(press_all(l) >= 4);

    // The menu: ▲ goes there, ◀ ▶ change the page, ▼ comes back.
    crate::tv_nav::go_home(l);
    keys(&[Up]);
    assert_eq!((tv.get_bar_focused(), at().as_str()), (true, ""));
    keys(&[Right, Down]);
    assert_eq!((screen().as_str(), tv.get_bar_focused()), ("library", false));

    // Library: posters, Play and Details for the one that's selected, tabs.
    assert_eq!(at(), "#0");
    keys(&[Right, Right]);
    assert_eq!(at(), "#2");
    look("library");
    keys(&[Up, Left]);
    assert_eq!((at().as_str(), cs.get_sel()), ("play", 2));
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::PlayRatingKey { rating_key, resume: true } if rating_key == "m2")));
    keys(&[Right]);
    look("library-details");
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::OpenMovie(k) if k == "m2")));
    assert_eq!((screen().as_str(), at().as_str()), ("movie", "play"));
    keys(&[Escape]);
    assert_eq!((screen().as_str(), at().as_str(), cs.get_sel()), ("library", "page", 2));
    keys(&[Down]);
    assert_eq!(at(), "#2");
    // The list grows above it: still the same movie.
    let mut more = films(12);
    more.insert(0, film(40));
    send(AppEvent::ContinueWatching(SourceKind::Plex, more));
    send(AppEvent::ContinueWatching(SourceKind::Plex, films(12)));
    assert_eq!(at(), "#2");
    keys(&[Up, Up]);
    assert_eq!(at(), "tab:movies");
    look("library-tab");
    assert!(press_all(l) >= 9);
    lib.invoke_set_browse_all(false);
    lib.invoke_set_media_tab("movies".into());

    // Browse all.
    crate::tv_nav::go_home(l);
    crate::tv_nav::switch_tab(l, Tab::Library);
    cs.invoke_activate("tab:browse".into());
    assert_eq!((lib.get_browse_all(), at().as_str()), (true, "tab:browse"));
    let answer = |ask: Option<Command>| {
        let Some(Command::BrowseLetter { request_id, is_tv, letter, sort, genre }) = ask else { return };
        let letter_counts = ('A'..='Z').map(|c| (c.to_string(), u32::from(c != 'B') * 40)).collect();
        send(AppEvent::BrowseItems { request_id, is_tv, letter, sort, genre, items: films(40), total: 40, letter_counts });
    };
    answer(sent().into_iter().rev().find(|c| matches!(c, Command::BrowseLetter { .. })));
    // "All" is 10 picks; a letter has everything.
    assert_eq!(l.global::<Browse>().get_items().row_count(), 10);
    cs.invoke_activate("letter:7".into());
    answer(bridge::request_browse(l));
    assert_eq!((at().as_str(), l.global::<Browse>().get_items().row_count()), ("letter:7", 40));
    keys(&[Up]);
    assert_eq!(at(), "tab:browse");
    keys(&[Right]);
    assert_eq!(at(), "#0");
    for _ in 0..20 {
        keys(&[Down]);
    }
    assert_eq!(at(), "#20");
    look("browse");
    keys(&[Left]);
    assert_eq!((at().as_str(), cs.get_sel()), ("play", 20));
    keys(&[Up]);
    assert_eq!(at(), "letter:7");
    look("browse-letter");
    keys(&[Down, Right]);
    assert_eq!(at(), "#20");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::OpenMovie(k) if k == "m20")));
    keys(&[Escape]);
    assert_eq!(at(), "#20");
    assert!(press_all(l) >= 40 + 1 + 26);
    lib.invoke_set_browse_all(false);
    lib.invoke_set_media_tab("movies".into());

    // A movie, and its collection, which opens on it.
    let open_movie = || {
        crate::tv_nav::go_home(l);
        lib.invoke_open_movie("m14".into());
        let detail = MovieDetail {
            item: film(14), summary: "A story about a film.".into(), year: Some(1974), content_rating: None, audience_rating: None,
            genres: vec![], duration_ms: 9_000_000, view_offset_ms: 100_000, view_count: 0, last_viewed_at: None, resolution: None,
            hdr: None, audio: None, crew: vec![], cast: vec![], collections: vec!["Alpha".into()], art: None, thumb: None,
            primary_extra_key: None,
        };
        let link = CollectionLink {
            key: "c1".into(), title: "Alpha".into(), position: 15, total: 30, watched: 1, next_unwatched: None, poster: None, first: vec![film(0)],
        };
        send(AppEvent::MovieDetail(Box::new(detail)));
        send(AppEvent::MovieCollection { movie_key: "m14".into(), link: Some(link) });
    };
    open_movie();
    assert_eq!(at(), "play");
    keys(&[Right]);
    assert_eq!(at(), "restart");
    keys(&[Up]);
    assert_eq!(at(), "back");
    look("movie-back");
    // There's no menu above it.
    key(Up);
    assert_eq!((at().as_str(), tv.get_bar_focused()), ("back", false));
    keys(&[Down, Down]);
    assert_eq!(at(), "collection");
    look("movie-collection");
    let info = |key: &str, title: &str| CollectionInfo {
        rating_key: key.into(), title: title.into(), child_count: 30, watched_count: 1, smart: false, thumb: None, summary: None,
        min_year: None, max_year: None, total_duration_ms: 1000,
    };
    let collection = || {
        let d = CollectionDetail { collection: info("c1", "Alpha"), items: films(30), watched_keys: vec!["m0".into()], up_next_key: Some("m1".into()) };
        send(AppEvent::CollectionDetail(Ok(d)));
    };
    ok();
    collection();
    assert_eq!((screen().as_str(), at().as_str()), ("collection", "#14"));
    look("collection-from-movie");
    cs.invoke_hover("order".into());
    assert_eq!((at().as_str(), cs.get_sel()), ("order", 14));
    // Back to its first movie stays there, instead of going to the one it was opened from.
    cs.invoke_hover_item(0);
    ok();
    assert_eq!(screen(), "movie");
    keys(&[Escape]);
    assert_eq!((screen().as_str(), at().as_str()), ("collection", "#0"));
    cs.invoke_hover_item(14);
    keys(&[Up, Up, Up]);
    assert_eq!((at().as_str(), cs.get_sel()), ("play", 0));
    keys(&[Right]);
    assert_eq!(at(), "order");
    look("collection-order");
    let col = l.global::<CollectionPageState>();
    ok();
    let first = col.get_order();
    ok();
    assert_ne!(first, col.get_order());
    assert_eq!(at(), "order");
    keys(&[Left]);
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::OpenMovie(k) if k == "m1")));
    assert_eq!(screen(), "movie");
    open_movie();
    assert_eq!(press_all(l), 4);
    crate::tv_nav::go_home(l);
    lib.invoke_open_collection("c1".into());
    collection();
    assert_eq!(at(), "#0");
    assert!(press_all(l) >= 33);

    // Collections.
    crate::tv_nav::go_home(l);
    let collections = (0..20).map(|i| info(&format!("c{i}"), &format!("Set {i:02}"))).collect();
    send(AppEvent::LibraryShelves(LibraryShelves { collections, ..Default::default() }));
    crate::tv_nav::switch_tab(l, Tab::Collections);
    assert_eq!(at(), "#0");
    keys(&[Down, Right]);
    assert_eq!(at(), "#8");
    look("collections");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::OpenCollection(_))));
    assert_eq!(screen(), "collection");
    keys(&[Escape]);
    assert_eq!((screen().as_str(), at().as_str()), ("collections", "#8"));
    assert_eq!(press_all(l), 20);

    // A show starts on the next episode; ◀ ▶ along the seasons show theirs.
    let ep = |s: u32, i: u32| EpisodeInfo {
        rating_key: format!("k{s}e{i}"), index: i, season_index: s, title: format!("Part {i}"), summary: Some("It goes on.".into()),
        duration_ms: Some(2_000_000), view_offset_ms: None, view_count: 0, thumb: None, originally_available_at: None,
    };
    let season = |i: u32| SeasonInfo {
        rating_key: format!("k{i}"), index: i, title: format!("Season {i}"), leaf_count: 12, viewed_leaf_count: 0, thumb: None,
        summary: None, year: None,
    };
    let mut show = fixtures::item(SourceKind::Plex, "s1", "Some Show");
    show.kind = MediaKind::Series;
    crate::tv_nav::go_home(l);
    lib.invoke_open_show("s1".into());
    send(AppEvent::ShowDetail(Ok(ShowDetail {
        item: show, seasons: (1..=14).map(season).collect(), up_next_season_key: Some("k2".into()), up_next_episode: Some(ep(2, 9)),
    })));
    let episodes = |s: u32| {
        send(AppEvent::SeasonEpisodes { season_key: format!("k{s}"), result: Ok((1..=12).map(|i| ep(s, i)).collect()) });
    };
    episodes(2);
    assert_eq!((screen().as_str(), at().as_str()), ("show", "#8"));
    look("show");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::PlayRatingKey { rating_key, resume: true } if rating_key == "k2e9")));
    for _ in 0..9 {
        keys(&[Up]);
    }
    assert_eq!(at(), "season:k2");
    sent();
    keys(&[Right]);
    assert_eq!(at(), "season:k3");
    assert!(sent().iter().any(|c| matches!(c, Command::LoadSeasonEpisodes(k) if k == "k3")));
    episodes(3);
    assert_eq!((at().as_str(), cs.get_sel()), ("season:k3", 0));
    for _ in 0..11 {
        keys(&[Right]);
    }
    assert_eq!(at(), "season:k14");
    assert!(!key(Right));
    episodes(14);
    look("show-seasons");
    keys(&[Up]);
    assert_eq!(at(), "play");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::PlayRatingKey { rating_key, resume: true } if rating_key == "k2e9")));
    keys(&[Up]);
    assert_eq!(at(), "back");
    keys(&[Down, Down, Down]);
    assert_eq!(at(), "#0");
    assert!(press_all(l) >= 1 + 1 + 14);

    // Apps: the list on the right, Open and Add site on the left.
    crate::tv_nav::go_home(l);
    crate::tv_nav::switch_tab(l, Tab::Apps);
    assert_eq!(at(), "#0");
    keys(&[Down]);
    look("apps");
    keys(&[Left]);
    assert_eq!((at().as_str(), cs.get_sel()), ("play", 1));
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::OpenSite(_))));
    keys(&[Right]);
    assert_eq!(at(), "add");
    look("apps-add");
    keys(&[Right]);
    assert_eq!(at(), "#1");
    assert_eq!(press_all(l), 4);
    l.global::<SiteEditor>().set_open(false);

    // Information has nothing to press, unless there is no weather.
    let info = l.global::<InfoState>();
    info.set_has_weather(true);
    crate::tv_nav::switch_tab(l, Tab::Information);
    assert_eq!(at(), "");
    keys(&[Up]);
    assert!(tv.get_bar_focused());
    keys(&[Down]);
    info.set_has_weather(false);
    crate::tv_nav::switch_tab(l, Tab::Information);
    assert_eq!(at(), "retry");
    look("info-retry");
    assert_eq!(press_all(l), 1);

    // Sports: several live games are a list.
    let side = |n: &str| ScoreSide { short: n.into(), full: n.into(), total: "3".into(), ..Default::default() };
    let game = |i: i32| ScoreCard {
        event_id: format!("g{i}").into(), league: "NFL".into(), status: "Q3".into(), home: side(&format!("Home {i}")),
        away: side(&format!("Away {i}")), game_url: if i == 2 { "".into() } else { format!("https://x/{i}").into() }, ..Default::default()
    };
    let (sb, sp) = (l.global::<Scoreboard>(), l.global::<Sports>());
    let league = |i: i32| ScoreboardChoiceData { label: format!("League number {i}").into(), value: format!("l{i}").into(), ..Default::default() };
    sb.set_live_cards(model((0..3).map(game).collect()));
    sb.set_choices(model((0..18).map(league).collect()));
    sb.set_show("l1".into());
    tv.set_sports_tab("scoreboard".into());
    crate::tv_nav::switch_tab(l, Tab::Sports);
    assert_eq!(at(), "#0");
    keys(&[Down, Left]);
    assert_eq!((at().as_str(), cs.get_sel()), ("play", 1));
    look("sports-details");
    keys(&[Right, Down]);
    assert_eq!(at(), "#2");
    keys(&[Down]);
    assert_eq!(at(), "filter:l1");
    for _ in 0..16 {
        keys(&[Right]);
    }
    assert_eq!(at(), "filter:l17");
    look("sports-filter");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::LoadScoreboard { show, .. } if show == "l17")));
    sb.set_loading(false);
    let event = |i: i32| SportsGameRow {
        day: "Sat".into(), time: "11 AM".into(), league: "Golf".into(), matchup: format!("Open {i}").into(), place: "".into(), location: "".into(),
        url: "https://x".into(),
    };
    sp.set_games(model((0..12).map(event).collect()));
    sp.set_choices(model(vec![SportsChoiceData { label: "All".into(), value: "".into(), ..Default::default() }]));
    cs.invoke_activate("tab:competitions".into());
    assert_eq!(at(), "tab:competitions");
    keys(&[Right]);
    for _ in 0..11 {
        keys(&[Down]);
    }
    assert_eq!(at(), "#11");
    look("sports-events");
    keys(&[Down]);
    assert_eq!(at(), "filter:");
    assert!(press_all(l) >= 12 + 1 + 2 + 1);
    cs.invoke_activate("tab:scoreboard".into());
    assert!(press_all(l) >= 3 + 2 + 18);

    // The mouse moves the same focus, and clicks do the same as OK.
    crate::tv_nav::go_home(l);
    crate::tv_nav::switch_tab(l, Tab::Collections);
    cs.invoke_hover_item(5);
    assert_eq!((at().as_str(), tv.get_focused_tile()), ("#5", 5));
    keys(&[Right]);
    assert_eq!(at(), "#6");
    cs.invoke_activate_item(3);
    assert_eq!(screen(), "collection");
    cs.invoke_hover("back".into());
    assert_eq!(at(), "back");
    cs.invoke_activate("back".into());
    assert_eq!((screen().as_str(), at().as_str()), ("collections", "#3"));
    cs.invoke_hover_item(99);
    assert_eq!(at(), "#3");

    // Leave nothing behind for the next test on this thread.
    lib.set_collections(Default::default());
    send(AppEvent::ContinueWatching(SourceKind::Plex, vec![]));
    bridge::set_media_tab(l, "movies");
    tv.set_sports_tab("scoreboard".into());
    crate::tv_nav::go_home(l);
    let_timers_end();
}

/// Timers that are still running would change the next test.
fn let_timers_end() {
    if std::env::var_os("SNAP_DIR").is_none() {
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(400));
    }
}
