//! River dashboard UI backend: horizontal timeline layout engine,
//! state population, Central Time formatting, and navigation helpers.
//! See `docs/river/river-build-spec.md`.

#![allow(dead_code)] // Populated progressively across Tasks 5–9.

pub mod layout;
pub mod pages;

use std::cell::RefCell;

use chrono::{DateTime, NaiveDateTime, Timelike, Utc};
use chrono_tz::America::Chicago;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{Dash, LaptopWindow, RiverKind, RiverNode, RiverScaleTick, RiverSide, RiverState, RiverTheme, TvUi};

/// River uses Central Time (`America/Chicago`) everywhere (spec §0).
pub fn now_central() -> NaiveDateTime {
    Utc::now().with_timezone(&Chicago).naive_local()
}

/// Convert a UTC timestamp to Central Time.
pub fn utc_to_central(dt: DateTime<Utc>) -> NaiveDateTime {
    dt.with_timezone(&Chicago).naive_local()
}

/// Format `(time_hm, ampm)` in Central Time (e.g. `("6:09", "PM")`).
pub fn central_clock_parts() -> (String, String) {
    let now = now_central();
    let h = now.hour();
    let m = now.minute();
    let h12 = match h % 12 {
        0 => 12,
        x => x,
    };
    let ampm = if h >= 12 { "PM" } else { "AM" }.to_string();
    (format!("{h12}:{m:02}"), ampm)
}

#[derive(Default)]
struct RiverRuntime {
    screen: String,
    focus: usize,
    offset: f32,
    node_xs: Vec<f32>,
    scrub_start_offset: Option<f32>,
    scrub_dx: f32,
    accent: String,
    sports_league: String,
    collections_sort: String,
}

thread_local! {
    static RT: RefCell<RiverRuntime> = RefCell::new(RiverRuntime::default());
}

/// Set River's active accent (`"amber"` | `"teal"` | `"violet"` | `"rose"`).
pub fn set_accent(laptop: &LaptopWindow, accent: &str) {
    let a = match accent {
        "teal" | "violet" | "rose" => accent,
        _ => "amber",
    };
    RT.with_borrow_mut(|rt| rt.accent = a.to_string());
    laptop.global::<RiverTheme>().set_accent_name(a.into());
    laptop.global::<RiverState>().set_river_accent(a.into());
}

/// Wire `RiverState` pointer / wheel / drag / scale-label callbacks (called once in `callbacks::wire`).
pub fn wire(laptop: &LaptopWindow) {
    let rs = laptop.global::<RiverState>();

    let w = laptop.as_weak();
    rs.on_node_clicked(move |idx| {
        if let Some(l) = w.upgrade()
            && idx >= 0
        {
            focus_index(&l, idx as usize);
        }
    });

    let w = laptop.as_weak();
    rs.on_node_hovered(move |idx| {
        if let Some(l) = w.upgrade() {
            l.global::<RiverState>().set_hovered(idx);
        }
    });

    let w = laptop.as_weak();
    rs.on_scale_clicked(move |idx| {
        if let Some(l) = w.upgrade()
            && idx >= 0
        {
            focus_index(&l, idx as usize);
        }
    });

    let w = laptop.as_weak();
    rs.on_wheel_step(move |delta| {
        if let Some(l) = w.upgrade() {
            step_focus(&l, delta);
        }
    });

    let w = laptop.as_weak();
    rs.on_scrub(move |dx| {
        if let Some(l) = w.upgrade() {
            let next = RT.with_borrow_mut(|rt| {
                let start = *rt.scrub_start_offset.get_or_insert(rt.offset);
                rt.scrub_dx = dx;
                start - dx
            });
            l.global::<RiverState>().set_target_offset(next);
        }
    });

    let w = laptop.as_weak();
    rs.on_scrub_end(move || {
        if let Some(l) = w.upgrade() {
            let snap = RT.with_borrow_mut(|rt| {
                let cur = rt.scrub_start_offset.take().unwrap_or(rt.offset) - rt.scrub_dx;
                rt.scrub_dx = 0.0;
                let line_x = cur + layout::NOW_X;
                layout::nearest_index(&rt.node_xs, line_x)
            });
            if let Some(idx) = snap {
                focus_index(&l, idx);
            }
        }
    });

    let w = laptop.as_weak();
    rs.on_footer_pill_clicked(move |id| {
        if let Some(l) = w.upgrade() {
            let screen = l.global::<TvUi>().get_screen().to_string();
            let id_s = id.to_string();
            if screen == "sports" {
                RT.with_borrow_mut(|rt| {
                    rt.sports_league = id_s;
                    rt.focus = 0;
                });
                rebuild_screen(&l, &screen);
            } else if screen == "library" {
                let lib = l.global::<crate::Library>();
                if let Some(idx_str) = id_s.strip_prefix("az:")
                    && let Ok(i) = idx_str.parse::<i32>()
                {
                    l.global::<crate::Browse>().invoke_set_letter(i);
                } else {
                    match id_s.as_str() {
                        "lib:movies" => {
                            lib.invoke_set_browse_all(false);
                            lib.invoke_set_media_tab("movies".into());
                        }
                        "lib:tv" => {
                            lib.invoke_set_browse_all(false);
                            lib.invoke_set_media_tab("tv".into());
                        }
                        "lib:browse" => {
                            lib.invoke_set_browse_all(true);
                        }
                        _ => {}
                    }
                }
                RT.with_borrow_mut(|rt| rt.focus = 0);
                rebuild_screen(&l, &screen);
            } else if screen == "collections" {
                let mode = id_s.strip_prefix("csort:").unwrap_or("az").to_string();
                RT.with_borrow_mut(|rt| {
                    rt.collections_sort = mode;
                    rt.focus = 0;
                });
                rebuild_screen(&l, &screen);
            }
        }
    });

    let w = laptop.as_weak();
    rs.on_footer_action_clicked(move || {
        if let Some(l) = w.upgrade() {
            let screen = l.global::<TvUi>().get_screen().to_string();
            if screen == "apps" {
                pages::open_add_site(&l);
            }
        }
    });

    let w = laptop.as_weak();
    rs.on_hero_primary_clicked(move || {
        if let Some(l) = w.upgrade() {
            let screen = l.global::<TvUi>().get_screen().to_string();
            let focus = RT.with_borrow(|rt| rt.focus);
            match screen.as_str() {
                "home" => {
                    use slint::Model;
                    let home = l.global::<crate::HomeState>();
                    if let Some(item) = home.get_up_next().row_data(focus) {
                        home.invoke_activate_up_next(item.key);
                    }
                }
                "apps" => {
                    use slint::Model;
                    let ap = l.global::<crate::AppsPage>();
                    let last_id = ap.get_last_app_id().to_string();
                    let mut apps: Vec<_> = (0..ap.get_apps().row_count()).filter_map(|i| ap.get_apps().row_data(i)).collect();
                    apps.sort_by_key(|a| if !last_id.is_empty() && a.id.as_str() == last_id { 0 } else { 1 });
                    if let Some(a) = apps.get(focus) {
                        l.global::<crate::HomeState>().invoke_launch_app(a.id.clone());
                    }
                }
                "settings" => match focus {
                    0 => l.global::<crate::Display>().invoke_open_dashboard_picker(),
                    1 => crate::tv_nav::open_clock_face_picker(&l),
                    9 => l.global::<Dash>().invoke_quit(),
                    _ => {}
                },
                _ => {}
            }
        }
    });

    let w = laptop.as_weak();
    rs.on_hero_secondary_clicked(move || {
        if let Some(l) = w.upgrade() {
            let screen = l.global::<TvUi>().get_screen().to_string();
            let focus = RT.with_borrow(|rt| rt.focus);
            if screen == "settings" {
                match focus {
                    0 => {
                        let next = match l.global::<RiverTheme>().get_accent_name().as_str() {
                            "amber" => "teal",
                            "teal" => "violet",
                            "violet" => "rose",
                            _ => "amber",
                        };
                        set_accent(&l, next);
                        rebuild_screen(&l, "settings");
                    }
                    1 => l.global::<crate::ClockFace>().invoke_preview(),
                    _ => {}
                }
            }
        }
    });
}

/// Move focus left (`delta < 0`) or right (`delta > 0`) along the active line.
pub fn step_focus(laptop: &LaptopWindow, delta: i32) {
    let next = RT.with_borrow(|rt| {
        if rt.node_xs.is_empty() {
            return None;
        }
        let max = (rt.node_xs.len() - 1) as i32;
        Some((rt.focus as i32 + delta.signum()).clamp(0, max) as usize)
    });
    if let Some(idx) = next {
        focus_index(laptop, idx);
    }
}

/// Focus node `idx` and slide it to the Now point (list pages) or keep it on-screen (detail pages).
pub fn focus_index(laptop: &LaptopWindow, idx: usize) {
    let screen = laptop.global::<TvUi>().get_screen().to_string();
    let is_detail = matches!(screen.as_str(), "movie" | "show" | "collection");
    let offset = RT.with_borrow_mut(|rt| {
        if idx >= rt.node_xs.len() {
            return rt.offset;
        }
        rt.focus = idx;
        let x = rt.node_xs[idx];
        rt.offset = if is_detail {
            layout::detail_scroll_offset(x, rt.offset, layout::VIEW_W, 140.0)
        } else {
            layout::offset_for_focus(x, layout::NOW_X)
        };
        rt.offset
    });
    let rs = laptop.global::<RiverState>();
    rs.set_focus(idx as i32);
    rs.set_target_offset(offset);
    rs.set_lit_to(if is_detail { rs.get_lit_to() } else { layout::NOW_X + offset });
    if matches!(
        screen.as_str(),
        "home" | "info" | "apps" | "sports" | "library" | "collections" | "settings"
    ) {
        rebuild_screen(laptop, &screen);
    }
}

/// Sync River's header note (Central Time) and active page line from `tv_nav::sync`.
pub fn sync(laptop: &LaptopWindow) {
    let screen = laptop.global::<TvUi>().get_screen().to_string();
    let dash = laptop.global::<Dash>();
    let (time_hm, ampm) = central_clock_parts();
    let wx = if dash.get_weather_on() {
        format!("{} {}", dash.get_weather_temp(), dash.get_weather_condition().to_lowercase())
    } else {
        now_central().format("%a, %b %-d").to_string()
    };
    let rs = laptop.global::<RiverState>();
    rs.set_section_note(format!("{ampm}  ·  {wx}  ·  {time_hm} CT").into());

    let screen_changed = RT.with_borrow_mut(|rt| {
        if rt.screen != screen {
            rt.screen = screen.clone();
            rt.focus = 0;
            true
        } else {
            false
        }
    });
    if screen_changed
        || matches!(
            screen.as_str(),
            "home" | "info" | "apps" | "sports" | "library" | "movie" | "show" | "collections" | "collection" | "settings"
        )
    {
        rebuild_screen(laptop, &screen);
    }
}

fn rebuild_screen(laptop: &LaptopWindow, screen: &str) {
    let (focus, sports_league, col_sort) =
        RT.with_borrow(|rt| (rt.focus, rt.sports_league.clone(), rt.collections_sort.clone()));
    let node_xs = match screen {
        "home" => pages::build_home(laptop, focus),
        "info" => pages::build_info(laptop, focus),
        "apps" => pages::build_apps(laptop, focus),
        "sports" => pages::build_sports(laptop, focus, &sports_league),
        "library" => pages::build_library(laptop, focus),
        "movie" => pages::build_movie(laptop, focus),
        "show" => pages::build_show(laptop, focus),
        "collections" => pages::build_collections(laptop, focus, &col_sort),
        "collection" => pages::build_collection(laptop, focus),
        "settings" => pages::build_settings(laptop, focus),
        _ => return populate_screen_placeholder(laptop, screen),
    };
    RT.with_borrow_mut(|rt| {
        rt.focus = if node_xs.is_empty() { 0 } else { focus.min(node_xs.len() - 1) };
        rt.offset = node_xs.get(rt.focus).map(|&x| layout::offset_for_focus(x, layout::NOW_X)).unwrap_or(0.0);
        rt.node_xs = node_xs;
    });
}

/// Minimal placeholder line for each screen until Tasks 5–9 wire the real data models.
fn populate_screen_placeholder(laptop: &LaptopWindow, screen: &str) {
    let accent = laptop.global::<RiverTheme>().get_accent();
    let items = match screen {
        "home" => vec![
            ("NOW", "Tonight", "Up next"),
            ("9 PM", "New episode", "Coming soon"),
            ("11 PM", "Clear skies", "Weather"),
            ("SAT", "Leaf ready", "Charge"),
        ],
        "apps" => vec![
            ("LAST OPENED", "Recent app", "Opens in browser"),
            ("TODAY", "Streaming", "Site"),
            ("EARLIER", "More apps", "Site"),
        ],
        "info" => vec![
            ("NOW", "Current", "Central Time"),
            ("+24H", "Tomorrow", "Forecast"),
            ("+48H", "Day 2", "Forecast"),
            ("+72H", "Day 3", "Forecast"),
        ],
        "sports" => vec![
            ("FINAL", "Earlier", "Score"),
            ("LIVE", "Now", "Game"),
            ("TONIGHT", "Upcoming", "Game"),
        ],
        _ => vec![("NOW", screen, "River timeline")],
    };

    let inputs: Vec<layout::LayoutInput> = items
        .iter()
        .enumerate()
        .map(|(i, (k, t, s))| layout::LayoutInput {
            x: layout::NOW_X + i as f32 * 310.0,
            kicker_len: k.len(),
            title_len: t.len(),
            sub_len: s.len(),
            has_poster: false,
            force_side: None,
        })
    .collect();
    let placed = layout::place_nodes(&inputs);
    let node_xs: Vec<f32> = placed.iter().map(|p| p.x).collect();
    let nodes: Vec<RiverNode> = items
        .iter()
        .zip(placed.iter())
        .enumerate()
        .map(|(i, ((k, t, s), p))| RiverNode {
            id: format!("{screen}-{i}").into(),
            kind: RiverKind::Dot,
            index: i as i32,
            x: p.x,
            y: 0.0,
            side: match p.side {
                layout::Side::Above => RiverSide::Above,
                layout::Side::Below => RiverSide::Below,
                layout::Side::None => RiverSide::None,
            },
            kicker: (*k).into(),
            title: (*t).into(),
            sub: (*s).into(),
            accent_color: accent,
            poster: slint::Image::default(),
            has_poster: false,
            dim: false,
            ring: false,
            live: false,
            lit: i == 0,
            label: "".into(),
        })
        .collect();

    let ticks: Vec<RiverScaleTick> = items
        .iter()
        .zip(placed.iter())
        .enumerate()
        .map(|(i, ((k, _, _), p))| RiverScaleTick {
            x: p.x,
            label: (*k).into(),
            active: i == 0,
            jump_index: i as i32,
        })
        .collect();

    let rs = laptop.global::<RiverState>();
    rs.set_line_y(640.0);
    rs.set_curve_commands("".into());
    rs.set_now_color(accent);
    rs.set_show_now_dot(true);
    rs.set_lit_to(layout::NOW_X);
    rs.set_focus(0);
    rs.set_target_offset(0.0);
    rs.set_has_left_more(false);
    rs.set_has_right_more(nodes.len() > 3);
    rs.set_nodes(ModelRc::new(VecModel::from(nodes)));
    rs.set_scale_ticks(ModelRc::new(VecModel::from(ticks)));

    RT.with_borrow_mut(|rt| {
        rt.focus = 0;
        rt.offset = 0.0;
        rt.node_xs = node_xs;
    });
}
