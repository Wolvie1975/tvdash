//! Every page by remote, and OK on every button. The same walk also writes pictures.

use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel, platform::Key};
use tvdash_core::events::{AppEvent, CollectionLink, Command, ExtraItem, ExtraKind, MovieDetail, Person};
use tvdash_core::models::{
    CollectionDetail, CollectionInfo, EpisodeInfo, LibraryShelves, MediaKind, SeasonInfo, ShowDetail, SourceKind, WatchHit, WatchTier,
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

/// The hero's art is asked for once at the display's size, and the normal one doesn't replace it.
#[test]
fn full_screen_art_is_display_sized() {
    let (l, t) = fixtures::windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    bridge::set_command_sender(tx);
    bridge::set_tv_layout(&l, true);
    l.window().set_size(slint::PhysicalSize::new(3840, 2160));
    let film = fixtures::item(SourceKind::Plex, "m0", "Film");
    let watching = || apply_for_test(&l, &t, AppEvent::ContinueWatching(SourceKind::Plex, vec![film.clone()]));
    let mut asked = || {
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter_map(|c| match c {
                Command::LoadFullBackdrop { item, width, height } => Some((item.id, width, height)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    // Not for a dashboard that doesn't want it.
    l.global::<Display>().set_dashboard_ui("metro".into());
    watching();
    assert!(asked().is_empty());

    l.global::<Display>().set_dashboard_ui("orbit".into());
    watching();
    watching();
    assert_eq!(asked(), [("m0".to_string(), 3840, 2160)]);

    let image = |width: u32| tvdash_core::models::RgbaImage { width, height: 1, pixels: vec![255; width as usize * 4] };
    let shown = || l.global::<HomeState>().get_whats_on().art.size().width;
    let normal = || AppEvent::Backdrop { source: SourceKind::Plex, item_id: "m0".into(), image: image(2) };
    apply_for_test(&l, &t, normal());
    watching();
    assert_eq!(shown(), 2);
    apply_for_test(&l, &t, AppEvent::FullBackdrop { source: SourceKind::Plex, item_id: "m0".into(), image: image(4) });
    assert_eq!(shown(), 4);
    apply_for_test(&l, &t, normal());
    watching();
    assert_eq!(shown(), 4);
    assert!(asked().is_empty());
}

/// SNAP_DIR=/some/dir tvdash-test-binary --ignored orbit_snapshots
/// SNAP_ONLY=show,search draws only the pictures whose names start with one of these.
#[test]
#[ignore = "writes PNGs to SNAP_DIR; run with --ignored"]
fn orbit_snapshots() {
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, t) = fixtures::offscreen();
    l.global::<Intro>().set_stage(IntroStage::Done);
    l.show().unwrap();
    let only = std::env::var("SNAP_ONLY").unwrap_or_default();
    walk(&l, &t, &|name| {
        if !only.split(',').any(|start| name.starts_with(start)) {
            return;
        }
        // Let what glides arrive.
        std::thread::sleep(Duration::from_millis(280));
        slint::platform::update_timers_and_animations();
        fixtures::save(&l, &dir.join(format!("orbit-{name}.png")));
    });
}

fn walk(l: &LaptopWindow, t: &TvWindow, look: &dyn Fn(&str)) {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    l.global::<Display>().set_dashboard_ui("orbit".into());
    crate::callbacks::wire(l, tx.clone());
    bridge::set_command_sender(tx);
    crate::tv_nav::init(l, tvdash_core::Layout::Tv);
    crate::tv_nav::set_sports_visible(l, true);
    let (st, tv, lib) = (l.global::<OrbitState>(), l.global::<TvUi>(), l.global::<Library>());
    let send = |e| {
        apply_for_test(l, t, e);
        crate::tv_nav::sync(l);
    };
    let key = |k: Key| crate::tv_nav::key(l, &SharedString::from(k));
    let keys = |ks: &[Key]| ks.iter().for_each(|k| assert!(key(*k), "{k:?} on {}", st.get_focus_id()));
    let ok = || assert!(crate::tv_nav::key(l, "\n"));
    let at = || st.get_focus_id().to_string();
    let screen = || tv.get_screen().to_string();
    // Up to where it should be, which can't be further than this.
    let until = |k: Key, id: &str| {
        for _ in 0..60 {
            if at().starts_with(id) {
                return;
            }
            key(k);
        }
        panic!("no {id} from {}", at());
    };
    let mut sent = || std::iter::from_fn(|| rx.try_recv().ok()).collect::<Vec<_>>();
    use Key::{DownArrow as Down, Escape, LeftArrow as Left, RightArrow as Right, UpArrow as Up};
    let film = |i: u32| {
        let mut m = fixtures::item(SourceKind::Plex, &format!("m{i}"), &format!("Film {i:02}"));
        m.extra.year = Some(1960 + i);
        m
    };
    let films = |r: std::ops::Range<u32>| r.map(film).collect::<Vec<_>>();
    let series = |i: u32| {
        let mut m = fixtures::item(SourceKind::Plex, &format!("s{i}"), &format!("Show {i:02}"));
        (m.kind, m.resume_ms) = (MediaKind::Series, None);
        m
    };

    // Home.
    crate::tv_nav::go_home(l);
    bridge::set_media_tab(l, "movies");
    let hs = l.global::<HomeState>();
    let app = |i: i32| AppTile { id: format!("app{i}").into(), name: format!("App {i}").into(), color: slint::Color::from_rgb_u8(40, 60, 90), text_color: slint::Color::from_rgb_u8(255, 255, 255), ..Default::default() };
    send(AppEvent::ContinueWatching(SourceKind::Plex, films(0..12)));
    hs.set_apps_bar(model((0..9).map(app).collect()));
    crate::tv_nav::sync(l);
    assert_eq!((at().as_str(), screen().as_str()), ("play", "home"));
    look("home");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::Play(m) if m.id == "m0")));
    keys(&[Right]);
    assert_eq!(at(), "page");
    ok();
    assert_eq!(screen(), "movie");
    keys(&[Escape]);
    assert_eq!((screen().as_str(), at().as_str()), ("home", "page"));
    keys(&[Down]);
    assert!(at().starts_with("recent:"), "{}", at());
    look("home-recent");
    // Space plays it, OK opens its page.
    sent();
    assert!(crate::tv_nav::key(l, " "));
    assert!(sent().iter().any(|c| matches!(c, Command::Play(_))));
    ok();
    assert_eq!(screen(), "movie");
    keys(&[Escape]);
    until(Right, "app:");
    keys(&[Right, Right]);
    assert_eq!(at(), "app:app2");
    look("home-app");
    keys(&[Escape]);
    assert_eq!(at(), "play");
    keys(&[Left]);
    assert_eq!(at(), "saver");
    keys(&[Right]);
    assert_eq!(at(), "sleep");
    look("home-sleep");
    keys(&[Left]);
    ok();
    assert!(tv.get_ambient());
    keys(&[Escape]);
    assert!(!tv.get_ambient());
    crate::tv_nav::go_home(l);
    assert!(press_all(l) >= 2 + 4 + 4 + 2);
    tv.set_ambient(false);
    l.global::<Dash>().set_screensaver_open(false);
    l.global::<SleepState>().invoke_close_picker();

    // The menu: ▲ goes to it, ▼ goes back to where focus was, ◀ ▶ switch sections.
    crate::tv_nav::go_home(l);
    keys(&[Right, Up]);
    assert_eq!((tv.get_bar_focused(), at().as_str()), (true, ""));
    look("menu");
    keys(&[Down]);
    assert_eq!((tv.get_bar_focused(), at().as_str()), (false, "page"));
    keys(&[Up, Right]);
    assert_eq!((screen().as_str(), tv.get_bar_focused()), ("apps", true));

    // Apps: round the clock face, with the last one played at its right.
    let ap = l.global::<AppsPage>();
    crate::tv_nav::switch_tab(l, Tab::Apps);
    ap.set_apps(model((0..12).map(app).collect()));
    ap.set_has_last_app(true);
    ap.set_last_app_id("app3".into());
    ap.set_last_app_name("App 3".into());
    crate::tv_nav::sync(l);
    assert_eq!(at(), "app:app0");
    look("apps");
    keys(&[Right, Right, Right]);
    assert_eq!(at(), "app:app3");
    keys(&[Right]);
    assert_eq!(at(), "last");
    look("apps-last");
    keys(&[Left, Down, Down, Down]);
    assert_eq!(at(), "app:app6");
    keys(&[Left, Up]);
    assert_eq!(at(), "app:app8");
    look("apps-round");
    assert_eq!(press_all(l), 13);

    // Library: the big circle is about the poster that has focus, or last had it.
    crate::tv_nav::go_home(l);
    send(AppEvent::LibraryShelves(LibraryShelves {
        recently_released: films(20..38), added_this_week: films(40..46), ..Default::default()
    }));
    crate::tv_nav::switch_tab(l, Tab::Library);
    let ll = l.global::<LibraryLanding>();
    let title = || ll.get_focus().rating_key.to_string();
    assert_eq!(at(), "item:m0");
    look("library");
    keys(&[Right, Right]);
    assert_eq!((at().as_str(), title().as_str()), ("item:m2", "m2"));
    keys(&[Up]);
    assert_eq!((at().as_str(), title().as_str()), ("play", "m2"));
    look("library-play");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::Play(m) if m.id == "m2") || matches!(c, Command::PlayRatingKey { rating_key, .. } if rating_key == "m2")));
    until(Right, "page");
    ok();
    assert_eq!((screen().as_str(), at().as_str()), ("movie", "play"));
    keys(&[Escape]);
    assert_eq!((screen().as_str(), at().as_str(), title().as_str()), ("library", "page", "m2"));
    // Another shelf shows its own.
    keys(&[Up]);
    assert_eq!(at(), format!("shelf:{}", ll.get_rail_idx()));
    let was = ll.get_rail_idx();
    keys(&[Right]);
    assert!(ll.get_rail_idx() != was && at() == format!("shelf:{}", ll.get_rail_idx()));
    look("library-shelf");
    keys(&[Down, Down]);
    assert_eq!(at(), format!("item:{}", title()));
    keys(&[Down]);
    assert_eq!(at(), "saver");
    look("library-saver");
    keys(&[Up, Escape]);
    assert_eq!(at(), format!("shelf:{}", ll.get_rail_idx()));
    keys(&[Escape]);
    assert_eq!(at(), "tab:movies");
    look("library-tab");
    keys(&[Escape]);
    assert_eq!(screen(), "home");
    crate::tv_nav::switch_tab(l, Tab::Library);
    ll.invoke_rail_selected(0);
    crate::tv_nav::sync(l);
    st.invoke_activate("tab:browse".into());
    assert_eq!((lib.get_browse_all(), at().as_str()), (true, "tab:browse"));

    // Browse all.
    let answer = |ask: Option<Command>| {
        let Some(Command::BrowseLetter { request_id, is_tv, letter, sort, genre }) = ask else { return };
        let items = if is_tv { (0..10).map(series).collect() } else { films(0..40) };
        let letter_counts = vec![("F".to_owned(), 40), ("S".to_owned(), 3)];
        send(AppEvent::BrowseItems { request_id, is_tv, letter, sort, genre, items, total: 40, letter_counts });
    };
    answer(bridge::request_browse(l));
    let br = l.global::<Browse>();
    look("browse");
    keys(&[Down]);
    assert_eq!(at(), format!("letter:{}", br.get_letter()));
    let was = br.get_letter();
    // To F, which has them all.
    for _ in was..7 {
        keys(&[Down]);
    }
    answer(bridge::request_browse(l));
    assert!(br.get_letter() == 7 && at() == format!("letter:{}", br.get_letter()), "{}", at());
    look("browse-letter");
    keys(&[Right, Right, Down, Down, Down, Down, Down, Down]);
    let item = at();
    assert!(item.starts_with("item:"), "{item}");
    look("browse-list");
    sent();
    ok();
    assert_eq!(screen(), "movie");
    keys(&[Escape]);
    assert_eq!((screen().as_str(), at(), lib.get_browse_all()), ("library", item, true));
    look("browse-back");
    st.invoke_activate("tab:tv".into());
    assert_eq!((lib.get_media_tab().as_str(), lib.get_browse_all(), at().as_str()), ("tv", true, "tab:tv"));
    st.invoke_activate("tab:movies".into());
    answer(bridge::request_browse(l));
    // Back goes to the Library's own page first.
    keys(&[Escape]);
    assert_eq!((screen().as_str(), lib.get_browse_all()), ("library", false));
    lib.invoke_set_browse_all(true);
    answer(bridge::request_browse(l));
    assert!(press_all(l) >= 40 + 5 + 26 + 2);
    tv.set_ambient(false);
    l.global::<Dash>().set_screensaver_open(false);
    l.global::<SleepState>().invoke_close_picker();
    lib.invoke_set_browse_all(false);
    lib.invoke_set_media_tab("movies".into());
    crate::tv_nav::go_home(l);
    crate::tv_nav::switch_tab(l, Tab::Library);
    assert!(press_all(l) >= 6 + 3 + 2 + 2 + 2);
    tv.set_ambient(false);
    l.global::<Dash>().set_screensaver_open(false);
    l.global::<SleepState>().invoke_close_picker();
    // TV's.
    lib.invoke_set_browse_all(false);
    crate::tv_nav::go_home(l);
    lib.invoke_set_media_tab("tv".into());
    send(AppEvent::LibraryShelves(LibraryShelves { is_tv: true, recently_released: (0..9).map(series).collect(), ..Default::default() }));
    crate::tv_nav::switch_tab(l, Tab::Library);
    look("library-tv");
    assert!(press_all(l) >= 3);
    tv.set_ambient(false);
    l.global::<Dash>().set_screensaver_open(false);
    l.global::<SleepState>().invoke_close_picker();
    lib.invoke_set_browse_all(false);
    lib.invoke_set_media_tab("movies".into());

    // A movie: its tabs, collection, cast and extras.
    let person = |i: u32| Person { name: format!("Person {i}"), role: format!("Role {i}"), thumb: None };
    let open_movie = |cast: u32, extras: u32| {
        crate::tv_nav::go_home(l);
        lib.invoke_open_movie("m14".into());
        let detail = MovieDetail {
            item: film(14), summary: "A story about a film.".into(), year: Some(1974), content_rating: None, audience_rating: None,
            genres: vec![], duration_ms: 9_000_000, view_offset_ms: 100_000, view_count: 0, last_viewed_at: None, resolution: None,
            hdr: None, audio: None, crew: vec![person(90), person(91), person(92)], cast: (0..cast).map(person).collect(), collections: vec!["Alpha".into()], art: None,
            thumb: None, primary_extra_key: None,
        };
        let link = CollectionLink {
            key: "c1".into(), title: "Alpha".into(), position: 15, total: 30, watched: 1, next_unwatched: None, poster: None, first: vec![film(0)],
        };
        send(AppEvent::MovieDetail(Box::new(detail)));
        send(AppEvent::MovieCollection { movie_key: "m14".into(), link: Some(link) });
        let extra = |i: u32| ExtraItem { item: film(60 + i), kind: if i == 0 { ExtraKind::Trailer } else { ExtraKind::Interview }, duration_ms: Some(90_000) };
        send(AppEvent::MovieExtras { movie_key: "m14".into(), extras: (0..extras).map(extra).collect() });
    };
    let mp = l.global::<MoviePageState>();
    open_movie(30, 0);
    look("movie-no-extras");
    until(Right, "crew:0");
    keys(&[Up]);
    assert_eq!(at(), "tab:cast");
    assert!(!key(Right));
    open_movie(30, 12);
    assert_eq!((screen().as_str(), at().as_str()), ("movie", "play"));
    look("movie");
    keys(&[Right]);
    assert_eq!(at(), "restart");
    until(Right, "watched");
    sent();
    ok();
    assert!(!sent().is_empty());
    look("movie-watched");
    keys(&[Right]);
    assert_eq!(at(), "crew:0");
    keys(&[Down, Right]);
    for _ in 0..7 {
        key(Down);
    }
    assert_eq!(at(), "cast:29");
    look("movie-cast");
    st.invoke_activate("tab:cast".into());
    keys(&[Right]);
    assert_eq!((at().as_str(), mp.get_tab().as_str()), ("tab:extras", "extras"));
    for _ in 0..12 {
        keys(&[Down]);
    }
    assert_eq!(at(), "extra:m71");
    look("movie-extras");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::PlayExtra(k) if k == "m71")));
    keys(&[Left]);
    assert_eq!(at(), "play");
    keys(&[Up]);
    assert_eq!(at(), "back");
    look("movie-back");
    keys(&[Up]);
    assert!(tv.get_bar_focused());
    keys(&[Down]);
    assert_eq!(at(), "back");
    keys(&[Down, Down]);
    assert_eq!(at(), "collection");
    look("movie-collection");
    let info = |key: &str, title: &str| CollectionInfo {
        rating_key: key.into(), title: title.into(), child_count: 30, watched_count: 1, smart: false, thumb: None, summary: None,
        min_year: None, max_year: None, total_duration_ms: 1000,
    };
    let collection = |next: Option<&str>| {
        let d = CollectionDetail { collection: info("c1", "Alpha"), items: films(0..30), watched_keys: vec!["m0".into()], up_next_key: next.map(String::from) };
        send(AppEvent::CollectionDetail(Ok(d)));
    };

    // The collection opens on that movie.
    ok();
    collection(Some("m1"));
    assert_eq!((screen().as_str(), at().as_str()), ("collection", "item:m14"));
    look("collection-from-movie");
    look("collection-from-movie");
    until(Up, "order:");
    assert_eq!(at(), "order:collection");
    keys(&[Right]);
    ok();
    let col = l.global::<CollectionPageState>();
    assert_eq!((at().as_str(), col.get_order().as_str()), ("order:release", "release"));
    until(Right, "hide");
    let all = col.get_items().row_count();
    ok();
    assert_eq!((at().as_str(), col.get_items().row_count()), ("hide", all - 1));
    look("collection-hide");
    ok();
    until(Left, "back");
    look("collection-back");
    col.invoke_set_order("collection".into());
    keys(&[Escape]);
    assert_eq!((screen().as_str(), at().as_str()), ("movie", "collection"));
    assert!(press_all(l) >= 3 + 3 + 1);
    for tab in ["cast", "extras"] {
        open_movie(30, 12);
        st.invoke_activate(format!("tab:{tab}").into());
        assert!(press_all(l) >= 12);
    }
    mp.invoke_set_tab("overview".into());
    crate::tv_nav::go_home(l);
    lib.invoke_open_collection("c1".into());
    collection(None);
    assert_eq!(at(), "item:m0");
    look("collection");
    for _ in 0..29 {
        keys(&[Down]);
    }
    assert_eq!(at(), "item:m29");
    look("collection-end");
    assert!(press_all(l) >= 4 + 30);
    col.invoke_set_hide_watched(false);
    col.invoke_set_order("collection".into());

    // Collections.
    crate::tv_nav::go_home(l);
    let collections = (0..40).map(|i| info(&format!("c{i}"), &format!("Set {i:02}"))).collect();
    send(AppEvent::LibraryShelves(LibraryShelves { collections, ..Default::default() }));
    crate::tv_nav::switch_tab(l, Tab::Collections);
    assert!(at().starts_with("item:c"), "{}", at());
    look("collections");
    keys(&[Down, Down, Down, Right]);
    let set = at();
    ok();
    assert_eq!(screen(), "collection");
    keys(&[Escape]);
    assert_eq!((screen().as_str(), at()), ("collections", set));
    look("collections-back");
    keys(&[Up, Up, Up]);
    assert!(at().starts_with("item:c"));
    keys(&[Up]);
    assert!(tv.get_bar_focused());
    keys(&[Down]);
    assert_eq!(press_all(l), 40);

    // A show: the seasons are the inner ring, the episodes the outer one.
    let ep = |s: u32, i: u32| EpisodeInfo {
        rating_key: format!("k{s}e{i}"), index: i, season_index: s, title: format!("Part {i}"), summary: Some("It goes on.".into()),
        duration_ms: Some(2_000_000), view_offset_ms: None, view_count: 0, thumb: None, originally_available_at: None,
    };
    let season = |i: u32| SeasonInfo {
        rating_key: format!("k{i}"), index: i, title: format!("Season {i}"), leaf_count: 20, viewed_leaf_count: 0, thumb: None,
        summary: None, year: None,
    };
    let open_show = |n: u32| {
        let next = EpisodeInfo { title: "Long Live the Queen of the Hill".into(), view_offset_ms: Some(500_000), ..ep(2, 9) };
        crate::tv_nav::go_home(l);
        lib.invoke_open_show("s1".into());
        send(AppEvent::ShowDetail(Ok(ShowDetail {
            item: series(1), seasons: (1..=n).map(season).collect(), up_next_season_key: Some("k2".into()), up_next_episode: Some(next),
        })));
    };
    let episodes = |s: u32| {
        send(AppEvent::SeasonEpisodes { season_key: format!("k{s}"), result: Ok((1..=20).map(|i| ep(s, i)).collect()) });
    };
    let sp = l.global::<ShowPageState>();
    open_show(14);
    episodes(2);
    // On the next one to watch.
    assert_eq!((screen().as_str(), at().as_str(), sp.get_focused_episode().rating_key.as_str()), ("show", "ep:k2e9", "k2e9"));
    look("show");
    for _ in 0..11 {
        keys(&[Down]);
    }
    assert_eq!((at().as_str(), sp.get_focused_episode().rating_key.as_str()), ("ep:k2e20", "k2e20"));
    look("show-episodes");
    keys(&[Down, Up]);
    assert_eq!(at(), "ep:k2e20");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::PlayRatingKey { rating_key, .. } if rating_key == "k2e20")));
    keys(&[Left]);
    assert_eq!(at(), "season:k2");
    look("show-season");
    keys(&[Down]);
    assert_eq!(at(), "season:k3");
    // Straight into them, before the wait is over.
    keys(&[Right]);
    assert!(sent().iter().any(|c| matches!(c, Command::LoadSeasonEpisodes(k) if k == "k3")));
    episodes(3);
    assert_eq!((at().as_str(), sp.get_selected_season().as_str()), ("ep:k3e1", "k3"));
    look("show-entered");
    keys(&[Left, Left]);
    assert_eq!(at(), "play");
    look("show-play");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::PlayRatingKey { rating_key, resume: true } if rating_key == "k2e9")));
    keys(&[Right]);
    assert_eq!(at(), "restart");
    keys(&[Up]);
    assert_eq!(at(), "back");
    ok();
    assert_eq!(screen(), "home");
    open_show(4);
    episodes(2);
    assert!(press_all(l) >= 2 + 20 + 4);

    // Information has nothing to press without a leaf. ▲ goes to the menu.
    crate::tv_nav::switch_tab(l, Tab::Information);
    keys(&[Up]);
    assert!(tv.get_bar_focused());
    look("info");
    keys(&[Down]);

    // Scoreboard: starts on the first game.
    let side = |n: &str| ScoreSide { short: n.into(), full: n.into(), total: "3".into(), ..Default::default() };
    let game = |i: i32| ScoreCard {
        event_id: format!("g{i}").into(), league: "NFL".into(), status: "Q3".into(), home: side(&format!("Home {i}")),
        away: side(&format!("Away {i}")), game_url: if i == 2 { "".into() } else { format!("https://x/{i}").into() }, ..Default::default()
    };
    let (sb, sports) = (l.global::<Scoreboard>(), l.global::<Sports>());
    let league = |i: i32| ScoreboardChoiceData { label: format!("LG{i}").into(), value: format!("l{i}").into(), ..Default::default() };
    crate::tv_nav::go_home(l);
    sb.set_choices(model((0..10).map(league).collect()));
    sb.set_show("l1".into());
    sb.set_is_today(true);
    tv.set_sports_tab("scoreboard".into());
    crate::tv_nav::switch_tab(l, Tab::Sports);
    sb.set_live_cards(model((0..3).map(game).collect()));
    sb.set_upcoming_cards(model((3..13).map(game).collect()));
    sb.set_final_cards(model((13..18).map(game).collect()));
    super::orbit_ring::refresh(l);
    crate::tv_nav::sync(l);
    assert_eq!(at(), "game");
    let board = l.global::<OrbitSportsState>();
    let centre = || super::orbit_ring::centre(l).unwrap().key.to_string();
    look("scoreboard");
    let was = centre();
    keys(&[Down]);
    assert!(at() == "game" && centre() != was);
    look("scoreboard-turned");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::OpenUrl { .. })));
    assert!(key(Right));
    assert!(at().starts_with("first:") || at().starts_with("second:"), "{}", at());
    look("scoreboard-list");
    until(Down, "second:");
    keys(&[Left, Left]);
    assert_eq!(at(), "league:l1");
    look("scoreboard-league");
    keys(&[Down]);
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::LoadScoreboard { show, .. } if show == "l2")));
    sb.set_show("l2".into());
    sb.set_loading(false);
    until(Up, "tab:scoreboard");
    keys(&[Right, Right]);
    assert_eq!(at(), "day:prev");
    look("scoreboard-day");
    keys(&[Up]);
    assert!(tv.get_bar_focused());
    crate::tv_nav::go_home(l);
    crate::tv_nav::switch_tab(l, Tab::Sports);
    crate::tv_nav::sync(l);
    // Back: the filter, all leagues, the menu.
    assert_eq!(at(), "game");
    keys(&[Escape]);
    assert_eq!(at(), "league:l2");
    keys(&[Escape]);
    assert_eq!(at(), "league:l0");
    keys(&[Escape]);
    assert!(tv.get_bar_focused());
    assert!(press_all(l) >= 1 + 7 + 10);
    sb.set_loading(false);

    // Competitions: a game's links are below it.
    let row = |kind: &str, i: i32, stream: &str, stats: &str| SportsRowData {
        game_id: i,
        kind: kind.into(), header_text: "Saturday".into(), away_name: format!("Away {i}").into(), home_name: format!("Home {i}").into(),
        time_text: "11 AM".into(), stream_url: stream.into(), stats_url: stats.into(), ..Default::default()
    };
    let mut rows = vec![row("day", 0, "", ""), row("league", 0, "", ""), row("game", 1, "https://a", "https://b"), row("game", 2, "", "")];
    rows.extend((3..17).map(|i| row("game", i, "https://c", "")));
    crate::tv_nav::go_home(l);
    crate::tv_nav::switch_tab(l, Tab::Sports);
    sports.set_choices(model(vec![SportsChoiceData { label: "All".into(), value: "".into(), ..Default::default() }]));
    st.invoke_activate("tab:competitions".into());
    sports.set_rows(model(rows));
    sports.set_loading(false);
    sports.set_total_pages(2);
    super::orbit_ring::refresh(l);
    crate::tv_nav::sync(l);
    assert_eq!((tv.get_sports_tab().as_str(), at().as_str()), ("competitions", "tab:competitions"));
    keys(&[Down, Right]);
    assert_eq!(at(), "game");
    look("events");
    for _ in 0..20 {
        if board.get_actions().row_count() == 2 {
            break;
        }
        keys(&[Down]);
    }
    keys(&[Right, Right]);
    assert_eq!(at(), "link:1");
    look("events-link");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::OpenUrl { url, .. } if url == "https://b")));
    keys(&[Right]);
    assert!(at().starts_with("first:") || at().starts_with("second:"), "{}", at());
    look("events-list");
    assert!(press_all(l) >= 6);
    tv.set_sports_tab("scoreboard".into());
    sports.set_total_pages(1);
    sports.set_loading(false);

    // Search: the keys, then the results.
    crate::tv_nav::go_home(l);
    crate::tv_nav::go_search(l);
    let w = l.global::<Watch>();
    w.set_query("".into());
    assert_eq!((screen().as_str(), at().as_str()), ("search", "key:a"));
    ok();
    keys(&[Right, Right]);
    ok();
    assert!(crate::tv_nav::key(l, "7"));
    assert_eq!(w.get_query(), "ac7");
    for id in ["space", "space"] {
        st.invoke_activate(id.into());
    }
    assert_eq!(w.get_query(), "ac7 ");
    for id in ["delete", "delete"] {
        st.invoke_activate(id.into());
    }
    assert_eq!(w.get_query(), "ac");
    let hit = |i: u32, tier: WatchTier| WatchHit {
        tmdb_id: i, is_tv: i % 2 == 1, title: format!("Title {i}"), year: Some(1990), overview: "About it.".into(), tier,
        services: vec![(0, "Netflix".into())], elsewhere: vec![], library: (tier == WatchTier::Library).then(|| series(1)), link: Some("https://t".into()),
    };
    let found = || {
        w.invoke_search("ac".into());
        let hits = (0..14).map(|i| hit(i, if i < 4 { WatchTier::Library } else if i < 8 { WatchTier::Included } else { WatchTier::CostsExtra }));
        send(AppEvent::WatchResults { query: "ac".into(), hits: hits.collect(), error: None });
    };
    found();
    assert_eq!(at(), "delete");
    look("search");
    keys(&[Right, Right]);
    assert!(at().contains(':'), "{}", at());
    for _ in 0..14 {
        key(Down);
    }
    let result = at();
    assert!(result.starts_with("extra:"), "{result}");
    look("search-results");
    until(Up, "lib:movie:0");
    look("search-top");
    st.invoke_hover(result.as_str().into());
    ok();
    assert_eq!((w.get_detail_open(), at().as_str()), (true, "action:0"));
    look("search-detail");
    until(Right, "close");
    ok();
    assert_eq!((w.get_detail_open(), at()), (false, result.clone()));
    ok();
    keys(&[Escape]);
    assert_eq!((w.get_detail_open(), at(), screen().as_str()), (false, result, "search"));
    keys(&[Left]);
    assert_eq!(at(), "key:f");
    st.invoke_hover("clear".into());
    look("search-clear");
    assert!(press_all(l) >= 36 + 3 + 14);
    // "Show in Library" opens the show.
    crate::tv_nav::go_home(l);
    crate::tv_nav::go_search(l);
    found();
    st.invoke_activate("lib:tv:3".into());
    assert_eq!((w.get_detail_open(), at().as_str()), (true, "action:0"));
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::OpenShow(k) if k == "s1")));
    assert_eq!((w.get_detail_open(), screen().as_str()), (false, "show"));
    keys(&[Escape]);
    assert_eq!(screen(), "search");
    // A person's titles start on the first one.
    open_movie(3, 0);
    st.invoke_activate("tab:cast".into());
    keys(&[Down, Down]);
    assert_eq!(at(), "cast:0");
    ok();
    assert_eq!(screen(), "search");
    found();
    assert_eq!(at(), "lib:movie:0");
    look("search-person");
    keys(&[Escape]);
    assert_eq!((screen().as_str(), at().as_str()), ("movie", "cast:0"));

    // The mouse moves the same focus, and clicks do the same as OK.
    crate::tv_nav::go_home(l);
    crate::tv_nav::switch_tab(l, Tab::Collections);
    st.invoke_hover("item:c5".into());
    assert_eq!(at(), "item:c5");
    st.invoke_activate("item:c3".into());
    assert_eq!(screen(), "collection");
    st.invoke_activate("back".into());
    assert_eq!((screen().as_str(), at().as_str()), ("collections", "item:c3"));
    st.invoke_hover("nothing".into());
    assert_eq!(at(), "item:c3");

    // Leave nothing behind for the next test on this thread.
    send(AppEvent::ContinueWatching(SourceKind::Plex, vec![]));
    crate::tv_nav::go_home(l);
    look("home-empty");
    lib.set_collections(Default::default());
    bridge::set_media_tab(l, "movies");
    w.set_query("".into());
    crate::tv_nav::go_home(l);
    // Timers that are still running would change the next test.
    if std::env::var_os("SNAP_DIR").is_none() {
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(400));
    }
}
