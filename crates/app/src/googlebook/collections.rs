//! Googlebook Collections (spec §6.8, board GbookColl1) and the Collection page (§6.9,
//! board GbookColPage3). Data: `Library.collections` for the grid and
//! `CollectionPageState` (loaded in release order) for the details pane and the timeline.
//!
//! Collections targets: `col:<i>`, `col:open`.
//! Collection page targets: `back` (shell), `dec:<i>`, `item:<i>`, `cp:play`.

use std::cell::RefCell;
use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::Target;
use crate::focus::Rect;
use crate::{CollectionPageState, GbColItem, GbColls, GbDecade, GnomeNav, LaptopWindow, Library};

// ── Collections grid ─────────────────────────────────────────────────
const GRID_X: f32 = 232.0;
const GRID_Y: f32 = 210.0;
const COL_DX: f32 = 225.0;
const ROW_DY: f32 = 344.0;
const POSTER_W: f32 = 180.0;
const POSTER_H: f32 = 270.0;
/// Rows of five that fit.
pub const GRID_ROWS: usize = 2;
const OPEN: Rect = Rect { x: 1396.0, y: 861.0, w: 258.0, h: 76.0 };
/// The details pane lists this many titles, then `+ n more`.
pub const PREVIEW_TITLES: usize = 4;

// ── Collection page ──────────────────────────────────────────────────
const DEC_X: f32 = 700.0;
const DEC_Y: f32 = 150.0;
const DEC_W: f32 = 85.0;
const DEC_DX: f32 = 97.0;
const DEC_H: f32 = 64.0;
const CARD_X: f32 = 840.0;
const CARD_Y: f32 = 262.0;
const CARD_W: f32 = 640.0;
const CARD_H: f32 = 88.0;
const STOP_DY: f32 = 108.0;
/// Timeline stops on screen at once.
pub const STOPS: usize = 7;
const PLAY: Rect = Rect { x: 1540.0, y: 733.0, w: 117.0, h: 68.0 };

thread_local! {
    /// The collection key the details pane asked for (debounced like GNOME).
    static PREVIEWED: RefCell<String> = RefCell::new(String::new());
    /// (collection, item count) last laid out on the Collection page: a change re-focuses.
    static SEEN: RefCell<(String, usize)> = RefCell::new(Default::default());
}

/// The year of a collection row (`"1962"`, or a subtitle starting with one).
pub fn year_of(s: &str) -> Option<u32> {
    let digits: String = s.chars().take(4).collect();
    (digits.len() == 4 && digits.chars().all(|c| c.is_ascii_digit())).then(|| digits.parse().ok()).flatten()
}

/// Decades with movies in them, in order: (decade start, count, index of the first item).
pub fn decades(years: &[Option<u32>]) -> Vec<(u32, usize, usize)> {
    let mut out: Vec<(u32, usize, usize)> = Vec::new();
    for (i, y) in years.iter().enumerate() {
        let Some(y) = y else { continue };
        let d = y / 10 * 10;
        match out.iter_mut().find(|(dd, ..)| *dd == d) {
            Some(e) => e.1 += 1,
            None => out.push((d, 1, i)),
        }
    }
    out.sort_by_key(|e| e.0);
    out
}

/// Keep `sel` in a window of `rows` starting at `first`.
pub fn keep_visible(first: usize, sel: usize, n: usize, rows: usize) -> usize {
    let first = if sel < first { sel } else if sel >= first + rows { sel + 1 - rows } else { first };
    first.min(n.saturating_sub(rows))
}

/// `25 movies · 1962–2021 · 3 watched`.
pub fn summary_line(count: usize, years: &str, watched: i32) -> String {
    let mut parts = vec![format!("{count} {}", if count == 1 { "movie" } else { "movies" })];
    if !years.is_empty() {
        parts.push(years.to_string());
    }
    parts.push(format!("{watched} watched"));
    parts.join(" · ")
}

fn poster_rect(i: usize, first_row: usize) -> Rect {
    let row = (i / 5) as f32 - first_row as f32;
    Rect { x: GRID_X + (i % 5) as f32 * COL_DX, y: GRID_Y + row * ROW_DY, w: POSTER_W, h: POSTER_H }
}

fn card_rect(i: usize, first: usize) -> Rect {
    Rect { x: CARD_X, y: CARD_Y + (i as f32 - first as f32) * STOP_DY, w: CARD_W, h: CARD_H }
}

fn dec_rect(i: usize) -> Rect {
    Rect { x: DEC_X + i as f32 * DEC_DX, y: DEC_Y, w: DEC_W, h: DEC_H }
}

/// Load the focused collection into `CollectionPageState` after a short pause, so arrowing
/// across the grid doesn't load every collection on the way.
fn preview(laptop: &LaptopWindow, key: String) {
    let cp = laptop.global::<CollectionPageState>();
    let asked = PREVIEWED.with_borrow_mut(|p| std::mem::replace(p, key.clone()) == key);
    if cp.get_rating_key() == key.as_str() || (asked && cp.get_loading()) {
        return;
    }
    let weak = laptop.as_weak();
    slint::Timer::single_shot(Duration::from_millis(250), move || {
        let Some(l) = weak.upgrade() else { return };
        let still = PREVIEWED.with_borrow(|p| *p == key) && l.global::<crate::TvUi>().get_screen() == "collections";
        if still {
            l.global::<GnomeNav>().invoke_preview_collection(key.into());
        }
    });
}

/// Collections grid: fill `GbColls`; targets and the start (the selected poster).
pub fn sync_grid(laptop: &LaptopWindow, focused: &str) -> (Vec<Target>, String) {
    let gc = laptop.global::<GbColls>();
    let cols = laptop.global::<Library>().get_collections();
    let n = cols.row_count();
    let mut sel = gc.get_selected().max(0) as usize;
    if let Some(i) = focused.strip_prefix("col:").and_then(|s| s.parse::<usize>().ok()) {
        sel = i;
    }
    let sel = sel.min(n.saturating_sub(1));
    let first_row = keep_visible(gc.get_first_row().max(0) as usize, sel / 5, n.div_ceil(5), GRID_ROWS);
    gc.set_selected(sel as i32);
    gc.set_first_row(first_row as i32);
    let shown = n.saturating_sub(first_row * 5).min(GRID_ROWS * 5);
    gc.set_note(
        if n > shown { format!("{shown} of {n} collections · A–Z") } else { format!("{n} {} · A–Z", if n == 1 { "collection" } else { "collections" }) }
            .into(),
    );

    let mut t: Vec<Target> = (0..n).map(|i| Target { id: format!("col:{i}"), rect: poster_rect(i, first_row) }).collect();
    if let Some(card) = cols.row_data(sel) {
        preview(laptop, card.rating_key.to_string());
        t.push(Target { id: "col:open".into(), rect: OPEN });
        // The details pane: first titles once this collection has loaded.
        let cp = laptop.global::<CollectionPageState>();
        let loaded = cp.get_rating_key() == card.rating_key && !cp.get_loading();
        let items = cp.get_items();
        let titles: Vec<slint::SharedString> = if loaded {
            (0..items.row_count().min(PREVIEW_TITLES))
                .filter_map(|i| items.row_data(i))
                .map(|it| if it.year.is_empty() { it.title } else { format!("{} · {}", it.title, it.year).into() })
                .collect()
        } else {
            Vec::new()
        };
        gc.set_loaded(loaded);
        gc.set_more(if loaded && items.row_count() > PREVIEW_TITLES { (items.row_count() - PREVIEW_TITLES) as i32 } else { 0 });
        gc.set_line(
            if loaded {
                summary_line(items.row_count(), &cp.get_years(), cp.get_watched_count())
            } else {
                format!("{} {}", card.child_count, if card.child_count == 1 { "movie" } else { "movies" })
            }
            .into(),
        );
        gc.set_titles(ModelRc::new(VecModel::from(titles)));
    }
    (t, format!("col:{sel}"))
}

pub fn grid_on_focus(id: &str) -> bool {
    id.starts_with("col:") && id != "col:open"
}

pub fn grid_activate(laptop: &LaptopWindow, id: &str) {
    let lib = laptop.global::<Library>();
    let sel = if id == "col:open" {
        laptop.global::<GbColls>().get_selected().max(0) as usize
    } else if let Some(i) = id.strip_prefix("col:").and_then(|s| s.parse::<usize>().ok()) {
        i
    } else {
        return;
    };
    if let Some(c) = lib.get_collections().row_data(sel) {
        lib.invoke_open_collection(c.rating_key);
    }
}

/// Collection page: fill `GbColls`' page half; targets and the start (first unwatched).
pub fn sync_page(laptop: &LaptopWindow, focused: &str) -> (Vec<Target>, String) {
    let cp = laptop.global::<CollectionPageState>();
    let gc = laptop.global::<GbColls>();
    if cp.get_loading() || cp.get_title().is_empty() {
        return (Vec::new(), "back".into());
    }
    let items = cp.get_items();
    let n = items.row_count();
    let rows: Vec<crate::CollectionItemData> = (0..n).filter_map(|i| items.row_data(i)).collect();
    let years: Vec<Option<u32>> = rows.iter().map(|r| year_of(&r.year)).collect();
    let decs = decades(&years);

    // First unwatched in release order (the shared up-next, else the first not watched).
    let start = rows
        .iter()
        .position(|r| !cp.get_up_next_key().is_empty() && r.rating_key == cp.get_up_next_key())
        .or_else(|| rows.iter().position(|r| !r.watched))
        .unwrap_or(0);

    let seen = (cp.get_rating_key().to_string(), n);
    let changed = SEEN.with_borrow_mut(|s| std::mem::replace(s, seen.clone()) != seen);
    let mut first = gc.get_item_first().max(0) as usize;
    let mut sel = gc.get_item_sel().max(0) as usize;
    if changed {
        sel = start;
        first = keep_visible(start.saturating_sub(STOPS / 2), start, n, STOPS);
    }
    if let Some(i) = focused.strip_prefix("item:").and_then(|s| s.parse::<usize>().ok()) {
        sel = i;
    }
    let sel = sel.min(n.saturating_sub(1));
    first = keep_visible(first, sel, n, STOPS);
    gc.set_item_first(first as i32);
    gc.set_item_sel(sel as i32);

    let cur_decade = years.get(sel).copied().flatten().map(|y| y / 10 * 10);
    gc.set_decades(ModelRc::new(VecModel::from(
        decs.iter()
            .map(|&(d, count, _)| GbDecade { label: format!("{d}s").into(), count: count as i32, current: Some(d) == cur_decade })
            .collect::<Vec<_>>(),
    )));
    gc.set_items(ModelRc::new(VecModel::from(
        rows.iter()
            .enumerate()
            .map(|(i, r)| GbColItem {
                key: r.rating_key.clone(),
                title: r.title.clone(),
                // A year pill only where the year changes from the stop above.
                year: if i > 0 && rows[i - 1].year == r.year { "".into() } else { r.year.clone() },
                watched: r.watched,
                poster: r.poster.clone(),
                has_poster: r.has_poster,
            })
            .collect::<Vec<_>>(),
    )));
    gc.set_page_line(summary_line(n, &cp.get_years(), cp.get_watched_count()).into());
    if let Some(r) = rows.get(sel) {
        let (meta, summary) = crate::bridge::library::collection_item_info(&r.rating_key).unwrap_or_default();
        gc.set_detail_meta(meta.into());
        gc.set_detail_summary(summary.into());
    }

    let mut t: Vec<Target> = (0..decs.len()).map(|i| Target { id: format!("dec:{i}"), rect: dec_rect(i) }).collect();
    t.extend((0..n).map(|i| Target { id: format!("item:{i}"), rect: card_rect(i, first) }));
    if n > 0 {
        t.push(Target { id: "cp:play".into(), rect: PLAY });
    }
    (t, format!("item:{start}"))
}

pub fn page_on_focus(id: &str) -> bool {
    id.starts_with("item:")
}

/// OK on a Collection page target; returns an id to move focus to (decade jumps).
pub fn page_activate(laptop: &LaptopWindow, id: &str) -> Option<String> {
    let cp = laptop.global::<CollectionPageState>();
    let gc = laptop.global::<GbColls>();
    if id == "cp:play" {
        if let Some(r) = cp.get_items().row_data(gc.get_item_sel().max(0) as usize) {
            cp.invoke_play_item(r.rating_key, r.can_resume);
        }
    } else if let Some(i) = id.strip_prefix("dec:").and_then(|s| s.parse::<usize>().ok()) {
        let items = cp.get_items();
        let years: Vec<Option<u32>> = (0..items.row_count()).filter_map(|j| items.row_data(j)).map(|r| year_of(&r.year)).collect();
        if let Some(&(_, _, first_item)) = decades(&years).get(i) {
            // Jump: the decade's first movie at the top of the timeline.
            gc.set_item_first(keep_visible(first_item, first_item, years.len(), STOPS) as i32);
            gc.set_item_sel(first_item as i32);
            return Some(format!("item:{first_item}"));
        }
    } else if let Some(i) = id.strip_prefix("item:").and_then(|s| s.parse::<usize>().ok())
        && let Some(r) = cp.get_items().row_data(i)
    {
        laptop.global::<Library>().invoke_open_movie(r.rating_key);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decades_count_and_point_at_first_movie() {
        let years = [Some(1962), Some(1963), None, Some(1971), Some(1965), Some(2021)];
        assert_eq!(decades(&years), vec![(1960, 3, 0), (1970, 1, 3), (2020, 1, 5)]);
        assert!(decades(&[]).is_empty());
    }

    #[test]
    fn year_parse() {
        assert_eq!(year_of("1962"), Some(1962));
        assert_eq!(year_of("2021 · Part 2"), Some(2021));
        assert_eq!(year_of("Part 2"), None);
    }

    #[test]
    fn summary_reads_like_the_board() {
        assert_eq!(summary_line(25, "1962–2021", 3), "25 movies · 1962–2021 · 3 watched");
        assert_eq!(summary_line(1, "", 0), "1 movie · 0 watched");
    }

    #[test]
    fn geometry_matches_boards() {
        assert_eq!(poster_rect(6, 0), Rect { x: 457.0, y: 554.0, w: 180.0, h: 270.0 });
        assert_eq!(card_rect(3, 0).y, 586.0);
        assert_eq!(dec_rect(6).x, 1282.0);
        assert_eq!(keep_visible(0, 9, 25, STOPS), 3);
    }
}
