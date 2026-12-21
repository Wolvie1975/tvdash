//! Googlebook Library (spec §6.4, boards GbookLib3 / GbookLibTV): shelf panel on the left
//! (Movies | TV Series, the shelves, Browse all), a 5 × 2 grid of arched posters, and a
//! details bar under it. Data is the shared shelf rail (`LibraryLanding.rail` / `grid`,
//! the same three shelves Orbit, Float and Metro show).
//!
//! Targets: `lib:movies`, `lib:tv`, `shelf:<i>`, `shelf:browse`, `poster:<i>`, `lib:play`.

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::Target;
use crate::focus::Rect;
use crate::{GbLibPoster, GbLibrary, GbShelf, LaptopWindow, Library, LibraryLanding};

const TOGGLE_Y: f32 = 172.0;
const TOGGLE_H: f32 = 60.0;
const MOVIES: Rect = Rect { x: 254.0, y: TOGGLE_Y, w: 164.0, h: TOGGLE_H };
const TV: Rect = Rect { x: 425.0, y: TOGGLE_Y, w: 164.0, h: TOGGLE_H };
const SHELF_X: f32 = 254.0;
const SHELF_Y: f32 = 256.0;
const SHELF_W: f32 = 336.0;
const SHELF_H: f32 = 72.0;
const SHELF_PITCH: f32 = 78.0;
const GRID_X: f32 = 652.0;
const GRID_Y: f32 = 150.0;
const POSTER_W: f32 = 200.0;
const POSTER_H: f32 = 300.0;
const COL_PITCH: f32 = 243.0;
const ROW_PITCH: f32 = 336.0;
/// 5 × 2 posters.
pub const GRID_MAX: usize = 10;
const PLAY: Rect = Rect { x: 1616.0, y: 892.0, w: 172.0, h: 76.0 };

/// "Continue Watching" → "Continue watching" (the shared rail titles are in title case).
pub fn sentence_case(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    for (i, word) in title.split(' ').enumerate() {
        if i > 0 {
            out.push(' ');
            out.push_str(&word.to_lowercase());
        } else {
            out.push_str(word);
        }
    }
    out
}

/// The details bar's meta line: the item's meta, then the kicker when it says something
/// specific (`1h 12m left`, `Season 2 · Episode 5 next`), not just the shelf name.
pub fn details_meta(meta: &str, kicker: &str) -> String {
    let generic = matches!(kicker, "" | "Continue watching" | "Recently added" | "Finish the season")
        || kicker.starts_with("Start watching")
        || kicker.starts_with("Added ");
    match (meta.is_empty(), generic) {
        (_, true) => meta.to_string(),
        (true, false) => kicker.to_string(),
        (false, false) => format!("{meta} · {kicker}"),
    }
}

pub fn poster_rect(i: usize) -> Rect {
    Rect {
        x: GRID_X + (i % 5) as f32 * COL_PITCH,
        y: GRID_Y + (i / 5) as f32 * ROW_PITCH,
        w: POSTER_W,
        h: POSTER_H,
    }
}

fn shelf_rect(i: usize) -> Rect {
    Rect { x: SHELF_X, y: SHELF_Y + i as f32 * SHELF_PITCH, w: SHELF_W, h: SHELF_H }
}

/// Fill `GbLibrary` and return the page's targets and the one to start on
/// (the remembered poster of the current shelf).
pub fn sync(laptop: &LaptopWindow, entering: bool) -> (Vec<Target>, Option<String>) {
    let ll = laptop.global::<LibraryLanding>();
    let lib = laptop.global::<Library>();
    let gl = laptop.global::<GbLibrary>();

    // Switching to Googlebook while the library was already loaded: fill the shared rail.
    if entering && ll.get_rail().row_count() == 0 {
        crate::bridge::set_media_tab(laptop, &lib.get_media_tab());
    }

    let rail = ll.get_rail();
    let shelves: Vec<GbShelf> = (0..rail.row_count())
        .filter_map(|i| rail.row_data(i))
        .map(|r| GbShelf { title: sentence_case(&r.title).into(), count: r.count, enabled: r.enabled })
        .collect();
    let rail_idx = ll.get_rail_idx().max(0) as usize;

    let grid = ll.get_grid();
    let (progress, cell) = crate::bridge::library::orbit_grid_progress(laptop);
    let posters: Vec<GbLibPoster> = (0..grid.row_count().min(GRID_MAX))
        .filter_map(|i| grid.row_data(i))
        .enumerate()
        .map(|(i, g)| GbLibPoster {
            key: g.rating_key,
            title: g.title,
            poster: g.poster,
            has_poster: g.has_poster,
            progress: progress.get(i).copied().unwrap_or(-1.0),
            badge: if g.badge > 0 { g.badge.to_string().into() } else { "".into() },
        })
        .collect();

    let focus = ll.get_focus();
    gl.set_meta(details_meta(&focus.meta, &focus.kicker).into());

    let mut t = vec![
        Target { id: "lib:movies".into(), rect: MOVIES },
        Target { id: "lib:tv".into(), rect: TV },
    ];
    for (i, s) in shelves.iter().enumerate() {
        if s.enabled {
            t.push(Target { id: format!("shelf:{i}"), rect: shelf_rect(i) });
        }
    }
    t.push(Target { id: "shelf:browse".into(), rect: shelf_rect(shelves.len()) });
    for i in 0..posters.len() {
        t.push(Target { id: format!("poster:{i}"), rect: poster_rect(i) });
    }
    if !posters.is_empty() && !focus.rating_key.is_empty() {
        t.push(Target { id: "lib:play".into(), rect: PLAY });
    }

    let first = if posters.is_empty() {
        shelves.iter().position(|s| s.enabled).map(|i| format!("shelf:{i}")).or(Some("shelf:browse".into()))
    } else {
        Some(format!("poster:{}", cell.min(posters.len() - 1)))
    };

    gl.set_browse_row(shelves.len() as i32);
    gl.set_shelves(ModelRc::new(VecModel::from(shelves)));
    gl.set_selected(rail_idx as i32);
    gl.set_posters(ModelRc::new(VecModel::from(posters)));
    (t, first)
}

/// Focus moved on the Library page: a shelf row selects its shelf; a poster fills the
/// details bar. Returns true when the page needs a resync (the grid changed).
pub fn on_focus(laptop: &LaptopWindow, id: &str) -> bool {
    let ll = laptop.global::<LibraryLanding>();
    if let Some(i) = id.strip_prefix("shelf:").and_then(|s| s.parse::<i32>().ok()) {
        if i != ll.get_rail_idx() {
            ll.invoke_rail_selected(i);
            return true;
        }
    } else if let Some(i) = id.strip_prefix("poster:").and_then(|s| s.parse::<usize>().ok()) {
        crate::bridge::library::focus_orbit_cell(laptop, i);
        return true;
    }
    false
}

/// OK on a Library target. Returns an id to move focus to, if any.
pub fn activate(laptop: &LaptopWindow, id: &str) -> Option<String> {
    let lib = laptop.global::<Library>();
    let ll = laptop.global::<LibraryLanding>();
    match id {
        "lib:movies" => lib.invoke_set_media_tab("movies".into()),
        "lib:tv" => lib.invoke_set_media_tab("tv".into()),
        "shelf:browse" => lib.invoke_set_browse_all(true),
        "lib:play" => {
            let key = ll.get_focus().rating_key;
            if !key.is_empty() {
                lib.invoke_play_key(key, true);
            }
        }
        _ => {
            if id.starts_with("shelf:") {
                // OK on a shelf: into its grid, on the remembered poster.
                let (_, cell) = crate::bridge::library::orbit_grid_progress(laptop);
                let n = ll.get_grid().row_count().min(GRID_MAX);
                return (n > 0).then(|| format!("poster:{}", cell.min(n - 1)));
            }
            if let Some(i) = id.strip_prefix("poster:").and_then(|s| s.parse::<i32>().ok()) {
                ll.invoke_grid_activated(i);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shelf_titles_in_sentence_case() {
        assert_eq!(sentence_case("Continue Watching"), "Continue watching");
        assert_eq!(sentence_case("Recently Released"), "Recently released");
        assert_eq!(sentence_case("Browse"), "Browse");
    }

    #[test]
    fn details_meta_adds_specific_kickers_only() {
        assert_eq!(details_meta("2024 · Sci-fi · 2h 46m · PG-13", "1h 12m left"), "2024 · Sci-fi · 2h 46m · PG-13 · 1h 12m left");
        assert_eq!(details_meta("2024 · Drama", "Recently added"), "2024 · Drama");
        assert_eq!(details_meta("2022 · Drama", "Start watching · 2 seasons"), "2022 · Drama");
        assert_eq!(details_meta("", "Season 2 · Episode 5 next"), "Season 2 · Episode 5 next");
    }

    #[test]
    fn grid_matches_board() {
        assert_eq!(poster_rect(0), Rect { x: 652.0, y: 150.0, w: 200.0, h: 300.0 });
        assert_eq!(poster_rect(4).x, 1624.0);
        assert_eq!(poster_rect(5), Rect { x: 652.0, y: 486.0, w: 200.0, h: 300.0 });
    }
}
