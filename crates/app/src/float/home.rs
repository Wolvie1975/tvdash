//! Float Home (docs/float-dock/float-dock-build-spec.md §4): hero, Up next and one time card.
//! Fills the Home part of `FloatState` and lists the page's focus targets.

use chrono::{NaiveDateTime, TimeDelta, Timelike};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use tvdash_core::models::HourWeather;
use tvdash_widgets::weather::{condition, weather_glyph};

use super::Target;
use crate::focus::{Dir, Rect};
use crate::format;
use crate::{Dash, FloatButtonItem, FloatState, HomeState, InfoState, LaptopWindow, Library, TvUi};
use crate::words;

const BUTTON_Y: f32 = 370.0;
const BUTTON_H: f32 = 66.0;
const BUTTON_GAP: f32 = 14.0;
/// Always the full height, also when the card is drawn shorter without its Leaf part: at 220 px it
/// would end above the buttons, and Down would go to them instead of Up next or the dock.
const CARD: Rect = Rect { x: 1380.0, y: 60.0, w: 430.0, h: 340.0 };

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

fn targets(buttons: &[(&'static str, &'static str)], up_n: usize) -> Vec<Target> {
    let mut x = 110.0;
    let mut out = Vec::new();
    for (i, (id, label)) in buttons.iter().enumerate() {
        let w = button_w(label, i == 0);
        out.push(Target { id: (*id).into(), rect: Rect { x, y: BUTTON_Y, w, h: BUTTON_H } });
        x += w + BUTTON_GAP;
    }
    out.push(Target { id: "card".into(), rect: CARD });
    out.extend((0..up_n).map(|i| Target {
        id: format!("up:{i}"),
        rect: Rect { x: 110.0 + i as f32 * 270.0, y: 606.0, w: 250.0, h: 140.0 },
    }));
    out
}

/// Moves the nearest-tile search gets wrong: the hero's row and the time card are neighbours,
/// although Up next is closer.
pub(super) fn nav(targets: &[Target], from: usize, dir: Dir) -> Option<usize> {
    let card = targets.iter().position(|t| t.id == "card")?;
    match dir {
        Dir::Right if from + 1 == card => Some(card),
        Dir::Left if from == card => card.checked_sub(1),
        _ => None,
    }
}

/// "light rain after midnight": the first hour before 6 AM with rain or snow at 50 % or more.
/// Nothing when that's the current hour, since the condition already says so.
fn rain_note(hours: &[HourWeather], now: NaiveDateTime, hm: impl Fn(u32) -> String) -> Option<String> {
    let six = now.date().and_hms_opt(6, 0, 0)?;
    let end = if now < six { six } else { six + TimeDelta::days(1) };
    let first = hours.iter().filter(|h| h.at + TimeDelta::hours(1) > now && h.at < end).find(|h| {
        h.precip_pct.is_some_and(|p| p >= 50)
            && matches!(weather_glyph(h.code, h.is_day), "rain" | "drizzle" | "snow" | "sleet" | "storm")
    })?;
    if first.at <= now {
        return None;
    }
    let what = condition(first.code).to_lowercase();
    Some(match first.at.hour() {
        0 => format!("{what} after midnight"),
        h => format!("{what} from {}", hm(h)),
    })
}

/// "46 min left · ends 4:31 PM"
pub(super) fn left_note(position_ms: u64, duration_ms: u64, now: NaiveDateTime, clock: tvdash_core::config::ClockFormat) -> String {
    let left = duration_ms.saturating_sub(position_ms);
    let ends = now + TimeDelta::milliseconds(left.min(i64::MAX as u64) as i64);
    format!("{} left · ends {}", format::length(left), format::hm(ends, clock))
}

/// The page's focus targets, from what Slint already shows.
pub(super) fn page_targets(laptop: &LaptopWindow) -> Vec<Target> {
    let hs = laptop.global::<HomeState>();
    let wo = hs.get_whats_on();
    let page = laptop.global::<HomeState>().get_hero_page();
    let hero = Hero {
        has_item: wo.has_item,
        is_app: wo.is_app,
        in_player: laptop.global::<FloatState>().get_home_in_player(),
        started: wo.progress > 0.0,
        page: &page,
    };
    targets(&buttons(hero), hs.get_up_next().row_count().min(4))
}

/// Fill the page. Keeps what's on screen while the app state is busy.
pub(super) fn sync(laptop: &LaptopWindow) {
    let Some(data) = crate::bridge::float_home_data() else { return };
    let fs = laptop.global::<FloatState>();
    let wo = laptop.global::<HomeState>().get_whats_on();
    let now = crate::clock::now_local();
    let (clock, _) = crate::clock::format();

    fs.set_home_in_player(data.in_player);
    let started = wo.progress > 0.0;
    let times = data.position_ms.zip(data.duration_ms.filter(|d| *d > 0)).filter(|_| started && !wo.is_app);
    let (elapsed, total, note) = match times {
        Some((pos, dur)) => (format::duration(pos), format::duration(dur), left_note(pos, dur, now, clock)),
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

    let page = laptop.global::<HomeState>().get_hero_page();
    let hero =
        Hero { has_item: wo.has_item, is_app: wo.is_app, in_player: data.in_player, started, page: &page };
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

    const MOVIE: Hero = Hero { has_item: true, is_app: false, in_player: true, started: true, page: "movie" };

    fn at(day: u32, h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap().and_hms_opt(h, m, 0).unwrap()
    }

    fn hour(at: NaiveDateTime, code: u8, pct: u8) -> HourWeather {
        HourWeather { at, temp: 40.0, code, is_day: false, precip_pct: Some(pct) }
    }

    fn go(t: &[Target], from: &str, dir: Dir) -> Option<String> {
        let i = t.iter().position(|x| x.id == from).unwrap();
        let rects: Vec<Rect> = t.iter().map(|x| x.rect).collect();
        nav(t, i, dir).or_else(|| focus::next(&rects, i, dir)).map(|n| t[n].id.clone())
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
            let t = targets(&b, 4);
            assert_eq!(go(&t, last, Dir::Right).as_deref(), Some("card"));
            assert_eq!(go(&t, "card", Dir::Left).as_deref(), Some(last));
            assert_eq!(go(&t, "card", Dir::Down).as_deref(), Some("up:3"));
            assert_eq!(go(&t, "hero:play", Dir::Down).as_deref(), Some("up:0"));
            assert_eq!(go(&t, "up:0", Dir::Up).as_deref(), Some("hero:play"));
            // Below Up next is the dock.
            assert_eq!(go(&t, "up:2", Dir::Down), None);
        }
        // A single Up next card is far from the time card, but still the next one down.
        let t = targets(&buttons(MOVIE), 1);
        assert_eq!(go(&t, "card", Dir::Down).as_deref(), Some("up:0"));
        // Without Up next the dock comes straight after the buttons and the card.
        let t = targets(&buttons(MOVIE), 0);
        assert_eq!(go(&t, "hero:page", Dir::Down), None);
        assert_eq!(go(&t, "card", Dir::Down), None);
    }

    #[test]
    fn targets_stay_apart_and_above_the_dock() {
        let t = targets(&buttons(MOVIE), 4);
        assert_eq!(t[0].id, "hero:play");
        for (i, a) in t.iter().enumerate() {
            assert!(a.rect.y + a.rect.h <= 842.0, "{}", a.id);
            // The open shelf (y 482) never covers the buttons or the card.
            assert!(a.id.starts_with("up:") || a.rect.y + a.rect.h < 482.0, "{}", a.id);
            for b in &t[i + 1..] {
                let (a, b) = (a.rect, b.rect);
                assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y);
            }
        }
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
    }
}
