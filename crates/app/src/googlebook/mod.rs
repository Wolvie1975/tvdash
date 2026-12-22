//! Googlebook dashboard UI backend: Material-style rail, tonal cards, expressive shapes.
//! See `docs/googlebook/googlebook-build-spec.md`.
//!
//! Focus model (§4.5): every page publishes a list of focus targets (string id + rect in
//! 1920×1080 design px). `handle_key` moves between them with `focus::next`, `tile_rects`
//! hands the same rects to `tv_nav`, and Slint highlights whatever matches
//! `GbState.focus-id`. Hover sets the same id, so hover = focus (§0).

pub mod apps;
pub mod browse;
pub mod collections;
pub mod home;
pub mod info;
pub mod library;
pub mod movie;
pub mod settings;
pub mod shapes;
pub mod show;
pub mod sports;

use std::cell::RefCell;
use std::time::{Duration, Instant};

use chrono::{Timelike, Utc};
use chrono_tz::America::Chicago;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::focus::{self, Dir, Rect};
use crate::shell_tv::Page;
use crate::tv_nav::{decode_dir, is_back, is_ok};
use crate::{
    Dash, Display, GbRailItem, GbShapes, GbState, InfoState, LaptopWindow, MoviePageState, ShowPageState, SportsSettings, TvUi,
};
use home::{HeroKind, HomeAction, PageKind};
use shapes::{ShapeKind, WavePreset};

/// Rail sections in order: (id, label, icon, `TvUi.tab-clicked` index) (§5).
const RAIL: &[(&str, &str, &str, i32)] = &[
    ("home", "Home", "tv", 0),
    ("apps", "Apps", "grid", 1),
    ("info", "Information", "partly", 7),
    ("library", "Library", "library", 2),
    ("collections", "Collections", "star", 3),
    ("sports", "Sports", "ball", 4),
    ("settings", "Settings", "gear", 5),
];

/// Rail geometry from the Home board, without its search button (removed, §7): items 80
/// high on a 110 px pitch from y 56 (level with the header), each a 96 × 52 pill
/// centred in the 168 px rail.
const RAIL_ITEM_Y: f32 = 56.0;
const RAIL_PITCH: f32 = 110.0;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    pub(crate) id: String,
    pub(crate) rect: Rect,
}

/// A trailer asked for from Home: play it once the opened detail page has loaded.
struct PendingTrailer {
    page: PageKind,
    since: Instant,
}

/// How long to wait for the detail page before giving up on its trailer.
const TRAILER_WAIT: Duration = Duration::from_secs(15);

#[derive(Default)]
struct GbRuntime {
    screen: String,
    targets: Vec<Target>,
    focus: usize,
    hero: HeroKind,
    pending_trailer: Option<PendingTrailer>,
    /// The page's start target at the last build (a loading page starts on `back`).
    start: String,
}

thread_local! {
    static RT: RefCell<GbRuntime> = RefCell::new(GbRuntime::default());
}

fn active(laptop: &LaptopWindow) -> bool {
    laptop.global::<Display>().get_dashboard_ui() == "googlebook"
}

fn is_picker(screen: &str) -> bool {
    matches!(screen, "dashboard_picker" | "quick_switch_picker" | "clock_face_picker")
}

/// Googlebook uses Central Time everywhere (§0).
fn central_now() -> chrono::NaiveDateTime {
    Utc::now().with_timezone(&Chicago).naive_local()
}

fn central_clock(h12: bool) -> String {
    let now = central_now();
    if h12 {
        let h = match now.hour() % 12 {
            0 => 12,
            x => x,
        };
        format!("{h}:{:02}", now.minute())
    } else {
        format!("{:02}:{:02}", now.hour(), now.minute())
    }
}

/// "Good morning" before noon, "Good afternoon" before 6 PM, else "Good evening" (§6.1).
pub fn greeting(hour: u32) -> &'static str {
    match hour {
        4..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
}

fn page_title(screen: &str) -> &'static str {
    match screen {
        "apps" => "Apps",
        "info" => "Information",
        "library" => "Library",
        "collections" => "Collections",
        "sports" => "Sports",
        "settings" => "Settings",
        _ => "",
    }
}

/// Detail pages show an outline back button instead of the title (§5).
fn back_label(screen: &str) -> &'static str {
    match screen {
        "movie" | "show" => "‹ Library",
        "collection" => "‹ Collections",
        _ => "",
    }
}

/// The rail item lit for a screen (detail pages light their parent section).
fn rail_for_screen(screen: &str) -> &'static str {
    match screen {
        "apps" => "apps",
        "info" => "info",
        "library" | "movie" | "show" => "library",
        "collections" | "collection" => "collections",
        "sports" => "sports",
        "settings" => "settings",
        _ => "home",
    }
}

fn rail_items(sports_visible: bool) -> Vec<(&'static str, &'static str, &'static str, i32)> {
    RAIL.iter().copied().filter(|(id, ..)| sports_visible || *id != "sports").collect()
}

fn rail_targets(sports_visible: bool) -> Vec<Target> {
    let mut t = Vec::new();
    for (i, (id, ..)) in rail_items(sports_visible).iter().enumerate() {
        t.push(Target {
            id: format!("rail:{id}"),
            rect: Rect { x: 36.0, y: RAIL_ITEM_Y + i as f32 * RAIL_PITCH, w: 96.0, h: 52.0 },
        });
    }
    t
}

/// Focus targets for the current page, rail first (§4.5 order), and the page's first focus.
fn build_targets(laptop: &LaptopWindow, screen: &str, sports_visible: bool) -> (Vec<Target>, String) {
    let mut t = rail_targets(sports_visible);
    if !back_label(screen).is_empty() {
        t.push(Target { id: "back".into(), rect: Rect { x: 232.0, y: 58.0, w: 180.0, h: 60.0 } });
    }
    let mut first = format!("rail:{}", rail_for_screen(screen));
    if screen == "settings" {
        let focused = RT.with_borrow(|rt| {
            if rt.screen == screen { rt.targets.get(rt.focus).map(|t| t.id.clone()) } else { None }
        });
        let (page, start) = settings::sync(laptop, focused.as_deref().unwrap_or(""));
        // The Quit dialog is modal: only its two buttons.
        if laptop.global::<TvUi>().get_confirm_quit() {
            return (page, start);
        }
        first = start;
        t.extend(page);
    } else if screen == "home" {
        let (page, hero) = home::sync(laptop);
        RT.with_borrow_mut(|rt| rt.hero = hero);
        if let Some(t0) = page.first() {
            first = t0.id.clone();
        }
        t.extend(page);
    } else if screen == "apps" {
        let focused = RT.with_borrow(|rt| {
            if rt.screen == screen { rt.targets.get(rt.focus).map(|t| t.id.clone()) } else { None }
        });
        t.extend(apps::sync(laptop, focused.as_deref().unwrap_or("")));
        if let Some(id) = apps::first_target(laptop) {
            first = id;
        }
    } else if screen == "library" && laptop.global::<crate::Library>().get_browse_all() {
        let focused = RT.with_borrow(|rt| {
            if rt.screen == screen { rt.targets.get(rt.focus).map(|t| t.id.clone()) } else { None }
        });
        let (page, start) = browse::sync(laptop, focused.as_deref().unwrap_or(""));
        first = start;
        t.extend(page);
    } else if screen == "library" {
        let entering = RT.with_borrow(|rt| rt.screen != "library");
        let (page, start) = library::sync(laptop, entering);
        if let Some(id) = start {
            first = id;
        }
        t.extend(page);
    } else if screen == "collections" || screen == "collection" {
        let focused = RT.with_borrow(|rt| {
            if rt.screen == screen { rt.targets.get(rt.focus).map(|t| t.id.clone()) } else { None }
        });
        let focused = focused.as_deref().unwrap_or("");
        let (page, start) =
            if screen == "collections" { collections::sync_grid(laptop, focused) } else { collections::sync_page(laptop, focused) };
        first = start;
        t.extend(page);
    } else if screen == "sports" {
        let focused = RT.with_borrow(|rt| {
            if rt.screen == screen { rt.targets.get(rt.focus).map(|t| t.id.clone()) } else { None }
        });
        let (page, start) = sports::sync(laptop, focused.as_deref().unwrap_or(""));
        first = start;
        t.extend(page);
    } else if screen == "movie" {
        let (page, start) = movie::sync(laptop);
        first = start;
        t.extend(page);
    } else if screen == "show" {
        let focused = RT.with_borrow(|rt| {
            if rt.screen == screen { rt.targets.get(rt.focus).map(|t| t.id.clone()) } else { None }
        });
        let (page, start) = show::sync(laptop, focused.as_deref().unwrap_or(""));
        first = start;
        t.extend(page);
    } else if screen == "info" {
        let page = info::sync(laptop);
        if let Some(t0) = page.first() {
            first = t0.id.clone();
        }
        t.extend(page);
    }
    // Other page bodies arrive with Tasks 6–10.
    (t, first)
}

/// Play a trailer asked for from Home once its detail page has loaded (or give up).
fn check_pending_trailer(laptop: &LaptopWindow, screen: &str) {
    let Some((page, since)) = RT.with_borrow(|rt| rt.pending_trailer.as_ref().map(|p| (p.page, p.since))) else {
        return;
    };
    let on_page = matches!((page, screen), (PageKind::Movie, "movie") | (PageKind::Show, "show"));
    if !on_page || since.elapsed() > TRAILER_WAIT {
        RT.with_borrow_mut(|rt| rt.pending_trailer = None);
        return;
    }
    let (loaded, has_trailer) = match page {
        PageKind::Movie => {
            let mp = laptop.global::<MoviePageState>();
            (!mp.get_title().is_empty(), mp.get_has_trailer())
        }
        PageKind::Show => {
            let sp = laptop.global::<ShowPageState>();
            (!sp.get_loading(), sp.get_has_trailer())
        }
        PageKind::None => (true, false),
    };
    if !loaded {
        return;
    }
    RT.with_borrow_mut(|rt| rt.pending_trailer = None);
    if has_trailer {
        match page {
            PageKind::Movie => laptop.global::<MoviePageState>().invoke_play_trailer(),
            PageKind::Show => laptop.global::<ShowPageState>().invoke_play_trailer(),
            PageKind::None => {}
        }
    }
}

/// Wire `GbState` callbacks (called once from `callbacks::wire`).
pub fn wire(laptop: &LaptopWindow) {
    publish_shapes(laptop);
    let gs = laptop.global::<GbState>();

    let w = laptop.as_weak();
    gs.on_activate(move |id| {
        if let Some(l) = w.upgrade() {
            focus_id(&l, &id);
            activate(&l, &id);
        }
    });

    let w = laptop.as_weak();
    gs.on_hover(move |id| {
        if let Some(l) = w.upgrade() {
            focus_id(&l, &id);
        }
    });
}

/// Build every fixed shape and wave preset once and hand them to Slint (§4.3).
fn publish_shapes(laptop: &LaptopWindow) {
    let gsh = laptop.global::<GbShapes>();
    for kind in ShapeKind::ALL {
        let cmds = shapes::shape_commands(kind).into();
        match kind {
            ShapeKind::Circle => gsh.set_circle(cmds),
            ShapeKind::Cookie => gsh.set_cookie(cmds),
            ShapeKind::Clover => gsh.set_clover(cmds),
            ShapeKind::Flower => gsh.set_flower(cmds),
            ShapeKind::Sunny => gsh.set_sunny(cmds),
            ShapeKind::Squircle => gsh.set_squircle(cmds),
        }
    }
    gsh.set_wave_lg(shapes::wave_commands(WavePreset::LG, shapes::WAVE_LEN).into());
    gsh.set_wave_md(shapes::wave_commands(WavePreset::MD, shapes::WAVE_LEN).into());
    gsh.set_wave_sm(shapes::wave_commands(WavePreset::SM, shapes::WAVE_LEN).into());
}

/// Move focus to the target with `id`, if the page has one.
fn focus_id(laptop: &LaptopWindow, id: &str) {
    // Some(changed): the id is a target; changed = it was not already focused.
    let found = RT.with_borrow_mut(|rt| {
        let idx = rt.targets.iter().position(|t| t.id == id)?;
        let changed = rt.focus != idx;
        rt.focus = idx;
        Some(changed)
    });
    if found == Some(true) || (found.is_some() && laptop.global::<GbState>().get_focus_id() != id) {
        laptop.global::<GbState>().set_focus_id(id.into());
        // Apps: the detail follows the focused row and the list scrolls to keep it in view.
        let screen = laptop.global::<TvUi>().get_screen();
        if id.starts_with("app:") && screen == "apps" {
            sync(laptop);
        }
        // Library: a shelf row selects its shelf; a poster fills the details bar.
        if (screen == "movie" && movie::on_focus(laptop, id))
            || (screen == "show" && show::on_focus(id))
            || (screen == "collections" && collections::grid_on_focus(id))
            || (screen == "collection" && collections::page_on_focus(id))
            || (screen == "sports" && sports::on_focus(id))
            || (screen == "settings" && settings::on_focus(id))
        {
            sync(laptop);
        }
        if screen == "library" {
            let changed = if laptop.global::<crate::Library>().get_browse_all() {
                browse::on_focus(laptop, id)
            } else {
                library::on_focus(laptop, id)
            };
            if changed {
                sync(laptop);
            }
        }
    }
}

fn activate(laptop: &LaptopWindow, id: &str) {
    if laptop.global::<TvUi>().get_screen() == "home" && !id.starts_with("rail:") {
        let hero = RT.with_borrow(|rt| rt.hero);
        if let HomeAction::PendingTrailer(page) = home::activate(laptop, id, hero) {
            RT.with_borrow_mut(|rt| rt.pending_trailer = Some(PendingTrailer { page, since: Instant::now() }));
        }
        return;
    }
    if id.starts_with("app:") || id.starts_with("apps:") {
        apps::activate(laptop, id);
        return;
    }
    let lib_page = id.starts_with("lib:") || id.starts_with("shelf:") || id.starts_with("poster:");
    let browse_page = id.starts_with("br:") || id.starts_with("key:") || id.starts_with("res:");
    if lib_page || browse_page {
        let next = if lib_page { library::activate(laptop, id) } else { browse::activate(laptop, id) };
        // Entering / leaving Browse all or switching Movies | TV changes the page: rebuild first.
        sync(laptop);
        if let Some(next) = next {
            focus_id(laptop, &next);
        }
        return;
    }
    if id.starts_with("mv:") || id.starts_with("tab:") || id.starts_with("extra:") || id.starts_with("person:") {
        movie::activate(laptop, id);
        return;
    }
    if id.starts_with("sh:") || id.starts_with("season:") || id.starts_with("ep:") {
        show::activate(laptop, id);
        return;
    }
    if laptop.global::<TvUi>().get_screen() == "sports" && !id.starts_with("rail:") && id != "back" {
        let next = sports::activate(laptop, id);
        sync(laptop);
        if let Some(next) = next {
            focus_id(laptop, &next);
        }
        return;
    }
    if laptop.global::<TvUi>().get_screen() == "settings" && !id.starts_with("rail:") {
        let next = settings::activate(laptop, id);
        sync(laptop);
        if let Some(next) = next {
            focus_id(laptop, &next);
        }
        return;
    }
    if id.starts_with("col:") {
        collections::grid_activate(laptop, id);
        return;
    }
    if id.starts_with("dec:") || id.starts_with("yr:") || id.starts_with("item:") || id.starts_with("cp:") {
        if let Some(next) = collections::page_activate(laptop, id) {
            sync(laptop);
            focus_id(laptop, &next);
        }
        return;
    }
    if id.starts_with("info:") {
        info::activate(laptop, id);
        return;
    }
    if id == "back" {
        crate::tv_nav::go_back(laptop);
    } else if let Some(section) = id.strip_prefix("rail:") {
        if let Some((.., tab)) = RAIL.iter().find(|(s, ..)| *s == section) {
            laptop.global::<TvUi>().invoke_tab_clicked(*tab);
        }
    }
}

/// Remote keys for Googlebook. `None` = not Googlebook (or a shared picker), let `tv_nav` handle it.
pub fn handle_key(laptop: &LaptopWindow, text: &str) -> Option<bool> {
    if !active(laptop) {
        return None;
    }
    let screen = laptop.global::<TvUi>().get_screen();
    if is_picker(&screen) {
        return None;
    }

    if is_back(text) {
        // Browse all is part of the Library page: Back returns to the shelves, not Home.
        if screen == "library" && laptop.global::<crate::Library>().get_browse_all() {
            let next = browse::close(laptop);
            sync(laptop);
            focus_id(laptop, &next);
        } else if let Some(next) = (screen == "settings").then(|| settings::back(laptop)).flatten() {
            // Settings: the Quit dialog cancels, an open section closes.
            sync(laptop);
            focus_id(laptop, &next);
        } else {
            crate::tv_nav::go_back(laptop);
        }
        return Some(true);
    }

    if let Some(dir) = decode_dir(text) {
        let next = RT.with_borrow(|rt| {
            let rects: Vec<Rect> = rt.targets.iter().map(|t| t.rect).collect();
            focus::next(&rects, rt.focus, dir).map(|i| rt.targets[i].id.clone())
        });
        match next {
            Some(id) => focus_id(laptop, &id),
            // ◀ from the leftmost body item goes to the rail (§4.5).
            None if dir == Dir::Left => {
                let current = format!("rail:{}", rail_for_screen(&screen));
                focus_id(laptop, &current);
            }
            None => {}
        }
        return Some(true);
    }

    if is_ok(text) {
        let id = RT.with_borrow(|rt| rt.targets.get(rt.focus).map(|t| t.id.clone()));
        if let Some(id) = id {
            activate(laptop, &id);
        }
        return Some(true);
    }

    Some(false)
}

/// Rects of every visible focus target, for `tv_nav::tile_rects`.
pub fn tile_rects(_laptop: &LaptopWindow, _page: &Page) -> Vec<Rect> {
    RT.with_borrow(|rt| rt.targets.iter().map(|t| t.rect).collect())
}

/// Rebuild `GbState` from the active screen and the shared app globals (from `tv_nav::sync`).
pub fn sync(laptop: &LaptopWindow) {
    let screen = laptop.global::<TvUi>().get_screen().to_string();
    let gs = laptop.global::<GbState>();
    let sports_visible = laptop.global::<SportsSettings>().get_tab_visible();

    // Header (§5).
    let dash = laptop.global::<Dash>();
    let title = if screen == "home" {
        greeting(central_now().hour())
    } else if screen == "library" && laptop.global::<crate::Library>().get_browse_all() {
        "Browse all"
    } else {
        page_title(&screen)
    };
    gs.set_screen(screen.clone().into());
    gs.set_title(title.into());
    let settings_open = screen == "settings" && !settings::section().is_empty();
    gs.set_back_label(if settings_open { "‹ Settings" } else { back_label(&screen) }.into());
    gs.set_clock(central_clock(laptop.global::<Display>().get_h12()).into());
    gs.set_weather_chip(if dash.get_weather_on() {
        format!("{} {}", dash.get_weather_temp(), dash.get_weather_condition().to_lowercase()).into()
    } else {
        "".into()
    });
    let info = laptop.global::<InfoState>();
    let leaf = info.get_leaf_state();
    gs.set_leaf_chip(if matches!(leaf.as_str(), "charging" | "done" | "idle") {
        format!("Leaf {}%", (info.get_leaf_now().clamp(0.0, 1.0) * 100.0).round() as i32).into()
    } else {
        "".into()
    });

    // Rail.
    let rail: Vec<GbRailItem> = rail_items(sports_visible)
        .into_iter()
        .map(|(id, label, icon, _)| GbRailItem { id: id.into(), label: label.into(), icon: icon.into() })
        .collect();
    gs.set_rail(ModelRc::new(VecModel::from(rail)));
    gs.set_rail_current(rail_for_screen(&screen).into());

    // Focus targets: keep the focused id across rebuilds; a new screen starts on its page's
    // first target (Home: the hero's Resume), or its rail item until that page is built.
    if screen != "apps" && RT.with_borrow(|rt| rt.screen == "apps") {
        apps::reset(laptop);
    }
    if screen != "settings" {
        settings::reset(laptop);
    }
    let (targets, first) = build_targets(laptop, &screen, sports_visible);
    let focus = RT.with_borrow_mut(|rt| {
        let keep = if rt.screen == screen { rt.targets.get(rt.focus).map(|t| t.id.clone()) } else { None };
        // Still on the old start target while the start moved (a page finished loading): follow it.
        let keep = keep.filter(|id| !(*id == rt.start && first != rt.start));
        let keep = keep.filter(|id| targets.iter().any(|t| &t.id == id));
        rt.start = first.clone();
        let start = keep.unwrap_or(first);
        rt.focus = targets.iter().position(|t| t.id == start).unwrap_or(0);
        rt.screen = screen.clone();
        rt.targets = targets;
        rt.targets.get(rt.focus).map(|t| t.id.clone()).unwrap_or_default()
    });
    gs.set_focus_id(focus.into());

    check_pending_trailer(laptop, &screen);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greeting_by_hour() {
        assert_eq!(greeting(7), "Good morning");
        assert_eq!(greeting(13), "Good afternoon");
        assert_eq!(greeting(20), "Good evening");
        assert_eq!(greeting(2), "Good evening");
    }

    #[test]
    fn rail_hides_sports_when_off() {
        assert_eq!(rail_targets(true).len(), 7);
        let off = rail_targets(false);
        assert_eq!(off.len(), 6);
        assert!(off.iter().all(|t| t.id != "rail:sports"));
        // Settings moves up one pitch when Sports is hidden.
        assert_eq!(off.last().unwrap().rect.y, RAIL_ITEM_Y + 5.0 * RAIL_PITCH);
    }

    #[test]
    fn rail_moves_vertically() {
        let t = rail_targets(true);
        let rects: Vec<Rect> = t.iter().map(|t| t.rect).collect();
        // Home → Apps → Information going down; no search button above Home.
        assert_eq!(t[0].id, "rail:home");
        assert_eq!(focus::next(&rects, 0, Dir::Down), Some(1));
        assert_eq!(focus::next(&rects, 1, Dir::Down), Some(2));
        assert_eq!(focus::next(&rects, 1, Dir::Up), Some(0));
        assert_eq!(focus::next(&rects, 0, Dir::Up), None);
    }

    #[test]
    fn detail_pages_light_parent_section() {
        assert_eq!(rail_for_screen("movie"), "library");
        assert_eq!(rail_for_screen("collection"), "collections");
        assert_eq!(back_label("show"), "‹ Library");
        assert_eq!(back_label("home"), "");
    }
}
