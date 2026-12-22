//! Pure view-model helpers for the refreshed Orbit Home screen (§3.2–§3.3).

use crate::{GnomeNav, HomeState, InfoState, LaptopWindow, Library, TvUi, focus::{Dir, Rect}};
use slint::{ComponentHandle, Model};
use tvdash_core::models::{MediaItem, MediaKind};

/// One row in Orbit Home's "Tonight" column (§3.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TonightEntry {
    pub label: String,
    pub text: String,
    /// `"show"` | `"weather"` | `"movie"`
    pub kind: &'static str,
    pub key: String,
}

/// Format the short meta line below a Recently played disc (§3.2).
/// Examples: `"1 h 12 m left"`, `"S4 · E2 · 18 m left"`, `"Watched"`.
pub fn recently_played_meta(item: &MediaItem) -> String {
    let ep_prefix = if item.kind == MediaKind::Episode {
        item.episode_label.as_deref().filter(|s| !s.is_empty())
    } else {
        None
    };

    let left = match (item.duration_ms, item.resume_ms) {
        (Some(d), Some(p)) if d > 0 && p > 0 && p < d => {
            let mins = ((d - p) / 60_000).max(1);
            if mins >= 60 {
                format!("{} h {} m left", mins / 60, mins % 60)
            } else {
                format!("{mins} m left")
            }
        }
        _ => String::new(),
    };

    match (ep_prefix, left.is_empty()) {
        (Some(ep), false) => format!("{ep} · {left}"),
        (Some(ep), true) => format!("{ep} · Watched"),
        (None, false) => left,
        (None, true) => "Watched".into(),
    }
}

/// Build up to 3 Tonight rows in spec order (§3.3).
/// No sports and no temperatures.
pub fn build_tonight_rows(
    recently_added: &[MediaItem],
    now_epoch: i64,
    has_alert: bool,
    alert_event: &str,
    hours: &[(String, String, i32)], // (label, glyph, precip_pct)
) -> Vec<TonightEntry> {
    let mut rows = Vec::new();

    // 1. Newest episode added in the last 24 h
    let day_ago = now_epoch - 86_400;
    if let Some(ep) = recently_added
        .iter()
        .filter(|m| m.kind == MediaKind::Episode && m.extra.added_at.unwrap_or(0) >= day_ago)
        .max_by_key(|m| m.extra.added_at.unwrap_or(0))
    {
        let show = ep.title.as_str();
        let text = match ep.episode_label.as_deref().filter(|s| !s.is_empty()) {
            Some(lbl) => format!("{show} · {lbl}"),
            None => show.to_string(),
        };
        rows.push(TonightEntry {
            label: "New".into(),
            text,
            kind: "show",
            key: ep.id.clone(),
        });
    }

    // 2. Active advisory, else first hour before 6 AM with rain/snow >= 50%
    if has_alert && !alert_event.trim().is_empty() {
        rows.push(TonightEntry {
            label: "Now".into(),
            text: alert_event.trim().to_string(),
            kind: "weather",
            key: String::new(),
        });
    } else if let Some((lbl, glyph, _)) = hours
        .iter()
        .take(12)
        .find(|(_, g, p)| *p >= 50 && matches!(g.as_str(), "rain" | "drizzle" | "snow" | "sleet" | "storm"))
    {
        let msg = if glyph == "drizzle" {
            "Drizzle starts"
        } else if glyph == "sleet" {
            "Sleet likely"
        } else if glyph.contains("snow") {
            "Snow likely"
        } else if glyph.contains("storm") {
            "Storms likely"
        } else {
            "Rain likely"
        };
        rows.push(TonightEntry {
            label: lbl.clone(),
            text: msg.into(),
            kind: "weather",
            key: String::new(),
        });
    }

    // 3. Up to 3 movies added in the last 7 days
    let week_ago = now_epoch - 7 * 86_400;
    let mut recent_movies: Vec<&MediaItem> = recently_added
        .iter()
        .filter(|m| m.kind == MediaKind::Movie && m.extra.added_at.unwrap_or(0) >= week_ago)
        .collect();
    recent_movies.sort_by_key(|m| std::cmp::Reverse(m.extra.added_at.unwrap_or(0)));
    recent_movies.truncate(3);
    if !recent_movies.is_empty() {
        let names = recent_movies
            .iter()
            .map(|m| m.title.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        rows.push(TonightEntry {
            label: "Added".into(),
            text: names,
            kind: "movie",
            key: recent_movies[0].id.clone(),
        });
    }

    rows.truncate(3);
    rows
}

struct Layout {
    hero: usize,
    recent: usize,
    tonight: usize,
    apps: usize,
    end: usize,
}

fn layout(l: &LaptopWindow) -> Layout {
    let home = l.global::<HomeState>();
    let wo = home.get_whats_on();
    let hero = if wo.is_app { 0 } else { 1 + usize::from(!l.global::<GnomeNav>().get_hero_page().is_empty()) };
    let recent = hero + usize::from(matches!(l.global::<InfoState>().get_leaf_state().as_str(), "charging" | "done"));
    let tonight = recent + home.get_recently_played().row_count().min(4);
    let apps = tonight + home.get_tonight_rows().row_count().min(3);
    Layout { hero, recent, tonight, apps, end: apps + home.get_apps_bar().row_count().min(4) }
}

pub fn rects(l: &LaptopWindow) -> Vec<Rect> {
    let z = layout(l);
    (0..z.end).map(|i| {
        let (x,y,w,h) = if i < z.hero { (110.+235.*i as f32,500.,220.,64.) }
            else if i < z.recent { (1500.,275.,380.,50.) }
            else if i < z.tonight { (110.+194.*(i-z.recent) as f32,760.,160.,160.) }
            else if i < z.apps { (940.,760.+56.*(i-z.tonight) as f32,415.,54.) }
            else { (1396.+108.*(i-z.apps) as f32,792.,96.,96.) };
        Rect {x,y,w,h}
    }).collect()
}

pub fn nav(l: &LaptopWindow, i: usize, dir: Dir) -> Option<usize> {
    use Dir::*;
    let z = layout(l);
    let tonight = (z.tonight..z.apps).contains(&i);
    let target = match dir {
        Up if tonight && i > z.tonight => i-1,
        Up if i < z.recent || z.hero == 0 => return None,
        Up => 0,
        Down if i < z.hero => z.recent,
        Down if i < z.recent => if z.apps < z.end {z.apps} else {z.recent},
        Down if tonight && i+1 < z.apps => i+1,
        Down => i,
        Left if tonight => z.tonight.saturating_sub(1),
        Left if i == z.apps && z.tonight < z.apps => z.tonight,
        Left => i.saturating_sub(1),
        Right if i < z.recent && i+1 == z.recent => i,
        Right if tonight => z.apps,
        Right => i+1,
    };
    Some(if target < z.end {target} else {i})
}

pub fn play_recent(l: &LaptopWindow, i: usize) -> bool {
    let z = layout(l);
    if !(z.recent..z.tonight).contains(&i) { return false; }
    let home = l.global::<HomeState>();
    if let Some(c) = home.get_recently_played().row_data(i-z.recent) {
        home.invoke_activate_up_next(c.key);
    }
    true
}

pub fn activate(l: &LaptopWindow, i: usize) {
    let z = layout(l);
    let home = l.global::<HomeState>();
    let lib = l.global::<Library>();
    let tv = l.global::<TvUi>();
    if i < z.hero && i == 0 {
        if home.get_whats_on().has_item {home.invoke_activate_hero();} else {tv.invoke_tab_clicked(2);}
    } else if i < z.recent && i >= z.hero {
        tv.invoke_tab_clicked(7);
    } else if (z.tonight..z.apps).contains(&i) {
        if let Some(r) = home.get_tonight_rows().row_data(i-z.tonight) {
            match r.kind.as_str() {
                "weather" => tv.invoke_tab_clicked(7),
                "show" => lib.invoke_open_show(r.key),
                _ => lib.invoke_open_movie(r.key),
            }
        }
    } else if i >= z.apps {
        if let Some(a) = home.get_apps_bar().row_data(i-z.apps) {home.invoke_launch_app(a.id);}
    } else {
        let item = if i < z.hero {crate::bridge::hero_item()} else {
            home.get_recently_played().row_data(i-z.recent).and_then(|c| crate::bridge::up_next_item_by_key(&c.key))
        };
        if let Some(item) = item {
            if item.source != tvdash_core::models::SourceKind::Plex {home.invoke_activate_up_next(item.id.into());}
            else if item.kind == MediaKind::Movie {lib.invoke_open_movie(item.id.into());}
            else {lib.invoke_open_show(item.id.into());}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tvdash_core::models::{MediaExtra, SourceKind};

    fn sample_item(id: &str, kind: MediaKind, title: &str) -> MediaItem {
        MediaItem {
            source: SourceKind::Plex,
            id: id.into(),
            kind,
            title: title.into(),
            subtitle: None,
            episode_label: None,
            duration_ms: None,
            resume_ms: None,
            poster: None,
            summary: None,
            extra: MediaExtra::default(),
        }
    }

    #[test]
    fn recently_played_meta_formats_variants() {
        let mut mv = sample_item("1", MediaKind::Movie, "Dune");
        assert_eq!(recently_played_meta(&mv), "Watched");
        mv.duration_ms = Some(120 * 60_000);
        mv.resume_ms = Some(48 * 60_000);
        assert_eq!(recently_played_meta(&mv), "1 h 12 m left");

        let mut ep = sample_item("2", MediaKind::Episode, "Forks");
        ep.episode_label = Some("S4 · E2".into());
        ep.duration_ms = Some(30 * 60_000);
        ep.resume_ms = Some(12 * 60_000);
        assert_eq!(recently_played_meta(&ep), "S4 · E2 · 18 m left");
    }

    #[test]
    fn tonight_rows_order_and_advisory() {
        let mut ep = sample_item("10", MediaKind::Episode, "The Bear");
        ep.subtitle = Some("Ep 3".into());
        ep.episode_label = Some("S4 · E3".into());
        ep.extra.added_at = Some(10_000);

        let mut mv = sample_item("20", MediaKind::Movie, "Noelle");
        mv.extra.added_at = Some(9_000);

        let rows = build_tonight_rows(
            &[ep, mv],
            12_000,
            true,
            "Winter Weather Advisory",
            &[("11 PM".into(), "rain".into(), 80)],
        );
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].label, "New");
        assert_eq!(rows[0].text, "The Bear · S4 · E3");
        assert_eq!(rows[1].label, "Now");
        assert_eq!(rows[1].text, "Winter Weather Advisory");
        assert_eq!(rows[2].label, "Added");
        assert_eq!(rows[2].text, "Noelle");
    }
}
