//! Scores, the schedule and the ticker.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::mpsc::UnboundedSender;
use tracing::{info, warn};
use tvdash_core::events::Service;
use tvdash_core::{secrets, AppEvent, SecretKey};

use super::{decode_sports_logo, Controller, Internal};

impl Controller {
    pub(super) async fn init_events(&self) {
        let configured = tokio::task::spawn_blocking(|| secrets::get(SecretKey::EventsSqlPassword))
            .await
            .ok()
            .and_then(|r| r.ok())
            .flatten()
            .is_some_and(|s| !s.trim().is_empty());
        self.emit(AppEvent::EventsPasswordConfigured(configured));
    }

    pub(super) async fn set_events_password(&self, pw: Option<String>) {
        match pw {
            Some(password) => {
                let res = tokio::task::spawn_blocking(move || {
                    secrets::set(SecretKey::EventsSqlPassword, &password)
                })
                .await;
                match res {
                    Ok(Ok(())) => {
                        self.emit(AppEvent::EventsPasswordConfigured(true));
                        self.toast("Sports SQL password saved");
                    }
                    Ok(Err(e)) => self.toast(format!("Couldn't save password: {e}")),
                    Err(e) => self.toast(format!("Keyring task failed: {e}")),
                }
            }
            None => {
                let _ = tokio::task::spawn_blocking(|| secrets::delete(SecretKey::EventsSqlPassword)).await;
                self.emit(AppEvent::EventsPasswordConfigured(false));
                self.toast("Sports SQL password removed");
            }
        }
    }

    pub(super) fn load_sports_events(&self, schedule: String, page: u32) {
        let cfg = self.config.events.clone();
        let events = self.events.clone();
        let logos_req = self.sports_logos_requested.clone();
        let all_days = crate::dashboards::of(self.config.display.dashboard_ui).info().all_sports_days;
        tokio::spawn(async move {
            let pw = tokio::task::spawn_blocking(|| secrets::get(SecretKey::EventsSqlPassword))
                .await
                .ok()
                .and_then(|r| r.ok())
                .flatten()
                .unwrap_or_default();
            let res = if all_days {
                tvdash_events::fetch_days(&cfg, &pw, &schedule, 7, 4).await
            } else {
                tvdash_events::fetch_page(&cfg, &pw, &schedule, page, tvdash_events::UPCOMING_DAYS).await
            };
            match res {
                Ok(data) => {
                    let count = data.total_count;
                    let _ = events.send(AppEvent::Health {
                        service: Service::Events,
                        result: Ok(format!("{count} upcoming")),
                    });
                    let mut logo_urls = Vec::new();
                    for c in &data.choices {
                        if let Some(u) = crate::bridge::league_logo_url(&c.value) {
                            logo_urls.push(u.to_string());
                        }
                    }
                    for day in &data.days {
                        for lg in &day.leagues {
                            for g in &lg.games {
                                if let Some(u) = &g.away_logo_url {
                                    logo_urls.push(u.clone());
                                }
                                if let Some(u) = &g.home_logo_url {
                                    logo_urls.push(u.clone());
                                }
                            }
                        }
                    }
                    let _ = events.send(AppEvent::SportsEvents(Ok(data)));
                    Self::spawn_sports_logos(logo_urls, logos_req, events);
                }
                Err(e) => {
                    let msg = e.to_string();
                    let _ = events.send(AppEvent::Health {
                        service: Service::Events,
                        result: Err(msg.clone()),
                    });
                    let _ = events.send(AppEvent::SportsEvents(Err(msg)));
                }
            }
        });
    }

    pub(super) fn load_scoreboard(&self, day: String, show: String, final_only: bool) {
        self.fetch_scores(day, show, final_only, false);
    }

    pub(super) fn load_score_summary(&self, day: String) {
        self.fetch_scores(day, String::new(), false, true);
    }

    fn fetch_scores(&self, day: String, show: String, final_only: bool, summary: bool) {
        let cfg = self.config.events.clone();
        let events = self.events.clone();
        let logos_req = self.sports_logos_requested.clone();
        tokio::spawn(async move {
            let pw = tokio::task::spawn_blocking(|| secrets::get(SecretKey::EventsSqlPassword))
                .await
                .ok()
                .and_then(|r| r.ok())
                .flatten()
                .unwrap_or_default();
            let res = tvdash_events::scoreboard::fetch_scoreboard(&cfg, &pw, &day, &show, final_only).await;
            if summary {
                let _ = events.send(AppEvent::ScoreSummary { day, result: res.map_err(|err| err.to_string()) });
                return;
            }
            match res {
                Ok(data) => {
                    let count: usize = data.groups.iter().map(|g| g.games.len()).sum();
                    let _ = events.send(AppEvent::Health {
                        service: Service::Events,
                        result: Ok(format!("{count} scoreboard games")),
                    });
                    let mut logo_urls = Vec::new();
                    for c in &data.choices {
                        if let Some(u) = crate::bridge::league_logo_url(&c.value) {
                            logo_urls.push(u.to_string());
                        }
                    }
                    for grp in &data.groups {
                        for g in &grp.games {
                            if let Some(u) = &g.away_logo_url {
                                logo_urls.push(u.clone());
                            }
                            if let Some(u) = &g.home_logo_url {
                                logo_urls.push(u.clone());
                            }
                        }
                    }
                    let _ = events.send(AppEvent::Scoreboard(Ok(data)));
                    Self::spawn_sports_logos(logo_urls, logos_req, events);
                }
                Err(e) => {
                    let msg = e.to_string();
                    let _ = events.send(AppEvent::Health {
                        service: Service::Events,
                        result: Err(msg.clone()),
                    });
                    let _ = events.send(AppEvent::Scoreboard(Err(msg)));
                }
            }
        });
    }

    pub(super) fn spawn_sports_logos(
        urls: Vec<String>,
        requested: Arc<Mutex<HashSet<String>>>,
        events: UnboundedSender<AppEvent>,
    ) {
        let todo: Vec<String> = {
            let mut guard = requested.lock().unwrap();
            urls.into_iter().filter(|u| guard.insert(u.clone())).collect()
        };
        if todo.is_empty() {
            return;
        }
        tokio::spawn(async move {
            let client = match reqwest::Client::builder().timeout(Duration::from_secs(8)).build() {
                Ok(c) => c,
                Err(_) => return,
            };
            for url in todo {
                let Ok(resp) = client.get(&url).send().await else {
                    requested.lock().unwrap().remove(&url);
                    continue;
                };
                if !resp.status().is_success() {
                    requested.lock().unwrap().remove(&url);
                    continue;
                }
                let Ok(bytes) = resp.bytes().await else {
                    requested.lock().unwrap().remove(&url);
                    continue;
                };
                if let Some(image) = tokio::task::spawn_blocking(move || decode_sports_logo(&bytes))
                    .await
                    .ok()
                    .flatten()
                {
                    let _ = events.send(AppEvent::SportsLogo { url, image });
                } else {
                    requested.lock().unwrap().remove(&url);
                }
            }
        });
    }

    /// What's on the TV, for the ticker.
    fn ticker_playing(&self) -> crate::ticker::Playing {
        use crate::ticker::Playing;
        if let Some(p) = &self.playback {
            let item = &p.status.item;
            let series = (item.kind == tvdash_core::models::MediaKind::Episode).then(|| item.subtitle.clone()).flatten();
            return Playing::Plex { series, in_window: p.player.in_window() };
        }
        match &self.browser {
            Some(b) => match self.config.streaming.iter().find(|s| s.name.eq_ignore_ascii_case(&b.site)) {
                Some(site) => Playing::Site(site.name.clone()),
                None => Playing::Other,
            },
            None => Playing::Nothing,
        }
    }

    /// Playback, the browser or `[ticker]` changed: start or stop polling, reset "hidden".
    pub(super) fn ticker_sync(&mut self) {
        let playing = self.ticker_playing();
        let covered = crate::ticker::covers(&self.config.ticker, &playing);
        let was = self.ticker.is_active();
        self.ticker.update(playing, covered, std::time::Instant::now());
        if was != covered {
            info!(on = covered, "ticker polling");
        }
        self.ticker_poll();
        self.publish_ticker();
    }

    /// Start the fetches that are due (called every second while running).
    pub(super) fn ticker_poll(&mut self) {
        let due = self.ticker.due(std::time::Instant::now());
        if !due.scores && !due.headlines {
            return;
        }
        let cfg = self.config.events.clone();
        let ticker = self.config.ticker.clone();
        let internal = self.internal.clone();
        let generation = due.generation;
        tokio::spawn(async move {
            let pw = tokio::task::spawn_blocking(|| secrets::get(SecretKey::EventsSqlPassword))
                .await
                .ok()
                .and_then(|r| r.ok())
                .flatten()
                .unwrap_or_default();
            if due.scores {
                let result = if ticker.scores {
                    tvdash_events::ticker::fetch_scores(&cfg, &pw).await.map_err(|e| e.to_string())
                } else {
                    Ok(Vec::new())
                };
                let _ = internal.send(Internal::TickerScores { generation, result });
            }
            if due.headlines {
                let result = if ticker.sections.is_empty() {
                    Ok(Vec::new())
                } else {
                    tvdash_events::ticker::fetch_headlines(
                        &cfg,
                        &pw,
                        ticker.max_age(),
                        &ticker.sections,
                        &ticker.topics_profile,
                    )
                    .await
                    .map_err(|e| e.to_string())
                };
                let _ = internal.send(Internal::TickerHeadlines { generation, result });
            }
        });
    }

    /// One fetch for Settings › Sports & ticker (counts, newest headlines, Your topics).
    pub(super) fn ticker_preview(&self) {
        let cfg = self.config.events.clone();
        let ticker = self.config.ticker.clone();
        let internal = self.internal.clone();
        tokio::spawn(async move {
            let pw = tokio::task::spawn_blocking(|| secrets::get(SecretKey::EventsSqlPassword))
                .await
                .ok()
                .and_then(|r| r.ok())
                .flatten()
                .unwrap_or_default();
            let result = tvdash_events::ticker::fetch_preview(&cfg, &pw, ticker.max_age(), &ticker.topics_profile)
                .await
                .map_err(|e| e.to_string());
            let _ = internal.send(Internal::TickerPreview(result));
        });
    }

    /// A ticker fetch finished: log a new error once, report health, publish the new loop.
    pub(super) fn ticker_fetched(&mut self, health: Result<String, String>) {
        match &health {
            Err(e) if self.ticker.logged_error.as_deref() != Some(e.as_str()) => {
                warn!(error = %e, "ticker fetch failed; keeping the last loop");
                self.ticker.logged_error = Some(e.clone());
            }
            Ok(_) if self.ticker.logged_error.take().is_some() => info!("ticker fetch working again"),
            _ => {}
        }
        self.health(Service::Events, health);
        self.publish_ticker();
    }

    pub(super) fn publish_ticker(&mut self) {
        let feed = self.ticker.feed(&self.config.ticker);
        // Subtitles clear the floating bar while it shows over Plex. Strip needs no raise: the
        // subtitles are part of the shrunk picture, above the band.
        let margin = if feed.visible() && feed.over == "plex" && !feed.strip {
            crate::ticker::SUB_MARGIN_RAISED
        } else {
            crate::ticker::SUB_MARGIN
        };
        if let Some(p) = self.playback.as_mut()
            && p.sub_margin != margin
        {
            match p.player.set_sub_margin_y(margin) {
                Ok(()) => p.sub_margin = margin,
                Err(e) => warn!(error = %e, "couldn't move subtitles for the ticker"),
            }
        }
        if let Some(tx) = &self.ticker_tx {
            tx.send_if_modified(|cur| {
                if *cur == feed {
                    false
                } else {
                    *cur = feed;
                    true
                }
            });
        }
    }
}
