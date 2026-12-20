//! Host layout decision & connector-to-monitor index mapping.

use tvdash_core::{
    Decision, LayoutSetting,
    config::DisplayConfig,
    layout::decide,
};

/// Decide the active layout for the current host given active output connectors.
pub fn decide_for_host(outputs: &[String], setting: LayoutSetting, cfg: &DisplayConfig) -> Decision {
    decide(setting, outputs, &cfg.tv_output, &cfg.laptop_output)
}

/// Map a connector name (e.g. `DP-1`) to its 0-based monitor index in `outputs`.
pub fn output_monitor_index(outputs: &[String], connector: &str) -> Option<usize> {
    outputs.iter().position(|o| o == connector)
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
}
