//! Browse all: letters, sort order and the pages of titles.

use std::cell::RefCell;
use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode};
use tvdash_core::Command;
use tvdash_core::models::{MediaItem, MediaKind, SourceKind};

use crate::bridge::home::cards_for;
use crate::bridge::{UiState, STATE, full_art};
use crate::{Browse, LaptopWindow, Library};
use super::info;

pub(super) fn filter_items(items: Vec<MediaItem>, filter: &str) -> Vec<MediaItem> {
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

pub(in crate::bridge) fn matches_letter(title: &str, letter: &str) -> bool {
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

pub(in crate::bridge) fn browse_sort_key(title: &str) -> (u8, String) {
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

pub(in crate::bridge) fn format_count(n: usize) -> String {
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

pub(in crate::bridge) fn rebuild_browse(s: &mut UiState, laptop: &LaptopWindow) {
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
    if letter.is_empty() {
        items.truncate(10);
    }
    s.lib_browse = items;
    s.lib_browse_cards.set_vec(cards_for(s, &s.lib_browse));
    crate::bridge::browse::rebuild(s, laptop);
}

/// Filter Browse All by starting letter (`""`, `"#"`, or `"A"`..`"Z"`).
pub fn set_browse_letter(laptop: &LaptopWindow, letter: &str) {
    let lib = laptop.global::<Library>();
    let next = if lib.get_browse_letter().as_str() == letter { "" } else { letter };
    lib.set_browse_letter(next.into());
    lib.set_selected_index(-1);
    STATE.with_borrow_mut(|s| rebuild_browse(s, laptop));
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
    let uses_browse = info(laptop).browse;
    STATE.with_borrow_mut(|s| {
        let (letter, sort_str, genre) = if uses_browse {
            let idx = if movies { s.browse_letter_movies } else { s.browse_letter_tv };
            let ch = crate::bridge::browse::LETTERS.get(idx).copied().unwrap_or("All");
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

/// Rest on a title this long before its backdrop shows.
const ART_AFTER: Duration = Duration::from_millis(250);

thread_local! {
    static NEXT_ART: RefCell<(String, Timer)> = RefCell::default();
}

/// `Browse.preview-art` follows title `idx` of Browse all once focus rests on it. `None`: no title,
/// no art. Safe to call on every sync: during a bridge update it's left to the next one.
pub fn follow_browse(laptop: &LaptopWindow, idx: Option<usize>) {
    let item = STATE.with(|cell| {
        // Showing it changes the caches.
        let s = cell.try_borrow_mut().ok()?;
        Some(idx.and_then(|i| s.lib_browse.get(i).cloned()))
    });
    let Some(item) = item else { return };
    let browse = laptop.global::<Browse>();
    let Some(item) = item else {
        NEXT_ART.with_borrow(|(_, timer)| timer.stop());
        browse.set_preview_key("".into());
        browse.set_preview_art(Default::default());
        return;
    };
    full_art::rest_on(laptop, &item);
    let shown = browse.get_preview_key();
    if shown.is_empty() {
        show_browse_art(laptop, &item);
        return;
    }
    NEXT_ART.with_borrow_mut(|(next, timer)| {
        if shown == item.id {
            timer.stop();
            return;
        }
        if timer.running() && *next == item.id {
            return;
        }
        next.clone_from(&item.id);
        let weak = laptop.as_weak();
        timer.start(TimerMode::SingleShot, ART_AFTER, move || {
            if let Some(l) = weak.upgrade() {
                show_browse_art(&l, &item);
            }
        });
    });
}

/// The last title's art stays until this one's arrives (`on_backdrop`).
fn show_browse_art(laptop: &LaptopWindow, item: &MediaItem) {
    let key = (item.source, item.id.clone());
    let browse = laptop.global::<Browse>();
    browse.set_preview_key(item.id.as_str().into());
    STATE.with_borrow_mut(|s| {
        let normal = s.backdrops.get(&key);
        if normal.is_none() && let Some(tx) = &s.cmd_tx {
            let _ = tx.send(Command::PrefetchBackdrop(item.clone()));
        }
        if let Some(art) = s.full_art.get(&key).or(normal) {
            browse.set_preview_art(art);
        } else if item.extra.art.is_none() && item.poster.is_none() {
            browse.set_preview_art(Default::default());
        }
    });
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
