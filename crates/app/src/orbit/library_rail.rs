//! Pure data helpers for the Orbit Library landing shelf rail (Concept 2C).

use std::collections::HashSet;

use tvdash_core::models::{FinishSeasonItem, MediaItem, MediaKind};

use super::rings::{gap_for_count, ring_paths};
use crate::format;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RailShelf {
    pub title: &'static str,
    pub note: &'static str,
    pub count: usize,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct TvContinueEntry {
    pub item: MediaItem,
    pub ring_lit: String,
    pub ring_unlit: String,
    pub meta: String,
    pub finish_total: Option<u32>,
    pub finish_watched: Option<u32>,
    pub season_title: Option<String>,
}

pub const SHELF_LIMIT: usize = 10;

/// Build the three rail shelves for Movies or TV Series. The counts are of shelves already cut to
/// their UI's length.
pub fn rail_for(is_tv: bool, cw: usize, mid: usize, rel: usize) -> Vec<RailShelf> {
    if is_tv {
        vec![
            RailShelf {
                title: "Continue Watching",
                note: "rings = episodes this season",
                count: cw,
                enabled: cw > 0,
            },
            RailShelf {
                title: "Start Watching",
                note: "new picks every Monday",
                count: mid,
                enabled: mid > 0,
            },
            RailShelf {
                title: "Recently Released",
                note: "newest release dates",
                count: rel,
                enabled: rel > 0,
            },
        ]
    } else {
        vec![
            RailShelf {
                title: "Continue Watching",
                note: "rings = progress",
                count: cw,
                enabled: cw > 0,
            },
            RailShelf {
                title: "Recently Added",
                note: "newest first",
                count: mid,
                enabled: mid > 0,
            },
            RailShelf {
                title: "Recently Released",
                note: "newest release dates",
                count: rel,
                enabled: rel > 0,
            },
        ]
    }
}

/// First enabled shelf index, or 0 if all shelves are empty.
pub fn default_rail_idx(rail: &[RailShelf]) -> usize {
    rail.iter().position(|s| s.enabled).unwrap_or(0)
}

/// Build up to `limit` TV Continue Watching entries (one per show) with season-segment or episode-% rings.
pub fn tv_continue(
    continue_items: &[MediaItem],
    finish_season: &[FinishSeasonItem],
    radius: f32,
    limit: usize,
) -> Vec<TvContinueEntry> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in continue_items {
        if item.kind == MediaKind::Movie {
            continue;
        }
        let show_key = (item.source, item.title.to_ascii_lowercase());
        if !seen.insert(show_key) {
            continue;
        }
        let fin = finish_season
            .iter()
            .find(|f| f.item.id == item.id || (f.item.source == item.source && f.item.title == item.title));
        let rp = if let Some(f) = fin {
            ring_paths(
                f.total_episodes as usize,
                f.watched_episodes as usize,
                radius,
                gap_for_count(f.total_episodes as usize),
            )
        } else {
            let prog = item.progress().unwrap_or(0.0);
            if prog > 0.0 {
                let pct = (prog * 100.0).round().clamp(1.0, 100.0) as usize;
                ring_paths(100, pct, radius, 0.0)
            } else {
                ring_paths(1, 0, radius, 0.0)
            }
        };
        let meta = tv_continue_meta(item, fin);
        out.push(TvContinueEntry {
            item: item.clone(),
            ring_lit: rp.lit,
            ring_unlit: rp.unlit,
            meta,
            finish_total: fin.map(|f| f.total_episodes),
            finish_watched: fin.map(|f| f.watched_episodes),
            season_title: fin.map(|f| f.season_title.clone()),
        });
        if out.len() >= limit {
            break;
        }
    }
    out
}

/// Meta line under a TV Continue Watching poster.
pub fn tv_continue_meta(item: &MediaItem, fin: Option<&FinishSeasonItem>) -> String {
    let ep = item.episode_label.as_deref().unwrap_or("").trim();
    let base = if item.resume_ms.unwrap_or(0) > 0 {
        match (ep.is_empty(), format::time_left(item)) {
            (false, Some(left)) => format!("{ep} · {left}"),
            (true, Some(left)) => left,
            (false, None) => format!("{ep} next"),
            (true, None) => String::new(),
        }
    } else if !ep.is_empty() {
        format!("{ep} next")
    } else {
        String::new()
    };
    if let Some(f) = fin {
        let left = f.total_episodes.saturating_sub(f.watched_episodes);
        if (1..=3).contains(&left) {
            return if base.is_empty() {
                format!("{left} left")
            } else {
                format!("{base} · {left} left")
            };
        }
    }
    base
}

/// Meta line under a Movie grid poster.
pub fn movie_meta(item: &MediaItem) -> String {
    if let Some(left) = format::time_left(item) {
        return left;
    }
    if let Some(year) = item.extra.year {
        return year.to_string();
    }
    item.duration_ms.map(format::length).unwrap_or_default()
}

/// Spotlight action buttons in left-to-right display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpotlightButton {
    Primary,
    FromStart,
    MoviePage,
    ShowPage,
}

/// Info chips for the Orbit Library spotlight (max 5, missing parts skipped).
pub fn spotlight_chips(item: &MediaItem, is_tv: bool) -> Vec<String> {
    let mut chips = Vec::new();
    if let Some(year) = item.extra.year {
        chips.push(year.to_string());
    }
    if let Some(rating) = item.extra.content_rating.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        chips.push(rating.to_string());
    }
    if is_tv {
        if let Some(seasons) = item.extra.child_count.filter(|&n| n > 0) {
            chips.push(format!("{seasons} {}", if seasons == 1 { "season" } else { "seasons" }));
        }
    } else if let Some(dur) = item.duration_ms.filter(|&d| d > 0) {
        chips.push(format::length(dur));
    }
    let genres: Vec<&str> = item
        .extra
        .genres
        .iter()
        .map(|g| g.trim())
        .filter(|g| !g.is_empty())
        .take(2)
        .collect();
    if !genres.is_empty() {
        chips.push(genres.join(", "));
    }
    chips.truncate(5);
    chips
}

/// Footer line under the spotlight buttons (TV only; empty for movies).
pub fn spotlight_foot(item: &MediaItem, fin: Option<&FinishSeasonItem>, is_tv: bool) -> String {
    if !is_tv {
        return String::new();
    }
    if let Some(f) = fin {
        return format!("{} of {} watched this season", f.watched_episodes, f.total_episodes);
    }
    if let Some(seasons) = item.extra.child_count.filter(|&n| n > 0) {
        return format!("{seasons} {}", if seasons == 1 { "season" } else { "seasons" });
    }
    if let Some(eps) = item.extra.leaf_count.filter(|&n| n > 0) {
        return format!("{eps} {}", if eps == 1 { "episode" } else { "episodes" });
    }
    String::new()
}

/// Visible spotlight buttons in order, hiding FromStart for unwatched movies.
pub fn spotlight_buttons(item: &MediaItem, is_tv: bool) -> Vec<SpotlightButton> {
    if is_tv {
        vec![SpotlightButton::Primary, SpotlightButton::ShowPage]
    } else if item.resume_ms.unwrap_or(0) > 0 {
        vec![
            SpotlightButton::Primary,
            SpotlightButton::FromStart,
            SpotlightButton::MoviePage,
        ]
    } else {
        vec![SpotlightButton::Primary, SpotlightButton::MoviePage]
    }
}

/// Centred bottom bubble rects (1920x1080 base) for the landing shelf.
pub fn bubble_rects(n: usize) -> Vec<(f32, f32, f32, f32)> {
    if n == 0 {
        return Vec::new();
    }
    let n = n.min(SHELF_LIMIT);
    let total_w = 150.0 * n as f32 + 22.0 * (n - 1) as f32;
    let x0 = (1920.0 - total_w) / 2.0;
    (0..n)
        .map(|i| (x0 + 172.0 * i as f32 + 16.0, 820.0, 118.0, 118.0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tvdash_core::models::{MediaExtra, SourceKind};

    fn make_ep(id: &str, show: &str, ep_label: &str, resume_ms: Option<u64>, duration_ms: Option<u64>) -> MediaItem {
        MediaItem {
            source: SourceKind::Plex,
            id: id.into(),
            kind: MediaKind::Episode,
            title: show.into(),
            subtitle: Some("Episode Title".into()),
            episode_label: Some(ep_label.into()),
            duration_ms,
            resume_ms,
            poster: None,
            summary: None,
            extra: MediaExtra::default(),
        }
    }

    fn make_movie(id: &str, title: &str, resume_ms: Option<u64>, duration_ms: Option<u64>) -> MediaItem {
        MediaItem {
            source: SourceKind::Plex,
            id: id.into(),
            kind: MediaKind::Movie,
            title: title.into(),
            subtitle: None,
            episode_label: None,
            duration_ms,
            resume_ms,
            poster: None,
            summary: None,
            extra: MediaExtra::default(),
        }
    }

    #[test]
    fn rail_for_movies_and_tv_titles_and_disabled() {
        let movies = rail_for(false, 0, 24, 2);
        assert_eq!(movies.len(), 3);
        assert_eq!(movies[0].title, "Continue Watching");
        assert_eq!(movies[0].count, 0);
        assert!(!movies[0].enabled);
        assert_eq!(movies[1].title, "Recently Added");
        assert_eq!(movies[1].count, 24);
        assert!(movies[1].enabled);
        assert_eq!(movies[2].title, "Recently Released");
        assert_eq!(movies[2].count, 2);
        assert_eq!(default_rail_idx(&movies), 1);

        let tv = rail_for(true, 3, 6, 0);
        assert_eq!(tv[0].title, "Continue Watching");
        assert_eq!(tv[1].title, "Start Watching");
        assert_eq!(tv[2].title, "Recently Released");
        assert!(!tv[2].enabled);
        assert_eq!(default_rail_idx(&tv), 0);
    }

    #[test]
    fn tv_continue_dedups_by_show_and_uses_finish_segments_or_pct_or_faint() {
        let items = vec![
            make_ep("1", "Severance", "S2 · E1", Some(1_860_000), Some(3_720_000)),
            make_ep("2", "Severance", "S2 · E2", None, Some(3_600_000)),
            make_ep("3", "The Bear", "S3 · E8", None, Some(1_800_000)),
            make_ep("4", "Andor", "S1 · E4", Some(900_000), Some(3_600_000)),
        ];
        let fin = vec![FinishSeasonItem {
            item: make_ep("30", "The Bear", "", None, None),
            season_title: "Season 3".into(),
            total_episodes: 10,
            watched_episodes: 8,
        }];
        let entries = tv_continue(&items, &fin, 52.0, SHELF_LIMIT);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].item.id, "1");
        assert_eq!(entries[0].meta, "S2 · E1 · 31 min left");
        assert!(!entries[0].ring_lit.is_empty());

        // The Bear matches finish_season -> 8 lit, 2 unlit segments
        assert_eq!(entries[1].ring_lit.matches("M ").count(), 8);
        assert_eq!(entries[1].ring_unlit.matches("M ").count(), 2);
        assert_eq!(entries[1].meta, "S3 · E8 next · 2 left");

        // 0% progress -> faint full ring (unlit non-empty, lit empty)
        let zero = tv_continue(&[make_ep("5", "Silo", "S2 · E1", None, Some(3_600_000))], &[], 52.0, SHELF_LIMIT);
        assert!(zero[0].ring_lit.is_empty());
        assert!(!zero[0].ring_unlit.is_empty());
        assert_eq!(zero[0].meta, "S2 · E1 next");
    }

    #[test]
    fn continue_limit_applies_after_deduplicating_shows() {
        let items: Vec<_> = (0..24)
            .map(|i| make_ep(&i.to_string(), &format!("Show {}", i / 2), "S1 · E1", None, None))
            .collect();
        let entries = tv_continue(&items, &[], 52.0, SHELF_LIMIT);
        assert_eq!(entries.len(), 10);
        assert_eq!(entries[9].item.title, "Show 9");
        // Float's shelves are longer.
        assert_eq!(tv_continue(&items, &[], 52.0, 60).len(), 12);
    }

    #[test]
    fn rings_switch_to_single_arc_above_24_episodes() {
        let items = vec![make_ep("1", "Long Show", "S1 · E10", None, None)];
        let fin = vec![FinishSeasonItem {
            item: make_ep("10", "Long Show", "", None, None),
            season_title: "Season 1".into(),
            total_episodes: 26,
            watched_episodes: 13,
        }];
        let entries = tv_continue(&items, &fin, 52.0, SHELF_LIMIT);
        assert_eq!(entries[0].ring_lit.matches("M ").count(), 1);
        assert_eq!(entries[0].ring_unlit.matches("M ").count(), 1);
    }

    #[test]
    fn movie_meta_formats_time_left() {
        let m = make_movie("9", "Dune", Some(1_800_000), Some(7_560_000));
        assert_eq!(movie_meta(&m), "1 h 36 min left");
    }

    #[test]
    fn spotlight_chips_movie_and_show() {
        let mut m = make_movie("1", "Interstellar", None, Some(10_140_000)); // 169 min -> 2 h 49 min
        m.extra.year = Some(2014);
        m.extra.content_rating = Some("PG-13".into());
        m.extra.genres = vec!["Sci-Fi".into(), "Adventure".into(), "Drama".into()];
        assert_eq!(
            spotlight_chips(&m, false),
            vec!["2014", "PG-13", "2 h 49 min", "Sci-Fi, Adventure"]
        );

        let m_minimal = make_movie("2", "Untitled", None, None);
        assert!(spotlight_chips(&m_minimal, false).is_empty());

        let mut show = make_ep("3", "Severance", "S2 · E1", None, Some(3_000_000));
        show.extra.year = Some(2022);
        show.extra.content_rating = Some("TV-MA".into());
        show.extra.child_count = Some(1);
        show.extra.genres = vec!["Thriller".into()];
        assert_eq!(
            spotlight_chips(&show, true),
            vec!["2022", "TV-MA", "1 season", "Thriller"]
        );

        show.extra.child_count = Some(6);
        assert_eq!(
            spotlight_chips(&show, true),
            vec!["2022", "TV-MA", "6 seasons", "Thriller"]
        );
    }

    #[test]
    fn spotlight_foot_formats_tv_and_movies() {
        let mut show = make_ep("1", "Severance", "S2 · E13", None, None);
        show.extra.child_count = Some(3);
        let fin = FinishSeasonItem {
            item: make_ep("1", "Severance", "", None, None),
            season_title: "Season 2".into(),
            total_episodes: 22,
            watched_episodes: 12,
        };
        assert_eq!(
            spotlight_foot(&show, Some(&fin), true),
            "12 of 22 watched this season"
        );
        assert_eq!(spotlight_foot(&show, None, true), "3 seasons");

        let mut eps_only = make_ep("2", "Mini", "S1 · E1", None, None);
        eps_only.extra.leaf_count = Some(10);
        assert_eq!(spotlight_foot(&eps_only, None, true), "10 episodes");

        let m = make_movie("3", "Dune", Some(1000), Some(5000));
        assert_eq!(spotlight_foot(&m, Some(&fin), false), "");
    }

    #[test]
    fn spotlight_buttons_respect_resume_and_kind() {
        let part_movie = make_movie("1", "Dune", Some(1_000), Some(5_000));
        assert_eq!(
            spotlight_buttons(&part_movie, false),
            vec![
                SpotlightButton::Primary,
                SpotlightButton::FromStart,
                SpotlightButton::MoviePage
            ]
        );

        let unwatched_movie = make_movie("2", "Arrival", None, Some(5_000));
        assert_eq!(
            spotlight_buttons(&unwatched_movie, false),
            vec![SpotlightButton::Primary, SpotlightButton::MoviePage]
        );

        let show = make_ep("3", "Andor", "S1 · E4", Some(500), Some(3_000));
        assert_eq!(
            spotlight_buttons(&show, true),
            vec![SpotlightButton::Primary, SpotlightButton::ShowPage]
        );
    }

    #[test]
    fn bubble_rects_centering_and_empty() {
        assert!(bubble_rects(0).is_empty());

        let full = bubble_rects(12);
        assert_eq!(full.len(), 10);
        assert_eq!(full[0].0, 127.0);
        assert_eq!(full[9].0, 1675.0);

        let r6 = bubble_rects(6);
        assert_eq!(r6.len(), 6);
        assert_eq!(r6[0], (471.0, 820.0, 118.0, 118.0));
        assert_eq!(r6[5], (1331.0, 820.0, 118.0, 118.0));

        let r1 = bubble_rects(1);
        assert_eq!(r1, vec![(901.0, 820.0, 118.0, 118.0)]);

        let r4 = bubble_rects(4);
        assert_eq!(r4.len(), 4);
        assert_eq!(r4[0], (643.0, 820.0, 118.0, 118.0));
        assert_eq!(r4[3], (1159.0, 820.0, 118.0, 118.0));
    }
}
