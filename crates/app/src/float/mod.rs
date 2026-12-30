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
mod page_focus;
mod shelf;
mod sports;
mod titles;

use std::cell::RefCell;
use std::time::{Duration, Instant};

use dock::Section;
use slint::{ComponentHandle, Timer, TimerMode};
use tvdash_core::config::DashboardUi;

use crate::bridge::info::Facts;
use crate::dashboards::{Dashboard, Info, LibraryInfo};
use crate::focus::{Dir, Rect};
use crate::nav::{FocusSet, Target};
use crate::settings::rows::Row;
use crate::shell_tv::{Page, Tab};
use crate::tv_nav::{self, decode_dir, is_back, is_ok};
use crate::{
    Dash, Display, FloatShelfTile, FloatState, HomeState, LaptopWindow, Library, SleepState, SportsSettings, TvUi,
    UiTheme,
};

use page_focus::*;
#[cfg(test)]
pub(crate) use page_focus::press_all;
use shelf::*;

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
        match id_page(laptop) {
            Some(IdPage::Sports) => {
                sports::refresh(laptop);
                sync_page(laptop);
            }
            Some(IdPage::Home) => {
                home::on_minute(laptop);
                sync_page(laptop);
            }
            Some(_) => sync_page(laptop),
            None => {}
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
        Page::Collection(crate::bridge::collection_pages::wanted())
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

// ---- For the pages ----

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
        // Back goes to the first button; arrows follow the Home nav table.
        IdPage::Home => {
            if is_back(text) {
                let to = (idx != 0).then_some(0)?;
                point_at(laptop, to);
                return Some(true);
            }
            let dir = decode_dir(text)?;
            match home::nav(&home::page_targets(laptop), idx, dir)? {
                nav::Go::To(to) => point_at(laptop, to),
                nav::Go::Below => to_dock(laptop),
                nav::Go::End => {}
            }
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
        Action::Sports(tab) => return open_sports_tab(laptop, tab),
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

fn open_sports_tab(laptop: &LaptopWindow, tab: &str) {
    laptop.global::<TvUi>().set_sports_tab(tab.into());
    open_section(laptop, Section::Sports);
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
