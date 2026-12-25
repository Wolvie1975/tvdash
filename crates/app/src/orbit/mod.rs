//! Orbit's focus: where the arrows go and what has the ring. The mouse uses the same actions as the
//! remote. `pages.rs` has what each page can focus and what OK does; `wheel.rs` draws a Show's seasons
//! and episodes, and `orbit_ring.rs` the games on Sports.
//!
//! The pills at the top are `tv_nav`'s menu, and every page has them. The rest of this folder is
//! drawing help, and some of it is used by the other dashboards too.

pub mod counts;
pub mod home;
pub mod intro_frame;
pub mod letters;
pub mod library_rail;
pub mod orbit_ring;
mod pages;
pub mod rings;
#[cfg(test)]
mod tests;
pub mod wheel;

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use slint::ComponentHandle;
use tvdash_core::config::DashboardUi;

use crate::dashboards::{Dashboard, Info, LibraryInfo};
use crate::focus::{Dir, Rect};
use crate::nav::FocusSet;
use crate::shell_tv::{Page, Tab};
use crate::tv_nav::{self, decode_dir, is_back, is_ok};
use crate::{Display, LaptopWindow, Library, OrbitState, Sports, TvUi, UiTheme, Watch};

/// ▲ ▼ along the seasons show a season's episodes after this long on it.
const SEASON_WAIT: Duration = Duration::from_millis(250);

/// Orbit's pages. Settings and the pickers are shared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum View {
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
    Search,
    /// Search, with one result open.
    Result,
}

#[derive(Default)]
struct Runtime {
    /// The page of the last sync. "" while it's a shared one.
    screen: String,
    focus: FocusSet,
    /// The page was just opened: focus belongs on its start, also when that loads later.
    fresh: bool,
    /// The list item that last had focus.
    selected: HashMap<View, String>,
    /// A collection opened from this movie starts on it.
    from_movie: Option<String>,
    /// Search was opened for its results.
    results: bool,
    /// A season was opened: focus goes to its episodes, once they're there.
    enter_season: bool,
}

thread_local! {
    static RT: RefCell<Runtime> = RefCell::default();
    static SEASON_TIMER: slint::Timer = slint::Timer::default();
}

static INFO: Info = Info {
    ui: DashboardUi::Orbit,
    built_in: cfg!(feature = "ui-orbit"),
    tabs: &Tab::ORDER,
    // Below the round clock.
    settings_area: Rect { x: 110.0, y: 200.0, w: 1700.0, h: 820.0 },
    search: true,
    page_while_playing: true,
    movie_tab: "cast",
    about_show: true,
    all_sports_days: false,
    library: LibraryInfo {
        // Two rows of five.
        shelf: 10,
        rail: true,
        all_episodes: true,
        episode_counts: false,
        browse: true,
    },
};

pub struct Orbit;

impl Dashboard for Orbit {
    fn info(&self) -> &'static Info {
        &INFO
    }

    fn wire(&self, laptop: &LaptopWindow) {
        wire(laptop);
    }

    fn sports_changed(&self, laptop: &LaptopWindow) {
        orbit_ring::refresh(laptop);
    }

    fn owns(&self, page: &Page) -> bool {
        !matches!(page, Page::DashboardPicker | Page::QuickSwitchPicker | Page::ClockFacePicker | Page::Settings)
    }

    fn theme_name(&self, theme: UiTheme) -> &'static str {
        match theme {
            UiTheme::Dark => "Espresso",
            UiTheme::Aubergine => "Aubergine",
            UiTheme::Ku => "Kansas Dark",
            UiTheme::Stone => "Stone",
            UiTheme::Mist => "Mist",
        }
    }

    fn sync(&self, laptop: &LaptopWindow) {
        sync(laptop);
    }

    fn hovered(&self, laptop: &LaptopWindow) {
        sync(laptop);
    }

    /// Every list scrolls itself.
    fn wheel(&self, _laptop: &LaptopWindow, _delta: f32) -> bool {
        true
    }

    fn key(&self, laptop: &LaptopWindow, text: &str) -> Option<bool> {
        let view = current(laptop)?;
        let dir = decode_dir(text);
        if tv_nav::dock_focused() {
            // Back from Home's menu goes to the page. ◀ ▶ switch sections: that's `tv_nav`'s.
            let to_page = is_ok(text) || dir == Some(Dir::Down) || (is_back(text) && view == View::Home);
            if !to_page {
                return None;
            }
            if focused().is_some() {
                tv_nav::leave_dock(laptop);
            }
            return Some(true);
        }
        if is_back(text) {
            return back(laptop, view).then_some(true);
        }
        // Space and Play start something played recently. OK opens its page.
        if view == View::Home
            && matches!(text, " " | "Play" | "MediaPlay" | "MediaPlayPause")
            && let Some(key) = focused().as_deref().and_then(|id| id.strip_prefix("recent:"))
        {
            used();
            laptop.global::<crate::HomeState>().invoke_activate_up_next(key.into());
            return Some(true);
        }
        if dir.is_none() && !is_ok(text) {
            return None;
        }
        used();
        let Some(dir) = dir else {
            if let Some(id) = focused() {
                activate(laptop, view, &id);
            }
            return Some(true);
        };
        Some(arrow(laptop, view, dir))
    }

    fn open_collection(&self, _laptop: &LaptopWindow, movie: Option<String>) -> Page {
        RT.with_borrow_mut(|rt| {
            rt.screen.clear();
            rt.from_movie = movie;
        });
        Page::Collection(crate::bridge::float_collections::wanted())
    }

    fn search_opens_on_results(&self) {
        RT.with_borrow_mut(|rt| {
            rt.screen.clear();
            rt.results = true;
        });
    }
}

/// Wire Orbit's globals (called once from `callbacks::wire`).
fn wire(laptop: &LaptopWindow) {
    let st = laptop.global::<OrbitState>();
    let w = laptop.as_weak();
    st.on_hover(move |id| {
        if let Some(l) = w.upgrade() {
            point_at(&l, &id);
        }
    });
    let w = laptop.as_weak();
    st.on_activate(move |id| {
        if let Some(l) = w.upgrade() {
            click(&l, &id);
        }
    });
    wheel::wire(laptop);
    orbit_ring::wire(laptop);
}

fn current(laptop: &LaptopWindow) -> Option<View> {
    if laptop.global::<Display>().get_dashboard_ui() != "orbit" {
        return None;
    }
    Some(match laptop.global::<TvUi>().get_screen().as_str() {
        "home" => View::Home,
        "apps" => View::Apps,
        "info" => View::Info,
        "library" if laptop.global::<Library>().get_browse_all() => View::Browse,
        "library" => View::Library,
        "movie" => View::Movie,
        "show" => View::Show,
        "collections" => View::Collections,
        "collection" => View::Collection,
        "sports" => View::Sports,
        "search" if laptop.global::<Watch>().get_detail_open() => View::Result,
        "search" => View::Search,
        _ => return None,
    })
}

fn focused() -> Option<String> {
    RT.with_borrow(|rt| rt.focus.focused_id().map(str::to_owned))
}

/// The page was used: focus stays where it's put from here on.
fn used() {
    RT.with_borrow_mut(|rt| (rt.fresh, rt.from_movie, rt.results, rt.enter_season) = (false, None, false, false));
}

/// The pointer is on `id`.
fn point_at(laptop: &LaptopWindow, id: &str) {
    if current(laptop).is_none() {
        return;
    }
    let Some(idx) = RT.with_borrow(|rt| rt.focus.position(id)) else { return };
    if tv_nav::dock_focused() || tv_nav::focused_tile() != idx {
        used();
        tv_nav::hover_tile(laptop, idx);
    }
}

/// A click on `id`.
fn click(laptop: &LaptopWindow, id: &str) {
    if let Some(view) = current(laptop) {
        point_at(laptop, id);
        activate(laptop, view, id);
    }
}

fn activate(laptop: &LaptopWindow, view: View, id: &str) {
    if id == "back" {
        tv_nav::go_back(laptop);
        return;
    }
    pages::activate(laptop, view, id);
    if id.starts_with("season:") {
        RT.with_borrow_mut(|rt| rt.enter_season = true);
    }
    // Most of them change the page without an event that would do this.
    tv_nav::sync(laptop);
}

/// Back inside the page. False: Back leaves it.
fn back(laptop: &LaptopWindow, view: View) -> bool {
    let id = focused().unwrap_or_default();
    let kind = id.split(':').next().unwrap_or_default();
    let go = |to: Option<String>| {
        let idx = RT.with_borrow(|rt| to.and_then(|id| rt.focus.position(&id)));
        if let Some(i) = idx {
            used();
            tv_nav::hover_tile(laptop, i);
        }
        idx.is_some()
    };
    match view {
        View::Result => laptop.global::<Watch>().invoke_close_detail(),
        View::Browse => {
            laptop.global::<Library>().invoke_set_browse_all(false);
            tv_nav::sync(laptop);
        }
        // To the first button.
        View::Home => {
            let first = RT.with_borrow(|rt| rt.focus.id_at(0).map(str::to_owned));
            return first.as_deref() != Some(id.as_str()) && go(first);
        }
        // Up through the page: the shelf's name, then the tabs.
        View::Library => {
            return match kind {
                "tab" => false,
                "shelf" => go(pages::chosen(laptop, view, "tab")),
                _ => go(pages::chosen(laptop, view, "shelf")) || go(pages::chosen(laptop, view, "tab")),
            };
        }
        // The game in the middle, the filter, all leagues, the menu.
        View::Sports => {
            let at_first = pages::first_league(laptop);
            let to_menu = match kind {
                "link" | "first" | "second" | "page" => !go(Some("game".into())),
                "game" => !go(pages::chosen(laptop, view, "league").or(at_first)),
                "league" if at_first.as_deref().is_some_and(|first| first != id) => {
                    go(at_first.clone());
                    activate(laptop, view, &at_first.unwrap_or_default());
                    false
                }
                _ => true,
            };
            if to_menu {
                tv_nav::focus_menu(laptop);
            }
        }
        _ => return false,
    }
    true
}

/// OK on everything the page on screen has, except "‹ Back". Returns how many that was.
#[cfg(test)]
pub(crate) fn press_all(laptop: &LaptopWindow) -> usize {
    let view = current(laptop).expect("one of Orbit's pages");
    let ids: Vec<String> =
        RT.with_borrow(|rt| (0..rt.focus.rects().len()).filter_map(|i| rt.focus.id_at(i).map(str::to_owned)).collect());
    for id in ids.iter().filter(|id| *id != "back") {
        pages::activate(laptop, view, id);
    }
    ids.len()
}

// ---- Focus ----

fn sync(laptop: &LaptopWindow) {
    let Some(view) = current(laptop) else {
        RT.with_borrow_mut(|rt| rt.screen.clear());
        laptop.global::<OrbitState>().set_focus_id("".into());
        return;
    };
    let screen = laptop.global::<TvUi>().get_screen();
    if view == View::Sports {
        tv_nav::sports_ensure_loaded(laptop);
        if RT.with_borrow(|rt| rt.screen != screen.as_str()) {
            orbit_ring::refresh(laptop);
        }
    }
    let from = tv_nav::focused_tile();
    let to = RT.with_borrow_mut(|rt| {
        let entered = rt.screen != screen.as_str();
        if entered {
            rt.screen = screen.to_string();
            rt.fresh = from == 0;
            rt.enter_season = false;
            if rt.fresh {
                rt.selected.remove(&view);
            }
        }
        let list = pages::targets(laptop, view);
        let place = |id: &str| list.iter().position(|t| t.id == id);
        let start = place(&pages::start(laptop, view, rt, &list)).unwrap_or(0);
        let selected = pages::item(laptop, view, rt.selected.get(&view)).and_then(|id| place(&id));
        let first = || list.iter().position(|t| pages::in_list(view, &t.id));
        let gone = match rt.focus.focused_id() {
            // Another day or page of games.
            Some(id) if view == View::Sports && pages::in_list(view, id) => first(),
            Some(id) => pages::instead(id).and_then(place),
            None => None,
        };
        let gone = gone.or(selected).unwrap_or(start);
        let mut to = rt.focus.settle(&list, from, entered, rt.fresh.then_some(start), gone);
        if rt.enter_season
            && view == View::Show
            && let Some(ep) = pages::first_unwatched(laptop).and_then(|id| place(&id))
        {
            rt.enter_season = false;
            to = ep;
        }
        if let Some(t) = list.get(to).filter(|t| pages::in_list(view, &t.id)) {
            rt.selected.insert(view, t.id.clone());
        }
        rt.focus.place(list, to);
        to
    });
    if to != from {
        tv_nav::set_focused_tile(laptop, to);
    }
    publish(laptop, view);
}

fn publish(laptop: &LaptopWindow, view: View) {
    let id = focused().filter(|_| !tv_nav::dock_focused()).unwrap_or_default();
    if view == View::Library && pages::in_list(view, &id) {
        pages::show_item(laptop, &id);
    }
    let selected = RT.with_borrow(|rt| pages::item(laptop, view, rt.selected.get(&view)));
    // The selected item's number in the list.
    let sel = RT.with_borrow(|rt| {
        let ids = (0..).map_while(|i| rt.focus.id_at(i));
        ids.filter(|id| pages::in_list(view, id)).position(|id| Some(id) == selected.as_deref())
    });
    let st = laptop.global::<OrbitState>();
    st.set_sel(sel.unwrap_or(0) as i32);
    st.set_focus_id(id.as_str().into());
    if view == View::Show {
        wheel::draw(laptop, &id, selected.as_deref());
    }
}

/// An arrow key on the page. False: it goes nowhere.
fn arrow(laptop: &LaptopWindow, view: View, dir: Dir) -> bool {
    let Some(id) = focused() else {
        if dir == Dir::Up {
            tv_nav::focus_menu(laptop);
        }
        return dir == Dir::Up;
    };
    let kind = id.split(':').next().unwrap_or_default();
    match (view, kind, dir) {
        // Into the season's episodes.
        (View::Show, "season", Dir::Right) => {
            activate(laptop, view, &id);
            return true;
        }
        // The games go round the one in the middle.
        (View::Sports, "game", Dir::Up | Dir::Down) => {
            orbit_ring::turn(laptop, if dir == Dir::Up { -1 } else { 1 });
            return true;
        }
        _ => {}
    }
    let Some(i) = RT.with_borrow(|rt| step(laptop, view, rt, dir)) else {
        // Past the end of the games is the next page of them.
        if view == View::Sports && pages::in_list(view, &id) && orbit_ring::turn_page(laptop, dir) {
            return true;
        }
        if dir == Dir::Up && view != View::Result && !(view == View::Sports && pages::in_list(view, &id)) {
            tv_nav::focus_menu(laptop);
            return true;
        }
        return false;
    };
    tv_nav::set_focused_tile(laptop, i);
    sync(laptop);
    let Some(now) = focused() else { return true };
    // Along these, what they show follows.
    let along = now.split(':').next() == Some(kind);
    match (view, kind) {
        (View::Library, "shelf") | (View::Browse, "letter") | (View::Movie, "tab") if along => activate(laptop, view, &now),
        (View::Show, "season") if along => season_soon(laptop, now),
        _ => {}
    }
    true
}

/// The mouse wheel over a Show's rings moves along the one with focus, or along the episodes.
fn turn_wheel(laptop: &LaptopWindow, dir: Dir) {
    if current(laptop) != Some(View::Show) {
        return;
    }
    let on_ring = focused().is_some_and(|id| id.starts_with("season:") || id.starts_with("ep:"));
    if on_ring && !tv_nav::dock_focused() {
        used();
        arrow(laptop, View::Show, dir);
    } else if let Some(ep) = RT.with_borrow(|rt| pages::item(laptop, View::Show, rt.selected.get(&View::Show))) {
        point_at(laptop, &ep);
    }
}

/// Show this season's episodes, if focus stays on it.
fn season_soon(laptop: &LaptopWindow, id: String) {
    let w = laptop.as_weak();
    SEASON_TIMER.with(|t| {
        t.start(slint::TimerMode::SingleShot, SEASON_WAIT, move || {
            if let Some(l) = w.upgrade()
                && current(&l) == Some(View::Show)
                && !tv_nav::dock_focused()
                && focused().as_deref() == Some(id.as_str())
            {
                pages::activate(&l, View::Show, &id);
                tv_nav::sync(&l);
            }
        });
    });
}

/// Where an arrow goes. `None`: nowhere on the page.
fn step(laptop: &LaptopWindow, view: View, rt: &Runtime, dir: Dir) -> Option<usize> {
    let f = &rt.focus;
    let id = f.focused_id()?;
    let kind_of = |id: &str| id.split(':').next().unwrap_or_default().to_owned();
    let from = kind_of(id);
    let from = from.as_str();
    let (i, count) = (f.index(), f.rects().len());
    let find = |id: &str| f.position(id);
    let first = |kind: &str| (0..count).find(|i| f.id_at(*i).is_some_and(|id| kind_of(id) == kind));
    let listed = pages::in_list(view, id);
    let is_item = |i: usize| f.id_at(i).is_some_and(|id| pages::in_list(view, id));
    // Among the list's items, or among the buttons.
    let same = || f.by_rows(dir, |to| pages::in_list(view, to) == listed);
    // The next or previous one of these kinds, in the page's order.
    let beside = |kinds: &[&str]| {
        let to = if matches!(dir, Dir::Left | Dir::Up) { i.checked_sub(1)? } else { i + 1 };
        f.id_at(to).filter(|id| kinds.contains(&kind_of(id).as_str())).map(|_| to)
    };
    // Into the list: on its selected item.
    let list = || {
        pages::item(laptop, view, rt.selected.get(&view)).and_then(|id| find(&id)).or_else(|| (0..count).find(|i| is_item(*i)))
    };
    // The chosen one in a row of choices.
    let chosen = |row: &str| pages::chosen(laptop, view, row).and_then(|id| find(&id)).or_else(|| first(row));
    let across = matches!(dir, Dir::Left | Dir::Right);
    match view {
        View::Home => match (from, dir) {
            ("saver" | "sleep", Dir::Left | Dir::Right) => beside(&["saver", "sleep"]),
            ("saver" | "sleep", Dir::Down) => {
                find("play").or_else(|| find("leaf")).or_else(|| first("recent")).or_else(|| first("tonight")).or_else(|| first("app"))
            }
            ("play" | "page" | "leaf" | "saver" | "sleep", Dir::Up) => None,
            ("play" | "page" | "leaf", Dir::Left) => beside(&["play", "page", "leaf"]).or_else(|| find("saver")),
            ("play" | "page" | "leaf", Dir::Right) => beside(&["play", "page", "leaf"]),
            ("leaf", Dir::Down) => first("app").or_else(|| first("tonight")).or_else(|| first("recent")),
            ("play" | "page", Dir::Down) => first("recent").or_else(|| first("tonight")).or_else(|| first("app")),
            ("tonight", Dir::Left) => first("tonight").and_then(|t| t.checked_sub(1)).filter(|t| f.id_at(*t).is_some_and(|id| kind_of(id) == "recent")),
            ("tonight", Dir::Right) => first("app"),
            ("tonight", Dir::Down) => beside(&["tonight"]),
            ("app", Dir::Left) => beside(&["app"]).or_else(|| first("tonight")).or_else(|| beside(&["recent"])),
            (_, Dir::Left | Dir::Right) => beside(&["recent", "tonight", "app"]),
            (_, Dir::Down) => None,
            (_, Dir::Up) => {
                let row = if from == "tonight" { beside(&["tonight"]) } else { None };
                row.or_else(|| find("play")).or_else(|| find("leaf")).or_else(|| find("saver"))
            }
        },

        // Round the clock face, whichever way goes where the arrow points.
        View::Apps if from == "app" => {
            let rects = f.rects();
            let n = (0..count).filter(|i| is_item(*i)).count();
            let toward = |to: usize| {
                let (a, b) = (rects[i], rects[to]);
                match dir {
                    Dir::Up => a.y - b.y,
                    Dir::Down => b.y - a.y,
                    Dir::Left => a.x - b.x,
                    Dir::Right => b.x - a.x,
                }
            };
            let round = [(i + 1) % n, (i + n - 1) % n].into_iter().max_by(|a, b| toward(*a).total_cmp(&toward(*b)));
            round.filter(|to| toward(*to) > 1.0).or_else(|| if dir == Dir::Right { find("last") } else { None })
        }
        View::Apps => if dir == Dir::Left { list() } else { None },

        View::Info => None,

        View::Library => match (from, dir) {
            ("item", Dir::Left | Dir::Right) => beside(&["item"]),
            ("item", Dir::Up) => find("play").or_else(|| chosen("shelf")).or_else(|| chosen("tab")),
            ("item", Dir::Down) => find("saver"),
            ("saver" | "sleep", Dir::Left | Dir::Right) => beside(&["saver", "sleep"]),
            ("saver" | "sleep", Dir::Up) => list().or_else(|| chosen("shelf")).or_else(|| chosen("tab")),
            ("saver" | "sleep", Dir::Down) => None,
            ("tab" | "shelf", Dir::Left | Dir::Right) => beside(&[from]),
            ("tab", Dir::Up) => None,
            ("tab", Dir::Down) => chosen("shelf").or_else(|| find("play")).or_else(|| find("saver")),
            ("shelf", Dir::Up) => chosen("tab"),
            ("shelf", Dir::Down) => find("play").or_else(|| find("saver")),
            (_, Dir::Left | Dir::Right) => beside(&["play", "restart", "page"]),
            (_, Dir::Up) => chosen("shelf").or_else(|| chosen("tab")),
            (_, Dir::Down) => list(),
        },

        View::Browse => match (from, dir) {
            ("item", _) => same().or_else(|| match dir {
                Dir::Up => find("tab:browse"),
                Dir::Left => chosen("letter"),
                _ => None,
            }),
            ("letter", Dir::Up) => beside(&["letter"]).or_else(|| find("tab:browse")),
            ("letter", Dir::Down) => beside(&["letter"]).or_else(|| find("saver")),
            ("letter", Dir::Right) => list(),
            ("letter", Dir::Left) => None,
            ("saver" | "sleep", Dir::Left | Dir::Right) => beside(&["saver", "sleep"]),
            ("saver" | "sleep", Dir::Up) => chosen("letter"),
            ("saver" | "sleep", Dir::Down) => None,
            (_, Dir::Left | Dir::Right) => beside(&["library", "tab", "sort"]),
            (_, Dir::Down) => chosen("letter"),
            (_, Dir::Up) => None,
        },

        View::Movie => match (from, dir) {
            ("back", Dir::Down) => find("play"),
            ("back", _) => None,
            ("tab", Dir::Left) => beside(&["tab"]).or_else(|| find("play")),
            ("tab", Dir::Right) => beside(&["tab"]),
            ("tab", Dir::Down) => (0..count).find(|i| is_item(*i)),
            ("tab", Dir::Up) => None,
            ("collection", Dir::Up) => find("play"),
            ("collection", Dir::Right) => list().or_else(|| chosen("tab")),
            ("collection", _) => None,
            _ if listed => same().or_else(|| match dir {
                Dir::Up => chosen("tab"),
                Dir::Left => find("play"),
                _ => None,
            }),
            (_, Dir::Left) => beside(&["play", "restart", "trailer"]),
            (_, Dir::Right) => beside(&["restart", "trailer", "watched"]).or_else(list).or_else(|| chosen("tab")),
            (_, Dir::Up) => find("back"),
            (_, Dir::Down) => find("collection"),
        },

        View::Show => match (from, dir) {
            ("back", Dir::Down) => find("play"),
            ("back", _) => None,
            // Both rings go round.
            ("season" | "ep", Dir::Up | Dir::Down) => {
                let start = first(from)?;
                let n = (start..count).take_while(|i| f.id_at(*i).is_some_and(|id| kind_of(id) == from)).count();
                Some(start + (i - start + if dir == Dir::Up { n - 1 } else { 1 }) % n)
            }
            ("ep", Dir::Left) => chosen("season").or_else(|| find("play")),
            ("ep", _) => None,
            ("season", _) => if dir == Dir::Left { find("play") } else { None },
            (_, Dir::Left) => beside(&["play", "restart"]),
            (_, Dir::Right) => beside(&["restart", "trailer"]).or_else(list).or_else(|| chosen("season")),
            (_, Dir::Up) => find("back"),
            (_, Dir::Down) => None,
        },

        View::Collections => same(),

        View::Collection => match (from, dir) {
            ("item", _) => same().or_else(|| if dir == Dir::Up { chosen("order") } else { None }),
            (_, Dir::Left | Dir::Right) => {
                if from == "back" {
                    if dir == Dir::Right { first("order") } else { None }
                } else {
                    beside(&["order", "hide"]).or_else(|| if dir == Dir::Left { find("back") } else { None })
                }
            }
            (_, Dir::Down) => list(),
            (_, Dir::Up) => None,
        },

        View::Sports => match (from, dir) {
            ("game", Dir::Left) => chosen("league").or_else(|| chosen("tab")),
            ("game", Dir::Right) => {
                let links = if chosen("tab") == find("tab:competitions") { find("link:0") } else { None };
                links.or_else(list).or_else(|| find("link:0"))
            }
            ("game", _) => None,
            ("tab" | "day" | "refresh", Dir::Left | Dir::Right) => beside(&["tab", "day", "refresh"]),
            ("tab" | "day" | "refresh", Dir::Down) => chosen("league").or_else(|| find("game")),
            ("tab" | "day" | "refresh", Dir::Up) => None,
            ("league", Dir::Up) => beside(&["league"]).or_else(|| chosen("tab")),
            ("league", Dir::Down) => beside(&["league"]),
            ("league", Dir::Right) => find("game"),
            ("league", Dir::Left) => None,
            ("link", _) => f.by_rows(dir, |id| kind_of(id) == "link").or_else(|| match dir {
                Dir::Up | Dir::Left => find("game"),
                Dir::Right => list(),
                Dir::Down => None,
            }),
            ("page", Dir::Up) => (0..count).rev().find(|i| is_item(*i)).or_else(|| find("game")),
            ("page", Dir::Left | Dir::Right) => beside(&["page"]).or_else(|| if dir == Dir::Left { find("game") } else { None }),
            ("page", Dir::Down) => None,
            (_, Dir::Left) => find("game"),
            (_, Dir::Right) => None,
            _ => beside(&["first", "second"]).or_else(|| {
                let ends = !laptop.global::<Sports>().get_loading() && orbit_ring::other_page(laptop, dir).is_none();
                if dir == Dir::Down && ends { first("page") } else { None }
            }),
        },

        View::Search if listed => same().or_else(|| match dir {
            Dir::Up => find("only"),
            Dir::Left => find("key:f"),
            _ => None,
        }),
        View::Search => match (from, dir) {
            ("back", Dir::Down) => find("key:a"),
            ("back", Dir::Right) => find("only"),
            ("back", _) => None,
            ("only", Dir::Down) => list(),
            ("only", Dir::Left) => find("key:f"),
            ("only", _) => None,
            _ => f.by_rows(dir, |id| !pages::in_list(view, id) && !matches!(id, "back" | "only")).or_else(|| match dir {
                Dir::Up => find("back"),
                Dir::Right => list().or_else(|| find("only")),
                _ => None,
            }),
        },
        View::Result => if across { beside(&["action", "close"]) } else { None },
    }
}
