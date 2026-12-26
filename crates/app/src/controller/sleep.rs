//! The sleep timer.

use std::time::Duration;

use tvdash_core::AppEvent;
use tvdash_core::models::{PlayState, SourceKind};

use super::{quit_ui, Controller};

impl Controller {
    fn is_sleep_held(&self) -> bool {
        let Some(b) = &self.browser else { return false };
        if b.site.eq_ignore_ascii_case("Google Meet") {
            return true;
        }
        self.config.streaming.iter().any(|s| s.hold_sleep_timer && s.name.eq_ignore_ascii_case(&b.site))
    }

    fn sleep_snapshot(&self, now: i64) -> tvdash_core::SleepSnapshot {
        let warn_total = self.config.sleep.warn_secs();
        let default_minutes = if self.config.sleep.remember_last {
            self.sleep.last_minutes.unwrap_or(self.config.sleep.default)
        } else {
            self.config.sleep.default
        };
        let use_24h = self.config.general.clock == tvdash_core::config::ClockFormat::H24;
        let held = self.sleep_held;
        let active = self.sleep.is_active();
        let phase = self.sleep.phase().to_owned();
        let (left, ends_at, label) = match &self.sleep.timer {
            crate::sleep::SleepTimer::Off => (0, String::new(), "Off".into()),
            crate::sleep::SleepTimer::EndOfItem { .. } => {
                let is_movie = self
                    .playback
                    .as_ref()
                    .is_some_and(|p| p.status.item.kind == tvdash_core::models::MediaKind::Movie);
                (0, String::new(), if is_movie { "End of movie".into() } else { "End of episode".into() })
            }
            crate::sleep::SleepTimer::At { deadline } => {
                let left = (*deadline - now).max(0);
                let ends = crate::sleep::format_ends_at(*deadline, use_24h);
                let lbl = if held {
                    "Paused · on a call".into()
                } else {
                    crate::sleep::label(left)
                };
                (left, ends, lbl)
            }
        };
        tvdash_core::SleepSnapshot {
            active,
            phase,
            label,
            ends_at,
            left,
            warn_total,
            episode_finished: self.sleep_episode_finished,
            held,
            default_minutes,
        }
    }

    pub(super) fn emit_sleep(&mut self) {
        let now = crate::sleep::now_unix();
        let snap = self.sleep_snapshot(now);
        let plex_playing = self.playback.as_ref().is_some_and(|p| p.status.item.source == SourceKind::Plex);
        if let Some(tx) = &self.sleep_tx {
            let _ = tx.send(crate::home_cmd::SleepHttpState::from_snapshot(&snap, plex_playing));
        }
        let key = format!(
            "{}|{}|{}|{}|{}|{}",
            snap.phase,
            snap.label,
            snap.ends_at,
            if snap.phase == "warn" { snap.left } else { 0 },
            snap.episode_finished,
            snap.held
        );
        if key != self.sleep_last_key {
            self.sleep_last_key = key;
            self.emit(AppEvent::Sleep(snap));
        }
    }

    pub(super) async fn on_sleep_tick(&mut self) {
        let now = crate::sleep::now_unix();
        let warn = self.config.sleep.warn_secs();
        let held = self.is_sleep_held();
        self.sleep_held = held;
        if held {
            if self.sleep.hold(now, warn) {
                self.save_runtime_state();
            }
            self.emit_sleep();
            return;
        }
        match self.sleep.tick(now, warn) {
            crate::sleep::Tick::Idle => {}
            crate::sleep::Tick::Counting(_) => {
                self.emit_sleep();
            }
            crate::sleep::Tick::Warn(_) => {
                self.emit_sleep();
            }
            crate::sleep::Tick::Fire => {
                self.sleep_now().await;
            }
        }
    }

    pub(super) async fn sleep_now(&mut self) {
        self.toast("Going to sleep · saving your place");
        self.sleep.off();
        self.sleep_episode_finished = false;
        self.sleep_finished_key = None;

        if let Some(mut p) = self.playback.take() {
            self.detach_video(&p.player);
            let fade = self.config.sleep.fade_duration();
            let steps = 20u32;
            let step_wait = fade / steps;
            for _ in 0..steps {
                let _ = p.player.add_volume(-5).await;
                if !step_wait.is_zero() {
                    tokio::time::sleep(step_wait).await;
                }
            }
            let _ = p.player.set_pause(true).await;
            let _ = p.reporter.send((p.status.position_ms, PlayState::Stopped));
            tokio::time::sleep(Duration::from_millis(300)).await;
            let _ = p.player.set_volume(100.0).await;
            p.player.quit().await;
        }

        self.release_tv().await;
        tracing::info!("sleep timer fired");
        quit_ui();
    }

    /// Everything tvdash holds on the TV, released in order before the app exits:
    /// playback (reporting Stopped so Plex keeps your place), the browser, the
    /// sleep inhibitor, and the reattach state.
    pub(super) async fn release_tv(&mut self) {
        if self.playback.is_some() {
            self.stop_playback().await;
            // The Stopped report goes out from the reporter task; give it a moment
            // before the runtime shuts down.
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        self.close_browser().await;
        if let Some(inh) = self.inhibit.take() {
            inh.release().await;
        }
        crate::instance::RuntimeState::clear(&crate::instance::runtime_state_path());
    }
}
