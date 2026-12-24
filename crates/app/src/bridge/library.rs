//! The Library page: Continue Watching and Recently Added from both servers,
//! the source filter, search, and the detail panel.

use std::cell::RefCell;
use std::time::Duration;

use chrono::{Datelike, Local};
use rand::{SeedableRng, seq::SliceRandom};
use rand_chacha::ChaCha8Rng;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use tvdash_core::models::{
    CollectionDetail, EpisodeInfo, LibraryShelves, MediaItem, MediaKind, PlayState, RgbaImage, Session, ShowDetail,
    SourceKind,
};

use super::{STATE, UiState, home::cards_for, in_order, to_image};
use crate::{
    CollectionCardData, CollectionItemData, CollectionPageState, DetailData, EpisodeRowData, FinishSeasonRow,
    FocusInfoData, GenreTileData, LaptopWindow, Library, LibraryLanding, PopularCardData, RailGridItem,
    RailShelfData, RankedTileData, SeasonColumnData, SeasonTabData, Shelf1TileData, ShowPageState,
    WatchingNowRowData, format, tint,
};
use crate::orbit::library_rail;

fn filter_items(items: Vec<MediaItem>, filter: &str) -> Vec<MediaItem> {
    match filter {
        "plex" => items.into_iter().filter(|i| i.source == SourceKind::Plex).collect(),
        _ => items,
    }
}

fn sort_title(title: &str) -> &str {
    let t = title.trim_start();
    let lower = t.to_ascii_lowercase();
    for prefix in ["the ", "an ", "a "] {
        if lower.starts_with(prefix) {
            let rest = t[prefix.len()..].trim_start();
            if !rest.is_empty() {
                return rest;
            }
        }
    }
    t
}

pub(super) fn matches_letter(title: &str, letter: &str) -> bool {
    if letter.is_empty() {
        return true;
    }
    let Some(first) = sort_title(title).chars().next() else {
        return false;
    };
    if letter == "#" {
        return !first.is_ascii_alphabetic();
    }
    first.to_ascii_uppercase().to_string() == letter
}

pub(super) fn browse_sort_key(title: &str) -> (u8, String) {
    let trimmed = sort_title(title);
    let group = match trimmed.chars().next() {
        Some(c) if c.is_ascii_alphabetic() => 1,
        _ => 0,
    };
    let mut normalized = String::with_capacity(trimmed.len() + 8);
    let mut digits = String::new();
    for ch in trimmed.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else {
            if !digits.is_empty() {
                for _ in digits.len()..10 {
                    normalized.push('0');
                }
                normalized.push_str(&digits);
                digits.clear();
            }
            normalized.push(ch.to_ascii_lowercase());
        }
    }
    if !digits.is_empty() {
        for _ in digits.len()..10 {
            normalized.push('0');
        }
        normalized.push_str(&digits);
    }
    (group, normalized)
}

pub(super) fn format_count(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

pub(super) fn rebuild_browse(s: &mut UiState, laptop: &LaptopWindow) {
    let lib = laptop.global::<Library>();
    let filter = lib.get_filter();
    let letter = lib.get_browse_letter();
    let sort_str = lib.get_sort();
    let movies = lib.get_media_tab() == "movies";
    let mut items: Vec<MediaItem> = filter_items(s.browse_current_items.clone(), &filter)
        .into_iter()
        .filter(|i| if movies { i.kind == MediaKind::Movie } else { i.kind != MediaKind::Movie })
        .filter(|i| matches_letter(&i.title, &letter))
        .collect();
    if letter.is_empty() {
        items.sort_by(|a, b| browse_sort_key(&a.title).cmp(&browse_sort_key(&b.title)));
    } else {
        items.sort_by(|a, b| match sort_str.as_str() {
            "title_desc" => browse_sort_key(&b.title).cmp(&browse_sort_key(&a.title)),
            "recent" => b
                .extra
                .added_at
                .unwrap_or(0)
                .cmp(&a.extra.added_at.unwrap_or(0))
                .then_with(|| browse_sort_key(&a.title).cmp(&browse_sort_key(&b.title))),
            _ => browse_sort_key(&a.title).cmp(&browse_sort_key(&b.title)),
        });
    }
    let noun = if movies { "movies" } else { "shows" };
    let total = s.browse_current_total.max(s.lib_total_count).max(items.len() as u32) as usize;
    let status = if letter.is_empty() {
        items.truncate(10);
        if total <= 10 {
            format!("{} {noun}, A–Z", format_count(total))
        } else {
            format!(
                "10 of {} {noun}, A–Z · new picks every visit · pick a letter to see the rest",
                format_count(total)
            )
        }
    } else {
        format!("{} · {} {noun}", letter, format_count(items.len()))
    };
    lib.set_browse_status(status.into());
    s.lib_browse = items;
    s.lib_browse_cards.set_vec(cards_for(s, &s.lib_browse));
    super::browse::rebuild(s, laptop);
}

/// Posters per library shelf: Orbit and Googlebook (5 × 2 grid) hold
/// [`library_rail::SHELF_LIMIT`], Float [`FLOAT_SHELF_LIMIT`], the other UIs lay out 6. The
/// controller fetches at least that many ([`shelf_fetch_limit`]).
pub fn shelf_cap(laptop: &LaptopWindow) -> usize {
    match laptop.global::<crate::Display>().get_dashboard_ui().as_str() {
        "orbit" | "googlebook" => library_rail::SHELF_LIMIT,
        "float" => FLOAT_SHELF_LIMIT,
        _ => 6,
    }
}

/// Titles per shelf in Float's See all.
const FLOAT_SHELF_LIMIT: usize = 60;

/// Titles per shelf to ask Plex for.
fn shelf_fetch_limit(ui: &str) -> usize {
    if ui == "float" { FLOAT_SHELF_LIMIT } else { library_rail::SHELF_LIMIT }
}

/// The shelves are about to be loaded: how many titles each.
pub fn begin_shelf_load(laptop: &LaptopWindow) -> u32 {
    let limit = shelf_fetch_limit(&laptop.global::<crate::Display>().get_dashboard_ui());
    STATE.with_borrow_mut(|s| s.lib_shelves_limit = limit);
    limit as u32
}

pub(super) fn rebuild(s: &mut UiState, laptop: &LaptopWindow) {
    let lib = laptop.global::<Library>();
    let cap = shelf_cap(laptop);
    let filter = lib.get_filter();
    let movies = lib.get_media_tab() == "movies";
    // Orbit deduplicates episodes by show before limiting the shelf.
    let orbit = laptop.global::<crate::Display>().get_dashboard_ui() == "orbit";
    s.lib_continue = filter_items(in_order(&s.continue_watching), &filter)
        .into_iter()
        .filter(|i| if movies { i.kind == MediaKind::Movie } else { i.kind != MediaKind::Movie })
        .collect();
    if !orbit {
        s.lib_continue.truncate(cap);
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

/// Filter Browse All by starting letter (`""`, `"#"`, or `"A"`..`"Z"`).
pub fn set_browse_letter(laptop: &LaptopWindow, letter: &str) {
    let lib = laptop.global::<Library>();
    let next = if lib.get_browse_letter().as_str() == letter { "" } else { letter };
    lib.set_browse_letter(next.into());
    lib.set_selected_index(-1);
    STATE.with_borrow_mut(|s| rebuild_browse(s, laptop));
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

/// Clear per-visit Browse all cache when closing Browse all or switching tabs.
pub fn clear_browse_visit() {
    STATE.with_borrow_mut(|s| {
        s.browse_cache.clear();
    });
}

/// Request Browse all items for the active UI, reusing the per-visit cache.
pub fn request_browse(laptop: &LaptopWindow) -> Option<tvdash_core::events::Command> {
    let lib = laptop.global::<Library>();
    let movies = lib.get_media_tab() == "movies";
    let is_tv = !movies;
    let ui = laptop.global::<crate::Display>().get_dashboard_ui();
    // PS5 uses Library.set-browse-letter. The other dashboards use Browse.set-letter.
    let uses_browse = matches!(ui.as_str(), "orbit" | "float" | "metro" | "gnome" | "googlebook" | "cinematic" | "river");
    STATE.with_borrow_mut(|s| {
        let (letter, sort_str, genre) = if uses_browse {
            let idx = if movies { s.browse_letter_movies } else { s.browse_letter_tv };
            let ch = crate::orbit::letters::LETTERS.get(idx).copied().unwrap_or("All");
            let letter = if ch == "All" { String::new() } else { ch.to_owned() };
            let sort = if movies {
                s.browse_sort_movies.clone()
            } else {
                s.browse_sort_tv.clone()
            };
            (letter, sort, s.browse_genre.clone())
        } else {
            let letter = lib.get_browse_letter().to_string();
            let sort = lib.get_sort().to_string();
            (letter, sort, String::new())
        };
        let cache_sort = if letter.is_empty() { String::new() } else { sort_str.clone() };
        let key = (is_tv, letter.clone(), cache_sort, genre.clone());
        // A cached selection also supersedes any outstanding letter request.
        s.browse_request_id = s.browse_request_id.wrapping_add(1);
        if let Some((items, total)) = s.browse_cache.get(&key).cloned() {
            s.browse_current_items = items;
            s.browse_current_total = total;
            rebuild_browse(s, laptop);
            return None;
        }
        Some(tvdash_core::events::Command::BrowseLetter {
            request_id: s.browse_request_id,
            is_tv,
            letter,
            sort: tvdash_core::models::LibrarySort::parse(&sort_str),
            genre: (!genre.is_empty()).then_some(genre),
        })
    })
}

pub fn ensure_collections_loaded(laptop: &LaptopWindow) {
    let lib = laptop.global::<Library>();
    if lib.get_collections().row_count() > 0 {
        return;
    }
    let need = STATE.with(|cell| {
        let Ok(mut s) = cell.try_borrow_mut() else {
            return false;
        };
        if !s.lib_shelves_loading {
            s.lib_shelves_loading = true;
            true
        } else {
            false
        }
    });
    if need {
        lib.invoke_set_media_tab("movies".into());
    }
}

pub fn ensure_library_loaded(laptop: &LaptopWindow) {
    let want = shelf_fetch_limit(&laptop.global::<crate::Display>().get_dashboard_ui());
    let need = STATE.with(|cell| {
        let Ok(mut s) = cell.try_borrow_mut() else {
            return false;
        };
        let empty = s.lib_total_count == 0 && s.lib_continue.is_empty() && s.lib_recent.is_empty();
        // Loaded for another UI, before switching to Float.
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
    if !matches!(laptop.global::<crate::Display>().get_dashboard_ui().as_str(), "orbit" | "float") {
        s.lib_added_week.truncate(shelf_cap(laptop));
    }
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

pub(super) fn on_show_detail(s: &mut UiState, laptop: &LaptopWindow, res: Result<ShowDetail, String>) {
    let sp = laptop.global::<ShowPageState>();
    sp.set_loading(false);
    s.show_extras.clear();
    sp.set_has_trailer(false);
    sp.set_trailer_meta("".into());
    sp.set_extras_count(0);
    let Ok(detail) = res else { return };
    let hue = s
        .backdrop_hues
        .get(&(detail.item.source, detail.item.id.clone()))
        .or_else(|| s.hues.get(&(detail.item.source, detail.item.id.clone())))
        .copied()
        .unwrap_or(tint::DEFAULT);
    sp.set_tint(tint::card_tint(hue, s.effective_theme()));
    sp.set_rating_key(detail.item.id.as_str().into());
    sp.set_title(detail.item.title.as_str().into());

    let season_count = detail.seasons.iter().filter(|sec| sec.index > 0).count();
    let total_eps: u32 = detail.seasons.iter().filter(|sec| sec.index > 0).map(|sec| sec.leaf_count).sum();
    let watched_eps: u32 = detail.seasons.iter().filter(|sec| sec.index > 0).map(|sec| sec.viewed_leaf_count).sum();
    let mut meta_parts = Vec::new();
    let base_meta = format::item_meta(&detail.item);
    if !base_meta.is_empty() {
        meta_parts.push(base_meta);
    }
    if season_count > 0 {
        meta_parts.push(if season_count == 1 {
            "1 season".to_string()
        } else {
            format!("{season_count} seasons")
        });
    }
    if total_eps > 0 {
        meta_parts.push(format!("{watched_eps} of {total_eps} watched"));
    }
    let summary = if laptop.global::<crate::Display>().get_dashboard_ui() == "orbit" {
        if let Some(year) = detail.item.extra.year {
            meta_parts.insert(0, year.to_string());
        }
        detail.item.summary.as_deref()
    } else {
        detail.item.subtitle.as_deref()
    };
    sp.set_meta(meta_parts.join(" · ").into());
    sp.set_summary(summary.unwrap_or_default().into());

    let key = (detail.item.source, detail.item.id.clone());
    let bd = s.backdrops.get(&key);
    sp.set_has_backdrop(bd.is_some());
    sp.set_backdrop(bd.unwrap_or_default());
    super::set_frost(s, laptop, Some(&key));

    if let Some(ep) = &detail.up_next_episode {
        let dur = ep.duration_ms.unwrap_or(0);
        let off = ep.view_offset_ms.unwrap_or(0);
        let left = if dur > 0 { format::duration(dur.saturating_sub(off)) } else { String::new() };
        sp.set_up_next(format!("S{} · E{} — {} · {} left", ep.season_index, ep.index, ep.title, left).into());
        sp.set_up_next_key(ep.rating_key.as_str().into());
        sp.set_can_resume(off > 0);
        sp.set_up_next_progress(if dur > 0 && off > 0 { (off as f32 / dur as f32).clamp(0.0, 1.0) } else { 0.0 });
        sp.set_up_next_label(format!("S{} · E{}", ep.season_index, ep.index).into());
        sp.set_up_next_left(if dur > off && off > 0 { format!("{} left", format::length(dur - off)) } else { String::new() }.into());
    } else {
        sp.set_up_next("".into());
        sp.set_up_next_key(detail.item.id.as_str().into());
        sp.set_can_resume(false);
        sp.set_up_next_progress(0.0);
        sp.set_up_next_label("".into());
        sp.set_up_next_left("".into());
    }

    let seasons: Vec<SeasonTabData> = detail.seasons.iter().map(|sec| season_tab(s, &detail, sec)).collect();
    sp.set_seasons(ModelRc::new(VecModel::from(seasons)));
    sp.set_episodes(ModelRc::default());
    sp.set_focused_episode(EpisodeRowData::default());
    sp.set_scrolled(false);
    let sel_season = detail.up_next_season_key.clone().unwrap_or_default();
    sp.set_selected_season(sel_season.as_str().into());
    crate::orbit::wheel::sync(laptop);
    s.show_detail = Some(detail);
    update_season_column(s, laptop, &sel_season, &[]);
    sp.set_open(true);
}

/// A season tab: its own poster (else the show's), "2022 · 9 eps", watched when every episode is.
fn season_tab(s: &UiState, detail: &ShowDetail, sec: &tvdash_core::models::SeasonInfo) -> SeasonTabData {
    let title = if sec.index == 0 { "Specials".to_string() } else { sec.title.clone() };
    let frac = if sec.leaf_count > 0 { sec.viewed_leaf_count as f32 / sec.leaf_count as f32 } else { 0.0 };
    let poster = s
        .posters
        .peek(&(detail.item.source, sec.rating_key.clone()))
        .or_else(|| s.posters.peek(&(detail.item.source, detail.item.id.clone())));
    let mut caption: Vec<String> = sec.year.iter().map(|y| y.to_string()).collect();
    caption.push(if sec.leaf_count == 1 { "1 ep".into() } else { format!("{} eps", sec.leaf_count) });
    SeasonTabData {
        rating_key: sec.rating_key.as_str().into(),
        index: sec.index as i32,
        title: title.into(),
        progress: format!("{}/{}", sec.viewed_leaf_count, sec.leaf_count).into(),
        fraction: frac,
        poster: poster.cloned().unwrap_or_default(),
        has_poster: poster.is_some(),
        caption: caption.join(" · ").into(),
        watched: sec.leaf_count > 0 && sec.viewed_leaf_count >= sec.leaf_count,
    }
}

/// A season or show poster arrived: refresh the season tabs that use it.
pub(super) fn refresh_season_tabs(s: &UiState, laptop: &LaptopWindow) {
    let Some(detail) = &s.show_detail else { return };
    let tabs = laptop.global::<ShowPageState>().get_seasons();
    for i in 0..tabs.row_count() {
        let Some(row) = tabs.row_data(i) else { continue };
        if let Some(sec) = detail.seasons.iter().find(|sec| sec.rating_key == row.rating_key.as_str()) {
            tabs.set_row_data(i, season_tab(s, detail, sec));
        }
    }
}

fn format_hours_mins(ms: u64) -> String {
    let mins = ms / 60_000;
    if mins == 0 {
        return String::new();
    }
    let h = mins / 60;
    let m = mins % 60;
    match (h, m) {
        (0, m) => format!("{m} m"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} m"),
    }
}

fn build_season_column(
    s: &UiState,
    detail: &ShowDetail,
    sec: &tvdash_core::models::SeasonInfo,
    eps: &[EpisodeInfo],
) -> (SeasonColumnData, String) {
    let name = if sec.index == 0 { "Specials".to_string() } else { sec.title.clone() };
    let same_as_show = sec.thumb.is_some() && sec.thumb == detail.item.poster;
    let season_poster = if !same_as_show {
        s.posters.peek(&(detail.item.source, sec.rating_key.clone()))
    } else {
        None
    };
    let (poster, has_poster, poster_is_fallback, fallback_label) = if let Some(img) = season_poster {
        (img.clone(), true, false, String::new())
    } else {
        let show_poster = s.posters.peek(&(detail.item.source, detail.item.id.clone()));
        let label = if sec.index == 0 {
            "SPECIALS".to_string()
        } else {
            format!("SEASON {}", sec.index)
        };
        (show_poster.cloned().unwrap_or_default(), show_poster.is_some(), true, label)
    };

    let year = sec.year.or_else(|| {
        eps.first()
            .and_then(|e| e.originally_available_at.as_deref())
            .and_then(|d| d.get(..4))
            .and_then(|y| y.parse::<u32>().ok())
    });
    let ep_count = if !eps.is_empty() { eps.len() as u32 } else { sec.leaf_count };
    let ep_word = if ep_count == 1 { "episode" } else { "episodes" };
    let total_ms: u64 = eps.iter().filter_map(|e| e.duration_ms).sum();
    let dur_str = format_hours_mins(total_ms);

    let mut meta_parts = Vec::new();
    if let Some(y) = year {
        meta_parts.push(y.to_string());
    }
    meta_parts.push(format!("{ep_count} {ep_word}"));
    if !dur_str.is_empty() {
        meta_parts.push(dur_str.clone());
    }

    let summary_line = if dur_str.is_empty() {
        format!("{ep_count} {ep_word}")
    } else {
        format!("{ep_count} {ep_word} · {dur_str}")
    };

    let progress = if sec.leaf_count > 0 {
        (sec.viewed_leaf_count as f32 / sec.leaf_count as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    (
        SeasonColumnData {
            rating_key: sec.rating_key.as_str().into(),
            name: name.into(),
            meta: meta_parts.join(" · ").into(),
            summary: sec.summary.as_deref().unwrap_or("").into(),
            progress,
            progress_label: format!("{} of {}", sec.viewed_leaf_count, sec.leaf_count).into(),
            poster,
            has_poster,
            poster_is_fallback,
            fallback_label: fallback_label.into(),
        },
        summary_line,
    )
}

fn update_season_column(s: &UiState, laptop: &LaptopWindow, season_key: &str, eps: &[EpisodeInfo]) {
    let Some(detail) = &s.show_detail else { return };
    let Some((idx, sec)) = detail.seasons.iter().enumerate().find(|(_, sec)| sec.rating_key == season_key) else {
        return;
    };
    let (col, summary_line) = build_season_column(s, detail, sec, eps);
    let sp = laptop.global::<ShowPageState>();
    sp.set_season(col);
    sp.set_season_summary_line(summary_line.into());
    if let Some(next) = detail.seasons.get(idx + 1) {
        let next_name = if next.index == 0 {
            "Specials".to_string()
        } else {
            format!("Season {}", next.index)
        };
        sp.set_next_season_key(next.rating_key.as_str().into());
        sp.set_next_season_label(format!("Continue to {next_name} ›").into());
    } else {
        sp.set_next_season_key("".into());
        sp.set_next_season_label("".into());
    }
}

pub fn on_season_selected(laptop: &LaptopWindow, season_key: &str) {
    if season_key == "extras" {
        STATE.with_borrow(|s| show_extras_tab(s, laptop));
        return;
    }
    STATE.with_borrow(|s| update_season_column(s, laptop, season_key, &[]));
}

pub(super) fn on_show_extras(
    s: &mut UiState,
    laptop: &LaptopWindow,
    show_key: String,
    extras: Vec<tvdash_core::events::ExtraItem>,
) {
    if !s.show_detail.as_ref().is_some_and(|d| d.item.id == show_key) {
        return;
    }
    s.show_extras = extras;
    let sp = laptop.global::<ShowPageState>();
    if let Some(tr) = s
        .show_extras
        .iter()
        .find(|e| e.kind == tvdash_core::events::ExtraKind::Trailer)
    {
        let meta = match tr.duration_ms {
            Some(ms) => format!("{} · plays here", format::duration(ms)),
            None => "Plays here".into(),
        };
        sp.set_has_trailer(true);
        sp.set_trailer_meta(meta.into());
    } else {
        sp.set_has_trailer(false);
        sp.set_trailer_meta("".into());
    }
    sp.set_extras_count(s.show_extras.len() as i32);

    if !s.show_extras.is_empty() {
        let cur = sp.get_seasons();
        let mut tabs: Vec<SeasonTabData> = (0..cur.row_count())
            .filter_map(|i| cur.row_data(i))
            .filter(|t| t.rating_key != "extras")
            .collect();
        tabs.push(SeasonTabData {
            rating_key: "extras".into(),
            index: -1,
            title: "Extras".into(),
            progress: s.show_extras.len().to_string().into(),
            fraction: 0.0,
            caption: format!("{} videos", s.show_extras.len()).into(),
            ..Default::default()
        });
        sp.set_seasons(ModelRc::new(VecModel::from(tabs)));
    }
    crate::orbit::wheel::rebase(laptop);
}

pub fn first_trailer_key() -> Option<String> {
    STATE.with_borrow(|s| {
        s.show_extras
            .iter()
            .find(|e| e.kind == tvdash_core::events::ExtraKind::Trailer)
            .map(|e| e.item.id.clone())
    })
}

fn show_extras_tab(s: &UiState, laptop: &LaptopWindow) {
    let sp = laptop.global::<ShowPageState>();
    let n = s.show_extras.len();
    let rows: Vec<EpisodeRowData> = s
        .show_extras
        .iter()
        .map(|ex| {
            let thumb = s.posters.peek(&(ex.item.source, ex.item.id.clone()));
            let meta = match ex.duration_ms {
                Some(ms) => format!("{} · {}", ex.kind.label(), format::duration(ms)),
                None => ex.kind.label().to_string(),
            };
            EpisodeRowData {
                rating_key: ex.item.id.as_str().into(),
                num: "".into(),
                title: ex.item.title.as_str().into(),
                meta: meta.into(),
                summary: "".into(),
                progress: 0.0,
                watched: false,
                can_resume: false,
                has_thumb: thumb.is_some(),
                thumb: thumb.cloned().unwrap_or_default(),
                left: "".into(),
            }
        })
        .collect();
    sp.set_episodes(ModelRc::new(VecModel::from(rows)));
    crate::orbit::wheel::loaded(laptop);

    let show_poster = s
        .show_detail
        .as_ref()
        .and_then(|d| s.posters.peek(&(d.item.source, d.item.id.clone())).cloned());
    let summary_line = if n == 1 { "1 video".into() } else { format!("{n} videos") };
    sp.set_season(SeasonColumnData {
        rating_key: "extras".into(),
        name: "Extras".into(),
        meta: summary_line.as_str().into(),
        summary: "".into(),
        progress: 0.0,
        progress_label: "".into(),
        has_poster: show_poster.is_some(),
        poster: show_poster.unwrap_or_default(),
        poster_is_fallback: false,
        fallback_label: "".into(),
    });
    sp.set_season_summary_line(summary_line.into());
    sp.set_next_season_key("".into());
    sp.set_next_season_label("".into());
}

pub(super) fn refresh_show_season_poster(s: &UiState, laptop: &LaptopWindow) {
    let sp = laptop.global::<ShowPageState>();
    let Some(detail) = &s.show_detail else { return };
    let season_key = sp.get_selected_season();
    let Some(sec) = detail.seasons.iter().find(|sec| sec.rating_key == season_key.as_str()) else {
        return;
    };
    let same_as_show = sec.thumb.is_some() && sec.thumb == detail.item.poster;
    let season_poster = if !same_as_show {
        s.posters.peek(&(detail.item.source, sec.rating_key.clone()))
    } else {
        None
    };
    let mut col = sp.get_season();
    if let Some(img) = season_poster {
        col.poster = img.clone();
        col.has_poster = true;
        col.poster_is_fallback = false;
        col.fallback_label = "".into();
    } else if let Some(show_img) = s.posters.peek(&(detail.item.source, detail.item.id.clone())) {
        col.poster = show_img.clone();
        col.has_poster = true;
        col.poster_is_fallback = true;
        col.fallback_label = if sec.index == 0 {
            "SPECIALS".into()
        } else {
            format!("SEASON {}", sec.index).into()
        };
    }
    sp.set_season(col);
}

pub(super) fn on_season_episodes(
    s: &UiState,
    laptop: &LaptopWindow,
    season_key: &str,
    res: Result<Vec<EpisodeInfo>, String>,
) {
    let sp = laptop.global::<ShowPageState>();
    if sp.get_selected_season().as_str() != season_key {
        return;
    }
    let Ok(eps) = res else { return };
    update_season_column(s, laptop, season_key, &eps);
    let len = eps.len();
    let rows: Vec<EpisodeRowData> = eps
        .into_iter()
        .enumerate()
        .map(|(idx, ep)| {
            let dur = ep.duration_ms.unwrap_or(0);
            let off = ep.view_offset_ms.unwrap_or(0);
            let watched = ep.view_count > 0 && off == 0;
            let progress = if dur > 0 && off > 0 { (off as f32 / dur as f32).clamp(0.0, 1.0) } else { 0.0 };
            let is_finale = idx + 1 == len && len > 1 && ep.season_index > 0;
            let meta = if off > 0 && dur > off {
                format!("{} · {} left", format::duration(dur), format::duration(dur - off))
            } else if watched {
                format!("{} · watched", format::duration(dur))
            } else if is_finale {
                format!("{} · season finale", format::duration(dur))
            } else {
                format::duration(dur)
            };
            let num = if ep.season_index == 0 {
                format!("S{}", ep.index)
            } else {
                format!("{:02}", ep.index)
            };
            let thumb = s.posters.peek(&(SourceKind::Plex, ep.rating_key.clone()));
            EpisodeRowData {
                rating_key: ep.rating_key.into(),
                num: num.into(),
                title: ep.title.into(),
                meta: meta.into(),
                summary: ep.summary.unwrap_or_default().into(),
                progress,
                watched,
                can_resume: off > 0,
                has_thumb: thumb.is_some(),
                thumb: thumb.cloned().unwrap_or_default(),
                left: if dur > off && off > 0 { format!("{} left", format::length(dur - off)) } else { String::new() }.into(),
            }
        })
        .collect();
    sp.set_focused_episode(rows.first().cloned().unwrap_or_default());
    sp.set_episodes(ModelRc::new(VecModel::from(rows)));
    crate::orbit::wheel::loaded(laptop);
}

pub(super) fn on_collection_detail(s: &mut UiState, laptop: &LaptopWindow, res: Result<CollectionDetail, String>) {
    let cp = laptop.global::<CollectionPageState>();
    cp.set_loading(false);
    let Ok(detail) = res else { return };
    let hue = s
        .hues
        .get(&(SourceKind::Plex, detail.collection.rating_key.clone()))
        .or_else(|| detail.items.first().and_then(|i| s.hues.get(&(i.source, i.id.clone()))))
        .copied()
        .unwrap_or(tint::DEFAULT);
    cp.set_tint(tint::card_tint(hue, s.effective_theme()));
    cp.set_rating_key(detail.collection.rating_key.as_str().into());
    cp.set_title(detail.collection.title.as_str().into());
    cp.set_meta(format!("{} movies", detail.items.len()).into());
    let watched_count = detail.collection.watched_count.max(
        detail
            .items
            .iter()
            .filter(|i| i.resume_ms.is_none() && detail.watched_keys.contains(&i.id))
            .count() as u32,
    );
    cp.set_progress_text(
        format!("{watched_count} of {} watched", detail.items.len()).into(),
    );
    let col_poster = s
        .posters
        .peek(&(SourceKind::Plex, detail.collection.rating_key.clone()))
        .or_else(|| detail.items.first().and_then(|i| s.posters.peek(&(i.source, i.id.clone()))));
    cp.set_has_poster(col_poster.is_some());
    cp.set_poster(col_poster.cloned().unwrap_or_default());
    cp.set_summary(detail.collection.summary.as_deref().unwrap_or("").into());
    if let Some(k) = &detail.up_next_key {
        cp.set_up_next_key(k.as_str().into());
        let has_resume = detail.items.iter().find(|i| &i.id == k).is_some_and(|i| i.resume_ms.is_some());
        cp.set_up_next_label(if has_resume { "Resume next on TV" } else { "Play next on TV" }.into());
    }
    // GNOME: year range, watched count, the next movie.
    let years: Vec<u32> = detail.items.iter().filter_map(|i| i.extra.year).collect();
    cp.set_years(match (years.iter().min(), years.iter().max()) {
        (Some(a), Some(b)) if a != b => format!("{a}–{b}").into(),
        (Some(a), _) => a.to_string().into(),
        _ => "".into(),
    });
    cp.set_watched_count(watched_count as i32);
    let next = detail.up_next_key.as_ref().and_then(|k| detail.items.iter().find(|i| &i.id == k));
    cp.set_next_title(next.map(|i| i.title.as_str()).unwrap_or("").into());
    cp.set_next_resume(next.is_some_and(|i| i.resume_ms.is_some()));
    if next.is_none() {
        cp.set_up_next_key("".into());
    }
    s.collection_detail = Some(detail);
    rebuild_collection_items(s, laptop);
    cp.set_open(true);
}

/// Googlebook Collection page details: `1965 · 2h 10m · PG` and the summary of one item.
pub fn collection_item_info(key: &str) -> Option<(String, String)> {
    STATE.with_borrow(|s| {
        let item = s.collection_detail.as_ref()?.items.iter().find(|i| i.id == key)?;
        let mut parts: Vec<String> = item.extra.year.iter().map(|y| y.to_string()).collect();
        if let Some(d) = item.duration_ms.filter(|&d| d > 0) {
            parts.push(format::length(d));
        }
        if let Some(r) = &item.extra.content_rating {
            parts.push(r.clone());
        }
        let summary = item.summary.clone().unwrap_or_default();
        Some((parts.join(" · "), summary))
    })
}

pub fn reorder_collection(laptop: &LaptopWindow) {
    STATE.with_borrow(|s| rebuild_collection_items(s, laptop));
}

pub(super) fn rebuild_collection_items(s: &UiState, laptop: &LaptopWindow) {
    let Some(detail) = &s.collection_detail else { return };
    let cp = laptop.global::<CollectionPageState>();
    let order = cp.get_order();
    let hide_watched = cp.get_hide_watched();
    let mut items: Vec<(usize, &MediaItem)> = detail.items.iter().enumerate().collect();
    if hide_watched {
        items.retain(|(_, i)| !detail.watched_keys.contains(&i.id));
    }
    match order.as_str() {
        "release" => items.sort_by_key(|(_, i)| (i.extra.year, i.subtitle.clone())),
        "alpha" => items.sort_by(|(_, a), (_, b)| a.title.cmp(&b.title)),
        _ => {}
    }
    let rows: Vec<CollectionItemData> = items
        .into_iter()
        .map(|(idx, i)| {
            let can_resume = i.resume_ms.is_some();
            let watched = !can_resume && detail.watched_keys.contains(&i.id);
            let status = if can_resume {
                format::time_left(i).unwrap_or_else(|| "In progress".into())
            } else if watched {
                "Watched".into()
            } else {
                "".into()
            };
            let poster = s.posters.peek(&(i.source, i.id.clone()));
            let year = i
                .extra
                .year
                .map(|y| y.to_string())
                .or_else(|| i.subtitle.clone())
                .unwrap_or_default();
            CollectionItemData {
                rating_key: i.id.as_str().into(),
                num: format!("#{}", idx + 1).into(),
                title: i.title.as_str().into(),
                year: year.into(),
                status: status.into(),
                watched,
                can_resume,
                has_poster: poster.is_some(),
                poster: poster.cloned().unwrap_or_default(),
            }
        })
        .collect();
    cp.set_items(ModelRc::new(VecModel::from(rows)));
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

fn format_added_ago(ts: i64) -> String {
    let now = chrono::Utc::now().timestamp();
    let days = ((now - ts).max(0)) / 86_400;
    match days {
        0 => "Added today".into(),
        1 => "Added yesterday".into(),
        n => format!("Added {n} days ago"),
    }
}

fn summary_or_fallback(item: &MediaItem) -> String {
    if let Some(s) = &item.summary
        && !s.trim().is_empty()
    {
        return s.clone();
    }
    let genre = item.extra.genres.first().cloned().unwrap_or_default();
    let cast = item.extra.cast.iter().take(2).cloned().collect::<Vec<_>>().join(", ");
    match (genre.is_empty(), cast.is_empty()) {
        (false, false) => format!("{genre} · with {cast}"),
        (false, true) => genre,
        (true, false) => format!("With {cast}"),
        (true, true) => "No description available.".into(),
    }
}

fn focus_info_for(s: &UiState, item: &MediaItem, is_shelf1: bool, is_tv: bool) -> FocusInfoData {
    let key = (item.source, item.id.clone());
    let hue = s
        .backdrop_hues
        .get(&key)
        .or_else(|| s.hues.get(&key))
        .copied()
        .unwrap_or(tint::DEFAULT);
    let t = tint::card_tint(hue, s.effective_theme());

    let (kicker, meta) = if is_tv {
        if is_shelf1 {
            let fin = s.lib_finish_season.iter().find(|f| f.item.id == item.id);
            let kicker = fin
                .map(|f| format!("{} · Episode {} next", f.season_title, f.watched_episodes + 1))
                .unwrap_or_else(|| "Finish the season".into());
            let mut parts = Vec::new();
            if let Some(f) = fin {
                let left = f.total_episodes.saturating_sub(f.watched_episodes);
                parts.push(format!("{left} {} left", if left == 1 { "episode" } else { "episodes" }));
            }
            if let Some(g) = item.extra.genres.first() {
                parts.push(g.clone());
            }
            if let Some(r) = &item.extra.content_rating {
                parts.push(r.clone());
            }
            if let Some(y) = item.extra.year {
                parts.push(y.to_string());
            }
            (kicker, parts.join(" · "))
        } else {
            let seasons = item.extra.child_count.unwrap_or(1);
            let kicker = format!("Start watching · {seasons} {}", if seasons == 1 { "season" } else { "seasons" });
            let mut parts = Vec::new();
            if let Some(y) = item.extra.year {
                parts.push(y.to_string());
            }
            if let Some(g) = item.extra.genres.first() {
                parts.push(g.clone());
            }
            if let Some(r) = &item.extra.content_rating {
                parts.push(r.clone());
            }
            if let Some(eps) = item.extra.leaf_count {
                parts.push(format!("{eps} episodes"));
            }
            (kicker, parts.join(" · "))
        }
    } else if is_shelf1 {
        let kicker = format::time_left(item).unwrap_or_else(|| "Continue watching".into());
        let mut parts = Vec::new();
        if let Some(y) = item.extra.year {
            parts.push(y.to_string());
        }
        if let Some(g) = item.extra.genres.first() {
            parts.push(g.clone());
        }
        if let Some(d) = item.duration_ms {
            parts.push(format::length(d));
        }
        if let Some(r) = &item.extra.content_rating {
            parts.push(r.clone());
        }
        (kicker, parts.join(" · "))
    } else {
        let kicker = item
            .extra
            .added_at
            .map(format_added_ago)
            .unwrap_or_else(|| "Recently added".into());
        let mut parts = Vec::new();
        if let Some(y) = item.extra.year {
            parts.push(y.to_string());
        }
        if let Some(g) = item.extra.genres.first() {
            parts.push(g.clone());
        }
        if let Some(d) = item.duration_ms {
            parts.push(format::length(d));
        }
        if let Some(r) = &item.extra.content_rating {
            parts.push(r.clone());
        }
        (kicker, parts.join(" · "))
    };

    let (play_label, rp) = if is_tv && is_shelf1 {
        let fin = s
            .lib_finish_season
            .iter()
            .find(|f| f.item.id == item.id || (f.item.source == item.source && f.item.title == item.title));
        let ep = item.episode_label.as_deref().unwrap_or("").trim();
        let label = if item.resume_ms.unwrap_or(0) > 0 {
            if ep.is_empty() { "Resume".into() } else { format!("Resume {ep}") }
        } else if ep.is_empty() {
            "Play".into()
        } else {
            format!("Play {ep}")
        };
        let rp = fin
            .map(|f| {
                crate::orbit::rings::ring_paths(
                    f.total_episodes as usize,
                    f.watched_episodes as usize,
                    52.0,
                    crate::orbit::rings::gap_for_count(f.total_episodes as usize),
                )
            })
            .unwrap_or_else(|| {
                let prog = item.progress().unwrap_or(0.0);
                if prog > 0.0 {
                    let pct = (prog * 100.0).round().clamp(1.0, 100.0) as usize;
                    crate::orbit::rings::ring_paths(100, pct, 52.0, 0.0)
                } else {
                    Default::default()
                }
            });
        (label, rp)
    } else if is_tv {
        let label = if s.orbit_rail_tv == 1 {
            "Play S1 · E1".to_string()
        } else if item.resume_ms.unwrap_or(0) > 0 {
            "Resume".to_string()
        } else {
            "Play".to_string()
        };
        (label, Default::default())
    } else {
        let label = if item.resume_ms.unwrap_or(0) > 0 {
            "Resume".to_string()
        } else {
            "Play".to_string()
        };
        let prog = item.progress().unwrap_or(0.0);
        let rp = if prog > 0.0 {
            let pct = (prog * 100.0).round().clamp(1.0, 100.0) as usize;
            crate::orbit::rings::ring_paths(100, pct, 52.0, 0.0)
        } else {
            Default::default()
        };
        (label, rp)
    };

    let poster = s.posters.peek(&key).cloned();
    let sub_line = if is_tv {
        if is_shelf1 {
            let mut parts: Vec<String> = Vec::new();
            if let Some(ep) = item.episode_label.as_deref().map(str::trim).filter(|e| !e.is_empty()) {
                parts.push(ep.to_string());
            }
            if let Some(sub) = item.subtitle.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                parts.push(sub.to_string());
            }
            let dur_or_left = if item.resume_ms.unwrap_or(0) > 0 {
                format::time_left(item)
            } else {
                item.duration_ms.filter(|&d| d > 0).map(format::length)
            };
            if let Some(d) = dur_or_left {
                parts.push(d);
            }
            if parts.is_empty() {
                String::new()
            } else {
                format!("Up next: {}", parts.join(" · "))
            }
        } else if s.orbit_rail_tv == 1 {
            "Never started".into()
        } else if let Some(y) = item.extra.year {
            format!("Released {y}")
        } else {
            String::new()
        }
    } else if let Some(left) = format::time_left(item) {
        if let Some(pos) = item.resume_ms.filter(|&p| p > 0) {
            format!("Stopped at {} · {left}", format::duration(pos))
        } else {
            left
        }
    } else {
        "Never started".into()
    };

    FocusInfoData {
        rating_key: item.id.as_str().into(),
        kicker: kicker.into(),
        title: item.title.as_str().into(),
        meta: meta.into(),
        summary: summary_or_fallback(item).into(),
        play_label: play_label.into(),
        sub_line: sub_line.into(),
        has_poster: poster.is_some(),
        poster: poster.unwrap_or_default(),
        ring_lit: rp.lit.into(),
        ring_unlit: rp.unlit.into(),
        tint_accent: t.accent,
        tint_poster: t.poster,
        tint_card: t.card,
    }
}

fn apply_focus_item(s: &mut UiState, laptop: &LaptopWindow, item: &MediaItem, is_shelf1: bool, is_tv: bool) {
    apply_focus_text_and_poster(s, laptop, item, is_shelf1, is_tv);
    apply_focus_backdrop(s, laptop, item);
}

fn apply_focus_text_and_poster(s: &mut UiState, laptop: &LaptopWindow, item: &MediaItem, is_shelf1: bool, is_tv: bool) {
    let key = (item.source, item.id.clone());
    s.lib_focused_key = Some(key);
    let ll = laptop.global::<LibraryLanding>();
    ll.set_focus(focus_info_for(s, item, is_shelf1, is_tv));
    let fin = if is_tv && is_shelf1 {
        s.lib_finish_season
            .iter()
            .find(|f| f.item.id == item.id || (f.item.source == item.source && f.item.title == item.title))
    } else {
        None
    };
    let chips: Vec<slint::SharedString> = library_rail::spotlight_chips(item, is_tv)
        .into_iter()
        .map(Into::into)
        .collect();
    ll.set_focus_chips(ModelRc::new(VecModel::from(chips)));
    ll.set_focus_foot(library_rail::spotlight_foot(item, fin, is_tv).into());
}

fn apply_focus_backdrop(s: &mut UiState, laptop: &LaptopWindow, item: &MediaItem) {
    let key = (item.source, item.id.clone());
    let ll = laptop.global::<LibraryLanding>();
    let img = s.backdrops.get(&key).or_else(|| s.posters.get(&key));
    if let Some(img) = img {
        let show_b = !ll.get_backdrop_show_b();
        if show_b {
            ll.set_backdrop_b(img);
        } else {
            ll.set_backdrop_a(img);
        }
        ll.set_backdrop_show_b(show_b);
        ll.set_has_backdrop(true);
    } else {
        ll.set_has_backdrop(false);
    }
    super::set_frost(s, laptop, Some(&key));
}

fn ranked_tiles(s: &UiState, items: &[MediaItem]) -> Vec<RankedTileData> {
    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let key = (item.source, item.id.clone());
            let poster = s.posters.peek(&key);
            RankedTileData {
                rating_key: item.id.as_str().into(),
                rank: (i + 1) as i32,
                title: item.title.as_str().into(),
                has_poster: poster.is_some(),
                poster: poster.cloned().unwrap_or_default(),
                caption: poster_caption(item).into(),
            }
        })
        .collect()
}

/// The line under a poster: the year, plus the season count for a show ("2022 · 2 seasons").
fn poster_caption(item: &MediaItem) -> String {
    let year = item.extra.year.map(|y| y.to_string());
    let seasons = (item.kind == MediaKind::Series)
        .then_some(item.extra.child_count)
        .flatten()
        .map(|n| format!("{n} {}", if n == 1 { "season" } else { "seasons" }));
    [year, seasons].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// GNOME Library (§6.3): Details follow the focused shelf poster (`shelf` 0–2, `cell` in it).
pub fn gnome_focus_shelf(laptop: &LaptopWindow, shelf: usize, cell: usize) {
    STATE.with_borrow_mut(|s| {
        let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
        let items = match shelf {
            0 => &s.lib_shelf1_items,
            1 => &s.lib_shelf2_items,
            _ => &s.lib_shelf3_items,
        };
        let Some(item) = items.get(cell).cloned() else { return };
        if is_tv {
            // focus_info_for reads it: Start watching (1) offers "Play S1 · E1".
            s.orbit_rail_tv = shelf.min(2);
        }
        gnome_focus(s, laptop, item, shelf == 0, is_tv);
    });
}

/// GNOME Browse all (§6.4): Details follow the focused result.
pub fn gnome_focus_browse(laptop: &LaptopWindow, idx: usize) {
    STATE.with_borrow_mut(|s| {
        let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
        let Some(item) = s.orbit_browse_items.get(idx).cloned() else { return };
        if is_tv {
            s.orbit_rail_tv = 2; // Resume / Play
        }
        gnome_focus(s, laptop, item, false, is_tv);
    });
}

/// Googlebook Browse all (§6.5): Details follow the focused result, with its backdrop.
/// Unlike GNOME this keeps the remembered TV shelf (Googlebook Library shows it).
pub fn focus_browse_item(laptop: &LaptopWindow, idx: usize) {
    STATE.with_borrow_mut(|s| {
        let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
        let Some(item) = s.orbit_browse_items.get(idx).cloned() else { return };
        let shelf = s.orbit_rail_tv;
        s.orbit_rail_tv = 2; // Resume / Play, not "Play S1 · E1"
        gnome_focus(s, laptop, item, false, is_tv);
        s.orbit_rail_tv = shelf;
    });
}

fn gnome_focus(s: &mut UiState, laptop: &LaptopWindow, item: MediaItem, is_shelf1: bool, is_tv: bool) {
    apply_focus_item(s, laptop, &item, is_shelf1, is_tv);
    // The backdrop band: on_backdrop re-applies focus when it arrives.
    if let Some(tx) = &s.cmd_tx {
        let _ = tx.send(tvdash_core::events::Command::PrefetchBackdrop(item));
    }
}

/// Watched fraction of the focused Library item (GNOME Details progress bar), 0 when none.
pub fn focused_progress() -> f32 {
    STATE.with_borrow(|s| {
        let Some(key) = &s.lib_focused_key else { return 0.0 };
        s.lib_shelf1_items
            .iter()
            .chain(&s.lib_shelf2_items)
            .chain(&s.lib_shelf3_items)
            .chain(&s.orbit_browse_items)
            .find(|i| (i.source, i.id.clone()) == *key)
            .and_then(MediaItem::progress)
            .unwrap_or(0.0)
    })
}

pub(super) fn rebuild_landing(s: &mut UiState, laptop: &LaptopWindow) {
    let lib = laptop.global::<Library>();
    let ll = laptop.global::<LibraryLanding>();
    let is_tv = lib.get_media_tab() == "tv";

    if is_tv {
        let (s1_items, s1_tiles, s1_title) = if !s.lib_finish_season.is_empty() {
            let items: Vec<MediaItem> = s.lib_finish_season.iter().take(4).map(|f| f.item.clone()).collect();
            let tiles: Vec<Shelf1TileData> = s
                .lib_finish_season
                .iter()
                .take(4)
                .map(|f| {
                    let key = (f.item.source, f.item.id.clone());
                    let art = s.backdrops.peek(&key).or_else(|| s.posters.peek(&key));
                    let left = f.total_episodes.saturating_sub(f.watched_episodes);
                    let frac = if f.total_episodes > 0 {
                        f.watched_episodes as f32 / f.total_episodes as f32
                    } else {
                        0.0
                    };
                    let rp = crate::orbit::rings::ring_paths(
                        f.total_episodes as usize,
                        f.watched_episodes as usize,
                        52.0,
                        crate::orbit::rings::gap_for_count(f.total_episodes as usize),
                    );
                    Shelf1TileData {
                        rating_key: f.item.id.as_str().into(),
                        title: f.item.title.as_str().into(),
                        right_label: format!("{left} left").into(),
                        has_art: art.is_some(),
                        art: art.cloned().unwrap_or_default(),
                        progress: frac,
                        segments: f.total_episodes as i32,
                        watched_segments: f.watched_episodes as i32,
                        ring_lit: rp.lit.into(),
                        ring_unlit: rp.unlit.into(),
                        has_poster: s.posters.peek(&key).is_some(),
                        poster: s.posters.peek(&key).cloned().unwrap_or_default(),
                    }
                })
                .collect();
            (items, tiles, "FINISH THE SEASON")
        } else {
            let items: Vec<MediaItem> = s.lib_continue.iter().take(4).cloned().collect();
            let tiles: Vec<Shelf1TileData> = items
                .iter()
                .map(|item| {
                    let key = (item.source, item.id.clone());
                    let art = s.backdrops.peek(&key).or_else(|| s.posters.peek(&key));
                    let prog = item.progress().unwrap_or(0.0);
                    let rp = if prog > 0.0 {
                        let pct = (prog * 100.0).round().clamp(1.0, 100.0) as usize;
                        crate::orbit::rings::ring_paths(100, pct, 52.0, 0.0)
                    } else {
                        Default::default()
                    };
                    Shelf1TileData {
                        rating_key: item.id.as_str().into(),
                        title: item.title.as_str().into(),
                        right_label: format::time_left(item).unwrap_or_default().into(),
                        has_art: art.is_some(),
                        art: art.cloned().unwrap_or_default(),
                        progress: prog,
                        segments: 0,
                        watched_segments: 0,
                        ring_lit: rp.lit.into(),
                        ring_unlit: rp.unlit.into(),
                        has_poster: s.posters.peek(&key).is_some(),
                        poster: s.posters.peek(&key).cloned().unwrap_or_default(),
                    }
                })
                .collect();
            (items, tiles, "CONTINUE WATCHING")
        };
        let s2_items: Vec<MediaItem> = s.lib_start_watching.iter().take(6).cloned().collect();
        let s2_tiles = ranked_tiles(s, &s2_items);
        let s3_items: Vec<MediaItem> = s.lib_recently_released.iter().take(6).cloned().collect();
        let s3_tiles = ranked_tiles(s, &s3_items);
        ll.set_shelf1_title(s1_title.into());
        ll.set_shelf1_count(format!("{} in progress", s1_tiles.len()).into());
        ll.set_shelf2_title("START WATCHING".into());
        ll.set_shelf2_count("Not started yet · new picks every Monday".into());
        ll.set_shelf3_title("RECENTLY RELEASED".into());
        ll.set_shelf3_count("Newest release dates".into());
        ll.set_shelf1(ModelRc::new(VecModel::from(s1_tiles)));
        ll.set_shelf2(ModelRc::new(VecModel::from(s2_tiles)));
        ll.set_shelf3(ModelRc::new(VecModel::from(s3_tiles)));
        s.lib_shelf1_items = s1_items;
        s.lib_shelf2_items = s2_items;
        s.lib_shelf3_items = s3_items;
    } else {
        let s1_items: Vec<MediaItem> = s.lib_continue.iter().take(4).cloned().collect();
        let s1_tiles: Vec<Shelf1TileData> = s1_items
            .iter()
            .map(|item| {
                let key = (item.source, item.id.clone());
                let art = s.backdrops.peek(&key).or_else(|| s.posters.peek(&key));
                let prog = item.progress().unwrap_or(0.0);
                let rp = if prog > 0.0 {
                    let pct = (prog * 100.0).round().clamp(1.0, 100.0) as usize;
                    crate::orbit::rings::ring_paths(100, pct, 52.0, 0.0)
                } else {
                    Default::default()
                };
                Shelf1TileData {
                    rating_key: item.id.as_str().into(),
                    title: item.title.as_str().into(),
                    right_label: format::time_left(item).unwrap_or_default().into(),
                    has_art: art.is_some(),
                    art: art.cloned().unwrap_or_default(),
                    progress: prog,
                    segments: 0,
                    watched_segments: 0,
                    ring_lit: rp.lit.into(),
                    ring_unlit: rp.unlit.into(),
                    has_poster: s.posters.peek(&key).is_some(),
                    poster: s.posters.peek(&key).cloned().unwrap_or_default(),
                }
            })
            .collect();
        let s2_items: Vec<MediaItem> = if !s.lib_added_week.is_empty() {
            s.lib_added_week.iter().take(6).cloned().collect()
        } else {
            s.lib_recent.iter().take(6).cloned().collect()
        };
        let s2_tiles = ranked_tiles(s, &s2_items);
        let s3_items: Vec<MediaItem> = s.lib_recently_released.iter().take(6).cloned().collect();
        let s3_tiles = ranked_tiles(s, &s3_items);
        ll.set_shelf1_title("CONTINUE WATCHING".into());
        ll.set_shelf1_count(format!("{} in progress", s1_tiles.len()).into());
        ll.set_shelf2_title("RECENTLY ADDED".into());
        ll.set_shelf2_count("Newest first".into());
        ll.set_shelf3_title("RECENTLY RELEASED".into());
        ll.set_shelf3_count("Newest release dates".into());
        ll.set_shelf1(ModelRc::new(VecModel::from(s1_tiles)));
        ll.set_shelf2(ModelRc::new(VecModel::from(s2_tiles)));
        ll.set_shelf3(ModelRc::new(VecModel::from(s3_tiles)));
        s.lib_shelf1_items = s1_items;
        s.lib_shelf2_items = s2_items;
        s.lib_shelf3_items = s3_items;
    }

    // GNOME shows all three shelves as posters; the other UIs fetch what they draw themselves.
    if laptop.global::<crate::Display>().get_dashboard_ui() == "gnome" {
        let missing: Vec<MediaItem> = s
            .lib_shelf1_items
            .iter()
            .chain(&s.lib_shelf2_items)
            .chain(&s.lib_shelf3_items)
            .filter(|i| !s.posters.contains(&(i.source, i.id.clone())))
            .cloned()
            .collect();
        if !missing.is_empty()
            && let Some(tx) = &s.cmd_tx
        {
            let _ = tx.send(tvdash_core::events::Command::FetchPosters(missing));
        }
    }

    if let Some(first) = s.lib_shelf1_items.first().cloned() {
        apply_focus_item(s, laptop, &first, true, is_tv);
    } else if let Some(first) = s.lib_shelf2_items.first().cloned() {
        apply_focus_item(s, laptop, &first, false, is_tv);
    } else {
        let total = s.lib_total_count as usize;
        let t = tint::card_tint(tint::DEFAULT, s.effective_theme());
        ll.set_focus(FocusInfoData {
            rating_key: Default::default(),
            kicker: "LIBRARY".into(),
            title: "Nothing in progress".into(),
            meta: format!("{total} titles available").into(),
            summary: "Pick Browse all above to explore everything in your library.".into(),
            play_label: Default::default(),
            sub_line: Default::default(),
            poster: Default::default(),
            has_poster: false,
            ring_lit: Default::default(),
            ring_unlit: Default::default(),
            tint_accent: t.accent,
            tint_poster: t.poster,
            tint_card: t.card,
        });
        ll.set_has_backdrop(false);
    }

    let ui = laptop.global::<crate::Display>().get_dashboard_ui();
    if matches!(ui.as_str(), "orbit" | "float" | "metro" | "googlebook") {
        rebuild_orbit_rail(s, laptop, is_tv);
    }
}

/// Googlebook Library (§6.4): the details bar follows the focused grid poster.
pub fn focus_orbit_cell(laptop: &LaptopWindow, cell: usize) {
    STATE.with_borrow_mut(|s| {
        let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
        let shelf_idx = if is_tv { s.orbit_rail_tv } else { s.orbit_rail_movies }.min(2);
        let Some(item) = s.orbit_rail_items[shelf_idx].get(cell).cloned() else { return };
        if is_tv {
            s.orbit_cell_tv[shelf_idx] = cell;
        } else {
            s.orbit_cell_movies[shelf_idx] = cell;
        }
        apply_focus_text_and_poster(s, laptop, &item, shelf_idx == 0, is_tv);
    });
}

/// Googlebook Library: watched fraction of each poster in the current shelf (-1 = none),
/// and the remembered cell of that shelf.
pub fn orbit_grid_progress(laptop: &LaptopWindow) -> (Vec<f32>, usize) {
    STATE.with_borrow(|s| {
        let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
        let shelf_idx = if is_tv { s.orbit_rail_tv } else { s.orbit_rail_movies }.min(2);
        let cell = if is_tv { s.orbit_cell_tv[shelf_idx] } else { s.orbit_cell_movies[shelf_idx] };
        let progress = s.orbit_rail_items[shelf_idx]
            .iter()
            .map(|i| i.progress().filter(|&p| p > 0.0).unwrap_or(-1.0))
            .collect();
        (progress, cell)
    })
}

fn build_orbit_grid(s: &UiState, is_tv: bool, shelf_idx: usize) -> Vec<RailGridItem> {
    let items = &s.orbit_rail_items[shelf_idx.min(2)];
    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let key = (item.source, item.id.clone());
            let poster = s.posters.peek(&key).cloned();
            let (meta, ring_lit, ring_unlit, badge) = if is_tv {
                match shelf_idx {
                    0 => {
                        if let Some(entry) = s.orbit_tv_cw.get(i) {
                            (entry.meta.clone(), entry.ring_lit.clone(), entry.ring_unlit.clone(), 0)
                        } else {
                            (String::new(), String::new(), String::new(), 0)
                        }
                    }
                    1 => {
                        let seasons = item.extra.child_count.unwrap_or(1);
                        let meta = format!("{seasons} {}", if seasons == 1 { "season" } else { "seasons" });
                        (meta, String::new(), String::new(), (i + 1) as i32)
                    }
                    _ => {
                        let meta = item.extra.year.map(|y| y.to_string()).unwrap_or_default();
                        (meta, String::new(), String::new(), 0)
                    }
                }
            } else {
                let meta = library_rail::movie_meta(item);
                let prog = item.progress().unwrap_or(0.0);
                let (lit, unlit) = if (shelf_idx == 0 || shelf_idx == 2) && prog > 0.0 {
                    let pct = (prog * 100.0).round().clamp(1.0, 100.0) as usize;
                    let rp = crate::orbit::rings::ring_paths(100, pct, 52.0, 0.0);
                    (rp.lit, rp.unlit)
                } else {
                    (String::new(), String::new())
                };
                (meta, lit, unlit, 0)
            };
            RailGridItem {
                rating_key: item.id.as_str().into(),
                title: item.title.as_str().into(),
                meta: meta.into(),
                has_poster: poster.is_some(),
                poster: poster.unwrap_or_default(),
                ring_lit: ring_lit.into(),
                ring_unlit: ring_unlit.into(),
                badge,
            }
        })
        .collect()
}

fn rebuild_orbit_rail(s: &mut UiState, laptop: &LaptopWindow, is_tv: bool) {
    let ll = laptop.global::<LibraryLanding>();
    let limit = shelf_cap(laptop);
    if is_tv {
        s.orbit_tv_cw = library_rail::tv_continue(&s.lib_continue, &s.lib_finish_season, 52.0, limit);
        let s0: Vec<MediaItem> = s.orbit_tv_cw.iter().take(limit).map(|e| e.item.clone()).collect();
        let s1: Vec<MediaItem> = s.lib_start_watching.iter().take(limit).cloned().collect();
        let s2: Vec<MediaItem> = s.lib_recently_released.iter().take(limit).cloned().collect();
        s.orbit_rail_items = [s0, s1, s2];
        if laptop.global::<crate::Display>().get_dashboard_ui() == "float" {
            super::float_library::ask_shows(s);
        }
    } else {
        s.orbit_tv_cw.clear();
        let s0: Vec<MediaItem> = s.lib_continue.iter().take(limit).cloned().collect();
        let s1: Vec<MediaItem> = if !s.lib_added_week.is_empty() {
            s.lib_added_week.iter().take(limit).cloned().collect()
        } else {
            s.lib_recent.iter().take(limit).cloned().collect()
        };
        let s2: Vec<MediaItem> = s.lib_recently_released.iter().take(limit).cloned().collect();
        s.orbit_rail_items = [s0, s1, s2];
    }

    let rail = library_rail::rail_for(
        is_tv,
        s.orbit_rail_items[0].len(),
        s.orbit_rail_items[1].len(),
        s.orbit_rail_items[2].len(),
    );
    let rail_rows: Vec<RailShelfData> = rail
        .iter()
        .map(|r| RailShelfData {
            title: r.title.into(),
            count: r.count as i32,
            enabled: r.enabled,
        })
        .collect();
    ll.set_rail(ModelRc::new(VecModel::from(rail_rows)));

    let remembered = if is_tv { s.orbit_rail_tv } else { s.orbit_rail_movies };
    let shelf_idx = if rail.get(remembered).is_some_and(|r| r.enabled) {
        remembered
    } else {
        library_rail::default_rail_idx(&rail)
    };
    if is_tv {
        s.orbit_rail_tv = shelf_idx;
    } else {
        s.orbit_rail_movies = shelf_idx;
    }
    ll.set_rail_idx(shelf_idx as i32);

    let shelf = &rail[shelf_idx];
    ll.set_grid_header(format!("{} · {}", shelf.title.to_ascii_uppercase(), shelf.note).into());
    let grid = build_orbit_grid(s, is_tv, shelf_idx);
    ll.set_grid(ModelRc::new(VecModel::from(grid)));

    let cell_idx = if is_tv {
        s.orbit_cell_tv[shelf_idx]
    } else {
        s.orbit_cell_movies[shelf_idx]
    }
    .min(s.orbit_rail_items[shelf_idx].len().saturating_sub(1));
    if let Some(item) = s.orbit_rail_items[shelf_idx].get(cell_idx).cloned() {
        apply_focus_item(s, laptop, &item, shelf_idx == 0, is_tv);
    } else {
        ll.set_focus_chips(ModelRc::default());
        ll.set_focus_foot("".into());
    }
}

pub fn select_orbit_rail_shelf(laptop: &LaptopWindow, shelf_idx: usize) {
    STATE.with_borrow_mut(|s| {
        let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
        let shelf_idx = shelf_idx.min(2);
        let ll = laptop.global::<LibraryLanding>();
        let rail = library_rail::rail_for(
            is_tv,
            s.orbit_rail_items[0].len(),
            s.orbit_rail_items[1].len(),
            s.orbit_rail_items[2].len(),
        );
        if !rail.get(shelf_idx).is_some_and(|r| r.enabled) {
            return;
        }
        if is_tv {
            s.orbit_rail_tv = shelf_idx;
        } else {
            s.orbit_rail_movies = shelf_idx;
        }
        ll.set_rail_idx(shelf_idx as i32);
        let shelf = &rail[shelf_idx];
        ll.set_grid_header(format!("{} · {}", shelf.title.to_ascii_uppercase(), shelf.note).into());
        let grid = build_orbit_grid(s, is_tv, shelf_idx);
        ll.set_grid(ModelRc::new(VecModel::from(grid)));
        let cell_idx = if is_tv {
            s.orbit_cell_tv[shelf_idx]
        } else {
            s.orbit_cell_movies[shelf_idx]
        }
        .min(s.orbit_rail_items[shelf_idx].len().saturating_sub(1));
        if let Some(item) = s.orbit_rail_items[shelf_idx].get(cell_idx).cloned() {
            apply_focus_item(s, laptop, &item, shelf_idx == 0, is_tv);
        }
    });
}

pub fn activate_orbit_grid(laptop: &LaptopWindow, cell_idx: usize) {
    let item = STATE.with_borrow(|s| {
        let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
        let shelf_idx = if is_tv { s.orbit_rail_tv } else { s.orbit_rail_movies }.min(2);
        s.orbit_rail_items[shelf_idx].get(cell_idx).cloned()
    });
    if let Some(it) = item {
        let lib = laptop.global::<Library>();
        if it.kind == MediaKind::Movie {
            lib.invoke_open_movie(it.id.into());
        } else {
            lib.invoke_open_show(it.id.into());
        }
    }
}

pub fn orbit_remembered_cell(laptop: &LaptopWindow) -> usize {
    STATE.with_borrow(|s| {
        let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
        let shelf_idx = if is_tv { s.orbit_rail_tv } else { s.orbit_rail_movies }.min(2);
        let cell = if is_tv {
            s.orbit_cell_tv[shelf_idx]
        } else {
            s.orbit_cell_movies[shelf_idx]
        };
        cell.min(s.orbit_rail_items[shelf_idx].len().saturating_sub(1))
    })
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
    // The landing shelves (GNOME shows all three as posters).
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

/// Orbit helper: compute the first bubble rect index (after sub-tabs, enabled chips, and buttons).
fn orbit_bubble_base(ll: &LibraryLanding, is_tv: bool, grid_len: usize) -> usize {
    let rail_n = ll.get_rail().iter().filter(|r| r.enabled).count();
    let btn_n = if grid_len == 0 {
        0
    } else if is_tv {
        2
    } else if ll.get_focus().play_label == "Resume" {
        3
    } else {
        2
    };
    4 + rail_n + btn_n
}

/// Debounce (300 ms) Library focus → FocusBackdrop + FocusInfo update and neighbor prefetch.
/// In Orbit Spotlight, the spotlight text and poster update immediately; the backdrop uses the 300 ms settle.
pub fn on_library_focus_changed(
    laptop: &LaptopWindow,
    tile_idx: i32,
    prefetch: impl Fn(MediaItem) + Clone + 'static,
) {
    thread_local! {
        static BD_TIMER: RefCell<Option<slint::Timer>> = const { RefCell::new(None) };
    }
    if tile_idx < 4 {
        return;
    }
    let ui = laptop.global::<crate::Display>().get_dashboard_ui();
    if matches!(ui.as_str(), "orbit" | "metro") {
        let is_metro = ui == "metro";
        STATE.with_borrow_mut(|s| {
            let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
            let ll = laptop.global::<LibraryLanding>();
            let shelf_idx = if is_tv { s.orbit_rail_tv } else { s.orbit_rail_movies }.min(2);
            let grid_len = s.orbit_rail_items[shelf_idx].len();
            let rail_cnt = ll.get_rail().iter().filter(|r| r.enabled).count();
            let grid_base = if is_metro {
                4 + rail_cnt
            } else {
                orbit_bubble_base(&ll, is_tv, grid_len)
            };
            let t = tile_idx as usize;
            if t < grid_base {
                return;
            }
            let cell = t - grid_base;
            if let Some(it) = s.orbit_rail_items[shelf_idx].get(cell).cloned() {
                if is_tv {
                    s.orbit_cell_tv[shelf_idx] = cell;
                } else {
                    s.orbit_cell_movies[shelf_idx] = cell;
                }
                apply_focus_text_and_poster(s, laptop, &it, shelf_idx == 0, is_tv);
            }
        });
    }
    let weak = laptop.as_weak();
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::SingleShot, Duration::from_millis(300), move || {
        let Some(laptop) = weak.upgrade() else { return };
        let to_prefetch: Vec<MediaItem> = STATE.with_borrow_mut(|s| {
            let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
            let ui = laptop.global::<crate::Display>().get_dashboard_ui();
            if matches!(ui.as_str(), "orbit" | "metro") {
                let ll = laptop.global::<LibraryLanding>();
                let shelf_idx = if is_tv { s.orbit_rail_tv } else { s.orbit_rail_movies }.min(2);
                let items = &s.orbit_rail_items[shelf_idx];
                let rail_cnt = ll.get_rail().iter().filter(|r| r.enabled).count();
                let grid_base = if ui == "metro" {
                    4 + rail_cnt
                } else {
                    orbit_bubble_base(&ll, is_tv, items.len())
                };
                let t = tile_idx as usize;
                if t < grid_base {
                    return Vec::new();
                }
                let cell = t - grid_base;
                let Some(it) = items.get(cell).cloned() else {
                    return Vec::new();
                };
                if is_tv {
                    s.orbit_cell_tv[shelf_idx] = cell;
                } else {
                    s.orbit_cell_movies[shelf_idx] = cell;
                }
                let mut neighbors = Vec::new();
                if cell > 0 {
                    neighbors.extend(items.get(cell - 1).cloned());
                }
                neighbors.extend(items.get(cell + 1).cloned());
                apply_focus_backdrop(s, &laptop, &it);
                let mut out = Vec::new();
                if !s.backdrops.contains(&(it.source, it.id.clone())) {
                    out.push(it);
                }
                for n in neighbors {
                    if !s.backdrops.contains(&(n.source, n.id.clone())) {
                        out.push(n);
                    }
                }
                return out;
            }
            let idx = (tile_idx - 4) as usize;
            let s1_len = s.lib_shelf1_items.len();
            let s2_len = s.lib_shelf2_items.len();
            let (item, is_shelf1, neighbors) = if idx < s1_len {
                let it = s.lib_shelf1_items.get(idx).cloned();
                let mut nb = Vec::new();
                if idx > 0 {
                    nb.extend(s.lib_shelf1_items.get(idx - 1).cloned());
                }
                nb.extend(s.lib_shelf1_items.get(idx + 1).cloned());
                (it, true, nb)
            } else if idx < s1_len + s2_len {
                let j = idx - s1_len;
                let it = s.lib_shelf2_items.get(j).cloned();
                let mut nb = Vec::new();
                if j > 0 {
                    nb.extend(s.lib_shelf2_items.get(j - 1).cloned());
                }
                nb.extend(s.lib_shelf2_items.get(j + 1).cloned());
                (it, false, nb)
            } else {
                let k = idx - s1_len - s2_len;
                let it = s.lib_shelf3_items.get(k).cloned();
                let mut nb = Vec::new();
                if k > 0 {
                    nb.extend(s.lib_shelf3_items.get(k - 1).cloned());
                }
                nb.extend(s.lib_shelf3_items.get(k + 1).cloned());
                (it, false, nb)
            };
            let mut out = Vec::new();
            if let Some(it) = item {
                apply_focus_item(s, &laptop, &it, is_shelf1, is_tv);
                if !s.backdrops.contains(&(it.source, it.id.clone())) {
                    out.push(it);
                }
            }
            for n in neighbors {
                if !s.backdrops.contains(&(n.source, n.id.clone())) {
                    out.push(n);
                }
            }
            out
        });
        for it in to_prefetch {
            prefetch(it);
        }
    });
    BD_TIMER.with_borrow_mut(|slot| *slot = Some(timer));
}

pub(super) fn on_backdrop(
    s: &mut UiState,
    laptop: &LaptopWindow,
    source: SourceKind,
    item_id: String,
    image: &RgbaImage,
) {
    let key = (source, item_id);
    let hue = tint::poster_hue(image);
    let img = to_image(image);
    let frost_img = to_image(&crate::float::frost::blur_backdrop(image));
    s.backdrop_hues.insert(key.clone(), hue);
    s.frost_backdrops.insert(key.clone(), frost_img);
    let evicted = s.backdrops.insert(key.clone(), img.clone());
    // A previous hover can finish downloading after the pointer has moved on.
    let browse = laptop.global::<crate::Browse>();
    if browse.get_preview_key().as_str() == key.1 {
        browse.set_preview_art(img.clone());
    }
    for k in &evicted {
        s.backdrop_hues.remove(k);
    }
    s.forget_images(Vec::new(), evicted, Vec::new());
    super::home::refresh_tv_card(s, laptop);

    let ll = laptop.global::<LibraryLanding>();
    let shelf1 = ll.get_shelf1();
    for i in 0..shelf1.row_count() {
        if let Some(mut row) = shelf1.row_data(i)
            && row.rating_key.as_str() == key.1
        {
            row.has_art = true;
            row.art = img.clone();
            shelf1.set_row_data(i, row);
        }
    }

    if s.lib_focused_key.as_ref() == Some(&key) {
        let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
        if let Some(it) = s.lib_shelf1_items.iter().find(|i| (i.source, i.id.clone()) == key).cloned() {
            apply_focus_item(s, laptop, &it, true, is_tv);
        } else if let Some(it) = s.lib_shelf2_items.iter().find(|i| (i.source, i.id.clone()) == key).cloned() {
            apply_focus_item(s, laptop, &it, false, is_tv);
        } else if let Some(it) = s.lib_shelf3_items.iter().find(|i| (i.source, i.id.clone()) == key).cloned() {
            apply_focus_item(s, laptop, &it, false, is_tv);
        } else if let Some((si, it)) = s
            .orbit_rail_items
            .iter()
            .enumerate()
            .find_map(|(si, items)| items.iter().find(|i| (i.source, i.id.clone()) == key).map(|i| (si, i.clone())))
        {
            apply_focus_item(s, laptop, &it, si == 0, is_tv);
        }
    }

    let sp = laptop.global::<ShowPageState>();
    if sp.get_open() && sp.get_rating_key().as_str() == key.1.as_str() {
        sp.set_has_backdrop(true);
        sp.set_backdrop(img);
        super::set_frost(s, laptop, Some(&key));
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

pub fn missing_browse_posters() -> Vec<MediaItem> {
    STATE.with_borrow(|s| {
        s.lib_browse
            .iter()
            .filter(|i| !s.posters.contains(&(i.source, i.id.clone())))
            .cloned()
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::{browse_sort_key, matches_letter};

    #[test]
    fn browse_sort_and_letter_ignore_articles() {
        let mut titles = ["Zorro", "The Matrix", "alpha", "300", "A Quiet Place", "An Education", "1917"];
        titles.sort_by_key(|t| browse_sort_key(t));
        assert_eq!(titles, ["300", "1917", "alpha", "An Education", "The Matrix", "A Quiet Place", "Zorro"]);

        assert!(matches_letter("The Matrix", "M"));
        assert!(!matches_letter("The Matrix", "T"));
        assert!(matches_letter("A Quiet Place", "Q"));
        assert!(matches_letter("An Education", "E"));
        assert!(matches_letter("300", "#"));

        let mut picks = ["The Zoo", "10 Things", "2 Fast", "alien", "Brave"];
        picks.sort_by_key(|t| browse_sort_key(t));
        assert_eq!(picks, ["2 Fast", "10 Things", "alien", "Brave", "The Zoo"]);
    }
}
