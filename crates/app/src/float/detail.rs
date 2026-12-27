//! Float Movie and Show pages (docs/float-dock/float-dock-build-spec.md §6): the title on the left, a
//! panel with the cast and extras on the right, and on a Show page its seasons and episodes.
//!
//! Targets, in this order: `btn:play|start|trailer`, `back`, `collection`, `tab:<id>`, `season:<key>`
//! and the panel's rows `row:<id>`. The buttons come first, so the page starts there; the rows come
//! last, so nothing else moves when another tab or season has more of them.

use std::cell::RefCell;
use std::time::Duration;

use slint::{ComponentHandle, Image, Model, Timer, TimerMode};
use tvdash_core::Command;
use tvdash_core::events::{ExtraItem, MovieDetail};
use tvdash_core::models::{EpisodeInfo, SeasonInfo, ShowDetail};

use super::nav::{self, Go, Group};
use super::{Target, titles};
use crate::bridge::float_detail::{self as data, Face, Loaded};
use crate::bridge::float_library::send;
use crate::focus::{Dir, Rect};
use crate::tv_nav::{self, decode_dir, is_back};
use crate::{
    FloatButtonItem, FloatCoverItem, FloatRowItem, FloatSeasonItem, FloatState, LaptopWindow, MoviePageState,
    ShowPageState, format,
};
use crate::words;

/// Rest on a season before its episodes load.
const SEASON_AFTER: Duration = Duration::from_millis(250);
const SEASON_PITCH: f32 = 96.0;
const SEASONS_SHOWN: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    Episodes,
    #[default]
    Cast,
    Extras,
}

impl Tab {
    const ALL: [Tab; 3] = [Tab::Episodes, Tab::Cast, Tab::Extras];

    fn id(self) -> &'static str {
        match self {
            Tab::Episodes => "episodes",
            Tab::Cast => "cast",
            Tab::Extras => "extras",
        }
    }

    fn label(self, show: bool) -> &'static str {
        match self {
            Tab::Episodes => words::EPISODES,
            Tab::Cast => words::CAST_CREW,
            Tab::Extras if show => words::EXTRAS,
            Tab::Extras => "Trailers & extras",
        }
    }

    /// The first row's place, the distance to the next one, and how many fit.
    fn rows(self, show: bool) -> (Rect, f32, usize) {
        let (x, w) = if show { (935.0, 850.0) } else { (1315.0, 470.0) };
        match self {
            Tab::Episodes => (Rect { x: 1165.0, y: 151.0, w: 620.0, h: 100.0 }, 110.0, 6),
            Tab::Cast => (Rect { x, y: 149.0, w, h: 78.0 }, 88.0, 7),
            Tab::Extras => (Rect { x, y: 149.0, w, h: 104.0 }, 116.0, 5),
        }
    }
}

/// What there is to focus.
#[derive(Debug, Clone, Default)]
struct View {
    show: bool,
    buttons: Vec<(String, f32)>,
    collection: bool,
    tabs: Vec<Tab>,
    tab: Tab,
    /// Only on the Episodes tab.
    seasons: Vec<String>,
    season: String,
    rows: Vec<String>,
}

#[derive(Default)]
struct Detail {
    /// The title, to start over on another one. Empty while it loads.
    key: String,
    v: View,
    /// The tab picked by hand.
    picked: Option<Tab>,
    /// The season whose episodes are in the list, and the up-next one's place among them.
    listed: String,
    up_next: usize,
    /// Where ▶ enters the rows, and where ◀ leaves the panel to.
    row: usize,
    left: usize,
    row_step: usize,
    season_step: usize,
    timer: Timer,
    /// The show whose cast and the collection whose posters were asked for.
    asked_people: String,
    asked_posters: String,
}

thread_local! {
    static D: RefCell<Detail> = RefCell::new(Detail::default());
}

// ---- Focus ----

/// The groups of targets, as index ranges.
struct Parts {
    buttons: usize,
    collection: Option<usize>,
    tabs: usize,
    seasons: usize,
    rows: usize,
}

impl View {
    fn parts(&self) -> Parts {
        let back = self.buttons.len();
        let tabs = back + 1 + usize::from(self.collection);
        // One tab is only a heading.
        let seasons = tabs + if self.tabs.len() > 1 { self.tabs.len() } else { 0 };
        Parts {
            buttons: back,
            collection: self.collection.then_some(back + 1),
            tabs,
            seasons,
            rows: seasons + self.seasons.len(),
        }
    }

    fn targets(&self) -> Vec<Target> {
        let mut t = nav::pills(self.buttons.clone(), 110.0, if self.show { 640.0 } else { 540.0 }, 66.0, 12.0);
        t.push(Target { id: "back".into(), rect: Rect { x: 110.0, y: 50.0, w: 170.0, h: 52.0 } });
        if self.collection {
            t.push(Target { id: "collection".into(), rect: Rect { x: 110.0, y: 698.0, w: 620.0, h: 104.0 } });
        }
        if self.tabs.len() > 1 {
            let (x, w) = if self.show { (935.0, 850.0) } else { (1315.0, 470.0) };
            let n = self.tabs.len() as f32;
            let each = (w - 8.0 - 4.0 * (n - 1.0)) / n;
            t.extend(self.tabs.iter().enumerate().map(|(i, tab)| Target {
                id: format!("tab:{}", tab.id()),
                rect: Rect { x: x + 4.0 + i as f32 * (each + 4.0), y: 79.0, w: each, h: 48.0 },
            }));
        }
        t.extend(self.seasons.iter().enumerate().map(|(i, key)| Target {
            id: format!("season:{key}"),
            rect: Rect { x: 935.0, y: 151.0 + i as f32 * SEASON_PITCH, w: 210.0, h: 86.0 },
        }));
        let (first, pitch, _) = self.tab.rows(self.show);
        t.extend(self.rows.iter().enumerate().map(|(i, id)| Target {
            id: format!("row:{id}"),
            rect: Rect { y: first.y + i as f32 * pitch, ..first },
        }));
        t
    }

    fn tab_index(&self) -> usize {
        self.tabs.iter().position(|t| *t == self.tab).unwrap_or(0)
    }

    fn season_index(&self) -> usize {
        self.seasons.iter().position(|s| *s == self.season).unwrap_or(0)
    }

    /// `row` and `left`: where to enter the panel's rows and the left side.
    fn go(&self, i: usize, dir: Dir, row: usize, left: usize) -> Go {
        let p = self.parts();
        let end = p.rows + self.rows.len();
        let rows = (!self.rows.is_empty()).then(|| Go::To(p.rows + row.min(self.rows.len() - 1)));
        let season = (!self.seasons.is_empty()).then(|| Go::To(p.seasons + self.season_index()));
        let tab = (p.seasons > p.tabs).then(|| Go::To(p.tabs + self.tab_index()));
        let left = Go::To(left.min(p.tabs - 1));

        if i < p.tabs {
            // Back, buttons and collection from top to bottom.
            let col = p.collection.unwrap_or(p.tabs);
            let groups = [
                Group::row(p.buttons, 1, p.buttons),
                Group::row(0, p.buttons, 0),
                Group::row(col, usize::from(self.collection), col),
            ];
            return match nav::go(&groups, i, dir) {
                Go::End if dir == Dir::Right => rows.or(season).or(tab).unwrap_or(Go::End),
                go => go,
            };
        }
        if i < p.seasons {
            return match dir {
                Dir::Left if i > p.tabs => Go::To(i - 1),
                Dir::Left => left,
                Dir::Right if i + 1 < p.seasons => Go::To(i + 1),
                Dir::Right | Dir::Up => Go::End,
                Dir::Down => rows.or(season).unwrap_or(Go::Below),
            };
        }
        if i < p.rows {
            return match dir {
                Dir::Up if i > p.seasons => Go::To(i - 1),
                Dir::Up => tab.unwrap_or(Go::End),
                Dir::Down if i + 1 < p.rows => Go::To(i + 1),
                Dir::Down => Go::Below,
                Dir::Left => left,
                Dir::Right => rows.unwrap_or(Go::End),
            };
        }
        match dir {
            Dir::Up if i > p.rows => Go::To(i - 1),
            Dir::Up => tab.unwrap_or(Go::End),
            Dir::Down if i + 1 < end => Go::To(i + 1),
            Dir::Down => Go::Below,
            Dir::Left => season.unwrap_or(left),
            Dir::Right => Go::End,
        }
    }

    fn last_row_step(&self) -> usize {
        self.rows.len().saturating_sub(self.tab.rows(self.show).2)
    }

    fn last_season_step(&self) -> usize {
        self.seasons.len().saturating_sub(SEASONS_SHOWN)
    }
}

impl Detail {
    /// Another tab or season: from the top, or on the up-next episode with the one before it above.
    fn start_rows(&mut self) {
        self.row = if self.v.tab == Tab::Episodes { self.up_next } else { 0 };
        self.row_step = self.row.saturating_sub(1).min(self.v.last_row_step());
    }

    /// Bring target `i` on screen.
    fn show(&mut self, i: usize) {
        let p = self.v.parts();
        if i >= p.rows {
            self.row_step = nav::step_for(self.row_step, i - p.rows, self.v.tab.rows(self.v.show).2);
        } else if i >= p.seasons {
            self.season_step = nav::step_for(self.season_step, i - p.seasons, SEASONS_SHOWN);
        }
    }
}

pub(super) fn page_targets(show: bool) -> Vec<Target> {
    D.with_borrow(|d| {
        if d.v.show == show {
            d.v.targets()
        } else {
            // The other page's, until the next sync.
            View { show, ..Default::default() }.targets()
        }
    })
}

fn publish_scroll(laptop: &LaptopWindow) {
    let fs = laptop.global::<FloatState>();
    D.with_borrow_mut(|d| {
        d.row_step = d.row_step.min(d.v.last_row_step());
        d.season_step = d.season_step.min(d.v.last_season_step());
        fs.set_det_scroll(d.row_step as f32 * d.v.tab.rows(d.v.show).1);
        fs.set_det_more(d.row_step < d.v.last_row_step());
        fs.set_det_season_scroll(d.season_step as f32 * SEASON_PITCH);
        fs.set_det_season_more(d.season_step < d.v.last_season_step());
    });
}

/// Mouse wheel: the seasons when the pointer is on them, otherwise the rows.
pub(super) fn wheel(laptop: &LaptopWindow, up: bool) {
    let idx = super::focused();
    D.with_borrow_mut(|d| {
        let p = d.v.parts();
        let step = if (p.seasons..p.rows).contains(&idx) { &mut d.season_step } else { &mut d.row_step };
        *step = if up { step.saturating_sub(1) } else { *step + 1 };
    });
    publish_scroll(laptop);
}

/// Focus is on target `idx`, by remote or pointer: remember it for the way between left and right.
pub(super) fn on_focus(idx: usize) {
    D.with_borrow_mut(|d| {
        let p = d.v.parts();
        if idx < p.tabs {
            d.left = idx;
        } else if idx >= p.rows && idx - p.rows < d.v.rows.len() {
            d.row = idx - p.rows;
        }
    });
}

/// Remote keys on the page. `None`: not handled here.
pub(super) fn key(laptop: &LaptopWindow, idx: usize, text: &str) -> Option<bool> {
    if is_back(text) {
        return None;
    }
    let (targets, go) = D.with_borrow(|d| {
        (d.v.targets(), decode_dir(text).map(|dir| (dir, d.v.go(idx, dir, d.row, d.left))))
    });
    let id = targets.get(idx).map(|t| t.id.as_str()).unwrap_or_default();
    if super::is_play(text) {
        activate(laptop, if id.starts_with("row:") { id } else { "btn:play" });
        return Some(true);
    }
    let (dir, go) = go?;
    // On the way to the episodes: those of the season in focus.
    if dir == Dir::Right
        && let Some(key) = id.strip_prefix("season:")
        && D.with_borrow(|d| d.v.season != key)
    {
        select_season(laptop, key);
        return Some(true);
    }
    match go {
        Go::To(i) => {
            D.with_borrow_mut(|d| d.show(i));
            super::focus_index(laptop, i);
            publish_scroll(laptop);
            match targets.get(i).and_then(|t| t.id.split_once(':')) {
                Some(("tab", tab)) => select_tab(laptop, tab),
                Some(("season", key)) => rest_on_season(laptop, key),
                _ => {}
            }
        }
        Go::Below => super::to_dock(laptop),
        Go::End => {}
    }
    Some(true)
}

fn select_tab(laptop: &LaptopWindow, id: &str) {
    let Some(tab) = Tab::ALL.into_iter().find(|t| t.id() == id) else { return };
    let new = D.with_borrow_mut(|d| {
        d.picked = Some(tab);
        d.v.tab != tab
    });
    if new {
        super::sync_page(laptop);
    }
}

fn rest_on_season(laptop: &LaptopWindow, key: &str) {
    let weak = laptop.as_weak();
    let key = key.to_string();
    D.with_borrow(|d| {
        d.timer.start(TimerMode::SingleShot, SEASON_AFTER, move || {
            if let Some(l) = weak.upgrade()
                && l.global::<FloatState>().get_page_focus() == format!("season:{key}")
            {
                select_season(&l, &key);
            }
        });
    });
}

fn select_season(laptop: &LaptopWindow, key: &str) {
    let same = D.with_borrow(|d| {
        d.timer.stop();
        d.v.season == key
    });
    if !same {
        laptop.global::<ShowPageState>().invoke_select_season(key.into());
        super::sync_page(laptop);
    }
}

/// OK or a click on a target.
pub(super) fn activate(laptop: &LaptopWindow, id: &str) {
    let show = D.with_borrow(|d| d.v.show);
    let (mp, sp) = (laptop.global::<MoviePageState>(), laptop.global::<ShowPageState>());
    match id {
        "back" => {
            tv_nav::go_back(laptop);
        }
        "btn:play" if D.with_borrow(|d| d.v.buttons.is_empty()) => {}
        "btn:play" if !show => mp.invoke_play(),
        // Nothing on deck: the first episode.
        "btn:play" if sp.get_up_next_label().is_empty() => sp.invoke_play_first(),
        "btn:play" => sp.invoke_play_episode(sp.get_up_next_key(), sp.get_can_resume()),
        "btn:start" if show => sp.invoke_play_from_start(),
        "btn:start" => mp.invoke_play_from_start(),
        "btn:trailer" => mp.invoke_play_trailer(),
        "collection" => mp.invoke_open_collection(),
        _ => match id.split_once(':') {
            Some(("tab", tab)) => select_tab(laptop, tab),
            Some(("season", key)) => {
                let entry = D.with_borrow(|d| {
                    let there = d.v.season == key && !d.v.rows.is_empty();
                    there.then(|| d.v.parts().rows + d.row.min(d.v.rows.len() - 1))
                });
                // OK on the season already open goes to its episodes.
                match entry {
                    Some(i) => {
                        D.with_borrow_mut(|d| d.show(i));
                        super::focus_index(laptop, i);
                        publish_scroll(laptop);
                    }
                    None => select_season(laptop, key),
                }
            }
            Some(("row", row)) => match D.with_borrow(|d| d.v.tab) {
                Tab::Cast => {}
                Tab::Extras => send(Command::PlayExtra(row.into())),
                Tab::Episodes => {
                    let started = laptop
                        .global::<FloatState>()
                        .get_det_rows()
                        .iter()
                        .any(|r| r.id == row && r.progress > 0.0);
                    sp.invoke_play_episode(row.into(), started);
                }
            },
            _ => super::no_action(id),
        },
    }
}

// ---- What the page says ----

fn count(n: u32, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// "2013 · PG-13 · 2 h 26 min · Action, Sci-Fi · 4K · 5.1"
fn movie_line(d: &MovieDetail) -> String {
    let genres = d.genres.iter().take(2).cloned().collect::<Vec<_>>().join(", ");
    [
        d.year.map(|y| y.to_string()),
        d.content_rating.clone(),
        (d.duration_ms > 0).then(|| format::length(d.duration_ms)),
        Some(genres).filter(|g| !g.is_empty()),
        d.resolution.clone(),
        d.hdr.clone(),
        d.audio.clone(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}

/// "2011 · TV-14 · 6 seasons · 53 of 123 episodes watched". Specials don't count.
fn show_line(d: &ShowDetail) -> String {
    let real: Vec<&SeasonInfo> = d.seasons.iter().filter(|s| s.index > 0).collect();
    let total: u32 = real.iter().map(|s| s.leaf_count).sum();
    let seen: u32 = real.iter().map(|s| s.viewed_leaf_count).sum();
    [
        d.item.extra.year.map(|y| y.to_string()),
        d.item.extra.content_rating.clone(),
        (!real.is_empty()).then(|| count(real.len() as u32, "season")),
        (total > 0).then(|| if seen > 0 { format!("{seen} of {total} episodes watched") } else { count(total, "episode") }),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}

fn season_note(s: &SeasonInfo) -> String {
    match (s.viewed_leaf_count, s.leaf_count) {
        (_, 0) => String::new(),
        (0, n) => count(n, "episode"),
        (seen, n) if seen >= n => words::WATCHED.into(),
        (seen, n) => format!("{seen} of {n}"),
    }
}

/// How far into it, 0–1; 0 when it isn't started.
fn progress(off: Option<u64>, dur: Option<u64>) -> f32 {
    match (off.unwrap_or(0), dur.unwrap_or(0)) {
        (off, dur) if off > 0 && dur > 0 => (off as f32 / dur as f32).clamp(0.0, 1.0),
        _ => 0.0,
    }
}

/// "26 min left", "Watched" or "43 min".
fn episode_note(e: &EpisodeInfo) -> String {
    let (off, dur) = (e.view_offset_ms.unwrap_or(0), e.duration_ms.unwrap_or(0));
    if off > 0 && dur > off {
        format!("{} left", format::length(dur - off))
    } else if e.view_count > 0 {
        words::WATCHED.into()
    } else if dur > 0 {
        format::length(dur)
    } else {
        String::new()
    }
}

fn episode_row(e: &EpisodeInfo, thumb: Option<Image>, next: bool) -> FloatRowItem {
    FloatRowItem {
        id: e.rating_key.as_str().into(),
        title: format!("{} · {}", e.index, e.title).into(),
        note: episode_note(e).into(),
        has_art: thumb.is_some(),
        art: thumb.unwrap_or_default(),
        progress: progress(e.view_offset_ms, e.duration_ms),
        watched: e.view_count > 0 && e.view_offset_ms.unwrap_or(0) == 0,
        next,
        ..Default::default()
    }
}

fn extra_row((e, thumb): (ExtraItem, Option<Image>)) -> FloatRowItem {
    let len = e.duration_ms.filter(|d| *d > 0).map(|d| format!(" · {}", format::length(d))).unwrap_or_default();
    FloatRowItem {
        id: e.item.id.as_str().into(),
        title: e.item.title.as_str().into(),
        note: format!("{}{len}", e.kind.label()).into(),
        has_art: thumb.is_some(),
        art: thumb.unwrap_or_default(),
        ..Default::default()
    }
}

fn person_row((i, f): (usize, Face)) -> FloatRowItem {
    FloatRowItem {
        id: i.to_string().into(),
        title: f.name.into(),
        note: f.role.into(),
        initials: f.initials.into(),
        tint: f.tint,
        has_art: f.photo.is_some(),
        art: f.photo.unwrap_or_default(),
        ..Default::default()
    }
}

/// "The Hunger Games collection ›"
fn collection_label(title: &str) -> String {
    let named = title.to_lowercase().ends_with("collection");
    format!("{title}{} ›", if named { "" } else { " collection" })
}

/// Where Back goes.
pub(super) fn back_label(below: &str) -> String {
    let page = match below {
        "home" => words::HOME,
        "collection" | "collections" => words::COLLECTIONS,
        "apps" => words::APPS,
        "info" => words::INFORMATION,
        "sports" => words::SPORTS,
        "settings" => words::SETTINGS,
        "movie" => "Movie",
        _ => words::LIBRARY,
    };
    format!("‹ {page}")
}

// ---- Filling the page ----

/// Everything on screen, before it goes to Slint.
#[derive(Default)]
struct Page {
    key: String,
    title: String,
    line: String,
    summary: String,
    /// Show: "S3 E10 · Eyes of the Beholder".
    next: String,
    progress: f32,
    note: String,
    buttons: Vec<(&'static str, String)>,
    collection: Option<(String, String, Vec<Option<Image>>)>,
    tabs: Vec<Tab>,
    tab: Tab,
    seasons: Vec<FloatSeasonItem>,
    season: String,
    rows: Vec<FloatRowItem>,
    up_next: usize,
    /// In place of the rows.
    empty: &'static str,
}

fn pick(tabs: &[Tab], picked: Option<Tab>) -> Tab {
    picked.filter(|t| tabs.contains(t)).or(tabs.first().copied()).unwrap_or_default()
}

fn movie_page(m: data::Movie, picked: Option<Tab>) -> Page {
    let d = m.detail;
    let mut item = d.item.clone();
    item.duration_ms = Some(d.duration_ms);
    item.resume_ms = Some(d.view_offset_ms);
    let started = d.view_offset_ms > 0;
    let trailer = d.primary_extra_key.is_some()
        || m.extras.iter().any(|(e, _)| e.kind == tvdash_core::events::ExtraKind::Trailer);
    let mut buttons = vec![("btn:play", if started { words::RESUME } else { words::PLAY }.to_string())];
    if started {
        buttons.push(("btn:start", words::FROM_START.into()));
    }
    if trailer {
        buttons.push(("btn:trailer", words::TRAILER.into()));
    }
    let tabs: Vec<Tab> = [(Tab::Cast, m.people.is_empty()), (Tab::Extras, m.extras.is_empty())]
        .into_iter()
        .filter_map(|(t, empty)| (!empty).then_some(t))
        .collect();
    let tab = pick(&tabs, picked);
    Page {
        key: format!("movie:{}", d.item.id),
        title: d.item.title.clone(),
        line: movie_line(&d),
        summary: d.summary.trim().into(),
        progress: progress(Some(d.view_offset_ms), Some(d.duration_ms)),
        note: titles::note(&item, crate::clock::now_local(), crate::clock::format().0),
        buttons,
        collection: m.collection.map(|(l, posters)| {
            (collection_label(&l.title), format!("{} of {} watched", l.watched, l.total), posters)
        }),
        rows: match tab {
            Tab::Extras => m.extras.into_iter().map(extra_row).collect(),
            _ => m.people.into_iter().enumerate().map(person_row).collect(),
        },
        tabs,
        tab,
        ..Default::default()
    }
}

fn show_page(s: data::Show, picked: Option<Tab>) -> Page {
    let d = s.detail;
    let next = d.up_next_episode.as_ref();
    let label = next.map(|e| format!("S{} E{}", e.season_index, e.index));
    let started = next.is_some_and(|e| e.view_offset_ms.unwrap_or(0) > 0);
    let verb = if started { words::RESUME } else { words::PLAY };
    let mut buttons = vec![("btn:play", label.as_ref().map_or(verb.to_string(), |l| format!("{verb} {l}")))];
    if started {
        buttons.push(("btn:start", words::FROM_START.into()));
    }
    let tabs: Vec<Tab> =
        [(Tab::Episodes, d.seasons.is_empty()), (Tab::Cast, s.people.is_empty()), (Tab::Extras, s.extras.is_empty())]
            .into_iter()
            .filter_map(|(t, empty)| (!empty).then_some(t))
            .collect();
    let tab = pick(&tabs, picked);
    let (mut up_next, mut empty) = (0, "");
    let rows = match tab {
        Tab::Cast => s.people.into_iter().enumerate().map(person_row).collect(),
        Tab::Extras => s.extras.into_iter().map(extra_row).collect(),
        Tab::Episodes => match s.episodes {
            Loaded::Ready(eps) => {
                let is_next = |e: &EpisodeInfo| next.is_some_and(|n| n.rating_key == e.rating_key);
                up_next = eps.iter().position(|(e, _)| is_next(e)).unwrap_or(0);
                if eps.is_empty() {
                    empty = "No episodes";
                }
                eps.into_iter().map(|(e, thumb)| episode_row(&e, thumb, is_next(&e))).collect()
            }
            Loaded::Loading => {
                empty = "Loading episodes…";
                Vec::new()
            }
            Loaded::Failed => {
                empty = "Couldn't load the episodes";
                Vec::new()
            }
        },
    };
    let seasons = if tab == Tab::Episodes { data::in_order(&d.seasons) } else { Vec::new() };
    Page {
        key: format!("show:{}", d.item.id),
        title: d.item.title.clone(),
        line: show_line(&d),
        summary: d.item.summary.as_deref().unwrap_or_default().trim().into(),
        next: next.zip(label).map(|(e, l)| format!("{l} · {}", e.title)).unwrap_or_default(),
        progress: next.map_or(0.0, |e| progress(e.view_offset_ms, e.duration_ms)),
        // An episode seen before that is up next again says how long it is, not "Watched".
        note: next.map(|e| episode_note(&EpisodeInfo { view_count: 0, ..e.clone() })).unwrap_or_default(),
        buttons,
        seasons: seasons
            .into_iter()
            .map(|sec| FloatSeasonItem {
                key: sec.rating_key.as_str().into(),
                title: if sec.index == 0 { "Specials".into() } else { sec.title.as_str().into() },
                note: season_note(sec).into(),
            })
            .collect(),
        season: s.season,
        rows,
        up_next,
        empty,
        tabs,
        tab,
        ..Default::default()
    }
}

/// Fill the page. Keeps what's on screen while the app state is busy.
pub(super) fn sync(laptop: &LaptopWindow, show: bool) {
    let picked = D.with_borrow(|d| d.picked);
    let mut posters = Vec::new();
    let page = if show {
        let Some(loaded) = data::show(laptop) else { return };
        match loaded {
            Loaded::Loading => Page { line: crate::words::LOADING.into(), ..Default::default() },
            Loaded::Failed => {
                Page { line: "Couldn't load this show. Go back and open it again.".into(), ..Default::default() }
            }
            Loaded::Ready(s) => {
                let key = s.detail.item.id.clone();
                if D.with_borrow_mut(|d| std::mem::replace(&mut d.asked_people, key.clone()) != key) {
                    send(Command::LoadShowPeople(key));
                }
                show_page(s, picked)
            }
        }
    } else {
        let Some(loaded) = data::movie() else { return };
        match loaded {
            Loaded::Ready(m) => {
                if let Some((link, have)) = &m.collection {
                    let missing = link.first.iter().zip(have).filter(|(_, p)| p.is_none()).map(|(i, _)| i.clone());
                    posters = missing.collect();
                    if D.with_borrow_mut(|d| std::mem::replace(&mut d.asked_posters, link.key.clone()) == link.key) {
                        posters.clear();
                    }
                }
                movie_page(m, picked)
            }
            _ => Page { line: crate::words::LOADING.into(), ..Default::default() },
        }
    };
    if !posters.is_empty() {
        send(Command::FetchPosters(posters));
    }
    fill(laptop, show, page);
}

fn fill(laptop: &LaptopWindow, show: bool, p: Page) {
    let fs = laptop.global::<FloatState>();
    let buttons: Vec<FloatButtonItem> =
        p.buttons.iter().map(|(id, label)| FloatButtonItem { id: (*id).into(), label: label.as_str().into() }).collect();
    let tabs: Vec<FloatButtonItem> = p
        .tabs
        .iter()
        .map(|t| FloatButtonItem { id: t.id().into(), label: t.label(show).into() })
        .collect();
    D.with_borrow_mut(|d| {
        if d.key != p.key || d.v.show != show {
            d.timer.stop();
            let asked = (std::mem::take(&mut d.asked_people), std::mem::take(&mut d.asked_posters));
            *d = Detail { key: p.key.clone(), ..Default::default() };
            if !p.key.is_empty() {
                (d.asked_people, d.asked_posters) = asked;
            }
        }
        let tab = d.v.tab;
        d.v = View {
            show,
            buttons: titles::button_widths(buttons.iter().cloned()),
            collection: p.collection.is_some(),
            tabs: p.tabs,
            tab: p.tab,
            seasons: p.seasons.iter().map(|s| s.key.to_string()).collect(),
            season: p.season.clone(),
            rows: p.rows.iter().map(|r| r.id.to_string()).collect(),
        };
        d.up_next = p.up_next;
        // The list starts at its place once: later answers (posters) leave the scrolling alone.
        let listed = if p.rows.is_empty() { String::new() } else { format!("{}:{}", p.tab.id(), p.season) };
        if tab != p.tab || (d.listed != listed && !listed.is_empty()) {
            if d.listed.is_empty() && p.tab == Tab::Episodes {
                let i = d.v.season_index();
                d.season_step = nav::step_for(d.season_step, i, SEASONS_SHOWN);
            }
            d.start_rows();
            d.listed = listed;
        }
    });

    fs.set_det_back(back_label(tv_nav::page_below()).into());
    fs.set_det_title(p.title.into());
    fs.set_det_line(p.line.into());
    fs.set_det_summary(p.summary.into());
    fs.set_det_next(p.next.into());
    fs.set_det_progress(p.progress);
    fs.set_det_note(p.note.into());
    titles::update(fs.get_det_buttons(), buttons, |m| fs.set_det_buttons(m));
    fs.set_det_has_collection(p.collection.is_some());
    let (label, note, covers) = p.collection.unwrap_or_default();
    fs.set_det_collection(label.into());
    fs.set_det_collection_note(note.into());
    let covers = covers.into_iter().map(|c| FloatCoverItem { has_art: c.is_some(), art: c.unwrap_or_default() });
    titles::update(fs.get_det_covers(), covers.collect(), |m| fs.set_det_covers(m));
    titles::update(fs.get_det_tabs(), tabs, |m| fs.set_det_tabs(m));
    fs.set_det_tab(p.tab.id().into());
    titles::update(fs.get_det_seasons(), p.seasons, |m| fs.set_det_seasons(m));
    fs.set_det_season(p.season.into());
    fs.set_det_empty(p.empty.into());
    titles::update(fs.get_det_rows(), p.rows, |m| fs.set_det_rows(m));
    publish_scroll(laptop);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(show: bool, buttons: usize, collection: bool, tabs: &[Tab], tab: Tab, seasons: usize, rows: usize) -> View {
        let ids = [("btn:play", "Resume S12 E10"), ("btn:start", "From start"), ("btn:trailer", "Trailer")];
        View {
            show,
            buttons: ids[..buttons].iter().map(|(id, l)| (id.to_string(), nav::pill_w(l, 22.0, 47.0))).collect(),
            collection,
            tabs: tabs.to_vec(),
            tab,
            seasons: (0..seasons).map(|i| format!("s{i}")).collect(),
            season: format!("s{}", seasons / 2),
            rows: (0..rows).map(|i| i.to_string()).collect(),
        }
    }

    /// Reachable, apart, and above the dock once scrolled to, also when the list was elsewhere.
    fn check(v: View) {
        let t = v.targets();
        let p = v.parts();
        for row in [0, v.rows.len().saturating_sub(1)] {
            let go = |i: usize, dir: Dir| match v.go(i, dir, row, 0) {
                Go::To(to) => Some(to),
                _ => None,
            };
            for from in [0, v.last_row_step()] {
                let y = |i: usize| {
                    let mut d = Detail { v: v.clone(), row_step: from, ..Default::default() };
                    d.show(i);
                    let step = if i >= p.rows {
                        d.row_step as f32 * v.tab.rows(v.show).1
                    } else if i >= p.seasons {
                        d.season_step as f32 * SEASON_PITCH
                    } else {
                        0.0
                    };
                    t[i].rect.y - step
                };
                nav::tests::check(&t, go, &[], y);
            }
        }
    }

    #[test]
    fn every_target_can_be_reached_and_none_overlap() {
        let (e, c, x) = (Tab::Episodes, Tab::Cast, Tab::Extras);
        for collection in [false, true] {
            for buttons in 1..=3 {
                for rows in [1, 5, 7, 8, 23] {
                    check(view(false, buttons, collection, &[c, x], c, 0, rows));
                    check(view(false, buttons, collection, &[c, x], x, 0, rows));
                    check(view(false, buttons, collection, &[c], c, 0, rows));
                }
                check(view(false, buttons, collection, &[], c, 0, 0));
            }
        }
        // One season, Grimm (6 × 22), 20 seasons, and a season still loading.
        for (seasons, rows) in [(1, 1), (1, 8), (6, 22), (21, 24), (20, 0)] {
            for tabs in [&[e][..], &[e, c], &[e, c, x]] {
                check(view(true, 2, false, tabs, e, seasons, rows));
            }
        }
        check(view(true, 1, false, &[e, c, x], x, 0, 6));
        // Still loading: only Back.
        check(View::default());
    }

    #[test]
    fn left_and_right_go_between_the_title_seasons_and_episodes() {
        let v = view(true, 2, false, &[Tab::Episodes, Tab::Extras], Tab::Episodes, 6, 22);
        let t = v.targets();
        let walk = |from: &str, dir| {
            let i = t.iter().position(|t| t.id == from).unwrap();
            match v.go(i, dir, 9, 1) {
                Go::To(i) => t[i].id.clone(),
                Go::Below => "dock".into(),
                Go::End => "end".into(),
            }
        };
        assert_eq!(walk("btn:play", Dir::Right), "btn:start");
        assert_eq!(walk("btn:start", Dir::Right), "row:9");
        assert_eq!(walk("btn:play", Dir::Up), "back");
        assert_eq!(walk("btn:play", Dir::Down), "dock");
        assert_eq!(walk("row:9", Dir::Left), "season:s3");
        assert_eq!(walk("season:s3", Dir::Left), "btn:start");
        assert_eq!(walk("season:s0", Dir::Up), "tab:episodes");
        assert_eq!(walk("season:s5", Dir::Down), "dock");
        assert_eq!(walk("row:0", Dir::Up), "tab:episodes");
        assert_eq!(walk("row:21", Dir::Down), "dock");
        assert_eq!(walk("tab:episodes", Dir::Left), "btn:start");

        let m = view(false, 1, true, &[Tab::Cast], Tab::Cast, 0, 4);
        let ids: Vec<String> = m.targets().into_iter().map(|t| t.id).collect();
        assert_eq!(ids[..3], ["btn:play", "back", "collection"]);
        assert_eq!((m.go(0, Dir::Down, 0, 0), m.go(2, Dir::Down, 0, 0)), (Go::To(2), Go::Below));
        // No tabs: nothing above the first row.
        assert_eq!((m.go(3, Dir::Up, 0, 0), m.go(3, Dir::Left, 0, 2)), (Go::End, Go::To(2)));
    }

    #[test]
    fn episodes_start_with_the_one_before_up_next_on_top() {
        let mut d = Detail {
            v: view(true, 1, false, &[Tab::Episodes], Tab::Episodes, 6, 22),
            up_next: 9,
            ..Default::default()
        };
        d.start_rows();
        assert_eq!((d.row, d.row_step), (9, 8));
        // Near the end the list stops at its last row; the first has none before it.
        d.up_next = 20;
        d.start_rows();
        assert_eq!((d.row, d.row_step), (20, 16));
        d.up_next = 0;
        d.start_rows();
        assert_eq!((d.row, d.row_step), (0, 0));
    }

    fn season(index: u32, seen: u32, total: u32) -> SeasonInfo {
        SeasonInfo {
            rating_key: format!("k{index}"),
            index,
            title: format!("Season {index}"),
            leaf_count: total,
            viewed_leaf_count: seen,
            thumb: None,
            summary: None,
            year: None,
        }
    }

    fn episode(off_min: u64, min: u64, views: u32) -> EpisodeInfo {
        EpisodeInfo {
            rating_key: "e".into(),
            index: 10,
            season_index: 3,
            title: "The Long Night".into(),
            summary: None,
            duration_ms: Some(min * 60_000),
            view_offset_ms: Some(off_min * 60_000),
            view_count: views,
            thumb: None,
            originally_available_at: None,
        }
    }

    #[test]
    fn shows_say_how_much_is_watched() {
        let mut item = titles::tests::movie("1", 0, 0).item;
        item.extra.year = Some(2011);
        item.extra.content_rating = Some("TV-14".into());
        let mut d = ShowDetail {
            item,
            seasons: vec![season(0, 1, 4), season(1, 22, 22), season(2, 9, 22), season(3, 0, 1)],
            up_next_season_key: None,
            up_next_episode: None,
        };
        assert_eq!(show_line(&d), "2011 · TV-14 · 3 seasons · 31 of 45 episodes watched");
        let order: Vec<u32> = data::in_order(&d.seasons).iter().map(|s| s.index).collect();
        assert_eq!(order, [1, 2, 3, 0]);
        let notes: Vec<String> = d.seasons.iter().map(season_note).collect();
        assert_eq!(notes, ["1 of 4", "Watched", "9 of 22", "1 episode"]);
        d.seasons = vec![season(1, 0, 8)];
        assert_eq!(show_line(&d), "2011 · TV-14 · 1 season · 8 episodes");
    }

    #[test]
    fn episodes_say_what_is_left() {
        let part = episode_row(&episode(17, 43, 1), None, true);
        assert_eq!((part.title.as_str(), part.note.as_str()), ("10 · The Long Night", "26 min left"));
        assert!(part.progress > 0.39 && !part.watched && part.next);
        let seen = episode_row(&episode(0, 43, 1), None, false);
        assert_eq!((seen.note.as_str(), seen.watched, seen.progress), ("Watched", true, 0.0));
        assert_eq!(episode_note(&episode(0, 43, 0)), "43 min");
    }

    #[test]
    fn collections_are_not_called_collection_twice() {
        assert_eq!(collection_label("The Hunger Games"), "The Hunger Games collection ›");
        assert_eq!(collection_label("James Bond Collection"), "James Bond Collection ›");
    }
}
