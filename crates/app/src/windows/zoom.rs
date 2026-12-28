//! All sections (docs/windows/windows-build-spec.md §4.3, §4.5): the open page shrinks into a window
//! between the other sections, and the one that's picked grows to be the page. It isn't a page of
//! `tv_nav`: Home is, under it, so Back leads there. `ui/windows/windows.slint` does the moving.

use std::cell::RefCell;
use std::time::Duration;

use slint::{ComponentHandle, Model, Timer, TimerMode};

use super::pages::target;
use super::{INFO, intro_frame, menu, pages, saved, sports};
use crate::model::update;
use crate::nav::Target;
use crate::shell_tv::Tab;
use crate::{Dash, InfoState, LaptopWindow, Scoreboard, SportsSettings, TvUi, WindowsState, WindowsWindowItem, bridge, tv_nav};

/// As long as `windows.slint` takes.
const GROW: Duration = Duration::from_millis(600);
/// For the first frame of the page, under the picture. When that takes longer, what follows waits for it.
const BUILD: Duration = Duration::from_millis(34);
/// What's behind the page is mostly there by then, and the picture can go.
const SETTLE: Duration = Duration::from_millis(120);
/// Titles that came this recently are new.
const NEW_DAYS: i64 = 7;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Phase {
    /// A page is on screen, and nothing moves.
    #[default]
    Rest,
    Out,
    In,
}

#[derive(Default)]
struct State {
    phase: Phase,
    /// The section it came from.
    from: Option<Tab>,
    timer: Timer,
}

thread_local! {
    static S: RefCell<State> = RefCell::default();
}

/// Zoomed out, or on the way there.
pub(super) fn is_open() -> bool {
    S.with_borrow(|s| s.phase == Phase::Out)
}

/// The page is on screen, without the pictures.
pub(super) fn at_rest() -> bool {
    S.with_borrow(|s| s.phase == Phase::Rest)
}

/// The sections, in the order of the nav.
pub(super) fn tabs(laptop: &LaptopWindow) -> Vec<Tab> {
    let sports = laptop.global::<SportsSettings>().get_tab_visible();
    INFO.tabs.iter().copied().filter(|t| sports || *t != Tab::Sports).collect()
}

/// The section that's open, or that the open page belongs to.
pub(super) fn section(laptop: &LaptopWindow) -> Tab {
    usize::try_from(laptop.global::<TvUi>().get_active_tab()).ok().and_then(Tab::from_index).unwrap_or(Tab::Home)
}

fn number(laptop: &LaptopWindow, tab: Tab) -> i32 {
    tabs(laptop).iter().position(|t| *t == tab).unwrap_or(0) as i32
}

fn id(tab: Tab) -> String {
    let name = match tab {
        Tab::Home => "home",
        Tab::Apps => "apps",
        Tab::Information => "info",
        Tab::Library => "library",
        Tab::Collections => "collections",
        Tab::Sports => "sports",
        Tab::Settings => "settings",
    };
    format!("win:{name}")
}

/// On the way into a section, whose page can't be seen yet.
pub(super) fn arriving() -> bool {
    S.with_borrow(|s| s.phase == Phase::In)
}

/// The page fades in, with what's behind it.
pub(super) fn fade(laptop: &LaptopWindow) {
    fade_from(laptop, "");
}

/// `screen`: from what's behind that one. "": from dark.
fn fade_from(laptop: &LaptopWindow, screen: &str) {
    let ws = laptop.global::<WindowsState>();
    ws.set_veil_from(screen.into());
    ws.set_veil(ws.get_veil().wrapping_add(1));
}

/// All sections returns to the original section even if focus moved in the overview.
pub(super) fn toggle(laptop: &LaptopWindow) {
    if is_open() {
        let from = S.with_borrow(|s| s.from);
        into(laptop, from.filter(|tab| tabs(laptop).contains(tab)).unwrap_or(Tab::Home));
    } else {
        out(laptop);
    }
}

/// Shrink the open page into its window.
pub(super) fn out(laptop: &LaptopWindow) {
    if is_open() {
        return;
    }
    let from = section(laptop);
    // On the way in Home's picture is behind it already. Asked before the switch, which ends that.
    let hidden = laptop.global::<WindowsState>().get_page_hidden();
    let screen = laptop.global::<TvUi>().get_screen();
    tv_nav::switch_tab(laptop, Tab::Home);
    S.with_borrow_mut(|s| {
        s.timer.stop();
        (s.phase, s.from) = (Phase::Out, Some(from));
    });
    fill(laptop);
    let ws = laptop.global::<WindowsState>();
    ws.set_zoomed(number(laptop, from));
    ws.set_covered(true);
    ws.set_page_hidden(true);
    ws.set_overview(true);
    if !hidden && !matches!(screen.as_str(), "" | "home" | "settings") {
        fade_from(laptop, &screen);
    }
    tv_nav::set_focused_tile(laptop, 0);
    tv_nav::sync(laptop);
}

/// Grow the window of `tab` to be the page.
pub(super) fn into(laptop: &LaptopWindow, tab: Tab) {
    if !is_open() {
        return;
    }
    // At rest while it switches, or `close` would think that somebody else did.
    S.with_borrow_mut(|s| s.phase = Phase::Rest);
    tv_nav::switch_tab(laptop, tab);
    let ws = laptop.global::<WindowsState>();
    ws.set_zoomed(number(laptop, tab));
    ws.set_overview(false);
    let weak = laptop.as_weak();
    S.with_borrow_mut(|s| {
        s.phase = Phase::In;
        s.timer.start(TimerMode::SingleShot, GROW, move || {
            if let Some(l) = weak.upgrade() {
                land(&l, tab);
            }
        });
    });
}

/// The picture is where the page will be: build that under it.
fn land(laptop: &LaptopWindow, tab: Tab) {
    laptop.global::<WindowsState>().set_page_hidden(false);
    // These two have Home's picture behind them, as it was while zoomed out.
    let same = matches!(tab, Tab::Home | Tab::Settings);
    if !same {
        fade_from(laptop, "home");
    }
    let weak = laptop.as_weak();
    S.with_borrow_mut(|s| {
        s.timer.start(TimerMode::SingleShot, BUILD, move || {
            let Some(l) = weak.upgrade() else { return };
            if same {
                return arrive(&l);
            }
            let weak = weak.clone();
            S.with_borrow_mut(|s| {
                s.timer.start(TimerMode::SingleShot, SETTLE, move || {
                    if let Some(l) = weak.upgrade() {
                        arrive(&l);
                    }
                });
            });
        });
    });
}

/// The page is there: the picture over it fades out.
fn arrive(laptop: &LaptopWindow) {
    S.with_borrow_mut(|s| s.phase = Phase::Rest);
    laptop.global::<WindowsState>().set_covered(false);
    tv_nav::sync(laptop);
}

/// Another page opens, not through a window: it's there at once.
pub(super) fn close(laptop: &LaptopWindow) {
    if at_rest() {
        return;
    }
    S.with_borrow_mut(|s| {
        s.timer.stop();
        s.phase = Phase::Rest;
    });
    let ws = laptop.global::<WindowsState>();
    ws.set_overview(false);
    ws.set_page_hidden(false);
    ws.set_covered(false);
}

// ---- What can have focus ----

pub(super) fn targets(laptop: &LaptopWindow) -> Vec<Target> {
    let tabs = tabs(laptop);
    let place = |(i, tab): (usize, &Tab)| {
        let (x, y) = intro_frame::place(i, tabs.len());
        target(id(*tab), x, y, 420.0, 225.0)
    };
    tabs.iter().enumerate().map(place).collect()
}

/// The window it came from.
pub(super) fn start() -> String {
    S.with_borrow(|s| s.from).map(id).unwrap_or_default()
}

pub(super) fn activate(laptop: &LaptopWindow, target: &str) {
    if let Some(tab) = tabs(laptop).into_iter().find(|t| id(*t) == target) {
        into(laptop, tab);
    }
}

// ---- What the windows show ----

pub(super) fn fill(laptop: &LaptopWindow) {
    let ws = laptop.global::<WindowsState>();
    let tabs = tabs(laptop);
    let item = |(i, tab): (usize, &Tab)| {
        let (x, y) = intro_frame::place(i, tabs.len());
        WindowsWindowItem { id: id(*tab).into(), line: line(laptop, *tab).into(), x, y }
    };
    update(ws.get_windows(), tabs.iter().enumerate().map(item).collect(), |m| ws.set_windows(m));
    saved::show(laptop);
}

/// What's in a section. Empty until it's known.
fn line(laptop: &LaptopWindow, tab: Tab) -> String {
    match tab {
        Tab::Home => pages::home_short(laptop),
        Tab::Apps => menu::last_apps(laptop, 1).first().map(|a| format!("{} last used", a.name)).unwrap_or_default(),
        Tab::Information => {
            let (dash, info) = (laptop.global::<Dash>(), laptop.global::<InfoState>());
            let mut parts = Vec::new();
            if dash.get_weather_on() && dash.get_weather_temp() != "—" {
                parts.push(format!("{} {}", dash.get_weather_temp(), dash.get_weather_condition().to_lowercase()).trim().to_owned());
            }
            if !matches!(info.get_leaf_state().as_str(), "off" | "offline") && info.get_leaf_now() > 0.005 {
                parts.push(format!("Leaf {}%", (info.get_leaf_now() * 100.0).round()));
            }
            parts.join(" · ")
        }
        Tab::Library => bridge::new_titles(NEW_DAYS).map(|(movies, shows)| new_line(movies, shows)).unwrap_or_default(),
        Tab::Collections => match menu::started_collections(laptop).len() {
            0 => String::new(),
            n => format!("{n} in progress"),
        },
        Tab::Sports => {
            let live = laptop.global::<Scoreboard>().get_live_lines().row_count();
            if live > 0 {
                return format!("{live} live now");
            }
            match sports::today() {
                0 => String::new(),
                1 => "1 game today".to_owned(),
                n => format!("{n} games today"),
            }
        }
        Tab::Settings => "Display, accounts".to_owned(),
    }
}

/// "6 new movies, 2 shows"
fn new_line(movies: usize, shows: usize) -> String {
    let count = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    match (movies, shows) {
        (0, 0) => String::new(),
        (m, 0) => count(m, "new movie"),
        (0, s) => count(s, "new show"),
        (m, s) => format!("{}, {}", count(m, "new movie"), count(s, "show")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_titles() {
        let lines = [(0, 0), (1, 0), (6, 0), (0, 1), (6, 2), (1, 1)].map(|(m, s)| new_line(m, s));
        assert_eq!(lines, ["", "1 new movie", "6 new movies", "1 new show", "6 new movies, 2 shows", "1 new movie, 1 show"]);
    }
}
