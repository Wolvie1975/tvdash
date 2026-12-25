//! The menu that slides down from the top: the pages, and a row of quick actions below them.

use slint::ComponentHandle;

use crate::tv_nav::{self, decode_dir, is_back, is_ok, with_shell};
use crate::{Dash, Display, Intro, IntroStage, LaptopWindow, SleepState, Theme, TvUi, UiTheme};

pub(super) fn wire(laptop: &LaptopWindow) {
    let tv = laptop.global::<TvUi>();
    let weak = laptop.as_weak();
    tv.on_set_menu_open(move |to| {
        if let Some(l) = weak.upgrade() {
            if to { open(&l) } else { tv_nav::leave_dock(&l) }
        }
    });
    let weak = laptop.as_weak();
    tv.on_menu_activate(move |index| {
        if let Some(l) = weak.upgrade() {
            activate(&l, index.max(0) as usize);
        }
    });
}

/// On the page that's on screen. The pickers have no menu.
pub(super) fn open(laptop: &LaptopWindow) {
    let picker = laptop.global::<TvUi>().get_screen().ends_with("_picker");
    if picker || laptop.global::<Intro>().get_stage() != IntroStage::Done {
        return;
    }
    with_shell(|s| s.open_sheet());
    tv_nav::sync(laptop);
}

pub(super) fn key(laptop: &LaptopWindow, text: &str) {
    if is_back(text) {
        tv_nav::leave_dock(laptop);
    } else if let Some(dir) = decode_dir(text) {
        with_shell(|s| s.move_sheet_focus(dir));
        tv_nav::sync(laptop);
    } else if is_ok(text) {
        activate(laptop, laptop.global::<TvUi>().get_menu_focus() as usize);
    }
}

fn activate(laptop: &LaptopWindow, index: usize) {
    let tv = laptop.global::<TvUi>();
    if !tv.get_bar_focused() || laptop.global::<Display>().get_dashboard_ui() != "ps5" {
        return;
    }
    let (tab, count) = with_shell(|s| (s.menu_tabs().nth(index), s.menu_tabs().count()));
    if let Some(tab) = tab {
        tv.invoke_tab_clicked(tab as i32);
        return;
    }
    let dash = laptop.global::<Dash>();
    match index - count {
        0 => {
            tv_nav::leave_dock(laptop);
            dash.invoke_open_screensaver();
        }
        1 => {
            tv_nav::leave_dock(laptop);
            laptop.global::<SleepState>().invoke_open_picker();
        }
        2 => dash.invoke_set_theme(match laptop.global::<Theme>().get_mode() {
            UiTheme::Dark => UiTheme::Aubergine,
            UiTheme::Aubergine => UiTheme::Ku,
            UiTheme::Ku => UiTheme::Stone,
            UiTheme::Stone => UiTheme::Mist,
            UiTheme::Mist => UiTheme::Dark,
        }),
        _ => {}
    }
}
