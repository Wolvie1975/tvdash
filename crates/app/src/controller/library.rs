//! Shelves, Browse, Search, and the movie, show and collection pages.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Datelike;
use tokio::sync::mpsc::UnboundedSender;
use tracing::warn;
use tvdash_core::AppEvent;
use tvdash_core::models::{MediaItem, SourceKind};
use tvdash_media::MediaSource;
use tvdash_media::plex::PlexClient;

use super::{collection_poster_items, fetch_backdrops, fetch_posters, photo_items, Controller, Internal};

impl Controller {
    pub(super) fn load_library_shelves(&self, is_tv: bool, sort: tvdash_core::models::LibrarySort, popular_days: u32, limit: u32) {
        let Some(plex) = self.plex.clone() else { return };
        let tautulli = self.tautulli.clone();
        let cache = self.tautulli_cache.clone();
        let events = self.events.clone();
        let internal = self.internal.clone();
        let requested = self.posters_requested.clone();
        let backdrops_req = self.backdrops_requested.clone();
        let saved_sw = self.state.start_watching.clone();
        let days = if popular_days == 7 { 7 } else { 30 };

        tokio::spawn(async move {
            let shelves_key = format!("plex:shelves:v6:{is_tv}:{}:{days}:{limit}", sort.plex_sort());
            if let Some(cached_shelves) =
                cache.as_ref().and_then(|c| c.get::<tvdash_core::models::LibraryShelves>(&shelves_key, Duration::from_secs(300)))
            {
                let source: Arc<dyn MediaSource> = plex;
                fetch_posters(source.clone(), cached_shelves.added_this_week.clone(), requested.clone(), events.clone());
                fetch_posters(source.clone(), cached_shelves.recently_released.clone(), requested.clone(), events.clone());
                fetch_posters(source.clone(), cached_shelves.watch_again.clone(), requested.clone(), events.clone());
                fetch_posters(source.clone(), collection_poster_items(&cached_shelves.collections), requested.clone(), events.clone());
                fetch_posters(source.clone(), cached_shelves.start_watching.clone(), requested, events.clone());
                let bd_items: Vec<_> = cached_shelves
                    .finish_season
                    .iter()
                    .map(|f| f.item.clone())
                    .chain(cached_shelves.continue_watching.iter().cloned())
                    .chain(cached_shelves.added_this_week.iter().cloned())
                    .chain(cached_shelves.recently_released.iter().cloned())
                    .take(16)
                    .collect();
                fetch_backdrops(source, bd_items, backdrops_req, events.clone());
                let _ = events.send(AppEvent::LibraryShelves(cached_shelves));
                return;
            }

            let mut shelves = tvdash_core::models::LibraryShelves { is_tv, ..Default::default() };
            let target_type = if is_tv { "show" } else { "movie" };
            let sections = plex.sections().await.unwrap_or_default();
            let movie_sections: Vec<_> = sections.iter().filter(|s| s.kind == "movie").cloned().collect();
            let section = sections.into_iter().find(|s| s.kind == target_type);

            if let Some(sec) = section {
                // The weekly TV picks and "added this week" are short for every UI.
                let short = crate::bridge::library_rail::SHELF_LIMIT as u32;
                shelves.total_count = sec.item_count;
                // Start of current week (Monday 00:00 local).
                let today = chrono::Local::now().date_naive();
                let days_from_mon = today.weekday().num_days_from_monday() as i64;
                let monday = today - chrono::TimeDelta::days(days_from_mon);
                let since_epoch = monday
                    .and_hms_opt(0, 0, 0)
                    .and_then(|dt| dt.and_local_timezone(chrono::Local).single())
                    .map(|dt| dt.timestamp())
                    .unwrap_or(0);

                if is_tv {
                    shelves.genres = plex.section_genres(&sec.key).await.unwrap_or_default();
                    shelves.added_this_week = plex.added_since(&sec.key, since_epoch, sort, short).await.unwrap_or_default();

                    let iso = chrono::Local::now().iso_week();
                    let (cur_year, cur_week) = (iso.year(), iso.week());
                    let cached_keys = saved_sw
                        .as_ref()
                        .filter(|sw| sw.year == cur_year && sw.week == cur_week && sw.keys.len() >= short as usize)
                        .map(|sw| sw.keys.clone());
                    let mut sw_items = if let Some(keys) = cached_keys {
                        plex.items_by_keys(&keys).await.unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    if sw_items.is_empty() {
                        sw_items = plex.unstarted_random_shows(&sec.key, 40).await.unwrap_or_default();
                        if !sw_items.is_empty() {
                            let keys = sw_items.iter().map(|i| i.id.clone()).collect();
                            let _ = internal.send(Internal::SaveStartWatching(
                                tvdash_core::state::StartWatchingCache {
                                    year: cur_year,
                                    week: cur_week,
                                    keys,
                                },
                            ));
                        }
                    }
                    shelves.start_watching = sw_items;
                } else {
                    for m_sec in &movie_sections {
                        match plex.collections(&m_sec.key).await {
                            Ok(cols) => shelves.collections.extend(cols),
                            Err(e) => warn!(section = %m_sec.key, error = %e, "collections fetch failed"),
                        }
                    }
                    shelves.added_this_week = plex
                        .section_items(&sec.key, tvdash_core::models::LibrarySort::RecentlyAdded, None, limit)
                        .await
                        .unwrap_or_default();
                }
                shelves.recently_released = plex.recently_released(&sec.key, is_tv, limit).await.unwrap_or_default();
                shelves.watch_again = plex.watch_again(&sec.key, is_tv, sort, 6).await.unwrap_or_default();
                let source: Arc<dyn MediaSource> = plex;
                fetch_posters(source.clone(), shelves.added_this_week.clone(), requested.clone(), events.clone());
                fetch_posters(source.clone(), shelves.recently_released.clone(), requested.clone(), events.clone());
                fetch_posters(source.clone(), shelves.watch_again.clone(), requested.clone(), events.clone());
                fetch_posters(source.clone(), collection_poster_items(&shelves.collections), requested.clone(), events.clone());
                fetch_posters(source.clone(), shelves.start_watching.clone(), requested, events.clone());
                let bd_items: Vec<_> = shelves
                    .finish_season
                    .iter()
                    .map(|f| f.item.clone())
                    .chain(shelves.continue_watching.iter().cloned())
                    .chain(shelves.added_this_week.iter().cloned())
                    .chain(shelves.recently_released.iter().cloned())
                    .take(16)
                    .collect();
                fetch_backdrops(source, bd_items, backdrops_req, events.clone());
            }

            let stat_id = if is_tv { "top_tv" } else { "top_movies" };
            let cache_key = format!("tautulli:{stat_id}:{days}");
            let cached = cache
                .as_ref()
                .and_then(|c| c.get::<Vec<tvdash_core::models::PopularItem>>(&cache_key, Duration::from_secs(3600)));
            if let Some(items) = cached {
                shelves.popular = items;
            } else if let Some(t) = tautulli
                && let Ok(items) = t.home_stats(stat_id, days, 12).await
            {
                if let Some(c) = &cache {
                    c.put(&cache_key, &items);
                }
                shelves.popular = items;
            }

            if let Some(c) = &cache {
                c.put(&shelves_key, &shelves);
            }
            let _ = events.send(AppEvent::LibraryShelves(shelves));
        });
    }

    pub(super) fn load_idle_suggestions(&self) {
        let Some(plex) = self.plex.clone() else { return };
        let tautulli = self.tautulli.clone();
        let cache = self.tautulli_cache.clone();
        let events = self.events.clone();
        let requested = self.posters_requested.clone();

        tokio::spawn(async move {
            let mut data = tvdash_core::events::IdleSuggestionsData::default();
            let source: Arc<dyn MediaSource> = plex.clone();
            data.continue_watching = source.continue_watching().await.unwrap_or_default();

            let sections = plex.sections().await.unwrap_or_default();
            let today = chrono::Local::now().date_naive();
            let days_from_mon = today.weekday().num_days_from_monday() as i64;
            let monday = today - chrono::TimeDelta::days(days_from_mon);
            let monday_epoch = monday
                .and_hms_opt(0, 0, 0)
                .and_then(|dt| dt.and_local_timezone(chrono::Local).single())
                .map(|dt| dt.timestamp())
                .unwrap_or(0);
            let seven_days_ago = chrono::Utc::now().timestamp() - 7 * 86_400;

            let mut added = Vec::new();
            if let Some(tv_sec) = sections.iter().find(|s| s.kind == "show") {
                data.finish_season = plex.finish_a_season(&tv_sec.key, 6).await.unwrap_or_default();
                data.new_episodes =
                    plex.recently_added_watched_episodes(&tv_sec.key, seven_days_ago, 6).await.unwrap_or_default();
                added.extend(
                    plex.added_since(&tv_sec.key, monday_epoch, tvdash_core::models::LibrarySort::RecentlyAdded, 6)
                        .await
                        .unwrap_or_default(),
                );
            }
            for m_sec in sections.iter().filter(|s| s.kind == "movie") {
                added.extend(
                    plex.added_since(&m_sec.key, monday_epoch, tvdash_core::models::LibrarySort::RecentlyAdded, 6)
                        .await
                        .unwrap_or_default(),
                );
            }
            added.sort_by(|a, b| b.extra.added_at.unwrap_or(0).cmp(&a.extra.added_at.unwrap_or(0)));
            added.truncate(6);
            data.added_this_week = added;

            let cache_key = "tautulli:top_tv:7";
            let cached = cache
                .as_ref()
                .and_then(|c| c.get::<Vec<tvdash_core::models::PopularItem>>(cache_key, Duration::from_secs(3600)));
            if let Some(items) = cached {
                data.popular_tv = items;
            } else if let Some(t) = tautulli
                && let Ok(items) = t.home_stats("top_tv", 7, 12).await
            {
                if let Some(c) = &cache {
                    c.put(cache_key, &items);
                }
                data.popular_tv = items;
            }

            let mut poster_items: Vec<MediaItem> = data
                .continue_watching
                .iter()
                .cloned()
                .chain(data.finish_season.iter().map(|f| f.item.clone()))
                .chain(data.added_this_week.iter().cloned())
                .chain(data.new_episodes.iter().cloned())
                .collect();
            for p in &data.popular_tv {
                poster_items.push(MediaItem {
                    source: SourceKind::Plex,
                    id: p.rating_key.clone(),
                    kind: tvdash_core::models::MediaKind::Series,
                    title: p.title.clone(),
                    subtitle: None,
                    episode_label: None,
                    duration_ms: None,
                    resume_ms: None,
                    poster: p.thumb.clone(),
                    summary: None,
                    extra: Default::default(),
                });
            }
            fetch_posters(source, poster_items, requested, events.clone());
            let _ = events.send(AppEvent::IdleSuggestions(data));
        });
    }

    pub(super) fn browse_letter(
        &self,
        request_id: u64,
        is_tv: bool,
        letter: String,
        sort: tvdash_core::models::LibrarySort,
        genre: Option<String>,
    ) {
        let Some(plex) = self.plex.clone() else { return };
        let events = self.events.clone();
        let internal = self.internal.clone();
        let requested = self.posters_requested.clone();
        let rotations = self.state.browse_rotations.clone();

        tokio::spawn(async move {
            let target_type = if is_tv { "show" } else { "movie" };
            let sections = plex.sections().await.unwrap_or_default();
            let Some(sec) = sections.into_iter().find(|s| s.kind == target_type) else {
                let _ = events.send(AppEvent::BrowseItems {
                    request_id,
                    is_tv,
                    letter,
                    sort,
                    genre,
                    items: Vec::new(),
                    total: 0,
                    letter_counts: Vec::new(),
                });
                return;
            };

            let genre_ref = genre.as_deref().filter(|g| !g.is_empty());
            let (items, total, letter_counts) = if letter.is_empty() {
                let total = plex
                    .section_count_filtered(&sec.key, genre_ref)
                    .await
                    .unwrap_or(0);
                let rot_key = format!("{}:{}", sec.key, genre_ref.unwrap_or(""));
                let mut rot = rotations
                    .get(&rot_key)
                    .cloned()
                    .map(crate::browse_rotation::Rotation::from);
                let positions = {
                    let mut rng = rand::thread_rng();
                    crate::browse_rotation::take_visit_positions(&mut rot, total, 10, &mut rng)
                };
                if let Some(updated) = rot.as_ref() {
                    let _ = internal.send(Internal::SaveBrowseRotation {
                        key: rot_key,
                        rotation: updated.into(),
                    });
                }

                use futures_util::stream::{self, StreamExt};
                let fetched: Vec<tvdash_core::models::MediaItem> = stream::iter(positions)
                    .map(|pos| {
                        let plex = plex.clone();
                        let sec_key = sec.key.clone();
                        let g = genre_ref.map(str::to_owned);
                        async move {
                            plex.section_item_at(&sec_key, pos, g.as_deref())
                                .await
                                .ok()
                                .flatten()
                        }
                    })
                    .buffer_unordered(4)
                    .filter_map(|x| async move { x })
                    .collect()
                    .await;

                let counts = plex
                    .section_letter_counts(&sec.key, genre_ref)
                    .await
                    .unwrap_or_default();
                (fetched, total, counts)
            } else {
                let items = plex
                    .section_letter(&sec.key, &letter, sort, genre_ref)
                    .await
                    .unwrap_or_default();
                let total = items.len() as u32;
                (items, total, Vec::new())
            };

            let prefetch: Vec<_> = items.iter().take(48).cloned().collect();
            let source: Arc<dyn MediaSource> = plex;
            fetch_posters(source, prefetch, requested, events.clone());

            let _ = events.send(AppEvent::BrowseItems {
                request_id,
                is_tv,
                letter,
                sort,
                genre,
                items,
                total,
                letter_counts,
            });
        });
    }

    pub(super) fn open_show(&self, rating_key: String) {
        let Some(plex) = self.plex.clone() else { return };
        let events = self.events.clone();
        let requested = self.posters_requested.clone();
        let backdrops_req = self.backdrops_requested.clone();
        let internal = self.internal.clone();
        tokio::spawn(async move {
            let res = async {
                let show_key = plex.show_key_for(&rating_key).await.unwrap_or(rating_key);
                let item = plex
                    .item(&show_key)
                    .await
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| "Show not found".to_string())?;
                let seasons = plex.show_seasons(&show_key).await.map_err(|e| e.to_string())?;
                let on_deck = plex.show_on_deck(&show_key).await.ok().flatten();
                let up_next_season_key = on_deck
                    .as_ref()
                    .and_then(|ep| seasons.iter().find(|s| s.index == ep.season_index))
                    .or_else(|| seasons.first())
                    .map(|s| s.rating_key.clone());
                Ok(tvdash_core::models::ShowDetail {
                    item,
                    seasons,
                    up_next_season_key,
                    up_next_episode: on_deck,
                })
            }
            .await;
            let initial_season = res.as_ref().ok().and_then(|d| d.up_next_season_key.clone());
            let show_id_for_extras = res.as_ref().ok().map(|d| d.item.id.clone());
            if let Ok(detail) = &res {
                let source: Arc<dyn MediaSource> = plex.clone();
                fetch_backdrops(source.clone(), vec![detail.item.clone()], backdrops_req, events.clone());
                let season_items: Vec<MediaItem> = detail
                    .seasons
                    .iter()
                    .filter(|s| s.thumb.is_some())
                    .map(|s| MediaItem {
                        source: SourceKind::Plex,
                        id: s.rating_key.clone(),
                        kind: tvdash_core::models::MediaKind::Other,
                        title: s.title.clone(),
                        subtitle: None,
                        episode_label: None,
                        duration_ms: None,
                        resume_ms: None,
                        poster: s.thumb.clone(),
                        summary: None,
                        extra: Default::default(),
                    })
                    .collect();
                fetch_posters(source, season_items, requested.clone(), events.clone());
            }
            let _ = events.send(AppEvent::ShowDetail(res));
            if let Some(show_key) = show_id_for_extras {
                let plex_ex = plex.clone();
                let req_ex = requested.clone();
                let ev_ex = events.clone();
                let int_ex = internal.clone();
                tokio::spawn(async move {
                    if let Ok(extras) = plex_ex.extras(&show_key).await {
                        let poster_items: Vec<MediaItem> = extras.iter().map(|e| e.item.clone()).collect();
                        if !poster_items.is_empty() {
                            fetch_posters(plex_ex, poster_items, req_ex, ev_ex);
                        }
                        let _ = int_ex.send(Internal::ShowExtras { show_key, extras });
                    }
                });
            }
            if let Some(season_key) = initial_season {
                fetch_season_episodes(plex, season_key, requested, events).await;
            }
        });
    }

    pub(super) fn load_season_episodes(&self, season_key: String) {
        let Some(plex) = self.plex.clone() else { return };
        let events = self.events.clone();
        let requested = self.posters_requested.clone();
        tokio::spawn(fetch_season_episodes(plex, season_key, requested, events));
    }

    pub(super) fn open_collection(&self, rating_key: String) {
        let Some(plex) = self.plex.clone() else { return };
        let events = self.events.clone();
        let requested = self.posters_requested.clone();
        tokio::spawn(async move {
            let res = async {
                let sections = plex.sections().await.unwrap_or_default();
                let mut info = None;
                for sec in sections.into_iter().filter(|s| s.kind == "movie") {
                    if let Ok(cols) = plex.collections(&sec.key).await
                        && let Some(found) = cols.into_iter().find(|c| c.rating_key == rating_key)
                    {
                        info = Some(found);
                        break;
                    }
                }
                let collection = info.unwrap_or(tvdash_core::models::CollectionInfo {
                    rating_key: rating_key.clone(),
                    title: "Collection".into(),
                    child_count: 0,
                    watched_count: 0,
                    smart: false,
                    thumb: None,
                    summary: None,
                    min_year: None,
                    max_year: None,
                    total_duration_ms: 0,
                });
                let (items, watched_keys) =
                    plex.collection_entries(&rating_key).await.map_err(|e| e.to_string())?;
                fetch_posters(plex.clone(), items.clone(), requested, events.clone());
                let up_next_key = items
                    .iter()
                    .find(|i| i.resume_ms.is_some())
                    .or_else(|| items.iter().find(|i| !watched_keys.contains(&i.id)))
                    .or_else(|| items.first())
                    .map(|i| i.id.clone());
                Ok(tvdash_core::models::CollectionDetail { collection, items, watched_keys, up_next_key })
            }
            .await;
            let _ = events.send(AppEvent::CollectionDetail(res));
        });
    }

    pub(super) fn open_movie(&self, rating_key: String) {
        let Some(plex) = self.plex.clone() else { return };
        let events = self.events.clone();
        let requested = self.posters_requested.clone();
        let backdrops_req = self.backdrops_requested.clone();
        let internal = self.internal.clone();
        tokio::spawn(async move {
            let detail = match plex.movie_detail(&rating_key).await {
                Ok(d) => d,
                Err(e) => {
                    warn!(key = %rating_key, error = %e, "movie_detail failed");
                    return;
                }
            };
            let source: Arc<dyn MediaSource> = plex.clone();
            fetch_backdrops(source.clone(), vec![detail.item.clone()], backdrops_req, events.clone());
            let mut poster_items = vec![detail.item.clone()];
            poster_items.extend(photo_items(detail.crew.iter().chain(&detail.cast)));
            fetch_posters(source, poster_items, requested.clone(), events.clone());
            let _ = events.send(AppEvent::MovieDetail(Box::new(detail.clone())));

            // Extras (async, page doesn't wait).
            {
                let plex_ex = plex.clone();
                let req_ex = requested.clone();
                let ev_ex = events.clone();
                let int_ex = internal.clone();
                let key_ex = rating_key.clone();
                tokio::spawn(async move {
                    let extras = plex_ex.extras(&key_ex).await.unwrap_or_default();
                    let items: Vec<MediaItem> = extras.iter().map(|e| e.item.clone()).collect();
                    if !items.is_empty() {
                        fetch_posters(plex_ex, items, req_ex, ev_ex);
                    }
                    let _ = int_ex.send(Internal::MovieExtras { movie_key: key_ex, extras });
                });
            }

            // Collection link (async, page doesn't wait).
            {
                let plex_col = plex.clone();
                let req_col = requested.clone();
                let ev_col = events.clone();
                let int_col = internal.clone();
                let key_col = rating_key.clone();
                tokio::spawn(async move {
                    if detail.collections.is_empty() {
                        let _ = int_col.send(Internal::MovieCollection { movie_key: key_col, link: None });
                        return;
                    }
                    let sections = plex_col.sections().await.unwrap_or_default();
                    let mut all_cols = Vec::new();
                    for sec in sections.into_iter().filter(|s| s.kind == "movie") {
                        if let Ok(cols) = plex_col.collections(&sec.key).await {
                            all_cols.extend(cols);
                        }
                    }
                    let Some(col) = crate::movie::pick_collection(&detail, &all_cols).cloned() else {
                        let _ = int_col.send(Internal::MovieCollection { movie_key: key_col, link: None });
                        return;
                    };
                    if let Some(thumb) = &col.thumb {
                        fetch_posters(
                            plex_col.clone(),
                            vec![MediaItem {
                                source: SourceKind::Plex,
                                id: col.rating_key.clone(),
                                kind: tvdash_core::models::MediaKind::Other,
                                title: col.title.clone(),
                                subtitle: None,
                                episode_label: None,
                                duration_ms: None,
                                resume_ms: None,
                                poster: Some(thumb.clone()),
                                summary: None,
                                extra: Default::default(),
                            }],
                            req_col,
                            ev_col,
                        );
                    }
                    let link = match plex_col.collection_entries(&col.rating_key).await {
                        Ok((items, watched_keys)) => {
                            crate::movie::build_collection_link(&key_col, &col, &items, &watched_keys.into_iter().collect::<HashSet<_>>())
                        }
                        Err(_) => None,
                    };
                    let _ = int_col.send(Internal::MovieCollection { movie_key: key_col, link });
                });
            }
        });
    }

    pub(super) fn search(&self, query: String) {
        let sources = self.sources();
        let (events, requested) = (self.events.clone(), self.posters_requested.clone());
        tokio::spawn(async move {
            let q = query.trim().to_owned();
            if q.is_empty() {
                return;
            }
            let mut items = Vec::new();
            for source in sources {
                match source.search(&q).await {
                    Ok(found) => {
                        fetch_posters(source.clone(), found.clone(), requested.clone(), events.clone());
                        items.extend(found);
                    }
                    Err(e) => warn!(source = source.kind().label(), error = %e, "search failed"),
                }
            }
            let _ = events.send(AppEvent::SearchResults { query, items });
        });
    }

    pub(super) async fn refresh_metadata(&self, item: MediaItem) {
        if item.source != SourceKind::Plex {
            self.toast("Metadata refresh is only available for Plex items");
            self.metadata_refresh_finished(item.id);
            return;
        }
        let Some(plex) = self.plex.as_ref() else {
            self.toast("Plex isn't connected");
            self.metadata_refresh_finished(item.id);
            return;
        };
        let admin = match plex.admin() {
            Ok(admin) => admin,
            Err(error) => {
                self.toast(format!("Plex admin API isn't available: {error}"));
                self.metadata_refresh_finished(item.id);
                return;
            }
        };
        match admin.refresh_item(&item.id).await {
            Ok(()) => {
                self.toast(format!("Refreshing metadata for {}…", item.title));
                let internal = self.internal.clone();
                let events = self.events.clone();
                let item_id = item.id.clone();
                tokio::spawn(async move {
                    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
                    loop {
                        tokio::time::sleep(Duration::from_secs(3)).await;
                        match admin.activities().await {
                            Ok(activities)
                                if !activities.iter().any(|activity| activity.title().contains(&item.title)) =>
                            {
                                break;
                            }
                            Ok(_) if tokio::time::Instant::now() < deadline => {}
                            Ok(_) => break,
                            Err(error) => {
                                warn!(error = %error, "couldn't poll Plex metadata refresh");
                                break;
                            }
                        }
                    }
                    let _ = events.send(AppEvent::MetadataRefreshFinished(item_id));
                    let _ = internal.send(Internal::Refresh);
                });
            }
            Err(error) => {
                self.toast(format!("Couldn't refresh metadata: {error}"));
                self.metadata_refresh_finished(item.id);
            }
        }
    }

    fn metadata_refresh_finished(&self, item_id: String) {
        let _ = self.events.send(AppEvent::MetadataRefreshFinished(item_id));
    }
}

async fn fetch_season_episodes(
    plex: Arc<PlexClient>,
    season_key: String,
    requested: Arc<Mutex<HashSet<(SourceKind, String)>>>,
    events: UnboundedSender<AppEvent>,
) {
    let result = plex.season_episodes(&season_key).await.map_err(|e| e.to_string());
    if let Ok(ref eps) = result {
        let thumb_items: Vec<tvdash_core::models::MediaItem> = eps
            .iter()
            .filter(|ep| ep.thumb.is_some())
            .map(|ep| tvdash_core::models::MediaItem {
                source: SourceKind::Plex,
                id: ep.rating_key.clone(),
                kind: tvdash_core::models::MediaKind::Episode,
                title: ep.title.clone(),
                subtitle: None,
                episode_label: None,
                duration_ms: ep.duration_ms,
                resume_ms: ep.view_offset_ms,
                poster: ep.thumb.clone(),
                summary: None,
                extra: Default::default(),
            })
            .collect();
        fetch_posters(plex, thumb_items, requested, events.clone());
    }
    let _ = events.send(AppEvent::SeasonEpisodes { season_key, result });
}
