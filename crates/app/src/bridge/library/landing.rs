//! The Library's shelves, and the rail in Orbit and Float.

use slint::{ComponentHandle, ModelRc, VecModel};
use tvdash_core::models::{MediaItem, MediaKind};

use crate::bridge::{library_rail, UiState, STATE};
use crate::{
    format, tint, FocusInfoData, LaptopWindow, Library, LibraryLanding, RailGridItem, RailShelfData, RankedTileData,
    Shelf1TileData,
};
use super::{apply_focus_item, info};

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

pub(in crate::bridge) fn rebuild_landing(s: &mut UiState, laptop: &LaptopWindow) {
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
                    let rp = crate::bridge::rings::ring_paths(
                        f.total_episodes as usize,
                        f.watched_episodes as usize,
                        52.0,
                        crate::bridge::rings::gap_for_count(f.total_episodes as usize),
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
                        crate::bridge::rings::ring_paths(100, pct, 52.0, 0.0)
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
                    crate::bridge::rings::ring_paths(100, pct, 52.0, 0.0)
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
            tint_poster: t.poster,
            tint_card: t.card,
        });
        ll.set_has_backdrop(false);
    }

    if info(laptop).rail {
        rebuild_rail(s, laptop, is_tv);
    }
}

fn build_rail_grid(s: &UiState, is_tv: bool, shelf_idx: usize) -> Vec<RailGridItem> {
    let items = &s.rail_items[shelf_idx.min(2)];
    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let key = (item.source, item.id.clone());
            let poster = s.posters.peek(&key).cloned();
            let (meta, ring_lit, ring_unlit, badge) = if is_tv {
                match shelf_idx {
                    0 => {
                        if let Some(entry) = s.rail_continue.get(i) {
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
                    let rp = crate::bridge::rings::ring_paths(100, pct, 52.0, 0.0);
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

fn rebuild_rail(s: &mut UiState, laptop: &LaptopWindow, is_tv: bool) {
    let ll = laptop.global::<LibraryLanding>();
    let info = info(laptop);
    let limit = info.shelf;
    if is_tv {
        s.rail_continue = library_rail::tv_continue(&s.lib_continue, &s.lib_finish_season, 52.0, limit);
        let s0: Vec<MediaItem> = s.rail_continue.iter().take(limit).map(|e| e.item.clone()).collect();
        let s1: Vec<MediaItem> = s.lib_start_watching.iter().take(limit).cloned().collect();
        let s2: Vec<MediaItem> = s.lib_recently_released.iter().take(limit).cloned().collect();
        s.rail_items = [s0, s1, s2];
        if info.episode_counts {
            crate::bridge::float_library::ask_shows(s);
        }
    } else {
        s.rail_continue.clear();
        let s0: Vec<MediaItem> = s.lib_continue.iter().take(limit).cloned().collect();
        let s1: Vec<MediaItem> = if !s.lib_added_week.is_empty() {
            s.lib_added_week.iter().take(limit).cloned().collect()
        } else {
            s.lib_recent.iter().take(limit).cloned().collect()
        };
        let s2: Vec<MediaItem> = s.lib_recently_released.iter().take(limit).cloned().collect();
        s.rail_items = [s0, s1, s2];
    }

    let rail = library_rail::rail_for(
        is_tv,
        s.rail_items[0].len(),
        s.rail_items[1].len(),
        s.rail_items[2].len(),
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

    let remembered = if is_tv { s.rail_tv } else { s.rail_movies };
    let shelf_idx = if rail.get(remembered).is_some_and(|r| r.enabled) {
        remembered
    } else {
        library_rail::default_rail_idx(&rail)
    };
    if is_tv {
        s.rail_tv = shelf_idx;
    } else {
        s.rail_movies = shelf_idx;
    }
    ll.set_rail_idx(shelf_idx as i32);

    let shelf = &rail[shelf_idx];
    ll.set_grid_header(format!("{} · {}", shelf.title.to_ascii_uppercase(), shelf.note).into());
    let grid = build_rail_grid(s, is_tv, shelf_idx);
    ll.set_grid(ModelRc::new(VecModel::from(grid)));

    let cell_idx = if is_tv {
        s.cell_tv[shelf_idx]
    } else {
        s.cell_movies[shelf_idx]
    }
    .min(s.rail_items[shelf_idx].len().saturating_sub(1));
    if let Some(item) = s.rail_items[shelf_idx].get(cell_idx).cloned() {
        apply_focus_item(s, laptop, &item, shelf_idx == 0, is_tv);
    } else {
        ll.set_focus_chips(ModelRc::default());
        ll.set_focus_foot("".into());
    }
}

pub fn select_rail_shelf(laptop: &LaptopWindow, shelf_idx: usize) {
    STATE.with_borrow_mut(|s| {
        let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
        let shelf_idx = shelf_idx.min(2);
        let ll = laptop.global::<LibraryLanding>();
        let rail = library_rail::rail_for(
            is_tv,
            s.rail_items[0].len(),
            s.rail_items[1].len(),
            s.rail_items[2].len(),
        );
        if !rail.get(shelf_idx).is_some_and(|r| r.enabled) {
            return;
        }
        if is_tv {
            s.rail_tv = shelf_idx;
        } else {
            s.rail_movies = shelf_idx;
        }
        ll.set_rail_idx(shelf_idx as i32);
        let shelf = &rail[shelf_idx];
        ll.set_grid_header(format!("{} · {}", shelf.title.to_ascii_uppercase(), shelf.note).into());
        let grid = build_rail_grid(s, is_tv, shelf_idx);
        ll.set_grid(ModelRc::new(VecModel::from(grid)));
        let cell_idx = if is_tv {
            s.cell_tv[shelf_idx]
        } else {
            s.cell_movies[shelf_idx]
        }
        .min(s.rail_items[shelf_idx].len().saturating_sub(1));
        if let Some(item) = s.rail_items[shelf_idx].get(cell_idx).cloned() {
            apply_focus_item(s, laptop, &item, shelf_idx == 0, is_tv);
        }
    });
}

pub fn activate_orbit_grid(laptop: &LaptopWindow, cell_idx: usize) {
    let item = STATE.with_borrow(|s| {
        let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
        let shelf_idx = if is_tv { s.rail_tv } else { s.rail_movies }.min(2);
        s.rail_items[shelf_idx].get(cell_idx).cloned()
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
