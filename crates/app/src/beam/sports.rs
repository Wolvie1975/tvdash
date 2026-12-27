//! Beam Sports. Both views filter locally so turning the fan never loses the other leagues.
use std::{cell::RefCell, time::Duration};
use chrono::NaiveDate;
use slint::{Model, SharedString, Timer, TimerMode};

use super::*;
use crate::{BeamFixture, Scoreboard, Sports, SportsGameRow};

#[derive(Default)]
struct View {
    schedule: bool,
    leagues: Vec<SharedString>,
    league: SharedString,
    pending: Option<SharedString>,
    timer: Timer,
    control: String,
    index: usize,
    top: usize,
    pair: usize,
    expanded: Option<usize>,
    more_index: usize,
    page: usize,
    pages: usize,
    total: usize,
    cells: Vec<(usize, usize)>,
    wheel: f32,
}

thread_local! {
    static VIEW: RefCell<View> = RefCell::default();
}

pub(super) fn leave() {
    VIEW.with_borrow_mut(|v| {
        if !v.leagues.is_empty() { *v = View::default(); }
    });
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

fn date(day: &str, short: bool) -> String {
    let Ok(d) = NaiveDate::parse_from_str(day, "%A, %B %e, %Y") else { return day.into() };
    d.format(if short { "%b %-d" } else { "%A, %b %-d" }).to_string()
}

impl View {
    fn reset(&mut self) {
        self.index = 0;
        self.top = 0;
        self.pair = 0;
        self.page = 0;
        self.expanded = None;
    }

    fn fan_index(&self) -> usize {
        let selected = self.pending.as_ref().unwrap_or(&self.league);
        self.leagues.iter().position(|s| s.eq_ignore_ascii_case(selected)).unwrap_or(0)
    }

    fn filter(&mut self, labels: impl Iterator<Item = SharedString>, state: &BeamState) -> SharedString {
        self.leagues = vec![SharedString::default()];
        for s in labels {
            if !self.leagues.iter().any(|x| x.eq_ignore_ascii_case(&s)) { self.leagues.push(s); }
        }
        let i = self.fan_index();
        let mut names = self.leagues.clone();
        names[0] = "All".into();
        for name in names.iter_mut().skip(1) {
            let label = match name.to_ascii_lowercase().as_str() {
                "premier league" => "EPL",
                "efl championship" => "EFL",
                "women's college soccer" => "Soccer",
                "women's college volleyball" => "VB",
                "women's college basketball" => "NCAAW",
                "other events" => "Other",
                _ => continue,
            };
            *name = label.into();
        }
        state.set_leagues(model(names));
        state.set_league_index(i as i32);
        self.leagues.iter().find(|s| s.eq_ignore_ascii_case(&self.league)).cloned().unwrap_or_default()
    }

    fn board(&mut self, l: &LaptopWindow, state: &BeamState) {
        let sb = l.global::<Scoreboard>();
        let lists = [sb.get_live_cards(), sb.get_upcoming_cards(), sb.get_final_cards()];
        let league = self.filter(lists.iter().flat_map(|m| m.iter()).map(|g| g.league), state);
        let mut cards = Vec::new();
        let [live, later, done] = lists.map(|m| {
            let start = cards.len();
            cards.extend(m.iter().filter(|g| league.is_empty() || g.league.eq_ignore_ascii_case(&league)));
            cards.len() - start
        });
        self.total = cards.len();
        self.index = self.index.min(self.total.saturating_sub(1));
        self.top = self.top.min(self.index / 3).max((self.index / 3).saturating_sub(2));
        state.set_scores(model(cards.into_iter().skip(self.top * 3).take(9).collect()));
        state.set_sports_title(format!("{live} live").into());
        state.set_sports_note(format!("{later} later{}", if sb.get_is_today() { " today" } else { "" }).into());
        state.set_sports_count(format!("{done} final").into());
        let day = sb.get_day_label();
        state.set_sports_date(if sb.get_is_today() && day.contains(',') {
            format!("{}, {}", crate::words::TODAY, date(&day, true)).into()
        } else { date(&day, false).into() });
        self.scrollbar(state, self.top, self.total.div_ceil(3), 3);
    }

    fn scrollbar(&self, state: &BeamState, start: usize, n: usize, visible: usize) {
        state.set_sports_fraction((visible as f32 / n.max(1) as f32).min(1.));
        state.set_sports_offset(start as f32 / n.max(1) as f32);
    }

    fn schedule(&mut self, l: &LaptopWindow, state: &BeamState) {
        let games = l.global::<Sports>().get_games();
        let league = self.filter(games.iter().map(|g| g.league), state);
        let mut days: Vec<Vec<SportsGameRow>> = Vec::new();
        for g in games.iter().filter(|g| league.is_empty() || g.league.eq_ignore_ascii_case(&league)) {
            if days.last().is_none_or(|d| d[0].day != g.day) { days.push(vec![]); }
            days.last_mut().unwrap().push(g);
        }
        let n = days.len();
        let total = days.iter().map(Vec::len).sum::<usize>();
        state.set_sports_title(format!("{n} {}", if n == 1 { "day" } else { "days" }).into());
        state.set_sports_note(match days.as_slice() {
            [] => String::new(),
            [d] => date(&d[0].day, true),
            _ => format!("{} – {}", date(&days[0][0].day, true), date(&days[n-1][0].day, true)),
        }.into());
        state.set_sports_count(format!("{total} {}", if total == 1 { "game" } else { "games" }).into());
        self.pair = self.pair.min(n.saturating_sub(1) / 2);
        self.expanded = self.expanded.filter(|&i| i < n);
        state.set_expanded_day(self.expanded.is_some());
        let mut rows = Vec::new();
        let mut headings = Vec::new();
        if let Some(day) = self.expanded {
            let games = &days[day];
            self.pages = games.len().div_ceil(10);
            self.page = self.page.min(self.pages - 1);
            headings.push(date(&games[0].day, false).into());
            let first = self.page * 10;
            headings.push(format!("{}–{} of {}", first + 1, (first + 10).min(games.len()), games.len()).into());
            for (i, game) in games.iter().skip(first).take(10).enumerate() {
                rows.push(BeamFixture { game: game.clone(), column: (i / 5) as i32, row: (i % 5) as i32, more: 0 });
            }
            self.scrollbar(state, self.page, self.pages, 1);
        } else {
            self.pages = n.div_ceil(2);
            for (col, day) in days.iter().skip(self.pair * 2).take(2).enumerate() {
                headings.push(date(&day[0].day, false).into());
                for (i, game) in day.iter().take(5).enumerate() {
                    rows.push(BeamFixture { game: game.clone(), column: col as i32, row: i as i32, more: 0 });
                }
                if day.len() > 5 {
                    rows.push(BeamFixture { column: col as i32, row: 5, more: (day.len()-5) as i32, ..Default::default() });
                }
            }
            self.scrollbar(state, self.pair, self.pages, 1);
        }
        for row in &mut rows {
            let game = &mut row.game;
            game.time = game.time.trim_end_matches(" CT").replace("P.M.", "PM").replace("A.M.", "AM").into();
            game.matchup = game.matchup.replace(" vs ", " – ").into();
        }
        self.cells = rows.iter().map(|r| (r.column as usize, r.row as usize)).collect();
        self.total = rows.len();
        self.index = self.index.min(self.total.saturating_sub(1));
        state.set_fixtures(model(rows));
        state.set_headings(model(headings));
    }

    fn publish(&mut self, l: &LaptopWindow) {
        let state = l.global::<BeamState>();
        let schedule = l.global::<TvUi>().get_sports_tab() == "competitions";
        if self.schedule != schedule {
            self.schedule = schedule;
            self.reset();
        }
        if self.schedule { self.schedule(l, &state); } else { self.board(l, &state); }
        let focus = if tv_nav::dock_focused() { String::new() }
            else if !self.control.is_empty() { self.control.clone() }
            else if self.total == 0 { "retry".into() }
            else { format!("game:{}", self.index - self.top * 3) };
        state.set_focus_id(focus.into());
        tv_nav::set_focused_tile(l, self.index);
    }

    fn switch_id(&self) -> &'static str {
        if self.schedule { "competitions" } else { "scoreboard" }
    }

    fn advance(&mut self, down: bool) -> bool {
        if self.total == 0 { return false; }
        if !self.schedule {
            if down && self.index / 3 + 1 < self.total.div_ceil(3) {
                self.index = (self.index + 3).min(self.total - 1);
            } else if !down && self.index >= 3 {
                self.index -= 3;
            } else { return false; }
            return true;
        }
        let (col, row) = self.cells[self.index];
        if let Some(i) = self.cells.iter().position(|&(c, r)| c == col && if down { r == row + 1 } else { r + 1 == row }) {
            self.index = i;
            return true;
        }
        let page = if self.expanded.is_some() { &mut self.page } else { &mut self.pair };
        if down && *page + 1 < self.pages { *page += 1; }
        else if !down && *page > 0 { *page -= 1; }
        else { return false; }
        self.index = if down { 0 } else { usize::MAX };
        true
    }
}

pub(super) fn sync(l: &LaptopWindow) {
    tv_nav::sports_ensure_loaded(l);
    VIEW.with_borrow_mut(|v| v.publish(l));
}

fn select(l: &LaptopWindow, i: usize, immediate: bool) {
    VIEW.with_borrow_mut(|v| {
        let Some(label) = v.leagues.get(i).cloned() else { return };
        v.control = if immediate { String::new() } else { "fan".into() };
        v.timer.stop();
        if immediate {
            v.pending = None;
            if v.league != label { v.league = label; v.reset(); }
        } else {
            v.pending = Some(label);
            let weak = l.as_weak();
            v.timer.start(TimerMode::SingleShot, Duration::from_millis(250), move || {
                if let Some(l) = weak.upgrade() {
                    VIEW.with_borrow_mut(|v| {
                        if let Some(label) = v.pending.take() { v.league = label; v.reset(); }
                    });
                    sync(&l);
                }
            });
        }
    });
    sync(l);
}

pub(super) fn point(l: &LaptopWindow, id: &str, click: bool) {
    let state = l.global::<BeamState>();
    if !click && state.get_focus_id() == id { return; }
    if tv_nav::dock_focused() { tv_nav::leave_dock(l); }
    if let Some(i) = id.strip_prefix("league:").and_then(|s| s.parse().ok()) {
        if click || state.get_focus_id() != "fan" || state.get_league_index() as usize != i {
            select(l, i, click);
        }
        return;
    }
    let tv = l.global::<TvUi>();
    let sb = l.global::<Scoreboard>();
    let sp = l.global::<Sports>();
    let schedule = tv.get_sports_tab() == "competitions";
    VIEW.with_borrow_mut(|v| {
        v.timer.stop();
        v.pending = None;
        if let Some(i) = id.strip_prefix("game:").and_then(|s| s.parse::<usize>().ok()) {
            v.control.clear();
            v.index = i + v.top * 3;
        } else if id == "retry" { v.control.clear(); }
        else { v.control = id.into(); }
    });
    if click {
        match id {
            "scoreboard" | "competitions" => tv.set_sports_tab(id.into()),
            "prev" => sb.invoke_prev_day_clicked(),
            "next" => sb.invoke_next_day_clicked(),
            "retry" if schedule => sp.invoke_load(sp.get_schedule(), 0),
            "retry" => sb.invoke_refresh(),
            _ => if let Some(i) = id.strip_prefix("game:").and_then(|s| s.parse::<usize>().ok()) {
                if schedule {
                    if let Some(row) = state.get_fixtures().row_data(i) {
                        if row.more > 0 {
                            VIEW.with_borrow_mut(|v| {
                                v.more_index = i;
                                v.expanded = Some(v.pair * 2 + row.column as usize);
                                v.page = 0;
                                v.index = 5;
                            });
                        } else if !row.game.url.is_empty() {
                            sp.invoke_open_url(row.game.matchup, row.game.url);
                        }
                    }
                } else if let Some(g) = state.get_scores().row_data(i) && !g.game_url.is_empty() {
                    sb.invoke_open_url(format!("{} vs {}", g.away.full, g.home.full).into(), g.game_url);
                }
            }
        }
    }
    sync(l);
}

pub(super) fn key(l: &LaptopWindow, text: &str) -> Option<bool> {
    let id = l.global::<BeamState>().get_focus_id();
    if is_back(text) {
        let closed = VIEW.with_borrow_mut(|v| {
            if v.expanded.take().is_some() {
                v.control.clear();
                v.index = v.more_index;
                v.page = 0;
                return true;
            }
            false
        });
        if !closed { return Some(Beam.open_menu(l)); }
        sync(l);
        return Some(true);
    }
    if id == "fan" {
        let i = VIEW.with_borrow(View::fan_index);
        if is_ok(text) || decode_dir(text) == Some(Dir::Up) { select(l, i, true); }
        else {
            match decode_dir(text)? {
                Dir::Left => select(l, i.saturating_sub(1), false),
                Dir::Right => select(l, i + 1, false),
                Dir::Down => return Some(Beam.open_menu(l)),
                _ => {}
            }
        }
        return Some(true);
    }
    if is_ok(text) { point(l, &id, true); return Some(true); }
    let dir = decode_dir(text)?;
    VIEW.with_borrow_mut(|v| {
        let control = match (id.as_str(), dir) {
            ("scoreboard" | "competitions", Dir::Left) => "scoreboard",
            ("scoreboard" | "competitions", Dir::Right) => "competitions",
            ("scoreboard" | "competitions", Dir::Down) if !v.schedule => "prev",
            ("scoreboard" | "competitions", Dir::Down) => "",
            ("scoreboard" | "competitions", _) => return,
            ("prev" | "next", Dir::Up) => v.switch_id(),
            ("prev" | "next", Dir::Left) => "prev",
            ("prev" | "next", Dir::Right) => "next",
            ("prev" | "next", _) => "",
            (_, Dir::Up | Dir::Down) => {
                if v.advance(dir == Dir::Down) { return; }
                if dir == Dir::Up { v.switch_id() } else { "fan" }
            }
            (_, Dir::Left | Dir::Right) if v.schedule && v.total > 0 => {
                let (col, row) = v.cells[v.index];
                if col == 0 && dir == Dir::Left { "fan" } else {
                    let target = usize::from(dir == Dir::Right);
                    if let Some((i, _)) = v.cells.iter().enumerate().filter(|(_, (c, _))| *c == target)
                        .min_by_key(|(_, (_, r))| r.abs_diff(row)) { v.index = i; }
                    return;
                }
            }
            (_, Dir::Left) if v.index % 3 == 0 => "fan",
            (_, Dir::Left) => { v.index -= 1; return; }
            (_, Dir::Right) => {
                if v.index % 3 < 2 && v.index + 1 < v.total { v.index += 1; }
                return;
            }
        };
        v.control = control.into();
    });
    sync(l);
    Some(true)
}

pub(super) fn wheel(l: &LaptopWindow, delta: f32) -> bool {
    if tv_nav::dock_focused() { return false; }
    let moved = VIEW.with_borrow_mut(|v| {
        if delta * v.wheel < 0. { v.wheel = 0.; }
        v.wheel += delta;
        if v.wheel.abs() < 40. { return false; }
        v.wheel = 0.;
        v.control.clear();
        v.advance(delta < 0.)
    });
    if moved { sync(l); }
    true
}
