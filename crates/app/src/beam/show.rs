//! Show playback follows the on-deck episode independently of the season being browsed.
use std::{cell::RefCell, time::Duration};

use slint::{Model, Timer, TimerMode};
use tvdash_core::{Command, models::{EpisodeInfo, ShowDetail}};

use super::*;
use crate::{BeamDetailRow, BeamEpisode, BeamSeason, ShowPageState, bridge::{self, title_pages::{self as data, Loaded}}, clock, format, nav::scroll};

const COLS: usize = 4;

#[derive(Default)]
struct Show {
    key: String,
    focus: String,
    season: usize,
    loaded: String,
    episode: usize,
    next: Option<usize>,
    first: usize,
    timer: Timer,
    wheel: f32,
}

thread_local! {
    static RT: RefCell<Show> = RefCell::default();
}

pub(super) fn leave() {
    RT.with_borrow_mut(|s| {
        if !s.focus.is_empty() { *s = Show::default(); }
    });
}

// Long runs use concentric arcs so all season numbers stay on screen.
fn slot(i: usize, n: usize) -> (f32, f32, f32, f32) {
    let bands = n.div_ceil(24);
    let per = n.div_ceil(bands);
    let band = i / per;
    let len = per.min(n - band * per);
    let step = (150. / len.saturating_sub(1).max(1) as f32).min(26.);
    let angle = (i % per) as f32 * step - (len - 1) as f32 * step / 2.;
    let radius = 338. + (band as f32 - (bands - 1) as f32 / 2.) * 52.;
    let spacing = 2. * radius * (step.to_radians() / 2.).sin();
    let diameter = if n <= 8 { 92. } else if n < 17 { (spacing - 10.).min(72.) } else { (spacing - 2.).min(40.) };
    let (x, y) = crate::ring_geom::clock_polar(960., 1080., radius, angle);
    (x, y, angle, diameter)
}

fn seasons(d: &ShowDetail) -> Vec<BeamSeason> {
    data::in_order(&d.seasons).into_iter().enumerate().map(|(i, sec)| {
        let (x, y, angle, diameter) = slot(i, d.seasons.len());
        BeamSeason {
            key: sec.rating_key.as_str().into(),
            label: if sec.index == 0 { "Sp".into() } else { sec.index.to_string().into() },
            watched: sec.leaf_count > 0 && sec.viewed_leaf_count >= sec.leaf_count,
            x, y, angle, diameter,
        }
    }).collect()
}

fn meta(d: &ShowDetail) -> String {
    let years = || d.seasons.iter().filter(|s| s.index > 0).filter_map(|s| s.year);
    let first = d.item.extra.year.or_else(|| years().min());
    let span = first.map(|y| match years().max() {
        Some(last) if last > y => format!("{y} – {last}"),
        _ => y.to_string(),
    });
    [span, d.item.extra.content_rating.clone(), d.item.extra.genres.first().cloned()]
        .into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

fn timing(ep: &EpisodeInfo) -> String {
    let Some(ms) = ep.duration_ms else { return String::new() };
    let left = ms.saturating_sub(ep.view_offset_ms.unwrap_or_default());
    let mut text = format!("{} left", format::length(left));
    if let Some(delta) = chrono::TimeDelta::try_milliseconds(left as i64)
        && let Some(end) = clock::now_local().checked_add_signed(delta)
    {
        text.push_str(&format!(" · ends {}", format::hm(end, clock::format().0)));
    }
    text
}

fn episode((ep, thumb): &(EpisodeInfo, Option<slint::Image>)) -> BeamEpisode {
    let off = ep.view_offset_ms.unwrap_or_default();
    let dur = ep.duration_ms.unwrap_or_default();
    let left = if off > 0 && dur > off { format!("{} left", format::length(dur - off)) }
        else if dur > 0 { format::length(dur) } else { String::new() };
    BeamEpisode {
        key: ep.rating_key.as_str().into(),
        title: format!("{}. {}", ep.index, ep.title).into(),
        length: left.into(),
        thumb: thumb.clone().unwrap_or_default(),
        watched: ep.view_count > 0 && off == 0,
        progress: if dur > 0 { (off as f32 / dur as f32).min(1.) } else { 0. },
    }
}

fn overlays(l: &LaptopWindow, show: &data::Show) {
    match l.global::<BeamState>().get_detail_panel().as_str() {
        "cast" => panel::sync(l, show.people.len(), |i| {
            let p = &show.people[i];
            Some(BeamDetailRow {
                title: p.name.as_str().into(), subtitle: p.role.as_str().into(), initials: p.initials.as_str().into(),
                image_data: p.photo.clone().unwrap_or_default(), tint: p.tint, ..Default::default()
            })
        }),
        "extras" => panel::sync(l, show.extras.len(), |i| {
            let (e, thumb) = &show.extras[i];
            let mut label = e.kind.label().to_string();
            if let Some(ms) = e.duration_ms { label.push_str(&format!(" · {}", format::length(ms))); }
            Some(BeamDetailRow {
                key: e.item.id.as_str().into(), title: e.item.title.as_str().into(), subtitle: label.into(),
                image_data: thumb.clone().unwrap_or_default(), ..Default::default()
            })
        }),
        _ => {}
    }
}

pub(super) fn sync(l: &LaptopWindow) {
    movie::set_parent(l);
    let state = l.global::<BeamState>();
    let Some(loaded) = data::show(l) else { return };
    let show = match loaded {
        Loaded::Ready(show) => show,
        other => {
            state.set_show_message(if matches!(other, Loaded::Loading) { crate::words::LOADING } else { "Could not load this show" }.into());
            state.set_focus_id(if tv_nav::dock_focused() { "".into() } else { "back".into() });
            return;
        }
    };
    state.set_show_message("".into());
    let d = &show.detail;
    state.set_show_meta(meta(d).into());
    let next = d.up_next_episode.as_ref();
    state.set_next_label(next.map(|e| format!("Season {} · Episode {}", e.season_index, e.index)).unwrap_or_default().into());
    state.set_next_time(next.map(timing).unwrap_or_default().into());
    let tabs = seasons(d);
    if !state.get_seasons().iter().eq(tabs.iter().cloned()) {
        state.set_seasons(ModelRc::new(VecModel::from(tabs.clone())));
    }
    let buttons: Vec<slint::SharedString> = [
        ("trailer", l.global::<ShowPageState>().get_has_trailer()),
        ("cast", !show.people.is_empty()),
        ("extras", !show.extras.is_empty()),
    ].into_iter().filter_map(|(id, on)| on.then(|| id.into())).collect();
    if !state.get_show_actions().iter().eq(buttons.iter().cloned()) {
        state.set_show_actions(ModelRc::new(VecModel::from(buttons.clone())));
    }
    let (eps, message) = match &show.episodes {
        Loaded::Loading => (&[][..], "Loading episodes…"),
        Loaded::Failed => (&[][..], "Could not load episodes"),
        Loaded::Ready(rows) => (rows.as_slice(), if rows.is_empty() { "No episodes" } else { "" }),
    };
    state.set_episode_message(message.into());
    RT.with_borrow_mut(|s| {
        if s.key != d.item.id {
            *s = Show { key: d.item.id.clone(), focus: "play".into(), ..Default::default() };
            bridge::send_command(Command::LoadShowPeople(d.item.id.clone()));
        }
        if !s.timer.running() {
            s.season = tabs.iter().position(|t| t.key == show.season.as_str()).unwrap_or(0);
        }
        s.next = next.and_then(|ep| eps.iter().position(|(e, _)| ep.rating_key == e.rating_key));
        if s.loaded != show.season {
            s.first = 0;
            s.episode = s.next.unwrap_or(0);
            if !eps.is_empty() {
                s.loaded.clone_from(&show.season);
                s.first = s.episode / COLS;
            }
        }
        s.episode = s.episode.min(eps.len().saturating_sub(1));
        s.first = scroll::keep_visible(s.first, s.episode / COLS, eps.len().div_ceil(COLS), 2);
        let first = s.first * COLS;
        let cards: Vec<_> = eps.iter().skip(first).take(8).map(episode).collect();
        if !state.get_episodes().iter().eq(cards.iter().cloned()) {
            state.set_episodes(ModelRc::new(VecModel::from(cards)));
        }
        state.set_episode_count(eps.len() as i32);
        state.set_episode_first(first as i32);
        state.set_episode_index((s.episode - first) as i32);
        state.set_season_index(s.season as i32);
        if s.focus == "grid" && eps.is_empty() && !matches!(show.episodes, Loaded::Loading) {
            s.focus = if tabs.is_empty() { "play" } else { "seasons" }.into();
        }
        if !matches!(s.focus.as_str(), "play" | "back" | "seasons" | "grid")
            && !buttons.iter().any(|a| a == s.focus.as_str()) { s.focus = "play".into(); }
        let id = if s.focus == "grid" {
            eps.get(s.episode).map(|(e, _)| format!("episode:{}", e.rating_key)).unwrap_or_else(|| "seasons".into())
        } else { s.focus.clone() };
        state.set_focus_id(if tv_nav::dock_focused() { "".into() } else { id.into() });
        tv_nav::set_focused_tile(l, s.episode);
    });
    overlays(l, &show);
}

fn load(l: &LaptopWindow, key: &str) {
    let sp = l.global::<ShowPageState>();
    if sp.get_selected_season() != key {
        RT.with_borrow_mut(|s| s.loaded.clear());
        sp.invoke_select_season(key.into());
    }
    sync(l);
}

fn season(l: &LaptopWindow, index: usize, now: bool) {
    let Some(tab) = l.global::<BeamState>().get_seasons().row_data(index) else { return };
    RT.with_borrow_mut(|s| {
        s.focus = "seasons".into();
        s.season = index;
        s.timer.stop();
        if !now {
            let key = tab.key.clone();
            let weak = l.as_weak();
            s.timer.start(TimerMode::SingleShot, Duration::from_millis(250), move || {
                if let Some(l) = weak.upgrade() && l.global::<TvUi>().get_screen() == "show"
                    && crate::dashboards::current(&l).info().ui == INFO.ui
                {
                    load(&l, &key);
                }
            });
        }
    });
    if now { load(l, &tab.key); } else { sync(l); }
}

pub(super) fn point(l: &LaptopWindow, id: &str, click: bool) {
    let state = l.global::<BeamState>();
    if !click && state.get_focus_id() == id { return; }
    if tv_nav::dock_focused() { tv_nav::leave_dock(l); }
    if let Some(key) = id.strip_prefix("season:") {
        if let Some(i) = state.get_seasons().iter().position(|s| s.key == key) {
            if !click && state.get_focus_id() == "seasons" && state.get_season_index() == i as i32 { return; }
            season(l, i, click);
        }
        return;
    }
    let sp = l.global::<ShowPageState>();
    if let Some(key) = id.strip_prefix("episode:") {
        let Some(i) = state.get_episodes().iter().position(|e| e.key == key) else { return };
        RT.with_borrow_mut(|s| {
            s.timer.stop();
            s.focus = "grid".into();
            s.episode = state.get_episode_first() as usize + i;
        });
        sync(l);
        if click {
            let resume = state.get_episodes().row_data(i).is_some_and(|e| e.progress > 0.);
            sp.invoke_play_episode(key.into(), resume);
        }
        return;
    }
    RT.with_borrow_mut(|s| { s.timer.stop(); s.focus = id.into(); });
    sync(l);
    if !click { return; }
    match id {
        "play" if sp.get_up_next_label().is_empty() => sp.invoke_play_first(),
        "play" => sp.invoke_play_episode(sp.get_up_next_key(), sp.get_can_resume()),
        "trailer" => sp.invoke_play_trailer(),
        "cast" | "extras" => panel::open(l, id),
        "back" => { tv_nav::go_back(l); }
        _ => {}
    }
}

fn grid(l: &LaptopWindow, i: usize) {
    RT.with_borrow_mut(|s| { s.focus = "grid".into(); s.episode = i; });
    sync(l);
}

pub(super) fn key(l: &LaptopWindow, text: &str) -> Option<bool> {
    if is_back(text) { return None; }
    let state = l.global::<BeamState>();
    let id = state.get_focus_id();
    if !state.get_show_message().is_empty() {
        if is_ok(text) { tv_nav::go_back(l); }
        return Some(true);
    }
    let n = state.get_episode_count() as usize;
    let seasons = state.get_seasons().row_count();
    let (i, tab) = RT.with_borrow(|s| (s.episode, s.season));
    let dir = decode_dir(text);
    if id == "seasons" {
        if is_ok(text) || dir == Some(Dir::Up) {
            season(l, tab, true);
            grid(l, RT.with_borrow(|s| s.episode));
        } else {
            match dir? {
                Dir::Left if tab > 0 => season(l, tab - 1, false),
                Dir::Right if tab + 1 < seasons => season(l, tab + 1, false),
                Dir::Down => return Some(Beam.open_menu(l)),
                _ => {}
            }
        }
        return Some(true);
    }
    if is_ok(text) { point(l, &id, true); return Some(true); }
    let fan = || {
        if seasons > 0 { point(l, "seasons", false); } else { Beam.open_menu(l); }
    };
    let dir = dir?;
    if id.starts_with("episode:") {
        match dir {
            Dir::Left if i % COLS == 0 => point(l, "play", false),
            Dir::Left => grid(l, i - 1),
            Dir::Right if i % COLS < COLS - 1 && i + 1 < n => grid(l, i + 1),
            Dir::Up if i >= COLS => grid(l, i - COLS),
            Dir::Down if (i / COLS + 1) * COLS < n => grid(l, (i + COLS).min(n - 1)),
            Dir::Down => fan(),
            _ => {}
        }
    } else {
        let buttons = state.get_show_actions();
        let index = buttons.iter().position(|a| a == id);
        match dir {
            Dir::Left => point(l, "back", false),
            Dir::Right if id == "back" => point(l, "play", false),
            Dir::Right if n > 0 => grid(l, RT.with_borrow(|s| s.next.unwrap_or(i))),
            Dir::Up => {
                let prev = index.and_then(|i| i.checked_sub(1)).and_then(|j| buttons.row_data(j));
                point(l, &prev.unwrap_or_else(|| "play".into()), false);
            }
            Dir::Down if id == "back" => return Some(Beam.open_menu(l)),
            Dir::Down => match buttons.row_data(index.map_or(0, |i| i+1)) {
                Some(next) => point(l, &next, false),
                None => fan(),
            },
            _ => {}
        }
    }
    Some(true)
}

pub(super) fn wheel(l: &LaptopWindow, delta: f32) -> bool {
    if tv_nav::dock_focused() { return false; }
    let step = RT.with_borrow_mut(|s| {
        if s.wheel * delta < 0. { s.wheel = 0.; }
        s.wheel += delta;
        if s.wheel.abs() < 40. { return None; }
        let down = s.wheel < 0.;
        s.wheel = 0.;
        Some((s.first, s.episode, down))
    });
    if let Some((top, i, down)) = step {
        let n = l.global::<BeamState>().get_episode_count() as usize;
        let (first, next) = scroll::wheel(top, if down { 1 } else { -1 }, n, COLS, 2, Some(i));
        if let Some(j) = next {
            RT.with_borrow_mut(|s| { s.first = first; s.timer.stop(); });
            grid(l, j);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn season_targets_fit_the_fan_without_overlap() {
        for n in 1..=60 {
            for i in 0..n {
                let (x, y, angle, d) = slot(i, n);
                assert!(angle.abs() <= 86. && y + d / 2. < 1080.);
                for j in 0..i {
                    let (a, b, _, size) = slot(j, n);
                    assert!((x-a).hypot(y-b) >= (d+size)/2., "{n} seasons, {i} and {j}");
                }
            }
        }
    }
}
