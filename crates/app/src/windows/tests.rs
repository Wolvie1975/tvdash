use slint::platform::Key;
use slint::{ComponentHandle, SharedString};

use crate::shell_tv::Tab;
use crate::{Display, LaptopWindow, SportsSettings, TvUi, tv_nav};

fn open() -> (LaptopWindow, crate::TvWindow) {
    let (l, t) = crate::bridge::tests::windows();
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
    for k in [Key::DownArrow, Key::Return, Key::UpArrow] {
        press(&l, k);
        assert!(tv.get_bar_focused());
        assert_eq!(tv.get_screen(), "home");
    }
    // A click opens a section, Back goes Home and out of a title's page.
    tv.invoke_tab_clicked(2);
    assert_eq!((tv.get_screen().as_str(), tv.get_bar_focused()), ("library", true));
    tv_nav::push_movie(&l);
    assert_eq!((tv.get_screen().as_str(), tv.get_bar_focused()), ("movie", true));
    press(&l, Key::Escape);
    assert_eq!((tv.get_screen().as_str(), tv.get_bar_focused()), ("library", true));
    press(&l, Key::Escape);
    assert_eq!((tv.get_screen().as_str(), tv.get_bar_focused()), ("home", true));
    tv_nav::set_sports_visible(&l, false);
}

#[test]
fn settings_takes_the_focus_and_gives_it_back() {
    let (l, _t) = open();
    let tv = l.global::<TvUi>();
    let st = l.global::<crate::SettingsState>();
    for _ in 0..6 {
        press(&l, Key::RightArrow);
    }
    assert_eq!((tv.get_screen().as_str(), tv.get_bar_focused()), ("settings", true));
    press(&l, Key::DownArrow);
    assert_eq!((tv.get_bar_focused(), st.get_focus_id().as_str()), (false, "card:display"));
    press(&l, Key::UpArrow);
    assert!(tv.get_bar_focused());
    tv_nav::switch_tab(&l, Tab::Home);
    assert!(tv.get_bar_focused());
    tv_nav::set_sports_visible(&l, false);
}
