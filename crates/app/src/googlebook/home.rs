//! Googlebook Home (spec §6.1, board `GbookRail`): Up next hero over its backdrop, then
//! Recent apps · Tonight · Leaf cards. Data comes from the shared globals the other UIs use.

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::Target;
use super::shapes::{self, ShapeKind};
use crate::focus::Rect;
use crate::{GbAppItem, GbHome, GbTempPoint, GnomeNav, HomeState, InfoState, LaptopWindow, Library, TvUi};
use tvdash_core::models::MediaKind;

// Board geometry (design px).
const HERO: Rect = Rect { x: 232.0, y: 160.0, w: 1592.0, h: 520.0 };
const HERO_PAD_X: f32 = 72.0;
pub const BUTTON_Y: f32 = 507.0;
const BUTTON_H: f32 = 88.0;
const BUTTON_GAP: f32 = 16.0;
const CARD_Y: f32 = 720.0;
const CARD_H: f32 = 300.0;
const APPS_CARD: Rect = Rect { x: 232.0, y: CARD_Y, w: 600.0, h: CARD_H };
const TONIGHT_CARD: Rect = Rect { x: 872.0, y: CARD_Y, w: 560.0, h: CARD_H };
const LEAF_CARD: Rect = Rect { x: 1472.0, y: CARD_Y, w: 352.0, h: CARD_H };
const APP_ICON: f32 = 96.0;
const APP_GAP: f32 = 40.0;
const APP_ICON_Y: f32 = 818.0;

// Tonight chart: 480 × 170 viewbox, 8 points from x 20 every 62; max temp at y 36, min at y 96.
const CHART_X0: f32 = 20.0;
const CHART_DX: f32 = 62.0;
const CHART_TOP: f32 = 36.0;
const CHART_BOTTOM: f32 = 96.0;

// Leaf ring: 220 box, centre line r 88, waves of ±4 px, 14 lobes.
const RING_SIZE: f32 = 220.0;
const RING_R: f32 = 88.0;
const RING_AMP: f32 = 4.0;
const RING_LOBES: u32 = 14;

/// Shapes for the four recent apps: each logo in a different shape (board order).
const APP_SHAPES: [ShapeKind; 4] = [ShapeKind::Circle, ShapeKind::Cookie, ShapeKind::Flower, ShapeKind::Squircle];

/// What the hero's buttons do, decided in `sync` and read back on OK.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeroKind {
    /// Up next / unfinished Plex or Jellyfin item: Resume (or Play) · Episodes|Details · Trailer.
    Media { page: PageKind, resumable: bool },
    /// Playback running or a site open: one button that brings it back.
    Live,
    /// Nothing up next: the newest addition (`JUST ADDED`, Play).
    JustAdded,
    /// Nothing at all: a button to the Library.
    #[default]
    Empty,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageKind {
    Show,
    Movie,
    /// Not a Plex item: no Episodes / Details / Trailer.
    #[default]
    None,
}

impl HeroKind {
    /// Button ids and labels, in order.
    pub fn buttons(self) -> Vec<(&'static str, &'static str)> {
        match self {
            Self::Media { page, resumable } => {
                let mut b = vec![("hero:play", if resumable { "Resume" } else { "Play" })];
                match page {
                    PageKind::Show => b.push(("hero:page", "Episodes")),
                    PageKind::Movie => b.push(("hero:page", "Details")),
                    PageKind::None => {}
                }
                if page != PageKind::None {
                    b.push(("hero:trailer", "Trailer"));
                }
                b
            }
            Self::Live => vec![("hero:play", "Back to it")],
            Self::JustAdded => vec![("hero:play", "Play")],
            Self::Empty => vec![("hero:library", "Open Library")],
        }
    }
}

/// Rough button width for focus rects: padding + icon + text at the button's type size.
fn button_w(label: &str, primary: bool) -> f32 {
    let (pad, icon, px) = if primary { (44.0, 42.0, 28.0) } else { (40.0, 0.0, 26.0) };
    2.0 * pad + icon + label.chars().count() as f32 * px * 0.56
}

/// "S2 · E5" → "S2 E5".
pub fn compact_episode(label: &str) -> String {
    label.replace(" · ", " ")
}

/// Drop AM / PM on every hour label except the first and where it changes (board: "9 PM, 10, 11, 12 AM, 1").
pub fn short_hours(labels: &[String]) -> Vec<String> {
    let mut last = "";
    labels
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let (num, mer) = match l.rsplit_once(' ') {
                Some((n, m)) if m == "AM" || m == "PM" => (n, m),
                _ => return l.clone(),
            };
            let keep = i == 0 || mer != last || last.is_empty();
            last = mer;
            if keep { l.clone() } else { num.to_string() }
        })
        .collect()
}

/// Map temperatures onto the chart: highest at `CHART_TOP`, lowest at `CHART_BOTTOM`; flat temps sit mid-way.
pub fn chart_points(temps: &[f32]) -> Vec<(f32, f32)> {
    let (lo, hi) = temps.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &t| (lo.min(t), hi.max(t)));
    temps
        .iter()
        .enumerate()
        .map(|(i, &t)| {
            let y = if hi - lo < 0.5 {
                (CHART_TOP + CHART_BOTTOM) / 2.0
            } else {
                CHART_TOP + (hi - t) / (hi - lo) * (CHART_BOTTOM - CHART_TOP)
            };
            (CHART_X0 + i as f32 * CHART_DX, y)
        })
        .collect()
}

fn polyline(points: &[(f32, f32)]) -> String {
    points
        .iter()
        .enumerate()
        .map(|(i, (x, y))| format!("{}{x:.1} {y:.1}", if i == 0 { 'M' } else { 'L' }))
        .collect::<Vec<_>>()
        .join(" ")
}

/// "· drizzle from 11 PM" for the first hour with rain chance ≥ 50 %, else "".
fn tonight_note(hours: &[(String, String, i32)]) -> String {
    hours
        .iter()
        .find(|(_, _, p)| *p >= 50)
        .map(|(label, glyph, _)| {
            let what = match glyph.as_str() {
                g if g.contains("snow") => "snow",
                g if g.contains("sleet") => "sleet",
                g if g.contains("storm") => "storms",
                g if g.contains("drizzle") => "drizzle",
                _ => "rain",
            };
            if label == "Now" { format!("· {what} now") } else { format!("· {what} from {label}") }
        })
        .unwrap_or_default()
}

pub(super) fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    match words.as_slice() {
        [] => String::new(),
        // One word: its first letter, keeping a trailing "+" (board: "N", "D+").
        [one] => {
            let first: String = one.chars().take(1).collect::<String>().to_uppercase();
            if one.ends_with('+') { format!("{first}+") } else { first }
        }
        [a, b, ..] => format!("{}{}", a.chars().next().unwrap_or(' '), b.chars().next().unwrap_or(' ')),
    }
}

fn title_size(title: &str) -> f32 {
    match title.chars().count() {
        0..=14 => 136.0,
        15..=20 => 112.0,
        _ => 104.0,
    }
}

/// Fill `GbHome` and return the page's focus targets plus the hero kind.
pub fn sync(laptop: &LaptopWindow) -> (Vec<Target>, HeroKind) {
    let gh = laptop.global::<GbHome>();
    let hs = laptop.global::<HomeState>();
    let wo = hs.get_whats_on();

    // ── Hero ─────────────────────────────────────────────────────────
    let hero_item = crate::bridge::hero_item();
    let page = match laptop.global::<GnomeNav>().get_hero_page().as_str() {
        "show" => PageKind::Show,
        "movie" => PageKind::Movie,
        _ => PageKind::None,
    };
    let ja = hs.get_just_added();
    let (kind, eyebrow, title, line, progress) = if let Some(item) = hero_item.as_ref() {
        let resumable = item.progress().is_some_and(|p| p > 0.0);
        let left = crate::format::time_left(item);
        let (eyebrow, title, line) = if item.kind == MediaKind::Episode {
            let ep = item.episode_label.as_deref().map(compact_episode).unwrap_or_default();
            let eyebrow = if ep.is_empty() { "UP NEXT".to_string() } else { format!("UP NEXT · {ep}") };
            let series = item.subtitle.clone().unwrap_or_else(|| item.title.clone());
            let mut line = format!("“{}”", item.title);
            if let Some(l) = &left {
                line.push_str(&format!(" · {l}"));
            }
            (eyebrow, series, line)
        } else {
            let eyebrow = if resumable { "CONTINUE WATCHING" } else { "UP NEXT" }.to_string();
            let mut line = wo.subtitle.to_string();
            if let Some(l) = &left {
                line = if line.is_empty() { l.clone() } else { format!("{line} · {l}") };
            }
            (eyebrow, item.title.clone(), line)
        };
        (HeroKind::Media { page, resumable }, eyebrow, title, line, item.progress().filter(|&p| p > 0.0).unwrap_or(-1.0))
    } else if wo.has_item {
        let eyebrow = if wo.is_app { "OPEN NOW" } else { "NOW PLAYING" };
        (HeroKind::Live, eyebrow.into(), wo.title.to_string(), wo.subtitle.to_string(), wo.progress)
    } else if ja.visible {
        (HeroKind::JustAdded, "JUST ADDED".into(), ja.title.to_string(), ja.subtitle.to_string(), -1.0)
    } else {
        (HeroKind::Empty, "NOTHING UP NEXT".into(), "Your library".into(), "Pick something to watch".into(), -1.0)
    };

    let (art, has_art) = match kind {
        HeroKind::JustAdded => (ja.art.clone(), ja.has_art),
        HeroKind::Empty => (Default::default(), false),
        _ => (wo.art.clone(), wo.has_art && !wo.is_app),
    };
    gh.set_eyebrow(eyebrow.into());
    gh.set_title_size(title_size(&title));
    gh.set_title(title.into());
    gh.set_line(line.into());
    gh.set_progress(progress);
    gh.set_art(art);
    gh.set_has_art(has_art);
    gh.set_app_color(if kind == HeroKind::Live && wo.is_app { wo.app_color } else { Default::default() });

    let buttons = kind.buttons();
    gh.set_buttons(ModelRc::new(VecModel::from(
        buttons.iter().map(|(id, label)| crate::GbButtonItem { id: (*id).into(), label: (*label).into() }).collect::<Vec<_>>(),
    )));

    let mut targets = Vec::new();
    let mut x = HERO.x + HERO_PAD_X;
    for (i, (id, label)) in buttons.iter().enumerate() {
        let w = button_w(label, i == 0);
        targets.push(Target { id: (*id).into(), rect: Rect { x, y: BUTTON_Y, w, h: BUTTON_H } });
        x += w + BUTTON_GAP;
    }

    // ── Recent apps (last 4) ─────────────────────────────────────────
    let bar = hs.get_apps_bar();
    let apps: Vec<GbAppItem> = (0..bar.row_count().min(4))
        .filter_map(|i| bar.row_data(i))
        .enumerate()
        .map(|(i, a)| GbAppItem {
            id: a.id.clone(),
            initials: initials(&a.name).into(),
            name: a.name,
            logo: a.logo,
            has_logo: a.has_logo,
            color: a.color,
            shape: APP_SHAPES[i].as_str().into(),
        })
        .collect();
    for (i, a) in apps.iter().enumerate() {
        targets.push(Target {
            id: format!("app:{}", a.id),
            rect: Rect { x: APPS_CARD.x + 40.0 + i as f32 * (APP_ICON + APP_GAP), y: APP_ICON_Y, w: APP_ICON, h: APP_ICON },
        });
    }
    gh.set_apps(ModelRc::new(VecModel::from(apps)));

    // ── Tonight: next 8 hours as a temperature line ──────────────────
    let info = laptop.global::<InfoState>();
    let hours: Vec<_> = (0..info.get_hours().row_count()).filter_map(|i| info.get_hours().row_data(i)).take(8).collect();
    let temps: Vec<f32> = hours.iter().map(|h| h.temp.trim_end_matches('°').parse::<f32>().unwrap_or(0.0)).collect();
    let pts = chart_points(&temps);
    let labels = short_hours(&hours.iter().map(|h| h.label.to_string()).collect::<Vec<_>>());
    gh.set_tonight_commands(if pts.len() > 1 { polyline(&pts).into() } else { "".into() });
    gh.set_tonight(ModelRc::new(VecModel::from(
        pts.iter()
            .zip(hours.iter().zip(labels))
            .map(|(&(x, y), (h, label))| GbTempPoint { x, y, temp: h.temp.clone(), hour: label.into() })
            .collect::<Vec<_>>(),
    )));
    gh.set_tonight_note(
        tonight_note(&hours.iter().map(|h| (h.label.to_string(), h.glyph.to_string(), h.precip)).collect::<Vec<_>>()).into(),
    );
    targets.push(Target { id: "card:tonight".into(), rect: TONIGHT_CARD });

    // ── Leaf ring ────────────────────────────────────────────────────
    let leaf = info.get_leaf_state();
    let has_leaf = matches!(leaf.as_str(), "charging" | "done" | "idle");
    let charge = info.get_leaf_now().clamp(0.0, 1.0);
    gh.set_has_leaf(has_leaf);
    gh.set_leaf_pct(if has_leaf { format!("{}%", (charge * 100.0).round() as i32).into() } else { "—".into() });
    gh.set_leaf_sub(if has_leaf { info.get_leaf_headline() } else { "Not connected".into() });
    gh.set_leaf_ring(if has_leaf {
        shapes::wave_ring_commands(RING_SIZE, RING_R, RING_AMP, RING_LOBES, charge).into()
    } else {
        "".into()
    });
    targets.push(Target { id: "card:leaf".into(), rect: LEAF_CARD });

    (targets, kind)
}

/// OK / click on a Home target.
pub fn activate(laptop: &LaptopWindow, id: &str, kind: HeroKind) -> HomeAction {
    let hs = laptop.global::<HomeState>();
    match id {
        "hero:play" => match kind {
            HeroKind::JustAdded => hs.invoke_activate_just_added(),
            _ => hs.invoke_activate_hero(),
        },
        "hero:library" => laptop.global::<TvUi>().invoke_tab_clicked(2),
        "hero:page" | "hero:trailer" => {
            if let (Some(item), HeroKind::Media { page, .. }) = (crate::bridge::hero_item(), kind) {
                let lib = laptop.global::<Library>();
                match page {
                    PageKind::Movie => lib.invoke_open_movie(item.id.into()),
                    PageKind::Show => lib.invoke_open_show(item.id.into()),
                    PageKind::None => return HomeAction::None,
                }
                if id == "hero:trailer" {
                    return HomeAction::PendingTrailer(page);
                }
            }
        }
        "card:tonight" | "card:leaf" => laptop.global::<TvUi>().invoke_tab_clicked(7),
        _ => {
            if let Some(app) = id.strip_prefix("app:") {
                hs.invoke_launch_app(app.into());
            } else {
                return HomeAction::None;
            }
        }
    }
    HomeAction::Done
}

#[derive(Debug, PartialEq, Eq)]
pub enum HomeAction {
    None,
    Done,
    /// A detail page is opening; play its trailer once it has loaded.
    PendingTrailer(PageKind),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_drop_repeated_meridiem() {
        let l: Vec<String> = ["9 PM", "10 PM", "11 PM", "12 AM", "1 AM"].iter().map(|s| s.to_string()).collect();
        assert_eq!(short_hours(&l), ["9 PM", "10", "11", "12 AM", "1"]);
        let n: Vec<String> = ["Now", "10 PM", "11 PM"].iter().map(|s| s.to_string()).collect();
        assert_eq!(short_hours(&n), ["Now", "10 PM", "11"]);
        let h24: Vec<String> = ["21:00", "22:00"].iter().map(|s| s.to_string()).collect();
        assert_eq!(short_hours(&h24), ["21:00", "22:00"]);
    }

    #[test]
    fn chart_matches_board() {
        // Board: 41° → y 36, 36° → y 96, x from 20 every 62.
        let p = chart_points(&[41.0, 40.0, 38.0, 37.0, 36.0, 36.0, 37.0, 39.0]);
        assert_eq!(p[0], (20.0, 36.0));
        assert_eq!(p[1], (82.0, 48.0));
        assert_eq!(p[4], (268.0, 96.0));
        assert_eq!(p[7].0, 454.0);
        // Flat temperatures sit in the middle instead of dividing by zero.
        assert!(chart_points(&[40.0, 40.0]).iter().all(|&(_, y)| y == 66.0));
    }

    #[test]
    fn tonight_note_names_first_rainy_hour() {
        let h = vec![
            ("Now".to_string(), "cloud".to_string(), 10),
            ("11 PM".to_string(), "drizzle".to_string(), 60),
            ("12 AM".to_string(), "rain".to_string(), 80),
        ];
        assert_eq!(tonight_note(&h), "· drizzle from 11 PM");
        assert_eq!(tonight_note(&h[..1]), "");
    }

    #[test]
    fn hero_buttons_by_kind() {
        let ids = |k: HeroKind| k.buttons().into_iter().map(|(id, l)| format!("{id}={l}")).collect::<Vec<_>>();
        assert_eq!(
            ids(HeroKind::Media { page: PageKind::Show, resumable: true }),
            ["hero:play=Resume", "hero:page=Episodes", "hero:trailer=Trailer"]
        );
        assert_eq!(ids(HeroKind::Media { page: PageKind::Movie, resumable: false })[0], "hero:play=Play");
        assert_eq!(ids(HeroKind::Media { page: PageKind::None, resumable: true }), ["hero:play=Resume"]);
        assert_eq!(ids(HeroKind::Empty), ["hero:library=Open Library"]);
    }

    #[test]
    fn small_helpers() {
        assert_eq!(compact_episode("S2 · E5"), "S2 E5");
        assert_eq!(initials("YouTube TV"), "YT");
        assert_eq!(initials("Netflix"), "N");
        assert_eq!(initials("Disney+"), "D+");
        assert_eq!(title_size("Severance"), 136.0);
        assert_eq!(title_size("The Lord of the Rings: The Return of the King"), 104.0);
    }
}
