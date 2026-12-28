//! The schedule, the scoreboard and the logos they show.

use slint::{ComponentHandle, Image, ModelRc, VecModel};
use tvdash_events::format::college_abbreviation;

use crate::{
    dashboards, LaptopWindow, Scoreboard, ScoreboardChoiceData, ScoreboardRowData, Sports, SportsChoiceData,
    SportsRowData,
};
use super::UiState;

fn bundled_league_logo(value: &str) -> Option<(Image, bool)> {
    use std::cell::OnceCell;
    use std::thread::LocalKey;

    thread_local! {
        static EFL: OnceCell<Option<Image>> = const { OnceCell::new() };
        static EPL: OnceCell<Option<Image>> = const { OnceCell::new() };
    }

    let lower = value.to_ascii_lowercase();
    let (cell, bytes, tall): (&'static LocalKey<OnceCell<Option<Image>>>, &'static [u8], bool) =
        if lower.contains("eng.2") || lower.contains("efl") || lower.contains("championship") {
            (&EFL, include_bytes!("../../../../assets/logos/leagues/efl-championship.png"), true)
        } else if lower.contains("eng.1") || lower.contains("epl") {
            (&EPL, include_bytes!("../../../../assets/logos/leagues/premier-league.png"), false)
        } else {
            return None;
        };
    let img = cell.with(|c| c.get_or_init(|| decode_bundled_png(bytes)).clone())?;
    Some((img, tall))
}

fn decode_bundled_png(bytes: &[u8]) -> Option<Image> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba, rgba.width(), rgba.height());
    Some(Image::from_rgba8(buf))
}

fn league_monogram(value: &str, label: &str) -> String {
    let lower = value.to_ascii_lowercase();
    if lower.contains("eng.2") || lower.contains("efl") || lower.contains("championship") {
        return "EFL".into();
    }
    if lower.contains("eng.1") || lower.contains("epl") {
        return "EPL".into();
    }
    let words: Vec<&str> = label.split_whitespace().collect();
    if words.len() >= 2 {
        let abbr: String = words
            .iter()
            .filter_map(|w| w.chars().next())
            .take(3)
            .map(|c| c.to_ascii_uppercase())
            .collect();
        if !abbr.is_empty() {
            return abbr;
        }
    }
    label
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(3)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Map a Sports/Scoreboard filter choice value to an ESPN CDN league (or NCAA) logo URL.
pub(crate) fn league_logo_url(value: &str) -> Option<&'static str> {
    let lower = value.to_ascii_lowercase();
    if lower == "top25" {
        return Some("https://a.espncdn.com/i/espn/misc_logos/500/ncaa.png");
    }
    if lower.contains("nfl") {
        return Some("https://a.espncdn.com/i/teamlogos/leagues/500/nfl.png");
    }
    if lower.contains("wnba") {
        return Some("https://a.espncdn.com/i/teamlogos/leagues/500/wnba.png");
    }
    if lower.contains("nba") {
        return Some("https://a.espncdn.com/i/teamlogos/leagues/500/nba.png");
    }
    if lower.contains("mlb") {
        return Some("https://a.espncdn.com/i/teamlogos/leagues/500/mlb.png");
    }
    if lower.contains("nhl") {
        return Some("https://a.espncdn.com/i/teamlogos/leagues/500/nhl.png");
    }
    if lower.contains("mls") || lower.contains("usa.1") {
        return Some("https://a.espncdn.com/i/teamlogos/leagues/500/mls.png");
    }
    if lower.contains("epl") || lower.contains("eng.1") {
        return Some("https://a.espncdn.com/i/leaguelogos/soccer/500/23.png");
    }
    if lower.contains("efl") || lower.contains("eng.2") || lower.contains("championship") {
        return Some("https://a.espncdn.com/i/leaguelogos/soccer/500/24.png");
    }
    if lower.contains("uefa.champions") || lower.contains("ucl") {
        return Some("https://a.espncdn.com/i/leaguelogos/soccer/500/2.png");
    }
    if lower.contains("college-football") || lower.contains("mens-college-basketball") || lower.contains("womens-college-basketball") || lower.contains("big12") {
        return Some("https://a.espncdn.com/i/espn/misc_logos/500/ncaa.png");
    }
    None
}

pub(super) fn refresh_sports(s: &UiState, laptop: &LaptopWindow) {
    let Some(page) = &s.sports_page else { return };
    let sp = laptop.global::<Sports>();
    let choices: Vec<SportsChoiceData> = page
        .choices
        .iter()
        .map(|c| {
            let bundled = bundled_league_logo(&c.value);
            let remote = if bundled.is_none() {
                league_logo_url(&c.value).and_then(|u| s.sports_logos.peek(&u.to_string()).cloned())
            } else {
                None
            };
            let (has_logo, logo_tall, logo) = match (bundled, remote) {
                (Some((img, tall)), _) => (true, tall, img),
                (None, Some(img)) => (true, false, img),
                (None, None) => (false, false, Image::default()),
            };
            SportsChoiceData {
                value: c.value.as_str().into(),
                label: c.label.as_str().into(),
                has_logo,
                logo_tall,
                logo,
                monogram: league_monogram(&c.value, &c.label).into(),
            }
        })
        .collect();
    let label = page
        .choices
        .iter()
        .find(|c| c.value == page.schedule)
        .map(|c| c.label.as_str())
        .unwrap_or("All schedules");

    let mut games: Vec<(usize, u32, crate::SportsGameRow)> = Vec::new();
    let mut rows = Vec::new();
    for (day_idx, day) in page.days.iter().enumerate() {
        rows.push(SportsRowData {
            kind: "day".into(),
            header_text: day.date_heading.as_str().into(),
            ..Default::default()
        });
        for lg in &day.leagues {
            let abbreviation = college_abbreviation(&lg.league);
            let league = abbreviation.unwrap_or(&lg.league);
            rows.push(SportsRowData {
                kind: "league".into(),
                header_text: league.into(),
                ..Default::default()
            });
            for g in &lg.games {
                games.push((
                    day_idx,
                    parse_game_time_minutes(&g.time_text),
                    crate::SportsGameRow {
                        day: day.date_heading.as_str().into(),
                        league: league.into(),
                        time: g.time_text.as_str().into(),
                        matchup: format!("{} vs {}", g.away_name, g.home_name).into(),
                        location: if g.city.is_empty() { g.venue.as_str() } else { g.city.as_str() }.into(),
                        place: if g.tv.is_empty() { g.venue.as_str() } else { g.tv.as_str() }.into(),
                        url: [&g.details_url, &g.stream_url, &g.stats_url]
                            .into_iter()
                            .flatten()
                            .find(|u| !u.is_empty())
                            .map(String::as_str)
                            .unwrap_or_default()
                            .into(),
                    },
                ));
                let away_logo = g.away_logo_url.as_ref().and_then(|u| s.sports_logos.peek(u));
                let home_logo = g.home_logo_url.as_ref().and_then(|u| s.sports_logos.peek(u));
                rows.push(SportsRowData {
                    kind: "game".into(),
                    game_id: g.id,
                    start_minute: g.starts_at_utc.map_or(0, |t| (t / 60) as i32),
                    day_heading: day.date_heading.as_str().into(),
                    header_text: Default::default(),
                    sport: abbreviation.unwrap_or(&g.sport).into(),
                    is_neutral: g.is_neutral,
                    away_name: g.away_name.as_str().into(),
                    away_label: g.away_label.as_str().into(),
                    away_has_logo: away_logo.is_some(),
                    away_logo: away_logo.cloned().unwrap_or_default(),
                    away_initials: g.away_initials.as_str().into(),
                    home_name: g.home_name.as_str().into(),
                    home_label: g.home_label.as_str().into(),
                    home_has_logo: home_logo.is_some(),
                    home_logo: home_logo.cloned().unwrap_or_default(),
                    home_initials: g.home_initials.as_str().into(),
                    time_text: g.time_text.as_str().into(),
                    is_tbd: g.is_tbd,
                    city: g.city.as_str().into(),
                    venue: g.venue.as_str().into(),
                    tv: g.tv.as_str().into(),
                    radio: g.radio.as_str().into(),
                    stats_url: g.stats_url.as_deref().unwrap_or_default().into(),
                    stream_url: g.stream_url.as_deref().unwrap_or_default().into(),
                    audio_url: g.audio_url.as_deref().unwrap_or_default().into(),
                    details_url: g.details_url.as_deref().unwrap_or_default().into(),
                });
            }
        }
    }

    let first_game_index = rows
        .iter()
        .position(|r| r.kind == "game")
        .map(|i| i as i32)
        .unwrap_or(-1);
    sp.set_schedule(page.schedule.as_str().into());
    sp.set_schedule_label(label.into());
    sp.set_choices(ModelRc::new(VecModel::from(choices)));
    sp.set_total_count(page.total_count as i32);
    sp.set_page(page.page as i32);
    sp.set_total_pages(page.total_pages as i32);
    sp.set_last_updated(page.last_updated.as_str().into());
    sp.set_first_game_index(first_game_index);
    sp.set_rows(ModelRc::new(VecModel::from(rows)));
    games.sort_by_key(|(day_idx, mins, _)| (*day_idx, *mins));
    let games: Vec<crate::SportsGameRow> = games.into_iter().map(|(_, _, g)| g).collect();
    sp.set_games(ModelRc::new(VecModel::from(games)));
    dashboards::current(laptop).sports_changed(laptop);
}

/// Parse display times like `"3:05 P.M. CT"`, `"12:00 A.M. CT"` into minutes since midnight
/// for chronological sorting. Unknown/TBD times sort to the end of their day.
fn parse_game_time_minutes(s: &str) -> u32 {
    let lower = s.trim().to_ascii_lowercase();
    let is_pm = lower.contains("p.m") || lower.contains("pm");
    let is_am = lower.contains("a.m") || lower.contains("am");
    let Some(colon) = lower.find(':') else { return u32::MAX };
    let hh_str: String = lower[..colon].chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect();
    let mm_str: String = lower[colon + 1..].chars().take_while(|c| c.is_ascii_digit()).collect();
    let (Ok(mut hh), Ok(mm)) = (hh_str.parse::<u32>(), mm_str.parse::<u32>()) else { return u32::MAX };
    if is_pm && hh < 12 {
        hh += 12;
    } else if is_am && hh == 12 {
        hh = 0;
    }
    hh * 60 + mm
}

pub(super) fn refresh_scoreboard(s: &UiState, laptop: &LaptopWindow) {
    let Some(page) = &s.scoreboard_page else { return };
    let sb = laptop.global::<Scoreboard>();
    let choices: Vec<ScoreboardChoiceData> = page
        .choices
        .iter()
        .map(|c| {
            let bundled = bundled_league_logo(&c.value);
            let remote = if bundled.is_none() {
                league_logo_url(&c.value).and_then(|u| s.sports_logos.peek(&u.to_string()).cloned())
            } else {
                None
            };
            let (has_logo, logo_tall, logo) = match (bundled, remote) {
                (Some((img, tall)), _) => (true, tall, img),
                (None, Some(img)) => (true, false, img),
                (None, None) => (false, false, Image::default()),
            };
            ScoreboardChoiceData {
                value: c.value.as_str().into(),
                label: c.label.as_str().into(),
                group: c.group.as_str().into(),
                has_logo,
                logo_tall,
                logo,
                monogram: league_monogram(&c.value, &c.label).into(),
            }
        })
        .collect();
    let show_label = page
        .choices
        .iter()
        .find(|c| c.value == page.show)
        .map(|c| c.label.as_str())
        .unwrap_or("All sports");

    let mut rows = Vec::new();
    let mut next_focus_id = 2i32;
    for group in &page.groups {
        rows.push(ScoreboardRowData {
            kind: "group".into(),
            focus_id: -1,
            group_title: group.title.as_str().into(),
            group_subtitle: group.subtitle.as_str().into(),
            is_live: group.is_live,
            ..Default::default()
        });
        for g in &group.games {
            let away_logo = g.away_logo_url.as_ref().and_then(|u| s.sports_logos.peek(u));
            let home_logo = g.home_logo_url.as_ref().and_then(|u| s.sports_logos.peek(u));
            let away_display = match g.away_rank {
                Some(r) => format!("#{r} {}", g.away_name),
                None => g.away_name.clone(),
            };
            let home_display = match g.home_rank {
                Some(r) => format!("#{r} {}", g.home_name),
                None => g.home_name.clone(),
            };
            let focus_id = next_focus_id;
            next_focus_id += 1;
            rows.push(ScoreboardRowData {
                kind: "game".into(),
                focus_id,
                event_id: g.event_id.as_str().into(),
                league_label: college_abbreviation(&g.league).unwrap_or(&g.league_label).into(),
                status: g.status.as_str().into(),
                header_text: g.header_text.as_str().into(),
                away_name: away_display.into(),
                away_score: g.away_score.as_str().into(),
                away_winner: g.away_winner,
                away_leading: g.away_leading,
                away_has_logo: away_logo.is_some(),
                away_logo: away_logo.cloned().unwrap_or_default(),
                away_initials: g.away_initials.as_str().into(),
                home_name: home_display.into(),
                home_score: g.home_score.as_str().into(),
                home_winner: g.home_winner,
                home_leading: g.home_leading,
                home_has_logo: home_logo.is_some(),
                home_logo: home_logo.cloned().unwrap_or_default(),
                home_initials: g.home_initials.as_str().into(),
                details_text: g.details_text.as_str().into(),
                warning_text: g.warning_text.as_str().into(),
                source_url: g.source_url.as_deref().unwrap_or_default().into(),
                ..Default::default()
            });
        }
    }

    let first_game_index = rows
        .iter()
        .position(|r| r.kind == "game")
        .map(|i| i as i32)
        .unwrap_or(-1);
    sb.set_day(page.day.as_str().into());
    sb.set_day_label(page.day_label.as_str().into());
    sb.set_prev_day(page.prev_day.as_str().into());
    sb.set_next_day(page.next_day.as_str().into());
    sb.set_is_today(page.is_today);
    sb.set_show(page.show.as_str().into());
    sb.set_show_label(show_label.into());
    sb.set_final_only(page.final_only);
    sb.set_choices(ModelRc::new(VecModel::from(choices)));
    sb.set_coverage_warning(page.coverage_warning.as_str().into());
    sb.set_empty_message(page.empty_message.as_str().into());
    sb.set_first_game_index(first_game_index);
    sb.set_rows(ModelRc::new(VecModel::from(rows)));

    // Build shared ScoreboardView (§10)
    let tz = s.tz.unwrap_or(chrono_tz::America::Chicago);
    let now_local = chrono::Utc::now().with_timezone(&tz);
    let clock = s.clock.unwrap_or(tvdash_core::config::ClockFormat::H24);
    let view = crate::scoreboard_view::build_view(page, &page.show, now_local, clock);

    let mut pill_id = 7i32; // 0..1 tabs, 2..6 controls, 7.. card pills
    let slint_groups: Vec<crate::ScoreGroup> = view
        .groups
        .into_iter()
        .map(|grp| {
            let cards: Vec<crate::ScoreCard> = grp
                .cards
                .into_iter()
                .map(|c| {
                    let has_url = c.game_url.as_ref().is_some_and(|u| !u.is_empty());
                    let game_focus_id = if has_url {
                        let id = pill_id;
                        pill_id += 1;
                        id
                    } else {
                        -1
                    };
                    let to_side = |side: crate::scoreboard_view::SideView| {
                        let logo = side.logo_url.as_ref().and_then(|u| s.sports_logos.peek(u)).cloned();
                        let periods: Vec<slint::SharedString> =
                            side.periods.into_iter().map(Into::into).collect();
                        let team_color = side.logo_url.as_ref().and_then(|u| s.sports_hues.get(u))
                            .map(|h| crate::tint::hsl(h.degrees, h.saturation, 0.34))
                            .unwrap_or_else(|| slint::Color::from_rgb_u8(42, 46, 57));
                        crate::ScoreSide {
                            team_color,
                            rank: side.rank.into(),
                            short: side.short.into(),
                            full: side.full.into(),
                            initials: side.initials.into(),
                            has_logo: logo.is_some(),
                            logo: logo.unwrap_or_default(),
                            periods: ModelRc::new(VecModel::from(periods)),
                            total: side.total.into(),
                            emphasis: match side.emphasis {
                                crate::scoreboard_view::Emphasis::Lead => crate::ScoreEmphasis::Lead,
                                crate::scoreboard_view::Emphasis::Trail => crate::ScoreEmphasis::Trail,
                                crate::scoreboard_view::Emphasis::Even => crate::ScoreEmphasis::Even,
                            },
                        }
                    };
                    let p_labels: Vec<slint::SharedString> =
                        c.period_labels.into_iter().map(Into::into).collect();
                    crate::ScoreCard {
                        progress: c.progress,
                        event_id: c.event_id.into(),
                        league: college_abbreviation(&c.league).unwrap_or(&c.league).into(),
                        filter_league: c.league.into(),
                        status: c.status.into(),
                        tone: match c.tone {
                            crate::scoreboard_view::StatusTone::Live => crate::ScoreTone::Live,
                            crate::scoreboard_view::StatusTone::Upcoming => crate::ScoreTone::Upcoming,
                            crate::scoreboard_view::StatusTone::Final => crate::ScoreTone::Final,
                            crate::scoreboard_view::StatusTone::Muted => crate::ScoreTone::Muted,
                        },
                        period_labels: ModelRc::new(VecModel::from(p_labels)),
                        away: to_side(c.away),
                        home: to_side(c.home),
                        meta: c.meta.into(),
                        game_url: c.game_url.unwrap_or_default().into(),
                        game_focus_id,
                    }
                })
                .collect();
            crate::ScoreGroup {
                is_live: grp.kind == crate::scoreboard_view::GroupKind::Live,
                is_postponed: grp.kind == crate::scoreboard_view::GroupKind::Postponed,
                title: grp.title.into(),
                count: grp.count.into(),
                cards: ModelRc::new(VecModel::from(cards)),
            }
        })
        .collect();

    let mut live_lines: Vec<slint::SharedString> = Vec::new();
    for grp in &slint_groups {
        if grp.is_live {
            for c in slint::Model::iter(&grp.cards) {
                let away = c.away.short.to_lowercase();
                let home = c.home.short.to_lowercase();
                let status = c.status.to_lowercase();
                let line = if !c.away.total.is_empty() || !c.home.total.is_empty() {
                    format!("{away} {}–{} {home} · {status}", c.away.total, c.home.total)
                } else {
                    format!("{away} vs {home} · {status}")
                };
                live_lines.push(line.into());
            }
        }
    }

    sb.set_date_label(view.date_label.into());
    sb.set_fresh(view.fresh.into());
    sb.set_stale(view.stale);
    let by_kind = |pick: &dyn Fn(&crate::ScoreGroup) -> bool| -> Vec<crate::ScoreCard> {
        slint_groups.iter().filter(|g| pick(g)).flat_map(|g| slint::Model::iter(&g.cards)).collect()
    };
    sb.set_live_cards(ModelRc::new(VecModel::from(by_kind(&|g| g.is_live))));
    sb.set_upcoming_cards(ModelRc::new(VecModel::from(by_kind(&|g| g.title == "Upcoming"))));
    let mut finals = by_kind(&|g| g.title == "Final");
    finals.extend(by_kind(&|g| g.is_postponed));
    sb.set_final_cards(ModelRc::new(VecModel::from(finals)));
    sb.set_groups(ModelRc::new(VecModel::from(slint_groups)));
    sb.set_live_lines(ModelRc::new(VecModel::from(live_lines)));
    dashboards::current(laptop).sports_changed(laptop);
}
