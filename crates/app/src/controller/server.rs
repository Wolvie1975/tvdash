//! The Plex server: what it is doing, scans and sessions.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use tracing::{debug, warn};
use tvdash_core::AppEvent;
use tvdash_core::events::PlayerStatus;
use tvdash_core::models::{PlayState, ServerActivity, ServerLibrary, ServerStream, ServerSummary, SourceKind};
use tvdash_media::plex::{PlexAdmin, PlexClient};
use tvdash_media::{MediaError, MediaSource};

use crate::format;
use super::Controller;

impl Controller {
    /// Active sessions on both servers, merged (other devices only; ours is the card itself).
    pub(super) fn poll_sessions(&self) {
        let sources = self.sources();
        let events = self.events.clone();
        tokio::spawn(async move {
            let mut all = Vec::new();
            for source in sources {
                match source.now_playing().await {
                    Ok(s) => all.extend(s),
                    Err(e) => debug!(source = source.kind().label(), error = %e, "sessions unavailable"),
                }
            }
            let _ = events.send(AppEvent::NowPlaying(all));
        });
    }

    pub(super) fn poll_server_summary(&self, refresh_libraries: bool) {
        let Some(plex) = self.plex.as_ref() else {
            let _ = self.events.send(AppEvent::ServerError("Plex isn't connected".into()));
            return;
        };
        let admin = match plex.admin() {
            Ok(admin) => admin,
            Err(error) => {
                warn!(error = %error, "couldn't create Plex admin client");
                let _ = self.events.send(AppEvent::ServerError(error.to_string()));
                return;
            }
        };
        let events = self.events.clone();
        let plex = plex.clone();
        let cached_sections = self.server_sections.clone();
        let refresh_libraries = match cached_sections.lock() {
            Ok(sections) => refresh_libraries || sections.iter().any(|section| section.refreshing),
            Err(error) => {
                warn!(error = %error, "Plex library section cache was poisoned");
                true
            }
        };
        let local_playback = self
            .playback
            .as_ref()
            .map(|playback| playback.status.clone())
            .filter(|status| status.item.source == SourceKind::Plex);
        tokio::spawn(async move {
            match fetch_server_summary(&admin, &plex, local_playback, cached_sections, refresh_libraries).await {
                Ok(summary) => {
                    let _ = events.send(AppEvent::ServerSummary(summary));
                }
                Err(error) => {
                    warn!(error = %error, "Plex server dashboard refresh failed");
                    let _ = events.send(AppEvent::ServerError(error.to_string()));
                }
            }
        });
    }

    pub(super) fn poll_server_activities(&self) {
        let Some(plex) = self.plex.as_ref() else {
            let _ = self.events.send(AppEvent::ServerError("Plex isn't connected".into()));
            return;
        };
        let admin = match plex.admin() {
            Ok(admin) => admin,
            Err(error) => {
                warn!(error = %error, "couldn't create Plex admin client for activities");
                return;
            }
        };
        let events = self.events.clone();
        tokio::spawn(async move {
            match admin.activities().await {
                Ok(activities) => {
                    let activities = activities
                        .into_iter()
                        .map(|activity| ServerActivity {
                            uuid: activity.uuid().to_owned(),
                            title: activity.title().to_owned(),
                            subtitle: activity.subtitle().to_owned(),
                            progress: activity.progress().unwrap_or_default().clamp(0.0, 100.0),
                            cancellable: activity.cancellable(),
                        })
                        .collect();
                    let _ = events.send(AppEvent::ServerActivities(activities));
                }
                Err(error) => warn!(error = %error, "Plex activity polling failed"),
            }
        });
    }

    pub(super) async fn server_scan(&self, index: Option<usize>) {
        let Some(plex) = self.plex.as_ref() else {
            self.toast("Plex isn't connected");
            return;
        };
        let admin = match plex.admin() {
            Ok(admin) => admin,
            Err(error) => {
                self.toast(format!("Plex admin API isn't available: {error}"));
                return;
            }
        };
        match index {
            Some(idx) => match admin.sections().await {
                Ok(sections) => {
                    let Some(section) = sections.get(idx) else {
                        self.toast("That library isn't available right now");
                        return;
                    };
                    if let Err(e) = admin.scan(Some(&section.key)).await {
                        self.toast(format!("Couldn't scan {}: {e}", section.title));
                    } else {
                        self.toast(format!("Scanning {}…", section.title));
                        self.poll_server_summary(true);
                        self.poll_server_activities();
                    }
                }

                Err(e) => self.toast(format!("Couldn't list libraries: {e}")),
            },
            None => {
                if let Err(e) = admin.scan(None).await {
                    self.toast(format!("Couldn't scan all libraries: {e}"));
                } else {
                    self.toast("Scanning libraries…");
                    self.poll_server_summary(true);
                    self.poll_server_activities();
                }
            }
        }
    }

    pub(super) async fn server_cancel_activity(&self, uuid: &str) {
        let Some(plex) = self.plex.as_ref() else {
            self.toast("Plex isn't connected");
            return;
        };
        let admin = match plex.admin() {
            Ok(admin) => admin,
            Err(error) => {
                self.toast(format!("Plex admin API isn't available: {error}"));
                return;
            }
        };
        match admin.cancel_activity(uuid).await {
            Ok(()) => {
                self.toast("Cancelled server activity");
                self.poll_server_summary(true);
                self.poll_server_activities();
            }
            Err(error) => self.toast(format!("Couldn't cancel activity: {error}")),
        }
    }

    pub(super) async fn server_terminate(&mut self, session_id: &str, reason: &str) {
        if session_id == "this-tv" {
            self.clear_tv().await;
            return;
        }
        let Some(plex) = self.plex.as_ref() else {
            self.toast("Plex isn't connected");
            return;
        };
        let admin = match plex.admin() {
            Ok(admin) => admin,
            Err(error) => {
                self.toast(format!("Plex admin API isn't available: {error}"));
                return;
            }
        };
        match admin.terminate(session_id, reason).await {
            Ok(()) => {
                self.toast("Stopped Plex stream");
                self.poll_server_summary(false);
            }
            Err(error) => self.toast(format!("Plex didn't stop the stream: {error}")),
        }
    }
}

async fn fetch_server_summary(
    admin: &PlexAdmin,
    plex: &PlexClient,
    local_playback: Option<PlayerStatus>,
    cached_sections: Arc<Mutex<Vec<ServerLibrary>>>,
    refresh_libraries: bool,
) -> tvdash_media::Result<ServerSummary> {
    let info = admin.server_info().await?;
    let sessions = plex.now_playing().await?;
    let resources = admin.resources().await?;
    let bandwidth = admin.bandwidth().await?;
    let libraries = if refresh_libraries {
        let sections = admin
            .sections()
            .await?
            .into_iter()
            .map(|section| ServerLibrary {
                title: section.title,
                item_count: section.item_count,
                scanned_ago: humanized_scan_age(section.scanned_at),
                refreshing: section.refreshing,
            })
            .collect::<Vec<_>>();
        let mut cached = cached_sections
            .lock()
            .map_err(|error| MediaError::Protocol(format!("server section cache poisoned: {error}")))?;
        *cached = sections.clone();
        sections
    } else {
        cached_sections
            .lock()
            .map_err(|error| MediaError::Protocol(format!("server section cache poisoned: {error}")))?
            .clone()
    };

    let latest_resource = resources.iter().max_by_key(|sample| sample.at());
    let cpu_percent = latest_resource
        .map(|resource| percent(resource.host_cpu_utilization().or_else(|| resource.process_cpu_utilization())))
        .unwrap_or(0);
    let ram_percent = latest_resource
        .map(|resource| percent(resource.host_memory_utilization().or_else(|| resource.process_memory_utilization())))
        .unwrap_or(0);
    let latest_bandwidth_at = bandwidth.iter().map(|sample| sample.at()).max();
    let bandwidth_by_at = bandwidth.iter().fold(BTreeMap::<i64, (u64, u64)>::new(), |mut samples, sample| {
        let value = samples.entry(sample.at()).or_default();
        if sample.lan() {
            value.0 = value.0.saturating_add(sample.bytes());
        } else {
            value.1 = value.1.saturating_add(sample.bytes());
        }
        samples
    });
    let bandwidth_mbps = latest_bandwidth_at
        .and_then(|at| bandwidth_by_at.get(&at))
        .map_or(0, |(lan, wan)| (lan.saturating_add(*wan).saturating_mul(8) / 6 / 1_000_000) as u32);
    let latest_at = resources.iter().map(|sample| sample.at()).max().unwrap_or_default();
    let mut resource_samples: Vec<_> =
        resources.iter().filter(|sample| latest_at.saturating_sub(sample.at()) <= 180).collect();
    resource_samples.sort_by_key(|sample| sample.at());
    if resource_samples.len() > 30 {
        resource_samples.drain(..resource_samples.len() - 30);
    }
    let cpu_host: Vec<f32> =
        resource_samples.iter().map(|sample| sample.host_cpu_utilization().unwrap_or_default()).collect();
    let cpu_process: Vec<f32> =
        resource_samples.iter().map(|sample| sample.process_cpu_utilization().unwrap_or_default()).collect();
    let ram_host: Vec<f32> =
        resource_samples.iter().map(|sample| sample.host_memory_utilization().unwrap_or_default()).collect();
    let ram_process: Vec<f32> =
        resource_samples.iter().map(|sample| sample.process_memory_utilization().unwrap_or_default()).collect();
    let newest_bandwidth_at = bandwidth_by_at.keys().next_back().copied().unwrap_or_default();
    let mut bandwidth_samples: Vec<_> = bandwidth_by_at
        .iter()
        .filter(|(at, _)| newest_bandwidth_at.saturating_sub(**at) <= 180)
        .map(|(_, values)| *values)
        .collect();
    if bandwidth_samples.len() > 30 {
        bandwidth_samples.drain(..bandwidth_samples.len() - 30);
    }
    let bandwidth_lan: Vec<f32> =
        bandwidth_samples.iter().map(|(bytes, _)| *bytes as f32 * 8.0 / 6.0 / 1_000_000.0).collect();
    let bandwidth_wan: Vec<f32> =
        bandwidth_samples.iter().map(|(_, bytes)| *bytes as f32 * 8.0 / 6.0 / 1_000_000.0).collect();
    let bandwidth_max = bandwidth_lan.iter().chain(&bandwidth_wan).copied().fold(0.0f32, f32::max);
    let bandwidth_scale = match bandwidth_max {
        x if x <= 10.0 => 10,
        x if x <= 25.0 => 25,
        x if x <= 50.0 => 50,
        x if x <= 100.0 => 100,
        x => (x / 100.0).ceil() as u32 * 100,
    };
    let mut streams_detail: Vec<ServerStream> = sessions
        .iter()
        .map(|session| ServerStream {
            session_id: session.session_id.clone(),
            local: false,
            title: format::item_line(&session.item),
            device: session.device.clone(),
            detail: format!(
                "{} · {} · {} · {}",
                "Plex",
                if session.transcoding { "Transcode" } else { "Direct play" },
                if session.state == PlayState::Paused { "Paused" } else { "Playing" },
                format::duration(session.position_ms),
            ),
        })
        .collect();
    if let Some(status) = local_playback {
        streams_detail.push(ServerStream {
            session_id: None,
            local: true,
            title: format::item_line(&status.item),
            device: "This TV".into(),
            detail: if status.state == PlayState::Paused { "Paused".into() } else { "Playing".into() },
        });
    }
    Ok(ServerSummary {
        name: format!("{} · Plex {}", info.friendly_name, info.version),
        streams: (sessions.len() + streams_detail.iter().filter(|stream| stream.local).count()) as u32,
        transcodes: sessions.iter().filter(|session| session.transcoding).count() as u32,
        bandwidth_mbps,
        cpu_percent,
        ram_percent,
        status: "● online".to_owned(),
        plex_pass: info.has_plex_pass(),
        cpu_host_path: graph_path(&cpu_host, 100.0),
        cpu_process_path: graph_path(&cpu_process, 100.0),
        ram_host_path: graph_path(&ram_host, 100.0),
        ram_process_path: graph_path(&ram_process, 100.0),
        bandwidth_lan_path: graph_path(&bandwidth_lan, bandwidth_scale as f32),
        bandwidth_wan_path: graph_path(&bandwidth_wan, bandwidth_scale as f32),
        bandwidth_scale,
        streams_detail,
        libraries,
    })
}

pub(super) fn graph_path(samples: &[f32], max: f32) -> String {
    let count = samples.len();
    if count == 0 || max <= 0.0 {
        return String::new();
    }
    let denominator = (count - 1).max(1) as f32;
    samples
        .iter()
        .enumerate()
        .map(|(i, value)| {
            let x = i as f32 * 300.0 / denominator;
            let y = 100.0 - (value / max).clamp(0.0, 1.0) * 100.0;
            format!("{} {x:.1} {y:.1}", if i == 0 { "M" } else { "L" })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn percent(value: Option<f32>) -> u32 {
    value.unwrap_or_default().clamp(0.0, 100.0) as u32
}

fn humanized_scan_age(timestamp: Option<u64>) -> String {
    let Some(timestamp) = timestamp else {
        return "recently".to_owned();
    };
    let now = std::time::SystemTime::now();
    let Ok(now) = now.duration_since(std::time::UNIX_EPOCH) else {
        return "recently".to_owned();
    };
    let elapsed = now.as_secs().saturating_sub(timestamp);
    match elapsed {
        0..=59 => "just now".to_owned(),
        60..=119 => "1 min ago".to_owned(),
        120..=3599 => format!("{} min ago", elapsed / 60),
        3600..=86399 => format!("{} h ago", elapsed / 3600),
        _ => format!("{} d ago", elapsed / 86400),
    }
}
