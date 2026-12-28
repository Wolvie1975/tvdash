//! Movie actions are keyed by name so a late trailer or collection cannot move focus.
use std::cell::RefCell;

use slint::Model;

use super::*;
use crate::{BeamDetailRow, MoviePageState, words};

#[derive(Default)]
struct Movie {
    key: String,
    focus: String,
    last: String,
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
        return Some(BeamDetailRow { key: extra.key, title: extra.title, subtitle, image_data: extra.thumb, ..Default::default() });
    }
    let cast = mp.get_cast();
    let person = if index < cast.row_count() {
        cast.row_data(index)?
    } else {
        mp.get_crew().row_data(index - cast.row_count())?
    };
    Some(BeamDetailRow {
        title: person.name, subtitle: person.role, image_data: person.photo,
        initials: person.initials, tint: person.tint, ..Default::default()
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
    set_parent(l);
    RT.with_borrow_mut(|m| {
        if m.key != mp.get_rating_key().as_str() {
            *m = Movie { key: mp.get_rating_key().to_string(), focus: "play".into(), ..Default::default() };
        }
        if !available.contains(&m.last.as_str()) {
            m.last = available.get(available.len().saturating_sub(1) / 2).copied().unwrap_or_default().into();
        }
        if m.focus != "back" && !available.contains(&m.focus.as_str()) { m.focus = "play".into(); }
        let index = available.iter().position(|&s| s == m.last).unwrap_or_default();
        state.set_movie_index(index as i32);
        state.set_focus_id(if tv_nav::dock_focused() { "".into() } else { m.focus.as_str().into() });
        tv_nav::set_focused_tile(l, if m.focus == "play" { 0 } else { index + 1 });
    });
    let kind = state.get_detail_panel();
    panel::sync(l, count(&mp, &kind), |i| row(&mp, &kind, i));
}

pub(super) fn set_parent(l: &LaptopWindow) {
    let state = l.global::<BeamState>();
    let tab = Tab::from_index(l.global::<TvUi>().get_active_tab() as usize);
    state.set_movie_parent(if browse::active(l) { words::BROWSE_ALL } else {
        match tab {
            Some(Tab::Home) => words::HOME,
            Some(Tab::Collections) => words::COLLECTIONS,
            _ => words::LIBRARY,
        }
    }.into());
}

pub(super) fn point(l: &LaptopWindow, id: &str, click: bool) {
    if !click && l.global::<BeamState>().get_focus_id() == id { return; }
    let mp = l.global::<MoviePageState>();
    let available = actions(&mp);
    let valid = RT.with_borrow_mut(|m| {
        if available.contains(&id) {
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
        "cast" | "extras" => panel::open(l, id),
        _ => {}
    }
}

pub(super) fn key(l: &LaptopWindow, text: &str) -> Option<bool> {
    if is_back(text) { return None; }
    let (id, last) = RT.with_borrow(|m| (m.focus.clone(), m.last.clone()));
    if is_ok(text) {
        point(l, &id, true);
        return Some(true);
    }
    let dir = decode_dir(text)?;
    let mp = l.global::<MoviePageState>();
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
