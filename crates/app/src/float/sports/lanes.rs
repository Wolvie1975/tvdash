//! The blocks in their lanes: scores, or the next days of the schedule.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, NaiveDate, TimeDelta};
use chrono_tz::Tz;
use tvdash_core::models::{ScoreboardGame, ScoreboardPage, SportsEventsPage};
use tvdash_events::format::league_short_name;

use crate::float::guide::{self, What, AXIS_W};
use crate::float::nav;
use crate::words;
use super::{
    day_name, hour_label, is_tbd, is_upcoming, links, midnight, Block, Fixture, Kind, Pill, Row, State, Tab, Tick,
    AXIS_X, CHIP_GAP, CHIP_H, DAYS, DAY_W, LIST_W, LIST_X, RIGHT, ROW_COLORS,
};

/// A short name for a filter chip.
pub(super) fn chip_label(value: &str, label: &str) -> String {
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
pub(super) fn chip_row(all: Vec<(String, String)>, selected: &str, left: f32) -> (Vec<Pill>, Vec<(String, String)>) {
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

pub(super) fn fixtures(p: &SportsEventsPage) -> Vec<Fixture> {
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

    pub(super) fn build_header(&mut self, chips: Vec<(String, String)>, selected: &str, board: Option<&ScoreboardPage>) {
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

    pub(super) fn build_board(&mut self, page: Option<&ScoreboardPage>, now: DateTime<Tz>) {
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

    pub(super) fn build_comps(&mut self, now: DateTime<Tz>) {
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
    pub(super) fn settle(&mut self) {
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

    pub(super) fn show_sel(&mut self) {
        let t = self.t();
        if let Some(i) = self.sel_block() {
            self.step[t] = nav::step_for(self.step[t], self.blocks[i].lane, self.lanes().fit);
        }
    }
}
