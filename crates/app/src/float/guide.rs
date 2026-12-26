//! Float Sports: where the games go in the Scoreboard's guide (docs/float-dock/float-dock-build-spec.md
//! §10.1). Pure; x is design px from the start of the time axis, hours count from the day's midnight.

/// The time axis, x 296 → 1794 on the page.
pub const AXIS_W: f32 = 1498.0;
const MIN_HOURS: f32 = 11.0;
const MIN_PX: f32 = 84.0;
const MIN_W: f32 = 190.0;
const GAP: f32 = 6.0;
/// The `2 earlier` chip.
const EARLIER_W: f32 = 130.0;
/// Lanes per league while several leagues are shown.
const SHORT_LANES: usize = 2;
/// One league with more lanes than this is a plain list.
const MAX_LANES: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    pub id: String,
    pub league: String,
    /// `None`: time to be decided.
    pub start: Option<f32>,
    pub hours: f32,
    pub live: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum What {
    Game(String),
    /// Started before the hours shown.
    Earlier(Vec<String>),
    /// Didn't fit in the league's lanes.
    More(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub what: What,
    pub lane: usize,
    pub x: f32,
    pub w: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct League {
    pub name: String,
    pub lanes: usize,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Guide {
    pub first: f32,
    pub hours: f32,
    pub px_per_hour: f32,
    pub leagues: Vec<League>,
    /// Too many games at once for a guide: show rows instead.
    pub list: bool,
}

/// How long a game usually takes.
pub fn usual_hours(sport: &str, league: &str) -> f32 {
    match (sport, league) {
        (_, "nfl" | "college-football") | ("football", _) => 3.5,
        (_, "mlb") | ("baseball", _) => 3.0,
        (_, "nba" | "nhl") => 2.5,
        _ => 2.0,
    }
}

fn end(g: &Game, now: Option<f32>) -> Option<f32> {
    let end = g.start? + g.hours;
    Some(if g.live { end.max(now.unwrap_or(end)) } else { end })
}

/// The first hour shown and how many.
fn hours(games: &[Game], now: Option<f32>) -> (f32, f32) {
    let starts = games.iter().filter_map(|g| g.start);
    let first = starts.fold(f32::INFINITY, f32::min);
    if !first.is_finite() {
        return (12.0, MIN_HOURS);
    }
    let first = first.floor();
    let last = games.iter().filter_map(|g| end(g, now)).fold(first, f32::max).ceil();
    let shown = (last - first).max(MIN_HOURS);
    let most = (AXIS_W / MIN_PX).floor();
    if shown > most { (last - most, most) } else { (first, shown) }
}

/// `now`: today only. `one`: a single league was picked, so all its lanes show.
pub fn layout(games: &[Game], now: Option<f32>, one: bool) -> Guide {
    let (first, hours) = hours(games, now);
    let px = AXIS_W / hours;
    let mut names: Vec<&str> = Vec::new();
    for g in games {
        if !names.contains(&g.league.as_str()) {
            names.push(&g.league);
        }
    }
    let of = |name: &str| games.iter().filter(|g| g.league == name).collect::<Vec<_>>();
    // Live leagues first, then by first start.
    names.sort_by(|a, b| {
        let key = |n: &str| {
            let g = of(n);
            (!g.iter().any(|g| g.live), g.iter().filter_map(|g| g.start).fold(f32::INFINITY, f32::min))
        };
        let ((la, sa), (lb, sb)) = (key(a), key(b));
        la.cmp(&lb).then(sa.total_cmp(&sb))
    });
    let mut leagues: Vec<League> = names.iter().map(|n| place(n, of(n), first, px, now)).collect();
    let list = one && leagues.iter().any(|l| l.lanes > MAX_LANES);
    if !one {
        leagues.iter_mut().for_each(shorten);
    }
    Guide { first, hours, px_per_hour: px, leagues, list }
}

fn place(name: &str, mut games: Vec<&Game>, first: f32, px: f32, now: Option<f32>) -> League {
    games.sort_by(|a, b| a.start.unwrap_or(f32::INFINITY).total_cmp(&b.start.unwrap_or(f32::INFINITY)));
    let mut blocks: Vec<Block> = Vec::new();
    // Per lane: where it's free again.
    let mut free: Vec<f32> = Vec::new();
    let mut put = |blocks: &mut Vec<Block>, what: What, x: f32, w: f32| {
        let lane = free.iter().position(|&f| f <= x + 0.01).unwrap_or(free.len());
        if lane == free.len() {
            free.push(0.0);
        }
        free[lane] = x + w + GAP;
        blocks.push(Block { what, lane, x, w });
    };
    // A live game that began before the hours shown stays, cut off at the left.
    let gone = |g: &Game| !g.live && g.start.is_some_and(|s| s < first);
    let earlier: Vec<String> = games.iter().filter(|g| gone(g)).map(|g| g.id.clone()).collect();
    if !earlier.is_empty() {
        put(&mut blocks, What::Earlier(earlier), 0.0, EARLIER_W);
    }
    for g in games.iter().filter(|g| !gone(g)) {
        let (x, w) = match g.start {
            Some(s) => {
                let x = ((s - first) * px).max(0.0);
                let w = ((s + g.hours - first) * px - GAP - x).max(MIN_W);
                (x.min(AXIS_W - w), w)
            }
            None => (AXIS_W - MIN_W, MIN_W),
        };
        put(&mut blocks, What::Game(g.id.clone()), x, w);
    }
    // A live game that runs over reaches the now line, unless something else starts in its lane.
    if let Some(now) = now {
        let line = ((now - first) * px).min(AXIS_W);
        for i in 0..blocks.len() {
            let What::Game(id) = &blocks[i].what else { continue };
            if !games.iter().any(|g| g.live && g.id == *id) {
                continue;
            }
            let (lane, x) = (blocks[i].lane, blocks[i].x);
            let next = blocks.iter().filter(|b| b.lane == lane && b.x > x).map(|b| b.x - GAP);
            let limit = next.fold(line, f32::min);
            blocks[i].w = blocks[i].w.max(limit - x);
        }
    }
    League { name: name.into(), lanes: free.len(), blocks }
}

/// Two lanes; the second ends in `+6 more` when there are games for a third.
fn shorten(l: &mut League) {
    if l.lanes <= SHORT_LANES {
        return;
    }
    let x = AXIS_W - MIN_W;
    let before = l.blocks.len();
    l.blocks.retain(|b| b.lane < SHORT_LANES && !(b.lane == SHORT_LANES - 1 && b.x + b.w + GAP > x));
    let more = before - l.blocks.len();
    l.blocks.push(Block { what: What::More(more), lane: SHORT_LANES - 1, x, w: MIN_W });
    l.lanes = SHORT_LANES;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(id: &str, league: &str, start: f32, hours: f32) -> Game {
        Game { id: id.into(), league: league.into(), start: Some(start), hours, live: false }
    }
    fn block<'a>(g: &'a Guide, id: &str) -> &'a Block {
        let mut all = g.leagues.iter().flat_map(|l| &l.blocks);
        all.find(|b| b.what == What::Game(id.into())).unwrap()
    }
    fn no_overlap(g: &Guide) {
        for l in &g.leagues {
            for (i, a) in l.blocks.iter().enumerate() {
                assert!(a.x >= 0.0 && a.x + a.w <= AXIS_W + 0.01, "{a:?}");
                for b in &l.blocks[i + 1..] {
                    assert!(a.lane != b.lane || a.x + a.w < b.x || b.x + b.w < a.x, "{a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn at_least_eleven_hours_and_long_days_are_squeezed() {
        let g = layout(&[game("a", "nba", 18.5, 2.5)], None, false);
        assert_eq!((g.first, g.hours), (18.0, 11.0));
        let g = layout(&[game("a", "nfl", 12.0, 3.5), game("b", "nba", 21.5, 2.5)], None, false);
        assert_eq!((g.first, g.hours), (12.0, 12.0));
        assert!((block(&g, "b").x - 9.5 * AXIS_W / 12.0).abs() < 0.01);
    }

    #[test]
    fn very_long_days_drop_the_first_hours() {
        let games = [game("a", "epl", 6.5, 2.0), game("b", "epl", 9.0, 2.0), game("c", "epl", 25.0, 2.0)];
        let g = layout(&games, None, false);
        assert_eq!((g.first, g.hours), (10.0, 17.0));
        assert!(g.px_per_hour >= MIN_PX);
        assert_eq!(g.leagues[0].blocks[0].what, What::Earlier(vec!["a".into(), "b".into()]));
        no_overlap(&g);
        // A live one stays.
        let mut games = games;
        games[1].live = true;
        let g = layout(&games, Some(12.0), false);
        assert_eq!(g.leagues[0].blocks[0].what, What::Earlier(vec!["a".into()]));
        assert_eq!(block(&g, "b").x, 0.0);
    }

    #[test]
    fn games_at_the_same_time_get_lanes_and_never_overlap() {
        // 2 h is narrower than 190 px here, so the drawn width decides.
        let games: Vec<Game> = (0..12).map(|i| game(&i.to_string(), "ncaab", 8.0 + i as f32 * 1.3, 2.0)).collect();
        let g = layout(&games, None, true);
        assert_eq!((g.leagues[0].lanes, g.list), (2, false));
        no_overlap(&g);
    }

    #[test]
    fn a_busy_league_ends_in_more() {
        let games: Vec<Game> = (0..8).map(|i| game(&i.to_string(), "nba", 19.0, 2.5)).collect();
        let g = layout(&games, None, false);
        let l = &g.leagues[0];
        assert_eq!((l.lanes, l.blocks.len()), (2, 3));
        assert_eq!(l.blocks[2].what, What::More(6));
        no_overlap(&g);
        // Picked on its own, it's a list from 7 lanes on.
        assert!(layout(&games, None, true).list);
        assert!(!layout(&games[..6], None, true).list);
    }

    #[test]
    fn live_leagues_first_then_by_start() {
        let mut games =
            [game("a", "nba", 18.0, 2.5), game("b", "nfl", 12.0, 3.5), game("c", "nhl", 19.0, 2.5)];
        games[2].live = true;
        let g = layout(&games, Some(20.0), false);
        assert_eq!(g.leagues.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["nhl", "nfl", "nba"]);
    }

    #[test]
    fn a_late_game_reaches_the_now_line_or_the_next_one() {
        let mut a = game("a", "mlb", 12.0, 3.0);
        a.live = true;
        let g = layout(&[a.clone()], Some(16.0), false);
        assert!((block(&g, "a").w - 4.0 * g.px_per_hour).abs() < 0.01);
        let g = layout(&[a, game("b", "mlb", 15.5, 3.0)], Some(17.0), false);
        assert_eq!(block(&g, "b").lane, 0);
        assert!((block(&g, "a").w - (3.5 * g.px_per_hour - GAP)).abs() < 0.01);
        no_overlap(&g);
    }

    #[test]
    fn unknown_times_sit_at_the_right_end() {
        let mut tbd = game("t", "nba", 0.0, 2.5);
        tbd.start = None;
        let g = layout(&[tbd.clone(), game("a", "nba", 19.0, 2.5)], None, false);
        assert_eq!(block(&g, "t").x + block(&g, "t").w, AXIS_W);
        no_overlap(&g);
        assert_eq!(layout(&[tbd], None, false).hours, MIN_HOURS);
        assert_eq!(layout(&[], None, false).leagues, []);
    }

    /// F3 and F4 of the spec: only reads, and prints league names and counts.
    #[test]
    #[ignore = "asks the Sports database; run with --ignored --nocapture"]
    fn sports_counts() {
        use std::collections::BTreeMap;
        use tvdash_core::{Config, SecretKey, secrets};
        let cfg = Config::load_or_create().unwrap().config.events;
        let pw = secrets::get(SecretKey::EventsSqlPassword).unwrap().unwrap_or_default();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            println!("\nScoreboard: games per league");
            let mut most: BTreeMap<String, usize> = BTreeMap::new();
            let mut day = String::new();
            let mut names: Vec<String>;
            loop {
                let p = tvdash_events::scoreboard::fetch_scoreboard(&cfg, &pw, &day, "", false).await.unwrap();
                let mut n: BTreeMap<String, usize> = BTreeMap::new();
                for g in p.groups.iter().flat_map(|g| &g.games) {
                    *n.entry(g.league_label.clone()).or_default() += 1;
                }
                println!("  {}: {} {n:?}", p.day, n.values().sum::<usize>());
                for (l, c) in n {
                    let m = most.entry(l).or_default();
                    *m = c.max(*m);
                }
                names = p.choices.into_iter().map(|c| c.label).collect();
                day = p.next_day;
                if day.is_empty() {
                    break;
                }
            }
            println!("  most in one day: {most:?}\n  chips: {names:?}");

            println!("Competitions: today and 7 more days");
            let mut page = 0;
            loop {
                let p = tvdash_events::fetch_page(&cfg, &pw, "", page, 7).await.unwrap();
                if page == 0 {
                    println!("  {} games, {} pages of 200", p.total_count, p.total_pages);
                    println!("  chips: {:?}", p.choices.iter().map(|c| &c.label).collect::<Vec<_>>());
                }
                for d in &p.days {
                    let n: Vec<_> = d.leagues.iter().map(|l| (&l.league, l.games.len())).collect();
                    println!("  page {}, {}: {n:?}", page + 1, d.date_heading);
                }
                page += 1;
                if page >= p.total_pages {
                    break;
                }
            }
        });
    }
}
