//! Shared Orbit sports carousel. Identity stays with the game across feed refreshes.
use chrono::{DateTime, Datelike, NaiveDate, Timelike, Utc};
use chrono_tz::America::Chicago;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use crate::{Display, LaptopWindow, OrbitLink, OrbitMatch, OrbitSportsState, ScoreCard,
    ScoreTone, Scoreboard, Sports, SportsRowData, TvUi, focus::Dir,
    ring_geom::{clock_polar, orbit_angles, ring_fraction_path}};

fn links(items: &[(&str, SharedString)]) -> ModelRc<OrbitLink> {
    ModelRc::new(VecModel::from(items.iter().filter(|(_, url)| !url.trim().is_empty())
        .map(|(label,url)| OrbitLink { label: (*label).into(), url: url.clone() }).collect::<Vec<_>>()))
}

fn score(c: ScoreCard) -> OrbitMatch {
    let live = c.tone == ScoreTone::Live;
    let (headline,status) = if c.tone == ScoreTone::Upcoming {
        let (d,t) = c.status.split_once(" · ").unwrap_or(("", "TBD"));
        (t.into(), d.into())
    } else {
        (format!("{}–{}",c.away.total,c.home.total).into(), c.status)
    };
    let periods = c.away.periods.iter().zip(c.home.periods.iter())
        .map(|(a,b)| format!("{a}–{b}")).collect::<Vec<_>>().join("   ");
    OrbitMatch {
        key: c.event_id, league: c.league, headline, status, detail: periods.into(),
        away: c.away.initials, home: c.home.initials, away_logo: c.away.logo, home_logo: c.home.logo,
        has_away: c.away.has_logo, has_home: c.home.has_logo, progress: c.progress,
        live, final_game: c.tone == ScoreTone::Final, links: links(&[("OK · Open game",c.game_url)]),
        ..Default::default()
    }
}

fn schedule(r: SportsRowData, now: DateTime<chrono_tz::Tz>) -> (bool,OrbitMatch) {
    let start = DateTime::<Utc>::from_timestamp(i64::from(r.start_minute)*60, 0)
        .filter(|_| !r.is_tbd && r.start_minute != 0).map(|dt| dt.with_timezone(&Chicago));
    let date = start.map(|dt| dt.date_naive())
        .or_else(|| NaiveDate::parse_from_str(&r.day_heading,"%A, %B %e, %Y").ok());
    let this_week = date.is_some_and(|d| d.iso_week() == now.iso_week());
    let day = match date {
        Some(d) if d == now.date_naive() && start.is_some_and(|t| t.hour() >= 17) => "Tonight".into(),
        Some(d) if d == now.date_naive() => "Today".into(),
        Some(d) => d.format("%a · %b %-d").to_string(),
        None => r.day_heading.to_string(),
    };
    let progress = start.map_or(0.0, |t| (1.0 - (t-now).num_seconds() as f32/86400.0).clamp(0.0,1.0));
    let detail = [r.venue.as_str(),r.tv.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    (this_week, OrbitMatch {
        key: r.game_id.to_string().into(), league: r.sport,
        headline: if r.is_tbd { "TBD".into() } else { r.time_text.replace('.', "").trim_end_matches(" CT").into() },
        status: day.into(), detail: detail.into(), progress,
        away: r.away_initials, home: r.home_initials, away_logo: r.away_logo, home_logo: r.home_logo,
        has_away: r.away_has_logo, has_home: r.home_has_logo,
        links: links(&[("Stream",r.stream_url),("Live stats",r.stats_url),("Audio",r.audio_url),("Details",r.details_url)]),
        ..Default::default()
    })
}

pub fn wire(l: &LaptopWindow) {
    let state = l.global::<OrbitSportsState>();
    let w = l.as_weak();
    state.on_refresh(move || if let Some(l) = w.upgrade() { refresh(&l); });
    let w = l.as_weak();
    state.on_turn(move |step| if let Some(l) = w.upgrade() { turn(&l,step); });
    let w = l.as_weak();
    state.on_tick(move || if let Some(l) = w.upgrade() { turn(&l,0); });
}

pub fn refresh(l: &LaptopWindow) {
    if l.global::<Display>().get_dashboard_ui() == "orbit" && l.global::<TvUi>().get_screen() == "sports" {
        render(l,0);
    }
}

fn turn_index(games: &[OrbitMatch], key: Option<&str>, step: i32) -> usize {
    if games.is_empty() { return 0; }
    let current = key.and_then(|k| games.iter().position(|g| g.key == k));
    let origin = current.map_or(if step > 0 { -1 } else { 0 }, |i| i as i64);
    (origin + i64::from(step)).rem_euclid(games.len() as i64) as usize
}

fn render(l: &LaptopWindow, step: i32) {
    let state = l.global::<OrbitSportsState>();
    let sb = l.global::<Scoreboard>();
    let sp = l.global::<Sports>();
    let scores = l.global::<TvUi>().get_sports_tab() == "scoreboard";
    let context = if scores { format!("{}:{}",sb.get_day(),sb.get_show()) }
        else { format!("schedule:{}:{}",sp.get_schedule(),sp.get_page()) };
    let old = state.get_rings();
    let current = old.iter().find(|g| g.diameter > 400.0 && state.get_context() == context.as_str());
    let mut first = Vec::new();
    let mut second = Vec::new();
    let mut games = Vec::new();
    let mut title = "NEXT UP";
    let mut limit = 3;
    if scores {
        first.extend(sb.get_upcoming_cards().iter().map(score));
        second.extend(sb.get_final_cards().iter().map(score));
        second.reverse();
        second.sort_by_key(|g| !g.final_game);
        games.extend(sb.get_live_cards().iter().map(score));
        if !games.is_empty() {
            title = "LIVE";
            limit = 5;
        } else if !first.is_empty() {
            title = "NOTHING LIVE · NEXT UP";
            games.clone_from(&first);
        } else {
            title = "FINAL";
            limit = 5;
            games.clone_from(&second);
        }
    } else {
        let now = Utc::now().with_timezone(&Chicago);
        let mut rows: Vec<_> = sp.get_rows().iter().filter(|r| r.kind == "game").collect();
        rows.sort_by_key(|r| (r.is_tbd, r.start_minute));
        for r in rows {
            let (week,game) = schedule(r,now);
            if week { first.push(game.clone()); } else { second.push(game.clone()); }
            games.push(game);
        }
    }
    // A final may leave the live feed between turns. Keep it at the centre until
    // the viewer moves. Offset 1 must then select the first remaining live game.
    let held = current.as_ref()
        .filter(|c| scores && step == 0 && (c.live || state.get_held()))
        .and_then(|c| second.iter().find(|g| g.key == c.key && g.final_game));
    state.set_held(held.is_some());
    if let Some(done) = held {
        if !games.iter().any(|g| g.key == done.key) {
            games.insert(0, done.clone());
        }
        title = "FINAL";
    }
    let n = games.len();
    let start = turn_index(&games, current.as_ref().map(|g| g.key.as_str()), step);
    let angles = orbit_angles(n.saturating_sub(1).min(limit));
    let heading = if n == 0 { String::new() } else if limit == 5 || start != 0 {
        format!("{title} · {} OF {n}",start+1)
    } else { title.to_owned() };
    state.set_heading(heading.into());
    state.set_context(context.into());
    state.set_has_orbit(!angles.is_empty());
    state.set_actions(games.get(start).map(|g| g.links.clone()).unwrap_or_default());
    state.set_first(ModelRc::new(VecModel::from(first)));
    state.set_second(ModelRc::new(VecModel::from(second)));

    // Keep the same Slint repeater element for each retained game so position and size animate.
    let mut slots = vec![OrbitMatch::default();6];
    let mut incoming = Vec::new();
    for offset in 0..n.min(angles.len()+1) {
        let mut game = games[(start+offset)%n].clone();
        game.offset = offset as i32;
        (game.cx,game.cy,game.diameter) = if offset == 0 { (770.,560.,430.) } else {
            let (x,y) = clock_polar(770.,560.,380.,angles[offset-1]);
            (x,y, if angles.len() > 3 {168.} else {196.})
        };
        game.arc = ring_fraction_path(215.,215.,207.,game.progress).into();
        if let Some(i) = old.iter().position(|g| g.diameter > 0.0 && g.key == game.key) {
            slots[i] = game;
        } else { incoming.push(game); }
    }
    for (slot,g) in slots.iter_mut().filter(|s| s.diameter == 0.).zip(incoming) { *slot = g; }
    if old.row_count() == slots.len() {
        for (i,g) in slots.into_iter().enumerate() { old.set_row_data(i,g); }
    } else { state.set_rings(ModelRc::new(VecModel::from(slots))); }
}

/// The game in the middle.
pub(super) fn centre(l: &LaptopWindow) -> Option<OrbitMatch> {
    l.global::<OrbitSportsState>().get_rings().iter().find(|g| g.diameter > 400.0)
}

/// Bring the game this many places on to the middle.
pub(super) fn turn(l: &LaptopWindow, step: i32) {
    render(l, step);
    // It has its own links.
    crate::tv_nav::sync(l);
}

/// The page of Competitions before (▲) or after (▼) this one.
pub(super) fn other_page(l: &LaptopWindow, dir: Dir) -> Option<i32> {
    let sp = l.global::<Sports>();
    if l.global::<TvUi>().get_sports_tab() == "scoreboard" || sp.get_loading() {
        return None;
    }
    match dir {
        Dir::Up => Some(sp.get_page() - 1).filter(|p| *p >= 0),
        Dir::Down => Some(sp.get_page() + 1).filter(|p| *p < sp.get_total_pages()),
        _ => None,
    }
}

/// Past the end of the lists: load the next page of games. False: there isn't one.
pub(super) fn turn_page(l: &LaptopWindow, dir: Dir) -> bool {
    let Some(page) = other_page(l, dir) else { return false };
    let sp = l.global::<Sports>();
    sp.invoke_load(sp.get_schedule(), page);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_keep_event_identity_and_wrap() {
        let games: Vec<_> = (0..9).map(|i| OrbitMatch {
            key: i.to_string().into(),
            ..Default::default()
        }).collect();
        assert_eq!(turn_index(&games, Some("7"), 0), 7);
        assert_eq!(turn_index(&games, Some("8"), 1), 0);
        assert_eq!(turn_index(&games, Some("0"), -1), 8);
        assert_eq!(turn_index(&games, Some("7"), 5), 3);
        assert_eq!(turn_index(&games[2..], Some("7"), 0), 5);
        assert_eq!(turn_index(&games, Some("finished"), 1), 0);
        assert_eq!(turn_index(&[], None, -1), 0);
    }

    #[test]
    fn schedule_links_skip_empty_urls_in_priority_order() {
        let actions = links(&[("Stream", "".into()), ("Live stats", "stats".into()),
            ("Audio", " ".into()), ("Details", "details".into())]);
        assert_eq!(actions.row_count(), 2);
        assert_eq!(actions.row_data(0).unwrap().label, "Live stats");
        assert_eq!(actions.row_data(1).unwrap().label, "Details");
    }
}
