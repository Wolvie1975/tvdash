//! What Float's Sports page needs from the app state. The page is in `src/float/sports.rs`.

use std::collections::HashMap;

use slint::Image;
use tvdash_core::config::ClockFormat;
use tvdash_core::models::{ScoreboardPage, SportsEventsPage};

use super::STATE;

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
