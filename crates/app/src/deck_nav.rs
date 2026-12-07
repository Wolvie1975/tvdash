//! Control Deck page navigation & key handling (§2.4).

use slint::{ComponentHandle, Model};

use crate::{DeckUi, LaptopWindow};

/// Navigate to a Deck page (triggered by SideColumn or Back).
pub fn navigate(laptop: &LaptopWindow, page: &str) {
    let ui = laptop.global::<DeckUi>();
    ui.set_page(page.into());
    if page == "library" {
        crate::bridge::ensure_library_loaded(laptop);
    } else if page == "sports" {
        let sp = laptop.global::<crate::Sports>();
        if sp.get_rows().row_count() == 0 && !sp.get_loading() && sp.get_error().is_empty() {
            sp.invoke_load(sp.get_schedule(), 0);
        }
        let sb = laptop.global::<crate::Scoreboard>();
        if sb.get_rows().row_count() == 0 && !sb.get_loading() && sb.get_error().is_empty() {
            sb.invoke_load(sb.get_day(), sb.get_show(), sb.get_final_only());
        }
    }
}

/// Go back one level in Control Deck.
pub fn back(laptop: &LaptopWindow) -> bool {
    let ui = laptop.global::<DeckUi>();
    let cur = ui.get_page();
    let prev = match cur.as_str() {
        "movie" | "show" | "collection" => "library",
        "screens" | "face" => "settings",
        "library" | "apps" | "sports" | "settings" => "home",
        _ => return false,
    };
    ui.set_page(prev.into());
    true
}
