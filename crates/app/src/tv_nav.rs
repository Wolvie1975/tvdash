//! Focus navigation for the TV-only v2 Tile Hub (arrows + OK + Back + mouse).

use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

use slint::{ComponentHandle, Model, SharedString, platform::Key};
use tvdash_core::config::Layout;

use crate::{
    Accounts, Artwork, CollectionPageState, Dash, Display, LaptopWindow, Library, LibraryLanding, MoviePageState, Nav,
    Scoreboard, Server, ShowPageState, SiteEditor, SleepState, Sports, SportsSettings, TvUi,
    UiTheme, Watch,
    focus::{self, Dir, Rect},
    shell_tv::{Page, ShellState, Tab},
};

const KBD_KEYS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// Ambient idle starts after this long without a key on Home.
pub const AMBIENT_AFTER: Duration = Duration::from_secs(5 * 60);

struct NavRuntime {
    shell: ShellState,
    cw_scroll: f32,
    lib_scroll: f32,
    show_scroll: f32,
    col_scroll: f32,
    last_key: Instant,
    pending_collection_focus: Option<String>,
    orbit_lib_entered: bool,
    orbit_lib_subtab: Option<usize>,
    /// GNOME: when the rail last stepped a workspace (hold ▲ / ▼ steps every 300 ms, §4.6).
    gnome_last_step: Option<Instant>,
    /// GNOME Library: the item Details shows (`(browse, shelf, cell)`; browse → `(true, 0, idx)`)
    /// and its tile, so ← from Details goes back to it.
    gnome_lib_focus: Option<(bool, usize, usize)>,
    gnome_lib_tile: usize,
    /// GNOME: the page `gnome_sync` last saw, and the list rows of the section page under a
    /// Movie / Show / Collection page (restored on Back).
    gnome_page: Option<Page>,
    gnome_saved_lists: Option<(i32, i32)>,
    /// GNOME Show page: `(show, season, episodes)` last seen, to scroll to the next episode on load.
    gnome_show_seen: (String, String, usize),
    /// GNOME Collections: the poster Details shows (← from Details returns to it) and the
    /// collection last asked for.
    gnome_coll_tile: usize,
    gnome_coll_previewed: String,
    /// GNOME Sports: set once the page has opened (it starts on Scoreboard the first time).
    gnome_sports_init: bool,
    /// GNOME Sports: focus moves to the first game when it loads (after opening or switching view).
    gnome_sports_fresh: bool,
    /// GNOME: the page and its `(dash_base, rail_base)` at the last sync, so focus on the dash or
    /// rail stays on its item when the page's tile count changes (data loading in).
    gnome_bases_seen: Option<(Page, usize, usize)>,
}

thread_local! {
    static STATE: RefCell<NavRuntime> = RefCell::new(NavRuntime {
        shell: ShellState::default(),
        cw_scroll: 0.0,
        lib_scroll: 0.0,
        show_scroll: 0.0,
        col_scroll: 0.0,
        last_key: Instant::now(),
        pending_collection_focus: None,
        orbit_lib_entered: false,
        orbit_lib_subtab: None,
        gnome_last_step: None,
        gnome_lib_focus: None,
        gnome_lib_tile: 0,
        gnome_page: None,
        gnome_saved_lists: None,
        gnome_show_seen: (String::new(), String::new(), 0),
        gnome_coll_tile: 0,
        gnome_coll_previewed: String::new(),
        gnome_sports_init: false,
        gnome_sports_fresh: false,
        gnome_bases_seen: None,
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
    laptop.global::<crate::GnomeNav>().on_rail_step(move |delta| {
        if let Some(l) = weak.upgrade() {
            gnome_step_ws(&l, delta.signum(), false);
        }
    });
    let weak = laptop.as_weak();
    laptop.global::<crate::GnomeNav>().on_power_clicked(move || {
        if let Some(l) = weak.upgrade() {
            gnome_power(&l);
        }
    });
    let weak = laptop.as_weak();
    laptop.global::<crate::GnomeNav>().on_list_scroll(move |which, delta| {
        if let Some(l) = weak.upgrade() {
            gnome_list_scroll(&l, usize::from(which == 1), delta.signum());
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
        "deck" => Layout::Deck,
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
    laptop.global::<crate::DeckUi>().set_active(layout == Layout::Deck);
    let tv = laptop.global::<TvUi>();
    tv.set_focus_ticket(tv.get_focus_ticket() + 1);
    sync(laptop);
}

pub fn go_home(laptop: &LaptopWindow) {
    let tv = laptop.global::<TvUi>();
    tv.set_ambient(false);
    tv.set_video_full(false);
    STATE.with_borrow_mut(|s| {
        s.shell.bar_focused = false;
        s.shell.switch_tab(Tab::Home);
        s.shell.focused_tile = 0;
        s.cw_scroll = 0.0;
        s.last_key = Instant::now();
    });
    sync(laptop);
    tv.set_focus_ticket(tv.get_focus_ticket() + 1);
}

/// Scroll Library / Browse back to the top (e.g. after the list changes).
pub fn reset_lib_scroll(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| s.lib_scroll = 0.0);
    laptop.global::<TvUi>().set_lib_scroll(0.0);
}

pub fn go_apps(laptop: &LaptopWindow) {
    let tv = laptop.global::<TvUi>();
    tv.set_ambient(false);
    tv.set_video_full(false);
    STATE.with_borrow_mut(|s| {
        s.shell.bar_focused = false;
        s.shell.switch_tab(Tab::Apps);
        s.shell.focused_tile = 0;
        s.lib_scroll = 0.0;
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
    let left_sports = STATE.with_borrow_mut(|s| {
        s.shell.sports_hidden = !on;
        if !on && s.shell.tab == Tab::Sports {
            s.shell.bar_focused = false;
            s.shell.switch_tab(Tab::Home);
            true
        } else {
            false
        }
    });
    if left_sports {
        sync(laptop);
    }
}

pub fn tick(laptop: &LaptopWindow) {
    let cur = current(laptop);
    if (cur != Layout::Tv && cur != Layout::Deck) || crate::setup::is_active(laptop) {
        return;
    }
    let tv = laptop.global::<TvUi>();
    if tv.get_ambient() || tv.get_video_full() {
        return;
    }
    let idle = if cur == Layout::Deck {
        laptop.global::<crate::DeckNowPlaying>().get_active()
            && STATE.with_borrow(|s| s.last_key.elapsed() >= AMBIENT_AFTER)
    } else {
        STATE.with_borrow(|s| s.shell.current() == &Page::Home && s.last_key.elapsed() >= AMBIENT_AFTER)
    };
    if idle {
        tv.set_ambient(true);
        crate::bridge::start_ambient(laptop);
    }
}

pub fn push_show(laptop: &LaptopWindow) {
    let gnome = laptop.global::<Display>().get_dashboard_ui() == "gnome";
    STATE.with_borrow_mut(|s| {
        if !matches!(s.shell.current(), Page::Show(_)) {
            s.shell.push(Page::Show(String::new()));
        }
        if gnome {
            s.shell.focused_tile = 1; // Resume (tile 0 is ‹ Back)
        }
    });
    sync(laptop);
}

pub fn push_collection(laptop: &LaptopWindow) {
    let gnome = laptop.global::<Display>().get_dashboard_ui() == "gnome";
    STATE.with_borrow_mut(|s| {
        if !matches!(s.shell.current(), Page::Collection(_)) {
            s.shell.push(Page::Collection(String::new()));
        }
        if gnome {
            s.shell.focused_tile = 1; // Play (tile 0 is ‹ Collections)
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

fn blades_movie_rects(laptop: &LaptopWindow) -> Vec<Rect> {
    let mp = laptop.global::<MoviePageState>();
    let ox = 228.0;
    let oy = 24.0;
    let mut rects = vec![Rect { x: ox + 44.0, y: oy + 318.0, w: 300.0, h: 58.0 }]; // 0: Play
    let has_col = mp.get_in_collection();
    // Matches V3Movie.y-shift: 24 px below the spec's y 404 / 504 / 580; 100 up without a card.
    let y_shift = if has_col { 24.0 } else { -76.0 };
    // From start / Trailer sit at the right end of the switch row (panel 1464 wide, 44 px
    // margins: right edge at x 1420). Focus indices stay 1 and 2, right after Play.
    let switch_y = oy + 504.0 + y_shift;
    let trailer_w = 150.0;
    let from_start_w = 140.0;
    let right = ox + 1420.0;
    if mp.get_show_from_start() {
        let trailer_space = if mp.get_has_trailer() { trailer_w + 12.0 } else { 0.0 };
        rects.push(Rect { x: right - trailer_space - from_start_w, y: switch_y, w: from_start_w, h: 48.0 });
    }
    if mp.get_has_trailer() {
        rects.push(Rect { x: right - trailer_w, y: switch_y, w: trailer_w, h: 48.0 });
    }
    if has_col {
        rects.push(Rect { x: ox + 44.0, y: oy + 428.0, w: 760.0, h: 76.0 });
    }
    rects.push(Rect { x: ox + 44.0, y: switch_y, w: 160.0, h: 48.0 }); // Cast & crew
    let has_extras = mp.get_extras().row_count() > 0;
    if has_extras {
        rects.push(Rect { x: ox + 210.0, y: switch_y, w: 120.0, h: 48.0 }); // Extras
    }
    let content_y = oy + 580.0 + y_shift;
    if mp.get_tab() == "extras" && has_extras {
        for i in 0..mp.get_extras().row_count() {
            let col = (i % 3) as f32;
            let row = (i / 3) as f32;
            rects.push(Rect { x: ox + 334.0 + col * 322.0, y: content_y + row * 246.0, w: 296.0, h: 222.0 });
        }
    } else {
        for i in 0..mp.get_crew().row_count() {
            rects.push(Rect { x: ox + 44.0, y: content_y + 34.0 + i as f32 * 84.0, w: 260.0, h: 72.0 });
        }
        for i in 0..mp.get_cast().row_count() {
            let col = (i % 6) as f32;
            let row = (i / 6) as f32;
            rects.push(Rect {
                x: ox + 334.0 + col * 160.0,
                y: content_y + 34.0 + row * 288.0,
                w: 142.0,
                h: 264.0,
            });
        }
    }
    rects
}

fn ps5_movie_rects(laptop: &LaptopWindow) -> Vec<Rect> {
    let mp = laptop.global::<MoviePageState>();
    let mut rects = vec![Rect { x: 532.0, y: 462.0, w: 232.0, h: 72.0 }]; // 0: Play
    let mut bx = 780.0;
    if mp.get_show_from_start() {
        rects.push(Rect { x: bx, y: 462.0, w: 214.0, h: 72.0 });
        bx += 230.0;
    }
    if mp.get_has_trailer() {
        rects.push(Rect { x: bx, y: 462.0, w: 204.0, h: 72.0 });
    }
    if mp.get_in_collection() {
        rects.push(Rect { x: 532.0, y: 560.0, w: 540.0, h: 64.0 });
    }
    rects.push(Rect { x: 101.0, y: 775.0, w: 240.0, h: 46.0 }); // Cast & crew
    let has_extras = mp.get_extras().row_count() > 0;
    if has_extras {
        rects.push(Rect { x: 345.0, y: 775.0, w: 180.0, h: 46.0 }); // Extras
    }
    if mp.get_tab() == "extras" && has_extras {
        for i in 0..mp.get_extras().row_count() {
            let col = (i % 5) as f32;
            let row = (i / 5) as f32;
            rects.push(Rect { x: 96.0 + col * 350.0, y: 846.0 + row * 262.0, w: 328.0, h: 184.0 });
        }
    } else {
        for i in 0..mp.get_cast().row_count() {
            let col = (i % 8) as f32;
            let row = (i / 8) as f32;
            rects.push(Rect { x: 96.0 + col * 222.0, y: 846.0 + row * 300.0, w: 200.0, h: 200.0 });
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
        let crew_n = if laptop.global::<Display>().get_dashboard_ui() == "ps5" {
            0
        } else {
            mp.get_crew().row_count()
        };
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
    let ui = laptop.global::<Display>().get_dashboard_ui();
    if ui == "paper" {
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
        if idx == cur {
            mp.invoke_set_tab("extras".into());
            return;
        }
        cur += 1;
        let rel = idx.saturating_sub(cur);
        if mp.get_tab() == "extras" {
            if let Some(ex) = mp.get_extras().row_data(rel) {
                mp.invoke_play_extra(ex.key);
            }
        } else if let Some(p) = mp.get_cast().row_data(rel) {
            mp.invoke_search_person(p.name);
        }
        return;
    }
    let is_orbit = ui == "orbit";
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
    if is_orbit {
        if idx == cur {
            mp.invoke_toggle_watched();
            return;
        }
        cur += 1;
    }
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
        let crew_n = if laptop.global::<Display>().get_dashboard_ui() == "ps5" {
            0
        } else {
            mp.get_crew().row_count()
        };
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
        s.show_scroll = 0.0;
        if !matches!(s.shell.current(), Page::Movie) {
            s.shell.push(Page::Movie);
        }
        // GNOME opens on Resume / Play (tile 0 is ‹ Back).
        s.shell.focused_tile = usize::from(laptop.global::<Display>().get_dashboard_ui() == "gnome");
    });
    laptop.global::<TvUi>().set_show_scroll(0.0);
    sync(laptop);
}

pub fn push_search_results(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| {
        if !matches!(s.shell.current(), Page::Search) {
            s.shell.push(Page::Search);
        }
        s.shell.focused_tile = 39;
    });
    sync(laptop);
}

pub fn open_collection_from_movie(laptop: &LaptopWindow, movie_key: String) {
    STATE.with_borrow_mut(|s| {
        s.pending_collection_focus = Some(movie_key);
        if !matches!(s.shell.current(), Page::Collection(_)) {
            s.shell.push(Page::Collection(String::new()));
        }
    });
    sync(laptop);
}

pub fn on_collection_loaded(laptop: &LaptopWindow) {
    let target = STATE.with_borrow_mut(|s| s.pending_collection_focus.take());
    let Some(movie_key) = target else { return };
    let gnome = laptop.global::<Display>().get_dashboard_ui() == "gnome";
    let col = laptop.global::<CollectionPageState>();
    let items = col.get_items();
    for i in 0..items.row_count() {
        if let Some(row) = items.row_data(i)
            && row.rating_key.as_str() == movie_key
        {
            STATE.with_borrow_mut(|s| {
                if matches!(s.shell.current(), Page::Collection(_)) {
                    // GNOME: 0 ‹ Collections, 1 Play, then the movies.
                    s.shell.focused_tile = if gnome { 2 } else { 1 } + i;
                }
            });
            sync(laptop);
            break;
        }
    }
}

pub fn focus_movie_tab(laptop: &LaptopWindow, _tab: &str) {
    let mp = laptop.global::<MoviePageState>();
    let is_orbit = laptop.global::<Display>().get_dashboard_ui() == "orbit";
    let first = 2
        + usize::from(mp.get_show_from_start())
        + usize::from(mp.get_has_trailer())
        + usize::from(is_orbit)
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
    let mut r: Vec<Rect> = (0..tvdash_core::config::ScreensaverConfig::FACES.len())
        .map(|i| Rect { x: 160.0 + i as f32 * 410.0, y: 400.0, w: 370.0, h: 290.0 })
        .collect();
    // Tile 4: Back button
    r.push(Rect { x: 160.0, y: 740.0, w: 220.0, h: 64.0 });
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

/// After a face is chosen: back to Settings › Display, focus on the row (Classic/Blades).
pub fn close_clock_face_picker(laptop: &LaptopWindow) {
    let ui = laptop.global::<Display>().get_dashboard_ui();
    STATE.with_borrow_mut(|s| {
        if matches!(s.shell.current(), Page::ClockFacePicker) {
            s.shell.back();
        }
        if ui == "metro" || ui == "blades" {
            s.shell.focused_tile = 22;
        }
    });
    sync(laptop);
}

pub fn open_settings_display_focused_on_picker(laptop: &LaptopWindow) {
    laptop.global::<TvUi>().set_settings_tab("display".into());
    let picker_tile = match tvdash_core::config::DashboardUi::parse(&laptop.global::<Display>().get_dashboard_ui()) {
        tvdash_core::config::DashboardUi::Metro => 0,
        tvdash_core::config::DashboardUi::Blades => 13,
        tvdash_core::config::DashboardUi::Ps5 => 0,
        // Orbit's Settings focus table only covers the left-rail categories (0 = Display).
        tvdash_core::config::DashboardUi::Orbit => 0,
        tvdash_core::config::DashboardUi::Float => 0,
        tvdash_core::config::DashboardUi::Paper => 0,
        // GNOME Settings: 0 = the Dashboard UI pill (§7).
        tvdash_core::config::DashboardUi::Gnome => 0,
        tvdash_core::config::DashboardUi::River => 0,
    };
    STATE.with_borrow_mut(|s| {
        s.shell.switch_tab(Tab::Settings);
        s.shell.focused_tile = picker_tile; // "Dashboard UI" row in each UI's Settings › Display
    });
    sync(laptop);
}

pub fn sync(laptop: &LaptopWindow) {
    let tv = laptop.global::<TvUi>();
    STATE.with_borrow_mut(|s| {
        let rects = tile_rects(laptop, s.shell.current());
        if !rects.is_empty() && s.shell.focused_tile >= rects.len() {
            s.shell.focused_tile = 0;
        }
        if let Some(&r) = rects.get(s.shell.focused_tile) {
            match s.shell.current() {
                Page::Library => {
                    let lib = laptop.global::<Library>();
                    let browse = lib.get_browse_all();
                    if browse && s.shell.focused_tile >= 32 {
                        let vert = Rect { x: r.y - 256.0, y: 0.0, w: r.h, h: r.w };
                        s.lib_scroll = focus::panorama_scroll(vert, s.lib_scroll, 748.0, 16.0);
                    } else if browse {
                        s.lib_scroll = 0.0;
                    }
                }
                Page::Apps => {
                    let n = laptop.global::<crate::AppsPage>().get_apps().row_count();
                    if s.shell.focused_tile < n {
                        let vert = Rect { x: r.y - 124.0, y: 0.0, w: r.h, h: r.w };
                        s.lib_scroll = focus::panorama_scroll(vert, s.lib_scroll, 824.0, 16.0);
                    }
                }
                Page::Collections => {
                    s.lib_scroll = if laptop.global::<Display>().get_dashboard_ui() == "metro" {
                        // collections.slint: grid viewport y 272 → 1022 (750), first row at 280.
                        let vert = Rect { x: r.y - 272.0, y: 0.0, w: r.h, h: r.w };
                        focus::panorama_scroll(vert, s.lib_scroll, 750.0, 8.0)
                    } else {
                        let vert = Rect { x: r.y - 180.0, y: 0.0, w: r.h, h: r.w };
                        focus::panorama_scroll(vert, s.lib_scroll, 824.0, 16.0)
                    };
                }
                Page::Movie => {
                    let rects = tile_rects(laptop, &Page::Movie);
                    let mp = laptop.global::<MoviePageState>();
                    let content_base = 2
                        + usize::from(mp.get_show_from_start())
                        + usize::from(mp.get_has_trailer())
                        + usize::from(mp.get_in_collection())
                        + usize::from(mp.get_extras().row_count() > 0);
                    let crew_n = if mp.get_tab() == "cast" && laptop.global::<Display>().get_dashboard_ui() != "ps5" {
                        mp.get_crew().row_count()
                    } else {
                        0
                    };
                    let grid_base = content_base + crew_n;
                    if s.shell.focused_tile < grid_base {
                        s.show_scroll = 0.0;
                    } else if let Some(r) = rects.get(s.shell.focused_tile) {
                        let rel_y = r.y - 700.0;
                        let max_scroll = (rects.last().map(|l| l.y + l.h - 1020.0).unwrap_or(0.0)).max(0.0);
                        if rel_y < s.show_scroll {
                            s.show_scroll = rel_y.max(0.0);
                        } else if rel_y + r.h > s.show_scroll + 820.0 {
                            s.show_scroll = (rel_y + r.h - 820.0).clamp(0.0, max_scroll);
                        }
                    }
                    laptop.global::<TvUi>().set_show_scroll(s.show_scroll);
                }
                // GNOME numbers its Show tiles differently (gnome_sync sets the focused episode).
                Page::Show(_) if laptop.global::<Display>().get_dashboard_ui() != "gnome" => {
                    let show = laptop.global::<ShowPageState>();
                    let season_n = show.get_seasons().row_count();
                    let grid_base = 2 + season_n;
                    if s.shell.focused_tile >= grid_base {
                        let ep_idx = s.shell.focused_tile - grid_base;
                        if let Some(ep) = show.get_episodes().row_data(ep_idx) {
                            show.set_focused_episode(ep);
                        }
                    }
                }
                Page::Collection(_) if laptop.global::<Display>().get_dashboard_ui() == "metro" => {
                    // collection.slint: list viewport y 204 → 1014 (810); tiles 0..=2 are buttons.
                    s.col_scroll = if s.shell.focused_tile >= 3 {
                        let vert = Rect { x: r.y - 204.0, y: 0.0, w: r.h, h: r.w };
                        focus::panorama_scroll(vert, s.col_scroll, 810.0, 6.0)
                    } else {
                        0.0
                    };
                }
                Page::Collection(_) if s.shell.focused_tile >= 1 => {
                    let vert = Rect { x: r.y - 180.0, y: 0.0, w: r.h, h: r.w };
                    s.col_scroll = focus::panorama_scroll(vert, s.col_scroll, 824.0, 16.0);
                }
                Page::Collection(_) => {
                    s.col_scroll = 0.0;
                }
                Page::Sports if laptop.global::<Display>().get_dashboard_ui() != "gnome" => {
                    if laptop.global::<Display>().get_dashboard_ui() == "paper"
                        && tv.get_sports_tab() != "competitions"
                    {
                        let sb = laptop.global::<Scoreboard>();
                        if sb.get_groups().row_count() == 0 && !sb.get_loading() && sb.get_error().is_empty() {
                            sb.invoke_load(sb.get_day(), sb.get_show(), sb.get_final_only());
                        }
                    } else {
                        let sp = laptop.global::<Sports>();
                        if sp.get_rows().row_count() == 0 && !sp.get_loading() && sp.get_error().is_empty() {
                            sp.invoke_load(sp.get_schedule(), 0);
                        }
                    }
                    if laptop.global::<Display>().get_dashboard_ui() == "metro" && tv.get_sports_tab() == "scoreboard" {
                        // sports.slint columns: viewport y 360 → 1020 (660); tiles 7.. are cards.
                        s.lib_scroll = if s.shell.focused_tile >= 7 {
                            let vert = Rect { x: r.y - 360.0, y: 0.0, w: r.h, h: r.w };
                            focus::panorama_scroll(vert, s.lib_scroll, 660.0, 8.0)
                        } else {
                            0.0
                        };
                    }
                }
                Page::Settings if tv.get_settings_tab() == "sites" => {
                    if s.shell.focused_tile > SETTINGS_FIRST {
                        let vert = Rect { x: r.y - 244.0, y: 0.0, w: r.h, h: r.w };
                        s.lib_scroll = focus::panorama_scroll(vert, s.lib_scroll, 836.0, 16.0);
                    } else {
                        s.lib_scroll = 0.0;
                    }
                }
                Page::Settings
                    if tv.get_settings_tab() == "accounts"
                        && laptop.global::<Display>().get_dashboard_ui() == "metro" =>
                {
                    // settings.slint accounts panel: content from y 224, 780 px viewport.
                    if s.shell.focused_tile >= SETTINGS_FIRST {
                        let vert = Rect { x: r.y - 224.0, y: 0.0, w: r.h, h: r.w };
                        s.lib_scroll = focus::panorama_scroll(vert, s.lib_scroll, 780.0, 16.0);
                    } else {
                        s.lib_scroll = 0.0;
                    }
                }
                _ => {}
            }
        }
        s.cw_scroll = 0.0;
        let keep_settings_scroll = matches!(s.shell.current(), Page::Settings)
            && (tv.get_settings_tab() == "sites"
                || (tv.get_settings_tab() == "accounts" && laptop.global::<Display>().get_dashboard_ui() == "metro"));
        if !matches!(s.shell.current(), Page::Apps | Page::Library | Page::Collections | Page::Sports) && !keep_settings_scroll {
            s.lib_scroll = 0.0;
        }
        if !matches!(s.shell.current(), Page::Show(_)) {
            s.show_scroll = 0.0;
        }
        if !matches!(s.shell.current(), Page::Collection(_)) {
            s.col_scroll = 0.0;
        }
        tv.set_active_tab(s.shell.tab as i32);
        tv.set_bar_focused(s.shell.bar_focused);
        tv.set_screen(page_name(s.shell.current()).into());
        tv.set_focused_tile(s.shell.focused_tile as i32);
        tv.set_cw_scroll(s.cw_scroll);
        tv.set_lib_scroll(s.lib_scroll);
        tv.set_show_scroll(s.show_scroll);
        tv.set_col_scroll(s.col_scroll);
        tv.set_hint_text(hint_for(s.shell.current()).into());
    });
    if tv.get_screen() == "library" {
        crate::bridge::ensure_library_loaded(laptop);
        let lib = laptop.global::<Library>();
        // GNOME: gnome_sync → gnome_library_follow_focus drives Details (its tiles start at 3).
        if !lib.get_browse_all() && laptop.global::<Display>().get_dashboard_ui() != "gnome" {
            let tile = tv.get_focused_tile();
            if tile >= 4 {
                laptop.global::<LibraryLanding>().invoke_focus_changed(tile);
            }
        }
    }
    if tv.get_screen() == "collections" {
        crate::bridge::ensure_collections_loaded(laptop);
    }
    if laptop.global::<Display>().get_dashboard_ui() == "gnome" {
        gnome_sync(laptop);
    }
    if laptop.global::<Display>().get_dashboard_ui() == "river" {
        crate::river::sync(laptop);
    }
}

// ---- GNOME (docs/gnome/gnome-build-spec.md) ----
//
// Every section page's tiles come first, then the dash (left), then the workspace rail (right):
// `0..page_n` page · `page_n..rail_base` dash · `rail_base..` rail thumbnails, top to bottom.
// Slint gets the two bases through `GnomeNav` (see gnome_sync).

/// Rail order (§4.3); Sports only while its tab is shown.
fn gnome_rail_tabs(shell: &ShellState) -> Vec<Tab> {
    [Tab::Home, Tab::Apps, Tab::Information, Tab::Library, Tab::Collections, Tab::Sports, Tab::Settings]
        .into_iter()
        .filter(|t| shell.tab_shown(*t))
        .collect()
}

/// The workspace on screen: Movie and Show belong to Library, the Collection page to Collections (§0).
fn gnome_ws_tab(shell: &ShellState) -> Tab {
    match shell.current() {
        Page::Movie | Page::Show(_) => Tab::Library,
        Page::Collection(_) => Tab::Collections,
        _ => shell.tab,
    }
}

fn gnome_is_chrome_page(page: &Page) -> bool {
    !matches!(page, Page::DashboardPicker | Page::QuickSwitchPicker | Page::ClockFacePicker)
}

/// Each page's own focus tiles. Pages are filled in as they are built.
fn gnome_page_rects(laptop: &LaptopWindow, page: &Page) -> Vec<Rect> {
    match page {
        Page::Home => gnome_home_rects(&gnome_home_layout(laptop)),
        Page::Apps => {
            let nav = laptop.global::<crate::GnomeNav>();
            gnome_apps_rects(
                laptop.global::<crate::AppsPage>().get_apps().row_count(),
                nav.get_list_first().max(0) as usize,
                nav.get_recent_apps().row_count(),
            )
        }
        Page::Library => gnome_library_rects(&gnome_library_layout(laptop)),
        Page::Movie => gnome_movie_rects(&gnome_movie_layout(laptop)),
        Page::Show(_) => gnome_show_rects(&gnome_show_layout(laptop)),
        Page::Collections => gnome_colls_rects(&gnome_colls_layout(laptop)),
        Page::Collection(_) => gnome_coll_rects(&gnome_coll_layout(laptop)),
        Page::Sports => gnome_sports_rects(&gnome_sports_layout(laptop)),
        Page::Settings => gnome_settings_rects(&gnome_settings_layout(laptop)),
        // Check now, pinned to the bottom of the Leaf window (gnome/info.slint).
        Page::Information if laptop.global::<crate::InfoState>().get_leaf_state() != "off" => {
            vec![Rect { x: 916.0, y: 954.0, w: 190.0, h: 54.0 }]
        }
        // Search is removed in GNOME for now (§6.10).
        _ => Vec::new(),
    }
}

/// Apps A–Z rows on screen at once (gnome/apps.slint `visible-rows`).
const GNOME_APPS_VISIBLE: usize = 10;

/// Apps (§6.1): A–Z rows `0..n` (from `first`, GNOME_APPS_VISIBLE at a time), then Open and up to
/// three Recent rows when there is a last-used app (`recent` = the dash's apps, last used first).
/// Rows out of view, past the one just above and below, get an empty rect far away, so arrows
/// never land on them (gnome_key treats an empty rect as a dead end).
fn gnome_apps_rects(n: usize, first: usize, recent: usize) -> Vec<Rect> {
    let mut rects: Vec<Rect> = (0..n)
        .map(|i| {
            let k = i as f32 - first as f32;
            if k < -1.0 || k > GNOME_APPS_VISIBLE as f32 {
                let y = if k < 0.0 { -100_000.0 } else { 100_000.0 };
                Rect { x: 184.0, y, w: 0.0, h: 0.0 }
            } else {
                Rect { x: 184.0, y: 168.0 + k * 84.0, w: 792.0, h: 84.0 }
            }
        })
        .collect();
    if recent > 0 {
        rects.push(Rect { x: 1048.0, y: 448.0, w: 132.0, h: 54.0 }); // Open
        for j in 0..(recent - 1).min(3) {
            rects.push(Rect { x: 1040.0, y: 578.0 + j as f32 * 80.0, w: 528.0, h: 80.0 });
        }
    }
    rects
}

/// Apps: → from the list goes to Open; ← from the right column back to the list's top visible row.
fn gnome_apps_nav(n: usize, first: usize, has_last: bool, from: usize, dir: Dir) -> Option<usize> {
    match dir {
        Dir::Right if has_last && from < n => Some(n),
        Dir::Left if n > 0 && from >= n => Some(first.min(n - 1)),
        _ => None,
    }
}

/// The first visible row that keeps the focused row (if focus is in the list) in view.
fn gnome_list_first(rows: usize, first: usize, focused_row: Option<usize>, visible: usize) -> usize {
    let max_first = rows.saturating_sub(visible);
    let mut first = first.min(max_first);
    if let Some(r) = focused_row.filter(|r| *r < rows) {
        if r < first {
            first = r;
        } else if r >= first + visible {
            first = r + 1 - visible;
        }
    }
    first
}

/// A page's scrolling list (`GnomeNav.list-first` counts its rows): Apps A–Z, Browse all results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GnomeList {
    /// Tile of the first item.
    base: usize,
    items: usize,
    per_row: usize,
    /// Rows kept fully in view.
    visible: usize,
}

impl GnomeList {
    fn rows(&self) -> usize {
        self.items.div_ceil(self.per_row)
    }
    fn row_of(&self, tile: usize) -> Option<usize> {
        (tile >= self.base && tile < self.base + self.items).then(|| (tile - self.base) / self.per_row)
    }
}

/// A page's list `which` (0 → `GnomeNav.list-first`, 1 → `list2-first`).
fn gnome_list(laptop: &LaptopWindow, page: &Page, which: usize) -> Option<GnomeList> {
    match (page, which) {
        (Page::Apps, 0) => Some(GnomeList {
            base: 0,
            items: laptop.global::<crate::AppsPage>().get_apps().row_count(),
            per_row: 1,
            visible: GNOME_APPS_VISIBLE,
        }),
        (Page::Library, 0) if laptop.global::<Library>().get_browse_all() => Some(GnomeList {
            base: GNOME_BROWSE_BASE,
            items: laptop.global::<crate::Browse>().get_items().row_count(),
            per_row: 5,
            visible: GNOME_BROWSE_VISIBLE,
        }),
        (Page::Movie, _) => {
            let l = gnome_movie_layout(laptop);
            Some(if which == 0 {
                GnomeList { base: l.people_base(), items: l.people, per_row: 1, visible: GNOME_MOVIE_ROWS }
            } else {
                GnomeList { base: l.extras_base(), items: l.extras, per_row: 1, visible: GNOME_MOVIE_ROWS }
            })
        }
        (Page::Collections, _) => {
            let l = gnome_colls_layout(laptop);
            Some(if which == 0 {
                GnomeList { base: 0, items: l.n, per_row: 4, visible: GNOME_COLLS_VISIBLE }
            } else {
                GnomeList { base: l.rows_base(), items: l.movies, per_row: 1, visible: GNOME_COLLS_MOVIES }
            })
        }
        (Page::Settings, 0) => gnome_settings_layout(laptop).list(),
        (Page::Sports, _) => {
            let l = gnome_sports_layout(laptop);
            let rows = l.list_rows();
            Some(match (l.comp, which) {
                (true, 0) => GnomeList { base: l.games_base(), items: l.games, per_row: 1, visible: GNOME_SPORTS_ROWS_FULL },
                (true, _) => return None,
                (false, 0) => GnomeList { base: l.live_base(), items: l.live, per_row: GNOME_SPORTS_LIVE_ROW, visible: 1 },
                (false, 1) => GnomeList { base: l.upcoming_base(), items: l.upcoming, per_row: 1, visible: rows },
                (false, _) => GnomeList { base: l.final_base(), items: l.finals, per_row: 1, visible: rows },
            })
        }
        (Page::Show(_), _) => {
            let l = gnome_show_layout(laptop);
            Some(if which == 0 {
                GnomeList { base: l.ep_base(), items: l.episodes, per_row: 1, visible: GNOME_EPISODE_ROWS }
            } else {
                GnomeList { base: l.season_base(), items: l.seasons, per_row: 2, visible: GNOME_SEASON_ROWS }
            })
        }
        _ => None,
    }
}

fn gnome_list_first_of(nav: &crate::GnomeNav, which: usize) -> usize {
    (match which {
        0 => nav.get_list_first(),
        1 => nav.get_list2_first(),
        _ => nav.get_list3_first(),
    })
    .max(0) as usize
}

fn gnome_set_list_first(nav: &crate::GnomeNav, which: usize, first: usize) {
    match which {
        0 => nav.set_list_first(first as i32),
        1 => nav.set_list2_first(first as i32),
        _ => nav.set_list3_first(first as i32),
    }
}

/// The wheel over a page list: scroll a row, pulling a focused item along so it stays in view.
fn gnome_list_scroll(laptop: &LaptopWindow, which: usize, delta: i32) {
    if laptop.global::<Display>().get_dashboard_ui() != "gnome" {
        return;
    }
    let page = STATE.with_borrow(|s| s.shell.current().clone());
    if matches!(page, Page::Collection(_)) {
        return gnome_coll_scroll(laptop, delta);
    }
    let Some(list) = gnome_list(laptop, &page, which) else { return };
    let nav = laptop.global::<crate::GnomeNav>();
    let max_first = list.rows().saturating_sub(list.visible) as i32;
    let first = (gnome_list_first_of(&nav, which) as i32 + delta).clamp(0, max_first) as usize;
    gnome_set_list_first(&nav, which, first);
    STATE.with_borrow_mut(|s| {
        let tile = s.shell.focused_tile;
        if let Some(r) = list.row_of(tile) {
            let r2 = r.clamp(first, first + list.visible - 1);
            let moved = list.base + r2 * list.per_row + (tile - list.base) % list.per_row;
            s.shell.focused_tile = moved.min(list.base + list.items - 1);
        }
    });
    sync(laptop);
}

/// Browse all: first result tile (after ‹ Library, the two segments and 28 letters).
const GNOME_BROWSE_BASE: usize = 31;
/// Browse all result rows kept fully in view (a fourth shows in part).
const GNOME_BROWSE_VISIBLE: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum GnomeLibBtn {
    /// Resume / Play / Play S1 · E1.
    Play,
    FromStart,
    /// Movie page / Show page.
    Page,
}

/// GNOME Library (§6.3) or Browse all (§6.4) tiles; mirrors gnome/library.slint.
struct GnomeLibLayout {
    browse: bool,
    /// Posters per shelf (Library).
    counts: [usize; 3],
    /// Results (Browse all).
    results: usize,
    buttons: Vec<GnomeLibBtn>,
    /// First visible result row (Browse all).
    first: usize,
}

impl GnomeLibLayout {
    fn poster_base(&self, shelf: usize) -> usize {
        3 + self.counts[..shelf].iter().sum::<usize>()
    }
    fn see_base(&self) -> usize {
        3 + self.counts.iter().sum::<usize>()
    }
    fn btn_base(&self) -> usize {
        if self.browse { GNOME_BROWSE_BASE + self.results } else { self.see_base() + 3 }
    }
    /// `(shelf, cell)` of a poster tile.
    fn poster_at(&self, idx: usize) -> Option<(usize, usize)> {
        if self.browse {
            return None;
        }
        (0..3).find_map(|s| {
            let b = self.poster_base(s);
            (idx >= b && idx < b + self.counts[s]).then(|| (s, idx - b))
        })
    }
    fn result_at(&self, idx: usize) -> Option<usize> {
        (self.browse && idx >= GNOME_BROWSE_BASE && idx < GNOME_BROWSE_BASE + self.results)
            .then(|| idx - GNOME_BROWSE_BASE)
    }
}

fn gnome_library_layout(laptop: &LaptopWindow) -> GnomeLibLayout {
    let lib = laptop.global::<Library>();
    let ll = laptop.global::<LibraryLanding>();
    let browse = lib.get_browse_all();
    let focus = ll.get_focus();
    let mut buttons = Vec::new();
    if !focus.rating_key.is_empty() {
        buttons.push(GnomeLibBtn::Play);
        if !browse && lib.get_media_tab() != "tv" && focus.play_label == "Resume" {
            buttons.push(GnomeLibBtn::FromStart);
        }
        buttons.push(GnomeLibBtn::Page);
    }
    GnomeLibLayout {
        browse,
        counts: [
            ll.get_shelf1().row_count().min(6),
            ll.get_shelf2().row_count().min(6),
            ll.get_shelf3().row_count().min(6),
        ],
        results: laptop.global::<crate::Browse>().get_items().row_count(),
        buttons,
        first: laptop.global::<crate::GnomeNav>().get_list_first().max(0) as usize,
    }
}

/// Absolute rects (content origin 160, 80). Library: shelves window 900 wide (64 px headerbar),
/// Details 516 at x 1076. Browse: A–Z 208, results 812 at x 384, Details 380 at x 1212.
fn gnome_library_rects(l: &GnomeLibLayout) -> Vec<Rect> {
    let far = |x: f32, y: f32| Rect { x, y, w: 0.0, h: 0.0 };
    let mut rects = Vec::new();
    if !l.browse {
        rects.push(Rect { x: 441.0, y: 90.0, w: 94.0, h: 44.0 }); // Movies
        rects.push(Rect { x: 541.0, y: 90.0, w: 116.0, h: 44.0 }); // TV Series
        rects.push(Rect { x: 663.0, y: 90.0, w: 116.0, h: 44.0 }); // Browse all
        for (s, n) in l.counts.iter().enumerate() {
            for i in 0..*n {
                rects.push(Rect { x: 185.0 + i as f32 * 144.0, y: 196.0 + s as f32 * 290.0, w: 130.0, h: 195.0 });
            }
        }
        for (s, n) in l.counts.iter().enumerate() {
            let y = 156.0 + s as f32 * 290.0;
            rects.push(if *n > 0 { Rect { x: 935.0, y, w: 100.0, h: 36.0 } } else { far(935.0, -100_000.0) });
        }
        let from_start = l.buttons.contains(&GnomeLibBtn::FromStart);
        for b in &l.buttons {
            rects.push(match b {
                GnomeLibBtn::Play => Rect { x: 1100.0, y: 886.0, w: 468.0, h: 54.0 },
                GnomeLibBtn::FromStart => Rect { x: 1100.0, y: 954.0, w: 150.0, h: 54.0 },
                GnomeLibBtn::Page => {
                    Rect { x: if from_start { 1274.0 } else { 1100.0 }, y: 954.0, w: 170.0, h: 54.0 }
                }
            });
        }
    } else {
        rects.push(Rect { x: 396.0, y: 90.0, w: 130.0, h: 44.0 }); // ‹ Library
        rects.push(Rect { x: 977.0, y: 88.0, w: 91.0, h: 48.0 }); // Movies
        rects.push(Rect { x: 1072.0, y: 88.0, w: 108.0, h: 48.0 }); // TV Series
        for i in 0..28 {
            rects.push(Rect { x: 176.0 + (i % 2) as f32 * 92.0, y: 148.0 + (i / 2) as f32 * 60.0, w: 84.0, h: 54.0 });
        }
        for i in 0..l.results {
            let k = (i / 5) as f32 - l.first as f32;
            rects.push(if !(-1.0..=GNOME_BROWSE_VISIBLE as f32).contains(&k) {
                far(398.0, if k < 0.0 { -100_000.0 } else { 100_000.0 })
            } else {
                Rect { x: 398.0 + (i % 5) as f32 * 160.0, y: 164.0 + k * 262.0, w: 144.0, h: 216.0 }
            });
        }
        for (j, _) in l.buttons.iter().enumerate() {
            rects.push(Rect { x: 1236.0, y: 886.0 + j as f32 * 68.0, w: 332.0, h: 54.0 });
        }
    }
    rects
}

/// Library / Browse moves the spatial map gets wrong. `back_to` = the tile Details shows.
fn gnome_library_nav(l: &GnomeLibLayout, from: usize, dir: Dir, back_to: usize, letter: usize) -> Option<usize> {
    let btn = l.btn_base();
    let on_buttons = from >= btn && from < btn + l.buttons.len();
    if on_buttons && dir == Dir::Left {
        let valid = if l.browse { l.result_at(back_to).is_some() } else { l.poster_at(back_to).is_some() };
        return Some(if valid { back_to } else if l.browse { GNOME_BROWSE_BASE + 5 * l.first } else { 3 });
    }
    if !l.browse {
        // → from a shelf's last poster goes to Details.
        if dir == Dir::Right
            && !l.buttons.is_empty()
            && let Some((s, c)) = l.poster_at(from)
            && c + 1 == l.counts[s]
        {
            return Some(btn);
        }
        return None;
    }
    match dir {
        // ← from the first results column goes to the current letter.
        Dir::Left if l.result_at(from).is_some_and(|i| i % 5 == 0) => Some(3 + letter.min(27)),
        // → from the letters goes to the first visible result.
        Dir::Right if (3..GNOME_BROWSE_BASE).contains(&from) && (from - 3) % 2 == 1 && l.results > 0 => {
            Some(GNOME_BROWSE_BASE + (5 * l.first).min(l.results - 1))
        }
        _ => None,
    }
}

/// Details follows the focused poster / result (hover or keys). The bridge call is deferred: sync
/// can run while the bridge's own state is borrowed.
fn gnome_library_follow_focus(laptop: &LaptopWindow, focused: usize) {
    let l = gnome_library_layout(laptop);
    let target = if l.browse {
        l.result_at(focused).map(|i| (true, 0, i))
    } else {
        l.poster_at(focused).map(|(s, c)| (false, s, c))
    };
    let Some(target) = target else { return };
    let changed = STATE.with_borrow_mut(|s| {
        s.gnome_lib_tile = focused;
        let changed = s.gnome_lib_focus != Some(target);
        s.gnome_lib_focus = Some(target);
        changed
    });
    if !changed {
        return;
    }
    let weak = laptop.as_weak();
    slint::Timer::single_shot(Duration::ZERO, move || {
        let Some(l) = weak.upgrade() else { return };
        match target {
            (true, _, i) => crate::bridge::library::gnome_focus_browse(&l, i),
            (false, s, c) => crate::bridge::library::gnome_focus_shelf(&l, s, c),
        }
        l.global::<crate::GnomeNav>().set_focus_progress(crate::bridge::library::focused_progress());
    });
}

/// Library opens on Movies shelves every time (§6.3).
fn gnome_library_reset(laptop: &LaptopWindow) {
    let lib = laptop.global::<Library>();
    if lib.get_browse_all() {
        lib.invoke_set_browse_all(false);
    }
    if lib.get_media_tab() != "movies" {
        lib.invoke_set_media_tab("movies".into());
    }
    STATE.with_borrow_mut(|s| s.gnome_lib_focus = None);
}

fn gnome_open_browse(laptop: &LaptopWindow) {
    let lib = laptop.global::<Library>();
    laptop.global::<crate::GnomeNav>().set_list_first(0);
    lib.invoke_set_browse_all(true);
    let letter = laptop.global::<crate::Browse>().get_letter().max(0) as usize;
    STATE.with_borrow_mut(|s| {
        s.gnome_lib_focus = None;
        s.shell.focused_tile = 3 + letter.min(27);
    });
    sync(laptop);
}

fn gnome_activate_library(laptop: &LaptopWindow, idx: usize) {
    let l = gnome_library_layout(laptop);
    let lib = laptop.global::<Library>();
    let tv = lib.get_media_tab() == "tv";
    let key = laptop.global::<LibraryLanding>().get_focus().rating_key;
    let open_page = |key: slint::SharedString| {
        if tv {
            lib.invoke_open_show(key);
        } else {
            lib.invoke_open_movie(key);
        }
    };
    if let Some(b) = idx.checked_sub(l.btn_base()).and_then(|j| l.buttons.get(j)) {
        match b {
            GnomeLibBtn::Play => lib.invoke_play_key(key, true),
            GnomeLibBtn::FromStart => lib.invoke_play_key(key, false),
            GnomeLibBtn::Page => open_page(key),
        }
        return;
    }
    let tab = |t: &str| {
        STATE.with_borrow_mut(|s| s.gnome_lib_focus = None);
        laptop.global::<crate::GnomeNav>().set_list_first(0);
        if lib.get_media_tab() != t {
            lib.invoke_set_media_tab(t.into());
        }
    };
    if !l.browse {
        match idx {
            0 => tab("movies"),
            1 => tab("tv"),
            2 => return gnome_open_browse(laptop),
            _ => {
                let ll = laptop.global::<LibraryLanding>();
                if let Some((s, c)) = l.poster_at(idx) {
                    let key = match s {
                        0 => ll.get_shelf1().row_data(c).map(|t| t.rating_key),
                        1 => ll.get_shelf2().row_data(c).map(|t| t.rating_key),
                        _ => ll.get_shelf3().row_data(c).map(|t| t.rating_key),
                    };
                    if let Some(key) = key {
                        open_page(key);
                    }
                } else if (l.see_base()..l.see_base() + 3).contains(&idx) {
                    // See all: the whole library, A–Z (the shelves themselves have no full list).
                    return gnome_open_browse(laptop);
                }
            }
        }
    } else {
        match idx {
            0 => return gnome_close_browse(laptop),
            1 => tab("movies"),
            2 => tab("tv"),
            3..GNOME_BROWSE_BASE => {
                STATE.with_borrow_mut(|s| s.gnome_lib_focus = None);
                laptop.global::<crate::GnomeNav>().set_list_first(0);
                laptop.global::<crate::Browse>().invoke_set_letter((idx - 3) as i32);
            }
            _ => {
                if let Some(item) = l.result_at(idx).and_then(|i| laptop.global::<crate::Browse>().get_items().row_data(i))
                {
                    laptop.global::<crate::Browse>().invoke_activate(item.key);
                }
            }
        }
    }
    sync(laptop);
}

/// ‹ Library / Back in Browse all: back to the shelves, on the Browse all switcher button.
fn gnome_close_browse(laptop: &LaptopWindow) {
    laptop.global::<Library>().invoke_set_browse_all(false);
    STATE.with_borrow_mut(|s| {
        s.gnome_lib_focus = None;
        s.shell.focused_tile = 2;
    });
    sync(laptop);
}

fn gnome_activate_apps(laptop: &LaptopWindow, idx: usize) {
    let apps = laptop.global::<crate::AppsPage>().get_apps();
    let n = apps.row_count();
    let id = if idx < n {
        apps.row_data(idx).map(|a| a.id)
    } else {
        laptop.global::<crate::GnomeNav>().get_recent_apps().row_data(idx - n).map(|r| r.app.id)
    };
    if let Some(id) = id {
        laptop.global::<crate::HomeState>().invoke_launch_app(id);
    }
}

/// A What's On button on GNOME Home.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum GnomeHero {
    /// Resume / Play / Open.
    Play,
    FromStart,
    /// Show page / Movie page.
    Page,
}

/// GNOME Home's tiles (§5), in tile order: the What's On buttons, Up next rows, Information.
/// Mirrors gnome/home.slint.
struct GnomeHomeLayout {
    hero: Vec<GnomeHero>,
    up_n: usize,
}

impl GnomeHomeLayout {
    fn up_base(&self) -> usize {
        self.hero.len()
    }
    fn info_idx(&self) -> usize {
        self.hero.len() + self.up_n
    }
}

fn gnome_home_layout(laptop: &LaptopWindow) -> GnomeHomeLayout {
    let hs = laptop.global::<crate::HomeState>();
    let wo = hs.get_whats_on();
    let mut hero = Vec::new();
    if wo.has_item {
        hero.push(GnomeHero::Play);
        if !wo.is_app && wo.progress > 0.0 {
            hero.push(GnomeHero::FromStart);
        }
        if !wo.is_app && !laptop.global::<crate::GnomeNav>().get_hero_page().is_empty() {
            hero.push(GnomeHero::Page);
        }
    }
    GnomeHomeLayout { hero, up_n: hs.get_up_next().row_count().min(4) }
}

/// Content origin (160, 80): What's On 840 × 972, Up next 576 × 560 at x+856, Information
/// 576 × 396 below it. Button widths are approximate (they size to their labels).
fn gnome_home_rects(l: &GnomeHomeLayout) -> Vec<Rect> {
    let mut rects = Vec::new();
    let mut x = 204.0;
    for b in &l.hero {
        let w = if *b == GnomeHero::Play { 136.0 } else { 164.0 };
        rects.push(Rect { x, y: 954.0, w, h: 54.0 });
        x += w + 14.0;
    }
    for i in 0..l.up_n {
        rects.push(Rect { x: 1024.0, y: 156.0 + i as f32 * 112.0, w: 560.0, h: 104.0 });
    }
    rects.push(Rect { x: 1016.0, y: 656.0, w: 576.0, h: 396.0 });
    rects
}

/// Home's hand-wired moves: → from the last button reaches the first Up next row (they sit far
/// apart), ← from the right column returns to the primary button.
fn gnome_home_nav(l: &GnomeHomeLayout, from: usize, dir: Dir) -> Option<usize> {
    let hero_n = l.hero.len();
    match dir {
        Dir::Right if hero_n > 0 && from + 1 == hero_n => Some(if l.up_n > 0 { l.up_base() } else { l.info_idx() }),
        Dir::Left if hero_n > 0 && from >= hero_n && from <= l.info_idx() => Some(0),
        _ => None,
    }
}

fn gnome_activate_home(laptop: &LaptopWindow, idx: usize) {
    let l = gnome_home_layout(laptop);
    let hs = laptop.global::<crate::HomeState>();
    if let Some(b) = l.hero.get(idx) {
        match b {
            GnomeHero::Play => hs.invoke_activate_hero(),
            GnomeHero::FromStart => laptop.global::<Dash>().invoke_transport("restart".into()),
            GnomeHero::Page => {
                if let Some(item) = crate::bridge::hero_item() {
                    let lib = laptop.global::<Library>();
                    if laptop.global::<crate::GnomeNav>().get_hero_page() == "movie" {
                        lib.invoke_open_movie(item.id.into());
                    } else {
                        lib.invoke_open_show(item.id.into());
                    }
                }
            }
        }
    } else if idx < l.info_idx() {
        if let Some(card) = hs.get_up_next().row_data(idx - l.up_base()) {
            hs.invoke_activate_up_next(card.key);
        }
    } else if idx == l.info_idx() {
        gnome_switch_to(laptop, Tab::Information, None);
    }
}

/// A Movie / Show title-block button (§6.5–6.6).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum GnomeDetailBtn {
    /// Resume / Play.
    Play,
    /// Movie: From start. Show: From S1 · E1.
    FromStart,
    Trailer,
}

/// ‹ Back, the dark pill at the content's top-left (Movie, Show, Collection page).
const GNOME_BACK_RECT: Rect = Rect { x: 184.0, y: 104.0, w: 110.0, h: 48.0 };
/// Rows of each Movie sheet list on screen at once (gnome/movie.slint).
const GNOME_MOVIE_ROWS: usize = 5;
/// Show page: season-grid rows and episode rows on screen at once (gnome/show.slint).
const GNOME_SEASON_ROWS: usize = 3;
const GNOME_EPISODE_ROWS: usize = 7;

/// `r` moved to list row `row` when `first` is the top visible row. Rows past the one just above
/// or below the view get an empty rect far away, so arrows never land on them.
fn gnome_slot(r: Rect, row: usize, first: usize, visible: usize, pitch: f32) -> Rect {
    let k = row as f32 - first as f32;
    if k < -1.0 || k > visible as f32 {
        Rect { y: if k < 0.0 { -100_000.0 } else { 100_000.0 }, w: 0.0, h: 0.0, ..r }
    } else {
        Rect { y: r.y + k * pitch, ..r }
    }
}

/// Title-block buttons from x 184 (approximate widths: they size to their labels).
fn gnome_detail_button_rects(buttons: &[GnomeDetailBtn], y: f32, play_w: f32, from_w: f32) -> Vec<Rect> {
    let mut x = 184.0;
    buttons
        .iter()
        .map(|b| {
            let w = match b {
                GnomeDetailBtn::Play => play_w,
                GnomeDetailBtn::FromStart => from_w,
                GnomeDetailBtn::Trailer => 130.0,
            };
            let r = Rect { x, y, w, h: 54.0 };
            x += w + 14.0;
            r
        })
        .collect()
}

/// GNOME Movie page tiles (§6.5), mirroring gnome/movie.slint: 0 ‹ Back · buttons · Cast & crew
/// rows (list 0) · Trailer & extras rows (list 1) · the Collection card.
struct GnomeMovieLayout {
    buttons: Vec<GnomeDetailBtn>,
    people: usize,
    extras: usize,
    collection: bool,
    first: usize,
    first2: usize,
}

impl GnomeMovieLayout {
    fn people_base(&self) -> usize {
        1 + self.buttons.len()
    }
    fn extras_base(&self) -> usize {
        self.people_base() + self.people
    }
    fn card_idx(&self) -> usize {
        self.extras_base() + self.extras
    }
    /// The first visible row of the leftmost sheet column that has one.
    fn sheet_entry(&self) -> Option<usize> {
        if self.people > 0 {
            Some(self.people_base() + self.first.min(self.people - 1))
        } else if self.extras > 0 {
            Some(self.extras_base() + self.first2.min(self.extras - 1))
        } else {
            self.collection.then(|| self.card_idx())
        }
    }
}

fn gnome_movie_layout(laptop: &LaptopWindow) -> GnomeMovieLayout {
    let mp = laptop.global::<MoviePageState>();
    let nav = laptop.global::<crate::GnomeNav>();
    let mut buttons = vec![GnomeDetailBtn::Play];
    if mp.get_show_from_start() {
        buttons.push(GnomeDetailBtn::FromStart);
    }
    if mp.get_has_trailer() {
        buttons.push(GnomeDetailBtn::Trailer);
    }
    GnomeMovieLayout {
        buttons,
        people: mp.get_crew().row_count() + mp.get_cast().row_count(),
        extras: mp.get_extras().row_count(),
        collection: mp.get_in_collection(),
        first: gnome_list_first_of(&nav, 0),
        first2: gnome_list_first_of(&nav, 1),
    }
}

/// Buttons at y 466; the sheet (y 612) has columns 1fr | 1fr | 360 from x 188, gap 24, with list
/// rows (h 62) from y 682. Without a collection the two lists share the width.
fn gnome_movie_rects(l: &GnomeMovieLayout) -> Vec<Rect> {
    let mut rects = vec![GNOME_BACK_RECT];
    rects.extend(gnome_detail_button_rects(&l.buttons, 466.0, 150.0, 160.0));
    let (w, bx) = if l.collection { (484.0, 696.0) } else { (676.0, 888.0) };
    for i in 0..l.people {
        rects.push(gnome_slot(Rect { x: 188.0, y: 682.0, w, h: 62.0 }, i, l.first, GNOME_MOVIE_ROWS, 62.0));
    }
    for i in 0..l.extras {
        rects.push(gnome_slot(Rect { x: bx, y: 682.0, w, h: 62.0 }, i, l.first2, GNOME_MOVIE_ROWS, 62.0));
    }
    if l.collection {
        rects.push(Rect { x: 1204.0, y: 682.0, w: 360.0, h: 342.0 });
    }
    rects
}

/// Movie: ‹ Back → Resume; ↑ from the buttons → ‹ Back; ↓ from the buttons → the sheet's first
/// column; ↑ from a list's top row or the card → Resume; ← from the card → the extras.
fn gnome_movie_nav(l: &GnomeMovieLayout, from: usize, dir: Dir) -> Option<usize> {
    let nb = l.buttons.len();
    let in_people = (l.people_base()..l.extras_base()).contains(&from);
    let in_extras = (l.extras_base()..l.card_idx()).contains(&from);
    let on_card = l.collection && from == l.card_idx();
    match dir {
        Dir::Down | Dir::Right if from == 0 => Some(1),
        Dir::Up if (1..=nb).contains(&from) => Some(0),
        Dir::Down if (1..=nb).contains(&from) => l.sheet_entry(),
        Dir::Up if on_card => Some(1),
        Dir::Up if in_people && from == l.people_base() => Some(1),
        Dir::Up if in_extras && from == l.extras_base() => Some(1),
        Dir::Left if on_card && l.extras > 0 => Some(l.extras_base() + l.first2.min(l.extras - 1)),
        Dir::Left if on_card && l.people > 0 => Some(l.people_base() + l.first.min(l.people - 1)),
        Dir::Left if in_extras && l.people > 0 => {
            let k = (from - l.extras_base()).saturating_sub(l.first2);
            Some(l.people_base() + (l.first + k).min(l.people - 1))
        }
        Dir::Right if in_people && l.extras > 0 => {
            let k = (from - l.people_base()).saturating_sub(l.first);
            Some(l.extras_base() + (l.first2 + k).min(l.extras - 1))
        }
        Dir::Right if (in_people || in_extras) && l.collection => Some(l.card_idx()),
        _ => None,
    }
}

fn gnome_activate_movie(laptop: &LaptopWindow, idx: usize) {
    let l = gnome_movie_layout(laptop);
    let mp = laptop.global::<MoviePageState>();
    if idx == 0 {
        go_back(laptop);
    } else if let Some(b) = l.buttons.get(idx - 1) {
        match b {
            GnomeDetailBtn::Play => mp.invoke_play(),
            GnomeDetailBtn::FromStart => mp.invoke_play_from_start(),
            GnomeDetailBtn::Trailer => mp.invoke_play_trailer(),
        }
    } else if (l.extras_base()..l.card_idx()).contains(&idx) {
        if let Some(ex) = mp.get_extras().row_data(idx - l.extras_base()) {
            mp.invoke_play_extra(ex.key);
        }
    } else if l.collection && idx == l.card_idx() {
        mp.invoke_open_collection();
    }
    // Cast & crew rows do nothing: Search is removed for now (§6.10).
}

/// GNOME Show page tiles (§6.6), mirroring gnome/show.slint: 0 ‹ Back · buttons · season grid
/// (list 1, two across) · episode rows (list 0).
struct GnomeShowLayout {
    buttons: Vec<GnomeDetailBtn>,
    seasons: usize,
    episodes: usize,
    /// First visible episode row / season-grid row.
    first: usize,
    first2: usize,
    /// The up-next episode's row and the selected season, when listed.
    up_next: Option<usize>,
    selected: Option<usize>,
}

impl GnomeShowLayout {
    fn season_base(&self) -> usize {
        1 + self.buttons.len()
    }
    fn ep_base(&self) -> usize {
        self.season_base() + self.seasons
    }
    fn first_visible_ep(&self) -> Option<usize> {
        (self.episodes > 0).then(|| self.ep_base() + self.first.min(self.episodes - 1))
    }
}

fn gnome_show_layout(laptop: &LaptopWindow) -> GnomeShowLayout {
    let sp = laptop.global::<ShowPageState>();
    let nav = laptop.global::<crate::GnomeNav>();
    let mut buttons = vec![GnomeDetailBtn::Play];
    let label = sp.get_up_next_label();
    if !label.is_empty() && label != "S1 · E1" {
        buttons.push(GnomeDetailBtn::FromStart);
    }
    if sp.get_has_trailer() {
        buttons.push(GnomeDetailBtn::Trailer);
    }
    let eps = sp.get_episodes();
    let seasons = sp.get_seasons();
    let up_key = sp.get_up_next_key();
    let sel = sp.get_selected_season();
    GnomeShowLayout {
        buttons,
        seasons: seasons.row_count(),
        episodes: eps.row_count(),
        first: gnome_list_first_of(&nav, 0),
        first2: gnome_list_first_of(&nav, 1),
        up_next: (0..eps.row_count()).find(|&i| eps.row_data(i).is_some_and(|e| e.rating_key == up_key)),
        selected: (0..seasons.row_count()).find(|&i| seasons.row_data(i).is_some_and(|t| t.rating_key == sel)),
    }
}

/// Buttons at y 418; the sheet (y 532) holds the season grid (64 × 96 posters, two across, from
/// x 188, rows 136 apart from y 602) and the episode rows (x 362, h 54 from y 602).
fn gnome_show_rects(l: &GnomeShowLayout) -> Vec<Rect> {
    let mut rects = vec![GNOME_BACK_RECT];
    rects.extend(gnome_detail_button_rects(&l.buttons, 418.0, 210.0, 180.0));
    for i in 0..l.seasons {
        let r = Rect { x: 188.0 + (i % 2) as f32 * 78.0, y: 602.0, w: 64.0, h: 96.0 };
        rects.push(gnome_slot(r, i / 2, l.first2, GNOME_SEASON_ROWS, 136.0));
    }
    for i in 0..l.episodes {
        rects.push(gnome_slot(Rect { x: 362.0, y: 602.0, w: 798.0, h: 54.0 }, i, l.first, GNOME_EPISODE_ROWS, 54.0));
    }
    rects
}

/// Show: ‹ Back → Resume; ↓ from the buttons → the next episode; ← from an episode → the selected
/// season; → from the grid's right column → the episodes; ↑ from the top rows → Resume.
fn gnome_show_nav(l: &GnomeShowLayout, from: usize, dir: Dir) -> Option<usize> {
    let nb = l.buttons.len();
    let season = (l.season_base()..l.ep_base()).contains(&from).then(|| from - l.season_base());
    let ep = (from >= l.ep_base() && from < l.ep_base() + l.episodes).then(|| from - l.ep_base());
    let visible_season = |i: usize| {
        let row = i / 2;
        (row >= l.first2 && row < l.first2 + GNOME_SEASON_ROWS).then(|| l.season_base() + i)
    };
    match dir {
        Dir::Down | Dir::Right if from == 0 => Some(1),
        Dir::Up if (1..=nb).contains(&from) => Some(0),
        Dir::Down if (1..=nb).contains(&from) => l
            .up_next
            .map(|i| l.ep_base() + i)
            .or_else(|| l.first_visible_ep())
            .or_else(|| (l.seasons > 0).then(|| l.season_base())),
        Dir::Up if season.is_some_and(|i| i < 2) || ep == Some(0) => Some(1),
        Dir::Left if ep.is_some() && l.seasons > 0 => {
            l.selected.and_then(visible_season).or_else(|| Some(l.season_base() + (l.first2 * 2).min(l.seasons - 1)))
        }
        Dir::Right if season.is_some_and(|i| i % 2 == 1 || i + 1 == l.seasons) => l.first_visible_ep(),
        _ => None,
    }
}

fn gnome_activate_show(laptop: &LaptopWindow, idx: usize) {
    let l = gnome_show_layout(laptop);
    let sp = laptop.global::<ShowPageState>();
    if idx == 0 {
        go_back(laptop);
    } else if let Some(b) = l.buttons.get(idx - 1) {
        match b {
            GnomeDetailBtn::Play => sp.invoke_play_episode(sp.get_up_next_key(), sp.get_can_resume()),
            GnomeDetailBtn::FromStart => sp.invoke_play_first(),
            GnomeDetailBtn::Trailer => sp.invoke_play_trailer(),
        }
    } else if idx < l.ep_base() {
        if let Some(t) = sp.get_seasons().row_data(idx - l.season_base())
            && t.rating_key != sp.get_selected_season()
        {
            sp.invoke_select_season(t.rating_key);
        }
    } else if let Some(ep) = sp.get_episodes().row_data(idx - l.ep_base()) {
        sp.invoke_play_episode(ep.rating_key, ep.can_resume);
    }
}

/// Collections grid rows kept fully in view, and Details' movie rows on screen at once.
const GNOME_COLLS_VISIBLE: usize = 3;
const GNOME_COLLS_MOVIES: usize = 10;

/// GNOME Collections tiles (§6.7), mirroring gnome/collections.slint: posters `0..n` (4 across,
/// list 0) · Open collection · Details' movie rows (list 1). Nothing at all without collections.
struct GnomeCollsLayout {
    n: usize,
    movies: usize,
    first: usize,
    first2: usize,
}

impl GnomeCollsLayout {
    fn open_idx(&self) -> usize {
        self.n
    }
    fn rows_base(&self) -> usize {
        self.n + 1
    }
}

fn gnome_colls_layout(laptop: &LaptopWindow) -> GnomeCollsLayout {
    let nav = laptop.global::<crate::GnomeNav>();
    let cp = laptop.global::<CollectionPageState>();
    let n = laptop.global::<Library>().get_collections().row_count();
    GnomeCollsLayout {
        n,
        movies: if n > 0 && !cp.get_loading() { cp.get_items().row_count() } else { 0 },
        first: gnome_list_first_of(&nav, 0),
        first2: gnome_list_first_of(&nav, 1),
    }
}

/// Posters 170 × 255 from (225, 160), 200 apart across and 296 down; Open collection and the
/// movie rows (h 52 from y 462) in Details at x 1100.
fn gnome_colls_rects(l: &GnomeCollsLayout) -> Vec<Rect> {
    let mut rects: Vec<Rect> = (0..l.n)
        .map(|i| {
            let r = Rect { x: 225.0 + (i % 4) as f32 * 200.0, y: 160.0, w: 170.0, h: 255.0 };
            gnome_slot(r, i / 4, l.first, GNOME_COLLS_VISIBLE, 296.0)
        })
        .collect();
    if l.n > 0 {
        rects.push(Rect { x: 1100.0, y: 386.0, w: 468.0, h: 54.0 });
        for j in 0..l.movies {
            let r = Rect { x: 1100.0, y: 462.0, w: 468.0, h: 52.0 };
            rects.push(gnome_slot(r, j, l.first2, GNOME_COLLS_MOVIES, 52.0));
        }
    }
    rects
}

/// Collections: → from the grid's right edge → Open collection; ← from Details → the poster it
/// shows; ↓ from Open → the movie list; ↑ from the list's first row → Open.
fn gnome_colls_nav(l: &GnomeCollsLayout, from: usize, dir: Dir, back_to: usize) -> Option<usize> {
    if l.n == 0 {
        return None;
    }
    let open = l.open_idx();
    let in_grid = from < l.n;
    let row = (from >= l.rows_base() && from < l.rows_base() + l.movies).then(|| from - l.rows_base());
    match dir {
        Dir::Right if in_grid && (from % 4 == 3 || from + 1 == l.n) => Some(open),
        Dir::Left if from == open || row.is_some() => Some(back_to.min(l.n - 1)),
        Dir::Down if from == open && l.movies > 0 => Some(l.rows_base() + l.first2.min(l.movies - 1)),
        Dir::Up if row == Some(0) => Some(open),
        _ => None,
    }
}

/// Details follows the focused poster: load that collection after a short pause, so arrowing
/// across the grid doesn't load every collection on the way.
fn gnome_colls_follow_focus(laptop: &LaptopWindow, focused: usize) {
    let cols = laptop.global::<Library>().get_collections();
    let Some(card) = cols.row_data(focused) else { return };
    laptop.global::<crate::GnomeNav>().set_coll_sel(focused as i32);
    let key = card.rating_key.to_string();
    let cp = laptop.global::<CollectionPageState>();
    let asked = STATE.with_borrow_mut(|s| {
        s.gnome_coll_tile = focused;
        std::mem::replace(&mut s.gnome_coll_previewed, key.clone()) == key
    });
    if cp.get_rating_key() == key.as_str() || (asked && cp.get_loading()) {
        return;
    }
    let weak = laptop.as_weak();
    slint::Timer::single_shot(Duration::from_millis(250), move || {
        let Some(l) = weak.upgrade() else { return };
        let still = STATE.with_borrow(|s| s.gnome_coll_previewed == key && matches!(s.shell.current(), Page::Collections));
        if still {
            l.global::<crate::GnomeNav>().invoke_preview_collection(key.into());
        }
    });
}

fn gnome_activate_colls(laptop: &LaptopWindow, idx: usize) {
    let l = gnome_colls_layout(laptop);
    let lib = laptop.global::<Library>();
    let cols = lib.get_collections();
    if idx < l.n {
        if let Some(c) = cols.row_data(idx) {
            lib.invoke_open_collection(c.rating_key);
        }
    } else if l.n > 0 && idx == l.open_idx() {
        let sel = STATE.with_borrow(|s| s.gnome_coll_tile);
        if let Some(c) = cols.row_data(sel.min(l.n - 1)) {
            lib.invoke_open_collection(c.rating_key);
        }
    } else if let Some(m) = laptop.global::<CollectionPageState>().get_items().row_data(idx - l.rows_base()) {
        lib.invoke_open_movie(m.rating_key);
    }
}

/// Sports filter pills shown (fixed 150 wide from x 160, 10 apart: gnome/sports.slint).
const GNOME_SPORTS_PILLS: usize = 7;
/// Live widgets: 3 across, one row on screen (464 × 260, 20 apart, rows 280 apart).
const GNOME_SPORTS_LIVE_ROW: usize = 3;
/// List rows (h 64) on screen: Upcoming / Final under the live row, else the full height;
/// Competitions' schedule.
const GNOME_SPORTS_ROWS_LIVE: usize = 8;
const GNOME_SPORTS_ROWS_FULL: usize = 12;

/// GNOME Sports tiles (§6.9), mirroring gnome/sports.slint: filter pills · Scoreboard ·
/// Competitions · then Scoreboard's live widgets (list 0), Upcoming rows (list 1) and Final rows
/// (list 2), or Competitions' schedule rows (list 0).
struct GnomeSportsLayout {
    comp: bool,
    pills: usize,
    live: usize,
    upcoming: usize,
    finals: usize,
    games: usize,
    first: [usize; 3],
}

impl GnomeSportsLayout {
    fn seg_base(&self) -> usize {
        self.pills
    }
    fn live_base(&self) -> usize {
        self.pills + 2
    }
    fn upcoming_base(&self) -> usize {
        self.live_base() + self.live
    }
    fn final_base(&self) -> usize {
        self.upcoming_base() + self.upcoming
    }
    fn games_base(&self) -> usize {
        self.pills + 2
    }
    /// Top of the Upcoming / Final widgets: under the live row, or at the top.
    fn lists_y(&self) -> f32 {
        if self.live > 0 { 436.0 } else { 152.0 }
    }
    fn list_rows(&self) -> usize {
        if self.live > 0 { GNOME_SPORTS_ROWS_LIVE } else { GNOME_SPORTS_ROWS_FULL }
    }
    /// The page's first content tile (focus lands here): first live widget, else the first
    /// upcoming / final / schedule row, else the first pill.
    fn start(&self) -> usize {
        if self.comp {
            return if self.games > 0 { self.games_base() } else { 0 };
        }
        if self.live + self.upcoming + self.finals > 0 { self.live_base() } else { 0 }
    }
}

fn gnome_sports_layout(laptop: &LaptopWindow) -> GnomeSportsLayout {
    let nav = laptop.global::<crate::GnomeNav>();
    let comp = laptop.global::<TvUi>().get_sports_tab() == "competitions";
    let sb = laptop.global::<Scoreboard>();
    let sp = laptop.global::<Sports>();
    let pills = if comp { sp.get_choices().row_count() } else { sb.get_choices().row_count() };
    GnomeSportsLayout {
        comp,
        pills: pills.min(GNOME_SPORTS_PILLS),
        live: if comp { 0 } else { sb.get_live_cards().row_count() },
        upcoming: if comp { 0 } else { sb.get_upcoming_cards().row_count() },
        finals: if comp { 0 } else { sb.get_final_cards().row_count() },
        games: if comp { sp.get_games().row_count() } else { 0 },
        first: [gnome_list_first_of(&nav, 0), gnome_list_first_of(&nav, 1), gnome_list_first_of(&nav, 2)],
    }
}

fn gnome_sports_rects(l: &GnomeSportsLayout) -> Vec<Rect> {
    let mut rects: Vec<Rect> =
        (0..l.pills).map(|i| Rect { x: 160.0 + i as f32 * 160.0, y: 80.0, w: 150.0, h: 48.0 }).collect();
    // Scoreboard | Competitions, right-aligned (label widths approximate).
    rects.push(Rect { x: 1314.0, y: 84.0, w: 130.0, h: 40.0 });
    rects.push(Rect { x: 1448.0, y: 84.0, w: 140.0, h: 40.0 });
    if l.comp {
        for j in 0..l.games {
            let r = Rect { x: 176.0, y: 216.0, w: 1400.0, h: 64.0 };
            rects.push(gnome_slot(r, j, l.first[0], GNOME_SPORTS_ROWS_FULL, 64.0));
        }
        return rects;
    }
    for i in 0..l.live {
        let r = Rect { x: 160.0 + (i % GNOME_SPORTS_LIVE_ROW) as f32 * 484.0, y: 152.0, w: 464.0, h: 260.0 };
        rects.push(gnome_slot(r, i / GNOME_SPORTS_LIVE_ROW, l.first[0], 1, 280.0));
    }
    let y = l.lists_y() + 64.0;
    for j in 0..l.upcoming {
        rects.push(gnome_slot(Rect { x: 176.0, y, w: 672.0, h: 64.0 }, j, l.first[1], l.list_rows(), 64.0));
    }
    for j in 0..l.finals {
        rects.push(gnome_slot(Rect { x: 904.0, y, w: 672.0, h: 64.0 }, j, l.first[2], l.list_rows(), 64.0));
    }
    rects
}

/// ↓ from the top row: the first visible row of what sits under it (None: nothing there).
fn gnome_sports_enter(l: &GnomeSportsLayout) -> Option<usize> {
    if l.start() < l.live_base() {
        return None;
    }
    if l.comp {
        return Some(l.games_base() + l.first[0].min(l.games - 1));
    }
    if l.live > 0 {
        let row = l.first[0] * GNOME_SPORTS_LIVE_ROW;
        return Some(l.live_base() + row.min(l.live - 1));
    }
    Some(if l.upcoming > 0 {
        l.upcoming_base() + l.first[1].min(l.upcoming - 1)
    } else {
        l.final_base() + l.first[2].min(l.finals - 1)
    })
}

/// Sports: ↓ from the top row → the first content tile; Competitions pages at the list's ends
/// (↓ on the last row loads the next page, ↑ on the first row the previous one).
fn gnome_sports_nav(laptop: &LaptopWindow, l: &GnomeSportsLayout, from: usize, dir: Dir) -> Option<usize> {
    let top = from < l.live_base();
    if dir == Dir::Down && top {
        return gnome_sports_enter(l);
    }
    if l.comp && !top {
        let sp = laptop.global::<Sports>();
        let j = from - l.games_base();
        if dir == Dir::Down && j + 1 == l.games && sp.get_page() + 1 < sp.get_total_pages() && !sp.get_loading() {
            sp.invoke_load(sp.get_schedule(), sp.get_page() + 1);
            laptop.global::<crate::GnomeNav>().set_list_first(0);
            return Some(l.games_base());
        }
        if dir == Dir::Up && j == 0 && sp.get_page() > 0 && !sp.get_loading() {
            sp.invoke_load(sp.get_schedule(), sp.get_page() - 1);
            laptop.global::<crate::GnomeNav>().set_list_first(0);
            return Some(l.games_base());
        }
    }
    None
}

/// Show `tab` ("scoreboard" / "competitions"), loading it if it has nothing yet.
fn gnome_sports_show(laptop: &LaptopWindow, tab: &str) {
    let tv = laptop.global::<TvUi>();
    if tv.get_sports_tab() != tab {
        tv.set_sports_tab(tab.into());
        STATE.with_borrow_mut(|s| s.gnome_sports_fresh = true);
        let nav = laptop.global::<crate::GnomeNav>();
        nav.set_list_first(0);
        nav.set_list2_first(0);
        nav.set_list3_first(0);
    nav.set_settings_window("".into());
    laptop.global::<TvUi>().set_confirm_quit(false);
    }
    gnome_sports_ensure_loaded(laptop);
}

/// Load the shown view once. Every reply carries its filter choices, so no choices = never
/// loaded (an empty schedule or game day must not load again on every sync).
fn gnome_sports_ensure_loaded(laptop: &LaptopWindow) {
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

fn gnome_activate_sports(laptop: &LaptopWindow, idx: usize) {
    let l = gnome_sports_layout(laptop);
    let sb = laptop.global::<Scoreboard>();
    let sp = laptop.global::<Sports>();
    if idx < l.pills {
        if l.comp {
            if let Some(ch) = sp.get_choices().row_data(idx) {
                laptop.global::<crate::GnomeNav>().set_list_first(0);
                sp.invoke_load(ch.value, 0);
            }
        } else if let Some(ch) = sb.get_choices().row_data(idx) {
            sb.invoke_set_filter(ch.value);
        }
        return;
    }
    if idx < l.live_base() {
        let tab = if idx == l.seg_base() { "scoreboard" } else { "competitions" };
        gnome_sports_show(laptop, tab);
        sync(laptop);
        return;
    }
    if l.comp {
        if let Some(g) = sp.get_games().row_data(idx - l.games_base())
            && !g.url.is_empty()
        {
            sp.invoke_open_url(g.matchup, g.url);
        }
        return;
    }
    let card = if idx < l.upcoming_base() {
        sb.get_live_cards().row_data(idx - l.live_base())
    } else if idx < l.final_base() {
        sb.get_upcoming_cards().row_data(idx - l.upcoming_base())
    } else {
        sb.get_final_cards().row_data(idx - l.final_base())
    };
    if let Some(c) = card
        && !c.game_url.is_empty()
    {
        sb.invoke_open_url(format!("{} vs {}", c.away.full, c.home.full).into(), c.game_url);
    }
}

/// GNOME Settings windows, in More settings order (tiles 9.. on the panel).
const GNOME_SETTINGS_WINDOWS: [&str; 6] = ["accounts", "sites", "sports", "server", "diagnostics", "changelog"];
/// Panel: power 0 · Display pills 1–7 · Preview 8 · More settings tiles from 9.
const GNOME_SETTINGS_MORE: usize = 9;
/// Site / library rows on screen at once, and release notes.
const GNOME_SETTINGS_ROWS: usize = 12;
const GNOME_SETTINGS_NOTES: usize = 4;

/// GNOME Settings tiles (§7), mirroring gnome/settings.slint.
#[derive(Clone, Debug, Default)]
struct GnomeSettingsLayout {
    /// The open window ("" = the panel).
    win: String,
    quit: bool,
    /// Accounts: `(has primary, has secondary)` button per row.
    accounts: Vec<(bool, bool)>,
    editing: bool,
    places: usize,
    sites: usize,
    libraries: usize,
    notes: usize,
    first: usize,
}

impl GnomeSettingsLayout {
    /// Accounts window: Save (Cancel next) while editing, then Units, Location, the places.
    fn edit_base(&self) -> usize {
        1 + self.accounts.len() * 2
    }
    fn weather_base(&self) -> usize {
        self.edit_base() + if self.editing { 2 } else { 0 }
    }
    /// First row of the window's list (sites, libraries, release notes), if it has one.
    fn list(&self) -> Option<GnomeList> {
        let (base, items, visible) = match self.win.as_str() {
            "sites" => (3, self.sites, GNOME_SETTINGS_ROWS),
            "server" => (2, self.libraries, GNOME_SETTINGS_ROWS),
            "changelog" => (1, self.notes, GNOME_SETTINGS_NOTES),
            _ => return None,
        };
        (!self.quit).then_some(GnomeList { base, items, per_row: 1, visible })
    }
    /// The tile focus lands on when the window opens.
    fn window_start(&self) -> usize {
        match self.win.as_str() {
            "accounts" => (0..self.accounts.len())
                .find_map(|i| match self.accounts[i] {
                    (true, _) => Some(1 + 2 * i),
                    (false, true) => Some(2 + 2 * i),
                    _ => None,
                })
                .unwrap_or(0),
            "changelog" if self.notes == 0 => 0,
            _ => 1,
        }
    }
}

fn gnome_settings_layout(laptop: &LaptopWindow) -> GnomeSettingsLayout {
    let nav = laptop.global::<crate::GnomeNav>();
    let acc = laptop.global::<Accounts>();
    GnomeSettingsLayout {
        win: nav.get_settings_window().to_string(),
        quit: laptop.global::<TvUi>().get_confirm_quit(),
        accounts: acc.get_accounts().iter().map(|a| (!a.primary.is_empty(), !a.secondary.is_empty())).collect(),
        editing: !acc.get_editing().is_empty(),
        places: laptop.global::<Display>().get_places().row_count().min(4),
        sites: acc.get_sites().row_count(),
        libraries: laptop.global::<Server>().get_libraries().row_count(),
        notes: laptop.global::<Dash>().get_changelog().row_count(),
        first: gnome_list_first_of(&nav, 0),
    }
}

/// Screen rects (content origin 160, 80). Panel at (286, 170), 1180 wide; windows fill the content
/// area with ‹ Settings at (172, 90) and a headerbar action at the right.
fn gnome_settings_rects(l: &GnomeSettingsLayout) -> Vec<Rect> {
    let off = |y: f32| Rect { x: 0.0, y, w: 0.0, h: 0.0 };
    if l.quit {
        return vec![
            Rect { x: 628.0, y: 612.0, w: 236.0, h: 54.0 }, // Cancel
            Rect { x: 888.0, y: 612.0, w: 236.0, h: 54.0 }, // Quit
        ];
    }
    if l.win.is_empty() {
        let mut rects = vec![Rect { x: 1378.0, y: 208.0, w: 52.0, h: 52.0 }]; // power
        for i in 0..7 {
            rects.push(Rect { x: 322.0 + (i % 3) as f32 * 374.0, y: 326.0 + (i / 3) as f32 * 104.0, w: 360.0, h: 88.0 });
        }
        rects.push(Rect { x: 574.0, y: 556.0, w: 92.0, h: 44.0 }); // Preview, on Startup animation
        for j in 0..GNOME_SETTINGS_WINDOWS.len() {
            rects.push(Rect { x: 322.0 + (j % 3) as f32 * 374.0, y: 690.0 + (j / 3) as f32 * 126.0, w: 360.0, h: 110.0 });
        }
        return rects;
    }
    let mut rects = vec![Rect { x: 172.0, y: 90.0, w: 150.0, h: 44.0 }]; // ‹ Settings
    let action = Rect { x: 1400.0, y: 90.0, w: 180.0, h: 44.0 };
    match l.win.as_str() {
        "accounts" => {
            for (i, &(primary, secondary)) in l.accounts.iter().enumerate() {
                let y = 216.0 + i as f32 * 72.0 + 14.0;
                rects.push(if primary { Rect { x: 694.0, y, w: 150.0, h: 44.0 } } else { off(-100_000.0) });
                rects.push(if secondary { Rect { x: if primary { 528.0 } else { 694.0 }, y, w: 150.0, h: 44.0 } } else { off(-100_000.0) });
            }
            if l.editing {
                let y = 216.0 + l.accounts.len() as f32 * 72.0 + 16.0 + 96.0;
                rects.push(Rect { x: 200.0, y, w: 150.0, h: 44.0 }); // Save
                rects.push(Rect { x: 366.0, y, w: 150.0, h: 44.0 }); // Cancel
            }
            rects.push(Rect { x: 892.0, y: 216.0, w: 660.0, h: 72.0 }); // Units
            rects.push(Rect { x: 892.0, y: 288.0, w: 660.0, h: 72.0 }); // Location
            for j in 0..l.places {
                rects.push(Rect { x: 892.0, y: 400.0 + j as f32 * 56.0, w: 660.0, h: 56.0 });
            }
        }
        "sites" => {
            rects.push(action); // + Add site
            rects.push(Rect { x: 1204.0, ..action }); // Clear recent apps
            for j in 0..l.sites {
                let r = Rect { x: 426.0, y: 216.0, w: 900.0, h: 64.0 };
                rects.push(gnome_slot(r, j, l.first, GNOME_SETTINGS_ROWS, 64.0));
            }
        }
        "sports" => rects.push(Rect { x: 426.0, y: 216.0, w: 900.0, h: 72.0 }),
        "server" => {
            rects.push(action); // Scan all
            for j in 0..l.libraries {
                let r = Rect { x: 426.0, y: 216.0, w: 900.0, h: 64.0 };
                rects.push(gnome_slot(r, j, l.first, GNOME_SETTINGS_ROWS, 64.0));
            }
        }
        "diagnostics" => rects.push(action), // Run setup again
        _ => {
            for j in 0..l.notes {
                let r = Rect { x: 376.0, y: 176.0, w: 1000.0, h: 184.0 };
                rects.push(gnome_slot(r, j, l.first, GNOME_SETTINGS_NOTES, 200.0));
            }
        }
    }
    rects
}

/// Open a Settings window (or the panel, with ""), focus where it starts.
fn gnome_settings_open(laptop: &LaptopWindow, win: &str) {
    let nav = laptop.global::<crate::GnomeNav>();
    let prev = nav.get_settings_window().to_string();
    nav.set_settings_window(win.into());
    nav.set_list_first(0);
    laptop.global::<Accounts>().set_editing("".into());
    if win == "server" {
        laptop.global::<Server>().invoke_open();
    }
    let focus = if win.is_empty() {
        // Back on the panel: the tile of the window that closed.
        GNOME_SETTINGS_WINDOWS.iter().position(|w| *w == prev).map_or(1, |i| GNOME_SETTINGS_MORE + i)
    } else {
        gnome_settings_layout(laptop).window_start()
    };
    STATE.with_borrow_mut(|s| s.shell.focused_tile = focus);
    sync(laptop);
}

/// Back on Settings: the Quit dialog cancels, a window closes. `false` = not handled here.
fn gnome_settings_back(laptop: &LaptopWindow) -> bool {
    let tv = laptop.global::<TvUi>();
    if tv.get_confirm_quit() {
        tv.set_confirm_quit(false);
        STATE.with_borrow_mut(|s| s.shell.focused_tile = 0);
        sync(laptop);
        return true;
    }
    if !laptop.global::<crate::GnomeNav>().get_settings_window().is_empty() {
        gnome_settings_open(laptop, "");
        return true;
    }
    false
}

fn gnome_activate_settings(laptop: &LaptopWindow, idx: usize) {
    let l = gnome_settings_layout(laptop);
    let tv = laptop.global::<TvUi>();
    let disp = laptop.global::<Display>();
    if l.quit {
        match idx {
            0 => {
                gnome_settings_back(laptop);
            }
            1 => laptop.global::<Dash>().invoke_quit(),
            _ => {}
        }
        return;
    }
    if l.win.is_empty() {
        match idx {
            0 => {
                tv.set_confirm_quit(true);
                STATE.with_borrow_mut(|s| s.shell.focused_tile = 0); // Cancel first
                sync(laptop);
            }
            1 => disp.invoke_open_dashboard_picker(),
            2 => {
                let next = match laptop.global::<crate::Theme>().get_mode() {
                    UiTheme::Dark => UiTheme::Aubergine,
                    UiTheme::Aubergine => UiTheme::Ku,
                    UiTheme::Ku => UiTheme::Stone,
                    UiTheme::Stone => UiTheme::Mist,
                    UiTheme::Mist => UiTheme::Dark,
                };
                laptop.global::<Dash>().invoke_set_theme(next);
            }
            3 => {
                disp.set_h12(!disp.get_h12());
                disp.invoke_changed();
            }
            4 => laptop.global::<crate::ClockFace>().invoke_open_picker(),
            5 => {
                let next = if disp.get_layout_setting() == "auto" { "tv" } else { "auto" };
                disp.set_layout_setting(next.into());
                disp.invoke_set_layout_setting(next.into());
            }
            6 => {
                let sl = laptop.global::<SleepState>();
                let next = match sl.get_warn_before().as_str() {
                    "30s" => "60s",
                    "60s" => "2m",
                    _ => "30s",
                };
                sl.invoke_set_warn_before(next.into());
            }
            7 => {
                let intro = laptop.global::<crate::Intro>();
                intro.invoke_set_enabled(!intro.get_enabled());
            }
            8 => laptop.global::<crate::Intro>().invoke_preview(),
            i if i >= GNOME_SETTINGS_MORE => {
                if let Some(win) = GNOME_SETTINGS_WINDOWS.get(i - GNOME_SETTINGS_MORE) {
                    gnome_settings_open(laptop, win);
                }
            }
            _ => {}
        }
        return;
    }
    if idx == 0 {
        gnome_settings_open(laptop, "");
        return;
    }
    match l.win.as_str() {
        "accounts" => {
            let acc = laptop.global::<Accounts>();
            if idx < l.edit_base() {
                let Some(a) = acc.get_accounts().row_data((idx - 1) / 2) else { return };
                let action = if (idx - 1) % 2 == 0 { a.primary_id } else { a.secondary_id };
                if action == "edit" {
                    acc.set_edit_error("".into());
                    laptop.global::<crate::GnomeNav>().set_settings_edit_text("".into());
                    acc.set_editing(a.id);
                } else if !action.is_empty() {
                    acc.invoke_action(a.id, action);
                }
            } else if l.editing && idx == l.edit_base() {
                let nav = laptop.global::<crate::GnomeNav>();
                acc.invoke_submit(acc.get_editing(), nav.get_settings_edit_text());
                tv.set_focus_ticket(tv.get_focus_ticket() + 1);
            } else if l.editing && idx == l.edit_base() + 1 {
                acc.set_editing("".into());
                tv.set_focus_ticket(tv.get_focus_ticket() + 1);
            } else if idx == l.weather_base() {
                disp.set_celsius(!disp.get_celsius());
                disp.invoke_changed();
            } else if idx == l.weather_base() + 1 {
                tv.set_text_focus_request(tv.get_text_focus_request() + 1);
            } else if idx >= l.weather_base() + 2 {
                disp.invoke_pick_place((idx - l.weather_base() - 2) as i32);
            }
        }
        "sites" => match idx {
            1 => laptop.global::<SiteEditor>().invoke_add(),
            2 => tv.invoke_clear_recent(),
            _ => {
                if let Some(site) = laptop.global::<Accounts>().get_sites().row_data(idx - 3) {
                    laptop.global::<SiteEditor>().invoke_edit(site.index);
                }
            }
        },
        "sports" => {
            let sp = laptop.global::<SportsSettings>();
            sp.invoke_set_tab_visible(!sp.get_tab_visible());
        }
        "server" => {
            let server = laptop.global::<Server>();
            if idx == 1 {
                server.invoke_scan_all();
            } else {
                server.invoke_scan_section((idx - 2) as i32);
            }
        }
        "diagnostics" => laptop.global::<Accounts>().invoke_run_setup(),
        _ => {}
    }
}

/// Collection page side sheet (gnome/collection.slint): decade headings and poster rows.
const GNOME_COLL_HEAD_H: f32 = 44.0;
const GNOME_COLL_ROW_H: f32 = 232.0;
/// The sheet's visible height (y 104 → 1028 on screen).
const GNOME_COLL_VIEW_H: f32 = 924.0;

/// A side-sheet row: a decade heading (`label` set) or up to four posters from `start`.
#[derive(Clone, Debug, PartialEq)]
struct GnomeCollSheetRow {
    label: String,
    start: usize,
    count: usize,
    y: f32,
}

impl GnomeCollSheetRow {
    fn is_head(&self) -> bool {
        !self.label.is_empty()
    }
    fn h(&self) -> f32 {
        if self.is_head() { GNOME_COLL_HEAD_H } else { GNOME_COLL_ROW_H }
    }
}

/// Movies (in release order) grouped by decade, four to a row. No year → "Other".
fn gnome_coll_rows(years: &[Option<u32>]) -> Vec<GnomeCollSheetRow> {
    let mut rows = Vec::new();
    let mut y = 0.0;
    let mut i = 0;
    while i < years.len() {
        let decade = years[i].map(|y| y / 10 * 10);
        rows.push(GnomeCollSheetRow {
            label: decade.map_or_else(|| "Other".to_string(), |d| format!("{d}s")),
            start: i,
            count: 0,
            y,
        });
        y += GNOME_COLL_HEAD_H;
        let end = (i..years.len()).find(|&j| years[j].map(|y| y / 10 * 10) != decade).unwrap_or(years.len());
        while i < end {
            let count = (end - i).min(4);
            rows.push(GnomeCollSheetRow { label: String::new(), start: i, count, y });
            y += GNOME_COLL_ROW_H;
            i += count;
        }
    }
    rows
}

/// The last top row that still fills the sheet.
fn gnome_coll_max_first(rows: &[GnomeCollSheetRow]) -> usize {
    let total = rows.last().map_or(0.0, |r| r.y + r.h());
    rows.iter().position(|r| total - r.y <= GNOME_COLL_VIEW_H).unwrap_or(0)
}

/// Top row that keeps the focused row (and the heading just above it) in view.
fn gnome_coll_first(rows: &[GnomeCollSheetRow], first: usize, focused_row: Option<usize>) -> usize {
    let max_first = gnome_coll_max_first(rows);
    let mut f = first.min(max_first);
    if let Some(r) = focused_row.filter(|r| *r < rows.len()) {
        if r <= f {
            f = if r > 0 && rows[r - 1].is_head() { r - 1 } else { r };
        }
        while f < r && rows[r].y + GNOME_COLL_ROW_H > rows[f].y + GNOME_COLL_VIEW_H {
            f += 1;
        }
    }
    f.min(max_first)
}

/// GNOME Collection page tiles (§6.8): 0 ‹ Collections · 1 Play · the movies in sheet order.
struct GnomeCollLayout {
    rows: Vec<GnomeCollSheetRow>,
    items: usize,
    first: usize,
    /// The next unwatched movie.
    next: Option<usize>,
}

impl GnomeCollLayout {
    fn row_of_item(&self, i: usize) -> Option<usize> {
        self.rows.iter().position(|r| !r.is_head() && i >= r.start && i < r.start + r.count)
    }
    fn top(&self) -> f32 {
        self.rows.get(self.first).map_or(0.0, |r| r.y)
    }
    fn fully_visible(&self, row: usize) -> bool {
        let top = self.top();
        self.rows.get(row).is_some_and(|r| r.y >= top && r.y + r.h() <= top + GNOME_COLL_VIEW_H)
    }
}

fn gnome_coll_layout(laptop: &LaptopWindow) -> GnomeCollLayout {
    let cp = laptop.global::<CollectionPageState>();
    let items = cp.get_items();
    let years: Vec<Option<u32>> =
        (0..items.row_count()).map(|i| items.row_data(i).and_then(|it| it.year.parse().ok())).collect();
    let up = cp.get_up_next_key();
    GnomeCollLayout {
        rows: gnome_coll_rows(&years),
        items: years.len(),
        first: gnome_list_first_of(&laptop.global::<crate::GnomeNav>(), 0),
        next: (0..items.row_count()).find(|&i| !up.is_empty() && items.row_data(i).is_some_and(|it| it.rating_key == up)),
    }
}

/// ‹ Collections (top-left of the poster panel), Play (bottom-left), and the sheet's posters
/// (124 × 186, 156 apart from x 976; rows from y 104). Rows well out of view get empty rects.
fn gnome_coll_rects(l: &GnomeCollLayout) -> Vec<Rect> {
    let mut rects = vec![
        Rect { x: 184.0, y: 104.0, w: 180.0, h: 48.0 },
        Rect { x: 184.0, y: 974.0, w: 420.0, h: 54.0 },
    ];
    let far = |below: bool| Rect { x: 976.0, y: if below { 100_000.0 } else { -100_000.0 }, w: 0.0, h: 0.0 };
    let mut items = vec![far(true); l.items];
    let top = l.top();
    for r in l.rows.iter().filter(|r| !r.is_head()) {
        let dy = r.y - top;
        for j in 0..r.count {
            items[r.start + j] = if dy < -(GNOME_COLL_ROW_H + GNOME_COLL_HEAD_H) - 1.0 {
                far(false)
            } else if dy > GNOME_COLL_VIEW_H + GNOME_COLL_HEAD_H {
                far(true)
            } else {
                Rect { x: 976.0 + j as f32 * 156.0, y: 104.0 + dy, w: 124.0, h: 186.0 }
            };
        }
    }
    rects.extend(items);
    rects
}

/// Collection page: ‹ Collections ↓ → Play; → from Play → the next unwatched movie (else the top
/// visible one); ← from the sheet's first column → Play.
fn gnome_coll_nav(l: &GnomeCollLayout, from: usize, dir: Dir) -> Option<usize> {
    let item = from.checked_sub(2).filter(|i| *i < l.items);
    let first_visible = l.rows.iter().skip(l.first).find(|r| !r.is_head()).map(|r| r.start);
    match dir {
        Dir::Down | Dir::Right if from == 0 => Some(1),
        Dir::Up if from == 1 => Some(0),
        Dir::Right if from == 1 => l.next.or(first_visible).map(|i| 2 + i),
        Dir::Left if item.is_some_and(|i| l.row_of_item(i).is_some_and(|r| l.rows[r].start == i)) => Some(1),
        _ => None,
    }
}

/// Publish the sheet rows and keep the focused movie in view.
fn gnome_coll_sync(laptop: &LaptopWindow, focused: usize) {
    let l = gnome_coll_layout(laptop);
    let nav = laptop.global::<crate::GnomeNav>();
    let rows: Vec<crate::GnomeCollRow> = l
        .rows
        .iter()
        .map(|r| crate::GnomeCollRow { label: r.label.as_str().into(), start: r.start as i32, count: r.count as i32, y: r.y })
        .collect();
    if nav.get_coll_rows().iter().ne(rows.iter().cloned()) {
        nav.set_coll_rows(slint::ModelRc::new(slint::VecModel::from(rows)));
    }
    let focused_row = focused.checked_sub(2).filter(|i| *i < l.items).and_then(|i| l.row_of_item(i));
    nav.set_list_first(gnome_coll_first(&l.rows, l.first, focused_row) as i32);
}

/// The wheel over the sheet: one row per notch; a focused movie that leaves the view moves to
/// the nearest fully visible row (same column).
fn gnome_coll_scroll(laptop: &LaptopWindow, delta: i32) {
    let mut l = gnome_coll_layout(laptop);
    let max_first = gnome_coll_max_first(&l.rows) as i32;
    l.first = (l.first as i32 + delta).clamp(0, max_first) as usize;
    laptop.global::<crate::GnomeNav>().set_list_first(l.first as i32);
    STATE.with_borrow_mut(|s| {
        let Some(i) = s.shell.focused_tile.checked_sub(2).filter(|i| *i < l.items) else { return };
        let Some(r) = l.row_of_item(i) else { return };
        if l.fully_visible(r) {
            return;
        }
        let poster_rows = (0..l.rows.len()).filter(|&k| !l.rows[k].is_head() && l.fully_visible(k));
        let target = if r < l.first { poster_rows.min() } else { poster_rows.max() };
        if let Some(t) = target {
            let col = i - l.rows[r].start;
            s.shell.focused_tile = 2 + l.rows[t].start + col.min(l.rows[t].count - 1);
        }
    });
    sync(laptop);
}

fn gnome_activate_coll(laptop: &LaptopWindow, idx: usize) {
    let cp = laptop.global::<CollectionPageState>();
    let items = cp.get_items();
    match idx {
        0 => {
            go_back(laptop);
        }
        1 => {
            let key = cp.get_up_next_key();
            if !key.is_empty() {
                cp.invoke_play_item(key, cp.get_next_resume());
            } else if let Some(first) = items.row_data(0) {
                cp.invoke_play_item(first.rating_key, false);
            }
        }
        _ => {
            if let Some(it) = items.row_data(idx - 2) {
                cp.invoke_play_item(it.rating_key, it.can_resume);
            }
        }
    }
}

/// On entering a Movie / Show / Collection page its lists start at the top, and the section's list
/// rows are kept so Back returns to them.
fn gnome_page_changed(laptop: &LaptopWindow, page: &Page) {
    let prev = STATE.with_borrow_mut(|s| s.gnome_page.replace(page.clone()));
    if prev.as_ref() == Some(page) {
        return;
    }
    let is_sub = |p: &Page| matches!(p, Page::Movie | Page::Show(_) | Page::Collection(_));
    let was_sub = prev.as_ref().is_some_and(is_sub);
    let nav = laptop.global::<crate::GnomeNav>();
    if is_sub(page) {
        let lists = (nav.get_list_first(), nav.get_list2_first());
        STATE.with_borrow_mut(|s| {
            if !was_sub {
                s.gnome_saved_lists = Some(lists);
            }
            s.gnome_show_seen = Default::default();
        });
        nav.set_list_first(0);
        nav.set_list2_first(0);
    } else if was_sub && let Some((a, b)) = STATE.with_borrow_mut(|s| s.gnome_saved_lists.take()) {
        nav.set_list_first(a);
        nav.set_list2_first(b);
    }
}

/// Show page: when a show or season loads, scroll to the selected season and the next episode
/// (and show it in the Episode panel); the panel then follows a focused episode.
fn gnome_show_follow(laptop: &LaptopWindow, focused: usize) {
    let sp = laptop.global::<ShowPageState>();
    let nav = laptop.global::<crate::GnomeNav>();
    let eps = sp.get_episodes();
    let seen = (sp.get_rating_key().to_string(), sp.get_selected_season().to_string(), eps.row_count());
    let prev = STATE.with_borrow_mut(|s| std::mem::replace(&mut s.gnome_show_seen, seen.clone()));
    let l = gnome_show_layout(laptop);
    if prev.0 != seen.0
        && let Some(i) = l.selected
    {
        nav.set_list2_first(gnome_list_first(l.seasons.div_ceil(2), 0, Some(i / 2), GNOME_SEASON_ROWS) as i32);
    }
    if prev != seen {
        let top = l.up_next.map_or(0, |i| i.saturating_sub(1));
        nav.set_list_first(gnome_list_first(l.episodes, top, None, GNOME_EPISODE_ROWS) as i32);
        let shown = l.up_next.or((l.episodes > 0).then_some(0)).and_then(|i| eps.row_data(i));
        if let Some(ep) = shown {
            sp.set_focused_episode(ep);
        }
    }
    if let Some(ep) = focused.checked_sub(l.ep_base()).and_then(|j| eps.row_data(j))
        && sp.get_focused_episode().rating_key != ep.rating_key
    {
        sp.set_focused_episode(ep);
    }
}

/// Dash (§4.3): `apps` app icons from y 76 every 100 px, a rule, Screensaver, Sleep timer,
/// and Show all apps pinned to the bottom.
fn gnome_dash_rects(apps: usize) -> Vec<Rect> {
    let icon = |y: f32| Rect { x: 24.0, y, w: 84.0, h: 84.0 };
    let mut rects: Vec<Rect> = (0..apps).map(|i| icon(76.0 + i as f32 * 100.0)).collect();
    let tools_y = 76.0 + apps as f32 * 100.0 + 18.0; // gap 16 · 2 px rule · gap 16
    rects.push(icon(tools_y)); // Screensaver
    rects.push(icon(tools_y + 100.0)); // Sleep timer
    rects.push(icon(1080.0 - 24.0 - 84.0)); // Show all apps
    rects
}

/// Rail thumbnails (§4.3): 252 × 124, gap 18; with 7 workspaces 252 × 112, gap 14.
fn gnome_rail_rects(n: usize) -> Vec<Rect> {
    let (h, gap) = if n >= 7 { (112.0, 14.0) } else { (124.0, 18.0) };
    (0..n).map(|i| Rect { x: 1644.0, y: 76.0 + i as f32 * (h + gap), w: 252.0, h }).collect()
}

/// `(page_n, rail_base)` for the current page.
fn gnome_bases(laptop: &LaptopWindow, page: &Page) -> (usize, usize) {
    let page_n = gnome_page_rects(laptop, page).len();
    let dash_n = laptop.global::<crate::GnomeNav>().get_dash_apps().row_count().min(4) + 3;
    (page_n, page_n + dash_n)
}

fn gnome_tile_rects(laptop: &LaptopWindow, page: &Page) -> Vec<Rect> {
    match page {
        Page::DashboardPicker => dashboard_picker_rects(laptop),
        Page::QuickSwitchPicker => quick_switch_rects(laptop),
        Page::ClockFacePicker => clock_face_rects(),
        _ => {
            let mut rects = gnome_page_rects(laptop, page);
            rects.extend(gnome_dash_rects(laptop.global::<crate::GnomeNav>().get_dash_apps().row_count().min(4)));
            // Not from STATE: sync calls this while holding it. Sports' tab-visible mirrors sports_hidden.
            let rail_n = 6 + usize::from(laptop.global::<SportsSettings>().get_tab_visible());
            rects.extend(gnome_rail_rects(rail_n));
            rects
        }
    }
}

/// Focus `f` re-based from the old `(dash_base, rail_base)` to the new one: a dash or rail tile
/// keeps its item; a page tile is unchanged.
fn gnome_shift_chrome_focus(f: usize, old: (usize, usize), new: (usize, usize)) -> usize {
    if f >= old.1 {
        f - old.1 + new.1
    } else if f >= old.0 {
        f - old.0 + new.0
    } else {
        f
    }
}

/// Push the chrome's bases, rail order and current workspace to Slint (called from `sync`).
fn gnome_sync(laptop: &LaptopWindow) {
    let page = STATE.with_borrow(|s| s.shell.current().clone());
    let (page_n, rail_base) = gnome_bases(laptop, &page);
    let (tabs, ws) = STATE.with_borrow(|s| (gnome_rail_tabs(&s.shell), gnome_ws_tab(&s.shell)));
    let nav = laptop.global::<crate::GnomeNav>();
    nav.set_dash_base(page_n as i32);
    nav.set_rail_base(rail_base as i32);
    let tab_ids: Vec<i32> = tabs.iter().map(|t| *t as i32).collect();
    if nav.get_rail_tabs().iter().ne(tab_ids.iter().copied()) {
        nav.set_rail_tabs(slint::ModelRc::new(slint::VecModel::from(tab_ids)));
    }
    nav.set_current_ws(tabs.iter().position(|t| *t == ws).unwrap_or(0) as i32);
    // Same page, but its tile count (or the dash's) changed: keep dash / rail focus on its item.
    let shifted = STATE.with_borrow_mut(|s| {
        let prev = s.gnome_bases_seen.replace((page.clone(), page_n, rail_base));
        let (p, old_dash, old_rail) = prev?;
        let f = s.shell.focused_tile;
        let moved = gnome_shift_chrome_focus(f, (old_dash, old_rail), (page_n, rail_base));
        (p == page && moved != f).then(|| {
            s.shell.focused_tile = moved;
            moved
        })
    });
    if let Some(t) = shifted {
        laptop.global::<TvUi>().set_focused_tile(t as i32);
    }
    let focused = STATE.with_borrow(|s| s.shell.focused_tile);
    gnome_page_changed(laptop, &page);
    if matches!(page, Page::Sports) {
        if !STATE.with_borrow_mut(|s| std::mem::replace(&mut s.gnome_sports_init, true)) {
            // GNOME opens on Scoreboard (§6.9).
            gnome_sports_show(laptop, "scoreboard");
        } else {
            gnome_sports_ensure_loaded(laptop);
        }
        // Focus the first game once the page's data is in (unless focus has moved down already).
        let l = gnome_sports_layout(laptop);
        let moved = STATE.with_borrow_mut(|s| {
            if !s.gnome_sports_fresh || l.start() < l.live_base() {
                return None;
            }
            s.gnome_sports_fresh = false;
            (s.shell.focused_tile < l.live_base()).then(|| {
                s.shell.focused_tile = l.start();
                l.start()
            })
        });
        if let Some(t) = moved {
            laptop.global::<TvUi>().set_focused_tile(t as i32);
        }
    }
    if matches!(page, Page::Show(_)) {
        gnome_show_follow(laptop, focused);
    }
    for which in 0..3 {
        if let Some(list) = gnome_list(laptop, &page, which) {
            // Keep the focused list item in view.
            let first =
                gnome_list_first(list.rows(), gnome_list_first_of(&nav, which), list.row_of(focused), list.visible);
            gnome_set_list_first(&nav, which, first);
        }
    }
    if matches!(page, Page::Library) {
        gnome_library_follow_focus(laptop, focused);
    }
    if matches!(page, Page::Collections) {
        gnome_colls_follow_focus(laptop, focused);
    }
    if matches!(page, Page::Collection(_)) {
        gnome_coll_sync(laptop, focused);
    }
}

/// Move `delta` workspaces along the rail (▲ ▼ on the rail, PageUp / PageDown, the wheel).
/// `keep_rail_focus`: focus stays on the rail, on the new current thumbnail.
/// Repeats closer than 300 ms apart are dropped, so holding a key steps every 300 ms (§4.6).
fn gnome_step_ws(laptop: &LaptopWindow, delta: i32, keep_rail_focus: bool) {
    let now = Instant::now();
    let target = STATE.with_borrow_mut(|s| {
        if s.gnome_last_step.is_some_and(|t| now.duration_since(t) < Duration::from_millis(300)) {
            return None;
        }
        let tabs = gnome_rail_tabs(&s.shell);
        let pos = tabs.iter().position(|t| *t == gnome_ws_tab(&s.shell)).unwrap_or(0) as i32;
        let next = (pos + delta).clamp(0, tabs.len() as i32 - 1);
        if next == pos {
            return None;
        }
        s.gnome_last_step = Some(now);
        Some((tabs[next as usize], next as usize))
    });
    let Some((tab, pos)) = target else { return };
    gnome_switch_to(laptop, tab, keep_rail_focus.then_some(pos));
}

/// Top-bar power button: switch to Settings (from any page) and open the Quit dialog
/// with focus on Cancel, as the Settings panel's power button does.
fn gnome_power(laptop: &LaptopWindow) {
    let on_settings = STATE.with_borrow(|s| gnome_ws_tab(&s.shell) == Tab::Settings && matches!(s.shell.current(), Page::Settings));
    if !on_settings {
        gnome_switch_to(laptop, Tab::Settings, None);
    }
    laptop.global::<TvUi>().set_confirm_quit(true);
    STATE.with_borrow_mut(|s| {
        s.shell.bar_focused = false;
        s.shell.focused_tile = 0; // Cancel first
    });
    sync(laptop);
}

/// Switch workspace; with `rail_pos`, focus lands on that rail thumbnail.
fn gnome_switch_to(laptop: &LaptopWindow, tab: Tab, rail_pos: Option<usize>) {
    let nav = laptop.global::<crate::GnomeNav>();
    nav.set_list_first(0);
    nav.set_list2_first(0);
    nav.set_list3_first(0);
    if tab == Tab::Library {
        gnome_library_reset(laptop);
    }
    // A sub-page closes for good (no list rows to restore).
    let page = STATE.with_borrow_mut(|s| {
        s.gnome_saved_lists = None;
        s.shell.current().clone()
    });
    match page {
        Page::Show(_) => laptop.global::<ShowPageState>().invoke_close(),
        Page::Collection(_) => laptop.global::<CollectionPageState>().invoke_close(),
        _ => {}
    }
    STATE.with_borrow_mut(|s| {
        s.shell.bar_focused = false;
        s.shell.switch_tab(tab);
        s.last_key = Instant::now();
    });
    if let Some(pos) = rail_pos {
        let (_, rail_base) = gnome_bases(laptop, &tab.page());
        STATE.with_borrow_mut(|s| s.shell.focused_tile = rail_base + pos);
    } else {
        // Leave a stale rail / dash focus behind: start on the page's default tile.
        let (page_n, _) = gnome_bases(laptop, &tab.page());
        // Library starts on the first poster (after the switcher); other pages on their first tile.
        let start = match tab {
            Tab::Library if page_n > 3 => 3,
            Tab::Settings => 1,
            Tab::Sports => {
                STATE.with_borrow_mut(|s| s.gnome_sports_fresh = true);
                gnome_sports_layout(laptop).start()
            }
            _ => 0,
        };
        STATE.with_borrow_mut(|s| {
            if s.shell.focused_tile >= page_n || matches!(tab, Tab::Library | Tab::Sports | Tab::Settings) {
                s.shell.focused_tile = start;
            }
        });
    }
    sync(laptop);
}

/// GNOME keys handled before the generic arrow navigation. `None` = not handled here.
fn gnome_key(laptop: &LaptopWindow, text: &str) -> Option<bool> {
    if laptop.global::<Display>().get_dashboard_ui() != "gnome" {
        return None;
    }
    let page = STATE.with_borrow(|s| s.shell.current().clone());
    if !gnome_is_chrome_page(&page) {
        return None;
    }
    if is_key(text, Key::PageUp) || is_key(text, Key::PageDown) {
        gnome_step_ws(laptop, if is_key(text, Key::PageDown) { 1 } else { -1 }, false);
        return Some(true);
    }
    let (page_n, rail_base) = gnome_bases(laptop, &page);
    let from = STATE.with_borrow(|s| s.shell.focused_tile);
    let rail_pos = |s: &NavRuntime| gnome_rail_tabs(&s.shell).iter().position(|t| *t == gnome_ws_tab(&s.shell)).unwrap_or(0);
    let enter_page = |laptop: &LaptopWindow| {
        STATE.with_borrow_mut(|s| {
            let last = s.shell.last_focus.get(s.shell.current()).copied().unwrap_or(0);
            s.shell.focused_tile = if last < page_n { last } else { 0 };
        });
        sync(laptop);
    };

    if from >= rail_base {
        // On the rail: ▲ ▼ switch as focus lands; OK / ← go back into the page.
        return match decode_dir(text) {
            Some(Dir::Up) => {
                gnome_step_ws(laptop, -1, true);
                Some(true)
            }
            Some(Dir::Down) => {
                gnome_step_ws(laptop, 1, true);
                Some(true)
            }
            Some(Dir::Left) if page_n > 0 => {
                enter_page(laptop);
                Some(true)
            }
            Some(Dir::Left) => {
                // Nothing focusable on the page yet: go to the dash.
                STATE.with_borrow_mut(|s| s.shell.focused_tile = page_n);
                sync(laptop);
                Some(true)
            }
            Some(Dir::Right) => Some(true),
            None if is_ok(text) && page_n > 0 => {
                enter_page(laptop);
                Some(true)
            }
            None if is_back(text) => {
                // Back on the rail: a sub-page closes, a section goes Home; on Home, stay.
                Some(go_back(laptop) || true)
            }
            _ => None,
        };
    }

    if is_back(text) && from < rail_base && matches!(page, Page::Library) && laptop.global::<Library>().get_browse_all()
    {
        // Back in Browse all = ‹ Library (§6.4).
        gnome_close_browse(laptop);
        return Some(true);
    }

    if matches!(page, Page::Settings) && from < rail_base && laptop.global::<TvUi>().get_confirm_quit() {
        // The Quit dialog keeps focus: ← → between Cancel and Quit, Back = Cancel.
        if is_back(text) {
            gnome_settings_back(laptop);
            return Some(true);
        }
        match decode_dir(text) {
            Some(Dir::Left) | Some(Dir::Right) => {
                STATE.with_borrow_mut(|s| s.shell.focused_tile = usize::from(decode_dir(text) == Some(Dir::Right)));
                sync(laptop);
                return Some(true);
            }
            Some(_) => return Some(true),
            None => {}
        }
    }

    if is_back(text) && from < rail_base && matches!(page, Page::Settings) && gnome_settings_back(laptop) {
        return Some(true);
    }

    if is_back(text) && from < rail_base && matches!(page, Page::Home) {
        // Back on Home → the rail, on the current thumbnail (§4.3).
        STATE.with_borrow_mut(|s| s.shell.focused_tile = rail_base + rail_pos(s));
        sync(laptop);
        return Some(true);
    }

    if decode_dir(text) == Some(Dir::Right) {
        // → into the rail always lands on the current workspace's thumbnail.
        let rects = gnome_tile_rects(laptop, &page);
        if let Some(next) = focus::next(&rects, from, Dir::Right)
            && next >= rail_base
        {
            STATE.with_borrow_mut(|s| s.shell.focused_tile = rail_base + rail_pos(s));
            sync(laptop);
            return Some(true);
        }
    }

    if let Some(dir) = decode_dir(text) {
        let over = match page {
            Page::Home if from < page_n => gnome_home_nav(&gnome_home_layout(laptop), from, dir),
            Page::Apps if from < page_n => {
                let n = laptop.global::<crate::AppsPage>().get_apps().row_count();
                let nav = laptop.global::<crate::GnomeNav>();
                let first = nav.get_list_first().max(0) as usize;
                gnome_apps_nav(n, first, nav.get_recent_apps().row_count() > 0, from, dir)
            }
            Page::Library if from < page_n => {
                let back_to = STATE.with_borrow(|s| s.gnome_lib_tile);
                let letter = laptop.global::<crate::Browse>().get_letter().max(0) as usize;
                gnome_library_nav(&gnome_library_layout(laptop), from, dir, back_to, letter)
            }
            Page::Movie if from < page_n => gnome_movie_nav(&gnome_movie_layout(laptop), from, dir),
            Page::Show(_) if from < page_n => gnome_show_nav(&gnome_show_layout(laptop), from, dir),
            Page::Collections if from < page_n => {
                let back_to = STATE.with_borrow(|s| s.gnome_coll_tile);
                gnome_colls_nav(&gnome_colls_layout(laptop), from, dir, back_to)
            }
            Page::Collection(_) if from < page_n => gnome_coll_nav(&gnome_coll_layout(laptop), from, dir),
            Page::Sports if from < page_n => gnome_sports_nav(laptop, &gnome_sports_layout(laptop), from, dir),
            _ => None,
        };
        if let Some(next) = over {
            STATE.with_borrow_mut(|s| s.shell.focused_tile = next);
            sync(laptop);
            return Some(true);
        }
        // GNOME has no tab bar: an arrow with nowhere to go (or only onto a list row far out of
        // view) does nothing.
        let rects = gnome_tile_rects(laptop, &page);
        match focus::next(&rects, from, dir) {
            None => return Some(true),
            Some(i) if rects[i].w <= 0.0 => return Some(true),
            _ => {}
        }
    }
    None
}

/// OK / click on a dash or rail tile. Returns `true` if `idx` was one.
fn gnome_activate_chrome(laptop: &LaptopWindow, idx: usize) -> bool {
    let page = STATE.with_borrow(|s| s.shell.current().clone());
    if laptop.global::<Display>().get_dashboard_ui() != "gnome" || !gnome_is_chrome_page(&page) {
        return false;
    }
    let (page_n, rail_base) = gnome_bases(laptop, &page);
    if idx >= rail_base {
        let tab = STATE.with_borrow(|s| gnome_rail_tabs(&s.shell).get(idx - rail_base).copied());
        if let Some(tab) = tab {
            gnome_switch_to(laptop, tab, None);
        }
        return true;
    }
    if idx < page_n {
        return false;
    }
    let apps = laptop.global::<crate::GnomeNav>().get_dash_apps();
    let n_apps = apps.row_count().min(4);
    match idx - page_n {
        i if i < n_apps => {
            if let Some(app) = apps.row_data(i) {
                laptop.global::<crate::HomeState>().invoke_launch_app(app.id);
            }
        }
        i if i == n_apps => crate::bridge::start_ambient(laptop),
        i if i == n_apps + 1 => laptop.global::<SleepState>().invoke_open_picker(),
        _ => gnome_switch_to(laptop, Tab::Apps, None),
    }
    true
}

fn orbit_tile_rects(laptop: &LaptopWindow, page: &Page) -> Vec<Rect> {
    match page {
        Page::Home => {
            let mut rects = vec![
                Rect { x: 110.0, y: 420.0, w: 104.0, h: 104.0 }, // 0: Hero Play
                Rect { x: 340.0, y: 448.0, w: 140.0, h: 46.0 },  // 1: From start
            ];
            let hs = laptop.global::<crate::HomeState>();
            let up_n = hs.get_up_next().row_count().min(4);
            for i in 0..up_n {
                let indent = match i { 0 => 120.0, 1 => 70.0, 2 => 40.0, _ => 30.0 };
                rects.push(Rect { x: 1180.0 + indent, y: 185.0 + i as f32 * 110.0, w: 600.0, h: 104.0 });
            }
            if hs.get_just_added().visible {
                rects.push(Rect { x: 1270.0, y: 640.0, w: 550.0, h: 108.0 });
            }
            rects.push(Rect { x: 885.0, y: 790.0, w: 150.0, h: 150.0 }); // Apps dial top node
            rects.push(Rect { x: 110.0, y: 560.0, w: 460.0, h: 116.0 }); // Information card
            rects
        }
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
            let grid_n = ll.get_grid().row_count().min(6);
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
        Page::Show(_) => {
            let sp = laptop.global::<crate::ShowPageState>();
            let n = sp.get_episodes().row_count().min(24).max(1);
            (0..n)
                .map(|i| {
                    let ang = (i as f32 * 360.0 / n as f32 - 90.0).to_radians();
                    let cx = 1440.0 + 340.0 * ang.cos();
                    let cy = 580.0 + 340.0 * ang.sin();
                    Rect { x: cx - 38.0, y: cy - 38.0, w: 76.0, h: 76.0 }
                })
                .collect()
        }
        Page::Collection(_) => {
            let n = laptop.global::<crate::CollectionPageState>().get_items().row_count().min(12);
            (0..n)
                .map(|i| Rect { x: 750.0, y: 214.0 + i as f32 * 92.0, w: 1060.0, h: 72.0 })
                .collect()
        }
        Page::Sports => vec![
            Rect { x: 110.0, y: 130.0, w: 160.0, h: 46.0 },
            Rect { x: 282.0, y: 130.0, w: 160.0, h: 46.0 },
            Rect { x: 560.0, y: 220.0, w: 1250.0, h: 250.0 },
        ],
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
        Page::Settings => {
            let mut rects: Vec<Rect> = (0..SETTINGS_FIRST)
                .map(|i| Rect { x: 110.0, y: 196.0 + i as f32 * 88.0, w: 380.0, h: 80.0 })
                .collect();
            match laptop.global::<TvUi>().get_settings_tab().as_str() {
                "sports" => rects.push(Rect { x: 560.0, y: 252.0, w: 1250.0, h: 74.0 }),
                "ticker" => rects.extend(ticker_settings_rects(560.0, 252.0, 1250.0, false)),
                _ => {}
            }
            rects
        }
    }
}

fn paper_tile_rects(laptop: &LaptopWindow, page: &Page) -> Vec<Rect> {
    match page {
        Page::Home => {
            let hs = laptop.global::<crate::HomeState>();
            let wo = hs.get_whats_on();
            let has_item = wo.has_item;
            let has_prog = has_item && wo.progress > 0.0;
            let mut rects = Vec::new();
            if has_item {
                rects.push(Rect { x: 960.0, y: 671.0, w: 160.0, h: 60.0 }); // 0: Resume / Play
                if has_prog {
                    rects.push(Rect { x: 1134.0, y: 671.0, w: 160.0, h: 60.0 }); // 1: From start
                }
            }
            let up_n = hs.get_up_next().row_count().min(4);
            for i in 0..up_n {
                rects.push(Rect { x: 1344.0, y: 336.0 + i as f32 * 106.0, w: 502.0, h: 106.0 });
            }
            // Bottom 1: Information
            rects.push(Rect { x: 216.0, y: 776.0, w: 552.0, h: 254.0 });
            // Bottom 2: Just added
            if hs.get_just_added().visible {
                rects.push(Rect { x: 768.0, y: 776.0, w: 275.0, h: 254.0 });
            }
            // Bottom 3: Apps (2 cols x 4 rows)
            let apps_n = hs.get_apps_bar().row_count().min(8);
            for i in 0..apps_n {
                let col = (i % 2) as f32;
                let row = (i / 2) as f32;
                rects.push(Rect { x: 1065.0 + col * 260.0, y: 824.0 + row * 48.0, w: 244.0, h: 46.0 });
            }
            // Bottom 4: Actions (Search, Screensaver, Sleep, All apps)
            for i in 0..4 {
                rects.push(Rect { x: 1615.0, y: 800.0 + i as f32 * 54.0, w: 235.0, h: 52.0 });
            }
            rects
        }
        Page::Apps => {
            let apps_page = laptop.global::<crate::AppsPage>();
            let n = apps_page.get_apps().row_count();
            (0..n)
                .map(|i| {
                    let col = (i % 2) as f32;
                    let row = ((i / 2) % 5) as f32;
                    Rect { x: 248.0 + col * 540.0, y: 342.0 + row * 133.0, w: 500.0, h: 133.0 }
                })
                .collect()
        }
        Page::Information => vec![Rect { x: 1071.0, y: 742.0, w: 180.0, h: 60.0 }],
        Page::Library => {
            let lib = laptop.global::<Library>();
            if lib.get_browse_all() {
                let mut rects = vec![
                    Rect { x: 236.0, y: 304.0, w: 220.0, h: 30.0 }, // 0: Back to Library
                    Rect { x: 236.0, y: 378.0, w: 260.0, h: 36.0 }, // 1: Movies
                    Rect { x: 236.0, y: 420.0, w: 260.0, h: 36.0 }, // 2: TV Series
                ];
                for i in 0..28 {
                    let col = (i % 4) as f32;
                    let row = (i / 4) as f32;
                    rects.push(Rect { x: 236.0 + col * 50.0, y: 508.0 + row * 50.0, w: 44.0, h: 44.0 });
                }
                let br = laptop.global::<crate::Browse>();
                let n = br.get_items().row_count();
                for i in 0..n {
                    let col = (i % 2) as f32;
                    let row = ((i / 2) % 11) as f32;
                    rects.push(Rect { x: 684.0 + col * 590.0, y: 308.0 + row * 62.0, w: 570.0, h: 60.0 });
                }
                return rects;
            }
            let ll = laptop.global::<LibraryLanding>();
            let mut rects = vec![
                Rect { x: 238.0, y: 336.0, w: 240.0, h: 40.0 }, // 0: Movies
                Rect { x: 238.0, y: 388.0, w: 240.0, h: 40.0 }, // 1: TV Series
                Rect { x: 238.0, y: 440.0, w: 240.0, h: 40.0 }, // 2: Browse all
            ];
            let rail = ll.get_rail();
            let mut ry = 550.0;
            for i in 0..rail.row_count() {
                if rail.row_data(i).is_some_and(|r| r.enabled) {
                    rects.push(Rect { x: 238.0, y: ry, w: 240.0, h: 42.0 });
                    ry += 52.0;
                }
            }
            if ll.get_watching_now_count() > 0 {
                rects.push(Rect { x: 238.0, y: 940.0, w: 240.0, h: 60.0 });
            }
            let grid_n = ll.get_grid().row_count();
            for i in 0..grid_n {
                let col = (i % 4) as f32;
                let row = ((i / 4) % 2) as f32;
                rects.push(Rect { x: 518.0 + col * 198.0, y: 340.0 + row * 334.0, w: 178.0, h: 318.0 });
            }
            if grid_n > 0 {
                rects.push(Rect { x: 1346.0, y: 944.0, w: 180.0, h: 60.0 }); // Play
                rects.push(Rect { x: 1540.0, y: 944.0, w: 180.0, h: 60.0 }); // Details / Seasons
            }
            rects
        }
        Page::Movie => {
            let mp = laptop.global::<crate::MoviePageState>();
            let mut rects = vec![Rect { x: 242.0, y: 780.0, w: 160.0, h: 60.0 }]; // Play/Resume
            let mut bx = 414.0;
            if mp.get_show_from_start() {
                rects.push(Rect { x: bx, y: 780.0, w: 180.0, h: 60.0 });
                bx += 192.0;
            }
            if mp.get_has_trailer() {
                rects.push(Rect { x: bx, y: 780.0, w: 150.0, h: 60.0 });
                bx += 162.0;
            }
            rects.push(Rect { x: bx, y: 780.0, w: 190.0, h: 60.0 }); // Mark watched
            if mp.get_in_collection() {
                rects.push(Rect { x: 242.0, y: 974.0, w: 772.0, h: 44.0 });
            }
            rects.push(Rect { x: 1069.0, y: 636.0, w: 220.0, h: 40.0 }); // Cast & Crew
            rects.push(Rect { x: 1317.0, y: 636.0, w: 280.0, h: 40.0 }); // Trailer & Extras
            if mp.get_tab() == "extras" {
                for i in 0..mp.get_extras().row_count().min(4) {
                    rects.push(Rect { x: 1069.0, y: 684.0 + i as f32 * 76.0, w: 775.0, h: 72.0 });
                }
            } else {
                for i in 0..mp.get_cast().row_count().min(8) {
                    let col = (i % 2) as f32;
                    let row = (i / 2) as f32;
                    rects.push(Rect { x: 1069.0 + col * 395.0, y: 684.0 + row * 74.0, w: 375.0, h: 70.0 });
                }
            }
            rects
        }
        Page::Show(_) => {
            let sp = laptop.global::<crate::ShowPageState>();
            let mut rects = vec![Rect { x: 240.0, y: 954.0, w: 160.0, h: 60.0 }];
            if sp.get_can_resume() {
                rects.push(Rect { x: 412.0, y: 954.0, w: 180.0, h: 60.0 });
            }
            let season_n = sp.get_seasons().row_count().min(4);
            for i in 0..season_n {
                rects.push(Rect { x: 240.0, y: 664.0 + i as f32 * 44.0, w: 500.0, h: 38.0 });
            }
            let ep_n = sp.get_episodes().row_count();
            for i in 0..ep_n {
                let col = (i % 2) as f32;
                let row = ((i / 2) % 5) as f32;
                rects.push(Rect { x: 792.0 + col * 536.0, y: 668.0 + row * 68.0, w: 516.0, h: 68.0 });
            }
            rects
        }
        Page::Collections => {
            let lib = laptop.global::<Library>();
            let n = lib.get_collections().row_count();
            (0..n)
                .map(|i| {
                    let col = (i % 2) as f32;
                    let row = ((i / 2) % 6) as f32;
                    Rect { x: 242.0 + col * 536.0, y: 340.0 + row * 111.0, w: 516.0, h: 111.0 }
                })
                .collect()
        }
        Page::Collection(_) => {
            let col = laptop.global::<CollectionPageState>();
            let mut rects = vec![
                Rect { x: 240.0, y: 944.0, w: 180.0, h: 60.0 },  // 0: Play next
                Rect { x: 432.0, y: 944.0, w: 240.0, h: 60.0 },  // 1: Play all in order
                Rect { x: 1750.0, y: 300.0, w: 92.0, h: 40.0 },  // 2: ···
            ];
            for i in 0..col.get_items().row_count() {
                let row = (i % 9) as f32;
                rects.push(Rect { x: 796.0, y: 354.0 + row * 70.0, w: 1046.0, h: 70.0 });
            }
            rects
        }
        Page::Sports => {
            let tv = laptop.global::<TvUi>();
            let is_sb = tv.get_sports_tab() != "competitions";
            let mut rects = vec![
                Rect { x: 238.0, y: 336.0, w: 230.0, h: 38.0 }, // 0: Scoreboard
                Rect { x: 238.0, y: 380.0, w: 230.0, h: 38.0 }, // 1: Competitions
            ];
            if is_sb {
                let sb = laptop.global::<Scoreboard>();
                let cn = sb.get_choices().row_count().min(8);
                for i in 0..cn {
                    rects.push(Rect { x: 238.0, y: 482.0 + i as f32 * 46.0, w: 230.0, h: 38.0 });
                }
                let groups = sb.get_groups();
                let mut col = 0usize;
                for gi in 0..groups.row_count() {
                    if let Some(grp) = groups.row_data(gi) {
                        let cards = grp.cards;
                        if cards.row_count() == 0 {
                            continue;
                        }
                        for ci in 0..cards.row_count().min(4) {
                            if let Some(c) = cards.row_data(ci) {
                                let fid = c.game_focus_id.max(0) as usize;
                                while rects.len() <= fid {
                                    rects.push(Rect { x: -1000.0, y: -1000.0, w: 0.0, h: 0.0 });
                                }
                                rects[fid] = Rect {
                                    x: 512.0 + col as f32 * 450.0,
                                    y: 360.0 + ci as f32 * 156.0,
                                    w: 410.0,
                                    h: 150.0,
                                };
                            }
                        }
                        col += 1;
                    }
                }
            } else {
                let sp = laptop.global::<Sports>();
                for i in 0..sp.get_choices().row_count().min(8) {
                    rects.push(Rect { x: 238.0, y: 482.0 + i as f32 * 46.0, w: 230.0, h: 38.0 });
                }
            }
            rects
        }
        Page::Search => {
            let mut rects = Vec::with_capacity(52);
            for ki in 0..36 {
                let gx = (ki % 6) as f32;
                let gy = (ki / 6) as f32;
                rects.push(Rect { x: 242.0 + gx * 72.0, y: 428.0 + gy * 72.0, w: 64.0, h: 64.0 });
            }
            rects.push(Rect { x: 242.0, y: 876.0, w: 140.0, h: 60.0 }); // 36: Space
            rects.push(Rect { x: 392.0, y: 876.0, w: 120.0, h: 60.0 }); // 37: Del
            rects.push(Rect { x: 522.0, y: 876.0, w: 140.0, h: 60.0 }); // 38: Clear
            rects.push(Rect { x: 1450.0, y: 332.0, w: 390.0, h: 40.0 }); // 39: Only now
            let w = laptop.global::<Watch>();
            let lib_n = w.get_library().row_count().min(6);
            for i in 0..lib_n {
                rects.push(Rect { x: 720.0, y: 456.0 + i as f32 * 88.0, w: 548.0, h: 88.0 });
            }
            let inc_n = w.get_included().row_count().min(6);
            for i in 0..inc_n {
                rects.push(Rect { x: 1298.0, y: 456.0 + i as f32 * 88.0, w: 548.0, h: 88.0 });
            }
            rects
        }
        Page::Settings => {
            let tv = laptop.global::<TvUi>();
            if tv.get_confirm_quit() {
                return vec![
                    Rect { x: 808.0, y: 598.0, w: 160.0, h: 60.0 },
                    Rect { x: 984.0, y: 598.0, w: 140.0, h: 60.0 },
                ];
            }
            // The section markers, then Quit (tile SETTINGS_FIRST). The sections' own controls
            // are mouse-only in Paper.
            let mut rects = Vec::with_capacity(SETTINGS_FIRST + 1);
            for i in 0..SETTINGS_FIRST {
                rects.push(Rect { x: 240.0, y: 340.0 + i as f32 * 64.0, w: 500.0, h: 52.0 });
            }
            rects.push(Rect { x: 240.0, y: 946.0, w: 500.0, h: 72.0 });
            rects
        }
        _ => vec![Rect { x: 216.0, y: 288.0, w: 200.0, h: 60.0 }],
    }
}

fn float_tile_rects(laptop: &LaptopWindow, page: &Page) -> Vec<Rect> {
    match page {
        Page::Home => {
            let hs = laptop.global::<crate::HomeState>();
            let wo = hs.get_whats_on();
            let has_item = wo.has_item;
            let has_prog = has_item && wo.progress > 0.0;
            let mut rects = vec![
                Rect { x: 110.0, y: 490.0, w: 180.0, h: 54.0 }, // 0: Play / Resume / Search
            ];
            if has_item && has_prog {
                rects.push(Rect { x: 304.0, y: 490.0, w: 180.0, h: 54.0 }); // 1: From start
            }
            let up_n = hs.get_up_next().row_count().min(4);
            for i in 0..up_n {
                rects.push(Rect { x: 110.0 + i as f32 * 266.0, y: 688.0, w: 250.0, h: 140.0 });
            }
            // Quick panel header: Search, Screensaver, Sleep
            rects.push(Rect { x: 1608.0, y: 92.0, w: 56.0, h: 56.0 });
            rects.push(Rect { x: 1676.0, y: 92.0, w: 56.0, h: 56.0 });
            rects.push(Rect { x: 1744.0, y: 92.0, w: 56.0, h: 56.0 });
            // Quick panel apps (7 + All apps, 2 across)
            let apps_n = hs.get_apps_bar().row_count().min(7) + 1;
            for i in 0..apps_n {
                let col = (i % 2) as f32;
                let row = (i / 2) as f32;
                rects.push(Rect { x: 1278.0 + col * 273.0, y: 212.0 + row * 104.0, w: 261.0, h: 92.0 });
            }
            // Information tile + Just added tile
            rects.push(Rect { x: 1278.0, y: 644.0, w: 534.0, h: 116.0 });
            if hs.get_just_added().visible {
                rects.push(Rect { x: 1278.0, y: 784.0, w: 534.0, h: 96.0 });
            }
            rects
        }
        Page::Information => Vec::new(),
        Page::Apps => {
            let apps_page = laptop.global::<crate::AppsPage>();
            let n = apps_page.get_apps().row_count();
            let mut rects: Vec<Rect> = (0..n)
                .map(|i| {
                    let col = (i % 4) as f32;
                    let row = (i / 4) as f32;
                    Rect { x: 110.0 + col * 280.0, y: 180.0 + row * 240.0, w: 260.0, h: 220.0 }
                })
                .collect();
            if apps_page.get_has_last_app() {
                rects.push(Rect { x: 1250.0, y: 50.0, w: 590.0, h: 910.0 });
            }
            rects
        }
        Page::Library => {
            let lib = laptop.global::<Library>();
            if lib.get_browse_all() {
                let mut rects = vec![
                    Rect { x: 110.0, y: 50.0, w: 150.0, h: 48.0 }, // 0: Back
                    Rect { x: 280.0, y: 50.0, w: 130.0, h: 48.0 }, // 1: Movies
                    Rect { x: 420.0, y: 50.0, w: 140.0, h: 48.0 }, // 2: TV Series
                ];
                let n = laptop.global::<crate::Browse>().get_items().row_count();
                for i in 0..n {
                    rects.push(Rect {
                        x: 110.0 + (i % 5) as f32 * 316.0,
                        y: 140.0 + (i / 5) as f32 * 360.0,
                        w: 290.0,
                        h: 340.0,
                    });
                }
                rects.push(Rect { x: 1730.0, y: 140.0, w: 80.0, h: 780.0 }); // Index bar
                return rects;
            }
            let ll = laptop.global::<crate::LibraryLanding>();
            let mut rects = vec![
                Rect { x: 110.0, y: 50.0, w: 120.0, h: 48.0 }, // 0: Movies
                Rect { x: 242.0, y: 50.0, w: 130.0, h: 48.0 }, // 1: TV Series
                Rect { x: 384.0, y: 50.0, w: 140.0, h: 48.0 }, // 2: Browse all
                if ll.get_watching_now_count() > 0 {
                    Rect { x: 536.0, y: 50.0, w: 160.0, h: 48.0 } // 3: Watching now
                } else {
                    Rect { x: -1000.0, y: -1000.0, w: 0.0, h: 0.0 }
                },
            ];
            for (i, r) in ll.get_rail().iter().enumerate() {
                if r.enabled {
                    rects.push(Rect { x: 110.0 + 200.0 * i as f32, y: 118.0, w: 186.0, h: 44.0 });
                }
            }
            let grid_n = ll.get_grid().row_count();
            for i in 0..grid_n {
                rects.push(Rect {
                    x: 110.0 + (i % 4) as f32 * 270.0,
                    y: 186.0 + (i / 4) as f32 * 360.0,
                    w: 250.0,
                    h: 340.0,
                });
            }
            if grid_n > 0 {
                rects.push(Rect { x: 1278.0, y: 740.0, w: 534.0, h: 54.0 });
                if ll.get_focus().play_label == "Resume" {
                    rects.push(Rect { x: 1278.0, y: 806.0, w: 260.0, h: 54.0 });
                }
                rects.push(Rect { x: 1278.0, y: 872.0, w: 534.0, h: 54.0 });
            }
            rects
        }
        Page::Collections => {
            let n = laptop.global::<crate::Library>().get_collections().row_count();
            let mut rects = vec![Rect { x: 1580.0, y: 50.0, w: 230.0, h: 48.0 }];
            for i in 0..n {
                let col = (i % 4) as f32;
                let row = (i / 4) as f32;
                rects.push(Rect { x: 110.0 + col * 432.0, y: 140.0 + row * 380.0, w: 400.0, h: 350.0 });
            }
            rects
        }
        Page::Collection(_) => {
            let mut rects = vec![
                Rect { x: 110.0, y: 50.0, w: 160.0, h: 48.0 }, // 0: Back
                Rect { x: 110.0, y: 180.0, w: 140.0, h: 44.0 }, // 1: Decade
                Rect { x: 260.0, y: 180.0, w: 120.0, h: 44.0 }, // 2: A-Z
                Rect { x: 390.0, y: 180.0, w: 100.0, h: 44.0 }, // 3: All
                Rect { x: 500.0, y: 180.0, w: 140.0, h: 44.0 }, // 4: Unwatched
            ];
            let n = laptop.global::<crate::CollectionPageState>().get_items().row_count();
            for i in 0..n {
                rects.push(Rect {
                    x: 110.0 + (i % 5) as f32 * 340.0,
                    y: 260.0 + (i / 5) as f32 * 360.0,
                    w: 310.0,
                    h: 340.0,
                });
            }
            rects
        }
        Page::Show(_) => {
            let sp = laptop.global::<crate::ShowPageState>();
            let mut rects = vec![
                Rect { x: 110.0, y: 50.0, w: 160.0, h: 48.0 },  // 0: Back
                Rect { x: 110.0, y: 410.0, w: 180.0, h: 54.0 }, // 1: Play / Resume
                Rect { x: 304.0, y: 410.0, w: 160.0, h: 54.0 }, // 2: From start
                if sp.get_has_trailer() || sp.get_extras_count() > 0 {
                    Rect { x: 478.0, y: 410.0, w: 200.0, h: 54.0 } // 3: Trailers & extras
                } else {
                    Rect { x: -1000.0, y: -1000.0, w: 0.0, h: 0.0 }
                },
            ];
            let ep_n = sp.get_episodes().row_count();
            for i in 0..ep_n {
                rects.push(Rect {
                    x: 120.0 + (i % 4) as f32 * 398.0,
                    y: 492.0 + (i / 4) as f32 * 264.0,
                    w: 366.0,
                    h: 206.0,
                });
            }
            rects
        }
        Page::Movie => {
            let mp = laptop.global::<crate::MoviePageState>();
            let mut rects = vec![
                Rect { x: 110.0, y: 50.0, w: 160.0, h: 48.0 },  // 0: Back
                Rect { x: 110.0, y: 520.0, w: 200.0, h: 54.0 }, // 1: Play / Resume
            ];
            if mp.get_show_from_start() {
                rects.push(Rect { x: 324.0, y: 520.0, w: 180.0, h: 54.0 }); // From start
            }
            rects.push(Rect { x: 518.0, y: 520.0, w: 72.0, h: 54.0 }); // More
            if mp.get_in_collection() {
                rects.push(Rect { x: 110.0, y: 740.0, w: 260.0, h: 48.0 }); // Collection
            }
            rects.push(Rect { x: 1278.0, y: 80.0, w: 240.0, h: 48.0 }); // Segmented Cast
            rects.push(Rect { x: 1530.0, y: 80.0, w: 240.0, h: 48.0 }); // Segmented Extras
            let list_n = if mp.get_tab() == "cast" {
                mp.get_cast().row_count()
            } else {
                mp.get_extras().row_count()
            };
            for i in 0..list_n {
                rects.push(Rect { x: 1278.0, y: 156.0 + i as f32 * 76.0, w: 534.0, h: 64.0 });
            }
            rects
        }
        Page::Sports => {
            let tv = laptop.global::<TvUi>();
            let sp = laptop.global::<crate::Sports>();
            let sb = laptop.global::<crate::Scoreboard>();
            let mut rects = vec![
                Rect { x: 110.0, y: 50.0, w: 180.0, h: 48.0 }, // 0: Competitions
                Rect { x: 300.0, y: 50.0, w: 180.0, h: 48.0 }, // 1: Scoreboard
            ];
            if tv.get_sports_tab() != "scoreboard" {
                let n = sp.get_rows().row_count();
                for i in 0..n {
                    rects.push(Rect { x: 110.0, y: 136.0 + i as f32 * 82.0, w: 1560.0, h: 74.0 });
                }
            } else {
                rects.push(Rect { x: 1400.0, y: 52.0, w: 50.0, h: 44.0 }); // 2: Prev
                rects.push(Rect { x: 1462.0, y: 52.0, w: 120.0, h: 44.0 }); // 3: Today
                rects.push(Rect { x: 1594.0, y: 52.0, w: 50.0, h: 44.0 }); // 4: Next
                rects.push(Rect { x: 1656.0, y: 52.0, w: 50.0, h: 44.0 }); // 5: Refresh
                rects.push(Rect { x: 110.0, y: 140.0, w: 1560.0, h: 190.0 }); // 6: Now Bar
                let n = sb.get_rows().row_count();
                for i in 0..n {
                    rects.push(Rect { x: 110.0, y: 360.0 + i as f32 * 82.0, w: 1560.0, h: 74.0 });
                }
            }
            rects
        }
        Page::Search => (0..36)
            .map(|i| Rect { x: 110.0 + (i % 6) as f32 * 108.0, y: 306.0 + (i / 6) as f32 * 106.0, w: 86.0, h: 86.0 })
            .collect(),
        Page::DashboardPicker => dashboard_picker_rects(laptop),
        Page::QuickSwitchPicker => quick_switch_rects(laptop),
        Page::ClockFacePicker => clock_face_rects(),
        Page::Settings => {
            let mut rects: Vec<Rect> = (0..SETTINGS_FIRST)
                .map(|i| Rect { x: 134.0, y: 140.0 + i as f32 * 78.0, w: 452.0, h: 70.0 })
                .collect();
            match laptop.global::<TvUi>().get_settings_tab().as_str() {
                "sports" => rects.push(Rect { x: 672.0, y: 140.0, w: 1126.0, h: 96.0 }),
                "ticker" => rects.extend(ticker_settings_rects(672.0, 140.0, 1126.0, false)),
                _ => {}
            }
            rects
        }
    }
}

/// Settings' sections in list order: tiles 0..SETTINGS_FIRST. Each section's own controls start
/// at tile SETTINGS_FIRST (the same number as `TvUi.settings-first` in state.slint).
const SETTINGS_SECTIONS: [&str; 8] = ["display", "accounts", "sites", "sports", "ticker", "server", "diagnostics", "changelog"];
pub const SETTINGS_FIRST: usize = SETTINGS_SECTIONS.len();

/// Settings › Ticker (shared/ticker_settings.slint) with its top-left at `ox, oy` and `w` wide:
/// the source bubbles from SETTINGS_FIRST, then the five capsules. `compact`: the smaller source
/// panel (130 instead of 170), which moves the capsules up.
fn ticker_settings_rects(ox: f32, oy: f32, w: f32, compact: bool) -> Vec<Rect> {
    let slot = w / 7.0;
    let cw = (w - 64.0) / 5.0;
    let caps_y = oy + 266.0 + if compact { 130.0 } else { 170.0 } + 20.0;
    let bubbles = (0..7).map(|i| Rect { x: ox + i as f32 * slot + (slot - 140.0) / 2.0, y: oy + 48.0, w: 140.0, h: 140.0 });
    let capsules = (0..5).map(|i| Rect { x: ox + i as f32 * (cw + 16.0), y: caps_y, w: cw, h: 76.0 });
    bubbles.chain(capsules).collect()
}

/// OK on Settings › Ticker tile `idx`: a source bubble, or SHOW OVER · SKIP IN · HEADLINES FROM
/// · SPEED · STYLE.
fn activate_ticker_setting(laptop: &LaptopWindow, idx: usize) {
    let ts = laptop.global::<crate::TickerSettings>();
    let Some(i) = idx.checked_sub(SETTINGS_FIRST) else { return };
    match i {
        0..=6 => {
            if let Some((id, ..)) = crate::ticker::SOURCES.get(i) {
                ts.invoke_toggle_source((*id).into());
            }
        }
        7 => ts.invoke_cycle_show_over(),
        8 => ts.invoke_open_skip(),
        9 => ts.invoke_cycle_age(),
        10 => ts.invoke_cycle_speed(),
        11 => ts.invoke_toggle_style(),
        _ => {}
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

fn ps5_tile_rects(laptop: &LaptopWindow, page: &Page) -> Vec<Rect> {
    match page {
        Page::Home => vec![
            Rect { x: 96.0, y: 620.0, w: 220.0, h: 72.0 }, // 0: Primary button
            Rect { x: 332.0, y: 620.0, w: 200.0, h: 72.0 }, // 1: From start
            Rect { x: 1364.0, y: 590.0, w: 460.0, h: 136.0 }, // 2: Information card
        ],
        Page::Information => Vec::new(),
        Page::Apps => {
            let apps_page = laptop.global::<crate::AppsPage>();
            let n = apps_page.get_apps().row_count();
            let has_last = apps_page.get_has_last_app();
            let cols = if has_last { 5 } else { 6 };
            let pitch = if has_last { 264.0 } else { 272.0 };
            let mut rects: Vec<Rect> = (0..n)
                .map(|i| {
                    let col = (i % cols) as f32;
                    let row = (i / cols) as f32;
                    Rect {
                        x: 96.0 + col * pitch,
                        y: 196.0 + row * 214.0,
                        w: 248.0,
                        h: 186.0,
                    }
                })
                .collect();
            if has_last {
                rects.push(Rect {
                    x: 1436.0,
                    y: 196.0,
                    w: 388.0,
                    h: 240.0,
                });
            }
            rects
        }
        Page::Library => {
            let mut rects = vec![
                Rect { x: 96.0, y: 420.0, w: 180.0, h: 72.0 }, // 0: Play
                Rect { x: 292.0, y: 420.0, w: 200.0, h: 72.0 }, // 1: Show / From start
            ];
            let ll = laptop.global::<crate::LibraryLanding>();
            for i in 0..ll.get_shelf1().row_count().min(12) {
                let col = (i % 6) as f32;
                let row = (i / 6) as f32;
                rects.push(Rect {
                    x: 96.0 + col * 292.0,
                    y: 570.0 + row * 240.0,
                    w: 268.0,
                    h: 216.0,
                });
            }
            rects
        }
        Page::Show(_) => {
            let show = laptop.global::<ShowPageState>();
            let mut rects = Vec::new();
            if !show.get_scrolled() {
                rects.push(Rect { x: 128.0, y: 444.0, w: 300.0, h: 72.0 }); // 0: Resume / Play
                rects.push(Rect { x: 444.0, y: 444.0, w: 220.0, h: 72.0 }); // 1: From S1 · E1
                if show.get_has_trailer() {
                    rects.push(Rect { x: 680.0, y: 444.0, w: 204.0, h: 72.0 }); // 2: Trailer
                }
                rects.push(Rect { x: 101.0, y: 593.0, w: 180.0, h: 46.0 }); // Seasons
                if show.get_extras_count() > 0 {
                    rects.push(Rect { x: 285.0, y: 593.0, w: 160.0, h: 46.0 }); // Extras
                }
                let season_n = show.get_seasons().row_count().saturating_sub(usize::from(show.get_extras_count() > 0)).min(6);
                for i in 0..season_n {
                    rects.push(Rect { x: 96.0 + i as f32 * 292.0, y: 676.0, w: 268.0, h: 268.0 });
                }
                rects.push(Rect { x: 96.0, y: 1010.0, w: 260.0, h: 52.0 }); // Cue pill
            } else {
                rects.push(Rect { x: 128.0, y: 406.0, w: 260.0, h: 72.0 }); // 0: Resume / Play
                rects.push(Rect { x: 404.0, y: 406.0, w: 200.0, h: 72.0 }); // 1: From start
                let season_n = show.get_seasons().row_count();
                for i in 0..season_n {
                    rects.push(Rect { x: 100.0 + i as f32 * 160.0, y: 545.0, w: 152.0, h: 46.0 });
                }
                let ep_n = show.get_episodes().row_count() + usize::from(!show.get_next_season_key().is_empty());
                for i in 0..ep_n {
                    let col = (i % 6) as f32;
                    let row = (i / 6) as f32;
                    rects.push(Rect {
                        x: 96.0 + col * 292.0,
                        y: 624.0 + row * 240.0,
                        w: 268.0,
                        h: 216.0,
                    });
                }
            }
            rects
        }
        Page::Collections => {
            let n = laptop.global::<Library>().get_collections().row_count();
            (0..n)
                .map(|i| {
                    let col = (i % 6) as f32;
                    let row = (i / 6) as f32;
                    Rect {
                        x: 96.0 + col * 292.0,
                        y: 196.0 + row * 440.0,
                        w: 248.0,
                        h: 416.0,
                    }
                })
                .collect()
        }
        Page::Collection(_) => vec![
            Rect { x: 96.0, y: 540.0, w: 260.0, h: 72.0 }, // 0: Resume
            Rect { x: 372.0, y: 540.0, w: 200.0, h: 72.0 }, // 1: From start
        ],
        Page::Sports => {
            let groups = laptop.global::<crate::Scoreboard>().get_groups();
            let mut rects = Vec::new();
            let mut y = 320.0;
            for g in 0..groups.row_count() {
                if let Some(grp) = groups.row_data(g) {
                    let count = grp.cards.row_count();
                    for ci in 0..count {
                        let col = (ci % 3) as f32;
                        let row = (ci / 3) as f32;
                        rects.push(Rect {
                            x: 96.0 + col * 582.0,
                            y: y + row * 224.0,
                            w: 562.0,
                            h: 204.0,
                        });
                    }
                    let rows = count.div_ceil(3) as f32;
                    y += rows * 224.0 + 48.0;
                }
            }
            if rects.is_empty() {
                rects.push(Rect { x: 96.0, y: 208.0, w: 240.0, h: 56.0 });
            }
            rects
        }
        Page::Movie => ps5_movie_rects(laptop),
        Page::DashboardPicker => dashboard_picker_rects(laptop),
        Page::QuickSwitchPicker => quick_switch_rects(laptop),
        Page::ClockFacePicker => clock_face_rects(),
        Page::Settings => {
            // The section pills on the left.
            let mut rects: Vec<Rect> = (0..SETTINGS_FIRST)
                .map(|i| Rect { x: 96.0, y: 150.0 + i as f32 * 84.0, w: 380.0, h: 74.0 })
                .collect();
            match laptop.global::<TvUi>().get_settings_tab().as_str() {
                "sports" => rects.push(Rect { x: 540.0, y: 150.0, w: 1284.0, h: 76.0 }),
                "ticker" => rects.extend(ticker_settings_rects(540.0, 150.0, 1284.0, false)),
                _ => {}
            }
            rects
        }
        Page::Search => (0..36)
            .map(|i| {
                let col = (i % 6) as f32;
                let row = (i / 6) as f32;
                Rect {
                    x: 96.0 + col * 94.0,
                    y: 238.0 + row * 84.0,
                    w: 84.0,
                    h: 74.0,
                }
            })
            .collect(),
    }
}

fn blades_tile_rects(laptop: &LaptopWindow, page: &Page) -> Vec<Rect> {
    let tv = laptop.global::<TvUi>();
    match page {
        Page::Home => {
            let ox = 24.0;
            let oy = 24.0;
            let hs = laptop.global::<crate::HomeState>();
            let up_n = hs.get_up_next().row_count().min(4);
            let offscreen = Rect { x: -1000.0, y: -1000.0, w: 0.0, h: 0.0 };

            let hero_h = if up_n > 0 { 440.0 } else { 477.0 };
            let mut rects = vec![Rect { x: ox + 44.0, y: oy + 96.0, w: 848.0, h: hero_h }]; // 0: Hero

            // 1..=4: Up next cards
            for i in 0..4 {
                if i < up_n {
                    let cx = if i == 0 { 44.0 } else { 326.0 + (i - 1) as f32 * 193.0 };
                    let cw = if i == 0 { 268.0 } else { 179.0 };
                    rects.push(Rect { x: ox + cx, y: oy + 596.0, w: cw, h: 196.0 });
                } else {
                    rects.push(offscreen);
                }
            }

            // 5: (was Next Game; kept off screen so the numbering below stays put)
            rects.push(offscreen);

            // 6..=9: Bottom Quick actions bar (Search, Screensaver, Sleep timer, Theme)
            for i in 0..4 {
                rects.push(Rect {
                    x: ox + 44.0 + i as f32 * 365.0,
                    y: oy + 850.0,
                    w: 349.0,
                    h: 88.0,
                });
            }

            // 10..=16: Right rail Apps 2x4 stack (7 recent-first)
            let apps_y = 308.0;
            let apps_h = 488.0;
            let tile_h = (apps_h - 36.0) / 4.0;
            let bar_n = hs.get_apps_bar().row_count().min(7);
            for i in 0..7 {
                if i < bar_n {
                    rects.push(Rect {
                        x: ox + 920.0 + (i % 2) as f32 * 292.0,
                        y: oy + apps_y + (i / 2) as f32 * (tile_h + 12.0),
                        w: 276.0,
                        h: tile_h,
                    });
                } else {
                    rects.push(offscreen);
                }
            }

            // 17: All apps ›
            rects.push(Rect {
                x: ox + 920.0 + 292.0,
                y: oy + apps_y + 3.0 * (tile_h + 12.0),
                w: 276.0,
                h: tile_h,
            });
            rects
        }
        Page::Information => Vec::new(),
        Page::Apps => {
            let ox = 92.0;
            let oy = 24.0;
            let apps_page = laptop.global::<crate::AppsPage>();
            let n = apps_page.get_apps().row_count();
            let mut rects: Vec<Rect> = (0..n)
                .map(|i| Rect {
                    x: ox + 40.0 + (i % 4) as f32 * 366.0,
                    y: oy + 200.0 + (i / 4) as f32 * 218.0,
                    w: 344.0,
                    h: 166.0,
                })
                .collect();
            if apps_page.get_has_last_app() {
                rects.push(Rect { x: ox + 40.0, y: oy + 94.0, w: 440.0, h: 82.0 });
            }
            rects
        }
        Page::Library => {
            let ox = 160.0;
            let oy = 24.0;
            let lib = laptop.global::<Library>();
            let mut rects = vec![
                Rect { x: ox + 208.0, y: oy + 38.0, w: 112.0, h: 36.0 }, // 0: Movies
                Rect { x: ox + 322.0, y: oy + 38.0, w: 126.0, h: 36.0 }, // 1: TV Series
                Rect { x: ox + 450.0, y: oy + 38.0, w: 132.0, h: 36.0 },
                Rect { x: ox + 610.0, y: oy + 34.0, w: 200.0, h: 44.0 },
            ];
            if lib.get_browse_all() {
                for i in 0..28 {
                    rects.push(Rect {
                        x: ox + 48.0 + i as f32 * 44.0,
                        y: oy + 106.0,
                        w: 40.0,
                        h: 36.0,
                    });
                }
                let n = lib.get_browse_items().row_count();
                for i in 0..n {
                    rects.push(Rect {
                        x: ox + 40.0 + (i % 8) as f32 * 184.0,
                        y: oy + 210.0 + (i / 8) as f32 * 316.0,
                        w: 168.0,
                        h: 248.0,
                    });
                }
            } else {
                let lib_scroll = tv.get_lib_scroll();
                let ll = laptop.global::<LibraryLanding>();
                let s1_n = ll.get_shelf1().row_count().min(4);
                let s2_n = ll.get_shelf2().row_count().min(6);
                let s3_n = ll.get_shelf3().row_count().min(6);
                let s2_y = oy + 452.0 + if s1_n > 0 { 316.0 } else { 10.0 } + 36.0;
                let s3_y = s2_y + if s2_n > 0 { 276.0 } else { 0.0 };
                for i in 0..s1_n {
                    rects.push(Rect {
                        x: ox + 40.0 + i as f32 * 384.0,
                        y: oy + 492.0 - lib_scroll,
                        w: 368.0,
                        h: 206.0,
                    });
                }
                for i in 0..s2_n {
                    rects.push(Rect {
                        x: ox + 148.0 + i as f32 * 256.0,
                        y: s2_y - lib_scroll,
                        w: 134.0,
                        h: 200.0,
                    });
                }
                for i in 0..s3_n {
                    rects.push(Rect {
                        x: ox + 148.0 + i as f32 * 256.0,
                        y: s3_y - lib_scroll,
                        w: 134.0,
                        h: 200.0,
                    });
                }
            }
            rects
        }
        Page::Collections => {
            let ox = 228.0;
            let oy = 24.0;
            let n = laptop.global::<Library>().get_collections().row_count();
            (0..n)
                .map(|i| Rect {
                    x: ox + 40.0 + (i % 7) as f32 * 218.0,
                    y: oy + 112.0 + (i / 7) as f32 * 352.0,
                    w: 198.0,
                    h: 280.0,
                })
                .collect()
        }
        Page::Movie => blades_movie_rects(laptop),
        Page::Show(_) => {
            let ox = 228.0;
            let oy = 24.0;
            let show = laptop.global::<ShowPageState>();
            let mut rects = vec![
                Rect { x: ox + 40.0, y: oy + 304.0, w: 280.0, h: 52.0 },
                Rect { x: ox + 340.0, y: oy + 304.0, w: 170.0, h: 52.0 },
            ];
            let season_n = show.get_seasons().row_count();
            for i in 0..season_n {
                rects.push(Rect {
                    x: ox + 40.0 + i as f32 * 130.0,
                    y: oy + 380.0,
                    w: 120.0,
                    h: 42.0,
                });
            }
            let ep_n = show.get_episodes().row_count();
            for i in 0..ep_n {
                rects.push(Rect {
                    x: ox + 360.0 + (i % 3) as f32 * 384.0,
                    y: oy + 446.0 + (i / 3) as f32 * 280.0,
                    w: 366.0,
                    h: 204.0,
                });
            }
            if !show.get_next_season_label().is_empty() {
                rects.push(Rect {
                    x: ox + 360.0 + (ep_n % 3) as f32 * 384.0,
                    y: oy + 446.0 + (ep_n / 3) as f32 * 280.0,
                    w: 366.0,
                    h: 204.0,
                });
            }
            if show.get_has_trailer() {
                rects.push(Rect {
                    x: ox + 530.0,
                    y: oy + 304.0,
                    w: 180.0,
                    h: 52.0,
                });
            }
            rects
        }
        Page::Collection(_) => {
            let ox = 296.0;
            let oy = 24.0;
            let col = laptop.global::<CollectionPageState>();
            let mut rects = vec![Rect { x: ox + 40.0, y: oy + 320.0, w: 220.0, h: 48.0 }];
            let n = col.get_items().row_count();
            for i in 0..n {
                rects.push(Rect {
                    x: ox + 410.0 + (i % 3) as f32 * 366.0,
                    y: oy + 124.0 + (i / 3) as f32 * 260.0,
                    w: 348.0,
                    h: 190.0,
                });
            }
            rects
        }
        Page::Search => {
            let ox = 92.0;
            let oy = 24.0;
            let mut rects = Vec::with_capacity(51);
            for i in 0..36 {
                rects.push(Rect {
                    x: ox + 40.0 + (i % 6) as f32 * 82.0,
                    y: oy + 214.0 + (i / 6) as f32 * 80.0,
                    w: 72.0,
                    h: 70.0,
                });
            }
            for i in 0..3 {
                rects.push(Rect {
                    x: ox + 40.0 + i as f32 * 166.0,
                    y: oy + 706.0,
                    w: 154.0,
                    h: 58.0,
                });
            }
            let n = laptop.global::<Watch>().get_included().row_count().min(12);
            for i in 0..n {
                rects.push(Rect {
                    x: ox + 568.0 + (i % 4) as f32 * 238.0,
                    y: oy + 172.0 + (i / 4) as f32 * 268.0,
                    w: 222.0,
                    h: 196.0,
                });
            }
            rects
        }
        Page::Sports => {
            let ox = 296.0;
            let oy = 24.0;
            let mut rects = vec![
                Rect { x: ox + 200.0, y: oy + 38.0, w: 144.0, h: 36.0 },
                Rect { x: ox + 346.0, y: oy + 38.0, w: 126.0, h: 36.0 },
            ];
            if tv.get_sports_tab() == "scoreboard" {
                let sb = laptop.global::<Scoreboard>();
                let offscreen = Rect { x: -1000.0, y: -1000.0, w: 0.0, h: 0.0 };
                rects.push(Rect { x: ox + 44.0, y: oy + 100.0, w: 44.0, h: 44.0 });   // 2: Prev
                rects.push(Rect { x: ox + 220.0, y: oy + 100.0, w: 44.0, h: 44.0 });  // 3: Next
                rects.push(if !sb.get_is_today() {
                    Rect { x: ox + 280.0, y: oy + 96.0, w: 96.0, h: 52.0 }
                } else {
                    offscreen
                }); // 4: Today
                rects.push(Rect { x: ox + 388.0, y: oy + 96.0, w: 240.0, h: 52.0 }); // 5: Dropdown
                rects.push(Rect { x: ox + 640.0, y: oy + 96.0, w: 124.0, h: 52.0 }); // 6: Refresh

                let groups = sb.get_groups();
                let mut y = oy + 170.0;
                for gi in 0..groups.row_count() {
                    if let Some(grp) = groups.row_data(gi) {
                        y += 46.0;
                        let cards = grp.cards;
                        let n = cards.row_count();
                        for ci in 0..n {
                            if let Some(c) = cards.row_data(ci) {
                                let col = (ci % 3) as f32;
                                let row = (ci / 3) as f32;
                                let cx = ox + 40.0 + col * 490.0;
                                let cy = y + row * 236.0;
                                rects.push(Rect { x: cx + 260.0, y: cy + 174.0, w: 92.0, h: 38.0 });
                                if !c.game_url.is_empty() {
                                    rects.push(Rect { x: cx + 360.0, y: cy + 174.0, w: 92.0, h: 38.0 });
                                }
                            }
                        }
                        y += n.div_ceil(3) as f32 * 236.0 + 14.0;
                    }
                }
            }
            rects
        }
        Page::DashboardPicker => dashboard_picker_rects(laptop),
        Page::QuickSwitchPicker => quick_switch_rects(laptop),
        Page::ClockFacePicker => clock_face_rects(),
        Page::Settings => {
            // One blade fewer on the left while the Sports tab is hidden.
            let ox = if laptop.global::<SportsSettings>().get_tab_visible() { 364.0 } else { 296.0 };
            let oy = 24.0;
            let mut rects = (0..SETTINGS_FIRST)
                .map(|i| Rect {
                    x: ox + 40.0,
                    y: oy + 106.0 + i as f32 * 56.0,
                    w: 240.0,
                    h: 48.0,
                })
                .collect::<Vec<_>>();
            match tv.get_settings_tab().as_str() {
                "accounts" => {
                    let n = laptop.global::<Accounts>().get_accounts().row_count();
                    for i in 0..n {
                        rects.push(Rect {
                            x: ox + 316.0 + (i % 2) as f32 * 610.0,
                            y: oy + 106.0 + (i / 2) as f32 * 144.0,
                            w: 590.0,
                            h: 128.0,
                        });
                    }
                }
                "sites" => {
                    rects.push(Rect { x: ox + 1420.0, y: oy + 106.0, w: 140.0, h: 40.0 });
                    let n = laptop.global::<Accounts>().get_sites().row_count();
                    for i in 0..n {
                        rects.push(Rect {
                            x: ox + 316.0,
                            y: oy + 162.0 + i as f32 * 64.0,
                            w: 1232.0,
                            h: 56.0,
                        });
                    }
                }
                "server" => {
                    rects.push(Rect { x: ox + 1420.0, y: oy + 106.0, w: 140.0, h: 40.0 });
                }
                "sports" => {
                    // SETTINGS_FIRST: Sports tab (shown/hidden)
                    rects.push(Rect { x: ox + 316.0, y: oy + 106.0, w: 820.0, h: 82.0 });
                }
                "ticker" => rects.extend(ticker_settings_rects(ox + 316.0, oy + 106.0, 1232.0, true)),
                "diagnostics" | "changelog" => {}
                _ => {
                    rects.extend([
                        Rect { x: ox + 316.0, y: oy + 106.0, w: 820.0, h: 82.0 },
                        Rect { x: ox + 316.0, y: oy + 200.0, w: 820.0, h: 82.0 },
                        Rect { x: ox + 316.0, y: oy + 294.0, w: 820.0, h: 82.0 },
                        Rect { x: ox + 316.0, y: oy + 388.0, w: 820.0, h: 82.0 },
                        Rect { x: ox + 1168.0, y: oy + 486.0, w: 392.0, h: 56.0 },
                        Rect { x: ox + 1168.0, y: oy + 554.0, w: 392.0, h: 56.0 },
                        Rect { x: ox + 1168.0, y: oy + 190.0, w: 392.0, h: 254.0 },
                        Rect { x: ox + 316.0, y: oy + 482.0, w: 820.0, h: 82.0 }, // 13: Sleep warning
                    ]);
                    let places_n = laptop.global::<Display>().get_places().row_count().min(4);
                    for i in 0..places_n {
                        rects.push(Rect {
                            x: ox + 316.0,
                            y: oy + 680.0 + i as f32 * 54.0,
                            w: 820.0,
                            h: 46.0,
                        });
                    }
                    for _ in places_n..4 {
                        rects.push(Rect { x: -1000.0, y: -1000.0, w: 0.0, h: 0.0 });
                    }
                    rects.push(Rect { x: ox + 1168.0, y: oy + 622.0, w: 392.0, h: 56.0 }); // 19: Startup animation
                    rects.push(Rect { x: ox + 1168.0, y: oy + 690.0, w: 392.0, h: 56.0 }); // 20: Preview startup animation
                    rects.push(Rect { x: -1000.0, y: -1000.0, w: 0.0, h: 0.0 }); // 21: Quick switch (hidden)
                    rects.push(Rect { x: ox + 1168.0, y: oy + 758.0, w: 392.0, h: 56.0 }); // 22: Screensaver clock
                    rects.push(Rect { x: ox + 1168.0, y: oy + 826.0, w: 392.0, h: 56.0 }); // 23: Preview screensaver
                    rects.push(if crate::setup::ENABLED {
                        Rect { x: ox + 1168.0, y: oy + 894.0, w: 392.0, h: 56.0 } // 24: Run setup again
                    } else {
                        Rect { x: -1000.0, y: -1000.0, w: 0.0, h: 0.0 } // 24: Run setup again (setup off)
                    });
                }
            }
            rects
        }
    }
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
    let ui = laptop.global::<Display>().get_dashboard_ui();
    if ui == "blades" {
        return blades_tile_rects(laptop, page);
    }
    if ui == "ps5" {
        return ps5_tile_rects(laptop, page);
    }
    if ui == "orbit" {
        return orbit_tile_rects(laptop, page);
    }
    if ui == "float" {
        return float_tile_rects(laptop, page);
    }
    if ui == "paper" {
        return paper_tile_rects(laptop, page);
    }
    if ui == "gnome" {
        return gnome_tile_rects(laptop, page);
    }
    if ui == "river" {
        return river_tile_rects(laptop, page);
    }
    if ui == "metro" {
        return metro_tile_rects(laptop, page);
    }
    debug_assert!(false, "unknown dashboard_ui: {ui}");
    metro_tile_rects(laptop, page)
}

fn river_tile_rects(laptop: &LaptopWindow, page: &Page) -> Vec<Rect> {
    match page {
        Page::DashboardPicker => dashboard_picker_rects(laptop),
        Page::QuickSwitchPicker => quick_switch_rects(laptop),
        Page::ClockFacePicker => clock_face_rects(),
        _ => Vec::new(),
    }
}

fn metro_tile_rects(laptop: &LaptopWindow, page: &Page) -> Vec<Rect> {
    let tv = laptop.global::<TvUi>();
    let dash = laptop.global::<Dash>();
    match page {
        Page::Home => {
            let hs = laptop.global::<crate::HomeState>();
            let offscreen = Rect { x: -1000.0, y: -1000.0, w: 0.0, h: 0.0 };
            let mut rects = vec![
                Rect { x: 80.0, y: 228.0, w: 820.0, h: 548.0 }, // 0: What's On
                Rect { x: 80.0, y: 788.0, w: 404.0, h: 230.0 }, // 1: Information
                if hs.get_just_added().visible {
                    Rect { x: 496.0, y: 788.0, w: 404.0, h: 230.0 } // 2: Just added
                } else {
                    offscreen
                },
            ];
            let up_n = hs.get_up_next().row_count().min(4);
            for i in 0..4 {
                rects.push(if i < up_n {
                    Rect { x: 956.0, y: 290.0 + i as f32 * 134.0, w: 500.0, h: 112.0 }
                } else {
                    offscreen
                });
            }
            let apps_n = hs.get_apps_bar().row_count().min(8);
            for i in 0..8 {
                rects.push(if i < apps_n {
                    let col = (i % 3) as f32;
                    let row = (i / 3) as f32;
                    Rect { x: 1512.0 + col * 112.0, y: 286.0 + row * 112.0, w: 104.0, h: 104.0 }
                } else {
                    offscreen
                });
            }
            rects.push(Rect { x: 1512.0 + 2.0 * 112.0, y: 286.0 + 2.0 * 112.0, w: 104.0, h: 104.0 }); // 15: All apps
            let sports_live = laptop.global::<SportsSettings>().get_tab_visible()
                && laptop.global::<Scoreboard>().get_live_lines().row_count() > 0;
            rects.push(if sports_live {
                Rect { x: 1512.0, y: 634.0, w: 328.0, h: 150.0 } // 16: Sports live tile
            } else {
                offscreen
            });
            let links_y = if sports_live { 802.0 } else { 634.0 };
            rects.push(Rect { x: 1512.0, y: links_y, w: 328.0, h: 48.0 }); // 17: search
            rects.push(Rect { x: 1512.0, y: links_y + 52.0, w: 328.0, h: 48.0 }); // 18: screensaver
            rects.push(Rect { x: 1512.0, y: links_y + 104.0, w: 328.0, h: 48.0 }); // 19: sleep timer
            rects
        }
        Page::Information => vec![Rect { x: 1400.0, y: 656.0, w: 220.0, h: 64.0 }],
        Page::Apps => {
            let apps_page = laptop.global::<crate::AppsPage>();
            let n = apps_page.get_apps().row_count();
            let rows_per_col = n.div_ceil(2).max(1);
            let mut rects: Vec<Rect> = (0..n)
                .map(|i| {
                    let col = if i < rows_per_col { 0.0 } else { 1.0 };
                    let row = if i < rows_per_col { i } else { i - rows_per_col } as f32;
                    Rect {
                        x: 80.0 + col * 590.0,
                        y: 290.0 + row * 114.0,
                        w: 530.0,
                        h: 96.0,
                    }
                })
                .collect();
            if apps_page.get_has_last_app() {
                rects.push(Rect { x: 1280.0, y: 290.0, w: 560.0, h: 300.0 });
            }
            rects
        }
        Page::Collections => {
            let n = laptop.global::<Library>().get_collections().row_count();
            (0..n)
                .map(|i| Rect {
                    // collections.slint: 206 × 309, x pitch 222, row pitch 329
                    x: 80.0 + (i % 8) as f32 * 222.0,
                    y: 280.0 + (i / 8) as f32 * 329.0,
                    w: 206.0,
                    h: 309.0,
                })
                .collect()
        }
        Page::Sports => {
            // sports.slint: sub-pivot at y 212; day nav + refresh right of it; league
            // filter line at y 300; columns from y 360 (600 apart, header 54 + 12,
            // cards 110 + 12). Index = focus id: 0..=6 controls, 7.. cards with a URL.
            let mut rects = vec![
                Rect { x: 80.0, y: 212.0, w: 300.0, h: 76.0 },  // 0: scoreboard
                Rect { x: 428.0, y: 212.0, w: 380.0, h: 76.0 }, // 1: competitions
            ];
            if tv.get_sports_tab() == "scoreboard" {
                let sb = laptop.global::<Scoreboard>();
                let offscreen = Rect { x: -1000.0, y: -1000.0, w: 0.0, h: 0.0 };
                rects.push(Rect { x: 1420.0, y: 226.0, w: 30.0, h: 44.0 }); // 2: prev day
                rects.push(Rect { x: 1680.0, y: 226.0, w: 30.0, h: 44.0 }); // 3: next day
                rects.push(offscreen); // 4: today (no Metro control)
                rects.push(Rect { x: 80.0, y: 300.0, w: 1200.0, h: 40.0 }); // 5: league filter
                rects.push(Rect { x: 1740.0, y: 226.0, w: 100.0, h: 44.0 }); // 6: refresh

                let groups = sb.get_groups();
                for gi in 0..groups.row_count() {
                    let Some(grp) = groups.row_data(gi) else { continue };
                    let cards = grp.cards;
                    for ci in 0..cards.row_count() {
                        if cards.row_data(ci).is_some_and(|c| c.game_focus_id > 0) {
                            rects.push(Rect {
                                x: 80.0 + gi as f32 * 600.0,
                                y: 360.0 + 66.0 + ci as f32 * 122.0,
                                w: 560.0,
                                h: 110.0,
                            });
                        }
                    }
                }
            }
            rects
        }
        Page::Library => {
            let lib = laptop.global::<Library>();
            if lib.get_browse_all() {
                let mut rects = vec![
                    Rect { x: 80.0, y: 212.0, w: 160.0, h: 76.0 },  // 0: Movies
                    Rect { x: 276.0, y: 212.0, w: 200.0, h: 76.0 }, // 1: TV Series
                    Rect { x: 512.0, y: 212.0, w: 240.0, h: 76.0 }, // 2: Browse all
                    Rect { x: 1620.0, y: 212.0, w: 220.0, h: 64.0 }, // 3: Back to library
                ];
                let br = laptop.global::<crate::Browse>();
                let counts = br.get_letter_counts();
                let offscreen = Rect { x: -1000.0, y: -1000.0, w: 0.0, h: 0.0 };
                for i in 0..28 {
                    let has = i == 0 || counts.row_data(i).unwrap_or(0) > 0;
                    rects.push(if has {
                        Rect {
                            x: 80.0 + (i % 4) as f32 * 70.0,
                            y: 310.0 + (i / 4) as f32 * 70.0,
                            w: 64.0,
                            h: 64.0,
                        }
                    } else {
                        offscreen
                    });
                }
                let n = br.get_items().row_count();
                for i in 0..n {
                    rects.push(Rect {
                        x: 400.0 + (i % 2) as f32 * 736.0,
                        y: 354.0 + (i / 2) as f32 * 86.0,
                        w: 700.0,
                        h: 74.0,
                    });
                }
                return rects;
            }
            let ll = laptop.global::<LibraryLanding>();
            let is_start = lib.get_media_tab() == "tv" && ll.get_rail_idx() == 1;
            let mut rects = vec![
                Rect { x: 80.0, y: 212.0, w: 160.0, h: 76.0 },  // 0: Movies
                Rect { x: 276.0, y: 212.0, w: 200.0, h: 76.0 }, // 1: TV Series
                Rect { x: 512.0, y: 212.0, w: 240.0, h: 76.0 }, // 2: Browse all
                Rect { x: -1000.0, y: -1000.0, w: 0.0, h: 0.0 }, // 3: unused
            ];
            let rail = ll.get_rail();
            let rail_n = rail.row_count();
            for i in 0..rail_n {
                if rail.row_data(i).map(|r| r.enabled).unwrap_or(false) {
                    rects.push(Rect { x: 1000.0 + i as f32 * 260.0, y: 222.0, w: 240.0, h: 42.0 });
                }
            }
            let grid_n = ll.get_grid().row_count();
            for i in 0..grid_n {
                if is_start {
                    rects.push(Rect {
                        x: 80.0 + (i % 3) as f32 * 396.0,
                        y: 300.0 + (i / 3) as f32 * 310.0,
                        w: 378.0,
                        h: 286.0,
                    });
                } else {
                    rects.push(Rect {
                        x: 80.0 + (i % 6) as f32 * 199.0,
                        y: 300.0 + (i / 6) as f32 * 344.0,
                        w: 183.0,
                        h: 275.0,
                    });
                }
            }
            if grid_n > 0 {
                let mut bx = 1320.0;
                rects.push(Rect { x: bx, y: 954.0, w: 180.0, h: 64.0 }); // play/resume
                bx += 196.0;
                if ll.get_focus().play_label == "Resume" {
                    rects.push(Rect { x: bx, y: 954.0, w: 180.0, h: 64.0 }); // from start
                    bx += 196.0;
                }
                rects.push(Rect { x: bx, y: 954.0, w: 64.0, h: 64.0 }); // ···
            }
            rects
        }
        Page::Movie => {
            let mp = laptop.global::<MoviePageState>();
            let mut rects = vec![Rect { x: 80.0, y: 928.0, w: 200.0, h: 64.0 }]; // 0: Play/Resume
            let mut bx = 296.0;
            if mp.get_show_from_start() {
                rects.push(Rect { x: bx, y: 928.0, w: 200.0, h: 64.0 });
                bx += 216.0;
            }
            if mp.get_has_trailer() {
                rects.push(Rect { x: bx, y: 928.0, w: 180.0, h: 64.0 });
            }
            if mp.get_in_collection() {
                rects.push(Rect { x: 1070.0, y: 912.0, w: 770.0, h: 92.0 });
            }
            rects.push(Rect { x: 700.0, y: 928.0, w: 120.0, h: 64.0 }); // ···
            rects
        }
        Page::Show(_) => {
            let show = laptop.global::<ShowPageState>();
            let mut rects = vec![
                Rect { x: 80.0, y: 928.0, w: 200.0, h: 64.0 },  // 0: Resume / Play
                Rect { x: 296.0, y: 928.0, w: 200.0, h: 64.0 }, // 1: From start
            ];
            let season_n = show.get_seasons().row_count();
            for i in 0..season_n {
                rects.push(Rect { x: 80.0 + i as f32 * 220.0, y: 94.0, w: 180.0, h: 76.0 });
            }
            let ep_n = show.get_episodes().row_count();
            for i in 0..ep_n {
                rects.push(Rect { x: 800.0, y: 220.0 + i as f32 * 64.0, w: 1040.0, h: 58.0 });
            }
            rects
        }
        Page::Collection(_) => {
            let col = laptop.global::<CollectionPageState>();
            let mut rects = vec![
                Rect { x: 80.0, y: 600.0, w: 240.0, h: 64.0 },  // 0: Play next
                Rect { x: 80.0, y: 680.0, w: 240.0, h: 64.0 },  // 1: Order
                Rect { x: 336.0, y: 680.0, w: 240.0, h: 64.0 }, // 2: Hide watched
            ];
            let n = col.get_items().row_count();
            for i in 0..n {
                rects.push(Rect {
                    x: 720.0 + (i % 2) as f32 * 575.0,
                    y: 210.0 + (i / 2) as f32 * 106.0,
                    w: 545.0,
                    h: 92.0,
                });
            }
            rects
        }
        Page::Search => {
            let mut rects = Vec::with_capacity(48);
            for i in 0..36 {
                rects.push(Rect {
                    x: 80.0 + (i % 6) as f32 * 76.0,
                    y: 320.0 + (i / 6) as f32 * 76.0,
                    w: 64.0,
                    h: 64.0,
                });
            }
            rects.push(Rect { x: 80.0, y: 784.0, w: 140.0, h: 64.0 });
            rects.push(Rect { x: 232.0, y: 784.0, w: 140.0, h: 64.0 });
            rects.push(Rect { x: 384.0, y: 784.0, w: 140.0, h: 64.0 });
            let res_n = laptop.global::<Watch>().get_included().row_count().min(8);
            for i in 0..res_n {
                rects.push(Rect {
                    x: 720.0,
                    y: 280.0 + i as f32 * 92.0,
                    w: 1100.0,
                    h: 80.0,
                });
            }
            rects
        }
        Page::DashboardPicker => dashboard_picker_rects(laptop),
        Page::QuickSwitchPicker => quick_switch_rects(laptop),
        Page::ClockFacePicker => clock_face_rects(),
        Page::Settings => {
            let mut rects: Vec<Rect> = (0..SETTINGS_FIRST)
                .map(|i| Rect { x: 80.0, y: 224.0 + i as f32 * 86.0, w: 540.0, h: 74.0 })
                .collect();
            match tv.get_settings_tab().as_str() {
                "accounts" => {
                    // settings.slint accounts panel (content top = y 224; layout comment there).
                    let acc = laptop.global::<Accounts>();
                    let disp = laptop.global::<Display>();
                    let n = acc.get_accounts().row_count();
                    for i in 0..n {
                        rects.push(Rect { x: 710.0, y: 288.0 + i as f32 * 88.0, w: 1130.0, h: 78.0 });
                    }
                    let edit_h = if acc.get_editing().is_empty() { 0.0 } else { 140.0 };
                    let w0 = 224.0 + 64.0 + n as f32 * 88.0 + edit_h;
                    rects.push(Rect { x: 710.0, y: w0 + 80.0, w: 1130.0, h: 78.0 }); // first+n: units
                    rects.push(Rect { x: 710.0, y: w0 + 168.0, w: 1130.0, h: 78.0 }); // first+n+1: location
                    let msg_h = if disp.get_place_searching() || !disp.get_place_message().is_empty() { 44.0 } else { 0.0 };
                    for i in 0..disp.get_places().row_count() {
                        // first+n+2+i: place matches
                        rects.push(Rect { x: 710.0, y: w0 + 256.0 + msg_h + i as f32 * 64.0, w: 1130.0, h: 56.0 });
                    }
                }
                "sites" => {
                    rects.push(Rect { x: 710.0, y: 286.0, w: 300.0, h: 64.0 });
                    let n = laptop.global::<Accounts>().get_sites().row_count();
                    for i in 0..n {
                        rects.push(Rect {
                            x: 710.0 + (i % 2) as f32 * 570.0,
                            y: 376.0 + (i / 2) as f32 * 82.0,
                            w: 540.0,
                            h: 72.0,
                        });
                    }
                }
                "sports" => rects.push(Rect { x: 710.0, y: 286.0, w: 1130.0, h: 82.0 }),
                "ticker" => rects.extend(ticker_settings_rects(710.0, 286.0, 1130.0, true)),
                "server" => {
                    rects.push(Rect { x: 710.0, y: 286.0, w: 300.0, h: 64.0 });
                }
                // "run setup again" only exists when first-run setup is enabled.
                "diagnostics" if laptop.global::<crate::FirstRun>().get_enabled() => {
                    rects.push(Rect { x: 710.0, y: 286.0, w: 300.0, h: 64.0 });
                }
                "diagnostics" | "changelog" => {}
                _ => {
                    for i in 0..7 {
                        rects.push(Rect { x: 710.0, y: 286.0 + i as f32 * 96.0, w: 1130.0, h: 82.0 });
                    }
                }
            }
            rects
        }
    }
}

fn hover_tile(laptop: &LaptopWindow, idx: usize) {
    STATE.with_borrow_mut(|s| {
        s.shell.bar_focused = false;
        s.shell.focused_tile = idx;
        s.last_key = Instant::now();
    });
    // Update focus ring without jumping panorama scroll out from under the cursor.
    let tv = laptop.global::<TvUi>();
    tv.set_bar_focused(false);
    tv.set_focused_tile(idx as i32);
    if tv.get_screen() == "library" {
        // GNOME numbers its posters from tile 3 and drives Details itself (shelves and Browse all);
        // the shared landing path below assumes tile 4 and would show the previous poster.
        if laptop.global::<Display>().get_dashboard_ui() == "gnome" {
            gnome_library_follow_focus(laptop, idx);
        } else if !laptop.global::<Library>().get_browse_all() && idx >= 4 {
            laptop.global::<LibraryLanding>().invoke_focus_changed(idx as i32);
        }
    }
}

fn scroll_library_to_focus(laptop: &LaptopWindow, idx: usize) {
    if laptop.global::<Display>().get_dashboard_ui() == "orbit" {
        return;
    }
    let tv = laptop.global::<TvUi>();
    if idx < 4 {
        STATE.with_borrow_mut(|s| s.lib_scroll = 0.0);
        tv.set_lib_scroll(0.0);
        return;
    }
    let rects = tile_rects(laptop, &Page::Library);
    STATE.with_borrow_mut(|s| {
        let Some(&r) = rects.get(idx) else { return };
        let abs_y = r.y + s.lib_scroll;
        let vert = Rect { x: abs_y - 486.0, y: 0.0, w: r.h, h: r.w };
        s.lib_scroll = focus::panorama_scroll(vert, s.lib_scroll, 594.0, 16.0);
        tv.set_lib_scroll(s.lib_scroll);
    });
}

fn scroll_show_to_focus(laptop: &LaptopWindow) {
    let tv = laptop.global::<TvUi>();
    let rects = tile_rects(laptop, &Page::Show(String::new()));
    let ui = laptop.global::<Display>().get_dashboard_ui();
    let is_ps5 = ui == "ps5";
    let is_float = ui == "float";
    let is_metro = ui == "metro";
    STATE.with_borrow_mut(|s| {
        let Some(&r) = rects.get(s.shell.focused_tile) else { return };
        let show = laptop.global::<ShowPageState>();
        if is_float {
            if s.shell.focused_tile >= 4 {
                let vert = Rect { x: r.y - 480.0, y: 0.0, w: 244.0, h: r.w };
                s.show_scroll = focus::panorama_scroll(vert, s.show_scroll, 468.0, 12.0);
            } else {
                s.show_scroll = 0.0;
            }
            tv.set_show_scroll(s.show_scroll);
            return;
        }
        let season_n = show.get_seasons().row_count();
        let grid_base = 2 + season_n;
        if is_metro {
            // Metro: one column of 64 px rows from y 220, 800 px viewport (show.slint).
            if s.shell.focused_tile >= grid_base {
                let vert = Rect { x: r.y - 220.0, y: 0.0, w: r.h, h: r.w };
                s.show_scroll = focus::panorama_scroll(vert, s.show_scroll, 794.0, 16.0);
            } else {
                s.show_scroll = 0.0;
            }
        } else if is_ps5 {
            if show.get_scrolled() && s.shell.focused_tile >= grid_base {
                let vert = Rect { x: r.y - 624.0, y: 0.0, w: r.h, h: r.w };
                s.show_scroll = focus::panorama_scroll(vert, s.show_scroll, 440.0, 16.0);
            } else if !show.get_scrolled() {
                s.show_scroll = 0.0;
            }
        } else if s.shell.focused_tile >= grid_base {
            show.set_scrolled(true);
            let vert = Rect { x: r.y - 244.0, y: 0.0, w: r.h, h: r.w };
            s.show_scroll = focus::panorama_scroll(vert, s.show_scroll.max(456.0), 804.0, 16.0);
        } else {
            show.set_scrolled(false);
            s.show_scroll = 0.0;
        }
        tv.set_show_scroll(s.show_scroll);
    });
}

fn scroll_panorama(laptop: &LaptopWindow, delta: f32) {
    let tv = laptop.global::<TvUi>();
    let step = -delta * 2.0;
    STATE.with_borrow_mut(|s| {
        s.last_key = Instant::now();
        match s.shell.current() {
            Page::Home => {
                s.cw_scroll = (s.cw_scroll + step).clamp(0.0, 2400.0);
                tv.set_cw_scroll(s.cw_scroll);
            }
            Page::Library => {
                let lib = laptop.global::<Library>();
                let max_scroll = if lib.get_browse_all() {
                    if laptop.global::<Display>().get_dashboard_ui() == "metro" {
                        // Metro list: two columns, 86 px rows, 676 px viewport (browse.slint).
                        let n = laptop.global::<crate::Browse>().get_items().row_count();
                        let rows = n.div_ceil(2) as f32;
                        (6.0 + rows * 86.0 - 676.0).max(0.0)
                    } else {
                        4000.0
                    }
                } else {
                let ll = laptop.global::<LibraryLanding>();
                    let s1_n = ll.get_shelf1().row_count().min(4);
                    let s2_n = ll.get_shelf2().row_count().min(6);
                    let s3_n = ll.get_shelf3().row_count().min(6);
                    let mut h: f32 = if s1_n > 0 { 322.0 } else { 10.0 };
                    if s2_n > 0 {
                        h += 301.0;
                    }
                    if s3_n > 0 {
                        h += 300.0;
                    }
                    (h - 594.0).max(0.0)
                };
                s.lib_scroll = (s.lib_scroll + step).clamp(0.0, max_scroll);
                tv.set_lib_scroll(s.lib_scroll);
            }
            Page::Collections if laptop.global::<Display>().get_dashboard_ui() == "metro" => {
                // collections.slint: rows of 329 (309 poster), 8 px top pad, 750 px viewport.
                let rows = laptop.global::<Library>().get_collections().row_count().div_ceil(8) as f32;
                let max_scroll = (8.0 + rows * 329.0 - 20.0 - 750.0).max(0.0);
                s.lib_scroll = (s.lib_scroll + step).clamp(0.0, max_scroll);
                tv.set_lib_scroll(s.lib_scroll);
            }
            Page::Apps | Page::Collections => {
                s.lib_scroll = (s.lib_scroll + step).clamp(0.0, 4000.0);
                tv.set_lib_scroll(s.lib_scroll);
            }
            Page::Movie => {
                let rects = tile_rects(laptop, &Page::Movie);
                let max_scroll = rects.last().map(|l| (l.y + l.h - 1020.0).max(0.0)).unwrap_or(0.0);
                s.show_scroll = (s.show_scroll + step).clamp(0.0, max_scroll);
                tv.set_show_scroll(s.show_scroll);
            }
            Page::Show(_) => {
                let show = laptop.global::<ShowPageState>();
                if laptop.global::<Display>().get_dashboard_ui() == "float" {
                    let ep_n = show.get_episodes().row_count();
                    let rows = ep_n.div_ceil(4);
                    let max_scroll = ((rows as f32 * 264.0 + 12.0) - 468.0).max(0.0);
                    s.show_scroll = (s.show_scroll + step).clamp(0.0, max_scroll);
                    tv.set_show_scroll(s.show_scroll);
                    return;
                }
                if laptop.global::<Display>().get_dashboard_ui() == "metro" {
                    // Metro: 64 px rows, 6 px top pad, 800 px viewport (show.slint).
                    let ep_n = show.get_episodes().row_count() as f32;
                    let max_scroll = (6.0 + ep_n * 64.0 - 800.0).max(0.0);
                    s.show_scroll = (s.show_scroll + step).clamp(0.0, max_scroll);
                    tv.set_show_scroll(s.show_scroll);
                    return;
                }
                let ep_n = show.get_episodes().row_count() + usize::from(!show.get_next_season_label().is_empty());
                let rows = ep_n.div_ceil(3);
                let bottom = 700.0 + rows.saturating_sub(1) as f32 * 380.0 + 344.0;
                let max_scroll = (bottom - 1056.0).max(0.0);
                s.show_scroll = (s.show_scroll + step).clamp(0.0, max_scroll);
                tv.set_show_scroll(s.show_scroll);
                show.set_scrolled(s.show_scroll > 40.0);
            }
            Page::Collection(_) if laptop.global::<Display>().get_dashboard_ui() == "metro" => {
                // collection.slint: rows of 106 (92 tall), 6 px top pad, 810 px viewport.
                let rows = laptop.global::<CollectionPageState>().get_items().row_count().div_ceil(2) as f32;
                let max_scroll = (6.0 + rows * 106.0 - 14.0 - 810.0).max(0.0);
                s.col_scroll = (s.col_scroll + step).clamp(0.0, max_scroll);
                tv.set_col_scroll(s.col_scroll);
            }
            Page::Collection(_) => {
                s.col_scroll = (s.col_scroll + step).clamp(0.0, 4000.0);
                tv.set_col_scroll(s.col_scroll);
            }
            Page::Sports
                if laptop.global::<Display>().get_dashboard_ui() == "metro" && tv.get_sports_tab() == "scoreboard" =>
            {
                // sports.slint columns: header 54 + 12, cards 110 + 12, 660 px viewport;
                // all columns scroll together, so the tallest one sets the limit.
                let groups = laptop.global::<Scoreboard>().get_groups();
                let tallest = (0..groups.row_count())
                    .filter_map(|i| groups.row_data(i))
                    .map(|g| g.cards.row_count())
                    .max()
                    .unwrap_or(0) as f32;
                let h = 66.0 + tallest * 122.0 - 12.0;
                s.lib_scroll = (s.lib_scroll + step).clamp(0.0, (h - 660.0).max(0.0));
                tv.set_lib_scroll(s.lib_scroll);
            }
            Page::Sports
                if laptop.global::<Display>().get_dashboard_ui() == "metro" && tv.get_sports_tab() != "scoreboard" =>
            {
                // sports.slint competitions: rows 64 (game) / 44 (header), spacing 10, 720 px viewport.
                let rows = laptop.global::<Sports>().get_rows();
                let h: f32 = (0..rows.row_count())
                    .filter_map(|i| rows.row_data(i))
                    .map(|r| if r.kind == "game" { 74.0 } else { 54.0 })
                    .sum::<f32>()
                    - 10.0;
                s.lib_scroll = (s.lib_scroll + step).clamp(0.0, (h - 720.0).max(0.0));
                tv.set_lib_scroll(s.lib_scroll);
            }
            Page::Sports => {
                s.lib_scroll = (s.lib_scroll + step).clamp(0.0, 12000.0);
                tv.set_lib_scroll(s.lib_scroll);
            }
            Page::Settings if tv.get_settings_tab() == "sites" => {
                let rows = laptop.global::<Accounts>().get_sites().row_count().div_ceil(2);
                let max_scroll = (rows as f32 * 144.0 + 32.0 - 836.0).max(0.0);
                s.lib_scroll = (s.lib_scroll + step).clamp(0.0, max_scroll);
                tv.set_lib_scroll(s.lib_scroll);
            }
            Page::Settings
                if tv.get_settings_tab() == "accounts" && laptop.global::<Display>().get_dashboard_ui() == "metro" =>
            {
                // settings.slint accounts panel height (layout comment there), 780 px viewport.
                let acc = laptop.global::<Accounts>();
                let disp = laptop.global::<Display>();
                let n = acc.get_accounts().row_count() as f32;
                let edit_h = if acc.get_editing().is_empty() { 0.0 } else { 140.0 };
                let msg_h = if disp.get_place_searching() || !disp.get_place_message().is_empty() { 44.0 } else { 0.0 };
                let places = disp.get_places().row_count() as f32;
                let h = 64.0 + n * 88.0 + edit_h + 256.0 + msg_h + places * 64.0;
                s.lib_scroll = (s.lib_scroll + step).clamp(0.0, (h - 780.0).max(0.0));
                tv.set_lib_scroll(s.lib_scroll);
            }
            _ => {}
        }
    });
}

fn show_nav_override(laptop: &LaptopWindow, from: usize, dir: Dir) -> Option<usize> {
    if laptop.global::<Display>().get_dashboard_ui() == "float" {
        return None;
    }
    let show = laptop.global::<ShowPageState>();
    let seasons = show.get_seasons();
    let season_n = seasons.row_count();
    let ep_n = show.get_episodes().row_count();
    let grid_base = 2 + season_n;
    let sel_key = show.get_selected_season();
    let sel_idx = (0..season_n)
        .find(|&i| seasons.row_data(i).is_some_and(|t| t.rating_key == sel_key))
        .unwrap_or(0);

    if from < 2 && dir == Dir::Down && season_n > 0 {
        return Some(2 + sel_idx);
    }
    if (2..grid_base).contains(&from) {
        match dir {
            Dir::Left if from > 2 => {
                let next = from - 1;
                if let Some(tab) = seasons.row_data(next - 2) {
                    show.invoke_select_season(tab.rating_key);
                }
                return Some(next);
            }
            Dir::Right if from + 1 < grid_base => {
                let next = from + 1;
                if let Some(tab) = seasons.row_data(next - 2) {
                    show.invoke_select_season(tab.rating_key);
                }
                return Some(next);
            }
            Dir::Down if ep_n > 0 => {
                let up_key = show.get_up_next_key();
                let eps = show.get_episodes();
                let ep_idx = (0..ep_n)
                    .find(|&i| eps.row_data(i).is_some_and(|e| e.rating_key == up_key))
                    .unwrap_or(0);
                return Some(grid_base + ep_idx);
            }
            _ => {}
        }
    }
    if from >= grid_base && (from - grid_base) < 3 && dir == Dir::Up && season_n > 0 {
        return Some(3 + sel_idx);
    }
    None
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
    let grid_n = ll.get_grid().row_count().min(6);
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

fn go_back(laptop: &LaptopWindow) -> bool {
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

fn activate_library_selection(laptop: &LaptopWindow, lib: &Library, section: &str, idx: usize) {
    lib.invoke_select(section.into(), idx as i32);
    if laptop.global::<Display>().get_dashboard_ui() == "ps5" {
        return;
    }
    let show_key = lib.get_detail().show_key;
    if !show_key.is_empty() {
        lib.invoke_close_detail();
        lib.invoke_open_show(show_key);
        STATE.with_borrow_mut(|s| s.shell.push(Page::Show(String::new())));
        sync(laptop);
    } else if let Some(item) = crate::bridge::selected()
        && item.kind == tvdash_core::models::MediaKind::Movie
        && item.source == tvdash_core::models::SourceKind::Plex
    {
        lib.invoke_close_detail();
        lib.invoke_open_movie(item.id.into());
    } else {
        lib.invoke_play_detail(false);
    }
}

fn activate_tile(laptop: &LaptopWindow, idx: usize) {
    let page = STATE.with_borrow_mut(|s| {
        s.shell.bar_focused = false;
        s.shell.focused_tile = idx;
        s.last_key = Instant::now();
        s.shell.current().clone()
    });
    if gnome_activate_chrome(laptop, idx) {
        return;
    }
    if laptop.global::<Display>().get_dashboard_ui() == "gnome" {
        match page {
            Page::Home => return gnome_activate_home(laptop, idx),
            Page::Apps => return gnome_activate_apps(laptop, idx),
            Page::Library => return gnome_activate_library(laptop, idx),
            Page::Movie => return gnome_activate_movie(laptop, idx),
            Page::Show(_) => return gnome_activate_show(laptop, idx),
            Page::Collections => return gnome_activate_colls(laptop, idx),
            Page::Collection(_) => return gnome_activate_coll(laptop, idx),
            Page::Sports => return gnome_activate_sports(laptop, idx),
            Page::Settings => return gnome_activate_settings(laptop, idx),
            Page::Information => {
                if idx == 0 {
                    laptop.global::<crate::InfoState>().invoke_check_leaf();
                }
                return;
            }
            _ => {}
        }
    }
    let tv = laptop.global::<TvUi>();
    let dash = laptop.global::<Dash>();

    match page {
        Page::Home => {
            let ui = laptop.global::<Display>().get_dashboard_ui();
            if ui == "metro" {
                let hs = laptop.global::<crate::HomeState>();
                match idx {
                    0 => hs.invoke_activate_hero(),
                    1 => {
                        STATE.with_borrow_mut(|s| {
                            s.shell.bar_focused = false;
                            s.shell.switch_tab(Tab::Information);
                        });
                        sync(laptop);
                    }
                    2 => hs.invoke_activate_just_added(),
                    3..=6 => {
                        if let Some(card) = hs.get_up_next().row_data(idx - 3) {
                            hs.invoke_activate_up_next(card.key);
                        }
                    }
                    7..=14 => {
                        if let Some(app) = hs.get_apps_bar().row_data(idx - 7) {
                            hs.invoke_launch_app(app.id);
                        }
                    }
                    15 => hs.invoke_open_apps_page(),
                    16 => {
                        tv.set_sports_tab("scoreboard".into());
                        STATE.with_borrow_mut(|s| {
                            s.shell.bar_focused = false;
                            s.shell.switch_tab(Tab::Sports);
                        });
                        sync(laptop);
                    }
                    17 => {
                        STATE.with_borrow_mut(|s| s.shell.push(Page::Search));
                        sync(laptop);
                    }
                    18 => {
                        tv.set_ambient(true);
                        crate::bridge::start_ambient(laptop);
                    }
                    19 => laptop.global::<SleepState>().invoke_open_picker(),
                    _ => {}
                }
                return;
            }
            if ui == "paper" {
                let hs = laptop.global::<crate::HomeState>();
                let wo = hs.get_whats_on();
                let hero_btns = if !wo.has_item { 0 } else if wo.progress > 0.0 { 2 } else { 1 };
                let up_n = hs.get_up_next().row_count().min(4);
                let up_base = hero_btns;
                let info_idx = up_base + up_n;
                let has_ja = hs.get_just_added().visible;
                let ja_idx = info_idx + 1;
                let apps_base = ja_idx + usize::from(has_ja);
                let apps_n = hs.get_apps_bar().row_count().min(8);
                let actions_base = apps_base + apps_n;
                if wo.has_item && idx == 0 {
                    hs.invoke_activate_hero();
                } else if wo.has_item && wo.progress > 0.0 && idx == 1 {
                    dash.invoke_transport("restart".into());
                } else if idx >= up_base && idx < up_base + up_n {
                    if let Some(card) = hs.get_up_next().row_data(idx - up_base) {
                        hs.invoke_activate_up_next(card.key);
                    }
                } else if idx == info_idx {
                    STATE.with_borrow_mut(|s| {
                        s.shell.bar_focused = false;
                        s.shell.switch_tab(Tab::Information);
                    });
                    sync(laptop);
                } else if has_ja && idx == ja_idx {
                    hs.invoke_activate_just_added();
                } else if idx >= apps_base && idx < apps_base + apps_n {
                    if let Some(app) = hs.get_apps_bar().row_data(idx - apps_base) {
                        hs.invoke_launch_app(app.id);
                    }
                } else if idx == actions_base {
                    STATE.with_borrow_mut(|s| s.shell.push(Page::Search));
                    sync(laptop);
                } else if idx == actions_base + 1 {
                    tv.set_ambient(true);
                    crate::bridge::start_ambient(laptop);
                } else if idx == actions_base + 2 {
                    laptop.global::<SleepState>().invoke_open_picker();
                } else if idx == actions_base + 3 {
                    hs.invoke_open_apps_page();
                }
                return;
            }
            if ui == "float" {
                let hs = laptop.global::<crate::HomeState>();
                let wo = hs.get_whats_on();
                let hero_btns = if wo.has_item && wo.progress > 0.0 { 2 } else { 1 };
                let up_n = hs.get_up_next().row_count().min(4);
                let up_base = hero_btns;
                let hdr_base = up_base + up_n;
                let apps_base = hdr_base + 3;
                let apps_n = hs.get_apps_bar().row_count().min(7) + 1;
                let info_idx = apps_base + apps_n;
                let ja_idx = info_idx + 1;
                if idx == 0 {
                    hs.invoke_activate_hero();
                } else if wo.has_item && wo.progress > 0.0 && idx == 1 {
                    dash.invoke_transport("restart".into());
                } else if idx >= up_base && idx < up_base + up_n {
                    if let Some(card) = hs.get_up_next().row_data(idx - up_base) {
                        hs.invoke_activate_up_next(card.key);
                    }
                } else if idx == hdr_base {
                    STATE.with_borrow_mut(|s| s.shell.push(Page::Search));
                    sync(laptop);
                } else if idx == hdr_base + 1 {
                    tv.set_ambient(true);
                    crate::bridge::start_ambient(laptop);
                } else if idx == hdr_base + 2 {
                    laptop.global::<SleepState>().invoke_open_picker();
                } else if idx >= apps_base && idx < apps_base + apps_n - 1 {
                    if let Some(app) = hs.get_apps_bar().row_data(idx - apps_base) {
                        hs.invoke_launch_app(app.id);
                    }
                } else if idx == apps_base + apps_n - 1 {
                    hs.invoke_open_apps_page();
                } else if idx == info_idx {
                    STATE.with_borrow_mut(|s| {
                        s.shell.bar_focused = false;
                        s.shell.switch_tab(Tab::Information);
                    });
                    sync(laptop);
                } else if idx == ja_idx && hs.get_just_added().visible {
                    hs.invoke_activate_just_added();
                }
                return;
            }
            if (ui == "orbit" && idx == orbit_tile_rects(laptop, &Page::Home).len().saturating_sub(1))
                || (ui == "ps5" && idx == 2)
            {
                STATE.with_borrow_mut(|s| {
                    s.shell.bar_focused = false;
                    s.shell.switch_tab(Tab::Information);
                });
                sync(laptop);
                return;
            }
            let hs = laptop.global::<crate::HomeState>();
            match idx {
                0 => hs.invoke_activate_hero(),
                1..=4 => {
                    if let Some(card) = hs.get_up_next().row_data(idx - 1) {
                        hs.invoke_activate_up_next(card.key);
                    }
                }
                5 => {
                    if hs.get_just_added().visible {
                        hs.invoke_activate_just_added();
                    }
                }
                6 => {
                    STATE.with_borrow_mut(|s| s.shell.push(Page::Search));
                    sync(laptop);
                }
                7 => {
                    tv.set_ambient(true);
                    crate::bridge::start_ambient(laptop);
                }
                8 => laptop.global::<SleepState>().invoke_open_picker(),
                9 => {
                    let next = match laptop.global::<crate::Theme>().get_mode() {
                        UiTheme::Dark => UiTheme::Aubergine,
                        UiTheme::Aubergine => UiTheme::Ku,
                        UiTheme::Ku => UiTheme::Stone,
                        UiTheme::Stone => UiTheme::Mist,
                        UiTheme::Mist => UiTheme::Dark,
                    };
                    dash.invoke_set_theme(next);
                }
                10..=16 => {
                    if let Some(app) = hs.get_apps_bar().row_data(idx - 10) {
                        hs.invoke_launch_app(app.id);
                    }
                }
                17 => hs.invoke_open_apps_page(),
                18 => {
                    STATE.with_borrow_mut(|s| {
                        s.shell.bar_focused = false;
                        s.shell.switch_tab(Tab::Information);
                    });
                    sync(laptop);
                }
                _ => {}
            }
        }
        Page::Information => {
            let ui = laptop.global::<Display>().get_dashboard_ui();
            if ui == "metro" || (ui == "paper" && idx == 0) {
                laptop.global::<crate::InfoState>().invoke_check_leaf();
            }
        }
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
                STATE.with_borrow_mut(|s| s.lib_scroll = 0.0);
                tv.set_lib_scroll(0.0);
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
                if matches!(laptop.global::<Display>().get_dashboard_ui().as_str(), "orbit" | "metro" | "paper") {
                    let br = laptop.global::<crate::Browse>();
                    if laptop.global::<Display>().get_dashboard_ui() == "paper" {
                        match idx {
                            0 => lib.invoke_set_browse_all(false),
                            1 => {
                                lib.invoke_set_media_tab("movies".into());
                                br.invoke_set_library("movies".into());
                            }
                            2 => {
                                lib.invoke_set_media_tab("tv".into());
                                br.invoke_set_library("tv".into());
                            }
                            3..=30 => br.invoke_set_letter((idx - 3) as i32),
                            _ => {
                                if let Some(item) = br.get_items().row_data(idx - 31) {
                                    br.invoke_activate(item.key);
                                }
                            }
                        }
                        return;
                    }
                    if idx == 3 {
                        lib.invoke_set_browse_all(false);
                    } else if idx < 32 {
                        STATE.with_borrow_mut(|s| s.lib_scroll = 0.0);
                        tv.set_lib_scroll(0.0);
                        br.invoke_set_letter((idx - 4) as i32);
                    } else if let Some(item) = br.get_items().row_data(idx - 32) {
                        br.invoke_activate(item.key);
                    }
                    return;
                }
                if idx < 32 {
                    let li = idx - 4;
                    let letter = match li {
                        0 => String::new(),
                        27 => "#".to_string(),
                        n => ((b'A' + (n as u8 - 1)) as char).to_string(),
                    };
                    STATE.with_borrow_mut(|s| s.lib_scroll = 0.0);
                    tv.set_lib_scroll(0.0);
                    lib.invoke_set_browse_letter(letter.into());
                } else {
                    activate_library_selection(laptop, &lib, "browse", idx - 32);
                }
                return;
            }

            if laptop.global::<Display>().get_dashboard_ui() == "metro" {
                let rail_n = ll.get_rail().iter().filter(|r| r.enabled).count();
                let grid_base = 4 + rail_n;
                let grid_n = ll.get_grid().row_count();
                let btn_base = grid_base + grid_n;
                if (4..grid_base).contains(&idx) {
                    ll.invoke_rail_selected((idx - 4) as i32);
                } else if (grid_base..btn_base).contains(&idx) {
                    ll.invoke_grid_activated((idx - grid_base) as i32);
                } else if idx >= btn_base && grid_n > 0 {
                    let b = idx - btn_base;
                    let key = ll.get_focus().rating_key;
                    if !key.is_empty() {
                        let has_from_start = ll.get_focus().play_label == "Resume";
                        if b == 0 {
                            lib.invoke_play_key(key, true);
                        } else if b == 1 && has_from_start {
                            lib.invoke_play_key(key, false);
                        } else if is_tv {
                            lib.invoke_open_show(key);
                        } else {
                            lib.invoke_open_movie(key);
                        }
                    }
                }
                return;
            }

            if laptop.global::<Display>().get_dashboard_ui() == "paper" {
                let rail = ll.get_rail();
                let mut enabled_indices = Vec::new();
                for i in 0..rail.row_count() {
                    if rail.row_data(i).is_some_and(|r| r.enabled) {
                        enabled_indices.push(i);
                    }
                }
                let has_watch = ll.get_watching_now_count() > 0;
                let grid_base = 3 + enabled_indices.len() + usize::from(has_watch);
                let grid_n = ll.get_grid().row_count();
                let detail_base = grid_base + grid_n;
                if (3..3 + enabled_indices.len()).contains(&idx) {
                    ll.invoke_rail_selected(enabled_indices[idx - 3] as i32);
                } else if has_watch && idx == 3 + enabled_indices.len() {
                    ll.invoke_open_watching_now();
                } else if (grid_base..detail_base).contains(&idx) {
                    ll.invoke_grid_activated((idx - grid_base) as i32);
                } else if grid_n > 0 && idx >= detail_base {
                    let key = ll.get_focus().rating_key;
                    if !key.is_empty() {
                        if idx == detail_base {
                            lib.invoke_play_key(key, false);
                        } else if is_tv {
                            lib.invoke_open_show(key);
                            STATE.with_borrow_mut(|s| s.shell.push(Page::Show(String::new())));
                            sync(laptop);
                        } else {
                            lib.invoke_open_movie(key);
                            STATE.with_borrow_mut(|s| s.shell.push(Page::Movie));
                            sync(laptop);
                        }
                    }
                }
                return;
            }

            if laptop.global::<Display>().get_dashboard_ui() == "orbit" {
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
                return;
            }

            let item_idx = idx - 4;
            let s1_n = ll.get_shelf1().row_count().min(4);
            let s2_n = ll.get_shelf2().row_count().min(6);
            if item_idx < s1_n {
                if let Some(row) = ll.get_shelf1().row_data(item_idx) {
                    if is_tv {
                        lib.invoke_play_key(row.rating_key, true);
                    } else {
                        lib.invoke_open_movie(row.rating_key);
                    }
                }
            } else if item_idx < s1_n + s2_n {
                let s2_idx = item_idx - s1_n;
                if let Some(row) = ll.get_shelf2().row_data(s2_idx) {
                    if is_tv {
                        lib.invoke_open_show(row.rating_key);
                        STATE.with_borrow_mut(|s| s.shell.push(Page::Show(String::new())));
                        sync(laptop);
                    } else {
                        lib.invoke_open_movie(row.rating_key);
                    }
                }
            } else {
                let s3_idx = item_idx - s1_n - s2_n;
                if let Some(row) = ll.get_shelf3().row_data(s3_idx) {
                    if is_tv {
                        lib.invoke_open_show(row.rating_key);
                        STATE.with_borrow_mut(|s| s.shell.push(Page::Show(String::new())));
                        sync(laptop);
                    } else {
                        lib.invoke_open_movie(row.rating_key);
                    }
                }
            }
        }
        Page::Movie => movie_activate_tile(laptop, idx),
        Page::Show(_) => {
            let show = laptop.global::<ShowPageState>();
            let ui = laptop.global::<Display>().get_dashboard_ui();
            if ui == "paper" {
                let season_base = if show.get_can_resume() { 2 } else { 1 };
                let season_n = show.get_seasons().row_count().min(4);
                let ep_base = season_base + season_n;
                if idx == 0 {
                    let key = show.get_up_next_key();
                    if !key.is_empty() {
                        show.invoke_play_episode(key, show.get_can_resume());
                    }
                } else if show.get_can_resume() && idx == 1 {
                    show.invoke_play_from_start();
                } else if (season_base..ep_base).contains(&idx) {
                    if let Some(s) = show.get_seasons().row_data(idx - season_base) {
                        show.invoke_select_season(s.rating_key);
                    }
                } else if idx >= ep_base {
                    if let Some(ep) = show.get_episodes().row_data(idx - ep_base) {
                        show.invoke_play_episode(ep.rating_key, !ep.watched && ep.progress > 0.0);
                    }
                }
                return;
            }
            if ui == "float" {
                match idx {
                    0 => {
                        go_back(laptop);
                    }
                    1 => {
                        let key = show.get_up_next_key();
                        if !key.is_empty() {
                            show.invoke_play_episode(key, show.get_can_resume());
                        }
                    }
                    2 => show.invoke_play_from_start(),
                    3 => {
                        if show.get_has_trailer() || show.get_extras_count() > 0 {
                            show.invoke_select_season("extras".into());
                        }
                    }
                    i if i >= 4 => {
                        if let Some(ep) = show.get_episodes().row_data(i - 4) {
                            show.invoke_play_episode(ep.rating_key, !ep.watched && ep.progress > 0.0);
                        }
                    }
                    _ => {}
                }
                return;
            }
            let season_n = show.get_seasons().row_count();
            let ep_n = show.get_episodes().row_count();
            let grid_base = 2 + season_n;
            match idx {
                0 => {
                    let key = show.get_up_next_key();
                    if !key.is_empty() {
                        show.invoke_play_episode(key, true);
                    }
                }
                1 => show.invoke_play_from_start(),
                i if (2..grid_base).contains(&i) => {
                    if let Some(tab) = show.get_seasons().row_data(i - 2) {
                        show.invoke_select_season(tab.rating_key);
                    }
                }
                i if i >= grid_base && i < grid_base + ep_n => {
                    if let Some(ep) = show.get_episodes().row_data(i - grid_base) {
                        show.invoke_play_episode(ep.rating_key, true);
                    }
                }
                i if i == grid_base + ep_n && !show.get_next_season_key().is_empty() => {
                    let next_key = show.get_next_season_key();
                    show.invoke_select_season(next_key);
                    STATE.with_borrow_mut(|s| s.shell.focused_tile = grid_base);
                    sync(laptop);
                }
                i if show.get_has_trailer()
                    && i == grid_base + ep_n + usize::from(!show.get_next_season_label().is_empty()) =>
                {
                    show.invoke_play_trailer();
                }
                _ => {}
            }
        }
        Page::Collection(_) => {
            let col = laptop.global::<CollectionPageState>();
            let is_paper = laptop.global::<Display>().get_dashboard_ui() == "paper";
            if is_paper || laptop.global::<Display>().get_dashboard_ui() == "metro" {
                match idx {
                    0 => {
                        let key = col.get_up_next_key();
                        if !key.is_empty() {
                            col.invoke_play_item(key, true);
                        }
                    }
                    1 => {
                        if is_paper {
                            if let Some(first) = col.get_items().row_data(0) {
                                col.invoke_play_item(first.rating_key, false);
                            }
                        } else {
                            let next = match col.get_order().as_str() {
                                "collection" => "release",
                                "release" => "alpha",
                                _ => "collection",
                            };
                            col.invoke_set_order(next.into());
                        }
                    }
                    2 if is_paper => {
                        let next = match col.get_order().as_str() {
                            "release" => "alpha",
                            "alpha" => "collection",
                            _ => "release",
                        };
                        col.invoke_set_order(next.into());
                    }
                    2 => col.invoke_set_hide_watched(!col.get_hide_watched()),
                    i if i >= 3 => {
                        if let Some(item) = col.get_items().row_data(i - 3) {
                            col.invoke_play_item(item.rating_key, true);
                        }
                    }
                    _ => {}
                }
                return;
            }
            match idx {
                0 => {
                    let key = col.get_up_next_key();
                    if !key.is_empty() {
                        col.invoke_play_item(key, true);
                    }
                }
                i if i >= 1 => {
                    if let Some(item) = col.get_items().row_data(i - 1) {
                        col.invoke_play_item(item.rating_key, true);
                    }
                }
                _ => {}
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
        Page::Settings => {
            // Paper: Quit (after the sections), and its confirmation's Cancel (0) / Quit (1).
            if laptop.global::<Display>().get_dashboard_ui() == "paper" {
                if tv.get_confirm_quit() {
                    match idx {
                        0 => tv.set_confirm_quit(false),
                        1 => dash.invoke_quit(),
                        _ => {}
                    }
                    return;
                }
                if idx == SETTINGS_FIRST {
                    tv.set_confirm_quit(true);
                    STATE.with_borrow_mut(|s| s.shell.focused_tile = 0);
                    sync(laptop);
                    return;
                }
            }
            if let Some(&next_tab) = SETTINGS_SECTIONS.get(idx) {
                tv.set_confirm_quit(false);
                tv.set_settings_tab(next_tab.into());
                if next_tab != "accounts" {
                    laptop.global::<Accounts>().set_editing("".into());
                }
                if next_tab == "server" {
                    laptop.global::<Server>().invoke_open();
                }
                return;
            }
            let sub = tv.get_settings_tab();
            match sub.as_str() {
                "accounts" if laptop.global::<Display>().get_dashboard_ui() == "metro" && idx >= SETTINGS_FIRST + laptop.global::<Accounts>().get_accounts().row_count() => {
                    // Metro's weather rows after the accounts (settings.slint).
                    let n = laptop.global::<Accounts>().get_accounts().row_count();
                    let disp = laptop.global::<Display>();
                    match idx - SETTINGS_FIRST - n {
                        0 => {
                            disp.set_celsius(!disp.get_celsius());
                            disp.invoke_changed();
                        }
                        1 => tv.set_text_focus_request(tv.get_text_focus_request() + 1),
                        i => disp.invoke_pick_place((i - 2) as i32),
                    }
                }
                "accounts" => {
                    let acc = laptop.global::<Accounts>();
                    if let Some(a) = idx.checked_sub(SETTINGS_FIRST).and_then(|i| acc.get_accounts().row_data(i)) {
                        let action = if !a.primary_id.is_empty() {
                            a.primary_id
                        } else {
                            a.secondary_id
                        };
                        if action == "edit" {
                            acc.set_edit_error("".into());
                            acc.set_editing(a.id);
                        } else if !action.is_empty() {
                            acc.invoke_action(a.id, action);
                        }
                    }
                }
                "sites" => {
                    let ed = laptop.global::<SiteEditor>();
                    if idx == SETTINGS_FIRST {
                        ed.invoke_add();
                    } else if let Some(s) =
                        idx.checked_sub(SETTINGS_FIRST + 1).and_then(|i| laptop.global::<Accounts>().get_sites().row_data(i))
                    {
                        ed.invoke_edit(s.index);
                    }
                }
                "sports" => {
                    let sp = laptop.global::<SportsSettings>();
                    if idx == SETTINGS_FIRST {
                        sp.invoke_set_tab_visible(!sp.get_tab_visible());
                    }
                }
                "ticker" => activate_ticker_setting(laptop, idx),
                "server" => {
                    if idx == SETTINGS_FIRST {
                        laptop.global::<Server>().invoke_scan_all();
                    }
                }
                // Metro: "run setup again" (shown only when first-run setup is enabled).
                "diagnostics"
                    if idx == SETTINGS_FIRST
                        && laptop.global::<Display>().get_dashboard_ui() == "metro"
                        && laptop.global::<crate::FirstRun>().get_enabled() =>
                {
                    laptop.global::<Accounts>().invoke_run_setup();
                }
                "diagnostics" | "changelog" => {}
                _ if laptop.global::<Display>().get_dashboard_ui() == "metro" => {
                    let disp = laptop.global::<Display>();
                    match idx - SETTINGS_FIRST {
                        0 => disp.invoke_open_dashboard_picker(),
                        1 => {
                            // Metro is dark-only: its row cycles the accent, not the app theme.
                            let next = match disp.get_metro_accent().as_str() {
                                "blue" => "lime",
                                "lime" => "orange",
                                "orange" => "pink",
                                _ => "blue",
                            };
                            disp.invoke_set_metro_accent(next.into());
                        }
                        2 => {
                            disp.set_h12(!disp.get_h12());
                            disp.invoke_changed();
                        }
                        3 => laptop.global::<crate::ClockFace>().invoke_open_picker(),
                        4 => {
                            let sl = laptop.global::<SleepState>();
                            let next = match sl.get_warn_before().as_str() {
                                "30s" => "60s",
                                "60s" => "2m",
                                _ => "30s",
                            };
                            sl.invoke_set_warn_before(next.into());
                        }
                        5 => {
                            let intro = laptop.global::<crate::Intro>();
                            intro.invoke_set_enabled(!intro.get_enabled());
                        }
                        6 => {
                            let next = match disp.get_layout_setting().as_str() {
                                "auto" => "tv",
                                _ => "auto",
                            };
                            disp.set_layout_setting(next.into());
                            disp.invoke_set_layout_setting(next.into());
                        }
                        _ => {}
                    }
                }
                _ => {
                    let disp = laptop.global::<Display>();
                    let item = idx - SETTINGS_FIRST;
                    if item != 5 {
                        tv.set_confirm_quit(false);
                    }
                    match item {
                        0 => {
                            let next = match disp.get_layout_setting().as_str() {
                                "auto" => "tv",
                                _ => "auto",
                            };
                            disp.set_layout_setting(next.into());
                            disp.invoke_set_layout_setting(next.into());
                        }
                        1 => {
                            let next = match laptop.global::<crate::Theme>().get_mode() {
                                UiTheme::Dark => UiTheme::Aubergine,
                                UiTheme::Aubergine => UiTheme::Ku,
                                UiTheme::Ku => UiTheme::Stone,
                                UiTheme::Stone => UiTheme::Mist,
                                UiTheme::Mist => UiTheme::Dark,
                            };
                            dash.invoke_set_theme(next);
                        }
                        2 => {
                            disp.set_celsius(!disp.get_celsius());
                            disp.invoke_changed();
                        }
                        3 => {
                            disp.set_h12(!disp.get_h12());
                            disp.invoke_changed();
                        }
                        4 => tv.invoke_clear_recent(),
                        5 => {
                            if tv.get_confirm_quit() {
                                dash.invoke_quit();
                            } else {
                                tv.set_confirm_quit(true);
                            }
                        }
                        6 => {
                            let cur = tvdash_core::config::DashboardUi::parse(&disp.get_dashboard_ui());
                            let cur_idx = crate::bridge::display::enabled_uis()
                                .iter()
                                .position(|&u| u == cur)
                                .unwrap_or(0);
                            STATE.with_borrow_mut(|s| {
                                s.shell.push(Page::DashboardPicker);
                                s.shell.focused_tile = cur_idx;
                            });
                            sync(laptop);
                        }
                        7 => {
                            let sl = laptop.global::<SleepState>();
                            let next = match sl.get_warn_before().as_str() {
                                "30s" => "60s",
                                "60s" => "2m",
                                _ => "30s",
                            };
                            sl.invoke_set_warn_before(next.into());
                        }
                        8..=11 => disp.invoke_pick_place((item - 8) as i32),
                        12 => {
                            let intro = laptop.global::<crate::Intro>();
                            intro.invoke_set_enabled(!intro.get_enabled());
                        }
                        13 => laptop.global::<crate::Intro>().invoke_preview(),
                        14 => laptop.global::<crate::QuickSwitch>().invoke_open_picker(),
                        15 => laptop.global::<crate::ClockFace>().invoke_open_picker(),
                        16 => laptop.global::<crate::ClockFace>().invoke_preview(),
                        17 if crate::setup::ENABLED => laptop.global::<Accounts>().invoke_run_setup(),
                        _ => {}
                    }
                }
            }
        }
        Page::Sports => {
            if laptop.global::<Display>().get_dashboard_ui() == "paper" {
                let is_sb = tv.get_sports_tab() != "competitions";
                if idx == 0 {
                    tv.set_sports_tab("scoreboard".into());
                    let sb = laptop.global::<Scoreboard>();
                    if sb.get_groups().row_count() == 0 && !sb.get_loading() && sb.get_error().is_empty() {
                        sb.invoke_load(sb.get_day(), sb.get_show(), sb.get_final_only());
                    }
                } else if idx == 1 {
                    tv.set_sports_tab("competitions".into());
                    let sp = laptop.global::<Sports>();
                    if sp.get_rows().row_count() == 0 && !sp.get_loading() && sp.get_error().is_empty() {
                        sp.invoke_load(sp.get_schedule(), 0);
                    }
                } else if is_sb {
                    let sb = laptop.global::<Scoreboard>();
                    let cn = sb.get_choices().row_count().min(8);
                    if (2..2 + cn).contains(&idx) {
                        if let Some(ch) = sb.get_choices().row_data(idx - 2) {
                            sb.invoke_set_filter(ch.value);
                        }
                    } else {
                        let groups = sb.get_groups();
                        'p_outer: for gi in 0..groups.row_count() {
                            if let Some(grp) = groups.row_data(gi) {
                                let cards = grp.cards;
                                for ci in 0..cards.row_count() {
                                    if let Some(c) = cards.row_data(ci)
                                        && c.game_focus_id == idx as i32
                                        && !c.game_url.is_empty()
                                    {
                                        sb.invoke_open_url(
                                            format!("{} vs {}", c.away.full, c.home.full).into(),
                                            c.game_url,
                                        );
                                        break 'p_outer;
                                    }
                                }
                            }
                        }
                    }
                } else {
                    let sp = laptop.global::<Sports>();
                    if let Some(ch) = sp.get_choices().row_data(idx.saturating_sub(2)) {
                        sp.invoke_load(ch.value, 0);
                    }
                }
                return;
            }
            if idx < 2 {
                let next_tab = if laptop.global::<Display>().get_dashboard_ui() == "metro" {
                    if idx == 0 { "scoreboard" } else { "competitions" }
                } else if idx == 1 {
                    "scoreboard"
                } else {
                    "competitions"
                };
                if tv.get_sports_tab() != next_tab {
                    reset_lib_scroll(laptop);
                }
                tv.set_sports_tab(next_tab.into());
                if next_tab == "scoreboard" {
                    let sb = laptop.global::<Scoreboard>();
                    if sb.get_rows().row_count() == 0 && !sb.get_loading() && sb.get_error().is_empty() {
                        sb.invoke_load(sb.get_day(), sb.get_show(), sb.get_final_only());
                    }
                }
            } else if tv.get_sports_tab() == "scoreboard" {
                let sb = laptop.global::<Scoreboard>();
                match idx {
                    2 => sb.invoke_prev_day_clicked(),
                    3 => sb.invoke_next_day_clicked(),
                    4 => sb.invoke_today_clicked(),
                    5 => {
                        let choices = sb.get_choices();
                        let cur = sb.get_show();
                        let pos = (0..choices.row_count())
                            .find(|&i| choices.row_data(i).is_some_and(|c| c.value == cur))
                            .unwrap_or(0);
                        let next_idx = if choices.row_count() > 0 {
                            (pos + 1) % choices.row_count()
                        } else {
                            0
                        };
                        if let Some(ch) = choices.row_data(next_idx) {
                            sb.invoke_set_filter(ch.value);
                        }
                    }
                    6 => sb.invoke_refresh(),
                    other if other >= 7 => {
                        let groups = sb.get_groups();
                        'outer: for gi in 0..groups.row_count() {
                            if let Some(grp) = groups.row_data(gi) {
                                let cards = grp.cards;
                                for ci in 0..cards.row_count() {
                                    if let Some(c) = cards.row_data(ci)
                                        && c.game_focus_id == other as i32
                                        && !c.game_url.is_empty()
                                    {
                                        sb.invoke_open_url(
                                            format!("{} vs {}", c.away.full, c.home.full).into(),
                                            c.game_url,
                                        );
                                        break 'outer;
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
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

fn decode_dir(text: &str) -> Option<Dir> {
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

fn is_ok(text: &str) -> bool {
    text == "\n" || text == "\r" || text == " " || is_key(text, Key::Return)
}

fn is_back(text: &str) -> bool {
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
            if let Some(row) = ll.get_watching_now_rows().row_data(cur as usize) {
                let is_tv = row.is_tv;
                ll.invoke_select_watching_now(cur);
                if is_tv {
                    STATE.with_borrow_mut(|s| s.shell.push(Page::Show(String::new())));
                    sync(laptop);
                }
            }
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

    if let Some(handled) = gnome_key(laptop, text) {
        return handled;
    }
    if laptop.global::<Display>().get_dashboard_ui() == "river" {
        let cur = STATE.with_borrow(|s| s.shell.current().clone());
        if !matches!(cur, Page::DashboardPicker | Page::QuickSwitchPicker | Page::ClockFacePicker) {
            match decode_dir(text) {
                Some(Dir::Left) => {
                    crate::river::step_focus(laptop, -1);
                    return true;
                }
                Some(Dir::Right) => {
                    crate::river::step_focus(laptop, 1);
                    return true;
                }
                _ => {}
            }
            if is_ok(text) {
                laptop.global::<crate::RiverState>().invoke_hero_primary_clicked();
                return true;
            }
            if is_back(text) {
                go_back(laptop);
                return true;
            }
        }
    }

    if is_back(text) {
        return go_back(laptop);
    }

    let is_float = laptop.global::<Display>().get_dashboard_ui() == "float";
    let bar_focused = STATE.with_borrow(|s| s.shell.bar_focused);
    if bar_focused {
        match decode_dir(text) {
            Some(Dir::Left) => {
                STATE.with_borrow_mut(|s| s.shell.switch_tab(s.shell.prev_tab()));
                sync(laptop);
                return true;
            }
            Some(Dir::Right) => {
                STATE.with_borrow_mut(|s| s.shell.switch_tab(s.shell.next_tab()));
                sync(laptop);
                return true;
            }
            Some(Dir::Down) if !is_float => {
                leave_bar_to_page(laptop);
                return true;
            }
            Some(Dir::Up) if is_float => {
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
        if matches!(page, Page::Show(_))
            && let Some(next_idx) = show_nav_override(laptop, from, dir)
            && rects.get(next_idx).is_some_and(|r| r.w > 0.0)
        {
            STATE.with_borrow_mut(|s| s.shell.focused_tile = next_idx);
            scroll_show_to_focus(laptop);
            sync(laptop);
            return true;
        }
        if let Some(next_idx) = focus::next(&rects, from, dir) {
            if rects[next_idx].w > 0.0 {
                STATE.with_borrow_mut(|s| s.shell.focused_tile = next_idx);
                if matches!(page, Page::Show(_)) {
                    scroll_show_to_focus(laptop);
                } else if matches!(page, Page::Library) && !laptop.global::<Library>().get_browse_all() {
                    scroll_library_to_focus(laptop, next_idx);
                } else if matches!(page, Page::Sports) && is_float {
                    let is_sb = laptop.global::<TvUi>().get_sports_tab() == "scoreboard";
                    let first_row = if is_sb { 7 } else { 2 };
                    let top_y = if is_sb { 354.0 } else { 130.0 };
                    let view_h = if is_sb { 606.0 } else { 830.0 };
                    STATE.with_borrow_mut(|s| {
                        if next_idx >= first_row {
                            let r = rects[next_idx];
                            let vert = Rect { x: r.y - top_y, y: 0.0, w: r.h, h: r.w };
                            s.lib_scroll = focus::panorama_scroll(vert, s.lib_scroll, view_h, 10.0);
                        } else {
                            s.lib_scroll = 0.0;
                        }
                    });
                }
                sync(laptop);
                return true;
            }
        }
        if (!is_float && dir == Dir::Up) || (is_float && dir == Dir::Down) {
            STATE.with_borrow_mut(|s| s.shell.bar_focused = true);
            sync(laptop);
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
                layout_setting: tvdash_core::LayoutSetting::Auto,
                dashboard_ui: tvdash_core::config::DashboardUi::Metro,
                metro_accent: tvdash_core::config::MetroAccent::Blue,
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

    #[test]
    fn home_arrows_tab_bar_and_service_launch() {
        let (l, rx) = test_window();
        let tv = l.global::<TvUi>();
        assert_eq!(tv.get_screen(), "home");
        assert_eq!(tv.get_focused_tile(), 0); // Hero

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

        // Right from Hero lands on app tile 10, Sleep (tile 19) opens picker, app tile (7) opens it
        assert!(key(&l, &SharedString::from(Key::RightArrow)));
        assert_eq!(tv.get_focused_tile(), 10);
        activate_tile(&l, 19);
        assert!(l.global::<SleepState>().get_picker_open());
        assert!(key(&l, &SharedString::from(Key::Escape)));
        assert!(!l.global::<SleepState>().get_picker_open());
        activate_tile(&l, 7);
        assert!(matches!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), Command::OpenSite(_)));
    }

    #[test]
    fn search_settings_hud_and_ambient() {
        let (l, rx) = test_window();
        let tv = l.global::<TvUi>();
        let w = l.global::<Watch>();

        // Open Search (tile 17 on Home) and type via OK + physical key
        activate_tile(&l, 17);
        assert_eq!(tv.get_screen(), "search");
        assert!(key(&l, "\n")); // 'A'
        assert!(key(&l, "b"));  // physical 'b'
        assert_eq!(w.get_query(), "ab");
        assert!(key(&l, &SharedString::from(Key::Escape)));
        assert_eq!(tv.get_screen(), "home");

        // Switch to Settings via Pivot and toggle 12-hour clock (Display's third row)
        hover_tile(&l, 0);
        assert!(key(&l, &SharedString::from(Key::UpArrow)));
        for _ in 0..5 {
            assert!(key(&l, &SharedString::from(Key::RightArrow)));
        }
        assert_eq!(tv.get_screen(), "settings");
        assert_eq!(tv.get_settings_first() as usize, SETTINGS_FIRST, "state.slint and tv_nav agree");
        activate_tile(&l, SETTINGS_FIRST + 2);
        assert!(l.global::<Display>().get_h12());
        activate_tile(&l, 1);
        assert_eq!(tv.get_settings_tab(), "accounts");
        activate_tile(&l, 2);
        assert_eq!(tv.get_settings_tab(), "sites");
        activate_tile(&l, 3);
        assert_eq!(tv.get_settings_tab(), "sports");
        activate_tile(&l, 4);
        assert_eq!(tv.get_settings_tab(), "ticker");
        activate_tile(&l, 6);
        assert_eq!(tv.get_settings_tab(), "diagnostics");
        activate_tile(&l, 0);
        assert_eq!(tv.get_settings_tab(), "display");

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
    fn gnome_home_tiles_and_wiring() {
        let full = GnomeHomeLayout { hero: vec![GnomeHero::Play, GnomeHero::FromStart, GnomeHero::Page], up_n: 4 };
        let rects = gnome_home_rects(&full);
        assert_eq!(rects.len(), 3 + 4 + 1);
        assert_eq!(full.info_idx(), 7);
        // Buttons sit in a row inside What's On; Up next and Information in the right column.
        assert!(rects[0].y == rects[2].y && rects[2].x + rects[2].w < 1000.0);
        assert!(rects[3].x > 1000.0 && rects[7].y > rects[6].y + rects[6].h);
        // → from the last button jumps to Up next; ← from the right column returns to Play.
        assert_eq!(gnome_home_nav(&full, 2, Dir::Right), Some(3));
        assert_eq!(gnome_home_nav(&full, 1, Dir::Right), None);
        assert_eq!(gnome_home_nav(&full, 5, Dir::Left), Some(0));
        assert_eq!(gnome_home_nav(&full, 7, Dir::Left), Some(0));
        // No Up next: → lands on Information.
        let bare = GnomeHomeLayout { hero: vec![GnomeHero::Play], up_n: 0 };
        assert_eq!(gnome_home_nav(&bare, 0, Dir::Right), Some(1));
        // Idle (nothing on): only Up next and Information, no overrides.
        let idle = GnomeHomeLayout { hero: vec![], up_n: 2 };
        assert_eq!(gnome_home_rects(&idle).len(), 3);
        assert_eq!(gnome_home_nav(&idle, 1, Dir::Left), None);
    }

    #[test]
    fn gnome_apps_list_scrolls_and_wires() {
        // 14 apps from row 2: rows 1..=12 are reachable (one past each edge); the rest are empty.
        let rects = gnome_apps_rects(14, 2, 4);
        assert_eq!(rects.len(), 14 + 1 + 3);
        assert_eq!(rects[2].y, 168.0);
        assert!(rects[1].w > 0.0 && rects[12].w > 0.0);
        assert!(rects[0].w == 0.0 && rects[13].w == 0.0);
        // ↓ from the bottom visible row reaches the next one.
        assert_eq!(focus::next(&rects, 11, Dir::Down), Some(12));
        // Focus stays in view.
        let v = GNOME_APPS_VISIBLE;
        assert_eq!(gnome_list_first(14, 2, Some(12), v), 3);
        assert_eq!(gnome_list_first(14, 2, Some(1), v), 1);
        assert_eq!(gnome_list_first(14, 9, Some(13), v), 4); // clamped to n - visible
        assert_eq!(gnome_list_first(14, 3, None, v), 3); // Open / Recent don't scroll the list
        assert_eq!(gnome_list_first(6, 3, Some(0), v), 0);
        // → to Open, ← back to the top visible row.
        assert_eq!(gnome_apps_nav(14, 2, true, 5, Dir::Right), Some(14));
        assert_eq!(gnome_apps_nav(14, 2, true, 16, Dir::Left), Some(2));
        assert_eq!(gnome_apps_nav(14, 2, false, 5, Dir::Right), None);
        // No history: no Open or Recent tiles.
        assert_eq!(gnome_apps_rects(3, 0, 0).len(), 3);
        // One recent app: Open, no Recent rows.
        assert_eq!(gnome_apps_rects(3, 0, 1).len(), 4);
    }

    #[test]
    fn gnome_library_tiles_and_wiring() {
        use GnomeLibBtn::*;
        // Shelves 4 / 6 / 0: switcher 0–2, posters 3–12, See all 13–15, buttons 16–18.
        let l = GnomeLibLayout { browse: false, counts: [4, 6, 0], results: 0, buttons: vec![Play, FromStart, Page], first: 0 };
        let rects = gnome_library_rects(&l);
        assert_eq!(rects.len(), 3 + 10 + 3 + 3);
        assert_eq!(l.poster_at(3), Some((0, 0)));
        assert_eq!(l.poster_at(7), Some((1, 0)));
        assert_eq!(l.poster_at(13), None);
        assert_eq!(l.btn_base(), 16);
        assert_eq!(rects[15].w, 0.0); // the empty shelf has no See all
        // ↓ keeps the column; → from a shelf's last poster goes to Details; ← comes back.
        assert_eq!(focus::next(&rects, 4, Dir::Down), Some(8));
        assert_eq!(gnome_library_nav(&l, 6, Dir::Right, 0, 0), Some(16));
        assert_eq!(gnome_library_nav(&l, 5, Dir::Right, 0, 0), None);
        assert_eq!(gnome_library_nav(&l, 18, Dir::Left, 9, 0), Some(9));
        assert_eq!(gnome_library_nav(&l, 16, Dir::Left, 99, 0), Some(3));

        // Browse: 12 results from row 1, letter D (index 5).
        let b = GnomeLibLayout { browse: true, counts: [0; 3], results: 12, buttons: vec![Play, Page], first: 1 };
        let rects = gnome_library_rects(&b);
        assert_eq!(rects.len(), GNOME_BROWSE_BASE + 12 + 2);
        assert_eq!(rects[GNOME_BROWSE_BASE + 5].y, 164.0); // row 1 is the top row
        assert_eq!(b.result_at(GNOME_BROWSE_BASE + 11), Some(11));
        assert_eq!(gnome_library_nav(&b, GNOME_BROWSE_BASE + 5, Dir::Left, 0, 5), Some(3 + 5));
        assert_eq!(gnome_library_nav(&b, 4, Dir::Right, 0, 5), Some(GNOME_BROWSE_BASE + 5));
        assert_eq!(gnome_library_nav(&b, GNOME_BROWSE_BASE + 12, Dir::Left, 0, 5), Some(GNOME_BROWSE_BASE + 5));
        // Result rows scroll three at a time.
        let list = GnomeList { base: GNOME_BROWSE_BASE, items: 12, per_row: 5, visible: GNOME_BROWSE_VISIBLE };
        assert_eq!(list.rows(), 3);
        assert_eq!(list.row_of(GNOME_BROWSE_BASE + 10), Some(2));
        assert_eq!(gnome_list_first(9, 0, Some(4), 3), 2);
    }

    #[test]
    fn gnome_movie_and_show_tiles() {
        use GnomeDetailBtn::*;
        // Movie: Back 0, buttons 1–3, 8 people 4–11 (from row 2), 2 extras 12–13, Collection 14.
        let m = GnomeMovieLayout {
            buttons: vec![Play, FromStart, Trailer],
            people: 8,
            extras: 2,
            collection: true,
            first: 2,
            first2: 0,
        };
        let rects = gnome_movie_rects(&m);
        assert_eq!(rects.len(), 15);
        assert_eq!((m.people_base(), m.extras_base(), m.card_idx()), (4, 12, 14));
        assert_eq!(rects[4 + 2].y, 682.0); // row 2 is the top row
        assert_eq!(rects[4].w, 0.0); // two rows above: out of reach
        assert_eq!(gnome_movie_nav(&m, 0, Dir::Down), Some(1));
        assert_eq!(gnome_movie_nav(&m, 2, Dir::Down), Some(6)); // the first visible person
        assert_eq!(gnome_movie_nav(&m, 14, Dir::Left), Some(12));
        assert_eq!(gnome_movie_nav(&m, 13, Dir::Left), Some(7)); // same visible row
        assert_eq!(gnome_movie_nav(&m, 12, Dir::Up), Some(1));
        assert_eq!(focus::next(&rects, 7, Dir::Right), Some(13));

        // Show: Back 0, Resume 1, From S1 · E1 2, 5 seasons 3–7, 12 episodes 8–19, next = E9.
        let s = GnomeShowLayout {
            buttons: vec![Play, FromStart],
            seasons: 5,
            episodes: 12,
            first: 7,
            first2: 0,
            up_next: Some(8),
            selected: Some(3),
        };
        let rects = gnome_show_rects(&s);
        assert_eq!(rects.len(), 1 + 2 + 5 + 12);
        assert_eq!((s.season_base(), s.ep_base()), (3, 8));
        assert_eq!(rects[3 + 3].y, 602.0 + 136.0); // season 4: second row, right column
        assert_eq!(rects[8 + 7].y, 602.0); // episode row 7 is the top row
        assert_eq!(gnome_show_nav(&s, 1, Dir::Down), Some(8 + 8)); // the next episode
        assert_eq!(gnome_show_nav(&s, 8 + 9, Dir::Left), Some(3 + 3)); // the selected season
        assert_eq!(gnome_show_nav(&s, 3 + 1, Dir::Right), Some(8 + 7)); // first visible episode
        assert_eq!(gnome_show_nav(&s, 3 + 0, Dir::Right), None); // left column: spatial
        assert_eq!(gnome_show_nav(&s, 3, Dir::Up), Some(1));
        assert_eq!(gnome_slot(rects[0], 9, 0, 3, 10.0).w, 0.0);
    }

    #[test]
    fn gnome_collections_tiles() {
        // 10 collections (rows 0–2), Open 10, 4 movie rows 11–14.
        let l = GnomeCollsLayout { n: 10, movies: 4, first: 0, first2: 0 };
        let rects = gnome_colls_rects(&l);
        assert_eq!(rects.len(), 10 + 1 + 4);
        assert_eq!(rects[5].y, 160.0 + 296.0);
        assert_eq!(gnome_colls_nav(&l, 3, Dir::Right, 0), Some(10));
        assert_eq!(gnome_colls_nav(&l, 9, Dir::Right, 0), Some(10)); // last poster
        assert_eq!(gnome_colls_nav(&l, 2, Dir::Right, 0), None); // spatial: next poster
        assert_eq!(gnome_colls_nav(&l, 12, Dir::Left, 6), Some(6));
        assert_eq!(gnome_colls_nav(&l, 10, Dir::Down, 6), Some(11));
        assert_eq!(gnome_colls_nav(&l, 11, Dir::Up, 6), Some(10));

        // Collection page: 1979, 1986, 1992, 1997, 2024, 2025 → 70s, 80s, 90s (2), 2020s (2).
        let years = [Some(1979), Some(1986), Some(1992), Some(1997), Some(2024), Some(2025)];
        let rows = gnome_coll_rows(&years);
        let shape: Vec<(bool, usize, usize)> = rows.iter().map(|r| (r.is_head(), r.start, r.count)).collect();
        assert_eq!(shape, vec![
            (true, 0, 0), (false, 0, 1),
            (true, 1, 0), (false, 1, 1),
            (true, 2, 0), (false, 2, 2),
            (true, 4, 0), (false, 4, 2),
        ]);
        assert_eq!(rows[2].label, "1980s");
        assert_eq!(rows[7].y, 4.0 * GNOME_COLL_HEAD_H + 3.0 * GNOME_COLL_ROW_H);
        // Focus on the 2020s row scrolls so it fits; back up to the 1970s shows its heading.
        let f = gnome_coll_first(&rows, 0, Some(7));
        assert!(rows[7].y + GNOME_COLL_ROW_H <= rows[f].y + GNOME_COLL_VIEW_H && f > 0);
        assert_eq!(gnome_coll_first(&rows, f, Some(1)), 0);

        let c = GnomeCollLayout { rows, items: 6, first: 0, next: Some(3) };
        let rects = gnome_coll_rects(&c);
        assert_eq!(rects.len(), 2 + 6);
        assert_eq!(rects[2].y, 104.0 + GNOME_COLL_HEAD_H); // 1979 under its heading
        assert_eq!(gnome_coll_nav(&c, 1, Dir::Right), Some(2 + 3)); // the next unwatched
        assert_eq!(gnome_coll_nav(&c, 2 + 2, Dir::Left), Some(1)); // first column → Play
        assert_eq!(gnome_coll_nav(&c, 2 + 3, Dir::Left), None); // second column: spatial
    }

    #[test]
    fn gnome_sports_tiles() {
        // 7 pills (0–6), Scoreboard 7, Competitions 8; 4 live (9–12), 3 upcoming, 2 final.
        let l = GnomeSportsLayout { comp: false, pills: 7, live: 4, upcoming: 3, finals: 2, games: 0, first: [0; 3] };
        let rects = gnome_sports_rects(&l);
        assert_eq!(rects.len(), 7 + 2 + 4 + 3 + 2);
        assert_eq!((l.live_base(), l.upcoming_base(), l.final_base()), (9, 13, 16));
        assert_eq!(rects[11].x, 160.0 + 2.0 * 484.0);
        assert_eq!(rects[12].y, 152.0 + 280.0); // the second live row, just below
        assert_eq!(rects[13].y, 436.0 + 64.0); // Upcoming under the live row
        assert_eq!(rects[16].x, 904.0);
        assert_eq!(l.start(), 9);
        assert_eq!(gnome_sports_enter(&l), Some(9));
        // Live row 2 scrolled in: ↓ from a pill lands on it.
        let l2 = GnomeSportsLayout { first: [1, 0, 0], ..l };
        assert_eq!(gnome_sports_enter(&l2), Some(12));
        // No live games: the lists move up and ↓ goes to Upcoming (else Final).
        let l3 = GnomeSportsLayout { live: 0, first: [0; 3], ..l2 };
        assert_eq!(gnome_sports_rects(&l3)[9].y, 152.0 + 64.0);
        assert_eq!(gnome_sports_enter(&l3), Some(9));
        let l4 = GnomeSportsLayout { upcoming: 0, ..l3 };
        assert_eq!(gnome_sports_enter(&l4), Some(l4.final_base()));
        // Nothing loaded: stay on the top row.
        let l5 = GnomeSportsLayout { finals: 0, ..l4 };
        assert_eq!((l5.start(), gnome_sports_enter(&l5)), (0, None));
        // Competitions: 3 pills, rows from tile 5.
        let c = GnomeSportsLayout { comp: true, pills: 3, live: 0, upcoming: 0, finals: 0, games: 20, first: [0; 3] };
        let rects = gnome_sports_rects(&c);
        assert_eq!(rects.len(), 3 + 2 + 20);
        assert_eq!(rects[5].y, 216.0);
        assert_eq!(rects[5 + 13].w, 0.0); // out of view
        assert_eq!(gnome_sports_enter(&c), Some(5));
    }

    #[test]
    fn gnome_chrome_focus_survives_page_loading() {
        // An empty page (0 tiles, dash 7) fills with 20 tiles: rail thumb 4 stays rail thumb 4.
        assert_eq!(gnome_shift_chrome_focus(7 + 4, (0, 7), (20, 27)), 27 + 4);
        // Dash icon 2 stays dash icon 2.
        assert_eq!(gnome_shift_chrome_focus(2, (0, 7), (20, 27)), 22);
        // Page focus is left alone; so is everything when nothing moved.
        assert_eq!(gnome_shift_chrome_focus(3, (10, 17), (20, 27)), 3);
        assert_eq!(gnome_shift_chrome_focus(18, (10, 17), (10, 17)), 18);
        // The dash gains apps: rail focus follows, dash focus keeps its slot.
        assert_eq!(gnome_shift_chrome_focus(13, (5, 12), (5, 14)), 15);
        assert_eq!(gnome_shift_chrome_focus(6, (5, 12), (5, 14)), 6);
    }

    #[test]
    fn gnome_settings_tiles() {
        // Panel: power, 7 pills, Preview, 6 tiles.
        let panel = GnomeSettingsLayout::default();
        let rects = gnome_settings_rects(&panel);
        assert_eq!(rects.len(), 1 + 7 + 1 + 6);
        assert_eq!((rects[7].x, rects[7].y), (322.0, 326.0 + 2.0 * 104.0)); // Startup animation
        assert!(rects[8].x > rects[7].x && rects[8].x + rects[8].w <= rects[7].x + rects[7].w); // Preview on it
        assert_eq!(rects[GNOME_SETTINGS_MORE + 5].y, 690.0 + 126.0);
        // Quit dialog: Cancel, Quit only.
        assert_eq!(gnome_settings_rects(&GnomeSettingsLayout { quit: true, ..Default::default() }).len(), 2);
        // Accounts: 2 tiles per row (missing buttons far away), Save / Cancel, Units, Location, places.
        let acc = GnomeSettingsLayout {
            win: "accounts".into(),
            accounts: vec![(true, false), (true, true), (false, false)],
            editing: true,
            places: 2,
            ..Default::default()
        };
        let rects = gnome_settings_rects(&acc);
        assert_eq!(rects.len(), 1 + 6 + 2 + 2 + 2);
        assert_eq!(rects[2].w, 0.0); // row 0 has no secondary
        assert_eq!((acc.edit_base(), acc.weather_base()), (7, 9));
        assert_eq!(acc.window_start(), 1);
        assert_eq!(GnomeSettingsLayout { accounts: vec![(false, false), (false, true)], ..acc.clone() }.window_start(), 4);
        // Sites: Add, Clear recent, then the rows (list 0 from tile 3).
        let sites = GnomeSettingsLayout { win: "sites".into(), sites: 20, ..Default::default() };
        assert_eq!(gnome_settings_rects(&sites).len(), 3 + 20);
        assert_eq!(sites.list().map(|l| (l.base, l.visible)), Some((3, GNOME_SETTINGS_ROWS)));
        assert_eq!(gnome_settings_rects(&sites)[3 + 13].w, 0.0); // out of view
        let notes = GnomeSettingsLayout { win: "changelog".into(), ..Default::default() };
        assert_eq!(notes.window_start(), 0); // no notes: ‹ Settings
    }

    #[test]
    fn picker_rows_of_four_with_back_last() {
        // 4 or fewer: one row of 420 x 600 tiles, Back appended.
        let one = picker_layout(4);
        assert_eq!(one.len(), 5);
        assert!(one[..4].iter().all(|r| r.y == 330.0 && r.w == 420.0));
        // 6 UIs: two rows of 4 (the second left-aligned), every tile inside 1920 x 1080.
        let six = picker_layout(6);
        assert_eq!(six.len(), 7);
        assert_eq!((six[3].y, six[4].y), (300.0, 652.0));
        assert_eq!(six[4].x, six[0].x);
        assert!(six.iter().all(|r| r.y + r.h <= 1080.0 && r.x + r.w <= 1920.0));
        // Up from the top row reaches Back; Down from a column with no tile below clamps to the last tile.
        assert_eq!(focus::next(&six, 2, Dir::Up), Some(6));
        assert_eq!(focus::next(&six, 3, Dir::Down), Some(5));
    }
}
