//! The Windows dashboard (docs/windows/windows-build-spec.md): every section is a window.
//!
//! Only the nav and Settings are here yet. The other pages are empty and have nothing that could take
//! the focus, so it stays in the nav.

#[cfg(test)]
mod tests;

use slint::ComponentHandle;
use tvdash_core::config::DashboardUi;

use crate::dashboards::{Dashboard, Info, LibraryInfo};
use crate::focus::{Dir, Rect};
use crate::settings::rows::Row;
use crate::shell_tv::{Page, Tab};
use crate::tv_nav::{self, decode_dir, is_ok};
use crate::{LaptopWindow, TvUi};

static INFO: Info = Info {
    ui: DashboardUi::Windows,
    built_in: cfg!(feature = "ui-windows"),
    tabs: &[Tab::Home, Tab::Apps, Tab::Information, Tab::Library, Tab::Collections, Tab::Sports, Tab::Settings],
    settings_area: Rect { x: 160.0, y: 226.0, w: 1600.0, h: 800.0 },
    search: false,
    page_while_playing: true,
    movie_tab: "cast",
    about_show: true,
    all_sports_days: true,
    library: LibraryInfo {
        shelf: 8,
        rail: true,
        all_episodes: true,
        episode_counts: false,
        browse: true,
    },
};

pub struct Windows;

impl Dashboard for Windows {
    fn info(&self) -> &'static Info {
        &INFO
    }

    fn wire(&self, _laptop: &LaptopWindow) {}

    /// It has one look.
    fn settings_rows(&self, _laptop: &LaptopWindow) -> Vec<Row> {
        Vec::new()
    }

    fn sync(&self, laptop: &LaptopWindow) {
        if on_own_page(laptop) && !tv_nav::dock_focused() {
            tv_nav::focus_dock(laptop);
        }
    }

    fn hovered(&self, laptop: &LaptopWindow) {
        self.sync(laptop);
    }

    fn key(&self, laptop: &LaptopWindow, text: &str) -> Option<bool> {
        // ◀ ▶ and Back are `tv_nav`'s. There is nothing below the nav to go to.
        let into_page = is_ok(text) || decode_dir(text) == Some(Dir::Down);
        (on_own_page(laptop) && into_page).then_some(true)
    }

    fn open_collection(&self, _laptop: &LaptopWindow, _movie: Option<String>) -> Page {
        Page::Collection(crate::bridge::float_collections::wanted())
    }
}

/// Not Settings or a picker, which are shared and have targets.
fn on_own_page(laptop: &LaptopWindow) -> bool {
    !matches!(
        laptop.global::<TvUi>().get_screen().as_str(),
        "settings" | "dashboard_picker" | "quick_switch_picker" | "clock_face_picker"
    )
}
