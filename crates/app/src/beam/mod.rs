//! Beam TV dashboard.
mod apps;
mod browse;
mod collection;
mod collections;
mod home;
mod info;
pub(crate) mod intro_frame;
mod library;
mod movie;
mod panel;
mod show;
mod sports;

use slint::{ComponentHandle, ModelRc, VecModel};
use tvdash_core::config::DashboardUi;

use crate::dashboards::{Dashboard, Info, LibraryInfo};
use crate::focus::{Dir, Rect};
use crate::shell_tv::{Page, Tab};
use crate::tv_nav::{self, decode_dir, is_back, is_ok};
use crate::{BeamState, LaptopWindow, TvUi};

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

    fn settings_section_area(&self) -> Rect {
        // The section supplies its own heading. Seven rows fit above the lens.
        Rect { y: 44.0, h: 772.0, ..INFO.settings_area }
    }

    fn always_show_sports(&self) -> bool {
        true
    }

    fn wire(&self, l: &LaptopWindow) {
        let state = l.global::<BeamState>();
        let wedges = |radius| {
            let step = 180.0 / INFO.tabs.len() as f32;
            let paths = (0..INFO.tabs.len()).map(|i| {
                let a = -90.0 + i as f32 * step;
                crate::ring_geom::wedge_path(215.0, 215.0, 126.0, radius, a + 0.9, a + step - 0.9, 0.0).0.into()
            }).collect::<Vec<_>>();
            ModelRc::new(VecModel::from(paths))
        };
        state.set_wedges(wedges(166.0));
        state.set_raised(wedges(184.0));
        let weak = l.as_weak();
        state.on_point(move |id, click| {
            if let Some(l) = weak.upgrade() {
                match l.global::<TvUi>().get_screen().as_str() {
                    "home" => home::point(&l, &id, click),
                    "collections" => collections::point(&l, &id, click),
                    "collection" => collection::point(&l, &id, click),
                    "apps" => apps::point(&l, &id, click),
                    "info" => info::point(&l, &id, click),
                    "movie" | "show" if panel::active(&l) => panel::point(&l, &id, click),
                    "sports" => sports::point(&l, &id, click),
                    "show" => show::point(&l, &id, click),
                    "movie" => movie::point(&l, &id, click),
                    "library" if browse::active(&l) => browse::point(&l, &id, click),
                    "library" => library::point(&l, &id, click),
                    _ => {}
                }
            }
        });
        let weak = l.as_weak();
        state.on_ray(move |x, y, click| {
            let Some(l) = weak.upgrade() else { return };
            let angle = (x - 960.).atan2(1150. - y).to_degrees();
            let rays = [-73., -58.6, -44., 0., 44., 58.6, 73.];
            if let Some(i) = rays.iter().position(|a| (angle - a).abs() <= 5.7)
                && i != HOME
            {
                home::point(&l, &format!("ray:{i}"), click);
            }
        });
        let weak = l.as_weak();
        state.on_lens(move |x, y, click| {
            let Some(l) = weak.upgrade() else { return };
            // Rotate the upper semicircle into the first half of a full clock.
            let n = INFO.tabs.len();
            let Some(i) = crate::ring_geom::wedge_hit(0.0, 0.0, 126.0, 184.0, n * 2, -y, x)
                .filter(|i| *i < n) else { return };
            if !tv_nav::dock_focused() {
                tv_nav::focus_dock(&l);
                tv_nav::sync(&l);
            }
            l.global::<BeamState>().set_section(i as i32);
            if click {
                open(&l, i);
            }
        });
    }

    fn sync(&self, l: &LaptopWindow) {
        let tv = l.global::<TvUi>();
        let screen = tv.get_screen();
        let state = l.global::<BeamState>();
        state.set_page_section(section(l));
        if screen != "home" { home::leave(); }
        if screen != "apps" { apps::leave(); }
        if screen != "info" { info::leave(); }
        if screen != "library" { library::leave(); }
        if screen != "movie" { movie::leave(l, screen == "collection"); }
        if screen != "sports" { sports::leave(); }
        if screen != "show" { show::leave(); }
        if screen != "collections" { collections::leave(); }
        if !matches!(screen.as_str(), "movie" | "show") { panel::clear(l); }
        if browse::active(l) && !matches!(screen.as_str(), "library" | "movie" | "show" | "collection") {
            browse::leave(l);
        }
        if screen != "home" && !tv.get_bar_focused() {
            state.set_section(section(l));
        }
        match screen.as_str() {
            "home" => home::sync(l),
            "apps" => apps::sync(l),
            "library" if browse::active(l) => browse::sync(l),
            "library" => library::sync(l),
            "info" => info::sync(l),
            "collections" => collections::sync(l),
            "collection" => collection::sync(l),
            "movie" => movie::sync(l),
            "sports" => sports::sync(l),
            "show" => show::sync(l),
            _ => state.set_focus_id("".into()),
        }
    }

    fn sports_changed(&self, l: &LaptopWindow) {
        if l.global::<TvUi>().get_screen() == "sports" { sports::sync(l); }
    }

    fn information(&self, l: &LaptopWindow, facts: &crate::bridge::info::Facts) {
        info::fill(l, facts);
    }

    fn on_minute(&self, l: &LaptopWindow) {
        match l.global::<TvUi>().get_screen().as_str() {
            "home" => home::sync(l),
            "apps" => apps::sync(l),
            "library" if browse::active(l) => browse::sync(l),
            "library" => library::sync(l),
            "show" => show::sync(l),
            _ => {}
        }
    }

    fn wheel(&self, l: &LaptopWindow, delta: f32) -> bool {
        match l.global::<TvUi>().get_screen().as_str() {
            "movie" | "show" if panel::active(l) => panel::wheel(l, delta),
            "sports" => sports::wheel(l, delta),
            "show" => show::wheel(l, delta),
            "collections" => collections::wheel(l, delta),
            "collection" => collection::wheel(l, delta),
            "apps" => apps::wheel(l, delta),
            "library" if browse::active(l) => browse::wheel(l, delta),
            "library" => library::wheel(l, delta),
            _ => false,
        }
    }

    fn hovered(&self, l: &LaptopWindow) {
        self.sync(l);
    }

    fn open_menu(&self, l: &LaptopWindow) -> bool {
        tv_nav::focus_dock(l);
        l.global::<BeamState>().set_section(section(l));
        tv_nav::sync(l);
        true
    }

    fn key(&self, l: &LaptopWindow, text: &str) -> Option<bool> {
        let screen = l.global::<TvUi>().get_screen();
        if screen.ends_with("_picker") {
            return None;
        }
        let state = l.global::<BeamState>();
        if tv_nav::dock_focused() {
            let i = state.get_section();
            match decode_dir(text) {
                Some(Dir::Left) => state.set_section((i - 1).max(0)),
                Some(Dir::Right) => state.set_section((i + 1).min(INFO.tabs.len() as i32 - 1)),
                Some(Dir::Up) => tv_nav::leave_dock(l),
                Some(Dir::Down) => {}
                None if is_back(text) => open(l, HOME),
                None if is_ok(text) => open(l, i as usize),
                None => return None,
            }
            return Some(true);
        }
        match screen.as_str() {
            "home" => home::key(l, text),
            "collections" => collections::key(l, text),
            "collection" => collection::key(l, text),
            "apps" => apps::key(l, text),
            "info" => info::key(l, text),
            "library" if browse::active(l) => browse::key(l, text),
            "library" => library::key(l, text),
            "movie" | "show" if panel::active(l) => panel::key(l, text),
            "movie" => movie::key(l, text),
            "sports" => sports::key(l, text),
            "show" => show::key(l, text),
            _ if is_back(text) || decode_dir(text) == Some(Dir::Down) => Some(self.open_menu(l)),
            _ => None,
        }
    }

    fn open_collection(&self, _: &LaptopWindow, movie: Option<String>) -> Page {
        collection::opened(movie);
        Page::Collection(crate::bridge::float_collections::wanted())
    }
}

const HOME: usize = 3;

fn section(l: &LaptopWindow) -> i32 {
    let tv = l.global::<TvUi>();
    let tab = match tv.get_screen().as_str() {
        "show" | "movie" => Tab::Library,
        "collection" => Tab::Collections,
        _ => Tab::from_index(tv.get_active_tab() as usize).unwrap_or(Tab::Home),
    };
    INFO.tabs.iter().position(|t| *t == tab).unwrap_or(HOME) as i32
}

fn open(l: &LaptopWindow, i: usize) {
    if browse::active(l) { browse::leave(l); }
    let Some(&tab) = INFO.tabs.get(i) else { return };
    if tab == Tab::Sports {
        l.global::<TvUi>().set_sports_tab("scoreboard".into());
    }
    if tab == Tab::Home {
        home::leave();
    }
    tv_nav::switch_tab(l, tab);
}

#[cfg(test)]
mod tests;
