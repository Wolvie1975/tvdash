//! Float dashboard UI backend. See `docs/float-dock/float-dock-build-spec.md`.
//!
//! Focus: the dock and its shelf use string ids (`dock:<section>`, `shelf:<n>`).
//! `tv_nav`'s `bar_focused` says whether the dock (true) or the page (false) has focus. Pages
//! list `Target`s with ids, and `Runtime::focus` has the focused one; `tv_nav` gets its number.

mod apps;
mod browse;
mod collection;
mod collections;
mod detail;
mod dock;
mod guide;
mod home;
mod info;
pub mod intro_frame;
mod library;
mod nav;
mod sports;
mod titles;

use std::cell::RefCell;
use std::time::{Duration, Instant};

use chrono::Utc;
use slint::{Color, ComponentHandle, Model, ModelRc, Timer, TimerMode, VecModel};
use tvdash_core::config::DashboardUi;

use crate::bridge::info::Facts;
use crate::dashboards::{Dashboard, Info, LibraryInfo};
use crate::focus::{Dir, Rect};
use crate::nav::{FocusSet, Target};
use crate::settings::rows::Row;
use crate::shell_tv::{Page, Tab};
use crate::tv_nav::{self, decode_dir, is_back, is_ok};
use crate::{
    AppsPage, Dash, Display, FloatDockItem, FloatShelfTile, FloatState, HomeState, InfoState, LaptopWindow,
    Library, Scoreboard, SleepState, Sports, SportsSettings, TvUi, UiTheme,
};
use crate::words;
use dock::Section;

/// Rest on an icon before its shelf's data is asked for, so running along the dock costs nothing.
const LOAD_AFTER: Duration = Duration::from_millis(120);
/// Rest of the pointer on an icon before its shelf opens.
const HOVER_OPENS: Duration = Duration::from_millis(350);
/// How long the pointer may be off the dock before it closes.
const LEAVE_CLOSES: Duration = Duration::from_millis(400);
/// While a shelf is open its content follows the data (posters, scores).
const REFRESH: Duration = Duration::from_millis(500);
/// Wheel distance that scrolls a page by one row.
const WHEEL_STEP: f32 = 40.0;
/// Scores older than this are asked for again when the Sports shelf opens.
const SCORES_AGE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum On {
    Icon(Section),
    Tile(usize),
}

#[derive(Default)]
struct Runtime {
    on: Option<On>,
    open: Option<Section>,
    /// The open shelf's tiles and what OK does on each.
    tiles: Vec<(FloatShelfTile, Action)>,
    icons: Vec<Section>,
    scores_asked: Option<Instant>,
    load: Timer,
    hover: Timer,
    leave: Timer,
    refresh: Timer,
    /// The page at the last sync, its targets and the focused one, to follow it when the list changes.
    page: Option<IdPage>,
    focus: FocusSet,
    /// The page was just opened: focus belongs on its first target, also when that loads later.
    fresh: bool,
    /// How far the page is scrolled (Apps, Library, Browse all), and the focused id it was last scrolled for.
    steps: [usize; 3],
    shown: String,
    wheel: f32,
}

thread_local! {
    static RT: RefCell<Runtime> = RefCell::new(Runtime::default());
}

/// What OK does on a shelf tile.
#[derive(Debug, Clone, PartialEq)]
enum Action {
    Resume(String),
    JustAdded,
    App(String),
    Collection(String),
    Go(Section),
    Sports(&'static str),
    Screensaver,
    SleepTimer,
    DashboardUi,
    Quit,
}

static INFO: Info = Info {
    ui: DashboardUi::Float,
    built_in: cfg!(feature = "ui-float"),
    tabs: &Tab::ORDER,
    // Above the dock.
    settings_area: Rect { x: 110.0, y: 120.0, w: 1700.0, h: 710.0 },
    search: false,
    page_while_playing: true,
    movie_tab: "cast",
    about_show: false,
    all_sports_days: true,
    library: LibraryInfo {
        // See all is the whole shelf.
        shelf: 60,
        rail: true,
        all_episodes: false,
        episode_counts: true,
        browse: true,
    },
};

pub struct Float;

impl Dashboard for Float {
    fn info(&self) -> &'static Info {
        &INFO
    }

    fn wire(&self, laptop: &LaptopWindow) {
        wire(laptop);
    }

    fn information(&self, laptop: &LaptopWindow, facts: &Facts) {
        info::fill(laptop, facts);
    }

    fn on_minute(&self, laptop: &LaptopWindow) {
        if id_page(laptop).is_some() {
            if id_page(laptop) == Some(IdPage::Sports) {
                sports::refresh(laptop);
            }
            sync_page(laptop);
        }
    }

    fn theme_name(&self, theme: UiTheme) -> &'static str {
        match theme {
            UiTheme::Dark => "Galaxy blue",
            UiTheme::Aubergine => "Aubergine",
            UiTheme::Ku => "Coral",
            UiTheme::Stone => "Sand",
            UiTheme::Mist => "Mist",
        }
    }

    fn settings_rows(&self, laptop: &LaptopWindow) -> Vec<Row> {
        vec![Row::theme(laptop, "Accent", "Buttons, progress and focus")]
    }

    fn ask_quit(&self, laptop: &LaptopWindow) -> bool {
        ask_quit(laptop);
        true
    }

    fn dialog_open(&self, laptop: &LaptopWindow) -> bool {
        laptop.global::<FloatState>().get_quit_open()
    }

    fn sync(&self, laptop: &LaptopWindow) {
        sync(laptop);
    }

    fn hovered(&self, laptop: &LaptopWindow) {
        page_hovered(laptop);
    }

    fn wheel(&self, laptop: &LaptopWindow, delta: f32) -> bool {
        wheel(laptop, delta)
    }

    fn key(&self, laptop: &LaptopWindow, text: &str) -> Option<bool> {
        handle_key(laptop, text)
    }

    fn open_collection(&self, _laptop: &LaptopWindow, movie: Option<String>) -> Page {
        collection::opened(movie);
        // Also from another collection's page (the dock's shelf): that's the same kind of page.
        RT.with_borrow_mut(|rt| rt.page = None);
        // With its key, so Back from another one finds it again.
        Page::Collection(crate::bridge::float_collections::wanted())
    }

    fn menu_below(&self) -> bool {
        true
    }
}

fn active(laptop: &LaptopWindow) -> bool {
    laptop.global::<Display>().get_dashboard_ui() == "float"
}

fn is_picker(screen: &str) -> bool {
    matches!(screen, "dashboard_picker" | "quick_switch_picker" | "clock_face_picker")
}

fn here(laptop: &LaptopWindow) -> (Section, bool) {
    dock::section_of(&laptop.global::<TvUi>().get_screen(), laptop.global::<Library>().get_browse_all())
}

/// Wire `FloatState` callbacks (called once from `callbacks::wire`).
fn wire(laptop: &LaptopWindow) {
    let fs = laptop.global::<FloatState>();
    let w = laptop.as_weak();
    fs.on_activate(move |id| {
        if let Some(l) = w.upgrade() {
            click(&l, &id);
        }
    });
    let w = laptop.as_weak();
    fs.on_hover(move |id| {
        if let Some(l) = w.upgrade() {
            hover(&l, &id);
        }
    });
    let w = laptop.as_weak();
    fs.on_dock_hover(move |inside| {
        if let Some(l) = w.upgrade() {
            dock_hover(&l, inside);
        }
    });
}

fn parse(id: &str) -> Option<On> {
    if let Some(s) = id.strip_prefix("dock:") {
        return Section::from_id(s).map(On::Icon);
    }
    id.strip_prefix("shelf:").and_then(|n| n.parse().ok()).map(On::Tile)
}

// ---- Focus ----

/// Put focus on an icon by remote: its shelf opens at once, its data loads after a short rest.
fn focus_icon(laptop: &LaptopWindow, s: Section) {
    let (cur, main) = here(laptop);
    RT.with_borrow_mut(|rt| {
        rt.hover.stop();
        rt.leave.stop();
        rt.on = Some(On::Icon(s));
    });
    set_open(laptop, dock::has_shelf(s, cur, main).then_some(s));
}

fn set_open(laptop: &LaptopWindow, open: Option<Section>) {
    let weak = laptop.as_weak();
    RT.with_borrow_mut(|rt| {
        if rt.open != open {
            rt.open = open;
            rt.tiles.clear();
        }
        let Some(s) = open else {
            rt.load.stop();
            rt.refresh.stop();
            return;
        };
        let w = weak.clone();
        rt.load.start(TimerMode::SingleShot, LOAD_AFTER, move || {
            if let Some(l) = w.upgrade() {
                load(&l, s);
            }
        });
        rt.refresh.start(TimerMode::Repeated, REFRESH, move || {
            if let Some(l) = weak.upgrade() {
                publish(&l);
            }
        });
    });
    publish(laptop);
}

/// Close the dock without moving focus; `tv_nav` decides what has it next.
fn close(laptop: &LaptopWindow) {
    RT.with_borrow_mut(|rt| {
        rt.on = None;
        rt.hover.stop();
        rt.leave.stop();
    });
    set_open(laptop, None);
}

/// Back to the page, where focus was.
fn to_page(laptop: &LaptopWindow) {
    close(laptop);
    tv_nav::leave_dock(laptop);
}

/// Keep the dock in step with the shell (from `tv_nav::sync`).
fn sync(laptop: &LaptopWindow) {
    sync_page(laptop);
    // Information without an advisory and Leaf has nothing to focus: the dock has it.
    if id_page(laptop) == Some(IdPage::Info) && !tv_nav::dock_focused() && targets(laptop, IdPage::Info).is_empty() {
        RT.with_borrow_mut(|rt| rt.on = None);
        tv_nav::focus_dock(laptop);
    }
    let (cur, _) = here(laptop);
    let on = RT.with_borrow_mut(|rt| {
        rt.icons = dock::sections(laptop.global::<SportsSettings>().get_tab_visible());
        rt.on
    });
    if !tv_nav::dock_focused() {
        // The pointer may just be passing over the page: its timer closes the dock.
        if RT.with_borrow(|rt| rt.leave.running()) {
            RT.with_borrow_mut(|rt| rt.on = None);
            publish(laptop);
        } else {
            close(laptop);
        }
    } else if on.is_none() {
        focus_icon(laptop, cur);
    } else {
        publish(laptop);
    }
}

/// The pointer is on a page tile, so that has focus now.
fn page_hovered(laptop: &LaptopWindow) {
    if RT.with_borrow(|rt| rt.on.is_some() || rt.open.is_some()) {
        sync(laptop);
    } else {
        publish_page_focus(laptop);
    }
}

// ---- Pages with ids ----

/// The pages rebuilt with ids so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IdPage {
    Home,
    Apps,
    Info,
    Library,
    Browse,
    Movie,
    Show,
    Collections,
    Collection,
    Sports,
}

impl IdPage {
    /// Its place in `Runtime::steps`, when it scrolls as a whole.
    fn step(self) -> Option<usize> {
        match self {
            IdPage::Apps => Some(0),
            IdPage::Library => Some(1),
            IdPage::Browse => Some(2),
            IdPage::Home | IdPage::Info => None,
            // They keep their own place.
            IdPage::Movie | IdPage::Show | IdPage::Collections | IdPage::Collection | IdPage::Sports => None,
        }
    }
}

fn id_page(laptop: &LaptopWindow) -> Option<IdPage> {
    match laptop.global::<TvUi>().get_screen().as_str() {
        "home" | "" => Some(IdPage::Home),
        "apps" => Some(IdPage::Apps),
        "info" => Some(IdPage::Info),
        "library" if laptop.global::<Library>().get_browse_all() => Some(IdPage::Browse),
        "library" => Some(IdPage::Library),
        "movie" => Some(IdPage::Movie),
        "show" => Some(IdPage::Show),
        "collections" => Some(IdPage::Collections),
        "collection" => Some(IdPage::Collection),
        "sports" => Some(IdPage::Sports),
        _ => None,
    }
}

fn targets(laptop: &LaptopWindow, page: IdPage) -> Vec<Target> {
    match page {
        IdPage::Home => home::page_targets(laptop),
        IdPage::Apps => apps::page_targets(laptop),
        IdPage::Info => info::page_targets(laptop),
        IdPage::Library => library::page_targets(laptop),
        IdPage::Browse => browse::page_targets(laptop),
        IdPage::Movie | IdPage::Show => detail::page_targets(page == IdPage::Show),
        IdPage::Collections => collections::page_targets(),
        IdPage::Collection => collection::page_targets(),
        IdPage::Sports => sports::page_targets(),
    }
}

fn activate_id(laptop: &LaptopWindow, page: IdPage, id: &str) {
    match page {
        IdPage::Home => home::activate(laptop, id),
        IdPage::Apps => apps::activate(laptop, id),
        IdPage::Info => info::activate(laptop, id),
        IdPage::Library => library::activate(laptop, id),
        IdPage::Browse => browse::activate(laptop, id),
        IdPage::Movie | IdPage::Show => detail::activate(laptop, id),
        IdPage::Collections => collections::activate(laptop, id),
        IdPage::Collection => collection::activate(laptop, id),
        IdPage::Sports => sports::activate(laptop, id),
    }
}

/// The advisory or Leaf came or went while Information is open. Called while the app state is busy, so
/// focus moves right after.
fn info_changed(laptop: &LaptopWindow) {
    if !active(laptop) || id_page(laptop) != Some(IdPage::Info) {
        return;
    }
    let now = targets(laptop, IdPage::Info);
    if RT.with_borrow(|rt| rt.page == Some(IdPage::Info) && rt.focus.same_ids(&now)) {
        return;
    }
    let weak = laptop.as_weak();
    Timer::single_shot(Duration::ZERO, move || {
        if let Some(l) = weak.upgrade() {
            tv_nav::sync(&l);
        }
    });
}

/// A target without anything to do is a mistake, and fails the tests. (A click can also be on
/// something that has just gone.)
fn no_action(id: &str) {
    if cfg!(test) {
        panic!("no action for {id}");
    }
    tracing::warn!(%id, "nothing to do for this button");
}

/// OK on everything the page on screen has. Returns how many that was.
#[cfg(test)]
pub(crate) fn press_all(laptop: &LaptopWindow) -> usize {
    let page = id_page(laptop).expect("one of Float's pages");
    let ids: Vec<String> = targets(laptop, page).into_iter().map(|t| t.id).collect();
    for id in &ids {
        // What was pressed before can have changed the page.
        if id_page(laptop) == Some(page) && page_index(laptop, id).is_none() {
            continue;
        }
        activate_id(laptop, page, id);
    }
    ids.len()
}

fn sync_page(laptop: &LaptopWindow) {
    let page = id_page(laptop);
    // See all is still open when a title's page closes, but not after visiting another section.
    let screen = laptop.global::<TvUi>().get_screen();
    if !matches!(screen.as_str(), "library" | "movie" | "show" | "collection") {
        library::reset();
    }
    if RT.with_borrow(|rt| rt.page != page)
        && matches!(page, Some(IdPage::Library | IdPage::Browse | IdPage::Collections | IdPage::Collection))
    {
        titles::drop_art(laptop);
        match page {
            Some(IdPage::Collections) => collections::entered(),
            Some(IdPage::Collection) => collection::entered(laptop),
            _ => {}
        }
    }
    if page == Some(IdPage::Sports) && RT.with_borrow(|rt| rt.page != page) {
        sports::entered(laptop);
    }
    match page {
        Some(IdPage::Home) => home::sync(laptop),
        Some(IdPage::Apps) => apps::sync(laptop),
        Some(IdPage::Library) => library::sync(laptop),
        Some(IdPage::Browse) => browse::sync(laptop),
        Some(p @ (IdPage::Movie | IdPage::Show)) => detail::sync(laptop, p == IdPage::Show),
        Some(IdPage::Collections) => collections::sync(laptop),
        Some(IdPage::Collection) => collection::sync(laptop),
        Some(IdPage::Sports) => sports::sync(laptop),
        // `bridge::info` fills Information.
        Some(IdPage::Info) | None => {}
    }
    if let Some(page) = page {
        // A target came or went: keep focus on the same thing, not on the same number.
        let targets = targets(laptop, page);
        let first = match page {
            IdPage::Collection => collection::start(),
            IdPage::Sports => sports::start(),
            _ => 0,
        };
        // Another number than Float's own: `tv_nav` opened the page, or went Back to it.
        let from = tv_nav::focused_tile();
        let idx = if from < targets.len() || targets.is_empty() { from } else { 0 };
        let moved = RT.with_borrow_mut(|rt| {
            let entered = rt.page != Some(page);
            if entered {
                rt.fresh = idx == 0;
            }
            let start = rt.fresh && !matches!(page, IdPage::Home | IdPage::Apps | IdPage::Info);
            let gone = if page == IdPage::Sports { first } else { 0 };
            let to = rt.focus.settle(&targets, from, entered, start.then_some(first), gone);
            if entered {
                rt.shown.clear();
                if page == IdPage::Apps {
                    rt.steps[0] = 0;
                }
            }
            rt.focus.place(targets, to);
            (to != from).then_some(to)
        });
        if let Some(to) = moved {
            tv_nav::set_focused_tile(laptop, to);
        }
    }
    RT.with_borrow_mut(|rt| rt.page = page);
    if let Some(page) = page
        && page.step().is_some()
    {
        // Scroll when the remote moved focus, not when the wheel or the pointer did.
        let to = RT.with_borrow(|rt| {
            let changed = rt.focus.focused_id().is_some_and(|id| id != rt.shown);
            changed.then_some(rt.focus.index())
        });
        scroll(laptop, page, None, to);
    }
    publish_page_focus(laptop);
}

/// Scroll to `step` (`None`: from where the page is), then as far as target `to` needs.
fn scroll(laptop: &LaptopWindow, page: IdPage, step: Option<usize>, to: Option<usize>) {
    let Some(slot) = page.step() else { return };
    let step = step.unwrap_or_else(|| RT.with_borrow(|rt| rt.steps[slot]));
    let step = match page {
        IdPage::Apps => apps::sync_scroll(laptop, step, to),
        IdPage::Library => library::sync_scroll(laptop, step, to),
        IdPage::Browse => browse::sync_scroll(laptop, step, to),
        _ => return,
    };
    RT.with_borrow_mut(|rt| rt.steps[slot] = step);
}

/// Browse all shows another letter.
fn scroll_to_top() {
    RT.with_borrow_mut(|rt| rt.steps[2] = 0);
}

/// Mouse wheel on every page that scrolls: one row per notch. False on every other page and UI.
/// Called before `tv_nav` borrows its state.
fn wheel(laptop: &LaptopWindow, delta: f32) -> bool {
    let Some(page) = id_page(laptop) else { return false };
    let slot = page.step();
    if matches!(page, IdPage::Home | IdPage::Info) {
        return false;
    }
    let up = RT.with_borrow_mut(|rt| {
        // Touchpads send many small steps.
        if rt.wheel * delta < 0.0 {
            rt.wheel = 0.0;
        }
        rt.wheel += delta;
        if rt.wheel.abs() < WHEEL_STEP {
            return None;
        }
        let up = rt.wheel > 0.0;
        rt.wheel = 0.0;
        Some(up)
    });
    let Some(up) = up else { return true };
    if let Some(slot) = slot {
        let step = RT.with_borrow(|rt| rt.steps[slot]);
        scroll(laptop, page, Some(if up { step.saturating_sub(1) } else { step + 1 }), None);
        return true;
    }
    match page {
        IdPage::Collections => collections::wheel(laptop, up),
        IdPage::Collection => collection::wheel(laptop, up),
        IdPage::Sports => sports::wheel(laptop, up),
        _ => detail::wheel(laptop, up),
    }
    true
}

fn publish_page_focus(laptop: &LaptopWindow) {
    let mut id = String::new();
    if let Some(page) = id_page(laptop) {
        let idx = focused();
        let on = targets(laptop, page).into_iter().nth(idx).map(|t| t.id).unwrap_or_default();
        if page == IdPage::Apps {
            apps::sync_wash(laptop, idx);
        }
        RT.with_borrow_mut(|rt| rt.shown.clone_from(&on));
        match page {
            IdPage::Library => library::on_focus(laptop, &on),
            IdPage::Browse => browse::on_focus(laptop, &on),
            IdPage::Movie | IdPage::Show => detail::on_focus(idx),
            IdPage::Collections => collections::on_focus(laptop, &on),
            IdPage::Collection => collection::on_focus(laptop, &on),
            IdPage::Sports => sports::on_focus(laptop, &on),
            _ => {}
        }
        if !tv_nav::dock_focused() {
            id = on;
        }
    }
    laptop.global::<FloatState>().set_page_focus(id.into());
}

// ---- For the pages ----

/// The focused target's number on the page.
fn focused() -> usize {
    RT.with_borrow(|rt| rt.focus.index())
}

/// Focus target `idx` of the page as it is now.
fn focus_index(laptop: &LaptopWindow, idx: usize) {
    let Some(page) = id_page(laptop) else { return };
    let targets = targets(laptop, page);
    RT.with_borrow_mut(|rt| {
        rt.page = Some(page);
        rt.focus.place(targets, idx);
        rt.fresh = false;
    });
    tv_nav::set_focused_tile(laptop, idx);
    sync_page(laptop);
}

/// Focus `id`. False when the page doesn't have it.
fn focus_id(laptop: &LaptopWindow, id: &str) -> bool {
    let i = page_index(laptop, id);
    if let Some(i) = i {
        focus_index(laptop, i);
    }
    i.is_some()
}

/// Focus target `idx` without scrolling to it: it's under the pointer, or already on screen.
fn point_at(laptop: &LaptopWindow, idx: usize) {
    if let Some(page) = id_page(laptop) {
        let targets = targets(laptop, page);
        RT.with_borrow_mut(|rt| {
            rt.focus.place(targets, idx);
            rt.fresh = false;
        });
    }
    tv_nav::hover_tile(laptop, idx);
}

/// Another page on the same screen (Browse all): start at its first target.
fn enter(laptop: &LaptopWindow) {
    RT.with_borrow_mut(|rt| rt.page = None);
    tv_nav::set_focused_tile(laptop, 0);
    tv_nav::sync(laptop);
}

/// ▼ from the lowest row.
fn to_dock(laptop: &LaptopWindow) {
    tv_nav::focus_dock(laptop);
    tv_nav::sync(laptop);
}

/// The Play key; Space too, as on Orbit's Home.
fn is_play(text: &str) -> bool {
    matches!(text, " " | "Play" | "MediaPlay" | "MediaPlayPause")
}

/// What the page handles its own way. `None`: `any_page_key` does it.
fn page_key(laptop: &LaptopWindow, text: &str) -> Option<bool> {
    let idx = focused();
    match id_page(laptop)? {
        // Back goes to the first button, and two arrows skip Up next.
        IdPage::Home => {
            let to = if is_back(text) {
                (idx != 0).then_some(0)
            } else {
                decode_dir(text).and_then(|dir| home::nav(&home::page_targets(laptop), idx, dir))
            }?;
            point_at(laptop, to);
        }
        IdPage::Apps => {
            let to = apps::sideways(laptop, idx, decode_dir(text)?)?;
            focus_index(laptop, to);
        }
        IdPage::Info => return None,
        IdPage::Library => return library::key(laptop, idx, text),
        IdPage::Browse => return browse::key(laptop, idx, text),
        IdPage::Movie | IdPage::Show => return detail::key(laptop, idx, text),
        IdPage::Collections => return collections::key(laptop, idx, text),
        IdPage::Collection => return collection::key(laptop, idx, text),
        IdPage::Sports => return sports::key(laptop, idx, text),
    }
    Some(true)
}

/// OK, and arrows to the nearest target; ▼ from the lowest goes to the dock. `None`: Back, or a
/// page that isn't Float's.
fn any_page_key(laptop: &LaptopWindow, text: &str) -> Option<bool> {
    let page = id_page(laptop)?;
    if is_ok(text) {
        if let Some(id) = RT.with_borrow(|rt| rt.focus.focused_id().map(str::to_owned)) {
            activate_id(laptop, page, &id);
        }
        return Some(true);
    }
    let dir = decode_dir(text)?;
    let next = RT.with_borrow(|rt| rt.focus.step(dir).map(str::to_owned));
    match next {
        Some(id) => focus_id(laptop, &id),
        None if dir == Dir::Down => {
            to_dock(laptop);
            true
        }
        None => false,
    }
    .into()
}

// ---- Air mouse ----

/// A letter on Browse all's bar, which is one target.
fn letter_of(laptop: &LaptopWindow, id: &str) -> Option<usize> {
    let n = id.strip_prefix("letter:")?.parse().ok()?;
    (id_page(laptop) == Some(IdPage::Browse)).then_some(n)
}

fn page_index(laptop: &LaptopWindow, id: &str) -> Option<usize> {
    targets(laptop, id_page(laptop)?).iter().position(|t| t.id == id)
}

fn hover(laptop: &LaptopWindow, id: &str) {
    let Some(on) = parse(id) else {
        let letter = letter_of(laptop, id);
        if let Some(i) = page_index(laptop, if letter.is_some() { "br:bar" } else { id }) {
            point_at(laptop, i);
            if let Some(n) = letter {
                browse::letter(laptop, n, false);
            } else if id_page(laptop) == Some(IdPage::Library) {
                library::hovered(laptop, id);
            }
        }
        return;
    };
    if RT.with_borrow(|rt| rt.on == Some(on)) {
        return;
    }
    tv_nav::focus_dock(laptop);
    let (cur, main) = here(laptop);
    RT.with_borrow_mut(|rt| {
        rt.on = Some(on);
        rt.hover.stop();
        if let On::Icon(s) = on {
            // A shelf already open swaps after the same rest, so the way up to it stays free.
            let weak = laptop.as_weak();
            rt.hover.start(TimerMode::SingleShot, HOVER_OPENS, move || {
                if let Some(l) = weak.upgrade() {
                    set_open(&l, dock::has_shelf(s, cur, main).then_some(s));
                }
            });
        }
    });
    publish(laptop);
}

fn dock_hover(laptop: &LaptopWindow, inside: bool) {
    let weak = laptop.as_weak();
    RT.with_borrow_mut(|rt| {
        if inside {
            rt.leave.stop();
            return;
        }
        rt.hover.stop();
        if rt.on.is_none() && rt.open.is_none() {
            return;
        }
        rt.leave.start(TimerMode::SingleShot, LEAVE_CLOSES, move || {
            if let Some(l) = weak.upgrade() {
                to_page(&l);
            }
        });
    });
}

/// A click on an icon opens its shelf first; the next one opens the page.
fn click(laptop: &LaptopWindow, id: &str) {
    let Some(on) = parse(id) else {
        if let Some(n) = letter_of(laptop, id) {
            focus_id(laptop, "br:bar");
            browse::letter(laptop, n, true);
        } else if id == "watch-close" {
            library::activate(laptop, id);
        } else if id == "menu-close" {
            sports::activate(laptop, id);
        } else if let Some(i) = page_index(laptop, id) {
            point_at(laptop, i);
            if let Some(page) = id_page(laptop) {
                activate_id(laptop, page, id);
            }
        }
        return;
    };
    tv_nav::focus_dock(laptop);
    if let On::Icon(s) = on {
        let (cur, main) = here(laptop);
        if dock::has_shelf(s, cur, main) && RT.with_borrow(|rt| rt.open != Some(s)) {
            focus_icon(laptop, s);
            return;
        }
    }
    ok(laptop, on);
}

// ---- Remote ----

/// Remote keys. `None`: `tv_nav` gets the key (Back from a page, and everything on the pickers).
fn handle_key(laptop: &LaptopWindow, text: &str) -> Option<bool> {
    let fs = laptop.global::<FloatState>();
    if fs.get_quit_open() {
        quit_key(laptop, text);
        return Some(true);
    }
    if is_picker(&laptop.global::<TvUi>().get_screen()) {
        return None;
    }
    if !tv_nav::dock_focused() {
        RT.with_borrow_mut(|rt| rt.fresh = false);
        return page_key(laptop, text).or_else(|| any_page_key(laptop, text));
    }
    let on = RT.with_borrow(|rt| rt.on);
    let Some(on) = on else {
        // Focus arrived without a sync: start on the current section.
        focus_icon(laptop, here(laptop).0);
        return Some(true);
    };

    if is_back(text) {
        // A page with nothing to focus (Information): Back means Home, as everywhere else.
        if id_page(laptop).is_none_or(|page| !targets(laptop, page).is_empty()) {
            to_page(laptop);
        } else {
            close(laptop);
            tv_nav::go_back(laptop);
        }
        return Some(true);
    }
    if is_ok(text) {
        ok(laptop, on);
        return Some(true);
    }
    let Some(dir) = decode_dir(text) else { return Some(false) };
    let (icons, tiles) = RT.with_borrow(|rt| (rt.icons.clone(), rt.tiles.len()));
    match (on, dir) {
        (On::Icon(s), Dir::Left | Dir::Right) => {
            let i = icons.iter().position(|x| *x == s).unwrap_or(0);
            let next = if dir == Dir::Left { i.saturating_sub(1) } else { (i + 1).min(icons.len().saturating_sub(1)) };
            if let Some(&n) = icons.get(next)
                && n != s
            {
                focus_icon(laptop, n);
            }
        }
        (On::Icon(s), Dir::Up) if tiles > 0 && RT.with_borrow(|rt| rt.open == Some(s)) => focus_tile(laptop, 0),
        (On::Icon(_), Dir::Up) | (On::Tile(_), Dir::Up) => to_page(laptop),
        (On::Icon(_), Dir::Down) => {}
        (On::Tile(i), Dir::Left) => focus_tile(laptop, i.saturating_sub(1)),
        (On::Tile(i), Dir::Right) => focus_tile(laptop, i + 1),
        (On::Tile(_), Dir::Down) => {
            if let Some(s) = RT.with_borrow(|rt| rt.open) {
                focus_icon(laptop, s);
            }
        }
    }
    Some(true)
}

fn focus_tile(laptop: &LaptopWindow, i: usize) {
    RT.with_borrow_mut(|rt| rt.on = Some(On::Tile(i.min(rt.tiles.len().saturating_sub(1)))));
    publish(laptop);
}

fn quit_key(laptop: &LaptopWindow, text: &str) {
    let fs = laptop.global::<FloatState>();
    if is_back(text) {
        fs.set_quit_open(false);
    } else if is_ok(text) {
        if fs.get_quit_focus() == 1 {
            laptop.global::<Dash>().invoke_quit();
        } else {
            fs.set_quit_open(false);
        }
    } else {
        match decode_dir(text) {
            Some(Dir::Left) => fs.set_quit_focus(0),
            Some(Dir::Right) => fs.set_quit_focus(1),
            _ => {}
        }
    }
}

// ---- OK ----

fn ok(laptop: &LaptopWindow, on: On) {
    match on {
        On::Icon(s) => {
            if here(laptop) == (s, true) {
                to_page(laptop);
            } else {
                open_section(laptop, s);
            }
        }
        On::Tile(i) => {
            if let Some(a) = RT.with_borrow(|rt| rt.tiles.get(i).map(|(_, a)| a.clone())) {
                run(laptop, a);
            }
        }
    }
}

/// Open a section's main page, also from one of its own sub-pages.
fn open_section(laptop: &LaptopWindow, s: Section) {
    let screen = laptop.global::<TvUi>().get_screen();
    close(laptop);
    if s == Section::Library {
        library::reset();
        let lib = laptop.global::<Library>();
        if lib.get_browse_all() {
            lib.invoke_set_browse_all(false);
        }
        // From a Movie or Show page: the tab that title belongs to.
        let want = match screen.as_str() {
            "movie" => "movies",
            "show" => "tv",
            _ => "",
        };
        if !want.is_empty() && lib.get_media_tab() != want {
            lib.invoke_set_media_tab(want.into());
        }
    }
    laptop.global::<TvUi>().invoke_tab_clicked(s.tab());
}

fn run(laptop: &LaptopWindow, action: Action) {
    match action {
        Action::Go(s) => return open_section(laptop, s),
        Action::Sports(tab) => {
            laptop.global::<TvUi>().set_sports_tab(tab.into());
            return open_section(laptop, Section::Sports);
        }
        _ => {}
    }
    to_page(laptop);
    match action {
        Action::Resume(key) => laptop.global::<FloatState>().invoke_resume(key.into()),
        Action::JustAdded => open_just_added(laptop),
        Action::App(id) => laptop.global::<HomeState>().invoke_launch_app(id.into()),
        Action::Collection(key) => laptop.global::<Library>().invoke_open_collection(key.into()),
        Action::Screensaver => {
            laptop.global::<TvUi>().set_ambient(true);
            crate::bridge::start_ambient(laptop);
        }
        Action::SleepTimer => laptop.global::<SleepState>().invoke_open_picker(),
        Action::DashboardUi => laptop.global::<Display>().invoke_open_dashboard_picker(),
        Action::Quit => ask_quit(laptop),
        Action::Go(_) | Action::Sports(_) => {}
    }
}

/// Quit asks first, on Cancel.
fn ask_quit(laptop: &LaptopWindow) {
    let fs = laptop.global::<FloatState>();
    fs.set_quit_focus(0);
    fs.set_quit_open(true);
}

/// Just added opens its page. Movie and Show pages are Plex-only: anything else plays.
fn open_just_added(laptop: &LaptopWindow) {
    use tvdash_core::models::{MediaKind, SourceKind};
    let Some(item) = crate::bridge::just_added_item() else { return };
    let lib = laptop.global::<Library>();
    match item.kind {
        MediaKind::Movie if item.source == SourceKind::Plex => lib.invoke_open_movie(item.id.into()),
        MediaKind::Episode | MediaKind::Series if item.source == SourceKind::Plex => lib.invoke_open_show(item.id.into()),
        _ => laptop.global::<HomeState>().invoke_activate_just_added(),
    }
}

// ---- Shelves ----

/// Ask for what a shelf shows, if it isn't there yet.
fn load(laptop: &LaptopWindow, s: Section) {
    match s {
        // Loading collections switches the Library to Movies, so not under an open TV tab.
        Section::Collections => {
            let on_library = here(laptop).0 == Section::Library;
            if !(on_library && laptop.global::<Library>().get_media_tab() == "tv") {
                crate::bridge::ensure_collections_loaded(laptop);
            }
        }
        Section::Sports => {
            if RT.with_borrow(|rt| rt.scores_asked.is_some_and(|t| t.elapsed() < SCORES_AGE)) {
                return;
            }
            RT.with_borrow_mut(|rt| rt.scores_asked = Some(Instant::now()));
            // Today and every league: that's what the counts say.
            laptop.global::<Scoreboard>().invoke_load("".into(), "".into(), false);
            laptop.global::<Sports>().invoke_load("".into(), 0);
        }
        _ => {}
    }
}

fn tile(kind: &str, r: Rect, title: &str, meta: &str) -> FloatShelfTile {
    FloatShelfTile {
        kind: kind.into(),
        title: title.into(),
        meta: meta.into(),
        x: r.x,
        y: r.y,
        w: r.w,
        h: r.h,
        label_w: r.w,
        color: Color::from_rgb_u8(0x47, 0x4D, 0x59),
        ink: Color::from_rgb_u8(0xF2, 0xF4, 0xF7),
        ..Default::default()
    }
}

/// The tiles of one shelf, and the line shown when there are none.
/// `None` while the app state is busy: keep what's on screen.
fn build(laptop: &LaptopWindow, s: Section, icons: usize) -> Option<(Vec<(FloatShelfTile, Action)>, &'static str)> {
    let out = match s {
        Section::Home => (Vec::new(), ""),
        Section::Apps => (app_tiles(laptop, icons), "No apps opened yet"),
        Section::Info => (info_tiles(laptop, icons), "No weather yet"),
        Section::Library => (library_tiles(laptop, icons)?, "Nothing to continue"),
        Section::Collections => {
            let all = laptop.global::<Library>().get_collections().row_count();
            let empty = if all == 0 { "Loading collections…" } else { "Every collection is watched" };
            (collection_tiles(laptop, icons), empty)
        }
        Section::Sports => (sports_tiles(laptop, icons), ""),
        Section::Settings => (settings_tiles(laptop, icons), ""),
    };
    Some(out)
}

fn library_tiles(laptop: &LaptopWindow, icons: usize) -> Option<Vec<(FloatShelfTile, Action)>> {
    let slots = dock::poster_rects(icons, true);
    let mut out: Vec<_> = crate::bridge::continue_posters(5)?
        .into_iter()
        .zip(&slots)
        .map(|(c, r)| {
            let t = FloatShelfTile {
                has_art: c.has_thumb,
                art: c.thumb,
                progress: c.progress,
                ..tile("poster", *r, &c.title, &c.meta)
            };
            (t, Action::Resume(c.key.to_string()))
        })
        .collect();
    let ja = laptop.global::<HomeState>().get_just_added();
    if ja.visible {
        let t = FloatShelfTile {
            has_art: ja.has_art,
            art: ja.art,
            tag: words::JUST_ADDED.into(),
            divider: true,
            ..tile("poster", slots[5], &ja.title, &ja.subtitle)
        };
        out.push((t, Action::JustAdded));
    }
    Some(out)
}

fn app_tiles(laptop: &LaptopWindow, icons: usize) -> Vec<(FloatShelfTile, Action)> {
    let apps = laptop.global::<AppsPage>().get_apps();
    let now = Utc::now().timestamp();
    let recent: Vec<_> = crate::bridge::recent_apps()
        .into_iter()
        .filter_map(|(id, at)| apps.iter().find(|a| a.id == id.as_str()).map(|a| (a, at)))
        .take(6)
        .collect();
    let rects = dock::app_rects(icons, recent.len());
    recent
        .into_iter()
        .zip(rects)
        .map(|((a, at), r)| {
            let t = FloatShelfTile {
                has_art: a.has_logo,
                art: a.logo,
                color: a.color,
                ink: a.text_color,
                label_w: 160.0,
                ..tile("app", r, &a.name, &crate::format::last_used(at, now))
            };
            (t, Action::App(a.id.to_string()))
        })
        .collect()
}

fn info_tiles(laptop: &LaptopWindow, icons: usize) -> Vec<(FloatShelfTile, Action)> {
    let info = laptop.global::<InfoState>();
    let tomorrow = info.get_days().iter().find(|d| !d.today);
    let leaf = matches!(info.get_leaf_state().as_str(), "charging" | "done");
    let mut weights = Vec::new();
    if info.get_hours().row_count() > 0 {
        weights.push(3.2);
    }
    if tomorrow.is_some() {
        weights.push(1.0);
    }
    if leaf {
        weights.push(1.2);
    }
    let mut rects = dock::card_rects(icons, &weights).into_iter();
    let mut out = Vec::new();
    if info.get_hours().row_count() > 0
        && let Some(r) = rects.next()
    {
        // The six hours themselves are drawn from InfoState.hours.
        out.push((tile("hours", r, "", ""), Action::Go(Section::Info)));
    }
    if let Some(d) = tomorrow
        && let Some(r) = rects.next()
    {
        let t = FloatShelfTile { big: d.hi, icon: d.glyph, ..tile("card", r, "Tomorrow", &format!("Low {}", d.lo)) };
        out.push((t, Action::Go(Section::Info)));
    }
    if leaf && let Some(r) = rects.next() {
        let pct = |f: f32| (f.clamp(0.0, 1.0) * 100.0).round() as i32;
        let meta = if info.get_leaf_state() == "done" {
            "Done".to_string()
        } else {
            format!("{}% by {}", pct(info.get_leaf_target()), info.get_leaf_stop_time())
        };
        let t = FloatShelfTile {
            big: format!("{}%", pct(info.get_leaf_now())).into(),
            icon: "battery".into(),
            color: Color::from_rgb_u8(0x7E, 0xE0, 0xB0),
            ink: Color::from_rgb_u8(0x10, 0x23, 0x1A),
            ..tile("card", r, "Leaf", &meta)
        };
        out.push((t, Action::Go(Section::Info)));
    }
    out
}

fn collection_tiles(laptop: &LaptopWindow, icons: usize) -> Vec<(FloatShelfTile, Action)> {
    laptop
        .global::<Library>()
        .get_collections()
        .iter()
        .filter(|c| c.progress < 0.999)
        .zip(dock::poster_rects(icons, false))
        .map(|(c, r)| {
            let t = FloatShelfTile {
                has_art: c.has_poster,
                art: c.poster,
                progress: c.progress,
                ..tile("poster", r, &c.title, &c.detail)
            };
            (t, Action::Collection(c.rating_key.to_string()))
        })
        .collect()
}

fn sports_tiles(laptop: &LaptopWindow, icons: usize) -> Vec<(FloatShelfTile, Action)> {
    let sb = laptop.global::<Scoreboard>();
    let sp = laptop.global::<Sports>();
    // "–" until the numbers are in, so 0 always means none.
    let count = |n: usize, known: bool| if known { n.to_string() } else { "–".into() };
    let scores = sb.get_choices().row_count() > 0 && !sb.get_loading();
    let games = sp.get_choices().row_count() > 0 && !sp.get_loading();
    let live = sb.get_live_cards().row_count();
    let days = format!("Next {} days", sports::DAYS);
    let cards = [
        (count(live, scores), words::LIVE_NOW, words::SCOREBOARD, "scoreboard", scores && live > 0),
        (count(sb.get_upcoming_cards().row_count(), scores), "Later today", words::SCOREBOARD, "scoreboard", false),
        (count(sp.get_total_count().max(0) as usize, games), &days, words::COMPETITIONS, "competitions", false),
    ];
    cards
        .into_iter()
        .zip(dock::card_rects(icons, &[1.0; 3]))
        .map(|((n, title, meta, tab, hot), r)| {
            let mut t = FloatShelfTile { big: n.into(), ..tile("card", r, title, meta) };
            if hot {
                t.color = Color::from_rgb_u8(0xA6, 0x3A, 0x3A);
            }
            (t, Action::Sports(tab))
        })
        .collect()
}

fn settings_tiles(laptop: &LaptopWindow, icons: usize) -> Vec<(FloatShelfTile, Action)> {
    let sleep = laptop.global::<SleepState>().get_label();
    let ui = laptop.global::<Display>().get_dashboard_ui_label();
    let cards = [
        ("screensaver", words::SCREENSAVER, "Start now", 0xA85A1C, Action::Screensaver),
        ("moon", words::SLEEP_TIMER, sleep.as_str(), 0x6A4CC4, Action::SleepTimer),
        ("tv", "Dashboard UI", ui.as_str(), 0x3E6BD0, Action::DashboardUi),
        ("power", "Quit tvdash", "Asks first", 0xA63A3A, Action::Quit),
    ];
    cards
        .into_iter()
        .zip(dock::card_rects(icons, &[1.0; 4]))
        .map(|((icon, title, meta, rgb, action), r)| {
            let t = FloatShelfTile {
                icon: icon.into(),
                color: Color::from_argb_encoded(0xFF00_0000 | rgb),
                ..tile("card", r, title, meta)
            };
            (t, action)
        })
        .collect()
}

/// Hand the dock's state to Slint. A closed shelf keeps its last tiles while it fades out.
fn publish(laptop: &LaptopWindow) {
    let fs = laptop.global::<FloatState>();
    let (cur, _) = here(laptop);
    let (open, icons, old) = RT.with_borrow(|rt| (rt.open, rt.icons.clone(), rt.tiles.clone()));

    if fs.get_items().row_count() != icons.len() {
        let items: Vec<FloatDockItem> = icons
            .iter()
            .map(|s| FloatDockItem { id: s.id().into(), label: s.label().into(), icon: s.icon().into() })
            .collect();
        fs.set_items(ModelRc::new(VecModel::from(items)));
    }
    if let Some(s) = open
        && let Some((tiles, empty)) = build(laptop, s, icons.len())
    {
        if tiles != old || fs.get_shelf_section() != s.id() {
            fs.set_shelf(ModelRc::new(VecModel::from(tiles.iter().map(|(t, _)| t.clone()).collect::<Vec<_>>())));
        }
        fs.set_shelf_empty(if tiles.is_empty() { empty } else { "" }.into());
        fs.set_shelf_title(s.label().into());
        fs.set_shelf_section(s.id().into());
        fs.set_shelf_hint(if tiles.is_empty() { "OK for all" } else { "▲ to pick · OK for all" }.into());
        RT.with_borrow_mut(|rt| {
            // Fewer tiles than before: stay on the last one, or drop back to the icon.
            if let Some(On::Tile(i)) = rt.on
                && i >= tiles.len()
            {
                rt.on = Some(tiles.len().checked_sub(1).map_or(On::Icon(s), On::Tile));
            }
            rt.tiles = tiles;
        });
    }

    let on = RT.with_borrow(|rt| rt.on);
    let id = match on {
        Some(On::Icon(s)) => format!("dock:{}", s.id()),
        Some(On::Tile(i)) => format!("shelf:{i}"),
        None => String::new(),
    };
    // The open section's icon stays big while focus is on its shelf.
    let lit = match on {
        Some(On::Icon(s)) => Some(s),
        Some(On::Tile(_)) => open,
        None => None,
    };
    fs.set_focus_id(id.into());
    fs.set_lit(lit.and_then(|s| icons.iter().position(|x| *x == s)).map_or(-1, |i| i as i32));
    fs.set_current(cur.id().into());
    fs.set_open(open.is_some());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_parse() {
        assert_eq!(parse("dock:library"), Some(On::Icon(Section::Library)));
        assert_eq!(parse("shelf:3"), Some(On::Tile(3)));
        assert_eq!(parse("dock:search"), None);
        assert_eq!(parse("poster:3"), None);
    }
}
