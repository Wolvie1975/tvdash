use std::cmp::Reverse;

use slint::{Color, ComponentHandle, Model};

use crate::{AppsPage, LaptopWindow, MaterialState, TvUi, bridge, focus::{Dir, Rect}, nav::Target};

const ROWS: usize = 3;
const ROW_STEP: f32 = 309.0;

fn columns(laptop: &LaptopWindow) -> usize {
    if laptop.global::<TvUi>().get_corner_active() { 3 } else { 4 }
}

pub(super) fn fill(laptop: &LaptopWindow) {
    let Some(usage) = bridge::site_usage() else { return };
    let recent = bridge::try_recent_apps().unwrap_or_default();
    let collection = laptop.global::<AppsPage>().get_apps();
    let mut apps: Vec<_> = collection.iter().collect();
    apps.sort_by_key(|app| {
        let opened = usage.get(app.name.as_str()).and_then(|(_, at)| *at);
        let latest = recent.iter().find(|(id, _)| id == app.id.as_str()).map(|(_, at)| *at);
        Reverse(opened.max(latest))
    });
    for app in &mut apps {
        let bg = app.color;
        if bg.red().max(bg.green()).max(bg.blue()) <= 22 {
            app.color = Color::from_rgb_u8(42, 42, 45);
        }
    }
    let state = laptop.global::<MaterialState>();
    let limit = apps.len().div_ceil(columns(laptop)).saturating_sub(ROWS);
    state.set_apps_first_row(state.get_apps_first_row().clamp(0, limit as i32));
    crate::model::update(state.get_apps(), apps, |model| state.set_apps(model));
}

pub(super) fn start(laptop: &LaptopWindow) -> String {
    laptop.global::<MaterialState>().get_apps().row_data(0)
        .map_or_else(|| "add".into(), |app| format!("app:{}", app.id))
}

pub(super) fn targets(laptop: &LaptopWindow) -> Vec<Target> {
    let state = laptop.global::<MaterialState>();
    let columns = columns(laptop);
    let tile_width = if columns == 4 { 412.0 } else { (1196.0 - 40.0) / 3.0 };
    let first = state.get_apps_first_row() as f32;
    let mut out = vec![Target { id: "add".into(), rect: Rect { x: 404.0, y: 46.0, w: 170.0, h: 56.0 } }];
    out.extend(state.get_apps().iter().enumerate().map(|(i, app)| Target {
        id: format!("app:{}", app.id),
        rect: Rect {
            x: 180.0 + (i % columns) as f32 * (tile_width + 20.0),
            y: 140.0 + ((i / columns) as f32 - first) * ROW_STEP,
            w: tile_width,
            h: 289.0,
        },
    }));
    out
}

fn app_index(laptop: &LaptopWindow, id: &str) -> Option<usize> {
    let id = id.strip_prefix("app:")?;
    laptop.global::<MaterialState>().get_apps().iter().position(|app| app.id == id)
}

pub(super) fn follow(laptop: &LaptopWindow, id: &str) -> bool {
    let Some(index) = app_index(laptop, id) else { return false };
    let row = index / columns(laptop);
    let state = laptop.global::<MaterialState>();
    let first = state.get_apps_first_row().max(0) as usize;
    let visible = first.clamp(row.saturating_sub(ROWS - 1), row);
    state.set_apps_first_row(visible as i32);
    visible != first
}

pub(super) fn navigate(laptop: &LaptopWindow, id: &str, dir: Dir) -> Option<bool> {
    let index = app_index(laptop, id)?;
    let model = laptop.global::<MaterialState>().get_apps();
    let columns = columns(laptop);
    let last = model.row_count() - 1;
    let column = index % columns;
    let next = match dir {
        Dir::Left if column == 0 => {
            super::nav::open_dock(laptop);
            return Some(true);
        }
        Dir::Left => index - 1,
        Dir::Right if column + 1 == columns || index == last => {
            let first = laptop.global::<MaterialState>().get_apps_first_row() as f32;
            let y = 140.0 + ((index / columns) as f32 - first) * ROW_STEP + 144.5;
            super::nav::enter_column(laptop, y);
            return Some(true);
        }
        Dir::Right => index + 1,
        Dir::Up if index < columns => {
            super::nav::point_at(laptop, "add");
            return Some(true);
        }
        Dir::Up => index - columns,
        Dir::Down if index / columns < last / columns => (index + columns).min(last),
        Dir::Down => return Some(true),
    };
    if let Some(app) = model.row_data(next) {
        super::nav::point_at(laptop, &format!("app:{}", app.id));
    }
    Some(true)
}

pub(super) fn wheel(laptop: &LaptopWindow, delta: f32) -> bool {
    if laptop.global::<TvUi>().get_screen() != "apps" || delta == 0.0 {
        return false;
    }
    let state = laptop.global::<MaterialState>();
    let columns = columns(laptop);
    let model = state.get_apps();
    let first = state.get_apps_first_row().max(0) as usize;
    let limit = model.row_count().div_ceil(columns).saturating_sub(ROWS);
    let next = if delta < 0.0 { (first + 1).min(limit) } else { first.saturating_sub(1) };
    if first != next {
        state.set_apps_first_row(next as i32);
        if let Some(index) = app_index(laptop, &state.get_focus_id()) {
            let row = (index / columns).clamp(next, next + ROWS - 1);
            let index = (row * columns + index % columns).min(model.row_count() - 1);
            if let Some(app) = model.row_data(index) {
                super::nav::point_at(laptop, &format!("app:{}", app.id));
            }
        }
        super::nav::sync(laptop);
    }
    true
}
