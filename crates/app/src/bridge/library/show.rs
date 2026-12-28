//! The show page: seasons, episodes and extras.

use slint::{ComponentHandle, Model, ModelRc, VecModel};
use tvdash_core::models::{EpisodeInfo, ShowDetail, SourceKind};

use crate::bridge::{UiState, STATE};
use crate::{dashboards, format, tint, EpisodeRowData, LaptopWindow, SeasonColumnData, SeasonTabData, ShowPageState};

pub(in crate::bridge) fn on_show_detail(s: &mut UiState, laptop: &LaptopWindow, res: Result<ShowDetail, String>) {
    let sp = laptop.global::<ShowPageState>();
    sp.set_loading(false);
    s.show_extras.clear();
    sp.set_has_trailer(false);
    sp.set_trailer_meta("".into());
    sp.set_extras_count(0);
    let Ok(detail) = res else { return };
    let hue = s
        .backdrop_hues
        .get(&(detail.item.source, detail.item.id.clone()))
        .or_else(|| s.hues.get(&(detail.item.source, detail.item.id.clone())))
        .copied()
        .unwrap_or(tint::DEFAULT);
    sp.set_tint(tint::card_tint(hue, s.effective_theme()));
    sp.set_rating_key(detail.item.id.as_str().into());
    sp.set_title(detail.item.title.as_str().into());

    let season_count = detail.seasons.iter().filter(|sec| sec.index > 0).count();
    let total_eps: u32 = detail.seasons.iter().filter(|sec| sec.index > 0).map(|sec| sec.leaf_count).sum();
    let watched_eps: u32 = detail.seasons.iter().filter(|sec| sec.index > 0).map(|sec| sec.viewed_leaf_count).sum();
    let mut meta_parts = Vec::new();
    let base_meta = format::item_meta(&detail.item);
    if !base_meta.is_empty() {
        meta_parts.push(base_meta);
    }
    if season_count > 0 {
        meta_parts.push(if season_count == 1 {
            "1 season".to_string()
        } else {
            format!("{season_count} seasons")
        });
    }
    if total_eps > 0 {
        meta_parts.push(format!("{watched_eps} of {total_eps} watched"));
    }
    let summary = if dashboards::current(laptop).info().about_show {
        if let Some(year) = detail.item.extra.year {
            meta_parts.insert(0, year.to_string());
        }
        detail.item.summary.as_deref()
    } else {
        detail.item.subtitle.as_deref()
    };
    sp.set_meta(meta_parts.join(" · ").into());
    sp.set_summary(summary.unwrap_or_default().into());

    let key = (detail.item.source, detail.item.id.clone());
    s.full_art.ask(laptop, &detail.item, s.tv_layout, s.cmd_tx.as_ref());
    let bd = s.full_art.get(&key).or_else(|| s.backdrops.get(&key));
    sp.set_has_backdrop(bd.is_some());
    sp.set_backdrop(bd.unwrap_or_default());

    if let Some(ep) = &detail.up_next_episode {
        let dur = ep.duration_ms.unwrap_or(0);
        let off = ep.view_offset_ms.unwrap_or(0);
        let left = if dur > 0 { format::duration(dur.saturating_sub(off)) } else { String::new() };
        sp.set_up_next(format!("S{} · E{} — {} · {} left", ep.season_index, ep.index, ep.title, left).into());
        sp.set_up_next_key(ep.rating_key.as_str().into());
        sp.set_can_resume(off > 0);
        sp.set_up_next_progress(if dur > 0 && off > 0 { (off as f32 / dur as f32).clamp(0.0, 1.0) } else { 0.0 });
        sp.set_up_next_label(format!("S{} · E{}", ep.season_index, ep.index).into());
        sp.set_up_next_left(if dur > off && off > 0 { format!("{} left", format::length(dur - off)) } else { String::new() }.into());
    } else {
        sp.set_up_next("".into());
        sp.set_up_next_key(detail.item.id.as_str().into());
        sp.set_can_resume(false);
        sp.set_up_next_progress(0.0);
        sp.set_up_next_label("".into());
        sp.set_up_next_left("".into());
    }

    let seasons: Vec<SeasonTabData> = detail.seasons.iter().map(|sec| season_tab(s, &detail, sec)).collect();
    sp.set_seasons(ModelRc::new(VecModel::from(seasons)));
    sp.set_episodes(ModelRc::default());
    sp.set_focused_episode(EpisodeRowData::default());
    sp.set_scrolled(false);
    let sel_season = detail.up_next_season_key.clone().unwrap_or_default();
    sp.set_selected_season(sel_season.as_str().into());
    s.show_detail = Some(detail);
    update_season_column(s, laptop, &sel_season, &[]);
    sp.set_open(true);
}

/// A season tab: its own poster (else the show's), "2022 · 9 eps", watched when every episode is.
fn season_tab(s: &UiState, detail: &ShowDetail, sec: &tvdash_core::models::SeasonInfo) -> SeasonTabData {
    let title = if sec.index == 0 { "Specials".to_string() } else { sec.title.clone() };
    let frac = if sec.leaf_count > 0 { sec.viewed_leaf_count as f32 / sec.leaf_count as f32 } else { 0.0 };
    let poster = s
        .posters
        .peek(&(detail.item.source, sec.rating_key.clone()))
        .or_else(|| s.posters.peek(&(detail.item.source, detail.item.id.clone())));
    let mut caption: Vec<String> = sec.year.iter().map(|y| y.to_string()).collect();
    caption.push(if sec.leaf_count == 1 { "1 ep".into() } else { format!("{} eps", sec.leaf_count) });
    SeasonTabData {
        rating_key: sec.rating_key.as_str().into(),
        index: sec.index as i32,
        title: title.into(),
        progress: format!("{}/{}", sec.viewed_leaf_count, sec.leaf_count).into(),
        fraction: frac,
        poster: poster.cloned().unwrap_or_default(),
        has_poster: poster.is_some(),
        caption: caption.join(" · ").into(),
        watched: sec.leaf_count > 0 && sec.viewed_leaf_count >= sec.leaf_count,
    }
}

/// A season or show poster arrived: refresh the season tabs that use it.
pub(in crate::bridge) fn refresh_season_tabs(s: &UiState, laptop: &LaptopWindow) {
    let Some(detail) = &s.show_detail else { return };
    let tabs = laptop.global::<ShowPageState>().get_seasons();
    for i in 0..tabs.row_count() {
        let Some(row) = tabs.row_data(i) else { continue };
        if let Some(sec) = detail.seasons.iter().find(|sec| sec.rating_key == row.rating_key.as_str()) {
            tabs.set_row_data(i, season_tab(s, detail, sec));
        }
    }
}

fn format_hours_mins(ms: u64) -> String {
    let mins = ms / 60_000;
    if mins == 0 {
        return String::new();
    }
    let h = mins / 60;
    let m = mins % 60;
    match (h, m) {
        (0, m) => format!("{m} m"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} m"),
    }
}

fn build_season_column(
    s: &UiState,
    detail: &ShowDetail,
    sec: &tvdash_core::models::SeasonInfo,
    eps: &[EpisodeInfo],
) -> (SeasonColumnData, String) {
    let name = if sec.index == 0 { "Specials".to_string() } else { sec.title.clone() };
    let same_as_show = sec.thumb.is_some() && sec.thumb == detail.item.poster;
    let season_poster = if !same_as_show {
        s.posters.peek(&(detail.item.source, sec.rating_key.clone()))
    } else {
        None
    };
    let (poster, has_poster, poster_is_fallback, fallback_label) = if let Some(img) = season_poster {
        (img.clone(), true, false, String::new())
    } else {
        let show_poster = s.posters.peek(&(detail.item.source, detail.item.id.clone()));
        let label = if sec.index == 0 {
            "SPECIALS".to_string()
        } else {
            format!("SEASON {}", sec.index)
        };
        (show_poster.cloned().unwrap_or_default(), show_poster.is_some(), true, label)
    };

    let year = sec.year.or_else(|| {
        eps.first()
            .and_then(|e| e.originally_available_at.as_deref())
            .and_then(|d| d.get(..4))
            .and_then(|y| y.parse::<u32>().ok())
    });
    let ep_count = if !eps.is_empty() { eps.len() as u32 } else { sec.leaf_count };
    let ep_word = if ep_count == 1 { "episode" } else { "episodes" };
    let total_ms: u64 = eps.iter().filter_map(|e| e.duration_ms).sum();
    let dur_str = format_hours_mins(total_ms);

    let mut meta_parts = Vec::new();
    if let Some(y) = year {
        meta_parts.push(y.to_string());
    }
    meta_parts.push(format!("{ep_count} {ep_word}"));
    if !dur_str.is_empty() {
        meta_parts.push(dur_str.clone());
    }

    let summary_line = if dur_str.is_empty() {
        format!("{ep_count} {ep_word}")
    } else {
        format!("{ep_count} {ep_word} · {dur_str}")
    };

    let progress = if sec.leaf_count > 0 {
        (sec.viewed_leaf_count as f32 / sec.leaf_count as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    (
        SeasonColumnData {
            rating_key: sec.rating_key.as_str().into(),
            name: name.into(),
            meta: meta_parts.join(" · ").into(),
            summary: sec.summary.as_deref().unwrap_or("").into(),
            progress,
            progress_label: format!("{} of {}", sec.viewed_leaf_count, sec.leaf_count).into(),
            poster,
            has_poster,
            poster_is_fallback,
            fallback_label: fallback_label.into(),
        },
        summary_line,
    )
}

fn update_season_column(s: &UiState, laptop: &LaptopWindow, season_key: &str, eps: &[EpisodeInfo]) {
    let Some(detail) = &s.show_detail else { return };
    let Some((idx, sec)) = detail.seasons.iter().enumerate().find(|(_, sec)| sec.rating_key == season_key) else {
        return;
    };
    let (col, summary_line) = build_season_column(s, detail, sec, eps);
    let sp = laptop.global::<ShowPageState>();
    sp.set_season(col);
    sp.set_season_summary_line(summary_line.into());
    if let Some(next) = detail.seasons.get(idx + 1) {
        let next_name = if next.index == 0 {
            "Specials".to_string()
        } else {
            format!("Season {}", next.index)
        };
        sp.set_next_season_key(next.rating_key.as_str().into());
        sp.set_next_season_label(format!("Continue to {next_name} ›").into());
    } else {
        sp.set_next_season_key("".into());
        sp.set_next_season_label("".into());
    }
}

pub fn on_season_selected(laptop: &LaptopWindow, season_key: &str) {
    if season_key == "extras" {
        STATE.with_borrow(|s| show_extras_tab(s, laptop));
        return;
    }
    STATE.with_borrow(|s| update_season_column(s, laptop, season_key, &[]));
}

pub(in crate::bridge) fn on_show_extras(
    s: &mut UiState,
    laptop: &LaptopWindow,
    show_key: String,
    extras: Vec<tvdash_core::events::ExtraItem>,
) {
    if !s.show_detail.as_ref().is_some_and(|d| d.item.id == show_key) {
        return;
    }
    s.show_extras = extras;
    let sp = laptop.global::<ShowPageState>();
    if let Some(tr) = s
        .show_extras
        .iter()
        .find(|e| e.kind == tvdash_core::events::ExtraKind::Trailer)
    {
        let meta = match tr.duration_ms {
            Some(ms) => format!("{} · plays here", format::duration(ms)),
            None => "Plays here".into(),
        };
        sp.set_has_trailer(true);
        sp.set_trailer_meta(meta.into());
    } else {
        sp.set_has_trailer(false);
        sp.set_trailer_meta("".into());
    }
    sp.set_extras_count(s.show_extras.len() as i32);

    if !s.show_extras.is_empty() {
        let cur = sp.get_seasons();
        let mut tabs: Vec<SeasonTabData> = (0..cur.row_count())
            .filter_map(|i| cur.row_data(i))
            .filter(|t| t.rating_key != "extras")
            .collect();
        tabs.push(SeasonTabData {
            rating_key: "extras".into(),
            index: -1,
            title: "Extras".into(),
            progress: s.show_extras.len().to_string().into(),
            fraction: 0.0,
            caption: format!("{} videos", s.show_extras.len()).into(),
            ..Default::default()
        });
        sp.set_seasons(ModelRc::new(VecModel::from(tabs)));
    }
}

pub fn first_trailer_key() -> Option<String> {
    STATE.with_borrow(|s| {
        s.show_extras
            .iter()
            .find(|e| e.kind == tvdash_core::events::ExtraKind::Trailer)
            .map(|e| e.item.id.clone())
    })
}

fn show_extras_tab(s: &UiState, laptop: &LaptopWindow) {
    let sp = laptop.global::<ShowPageState>();
    let n = s.show_extras.len();
    let rows: Vec<EpisodeRowData> = s
        .show_extras
        .iter()
        .map(|ex| {
            let thumb = s.posters.peek(&(ex.item.source, ex.item.id.clone()));
            let meta = match ex.duration_ms {
                Some(ms) => format!("{} · {}", ex.kind.label(), format::duration(ms)),
                None => ex.kind.label().to_string(),
            };
            EpisodeRowData {
                rating_key: ex.item.id.as_str().into(),
                num: "".into(),
                title: ex.item.title.as_str().into(),
                meta: meta.into(),
                summary: "".into(),
                progress: 0.0,
                watched: false,
                can_resume: false,
                has_thumb: thumb.is_some(),
                thumb: thumb.cloned().unwrap_or_default(),
                left: "".into(),
            }
        })
        .collect();
    sp.set_episodes(ModelRc::new(VecModel::from(rows)));

    let show_poster = s
        .show_detail
        .as_ref()
        .and_then(|d| s.posters.peek(&(d.item.source, d.item.id.clone())).cloned());
    let summary_line = if n == 1 { "1 video".into() } else { format!("{n} videos") };
    sp.set_season(SeasonColumnData {
        rating_key: "extras".into(),
        name: "Extras".into(),
        meta: summary_line.as_str().into(),
        summary: "".into(),
        progress: 0.0,
        progress_label: "".into(),
        has_poster: show_poster.is_some(),
        poster: show_poster.unwrap_or_default(),
        poster_is_fallback: false,
        fallback_label: "".into(),
    });
    sp.set_season_summary_line(summary_line.into());
    sp.set_next_season_key("".into());
    sp.set_next_season_label("".into());
}

pub(in crate::bridge) fn refresh_show_season_poster(s: &UiState, laptop: &LaptopWindow) {
    let sp = laptop.global::<ShowPageState>();
    let Some(detail) = &s.show_detail else { return };
    let season_key = sp.get_selected_season();
    let Some(sec) = detail.seasons.iter().find(|sec| sec.rating_key == season_key.as_str()) else {
        return;
    };
    let same_as_show = sec.thumb.is_some() && sec.thumb == detail.item.poster;
    let season_poster = if !same_as_show {
        s.posters.peek(&(detail.item.source, sec.rating_key.clone()))
    } else {
        None
    };
    let mut col = sp.get_season();
    if let Some(img) = season_poster {
        col.poster = img.clone();
        col.has_poster = true;
        col.poster_is_fallback = false;
        col.fallback_label = "".into();
    } else if let Some(show_img) = s.posters.peek(&(detail.item.source, detail.item.id.clone())) {
        col.poster = show_img.clone();
        col.has_poster = true;
        col.poster_is_fallback = true;
        col.fallback_label = if sec.index == 0 {
            "SPECIALS".into()
        } else {
            format!("SEASON {}", sec.index).into()
        };
    }
    sp.set_season(col);
}

pub(in crate::bridge) fn on_season_episodes(
    s: &UiState,
    laptop: &LaptopWindow,
    season_key: &str,
    res: Result<Vec<EpisodeInfo>, String>,
) {
    let sp = laptop.global::<ShowPageState>();
    if sp.get_selected_season().as_str() != season_key {
        return;
    }
    let Ok(eps) = res else { return };
    update_season_column(s, laptop, season_key, &eps);
    let len = eps.len();
    let rows: Vec<EpisodeRowData> = eps
        .into_iter()
        .enumerate()
        .map(|(idx, ep)| {
            let dur = ep.duration_ms.unwrap_or(0);
            let off = ep.view_offset_ms.unwrap_or(0);
            let watched = ep.view_count > 0 && off == 0;
            let progress = if dur > 0 && off > 0 { (off as f32 / dur as f32).clamp(0.0, 1.0) } else { 0.0 };
            let is_finale = idx + 1 == len && len > 1 && ep.season_index > 0;
            let meta = if off > 0 && dur > off {
                format!("{} · {} left", format::duration(dur), format::duration(dur - off))
            } else if watched {
                format!("{} · watched", format::duration(dur))
            } else if is_finale {
                format!("{} · season finale", format::duration(dur))
            } else {
                format::duration(dur)
            };
            let num = if ep.season_index == 0 {
                format!("S{}", ep.index)
            } else {
                format!("{:02}", ep.index)
            };
            let thumb = s.posters.peek(&(SourceKind::Plex, ep.rating_key.clone()));
            EpisodeRowData {
                rating_key: ep.rating_key.into(),
                num: num.into(),
                title: ep.title.into(),
                meta: meta.into(),
                summary: ep.summary.unwrap_or_default().into(),
                progress,
                watched,
                can_resume: off > 0,
                has_thumb: thumb.is_some(),
                thumb: thumb.cloned().unwrap_or_default(),
                left: if dur > off && off > 0 { format!("{} left", format::length(dur - off)) } else { String::new() }.into(),
            }
        })
        .collect();
    sp.set_focused_episode(rows.first().cloned().unwrap_or_default());
    sp.set_episodes(ModelRc::new(VecModel::from(rows)));
}
