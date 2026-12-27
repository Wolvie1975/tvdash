//! The pages of a movie and of a show (docs/windows/windows-build-spec.md §5.6, §5.7). Both have the
//! title and its buttons on the left, and a panel with tabs: on a movie one row of cards at a time,
//! on a show a list that scrolls, with the seasons beside the episodes.

use std::cell::RefCell;
use std::time::Duration;

use slint::{ComponentHandle, Image, Timer, TimerMode};
use tvdash_core::events::{Command, ExtraItem, ExtraKind, MovieDetail};
use tvdash_core::models::{EpisodeInfo, SeasonInfo, ShowDetail};

use super::View;
use super::library::pager;
use super::pages::target;
use crate::bridge::float_detail::{self as data, Face, Loaded};
use crate::bridge::float_library::send;
use crate::focus::Dir;
use crate::model::update;
use crate::nav::Target;
use crate::nav::rows::step_for;
use crate::{
    LaptopWindow, Library, MoviePageState, ShowPageState, WindowsButtonItem, WindowsRowItem, WindowsSeasonItem, WindowsState,
    format, tv_nav, words,
};

/// Rest on a season before its episodes load.
const SEASON_AFTER: Duration = Duration::from_millis(250);
/// Rows and seasons of a show that fit.
const ROWS: usize = 7;
const SEASONS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    Episodes,
    #[default]
    Cast,
    Extras,
    Collection,
}

impl Tab {
    fn id(self) -> &'static str {
        match self {
            Tab::Episodes => "tab:episodes",
            Tab::Cast => "tab:cast",
            Tab::Extras => "tab:extras",
            Tab::Collection => "tab:collection",
        }
    }

    /// Cards in a row on a movie's page.
    fn per_row(self) -> usize {
        match self {
            Tab::Extras => 5,
            _ => 8,
        }
    }
}

/// Everything on the page, before it goes to Slint.
#[derive(Default)]
struct Page {
    /// Empty while it loads.
    key: String,
    title: String,
    line: String,
    summary: String,
    /// A show's next episode: "S2 E5 · Trojan's Horse".
    next: String,
    progress: f32,
    left: String,
    buttons: Vec<(&'static str, String)>,
    tabs: Vec<(Tab, String)>,
    tab: Tab,
    seasons: Vec<WindowsSeasonItem>,
    season: String,
    rows: Vec<WindowsRowItem>,
    /// The row the list opens on.
    first: usize,
    /// Instead of the rows.
    empty: &'static str,
    /// The first movies of the collection.
    covers: Vec<Option<Image>>,
}

#[derive(Default)]
struct Detail {
    key: String,
    /// The tab picked by hand.
    picked: Option<Tab>,
    tab: Tab,
    buttons: Vec<String>,
    tabs: Vec<Tab>,
    seasons: Vec<String>,
    season: String,
    rows: Vec<String>,
    /// The tab and season whose rows these are.
    listed: String,
    /// The row last focused, and the button.
    row: usize,
    button: String,
    /// A show: the first row and the first season on screen.
    top: usize,
    season_top: usize,
    timer: Timer,
    asked_people: String,
    asked_posters: String,
}

impl Detail {
    fn row_id(&self) -> Option<String> {
        self.rows.get(self.row).cloned()
    }

    fn season_id(&self) -> Option<String> {
        self.seasons.iter().find(|s| s.strip_prefix("season:") == Some(&self.season)).or(self.seasons.first()).cloned()
    }

    fn tab_id(&self) -> Option<String> {
        self.tabs.contains(&self.tab).then(|| self.tab.id().to_owned())
    }

    fn button_id(&self) -> String {
        let last = self.buttons.iter().find(|b| **b == self.button);
        last.or(self.buttons.first()).cloned().unwrap_or_else(|| "back".to_owned())
    }

    /// The rows of a movie's page that are on screen.
    fn row_on_screen(&self) -> std::ops::Range<usize> {
        let per = self.tab.per_row();
        let from = self.row / per * per;
        from..(from + per).min(self.rows.len())
    }

    /// Where an arrow goes on a movie's page.
    fn movie_step(&self, id: &str, dir: Dir) -> Option<String> {
        let tabs: Vec<String> = self.tabs.iter().map(|t| t.id().to_owned()).collect();
        if id == "back" {
            return (dir == Dir::Down && !self.buttons.is_empty()).then(|| self.button_id());
        }
        if self.buttons.iter().any(|b| b == id) {
            return match dir {
                Dir::Up => Some("back".to_owned()),
                Dir::Down => self.tab_id(),
                _ => beside(&self.buttons, id, dir),
            };
        }
        if tabs.iter().any(|t| t == id) {
            return match dir {
                Dir::Up => Some(self.button_id()),
                Dir::Down => self.row_id(),
                _ => beside(&tabs, id, dir),
            };
        }
        let (at, per, last) = (self.rows.iter().position(|r| r == id)?, self.tab.per_row(), self.rows.len() - 1);
        match dir {
            Dir::Left | Dir::Right => beside(&self.rows[self.row_on_screen()], id, dir),
            Dir::Down if at / per < last / per => self.rows.get((at + per).min(last)).cloned(),
            Dir::Down => None,
            Dir::Up if at >= per => self.rows.get(at - per).cloned(),
            Dir::Up => self.tab_id(),
        }
    }

    /// Where an arrow goes on a show's page.
    fn show_step(&self, id: &str, dir: Dir) -> Option<String> {
        let tabs: Vec<String> = self.tabs.iter().map(|t| t.id().to_owned()).collect();
        let panel = || self.row_id().or_else(|| self.season_id()).or_else(|| self.tab_id());
        if id == "back" {
            return match dir {
                Dir::Down if !self.buttons.is_empty() => Some(self.button_id()),
                Dir::Right => self.tab_id(),
                _ => None,
            };
        }
        if self.buttons.iter().any(|b| b == id) {
            return match dir {
                Dir::Up => Some("back".to_owned()),
                Dir::Down => None,
                Dir::Left => beside(&self.buttons, id, dir),
                Dir::Right => beside(&self.buttons, id, dir).or_else(panel),
            };
        }
        if tabs.iter().any(|t| t == id) {
            return match dir {
                Dir::Up => None,
                Dir::Down => self.row_id().or_else(|| self.season_id()),
                Dir::Left => beside(&tabs, id, dir).or_else(|| Some(self.button_id())),
                Dir::Right => beside(&tabs, id, dir),
            };
        }
        if self.seasons.iter().any(|s| s == id) {
            return match dir {
                Dir::Up => beside(&self.seasons, id, Dir::Left).or_else(|| self.tab_id()),
                Dir::Down => beside(&self.seasons, id, Dir::Right),
                Dir::Left => Some(self.button_id()),
                Dir::Right => self.row_id(),
            };
        }
        match dir {
            Dir::Up => beside(&self.rows, id, Dir::Left).or_else(|| self.tab_id()),
            Dir::Down => beside(&self.rows, id, Dir::Right),
            Dir::Left => Some(self.season_id().unwrap_or_else(|| self.button_id())),
            Dir::Right => None,
        }
    }

    /// Bring a show's row or season on screen.
    fn reveal(&mut self, id: &str) {
        if let Some(i) = self.rows.iter().position(|r| r == id) {
            self.top = step_for(self.top, i, ROWS);
        } else if let Some(i) = self.seasons.iter().position(|s| s == id) {
            self.season_top = step_for(self.season_top, i, SEASONS);
        }
    }

    /// Another list: it opens on its first row to watch, with the one before that on top.
    fn open_list(&mut self, first: usize) {
        self.row = first;
        self.top = first.saturating_sub(1);
    }

    fn clamp(&mut self) {
        self.row = self.row.min(self.rows.len().saturating_sub(1));
        self.top = self.top.min(self.rows.len().saturating_sub(ROWS));
        self.season_top = self.season_top.min(self.seasons.len().saturating_sub(SEASONS));
    }
}

/// The one before or after `id`.
fn beside(ids: &[String], id: &str, dir: Dir) -> Option<String> {
    let at = ids.iter().position(|i| i == id)?;
    let to = if dir == Dir::Left { at.checked_sub(1)? } else { at + 1 };
    ids.get(to).cloned()
}

thread_local! {
    static D: RefCell<Detail> = RefCell::default();
}

pub(super) fn has(view: View) -> bool {
    matches!(view, View::Movie | View::Show)
}

// ---- What can have focus ----

/// The buttons come first, so the page starts on them. The arrows go by name, not by place.
pub(super) fn targets(view: View) -> Vec<Target> {
    D.with_borrow(|d| {
        let rows = if view == View::Movie { &d.rows[d.row_on_screen()] } else { &d.rows[..] };
        let tabs = d.tabs.iter().map(|t| t.id().to_owned());
        let ids = d.buttons.iter().cloned().chain(["back".to_owned()]).chain(tabs);
        ids.chain(d.seasons.iter().chain(rows).cloned()).map(|id| target(id, 0.0, 0.0, 1.0, 1.0)).collect()
    })
}

pub(super) fn start() -> String {
    D.with_borrow(|d| d.buttons.first().cloned()).unwrap_or_else(|| "back".to_owned())
}

/// Where an arrow goes. `None`: nowhere on the page. A tab opens and a season loads on the way.
pub(super) fn step(laptop: &LaptopWindow, view: View, id: &str, dir: Dir) -> Option<String> {
    if dir == Dir::Right
        && let Some(key) = id.strip_prefix("season:")
        && D.with_borrow(|d| d.season != key)
    {
        // On the way to its episodes, which aren't there yet.
        select_season(laptop, key);
        return Some(id.to_owned());
    }
    let to = D.with_borrow(|d| if view == View::Movie { d.movie_step(id, dir) } else { d.show_step(id, dir) })?;
    D.with_borrow_mut(|d| {
        d.reveal(&to);
        // Of a movie this is also the row of cards on screen.
        if let Some(i) = d.rows.iter().position(|r| *r == to) {
            d.row = i;
        }
        if let Some(tab) = d.tabs.iter().copied().find(|t| t.id() == to) {
            d.picked = Some(tab);
        }
    });
    if let Some(key) = to.strip_prefix("season:") {
        rest_on_season(laptop, key);
    }
    Some(to)
}

fn rest_on_season(laptop: &LaptopWindow, key: &str) {
    let (weak, key) = (laptop.as_weak(), key.to_owned());
    D.with_borrow(|d| {
        d.timer.start(TimerMode::SingleShot, SEASON_AFTER, move || {
            if let Some(l) = weak.upgrade()
                && l.global::<WindowsState>().get_focus_id() == format!("season:{key}")
            {
                select_season(&l, &key);
                tv_nav::sync(&l);
            }
        });
    });
}

fn select_season(laptop: &LaptopWindow, key: &str) {
    let new = D.with_borrow(|d| {
        d.timer.stop();
        d.season != key
    });
    if new {
        laptop.global::<ShowPageState>().invoke_select_season(key.into());
    }
}

/// Focus is on `id`, by remote or pointer: remembered for the way back to it.
pub(super) fn show(id: &str) {
    D.with_borrow_mut(|d| {
        if let Some(i) = d.rows.iter().position(|r| r == id) {
            d.row = i;
        } else if d.buttons.iter().any(|b| b == id) {
            d.button = id.to_owned();
        }
    });
}

/// The wheel: the next cards of a movie, or a show's list. Returns what gets focus.
pub(super) fn wheel(laptop: &LaptopWindow, view: View, down: bool, focused: &str) -> Option<String> {
    if view == View::Movie {
        return D.with_borrow(|d| {
            let (per, last) = (d.tab.per_row(), d.rows.len().checked_sub(1)?);
            let to = if down { (d.row / per < last / per).then(|| (d.row + per).min(last)) } else { d.row.checked_sub(per) }?;
            Some(to)
        })
        .map(|to| {
            D.with_borrow_mut(|d| d.row = to);
            D.with_borrow(|d| d.rows[to].clone())
        });
    }
    D.with_borrow_mut(|d| {
        let top = if focused.starts_with("season:") { &mut d.season_top } else { &mut d.top };
        *top = if down { *top + 1 } else { top.saturating_sub(1) };
        d.clamp();
    });
    show_scroll(laptop);
    None
}

fn show_scroll(laptop: &LaptopWindow) {
    let ws = laptop.global::<WindowsState>();
    let (top, season_top) = D.with_borrow(|d| (d.top, d.season_top));
    ws.set_det_top(top as i32);
    ws.set_det_season_top(season_top as i32);
}

// ---- What the pages say ----

fn count(n: u32, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

fn joined(parts: impl IntoIterator<Item = Option<String>>) -> String {
    parts.into_iter().flatten().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// "2024 · 2 h 46 min · PG-13 · Science Fiction, Adventure"
fn movie_line(d: &MovieDetail) -> String {
    joined([
        d.year.map(|y| y.to_string()),
        (d.duration_ms > 0).then(|| format::length(d.duration_ms)),
        d.content_rating.clone(),
        Some(d.genres.iter().take(2).cloned().collect::<Vec<_>>().join(", ")),
    ])
}

/// "2011 · 6 seasons · TV-14 · 53 of 123 episodes watched". Specials don't count.
fn show_line(d: &ShowDetail) -> String {
    let real = || d.seasons.iter().filter(|s| s.index > 0);
    let (n, total) = (real().count() as u32, real().map(|s| s.leaf_count).sum::<u32>());
    let seen: u32 = real().map(|s| s.viewed_leaf_count).sum();
    joined([
        d.item.extra.year.map(|y| y.to_string()),
        (n > 0).then(|| count(n, "season")),
        d.item.extra.content_rating.clone(),
        (total > 0).then(|| if seen > 0 { format!("{seen} of {total} episodes watched") } else { count(total, "episode") }),
    ])
}

fn season_item(s: &SeasonInfo) -> WindowsSeasonItem {
    let note = match (s.viewed_leaf_count, s.leaf_count) {
        (_, 0) => String::new(),
        (0, n) => count(n, "episode"),
        (seen, n) if seen >= n => words::WATCHED.into(),
        (seen, n) => format!("{seen} of {n} watched"),
    };
    WindowsSeasonItem { id: format!("season:{}", s.rating_key).into(), title: season_name(s).into(), note: note.into() }
}

fn season_name(s: &SeasonInfo) -> &str {
    if s.index == 0 { "Specials" } else { &s.title }
}

/// How far into it, and "26 min left". Nothing when it isn't started.
fn progress(off: u64, dur: u64) -> (f32, String) {
    if off == 0 || dur <= off {
        return (0.0, String::new());
    }
    (off as f32 / dur as f32, format!("{} left", format::length(dur - off)))
}

fn episode_row(e: &EpisodeInfo, thumb: Option<Image>, next: bool) -> WindowsRowItem {
    let (off, dur) = (e.view_offset_ms.unwrap_or(0), e.duration_ms.unwrap_or(0));
    let (progress, left) = progress(off, dur);
    let note = if left.is_empty() && dur > 0 { format::length(dur) } else { left };
    WindowsRowItem {
        id: format!("ep:{}", e.rating_key).into(),
        title: format!("{} · {}", e.index, e.title).into(),
        note: note.into(),
        has_art: thumb.is_some(),
        art: thumb.unwrap_or_default(),
        progress,
        watched: e.view_count > 0 && off == 0,
        next,
        ..Default::default()
    }
}

fn extra_row((e, thumb): (ExtraItem, Option<Image>)) -> WindowsRowItem {
    WindowsRowItem {
        id: format!("extra:{}", e.item.id).into(),
        title: e.item.title.as_str().into(),
        note: joined([Some(e.kind.label().to_owned()), e.duration_ms.filter(|d| *d > 0).map(format::length)]).into(),
        has_art: thumb.is_some(),
        art: thumb.unwrap_or_default(),
        ..Default::default()
    }
}

fn person_row((i, f): (usize, Face)) -> WindowsRowItem {
    WindowsRowItem {
        // Somebody can be in it twice.
        id: format!("person:{i}").into(),
        title: f.name.into(),
        note: f.role.into(),
        initials: f.initials.into(),
        tint: f.tint,
        has_art: f.photo.is_some(),
        art: f.photo.unwrap_or_default(),
        ..Default::default()
    }
}

/// The one picked by hand, while it's there. Otherwise the first one.
fn pick(tabs: &[(Tab, String)], picked: Option<Tab>) -> Tab {
    let there = picked.filter(|p| tabs.iter().any(|(t, _)| t == p));
    there.or(tabs.first().map(|(t, _)| *t)).unwrap_or_default()
}

fn has_trailer(extras: &[(ExtraItem, Option<Image>)]) -> bool {
    extras.iter().any(|(e, _)| e.kind == ExtraKind::Trailer)
}

fn movie_page(m: data::Movie, picked: Option<Tab>) -> Page {
    let d = m.detail;
    let (progress, left) = progress(d.view_offset_ms, d.duration_ms);
    let started = d.view_offset_ms > 0;
    let watched = d.view_count > 0 && !started;
    let buttons = [
        ("resume", if started { words::RESUME } else { words::PLAY }, true),
        ("start", words::FROM_START, started),
        ("trailer", words::TRAILER, d.primary_extra_key.is_some() || has_trailer(&m.extras)),
        ("watched", if watched { "Mark unwatched" } else { words::MARK_WATCHED }, true),
    ];
    let mut tabs = Vec::new();
    if !m.people.is_empty() {
        tabs.push((Tab::Cast, words::CAST_CREW.to_owned()));
    }
    if !m.extras.is_empty() {
        tabs.push((Tab::Extras, TRAILERS.to_owned()));
    }
    if let Some((link, _)) = &m.collection {
        tabs.push((Tab::Collection, link.title.clone()));
    }
    let tab = pick(&tabs, picked);
    let (mut rows, mut covers) = (Vec::new(), Vec::new());
    match (tab, m.collection) {
        (Tab::Collection, Some((link, posters))) => {
            rows.push(WindowsRowItem {
                id: "collection".into(),
                title: format!("Movie {} of {}", link.position, link.total).into(),
                note: joined([
                    Some(format!("{} of {} watched", link.watched, link.total)),
                    link.next_unwatched.map(|n| format!("Next: {n}")),
                ])
                .into(),
                ..Default::default()
            });
            covers = posters;
        }
        (Tab::Extras, _) => rows.extend(m.extras.into_iter().map(extra_row)),
        _ => rows.extend(m.people.into_iter().enumerate().map(person_row)),
    }
    Page {
        key: format!("movie:{}", d.item.id),
        title: d.item.title.clone(),
        line: movie_line(&d),
        summary: d.summary.trim().into(),
        progress,
        left,
        buttons: buttons.into_iter().filter(|b| b.2).map(|(id, label, _)| (id, label.to_owned())).collect(),
        tabs,
        tab,
        rows,
        covers,
        ..Default::default()
    }
}

/// Longer than the shared "Extras".
const TRAILERS: &str = "Trailers & extras";

fn show_page(s: data::Show, picked: Option<Tab>) -> Page {
    let d = s.detail;
    let next = d.up_next_episode.as_ref();
    let label = next.map(|e| format!("S{} E{}", e.season_index, e.index));
    let started = next.is_some_and(|e| e.view_offset_ms.unwrap_or(0) > 0);
    let verb = if started { words::RESUME } else { words::PLAY };
    let mut buttons = vec![("resume", label.as_ref().map_or(verb.to_owned(), |l| format!("{verb} {l}")))];
    if started {
        buttons.push(("start", words::FROM_START.to_owned()));
    }
    if has_trailer(&s.extras) {
        buttons.push(("trailer", words::TRAILER.to_owned()));
    }
    let tabs: Vec<(Tab, String)> = [
        (Tab::Episodes, words::EPISODES, !d.seasons.is_empty()),
        (Tab::Cast, words::CAST_CREW, !s.people.is_empty()),
        (Tab::Extras, TRAILERS, !s.extras.is_empty()),
    ]
    .into_iter()
    .filter(|t| t.2)
    .map(|(tab, label, _)| (tab, label.to_owned()))
    .collect();
    let tab = pick(&tabs, picked);
    let order = data::in_order(&d.seasons);
    let (mut rows, mut first, mut empty) = (Vec::new(), 0, "");
    match tab {
        Tab::Episodes => match s.episodes {
            Loaded::Ready(eps) => {
                let is_next = |e: &EpisodeInfo| next.is_some_and(|n| n.rating_key == e.rating_key);
                first = eps.iter().position(|(e, _)| is_next(e)).unwrap_or(0);
                rows.extend(eps.into_iter().map(|(e, thumb)| episode_row(&e, thumb, is_next(&e))));
                let after = order.iter().position(|o| o.rating_key == s.season).and_then(|i| order.get(i + 1));
                if let Some(after) = after.filter(|_| !rows.is_empty()) {
                    rows.push(WindowsRowItem {
                        id: format!("after:{}", after.rating_key).into(),
                        title: format!("{} ›", season_name(after)).into(),
                        ..Default::default()
                    });
                }
                empty = if rows.is_empty() { "No episodes" } else { "" };
            }
            Loaded::Loading => empty = words::LOADING,
            Loaded::Failed => empty = "Couldn't load the episodes",
        },
        Tab::Extras => rows.extend(s.extras.into_iter().map(extra_row)),
        _ => rows.extend(s.people.into_iter().enumerate().map(person_row)),
    }
    let (progress, left) = next.map_or((0.0, String::new()), |e| {
        progress(e.view_offset_ms.unwrap_or(0), e.duration_ms.unwrap_or(0))
    });
    Page {
        key: format!("show:{}", d.item.id),
        title: d.item.title.clone(),
        line: show_line(&d),
        summary: d.item.summary.as_deref().unwrap_or_default().trim().into(),
        next: next.zip(label).map(|(e, l)| format!("{l} · {}", e.title)).unwrap_or_default(),
        progress,
        left,
        buttons,
        tabs,
        tab,
        seasons: if tab == Tab::Episodes { order.into_iter().map(season_item).collect() } else { Vec::new() },
        season: s.season,
        rows,
        first,
        empty,
        ..Default::default()
    }
}

// ---- Filling the page ----

/// Fill the page. Keeps what's there while the app state is busy.
pub(super) fn fill(laptop: &LaptopWindow, view: View) {
    let picked = D.with_borrow(|d| d.picked);
    let page = if view == View::Movie {
        match data::movie() {
            None => return,
            Some(Loaded::Ready(m)) => {
                ask_covers(&m);
                movie_page(m, picked)
            }
            Some(_) => Page { line: words::LOADING.into(), ..Default::default() },
        }
    } else {
        match data::show(laptop) {
            None => return,
            Some(Loaded::Ready(s)) => {
                let key = s.detail.item.id.clone();
                if D.with_borrow_mut(|d| std::mem::replace(&mut d.asked_people, key.clone()) != key) {
                    send(Command::LoadShowPeople(key));
                }
                show_page(s, picked)
            }
            Some(Loaded::Loading) => Page { line: words::LOADING.into(), ..Default::default() },
            Some(Loaded::Failed) => {
                Page { line: "Couldn't load this show. Go back and open it again.".into(), ..Default::default() }
            }
        }
    };
    publish(laptop, view, page);
}

/// The posters on the collection's tab, once.
fn ask_covers(m: &data::Movie) {
    let Some((link, have)) = &m.collection else { return };
    if D.with_borrow_mut(|d| std::mem::replace(&mut d.asked_posters, link.key.clone()) == link.key) {
        return;
    }
    let missing: Vec<_> = link.first.iter().zip(have).filter(|(_, p)| p.is_none()).map(|(i, _)| i.clone()).collect();
    if !missing.is_empty() {
        send(Command::FetchPosters(missing));
    }
}

fn publish(laptop: &LaptopWindow, view: View, p: Page) {
    let ws = laptop.global::<WindowsState>();
    let ids = |rows: &[WindowsRowItem]| rows.iter().map(|r| r.id.to_string()).collect::<Vec<_>>();
    let on_screen = D.with_borrow_mut(|d| {
        if d.key != p.key {
            // Another title. What was just asked for it stays asked.
            d.timer.stop();
            let (asked_people, asked_posters) = (std::mem::take(&mut d.asked_people), std::mem::take(&mut d.asked_posters));
            *d = Detail { key: p.key.clone(), ..Default::default() };
            if !p.key.is_empty() {
                (d.asked_people, d.asked_posters) = (asked_people, asked_posters);
            }
        }
        d.tab = p.tab;
        d.buttons = p.buttons.iter().map(|(id, _)| (*id).to_owned()).collect();
        d.tabs = p.tabs.iter().map(|(t, _)| *t).collect();
        d.seasons = p.seasons.iter().map(|s| s.id.to_string()).collect();
        d.season = p.season.clone();
        d.rows = ids(&p.rows);
        // A list starts at its place once: posters that come later leave it alone.
        let listed = if p.rows.is_empty() { String::new() } else { format!("{}:{}", p.tab.id(), p.season) };
        if !listed.is_empty() && d.listed != listed {
            if d.listed.is_empty()
                && let Some(season) = d.season_id()
            {
                d.reveal(&season);
            }
            d.open_list(p.first);
            d.listed = listed;
        }
        d.clamp();
        if view == View::Movie { d.row_on_screen() } else { 0..d.rows.len() }
    });

    ws.set_det_title(p.title.into());
    ws.set_det_line(p.line.into());
    ws.set_det_summary(p.summary.into());
    ws.set_det_next(p.next.into());
    ws.set_det_progress(p.progress);
    ws.set_det_left(p.left.into());
    let button = |id: &str, label: String| WindowsButtonItem { id: id.into(), label: label.into() };
    update(ws.get_det_buttons(), p.buttons.into_iter().map(|(id, l)| button(id, l)).collect(), |m| ws.set_det_buttons(m));
    update(ws.get_det_tabs(), p.tabs.into_iter().map(|(t, l)| button(t.id(), l)).collect(), |m| ws.set_det_tabs(m));
    ws.set_det_tab(p.tab.id().into());
    update(ws.get_det_seasons(), p.seasons, |m| ws.set_det_seasons(m));
    ws.set_det_season(format!("season:{}", p.season).into());
    ws.set_det_empty(p.empty.into());
    let covers = p.covers.into_iter().map(|c| WindowsRowItem {
        has_art: c.is_some(),
        art: c.unwrap_or_default(),
        ..Default::default()
    });
    update(ws.get_det_covers(), covers.collect(), |m| ws.set_det_covers(m));
    let per = p.tab.per_row();
    let pages = if view == View::Movie { p.rows.len().div_ceil(per) } else { 0 };
    ws.set_det_pager(pager(on_screen.start / per, pages).into());
    let rows: Vec<WindowsRowItem> = p.rows.into_iter().skip(on_screen.start).take(on_screen.len()).collect();
    update(ws.get_det_rows(), rows, |m| ws.set_det_rows(m));
    show_scroll(laptop);
}

// ---- OK ----

/// OK or a click on `id`. Returns what gets focus, if that isn't `id`.
pub(super) fn activate(laptop: &LaptopWindow, view: View, id: &str) -> Option<String> {
    let (mp, sp) = (laptop.global::<MoviePageState>(), laptop.global::<ShowPageState>());
    let show = view == View::Show;
    let (what, key) = id.split_once(':').unwrap_or((id, ""));
    match what {
        "back" => {
            tv_nav::go_back(laptop);
        }
        "resume" if !show => mp.invoke_play(),
        // Nothing on deck: the first episode.
        "resume" if sp.get_up_next_label().is_empty() => sp.invoke_play_first(),
        "resume" => laptop.global::<Library>().invoke_play_key(sp.get_up_next_key(), true),
        "start" if show => sp.invoke_play_from_start(),
        "start" => mp.invoke_play_from_start(),
        "trailer" if show => sp.invoke_play_trailer(),
        "trailer" => mp.invoke_play_trailer(),
        "watched" => mp.invoke_toggle_watched(),
        "collection" => mp.invoke_open_collection(),
        "tab" => D.with_borrow_mut(|d| d.picked = d.tabs.iter().copied().find(|t| t.id() == id)),
        "season" => {
            // The open one leads to its episodes.
            let row = D.with_borrow(|d| if d.season == key { d.row_id() } else { None });
            match &row {
                Some(row) => D.with_borrow_mut(|d| d.reveal(row)),
                None => select_season(laptop, key),
            }
            return row;
        }
        "after" => {
            let season = format!("season:{key}");
            D.with_borrow_mut(|d| d.reveal(&season));
            select_season(laptop, key);
            return Some(season);
        }
        "ep" => sp.invoke_play_episode(key.into(), true),
        "extra" => send(Command::PlayExtra(key.into())),
        // Nothing yet, the same as in Float.
        "person" => {}
        _ => debug_assert!(false, "nothing for {id}"),
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(kind: &str, r: std::ops::Range<usize>) -> Vec<String> {
        r.map(|i| format!("{kind}:{i}")).collect()
    }

    #[test]
    fn arrows_on_a_movie() {
        let mut d = Detail {
            buttons: ["resume", "start", "watched"].map(String::from).to_vec(),
            tabs: vec![Tab::Cast, Tab::Collection],
            rows: names("person", 0..19),
            ..Default::default()
        };
        let go = |d: &Detail, id: &str, dir| d.movie_step(id, dir).unwrap_or_default();
        assert_eq!((go(&d, "back", Dir::Down), go(&d, "back", Dir::Up)), ("resume".into(), String::new()));
        assert_eq!((go(&d, "resume", Dir::Right), go(&d, "watched", Dir::Right)), ("start".into(), String::new()));
        assert_eq!((go(&d, "start", Dir::Up), go(&d, "start", Dir::Down)), ("back".into(), "tab:cast".into()));
        assert_eq!((go(&d, "tab:cast", Dir::Right), go(&d, "tab:cast", Dir::Down)), ("tab:collection".into(), "person:0".into()));
        d.button = "start".into();
        assert_eq!(go(&d, "tab:cast", Dir::Up), "start");
        d.row = 7;
        assert_eq!((go(&d, "person:7", Dir::Right), go(&d, "person:7", Dir::Down)), (String::new(), "person:15".into()));
        d.row = 15;
        assert_eq!((d.row_on_screen(), go(&d, "person:15", Dir::Down)), (8..16, "person:18".into()));
        assert_eq!((go(&d, "person:8", Dir::Left), go(&d, "person:8", Dir::Up)), (String::new(), "person:0".into()));
        d.row = 18;
        assert_eq!((d.row_on_screen(), go(&d, "person:18", Dir::Down)), (16..19, String::new()));
    }

    #[test]
    fn arrows_on_a_show() {
        let d = Detail {
            buttons: ["resume", "start"].map(String::from).to_vec(),
            tabs: vec![Tab::Episodes, Tab::Cast],
            tab: Tab::Episodes,
            seasons: names("season", 0..20),
            season: "2".into(),
            rows: names("ep", 0..22),
            row: 9,
            ..Default::default()
        };
        let go = |id: &str, dir| d.show_step(id, dir).unwrap_or_default();
        assert_eq!((go("resume", Dir::Right), go("start", Dir::Right)), ("start".into(), "ep:9".into()));
        assert_eq!((go("ep:9", Dir::Left), go("season:2", Dir::Left)), ("season:2".into(), "resume".into()));
        assert_eq!((go("season:0", Dir::Up), go("season:19", Dir::Down)), ("tab:episodes".into(), String::new()));
        assert_eq!((go("ep:0", Dir::Up), go("ep:21", Dir::Down)), ("tab:episodes".into(), String::new()));
        assert_eq!((go("tab:episodes", Dir::Down), go("tab:episodes", Dir::Left)), ("ep:9".into(), "resume".into()));
        assert_eq!((go("back", Dir::Right), go("tab:cast", Dir::Up)), ("tab:episodes".into(), String::new()));
    }

    #[test]
    fn a_list_opens_with_the_one_before_on_top() {
        let mut d = Detail { rows: names("ep", 0..22), seasons: names("season", 0..20), ..Default::default() };
        for (first, top) in [(0, 0), (9, 8), (20, 15)] {
            d.open_list(first);
            d.clamp();
            assert_eq!((d.row, d.top), (first, top));
        }
        d.reveal("ep:3");
        d.reveal("season:19");
        assert_eq!((d.top, d.season_top), (3, 12));
    }

    #[test]
    fn title_texts() {
        let season = |index: u32, seen: u32, total: u32| SeasonInfo {
            rating_key: format!("k{index}"), index, title: format!("Season {index}"), leaf_count: total,
            viewed_leaf_count: seen, thumb: None, summary: None, year: None,
        };
        let mut item = crate::bridge::tests::item(tvdash_core::models::SourceKind::Plex, "1", "Grimm");
        (item.extra.year, item.extra.content_rating) = (Some(2011), Some("TV-14".into()));
        let seasons = vec![season(0, 1, 4), season(1, 22, 22), season(2, 9, 22), season(3, 0, 1)];
        let notes: Vec<_> = seasons.iter().map(|s| season_item(s).note.to_string()).collect();
        assert_eq!(notes, ["1 of 4 watched", words::WATCHED, "9 of 22 watched", "1 episode"]);
        assert_eq!(season_item(&seasons[0]).title, "Specials");
        let d = ShowDetail { item, seasons, up_next_season_key: None, up_next_episode: None };
        assert_eq!(show_line(&d), "2011 · 3 seasons · TV-14 · 31 of 45 episodes watched");
        assert_eq!(progress(17 * 60_000, 43 * 60_000).1, "26 min left");
        assert_eq!((progress(0, 60_000), progress(60_000, 60_000)), ((0.0, String::new()), (0.0, String::new())));
    }
}
