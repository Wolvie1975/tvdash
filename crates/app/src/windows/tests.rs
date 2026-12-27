use slint::platform::Key;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use tvdash_core::events::{AppEvent, Command};
use tvdash_core::models::{MediaKind, SourceKind};

use crate::shell_tv::Tab;
use crate::bridge::{self, apply_for_test, tests as fixtures};
use crate::{AppTile, AppsPage, Display, HomeState, LaptopWindow, SportsSettings, TvUi, WindowsState, tv_nav};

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
    let tv = l.global::<TvUi>();
    press(&l, Key::UpArrow);
    let mut seen = Vec::new();
    for _ in 0..7 {
        seen.push(tv.get_screen().to_string());
        assert!(tv.get_bar_focused(), "{seen:?}");
        press(&l, Key::RightArrow);
    }
    assert_eq!(seen, ["home", "apps", "info", "library", "collections", "sports", "settings"]);
    // It stops at the end.
    assert_eq!(tv.get_screen(), "settings");

    // Switched off in Settings, it isn't in the nav.
    tv_nav::set_sports_visible(&l, false);
    assert!(!l.global::<SportsSettings>().get_tab_visible());
    press(&l, Key::LeftArrow);
    assert_eq!(tv.get_screen(), "collections");
    for _ in 0..7 {
        press(&l, Key::LeftArrow);
    }
    assert_eq!((tv.get_screen().as_str(), tv.get_bar_focused()), ("home", true));
}

#[test]
fn empty_pages_keep_focus_in_the_nav() {
    let (l, _t) = open();
    let tv = l.global::<TvUi>();
    tv.invoke_tab_clicked(2);
    for k in [Key::DownArrow, Key::Return, Key::UpArrow] {
        press(&l, k);
        assert_eq!((tv.get_screen().as_str(), tv.get_bar_focused()), ("library", true));
    }
    // Back goes out of a title's page, and then Home.
    tv_nav::push_movie(&l);
    assert_eq!((tv.get_screen().as_str(), tv.get_bar_focused()), ("movie", true));
    press(&l, Key::Escape);
    assert_eq!((tv.get_screen().as_str(), tv.get_bar_focused()), ("library", true));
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
    assert_eq!((tv.get_screen().as_str(), tv.get_bar_focused()), ("settings", true));
    press(&l, Key::DownArrow);
    assert_eq!((tv.get_bar_focused(), st.get_focus_id().as_str()), (false, "card:display"));
    press(&l, Key::UpArrow);
    assert!(tv.get_bar_focused());
    tv_nav::switch_tab(&l, Tab::Home);
    assert!(!tv.get_bar_focused());
    tv_nav::set_sports_visible(&l, false);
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
    assert_eq!((tv.get_screen().as_str(), tv.get_bar_focused()), ("apps", true));
    go(Key::DownArrow, "app:app0");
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
    press(&l, Key::Escape);
    assert_eq!(tv.get_screen(), "home");
    l.global::<HomeState>().set_apps_bar(tiles(7));
    tv_nav::sync(&l);
    assert_eq!(super::press_all(&l), 3 + 5 + 2 + 4);
}

/// SNAP_DIR=/some/dir tvdash-test-binary --ignored windows_snapshots
#[test]
#[ignore = "writes PNGs to SNAP_DIR; run with --ignored"]
fn windows_snapshots() {
    let dir = std::path::PathBuf::from(std::env::var("SNAP_DIR").expect("SNAP_DIR"));
    let (l, t) = fixtures::offscreen();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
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
}
