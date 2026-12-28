//! What the Library says about the title that has focus.

use std::cell::RefCell;
use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, VecModel};
use tvdash_core::models::{MediaItem, RgbaImage, SourceKind};

use crate::bridge::{library_rail, to_image, UiState, STATE};
use crate::{dashboards, format, tint, words, FocusInfoData, LaptopWindow, Library, LibraryLanding, ShowPageState};
use super::info;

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
            if ep.is_empty() { words::RESUME.into() } else { format!("{} {ep}", words::RESUME) }
        } else if ep.is_empty() {
            words::PLAY.into()
        } else {
            format!("Play {ep}")
        };
        let rp = fin
            .map(|f| {
                crate::bridge::rings::ring_paths(
                    f.total_episodes as usize,
                    f.watched_episodes as usize,
                    52.0,
                    crate::bridge::rings::gap_for_count(f.total_episodes as usize),
                )
            })
            .unwrap_or_else(|| {
                let prog = item.progress().unwrap_or(0.0);
                if prog > 0.0 {
                    let pct = (prog * 100.0).round().clamp(1.0, 100.0) as usize;
                    crate::bridge::rings::ring_paths(100, pct, 52.0, 0.0)
                } else {
                    Default::default()
                }
            });
        (label, rp)
    } else if is_tv {
        let label = if s.rail_tv == 1 {
            "Play S1 · E1".to_string()
        } else if item.resume_ms.unwrap_or(0) > 0 {
            words::RESUME.to_string()
        } else {
            words::PLAY.to_string()
        };
        (label, Default::default())
    } else {
        let label = if item.resume_ms.unwrap_or(0) > 0 {
            words::RESUME.to_string()
        } else {
            words::PLAY.to_string()
        };
        let prog = item.progress().unwrap_or(0.0);
        let rp = if prog > 0.0 {
            let pct = (prog * 100.0).round().clamp(1.0, 100.0) as usize;
            crate::bridge::rings::ring_paths(100, pct, 52.0, 0.0)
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
        } else if s.rail_tv == 1 {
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
        tint_poster: t.poster,
        tint_card: t.card,
    }
}

pub(super) fn apply_focus_item(s: &mut UiState, laptop: &LaptopWindow, item: &MediaItem, is_shelf1: bool, is_tv: bool) {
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
    if dashboards::current(laptop).library_backdrop() {
        s.full_art.ask(laptop, item, s.cmd_tx.as_ref());
    }
    let img = s.full_art.get(&key).or_else(|| s.backdrops.get(&key)).or_else(|| s.posters.get(&key));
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
    if info(laptop).rail {
        STATE.with_borrow_mut(|s| {
            let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
            let shelf_idx = if is_tv { s.rail_tv } else { s.rail_movies }.min(2);
            let cell = (tile_idx - 4) as usize;
            if let Some(it) = s.rail_items[shelf_idx].get(cell).cloned() {
                if is_tv {
                    s.cell_tv[shelf_idx] = cell;
                } else {
                    s.cell_movies[shelf_idx] = cell;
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
            if info(&laptop).rail {
                let shelf_idx = if is_tv { s.rail_tv } else { s.rail_movies }.min(2);
                let items = &s.rail_items[shelf_idx];
                let cell = (tile_idx - 4) as usize;
                let Some(it) = items.get(cell).cloned() else {
                    return Vec::new();
                };
                if is_tv {
                    s.cell_tv[shelf_idx] = cell;
                } else {
                    s.cell_movies[shelf_idx] = cell;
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

pub(in crate::bridge) fn on_backdrop(
    s: &mut UiState,
    laptop: &LaptopWindow,
    source: SourceKind,
    item_id: String,
    image: &RgbaImage,
) {
    let key = (source, item_id);
    let hue = tint::poster_hue(image);
    let img = to_image(image);
    s.backdrop_hues.insert(key.clone(), hue);
    let evicted = s.backdrops.insert(key.clone(), img.clone());
    // A previous hover can finish downloading after the pointer has moved on.
    let browse = laptop.global::<crate::Browse>();
    if browse.get_preview_key().as_str() == key.1 {
        browse.set_preview_art(s.full_art.get(&key).unwrap_or_else(|| img.clone()));
    }
    for k in &evicted {
        s.backdrop_hues.remove(k);
    }
    s.forget_images(Vec::new(), evicted, Vec::new());
    crate::bridge::home::refresh_tv_card(s, laptop);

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
            .rail_items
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
        sp.set_backdrop(s.full_art.get(&key).unwrap_or(img));
    }
}
