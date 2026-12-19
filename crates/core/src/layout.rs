//! Pure layout decision logic (always TV) from active display outputs.
//!
//! tvdash runs on one screen, the TV. The two-screen layout (laptop dashboard + TV) is switched
//! off: `Layout::Dual` and its window code stay for a later second-screen feature, but nothing
//! picks it. Old `layout = "dual"`, `"auto"`, and `"deck"` settings all load as TV only.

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
}

impl Layout {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            // Two screens is switched off and Control Deck was removed: all mean TV only.
            "tv" | "dual" | "deck" => Some(Self::Tv),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dual => "dual",
            Self::Tv => "tv",
        }
    }
}

/// Configured `[display] layout` preference.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayoutSetting {
    /// Always use the 10-foot TV-only shell. Older `"dual"`, `"auto"`, and `"deck"` values load as this.
    #[default]
    #[serde(alias = "dual", alias = "auto", alias = "deck")]
    Tv,
}

impl LayoutSetting {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "tv" | "dual" | "auto" | "deck" => Some(Self::Tv),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tv => "tv",
        }
    }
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
    _setting: LayoutSetting,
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

    Decision {
        layout: Layout::Tv,
        tv_connected: tv,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| (*x).to_string()).collect()
    }

    #[test]
    fn tv_layout_cases() {
        let d = |o| decide(LayoutSetting::Tv, &s(o), "HDMI-A-1", "eDP-1");
        assert_eq!(d(&["HDMI-A-1", "eDP-1"]), Decision { layout: Layout::Tv, tv_connected: true });
        assert_eq!(d(&["HDMI-A-1"]), Decision { layout: Layout::Tv, tv_connected: true });
        assert_eq!(d(&["eDP-1"]), Decision { layout: Layout::Tv, tv_connected: false });
        assert_eq!(d(&[]), Decision { layout: Layout::Tv, tv_connected: false });
    }

    #[test]
    fn fallback_treats_other_external_output_as_tv() {
        let d = |o| decide(LayoutSetting::Tv, &s(o), "HDMI-A-1", "eDP-1");
        assert_eq!(d(&["DP-2", "eDP-1"]), Decision { layout: Layout::Tv, tv_connected: true });
        assert_eq!(d(&["DP-2"]), Decision { layout: Layout::Tv, tv_connected: true });
        // Another internal panel name shouldn't be mistaken for a TV.
        assert_eq!(d(&["eDP-2"]), Decision { layout: Layout::Tv, tv_connected: false });
    }

    #[test]
    fn old_settings_load_as_tv_only() {
        for old in ["dual", "auto", "deck"] {
            assert_eq!(LayoutSetting::parse(old), Some(LayoutSetting::Tv), "{old}");
        }
        assert_eq!(Layout::parse("dual"), Some(Layout::Tv));
        assert_eq!(Layout::parse("deck"), Some(Layout::Tv));
        #[derive(Deserialize)]
        struct D {
            layout: LayoutSetting,
        }
        for old in ["dual", "auto", "deck"] {
            let d: D = toml::from_str(&format!("layout = \"{old}\"")).unwrap();
            assert_eq!(d.layout, LayoutSetting::Tv, "{old}");
        }
        assert_eq!(LayoutSetting::Tv.as_str(), "tv");
    }
}
