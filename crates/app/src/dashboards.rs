//! What a dashboard handles itself, so `tv_nav` doesn't have to know it by name.
//!
//! A dashboard's pages list named targets and keep their own focus (`nav::FocusSet`); `tv_nav` keeps
//! the stack of pages, and only gets a copy of the focused target's number to find it again on Back.
//! Dashboards move here one at a time: `docs/unified-base/build-spec.md`, step 6.

use slint::ComponentHandle;

use crate::shell_tv::Page;
use crate::{Display, LaptopWindow};

pub trait Dashboard {
    /// Its own page: `tv_nav` leaves its focus, keys and scrolling alone. The pickers and Settings
    /// are shared, and a dashboard with a Search page of its own says so here.
    fn owns(&self, page: &Page) -> bool {
        !matches!(
            page,
            Page::DashboardPicker | Page::QuickSwitchPicker | Page::ClockFacePicker | Page::Settings | Page::Search
        )
    }
    /// Rebuild what's on screen (from `tv_nav::sync`).
    fn sync(&self, laptop: &LaptopWindow);
    /// `tv_nav::hover_tile` moved focus to the page.
    fn hovered(&self, laptop: &LaptopWindow);
    /// The mouse wheel. False: not handled here.
    fn wheel(&self, _laptop: &LaptopWindow, _delta: f32) -> bool {
        false
    }
    /// A remote key. `None`: not handled here.
    fn key(&self, laptop: &LaptopWindow, text: &str) -> Option<bool>;
    /// A collection opens, from a Movie page on that movie. The page to show, on its first target.
    fn open_collection(&self, laptop: &LaptopWindow, movie: Option<String>) -> Page;
    /// Search opens to show results (a person's titles): focus belongs on the first one.
    fn search_opens_on_results(&self) {}
    /// Open its own menu, or open it again when what's in it changed. False: `tv_nav` gives the
    /// menu the focus.
    fn open_menu(&self, _laptop: &LaptopWindow) -> bool {
        false
    }
    /// Its menu is below the page: ▼ goes there instead of ▲.
    fn menu_below(&self) -> bool {
        false
    }
}

/// The dashboard on screen. `None`: `tv_nav` still does everything for it.
pub fn current(laptop: &LaptopWindow) -> Option<&'static dyn Dashboard> {
    match laptop.global::<Display>().get_dashboard_ui().as_str() {
        "float" => Some(&crate::float::Float),
        "cinematic" => Some(&crate::cinematic::Cinematic),
        "ps5" => Some(&crate::ps5::Ps5),
        "metro" => Some(&crate::metro::Metro),
        _ => None,
    }
}

/// `page` belongs to the dashboard on screen, not to `tv_nav`.
pub fn owns(laptop: &LaptopWindow, page: &Page) -> bool {
    current(laptop).is_some_and(|d| d.owns(page))
}

pub fn menu_below(laptop: &LaptopWindow) -> bool {
    current(laptop).is_some_and(|d| d.menu_below())
}
