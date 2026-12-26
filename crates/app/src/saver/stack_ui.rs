//! Stack on screen. The game is in `stack`.

use chrono::Timelike;
use slint::{ComponentHandle, Image};

use crate::{LaptopWindow, Saver, SaverClockCell, SaverStackCell};
use super::{format_clock_parts, format_guess_length, stack, SaverRuntime, RT};

pub(super) fn init_stack_game(rt: &mut SaverRuntime) {
    let sizes: Vec<usize> = rt
        .pool
        .iter()
        .map(|m| stack::blocks_for((m.duration_ms.unwrap_or(0) / 1000) as u32))
        .collect();
    let Some(mut g) = stack::Game::new(sizes, rand::random()) else {
        rt.stack_game = None;
        return;
    };
    // Pre-fill the well by 600 steps without counting those rows (spec §6.1).
    for _ in 0..600 {
        g.step();
    }
    if !g.full.is_empty() {
        g.step();
    }
    g.rows_cleared = 0;
    rt.stack_game = Some(g);
    rt.stack_game_rows_counted = 0;
    rt.stack_clear_hold = 0;
}

pub(super) fn reset_stack_ui(laptop: &LaptopWindow) {
    let saver = laptop.global::<Saver>();
    saver.set_stack_kicker("".into());
    saver.set_stack_big("".into());
    saver.set_stack_big_long(false);
    saver.set_stack_small("".into());
    saver.set_stack_next_has_poster(false);
    saver.set_stack_next_poster(Image::default());
    saver.set_stack_next_title("".into());
    saver.set_stack_next_len("".into());
    RT.with_borrow_mut(|rt| {
        rt.stack_cells.set_vec(Vec::new());
        rt.stack_clear_rows.set_vec(Vec::new());
    });
}

pub(super) fn refresh_stack_clock_and_rows(laptop: &LaptopWindow) {
    let now = crate::clock::now_local();
    let (fmt, _) = crate::clock::format();
    let (time, _, _) = format_clock_parts(now, fmt);
    let (cells, cell_px) = clock_bitmap_cells(&time);
    let saver = laptop.global::<Saver>();

    RT.with_borrow_mut(|rt| {
        // Midnight reset for rows cleared today/tonight (spec §6.1).
        if rt.stack_rows_date != Some(now.date()) {
            rt.stack_rows_date = Some(now.date());
            rt.stack_rows_total = 0;
        }
        rt.stack_clock_cells.set_vec(cells);
        saver.set_stack_clock_cell_px(cell_px);
        saver.set_stack_rows_count(rt.stack_rows_total.to_string().into());
        saver.set_stack_rows_label(rows_cleared_label(rt.stack_rows_total, now.hour()).into());
    });
}

pub(super) fn step_stack(laptop: &LaptopWindow) {
    let now = crate::clock::now_local();
    let should_render = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.face != "stack" {
            return false;
        }
        if rt.stack_game.is_none() {
            return false;
        }
        if rt.stack_clear_hold > 0 {
            rt.stack_clear_hold -= 1;
            return false;
        }
        let Some(g) = rt.stack_game.as_mut() else { return false };
        let was_clearing = !g.full.is_empty();
        g.step();

        if !g.full.is_empty() {
            // Flash cream bars for 1.6 s (4 × 400 ms ticks) before the next step clears them.
            rt.stack_clear_hold = 4;
        } else if g.rows_cleared > rt.stack_game_rows_counted {
            let delta = g.rows_cleared - rt.stack_game_rows_counted;
            rt.stack_game_rows_counted = g.rows_cleared;
            if rt.stack_rows_date != Some(now.date()) {
                rt.stack_rows_date = Some(now.date());
                rt.stack_rows_total = 0;
            }
            rt.stack_rows_total += delta;
        }

        // Swap in a 60-min refreshed pool at a natural break (just cleared or emptied well).
        let well_empty = rt.stack_game.as_ref().is_some_and(|g| g.blocks().len() <= 5);
        if (was_clearing || well_empty) && rt.pending_pool.is_some() {
            if let Some(new_pool) = rt.pending_pool.take() {
                rt.pool = new_pool;
                rt.stack_posters.clear();
                init_stack_game(rt);
            }
        }
        true
    });
    if should_render {
        render_stack(laptop);
    }
}

pub(super) fn render_stack(laptop: &LaptopWindow) {
    let now = crate::clock::now_local();
    let saver = laptop.global::<Saver>();

    RT.with_borrow_mut(|rt| {
        let Some(g) = &rt.stack_game else { return };

        // Blocks (settled + falling)
        let mut cells = Vec::with_capacity(228);
        for (x, y, b) in g.blocks() {
            let poster = rt.pool.get(b.movie).and_then(|m| rt.stack_posters.get(&m.id));
            let (has_poster, img, cx, cy, cw, ch) = match poster {
                Some((img, pw, ph)) => {
                    let (cx, cy, cw, ch) = stack::poster_clip(b, *pw, *ph);
                    (true, img.clone(), cx, cy, cw, ch)
                }
                None => (false, Image::default(), 0, 0, 0, 0),
            };
            cells.push(SaverStackCell {
                x,
                y,
                has_poster,
                poster: img,
                clip_x: cx,
                clip_y: cy,
                clip_w: cw,
                clip_h: ch,
            });
        }
        rt.stack_cells.set_vec(cells);

        // Full-row flash bars
        let bars: Vec<i32> = g.full.iter().map(|&r| r as i32).collect();
        rt.stack_clear_rows.set_vec(bars);

        // Bottom left: Cleared vs Falling now
        if !g.full.is_empty() {
            let n = g.full.len();
            saver.set_stack_kicker("Cleared".into());
            saver.set_stack_big(format!("{n} {}", if n == 1 { "row" } else { "rows" }).into());
            saver.set_stack_big_long(false);
            saver.set_stack_small(format!("{} hours of movies", n * 6).into());
        } else if let Some(p) = &g.piece
            && let Some(m) = rt.pool.get(p.movie)
        {
            let blocks = stack::blocks_for((m.duration_ms.unwrap_or(0) / 1000) as u32);
            let len = format_guess_length(m.duration_ms);
            let (big, is_long) = truncate_stack_title(&m.title);
            saver.set_stack_kicker("Falling now".into());
            saver.set_stack_big(big.into());
            saver.set_stack_big_long(is_long);
            saver.set_stack_small(format!("{len}, so {blocks} blocks").into());
        }

        // Right column: Next movie
        if let Some(next_m) = rt.pool.get(g.next_movie()) {
            let poster = rt.stack_posters.get(&next_m.id).map(|(img, _, _)| img.clone());
            saver.set_stack_next_has_poster(poster.is_some());
            saver.set_stack_next_poster(poster.unwrap_or_default());
            saver.set_stack_next_title(next_m.title.as_str().into());
            saver.set_stack_next_len(format_guess_length(next_m.duration_ms).into());
        }

        // Right column bottom: rows cleared total
        saver.set_stack_rows_count(rt.stack_rows_total.to_string().into());
        saver.set_stack_rows_label(rows_cleared_label(rt.stack_rows_total, now.hour()).into());
    });
}

/// 3×5 block-font cells for Stack's clock, plus cell size (42 px for 1-digit hour, 33 px for 2-digit).
pub(crate) fn clock_bitmap_cells(time: &str) -> (Vec<SaverClockCell>, i32) {
    fn glyph(ch: char) -> &'static [&'static str] {
        match ch {
            '0' => &["###", "#.#", "#.#", "#.#", "###"],
            '1' => &["..#", "..#", "..#", "..#", "..#"],
            '2' => &["###", "..#", "###", "#..", "###"],
            '3' => &["###", "..#", "###", "..#", "###"],
            '4' => &["#.#", "#.#", "###", "..#", "..#"],
            '5' => &["###", "#..", "###", "..#", "###"],
            '6' => &["###", "#..", "###", "#.#", "###"],
            '7' => &["###", "..#", "..#", "..#", "..#"],
            '8' => &["###", "#.#", "###", "#.#", "###"],
            '9' => &["###", "#.#", "###", "..#", "###"],
            ':' => &[".", "#", ".", "#", "."],
            _ => &[],
        }
    }
    let cell_px = if time.chars().count() >= 5 { 33 } else { 42 };
    let mut cells = Vec::new();
    let mut col_offset = 0i32;
    for (idx, ch) in time.chars().enumerate() {
        let g = glyph(ch);
        if g.is_empty() {
            continue;
        }
        if idx > 0 {
            col_offset += 1;
        }
        let width = g[0].len() as i32;
        for (r, line) in g.iter().enumerate() {
            for (c, b) in line.bytes().enumerate() {
                if b == b'#' {
                    cells.push(SaverClockCell { col: col_offset + c as i32, row: r as i32 });
                }
            }
        }
        col_offset += width;
    }
    (cells, cell_px)
}

/// `"rows cleared today"` before 5 PM, `"rows cleared tonight"` from 5 PM on (spec §6.1).
pub(crate) fn rows_cleared_label(count: u32, hour: u32) -> &'static str {
    match (count == 1, hour < 17) {
        (true, true) => "row cleared today",
        (true, false) => "row cleared tonight",
        (false, true) => "rows cleared today",
        (false, false) => "rows cleared tonight",
    }
}

/// Long titles shrink to 64 px (two lines) and trim with `…` (spec §6.1).
pub(crate) fn truncate_stack_title(title: &str) -> (String, bool) {
    let chars: Vec<char> = title.chars().collect();
    if chars.len() <= 14 {
        (title.to_string(), false)
    } else if chars.len() <= 28 {
        (title.to_string(), true)
    } else {
        let trimmed: String = chars[..27].iter().collect();
        (format!("{}…", trimmed.trim_end()), true)
    }
}
