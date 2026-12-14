//! Home Apps bar and Apps page data helpers (§7, §9).

use std::collections::HashMap;

use slint::Image;
use tvdash_core::config::StreamingSite;

use crate::{AppTile, brand};

/// First `n` app ids for the Home bar: recent first, then config order, no duplicates.
pub fn apps_bar(recent: &[String], all: &[String], n: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(n);
    for id in recent.iter().chain(all.iter()) {
        if out.len() == n {
            break;
        }
        if all.contains(id) && !out.contains(id) {
            out.push(id.clone());
        }
    }
    out
}

/// GNOME dash / Apps › Recent (docs/gnome/gnome-build-spec.md §4.3): the most recent apps first;
/// slots without history are filled with random configured apps (shuffled with `seed`, so the
/// pick stays put for one launch), no duplicates.
pub fn dash_apps(recent: &[String], all: &[String], n: usize, seed: u64) -> Vec<String> {
    use rand::{SeedableRng, seq::SliceRandom};
    let mut out: Vec<String> = Vec::with_capacity(n);
    for id in recent {
        if out.len() == n {
            return out;
        }
        if all.contains(id) && !out.contains(id) {
            out.push(id.clone());
        }
    }
    let mut rest: Vec<&String> = all.iter().filter(|id| !out.contains(id)).collect();
    rest.shuffle(&mut rand_chacha::ChaCha8Rng::seed_from_u64(seed));
    out.extend(rest.into_iter().take(n - out.len()).cloned());
    out
}

/// One random seed per launch for [`dash_apps`].
pub fn launch_seed() -> u64 {
    static SEED: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *SEED.get_or_init(rand::random)
}

/// Service ids never offered in Quick switch.
pub const QUICK_SWITCH_EXCLUDED: &[&str] = &["google-meet"];
pub const QUICK_SWITCH_MAX: usize = 4;

/// The Quick switch set, in order: the custom list if set, else the most recent apps
/// filled up in config order. Unknown, excluded and duplicate ids are dropped.
pub fn quick_switch_set(custom: &[String], recent: &[String], all: &[String]) -> Vec<String> {
    let eligible: Vec<String> = all
        .iter()
        .filter(|id| !QUICK_SWITCH_EXCLUDED.contains(&id.as_str()))
        .cloned()
        .collect();
    if custom.is_empty() {
        return apps_bar(recent, &eligible, QUICK_SWITCH_MAX);
    }
    let mut out: Vec<String> = Vec::with_capacity(QUICK_SWITCH_MAX);
    for id in custom {
        if out.len() == QUICK_SWITCH_MAX {
            break;
        }
        if eligible.contains(id) && !out.contains(id) {
            out.push(id.clone());
        }
    }
    out
}

/// Build an [`AppTile`] for a configured streaming site.
pub fn app_tile(site: &StreamingSite, logos: &HashMap<String, Image>) -> AppTile {
    let id = brand::service_id(&site.name);
    let b = brand::brand_for_with_logo(&id, &site.name, logos.get(&site.name).cloned());
    let logo_wide = site
        .logo_box
        .as_deref()
        .map(|v| v.eq_ignore_ascii_case("wide"))
        .unwrap_or_else(|| matches!(id.as_str(), "tubi" | "disney-plus" | "crunchyroll"));
    AppTile {
        id: b.id,
        name: b.name,
        logo: b.logo,
        has_logo: b.has_logo,
        logo_wide,
        color: b.fill,
        text_color: b.ink,
    }
}

/// All visible streaming sites sorted A–Z by display name (case-insensitive) for the Apps page (§9).
pub fn apps_page_tiles(sites: &[StreamingSite], logos: &HashMap<String, Image>) -> Vec<AppTile> {
    let mut visible: Vec<&StreamingSite> = sites.iter().filter(|s| !s.hidden).collect();
    visible.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    });
    visible.into_iter().map(|s| app_tile(s, logos)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dash_apps_recent_first_then_a_stable_random_fill() {
        let all: Vec<String> = ["a", "b", "c", "d", "e", "f"].map(String::from).to_vec();
        // Enough history: recent only, in order, unknown ids skipped.
        let recent: Vec<String> = ["c", "zz", "a", "e", "b", "d"].map(String::from).to_vec();
        assert_eq!(dash_apps(&recent, &all, 4, 1), ["c", "a", "e", "b"]);
        // No history: 4 distinct configured apps; the same seed gives the same pick.
        let fill = dash_apps(&[], &all, 4, 7);
        assert_eq!(fill.len(), 4);
        assert!(fill.iter().all(|id| all.contains(id)));
        assert!(fill.iter().enumerate().all(|(i, id)| !fill[i + 1..].contains(id)));
        assert_eq!(fill, dash_apps(&[], &all, 4, 7));
        // Some history: it stays first.
        let some = dash_apps(&["f".into()], &all, 4, 7);
        assert_eq!(some[0], "f");
        assert!(!some[1..].contains(&"f".to_string()));
        // Fewer configured apps than slots: just those.
        assert_eq!(dash_apps(&[], &all[..2], 4, 3).len(), 2);
    }

    fn site(name: &str) -> StreamingSite {
        StreamingSite {
            name: name.into(),
            url: format!("https://{}.example", brand::service_id(name)),
            ..Default::default()
        }
    }

    #[test]
    fn apps_bar_recent_first_no_dups_skips_unknown() {
        let all: Vec<String> = [
            "youtube-tv",
            "youtube",
            "disney-plus",
            "hulu",
            "apple-tv",
            "netflix",
            "fandango-at-home",
            "prime-video",
            "tubi",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let recent = vec![
            "removed-app".into(),
            "netflix".into(),
            "tubi".into(),
            "netflix".into(),
        ];
        assert_eq!(
            apps_bar(&recent, &all, 7),
            [
                "netflix",
                "tubi",
                "youtube-tv",
                "youtube",
                "disney-plus",
                "hulu",
                "apple-tv",
            ]
        );
    }

    #[test]
    fn apps_page_order_is_case_insensitive_a_to_z() {
        let sites = vec![
            site("YouTube TV"),
            site("netflix"),
            site("YouTube Music"),
            site("YouTube"),
            site("Apple TV"),
        ];
        let tiles = apps_page_tiles(&sites, &HashMap::new());
        let names: Vec<&str> = tiles.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            ["Apple TV", "netflix", "YouTube", "YouTube Music", "YouTube TV"]
        );
    }

    #[test]
    fn quick_switch_automatic_fills_from_config_and_excludes_meet() {
        let all: Vec<String> = [
            "google-meet",
            "youtube-tv",
            "youtube",
            "disney-plus",
            "hulu",
            "netflix",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let recent = vec![
            "google-meet".into(),
            "netflix".into(),
            "hulu".into(),
        ];
        assert_eq!(
            quick_switch_set(&[], &recent, &all),
            ["netflix", "hulu", "youtube-tv", "youtube"]
        );
    }

    #[test]
    fn quick_switch_custom_preserves_order_and_drops_invalid() {
        let all: Vec<String> = [
            "google-meet",
            "youtube-tv",
            "apple-tv",
            "netflix",
            "hulu",
            "tubi",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let custom = vec![
            "apple-tv".into(),
            "google-meet".into(),
            "unknown".into(),
            "youtube-tv".into(),
            "apple-tv".into(),
        ];
        assert_eq!(
            quick_switch_set(&custom, &[], &all),
            ["apple-tv", "youtube-tv"]
        );
        let five: Vec<String> = ["youtube-tv", "apple-tv", "netflix", "hulu", "tubi"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        assert_eq!(
            quick_switch_set(&five, &[], &all),
            ["youtube-tv", "apple-tv", "netflix", "hulu"]
        );
    }
}
