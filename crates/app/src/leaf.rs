//! Pure Nissan Leaf charging math and text formatting (§B3).

use chrono::{DateTime, Duration, Utc};
use tvdash_core::{
    config::ClockFormat,
    events::ChargeEvent,
    models::ChargeSession,
};

use crate::format;

const OFFLINE_GRACE_MINS: i64 = 15;

#[derive(Debug, Clone, Default)]
pub struct ChargeState {
    pub configured: bool,
    pub target_pct: u8,
    pub last_session: Option<ChargeSession>,
    pub last_ok: Option<DateTime<Utc>>,
    pub last_err: Option<(DateTime<Utc>, String)>,
}

impl ChargeState {
    pub fn apply(&mut self, ev: ChargeEvent, now: DateTime<Utc>) {
        match ev {
            ChargeEvent::Off => {
                self.configured = false;
                self.last_session = None;
                self.last_ok = None;
                self.last_err = None;
            }
            ChargeEvent::Session { target_pct, session } => {
                self.configured = true;
                self.target_pct = target_pct;
                self.last_session = session;
                self.last_ok = Some(now);
                self.last_err = None;
            }
            ChargeEvent::Error(msg) => {
                self.configured = true;
                self.last_err = Some((now, msg));
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeafNow {
    pub pct_now: u8,
    pub start_frac: f32,
    pub now_frac: f32,
    pub target_frac: f32,
    pub time_frac: f32,
    pub minutes_left: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LeafView {
    Off,
    Offline { last: Option<ChargeSession>, since: DateTime<Utc> },
    Idle,
    Charging(LeafNow),
    Done(LeafNow),
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeafDisplay {
    pub state: &'static str,
    pub start: f32,
    pub now: f32,
    pub target: f32,
    pub time: f32,
    pub centre: String,
    pub centre_sub: String,
    pub headline: String,
    pub line2: String,
    pub line3: String,
    pub start_time: String,
    pub start_pct: String,
    pub stop_time: String,
    pub rate: String,
    pub source: String,
    pub warning: String,
    pub card_leaf: String,
}

fn compute_now(sess: &ChargeSession, target: u8, now: DateTime<Utc>) -> LeafNow {
    let elapsed_mins = ((now - sess.plugged_in_at).num_seconds() as f64 / 60.0).max(0.0);
    let gained = if sess.minutes_per_pct > 0.0 {
        (elapsed_mins / sess.minutes_per_pct).floor() as u8
    } else {
        0
    };
    let pct_now = sess.start_pct.saturating_add(gained).clamp(sess.start_pct, target);
    let total_secs = (sess.stop_at - sess.plugged_in_at).num_seconds().max(1) as f32;
    let elapsed_secs = (now - sess.plugged_in_at).num_seconds() as f32;
    let time_frac = (elapsed_secs / total_secs).clamp(0.0, 1.0);
    let minutes_left = (sess.stop_at - now).num_minutes().max(0);
    LeafNow {
        pct_now,
        start_frac: (sess.start_pct as f32 / 100.0).clamp(0.0, 1.0),
        now_frac: (pct_now as f32 / 100.0).clamp(0.0, 1.0),
        target_frac: (target as f32 / 100.0).clamp(0.0, 1.0),
        time_frac,
        minutes_left,
    }
}

/// Pure Leaf view state against `now`, keeping the last good session for up to 15 min on error.
pub fn view(state: &ChargeState, now: DateTime<Utc>) -> LeafView {
    if !state.configured {
        return LeafView::Off;
    }
    let is_err = match (state.last_ok, &state.last_err) {
        (_, None) => false,
        (None, Some(_)) => true,
        (Some(ok), Some((err_at, _))) => err_at > &ok,
    };
    if is_err {
        let within_grace = state
            .last_ok
            .is_some_and(|ok| now - ok <= Duration::minutes(OFFLINE_GRACE_MINS));
        if within_grace {
            if let Some(sess) = &state.last_session {
                let ln = compute_now(sess, state.target_pct, now);
                return if now < sess.stop_at {
                    LeafView::Charging(ln)
                } else {
                    LeafView::Done(ln)
                };
            }
        }
        let since = state.last_err.as_ref().map(|(t, _)| *t).unwrap_or(now);
        return LeafView::Offline {
            last: state.last_session.clone(),
            since,
        };
    }

    match &state.last_session {
        None => LeafView::Idle,
        Some(sess) => {
            let ln = compute_now(sess, state.target_pct, now);
            if now < sess.stop_at {
                LeafView::Charging(ln)
            } else {
                LeafView::Done(ln)
            }
        }
    }
}

fn fmt_time(dt: DateTime<Utc>, tz: Option<chrono_tz::Tz>, clock: ClockFormat) -> String {
    let local = match tz {
        Some(z) => dt.with_timezone(&z).naive_local(),
        None => dt.with_timezone(&chrono::Local).naive_local(),
    };
    format::hm(local, clock)
}

pub fn format_left(mins: i64) -> String {
    let mins = mins.max(0);
    if mins >= 60 {
        format!("{} h {} m", mins / 60, mins % 60)
    } else {
        format!("{mins} m")
    }
}

fn band_prefix(band: tvdash_core::models::ChargeBand) -> &'static str {
    match band {
        tvdash_core::models::ChargeBand::Normal => "Normal band",
        tvdash_core::models::ChargeBand::Cold => "Cold band",
        tvdash_core::models::ChargeBand::Deep => "Deep cold band",
    }
}

pub fn display(
    state: &ChargeState,
    now: DateTime<Utc>,
    tz: Option<chrono_tz::Tz>,
    clock: ClockFormat,
) -> LeafDisplay {
    let v = view(state, now);
    let has_err = match (state.last_ok, &state.last_err) {
        (_, None) => false,
        (None, Some(_)) => true,
        (Some(ok), Some((err_at, _))) => err_at > &ok,
    };
    let source = state
        .last_ok
        .map(|ok| format!("From My-Dashboard · updated {}", fmt_time(ok, tz, clock)))
        .unwrap_or_default();
    let warning = if has_err {
        match state.last_ok {
            Some(ok) => format!("Couldn't reach My-Dashboard · last update {}", fmt_time(ok, tz, clock)),
            None => "Couldn't reach My-Dashboard".into(),
        }
    } else {
        String::new()
    };

    match v {
        LeafView::Off => LeafDisplay {
            state: "off",
            start: 0.0,
            now: 0.0,
            target: 0.0,
            time: 0.0,
            centre: "—".into(),
            centre_sub: String::new(),
            headline: "Leaf charging isn't set up".into(),
            line2: "Add [my_dashboard] url to config.toml".into(),
            line3: String::new(),
            start_time: String::new(),
            start_pct: String::new(),
            stop_time: String::new(),
            rate: String::new(),
            source: String::new(),
            warning: String::new(),
            card_leaf: String::new(),
        },
        LeafView::Idle => LeafDisplay {
            state: "idle",
            start: 0.0,
            now: 0.0,
            target: 0.0,
            time: 0.0,
            centre: "—".into(),
            centre_sub: String::new(),
            headline: "No charge set".into(),
            line2: "Start one on your phone".into(),
            line3: String::new(),
            start_time: String::new(),
            start_pct: String::new(),
            stop_time: String::new(),
            rate: String::new(),
            source,
            warning: String::new(),
            card_leaf: String::new(),
        },
        LeafView::Offline { .. } => LeafDisplay {
            state: "offline",
            start: 0.0,
            now: 0.0,
            target: 0.0,
            time: 0.0,
            centre: "—".into(),
            centre_sub: String::new(),
            headline: "My-Dashboard offline".into(),
            line2: "Leaf charging shows here when it's back".into(),
            line3: String::new(),
            start_time: String::new(),
            start_pct: String::new(),
            stop_time: String::new(),
            rate: String::new(),
            source: String::new(),
            warning,
            card_leaf: String::new(),
        },
        LeafView::Charging(ln) => {
            let sess = state.last_session.as_ref().expect("session present");
            let stop_t = fmt_time(sess.stop_at, tz, clock);
            let plug_t = fmt_time(sess.plugged_in_at, tz, clock);
            LeafDisplay {
                state: "charging",
                start: ln.start_frac,
                now: ln.now_frac,
                target: ln.target_frac,
                time: ln.time_frac,
                centre: format!("{}%", ln.pct_now),
                centre_sub: "estimated".into(),
                headline: format!("Stop at {stop_t}"),
                line2: format!("{} left · to {}%", format_left(ln.minutes_left), state.target_pct),
                line3: format!("Plugged in {plug_t} at {}%", sess.start_pct),
                start_time: plug_t,
                start_pct: format!("{}%", sess.start_pct),
                stop_time: stop_t.clone(),
                rate: format!("{} ({}) · {} min per 1%", band_prefix(sess.band), sess.band.label(), sess.minutes_per_pct),
                source,
                warning,
                card_leaf: format!("Leaf stop {stop_t}"),
            }
        }
        LeafView::Done(ln) => {
            let sess = state.last_session.as_ref().expect("session present");
            let stop_t = fmt_time(sess.stop_at, tz, clock);
            let plug_t = fmt_time(sess.plugged_in_at, tz, clock);
            LeafDisplay {
                state: "done",
                start: ln.start_frac,
                now: ln.now_frac,
                target: ln.target_frac,
                time: ln.time_frac,
                centre: format!("{}%", state.target_pct),
                centre_sub: "reached".into(),
                headline: "Turn the charger off".into(),
                line2: format!("{}% reached at {stop_t}", state.target_pct),
                line3: format!("Plugged in {plug_t} at {}%", sess.start_pct),
                start_time: plug_t,
                start_pct: format!("{}%", sess.start_pct),
                stop_time: stop_t,
                rate: format!("{} ({}) · {} min per 1%", band_prefix(sess.band), sess.band.label(), sess.minutes_per_pct),
                source,
                warning,
                card_leaf: "Leaf · turn the charger off".into(),
            }
        }
    }
}

// ── Alerts (toasts + emails) ─────────────────────────────────────────

/// "Almost done" warning lead time.
pub const WARN_MINS: i64 = 5;
/// "Done" fires only for a charge that finished at most this long ago (no repeat on restart hours later).
const DONE_FRESH_MINS: i64 = 10;

#[derive(Debug, Clone, PartialEq)]
pub enum LeafAlert {
    /// A new session appeared (idle → charging).
    Started { stop_at: DateTime<Utc> },
    /// `WARN_MINS` or less left.
    Soon { stop_at: DateTime<Utc>, mins_left: i64 },
    /// Stop time reached.
    Done { stop_at: DateTime<Utc>, target: u8 },
    /// Session removed before its stop time (charging → idle).
    Cancelled,
}

impl LeafAlert {
    /// Only the "almost done" and "done" alerts are emailed.
    pub fn emails(&self) -> bool {
        matches!(self, LeafAlert::Soon { .. } | LeafAlert::Done { .. })
    }
}

/// Remembers what was already announced, so every alert fires once per session.
/// Fed from both the 60 s poll and the 30 s tick, so time-based alerts never get missed.
#[derive(Debug, Clone, Default)]
pub struct AlertTracker {
    prev: Option<&'static str>,
    soon_for: Option<DateTime<Utc>>,
    done_for: Option<DateTime<Utc>>,
}

impl AlertTracker {
    pub fn step(&mut self, state: &ChargeState, now: DateTime<Utc>) -> Vec<LeafAlert> {
        let v = view(state, now);
        let kind = match &v {
            LeafView::Off => "off",
            LeafView::Offline { .. } => "offline",
            LeafView::Idle => "idle",
            LeafView::Charging(_) => "charging",
            LeafView::Done(_) => "done",
        };
        let stop_at = state.last_session.as_ref().map(|s| s.stop_at);
        let mut out = Vec::new();
        match (&v, stop_at) {
            (LeafView::Charging(_), Some(stop_at)) => {
                if self.prev == Some("idle") {
                    out.push(LeafAlert::Started { stop_at });
                }
                let secs_left = (stop_at - now).num_seconds();
                if secs_left <= WARN_MINS * 60 && self.soon_for != Some(stop_at) {
                    self.soon_for = Some(stop_at);
                    out.push(LeafAlert::Soon { stop_at, mins_left: (secs_left + 59) / 60 });
                }
            }
            (LeafView::Done(_), Some(stop_at)) => {
                if self.done_for != Some(stop_at) {
                    self.done_for = Some(stop_at);
                    self.soon_for = Some(stop_at);
                    if now - stop_at <= Duration::minutes(DONE_FRESH_MINS) {
                        out.push(LeafAlert::Done { stop_at, target: state.target_pct });
                    }
                }
            }
            (LeafView::Idle, _) if self.prev == Some("charging") => out.push(LeafAlert::Cancelled),
            _ => {}
        }
        self.prev = Some(kind);
        out
    }
}

/// Toast text for an alert, and whether it's the long (30 s) kind.
pub fn alert_toast(a: &LeafAlert, tz: Option<chrono_tz::Tz>, clock: ClockFormat) -> (String, bool) {
    match a {
        LeafAlert::Started { stop_at } => (format!("Leaf charging · stops at {}", fmt_time(*stop_at, tz, clock)), false),
        LeafAlert::Soon { stop_at, mins_left } => (
            format!("Leaf almost done · stops in {} at {}", format_left(*mins_left), fmt_time(*stop_at, tz, clock)),
            true,
        ),
        LeafAlert::Done { target, .. } => (format!("Leaf reached {target}% · turn the charger off"), true),
        LeafAlert::Cancelled => ("Leaf charge cancelled".into(), false),
    }
}

/// Email subject + body for an alert that is emailed.
pub fn alert_email(a: &LeafAlert, tz: Option<chrono_tz::Tz>, clock: ClockFormat) -> Option<(String, String)> {
    match a {
        LeafAlert::Soon { stop_at, mins_left } => {
            let t = fmt_time(*stop_at, tz, clock);
            Some((
                format!("Leaf: {} left · stops at {t}", format_left(*mins_left)),
                format!("The Leaf charge stops at {t}. Get ready to turn the charger off.\n\n— tvdash"),
            ))
        }
        LeafAlert::Done { stop_at, target } => {
            let t = fmt_time(*stop_at, tz, clock);
            Some((
                "Leaf: charge done · turn the charger off".into(),
                format!("The Leaf reached {target}% at {t}. Turn the charger off.\n\n— tvdash"),
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use tvdash_core::models::ChargeBand;

    use super::*;

    fn sample_session() -> ChargeSession {
        // Plugged in 2026-12-04T03:11:00Z (9:11 PM CST) at 34%, stop 06:10:00Z (12:10 AM CST)
        ChargeSession {
            start_pct: 34,
            band: ChargeBand::Cold,
            minutes_per_pct: 3.5,
            plugged_in_at: Utc.with_ymd_and_hms(2026, 12, 4, 3, 11, 0).unwrap(),
            needed_pct: 51,
            minutes: 179,
            stop_at: Utc.with_ymd_and_hms(2026, 12, 4, 6, 10, 0).unwrap(),
        }
    }

    #[test]
    fn off_and_idle_states() {
        let now = Utc.with_ymd_and_hms(2026, 12, 4, 4, 20, 0).unwrap();
        let mut st = ChargeState::default();
        assert_eq!(view(&st, now), LeafView::Off);

        st.apply(ChargeEvent::Session { target_pct: 85, session: None }, now);
        assert_eq!(view(&st, now), LeafView::Idle);
    }

    #[test]
    fn charging_pct_time_frac_and_text() {
        let tz: chrono_tz::Tz = "America/Chicago".parse().unwrap();
        let sess = sample_session();
        let now = Utc.with_ymd_and_hms(2026, 12, 4, 4, 20, 0).unwrap(); // 10:20 PM CST (69 mins in -> 34 + floor(69/3.5) = 53%)
        let mut st = ChargeState::default();
        st.apply(ChargeEvent::Session { target_pct: 85, session: Some(sess) }, now);

        let d = display(&st, now, Some(tz), ClockFormat::H12);
        assert_eq!(d.state, "charging");
        assert_eq!(d.centre, "53%");
        assert_eq!(d.centre_sub, "estimated");
        assert_eq!(d.headline, "Stop at 12:10 AM");
        assert_eq!(d.line2, "1 h 50 m left · to 85%");
        assert_eq!(d.line3, "Plugged in 9:11 PM at 34%");
        assert_eq!(d.rate, "Cold band (15–31°F) · 3.5 min per 1%");
        assert_eq!(d.card_leaf, "Leaf stop 12:10 AM");

        // 24-hour clock format
        let d24 = display(&st, now, Some(tz), ClockFormat::H24);
        assert_eq!(d24.headline, "Stop at 00:10");
        assert_eq!(d24.line3, "Plugged in 21:11 at 34%");

        // Under 1 hour left
        let near = Utc.with_ymd_and_hms(2026, 12, 4, 5, 22, 0).unwrap(); // 48 m left
        let d_near = display(&st, near, Some(tz), ClockFormat::H12);
        assert_eq!(d_near.line2, "48 m left · to 85%");
    }

    #[test]
    fn done_and_offline_grace() {
        let tz: chrono_tz::Tz = "America/Chicago".parse().unwrap();
        let sess = sample_session();
        let ok_at = Utc.with_ymd_and_hms(2026, 12, 4, 6, 0, 0).unwrap();
        let mut st = ChargeState::default();
        st.apply(ChargeEvent::Session { target_pct: 85, session: Some(sess) }, ok_at);

        // Done when now >= stop_at
        let done_at = Utc.with_ymd_and_hms(2026, 12, 4, 6, 15, 0).unwrap();
        let d_done = display(&st, done_at, Some(tz), ClockFormat::H12);
        assert_eq!(d_done.state, "done");
        assert_eq!(d_done.centre, "85%");
        assert_eq!(d_done.headline, "Turn the charger off");
        assert_eq!(d_done.card_leaf, "Leaf · turn the charger off");

        // Offline within 15 min -> keeps showing last session + warning
        st.apply(ChargeEvent::Error("timeout".into()), Utc.with_ymd_and_hms(2026, 12, 4, 6, 5, 0).unwrap());
        let within = Utc.with_ymd_and_hms(2026, 12, 4, 6, 12, 0).unwrap();
        let d_grace = display(&st, within, Some(tz), ClockFormat::H12);
        assert_eq!(d_grace.state, "done");
        assert!(d_grace.warning.contains("Couldn't reach My-Dashboard"));

        // Offline after 15 min -> Offline state
        let expired = Utc.with_ymd_and_hms(2026, 12, 4, 6, 20, 0).unwrap();
        let d_off = display(&st, expired, Some(tz), ClockFormat::H12);
        assert_eq!(d_off.state, "offline");
        assert_eq!(d_off.headline, "My-Dashboard offline");
    }

    fn at(h: u32, m: u32, s: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 4, h, m, s).unwrap()
    }

    #[test]
    fn alerts_start_soon_done_once_each() {
        let sess = sample_session(); // stop 06:10:00Z
        let mut st = ChargeState::default();
        let mut tr = AlertTracker::default();

        st.apply(ChargeEvent::Session { target_pct: 85, session: None }, at(3, 0, 0));
        assert!(tr.step(&st, at(3, 0, 0)).is_empty());

        st.apply(ChargeEvent::Session { target_pct: 85, session: Some(sess.clone()) }, at(3, 12, 0));
        assert_eq!(tr.step(&st, at(3, 12, 0)), vec![LeafAlert::Started { stop_at: sess.stop_at }]);
        assert!(tr.step(&st, at(4, 0, 0)).is_empty());

        // 30 s ticks: 5 m 30 s left → nothing; 5 m left → Soon (5 m); 4 m 30 s → nothing more.
        assert!(tr.step(&st, at(6, 4, 30)).is_empty());
        assert_eq!(tr.step(&st, at(6, 5, 0)), vec![LeafAlert::Soon { stop_at: sess.stop_at, mins_left: 5 }]);
        assert!(tr.step(&st, at(6, 5, 30)).is_empty());

        // The tick crosses stop_at before any poll → Done still fires (the old bug), once.
        assert_eq!(tr.step(&st, at(6, 10, 0)), vec![LeafAlert::Done { stop_at: sess.stop_at, target: 85 }]);
        assert!(tr.step(&st, at(6, 10, 30)).is_empty());
        st.apply(ChargeEvent::Session { target_pct: 85, session: Some(sess.clone()) }, at(6, 11, 0));
        assert!(tr.step(&st, at(6, 11, 0)).is_empty());

        // My-Dashboard clears the session 30 min later → no "cancelled".
        st.apply(ChargeEvent::Session { target_pct: 85, session: None }, at(6, 40, 0));
        assert!(tr.step(&st, at(6, 40, 0)).is_empty());
    }

    #[test]
    fn alert_soon_rounds_up_between_ticks() {
        let sess = sample_session();
        let mut st = ChargeState::default();
        st.apply(ChargeEvent::Session { target_pct: 85, session: Some(sess.clone()) }, at(6, 0, 0));
        let mut tr = AlertTracker::default();
        assert!(tr.step(&st, at(6, 0, 0)).is_empty()); // startup mid-charge: no "Started"
        assert_eq!(tr.step(&st, at(6, 5, 20)), vec![LeafAlert::Soon { stop_at: sess.stop_at, mins_left: 5 }]);
    }

    #[test]
    fn alert_cancelled_and_stale_done_skipped() {
        let sess = sample_session();
        let mut st = ChargeState::default();
        let mut tr = AlertTracker::default();
        st.apply(ChargeEvent::Session { target_pct: 85, session: Some(sess.clone()) }, at(4, 0, 0));
        tr.step(&st, at(4, 0, 0));
        st.apply(ChargeEvent::Session { target_pct: 85, session: None }, at(4, 1, 0));
        assert_eq!(tr.step(&st, at(4, 1, 0)), vec![LeafAlert::Cancelled]);

        // tvdash started 20 min after the stop time: no late "done" alert.
        let mut st2 = ChargeState::default();
        st2.apply(ChargeEvent::Session { target_pct: 85, session: Some(sess) }, at(6, 30, 0));
        assert!(AlertTracker::default().step(&st2, at(6, 30, 0)).is_empty());
    }

    #[test]
    fn alert_texts() {
        let tz: chrono_tz::Tz = "America/Chicago".parse().unwrap();
        let stop_at = sample_session().stop_at;
        let soon = LeafAlert::Soon { stop_at, mins_left: 5 };
        assert_eq!(
            alert_toast(&soon, Some(tz), ClockFormat::H12),
            ("Leaf almost done · stops in 5 m at 12:10 AM".into(), true)
        );
        let (subj, body) = alert_email(&soon, Some(tz), ClockFormat::H12).unwrap();
        assert_eq!(subj, "Leaf: 5 m left · stops at 12:10 AM");
        assert!(body.contains("12:10 AM"));

        let done = LeafAlert::Done { stop_at, target: 85 };
        assert_eq!(alert_toast(&done, Some(tz), ClockFormat::H12).0, "Leaf reached 85% · turn the charger off");
        assert!(alert_email(&done, Some(tz), ClockFormat::H12).unwrap().1.contains("85% at 12:10 AM"));

        let started = LeafAlert::Started { stop_at };
        assert_eq!(alert_toast(&started, Some(tz), ClockFormat::H12), ("Leaf charging · stops at 12:10 AM".into(), false));
        assert!(alert_email(&started, Some(tz), ClockFormat::H12).is_none());
        assert!(!LeafAlert::Cancelled.emails());
        assert!(soon.emails() && done.emails());
    }

    #[test]
    fn time_frac_clamps_0_to_1() {
        let sess = sample_session();
        assert_eq!(compute_now(&sess, 85, sess.plugged_in_at).time_frac, 0.0);
        assert_eq!(compute_now(&sess, 85, sess.stop_at).time_frac, 1.0);
        assert_eq!(
            compute_now(&sess, 85, sess.stop_at + Duration::minutes(10)).time_frac,
            1.0
        );
    }
}
