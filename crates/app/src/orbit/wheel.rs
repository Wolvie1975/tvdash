//! Orbit's Show page: draws the rings of seasons and episodes, and finds the wedge under the mouse
//! (§4.2–§4.3).

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::focus::Dir;
use crate::ring_geom::{clock_arc_path, clock_polar, wedge_hit, wedge_path};
use crate::{LaptopWindow, OrbitWedge, OrbitWheel, SeasonTabData, ShowPageState};
use crate::words;

pub const WHEEL_BOX: f32 = 872.0;
pub const WHEEL_CX: f32 = WHEEL_BOX * 0.5; // 436.0
pub const WHEEL_CY: f32 = WHEEL_BOX * 0.5;
pub const SEASON_R1: f32 = 140.0;
pub const SEASON_R2: f32 = 252.0;
pub const EP_R1: f32 = 262.0;
pub const EP_R2: f32 = 412.0;
pub const HUB_R: f32 = 128.0;
pub const PULL_PX: f32 = 16.0;

/// Gap between wedges per §4.2: `min(1.4°, 12% of step)`.
pub fn wedge_gap_deg(count: usize) -> f32 {
    if count <= 1 {
        return 0.0;
    }
    let step = 360.0 / count as f32;
    1.4_f32.min(step * 0.12)
}

/// Season wedge label per §4.2: `S3` up to 12 seasons, `3` above that; Specials = `Sp`.
pub fn season_label(index: i32, total_seasons: usize) -> String {
    if index == 0 {
        "Sp".into()
    } else if index < 0 {
        "Ex".into()
    } else if total_seasons <= 12 {
        format!("S{index}")
    } else {
        index.to_string()
    }
}

/// Show episode label on every wedge up to 40, else every 5th wedge + focused (§4.2).
pub fn should_show_ep_label(i: usize, total: usize, focused: usize) -> bool {
    if total <= 40 || i == focused {
        true
    } else {
        (i + 1) % 5 == 0 || i == 0
    }
}


/// The seasons in the order of the ring: Specials and Extras come last.
pub(super) fn seasons(l: &LaptopWindow) -> Vec<SeasonTabData> {
    let mut list: Vec<_> = l.global::<ShowPageState>().get_seasons().iter().collect();
    list.sort_by_key(|t| if t.index == 0 { 1 } else if t.index < 0 { 2 } else { 0 });
    list
}

/// The wedge at this place, which can be the one that's pulled out.
fn hit(l: &LaptopWindow, x: f32, y: f32) -> Option<String> {
    let ow = l.global::<OrbitWheel>();
    let rings = [("season", ow.get_season_wedges(), SEASON_R1, SEASON_R2), ("ep", ow.get_ep_wedges(), EP_R1, EP_R2)];
    let at = |pulled: bool| {
        rings.iter().find_map(|(kind, wedges, inner, outer)| {
            let n = wedges.row_count();
            let (cx, cy, only) = if pulled {
                let i = wedges.iter().position(|w| w.focused)?;
                let (cx, cy) = clock_polar(WHEEL_CX, WHEEL_CY, PULL_PX, 360.0 * (i as f32 + 0.5) / n as f32);
                (cx, cy, Some(i))
            } else {
                (WHEEL_CX, WHEEL_CY, None)
            };
            let i = wedge_hit(cx, cy, *inner, *outer, n, x, y).filter(|i| only.is_none_or(|o| o == *i))?;
            Some(format!("{kind}:{}", wedges.row_data(i)?.rating_key))
        })
    };
    at(true).or_else(|| at(false))
}

pub(super) fn wire(l: &LaptopWindow) {
    let ow = l.global::<OrbitWheel>();
    let w = l.as_weak();
    ow.on_pointer_move(move |x, y| {
        if let Some(l) = w.upgrade()
            && let Some(id) = hit(&l, x, y)
        {
            super::point_at(&l, &id);
        }
    });
    let w = l.as_weak();
    ow.on_pointer_click(move |x, y| {
        let Some(l) = w.upgrade() else { return };
        if let Some(id) = hit(&l, x, y) {
            super::click(&l, &id);
        } else if (x - WHEEL_CX).hypot(y - WHEEL_CY) <= HUB_R {
            // The middle plays what it names.
            super::click(&l, &l.global::<OrbitWheel>().get_hub_target());
        }
    });
    let w = l.as_weak();
    ow.on_scroll(move |delta| {
        if let Some(l) = w.upgrade() {
            super::turn_wheel(&l, if delta > 0.0 { Dir::Down } else { Dir::Up });
        }
    });
}

/// Draw the rings, and what the middle and the card say. `focus` is what has focus; `selected` is the
/// episode they're about.
pub(super) fn draw(laptop: &LaptopWindow, focus: &str, selected: Option<&str>) {
    let sp = laptop.global::<ShowPageState>();
    let ow = laptop.global::<OrbitWheel>();
    let chosen_season = sp.get_selected_season();
    let has_focus = |kind: &str, key: &str| focus.strip_prefix(kind) == Some(key);

    let seasons = seasons(laptop);
    let gap = wedge_gap_deg(seasons.len());
    let step = 360.0 / seasons.len().max(1) as f32;
    let season_wedges = seasons.iter().enumerate().map(|(i, tab)| {
        let (start, end) = (i as f32 * step + gap * 0.5, (i + 1) as f32 * step - gap * 0.5);
        let focused = has_focus("season:", &tab.rating_key);
        let pull = if focused { PULL_PX } else { 0.0 };
        let (path, lx, ly) = wedge_path(WHEEL_CX, WHEEL_CY, SEASON_R1, SEASON_R2, start, end, pull);
        let state = if focused {
            "focused"
        } else if tab.rating_key == chosen_season {
            "selected"
        } else if tab.watched || tab.fraction >= 0.99 {
            "watched"
        } else {
            "unwatched"
        };
        OrbitWedge {
            path: path.into(),
            lx,
            ly,
            label: season_label(tab.index, seasons.len()).into(),
            state: state.into(),
            show_label: true,
            focused,
            rating_key: tab.rating_key.clone(),
            index: i as i32,
            ..Default::default()
        }
    });
    let season_wedges: Vec<_> = season_wedges.collect();

    let episodes: Vec<_> = sp.get_episodes().iter().collect();
    let shown = episodes.iter().position(|e| selected.and_then(|id| id.strip_prefix("ep:")) == Some(e.rating_key.as_str()));
    let gap = wedge_gap_deg(episodes.len());
    let step = 360.0 / episodes.len().max(1) as f32;
    let ep_wedges = episodes.iter().enumerate().map(|(i, ep)| {
        let (start, end) = (i as f32 * step + gap * 0.5, (i + 1) as f32 * step - gap * 0.5);
        let focused = has_focus("ep:", &ep.rating_key);
        let has_part = !ep.watched && ep.progress > 0.01 && ep.progress < 0.99;
        let pull = if focused { PULL_PX } else { 0.0 };
        let (path, lx, ly) = wedge_path(WHEEL_CX, WHEEL_CY, EP_R1, EP_R2, start, end, pull);
        let arc_path = if has_part {
            let sweep = (end - start) * ep.progress.clamp(0.0, 1.0);
            let (cx, cy) = clock_polar(WHEEL_CX, WHEEL_CY, pull, (start + end) / 2.0);
            clock_arc_path(cx, cy, EP_R2 - 4.0, start, start + sweep)
        } else {
            String::new()
        };
        let state = if focused {
            "focused"
        } else if ep.watched {
            "watched"
        } else if has_part {
            "part"
        } else {
            "unwatched"
        };
        OrbitWedge {
            path: path.into(),
            arc_path: arc_path.into(),
            lx,
            ly,
            label: if ep.num.is_empty() { (i + 1).to_string().into() } else { ep.num.clone() },
            state: state.into(),
            show_label: should_show_ep_label(i, episodes.len(), shown.unwrap_or(0)),
            focused,
            has_part,
            rating_key: ep.rating_key.clone(),
            index: i as i32,
        }
    });
    let ep_wedges: Vec<_> = ep_wedges.collect();

    let next = sp.get_up_next_key();
    if let Some((i, ep)) = shown.and_then(|i| Some((i, episodes.get(i)?))) {
        ow.set_hub_kicker(if !next.is_empty() && ep.rating_key == next { words::UP_NEXT.to_uppercase() } else { "SELECTED".into() }.into());
        let season = seasons.iter().find(|s| s.rating_key == chosen_season).map(|s| s.index);
        let title = match season {
            // Extras have no numbers.
            Some(i32::MIN..0) => format!("{} of {}", i + 1, episodes.len()),
            Some(0) => format!("Sp · E{}", ep.num),
            Some(n) => format!("S{n} · E{}", ep.num),
            None => format!("E{}", ep.num),
        };
        ow.set_hub_title(title.into());
        ow.set_hub_sub(if ep.left.is_empty() { ep.meta.clone() } else { ep.left.clone() });
        ow.set_hub_target(slint::format!("ep:{}", ep.rating_key));
        sp.set_focused_episode(ep.clone());
    } else {
        ow.set_hub_kicker(words::UP_NEXT.to_uppercase().into());
        ow.set_hub_title(sp.get_up_next_label());
        ow.set_hub_sub(sp.get_up_next_left());
        ow.set_hub_target("play".into());
    }
    ow.set_season_wedges(ModelRc::new(VecModel::from(season_wedges)));
    ow.set_ep_wedges(ModelRc::new(VecModel::from(ep_wedges)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn season_label_rules() {
        assert_eq!(season_label(0, 6), "Sp");
        assert_eq!(season_label(3, 6), "S3");
        assert_eq!(season_label(3, 12), "S3");
        assert_eq!(season_label(3, 22), "3");
    }

    #[test]
    fn ep_label_density() {
        assert!(should_show_ep_label(2, 24, 0));
        assert!(should_show_ep_label(4, 45, 0));
        assert!(should_show_ep_label(13, 45, 13));
        assert!(!should_show_ep_label(13, 45, 0));
    }

    #[test]
    fn gap_clamps_to_spec() {
        assert!((wedge_gap_deg(6) - 1.4).abs() < 0.001);
        assert!(wedge_gap_deg(50) < 1.4);
    }
}
