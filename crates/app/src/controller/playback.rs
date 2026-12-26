//! Playing, stopping and following a title.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use tracing::{error, info, warn};
use tvdash_core::AppEvent;
use tvdash_core::events::{PlayerStatus, Service};
use tvdash_core::models::{AccountStatus, MediaItem, PlayState, SourceKind};
use tvdash_media::{MediaError, MediaSource};
use tvdash_player::libmpv::Embedded;
use tvdash_player::mpv::{Mpv, MpvEvent, MpvOptions};

use crate::format;
use super::{fetch_posters, Controller, Internal, Playback, Player};

impl Controller {
    // ── Playback ────────────────────────────────────────────────────

    pub(super) async fn play(&mut self, item: MediaItem) {
        self.play_item(item, false).await;
    }

    pub(super) async fn play_item(&mut self, mut item: MediaItem, is_extra: bool) {
        self.clear_tv().await;
        if item.kind == tvdash_core::models::MediaKind::Series
            && let Some(plex) = &self.plex
        {
            let ep_key = match plex.show_on_deck(&item.id).await.ok().flatten() {
                Some(ep) => Some(ep.rating_key),
                None => match plex.show_seasons(&item.id).await.ok().and_then(|s| s.into_iter().next()) {
                    Some(season) => plex
                        .season_episodes(&season.rating_key)
                        .await
                        .ok()
                        .and_then(|eps| eps.into_iter().next())
                        .map(|ep| ep.rating_key),
                    None => None,
                },
            };
            if let Some(key) = ep_key
                && let Ok(Some(resolved)) = plex.item(&key).await
            {
                item = resolved;
            }
        }
        let Some(source) = self.source_for(item.source) else {
            self.toast(format!("{} isn't connected", item.source.label()));
            return;
        };
        let url = match source.stream_url(&item).await {
            Ok(u) => u,
            Err(e) => {
                if matches!(e, MediaError::Unauthorized) {
                    self.emit(AppEvent::Account(item.source, AccountStatus::Expired));
                }
                self.toast(format!("Can't play: {e}"));
                return;
            }
        };
        let opts = MpvOptions {
            binary: self.config.player.mpv.clone(),
            screen_name: self
                .tv_output
                .clone()
                .or_else(|| Some(self.config.display.tv_output.clone()).filter(|s| !s.is_empty())),
            title: format::item_line(&item),
            start_ms: item.resume_ms,
            fullscreen: !self.windowed,
        };
        let in_window = match &self.video {
            Some(slot) if !self.video_failed => match Embedded::spawn(&opts, &url) {
                Ok(e) => {
                    slot.attach(e.handle());
                    Some(Player::InWindow(e))
                }
                Err(e) => {
                    warn!(error = %e, "libmpv couldn't start; using mpv's own window");
                    None
                }
            },
            _ => None,
        };
        let player = match in_window {
            Some(p) => p,
            None => match Mpv::spawn(&opts, &url).await {
                Ok(m) => Player::Window(m),
                Err(e) => {
                    error!(error = %e, "couldn't start mpv");
                    self.health(Service::Player, Err(e.to_string()));
                    self.toast(format!("Couldn't start mpv: {e}"));
                    return;
                }
            },
        };
        let where_ = if player.in_window() { "in the window" } else { "in mpv's window" };
        info!(title = %item.title, resume_ms = ?item.resume_ms, where_, "playing on the TV");
        self.health(Service::Player, Ok(format!("playing {} ({where_})", item.title)));

        let start = if is_extra { 0 } else { item.resume_ms.unwrap_or(0) };
        let reporter = spawn_reporter(source, item.clone());
        let _ = reporter.send((start, PlayState::Playing));
        let is_plex_ep = !is_extra && item.source == SourceKind::Plex && item.kind == tvdash_core::models::MediaKind::Episode;
        let item_id = item.id.clone();
        let status =
            PlayerStatus { duration_ms: item.duration_ms, item, state: PlayState::Playing, position_ms: start };
        self.pending_next_ep = None;
        self.emit(AppEvent::NextEpisodePrompt(None));
        self.emit(AppEvent::Player(Some(status.clone())));
        self.playback = Some(Playback {
            status,
            player,
            reporter,
            last_emitted_sec: None,
            decode_hint_shown: false,
            ended_eof: false,
            markers: Vec::new(),
            credits_prompted: false,
            credits_dismissed: false,
            playing_extra: is_extra,
            sub_margin: crate::ticker::SUB_MARGIN,
        });
        if is_plex_ep && let Some(plex) = self.plex.clone() {
            let internal = self.internal.clone();
            tokio::spawn(async move {
                if let Ok(markers) = plex.markers(&item_id).await && !markers.is_empty() {
                    let _ = internal.send(Internal::Markers { item_id, markers });
                }
            });
        }
        self.save_runtime_state();
        self.update_inhibit().await;
        let internal = self.internal.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let _ = internal.send(Internal::Refresh);
        });
    }

    pub(super) async fn stop_playback(&mut self) {
        self.paused_for_weather = false;
        if let Some(p) = self.playback.take() {
            let _ = p.reporter.send((p.status.position_ms, PlayState::Stopped));
            self.detach_video(&p.player);
            p.player.quit().await;
            self.after_playback().await;
        }
    }

    /// The window stops drawing `player`'s video (it frees its side first).
    pub(super) fn detach_video(&self, player: &Player) {
        if player.in_window()
            && let Some(slot) = &self.video
        {
            slot.detach();
        }
    }

    /// Title, progress and end time over the video (`None` = until replaced).
    pub(super) async fn show_overlay(&mut self, duration_ms: Option<u32>) {
        let general = &self.config.general;
        let Some(p) = self.playback.as_mut() else { return };
        let text = format::overlay(&p.status, format::now_local(general.tz()), general.clock);
        if let Err(e) = p.player.show_text(&text, duration_ms).await {
            warn!(error = %e, "mpv overlay failed");
        }
    }

    /// The window can't draw video: carry on in mpv's own window from where it was.
    pub(super) async fn video_failed(&mut self, reason: String) {
        self.video_failed = true;
        let Some(p) = self.playback.as_ref().filter(|p| p.player.in_window()) else { return };
        let item = MediaItem { resume_ms: Some(p.status.position_ms), ..p.status.item.clone() };
        warn!(%reason, "in-window video failed; switching to mpv's own window");
        self.health(Service::Player, Err(format!("in-window video: {reason}")));
        self.stop_playback().await;
        self.play(item).await;
    }

    pub(super) async fn update_inhibit(&mut self) {
        let active = self.playback.is_some() || self.browser.is_some();
        if active && self.inhibit.is_none() {
            self.inhibit = crate::portal::IdleInhibit::acquire("Video playing on TV").await;
        } else if !active && let Some(inh) = self.inhibit.take() {
            inh.release().await;
        }
        self.ticker_sync();
    }

    async fn after_playback(&mut self) {
        self.save_runtime_state();
        self.update_inhibit().await;
        self.emit(AppEvent::Player(None));
        self.emit_sleep();
        // Give the server a moment to record the stop before re-reading resume points.
        let internal = self.internal.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let _ = internal.send(Internal::Refresh);
        });
    }

    pub(super) async fn on_mpv(&mut self, event: Option<MpvEvent>) {
        let Some(p) = self.playback.as_mut() else { return };
        let mut overlay: Option<Option<u32>> = None; // Some(duration) → show overlay
        match event {
            Some(MpvEvent::Position(secs)) => {
                p.status.position_ms = (secs.max(0.0) * 1000.0) as u64;
                let sec = p.status.position_ms / 1000;
                if p.last_emitted_sec == Some(sec) {
                    return;
                }
                p.last_emitted_sec = Some(sec);
                if p.status.item.kind == tvdash_core::models::MediaKind::Episode
                    && p.status.item.source == SourceKind::Plex
                    && should_prompt_credits(p.status.position_ms, &p.markers, p.credits_prompted)
                    && let Some(plex) = self.plex.clone()
                {
                    p.credits_prompted = true;
                    let item_id = p.status.item.id.clone();
                    let internal = self.internal.clone();
                    let events = self.events.clone();
                    let requested = self.posters_requested.clone();
                    tokio::spawn(async move {
                        if let Ok(Some(mut next_ep)) = plex.adjacent_episode(&item_id, true).await {
                            next_ep.resume_ms = None;
                            fetch_posters(plex, vec![next_ep.clone()], requested, events);
                            let _ = internal.send(Internal::NextAtCredits { item_id, next_ep });
                        }
                    });
                }
            }
            Some(MpvEvent::Duration(secs)) => {
                let first = p.status.duration_ms.is_none() || p.last_emitted_sec.is_none();
                p.status.duration_ms = Some((secs * 1000.0) as u64);
                if first {
                    overlay = Some(Some(5000));
                }
            }
            Some(MpvEvent::Paused(paused)) => {
                let state = if paused { PlayState::Paused } else { PlayState::Playing };
                if state == p.status.state {
                    return;
                }
                p.status.state = state;
                let _ = p.reporter.send((p.status.position_ms, state));
                // Paused: keep the overlay up. Resumed: hide it after 5 s.
                overlay = Some(if paused { None } else { Some(5000) });
            }
            Some(MpvEvent::Tracks { audio, sub }) => {
                let map = |xs: Vec<tvdash_player::mpv::TrackInfo>| -> Vec<tvdash_core::events::TrackInfo> {
                    xs.into_iter()
                        .map(|t| tvdash_core::events::TrackInfo {
                            id: t.id,
                            label: t.label,
                            selected: t.selected,
                        })
                        .collect()
                };
                let _ = self.events.send(AppEvent::Tracks {
                    audio: map(audio),
                    sub: map(sub),
                });
            }
            Some(MpvEvent::Ended { reason }) => {
                info!(reason, "mpv playback ended");
                if reason == "eof" {
                    p.ended_eof = true;
                    if let Some(dur) = p.status.item.duration_ms {
                        p.status.position_ms = dur;
                    }
                }
                return;
            }
            Some(MpvEvent::Error { prefix, text }) => {
                warn!(%prefix, %text, "mpv error");
                let _ = self
                    .events
                    .send(AppEvent::Health { service: Service::Player, result: Err(format!("{prefix}: {text}")) });
                if !p.decode_hint_shown
                    && let Some(hint) = decoder_hint(&prefix, &text)
                {
                    p.decode_hint_shown = true;
                    let _ = self.events.send(AppEvent::LongToast(hint));
                }
                return;
            }
            Some(MpvEvent::Exited) | None => {
                let p = self.playback.take().expect("checked above");
                self.detach_video(&p.player);
                let final_pos = if p.ended_eof {
                    p.status.item.duration_ms.unwrap_or(p.status.position_ms)
                } else {
                    p.status.position_ms
                };
                let _ = p.reporter.send((final_pos, PlayState::Stopped));
                info!("mpv exited; TV back to idle");
                self.after_playback().await;
                if !p.playing_extra && p.ended_eof {
                    let now = crate::sleep::now_unix();
                    let warn = self.config.sleep.warn_secs();
                    if self.sleep.item_finished(&p.status.item.id, now, warn) {
                        self.sleep_episode_finished = true;
                        self.sleep_finished_key = Some(p.status.item.id);
                        self.save_runtime_state();
                        self.emit_sleep();
                        return;
                    }
                } else if !p.playing_extra && self.sleep.item_stopped() {
                    self.save_runtime_state();
                    self.emit_sleep();
                    self.toast("Sleep timer off · playback stopped");
                }
                if !p.playing_extra && self.open_movie.as_deref() == Some(p.status.item.id.as_str()) {
                    self.open_movie(p.status.item.id.clone());
                }
                if !p.playing_extra
                    && p.ended_eof
                    && p.status.item.kind == tvdash_core::models::MediaKind::Episode
                    && p.status.item.source == SourceKind::Plex
                    && let Some(plex) = self.plex.clone()
                {
                    let item_id = p.status.item.id;
                    let events = self.events.clone();
                    let requested = self.posters_requested.clone();
                    tokio::spawn(async move {
                        if let Ok(Some(mut next_ep)) = plex.adjacent_episode(&item_id, true).await {
                            next_ep.resume_ms = None;
                            fetch_posters(plex, vec![next_ep.clone()], requested, events.clone());
                            let _ = events.send(AppEvent::NextEpisodePrompt(Some(next_ep)));
                        }
                    });
                }
                return;
            }
        }
        let status = p.status.clone();
        if let Some(duration) = overlay {
            let text = format::overlay(&status, format::now_local(self.config.general.tz()), self.config.general.clock);
            if let Err(e) = p.player.show_text(&text, duration).await {
                warn!(error = %e, "mpv overlay failed");
            }
        }
        self.emit(AppEvent::Player(Some(status)));
    }

    pub(super) fn report_tick(&self) {
        if let Some(p) = &self.playback
            && p.status.state == PlayState::Playing
        {
            let _ = p.reporter.send((p.status.position_ms, PlayState::Playing));
        }
    }
}

pub(super) fn should_prompt_credits(pos_ms: u64, markers: &[tvdash_media::plex::Marker], prompted: bool) -> bool {
    !prompted && markers.iter().any(|m| m.kind == "credits" && pos_ms >= m.start_time_offset)
}

/// Turn mpv's "can't decode" errors into something actionable. Fedora's own
/// ffmpeg ("ffmpeg-free") leaves out H.264/HEVC, so audio plays with no picture.
pub(super) fn decoder_hint(prefix: &str, text: &str) -> Option<String> {
    let video = prefix == "vd" || prefix.starts_with("ffmpeg/video");
    let audio = prefix == "ad" || prefix.starts_with("ffmpeg/audio");
    // Either the decoder can't start, or (OpenH264 with most H.264 movies) it starts
    // and then fails on every frame.
    let codec = text.strip_prefix("Failed to initialize a decoder for codec '").and_then(|r| r.split('\'').next());
    let decode_error = codec.is_some()
        || text.starts_with("Error while decoding frame")
        || text.contains("DecodeFrame")
        || text.starts_with("libopenh264");
    if !(decode_error && (video || audio)) {
        return None;
    }
    let what = match (codec, video) {
        (Some(c), true) => format!("{c} video"),
        (Some(c), false) => format!("{c} audio"),
        (None, true) => "this video".into(),
        (None, false) => "this audio".into(),
    };
    Some(format!(
        "mpv can't decode {what}, so there's no {}. On Fedora, install the full codecs from \
         RPM Fusion: sudo dnf swap ffmpeg-free ffmpeg --allowerasing",
        if video { "picture" } else { "sound" }
    ))
}

pub(super) fn spawn_reporter(source: Arc<dyn MediaSource>, item: MediaItem) -> UnboundedSender<(u64, PlayState)> {
    let (tx, mut rx) = unbounded_channel::<(u64, PlayState)>();
    tokio::spawn(async move {
        while let Some((pos, state)) = rx.recv().await {
            if let Err(e) = source.report_progress(&item, pos, state).await {
                warn!(source = source.kind().label(), ?state, error = %e, "progress report failed");
            }
        }
    });
    tx
}
