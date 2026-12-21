//! Circular dashboard UI module (follows River's minimal-hook pattern).
//!
//! Owns the left-edge section dial, right-edge mirror dial, arcs, clock face,
//! Show season/episode rings (all episodes as wedges — no 24-wedge cap),
//! live game/competition rings, focus regions, and callback wiring.

pub mod dial;

use std::cell::RefCell;

use chrono::{Timelike, Utc};
use slint::{Color, ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::focus::{Dir, Rect};
use crate::shell_tv::Page;
use crate::tv_nav::{decode_dir, is_back, is_ok};
use crate::{
    AppsPage, Browse, CircArcItem, CircChip, CircClockTemp, CircDialLabel, CircPosterItem,
    CircRingCard, CircSimpleRow, CircState, CircWedge, CollectionPageState, Dash, Display,
    HomeState, InfoState, LaptopWindow, Library, MoviePageState, Scoreboard, ShowPageState, TvUi,
};

const SECTIONS: &[(&str, &str)] = &[
    ("Home", "home"),
    ("Apps", "apps"),
    ("Information", "info"),
    ("Library", "library"),
    ("Collections", "collections"),
    ("Sports", "sports"),
    ("Settings", "settings"),
];

const MOVIE_PAGES: &[&str] = &["Overview", "Cast & crew", "Trailer & extras", "Collection"];

const SETTINGS_SECTIONS: &[(&str, bool)] = &[
    ("Display", false),
    ("Accounts", false),
    ("Streaming sites", false),
    ("Sports & Ticker", false),
    ("Server", false),
    ("Diagnostics", false),
    ("What's new", false),
    ("Quit tvdash", true),
];

const LETTERS: &[&str] = &[
    "All", "#", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P",
    "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Region {
    Dial,
    Header,
    Body,
    RightDial,
    Action,
}

impl Region {
    fn as_str(self) -> &'static str {
        match self {
            Self::Dial => "dial",
            Self::Header => "header",
            Self::Body => "body",
            Self::RightDial => "right_dial",
            Self::Action => "action",
        }
    }
}

#[derive(Default)]
struct CircRuntime {
    section_idx: usize,
    region: Option<Region>,
    app_idx: usize,
    library_tab: usize, // 0 Movies, 1 TV, 2 Browse
    library_chip: usize,
    poster_idx: usize,
    letter_idx: usize,
    movie_page_idx: usize,
    show_season_idx: usize,
    show_ep_idx: usize,
    show_focus_seasons: bool,
    coll_idx: usize,
    decade_idx: usize,
    sports_tab: usize, // 0 Scoreboard, 1 Competitions
    sports_pill: usize,
    sports_ring_idx: usize,
    settings_section_idx: usize,
    settings_row_idx: usize,
    action_idx: usize,
}

thread_local! {
    static RT: RefCell<CircRuntime> = RefCell::new(CircRuntime {
        section_idx: 0,
        region: Some(Region::Dial),
        ..Default::default()
    });
}

fn central_clock() -> (String, String) {
    let now = Utc::now().with_timezone(&chrono_tz::America::Chicago);
    let h = now.hour();
    let (h12, ampm) = match h {
        0 => (12, "AM"),
        1..=11 => (h, "AM"),
        12 => (12, "PM"),
        _ => (h - 12, "PM"),
    };
    (format!("{h12}:{:02}", now.minute()), ampm.to_string())
}

fn accent_color(laptop: &LaptopWindow) -> Color {
    match laptop.global::<Display>().get_circular_accent().as_str() {
        "amber" => Color::from_rgb_u8(0xFF, 0xBA, 0x66),
        "sky" => Color::from_rgb_u8(0x7C, 0xC6, 0xF2),
        "rose" => Color::from_rgb_u8(0xFF, 0x8F, 0x8F),
        _ => Color::from_rgb_u8(0x6E, 0xE7, 0xC8),
    }
}

fn abbr(name: &str) -> String {
    let letters: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect();
    if letters.is_empty() {
        name.chars().take(2).collect::<String>().to_uppercase()
    } else {
        letters.to_uppercase()
    }
}

fn hash_tint(key: &str) -> Color {
    let mut h: u32 = 2166136261;
    for b in key.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    let palette = [
        (0x1D, 0x35, 0x3B),
        (0x23, 0x31, 0x3F),
        (0x2B, 0x26, 0x3A),
        (0x26, 0x38, 0x2E),
        (0x3A, 0x2B, 0x26),
        (0x2A, 0x33, 0x38),
    ];
    let (r, g, b) = palette[(h as usize) % palette.len()];
    Color::from_rgb_u8(r, g, b)
}

fn screen_id_for_nav(laptop: &LaptopWindow) -> &'static str {
    let scr = laptop.global::<TvUi>().get_screen();
    match scr.as_str() {
        "apps" => "apps",
        "info" | "information" => "info",
        "library" => "library",
        "browse" => "browse",
        "movie" => "movie",
        "show" => "show",
        "collections" => "collections",
        "collection" => "collection",
        "sports" => "sports",
        "settings" => "settings",
        _ => "home",
    }
}

fn sync_section_idx_from_screen(screen: &str) {
    let target = match screen {
        "apps" => 1,
        "info" => 2,
        "library" | "browse" | "movie" | "show" => 3,
        "collections" | "collection" => 4,
        "sports" => 5,
        "settings" => 6,
        _ => 0,
    };
    RT.with_borrow_mut(|rt| rt.section_idx = target);
}

fn navigate_to_section(laptop: &LaptopWindow, idx: usize) {
    let idx = idx % SECTIONS.len();
    RT.with_borrow_mut(|rt| {
        rt.section_idx = idx;
        rt.region = Some(Region::Dial);
        rt.action_idx = 0;
    });
    let screen = SECTIONS[idx].1;
    let tab = match screen {
        "home" => crate::shell_tv::Tab::Home,
        "apps" => crate::shell_tv::Tab::Apps,
        "info" => crate::shell_tv::Tab::Information,
        "library" => crate::shell_tv::Tab::Library,
        "collections" => crate::shell_tv::Tab::Collections,
        "sports" => crate::shell_tv::Tab::Sports,
        "settings" => crate::shell_tv::Tab::Settings,
        _ => crate::shell_tv::Tab::Home,
    };
    crate::tv_nav::switch_tab(laptop, tab);
    sync(laptop);
}

pub fn step_section(laptop: &LaptopWindow, delta: i32) {
    let cur = RT.with_borrow(|rt| rt.section_idx);
    let len = SECTIONS.len() as i32;
    let next = ((cur as i32 + delta).rem_euclid(len)) as usize;
    navigate_to_section(laptop, next);
}

pub fn wire(laptop: &LaptopWindow) {
    let cs = laptop.global::<CircState>();

    let (sec_maj, sec_min) = dial::build_ticks(
        dial::SECTION_DIAL_CX,
        dial::SECTION_DIAL_CY,
        dial::SECTION_DIAL_R,
        0.0,
        40.0,
    );
    let (r_maj, r_min) = dial::build_ticks(
        dial::RIGHT_DIAL_CX,
        dial::RIGHT_DIAL_CY,
        dial::RIGHT_DIAL_R,
        180.0,
        40.0,
    );
    cs.set_section_ticks_major(sec_maj.into());
    cs.set_section_ticks_minor(sec_min.into());
    cs.set_right_ticks_major(r_maj.into());
    cs.set_right_ticks_minor(r_min.into());

    let w = laptop.as_weak();
    cs.on_section_step(move |d| {
        if let Some(l) = w.upgrade() {
            step_section(&l, d);
        }
    });

    let w = laptop.as_weak();
    cs.on_section_select(move |idx| {
        if let Some(l) = w.upgrade() {
            navigate_to_section(&l, idx.max(0) as usize);
        }
    });

    let w = laptop.as_weak();
    cs.on_right_step(move |d| {
        if let Some(l) = w.upgrade() {
            step_right_dial(&l, d);
        }
    });

    let w = laptop.as_weak();
    cs.on_primary_clicked(move || {
        if let Some(l) = w.upgrade() {
            activate_primary(&l);
        }
    });

    let w = laptop.as_weak();
    cs.on_secondary_clicked(move || {
        if let Some(l) = w.upgrade() {
            activate_secondary(&l);
        }
    });

    let w = laptop.as_weak();
    cs.on_tertiary_clicked(move || {
        if let Some(l) = w.upgrade() {
            activate_tertiary(&l);
        }
    });

    let w = laptop.as_weak();
    cs.on_back_clicked(move || {
        if let Some(l) = w.upgrade() {
            crate::tv_nav::go_back(&l);
            sync(&l);
        }
    });

    let w = laptop.as_weak();
    cs.on_tab_clicked(move |idx| {
        if let Some(l) = w.upgrade() {
            let screen = l.global::<CircState>().get_screen();
            RT.with_borrow_mut(|rt| {
                if screen == "sports" {
                    rt.sports_tab = idx.max(0) as usize;
                    rt.sports_pill = 0;
                    rt.sports_ring_idx = 0;
                } else {
                    rt.library_tab = idx.max(0) as usize;
                    rt.poster_idx = 0;
                    let lib = l.global::<Library>();
                    match rt.library_tab {
                        0 => {
                            lib.invoke_set_browse_all(false);
                            lib.invoke_set_media_tab("movies".into());
                        }
                        1 => {
                            lib.invoke_set_browse_all(false);
                            lib.invoke_set_media_tab("tv".into());
                        }
                        _ => {
                            lib.invoke_set_browse_all(true);
                        }
                    }
                }
            });
            sync(&l);
        }
    });

    let w = laptop.as_weak();
    cs.on_chip_clicked(move |idx| {
        if let Some(l) = w.upgrade() {
            let screen = l.global::<CircState>().get_screen();
            RT.with_borrow_mut(|rt| {
                if screen == "sports" {
                    rt.sports_pill = idx.max(0) as usize;
                    rt.sports_ring_idx = 0;
                } else if screen == "collection" {
                    rt.decade_idx = idx.max(0) as usize;
                    rt.poster_idx = 0;
                } else {
                    rt.library_chip = idx.max(0) as usize;
                    rt.poster_idx = 0;
                }
            });
            sync(&l);
        }
    });

    let w = laptop.as_weak();
    cs.on_arc_clicked(move |idx| {
        if let Some(l) = w.upgrade() {
            let screen = l.global::<CircState>().get_screen();
            let i = idx.max(0) as usize;
            RT.with_borrow_mut(|rt| match screen.as_str() {
                "apps" => {
                    rt.app_idx = i;
                    rt.region = Some(Region::Body);
                }
                "browse" => {
                    rt.letter_idx = i;
                    rt.poster_idx = 0;
                    rt.region = Some(Region::Body);
                    l.global::<Browse>().invoke_set_letter(i as i32);
                }
                "collections" => {
                    rt.coll_idx = i;
                    rt.region = Some(Region::Body);
                }
                _ => {}
            });
            sync(&l);
        }
    });

    let w = laptop.as_weak();
    cs.on_arc_step(move |delta| {
        if let Some(l) = w.upgrade() {
            let screen = l.global::<CircState>().get_screen();
            match screen.as_str() {
                "apps" => {
                    let len = l.global::<AppsPage>().get_apps().row_count() as i32;
                    if len > 0 {
                        RT.with_borrow_mut(|rt| {
                            rt.app_idx = ((rt.app_idx as i32 + delta).rem_euclid(len)) as usize;
                            rt.region = Some(Region::Body);
                        });
                    }
                }
                "browse" => {
                    let next_l = RT.with_borrow_mut(|rt| {
                        rt.letter_idx = ((rt.letter_idx as i32 + delta)
                            .rem_euclid(LETTERS.len() as i32))
                            as usize;
                        rt.poster_idx = 0;
                        rt.region = Some(Region::Body);
                        rt.letter_idx
                    });
                    l.global::<Browse>().invoke_set_letter(next_l as i32);
                }
                "collections" => {
                    let len = l.global::<Library>().get_collections().row_count() as i32;
                    if len > 0 {
                        RT.with_borrow_mut(|rt| {
                            rt.coll_idx = ((rt.coll_idx as i32 + delta).rem_euclid(len)) as usize;
                            rt.region = Some(Region::Body);
                        });
                    }
                }
                _ => {}
            }
            sync(&l);
        }
    });

    let w = laptop.as_weak();
    cs.on_poster_clicked(move |idx| {
        if let Some(l) = w.upgrade() {
            let screen = l.global::<CircState>().get_screen();
            let i = idx.max(0) as usize;
            RT.with_borrow_mut(|rt| match screen.as_str() {
                "movie" => rt.movie_page_idx = i.min(MOVIE_PAGES.len() - 1),
                "settings" => {
                    rt.settings_section_idx = i.min(SETTINGS_SECTIONS.len() - 1);
                    rt.settings_row_idx = 0;
                }
                _ => rt.poster_idx = i,
            });
            sync(&l);
        }
    });

    let w = laptop.as_weak();
    cs.on_season_wedge_clicked(move |idx| {
        if let Some(l) = w.upgrade() {
            let i = idx.max(0) as usize;
            RT.with_borrow_mut(|rt| {
                rt.show_season_idx = i;
                rt.show_ep_idx = 0;
                rt.show_focus_seasons = true;
            });
            let sh = l.global::<ShowPageState>();
            if let Some(s) = sh.get_seasons().row_data(i) {
                sh.invoke_select_season(s.rating_key);
            }
            sync(&l);
        }
    });

    let w = laptop.as_weak();
    cs.on_episode_wedge_clicked(move |idx| {
        if let Some(l) = w.upgrade() {
            RT.with_borrow_mut(|rt| {
                rt.show_ep_idx = idx.max(0) as usize;
                rt.show_focus_seasons = false;
            });
            sync(&l);
        }
    });

    let w = laptop.as_weak();
    cs.on_row_clicked(move |idx| {
        if let Some(l) = w.upgrade() {
            handle_row_click(&l, idx.max(0) as usize);
        }
    });

    let w = laptop.as_weak();
    cs.on_recent_app_clicked(move |idx| {
        if let Some(l) = w.upgrade() {
            let apps = l.global::<AppsPage>().get_apps();
            if let Some(a) = apps.row_data(idx.max(0) as usize) {
                l.global::<HomeState>().invoke_launch_app(a.id);
            }
        }
    });

    let w = laptop.as_weak();
    cs.on_home_recent_clicked(move |idx| {
        if let Some(l) = w.upgrade() {
            let cs = l.global::<CircState>();
            if let Some(p) = cs.get_home_recent().row_data(idx.max(0) as usize) {
                let home = l.global::<HomeState>();
                if !p.id.is_empty() {
                    home.invoke_activate_up_next(p.id);
                }
            }
        }
    });

    let w = laptop.as_weak();
    cs.on_live_ring_clicked(move |idx| {
        if let Some(l) = w.upgrade() {
            RT.with_borrow_mut(|rt| rt.sports_ring_idx = idx.max(0) as usize);
            sync(&l);
        }
    });

    let w = laptop.as_weak();
    cs.on_check_leaf_clicked(move || {
        if let Some(l) = w.upgrade() {
            l.global::<InfoState>().invoke_check_leaf();
        }
    });
}

fn step_right_dial(laptop: &LaptopWindow, delta: i32) {
    let screen = laptop.global::<CircState>().get_screen();
    RT.with_borrow_mut(|rt| match screen.as_str() {
        "movie" => {
            let len = MOVIE_PAGES.len() as i32;
            rt.movie_page_idx = ((rt.movie_page_idx as i32 + delta).rem_euclid(len)) as usize;
        }
        "settings" => {
            let len = SETTINGS_SECTIONS.len() as i32;
            rt.settings_section_idx =
                ((rt.settings_section_idx as i32 + delta).rem_euclid(len)) as usize;
            rt.settings_row_idx = 0;
        }
        _ => {
            let len = laptop.global::<CircState>().get_right_posters().row_count() as i32;
            if len > 0 {
                rt.poster_idx = ((rt.poster_idx as i32 + delta).rem_euclid(len)) as usize;
            }
        }
    });
    sync(laptop);
}

fn handle_row_click(laptop: &LaptopWindow, idx: usize) {
    let screen = laptop.global::<CircState>().get_screen();
    if screen == "settings" {
        let sec = RT.with_borrow(|rt| rt.settings_section_idx);
        match sec {
            0 => match idx {
                0 => laptop.global::<Display>().invoke_open_dashboard_picker(),
                1 => {
                    let cur = laptop.global::<Display>().get_circular_accent();
                    let next = match cur.as_str() {
                        "mint" => "amber",
                        "amber" => "sky",
                        "sky" => "rose",
                        _ => "mint",
                    };
                    laptop
                        .global::<Display>()
                        .invoke_set_circular_accent(next.into());
                }
                _ => {}
            },
            7 => laptop.global::<Dash>().invoke_quit(),
            _ => {}
        }
        sync(laptop);
    }
}

fn activate_primary(laptop: &LaptopWindow) {
    let screen = laptop.global::<CircState>().get_screen();
    match screen.as_str() {
        "home" => {
            let home = laptop.global::<HomeState>();
            if let Some(item) = home.get_up_next().row_data(0) {
                home.invoke_activate_up_next(item.key);
            } else {
                home.invoke_activate_just_added();
            }
        }
        "apps" => {
            let idx = RT.with_borrow(|rt| rt.app_idx);
            let apps = laptop.global::<AppsPage>().get_apps();
            if let Some(a) = apps.row_data(idx) {
                laptop.global::<HomeState>().invoke_launch_app(a.id);
            }
        }
        "info" => {
            laptop.global::<InfoState>().invoke_check_leaf();
        }
        "library" => {
            let (_tab, idx) = RT.with_borrow(|rt| (rt.library_tab, rt.poster_idx));
            let lib = laptop.global::<Library>();
            let sec = if lib.get_continue_watching().row_count() > 0 {
                "continue_watching"
            } else {
                "recently_added"
            };
            lib.invoke_select(sec.into(), idx as i32);
        }
        "browse" => {
            let idx = RT.with_borrow(|rt| rt.poster_idx);
            let br = laptop.global::<Browse>();
            if let Some(p) = br.get_items().row_data(idx) {
                br.invoke_activate(p.key);
            }
        }
        "collections" => {
            let idx = RT.with_borrow(|rt| rt.coll_idx);
            let lib = laptop.global::<Library>();
            if let Some(c) = lib.get_collections().row_data(idx) {
                lib.invoke_open_collection(c.rating_key);
            }
        }
        "collection" => {
            let idx = RT.with_borrow(|rt| rt.poster_idx);
            let cp = laptop.global::<CollectionPageState>();
            if let Some(p) = cp.get_items().row_data(idx) {
                laptop.global::<Library>().invoke_open_movie(p.rating_key);
            }
        }
        "movie" => {
            laptop.global::<MoviePageState>().invoke_play();
        }
        "show" => {
            let e_idx = RT.with_borrow(|rt| rt.show_ep_idx);
            let sh = laptop.global::<ShowPageState>();
            if let Some(ep) = sh.get_episodes().row_data(e_idx) {
                sh.invoke_play_episode(ep.rating_key, false);
            }
        }
        _ => {}
    }
}

fn activate_secondary(laptop: &LaptopWindow) {
    let screen = laptop.global::<CircState>().get_screen();
    match screen.as_str() {
        "home" => {
            crate::tv_nav::switch_tab(laptop, crate::shell_tv::Tab::Library);
            sync(laptop);
        }
        "movie" => {
            laptop.global::<MoviePageState>().invoke_play_from_start();
        }
        _ => {}
    }
}

fn activate_tertiary(laptop: &LaptopWindow) {
    let screen = laptop.global::<CircState>().get_screen();
    if screen == "movie" {
        laptop.global::<MoviePageState>().invoke_play_trailer();
    }
}

/// Handle a remote/keyboard key for Circular UI. Returns `Some(true)` if consumed.
pub fn handle_key(laptop: &LaptopWindow, text: &str) -> Option<bool> {
    if laptop.global::<Display>().get_dashboard_ui() != "circular" {
        return None;
    }
    let scr = laptop.global::<TvUi>().get_screen();
    if matches!(
        scr.as_str(),
        "dashboard_picker" | "quick_switch_picker" | "clock_face_picker"
    ) {
        return None;
    }

    let screen = laptop.global::<CircState>().get_screen();
    let region = RT.with_borrow(|rt| rt.region.unwrap_or(Region::Dial));

    if is_back(text) {
        if region != Region::Dial {
            RT.with_borrow_mut(|rt| rt.region = Some(Region::Dial));
            sync(laptop);
            return Some(true);
        }
        crate::tv_nav::go_back(laptop);
        sync(laptop);
        return Some(true);
    }

    if is_ok(text) {
        match region {
            Region::Dial => {
                RT.with_borrow_mut(|rt| rt.region = Some(Region::Body));
                sync(laptop);
            }
            Region::RightDial | Region::Header => activate_primary(laptop),
            Region::Body | Region::Action => {
                if screen == "settings" {
                    let idx = RT.with_borrow(|rt| rt.settings_row_idx);
                    handle_row_click(laptop, idx);
                } else {
                    activate_primary(laptop);
                }
            }
        }
        return Some(true);
    }

    match decode_dir(text) {
        Some(Dir::Up) => {
            match region {
                Region::Dial => step_section(laptop, -1),
                Region::RightDial => step_right_dial(laptop, -1),
                Region::Body => {
                    if screen == "apps" {
                        let len = laptop.global::<AppsPage>().get_apps().row_count() as i32;
                        if len > 0 {
                            RT.with_borrow_mut(|rt| {
                                rt.app_idx = ((rt.app_idx as i32 - 1).rem_euclid(len)) as usize
                            });
                        }
                    } else if screen == "browse" {
                        let next_l = RT.with_borrow_mut(|rt| {
                            rt.letter_idx =
                                ((rt.letter_idx as i32 - 1).rem_euclid(LETTERS.len() as i32))
                                    as usize;
                            rt.poster_idx = 0;
                            rt.letter_idx
                        });
                        laptop.global::<Browse>().invoke_set_letter(next_l as i32);
                    } else if screen == "settings" {
                        let len = laptop.global::<CircState>().get_rows().row_count() as i32;
                        if len > 0 {
                            RT.with_borrow_mut(|rt| {
                                rt.settings_row_idx =
                                    ((rt.settings_row_idx as i32 - 1).rem_euclid(len)) as usize
                            });
                        }
                    } else if screen == "show" {
                        RT.with_borrow_mut(|rt| {
                            if rt.show_focus_seasons {
                                rt.show_season_idx = rt.show_season_idx.saturating_sub(1);
                                rt.show_ep_idx = 0;
                            } else {
                                rt.show_ep_idx = rt.show_ep_idx.saturating_sub(1);
                            }
                        });
                    } else if screen == "collections" {
                        let len = laptop.global::<Library>().get_collections().row_count() as i32;
                        if len > 0 {
                            RT.with_borrow_mut(|rt| {
                                rt.coll_idx = ((rt.coll_idx as i32 - 1).rem_euclid(len)) as usize
                            });
                        }
                    } else {
                        step_right_dial(laptop, -1);
                    }
                    sync(laptop);
                }
                _ => {
                    RT.with_borrow_mut(|rt| rt.region = Some(Region::Header));
                    sync(laptop);
                }
            }
            Some(true)
        }
        Some(Dir::Down) => {
            match region {
                Region::Dial => step_section(laptop, 1),
                Region::RightDial => step_right_dial(laptop, 1),
                Region::Body => {
                    if screen == "apps" {
                        let len = laptop.global::<AppsPage>().get_apps().row_count() as i32;
                        if len > 0 {
                            RT.with_borrow_mut(|rt| {
                                rt.app_idx = ((rt.app_idx as i32 + 1).rem_euclid(len)) as usize
                            });
                        }
                    } else if screen == "browse" {
                        let next_l = RT.with_borrow_mut(|rt| {
                            rt.letter_idx =
                                ((rt.letter_idx as i32 + 1).rem_euclid(LETTERS.len() as i32))
                                    as usize;
                            rt.poster_idx = 0;
                            rt.letter_idx
                        });
                        laptop.global::<Browse>().invoke_set_letter(next_l as i32);
                    } else if screen == "settings" {
                        let len = laptop.global::<CircState>().get_rows().row_count() as i32;
                        if len > 0 {
                            RT.with_borrow_mut(|rt| {
                                rt.settings_row_idx =
                                    ((rt.settings_row_idx as i32 + 1).rem_euclid(len)) as usize
                            });
                        }
                    } else if screen == "show" {
                        RT.with_borrow_mut(|rt| {
                            if rt.show_focus_seasons {
                                rt.show_season_idx += 1;
                                rt.show_ep_idx = 0;
                            } else {
                                rt.show_ep_idx += 1;
                            }
                        });
                    } else if screen == "collections" {
                        let len = laptop.global::<Library>().get_collections().row_count() as i32;
                        if len > 0 {
                            RT.with_borrow_mut(|rt| {
                                rt.coll_idx = ((rt.coll_idx as i32 + 1).rem_euclid(len)) as usize
                            });
                        }
                    } else {
                        step_right_dial(laptop, 1);
                    }
                    sync(laptop);
                }
                _ => {
                    RT.with_borrow_mut(|rt| rt.region = Some(Region::Body));
                    sync(laptop);
                }
            }
            Some(true)
        }
        Some(Dir::Right) => {
            RT.with_borrow_mut(|rt| match region {
                Region::Dial => {
                    if screen == "show" {
                        rt.region = Some(Region::Body);
                        rt.show_focus_seasons = true;
                    } else if screen == "library" || screen == "movie" || screen == "settings" {
                        rt.region = Some(Region::RightDial);
                    } else {
                        rt.region = Some(Region::Body);
                    }
                }
                Region::Body if screen == "show" => {
                    rt.show_focus_seasons = false;
                }
                Region::Body if laptop.global::<CircState>().get_has_right_dial() => {
                    rt.region = Some(Region::RightDial);
                }
                _ => {}
            });
            sync(laptop);
            Some(true)
        }
        Some(Dir::Left) => {
            RT.with_borrow_mut(|rt| match region {
                Region::RightDial => rt.region = Some(Region::Body),
                Region::Body if screen == "show" && !rt.show_focus_seasons => {
                    rt.show_focus_seasons = true;
                }
                _ => rt.region = Some(Region::Dial),
            });
            sync(laptop);
            Some(true)
        }
        None => None,
    }
}

/// Minimal tile rects for `tv_nav::tile_rects` (Circular manages focus internally).
pub fn tile_rects(_laptop: &LaptopWindow, _page: &Page) -> Vec<Rect> {
    vec![Rect {
        x: 20.0,
        y: 492.0,
        w: 480.0,
        h: 96.0,
    }]
}

/// Rebuild `CircState` from the active screen and existing app globals.
pub fn sync(laptop: &LaptopWindow) {
    let cs = laptop.global::<CircState>();
    let u = laptop.global::<TvUi>().get_u().max(0.1);
    let accent = accent_color(laptop);
    let screen = screen_id_for_nav(laptop);
    sync_section_idx_from_screen(screen);

    let (hm, ampm) = central_clock();
    let info = laptop.global::<InfoState>();
    let temp = info.get_temp().to_string();
    let cond = info.get_condition().to_string();
    let meta = if temp.is_empty() {
        ampm
    } else {
        format!("{ampm} · {temp} {cond}")
    };
    cs.set_clock_hm(hm.into());
    cs.set_clock_meta(meta.into());

    let (sec_idx, region) = RT.with_borrow(|rt| (rt.section_idx, rt.region.unwrap_or(Region::Dial)));
    cs.set_screen(screen.into());
    cs.set_region(region.as_str().into());
    cs.set_section_index(sec_idx as i32);

    // Build section dial labels (wrapping around 3 o'clock pointer)
    let mut sec_labels = Vec::with_capacity(SECTIONS.len());
    for (i, (name, _)) in SECTIONS.iter().enumerate() {
        let d = dial::wrapped_delta(i, sec_idx, SECTIONS.len());
        let (size, op) = dial::section_label_style(d.abs());
        if op <= 0.01 {
            continue;
        }
        let (x, y) = dial::polar(
            dial::SECTION_DIAL_CX,
            dial::SECTION_DIAL_CY,
            dial::SECTION_LABEL_R,
            (d as f32) * dial::SECTION_STEP_DEG,
        );
        sec_labels.push(CircDialLabel {
            index: i as i32,
            label: (*name).into(),
            sub: SharedString::default(),
            x: x * u,
            y: y * u,
            font_size: size * u,
            opacity: op,
            selected: d == 0,
            danger: false,
        });
    }
    cs.set_section_labels(ModelRc::new(VecModel::from(sec_labels)));

    // Reset per-screen collections
    cs.set_has_right_dial(false);
    cs.set_right_labels(ModelRc::default());
    cs.set_right_posters(ModelRc::default());
    cs.set_arc_items(ModelRc::default());
    cs.set_arc_guide_commands(SharedString::default());
    cs.set_header_tabs(ModelRc::default());
    cs.set_header_chips(ModelRc::default());
    cs.set_header_back(SharedString::default());
    cs.set_header_note(SharedString::default());
    cs.set_rows(ModelRc::default());
    cs.set_rows_right(ModelRc::default());
    cs.set_rows_heading(SharedString::default());
    cs.set_rows_right_heading(SharedString::default());
    cs.set_secondary_label(SharedString::default());
    cs.set_tertiary_label(SharedString::default());
    cs.set_summary(SharedString::default());
    cs.set_has_backdrop(false);

    match screen {
        "home" => sync_home(laptop, &cs, u),
        "apps" => sync_apps(laptop, &cs, u),
        "info" => sync_info(laptop, &cs, u),
        "library" => sync_library(laptop, &cs, u),
        "browse" => sync_browse(laptop, &cs, u),
        "movie" => sync_movie(laptop, &cs, u),
        "show" => sync_show(laptop, &cs, u, accent),
        "collections" => sync_collections(laptop, &cs, u),
        "collection" => sync_collection_page(laptop, &cs, u),
        "sports" => sync_sports(laptop, &cs, u),
        "settings" => sync_settings(laptop, &cs, u),
        _ => sync_home(laptop, &cs, u),
    }
}

fn is_episode_meta(meta: &str) -> bool {
    let bytes = meta.as_bytes();
    for i in 0..bytes.len().saturating_sub(2) {
        if bytes[i] == b'S' && bytes[i + 1].is_ascii_digit() {
            if meta[i..].contains('E') && meta[i..].contains('·') {
                return true;
            }
        }
    }
    false
}

fn friendly_weather_glyph(glyph: &str) -> &str {
    match glyph {
        "clear" | "clear-day" | "clear-night" => "Clear",
        "partly" | "partly-cloudy" | "partly-day" | "partly-night" => "Partly cloudy",
        "cloud" | "cloudy" => "Cloudy",
        "fog" => "Fog",
        "rain" | "showers" | "drizzle" => "Rain",
        "snow" => "Snow",
        "storm" | "thunder" => "Storms",
        other => other,
    }
}

fn sync_home(laptop: &LaptopWindow, cs: &CircState, u: f32) {
    let home = laptop.global::<HomeState>();
    let up_opt = home.get_up_next().row_data(0);
    if let Some(up) = up_opt {
        let is_ep = is_episode_meta(&up.meta);
        cs.set_eyebrow("UP NEXT".into());
        cs.set_title(up.title);
        cs.set_meta(up.meta);
        cs.set_progress(up.progress);
        cs.set_primary_label("Resume".into());
        cs.set_secondary_label(if is_ep { "Episodes" } else { "Details" }.into());
        cs.set_has_hero_art(up.has_thumb);
        cs.set_has_backdrop(up.has_thumb);
        if up.has_thumb {
            cs.set_hero_art(up.thumb.clone());
            cs.set_backdrop_art(up.thumb);
        }
    } else {
        cs.set_eyebrow("JUST ADDED".into());
        cs.set_title("Nothing queued".into());
        cs.set_meta(SharedString::default());
        cs.set_progress(0.0);
        cs.set_primary_label("Browse Library".into());
        cs.set_secondary_label(SharedString::default());
        cs.set_has_hero_art(false);
        cs.set_has_backdrop(false);
    }

    // Recently played row (up to 4 items from On Deck / Up Next queue; see F7)
    let up_list = home.get_up_next();
    let mut home_recent = Vec::new();
    for i in 1..up_list.row_count().min(5) {
        if let Some(item) = up_list.row_data(i) {
            let title_str = item.title.to_string();
            home_recent.push(CircPosterItem {
                index: home_recent.len() as i32,
                id: item.key,
                title: item.title,
                sub: item.meta,
                progress: item.progress,
                watched: item.progress >= 0.98,
                art: item.thumb,
                has_art: item.has_thumb,
                tint: hash_tint(&title_str),
                ..Default::default()
            });
        }
    }
    if home_recent.is_empty() {
        let cw = laptop.global::<Library>().get_continue_watching();
        for i in 0..cw.row_count().min(4) {
            if let Some(p) = cw.row_data(i) {
                let title_str = p.title.to_string();
                home_recent.push(CircPosterItem {
                    index: home_recent.len() as i32,
                    id: SharedString::default(),
                    title: p.title,
                    sub: p.subtitle,
                    progress: p.progress,
                    watched: p.progress >= 0.98,
                    art: p.poster,
                    has_art: p.has_poster,
                    tint: hash_tint(&title_str),
                    ..Default::default()
                });
            }
        }
    }
    cs.set_home_recent(ModelRc::new(VecModel::from(home_recent)));

    let reg = RT.with_borrow(|rt| rt.region.unwrap_or(Region::Dial));
    cs.set_primary_focused(reg == Region::Body || reg == Region::Action);
    cs.set_secondary_focused(false);
    cs.set_hint("▲ ▼ turn dial · ▶ enter Home · OK Resume".into());

    // Tonight (up to 3 rows from hourly forecast)
    let mut tonight = Vec::new();
    let info = laptop.global::<InfoState>();
    let hours = info.get_hours();
    for i in 0..hours.row_count().min(3) {
        if let Some(h) = hours.row_data(i) {
            tonight.push(CircSimpleRow {
                index: i as i32,
                col1: h.label,
                col2: format!("{} {}", h.temp, friendly_weather_glyph(&h.glyph)).into(),
                ..Default::default()
            });
        }
    }
    cs.set_tonight_rows(ModelRc::new(VecModel::from(tonight)));

    // Recent apps (up to 4 round logos)
    let apps = laptop.global::<AppsPage>().get_apps();
    let mut recent = Vec::new();
    for i in 0..apps.row_count().min(4) {
        if let Some(a) = apps.row_data(i) {
            recent.push(CircArcItem {
                index: i as i32,
                id: a.id,
                initials: abbr(&a.name).into(),
                art: a.logo,
                has_art: a.has_logo,
                tint: a.color,
                round: true,
                size: 72.0 * u,
                height: 72.0 * u,
                opacity: 1.0,
                ..Default::default()
            });
        }
    }
    cs.set_recent_apps(ModelRc::new(VecModel::from(recent)));
}

fn sync_apps(laptop: &LaptopWindow, cs: &CircState, u: f32) {
    let apps = laptop.global::<AppsPage>().get_apps();
    let n = apps.row_count();
    let focus = RT.with_borrow_mut(|rt| {
        if n > 0 && rt.app_idx >= n {
            rt.app_idx = 0;
        }
        rt.app_idx
    });
    cs.set_arc_guide_commands(
        dial::guide_arc_path(dial::SECTION_DIAL_CX, dial::SECTION_DIAL_CY, 1010.0, -28.0, 28.0)
            .into(),
    );
    let mut items = Vec::new();
    for i in 0..n {
        let Some(a) = apps.row_data(i) else { continue };
        let d = dial::wrapped_delta(i, focus, n);
        if d.abs() > 4 {
            continue;
        }
        let (size, lsize, op) = match d.abs() {
            0 => (104.0, 40.0, 1.0),
            1 => (64.0, 24.0, 0.85),
            2 => (56.0, 22.0, 0.60),
            3 => (48.0, 20.0, 0.40),
            _ => (42.0, 18.0, 0.25),
        };
        let (x, y) = dial::polar(
            dial::SECTION_DIAL_CX,
            dial::SECTION_DIAL_CY,
            1010.0,
            (d as f32) * 6.6,
        );
        items.push(CircArcItem {
            index: i as i32,
            id: a.id,
            label: a.name.clone(),
            sub: SharedString::default(),
            initials: abbr(&a.name).into(),
            art: a.logo,
            has_art: a.has_logo,
            tint: a.color,
            x: x * u,
            y: y * u,
            size: size * u,
            height: size * u,
            label_size: lsize * u,
            opacity: op,
            focused: d == 0,
            round: true,
        });
    }
    cs.set_arc_items(ModelRc::new(VecModel::from(items)));
    if let Some(a) = apps.row_data(focus) {
        cs.set_eyebrow(format!("APP {} OF {} · A–Z", focus + 1, n.max(1)).into());
        cs.set_title(a.name);
        cs.set_meta("Opens full screen · F12 comes back".into());
        cs.set_primary_label("Open".into());
        cs.set_primary_focused(RT.with_borrow(|rt| rt.region == Some(Region::Body)));
    }
    cs.set_hint("▲ ▼ slide app arc · ◀ dial · OK Open".into());
}

fn sync_info(laptop: &LaptopWindow, cs: &CircState, u: f32) {
    let info = laptop.global::<InfoState>();
    cs.set_info_temp(info.get_temp());
    cs.set_info_condition(info.get_condition());
    cs.set_info_advisory(if info.get_has_alert() {
        format!("{} · {}", info.get_alert_event(), info.get_alert_until()).into()
    } else {
        SharedString::default()
    });
    let leaf_state = info.get_leaf_state();
    let has_leaf = leaf_state == "charging" || leaf_state == "done";
    cs.set_info_has_leaf(has_leaf);
    cs.set_info_top_label(if has_leaf {
        info.get_leaf_headline()
    } else {
        info.get_today_range()
    });

    let now = Utc::now().with_timezone(&chrono_tz::America::Chicago);
    let now_deg = ((now.hour() % 12) as f32 + now.minute() as f32 / 60.0) * 30.0;
    let (hx, hy) = dial::clock_polar(dial::CLOCK_CX, dial::CLOCK_CY, 160.0, now_deg);
    cs.set_info_hand_commands(
        format!(
            "M {:.1} {:.1} L {hx:.1} {hy:.1}",
            dial::CLOCK_CX,
            dial::CLOCK_CY
        )
        .into(),
    );

    let hours = info.get_hours();
    let mut temp_items = Vec::new();
    let mut rain_start: Option<f32> = None;
    let mut rain_end: Option<f32> = None;
    for i in 0..hours.row_count().min(12) {
        if let Some(h) = hours.row_data(i) {
            let deg = now_deg + (i as f32) * 30.0;
            let (tx, ty) = dial::clock_polar(dial::CLOCK_CX, dial::CLOCK_CY, dial::CLOCK_TEMP_R, deg);
            let is_rain = h.precip >= 50;
            if is_rain {
                if rain_start.is_none() {
                    rain_start = Some(deg);
                }
                rain_end = Some(deg + 30.0);
            }
            temp_items.push(CircClockTemp {
                label: h.label,
                temp: h.temp,
                x: tx * u,
                y: ty * u,
                is_now: i == 0,
                is_rain,
            });
        }
    }
    cs.set_info_hours(ModelRc::new(VecModel::from(temp_items)));
    if let (Some(rs), Some(re)) = (rain_start, rain_end) {
        cs.set_info_rain_arc(
            dial::clock_arc_path(dial::CLOCK_CX, dial::CLOCK_CY, dial::CLOCK_FACE_R, rs, re).into(),
        );
    } else {
        cs.set_info_rain_arc(SharedString::default());
    }

    if has_leaf {
        let end_deg = now_deg + (info.get_leaf_now().clamp(0.0, 1.0) * 180.0).max(20.0);
        cs.set_info_leaf_arc(
            dial::clock_arc_path(
                dial::CLOCK_CX,
                dial::CLOCK_CY,
                dial::CLOCK_LEAF_R,
                now_deg,
                end_deg,
            )
            .into(),
        );
        let (lx, ly) = dial::clock_polar(dial::CLOCK_CX, dial::CLOCK_CY, dial::CLOCK_LEAF_R, end_deg);
        cs.set_info_leaf_end_x(lx * u);
        cs.set_info_leaf_end_y(ly * u);
    } else {
        cs.set_info_leaf_arc(SharedString::default());
    }

    let days = info.get_days();
    let mut day_rows = Vec::new();
    for i in 0..days.row_count().min(5) {
        if let Some(d) = days.row_data(i) {
            day_rows.push(CircSimpleRow {
                index: i as i32,
                col1: d.label,
                col2: format!("{} / {}", d.hi, d.lo).into(),
                col3: friendly_weather_glyph(&d.glyph).into(),
                ..Default::default()
            });
        }
    }
    cs.set_info_days(ModelRc::new(VecModel::from(day_rows)));
    cs.set_hint("▲ ▼ turn dial · OK Check Leaf".into());
}

fn sync_library(laptop: &LaptopWindow, cs: &CircState, u: f32) {
    cs.set_has_right_dial(true);
    let (tab, mut focus) = RT.with_borrow(|rt| (rt.library_tab, rt.poster_idx));
    cs.set_header_tabs(ModelRc::new(VecModel::from(vec![
        CircChip { index: 0, label: "Movies".into(), active: tab == 0, ..Default::default() },
        CircChip { index: 1, label: "TV Series".into(), active: tab == 1, ..Default::default() },
        CircChip { index: 2, label: "Browse all".into(), active: tab == 2, ..Default::default() },
    ])));

    let lib = laptop.global::<Library>();
    let cw = lib.get_continue_watching();
    let items = if cw.row_count() > 0 {
        cw
    } else {
        lib.get_recently_added()
    };
    let n = items.row_count();
    if n > 0 && focus >= n {
        focus = 0;
        RT.with_borrow_mut(|rt| rt.poster_idx = 0);
    }

    let mut posters = Vec::new();
    for i in 0..n {
        let Some(p) = items.row_data(i) else { continue };
        let d = dial::wrapped_delta(i, focus, n);
        let (w, h, op) = dial::poster_style(d.abs());
        if op <= 0.01 {
            continue;
        }
        let (x, y) = dial::polar(
            dial::RIGHT_DIAL_CX,
            dial::RIGHT_DIAL_CY,
            dial::RIGHT_POSTER_R,
            180.0 - (d as f32) * 13.0,
        );
        let title_str = p.title.to_string();
        posters.push(CircPosterItem {
            index: i as i32,
            id: SharedString::default(),
            title: p.title,
            year: SharedString::default(),
            art: p.poster,
            has_art: p.has_poster,
            tint: hash_tint(&title_str),
            x: x * u,
            y: y * u,
            w: w * u,
            h: h * u,
            opacity: op,
            focused: d == 0,
            ..Default::default()
        });
    }
    cs.set_right_posters(ModelRc::new(VecModel::from(posters)));

    if let Some(p) = items.row_data(focus) {
        cs.set_eyebrow(if tab == 1 { "TV SERIES" } else { "MOVIES" }.into());
        cs.set_title(p.title);
        cs.set_meta(p.subtitle);
        cs.set_primary_label("Resume".into());
        cs.set_secondary_label("From start".into());
    } else {
        cs.set_eyebrow("LIBRARY".into());
        cs.set_title("No titles yet".into());
    }
    cs.set_hint("▲ ▼ turn poster dial · ◀ dial · OK open".into());
}

fn sync_browse(laptop: &LaptopWindow, cs: &CircState, u: f32) {
    cs.set_has_right_dial(true);
    cs.set_header_back("Library".into());
    let lidx = RT.with_borrow(|rt| rt.letter_idx.min(LETTERS.len() - 1));
    let mut keys = Vec::new();
    for (i, ch) in LETTERS.iter().enumerate() {
        let d = dial::wrapped_delta(i, lidx, LETTERS.len());
        if d.abs() > 5 {
            continue;
        }
        let (x, y) = dial::polar(
            dial::SECTION_DIAL_CX,
            dial::SECTION_DIAL_CY,
            1000.0,
            (d as f32) * 6.2,
        );
        keys.push(CircArcItem {
            index: i as i32,
            initials: (*ch).into(),
            tint: Color::from_rgb_u8(0x14, 0x1C, 0x20),
            x: x * u,
            y: y * u,
            size: 52.0 * u,
            height: 52.0 * u,
            label_size: 18.0 * u,
            opacity: if d.abs() <= 2 { 1.0 } else { 0.55 },
            focused: d == 0,
            round: true,
            ..Default::default()
        });
    }
    cs.set_arc_items(ModelRc::new(VecModel::from(keys)));

    let browse = laptop.global::<Browse>();
    let items = browse.get_items();
    let n = items.row_count();
    let focus = RT.with_borrow(|rt| rt.poster_idx.min(n.saturating_sub(1)));
    let mut posters = Vec::new();
    for i in 0..n {
        let Some(p) = items.row_data(i) else { continue };
        let d = dial::wrapped_delta(i, focus, n);
        let (w, h, op) = dial::poster_style(d.abs());
        if op <= 0.01 {
            continue;
        }
        let (x, y) = dial::polar(
            dial::RIGHT_DIAL_CX,
            dial::RIGHT_DIAL_CY,
            dial::RIGHT_POSTER_R,
            180.0 - (d as f32) * 13.0,
        );
        posters.push(CircPosterItem {
            index: i as i32,
            title: p.title,
            art: p.poster,
            has_art: p.has_poster,
            tint: hash_tint("browse"),
            x: x * u,
            y: y * u,
            w: w * u,
            h: h * u,
            opacity: op,
            focused: d == 0,
            ..Default::default()
        });
    }
    cs.set_right_posters(ModelRc::new(VecModel::from(posters)));
    cs.set_eyebrow(format!("BROWSE · {}", LETTERS[lidx]).into());
    if let Some(p) = items.row_data(focus) {
        cs.set_title(p.title);
        cs.set_meta(p.meta);
        cs.set_primary_label("Play".into());
    }
    cs.set_hint("▲ ▼ pick letter · ▶ results · ◀ dial".into());
}

fn sync_movie(laptop: &LaptopWindow, cs: &CircState, u: f32) {
    cs.set_has_right_dial(true);
    let m = laptop.global::<MoviePageState>();
    let pidx = RT.with_borrow(|rt| rt.movie_page_idx.min(MOVIE_PAGES.len() - 1));
    cs.set_has_backdrop(m.get_has_backdrop());
    if m.get_has_backdrop() {
        cs.set_backdrop_art(m.get_backdrop());
    }

    let mut labels = Vec::new();
    for (i, name) in MOVIE_PAGES.iter().enumerate() {
        let d = dial::wrapped_delta(i, pidx, MOVIE_PAGES.len());
        let (size, op) = dial::right_label_style(d.abs());
        let (x, y) = dial::polar(
            dial::RIGHT_DIAL_CX,
            dial::RIGHT_DIAL_CY,
            dial::RIGHT_LABEL_R,
            180.0 - (d as f32) * 11.0,
        );
        labels.push(CircDialLabel {
            index: i as i32,
            label: (*name).into(),
            x: x * u,
            y: y * u,
            font_size: size * u,
            opacity: op,
            selected: d == 0,
            ..Default::default()
        });
    }
    cs.set_right_labels(ModelRc::new(VecModel::from(labels)));
    cs.set_eyebrow(m.get_title());
    cs.set_title(MOVIE_PAGES[pidx].into());
    cs.set_meta(m.get_short_meta());
    cs.set_summary(m.get_summary());
    cs.set_primary_label(m.get_play_label());
    if m.get_show_from_start() {
        cs.set_secondary_label("From start".into());
    }
    if m.get_has_trailer() {
        cs.set_tertiary_label("Trailer".into());
    }
    cs.set_hint("▲ ▼ turn page dial · ◀ dial · OK Play".into());
}

fn sync_show(laptop: &LaptopWindow, cs: &CircState, u: f32, accent: Color) {
    let sh = laptop.global::<ShowPageState>();
    let seasons = sh.get_seasons();
    let sn = seasons.row_count();
    let (mut s_idx, mut e_idx, focus_seasons) =
        RT.with_borrow(|rt| (rt.show_season_idx, rt.show_ep_idx, rt.show_focus_seasons));
    if sn > 0 && s_idx >= sn {
        s_idx = 0;
        RT.with_borrow_mut(|rt| rt.show_season_idx = 0);
    }

    cs.set_eyebrow("LIBRARY · TV SERIES".into());
    cs.set_title(sh.get_title());
    cs.set_meta(sh.get_meta());
    cs.set_has_backdrop(sh.get_has_backdrop());
    if sh.get_has_backdrop() {
        cs.set_backdrop_art(sh.get_backdrop());
    }
    cs.set_show_focus_seasons(focus_seasons);

    // Inner seasons ring
    let mut s_wedges = Vec::new();
    if sn > 0 {
        let step = 360.0 / (sn as f32);
        let gap = 1.4_f32.min(step * 0.12);
        for i in 0..sn {
            let start = (i as f32) * step + gap * 0.5;
            let end = ((i + 1) as f32) * step - gap * 0.5;
            let focused = i == s_idx;
            let (cmd, lx, ly) = dial::wedge_path(
                dial::SHOW_RING_CX,
                dial::SHOW_RING_CY,
                dial::SHOW_SEASON_R1,
                dial::SHOW_SEASON_R2,
                start,
                end,
                if focused && focus_seasons { 8.0 } else { 0.0 },
            );
            s_wedges.push(CircWedge {
                index: i as i32,
                label: format!("S{}", i + 1).into(),
                commands: cmd.into(),
                lx: lx * u,
                ly: ly * u,
                fill: if focused {
                    accent
                } else {
                    Color::from_rgb_u8(0x14, 0x1C, 0x20)
                },
                stroke: if focused {
                    accent
                } else {
                    Color::from_rgb_u8(0x26, 0x36, 0x3A)
                },
                label_color: if focused {
                    Color::from_rgb_u8(0x06, 0x2A, 0x22)
                } else {
                    Color::from_rgb_u8(0xC9, 0xD3, 0xD5)
                },
                label_size: if focused { 22.0 * u } else { 17.0 * u },
                focused,
                in_progress: false,
            });
        }
    }
    cs.set_show_season_wedges(ModelRc::new(VecModel::from(s_wedges)));

    // Outer episodes ring — draws AS MANY WEDGES AS THERE ARE EPISODES (Jason's decision 1b).
    let eps = sh.get_episodes();
    let en = eps.row_count();
    if en > 0 && e_idx >= en {
        e_idx = 0;
        RT.with_borrow_mut(|rt| rt.show_ep_idx = 0);
    }
    let mut e_wedges = Vec::new();
    if en > 0 {
        let step = 360.0 / (en as f32);
        let gap = 1.2_f32.min(step * 0.14);
        for i in 0..en {
            let Some(ep) = eps.row_data(i) else { continue };
            let start = (i as f32) * step + gap * 0.5;
            let end = ((i + 1) as f32) * step - gap * 0.5;
            let focused = i == e_idx;
            let in_prog = ep.progress > 0.0 && ep.progress < 0.98;
            let watched = ep.watched || ep.progress >= 0.98;
            let pull = if focused && !focus_seasons {
                12.0
            } else if in_prog {
                8.0
            } else {
                0.0
            };
            let (cmd, lx, ly) = dial::wedge_path(
                dial::SHOW_RING_CX,
                dial::SHOW_RING_CY,
                dial::SHOW_EP_R1,
                dial::SHOW_EP_R2,
                start,
                end,
                pull,
            );
            let fill = if in_prog || focused {
                accent
            } else if watched {
                Color::from_argb_u8(0x4D, accent.red(), accent.green(), accent.blue())
            } else {
                Color::from_rgb_u8(0x14, 0x1C, 0x20)
            };
            let label_color = if in_prog || focused {
                Color::from_rgb_u8(0x06, 0x2A, 0x22)
            } else {
                Color::from_rgb_u8(0xC9, 0xD3, 0xD5)
            };
            e_wedges.push(CircWedge {
                index: i as i32,
                label: format!("{}", i + 1).into(),
                commands: cmd.into(),
                lx: lx * u,
                ly: ly * u,
                fill,
                stroke: if focused {
                    Color::from_rgb_u8(0xE9, 0xFB, 0xFF)
                } else {
                    Color::from_rgb_u8(0x26, 0x36, 0x3A)
                },
                label_color,
                label_size: if focused { 20.0 * u } else { 15.0 * u },
                focused,
                in_progress: in_prog,
            });
        }
        if let Some(ep) = eps.row_data(e_idx) {
            cs.set_show_hub_title(format!("S{} · E{}", s_idx + 1, e_idx + 1).into());
            cs.set_show_hub_sub(if ep.left.is_empty() { ep.meta.clone() } else { ep.left });
            cs.set_show_ep_title(ep.title);
            cs.set_show_ep_meta(format!("Season {} · {}", s_idx + 1, ep.meta).into());
            cs.set_show_ep_has_art(ep.has_thumb);
            if ep.has_thumb {
                cs.set_show_ep_art(ep.thumb);
            }
            cs.set_primary_label(if ep.can_resume { "Resume" } else { "Play" }.into());
            cs.set_secondary_label("Cast & extras ›".into());
        }
    }
    cs.set_show_episode_wedges(ModelRc::new(VecModel::from(e_wedges)));
    cs.set_hint("◀ ▶ switch rings · ▲ ▼ turn ring · OK Play".into());
}

fn sync_collections(laptop: &LaptopWindow, cs: &CircState, u: f32) {
    let lib = laptop.global::<Library>();
    let cols = lib.get_collections();
    let n = cols.row_count();
    let focus = RT.with_borrow(|rt| rt.coll_idx.min(n.saturating_sub(1)));
    let mut items = Vec::new();
    for i in 0..n {
        let Some(c) = cols.row_data(i) else { continue };
        let d = dial::wrapped_delta(i, focus, n);
        if d.abs() > 4 {
            continue;
        }
        let (x, y) = dial::polar(
            dial::SECTION_DIAL_CX,
            dial::SECTION_DIAL_CY,
            1010.0,
            (d as f32) * 7.0,
        );
        let focused = d == 0;
        items.push(CircArcItem {
            index: i as i32,
            label: c.title,
            sub: format!("{} movies", c.child_count).into(),
            art: c.poster,
            has_art: c.has_poster,
            tint: hash_tint("coll"),
            x: x * u,
            y: y * u,
            size: (if focused { 80.0 } else { 52.0 }) * u,
            height: (if focused { 120.0 } else { 78.0 }) * u,
            label_size: (if focused { 34.0 } else { 22.0 }) * u,
            opacity: if focused { 1.0 } else { 0.6 },
            focused,
            round: false,
            ..Default::default()
        });
    }
    cs.set_arc_items(ModelRc::new(VecModel::from(items)));
    if let Some(c) = cols.row_data(focus) {
        cs.set_eyebrow(format!("COLLECTION {} OF {} · A–Z", focus + 1, n.max(1)).into());
        cs.set_title(c.title);
        cs.set_meta(format!("{} movies", c.child_count).into());
        cs.set_primary_label("Open collection".into());
        cs.set_has_hero_art(c.has_poster);
        if c.has_poster {
            cs.set_hero_art(c.poster);
        }
    }
    cs.set_hint("▲ ▼ slide collections · OK Open".into());
}

fn sync_collection_page(laptop: &LaptopWindow, cs: &CircState, u: f32) {
    cs.set_has_right_dial(true);
    cs.set_header_back("Collections".into());
    let cp = laptop.global::<CollectionPageState>();
    let items = cp.get_items();
    let n = items.row_count();
    let focus = RT.with_borrow(|rt| rt.poster_idx.min(n.saturating_sub(1)));
    let mut posters = Vec::new();
    for i in 0..n {
        let Some(p) = items.row_data(i) else { continue };
        let d = dial::wrapped_delta(i, focus, n);
        let (w, h, op) = dial::poster_style(d.abs());
        if op <= 0.01 {
            continue;
        }
        let (x, y) = dial::polar(
            dial::RIGHT_DIAL_CX,
            dial::RIGHT_DIAL_CY,
            dial::RIGHT_POSTER_R,
            180.0 - (d as f32) * 13.0,
        );
        posters.push(CircPosterItem {
            index: i as i32,
            title: p.title,
            year: p.year,
            art: p.poster,
            has_art: p.has_poster,
            tint: hash_tint("colpage"),
            x: x * u,
            y: y * u,
            w: w * u,
            h: h * u,
            opacity: op,
            focused: d == 0,
            ..Default::default()
        });
    }
    cs.set_right_posters(ModelRc::new(VecModel::from(posters)));
    cs.set_eyebrow(cp.get_title());
    if let Some(p) = items.row_data(focus) {
        cs.set_title(p.title);
        cs.set_meta(p.year);
        cs.set_primary_label("Play".into());
    }
    cs.set_hint("▲ ▼ movie · ◀ ▶ decade · OK Play".into());
}

fn sync_sports(laptop: &LaptopWindow, cs: &CircState, u: f32) {
    let (tab, pill, r_idx) = RT.with_borrow(|rt| (rt.sports_tab, rt.sports_pill, rt.sports_ring_idx));
    cs.set_header_tabs(ModelRc::new(VecModel::from(vec![
        CircChip { index: 0, label: "Scoreboard".into(), active: tab == 0, ..Default::default() },
        CircChip { index: 1, label: "Competitions".into(), active: tab == 1, ..Default::default() },
    ])));
    let pills = if tab == 0 {
        vec!["All", "NFL", "NBA", "MLB", "NHL", "Soccer"]
    } else {
        vec!["All", "Golf", "Tennis", "Motorsport", "Combat", "Darts"]
    };
    cs.set_header_chips(ModelRc::new(VecModel::from(
        pills
            .into_iter()
            .enumerate()
            .map(|(i, label)| CircChip {
                index: i as i32,
                label: label.into(),
                active: i == pill,
                ..Default::default()
            })
            .collect::<Vec<_>>(),
    )));

    let sb = laptop.global::<Scoreboard>();
    let live = sb.get_live_cards();
    let mut rings = Vec::new();
    let live_color = Color::from_rgb_u8(0xFF, 0x8A, 0x80);
    for i in 0..live.row_count().min(6) {
        let Some(g) = live.row_data(i) else { continue };
        let col = (i % 3) as f32;
        let row = (i / 3) as f32;
        let cx = 840.0 + col * 330.0;
        let cy = 400.0 + row * 310.0;
        let frac = 0.5_f32;
        let home_name = g.home.short.to_string();
        let away_name = g.away.short.to_string();
        rings.push(CircRingCard {
            index: i as i32,
            id: g.event_id,
            league: g.league,
            title: format!("{away_name} @ {home_name}").into(),
            score: format!("{} - {}", g.away.total, g.home.total).into(),
            status: g.status,
            home_abbr: g.home.initials,
            away_abbr: g.away.initials,
            home_color: hash_tint(&home_name),
            away_color: hash_tint(&away_name),
            fraction: frac,
            ring_color: live_color,
            pulse: false,
            arc_commands: dial::ring_fraction_path(140.0, 140.0, 130.0, frac).into(),
            cx: cx * u,
            cy: cy * u,
            focused: i == r_idx,
        });
    }
    cs.set_sports_empty_text(if rings.is_empty() {
        "No live games right now."
    } else {
        ""
    }
    .into());
    cs.set_live_rings(ModelRc::new(VecModel::from(rings)));
    cs.set_rows_heading("UPCOMING".into());
    cs.set_rows_right_heading(if tab == 0 { "FINAL" } else { "RESULTS" }.into());
    cs.set_hint("▲ ▼ turn dial · OK select".into());
}

fn sync_settings(laptop: &LaptopWindow, cs: &CircState, u: f32) {
    cs.set_has_right_dial(true);
    let (sec, row_idx) = RT.with_borrow(|rt| (rt.settings_section_idx, rt.settings_row_idx));
    let mut labels = Vec::new();
    for (i, (name, danger)) in SETTINGS_SECTIONS.iter().enumerate() {
        let d = dial::wrapped_delta(i, sec, SETTINGS_SECTIONS.len());
        let (size, op) = dial::right_label_style(d.abs());
        let (x, y) = dial::polar(
            dial::RIGHT_DIAL_CX,
            dial::RIGHT_DIAL_CY,
            dial::RIGHT_LABEL_R,
            180.0 - (d as f32) * 11.0,
        );
        labels.push(CircDialLabel {
            index: i as i32,
            label: (*name).into(),
            x: x * u,
            y: y * u,
            font_size: size * u,
            opacity: op,
            selected: d == 0,
            danger: *danger,
            ..Default::default()
        });
    }
    cs.set_right_labels(ModelRc::new(VecModel::from(labels)));
    cs.set_title(SETTINGS_SECTIONS[sec].0.into());

    let disp = laptop.global::<Display>();
    let rows = match sec {
        0 => vec![
            CircSimpleRow {
                index: 0,
                col1: "Dashboard UI".into(),
                value: "Circular ›".into(),
                kind: "nav".into(),
                focused: row_idx == 0,
                ..Default::default()
            },
            CircSimpleRow {
                index: 1,
                col1: "Accent".into(),
                value: disp.get_circular_accent(),
                kind: "pill".into(),
                focused: row_idx == 1,
                ..Default::default()
            },
            CircSimpleRow {
                index: 2,
                col1: "Time format".into(),
                value: if disp.get_h12() { "12-hour" } else { "24-hour" }.into(),
                kind: "pill".into(),
                focused: row_idx == 2,
                ..Default::default()
            },
            CircSimpleRow {
                index: 3,
                col1: "Startup animation".into(),
                value: "On".into(),
                kind: "switch".into(),
                focused: row_idx == 3,
                ..Default::default()
            },
        ],
        7 => vec![CircSimpleRow {
            index: 0,
            col1: "Quit tvdash".into(),
            value: "Ask first".into(),
            kind: "danger".into(),
            focused: true,
            ..Default::default()
        }],
        _ => vec![CircSimpleRow {
            index: 0,
            col1: SETTINGS_SECTIONS[sec].0.into(),
            value: "Configured".into(),
            kind: "info".into(),
            focused: row_idx == 0,
            ..Default::default()
        }],
    };
    cs.set_rows(ModelRc::new(VecModel::from(rows)));
    cs.set_hint("▲ ▼ turn section dial · ◀ dial · OK change".into());
}
