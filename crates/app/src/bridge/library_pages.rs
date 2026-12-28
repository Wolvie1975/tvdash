//! What Float's and Windows' Library and Browse all need from the app state (docs/float-dock §5). The
//! pages are in `src/float/library.rs` and `browse.rs`, and in `src/windows/library.rs`. The readers return `None` while the state is busy.

use slint::{ComponentHandle, Image};
use tvdash_core::Command;
use tvdash_core::models::{MediaItem, MediaKind, SourceKind};

use super::{STATE, UiState};
use crate::{LaptopWindow, Library};

/// A title on a shelf or in Browse all.
#[derive(Clone)]
pub struct Title {
    pub item: MediaItem,
    /// The show an episode belongs to, once loaded.
    pub show: Option<MediaItem>,
    pub poster: Option<Image>,
}

/// Episodes watched and in all, of a show or of the show an episode belongs to.
pub fn episodes(t: &Title) -> Option<(u32, u32)> {
    let show = match t.item.kind {
        MediaKind::Series => &t.item,
        _ => t.show.as_ref()?,
    };
    let total = show.extra.leaf_count.filter(|n| *n > 0)?;
    Some((show.extra.viewed_leaf_count.unwrap_or(0).min(total), total))
}

pub fn started(i: &MediaItem) -> bool {
    i.resume_ms.unwrap_or(0) > 0
}

/// The bar on a poster: time for movies, episodes for shows. 0 hides it.
pub fn bar(t: &Title) -> f32 {
    if t.item.kind == MediaKind::Movie {
        return if started(&t.item) { t.item.progress().unwrap_or(0.0) } else { 0.0 };
    }
    episodes(t).filter(|(seen, total)| seen < total).map_or(0.0, |(seen, total)| seen as f32 / total as f32)
}

pub fn watched(t: &Title) -> bool {
    if t.item.kind == MediaKind::Movie {
        return !started(&t.item) && t.item.extra.view_count.unwrap_or(0) > 0;
    }
    episodes(t).is_some_and(|(seen, total)| seen == total)
}

pub struct Shelves {
    pub total: String,
    pub tv: bool,
    /// The selected shelf (0–2) and the titles on each.
    pub shelf: usize,
    pub counts: [usize; 3],
    /// The title last focused on this shelf.
    pub cell: usize,
    pub titles: Vec<Title>,
}

fn is_tv(laptop: &LaptopWindow) -> bool {
    laptop.global::<Library>().get_media_tab() == "tv"
}

/// Right after switching between Movies and TV Series the old tab's shelves are still there.
fn fits(item: &MediaItem, tv: bool) -> bool {
    (item.kind != MediaKind::Movie) == tv
}

pub(super) fn title(s: &UiState, item: &MediaItem) -> Title {
    Title {
        item: item.clone(),
        show: item.extra.show_key.as_ref().and_then(|k| s.lib_shows.get(k)).cloned(),
        poster: s.posters.peek(&(item.source, item.id.clone())).cloned(),
    }
}

pub fn shelves(laptop: &LaptopWindow) -> Option<Shelves> {
    STATE.with(|cell| {
        let s = cell.try_borrow().ok()?;
        let tv = is_tv(laptop);
        let counts: [usize; 3] =
            std::array::from_fn(|i| s.rail_items[i].iter().filter(|it| fits(it, tv)).count());
        let shelf = if tv { s.rail_tv } else { s.rail_movies }.min(2);
        // The remembered shelf is empty: the first one that isn't.
        let shelf = if counts[shelf] > 0 { shelf } else { counts.iter().position(|n| *n > 0).unwrap_or(shelf) };
        Some(Shelves {
            total: super::library::format_count(s.lib_total_count as usize),
            tv,
            shelf,
            counts,
            cell: if tv { s.cell_tv[shelf] } else { s.cell_movies[shelf] },
            titles: s.rail_items[shelf].iter().filter(|it| fits(it, tv)).map(|it| title(&s, it)).collect(),
        })
    })
}

pub fn remember_cell(laptop: &LaptopWindow, shelf: usize, cell: usize) {
    let tv = is_tv(laptop);
    STATE.with(|c| {
        if let Ok(mut s) = c.try_borrow_mut() {
            let cells = if tv { &mut s.cell_tv } else { &mut s.cell_movies };
            cells[shelf.min(2)] = cell;
        }
    });
}

/// Browse all's titles: the 10 picks, or one letter.
pub fn browse(laptop: &LaptopWindow) -> Option<Vec<Title>> {
    let tv = is_tv(laptop);
    STATE.with(|cell| {
        let s = cell.try_borrow().ok()?;
        Some(s.browse_items.iter().filter(|it| fits(it, tv)).map(|it| title(&s, it)).collect())
    })
}

/// Browse all opens on All, without the titles of the last visit. The letter counts only come with
/// All, so changing between Movies and TV Series starts there too.
pub fn reset_browse() {
    STATE.with_borrow_mut(|s| {
        (s.browse_letter_movies, s.browse_letter_tv) = (0, 0);
        s.browse_letter_counts.clear();
    });
    clear_browse();
}

/// Without the titles of the last letter, while the next one loads.
pub fn clear_browse() {
    STATE.with_borrow_mut(|s| {
        s.browse_current_items.clear();
        s.browse_current_total = 0;
        s.browse_items.clear();
        s.browse_cards.set_vec(Vec::new());
    });
}

/// Load the current letter now.
pub fn load_browse(laptop: &LaptopWindow) {
    if let Some(cmd) = super::request_browse(laptop) {
        send(cmd);
    }
}

pub fn send(cmd: Command) {
    STATE.with(|cell| {
        if let Ok(s) = cell.try_borrow()
            && let Some(tx) = &s.cmd_tx
        {
            let _ = tx.send(cmd);
        }
    });
}

/// The backdrop of a title. `Some(None)`: not loaded. `ask` fetches it, also at the display's size,
/// and those of its neighbours.
pub fn art(laptop: &LaptopWindow, item: &MediaItem, near: &[MediaItem], ask: bool) -> Option<Option<Image>> {
    let key = |i: &MediaItem| (i.source, i.id.clone());
    STATE.with(|cell| {
        let mut s = cell.try_borrow_mut().ok()?;
        let s = &mut *s;
        let img = s.full_art.get(&key(item)).or_else(|| s.backdrops.get(&key(item)));
        if ask && let Some(tx) = &s.cmd_tx {
            for i in std::iter::once(item).chain(near).filter(|i| !s.backdrops.contains(&key(i))) {
                let _ = tx.send(Command::PrefetchBackdrop(i.clone()));
            }
            s.full_art.ask(laptop, item, Some(tx));
        }
        Some(img)
    })
}

/// Ask for the shows of the episodes in Continue watching, when one of them is new.
pub(super) fn ask_shows(s: &mut UiState) {
    let pairs: Vec<(String, String)> = s.rail_items[0]
        .iter()
        .filter(|i| i.source == SourceKind::Plex)
        .filter_map(|i| Some((i.extra.show_key.clone()?, i.id.clone())))
        .collect();
    if pairs.is_empty() || pairs == s.lib_shows_asked {
        return;
    }
    if let Some(tx) = &s.cmd_tx {
        let _ = tx.send(Command::LoadShows(pairs.iter().map(|(show, _)| show.clone()).collect()));
    }
    s.lib_shows_asked = pairs;
}
