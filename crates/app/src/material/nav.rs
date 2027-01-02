use std::cell::RefCell;

use slint::{ComponentHandle, Model};

use crate::{
    HomeState, LaptopWindow, MaterialState, TvUi,
    focus::{Dir, Rect},
    nav::{
        Target,
        page::{Landing, PageFocus},
    },
    shell_tv::Tab,
    tv_nav,
};

thread_local! {
    static PAGE: RefCell<PageFocus<Tab>> = RefCell::default();
    static FROM_COLUMN: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn targets(laptop: &LaptopWindow) -> Vec<Target> {
    let tv = laptop.global::<TvUi>();
    let state = laptop.global::<MaterialState>();
    let hs = laptop.global::<HomeState>();
    let mut targets = Vec::new();
    let mut add = |id: &str, x, y, w, h| targets.push(Target { id: id.into(), rect: Rect { x, y, w, h } });
    let home = tv.get_screen() == "home";
    if home {
        add("resume", 236.0, 560.0, 200.0, 84.0);
        if !state.get_hero_page().is_empty() {
            add("page", 450.0, 560.0, 236.0, 84.0);
        }
        if state.get_can_restart() {
            add("start", 700.0, 560.0, 200.0, 84.0);
        }
        for (index, title) in state.get_next_up().iter().enumerate() {
            add(&format!("up:{}", title.key), 180.0 + 250.0 * index as f32, 778.0, 234.0, 150.0);
        }
        for (index, app) in hs.get_apps_bar().iter().take(6).enumerate() {
            add(&format!("app:{}", app.id), 1188.0 + 101.0 * (index % 2) as f32, 778.0 + 82.0 * (index / 2) as f32, 87.0, 68.0);
        }
    } else if !tv.get_corner_active() {
        // The clock stays at the right end even as weather and Leaf change the pill's width.
        add("status", 1778.0, 32.0, 110.0, 84.0);
    }
    if tv.get_screen() == "sports" && state.get_selected_game().valid {
        add("game-back", 232.0, 432.0, 160.0, 72.0);
    }
    if home || tv.get_corner_active() {
        add("clock", 1400.0, 32.0, 232.0, 232.0);
        add("weather", 1656.0, 32.0, 232.0, 232.0);
        add("leaf", 1400.0, 288.0, 488.0, 190.0);
        add("score", 1400.0, 502.0, 488.0, 194.0);
    }
    if tv.get_corner_active() {
        add("corner", 1400.0, 778.0, 488.0, 164.0);
        if tv.get_corner_live() {
            add("corner:pause", 1428.0, 980.0, 142.0, 46.0);
        }
        add("corner:close", 1582.0, 980.0, 120.0, 46.0);
    } else if home && hs.get_just_added().visible {
        add("added", 1400.0, 778.0, 488.0, 274.0);
    }
    match tv.get_screen().as_str() {
        "apps" => targets.extend(super::apps::targets(laptop)),
        "info" => targets.extend(super::information::targets(laptop)),
        _ => {}
    }
    targets
}

pub(super) fn sync(laptop: &LaptopWindow) {
    let tv = laptop.global::<TvUi>();
    let state = laptop.global::<MaterialState>();
    let screen = tv.get_screen();
    if screen.ends_with("_picker") {
        PAGE.with_borrow_mut(PageFocus::leave);
        state.set_focus_id("".into());
        return;
    }
    if tv.get_video_full() {
        return;
    }
    let view = Tab::from_index(tv.get_active_tab().max(0) as usize).unwrap_or(Tab::Home);
    let available = targets(laptop);
    let from = tv_nav::focused_tile();
    let start = match screen.as_str() {
        "home" => "resume".into(),
        "apps" => super::apps::start(laptop),
        "info" => super::information::start(laptop),
        "sports" if state.get_selected_game().valid => "game-back".into(),
        _ if tv.get_corner_active() => "corner".into(),
        _ => "status".into(),
    };
    let settings = screen == "settings";
    let index = PAGE.with_borrow_mut(|page| {
        let entered = page.enter(&screen, view, from);
        if entered {
            FROM_COLUMN.with_borrow_mut(|origin| *origin = None);
        }
        page.land(view, available, Landing {
            from: if settings { page.focus.index() } else { from },
            entered, start: &start, want: None, gone: [Some(&start), None],
        }, |_| false)
    });
    if screen == "apps" {
        let id = PAGE.with_borrow(|page| page.focus.focused_id().unwrap_or_default().to_owned());
        if super::apps::follow(laptop, &id) {
            PAGE.with_borrow_mut(|page| page.focus.place(targets(laptop), index));
        }
    }
    if settings && tv.get_settings_side_focused() && !tv.get_corner_active()
        && is_column(&state.get_focus_id())
    {
        tv.set_settings_side_focused(false);
        crate::settings::sync(laptop);
    }
    if !settings {
        tv_nav::set_focused_tile(laptop, index);
    }
    publish(laptop);
}

pub(super) fn publish(laptop: &LaptopWindow) {
    let tv = laptop.global::<TvUi>();
    let side = tv.get_screen() != "settings" || tv.get_settings_side_focused();
    let id = if !tv_nav::dock_focused() && side {
        PAGE.with_borrow(|page| page.focus.focused_id().unwrap_or_default().to_owned())
    } else {
        String::new()
    };
    laptop.global::<MaterialState>().set_focus_id(id.into());
}

pub(super) fn point_at(laptop: &LaptopWindow, id: &str) {
    let index = PAGE.with_borrow_mut(|page| {
        let origin = page.focus.focused_id().filter(|previous| !is_column(previous)).map(str::to_owned);
        page.focus.focus_id(id)?;
        if is_column(id) && origin.is_some() {
            FROM_COLUMN.with_borrow_mut(|from| *from = origin);
        }
        page.used();
        Some(page.focus.index())
    });
    let Some(index) = index else { return };
    let tv = laptop.global::<TvUi>();
    tv_nav::with_shell(|shell| shell.bar_focused = false);
    tv.set_bar_focused(false);
    if tv.get_screen() == "settings" {
        tv.set_settings_side_focused(true);
        crate::settings::sync(laptop);
    } else {
        tv_nav::set_focused_tile(laptop, index);
    }
    if tv.get_screen() == "apps" && super::apps::follow(laptop, id) {
        PAGE.with_borrow_mut(|page| page.focus.place(targets(laptop), index));
    }
    publish(laptop);
}

fn is_column(id: &str) -> bool {
    matches!(id, "clock" | "weather" | "leaf" | "score" | "added") || id.starts_with("corner")
}

pub(super) fn enter_column(laptop: &LaptopWindow, y: f32) {
    let closest = targets(laptop).into_iter()
        .filter(|target| is_column(&target.id) && !target.id.starts_with("corner:"))
        .min_by(|a, b| {
            let distance = |target: &Target| (target.rect.y + target.rect.h / 2.0 - y).abs();
            distance(a).total_cmp(&distance(b))
        });
    if let Some(target) = closest {
        point_at(laptop, &target.id);
    }
}

pub(super) fn open_dock(laptop: &LaptopWindow) {
    tv_nav::with_shell(|shell| shell.open_sheet());
    laptop.global::<TvUi>().set_settings_side_focused(false);
    tv_nav::sync(laptop);
}

pub(super) fn hover_tab(laptop: &LaptopWindow, index: i32) {
    let Some(tab) = Tab::from_index(index.max(0) as usize) else { return };
    let changed = tv_nav::with_shell(|shell| {
        let slot = shell.menu_tabs().position(|item| item == tab);
        if let Some(slot) = slot {
            shell.menu_focus = slot;
            shell.bar_focused = true;
        }
        slot.is_some()
    });
    if changed {
        laptop.global::<TvUi>().set_settings_side_focused(false);
        tv_nav::sync(laptop);
    }
}

fn dock_key(laptop: &LaptopWindow, text: &str) -> Option<bool> {
    let dir = tv_nav::decode_dir(text);
    if matches!(dir, Some(Dir::Up | Dir::Down)) {
        tv_nav::with_shell(|shell| {
            let max = shell.menu_tabs().count().saturating_sub(1);
            shell.menu_focus = if dir == Some(Dir::Up) {
                shell.menu_focus.saturating_sub(1)
            } else {
                (shell.menu_focus + 1).min(max)
            };
        });
        tv_nav::sync(laptop);
    } else if dir == Some(Dir::Right) || tv_nav::is_ok(text) {
        let (tab, current) = tv_nav::with_shell(|shell| (shell.menu_tabs().nth(shell.menu_focus), shell.tab));
        if let Some(tab) = tab.filter(|tab| *tab != current) {
            tv_nav::switch_tab(laptop, tab);
        } else {
            tv_nav::leave_dock(laptop);
        }
    } else if tv_nav::is_back(text) {
        tv_nav::leave_dock(laptop);
    } else {
        return dir.map(|_| true);
    }
    Some(true)
}

pub(super) fn key(laptop: &LaptopWindow, text: &str) -> Option<bool> {
    let tv = laptop.global::<TvUi>();
    if tv.get_screen().ends_with("_picker") {
        return None;
    }
    if tv_nav::dock_focused() {
        return dock_key(laptop, text);
    }
    if tv.get_screen() == "sports" && tv_nav::is_back(text) && super::score::back(laptop) {
        return Some(true);
    }
    if tv_nav::is_ok(text) {
        let id = PAGE.with_borrow(|page| page.focus.focused_id().map(str::to_owned))?;
        super::activate(laptop, &id);
        return Some(true);
    }
    let settings_side = tv.get_screen() == "settings" && tv.get_settings_side_focused();
    let dir = tv_nav::decode_dir(text);
    if settings_side && (dir == Some(Dir::Left) || tv_nav::is_back(text)) {
        tv.set_settings_side_focused(false);
        crate::settings::sync(laptop);
        publish(laptop);
        return Some(true);
    }
    let dir = dir?;
    if tv.get_screen() == "apps" {
        let id = PAGE.with_borrow(|page| page.focus.focused_id().unwrap_or_default().to_owned());
        if let Some(used) = super::apps::navigate(laptop, &id, dir) {
            return Some(used);
        }
    }
    let next = PAGE.with_borrow(|page| {
        if dir == Dir::Left && page.focus.focused_id().is_some_and(|id| is_column(id) && id != "weather") {
            let origin = FROM_COLUMN.with_borrow(|origin| {
                origin.as_deref().filter(|id| page.focus.position(id).is_some()).map(str::to_owned)
            });
            if origin.is_some() {
                return origin;
            }
        }
        match (page.focus.focused_id(), dir) {
            (Some("corner"), Dir::Right) if tv.get_corner_live() => Some("corner:pause"),
            (Some("corner"), Dir::Right) => Some("corner:close"),
            (Some("corner:pause"), Dir::Up) | (Some("corner:close"), Dir::Up) => Some("corner"),
            _ => page.focus.step(dir),
        }.map(str::to_owned)
    });
    if let Some(id) = next {
        point_at(laptop, &id);
    } else if dir == Dir::Left {
        open_dock(laptop);
    }
    Some(true)
}
