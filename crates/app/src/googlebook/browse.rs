//! Googlebook Browse all (spec §6.5, board GbookBrowse2): ‹ Library · Movies | TV Series ·
//! note, then the letter keypad (shapes), the results list and a details panel.
//! Data is the shared `Browse` global (the letter index GNOME and Orbit use).
//!
//! Targets: `br:back`, `br:movies`, `br:tv`, `key:<i>` (0 All, 1 #, 2.. A–Z), `res:<i>`, `br:play`.

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::Target;
use crate::focus::Rect;
use crate::{Browse, GbBrowse, GbBrowseRow, LaptopWindow, Library, LibraryLanding};

pub const LETTERS: [&str; 28] = [
    "All", "#", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T",
    "U", "V", "W", "X", "Y", "Z",
];
const BACK: Rect = Rect { x: 232.0, y: 150.0, w: 130.0, h: 64.0 };
const MOVIES: Rect = Rect { x: 379.0, y: 150.0, w: 135.0, h: 64.0 };
const TV: Rect = Rect { x: 517.0, y: 150.0, w: 152.0, h: 64.0 };
const KEY: f32 = 84.0;
const KEY_X0: f32 = 308.0; // centre of the first column
const KEY_Y0: f32 = 322.0; // centre of the first row
const KEY_DX: f32 = 106.0;
const KEY_DY: f32 = 98.0;
const ROW_X: f32 = 758.0;
const ROW_W: f32 = 588.0;
const ROW_Y: f32 = 268.0;
const ROW_H: f32 = 72.0;
/// Rows that fit the 774 px results card.
pub const VISIBLE: usize = 10;
const PLAY: Rect = Rect { x: 1436.0, y: 745.0, w: 129.0, h: 72.0 };

pub fn key_rect(i: usize) -> Rect {
    let (col, row) = ((i % 4) as f32, (i / 4) as f32);
    Rect { x: KEY_X0 + col * KEY_DX - KEY / 2.0, y: KEY_Y0 + row * KEY_DY - KEY / 2.0, w: KEY, h: KEY }
}

fn row_rect(k: f32) -> Rect {
    Rect { x: ROW_X, y: ROW_Y + k * ROW_H, w: ROW_W, h: ROW_H }
}

/// The year from a Browse meta line ("2016 · 2h 30m · 40 min left" → "2016").
pub fn year_of(meta: &str) -> String {
    let first = meta.split(" · ").next().unwrap_or("");
    if first.len() == 4 && first.chars().all(|c| c.is_ascii_digit()) { first.to_string() } else { String::new() }
}

/// Header note: `All · 10 random picks, A–Z`, `B · 12 movies`.
pub fn header_note(letter: usize, count: i32, tv: bool, picks: &str) -> String {
    let name = LETTERS.get(letter).copied().unwrap_or("All");
    if letter == 0 {
        if picks.is_empty() { name.to_string() } else { format!("{name} · {}", picks.replace(" · ", ", ")) }
    } else {
        let noun = match (tv, count == 1) {
            (true, true) => "show",
            (true, false) => "shows",
            (false, true) => "movie",
            (false, false) => "movies",
        };
        format!("{name} · {count} {noun}")
    }
}

/// Keep the focused row on screen.
pub fn scroll_first(first: usize, sel: usize, n: usize) -> usize {
    let first = if sel < first { sel } else if sel >= first + VISIBLE { sel + 1 - VISIBLE } else { first };
    first.min(n.saturating_sub(VISIBLE))
}

/// Fill `GbBrowse`; returns the targets and the one to start on (the current letter key).
pub fn sync(laptop: &LaptopWindow, focused: &str) -> (Vec<Target>, String) {
    let br = laptop.global::<Browse>();
    let gb = laptop.global::<GbBrowse>();
    let tv = laptop.global::<Library>().get_media_tab() == "tv";
    let letter = br.get_letter().max(0) as usize;
    let counts = br.get_letter_counts();
    let items = br.get_items();
    let n = items.row_count();

    let rows: Vec<GbBrowseRow> = (0..n)
        .filter_map(|i| items.row_data(i))
        .map(|it| GbBrowseRow {
            key: it.key,
            title: it.title,
            year: year_of(&it.meta).into(),
            poster: it.poster,
            has_poster: it.has_poster,
        })
        .collect();

    let picks = if letter == 0 { br.get_sort_label().to_string() } else { String::new() };
    let count = counts.row_data(letter).unwrap_or(0);
    gb.set_note(header_note(letter, count, tv, &picks).into());

    let sel = focused.strip_prefix("res:").and_then(|s| s.parse::<usize>().ok());
    let first = match sel {
        Some(i) => scroll_first(gb.get_first().max(0) as usize, i, n),
        None => gb.get_first().max(0) as usize,
    }
    .min(n.saturating_sub(VISIBLE));

    let mut t = vec![
        Target { id: "br:back".into(), rect: BACK },
        Target { id: "br:movies".into(), rect: MOVIES },
        Target { id: "br:tv".into(), rect: TV },
    ];
    for i in 0..LETTERS.len() {
        // Letters with nothing in them stay visible (dimmed) but are skipped.
        let empty = i > 0 && counts.row_data(i).is_some_and(|c| c == 0);
        if !empty {
            t.push(Target { id: format!("key:{i}"), rect: key_rect(i) });
        }
    }
    for i in 0..n {
        t.push(Target { id: format!("res:{i}"), rect: row_rect(i as f32 - first as f32) });
    }
    let has_detail = n > 0 && !laptop.global::<LibraryLanding>().get_focus().rating_key.is_empty();
    if has_detail {
        t.push(Target { id: "br:play".into(), rect: PLAY });
    }

    gb.set_rows(ModelRc::new(VecModel::from(rows)));
    gb.set_first(first as i32);
    gb.set_has_detail(has_detail);
    (t, format!("key:{letter}"))
}

/// Focus moved: a result fills the details panel. True when the page needs a resync.
pub fn on_focus(laptop: &LaptopWindow, id: &str) -> bool {
    if let Some(i) = id.strip_prefix("res:").and_then(|s| s.parse::<usize>().ok()) {
        crate::bridge::library::focus_browse_item(laptop, i);
        return true;
    }
    false
}

/// Close Browse all, back to the Library shelves on **Browse all**.
pub fn close(laptop: &LaptopWindow) -> String {
    laptop.global::<Library>().invoke_set_browse_all(false);
    laptop.global::<GbBrowse>().set_first(0);
    "shelf:browse".into()
}

/// OK on a Browse target. Returns an id to move focus to, if any.
pub fn activate(laptop: &LaptopWindow, id: &str) -> Option<String> {
    let lib = laptop.global::<Library>();
    let br = laptop.global::<Browse>();
    match id {
        "br:back" => return Some(close(laptop)),
        "br:movies" => lib.invoke_set_media_tab("movies".into()),
        "br:tv" => lib.invoke_set_media_tab("tv".into()),
        "br:play" => {
            let key = laptop.global::<LibraryLanding>().get_focus().rating_key;
            if !key.is_empty() {
                lib.invoke_play_key(key, true);
            }
        }
        _ => {
            if let Some(i) = id.strip_prefix("key:").and_then(|s| s.parse::<i32>().ok()) {
                laptop.global::<GbBrowse>().set_first(0);
                br.invoke_set_letter(i);
            } else if let Some(row) = id.strip_prefix("res:").and_then(|s| s.parse::<usize>().ok()) {
                if let Some(it) = br.get_items().row_data(row) {
                    br.invoke_activate(it.key);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keypad_matches_board() {
        assert_eq!(key_rect(0), Rect { x: 266.0, y: 280.0, w: 84.0, h: 84.0 });
        assert_eq!(key_rect(3).x + 42.0, 626.0); // B
        assert_eq!(key_rect(27).y + 42.0, 910.0); // Z, last row
    }

    #[test]
    fn year_only_from_meta() {
        assert_eq!(year_of("2016 · 1h 56m"), "2016");
        assert_eq!(year_of("2 seasons"), "");
        assert_eq!(year_of(""), "");
    }

    #[test]
    fn header_note_reads_like_the_board() {
        assert_eq!(header_note(0, 120, false, "10 random picks · A–Z"), "All · 10 random picks, A–Z");
        assert_eq!(header_note(3, 12, false, ""), "B · 12 movies");
        assert_eq!(header_note(3, 1, true, ""), "B · 1 show");
    }

    #[test]
    fn results_scroll() {
        assert_eq!(scroll_first(0, 9, 30), 0);
        assert_eq!(scroll_first(0, 10, 30), 1);
        assert_eq!(scroll_first(12, 4, 30), 4);
        assert_eq!(scroll_first(0, 5, 6), 0);
    }
}
