//! Beam TV dashboard.
use slint::ComponentHandle;
use tvdash_core::config::DashboardUi;

use crate::dashboards::{Dashboard, Info, LibraryInfo};
use crate::focus::{Dir, Rect};
use crate::settings::rows::Row;
use crate::shell_tv::{Page, Tab};
use crate::tv_nav::{decode_dir, is_back, is_ok};
use crate::{BeamState, HomeState, LaptopWindow, TvUi};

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

    // Drawing checkpoint: sweep the light without leaving Home.
    fn key(&self, laptop: &LaptopWindow, text: &str) -> Option<bool> {
        if laptop.global::<TvUi>().get_screen() != "home" {
            return None;
        }
        let state = laptop.global::<BeamState>();
        if is_ok(text) {
            let home = laptop.global::<HomeState>();
            if state.get_section() == 3 && home.get_whats_on().has_item {
                home.invoke_activate_hero();
            }
            return Some(true);
        }
        let next = preview_section(state.get_section(), text)?;
        state.set_section(next);
        Some(true)
    }

    fn open_collection(&self, _: &LaptopWindow, _: Option<String>) -> Page {
        Page::Collection(crate::bridge::float_collections::wanted())
    }
}

fn preview_section(current: i32, text: &str) -> Option<i32> {
    let home = INFO.tabs.iter().position(|tab| *tab == Tab::Home)? as i32;
    let last = INFO.tabs.len() as i32 - 1;
    Some(match decode_dir(text) {
        Some(Dir::Left) => (current - 1).max(0),
        Some(Dir::Right) => (current + 1).min(last),
        Some(Dir::Up) => current + (home - current).signum(),
        Some(Dir::Down) if current != home => (current + (current - home).signum()).clamp(0, last),
        Some(Dir::Down) => home,
        None if is_back(text) => home,
        None => return None,
    })
}

#[cfg(test)]
mod tests;
