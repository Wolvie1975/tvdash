//! Two rows of six apps. Keep focus on the same site when a launch reorders the grid.
use std::cell::RefCell;

use slint::Model;

use super::*;
use crate::nav::{Target, page::{Landing, PageFocus}, scroll};
use crate::{AppsPage, BeamApp, Dash, bridge, format};

const COLS: usize = 6;
const ROWS: usize = 2;

#[derive(Default)]
struct Grid {
    page: PageFocus<Tab>,
    first: usize,
    wheel: f32,
}

thread_local! {
    static GRID: RefCell<Grid> = RefCell::default();
}

pub(super) fn leave() {
    GRID.with_borrow_mut(|g| g.page.leave());
}

fn refresh(l: &LaptopWindow) {
    let Some(usage) = bridge::site_usage() else { return };
    let now = chrono::Utc::now().timestamp();
    // AppsPage is A–Z. A stable sort keeps that order for ties and unused sites.
    let mut apps: Vec<_> = l.global::<AppsPage>().get_apps().iter().filter_map(|tile| {
        let &(index, at) = usage.get(tile.name.as_str())?;
        Some((at, BeamApp {
            tile,
            site_index: index as i32,
            last_used: at.map(|t| format::last_used(t, now)).unwrap_or_default().into(),
        }))
    }).collect();
    apps.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let state = l.global::<BeamState>();
    let old = state.get_apps();
    if old.row_count() != apps.len() {
        let rows: Vec<_> = apps.into_iter().map(|(_, app)| app).collect();
        state.set_apps(ModelRc::new(VecModel::from(rows)));
    } else {
        for (i, (_, app)) in apps.into_iter().enumerate() {
            if old.row_data(i).as_ref() != Some(&app) {
                old.set_row_data(i, app);
            }
        }
    }
}

pub(super) fn sync(l: &LaptopWindow) {
    refresh(l);
    let state = l.global::<BeamState>();
    let apps = state.get_apps();
    let targets = apps.iter().enumerate().map(|(i, app)| Target {
        id: format!("app:{}", app.tile.name),
        rect: Rect {
            x: 60. + 300. * (i % COLS) as f32,
            y: 100. + 340. * (i / COLS) as f32,
            w: 300., h: 300.,
        },
    }).collect();
    let from = tv_nav::focused_tile();
    let (index, first, id) = GRID.with_borrow_mut(|g| {
        let entered = g.page.enter("apps", Tab::Apps, from);
        if entered {
            g.first = 0;
            g.wheel = 0.;
        }
        let index = g.page.land(Tab::Apps, targets, Landing {
            from, entered, start: "", want: None, gone: [None, None],
        }, |_| false);
        g.first = scroll::keep_visible(g.first, index / COLS, apps.row_count().div_ceil(COLS), ROWS);
        (index, g.first, g.page.focus.focused_id().unwrap_or_default().to_owned())
    });
    tv_nav::set_focused_tile(l, index);
    state.set_app_index(index as i32);
    state.set_apps_top(first as i32);
    state.set_focus_id(if tv_nav::dock_focused() { "".into() } else { id.into() });
}

fn select(l: &LaptopWindow, index: usize) {
    GRID.with_borrow_mut(|g| g.page.used());
    tv_nav::hover_tile(l, index);
}

pub(super) fn point(l: &LaptopWindow, id: &str, click: bool) {
    let Some(i) = GRID.with_borrow(|g| g.page.focus.position(id)) else { return };
    if tv_nav::dock_focused() || tv_nav::focused_tile() != i {
        select(l, i);
    }
    if click && let Some(app) = l.global::<BeamState>().get_apps().row_data(i) {
        l.global::<Dash>().invoke_open_site(app.site_index);
    }
}

pub(super) fn key(l: &LaptopWindow, text: &str) -> Option<bool> {
    let state = l.global::<BeamState>();
    let n = state.get_apps().row_count();
    let i = tv_nav::focused_tile();
    if is_back(text) || (n == 0 && (is_ok(text) || decode_dir(text).is_some())) {
        return Some(Beam.open_menu(l));
    }
    if is_ok(text) {
        point(l, &state.get_focus_id(), true);
        return Some(true);
    }
    let next = match decode_dir(text)? {
        Dir::Left if i % COLS > 0 => i - 1,
        Dir::Right if i % COLS < COLS - 1 && i + 1 < n => i + 1,
        Dir::Up if i >= COLS => i - COLS,
        Dir::Down if (i / COLS + 1) * COLS < n => (i + COLS).min(n - 1),
        Dir::Down => return Some(Beam.open_menu(l)),
        _ => return Some(true),
    };
    select(l, next);
    Some(true)
}

pub(super) fn wheel(l: &LaptopWindow, delta: f32) -> bool {
    let n = l.global::<BeamState>().get_apps().row_count();
    if n == 0 || tv_nav::dock_focused() {
        return false;
    }
    let next = GRID.with_borrow_mut(|g| {
        if g.wheel * delta < 0. {
            g.wheel = 0.;
        }
        g.wheel += delta;
        if g.wheel.abs() < 40. {
            return None;
        }
        let step = if g.wheel > 0. { -1 } else { 1 };
        g.wheel = 0.;
        let (first, focused) = scroll::wheel(g.first, step, n, COLS, ROWS, Some(tv_nav::focused_tile()));
        g.first = first;
        focused
    });
    if let Some(i) = next {
        select(l, i);
    }
    true
}
