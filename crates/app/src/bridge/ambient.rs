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
    STATE.with_borrow_mut(|s| {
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
    });
    crate::clock_face::refresh(laptop);
}
