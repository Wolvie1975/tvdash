//! Steam Deck / host layout detection & connector-to-monitor index mapping (§2.2–§2.3).

use tvdash_core::{
    Decision, LayoutSetting,
    config::DisplayConfig,
    layout::{DmiInfo, decide_layout, resolve_deck_content_output},
};

/// Read `/sys/class/dmi/id/{board_vendor,product_name}` on Linux; returns `None` on other OSes.
pub fn read_dmi() -> Option<DmiInfo> {
    #[cfg(target_os = "linux")]
    {
        let board_vendor = std::fs::read_to_string("/sys/class/dmi/id/board_vendor")
            .unwrap_or_default()
            .trim()
            .to_owned();
        let product_name = std::fs::read_to_string("/sys/class/dmi/id/product_name")
            .unwrap_or_default()
            .trim()
            .to_owned();
        if board_vendor.is_empty() && product_name.is_empty() {
            None
        } else {
            Some(DmiInfo { board_vendor, product_name })
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Decide the active layout for the current host given active output connectors.
pub fn decide_for_host(outputs: &[String], setting: LayoutSetting, cfg: &DisplayConfig) -> Decision {
    let dmi = read_dmi();
    decide_layout(
        dmi.as_ref(),
        outputs,
        setting,
        &cfg.tv_output,
        &cfg.laptop_output,
        &cfg.deck_ui_output,
    )
}

/// Map a connector name (e.g. `DP-1`) to its 0-based monitor index in `outputs`.
pub fn output_monitor_index(outputs: &[String], connector: &str) -> Option<usize> {
    outputs.iter().position(|o| o == connector)
}

/// Resolve the Deck's content monitor connector & index from active `outputs`.
pub fn deck_content_monitor(outputs: &[String], cfg: &DisplayConfig) -> Option<(String, usize)> {
    let conn = resolve_deck_content_output(outputs, &cfg.deck_ui_output, &cfg.deck_content_output)?;
    let idx = output_monitor_index(outputs, conn)?;
    Some((conn.to_owned(), idx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_connector_to_monitor_index() {
        let outputs = vec!["eDP-1".to_string(), "DP-1".to_string(), "HDMI-A-1".to_string()];
        assert_eq!(output_monitor_index(&outputs, "eDP-1"), Some(0));
        assert_eq!(output_monitor_index(&outputs, "DP-1"), Some(1));
        assert_eq!(output_monitor_index(&outputs, "DP-2"), None);
    }

    #[test]
    fn resolves_deck_content_monitor_index() {
        let outputs = vec!["eDP-1".to_string(), "DP-1".to_string()];
        let cfg = DisplayConfig::default();
        assert_eq!(deck_content_monitor(&outputs, &cfg), Some(("DP-1".into(), 1)));
    }
}
