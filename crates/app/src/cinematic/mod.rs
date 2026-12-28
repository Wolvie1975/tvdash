//! Cinematic's focus (docs/cinematic/cinematic-build-spec.md): what can have it on each page, where
//! the arrows go and what OK does. The mouse uses the same actions.
//!
//! Most pages have one list (posters, episodes, apps, …) and some buttons. The title card is about the
//! list's selected item, which stays selected while a button has focus. Slint knows buttons by id
//! (`CinematicState.focus-id`) and the list by number (`sel`, `list-focus`).

mod pages;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::collections::HashMap;

use slint::{ComponentHandle, Model};
use tvdash_core::config::DashboardUi;

use crate::dashboards::{Dashboard, Info, LibraryInfo};
use crate::focus::{self, Dir, Rect};
use crate::nav::{FocusSet, Target};
use crate::settings::rows::{self, Row};
use crate::shell_tv::{Page, Tab};
use crate::tv_nav::{self, decode_dir, is_ok};
use crate::{Browse, CinematicState, Display, LaptopWindow, Library, LibraryLanding, ShowPageState, TvUi};

/// Cinematic's pages. The rest (Settings, the pickers) are shared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Cine {
    Home,
    Apps,
    Info,
    Library,
    Movie,
    Show,
    Collections,
    Collection,
    Sports,
}

/// The selected item of a page's list.
#[derive(Default)]
struct Selected {
    /// Which list it was in: another letter or season starts over.
    list: String,
    id: String,
}

#[derive(Default)]
struct Runtime {
    page: Option<Cine>,
    /// The page's targets: its list first, then the buttons.
    focus: FocusSet,
    /// How many of them are the list.
    len: usize,
    sel: usize,
    /// The page was just opened: focus belongs on its first item, also when that loads later.
    fresh: bool,
    selected: HashMap<Cine, Selected>,
    /// A collection opened from this movie starts on it.
    from_movie: Option<String>,
}

thread_local! {
    static RT: RefCell<Runtime> = RefCell::default();
}

const ACCENTS: [&str; 4] = ["amber", "teal", "red", "violet"];
const MOTIONS: [&str; 3] = ["off", "gentle", "lively"];

static INFO: Info = Info {
    ui: DashboardUi::Cinematic,
    built_in: cfg!(feature = "ui-cinematic"),
    tabs: &[Tab::Home, Tab::Library, Tab::Collections, Tab::Sports, Tab::Apps, Tab::Information, Tab::Settings],
    settings_area: Rect { x: 96.0, y: 180.0, w: 1728.0, h: 810.0 },
    search: false,
    page_while_playing: false,
    movie_tab: "cast",
    about_show: false,
    all_sports_days: false,
    library: LibraryInfo {
        shelf: 6,
        rail: false,
        all_episodes: false,
        episode_counts: false,
        browse: true,
    },
};

pub struct Cinematic;

impl Dashboard for Cinematic {
    fn info(&self) -> &'static Info {
        &INFO
    }

    fn wire(&self, laptop: &LaptopWindow) {
        wire(laptop);
    }

    fn library_backdrop(&self) -> bool {
        true
    }

    fn settings_rows(&self, laptop: &LaptopWindow) -> Vec<Row> {
        let disp = laptop.global::<Display>();
        vec![
            Row::nav("x:accent", "Accent", "Amber · Teal · Red · Violet", rows::title_case(&disp.get_cinematic_accent())),
            Row::nav("x:motion", "Backdrop motion", "Slow drift behind the title cards", rows::title_case(&disp.get_backdrop_motion())),
        ]
    }

    fn settings_ok(&self, laptop: &LaptopWindow, id: &str) {
        let disp = laptop.global::<Display>();
        match id {
            "x:accent" => disp.invoke_set_cinematic_accent(rows::next_of(&ACCENTS, &disp.get_cinematic_accent()).into()),
            "x:motion" => disp.invoke_set_backdrop_motion(rows::next_of(&MOTIONS, &disp.get_backdrop_motion()).into()),
            _ => {}
        }
    }

    fn sync(&self, laptop: &LaptopWindow) {
        sync(laptop);
    }

    fn hovered(&self, laptop: &LaptopWindow) {
        sync(laptop);
    }

    fn key(&self, laptop: &LaptopWindow, text: &str) -> Option<bool> {
        let page = current(laptop)?;
        if tv_nav::dock_focused() {
            // ◀ ▶ switch pages: that's `tv_nav`'s.
            if !is_ok(text) && decode_dir(text) != Some(Dir::Down) {
                return None;
            }
            if RT.with_borrow(|rt| rt.focus.focused_id().is_some()) {
                tv_nav::leave_dock(laptop);
            }
            return Some(true);
        }
        if is_ok(text) {
            used();
            if let Some(id) = RT.with_borrow(|rt| rt.focus.focused_id().map(str::to_owned)) {
                activate(laptop, page, &id);
            }
            return Some(true);
        }
        let dir = decode_dir(text)?;
        used();
        let to = RT.with_borrow(|rt| step(laptop, page, rt, dir));
        match to {
            Some(i) => {
                tv_nav::set_focused_tile(laptop, i);
                sync(laptop);
                // ◀ ▶ along the seasons show their episodes right away.
                if matches!(dir, Dir::Left | Dir::Right)
                    && let Some(id) = RT.with_borrow(|rt| rt.focus.focused_id().map(str::to_owned))
                    && id.starts_with("season:")
                {
                    activate(laptop, page, &id);
                }
            }
            None if dir == Dir::Up && !has_back(page) => tv_nav::focus_menu(laptop),
            None => return Some(false),
        }
        Some(true)
    }

    fn open_collection(&self, _laptop: &LaptopWindow, movie: Option<String>) -> Page {
        RT.with_borrow_mut(|rt| (rt.page, rt.from_movie) = (None, movie));
        Page::Collection(crate::bridge::collection_pages::wanted())
    }
}

/// Wire `CinematicState` callbacks (called once from `callbacks::wire`).
fn wire(laptop: &LaptopWindow) {
    let cs = laptop.global::<CinematicState>();
    let w = laptop.as_weak();
    cs.on_hover(move |id| {
        if let Some(l) = w.upgrade() {
            point_at(&l, index_of(&id));
        }
    });
    let w = laptop.as_weak();
    cs.on_hover_item(move |i| {
        if let Some(l) = w.upgrade() {
            point_at(&l, item_at(i));
        }
    });
    let w = laptop.as_weak();
    cs.on_activate(move |id| {
        if let Some(l) = w.upgrade()
            && let Some(page) = current(&l)
        {
            point_at(&l, index_of(&id));
            activate(&l, page, &id);
        }
    });
    let w = laptop.as_weak();
    cs.on_activate_item(move |i| {
        if let Some(l) = w.upgrade()
            && let Some(page) = current(&l)
            && let Some(idx) = item_at(i)
        {
            point_at(&l, Some(idx));
            let id = RT.with_borrow(|rt| rt.focus.id_at(idx).map(str::to_owned));
            if let Some(id) = id {
                activate(&l, page, &id);
            }
        }
    });
}

fn current(laptop: &LaptopWindow) -> Option<Cine> {
    Some(match laptop.global::<TvUi>().get_screen().as_str() {
        "home" => Cine::Home,
        "apps" => Cine::Apps,
        "info" => Cine::Info,
        "library" => Cine::Library,
        "movie" => Cine::Movie,
        "show" => Cine::Show,
        "collections" => Cine::Collections,
        "collection" => Cine::Collection,
        "sports" => Cine::Sports,
        _ => return None,
    })
}

/// It has "‹ Library" at the top instead of the menu.
fn has_back(page: Cine) -> bool {
    matches!(page, Cine::Movie | Cine::Show | Cine::Collection)
}

fn index_of(id: &str) -> Option<usize> {
    RT.with_borrow(|rt| rt.focus.position(id))
}

fn item_at(i: i32) -> Option<usize> {
    usize::try_from(i).ok().filter(|i| RT.with_borrow(|rt| *i < rt.len))
}

/// The page was used. A collection opened from a movie has that one selected now, and doesn't start on
/// it again.
fn used() {
    RT.with_borrow_mut(|rt| {
        rt.fresh = false;
        if rt.page == Some(Cine::Collection)
            && let Some(id) = rt.focus.id_at(rt.sel).filter(|_| rt.sel < rt.len).map(str::to_owned)
            && rt.from_movie.take().is_some()
        {
            rt.selected.entry(Cine::Collection).or_default().id = id;
        }
    });
}

/// The pointer is on target `idx`.
fn point_at(laptop: &LaptopWindow, idx: Option<usize>) {
    let Some(idx) = idx else { return };
    used();
    if tv_nav::dock_focused() || tv_nav::focused_tile() != idx {
        tv_nav::hover_tile(laptop, idx);
    }
}

fn activate(laptop: &LaptopWindow, page: Cine, id: &str) {
    pages::activate(laptop, page, id);
    // Most of them change the page without an event that would do this.
    tv_nav::sync(laptop);
}

/// OK on everything the page on screen has. Returns how many that was.
#[cfg(test)]
pub(crate) fn press_all(laptop: &LaptopWindow) -> usize {
    let page = current(laptop).expect("one of Cinematic's pages");
    let ids: Vec<String> = RT.with_borrow(|rt| rt.focus.ids().map(str::to_owned).collect());
    for id in &ids {
        // What was pressed before can have changed the page.
        if current(laptop) == Some(page) && index_of(id).is_none() {
            continue;
        }
        pages::activate(laptop, page, id);
    }
    ids.len()
}

// ---- Focus ----

fn sync(laptop: &LaptopWindow) {
    let Some(page) = current(laptop) else {
        RT.with_borrow_mut(|rt| rt.page = None);
        return;
    };
    // These pages have no menu that could keep the focus.
    if has_back(page) && tv_nav::dock_focused() {
        tv_nav::leave_dock(laptop);
        return;
    }
    if page == Cine::Sports {
        tv_nav::sports_ensure_loaded(laptop);
    }
    let from = tv_nav::focused_tile();
    let items = pages::items(laptop, page);
    let len = items.len();
    let list = pages::list_name(laptop, page);
    let (to, sel) = RT.with_borrow_mut(|rt| {
        let entered = rt.page != Some(page);
        if entered {
            rt.fresh = from == 0;
        }
        let known = rt.selected.entry(page).or_default();
        if known.list != list || (entered && rt.fresh) {
            *known = Selected { list, id: String::new() };
        }
        let start = pages::start(laptop, page, &items, rt.from_movie.as_deref());
        let mut sel = items.iter().position(|t| t.id == known.id).unwrap_or(start);
        let mut targets = items;
        targets.extend(pages::buttons(laptop, page, sel));
        let to = rt.focus.settle(&targets, from, entered, (rt.fresh && len > 0).then_some(start), start);
        if to < len && to != sel {
            sel = to;
            targets.truncate(len);
            targets.extend(pages::buttons(laptop, page, sel));
        }
        if let Some(item) = targets.get(sel).filter(|_| sel < len) {
            // Until something was chosen, the start can still move (a page that's loading).
            if !rt.fresh {
                rt.selected.entry(page).or_default().id.clone_from(&item.id);
            }
        }
        rt.focus.place(targets, to);
        (rt.page, rt.len, rt.sel) = (Some(page), len, sel);
        (to, sel)
    });
    if to != from {
        tv_nav::set_focused_tile(laptop, to);
    }
    publish(laptop, to, sel, len);
    if page == Cine::Library && len > 0 && !laptop.global::<Library>().get_browse_all() {
        // Its title card and backdrop follow, a moment later. New shelves put them on the first one.
        let ll = laptop.global::<LibraryLanding>();
        let key = ll.get_shelf1().row_data(sel).map(|t| t.rating_key);
        if key.is_some_and(|k| k != ll.get_focus().rating_key) {
            ll.invoke_focus_changed(sel as i32 + 4);
        }
    }
}

fn publish(laptop: &LaptopWindow, to: usize, sel: usize, len: usize) {
    let on = !tv_nav::dock_focused();
    let id = RT.with_borrow(|rt| rt.focus.id_at(to).filter(|_| on && to >= len).map(str::to_owned));
    let cs = laptop.global::<CinematicState>();
    cs.set_sel(sel as i32);
    cs.set_list_focus(on && to < len);
    cs.set_focus_id(id.unwrap_or_default().into());
}

/// Where an arrow goes. `None`: nowhere on the page.
fn step(laptop: &LaptopWindow, page: Cine, rt: &Runtime, dir: Dir) -> Option<usize> {
    let to = arrow(laptop, page, rt, dir)?;
    let kind = |i: usize| rt.focus.id_at(i).and_then(|id| id.split_once(':')).map_or("", |(kind, _)| kind);
    if matches!(dir, Dir::Left | Dir::Right) || kind(to) == kind(rt.focus.index()) {
        return Some(to);
    }
    // ▲ ▼ into a row of choices go to the one that's chosen.
    let chosen = match kind(to) {
        "tab" => pages::tab(laptop, page),
        "letter" => format!("letter:{}", laptop.global::<Browse>().get_letter()),
        "filter" => pages::filter(laptop),
        _ => return Some(to),
    };
    rt.focus.position(&chosen).or(Some(to))
}

fn arrow(laptop: &LaptopWindow, page: Cine, rt: &Runtime, dir: Dir) -> Option<usize> {
    let (f, len) = (&rt.focus, rt.len);
    let i = f.index();
    let id = f.focused_id()?;
    let sel = (len > 0).then_some(rt.sel);
    let find = |id: String| f.position(&id);
    // Pages with a scrolling list on the right, next to the buttons.
    let beside = pages::list_beside(laptop, page);
    if i < len {
        if beside {
            return match dir {
                Dir::Up if i > 0 => Some(i - 1),
                Dir::Up => find(pages::tab(laptop, page)),
                Dir::Down if i + 1 < len => Some(i + 1),
                Dir::Down => find(pages::filter(laptop)),
                Dir::Left => find("play".into()).or_else(|| find(pages::tab(laptop, page))),
                Dir::Right => None,
            };
        }
        if page == Cine::Show && dir == Dir::Up && i == 0 {
            return find(format!("season:{}", laptop.global::<ShowPageState>().get_selected_season())).or_else(|| nearest(f, 0, dir));
        }
        return nearest(f, 0, dir);
    }
    // The seasons and the filters are one row each, wider than the screen.
    for row in ["season:", "filter:"] {
        if id.starts_with(row) {
            let next = match dir {
                Dir::Left => i.checked_sub(1),
                Dir::Right => Some(i + 1),
                Dir::Up if row == "filter:" => return find("play".into()).or(sel).or_else(|| nearest(f, len, dir)),
                Dir::Up => return find("play".into()),
                Dir::Down => return if row == "season:" { sel } else { None },
            };
            return next.filter(|n| f.id_at(*n).is_some_and(|id| id.starts_with(row)));
        }
    }
    if page == Cine::Show && dir == Dir::Down && id != "back" {
        return find(format!("season:{}", laptop.global::<ShowPageState>().get_selected_season())).or(sel);
    }
    if beside {
        // No button to go to first.
        if dir == Dir::Down && id.starts_with("tab:") && find("play".into()).is_none() && sel.is_some() {
            return sel;
        }
        return nearest(f, len, dir).or(sel.filter(|_| dir == Dir::Right));
    }
    // Back into the list on the item it was left on.
    nearest(f, 0, dir).map(|n| if n < len { sel.unwrap_or(n) } else { n })
}

/// The nearest target from number `skip` on. ◀ ▶ stay beside the focused one, never above or below it.
fn nearest(f: &FocusSet, skip: usize, dir: Dir) -> Option<usize> {
    let rects = f.rects();
    let at = *rects.get(f.index())?;
    let beside = |r: &Rect| r.y < at.y + at.h && r.y + r.h > at.y;
    let sideways = matches!(dir, Dir::Left | Dir::Right);
    let (numbers, rects): (Vec<usize>, Vec<Rect>) =
        rects.into_iter().enumerate().skip(skip).filter(|(_, r)| !sideways || beside(r)).unzip();
    let from = numbers.iter().position(|n| *n == f.index())?;
    focus::next(&rects, from, dir).map(|n| numbers[n])
}
