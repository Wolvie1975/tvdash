//! Home uses stable media ids so incoming posters and playback updates keep the selection.
use std::cell::RefCell;

use slint::{Model, ModelRc, VecModel};
use tvdash_core::{events::Command, models::{MediaItem, MediaKind, SourceKind}};

use super::*;
use crate::nav::{Target, page::{Landing, PageFocus}};
use crate::{BeamTitle, HomeState, InfoState, Library, bridge, clock, format};

#[derive(Default)]
struct Home {
    page: PageFocus<Tab>,
    items: Vec<MediaItem>,
    playing: bool,
}

thread_local! {
    static RT: RefCell<Home> = RefCell::default();
}

pub(super) fn leave() {
    RT.with_borrow_mut(|rt| rt.page.leave());
}

fn title(item: &MediaItem, art: Option<slint::Image>) -> BeamTitle {
    let episode = item.kind == MediaKind::Episode && item.subtitle.is_some();
    let mut parts = Vec::new();
    if episode {
        parts.push(item.title.clone());
        parts.extend(item.episode_label.clone());
    } else if let Some(year) = item.extra.year {
        parts.push(year.to_string());
    }
    if let Some(duration) = item.duration_ms.filter(|ms| *ms > 0) {
        let left = duration.saturating_sub(item.resume_ms.unwrap_or_default());
        parts.push(format!("{} left", format::length(left)));
        if let Some(delta) = chrono::TimeDelta::try_milliseconds(left as i64)
            && let Some(end) = clock::now_local().checked_add_signed(delta)
        {
            parts.push(format!("ends {}", format::hm(end, clock::format().0)));
        }
    }
    let page = match (item.source, item.kind) {
        (SourceKind::Plex, MediaKind::Movie) => "movie",
        (SourceKind::Plex, MediaKind::Episode | MediaKind::Series) => "show",
        _ => "",
    };
    BeamTitle {
        title: if episode { item.subtitle.as_deref().unwrap_or(&item.title) } else { &item.title }.into(),
        subtitle: parts.join(" · ").into(),
        resume: item.resume_ms.unwrap_or_default() > 0,
        page: page.into(),
        has_art: art.is_some(),
        art: art.unwrap_or_default(),
    }
}

fn targets(count: usize, details: bool, circles: bool) -> Vec<Target> {
    let mut out = Vec::new();
    let mut add = |id: String, x, y, w, h| out.push(Target { id, rect: Rect { x, y, w, h } });
    if count > 0 {
        add("play".into(), if details { 740.0 } else { 853.0 }, 414.0, 214.0, 90.0);
        if details {
            add("page".into(), 966.0, 414.0, 214.0, 90.0);
        }
        if circles {
            for i in 0..count {
                let (x, y) = crate::ring_geom::clock_polar(960.0, 1080.0, 362.0, -33.0 + 22.0 * i as f32);
                add(format!("item:{i}"), x - 56.0, y - 56.0, 112.0, 112.0);
            }
        }
    }
    for (i, angle, distance) in [(2, -44., 900.), (1, -58.6, 880.), (0, -73., 800.),
                                (4, 44., 900.), (5, 58.6, 880.), (6, 73., 800.)] {
        let (x, y) = crate::ring_geom::clock_polar(960., 1150., distance, angle);
        add(format!("ray:{i}"), x - 175., y - 39., 350., 78.);
    }
    out
}

fn index(id: &str, prefix: &str) -> Option<usize> {
    id.strip_prefix(prefix)?.parse().ok()
}

pub(super) fn sync(l: &LaptopWindow) {
    let state = l.global::<BeamState>();
    let from = tv_nav::focused_tile();
    let entered = RT.with_borrow_mut(|rt| rt.page.enter("home", Tab::Home, from));
    if entered {
        bridge::ensure_collections_loaded(l);
    }
    let mut selected = state.get_selected() as usize;
    if let Some(data) = bridge::home_titles(4) {
        let (items, titles): (Vec<_>, Vec<_>) = data.items.into_iter().map(|(item, art)| {
            let display = title(&item, art);
            (item, display)
        }).unzip();
        selected = RT.with_borrow_mut(|rt| {
            let previous = rt.items.get(selected);
            let next = previous.and_then(|old| items.iter().position(|i| i.id == old.id && i.source == old.source));
            rt.items = items;
            rt.playing = data.playing;
            if rt.page.fresh { 0 } else { next.unwrap_or_default() }
        });
        state.set_fallback(data.fallback);
        if !state.get_titles().iter().eq(titles.iter().cloned()) {
            state.set_titles(ModelRc::new(VecModel::from(titles)));
        }
    }
    let titles = state.get_titles();
    state.set_selected(selected as i32);
    // Only behind the page: the circles keep the small ones.
    let item = RT.with_borrow(|rt| rt.items.get(selected).cloned());
    if let Some(item) = &item {
        bridge::full_art::rest_on(l, item);
    }
    state.set_sharp(item.as_ref().and_then(bridge::full_art::sharp).unwrap_or_default());
    let details = titles.row_data(selected).is_some_and(|t| !t.page.is_empty());
    let list = targets(titles.row_count(), details, !state.get_fallback());
    let (pos, id) = RT.with_borrow_mut(|rt| {
        let want = rt.page.focus.focused_id().is_some_and(|id| id.starts_with("item:"))
            .then(|| format!("item:{selected}"));
        let pos = rt.page.land(Tab::Home, list, Landing {
            from, entered, start: "play", want: if entered { None } else { want.as_deref() },
            gone: [Some("play"), None],
        }, |_| false);
        (pos, rt.page.focus.focused_id().unwrap_or_default().to_owned())
    });
    tv_nav::set_focused_tile(l, pos);
    if tv_nav::dock_focused() {
        state.set_focus_id("".into());
    } else {
        state.set_section(index(&id, "ray:").unwrap_or(HOME) as i32);
        state.set_focus_id(id.into());
    }
    let info = l.global::<InfoState>();
    let forecast = info.get_hours().iter().find(|h| h.precip >= 50 && matches!(h.glyph.as_str(),
        "rain" | "drizzle" | "snow" | "sleet" | "storm"));
    state.set_forecast(forecast.map(|h| {
        let kind = if h.glyph == "snow" { "Snow" } else { "Rain" };
        format!("{kind} from {}", h.label).into()
    }).unwrap_or_else(|| info.get_today_range()));
}

pub(super) fn point(l: &LaptopWindow, id: &str, click: bool) {
    if l.global::<TvUi>().get_screen() != "home" {
        return;
    }
    if id == "lens" {
        Beam.open_menu(l);
        return;
    }
    if !click && !tv_nav::dock_focused() && l.global::<BeamState>().get_focus_id() == id {
        return;
    }
    let Some(pos) = RT.with_borrow_mut(|rt| {
        let pos = rt.page.focus.position(id)?;
        rt.page.used();
        rt.page.focus.focus_id(id);
        Some(pos)
    }) else { return };
    if let Some(i) = index(id, "item:") {
        l.global::<BeamState>().set_selected(i as i32);
    }
    tv_nav::hover_tile(l, pos);
    if !click { return; }
    if let Some(i) = index(id, "ray:") {
        open(l, i);
        return;
    }
    let state = l.global::<BeamState>();
    let i = state.get_selected() as usize;
    let (item, playing) = RT.with_borrow(|rt| (rt.items.get(i).cloned(), rt.playing));
    let Some(item) = item else { return };
    if id == "page" {
        let lib = l.global::<Library>();
        if item.kind == MediaKind::Movie {
            lib.invoke_open_movie(item.id.into());
        } else {
            lib.invoke_open_show(item.id.into());
        }
    } else if i == 0 && playing {
        l.global::<HomeState>().invoke_activate_hero();
    } else {
        bridge::send_command(Command::Play(item));
    }
}

pub(super) fn key(l: &LaptopWindow, text: &str) -> Option<bool> {
    let state = l.global::<BeamState>();
    let id = state.get_focus_id();
    let n = state.get_titles().row_count();
    let circles = n > 0 && !state.get_fallback();
    let selected = state.get_selected();
    let details = state.get_titles().row_data(selected as usize).is_some_and(|t| !t.page.is_empty());
    let item = index(&id, "item:");
    let ray = index(&id, "ray:");
    let next = if is_ok(text) {
        point(l, &id, true);
        return Some(true);
    } else if is_back(text) {
        if n > 0 { "play" } else { "ray:2" }.to_owned()
    } else {
        use Dir::*;
        match (ray, item, decode_dir(text)?) {
            (Some(i), _, Up) => format!("ray:{}", if i < HOME { (i + 1).min(2) } else { (i - 1).max(4) }),
            (Some(0 | 6), _, Down) => return Some(Beam.open_menu(l)),
            (Some(i), _, Down) => format!("ray:{}", if i < HOME { i - 1 } else { i + 1 }),
            (Some(i), _, d) if (i < HOME && d == Right) || (i > HOME && d == Left) => {
                if n == 0 { if i < HOME { "ray:4" } else { "ray:2" } }
                else if i > HOME && details { "page" } else { "play" }.to_owned()
            }
            (Some(_), _, _) => return Some(true),
            (_, Some(0), Left) => "ray:2".into(),
            (_, Some(i), Left) => format!("item:{}", i - 1),
            (_, Some(i), Right) if i + 1 < n => format!("item:{}", i + 1),
            (_, Some(_), Right) => "ray:4".into(),
            (_, Some(_), Up) => "play".into(),
            (_, None, Down) if circles => format!("item:{selected}"),
            (_, _, Down) => return Some(Beam.open_menu(l)),
            (_, None, Left) if id == "page" => "play".into(),
            (_, None, Left) => "ray:2".into(),
            (_, None, Right) if id == "play" && details => "page".into(),
            (_, None, Right) => "ray:4".into(),
            (_, None, Up) => return Some(true),
        }
    };
    point(l, &next, false);
    Some(true)
}
