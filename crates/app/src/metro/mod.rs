//! Metro's focus (docs/metro/metro-build-spec.md): where the arrows go and what has the outline. The
//! mouse uses the same actions as the remote. `pages.rs` has what each page can focus and what OK does.
//!
//! The section names at the top are `tv_nav`'s menu. Pages opened from another one have
//! "‹ TVDASH · …" there instead, which is a button.

mod pages;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::collections::HashMap;

use slint::ComponentHandle;
use tvdash_core::config::DashboardUi;

use crate::dashboards::{Dashboard, Info, LibraryInfo};
use crate::focus::{Dir, Rect};
use crate::nav::FocusSet;
use crate::settings::rows::{self, Row};
use crate::shell_tv::{Page, Tab};
use crate::tv_nav::{self, decode_dir, is_back, is_ok};
use crate::{Display, LaptopWindow, Library, MetroState, TvUi, Watch};

/// Metro's pages. Settings and the pickers are shared.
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
    Scoreboard,
    Events,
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
}

thread_local! {
    static RT: RefCell<Runtime> = RefCell::default();
}

const ACCENTS: [&str; 4] = ["blue", "lime", "orange", "pink"];

static INFO: Info = Info {
    ui: DashboardUi::Metro,
    built_in: cfg!(feature = "ui-metro"),
    tabs: &Tab::ORDER,
    settings_area: Rect { x: 80.0, y: 224.0, w: 1760.0, h: 800.0 },
    search: true,
    page_while_playing: false,
    movie_tab: "overview",
    about_show: false,
    all_sports_days: false,
    library: LibraryInfo {
        shelf: 6,
        rail: true,
        all_episodes: false,
        episode_counts: false,
        browse: true,
    },
};

pub struct Metro;

impl Dashboard for Metro {
    fn info(&self) -> &'static Info {
        &INFO
    }

    fn wire(&self, laptop: &LaptopWindow) {
        wire(laptop);
    }

    fn owns(&self, page: &Page) -> bool {
        !matches!(page, Page::DashboardPicker | Page::QuickSwitchPicker | Page::ClockFacePicker | Page::Settings)
    }

    fn settings_rows(&self, laptop: &LaptopWindow) -> Vec<Row> {
        let accent = laptop.global::<Display>().get_metro_accent();
        vec![Row::nav("x:accent", "Accent", "Blue · Lime · Orange · Pink", rows::title_case(&accent))]
    }

    fn settings_ok(&self, laptop: &LaptopWindow, id: &str) {
        let disp = laptop.global::<Display>();
        if id == "x:accent" {
            disp.invoke_set_metro_accent(rows::next_of(&ACCENTS, &disp.get_metro_accent()).into());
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
            // ◀ ▶ switch sections: that's `tv_nav`'s, and so is Back.
            if !is_ok(text) && dir != Some(Dir::Down) {
                return None;
            }
            if RT.with_borrow(|rt| rt.focus.focused_id().is_some()) {
                tv_nav::leave_dock(laptop);
            }
            return Some(true);
        }
        if is_back(text) {
            return back(laptop, view).then_some(true);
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
        match RT.with_borrow(|rt| step(laptop, view, rt, dir)) {
            Some(i) => {
                tv_nav::set_focused_tile(laptop, i);
                sync(laptop);
                // ◀ ▶ along a title's tabs or seasons show what's in them right away.
                if matches!(view, View::Movie | View::Show)
                    && matches!(dir, Dir::Left | Dir::Right)
                    && let Some(id) = focused()
                    && ["tab:", "season:"].iter().any(|k| id.starts_with(k))
                {
                    activate(laptop, view, &id);
                }
                Some(true)
            }
            None if dir == Dir::Up && !has_back(view) => {
                tv_nav::focus_menu(laptop);
                Some(true)
            }
            None => Some(false),
        }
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

/// Wire `MetroState` (called once from `callbacks::wire`).
fn wire(laptop: &LaptopWindow) {
    let ms = laptop.global::<MetroState>();
    let w = laptop.as_weak();
    ms.on_hover(move |id| {
        if let Some(l) = w.upgrade()
            && current(&l).is_some()
        {
            point_at(&l, &id);
        }
    });
    let w = laptop.as_weak();
    ms.on_activate(move |id| {
        let Some(l) = w.upgrade() else { return };
        match current(&l) {
            Some(view) => {
                point_at(&l, &id);
                activate(&l, view, &id);
            }
            None => _ = tv_nav::go_back(&l),
        }
    });
}

fn current(laptop: &LaptopWindow) -> Option<View> {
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
        "sports" if laptop.global::<TvUi>().get_sports_tab() == "scoreboard" => View::Scoreboard,
        "sports" => View::Events,
        "search" if laptop.global::<Watch>().get_detail_open() => View::Result,
        "search" => View::Search,
        _ => return None,
    })
}

/// It has "‹ TVDASH · …" at the top instead of the section names.
fn has_back(view: View) -> bool {
    matches!(view, View::Movie | View::Show | View::Collection | View::Search | View::Result)
}

fn focused() -> Option<String> {
    RT.with_borrow(|rt| rt.focus.focused_id().map(str::to_owned))
}

/// The page was used: focus stays where it's put from here on.
fn used() {
    RT.with_borrow_mut(|rt| (rt.fresh, rt.from_movie, rt.results) = (false, None, false));
}

/// The pointer is on `id`.
fn point_at(laptop: &LaptopWindow, id: &str) {
    let Some(idx) = RT.with_borrow(|rt| rt.focus.position(id)) else { return };
    if tv_nav::dock_focused() || tv_nav::focused_tile() != idx {
        used();
        tv_nav::hover_tile(laptop, idx);
    }
}

fn activate(laptop: &LaptopWindow, view: View, id: &str) {
    if id == "back" {
        if !back(laptop, view) {
            tv_nav::go_back(laptop);
        }
        return;
    }
    pages::activate(laptop, view, id);
    // Most of them change the page without an event that would do this.
    tv_nav::sync(laptop);
}

/// Back inside the page. False: Back leaves it.
fn back(laptop: &LaptopWindow, view: View) -> bool {
    match view {
        View::Result => laptop.global::<Watch>().invoke_close_detail(),
        View::Browse => {
            laptop.global::<Library>().invoke_set_browse_all(false);
            tv_nav::sync(laptop);
        }
        _ => return false,
    }
    true
}

/// OK on everything the page on screen has, except "‹ TVDASH". Returns how many that was.
#[cfg(test)]
pub(crate) fn press_all(laptop: &LaptopWindow) -> usize {
    let view = current(laptop).expect("one of Metro's pages");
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
        laptop.global::<MetroState>().set_focus_id("".into());
        return;
    };
    // These pages have no section names that could keep the focus.
    if has_back(view) && tv_nav::dock_focused() {
        tv_nav::leave_dock(laptop);
        return;
    }
    if matches!(view, View::Scoreboard | View::Events) {
        tv_nav::sports_ensure_loaded(laptop);
    }
    let screen = laptop.global::<TvUi>().get_screen();
    let from = tv_nav::focused_tile();
    let to = RT.with_borrow_mut(|rt| {
        let entered = rt.screen != screen.as_str();
        if entered {
            rt.screen = screen.to_string();
            rt.fresh = from == 0;
            if rt.fresh {
                rt.selected.remove(&view);
            }
        }
        let list = pages::targets(laptop, view);
        let place = |id: &str| list.iter().position(|t| t.id == id);
        let start = place(&pages::start(laptop, view, rt, &list)).unwrap_or(0);
        let selected = pages::item(laptop, view, rt.selected.get(&view)).and_then(|id| place(&id));
        let gone = (rt.focus.focused_id().and_then(pages::instead)).and_then(place).or(selected).unwrap_or(start);
        let to = rt.focus.settle(&list, from, entered, rt.fresh.then_some(start), gone);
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
    let in_list = pages::in_list(view, &id);
    if in_list {
        pages::show_item(laptop, view, &id);
    }
    // The selected item's number in the list.
    let sel = RT.with_borrow(|rt| {
        let selected = pages::item(laptop, view, rt.selected.get(&view))?;
        let ids = (0..).map_while(|i| rt.focus.id_at(i));
        ids.filter(|id| pages::in_list(view, id)).position(|id| id == selected)
    });
    let ms = laptop.global::<MetroState>();
    ms.set_sel(sel.unwrap_or(0) as i32);
    ms.set_in_list(in_list);
    ms.set_focus_id(id.into());
}

/// Where an arrow goes. `None`: nowhere on the page.
fn step(laptop: &LaptopWindow, view: View, rt: &Runtime, dir: Dir) -> Option<usize> {
    let f = &rt.focus;
    let id = f.focused_id()?;
    let from = id.split(':').next().unwrap_or_default();
    let find = |id: &str| f.position(id);
    let listed = pages::in_list(view, id);
    // Among the list's items, or among the buttons.
    let same = f.by_rows(dir, |to| pages::in_list(view, to) == listed);
    // Into the list: on its selected item.
    let list = || {
        let first = || (0..f.rects().len()).find(|i| f.id_at(*i).is_some_and(|id| pages::in_list(view, id)));
        pages::item(laptop, view, rt.selected.get(&view)).and_then(|id| find(&id)).or_else(first)
    };
    // The chosen one in a row of choices.
    let chosen = |row: &str| pages::chosen(laptop, row).and_then(|id| find(&id));
    let (up, down, left, right) = (dir == Dir::Up, dir == Dir::Down, dir == Dir::Left, dir == Dir::Right);
    match view {
        // Tiles of all sizes: whatever is nearest.
        View::Home | View::Info => f.step(dir).and_then(find),

        View::Apps if from == "last" => if left { list() } else { None },
        View::Apps => same.or_else(|| if right { find("last") } else { None }),

        View::Library if listed => same.or_else(|| match dir {
            Dir::Up => chosen("shelf").or_else(|| chosen("tab")),
            Dir::Right => find("play"),
            _ => None,
        }),
        View::Library if matches!(from, "play" | "restart" | "page") => match dir {
            Dir::Up => chosen("shelf").or_else(|| chosen("tab")),
            Dir::Left => same.or_else(list),
            Dir::Right => same,
            Dir::Down => None,
        },
        View::Library if down => list(),
        View::Library => same.filter(|_| !up),

        View::Browse if listed => same.or_else(|| match dir {
            Dir::Up => find("kind:movies"),
            Dir::Left => chosen("letter"),
            _ => None,
        }),
        View::Browse if from == "letter" => match dir {
            Dir::Up => f.by_rows(dir, |id| id.starts_with("letter:")).or_else(|| find("tab:browse")),
            Dir::Right => f.by_rows(dir, |id| id.starts_with("letter:")).or_else(list),
            _ => f.by_rows(dir, |id| id.starts_with("letter:")),
        },
        View::Browse if down && from == "tab" => chosen("letter"),
        View::Browse if down => list().or_else(|| chosen("letter")),
        View::Browse => same.filter(|_| !up),

        View::Movie => match (from, dir) {
            ("back", Dir::Down) => chosen("movie"),
            ("back", _) => None,
            ("tab", Dir::Up) => find("back"),
            ("tab", Dir::Down) => find("play").or_else(list),
            ("tab", _) => same,
            _ if up => f.by_rows(dir, |to| to.split(':').next() == Some(from)).or_else(|| chosen("movie")),
            _ => same,
        },

        View::Show => match (from, dir) {
            ("back", Dir::Down) => chosen("season").or_else(|| find("play")),
            ("back", _) => None,
            ("season", Dir::Up) => find("back"),
            ("season", Dir::Down) => list().or_else(|| find("play")),
            ("season", _) => same,
            (_, Dir::Up) => f.by_rows(dir, |to| listed && pages::in_list(view, to)).or_else(|| chosen("season")).or_else(|| find("back")),
            ("ep", Dir::Left) => find("play"),
            (_, Dir::Right) if !listed => same.filter(|i| find("restart") == Some(*i)).or_else(list),
            _ => same,
        },

        View::Collections if listed => same.or_else(|| if up { find("sort") } else { None }),
        View::Collections => if down { list() } else { None },

        View::Collection if listed => same.or_else(|| match dir {
            Dir::Up => find("back"),
            Dir::Left => find("play").or_else(|| find("order")),
            _ => None,
        }),
        View::Collection if from == "back" => if down { find("play").or_else(|| find("order")) } else { None },
        View::Collection => same.or_else(|| if right { list() } else { None }),

        View::Scoreboard => match (from, dir) {
            // Another column can be shorter.
            ("game", Dir::Left | Dir::Right) => same.or_else(|| f.step(dir).and_then(find).filter(|i| f.id_at(*i).is_some_and(|id| pages::in_list(view, id)))),
            ("game", Dir::Up) => same.or_else(|| chosen("league")).or_else(|| find("tab:scoreboard")),
            ("game", Dir::Down) => same,
            ("league", Dir::Up) => find("tab:scoreboard"),
            ("league", Dir::Down) => list(),
            (_, Dir::Down) => chosen("league").or_else(list),
            (_, Dir::Up) => None,
            _ => same,
        },

        View::Events if listed => {
            // Along one event's links, or to the one above or below.
            same.or_else(|| if up { find("tab:competitions") } else { None })
        }
        View::Events => if down { list() } else { same },

        View::Search if listed => same.or_else(|| match dir {
            Dir::Up => find("back"),
            Dir::Left => find("key:f"),
            _ => None,
        }),
        View::Search if from == "back" => if down { find("key:a") } else { None },
        View::Search => same.or_else(|| if right { list() } else { None }),
        View::Result => same,
    }
}
