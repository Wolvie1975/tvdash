//! River dashboard UI backend: horizontal timeline layout engine,
//! state population, and navigation helpers.
//! See `docs/river/river-build-spec.md`.

#![allow(dead_code)] // Wired progressively across Tasks 4–9.

pub mod layout;

use chrono::{DateTime, NaiveDateTime, Utc};
use chrono_tz::America::Chicago;

/// River uses Central Time (`America/Chicago`) everywhere (spec §0).
pub fn now_central() -> NaiveDateTime {
    Utc::now().with_timezone(&Chicago).naive_local()
}

/// Convert a UTC timestamp to Central Time.
pub fn utc_to_central(dt: DateTime<Utc>) -> NaiveDateTime {
    dt.with_timezone(&Chicago).naive_local()
}
