//! Beam TV dashboard.
use tvdash_core::config::DashboardUi;

use crate::dashboards::{Dashboard, Info, LibraryInfo};
use crate::focus::Rect;
use crate::settings::rows::Row;
use crate::shell_tv::{Page, Tab};
use crate::LaptopWindow;

pub struct Beam;

static INFO: Info = Info {
    ui: DashboardUi::Beam,
    built_in: cfg!(feature = "ui-beam"),
    // Left to right around the lens.
    tabs: &[Tab::Apps, Tab::Collections, Tab::Library, Tab::Home, Tab::Information, Tab::Sports, Tab::Settings],
    settings_area: Rect { x: 96.0, y: 140.0, w: 1728.0, h: 700.0 },
    search: false,
    page_while_playing: true,
    movie_tab: "cast",
    about_show: false,
    all_sports_days: true,
    library: LibraryInfo { shelf: 60, rail: true, all_episodes: false, episode_counts: true, browse: true },
};

impl Dashboard for Beam {
    fn info(&self) -> &'static Info {
        &INFO
    }

    fn menu_below(&self) -> bool {
        true
    }

    fn settings_rows(&self, _: &LaptopWindow) -> Vec<Row> {
        Vec::new()
    }

    fn wire(&self, _: &LaptopWindow) {}
    fn sync(&self, _: &LaptopWindow) {}
    fn hovered(&self, _: &LaptopWindow) {}

    fn key(&self, _: &LaptopWindow, _: &str) -> Option<bool> {
        None
    }

    fn open_collection(&self, _: &LaptopWindow, _: Option<String>) -> Page {
        Page::Collection(crate::bridge::float_collections::wanted())
    }
}
