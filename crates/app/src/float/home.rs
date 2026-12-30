//! Float Home (docs/float-dock/home-update-build-spec.md): hero, Up next, Just added,
//! time card and live games card. Fills the Home part of `FloatState` and lists focus targets.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use chrono::{NaiveDate, NaiveDateTime, TimeDelta, Utc};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::nav::Go;
use super::Target;
use crate::bridge::info::rain_note;
use crate::focus::{Dir, Rect};
use crate::format;
use crate::whats_on::short_runtime;
use crate::words;
use crate::{
    Dash, FloatButtonItem, FloatState, HomeState, InfoState, LaptopWindow, Library, Scoreboard,
    SportsSettings, TvUi,
};

const BUTTON_Y: f32 = 370.0;
const BUTTON_H: f32 = 66.0;
const BUTTON_GAP: f32 = 14.0;
const CARD_X: f32 = 1380.0;
const CARD_Y: f32 = 60.0;
const CARD_W: f32 = 430.0;
const CARD_H: f32 = 200.0;
const CARD_H_LEAF: f32 = 310.0;
/// Without the live games card the focus rect keeps the full 340 px height so Down from the
/// time card doesn't jump to the hero buttons.
const CARD_H_FULL: f32 = 340.0;
const SPORTS_GAP: f32 = 20.0;
const SPORTS_H: f32 = 96.0;
const ADDED: Rect = Rect { x: 1230.0, y: 606.0, w: 250.0, h: 140.0 };

const SCORES_AGE: Duration = Duration::from_secs(60);
const SCORES_STALE: Duration = Duration::from_secs(600);

#[derive(Default)]
struct State {
    last_ok: Option<Instant>,
    last_day: Option<NaiveDate>,
    was_loading: bool,
}

impl State {
    fn record_load(
        &mut self,
        loading: bool,
        error_empty: bool,
        is_today: bool,
        all_leagues: bool,
        now: Instant,
        today: NaiveDate,
    ) {
        if !loading && error_empty && is_today && all_leagues && (self.was_loading || self.last_ok.is_none()) {
            self.last_ok = Some(now);
            self.last_day = Some(today);
        }
        self.was_loading = loading;
    }
}

thread_local! {
    static H: RefCell<State> = RefCell::new(State::default());
}

/// What the hero shows, as far as its buttons care.
#[derive(Debug, Clone, Copy, Default)]
struct Hero<'a> {
    has_item: bool,
    is_app: bool,
    /// Loaded in the player, playing or paused.
    in_player: bool,
    started: bool,
    /// `movie`, `show` or empty.
    page: &'a str,
}

fn buttons(h: Hero) -> Vec<(&'static str, &'static str)> {
    if !h.has_item {
        return vec![("hero:play", words::BROWSE_LIBRARY)];
    }
    if h.is_app {
        return vec![("hero:play", words::OPEN)];
    }
    let mut b = vec![("hero:play", if h.started { words::RESUME } else { words::PLAY })];
    if h.in_player && h.started {
        b.push(("hero:restart", words::FROM_START));
    }
    match h.page {
        "movie" => b.push(("hero:page", words::MOVIE_PAGE)),
        "show" => b.push(("hero:page", words::SHOW_PAGE)),
        _ => {}
    }
    b
}

/// Rough width of a button: Slint sizes the real one to its label, focus only needs the order.
fn button_w(label: &str, primary: bool) -> f32 {
    let (pad, px) = if primary { (94.0, 22.0) } else { (52.0, 20.0) };
    pad + label.chars().count() as f32 * px * 0.55
}

fn targets(
    buttons: &[(&'static str, &'static str)],
    up_n: usize,
    leaf_on: bool,
    sports_on: bool,
    added_on: bool,
) -> Vec<Target> {
    let mut x = 110.0;
    let mut out = Vec::new();
    for (i, (id, label)) in buttons.iter().enumerate() {
        let w = button_w(label, i == 0);
        out.push(Target { id: (*id).into(), rect: Rect { x, y: BUTTON_Y, w, h: BUTTON_H } });
        x += w + BUTTON_GAP;
    }
    let card_h = if sports_on {
        if leaf_on { CARD_H_LEAF } else { CARD_H }
    } else {
        CARD_H_FULL
    };
    out.push(Target { id: "card".into(), rect: Rect { x: CARD_X, y: CARD_Y, w: CARD_W, h: card_h } });
    if sports_on {
        let y = CARD_Y + if leaf_on { CARD_H_LEAF } else { CARD_H } + SPORTS_GAP;
        out.push(Target { id: "sports".into(), rect: Rect { x: CARD_X, y, w: CARD_W, h: SPORTS_H } });
    }
    out.extend((0..up_n).map(|i| Target {
        id: format!("up:{i}"),
        rect: Rect { x: 110.0 + i as f32 * 270.0, y: 606.0, w: 250.0, h: 140.0 },
    }));
    if added_on {
        out.push(Target { id: "added".into(), rect: ADDED });
    }
    out
}

/// Home's explicit arrow table (docs/float-dock/home-update-build-spec.md §7).
pub(super) fn nav(targets: &[Target], from: usize, dir: Dir) -> Option<Go> {
    let pos = |id: &str| targets.iter().position(|t| t.id == id);
    let card = pos("card")?;
    let sports = pos("sports");
    let added = pos("added");
    let last_hero = card.checked_sub(1);
    let last_up = targets.iter().rposition(|t| t.id.starts_with("up:"));
    let from_id = targets.get(from)?.id.as_str();

    match (from_id, dir) {
        (_, Dir::Right) if last_hero == Some(from) => Some(Go::To(card)),
        ("card", Dir::Left) => last_hero.map(Go::To),
        ("card", Dir::Down) => Some(sports.or(added).or(last_up).map_or(Go::Below, Go::To)),
        ("sports", Dir::Up) => Some(Go::To(card)),
        ("sports", Dir::Left) => last_hero.map(Go::To),
        ("sports", Dir::Down) => Some(added.or(last_up).map_or(Go::Below, Go::To)),
        (_, Dir::Right) if last_up == Some(from) && added.is_some() => added.map(Go::To),
        ("added", Dir::Left) => Some(last_up.map_or(Go::End, Go::To)),
        ("added", Dir::Up) => Some(Go::To(sports.unwrap_or(card))),
        ("added", Dir::Down) => Some(Go::Below),
        _ => None,
    }
}

/// "46 min left · ends 4:31 PM" (shared with Library in `titles.rs`).
pub(super) fn left_note(
    position_ms: u64,
    duration_ms: u64,
    now: NaiveDateTime,
    clock: tvdash_core::config::ClockFormat,
) -> String {
    let left = duration_ms.saturating_sub(position_ms);
    let ends = now + TimeDelta::milliseconds(left.min(i64::MAX as u64) as i64);
    format!("{} left · ends {}", format::length(left), format::hm(ends, clock))
}

/// "46 m left · ends 4:31 PM" for Home's hero note.
fn short_left_note(
    position_ms: u64,
    duration_ms: u64,
    now: NaiveDateTime,
    clock: tvdash_core::config::ClockFormat,
) -> String {
    let left = duration_ms.saturating_sub(position_ms);
    let ends = now + TimeDelta::milliseconds(left.min(i64::MAX as u64) as i64);
    format!("{} left · ends {}", short_runtime(left), format::hm(ends, clock))
}

fn leaf_showing(laptop: &LaptopWindow) -> bool {
    let st = laptop.global::<InfoState>().get_leaf_state();
    st == "charging" || st == "done"
}

fn show_live(
    sports_on: bool,
    is_today: bool,
    show: &str,
    live_count: usize,
    last_ok: Option<Instant>,
    now: Instant,
) -> bool {
    sports_on
        && is_today
        && show.is_empty()
        && live_count > 0
        && last_ok.is_none_or(|t| now.saturating_duration_since(t) < SCORES_STALE)
}

fn should_load_on_enter(
    sports_on: bool,
    loading: bool,
    last_ok: Option<Instant>,
    last_day: Option<NaiveDate>,
    now: Instant,
    today: NaiveDate,
) -> bool {
    sports_on
        && !loading
        && (last_day != Some(today) || last_ok.is_none_or(|t| now.saturating_duration_since(t) >= SCORES_AGE))
}

fn should_load_on_minute(
    sports_on: bool,
    loading: bool,
    has_due: bool,
    last_day: Option<NaiveDate>,
    today: NaiveDate,
) -> bool {
    sports_on && !loading && (last_day != Some(today) || has_due)
}

fn ask_today_all(laptop: &LaptopWindow) {
    laptop.global::<Scoreboard>().invoke_load("".into(), "all".into(), false);
}

/// Home just opened: load today's full scoreboard if it's missing, stale, or from another day.
pub(super) fn entered(laptop: &LaptopWindow) {
    let sports_on = laptop.global::<SportsSettings>().get_tab_visible();
    let loading = laptop.global::<Scoreboard>().get_loading();
    let today = crate::clock::now_local().date();
    let now = Instant::now();
    let load = H.with_borrow(|s| should_load_on_enter(sports_on, loading, s.last_ok, s.last_day, now, today));
    if load {
        ask_today_all(laptop);
    }
}

/// Once a minute while Home is on screen: keep today's scores fresh when a game is on or due.
pub(super) fn on_minute(laptop: &LaptopWindow) {
    let sports_on = laptop.global::<SportsSettings>().get_tab_visible();
    let loading = laptop.global::<Scoreboard>().get_loading();
    let today = crate::clock::now_local().date();
    let now_utc = Utc::now().timestamp();
    let has_due = crate::bridge::sports_pages::data()
        .and_then(|d| d.board)
        .is_some_and(|p| p.is_today && p.show.is_empty() && super::sports::games_due(p.groups.iter().flat_map(|g| &g.games), now_utc));
    let load = H.with_borrow(|s| should_load_on_minute(sports_on, loading, has_due, s.last_day, today));
    if load {
        ask_today_all(laptop);
    }
}

fn publish_live(laptop: &LaptopWindow) {
    let fs = laptop.global::<FloatState>();
    let sb = laptop.global::<Scoreboard>();
    let sports_on = laptop.global::<SportsSettings>().get_tab_visible();
    let loading = sb.get_loading();
    let error_empty = sb.get_error().is_empty();
    let is_today = sb.get_is_today();
    let show = sb.get_show();
    let all_leagues = show.is_empty();
    let count = sb.get_live_cards().row_count();
    let now = Instant::now();
    let today = crate::clock::now_local().date();

    let on = H.with_borrow_mut(|s| {
        s.record_load(loading, error_empty, is_today, all_leagues, now, today);
        show_live(sports_on, is_today, &show, count, s.last_ok, now)
    });
    if on {
        fs.set_home_live_count(count as i32);
    }
    fs.set_home_live_on(on);
}

/// The page's focus targets, from what Slint already shows.
pub(super) fn page_targets(laptop: &LaptopWindow) -> Vec<Target> {
    let hs = laptop.global::<HomeState>();
    let fs = laptop.global::<FloatState>();
    let wo = hs.get_whats_on();
    let page = hs.get_hero_page();
    let hero = Hero {
        has_item: wo.has_item,
        is_app: wo.is_app,
        in_player: fs.get_home_in_player(),
        started: wo.progress > 0.0,
        page: &page,
    };
    targets(
        &buttons(hero),
        hs.get_up_next().row_count().min(4),
        leaf_showing(laptop),
        fs.get_home_live_on(),
        fs.get_home_added_on(),
    )
}

/// Fill the page. Keeps what's on screen while the app state is busy.
pub(super) fn sync(laptop: &LaptopWindow) {
    let Some(data) = crate::bridge::home_data() else { return };
    let fs = laptop.global::<FloatState>();
    let hs = laptop.global::<HomeState>();
    let wo = hs.get_whats_on();
    let now = crate::clock::now_local();
    let (clock, _) = crate::clock::format();

    fs.set_home_in_player(data.in_player);
    let started = wo.progress > 0.0;
    let times = data.position_ms.zip(data.duration_ms.filter(|d| *d > 0)).filter(|_| started && !wo.is_app);
    let (elapsed, total, note) = match times {
        Some((pos, dur)) => (format::duration(pos), format::duration(dur), short_left_note(pos, dur, now, clock)),
        // An app's line already says "Open on the TV".
        None if wo.is_app => Default::default(),
        None => (String::new(), String::new(), wo.status.to_string()),
    };
    fs.set_home_elapsed(elapsed.into());
    fs.set_home_total(total.into());
    fs.set_home_note(note.into());

    let info = laptop.global::<InfoState>();
    let second = if info.get_has_alert() {
        Some(info.get_alert_event().to_string())
    } else {
        rain_note(&data.hours, now, |h| crate::bridge::info::format_hour(h, clock))
    };
    let first = info.get_has_weather().then(|| info.get_condition().to_string());
    let line: Vec<String> = first.into_iter().chain(second).filter(|s| !s.is_empty()).collect();
    fs.set_home_weather(line.join(" · ").into());
    fs.set_home_date(now.format("%a, %b %-d").to_string().into());

    // Just added: hidden when its item id is already in the Up next row.
    let added = crate::bridge::just_added_item().filter(|_| hs.get_just_added().visible);
    let dup = added
        .as_ref()
        .is_some_and(|item| hs.get_up_next().iter().take(4).any(|c| c.key.as_str() == item.id.as_str()));
    match added.filter(|_| !dup) {
        Some(item) => {
            fs.set_home_added_on(true);
            fs.set_home_added_line(crate::up_next::up_next_meta(&item).into());
        }
        None => {
            fs.set_home_added_on(false);
            fs.set_home_added_line("".into());
        }
    }

    publish_live(laptop);

    let page = hs.get_hero_page();
    let hero = Hero { has_item: wo.has_item, is_app: wo.is_app, in_player: data.in_player, started, page: &page };
    let items: Vec<FloatButtonItem> = buttons(hero)
        .into_iter()
        .map(|(id, label)| FloatButtonItem { id: id.into(), label: label.into() })
        .collect();
    // Same buttons: keep the model, so a player update doesn't rebuild them under the pointer.
    let old = fs.get_home_buttons();
    if old.row_count() != items.len() || !old.iter().eq(items.iter().cloned()) {
        fs.set_home_buttons(ModelRc::new(VecModel::from(items)));
    }
}

/// OK or a click on a target.
pub(super) fn activate(laptop: &LaptopWindow, id: &str) {
    let hs = laptop.global::<HomeState>();
    match id {
        "hero:play" => hs.invoke_activate_hero(),
        "hero:restart" => laptop.global::<Dash>().invoke_transport("restart".into()),
        "hero:page" => {
            if let Some(item) = crate::bridge::hero_item() {
                let lib = laptop.global::<Library>();
                if laptop.global::<HomeState>().get_hero_page() == "movie" {
                    lib.invoke_open_movie(item.id.into());
                } else {
                    lib.invoke_open_show(item.id.into());
                }
            }
        }
        "card" => laptop.global::<TvUi>().invoke_tab_clicked(super::Section::Info.tab()),
        "sports" => super::open_sports_tab(laptop, "scoreboard"),
        "added" => super::open_just_added(laptop),
        _ => match id.strip_prefix("up:").and_then(|n| n.parse().ok()) {
            Some(i) => {
                if let Some(card) = hs.get_up_next().row_data(i) {
                    hs.invoke_activate_up_next(card.key);
                }
            }
            None => super::no_action(id),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::focus;
    use chrono::NaiveDate;
    use tvdash_core::config::ClockFormat;
    use tvdash_core::models::{HourWeather, ScoreboardGame};

    const MOVIE: Hero = Hero { has_item: true, is_app: false, in_player: true, started: true, page: "movie" };

    fn at(day: u32, h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap().and_hms_opt(h, m, 0).unwrap()
    }

    fn hour(at: NaiveDateTime, code: u8, pct: u8) -> HourWeather {
        HourWeather { at, temp: 40.0, code, is_day: false, precip_pct: Some(pct) }
    }

    fn go(t: &[Target], from: &str, dir: Dir) -> Go {
        let i = t.iter().position(|x| x.id == from).unwrap();
        let rects: Vec<Rect> = t.iter().map(|x| x.rect).collect();
        nav(t, i, dir).unwrap_or_else(|| focus::next(&rects, i, dir).map_or(Go::Below, Go::To))
    }

    #[test]
    fn buttons_by_hero() {
        let labels = |h: Hero| buttons(h).into_iter().map(|(_, l)| l).collect::<Vec<_>>();
        assert_eq!(labels(MOVIE), ["Resume", "From start", "Movie page"]);
        // Not in the player: there is nothing to restart.
        assert_eq!(labels(Hero { in_player: false, page: "show", ..MOVIE }), ["Resume", "Show page"]);
        assert_eq!(labels(Hero { started: false, page: "", ..MOVIE }), ["Play"]);
        assert_eq!(labels(Hero { is_app: true, page: "", ..MOVIE }), ["Open"]);
        assert_eq!(labels(Hero::default()), ["Browse Library"]);
    }

    #[test]
    fn arrows_follow_the_spec() {
        for hero in [MOVIE, Hero { in_player: false, page: "", ..MOVIE }] {
            let b = buttons(hero);
            let last = b.last().unwrap().0;

            // Without sports and without Just added (legacy layout).
            let t = targets(&b, 4, false, false, false);
            assert_eq!(go(&t, last, Dir::Right), Go::To(t.iter().position(|x| x.id == "card").unwrap()));
            assert_eq!(go(&t, "card", Dir::Left), Go::To(t.iter().position(|x| x.id == last).unwrap()));
            assert_eq!(go(&t, "card", Dir::Down), Go::To(t.iter().position(|x| x.id == "up:3").unwrap()));
            assert_eq!(go(&t, "hero:play", Dir::Down), Go::To(t.iter().position(|x| x.id == "up:0").unwrap()));
            assert_eq!(go(&t, "up:0", Dir::Up), Go::To(t.iter().position(|x| x.id == "hero:play").unwrap()));
            assert_eq!(go(&t, "up:2", Dir::Down), Go::Below);

            // With sports and Just added.
            let t = targets(&b, 4, false, true, true);
            let i = |id: &str| t.iter().position(|x| x.id == id).unwrap();
            assert_eq!(go(&t, last, Dir::Right), Go::To(i("card")));
            assert_eq!(go(&t, "card", Dir::Down), Go::To(i("sports")));
            assert_eq!(go(&t, "sports", Dir::Up), Go::To(i("card")));
            assert_eq!(go(&t, "sports", Dir::Left), Go::To(i(last)));
            assert_eq!(go(&t, "sports", Dir::Down), Go::To(i("added")));
            assert_eq!(go(&t, "up:3", Dir::Right), Go::To(i("added")));
            assert_eq!(go(&t, "added", Dir::Left), Go::To(i("up:3")));
            assert_eq!(go(&t, "added", Dir::Up), Go::To(i("sports")));
            assert_eq!(go(&t, "added", Dir::Down), Go::Below);
        }

        // Sports off, Just added on.
        let t = targets(&buttons(MOVIE), 1, false, false, true);
        let i = |id: &str| t.iter().position(|x| x.id == id).unwrap();
        assert_eq!(go(&t, "card", Dir::Down), Go::To(i("added")));
        assert_eq!(go(&t, "added", Dir::Up), Go::To(i("card")));
        assert_eq!(go(&t, "up:0", Dir::Right), Go::To(i("added")));
        assert_eq!(go(&t, "added", Dir::Left), Go::To(i("up:0")));

        // A single Up next card, no sports, no Just added.
        let t = targets(&buttons(MOVIE), 1, false, false, false);
        assert_eq!(go(&t, "card", Dir::Down), Go::To(t.iter().position(|x| x.id == "up:0").unwrap()));

        // 0 Up next cards, Just added on: Left stays put.
        let t = targets(&buttons(MOVIE), 0, false, true, true);
        assert_eq!(go(&t, "added", Dir::Left), Go::End);

        // Without any bottom-row cards: Down from card/sports goes to dock.
        let t = targets(&buttons(MOVIE), 0, false, false, false);
        assert_eq!(go(&t, "hero:page", Dir::Down), Go::Below);
        assert_eq!(go(&t, "card", Dir::Down), Go::Below);
        let t = targets(&buttons(MOVIE), 0, true, true, false);
        assert_eq!(go(&t, "sports", Dir::Down), Go::Below);
    }

    #[test]
    fn targets_stay_apart_and_above_the_dock() {
        for leaf in [false, true] {
            for sports in [false, true] {
                for added in [false, true] {
                    for up_n in [0, 1, 4] {
                        let t = targets(&buttons(MOVIE), up_n, leaf, sports, added);
                        assert_eq!(t[0].id, "hero:play");
                        for (i, a) in t.iter().enumerate() {
                            assert!(a.rect.y + a.rect.h <= 842.0, "{}", a.id);
                            // Exempt added, and sports when Leaf is showing (both fade out with open shelf).
                            let exempt = a.id.starts_with("up:")
                                || a.id == "added"
                                || (a.id == "sports" && leaf);
                            assert!(exempt || a.rect.y + a.rect.h < 482.0, "{}", a.id);
                            for b in &t[i + 1..] {
                                let (a, b) = (a.rect, b.rect);
                                assert!(
                                    a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y,
                                    "overlap between leaf={leaf} sports={sports} added={added} up_n={up_n}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn live_card_visibility() {
        let now = Instant::now();
        assert!(show_live(true, true, "", 2, Some(now), now));
        assert!(!show_live(true, true, "", 0, Some(now), now)); // nothing live
        assert!(!show_live(false, true, "", 2, Some(now), now)); // Sports hidden
        assert!(!show_live(true, false, "", 2, Some(now), now)); // another day
        assert!(!show_live(true, true, "nba", 2, Some(now), now)); // one league picked
        // Stale after 10 minutes without a successful load.
        assert!(!show_live(true, true, "", 2, Some(now), now + SCORES_STALE));
    }

    #[test]
    fn refresh_rules() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 29).unwrap();
        let next = NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
        let now = Instant::now();
        let g = |status: &str, start: Option<i64>| ScoreboardGame {
            key: String::new(),
            event_id: String::new(),
            sport: String::new(),
            league: String::new(),
            away_team_id: String::new(),
            home_team_id: String::new(),
            league_label: String::new(),
            status: status.into(),
            status_text: String::new(),
            period: None,
            display_clock: None,
            starts_at_utc: start,
            time_tbd: false,
            neutral_site: false,
            venue: String::new(),
            broadcasts: String::new(),
            last_observed_at_utc: None,
            away_periods: vec![],
            home_periods: vec![],
            header_text: String::new(),
            away_name: String::new(),
            away_rank: None,
            away_score: String::new(),
            away_winner: false,
            away_leading: false,
            away_logo_url: None,
            away_initials: String::new(),
            home_name: String::new(),
            home_rank: None,
            home_score: String::new(),
            home_winner: false,
            home_leading: false,
            home_logo_url: None,
            home_initials: String::new(),
            details_text: String::new(),
            warning_text: String::new(),
            source_url: None,
        };
        assert!(super::super::sports::games_due(&[g("live", None)], 100));
        assert!(super::super::sports::games_due(&[g("upcoming", Some(100))], 100));
        assert!(!super::super::sports::games_due(&[g("final", Some(50))], 100));

        assert!(should_load_on_minute(true, false, true, Some(day), day));
        assert!(should_load_on_minute(true, false, false, Some(day), next)); // new day
        assert!(!should_load_on_minute(true, true, true, Some(day), day)); // already running
        assert!(!should_load_on_minute(true, false, false, Some(day), day)); // only finished games
        assert!(!should_load_on_minute(false, false, true, Some(day), day)); // Sports hidden

        assert!(should_load_on_enter(true, false, None, None, now, day));
        assert!(!should_load_on_enter(true, false, Some(now), Some(day), now, day));
        assert!(should_load_on_enter(true, false, Some(now), Some(day), now + SCORES_AGE, day));
    }

    #[test]
    fn rain_note_looks_until_six_in_the_morning() {
        let hm = |h: u32| format!("{h} h");
        let now = at(23, 15, 45);
        let note = |hours: &[HourWeather], now| rain_note(hours, now, hm);
        assert_eq!(note(&[hour(at(24, 0, 0), 61, 60)], now).as_deref(), Some("light rain after midnight"));
        assert_eq!(note(&[hour(at(23, 21, 0), 73, 50)], now).as_deref(), Some("snow from 21 h"));
        // Too unlikely, cloudy only, after 6 AM, or already over.
        assert_eq!(note(&[hour(at(23, 21, 0), 61, 49)], now), None);
        assert_eq!(note(&[hour(at(23, 21, 0), 3, 90)], now), None);
        assert_eq!(note(&[hour(at(24, 6, 0), 61, 90)], now), None);
        assert_eq!(note(&[hour(at(23, 14, 0), 61, 90)], now), None);
        // Raining now: the condition says so.
        assert_eq!(note(&[hour(at(23, 15, 0), 61, 90), hour(at(23, 16, 0), 61, 90)], now), None);
        // After midnight the night ends the same morning.
        assert_eq!(note(&[hour(at(24, 5, 0), 61, 90)], at(24, 1, 0)).as_deref(), Some("light rain from 5 h"));
        assert_eq!(note(&[hour(at(24, 7, 0), 61, 90)], at(24, 1, 0)), None);
    }

    #[test]
    fn time_left_and_end() {
        // 58:39 into 1:45:00 at 3:45 PM.
        let note = left_note(3_519_000, 6_300_000, at(23, 15, 45), ClockFormat::H12);
        assert_eq!(note, "46 min left · ends 4:31 PM");
        let short = short_left_note(3_519_000, 6_300_000, at(23, 15, 45), ClockFormat::H12);
        assert_eq!(short, "46 m left · ends 4:31 PM");
    }
}
