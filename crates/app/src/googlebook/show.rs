//! Googlebook Show page (spec §6.7, board GbookShow2): hero (eyebrow, title, meta, summary,
//! Resume S3 E10 · Trailer) over a bottom sheet with Seasons (2-across pills), Episodes
//! (scrolling rows) and the Episode panel. Data is `ShowPageState` (shared).
//!
//! Targets: `back` (shell), `sh:play`, `sh:trailer`, `season:<i>`, `ep:<i>`, `sh:ep-play`.

use std::cell::RefCell;

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::Target;
use crate::focus::Rect;
use crate::{EpisodeRowData, GbEpRow, GbShow, LaptopWindow, ShowPageState};

const BUTTON_Y: f32 = 392.0;
const BUTTON_H: f32 = 80.0;
const PILL_X: f32 = 232.0;
const PILL_DX: f32 = 180.0;
const PILL_Y: f32 = 685.0;
const PILL_DY: f32 = 125.0;
const PILL_W: f32 = 160.0;
const PILL_H: f32 = 96.0;
/// Season rows that fit the sheet (six seasons).
pub const SEASON_ROWS: usize = 3;
const EP_X: f32 = 636.0;
const EP_W: f32 = 750.0;
const EP_Y: f32 = 678.0;
const EP_H: f32 = 62.0;
/// Episode rows on screen at once.
pub const EP_ROWS: usize = 6;
const EP_PLAY: Rect = Rect { x: 1444.0, y: 952.0, w: 152.0, h: 64.0 }; // under the 3-line summary

thread_local! {
    /// (show, season, episode count) last laid out: a change re-scrolls to the up-next episode.
    static SEEN: RefCell<(String, String, usize)> = RefCell::new(Default::default());
}

/// "S3 · E10" → "S3 E10".
pub fn compact(label: &str) -> String {
    label.replace(" · ", " ")
}

/// `UP NEXT · S3 E10 · 26 MIN LEFT`, `UP NEXT · S1 E1`, or `SERIES` with nothing up next.
pub fn eyebrow(up_next_label: &str, left: &str) -> String {
    if up_next_label.is_empty() {
        return "SERIES".into();
    }
    let mut s = format!("UP NEXT · {}", compact(up_next_label));
    if !left.is_empty() {
        s.push_str(&format!(" · {}", left.to_uppercase()));
    }
    s
}

/// The hero's main button: `Resume S3 E10`, `Play S3 E10`, or `Play S1 E1` from the start.
pub fn play_label(up_next_label: &str, can_resume: bool) -> String {
    match (up_next_label.is_empty(), can_resume) {
        (true, _) => "Play S1 E1".into(),
        (false, true) => format!("Resume {}", compact(up_next_label)),
        (false, false) => format!("Play {}", compact(up_next_label)),
    }
}

/// First visible row so `sel` shows, with one row of context above it when possible.
pub fn scroll_to(sel: usize, n: usize, rows: usize) -> usize {
    sel.saturating_sub(1).min(n.saturating_sub(rows))
}

/// Keep `sel` in a window of `rows` starting at `first`.
pub fn keep_visible(first: usize, sel: usize, n: usize, rows: usize) -> usize {
    let first = if sel < first { sel } else if sel >= first + rows { sel + 1 - rows } else { first };
    first.min(n.saturating_sub(rows))
}

/// The Episode panel line: `S3 · 43 min · 26 min left` (the row meta already carries the
/// time left, `watched` or `season finale`).
pub fn episode_line(season: i32, ep: &EpisodeRowData) -> String {
    match (season > 0, ep.meta.is_empty()) {
        (true, false) => format!("S{season} · {}", ep.meta),
        (true, true) => format!("S{season}"),
        (false, _) => ep.meta.to_string(),
    }
}

/// An episode row’s right-hand text: `✓ Watched`, `26 min left`, or the runtime.
pub fn row_status(ep: &EpisodeRowData) -> String {
    if ep.watched {
        "✓ Watched".into()
    } else if !ep.left.is_empty() {
        ep.left.to_string()
    } else {
        ep.meta.split(" · ").next().unwrap_or("").to_string()
    }
}

fn pill_rect(i: usize, first_row: usize) -> Rect {
    let row = (i / 2) as f32 - first_row as f32;
    Rect { x: PILL_X + (i % 2) as f32 * PILL_DX, y: PILL_Y + row * PILL_DY, w: PILL_W, h: PILL_H }
}

fn ep_rect(i: usize, first: usize) -> Rect {
    Rect { x: EP_X, y: EP_Y + (i as f32 - first as f32) * EP_H, w: EP_W, h: EP_H - 4.0 }
}

/// Fill `GbShow`; targets and the first one (the main play button).
pub fn sync(laptop: &LaptopWindow, focused: &str) -> (Vec<Target>, String) {
    let sp = laptop.global::<ShowPageState>();
    let gs = laptop.global::<GbShow>();
    if sp.get_loading() || sp.get_title().is_empty() {
        return (Vec::new(), "back".into());
    }
    let label = sp.get_up_next_label().to_string();
    gs.set_eyebrow(eyebrow(&label, &sp.get_up_next_left()).into());
    gs.set_play_label(play_label(&label, sp.get_can_resume()).into());

    let seasons = sp.get_seasons();
    let ns = seasons.row_count();
    let sel_season = (0..ns).find(|&i| seasons.row_data(i).is_some_and(|s| s.rating_key == sp.get_selected_season()));
    let season_num = sel_season.and_then(|i| seasons.row_data(i)).map(|s| s.index).unwrap_or(0);
    let eps = sp.get_episodes();
    let ne = eps.row_count();
    let up_next = (0..ne).find(|&i| eps.row_data(i).is_some_and(|e| e.rating_key == sp.get_up_next_key()));

    // A new show / season / episode list: scroll to the up-next episode and show it.
    let seen = (sp.get_rating_key().to_string(), sp.get_selected_season().to_string(), ne);
    let changed = SEEN.with_borrow_mut(|s| {
        let changed = *s != seen;
        *s = seen.clone();
        changed
    });
    let mut ep_first = gs.get_ep_first().max(0) as usize;
    let mut season_first = gs.get_season_first().max(0) as usize;
    if changed {
        ep_first = scroll_to(up_next.unwrap_or(0), ne, EP_ROWS);
        season_first = keep_visible(0, sel_season.unwrap_or(0) / 2, ns.div_ceil(2), SEASON_ROWS);
        if let Some(ep) = up_next.or((ne > 0).then_some(0)).and_then(|i| eps.row_data(i)) {
            sp.set_focused_episode(ep);
        }
    }
    // Focus moves the windows and the Episode panel.
    if let Some(i) = focused.strip_prefix("ep:").and_then(|s| s.parse::<usize>().ok()) {
        ep_first = keep_visible(ep_first, i, ne, EP_ROWS);
        if let Some(ep) = eps.row_data(i)
            && sp.get_focused_episode().rating_key != ep.rating_key
        {
            sp.set_focused_episode(ep);
        }
    }
    if let Some(i) = focused.strip_prefix("season:").and_then(|s| s.parse::<usize>().ok()) {
        season_first = keep_visible(season_first, i / 2, ns.div_ceil(2), SEASON_ROWS);
    }
    let rows: Vec<GbEpRow> = (0..ne)
        .filter_map(|i| eps.row_data(i))
        .map(|e| GbEpRow {
            num: e.num.trim_start_matches('0').to_string().into(),
            status: row_status(&e).into(),
            title: e.title,
            watched: e.watched,
            progress: e.progress,
            thumb: e.thumb,
            has_thumb: e.has_thumb,
        })
        .collect();
    gs.set_rows(ModelRc::new(VecModel::from(rows)));
    gs.set_ep_first(ep_first as i32);
    gs.set_season_first(season_first as i32);
    gs.set_season_num(season_num);
    let fe = sp.get_focused_episode();
    gs.set_episode_line(episode_line(season_num, &fe).into());

    let mut t = Vec::new();
    let w = gs.get_play_label().chars().count() as f32 * 13.0 + 88.0;
    t.push(Target { id: "sh:play".into(), rect: Rect { x: 232.0, y: BUTTON_Y, w, h: BUTTON_H } });
    if sp.get_has_trailer() {
        t.push(Target { id: "sh:trailer".into(), rect: Rect { x: 232.0 + w + 12.0, y: BUTTON_Y, w: 122.0, h: BUTTON_H } });
    }
    for i in 0..ns {
        t.push(Target { id: format!("season:{i}"), rect: pill_rect(i, season_first) });
    }
    for i in 0..ne {
        t.push(Target { id: format!("ep:{i}"), rect: ep_rect(i, ep_first) });
    }
    if !fe.rating_key.is_empty() {
        t.push(Target { id: "sh:ep-play".into(), rect: EP_PLAY });
    }
    (t, "sh:play".into())
}

/// True when focus on this page changes what is drawn (episode panel, scrolled lists).
pub fn on_focus(id: &str) -> bool {
    id.starts_with("ep:") || id.starts_with("season:")
}

/// OK on a Show target.
pub fn activate(laptop: &LaptopWindow, id: &str) {
    let sp = laptop.global::<ShowPageState>();
    match id {
        "sh:play" => {
            let key = sp.get_up_next_key();
            if key.is_empty() {
                sp.invoke_play_first();
            } else {
                sp.invoke_play_episode(key, sp.get_can_resume());
            }
        }
        "sh:trailer" => sp.invoke_play_trailer(),
        "sh:ep-play" => {
            let ep = sp.get_focused_episode();
            if !ep.rating_key.is_empty() {
                sp.invoke_play_episode(ep.rating_key, ep.can_resume);
            }
        }
        _ => {
            if let Some(i) = id.strip_prefix("season:").and_then(|s| s.parse::<usize>().ok()) {
                if let Some(t) = sp.get_seasons().row_data(i)
                    && t.rating_key != sp.get_selected_season()
                {
                    sp.invoke_select_season(t.rating_key);
                }
            } else if let Some(i) = id.strip_prefix("ep:").and_then(|s| s.parse::<usize>().ok())
                && let Some(ep) = sp.get_episodes().row_data(i)
            {
                sp.invoke_play_episode(ep.rating_key, ep.can_resume);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_text_from_up_next() {
        assert_eq!(eyebrow("S3 · E10", "26 min left"), "UP NEXT · S3 E10 · 26 MIN LEFT");
        assert_eq!(eyebrow("S1 · E1", ""), "UP NEXT · S1 E1");
        assert_eq!(eyebrow("", ""), "SERIES");
        assert_eq!(play_label("S3 · E10", true), "Resume S3 E10");
        assert_eq!(play_label("S3 · E10", false), "Play S3 E10");
        assert_eq!(play_label("", false), "Play S1 E1");
    }

    #[test]
    fn episodes_scroll_to_up_next() {
        // 22 episodes, up next E10 (index 9): rows 9–14 with E9 above it.
        assert_eq!(scroll_to(9, 22, EP_ROWS), 8);
        assert_eq!(scroll_to(0, 22, EP_ROWS), 0);
        assert_eq!(scroll_to(21, 22, EP_ROWS), 16);
        assert_eq!(keep_visible(8, 14, 22, EP_ROWS), 9);
        assert_eq!(keep_visible(8, 3, 22, EP_ROWS), 3);
    }

    #[test]
    fn episode_line_reads_like_the_board() {
        let ep = EpisodeRowData { meta: "43 min · 26 min left".into(), left: "26m left".into(), ..Default::default() };
        assert_eq!(episode_line(3, &ep), "S3 · 43 min · 26 min left");
        assert_eq!(row_status(&ep), "26m left");
        let done = EpisodeRowData { meta: "43 min · watched".into(), watched: true, ..Default::default() };
        assert_eq!(row_status(&done), "✓ Watched");
        let fin = EpisodeRowData { meta: "44 min · season finale".into(), ..Default::default() };
        assert_eq!(row_status(&fin), "44 min");
        assert_eq!(episode_line(0, &fin), "44 min · season finale");
    }

    #[test]
    fn season_pills_two_across() {
        assert_eq!(pill_rect(0, 0), Rect { x: 232.0, y: 685.0, w: 160.0, h: 96.0 });
        assert_eq!(pill_rect(3, 0).x, 412.0);
        assert_eq!(pill_rect(4, 0).y, 935.0);
        assert_eq!(pill_rect(4, 1).y, 810.0); // scrolled down one row
    }
}
