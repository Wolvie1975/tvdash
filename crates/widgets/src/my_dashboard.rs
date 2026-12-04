//! Read-only Nissan Leaf charging session poller from My-Dashboard (`GET /api/snapshot`).

use std::time::Duration;

use serde::Deserialize;
use tvdash_core::models::{ChargeInfo, ChargeSession};

use crate::{Result, WidgetError};

pub const REFRESH: Duration = Duration::from_secs(60);

pub async fn fetch_charge(http: &reqwest::Client, base: &str) -> Result<ChargeInfo> {
    let url = format!("{}/api/snapshot", base.trim_end_matches('/'));
    let resp = http
        .get(url)
        .timeout(Duration::from_secs(10))
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(WidgetError::Status(status.as_u16()));
    }
    let snap: SnapshotResp = resp.json().await?;
    Ok(ChargeInfo {
        tz: snap.tz,
        target_pct: snap.charge.target_pct,
        reminders: snap.charge.reminders,
        session: snap.charge.session,
    })
}

#[derive(Debug, Deserialize)]
struct SnapshotResp {
    #[serde(default)]
    tz: String,
    charge: ChargeBlock,
}

#[derive(Debug, Deserialize)]
struct ChargeBlock {
    target_pct: u8,
    #[serde(default)]
    reminders: bool,
    session: Option<ChargeSession>,
}

#[cfg(test)]
mod tests {
    use tvdash_core::models::ChargeBand;

    use super::*;

    #[test]
    fn parses_snapshot_with_session_and_ignores_extra_fields() {
        let json = r#"{
            "tz": "America/Chicago",
            "weather": { "temp": 28 },
            "charge": {
                "target_pct": 85,
                "reminders": true,
                "session": {
                    "start_pct": 34,
                    "band": "cold",
                    "minutes_per_pct": 3.5,
                    "plugged_in_at": "2026-12-04T03:11:00Z",
                    "needed_pct": 51,
                    "minutes": 179,
                    "stop_at": "2026-12-04T06:10:00Z",
                    "event_id": "abc123",
                    "reminder_error": null
                }
            }
        }"#;
        let snap: SnapshotResp = serde_json::from_str(json).unwrap();
        assert_eq!(snap.tz, "America/Chicago");
        assert_eq!(snap.charge.target_pct, 85);
        assert!(snap.charge.reminders);
        let sess = snap.charge.session.unwrap();
        assert_eq!(sess.start_pct, 34);
        assert_eq!(sess.band, ChargeBand::Cold);
        assert_eq!(sess.minutes_per_pct, 3.5);
        assert_eq!(sess.needed_pct, 51);
        assert_eq!(sess.minutes, 179);
    }

    #[test]
    fn parses_snapshot_with_null_session() {
        let json = r#"{
            "tz": "America/Chicago",
            "charge": {
                "target_pct": 80,
                "reminders": false,
                "session": null
            }
        }"#;
        let snap: SnapshotResp = serde_json::from_str(json).unwrap();
        assert_eq!(snap.charge.target_pct, 80);
        assert!(snap.charge.session.is_none());
    }
}
