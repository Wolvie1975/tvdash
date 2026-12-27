//! Movie actions are keyed by name so a late trailer or collection cannot move focus.
use std::cell::RefCell;

use slint::Model;

use super::*;
use crate::{BeamDetailRow, MoviePageState, nav::scroll, words};

const VISIBLE: usize = 5;

#[derive(Default)]
struct Movie {
    key: String,
    focus: String,
    last: String,
    list: Option<usize>,
    first: usize,
    wheel: f32,
}

thread_local! {
    static RT: RefCell<Movie> = RefCell::default();
}

pub(super) fn leave(l: &LaptopWindow, collection: bool) {
    let state = l.global::<BeamState>();
    state.set_movie_expand(false);
    if !collection {
        RT.with_borrow_mut(|m| {
            if !m.key.is_empty() { *m = Movie::default(); }
        });
    }
    if !state.get_detail_panel().is_empty() {
        state.set_detail_panel("".into());
        state.set_detail_rows(ModelRc::default());
    }
}

fn actions(mp: &MoviePageState) -> Vec<&'static str> {
    [
        ("start", mp.get_show_from_start()),
        ("trailer", mp.get_has_trailer()),
        ("cast", mp.get_cast().row_count() + mp.get_crew().row_count() > 0),
        ("collection", mp.get_in_collection()),
        ("extras", mp.get_extras().row_count() > 0),
    ].into_iter().filter_map(|(id, available)| available.then_some(id)).collect()
}

fn count(mp: &MoviePageState, panel: &str) -> usize {
    match panel {
        "cast" => mp.get_cast().row_count() + mp.get_crew().row_count(),
        "extras" => mp.get_extras().row_count(),
        _ => 0,
    }
}

fn row(mp: &MoviePageState, panel: &str, index: usize) -> Option<BeamDetailRow> {
    if panel == "extras" {
        let extra = mp.get_extras().row_data(index)?;
        let subtitle = if extra.duration.is_empty() { extra.kind } else {
            format!("{} · {}", extra.kind, extra.duration).into()
        };
        return Some(BeamDetailRow { title: extra.title, subtitle, image_data: extra.thumb, ..Default::default() });
    }
    let cast = mp.get_cast();
    let person = if index < cast.row_count() {
        cast.row_data(index)?
    } else {
        mp.get_crew().row_data(index - cast.row_count())?
    };
    Some(BeamDetailRow {
        title: person.name, subtitle: person.role, image_data: person.photo,
        initials: person.initials, tint: person.tint,
    })
}

pub(super) fn sync(l: &LaptopWindow) {
    let mp = l.global::<MoviePageState>();
    let state = l.global::<BeamState>();
    let available = actions(&mp);
    if !state.get_movie_actions().iter().map(|s| s.to_string()).eq(available.iter().copied()) {
        let labels: Vec<slint::SharedString> = available.iter().map(|&s| s.into()).collect();
        state.set_movie_actions(ModelRc::new(VecModel::from(labels)));
    }
    let tab = Tab::from_index(l.global::<TvUi>().get_active_tab() as usize);
    state.set_movie_parent(if browse::active(l) { words::BROWSE_ALL } else {
        match tab {
            Some(Tab::Home) => words::HOME,
            Some(Tab::Collections) => words::COLLECTIONS,
            _ => words::LIBRARY,
        }
    }.into());
    RT.with_borrow_mut(|m| {
        if m.key != mp.get_rating_key().as_str() {
            *m = Movie { key: mp.get_rating_key().to_string(), focus: "play".into(), ..Default::default() };
        }
        if !available.contains(&m.last.as_str()) {
            m.last = available.get(available.len().saturating_sub(1) / 2).copied().unwrap_or_default().into();
        }
        let n = count(&mp, &m.last);
        if n == 0 { m.list = None; }
        if let Some(i) = m.list {
            let i = i.min(n - 1);
            m.list = Some(i);
            m.first = scroll::keep_visible(m.first, i, n, VISIBLE);
            if m.focus != "close" { m.focus = format!("row:{i}"); }
            state.set_detail_panel(m.last.as_str().into());
            state.set_detail_count(n as i32);
            state.set_detail_first(m.first as i32);
            let rows: Vec<_> = (m.first..n.min(m.first + VISIBLE)).filter_map(|j| row(&mp, &m.last, j)).collect();
            if !state.get_detail_rows().iter().eq(rows.iter().cloned()) {
                state.set_detail_rows(ModelRc::new(VecModel::from(rows)));
            }
        } else {
            if !state.get_detail_panel().is_empty() {
                state.set_detail_panel("".into());
                state.set_detail_rows(ModelRc::default());
            }
            if m.focus != "back" && !available.contains(&m.focus.as_str()) { m.focus = "play".into(); }
        }
        let index = available.iter().position(|&s| s == m.last).unwrap_or_default();
        state.set_movie_index(index as i32);
        state.set_focus_id(if tv_nav::dock_focused() { "".into() } else { m.focus.as_str().into() });
        tv_nav::set_focused_tile(l, if m.focus == "play" { 0 } else { index + 1 });
    });
}

fn dismiss(l: &LaptopWindow) {
    RT.with_borrow_mut(|m| {
        m.list = None;
        m.focus.clone_from(&m.last);
        m.wheel = 0.;
    });
    sync(l);
}

pub(super) fn point(l: &LaptopWindow, id: &str, click: bool) {
    if !click && l.global::<BeamState>().get_focus_id() == id { return; }
    let mp = l.global::<MoviePageState>();
    let available = actions(&mp);
    let valid = RT.with_borrow_mut(|m| {
        if m.list.is_some() {
            if let Some(i) = id.strip_prefix("row:").and_then(|s| s.parse::<usize>().ok())
                && i < count(&mp, &m.last)
            {
                m.list = Some(i);
            } else if id != "close" { return false; }
        } else if available.contains(&id) {
            m.last = id.into();
        } else if id != "back" && (id != "play" || mp.get_loading()) {
            return false;
        }
        m.focus = id.into();
        true
    });
    if !valid { return; }
    if tv_nav::dock_focused() { tv_nav::leave_dock(l); }
    sync(l);
    if !click { return; }
    match id {
        "back" => { tv_nav::go_back(l); }
        "play" => mp.invoke_play(),
        "start" => mp.invoke_play_from_start(),
        "trailer" => mp.invoke_play_trailer(),
        "collection" => mp.invoke_open_collection(),
        "cast" | "extras" => {
            RT.with_borrow_mut(|m| {
                m.list = Some(0);
                m.first = 0;
            });
            sync(l);
        }
        "close" => dismiss(l),
        _ => {
            if let Some(i) = RT.with_borrow(|m| m.list.filter(|_| m.last == "extras"))
                && let Some(extra) = mp.get_extras().row_data(i)
            {
                mp.invoke_play_extra(extra.key);
            }
        }
    }
}

pub(super) fn key(l: &LaptopWindow, text: &str) -> Option<bool> {
    let (id, last, list) = RT.with_borrow(|m| (m.focus.clone(), m.last.clone(), m.list));
    if is_back(text) {
        list?;
        dismiss(l);
        return Some(true);
    }
    if is_ok(text) {
        point(l, &id, true);
        return Some(true);
    }
    let dir = decode_dir(text)?;
    let mp = l.global::<MoviePageState>();
    if let Some(i) = list {
        match dir {
            Dir::Down if id == "close" => point(l, &format!("row:{i}"), false),
            Dir::Down if i + 1 < count(&mp, &last) => point(l, &format!("row:{}", i+1), false),
            Dir::Down => return Some(Beam.open_menu(l)),
            Dir::Up if i > 0 && id != "close" => point(l, &format!("row:{}", i-1), false),
            Dir::Up => point(l, "close", false),
            Dir::Left => dismiss(l),
            Dir::Right => {}
        }
        return Some(true);
    }
    let buttons = actions(&mp);
    let index = buttons.iter().position(|&s| s == id);
    match dir {
        Dir::Down if id == "play" && !last.is_empty() => point(l, &last, false),
        Dir::Down => return Some(Beam.open_menu(l)),
        Dir::Up => point(l, "play", false),
        Dir::Left => point(l, index.and_then(|i| i.checked_sub(1)).map_or("back", |i| buttons[i]), false),
        Dir::Right if id == "back" => point(l, buttons.first().copied().unwrap_or("play"), false),
        Dir::Right => {
            if let Some(i) = index && let Some(next) = buttons.get(i + 1) { point(l, next, false); }
        }
    }
    Some(true)
}

pub(super) fn wheel(l: &LaptopWindow, delta: f32) -> bool {
    if tv_nav::dock_focused() || RT.with_borrow(|m| m.list.is_none()) { return false; }
    let next = RT.with_borrow_mut(|m| {
        if m.wheel * delta < 0. { m.wheel = 0.; }
        m.wheel += delta;
        if m.wheel.abs() < 40. { return None; }
        let down = m.wheel < 0.;
        m.wheel = 0.;
        let n = count(&l.global::<MoviePageState>(), &m.last);
        let i = m.list?;
        Some(if down { (i + 1).min(n.saturating_sub(1)) } else { i.saturating_sub(1) })
    });
    if let Some(i) = next { point(l, &format!("row:{i}"), false); }
    true
}
