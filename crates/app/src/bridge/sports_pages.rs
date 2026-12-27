//! What Float's and Windows' Sports pages need from the app state, and what they say the same way. The
//! pages are in `src/float/sports/` and `src/windows/sports.rs`.

use std::cell::RefCell;
use std::collections::HashMap;

use chrono::{DateTime, NaiveDate};
use chrono_tz::America::Chicago;
use slint::Image;
use tvdash_core::config::ClockFormat;
use tvdash_core::models::{RgbaImage, ScoreboardGame, ScoreboardPage, SportsEventsPage, SportsGame};
use tvdash_events::format::league_short_name;

use super::STATE;
use crate::tint::{Hue, poster_hue};
use crate::{format, words};

pub struct Data {
    pub board: Option<ScoreboardPage>,
    pub events: Option<SportsEventsPage>,
    /// Team logos loaded so far, by URL.
    pub logos: HashMap<String, Image>,
    pub clock: ClockFormat,
}

/// `None` while the state is busy.
pub fn data() -> Option<Data> {
    STATE.with(|cell| {
        let s = cell.try_borrow().ok()?;
        let games = s.scoreboard_page.iter().flat_map(|p| &p.groups).flat_map(|g| &g.games);
        let events = s.sports_page.iter().flat_map(|p| &p.days).flat_map(|d| &d.leagues).flat_map(|l| &l.games);
        let logos = games
            .flat_map(|g| [&g.away_logo_url, &g.home_logo_url])
            .chain(events.flat_map(|g| [&g.away_logo_url, &g.home_logo_url]))
            .flatten()
            .filter_map(|u| Some((u.clone(), s.sports_logos.peek(u)?.clone())))
            .collect();
        Some(Data {
            board: s.scoreboard_page.clone(),
            events: s.sports_page.clone(),
            logos,
            clock: s.clock.unwrap_or(ClockFormat::H24),
        })
    })
}

/// A scheduled game with its day and league.
#[derive(Debug, Clone)]
pub struct Fixture {
    pub date: NaiveDate,
    pub league: String,
    pub game: SportsGame,
}

pub fn fixtures(p: &SportsEventsPage) -> Vec<Fixture> {
    let mut out = Vec::new();
    for d in &p.days {
        let Ok(date) = NaiveDate::parse_from_str(&d.date_heading, "%A, %B %d, %Y") else { continue };
        for l in &d.leagues {
            out.extend(l.games.iter().map(|g| Fixture { date, league: l.league.clone(), game: g.clone() }));
        }
    }
    out
}

/// A short name for a league's button.
pub fn chip_label(value: &str, label: &str) -> String {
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

pub fn is_upcoming(g: &ScoreboardGame) -> bool {
    matches!(g.status.as_str(), "upcoming" | "scheduled" | "pre")
}

pub fn start_text(ts: Option<i64>, clock: ClockFormat) -> String {
    let at = ts.and_then(|t| DateTime::from_timestamp(t, 0)).map(|t| t.with_timezone(&Chicago).naive_local());
    at.map_or(words::TIME_TBD.into(), |t| format::hm(t, clock))
}

pub fn fixture_time(g: &SportsGame, clock: ClockFormat) -> String {
    if g.is_tbd { g.time_text.replace(words::TIME_TBD, "TBD") } else { start_text(g.starts_at_utc, clock) }
}

pub fn matchup(g: &SportsGame) -> String {
    format!("{} {} {}", g.away_name, if g.is_neutral { "vs" } else { "at" }, g.home_name)
}

pub fn join(parts: &[&str]) -> String {
    parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" · ")
}

/// What can be opened for a scheduled game: the button's label and the address.
pub fn links(g: &SportsGame) -> Vec<(&'static str, String)> {
    let all = [(words::STREAM, &g.stream_url), (words::LIVE_STATS, &g.stats_url), (words::AUDIO, &g.audio_url), (words::DETAILS, &g.details_url)];
    all.into_iter().filter_map(|(l, u)| Some((l, u.clone().filter(|u| !u.is_empty())?))).collect()
}

/// The hue of a team, from its logo. What's transparent around the logo doesn't count.
pub fn team_hue(url: &str, logo: &Image) -> Hue {
    thread_local! {
        static HUES: RefCell<HashMap<String, Hue>> = RefCell::default();
    }
    if let Some(hue) = HUES.with_borrow(|h| h.get(url).copied()) {
        return hue;
    }
    let solid = |b: slint::SharedPixelBuffer<slint::Rgba8Pixel>| {
        b.as_slice().iter().filter(|p| p.a > 128).flat_map(|p| [p.r, p.g, p.b, p.a]).collect::<Vec<u8>>()
    };
    let pixels = logo.to_rgba8().map(solid).unwrap_or_default();
    let hue = poster_hue(&RgbaImage { width: (pixels.len() / 4) as u32, height: 1, pixels });
    HUES.with_borrow_mut(|h| h.insert(url.to_owned(), hue));
    hue
}
