//! Every page by remote, and OK on every button. The same walk also writes pictures.

use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel, platform::Key};
use tvdash_core::events::{AppEvent, CollectionLink, Command, ExtraItem, ExtraKind, MovieDetail, Person};
use tvdash_core::models::{
    CollectionDetail, CollectionInfo, EpisodeInfo, LibraryShelves, MediaKind, RgbaImage, SeasonInfo, ShowDetail, SourceKind,
    WatchHit, WatchTier,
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

/// SNAP_DIR=/some/dir tvdash-test-binary --ignored ps5_snapshots
/// SNAP_ONLY=show draws only the pictures whose name starts with that.
#[test]
#[ignore = "writes PNGs to SNAP_DIR; run with --ignored"]
fn ps5_snapshots() {
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, t) = fixtures::offscreen();
    l.global::<Intro>().set_stage(IntroStage::Done);
    l.show().unwrap();
    let only = std::env::var("SNAP_ONLY").unwrap_or_default();
    walk(&l, &t, &|name| {
        if !name.starts_with(&only) {
            return;
        }
        // Let what glides arrive.
        std::thread::sleep(Duration::from_millis(280));
        slint::platform::update_timers_and_animations();
        fixtures::save(&l, &dir.join(format!("ps5-{name}.png")));
    });
}

fn walk(l: &LaptopWindow, t: &TvWindow, look: &dyn Fn(&str)) {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    l.global::<Display>().set_dashboard_ui("ps5".into());
    crate::callbacks::wire(l, tx.clone());
    bridge::set_command_sender(tx);
    crate::tv_nav::init(l, tvdash_core::Layout::Tv);
    crate::tv_nav::set_sports_visible(l, true);
    let (ps, tv, lib) = (l.global::<Ps5State>(), l.global::<TvUi>(), l.global::<Library>());
    let send = |e| {
        apply_for_test(l, t, e);
        crate::tv_nav::sync(l);
    };
    let key = |k: Key| crate::tv_nav::key(l, &SharedString::from(k));
    let keys = |ks: &[Key]| ks.iter().for_each(|k| assert!(key(*k), "{k:?} on {}", ps.get_focus_id()));
    let ok = || assert!(crate::tv_nav::key(l, "\n"));
    let at = || ps.get_focus_id().to_string();
    let screen = || tv.get_screen().to_string();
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

    // Home: the tiles, the buttons of the selected one, and the cards.
    crate::tv_nav::go_home(l);
    bridge::set_media_tab(l, "movies");
    send(AppEvent::ContinueWatching(SourceKind::Plex, films(0..12)));
    let hs = l.global::<HomeState>();
    let app = |i: i32| AppTile { id: format!("app{i}").into(), name: format!("App {i}").into(), color: slint::Color::from_rgb_u8(40, 60, 90), text_color: slint::Color::from_rgb_u8(255, 255, 255), ..Default::default() };
    hs.set_apps_bar(model((0..9).map(app).collect()));
    crate::tv_nav::sync(l);
    assert_eq!((at().as_str(), screen().as_str()), ("tile:now", "home"));
    look("home");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::Play(m) if m.id == "m0" && m.resume_ms.is_some())));
    keys(&[Down, Right]);
    assert_eq!(at(), "restart");
    ok();
    let c = sent();
    assert!(c.iter().any(|c| matches!(c, Command::Play(m) if m.id == "m0" && m.resume_ms.is_none())), "{c:?}");
    keys(&[Right]);
    assert_eq!(at(), "info");
    look("home-info");
    keys(&[Left, Left, Down]);
    assert!(at().starts_with("up:"));
    look("home-cards");
    keys(&[Up, Up]);
    assert_eq!((at().as_str(), ps.get_slot()), ("tile:now", 0));
    keys(&[Right, Right]);
    assert_eq!((at().as_str(), ps.get_slot()), ("tile:app1", 2));
    look("home-app");
    keys(&[Down]);
    assert_eq!((at().as_str(), ps.get_slot()), ("play", 2));
    keys(&[Up]);
    assert_eq!(at(), "tile:app1");
    for _ in 0..6 {
        keys(&[Right]);
    }
    assert_eq!((at().as_str(), ps.get_slot()), ("tile:all", 8));
    assert!(!key(Right));
    ok();
    assert_eq!(screen(), "apps");
    keys(&[Escape]);
    assert_eq!((screen().as_str(), at().as_str()), ("home", "tile:all"));
    // Back goes to the first tile, and only then does nothing.
    keys(&[Escape]);
    assert_eq!(at(), "tile:now");
    assert!(!key(Escape));
    assert!(press_all(l) >= 9 + 2 + 1 + 4);

    // The menu: ▲ from the top opens it, Back closes it with focus where it was.
    crate::tv_nav::go_home(l);
    keys(&[Right, Up]);
    assert_eq!((tv.get_bar_focused(), at().as_str()), (true, ""));
    keys(&[Escape]);
    assert_eq!((tv.get_bar_focused(), at().as_str()), (false, "tile:app0"));

    // Apps, with and without the last one played.
    let ap = l.global::<AppsPage>();
    crate::tv_nav::switch_tab(l, Tab::Apps);
    ap.set_apps(model((0..23).map(app).collect()));
    ap.set_has_last_app(true);
    ap.set_last_app_id("app3".into());
    ap.set_last_app_name("App 3".into());
    crate::tv_nav::sync(l);
    assert_eq!(at(), "app:app0");
    keys(&[Right, Right, Right, Right, Down, Right]);
    assert_eq!(at(), "last");
    look("apps-last");
    keys(&[Left]);
    assert_eq!(at(), "app:app9");
    for _ in 0..3 {
        keys(&[Down]);
    }
    assert_eq!(at(), "app:app22");
    look("apps");
    assert_eq!(press_all(l), 24);

    // Library: the title card is about the poster that last had focus.
    crate::tv_nav::go_home(l);
    send(AppEvent::LibraryShelves(LibraryShelves {
        recently_released: films(20..26), added_this_week: films(30..36), ..Default::default()
    }));
    crate::tv_nav::switch_tab(l, Tab::Library);
    let ll = l.global::<LibraryLanding>();
    assert_eq!((at().as_str(), ps.get_above()), ("play", true));
    look("library");
    keys(&[Right, Left, Down]);
    assert_eq!((at().as_str(), ps.get_above()), ("s1:m0", false));
    keys(&[Right, Down]);
    assert!(at().starts_with("s2:"), "{}", at());
    keys(&[Down]);
    let poster = at();
    assert!(poster.starts_with("s3:"), "{poster}");
    look("library-shelf");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::OpenMovie(k) if poster.ends_with(k.as_str()))));
    assert_eq!((screen().as_str(), at().as_str()), ("movie", "play"));
    keys(&[Escape]);
    assert_eq!((screen().as_str(), at()), ("library", poster.clone()));
    look("library-back");
    keys(&[Up, Up, Up]);
    assert_eq!(at(), "play");
    keys(&[Up]);
    assert_eq!(at(), "tab:movies");
    look("library-tab");
    keys(&[Right, Right]);
    ok();
    assert_eq!((lib.get_browse_all(), at().as_str()), (true, "tab:browse"));
    assert!(ll.get_shelf1().row_count() > 0);

    // Browse all.
    let answer = |ask: Option<Command>| {
        let Some(Command::BrowseLetter { request_id, is_tv, letter, sort, genre }) = ask else { return };
        let items = if is_tv { (0..10).map(series).collect() } else { films(0..40) };
        send(AppEvent::BrowseItems { request_id, is_tv, letter, sort, genre, items, total: 40, letter_counts: vec![] });
    };
    answer(bridge::request_browse(l));
    keys(&[Down]);
    assert_eq!(at(), "letter:");
    for _ in 0..7 {
        keys(&[Right]);
    }
    assert_eq!(at(), "letter:F");
    ok();
    answer(bridge::request_browse(l));
    assert_eq!((at().as_str(), lib.get_browse_letter().as_str(), lib.get_browse_items().row_count()), ("letter:F", "F", 40));
    look("browse-letter");
    keys(&[Down, Down, Down, Down]);
    assert!(at().starts_with("item:"));
    let item = at();
    look("browse");
    // The backdrop is the selected title's.
    if std::env::var_os("SNAP_DIR").is_none() {
        let_timers_end();
        let br = l.global::<Browse>();
        let on = format!("m{}", &item["item:".len()..]);
        assert_eq!(br.get_preview_key(), on);
        assert!(sent().iter().any(|c| matches!(c, Command::PrefetchBackdrop(m) if m.id == on)));
        let art = RgbaImage { width: 2, height: 1, pixels: vec![90; 8] };
        send(AppEvent::Backdrop { source: SourceKind::Plex, item_id: on, image: art });
        assert_eq!(br.get_preview_art().size().width, 2);
    }
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::OpenMovie(_))));
    keys(&[Escape]);
    assert_eq!((screen().as_str(), at()), ("library", item));
    look("browse-back");
    for _ in 0..4 {
        keys(&[Up]);
    }
    assert_eq!(at(), "letter:F");
    keys(&[Up]);
    assert_eq!(at(), "tab:browse");
    keys(&[Right]);
    assert_eq!(at(), "kind");
    ok();
    assert_eq!((lib.get_media_tab().as_str(), lib.get_browse_all()), ("tv", true));
    assert!(press_all(l) >= 3 + 1 + 28);
    lib.invoke_set_browse_all(false);
    lib.set_browse_letter("".into());
    lib.invoke_set_media_tab("movies".into());
    crate::tv_nav::go_home(l);
    crate::tv_nav::switch_tab(l, Tab::Library);
    assert!(press_all(l) >= 2 + 4 + 6 + 6 + 3);
    lib.invoke_set_browse_all(false);
    lib.invoke_set_media_tab("movies".into());

    // A movie: its cast, extras and collection.
    let person = |i: u32| Person { name: format!("Person {i}"), role: format!("Role {i}"), thumb: None };
    let open_movie = |cast: u32| {
        crate::tv_nav::go_home(l);
        lib.invoke_open_movie("m14".into());
        let detail = MovieDetail {
            item: film(14), summary: "A story about a film.".into(), year: Some(1974), content_rating: None, audience_rating: None,
            genres: vec![], duration_ms: 9_000_000, view_offset_ms: 100_000, view_count: 0, last_viewed_at: None, resolution: None,
            hdr: None, audio: None, crew: vec![], cast: (0..cast).map(person).collect(), collections: vec!["Alpha".into()], art: None,
            thumb: None, primary_extra_key: None,
        };
        let link = CollectionLink {
            key: "c1".into(), title: "Alpha".into(), position: 15, total: 30, watched: 1, next_unwatched: None, poster: None, first: vec![film(0)],
        };
        send(AppEvent::MovieDetail(Box::new(detail)));
        send(AppEvent::MovieCollection { movie_key: "m14".into(), link: Some(link) });
        let extra = |i: u32| ExtraItem { item: film(60 + i), kind: if i == 0 { ExtraKind::Trailer } else { ExtraKind::Interview }, duration_ms: Some(90_000) };
        send(AppEvent::MovieExtras { movie_key: "m14".into(), extras: (0..12).map(extra).collect() });
    };
    open_movie(20);
    assert_eq!((screen().as_str(), at().as_str()), ("movie", "play"));
    look("movie");
    keys(&[Right]);
    assert_eq!(at(), "restart");
    keys(&[Down]);
    assert_eq!(at(), "collection");
    keys(&[Down]);
    assert_eq!(at(), "tab:cast");
    look("movie-tab");
    keys(&[Down, Right, Down, Down]);
    assert_eq!(at(), "cast:17");
    look("movie-cast");
    keys(&[Up, Up, Up]);
    assert_eq!((at().as_str(), ps.get_above()), ("tab:cast", true));
    look("movie-top");
    let mp = l.global::<MoviePageState>();
    keys(&[Right]);
    assert_eq!((at().as_str(), mp.get_tab().as_str()), ("tab:extras", "extras"));
    keys(&[Down, Down, Down]);
    assert_eq!(at(), "extra:m71");
    look("movie-extras");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::PlayExtra(k) if k == "m71")));
    keys(&[Up, Up, Up, Left, Up]);
    assert_eq!((at().as_str(), mp.get_tab().as_str()), ("collection", "cast"));
    let info = |key: &str, title: &str| CollectionInfo {
        rating_key: key.into(), title: title.into(), child_count: 30, watched_count: 1, smart: false, thumb: None, summary: None,
        min_year: None, max_year: None, total_duration_ms: 1000,
    };
    let collection = || {
        let d = CollectionDetail { collection: info("c1", "Alpha"), items: films(0..30), watched_keys: vec!["m0".into()], up_next_key: Some("m1".into()) };
        send(AppEvent::CollectionDetail(Ok(d)));
    };

    // The collection opens on that movie. Its movies can have focus.
    ok();
    collection();
    assert_eq!((screen().as_str(), at().as_str()), ("collection", "item:m14"));
    look("collection-from-movie");
    keys(&[Right]);
    assert_eq!(at(), "item:m15");
    keys(&[Left, Left, Left, Left]);
    assert_eq!(at(), "play");
    keys(&[Right, Right]);
    assert_eq!(at(), "item:m12");
    keys(&[Up, Up, Up, Up]);
    let col = l.global::<CollectionPageState>();
    assert_eq!(at(), format!("order:{}", col.get_order()));
    keys(&[Right]);
    ok();
    assert_eq!(at(), format!("order:{}", col.get_order()));
    look("collection-order");
    while at() != "hide" {
        keys(&[Right]);
    }
    let all = col.get_items().row_count();
    ok();
    assert_eq!((at().as_str(), col.get_items().row_count()), ("hide", all - 1));
    look("collection-hide");
    ok();
    col.invoke_set_order("collection".into());
    keys(&[Down]);
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::OpenMovie(_))));
    assert_eq!(screen(), "movie");
    keys(&[Escape, Escape, Escape]);
    open_movie(20);
    assert!(press_all(l) >= 4 + 2 + 20);
    mp.invoke_set_tab("cast".into());
    crate::tv_nav::go_home(l);
    lib.invoke_open_collection("c1".into());
    collection();
    assert_eq!(at(), "play");
    look("collection");
    assert!(press_all(l) >= 2 + 30 + 4);
    col.invoke_set_hide_watched(false);
    col.invoke_set_order("collection".into());

    // Collections.
    crate::tv_nav::go_home(l);
    let collections = (0..20).map(|i| info(&format!("c{i}"), &format!("Set {i:02}"))).collect();
    send(AppEvent::LibraryShelves(LibraryShelves { collections, ..Default::default() }));
    crate::tv_nav::switch_tab(l, Tab::Collections);
    let first = at();
    assert!(first.starts_with("item:c"));
    keys(&[Down, Down, Right]);
    let set = at();
    look("collections");
    ok();
    assert_eq!(screen(), "collection");
    keys(&[Escape]);
    assert_eq!((screen().as_str(), at()), ("collections", set));
    look("collections-back");
    assert_eq!(press_all(l), 20);

    // A show opens on Play, with its seasons below.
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
    open_show(4);
    episodes(2);
    assert_eq!((screen().as_str(), at().as_str()), ("show", "play"));
    // Every season has its own poster.
    for i in 1..=4u8 {
        let pixels = [40 * i, 60, 200 - 40 * i, 255].repeat(4);
        send(AppEvent::Poster { source: SourceKind::Plex, item_id: format!("k{i}"), image: RgbaImage { width: 2, height: 2, pixels } });
    }
    assert!(sp.get_seasons().iter().all(|s| s.has_poster));
    sp.set_has_trailer(true);
    look("show");
    sp.set_has_trailer(false);
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::PlayRatingKey { rating_key, resume: true } if rating_key == "k2e9")));
    keys(&[Right]);
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::PlayFirstEpisode(k) if k == "s1")));
    keys(&[Down, Down]);
    assert_eq!(at(), "season:k2");
    look("show-season");
    ok();
    // Its episodes, on the next one to watch.
    assert_eq!((sp.get_scrolled(), at().as_str()), (true, "ep:k2e9"));
    look("episodes");
    keys(&[Down, Down, Left]);
    assert_eq!((at().as_str(), sp.get_focused_episode().rating_key.as_str()), ("ep:k2e20", "k2e20"));
    look("episodes-end");
    keys(&[Right]);
    assert_eq!(at(), "next");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::LoadSeasonEpisodes(k) if k == "k3")));
    episodes(3);
    assert_eq!(at(), "ep:k3e1");
    keys(&[Right]);
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::PlayRatingKey { rating_key, .. } if rating_key == "k3e2")));
    // The title card stays on the episode.
    keys(&[Up, Up]);
    assert_eq!((at().as_str(), sp.get_focused_episode().rating_key.as_str()), ("play", "k3e2"));
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::PlayRatingKey { rating_key, .. } if rating_key == "k3e2")));
    keys(&[Down, Down]);
    assert_eq!(at(), "ep:k3e2");
    // ◀ ▶ along the seasons show theirs.
    keys(&[Up, Right]);
    assert_eq!((at().as_str(), sp.get_selected_season().as_str()), ("season:k4", "k4"));
    episodes(4);
    look("episodes-tab");
    keys(&[Escape]);
    assert_eq!((sp.get_scrolled(), at().as_str(), screen().as_str()), (false, "season:k4", "show"));
    keys(&[Down]);
    assert_eq!(at(), "episodes");
    look("show-cue");
    ok();
    assert_eq!((sp.get_scrolled(), at().as_str()), (true, "ep:k4e1"));
    assert!(press_all(l) >= 2 + 4 + 20);

    // Many seasons: the last place opens the list of all of them.
    open_show(14);
    episodes(2);
    assert_eq!((sp.get_scrolled(), at().as_str()), (false, "play"));
    keys(&[Down, Down]);
    while key(Right) {}
    assert_eq!(at(), "all-seasons");
    ok();
    assert_eq!((ps.get_open_list().as_str(), at().as_str()), ("seasons", "pick:k2"));
    look("seasons");
    keys(&[Escape]);
    assert_eq!((ps.get_open_list().as_str(), at().as_str()), ("", "all-seasons"));
    ok();
    keys(&[Down, Down]);
    assert_eq!(at(), "pick:k14");
    look("seasons-end");
    ok();
    episodes(14);
    assert_eq!((ps.get_open_list().as_str(), sp.get_selected_season().as_str(), at().as_str()), ("", "k14", "ep:k14e1"));
    keys(&[Up]);
    assert_eq!(at(), "season:k14");
    look("episodes-many");
    keys(&[Right]);
    assert_eq!(at(), "all-seasons");
    ok();
    assert_eq!(press_all(l), 14);
    open_show(14);
    assert!(press_all(l) >= 2 + 1 + 5 + 1);
    keys(&[Escape]);

    // Information has nothing to press. ▲ opens the menu.
    crate::tv_nav::switch_tab(l, Tab::Information);
    assert_eq!(at(), "");
    keys(&[Up]);
    assert!(tv.get_bar_focused());
    keys(&[Escape]);

    // Scoreboard: starts on the first game.
    let side = |n: &str| ScoreSide { short: n.into(), full: n.into(), total: "3".into(), ..Default::default() };
    let game = |i: i32| ScoreCard {
        event_id: format!("g{i}").into(), league: "NFL".into(), status: "Q3".into(), home: side(&format!("Home {i}")),
        away: side(&format!("Away {i}")), game_url: if i == 2 { "".into() } else { format!("https://x/{i}").into() }, ..Default::default()
    };
    let group = |title: &str, r: std::ops::Range<i32>| ScoreGroup { title: title.into(), cards: model(r.map(game).collect()), ..Default::default() };
    let (sb, sports) = (l.global::<Scoreboard>(), l.global::<Sports>());
    let league = |i: i32| ScoreboardChoiceData { label: format!("League number {i}").into(), value: format!("l{i}").into(), ..Default::default() };
    crate::tv_nav::go_home(l);
    sb.set_choices(model((0..18).map(league).collect()));
    sb.set_show("l1".into());
    sb.set_is_today(true);
    tv.set_sports_tab("scoreboard".into());
    crate::tv_nav::switch_tab(l, Tab::Sports);
    assert_eq!(at(), "tab:competitions");
    sb.set_groups(model(vec![group("Live", 0..4), group("Final", 4..12)]));
    crate::tv_nav::sync(l);
    assert_eq!(at(), "game:g0");
    look("scoreboard");
    keys(&[Right, Down]);
    assert_eq!(at(), "game:g3");
    keys(&[Down, Down, Down]);
    assert_eq!(at(), "game:g10");
    look("scoreboard-end");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::OpenUrl { url, label } if url == "https://x/10" && label.contains("Home 10"))));
    crate::tv_nav::go_home(l);
    crate::tv_nav::switch_tab(l, Tab::Sports);
    keys(&[Up, Up]);
    assert_eq!(at(), "tab:scoreboard");
    keys(&[Down]);
    while at() != "filter" {
        keys(&[Right]);
    }
    ok();
    assert_eq!((ps.get_open_list().as_str(), at().as_str()), ("filter", "choice:l1"));
    for _ in 0..16 {
        keys(&[Down]);
    }
    assert_eq!(at(), "choice:l17");
    look("scoreboard-filter");
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::LoadScoreboard { show, .. } if show == "l17")));
    assert_eq!((ps.get_open_list().as_str(), at().as_str()), ("", "filter"));
    sb.set_loading(false);
    ok();
    keys(&[Escape]);
    assert_eq!(at(), "filter");
    // "Today" is there on another day. It goes away with focus on it.
    sb.set_is_today(false);
    crate::tv_nav::sync(l);
    keys(&[Left]);
    assert_eq!(at(), "today");
    sb.set_is_today(true);
    crate::tv_nav::sync(l);
    assert_eq!(at(), "filter");
    assert!(press_all(l) >= 12 + 2 + 2 + 2);
    keys(&[Escape]);

    // Loading and failed: next to the games that are there, or in their place.
    crate::tv_nav::go_home(l);
    crate::tv_nav::switch_tab(l, Tab::Sports);
    ps.invoke_activate("tab:scoreboard".into());
    sports.set_loading(false);
    assert_eq!((screen().as_str(), tv.get_sports_tab().as_str()), ("sports", "scoreboard"));
    sb.invoke_refresh();
    look("scoreboard-loading");
    send(AppEvent::Scoreboard(Err("query failed".into())));
    look("scoreboard-failed");
    sb.set_groups(model(vec![]));
    crate::tv_nav::sync(l);
    look("scoreboard-failed-none");
    sb.invoke_refresh();
    look("scoreboard-loading-none");
    sb.set_loading(false);
    look("scoreboard-none");

    // Competitions: the links of every event.
    let row = |kind: &str, stream: &str, stats: &str| SportsRowData {
        kind: kind.into(), header_text: "Saturday".into(), away_name: "Away".into(), home_name: "Home".into(), time_text: "11 AM".into(),
        stream_url: stream.into(), stats_url: stats.into(), ..Default::default()
    };
    let mut rows = vec![row("day", "", ""), row("league", "", ""), row("game", "https://a", "https://b"), row("game", "", "")];
    rows.extend((0..10).map(|_| row("game", "https://c", "")));
    sports.set_rows(model(rows));
    sports.set_choices(model(vec![SportsChoiceData { label: "All".into(), value: "".into(), ..Default::default() }]));
    sports.set_total_pages(3);
    ps.invoke_activate("tab:competitions".into());
    assert_eq!((tv.get_sports_tab().as_str(), at().as_str()), ("competitions", "tab:competitions"));
    keys(&[Down]);
    assert_eq!(at(), "filter");
    keys(&[Down]);
    assert_eq!(at(), "link:2:stream");
    keys(&[Right]);
    assert_eq!(at(), "link:2:stats");
    look("events");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::OpenUrl { url, label } if url == "https://b" && label == "Live stats")));
    keys(&[Down]);
    assert_eq!(at(), "link:3:none");
    look("events-row");
    for _ in 0..10 {
        keys(&[Down]);
    }
    assert_eq!(at(), "link:13:stream");
    look("events-end");
    ps.invoke_hover("page:next".into());
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::LoadSportsEvents { page: 1, .. })));
    sports.set_loading(false);
    sports.set_page(2);
    crate::tv_nav::sync(l);
    assert_eq!(at(), "page:prev");
    look("events-page");
    assert!(press_all(l) >= 13 + 2 + 2);
    keys(&[Escape]);
    ps.invoke_activate("tab:competitions".into());
    ps.invoke_activate("filter".into());
    assert_eq!(at(), "choice:");
    look("events-filter");
    assert_eq!(press_all(l), 1);
    sports.set_loading(false);
    crate::tv_nav::go_home(l);
    crate::tv_nav::switch_tab(l, Tab::Sports);
    ps.invoke_activate("tab:competitions".into());
    assert_eq!((tv.get_sports_tab().as_str(), ps.get_open_list().as_str()), ("competitions", ""));
    sports.invoke_load("".into(), 0);
    look("events-loading");
    send(AppEvent::SportsEvents(Err("query failed".into())));
    look("events-failed");
    sports.set_rows(model(vec![]));
    crate::tv_nav::sync(l);
    look("events-failed-none");
    sports.invoke_load("".into(), 0);
    look("events-loading-none");
    sports.set_loading(false);
    look("events-none");

    // Search: the keys, then the results.
    crate::tv_nav::go_home(l);
    crate::tv_nav::go_search(l);
    let w = l.global::<Watch>();
    w.set_query("".into());
    assert_eq!((screen().as_str(), at().as_str()), ("search", "key:0"));
    ok();
    keys(&[Right, Right]);
    ok();
    assert!(crate::tv_nav::key(l, "7"));
    assert_eq!(w.get_query(), "ac7");
    ps.invoke_activate("space".into());
    ps.invoke_activate("space".into());
    assert_eq!(w.get_query(), "ac7 ");
    ps.invoke_activate("delete".into());
    ps.invoke_activate("delete".into());
    assert_eq!(w.get_query(), "ac");
    let hit = |i: u32, tier: WatchTier| WatchHit {
        tmdb_id: i, is_tv: i % 2 == 1, title: format!("Title {i}"), year: Some(1990), overview: "About it.".into(), tier,
        services: vec![(0, "Netflix".into())], elsewhere: vec![], library: (tier == WatchTier::Library).then(|| series(1)), link: Some("https://t".into()),
    };
    let found = || {
        w.invoke_search("ac".into());
        let hits = (0..14).map(|i| hit(i, if i < 6 { WatchTier::Library } else if i < 11 { WatchTier::Included } else { WatchTier::CostsExtra }));
        send(AppEvent::WatchResults { query: "ac".into(), hits: hits.collect(), error: None });
    };
    found();
    // A result's wide art replaces the poster, whichever comes first.
    let picture = |wide, width: u32| {
        let image = RgbaImage { width, height: 1, pixels: vec![90; width as usize * 4] };
        send(AppEvent::WatchPoster { tmdb_id: 0, is_tv: false, wide, image });
        let card = w.get_library().row_data(0).unwrap();
        (card.poster.size().width, card.wide.size().width)
    };
    assert_eq!(picture(false, 2), (2, 2));
    assert_eq!(picture(true, 4), (2, 4));
    assert_eq!(picture(false, 3), (3, 4));
    assert_eq!(at(), "delete");
    look("search");
    keys(&[Down]);
    assert_eq!(at(), "only-now");
    ok();
    assert!(w.get_only_now());
    ok();
    keys(&[Right]);
    assert!(at().contains(':'), "{}", at());
    ps.invoke_hover("lib:movie:0".into());
    keys(&[Right, Down]);
    assert_eq!(at(), "lib:tv:5");
    keys(&[Down, Down]);
    assert!(at().starts_with("inc:"));
    keys(&[Down]);
    let result = at();
    assert!(result.starts_with("extra:"), "{result}");
    look("search-results");
    ok();
    assert_eq!((w.get_detail_open(), at().as_str()), (true, "action:0"));
    look("search-detail");
    while key(Right) {}
    assert_eq!(at(), "close");
    ok();
    assert_eq!((w.get_detail_open(), at()), (false, result.clone()));
    ok();
    keys(&[Escape]);
    assert_eq!((w.get_detail_open(), at(), screen().as_str()), (false, result, "search"));
    keys(&[Left]);
    while !at().starts_with("key:") && !matches!(at().as_str(), "space" | "delete" | "clear" | "only-now") {
        keys(&[Left]);
    }
    assert!(press_all(l) >= 36 + 4 + 14);
    // "Show in Library" opens the show, and Play goes to Home.
    crate::tv_nav::go_home(l);
    crate::tv_nav::go_search(l);
    found();
    ps.invoke_activate("lib:tv:5".into());
    assert_eq!((w.get_detail_open(), at().as_str()), (true, "action:0"));
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::OpenShow(k) if k == "s1")));
    assert_eq!((w.get_detail_open(), screen().as_str()), (false, "show"));
    keys(&[Escape]);
    assert_eq!(screen(), "search");
    ps.invoke_activate("lib:tv:5".into());
    w.invoke_action(WatchAction { kind: "play".into(), ..Default::default() });
    assert!(sent().iter().any(|c| matches!(c, Command::Play(m) if m.id == "s1")));
    assert_eq!((w.get_detail_open(), screen().as_str()), (false, "home"));
    // A person's titles start on the first one.
    open_movie(3);
    keys(&[Down, Down, Down]);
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
    ps.invoke_hover("item:c5".into());
    assert_eq!(at(), "item:c5");
    ps.invoke_activate("item:c3".into());
    assert_eq!(screen(), "collection");
    ps.invoke_activate("back".into());
    assert_eq!((screen().as_str(), at().as_str()), ("collections", "item:c3"));
    ps.invoke_hover("nothing".into());
    assert_eq!(at(), "item:c3");

    // An empty Home offers Search.
    send(AppEvent::ContinueWatching(SourceKind::Plex, vec![]));
    crate::tv_nav::go_home(l);
    assert!(!hs.get_whats_on().has_item);
    look("home-empty");
    keys(&[Down]);
    assert_eq!(at(), "play");
    ok();
    assert_eq!(screen(), "search");

    // Leave nothing behind for the next test on this thread.
    lib.set_collections(Default::default());
    bridge::set_media_tab(l, "movies");
    w.set_query("".into());
    crate::tv_nav::go_home(l);
    let_timers_end();
}

/// Timers that are still running would change the next test.
fn let_timers_end() {
    if std::env::var_os("SNAP_DIR").is_none() {
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(400));
    }
}
