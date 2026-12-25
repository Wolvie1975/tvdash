//! PS5's focus (docs/tvdash-ps5-a-build.md, docs/new concepts/tvdash-ps5-movie-show-build.md): what
//! can have it on each page, where the arrows go and what OK does. The mouse uses the same actions.
//!
//! Slint knows what has focus by its id (`Ps5State.focus-id`). What was last focused in a list stays
//! selected while a button has focus: Home and Library show it on their title card.

pub mod intro_frame;
mod menu;
mod pages;
pub mod seasons;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::collections::HashMap;

use slint::{ComponentHandle, Model};
use tvdash_core::config::DashboardUi;

use crate::dashboards::{Dashboard, Info, LibraryInfo};
use crate::focus::{Dir, Rect};
use crate::nav::{FocusSet, Target};
use crate::shell_tv::{Page, Tab};
use crate::tv_nav::{self, decode_dir, is_back, is_ok};
use crate::{LaptopWindow, Library, LibraryLanding, Ps5State, ShowPageState, TvUi, Watch};

/// PS5's pages. Some `tv_nav` pages are two here. The rest (Settings, the pickers) are shared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum View {
    Home,
    Apps,
    Info,
    Library,
    Browse,
    Movie,
    /// A show and its seasons.
    Show,
    Episodes,
    Collections,
    Collection,
    Scoreboard,
    Events,
    Search,
}

/// A list open over the page: only that can have focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Over {
    /// The leagues or schedules on Sports.
    Filter,
    /// All seasons of a show.
    Seasons,
    /// A title found by Search.
    Detail,
}

#[derive(Default)]
struct Runtime {
    /// The `tv_nav` page on screen.
    screen: String,
    focus: FocusSet,
    /// The page was just opened: focus belongs on its start, also when that loads later.
    fresh: bool,
    /// Focus goes here as soon as it's there.
    want: Option<String>,
    /// The list item that last had focus.
    selected: HashMap<View, String>,
    over: Option<Over>,
    /// A collection opened from this movie starts on it.
    from_movie: Option<String>,
    /// Search was opened for its results.
    results: bool,
}

thread_local! {
    static RT: RefCell<Runtime> = RefCell::default();
}

static INFO: Info = Info {
    ui: DashboardUi::Ps5,
    built_in: cfg!(feature = "ui-ps5"),
    tabs: &Tab::ORDER,
    settings_area: Rect { x: 96.0, y: 150.0, w: 1728.0, h: 860.0 },
    search: true,
    page_while_playing: false,
    movie_tab: "cast",
    about_show: false,
    all_sports_days: false,
    library: LibraryInfo {
        shelf: 6,
        rail: false,
        all_episodes: false,
        episode_counts: false,
        browse: false,
    },
};

pub struct Ps5;

impl Dashboard for Ps5 {
    fn info(&self) -> &'static Info {
        &INFO
    }

    fn wire(&self, laptop: &LaptopWindow) {
        wire(laptop);
    }

    fn owns(&self, page: &Page) -> bool {
        !matches!(page, Page::DashboardPicker | Page::QuickSwitchPicker | Page::ClockFacePicker | Page::Settings)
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
        if tv_nav::dock_focused() {
            menu::key(laptop, text);
            return Some(true);
        }
        let view = current(laptop)?;
        if is_back(text) {
            return back(laptop, view).then_some(true);
        }
        let dir = decode_dir(text);
        if dir.is_none() && !is_ok(text) {
            return None;
        }
        used();
        let focused = RT.with_borrow(|rt| rt.focus.focused_id().map(str::to_owned));
        let Some(dir) = dir else {
            if let Some(id) = focused {
                activate(laptop, view, &id);
            }
            return Some(true);
        };
        match RT.with_borrow(|rt| step(laptop, view, rt, dir)) {
            Some(i) => {
                focus(laptop, i);
                // ◀ ▶ along the tabs and seasons show what's in them right away.
                let id = RT.with_borrow(|rt| rt.focus.focused_id().unwrap_or_default().to_owned());
                let now = match view {
                    View::Movie => id.starts_with("tab:"),
                    View::Episodes => id.starts_with("season:"),
                    _ => false,
                };
                if now && matches!(dir, Dir::Left | Dir::Right) {
                    activate(laptop, view, &id);
                }
                Some(true)
            }
            None if dir == Dir::Up && over(laptop).is_none() => Some(self.open_menu(laptop)),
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

    fn open_menu(&self, laptop: &LaptopWindow) -> bool {
        menu::open(laptop);
        true
    }
}

/// Wire `Ps5State` and the menu (called once from `callbacks::wire`).
fn wire(laptop: &LaptopWindow) {
    menu::wire(laptop);
    let ps = laptop.global::<Ps5State>();
    let w = laptop.as_weak();
    ps.on_hover(move |id| {
        if let Some(l) = w.upgrade()
            && current(&l).is_some()
        {
            point_at(&l, &id);
        }
    });
    let w = laptop.as_weak();
    ps.on_activate(move |id| {
        if let Some(l) = w.upgrade()
            && let Some(view) = current(&l)
        {
            point_at(&l, &id);
            if id == "back" {
                if !back(&l, view) {
                    tv_nav::go_back(&l);
                }
            } else {
                activate(&l, view, &id);
            }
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
        "show" if laptop.global::<ShowPageState>().get_scrolled() => View::Episodes,
        "show" => View::Show,
        "collections" => View::Collections,
        "collection" => View::Collection,
        "sports" if laptop.global::<TvUi>().get_sports_tab() == "scoreboard" => View::Scoreboard,
        "sports" => View::Events,
        "search" => View::Search,
        _ => return None,
    })
}

fn over(laptop: &LaptopWindow) -> Option<Over> {
    if laptop.global::<TvUi>().get_screen() == "search" {
        return laptop.global::<Watch>().get_detail_open().then_some(Over::Detail);
    }
    RT.with_borrow(|rt| rt.over)
}

/// The page was used: focus stays where it's put from here on.
fn used() {
    RT.with_borrow_mut(|rt| (rt.fresh, rt.want, rt.from_movie, rt.results) = (false, None, None, false));
}

fn focus(laptop: &LaptopWindow, idx: usize) {
    tv_nav::set_focused_tile(laptop, idx);
    sync(laptop);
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
    pages::activate(laptop, view, id);
    // Most of them change the page without an event that would do this.
    tv_nav::sync(laptop);
}

/// Back inside the page. False: Back leaves it.
fn back(laptop: &LaptopWindow, view: View) -> bool {
    if let Some(open) = over(laptop) {
        close(laptop, open);
        tv_nav::sync(laptop);
        return true;
    }
    match view {
        View::Episodes => {
            let from = pages::opened_from(laptop);
            laptop.global::<ShowPageState>().set_scrolled(false);
            RT.with_borrow_mut(|rt| rt.want = Some(from));
        }
        View::Home if RT.with_borrow(|rt| rt.focus.index() > 0) => {
            RT.with_borrow_mut(|rt| rt.want = Some("tile:now".into()));
        }
        _ => return false,
    }
    tv_nav::sync(laptop);
    true
}

/// The page shows something else now: focus goes to its start.
fn start_over() {
    RT.with_borrow_mut(|rt| (rt.fresh, rt.want, rt.over) = (true, None, None));
}

fn open_list(list: Over) {
    RT.with_borrow_mut(|rt| rt.over = Some(list));
}

/// The list item that last had focus.
fn selected(view: View) -> String {
    RT.with_borrow(|rt| rt.selected.get(&view).cloned().unwrap_or_default())
}

/// Close what's open over the page: focus goes back to what opened it.
fn close(laptop: &LaptopWindow, open: Over) {
    let from = match open {
        Over::Filter => Some("filter".to_owned()),
        Over::Seasons => Some("all-seasons".to_owned()),
        Over::Detail => {
            laptop.global::<Watch>().set_detail_open(false);
            Some(selected(View::Search))
        }
    };
    RT.with_borrow_mut(|rt| (rt.over, rt.want) = (None, from));
}

/// OK on everything the page on screen has. Returns how many that was.
#[cfg(test)]
pub(crate) fn press_all(laptop: &LaptopWindow) -> usize {
    let view = current(laptop).expect("one of PS5's pages");
    let ids: Vec<String> =
        RT.with_borrow(|rt| (0..rt.focus.rects().len()).filter_map(|i| rt.focus.id_at(i).map(str::to_owned)).collect());
    for id in &ids {
        pages::activate(laptop, view, id);
    }
    ids.len()
}

// ---- Focus ----

fn sync(laptop: &LaptopWindow) {
    let screen = laptop.global::<TvUi>().get_screen();
    let from = tv_nav::focused_tile();
    // A show opens on its seasons.
    if screen == "show" && from == 0 && RT.with_borrow(|rt| rt.screen != "show") {
        laptop.global::<ShowPageState>().set_scrolled(false);
    }
    let Some(view) = current(laptop) else {
        RT.with_borrow_mut(|rt| rt.screen.clear());
        return;
    };
    if matches!(view, View::Scoreboard | View::Events) {
        tv_nav::sports_ensure_loaded(laptop);
    }
    let entered = RT.with_borrow_mut(|rt| {
        let entered = rt.screen != screen.as_str();
        if entered {
            rt.screen = screen.to_string();
            (rt.fresh, rt.want, rt.over) = (from == 0, None, None);
            if rt.fresh {
                rt.selected.remove(&view);
            }
        }
        entered
    });
    let open = over(laptop);
    // Episodes that load start on the next one to watch: the title card is about it.
    if view == View::Episodes {
        pages::pick_episode(laptop, RT.with_borrow(|rt| rt.fresh));
    }
    let targets = |rt: &Runtime| pages::targets(laptop, view, open, rt.selected.get(&view).map(String::as_str));
    let to = RT.with_borrow_mut(|rt| {
        let list = targets(rt);
        let place = |list: &[Target], id: &str| list.iter().position(|t| t.id == id);
        let start = place(&list, &pages::start(laptop, view, open, rt, &list)).unwrap_or(0);
        let wanted = rt.want.as_deref().and_then(|id| place(&list, id));
        if wanted.is_some() {
            rt.want = None;
            rt.fresh = false;
        }
        let gone = (rt.focus.focused_id().and_then(pages::instead)).and_then(|id| place(&list, id));
        let selected = || rt.selected.get(&view).and_then(|id| place(&list, id));
        let gone = gone.or_else(selected).unwrap_or(start);
        let mut to = match wanted {
            Some(i) => i,
            None => rt.focus.settle(&list, from, entered, rt.fresh.then_some(start), gone),
        };
        let mut list = list;
        if let Some(id) = list.get(to).map(|t| t.id.clone()).filter(|id| pages::selects(view, id)) {
            let old = rt.selected.insert(view, id.clone());
            if old.as_ref() != Some(&id) {
                // The buttons are about the selected item.
                list = targets(rt);
                to = place(&list, &id).unwrap_or(to);
            }
        }
        rt.focus.place(list, to);
        to
    });
    if to != from {
        tv_nav::set_focused_tile(laptop, to);
    }
    publish(laptop, view, open);
}

fn publish(laptop: &LaptopWindow, view: View, open: Option<Over>) {
    let on = !tv_nav::dock_focused();
    let (id, selected) = RT.with_borrow(|rt| {
        (rt.focus.focused_id().filter(|_| on).unwrap_or_default().to_owned(), rt.selected.get(&view).cloned().unwrap_or_default())
    });
    let ps = laptop.global::<Ps5State>();
    ps.set_open_list(match open {
        Some(Over::Filter) => "filter".into(),
        Some(Over::Seasons) => "seasons".into(),
        Some(Over::Detail) | None => "".into(),
    });
    match view {
        View::Home => ps.set_slot(pages::slot(laptop, &selected) as i32),
        View::Episodes => {
            let sp = laptop.global::<ShowPageState>();
            if let Some(key) = id.strip_prefix("ep:")
                && sp.get_focused_episode().rating_key != key
                && let Some(ep) = sp.get_episodes().iter().find(|e| e.rating_key == key)
            {
                sp.set_focused_episode(ep);
            }
        }
        View::Library => {
            // The title card and backdrop follow, a moment later.
            let ll = laptop.global::<LibraryLanding>();
            if let Some((n, key)) = pages::shelf_place(laptop, &selected)
                && key != ll.get_focus().rating_key
            {
                ll.invoke_focus_changed(n as i32 + 4);
            }
        }
        _ => {}
    }
    if !id.is_empty() {
        ps.set_above(!pages::selects(view, &id) && !["cast:", "extra:"].iter().any(|k| id.starts_with(k)));
    }
    ps.set_focus_id(id.into());
}

/// Where an arrow goes. `None`: nowhere on the page.
fn step(laptop: &LaptopWindow, view: View, rt: &Runtime, dir: Dir) -> Option<usize> {
    let f = &rt.focus;
    let id = f.focused_id()?;
    let kind = |id: &str| id.split(':').next().unwrap_or_default().to_owned();
    let from = kind(id);
    let any = |_: &str| true;
    let find = |id: &str| f.position(id);
    let selected = || rt.selected.get(&view).and_then(|id| find(id));
    let near = f.by_rows(dir, any);
    // ▲ ▼ into a row of choices go to the one that's chosen.
    let chosen = |to: Option<usize>| {
        let to = to?;
        let row = kind(f.id_at(to)?);
        if row == from || matches!(dir, Dir::Left | Dir::Right) {
            return Some(to);
        }
        pages::chosen(laptop, view, &row).and_then(|id| find(&id)).or(Some(to))
    };
    if rt.over.is_some() || over(laptop).is_some() {
        return near;
    }
    let (up, down) = (dir == Dir::Up, dir == Dir::Down);
    match (view, from.as_str()) {
        (View::Home, "tile") if down => find("play").or(near),
        (View::Home, "tile") => near,
        // Another tile would change the title card.
        (View::Home, "play" | "restart" | "info") if up => selected().or(near),

        (View::Apps, "app") if dir == Dir::Right => near.or_else(|| find("last")),
        (View::Apps, "last") => (dir == Dir::Left).then(selected).flatten(),

        (View::Library, "tab") if down => find("play").or(near),
        (View::Library, "play" | "page") if down => selected().or(near),
        (View::Library, "s1" | "s2" | "s3") if up => match near.and_then(|i| f.id_at(i)).map(kind).as_deref() {
            Some("s1" | "s2" | "s3") => near,
            _ => find("play").or_else(|| chosen(near)),
        },
        (View::Browse, "letter") if down => selected().or(near),

        (View::Movie, "collection") if up => find("play"),
        (View::Movie | View::Show, "tab") if up => find("collection").or_else(|| find("play")),
        (View::Episodes, "season" | "all-seasons") if down => pages::episode(laptop).and_then(|id| find(&id)).or(near),
        (View::Episodes, "season" | "all-seasons") if up => find("play").or(near),

        (View::Collection, "play" | "restart") => match dir {
            Dir::Up => None,
            Dir::Right => near.filter(|i| f.id_at(*i) == Some("restart")).or_else(selected).or_else(|| f.by_rows(dir, |id| id.starts_with("item:"))),
            _ => f.by_rows(dir, |id| !id.starts_with("item:")),
        },
        (View::Collection, "order" | "hide") => match dir {
            Dir::Up => None,
            Dir::Down => selected().or(near),
            Dir::Left => near.or_else(|| find("play")).or_else(|| find("restart")),
            Dir::Right => near,
        },
        (View::Collection, "item") => match dir {
            Dir::Left => f.by_rows(dir, |id| id.starts_with("item:")).or_else(|| find("play")).or_else(|| find("restart")),
            Dir::Up => chosen(f.by_rows(dir, |id| !matches!(id, "play" | "restart"))),
            _ => near,
        },

        (View::Search, "lib" | "inc" | "extra") => {
            let found = |id: &str| ["lib:", "inc:", "extra:"].iter().any(|k| id.starts_with(k));
            f.by_rows(dir, found).or_else(|| (dir == Dir::Left).then(|| near.or_else(|| find("key:5"))).flatten())
        }
        // Along the keys, then to the results.
        (View::Search, _) => {
            let typing = |id: &str| id.starts_with("key:") || !id.contains(':');
            f.by_rows(dir, typing).or_else(|| if dir == Dir::Right { selected().or(near).or_else(|| pages::first_result(f)) } else { None })
        }
        _ => chosen(near),
    }
}
