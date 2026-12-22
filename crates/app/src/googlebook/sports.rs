//! Googlebook Sports (spec §6.10, boards GbookSports2 / GbookComp): Scoreboard | Competitions
//! segments and filter chips, a big card, other live cards, and Upcoming / Final rows.
//! Scoreboard data is `Scoreboard` (live / upcoming / final cards); Competitions is the
//! `Sports` schedule. Chips come straight from each one's `choices` (no sample categories).
//!
//! Targets: `seg:sb`, `seg:comp`, `chip:<i>`, `big`, `live:<i>`, `up:<i>`, `fin:<i>`.

use slint::{Color, ComponentHandle, Model, ModelRc, VecModel};

use super::Target;
use crate::focus::Rect;
use crate::{GbChipItem, GbGame, GbSports, LaptopWindow, ScoreCard, ScoreEmphasis, ScoreTone, Scoreboard, Sports, TvUi};

const SEG_SB: Rect = Rect { x: 232.0, y: 150.0, w: 175.0, h: 60.0 };
const SEG_COMP: Rect = Rect { x: 411.0, y: 150.0, w: 185.0, h: 60.0 };
const CHIP_X0: f32 = 624.0;
const CHIP_RIGHT: f32 = 1824.0;
const CHIP_Y: f32 = 154.0;
const CHIP_H: f32 = 52.0;
const CHIP_GAP: f32 = 10.0;
const BIG: Rect = Rect { x: 232.0, y: 250.0, w: 1010.0, h: 210.0 };
const SIDE_X: f32 = 1304.0;
const SIDE_W: f32 = 520.0;
const SIDE_Y: f32 = 250.0;
const SIDE_H: f32 = 158.0;
const SIDE_DY: f32 = 177.0;
/// Other live cards in the right column.
pub const SIDE_CARDS: usize = 2;
const UP_X: f32 = 232.0;
const UP_W: f32 = 1010.0;
const ROW_Y0: f32 = 599.0; // Upcoming's first row
const ROW_H: f32 = 74.0;
const ROW_DY: f32 = 84.0;
/// Upcoming rows on screen.
pub const UP_ROWS: usize = 5;
const PAGE_BOTTOM: f32 = 1024.0;

/// Chip width for a label (design px).
pub fn chip_w(label: &str) -> f32 {
    (label.chars().count() as f32 * 11.5 + 56.0).max(76.0)
}

/// Lay chips out from x 624, in one row, starting at chip `first`: (index, x, w) of those that fit.
pub fn chip_layout(labels: &[String], first: usize) -> Vec<(usize, f32, f32)> {
    let mut x = CHIP_X0;
    let mut out = Vec::new();
    for (i, l) in labels.iter().enumerate().skip(first) {
        let w = chip_w(l);
        if x + w > CHIP_RIGHT {
            break;
        }
        out.push((i, x, w));
        x += w + CHIP_GAP;
    }
    out
}

/// First chip so `sel` is on screen.
pub fn chip_first(labels: &[String], first: usize, sel: usize) -> usize {
    let mut first = first.min(sel);
    while first < sel && !chip_layout(labels, first).iter().any(|&(i, ..)| i == sel) {
        first += 1;
    }
    first
}

/// Share of a game played, from its status (`Q2 3:05`, `P3`, `Top 5th`, `Half`, `OT`).
/// The scoreboard has no clock fraction, so this is an estimate per period.
pub fn game_fraction(status: &str, league: &str) -> f32 {
    let s = status.to_ascii_uppercase();
    if s.contains("OT") || s.contains("SO") {
        return 0.97;
    }
    if s.contains("HALF") || s == "HT" {
        return 0.5;
    }
    let num_after = |prefix: char| -> Option<f32> {
        let i = s.find(prefix)?;
        s[i + 1..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<f32>().ok()
    };
    if let Some(q) = num_after('Q') {
        return ((q - 0.5) / 4.0).clamp(0.02, 0.98);
    }
    if let Some(p) = num_after('P') {
        return ((p - 0.5) / 3.0).clamp(0.02, 0.98);
    }
    if s.starts_with("TOP") || s.starts_with("BOT") || s.starts_with("MID") || s.starts_with("END") {
        let n: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
        if let Ok(inning) = n.parse::<f32>() {
            return (inning / 9.0).clamp(0.02, 0.98);
        }
    }
    let l = league.to_ascii_uppercase();
    if l.contains("SOCCER") || l.contains("MLS") || l.contains("EPL") {
        if let Some(min) = s.split('\'').next().and_then(|m| m.trim().parse::<f32>().ok()) {
            return (min / 90.0).clamp(0.02, 0.98);
        }
    }
    0.5
}

/// A steady team colour from its name (the boards' coloured logo discs).
pub fn team_color(name: &str) -> Color {
    const SWATCHES: [(u8, u8, u8); 10] = [
        (0x1E, 0x4D, 0x5C),
        (0x3B, 0x2A, 0x6B),
        (0x7A, 0x1F, 0x2B),
        (0x1F, 0x3F, 0x7A),
        (0x2E, 0x5E, 0x3A),
        (0x8A, 0x4B, 0x12),
        (0x5A, 0x2D, 0x5E),
        (0x14, 0x5C, 0x66),
        (0x6B, 0x5B, 0x1E),
        (0x45, 0x4A, 0x52),
    ];
    let h = name.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
    let (r, g, b) = SWATCHES[(h as usize) % SWATCHES.len()];
    Color::from_rgb_u8(r, g, b)
}

fn game_from_card(c: &ScoreCard, next: bool) -> GbGame {
    let live = c.tone == ScoreTone::Live;
    let finished = c.tone == ScoreTone::Final;
    let status = if next { format!("NEXT · {}", c.status) } else { c.status.to_string() };
    GbGame {
        league: c.league.clone(),
        title: c.meta.clone(),
        status: status.into(),
        live,
        show_score: live || finished,
        away_abbr: if c.away.initials.is_empty() { c.away.short.clone() } else { c.away.initials.clone() },
        away_logo: c.away.logo.clone(),
        away_has_logo: c.away.has_logo,
        away_color: team_color(&c.away.full),
        away_score: c.away.total.clone(),
        away_win: c.away.emphasis == ScoreEmphasis::Lead,
        home_abbr: if c.home.initials.is_empty() { c.home.short.clone() } else { c.home.initials.clone() },
        home_logo: c.home.logo.clone(),
        home_has_logo: c.home.has_logo,
        home_color: team_color(&c.home.full),
        home_score: c.home.total.clone(),
        home_win: c.home.emphasis == ScoreEmphasis::Lead,
        matchup: format!("{} at {}", c.away.short, c.home.short).into(),
        fraction: if live { game_fraction(&c.status, &c.league) } else { -1.0 },
        url: c.game_url.clone(),
        url_label: format!("{} vs {}", c.away.full, c.home.full).into(),
        ..Default::default()
    }
}

fn model_vec<T: Clone + 'static>(m: &ModelRc<T>) -> Vec<T> {
    (0..m.row_count()).filter_map(|i| m.row_data(i)).collect()
}

/// Keep `sel` in a window of `rows` starting at `first`.
fn keep_visible(first: usize, sel: usize, n: usize, rows: usize) -> usize {
    let first = if sel < first { sel } else if sel >= first + rows { sel + 1 - rows } else { first };
    first.min(n.saturating_sub(rows))
}

/// Load the shown tab once (every reply carries its chips, so no chips = never loaded).
fn ensure_loaded(laptop: &LaptopWindow, comp: bool) {
    if comp {
        let sp = laptop.global::<Sports>();
        if sp.get_choices().row_count() == 0 && !sp.get_loading() && sp.get_error().is_empty() {
            sp.invoke_load(sp.get_schedule(), 0);
        }
    } else {
        let sb = laptop.global::<Scoreboard>();
        if sb.get_choices().row_count() == 0 && !sb.get_loading() && sb.get_error().is_empty() {
            sb.invoke_load(sb.get_day(), sb.get_show(), sb.get_final_only());
        }
    }
}

/// Fill `GbSports`; targets and the start (the big card, else the first chip).
pub fn sync(laptop: &LaptopWindow, focused: &str) -> (Vec<Target>, String) {
    let comp = laptop.global::<TvUi>().get_sports_tab() == "competitions";
    ensure_loaded(laptop, comp);
    let gs = laptop.global::<GbSports>();
    let sb = laptop.global::<Scoreboard>();
    let sp = laptop.global::<Sports>();
    gs.set_comp(comp);

    // Chips: (value, label, current) straight from the loaded tab's choices.
    let chips: Vec<(String, String, bool)> = if comp {
        model_vec(&sp.get_choices()).into_iter().map(|c| (c.value.to_string(), c.label.to_string(), c.value == sp.get_schedule())).collect()
    } else {
        model_vec(&sb.get_choices()).into_iter().map(|c| (c.value.to_string(), c.label.to_string(), c.value == sb.get_show())).collect()
    };
    let labels: Vec<String> = chips.iter().map(|c| c.1.clone()).collect();
    let current = chips.iter().position(|c| c.2).unwrap_or(0);
    let chip_sel = focused.strip_prefix("chip:").and_then(|s| s.parse::<usize>().ok()).unwrap_or(current);
    let first_chip = chip_first(&labels, gs.get_chip_first().max(0) as usize, chip_sel);
    gs.set_chip_first(first_chip as i32);
    let laid = chip_layout(&labels, first_chip);
    gs.set_chips(ModelRc::new(VecModel::from(
        laid.iter()
            .map(|&(i, x, w)| GbChipItem { index: i as i32, label: chips[i].1.clone().into(), x, w, current: i == current || (chips.iter().all(|c| !c.2) && i == 0) })
            .collect::<Vec<_>>(),
    )));

    let mut t = vec![Target { id: "seg:sb".into(), rect: SEG_SB }, Target { id: "seg:comp".into(), rect: SEG_COMP }];
    for &(i, x, w) in &laid {
        t.push(Target { id: format!("chip:{i}"), rect: Rect { x, y: CHIP_Y, w, h: CHIP_H } });
    }

    // Cards and rows.
    let (big, side, up, fin): (Option<GbGame>, Vec<GbGame>, Vec<GbGame>, Vec<GbGame>) = if comp {
        let games: Vec<GbGame> = model_vec(&sp.get_games())
            .into_iter()
            .map(|g| GbGame {
                league: g.league.clone(),
                title: g.matchup.clone(),
                matchup: g.matchup.clone(),
                status: g.time.clone(),
                sub: [g.league.to_string(), g.day.to_string()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ").into(),
                stage: [g.day.to_string(), g.time.to_string(), g.place.to_string()]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ")
                    .into(),
                mono: g.league.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into(),
                away_color: team_color(&g.league),
                url: g.url.clone(),
                url_label: g.matchup,
                fraction: -1.0,
                ..Default::default()
            })
            .collect();
        let mut it = games.into_iter();
        let big = it.next();
        let side: Vec<GbGame> = it.by_ref().take(SIDE_CARDS).collect();
        (big, side, it.collect(), Vec::new())
    } else {
        let live: Vec<ScoreCard> = model_vec(&sb.get_live_cards());
        let mut upcoming: Vec<ScoreCard> = model_vec(&sb.get_upcoming_cards());
        let finals: Vec<ScoreCard> = model_vec(&sb.get_final_cards());
        // No live games → the next game takes the big card.
        let big = if let Some(c) = live.first() {
            Some(game_from_card(c, false))
        } else if !upcoming.is_empty() {
            Some(game_from_card(&upcoming.remove(0), true))
        } else {
            None
        };
        let side = live.iter().skip(1).take(SIDE_CARDS).map(|c| game_from_card(c, false)).collect();
        (big, side, upcoming.iter().map(|c| game_from_card(c, false)).collect(), finals.iter().map(|c| game_from_card(c, false)).collect())
    };

    if let Some(b) = &big {
        gs.set_big(b.clone());
        t.push(Target { id: "big".into(), rect: BIG });
    }
    gs.set_has_big(big.is_some());
    for i in 0..side.len() {
        t.push(Target { id: format!("live:{i}"), rect: Rect { x: SIDE_X, y: SIDE_Y + i as f32 * SIDE_DY, w: SIDE_W, h: SIDE_H } });
    }
    // Final / Results list under the side cards.
    let fin_y = SIDE_Y + side.len() as f32 * SIDE_DY + if side.is_empty() { 0.0 } else { 40.0 };
    let fin_rows = (((PAGE_BOTTOM - (fin_y + 48.0)) / ROW_DY).floor() as usize).max(1);
    let up_first = focused
        .strip_prefix("up:")
        .and_then(|s| s.parse::<usize>().ok())
        .map_or(gs.get_up_first().max(0) as usize, |i| keep_visible(gs.get_up_first().max(0) as usize, i, up.len(), UP_ROWS))
        .min(up.len().saturating_sub(UP_ROWS));
    let fin_first = focused
        .strip_prefix("fin:")
        .and_then(|s| s.parse::<usize>().ok())
        .map_or(gs.get_fin_first().max(0) as usize, |i| keep_visible(gs.get_fin_first().max(0) as usize, i, fin.len(), fin_rows))
        .min(fin.len().saturating_sub(fin_rows));
    for i in 0..up.len() {
        let k = i as f32 - up_first as f32;
        t.push(Target { id: format!("up:{i}"), rect: Rect { x: UP_X, y: ROW_Y0 + k * ROW_DY, w: UP_W, h: ROW_H } });
    }
    for i in 0..fin.len() {
        let k = i as f32 - fin_first as f32;
        t.push(Target { id: format!("fin:{i}"), rect: Rect { x: SIDE_X, y: fin_y + 48.0 + k * ROW_DY, w: SIDE_W, h: ROW_H } });
    }
    gs.set_up_first(up_first as i32);
    gs.set_fin_first(fin_first as i32);
    gs.set_up_rows(UP_ROWS as i32);
    gs.set_fin_rows(fin_rows as i32);
    gs.set_fin_y(fin_y);
    gs.set_side(ModelRc::new(VecModel::from(side)));
    gs.set_upcoming(ModelRc::new(VecModel::from(up)));
    gs.set_finals(ModelRc::new(VecModel::from(fin)));
    gs.set_empty(
        if comp {
            if sp.get_loading() { "Loading…".to_string() } else if !sp.get_error().is_empty() { sp.get_error().to_string() } else { "No events scheduled".into() }
        } else if sb.get_loading() {
            "Loading…".into()
        } else if !sb.get_error().is_empty() {
            sb.get_error().to_string()
        } else if !sb.get_empty_message().is_empty() {
            sb.get_empty_message().to_string()
        } else {
            "No games today".into()
        }
        .into(),
    );

    let start = if big.is_some() { "big".to_string() } else { format!("chip:{current}") };
    (t, start)
}

pub fn on_focus(id: &str) -> bool {
    id.starts_with("up:") || id.starts_with("fin:") || id.starts_with("chip:")
}

/// OK on a Sports target. Returns an id to focus (switching tabs).
pub fn activate(laptop: &LaptopWindow, id: &str) -> Option<String> {
    let tv = laptop.global::<TvUi>();
    let gs = laptop.global::<GbSports>();
    let comp = tv.get_sports_tab() == "competitions";
    match id {
        "seg:sb" | "seg:comp" => {
            let tab = if id == "seg:sb" { "scoreboard" } else { "competitions" };
            if tv.get_sports_tab() != tab {
                tv.set_sports_tab(tab.into());
                gs.set_chip_first(0);
                gs.set_up_first(0);
                gs.set_fin_first(0);
                ensure_loaded(laptop, tab == "competitions");
            }
            return Some(id.to_string());
        }
        "big" => open(laptop, &gs.get_big()),
        _ => {
            if let Some(i) = id.strip_prefix("chip:").and_then(|s| s.parse::<usize>().ok()) {
                gs.set_up_first(0);
                gs.set_fin_first(0);
                if comp {
                    let sp = laptop.global::<Sports>();
                    if let Some(ch) = sp.get_choices().row_data(i) {
                        sp.invoke_load(ch.value, 0);
                    }
                } else {
                    let sb = laptop.global::<Scoreboard>();
                    if let Some(ch) = sb.get_choices().row_data(i) {
                        sb.invoke_set_filter(ch.value);
                    }
                }
            } else if let Some((list, i)) = id.split_once(':') {
                let i: usize = i.parse().unwrap_or(usize::MAX);
                let m = match list {
                    "live" => gs.get_side(),
                    "up" => gs.get_upcoming(),
                    "fin" => gs.get_finals(),
                    _ => return None,
                };
                if let Some(g) = m.row_data(i) {
                    open(laptop, &g);
                }
            }
        }
    }
    None
}

fn open(laptop: &LaptopWindow, g: &GbGame) {
    if g.url.is_empty() {
        return;
    }
    if laptop.global::<TvUi>().get_sports_tab() == "competitions" {
        laptop.global::<Sports>().invoke_open_url(g.url_label.clone(), g.url.clone());
    } else {
        laptop.global::<Scoreboard>().invoke_open_url(g.url_label.clone(), g.url.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fraction_from_status() {
        assert!((game_fraction("Q2 3:05", "NFL") - 0.375).abs() < 1e-5);
        assert!((game_fraction("P2 11:40", "NHL") - 0.5).abs() < 1e-5);
        assert_eq!(game_fraction("Halftime", "NBA"), 0.5);
        assert_eq!(game_fraction("OT 2:10", "NBA"), 0.97);
        assert!((game_fraction("Top 3rd", "MLB") - 1.0 / 3.0).abs() < 1e-5);
        assert_eq!(game_fraction("Live", "Golf"), 0.5);
    }

    #[test]
    fn chips_lay_out_and_scroll() {
        let labels: Vec<String> = ["All", "NFL", "NBA", "NHL", "College"].iter().map(|s| s.to_string()).collect();
        let laid = chip_layout(&labels, 0);
        assert_eq!(laid.len(), 5);
        assert_eq!(laid[0].1, 624.0);
        let many: Vec<String> = (0..30).map(|i| format!("League {i}")).collect();
        let first = chip_first(&many, 0, 20);
        assert!(chip_layout(&many, first).iter().any(|&(i, ..)| i == 20));
        assert_eq!(chip_first(&many, 10, 3), 3);
    }

    #[test]
    fn team_colours_are_stable() {
        assert_eq!(team_color("Dallas Cowboys"), team_color("Dallas Cowboys"));
    }
}
