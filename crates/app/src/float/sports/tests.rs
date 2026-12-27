use chrono::TimeDelta;
use tvdash_core::models::{ScoreboardPage, SportsEventsPage, SportsGame};

use crate::FloatState;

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
