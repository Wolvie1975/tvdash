//! The dock's shelves: the tiles of each section.

use std::time::Instant;

use chrono::Utc;
use dock::Section;
use slint::{Color, ComponentHandle, Model, ModelRc, VecModel};

use crate::focus::Rect;
use crate::{
    words, AppsPage, Display, FloatDockItem, FloatShelfTile, FloatState, HomeState, InfoState, LaptopWindow, Library,
    Scoreboard, SleepState, Sports,
};
use super::{dock, here, sports, Action, On, RT, SCORES_AGE};

/// Ask for what a shelf shows, if it isn't there yet.
pub(super) fn load(laptop: &LaptopWindow, s: Section) {
    match s {
        // Loading collections switches the Library to Movies, so not under an open TV tab.
        Section::Collections => {
            let on_library = here(laptop).0 == Section::Library;
            if !(on_library && laptop.global::<Library>().get_media_tab() == "tv") {
                crate::bridge::ensure_collections_loaded(laptop);
            }
        }
        Section::Sports => {
            if RT.with_borrow(|rt| rt.scores_asked.is_some_and(|t| t.elapsed() < SCORES_AGE)) {
                return;
            }
            RT.with_borrow_mut(|rt| rt.scores_asked = Some(Instant::now()));
            // Today and every league: that's what the counts say.
            laptop.global::<Scoreboard>().invoke_load("".into(), "".into(), false);
            laptop.global::<Sports>().invoke_load("".into(), 0);
        }
        _ => {}
    }
}

fn tile(kind: &str, r: Rect, title: &str, meta: &str) -> FloatShelfTile {
    FloatShelfTile {
        kind: kind.into(),
        title: title.into(),
        meta: meta.into(),
        x: r.x,
        y: r.y,
        w: r.w,
        h: r.h,
        label_w: r.w,
        color: Color::from_rgb_u8(0x47, 0x4D, 0x59),
        ink: Color::from_rgb_u8(0xF2, 0xF4, 0xF7),
        ..Default::default()
    }
}

/// The tiles of one shelf, and the line shown when there are none.
/// `None` while the app state is busy: keep what's on screen.
pub(super) fn build(laptop: &LaptopWindow, s: Section, icons: usize) -> Option<(Vec<(FloatShelfTile, Action)>, &'static str)> {
    let out = match s {
        Section::Home => (Vec::new(), ""),
        Section::Apps => (app_tiles(laptop, icons), "No apps opened yet"),
        Section::Info => (info_tiles(laptop, icons), "No weather yet"),
        Section::Library => (library_tiles(laptop, icons)?, "Nothing to continue"),
        Section::Collections => {
            let all = laptop.global::<Library>().get_collections().row_count();
            let empty = if all == 0 { "Loading collections…" } else { "Every collection is watched" };
            (collection_tiles(laptop, icons), empty)
        }
        Section::Sports => (sports_tiles(laptop, icons), ""),
        Section::Settings => (settings_tiles(laptop, icons), ""),
    };
    Some(out)
}

fn library_tiles(laptop: &LaptopWindow, icons: usize) -> Option<Vec<(FloatShelfTile, Action)>> {
    let slots = dock::poster_rects(icons, true);
    let mut out: Vec<_> = crate::bridge::continue_posters(5)?
        .into_iter()
        .zip(&slots)
        .map(|(c, r)| {
            let t = FloatShelfTile {
                has_art: c.has_thumb,
                art: c.thumb,
                progress: c.progress,
                ..tile("poster", *r, &c.title, &c.meta)
            };
            (t, Action::Resume(c.key.to_string()))
        })
        .collect();
    let ja = laptop.global::<HomeState>().get_just_added();
    if ja.visible {
        let t = FloatShelfTile {
            has_art: ja.has_art,
            art: ja.art,
            tag: words::JUST_ADDED.into(),
            divider: true,
            ..tile("poster", slots[5], &ja.title, &ja.subtitle)
        };
        out.push((t, Action::JustAdded));
    }
    Some(out)
}

fn app_tiles(laptop: &LaptopWindow, icons: usize) -> Vec<(FloatShelfTile, Action)> {
    let apps = laptop.global::<AppsPage>().get_apps();
    let now = Utc::now().timestamp();
    let recent: Vec<_> = crate::bridge::recent_apps()
        .into_iter()
        .filter_map(|(id, at)| apps.iter().find(|a| a.id == id.as_str()).map(|a| (a, at)))
        .take(6)
        .collect();
    let rects = dock::app_rects(icons, recent.len());
    recent
        .into_iter()
        .zip(rects)
        .map(|((a, at), r)| {
            let t = FloatShelfTile {
                has_art: a.has_logo,
                art: a.logo,
                color: a.color,
                ink: a.text_color,
                label_w: 160.0,
                ..tile("app", r, &a.name, &crate::format::last_used(at, now))
            };
            (t, Action::App(a.id.to_string()))
        })
        .collect()
}

fn info_tiles(laptop: &LaptopWindow, icons: usize) -> Vec<(FloatShelfTile, Action)> {
    let info = laptop.global::<InfoState>();
    let tomorrow = info.get_days().iter().find(|d| !d.today);
    let leaf = matches!(info.get_leaf_state().as_str(), "charging" | "done");
    let mut weights = Vec::new();
    if info.get_hours().row_count() > 0 {
        weights.push(3.2);
    }
    if tomorrow.is_some() {
        weights.push(1.0);
    }
    if leaf {
        weights.push(1.2);
    }
    let mut rects = dock::card_rects(icons, &weights).into_iter();
    let mut out = Vec::new();
    if info.get_hours().row_count() > 0
        && let Some(r) = rects.next()
    {
        // The six hours themselves are drawn from InfoState.hours.
        out.push((tile("hours", r, "", ""), Action::Go(Section::Info)));
    }
    if let Some(d) = tomorrow
        && let Some(r) = rects.next()
    {
        let t = FloatShelfTile { big: d.hi, icon: d.glyph, ..tile("card", r, "Tomorrow", &format!("Low {}", d.lo)) };
        out.push((t, Action::Go(Section::Info)));
    }
    if leaf && let Some(r) = rects.next() {
        let pct = |f: f32| (f.clamp(0.0, 1.0) * 100.0).round() as i32;
        let meta = if info.get_leaf_state() == "done" {
            "Done".to_string()
        } else {
            format!("{}% by {}", pct(info.get_leaf_target()), info.get_leaf_stop_time())
        };
        let t = FloatShelfTile {
            big: format!("{}%", pct(info.get_leaf_now())).into(),
            icon: "battery".into(),
            color: Color::from_rgb_u8(0x7E, 0xE0, 0xB0),
            ink: Color::from_rgb_u8(0x10, 0x23, 0x1A),
            ..tile("card", r, "Leaf", &meta)
        };
        out.push((t, Action::Go(Section::Info)));
    }
    out
}

fn collection_tiles(laptop: &LaptopWindow, icons: usize) -> Vec<(FloatShelfTile, Action)> {
    laptop
        .global::<Library>()
        .get_collections()
        .iter()
        .filter(|c| c.progress < 0.999)
        .zip(dock::poster_rects(icons, false))
        .map(|(c, r)| {
            let t = FloatShelfTile {
                has_art: c.has_poster,
                art: c.poster,
                progress: c.progress,
                ..tile("poster", r, &c.title, &c.detail)
            };
            (t, Action::Collection(c.rating_key.to_string()))
        })
        .collect()
}

fn sports_tiles(laptop: &LaptopWindow, icons: usize) -> Vec<(FloatShelfTile, Action)> {
    let sb = laptop.global::<Scoreboard>();
    let sp = laptop.global::<Sports>();
    // "–" until the numbers are in, so 0 always means none.
    let count = |n: usize, known: bool| if known { n.to_string() } else { "–".into() };
    let scores = sb.get_choices().row_count() > 0 && !sb.get_loading();
    let games = sp.get_choices().row_count() > 0 && !sp.get_loading();
    let live = sb.get_live_cards().row_count();
    let days = format!("Next {} days", sports::DAYS);
    let cards = [
        (count(live, scores), words::LIVE_NOW, words::SCOREBOARD, "scoreboard", scores && live > 0),
        (count(sb.get_upcoming_cards().row_count(), scores), "Later today", words::SCOREBOARD, "scoreboard", false),
        (count(sp.get_total_count().max(0) as usize, games), &days, words::COMPETITIONS, "competitions", false),
    ];
    cards
        .into_iter()
        .zip(dock::card_rects(icons, &[1.0; 3]))
        .map(|((n, title, meta, tab, hot), r)| {
            let mut t = FloatShelfTile { big: n.into(), ..tile("card", r, title, meta) };
            if hot {
                t.color = Color::from_rgb_u8(0xA6, 0x3A, 0x3A); // FloatTheme.live-card
            }
            (t, Action::Sports(tab))
        })
        .collect()
}

fn settings_tiles(laptop: &LaptopWindow, icons: usize) -> Vec<(FloatShelfTile, Action)> {
    let sleep = laptop.global::<SleepState>().get_label();
    let ui = laptop.global::<Display>().get_dashboard_ui_label();
    let cards = [
        ("screensaver", words::SCREENSAVER, "Start now", 0xA85A1C, Action::Screensaver),
        ("moon", words::SLEEP_TIMER, sleep.as_str(), 0x6A4CC4, Action::SleepTimer),
        ("tv", "Dashboard UI", ui.as_str(), 0x3E6BD0, Action::DashboardUi),
        ("power", "Quit tvdash", "Asks first", 0xA63A3A, Action::Quit),
    ];
    cards
        .into_iter()
        .zip(dock::card_rects(icons, &[1.0; 4]))
        .map(|((icon, title, meta, rgb, action), r)| {
            let t = FloatShelfTile {
                icon: icon.into(),
                color: Color::from_argb_encoded(0xFF00_0000 | rgb),
                ..tile("card", r, title, meta)
            };
            (t, action)
        })
        .collect()
}

/// Hand the dock's state to Slint. A closed shelf keeps its last tiles while it fades out.
pub(super) fn publish(laptop: &LaptopWindow) {
    let fs = laptop.global::<FloatState>();
    let (cur, _) = here(laptop);
    let (open, icons, old) = RT.with_borrow(|rt| (rt.open, rt.icons.clone(), rt.tiles.clone()));

    if fs.get_items().row_count() != icons.len() {
        let items: Vec<FloatDockItem> = icons
            .iter()
            .map(|s| FloatDockItem { id: s.id().into(), label: s.label().into(), icon: s.icon().into() })
            .collect();
        fs.set_items(ModelRc::new(VecModel::from(items)));
    }
    if let Some(s) = open
        && let Some((tiles, empty)) = build(laptop, s, icons.len())
    {
        if tiles != old || fs.get_shelf_section() != s.id() {
            fs.set_shelf(ModelRc::new(VecModel::from(tiles.iter().map(|(t, _)| t.clone()).collect::<Vec<_>>())));
        }
        fs.set_shelf_empty(if tiles.is_empty() { empty } else { "" }.into());
        fs.set_shelf_title(s.label().into());
        fs.set_shelf_section(s.id().into());
        fs.set_shelf_hint(if tiles.is_empty() { "OK for all" } else { "▲ to pick · OK for all" }.into());
        RT.with_borrow_mut(|rt| {
            // Fewer tiles than before: stay on the last one, or drop back to the icon.
            if let Some(On::Tile(i)) = rt.on
                && i >= tiles.len()
            {
                rt.on = Some(tiles.len().checked_sub(1).map_or(On::Icon(s), On::Tile));
            }
            rt.tiles = tiles;
        });
    }

    let on = RT.with_borrow(|rt| rt.on);
    let id = match on {
        Some(On::Icon(s)) => format!("dock:{}", s.id()),
        Some(On::Tile(i)) => format!("shelf:{i}"),
        None => String::new(),
    };
    // The open section's icon stays big while focus is on its shelf.
    let lit = match on {
        Some(On::Icon(s)) => Some(s),
        Some(On::Tile(_)) => open,
        None => None,
    };
    fs.set_focus_id(id.into());
    fs.set_lit(lit.and_then(|s| icons.iter().position(|x| *x == s)).map_or(-1, |i| i as i32));
    fs.set_current(cur.id().into());
    fs.set_open(open.is_some());
}
