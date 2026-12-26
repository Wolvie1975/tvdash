//! Float Sports (docs/float-dock/float-dock-build-spec.md §10): the Scoreboard's games on a day's hours,
//! and Competitions' on 8 days. Both are lanes of blocks, or a plain list, with the selected one above.
//!
//! Targets, in this order: the header row (`seg:sb`, `seg:comp`, `day:prev`, `day:today`, `day:next`,
//! `day:refresh` or `list:back`, `chip:<value>`, `more`), the blocks (`g:<key>`, `early:<league>`,
//! `rest:<value>`, `d:<date>|<league>`, `ev:<id>`), `empty:next`, and the selected one's `link:<n>`.
//! While the list of chips is open, only its `menu:<value>`.

mod draw;
mod lanes;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::America::Chicago;
use chrono_tz::Tz;
use slint::{ComponentHandle, Image};
use tvdash_core::config::ClockFormat;
use tvdash_core::models::{ScoreboardGame, SportsGame};

use crate::bridge::float_sports as data;
use crate::focus::{Dir, Rect};
use crate::tv_nav::{decode_dir, is_back};
use crate::{format, words, LaptopWindow, Scoreboard, Sports, TvUi};
use super::nav::{self, Go, Group};
use super::Target;

use draw::*;
use lanes::*;

const AXIS_X: f32 = 296.0;

const LANE_Y: f32 = 333.0;

const LIST_Y: f32 = 290.0;

const LIST_X: f32 = 143.0;

const LIST_W: f32 = 1634.0;

pub const DAYS: i64 = 8;

const DAY_W: f32 = 188.0;

const CHIP_Y: f32 = 55.0;

const CHIP_H: f32 = 46.0;

const CHIP_GAP: f32 = 10.0;

const RIGHT: f32 = 1810.0;

const MENU_Y: f32 = 146.0;

const MENU_W: f32 = 380.0;

const MENU_PITCH: f32 = 62.0;

/// Coming back to the page asks again when the data is older than this.
const SCORES_AGE: Duration = Duration::from_secs(60);

const EVENTS_AGE: Duration = Duration::from_secs(300);

/// Rows of Competitions, in turn. Never red: that means live.
const ROW_COLORS: [u32; 6] = [0x7A5A16, 0x24684A, 0x2F5D94, 0x8A4A1C, 0x5B4694, 0x2B6B70];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Board,
    Comps,
}

/// How the blocks are laid out: where the first lane is, how far apart, how high, and how many fit.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Lanes {
    y: f32,
    pitch: f32,
    h: f32,
    fit: usize,
}

const BOARD: Lanes = Lanes { y: LANE_Y, pitch: 124.0, h: 114.0, fit: 4 };

const COMPS: Lanes = Lanes { y: LANE_Y, pitch: 98.0, h: 90.0, fit: 5 };

const LIST: Lanes = Lanes { y: LIST_Y, pitch: 82.0, h: 74.0, fit: 6 };

/// A scheduled game with its day and league.
#[derive(Debug, Clone)]
struct Fixture {
    date: NaiveDate,
    league: String,
    game: SportsGame,
}

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Game(usize),
    Earlier(Vec<usize>),
    /// Games that don't fit, and the chip that shows them all.
    Rest(usize, String),
    /// A schedule's games on one day.
    Day(Vec<usize>),
    Fixture(usize),
}

#[derive(Debug, Clone, PartialEq)]
struct Block {
    id: String,
    kind: Kind,
    lane: usize,
    x: f32,
    w: f32,
    color: u32,
}

/// A league and its lanes.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    label: String,
    first: usize,
    lanes: usize,
}

#[derive(Debug, Clone, PartialEq)]
struct Pill {
    id: String,
    label: String,
    selected: bool,
    dim: bool,
    x: f32,
    w: f32,
}

#[derive(Debug, Clone, PartialEq)]
struct Tick {
    label: String,
    x: f32,
    bold: bool,
}

#[derive(Default)]
struct State {
    tab: Tab,
    clock: Option<ClockFormat>,
    logos: HashMap<String, Image>,
    games: Vec<ScoreboardGame>,
    fixtures: Vec<Fixture>,
    /// Where OK on a link button goes: the label and the address.
    links: Vec<(&'static str, String)>,
    header: Vec<Pill>,
    /// The chips behind More.
    hidden: Vec<(String, String)>,
    menu: bool,
    blocks: Vec<Block>,
    rows: Vec<Row>,
    ticks: Vec<Tick>,
    now_x: Option<f32>,
    list: bool,
    /// Per tab: the block shown above, and the scroll.
    sel: [String; 2],
    step: [usize; 2],
    /// Which of the earlier games is shown above.
    early: usize,
    /// Competitions: the day opened as a list.
    day: Option<(NaiveDate, String)>,
    /// Leagues that had games when all of them were loaded: their chips go first.
    busy: Vec<String>,
    empty: String,
    next_day: bool,
    asked: [Option<Instant>; 2],
}

thread_local! {
    static S: RefCell<State> = RefCell::new(State::default());
}

fn midnight(day: NaiveDate) -> i64 {
    let t = day.and_time(NaiveTime::MIN);
    Chicago.from_local_datetime(&t).earliest().map_or_else(|| t.and_utc().timestamp(), |t| t.timestamp())
}

fn hour_label(h: i64, clock: ClockFormat) -> String {
    let h = h.rem_euclid(24);
    match clock {
        ClockFormat::H24 => format!("{h}:00"),
        ClockFormat::H12 => format!("{} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" }),
    }
}

/// "Thu 24"
fn day_name(d: NaiveDate) -> String {
    format!("{} {}", d.format("%a"), d.day())
}

fn start_text(ts: Option<i64>, clock: ClockFormat) -> String {
    let at = ts.and_then(|t| DateTime::from_timestamp(t, 0)).map(|t| t.with_timezone(&Chicago).naive_local());
    at.map_or(words::TIME_TBD.into(), |t| format::hm(t, clock))
}

fn is_tbd(g: &ScoreboardGame) -> bool {
    g.time_tbd || g.starts_at_utc.is_none()
}

fn is_upcoming(g: &ScoreboardGame) -> bool {
    matches!(g.status.as_str(), "upcoming" | "scheduled" | "pre")
}

fn has_score(g: &ScoreboardGame) -> bool {
    let off = matches!(g.status.as_str(), "postponed" | "cancelled" | "canceled");
    !is_upcoming(g) && !off && !g.away_score.is_empty() && !g.home_score.is_empty()
}

fn ranked(rank: Option<u8>, name: &str) -> String {
    rank.map_or(name.into(), |r| format!("#{r} {name}"))
}

fn matchup(g: &SportsGame) -> String {
    format!("{} {} {}", g.away_name, if g.is_neutral { "vs" } else { "at" }, g.home_name)
}

fn join(parts: &[&str]) -> String {
    parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" · ")
}

fn count(n: usize) -> String {
    format!("{n} {}", if n == 1 { "game" } else { "games" })
}

fn links(g: &SportsGame) -> Vec<(&'static str, String)> {
    let all = [(words::STREAM, &g.stream_url), (words::LIVE_STATS, &g.stats_url), (words::AUDIO, &g.audio_url), (words::DETAILS, &g.details_url)];
    all.into_iter().filter_map(|(l, u)| Some((l, u.clone().filter(|u| !u.is_empty())?))).collect()
}

impl State {
    fn clock(&self) -> ClockFormat {
        self.clock.unwrap_or(ClockFormat::H12)
    }

    fn t(&self) -> usize {
        self.tab as usize
    }

    fn lanes(&self) -> Lanes {
        match self.tab {
            _ if self.list => LIST,
            Tab::Board => BOARD,
            Tab::Comps => COMPS,
        }
    }

    fn lane_count(&self) -> usize {
        self.blocks.iter().map(|b| b.lane + 1).max().unwrap_or(0)
    }

    fn last_step(&self) -> usize {
        self.lane_count().saturating_sub(self.lanes().fit)
    }

    fn sel_block(&self) -> Option<usize> {
        self.blocks.iter().position(|b| b.id == self.sel[self.t()])
    }

    /// The one scheduled game shown above, when it is one.
    fn shown_fixture(&self) -> Option<&Fixture> {
        match &self.blocks.get(self.sel_block()?)?.kind {
            Kind::Fixture(i) => self.fixtures.get(*i),
            Kind::Day(of) if of.len() == 1 => self.fixtures.get(of[0]),
            _ => None,
        }
    }

    fn block_rect(&self, b: &Block) -> Rect {
        let l = self.lanes();
        Rect { x: b.x, y: l.y + b.lane as f32 * l.pitch, w: b.w, h: l.h }
    }

    fn menu_rect(i: usize) -> Rect {
        let x = RIGHT - 2.0 * MENU_W - 34.0 + (i % 2) as f32 * (MENU_W + 10.0);
        Rect { x, y: MENU_Y + (i / 2) as f32 * MENU_PITCH, w: MENU_W, h: 52.0 }
    }

    fn link_pills(&self) -> Vec<Target> {
        let w = |(i, (l, _)): (usize, &(&str, String))| (format!("link:{i}"), nav::pill_w(l, 19.0, 24.0));
        if self.links.is_empty() {
            return Vec::new();
        }
        nav::pills_to(self.links.iter().enumerate().map(w).collect(), RIGHT, 178.0, 52.0, 12.0)
    }

    /// The links go last: they change with the block in focus, and that must keep its index.
    fn targets(&self) -> Vec<Target> {
        if self.menu {
            let item = |(i, (v, _)): (usize, &(String, String))| Target { id: format!("menu:{v}"), rect: Self::menu_rect(i) };
            return self.hidden.iter().enumerate().map(item).collect();
        }
        let mut t: Vec<Target> = self
            .header
            .iter()
            .map(|p| Target { id: p.id.clone(), rect: Rect { x: p.x, y: CHIP_Y, w: p.w, h: CHIP_H } })
            .collect();
        t.extend(self.blocks.iter().map(|b| Target { id: b.id.clone(), rect: self.block_rect(b) }));
        if self.has_empty_button() {
            t.push(Target { id: "empty:next".into(), rect: Rect { x: 860.0, y: 580.0, w: 200.0, h: 52.0 } });
        }
        t.extend(self.link_pills());
        t
    }

    fn has_empty_button(&self) -> bool {
        self.blocks.is_empty() && self.next_day
    }

    fn go(&self, i: usize, dir: Dir) -> Go {
        if self.menu {
            let g = Group { first: 0, len: self.hidden.len(), cols: 2, entry: 0 };
            return match nav::go(&[g], i, dir) {
                Go::To(i) => Go::To(i),
                _ => Go::End,
            };
        }
        let first = self.header.len();
        let end = first + self.blocks.len();
        let links = end + usize::from(self.has_empty_button());
        let chip = self.header.iter().rposition(|p| p.selected).unwrap_or(0);
        let down = || match self.sel_block() {
            Some(b) => Go::To(first + b),
            None if self.has_empty_button() => Go::To(end),
            None => Go::Below,
        };
        if i < first {
            return match dir {
                Dir::Left if i > 0 => Go::To(i - 1),
                Dir::Right if i + 1 < first => Go::To(i + 1),
                Dir::Down => down(),
                _ => Go::End,
            };
        }
        if i >= links {
            return match dir {
                Dir::Left if i > links => Go::To(i - 1),
                Dir::Right if i + 1 < links + self.links.len() => Go::To(i + 1),
                Dir::Up => Go::To(chip),
                Dir::Down => down(),
                _ => Go::End,
            };
        }
        if i >= end {
            return match dir {
                Dir::Up => Go::To(chip),
                Dir::Down => Go::Below,
                _ => Go::End,
            };
        }
        let b = &self.blocks[i - first];
        let mid = b.x + b.w / 2.0;
        match dir {
            Dir::Left | Dir::Right => {
                if self.list {
                    return Go::End;
                }
                // In the league, by start.
                let Some(row) = self.rows.iter().find(|r| (r.first..r.first + r.lanes).contains(&b.lane)) else { return Go::End };
                let mut of: Vec<usize> =
                    (0..self.blocks.len()).filter(|&k| (row.first..row.first + row.lanes).contains(&self.blocks[k].lane)).collect();
                of.sort_by(|&p, &q| {
                    let (p, q) = (&self.blocks[p], &self.blocks[q]);
                    p.x.total_cmp(&q.x).then(p.lane.cmp(&q.lane))
                });
                let at = of.iter().position(|&k| k == i - first).unwrap_or(0);
                let to = if dir == Dir::Left { at.checked_sub(1) } else { Some(at + 1) };
                to.and_then(|k| of.get(k)).map_or(Go::End, |&k| Go::To(first + k))
            }
            Dir::Up | Dir::Down => {
                let lane = if dir == Dir::Up { b.lane.checked_sub(1) } else { Some(b.lane + 1) };
                let near = self.blocks.iter().enumerate().filter(|(_, o)| Some(o.lane) == lane).min_by(|(_, p), (_, q)| {
                    let d = |o: &Block| (o.x + o.w / 2.0 - mid).abs();
                    d(p).total_cmp(&d(q))
                });
                match near {
                    Some((k, _)) => Go::To(first + k),
                    None if dir == Dir::Down => Go::Below,
                    None if !self.links.is_empty() => Go::To(links),
                    None => Go::To(chip),
                }
            }
        }
    }
}

fn now() -> DateTime<Tz> {
    Utc::now().with_timezone(&Chicago)
}

pub(super) fn page_targets() -> Vec<Target> {
    S.with_borrow(State::targets)
}

/// Where the page starts, and where focus goes when its target is gone: the selected game.
pub(super) fn start() -> usize {
    S.with_borrow(|s| {
        if s.menu {
            return 0;
        }
        match s.sel_block() {
            Some(b) => s.header.len() + b,
            None if s.has_empty_button() => s.header.len(),
            None => s.header.iter().rposition(|p| p.selected).unwrap_or(0),
        }
    })
}

/// The page is on screen again: ask for what's old.
pub(super) fn entered(laptop: &LaptopWindow) {
    S.with_borrow_mut(|s| {
        s.menu = false;
        s.day = None;
        // Today's games moved on in the meantime.
        s.sel = Default::default();
        s.step = [0; 2];
    });
    ask(laptop);
}

/// Load the tab on screen, unless it was loaded just now. After an error, always try again.
fn ask(laptop: &LaptopWindow) {
    let board = laptop.global::<TvUi>().get_sports_tab() == "scoreboard";
    let (sb, sp) = (laptop.global::<Scoreboard>(), laptop.global::<Sports>());
    let (slot, age) = if board { (0, SCORES_AGE) } else { (1, EVENTS_AGE) };
    let (loading, error) = if board { (sb.get_loading(), sb.get_error()) } else { (sp.get_loading(), sp.get_error()) };
    let recent = S.with_borrow(|s| s.asked[slot].is_some_and(|t| t.elapsed() < age));
    if loading || recent && error.is_empty() {
        return;
    }
    S.with_borrow_mut(|s| s.asked[slot] = Some(Instant::now()));
    if board {
        sb.invoke_load(sb.get_day(), sb.get_show(), false);
    } else {
        sp.invoke_load(sp.get_schedule(), 0);
    }
}

/// Every minute: today's scores, while a game is on or should have started.
pub(super) fn refresh(laptop: &LaptopWindow) {
    let sb = laptop.global::<Scoreboard>();
    let t = Utc::now().timestamp();
    let on = S.with_borrow(|s| {
        let due = |g: &ScoreboardGame| g.status == "live" || is_upcoming(g) && !g.time_tbd && g.starts_at_utc.is_some_and(|s| s <= t);
        s.tab == Tab::Board && s.games.iter().any(due)
    });
    if on && sb.get_is_today() && !sb.get_loading() {
        sb.invoke_refresh();
    }
}

pub(super) fn sync(laptop: &LaptopWindow) {
    let Some(d) = data::data() else { return };
    let now = now();
    let (sb, sp) = (laptop.global::<Scoreboard>(), laptop.global::<Sports>());
    S.with_borrow_mut(|s| {
        s.tab = if laptop.global::<TvUi>().get_sports_tab() == "scoreboard" { Tab::Board } else { Tab::Comps };
        s.clock = Some(d.clock);
        s.logos = d.logos;
        s.blocks.clear();
        s.rows.clear();
        s.ticks.clear();
        if s.tab == Tab::Board {
            s.build_board(d.board.as_ref(), now);
            let mut chips: Vec<(String, String)> =
                d.board.iter().flat_map(|p| &p.choices).map(|c| (c.value.clone(), c.label.clone())).collect();
            // All, Top 25, the leagues with games, the others.
            chips.sort_by_key(|(v, l)| match v.as_str() {
                "" => 0,
                "top25" => 1,
                _ => 2 + s.busy.iter().position(|b| b == l).unwrap_or(s.busy.len()),
            });
            let chips = chips.into_iter().map(|(v, l)| (v.clone(), chip_label(&v, &l))).collect();
            let show = d.board.as_ref().map(|p| p.show.clone()).unwrap_or_default();
            s.build_header(chips, &show, d.board.as_ref());
            s.empty = match (&d.board, sb.get_error()) {
                _ if !s.blocks.is_empty() => String::new(),
                (Some(p), _) if !p.empty_message.is_empty() => p.empty_message.clone(),
                (Some(_), _) => format!("{}.", words::NO_GAMES_DAY),
                (None, e) if !e.is_empty() => e.into(),
                (None, _) => words::LOADING_SCORES.into(),
            };
        } else {
            s.fixtures = d.events.as_ref().map(fixtures).unwrap_or_default();
            s.build_comps(now);
            let chips =
                d.events.iter().flat_map(|p| &p.choices).map(|c| (c.value.clone(), chip_label(&c.value, &c.label))).collect();
            let schedule = d.events.as_ref().map(|p| p.schedule.clone()).unwrap_or_default();
            s.build_header(chips, &schedule, None);
            s.empty = match (&d.events, sp.get_error()) {
                _ if !s.blocks.is_empty() => String::new(),
                (Some(_), _) => format!("No games in the next {DAYS} days."),
                (None, e) if !e.is_empty() => e.into(),
                (None, _) => words::LOADING_SCHEDULE.into(),
            };
        }
        s.settle();
    });
    publish(laptop);
}

/// Mouse wheel: one lane.
pub(super) fn wheel(laptop: &LaptopWindow, up: bool) {
    S.with_borrow_mut(|s| {
        let (t, last) = (s.t(), s.last_step());
        s.step[t] = if up { s.step[t].saturating_sub(1) } else { (s.step[t] + 1).min(last) };
    });
    publish(laptop);
}

/// Focus is on `id`: a game shows above the guide.
pub(super) fn on_focus(laptop: &LaptopWindow, id: &str) {
    let changed = S.with_borrow_mut(|s| {
        let t = s.t();
        if s.sel[t] == id || !s.blocks.iter().any(|b| b.id == id) {
            return false;
        }
        s.sel[t] = id.into();
        s.early = 0;
        s.settle();
        true
    });
    if changed {
        publish(laptop);
    }
}

/// Remote keys on the page. `None`: not handled here.
pub(super) fn key(laptop: &LaptopWindow, idx: usize, text: &str) -> Option<bool> {
    let id = page_targets().get(idx).map(|t| t.id.clone()).unwrap_or_default();
    if is_back(text) {
        let (menu, list) = S.with_borrow(|s| (s.menu, s.day.is_some()));
        if menu {
            activate(laptop, "menu-close");
        } else if id.starts_with("link:") {
            super::focus_index(laptop, start());
        } else if list {
            activate(laptop, "list:back");
        } else {
            return None;
        }
        return Some(true);
    }
    let dir = decode_dir(text)?;
    match S.with_borrow(|s| s.go(idx, dir)) {
        Go::To(i) => {
            S.with_borrow_mut(|s| {
                if let Some(b) = i.checked_sub(s.header.len()).and_then(|k| s.blocks.get(k)).filter(|_| !s.menu) {
                    let (t, lane, fit) = (s.t(), b.lane, s.lanes().fit);
                    s.step[t] = nav::step_for(s.step[t], lane, fit);
                }
            });
            super::focus_index(laptop, i);
        }
        Go::Below => super::to_dock(laptop),
        Go::End => {}
    }
    Some(true)
}

/// Rebuild, then put focus on `id`, or on the selected game when it isn't there.
fn refocus(laptop: &LaptopWindow, id: &str) {
    sync(laptop);
    if !super::focus_id(laptop, id) {
        super::focus_index(laptop, start());
    }
}

/// OK or a click on a target.
pub(super) fn activate(laptop: &LaptopWindow, id: &str) {
    let (sb, sp) = (laptop.global::<Scoreboard>(), laptop.global::<Sports>());
    let filter = |value: &str| {
        if S.with_borrow(|s| s.tab == Tab::Board) {
            sb.invoke_set_filter(value.into());
        } else {
            S.with_borrow_mut(|s| s.day = None);
            sp.invoke_load(value.into(), 0);
        }
    };
    match id {
        "seg:sb" | "seg:comp" => {
            let tab = if id == "seg:sb" { "scoreboard" } else { "competitions" };
            laptop.global::<TvUi>().set_sports_tab(tab.into());
            S.with_borrow_mut(|s| s.day = None);
            ask(laptop);
            refocus(laptop, id);
        }
        "day:prev" => sb.invoke_prev_day_clicked(),
        "day:next" | "empty:next" => sb.invoke_next_day_clicked(),
        "day:today" => sb.invoke_today_clicked(),
        "day:refresh" => sb.invoke_refresh(),
        "more" => {
            S.with_borrow_mut(|s| s.menu = true);
            super::focus_index(laptop, 0);
        }
        "menu-close" => {
            S.with_borrow_mut(|s| s.menu = false);
            refocus(laptop, "more");
        }
        "list:back" => {
            let day = S.with_borrow_mut(|s| s.day.take());
            if let Some((date, league)) = day {
                let id = format!("d:{date}|{league}");
                S.with_borrow_mut(|s| s.sel[Tab::Comps as usize].clone_from(&id));
                sync(laptop);
                S.with_borrow_mut(State::show_sel);
                refocus(laptop, &id);
            }
        }
        _ => {
            if let Some(v) = id.strip_prefix("chip:") {
                filter(v);
            } else if let Some(v) = id.strip_prefix("menu:") {
                filter(v);
                activate(laptop, "menu-close");
            } else if let Some(n) = id.strip_prefix("link:").and_then(|n| n.parse::<usize>().ok()) {
                let link = S.with_borrow(|s| Some((s.shown_fixture().map(|f| matchup(&f.game))?, s.links.get(n)?.1.clone())));
                if let Some((label, url)) = link {
                    sp.invoke_open_url(label.into(), url.into());
                }
            } else {
                block(laptop, id, filter);
            }
        }
    }
}
