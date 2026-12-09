//! News and sports ticker: turns score and headline rows into crawl items, keeps finished
//! games for 30 minutes, and builds each loop of the crawl.
//!
//! The rows come from `tvdash_events::ticker`. Item text is built here once so the Slint bar
//! over Plex and the back pill over streaming apps show the same thing.

// The poller that uses this lands in the next commit.
#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use chrono::NaiveDateTime;
use tvdash_events::format::{league_short_name, team_initials};
use tvdash_events::ticker::{HeadlineRow, ScoreRow, Sections};

/// How long a finished game stays on the ticker.
pub const FINAL_KEEP: Duration = Duration::from_secs(30 * 60);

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
    TickerItem { kind: TickerKind::Score { live }, chip: league_short_name(&row.league), text, meta }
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
        }
    }

    fn items(n: usize, score: bool) -> Vec<TickerItem> {
        (1..=n).map(|i| item(i, score)).collect()
    }

    fn texts(v: &[TickerItem]) -> Vec<&str> {
        v.iter().map(|i| i.text.as_str()).collect()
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

        r.status_text = Some("Halftime".into());
        assert_eq!(score_item(&r).meta, "● HALFTIME");

        let mut d = row("mlb", "2", "delayed");
        assert_eq!(score_item(&d).meta, "DELAYED");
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
}
