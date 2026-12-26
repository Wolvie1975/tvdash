//! Float dock geometry and sections (docs/float-dock/float-dock-build-spec.md §3).
//! Pure: 1920 × 1080 design px in, rects out. `ui/float/dock.slint` draws from the same numbers.

use crate::focus::Rect;
use crate::words;

const SCREEN_W: f32 = 1920.0;
const BOTTOM: f32 = 1040.0;
const CLOSED_H: f32 = 178.0;
const OPEN_H: f32 = 558.0;
/// One icon every 172 px, plus 18 px either side.
const PITCH: f32 = 172.0;
const PAD: f32 = 35.0;
/// Shelf tiles start here; posters are this high.
const SHELF_Y: f32 = 572.0;
const POSTER_H: f32 = 210.0;
const GAP: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Home,
    Apps,
    Info,
    Library,
    Collections,
    Sports,
    Settings,
}

impl Section {
    const ALL: [Self; 7] =
        [Self::Home, Self::Apps, Self::Info, Self::Library, Self::Collections, Self::Sports, Self::Settings];

    pub fn id(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Apps => "apps",
            Self::Info => "info",
            Self::Library => "library",
            Self::Collections => "collections",
            Self::Sports => "sports",
            Self::Settings => "settings",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Home => words::HOME,
            Self::Apps => words::APPS,
            Self::Info => words::INFORMATION,
            Self::Library => words::LIBRARY,
            Self::Collections => words::COLLECTIONS,
            Self::Sports => words::SPORTS,
            Self::Settings => words::SETTINGS,
        }
    }

    /// Name in `ui/icons.slint`.
    pub fn icon(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Apps => "grid",
            Self::Info => "cloud",
            Self::Library => "film",
            Self::Collections => "stack",
            Self::Sports => "trophy",
            Self::Settings => "sliders",
        }
    }

    /// `TvUi.tab-clicked` index.
    pub fn tab(self) -> i32 {
        match self {
            Self::Home => 0,
            Self::Apps => 1,
            Self::Library => 2,
            Self::Collections => 3,
            Self::Sports => 4,
            Self::Settings => 5,
            Self::Info => 7,
        }
    }
}

/// The dock's icons, left to right.
pub fn sections(sports_visible: bool) -> Vec<Section> {
    Section::ALL.into_iter().filter(|s| sports_visible || *s != Section::Sports).collect()
}

/// The section a screen belongs to, and whether the screen is that section's main page.
pub fn section_of(screen: &str, browse_all: bool) -> (Section, bool) {
    match screen {
        "apps" => (Section::Apps, true),
        "info" => (Section::Info, true),
        "library" => (Section::Library, !browse_all),
        "movie" | "show" => (Section::Library, false),
        "collections" => (Section::Collections, true),
        "collection" => (Section::Collections, false),
        "sports" => (Section::Sports, true),
        "settings" => (Section::Settings, true),
        _ => (Section::Home, true),
    }
}

/// Whether `s` opens a shelf while (`cur`, `main_page`) is on screen: Home never does, a section
/// doesn't on its own main page, Settings always does (Sleep timer and friends live only there).
pub fn has_shelf(s: Section, cur: Section, main_page: bool) -> bool {
    match s {
        Section::Home => false,
        Section::Settings => true,
        _ => !(s == cur && main_page),
    }
}

pub fn dock_rect(icons: usize, open: bool) -> Rect {
    let w = icons as f32 * PITCH + 36.0;
    let h = if open { OPEN_H } else { CLOSED_H };
    Rect { x: (SCREEN_W - w) / 2.0, y: BOTTOM - h, w, h }
}

#[cfg(test)]
pub fn icon_centre(icons: usize, i: usize) -> f32 {
    dock_rect(icons, false).x + 18.0 + PITCH / 2.0 + i as f32 * PITCH
}

/// The shelf's left edge and width inside the open dock.
fn inner(icons: usize) -> (f32, f32) {
    let d = dock_rect(icons, true);
    (d.x + PAD, d.w - 2.0 * PAD)
}

/// Six poster slots. `split` leaves room for the thin line before the last one (Library).
pub fn poster_rects(icons: usize, split: bool) -> Vec<Rect> {
    let (x, w) = inner(icons);
    let extra = if split { 33.0 } else { 0.0 };
    let tile = (w - 5.0 * GAP - extra) / 6.0;
    (0..6)
        .map(|i| Rect {
            x: x + i as f32 * (tile + GAP) + if i == 5 { extra } else { 0.0 },
            y: SHELF_Y,
            w: tile,
            h: POSTER_H,
        })
        .collect()
}

/// Up to six 130 px app cards, each centred in a sixth of the shelf.
pub fn app_rects(icons: usize, n: usize) -> Vec<Rect> {
    let (x, w) = inner(icons);
    let slot = w / 6.0;
    (0..n.min(6)).map(|i| Rect { x: x + (i as f32 + 0.5) * slot - 65.0, y: 610.0, w: 130.0, h: 130.0 }).collect()
}

/// Cards side by side over the whole shelf, as wide as their weights say.
pub fn card_rects(icons: usize, weights: &[f32]) -> Vec<Rect> {
    let (mut x, w) = inner(icons);
    let total: f32 = weights.iter().sum();
    let room = w - GAP * weights.len().saturating_sub(1) as f32;
    weights
        .iter()
        .map(|k| {
            let r = Rect { x, y: 588.0, w: room * k / total, h: 230.0 };
            x += r.w + GAP;
            r
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(r: &Rect, d: &Rect) -> bool {
        r.x >= d.x && r.y >= d.y && r.x + r.w <= d.x + d.w && r.y + r.h <= d.y + d.h
    }

    #[test]
    fn dock_is_centred_with_and_without_sports() {
        for (n, x, w, first) in [(7, 340.0, 1240.0, 444.0), (6, 426.0, 1068.0, 530.0)] {
            assert_eq!(sections(n == 7).len(), n);
            let d = dock_rect(n, false);
            assert_eq!((d.x, d.y, d.w, d.h), (x, 862.0, w, 178.0));
            assert_eq!(d.x + d.w / 2.0, 960.0);
            assert_eq!(icon_centre(n, 0), first);
            assert_eq!(icon_centre(n, 0) + icon_centre(n, n - 1), 1920.0);
        }
        assert_eq!(dock_rect(7, true).y, 482.0);
    }

    #[test]
    fn shelf_tiles_stay_inside_the_dock_and_apart() {
        for n in [6, 7] {
            let d = dock_rect(n, true);
            let shelves = [
                poster_rects(n, true),
                poster_rects(n, false),
                app_rects(n, 6),
                card_rects(n, &[1.0; 3]),
                card_rects(n, &[1.0; 4]),
                card_rects(n, &[3.0, 1.0, 1.0]),
            ];
            for tiles in shelves {
                assert!(tiles.iter().all(|t| inside(t, &d)), "{n} icons: {tiles:?}");
                assert!(tiles.windows(2).all(|p| p[0].x + p[0].w < p[1].x), "{n} icons: {tiles:?}");
            }
        }
    }

    #[test]
    fn shelves_by_page() {
        // Main page: no shelf of its own. Sub-pages: it opens.
        let (cur, main) = section_of("library", false);
        assert!(!has_shelf(Section::Library, cur, main));
        for (screen, browse) in [("library", true), ("movie", false), ("show", false)] {
            let (cur, main) = section_of(screen, browse);
            assert_eq!(cur, Section::Library);
            assert!(has_shelf(Section::Library, cur, main), "{screen}");
        }
        let (cur, main) = section_of("settings", false);
        assert!(has_shelf(Section::Settings, cur, main));
        assert!(!has_shelf(Section::Home, cur, main));
    }

    #[test]
    fn ids_round_trip() {
        for s in sections(true) {
            assert_eq!(Section::from_id(s.id()), Some(s));
        }
    }
}
