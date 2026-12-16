//! TV Screensaver (`ClockScreensaver`) — fills the Up Next card.

use slint::ComponentHandle;
use tvdash_core::models::{MediaItem, PlayState, SourceKind};

use super::{STATE, UiState};
use crate::{AmbientState, LaptopWindow, format, tint};

fn format_mm_ss(ms: u64) -> String {
    let secs = ms / 1000;
    let m = secs / 60;
    let s = secs % 60;
    format!("{m}:{s:02}")
}

fn apply_up_next_item(
    s: &UiState,
    amb: &AmbientState,
    label: &str,
    item: &MediaItem,
    line: String,
    progress: Option<f32>,
) {
    let key = (item.source, item.id.clone());
    let hue = s.hues.get(&key).copied().unwrap_or(tint::DEFAULT);
    let t = tint::card_tint(hue, tvdash_core::config::ThemeMode::Dark);
    let poster = s.posters.peek(&key);
    amb.set_up_next_label(label.into());
    amb.set_up_next_title(item.title.as_str().into());
    amb.set_up_next_line(line.into());
    amb.set_up_next_accent(t.accent);
    amb.set_up_next_has_poster(poster.is_some());
    amb.set_up_next_poster(poster.cloned().unwrap_or_default());
    amb.set_up_next_duration_s((item.duration_ms.unwrap_or(0) / 1000) as i32);
    amb.set_up_next_offset_s((item.resume_ms.unwrap_or(0) / 1000) as i32);
    amb.set_up_next_is_movie(item.kind == tvdash_core::models::MediaKind::Movie);
    if let Some(p) = progress {
        amb.set_up_next_has_bar(true);
        amb.set_up_next_progress(p.clamp(0.0, 1.0));
    } else {
        amb.set_up_next_has_bar(false);
        amb.set_up_next_progress(0.0);
    }
}

pub fn start_ambient(laptop: &LaptopWindow) {
    let ns_data = STATE.with_borrow_mut(|s| {
        s.ambient_starts = s.ambient_starts.wrapping_add(1);
        let amb = laptop.global::<AmbientState>();

        // Up next block (3 states)
        if let Some(p) = &s.player
            && p.state == PlayState::Paused
        {
            let mut parts = Vec::new();
            if let Some(ep) = &p.item.episode_label {
                parts.push(ep.clone());
            }
            if let Some(sub) = &p.item.subtitle {
                parts.push(sub.clone());
            }
            parts.push(format!("stopped at {}", format_mm_ss(p.position_ms)));
            let prog = match p.duration_ms {
                Some(d) if d > 0 => p.position_ms as f32 / d as f32,
                _ => 0.0,
            };
            let title = p.item.subtitle.as_deref().unwrap_or(&p.item.title);
            let mut item = p.item.clone();
            item.title = title.to_string();
            apply_up_next_item(s, &amb, "PAUSED · PLEX", &item, parts.join(" · "), Some(prog));
        } else if let Some(item) = s
            .lib_continue
            .iter()
            .chain(s.lib_shelf1_items.iter())
            .find(|i| i.resume_ms.is_some())
            .or_else(|| s.lib_continue.first())
        {
            let mut parts = Vec::new();
            if let Some(ep) = &item.episode_label {
                parts.push(ep.clone());
            }
            if let Some(left) = format::time_left(item) {
                parts.push(left);
            }
            let prog = item
                .duration_ms
                .filter(|&d| d > 0)
                .and_then(|d| item.resume_ms.map(|r| r as f32 / d as f32));
            let label = match item.source {
                SourceKind::Jellyfin => "UP NEXT · JELLYFIN",
                _ => "UP NEXT · PLEX",
            };
            apply_up_next_item(s, &amb, label, item, parts.join(" · "), prog);
        } else if !s.lib_shelf2_items.is_empty() {
            let idx = s.ambient_starts % s.lib_shelf2_items.len();
            let item = &s.lib_shelf2_items[idx];
            apply_up_next_item(s, &amb, "START WATCHING", item, format::item_meta(item), None);
        } else {
            amb.set_up_next_label("".into());
            amb.set_up_next_title("".into());
            amb.set_up_next_line("".into());
            amb.set_up_next_has_bar(false);
            amb.set_up_next_has_poster(false);
        }

        build_now_showing_data(s)
    });
    crate::clock_face::refresh(laptop);
    crate::saver::start(laptop, ns_data);
}

fn build_now_showing_data(s: &UiState) -> crate::saver::NowShowingData {
    use tvdash_core::models::MediaKind;

    let server_name = s
        .server_summary
        .as_ref()
        .and_then(|x| x.name.split(" · ").next())
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
        .unwrap_or_default();

    let mut up_next = if let Some(p) = &s.player
        && p.state == PlayState::Paused
    {
        let mut item = p.item.clone();
        item.resume_ms = (p.position_ms > 0).then_some(p.position_ms);
        if p.duration_ms.is_some() {
            item.duration_ms = p.duration_ms;
        }
        Some(item)
    } else {
        s.lib_continue
            .iter()
            .chain(s.continue_watching.get(&SourceKind::Plex).into_iter().flatten())
            .find(|i| i.source == SourceKind::Plex && i.resume_ms.unwrap_or(0) > 0)
            .or_else(|| {
                s.lib_continue
                    .iter()
                    .chain(s.continue_watching.get(&SourceKind::Plex).into_iter().flatten())
                    .find(|i| i.source == SourceKind::Plex)
            })
            .cloned()
    };

    // For an episode, borrow the show's rating, genre and year if missing on the episode.
    if let Some(ep) = up_next.as_mut()
        && ep.kind == MediaKind::Episode
        && (ep.extra.content_rating.is_none() || ep.extra.genres.is_empty() || ep.extra.year.is_none())
    {
        let show = s
            .lib_start_watching
            .iter()
            .chain(s.recently_added.get(&SourceKind::Plex).into_iter().flatten())
            .find(|m| m.kind == MediaKind::Series && m.title.eq_ignore_ascii_case(&ep.title));
        if let Some(show) = show {
            if ep.extra.content_rating.is_none() {
                ep.extra.content_rating = show.extra.content_rating.clone();
            }
            if ep.extra.genres.is_empty() {
                ep.extra.genres = show.extra.genres.clone();
            }
            if ep.extra.year.is_none() {
                ep.extra.year = show.extra.year;
            }
        }
    }

    let just_added: Vec<(MediaItem, Option<slint::Image>)> = s
        .recently_added
        .get(&SourceKind::Plex)
        .into_iter()
        .flatten()
        .filter(|m| m.kind == MediaKind::Movie)
        .take(2)
        .map(|m| {
            let img = s.posters.peek(&(m.source, m.id.clone())).cloned();
            (m.clone(), img)
        })
        .collect();

    let sw_source: &[MediaItem] = if !s.lib_start_watching.is_empty() {
        &s.lib_start_watching
    } else {
        &s.lib_shelf2_items
    };
    let start_watching: Vec<(MediaItem, Option<slint::Image>)> = sw_source
        .iter()
        .take(2)
        .map(|m| {
            let img = s.posters.peek(&(m.source, m.id.clone())).cloned();
            (m.clone(), img)
        })
        .collect();

    crate::saver::NowShowingData { server_name, up_next, just_added, start_watching }
}
