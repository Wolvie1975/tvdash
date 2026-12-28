//! What each command from the window does.

use std::sync::Arc;
use std::time::Duration;

use tracing::{debug, info, warn};
use tvdash_core::models::{PlayState, SignInState, SourceKind};
use tvdash_core::{AppEvent, Command};
use tvdash_media::MediaSource;

use super::{
    fetch_backdrops, fetch_posters, jellyfin_quick_connect, photo_items, plex_pin_sign_in, quit_ui, Controller,
    Internal,
};

impl Controller {
    pub(super) async fn on_command(&mut self, cmd: Command) {
        match cmd {
            Command::Play(item) => self.play(item).await,
            Command::Pause | Command::Resume => {
                let pause = matches!(cmd, Command::Pause);
                if let Some(p) = self.playback.as_mut()
                    && let Err(e) = p.player.set_pause(pause).await
                {
                    warn!(error = %e, "mpv pause failed");
                }
            }
            Command::Seek(secs) => {
                if let Some(p) = self.playback.as_mut()
                    && let Err(e) = p.player.seek(secs).await
                {
                    warn!(error = %e, "mpv seek failed");
                }
            }
            Command::SeekTo(secs) => {
                if let Some(p) = self.playback.as_mut()
                    && let Err(e) = p.player.seek_to(secs).await
                {
                    warn!(error = %e, "mpv seek_to failed");
                }
            }
            Command::CycleAudio => {
                if let Some(p) = self.playback.as_mut()
                    && let Err(e) = p.player.cycle_audio().await
                {
                    warn!(error = %e, "mpv cycle audio failed");
                }
            }
            Command::CycleSub => {
                if let Some(p) = self.playback.as_mut()
                    && let Err(e) = p.player.cycle_sub().await
                {
                    warn!(error = %e, "mpv cycle sub failed");
                }
            }
            Command::SetAudioTrack(id) => {
                if let Some(p) = self.playback.as_mut()
                    && let Err(e) = p.player.set_audio(id).await
                {
                    warn!(error = %e, "mpv set audio failed");
                }
            }
            Command::SetSubTrack(id) => {
                if let Some(p) = self.playback.as_mut()
                    && let Err(e) = p.player.set_sub(id).await
                {
                    warn!(error = %e, "mpv set sub failed");
                }
            }
            Command::VolumeDelta(delta) => {
                if let Some(p) = self.playback.as_mut()
                    && let Err(e) = p.player.add_volume(delta).await
                {
                    warn!(error = %e, "mpv volume failed");
                }
            }
            Command::PreviousEpisode | Command::NextEpisode => {
                let next = matches!(cmd, Command::NextEpisode);
                if let Some(item) = self.playback.as_ref().map(|p| p.status.item.clone())
                    && item.kind == tvdash_core::models::MediaKind::Episode
                    && item.source == SourceKind::Plex
                    && let Some(plex) = &self.plex
                {
                    match plex.adjacent_episode(&item.id, next).await {
                        Ok(Some(mut ep)) => {
                            ep.resume_ms = None;
                            self.play(ep).await;
                        }
                        Ok(None) => self.emit(AppEvent::Toast(if next { "No next episode." } else { "No previous episode." }.into())),
                        Err(e) => warn!(error = %e, "adjacent episode lookup failed"),
                    }
                }
            }
            Command::Stop => self.clear_tv().await,
            Command::Home => {
                // Video inside the window keeps playing behind Home; mpv's own window would cover it.
                if !self.playback.as_ref().is_some_and(|p| p.player.in_window()) {
                    self.stop_playback().await;
                }
                if let Some(site) = self.browser.as_ref().map(|b| b.site.clone()) {
                    self.close_browser().await;
                    self.toast(format!("Closed {site} · back on Home"));
                }
            }
            Command::Overlay => self.show_overlay(Some(5000)).await,
            Command::VideoFailed(reason) => self.video_failed(reason).await,
            Command::SignIn(SourceKind::Jellyfin) => {
                let cfg = self.config.jellyfin.clone();
                self.spawn_sign_in(
                    SourceKind::Jellyfin,
                    |show_code| async move {
                        jellyfin_quick_connect(&cfg.server_url, &cfg.device_id, show_code)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Internal::JellyfinSignedIn,
                );
            }
            Command::SignIn(SourceKind::Plex) => {
                let cfg = self.config.plex.clone();
                self.spawn_sign_in(
                    SourceKind::Plex,
                    |show_code| async move {
                        plex_pin_sign_in(&cfg.account_url, &cfg.client_id, show_code).await.map_err(|e| e.to_string())
                    },
                    |(account_token, server)| Internal::PlexSignedIn { account_token, server },
                );
            }
            Command::CancelSignIn(kind) => {
                if let Some(task) = self.sign_in.remove(&kind) {
                    task.abort();
                }
                self.emit(AppEvent::SignIn(kind, SignInState::Cancelled));
            }
            Command::Refresh => self.refresh(),
            Command::CheckLeaf => self.leaf_now.notify_one(),
            Command::CheckWeather => {
                if let Some(tx) = &self.general_tx {
                    // The same settings again: the pollers fetch at once.
                    tx.send_modify(|_| {});
                }
            }
            Command::OpenSite(i) => self.open_site(i).await,
            Command::ClearRecentServices => {
                self.update_config(|c| c.tv.recent.clear());
                self.emit(AppEvent::RecentServices(Vec::new()));
                self.publish_quick();
                self.toast("Recent services cleared");
            }
            Command::SaveSite { index, site } => self.save_site(index, site),
            Command::RemoveSite { index, clear_cookies } => self.remove_site(index, clear_cookies).await,
            Command::MoveSite { from, to } => {
                let n = self.config.streaming.len();
                if from < n && to < n && from != to {
                    self.update_config(|c| {
                        let site = c.streaming.remove(from);
                        c.streaming.insert(to, site);
                    });
                    self.emit_sites();
                }
            }
            Command::SetSiteHidden(index, hidden) => {
                if index < self.config.streaming.len() {
                    self.update_config(|c| c.streaming[index].hidden = hidden);
                    self.emit_sites();
                }
            }
            Command::OpenUrl { label, url } => {
                self.clear_tv().await;
                self.launch_browser(&label, &url).await;
            }
            Command::WhereToWatch(query) => self.watch.search(query, self.config.streaming.clone()),
            Command::OpenOnService { site, title } => {
                if let Some(s) = self.config.streaming.get(site).cloned() {
                    self.clear_tv().await;
                    if self.launch_browser(&s.name, &s.open_url(&title)).await
                        && self.state.mark_opened(&s.name, chrono::Utc::now())
                    {
                        self.streaming_changed();
                    }
                }
            }
            Command::SetTmdbToken(token) => {
                self.watch.set_token(token, &self.config.streaming).await;
                self.watch.refresh_library(self.sources(), true);
            }
            Command::FindProviders(name) => self.watch.find_providers(name),
            Command::CloseBrowser => self.close_browser().await,
            Command::TvGeometry(g) => {
                debug!(?g, "TV geometry");
                self.tv_geometry = Some(g);
            }
            Command::TvOutput(name) => {
                debug!(%name, "TV output");
                self.tv_output = (!name.is_empty()).then_some(name);
            }
            Command::Search(query) => self.search(query),
            Command::ServerScan { index } => self.server_scan(index).await,
            Command::ServerRefresh { refresh_libraries } => self.poll_server_summary(refresh_libraries),
            Command::ServerRefreshActivities => self.poll_server_activities(),
            Command::RefreshSessions => self.poll_sessions(),
            Command::PrefetchCollectionArt(key) => {
                if let Some(plex) = self.plex.clone() {
                    let requested = self.backdrops_requested.clone();
                    let events = self.events.clone();
                    tokio::spawn(async move {
                        // The collection list only includes posters. Full metadata carries wide art.
                        if let Ok(Some(item)) = plex.item(&key).await
                            && item.extra.art.as_ref().is_some_and(|art| !art.is_empty())
                        {
                            fetch_backdrops(plex, vec![item], requested, events);
                        }
                    });
                }
            }
            Command::PrefetchBackdrop(item) => {
                if let Some(source) = self.source_for(item.source) {
                    fetch_backdrops(source, vec![item], self.backdrops_requested.clone(), self.events.clone());
                }
            }
            Command::ServerCancelActivity(uuid) => self.server_cancel_activity(&uuid).await,
            Command::ServerTerminate { session_id, reason } => self.server_terminate(&session_id, &reason).await,
            Command::RefreshMetadata(item) => self.refresh_metadata(item).await,
            Command::FetchArtwork { item, backdrop } => self.fetch_artwork(item, backdrop),
            Command::SetArtwork { item, key, backdrop } => self.set_artwork(item, &key, backdrop).await,
            Command::SignOut(kind) => self.sign_out(kind).await,
            Command::JellyfinServer(url) => {
                let url = url.trim().trim_end_matches('/').to_owned();
                if !url.is_empty() && url != self.config.jellyfin.server_url {
                    info!(%url, "Jellyfin server address changed");
                    self.update_config(|c| c.jellyfin.server_url = url.clone());
                    self.emit(AppEvent::Server(SourceKind::Jellyfin, Some(url)));
                    if self.jellyfin.is_some() {
                        self.init_jellyfin().await;
                        self.refresh();
                    }
                }
            }
            Command::JellyfinPassword { username, password } => self.jellyfin_password(username, password),
            Command::ClearBrowserProfile => self.clear_browser_profile().await,
            Command::SetTheme(mode) => self.update_config(|c| c.general.theme = mode),
            Command::SetDashboardUi(ui) => self.update_config(|c| c.display.dashboard_ui = ui),
            Command::SetMetroAccent(accent) => self.update_config(|c| c.display.metro_accent = accent),
            Command::SetCinematicAccent(accent) => self.update_config(|c| c.display.cinematic_accent = accent),
            Command::SetBackdropMotion(motion) => self.update_config(|c| c.display.backdrop_motion = motion),
            Command::FindPlace(query) => {
                let events = self.events.clone();
                tokio::spawn(async move {
                    let http = reqwest::Client::builder()
                        .timeout(Duration::from_secs(15))
                        .user_agent(concat!("tvdash/", env!("CARGO_PKG_VERSION")))
                        .build()
                        .expect("HTTP client");
                    let base = std::env::var("TVDASH_GEOCODING_URL")
                        .unwrap_or_else(|_| tvdash_widgets::weather::GEOCODING_BASE.into());
                    let result =
                        tvdash_widgets::weather::geocode(&http, &base, &query).await.map_err(|e| e.to_string());
                    let _ = events.send(AppEvent::Places { query, result });
                });
            }
            Command::SetLocation(place) => {
                let tz = place.timezone.clone();
                self.update_config(|c| {
                    c.general.location = place.label.clone();
                    c.setup.skipped.retain(|s| s != "location");
                    c.general.latitude = place.latitude;
                    c.general.longitude = place.longitude;
                    if !tz.is_empty() {
                        c.general.timezone = tz.clone();
                    }
                });
                if let Some(tx) = &self.general_tx {
                    let _ = tx.send(self.config.general.clone());
                }
                info!(location = %place.label, "weather location set");
                self.emit(AppEvent::Location {
                    name: place.label.clone(),
                    timezone: self.config.general.timezone.clone(),
                });
                self.toast(format!("Weather location: {}", place.label));
            }
            Command::SetLayout(layout) => {
                self.layout = layout;
                // The window in-window video was drawing into is changing over.
                if self.playback.as_ref().is_some_and(|p| p.player.in_window()) {
                    self.stop_playback().await;
                }
            }
            Command::SetLayoutSetting(setting) => {
                self.update_config(|c| c.display.layout = setting);
                let name = match setting {
                    tvdash_core::LayoutSetting::Tv => "TV only",
                };
                self.toast(format!("Layout: {name}"));
            }
            Command::SetDisplay { units, clock, seconds } => {
                self.update_config(|c| {
                    c.general.units = units;
                    c.general.clock = clock;
                    c.general.seconds = seconds;
                });
                if let Some(tx) = &self.general_tx {
                    let _ = tx.send(self.config.general.clone());
                }
            }
            Command::SetupFinished => {
                self.state.setup_complete = true;
                self.save_state();
            }
            Command::SetSetup(setup) => self.update_config(|c| c.setup = setup),
            Command::SetTvOutput(name) => self.update_config(|c| c.display.tv_output = name),
            Command::SetTautulli { url, api_key } => {
                self.set_tautulli(url, api_key).await;
            }
            Command::ClearTautulli => {
                self.clear_tautulli().await;
            }
            Command::LoadSportsEvents { schedule, page } => {
                self.load_sports_events(schedule, page);
            }
            Command::SetEventsPassword(pw) => {
                self.set_events_password(pw).await;
            }
            Command::LoadScoreboard { day, show, final_only } => {
                self.load_scoreboard(day, show, final_only);
            }
            Command::LoadLibraryShelves { is_tv, sort, popular_days, limit } => {
                self.refresh();
                self.load_library_shelves(is_tv, sort, popular_days, limit);
            }
            Command::LoadShows(keys) => {
                if let Some(plex) = self.plex.clone() {
                    let events = self.events.clone();
                    tokio::spawn(async move {
                        match plex.items_by_keys(&keys).await {
                            Ok(shows) => {
                                let _ = events.send(AppEvent::Shows(shows));
                            }
                            Err(e) => warn!(error = %e, "show counts fetch failed"),
                        }
                    });
                }
            }
            Command::LoadIdleSuggestions => {
                self.load_idle_suggestions();
            }
            Command::SendEmail { subject, body } => {
                let cfg = self.config.email.clone();
                // Leaf alerts are the only sender so far, so `leaf_alerts` gates every email.
                if !cfg.is_configured() || !cfg.leaf_alerts {
                    return;
                }
                let events = self.events.clone();
                tokio::spawn(async move {
                    match tvdash_widgets::email::send(&cfg, &subject, &body).await {
                        Ok(()) => info!(%subject, "email sent"),
                        Err(e) => {
                            warn!(error = %e, %subject, "email failed");
                            let _ = events.send(AppEvent::Toast(format!("Couldn't send email · {e}")));
                        }
                    }
                });
            }
            Command::BrowseLetter { request_id, is_tv, letter, sort, genre } => {
                self.browse_letter(request_id, is_tv, letter, sort, genre);
            }
            Command::SetBrowseSort { is_tv, sort } => {
                self.update_config(|c| {
                    if is_tv {
                        c.general.browse_sort_tv = sort.clone();
                    } else {
                        c.general.browse_sort_movies = sort.clone();
                    }
                });
            }
            Command::OpenShow(rating_key) => {
                self.open_show(rating_key);
            }
            Command::LoadSeasonEpisodes(season_key) => {
                self.load_season_episodes(season_key);
            }
            Command::LoadShowPeople(show_key) => {
                if let Some(plex) = self.plex.clone() {
                    let events = self.events.clone();
                    let requested = self.posters_requested.clone();
                    tokio::spawn(async move {
                        // The details of any title, not only a movie's.
                        match plex.movie_detail(&show_key).await {
                            Ok(d) => {
                                let people: Vec<_> = d.crew.into_iter().chain(d.cast).collect();
                                fetch_posters(plex, photo_items(people.iter()), requested, events.clone());
                                let _ = events.send(AppEvent::ShowPeople { show_key, people });
                            }
                            Err(e) => warn!(key = %show_key, error = %e, "show cast fetch failed"),
                        }
                    });
                }
            }
            Command::OpenCollection(rating_key) => {
                self.open_collection(rating_key);
            }
            Command::PlayRatingKey { rating_key, resume } => {
                if let Some(plex) = &self.plex
                    && let Ok(Some(mut item)) = plex.item(&rating_key).await
                {
                    if !resume {
                        item.resume_ms = None;
                    }
                    self.play(item).await;
                }
            }
            Command::PlayFirstEpisode(show_key) => {
                if let Some(plex) = self.plex.clone() {
                    let first = async {
                        let seasons = plex.show_seasons(&show_key).await.ok()?;
                        let season = seasons.iter().find(|s| s.index > 0).or(seasons.first())?;
                        plex.season_episodes(&season.rating_key).await.ok()?.into_iter().next()
                    }
                    .await;
                    if let Some(ep) = first
                        && let Ok(Some(mut item)) = plex.item(&ep.rating_key).await
                    {
                        item.resume_ms = None;
                        self.play(item).await;
                    }
                }
            }
            Command::SleepSetMinutes(mins) => {
                let mins = mins.clamp(1, 480);
                let now = crate::sleep::now_unix();
                self.sleep.set_minutes(mins, now);
                if !self.config.sleep.remember_last {
                    self.sleep.last_minutes = None;
                }
                self.sleep_episode_finished = false;
                self.sleep_finished_key = None;
                self.save_runtime_state();
                self.emit_sleep();
                let use_24h = self.config.general.clock == tvdash_core::config::ClockFormat::H24;
                let ends = crate::sleep::format_ends_at(now + mins * 60, use_24h);
                let dur = crate::sleep::label(mins * 60);
                self.toast(format!("Sleep in {dur} · ends {ends}"));
            }
            Command::SleepSetEndOfItem => {
                if let Some(p) = &self.playback
                    && p.status.item.source == SourceKind::Plex
                {
                    let key = p.status.item.id.clone();
                    let is_movie = p.status.item.kind == tvdash_core::models::MediaKind::Movie;
                    self.sleep.set_end_of_item(&key);
                    self.sleep_episode_finished = false;
                    self.sleep_finished_key = None;
                    self.save_runtime_state();
                    self.emit_sleep();
                    self.toast(if is_movie { "Sleeping after this movie" } else { "Sleeping after this episode" });
                } else {
                    self.toast("End of episode is only available during Plex playback");
                }
            }
            Command::SleepOff => {
                self.sleep.off();
                self.sleep_episode_finished = false;
                self.sleep_finished_key = None;
                self.save_runtime_state();
                self.emit_sleep();
            }
            Command::SleepExtend => {
                let ext = self.config.sleep.extend_minutes();
                let now = crate::sleep::now_unix();
                self.sleep.set_minutes(ext, now);
                self.sleep_episode_finished = false;
                self.sleep_finished_key = None;
                self.save_runtime_state();
                self.emit_sleep();
                let use_24h = self.config.general.clock == tvdash_core::config::ClockFormat::H24;
                let ends = crate::sleep::format_ends_at(now + ext * 60, use_24h);
                self.toast(format!("Sleep extended · ends {ends}"));
            }
            Command::TickerSetHidden(hidden) => {
                let hidden = self.ticker.set_hidden(hidden);
                info!(hidden, "ticker hidden for this video");
                self.publish_ticker();
            }
            Command::TickerLoopDone => {
                self.ticker.loop_done();
                self.publish_ticker();
            }
            Command::TickerFlipStyle => {
                self.update_config(|c| c.ticker.flip_style());
                info!(style = %self.config.ticker.style, "ticker style");
                // The feed carries the style to the bar, the back pill and Settings' copy of
                // `[ticker]` (bridge::ticker::forward).
                self.publish_ticker();
            }
            Command::TickerStripUnsupported(site) => {
                if self.ticker.mark_strip_unsupported(&site) {
                    info!(site = %site, "Strip doesn't fit this site's player; showing Float there");
                    self.publish_ticker();
                }
            }
            Command::SetTicker(cfg) => {
                self.update_config(|c| c.ticker = cfg);
                // Fetch again now: the sections, the age or Live scores may have changed.
                self.ticker.refresh_all(std::time::Instant::now());
                self.ticker_sync();
                self.ticker_preview();
            }
            Command::TickerPreview => self.ticker_preview(),
            Command::SleepNow => {
                self.sleep_now().await;
            }
            Command::Quit => {
                info!("quit requested: closing everything on the TV");
                self.release_tv().await;
                quit_ui();
            }
            Command::SleepPlayNext => {
                let key = self.sleep_finished_key.take();
                self.sleep.off();
                self.sleep_episode_finished = false;
                self.save_runtime_state();
                self.emit_sleep();
                if let Some(id) = key
                    && let Some(plex) = &self.plex
                    && let Ok(Some(mut ep)) = plex.adjacent_episode(&id, true).await
                {
                    ep.resume_ms = None;
                    self.play(ep).await;
                }
            }
            Command::SetSleepWarnBefore(val) => {
                self.update_config(|c| c.sleep.warn_before = val);
                self.emit_sleep();
            }
            Command::FetchPosters(items) => {
                let (plex_items, jf_items): (Vec<_>, Vec<_>) =
                    items.into_iter().partition(|i| i.source == SourceKind::Plex);
                if !plex_items.is_empty()
                    && let Some(plex) = &self.plex
                {
                    fetch_posters(plex.clone(), plex_items, self.posters_requested.clone(), self.events.clone());
                }
                if !jf_items.is_empty()
                    && let Some(jf) = &self.jellyfin
                {
                    fetch_posters(jf.clone(), jf_items, self.posters_requested.clone(), self.events.clone());
                }
            }
            Command::ForgetImages { posters, backdrops, logos } => {
                if !posters.is_empty() {
                    let mut guard = self.posters_requested.lock().unwrap();
                    for k in posters {
                        guard.remove(&k);
                    }
                }
                if !backdrops.is_empty() {
                    let mut guard = self.backdrops_requested.lock().unwrap();
                    for k in backdrops {
                        guard.remove(&k);
                    }
                }
                if !logos.is_empty() {
                    let mut guard = self.sports_logos_requested.lock().unwrap();
                    for k in logos {
                        guard.remove(&k);
                    }
                }
            }
            Command::SetSportsTabVisible(on) => {
                self.update_config(|c| c.sports.show_tab = on);
            }
            Command::SetStartupIntro(on) => {
                self.update_config(|c| c.startup.intro = if on { "on".into() } else { "off".into() });
            }
            Command::SetClockFace(face) => {
                self.update_config(|c| c.screensaver.clock_face = face);
            }
            Command::OpenService(id) => {
                match self
                    .config
                    .streaming
                    .iter()
                    .position(|s| crate::brand::service_id(&s.name) == id)
                {
                    Some(i) => {
                        let name = self.config.streaming[i].name.clone();
                        self.emit(AppEvent::Toast(format!("Opening {name}…")));
                        self.open_site(i).await;
                    }
                    None => warn!(%id, "quick switch: no such app"),
                }
            }
            Command::SetQuickSwitch(ids) => {
                self.update_config(|c| c.tv.quick_switch = ids);
                self.publish_quick();
                self.emit(AppEvent::QuickSwitch(self.config.tv.quick_switch.clone()));
            }
            Command::PlayNextNow => {
                if let Some(next_ep) = self.pending_next_ep.take() {
                    self.stop_playback().await;
                    self.play(next_ep).await;
                }
            }
            Command::WatchCredits => {
                if let Some(p) = self.playback.as_mut() {
                    p.credits_dismissed = true;
                }
                self.pending_next_ep = None;
            }
            Command::WeatherTakeover(open) => {
                if open {
                    if let Some(p) = self.playback.as_mut()
                        && p.status.state == PlayState::Playing
                        && p.player.set_pause(true).await.is_ok()
                    {
                        self.paused_for_weather = true;
                    }
                } else if self.paused_for_weather {
                    self.paused_for_weather = false;
                    if let Some(p) = self.playback.as_mut()
                        && p.status.state == PlayState::Paused
                    {
                        let _ = p.player.set_pause(false).await;
                    }
                }
            }
            Command::PlayExtra(key) => {
                if let Some(ex) =
                    self.show_extras.iter().chain(self.movie_extras.iter()).find(|e| e.item.id == key).cloned()
                {
                    let mut item = ex.item;
                    item.resume_ms = None;
                    self.play_item(item, true).await;
                }
            }
            Command::OpenMovie(key) => {
                self.open_movie = Some(key.clone());
                self.movie_extras.clear();
                self.open_movie(key);
            }
            Command::SetMovieWatched { rating_key, watched } => {
                if let Some(plex) = self.plex.clone() {
                    let internal = self.internal.clone();
                    let events = self.events.clone();
                    let requested = self.posters_requested.clone();
                    let backdrops_req = self.backdrops_requested.clone();
                    tokio::spawn(async move {
                        if let Err(e) = plex.scrobble(&rating_key, watched).await {
                            warn!(key = %rating_key, error = %e, "scrobble failed");
                            return;
                        }
                        let _ = internal.send(Internal::Refresh);
                        if let Ok(detail) = plex.movie_detail(&rating_key).await {
                            let source: Arc<dyn MediaSource> = plex.clone();
                            fetch_backdrops(
                                source.clone(),
                                vec![detail.item.clone()],
                                backdrops_req,
                                events.clone(),
                            );
                            fetch_posters(source, vec![detail.item.clone()], requested, events.clone());
                            let _ = events.send(AppEvent::MovieDetail(Box::new(detail)));
                        }
                    });
                }
            }
            Command::LoadSaverPool { generation, size } => self.load_saver_pool(generation, size),
            Command::LoadSaverArt { generation, item } => self.load_saver_art(generation, item),
        }
    }
}
