use slint::platform::Key;
use slint::SharedString;

use crate::focus::{self, Dir};
use crate::{Display, Library, SleepState, Watch};

use std::sync::mpsc;

use tvdash_core::{
    Command,
    config::{ClockFormat, StreamingSite, ThemeMode, Units},
};

use super::*;
use crate::bridge::{self, UiConfig};

fn test_window() -> (LaptopWindow, mpsc::Receiver<Command>) {
    i_slint_backend_testing::init_no_event_loop();
    let l = LaptopWindow::new().unwrap();
    let site = |n: &str| StreamingSite { name: n.into(), url: "https://x.example".into(), ..Default::default() };
    bridge::init(
        &l,
        UiConfig {
            tz: None,
            clock: ClockFormat::H24,
            location: String::new(),
            seconds: false,
            paths: vec![],
            units: Units::Fahrenheit,
            theme: ThemeMode::Dark,
            layout_setting: tvdash_core::LayoutSetting::Tv,
            dashboard_ui: tvdash_core::config::DashboardUi::Metro,
            metro_accent: tvdash_core::config::MetroAccent::Blue,
            cinematic_accent: tvdash_core::config::CinematicAccent::Amber,
            backdrop_motion: tvdash_core::config::BackdropMotion::Gentle,
            tv_connected: true,
            sites: ["YouTube TV", "YouTube", "Disney+", "Hulu", "Netflix"]
                .into_iter()
                .map(site)
                .collect(),
            browse_sort_tv: "title_asc".into(),
            browse_sort_movies: "title_asc".into(),
        },
    );
    let (tx, rx) = mpsc::channel();
    let (utx, mut urx) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || {
        while let Some(c) = urx.blocking_recv() {
            let _ = tx.send(c);
        }
    });
    crate::callbacks::wire(&l, utx);
    init(&l, Layout::Tv);
    go_home(&l);
    (l, rx)
}

#[cfg(any(feature = "ui-cinematic", feature = "ui-ps5"))]
fn click_at(l: &LaptopWindow, x: f32, y: f32) {
    use slint::platform::{PointerEventButton, WindowEvent};

    let position = slint::LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    l.window().dispatch_event(WindowEvent::PointerMoved { position });
    l.window().dispatch_event(WindowEvent::PointerPressed { position, button });
    l.window().dispatch_event(WindowEvent::PointerReleased { position, button });
}

#[cfg(feature = "ui-cinematic")]
#[test]
fn cinematic_sports_filters_use_feed_ids() {
    let (l, rx) = test_window();
    l.global::<Display>().set_dashboard_ui("cinematic".into());
    set_sports_visible(&l, true);
    let tv = l.global::<TvUi>();
    tv.set_sports_tab("competitions".into());
    l.global::<Sports>().set_choices(slint::ModelRc::new(slint::VecModel::from(vec![
        crate::SportsChoiceData { label: "College volleyball".into(), value: "college|vb".into(), ..Default::default() },
    ])));
    l.global::<Scoreboard>().set_choices(slint::ModelRc::new(slint::VecModel::from(vec![
        crate::ScoreboardChoiceData { label: "Baseball".into(), value: "mlb".into(), ..Default::default() },
    ])));
    switch_tab(&l, Tab::Sports);
    l.show().unwrap();
    l.window().set_size(slint::LogicalSize::new(1920.0, 1080.0));
    let settle = || i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(350));
    settle();
    settle();
    click_at(&l, 110.0, 992.0);
    assert!(matches!(rx.recv_timeout(Duration::from_secs(2)),
        Ok(Command::LoadSportsEvents { schedule, page: 0 }) if schedule == "college|vb"));
    tv.set_sports_tab("scoreboard".into());
    settle();
    click_at(&l, 110.0, 992.0);
    assert!(matches!(rx.recv_timeout(Duration::from_secs(2)),
        Ok(Command::LoadScoreboard { show, .. }) if show == "mlb"));
    l.hide().unwrap();
}

#[cfg(any(feature = "ui-cinematic", feature = "ui-ps5"))]
#[test]
fn top_menu_remote_and_pointer_targets_at_tv_resolutions() {
    use slint::{LogicalPosition, LogicalSize, platform::WindowEvent};

    let (l, _rx) = test_window();
    let tv = l.global::<TvUi>();
    l.show().unwrap();
    let press = |k: Key| assert!(key(&l, &SharedString::from(k)));
    let settle = || {
        for _ in 0..2 {
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(350));
        }
    };
    for ui in [
        #[cfg(feature = "ui-cinematic")]
        "cinematic",
        #[cfg(feature = "ui-ps5")]
        "ps5",
    ] {
        l.global::<Display>().set_dashboard_ui(ui.into());
        for height in [1080.0, 1440.0, 2160.0] {
            let scale = height / 1080.0;
            l.window().set_size(LogicalSize::new(1920.0 * scale, height));
            let click = |x: f32, y: f32| click_at(&l, x * scale, y * scale);
            for sports in [false, true] {
                set_sports_visible(&l, sports);
                go_home(&l);
                // The headless backend doesn't draw frames. Hit-test the new
                // shell before advancing time so its scale binding is live.
                l.window().dispatch_event(WindowEvent::PointerMoved {
                    position: LogicalPosition::new(0.0, 0.0),
                });
                settle();
                assert!((tv.get_u() - scale).abs() < 0.001,
                    "{ui} at {height}p, sports={sports}: scale {}", tv.get_u());
                press(Key::UpArrow);
                assert!(tv.get_bar_focused(), "{ui} at {height}p, sports={sports}");
                press(Key::RightArrow);
                if ui == "ps5" {
                    assert_eq!(tv.get_menu_focus(), 1);
                    assert_eq!(tv.get_screen(), "home");
                    press(Key::Escape);
                } else {
                    assert_eq!(tv.get_screen(), "library");
                    press(Key::DownArrow);
                }
                assert!(!tv.get_bar_focused());
                settle();
                match ui {
                    "cinematic" => {
                        // The first label has a fixed origin even with mock font metrics.
                        click(104.0, 68.0);
                        assert_eq!(tv.get_screen(), "home");
                    }
                    "ps5" => {
                        let open_sheet = |page: &str| {
                            assert_eq!(tv.get_screen(), page);
                            click(160.0, 72.0);
                            assert!(tv.get_bar_focused(),
                                "PS5 {page} pill at {height}p, sports={sports}, scale={}", tv.get_u());
                            // Evaluate the slide's starting position before advancing the clock.
                            l.window().dispatch_event(WindowEvent::PointerMoved {
                                position: LogicalPosition::new(900.0 * scale, 220.0 * scale),
                            });
                            settle();
                        };
                        open_sheet("home");
                        click(1680.0, 220.0);
                        assert_eq!(tv.get_screen(), "settings", "PS5 card at {height}p, sports={sports}");
                        assert!(!tv.get_bar_focused());
                        settle();
                        open_sheet("settings");
                        click(900.0, 700.0);
                        assert!(!tv.get_bar_focused());
                        assert_eq!(tv.get_screen(), "settings");
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
    l.hide().unwrap();
}

#[test]
fn ps5_sheet_keeps_page_focus_until_selection_and_closes_on_information() {
    let (l, _rx) = test_window();
    l.global::<Display>().set_dashboard_ui("ps5".into());
    let tv = l.global::<TvUi>();
    let press = |k: Key| assert!(key(&l, &SharedString::from(k)));
    hover_tile(&l, 1);
    tv.invoke_set_menu_open(true);
    press(Key::LeftArrow);
    assert_eq!(tv.get_menu_focus(), 0);
    press(Key::RightArrow);
    assert_eq!(tv.get_menu_focus(), 1);
    assert_eq!(tv.get_screen(), "home");
    press(Key::Escape);
    assert!(!tv.get_bar_focused());
    assert_eq!(tv.get_focused_tile(), 1);

    tv.invoke_set_menu_open(true);
    press(Key::RightArrow);
    press(Key::RightArrow);
    press(Key::Return);
    assert_eq!(tv.get_screen(), "info");
    assert!(!tv.get_bar_focused());
    press(Key::UpArrow);
    assert_eq!(tv.get_menu_focus(), 2);
    press(Key::Escape);
    assert_eq!(tv.get_screen(), "info");
    assert!(!tv.get_bar_focused());
    press(Key::UpArrow);
    press(Key::DownArrow);
    press(Key::DownArrow);
    assert!(!tv.get_bar_focused());
}

#[test]
fn ps5_sheet_targets_the_parent_and_runs_quick_actions() {
    let (l, _rx) = test_window();
    l.global::<Display>().set_dashboard_ui("ps5".into());
    let tv = l.global::<TvUi>();
    push_movie(&l);
    tv.invoke_set_menu_open(true);
    assert_eq!(tv.get_menu_focus(), 3);
    assert!(key(&l, &SharedString::from(Key::Return)));
    assert_eq!(tv.get_screen(), "library");

    for sports in [false, true] {
        set_sports_visible(&l, sports);
        let cards = if sports { 7 } else { 6 };
        tv.invoke_set_menu_open(true);
        tv.invoke_menu_activate(cards - 1);
        assert_eq!(tv.get_screen(), "settings");
        tv.invoke_set_menu_open(true);
        assert_eq!(tv.get_menu_focus(), cards - 1);
        assert!(key(&l, &SharedString::from(Key::DownArrow)));
        assert_eq!(tv.get_menu_focus(), cards + 2);
        let old = l.global::<crate::Theme>().get_mode();
        assert!(key(&l, &SharedString::from(Key::Return)));
        assert_ne!(l.global::<crate::Theme>().get_mode(), old);
        assert!(tv.get_bar_focused());
        assert!(key(&l, &SharedString::from(Key::UpArrow)));
        assert_eq!(tv.get_menu_focus(), 2);
        tv.invoke_menu_activate(cards + 1);
        assert!(!tv.get_bar_focused());
        assert!(l.global::<SleepState>().get_picker_open());
        l.global::<SleepState>().invoke_close_picker();
    }
    tv.invoke_set_menu_open(true);
    tv.invoke_menu_activate(7);
    assert!(!tv.get_bar_focused());
    assert!(tv.get_ambient());
}

#[cfg(feature = "ui-metro")]
#[test]
fn home_arrows_tab_bar_and_service_launch() {
    let (l, rx) = test_window();
    let (tv, ms) = (l.global::<TvUi>(), l.global::<crate::MetroState>());
    assert_eq!((tv.get_screen().as_str(), ms.get_focus_id().as_str()), ("home", "now"));

    // Up from Hero focuses TabBar; Right switches to Apps, Info, then Library; Back returns to Home
    assert!(key(&l, &SharedString::from(Key::UpArrow)));
    assert!(tv.get_bar_focused());
    assert!(key(&l, &SharedString::from(Key::RightArrow)));
    assert_eq!(tv.get_screen(), "apps");
    assert!(key(&l, &SharedString::from(Key::RightArrow)));
    assert_eq!(tv.get_screen(), "info");
    assert!(key(&l, &SharedString::from(Key::RightArrow)));
    assert_eq!(tv.get_screen(), "library");
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(2)).unwrap(),
        Command::LoadLibraryShelves { is_tv: false, .. }
    ));
    assert!(key(&l, &SharedString::from(Key::Escape)));
    assert_eq!(tv.get_screen(), "home");

    // Right from Hero lands on an app, OK opens it, and Sleep opens its picker.
    assert!(key(&l, &SharedString::from(Key::RightArrow)));
    assert!(ms.get_focus_id().starts_with("app:"), "{}", ms.get_focus_id());
    assert!(key(&l, "\n"));
    assert!(matches!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), Command::OpenSite(_)));
    ms.invoke_activate("sleep".into());
    assert!(l.global::<SleepState>().get_picker_open());
    assert!(key(&l, &SharedString::from(Key::Escape)));
    assert!(!l.global::<SleepState>().get_picker_open());
}

#[cfg(feature = "ui-metro")]
#[test]
fn search_settings_hud_and_ambient() {
    let (l, rx) = test_window();
    let tv = l.global::<TvUi>();
    let w = l.global::<Watch>();

    // Open Search from Home and type via OK + physical key
    let ms = l.global::<crate::MetroState>();
    ms.invoke_activate("search".into());
    assert_eq!(tv.get_screen(), "search");
    assert!(key(&l, "\n")); // 'A'
    assert!(key(&l, "b"));  // physical 'b'
    assert_eq!(w.get_query(), "ab");
    assert!(key(&l, &SharedString::from(Key::Escape)));
    assert_eq!(tv.get_screen(), "home");

    // Switch to Settings via Pivot and toggle 12-hour clock (Display's third row)
    ms.invoke_hover("now".into());
    assert!(key(&l, &SharedString::from(Key::UpArrow)));
    for _ in 0..5 {
        assert!(key(&l, &SharedString::from(Key::RightArrow)));
    }
    assert_eq!(tv.get_screen(), "settings");
    let st = l.global::<crate::SettingsState>();
    assert_eq!(st.get_focus_id(), "");
    assert!(key(&l, &SharedString::from(Key::DownArrow)));
    assert_eq!(st.get_focus_id(), "card:display");
    key(&l, "\n");
    assert_eq!((st.get_section().as_str(), st.get_focus_id().as_str()), ("display", "d:ui"));
    st.invoke_activate("d:time".into());
    assert!(l.global::<Display>().get_h12());
    assert_eq!(st.get_focus_id(), "d:time");

    // Full-screen video: with the HUD closed, ← / → jump -10 s / +30 s.
    tv.set_video_on(true);
    tv.set_video_full(true);
    assert!(key(&l, &SharedString::from(Key::LeftArrow)));
    assert!(key(&l, &SharedString::from(Key::RightArrow)));
    assert!(!tv.get_hud_open());
    // OK opens the HUD on Play/Pause (emits Overlay); Right -> Stop, Left -> back to Play/Pause,
    // and the row stops at From start (7) while the ticker isn't covering the video.
    assert!(key(&l, "\n"));
    assert!(tv.get_hud_open());
    assert_eq!(tv.get_focused_tile(), 0);
    assert!(key(&l, &SharedString::from(Key::RightArrow)));
    assert_eq!(tv.get_focused_tile(), 1);
    assert!(key(&l, &SharedString::from(Key::LeftArrow)));
    assert_eq!(tv.get_focused_tile(), 0);
    for _ in 0..12 {
        key(&l, &SharedString::from(Key::RightArrow));
    }
    assert_eq!(tv.get_focused_tile(), 7);
    assert!(key(&l, "\n"));
    let cmds: Vec<Command> = std::iter::from_fn(|| rx.recv_timeout(Duration::from_millis(150)).ok()).collect();
    assert!(cmds.iter().any(|c| matches!(c, Command::Seek(-10))), "expected Seek(-10) in {cmds:?}");
    assert!(cmds.iter().any(|c| matches!(c, Command::Seek(30))), "expected Seek(30) in {cmds:?}");
    assert!(cmds.iter().any(|c| matches!(c, Command::Overlay)), "expected Overlay in {cmds:?}");
    assert!(cmds.iter().any(|c| matches!(c, Command::SeekTo(0))), "expected SeekTo(0) in {cmds:?}");
    // With the ticker over the video, the row reaches Style (9), and OK there flips the style.
    l.global::<crate::TickerState>().set_available(true);
    for _ in 0..4 {
        key(&l, &SharedString::from(Key::RightArrow));
    }
    assert_eq!(tv.get_focused_tile(), 9);
    assert!(key(&l, "\n"));
    let cmds: Vec<Command> = std::iter::from_fn(|| rx.recv_timeout(Duration::from_millis(150)).ok()).collect();
    assert!(cmds.iter().any(|c| matches!(c, Command::TickerFlipStyle)), "expected TickerFlipStyle in {cmds:?}");
}

#[cfg(feature = "ui-material")]
#[test]
fn material_player_back_home_and_paused_corner() {
    use tvdash_core::config::DashboardUi;

    let (laptop, commands) = test_window();
    bridge::display::refresh_dashboard_choices(&laptop, DashboardUi::Material);
    let tv = laptop.global::<TvUi>();
    let back = SharedString::from(Key::Escape);
    switch_tab(&laptop, Tab::Library);
    tv.set_video_on(true);
    tv.set_video_full(true);
    tv.set_hud_open(true);

    assert!(key(&laptop, &back));
    assert!(tv.get_video_full());
    assert!(!tv.get_hud_open());
    assert!(key(&laptop, &back));
    assert!(tv.get_corner_live());
    assert_eq!(tv.get_screen(), "library");

    tv.set_video_full(true);
    tv.set_hud_open(true);
    tv.set_focused_tile(2);
    assert!(key(&laptop, "\n"));
    assert!(tv.get_corner_live());
    assert_eq!(tv.get_screen(), "home");
    let live_commands: Vec<_> =
        std::iter::from_fn(|| commands.recv_timeout(Duration::from_millis(100)).ok()).collect();
    assert!(!live_commands.iter().any(|cmd| matches!(cmd, Command::Pause)));

    tv.set_corner_enabled(false);
    tv.set_video_full(true);
    assert!(key(&laptop, &back));
    assert!(tv.get_corner_active());
    assert!(!tv.get_corner_live());
    laptop.global::<crate::MaterialState>().invoke_activate("corner".into());
    assert!(tv.get_video_full());
    let playback_commands: Vec<_> = std::iter::from_fn(|| commands.recv_timeout(Duration::from_millis(100)).ok())
        .filter(|cmd| matches!(cmd, Command::Pause | Command::Resume))
        .collect();
    assert!(matches!(playback_commands.as_slice(), [Command::Pause, Command::Resume]));
}

#[cfg(feature = "ui-material")]
#[test]
fn material_dock_skips_hidden_sports_and_returns_to_settings_focus() {
    use tvdash_core::config::DashboardUi;

    let (laptop, _commands) = test_window();
    bridge::display::refresh_dashboard_choices(&laptop, DashboardUi::Material);
    set_sports_visible(&laptop, false);
    go_home(&laptop);
    let tv = laptop.global::<TvUi>();
    let material = laptop.global::<crate::MaterialState>();
    let settings = laptop.global::<crate::SettingsState>();
    let press = |code: Key| assert!(key(&laptop, &SharedString::from(code)));

    press(Key::LeftArrow);
    assert!(tv.get_bar_focused());
    for _ in 0..5 {
        press(Key::DownArrow);
    }
    press(Key::LeftArrow);
    assert_eq!(tv.get_screen(), "home");
    press(Key::RightArrow);
    assert_eq!(tv.get_screen(), "settings");
    assert!(!tv.get_bar_focused());
    assert_eq!(settings.get_focus_id(), "card:display");

    // Leave the first column for the dock and come back to the same card.
    press(Key::LeftArrow);
    assert_eq!(tv.get_menu_focus(), 5);
    press(Key::RightArrow);
    assert_eq!(settings.get_focus_id(), "card:display");

    // The right edge leads to the status pill, or to playback while the corner is open.
    for _ in 0..4 {
        press(Key::RightArrow);
    }
    assert_eq!(material.get_focus_id(), "status");
    assert_eq!(settings.get_focus_id(), "");
    press(Key::LeftArrow);
    assert!(!tv.get_settings_side_focused());
    assert!(!settings.get_focus_id().is_empty());
    tv.set_video_on(true);
    sync(&laptop);
    assert_eq!(settings.get_w(), 1180.0);
    press(Key::RightArrow);
    assert_eq!(material.get_focus_id(), "corner");
    press(Key::RightArrow);
    assert_eq!(material.get_focus_id(), "corner:pause");
    press(Key::RightArrow);
    assert_eq!(material.get_focus_id(), "corner:close");
    tv.set_video_on(false);
    sync(&laptop);
    assert_eq!(settings.get_w(), 1676.0);
    assert!(!settings.get_focus_id().is_empty());

    set_sports_visible(&laptop, true);
    material.invoke_open_tab(Tab::Sports as i32);
    assert_eq!(tv.get_screen(), "sports");
}

#[test]
fn float_dock_by_remote() {
    let (l, _rx) = test_window();
    let tv = l.global::<TvUi>();
    let fs = l.global::<crate::FloatState>();
    STATE.with_borrow_mut(|s| s.shell = ShellState::default());
    l.global::<Display>().set_dashboard_ui("float".into());
    l.global::<SportsSettings>().set_tab_visible(false);
    sync(&l);
    let press = |k: Key| key(&l, &SharedString::from(k));
    assert_eq!((fs.get_items().row_count(), fs.get_open()), (6, false));
    assert_eq!(fs.get_focus_id(), "");

    // Home: nothing queued, so one button and the time card. Back returns to the button.
    assert_eq!(fs.get_home_buttons().row_data(0).unwrap().label, "Browse Library");
    assert_eq!(fs.get_page_focus(), "hero:play");
    press(Key::RightArrow);
    assert_eq!(fs.get_page_focus(), "card");
    press(Key::Escape);
    assert_eq!(fs.get_page_focus(), "hero:play");
    fs.invoke_hover("card".into());
    assert_eq!(fs.get_page_focus(), "card");
    key(&l, "\n");
    assert_eq!((tv.get_screen().as_str(), fs.get_page_focus().as_str()), ("info", ""));
    go_home(&l);
    sync(&l);
    press(Key::Escape);

    // ▼ from the lowest row lands on the page's own icon; Home has no shelf.
    for _ in 0..8 {
        press(Key::DownArrow);
    }
    assert_eq!((fs.get_focus_id().as_str(), fs.get_open()), ("dock:home", false));
    // ◀ ▶ move between icons without changing the page, and stop at the ends.
    press(Key::LeftArrow);
    assert_eq!(fs.get_focus_id(), "dock:home");
    press(Key::RightArrow);
    assert_eq!((fs.get_focus_id().as_str(), fs.get_shelf_section().as_str()), ("dock:apps", "apps"));
    for _ in 0..9 {
        press(Key::RightArrow);
    }
    assert_eq!((fs.get_focus_id().as_str(), tv.get_screen().as_str()), ("dock:settings", "home"));

    // Up into the shelf, along it, down to its icon.
    assert!(fs.get_open());
    press(Key::UpArrow);
    press(Key::RightArrow);
    assert_eq!((fs.get_focus_id().as_str(), fs.get_lit()), ("shelf:1", 5));
    press(Key::DownArrow);
    assert_eq!(fs.get_focus_id(), "dock:settings");
    // Back returns to the page and closes the dock.
    press(Key::Escape);
    assert_eq!((fs.get_focus_id().as_str(), fs.get_open(), tv.get_bar_focused()), ("", false, false));
    assert_eq!(tv.get_screen(), "home");

    // OK opens the page. Settings keeps its shelf there; Quit asks first, on Cancel.
    for _ in 0..8 {
        press(Key::DownArrow);
    }
    for _ in 0..6 {
        press(Key::RightArrow);
    }
    key(&l, "\n");
    assert_eq!((tv.get_screen().as_str(), fs.get_open()), ("settings", false));
    // The Dashboard UI row opens the picker page.
    let st = l.global::<crate::SettingsState>();
    assert_eq!(st.get_focus_id(), "card:display");
    key(&l, "\n");
    key(&l, "\n");
    assert_eq!(tv.get_screen(), "dashboard_picker");
    press(Key::Escape);
    assert_eq!((tv.get_screen().as_str(), st.get_focus_id().as_str()), ("settings", "d:ui"));
    focus_dock(&l);
    sync(&l);
    assert_eq!((fs.get_focus_id().as_str(), fs.get_open()), ("dock:settings", true));
    press(Key::UpArrow);
    for _ in 0..5 {
        press(Key::RightArrow);
    }
    assert_eq!(fs.get_focus_id(), "shelf:3");
    key(&l, "\n");
    assert_eq!((fs.get_quit_open(), fs.get_quit_focus()), (true, 0));
    key(&l, "\n");
    assert!(!fs.get_quit_open());

    // From a Movie page the Library icon has a shelf, and OK goes to the Library landing.
    push_movie(&l);
    focus_dock(&l);
    sync(&l);
    assert_eq!((fs.get_focus_id().as_str(), fs.get_open()), ("dock:library", true));
    key(&l, "\n");
    assert_eq!((tv.get_screen().as_str(), l.global::<Library>().get_media_tab().as_str()), ("library", "movies"));
    assert!(!l.global::<Library>().get_browse_all());
    STATE.with_borrow_mut(|s| s.shell = ShellState::default());
}

#[test]
fn float_information_by_remote() {
    let (l, rx) = test_window();
    let tv = l.global::<TvUi>();
    let fs = l.global::<crate::FloatState>();
    let info = l.global::<crate::InfoState>();
    STATE.with_borrow_mut(|s| s.shell = ShellState::default());
    l.global::<Display>().set_dashboard_ui("float".into());
    let press = |k: Key| key(&l, &SharedString::from(k));

    // Nothing to focus: the dock has it, closed. ▲ stays there and Back goes Home.
    info.set_has_alert(false);
    info.set_leaf_state("idle".into());
    switch_tab(&l, Tab::Information);
    assert_eq!((fs.get_focus_id().as_str(), fs.get_open(), fs.get_page_focus().as_str()), ("dock:info", false, ""));
    press(Key::UpArrow);
    assert_eq!((tv.get_screen().as_str(), fs.get_focus_id().as_str()), ("info", "dock:info"));
    press(Key::Escape);
    assert_eq!((tv.get_screen().as_str(), fs.get_focus_id().as_str()), ("home", ""));

    // Advisory, Leaf, dock and back.
    info.set_has_alert(true);
    info.set_leaf_state("charging".into());
    switch_tab(&l, Tab::Information);
    assert_eq!((fs.get_focus_id().as_str(), fs.get_page_focus().as_str()), ("", "info:advisory"));
    press(Key::DownArrow);
    assert_eq!(fs.get_page_focus(), "info:leaf");
    while rx.try_recv().is_ok() {}
    key(&l, "\n");
    assert!(matches!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), Command::CheckLeaf));
    // The advisory ends: focus stays on Leaf.
    info.set_has_alert(false);
    sync(&l);
    assert_eq!((fs.get_page_focus().as_str(), focused_tile()), ("info:leaf", 0));
    press(Key::DownArrow);
    assert_eq!(fs.get_focus_id(), "dock:info");
    press(Key::UpArrow);
    assert_eq!(fs.get_page_focus(), "info:leaf");
    // Unplugged: focus moves to the dock.
    info.set_leaf_state("idle".into());
    sync(&l);
    assert_eq!((fs.get_focus_id().as_str(), fs.get_page_focus().as_str()), ("dock:info", ""));
    STATE.with_borrow_mut(|s| s.shell = ShellState::default());
}

#[test]
fn float_asks_for_longer_shelves() {
    let (l, rx) = test_window();
    STATE.with_borrow_mut(|s| s.shell = ShellState::default());
    let limit = || loop {
        match rx.recv_timeout(Duration::from_secs(2)).unwrap() {
            Command::LoadLibraryShelves { limit, .. } => break limit,
            _ => continue,
        }
    };
    let lib = l.global::<Library>();
    // The other dashboards keep 10.
    lib.invoke_set_media_tab("movies".into());
    assert_eq!(limit(), 10);
    // Switching to Float loads them again when Library opens, once.
    l.global::<Display>().set_dashboard_ui("float".into());
    switch_tab(&l, Tab::Library);
    assert_eq!(limit(), 60);
    sync(&l);
    assert!(!rx.try_iter().any(|c| matches!(c, Command::LoadLibraryShelves { .. })));
    STATE.with_borrow_mut(|s| s.shell = ShellState::default());
}

#[test]
fn float_apps_by_remote() {
    let (l, _rx) = test_window();
    let fs = l.global::<crate::FloatState>();
    STATE.with_borrow_mut(|s| s.shell = ShellState::default());
    l.global::<Display>().set_dashboard_ui("float".into());
    let used = |ids: &[&str]| {
        let now = chrono::Utc::now().timestamp();
        let list = ids.iter().map(|id| tvdash_core::config::RecentService { id: id.to_string(), at: now - 60 });
        bridge::set_recent_services(&l, list.collect());
    };
    used(&["netflix", "hulu"]);
    switch_tab(&l, Tab::Apps);
    let press = |k: Key| key(&l, &SharedString::from(k));

    // Two cards by last use, then the rest A–Z. Only used apps have a time.
    let apps: Vec<_> = fs.get_apps().iter().map(|a| (a.id.to_string(), a.big, a.meta.to_string())).collect();
    let want = [
        ("netflix", true, "1 min ago"),
        ("hulu", true, "1 min ago"),
        ("disney-plus", false, ""),
        ("youtube", false, ""),
        ("youtube-tv", false, ""),
    ];
    assert_eq!(apps, want.map(|(id, big, meta)| (id.to_string(), big, meta.to_string())));
    assert_eq!(fs.get_page_focus(), "app:netflix");

    // ▶ stops at the end of its row; ▼ goes to the grid, then the dock.
    press(Key::RightArrow);
    press(Key::RightArrow);
    assert_eq!(fs.get_page_focus(), "app:hulu");
    // Opening another app reorders the page: focus stays on the same app.
    used(&["youtube", "netflix", "hulu"]);
    sync(&l);
    assert_eq!((fs.get_page_focus().as_str(), focused_tile()), ("app:hulu", 2));
    press(Key::DownArrow);
    assert!(!fs.get_apps().row_data(focused_tile()).unwrap().big);
    press(Key::DownArrow);
    assert_eq!((fs.get_focus_id().as_str(), fs.get_page_focus().as_str()), ("dock:apps", ""));
    press(Key::Escape);
    assert!(fs.get_page_focus().starts_with("app:"));
    fs.invoke_hover("app:youtube".into());
    assert_eq!(fs.get_page_focus(), "app:youtube");
    press(Key::Escape);
    assert_eq!(l.global::<TvUi>().get_screen(), "home");

    // Every button does something: here, on Home and on Information.
    switch_tab(&l, Tab::Apps);
    assert_eq!(crate::float::press_all(&l), 5);
    go_home(&l);
    assert_eq!(crate::float::press_all(&l), 2);
    l.global::<crate::InfoState>().set_has_alert(true);
    l.global::<crate::InfoState>().set_leaf_state("charging".into());
    switch_tab(&l, Tab::Information);
    assert_eq!(crate::float::press_all(&l), 2);
    STATE.with_borrow_mut(|s| s.shell = ShellState::default());
}

#[test]
fn picker_rows_of_four_with_back_last() {
    // 4 or fewer: one row of 420 x 600 tiles, Back appended.
    let one = picker_layout(4);
    assert_eq!(one.len(), 5);
    assert!(one[..4].iter().all(|r| r.y == 330.0 && r.w == 420.0));
    // A partial second row stays left-aligned. A build has six dashboards at most.
    for count in 5..=6 {
        let tiles = picker_layout(count);
        assert_eq!(tiles.len(), count + 1);
        assert_eq!((tiles[3].y, tiles[4].y), (300.0, 652.0));
        assert_eq!(tiles[4].x, tiles[0].x);
        assert!(tiles.iter().all(|r| r.y + r.h <= 1080.0 && r.x + r.w <= 1920.0));
        assert_eq!(focus::next(&tiles, 2, Dir::Up), Some(count));
        assert_eq!(focus::next(&tiles, 3, Dir::Down), Some(count - 1));
    }
}
