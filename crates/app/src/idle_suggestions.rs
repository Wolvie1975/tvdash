//! Two-screen TV idle screen: 6-slot content suggestions + 8-app A–Z row (`ui/dual/tv_idle.slint`).

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Local, TimeZone, Utc};
use slint::{Color, Image, ModelRc, VecModel};
use tvdash_core::config::{RecentService, StreamingSite, ThemeMode};
use tvdash_core::events::IdleSuggestionsData;
use tvdash_core::models::{MediaItem, MediaKind, SourceKind};

use crate::{IdleAppData, IdlePosterData, TvWindow, apps, brand, format, tint};

/// One resolved suggestion slot before Slint image/tint lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotSpec {
    pub key: String,
    pub title: String,
    pub chip: String,
    pub sub: String,
    pub up_next: bool,
}

fn title_key(title: &str) -> String {
    title.trim().to_lowercase()
}

fn duration_hm(ms: u64) -> String {
    let mins = ms / 60_000;
    let h = mins / 60;
    let m = mins % 60;
    if h > 0 {
        format!("{h} h {m} m")
    } else {
        format!("{m} m")
    }
}

fn added_ago(added_at: Option<i64>, now_epoch: i64) -> String {
    let Some(ts) = added_at else {
        return "New episode".into();
    };
    let now_date = Local.timestamp_opt(now_epoch, 0).single().map(|d| d.date_naive());
    let added_date = Local.timestamp_opt(ts, 0).single().map(|d| d.date_naive());
    match (now_date, added_date) {
        (Some(n), Some(a)) => {
            let days = (n - a).num_days().max(0);
            match days {
                0 => "Added today".into(),
                1 => "Added yesterday".into(),
                d => format!("Added {d} days ago"),
            }
        }
        _ => "New episode".into(),
    }
}

/// Build up to 6 deduplicated suggestion slots using the fixed recipe (§4).
pub fn build_slots(data: &IdleSuggestionsData, server_name: &str, now_epoch: i64) -> Vec<SlotSpec> {
    let mut slots = Vec::with_capacity(6);
    let mut used = HashSet::new();

    // 1. Up next: first episode in /hubs/continueWatching
    if let Some(ep) = data.continue_watching.iter().find(|i| i.kind == MediaKind::Episode) {
        used.insert(title_key(&ep.title));
        let mut parts = Vec::new();
        if let Some(el) = &ep.episode_label {
            parts.push(el.clone());
        }
        if ep.resume_ms.is_some()
            && let Some(left) = format::time_left(ep)
        {
            parts.push(left);
        }
        slots.push(SlotSpec {
            key: ep.id.clone(),
            title: ep.title.clone(),
            chip: "Up next".into(),
            sub: parts.join(" · "),
            up_next: true,
        });
    }

    // 2. Finish the season: leafCount - viewedLeafCount <= 3 and > 0
    if let Some(fs) = data.finish_season.iter().find(|f| !used.contains(&title_key(&f.item.title))) {
        let rem = fs.total_episodes.saturating_sub(fs.watched_episodes);
        if rem > 0 && rem <= 3 {
            used.insert(title_key(&fs.item.title));
            let sub = if rem == 1 { "1 episode left".into() } else { format!("{rem} episodes left") };
            slots.push(SlotSpec {
                key: fs.item.id.clone(),
                title: fs.item.title.clone(),
                chip: "Finish the season".into(),
                sub,
                up_next: false,
            });
        }
    }

    // 3. Added this week: newest movie or new show with addedAt >= Monday 00:00
    if let Some(item) = data.added_this_week.iter().find(|i| !used.contains(&title_key(&i.title))) {
        used.insert(title_key(&item.title));
        let sub = match item.kind {
            MediaKind::Series => "New show".into(),
            _ => {
                let mut parts = Vec::new();
                if let Some(y) = item.extra.year {
                    parts.push(y.to_string());
                }
                if let Some(ms) = item.duration_ms.filter(|&d| d > 0) {
                    parts.push(duration_hm(ms));
                }
                parts.join(" · ")
            }
        };
        slots.push(SlotSpec {
            key: item.id.clone(),
            title: item.title.clone(),
            chip: "Added this week".into(),
            sub,
            up_next: false,
        });
    }

    // 4. Popular here: Tautulli top_tv, 7 days, highest-ranked not already shown
    if let Some(pop) = data.popular_tv.iter().find(|p| !used.contains(&title_key(&p.title))) {
        used.insert(title_key(&pop.title));
        let sub = if server_name.is_empty() {
            "Popular this week".into()
        } else {
            format!("Top on {server_name}")
        };
        slots.push(SlotSpec {
            key: pop.rating_key.clone(),
            title: pop.title.clone(),
            chip: "Popular here".into(),
            sub,
            up_next: false,
        });
    }

    // 5. Continue: most recent movie with viewOffset > 0
    if let Some(mov) = data
        .continue_watching
        .iter()
        .find(|i| i.kind == MediaKind::Movie && i.resume_ms.is_some() && !used.contains(&title_key(&i.title)))
    {
        used.insert(title_key(&mov.title));
        let sub = format::time_left(mov).unwrap_or_else(|| "In progress".into());
        slots.push(SlotSpec {
            key: mov.id.clone(),
            title: mov.title.clone(),
            chip: "Continue".into(),
            sub,
            up_next: false,
        });
    }

    // 6. New episode: newest episode added in last 7 days from a watched show
    if let Some(ep) = data.new_episodes.iter().find(|i| !used.contains(&title_key(&i.title))) {
        used.insert(title_key(&ep.title));
        let mut parts = Vec::new();
        if let Some(el) = &ep.episode_label {
            parts.push(el.clone());
        }
        parts.push(added_ago(ep.extra.added_at, now_epoch));
        slots.push(SlotSpec {
            key: ep.id.clone(),
            title: ep.title.clone(),
            chip: "New episode".into(),
            sub: parts.join(" · "),
            up_next: false,
        });
    }

    slots
}

/// Build the A–Z app row (capped at 8), marking apps opened in the last 24 h.
pub fn build_apps(
    sites: &[StreamingSite],
    recent: &[RecentService],
    logos: &HashMap<String, Image>,
    now: DateTime<Utc>,
) -> Vec<IdleAppData> {
    let tiles = apps::apps_page_tiles(sites, logos);
    tiles
        .into_iter()
        .take(8)
        .map(|t| {
            let id = t.id.as_str();
            let is_recent = recent.iter().any(|r| {
                r.id == id && (now.timestamp() - r.at) <= 86_400
            });
            IdleAppData {
                logo: t.logo,
                has_logo: t.has_logo,
                logo_wide: t.logo_wide,
                color: t.color,
                text_color: t.text_color,
                name: t.name,
                recent: is_recent,
            }
        })
        .collect()
}

/// Push suggestions, apps, accent, and weather to `TvWindow`.
pub fn apply_to_tv(
    tv: &TvWindow,
    data: &IdleSuggestionsData,
    server_name: &str,
    sites: &[StreamingSite],
    recent: &[RecentService],
    logos: &HashMap<String, Image>,
    posters: &crate::image_cache::FixedImageCache<(SourceKind, String), { crate::image_cache::POSTER_CAP }>,
    hues: &HashMap<(SourceKind, String), tint::Hue>,
    weather_text: &str,
) {
    let now = Utc::now();
    let slots = build_slots(data, server_name, now.timestamp());

    let mut accent = Color::from_rgb_u8(143, 193, 255);
    let mut poster_rows = Vec::with_capacity(slots.len());
    for slot in slots {
        let key = (SourceKind::Plex, slot.key.clone());
        let art = posters.peek(&key).cloned().unwrap_or_default();
        let has_art = posters.peek(&key).is_some();
        let slot_accent = hues
            .get(&key)
            .copied()
            .map(|h| tint::card_tint(h, ThemeMode::Dark).accent)
            .unwrap_or_else(|| Color::from_rgb_u8(143, 193, 255));
        if slot.up_next {
            accent = slot_accent;
        }
        poster_rows.push(IdlePosterData {
            art,
            has_art,
            reason: slot.chip.into(),
            title: slot.title.into(),
            sub: slot.sub.into(),
            up_next: slot.up_next,
            accent: slot_accent,
        });
    }

    let app_rows = build_apps(sites, recent, logos, now);
    tv.set_idle_posters(ModelRc::new(VecModel::from(poster_rows)));
    tv.set_idle_apps(ModelRc::new(VecModel::from(app_rows)));
    tv.set_idle_accent(accent);
    tv.set_idle_weather(weather_text.into());
}

#[cfg(test)]
fn is_recent_24h(recent: &[RecentService], site_name: &str, now: DateTime<Utc>) -> bool {
    let id = brand::service_id(site_name);
    recent.iter().any(|r| r.id == id && (now.timestamp() - r.at) <= 86_400)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tvdash_core::models::{FinishSeasonItem, MediaExtra, PopularItem};

    fn item(id: &str, kind: MediaKind, title: &str) -> MediaItem {
        MediaItem {
            source: SourceKind::Plex,
            id: id.into(),
            kind,
            title: title.into(),
            subtitle: None,
            episode_label: None,
            duration_ms: None,
            resume_ms: None,
            poster: None,
            summary: None,
            extra: MediaExtra::default(),
        }
    }

    #[test]
    fn builds_six_slots_and_deduplicates() {
        let now = 1_764_432_000; // 2025-11-29 ~16:00 UTC
        let mut ep1 = item("ep1", MediaKind::Episode, "Severance");
        ep1.episode_label = Some("S2 · E8".into());
        ep1.duration_ms = Some(3_000_000);
        ep1.resume_ms = Some(540_000); // 41 min left

        let fs1 = item("fs1", MediaKind::Series, "Severance"); // duplicate of slot 1!
        let fs2 = item("fs2", MediaKind::Series, "Andor");

        let mut add1 = item("add1", MediaKind::Movie, "Avatar");
        add1.extra.year = Some(2009);
        add1.duration_ms = Some(7_440_000); // 2 h 4 m

        let mut mov1 = item("mov1", MediaKind::Movie, "Dune");
        mov1.duration_ms = Some(7_200_000);
        mov1.resume_ms = Some(3_720_000); // 58 min left

        let mut new_ep = item("nep1", MediaKind::Episode, "The Bear");
        new_ep.episode_label = Some("S4 · E3".into());
        new_ep.extra.added_at = Some(now);

        let data = IdleSuggestionsData {
            continue_watching: vec![ep1, mov1],
            finish_season: vec![
                FinishSeasonItem { item: fs1, season_title: "S1".into(), total_episodes: 10, watched_episodes: 9 },
                FinishSeasonItem { item: fs2, season_title: "S2".into(), total_episodes: 12, watched_episodes: 10 },
            ],
            added_this_week: vec![add1],
            popular_tv: vec![
                PopularItem { rank: 1, rating_key: "p1".into(), title: "Andor".into(), plays: 20, thumb: None }, // dup
                PopularItem { rank: 2, rating_key: "p2".into(), title: "Silo".into(), plays: 15, thumb: None },
            ],
            new_episodes: vec![new_ep],
        };

        let slots = build_slots(&data, "Republic City", now);
        assert_eq!(slots.len(), 6);
        assert_eq!((slots[0].chip.as_str(), slots[0].title.as_str(), slots[0].up_next), ("Up next", "Severance", true));
        assert_eq!(slots[0].sub, "S2 · E8 · 41 min left");
        assert_eq!((slots[1].chip.as_str(), slots[1].title.as_str(), slots[1].sub.as_str()), ("Finish the season", "Andor", "2 episodes left"));
        assert_eq!((slots[2].chip.as_str(), slots[2].title.as_str(), slots[2].sub.as_str()), ("Added this week", "Avatar", "2009 · 2 h 4 m"));
        assert_eq!((slots[3].chip.as_str(), slots[3].title.as_str(), slots[3].sub.as_str()), ("Popular here", "Silo", "Top on Republic City"));
        assert_eq!((slots[4].chip.as_str(), slots[4].title.as_str(), slots[4].sub.as_str()), ("Continue", "Dune", "58 min left"));
        assert_eq!((slots[5].chip.as_str(), slots[5].title.as_str(), slots[5].sub.as_str()), ("New episode", "The Bear", "S4 · E3 · Added today"));
    }

    #[test]
    fn empty_slots_are_dropped_and_recent_24h_checked() {
        let data = IdleSuggestionsData::default();
        assert!(build_slots(&data, "Republic City", 1_764_432_000).is_empty());

        let now = Utc::now();
        let recent = vec![
            RecentService { id: "netflix".into(), at: (now - chrono::TimeDelta::hours(2)).timestamp() },
            RecentService { id: "hulu".into(), at: (now - chrono::TimeDelta::hours(30)).timestamp() },
        ];
        assert!(is_recent_24h(&recent, "Netflix", now));
        assert!(!is_recent_24h(&recent, "Hulu", now));
    }
}
