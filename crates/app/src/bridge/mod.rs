//! Moves `AppEvent`s from background tasks onto the UI thread and keeps the
//! UI-side state (rows, posters, accounts, library) that models are built from.
//!
//! Both layouts read the same globals (the TV-only shell is a view inside the
//! main window), so this one module feeds both. By concern:
//!
//! - [`home`]: Continue Watching cards, the On the TV card, sessions, tiles, posters
//! - [`library`]: the Library page, its search and the detail panel
//! - [`accounts`]: Settings › Accounts and Streaming rows, the site editor, first-run setup
//! - [`status`]: weather, location, Settings › Diagnostics

mod accounts;
mod ambient;
pub mod browse;
pub mod collection_pages;
pub mod display;
pub mod full_art;
mod home;
mod home_rows;
pub mod info;
pub mod library;
pub mod library_pages;
pub(crate) mod library_rail;
pub mod movie;
mod rings;
mod sports;
pub mod sports_pages;
mod status;
pub mod ticker;
pub mod title_pages;
pub mod weather_alerts;
#[cfg(test)]
pub(crate) mod tests;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use slint::{ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, Timer, VecModel, Weak};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tvdash_core::config::{ClockFormat, StreamingSite, ThemeMode, Units};
use tvdash_core::events::{PlayerStatus, Service};
use tvdash_core::models::{
    AccountStatus, ArtworkChoice, MediaItem, RgbaImage, ServerSummary, SignInState, SourceKind, Weather,
};
use tvdash_core::{AppEvent, Command};

use crate::image_cache::{FixedImageCache, BACKDROP_CAP, LARGE_POSTER_CAP, POSTER_CAP, SPORTS_LOGO_CAP};
use crate::tint::Hue;
use crate::{
    dashboards, AccountPrompt, AccountRow, Accounts, Artwork, ArtworkRow, Browse, BrowseItem, Dash, Diagnostics,
    Display, LaptopWindow, Library, Nav, PosterCardData, Scoreboard, Server, ServerActivityRow, ServerLibraryRow,
    ServerStreamRow, SessionRow, Setup, SiteRow, SleepState, Sports, Theme, TvWindow, UiTheme,
};

pub use ambient::start_ambient;
pub use library::{clear_browse_visit, ensure_collections_loaded, ensure_library_loaded, on_season_selected, request_browse};
pub use home::{
    HomeData, HeroAction, home_titles, hero_action, hero_item, just_added_item, continue_item_by_key, continue_posters, home_data, home_panel, home_panel_item, new_cards, new_titles, player_duration_secs, recent_apps, row, set_cw_filter, site_index_by_id, try_recent_apps, up_next,
    up_next_item_by_key, home_media, home_media_preview,
};
pub use library::{
    clear_search, close_detail, missing_browse_posters, on_library_focus_changed, reorder_collection, select, selected,
    set_browse_letter, set_filter, set_media_tab, start_search, watching_now_item,
};
pub(crate) use sports::*;

/// Display order for sources everywhere (rows, prompts, sessions).
const SOURCES: [SourceKind; 1] = [SourceKind::Plex];

const TOAST_FOR: Duration = Duration::from_secs(5);

const LONG_TOAST_FOR: Duration = Duration::from_secs(30);

/// UI-thread state. Only touched from the Slint event loop.
#[derive(Default)]
pub struct UiState {
    pub tz: Option<chrono_tz::Tz>,
    pub clock: Option<ClockFormat>,
    units: Option<Units>,
    theme: ThemeMode,
    system_dark: bool,
    tv_layout: bool,
    night_active: bool,
    night_display: tvdash_core::config::DisplayConfig,
    /// Streaming sites in tile order, hidden ones included.
    sites: Vec<StreamingSite>,
    /// What tvdash is showing on the TV: mpv playback, or the browser's site.
    player: Option<PlayerStatus>,
    browser: Option<String>,
    continue_watching: HashMap<SourceKind, Vec<MediaItem>>,
    recently_added: HashMap<SourceKind, Vec<MediaItem>>,
    recently_played: HashMap<SourceKind, Vec<MediaItem>>,
    /// Dashboard Continue Watching rows (filtered by `cw_filter`); index = card index.
    rows: Vec<MediaItem>,
    cw_filter: String,
    posters: FixedImageCache<(SourceKind, String), POSTER_CAP>,
    large_posters: bool,
    cmd_tx: Option<UnboundedSender<Command>>,
    /// TMDB token state.
    tmdb: Option<AccountStatus>,
    /// Tautulli status.
    tautulli_configured: bool,
    tautulli_url: String,
    events_password_configured: bool,
    sports_page: Option<tvdash_core::models::SportsEventsPage>,
    scoreboard_page: Option<tvdash_core::models::ScoreboardPage>,
    sports_hues: HashMap<String, Hue>,
    sports_logos: FixedImageCache<String, SPORTS_LOGO_CAP>,
    collection_detail: Option<tvdash_core::models::CollectionDetail>,
    show_detail: Option<tvdash_core::models::ShowDetail>,
    show_extras: Vec<tvdash_core::events::ExtraItem>,
    /// For Float's Show page: the last season loaded (`None`: failed), the cast and crew by show, and
    /// whether the show itself failed to load.
    show_episodes: Option<(String, Option<Vec<tvdash_core::models::EpisodeInfo>>)>,
    show_people: Option<(String, Vec<tvdash_core::events::Person>)>,
    show_failed: bool,
    collection_loads: collection_pages::Loads,
    ambient_starts: usize,
    idle_suggestions: tvdash_core::events::IdleSuggestionsData,
    idle_suggestions_loaded_at: Option<std::time::Instant>,
    next_ep: Option<MediaItem>,
    last_played: Option<LastPlayed>,
    hero_item: Option<MediaItem>,
    up_next_items: Vec<MediaItem>,
    just_added_item: Option<MediaItem>,
    /// Last weather and when it arrived; the last fetch error, if the latest fetch failed.
    weather: Option<(Weather, DateTime<Utc>)>,
    weather_err: Option<String>,
    /// Last place search results (Settings › Display › Location).
    places: Vec<tvdash_core::models::Place>,
    /// Settings › Diagnostics: last success and last error per service.
    health: HashMap<Service, status::Health>,
    /// Service logos (from TMDB) by site name.
    logos: HashMap<String, Image>,
    /// Dominant hue of each poster, for tints.
    hues: HashMap<(SourceKind, String), Hue>,
    accounts: HashMap<SourceKind, AccountStatus>,
    servers: HashMap<SourceKind, String>,
    server_summary: Option<ServerSummary>,
    sign_in: HashMap<SourceKind, SignInState>,
    streaming: BTreeMap<String, DateTime<Utc>>,
    recent: Vec<tvdash_core::config::RecentService>,
    // Library
    search: Option<(String, Vec<MediaItem>)>,
    lib_continue: Vec<MediaItem>,
    lib_recent: Vec<MediaItem>,
    lib_results: Vec<MediaItem>,
    lib_added_week: Vec<MediaItem>,
    lib_watch_again: Vec<MediaItem>,
    lib_start_watching: Vec<MediaItem>,
    lib_total_count: u32,
    browse_request_id: u64,
    browse_sequence: Option<browse::Sequence>,
    browse_cache: HashMap<(bool, String, String, String), (Vec<MediaItem>, u32)>,
    browse_letter_counts: HashMap<String, i32>,
    browse_current_items: Vec<MediaItem>,
    browse_current_total: u32,
    lib_browse: Vec<MediaItem>,
    browse_items: Vec<MediaItem>,
    browse_sort_tv: String,
    browse_sort_movies: String,
    browse_letter_tv: usize,
    browse_letter_movies: usize,
    browse_genre: String,
    rail_movies: usize,
    rail_tv: usize,
    cell_movies: [usize; 3],
    cell_tv: [usize; 3],
    rail_items: [Vec<MediaItem>; 3],
    rail_continue: Vec<library_rail::TvContinueEntry>,
    lib_finish_season: Vec<tvdash_core::models::FinishSeasonItem>,
    lib_shelf1_items: Vec<MediaItem>,
    lib_shelf2_items: Vec<MediaItem>,
    lib_shelf3_items: Vec<MediaItem>,
    lib_recently_released: Vec<MediaItem>,
    lib_focused_key: Option<(SourceKind, String)>,
    lib_shelves_loading: bool,
    /// Titles per shelf last asked for.
    lib_shelves_limit: usize,
    /// Float: shows of the episodes in Continue watching, by ID, and the (show, episode) pairs asked for.
    lib_shows: HashMap<String, MediaItem>,
    lib_shows_asked: Vec<(String, String)>,
    backdrops: FixedImageCache<(SourceKind, String), BACKDROP_CAP>,
    backdrop_hues: HashMap<(SourceKind, String), Hue>,
    full_art: full_art::FullArt,
    raw_sessions: Vec<tvdash_core::models::Session>,
    selected: Option<MediaItem>,
    // Models
    cards: Rc<VecModel<PosterCardData>>,
    prompts: Rc<VecModel<AccountPrompt>>,
    tv_prompts: Rc<VecModel<AccountPrompt>>,
    sessions: Rc<VecModel<SessionRow>>,
    lib_continue_cards: Rc<VecModel<PosterCardData>>,
    lib_recent_cards: Rc<VecModel<PosterCardData>>,
    lib_result_cards: Rc<VecModel<PosterCardData>>,
    lib_added_week_cards: Rc<VecModel<PosterCardData>>,
    lib_watch_again_cards: Rc<VecModel<PosterCardData>>,
    lib_browse_cards: Rc<VecModel<PosterCardData>>,
    browse_cards: Rc<VecModel<BrowseItem>>,
    account_rows: Rc<VecModel<AccountRow>>,
    site_rows: Rc<VecModel<SiteRow>>,
    quick_switch_custom: Vec<String>,
    quick_switch_choices: Rc<VecModel<crate::QuickSwitchChoice>>,
    toast_timer: Option<Timer>,
    weather_alerts: weather_alerts::WeatherAlertsUi,
    movie: movie::MovieUi,
    charge: crate::leaf::ChargeState,
    leaf_alerts: crate::leaf::AlertTracker,
}

impl UiState {
    pub(super) fn forget_images(
        &self,
        posters: Vec<(SourceKind, String)>,
        backdrops: Vec<(SourceKind, String)>,
        logos: Vec<String>,
    ) {
        if posters.is_empty() && backdrops.is_empty() && logos.is_empty() {
            return;
        }
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(Command::ForgetImages { posters, backdrops, logos });
        }
    }

    pub(super) fn effective_theme(&self) -> ThemeMode {
        if self.tv_layout && self.night_active {
            ThemeMode::Dark
        } else {
            self.theme.resolve(self.system_dark)
        }
    }
}

fn now_time(tz: Option<chrono_tz::Tz>) -> chrono::NaiveTime {
    match tz {
        Some(tz) => chrono::Utc::now().with_timezone(&tz).time(),
        None => chrono::Local::now().time(),
    }
}

pub fn set_tv_layout(laptop: &LaptopWindow, is_tv: bool) {
    STATE.with_borrow_mut(|s| {
        s.tv_layout = is_tv;
        home::rebuild_rows(s);
        s.night_active = s.night_display.is_night_now(now_time(s.tz));
        apply_theme(s, laptop, s.theme);
    });
}

/// True during night-mode hours (screensaver dimming).
pub fn night_active() -> bool {
    STATE.with_borrow(|s| s.night_active)
}

pub fn set_night_config(laptop: &LaptopWindow, display: tvdash_core::config::DisplayConfig) {
    STATE.with_borrow_mut(|s| {
        s.night_display = display;
        s.night_active = s.night_display.is_night_now(now_time(s.tz));
        apply_theme(s, laptop, s.theme);
    });
    crate::clock_face::refresh(laptop);
}

/// Config index and last successful opening for every visible site, keyed by
/// the original site name. The quick-switch history only keeps twelve ids.
pub fn site_usage() -> Option<HashMap<String, (usize, Option<i64>)>> {
    STATE.with(|cell| {
        let s = cell.try_borrow().ok()?;
        Some(s.sites.iter().enumerate().filter(|(_, site)| !site.hidden).map(|(i, site)| {
            let at = s.streaming.get(&site.name).map(|time| time.timestamp());
            (site.name.clone(), (i, at))
        }).collect())
    })
}

/// Set the initial list of last-3 recent streaming services for TV-only v2.
pub fn set_recent_services(laptop: &LaptopWindow, recent: Vec<tvdash_core::config::RecentService>) {
    STATE.with_borrow_mut(|s| {
        s.recent = recent;
        home::refresh_tiles(s, laptop);
    });
}

pub fn set_command_sender(tx: UnboundedSender<Command>) {
    STATE.with_borrow_mut(|s| s.cmd_tx = Some(tx));
}

/// Larger posters on a display above 1440p. Called on every sync: the window gets its real size
/// only after the first titles are there. During a bridge update it's left to the next sync.
pub fn size_posters(laptop: &LaptopWindow) {
    let size = laptop.window().size();
    let large = crate::tv_nav::current(laptop) == tvdash_core::Layout::Tv && size.width > 2560 && size.height > 1440;
    STATE.with(|cell| {
        let Ok(mut s) = cell.try_borrow_mut() else { return };
        if s.large_posters == large {
            return;
        }
        let Some(tx) = &s.cmd_tx else { return };
        let _ = tx.send(Command::LargePosters(large));
        s.large_posters = large;
        s.posters.set_cap(if large { LARGE_POSTER_CAP } else { POSTER_CAP });
    });
}

/// For an action without a Slint callback of its own.
pub fn send_command(cmd: Command) {
    let tx = STATE.with_borrow(|s| s.cmd_tx.clone());
    if tx.is_none_or(|tx| tx.send(cmd).is_err()) {
        tracing::error!("command handler stopped");
    }
}

thread_local! {
    pub static STATE: RefCell<UiState> = RefCell::new(UiState::default());
}

/// Settings the UI needs from the config.
pub struct UiConfig {
    pub tz: Option<chrono_tz::Tz>,
    /// Weather location name ("" = not set).
    pub location: String,
    pub clock: ClockFormat,
    pub seconds: bool,
    /// "Log file: …" lines for Settings › Diagnostics.
    pub paths: Vec<String>,
    pub units: Units,
    pub theme: ThemeMode,
    pub layout_setting: tvdash_core::LayoutSetting,
    pub dashboard_ui: tvdash_core::config::DashboardUi,
    pub metro_accent: tvdash_core::config::MetroAccent,
    pub cinematic_accent: tvdash_core::config::CinematicAccent,
    pub backdrop_motion: tvdash_core::config::BackdropMotion,
    pub tv_connected: bool,
    pub sites: Vec<StreamingSite>,
    pub browse_sort_tv: String,
    pub browse_sort_movies: String,
}

/// Call once on the UI thread before the event loop starts.
#[derive(Clone)]
pub enum LastPlayed {
    Media(MediaItem),
    Site(usize),
}

pub fn set_last_played_site(laptop: &LaptopWindow, site_index: usize) {
    STATE.with_borrow_mut(|s| {
        s.last_played = Some(LastPlayed::Site(site_index));
        home::refresh_last_played(s, laptop);
    });
}

pub fn last_played() -> Option<LastPlayed> {
    STATE.with_borrow(|s| {
        s.last_played.clone().or_else(|| {
            s.rows.first().cloned().map(LastPlayed::Media).or_else(|| {
                s.recent.first().and_then(|r| {
                    s.sites
                        .iter()
                        .position(|site| !site.hidden && crate::brand::service_id(&site.name) == r.id)
                        .map(LastPlayed::Site)
                })
            })
        })
    })
}

pub(crate) fn take_next_ep() -> Option<MediaItem> {
    STATE.with_borrow_mut(|s| s.next_ep.take())
}

pub(crate) fn clear_next_ep() {
    STATE.with_borrow_mut(|s| s.next_ep = None);
}

fn parse_changelog(md: &str) -> Vec<crate::ChangelogEntry> {
    let mut entries = Vec::new();
    let mut cur: Option<(String, String, Vec<String>)> = None;
    for raw in md.lines() {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix("## ") {
            if let Some((version, date, lines)) = cur.take() {
                entries.push(crate::ChangelogEntry {
                    version: version.into(),
                    date: date.into(),
                    notes: lines.join("\n").into(),
                });
            }
            let (version, date) = rest
                .split_once(" — ")
                .or_else(|| rest.split_once(" - "))
                .map_or((rest, ""), |(v, d)| (v.trim(), d.trim()));
            cur = Some((version.to_string(), date.to_string(), Vec::new()));
        } else if let Some((_, _, ref mut lines)) = cur
            && !line.is_empty()
        {
            let text = line.strip_prefix("- ").map_or_else(|| line.to_string(), |s| format!("• {s}"));
            lines.push(text);
        }
    }
    if let Some((version, date, lines)) = cur {
        entries.push(crate::ChangelogEntry {
            version: version.into(),
            date: date.into(),
            notes: lines.join("\n").into(),
        });
    }
    entries
}

pub fn init(laptop: &LaptopWindow, c: UiConfig) {
    STATE.with_borrow_mut(|s| {
        s.tz = c.tz;
        s.clock = Some(c.clock);
        s.units = Some(c.units);
        s.system_dark = true;
        s.cw_filter = "tv".into();
        s.sites = c.sites;
        s.browse_sort_tv = if c.browse_sort_tv.is_empty() { "title_asc".into() } else { c.browse_sort_tv };
        s.browse_sort_movies = if c.browse_sort_movies.is_empty() { "title_asc".into() } else { c.browse_sort_movies };
        let dash = laptop.global::<Dash>();
        dash.set_version(env!("CARGO_PKG_VERSION").into());
        dash.set_changelog(ModelRc::new(VecModel::from(parse_changelog(include_str!(
            "../../../../CHANGELOG.md"
        )))));
        dash.set_tv_connected(c.tv_connected);
        dash.set_continue_watching(ModelRc::from(s.cards.clone()));
        dash.set_prompts(ModelRc::from(s.prompts.clone()));
        dash.set_tv_prompts(ModelRc::from(s.tv_prompts.clone()));
        dash.set_sessions(ModelRc::from(s.sessions.clone()));
        let lib = laptop.global::<Library>();
        lib.set_continue_watching(ModelRc::from(s.lib_continue_cards.clone()));
        lib.set_recently_added(ModelRc::from(s.lib_recent_cards.clone()));
        lib.set_results(ModelRc::from(s.lib_result_cards.clone()));
        lib.set_added_week(ModelRc::from(s.lib_added_week_cards.clone()));
        lib.set_watch_again(ModelRc::from(s.lib_watch_again_cards.clone()));
        lib.set_browse_items(ModelRc::from(s.lib_browse_cards.clone()));
        laptop.global::<Browse>().set_items(ModelRc::from(s.browse_cards.clone()));
        let acc = laptop.global::<Accounts>();
        acc.set_accounts(ModelRc::from(s.account_rows.clone()));
        acc.set_sites(ModelRc::from(s.site_rows.clone()));
        laptop
            .global::<crate::QuickSwitch>()
            .set_choices(ModelRc::from(s.quick_switch_choices.clone()));
        display::refresh_quick_switch(s, laptop);
        let d = laptop.global::<Display>();
        d.set_layout_setting(c.layout_setting.as_str().into());
        display::refresh_dashboard_choices(laptop, c.dashboard_ui);
        d.set_metro_accent(c.metro_accent.as_str().into());
        d.set_cinematic_accent(c.cinematic_accent.as_str().into());
        d.set_backdrop_motion(c.backdrop_motion.as_str().into());
        d.set_celsius(c.units == Units::Celsius);
        d.set_h12(c.clock == ClockFormat::H12);
        d.set_seconds(c.seconds);
        d.set_location_name(c.location.as_str().into());
        let paths: Vec<slint::SharedString> = c.paths.iter().map(|p| p.as_str().into()).collect();
        laptop.global::<Diagnostics>().set_paths(ModelRc::new(VecModel::from(paths)));
        status::refresh_diagnostics(s, laptop);
        movie::init(s, laptop);
        apply_theme(s, laptop, c.theme);
        accounts::refresh(s, laptop);
    });
}

/// The place picked from the search results (for SetLocation).
pub fn place(index: usize) -> Option<tvdash_core::models::Place> {
    STATE.with_borrow(|s| s.places.get(index).cloned())
}

/// The sites as the UI knows them (for the editor).
pub fn sites() -> Vec<StreamingSite> {
    STATE.with_borrow(|s| s.sites.clone())
}

/// Settings › Display changed: re-render times and temperatures (the weather
/// poller fetches again in the new units by itself).
pub fn set_display(laptop: &LaptopWindow, units: Units, clock: ClockFormat, seconds: bool) {
    crate::clock::set_format(clock, seconds);
    STATE.with_borrow_mut(|s| {
        s.units = Some(units);
        s.clock = Some(clock);
        home::refresh_tv_card(s, laptop);
        status::refresh_diagnostics(s, laptop);
        info::refresh(s, laptop);
    });
}

/// Trigger a background refresh of the two-screen TV idle suggestions.
pub fn trigger_idle_suggestions() {
    STATE.with_borrow_mut(|s| {
        if let Some(tx) = &s.cmd_tx {
            s.idle_suggestions_loaded_at = Some(std::time::Instant::now());
            let _ = tx.send(Command::LoadIdleSuggestions);
        }
    });
}

pub(super) fn refresh_tv_idle(s: &UiState, laptop: &LaptopWindow, tv: &TvWindow) {
    let dash = laptop.global::<Dash>();
    let weather = if dash.get_weather_on() {
        let temp = dash.get_weather_temp();
        let cond = dash.get_weather_condition();
        let mut chars = cond.chars();
        let cap_cond = match chars.next() {
            Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
            None => String::new(),
        };
        if cap_cond.is_empty() {
            temp.to_string()
        } else {
            format!("{temp} · {cap_cond}")
        }
    } else {
        String::new()
    };
    let server_name = s
        .server_summary
        .as_ref()
        .map(|x| x.name.as_str())
        .filter(|n| !n.is_empty())
        .or_else(|| s.servers.get(&SourceKind::Plex).map(|n| n.as_str()))
        .unwrap_or("Plex");
    crate::idle_suggestions::apply_to_tv(
        tv,
        &s.idle_suggestions,
        server_name,
        &s.sites,
        &s.recent,
        &s.logos,
        &s.posters,
        &s.hues,
        &weather,
    );
}

/// Once a minute: ages ("updated 25 min ago"), end times, screensaver burn-in drift.
pub fn on_minute(laptop: &LaptopWindow, tv: &TvWindow) {
    let mut need_idle_refresh = false;
    STATE.with_borrow_mut(|s| {
        let night = s.night_display.is_night_now(now_time(s.tz));
        if night != s.night_active {
            s.night_active = night;
            apply_theme(s, laptop, s.theme);
        }
        status::refresh_weather(s, laptop);
        status::refresh_diagnostics(s, laptop);
        home::refresh_tv_card(s, laptop);
        if !s.tv_layout
            && s.player.is_none()
            && s.browser.is_none()
            && s.idle_suggestions_loaded_at.is_none_or(|t| t.elapsed() >= Duration::from_secs(900))
        {
            need_idle_refresh = true;
        }
    });
    if need_idle_refresh {
        trigger_idle_suggestions();
    }
    dashboards::current(laptop).on_minute(laptop);
    let min = chrono::Local::now().format("%M").to_string().parse::<i32>().unwrap_or(0);
    // Gentle deterministic drift (±8 px x, ±6 px y) to prevent burn-in on the screensaver.
    let dx = ((min * 7) % 17) - 8;
    let dy = ((min * 5) % 13) - 6;
    let dash = laptop.global::<Dash>();
    dash.set_screensaver_dx(dx);
    dash.set_screensaver_dy(dy);
    tv.set_drift_x(dx as f32);
    tv.set_drift_y(dy as f32);
    crate::tv_nav::tick(laptop);
}

// ── Theme ───────────────────────────────────────────────────────────

/// Switch the laptop's colours (the TV window keeps its own, dark, Theme).
pub fn set_theme(laptop: &LaptopWindow, mode: ThemeMode) {
    STATE.with_borrow_mut(|s| apply_theme(s, laptop, mode));
}

fn ui_theme(mode: ThemeMode) -> UiTheme {
    match mode {
        ThemeMode::Dark | ThemeMode::FollowSystem => UiTheme::Dark,
        ThemeMode::Aubergine => UiTheme::Aubergine,
        ThemeMode::Ku => UiTheme::Ku,
        ThemeMode::Stone => UiTheme::Stone,
        ThemeMode::Mist => UiTheme::Mist,
    }
}

pub fn theme_mode(theme: UiTheme) -> ThemeMode {
    match theme {
        UiTheme::Aubergine => ThemeMode::Aubergine,
        UiTheme::Ku => ThemeMode::Ku,
        UiTheme::Stone => ThemeMode::Stone,
        UiTheme::Mist => ThemeMode::Mist,
        _ => ThemeMode::Dark,
    }
}

fn apply_theme(s: &mut UiState, laptop: &LaptopWindow, mode: ThemeMode) {
    s.theme = mode;
    let resolved = s.effective_theme();
    laptop.global::<Display>().set_follow_system(mode == ThemeMode::FollowSystem);
    laptop.global::<Theme>().set_mode(ui_theme(resolved));
    home::refresh_tiles(s, laptop);
    home::rebuild_rows(s);
    library::rebuild(s, laptop);
    home::refresh_tv_card(s, laptop);
}

// ── Events ──────────────────────────────────────────────────────────

pub async fn forward(
    mut rx: UnboundedReceiver<AppEvent>,
    laptop: Weak<LaptopWindow>,
    tv: Weak<TvWindow>,
) {
    while let Some(event) = rx.recv().await {
        let (laptop, tv) = (laptop.clone(), tv.clone());
        let delivered = slint::invoke_from_event_loop(move || {
            if let (Some(laptop), Some(tv)) = (laptop.upgrade(), tv.upgrade()) {
                STATE.with_borrow_mut(|s| apply(s, &laptop, &tv, event));
                crate::tv_nav::sync(&laptop);
            }
        });
        if delivered.is_err() {
            break; // event loop is gone; app is shutting down
        }
    }
}

#[cfg(test)]
pub fn apply_for_test(laptop: &LaptopWindow, tv: &TvWindow, event: AppEvent) {
    STATE.with_borrow_mut(|s| apply(s, laptop, tv, event));
    crate::tv_nav::sync(laptop);
}

fn apply(s: &mut UiState, laptop: &LaptopWindow, tv: &TvWindow, event: AppEvent) {
    match event {
        AppEvent::Health { service, result } => status::record(s, laptop, service, result),
        AppEvent::KeyringStatus(result) => status::on_keyring(s, laptop, result),
        AppEvent::Account(kind, status) => {
            s.accounts.insert(kind, status);
            home::update_cw_state(s, laptop);
        }
        AppEvent::Server(kind, url) => {
            match url {
                Some(u) => s.servers.insert(kind, u),
                None => s.servers.remove(&kind),
            };
            accounts::refresh(s, laptop);
        }
        AppEvent::SignIn(kind, state) => accounts::on_sign_in(s, laptop, kind, state),
        AppEvent::ContinueWatching(kind, items) => {
            s.continue_watching.insert(kind, items);
            home::rebuild_rows(s);
            library::rebuild(s, laptop);
            home::update_cw_state(s, laptop);
            home::refresh_tv_card(s, laptop);
            home::refresh_last_played(s, laptop);
            crate::intro::mark_data_ready(laptop);
        }
        AppEvent::RecentlyAdded(kind, items) => {
            s.recently_added.insert(kind, items);
            library::rebuild(s, laptop);
            home::refresh_home_state(s, laptop);
        }
        AppEvent::RecentlyPlayed(kind, items) => {
            s.recently_played.insert(kind, items);
            home::refresh_home_state(s, laptop);
        }
        AppEvent::SearchResults { query, items } => library::on_results(s, laptop, query, items),
        AppEvent::Poster { source, item_id, image } => {
            home::on_poster(s, laptop, source, item_id.clone(), &image);
            library::on_poster(s, laptop, source, &item_id);
            movie::on_poster(s, laptop, source, &item_id, &image);
            if !s.tv_layout {
                refresh_tv_idle(s, laptop, tv);
            }
        }
        AppEvent::Backdrop { source, item_id, image } => {
            library::on_backdrop(s, laptop, source, item_id.clone(), &image);
            movie::on_backdrop(s, laptop, source, &item_id, &image);
        }
        AppEvent::FullBackdrop { source, item_id, image } => {
            full_art::on_full_backdrop(s, laptop, source, item_id, &image);
        }
        AppEvent::Tracks { audio, sub } => {
            let to_model = |xs: &[tvdash_core::events::TrackInfo]| {
                ModelRc::new(VecModel::from(
                    xs.iter()
                        .map(|t| crate::TrackOption {
                            id: t.id as i32,
                            label: t.label.as_str().into(),
                            selected: t.selected,
                        })
                        .collect::<Vec<_>>(),
                ))
            };
            let cur_a = audio.iter().find(|t| t.selected).map(|t| t.label.as_str()).unwrap_or("");
            let cur_s = sub.iter().find(|t| t.selected).map(|t| t.label.as_str()).unwrap_or("Off");
            let dash = laptop.global::<Dash>();
            dash.set_audio_tracks(to_model(&audio));
            dash.set_sub_tracks(to_model(&sub));
            dash.set_current_audio(cur_a.into());
            dash.set_current_sub(cur_s.into());
        }
        AppEvent::Player(status) => {
            if status.is_none() {
                let dash = laptop.global::<Dash>();
                dash.set_audio_tracks(ModelRc::default());
                dash.set_sub_tracks(ModelRc::default());
                dash.set_current_audio("".into());
                dash.set_current_sub("".into());
            }
            let is_plex = status.as_ref().is_some_and(|p| p.item.source == SourceKind::Plex);
            let is_movie = status.as_ref().is_some_and(|p| p.item.kind == tvdash_core::models::MediaKind::Movie);
            let caption = status.as_ref().map(|p| {
                let rem_min = p
                    .duration_ms
                    .or(p.item.duration_ms)
                    .map(|d| d.saturating_sub(p.position_ms) / 60_000)
                    .unwrap_or(0);
                if let Some(sub) = p.item.subtitle.as_deref().filter(|s| !s.is_empty()) {
                    format!("{sub} · {rem_min} min left")
                } else {
                    format!("{rem_min} min left")
                }
            }).unwrap_or_default();
            for sl in [laptop.global::<SleepState>(), tv.global::<SleepState>()] {
                sl.set_end_of_item_ok(is_plex);
                sl.set_is_movie(is_movie);
                sl.set_item_caption(caption.clone().into());
            }
            home::on_player(s, laptop, tv, status);
        }
        AppEvent::Browser(site) => home::on_browser(s, laptop, tv, site),
        AppEvent::NowPlaying(sessions) => {
            // Polled every 10 s; when nobody was watching and still isn't, leave the models alone.
            if !(sessions.is_empty() && s.raw_sessions.is_empty()) {
                library::on_sessions(s, laptop, &sessions);
                home::on_sessions(s, sessions);
            }
        }
        AppEvent::Weather(weather) => {
            status::on_weather(s, laptop, weather);
            info::refresh_weather_and_alerts(s, laptop);
            home::refresh_home_state(s, laptop);
            crate::intro::mark_data_ready(laptop);
            refresh_tv_idle(s, laptop, tv);
        }
        AppEvent::Charge(ev) => info::on_charge(s, laptop, ev),
        AppEvent::WeatherAlerts(alerts) => {
            weather_alerts::on_alerts(s, laptop, alerts);
            info::refresh_weather_and_alerts(s, laptop);
            home::refresh_home_state(s, laptop);
        }
        AppEvent::ShowExtras { show_key, extras } => library::on_show_extras(s, laptop, show_key, extras),
        AppEvent::MovieDetail(detail) => movie::on_movie_detail(s, laptop, *detail),
        AppEvent::MovieExtras { movie_key, extras } => movie::on_movie_extras(s, laptop, movie_key, extras),
        AppEvent::MovieCollection { movie_key, link } => movie::on_movie_collection(s, laptop, movie_key, link),
        AppEvent::Places { query, result } => status::on_places(s, laptop, &query, result),
        AppEvent::Location { name, timezone } => {
            crate::setup::step_done(laptop, crate::setup::scan::StepId::Location);
            status::on_location(s, laptop, name, &timezone)
        }
        AppEvent::Tmdb(status) => accounts::on_tmdb(s, laptop, status),
        AppEvent::WatchResults { query, hits, error } => crate::watch_ui::on_results(laptop, query, hits, error),
        AppEvent::WatchPoster { tmdb_id, is_tv, wide, image } => {
            crate::watch_ui::on_poster(laptop, tmdb_id, is_tv, wide, image)
        }
        AppEvent::SiteLogos(logos) => {
            s.logos = logos.into_iter().map(|(name, img)| (name, to_image(&img))).collect();
            home::refresh_tiles(s, laptop);
            refresh_tv_idle(s, laptop, tv);
        }
        AppEvent::ProviderMatches { name, ids, names } => accounts::on_provider_matches(laptop, &name, &ids, &names),
        AppEvent::ServerSummary(summary) => {
            s.server_summary = Some(summary.clone());
            let server = laptop.global::<Server>();
            server.set_name(summary.name.as_str().into());
            server.set_streams(summary.streams as i32);
            server.set_transcodes(summary.transcodes as i32);
            server.set_bandwidth(summary.bandwidth_mbps as i32);
            server.set_cpu(summary.cpu_percent as i32);
            server.set_ram(summary.ram_percent as i32);
            server.set_cpu_host_path(summary.cpu_host_path.as_str().into());
            server.set_cpu_process_path(summary.cpu_process_path.as_str().into());
            server.set_ram_host_path(summary.ram_host_path.as_str().into());
            server.set_ram_process_path(summary.ram_process_path.as_str().into());
            server.set_bandwidth_lan_path(summary.bandwidth_lan_path.as_str().into());
            server.set_bandwidth_wan_path(summary.bandwidth_wan_path.as_str().into());
            server.set_bandwidth_scale(summary.bandwidth_scale as i32);
            server.set_status(summary.status.as_str().into());
            server.set_plex_pass(summary.plex_pass);
            let streams = summary
                .streams_detail
                .iter()
                .map(|row| ServerStreamRow {
                    session_id: if row.local { "this-tv" } else { row.session_id.as_deref().unwrap_or_default() }
                        .into(),
                    local: row.local,
                    title: row.title.as_str().into(),
                    device: row.device.as_str().into(),
                    detail: row.detail.as_str().into(),
                })
                .collect::<Vec<_>>();
            server.set_streams_detail(ModelRc::from(Rc::new(VecModel::from(streams))));
            let libraries = summary
                .libraries
                .iter()
                .map(|row| ServerLibraryRow {
                    title: row.title.as_str().into(),
                    count: row.item_count as i32,
                    scanned: row.scanned_ago.as_str().into(),
                    loading: row.refreshing,
                })
                .collect::<Vec<_>>();
            server.set_libraries(ModelRc::from(Rc::new(VecModel::from(libraries))));
        }
        AppEvent::ServerActivities(activities) => {
            let activity = activities
                .iter()
                .map(|row| ServerActivityRow {
                    uuid: row.uuid.as_str().into(),
                    title: row.title.as_str().into(),
                    subtitle: row.subtitle.as_str().into(),
                    progress: row.progress,
                    cancellable: row.cancellable,
                })
                .collect::<Vec<_>>();
            laptop.global::<Server>().set_activity(ModelRc::from(Rc::new(VecModel::from(activity))));
        }
        AppEvent::ServerError(error) => {
            laptop.global::<Server>().set_status(format!("● unavailable · {error}").into());
        }
        AppEvent::ArtworkChoices { item_id, backdrop, result } => {
            let artwork = laptop.global::<Artwork>();
            let selected_matches = s.selected.as_ref().is_some_and(|item| item.id == item_id);
            if selected_matches && artwork.get_open() && artwork.get_backdrop() == backdrop {
                artwork.set_loading(false);
                match result {
                    Ok(choices) => artwork.set_choices(ModelRc::from(Rc::new(VecModel::from(
                        choices.iter().map(artwork_row).collect::<Vec<_>>(),
                    )))),
                    Err(error) => artwork.set_error(error.into()),
                }
            }
        }
        AppEvent::MetadataRefreshFinished(item_id) => {
            if s.selected.as_ref().is_some_and(|item| item.id == item_id) {
                laptop.global::<Library>().set_metadata_refreshing(false);
            }
        }
        AppEvent::TvConnected(connected) => {
            laptop.global::<Dash>().set_tv_connected(connected);
        }
        AppEvent::DisplaysChanged => {
            crate::displays::on_displays_changed(laptop);
        }
        AppEvent::SystemColorScheme(dark) => {
            if s.system_dark != dark {
                s.system_dark = dark;
                if s.theme == ThemeMode::FollowSystem {
                    apply_theme(s, laptop, ThemeMode::FollowSystem);
                }
            }
        }
        AppEvent::Tautulli { configured, url } => {
            s.tautulli_configured = configured;
            s.tautulli_url = url;
            accounts::refresh(s, laptop);
        }
        AppEvent::LibraryShelves(shelves) => {
            library::on_shelves(s, laptop, shelves);
        }
        AppEvent::IdleSuggestions(data) => {
            s.idle_suggestions = data;
            s.idle_suggestions_loaded_at = Some(std::time::Instant::now());
            refresh_tv_idle(s, laptop, tv);
        }
        AppEvent::BrowseItems {
            request_id,
            is_tv,
            letter,
            sort,
            genre,
            items,
            total,
            letter_counts,
        } => {
            browse::on_browse_items(
                s,
                laptop,
                request_id,
                is_tv,
                letter,
                sort,
                genre,
                items,
                total,
                letter_counts,
            );
        }
        AppEvent::Shows(shows) => {
            s.lib_shows.extend(shows.into_iter().map(|show| (show.id.clone(), show)));
        }
        AppEvent::ShowDetail(res) => {
            s.show_failed = res.is_err();
            library::on_show_detail(s, laptop, res);
        }
        AppEvent::SeasonEpisodes { season_key, result } => {
            // An answer for a season left behind comes too late.
            if laptop.global::<crate::ShowPageState>().get_selected_season() == season_key.as_str() {
                s.show_episodes = Some((season_key.clone(), result.as_ref().ok().cloned()));
            }
            library::on_season_episodes(s, laptop, &season_key, result);
        }
        AppEvent::ShowPeople { show_key, people } => s.show_people = Some((show_key, people)),
        AppEvent::NextEpisodePrompt(opt) => {
            s.next_ep = opt.clone();
            let dash = laptop.global::<Dash>();
            if let Some(item) = opt {
                show_next_ep_card(s, laptop, &item, "end");
            } else {
                dash.set_next_ep_open(false);
            }
        }
        AppEvent::NextEpisodeAtCredits(item) => {
            s.next_ep = Some(item.clone());
            show_next_ep_card(s, laptop, &item, "credits");
        }
        AppEvent::CollectionDetail(res) => {
            collection_pages::arrived(s, &res);
            library::on_collection_detail(s, laptop, res);
        }
        AppEvent::SportsEvents(res) => {
            let sp = laptop.global::<Sports>();
            sp.set_loading(false);
            match res {
                Ok(page) => {
                    sp.set_error("".into());
                    s.sports_page = Some(page);
                    refresh_sports(s, laptop);
                }
                Err(msg) => {
                    sp.set_error(msg.into());
                }
            }
        }
        AppEvent::SportsLogo { url, image } => {
            let evicted = s.sports_logos.insert(url.clone(), to_image(&image));
            s.sports_hues.insert(url.clone(), crate::tint::poster_hue(&image));
            for key in &evicted { s.sports_hues.remove(key); }
            s.forget_images(Vec::new(), Vec::new(), evicted);
            ticker::logo_arrived(laptop, s, &url);
            if s.sports_page.is_some() {
                refresh_sports(s, laptop);
            }
            if s.scoreboard_page.is_some() {
                refresh_scoreboard(s, laptop);
            }
        }
        AppEvent::EventsPasswordConfigured(configured) => {
            s.events_password_configured = configured;
            accounts::refresh(s, laptop);
        }
        AppEvent::Scoreboard(res) => {
            let sb = laptop.global::<Scoreboard>();
            sb.set_loading(false);
            match res {
                Ok(page) => {
                    sb.set_error("".into());
                    s.scoreboard_page = Some(page);
                    refresh_scoreboard(s, laptop);
                }
                Err(_) => {
                    sb.set_error("Scores are temporarily unavailable. Please retry.".into());
                }
            }
        }
        AppEvent::ScoreSummary { day, result } => {
            for dashboard in dashboards::ALL {
                dashboard.score_summary(laptop, &day, &result);
            }
        }
        AppEvent::Sleep(snap) => {
            let clock_str = format!("{}:{:02}", (snap.left.max(0)) / 60, (snap.left.max(0)) % 60);
            let sel = match snap.phase.as_str() {
                "off" => 7,
                "end_of_item" => 6,
                _ => -1,
            };
            for sl in [laptop.global::<SleepState>(), tv.global::<SleepState>()] {
                sl.set_active(snap.active);
                sl.set_phase(snap.phase.clone().into());
                sl.set_label(snap.label.clone().into());
                sl.set_ends_at(snap.ends_at.clone().into());
                sl.set_left(snap.left as i32);
                sl.set_warn_total(snap.warn_total as i32);
                sl.set_warn_clock(clock_str.clone().into());
                sl.set_episode_finished(snap.episode_finished);
                sl.set_held(snap.held);
                sl.set_default_minutes(snap.default_minutes as i32);
                if sel >= 0 {
                    sl.set_selected_tile(sel);
                }
                if snap.phase == "warn" {
                    sl.set_warn_focus(0);
                }
            }
        }
        AppEvent::Sites(sites) => {
            s.sites = sites;
            home::refresh_tiles(s, laptop);
            accounts::refresh(s, laptop);
            display::refresh_quick_switch(s, laptop);
        }
        AppEvent::Streaming(map) => {
            s.streaming = map;
            accounts::refresh(s, laptop);
        }
        AppEvent::RecentServices(recent) => {
            s.recent = recent;
            home::refresh_tiles(s, laptop);
            display::refresh_quick_switch(s, laptop);
            refresh_tv_idle(s, laptop, tv);
        }
        AppEvent::QuickSwitch(custom) => {
            s.quick_switch_custom = custom;
            display::refresh_quick_switch(s, laptop);
        }
        AppEvent::ShowSetup => {
            laptop.global::<Setup>().set_step(0);
            laptop.global::<Nav>().set_page("setup".into());
        }
        AppEvent::Toast(msg) => show_toast(s, laptop, msg, TOAST_FOR),
        AppEvent::LongToast(msg) => show_toast(s, laptop, msg, LONG_TOAST_FOR),
        AppEvent::SaverPool { generation, items } => crate::saver::on_pool(laptop, generation, items),
        AppEvent::SaverPoster { generation, item_id, image } => {
            crate::saver::on_poster(laptop, generation, item_id, image)
        }
        AppEvent::SaverArt { generation, item_id, backdrop, mosaics, item } => {
            crate::saver::on_art(laptop, generation, item_id, backdrop, mosaics, item)
        }
    }
    if on_setup(laptop) {
        accounts::refresh_setup(s, laptop);
    }
}

/// Bundled league logo overrides (`(image, is_tall)`). Wins over remote ESPN CDN URLs.
///
/// Each PNG is decoded once per process (on first use) and the same `Image` is reused
/// afterwards, so Sports/Scoreboard refreshes don't re-decode or re-upload the texture.
fn show_next_ep_card(s: &mut UiState, laptop: &LaptopWindow, item: &MediaItem, mode: &str) {
    let dash = laptop.global::<Dash>();
    let poster = s.posters.get(&(item.source, item.id.clone()));
    let kicker = match &item.episode_label {
        Some(ep) if !ep.is_empty() => format!("UP NEXT · {ep}"),
        _ => "UP NEXT".to_string(),
    };
    let meta = item
        .duration_ms
        .map(crate::format::duration)
        .unwrap_or_default();
    dash.set_next_ep_kicker(kicker.into());
    dash.set_next_ep_title(item.title.as_str().into());
    dash.set_next_ep_subtitle(crate::format::item_detail(item).into());
    dash.set_next_ep_meta(meta.into());
    dash.set_next_ep_has_poster(poster.is_some());
    dash.set_next_ep_poster(poster.unwrap_or_default());
    dash.set_next_ep_mode(mode.into());
    dash.set_next_ep_countdown(10);
    dash.set_next_ep_open(true);
    laptop.global::<crate::TvUi>().set_focused_tile(0);
}

// ── Helpers ─────────────────────────────────────────────────────────

fn on_setup(laptop: &LaptopWindow) -> bool {
    laptop.global::<Nav>().get_page() == "setup"
}

fn artwork_row(choice: &ArtworkChoice) -> ArtworkRow {
    let image = choice.image.as_ref().map(to_image);
    ArtworkRow {
        key: choice.key.as_str().into(),
        provider: choice.provider.as_str().into(),
        selected: choice.selected,
        has_image: image.is_some(),
        image: image.unwrap_or_default(),
    }
}

/// Decoded pixels → a Slint image.
fn to_image(img: &RgbaImage) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&img.pixels, img.width, img.height))
}

/// Items from every source, in [`SOURCES`] order (keeps cards from jumping between refreshes).
fn in_order(map: &HashMap<SourceKind, Vec<MediaItem>>) -> Vec<MediaItem> {
    SOURCES.iter().filter_map(|k| map.get(k)).flatten().cloned().collect()
}

/// "just now", "25 min ago", "3 h ago".
fn ago(t: DateTime<Utc>) -> String {
    match (Utc::now() - t).num_minutes() {
        ..1 => "just now".into(),
        1 => "1 min ago".into(),
        m @ ..120 => format!("{m} min ago"),
        m => format!("{} h ago", m / 60),
    }
}

pub fn toast(laptop: &LaptopWindow, msg: &str) {
    STATE.with_borrow_mut(|s| show_toast(s, laptop, msg.to_owned(), TOAST_FOR));
}

fn show_toast(s: &mut UiState, laptop: &LaptopWindow, msg: String, duration: Duration) {
    laptop.global::<Dash>().set_toast(msg.into());
    let weak = laptop.as_weak();
    let timer = Timer::default();
    timer.start(slint::TimerMode::SingleShot, duration, move || {
        if let Some(l) = weak.upgrade() {
            l.global::<Dash>().set_toast("".into());
        }
    });
    s.toast_timer = Some(timer); // replacing the old timer cancels it
}
