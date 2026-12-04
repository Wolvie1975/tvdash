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
