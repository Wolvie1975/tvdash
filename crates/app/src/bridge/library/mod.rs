//! The Library page: Continue Watching and Recently Added from both servers,
//! the source filter, search, and the detail panel.

mod browse;
mod collection;
mod focus_panel;
mod landing;
mod show;
#[cfg(test)]
mod tests;

use chrono::{Datelike, Local};
use rand::SeedableRng;
use rand::seq::SliceRandom;
use rand_chacha::ChaCha8Rng;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use tvdash_core::models::{LibraryShelves, MediaItem, MediaKind, PlayState, Session, SourceKind};

use crate::dashboards::{self, LibraryInfo};
use crate::{
    format, CollectionCardData, DetailData, FinishSeasonRow, GenreTileData, LaptopWindow, Library, LibraryLanding,
    PopularCardData, WatchingNowRowData,
};
use super::home::cards_for;
use super::{in_order, library_rail, UiState, STATE};

pub use browse::*;
pub use collection::*;
pub use focus_panel::*;
pub use landing::*;
pub use show::*;

/// Titles per shelf to ask Plex for.
fn shelf_fetch_limit(laptop: &LaptopWindow) -> usize {
    info(laptop).shelf.max(library_rail::SHELF_LIMIT)
}

/// How the dashboard on screen fills its Library.
fn info(laptop: &LaptopWindow) -> &'static LibraryInfo {
    &dashboards::current(laptop).info().library
}

/// The shelves are about to be loaded: how many titles each.
pub fn begin_shelf_load(laptop: &LaptopWindow) -> u32 {
    let limit = shelf_fetch_limit(laptop);
    STATE.with_borrow_mut(|s| s.lib_shelves_limit = limit);
    limit as u32
}

pub(super) fn rebuild(s: &mut UiState, laptop: &LaptopWindow) {
    let lib = laptop.global::<Library>();
    let filter = lib.get_filter();
    let movies = lib.get_media_tab() == "movies";
    s.lib_continue = filter_items(in_order(&s.continue_watching), &filter)
        .into_iter()
        .filter(|i| if movies { i.kind == MediaKind::Movie } else { i.kind != MediaKind::Movie })
        .collect();
    let info = info(laptop);
    if !info.all_episodes {
        s.lib_continue.truncate(info.shelf);
    }
    s.lib_recent = filter_items(in_order(&s.recently_added), &filter)
        .into_iter()
        .filter(|i| if movies { i.kind == MediaKind::Movie } else { i.kind != MediaKind::Movie })
        .collect();
    s.lib_results = filter_items(s.search.as_ref().map(|(_, i)| i.clone()).unwrap_or_default(), &filter);
    s.lib_continue_cards.set_vec(cards_for(s, &s.lib_continue));
    s.lib_recent_cards.set_vec(cards_for(s, &s.lib_recent));
    s.lib_result_cards.set_vec(cards_for(s, &s.lib_results));
    rebuild_browse(s, laptop);
    lib.set_results_title(match &s.search {
        Some((q, _)) => format!("RESULTS FOR “{}”", q.to_uppercase()).into(),
        None => "".into(),
    });
    // Selection indexes are stale after a rebuild.
    lib.set_selected_index(-1);
    rebuild_landing(s, laptop);
}

pub(super) fn on_results(s: &mut UiState, laptop: &LaptopWindow, query: String, items: Vec<MediaItem>) {
    // Ignore results for a query the user has since changed.
    if s.search.as_ref().is_some_and(|(q, _)| *q == query) {
        s.search = Some((query, items));
        laptop.global::<Library>().set_searching(false);
        rebuild(s, laptop);
    }
}

/// Filter buttons.
pub fn set_filter(laptop: &LaptopWindow, filter: &str) {
    laptop.global::<Library>().set_filter(filter.into());
    STATE.with_borrow_mut(|s| rebuild(s, laptop));
}

/// Switch Library between TV Series (`"tv"`) and Movies (`"movies"`).
pub fn set_media_tab(laptop: &LaptopWindow, tab: &str) {
    laptop.global::<Library>().set_media_tab(tab.into());
    STATE.with_borrow_mut(|s| rebuild(s, laptop));
}

/// Returns false for an empty query (nothing to send).
pub fn start_search(laptop: &LaptopWindow, query: &str) -> bool {
    let q = query.trim();
    if q.is_empty() {
        return false;
    }
    STATE.with_borrow_mut(|s| {
        s.search = Some((q.to_owned(), Vec::new()));
        laptop.global::<Library>().set_searching(true);
        rebuild(s, laptop);
    });
    true
}

pub fn clear_search(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| {
        s.search = None;
        laptop.global::<Library>().set_searching(false);
        rebuild(s, laptop);
    });
}

/// Open the detail panel for a library card.
pub fn select(laptop: &LaptopWindow, section: &str, index: usize) {
    STATE.with_borrow_mut(|s| {
        let list = match section {
            "continue" => &s.lib_continue,
            "recent" => &s.lib_recent,
            "added-week" => &s.lib_added_week,
            "watch-again" => &s.lib_watch_again,
            "shelf1" => &s.lib_shelf1_items,
            "shelf2" => &s.lib_shelf2_items,
            "shelf3" => &s.lib_shelf3_items,
            "browse" => &s.lib_browse,
            _ => &s.lib_results,
        };
        let Some(item) = list.get(index).cloned() else { return };
        let poster = s.posters.get(&(item.source, item.id.clone()));
        let lib = laptop.global::<Library>();
        let show_key = if item.kind == MediaKind::Series { item.id.as_str() } else { "" };
        lib.set_detail(DetailData {
            title: item.title.as_str().into(),
            subtitle: format::item_detail(&item).into(),
            badge: item.source.label().to_uppercase().into(),
            meta: format::item_meta(&item).into(),
            has_poster: poster.is_some(),
            poster: poster.unwrap_or_default(),
            progress: item.progress().unwrap_or(0.0),
            can_resume: item.resume_ms.is_some(),
            show_key: show_key.into(),
        });
        lib.set_detail_open(true);
        s.selected = Some(item);
    });
}

pub fn selected() -> Option<MediaItem> {
    STATE.with_borrow(|s| s.selected.clone())
}

pub fn close_detail(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| s.selected = None);
    let lib = laptop.global::<Library>();
    lib.set_detail_open(false);
    lib.set_metadata_refreshing(false);
    lib.set_selected_index(-1);
}

pub fn ensure_library_loaded(laptop: &LaptopWindow) {
    let want = shelf_fetch_limit(laptop);
    let need = STATE.with(|cell| {
        let Ok(mut s) = cell.try_borrow_mut() else {
            return false;
        };
        let empty = s.lib_total_count == 0 && s.lib_continue.is_empty() && s.lib_recent.is_empty();
        // Loaded for a dashboard with shorter shelves.
        let too_short = want > library_rail::SHELF_LIMIT && s.lib_shelves_limit < want;
        if (empty || too_short) && !s.lib_shelves_loading {
            s.lib_shelves_loading = true;
            true
        } else {
            false
        }
    });
    if need {
        let lib = laptop.global::<Library>();
        lib.invoke_set_media_tab(lib.get_media_tab());
    }
}

pub(super) fn on_shelves(s: &mut UiState, laptop: &LaptopWindow, shelves: LibraryShelves) {
    s.lib_shelves_loading = false;
    // Fresh shelves: fresh episode counts too.
    s.lib_shows_asked.clear();
    let lib = laptop.global::<Library>();
    s.lib_finish_season = shelves.finish_season.clone();
    let finish_rows: Vec<FinishSeasonRow> = shelves
        .finish_season
        .iter()
        .map(|f| FinishSeasonRow {
            rating_key: f.item.id.as_str().into(),
            title: f.item.title.as_str().into(),
            season: f.season_title.as_str().into(),
            watched: f.watched_episodes as i32,
            total: f.total_episodes as i32,
        })
        .collect();
    lib.set_finish_season(ModelRc::new(VecModel::from(finish_rows)));
    s.lib_added_week = s.added_this_week_or_empty(&shelves).to_vec();
    s.lib_added_week.truncate(info(laptop).shelf);
    s.lib_recently_released = shelves.recently_released;
    s.lib_watch_again = shelves.watch_again;
    s.lib_start_watching = shelves.start_watching;
    s.lib_total_count = shelves.total_count;
    s.lib_added_week_cards.set_vec(cards_for(s, &s.lib_added_week));
    s.lib_watch_again_cards.set_vec(cards_for(s, &s.lib_watch_again));
    rebuild_browse(s, laptop);

    let popular: Vec<PopularCardData> = shelves
        .popular
        .iter()
        .map(|p| PopularCardData {
            rank: p.rank as i32,
            rating_key: p.rating_key.as_str().into(),
            title: p.title.as_str().into(),
            plays: format!("{} plays", p.plays).into(),
        })
        .collect();
    lib.set_popular(ModelRc::new(VecModel::from(popular)));

    let genres: Vec<GenreTileData> = shelves
        .genres
        .iter()
        .take(6)
        .map(|g| GenreTileData {
            key: g.key.as_str().into(),
            title: g.title.as_str().into(),
            count: g.count as i32,
        })
        .collect();
    lib.set_genres(ModelRc::new(VecModel::from(genres)));

    let collections: Vec<CollectionCardData> = shelves
        .collections
        .iter()
        .map(|c| {
            let frac = if c.child_count > 0 { c.watched_count as f32 / c.child_count as f32 } else { 0.0 };
            let mut detail = format!("{} movies · {} watched", c.child_count, c.watched_count);
            if c.watched_count >= c.child_count && c.child_count > 0 {
                detail = format!("{} movies · all watched", c.child_count);
            }
            if c.smart {
                detail.push_str(" · smart");
            }
            let poster = s.posters.peek(&(SourceKind::Plex, c.rating_key.clone()));
            CollectionCardData {
                rating_key: c.rating_key.as_str().into(),
                title: c.title.as_str().into(),
                detail: detail.into(),
                child_count: c.child_count as i32,
                progress: frac,
                smart: c.smart,
                has_poster: poster.is_some(),
                poster: poster.cloned().unwrap_or_default(),
            }
        })
        .collect();
    if !shelves.is_tv || !shelves.collections.is_empty() {
        lib.set_collections(ModelRc::new(VecModel::from(collections)));
    }
    rebuild_landing(s, laptop);
}

trait ShelvesExt {
    fn added_this_week_or_empty<'a>(&self, shelves: &'a LibraryShelves) -> &'a [MediaItem];
}

impl ShelvesExt for UiState {
    fn added_this_week_or_empty<'a>(&self, shelves: &'a LibraryShelves) -> &'a [MediaItem] {
        &shelves.added_this_week
    }
}

/// Same 6 unstarted shows all week; reshuffled every Monday.
pub fn start_watching(pool: &[MediaItem]) -> Vec<MediaItem> {
    let mut picks: Vec<MediaItem> = pool
        .iter()
        .filter(|s| s.kind == MediaKind::Series && s.extra.viewed_leaf_count.unwrap_or(0) == 0)
        .cloned()
        .collect();
    picks.sort_by(|a, b| a.id.cmp(&b.id));
    let w = Local::now().iso_week();
    let seed = ((w.year() as u64) << 8) | w.week() as u64;
    picks.shuffle(&mut ChaCha8Rng::seed_from_u64(seed));
    picks.truncate(6);
    picks
}

pub(super) fn on_poster(s: &UiState, laptop: &LaptopWindow, source: SourceKind, item_id: &str) {
    let key = (source, item_id.to_string());
    let Some(img) = s.posters.peek(&key).cloned() else { return };
    let ll = laptop.global::<LibraryLanding>();
    let grid = ll.get_grid();
    for i in 0..grid.row_count() {
        if let Some(mut row) = grid.row_data(i)
            && row.rating_key.as_str() == item_id
        {
            row.has_poster = true;
            row.poster = img.clone();
            grid.set_row_data(i, row);
        }
    }
    // The landing shelves.
    let shelf1 = ll.get_shelf1();
    for i in 0..shelf1.row_count() {
        if let Some(mut row) = shelf1.row_data(i)
            && row.rating_key.as_str() == item_id
        {
            row.has_poster = true;
            row.poster = img.clone();
            shelf1.set_row_data(i, row);
        }
    }
    for shelf in [ll.get_shelf2(), ll.get_shelf3()] {
        for i in 0..shelf.row_count() {
            if let Some(mut row) = shelf.row_data(i)
                && row.rating_key.as_str() == item_id
            {
                row.has_poster = true;
                row.poster = img.clone();
                shelf.set_row_data(i, row);
            }
        }
    }
    if s.lib_focused_key.as_ref() == Some(&key) {
        let mut focus = ll.get_focus();
        focus.has_poster = true;
        focus.poster = img;
        ll.set_focus(focus);
    }
}

pub(super) fn on_sessions(s: &mut UiState, laptop: &LaptopWindow, sessions: &[Session]) {
    s.raw_sessions = sessions.to_vec();
    let ll = laptop.global::<LibraryLanding>();
    ll.set_watching_now_count(sessions.len() as i32);
    let rows: Vec<WatchingNowRowData> = sessions
        .iter()
        .take(6)
        .map(|sess| {
            let key = (sess.item.source, sess.item.id.clone());
            let poster = s.posters.peek(&key);
            let is_this_tv = s.player.as_ref().is_some_and(|p| p.item.id == sess.item.id);
            let stream_badge = if sess.transcoding { "Transcode" } else { "Direct play" };
            let state_text = if sess.state == PlayState::Paused { "Paused" } else { "Playing" };
            let prog = match sess.item.duration_ms {
                Some(d) if d > 0 => (sess.position_ms as f32 / d as f32).clamp(0.0, 1.0),
                _ => 0.0,
            };
            let time_left = match sess.item.duration_ms {
                Some(d) if d > sess.position_ms => format!("{} left", format::duration(d - sess.position_ms)),
                _ => String::new(),
            };
            WatchingNowRowData {
                rating_key: sess.item.id.as_str().into(),
                is_tv: sess.item.kind != MediaKind::Movie,
                title: sess.item.title.as_str().into(),
                subtitle: format::item_detail(&sess.item).into(),
                player_line: format!("{} · {}", sess.device, sess.source.label()).into(),
                stream_badge: stream_badge.into(),
                is_this_tv,
                state_text: state_text.into(),
                time_left: time_left.into(),
                progress: prog,
                has_poster: poster.is_some(),
                poster: poster.cloned().unwrap_or_default(),
            }
        })
        .collect();
    ll.set_watching_now_rows(ModelRc::new(VecModel::from(rows)));
}

pub fn watching_now_item(idx: usize) -> Option<MediaItem> {
    STATE.with_borrow(|s| s.raw_sessions.get(idx).map(|x| x.item.clone()))
}
