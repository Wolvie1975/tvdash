use chrono::{DurationRound, TimeDelta, Utc};
use slint::platform::Key;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use tvdash_core::events::{AppEvent, ChargeEvent, CollectionLink, Command, ExtraItem, ExtraKind, MovieDetail, Person};
use tvdash_core::models::{
    ChargeBand, ChargeSession, CollectionDetail, CollectionInfo, DayWeather, EpisodeInfo, HourWeather, LibraryShelves, MediaKind,
    RgbaImage, SeasonInfo, ShowDetail, SourceKind, Weather,
};

use crate::shell_tv::Tab;
use crate::bridge::{self, apply_for_test, tests as fixtures};
use crate::{
    AppTile, AppsPage, Display, HomeState, InfoState, Intro, IntroStage, LaptopWindow, Library, SportsSettings, TvUi, WindowsIntro,
    WindowsState, clock, intro, tv_nav,
};
use super::intro_frame;

fn open() -> (LaptopWindow, crate::TvWindow) {
    let (l, t) = fixtures::windows();
    l.global::<Display>().set_dashboard_ui("windows".into());
    tv_nav::init(&l, tvdash_core::Layout::Tv);
    tv_nav::set_sports_visible(&l, true);
    tv_nav::go_home(&l);
    (l, t)
}

fn press(l: &LaptopWindow, k: Key) {
    tv_nav::key(l, &SharedString::from(k));
}

#[test]
fn arrows_reach_every_section() {
    let (l, _t) = open();
    let (tv, ws) = (l.global::<TvUi>(), l.global::<WindowsState>());
    let at = |item: i32| {
        assert_eq!((ws.get_nav_focus(), tv.get_bar_focused()), (item, true));
    };
    press(&l, Key::UpArrow);
    // The arrows only move the focus, and OK opens the section.
    for (i, (item, screen)) in
        [(0, "home"), (1, "apps"), (7, "info"), (2, "library"), (3, "collections"), (4, "sports"), (5, "settings")].into_iter().enumerate()
    {
        at(item);
        assert_eq!(tv.get_screen(), "home");
        press(&l, Key::Return);
        assert_eq!(tv.get_screen(), screen);
        tv_nav::go_home(&l);
        for _ in 0..i + 2 {
            press(&l, if tv.get_bar_focused() { Key::RightArrow } else { Key::UpArrow });
        }
    }
    // It stops at both ends.
    at(5);
    for _ in 0..9 {
        press(&l, Key::LeftArrow);
    }
    at(-1);

    // Switched off in Settings, Sports isn't in the nav.
    tv_nav::set_sports_visible(&l, false);
    assert!(!l.global::<SportsSettings>().get_tab_visible());
    for item in [0, 1, 7, 2, 3, 5, 5] {
        press(&l, Key::RightArrow);
        at(item);
    }
    press(&l, Key::DownArrow);
    assert_eq!((tv.get_bar_focused(), ws.get_nav_focus(), ws.get_focus_id().as_str()), (false, -2, "resume"));
}

#[test]
fn a_page_with_nothing_on_it_yet_keeps_focus_in_the_nav() {
    let (l, _t) = open();
    let tv = l.global::<TvUi>();
    // Information, before the weather and Leaf are there.
    tv.invoke_tab_clicked(7);
    for k in [Key::DownArrow, Key::Return, Key::UpArrow] {
        press(&l, k);
        assert_eq!((tv.get_screen().as_str(), tv.get_bar_focused()), ("info", true));
    }
    // Back goes out of a title's page, then to all sections, and then Home.
    tv_nav::push_movie(&l);
    assert_eq!((tv.get_screen().as_str(), tv.get_bar_focused()), ("movie", false));
    assert_eq!(l.global::<WindowsState>().get_focus_id(), "back");
    press(&l, Key::Escape);
    assert_eq!((tv.get_screen().as_str(), tv.get_bar_focused()), ("info", true));
    press(&l, Key::Escape);
    assert_eq!((l.global::<WindowsState>().get_focus_id().as_str(), tv.get_bar_focused()), ("win:info", false));
    press(&l, Key::Escape);
    assert_eq!((tv.get_screen().as_str(), tv.get_bar_focused()), ("home", false));
    assert_eq!(l.global::<WindowsState>().get_focus_id(), "resume");
    tv_nav::set_sports_visible(&l, false);
}

#[test]
fn settings_takes_the_focus_and_gives_it_back() {
    let (l, _t) = open();
    let tv = l.global::<TvUi>();
    let st = l.global::<crate::SettingsState>();
    press(&l, Key::UpArrow);
    for _ in 0..6 {
        press(&l, Key::RightArrow);
    }
    press(&l, Key::Return);
    assert_eq!(tv.get_screen(), "settings");
    assert_eq!((tv.get_bar_focused(), st.get_focus_id().as_str()), (false, "card:display"));
    press(&l, Key::UpArrow);
    assert!(tv.get_bar_focused());
    // It's open already, so OK goes to the page.
    press(&l, Key::Return);
    assert_eq!((tv.get_bar_focused(), st.get_focus_id().as_str()), (false, "card:display"));
    tv_nav::switch_tab(&l, Tab::Home);
    assert!(!tv.get_bar_focused());
    tv_nav::set_sports_visible(&l, false);
}

/// Its own thread, for the timers.
#[test]
fn all_sections_by_remote() {
    std::thread::spawn(all_sections).join().unwrap();
}

fn all_sections() {
    let (l, t) = fixtures::windows();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    l.global::<Display>().set_dashboard_ui("windows".into());
    crate::callbacks::wire(&l, tx.clone());
    bridge::set_command_sender(tx);
    tv_nav::init(&l, tvdash_core::Layout::Tv);
    tv_nav::set_sports_visible(&l, true);
    tv_nav::sync(&l);
    let (ws, tv) = (l.global::<WindowsState>(), l.global::<TvUi>());
    let at = || ws.get_focus_id().to_string();
    let screen = || tv.get_screen().to_string();
    let go = |k: Key, to: &str| {
        press(&l, k.clone());
        assert_eq!(at(), to, "{k:?}");
    };
    let wait = |ms| i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
    // Zoomed out, the pictures are on screen, and the page isn't built.
    let zoom = || (ws.get_overview(), ws.get_covered(), ws.get_page_hidden());
    let film = |i: usize| {
        let mut m = fixtures::item(SourceKind::Plex, &format!("m{i}"), &format!("Film {i}"));
        m.extra.added_at = Some(Utc::now().timestamp() - 86_400 * i as i64 - 3600);
        m
    };
    apply_for_test(&l, &t, AppEvent::ContinueWatching(SourceKind::Plex, (0..8).map(film).collect()));
    apply_for_test(&l, &t, AppEvent::RecentlyAdded(SourceKind::Plex, (1..12).map(film).collect()));
    apply_for_test(&l, &t, AppEvent::SportsEvents(Ok(fixtures::schedule(&[6, 2]))));
    apply_for_test(&l, &t, AppEvent::Weather(Some(forecast())));

    // The previews: after a rest, and Back closes them.
    let preview = || {
        let cards = (ws.get_preview_cards().row_count(), ws.get_preview_facts().row_count(), ws.get_preview_games().row_count());
        (ws.get_preview_open(), ws.get_preview_title().to_string(), cards)
    };
    go(Key::UpArrow, "");
    assert!(!ws.get_preview_open());
    wait(160);
    assert_eq!(preview(), (true, crate::words::CONTINUE_WATCHING.to_owned(), (5, 0, 0)));
    for (tab, title, cards) in [
        (7, crate::words::TONIGHT, (0, 4, 0)), (2, crate::words::RECENTLY_ADDED, (5, 0, 0)), (3, "In progress", (0, 0, 0)),
        (4, "Live and next", (0, 0, 4)), (5, crate::words::SETTINGS, (0, 4, 0)),
    ] {
        ws.invoke_nav_hover(tab);
        assert!(!ws.get_preview_open());
        wait(160);
        assert_eq!(preview(), (true, title.to_owned(), cards));
        assert_eq!(screen(), "home");
    }
    press(&l, Key::Escape);
    assert_eq!((ws.get_preview_open(), ws.get_nav_focus(), tv.get_bar_focused()), (false, 5, true));
    // It doesn't come back by itself.
    tv_nav::sync(&l);
    wait(300);
    assert!(!ws.get_preview_open());
    go(Key::DownArrow, "resume");

    // Back on Home zooms out, and again zooms in.
    assert_eq!(zoom(), (false, false, false));
    go(Key::Escape, "win:home");
    assert_eq!((zoom(), ws.get_zoomed()), ((true, true, true), 0));
    let line = |i: usize| ws.get_windows().row_data(i).unwrap().line.to_string();
    assert_eq!(ws.get_windows().row_count(), 7);
    assert_eq!((line(0).as_str(), line(3).as_str(), line(5).as_str()), ("Film 0, 1 h left", "6 new movies", "6 games today"));
    go(Key::Escape, "resume");
    assert_eq!(zoom(), (false, true, true));
    wait(610);
    assert_eq!(zoom(), (false, true, false));
    wait(240);
    assert_eq!(zoom(), (false, false, false));

    // Into another section, and back to its window.
    go(Key::Escape, "win:home");
    for to in ["win:apps", "win:info", "win:library", "win:library"] {
        go(Key::RightArrow, to);
    }
    go(Key::DownArrow, "win:settings");
    go(Key::LeftArrow, "win:sports");
    go(Key::RightArrow, "win:settings");
    press(&l, Key::Return);
    assert_eq!((screen().as_str(), ws.get_zoomed(), zoom()), ("settings", 6, (false, true, true)));
    // OK once more does nothing: the page can't be seen yet.
    press(&l, Key::Return);
    assert_eq!((screen().as_str(), l.global::<crate::SettingsState>().get_section().as_str(), zoom()), ("settings", "", (false, true, true)));
    // Before it got there.
    wait(200);
    let veil = ws.get_veil();
    go(Key::Escape, "win:settings");
    assert_eq!(ws.get_veil(), veil);
    assert_eq!(zoom(), (true, true, true));
    wait(1000);
    assert_eq!(zoom(), (true, true, true));
    ws.invoke_activate("win:library".into());
    wait(610);
    assert_eq!((zoom(), ws.get_veil_from().as_str()), ((false, true, false), "home"));
    // Its first frame, and then what's behind it.
    wait(40);
    assert_eq!(zoom(), (false, true, false));
    wait(130);
    assert_eq!((screen().as_str(), zoom()), ("library", (false, false, false)));

    // A second click or OK on All sections returns to Library even after focus moves.
    for remote in [false, true] {
        ws.invoke_nav_open(-1);
        go(Key::LeftArrow, "win:info");
        if remote {
            go(Key::UpArrow, "");
            go(Key::LeftArrow, "");
            assert_eq!(ws.get_nav_focus(), -1);
            press(&l, Key::Return);
        } else {
            ws.invoke_nav_open(-1);
        }
        assert_eq!((screen().as_str(), ws.get_zoomed(), zoom()), ("library", 3, (false, true, true)));
        wait(610);
        wait(40);
        wait(130);
        assert_eq!(zoom(), (false, false, false));
    }

    // From the Library's picture to Home's.
    let veil = ws.get_veil();
    go(Key::Escape, "win:library");
    assert_eq!((ws.get_veil_from().as_str(), ws.get_veil()), ("library", veil + 1));
    // The nav, while zoomed out and over a title's page.
    go(Key::UpArrow, "");
    ws.invoke_nav_hover(1);
    press(&l, Key::Return);
    assert_eq!((screen().as_str(), zoom()), ("apps", (false, true, true)));
    tv_nav::push_movie(&l);
    ws.invoke_nav_open(-1);
    assert_eq!((at().as_str(), zoom()), ("win:apps", (true, true, true)));

    // What opens from elsewhere is there at once.
    tv_nav::push_movie(&l);
    assert_eq!((screen().as_str(), zoom()), ("movie", (false, false, false)));
    ws.invoke_nav_open(-1);
    tv_nav::go_home(&l);
    assert_eq!((at().as_str(), zoom()), ("resume", (false, false, false)));
    ws.invoke_nav_open(-1);
    tv_nav::switch_tab(&l, Tab::Sports);
    assert_eq!((screen().as_str(), zoom()), ("sports", (false, false, false)));

    // Without Sports there are six.
    tv_nav::set_sports_visible(&l, false);
    ws.invoke_nav_open(-1);
    assert_eq!((at().as_str(), ws.get_windows().row_count(), ws.get_pictures().row_count()), ("win:home", 6, 6));
    tv_nav::go_home(&l);
}

/// The forecast from the current hour on: 41° and falling, with rain two to five hours from now.
fn forecast() -> Weather {
    let hour = clock::now_local().duration_trunc(TimeDelta::hours(1)).unwrap();
    let rain = [5, 10, 60, 70, 65, 30, 10];
    let hourly = |i: usize| HourWeather {
        at: hour + TimeDelta::hours(i as i64),
        temp: 41.0 - (i as f64 * 0.8).min(8.0),
        code: 51,
        is_day: false,
        precip_pct: Some(rain.get(i).copied().unwrap_or(5)),
    };
    let codes = [3, 0, 63, 2, 73, 3];
    let daily = |i: usize| DayWeather {
        date: hour.date() + TimeDelta::days(i as i64), high: 49.0 - i as f64 * 3.0, low: 36.0 - i as f64 * 3.0, code: codes[i], precip_pct: None,
    };
    Weather {
        temperature: 41.2, code: 3, condition: "Overcast".into(), high: Some(43.0), low: Some(33.0), feels_like: None, is_day: false,
        wind: None, humidity: None, hourly: (0..30).map(hourly).collect(), daily: (0..6).map(daily).collect(),
    }
}

/// Charging for an hour from 80 %, and full in 8 more.
fn charging() -> ChargeEvent {
    let now = Utc::now();
    ChargeEvent::Session {
        target_pct: 100,
        session: Some(ChargeSession {
            start_pct: 80, band: ChargeBand::Normal, minutes_per_pct: 27.0, plugged_in_at: now - TimeDelta::hours(1), needed_pct: 20,
            minutes: 540, stop_at: now + TimeDelta::hours(8),
        }),
    }
}

#[test]
fn information_by_remote() {
    std::thread::spawn(information).join().unwrap();
}

fn information() {
    let (l, t) = fixtures::windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    l.global::<Display>().set_dashboard_ui("windows".into());
    crate::callbacks::wire(&l, tx.clone());
    bridge::set_command_sender(tx);
    tv_nav::init(&l, tvdash_core::Layout::Tv);
    let (ws, tv, info) = (l.global::<WindowsState>(), l.global::<TvUi>(), l.global::<InfoState>());
    let at = || ws.get_focus_id().to_string();
    let go = |k: Key, to: &str| {
        press(&l, k.clone());
        assert_eq!(at(), to, "{k:?}");
    };
    let hour = |i: usize| ws.get_inf_hours().row_data(i).unwrap().id.to_string();
    let mut checks = || std::iter::from_fn(|| rx.try_recv().ok()).filter(|c| matches!(c, Command::CheckLeaf)).count();

    // Without Leaf there is no button: ▲ goes to the nav.
    apply_for_test(&l, &t, AppEvent::Weather(Some(forecast())));
    tv_nav::switch_tab(&l, Tab::Information);
    assert_eq!((at(), ws.get_inf_hours().row_count(), ws.get_inf_days().row_count()), (hour(0), 12, 5));
    assert!(ws.get_inf_leaf().is_empty() && ws.get_inf_leaf_path().is_empty() && !ws.get_inf_temp_path().is_empty());
    go(Key::UpArrow, "");
    assert!(tv.get_bar_focused());
    go(Key::DownArrow, &hour(0));

    // It's plugged in while the page is open. OK on an hour doesn't check it.
    apply_for_test(&l, &t, AppEvent::Charge(charging()));
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(10));
    assert_eq!(at(), hour(0));
    assert!(ws.get_inf_leaf().starts_with("Leaf full by ") && !ws.get_inf_leaf_path().is_empty());
    assert_eq!((ws.get_inf_hours().row_data(0).unwrap().leaf.as_str(), ws.get_inf_hours().row_data(11).unwrap().leaf.as_str()), ("Leaf 82%", "Leaf 100%"));
    go(Key::LeftArrow, &hour(0));
    for i in 1..12 {
        go(Key::RightArrow, &hour(i));
    }
    go(Key::RightArrow, &hour(11));
    go(Key::DownArrow, &hour(11));
    checks();
    assert!(tv_nav::key(&l, "
"));
    assert_eq!(checks(), 0);
    go(Key::UpArrow, "check");
    assert!(tv_nav::key(&l, "
"));
    assert_eq!(checks(), 1);
    go(Key::DownArrow, &hour(11));

    // An advisory is on the left, over the headline.
    info.set_has_alert(true);
    tv_nav::sync(&l);
    assert_eq!(at(), hour(11));
    go(Key::UpArrow, "check");
    go(Key::LeftArrow, "advisory");
    go(Key::RightArrow, "check");
    ws.invoke_hover(hour(2).into());
    go(Key::UpArrow, "advisory");
    go(Key::DownArrow, &hour(2));
    go(Key::UpArrow, "advisory");
    // It ends.
    info.set_has_alert(false);
    tv_nav::sync(&l);
    assert_eq!(at(), hour(0));
    press(&l, Key::Escape);
    assert_eq!(tv.get_screen(), "home");
}

/// Its own thread: what's playing and what was last played is kept per thread.
#[test]
fn home_and_apps_by_remote() {
    std::thread::spawn(home_and_apps).join().unwrap();
}

fn home_and_apps() {
    let (l, t) = fixtures::windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    l.global::<Display>().set_dashboard_ui("windows".into());
    crate::callbacks::wire(&l, tx.clone());
    bridge::set_command_sender(tx);
    tv_nav::init(&l, tvdash_core::Layout::Tv);
    let (ws, tv) = (l.global::<WindowsState>(), l.global::<TvUi>());
    let at = || ws.get_focus_id().to_string();
    let go = |k: Key, to: &str| {
        press(&l, k.clone());
        assert_eq!(at(), to, "{k:?}");
    };
    let ok = || assert!(tv_nav::key(&l, "\n"));
    let mut played = || {
        std::iter::from_fn(|| rx.try_recv().ok()).find_map(|c| if let Command::Play(it) = c { Some((it.id, it.resume_ms)) } else { None })
    };

    // Nothing to continue: Home leads to the Library.
    assert_eq!((at().as_str(), ws.get_home_buttons().row_count(), ws.get_home_title().as_str()), ("resume", 1, crate::words::NOTHING_QUEUED));

    let film = |i: usize| fixtures::item(SourceKind::Plex, &format!("m{i}"), &format!("Film {i}"));
    let mut episode = film(0);
    (episode.kind, episode.title) = (MediaKind::Episode, "Severance".into());
    (episode.subtitle, episode.episode_label) = (Some("Trojan's Horse".into()), Some("S2 · E5".into()));
    // Another episode of what's on top doesn't show again, and neither does a new title to continue.
    let mut same = episode.clone();
    same.id = "other".into();
    let mut watching = vec![episode, same];
    watching.extend((1..9).map(film));
    apply_for_test(&l, &t, AppEvent::ContinueWatching(SourceKind::Plex, watching));
    apply_for_test(&l, &t, AppEvent::RecentlyAdded(SourceKind::Plex, vec![film(1), film(20), film(21), film(22)]));
    let tile = |i: usize| AppTile { id: format!("app{i}").into(), name: format!("App {i}").into(), ..Default::default() };
    let tiles = |n: usize| ModelRc::new(VecModel::from((0..n).map(tile).collect::<Vec<_>>()));
    l.global::<HomeState>().set_apps_bar(tiles(7));
    l.global::<AppsPage>().set_apps(tiles(20));
    tv_nav::sync(&l);

    let keys = |m: ModelRc<crate::UpNextCard>| m.iter().map(|c| c.key.to_string()).collect::<Vec<_>>();
    assert_eq!(keys(ws.get_watching()), ["m1", "m2", "m3", "m4", "m5"]);
    assert_eq!(keys(ws.get_added()), ["m20", "m21"]);
    assert_eq!(ws.get_home_title(), "Severance");
    assert_eq!(ws.get_home_kicker(), format!("{} · Season 2, Episode 5", crate::words::UP_NEXT));
    assert_eq!(ws.get_home_line(), "“Trojan's Horse” · 1 h left");

    ok();
    assert_eq!(played(), Some(("m0".into(), Some(3_600_000))));
    go(Key::RightArrow, "page");
    go(Key::RightArrow, "start");
    ok();
    assert_eq!(played(), Some(("m0".into(), None)));
    go(Key::LeftArrow, "page");
    go(Key::LeftArrow, "resume");
    go(Key::DownArrow, "item:m1");
    go(Key::UpArrow, "resume");
    go(Key::DownArrow, "item:m1");
    for to in ["item:m2", "item:m3", "item:m4", "item:m5", "new:m20", "new:m21", "app:app0", "app:app1"] {
        go(Key::RightArrow, to);
        if to == "new:m20" {
            ok();
            assert_eq!(played().map(|p| p.0).as_deref(), Some("m20"));
        }
    }
    go(Key::DownArrow, "app:app3");
    go(Key::LeftArrow, "app:app2");
    go(Key::UpArrow, "app:app0");
    // Up to the buttons, to the nav, and back to the same button.
    press(&l, Key::UpArrow);
    let button = at();
    assert!(["page", "start"].contains(&button.as_str()), "{button}");
    go(Key::UpArrow, "");
    assert!(tv.get_bar_focused());
    go(Key::DownArrow, &button);

    // Apps: six in a row, and the button above them.
    go(Key::UpArrow, "");
    press(&l, Key::RightArrow);
    assert_eq!((tv.get_screen().as_str(), ws.get_nav_focus()), ("home", 1));
    go(Key::Return, "app:app0");
    assert_eq!((tv.get_screen().as_str(), tv.get_bar_focused()), ("apps", false));
    go(Key::RightArrow, "app:app1");
    go(Key::DownArrow, "app:app7");
    assert_eq!(ws.get_app().id, "app7");
    go(Key::UpArrow, "app:app1");
    go(Key::UpArrow, "add");
    assert_eq!(ws.get_app().id, "app1");
    go(Key::DownArrow, "app:app1");
    for to in ["app:app7", "app:app13", "app:app19"] {
        go(Key::DownArrow, to);
    }
    // It ends there.
    press(&l, Key::DownArrow);
    assert_eq!(at(), "app:app19");
    // The mouse moves the same focus.
    ws.invoke_hover("app:app3".into());
    assert_eq!((at().as_str(), ws.get_app().id.as_str()), ("app:app3", "app3"));
    assert_eq!(super::press_all(&l), 21);
    l.global::<crate::SiteEditor>().set_open(false);

    // Back, and everything on Home once more.
    go(Key::Escape, "win:apps");
    go(Key::Escape, "resume");
    assert_eq!(tv.get_screen(), "home");
    l.global::<HomeState>().set_apps_bar(tiles(7));
    tv_nav::sync(&l);
    assert_eq!(super::press_all(&l), 3 + 5 + 2 + 4);
}

/// Its own thread, for the same reason.
#[test]
fn library_by_remote() {
    std::thread::spawn(library).join().unwrap();
}

fn library() {
    let (l, t) = fixtures::windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    l.global::<Display>().set_dashboard_ui("windows".into());
    crate::callbacks::wire(&l, tx.clone());
    bridge::set_command_sender(tx);
    tv_nav::init(&l, tvdash_core::Layout::Tv);
    bridge::set_media_tab(&l, "movies");
    let (ws, tv, lib) = (l.global::<WindowsState>(), l.global::<TvUi>(), l.global::<Library>());
    let at = || ws.get_focus_id().to_string();
    let go = |k: Key, to: &str| {
        press(&l, k.clone());
        assert_eq!(at(), to, "{k:?}");
    };
    let ok = || assert!(tv_nav::key(&l, "\n"));
    let films = |r: std::ops::Range<usize>| -> Vec<_> {
        r.map(|i| fixtures::item(SourceKind::Plex, &format!("m{i}"), &format!("Film {i}"))).collect()
    };
    let view = || ws.get_lib_view().to_string();
    let texts = || (ws.get_lib_heading().to_string(), ws.get_lib_pager().to_string());
    let said = |heading: &str, pager: &str| (heading.to_owned(), pager.to_owned());

    // Nothing there yet.
    tv_nav::switch_tab(&l, Tab::Library);
    assert_eq!((at().as_str(), view().as_str()), ("tab:movies", "library"));
    apply_for_test(&l, &t, AppEvent::ContinueWatching(SourceKind::Plex, films(0..3)));
    apply_for_test(&l, &t, AppEvent::LibraryShelves(LibraryShelves {
        recently_released: films(20..38), added_this_week: films(40..46), ..Default::default()
    }));
    // It wasn't used yet, so focus goes to what loaded.
    assert_eq!((at().as_str(), texts()), ("item:m0", said(crate::words::CONTINUE_WATCHING, "1 of 3")));
    assert_eq!((ws.get_lib_title().as_str(), ws.get_lib_line().as_str(), ws.get_lib_progress()), ("Film 0", "2 h · 1 h left", 0.5));

    // ▼ and ▲ bring the other shelves, each on the title last focused there.
    go(Key::RightArrow, "item:m1");
    go(Key::RightArrow, "item:m2");
    go(Key::RightArrow, "item:m2");
    press(&l, Key::DownArrow);
    assert_eq!(texts(), said(crate::words::RECENTLY_ADDED, "2 of 3"));
    press(&l, Key::DownArrow);
    assert_eq!((texts(), ws.get_lib_titles().row_count()), (said(crate::words::RECENTLY_RELEASED, "3 of 3"), 8));
    press(&l, Key::RightArrow);
    let released = at();
    go(Key::DownArrow, &released);
    press(&l, Key::UpArrow);
    go(Key::UpArrow, "item:m2");
    go(Key::UpArrow, "tab:movies");
    go(Key::RightArrow, "tab:tv");
    go(Key::RightArrow, "browse");
    go(Key::UpArrow, "");
    assert!(tv.get_bar_focused());
    go(Key::DownArrow, "browse");
    go(Key::DownArrow, "item:m2");
    ok();
    assert_eq!(tv.get_screen(), "movie");
    go(Key::Escape, "item:m2");
    assert_eq!(tv.get_screen(), "library");

    // Browse all: the letters without titles are passed over.
    let mut answer = || {
        let asked = std::iter::from_fn(|| rx.try_recv().ok()).filter(|c| matches!(c, Command::BrowseLetter { .. })).last();
        let Some(Command::BrowseLetter { request_id, is_tv, letter, sort, genre }) = asked else { return None };
        let letter_counts = if letter.is_empty() { vec![("F".to_owned(), 40), ("S".to_owned(), 3)] } else { vec![] };
        let asked = (is_tv, letter.clone());
        let items = if is_tv { vec![] } else { films(0..40) };
        apply_for_test(&l, &t, AppEvent::BrowseItems { request_id, is_tv, letter, sort, genre, items, total: 40, letter_counts });
        Some(asked)
    };
    ws.invoke_hover("browse".into());
    ok();
    assert_eq!((at().as_str(), view().as_str()), ("letter:0", "letters"));
    // Before the counts are there, only All opens.
    go(Key::RightArrow, "letter:1");
    ok();
    assert_eq!(view(), "letters");
    assert_eq!(answer(), Some((false, String::new())));
    assert_eq!(at(), "letter:0");
    go(Key::DownArrow, "letter:7");
    go(Key::DownArrow, "letter:20");
    go(Key::UpArrow, "letter:7");
    assert_eq!(ws.get_letters().row_data(7).unwrap().line, "40 movies");
    ok();
    assert_eq!((at().as_str(), view().as_str(), ws.get_lib_titles().row_count()), ("back", "letter", 0));
    assert_eq!(answer(), Some((false, "F".to_owned())));
    assert_eq!((at().as_str(), texts()), ("item:m0", said("F · 40 movies", "1 of 5")));
    go(Key::DownArrow, "item:m8");
    go(Key::RightArrow, "item:m9");
    for to in ["item:m17", "item:m25", "item:m33", "item:m33"] {
        go(Key::DownArrow, to);
    }
    assert_eq!(texts().1, "5 of 5");
    // A title's page leads back to it.
    ok();
    assert_eq!(tv.get_screen(), "movie");
    go(Key::Escape, "item:m33");
    assert_eq!((tv.get_screen().as_str(), view().as_str()), ("library", "letter"));
    for to in ["item:m25", "item:m17", "item:m9", "item:m1", "back", ""] {
        go(Key::UpArrow, to);
    }
    go(Key::DownArrow, "back");
    go(Key::DownArrow, "item:m1");
    // The wheel turns the rows too.
    tv.invoke_scroll_panorama(-60.0);
    assert_eq!(at(), "item:m9");
    go(Key::Escape, "letter:7");
    go(Key::UpArrow, "letter:0");
    // The same ten as long as Browse all is open.
    ok();
    assert_eq!((at().as_str(), texts()), ("item:m0", said("10 random picks", "1 of 2")));
    go(Key::Escape, "letter:0");
    go(Key::UpArrow, "tab:movies");
    go(Key::RightArrow, "tab:tv");
    ok();
    assert_eq!((at().as_str(), lib.get_media_tab().as_str(), view().as_str()), ("tab:tv", "tv", "letters"));
    assert_eq!(answer(), Some((true, String::new())));
    ws.invoke_hover("tab:movies".into());
    ok();
    assert_eq!(answer(), Some((false, String::new())));
    go(Key::Escape, "browse");
    assert_eq!((tv.get_screen().as_str(), view().as_str()), ("library", "library"));
    press(&l, Key::Escape);
    assert_eq!(tv.get_screen(), "home");

    // Coming from another section, it starts on the shelves.
    tv_nav::switch_tab(&l, Tab::Library);
    ws.invoke_activate("browse".into());
    assert_eq!(view(), "letters");
    tv_nav::go_home(&l);
    tv_nav::switch_tab(&l, Tab::Library);
    assert_eq!(view(), "library");
    apply_for_test(&l, &t, AppEvent::LibraryShelves(LibraryShelves { recently_released: films(20..38), ..Default::default() }));
    assert!(super::press_all(&l) > 3);
}

/// Its own thread, for the same reason.
#[test]
fn movie_and_show_by_remote() {
    std::thread::spawn(movie_and_show).join().unwrap();
}

fn person(i: usize) -> Person {
    Person { name: format!("Person {i}"), role: "Role".into(), thumb: None }
}

fn movie(people: usize) -> MovieDetail {
    MovieDetail {
        item: fixtures::item(SourceKind::Plex, "m1", "Some Film"), summary: "What it is about.".into(), year: Some(2013),
        content_rating: Some("PG-13".into()), audience_rating: None, genres: vec!["Action".into(), "Drama".into(), "War".into()],
        duration_ms: 146 * 60_000, view_offset_ms: 60 * 60_000, view_count: 0, last_viewed_at: None, resolution: None, hdr: None,
        audio: None, crew: vec![person(0)], cast: (1..people).map(person).collect(), collections: vec![], art: None, thumb: None,
        primary_extra_key: None,
    }
}

fn extra() -> ExtraItem {
    ExtraItem { item: fixtures::item(SourceKind::Plex, "x1", "Teaser"), kind: ExtraKind::Trailer, duration_ms: Some(120_000) }
}

fn movie_link() -> CollectionLink {
    CollectionLink {
        key: "c1".into(), title: "Some Films".into(), position: 3, total: 5, watched: 2, next_unwatched: Some("Third".into()),
        poster: None, first: vec![fixtures::item(SourceKind::Plex, "m1", "Some Film")],
    }
}

fn episode(s: u32, i: u32) -> EpisodeInfo {
    EpisodeInfo {
        rating_key: format!("k{s}e{i}"), index: i, season_index: s, title: format!("Part {i}"), summary: None,
        duration_ms: Some(43 * 60_000), view_offset_ms: (i == 10).then_some(17 * 60_000), view_count: u32::from(i < 10),
        thumb: None, originally_available_at: None,
    }
}

fn episodes(s: u32) -> AppEvent {
    AppEvent::SeasonEpisodes { season_key: format!("k{s}"), result: Ok((1..=22).map(|i| episode(s, i)).collect()) }
}

/// Specials and `n` seasons of 22 episodes. The next one is S3 E10.
fn show(n: u32) -> ShowDetail {
    let season = |i: u32| SeasonInfo {
        rating_key: format!("k{i}"), index: i, title: format!("Season {i}"), leaf_count: 22, viewed_leaf_count: 0, thumb: None,
        summary: None, year: None,
    };
    let mut item = fixtures::item(SourceKind::Plex, "s1", "Some Show");
    item.kind = MediaKind::Series;
    ShowDetail {
        item, seasons: (0..=n).map(season).collect(), up_next_season_key: Some("k3".into()), up_next_episode: Some(episode(3, 10)),
    }
}

fn movie_and_show() {
    let (l, t) = fixtures::windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    l.global::<Display>().set_dashboard_ui("windows".into());
    crate::callbacks::wire(&l, tx.clone());
    bridge::set_command_sender(tx);
    tv_nav::init(&l, tvdash_core::Layout::Tv);
    let (ws, tv, lib) = (l.global::<WindowsState>(), l.global::<TvUi>(), l.global::<Library>());
    let at = || ws.get_focus_id().to_string();
    let screen = || tv.get_screen().to_string();
    let go = |k: Key, to: &str| {
        press(&l, k.clone());
        assert_eq!(at(), to, "{k:?}");
    };
    let ok = || assert!(tv_nav::key(&l, "\n"));
    let send = |e| apply_for_test(&l, &t, e);
    let mut sent = || std::iter::from_fn(|| rx.try_recv().ok()).collect::<Vec<_>>();
    let rest = || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(260));

    // A movie: Back until it's loaded, then Resume.
    tv_nav::switch_tab(&l, Tab::Library);
    lib.invoke_open_movie("m1".into());
    assert_eq!((screen().as_str(), at().as_str(), ws.get_det_line().as_str()), ("movie", "back", crate::words::LOADING));
    send(AppEvent::MovieDetail(Box::new(movie(20))));
    assert_eq!((at().as_str(), ws.get_det_rows().row_count(), ws.get_det_pager().as_str()), ("resume", 8, "1 of 3"));
    assert_eq!(ws.get_det_line(), "2013 · 2 h 26 min · PG-13 · Action, Drama");
    assert_eq!(ws.get_det_left(), "1 h 26 min left");
    send(AppEvent::MovieExtras { movie_key: "m1".into(), extras: vec![extra()] });
    send(AppEvent::MovieCollection { movie_key: "m1".into(), link: Some(movie_link()) });
    for to in ["start", "trailer", "watched", "watched"] {
        go(Key::RightArrow, to);
    }
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::SetMovieWatched { watched: true, .. })));
    // The cast comes a row at a time.
    go(Key::DownArrow, "tab:cast");
    go(Key::DownArrow, "person:0");
    go(Key::RightArrow, "person:1");
    go(Key::DownArrow, "person:9");
    go(Key::DownArrow, "person:17");
    assert_eq!((ws.get_det_rows().row_count(), ws.get_det_pager().as_str()), (4, "3 of 3"));
    go(Key::DownArrow, "person:17");
    go(Key::UpArrow, "person:9");
    tv.invoke_scroll_panorama(60.0);
    assert_eq!(at(), "person:1");
    go(Key::UpArrow, "tab:cast");
    // A tab opens when focus gets there.
    go(Key::RightArrow, "tab:extras");
    assert_eq!(ws.get_det_tab(), "tab:extras");
    go(Key::DownArrow, "extra:x1");
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::PlayExtra(k) if k == "x1")));
    go(Key::UpArrow, "tab:extras");
    go(Key::RightArrow, "tab:collection");
    go(Key::DownArrow, "collection");
    ok();
    assert_eq!(screen(), "collection");
    go(Key::Escape, "collection");
    assert_eq!(screen(), "movie");
    go(Key::UpArrow, "tab:collection");
    go(Key::UpArrow, "watched");
    go(Key::UpArrow, "back");
    go(Key::UpArrow, "");
    go(Key::DownArrow, "back");
    ok();
    assert_eq!(screen(), "library");

    // A show: ▶ from the buttons goes to the next episode, which has the one before it above.
    lib.invoke_open_show("s1".into());
    assert_eq!((screen().as_str(), at().as_str()), ("show", "back"));
    sent();
    send(AppEvent::ShowDetail(Ok(show(6))));
    assert_eq!((at().as_str(), ws.get_det_empty().as_str()), ("resume", crate::words::LOADING));
    assert_eq!((ws.get_det_buttons().row_data(0).unwrap().label.as_str(), ws.get_det_next().as_str()), ("Resume S3 E10", "S3 E10 · Part 10"));
    assert!(sent().iter().any(|c| matches!(c, Command::LoadShowPeople(k) if k == "s1")));
    send(episodes(3));
    assert_eq!((ws.get_det_rows().row_count(), ws.get_det_top()), (23, 8));
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::PlayRatingKey { rating_key, resume: true } if rating_key == "k3e10")));
    go(Key::RightArrow, "start");
    go(Key::RightArrow, "ep:k3e10");
    go(Key::LeftArrow, "season:k3");
    go(Key::RightArrow, "ep:k3e10");
    for _ in 0..12 {
        press(&l, Key::DownArrow);
    }
    // After the last episode, the next season.
    assert_eq!((at().as_str(), ws.get_det_top()), ("ep:k3e22", 15));
    go(Key::DownArrow, "after:k4");
    ok();
    assert_eq!((at().as_str(), ws.get_det_season().as_str(), ws.get_det_rows().row_count()), ("season:k4", "season:k4", 0));
    assert!(sent().iter().any(|c| matches!(c, Command::LoadSeasonEpisodes(k) if k == "k4")));
    send(episodes(4));
    assert_eq!((ws.get_det_rows().row_count(), ws.get_det_top()), (23, 0));

    // A season loads after a rest, or on the way to its episodes. Specials are last.
    go(Key::DownArrow, "season:k5");
    assert_eq!(ws.get_det_season(), "season:k4");
    rest();
    assert_eq!((at().as_str(), ws.get_det_season().as_str()), ("season:k5", "season:k5"));
    go(Key::DownArrow, "season:k6");
    go(Key::RightArrow, "season:k6");
    assert_eq!(ws.get_det_season(), "season:k6");
    go(Key::DownArrow, "season:k0");
    rest();
    send(episodes(0));
    assert_eq!(ws.get_det_rows().row_count(), 22);
    go(Key::RightArrow, "ep:k0e1");
    go(Key::UpArrow, "tab:episodes");
    // Cast and extras come later, each with a tab.
    send(AppEvent::ShowPeople { show_key: "s1".into(), people: (0..3).map(person).collect() });
    send(AppEvent::ShowExtras { show_key: "s1".into(), extras: vec![extra()] });
    assert_eq!((at().as_str(), ws.get_det_tabs().row_count(), ws.get_det_buttons().row_count()), ("tab:episodes", 3, 3));
    go(Key::RightArrow, "tab:cast");
    go(Key::DownArrow, "person:0");
    assert!(super::press_all(&l) >= 3);

    // Twenty seasons: the list scrolls.
    lib.invoke_open_show("s1".into());
    send(AppEvent::ShowDetail(Ok(show(20))));
    send(episodes(3));
    ws.invoke_hover("season:k3".into());
    for _ in 0..17 {
        press(&l, Key::DownArrow);
    }
    assert_eq!((at().as_str(), ws.get_det_season_top()), ("season:k20", 12));

    // It failed to load.
    lib.invoke_open_show("s2".into());
    send(AppEvent::ShowDetail(Err("no".into())));
    assert_eq!((at().as_str(), ws.get_det_tabs().row_count()), ("back", 0));
    assert!(ws.get_det_line().starts_with("Couldn't load"));
    tv_nav::go_home(&l);
}

/// Its own thread, for the same reason.
#[test]
fn collections_by_remote() {
    std::thread::spawn(collections).join().unwrap();
}

fn info(id: &str, title: &str, n: usize) -> CollectionInfo {
    CollectionInfo {
        rating_key: id.into(), title: title.into(), child_count: n as u32, watched_count: 0, smart: false, thumb: None,
        summary: None, min_year: None, max_year: None, total_duration_ms: 0,
    }
}

/// One movie every 2 years from 1960; the first `seen` are watched.
fn movies_of(id: &str, title: &str, n: usize, seen: usize) -> AppEvent {
    let film = |i: usize| {
        let mut m = fixtures::item(SourceKind::Plex, &format!("{id}m{i}"), &format!("Film {i:02}"));
        (m.resume_ms, m.extra.year, m.extra.view_count) = (None, Some(1960 + 2 * i as u32), Some(u32::from(i < seen)));
        m
    };
    AppEvent::CollectionDetail(Ok(CollectionDetail {
        collection: info(id, title, n), items: (0..n).map(film).collect(), watched_keys: vec![], up_next_key: None,
    }))
}

fn collections() {
    let (l, t) = fixtures::windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    l.global::<Display>().set_dashboard_ui("windows".into());
    crate::callbacks::wire(&l, tx.clone());
    bridge::set_command_sender(tx);
    tv_nav::init(&l, tvdash_core::Layout::Tv);
    let (ws, tv, lib) = (l.global::<WindowsState>(), l.global::<TvUi>(), l.global::<Library>());
    let at = || ws.get_focus_id().to_string();
    let screen = || tv.get_screen().to_string();
    let title = || ws.get_col_title().to_string();
    let go = |k: Key, to: &str| {
        press(&l, k.clone());
        assert_eq!(at(), to, "{k:?}");
    };
    let ok = || assert!(tv_nav::key(&l, "\n"));
    let send = |e| apply_for_test(&l, &t, e);
    let mut opened = || {
        let keys = std::iter::from_fn(|| rx.try_recv().ok()).filter_map(|c| match c {
            Command::OpenCollection(k) | Command::OpenMovie(k) => Some(k),
            _ => None,
        });
        keys.collect::<Vec<_>>()
    };

    // Nothing there yet: focus is in the nav.
    bridge::set_media_tab(&l, "movies");
    tv_nav::switch_tab(&l, Tab::Collections);
    assert_eq!((at().as_str(), tv.get_bar_focused()), ("", true));
    // A to Z without the article. The first one loads at once.
    let collections = vec![info("b", "The Beta", 14), info("a", "Alpha", 3), info("c", "Century", 100)];
    send(AppEvent::LibraryShelves(LibraryShelves { collections, ..Default::default() }));
    go(Key::DownArrow, "coll:a");
    assert_eq!(ws.get_col_heading(), "3 collections, A–Z");
    assert!(opened().contains(&"a".to_string()));
    assert_eq!((ws.get_col_line().as_str(), ws.get_col_fan().row_count()), ("3 movies", 3));
    send(movies_of("a", "Alpha", 3, 1));
    assert_eq!((ws.get_col_line().as_str(), ws.get_col_next().as_str()), ("3 movies · 1960–1964 · 1 watched", "Next: Film 01 (1962)"));
    let fan = |i: usize| ws.get_col_fan().row_data(i).unwrap();
    assert!(fan(0).watched && fan(1).next && !fan(2).next);
    assert_eq!(ws.get_col_cards().row_data(0).unwrap().note, "1 of 3");

    // The next one has empty cards until it's there. It loads after a rest.
    go(Key::RightArrow, "coll:b");
    assert_eq!((title().as_str(), ws.get_col_fan().row_count(), fan(0).title.as_str()), ("The Beta", 6, ""));
    assert_eq!((ws.get_col_more().as_str(), ws.get_col_next().as_str()), ("+8 more", ""));
    assert!(opened().is_empty());
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(260));
    assert_eq!(opened(), ["b"]);
    send(movies_of("b", "The Beta", 14, 3));
    assert_eq!((fan(0).title.as_str(), fan(1).next, ws.get_col_more().as_str()), ("Film 02", true, "+8 more"));

    // One collection opens on the next movie.
    ok();
    assert_eq!((screen().as_str(), at().as_str(), title().as_str()), ("collection", "item:bm3", "Film 03"));
    assert_eq!((ws.get_col_back().as_str(), ws.get_col_heading().as_str()), ("‹ Collections", "The Beta · 3 of 14 watched"));
    assert_eq!((ws.get_col_line().as_str(), ws.get_col_decades().row_count()), ("1966 · Next to watch", 3));
    // Decades go to their first movie.
    go(Key::UpArrow, "decade:1960");
    assert_eq!(title(), "Film 03");
    go(Key::RightArrow, "decade:1970");
    assert_eq!((title().as_str(), ws.get_col_decade().as_str()), ("Film 05", "decade:1970"));
    go(Key::RightArrow, "decade:1980");
    go(Key::DownArrow, "item:bm10");
    opened();
    ok();
    assert_eq!((screen().as_str(), opened()), ("movie", vec!["bm10".to_string()]));
    // Back: what's watched may have changed.
    go(Key::Escape, "item:bm10");
    assert_eq!((screen().as_str(), opened()), ("collection", vec!["b".to_string()]));
    go(Key::LeftArrow, "resume");
    go(Key::RightArrow, "page");
    go(Key::RightArrow, "item:bm10");
    go(Key::LeftArrow, "resume");
    go(Key::UpArrow, "back");
    go(Key::RightArrow, "order");
    go(Key::RightArrow, "hide");
    // The filter and the order keep the movie.
    ok();
    assert_eq!((at().as_str(), ws.get_col_posters().row_count(), ws.get_col_hide().as_str()), ("hide", 11, crate::words::SHOW_WATCHED));
    assert_eq!(title(), "Film 10");
    go(Key::LeftArrow, "order");
    ok();
    assert_eq!((ws.get_col_order().as_str(), ws.get_col_decades().row_count()), (crate::words::ORDER_TITLE, 0));
    assert_eq!((title().as_str(), ws.get_col_posters_y()), ("Film 10", 167.0));
    go(Key::UpArrow, "");
    go(Key::DownArrow, "order");

    // Another one on top, then back twice.
    lib.invoke_open_collection("a".into());
    assert_eq!((at().as_str(), ws.get_col_back().as_str()), ("item:am1", "‹ Back"));
    go(Key::Escape, "order");
    assert_eq!((screen().as_str(), ws.get_col_heading().as_str()), ("collection", "The Beta · 3 of 14 watched"));
    go(Key::Escape, "coll:b");
    assert_eq!(screen(), "collections");

    // A hundred movies: two rows fit below that many decades.
    lib.invoke_open_collection("c".into());
    assert_eq!((at().as_str(), ws.get_col_empty().as_str()), ("back", crate::words::LOADING));
    send(movies_of("c", "Century", 100, 60));
    assert_eq!((at().as_str(), ws.get_col_top()), ("item:cm60", 11));
    for _ in 0..12 {
        press(&l, Key::DownArrow);
    }
    assert_eq!((at().as_str(), ws.get_col_top()), ("item:cm95", 18));
    tv.invoke_scroll_panorama(60.0);
    assert_eq!((at().as_str(), ws.get_col_top()), ("item:cm95", 17));
    assert!(super::press_all(&l) > 100);
    tv_nav::switch_tab(&l, Tab::Collections);
    assert_eq!(super::press_all(&l), 3);
    tv_nav::go_home(&l);
}

/// Its own thread, for the same reason.
#[test]
fn sports_by_remote() {
    std::thread::spawn(sports).join().unwrap();
}

fn sports() {
    let (l, t) = fixtures::windows();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    l.global::<Display>().set_dashboard_ui("windows".into());
    crate::callbacks::wire(&l, tx.clone());
    bridge::set_command_sender(tx);
    tv_nav::init(&l, tvdash_core::Layout::Tv);
    tv_nav::set_sports_visible(&l, true);
    let (ws, tv) = (l.global::<WindowsState>(), l.global::<TvUi>());
    let at = || ws.get_focus_id().to_string();
    let go = |k: Key, to: &str| {
        press(&l, k.clone());
        assert_eq!(at(), to, "{k:?}");
    };
    let ok = || assert!(tv_nav::key(&l, "\n"));
    let send = |e| apply_for_test(&l, &t, e);
    let mut sent = || std::iter::from_fn(|| rx.try_recv().ok()).collect::<Vec<_>>();
    // The day and the league last asked for.
    let asked = |c: Vec<Command>| {
        c.into_iter().rev().find_map(|c| if let Command::LoadScoreboard { day, show, .. } = c { Some((day, show)) } else { None })
    };
    let heads = || ws.get_sp_headings().iter().map(|h| h.label.to_string()).collect::<Vec<_>>();
    let counts = || (ws.get_sp_large().row_count(), ws.get_sp_cards().row_count(), ws.get_sp_periods().row_count());

    // It opens on Competitions, loads on the way in, and starts on the first game.
    tv_nav::switch_tab(&l, Tab::Sports);
    assert_eq!((tv.get_sports_tab().as_str(), at().as_str()), ("competitions", "tab:competitions"));
    assert!(sent().iter().any(|c| matches!(c, Command::LoadSportsEvents { schedule, .. } if schedule.is_empty())));
    send(AppEvent::SportsEvents(Ok(fixtures::schedule(&[4, 2]))));
    assert_eq!((at().as_str(), counts()), ("game:1", (3, 1, 0)));

    // The Scoreboard loads when it's opened.
    go(Key::UpArrow, "tab:competitions");
    go(Key::LeftArrow, "tab:scoreboard");
    ok();
    assert_eq!((at().as_str(), asked(sent())), ("tab:scoreboard", Some((String::new(), String::new()))));
    send(AppEvent::Scoreboard(Ok(fixtures::scores(2, 5, 9))));
    go(Key::DownArrow, "game:l0");
    assert_eq!((at().as_str(), counts()), ("game:l0", (2, 14, 8)));
    assert_eq!(heads(), ["Upcoming · 5", "Final · 9"]);
    let first = ws.get_sp_large().row_data(0).unwrap();
    assert_eq!((first.status.as_str(), first.live, first.away_weight, first.home_weight), ("2nd · 8:12", true, 700, 400));
    assert_eq!(ws.get_sp_cards().row_data(0).unwrap().away_weight, 600);

    // The backdrop has the color of the logo, once that's there.
    let before = ws.get_sp_away_tone();
    let image = RgbaImage { width: 2, height: 1, pixels: vec![200, 20, 20, 255, 0, 0, 0, 0] };
    send(AppEvent::SportsLogo { url: "https://x/l0.png".into(), image });
    let tone = ws.get_sp_away_tone();
    assert!(tone != before && tone.red() > 2 * tone.blue(), "{tone:?}");

    // Rows go by place.
    for (k, to) in [
        (Key::DownArrow, "game:u1"), (Key::DownArrow, "game:f1"), (Key::DownArrow, "game:f8"), (Key::DownArrow, "game:f8"),
        (Key::LeftArrow, "game:f7"), (Key::UpArrow, "game:f0"), (Key::UpArrow, "game:u0"), (Key::UpArrow, "game:l0"),
        (Key::RightArrow, "game:l1"), (Key::UpArrow, "league:"), (Key::RightArrow, "league:c:football|nfl"),
    ] {
        go(k, to);
    }
    sent();
    ok();
    assert_eq!((at().as_str(), asked(sent())), ("league:c:football|nfl", Some((String::new(), "c:football|nfl".into()))));
    let mut page = fixtures::scores(2, 5, 9);
    page.show = "c:football|nfl".into();
    send(AppEvent::Scoreboard(Ok(page)));
    assert_eq!((at().as_str(), ws.get_sp_league().as_str()), ("league:c:football|nfl", "league:c:football|nfl"));
    for to in ["league:", "refresh", "day:next"] {
        go(Key::LeftArrow, to);
    }
    let next = fixtures::scores(0, 0, 0).next_day;
    ok();
    assert_eq!(asked(sent()), Some((next, "c:football|nfl".into())));
    go(Key::UpArrow, "");
    assert!(tv.get_bar_focused());
    go(Key::DownArrow, "day:next");

    // A refresh keeps the focus on a game that starts, and on one that isn't on screen any more.
    send(AppEvent::Scoreboard(Ok(fixtures::scores(2, 5, 9))));
    go(Key::DownArrow, "game:l1");
    ws.invoke_hover("game:u1".into());
    let mut page = fixtures::scores(2, 5, 9);
    page.groups[1].games[1].status = "live".into();
    page.groups[1].games[1].away_periods = vec!["7".into()];
    send(AppEvent::Scoreboard(Ok(page.clone())));
    assert_eq!((at().as_str(), counts()), ("game:u1", (3, 13, 0)));

    // Its own page, and back.
    ok();
    assert_eq!((at().as_str(), ws.get_sp_game_open(), ws.get_sp_game().id.as_str()), ("open:0", true, "game:u1"));
    assert_eq!((ws.get_sp_game_buttons().row_count(), ws.get_sp_game_periods().row_count()), (1, 4));
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::OpenUrl { url, .. } if url == "https://x/u1")));
    // It stays when its game is gone.
    send(AppEvent::Scoreboard(Ok(fixtures::scores(1, 0, 0))));
    assert_eq!((at().as_str(), ws.get_sp_game().id.as_str()), ("open:0", "game:u1"));
    send(AppEvent::Scoreboard(Ok(page)));
    go(Key::UpArrow, "back");
    go(Key::DownArrow, "open:0");
    go(Key::Escape, "game:u1");
    assert!(!ws.get_sp_game_open());
    assert_eq!(tv.get_screen(), "sports");

    // Top 25 comes with games of the whole week. Only the day's are shown, each once.
    let mut page = fixtures::scores(1, 2, 0);
    let mut week = page.groups[1].clone();
    week.title = "Upcoming ranked games this week".into();
    week.games[1].event_id = "later".into();
    week.games[1].key = "later".into();
    page.groups.push(week);
    send(AppEvent::Scoreboard(Ok(page)));
    assert_eq!((heads(), counts()), (vec!["Upcoming · 2".into()], (1, 2, 4)));

    // Six live games, one, and none at all.
    send(AppEvent::Scoreboard(Ok(fixtures::scores(6, 5, 0))));
    assert_eq!((heads(), counts()), (vec!["More live · 3".into(), "Upcoming · 5".into()], (3, 8, 0)));
    send(AppEvent::Scoreboard(Ok(fixtures::scores(1, 0, 0))));
    assert_eq!((at().as_str(), counts()), ("game:l0", (1, 0, 4)));
    send(AppEvent::Scoreboard(Ok(fixtures::scores(0, 0, 0))));
    assert_eq!((at().as_str(), counts()), ("tab:scoreboard", (0, 0, 0)));
    // Without a link there is only Back.
    let mut page = fixtures::scores(0, 1, 0);
    page.groups[1].games[0].source_url = None;
    send(AppEvent::Scoreboard(Ok(page)));
    go(Key::DownArrow, "game:u0");
    ok();
    assert_eq!(at(), "back");
    ok();
    assert_eq!(at(), "game:u0");

    // A full day scrolls, by remote and by wheel.
    send(AppEvent::Scoreboard(Ok(fixtures::scores(3, 30, 22))));
    ws.invoke_hover("game:l0".into());
    for _ in 0..9 {
        press(&l, Key::DownArrow);
    }
    let end = ws.get_sp_scroll();
    assert!(at().starts_with("game:f") && end > 500.0, "{} {end}", at());
    let focused = at();
    tv.invoke_scroll_panorama(60.0);
    assert!(at() == focused && ws.get_sp_scroll() < end);

    // It failed: OK on the tab tries again.
    send(AppEvent::Scoreboard(Err("no".into())));
    ws.invoke_hover("tab:scoreboard".into());
    sent();
    ok();
    assert!(asked(sent()).is_some());
    send(AppEvent::Scoreboard(Ok(fixtures::scores(2, 5, 9))));

    // Competitions by day.
    go(Key::RightArrow, "tab:competitions");
    ok();
    assert_eq!(at(), "tab:competitions");
    // Tomorrow's two stay out.
    assert_eq!((counts(), heads()), ((3, 1, 0), vec!["More today · 1".into()]));
    go(Key::DownArrow, "game:1");
    ok();
    // Two of the four links: an empty address doesn't count.
    let labels: Vec<_> = ws.get_sp_game_buttons().iter().map(|b| b.label.to_string()).collect();
    assert_eq!((at().as_str(), labels), ("open:0", vec!["Live stats".into(), "Details".into()]));
    assert_eq!(ws.get_sp_game().place, "Vancouver, BC · Rogers Arena · ESPN+");
    go(Key::RightArrow, "open:1");
    sent();
    ok();
    assert!(sent().iter().any(|c| matches!(c, Command::OpenUrl { url, .. } if url == "https://x/details")));
    assert_eq!(super::press_all(&l), 3);
    tv_nav::sync(&l);
    ws.invoke_hover("tab:competitions".into());
    go(Key::RightArrow, "league:");

    // From another section it starts on Competitions again, also after the Scoreboard.
    go(Key::LeftArrow, "tab:competitions");
    go(Key::LeftArrow, "tab:scoreboard");
    ok();
    assert_eq!(tv.get_sports_tab(), "scoreboard");
    press(&l, Key::Escape);
    assert_eq!(tv.get_screen(), "home");
    tv_nav::switch_tab(&l, Tab::Sports);
    assert_eq!((tv.get_sports_tab().as_str(), at().as_str()), ("competitions", "game:1"));
    go(Key::UpArrow, "tab:competitions");
    go(Key::LeftArrow, "tab:scoreboard");
    ok();
    // Two tabs, the day, refresh, three leagues and the games.
    assert_eq!(super::press_all(&l), 6 + 3 + 16);
    tv_nav::go_home(&l);
    tv_nav::set_sports_visible(&l, false);
}

#[test]
fn startup_runs_or_is_skipped() {
    let (l, _t) = open();
    let wi = l.global::<WindowsIntro>();
    let stage = || l.global::<Intro>().get_stage();
    let wait = |ms| i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
    let at_rest = || {
        assert_eq!(stage(), IntroStage::Done);
        assert_eq!((wi.get_on(), wi.get_page(), wi.get_nav_y(), wi.get_nav_text(), wi.get_dark()), (false, 1.0, 0.0, 1.0, 0.0));
    };

    // Without Home's data a key can't show Home yet; it's there as soon as the data is.
    intro::start(&l, intro::Skin::Windows, &Default::default());
    wait(160);
    assert_eq!((stage(), wi.get_on(), wi.get_page(), wi.get_nav_y()), (IntroStage::Logo, true, 0.0, -104.0));
    assert_eq!(wi.get_windows().row_count(), 7);
    assert!(tv_nav::key(&l, "\n"));
    assert_eq!(stage(), IntroStage::Hold);
    assert!(wi.get_on());
    intro::mark_data_ready(&l);
    at_rest();

    // A key while the windows fly.
    intro::preview(&l, intro::Skin::Windows);
    wait(160);
    wait(1310);
    assert_eq!(stage(), IntroStage::Reveal);
    assert!(tv_nav::key(&l, "\n"));
    at_rest();

    // Or left to finish.
    intro::preview(&l, intro::Skin::Windows);
    wait(160);
    wait(1310);
    assert!(wi.get_on());
    wait(2110);
    at_rest();
    // Another dashboard's leaves this one alone.
    intro::preview(&l, intro::Skin::Metro);
    wait(160);
    assert!(!wi.get_on() && wi.get_page() == 1.0);
    tv_nav::key(&l, "\n");
    wait(7000);
    assert_eq!(stage(), IntroStage::Done);
    tv_nav::set_sports_visible(&l, false);
}

/// SNAP_DIR=/some/dir tvdash-test-binary --ignored windows_snapshots
#[test]
#[ignore = "writes PNGs to SNAP_DIR; run with --ignored"]
fn windows_snapshots() {
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, t) = fixtures::offscreen();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    l.global::<Display>().set_dashboard_ui("windows".into());
    crate::callbacks::wire(&l, tx.clone());
    bridge::set_command_sender(tx);
    l.global::<crate::Intro>().set_stage(crate::IntroStage::Done);
    l.show().unwrap();
    tv_nav::init(&l, tvdash_core::Layout::Tv);
    let film = |i: usize| fixtures::item(SourceKind::Plex, &format!("m{i}"), &format!("A film with number {i}"));
    apply_for_test(&l, &t, AppEvent::ContinueWatching(SourceKind::Plex, (0..9).map(film).collect()));
    apply_for_test(&l, &t, AppEvent::RecentlyAdded(SourceKind::Plex, (20..23).map(film).collect()));
    let names = ["YouTube TV", "Netflix", "Disney+", "Hulu"];
    let tile = |i: usize| AppTile {
        id: format!("app{i}").into(),
        name: names[i % 4].into(),
        color: slint::Color::from_rgb_u8([200, 20, 18, 28][i % 4], [30, 20, 60, 90][i % 4], [30, 20, 140, 50][i % 4]),
        text_color: slint::Color::from_rgb_u8(255, 255, 255),
        ..Default::default()
    };
    let tiles = |n: usize| ModelRc::new(VecModel::from((0..n).map(tile).collect::<Vec<_>>()));
    l.global::<HomeState>().set_apps_bar(tiles(7));
    l.global::<AppsPage>().set_apps(tiles(20));
    tv_nav::sync(&l);
    fixtures::save(&l, &dir.join("windows-home.png"));
    tv_nav::switch_tab(&l, Tab::Apps);
    fixtures::save(&l, &dir.join("windows-apps.png"));
    for _ in 0..3 {
        press(&l, Key::DownArrow);
    }
    fixtures::save(&l, &dir.join("windows-apps-end.png"));
    apply_for_test(&l, &t, AppEvent::LibraryShelves(LibraryShelves { added_this_week: (20..26).map(film).collect(), ..Default::default() }));
    tv_nav::switch_tab(&l, Tab::Library);
    fixtures::save(&l, &dir.join("windows-library.png"));
    let mut answer = || {
        let asked = std::iter::from_fn(|| rx.try_recv().ok()).filter(|c| matches!(c, Command::BrowseLetter { .. })).last();
        let Some(Command::BrowseLetter { request_id, is_tv, letter, sort, genre }) = asked else { return };
        let letter_counts = ["#", "A", "B", "F", "S"].map(|c| (c.to_owned(), 40)).to_vec();
        let items = (0..40).map(film).collect();
        apply_for_test(&l, &t, AppEvent::BrowseItems { request_id, is_tv, letter, sort, genre, items, total: 200, letter_counts });
    };
    let ws = l.global::<WindowsState>();
    ws.invoke_activate("browse".into());
    answer();
    fixtures::save(&l, &dir.join("windows-browse.png"));
    // "A film" is under F.
    ws.invoke_activate("letter:7".into());
    answer();
    fixtures::save(&l, &dir.join("windows-letter-start.png"));
    // The zoom.
    for _ in 0..5 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
    }
    fixtures::save(&l, &dir.join("windows-letter.png"));
    l.global::<Library>().invoke_open_movie("m1".into());
    apply_for_test(&l, &t, AppEvent::MovieDetail(Box::new(movie(20))));
    apply_for_test(&l, &t, AppEvent::MovieExtras { movie_key: "m1".into(), extras: vec![extra()] });
    apply_for_test(&l, &t, AppEvent::MovieCollection { movie_key: "m1".into(), link: Some(movie_link()) });
    fixtures::save(&l, &dir.join("windows-movie.png"));
    ws.invoke_activate("tab:collection".into());
    fixtures::save(&l, &dir.join("windows-movie-collection.png"));
    l.global::<Library>().invoke_open_show("s1".into());
    apply_for_test(&l, &t, AppEvent::ShowDetail(Ok(show(6))));
    apply_for_test(&l, &t, episodes(3));
    // The list scrolls to its place.
    for _ in 0..3 {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
    }
    fixtures::save(&l, &dir.join("windows-show.png"));
    let names = ["Alien", "Back to the Future", "Bourne", "The Dark Knight", "Dune", "The Hunger Games", "James Bond"];
    let collections = (0..30).map(|i| info(&format!("c{i}"), names[i % 7], 3 + i)).collect();
    apply_for_test(&l, &t, AppEvent::LibraryShelves(LibraryShelves { collections, ..Default::default() }));
    apply_for_test(&l, &t, movies_of("c0", "Alien", 7, 4));
    apply_for_test(&l, &t, movies_of("c6", "James Bond", 25, 3));
    tv_nav::switch_tab(&l, Tab::Collections);
    ws.invoke_hover("coll:c0".into());
    fixtures::save(&l, &dir.join("windows-collections.png"));
    ws.invoke_hover("coll:c6".into());
    fixtures::save(&l, &dir.join("windows-collections-long.png"));
    ws.invoke_activate("coll:c6".into());
    fixtures::save(&l, &dir.join("windows-collection.png"));

    tv_nav::switch_tab(&l, Tab::Settings);
    fixtures::save(&l, &dir.join("windows-settings.png"));
    tv_nav::switch_tab(&l, Tab::Information);
    fixtures::save(&l, &dir.join("windows-info-empty.png"));
    apply_for_test(&l, &t, AppEvent::Weather(Some(forecast())));
    fixtures::save(&l, &dir.join("windows-info-weather.png"));
    apply_for_test(&l, &t, AppEvent::Charge(charging()));
    tv_nav::sync(&l);
    fixtures::save(&l, &dir.join("windows-info.png"));
    // The startup, at the spec's times and while waiting.
    tv_nav::go_home(&l);
    l.global::<Intro>().set_stage(IntroStage::Logo);
    for (name, t, ready) in [
        ("0.90", 0.9, None), ("waiting", 3.0, None), ("1.55", 1.55, Some(1.3)), ("2.15", 2.15, Some(1.3)), ("2.75", 2.75, Some(1.3)),
        ("3.00", 3.0, Some(1.3)), ("3.40", 3.4, Some(1.3)),
    ] {
        intro::push_windows_frame(&l, &intro_frame::frame(t, ready, true));
        for _ in 0..5 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
        }
        fixtures::save(&l, &dir.join(format!("windows-start-{name}.png")));
    }
    intro::push_windows_frame(&l, &Default::default());
    l.global::<Intro>().set_stage(IntroStage::Done);
    tv_nav::switch_tab(&l, Tab::Information);
    l.global::<InfoState>().set_has_alert(true);
    l.global::<InfoState>().set_alert_event("Winter Weather Advisory".into());
    ws.set_inf_until("until 9 AM Thursday".into());
    tv_nav::sync(&l);
    ws.invoke_hover("advisory".into());
    fixtures::save(&l, &dir.join("windows-info-advisory.png"));
    l.global::<InfoState>().set_has_alert(false);

    tv_nav::set_sports_visible(&l, true);
    tv_nav::switch_tab(&l, Tab::Sports);
    let settle = || {
        for _ in 0..5 {
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(100));
        }
    };
    fixtures::save(&l, &dir.join("windows-sports-loading.png"));
    ws.invoke_activate("tab:scoreboard".into());
    for (id, r, g, b) in [("l0", 200, 80, 20), ("l1", 20, 90, 60), ("u0", 20, 90, 180)] {
        let image = RgbaImage { width: 8, height: 8, pixels: [r, g, b, 255].repeat(64) };
        apply_for_test(&l, &t, AppEvent::SportsLogo { url: format!("https://x/{id}.png"), image });
    }
    for (name, live, upcoming, finals) in [("0", 0, 6, 7), ("1", 1, 5, 7), ("2", 2, 5, 7), ("3", 3, 5, 7), ("6", 6, 12, 22)] {
        apply_for_test(&l, &t, AppEvent::Scoreboard(Ok(fixtures::scores(live, upcoming, finals))));
        ws.invoke_hover(ws.get_sp_large().row_data(0).unwrap().id);
        settle();
        fixtures::save(&l, &dir.join(format!("windows-sports-{name}-live.png")));
    }
    for _ in 0..7 {
        press(&l, Key::DownArrow);
    }
    settle();
    fixtures::save(&l, &dir.join("windows-sports-end.png"));
    ws.invoke_activate("game:l0".into());
    settle();
    fixtures::save(&l, &dir.join("windows-game.png"));
    press(&l, Key::Escape);
    ws.invoke_activate("tab:competitions".into());
    apply_for_test(&l, &t, AppEvent::SportsEvents(Ok(fixtures::schedule(&[12, 4]))));
    settle();
    fixtures::save(&l, &dir.join("windows-competitions.png"));
    ws.invoke_activate("game:1".into());
    settle();
    fixtures::save(&l, &dir.join("windows-event.png"));

    // All sections, with and without their pictures.
    tv_nav::go_home(&l);
    press(&l, Key::Escape);
    settle();
    settle();
    fixtures::save(&l, &dir.join("windows-sections-empty.png"));
    for tab in [Tab::Home, Tab::Apps, Tab::Information, Tab::Library, Tab::Collections, Tab::Sports, Tab::Settings] {
        tv_nav::switch_tab(&l, tab);
        settle();
        super::saved::take_now(&l);
    }
    tv_nav::go_home(&l);
    press(&l, Key::Escape);
    settle();
    settle();
    fixtures::save(&l, &dir.join("windows-sections.png"));
    tv_nav::go_home(&l);
    for (tab, name) in [(0, "home"), (1, "apps"), (7, "info"), (2, "library"), (3, "collections"), (4, "sports"), (5, "settings")] {
        ws.invoke_nav_hover(tab);
        settle();
        fixtures::save(&l, &dir.join(format!("windows-preview-{name}.png")));
    }
    tv_nav::go_home(&l);
    l.global::<Intro>().set_stage(IntroStage::Logo);
    intro::push_windows_frame(&l, &intro_frame::frame(2.15, Some(1.3), true));
    settle();
    fixtures::save(&l, &dir.join("windows-start-pictures.png"));
    intro::push_windows_frame(&l, &Default::default());
    l.global::<Intro>().set_stage(IntroStage::Done);
}
