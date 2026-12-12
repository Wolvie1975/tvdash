//! Pure layout decision logic (auto / tv / deck) from active display outputs.
//!
//! The two-screen layout (laptop dashboard + TV) is switched off: tvdash runs on one screen, the
//! TV. `Layout::Dual` and its window code stay for a later second-screen feature, but nothing
//! picks it: an old `layout = "dual"` loads as TV only.

use serde::{Deserialize, Serialize};

/// Active runtime screen layout.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// Laptop dashboard + TV playback window. Switched off: never chosen (see the module doc).
    Dual,
    /// One full-screen 10-foot window on the TV, driven by remote or keyboard.
    #[default]
    Tv,
    /// Steam Deck Control Deck: UI on the Deck panel, content on the external monitor.
    Deck,
}

impl Layout {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            // Two screens is switched off: an old "dual" means TV only.
            "tv" | "dual" => Some(Self::Tv),
            "deck" => Some(Self::Deck),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dual => "dual",
            Self::Tv => "tv",
            Self::Deck => "deck",
        }
    }
}

/// Configured `[display] layout` preference.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayoutSetting {
    /// Tv, or Deck on a Steam Deck with its monitor connected.
    Auto,
    /// Always use the 10-foot TV-only shell. Also what an old `layout = "dual"` loads as.
    #[default]
    #[serde(alias = "dual")]
    Tv,
    /// Always use the Steam Deck Control Deck layout.
    Deck,
}

impl LayoutSetting {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "auto" => Some(Self::Auto),
            "tv" | "dual" => Some(Self::Tv),
            "deck" => Some(Self::Deck),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Tv => "tv",
            Self::Deck => "deck",
        }
    }
}

/// What to do if the Deck's content monitor disappears while playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeckUnplugged {
    #[default]
    Pause,
    PlayOnDeck,
}

impl DeckUnplugged {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "pause" => Some(Self::Pause),
            "play_on_deck" => Some(Self::PlayOnDeck),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pause => "pause",
            Self::PlayOnDeck => "play_on_deck",
        }
    }
}

/// DMI board/product identification (from `/sys/class/dmi/id/` on Linux).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DmiInfo {
    pub board_vendor: String,
    pub product_name: String,
}

/// True if DMI identifies a Steam Deck (LCD `Jupiter` or OLED `Galileo`, or vendor `Valve`).
pub fn is_steam_deck(dmi: Option<&DmiInfo>) -> bool {
    let Some(d) = dmi else { return false };
    let vendor = d.board_vendor.trim();
    let product = d.product_name.trim();
    vendor.eq_ignore_ascii_case("Valve")
        || product.eq_ignore_ascii_case("Jupiter")
        || product.eq_ignore_ascii_case("Galileo")
}

/// Resolve the content output connector for the Deck layout.
///
/// Uses `deck_content_output` if non-empty and connected; otherwise picks the
/// first active output other than `deck_ui_output`.
pub fn resolve_deck_content_output<'a>(
    active_outputs: &'a [String],
    deck_ui_output: &str,
    deck_content_output: &str,
) -> Option<&'a str> {
    if !deck_content_output.is_empty()
        && let Some(found) = active_outputs.iter().find(|o| o.as_str() == deck_content_output)
    {
        return Some(found.as_str());
    }
    active_outputs
        .iter()
        .find(|o| o.as_str() != deck_ui_output)
        .map(String::as_str)
}

/// Result of [`decide`]: which layout to run and whether a TV output is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decision {
    pub layout: Layout,
    pub tv_connected: bool,
}

/// Outputs the platform reported as built-in panels, for platforms whose output
/// names don't say so (Windows calls every output `\\.\DISPLAYn`).
static INTERNAL_OUTPUTS: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

/// Record which outputs are built-in panels (replaces the previous list).
pub fn set_internal_outputs(names: Vec<String>) {
    if let Ok(mut list) = INTERNAL_OUTPUTS.write() {
        *list = names;
    }
}

/// Built-in laptop panels: `eDP-1`, `LVDS-1`, `DSI-1`, or any output recorded
/// with [`set_internal_outputs`].
pub fn is_internal(name: &str) -> bool {
    ["eDP", "LVDS", "DSI"].iter().any(|p| name.starts_with(p))
        || INTERNAL_OUTPUTS.read().is_ok_and(|list| list.iter().any(|n| n == name))
}

/// Choose the layout from `setting` and the connector names of active screens.
///
/// If `tv_output` isn't among `active_outputs`, any active non-internal output
/// other than `laptop_output` is treated as the TV (with a warning).
pub fn decide(
    setting: LayoutSetting,
    active_outputs: &[String],
    tv_output: &str,
    laptop_output: &str,
) -> Decision {
    let tv_exact = active_outputs.iter().any(|o| o == tv_output);
    let tv_fallback = if !tv_exact {
        active_outputs
            .iter()
            .find(|o| o.as_str() != laptop_output && !is_internal(o))
    } else {
        None
    };
    if let Some(detected) = tv_fallback {
        tracing::warn!(
            configured = %tv_output,
            detected = %detected,
            "configured tv_output not found; treating external output as TV (set tv_output in config.toml)"
        );
    }
    let tv = tv_exact || tv_fallback.is_some();

    // One screen only: Auto is TV only (the Steam Deck case is decided in `decide_layout`).
    let layout = match setting {
        LayoutSetting::Tv | LayoutSetting::Auto => Layout::Tv,
        LayoutSetting::Deck => Layout::Deck,
    };
    Decision {
        layout,
        tv_connected: tv,
    }
}

/// Pure layout decision incorporating Steam Deck DMI + `deck_ui_output` (§2.2).
pub fn decide_layout(
    dmi: Option<&DmiInfo>,
    active_outputs: &[String],
    setting: LayoutSetting,
    tv_output: &str,
    laptop_output: &str,
    deck_ui_output: &str,
) -> Decision {
    if setting == LayoutSetting::Deck {
        let has_other = active_outputs.iter().any(|o| o.as_str() != deck_ui_output);
        return Decision {
            layout: Layout::Deck,
            tv_connected: has_other,
        };
    }
    if setting == LayoutSetting::Auto && is_steam_deck(dmi) {
        let has_deck_ui = active_outputs.iter().any(|o| o.as_str() == deck_ui_output);
        let has_other = active_outputs.iter().any(|o| o.as_str() != deck_ui_output);
        if has_deck_ui && has_other {
            return Decision {
                layout: Layout::Deck,
                tv_connected: true,
            };
        }
    }
    decide(setting, active_outputs, tv_output, laptop_output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| (*x).to_string()).collect()
    }

    #[test]
    fn auto_cases() {
        let d = |o| decide(LayoutSetting::Auto, &s(o), "HDMI-A-1", "eDP-1");
        // Two screens is switched off: Auto is always TV only.
        assert_eq!(d(&["HDMI-A-1", "eDP-1"]), Decision { layout: Layout::Tv, tv_connected: true });
        assert_eq!(d(&["HDMI-A-1"]), Decision { layout: Layout::Tv, tv_connected: true });
        assert_eq!(d(&["eDP-1"]), Decision { layout: Layout::Tv, tv_connected: false });
        assert_eq!(d(&[]), Decision { layout: Layout::Tv, tv_connected: false });
    }

    #[test]
    fn fallback_treats_other_external_output_as_tv() {
        let d = |o| decide(LayoutSetting::Auto, &s(o), "HDMI-A-1", "eDP-1");
        assert_eq!(d(&["DP-2", "eDP-1"]), Decision { layout: Layout::Tv, tv_connected: true });
        assert_eq!(d(&["DP-2"]), Decision { layout: Layout::Tv, tv_connected: true });
        // Another internal panel name shouldn't be mistaken for a TV.
        assert_eq!(d(&["eDP-2"]), Decision { layout: Layout::Tv, tv_connected: false });
    }

    #[test]
    fn forced_settings_override_outputs() {
        assert_eq!(
            decide(LayoutSetting::Tv, &s(&["eDP-1"]), "HDMI-A-1", "eDP-1"),
            Decision { layout: Layout::Tv, tv_connected: false }
        );
        assert_eq!(
            decide(LayoutSetting::Deck, &s(&["eDP-1", "DP-1"]), "HDMI-A-1", "eDP-1"),
            Decision { layout: Layout::Deck, tv_connected: true }
        );
    }

    #[test]
    fn deck_auto_detection() {
        let valve = DmiInfo { board_vendor: "Valve".into(), product_name: "Jupiter".into() };
        let oled = DmiInfo { board_vendor: "Acme".into(), product_name: "Galileo".into() };
        let laptop = DmiInfo { board_vendor: "LENOVO".into(), product_name: "ThinkPad".into() };

        // Valve + Deck panel + monitor -> Deck
        assert_eq!(
            decide_layout(Some(&valve), &s(&["eDP-1", "DP-1"]), LayoutSetting::Auto, "HDMI-A-1", "eDP-1", "eDP-1"),
            Decision { layout: Layout::Deck, tv_connected: true }
        );
        // OLED product_name + Deck panel + monitor -> Deck
        assert_eq!(
            decide_layout(Some(&oled), &s(&["eDP-1", "HDMI-A-1"]), LayoutSetting::Auto, "HDMI-A-1", "eDP-1", "eDP-1"),
            Decision { layout: Layout::Deck, tv_connected: true }
        );
        // Valve + only 1 output -> falls back to TV only
        assert_eq!(
            decide_layout(Some(&valve), &s(&["eDP-1"]), LayoutSetting::Auto, "HDMI-A-1", "eDP-1", "eDP-1"),
            Decision { layout: Layout::Tv, tv_connected: false }
        );
        // Non-Valve + 2 outputs -> TV only (two screens is switched off)
        assert_eq!(
            decide_layout(Some(&laptop), &s(&["eDP-1", "DP-1"]), LayoutSetting::Auto, "HDMI-A-1", "eDP-1", "eDP-1"),
            Decision { layout: Layout::Tv, tv_connected: true }
        );
        // Forced Deck regardless of DMI/outputs
        assert_eq!(
            decide_layout(None, &s(&["eDP-1"]), LayoutSetting::Deck, "HDMI-A-1", "eDP-1", "eDP-1"),
            Decision { layout: Layout::Deck, tv_connected: false }
        );
        // Content output resolution
        assert_eq!(
            resolve_deck_content_output(&s(&["eDP-1", "DP-1"]), "eDP-1", ""),
            Some("DP-1")
        );
        assert_eq!(
            resolve_deck_content_output(&s(&["eDP-1", "DP-1", "HDMI-A-1"]), "eDP-1", "HDMI-A-1"),
            Some("HDMI-A-1")
        );
    }

    #[test]
    fn old_dual_setting_loads_as_tv_only() {
        assert_eq!(LayoutSetting::parse("dual"), Some(LayoutSetting::Tv));
        assert_eq!(Layout::parse("dual"), Some(Layout::Tv));
        #[derive(Deserialize)]
        struct D {
            layout: LayoutSetting,
        }
        let d: D = toml::from_str("layout = \"dual\"").unwrap();
        assert_eq!(d.layout, LayoutSetting::Tv);
        assert_eq!(LayoutSetting::Tv.as_str(), "tv");
    }
}
