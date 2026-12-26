//! Float Collections (docs/float-dock/float-dock-build-spec.md §7.1): all collections A–Z as posters,
//! and a panel with the movies of the one in focus.
//!
//! Targets, in this order: `col:<key>`, `cs:play`, `cs:open`, and the panel's `movie:<id>`.

use std::cell::RefCell;
use std::time::Duration;

use slint::{ComponentHandle, Model, Timer, TimerMode};

use super::nav::{self, Go, Group};
use super::{Target, titles};
use crate::bridge::float_collections as data;
use crate::bridge::float_detail::Loaded;
use crate::bridge::float_library::Title;
use crate::focus::{Dir, Rect};
use crate::tv_nav::{decode_dir, is_back};
use crate::{CollectionCardData, FloatButtonItem, FloatPosterItem, FloatRowItem, FloatState, LaptopWindow, Library, TvUi};
use crate::words;

const COLS: usize = 5;
const ROWS: usize = 2;
const TOP: f32 = 138.0;
const PITCH_Y: f32 = 336.0;
const LIST_Y: f32 = 256.0;
const LIST_PITCH: f32 = 102.0;
const LIST_ROWS: usize = 5;
/// Rest on a collection before it loads.
const LOAD_AFTER: Duration = Duration::from_millis(250);

#[derive(Default)]
struct Colls {
    cards: Vec<CollectionCardData>,
    /// The poster last focused.
    sel: String,
    step: usize,
    /// The collection in the panel: the last one that's loaded, so nothing blinks in between.
    panel: String,
    ready: bool,
    movies: Vec<Title>,
    next: usize,
    row: usize,
    list_step: usize,
    /// The collection last asked for on this visit.
    asked: String,
    timer: Timer,
}

thread_local! {
    static C: RefCell<Colls> = RefCell::new(Colls::default());
}

/// "The Hunger Games" is under H.
fn sort_key(title: &str) -> String {
    let t = title.trim().to_lowercase();
    ["the ", "a ", "an "].iter().find_map(|a| t.strip_prefix(a)).map(str::to_string).unwrap_or(t)
}

/// Release order; movies without a year go last.
pub(super) fn by_release(movies: &mut [Title]) {
    movies.sort_by_key(|t| t.item.extra.year.unwrap_or(u32::MAX));
}

pub(super) fn by_title(movies: &mut [Title]) {
    movies.sort_by_cached_key(|t| sort_key(&t.item.title));
}

/// The movie to play next: one stopped halfway, else the first not watched. `None`: all watched.
pub(super) fn up_next(movies: &[Title]) -> Option<usize> {
    movies.iter().position(|t| titles::started(&t.item)).or_else(|| movies.iter().position(|t| !titles::watched(t)))
}

pub(super) fn count(n: usize) -> String {
    format!("{n} {}", if n == 1 { "movie" } else { "movies" })
}

/// "5 movies · 1979–2024 · 2 watched"
fn line(movies: &[Title]) -> String {
    let years = || movies.iter().filter_map(|t| t.item.extra.year);
    let span = match (years().min(), years().max()) {
        (Some(a), Some(b)) if a != b => format!(" · {a}–{b}"),
        (Some(a), _) => format!(" · {a}"),
        _ => String::new(),
    };
    format!("{}{span} · {} watched", count(movies.len()), movies.iter().filter(|t| titles::watched(t)).count())
}

fn poster_rect(i: usize) -> Rect {
    let (col, row) = ((i % COLS) as f32, (i / COLS) as f32);
    Rect { x: 110.0 + col * 222.0, y: TOP + row * PITCH_Y, w: 200.0, h: 300.0 }
}

impl Colls {
    fn sel_index(&self) -> usize {
        self.cards.iter().position(|c| c.rating_key == self.sel.as_str()).unwrap_or(0)
    }

    fn last_step(&self) -> usize {
        self.cards.len().div_ceil(COLS).saturating_sub(ROWS)
    }

    fn last_list_step(&self) -> usize {
        self.movies.len().saturating_sub(LIST_ROWS)
    }

    fn buttons(&self) -> Vec<(&'static str, &'static str)> {
        let mut b = Vec::new();
        if self.panel.is_empty() {
            return b;
        }
        if !self.movies.is_empty() {
            b.push(("cs:play", if up_next(&self.movies).is_some() { words::PLAY_NEXT } else { "Play again" }));
        }
        b.push(("cs:open", "Open collection"));
        b
    }

    fn targets(&self) -> Vec<Target> {
        let mut t: Vec<Target> = self
            .cards
            .iter()
            .enumerate()
            .map(|(i, c)| Target { id: format!("col:{}", c.rating_key), rect: poster_rect(i) })
            .collect();
        let pills = self.buttons().into_iter().map(|(id, l)| (id.to_string(), nav::pill_w(l, 20.0, 26.0))).collect();
        t.extend(nav::pills(pills, 1278.0, 176.0, 60.0, 10.0));
        t.extend(self.movies.iter().enumerate().map(|(i, m)| Target {
            id: format!("movie:{}", titles::key(m)),
            rect: Rect { x: 1278.0, y: LIST_Y + i as f32 * LIST_PITCH, w: 504.0, h: 92.0 },
        }));
        t
    }

    fn go(&self, i: usize, dir: Dir) -> Go {
        let btn = self.cards.len();
        let list = btn + self.buttons().len();
        let end = list + self.movies.len();
        let back = if btn > 0 { Go::To(self.sel_index()) } else { Go::End };
        if i < btn {
            return match nav::go(&[Group { first: 0, len: btn, cols: COLS, entry: 0 }], i, dir) {
                Go::End if dir == Dir::Right && list > btn => Go::To(btn),
                go => go,
            };
        }
        if i < list {
            return match dir {
                Dir::Left if i > btn => Go::To(i - 1),
                Dir::Left => back,
                Dir::Right if i + 1 < list => Go::To(i + 1),
                Dir::Down if end > list => Go::To(list + self.row.min(self.movies.len() - 1)),
                Dir::Down => Go::Below,
                Dir::Right | Dir::Up => Go::End,
            };
        }
        match dir {
            Dir::Up if i > list => Go::To(i - 1),
            Dir::Up => Go::To(btn),
            Dir::Down if i + 1 < end => Go::To(i + 1),
            Dir::Down => Go::Below,
            Dir::Left => back,
            Dir::Right => Go::End,
        }
    }

    /// Bring target `i` on screen.
    fn show(&mut self, i: usize) {
        let list = self.cards.len() + self.buttons().len();
        if i < self.cards.len() {
            self.step = nav::step_for(self.step, i / COLS, ROWS);
        } else if i >= list {
            self.list_step = nav::step_for(self.list_step, i - list, LIST_ROWS);
        }
    }

    /// Put `key` in the panel, its list on the next movie.
    fn set_panel(&mut self, key: &str, movies: Option<Vec<Title>>) {
        let new = self.panel != key || !self.ready;
        self.panel = key.into();
        self.ready = movies.is_some();
        self.movies = movies.unwrap_or_default();
        self.next = up_next(&self.movies).unwrap_or(0);
        if new {
            self.row = self.next;
            self.list_step = self.next.saturating_sub(1).min(self.last_list_step());
        }
    }
}

pub(super) fn page_targets() -> Vec<Target> {
    C.with_borrow(Colls::targets)
}

/// The page is on screen again: what's watched may have changed.
pub(super) fn entered() {
    C.with_borrow_mut(|c| c.asked.clear());
}

pub(super) fn sync(laptop: &LaptopWindow) {
    let mut cards: Vec<CollectionCardData> = laptop.global::<Library>().get_collections().iter().collect();
    cards.sort_by_cached_key(|c| sort_key(&c.title));
    let first = C.with_borrow_mut(|c| {
        if !cards.iter().any(|x| x.rating_key == c.sel.as_str()) {
            c.sel = cards.first().map(|x| x.rating_key.to_string()).unwrap_or_default();
        }
        c.cards = cards;
        c.asked.is_empty() && !c.sel.is_empty()
    });
    if first {
        load(laptop);
    }
    fill(laptop);
}

/// Ask for the selected collection now.
fn load(laptop: &LaptopWindow) {
    let key = C.with_borrow_mut(|c| {
        c.timer.stop();
        c.asked.clone_from(&c.sel);
        c.sel.clone()
    });
    laptop.global::<Library>().invoke_preview_collection(key.into());
}

/// Show the selected collection in the panel as soon as it's there.
fn fill(laptop: &LaptopWindow) {
    let fs = laptop.global::<FloatState>();
    let sel = C.with_borrow(|c| c.sel.clone());
    let Some(loaded) = data::movies(&sel) else { return };
    C.with_borrow_mut(|c| {
        match loaded {
            Loaded::Ready((_, mut movies)) => {
                by_release(&mut movies);
                c.set_panel(&sel, Some(movies));
            }
            // Nothing to keep on screen instead.
            _ if c.panel.is_empty() => c.set_panel(&sel, None),
            _ => {}
        }
        let posters = c
            .cards
            .iter()
            .enumerate()
            .map(|(i, card)| {
                let r = poster_rect(i);
                FloatPosterItem {
                    key: card.rating_key.clone(),
                    title: card.title.clone(),
                    note: count(card.child_count.max(0) as usize).into(),
                    has_poster: card.has_poster,
                    poster: card.poster.clone(),
                    progress: card.progress,
                    watched: false,
                    x: r.x,
                    y: r.y,
                    h: r.h,
                }
            })
            .collect();
        titles::update(fs.get_col_posters(), posters, |m| fs.set_col_posters(m));
        fs.set_col_heading(words::COLLECTIONS.into());
        fs.set_col_note(if c.cards.is_empty() { String::new() } else { format!("{} · A–Z", c.cards.len()) }.into());
        fs.set_col_empty(if c.cards.is_empty() { "Loading collections…" } else { "" }.into());

        let card = c.cards.iter().find(|x| x.rating_key == c.panel.as_str());
        fs.set_col_panel(card.is_some());
        fs.set_col_title(card.map(|x| x.title.clone()).unwrap_or_default());
        fs.set_col_line(match card {
            Some(_) if c.ready => line(&c.movies).into(),
            Some(x) => count(x.child_count.max(0) as usize).into(),
            None => "".into(),
        });
        let buttons = c.buttons().into_iter().map(|(id, l)| FloatButtonItem { id: id.into(), label: l.into() });
        titles::update(fs.get_col_buttons(), buttons.collect(), |m| fs.set_col_buttons(m));
        let next = up_next(&c.movies);
        let rows = c.movies.iter().enumerate().map(|(i, t)| {
            let year = titles::year(t);
            let tag = (next == Some(i)).then(|| words::UP_NEXT.to_string());
            FloatRowItem {
                id: titles::key(t).into(),
                title: t.item.title.as_str().into(),
                note: [year, tag].into_iter().flatten().collect::<Vec<_>>().join(" · ").into(),
                has_art: t.poster.is_some(),
                art: t.poster.clone().unwrap_or_default(),
                progress: titles::bar(t),
                watched: titles::watched(t),
                next: next == Some(i),
                ..Default::default()
            }
        });
        titles::update(fs.get_col_rows(), rows.collect(), |m| fs.set_col_rows(m));
        // The art of the movie that's next.
        titles::follow_art(laptop, c.movies.get(c.next..=c.next).unwrap_or_default(), 0);
    });
    publish_scroll(laptop);
}

fn publish_scroll(laptop: &LaptopWindow) {
    let fs = laptop.global::<FloatState>();
    C.with_borrow_mut(|c| {
        c.step = c.step.min(c.last_step());
        c.list_step = c.list_step.min(c.last_list_step());
        fs.set_col_scroll(c.step as f32 * PITCH_Y);
        fs.set_col_row_scroll(c.list_step as f32 * LIST_PITCH);
        fs.set_col_rows_more(c.list_step < c.last_list_step());
        let end = (c.list_step + LIST_ROWS + 1).min(c.movies.len());
        titles::ask_posters(&c.movies[c.list_step..end]);
    });
}

/// Mouse wheel: the panel's list when the pointer is on it, otherwise the posters.
pub(super) fn wheel(laptop: &LaptopWindow, up: bool) {
    let idx = super::focused();
    C.with_borrow_mut(|c| {
        let step = if idx < c.cards.len() { &mut c.step } else { &mut c.list_step };
        *step = if up { step.saturating_sub(1) } else { *step + 1 };
    });
    publish_scroll(laptop);
}

/// Focus is on `id`: a collection loads after a short rest.
pub(super) fn on_focus(laptop: &LaptopWindow, id: &str) {
    if let Some(m) = id.strip_prefix("movie:") {
        C.with_borrow_mut(|c| c.row = c.movies.iter().position(|t| titles::key(t) == m).unwrap_or(c.row));
        return;
    }
    let Some(key) = id.strip_prefix("col:") else { return };
    let moved = C.with_borrow_mut(|c| std::mem::replace(&mut c.sel, key.into()) != key);
    if !moved {
        return;
    }
    let weak = laptop.as_weak();
    let key = key.to_string();
    C.with_borrow(|c| {
        c.timer.start(TimerMode::SingleShot, LOAD_AFTER, move || {
            if let Some(l) = weak.upgrade()
                && l.global::<TvUi>().get_screen() == "collections"
                && C.with_borrow(|c| c.sel == key)
            {
                load(&l);
            }
        });
    });
    fill(laptop);
}

/// Remote keys on the page. `None`: not handled here.
pub(super) fn key(laptop: &LaptopWindow, idx: usize, text: &str) -> Option<bool> {
    if is_back(text) {
        return None;
    }
    let id = page_targets().get(idx).map(|t| t.id.clone()).unwrap_or_default();
    if super::is_play(text) {
        if C.with_borrow(|c| c.panel == c.sel) || !id.starts_with("col:") {
            activate(laptop, if id.starts_with("movie:") { &id } else { "cs:play" });
        }
        return Some(true);
    }
    let dir = decode_dir(text)?;
    // Into the panel before the focused collection is in it: that one, also while it loads.
    if dir == Dir::Right && id.starts_with("col:") {
        let on_edge = C.with_borrow(|c| matches!(c.go(idx, dir), Go::To(i) if i >= c.cards.len()) && c.panel != c.sel);
        if on_edge {
            C.with_borrow_mut(|c| {
                let sel = c.sel.clone();
                c.set_panel(&sel, None);
            });
            if C.with_borrow(|c| c.asked != c.sel) {
                load(laptop);
            }
            fill(laptop);
        }
    }
    match C.with_borrow(|c| c.go(idx, dir)) {
        Go::To(i) => {
            C.with_borrow_mut(|c| c.show(i));
            super::focus_index(laptop, i);
            publish_scroll(laptop);
        }
        Go::Below => super::to_dock(laptop),
        Go::End => {}
    }
    Some(true)
}

/// OK or a click on a target.
pub(super) fn activate(laptop: &LaptopWindow, id: &str) {
    let lib = laptop.global::<Library>();
    // Opening a page syncs this one: nothing stays borrowed.
    match id {
        "cs:play" => {
            if let Some(t) = C.with_borrow(|c| c.movies.get(c.next).cloned()) {
                titles::play(laptop, &t, true);
            }
        }
        "cs:open" => {
            let key = C.with_borrow(|c| c.panel.clone());
            lib.invoke_open_collection(key.into());
        }
        _ => {
            if let Some(key) = id.strip_prefix("col:") {
                lib.invoke_open_collection(key.into());
            } else if let Some(key) = id.strip_prefix("movie:") {
                let t = C.with_borrow(|c| c.movies.iter().find(|t| titles::key(t) == key).cloned());
                if let Some(t) = t {
                    titles::open(laptop, &t);
                }
            } else {
                super::no_action(id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::titles::tests::movie;

    fn colls(n: usize, movies: usize) -> Colls {
        Colls {
            cards: (0..n)
                .map(|i| CollectionCardData { rating_key: i.to_string().into(), ..Default::default() })
                .collect(),
            sel: "0".into(),
            panel: if n > 0 { "0".into() } else { String::new() },
            movies: (0..movies).map(|i| movie(&format!("m{i}"), 0, 0)).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn every_target_can_be_reached_and_none_overlap() {
        for n in [1, 4, 5, 6, 12, 24] {
            for movies in [0, 1, 5, 6, 25] {
                let c = colls(n, movies);
                let t = c.targets();
                let go = |i: usize, dir| match c.go(i, dir) {
                    Go::To(i) => Some(i),
                    _ => None,
                };
                let y = |i: usize| {
                    let mut c = colls(n, movies);
                    c.show(i);
                    let list = n + c.buttons().len();
                    let scrolled = match i {
                        i if i < n => c.step as f32 * PITCH_Y,
                        i if i >= list => c.list_step as f32 * LIST_PITCH,
                        _ => 0.0,
                    };
                    t[i].rect.y - scrolled
                };
                nav::tests::check(&t, go, &[], y);
            }
        }
    }

    #[test]
    fn the_panel_opens_on_the_next_movie() {
        let mut c = colls(3, 0);
        let films = |seen: usize| (0..25).map(|i| movie(&format!("m{i}"), 0, u32::from(i < seen))).collect::<Vec<_>>();
        c.set_panel("1", Some(films(8)));
        assert_eq!((c.next, c.row, c.list_step), (8, 8, 7));
        // New posters for the same collection leave the list where it is.
        c.list_step = 2;
        c.set_panel("1", Some(films(8)));
        assert_eq!(c.list_step, 2);
        c.set_panel("2", Some(films(25)));
        assert_eq!((c.next, c.list_step, c.buttons()[0].1), (0, 0, "Play again"));
    }

    #[test]
    fn started_movies_come_before_unwatched_ones() {
        assert_eq!(up_next(&[movie("a", 0, 1), movie("b", 0, 0), movie("c", 30, 0)]), Some(2));
        assert_eq!(up_next(&[movie("a", 0, 1), movie("b", 0, 0)]), Some(1));
        assert_eq!(up_next(&[movie("a", 0, 1)]), None);
    }

    #[test]
    fn collections_sort_without_their_article() {
        let mut names = ["The Hunger Games", "James Bond", "A Quiet Place", "Alien"];
        names.sort_by_key(|n| sort_key(n));
        assert_eq!(names, ["Alien", "The Hunger Games", "James Bond", "A Quiet Place"]);
    }

    #[test]
    fn the_line_counts_movies_and_years() {
        let mut m = vec![movie("a", 0, 1), movie("b", 0, 0)];
        assert_eq!(line(&m), "2 movies · 2019 · 1 watched");
        m[0].item.extra.year = Some(1979);
        assert_eq!(line(&m), "2 movies · 1979–2019 · 1 watched");
    }
}
