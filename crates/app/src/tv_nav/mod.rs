//! Focus navigation for the TV-only v2 Tile Hub (arrows + OK + Back + mouse).

mod keys;
mod pickers;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model};
use tvdash_core::config::Layout;

use crate::shell_tv::{Page, ShellState, Tab};
use crate::{
    dashboards, CollectionPageState, Dash, LaptopWindow, Nav, Scoreboard, ShowPageState, Sports, SportsSettings, TvUi,
};

pub use keys::*;
pub use pickers::*;

/// Ambient idle starts after this long without a key on Home.
pub const AMBIENT_AFTER: Duration = Duration::from_secs(5 * 60);

struct NavRuntime {
    shell: ShellState,
    last_key: Instant,
}

thread_local! {
    static STATE: RefCell<NavRuntime> = RefCell::new(NavRuntime {
        shell: ShellState::default(),
        last_key: Instant::now(),
    });
}

fn page_name(page: &Page) -> &'static str {
    match page {
        Page::Home => "home",
        Page::Apps => "apps",
        Page::Information => "info",
        Page::Library => "library",
        Page::Show(_) => "show",
        Page::Movie => "movie",
        Page::Collection(_) => "collection",
        Page::Collections => "collections",
        Page::Sports => "sports",
        Page::Search => "search",
        Page::Settings => "settings",
        Page::DashboardPicker => "dashboard_picker",
        Page::QuickSwitchPicker => "quick_switch_picker",
        Page::ClockFacePicker => "clock_face_picker",
    }
}

fn hint_for(page: &Page) -> &'static str {
    match page {
        Page::Home => "OK Select · Back Home · F12 Return from service",
        Page::Apps => "OK Launch app · Back Home",
        Page::Information => "Back Home",
        Page::Collections => "OK Open collection · Back Home",
        Page::Movie => "OK Play · ↓ Cast & crew · Back",
        Page::DashboardPicker => "OK Switch · ‹ › ▲ ▼ Pick · Back Cancel",
        Page::QuickSwitchPicker => "OK Add/remove · Back Done",
        Page::ClockFacePicker => "OK Use this · ‹ › Pick · Back Cancel",
        _ => "OK Select · Back Return",
    }
}

/// Set the starting layout and wire TV shell callbacks.
pub fn init(laptop: &LaptopWindow, layout: Layout) {
    set_layout(laptop, layout);

    let weak = laptop.as_weak();
    laptop.global::<TvUi>().on_key(move |text| weak.upgrade().is_some_and(|l| key(&l, &text)));

    let weak = laptop.as_weak();
    laptop.global::<TvUi>().on_player_home(move || {
        if let Some(l) = weak.upgrade() {
            keys::player_home(&l);
        }
    });

    let weak = laptop.as_weak();
    laptop.global::<TvUi>().on_tile_activated(move |idx| {
        if let Some(l) = weak.upgrade() {
            activate_tile(&l, idx.max(0) as usize);
        }
    });

    let weak = laptop.as_weak();
    laptop.global::<TvUi>().on_tile_hovered(move |idx| {
        if let Some(l) = weak.upgrade() {
            hover_tile(&l, idx.max(0) as usize);
        }
    });

    let weak = laptop.as_weak();
    laptop.global::<TvUi>().on_tab_clicked(move |idx| {
        if let Some(l) = weak.upgrade() {
            if let Some(tab) = Tab::from_index(idx.max(0) as usize)
                && STATE.with_borrow(|s| s.shell.tab_shown(tab))
            {
                dashboards::current(&l).section_opens(&l);
                STATE.with_borrow_mut(|s| {
                    s.shell.bar_focused = false;
                    s.shell.switch_tab(tab);
                    s.last_key = Instant::now();
                });
                sync(&l);
            }
        }
    });

    let weak = laptop.as_weak();
    laptop.global::<TvUi>().on_back_clicked(move || {
        if let Some(l) = weak.upgrade() {
            go_back(&l);
        }
    });

    let weak = laptop.as_weak();
    laptop.global::<TvUi>().on_scroll_panorama(move |delta| {
        if let Some(l) = weak.upgrade() {
            scroll_panorama(&l, delta);
        }
    });

    sync(laptop);
}

pub fn current(laptop: &LaptopWindow) -> Layout {
    match laptop.global::<Nav>().get_layout().as_str() {
        "tv" => Layout::Tv,
        _ => Layout::Dual,
    }
}

pub fn set_layout(laptop: &LaptopWindow, layout: Layout) {
    crate::video::set_dual(layout == Layout::Dual);
    if layout == Layout::Dual {
        crate::bridge::trigger_idle_suggestions();
    }
    let nav = laptop.global::<Nav>();
    nav.set_layout(layout.as_str().into());
    let tv = laptop.global::<TvUi>();
    tv.set_focus_ticket(tv.get_focus_ticket() + 1);
    sync(laptop);
}

pub(crate) fn switch_tab(laptop: &LaptopWindow, tab: Tab) {
    dashboards::current(laptop).section_opens(laptop);
    let tv = laptop.global::<TvUi>();
    tv.set_ambient(false);
    tv.set_video_full(false);
    STATE.with_borrow_mut(|s| {
        s.shell.bar_focused = false;
        s.shell.switch_tab(tab);
        s.shell.focused_tile = 0;
        s.last_key = Instant::now();
    });
    sync(laptop);
    tv.set_focus_ticket(tv.get_focus_ticket() + 1);
}

pub fn go_home(laptop: &LaptopWindow) {
    dashboards::current(laptop).section_opens(laptop);
    let tv = laptop.global::<TvUi>();
    tv.set_ambient(false);
    tv.set_video_full(false);
    STATE.with_borrow_mut(|s| {
        s.shell.bar_focused = false;
        s.shell.switch_tab(Tab::Home);
        s.shell.focused_tile = 0;
        s.last_key = Instant::now();
    });
    sync(laptop);
    tv.set_focus_ticket(tv.get_focus_ticket() + 1);
}

pub fn go_apps(laptop: &LaptopWindow) {
    dashboards::current(laptop).section_opens(laptop);
    let tv = laptop.global::<TvUi>();
    tv.set_ambient(false);
    tv.set_video_full(false);
    STATE.with_borrow_mut(|s| {
        s.shell.bar_focused = false;
        s.shell.switch_tab(Tab::Apps);
        s.shell.focused_tile = 0;
        s.last_key = Instant::now();
    });
    sync(laptop);
    tv.set_focus_ticket(tv.get_focus_ticket() + 1);
}

pub fn go_search(laptop: &LaptopWindow) {
    dashboards::current(laptop).section_opens(laptop);
    let tv = laptop.global::<TvUi>();
    tv.set_ambient(false);
    tv.set_video_full(false);
    STATE.with_borrow_mut(|s| {
        s.shell.bar_focused = false;
        s.shell.push(Page::Search);
        s.last_key = Instant::now();
    });
    sync(laptop);
    tv.set_focus_ticket(tv.get_focus_ticket() + 1);
}

/// Settings › Sports: show or hide the Sports tab. Leaves Sports for Home if it's open.
pub fn set_sports_visible(laptop: &LaptopWindow, on: bool) {
    laptop.global::<SportsSettings>().set_tab_visible(on);
    let on = on || dashboards::current(laptop).always_show_sports();
    let (left, menu_changed) = STATE.with_borrow_mut(|s| {
        let menu_changed = s.shell.bar_focused && s.shell.sports_hidden == on;
        s.shell.sports_hidden = !on;
        let left = !on && s.shell.tab == Tab::Sports;
        if left {
            s.shell.bar_focused = false;
            s.shell.switch_tab(Tab::Home);
        }
        (left, menu_changed)
    });
    if left {
        sync(laptop);
    } else if menu_changed {
        dashboards::current(laptop).open_menu(laptop);
    }
}

pub fn tick(laptop: &LaptopWindow) {
    let cur = current(laptop);
    if cur != Layout::Tv || crate::setup::is_active(laptop) {
        return;
    }
    let tv = laptop.global::<TvUi>();
    if tv.get_ambient() || tv.get_video_full() || (tv.get_corner_live() && !laptop.global::<Dash>().get_tv().paused) {
        return;
    }
    let idle = STATE.with_borrow(|s| s.shell.current() == &Page::Home && s.last_key.elapsed() >= AMBIENT_AFTER);
    if idle {
        tv.set_ambient(true);
        crate::bridge::start_ambient(laptop);
    }
}

pub fn push_show(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| {
        if !matches!(s.shell.current(), Page::Show(_)) {
            s.shell.push(Page::Show(String::new()));
        }
        s.shell.focused_tile = 0;
    });
    sync(laptop);
}

/// The key of the collection on screen.
pub(crate) fn collection_key() -> String {
    STATE.with_borrow(|s| match s.shell.current() {
        Page::Collection(key) => key.clone(),
        _ => String::new(),
    })
}

/// Open a collection, from a Movie page on that movie.
fn open_collection(laptop: &LaptopWindow, movie: Option<String>) {
    let page = dashboards::current(laptop).open_collection(laptop, movie);
    STATE.with_borrow_mut(|s| {
        if s.shell.current() != &page {
            s.shell.push(page);
        }
        s.shell.focused_tile = 0;
    });
    sync(laptop);
}

pub fn push_collection(laptop: &LaptopWindow) {
    open_collection(laptop, None);
}

pub fn open_collection_from_movie(laptop: &LaptopWindow, movie_key: String) {
    open_collection(laptop, Some(movie_key));
}

pub fn push_movie(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| {
        if !matches!(s.shell.current(), Page::Movie) {
            s.shell.push(Page::Movie);
        }
        s.shell.focused_tile = 0;
    });
    sync(laptop);
}

pub fn push_search_results(laptop: &LaptopWindow) {
    dashboards::current(laptop).search_opens_on_results();
    STATE.with_borrow_mut(|s| {
        if !matches!(s.shell.current(), Page::Search) {
            s.shell.push(Page::Search);
        }
        s.shell.focused_tile = 0;
    });
    sync(laptop);
}

pub fn sync(laptop: &LaptopWindow) {
    crate::bridge::size_posters(laptop);
    let tv = laptop.global::<TvUi>();
    STATE.with_borrow_mut(|s| {
        let rects = tile_rects(laptop, s.shell.current());
        if !rects.is_empty() && s.shell.focused_tile >= rects.len() {
            s.shell.focused_tile = 0;
        }
        tv.set_active_tab(s.shell.tab as i32);
        tv.set_menu_focus(s.shell.menu_focus as i32);
        tv.set_bar_focused(s.shell.bar_focused);
        tv.set_screen(page_name(s.shell.current()).into());
        tv.set_focused_tile(s.shell.focused_tile as i32);
        tv.set_hint_text(hint_for(s.shell.current()).into());
    });
    if tv.get_screen() == "library" {
        crate::bridge::ensure_library_loaded(laptop);
    }
    if tv.get_screen() == "collections" {
        crate::bridge::ensure_collections_loaded(laptop);
    }
    crate::settings::sync(laptop);
    dashboards::current(laptop).sync(laptop);
}

/// ▲ from the top of the page (▼ from the bottom, if the menu is there): the dashboard's own menu.
pub(crate) fn focus_menu(laptop: &LaptopWindow) {
    if dashboards::current(laptop).open_menu(laptop) {
        return;
    }
    focus_dock(laptop);
    sync(laptop);
}

/// For a dashboard's own menu.
pub(crate) fn with_shell<R>(f: impl FnOnce(&mut ShellState) -> R) -> R {
    STATE.with_borrow_mut(|s| {
        s.last_key = Instant::now();
        f(&mut s.shell)
    })
}

/// The dashboard's menu (true) or the page (false) has focus.
pub(crate) fn dock_focused() -> bool {
    STATE.with_borrow(|s| s.shell.bar_focused)
}

/// The focused target's number on the page.
pub(crate) fn focused_tile() -> usize {
    STATE.with_borrow(|s| s.shell.focused_tile)
}

/// The page Back goes to.
pub(crate) fn page_below() -> &'static str {
    STATE.with_borrow(|s| s.shell.stack.iter().rev().nth(1).map_or("", page_name))
}

/// A page that keeps its own focus says which number has it.
pub(crate) fn set_focused_tile(laptop: &LaptopWindow, idx: usize) {
    STATE.with_borrow_mut(|s| s.shell.focused_tile = idx);
    laptop.global::<TvUi>().set_focused_tile(idx as i32);
}

/// The menu has focus, so the page's focus ring goes.
pub(crate) fn focus_dock(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| {
        s.shell.bar_focused = true;
        s.last_key = Instant::now();
    });
    laptop.global::<TvUi>().set_bar_focused(true);
}

/// From the menu back to the page, on the tile that had focus.
pub(crate) fn leave_dock(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| s.shell.bar_focused = false);
    sync(laptop);
}

/// Load the shown view once. Every reply carries its filter choices, so no choices = never
/// loaded (an empty schedule or game day must not load again on every sync).
pub(crate) fn sports_ensure_loaded(laptop: &LaptopWindow) {
    if laptop.global::<TvUi>().get_sports_tab() == "competitions" {
        let sp = laptop.global::<Sports>();
        if sp.get_choices().row_count() == 0 && !sp.get_loading() && sp.get_error().is_empty() {
            sp.invoke_load(sp.get_schedule(), 0);
        }
    } else {
        let sb = laptop.global::<Scoreboard>();
        if sb.get_choices().row_count() == 0 && !sb.get_loading() && sb.get_error().is_empty() {
            sb.invoke_load(sb.get_day(), sb.get_show(), sb.get_final_only());
        }
    }
}

pub(crate) fn go_back(laptop: &LaptopWindow) -> bool {
    let was_show = STATE.with_borrow(|s| matches!(s.shell.current(), Page::Show(_)));
    let was_col = STATE.with_borrow(|s| matches!(s.shell.current(), Page::Collection(_)));
    let changed = STATE.with_borrow_mut(|s| s.shell.back());
    if changed {
        if was_show {
            laptop.global::<ShowPageState>().invoke_close();
        }
        if was_col {
            laptop.global::<CollectionPageState>().invoke_close();
        }
        sync(laptop);
    }
    changed
}
