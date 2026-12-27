//! The Windows dashboard (docs/windows/windows-build-spec.md): every section is a window. This has the
//! focus: where the arrows go and what has the ring. The mouse uses the same actions as the remote.
//! `pages.rs` has what each page shows and what OK does; `information.rs`, `library.rs`, `title.rs`,
//! `collections.rs` and `sports.rs` have that for Information, for the Library, for the pages of a movie
//! and a show, for Collections and for Sports. `zoom.rs` has all sections as windows, and `saved.rs`
//! their pictures.
//!
//! The nav on top is `tv_nav`'s menu, and `menu.rs` has what's in focus there. A page without anything
//! on it yet leaves the focus there.

mod collections;
mod information;
pub mod intro_frame;
mod library;
mod menu;
mod pages;
mod pictures;
mod saved;
mod sports;
#[cfg(test)]
mod tests;
mod title;
mod zoom;

use std::cell::RefCell;
use std::time::Duration;

use slint::{ComponentHandle, Timer};
use tvdash_core::config::DashboardUi;

use crate::bridge::info::Facts;
use crate::dashboards::{Dashboard, Info, LibraryInfo};
use crate::focus::{Dir, Rect};
use crate::nav::page::{Landing, PageFocus};
use crate::settings::rows::Row;
use crate::shell_tv::{Page, Tab};
use crate::tv_nav::{self, decode_dir, is_back, is_ok};
use crate::{Display, LaptopWindow, TvUi, WindowsState};

/// The pages that are built. Settings and the pickers are shared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum View {
    Home,
    Apps,
    Information,
    Library,
    /// Browse all.
    Letters,
    /// The titles of one letter.
    Letter,
    Movie,
    Show,
    Collections,
    /// The movies of one.
    Collection,
    /// The Scoreboard or Competitions.
    Sports,
    /// One game or event.
    Game,
    /// All sections, over Home.
    Overview,
}

type Runtime = PageFocus<View>;

thread_local! {
    static RT: RefCell<Runtime> = RefCell::default();
}

static INFO: Info = Info {
    ui: DashboardUi::Windows,
    built_in: cfg!(feature = "ui-windows"),
    tabs: &[Tab::Home, Tab::Apps, Tab::Information, Tab::Library, Tab::Collections, Tab::Sports, Tab::Settings],
    settings_area: Rect { x: 160.0, y: 226.0, w: 1600.0, h: 800.0 },
    search: false,
    page_while_playing: true,
    movie_tab: "cast",
    about_show: true,
    all_sports_days: true,
    library: LibraryInfo {
        shelf: 8,
        rail: true,
        all_episodes: true,
        episode_counts: false,
        browse: true,
    },
};

pub struct Windows;

impl Dashboard for Windows {
    fn info(&self) -> &'static Info {
        &INFO
    }

    fn wire(&self, laptop: &LaptopWindow) {
        wire(laptop);
    }

    fn information(&self, laptop: &LaptopWindow, facts: &Facts) {
        information::fill(laptop, facts);
        information_changed(laptop);
    }

    /// It has one look.
    fn settings_rows(&self, _laptop: &LaptopWindow) -> Vec<Row> {
        Vec::new()
    }

    fn sync(&self, laptop: &LaptopWindow) {
        sync(laptop);
    }

    fn hovered(&self, laptop: &LaptopWindow) {
        sync(laptop);
    }

    /// The other lists scroll themselves.
    fn wheel(&self, laptop: &LaptopWindow, delta: f32) -> bool {
        let to = current(laptop).and_then(|view| match view {
            _ if library::has(view) => library::wheel(laptop, view, delta),
            _ if title::has(view) && delta != 0.0 => {
                title::wheel(laptop, view, delta < 0.0, &focused().unwrap_or_default())
            }
            _ if collections::has(view) && delta != 0.0 => {
                collections::wheel(laptop, view, delta < 0.0);
                None
            }
            _ if sports::has(view) && delta != 0.0 => {
                sports::wheel(laptop, view, delta < 0.0);
                None
            }
            _ => None,
        });
        if let Some(id) = to {
            sync_to(laptop, Some(&id));
        }
        true
    }

    fn section_opens(&self, laptop: &LaptopWindow) {
        zoom::close(laptop);
    }

    /// OK twice on a window: not on what the page has under the picture.
    fn page_hidden(&self) -> bool {
        zoom::arriving()
    }

    fn key(&self, laptop: &LaptopWindow, text: &str) -> Option<bool> {
        if on_picker(laptop) {
            return None;
        }
        if tv_nav::dock_focused()
            && let Some(done) = menu::key(laptop, text)
        {
            return Some(done);
        }
        if is_back(text) {
            return back(laptop);
        }
        let dir = decode_dir(text);
        // Settings has its own keys.
        let view = current(laptop)?;
        if dir.is_none() && !is_ok(text) {
            return None;
        }
        RT.with_borrow_mut(Runtime::used);
        let Some(dir) = dir else {
            if let Some(id) = focused() {
                activate(laptop, view, &id);
            }
            return Some(true);
        };
        match step(laptop, view, dir) {
            Some(id) => {
                sync_to(laptop, Some(&id));
                Some(true)
            }
            None if dir == Dir::Up => {
                tv_nav::focus_menu(laptop);
                Some(true)
            }
            None => Some(false),
        }
    }

    fn open_collection(&self, _laptop: &LaptopWindow, movie: Option<String>) -> Page {
        collections::opened(movie);
        RT.with_borrow_mut(Runtime::leave);
        Page::Collection(crate::bridge::float_collections::wanted())
    }

    fn on_minute(&self, laptop: &LaptopWindow) {
        sports::on_minute(laptop);
    }
}

/// Wire `WindowsState` (called once from `callbacks::wire`).
fn wire(laptop: &LaptopWindow) {
    let ws = laptop.global::<WindowsState>();
    let w = laptop.as_weak();
    ws.on_hover(move |id| {
        if let Some(l) = w.upgrade() {
            point_at(&l, &id);
        }
    });
    let w = laptop.as_weak();
    ws.on_activate(move |id| {
        if let Some(l) = w.upgrade()
            && let Some(view) = current(&l)
        {
            point_at(&l, &id);
            activate(&l, view, &id);
        }
    });
    let w = laptop.as_weak();
    ws.on_nav_hover(move |item| {
        if let Some(l) = w.upgrade() {
            menu::point_at(&l, item);
        }
    });
    let w = laptop.as_weak();
    ws.on_nav_open(move |item| {
        if let Some(l) = w.upgrade() {
            menu::choose(&l, item);
        }
    });
}

fn current(laptop: &LaptopWindow) -> Option<View> {
    Some(match laptop.global::<TvUi>().get_screen().as_str() {
        "home" if zoom::is_open() => View::Overview,
        "home" => View::Home,
        "apps" => View::Apps,
        "info" => View::Information,
        "library" => library::view(laptop),
        "movie" => View::Movie,
        "show" => View::Show,
        "collections" => View::Collections,
        "collection" => View::Collection,
        "sports" => sports::view(),
        _ => return None,
    })
}

/// A shared picker, without the nav.
fn on_picker(laptop: &LaptopWindow) -> bool {
    matches!(laptop.global::<TvUi>().get_screen().as_str(), "dashboard_picker" | "quick_switch_picker" | "clock_face_picker")
}

/// Not Settings or a picker, which are shared and have targets.
fn on_own_page(laptop: &LaptopWindow) -> bool {
    !on_picker(laptop) && laptop.global::<TvUi>().get_screen() != "settings"
}

/// Back (§4.6). `None`: to the page below, which is `tv_nav`'s.
fn back(laptop: &LaptopWindow) -> Option<bool> {
    let button = match current(laptop) {
        Some(View::Letters) => "library",
        Some(View::Letter | View::Game) => "back",
        Some(View::Overview) => {
            zoom::into(laptop, Tab::Home);
            return Some(true);
        }
        _ if !tv_nav::page_below().is_empty() => return None,
        _ => {
            zoom::out(laptop);
            return Some(true);
        }
    };
    tv_nav::with_shell(|s| s.bar_focused = false);
    if let Some(view) = current(laptop) {
        activate(laptop, view, button);
    }
    Some(true)
}

fn focused() -> Option<String> {
    RT.with_borrow(|rt| rt.focus.focused_id().map(str::to_owned))
}

/// The pointer is on `id`.
fn point_at(laptop: &LaptopWindow, id: &str) {
    if current(laptop).is_some()
        && let Some(idx) = RT.with_borrow(|rt| rt.pointed(id))
    {
        RT.with_borrow_mut(Runtime::used);
        tv_nav::hover_tile(laptop, idx);
    }
}

fn activate(laptop: &LaptopWindow, view: View, id: &str) {
    if let Some(id) = pages::activate(laptop, view, id) {
        sync_to(laptop, Some(&id));
    }
    // Most of them change the page without an event that would do this.
    tv_nav::sync(laptop);
}

/// OK on everything the page on screen has. Returns how many that was.
#[cfg(test)]
pub(crate) fn press_all(laptop: &LaptopWindow) -> usize {
    let Some(view) = current(laptop) else { return 0 };
    let ids: Vec<String> = RT.with_borrow(|rt| rt.focus.ids().map(str::to_owned).collect());
    for id in &ids {
        pages::activate(laptop, view, id);
    }
    ids.len()
}

// ---- Focus ----

fn sync(laptop: &LaptopWindow) {
    sync_to(laptop, None);
}

/// Bring the page up to date, with focus on `want` if it has that.
fn sync_to(laptop: &LaptopWindow, want: Option<&str>) {
    let screen = laptop.global::<TvUi>().get_screen();
    // A page opened over it, like a movie by voice.
    if zoom::is_open() && screen != "home" {
        zoom::close(laptop);
    }
    // Not on a title's page: Back leads to where it was opened.
    if matches!(screen.as_str(), "home" | "apps" | "info" | "collections" | "sports" | "settings") {
        library::leave(laptop);
    }
    if screen != "sports" {
        sports::leave();
    }
    let Some(view) = current(laptop) else {
        RT.with_borrow_mut(Runtime::leave);
        laptop.global::<WindowsState>().set_focus_id("".into());
        if on_own_page(laptop) && !tv_nav::dock_focused() {
            tv_nav::focus_dock(laptop);
        }
        menu::sync(laptop);
        saved::touch(laptop, "");
        return;
    };
    // From one collection to another is another page.
    let screen = format!("{screen}:{view:?}:{}", tv_nav::collection_key());
    if collections::has(view) && RT.with_borrow(|rt| !rt.is_on(&screen)) {
        collections::entered(laptop, view);
    }
    if sports::has(view) {
        sports::entered(laptop);
    }
    pages::fill(laptop, view);
    let start = pages::start(laptop, view);
    let from = tv_nav::focused_tile();
    let to = RT.with_borrow_mut(|rt| {
        let entered = rt.enter(&screen, view, from);
        let list = pages::targets(laptop, view);
        let gone = [rt.focus.focused_id().and_then(pages::instead), None];
        if want.is_some() {
            rt.used();
        }
        rt.land(view, list, Landing { from, entered, start: &start, want, gone }, |id| pages::in_list(view, id))
    });
    if to != from {
        tv_nav::set_focused_tile(laptop, to);
    }
    if view == View::Apps {
        let app = RT.with_borrow(|rt| rt.selected.get(&view).cloned());
        pages::show_app(laptop, app.as_deref());
    }
    if library::has(view) {
        library::show(laptop, view, focused().as_deref());
    }
    if title::has(view)
        && let Some(id) = focused()
    {
        title::show(&id);
    }
    if collections::has(view) {
        collections::show(laptop, view, focused().as_deref());
    }
    if sports::has(view) {
        sports::show(laptop, view, focused().as_deref());
    }
    // The collections or the weather aren't there yet: nothing else on that page can have focus.
    if matches!(view, View::Collections | View::Information) && focused().is_none() && !tv_nav::dock_focused() {
        tv_nav::focus_dock(laptop);
    }
    menu::sync(laptop);
    let id = focused().filter(|_| !tv_nav::dock_focused()).unwrap_or_default();
    saved::touch(laptop, &id);
    laptop.global::<WindowsState>().set_focus_id(id.into());
}

/// Information has other things to focus than before: an hour is over, or an advisory came. Called while
/// the app state is busy, so focus moves right after.
fn information_changed(laptop: &LaptopWindow) {
    if laptop.global::<Display>().get_dashboard_ui() != DashboardUi::Windows.as_str() || current(laptop) != Some(View::Information) {
        return;
    }
    let now = pages::targets(laptop, View::Information);
    if RT.with_borrow(|rt| rt.focus.same_ids(&now)) {
        return;
    }
    let weak = laptop.as_weak();
    Timer::single_shot(Duration::ZERO, move || {
        if let Some(l) = weak.upgrade() {
            tv_nav::sync(&l);
        }
    });
}

/// Where an arrow goes. `None`: nowhere on the page.
fn step(laptop: &LaptopWindow, view: View, dir: Dir) -> Option<String> {
    if library::has(view) {
        // It can load another shelf, so nothing is borrowed.
        let near = RT.with_borrow(|rt| {
            let i = rt.focus.by_rows(dir, |id| id.starts_with("letter:"))?;
            rt.focus.id_at(i).map(str::to_owned)
        });
        return library::step(laptop, view, &focused()?, dir, near);
    }
    if title::has(view) {
        return title::step(laptop, view, &focused()?, dir);
    }
    if collections::has(view) {
        return collections::step(view, &focused()?, dir);
    }
    if sports::has(view) {
        return sports::step(view, &focused()?, dir);
    }
    RT.with_borrow(|rt| step_by_place(view, rt, dir).and_then(|i| rt.focus.id_at(i)).map(str::to_owned))
}

fn step_by_place(view: View, rt: &Runtime, dir: Dir) -> Option<usize> {
    let f = &rt.focus;
    let id = f.focused_id()?;
    match view {
        View::Home | View::Overview => f.by_rows(dir, |_| true),
        View::Apps if id == "add" => match dir {
            Dir::Down => rt.into_list(rt.selected.get(&view).map(String::as_str), |id| pages::in_list(view, id)),
            _ => None,
        },
        View::Apps => f.by_rows(dir, |id| id != "add").or_else(|| if dir == Dir::Up { f.position("add") } else { None }),
        View::Information => {
            let next = |i: Option<usize>| i.filter(|i| f.id_at(*i).is_some_and(|id| pages::in_list(view, id)));
            match (id, dir) {
                ("check", Dir::Left) => f.position("advisory"),
                ("advisory", Dir::Right) => f.position("check"),
                ("check" | "advisory", Dir::Down) => {
                    rt.into_list(rt.selected.get(&view).map(String::as_str), |id| pages::in_list(view, id))
                }
                ("check" | "advisory", _) => None,
                (_, Dir::Left) => next(f.index().checked_sub(1)),
                (_, Dir::Right) => next(Some(f.index() + 1)),
                // To the one that's on the same side, if both are there.
                (_, Dir::Up) => {
                    let hours = f.ids().filter(|id| pages::in_list(view, id)).count();
                    let right = f.ids().count() - f.index() <= hours / 2;
                    let [near, far] = if right { ["check", "advisory"] } else { ["advisory", "check"] };
                    f.position(near).or_else(|| f.position(far))
                }
                _ => None,
            }
        }
        // The others go by name.
        _ => None,
    }
}
