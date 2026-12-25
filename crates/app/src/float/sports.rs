//! Float Sports (docs/float-dock/float-dock-build-spec.md §10): the Scoreboard's games on a day's hours,
//! and Competitions' on 8 days. Both are lanes of blocks, or a plain list, with the selected one above.
//!
//! Targets, in this order: the header row (`seg:sb`, `seg:comp`, `day:prev`, `day:today`, `day:next`,
//! `day:refresh` or `list:back`, `chip:<value>`, `more`), the blocks (`g:<key>`, `early:<league>`,
//! `rest:<value>`, `d:<date>|<league>`, `ev:<id>`), `empty:next`, and the selected one's `link:<n>`.
//! While the list of chips is open, only its `menu:<value>`.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc};
use chrono_tz::{America::Chicago, Tz};
use slint::{Color, ComponentHandle, Image};
use tvdash_core::config::ClockFormat;
use tvdash_core::models::{ScoreboardGame, ScoreboardPage, SportsEventsPage, SportsGame};
use tvdash_events::format::league_short_name;

use super::guide::{self, AXIS_W, What};
use super::nav::{self, Go, Group};
use super::{Target, titles};
use crate::bridge::float_sports as data;
use crate::focus::{Dir, Rect};
use crate::scoreboard_view::{StatusTone, status_text};
use crate::tv_nav::{decode_dir, is_back};
use crate::{
    FloatSportBlock, FloatSportHead, FloatSportPill, FloatSportRow, FloatSportTick, FloatState, LaptopWindow,
    Scoreboard, Sports, TvUi, format,
};
use crate::words;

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

/// What a block says about its game: "7:00 PM", "Live · 2nd · 8:41", "Final", "Postponed".
fn status(g: &ScoreboardGame, now: DateTime<Tz>, clock: ClockFormat) -> (String, StatusTone) {
    if is_upcoming(g) {
        let t = if is_tbd(g) { "TBD".into() } else { start_text(g.starts_at_utc, clock) };
        return (t, StatusTone::Upcoming);
    }
    match status_text(g, now, clock) {
        (t, StatusTone::Live) if t == "LIVE" => ("Live".into(), StatusTone::Live),
        (t, StatusTone::Live) => (format!("Live · {t}"), StatusTone::Live),
        other => other,
    }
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

/// A short name for a filter chip.
fn chip_label(value: &str, label: &str) -> String {
    match value {
        "" => "All".into(),
        _ => match value.strip_prefix("c:").and_then(|v| v.split_once('|')) {
            Some((_, league)) => {
                let short = league_short_name(league);
                // Leagues it doesn't know come back as their ID.
                if short.eq_ignore_ascii_case(league) && !label.eq_ignore_ascii_case(league) { label.into() } else { short }
            }
            None => label.into(),
        },
    }
}

/// The chips that fit between `left` and the right edge, with their places, and those behind More.
fn chip_row(all: Vec<(String, String)>, selected: &str, left: f32) -> (Vec<Pill>, Vec<(String, String)>) {
    let w = |label: &str| nav::pill_w(label, 17.0, 20.0);
    let room = RIGHT - left;
    let width = |c: &[(String, String)]| c.iter().map(|(_, l)| w(l) + CHIP_GAP).sum::<f32>() - CHIP_GAP;
    let mut shown = all;
    let mut hidden = Vec::new();
    if width(&shown) > room {
        let more = w("More ›") + CHIP_GAP;
        while shown.len() > 1 && width(&shown) + more > room {
            // The selected one stays on screen.
            let last = shown.len() - 1;
            let out = if shown[last].0 == selected { last - 1 } else { last };
            hidden.insert(0, shown.remove(out));
        }
    }
    let mut pills: Vec<Pill> = shown
        .into_iter()
        .map(|(v, l)| Pill { selected: v == selected, w: w(&l), id: format!("chip:{v}"), label: l, dim: false, x: 0.0 })
        .collect();
    if !hidden.is_empty() {
        pills.push(Pill { id: "more".into(), label: "More ›".into(), selected: false, dim: false, x: 0.0, w: w("More ›") });
    }
    let mut x = RIGHT - pills.iter().map(|p| p.w + CHIP_GAP).sum::<f32>() + CHIP_GAP;
    for p in &mut pills {
        p.x = x;
        x += p.w + CHIP_GAP;
    }
    (pills, hidden)
}

/// The day's games, each once. "Top 25" adds the week's; those of other days stay out.
fn day_games(p: &ScoreboardPage) -> Vec<ScoreboardGame> {
    let Ok(day) = NaiveDate::parse_from_str(&p.day, "%Y-%m-%d") else { return Vec::new() };
    let (from, to) = (midnight(day), midnight(day + TimeDelta::days(1)));
    let mut seen = HashSet::new();
    p.groups
        .iter()
        .filter(|g| !g.title.starts_with("Upcoming ranked"))
        .flat_map(|g| &g.games)
        .filter(|g| !is_upcoming(g) || is_tbd(g) || g.starts_at_utc.is_some_and(|t| (from..to).contains(&t)))
        .filter(|g| seen.insert(g.key.clone()))
        .cloned()
        .collect()
}

fn fixtures(p: &SportsEventsPage) -> Vec<Fixture> {
    let mut out = Vec::new();
    for d in &p.days {
        let Ok(date) = NaiveDate::parse_from_str(&d.date_heading, "%A, %B %d, %Y") else { continue };
        for l in &d.leagues {
            out.extend(l.games.iter().map(|g| Fixture { date, league: l.league.clone(), game: g.clone() }));
        }
    }
    out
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

    /// The first live game, else the next one, else the last final. Competitions: the first block.
    fn default_block(&self) -> usize {
        if self.tab == Tab::Comps {
            return 0;
        }
        let of = |want: &dyn Fn(&ScoreboardGame) -> bool| {
            let found = self.blocks.iter().enumerate().filter_map(|(i, b)| match b.kind {
                Kind::Game(g) if want(&self.games[g]) => Some((self.games[g].starts_at_utc.unwrap_or(i64::MAX), i)),
                _ => None,
            });
            found.collect::<Vec<_>>()
        };
        let live = of(&|g| g.status == "live").into_iter().min();
        let next = || of(&is_upcoming).into_iter().min();
        let last = || of(&|_| true).into_iter().max();
        live.or_else(next).or_else(last).map_or(0, |(_, i)| i)
    }

    fn build_header(&mut self, chips: Vec<(String, String)>, selected: &str, board: Option<&ScoreboardPage>) {
        let seg = |id: &str, label: &str, selected, x, w| Pill { id: id.into(), label: label.into(), selected, dim: false, x, w };
        let board_on = self.tab == Tab::Board;
        self.header = vec![
            seg("seg:sb", words::SCOREBOARD, board_on, 115.0, 155.0),
            seg("seg:comp", words::COMPETITIONS, !board_on, 274.0, 175.0),
        ];
        let mut x = 478.0;
        let mut add = |header: &mut Vec<Pill>, id: &str, label: String, dim: bool, w: f32| {
            header.push(Pill { id: id.into(), label, selected: false, dim, x, w });
            x += w + CHIP_GAP;
        };
        if board_on {
            let label = match board {
                Some(p) if !p.is_today => {
                    let day = NaiveDate::parse_from_str(&p.day, "%Y-%m-%d").ok();
                    day.map_or(words::TODAY.into(), |d| d.format("%a, %b %-d").to_string())
                }
                _ => words::TODAY.into(),
            };
            add(&mut self.header, "day:prev", "‹".into(), board.is_none_or(|p| p.prev_day.is_empty()), CHIP_H);
            add(&mut self.header, "day:today", label, false, 140.0);
            add(&mut self.header, "day:next", "›".into(), board.is_none_or(|p| p.next_day.is_empty()), CHIP_H);
            add(&mut self.header, "day:refresh", "↻".into(), false, CHIP_H);
        } else if self.day.is_some() {
            add(&mut self.header, "list:back", "‹ All days".into(), false, 130.0);
        }
        let (pills, hidden) = chip_row(chips, selected, x + 20.0);
        self.header.extend(pills);
        self.hidden = hidden;
        self.menu &= !self.hidden.is_empty();
    }

    fn build_board(&mut self, page: Option<&ScoreboardPage>, now: DateTime<Tz>) {
        self.games = page.map(day_games).unwrap_or_default();
        self.next_day = page.is_some_and(|p| !p.next_day.is_empty());
        let show = page.map(|p| p.show.clone()).unwrap_or_default();
        let day = page.and_then(|p| NaiveDate::parse_from_str(&p.day, "%Y-%m-%d").ok()).unwrap_or(now.date_naive());
        let zero = midnight(day);
        let hours = |t: i64| (t - zero) as f32 / 3600.0;
        let now_h = page.is_some_and(|p| p.is_today).then(|| hours(now.timestamp()));
        let games: Vec<guide::Game> = self
            .games
            .iter()
            .map(|g| guide::Game {
                id: g.key.clone(),
                league: g.league_label.clone(),
                start: g.starts_at_utc.filter(|_| !g.time_tbd).map(hours),
                hours: guide::usual_hours(&g.sport, &g.league),
                live: g.status == "live",
            })
            .collect();
        let guide = guide::layout(&games, now_h, show.starts_with("c:"));
        let at: HashMap<&str, usize> = games.iter().enumerate().map(|(i, g)| (g.id.as_str(), i)).collect();
        if show.is_empty() && !games.is_empty() {
            self.busy = guide.leagues.iter().map(|l| l.name.clone()).collect();
        }

        self.list = guide.list;
        self.now_x = None;
        if guide.list {
            let mut order: Vec<usize> = (0..self.games.len()).collect();
            order.sort_by_key(|&i| {
                let g = &self.games[i];
                (if g.status == "live" { 0 } else if is_upcoming(g) { 1 } else { 2 }, g.starts_at_utc.unwrap_or(i64::MAX))
            });
            self.blocks = order
                .into_iter()
                .enumerate()
                .map(|(lane, i)| Block {
                    id: format!("g:{}", self.games[i].key),
                    kind: Kind::Game(i),
                    lane,
                    x: LIST_X,
                    w: LIST_W,
                    color: 0,
                })
                .collect();
            return;
        }
        let mut lane = 0;
        for l in &guide.leagues {
            let value = l.blocks.iter().find_map(|b| match &b.what {
                What::Game(id) => at.get(id.as_str()).map(|&i| format!("c:{}|{}", self.games[i].sport, self.games[i].league)),
                _ => None,
            });
            for b in &l.blocks {
                let (id, kind) = match &b.what {
                    What::Game(id) => (format!("g:{id}"), Kind::Game(at[id.as_str()])),
                    What::Earlier(ids) => {
                        (format!("early:{}", l.name), Kind::Earlier(ids.iter().map(|i| at[i.as_str()]).collect()))
                    }
                    What::More(n) => {
                        let v = value.clone().unwrap_or_default();
                        (format!("rest:{v}"), Kind::Rest(*n, v))
                    }
                };
                self.blocks.push(Block { id, kind, lane: lane + b.lane, x: AXIS_X + b.x, w: b.w, color: 0 });
            }
            self.rows.push(Row { label: l.name.clone(), first: lane, lanes: l.lanes });
            lane += l.lanes;
        }
        if !self.blocks.is_empty() {
            self.ticks = (0..guide.hours.round() as i64)
                .map(|i| Tick {
                    label: hour_label(guide.first as i64 + i, self.clock()),
                    x: AXIS_X + i as f32 * guide.px_per_hour,
                    bold: false,
                })
                .collect();
            let x = now_h.map(|h| (h - guide.first) * guide.px_per_hour);
            self.now_x = x.filter(|x| (0.0..=AXIS_W).contains(x)).map(|x| AXIS_X + x);
        }
    }

    fn build_comps(&mut self, now: DateTime<Tz>) {
        let today = now.date_naive();
        let day = |f: &Fixture| (f.date - today).num_days();
        let start = |f: &Fixture| f.game.starts_at_utc.filter(|_| !f.game.is_tbd).unwrap_or(i64::MAX);
        self.fixtures.retain(|f| (0..DAYS).contains(&day(f)));
        self.fixtures.sort_by_key(|f| (f.date, start(f)));
        self.now_x = None;
        self.next_day = false;

        if let Some((date, league)) = &self.day {
            let of: Vec<usize> =
                (0..self.fixtures.len()).filter(|&i| self.fixtures[i].date == *date && self.fixtures[i].league == *league).collect();
            self.list = !of.is_empty();
            if self.list {
                self.blocks = of
                    .into_iter()
                    .enumerate()
                    .map(|(lane, i)| Block {
                        id: format!("ev:{}", self.fixtures[i].game.id),
                        kind: Kind::Fixture(i),
                        lane,
                        x: LIST_X,
                        w: LIST_W,
                        color: 0,
                    })
                    .collect();
                return;
            }
            self.day = None;
        }
        self.list = false;
        // By next game: the fixtures are in that order.
        let mut leagues: Vec<String> = Vec::new();
        for f in &self.fixtures {
            if !leagues.contains(&f.league) {
                leagues.push(f.league.clone());
            }
        }
        for (lane, league) in leagues.iter().enumerate() {
            for d in 0..DAYS {
                let of: Vec<usize> =
                    (0..self.fixtures.len()).filter(|&i| self.fixtures[i].league == *league && day(&self.fixtures[i]) == d).collect();
                if of.is_empty() {
                    continue;
                }
                self.blocks.push(Block {
                    id: format!("d:{}|{league}", today + TimeDelta::days(d)),
                    kind: Kind::Day(of),
                    lane,
                    x: AXIS_X + d as f32 * DAY_W,
                    w: DAY_W - 6.0,
                    color: ROW_COLORS[lane % ROW_COLORS.len()],
                });
            }
            self.rows.push(Row { label: league.clone(), first: lane, lanes: 1 });
        }
        if !self.blocks.is_empty() {
            self.ticks = (0..DAYS)
                .map(|d| Tick {
                    label: if d == 0 { words::TODAY.into() } else { day_name(today + TimeDelta::days(d)) },
                    x: AXIS_X + d as f32 * DAY_W,
                    bold: d == 0,
                })
                .collect();
            self.now_x = Some(AXIS_X + (now.timestamp() - midnight(today)) as f32 / 86400.0 * DAY_W);
        }
    }

    /// After building: keep the selection, the scroll and the links in step.
    fn settle(&mut self) {
        let t = self.t();
        if self.sel_block().is_none() {
            let i = self.default_block();
            self.sel[t] = self.blocks.get(i).map(|b| b.id.clone()).unwrap_or_default();
            self.early = 0;
            self.show_sel();
        }
        self.step[t] = self.step[t].min(self.last_step());
        self.links = self.shown_fixture().map(|f| links(&f.game)).unwrap_or_default();
    }

    fn show_sel(&mut self) {
        let t = self.t();
        if let Some(i) = self.sel_block() {
            self.step[t] = nav::step_for(self.step[t], self.blocks[i].lane, self.lanes().fit);
        }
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

    // ---- What's drawn ----

    fn side(&self, url: &Option<String>) -> (bool, Image) {
        let img = url.as_ref().and_then(|u| self.logos.get(u)).cloned();
        (img.is_some(), img.unwrap_or_default())
    }

    fn game_block(&self, g: &ScoreboardGame, now: DateTime<Tz>) -> FloatSportBlock {
        let (text, tone) = status(g, now, self.clock());
        let score = has_score(g);
        let ((has_away_logo, away_logo), (has_home_logo, home_logo)) = (self.side(&g.away_logo_url), self.side(&g.home_logo_url));
        let fill = match tone {
            StatusTone::Live => 0x5B2B33,
            StatusTone::Upcoming => 0x33425F,
            _ => 0x3E434D,
        };
        FloatSportBlock {
            kind: "teams".into(),
            fill: rgb(fill),
            dim: tone == StatusTone::Muted,
            live: tone == StatusTone::Live,
            has_away_logo,
            away_logo,
            away_initials: g.away_initials.as_str().into(),
            has_home_logo,
            home_logo,
            home_initials: g.home_initials.as_str().into(),
            away_score: if score { g.away_score.as_str() } else { "" }.into(),
            home_score: if score { g.home_score.as_str() } else { "" }.into(),
            away_bold: g.away_winner || g.away_leading,
            home_bold: g.home_winner || g.home_leading,
            mid: if score { "–" } else if g.neutral_site { "vs" } else { "at" }.into(),
            title: format!("{} {} {}", ranked(g.away_rank, &g.away_name), if g.neutral_site { "vs" } else { "at" }, ranked(g.home_rank, &g.home_name)).into(),
            status: text.into(),
            note: g.broadcasts.as_str().into(),
            ..Default::default()
        }
    }

    fn fixture_block(&self, g: &SportsGame) -> FloatSportBlock {
        let ((has_away_logo, away_logo), (has_home_logo, home_logo)) = (self.side(&g.away_logo_url), self.side(&g.home_logo_url));
        FloatSportBlock {
            // In a small block the names only show without both logos.
            kind: if has_away_logo && has_home_logo { "teams" } else { "text" }.into(),
            has_away_logo,
            away_logo,
            away_initials: g.away_initials.as_str().into(),
            has_home_logo,
            home_logo,
            home_initials: g.home_initials.as_str().into(),
            mid: if g.is_neutral { "vs" } else { "at" }.into(),
            title: matchup(g).into(),
            status: self.fixture_time(g).into(),
            note: g.tv.as_str().into(),
            ..Default::default()
        }
    }

    fn fixture_time(&self, g: &SportsGame) -> String {
        if g.is_tbd { g.time_text.replace(words::TIME_TBD, "TBD") } else { start_text(g.starts_at_utc, self.clock()) }
    }

    fn block(&self, b: &Block, now: DateTime<Tz>) -> FloatSportBlock {
        let r = self.block_rect(b);
        let text = |title: String, status: String| FloatSportBlock {
            kind: "text".into(),
            title: title.into(),
            status: status.into(),
            fill: rgb(0x3E434D),
            ..Default::default()
        };
        let mut out = match &b.kind {
            Kind::Game(i) => self.game_block(&self.games[*i], now),
            Kind::Earlier(of) => text(format!("{} earlier", of.len()), String::new()),
            Kind::Rest(n, _) => text(format!("+{n} more"), "OK shows all".into()),
            Kind::Fixture(i) => self.fixture_block(&self.fixtures[*i].game),
            Kind::Day(of) if of.len() == 1 => self.fixture_block(&self.fixtures[of[0]].game),
            Kind::Day(of) => {
                // To be decided goes last, so the first has the earliest time.
                let first = &self.fixtures[of[0]].game;
                let from = if first.is_tbd { "TBD".into() } else { format!("from {}", self.fixture_time(first)) };
                text(count(of.len()), from)
            }
        };
        if self.list {
            out.kind = "line".into();
            out.fill = rgb(if out.live { 0x5B2B33 } else { 0x363B45 });
        } else if self.tab == Tab::Comps {
            out.fill = rgb(b.color);
        }
        FloatSportBlock { id: b.id.as_str().into(), x: r.x, y: r.y, w: r.w, h: r.h, ..out }
    }

    /// The selected game, large above the guide.
    fn head(&self, now: DateTime<Tz>) -> FloatSportHead {
        let Some(b) = self.sel_block().map(|i| &self.blocks[i]) else { return Default::default() };
        let game = |i: usize| {
            let g = &self.games[i];
            let s = self.game_block(g, now);
            FloatSportHead {
                kind: "game".into(),
                away_name: ranked(g.away_rank, &g.away_name).into(),
                home_name: ranked(g.home_rank, &g.home_name).into(),
                has_away_logo: s.has_away_logo,
                away_logo: s.away_logo,
                away_initials: s.away_initials,
                has_home_logo: s.has_home_logo,
                home_logo: s.home_logo,
                home_initials: s.home_initials,
                away_score: s.away_score,
                home_score: s.home_score,
                away_bold: s.away_bold,
                home_bold: s.home_bold,
                live: s.live,
                title: if is_upcoming(g) && is_tbd(g) { words::TIME_TBD.into() } else { s.status },
                line: join(&[&g.league_label, &g.broadcasts]).into(),
                ..Default::default()
            }
        };
        let event = |tag: &str, title: String, line: String| FloatSportHead {
            kind: "event".into(),
            tag: tag.into(),
            tag_color: rgb(if b.color == 0 { 0x474D59 } else { b.color }),
            title: title.into(),
            line: line.into(),
            ..Default::default()
        };
        let fixture = |f: &Fixture| {
            let mut h = event(
                &f.league,
                matchup(&f.game),
                join(&[&day_name(f.date), &self.fixture_time(&f.game), &f.game.venue, &f.game.city]),
            );
            h.channel = f.game.tv.as_str().into();
            h
        };
        match &b.kind {
            Kind::Game(i) => game(*i),
            Kind::Earlier(of) => game(of[self.early % of.len()]),
            Kind::Rest(n, _) => {
                let league = self.rows.iter().find(|r| (r.first..r.first + r.lanes).contains(&b.lane));
                let league = league.map(|r| r.label.clone()).unwrap_or_default();
                event(&league, format!("{} more", count(*n)), "OK shows the whole league".into())
            }
            Kind::Fixture(i) => fixture(&self.fixtures[*i]),
            Kind::Day(of) if of.len() == 1 => fixture(&self.fixtures[of[0]]),
            Kind::Day(of) => {
                let f = &self.fixtures[of[0]];
                let from = if f.game.is_tbd { String::new() } else { format!("from {}", self.fixture_time(&f.game)) };
                event(&f.league, count(of.len()), join(&[&day_name(f.date), &from, "OK shows them all"]))
            }
        }
    }
}

fn rgb(c: u32) -> Color {
    Color::from_argb_encoded(0xFF00_0000 | c)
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

fn publish(laptop: &LaptopWindow) {
    let fs = laptop.global::<FloatState>();
    let (sb, sp) = (laptop.global::<Scoreboard>(), laptop.global::<Sports>());
    let now = now();
    S.with_borrow(|s| {
        let pill = |id: &str, label: &str, r: Rect| FloatSportPill {
            id: id.into(),
            label: label.into(),
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
            ..Default::default()
        };
        let header = s.header.iter().map(|p| FloatSportPill {
            selected: p.selected,
            dim: p.dim,
            ..pill(&p.id, &p.label, Rect { x: p.x, y: CHIP_Y, w: p.w, h: CHIP_H })
        });
        titles::update(fs.get_sp_pills(), header.collect(), |m| fs.set_sp_pills(m));
        let links = s.link_pills();
        let links = links.iter().zip(&s.links).map(|(t, (l, _))| pill(&t.id, l, t.rect));
        titles::update(fs.get_sp_links(), links.collect(), |m| fs.set_sp_links(m));
        let menu = s.hidden.iter().enumerate().map(|(i, (v, l))| pill(&format!("menu:{v}"), l, State::menu_rect(i)));
        titles::update(fs.get_sp_menu(), menu.collect(), |m| fs.set_sp_menu(m));
        fs.set_sp_menu_open(s.menu);

        let ticks = s.ticks.iter().map(|t| FloatSportTick { label: t.label.as_str().into(), x: t.x, bold: t.bold });
        titles::update(fs.get_sp_ticks(), ticks.collect(), |m| fs.set_sp_ticks(m));
        let l = s.lanes();
        let rows = s.rows.iter().map(|r| FloatSportRow {
            label: r.label.as_str().into(),
            y: l.y + r.first as f32 * l.pitch,
            h: (r.lanes - 1) as f32 * l.pitch + l.h,
        });
        titles::update(fs.get_sp_rows(), rows.collect(), |m| fs.set_sp_rows(m));
        let blocks = s.blocks.iter().map(|b| s.block(b, now));
        titles::update(fs.get_sp_blocks(), blocks.collect(), |m| fs.set_sp_blocks(m));
        fs.set_sp_now_x(s.now_x.unwrap_or(-1.0));
        fs.set_sp_list(s.list);
        fs.set_sp_scroll(s.step[s.t()] as f32 * l.pitch);
        fs.set_sp_more(s.step[s.t()] < s.last_step());
        fs.set_sp_head(s.head(now));
        fs.set_sp_empty(s.empty.as_str().into());
        fs.set_sp_empty_button(s.has_empty_button());
        let (note, warn) = match s.tab {
            _ if s.blocks.is_empty() => (Default::default(), false),
            Tab::Board if !sb.get_error().is_empty() => (sb.get_error(), true),
            Tab::Board => (sb.get_fresh(), sb.get_stale()),
            Tab::Comps if !sp.get_error().is_empty() => (sp.get_error(), true),
            Tab::Comps => (Default::default(), false),
        };
        fs.set_sp_note(note);
        fs.set_sp_warn(warn);
    });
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

/// OK on a block.
fn block(laptop: &LaptopWindow, id: &str, filter: impl Fn(&str)) {
    let Some(kind) = S.with_borrow(|s| s.blocks.iter().find(|b| b.id == id).map(|b| b.kind.clone())) else {
        return super::no_action(id);
    };
    match kind {
        Kind::Game(i) => {
            let link = S.with_borrow(|s| {
                let g = s.games.get(i)?;
                Some((format!("{} at {}", g.away_name, g.home_name), g.source_url.clone().filter(|u| !u.is_empty())?))
            });
            if let Some((label, url)) = link {
                laptop.global::<Scoreboard>().invoke_open_url(label.into(), url.into());
            }
        }
        Kind::Earlier(_) => {
            S.with_borrow_mut(|s| s.early += 1);
            publish(laptop);
        }
        Kind::Rest(_, value) => filter(&value),
        Kind::Day(of) if of.len() > 1 => {
            S.with_borrow_mut(|s| {
                s.day = s.fixtures.get(of[0]).map(|f| (f.date, f.league.clone()));
                s.step[Tab::Comps as usize] = 0;
                s.sel[Tab::Comps as usize].clear();
            });
            sync(laptop);
            super::focus_index(laptop, start());
        }
        Kind::Day(_) | Kind::Fixture(_) => {
            super::focus_id(laptop, id);
            super::focus_id(laptop, "link:0");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sc(id: usize, league: &str, status: &str, hour: i64) -> ScoreboardGame {
        serde_game(id, league, status, midnight(NaiveDate::from_ymd_opt(2026, 12, 26).unwrap()) + hour * 3600)
    }

    fn serde_game(id: usize, league: &str, status: &str, at: i64) -> ScoreboardGame {
        ScoreboardGame {
            key: format!("k{id}"),
            event_id: id.to_string(),
            sport: "x".into(),
            league: league.into(),
            away_team_id: String::new(),
            home_team_id: String::new(),
            league_label: league.to_uppercase(),
            status: status.into(),
            status_text: String::new(),
            period: None,
            display_clock: None,
            starts_at_utc: Some(at),
            time_tbd: false,
            neutral_site: false,
            venue: String::new(),
            broadcasts: "ESPN".into(),
            last_observed_at_utc: None,
            away_periods: vec![],
            home_periods: vec![],
            header_text: String::new(),
            away_name: format!("Away {id}"),
            away_rank: None,
            away_score: if status == "upcoming" { "" } else { "3" }.into(),
            away_winner: false,
            away_leading: false,
            away_logo_url: None,
            away_initials: "A".into(),
            home_name: format!("Home {id}"),
            home_rank: None,
            home_score: if status == "upcoming" { "" } else { "1" }.into(),
            home_winner: false,
            home_leading: false,
            home_logo_url: None,
            home_initials: "H".into(),
            details_text: String::new(),
            warning_text: String::new(),
            source_url: None,
        }
    }

    fn page(show: &str, games: Vec<ScoreboardGame>) -> ScoreboardPage {
        ScoreboardPage {
            day: "2026-12-26".into(),
            show: show.into(),
            groups: vec![tvdash_core::models::ScoreboardGroup {
                title: "Games".into(),
                subtitle: String::new(),
                is_live: false,
                games,
            }],
            ..Default::default()
        }
    }

    fn at(day: u32, hour: u32) -> DateTime<Tz> {
        Chicago.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap()
    }

    fn board(show: &str, games: Vec<ScoreboardGame>) -> State {
        let p = page(show, games);
        let mut s = State::default();
        s.build_board(Some(&p), at(26, 12));
        s.build_header(chips(), show, Some(&p));
        s.settle();
        s
    }

    fn chips() -> Vec<(String, String)> {
        let l = ["All", "Top 25", "MLB", "NCAAM", "WNBA", "NCAAF", "NFL", "NHL", "Premier League", "EFL Championship", "MLS", "Women's college soccer", "NWSL", "NCAA VB"];
        l.iter().enumerate().map(|(i, l)| (if i == 0 { String::new() } else { format!("c:x|{l}") }, l.to_string())).collect()
    }

    /// Everything can be reached, and nothing sticks out or overlaps.
    fn check(s: &State) {
        let t = s.targets();
        let y = |i: usize| {
            let Some(b) = i.checked_sub(s.header.len()).and_then(|k| s.blocks.get(k)).filter(|_| !s.menu) else { return t[i].rect.y };
            t[i].rect.y - nav::step_for(0, b.lane, s.lanes().fit) as f32 * s.lanes().pitch
        };
        let mut seen = vec![false; t.len()];
        let mut todo = vec![0];
        while let Some(i) = todo.pop() {
            if std::mem::replace(&mut seen[i], true) {
                continue;
            }
            for d in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
                if let Go::To(k) = s.go(i, d) {
                    todo.push(k);
                }
            }
        }
        for (i, a) in t.iter().enumerate() {
            assert!(seen[i], "{} can't be reached", a.id);
            let r = a.rect;
            assert!(r.x >= 110.0 && r.x + r.w <= 1810.5, "{} sticks out: {r:?}", a.id);
            assert!(y(i) >= 50.0 && y(i) + r.h <= 842.0, "{} at y {}", a.id, y(i));
            for b in &t[i + 1..] {
                let b = b.rect;
                let apart = r.x + r.w <= b.x + 0.01 || b.x + b.w <= r.x + 0.01 || r.y + r.h <= b.y || b.y + b.h <= r.y;
                assert!(apart, "{} overlaps: {r:?} {b:?}", a.id);
            }
        }
    }

    #[test]
    fn a_real_saturday_fits() {
        // Dec 26, 2026: 12 EFL, 11 NHL, 7 Premier League, 2 NFL, 1 college football.
        let mut games = Vec::new();
        for (league, n, first) in [("eng.2", 12, 6), ("nhl", 11, 12), ("eng.1", 7, 6), ("nfl", 2, 15), ("college-football", 1, 11)] {
            for i in 0..n {
                games.push(sc(games.len(), league, "upcoming", first + i % 9));
            }
        }
        let s = board("", games);
        assert_eq!(s.rows.len(), 5);
        assert!(s.rows.iter().all(|r| r.lanes <= 2));
        check(&s);
        // The menu too.
        let mut s = s;
        assert!(!s.hidden.is_empty());
        s.menu = true;
        check(&s);
    }

    #[test]
    fn a_busy_league_on_its_own_is_a_list() {
        let games: Vec<_> = (0..22).map(|i| sc(i, "mens-college-basketball", if i == 7 { "live" } else { "upcoming" }, 11 + i as i64 % 3)).collect();
        let s = board("c:x|mens-college-basketball", games);
        assert!(s.list && s.blocks[0].id == "g:k7" && s.sel[0] == "g:k7");
        check(&s);
    }

    #[test]
    fn starts_on_live_then_next_then_last() {
        let sel = |g: Vec<ScoreboardGame>| board("", g).sel[0].clone();
        assert_eq!(sel(vec![sc(1, "nhl", "final", 9), sc(2, "nhl", "live", 11), sc(3, "nfl", "upcoming", 13)]), "g:k2");
        assert_eq!(sel(vec![sc(1, "nhl", "final", 9), sc(4, "nfl", "upcoming", 15), sc(3, "nfl", "upcoming", 12)]), "g:k3");
        assert_eq!(sel(vec![sc(1, "nhl", "final", 9), sc(2, "nfl", "final", 11)]), "g:k2");
        assert_eq!(sel(vec![]), "");
    }

    #[test]
    fn empty_day_can_go_on() {
        let mut s = board("", vec![]);
        check(&s);
        s.next_day = true;
        check(&s);
        assert!(s.targets().iter().any(|t| t.id == "empty:next"));
    }

    fn fixture(id: i32, league: &str, day: u32, hour: Option<u32>) -> Fixture {
        Fixture {
            date: NaiveDate::from_ymd_opt(2026, 12, day).unwrap(),
            league: league.into(),
            game: SportsGame {
                starts_at_utc: hour.map(|h| at(day, h).timestamp()),
                id,
                sport: String::new(),
                is_neutral: false,
                away_name: format!("Away {id}"),
                away_label: String::new(),
                away_logo_url: None,
                away_initials: "A".into(),
                home_name: format!("Home {id}"),
                home_label: String::new(),
                home_logo_url: None,
                home_initials: "H".into(),
                time_text: "Time TBD".into(),
                is_tbd: hour.is_none(),
                city: String::new(),
                venue: "Arena".into(),
                tv: "ESPN".into(),
                radio: String::new(),
                stats_url: Some("https://x/stats".into()),
                stream_url: None,
                audio_url: Some(String::new()),
                details_url: Some("https://x/details".into()),
            },
        }
    }

    fn comps(fixtures: Vec<Fixture>, day: Option<(u32, &str)>) -> State {
        let mut s = State { tab: Tab::Comps, fixtures, clock: Some(ClockFormat::H12), ..Default::default() };
        s.day = day.map(|(d, l)| (NaiveDate::from_ymd_opt(2026, 12, d).unwrap(), l.to_string()));
        s.build_comps(at(24, 12));
        s.build_header(chips(), "", None);
        s.settle();
        s
    }

    #[test]
    fn eight_days_by_next_game() {
        let f = || {
            let mut f = vec![fixture(1, "NHL", 26, Some(18)), fixture(2, "NFL", 24, Some(19)), fixture(3, "NHL", 26, None)];
            f.push(fixture(4, "NFL", 31, Some(12)));
            f.push(fixture(5, "NFL", 23, Some(12)));
            f.extend((0..7).map(|i| fixture(10 + i, ["A", "B", "C", "D"][i as usize % 4], 29, Some(12))));
            f
        };
        let s = comps(f(), None);
        assert_eq!(s.rows.iter().take(2).map(|r| r.label.as_str()).collect::<Vec<_>>(), ["NFL", "NHL"]);
        assert_eq!(s.blocks[1].x + s.blocks[1].w, 1794.0);
        assert_eq!(s.sel[1], "d:2026-12-24|NFL");
        // One game with 2 of the 4 links: an empty address doesn't count.
        assert_eq!(s.links.iter().map(|l| l.0).collect::<Vec<_>>(), ["Live stats", "Details"]);
        let h = s.head(at(24, 12));
        assert_eq!((h.title.as_str(), h.line.as_str()), ("Away 2 at Home 2", "Thu 24 · 7:00 PM · Arena"));
        // Two games, one without a time.
        let two = s.blocks.iter().find(|b| b.id == "d:2026-12-26|NHL").unwrap();
        let b = s.block(two, at(24, 12));
        assert_eq!((b.title.as_str(), b.status.as_str()), ("2 games", "from 6:00 PM"));
        check(&s);
        let s = comps(f(), Some((26, "NHL")));
        assert_eq!(s.blocks.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), ["ev:1", "ev:3"]);
        assert!(s.list && s.header.iter().any(|p| p.id == "list:back"));
        check(&s);
        // That day has no games any more.
        assert!(comps(f(), Some((27, "NHL"))).day.is_none());
    }

    #[test]
    fn chips_keep_the_selected_one() {
        for (v, _) in chips() {
            let (pills, hidden) = chip_row(chips(), &v, 820.0);
            assert!(pills.iter().any(|p| p.selected && p.id == format!("chip:{v}")));
            assert!(pills[0].x >= 820.0 && !hidden.is_empty());
            assert_eq!(pills.len() - 1 + hidden.len(), chips().len());
        }
        let (pills, hidden) = chip_row(chips()[..3].to_vec(), "", 820.0);
        assert!(hidden.is_empty() && pills.len() == 3);
        assert_eq!(chip_label("c:hockey|nhl", "NHL"), "NHL");
        assert_eq!(chip_label("", "All sports"), "All");
        assert_eq!(chip_label("big12|", "Big 12 · All sports"), "Big 12 · All sports");
    }

    #[test]
    fn hours_read_like_a_clock() {
        let l = |h| hour_label(h, ClockFormat::H12);
        assert_eq!([l(0), l(12), l(13), l(25), l(-1)], ["12 AM", "12 PM", "1 PM", "1 AM", "11 PM"]);
        assert_eq!(hour_label(19, ClockFormat::H24), "19:00");
    }

    #[test]
    fn dates_come_from_the_schedule() {
        let f = fixture(1, "NHL", 26, Some(18));
        let p = SportsEventsPage {
            days: vec![tvdash_core::models::SportsDayGroup {
                date_heading: tvdash_events::format::format_day_heading(f.date),
                leagues: vec![tvdash_core::models::SportsLeagueGroup { league: "NHL".into(), games: vec![f.game] }],
            }],
            ..Default::default()
        };
        assert_eq!(fixtures(&p)[0].date, f.date);
    }

    #[test]
    fn by_remote() {
        use slint::{Model, SharedString, platform::Key};
        use tvdash_core::models::{ScheduleChoice, ScoreboardChoice, SportsDayGroup, SportsLeagueGroup};
        use tvdash_core::{AppEvent, Command};
        let (l, t) = crate::bridge::tests::windows();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        l.global::<crate::Display>().set_dashboard_ui("float".into());
        crate::callbacks::wire(&l, tx);
        crate::tv_nav::init(&l, tvdash_core::Layout::Tv);
        let fs = l.global::<FloatState>();
        let key = |k: Key| crate::tv_nav::key(&l, &SharedString::from(k));
        let ok = || crate::tv_nav::key(&l, "\n");
        let focus = || fs.get_page_focus().to_string();
        let mut sent = || std::iter::from_fn(|| rx.try_recv().ok()).collect::<Vec<_>>();

        // Opening the page asks for today's scores.
        S.with_borrow_mut(|s| *s = State::default());
        crate::tv_nav::switch_tab(&l, crate::shell_tv::Tab::Home);
        l.global::<TvUi>().set_sports_tab("scoreboard".into());
        crate::tv_nav::switch_tab(&l, crate::shell_tv::Tab::Sports);
        assert!(sent().iter().any(|c| matches!(c, Command::LoadScoreboard { .. })));
        assert_eq!(fs.get_sp_empty(), "Loading scores…");

        let today = now().date_naive();
        let at = |h: i64| midnight(today) + h * 3600;
        let mut games = vec![
            serde_game(1, "nhl", "final", at(9)),
            serde_game(2, "nhl", "live", at(12)),
            serde_game(3, "nfl", "upcoming", at(14)),
        ];
        games[1].source_url = Some("https://x/2".into());
        let mut p = page("", games);
        p.day = today.to_string();
        p.is_today = true;
        p.choices = chips().into_iter().map(|(v, l)| ScoreboardChoice { value: v, label: l, group: String::new() }).collect();
        crate::bridge::apply_for_test(&l, &t, AppEvent::Scoreboard(Ok(p)));

        // Focus goes to the live game, which shows on top. ◀ ▶ stay in the league, ▲ ▼ change it.
        assert_eq!((focus().as_str(), fs.get_sp_head().away_name.as_str()), ("g:k2", "Away 2"));
        key(Key::LeftArrow);
        assert_eq!((focus().as_str(), fs.get_sp_head().title.as_str()), ("g:k1", "Final"));
        key(Key::DownArrow);
        assert_eq!(focus(), "g:k3");
        key(Key::UpArrow);
        ok();
        let opened: Vec<_> = sent().into_iter().filter_map(|c| if let Command::OpenUrl { url, .. } = c { Some(url) } else { None }).collect();
        assert_eq!(opened, ["https://x/2"]);

        // More: a chip from the list filters, and focus is back on More.
        key(Key::UpArrow);
        assert_eq!(focus(), "chip:");
        fs.invoke_activate("more".into());
        assert!(fs.get_sp_menu_open() && focus().starts_with("menu:"));
        key(Key::Escape);
        assert_eq!((focus().as_str(), fs.get_sp_menu_open()), ("more", false));
        ok();
        ok();
        assert_eq!((focus().as_str(), fs.get_sp_menu_open()), ("more", false));
        assert!(sent().iter().any(|c| matches!(c, Command::LoadScoreboard { show, .. } if !show.is_empty())));

        // Competitions: a day with several games opens as a list, Back returns to it.
        fs.invoke_activate("seg:comp".into());
        assert_eq!(focus(), "seg:comp");
        assert!(sent().iter().any(|c| matches!(c, Command::LoadSportsEvents { .. })));
        let day = |d: i64, ids: &[i32]| SportsDayGroup {
            date_heading: tvdash_events::format::format_day_heading(today + TimeDelta::days(d)),
            leagues: vec![SportsLeagueGroup { league: "NHL".into(), games: ids.iter().map(|i| fixture(*i, "NHL", 26, None).game).collect() }],
        };
        let p = SportsEventsPage {
            choices: vec![ScheduleChoice { value: String::new(), label: "All schedules".into() }],
            days: vec![day(0, &[1]), day(1, &[2, 3])],
            ..Default::default()
        };
        crate::bridge::apply_for_test(&l, &t, AppEvent::SportsEvents(Ok(p)));
        assert_eq!(focus(), "seg:comp");
        key(Key::DownArrow);
        let (one, two) = (format!("d:{today}|NHL"), format!("d:{}|NHL", today + TimeDelta::days(1)));
        assert_eq!((focus(), fs.get_sp_links().row_count()), (one.clone(), 2));
        ok();
        assert_eq!(focus(), "link:0");
        ok();
        assert!(sent().iter().any(|c| matches!(c, Command::OpenUrl { url, .. } if url == "https://x/stats")));
        key(Key::Escape);
        assert_eq!(focus(), one);
        key(Key::RightArrow);
        assert_eq!((focus(), fs.get_sp_links().row_count()), (two.clone(), 0));
        ok();
        assert_eq!((focus().as_str(), fs.get_sp_list()), ("ev:2", true));
        key(Key::DownArrow);
        assert_eq!(focus(), "ev:3");
        key(Key::Escape);
        assert_eq!((focus(), fs.get_sp_list()), (two, false));

        // Every button does something, on both tabs and in More.
        assert!(super::super::press_all(&l) >= 5);
        fs.invoke_activate("seg:sb".into());
        assert!(super::super::press_all(&l) >= 8);
        fs.invoke_activate("more".into());
        assert!(super::super::press_all(&l) >= 2);
    }
}
