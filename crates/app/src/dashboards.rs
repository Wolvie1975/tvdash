//! The dashboards: what each one is, does and needs, so the shared code doesn't have to know them
//! by name. `docs/new-dashboard.md` lists what to add for another one.
//!
//! A dashboard's pages list named targets and keep their own focus (`nav::FocusSet`); `tv_nav` keeps
//! the stack of pages, and only gets a copy of the focused target's number to find it again on Back.

use slint::ComponentHandle;
use tvdash_core::config::DashboardUi;

use crate::bridge::info::Facts;
use crate::focus::{Dir, Rect};
use crate::settings::rows::Row;
use crate::shell_tv::{Page, Tab};
use crate::{Display, LaptopWindow, UiTheme};

/// Every dashboard. The picker's order is that of `DashboardUi::all`.
pub const ALL: [&dyn Dashboard; 8] = [
    &crate::metro::Metro,
    &crate::ps5::Ps5,
    &crate::orbit::Orbit,
    &crate::float::Float,
    &crate::cinematic::Cinematic,
    &crate::windows::Windows,
    &crate::beam::Beam,
    &crate::material::Material,
];

/// What the shared code does differently for a dashboard.
pub struct Info {
    pub ui: DashboardUi,
    /// Compiled into this build (Cargo features `ui-*`).
    pub built_in: bool,
    /// The sections in the order its menu draws them.
    pub tabs: &'static [Tab],
    /// The part of the 1920 × 1080 design that Settings may use, clear of the menu.
    pub settings_area: Rect,
    /// It has a Search page. Without one an empty Home offers the Library.
    pub search: bool,
    /// Home links to the page of what's playing.
    pub page_while_playing: bool,
    /// The tab a Movie page opens on.
    pub movie_tab: &'static str,
    /// A Show page has the year and what the show is about.
    pub about_show: bool,
    /// Sports shows all days at once, not a page of days.
    pub all_sports_days: bool,
    pub library: LibraryInfo,
}

/// How a dashboard's Library is filled.
pub struct LibraryInfo {
    /// Titles on a shelf.
    pub shelf: usize,
    /// One shelf at a time, next to a list of the shelves (`LibraryLanding.rail`).
    pub rail: bool,
    /// Every episode to continue is kept until the rail has one per show, so its shelf fills up.
    pub all_episodes: bool,
    /// Shows to continue say how many episodes are left, which has to be asked for.
    pub episode_counts: bool,
    /// Letters, sorting and genres are those of the `Browse` global.
    pub browse: bool,
}

pub trait Dashboard: Sync {
    fn info(&self) -> &'static Info;
    /// Connect its callbacks, once at startup.
    fn wire(&self, laptop: &LaptopWindow);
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
    /// A section or Home is about to open from outside: by voice, a shortcut or a link on a page.
    /// Something of its own that lies over the page has to go.
    fn section_opens(&self, _laptop: &LaptopWindow) {}
    /// The open page, which can be Settings, can't be seen yet: OK does nothing on it.
    fn page_hidden(&self) -> bool {
        false
    }
    /// Keep a fixed section layout without changing the shared Sports preference.
    fn always_show_sports(&self) -> bool {
        false
    }

    /// Its Library has `LibraryLanding`'s backdrop full screen, so that one is fetched at the
    /// display's size too. The other pages' always are.
    fn library_backdrop(&self) -> bool {
        false
    }

    /// Its menu is below the page: ▼ goes there instead of ▲.
    fn menu_below(&self) -> bool {
        false
    }
    /// What it calls the app's theme.
    fn theme_name(&self, theme: UiTheme) -> &'static str {
        match theme {
            UiTheme::Dark => "Kansas Dark",
            UiTheme::Aubergine => "Aubergine",
            UiTheme::Ku => "KU Crimson",
            UiTheme::Stone => "Stone",
            UiTheme::Mist => "Mist",
        }
    }
    /// An open section can use the space reserved for the dashboard's Settings heading.
    fn settings_section_area(&self) -> Rect {
        self.info().settings_area
    }
    fn settings_page_area(&self, _laptop: &LaptopWindow, section: &str) -> Rect {
        if section.is_empty() { self.info().settings_area } else { self.settings_section_area() }
    }
    /// Move from the edge of Settings to a target in the surrounding shell.
    fn settings_edge(&self, _laptop: &LaptopWindow, _dir: Dir) -> bool {
        false
    }

    /// Its look, in Settings › Display.
    fn settings_rows(&self, laptop: &LaptopWindow) -> Vec<Row> {
        vec![Row::theme(laptop, "Theme", "Also the accent in PS5 and Float")]
    }
    /// OK on one of `settings_rows`, except for the theme.
    fn settings_ok(&self, _laptop: &LaptopWindow, _id: &str) {}
    /// Ask about Quit in a dialog of its own. False: Settings asks.
    fn ask_quit(&self, _laptop: &LaptopWindow) -> bool {
        false
    }
    /// A dialog of its own is open and has the keys, also over Settings.
    fn dialog_open(&self, _laptop: &LaptopWindow) -> bool {
        false
    }
    /// Shows controls for minimized embedded video in the dashboard itself.
    fn corner_video(&self) -> bool {
        false
    }
    /// Once a minute, while it's on screen.
    fn on_minute(&self, _laptop: &LaptopWindow) {}
    /// The weather, Leaf or an alert changed, also while it isn't on screen. The bridge's state is
    /// borrowed.
    fn information(&self, _laptop: &LaptopWindow, _facts: &Facts) {}
    /// Scores or the schedule changed, while it's on screen. The bridge's state is borrowed.
    fn sports_changed(&self, _laptop: &LaptopWindow) {}
    fn score_summary(
        &self,
        _laptop: &LaptopWindow,
        _day: &str,
        _result: &Result<tvdash_core::models::ScoreboardPage, String>,
    ) {}
}

/// `ui`'s dashboard.
pub fn of(ui: DashboardUi) -> &'static dyn Dashboard {
    ALL.into_iter().find(|d| d.info().ui == ui).expect("every dashboard is in ALL")
}

/// The dashboard on screen.
pub fn current(laptop: &LaptopWindow) -> &'static dyn Dashboard {
    let id = laptop.global::<Display>().get_dashboard_ui();
    ALL.into_iter().find(|d| id == d.info().ui.as_str()).unwrap_or_else(|| of(DashboardUi::default()))
}

/// The dashboards in this build, in picker order.
pub fn built_in() -> Vec<DashboardUi> {
    DashboardUi::all().filter(|&ui| of(ui).info().built_in).collect()
}

/// `ui` if it's in this build, otherwise the first one that is.
pub fn usable(ui: DashboardUi) -> DashboardUi {
    if of(ui).info().built_in { ui } else { built_in().first().copied().unwrap_or_default() }
}

/// `page` belongs to the dashboard on screen, not to `tv_nav`.
pub fn owns(laptop: &LaptopWindow, page: &Page) -> bool {
    current(laptop).owns(page)
}

pub fn menu_below(laptop: &LaptopWindow) -> bool {
    current(laptop).menu_below()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;

    #[test]
    fn every_dashboard_is_here_once() {
        assert_eq!(DashboardUi::all().count(), ALL.len());
        for ui in DashboardUi::all() {
            assert_eq!(ALL.iter().filter(|d| d.info().ui == ui).count(), 1, "{ui:?}");
            assert_eq!(of(ui).info().ui, ui);
            // A section missing from the menu can't be reached.
            assert!(Tab::ORDER.iter().all(|t| of(ui).info().tabs.contains(t)), "{ui:?}");
        }
        assert!(built_in().contains(&usable(DashboardUi::default())));
    }

    fn files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files(&path, ext, out);
            } else if path.extension().is_some_and(|e| e == ext) {
                out.push(path);
            }
        }
    }

    /// What differs per dashboard belongs in its `Info` or its `Dashboard`, or a new one would have
    /// to be added in places nobody remembers.
    #[test]
    fn shared_code_knows_no_dashboard_by_name() {
        // The list itself, the startup animation of each, and the shells and previews, which Slint
        // can't pick from a list.
        const MAY: [&str; 6] = [
            "src/dashboards.rs", "src/intro.rs", "src/walk.rs", "ui/laptop.slint", "ui/shared/dash_preview.slint",
            "ui/state/settings.slint",
        ];
        // The ticker has a style with the same name as a dashboard.
        const TICKER: [&str; 2] = ["src/home_cmd.rs", "src/bridge/ticker.rs"];

        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut all = Vec::new();
        files(&root.join("src"), "rs", &mut all);
        files(&root.join("ui"), "slint", &mut all);
        assert!(all.len() > 100, "the source wasn't found");

        let ids: Vec<&str> = DashboardUi::all().map(DashboardUi::as_str).collect();
        let mut found = Vec::new();
        for path in all {
            let name = path.strip_prefix(root).unwrap().to_str().unwrap().replace('\\', "/");
            let own = ids.iter().any(|id| name.starts_with(&format!("src/{id}/")) || name.starts_with(&format!("ui/{id}/")));
            if own || MAY.contains(&name.as_str()) || name.ends_with("/tests.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let code = text.split("#[cfg(test)]\nmod tests {").next().unwrap();
            for (n, line) in code.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")) {
                for ui in DashboardUi::all() {
                    let id = ui.as_str();
                    if (id == "float" && TICKER.contains(&name.as_str())) && line.contains("strip") {
                        continue;
                    }
                    // Rust's name for the kind of program, not the dashboard.
                    if id == "windows" && line.contains("windows_subsystem") {
                        continue;
                    }
                    let names = [format!("\"{id}\""), format!("DashboardUi::{ui:?}"), format!("crate::{id}::")];
                    if names.iter().any(|n| line.contains(n)) || line.trim_start().starts_with(&format!("{id}::")) {
                        found.push(format!("{name}:{}: {}", n + 1, line.trim()));
                    }
                }
            }
        }
        assert!(found.is_empty(), "use `dashboards::current(laptop)` instead:\n{}", found.join("\n"));
    }
}
