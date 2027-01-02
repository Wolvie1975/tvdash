mod apps;
mod forecast;
mod home;
mod information;
mod nav;
mod palette;
mod score;
#[cfg(all(test, feature = "ui-material"))]
mod tests;

use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode};
use tvdash_core::config::DashboardUi;

use crate::dashboards::{Dashboard, Info, LibraryInfo};
use crate::focus::{Dir, Rect};
use crate::settings::rows::Row;
use crate::shell_tv::{Page, Tab};
use crate::{Dash, InfoState, LaptopWindow, MaterialState, TvUi, bridge::info::Facts, tint::Hue, tv_nav};

pub struct Material;

static INFO: Info = Info {
    ui: DashboardUi::Material,
    built_in: cfg!(feature = "ui-material"),
    tabs: &Tab::ORDER,
    settings_area: Rect { x: 196.0, y: 140.0, w: 1676.0, h: 908.0 },
    search: false,
    page_while_playing: true,
    movie_tab: "cast",
    about_show: true,
    all_sports_days: true,
    library: LibraryInfo { shelf: 8, rail: true, all_episodes: true, episode_counts: true, browse: true },
};

fn activate(laptop: &LaptopWindow, id: &str) {
    let tv = laptop.global::<TvUi>();
    let dash = laptop.global::<Dash>();
    match id {
        "clock" => tv_nav::open_clock_face_picker(laptop),
        "score" if score::open(laptop) => {}
        "status" => tv_nav::switch_tab(laptop, Tab::Information),
        "weather" | "leaf" | "score" => {
            let info = laptop.global::<InfoState>();
            if !info.get_has_weather() && (id != "leaf" || info.get_leaf_state() == "off") {
                info.invoke_check_weather();
            } else {
                tv_nav::switch_tab(laptop, Tab::Information);
            }
        }
        "game-back" => { score::back(laptop); }
        "add" if tv.get_screen() == "apps" => laptop.global::<crate::SiteEditor>().invoke_add(),
        "advisory" | "retry-weather" | "check-leaf" => information::activate(laptop, id),
        "corner" if tv.get_corner_active() => {
            let resume = !tv.get_corner_live();
            tv.set_hud_open(false);
            tv.set_video_full(true);
            if resume {
                dash.invoke_transport("resume".into());
            }
        }
        "corner:pause" if tv.get_corner_live() => dash.invoke_transport("play-pause".into()),
        "corner:close" if tv.get_corner_active() => dash.invoke_transport("stop".into()),
        _ => home::activate(laptop, id),
    }
}

impl Dashboard for Material {
    fn info(&self) -> &'static Info {
        &INFO
    }

    fn wire(&self, laptop: &LaptopWindow) {
        let state = laptop.global::<MaterialState>();
        let weak = laptop.as_weak();
        state.on_activate(move |id| {
            if let Some(laptop) = weak.upgrade() {
                nav::point_at(&laptop, &id);
                activate(&laptop, &id);
            }
        });
        let weak = laptop.as_weak();
        state.on_hover(move |id| {
            if let Some(laptop) = weak.upgrade() {
                nav::point_at(&laptop, &id);
            }
        });
        let weak = laptop.as_weak();
        state.on_hover_tab(move |tab| {
            if let Some(laptop) = weak.upgrade() {
                nav::hover_tab(&laptop, tab);
            }
        });
        let weak = laptop.as_weak();
        state.on_open_tab(move |tab| {
            if let Some(laptop) = weak.upgrade() {
                laptop.global::<TvUi>().invoke_tab_clicked(tab);
            }
        });
        let weak = laptop.as_weak();
        state.on_sync_focus(move || {
            if let Some(laptop) = weak.upgrade() {
                tv_nav::sync(&laptop);
            }
        });
        let weak = laptop.as_weak();
        state.on_rotate_score(move || {
            if let Some(laptop) = weak.upgrade() {
                score::rotate(&laptop);
            }
        });
        let weak = laptop.as_weak();
        let timer = Timer::default();
        state.on_apply_hue(move |degrees| {
            timer.stop();
            if degrees < -1.0 {
                return;
            }
            let weak = weak.clone();
            timer.start(TimerMode::SingleShot, Duration::from_millis(250), move || {
                if let Some(laptop) = weak.upgrade() {
                    let hue = Hue { degrees, saturation: if degrees < 0.0 { 0.0 } else { 1.0 } };
                    laptop.global::<MaterialState>().set_palette(palette::from_art(hue));
                }
            });
        });
    }

    fn sync(&self, laptop: &LaptopWindow) {
        home::sync(laptop);
        if laptop.global::<TvUi>().get_screen() == "apps" {
            apps::fill(laptop);
        }
        nav::sync(laptop);
        score::update(laptop, false);
    }

    fn section_opens(&self, laptop: &LaptopWindow) {
        score::clear(laptop);
    }

    fn on_minute(&self, laptop: &LaptopWindow) {
        home::sync(laptop);
        score::update(laptop, true);
    }

    fn information(&self, laptop: &LaptopWindow, facts: &Facts<'_>) {
        forecast::update(laptop, facts);
        information::fill(laptop, facts);
    }

    fn score_summary(
        &self,
        laptop: &LaptopWindow,
        day: &str,
        result: &Result<tvdash_core::models::ScoreboardPage, String>,
    ) {
        score::received(laptop, day, result);
    }

    fn hovered(&self, laptop: &LaptopWindow) {
        nav::publish(laptop);
    }

    fn open_menu(&self, laptop: &LaptopWindow) -> bool {
        nav::open_dock(laptop);
        true
    }

    fn key(&self, laptop: &LaptopWindow, text: &str) -> Option<bool> {
        nav::key(laptop, text)
    }

    fn wheel(&self, laptop: &LaptopWindow, delta: f32) -> bool {
        apps::wheel(laptop, delta)
    }

    fn settings_page_area(&self, laptop: &LaptopWindow, _section: &str) -> Rect {
        let mut area = INFO.settings_area;
        if laptop.global::<TvUi>().get_corner_active() {
            area.w = 1180.0;
        }
        area
    }

    fn settings_edge(&self, laptop: &LaptopWindow, dir: Dir) -> bool {
        match dir {
            Dir::Left => nav::open_dock(laptop),
            Dir::Right => {
                let id = if laptop.global::<TvUi>().get_corner_active() { "corner" } else { "status" };
                nav::point_at(laptop, id);
            }
            _ => return false,
        }
        true
    }

    fn settings_rows(&self, laptop: &LaptopWindow) -> Vec<Row> {
        let tv = laptop.global::<TvUi>();
        vec![
            Row {
                on: tv.get_corner_enabled(),
                sub: "Pause playback in the corner when switched off".into(),
                ..Row::new("switch", "x:corner", "Play video in corner")
            },
            Row {
                on: tv.get_corner_animate(),
                sub: "Switch instantly between full screen and the corner when off".into(),
                ..Row::new("switch", "x:corner-motion", "Animate player resize")
            },
        ]
    }

    fn settings_ok(&self, laptop: &LaptopWindow, id: &str) {
        let tv = laptop.global::<TvUi>();
        match id {
            "x:corner-motion" => tv.set_corner_animate(!tv.get_corner_animate()),
            "x:corner" => {
                let on = !tv.get_corner_enabled();
                tv.set_corner_enabled(on);
                if !on && tv.get_corner_active() {
                    laptop.global::<Dash>().invoke_transport("pause".into());
                }
            }
            _ => {}
        }
    }

    fn open_collection(&self, _laptop: &LaptopWindow, _movie: Option<String>) -> Page {
        Page::Collections
    }
}
