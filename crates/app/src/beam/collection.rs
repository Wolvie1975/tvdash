//! One collection. The beam moves through groups, the highlight stays within a page.
use std::{cell::RefCell, ops::Range};

use slint::Model;

use super::*;
use crate::{BeamFilm, BeamStep, Library, bridge::collection_pages as data, format};

#[derive(Default, PartialEq, Eq)]
enum Order {
    #[default]
    Release,
    Alpha,
    Original,
}

struct Group {
    label: String,
    span: Range<usize>,
}

fn groups(years: &[Option<u32>], order: &Order) -> Vec<Group> {
    let n = years.len();
    if n == 0 { return vec![]; }
    if n <= 6 { return vec![Group { label: n.to_string(), span: 0..n }]; }
    if *order != Order::Release {
        return (0..n).step_by(6).map(|i| {
            let end = (i + 6).min(n);
            Group { label: format!("{}–{end}", i + 1), span: i..end }
        }).collect();
    }
    // Known years are sorted, with undated movies last.
    let dense = years.windows(3).any(|w| w[0].is_some() && w[0] == w[2]);
    let mut result = Vec::new();
    let mut start = 0;
    for chunk in years.chunk_by(|a, b| {
        if dense { a == b } else { a.map(|y| y / 10) == b.map(|y| y / 10) }
    }) {
        let label = match chunk[0] {
            None => "Other".into(),
            Some(y) if dense => y.to_string(),
            Some(y) => format!("{:02}s", y % 100 / 10 * 10),
        };
        let end = start + chunk.len();
        result.push(Group { label, span: start..end });
        start = end;
    }
    result
}

#[derive(Default)]
struct Selection {
    order: Order,
    hide: bool,
    from_movie: bool,
    selected: Option<String>,
    control: &'static str,
    ids: Vec<String>,
    groups: Vec<Group>,
    group: usize,
    page: Range<usize>,
    wheel: f32,
}

thread_local! {
    static RT: RefCell<Selection> = RefCell::default();
}

pub(super) fn opened(movie: Option<String>) {
    RT.with_borrow_mut(|s| *s = Selection {
        from_movie: movie.is_some(), selected: movie, ..Default::default()
    });
}

fn count(n: usize) -> String {
    format!("{n} {}", if n == 1 { "movie" } else { "movies" })
}

impl Selection {
    fn publish(&mut self, l: &LaptopWindow, preview: Option<data::Preview>) {
        let state = l.global::<BeamState>();
        state.set_from_movie(self.from_movie);
        state.set_collection_order(match self.order {
            Order::Release => "release", Order::Alpha => "A–Z", Order::Original => "collection",
        }.into());
        state.set_hide_watched(self.hide);
        let Some(mut d) = preview else {
            let failed = data::failed(&tv_nav::collection_key());
            state.set_collection_title(if failed { "Collection unavailable" } else { crate::words::LOADING }.into());
            state.set_collection_meta("".into());
            state.set_film_title("".into());
            state.set_film_meta("".into());
            state.set_step_note("".into());
            state.set_focus_id(if tv_nav::dock_focused() { "".into() } else { "back".into() });
            state.set_steps(ModelRc::default());
            state.set_films(ModelRc::default());
            return;
        };
        state.set_collection_title(d.name.into());
        let years = || d.movies.iter().filter_map(|t| t.item.extra.year);
        let span = match (years().min(), years().max()) {
            (Some(a), Some(b)) if a != b => format!(" · {a} – {b}"),
            (Some(a), _) => format!(" · {a}"),
            _ => String::new(),
        };
        state.set_collection_meta(format!("{}{span} · {} watched", count(d.movies.len()), d.watched).into());
        let watched = |t: &crate::bridge::library_pages::Title| {
            t.item.resume_ms.is_none() && d.watched_keys.contains(&t.item.id)
        };
        if self.hide { d.movies.retain(|t| !watched(t)); }
        match self.order {
            Order::Release => d.movies.sort_by_key(|t| t.item.extra.year.unwrap_or(u32::MAX)),
            Order::Alpha => d.movies.sort_by_cached_key(|t| t.item.title.to_lowercase()),
            Order::Original => {}
        }
        self.ids = d.movies.iter().map(|t| t.item.id.clone()).collect();
        let years: Vec<_> = d.movies.iter().map(|t| t.item.extra.year).collect();
        self.groups = groups(&years, &self.order);
        let find = |id: &String| self.ids.iter().position(|k| k == id);
        let index = self.selected.as_ref().and_then(find).or_else(|| d.next.as_ref().and_then(find)).unwrap_or(0);
        self.group = self.groups.iter().position(|g| g.span.contains(&index)).unwrap_or(0);
        let mut steps = Vec::new();
        let mut films = Vec::new();
        if let Some(group) = self.groups.get(self.group) {
            let start = index - (index - group.span.start) % 6;
            self.page = start..(start + 6).min(group.span.end);
            for (i, g) in self.groups.iter().enumerate().filter(|(i, _)| i.abs_diff(self.group) <= 3) {
                let size = (360.0 / g.label.chars().count() as f32).min(84.0);
                steps.push(BeamStep { label: g.label.as_str().into(), offset: i as i32 - self.group as i32, size });
            }
            let n = group.span.len();
            let note = if n > 6 {
                let arrow = if self.page.end < group.span.end { " ▾" } else { "" };
                format!("{}–{} of {n}{arrow}", start - group.span.start + 1, self.page.end - group.span.start)
            } else if self.ids.len() <= 6 {
                if n == 1 { "movie".into() } else { "movies".into() }
            } else { count(n) };
            state.set_step_note(note.into());
            for t in &d.movies[self.page.clone()] {
                films.push(BeamFilm { card: library::poster(t), watched: watched(t) });
            }
            let item = &d.movies[index].item;
            self.selected = Some(item.id.clone());
            state.set_film_title(item.title.as_str().into());
            let mut parts = Vec::new();
            if let Some(y) = item.extra.year { parts.push(y.to_string()); }
            parts.extend(item.duration_ms.filter(|ms| *ms > 0).map(format::length));
            parts.extend(item.extra.content_rating.clone().filter(|s| !s.is_empty()));
            if d.next.as_ref() == Some(&item.id) { parts.push("next to watch".into()); }
            state.set_film_meta(parts.join(" · ").into());
        } else {
            self.page = 0..0;
            self.control = "hide";
            state.set_step_note("".into());
            state.set_film_title(if self.hide { "No unwatched movies" } else { "No movies" }.into());
            state.set_film_meta("".into());
        }
        if !state.get_steps().iter().eq(steps.iter().cloned()) {
            state.set_steps(ModelRc::new(VecModel::from(steps)));
        }
        if !state.get_films().iter().eq(films.iter().cloned()) {
            state.set_films(ModelRc::new(VecModel::from(films)));
        }
        state.set_film_index((index - self.page.start) as i32);
        state.set_focus_id(if tv_nav::dock_focused() { "".into() } else if self.control.is_empty() {
            format!("film:{}", index - self.page.start).into()
        } else { self.control.into() });
        tv_nav::set_focused_tile(l, index);
    }

    fn advance(&mut self, down: bool, remote: bool) {
        if self.ids.is_empty() { return; }
        if remote && !self.control.is_empty() {
            if down { self.control = ""; }
            return;
        }
        let target = if down {
            self.page.end
        } else if self.page.start == 0 {
            if remote { self.control = "order"; }
            return;
        } else {
            let prev = self.page.start - 1;
            let origin = self.groups.iter().find(|g| g.span.contains(&prev)).unwrap().span.start;
            prev - (prev - origin) % 6
        };
        if let Some(id) = self.ids.get(target) {
            self.control = "";
            self.selected = Some(id.clone());
        }
    }
}

pub(super) fn sync(l: &LaptopWindow) {
    let preview = data::preview(&tv_nav::collection_key());
    RT.with_borrow_mut(|s| s.publish(l, preview));
}

pub(super) fn point(l: &LaptopWindow, id: &str, click: bool) {
    if !click && (id.starts_with("step:") || l.global::<BeamState>().get_focus_id() == id) { return; }
    if id == "back" {
        if click { tv_nav::go_back(l); }
        return;
    }
    if tv_nav::dock_focused() { tv_nav::leave_dock(l); }
    let movie = RT.with_borrow_mut(|s| {
        match id {
            "order" => {
                s.control = "order";
                if click {
                    s.order = match s.order {
                        Order::Release => Order::Alpha, Order::Alpha => Order::Original, Order::Original => Order::Release,
                    };
                }
            }
            "hide" => {
                s.control = "hide";
                if click { s.hide = !s.hide; }
            }
            _ => {
                let (kind, number) = id.split_once(':')?;
                let i = number.parse::<i32>().ok()?;
                let index = match kind {
                    "step" => s.groups.get(s.group.checked_add_signed(i as isize)?)?.span.start,
                    "film" => s.page.clone().nth(usize::try_from(i).ok()?)?,
                    _ => return None,
                };
                s.control = "";
                s.selected = s.ids.get(index).cloned();
                if click && kind == "film" { return s.selected.clone(); }
            }
        }
        None
    });
    sync(l);
    if let Some(key) = movie { l.global::<Library>().invoke_open_movie(key.into()); }
}

pub(super) fn key(l: &LaptopWindow, text: &str) -> Option<bool> {
    if is_back(text) { return None; }
    if is_ok(text) {
        point(l, &l.global::<BeamState>().get_focus_id(), true);
        return Some(true);
    }
    let dir = decode_dir(text)?;
    if matches!(dir, Dir::Down) && RT.with_borrow(|s| {
        s.page.end == s.ids.len() && (s.control.is_empty() || (s.ids.is_empty() && s.control == "hide"))
    }) {
        return Some(Beam.open_menu(l));
    }
    RT.with_borrow_mut(|s| match dir {
        Dir::Up if s.control == "hide" => s.control = "order",
        Dir::Down if s.control == "order" => s.control = "hide",
        Dir::Up | Dir::Down => s.advance(matches!(dir, Dir::Down), true),
        Dir::Left | Dir::Right if !s.control.is_empty() => {
            s.control = if matches!(dir, Dir::Left) { "order" } else { "hide" };
        }
        Dir::Left | Dir::Right => {
            if let Some(i) = s.page.clone().find(|&i| s.ids.get(i) == s.selected.as_ref()) {
                let next = if matches!(dir, Dir::Left) { i.saturating_sub(1) } else { i + 1 };
                if s.page.contains(&next) { s.selected = Some(s.ids[next].clone()); }
            }
        }
    });
    sync(l);
    Some(true)
}

pub(super) fn wheel(l: &LaptopWindow, delta: f32) -> bool {
    if tv_nav::dock_focused() { return false; }
    let moved = RT.with_borrow_mut(|s| {
        if s.wheel * delta < 0. { s.wheel = 0.; }
        s.wheel += delta;
        if s.wheel.abs() < 40. { return false; }
        s.wheel = 0.;
        s.advance(delta < 0., false);
        true
    });
    if moved { sync(l); }
    true
}
