//! Focus navigation for the TV-only v2 Tile Hub (arrows + OK + Back + mouse).

use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

use slint::{ComponentHandle, Model, SharedString, platform::Key};
use tvdash_core::config::Layout;

use crate::{
    Artwork, CollectionPageState, Dash, Display, LaptopWindow, Library, LibraryLanding, MoviePageState, Nav,
    Scoreboard, ShowPageState, SiteEditor, SleepState, Sports, SportsSettings, TvUi,
    Watch,
    dashboards,
    focus::{self, Dir, Rect},
    shell_tv::{Page, ShellState, Tab},
};

const KBD_KEYS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// Ambient idle starts after this long without a key on Home.
pub const AMBIENT_AFTER: Duration = Duration::from_secs(5 * 60);

struct NavRuntime {
    shell: ShellState,
    last_key: Instant,
    pending_collection_focus: Option<String>,
    orbit_lib_entered: bool,
    orbit_lib_subtab: Option<usize>,
}

thread_local! {
    static STATE: RefCell<NavRuntime> = RefCell::new(NavRuntime {
        shell: ShellState::default(),
        last_key: Instant::now(),
        pending_collection_focus: None,
        orbit_lib_entered: false,
        orbit_lib_subtab: None,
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
    } else if menu_changed && let Some(dashboard) = dashboards::current(laptop) {
        dashboard.open_menu(laptop);
    }
}

pub fn tick(laptop: &LaptopWindow) {
    let cur = current(laptop);
    if cur != Layout::Tv || crate::setup::is_active(laptop) {
        return;
    }
    let tv = laptop.global::<TvUi>();
    if tv.get_ambient() || tv.get_video_full() {
        return;
    }
    let idle = STATE.with_borrow(|s| s.shell.current() == &Page::Home && s.last_key.elapsed() >= AMBIENT_AFTER);
    if idle {
        tv.set_ambient(true);
        crate::bridge::start_ambient(laptop);
    }
}

pub fn push_show(laptop: &LaptopWindow) {
    let orbit = laptop.global::<Display>().get_dashboard_ui() == "orbit";
    STATE.with_borrow_mut(|s| {
        if !matches!(s.shell.current(), Page::Show(_)) {
            s.shell.push(Page::Show(String::new()));
        }
        if orbit || dashboards::owns(laptop, s.shell.current()) { s.shell.focused_tile = 0; }
    });
    sync(laptop);
}

/// The dashboard shows collections its own way. False: it doesn't.
fn open_own_collection(laptop: &LaptopWindow, movie: Option<String>) -> bool {
    let Some(dashboard) = dashboards::current(laptop) else { return false };
    let page = dashboard.open_collection(laptop, movie);
    STATE.with_borrow_mut(|s| {
        if s.shell.current() != &page {
            s.shell.push(page);
        }
        s.shell.focused_tile = 0;
    });
    sync(laptop);
    true
}

/// The key of the collection on screen.
pub(crate) fn collection_key() -> String {
    STATE.with_borrow(|s| match s.shell.current() {
        Page::Collection(key) => key.clone(),
        _ => String::new(),
    })
}

pub fn push_collection(laptop: &LaptopWindow) {
    if open_own_collection(laptop, None) {
        return;
    }
    STATE.with_borrow_mut(|s| {
        if !matches!(s.shell.current(), Page::Collection(_)) {
            s.shell.push(Page::Collection(String::new()));
        }
    });
    sync(laptop);
}

fn quick_switch_rects(laptop: &LaptopWindow) -> Vec<Rect> {
    let mut rects = vec![Rect { x: 96.0, y: 254.0, w: 1728.0, h: 96.0 }];
    let qs = laptop.global::<crate::QuickSwitch>();
    if !qs.get_automatic() {
        for i in 0..qs.get_choices().row_count() {
            let col = (i % 5) as f32;
            let row = (i / 5) as f32;
            rects.push(Rect {
                x: 96.0 + col * 349.0,
                y: 376.0 + row * 182.0,
                w: 332.0,
                h: 166.0,
            });
        }
    }
    rects
}

fn orbit_movie_rects(laptop: &LaptopWindow) -> Vec<Rect> {
    let mp = laptop.global::<MoviePageState>();
    let mut rects = vec![Rect { x: 110.0, y: 500.0, w: 104.0, h: 104.0 }]; // 0: Play
    let mut bx = 430.0;
    if mp.get_show_from_start() {
        rects.push(Rect { x: bx, y: 530.0, w: 150.0, h: 44.0 });
        bx += 168.0;
    }
    if mp.get_has_trailer() {
        rects.push(Rect { x: bx, y: 530.0, w: 140.0, h: 44.0 });
        bx += 158.0;
    }
    rects.push(Rect { x: bx, y: 530.0, w: 56.0, h: 44.0 }); // ···
    if mp.get_in_collection() {
        rects.push(Rect { x: 110.0, y: 638.0, w: 600.0, h: 96.0 });
    }
    rects.push(Rect { x: 1000.0, y: 220.0, w: 220.0, h: 48.0 }); // Cast & crew tab
    let has_extras = mp.get_extras().row_count() > 0;
    if has_extras {
        rects.push(Rect { x: 1232.0, y: 220.0, w: 180.0, h: 48.0 }); // Extras tab
    }
    if mp.get_tab() == "extras" && has_extras {
        for i in 0..mp.get_extras().row_count() {
            rects.push(Rect { x: 1000.0, y: 320.0 + i as f32 * 96.0, w: 810.0, h: 88.0 });
        }
    } else {
        let crew_n = mp.get_crew().row_count();
        for i in 0..crew_n {
            rects.push(Rect { x: 1000.0 + i as f32 * 274.0, y: 320.0, w: 258.0, h: 72.0 });
        }
        let cast_y = if crew_n > 0 { 448.0 } else { 320.0 };
        for i in 0..mp.get_cast().row_count() {
            let col = (i % 4) as f32;
            let row = (i / 4) as f32;
            rects.push(Rect { x: 1000.0 + col * 207.0, y: cast_y + row * 238.0, w: 187.0, h: 210.0 });
        }
    }
    rects
}

fn movie_activate_tile(laptop: &LaptopWindow, idx: usize) {
    let mp = laptop.global::<MoviePageState>();
    let mut cur = 0usize;
    if idx == cur {
        mp.invoke_play();
        return;
    }
    cur += 1;
    if mp.get_show_from_start() {
        if idx == cur {
            mp.invoke_play_from_start();
            return;
        }
        cur += 1;
    }
    if mp.get_has_trailer() {
        if idx == cur {
            mp.invoke_play_trailer();
            return;
        }
        cur += 1;
    }
    if idx == cur {
        mp.invoke_toggle_watched();
        return;
    }
    cur += 1;
    if mp.get_in_collection() {
        if idx == cur {
            mp.invoke_open_collection();
            return;
        }
        cur += 1;
    }
    if idx == cur {
        mp.invoke_set_tab("cast".into());
        return;
    }
    cur += 1;
    let has_extras = mp.get_extras().row_count() > 0;
    if has_extras {
        if idx == cur {
            mp.invoke_set_tab("extras".into());
            return;
        }
        cur += 1;
    }
    let rel = idx.saturating_sub(cur);
    if mp.get_tab() == "extras" && has_extras {
        if let Some(ex) = mp.get_extras().row_data(rel) {
            mp.invoke_play_extra(ex.key);
        }
    } else {
        let crew_n = mp.get_crew().row_count();
        if rel < crew_n {
            if let Some(p) = mp.get_crew().row_data(rel) {
                mp.invoke_search_person(p.name);
            }
        } else if let Some(p) = mp.get_cast().row_data(rel - crew_n) {
            mp.invoke_search_person(p.name);
        }
    }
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
    if let Some(dashboard) = dashboards::current(laptop).filter(|d| d.owns(&Page::Search)) {
        dashboard.search_opens_on_results();
    }
    STATE.with_borrow_mut(|s| {
        if !matches!(s.shell.current(), Page::Search) {
            s.shell.push(Page::Search);
        }
        s.shell.focused_tile = 0;
    });
    sync(laptop);
}

pub fn open_collection_from_movie(laptop: &LaptopWindow, movie_key: String) {
    if open_own_collection(laptop, Some(movie_key.clone())) {
        return;
    }
    STATE.with_borrow_mut(|s| {
        s.pending_collection_focus = Some(movie_key);
        if !matches!(s.shell.current(), Page::Collection(_)) {
            s.shell.push(Page::Collection(String::new()));
        }
    });
    sync(laptop);
}

/// Only update focus here. The bridge calls sync after releasing its mutable
/// borrow, so a dashboard can read the loaded collection during sync.
pub fn on_collection_loaded(laptop: &LaptopWindow) {
    let target = STATE.with_borrow_mut(|s| s.pending_collection_focus.take());
    let Some(movie_key) = target else { return };
    let col = laptop.global::<CollectionPageState>();
    let items = col.get_items();
    for i in 0..items.row_count() {
        if let Some(row) = items.row_data(i)
            && row.rating_key.as_str() == movie_key
        {
            STATE.with_borrow_mut(|s| {
                if matches!(s.shell.current(), Page::Collection(_)) {
                    s.shell.focused_tile = i;
                }
            });
            break;
        }
    }
}

pub fn focus_movie_tab(laptop: &LaptopWindow, _tab: &str) {
    if dashboards::owns(laptop, &Page::Movie) {
        return sync(laptop);
    }
    let mp = laptop.global::<MoviePageState>();
    let first = 3
        + usize::from(mp.get_show_from_start())
        + usize::from(mp.get_has_trailer())
        + usize::from(mp.get_in_collection())
        + usize::from(mp.get_extras().row_count() > 0);
    STATE.with_borrow_mut(|s| {
        if matches!(s.shell.current(), Page::Movie) {
            s.shell.focused_tile = first;
        }
    });
    sync(laptop);
}

pub fn open_dashboard_picker(laptop: &LaptopWindow) {
    let cur = tvdash_core::config::DashboardUi::parse(&laptop.global::<Display>().get_dashboard_ui());
    let cur_idx = crate::bridge::display::enabled_uis()
        .iter()
        .position(|&u| u == cur)
        .unwrap_or(0);
    STATE.with_borrow_mut(|s| {
        if !matches!(s.shell.current(), Page::DashboardPicker) {
            s.shell.push(Page::DashboardPicker);
        }
        s.shell.focused_tile = cur_idx;
    });
    sync(laptop);
}

pub fn pop_picker(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| {
        if matches!(s.shell.current(), Page::DashboardPicker) {
            s.shell.back();
        }
    });
    sync(laptop);
}

pub fn open_quick_switch_picker(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| {
        if !matches!(s.shell.current(), Page::QuickSwitchPicker) {
            s.shell.push(Page::QuickSwitchPicker);
        }
        s.shell.focused_tile = 0;
    });
    sync(laptop);
}

fn clock_face_rects() -> Vec<Rect> {
    let n = tvdash_core::config::ScreensaverConfig::FACES.len();
    let mut r: Vec<Rect> = (0..n)
        .map(|i| {
            let col = (i % 4) as f32;
            let row = (i / 4) as f32;
            Rect { x: 160.0 + col * 410.0, y: 300.0 + row * 330.0, w: 370.0, h: 290.0 }
        })
        .collect();
    // Tile FACES.len() (7): Back button
    r.push(Rect { x: 160.0, y: 960.0, w: 220.0, h: 64.0 });
    r
}

pub fn open_clock_face_picker(laptop: &LaptopWindow) {
    let cur = laptop.global::<crate::ClockFace>().get_face();
    let idx = tvdash_core::config::ScreensaverConfig::FACES
        .iter()
        .position(|(id, _)| *id == cur.as_str())
        .unwrap_or(0);
    STATE.with_borrow_mut(|s| {
        if !matches!(s.shell.current(), Page::ClockFacePicker) {
            s.shell.push(Page::ClockFacePicker);
        }
        s.shell.focused_tile = idx;
    });
    sync(laptop);
    crate::clock_face::refresh(laptop);
}

/// After a face is chosen: back to Settings, which kept its place.
pub fn close_clock_face_picker(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| {
        if matches!(s.shell.current(), Page::ClockFacePicker) {
            s.shell.back();
        }
    });
    sync(laptop);
}

/// A dashboard was chosen: Settings › Display, on its first row.
pub fn open_settings_display_focused_on_picker(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| {
        s.shell.switch_tab(Tab::Settings);
        s.shell.focused_tile = 0;
    });
    sync(laptop);
    crate::settings::open_display(laptop, "d:ui");
}

pub fn sync(laptop: &LaptopWindow) {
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
    if laptop.global::<Display>().get_dashboard_ui() == "orbit" {
        crate::orbit::wheel::sync(laptop);
    }
    if tv.get_screen() == "sports" && laptop.global::<Display>().get_dashboard_ui() == "orbit" {
        sports_ensure_loaded(laptop);
    }
    if tv.get_screen() == "library" {
        crate::bridge::ensure_library_loaded(laptop);
        let lib = laptop.global::<Library>();
        if !lib.get_browse_all() && !dashboards::owns(laptop, &Page::Library) {
            let tile = tv.get_focused_tile();
            if tile >= 4 {
                laptop.global::<LibraryLanding>().invoke_focus_changed(tile);
            }
        }
    }
    if tv.get_screen() == "collections" {
        crate::bridge::ensure_collections_loaded(laptop);
    }
    crate::settings::sync(laptop);
    if let Some(dashboard) = dashboards::current(laptop) {
        dashboard.sync(laptop);
    }
}

/// ▲ from the top of the page (▼ from the bottom, if the menu is there): the dashboard's own menu.
pub(crate) fn focus_menu(laptop: &LaptopWindow) {
    if dashboards::current(laptop).is_some_and(|d| d.open_menu(laptop)) {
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

fn orbit_tile_rects(laptop: &LaptopWindow, page: &Page) -> Vec<Rect> {
    match page {
        Page::Home => crate::orbit::home::rects(laptop),
        Page::Information => Vec::new(),
        Page::Apps => {
            let n = laptop.global::<crate::AppsPage>().get_apps().row_count().max(1);
            let mut rects: Vec<Rect> = (0..n)
                .map(|i| {
                    let ang = (i as f32 * 360.0 / n as f32 - 90.0).to_radians();
                    let cx = 960.0 + 380.0 * ang.cos();
                    let cy = 590.0 + 380.0 * ang.sin();
                    Rect { x: cx - 62.0, y: cy - 62.0, w: 124.0, h: 124.0 }
                })
                .collect();
            if laptop.global::<crate::AppsPage>().get_has_last_app() {
                rects.push(Rect { x: 1510.0, y: 440.0, w: 300.0, h: 220.0 }); // Last played app
            }
            rects
        }
        Page::Library => {
            let lib = laptop.global::<Library>();
            if lib.get_browse_all() {
                let mut rects = vec![
                    Rect { x: 110.0, y: 130.0, w: 130.0, h: 46.0 }, // 0: TV Series
                    Rect { x: 252.0, y: 130.0, w: 110.0, h: 46.0 }, // 1: Movies
                    Rect { x: 374.0, y: 130.0, w: 140.0, h: 46.0 }, // 2: Browse all
                    Rect { x: 526.0, y: 130.0, w: 160.0, h: 46.0 }, // 3: Watching now
                ];
                for i in 0..28 {
                    rects.push(Rect {
                        x: 112.0,
                        y: 200.0 + i as f32 * 30.0,
                        w: 124.0,
                        h: 80.0,
                    });
                }
                let n = laptop.global::<crate::Browse>().get_items().row_count();
                for i in 0..n {
                    rects.push(Rect {
                        x: 290.0 + (i % 6) as f32 * 266.0,
                        y: 264.0 + (i / 6) as f32 * 274.0,
                        w: 190.0,
                        h: 254.0,
                    });
                }
                return rects;
            }
            let ll = laptop.global::<crate::LibraryLanding>();
            let mut rects = vec![
                Rect { x: 110.0, y: 130.0, w: 110.0, h: 46.0 }, // 0: Movies
                Rect { x: 232.0, y: 130.0, w: 130.0, h: 46.0 }, // 1: TV Series
                Rect { x: 374.0, y: 130.0, w: 140.0, h: 46.0 }, // 2: Browse all
                if ll.get_watching_now_count() > 0 {
                    Rect { x: 526.0, y: 130.0, w: 160.0, h: 46.0 } // 3: Watching now
                } else {
                    Rect { x: -1000.0, y: -1000.0, w: 0.0, h: 0.0 }
                },
            ];
            for (i, r) in ll.get_rail().iter().enumerate() {
                if r.enabled {
                    rects.push(Rect { x: 110.0 + 270.0 * i as f32, y: 200.0, w: 260.0, h: 44.0 });
                }
            }
            let grid_n = ll.get_grid().row_count();
            if grid_n > 0 {
                let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
                if is_tv {
                    rects.push(Rect { x: 660.0, y: 640.0, w: 320.0, h: 64.0 }); // Primary
                    rects.push(Rect { x: 994.0, y: 640.0, w: 210.0, h: 64.0 }); // Show page
                } else {
                    let has_from_start = ll.get_focus().play_label == "Resume";
                    rects.push(Rect { x: 660.0, y: 640.0, w: 280.0, h: 64.0 }); // Primary
                    if has_from_start {
                        rects.push(Rect { x: 954.0, y: 640.0, w: 200.0, h: 64.0 }); // From start
                    }
                    rects.push(Rect {
                        x: if has_from_start { 1168.0 } else { 954.0 },
                        y: 640.0,
                        w: 210.0,
                        h: 64.0,
                    }); // Movie page
                }
            }
            for (bx, by, bw, bh) in crate::orbit::library_rail::bubble_rects(grid_n) {
                rects.push(Rect { x: bx, y: by, w: bw, h: bh });
            }
            rects
        }
        Page::Collections => {
            let n = laptop.global::<crate::Library>().get_collections().row_count();
            (0..n)
                .map(|i| {
                    let col = (i % 6) as f32;
                    let row = (i / 6) as f32;
                    Rect { x: 110.0 + col * 284.0, y: 464.0 + row * 296.0, w: 240.0, h: 274.0 }
                })
                .collect()
        }
        Page::Movie => orbit_movie_rects(laptop),
        Page::Show(_) => crate::orbit::wheel::rects(laptop),
        Page::Collection(_) => {
            let n = laptop.global::<crate::CollectionPageState>().get_items().row_count();
            (0..n)
                .map(|i| Rect { x: 750.0, y: 214.0 + i as f32 * 92.0, w: 1060.0, h: 72.0 })
                .collect()
        }
        Page::Sports => crate::orbit::orbit_ring::rects(laptop),
        Page::Search => (0..36)
            .map(|i| {
                let gx = (i % 6) as f32;
                let gy = (i / 6) as f32;
                Rect { x: 110.0 + gx * 108.0, y: 306.0 + gy * 106.0, w: 86.0, h: 86.0 }
            })
            .collect(),
        Page::DashboardPicker => dashboard_picker_rects(laptop),
        Page::QuickSwitchPicker => quick_switch_rects(laptop),
        Page::ClockFacePicker => clock_face_rects(),
        Page::Settings => crate::settings::rects(),
    }
}

/// Keys while the SKIP IN picker is open: Up/Down move, OK skips or shows, Back closes.
fn ticker_skip_key(laptop: &LaptopWindow, text: &str) {
    let ts = laptop.global::<crate::TickerSettings>();
    let sites = ts.get_skip_sites();
    let n = sites.row_count() as i32;
    if is_back(text) {
        ts.invoke_close_skip();
        return;
    }
    match decode_dir(text) {
        Some(Dir::Up) => ts.set_skip_focus((ts.get_skip_focus() - 1).max(0)),
        Some(Dir::Down) => ts.set_skip_focus((ts.get_skip_focus() + 1).min((n - 1).max(0))),
        _ => {
            if is_ok(text) {
                if let Some(site) = sites.row_data(ts.get_skip_focus().max(0) as usize) {
                    ts.invoke_toggle_skip(site.name);
                }
            }
        }
    }
}

/// Choose a dashboard (ui/shared/dashboard_picker.slint): tiles `0..n`, then the ‹ Back button at `n`.
/// More than 4 UIs → rows of 4 (410 × 330, gap 22, from y 300); otherwise one row of 420 × 600 at y 330.
fn dashboard_picker_rects(laptop: &LaptopWindow) -> Vec<Rect> {
    let n = laptop.global::<Display>().get_dashboard_choices().row_count();
    picker_layout(n)
}

fn picker_layout(n: usize) -> Vec<Rect> {
    let mut rects: Vec<Rect> = if n > 4 {
        (0..n)
            .map(|i| Rect {
                x: 96.0 + (i % 4) as f32 * (410.0 + 22.0),
                y: 300.0 + (i / 4) as f32 * (330.0 + 22.0),
                w: 410.0,
                h: 330.0,
            })
            .collect()
    } else {
        let row_w = n as f32 * 420.0 + n.saturating_sub(1) as f32 * 16.0;
        let x0 = if n < 4 { (1920.0 - row_w) / 2.0 } else { 96.0 };
        (0..n)
            .map(|i| Rect { x: x0 + i as f32 * 436.0, y: 330.0, w: 420.0, h: 600.0 })
            .collect()
    };
    rects.push(Rect { x: 96.0, y: 120.0, w: 130.0, h: 52.0 }); // ‹ Back
    rects
}

/// ↓ from the picker's ‹ Back lands on the current UI's tile (§9), not the nearest one.
fn picker_nav_override(laptop: &LaptopWindow, from: usize, dir: Dir) -> Option<usize> {
    let choices = laptop.global::<Display>().get_dashboard_choices();
    let n = choices.row_count();
    if from != n || dir != Dir::Down {
        return None;
    }
    Some(choices.iter().position(|c| c.current).unwrap_or(0))
}

fn tile_rects(laptop: &LaptopWindow, page: &Page) -> Vec<Rect> {
    if laptop.global::<crate::WeatherCardState>().get_visible() {
        let bottom = if laptop.global::<TvUi>().get_hud_open() { 250.0 } else { 120.0 };
        let card_x = 1920.0 - 96.0 - 560.0;
        let btn_y = 1080.0 - bottom - 22.0 - 54.0;
        return vec![
            Rect { x: card_x + 24.0, y: btn_y, w: 140.0, h: 54.0 },
            Rect { x: card_x + 176.0, y: btn_y, w: 140.0, h: 54.0 },
        ];
    }
    if matches!(page, Page::QuickSwitchPicker) {
        let n = laptop.global::<crate::QuickSwitch>().get_choices().row_count();
        let mut rects = Vec::with_capacity(1 + n);
        rects.push(Rect { x: 96.0, y: 316.0, w: 1728.0, h: 92.0 });
        for i in 0..n {
            let col = (i % 5) as f32;
            let row = (i / 5) as f32;
            rects.push(Rect {
                x: 96.0 + col * 349.0,
                y: 440.0 + row * 204.0,
                w: 332.0,
                h: 186.0,
            });
        }
        return rects;
    }
    // Its own focus, so no numbers here.
    if dashboards::owns(laptop, page) {
        return Vec::new();
    }
    if laptop.global::<Display>().get_dashboard_ui() == "orbit" {
        return orbit_tile_rects(laptop, page);
    }
    match page {
        Page::DashboardPicker => dashboard_picker_rects(laptop),
        Page::ClockFacePicker => clock_face_rects(),
        Page::Settings => crate::settings::rects(),
        _ => Vec::new(),
    }
}

pub(crate) fn hover_tile(laptop: &LaptopWindow, idx: usize) {
    STATE.with_borrow_mut(|s| {
        s.shell.bar_focused = false;
        s.shell.focused_tile = idx;
        s.last_key = Instant::now();
    });
    // Update focus ring without jumping panorama scroll out from under the cursor.
    let tv = laptop.global::<TvUi>();
    tv.set_bar_focused(false);
    tv.set_focused_tile(idx as i32);
    crate::orbit::wheel::sync(laptop);
    if let Some(dashboard) = dashboards::current(laptop) {
        dashboard.hovered(laptop);
    }
    if tv.get_screen() == "library" && !dashboards::owns(laptop, &Page::Library) {
        if !laptop.global::<Library>().get_browse_all() && idx >= 4 {
            laptop.global::<LibraryLanding>().invoke_focus_changed(idx as i32);
        }
    }
}

fn scroll_panorama(laptop: &LaptopWindow, delta: f32) {
    if dashboards::current(laptop).is_some_and(|d| d.wheel(laptop, delta)) {
        STATE.with_borrow_mut(|s| s.last_key = Instant::now());
    }
}

fn orbit_rail_focus_for_shelf(ll: &LibraryLanding, shelf_idx: usize) -> Option<usize> {
    let mut pos = 0;
    for (i, r) in ll.get_rail().iter().enumerate() {
        if r.enabled {
            if i == shelf_idx {
                return Some(4 + pos);
            }
            pos += 1;
        }
    }
    None
}

fn orbit_rail_shelf_for_focus(ll: &LibraryLanding, focus_idx: usize) -> Option<usize> {
    if focus_idx < 4 {
        return None;
    }
    let target = focus_idx - 4;
    let mut pos = 0;
    for (i, r) in ll.get_rail().iter().enumerate() {
        if r.enabled {
            if pos == target {
                return Some(i);
            }
            pos += 1;
        }
    }
    None
}

fn leave_bar_to_page(laptop: &LaptopWindow) {
    let page = STATE.with_borrow(|s| s.shell.current().clone());
    if tile_rects(laptop, &page).is_empty() {
        sync(laptop);
        return;
    }
    let is_orbit_lib = STATE.with_borrow(|s| {
        matches!(s.shell.current(), Page::Library)
            && !s.orbit_lib_entered
            && laptop.global::<Display>().get_dashboard_ui() == "orbit"
            && !laptop.global::<Library>().get_browse_all()
    });
    if is_orbit_lib {
        let (_, _, bubble_base, grid_n) = orbit_library_zones(laptop);
        let target = if grid_n > 0 {
            let cell = crate::bridge::library::orbit_remembered_cell(laptop).min(grid_n - 1);
            bubble_base + cell
        } else {
            0
        };
        STATE.with_borrow_mut(|s| {
            s.shell.bar_focused = false;
            s.orbit_lib_entered = true;
            s.shell.focused_tile = target;
        });
    } else {
        STATE.with_borrow_mut(|s| s.shell.bar_focused = false);
    }
    sync(laptop);
}

fn orbit_library_zones(laptop: &LaptopWindow) -> (usize, usize, usize, usize) {
    let ll = laptop.global::<LibraryLanding>();
    let rail_n = ll.get_rail().iter().filter(|r| r.enabled).count();
    let grid_n = ll.get_grid().row_count();
    let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
    let btn_n = if grid_n == 0 {
        0
    } else if is_tv {
        2
    } else if ll.get_focus().play_label == "Resume" {
        3
    } else {
        2
    };
    let btn_base = 4 + rail_n;
    let bubble_base = btn_base + btn_n;
    (rail_n, btn_base, bubble_base, grid_n)
}

fn orbit_library_nav(laptop: &LaptopWindow, from: usize, dir: Dir) -> Option<usize> {
    let ll = laptop.global::<LibraryLanding>();
    let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
    let (rail_n, btn_base, bubble_base, grid_n) = orbit_library_zones(laptop);
    let selected_rail = ll.get_rail_idx().max(0) as usize;
    let selected_chip_focus = orbit_rail_focus_for_shelf(&ll, selected_rail).unwrap_or(4);
    let default_sub = usize::from(is_tv);

    if from < 4 {
        let max_sub = if ll.get_watching_now_count() > 0 { 3 } else { 2 };
        return match dir {
            Dir::Left if from > 0 => Some(from - 1),
            Dir::Right if from < max_sub => Some(from + 1),
            Dir::Down if rail_n > 0 => {
                STATE.with_borrow_mut(|s| s.orbit_lib_subtab = Some(from));
                Some(selected_chip_focus)
            }
            _ => None,
        };
    }

    if from < btn_base {
        return match dir {
            Dir::Left if from > 4 => {
                if let Some(prev_shelf) = orbit_rail_shelf_for_focus(&ll, from - 1) {
                    ll.invoke_rail_selected(prev_shelf as i32);
                }
                Some(from - 1)
            }
            Dir::Right if from + 1 < btn_base => {
                if let Some(next_shelf) = orbit_rail_shelf_for_focus(&ll, from + 1) {
                    ll.invoke_rail_selected(next_shelf as i32);
                }
                Some(from + 1)
            }
            Dir::Down if bubble_base > btn_base => Some(btn_base),
            Dir::Up => {
                let sub = STATE.with_borrow(|s| s.orbit_lib_subtab).unwrap_or(default_sub);
                Some(sub)
            }
            _ => None,
        };
    }

    if from < bubble_base {
        return match dir {
            Dir::Left if from > btn_base => Some(from - 1),
            Dir::Right if from + 1 < bubble_base => Some(from + 1),
            Dir::Up => {
                if rail_n > 0 {
                    Some(selected_chip_focus)
                } else {
                    let sub = STATE.with_borrow(|s| s.orbit_lib_subtab).unwrap_or(default_sub);
                    Some(sub)
                }
            }
            Dir::Down if grid_n > 0 => {
                let cell = crate::bridge::library::orbit_remembered_cell(laptop).min(grid_n - 1);
                Some(bubble_base + cell)
            }
            _ => None,
        };
    }

    if from < bubble_base + grid_n {
        return match dir {
            Dir::Left if from > bubble_base => Some(from - 1),
            Dir::Right if from + 1 < bubble_base + grid_n => Some(from + 1),
            Dir::Up => {
                if bubble_base > btn_base {
                    Some(btn_base)
                } else if rail_n > 0 {
                    Some(selected_chip_focus)
                } else {
                    let sub = STATE.with_borrow(|s| s.orbit_lib_subtab).unwrap_or(default_sub);
                    Some(sub)
                }
            }
            _ => None,
        };
    }

    None
}

pub(crate) fn go_back(laptop: &LaptopWindow) -> bool {
    if laptop.global::<Display>().get_dashboard_ui() == "orbit" {
        let (page,bar,i) = STATE.with_borrow(|s| (s.shell.current().clone(),s.shell.bar_focused,s.shell.focused_tile));
        match page {
            Page::Sports if !bar => {
                let next = crate::orbit::orbit_ring::back(laptop,i);
                STATE.with_borrow_mut(|s| {
                    s.shell.bar_focused = next.is_none();
                    s.shell.focused_tile = next.unwrap_or(0);
                });
                sync(laptop);
                return true;
            }
            Page::Home if i != 0 || bar => {
                hover_tile(laptop,0);
                return true;
            }
            _ => {}
        }
    }
    let is_orbit_lib = STATE.with_borrow(|s| {
        matches!(s.shell.current(), Page::Library)
            && !s.shell.bar_focused
            && laptop.global::<Display>().get_dashboard_ui() == "orbit"
            && !laptop.global::<Library>().get_browse_all()
    });
    if is_orbit_lib {
        let ll = laptop.global::<LibraryLanding>();
        let is_tv = laptop.global::<Library>().get_media_tab() == "tv";
        let (rail_n, btn_base, _, _) = orbit_library_zones(laptop);
        let cur = STATE.with_borrow(|s| s.shell.focused_tile);
        if cur >= btn_base && rail_n > 0 {
            let chip_focus = orbit_rail_focus_for_shelf(&ll, ll.get_rail_idx().max(0) as usize).unwrap_or(4);
            STATE.with_borrow_mut(|s| s.shell.focused_tile = chip_focus);
            sync(laptop);
            return true;
        }
        if (4..btn_base).contains(&cur) {
            let sub = STATE.with_borrow(|s| s.orbit_lib_subtab).unwrap_or_else(|| usize::from(is_tv));
            STATE.with_borrow_mut(|s| s.shell.focused_tile = sub);
            sync(laptop);
            return true;
        }
    }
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

fn activate_tile(laptop: &LaptopWindow, idx: usize) {
    let page = STATE.with_borrow_mut(|s| {
        s.shell.bar_focused = false;
        s.shell.focused_tile = idx;
        s.last_key = Instant::now();
        s.shell.current().clone()
    });
    if laptop.global::<Display>().get_dashboard_ui() == "orbit" {
        match &page {
            Page::Home => return crate::orbit::home::activate(laptop,idx),
            Page::Show(_) => return crate::orbit::wheel::activate(laptop,idx),
            Page::Sports => return crate::orbit::orbit_ring::activate(laptop,idx),
            _ => {}
        }
    }

    match page {
        Page::Apps => {
            let apps_page = laptop.global::<crate::AppsPage>();
            let apps = apps_page.get_apps();
            if apps_page.get_has_last_app() && idx == apps.row_count() {
                laptop.global::<crate::HomeState>().invoke_launch_app(apps_page.get_last_app_id());
            } else if let Some(app) = apps.row_data(idx) {
                laptop.global::<crate::HomeState>().invoke_launch_app(app.id);
            }
        }
        Page::Collections => {
            let lib = laptop.global::<Library>();
            if let Some(col) = lib.get_collections().row_data(idx) {
                lib.invoke_open_collection(col.rating_key);
                STATE.with_borrow_mut(|s| s.shell.push(Page::Collection(String::new())));
                sync(laptop);
            }
        }
        Page::Library => {
            let lib = laptop.global::<Library>();
            let ll = laptop.global::<LibraryLanding>();
            if idx < 4 {
                // Movies · TV Series in every UI.
                let movies_first = true;
                match idx {
                    0 => {
                        lib.invoke_set_browse_all(false);
                        lib.invoke_set_media_tab(if movies_first { "movies" } else { "tv" }.into());
                        STATE.with_borrow_mut(|s| s.shell.focused_tile = 4);
                        sync(laptop);
                    }
                    1 => {
                        lib.invoke_set_browse_all(false);
                        lib.invoke_set_media_tab(if movies_first { "tv" } else { "movies" }.into());
                        STATE.with_borrow_mut(|s| s.shell.focused_tile = 4);
                        sync(laptop);
                    }
                    2 => lib.invoke_set_browse_all(!lib.get_browse_all()),
                    // Browse all: tile 3 is "back to library".
                    _ if lib.get_browse_all() => lib.invoke_set_browse_all(false),
                    _ => ll.invoke_open_watching_now(),
                }
                return;
            }
            let is_tv = lib.get_media_tab() == "tv";
            if lib.get_browse_all() {
                let br = laptop.global::<crate::Browse>();
                if idx == 3 {
                    lib.invoke_set_browse_all(false);
                } else if idx < 32 {
                    br.invoke_set_letter((idx - 4) as i32);
                } else if let Some(item) = br.get_items().row_data(idx - 32) {
                    br.invoke_activate(item.key);
                }
                return;
            }

            let (_, btn_base, bubble_base, grid_n) = orbit_library_zones(laptop);
            if (4..btn_base).contains(&idx) {
                if let Some(shelf_idx) = orbit_rail_shelf_for_focus(&ll, idx) {
                    ll.invoke_rail_selected(shelf_idx as i32);
                }
            } else if (btn_base..bubble_base).contains(&idx) && grid_n > 0 {
                let b = idx - btn_base;
                let key = ll.get_focus().rating_key;
                if !key.is_empty() {
                    if is_tv {
                        if b == 0 {
                            lib.invoke_play_key(key, false);
                        } else {
                            lib.invoke_open_show(key);
                        }
                    } else {
                        let has_from_start = ll.get_focus().play_label == "Resume";
                        if b == 0 {
                            lib.invoke_play_key(key, true);
                        } else if b == 1 && has_from_start {
                            lib.invoke_play_key(key, false);
                        } else {
                            lib.invoke_open_movie(key);
                        }
                    }
                }
            } else if (bubble_base..bubble_base + grid_n).contains(&idx) {
                ll.invoke_grid_activated((idx - bubble_base) as i32);
            }
        }
        Page::Movie => movie_activate_tile(laptop, idx),
        Page::Collection(_) => {
            let col = laptop.global::<CollectionPageState>();
            if let Some(item) = col.get_items().row_data(idx) {
                col.invoke_play_item(item.rating_key, true);
            }
        }
        Page::Search => {
            let w = laptop.global::<Watch>();
            let mut q = w.get_query().to_string();
            match idx {
                0..=35 => {
                    if let Some(ch) = KBD_KEYS.chars().nth(idx) {
                        q.push(ch.to_ascii_lowercase());
                        w.set_query(q.clone().into());
                        w.invoke_edited(q.into());
                    }
                }
                36 => {
                    if !q.is_empty() && !q.ends_with(' ') {
                        q.push(' ');
                        w.set_query(q.clone().into());
                        w.invoke_edited(q.into());
                    }
                }
                37 => {
                    q.pop();
                    w.set_query(q.clone().into());
                    w.invoke_edited(q.into());
                }
                38 => {
                    w.set_query("".into());
                    w.invoke_edited("".into());
                }
                i if i >= 39 => {
                    if let Some(item) = w.get_included().row_data(i - 39) {
                        w.invoke_select(item.key);
                    }
                }
                _ => {}
            }
        }
        Page::DashboardPicker => {
            let disp = laptop.global::<Display>();
            if let Some(ch) = disp.get_dashboard_choices().row_data(idx) {
                disp.invoke_choose_dashboard(ch.id);
            } else if idx == disp.get_dashboard_choices().row_count() {
                // ‹ Back button: same as the Back key.
                go_back(laptop);
            }
        }
        Page::QuickSwitchPicker => {
            let qs = laptop.global::<crate::QuickSwitch>();
            if idx == 0 {
                qs.invoke_set_automatic(!qs.get_automatic());
            } else if !qs.get_automatic() {
                if let Some(ch) = qs.get_choices().row_data(idx - 1) {
                    qs.invoke_toggle(ch.id);
                }
            }
        }
        Page::ClockFacePicker => {
            if idx == tvdash_core::config::ScreensaverConfig::FACES.len() {
                close_clock_face_picker(laptop);
            } else if let Some((id, _)) = tvdash_core::config::ScreensaverConfig::FACES.get(idx) {
                laptop.global::<crate::ClockFace>().invoke_choose_face((*id).into());
            }
        }
        Page::Settings => crate::settings::activate_index(laptop, idx),
        // The dashboard's own.
        Page::Home | Page::Information | Page::Show(_) | Page::Sports => {}
    }
}

fn is_key(text: &str, key: Key) -> bool {
    text == SharedString::from(key).as_str()
}

/// Whether `text` is the key named in config, e.g. "F8" (function keys F1–F24).
fn is_named_key(text: &str, name: &str) -> bool {
    const F_KEYS: [Key; 24] = [
        Key::F1, Key::F2, Key::F3, Key::F4, Key::F5, Key::F6, Key::F7, Key::F8, Key::F9, Key::F10, Key::F11, Key::F12,
        Key::F13, Key::F14, Key::F15, Key::F16, Key::F17, Key::F18, Key::F19, Key::F20, Key::F21, Key::F22, Key::F23,
        Key::F24,
    ];
    let name = name.trim();
    match name.strip_prefix(['F', 'f']).and_then(|n| n.parse::<usize>().ok()) {
        Some(n @ 1..=24) => is_key(text, F_KEYS[n - 1]),
        _ => !name.is_empty() && text == name,
    }
}

pub(crate) fn decode_dir(text: &str) -> Option<Dir> {
    if is_key(text, Key::UpArrow) {
        Some(Dir::Up)
    } else if is_key(text, Key::DownArrow) {
        Some(Dir::Down)
    } else if is_key(text, Key::LeftArrow) {
        Some(Dir::Left)
    } else if is_key(text, Key::RightArrow) {
        Some(Dir::Right)
    } else {
        None
    }
}

pub(crate) fn is_ok(text: &str) -> bool {
    text == "\n" || text == "\r" || text == " " || is_key(text, Key::Return)
}

pub(crate) fn is_back(text: &str) -> bool {
    is_key(text, Key::Escape) || is_key(text, Key::Backspace) || is_key(text, Key::Back)
}

fn minimize_to_home(laptop: &LaptopWindow) {
    let tv = laptop.global::<TvUi>();
    let dash = laptop.global::<Dash>();
    tv.set_hud_open(false);
    tv.set_video_full(false);
    if !dash.get_tv().paused {
        dash.invoke_transport("play-pause".into());
    }
}

pub fn key(laptop: &LaptopWindow, text: &str) -> bool {
    if crate::intro::is_blocking_input(laptop) {
        crate::intro::skip(laptop);
        return true;
    }
    if laptop.global::<SiteEditor>().get_open() || laptop.global::<Artwork>().get_open() {
        return false;
    }
    let tv = laptop.global::<TvUi>();
    STATE.with_borrow_mut(|s| s.last_key = Instant::now());

    if laptop.global::<crate::TickerSettings>().get_skip_open() {
        ticker_skip_key(laptop, text);
        return true;
    }

    let wa = laptop.global::<crate::WeatherAlertState>();
    if wa.get_visible() {
        if is_back(text) {
            wa.invoke_got_it();
            return true;
        }
        match decode_dir(text) {
            Some(Dir::Left) => {
                wa.set_focus(0);
                return true;
            }
            Some(Dir::Right) if wa.get_can_resume() => {
                wa.set_focus(1);
                return true;
            }
            _ => {}
        }
        if is_ok(text) {
            if wa.get_focus() == 1 && wa.get_can_resume() {
                wa.invoke_resume();
            } else {
                wa.invoke_got_it();
            }
            return true;
        }
        return true;
    }
    if crate::setup::is_active(laptop) {
        return crate::setup::key(laptop, text);
    }

    let wc = laptop.global::<crate::WeatherCardState>();
    if wc.get_visible() {
        if is_back(text) {
            wc.invoke_dismiss();
            return true;
        }
        match decode_dir(text) {
            Some(Dir::Left) => {
                wc.set_focus(0);
                return true;
            }
            Some(Dir::Right) => {
                wc.set_focus(1);
                return true;
            }
            _ => {}
        }
        if is_ok(text) {
            if wc.get_focus() == 1 {
                wc.invoke_details();
            } else {
                wc.invoke_dismiss();
            }
            return true;
        }
        return true;
    }

    if tv.get_ambient() {
        tv.set_ambient(false);
        laptop.global::<Dash>().set_screensaver_open(false);
        return true;
    }

    let dash = laptop.global::<Dash>();
    if dash.get_next_ep_open() {
        if is_back(text) {
            dash.invoke_dismiss_next_ep();
            sync(laptop);
            return true;
        }
        match decode_dir(text) {
            Some(Dir::Left) => {
                tv.set_focused_tile(0);
                return true;
            }
            Some(Dir::Right) => {
                tv.set_focused_tile(1);
                return true;
            }
            _ => {}
        }
        if is_ok(text) {
            if tv.get_focused_tile() == 1 {
                dash.invoke_dismiss_next_ep();
            } else {
                dash.invoke_play_next_ep();
            }
            sync(laptop);
            return true;
        }
        return true;
    }

    let sl = laptop.global::<SleepState>();
    if sl.get_picker_open() {
        if is_back(text) {
            sl.invoke_close_picker();
            return true;
        }
        let end_ok = sl.get_end_of_item_ok();
        let cur = sl.get_focused_tile().clamp(0, 8);
        match decode_dir(text) {
            Some(Dir::Left) => {
                let next = match cur {
                    0 | 4 | 8 => cur,
                    7 if !end_ok => 5,
                    _ => cur - 1,
                };
                sl.set_focused_tile(next);
                return true;
            }
            Some(Dir::Right) => {
                let next = match cur {
                    3 | 7 | 8 => cur,
                    5 if !end_ok => 7,
                    _ => cur + 1,
                };
                sl.set_focused_tile(next);
                return true;
            }
            Some(Dir::Up) => {
                let next = match cur {
                    0..=3 => 8,
                    4..=7 => cur - 4,
                    _ => 8,
                };
                sl.set_focused_tile(next);
                return true;
            }
            Some(Dir::Down) => {
                let next = match cur {
                    8 => 3,
                    0..=3 => {
                        let c = cur + 4;
                        if c == 6 && !end_ok { 7 } else { c }
                    }
                    _ => cur,
                };
                sl.set_focused_tile(next);
                return true;
            }
            None => {}
        }
        if is_ok(text) {
            match cur {
                0 => sl.invoke_set_minutes(15),
                1 => sl.invoke_set_minutes(30),
                2 => sl.invoke_set_minutes(45),
                3 => sl.invoke_set_minutes(60),
                4 => sl.invoke_set_minutes(90),
                5 => sl.invoke_set_minutes(120),
                6 => sl.invoke_set_end_of_item(),
                7 => {
                    sl.invoke_off();
                    sl.invoke_close_picker();
                }
                _ => sl.invoke_close_picker(),
            }
        }
        return true;
    }

    if sl.get_phase() == "warn" && !sl.get_held() {
        let ep_fin = sl.get_episode_finished();
        if is_back(text) {
            if ep_fin {
                sl.invoke_play_next();
            } else {
                sl.invoke_extend();
            }
            return true;
        }
        let cur = sl.get_warn_focus().clamp(0, 2);
        match decode_dir(text) {
            Some(Dir::Left) => {
                sl.set_warn_focus((cur - 1).max(0));
                return true;
            }
            Some(Dir::Right) => {
                sl.set_warn_focus((cur + 1).min(2));
                return true;
            }
            _ => {}
        }
        if is_ok(text) {
            match cur {
                0 => {
                    if ep_fin {
                        sl.invoke_play_next();
                    } else {
                        sl.invoke_extend();
                    }
                }
                1 => sl.invoke_sleep_now(),
                2 => sl.invoke_off(),
                _ => {}
            }
        }
        return true;
    }

    let ll = laptop.global::<LibraryLanding>();
    if ll.get_watching_now_open() {
        if is_back(text) {
            ll.invoke_close_watching_now();
            return true;
        }
        let n = ll.get_watching_now_rows().row_count() as i32;
        let cur = tv.get_focused_tile();
        match decode_dir(text) {
            Some(Dir::Up) if n > 0 => {
                tv.set_focused_tile((cur - 1).max(0));
                return true;
            }
            Some(Dir::Down) if n > 0 => {
                tv.set_focused_tile((cur + 1).min(n - 1));
                return true;
            }
            _ => {}
        }
        if is_ok(text) && n > 0 && cur >= 0 && cur < n {
            ll.invoke_select_watching_now(cur);
            return true;
        }
        return true;
    }

    if tv.get_video_on() && tv.get_video_full() {
        let ticker = laptop.global::<crate::TickerState>();
        if ticker.get_available() && is_named_key(text, &ticker.get_key()) {
            ticker.invoke_toggle();
            return true;
        }
        if is_back(text) {
            if tv.get_hud_open() {
                tv.set_hud_open(false);
            } else {
                minimize_to_home(laptop);
            }
            return true;
        }
        if tv.get_hud_open() {
            // Tiles 8 (Ticker) and 9 (Style) are there only while the ticker covers this video.
            let last = if ticker.get_available() { 9 } else { 7 };
            let cur = tv.get_focused_tile().clamp(0, last);
            match decode_dir(text) {
                Some(Dir::Left) => {
                    tv.set_focused_tile((cur - 1).max(0));
                    return true;
                }
                Some(Dir::Right) => {
                    tv.set_focused_tile((cur + 1).min(last));
                    return true;
                }
                _ => {}
            }
            if is_ok(text) {
                let dash = laptop.global::<Dash>();
                match cur {
                    0 => dash.invoke_transport("play-pause".into()),
                    1 => {
                        dash.invoke_transport("stop".into());
                        tv.set_hud_open(false);
                        tv.set_video_full(false);
                    }
                    2 => minimize_to_home(laptop),
                    3 => dash.invoke_transport("sub".into()),
                    4 => dash.invoke_transport("audio".into()),
                    5 => laptop.global::<SleepState>().invoke_open_picker(),
                    6 => dash.invoke_transport("next-ep".into()),
                    7 => dash.invoke_transport("restart".into()),
                    8 => ticker.invoke_toggle(),
                    9 => ticker.invoke_toggle_style(),
                    _ => {}
                }
                return true;
            }
        } else if let Some(dir @ (Dir::Left | Dir::Right)) = decode_dir(text) {
            // The HUD has no -10s / +30s tiles: with it closed, ← and → jump instead.
            let dash = laptop.global::<Dash>();
            dash.invoke_transport(if dir == Dir::Left { "back" } else { "forward" }.into());
            return true;
        } else if is_ok(text) {
            tv.set_focused_tile(0);
            tv.set_hud_open(true);
            tv.invoke_overlay();
            return true;
        }
        return false;
    }

    if matches!(text, " " | "Play" | "MediaPlay" | "MediaPlayPause")
        && laptop.global::<Display>().get_dashboard_ui() == "orbit"
        && tv.get_screen() == "home" && !tv.get_bar_focused()
        && crate::orbit::home::play_recent(laptop,tv.get_focused_tile() as usize) {
        return true;
    }
    if let Some(handled) = crate::settings::handle_key(laptop, text) {
        return handled;
    }
    if let Some(handled) = dashboards::current(laptop).and_then(|d| d.key(laptop, text)) {
        return handled;
    }
    let ui = laptop.global::<Display>().get_dashboard_ui();
    let bar_focused = STATE.with_borrow(|s| s.shell.bar_focused);
    if is_back(text) {
        return go_back(laptop);
    }

    if bar_focused {
        match decode_dir(text) {
            Some(Dir::Left) => {
                STATE.with_borrow_mut(|s| s.shell.switch_tab(s.shell.prev_tab(ui.as_str())));
                sync(laptop);
                return true;
            }
            Some(Dir::Right) => {
                STATE.with_borrow_mut(|s| s.shell.switch_tab(s.shell.next_tab(ui.as_str())));
                sync(laptop);
                return true;
            }
            Some(Dir::Down) => {
                leave_bar_to_page(laptop);
                return true;
            }
            _ => {}
        }
        if is_ok(text) {
            leave_bar_to_page(laptop);
            return true;
        }
        return false;
    }

    if let Some(dir) = decode_dir(text) {
        let page = STATE.with_borrow(|s| s.shell.current().clone());
        let rects = tile_rects(laptop, &page);
        let from = STATE.with_borrow(|s| s.shell.focused_tile);
        if laptop.global::<Display>().get_dashboard_ui() == "orbit"
            && matches!(page,Page::Home | Page::Show(_) | Page::Sports) {
            let next = match page {
                Page::Home => crate::orbit::home::nav(laptop,from,dir),
                Page::Show(_) => crate::orbit::wheel::nav(laptop,from,dir),
                _ => crate::orbit::orbit_ring::nav(laptop,from,dir),
            };
            STATE.with_borrow_mut(|s| {
                if let Some(i) = next { s.shell.focused_tile = i; }
                else { s.shell.bar_focused = true; }
            });
            sync(laptop);
            return true;
        }
        if matches!(page, Page::Library)
            && laptop.global::<Display>().get_dashboard_ui() == "orbit"
            && !laptop.global::<Library>().get_browse_all()
        {
            if let Some(next_idx) = orbit_library_nav(laptop, from, dir) {
                STATE.with_borrow_mut(|s| s.shell.focused_tile = next_idx);
                sync(laptop);
                return true;
            }
            if from < 4 && dir == Dir::Up {
                STATE.with_borrow_mut(|s| s.shell.bar_focused = true);
                sync(laptop);
                return true;
            }
            return true;
        }
        if matches!(page, Page::DashboardPicker)
            && let Some(next_idx) = picker_nav_override(laptop, from, dir)
        {
            STATE.with_borrow_mut(|s| s.shell.focused_tile = next_idx);
            sync(laptop);
            return true;
        }
        if let Some(next_idx) = focus::next(&rects, from, dir) {
            if rects[next_idx].w > 0.0 {
                STATE.with_borrow_mut(|s| s.shell.focused_tile = next_idx);
                sync(laptop);
                return true;
            }
        }
        if dir == (if dashboards::menu_below(laptop) { Dir::Down } else { Dir::Up }) {
            focus_menu(laptop);
            return true;
        }
        return false;
    }

    if is_ok(text) {
        let idx = STATE.with_borrow(|s| s.shell.focused_tile);
        activate_tile(laptop, idx);
        return true;
    }

    // Physical keyboard typing when on Search
    if STATE.with_borrow(|s| s.shell.current() == &Page::Search) {
        let mut chars = text.chars();
        if let (Some(ch), None) = (chars.next(), chars.next()) {
            if ch.is_ascii_alphanumeric() || ch == ' ' {
                let w = laptop.global::<Watch>();
                let mut q = w.get_query().to_string();
                q.push(ch);
                w.set_query(q.clone().into());
                w.invoke_edited(q.into());
                return true;
            }
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use tvdash_core::{
        Command,
        config::{ClockFormat, StreamingSite, ThemeMode, Units},
    };

    use super::*;
    use crate::bridge::{self, UiConfig};

    fn test_window() -> (LaptopWindow, mpsc::Receiver<Command>) {
        i_slint_backend_testing::init_no_event_loop();
        let l = LaptopWindow::new().unwrap();
        let site = |n: &str| StreamingSite { name: n.into(), url: "https://x.example".into(), ..Default::default() };
        bridge::init(
            &l,
            UiConfig {
                tz: None,
                clock: ClockFormat::H24,
                location: String::new(),
                seconds: false,
                paths: vec![],
                units: Units::Fahrenheit,
                theme: ThemeMode::Dark,
                layout_setting: tvdash_core::LayoutSetting::Tv,
                dashboard_ui: tvdash_core::config::DashboardUi::Metro,
                metro_accent: tvdash_core::config::MetroAccent::Blue,
                cinematic_accent: tvdash_core::config::CinematicAccent::Amber,
                backdrop_motion: tvdash_core::config::BackdropMotion::Gentle,
                tv_connected: true,
                sites: ["YouTube TV", "YouTube", "Disney+", "Hulu", "Netflix"]
                    .into_iter()
                    .map(site)
                    .collect(),
                browse_sort_tv: "title_asc".into(),
                browse_sort_movies: "title_asc".into(),
            },
        );
        let (tx, rx) = mpsc::channel();
        let (utx, mut urx) = tokio::sync::mpsc::unbounded_channel();
        std::thread::spawn(move || {
            while let Some(c) = urx.blocking_recv() {
                let _ = tx.send(c);
            }
        });
        crate::callbacks::wire(&l, utx);
        init(&l, Layout::Tv);
        go_home(&l);
        (l, rx)
    }

    #[cfg(any(feature = "ui-cinematic", feature = "ui-ps5"))]
    fn click_at(l: &LaptopWindow, x: f32, y: f32) {
        use slint::platform::{PointerEventButton, WindowEvent};

        let position = slint::LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        l.window().dispatch_event(WindowEvent::PointerMoved { position });
        l.window().dispatch_event(WindowEvent::PointerPressed { position, button });
        l.window().dispatch_event(WindowEvent::PointerReleased { position, button });
    }

    #[cfg(feature = "ui-cinematic")]
    #[test]
    fn cinematic_sports_filters_use_feed_ids() {
        let (l, rx) = test_window();
        l.global::<Display>().set_dashboard_ui("cinematic".into());
        set_sports_visible(&l, true);
        let tv = l.global::<TvUi>();
        tv.set_sports_tab("competitions".into());
        l.global::<Sports>().set_choices(slint::ModelRc::new(slint::VecModel::from(vec![
            crate::SportsChoiceData { label: "College volleyball".into(), value: "college|vb".into(), ..Default::default() },
        ])));
        l.global::<Scoreboard>().set_choices(slint::ModelRc::new(slint::VecModel::from(vec![
            crate::ScoreboardChoiceData { label: "Baseball".into(), value: "mlb".into(), ..Default::default() },
        ])));
        switch_tab(&l, Tab::Sports);
        l.show().unwrap();
        l.window().set_size(slint::LogicalSize::new(1920.0, 1080.0));
        let settle = || i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(350));
        settle();
        settle();
        click_at(&l, 110.0, 992.0);
        assert!(matches!(rx.recv_timeout(Duration::from_secs(2)),
            Ok(Command::LoadSportsEvents { schedule, page: 0 }) if schedule == "college|vb"));
        tv.set_sports_tab("scoreboard".into());
        settle();
        click_at(&l, 110.0, 992.0);
        assert!(matches!(rx.recv_timeout(Duration::from_secs(2)),
            Ok(Command::LoadScoreboard { show, .. }) if show == "mlb"));
        l.hide().unwrap();
    }

    #[cfg(any(feature = "ui-cinematic", feature = "ui-ps5"))]
    #[test]
    fn top_menu_remote_and_pointer_targets_at_tv_resolutions() {
        use slint::{LogicalPosition, LogicalSize, platform::WindowEvent};

        let (l, _rx) = test_window();
        let tv = l.global::<TvUi>();
        l.show().unwrap();
        let press = |k: Key| assert!(key(&l, &SharedString::from(k)));
        let settle = || {
            for _ in 0..2 {
                i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(350));
            }
        };
        for ui in [
            #[cfg(feature = "ui-cinematic")]
            "cinematic",
            #[cfg(feature = "ui-ps5")]
            "ps5",
        ] {
            l.global::<Display>().set_dashboard_ui(ui.into());
            for height in [1080.0, 1440.0, 2160.0] {
                let scale = height / 1080.0;
                l.window().set_size(LogicalSize::new(1920.0 * scale, height));
                let click = |x: f32, y: f32| click_at(&l, x * scale, y * scale);
                for sports in [false, true] {
                    set_sports_visible(&l, sports);
                    go_home(&l);
                    // The headless backend doesn't draw frames. Hit-test the new
                    // shell before advancing time so its scale binding is live.
                    l.window().dispatch_event(WindowEvent::PointerMoved {
                        position: LogicalPosition::new(0.0, 0.0),
                    });
                    settle();
                    assert!((tv.get_u() - scale).abs() < 0.001,
                        "{ui} at {height}p, sports={sports}: scale {}", tv.get_u());
                    press(Key::UpArrow);
                    assert!(tv.get_bar_focused(), "{ui} at {height}p, sports={sports}");
                    press(Key::RightArrow);
                    if ui == "ps5" {
                        assert_eq!(tv.get_menu_focus(), 1);
                        assert_eq!(tv.get_screen(), "home");
                        press(Key::Escape);
                    } else {
                        assert_eq!(tv.get_screen(), "library");
                        press(Key::DownArrow);
                    }
                    assert!(!tv.get_bar_focused());
                    settle();
                    match ui {
                        "cinematic" => {
                            // The first label has a fixed origin even with mock font metrics.
                            click(104.0, 68.0);
                            assert_eq!(tv.get_screen(), "home");
                        }
                        "ps5" => {
                            let open_sheet = |page: &str| {
                                assert_eq!(tv.get_screen(), page);
                                click(160.0, 72.0);
                                assert!(tv.get_bar_focused(),
                                    "PS5 {page} pill at {height}p, sports={sports}, scale={}", tv.get_u());
                                // Evaluate the slide's starting position before advancing the clock.
                                l.window().dispatch_event(WindowEvent::PointerMoved {
                                    position: LogicalPosition::new(900.0 * scale, 220.0 * scale),
                                });
                                settle();
                            };
                            open_sheet("home");
                            click(1680.0, 220.0);
                            assert_eq!(tv.get_screen(), "settings", "PS5 card at {height}p, sports={sports}");
                            assert!(!tv.get_bar_focused());
                            settle();
                            open_sheet("settings");
                            click(900.0, 700.0);
                            assert!(!tv.get_bar_focused());
                            assert_eq!(tv.get_screen(), "settings");
                        }
                        _ => unreachable!(),
                    }
                }
            }
        }
        l.hide().unwrap();
    }

    #[test]
    fn ps5_sheet_keeps_page_focus_until_selection_and_closes_on_information() {
        let (l, _rx) = test_window();
        l.global::<Display>().set_dashboard_ui("ps5".into());
        let tv = l.global::<TvUi>();
        let press = |k: Key| assert!(key(&l, &SharedString::from(k)));
        hover_tile(&l, 1);
        tv.invoke_set_menu_open(true);
        press(Key::LeftArrow);
        assert_eq!(tv.get_menu_focus(), 0);
        press(Key::RightArrow);
        assert_eq!(tv.get_menu_focus(), 1);
        assert_eq!(tv.get_screen(), "home");
        press(Key::Escape);
        assert!(!tv.get_bar_focused());
        assert_eq!(tv.get_focused_tile(), 1);

        tv.invoke_set_menu_open(true);
        press(Key::RightArrow);
        press(Key::RightArrow);
        press(Key::Return);
        assert_eq!(tv.get_screen(), "info");
        assert!(!tv.get_bar_focused());
        press(Key::UpArrow);
        assert_eq!(tv.get_menu_focus(), 2);
        press(Key::Escape);
        assert_eq!(tv.get_screen(), "info");
        assert!(!tv.get_bar_focused());
        press(Key::UpArrow);
        press(Key::DownArrow);
        press(Key::DownArrow);
        assert!(!tv.get_bar_focused());
    }

    #[test]
    fn ps5_sheet_targets_the_parent_and_runs_quick_actions() {
        let (l, _rx) = test_window();
        l.global::<Display>().set_dashboard_ui("ps5".into());
        let tv = l.global::<TvUi>();
        push_movie(&l);
        tv.invoke_set_menu_open(true);
        assert_eq!(tv.get_menu_focus(), 3);
        assert!(key(&l, &SharedString::from(Key::Return)));
        assert_eq!(tv.get_screen(), "library");

        for sports in [false, true] {
            set_sports_visible(&l, sports);
            let cards = if sports { 7 } else { 6 };
            tv.invoke_set_menu_open(true);
            tv.invoke_menu_activate(cards - 1);
            assert_eq!(tv.get_screen(), "settings");
            tv.invoke_set_menu_open(true);
            assert_eq!(tv.get_menu_focus(), cards - 1);
            assert!(key(&l, &SharedString::from(Key::DownArrow)));
            assert_eq!(tv.get_menu_focus(), cards + 2);
            let old = l.global::<crate::Theme>().get_mode();
            assert!(key(&l, &SharedString::from(Key::Return)));
            assert_ne!(l.global::<crate::Theme>().get_mode(), old);
            assert!(tv.get_bar_focused());
            assert!(key(&l, &SharedString::from(Key::UpArrow)));
            assert_eq!(tv.get_menu_focus(), 2);
            tv.invoke_menu_activate(cards + 1);
            assert!(!tv.get_bar_focused());
            assert!(l.global::<SleepState>().get_picker_open());
            l.global::<SleepState>().invoke_close_picker();
        }
        tv.invoke_set_menu_open(true);
        tv.invoke_menu_activate(7);
        assert!(!tv.get_bar_focused());
        assert!(tv.get_ambient());
    }

    #[cfg(feature = "ui-metro")]
    #[test]
    fn home_arrows_tab_bar_and_service_launch() {
        let (l, rx) = test_window();
        let (tv, ms) = (l.global::<TvUi>(), l.global::<crate::MetroState>());
        assert_eq!((tv.get_screen().as_str(), ms.get_focus_id().as_str()), ("home", "now"));

        // Up from Hero focuses TabBar; Right switches to Apps, Info, then Library; Back returns to Home
        assert!(key(&l, &SharedString::from(Key::UpArrow)));
        assert!(tv.get_bar_focused());
        assert!(key(&l, &SharedString::from(Key::RightArrow)));
        assert_eq!(tv.get_screen(), "apps");
        assert!(key(&l, &SharedString::from(Key::RightArrow)));
        assert_eq!(tv.get_screen(), "info");
        assert!(key(&l, &SharedString::from(Key::RightArrow)));
        assert_eq!(tv.get_screen(), "library");
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            Command::LoadLibraryShelves { is_tv: false, .. }
        ));
        assert!(key(&l, &SharedString::from(Key::Escape)));
        assert_eq!(tv.get_screen(), "home");

        // Right from Hero lands on an app, OK opens it, and Sleep opens its picker.
        assert!(key(&l, &SharedString::from(Key::RightArrow)));
        assert!(ms.get_focus_id().starts_with("app:"), "{}", ms.get_focus_id());
        assert!(key(&l, "\n"));
        assert!(matches!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), Command::OpenSite(_)));
        ms.invoke_activate("sleep".into());
        assert!(l.global::<SleepState>().get_picker_open());
        assert!(key(&l, &SharedString::from(Key::Escape)));
        assert!(!l.global::<SleepState>().get_picker_open());
    }

    #[cfg(feature = "ui-metro")]
    #[test]
    fn search_settings_hud_and_ambient() {
        let (l, rx) = test_window();
        let tv = l.global::<TvUi>();
        let w = l.global::<Watch>();

        // Open Search from Home and type via OK + physical key
        let ms = l.global::<crate::MetroState>();
        ms.invoke_activate("search".into());
        assert_eq!(tv.get_screen(), "search");
        assert!(key(&l, "\n")); // 'A'
        assert!(key(&l, "b"));  // physical 'b'
        assert_eq!(w.get_query(), "ab");
        assert!(key(&l, &SharedString::from(Key::Escape)));
        assert_eq!(tv.get_screen(), "home");

        // Switch to Settings via Pivot and toggle 12-hour clock (Display's third row)
        ms.invoke_hover("now".into());
        assert!(key(&l, &SharedString::from(Key::UpArrow)));
        for _ in 0..5 {
            assert!(key(&l, &SharedString::from(Key::RightArrow)));
        }
        assert_eq!(tv.get_screen(), "settings");
        let st = l.global::<crate::SettingsState>();
        assert_eq!(st.get_focus_id(), "");
        assert!(key(&l, &SharedString::from(Key::DownArrow)));
        assert_eq!(st.get_focus_id(), "card:display");
        key(&l, "\n");
        assert_eq!((st.get_section().as_str(), st.get_focus_id().as_str()), ("display", "d:ui"));
        st.invoke_activate("d:time".into());
        assert!(l.global::<Display>().get_h12());
        assert_eq!(st.get_focus_id(), "d:time");

        // Full-screen video: with the HUD closed, ← / → jump -10 s / +30 s.
        tv.set_video_on(true);
        tv.set_video_full(true);
        assert!(key(&l, &SharedString::from(Key::LeftArrow)));
        assert!(key(&l, &SharedString::from(Key::RightArrow)));
        assert!(!tv.get_hud_open());
        // OK opens the HUD on Play/Pause (emits Overlay); Right -> Stop, Left -> back to Play/Pause,
        // and the row stops at From start (7) while the ticker isn't covering the video.
        assert!(key(&l, "\n"));
        assert!(tv.get_hud_open());
        assert_eq!(tv.get_focused_tile(), 0);
        assert!(key(&l, &SharedString::from(Key::RightArrow)));
        assert_eq!(tv.get_focused_tile(), 1);
        assert!(key(&l, &SharedString::from(Key::LeftArrow)));
        assert_eq!(tv.get_focused_tile(), 0);
        for _ in 0..12 {
            key(&l, &SharedString::from(Key::RightArrow));
        }
        assert_eq!(tv.get_focused_tile(), 7);
        assert!(key(&l, "\n"));
        let cmds: Vec<Command> = std::iter::from_fn(|| rx.recv_timeout(Duration::from_millis(150)).ok()).collect();
        assert!(cmds.iter().any(|c| matches!(c, Command::Seek(-10))), "expected Seek(-10) in {cmds:?}");
        assert!(cmds.iter().any(|c| matches!(c, Command::Seek(30))), "expected Seek(30) in {cmds:?}");
        assert!(cmds.iter().any(|c| matches!(c, Command::Overlay)), "expected Overlay in {cmds:?}");
        assert!(cmds.iter().any(|c| matches!(c, Command::SeekTo(0))), "expected SeekTo(0) in {cmds:?}");
        // With the ticker over the video, the row reaches Style (9), and OK there flips the style.
        l.global::<crate::TickerState>().set_available(true);
        for _ in 0..4 {
            key(&l, &SharedString::from(Key::RightArrow));
        }
        assert_eq!(tv.get_focused_tile(), 9);
        assert!(key(&l, "\n"));
        let cmds: Vec<Command> = std::iter::from_fn(|| rx.recv_timeout(Duration::from_millis(150)).ok()).collect();
        assert!(cmds.iter().any(|c| matches!(c, Command::TickerFlipStyle)), "expected TickerFlipStyle in {cmds:?}");
    }

    #[test]
    fn float_dock_by_remote() {
        let (l, _rx) = test_window();
        let tv = l.global::<TvUi>();
        let fs = l.global::<crate::FloatState>();
        STATE.with_borrow_mut(|s| s.shell = ShellState::default());
        l.global::<Display>().set_dashboard_ui("float".into());
        l.global::<SportsSettings>().set_tab_visible(false);
        sync(&l);
        let press = |k: Key| key(&l, &SharedString::from(k));
        assert_eq!((fs.get_items().row_count(), fs.get_open()), (6, false));
        assert_eq!(fs.get_focus_id(), "");

        // Home: nothing queued, so one button and the time card. Back returns to the button.
        assert_eq!(fs.get_home_buttons().row_data(0).unwrap().label, "Browse Library");
        assert_eq!(fs.get_page_focus(), "hero:play");
        press(Key::RightArrow);
        assert_eq!(fs.get_page_focus(), "card");
        press(Key::Escape);
        assert_eq!(fs.get_page_focus(), "hero:play");
        fs.invoke_hover("card".into());
        assert_eq!(fs.get_page_focus(), "card");
        key(&l, "\n");
        assert_eq!((tv.get_screen().as_str(), fs.get_page_focus().as_str()), ("info", ""));
        go_home(&l);
        sync(&l);
        press(Key::Escape);

        // ▼ from the lowest row lands on the page's own icon; Home has no shelf.
        for _ in 0..8 {
            press(Key::DownArrow);
        }
        assert_eq!((fs.get_focus_id().as_str(), fs.get_open()), ("dock:home", false));
        // ◀ ▶ move between icons without changing the page, and stop at the ends.
        press(Key::LeftArrow);
        assert_eq!(fs.get_focus_id(), "dock:home");
        press(Key::RightArrow);
        assert_eq!((fs.get_focus_id().as_str(), fs.get_shelf_section().as_str()), ("dock:apps", "apps"));
        for _ in 0..9 {
            press(Key::RightArrow);
        }
        assert_eq!((fs.get_focus_id().as_str(), tv.get_screen().as_str()), ("dock:settings", "home"));

        // Up into the shelf, along it, down to its icon.
        assert!(fs.get_open());
        press(Key::UpArrow);
        press(Key::RightArrow);
        assert_eq!((fs.get_focus_id().as_str(), fs.get_lit()), ("shelf:1", 5));
        press(Key::DownArrow);
        assert_eq!(fs.get_focus_id(), "dock:settings");
        // Back returns to the page and closes the dock.
        press(Key::Escape);
        assert_eq!((fs.get_focus_id().as_str(), fs.get_open(), tv.get_bar_focused()), ("", false, false));
        assert_eq!(tv.get_screen(), "home");

        // OK opens the page. Settings keeps its shelf there; Quit asks first, on Cancel.
        for _ in 0..8 {
            press(Key::DownArrow);
        }
        for _ in 0..6 {
            press(Key::RightArrow);
        }
        key(&l, "\n");
        assert_eq!((tv.get_screen().as_str(), fs.get_open()), ("settings", false));
        // The Dashboard UI row opens the picker page.
        let st = l.global::<crate::SettingsState>();
        assert_eq!(st.get_focus_id(), "card:display");
        key(&l, "\n");
        key(&l, "\n");
        assert_eq!(tv.get_screen(), "dashboard_picker");
        press(Key::Escape);
        assert_eq!((tv.get_screen().as_str(), st.get_focus_id().as_str()), ("settings", "d:ui"));
        focus_dock(&l);
        sync(&l);
        assert_eq!((fs.get_focus_id().as_str(), fs.get_open()), ("dock:settings", true));
        press(Key::UpArrow);
        for _ in 0..5 {
            press(Key::RightArrow);
        }
        assert_eq!(fs.get_focus_id(), "shelf:3");
        key(&l, "\n");
        assert_eq!((fs.get_quit_open(), fs.get_quit_focus()), (true, 0));
        key(&l, "\n");
        assert!(!fs.get_quit_open());

        // From a Movie page the Library icon has a shelf, and OK goes to the Library landing.
        push_movie(&l);
        focus_dock(&l);
        sync(&l);
        assert_eq!((fs.get_focus_id().as_str(), fs.get_open()), ("dock:library", true));
        key(&l, "\n");
        assert_eq!((tv.get_screen().as_str(), l.global::<Library>().get_media_tab().as_str()), ("library", "movies"));
        assert!(!l.global::<Library>().get_browse_all());
        STATE.with_borrow_mut(|s| s.shell = ShellState::default());
    }

    #[test]
    fn float_information_by_remote() {
        let (l, rx) = test_window();
        let tv = l.global::<TvUi>();
        let fs = l.global::<crate::FloatState>();
        let info = l.global::<crate::InfoState>();
        STATE.with_borrow_mut(|s| s.shell = ShellState::default());
        l.global::<Display>().set_dashboard_ui("float".into());
        let press = |k: Key| key(&l, &SharedString::from(k));

        // Nothing to focus: the dock has it, closed. ▲ stays there and Back goes Home.
        info.set_has_alert(false);
        info.set_leaf_state("idle".into());
        switch_tab(&l, Tab::Information);
        assert_eq!((fs.get_focus_id().as_str(), fs.get_open(), fs.get_page_focus().as_str()), ("dock:info", false, ""));
        press(Key::UpArrow);
        assert_eq!((tv.get_screen().as_str(), fs.get_focus_id().as_str()), ("info", "dock:info"));
        press(Key::Escape);
        assert_eq!((tv.get_screen().as_str(), fs.get_focus_id().as_str()), ("home", ""));

        // Advisory, Leaf, dock and back.
        info.set_has_alert(true);
        info.set_leaf_state("charging".into());
        switch_tab(&l, Tab::Information);
        assert_eq!((fs.get_focus_id().as_str(), fs.get_page_focus().as_str()), ("", "info:advisory"));
        press(Key::DownArrow);
        assert_eq!(fs.get_page_focus(), "info:leaf");
        while rx.try_recv().is_ok() {}
        key(&l, "\n");
        assert!(matches!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), Command::Refresh));
        // The advisory ends: focus stays on Leaf.
        info.set_has_alert(false);
        sync(&l);
        assert_eq!((fs.get_page_focus().as_str(), focused_tile()), ("info:leaf", 0));
        press(Key::DownArrow);
        assert_eq!(fs.get_focus_id(), "dock:info");
        press(Key::UpArrow);
        assert_eq!(fs.get_page_focus(), "info:leaf");
        // Unplugged: focus moves to the dock.
        info.set_leaf_state("idle".into());
        sync(&l);
        assert_eq!((fs.get_focus_id().as_str(), fs.get_page_focus().as_str()), ("dock:info", ""));
        STATE.with_borrow_mut(|s| s.shell = ShellState::default());
    }

    #[test]
    fn float_asks_for_longer_shelves() {
        let (l, rx) = test_window();
        STATE.with_borrow_mut(|s| s.shell = ShellState::default());
        let limit = || loop {
            match rx.recv_timeout(Duration::from_secs(2)).unwrap() {
                Command::LoadLibraryShelves { limit, .. } => break limit,
                _ => continue,
            }
        };
        let lib = l.global::<Library>();
        // The other dashboards keep 10.
        lib.invoke_set_media_tab("movies".into());
        assert_eq!(limit(), 10);
        // Switching to Float loads them again when Library opens, once.
        l.global::<Display>().set_dashboard_ui("float".into());
        switch_tab(&l, Tab::Library);
        assert_eq!(limit(), 60);
        sync(&l);
        assert!(!rx.try_iter().any(|c| matches!(c, Command::LoadLibraryShelves { .. })));
        STATE.with_borrow_mut(|s| s.shell = ShellState::default());
    }

    #[test]
    fn float_apps_by_remote() {
        let (l, _rx) = test_window();
        let fs = l.global::<crate::FloatState>();
        STATE.with_borrow_mut(|s| s.shell = ShellState::default());
        l.global::<Display>().set_dashboard_ui("float".into());
        let used = |ids: &[&str]| {
            let now = chrono::Utc::now().timestamp();
            let list = ids.iter().map(|id| tvdash_core::config::RecentService { id: id.to_string(), at: now - 60 });
            bridge::set_recent_services(&l, list.collect());
        };
        used(&["netflix", "hulu"]);
        switch_tab(&l, Tab::Apps);
        let press = |k: Key| key(&l, &SharedString::from(k));

        // Two cards by last use, then the rest A–Z. Only used apps have a time.
        let apps: Vec<_> = fs.get_apps().iter().map(|a| (a.id.to_string(), a.big, a.meta.to_string())).collect();
        let want = [
            ("netflix", true, "1 min ago"),
            ("hulu", true, "1 min ago"),
            ("disney-plus", false, ""),
            ("youtube", false, ""),
            ("youtube-tv", false, ""),
        ];
        assert_eq!(apps, want.map(|(id, big, meta)| (id.to_string(), big, meta.to_string())));
        assert_eq!(fs.get_page_focus(), "app:netflix");

        // ▶ stops at the end of its row; ▼ goes to the grid, then the dock.
        press(Key::RightArrow);
        press(Key::RightArrow);
        assert_eq!(fs.get_page_focus(), "app:hulu");
        // Opening another app reorders the page: focus stays on the same app.
        used(&["youtube", "netflix", "hulu"]);
        sync(&l);
        assert_eq!((fs.get_page_focus().as_str(), focused_tile()), ("app:hulu", 2));
        press(Key::DownArrow);
        assert!(!fs.get_apps().row_data(focused_tile()).unwrap().big);
        press(Key::DownArrow);
        assert_eq!((fs.get_focus_id().as_str(), fs.get_page_focus().as_str()), ("dock:apps", ""));
        press(Key::Escape);
        assert!(fs.get_page_focus().starts_with("app:"));
        fs.invoke_hover("app:youtube".into());
        assert_eq!(fs.get_page_focus(), "app:youtube");
        press(Key::Escape);
        assert_eq!(l.global::<TvUi>().get_screen(), "home");

        // Every button does something: here, on Home and on Information.
        switch_tab(&l, Tab::Apps);
        assert_eq!(crate::float::press_all(&l), 5);
        go_home(&l);
        assert_eq!(crate::float::press_all(&l), 2);
        l.global::<crate::InfoState>().set_has_alert(true);
        l.global::<crate::InfoState>().set_leaf_state("charging".into());
        switch_tab(&l, Tab::Information);
        assert_eq!(crate::float::press_all(&l), 2);
        STATE.with_borrow_mut(|s| s.shell = ShellState::default());
    }

    #[test]
    fn picker_rows_of_four_with_back_last() {
        // 4 or fewer: one row of 420 x 600 tiles, Back appended.
        let one = picker_layout(4);
        assert_eq!(one.len(), 5);
        assert!(one[..4].iter().all(|r| r.y == 330.0 && r.w == 420.0));
        // A partial second row stays left-aligned. A build has six dashboards at most.
        for count in 5..=6 {
            let tiles = picker_layout(count);
            assert_eq!(tiles.len(), count + 1);
            assert_eq!((tiles[3].y, tiles[4].y), (300.0, 652.0));
            assert_eq!(tiles[4].x, tiles[0].x);
            assert!(tiles.iter().all(|r| r.y + r.h <= 1080.0 && r.x + r.w <= 1920.0));
            assert_eq!(focus::next(&tiles, 2, Dir::Up), Some(count));
            assert_eq!(focus::next(&tiles, 3, Dir::Down), Some(count - 1));
        }
    }
}
