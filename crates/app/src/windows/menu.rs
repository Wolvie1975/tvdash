//! The nav (docs/windows/windows-build-spec.md §4.1, §4.2): which section has focus in it, apart from
//! the one that's open, and the preview that drops down under it.

use std::cell::RefCell;
use std::time::Duration;

use slint::{ComponentHandle, Model, Timer, TimerMode};
use tvdash_core::config::DashboardUi;

use super::{sports, zoom};
use crate::bridge::float_collections::sort_key;
use crate::focus::Dir;
use crate::model::update;
use crate::shell_tv::Tab;
use crate::tv_nav::{self, decode_dir, is_back, is_ok};
use crate::{
    AppTile, AppsPage, ClockFace, CollectionCardData, Display, InfoState, LaptopWindow, Library, SleepState, UpNextCard,
    WindowsFactItem, WindowsGameItem, WindowsState, bridge, words,
};

/// Rest on a section before its preview opens.
const OPEN_AFTER: Duration = Duration::from_millis(150);
/// What fits in it.
const CARDS: usize = 5;
const GAMES: usize = 4;

/// Instead of a section's tab.
pub(super) const ALL: i32 = -1;
const NOTHING: i32 = -2;

struct State {
    focus: i32,
    open: bool,
    timer: Timer,
}

thread_local! {
    static S: RefCell<State> = RefCell::new(State { focus: NOTHING, open: false, timer: Timer::default() });
}

fn focus() -> i32 {
    S.with_borrow(|s| s.focus)
}

pub(super) fn preview_open() -> bool {
    S.with_borrow(|s| s.open)
}

/// Everything in it, from left to right.
fn items(laptop: &LaptopWindow) -> Vec<i32> {
    std::iter::once(ALL).chain(zoom::tabs(laptop).into_iter().map(|t| t as i32)).collect()
}

/// After every change: focus came to the nav, on the open section, or it left.
pub(super) fn sync(laptop: &LaptopWindow) {
    let to = if !tv_nav::dock_focused() {
        NOTHING
    } else if items(laptop).contains(&focus()) {
        focus()
    } else {
        zoom::section(laptop) as i32
    };
    set(laptop, to);
}

fn set(laptop: &LaptopWindow, to: i32) {
    if focus() == to {
        // It may have loaded.
        if preview_open() {
            fill(laptop, to);
        }
        return;
    }
    close(laptop);
    laptop.global::<WindowsState>().set_nav_focus(to);
    let weak = laptop.as_weak();
    S.with_borrow_mut(|s| {
        s.focus = to;
        if to >= 0 {
            s.timer.start(TimerMode::SingleShot, OPEN_AFTER, move || {
                if let Some(l) = weak.upgrade() {
                    open(&l);
                }
            });
        }
    });
}

fn open(laptop: &LaptopWindow) {
    let here = laptop.global::<Display>().get_dashboard_ui() == DashboardUi::Windows.as_str();
    if !here || !tv_nav::dock_focused() || focus() < 0 {
        return;
    }
    if focus() == Tab::Collections as i32 {
        bridge::ensure_collections_loaded(laptop);
    }
    fill(laptop, focus());
    S.with_borrow_mut(|s| s.open = true);
    laptop.global::<WindowsState>().set_preview_open(true);
}

/// Close the preview. False: it wasn't open.
fn close(laptop: &LaptopWindow) -> bool {
    let was = S.with_borrow_mut(|s| {
        s.timer.stop();
        std::mem::replace(&mut s.open, false)
    });
    laptop.global::<WindowsState>().set_preview_open(false);
    was
}

/// A key while the nav has focus. `None`: as if the page had it.
pub(super) fn key(laptop: &LaptopWindow, text: &str) -> Option<bool> {
    if is_back(text) {
        return close(laptop).then_some(true);
    }
    if is_ok(text) {
        choose(laptop, focus());
        return Some(true);
    }
    let dir = decode_dir(text)?;
    let items = items(laptop);
    let at = items.iter().position(|i| *i == focus()).unwrap_or(0);
    let to = match dir {
        Dir::Left => at.checked_sub(1),
        Dir::Right => Some(at + 1),
        Dir::Down => {
            tv_nav::leave_dock(laptop);
            return Some(true);
        }
        Dir::Up => None,
    };
    if let Some(to) = to.and_then(|i| items.get(i)) {
        set(laptop, *to);
    }
    Some(true)
}

/// The pointer is on one.
pub(super) fn point_at(laptop: &LaptopWindow, item: i32) {
    if (tv_nav::dock_focused() && focus() == item) || !items(laptop).contains(&item) {
        return;
    }
    tv_nav::focus_dock(laptop);
    set(laptop, item);
    tv_nav::sync(laptop);
}

/// OK or a click.
pub(super) fn choose(laptop: &LaptopWindow, item: i32) {
    if item == ALL {
        if zoom::is_open() {
            tv_nav::leave_dock(laptop);
        } else {
            zoom::out(laptop);
        }
        return;
    }
    let Some(tab) = usize::try_from(item).ok().and_then(Tab::from_index).filter(|t| zoom::tabs(laptop).contains(t)) else { return };
    if zoom::is_open() {
        zoom::into(laptop, tab);
    } else if zoom::section(laptop) == tab && tv_nav::page_below().is_empty() {
        // It's open already.
        tv_nav::leave_dock(laptop);
    } else {
        zoom::fade(laptop);
        tv_nav::switch_tab(laptop, tab);
    }
}

// ---- What the previews show ----

#[derive(Default)]
struct Preview {
    title: &'static str,
    empty: &'static str,
    cards: Vec<UpNextCard>,
    apps: Vec<AppTile>,
    facts: Vec<WindowsFactItem>,
    games: Vec<WindowsGameItem>,
}

/// The apps last used, the last one first.
pub(super) fn last_apps(laptop: &LaptopWindow, limit: usize) -> Vec<AppTile> {
    let apps: Vec<AppTile> = laptop.global::<AppsPage>().get_apps().iter().collect();
    let recent = bridge::try_recent_apps().unwrap_or_default();
    recent.iter().filter_map(|(id, _)| apps.iter().find(|a| a.id == id.as_str())).take(limit).cloned().collect()
}

/// Collections that were started and aren't finished, from A to Z.
pub(super) fn started_collections(laptop: &LaptopWindow) -> Vec<CollectionCardData> {
    let all = laptop.global::<Library>().get_collections();
    let mut out: Vec<_> = all.iter().filter(|c| c.progress > 0.0 && c.progress < 0.999).collect();
    out.sort_by_cached_key(|c| sort_key(&c.title));
    out
}

fn collection_card(c: CollectionCardData) -> UpNextCard {
    let n = c.child_count.max(0);
    UpNextCard {
        key: c.rating_key,
        title: c.title,
        meta: format!("{} of {n}", (c.progress * n as f32).round()).into(),
        has_thumb: c.has_poster,
        thumb: c.poster,
        progress: c.progress,
        up_next: false,
    }
}

fn fact(label: impl Into<slint::SharedString>, value: impl Into<slint::SharedString>, line: impl Into<slint::SharedString>) -> WindowsFactItem {
    WindowsFactItem { label: label.into(), value: value.into(), line: line.into() }
}

/// Some hours of the night, tomorrow, and Leaf.
fn information(laptop: &LaptopWindow) -> Vec<WindowsFactItem> {
    let (ws, info) = (laptop.global::<WindowsState>(), laptop.global::<InfoState>());
    let hours = ws.get_inf_hours();
    let hours = [1, 3, 5].into_iter().filter_map(|i| hours.row_data(i)).filter(|h| !h.temp.is_empty());
    let mut out: Vec<_> = hours.map(|h| fact(h.label, h.temp, h.rain)).collect();
    out.extend(ws.get_inf_days().row_data(0).map(|d| fact("Tomorrow", format!("{} {}", d.hi, d.lo), d.line)));
    let state = info.get_leaf_state();
    if state != "off" && state != "offline" && info.get_leaf_now() > 0.005 {
        let line = if state == "charging" { "Charging" } else { "" };
        out.push(fact("Leaf", format!("{}%", (info.get_leaf_now() * 100.0).round()), line));
    }
    out
}

fn preview(laptop: &LaptopWindow, tab: Tab) -> Option<Preview> {
    Some(match tab {
        Tab::Home => {
            let [cards, _] = bridge::home_panel(CARDS, 0)?;
            Preview { title: words::CONTINUE_WATCHING, empty: words::NOTHING_QUEUED, cards, ..Default::default() }
        }
        Tab::Apps => Preview { title: "Last used", empty: "No apps used yet", apps: last_apps(laptop, CARDS), ..Default::default() },
        Tab::Information => {
            Preview { title: words::TONIGHT, empty: words::WEATHER_UNAVAILABLE, facts: information(laptop), ..Default::default() }
        }
        Tab::Library => {
            Preview { title: words::RECENTLY_ADDED, empty: "Nothing new", cards: bridge::new_cards(CARDS)?, ..Default::default() }
        }
        Tab::Collections => {
            let loaded = laptop.global::<Library>().get_collections().row_count() > 0;
            let cards = started_collections(laptop).into_iter().take(CARDS).map(collection_card).collect();
            let empty = if loaded { "No collection started" } else { words::LOADING };
            Preview { title: "In progress", empty, cards, ..Default::default() }
        }
        Tab::Sports => Preview { title: "Live and next", empty: "No games left", games: sports::next_up(GAMES)?, ..Default::default() },
        Tab::Settings => {
            let disp = laptop.global::<Display>();
            // "Windows · Top nav …"
            let ui = disp.get_dashboard_ui_label();
            let ui = ui.split(" · ").next().unwrap_or_default();
            let facts = vec![
                fact(words::SCREENSAVER, laptop.global::<ClockFace>().get_face_label(), ""),
                fact(words::SLEEP_TIMER, laptop.global::<SleepState>().get_label(), ""),
                fact("Time format", if disp.get_h12() { "12-hour" } else { "24-hour" }, ""),
                fact("Dashboard UI", ui, ""),
            ];
            Preview { title: words::SETTINGS, facts, ..Default::default() }
        }
    })
}

/// Keeps what's there while the app state is busy.
fn fill(laptop: &LaptopWindow, item: i32) {
    let tab = usize::try_from(item).ok().and_then(Tab::from_index);
    let Some(p) = tab.and_then(|t| preview(laptop, t)) else { return };
    let ws = laptop.global::<WindowsState>();
    ws.set_preview_title(p.title.into());
    ws.set_preview_empty(p.empty.into());
    update(ws.get_preview_cards(), p.cards, |m| ws.set_preview_cards(m));
    update(ws.get_preview_apps(), p.apps, |m| ws.set_preview_apps(m));
    update(ws.get_preview_facts(), p.facts, |m| ws.set_preview_facts(m));
    update(ws.get_preview_games(), p.games, |m| ws.set_preview_games(m));
}
