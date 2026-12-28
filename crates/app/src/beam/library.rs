//! Library landing. Move the outline immediately, then project the title after a short rest.
use std::{cell::RefCell, time::Duration};

use slint::{Model, Timer, TimerMode};
use tvdash_core::{Command, models::{MediaKind, SourceKind}};

use super::*;
use crate::bridge::library_pages::{self as data, Title};
use crate::nav::{Target, page::{Landing, PageFocus}, scroll};
use crate::{BeamPoster, BeamTitle, Library, LibraryLanding, clock, format};

#[derive(Default)]
struct LandingState {
    page: PageFocus<Tab>,
    tv: bool,
    shelf: usize,
    titles: Vec<Title>,
    selected: String,
    projected: String,
    art_key: String,
    timer: Timer,
    asked: Vec<String>,
    wheel: f32,
}

thread_local! {
    static RT: RefCell<LandingState> = RefCell::default();
}

pub(super) fn leave() {
    RT.with_borrow_mut(|rt| {
        rt.page.leave();
        rt.timer.stop();
        rt.wheel = 0.;
    });
}

pub(super) fn poster(t: &Title) -> BeamPoster {
    let about = t.show.as_ref().unwrap_or(&t.item);
    let progress = match (about.extra.viewed_leaf_count, about.extra.leaf_count) {
        (Some(seen), Some(total)) if total > 0 => seen.min(total) as f32 / total as f32,
        _ => t.item.progress().unwrap_or_default(),
    };
    BeamPoster {
        key: t.item.id.as_str().into(),
        title: about.title.as_str().into(),
        year: about.extra.year.map(|y| y.to_string()).unwrap_or_default().into(),
        poster: t.poster.clone().unwrap_or_default(),
        has_poster: t.poster.is_some(),
        progress,
    }
}

fn feature(l: &LaptopWindow, t: &Title, ask: bool) -> BeamTitle {
    let item = &t.item;
    let about = t.show.as_ref().unwrap_or(item);
    let mut parts = Vec::new();
    parts.extend(about.extra.year.map(|year| year.to_string()));
    parts.extend(item.episode_label.clone());
    let duration = item.duration_ms.filter(|ms| *ms > 0);
    parts.extend(duration.map(format::length));
    parts.extend(about.extra.content_rating.clone());
    let resume = item.resume_ms.unwrap_or_default();
    if let Some(ms) = duration {
        let left = ms.saturating_sub(resume);
        if resume > 0 {
            parts.push(format!("{} left", format::length(left)));
        }
        if let Some(delta) = chrono::TimeDelta::try_milliseconds(left as i64)
            && let Some(end) = clock::now_local().checked_add_signed(delta)
        {
            parts.push(format!("ends {}", format::hm(end, clock::format().0)));
        }
    }
    let art = data::art(l, about, &[], ask).flatten().or_else(|| {
        t.show.as_ref()?;
        data::art(l, item, &[], false).flatten()
    });
    BeamTitle {
        title: about.title.as_str().into(),
        subtitle: parts.join(" · ").into(),
        resume: resume > 0,
        page: if item.source != SourceKind::Plex { "" } else if item.kind == MediaKind::Movie { "movie" } else { "show" }.into(),
        has_art: art.is_some(),
        art: art.unwrap_or_default(),
    }
}

fn targets(s: &data::Shelves) -> Vec<Target> {
    let mut list = Vec::new();
    let mut add = |id: String, x, y, w, h| list.push(Target { id, rect: Rect { x, y, w, h } });
    if !s.titles.is_empty() {
        add("play".into(), 140., 626., 176., 68.);
        if s.titles.iter().any(|t| t.item.source == SourceKind::Plex) {
            add("details".into(), 338., 626., 146., 68.);
        }
    }
    add("movies".into(), 126., 96., 152., 48.);
    add("tv".into(), 296., 96., 152., 48.);
    for i in 0..4 {
        if i == 3 || s.counts[i] > 0 {
            add(format!("shelf:{i}"), 104., 790. + i as f32 * 48., 328., 48.);
        }
    }
    for (i, t) in s.titles.iter().enumerate() {
        add(format!("poster:{}", t.item.id), 1330. + (i % 3) as f32 * 176., 60. + (i / 3) as f32 * 272., 148., 222.);
    }
    list
}

pub(super) fn sync(l: &LaptopWindow) {
    let Some(s) = data::shelves(l) else { return };
    let state = l.global::<BeamState>();
    let from = tv_nav::focused_tile();
    let n = s.titles.len();
    let (pos, id) = RT.with_borrow_mut(|rt| {
        let entered = rt.page.enter("library", Tab::Library, from);
        let other = (rt.tv, rt.shelf) != (s.tv, s.shelf);
        let i = s.titles.iter().position(|t| t.item.id == rt.selected).filter(|_| !other)
            .unwrap_or(s.cell.min(n.saturating_sub(1)));
        let tab = if s.tv { "tv" } else { "movies" };
        let pos = rt.page.land(Tab::Library, targets(&s), Landing {
            from, entered, start: if n > 0 { "play" } else { tab }, want: None, gone: [Some("play"), Some(tab)],
        }, |_| false);
        let id = rt.page.focus.focused_id().unwrap_or_default().to_owned();
        let i = id.strip_prefix("poster:").and_then(|k| s.titles.iter().position(|t| t.item.id == k)).unwrap_or(i);
        (rt.tv, rt.shelf, rt.titles) = (s.tv, s.shelf, s.titles);
        rt.selected = rt.titles.get(i).map(|t| t.item.id.clone()).unwrap_or_default();
        let top = scroll::keep_visible(state.get_poster_top() as usize, i / 3, n.div_ceil(3), 3);
        state.set_poster_top(top as i32);
        state.set_poster_index(i as i32);
        state.set_shelf(s.shelf as i32);
        state.set_total(s.total.into());
        let enabled = s.counts.map(|count| count > 0);
        if !state.get_available().iter().eq(enabled) {
            state.set_available(ModelRc::new(VecModel::from(enabled.to_vec())));
        }
        let cards = state.get_posters();
        if cards.row_count() != n {
            state.set_posters(ModelRc::new(VecModel::from(rt.titles.iter().map(poster).collect::<Vec<_>>())));
        } else {
            for (j, card) in rt.titles.iter().map(poster).enumerate() {
                if cards.row_data(j).as_ref() != Some(&card) {
                    cards.set_row_data(j, card);
                }
            }
        }
        let missing: Vec<_> = rt.titles[top * 3..n.min(top * 3 + 12)].iter().filter(|t| t.poster.is_none()).collect();
        let ids: Vec<_> = missing.iter().map(|t| t.item.id.clone()).collect();
        let request: Vec<_> = missing.into_iter().filter(|t| entered || !rt.asked.contains(&t.item.id))
            .map(|t| t.item.clone()).collect();
        rt.asked = ids;
        if !request.is_empty() {
            data::send(Command::FetchPosters(request));
        }
        if other || entered || !id.starts_with("poster:") {
            rt.timer.stop();
        }
        if !rt.timer.running() || !rt.titles.iter().any(|t| t.item.id == rt.projected) {
            rt.projected = rt.selected.clone();
            // Show metadata can arrive after the episode has already been projected.
            let title = rt.titles.get(i);
            let art_key = title.map(|t| t.show.as_ref().unwrap_or(&t.item).id.clone()).unwrap_or_default();
            let ask = entered || other || rt.art_key != art_key;
            rt.art_key = art_key;
            state.set_feature(title.map(|t| feature(l, t, ask)).unwrap_or_default());
        }
        (pos, id)
    });
    tv_nav::set_focused_tile(l, pos);
    state.set_focus_id(if tv_nav::dock_focused() { "".into() } else { id.into() });
}

pub(super) fn point(l: &LaptopWindow, id: &str, click: bool) {
    if !click && l.global::<BeamState>().get_focus_id() == id { return; }
    let Some(pos) = RT.with_borrow_mut(|rt| {
        let pos = rt.page.focus.position(id)?;
        rt.page.used();
        if let Some(key) = id.strip_prefix("poster:") {
            let i = rt.titles.iter().position(|t| t.item.id == key)?;
            data::remember_cell(l, rt.shelf, i);
            let weak = l.as_weak();
            rt.timer.start(TimerMode::SingleShot, Duration::from_millis(250), move || {
                if let Some(l) = weak.upgrade()
                    && crate::dashboards::current(&l).info().ui == INFO.ui
                    && l.global::<TvUi>().get_screen() == "library"
                {
                    sync(&l);
                }
            });
        }
        Some(pos)
    }) else { return };
    if let Some(i) = id.strip_prefix("shelf:").and_then(|s| s.parse::<usize>().ok())
        && i < 3 && RT.with_borrow(|rt| rt.shelf != i)
    {
        l.global::<LibraryLanding>().invoke_rail_selected(i as i32);
    }
    tv_nav::hover_tile(l, pos);
    if !click { return; }
    let lib = l.global::<Library>();
    if matches!(id, "movies" | "tv") {
        if lib.get_media_tab() != id {
            lib.invoke_set_media_tab(id.into());
            tv_nav::sync(l);
        }
        return;
    }
    if id.starts_with("shelf:") {
        if id == "shelf:3" { super::browse::open(l); } else { point(l, "play", false); }
        return;
    }
    let Some(t) = RT.with_borrow(|rt| rt.titles.iter().find(|t| t.item.id == rt.selected).cloned()) else { return };
    if t.item.source != SourceKind::Plex {
        data::send(Command::Play(t.item));
    } else if id == "play" {
        lib.invoke_play_key(t.item.id.into(), true);
    } else if t.item.kind == MediaKind::Movie {
        // A quick OK may beat the delayed preview. Never expand the previous title.
        let state = l.global::<BeamState>();
        state.set_movie_expand(RT.with_borrow(|rt| rt.projected == t.item.id));
        lib.invoke_open_movie(t.item.id.into());
    } else {
        lib.invoke_open_show(t.item.id.into());
    }
}

pub(super) fn key(l: &LaptopWindow, text: &str) -> Option<bool> {
    let state = l.global::<BeamState>();
    let focus = state.get_focus_id();
    let id = focus.as_str();
    if is_back(text) { return Some(Beam.open_menu(l)); }
    if is_ok(text) {
        point(l, id, true);
        return Some(true);
    }
    let dir = decode_dir(text)?;
    let cards = state.get_posters();
    let n = cards.row_count();
    let i = state.get_poster_index() as usize;
    let tab = if l.global::<Library>().get_media_tab() == "tv" { "tv" } else { "movies" };
    let grid = |j| cards.row_data(j).map(|card| format!("poster:{}", card.key));
    let shelf = |j| Some(format!("shelf:{j}"));
    let next = if id.starts_with("poster:") {
        match dir {
            Dir::Left if i % 3 == 0 => Some("play".into()),
            Dir::Left => grid(i - 1),
            Dir::Right if i % 3 < 2 => grid(i + 1),
            Dir::Up if i >= 3 => grid(i - 3),
            Dir::Up => Some(tab.into()),
            Dir::Down if (i / 3 + 1) * 3 < n => grid((i + 3).min(n - 1)),
            Dir::Down => return Some(Beam.open_menu(l)),
            _ => None,
        }
    } else if let Some(j) = id.strip_prefix("shelf:").and_then(|s| s.parse::<usize>().ok()) {
        let enabled = |k: &usize| *k == 3 || state.get_available().row_data(*k).unwrap_or(false);
        match dir {
            Dir::Up => (0..j).rev().find(enabled).and_then(shelf).or_else(|| Some(if n == 0 { tab } else { "play" }.into())),
            Dir::Down if j == 3 => return Some(Beam.open_menu(l)),
            Dir::Down => (j+1..4).find(enabled).and_then(shelf),
            Dir::Right => grid(i),
            _ => None,
        }
    } else {
        match (id, dir) {
            ("movies", Dir::Right) => Some("tv".into()),
            ("tv", Dir::Left) => Some("movies".into()),
            ("tv", Dir::Right) => grid(i),
            ("movies" | "tv", Dir::Down) if n > 0 => Some("play".into()),
            ("movies" | "tv", Dir::Down) => shelf(3),
            ("play" | "details", Dir::Up) => Some(tab.into()),
            ("play" | "details", Dir::Down) => shelf(state.get_shelf() as usize),
            ("play", Dir::Right) if !state.get_feature().page.is_empty() => Some("details".into()),
            ("details", Dir::Left) => Some("play".into()),
            ("play" | "details", Dir::Right) => grid(i),
            _ => None,
        }
    };
    if let Some(id) = next { point(l, &id, false); }
    Some(true)
}

pub(super) fn wheel(l: &LaptopWindow, delta: f32) -> bool {
    if tv_nav::dock_focused() { return false; }
    let state = l.global::<BeamState>();
    let next = RT.with_borrow_mut(|rt| {
        if rt.wheel * delta < 0. { rt.wheel = 0.; }
        rt.wheel += delta;
        if rt.wheel.abs() < 40. { return None; }
        let step = if rt.wheel > 0. { -1 } else { 1 };
        rt.wheel = 0.;
        let (top, i) = scroll::wheel(state.get_poster_top() as usize, step, rt.titles.len(), 3, 3, Some(state.get_poster_index() as usize));
        state.set_poster_top(top as i32);
        i.map(|i| format!("poster:{}", rt.titles[i].item.id))
    });
    if let Some(id) = next { point(l, &id, false); }
    true
}
