//! What Float's Collections pages need from the app state (docs/float-dock §7). The pages are in
//! `src/float/collections.rs` and `collection.rs`.

use tvdash_core::models::CollectionDetail;

use super::float_detail::Loaded;
use super::float_library::{Title, title};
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
            (s.float_collections.want, s.float_collections.failed) = (key.into(), false);
        }
    });
}

/// The collection last asked for.
pub fn wanted() -> String {
    STATE.with_borrow(|s| s.float_collections.want.clone())
}

pub(super) fn arrived(s: &mut UiState, res: &Result<CollectionDetail, String>) {
    match res {
        Ok(d) => {
            s.float_collections.by_key.insert(d.collection.rating_key.clone(), d.clone());
        }
        Err(_) => s.float_collections.failed = true,
    }
}

/// The movies of a collection, in the collection's order. `None` while the state is busy.
pub fn movies(key: &str) -> Option<Loaded<(String, Vec<Title>)>> {
    STATE.with(|cell| {
        let s = cell.try_borrow().ok()?;
        let c = &s.float_collections;
        Some(match c.by_key.get(key) {
            Some(d) => Loaded::Ready((d.collection.title.clone(), d.items.iter().map(|i| title(&s, i)).collect())),
            None if c.failed && c.want == key => Loaded::Failed,
            None => Loaded::Loading,
        })
    })
}

/// Collection artwork and the cached hue sampled when its poster arrived.
pub fn artwork(key: &str) -> (Option<slint::Image>, crate::tint::Hue) {
    STATE.with_borrow(|s| {
        let id = (tvdash_core::models::SourceKind::Plex, key.to_owned());
        (s.backdrops.peek(&id).cloned(), s.hues.get(&id).copied().unwrap_or(crate::tint::DEFAULT))
    })
}

pub fn failed(key: &str) -> bool {
    STATE.with_borrow(|s| s.float_collections.failed && s.float_collections.want == key)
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
        let d = s.float_collections.by_key.get(key)?;
        Some(Preview {
            name: d.collection.title.clone(),
            watched_keys: d.watched_keys.iter().cloned().collect(),
            movies: d.items.iter().map(|item| title(s, item)).collect(),
            watched: d.watched_keys.len().max(d.collection.watched_count as usize),
            next: d.up_next_key.clone(),
        })
    })
}
