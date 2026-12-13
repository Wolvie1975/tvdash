//! News and sports ticker: turns score and headline rows into crawl items, keeps finished
//! games for 30 minutes, builds each loop of the crawl, and decides when to poll (only while
//! something the ticker covers is playing) and whether it's hidden for this video.
//!
//! The rows come from `tvdash_events::ticker`. Item text is built here once so the Slint bar
//! over Plex and the back pill over streaming apps show the same thing.

// The bar over Plex, the /ticker route and Settings › Ticker use the rest in later commits.
#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use chrono::NaiveDateTime;
use tvdash_events::format::{league_short_name, team_initials};
use tvdash_core::config::TickerConfig;
use tvdash_events::ticker::{HeadlineRow, ScoreRow, Sections};

/// How long a finished game stays on the ticker.
pub const FINAL_KEEP: Duration = Duration::from_secs(30 * 60);

/// How often scores and headlines are fetched while the ticker is on.
pub const SCORES_EVERY: Duration = Duration::from_secs(60);
pub const HEADLINES_EVERY: Duration = Duration::from_secs(5 * 60);

/// A new episode of the same series started within this long of the last one stopping counts as
/// the same session (Up Next, next/previous episode): "hidden" carries over.
const SAME_SESSION: Duration = Duration::from_secs(15 * 60);

/// mpv's `sub-margin-y` (720-line units): its default, and raised by the bar's 80 px (at 1080p)
/// while the ticker shows over Plex.
pub const SUB_MARGIN: i64 = 22;
pub const SUB_MARGIN_RAISED: i64 = SUB_MARGIN + 54;

/// Most items in one loop.
pub const MAX_ITEMS: usize = 30;

/// Headline text is cut to this many characters (plus "…").
const MAX_TEXT: usize = 110;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickerKind {
    Score { live: bool },
    Headline,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TickerItem {
    pub kind: TickerKind,
    pub chip: String,
    pub text: String,
    pub meta: String,
    /// Delayed or suspended game: the meta is drawn in amber.
    pub warn: bool,
    /// A game's two sides, away first; empty for headlines. The bars draw each team's logo (or its
    /// code, while the logo isn't loaded or there is none) and score; `text` is the same in words.
    pub teams: Vec<TickerTeam>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TickerTeam {
    /// Made-up initials ("KAN"): shown when there's no logo.
    pub code: String,
    pub score: Option<String>,
    pub logo_url: Option<String>,
}

impl TickerTeam {
    fn new(name: &str, score: Option<&str>, logo_url: Option<&str>) -> Self {
        Self {
            code: team_initials(name),
            score: score.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string),
            logo_url: logo_url.map(str::to_string),
        }
    }
}

impl TickerItem {
    pub fn is_score(&self) -> bool {
        matches!(self.kind, TickerKind::Score { .. })
    }
}

/// Event keys seen live-like on the previous poll, and when each was first seen final.
#[derive(Debug, Default)]
pub struct FinalClock {
    live_last_poll: HashSet<String>,
    final_at: HashMap<String, Instant>,
}

impl FinalClock {
    /// Keep live-like games. Keep a final only if it was live-like on the **previous** poll (so it
    /// went final while we were watching) and was first seen final less than 30 min ago. A game
    /// first seen already final is never shown.
    pub fn filter(&mut self, rows: Vec<ScoreRow>, now: Instant) -> Vec<ScoreRow> {
        let mut live_now = HashSet::new();
        let mut present = HashSet::new();
        let mut out = Vec::new();
        for row in rows {
            let key = row.key();
            present.insert(key.clone());
            if row.is_live_like() {
                self.final_at.remove(&key);
                live_now.insert(key);
                out.push(row);
            } else if row.is_final() {
                let first_final = match self.final_at.get(&key) {
                    Some(&at) => Some(at),
                    None if self.live_last_poll.contains(&key) => {
                        self.final_at.insert(key.clone(), now);
                        Some(now)
                    }
                    None => None,
                };
                if first_final.is_some_and(|at| now.saturating_duration_since(at) < FINAL_KEEP) {
                    out.push(row);
                }
            }
        }
        self.final_at.retain(|k, _| present.contains(k));
        self.live_last_poll = live_now;
        out
    }

    /// Polling stopped (playback ended): forget everything.
    pub fn reset(&mut self) {
        self.live_last_poll.clear();
        self.final_at.clear();
    }
}

/// Lead leagues first (in `lead` order), then every other league alphabetically. Within a
/// league: finals first (they're about to drop off), then by start time.
pub fn sort_scores(mut rows: Vec<ScoreRow>, lead: &[String]) -> Vec<ScoreRow> {
    rows.sort_by(|a, b| {
        let rank = |r: &ScoreRow| lead.iter().position(|l| *l == r.league).unwrap_or(lead.len());
        rank(a)
            .cmp(&rank(b))
            .then_with(|| a.league.cmp(&b.league))
            .then_with(|| b.is_final().cmp(&a.is_final()))
            .then_with(|| a.starts_at_utc.cmp(&b.starts_at_utc))
            .then_with(|| a.event_id.cmp(&b.event_id))
    });
    rows
}

fn ordinal(n: i32) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "TH",
        (1, _) => "ST",
        (2, _) => "ND",
        (3, _) => "RD",
        _ => "TH",
    };
    format!("{n}{suffix}")
}

fn upper_or(text: Option<&str>, fallback: &str) -> String {
    text.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_uppercase)
        .unwrap_or_else(|| fallback.to_string())
}

fn side(name: &str, score: Option<&str>) -> String {
    match score.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => format!("{} {s}", team_initials(name)),
        None => team_initials(name),
    }
}

/// `IS 61  KAN 68` with `● 2ND 4:12`, `DELAYED`, `FINAL/OT` …
pub fn score_item(row: &ScoreRow) -> TickerItem {
    let text = format!(
        "{}  {}",
        side(&row.away_name, row.away_score.as_deref()),
        side(&row.home_name, row.home_score.as_deref())
    );
    let live = row.status == "live";
    let meta = match row.status.as_str() {
        "live" => {
            let detail = row.status_text.as_deref().map(str::trim).filter(|s| !s.is_empty());
            let detail = match detail {
                Some(t) => t.to_uppercase(),
                None => {
                    let clock = row.display_clock.as_deref().map(str::trim).filter(|s| !s.is_empty());
                    match (row.period.filter(|&p| p > 0), clock) {
                        (Some(p), Some(c)) => format!("{} {c}", ordinal(p)),
                        (Some(p), None) => ordinal(p),
                        (None, Some(c)) => c.to_string(),
                        (None, None) => "LIVE".into(),
                    }
                }
            };
            format!("● {detail}")
        }
        "delayed" => upper_or(row.status_text.as_deref(), "DELAYED"),
        "suspended" => upper_or(row.status_text.as_deref(), "SUSPENDED"),
        _ => upper_or(row.status_text.as_deref(), "FINAL"),
    };
    let warn = matches!(row.status.as_str(), "delayed" | "suspended");
    let teams = vec![
        TickerTeam::new(&row.away_name, row.away_score.as_deref(), row.away_logo_url.as_deref()),
        TickerTeam::new(&row.home_name, row.home_score.as_deref(), row.home_logo_url.as_deref()),
    ];
    TickerItem { kind: TickerKind::Score { live }, chip: league_short_name(&row.league), text, meta, warn, teams }
}

fn section_chip(section: &str) -> &'static str {
    match section {
        "kansas-city" => "KC",
        "topics" => "TOPIC",
        "sports" => "SPORTS",
        "entertainment" => "ENT",
        "tech" => "TECH",
        _ => "NEWS",
    }
}

/// Whitespace collapsed, cut at 110 characters with "…".
fn clean_title(title: &str) -> String {
    let collapsed = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= MAX_TEXT {
        return collapsed;
    }
    let cut: String = collapsed.chars().take(MAX_TEXT).collect();
    format!("{}…", cut.trim_end())
}

fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host)
}

/// `12M` under an hour, else `2H`. Times are UTC, so the age is the same in any zone.
fn age(at_utc: NaiveDateTime, now_utc: NaiveDateTime) -> String {
    let mins = now_utc.signed_duration_since(at_utc).num_minutes().max(0);
    if mins < 60 { format!("{mins}M") } else { format!("{}H", mins / 60) }
}

/// `NEWS` · title · `KANSAS CITY STAR · 12M`
pub fn headline_item(row: &HeadlineRow, section: &str, now_utc: NaiveDateTime) -> TickerItem {
    let label = row.source_label.trim();
    let source = if label.is_empty() {
        let url = if row.source_url.trim().is_empty() { &row.url } else { &row.source_url };
        host_of(url.trim()).to_uppercase()
    } else {
        label.to_uppercase()
    };
    TickerItem {
        kind: TickerKind::Headline,
        chip: section_chip(section).into(),
        text: clean_title(&row.title),
        meta: format!("{source} · {}", age(row.at_utc, now_utc)),
        warn: false,
        teams: Vec::new(),
    }
}

/// Headline items per section, keeping the section order.
pub fn headline_items(sections: &Sections, now_utc: NaiveDateTime) -> Vec<Vec<TickerItem>> {
    sections
        .iter()
        .map(|(name, rows)| rows.iter().map(|r| headline_item(r, name, now_utc)).collect())
        .collect()
}

/// One loop of the crawl. Scores and headlines take turns (s1, h1, s2, h2, …); when one list runs
/// out, the other continues. Headlines are taken round-robin across `heads` (Settings order).
/// At most 30 items.
///
/// `scores` is the sorted list; when it doesn't all fit, this loop takes the next slice starting
/// at `cursor`, wrapping round, so every game shows within a few loops. Returns the items and the
/// cursor for the next loop.
pub fn build_loop(scores: &[TickerItem], cursor: usize, heads: &[Vec<TickerItem>]) -> (Vec<TickerItem>, usize) {
    let mut headlines = Vec::new();
    let longest = heads.iter().map(Vec::len).max().unwrap_or(0);
    for i in 0..longest {
        headlines.extend(heads.iter().filter_map(|h| h.get(i)).cloned());
    }

    // Score slots: half the loop, or more when there are few headlines.
    let slots = (MAX_ITEMS / 2).max(MAX_ITEMS.saturating_sub(headlines.len()));
    let (picked, next): (Vec<TickerItem>, usize) = if scores.len() <= slots {
        (scores.to_vec(), 0)
    } else {
        let start = cursor % scores.len();
        let picked = (0..slots).map(|i| scores[(start + i) % scores.len()].clone()).collect();
        (picked, (start + slots) % scores.len())
    };
    headlines.truncate(MAX_ITEMS - picked.len());

    let mut out = Vec::with_capacity(picked.len() + headlines.len());
    let (mut s, mut h) = (picked.into_iter(), headlines.into_iter());
    loop {
        match (s.next(), h.next()) {
            (None, None) => break,
            (a, b) => out.extend(a.into_iter().chain(b)),
        }
    }
    (out, next)
}

/// What Settings › Sports & ticker shows: counts from the latest fetch (before the loop's caps),
/// the 3 newest headlines per section, and the Your topics profile's topics.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TickerPreview {
    /// A fetch has come back (until then the bubbles say On / Off).
    pub loaded: bool,
    pub error: Option<String>,
    /// Live-like games right now (stuck rows already dropped).
    pub live: usize,
    /// Per section, in Settings order: story count and the newest three as (text, meta).
    pub sections: Vec<(&'static str, usize, Vec<(String, String)>)>,
    /// Each topic's terms, e.g. "chiefs, mahomes". Empty: Your topics isn't set up.
    pub topics: Vec<String>,
    /// For the live preview: the live-like games as items, sorted like the bar's.
    pub scores: Vec<TickerItem>,
    /// For the live preview: per section (Settings order), up to the bar's cap of items.
    pub heads: Vec<(&'static str, Vec<TickerItem>)>,
}

impl TickerPreview {
    pub fn from_fetch(p: tvdash_events::ticker::Preview, now_utc: NaiveDateTime, lead: &[String]) -> Self {
        let heads = p
            .sections
            .iter()
            .map(|(name, rows)| {
                let items =
                    rows.iter().take(tvdash_events::ticker::PER_SECTION).map(|r| headline_item(r, name, now_utc)).collect();
                (*name, items)
            })
            .collect();
        let live: Vec<ScoreRow> = p.scores.iter().filter(|r| r.is_live_like()).cloned().collect();
        let scores = sort_scores(live, lead).iter().map(score_item).collect();
        let sections = TickerConfig::SECTIONS
            .iter()
            .map(|&name| {
                let rows = p.sections.iter().find(|(n, _)| *n == name).map(|(_, r)| r.as_slice()).unwrap_or(&[]);
                let newest = rows
                    .iter()
                    .take(3)
                    .map(|r| {
                        let it = headline_item(r, name, now_utc);
                        (it.text, it.meta)
                    })
                    .collect();
                (name, rows.len(), newest)
            })
            .collect();
        Self {
            loaded: true,
            error: None,
            live: p.scores.iter().filter(|r| r.is_live_like()).count(),
            sections,
            topics: p.topics.iter().map(|t| t.terms.join(", ")).collect(),
            scores,
            heads,
        }
    }

    /// The live preview's loop for these settings: the sources that are on, built the way the
    /// bar builds its own.
    pub fn loop_for(&self, cfg: &TickerConfig) -> Vec<TickerItem> {
        let scores: &[TickerItem] = if cfg.scores { &self.scores } else { &[] };
        let heads: Vec<Vec<TickerItem>> = self
            .heads
            .iter()
            .filter(|(name, _)| cfg.sections.iter().any(|s| s == name))
            .map(|(_, items)| items.clone())
            .collect();
        build_loop(scores, 0, &heads).0
    }

    /// Story count for a section.
    pub fn count(&self, section: &str) -> usize {
        self.sections.iter().find(|(n, ..)| *n == section).map_or(0, |(_, c, _)| *c)
    }
}

/// Settings › Sports & ticker bubbles, in order: (id, name, icon). `scores` is the Live scores
/// switch; the rest are `sections` values.
pub const SOURCES: [(&str, &str, &str); 7] = [
    ("scores", "Live scores", "ball"),
    ("news", "News", "news"),
    ("kansas-city", "Kansas City", "pin"),
    ("topics", "Your topics", "star"),
    ("sports", "Sports", "stadium"),
    ("entertainment", "Entertainment", "clapper"),
    ("tech", "Tech", "chip"),
];

pub fn source_on(cfg: &TickerConfig, id: &str) -> bool {
    if id == "scores" { cfg.scores } else { cfg.sections.iter().any(|s| s == id) }
}

/// Turn a bubble on or off. Sections stay in Settings order.
pub fn toggle_source(cfg: &mut TickerConfig, id: &str) {
    if id == "scores" {
        cfg.scores = !cfg.scores;
        return;
    }
    let on = !source_on(cfg, id);
    let mut chosen: Vec<&str> = cfg.sections.iter().map(String::as_str).filter(|s| *s != id).collect();
    if on {
        chosen.push(id);
    }
    cfg.sections = TickerConfig::SECTIONS.iter().filter(|s| chosen.contains(s)).map(|s| s.to_string()).collect();
}

fn next_of<'a>(list: &[&'a str], cur: &str) -> &'a str {
    let i = list.iter().position(|v| *v == cur).map_or(0, |i| (i + 1) % list.len());
    list[i]
}

/// SHOW OVER: Streaming + Plex → Streaming → Plex → Off.
pub fn cycle_show_over(cfg: &mut TickerConfig) {
    cfg.show_over = next_of(&["both", "streaming", "plex", "off"], &cfg.show_over).into();
}

/// HEADLINES FROM: Last 3 / 6 / 12 / 24 hours.
pub fn cycle_age(cfg: &mut TickerConfig) {
    const AGES: [u32; 4] = [3, 6, 12, 24];
    let i = AGES.iter().position(|a| *a == cfg.max_age_hours).map_or(1, |i| (i + 1) % AGES.len());
    cfg.max_age_hours = AGES[i];
}

/// SPEED: Slow / Normal / Fast.
pub fn cycle_speed(cfg: &mut TickerConfig) {
    cfg.speed = next_of(&["slow", "normal", "fast"], &cfg.speed).into();
}

/// Add or remove a `[[streaming]]` site from SKIP IN.
pub fn toggle_skip(cfg: &mut TickerConfig, name: &str) {
    let before = cfg.skip_apps.len();
    cfg.skip_apps.retain(|s| !s.eq_ignore_ascii_case(name));
    if cfg.skip_apps.len() == before {
        cfg.skip_apps.push(name.to_string());
    }
}

pub fn show_over_label(cfg: &TickerConfig) -> &'static str {
    match cfg.show_over.as_str() {
        "streaming" => "Streaming",
        "plex" => "Plex",
        "off" => "Off",
        _ => "Streaming + Plex",
    }
}

pub fn skip_label(cfg: &TickerConfig) -> String {
    if cfg.skip_apps.is_empty() { "Nothing".into() } else { cfg.skip_apps.join(", ") }
}

pub fn speed_label(cfg: &TickerConfig) -> &'static str {
    match cfg.speed.as_str() {
        "slow" => "Slow",
        "fast" => "Fast",
        _ => "Normal",
    }
}

/// What's on the TV, as far as the ticker cares.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Playing {
    #[default]
    Nothing,
    /// Plex (or Jellyfin) video. `series` is the show for an episode; `in_window` is false when
    /// mpv draws in its own window, where the ticker can't show.
    Plex { series: Option<String>, in_window: bool },
    /// Brave on a `[[streaming]]` site.
    Site(String),
    /// Brave on anything else (cookie settings, sign-in pages).
    Other,
}

/// Whether the ticker covers what's playing (Settings › Show ticker, Skip in apps), and has
/// something to show.
pub fn covers(cfg: &TickerConfig, playing: &Playing) -> bool {
    if !cfg.scores && cfg.sections.is_empty() {
        return false;
    }
    match playing {
        Playing::Plex { in_window: true, .. } => matches!(cfg.show_over.as_str(), "plex" | "both"),
        Playing::Site(name) => {
            matches!(cfg.show_over.as_str(), "streaming" | "both")
                && !cfg.skip_apps.iter().any(|s| s.trim().eq_ignore_ascii_case(name.trim()))
        }
        _ => false,
    }
}

/// Hidden for this video or app (§5). Hiding lasts until the video or app ends; moving to the next
/// episode of the same show keeps it.
#[derive(Debug, Default)]
pub struct TickerSession {
    pub hidden: bool,
    /// The series that just stopped, and when.
    last_series: Option<(String, Instant)>,
}

impl TickerSession {
    fn changed(&mut self, from: &Playing, to: &Playing, now: Instant) {
        if let Playing::Plex { series: Some(s), .. } = from {
            self.last_series = Some((s.clone(), now));
        }
        match to {
            Playing::Plex { series, .. } => {
                let same = match (series, &self.last_series) {
                    (Some(s), Some((last, at))) => s == last && now.saturating_duration_since(*at) < SAME_SESSION,
                    _ => false,
                };
                if !same {
                    self.hidden = false;
                }
                self.last_series = None;
            }
            Playing::Site(_) | Playing::Other => {
                self.hidden = false;
                self.last_series = None;
            }
            // Plex stopped: wait to see whether the next episode follows. Brave closed: reset.
            Playing::Nothing => {
                if !matches!(from, Playing::Plex { .. }) {
                    self.hidden = false;
                }
            }
        }
    }
}

/// What the bar over Plex and the back pill draw, and what `tvdash --ticker status` prints.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TickerFeed {
    /// Something the ticker covers is playing.
    pub active: bool,
    /// Hidden for this video or app.
    pub hidden: bool,
    /// "plex" | "streaming" | "".
    pub over: &'static str,
    /// `[ticker] style` is Strip (a band under a shrunk picture) rather than Float.
    pub strip: bool,
    /// Strip works over this site (false once the back pill reported its player won't shrink).
    pub strip_ok: bool,
    /// The streaming site's name, when over streaming.
    pub site: String,
    /// `[ticker] key`.
    pub key: String,
    /// Crawl speed, px/s at 1080p.
    pub speed: f32,
    /// Changes whenever `items` does.
    pub rev: u64,
    pub items: Vec<TickerItem>,
    /// One line for `tvdash --ticker status`.
    pub status: String,
}

impl TickerFeed {
    pub fn visible(&self) -> bool {
        self.active && !self.hidden && !self.items.is_empty()
    }

    /// Strip over Plex: the picture gives the band its 72 px. True even before the first items
    /// arrive and while the HUD is open, so the picture doesn't jump; only hiding the ticker,
    /// switching style or the video ending gives the room back.
    pub fn reserve(&self) -> bool {
        self.active && self.over == "plex" && self.strip && !self.hidden
    }
}

/// Which fetches to start now. `generation` comes back with the results so results from before
/// a stop are dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Due {
    pub scores: bool,
    pub headlines: bool,
    pub generation: u64,
}

/// The ticker's state, driven by the controller.
#[derive(Debug, Default)]
pub struct Ticker {
    pub session: TickerSession,
    playing: Playing,
    active: bool,
    generation: u64,
    clock: FinalClock,
    scores_due: Option<Instant>,
    headlines_due: Option<Instant>,
    scores_busy: bool,
    headlines_busy: bool,
    scores: Vec<TickerItem>,
    headlines: Vec<Vec<TickerItem>>,
    cursor: usize,
    next_cursor: usize,
    items: Vec<TickerItem>,
    rev: u64,
    /// The last fetch error, until a fetch succeeds.
    pub last_error: Option<String>,
    /// The last error written to the log, so each one is logged once.
    pub logged_error: Option<String>,
    /// Streaming sites whose player wouldn't shrink for Strip (the back pill reported them). They
    /// get Float instead. This run only; not saved.
    strip_unsupported: std::collections::BTreeSet<String>,
}

impl Ticker {
    pub fn playing(&self) -> &Playing {
        &self.playing
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// What's on the TV changed, and whether the ticker covers it. Starts or stops polling.
    pub fn update(&mut self, playing: Playing, covered: bool, now: Instant) {
        if playing != self.playing {
            self.session.changed(&self.playing, &playing, now);
            self.playing = playing;
        }
        if covered == self.active {
            return;
        }
        self.active = covered;
        self.generation += 1;
        self.scores_busy = false;
        self.headlines_busy = false;
        if covered {
            self.scores_due = Some(now);
            self.headlines_due = Some(now);
        } else {
            // Polling stops: forget which games were live, and drop the scores (they'd be old
            // next time). Headlines stay until the next fetch replaces them.
            self.scores_due = None;
            self.headlines_due = None;
            self.clock.reset();
            self.scores.clear();
            self.cursor = 0;
            self.rebuild();
        }
    }

    /// Fetches due now; marks them as started.
    pub fn due(&mut self, now: Instant) -> Due {
        let mut due = Due { generation: self.generation, ..Due::default() };
        if !self.active {
            return due;
        }
        if !self.scores_busy && self.scores_due.is_some_and(|t| t <= now) {
            self.scores_busy = true;
            self.scores_due = Some(now + SCORES_EVERY);
            due.scores = true;
        }
        if !self.headlines_busy && self.headlines_due.is_some_and(|t| t <= now) {
            self.headlines_busy = true;
            self.headlines_due = Some(now + HEADLINES_EVERY);
            due.headlines = true;
        }
        due
    }

    /// Fetch scores and headlines at the next tick (Settings changed).
    pub fn refresh_all(&mut self, now: Instant) {
        if self.active {
            self.scores_due = Some(now);
            self.headlines_due = Some(now);
        }
    }

    /// Fetch headlines at the next tick (Settings changed).
    pub fn refresh_headlines(&mut self, now: Instant) {
        if self.active {
            self.headlines_due = Some(now);
        }
    }

    /// Scores arrived. Returns false when they were from before a stop (ignored).
    pub fn on_scores(&mut self, generation: u64, res: Result<Vec<ScoreRow>, String>, lead: &[String], now: Instant) -> bool {
        if generation != self.generation {
            return false;
        }
        self.scores_busy = false;
        match res {
            Ok(rows) => {
                let rows = sort_scores(self.clock.filter(rows, now), lead);
                self.scores = rows.iter().map(score_item).collect();
                self.last_error = None;
                self.rebuild();
            }
            Err(e) => self.last_error = Some(e),
        }
        true
    }

    /// Headlines arrived. Returns false when they were from before a stop (ignored).
    pub fn on_headlines(&mut self, generation: u64, res: Result<Sections, String>, now_utc: NaiveDateTime) -> bool {
        if generation != self.generation {
            return false;
        }
        self.headlines_busy = false;
        match res {
            Ok(sections) => {
                self.headlines = headline_items(&sections, now_utc);
                self.last_error = None;
                self.rebuild();
            }
            Err(e) => self.last_error = Some(e),
        }
        true
    }

    /// The crawl finished a loop: move the score rotation on.
    pub fn loop_done(&mut self) {
        self.cursor = self.next_cursor;
        self.rebuild();
    }

    /// Hide (`Some(true)`), show (`Some(false)`) or toggle (`None`) for this video or app.
    /// Returns the new value.
    pub fn set_hidden(&mut self, hidden: Option<bool>) -> bool {
        self.session.hidden = hidden.unwrap_or(!self.session.hidden);
        self.session.hidden
    }

    /// The back pill found that `site`'s player ignores the Strip shrink. Returns true if it's new.
    pub fn mark_strip_unsupported(&mut self, site: &str) -> bool {
        let site = site.trim();
        !site.is_empty() && self.strip_unsupported.insert(site.to_lowercase())
    }

    fn strip_ok(&self, site: &str) -> bool {
        !self.strip_unsupported.contains(&site.trim().to_lowercase())
    }

    fn rebuild(&mut self) {
        let (items, next) = build_loop(&self.scores, self.cursor, &self.headlines);
        self.next_cursor = next;
        if items != self.items {
            self.items = items;
            self.rev += 1;
        }
    }

    pub fn feed(&self, cfg: &TickerConfig) -> TickerFeed {
        let (over, site) = match &self.playing {
            Playing::Plex { .. } => ("plex", String::new()),
            Playing::Site(name) => ("streaming", name.clone()),
            _ => ("", String::new()),
        };
        let scores = self.items.iter().filter(|i| i.is_score()).count();
        let mut status = if cfg.show_over == "off" {
            "Off in Settings".to_string()
        } else if self.playing == Playing::Nothing {
            "Waiting: nothing is playing".to_string()
        } else if !self.active {
            "Not shown over this player".to_string()
        } else if self.session.hidden {
            "Hidden until this video ends".to_string()
        } else if self.items.is_empty() {
            "On, nothing to show yet".to_string()
        } else {
            format!("On: {} items ({scores} scores)", self.items.len())
        };
        if self.active && let Some(e) = &self.last_error {
            status.push_str(&format!(" · last fetch failed: {e}"));
        }
        let strip_ok = self.strip_ok(&site);
        if self.active && cfg.is_strip() && !strip_ok {
            status.push_str(" · Strip not supported here, showing Float");
        }
        TickerFeed {
            active: self.active,
            hidden: self.session.hidden,
            over: if self.active { over } else { "" },
            strip: cfg.is_strip(),
            strip_ok,
            site: if self.active { site } else { String::new() },
            key: cfg.key.clone(),
            speed: cfg.speed_px(),
            rev: self.rev,
            items: if self.active { self.items.clone() } else { Vec::new() },
            status,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration as ChronoDuration, NaiveDate, TimeZone, Utc};
    use chrono_tz::America::Chicago;

    fn row(league: &str, id: &str, status: &str) -> ScoreRow {
        ScoreRow {
            event_id: id.into(),
            league: league.into(),
            sport: "basketball".into(),
            status: status.into(),
            status_text: None,
            period: None,
            display_clock: None,
            away_name: "Iowa State".into(),
            home_name: "Kansas".into(),
            away_score: Some("61".into()),
            home_score: Some("68".into()),
            away_logo_url: None,
            home_logo_url: Some("https://a.espncdn.com/i/teamlogos/ncaa/500/2305.png".into()),
            starts_at_utc: None,
            scoreboard_date: NaiveDate::from_ymd_opt(2026, 12, 9).unwrap(),
            last_observed_at_utc: NaiveDateTime::default(),
            is_stale: false,
        }
    }

    fn item(n: usize, score: bool) -> TickerItem {
        TickerItem {
            kind: if score { TickerKind::Score { live: true } } else { TickerKind::Headline },
            chip: String::new(),
            text: format!("{}{n}", if score { "s" } else { "h" }),
            meta: String::new(),
            warn: false,
            teams: Vec::new(),
        }
    }

    fn items(n: usize, score: bool) -> Vec<TickerItem> {
        (1..=n).map(|i| item(i, score)).collect()
    }

    fn texts(v: &[TickerItem]) -> Vec<&str> {
        v.iter().map(|i| i.text.as_str()).collect()
    }

    fn plex(series: &str) -> Playing {
        Playing::Plex { series: Some(series.into()), in_window: true }
    }

    #[test]
    fn settings_edits() {
        let mut cfg = TickerConfig::default();
        toggle_source(&mut cfg, "tech");
        toggle_source(&mut cfg, "topics");
        assert_eq!(cfg.sections, ["news", "kansas-city", "topics", "sports", "entertainment", "tech"]);
        toggle_source(&mut cfg, "news");
        assert!(!source_on(&cfg, "news"));
        toggle_source(&mut cfg, "scores");
        assert!(!cfg.scores);

        let shows: Vec<_> = (0..4).map(|_| { cycle_show_over(&mut cfg); show_over_label(&cfg) }).collect();
        assert_eq!(shows, ["Streaming", "Plex", "Off", "Streaming + Plex"]);
        let ages: Vec<_> = (0..4).map(|_| { cycle_age(&mut cfg); cfg.max_age_hours }).collect();
        assert_eq!(ages, [12, 24, 3, 6]);
        cycle_speed(&mut cfg);
        assert_eq!(speed_label(&cfg), "Fast");

        toggle_skip(&mut cfg, "google meet");
        assert_eq!(cfg.skip_apps, ["YouTube Music"]);
        toggle_skip(&mut cfg, "Netflix");
        assert_eq!(skip_label(&cfg), "YouTube Music, Netflix");
        cfg.skip_apps.clear();
        assert_eq!(skip_label(&cfg), "Nothing");
    }

    #[test]
    fn preview_counts_before_caps_and_newest_three() {
        use tvdash_events::ticker::{Preview, TopicRow};
        let now = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap().and_hms_opt(18, 0, 0).unwrap();
        let head = |t: &str| HeadlineRow {
            title: t.into(),
            description: String::new(),
            url: String::new(),
            at_utc: now,
            source_label: "Star".into(),
            source_url: String::new(),
            category: String::new(),
            hub: "headlines".into(),
        };
        let p = Preview {
            scores: vec![row("nba", "1", "live"), row("nba", "2", "final"), row("nhl", "3", "delayed")],
            sections: vec![("news", (0..8).map(|i| head(&format!("Story {i}"))).collect())],
            topics: vec![TopicRow::new("chiefs, mahomes", "", None)],
        };
        let pv = TickerPreview::from_fetch(p, now, &[]);
        assert!(pv.loaded);
        assert_eq!(pv.live, 2);
        assert_eq!(pv.count("news"), 8);
        assert_eq!(pv.count("tech"), 0);
        let news = &pv.sections.iter().find(|(n, ..)| *n == "news").unwrap().2;
        assert_eq!(news.len(), 3);
        assert_eq!(news[0], ("Story 0".to_string(), "STAR · 0M".to_string()));
        assert_eq!(pv.topics, ["chiefs, mahomes"]);
        assert_eq!(pv.sections.len(), 6);

        // The live preview's loop: live games and capped headlines, only from sources that are on.
        assert_eq!(pv.scores.len(), 2);
        let mut cfg = TickerConfig { scores: true, sections: vec!["news".into()], ..TickerConfig::default() };
        let lp = pv.loop_for(&cfg);
        assert_eq!(lp.iter().filter(|i| i.is_score()).count(), 2);
        assert_eq!(lp.iter().filter(|i| !i.is_score()).count(), tvdash_events::ticker::PER_SECTION);
        cfg.scores = false;
        assert!(pv.loop_for(&cfg).iter().all(|i| !i.is_score()));
        cfg.sections.clear();
        assert!(pv.loop_for(&cfg).is_empty());
    }

    #[test]
    fn covers_follows_show_over_and_skip_apps() {
        let mut cfg = TickerConfig::default();
        assert!(covers(&cfg, &plex("Bluey")));
        assert!(covers(&cfg, &Playing::Site("Netflix".into())));
        assert!(!covers(&cfg, &Playing::Site("google meet".into())));
        assert!(!covers(&cfg, &Playing::Plex { series: None, in_window: false }));
        assert!(!covers(&cfg, &Playing::Other));
        assert!(!covers(&cfg, &Playing::Nothing));
        cfg.show_over = "streaming".into();
        assert!(!covers(&cfg, &plex("Bluey")));
        cfg.show_over = "off".into();
        assert!(!covers(&cfg, &Playing::Site("Netflix".into())));
        cfg.show_over = "both".into();
        cfg.scores = false;
        cfg.sections.clear();
        assert!(!covers(&cfg, &plex("Bluey")), "nothing to show");
    }

    #[test]
    fn hidden_lasts_until_the_video_ends() {
        let mut t = Ticker::default();
        let t0 = Instant::now();
        t.update(plex("Bluey"), true, t0);
        assert!(t.set_hidden(None));
        // Next episode of the same show (Up Next): still hidden.
        t.update(Playing::Nothing, false, t0 + Duration::from_secs(60));
        t.update(plex("Bluey"), true, t0 + Duration::from_secs(70));
        assert!(t.session.hidden);
        // Something else: shown again.
        t.update(Playing::Nothing, false, t0 + Duration::from_secs(80));
        t.update(plex("Severance"), true, t0 + Duration::from_secs(90));
        assert!(!t.session.hidden);
    }

    #[test]
    fn hidden_resets_after_a_long_gap_and_on_brave_changes() {
        let mut t = Ticker::default();
        let t0 = Instant::now();
        t.update(plex("Bluey"), true, t0);
        t.set_hidden(Some(true));
        t.update(Playing::Nothing, false, t0);
        t.update(plex("Bluey"), true, t0 + Duration::from_secs(3600));
        assert!(!t.session.hidden, "an hour later is a new session");

        t.update(Playing::Site("Netflix".into()), true, t0);
        t.set_hidden(Some(true));
        t.update(Playing::Site("Hulu".into()), true, t0);
        assert!(!t.session.hidden, "another site");
        t.set_hidden(Some(true));
        t.update(Playing::Nothing, false, t0);
        assert!(!t.session.hidden, "Brave closed");
        assert!(!t.set_hidden(Some(false)));
    }

    #[test]
    fn polls_only_while_active_and_drops_old_results() {
        let mut t = Ticker::default();
        let t0 = Instant::now();
        assert_eq!(t.due(t0), Due::default());
        t.update(plex("Bluey"), true, t0);
        let d = t.due(t0);
        assert!(d.scores && d.headlines);
        assert_eq!(t.due(t0 + Duration::from_secs(5)), Due { generation: d.generation, ..Due::default() }, "in flight");
        assert!(t.on_scores(d.generation, Ok(vec![]), &[], t0));
        assert!(!t.due(t0 + Duration::from_secs(30)).scores, "not due yet");
        assert!(t.due(t0 + SCORES_EVERY).scores);

        // Playback stops while headlines are in flight: their result is ignored.
        t.update(Playing::Nothing, false, t0 + SCORES_EVERY);
        assert_eq!(t.due(t0 + HEADLINES_EVERY * 2), Due { generation: d.generation + 1, ..Due::default() });
        assert!(!t.on_headlines(d.generation, Ok(vec![]), NaiveDateTime::default()));
    }

    #[test]
    fn errors_keep_the_last_loop_and_stopping_drops_scores() {
        let mut t = Ticker::default();
        let t0 = Instant::now();
        let cfg = TickerConfig::default();
        t.update(Playing::Site("Netflix".into()), true, t0);
        let d = t.due(t0);
        t.on_scores(d.generation, Ok(vec![row("nba", "1", "live")]), &[], t0);
        let rev = t.feed(&cfg).rev;
        assert_eq!(t.feed(&cfg).items.len(), 1);
        t.on_headlines(d.generation, Err("timed out".into()), NaiveDateTime::default());
        let f = t.feed(&cfg);
        assert_eq!((f.items.len(), f.rev), (1, rev), "error keeps the last loop");
        assert!(f.status.contains("timed out"));
        assert!(f.visible());
        assert_eq!((f.over, f.site.as_str()), ("streaming", "Netflix"));

        t.update(Playing::Nothing, false, t0);
        let f = t.feed(&cfg);
        assert!(!f.visible() && f.items.is_empty());
        assert_eq!(f.status, "Waiting: nothing is playing");
    }

    #[test]
    fn loop_done_moves_the_rotation_on() {
        let mut t = Ticker::default();
        let t0 = Instant::now();
        t.update(plex("Bluey"), true, t0);
        let d = t.due(t0);
        let rows: Vec<ScoreRow> = (0..40)
            .map(|i| ScoreRow { away_score: Some(i.to_string()), ..row("nba", &format!("{i:02}"), "live") })
            .collect();
        t.on_scores(d.generation, Ok(rows), &[], t0);
        let first = t.feed(&TickerConfig::default()).items[0].clone();
        t.loop_done();
        assert_ne!(t.feed(&TickerConfig::default()).items[0], first);
    }

    #[test]
    fn final_shows_for_30_minutes_after_going_final_while_watched() {
        let mut fc = FinalClock::default();
        let t0 = Instant::now();
        assert_eq!(fc.filter(vec![row("nba", "1", "live")], t0).len(), 1);
        assert_eq!(fc.filter(vec![row("nba", "1", "final")], t0 + Duration::from_secs(60)).len(), 1);
        assert_eq!(fc.filter(vec![row("nba", "1", "final")], t0 + Duration::from_secs(29 * 60)).len(), 1);
        assert!(fc.filter(vec![row("nba", "1", "final")], t0 + Duration::from_secs(32 * 60)).is_empty());
    }

    #[test]
    fn first_seen_final_is_never_shown() {
        let mut fc = FinalClock::default();
        let t0 = Instant::now();
        assert!(fc.filter(vec![row("nba", "1", "final")], t0).is_empty());
        assert!(fc.filter(vec![row("nba", "1", "final")], t0 + Duration::from_secs(60)).is_empty());
    }

    #[test]
    fn reset_forgets_games_seen_live() {
        let mut fc = FinalClock::default();
        let t0 = Instant::now();
        fc.filter(vec![row("nba", "1", "live")], t0);
        fc.reset();
        assert!(fc.filter(vec![row("nba", "1", "final")], t0 + Duration::from_secs(3 * 3600)).is_empty());
    }

    #[test]
    fn same_event_id_in_two_leagues_is_two_games() {
        let mut fc = FinalClock::default();
        let t0 = Instant::now();
        fc.filter(vec![row("nba", "1", "live")], t0);
        let kept = fc.filter(vec![row("nba", "1", "final"), row("nhl", "1", "final")], t0 + Duration::from_secs(60));
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].league, "nba");
    }

    #[test]
    fn delayed_and_suspended_stay_like_live() {
        let mut fc = FinalClock::default();
        let kept = fc.filter(vec![row("nba", "1", "delayed"), row("nba", "2", "suspended")], Instant::now());
        assert_eq!(kept.len(), 2);
    }

    #[test]
    fn score_text_and_meta() {
        let mut r = row("mens-college-basketball", "1", "live");
        r.period = Some(2);
        r.display_clock = Some("4:12".into());
        let it = score_item(&r);
        assert_eq!((it.chip.as_str(), it.text.as_str(), it.meta.as_str()), ("NCAAB", "IS 61  KAN 68", "● 2ND 4:12"));
        assert_eq!(it.kind, TickerKind::Score { live: true });
        assert_eq!(
            it.teams,
            vec![
                TickerTeam { code: "IS".into(), score: Some("61".into()), logo_url: None },
                TickerTeam {
                    code: "KAN".into(),
                    score: Some("68".into()),
                    logo_url: Some("https://a.espncdn.com/i/teamlogos/ncaa/500/2305.png".into()),
                },
            ]
        );

        r.status_text = Some("Halftime".into());
        assert_eq!(score_item(&r).meta, "● HALFTIME");

        let mut d = row("mlb", "2", "delayed");
        assert_eq!(score_item(&d).meta, "DELAYED");
        assert!(score_item(&d).warn && !score_item(&r).warn);
        assert_eq!(score_item(&d).kind, TickerKind::Score { live: false });
        d.status_text = Some("Rain Delay".into());
        assert_eq!(score_item(&d).meta, "RAIN DELAY");
        assert_eq!(score_item(&row("mlb", "3", "suspended")).meta, "SUSPENDED");

        let mut f = row("nhl", "4", "final");
        assert_eq!(score_item(&f).meta, "FINAL");
        f.status_text = Some("Final/OT".into());
        assert_eq!(score_item(&f).meta, "FINAL/OT");

        let mut no_score = row("nfl", "5", "delayed");
        no_score.away_score = None;
        no_score.home_score = Some(" ".into());
        assert_eq!(score_item(&no_score).text, "IS  KAN");
    }

    #[test]
    fn ordinals() {
        assert_eq!([1, 2, 3, 4, 11, 12, 13, 21, 22].map(ordinal), ["1ST", "2ND", "3RD", "4TH", "11TH", "12TH", "13TH", "21ST", "22ND"]);
    }

    #[test]
    fn lead_leagues_first_then_alphabetical_finals_first() {
        let lead = vec!["college-football".to_string(), "mens-college-basketball".to_string()];
        let mut nba_final = row("nba", "3", "final");
        nba_final.starts_at_utc = Some(NaiveDateTime::default() + ChronoDuration::hours(5));
        let mut nba_live = row("nba", "4", "live");
        nba_live.starts_at_utc = Some(NaiveDateTime::default());
        let rows = vec![
            row("nhl", "1", "live"),
            nba_live,
            row("mens-college-basketball", "2", "live"),
            nba_final,
            row("college-football", "5", "live"),
        ];
        let order: Vec<_> = sort_scores(rows, &lead).into_iter().map(|r| r.event_id).collect();
        assert_eq!(order, ["5", "2", "3", "4", "1"]);
    }

    #[test]
    fn headline_text_meta_and_age() {
        let now = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap().and_hms_opt(18, 0, 0).unwrap();
        let mut h = HeadlineRow {
            title: "  City   council\nvotes  ".into(),
            description: String::new(),
            url: "https://www.kansascity.com/news/a".into(),
            at_utc: now - ChronoDuration::minutes(12),
            source_label: "Kansas City Star".into(),
            source_url: String::new(),
            category: "Kansas City News".into(),
            hub: "headlines".into(),
        };
        let it = headline_item(&h, "kansas-city", now);
        assert_eq!((it.chip.as_str(), it.text.as_str(), it.meta.as_str()), ("KC", "City council votes", "KANSAS CITY STAR · 12M"));
        h.source_label = " ".into();
        h.at_utc = now - ChronoDuration::minutes(150);
        assert_eq!(headline_item(&h, "news", now).meta, "KANSASCITY.COM · 2H");
        h.at_utc = now + ChronoDuration::minutes(3);
        assert_eq!(headline_item(&h, "news", now).meta, "KANSASCITY.COM · 0M");
        assert_eq!(headline_item(&h, "topics", now).chip, "TOPIC");
    }

    #[test]
    fn age_across_midnight_ct() {
        // Published 23:30 CT, now 00:10 CT the next day: 40 minutes, whatever the dates say.
        let at = Chicago.with_ymd_and_hms(2026, 12, 9, 23, 30, 0).unwrap().with_timezone(&Utc).naive_utc();
        let now = Chicago.with_ymd_and_hms(2026, 12, 10, 0, 10, 0).unwrap().with_timezone(&Utc).naive_utc();
        assert_eq!(age(at, now), "40M");
        // Across the fall-back DST change (2 h 30 of real time).
        let at = Chicago.with_ymd_and_hms(2026, 11, 1, 0, 30, 0).unwrap().with_timezone(&Utc).naive_utc();
        let now = Chicago.with_ymd_and_hms(2026, 11, 1, 2, 0, 0).unwrap().with_timezone(&Utc).naive_utc();
        assert_eq!(age(at, now), "2H");
    }

    #[test]
    fn long_titles_cut_at_110() {
        let long = "word ".repeat(40);
        let cut = clean_title(&long);
        assert!(cut.ends_with('…'));
        assert!(cut.chars().count() <= MAX_TEXT + 1);
        let exact = "x".repeat(110);
        assert_eq!(clean_title(&exact), exact);
    }

    #[test]
    fn loop_alternates_and_continues_when_one_runs_out() {
        let (l, next) = build_loop(&items(2, true), 0, &[items(4, false)]);
        assert_eq!(texts(&l), ["s1", "h1", "s2", "h2", "h3", "h4"]);
        assert_eq!(next, 0);
        let (l, _) = build_loop(&items(3, true), 0, &[]);
        assert_eq!(texts(&l), ["s1", "s2", "s3"]);
        let (l, _) = build_loop(&[], 0, &[items(2, false)]);
        assert_eq!(texts(&l), ["h1", "h2"]);
        assert!(build_loop(&[], 0, &[]).0.is_empty());
    }

    #[test]
    fn headlines_round_robin_across_sections() {
        let a: Vec<_> = (1..=3).map(|i| TickerItem { text: format!("a{i}"), ..item(i, false) }).collect();
        let b: Vec<_> = (1..=1).map(|i| TickerItem { text: format!("b{i}"), ..item(i, false) }).collect();
        let c: Vec<_> = (1..=2).map(|i| TickerItem { text: format!("c{i}"), ..item(i, false) }).collect();
        let (l, _) = build_loop(&[], 0, &[a, b, c]);
        assert_eq!(texts(&l), ["a1", "b1", "c1", "a2", "c2", "a3"]);
    }

    #[test]
    fn loop_holds_at_most_30() {
        let (l, _) = build_loop(&items(80, true), 0, &[items(5, false), items(5, false), items(5, false), items(5, false)]);
        assert_eq!(l.len(), MAX_ITEMS);
        assert_eq!(l.iter().filter(|i| i.is_score()).count(), 15);
        let (l, _) = build_loop(&items(80, true), 0, &[items(4, false)]);
        assert_eq!(l.len(), MAX_ITEMS);
        assert_eq!(l.iter().filter(|i| i.is_score()).count(), 26);
        let (l, _) = build_loop(&items(3, true), 0, &[items(40, false)]);
        assert_eq!(l.len(), MAX_ITEMS);
    }

    #[test]
    fn rotation_shows_every_game_within_a_few_loops() {
        let scores = items(80, true);
        let heads = [items(20, false)];
        let mut seen = HashSet::new();
        let mut cursor = 0;
        let slots = 15;
        for _ in 0..80usize.div_ceil(slots) {
            let (l, next) = build_loop(&scores, cursor, &heads);
            seen.extend(l.into_iter().filter(TickerItem::is_score).map(|i| i.text));
            cursor = next;
        }
        assert_eq!(seen.len(), 80);
    }

    #[test]
    fn rotation_cursor_survives_a_shorter_list() {
        let (l, next) = build_loop(&items(40, true), 35, &[items(20, false)]);
        assert_eq!(l[0].text, "s36");
        assert_eq!(next, (35 + 15) % 40);
        // The list shrank below the cursor: wrap instead of panicking.
        let (l, _) = build_loop(&items(20, true), 35, &[items(20, false)]);
        assert_eq!(l[0].text, format!("s{}", 35 % 20 + 1));
    }

    #[test]
    fn strip_reserve_truth_table() {
        let strip = TickerConfig { style: "strip".into(), ..TickerConfig::default() };
        let float = TickerConfig::default();
        let mut t = Ticker::default();
        let t0 = Instant::now();
        // Nothing playing: no room kept.
        assert!(!t.feed(&strip).reserve());
        t.update(plex("Bluey"), true, t0);
        // Strip over Plex keeps the band even before any items arrive.
        assert!(t.feed(&strip).items.is_empty());
        assert!(t.feed(&strip).reserve());
        assert!(!t.feed(&float).reserve(), "Float never shrinks the picture");
        t.set_hidden(Some(true));
        assert!(!t.feed(&strip).reserve(), "hidden gives the room back");
        t.set_hidden(Some(false));
        // Over a streaming site the back pill shrinks the page itself; nothing to reserve here.
        t.update(Playing::Site("Netflix".into()), true, t0);
        assert!(!t.feed(&strip).reserve());
        // Not covered (Show over = Off, or a skipped app).
        t.update(plex("Bluey"), false, t0);
        assert!(!t.feed(&strip).reserve());
    }

    #[test]
    fn strip_unsupported_sites_fall_back_for_this_run() {
        let strip = TickerConfig { style: "strip".into(), ..TickerConfig::default() };
        let mut t = Ticker::default();
        t.update(Playing::Site("Netflix".into()), true, Instant::now());
        assert!(t.feed(&strip).strip_ok);
        assert!(t.mark_strip_unsupported("Netflix"));
        assert!(!t.mark_strip_unsupported(" netflix "), "already known");
        assert!(!t.mark_strip_unsupported(""));
        let f = t.feed(&strip);
        assert!(f.strip && !f.strip_ok);
        assert!(f.status.contains("Strip not supported here"));
        // Another site is unaffected.
        t.update(Playing::Site("Hulu".into()), true, Instant::now());
        assert!(t.feed(&strip).strip_ok);
    }
}
