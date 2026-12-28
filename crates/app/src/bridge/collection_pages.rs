//! What Float's and Windows' Collections pages need from the app state (docs/float-dock §7). The pages
//! are in `src/float/collections.rs` and `collection.rs`, and in `src/windows/collections.rs`.

use tvdash_core::models::CollectionDetail;

use super::library_pages::{Title, started, title, watched};
use super::title_pages::Loaded;
use super::{STATE, UiState};

/// Collections by key. Answers can arrive in another order than they were asked for, so each one is
/// kept under its own key.
#[derive(Default)]
pub(super) struct Loads {
    by_key: std::collections::HashMap<String, CollectionDetail>,
    /// Last asked for, and whether that failed.
    want: String,
    failed: bool,
}

/// `key` was asked for, to preview or to open.
pub fn asked(key: &str) {
    STATE.with(|cell| {
        if let Ok(mut s) = cell.try_borrow_mut() {
            (s.collection_loads.want, s.collection_loads.failed) = (key.into(), false);
        }
    });
}

/// The collection last asked for.
pub fn wanted() -> String {
    STATE.with_borrow(|s| s.collection_loads.want.clone())
}

pub(super) fn arrived(s: &mut UiState, res: &Result<CollectionDetail, String>) {
    match res {
        Ok(d) => {
            s.collection_loads.by_key.insert(d.collection.rating_key.clone(), d.clone());
        }
        Err(_) => s.collection_loads.failed = true,
    }
}

/// The movies of a collection, in the collection's order. `None` while the state is busy.
pub fn movies(key: &str) -> Option<Loaded<(String, Vec<Title>)>> {
    STATE.with(|cell| {
        let s = cell.try_borrow().ok()?;
        let c = &s.collection_loads;
        Some(match c.by_key.get(key) {
            Some(d) => Loaded::Ready((d.collection.title.clone(), d.items.iter().map(|i| title(&s, i)).collect())),
            None if c.failed && c.want == key => Loaded::Failed,
            None => Loaded::Loading,
        })
    })
}

/// Movies watched and in all, once the collection loaded.
pub fn seen(key: &str) -> Option<(usize, usize)> {
    STATE.with(|cell| {
        let s = cell.try_borrow().ok()?;
        let d = s.collection_loads.by_key.get(key)?;
        Some((d.items.iter().filter(|i| watched(&title(&s, i))).count(), d.items.len()))
    })
}

/// "The Hunger Games" is under H.
pub fn sort_key(title: &str) -> String {
    let t = title.trim().to_lowercase();
    ["the ", "a ", "an "].iter().find_map(|a| t.strip_prefix(a)).map(str::to_string).unwrap_or(t)
}

/// Release order; movies without a year go last.
pub fn by_release(movies: &mut [Title]) {
    movies.sort_by_key(|t| t.item.extra.year.unwrap_or(u32::MAX));
}

pub fn by_title(movies: &mut [Title]) {
    movies.sort_by_cached_key(|t| sort_key(&t.item.title));
}

/// The movie to play next: one stopped halfway, else the first not watched. `None`: all watched.
pub fn up_next(movies: &[Title]) -> Option<usize> {
    movies.iter().position(|t| started(&t.item)).or_else(|| movies.iter().position(|t| !watched(t)))
}

pub fn count(n: usize) -> String {
    format!("{n} {}", if n == 1 { "movie" } else { "movies" })
}

/// "5 movies · 1979–2024 · 2 watched"
pub fn line(movies: &[Title]) -> String {
    let years = || movies.iter().filter_map(|t| t.item.extra.year);
    let span = match (years().min(), years().max()) {
        (Some(a), Some(b)) if a != b => format!(" · {a}–{b}"),
        (Some(a), _) => format!(" · {a}"),
        _ => String::new(),
    };
    format!("{}{span} · {} watched", count(movies.len()), movies.iter().filter(|t| watched(t)).count())
}

/// Collection artwork and the cached hue sampled when its poster arrived.
pub fn artwork(key: &str) -> (Option<slint::Image>, crate::tint::Hue) {
    STATE.with_borrow(|s| {
        let id = (tvdash_core::models::SourceKind::Plex, key.to_owned());
        (s.backdrops.peek(&id).cloned(), s.hues.get(&id).copied().unwrap_or(crate::tint::DEFAULT))
    })
}

pub fn failed(key: &str) -> bool {
    STATE.with_borrow(|s| s.collection_loads.failed && s.collection_loads.want == key)
}

pub struct Preview {
    pub name: String,
    pub watched_keys: std::collections::HashSet<String>,
    pub movies: Vec<Title>,
    pub watched: usize,
    pub next: Option<String>,
}

/// Read the requested collection even if a different preview arrived last.
pub fn preview(key: &str) -> Option<Preview> {
    STATE.with_borrow(|s| {
        let d = s.collection_loads.by_key.get(key)?;
        Some(Preview {
            name: d.collection.title.clone(),
            watched_keys: d.watched_keys.iter().cloned().collect(),
            movies: d.items.iter().map(|item| title(s, item)).collect(),
            watched: d.watched_keys.len().max(d.collection.watched_count as usize),
            next: d.up_next_key.clone(),
        })
    })
}
