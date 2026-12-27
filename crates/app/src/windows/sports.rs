//! Sports (docs/windows/windows-build-spec.md §5.10): up to three games in large windows, the others in
//! groups below them, and a page for one game. The Scoreboard groups them by how far they are,
//! Competitions has the ones of today.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::time::{Duration, Instant};

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::America::Chicago;
use chrono_tz::Tz;
use slint::{Color, ComponentHandle, Image};
use tvdash_core::config::ClockFormat;
use tvdash_core::models::{ScoreboardGame, ScoreboardPage, SportsEventsPage};
use tvdash_events::format::{college_abbreviation, league_short_name};

use super::View;
use super::pages::target;
use crate::bridge::sports_pages as data;
use crate::focus::Dir;
use crate::model::update;
use crate::nav::Target;
use crate::scoreboard_view::{CardView, Emphasis, GroupKind, SideView, StatusTone, build_view};
use crate::tint::hsl;
use crate::{
    LaptopWindow, Scoreboard, Sports, SportsSettings, TvUi, WindowsButtonItem, WindowsGameItem, WindowsHeadingItem, WindowsPeriodItem,
    WindowsState, words,
};

/// Games in large windows, at most.
const LARGE: usize = 3;
/// Games in a row of the panel, and from one to the next.
const COLS: usize = 7;
const COL_W: f32 = 234.8;
const ROW_H: f32 = 132.0;
const CARD_W: f32 = 221.0;
const CARD_H: f32 = 118.0;
/// The panel's content: its first heading, a heading's height, and where the last row ends.
const TOP: f32 = 542.0;
const HEADING_H: f32 = 35.0;
const BOTTOM: f32 = 1026.0;
/// Width for the league buttons, beside the others.
const SCORES_ROOM: f32 = 940.0;
const SCHEDULE_ROOM: f32 = 1270.0;
/// Opening the page asks again when the data is older than this.
const SCORES_AGE: Duration = Duration::from_secs(60);
const SCHEDULE_AGE: Duration = Duration::from_secs(300);
/// And for the number of live games in the nav, while another page is open.
const NAV_AGE: Duration = Duration::from_secs(600);

struct Game {
    item: WindowsGameItem,
    /// What its own page says instead of the short status.
    status: String,
    /// The period, and the points of both teams.
    periods: Vec<[String; 3]>,
    /// The buttons on its page, and what the browser calls it.
    links: Vec<(&'static str, String)>,
    name: String,
    /// The teams' logos.
    logos: [Option<String>; 2],
    /// When it starts, if that's known.
    starts: Option<i64>,
}

struct Group {
    title: String,
    /// When the first ones are in the large windows.
    rest: String,
    /// They ended.
    over: bool,
    games: Vec<Game>,
}

/// A row of the panel.
struct Row {
    y: f32,
    /// Below its group's heading.
    first: bool,
    games: Range<usize>,
}

#[derive(Default)]
struct State {
    /// Competitions, not the Scoreboard.
    comps: bool,
    /// The large ones first.
    games: Vec<Game>,
    large: usize,
    rows: Vec<Row>,
    headings: Vec<(String, f32)>,
    /// Where the last row ends.
    end: f32,
    scroll: f32,
    /// The game last focused.
    sel: String,
    /// The game with its own page open.
    open: Option<String>,
    /// The buttons on that page.
    links: Vec<(&'static str, String)>,
    /// The leagues, All first. They're shown a set at a time when they don't fit.
    leagues: Vec<(String, String)>,
    league: String,
    set: Option<usize>,
    /// The page is on screen, or one of its games is.
    here: bool,
    /// When the scores and the schedule were last asked for.
    asked: [Option<Instant>; 2],
    /// A game is on, and when the next one starts.
    live: bool,
    next: Option<i64>,
}

thread_local! {
    static S: RefCell<State> = RefCell::default();
}

impl State {
    /// Give every game its place.
    fn lay_out(&mut self, groups: Vec<Group>) {
        let before = self.at().map(|i| self.games[i].item.y);
        self.games.clear();
        self.rows.clear();
        self.headings.clear();
        self.large = 0;
        let mut y = TOP;
        for (g, group) in groups.into_iter().enumerate() {
            let total = group.games.len();
            let mut games = group.games.into_iter();
            if g == 0 {
                self.games.extend(games.by_ref().take(LARGE));
                self.large = self.games.len();
                let w = self.large_w();
                for (i, game) in self.games.iter_mut().enumerate() {
                    (game.item.x, game.item.y) = (144.0 + i as f32 * (w + 20.0), 210.0);
                }
            }
            let left = games.len();
            if left == 0 {
                continue;
            }
            let title = if left < total { group.rest } else { group.title };
            self.headings.push((format!("{title} · {left}"), y));
            y += HEADING_H;
            for (i, mut game) in games.enumerate() {
                let (row, col) = (i / COLS, i % COLS);
                let n = self.games.len();
                game.item.x = 145.0 + col as f32 * COL_W;
                game.item.y = y + row as f32 * ROW_H;
                match self.rows.last_mut().filter(|_| col > 0) {
                    Some(r) => r.games.end = n + 1,
                    None => self.rows.push(Row { y: game.item.y, first: row == 0, games: n..n + 1 }),
                }
                self.games.push(game);
            }
            y += ((left - 1) / COLS) as f32 * ROW_H + CARD_H + 7.0;
        }
        self.end = y - 7.0;

        if self.at().is_none() {
            self.sel = self.games.first().map(|g| g.item.id.to_string()).unwrap_or_default();
            self.scroll = 0.0;
        }
        self.scroll = self.scroll.min(self.last_scroll());
        // A game that started or ended is somewhere else now.
        if self.at().map(|i| self.games[i].item.y) != before {
            self.reveal();
        }
    }

    fn large_w(&self) -> f32 {
        let n = self.large.max(1) as f32;
        (1632.0 - 20.0 * (n - 1.0)) / n
    }

    /// The game last focused.
    fn at(&self) -> Option<usize> {
        self.games.iter().position(|g| g.item.id == self.sel.as_str())
    }

    fn center(&self, i: usize) -> f32 {
        let w = if i < self.large { self.large_w() } else { CARD_W };
        self.games[i].item.x + w / 2.0
    }

    fn last_scroll(&self) -> f32 {
        (self.end - BOTTOM).max(0.0)
    }

    /// Scroll no further than needed to see the game last focused, and the heading right above it.
    fn reveal(&mut self) {
        let Some(row) = self.at().and_then(|i| self.rows.iter().find(|r| r.games.contains(&i))) else { return };
        let top = if row.first { row.y - HEADING_H } else { row.y - 4.0 };
        self.scroll = self.scroll.max(row.y + CARD_H - BOTTOM).min(top - TOP).max(0.0);
    }

    /// The buttons over the games, from left to right, before the leagues.
    fn header(&self) -> &'static [&'static str] {
        static ALL: [&str; 6] = ["tab:scoreboard", "tab:competitions", "day:prev", "day:today", "day:next", "refresh"];
        if self.comps { &ALL[..2] } else { &ALL }
    }

    /// The sets the leagues come in, and the one on screen: with the selected league, until More was used.
    fn league_sets(&self) -> (Vec<Vec<usize>>, usize) {
        let sets = sets(&self.leagues, if self.comps { SCHEDULE_ROOM } else { SCORES_ROOM });
        let with = || sets.iter().position(|s| s.iter().any(|&i| self.leagues[i].0 == self.league)).unwrap_or(0);
        let on = self.set.unwrap_or_else(with) % sets.len().max(1);
        (sets, on)
    }

    /// The leagues on screen, and whether there are others.
    fn shown_leagues(&self) -> (Vec<&(String, String)>, bool) {
        let (sets, on) = self.league_sets();
        (sets.get(on).into_iter().flatten().map(|&i| &self.leagues[i]).collect(), sets.len() > 1)
    }

    fn header_ids(&self) -> Vec<String> {
        let (leagues, more) = self.shown_leagues();
        let left = self.header().iter().map(|id| (*id).to_owned());
        left.chain(leagues.iter().map(|(v, _)| format!("league:{v}"))).chain(more.then(|| "more".to_owned())).collect()
    }

    fn tab(&self) -> &'static str {
        if self.comps { "tab:competitions" } else { "tab:scoreboard" }
    }

    /// Where an arrow goes. `None`: nowhere on the page.
    fn step(&self, id: &str, dir: Dir) -> Option<String> {
        let header = self.header_ids();
        if let Some(i) = header.iter().position(|h| h == id) {
            return match dir {
                Dir::Left => i.checked_sub(1).map(|i| header[i].clone()),
                Dir::Right => header.get(i + 1).cloned(),
                Dir::Down => {
                    let large = self.at().filter(|i| *i < self.large).unwrap_or(0);
                    self.games.get(large).map(|g| g.item.id.to_string())
                }
                Dir::Up => None,
            };
        }
        let at = self.games.iter().position(|g| g.item.id == id)?;
        let lines: Vec<Range<usize>> = std::iter::once(0..self.large).chain(self.rows.iter().map(|r| r.games.clone())).collect();
        let on = lines.iter().position(|l| l.contains(&at))?;
        let to = match dir {
            Dir::Left => (at > lines[on].start).then(|| at - 1),
            Dir::Right => (at + 1 < lines[on].end).then_some(at + 1),
            Dir::Up | Dir::Down => {
                let line = if dir == Dir::Up { on.checked_sub(1) } else { Some(on + 1) };
                let off = |i: &usize| (self.center(*i) - self.center(at)).abs();
                line.and_then(|l| lines.get(l)).and_then(|l| l.clone().min_by(|a, b| off(a).total_cmp(&off(b))))
            }
        };
        to.map(|i| self.games[i].item.id.to_string()).or_else(|| {
            // Up from the right half to the leagues, else to the tabs. Both on the selected one.
            let league = format!("league:{}", self.league);
            let right = self.center(at) > 960.0 && header.contains(&league);
            (dir == Dir::Up).then(|| if right { league } else { self.tab().to_owned() })
        })
    }

    /// Where an arrow goes on the page of a game: its buttons are below it, and Back is above.
    fn game_step(&self, id: &str, dir: Dir) -> Option<String> {
        let button = |i: usize| self.links.get(i).map(|_| format!("open:{i}"));
        let at = id.strip_prefix("open:").and_then(|n| n.parse::<usize>().ok());
        match (at, dir) {
            (None, Dir::Down) => button(0),
            (Some(i), Dir::Left) => i.checked_sub(1).and_then(button),
            (Some(i), Dir::Right) => button(i + 1),
            (Some(_), Dir::Up) => Some("back".to_owned()),
            _ => None,
        }
    }
}

/// The leagues in as many sets as they need to fit in `room`, by number. All is in each of them.
fn sets(leagues: &[(String, String)], room: f32) -> Vec<Vec<usize>> {
    const GAP: f32 = 8.0;
    // A bit more than they are in Inter 600 at 18 px.
    let width = |label: &str| 26.0 + label.chars().map(|c| if c.is_lowercase() || c == ' ' { 10.0 } else { 12.6 }).sum::<f32>() + GAP;
    let all: f32 = leagues.iter().map(|(_, l)| width(l)).sum();
    if all - GAP <= room {
        return if leagues.is_empty() { Vec::new() } else { vec![(0..leagues.len()).collect()] };
    }
    let start = width(&leagues[0].1) + width(MORE) - GAP;
    let mut out = vec![vec![0]];
    let mut x = start;
    for (i, (_, label)) in leagues.iter().enumerate().skip(1) {
        let w = width(label);
        if x + w > room && out.last().is_some_and(|s| s.len() > 1) {
            out.push(vec![0]);
            x = start;
        }
        if let Some(set) = out.last_mut() {
            set.push(i);
        }
        x += w;
    }
    out
}

const MORE: &str = "More ›";

// ---- Where focus is ----

pub(super) fn has(view: View) -> bool {
    matches!(view, View::Sports | View::Game)
}

pub(super) fn view() -> View {
    if S.with_borrow(|s| s.open.is_some()) { View::Game } else { View::Sports }
}

/// The page is on screen. Coming from another section it starts on Competitions, and
/// both tabs on today with all leagues.
pub(super) fn entered(laptop: &LaptopWindow) {
    if S.with_borrow_mut(|s| std::mem::replace(&mut s.here, true)) {
        return;
    }
    start_over();
    laptop.global::<TvUi>().set_sports_tab("competitions".into());
    let sp = laptop.global::<Sports>();
    if sp.get_schedule().is_empty() {
        ask(laptop);
    } else {
        load_schedule(laptop, "");
    }
    let sb = laptop.global::<Scoreboard>();
    if !sb.get_is_today() || !sb.get_show().is_empty() {
        load_scores(laptop, "", "");
    }
}

/// Another section is open.
pub(super) fn leave() {
    S.with_borrow_mut(|s| (s.here, s.open) = (false, None));
}

fn start_over() {
    S.with_borrow_mut(|s| {
        s.sel.clear();
        (s.scroll, s.set) = (0.0, None);
    });
}

/// The arrows go by name, not by place.
pub(super) fn targets(view: View) -> Vec<Target> {
    let ids: Vec<String> = S.with_borrow(|s| {
        if view == View::Game {
            return std::iter::once("back".to_owned()).chain((0..s.links.len()).map(|i| format!("open:{i}"))).collect();
        }
        s.header_ids().into_iter().chain(s.games.iter().map(|g| g.item.id.to_string())).collect()
    });
    ids.into_iter().map(|id| target(id, 0.0, 0.0, 1.0, 1.0)).collect()
}

/// Where a page that was just opened starts.
pub(super) fn start(view: View) -> String {
    S.with_borrow(|s| match view {
        View::Game if s.links.is_empty() => "back".to_owned(),
        View::Game => "open:0".to_owned(),
        _ if s.games.is_empty() => s.tab().to_owned(),
        _ => s.sel.clone(),
    })
}

/// Where an arrow goes. `None`: nowhere on the page.
pub(super) fn step(view: View, id: &str, dir: Dir) -> Option<String> {
    S.with_borrow_mut(|s| {
        if view == View::Game {
            return s.game_step(id, dir);
        }
        let to = s.step(id, dir)?;
        if to.starts_with("game:") {
            s.sel.clone_from(&to);
            s.reveal();
        }
        Some(to)
    })
}

/// The wheel scrolls the panel, and focus stays.
pub(super) fn wheel(laptop: &LaptopWindow, view: View, down: bool) {
    if view == View::Sports {
        let scroll = S.with_borrow_mut(|s| {
            s.scroll = (s.scroll + if down { ROW_H } else { -ROW_H }).min(s.last_scroll()).max(0.0);
            s.scroll
        });
        laptop.global::<WindowsState>().set_sp_scroll(scroll);
    }
}

// ---- Loading ----

fn competitions(laptop: &LaptopWindow) -> bool {
    laptop.global::<TvUi>().get_sports_tab() == "competitions"
}

fn load_scores(laptop: &LaptopWindow, day: &str, league: &str) {
    S.with_borrow_mut(|s| s.asked[0] = Some(Instant::now()));
    laptop.global::<Scoreboard>().invoke_load(day.into(), league.into(), false);
}

fn load_schedule(laptop: &LaptopWindow, league: &str) {
    S.with_borrow_mut(|s| s.asked[1] = Some(Instant::now()));
    laptop.global::<Sports>().invoke_load(league.into(), 0);
}

/// The day on screen. Today is "", or it would stay on yesterday after midnight.
fn day(laptop: &LaptopWindow) -> String {
    let sb = laptop.global::<Scoreboard>();
    if sb.get_is_today() { String::new() } else { sb.get_day().into() }
}

/// Load the open tab, unless that was just done. After an error, always try again.
fn ask(laptop: &LaptopWindow) {
    let old = |slot: usize, age: Duration| S.with_borrow(|s| s.asked[slot].is_none_or(|t| t.elapsed() >= age));
    if competitions(laptop) {
        let sp = laptop.global::<Sports>();
        if !sp.get_loading() && (old(1, SCHEDULE_AGE) || !sp.get_error().is_empty()) {
            load_schedule(laptop, &sp.get_schedule());
        }
    } else {
        let sb = laptop.global::<Scoreboard>();
        if !sb.get_loading() && (old(0, SCORES_AGE) || !sb.get_error().is_empty()) {
            load_scores(laptop, &day(laptop), &sb.get_show());
        }
    }
}

/// Every minute: the scores while a game is on or should have started. On Competitions and
/// other pages less often, for the number of live games in the nav.
pub(super) fn on_minute(laptop: &LaptopWindow) {
    let sb = laptop.global::<Scoreboard>();
    if sb.get_loading() || !laptop.global::<SportsSettings>().get_tab_visible() {
        return;
    }
    let now = Utc::now().timestamp();
    let (here, due, old) = S.with_borrow(|s| {
        let due = s.live || s.next.is_some_and(|t| t <= now);
        (s.here, due, s.asked[0].is_none_or(|t| t.elapsed() >= NAV_AGE))
    });
    if !here {
        if old {
            load_scores(laptop, "", "");
        }
    } else if sb.get_is_today() && if competitions(laptop) { old } else { due } {
        load_scores(laptop, "", &sb.get_show());
    }
}

// ---- What the pages show ----

type Logos = HashMap<String, Image>;

/// One team in a game's item.
struct Side {
    name: String,
    initials: String,
    logo: Option<String>,
    score: String,
    weight: i32,
}

fn game(id: &str, status: String, league: String, place: String, [away, home]: [Side; 2], logos: &Logos) -> WindowsGameItem {
    let logo = |s: &Side| s.logo.as_ref().and_then(|u| logos.get(u)).cloned();
    let (away_logo, home_logo) = (logo(&away), logo(&home));
    WindowsGameItem {
        id: format!("game:{id}").into(),
        status: status.into(),
        league: league.into(),
        place: place.into(),
        away: away.name.into(),
        away_initials: away.initials.into(),
        away_has_logo: away_logo.is_some(),
        away_logo: away_logo.unwrap_or_default(),
        away_score: away.score.into(),
        away_weight: away.weight,
        home: home.name.into(),
        home_initials: home.initials.into(),
        home_has_logo: home_logo.is_some(),
        home_logo: home_logo.unwrap_or_default(),
        home_score: home.score.into(),
        home_weight: home.weight,
        ..Default::default()
    }
}

fn scoreboard(p: &ScoreboardPage, now: DateTime<Tz>, clock: ClockFormat, logos: &Logos) -> Vec<Group> {
    // Top 25 comes with the week's games too. Only those of the day on screen are shown, each once.
    let of_day = p.groups.iter().filter(|g| !g.title.starts_with("Upcoming ranked"));
    let raw: HashMap<&str, &ScoreboardGame> = of_day.flat_map(|g| &g.games).map(|g| (g.event_id.as_str(), g)).collect();
    let mut seen = HashSet::new();
    // The games are the ones of the league already.
    let groups = build_view(p, "", now, clock).groups.into_iter().map(|group| {
        let scored = matches!(group.kind, GroupKind::Live | GroupKind::Final);
        let mut games = Vec::new();
        for c in group.cards {
            let Some(g) = raw.get(c.event_id.as_str()).filter(|_| seen.insert(c.event_id.clone())) else { continue };
            games.push(score(c, g, scored, clock, logos));
        }
        Group { rest: format!("More {}", group.title.to_lowercase()), title: group.title, over: matches!(group.kind, GroupKind::Final | GroupKind::Postponed), games }
    });
    groups.filter(|g| !g.games.is_empty()).collect()
}

/// How many games there are today. 0 until the schedule loaded.
pub(super) fn today() -> usize {
    let today = Utc::now().with_timezone(&Chicago).date_naive();
    let events = data::data().and_then(|d| d.events);
    let ids = events.iter().flat_map(data::fixtures).filter(|f| f.date == today).map(|f| f.game.id);
    ids.collect::<HashSet<_>>().len()
}

/// The games that are on, and then the next ones today. `None` while the state is busy.
pub(super) fn next_up(limit: usize) -> Option<Vec<WindowsGameItem>> {
    let d = data::data()?;
    let now = Utc::now().with_timezone(&Chicago);
    // The Scoreboard may be on another day.
    let board = d.board.as_ref().filter(|p| p.is_today);
    let games: Vec<WindowsGameItem> = match board {
        Some(p) => {
            let groups = scoreboard(p, now, d.clock, &d.logos).into_iter().filter(|g| !g.over);
            groups.flat_map(|g| g.games).map(|g| g.item).collect()
        }
        // Without scores: what hasn't started. Those without a time come last.
        None => {
            let groups = d.events.iter().flat_map(|p| schedule(p, now.date_naive(), d.clock, &d.logos));
            groups.flat_map(|g| g.games).filter(|g| g.starts.is_none_or(|t| t >= now.timestamp())).map(|g| g.item).collect()
        }
    };
    Some(games.into_iter().take(limit).collect())
}

fn score(c: CardView, g: &ScoreboardGame, scored: bool, clock: ClockFormat, logos: &Logos) -> Game {
    let status = if c.tone == StatusTone::Upcoming { data::start_text(g.starts_at_utc.filter(|_| !g.time_tbd), clock) } else { c.status.clone() };
    let periods = c.period_labels.iter().zip(c.away.periods.iter().zip(&c.home.periods));
    let periods = periods.map(|(p, (a, h))| [p.clone(), a.clone(), h.clone()]).collect();
    let name = format!("{} {} {}", g.away_name, if g.neutral_site { "vs" } else { "at" }, g.home_name);
    let urls = [c.away.logo_url.clone(), c.home.logo_url.clone()];
    let side = |s: SideView| Side {
        name: if s.rank.is_empty() { s.full } else { format!("{} {}", s.rank, s.full) },
        initials: s.initials,
        logo: s.logo_url,
        score: if scored { s.total } else { String::new() },
        weight: match s.emphasis {
            Emphasis::Lead => 700,
            Emphasis::Trail => 400,
            Emphasis::Even => 600,
        },
    };
    let mut item = game(&c.event_id, status, league_short_name(&g.league), c.meta, [side(c.away), side(c.home)], logos);
    item.live = c.tone == StatusTone::Live;
    let links = g.source_url.clone().filter(|u| !u.is_empty()).map(|u| ("Open game", u));
    Game { item, status: c.status, periods, links: links.into_iter().collect(), name, logos: urls, starts: g.starts_at_utc.filter(|_| !g.time_tbd) }
}

/// Today's games, by time. Those on other days stay out.
fn schedule(p: &SportsEventsPage, today: NaiveDate, clock: ClockFormat, logos: &Logos) -> Vec<Group> {
    let mut fixtures = data::fixtures(p);
    fixtures.retain(|f| f.date == today);
    fixtures.sort_by_key(|f| f.game.starts_at_utc.filter(|_| !f.game.is_tbd).unwrap_or(i64::MAX));
    let mut seen = HashSet::new();
    let mut games = Vec::new();
    for data::Fixture { league, game: g, .. } in fixtures {
        if !seen.insert(g.id) {
            continue;
        }
        let side = |name: &str, initials: &str, logo: &Option<String>| Side {
            name: name.to_owned(),
            initials: initials.to_owned(),
            logo: logo.clone(),
            score: String::new(),
            weight: 600,
        };
        let time = data::fixture_time(&g, clock);
        let teams = [side(&g.away_name, &g.away_initials, &g.away_logo_url), side(&g.home_name, &g.home_initials, &g.home_logo_url)];
        let league = college_abbreviation(&league).map_or(league, str::to_owned);
        games.push(Game {
            status: format!("{} · {time}", words::TODAY),
            item: game(&g.id.to_string(), time, league, data::join(&[&g.city, &g.venue, &g.tv]), teams, logos),
            periods: Vec::new(),
            links: data::links(&g),
            name: data::matchup(&g),
            starts: g.starts_at_utc.filter(|_| !g.is_tbd),
            logos: [g.away_logo_url, g.home_logo_url],
        });
    }
    if games.is_empty() {
        return Vec::new();
    }
    vec![Group { title: words::TODAY.to_owned(), rest: "More today".to_owned(), over: false, games }]
}

/// All, then the leagues from A to Z.
fn league_buttons<'a>(choices: impl Iterator<Item = (&'a String, &'a String)>) -> Vec<(String, String)> {
    let mut out: Vec<_> = choices.map(|(value, label)| (value.clone(), data::chip_label(value, label))).collect();
    out.sort_by_key(|(value, label)| (!value.is_empty(), label.to_lowercase()));
    out
}

/// A team's color: the hue of its logo, or a neutral one.
fn tone(url: Option<&String>, logos: &Logos) -> Color {
    let hue = url.and_then(|u| Some(data::team_hue(u, logos.get(u)?))).filter(|h| h.saturation >= 0.08);
    hue.map_or(Color::from_rgb_u8(0x22, 0x30, 0x4A), |h| hsl(h.degrees, 0.35 + 0.45 * h.saturation, 0.27))
}

/// Fill the page. Keeps what's there while the app state is busy.
pub(super) fn fill(laptop: &LaptopWindow, view: View) {
    let ws = laptop.global::<WindowsState>();
    ws.set_sp_game_open(view == View::Game);
    let Some(d) = data::data() else { return };
    let now = Utc::now().with_timezone(&Chicago);
    let comps = competitions(laptop);
    S.with_borrow_mut(|s| {
        s.comps = comps;
        let games = || d.board.iter().flat_map(|p| &p.groups).flat_map(|g| &g.games);
        s.live = games().any(|g| g.status == "live");
        s.next = games().filter(|g| data::is_upcoming(g) && !g.time_tbd).filter_map(|g| g.starts_at_utc).min();

        let (groups, leagues, league) = if comps {
            let p = d.events.as_ref();
            (
                p.map(|p| schedule(p, now.date_naive(), d.clock, &d.logos)),
                league_buttons(p.iter().flat_map(|p| &p.choices).map(|c| (&c.value, &c.label))),
                p.map(|p| p.schedule.clone()),
            )
        } else {
            let p = d.board.as_ref();
            (
                p.map(|p| scoreboard(p, now, d.clock, &d.logos)),
                league_buttons(p.iter().flat_map(|p| &p.choices).map(|c| (&c.value, &c.label))),
                p.map(|p| p.show.clone()),
            )
        };
        s.leagues = leagues;
        s.league = league.unwrap_or_default();
        s.lay_out(groups.unwrap_or_default());

        let date = d.board.as_ref().and_then(|p| NaiveDate::parse_from_str(&p.day, "%Y-%m-%d").ok());
        ws.set_sp_day(date.map_or(words::TODAY.to_owned(), |d| d.format("%a, %b %-d").to_string()).into());
        publish(s, &ws);

        // Its page stays as it was when the game isn't there any more.
        let open = s.open.as_ref().and_then(|id| s.games.iter().find(|g| g.item.id == id.as_str()));
        if let Some(g) = open {
            ws.set_sp_game(WindowsGameItem { status: g.status.as_str().into(), ..g.item.clone() });
            update(ws.get_sp_game_periods(), periods(0, g), |m| ws.set_sp_game_periods(m));
            let buttons = g.links.iter().enumerate();
            let buttons = buttons.map(|(i, (label, _))| WindowsButtonItem { id: format!("open:{i}").into(), label: (*label).into() });
            update(ws.get_sp_game_buttons(), buttons.collect(), |m| ws.set_sp_game_buttons(m));
            s.links.clone_from(&g.links);
        }
        let shown = open.or_else(|| s.at().map(|i| &s.games[i]));
        glow(&ws, shown, &d.logos);
    });
}

fn glow(ws: &WindowsState, game: Option<&Game>, logos: &Logos) {
    let [away, home] = [0, 1].map(|i| tone(game.and_then(|g| g.logos[i].as_ref()), logos));
    ws.set_sp_away_tone(away);
    ws.set_sp_home_tone(home);
}

fn periods(at: usize, g: &Game) -> Vec<WindowsPeriodItem> {
    let n = g.periods.len();
    let item = |(i, [label, away, home]): (usize, &[String; 3])| WindowsPeriodItem {
        game: at as i32,
        from_end: (n - 1 - i) as i32,
        label: label.as_str().into(),
        away: away.as_str().into(),
        home: home.as_str().into(),
    };
    g.periods.iter().enumerate().map(item).collect()
}

fn publish(s: &State, ws: &WindowsState) {
    let (large, small) = s.games.split_at(s.large);
    let items = |games: &[Game]| games.iter().map(|g| g.item.clone()).collect::<Vec<_>>();
    update(ws.get_sp_large(), items(large), |m| ws.set_sp_large(m));
    update(ws.get_sp_cards(), items(small), |m| ws.set_sp_cards(m));
    // Three windows have no room for them.
    let points = large.iter().enumerate().filter(|_| s.large < LARGE).flat_map(|(i, g)| periods(i, g));
    update(ws.get_sp_periods(), points.collect(), |m| ws.set_sp_periods(m));
    let headings = s.headings.iter().map(|(label, y)| WindowsHeadingItem { label: label.as_str().into(), y: *y });
    update(ws.get_sp_headings(), headings.collect(), |m| ws.set_sp_headings(m));
    let (leagues, more) = s.shown_leagues();
    let leagues = leagues.into_iter().map(|(v, l)| WindowsButtonItem { id: format!("league:{v}").into(), label: l.as_str().into() });
    let more = more.then(|| WindowsButtonItem { id: "more".into(), label: MORE.into() });
    update(ws.get_sp_leagues(), leagues.chain(more).collect(), |m| ws.set_sp_leagues(m));
    ws.set_sp_league(format!("league:{}", s.league).into());
}

/// The page follows the game in focus, or the one that last had it.
pub(super) fn show(laptop: &LaptopWindow, view: View, focused: Option<&str>) {
    if view == View::Game {
        return;
    }
    let moved = S.with_borrow_mut(|s| {
        laptop.global::<WindowsState>().set_sp_scroll(s.scroll);
        let id = focused.filter(|id| id.starts_with("game:") && *id != s.sel)?;
        s.sel = id.to_owned();
        Some(())
    });
    if moved.is_some()
        && let Some(d) = data::data()
    {
        S.with_borrow(|s| glow(&laptop.global::<WindowsState>(), s.at().map(|i| &s.games[i]), &d.logos));
    }
}

// ---- OK ----

/// OK or a click on `id`. Returns what gets focus then, if the page itself can't tell.
pub(super) fn activate(laptop: &LaptopWindow, id: &str) -> Option<String> {
    let sb = laptop.global::<Scoreboard>();
    let (what, key) = id.split_once(':').unwrap_or((id, ""));
    match what {
        "tab" => {
            laptop.global::<TvUi>().set_sports_tab(key.into());
            start_over();
            ask(laptop);
        }
        "day" => {
            let day = match key {
                "prev" => sb.get_prev_day(),
                "next" => sb.get_next_day(),
                _ => Default::default(),
            };
            if key == "today" || !day.is_empty() {
                load_scores(laptop, &day, &sb.get_show());
            }
        }
        "refresh" => load_scores(laptop, &day(laptop), &sb.get_show()),
        "league" if competitions(laptop) => load_schedule(laptop, key),
        "league" => load_scores(laptop, &day(laptop), key),
        "more" => S.with_borrow_mut(|s| {
            let (sets, on) = s.league_sets();
            s.set = Some((on + 1) % sets.len().max(1));
        }),
        "game" => {
            return S.with_borrow_mut(|s| {
                let i = s.games.iter().position(|g| g.item.id == id)?;
                let g = &s.games[i];
                // Its page grows out of the card.
                let (h, scroll) = if i < s.large { (290.0, 0.0) } else { (CARD_H, s.scroll) };
                let ws = laptop.global::<WindowsState>();
                ws.set_sp_from_x(s.center(i));
                ws.set_sp_from_y(g.item.y + h / 2.0 - scroll);
                let to = if g.links.is_empty() { "back" } else { "open:0" };
                s.links = g.links.clone();
                s.sel = id.to_owned();
                s.open = Some(id.to_owned());
                Some(to.to_owned())
            });
        }
        "back" => return S.with_borrow_mut(|s| s.open.take()),
        "open" => {
            let link = S.with_borrow(|s| {
                let g = s.games.iter().find(|g| Some(g.item.id.as_str()) == s.open.as_deref());
                let (_, url) = s.links.get(key.parse::<usize>().ok()?)?;
                Some((g.map(|g| g.name.clone()).unwrap_or_else(|| words::SPORTS.to_owned()), url.clone()))
            });
            if let Some((name, url)) = link {
                sb.invoke_open_url(name.into(), url.into());
            }
        }
        _ => debug_assert!(false, "nothing for {id}"),
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page_of(counts: &[usize]) -> State {
        let mut n = 0;
        let groups = counts.iter().map(|&count| Group {
            title: "Group".into(),
            rest: "More".into(),
            over: false,
            games: (0..count)
                .map(|_| {
                    n += 1;
                    Game {
                        item: WindowsGameItem { id: format!("game:{n}").into(), ..Default::default() },
                        status: String::new(),
                        periods: Vec::new(),
                        links: Vec::new(),
                        name: String::new(),
                        logos: [None, None],
                        starts: None,
                    }
                })
                .collect(),
        });
        let groups = groups.collect();
        let mut s = State { leagues: leagues(4), ..Default::default() };
        s.lay_out(groups);
        s
    }

    fn leagues(n: usize) -> Vec<(String, String)> {
        let names = ["All", "EFL", "EPL", "MLB", "MLS", "NBA", "NCAA SOC", "NCAA VB", "NCAAF", "NCAAM", "NFL", "NHL", "NWSL", "Top 25", "WNBA"];
        names[..n].iter().map(|l| (if *l == "All" { String::new() } else { (*l).to_owned() }, (*l).to_owned())).collect()
    }

    fn headings(s: &State) -> Vec<&str> {
        s.headings.iter().map(|(h, _)| h.as_str()).collect()
    }

    /// Every button and game can be reached from the first one, and is on screen then.
    fn check(s: &mut State) {
        let ids: Vec<String> = s.header_ids().into_iter().chain(s.games.iter().map(|g| g.item.id.to_string())).collect();
        let mut seen: HashSet<String> = HashSet::new();
        let mut todo = vec![ids[0].clone()];
        while let Some(id) = todo.pop() {
            if !seen.insert(id.clone()) {
                continue;
            }
            if id.starts_with("game:") {
                s.sel.clone_from(&id);
                s.reveal();
                let i = s.at().unwrap();
                let y = s.games[i].item.y - if i < s.large { 0.0 } else { s.scroll };
                assert!(i < s.large || (y >= TOP && y + CARD_H <= BOTTOM), "{id} is at {y}");
            }
            todo.extend([Dir::Up, Dir::Down, Dir::Left, Dir::Right].into_iter().filter_map(|d| s.step(&id, d)));
        }
        assert_eq!(seen.len(), ids.len());
    }

    #[test]
    fn large_windows() {
        // The first group has the live games, if there are any.
        for (counts, large, left) in [
            (vec![], 0, vec![]),
            (vec![1, 5, 7], 1, vec!["Group · 5", "Group · 7"]),
            (vec![3, 5], 3, vec!["Group · 5"]),
            (vec![6, 5], 3, vec!["More · 3", "Group · 5"]),
            (vec![2], 2, vec![]),
        ] {
            let mut s = page_of(&counts);
            assert_eq!((s.large, headings(&s)), (large, left), "{counts:?}");
            check(&mut s);
        }
        let s = page_of(&[2, 5, 7]);
        assert_eq!((s.large_w(), s.games[1].item.x), (806.0, 970.0));
        // Where the board has them.
        assert_eq!((s.rows[0].y, s.rows[1].y, s.last_scroll()), (577.0, 737.0, 0.0));
    }

    #[test]
    fn a_full_day_scrolls() {
        let mut s = page_of(&[3, 30, 22]);
        assert_eq!(s.rows.len(), 5 + 4);
        assert!(s.last_scroll() > 500.0);
        check(&mut s);
        // Down to the end and up again, with the heading.
        let last = s.games.len() - 1;
        s.sel = s.games[last].item.id.to_string();
        s.reveal();
        assert_eq!(s.scroll, s.last_scroll());
        s.sel = s.games[3].item.id.to_string();
        s.reveal();
        assert_eq!(s.scroll, 0.0);
    }

    #[test]
    fn arrows_between_the_games() {
        let mut s = page_of(&[2, 9]);
        let go = |s: &State, id: &str, dir| s.step(id, dir).unwrap_or_default();
        assert_eq!((go(&s, "game:1", Dir::Down), go(&s, "game:2", Dir::Down)), ("game:4".into(), "game:8".into()));
        assert_eq!((go(&s, "game:3", Dir::Up), go(&s, "game:9", Dir::Up)), ("game:1".into(), "game:2".into()));
        // A shorter last row.
        assert_eq!((go(&s, "game:9", Dir::Down), go(&s, "game:11", Dir::Down)), ("game:11".into(), String::new()));
        assert_eq!((go(&s, "game:9", Dir::Right), go(&s, "game:1", Dir::Left)), (String::new(), String::new()));
        assert_eq!((go(&s, "game:1", Dir::Up), go(&s, "game:2", Dir::Up)), ("tab:scoreboard".into(), "league:".into()));
        assert_eq!((go(&s, "refresh", Dir::Right), go(&s, "tab:scoreboard", Dir::Down)), ("league:".into(), "game:1".into()));
        s.sel = "game:2".into();
        assert_eq!((go(&s, "league:EPL", Dir::Down), go(&s, "refresh", Dir::Up)), ("game:2".into(), String::new()));
        s.comps = true;
        assert_eq!(go(&s, "tab:competitions", Dir::Right), "league:");
    }

    #[test]
    fn leagues_come_in_sets() {
        assert!(sets(&[], SCORES_ROOM).is_empty());
        assert_eq!(sets(&leagues(5), SCORES_ROOM), [vec![0, 1, 2, 3, 4]]);
        let all = leagues(15);
        let parts = sets(&all, SCORES_ROOM);
        assert!(parts.len() == 2 && parts.iter().all(|p| p[0] == 0), "{parts:?}");
        assert_eq!(parts.iter().flat_map(|p| &p[1..]).copied().collect::<Vec<_>>(), (1..15).collect::<Vec<_>>());
        // The selected one is on screen until More was used.
        let mut s = State { leagues: all, league: "WNBA".into(), ..Default::default() };
        assert!(s.header_ids().contains(&"league:WNBA".to_owned()) && s.header_ids().contains(&"more".to_owned()));
        s.set = Some(0);
        assert!(!s.header_ids().contains(&"league:WNBA".to_owned()));
    }
}
