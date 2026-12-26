//! Guess the movie on screen. The rules are in `guess`.

use slint::{ComponentHandle, Image, Model};
use tvdash_core::Command;
use tvdash_core::models::MediaItem;

use crate::{LaptopWindow, Saver, SaverClueCard, SaverGuessTile};
use super::{default_clue_cards, guess, GuessSlot, SaverRuntime, RT};

pub(super) fn pick_guess_movie(rt: &SaverRuntime, avoid_id: Option<&str>) -> Option<MediaItem> {
    let playable: Vec<&MediaItem> = rt
        .pool
        .iter()
        .filter(|m| {
            guess::playable(&m.title)
                && m.extra.art.is_some()
                && m.extra.year.is_some()
                && m.duration_ms.unwrap_or(0) > 0
                && !rt.failed_art_ids.contains(&m.id)
                && avoid_id != Some(m.id.as_str())
        })
        .collect();
    if playable.is_empty() {
        return None;
    }
    // Prefer a movie not in the last 200 shown this session; safety net: use pool anyway if all seen.
    playable
        .iter()
        .find(|m| !rt.seen_guess.iter().any(|s| s == &m.id))
        .or_else(|| playable.first())
        .map(|m| (*m).clone())
}

pub(super) fn reset_guess_ui(laptop: &LaptopWindow) {
    let saver = laptop.global::<Saver>();
    saver.set_guess_has_art(false);
    saver.set_guess_image(Image::default());
    saver.set_guess_revealed(false);
    saver.set_guess_heading("Finding a movie…".into());
    saver.set_guess_countdown("".into());
    RT.with_borrow_mut(|rt| {
        rt.guess_last_heading = "Finding a movie…".into();
        rt.guess_last_countdown.clear();
        rt.guess_tiles.set_vec(Vec::new());
        for (i, card) in default_clue_cards().into_iter().enumerate() {
            rt.guess_clues.set_row_data(i, card);
        }
    });
}

pub(super) fn tick_guess(laptop: &LaptopWindow) {
    enum Tick {
        None,
        Render,
        Advance,
    }
    let step = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.face != "guess" {
            return Tick::None;
        }
        let has_current = rt.guess_current.as_ref().is_some_and(|s| s.art.is_some());
        if !has_current {
            return Tick::None;
        }
        if rt.guess_secs + 1 < guess::ROUND_SECS {
            rt.guess_secs += 1;
            return Tick::Render;
        }
        // End of reveal: advance if next movie's art is ready, else hold reveal.
        if rt.guess_next.as_ref().is_some_and(|s| s.art.is_some()) {
            Tick::Advance
        } else {
            rt.guess_waiting_next = true;
            Tick::None
        }
    });
    match step {
        Tick::None => {}
        Tick::Render => render_guess_stage(laptop),
        Tick::Advance => advance_guess_round(laptop),
    }
}

pub(super) fn advance_guess_round(laptop: &LaptopWindow) {
    let ready = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.face != "guess" {
            return false;
        }
        if let Some(new_pool) = rt.pending_pool.take() {
            rt.pool = new_pool;
            rt.failed_art_ids.clear();
        }
        let Some(next) = rt.guess_next.take() else { return false };
        let next_id = next.item.id.clone();
        rt.guess_current = Some(next);
        rt.remember_guess(&next_id);
        rt.guess_secs = 0;
        rt.guess_waiting_next = false;
        rt.guess_last_sharpness = None;

        // Preload the next movie for the upcoming round.
        if let Some(m) = pick_guess_movie(rt, Some(&next_id)) {
            let cmd = Command::LoadSaverArt { generation: rt.generation, item: m.clone() };
            rt.guess_next = Some(GuessSlot { item: m, art: None });
            rt.send(cmd);
        }
        true
    });
    if ready {
        render_guess_stage(laptop);
    }
}

pub(super) fn render_guess_stage(laptop: &LaptopWindow) {
    let saver = laptop.global::<Saver>();
    RT.with_borrow_mut(|rt| {
        let Some(slot) = &rt.guess_current else { return };
        let Some(art) = &slot.art else { return };

        let st = guess::stage(rt.guess_secs);
        let (heading, countdown) = guess_countdown_text(st);
        if rt.guess_last_heading != heading {
            rt.guess_last_heading = heading.to_string();
            saver.set_guess_heading(heading.into());
        }
        if rt.guess_last_countdown != countdown {
            rt.guess_last_countdown = countdown.clone();
            saver.set_guess_countdown(countdown.into());
        }

        if rt.guess_last_sharpness != Some(st.sharpness) {
            rt.guess_last_sharpness = Some(st.sharpness);
            let img = if st.revealed {
                art.backdrop.clone()
            } else {
                art.mosaics[(st.sharpness as usize).min(3)].clone()
            };
            saver.set_guess_revealed(st.revealed);
            saver.set_guess_image(img);
            saver.set_guess_has_art(true);
        }

        // Letter tiles
        let raw_tiles = guess::tiles(&slot.item.title, st);
        let (tile_w, gap, space_w, font_px) = guess_tile_layout(&raw_tiles);
        saver.set_guess_tile_w(tile_w);
        saver.set_guess_tile_gap(gap);
        saver.set_guess_space_w(space_w);
        saver.set_guess_tile_font(font_px);

        let ui_tiles: Vec<SaverGuessTile> = raw_tiles
            .iter()
            .map(|t| match t {
                None => SaverGuessTile { kind: "space".into(), ch: "".into(), shown: false },
                Some((c, shown)) => {
                    let kind = if c.is_alphanumeric() { "letter" } else { "punct" };
                    SaverGuessTile { kind: kind.into(), ch: c.to_string().into(), shown: *shown }
                }
            })
            .collect();
        if rt.guess_tiles.row_count() == ui_tiles.len() {
            for (i, t) in ui_tiles.into_iter().enumerate() {
                if rt.guess_tiles.row_data(i).as_ref() != Some(&t) {
                    rt.guess_tiles.set_row_data(i, t);
                }
            }
        } else {
            rt.guess_tiles.set_vec(ui_tiles);
        }

        // 5 Clue cards
        let values = [
            slot.item.extra.year.map(|y| y.to_string()).unwrap_or_else(|| "Not listed".into()),
            slot.item.extra.genres.first().cloned().unwrap_or_else(|| "Not listed".into()),
            format_guess_length(slot.item.duration_ms),
            slot.item.extra.content_rating.clone().unwrap_or_else(|| "Not listed".into()),
            slot.item.extra.cast.first().cloned().unwrap_or_else(|| "Not listed".into()),
        ];
        let labels = ["Year", "Genre", "Length", "Rated", "Starring"];
        for i in 0..5 {
            let card = SaverClueCard {
                label: labels[i].into(),
                value: values[i].as_str().into(),
                turned: st.revealed || (i as u32) < st.clues,
            };
            if rt.guess_clues.row_data(i).as_ref() != Some(&card) {
                rt.guess_clues.set_row_data(i, card);
            }
        }
    });
}

/// Compute `(tile_w, gap, space_w, font_px)` so all tiles fit within 1760 px (spec §5).
pub(crate) fn guess_tile_layout(tiles: &[Option<(char, bool)>]) -> (f32, f32, f32, f32) {
    const MAX_W: f32 = 1760.0;
    const BASE_TILE: f32 = 124.0;
    const BASE_GAP: f32 = 12.0;
    const BASE_SPACE: f32 = 36.0;
    const BASE_FONT: f32 = 96.0;

    if tiles.is_empty() {
        return (BASE_TILE, BASE_GAP, BASE_SPACE, BASE_FONT);
    }
    let cells_base: f32 = tiles
        .iter()
        .map(|t| match t {
            None => BASE_SPACE,
            Some((c, _)) if c.is_alphanumeric() => BASE_TILE,
            Some(_) => BASE_TILE * 0.55,
        })
        .sum();
    let gaps = tiles.len().saturating_sub(1) as f32;
    let raw = cells_base + BASE_GAP * gaps;
    if raw <= MAX_W {
        return (BASE_TILE, BASE_GAP, BASE_SPACE, BASE_FONT);
    }
    let g = (BASE_GAP * (MAX_W / raw)).clamp(10.0, BASE_GAP);
    let avail = (MAX_W - g * gaps).max(0.0);
    let s = (avail / cells_base).min(1.0);
    let tw = (BASE_TILE * s).clamp(60.0, BASE_TILE);
    let sw = (BASE_SPACE * s).clamp(18.0, BASE_SPACE);
    let font = (BASE_FONT * s).clamp(46.0, BASE_FONT);
    (tw, g, sw, font)
}

/// Heading and top-right countdown text for a Guess stage (spec §5).
pub(crate) fn guess_countdown_text(st: guess::Stage) -> (&'static str, String) {
    if st.revealed {
        ("It was…", format!("Next movie in {} s", st.next_in))
    } else if st.clues >= guess::CLUES {
        ("Guess the movie", format!("Answer in {} s", st.next_in))
    } else {
        ("Guess the movie", format!("Next clue in {} s", st.next_in))
    }
}

/// `"1 h 52 min"` / `"48 min"` / `"2 h"` for Guess's Length card.
pub(crate) fn format_guess_length(duration_ms: Option<u64>) -> String {
    let mins = (duration_ms.unwrap_or(0) / 1000).div_ceil(60) as u32;
    match (mins / 60, mins % 60) {
        (0, 0) => "Not listed".into(),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}
