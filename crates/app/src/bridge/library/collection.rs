//! The collection page.

use slint::{ComponentHandle, Model, ModelRc, VecModel};
use tvdash_core::models::{CollectionDetail, MediaItem, SourceKind};

use crate::bridge::{UiState, STATE};
use crate::{format, tint, words, CollectionItemData, CollectionPageState, LaptopWindow, Library};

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

pub(in crate::bridge) fn on_collection_detail(s: &mut UiState, laptop: &LaptopWindow, res: Result<CollectionDetail, String>) {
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
    // Year range and watched count.
    let years: Vec<u32> = detail.items.iter().filter_map(|i| i.extra.year).collect();
    cp.set_years(match (years.iter().min(), years.iter().max()) {
        (Some(a), Some(b)) if a != b => format!("{a}–{b}").into(),
        (Some(a), _) => a.to_string().into(),
        _ => "".into(),
    });
    cp.set_watched_count(watched_count as i32);
    let next = detail.up_next_key.as_ref().and_then(|k| detail.items.iter().find(|i| &i.id == k));
    if next.is_none() {
        cp.set_up_next_key("".into());
    }
    s.collection_detail = Some(detail);
    rebuild_collection_items(s, laptop);
    cp.set_open(true);
}

pub fn reorder_collection(laptop: &LaptopWindow) {
    STATE.with_borrow(|s| rebuild_collection_items(s, laptop));
}

pub(in crate::bridge) fn rebuild_collection_items(s: &UiState, laptop: &LaptopWindow) {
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
                words::WATCHED.into()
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
