//! Googlebook Apps (spec §6.2, board GbookApps2): A–Z list on the left, the focused app's
//! detail on the right. Rows are `app:<id>`; the detail's Open is `apps:open`.

use chrono::{TimeZone, Timelike, Utc};
use chrono_tz::America::Chicago;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::Target;
use super::shapes::ShapeKind;
use crate::focus::Rect;
use crate::{AppsPage, Dash, GbAppRow, GbApps, HomeState, LaptopWindow};

// List card (232, 170, 700 × 854): rows 70 high on a 76 px pitch from y 233.
const ROW_X: f32 = 262.0;
const ROW_W: f32 = 640.0;
const ROW_Y: f32 = 233.0;
const ROW_H: f32 = 70.0;
const ROW_PITCH: f32 = 76.0;
/// Rows that fit the 854 px card under its label.
pub const VISIBLE: usize = 10;
const OPEN: Rect = Rect { x: 1299.0, y: 801.0, w: 198.0, h: 88.0 };

/// Services that are live TV rather than on demand (the detail's "Live TV ·" prefix).
const LIVE_TV: &[&str] = &["youtube-tv", "sling", "sling-tv", "fubo", "fubotv", "philo", "directv", "directv-stream"];

/// "Last used" wording from the board: `20 min ago`, `This morning`, `Yesterday`, `Friday`,
/// `Last week`, `3 weeks ago`, `Last month`. Days are Central Time calendar days.
pub fn last_used(at: i64, now: i64) -> String {
    let mins = (now - at).max(0) / 60;
    if mins < 60 {
        return format!("{} min ago", mins.max(1));
    }
    let (Some(then), Some(today)) = (Utc.timestamp_opt(at, 0).single(), Utc.timestamp_opt(now, 0).single()) else {
        return String::new();
    };
    let then = then.with_timezone(&Chicago);
    let today = today.with_timezone(&Chicago);
    let days = (today.date_naive() - then.date_naive()).num_days();
    match days {
        ..=0 => match then.hour() {
            0..=11 => "This morning".into(),
            12..=16 => "This afternoon".into(),
            _ => "This evening".into(),
        },
        1 => "Yesterday".into(),
        2..=6 => then.format("%A").to_string(),
        7..=13 => "Last week".into(),
        14..=29 => format!("{} weeks ago", days / 7),
        30..=59 => "Last month".into(),
        _ => format!("{} months ago", days / 30),
    }
}

/// How the app opens, under its name: `Live TV · opens full screen in Edge · F12 or the pill comes back`.
pub fn how_it_opens(id: &str, browser: &str) -> String {
    let browser = if browser.is_empty() { "the browser" } else { browser };
    let base = format!("Opens full screen in {browser} · F12 or the pill comes back");
    if LIVE_TV.contains(&id) {
        format!("Live TV · {}{}", base[..1].to_lowercase(), &base[1..])
    } else {
        base
    }
}

/// Keep the focused row on screen: the first visible row after moving to `sel`.
pub fn scroll_first(first: usize, sel: usize, n: usize) -> usize {
    let max_first = n.saturating_sub(VISIBLE);
    let first = if sel < first { sel } else if sel >= first + VISIBLE { sel + 1 - VISIBLE } else { first };
    first.min(max_first)
}

fn row_rect(k: f32) -> Rect {
    Rect { x: ROW_X, y: ROW_Y + k * ROW_PITCH, w: ROW_W, h: ROW_H }
}

/// Fill `GbApps` and return the page's focus targets. `focused` is the focused target id
/// (the detail follows a focused row; on Open it keeps the last row).
pub fn sync(laptop: &LaptopWindow, focused: &str) -> Vec<Target> {
    let ga = laptop.global::<GbApps>();
    let apps = laptop.global::<AppsPage>().get_apps();
    let recent = crate::bridge::recent_apps();
    let now = Utc::now().timestamp();
    let n = apps.row_count();

    let rows: Vec<GbAppRow> = (0..n)
        .filter_map(|i| apps.row_data(i))
        .enumerate()
        .map(|(i, a)| {
            let at = recent.iter().find(|(id, _)| *id == a.id.as_str()).map(|(_, at)| *at);
            GbAppRow {
                id: a.id.clone(),
                initials: super::home::initials(&a.name).into(),
                name: a.name,
                logo: a.logo,
                has_logo: a.has_logo,
                color: a.color,
                shape: ShapeKind::for_index(i).as_str().into(),
                ago: at.map(|t| last_used(t, now)).unwrap_or_else(|| "Not opened yet".into()).into(),
                opened: at.map(|t| format!("Last opened {}", last_used(t, now).to_lowercase_first())).unwrap_or_else(|| "Not opened yet".into()).into(),
            }
        })
        .collect();

    // Selected row: the focused one, else the one already selected, else the last-opened app.
    let mut sel = ga.get_selected().max(0) as usize;
    if let Some(i) = focused.strip_prefix("app:").and_then(|id| rows.iter().position(|r| r.id.as_str() == id)) {
        sel = i;
    } else if ga.get_first_sync() {
        let last = recent.first().and_then(|(id, _)| rows.iter().position(|r| r.id.as_str() == id));
        sel = last.unwrap_or(0);
    }
    let sel = sel.min(n.saturating_sub(1));
    let first = scroll_first(ga.get_first().max(0) as usize, sel, n);

    // Rows off the card keep a rect above or below it, so ▲ ▼ still reach them; the list
    // then scrolls to follow (`scroll_first`).
    let mut targets: Vec<Target> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| Target { id: format!("app:{}", r.id), rect: row_rect(i as f32 - first as f32) })
        .collect();
    if n > 0 {
        targets.push(Target { id: "apps:open".into(), rect: OPEN });
        let r = &rows[sel];
        ga.set_how(how_it_opens(&r.id, &laptop.global::<Dash>().get_browser_name()).into());
    }

    ga.set_count_label(format!("A–Z · {n} {}", if n == 1 { "APP" } else { "APPS" }).into());
    ga.set_rows(ModelRc::new(VecModel::from(rows)));
    ga.set_selected(sel as i32);
    ga.set_first(first as i32);
    ga.set_first_sync(false);
    targets
}

/// The id to focus when Apps opens: the selected (last-opened) row.
pub fn first_target(laptop: &LaptopWindow) -> Option<String> {
    let ga = laptop.global::<GbApps>();
    ga.get_rows().row_data(ga.get_selected().max(0) as usize).map(|r| format!("app:{}", r.id))
}

/// OK on a row or Open launches the app.
pub fn activate(laptop: &LaptopWindow, id: &str) {
    let ga = laptop.global::<GbApps>();
    let app_id = if id == "apps:open" {
        ga.get_rows().row_data(ga.get_selected().max(0) as usize).map(|r| r.id.to_string())
    } else {
        id.strip_prefix("app:").map(str::to_owned)
    };
    if let Some(app_id) = app_id {
        laptop.global::<HomeState>().invoke_launch_app(app_id.into());
    }
}

/// Leaving Apps: the next visit starts on the last-opened app again.
pub fn reset(laptop: &LaptopWindow) {
    laptop.global::<GbApps>().set_first_sync(true);
}

trait LowerFirst {
    fn to_lowercase_first(&self) -> String;
}

impl LowerFirst for String {
    /// "This morning" → "this morning"; "Friday" stays (a day name).
    fn to_lowercase_first(&self) -> String {
        let keep = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
        if keep.iter().any(|d| self.starts_with(d)) {
            return format!("on {self}");
        }
        let mut c = self.chars();
        match c.next() {
            Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
            None => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-12-21 20:42 CST = 2026-12-22 02:42 UTC (a Monday evening).
    const NOW: i64 = 1_797_907_320;

    #[test]
    fn last_used_matches_board_wording() {
        assert_eq!(last_used(NOW - 20 * 60, NOW), "20 min ago");
        assert_eq!(last_used(NOW - 10, NOW), "1 min ago");
        // 09:00 the same day.
        assert_eq!(last_used(NOW - (11 * 60 + 42) * 60, NOW), "This morning");
        assert_eq!(last_used(NOW - 86_400, NOW), "Yesterday");
        assert_eq!(last_used(NOW - 3 * 86_400, NOW), "Friday");
        assert_eq!(last_used(NOW - 9 * 86_400, NOW), "Last week");
        assert_eq!(last_used(NOW - 21 * 86_400, NOW), "3 weeks ago");
        assert_eq!(last_used(NOW - 40 * 86_400, NOW), "Last month");
    }

    #[test]
    fn opened_line_reads_naturally() {
        assert_eq!("20 min ago".to_string().to_lowercase_first(), "20 min ago");
        assert_eq!("This morning".to_string().to_lowercase_first(), "this morning");
        assert_eq!("Friday".to_string().to_lowercase_first(), "on Friday");
    }

    #[test]
    fn how_it_opens_names_browser_and_live_tv() {
        assert_eq!(how_it_opens("netflix", "Edge"), "Opens full screen in Edge · F12 or the pill comes back");
        assert_eq!(
            how_it_opens("youtube-tv", "Edge"),
            "Live TV · opens full screen in Edge · F12 or the pill comes back"
        );
    }

    #[test]
    fn list_scrolls_to_keep_focus_visible() {
        assert_eq!(scroll_first(0, 3, 20), 0);
        assert_eq!(scroll_first(0, 10, 20), 1);
        assert_eq!(scroll_first(5, 2, 20), 2);
        assert_eq!(scroll_first(0, 19, 20), 10);
        assert_eq!(scroll_first(8, 9, 9), 0);
    }
}
