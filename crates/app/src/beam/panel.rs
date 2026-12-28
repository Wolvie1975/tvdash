//! Cast and extras share one scrollable overlay on both title pages.
use std::cell::RefCell;

use slint::Model;
use tvdash_core::Command;

use super::*;
use crate::{BeamDetailRow, bridge, nav::scroll};

const VISIBLE: usize = 5;

#[derive(Default)]
struct List {
    selected: usize,
    first: usize,
    close: bool,
    wheel: f32,
}

thread_local! {
    static LIST: RefCell<List> = RefCell::default();
}

pub(super) fn active(l: &LaptopWindow) -> bool {
    !l.global::<BeamState>().get_detail_panel().is_empty()
}

pub(super) fn clear(l: &LaptopWindow) {
    if active(l) {
        let state = l.global::<BeamState>();
        state.set_detail_panel("".into());
        state.set_detail_rows(ModelRc::default());
    }
}

pub(super) fn open(l: &LaptopWindow, kind: &str) {
    LIST.set(List::default());
    l.global::<BeamState>().set_detail_panel(kind.into());
    Beam.sync(l);
}

pub(super) fn sync(l: &LaptopWindow, count: usize, row: impl Fn(usize) -> Option<BeamDetailRow>) {
    if count == 0 {
        clear(l);
        return;
    }
    let state = l.global::<BeamState>();
    LIST.with_borrow_mut(|list| {
        list.selected = list.selected.min(count - 1);
        list.first = scroll::keep_visible(list.first, list.selected, count, VISIBLE);
        state.set_detail_count(count as i32);
        state.set_detail_first(list.first as i32);
        let rows: Vec<_> = (list.first..count.min(list.first + VISIBLE)).filter_map(row).collect();
        if !state.get_detail_rows().iter().eq(rows.iter().cloned()) {
            state.set_detail_rows(ModelRc::new(VecModel::from(rows)));
        }
        let id = if list.close { "close".into() } else { format!("row:{}", list.selected) };
        state.set_focus_id(if tv_nav::dock_focused() { "".into() } else { id.into() });
    });
}

pub(super) fn point(l: &LaptopWindow, id: &str, click: bool) {
    let state = l.global::<BeamState>();
    if !click && state.get_focus_id() == id { return; }
    if id == "close" && click {
        clear(l);
    } else if id == "close" {
        LIST.with_borrow_mut(|s| s.close = true);
    } else if let Some(i) = id.strip_prefix("row:").and_then(|s| s.parse::<usize>().ok())
        && i < state.get_detail_count() as usize
    {
        LIST.with_borrow_mut(|s| { s.selected = i; s.close = false; });
        if click && state.get_detail_panel() == "extras"
            && let Some(row) = state.get_detail_rows().row_data(i.saturating_sub(state.get_detail_first() as usize))
        {
            bridge::send_command(Command::PlayExtra(row.key.to_string()));
        }
    } else { return; }
    if tv_nav::dock_focused() { tv_nav::leave_dock(l); } else { Beam.sync(l); }
}

pub(super) fn key(l: &LaptopWindow, text: &str) -> Option<bool> {
    let state = l.global::<BeamState>();
    let (i, close) = LIST.with_borrow(|s| (s.selected, s.close));
    if is_back(text) || decode_dir(text) == Some(Dir::Left) {
        point(l, "close", true);
    } else if is_ok(text) {
        point(l, &state.get_focus_id(), true);
    } else {
        match decode_dir(text)? {
            Dir::Down if close => point(l, &format!("row:{i}"), false),
            Dir::Down if i + 1 < state.get_detail_count() as usize => point(l, &format!("row:{}", i+1), false),
            Dir::Down => return Some(Beam.open_menu(l)),
            Dir::Up if i > 0 && !close => point(l, &format!("row:{}", i-1), false),
            Dir::Up => point(l, "close", false),
            _ => {}
        }
    }
    Some(true)
}

pub(super) fn wheel(l: &LaptopWindow, delta: f32) -> bool {
    if tv_nav::dock_focused() { return false; }
    let next = LIST.with_borrow_mut(|s| {
        if s.wheel * delta < 0. { s.wheel = 0.; }
        s.wheel += delta;
        if s.wheel.abs() < 40. { return None; }
        let down = s.wheel < 0.;
        s.wheel = 0.;
        let n = l.global::<BeamState>().get_detail_count() as usize;
        Some(if down { (s.selected + 1).min(n.saturating_sub(1)) } else { s.selected.saturating_sub(1) })
    });
    if let Some(i) = next { point(l, &format!("row:{i}"), false); }
    true
}
