//! A random walk through every dashboard: keys, clicks, the wheel and events in any order. Focus
//! must never get lost, and nothing may panic.
//!
//! It also shows whether a change to the shared code did more than it should. Record a walk before
//! and after it, and compare the files:
//!
//! `WALK_OUT=/some/dir WALK_SEED=2 WALK_STEPS=6000 tvdash-test-binary walk::`

use std::fmt::Write;
use std::time::Duration;

use slint::platform::Key;
use slint::{ComponentHandle, Model, SharedString};
use tvdash_core::events::{AppEvent, ChargeEvent, CollectionLink, MovieDetail, Person, PlayerStatus};
use tvdash_core::models::{
    CollectionDetail, CollectionInfo, EpisodeInfo, LibraryShelves, MediaItem, MediaKind, PlayState, SeasonInfo, ShowDetail,
    SourceKind,
};

use crate::bridge::{self, apply_for_test, tests as fixtures};
use crate::shell_tv::Tab;
use crate::*;

/// How a dashboard's buttons are pointed at and pressed.
struct Buttons {
    hover: Box<dyn Fn(&str)>,
    press: Box<dyn Fn(&str)>,
    focused: Box<dyn Fn() -> String>,
    /// Buttons to try, besides those the arrows reach.
    ids: &'static [&'static str],
}

macro_rules! buttons {
    ($l:expr, $state:ident, $ids:expr) => {{
        let (a, b, c) = ($l.as_weak(), $l.as_weak(), $l.as_weak());
        Buttons {
            hover: Box::new(move |id| a.unwrap().global::<$state>().invoke_hover(id.into())),
            press: Box::new(move |id| b.unwrap().global::<$state>().invoke_activate(id.into())),
            focused: Box::new(move || c.unwrap().global::<$state>().get_focus_id().into()),
            ids: $ids,
        }
    }};
}

fn buttons(l: &LaptopWindow, ui: &str) -> Buttons {
    match ui {
        "metro" => buttons!(l, MetroState, &[
            "now", "info", "all", "search", "sports", "app:app1", "last", "play", "restart", "watched", "trailer", "collection",
            "page", "back", "item:m2", "item:m7", "item:c2", "sort", "tab:tv", "tab:movies", "tab:browse", "tab:overview",
            "tab:cast", "tab:scoreboard", "tab:competitions", "letter:0", "letter:7", "library", "kind:tv", "shelf:0", "shelf:2",
            "cast:0", "cast:3", "season:k1", "season:k4", "ep:k2e4", "order", "hide", "league:", "refresh", "day:prev", "key:c",
            "delete", "clear", "close", "action:0",
        ]),
        "ps5" => buttons!(l, Ps5State, &[
            "tile:now", "tile:all", "tile:app1", "play", "restart", "info", "back", "item:0", "item:3", "item:m2", "item:m7",
            "item:c2", "tab:tv", "tab:movies", "tab:cast", "tab:scoreboard", "tab:competitions", "letter:0", "letter:7", "cast:0",
            "season:k1", "season:k4", "ep:k2e4", "order:date", "order:title", "hide", "filter", "today", "key:3", "only-now",
            "delete", "clear", "all-seasons", "close",
        ]),
        "orbit" => buttons!(l, OrbitState, &[
            "leaf", "saver", "sleep", "recent:m2", "game", "link:0", "crew:0", "tab:extras", "app:app1", "last", "play", "restart",
            "watched", "trailer", "collection", "page", "back", "item:m2", "item:m7", "item:c2", "sort", "tab:tv", "tab:movies",
            "tab:browse", "tab:cast", "tab:scoreboard", "tab:competitions", "letter:0", "letter:7", "library", "order:release",
            "only", "shelf:0", "shelf:2", "cast:0", "cast:3", "season:k1", "season:k4", "ep:k2e4", "hide", "league:", "refresh",
            "day:prev", "key:c", "delete", "clear", "close", "action:0",
        ]),
        "windows" => buttons!(l, WindowsState, &[
            "resume", "page", "start", "item:m1", "item:m2", "item:s2", "new:m7", "app:app1", "app:hulu", "add",
            "tab:movies", "tab:tv", "browse", "library", "back", "letter:0", "letter:7", "item:m7", "item:m12",
            "trailer", "watched", "tab:cast", "tab:extras", "tab:collection", "collection", "person:3", "season:k1", "season:k4",
            "ep:k2e4", "after:k3", "coll:c1", "coll:c9", "order", "hide", "decade:1970",
            "tab:scoreboard", "tab:competitions", "day:prev", "day:today", "day:next", "refresh", "league:", "league:c:football|nfl",
            "game:l1", "game:l3", "game:f9", "game:2", "game:9", "open:0", "open:1", "check", "advisory", "hour:0", "hour:9", "hour:20",
            "win:home", "win:apps", "win:info", "win:library", "win:sports", "win:settings",
        ]),
        "beam" => {
            let (a, b, c) = (l.as_weak(), l.as_weak(), l.as_weak());
            Buttons {
                hover: Box::new(move |id| a.unwrap().global::<BeamState>().invoke_point(id.into(), false)),
                press: Box::new(move |id| b.unwrap().global::<BeamState>().invoke_point(id.into(), true)),
                focused: Box::new(move || c.unwrap().global::<BeamState>().get_focus_id().into()),
                ids: &[
                    "ray:0", "ray:1", "ray:2", "ray:4", "ray:5", "ray:6", "item:0", "item:3", "app:Netflix",
                    "app:Hulu", "play", "page", "details", "movies", "tv", "shelf:0", "shelf:3", "poster:m2",
                    "letter:0", "card:1", "start", "cast", "trailer", "extras", "collection", "open", "order",
                    "hide", "film:0", "film:4", "season:k1", "episode:k2e4", "back", "leaf",
                ],
            }
        }
        "float" => {
            let w = l.as_weak();
            // The page's focus, or the dock's.
            let focused = move || {
                let l = w.unwrap();
                let (page, dock) = (l.global::<FloatState>().get_page_focus(), l.global::<FloatState>().get_focus_id());
                if page.is_empty() { dock.into() } else { page.into() }
            };
            let b = buttons!(l, FloatState, &[
                "card", "hero:play", "app:hulu", "app:youtube", "poster:m3", "poster:m12", "tab:tv", "see-all", "col:c1", "col:c2",
                "item:m2", "item:m7", "dec:1970", "season:k1", "row:k2e4", "tab:cast", "dock:apps", "dock:library", "shelf:1",
                "btn:play", "br:bar", "back", "info:leaf",
            ]);
            Buttons { focused: Box::new(focused), ..b }
        }
        _ => buttons!(l, CinematicState, &[
            "play", "page", "back", "order", "tab:tv", "tab:movies", "tab:browse", "letter:0", "letter:7", "season:k1",
            "season:k4", "weather", "leaf", "added", "restart", "trailer", "collection", "add", "tab:scoreboard",
            "tab:competitions",
        ]),
    }
}

fn film(i: u64) -> MediaItem {
    let mut m = fixtures::item(SourceKind::Plex, &format!("m{i}"), &format!("Film {i:02}"));
    m.extra.year = Some(1950 + 3 * i as u32);
    m
}

fn series(i: u64) -> MediaItem {
    let mut m = fixtures::item(SourceKind::Plex, &format!("s{i}"), &format!("Show {i:02}"));
    m.kind = MediaKind::Series;
    m.extra.year = Some(1980 + i as u32);
    m
}

fn collection(id: &str, n: u32) -> CollectionInfo {
    CollectionInfo {
        rating_key: id.into(), title: format!("Coll {id}"), child_count: n, watched_count: 0, smart: false, thumb: None,
        summary: None, min_year: None, max_year: None, total_duration_ms: 1000,
    }
}

fn episode(s: u32, i: u32) -> EpisodeInfo {
    EpisodeInfo {
        rating_key: format!("k{s}e{i}"), index: i, season_index: s, title: format!("Part {i}"), summary: None,
        duration_ms: Some(2_000_000), view_offset_ms: None, view_count: 0, thumb: None, originally_available_at: None,
    }
}

fn movie(cast: usize) -> MovieDetail {
    let person = |i: usize| Person { name: format!("P{i}"), role: "R".into(), thumb: None };
    MovieDetail {
        item: film(1), summary: "x".into(), year: None, content_rating: None, audience_rating: None, genres: vec![],
        duration_ms: 9_000_000, view_offset_ms: 100_000, view_count: 0, last_viewed_at: None, resolution: None, hdr: None,
        audio: None, crew: vec![], cast: (0..cast).map(person).collect(), collections: vec!["Coll c1".into()], art: None,
        thumb: None, primary_extra_key: None,
    }
}

fn show() -> ShowDetail {
    let season = |i: u32| SeasonInfo {
        rating_key: format!("k{i}"), index: i, title: format!("Season {i}"), leaf_count: 12, viewed_leaf_count: 0, thumb: None,
        summary: None, year: None,
    };
    ShowDetail {
        item: series(1), seasons: (0..=5).map(season).collect(), up_next_season_key: Some("k2".into()),
        up_next_episode: Some(episode(2, 3)),
    }
}

/// What the page on screen is made of, as far as the shared code decides it.
fn page_state(l: &LaptopWindow) -> String {
    let (lib, ll, mp, hs) =
        (l.global::<Library>(), l.global::<LibraryLanding>(), l.global::<MoviePageState>(), l.global::<HomeState>());
    match l.global::<TvUi>().get_screen().as_str() {
        "home" => format!("page={} label={}", hs.get_hero_page(), hs.get_whats_on().title),
        "library" => format!(
            "browse={} tab={} rail={}/{} grid={} about={} cards={}/{} browse={}",
            lib.get_browse_all(), lib.get_media_tab(), ll.get_rail_idx(), ll.get_rail().row_count(), ll.get_grid().row_count(),
            ll.get_focus().rating_key, lib.get_continue_watching().row_count(), lib.get_added_week().row_count(),
            l.global::<Browse>().get_items().row_count(),
        ),
        "movie" => format!("tab={}", mp.get_tab()),
        "show" => {
            let sp = l.global::<ShowPageState>();
            format!("meta={} season={}", sp.get_meta(), sp.get_selected_season())
        }
        "settings" => {
            let st = l.global::<SettingsState>();
            let on_display = st.get_section() == "display";
            let rows: Vec<String> = st.get_rows().iter().filter(|_| on_display).map(|r| format!("{}={}", r.label, r.value)).collect();
            format!("{:?} {} {}", (st.get_x(), st.get_y(), st.get_w(), st.get_h()), st.get_section(), rows.join(","))
        }
        _ => String::new(),
    }
}

/// Pages where something always has focus. Information has nothing to press in some dashboards.
const PAGES: [&str; 9] = ["home", "apps", "library", "movie", "show", "collections", "collection", "sports", "search"];

fn walk(ui: &'static str) {
    // Its own thread: the app's state is per thread, and a walk leaves a lot behind.
    std::thread::Builder::new().name(format!("walk-{ui}")).spawn(move || run(ui, true)).unwrap().join().unwrap();
}

fn run(ui: &'static str, sports: bool) {
    let env = |name: &str, or: u64| std::env::var(name).ok().map_or(or, |v| v.parse().expect(name));
    let mut seed = env("WALK_SEED", 1);
    let mut rnd = |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };

    let (l, t) = fixtures::windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let display = l.global::<Display>();
    display.set_dashboard_ui(ui.into());
    crate::callbacks::wire(&l, tx.clone());
    bridge::set_command_sender(tx);
    crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
    crate::tv_nav::set_sports_visible(&l, sports);
    if ui == "beam" {
        assert!(tv_nav::with_shell(|s| s.tab_shown(Tab::Sports)));
        assert_eq!(l.global::<SportsSettings>().get_tab_visible(), sports);
    }
    bridge::set_media_tab(&l, "movies");
    bridge::set_recent_services(&l, vec![]);
    let (tv, lib) = (l.global::<TvUi>(), l.global::<Library>());
    let b = buttons(&l, ui);
    let send = |e| apply_for_test(&l, &t, e);
    let key = |k: Key| crate::tv_nav::key(&l, &SharedString::from(k));

    if ui == "windows" {
        // Its Sports page has a layout of its own.
        send(AppEvent::Scoreboard(Ok(fixtures::scores(4, 9, 20))));
        send(AppEvent::SportsEvents(Ok(fixtures::schedule(&[14, 2]))));
        // And its Information has the hours, so something can always have focus.
        send(AppEvent::Charge(ChargeEvent::Session { target_pct: 80, session: None }));
    }

    let mut out = String::new();
    for step in 0..env("WALK_STEPS", 1500) {
        let did = match rnd(100) {
            0..=59 => format!("arrow {}", key([Key::UpArrow, Key::DownArrow, Key::LeftArrow, Key::RightArrow][rnd(4) as usize])),
            60..=69 => format!("ok {}", crate::tv_nav::key(&l, "\n")),
            70..=74 => format!("back {}", key(Key::Escape)),
            75 => format!("space {}", crate::tv_nav::key(&l, " ")),
            76..=79 => {
                tv.invoke_scroll_panorama(if rnd(2) == 0 { 60.0 } else { -60.0 });
                "wheel".into()
            }
            80..=84 => {
                let ids = if ui == "beam" && tv.get_screen() == "sports" {
                    &["scoreboard", "competitions", "league:0", "retry"][..]
                } else { b.ids };
                let id = ids[rnd(ids.len() as u64) as usize];
                (b.hover)(id);
                // Only what's there can be clicked.
                let there = (b.focused)() == id;
                if there && rnd(3) == 0 {
                    (b.press)(id);
                }
                format!("point {id} {there}")
            }
            85 => {
                let playing = (rnd(2) == 0).then(|| PlayerStatus {
                    item: film(rnd(4)), state: PlayState::Paused, position_ms: 754_000, duration_ms: Some(2_700_000),
                });
                let did = format!("player {}", playing.is_some());
                send(AppEvent::Player(playing));
                crate::tv_nav::sync(&l);
                did
            }
            86 => {
                l.global::<Dash>().set_weather_on(rnd(2) == 0);
                crate::tv_nav::sync(&l);
                "weather".into()
            }
            87..=89 => {
                i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(130 + rnd(500)));
                "wait".into()
            }
            90 => {
                let (first, n) = (rnd(4), rnd(26));
                let item = |i| if i % 3 == 2 { series(i) } else { film(i) };
                send(AppEvent::ContinueWatching(SourceKind::Plex, (first..first + n).map(item).collect()));
                format!("continue {first} {n}")
            }
            91..=92 => {
                let is_tv = lib.get_media_tab() == "tv";
                let titles = |n: u64| (0..n).map(if is_tv { series } else { film }).collect::<Vec<_>>();
                send(AppEvent::LibraryShelves(LibraryShelves {
                    is_tv,
                    recently_released: titles(rnd(20)),
                    added_this_week: titles(rnd(20)),
                    start_watching: titles(rnd(20)),
                    total_count: 40,
                    collections: (0..rnd(16)).map(|i| collection(&format!("c{i}"), 9)).collect(),
                    ..Default::default()
                }));
                "shelves".into()
            }
            93..=94 => {
                let (c, n) = (format!("c{}", rnd(4)), 1 + rnd(24));
                send(AppEvent::CollectionDetail(Ok(CollectionDetail {
                    collection: collection(&c, n as u32), items: (0..n).map(film).collect(), watched_keys: vec![], up_next_key: None,
                })));
                format!("collection {c} {n}")
            }
            95 => {
                send(AppEvent::MovieDetail(Box::new(movie(rnd(14) as usize))));
                let link = CollectionLink {
                    key: "c1".into(), title: "Coll c1".into(), position: 1, total: 5, watched: 2, next_unwatched: None, poster: None,
                    first: vec![film(1)],
                };
                send(AppEvent::MovieCollection { movie_key: "m1".into(), link: Some(link) });
                "movie".into()
            }
            96 => {
                if tv.get_screen() != "show" {
                    lib.invoke_open_show("s1".into());
                }
                send(AppEvent::ShowDetail(Ok(show())));
                for s in 0..=5 {
                    let episodes = (1..=12).map(|i| episode(s, i)).collect();
                    send(AppEvent::SeasonEpisodes { season_key: format!("k{s}"), result: Ok(episodes) });
                }
                "show".into()
            }
            97 => {
                let info = l.global::<InfoState>();
                info.set_has_alert(rnd(2) == 0);
                let leaf = if ui == "beam" { ["charging", "done", "idle"][rnd(3) as usize] }
                    else if rnd(2) == 0 { "charging" } else { "idle" };
                info.set_leaf_state(leaf.into());
                crate::tv_nav::sync(&l);
                "info".into()
            }
            _ => {
                const TABS: [Tab; 7] =
                    [Tab::Home, Tab::Apps, Tab::Library, Tab::Collections, Tab::Sports, Tab::Information, Tab::Settings];
                let tab = TABS[rnd(7) as usize];
                crate::tv_nav::switch_tab(&l, tab);
                format!("{tab:?}")
            }
        };
        // Put away what covers the page or leaves this dashboard.
        tv.set_ambient(false);
        l.global::<WeatherAlertState>().set_visible(false);
        l.global::<SiteEditor>().set_open(false);
        if display.get_dashboard_ui() != ui {
            display.set_dashboard_ui(ui.into());
            crate::tv_nav::sync(&l);
        }

        let (screen, focused, menu) = (tv.get_screen(), (b.focused)(), tv.get_bar_focused());
        let sent: Vec<String> = std::iter::from_fn(|| rx.try_recv().ok()).map(|c| format!("{c:?}")).collect();
        writeln!(
            out, "{step} {did} | {screen} {focused} {} {menu} | {} | {}", tv.get_focused_tile(), page_state(&l), sent.join("; ")
        )
        .unwrap();

        // Cinematic's lists have a focus of their own.
        let own = match ui {
            "cinematic" => l.global::<CinematicState>().get_list_focus(),
            "ps5" => l.global::<Ps5State>().get_open_list() == "filter",
            _ => false,
        };
        let nothing = screen == "collections" && lib.get_collections().row_count() == 0;
        let always = PAGES.contains(&screen.as_str()) || (ui == "windows" && screen == "info");
        if always && !nothing {
            assert!(menu || own || !focused.is_empty(), "{ui}: nothing has focus after\n{}", tail(&out));
        }
    }
    if let Ok(dir) = std::env::var("WALK_OUT") {
        let suffix = if sports { "" } else { "-sports-off" };
        std::fs::write(format!("{dir}/{ui}{suffix}-{}.txt", env("WALK_SEED", 1)), out).unwrap();
    }
}

/// The last steps, to see how it got there.
fn tail(out: &str) -> String {
    let lines: Vec<&str> = out.lines().collect();
    lines[lines.len().saturating_sub(12)..].join("\n")
}

#[test]
fn cinematic() {
    walk("cinematic");
}

#[test]
fn float() {
    walk("float");
}

#[test]
fn metro() {
    walk("metro");
}

#[test]
fn orbit() {
    walk("orbit");
}

#[test]
fn ps5() {
    walk("ps5");
}

#[test]
fn windows() {
    walk("windows");
}

#[test]
fn beam() {
    walk("beam");
}

#[test]
fn beam_with_shared_sports_off() {
    std::thread::spawn(|| run("beam", false)).join().unwrap();
}
