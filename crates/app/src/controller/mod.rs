//! Background controller: owns media sources, sign-in flows, the mpv session
//! and the streaming browser. Receives `Command`s from the UI and emits
//! `AppEvent`s back. Only one thing is on the TV at a time: starting mpv closes
//! the browser and vice versa.

mod accounts;
mod commands;
mod images;
mod library;
mod playback;
mod player;
mod server;
mod sites;
mod sleep;
mod sports;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod saver_art_tests;
#[cfg(test)]
mod e2e;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use tokio::task::JoinHandle;
use tokio::time::{interval, MissedTickBehavior};
use tracing::{error, info, warn};
use tvdash_core::config::Layout;
use tvdash_core::events::{PlayerStatus, Service};
use tvdash_core::models::{AccountStatus, Geometry, MediaItem, PlayState, ServerLibrary, SourceKind};
use tvdash_core::state::AppState;
use tvdash_core::{AppEvent, Command, Config};
use tvdash_media::jellyfin::{Auth, JellyfinClient};
use tvdash_media::MediaSource;
use tvdash_media::plex::{DiscoveredServer, PlexClient};
use tvdash_player::browser::Browser;
use tvdash_player::libmpv::VideoSlot;
use tvdash_player::mpv::{Mpv, MpvEvent};

use crate::watch::Watch;

use accounts::*;
pub(crate) use images::*;
use playback::*;
use player::*;

const REFRESH_EVERY: Duration = Duration::from_secs(120);

const PROGRESS_EVERY: Duration = Duration::from_secs(10);

const POSTER_HEIGHT: u32 = 480;

const SAVER_POSTER_HEIGHT: u32 = 450; // 300×450 (spec §3.1)

const QUICK_CONNECT_POLL: Duration = Duration::from_secs(2);

const QUICK_CONNECT_TIMEOUT: Duration = Duration::from_secs(10 * 60);

const SESSIONS_EVERY: Duration = Duration::from_secs(10);

const PLEX_PIN_POLL: Duration = Duration::from_secs(2);

const RECENTLY_ADDED: u32 = 20;

/// Messages from tasks the controller spawned.
pub enum Internal {
    JellyfinSignedIn(Auth),
    PlexSignedIn {
        account_token: String,
        server: DiscoveredServer,
    },
    Refresh,
    /// TMDB provider IDs matched by name for sites that had none: (site name, IDs).
    FillProviders(Vec<(String, Vec<u32>)>),
    SaveBrowseRotation {
        key: String,
        rotation: tvdash_core::state::BrowseRotation,
    },
    SaveStartWatching(tvdash_core::state::StartWatchingCache),
    Markers {
        item_id: String,
        markers: Vec<tvdash_media::plex::Marker>,
    },
    NextAtCredits {
        item_id: String,
        next_ep: MediaItem,
    },
    ShowExtras {
        show_key: String,
        extras: Vec<tvdash_core::events::ExtraItem>,
    },
    MovieExtras {
        movie_key: String,
        extras: Vec<tvdash_core::events::ExtraItem>,
    },
    MovieCollection {
        movie_key: String,
        link: Option<tvdash_core::events::CollectionLink>,
    },
    TickerScores {
        generation: u64,
        result: Result<Vec<tvdash_events::ticker::ScoreRow>, String>,
    },
    TickerHeadlines {
        generation: u64,
        result: Result<tvdash_events::ticker::Sections, String>,
    },
    TickerPreview(Result<tvdash_events::ticker::Preview, String>),
}

struct Playback {
    status: PlayerStatus,
    player: Player,
    /// Sequential progress reports for this item (keeps start → progress → stop ordered).
    reporter: UnboundedSender<(u64, PlayState)>,
    last_emitted_sec: Option<u64>,
    /// The "can't decode" hint was already shown for this item (frame errors repeat).
    decode_hint_shown: bool,
    /// True when playback reached natural end-of-file (rather than user stop).
    ended_eof: bool,
    /// Intro/credits markers for this item (Plex), loaded after playback starts.
    markers: Vec<tvdash_media::plex::Marker>,
    credits_prompted: bool,
    credits_dismissed: bool,
    playing_extra: bool,
    /// mpv `sub-margin-y` as last set (22 = mpv's default; raised while the ticker shows).
    sub_margin: i64,
}

pub struct Controller {
    config: Config,
    config_path: PathBuf,
    windowed: bool,
    events: UnboundedSender<AppEvent>,
    internal: UnboundedSender<Internal>,
    jellyfin: Option<Arc<JellyfinClient>>,
    plex: Option<Arc<PlexClient>>,
    tautulli: Option<tvdash_media::tautulli::TautulliClient>,
    tautulli_cache: Option<Arc<tvdash_discover::cache::Cache>>,
    sign_in: HashMap<SourceKind, JoinHandle<()>>,
    playback: Option<Playback>,
    pending_next_ep: Option<MediaItem>,
    show_extras: Vec<tvdash_core::events::ExtraItem>,
    movie_extras: Vec<tvdash_core::events::ExtraItem>,
    open_movie: Option<String>,
    browser: Option<Browser>,
    inhibit: Option<crate::portal::IdleInhibit>,
    tv_geometry: Option<Geometry>,
    tv_output: Option<String>,
    state: AppState,
    state_path: Option<PathBuf>,
    posters_requested: Arc<Mutex<HashSet<(SourceKind, String)>>>,
    backdrops_requested: Arc<Mutex<HashSet<(SourceKind, String)>>>,
    sports_logos_requested: Arc<Mutex<HashSet<String>>>,
    saver_generation: Arc<AtomicU64>,
    server_sections: Arc<Mutex<Vec<ServerLibrary>>>,
    /// Where to watch (TMDB) and service logos.
    pub(crate) watch: Watch,
    /// Tells the widget pollers about display setting changes (units).
    general_tx: Option<tokio::sync::watch::Sender<tvdash_core::config::GeneralConfig>>,
    /// Wakes the poller that asks for the Leaf's charge.
    leaf_now: Arc<tokio::sync::Notify>,
    /// Where in-window video goes (None: libmpv isn't available).
    video: Option<Arc<VideoSlot>>,
    /// The layout on screen now (in-window video is for TV only).
    layout: Layout,
    /// In-window drawing failed this run: use mpv's window from now on.
    video_failed: bool,
    paused_for_weather: bool,
    sleep: crate::sleep::Sleep,
    sleep_tx: Option<tokio::sync::watch::Sender<crate::home_cmd::SleepHttpState>>,
    quick_tx: Option<tokio::sync::watch::Sender<crate::home_cmd::QuickHttpState>>,
    ticker: crate::ticker::Ticker,
    ticker_tx: Option<tokio::sync::watch::Sender<crate::ticker::TickerFeed>>,
    preview_tx: Option<tokio::sync::watch::Sender<crate::ticker::TickerPreview>>,
    sleep_episode_finished: bool,
    sleep_finished_key: Option<String>,
    sleep_held: bool,
    sleep_last_key: String,
}

enum Step {
    Command(Command),
    Mpv(Option<MpvEvent>),
    BrowserExited,
    Internal(Internal),
    Refresh,
    Sessions,
    Progress,
    SleepTick,
    Shutdown,
}

impl Controller {
    pub fn new(
        config: Config,
        config_path: PathBuf,
        windowed: bool,
        events: UnboundedSender<AppEvent>,
    ) -> (Self, UnboundedReceiver<Internal>) {
        let (internal, internal_rx) = unbounded_channel();
        let state_path = tvdash_core::state::default_path();
        let cache_path = state_path.as_ref().map(|p| p.with_file_name("cache.db"));
        let tautulli_cache = cache_path
            .as_deref()
            .and_then(|p| tvdash_discover::cache::Cache::open(p).ok())
            .map(Arc::new);
        let mut c = Self {
            config,
            config_path,
            windowed,
            events: events.clone(),
            internal,
            jellyfin: None,
            plex: None,
            tautulli: None,
            tautulli_cache,
            sign_in: HashMap::new(),
            playback: None,
            pending_next_ep: None,
            show_extras: Vec::new(),
            movie_extras: Vec::new(),
            open_movie: None,
            browser: None,
            inhibit: None,
            tv_geometry: None,
            tv_output: None,
            state: AppState::default(),
            state_path,
            posters_requested: Arc::default(),
            backdrops_requested: Arc::default(),
            sports_logos_requested: Arc::default(),
            saver_generation: Arc::new(AtomicU64::new(0)),
            server_sections: Arc::default(),
            general_tx: None,
            leaf_now: Arc::default(),
            video: None,
            layout: Layout::Dual,
            video_failed: false,
            paused_for_weather: false,
            watch: Watch::new(events.clone(), cache_path),
            sleep: crate::sleep::Sleep::default(),
            sleep_tx: None,
            quick_tx: None,
            ticker: crate::ticker::Ticker::default(),
            ticker_tx: None,
            preview_tx: None,
            sleep_episode_finished: false,
            sleep_finished_key: None,
            sleep_held: false,
            sleep_last_key: String::new(),
        };
        c.watch.set_internal(c.internal.clone());
        (c, internal_rx)
    }

    pub fn set_sleep_tx(&mut self, tx: tokio::sync::watch::Sender<crate::home_cmd::SleepHttpState>) {
        self.sleep_tx = Some(tx);
        self.emit_sleep();
    }

    pub fn set_ticker_tx(
        &mut self,
        tx: tokio::sync::watch::Sender<crate::ticker::TickerFeed>,
        preview_tx: tokio::sync::watch::Sender<crate::ticker::TickerPreview>,
    ) {
        self.ticker_tx = Some(tx);
        self.preview_tx = Some(preview_tx);
        self.publish_ticker();
    }

    pub fn set_quick_tx(&mut self, tx: tokio::sync::watch::Sender<crate::home_cmd::QuickHttpState>) {
        self.quick_tx = Some(tx);
        self.publish_quick();
        self.emit(AppEvent::QuickSwitch(self.config.tv.quick_switch.clone()));
    }

    fn publish_quick(&self) {
        let Some(tx) = &self.quick_tx else { return };
        let all: Vec<String> = self
            .config
            .streaming
            .iter()
            .map(|s| crate::brand::service_id(&s.name))
            .collect();
        let recent: Vec<String> = self.config.tv.recent.iter().map(|r| r.id.clone()).collect();
        let set = crate::apps::quick_switch_set(&self.config.tv.quick_switch, &recent, &all);
        let tiles = set
            .iter()
            .filter_map(|id| {
                let site = self
                    .config
                    .streaming
                    .iter()
                    .find(|s| crate::brand::service_id(&s.name) == *id)?;
                let (fill, ink) = crate::brand::colors(id);
                Some(crate::home_cmd::QuickHttpTile {
                    id: id.clone(),
                    name: site.name.clone(),
                    fill: crate::brand::hex(fill),
                    ink: crate::brand::hex(ink),
                    logo_svg: crate::brand::logo_svg(id).map(str::to_owned),
                })
            })
            .collect();
        let current = self.browser.as_ref().map(|b| crate::brand::service_id(&b.site));
        tx.send_replace(crate::home_cmd::QuickHttpState {
            key: self.config.tv.quick_switch_key.clone(),
            current,
            tiles,
        });
    }

    /// Play inside the tvdash window (through `slot`) whenever the layout is TV only.
    pub fn set_video(&mut self, slot: Arc<VideoSlot>) {
        self.video = Some(slot);
    }

    /// The layout the window starts in (`--layout` can differ from the config).
    pub fn set_layout(&mut self, layout: Layout) {
        self.layout = layout;
    }

    pub fn set_general_tx(&mut self, tx: tokio::sync::watch::Sender<tvdash_core::config::GeneralConfig>) {
        self.general_tx = Some(tx);
    }

    pub fn set_leaf_now(&mut self, leaf_now: Arc<tokio::sync::Notify>) {
        self.leaf_now = leaf_now;
    }

    fn emit(&self, event: AppEvent) {
        let _ = self.events.send(event);
    }

    fn health(&self, service: Service, result: Result<String, String>) {
        self.emit(AppEvent::Health { service, result });
    }

    fn toast(&self, msg: impl Into<String>) {
        self.emit(AppEvent::Toast(msg.into()));
    }

    pub async fn run(mut self, mut commands: UnboundedReceiver<Command>, mut internal: UnboundedReceiver<Internal>) {
        self.init().await;

        let mut refresh = interval(REFRESH_EVERY);
        refresh.set_missed_tick_behavior(MissedTickBehavior::Skip);
        refresh.tick().await; // first tick is immediate; init already refreshed
        let mut progress = interval(PROGRESS_EVERY);
        progress.set_missed_tick_behavior(MissedTickBehavior::Skip);
        let mut sessions = interval(SESSIONS_EVERY);
        sessions.set_missed_tick_behavior(MissedTickBehavior::Skip);
        sessions.tick().await; // init already polled once

        let mut sleep_tick = interval(Duration::from_secs(1));
        sleep_tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        sleep_tick.tick().await;

        loop {
            let step = {
                let (playback, browser) = (self.playback.as_mut(), self.browser.as_mut());
                let mpv_next = async move {
                    match playback {
                        Some(p) => p.player.next_event().await,
                        None => std::future::pending().await,
                    }
                };
                let browser_exit = async move {
                    match browser {
                        Some(b) => b.wait().await,
                        None => std::future::pending().await,
                    }
                };
                tokio::select! {
                    c = commands.recv() => c.map_or(Step::Shutdown, Step::Command),
                    e = mpv_next => Step::Mpv(e),
                    _ = browser_exit => Step::BrowserExited,
                    Some(m) = internal.recv() => Step::Internal(m),
                    _ = refresh.tick() => Step::Refresh,
                    _ = progress.tick() => Step::Progress,
                    _ = sessions.tick() => Step::Sessions,
                    _ = sleep_tick.tick() => Step::SleepTick,
                }
            };
            match step {
                Step::Command(c) => self.on_command(c).await,
                Step::Mpv(e) => self.on_mpv(e).await,
                Step::BrowserExited => self.on_browser_exited().await,
                Step::Internal(Internal::JellyfinSignedIn(auth)) => {
                    self.on_jellyfin_signed_in(auth).await;
                    self.watch.refresh_library(self.sources(), true);
                }
                Step::Internal(Internal::PlexSignedIn { account_token, server }) => {
                    self.on_plex_signed_in(account_token, server).await;
                    self.update_config(|c| c.setup.skipped.retain(|s| s != "plex"));
                    self.watch.refresh_library(self.sources(), true);
                }
                Step::Internal(Internal::FillProviders(fills)) => self.fill_providers(fills),
                Step::Internal(Internal::SaveBrowseRotation { key, rotation }) => {
                    self.state.browse_rotations.insert(key, rotation);
                    self.save_state();
                }
                Step::Internal(Internal::SaveStartWatching(cache)) => {
                    self.state.start_watching = Some(cache);
                    self.save_state();
                }
                Step::Internal(Internal::Markers { item_id, markers }) => {
                    if let Some(p) = self.playback.as_mut()
                        && p.status.item.id == item_id
                    {
                        p.markers = markers;
                    }
                }
                Step::Internal(Internal::NextAtCredits { item_id, next_ep }) => {
                    if let Some(p) = self.playback.as_ref()
                        && p.status.item.id == item_id
                        && !p.credits_dismissed
                    {
                        self.pending_next_ep = Some(next_ep.clone());
                        self.emit(AppEvent::NextEpisodeAtCredits(next_ep));
                    }
                }
                Step::Internal(Internal::ShowExtras { show_key, extras }) => {
                    self.show_extras = extras.clone();
                    self.emit(AppEvent::ShowExtras { show_key, extras });
                }
                Step::Internal(Internal::MovieExtras { movie_key, extras }) => {
                    if self.open_movie.as_deref() == Some(movie_key.as_str()) {
                        self.movie_extras = extras.clone();
                        self.emit(AppEvent::MovieExtras { movie_key, extras });
                    }
                }
                Step::Internal(Internal::MovieCollection { movie_key, link }) => {
                    if self.open_movie.as_deref() == Some(movie_key.as_str()) {
                        self.emit(AppEvent::MovieCollection { movie_key, link });
                    }
                }
                Step::Internal(Internal::TickerScores { generation, result }) => {
                    let health = result.as_ref().map(|rows| format!("ticker: {} games", rows.len())).map_err(Clone::clone);
                    let lead = self.config.ticker.lead_leagues.clone();
                    // Team logos for the bar over Plex, into the same cache as the scoreboard's.
                    if let Ok(rows) = &result {
                        let urls = rows
                            .iter()
                            .flat_map(|r| [r.away_logo_url.clone(), r.home_logo_url.clone()])
                            .flatten()
                            .collect();
                        Self::spawn_sports_logos(urls, self.sports_logos_requested.clone(), self.events.clone());
                    }
                    if self.ticker.on_scores(generation, result, &lead, std::time::Instant::now()) {
                        self.ticker_fetched(health);
                    }
                }
                Step::Internal(Internal::TickerPreview(result)) => {
                    // Team logos for Settings' live preview, into the bar's cache.
                    if let Ok(p) = &result {
                        let urls = p
                            .scores
                            .iter()
                            .filter(|r| r.is_live_like())
                            .flat_map(|r| [r.away_logo_url.clone(), r.home_logo_url.clone()])
                            .flatten()
                            .collect();
                        Self::spawn_sports_logos(urls, self.sports_logos_requested.clone(), self.events.clone());
                    }
                    let preview = match result {
                        Ok(p) => crate::ticker::TickerPreview::from_fetch(
                            p,
                            chrono::Utc::now().naive_utc(),
                            &self.config.ticker.lead_leagues,
                        ),
                        Err(e) => {
                            warn!(error = %e, "ticker settings fetch failed");
                            crate::ticker::TickerPreview { error: Some(e), ..Default::default() }
                        }
                    };
                    if let Some(tx) = &self.preview_tx {
                        tx.send_replace(preview);
                    }
                }
                Step::Internal(Internal::TickerHeadlines { generation, result }) => {
                    let health = result
                        .as_ref()
                        .map(|s| format!("ticker: {} headlines", s.iter().map(|(_, l)| l.len()).sum::<usize>()))
                        .map_err(Clone::clone);
                    if self.ticker.on_headlines(generation, result, chrono::Utc::now().naive_utc()) {
                        self.ticker_fetched(health);
                    }
                }
                Step::Internal(Internal::Refresh) | Step::Refresh => {
                    self.refresh();
                    self.watch.refresh_library(self.sources(), false);
                }
                Step::Sessions => self.poll_sessions(),
                Step::Progress => self.report_tick(),
                Step::SleepTick => {
                    self.on_sleep_tick().await;
                    self.ticker_poll();
                }
                Step::Shutdown => break,
            }
        }
        self.clear_tv().await;
    }

    async fn init(&mut self) {
        if let Some(path) = &self.state_path {
            self.state = AppState::load(path);
        }
        if self.config.jellyfin.enabled {
            self.init_jellyfin().await;
        }
        if self.config.plex.enabled {
            self.init_plex().await;
        }
        self.emit(AppEvent::Streaming(self.state.streaming_opened.clone()));
        self.emit_sites();
        self.watch.init(&self.config.streaming).await;
        self.init_tautulli().await;
        self.init_events().await;
        self.watch.refresh_library(self.sources(), true);
        if !self.config.jellyfin.server_url.is_empty() {
            self.emit(AppEvent::Server(SourceKind::Jellyfin, Some(self.config.jellyfin.server_url.clone())));
        }
        if self.plex.is_some() {
            self.emit(AppEvent::Server(SourceKind::Plex, Some(self.config.plex.server_url.clone())));
        }
        // First run: nothing connected and setup never finished.
        if !self.state.setup_complete && self.jellyfin.is_none() && self.plex.is_none() {
            self.emit(AppEvent::ShowSetup);
        }
        self.reconnect_runtime_state().await;
        self.refresh();
    }

    fn save_runtime_state(&self) {
        let path = crate::instance::runtime_state_path();
        let mut rt = crate::instance::RuntimeState::default();
        if let Some(p) = &self.playback
            && !p.player.in_window()
        {
            rt.mpv_socket = Some(tvdash_player::mpv::socket_path().to_string_lossy().into_owned());
            if p.status.item.source == SourceKind::Plex {
                rt.plex_rating_key = Some(p.status.item.id.clone());
            }
            rt.source = Some(p.status.item.source);
            rt.item_id = Some(p.status.item.id.clone());
            rt.item_title = Some(p.status.item.title.clone());
        }
        if let Some(b) = &self.browser {
            rt.browser_pid = b.pid();
            rt.browser_site = Some(b.site.clone());
        }
        rt.sleep = self.sleep.clone();
        if rt.mpv_socket.is_none() && rt.browser_pid.is_none() && !rt.sleep.is_active() {
            crate::instance::RuntimeState::clear(&path);
        } else {
            rt.save(&path);
        }
    }

    async fn reconnect_runtime_state(&mut self) {
        let path = crate::instance::runtime_state_path();
        let Some(rt) = crate::instance::RuntimeState::load(&path) else {
            return;
        };

        if let Some(sock) = &rt.mpv_socket {
            match Mpv::reconnect(std::path::Path::new(sock)).await {
                Ok(mpv) => {
                    let source_kind = rt.source.unwrap_or(SourceKind::Plex);
                    let item_id = rt.item_id.clone().or_else(|| rt.plex_rating_key.clone()).unwrap_or_default();
                    let fetched = if source_kind == SourceKind::Plex
                        && let Some(plex) = &self.plex
                        && !item_id.is_empty()
                    {
                        plex.item(&item_id).await.ok().flatten()
                    } else {
                        None
                    };
                    let item = fetched.unwrap_or_else(|| MediaItem {
                        source: source_kind,
                        id: item_id,
                        kind: tvdash_core::models::MediaKind::Movie,
                        title: rt.item_title.clone().unwrap_or_else(|| "Playing on TV".into()),
                        subtitle: None,
                        episode_label: None,
                        duration_ms: None,
                        resume_ms: None,
                        poster: None,
                        summary: None,
                        extra: Default::default(),
                    });
                    let (reporter, _) = match self.source_for(item.source) {
                        Some(src) => (spawn_reporter(src, item.clone()), true),
                        None => (unbounded_channel().0, false),
                    };
                    let status = PlayerStatus {
                        duration_ms: item.duration_ms,
                        item,
                        state: PlayState::Playing,
                        position_ms: 0,
                    };
                    self.emit(AppEvent::Player(Some(status.clone())));
                    self.playback = Some(Playback {
                        status,
                        player: Player::Window(mpv),
                        reporter,
                        last_emitted_sec: None,
                        decode_hint_shown: false,
                        ended_eof: false,
                        markers: Vec::new(),
                        credits_prompted: false,
                        credits_dismissed: false,
                        playing_extra: false,
                        sub_margin: crate::ticker::SUB_MARGIN,
                    });
                    info!(socket = %sock, "reconnected to running mpv");
                }
                Err(e) => {
                    warn!(socket = %sock, error = %e, "couldn't reconnect to mpv socket");
                }
            }
        }

        if let Some(pid) = rt.browser_pid {
            let site = rt.browser_site.clone().unwrap_or_else(|| "Streaming".into());
            if let Some(b) = Browser::reconnect(pid, site.clone()) {
                self.browser = Some(b);
                self.emit(AppEvent::Browser(Some(site)));
                info!(pid, "reattached to running browser");
            }
        }

        if rt.sleep.is_active() {
            self.sleep = rt.sleep;
            self.emit_sleep();
        }

        self.save_runtime_state();
        self.ticker_sync();
    }

    fn save_state(&self) {
        if let Some(path) = &self.state_path
            && let Err(e) = self.state.save(path)
        {
            warn!(error = %e, "couldn't save app state");
        }
    }

    fn update_config(&mut self, change: impl FnOnce(&mut Config)) {
        match Config::update_at(&self.config_path, change) {
            Ok(c) => self.config = c,
            Err(e) => {
                error!(error = %e, "couldn't save config");
                self.toast(format!("Couldn't save the config: {e}"));
            }
        }
    }

    // ── Library rows ────────────────────────────────────────────────

    fn sources(&self) -> Vec<Arc<dyn MediaSource>> {
        let mut v: Vec<Arc<dyn MediaSource>> = Vec::new();
        if let Some(j) = &self.jellyfin {
            v.push(j.clone());
        }
        if let Some(p) = &self.plex {
            v.push(p.clone());
        }
        v
    }

    fn source_for(&self, kind: SourceKind) -> Option<Arc<dyn MediaSource>> {
        self.sources().into_iter().find(|s| s.kind() == kind)
    }

    fn refresh(&self) {
        self.poll_sessions();
        if self.config.sports.show_tab {
            self.load_scoreboard(String::new(), "all".into(), false);
        }
        for source in self.sources() {
            let events = self.events.clone();
            let requested = self.posters_requested.clone();
            let backdrops_req = self.backdrops_requested.clone();
            tokio::spawn(async move {
                let kind = source.kind();
                match source.continue_watching().await {
                    Ok(items) => {
                        let note = format!("{} in Continue Watching", items.len());
                        let _ = events.send(AppEvent::Health { service: kind.into(), result: Ok(note) });
                        let _ = events.send(AppEvent::Account(kind, AccountStatus::Connected));
                        let _ = events.send(AppEvent::ContinueWatching(kind, items.clone()));
                        if let Some(hero) = items.first().cloned() {
                            fetch_backdrops(source.clone(), vec![hero], backdrops_req.clone(), events.clone());
                        }
                        fetch_posters(source.clone(), items, requested.clone(), events.clone());
                    }
                    Err(e) => {
                        warn!(source = kind.label(), error = %e, "continue watching failed");
                        let _ = events.send(AppEvent::Health { service: kind.into(), result: Err(e.to_string()) });
                        let _ = events.send(AppEvent::Account(kind, account_status(&e)));
                        return;
                    }
                }
                match source.recently_added(RECENTLY_ADDED).await {
                    Ok(items) => {
                        let _ = events.send(AppEvent::RecentlyAdded(kind, items.clone()));
                        fetch_posters(source.clone(), items, requested.clone(), events.clone());
                    }
                    Err(e) => warn!(source = kind.label(), error = %e, "recently added failed"),
                }
                // The bridge excludes the current hero, which can change during the request.
                match source.recently_played(5).await {
                    Ok(items) => {
                        let _ = events.send(AppEvent::RecentlyPlayed(kind, items.clone()));
                        fetch_posters(source, items, requested, events);
                    }
                    Err(e) => {
                        warn!(source = kind.label(), error = %e, "recently played failed");
                        let _ = events.send(AppEvent::RecentlyPlayed(kind, Vec::new()));
                    }
                }
            });
        }
    }
}

/// End the Slint event loop from the controller (main then shuts the runtime down).
fn quit_ui() {
    let _ = slint::invoke_from_event_loop(|| {
        let _ = slint::quit_event_loop();
    });
}
