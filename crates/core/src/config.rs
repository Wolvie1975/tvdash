//! `~/.config/tvdash/config.toml`: loading, first-run creation and saving.
//!
//! Secrets (Plex and Jellyfin tokens) never live here; see
//! [`crate::secrets`].

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("could not determine the user's config directory")]
    NoConfigDir,
    #[error("failed to read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("failed to write {path}: {source}")]
    Write { path: PathBuf, source: io::Error },
    #[error("invalid config in {path}: {source}")]
    Parse { path: PathBuf, source: toml::de::Error },
    #[error("failed to serialize config: {0}")]
    Serialize(#[from] toml::ser::Error),
}

pub type Result<T> = std::result::Result<T, ConfigError>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub display: DisplayConfig,
    pub general: GeneralConfig,
    pub plex: PlexConfig,
    pub jellyfin: JellyfinConfig,
    pub tautulli: TautulliConfig,
    pub events: EventsConfig,
    pub browser: BrowserConfig,
    pub player: PlayerConfig,
    pub tv: TvConfig,
    pub sleep: SleepConfig,
    pub sports: SportsConfig,
    pub ticker: TickerConfig,
    pub startup: StartupConfig,
    pub weather_alerts: WeatherAlertsConfig,
    pub screensaver: ScreensaverConfig,
    pub setup: SetupConfig,
    pub my_dashboard: MyDashboardConfig,
    pub email: EmailConfig,
    /// Kept last: TOML arrays of tables must follow plain tables.
    pub streaming: Vec<StreamingSite>,
}

/// My-Dashboard (Nissan Leaf charging session) read-only poller (`[my_dashboard]`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MyDashboardConfig {
    /// Base URL of My-Dashboard, e.g. `"http://127.0.0.1:8080"` or `"https://fedora.tail1234.ts.net"`. Empty = off.
    pub url: String,
}

/// Outgoing email for Leaf charging alerts (`[email]`), sent over SMTP with STARTTLS.
/// Gmail: `smtp.gmail.com`, port 587, `username` = the Gmail address, `password` = a Google app password.
/// Off while `to`, `username` or `password` is empty.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmailConfig {
    pub smtp_host: String,
    pub smtp_port: u16,
    pub username: String,
    /// App password (not the account password). Stored in plain text in config.toml.
    pub password: String,
    /// Sender address; empty = `username`.
    pub from: String,
    /// Recipient address.
    pub to: String,
    /// Email the Leaf "5 minutes left" and "charge done" alerts.
    pub leaf_alerts: bool,
}

impl Default for EmailConfig {
    fn default() -> Self {
        Self {
            smtp_host: "smtp.gmail.com".into(),
            smtp_port: 587,
            username: String::new(),
            password: String::new(),
            from: String::new(),
            to: String::new(),
            leaf_alerts: true,
        }
    }
}

impl EmailConfig {
    /// True when there is enough to send: host, login and recipient.
    pub fn is_configured(&self) -> bool {
        !self.smtp_host.trim().is_empty()
            && !self.username.trim().is_empty()
            && !self.password.is_empty()
            && !self.to.trim().is_empty()
    }

    /// Sender address: `from`, or `username` when `from` is empty.
    pub fn sender(&self) -> &str {
        let from = self.from.trim();
        if from.is_empty() { self.username.trim() } else { from }
    }
}

impl std::fmt::Debug for EmailConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EmailConfig")
            .field("smtp_host", &self.smtp_host)
            .field("smtp_port", &self.smtp_port)
            .field("username", &self.username)
            .field("password", &if self.password.is_empty() { "" } else { "<redacted>" })
            .field("from", &self.from)
            .field("to", &self.to)
            .field("leaf_alerts", &self.leaf_alerts)
            .finish()
    }
}

pub use crate::layout::{Layout, LayoutSetting};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayConfig {
    /// Connector name of the TV output, e.g. `HDMI-A-1`.
    pub tv_output: String,
    /// Connector name of the laptop panel, e.g. `eDP-1`.
    pub laptop_output: String,
    /// Automatic (based on active screens), two screens, or TV only.
    pub layout: LayoutSetting,
    /// Switch layout automatically while running when screens turn on/off (only used when `layout = "auto"`).
    pub switch_while_running: bool,
    /// Force Dark theme on the TV during night-mode hours.
    #[serde(default)]
    pub night_mode: bool,
    /// Start of night-mode hours in `HH:MM` 24-hour format (default `"22:00"`).
    #[serde(default = "default_night_start")]
    pub night_start: String,
    /// End of night-mode hours in `HH:MM` 24-hour format (default `"07:00"`).
    #[serde(default = "default_night_end")]
    pub night_end: String,
    /// Dashboard UI skin (`"metro"`, `"ps5"`, `"orbit"`, `"float"`, `"gnome"`, `"river"`, `"cinematic"`, `"circular"`, `"googlebook"`).
    #[serde(default)]
    pub dashboard_ui: DashboardUi,
    /// Metro accent colour (`"blue"`, `"lime"`, `"orange"`, `"pink"`).
    #[serde(default)]
    pub metro_accent: MetroAccent,
    /// River accent colour (`"amber"`, `"teal"`, `"violet"`, `"rose"`).
    #[serde(default)]
    pub river_accent: RiverAccent,
    /// Cinematic accent colour (`"amber"`, `"teal"`, `"red"`, `"violet"`).
    #[serde(default)]
    pub cinematic_accent: CinematicAccent,
    /// Circular accent colour (`"mint"`, `"amber"`, `"sky"`, `"rose"`).
    #[serde(default)]
    pub circular_accent: CircularAccent,
    /// Googlebook accent colour (`"teal"`, `"coral"`, `"lavender"`, `"sand"`).
    #[serde(default)]
    pub googlebook_accent: GooglebookAccent,
    /// Cinematic backdrop motion (`"off"`, `"gentle"`, `"lively"`).
    #[serde(default)]
    pub backdrop_motion: BackdropMotion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DashboardUi {
    #[default]
    // Older configs may say "classic", "paper" or "blades"; all load as Metro.
    #[serde(alias = "classic", alias = "paper", alias = "blades")]
    Metro,
    Ps5,
    Orbit,
    Float,
    Gnome,
    River,
    Cinematic,
    Circular,
    Googlebook,
}

impl DashboardUi {
    /// Every UI this build can show, in picker order.
    pub const ALL: &'static [DashboardUi] = &[
        DashboardUi::Metro,
        DashboardUi::Ps5,
        DashboardUi::Orbit,
        DashboardUi::Float,
        DashboardUi::Gnome,
        DashboardUi::River,
        DashboardUi::Cinematic,
        DashboardUi::Circular,
        DashboardUi::Googlebook,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Metro => "metro",
            Self::Ps5 => "ps5",
            Self::Orbit => "orbit",
            Self::Float => "float",
            Self::Gnome => "gnome",
            Self::River => "river",
            Self::Cinematic => "cinematic",
            Self::Circular => "circular",
            Self::Googlebook => "googlebook",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Metro => "Metro",
            Self::Ps5 => "PS5",
            Self::Orbit => "Orbit",
            Self::Float => "Float",
            Self::Gnome => "GNOME",
            Self::River => "River",
            Self::Cinematic => "Cinematic",
            Self::Circular => "Circular",
            Self::Googlebook => "Googlebook",
        }
    }

    pub fn sub(self) -> &'static str {
        match self {
            Self::Metro => "Pivots · live tiles",
            Self::Ps5 => "Header tabs · app row",
            Self::Orbit => "Pill nav · dials · rings",
            Self::Float => "Panels · Now Bar · pill nav",
            Self::Gnome => "Workspaces · dash · windows",
            Self::River => "Timeline · Now point",
            Self::Cinematic => "Backdrops · Title cards",
            Self::Circular => "Edge dial · Rings",
            Self::Googlebook => "Rail · Expressive shapes",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Metro => "Big thin headings, square live tiles and one accent colour.",
            Self::Ps5 => "Full-screen art, a row of apps and cards along the bottom.",
            Self::Orbit => "Round everything: dials, rings and a floating pill nav.",
            Self::Float => "Graphite panels, Now Bar capsules and a frosted bottom pill nav.",
            Self::Gnome => "Each section is a workspace: a dash on the left, workspace thumbnails on the right, tiled windows in between.",
            Self::River => "Your evening as one line through time; everything sits where it happens.",
            Self::Cinematic => "Full-screen backdrops with big film-title type laid over them; no panels or tiles.",
            Self::Circular => "A big dial at the edge of the screen turns through the sections; lists run along arcs and rings.",
            Self::Googlebook => "A Material-style rail with rounded tonal cards, expressive shapes and wavy progress lines.",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "metro" | "classic" | "paper" | "blades" => Self::Metro,
            "ps5" => Self::Ps5,
            "orbit" => Self::Orbit,
            "float" => Self::Float,
            "gnome" => Self::Gnome,
            "river" => Self::River,
            "cinematic" => Self::Cinematic,
            "circular" => Self::Circular,
            "googlebook" => Self::Googlebook,
            other => {
                if !other.is_empty() {
                    tracing::warn!(dashboard_ui = %other, "unknown dashboard_ui; falling back to metro");
                }
                Self::Metro
            }
        }
    }

    /// Settings cycle order.
    pub fn next(self) -> Self {
        match self {
            Self::Metro => Self::Ps5,
            Self::Ps5 => Self::Orbit,
            Self::Orbit => Self::Float,
            Self::Float => Self::Gnome,
            Self::Gnome => Self::River,
            Self::River => Self::Cinematic,
            Self::Cinematic => Self::Circular,
            Self::Circular => Self::Googlebook,
            Self::Googlebook => Self::Metro,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Metro => "Metro · pivots · live tiles",
            Self::Ps5 => "PS5 · header tabs · app row",
            Self::Orbit => "Orbit · pill nav · dials · rings",
            Self::Float => "Float · panels · Now Bar · pill nav",
            Self::Gnome => "GNOME · workspaces · dash · windows",
            Self::River => "River · timeline · Now point",
            Self::Cinematic => "Cinematic · backdrops · title cards",
            Self::Circular => "Circular · edge dial · rings",
            Self::Googlebook => "Googlebook · rail · expressive shapes",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RiverAccent {
    #[default]
    Amber,
    Teal,
    Violet,
    Rose,
}

impl RiverAccent {
    pub const ALL: &'static [RiverAccent] = &[Self::Amber, Self::Teal, Self::Violet, Self::Rose];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Amber => "amber",
            Self::Teal => "teal",
            Self::Violet => "violet",
            Self::Rose => "rose",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Amber => "Amber",
            Self::Teal => "Teal",
            Self::Violet => "Violet",
            Self::Rose => "Rose",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "teal" => Self::Teal,
            "violet" => Self::Violet,
            "rose" => Self::Rose,
            _ => Self::Amber,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Amber => Self::Teal,
            Self::Teal => Self::Violet,
            Self::Violet => Self::Rose,
            Self::Rose => Self::Amber,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MetroAccent {
    #[default]
    Blue,
    Lime,
    Orange,
    Pink,
}

impl MetroAccent {
    pub const ALL: &'static [MetroAccent] = &[Self::Blue, Self::Lime, Self::Orange, Self::Pink];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Blue => "blue",
            Self::Lime => "lime",
            Self::Orange => "orange",
            Self::Pink => "pink",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "lime" => Self::Lime,
            "orange" => Self::Orange,
            "pink" => Self::Pink,
            _ => Self::Blue,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CinematicAccent {
    #[default]
    Amber,
    Teal,
    Red,
    Violet,
}

impl CinematicAccent {
    pub const ALL: &'static [CinematicAccent] = &[Self::Amber, Self::Teal, Self::Red, Self::Violet];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Amber => "amber",
            Self::Teal => "teal",
            Self::Red => "red",
            Self::Violet => "violet",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Amber => "Amber",
            Self::Teal => "Teal",
            Self::Red => "Red",
            Self::Violet => "Violet",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "teal" => Self::Teal,
            "red" => Self::Red,
            "violet" => Self::Violet,
            _ => Self::Amber,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Amber => Self::Teal,
            Self::Teal => Self::Red,
            Self::Red => Self::Violet,
            Self::Violet => Self::Amber,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CircularAccent {
    #[default]
    Mint,
    Amber,
    Sky,
    Rose,
}

impl CircularAccent {
    pub const ALL: &'static [CircularAccent] = &[Self::Mint, Self::Amber, Self::Sky, Self::Rose];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mint => "mint",
            Self::Amber => "amber",
            Self::Sky => "sky",
            Self::Rose => "rose",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mint => "Mint",
            Self::Amber => "Amber",
            Self::Sky => "Sky",
            Self::Rose => "Rose",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "amber" => Self::Amber,
            "sky" => Self::Sky,
            "rose" => Self::Rose,
            _ => Self::Mint,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Mint => Self::Amber,
            Self::Amber => Self::Sky,
            Self::Sky => Self::Rose,
            Self::Rose => Self::Mint,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GooglebookAccent {
    #[default]
    Teal,
    Coral,
    Lavender,
    Sand,
}

impl GooglebookAccent {
    pub const ALL: &'static [GooglebookAccent] = &[Self::Teal, Self::Coral, Self::Lavender, Self::Sand];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Teal => "teal",
            Self::Coral => "coral",
            Self::Lavender => "lavender",
            Self::Sand => "sand",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Teal => "Teal",
            Self::Coral => "Coral",
            Self::Lavender => "Lavender",
            Self::Sand => "Sand",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "coral" => Self::Coral,
            "lavender" => Self::Lavender,
            "sand" => Self::Sand,
            _ => Self::Teal,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Teal => Self::Coral,
            Self::Coral => Self::Lavender,
            Self::Lavender => Self::Sand,
            Self::Sand => Self::Teal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackdropMotion {
    Off,
    #[default]
    Gentle,
    Lively,
}

impl BackdropMotion {
    pub const ALL: &'static [BackdropMotion] = &[Self::Off, Self::Gentle, Self::Lively];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Gentle => "gentle",
            Self::Lively => "lively",
        }
    }

    pub fn as_int(self) -> i32 {
        match self {
            Self::Off => 0,
            Self::Gentle => 1,
            Self::Lively => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Gentle => "Gentle",
            Self::Lively => "Lively",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "off" => Self::Off,
            "lively" => Self::Lively,
            _ => Self::Gentle,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Gentle,
            Self::Gentle => Self::Lively,
            Self::Lively => Self::Off,
        }
    }
}

fn default_night_start() -> String {
    "22:00".into()
}

fn default_night_end() -> String {
    "07:00".into()
}

impl DisplayConfig {
    /// True when `night_mode` is enabled and `now` falls inside `[night_start, night_end)`.
    pub fn is_night_now(&self, now: chrono::NaiveTime) -> bool {
        if !self.night_mode {
            return false;
        }
        let Ok(start) = chrono::NaiveTime::parse_from_str(&self.night_start, "%H:%M") else {
            return false;
        };
        let Ok(end) = chrono::NaiveTime::parse_from_str(&self.night_end, "%H:%M") else {
            return false;
        };
        if start <= end {
            now >= start && now < end
        } else {
            now >= start || now < end
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Units {
    Fahrenheit,
    Celsius,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockFormat {
    #[serde(rename = "24h")]
    H24,
    #[serde(rename = "12h")]
    H12,
}

/// Laptop window colours. The TV always stays dark.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeMode {
    #[serde(alias = "system")]
    FollowSystem,
    #[default]
    Dark,
    /// Deep plum dark theme.
    Aubergine,
    /// University of Kansas (Crimson & Blue) dark theme.
    #[serde(alias = "ku-light")]
    Ku,
    /// Warm grey light theme.
    Stone,
    /// Cool blue-grey light theme.
    Mist,
}

impl ThemeMode {
    pub fn is_light(self) -> bool {
        matches!(self, Self::Stone | Self::Mist)
    }

    /// Resolve `FollowSystem` into a concrete theme given the desktop preference.
    pub fn resolve(self, system_dark: bool) -> Self {
        match self {
            Self::FollowSystem => {
                if system_dark {
                    Self::Dark
                } else {
                    Self::Stone
                }
            }
            other => other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    pub units: Units,
    pub clock: ClockFormat,
    /// Show seconds on the clocks.
    pub seconds: bool,
    /// Laptop theme, switched from the dashboard header.
    pub theme: ThemeMode,
    /// Name shown for the location, e.g. "Chicago, Illinois, United States".
    pub location: String,
    pub latitude: f64,
    pub longitude: f64,
    /// IANA zone name, e.g. `America/Chicago`. Empty or invalid → system local time.
    pub timezone: String,
    /// Remembered Browse all sort for TV Series (`"title_asc"` | `"title_desc"` | `"recent"`).
    #[serde(default = "default_browse_sort")]
    pub browse_sort_tv: String,
    /// Remembered Browse all sort for Movies (`"title_asc"` | `"title_desc"` | `"recent"`).
    #[serde(default = "default_browse_sort")]
    pub browse_sort_movies: String,
}

fn default_browse_sort() -> String {
    "title_asc".into()
}

impl GeneralConfig {
    /// Parsed timezone, or `None` to fall back to the system's local time.
    pub fn tz(&self) -> Option<chrono_tz::Tz> {
        if self.timezone.is_empty() {
            return None;
        }
        match self.timezone.parse() {
            Ok(tz) => Some(tz),
            Err(_) => {
                tracing::warn!(timezone = %self.timezone, "unknown timezone; using system local time");
                None
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlexConfig {
    pub enabled: bool,
    /// Filled after PIN sign-in and server discovery.
    pub server_url: String,
    /// Generated UUID, sent as `X-Plex-Client-Identifier`.
    pub client_id: String,
    /// plex.tv base URL. Only written to the file when overridden (tests).
    #[serde(skip_serializing_if = "is_default_plex_account_url")]
    pub account_url: String,
}

pub const DEFAULT_PLEX_ACCOUNT_URL: &str = "https://plex.tv";

fn is_default_plex_account_url(url: &String) -> bool {
    url == DEFAULT_PLEX_ACCOUNT_URL
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct JellyfinConfig {
    pub enabled: bool,
    pub server_url: String,
    /// Filled after sign-in.
    pub user_id: String,
    /// Generated UUID, sent as `DeviceId` in the Authorization header.
    pub device_id: String,
}

impl Default for JellyfinConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            server_url: "http://republic-city:8096".into(),
            user_id: String::new(),
            device_id: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TautulliConfig {
    /// Tautulli base URL (used for Popular on Republic City).
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BrowserConfig {
    pub binary: String,
    /// Dedicated profile directory; `~` is expanded with [`expand_home`].
    pub profile_dir: String,
    /// Run Chrome through XWayland so it can be placed on the TV. Native Wayland
    /// windows can't choose their output, so GNOME opens them on the focused display.
    pub use_xwayland: bool,
    /// Override where the browser window opens, as "X,Y" in desktop coordinates.
    /// Empty = the TV output's position, as reported at startup.
    pub window_position: String,
}

impl BrowserConfig {
    /// Parsed `window_position` override.
    pub fn position_override(&self) -> Option<(i32, i32)> {
        let (x, y) = self.window_position.split_once(',')?;
        Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerConfig {
    pub mpv: String,
}

/// TV-only hub state persisted in `config.toml` (`[tv]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TvConfig {
    /// Recently opened streaming services, newest first (up to 12).
    pub recent: Vec<RecentService>,
    /// Quick switch apps (service ids), in order. Empty = Automatic (most recent first).
    pub quick_switch: Vec<String>,
    /// Key that opens the Quick switch overlay while watching (a `KeyboardEvent.key` value).
    pub quick_switch_key: String,
}

impl Default for TvConfig {
    fn default() -> Self {
        Self {
            recent: Vec::new(),
            quick_switch: Vec::new(),
            quick_switch_key: "F9".into(),
        }
    }
}

/// Sleep timer settings (`[sleep]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SleepConfig {
    /// Preset durations in minutes for picker tiles 1–6.
    pub presets: Vec<i64>,
    /// Default preset (minutes) focused when the timer is off and there is no last-used value.
    pub default: i64,
    /// Focus the last-used preset next time the picker opens.
    pub remember_last: bool,
    /// Warning duration before sleep (`"30s"`, `"60s"`, `"2m"`).
    pub warn_before: String,
    /// Extension added by "Keep watching" (`"30m"`).
    pub extend_by: String,
    /// Audio fade-out duration before stopping mpv (`"20s"`).
    pub fade: String,
}

impl Default for SleepConfig {
    fn default() -> Self {
        Self {
            presets: vec![15, 30, 45, 60, 90, 120],
            default: 60,
            remember_last: true,
            warn_before: "60s".into(),
            extend_by: "30m".into(),
            fade: "20s".into(),
        }
    }
}

impl SleepConfig {
    /// Parse a short human duration like `"30s"`, `"60s"`, `"2m"`, `"30m"`, `"1h"` into seconds.
    pub fn parse_duration_secs(raw: &str) -> Option<i64> {
        let s = raw.trim();
        if s.is_empty() {
            return None;
        }
        if let Some(n) = s.strip_suffix('s') {
            n.trim().parse::<i64>().ok().filter(|&v| v > 0)
        } else if let Some(n) = s.strip_suffix('m') {
            n.trim().parse::<i64>().ok().filter(|&v| v > 0).map(|v| v * 60)
        } else if let Some(n) = s.strip_suffix('h') {
            n.trim().parse::<i64>().ok().filter(|&v| v > 0).map(|v| v * 3600)
        } else {
            s.parse::<i64>().ok().filter(|&v| v > 0)
        }
    }

    pub fn warn_secs(&self) -> i64 {
        Self::parse_duration_secs(&self.warn_before).unwrap_or(60)
    }

    pub fn extend_minutes(&self) -> i64 {
        (Self::parse_duration_secs(&self.extend_by).unwrap_or(30 * 60) / 60).max(1)
    }

    pub fn fade_duration(&self) -> std::time::Duration {
        let secs = Self::parse_duration_secs(&self.fade).unwrap_or(20).max(0) as u64;
        std::time::Duration::from_secs(secs)
    }
}

/// First-run setup (`[setup]`). `done` is set when setup finishes, or silently for an
/// install that was already signed in to Plex before setup existed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SetupConfig {
    pub done: bool,
    /// Steps you chose "Do this later" on, by id (`plex`, `location`, …).
    pub skipped: Vec<String>,
}

/// What to do about first-run setup at startup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupDecision {
    Show,
    Skip,
    /// Installed before setup existed: don't show it, just record it as done.
    MarkDone,
}

/// Whether to show first-run setup. `config_existed`: config.toml was on disk before
/// this run. `has_plex_token`: the keyring holds `plex_token`.
pub fn needs_setup(config_existed: bool, setup: &SetupConfig, has_plex_token: bool) -> SetupDecision {
    match (config_existed, setup.done, has_plex_token) {
        (false, _, _) => SetupDecision::Show,
        (true, true, _) => SetupDecision::Skip,
        (true, false, true) => SetupDecision::MarkDone,
        (true, false, false) => SetupDecision::Show,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartupConfig {
    /// `"on"` | `"off"`
    pub intro: String,
    /// Longest the logo waits for first Home data (seconds).
    pub max_hold_secs: u64,
}

impl StartupConfig {
    pub fn intro_on(&self) -> bool {
        !self.intro.trim().eq_ignore_ascii_case("off")
    }
}

impl Default for StartupConfig {
    fn default() -> Self {
        Self {
            intro: "on".into(),
            max_hold_secs: 6,
        }
    }
}

/// The TV screensaver: SmartClock's clock screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreensaverConfig {
    /// `digital` | `chronograph` | `split-flap` | `tape`
    pub clock_face: String,
    /// Opacity of the black overlay during night-mode hours, 0.0–0.9.
    pub night_dim: f32,
}

impl ScreensaverConfig {
    /// Face ids and display names, in picker order.
    pub const FACES: [(&'static str, &'static str); 7] = [
        ("now-showing", "Now showing"),
        ("guess", "Guess the movie"),
        ("stack", "Stack"),
        ("bounce", "Bounce"),
        ("redacted", "Redacted"),
        ("first", "Which came first?"),
        ("thread", "Common thread"),
    ];

    /// The saved face, or `now-showing` if it isn't one we know.
    pub fn face(&self) -> &str {
        Self::FACES.iter().map(|(id, _)| *id).find(|id| *id == self.clock_face).unwrap_or("now-showing")
    }

    pub fn face_label(&self) -> &'static str {
        Self::FACES.iter().find(|(id, _)| *id == self.face()).map(|(_, name)| *name).unwrap_or("Now showing")
    }

    pub fn dim(&self) -> f32 {
        if self.night_dim.is_finite() { self.night_dim.clamp(0.0, 0.9) } else { 0.65 }
    }
}

impl Default for ScreensaverConfig {
    fn default() -> Self {
        Self { clock_face: "now-showing".into(), night_dim: 0.65 }
    }
}

/// SQL Server connection for the Sports / Competitions tab. Password lives in the keyring.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EventsConfig {
    pub host: String,
    pub port: u16,
    pub database: String,
    pub user: String,
    pub trust_cert: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SportsConfig {
    /// Show the Sports tab in the TV nav bar (Settings › Sports).
    pub show_tab: bool,
}

impl Default for SportsConfig {
    fn default() -> Self {
        Self { show_tab: false }
    }
}

/// News and sports ticker over full-screen video (`[ticker]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TickerConfig {
    /// "off" | "streaming" | "plex" | "both"
    pub show_over: String,
    /// `[[streaming]]` site names the ticker never shows over.
    pub skip_apps: Vec<String>,
    pub scores: bool,
    /// Any of: "news", "kansas-city", "topics", "sports", "entertainment", "tech" (in this order).
    pub sections: Vec<String>,
    /// 3, 6, 12 or 24.
    pub max_age_hours: u32,
    /// "slow" | "normal" | "fast"
    pub speed: String,
    /// MyNewsFeed profile name whose topics feed "Your topics". Empty = off.
    pub topics_profile: String,
    /// `SportsScoreboard.League` values whose games come first when not all fit in one loop.
    /// config.toml only; not in Settings.
    pub lead_leagues: Vec<String>,
    /// `KeyboardEvent.key` value that toggles the ticker while watching.
    pub key: String,
    /// "float" (concept D, the floating bar) | "strip" (concept B, a band under a shrunk picture).
    /// Anything else means "float".
    pub style: String,
}

impl TickerConfig {
    /// The Strip style: a band under the picture, which shrinks to make room.
    pub fn is_strip(&self) -> bool {
        self.style == "strip"
    }

    /// Switch between Float and Strip (an unknown value counts as Float).
    pub fn flip_style(&mut self) {
        self.style = if self.is_strip() { "float" } else { "strip" }.into();
    }

    /// Every section, in Settings order.
    pub const SECTIONS: [&'static str; 6] = ["news", "kansas-city", "topics", "sports", "entertainment", "tech"];

    /// Crawl speed in px/s at 1080p.
    pub fn speed_px(&self) -> f32 {
        match self.speed.as_str() {
            "slow" => 80.0,
            "fast" => 170.0,
            _ => 120.0,
        }
    }

    /// `max_age_hours`, clamped to the choices Settings offers (3–24).
    pub fn max_age(&self) -> u32 {
        self.max_age_hours.clamp(3, 24)
    }
}

impl Default for TickerConfig {
    fn default() -> Self {
        Self {
            show_over: "both".into(),
            skip_apps: vec!["Google Meet".into(), "YouTube Music".into()],
            scores: true,
            sections: ["news", "kansas-city", "sports", "entertainment"].map(String::from).to_vec(),
            max_age_hours: 6,
            speed: "normal".into(),
            topics_profile: String::new(),
            lead_leagues: vec!["college-football".into(), "mens-college-basketball".into()],
            key: "F8".into(),
            style: "float".into(),
        }
    }
}

impl Default for EventsConfig {
    fn default() -> Self {
        Self {
            host: "192.168.1.100".into(),
            port: 1433,
            database: "WebScraper".into(),
            user: "mynewspaper_web".into(),
            trust_cert: true,
        }
    }
}

/// A recently opened streaming service entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentService {
    pub id: String,
    pub at: i64,
}

/// A Watch on TV tile. Array order in the config = tile order.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StreamingSite {
    pub name: String,
    /// Start page, opened full screen on the TV.
    pub url: String,
    /// Optional search page; `{title}` is replaced with the URL-encoded title
    /// (used by Where to watch).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search_url: Option<String>,
    /// TMDB watch-provider IDs this site counts as (Where to watch).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tmdb_providers: Vec<u32>,
    /// Hidden from the dashboard; still counts as one of your services.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// Tile logo to use instead of TMDB's: a PNG, JPEG or WebP file (`~/` allowed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
    /// Logo box sizing (`"wide"` or `"glyph"`, default `"glyph"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo_box: Option<String>,
    /// Hold the sleep timer while this site is open (e.g. Google Meet).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hold_sleep_timer: bool,
}

impl StreamingSite {
    /// Check a site before saving it. `others` are the other sites (for unique names).
    pub fn validate(&self, others: &[&StreamingSite]) -> std::result::Result<(), String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("Give the tile a name.".into());
        }
        if others.iter().any(|o| o.name.trim().eq_ignore_ascii_case(name)) {
            return Err(format!("There's already a site called {name}."));
        }
        let web = |u: &str| u.starts_with("https://") || u.starts_with("http://");
        if !web(self.url.trim()) {
            return Err("The start page must be a web address (https://…).".into());
        }
        if let Some(search) = self.search_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            if !web(search) {
                return Err("The search page must be a web address (https://…).".into());
            }
            if !search.contains("{title}") {
                return Err("Put {title} in the search page where the title goes.".into());
            }
        }
        Ok(())
    }

    /// Where to open a title: the search page with `{title}` filled in, else the start page.
    pub fn open_url(&self, title: &str) -> String {
        match self.search_url.as_deref() {
            Some(tpl) if tpl.contains("{title}") => tpl.replace("{title}", &encode_component(title)),
            _ => self.url.clone(),
        }
    }

    /// Host of the start page, e.g. `www.netflix.com`.
    pub fn domain(&self) -> Option<&str> {
        let rest = self.url.split_once("://")?.1;
        let host = rest.split(['/', '?', '#']).next()?;
        (!host.is_empty()).then_some(host)
    }
}

/// Percent-encode everything but unreserved characters (RFC 3986).
pub fn encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

impl Default for Config {
    fn default() -> Self {
        Self {
            display: DisplayConfig::default(),
            general: GeneralConfig::default(),
            plex: PlexConfig::default(),
            jellyfin: JellyfinConfig::default(),
            tautulli: TautulliConfig::default(),
            events: EventsConfig::default(),
            browser: BrowserConfig::default(),
            player: PlayerConfig::default(),
            tv: TvConfig::default(),
            sleep: SleepConfig::default(),
            sports: SportsConfig::default(),
            ticker: TickerConfig::default(),
            startup: StartupConfig::default(),
            weather_alerts: WeatherAlertsConfig::default(),
            screensaver: ScreensaverConfig::default(),
            setup: SetupConfig::default(),
            my_dashboard: MyDashboardConfig::default(),
            email: EmailConfig::default(),
            streaming: default_streaming_sites(),
        }
    }
}

/// National Weather Service severe-weather alerts (`[weather_alerts]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherAlertsConfig {
    pub enabled: bool,
    /// Email or URL for the NWS User-Agent (they ask for one). Empty is allowed.
    pub contact: String,
    /// Events that take over the screen and pause playback.
    pub takeover: Vec<String>,
}

impl Default for WeatherAlertsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            contact: String::new(),
            takeover: vec![
                "Tornado Warning".into(),
                "Severe Thunderstorm Warning".into(),
                "Flash Flood Warning".into(),
                "Extreme Wind Warning".into(),
                "Hurricane Warning".into(),
                "Tsunami Warning".into(),
            ],
        }
    }
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            tv_output: "HDMI-A-1".into(),
            laptop_output: "eDP-1".into(),
            layout: LayoutSetting::Tv,
            switch_while_running: true,
            night_mode: false,
            night_start: default_night_start(),
            night_end: default_night_end(),
            dashboard_ui: DashboardUi::Metro,
            metro_accent: MetroAccent::Blue,
            river_accent: RiverAccent::Amber,
            cinematic_accent: CinematicAccent::Amber,
            circular_accent: CircularAccent::Mint,
            googlebook_accent: GooglebookAccent::Teal,
            backdrop_motion: BackdropMotion::Gentle,
        }
    }
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            units: Units::Fahrenheit,
            clock: ClockFormat::H24,
            seconds: false,
            theme: ThemeMode::Dark,
            location: String::new(),
            latitude: 0.0,
            longitude: 0.0,
            timezone: "America/Chicago".into(),
            browse_sort_tv: default_browse_sort(),
            browse_sort_movies: default_browse_sort(),
        }
    }
}

impl Default for PlexConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            server_url: String::new(),
            client_id: String::new(),
            account_url: DEFAULT_PLEX_ACCOUNT_URL.into(),
        }
    }
}

impl Default for BrowserConfig {
    fn default() -> Self {
        Self {
            // Any Chromium-based browser with Widevine works (Brave, Chrome, Edge, Vivaldi).
            // `auto` picks Edge then Chrome on Windows (never Brave), and on Linux probes PATH for
            // brave-browser, brave, brave-origin, Chrome, Edge, or Vivaldi.
            binary: "auto".into(),
            profile_dir: if cfg!(windows) { "~/AppData/Local/tvdash/browser" } else { "~/.local/share/tvdash/browser" }
                .into(),
            use_xwayland: cfg!(target_os = "linux"),
            window_position: String::new(),
        }
    }
}

impl Default for PlayerConfig {
    fn default() -> Self {
        Self { mpv: "mpv".into() }
    }
}

fn default_streaming_sites() -> Vec<StreamingSite> {
    [
        ("YouTube TV", "https://tv.youtube.com", false),
        ("YouTube", "https://www.youtube.com", false),
        ("Disney+", "https://www.disneyplus.com", false),
        ("Hulu", "https://www.hulu.com", false),
        ("Apple TV", "https://tv.apple.com", false),
        ("Netflix", "https://www.netflix.com", false),
        ("Fandango at Home", "https://athome.fandango.com", false),
        ("Prime Video", "https://www.primevideo.com", false),
        ("YouTube Music", "https://music.youtube.com", false),
        ("Tubi", "https://tubitv.com", false),
        ("Crunchyroll", "https://www.crunchyroll.com", false),
        ("Google Meet", "https://meet.google.com", true),
    ]
    .into_iter()
    .map(|(name, url, hold)| StreamingSite {
        name: name.into(),
        url: url.into(),
        hold_sleep_timer: hold,
        ..Default::default()
    })
    .collect()
}

const HEADER: &str = "\
# tvdash configuration.
# Plex, TMDB and Tautulli tokens are kept in GNOME Keyring, not here.
# Output names: run tvdash once and check the log for \"available monitor\" lines.

";

/// A config plus where it came from.
#[derive(Debug, Clone)]
pub struct LoadedConfig {
    pub config: Config,
    pub path: PathBuf,
    /// True when no config existed and a default one was written.
    pub created: bool,
}

/// `~/.config/tvdash/config.toml` (respects `XDG_CONFIG_HOME`).
pub fn default_path() -> Result<PathBuf> {
    let dirs = directories::ProjectDirs::from("", "", crate::APP_NAME).ok_or(ConfigError::NoConfigDir)?;
    Ok(dirs.config_dir().join("config.toml"))
}

impl Config {
    /// Load the config from the default path, creating it on first run.
    pub fn load_or_create() -> Result<LoadedConfig> {
        Self::load_or_create_at(&default_path()?)
    }

    /// Load the config at `path`, creating it with defaults if missing, and
    /// filling in generated client/device IDs that are still empty.
    pub fn load_or_create_at(path: &Path) -> Result<LoadedConfig> {
        let (mut config, created) = match fs::read_to_string(path) {
            Ok(text) => {
                let config =
                    toml::from_str(&text).map_err(|source| ConfigError::Parse { path: path.to_owned(), source })?;
                (config, false)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (Config::default(), true),
            Err(source) => {
                return Err(ConfigError::Read { path: path.to_owned(), source });
            }
        };

        let ids_added = config.ensure_ids();
        if created || ids_added {
            config.save_to(path)?;
        }

        Ok(LoadedConfig { config, path: path.to_owned(), created })
    }

    /// Generate the Plex client ID and Jellyfin device ID if missing.
    /// Returns true if anything changed.
    pub fn ensure_ids(&mut self) -> bool {
        let mut changed = false;
        for id in [&mut self.plex.client_id, &mut self.jellyfin.device_id] {
            if id.trim().is_empty() {
                *id = uuid::Uuid::new_v4().to_string();
                changed = true;
            }
        }
        changed
    }

    /// Re-read the config at `path`, apply `change`, and save it. Re-reading
    /// first keeps hand edits made while the app was running.
    pub fn update_at(path: &Path, change: impl FnOnce(&mut Config)) -> Result<Config> {
        let mut config = Self::load_or_create_at(path)?.config;
        change(&mut config);
        config.save_to(path)?;
        Ok(config)
    }

    /// Write the config atomically (temp file + rename).
    pub fn save_to(&self, path: &Path) -> Result<()> {
        let body = toml::to_string_pretty(self)?;
        let write_err = |source| ConfigError::Write { path: path.to_owned(), source };
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(write_err)?;
        }
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, format!("{HEADER}{body}")).map_err(write_err)?;
        fs::rename(&tmp, path).map_err(write_err)?;
        Ok(())
    }
}

/// Expand a leading `~` or `~/` to the user's home directory.
pub fn expand_home(path: &str) -> PathBuf {
    let home = || directories::BaseDirs::new().map(|b| b.home_dir().to_owned());
    let expanded =
        if path == "~" { home() } else { path.strip_prefix("~/").and_then(|rest| home().map(|h| h.join(rest))) };
    let expanded = expanded.unwrap_or_else(|| PathBuf::from(path));
    // Config paths are written with `/`; give Windows programs native separators.
    #[cfg(windows)]
    let expanded = PathBuf::from(expanded.to_string_lossy().replace('/', "\\"));
    expanded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_decision() {
        let d = SetupConfig::default();
        let done = SetupConfig { done: true, ..Default::default() };
        assert_eq!(needs_setup(false, &d, false), SetupDecision::Show);
        assert_eq!(needs_setup(false, &done, true), SetupDecision::Show);
        assert_eq!(needs_setup(true, &done, false), SetupDecision::Skip);
        assert_eq!(needs_setup(true, &d, true), SetupDecision::MarkDone);
        assert_eq!(needs_setup(true, &d, false), SetupDecision::Show);
        let toml = toml::to_string(&Config::default()).unwrap();
        assert!(toml.contains("[setup]"), "{toml}");
        assert!(toml.find("[setup]") < toml.find("[[streaming]]"), "{toml}");
    }

    fn temp_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tvdash-test-{}-{name}", uuid::Uuid::new_v4()));
        dir.join("config.toml")
    }

    #[test]
    fn creates_default_config_with_ids() {
        let path = temp_path("create");
        let loaded = Config::load_or_create_at(&path).unwrap();
        assert!(loaded.created);
        assert!(path.exists());
        assert!(!loaded.config.plex.client_id.is_empty());
        assert_eq!(loaded.config.streaming.len(), 12);

        // Second load reads the same file and keeps the same IDs.
        let again = Config::load_or_create_at(&path).unwrap();
        assert!(!again.created);
        assert_eq!(again.config, loaded.config);
        fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn partial_config_fills_defaults() {
        let path = temp_path("partial");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "[display]\ntv_output = \"HDMI-A-2\"\n").unwrap();
        let loaded = Config::load_or_create_at(&path).unwrap();
        assert_eq!(loaded.config.display.tv_output, "HDMI-A-2");
        assert_eq!(loaded.config.display.laptop_output, "eDP-1");
        assert_eq!(loaded.config.general.clock, ClockFormat::H24);
        assert!(!loaded.config.plex.client_id.is_empty());
        fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn old_sections_are_ignored() {
        let path = temp_path("old");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "[calendar]\nenabled = true\n\n[homelab]\nportainer_url = \"x\"\n").unwrap();
        assert!(Config::load_or_create_at(&path).is_ok());
        fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn old_sports_alerts_table_is_ignored() {
        // Sports alerts were removed in 1.12; configs that still have [sports.alerts] must load.
        let c: Config = toml::from_str(
            "[sports]\nshow_tab = true\n\n[sports.alerts]\nenabled = true\nsoon_minutes = 15\nfinal = true\nduring_video = \"hold\"\n",
        )
        .unwrap();
        assert!(c.sports.show_tab);
    }

    #[test]
    fn ticker_defaults_and_partial_table() {
        let c: Config = toml::from_str("").unwrap();
        assert_eq!(c.ticker, TickerConfig::default());
        assert_eq!(c.ticker.show_over, "both");
        assert!(c.ticker.topics_profile.is_empty());
        let c: Config = toml::from_str("[ticker]\nspeed = \"fast\"\nmax_age_hours = 100\n").unwrap();
        assert_eq!(c.ticker.speed_px(), 170.0);
        assert_eq!(c.ticker.max_age(), 24);
        assert_eq!(c.ticker.key, "F8");
        assert_eq!(c.ticker.lead_leagues, ["college-football", "mens-college-basketball"]);
    }

    #[test]
    fn ticker_style() {
        // Default is Float (today's bar); configs from before v2 load as Float.
        let c: Config = toml::from_str("[ticker]\nspeed = \"fast\"\n").unwrap();
        assert_eq!(c.ticker.style, "float");
        assert!(!c.ticker.is_strip());
        let c: Config = toml::from_str("[ticker]\nstyle = \"strip\"\n").unwrap();
        assert!(c.ticker.is_strip());
        // Unknown values fall back to Float, and flipping from one gives Strip.
        let mut t: TickerConfig = toml::from_str("style = \"banner\"\n").unwrap();
        assert!(!t.is_strip());
        t.flip_style();
        assert_eq!(t.style, "strip");
        t.flip_style();
        assert_eq!(t.style, "float");
    }

    #[test]
    fn streaming_site_fields() {
        // v1 entries load; new fields stay out of the file until used.
        let c: Config = toml::from_str("[[streaming]]\nname = \"Hulu\"\nurl = \"https://www.hulu.com\"\n").unwrap();
        assert_eq!(
            c.streaming[0],
            StreamingSite { name: "Hulu".into(), url: "https://www.hulu.com".into(), ..Default::default() }
        );
        let text = toml::to_string_pretty(&c).unwrap();
        assert!(!text.contains("hidden") && !text.contains("tmdb_providers") && !text.contains("search_url"));

        let mut s = c.streaming[0].clone();
        s.search_url = Some("https://www.hulu.com/search?q={title}".into());
        s.tmdb_providers = vec![15];
        s.hidden = true;
        assert_eq!(s.open_url("Rick & Morty"), "https://www.hulu.com/search?q=Rick%20%26%20Morty");
        assert_eq!(s.domain(), Some("www.hulu.com"));
        let back: StreamingSite = toml::from_str(&toml::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);

        let netflix = StreamingSite { name: "netflix".into(), ..s.clone() };
        assert!(s.validate(&[]).is_ok());
        assert!(s.validate(&[&netflix]).is_ok());
        let dup = StreamingSite { name: "HULU".into(), ..s.clone() };
        assert!(s.validate(&[&dup]).unwrap_err().contains("already"));
        let bad = StreamingSite { search_url: Some("https://x.com/search".into()), ..s.clone() };
        assert!(bad.validate(&[]).unwrap_err().contains("{title}"));
        let bad = StreamingSite { url: "hulu.com".into(), ..s };
        assert!(bad.validate(&[]).is_err());
    }

    #[test]
    fn round_trips_through_toml() {
        let mut c = Config::default();
        c.ensure_ids();
        let text = toml::to_string_pretty(&c).unwrap();
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(c, back);
    }

    #[test]
    fn timezone_parses() {
        assert!(GeneralConfig::default().tz().is_some());
        let bad = GeneralConfig { timezone: "Not/AZone".into(), ..Default::default() };
        assert!(bad.tz().is_none());
    }

    #[test]
    fn browser_position_override() {
        let mut b = BrowserConfig::default();
        assert_eq!(b.position_override(), None);
        b.window_position = " 1920, 0 ".into();
        assert_eq!(b.position_override(), Some((1920, 0)));
        b.window_position = "nope".into();
        assert_eq!(b.position_override(), None);
    }

    #[test]
    fn expands_home() {
        let p = expand_home("~/.local/share/tvdash/browser");
        assert!(!p.starts_with("~"));
        assert_eq!(expand_home("/abs/path"), PathBuf::from("/abs/path"));
    }

    #[test]
    fn night_mode_window() {
        let mut d = DisplayConfig::default();
        let t = |h, m| chrono::NaiveTime::from_hms_opt(h, m, 0).unwrap();
        assert!(!d.is_night_now(t(23, 0)), "disabled by default");
        d.night_mode = true;
        // Overnight window: 22:00..07:00
        assert!(d.is_night_now(t(22, 0)));
        assert!(d.is_night_now(t(2, 30)));
        assert!(!d.is_night_now(t(7, 0)));
        assert!(!d.is_night_now(t(15, 0)));
        // Same-day window: 01:00..05:00
        d.night_start = "01:00".into();
        d.night_end = "05:00".into();
        assert!(d.is_night_now(t(3, 0)));
        assert!(!d.is_night_now(t(23, 0)));
    }

    #[test]
    fn dashboard_ui_orbit_round_trips_and_cycles() {
        assert_eq!(DashboardUi::parse("orbit"), DashboardUi::Orbit);
        assert_eq!(DashboardUi::Orbit.as_str(), "orbit");
        assert_eq!(DashboardUi::Metro.next(), DashboardUi::Ps5);
        assert_eq!(DashboardUi::Ps5.next(), DashboardUi::Orbit);
        assert_eq!(DashboardUi::Orbit.next(), DashboardUi::Float);
        assert_eq!(DashboardUi::Float.next(), DashboardUi::Gnome);
        assert_eq!(DashboardUi::Gnome.next(), DashboardUi::River);
        assert_eq!(DashboardUi::River.next(), DashboardUi::Cinematic);
        assert_eq!(DashboardUi::Cinematic.next(), DashboardUi::Circular);
        assert_eq!(DashboardUi::Circular.next(), DashboardUi::Googlebook);
        assert_eq!(DashboardUi::Googlebook.next(), DashboardUi::Metro);
        assert_eq!(DashboardUi::parse("float"), DashboardUi::Float);
        assert_eq!(DashboardUi::parse("paper"), DashboardUi::Metro);
        assert_eq!(DashboardUi::parse("blades"), DashboardUi::Metro);
        assert_eq!(DashboardUi::parse("gnome"), DashboardUi::Gnome);
        assert_eq!(DashboardUi::Gnome.as_str(), "gnome");
        assert_eq!(DashboardUi::parse("river"), DashboardUi::River);
        assert_eq!(DashboardUi::River.as_str(), "river");
        assert_eq!(DashboardUi::parse("cinematic"), DashboardUi::Cinematic);
        assert_eq!(DashboardUi::Cinematic.as_str(), "cinematic");
        assert_eq!(DashboardUi::parse("circular"), DashboardUi::Circular);
        assert_eq!(DashboardUi::Circular.as_str(), "circular");
        assert_eq!(DashboardUi::parse("googlebook"), DashboardUi::Googlebook);
        assert_eq!(DashboardUi::Googlebook.as_str(), "googlebook");
        assert_eq!(DashboardUi::parse("classic"), DashboardUi::Metro);

        for ui in [DashboardUi::Metro, DashboardUi::Ps5, DashboardUi::Gnome, DashboardUi::River, DashboardUi::Cinematic, DashboardUi::Circular, DashboardUi::Googlebook] {
            let mut c = Config::default();
            c.display.dashboard_ui = ui;
            let text = toml::to_string_pretty(&c).unwrap();
            let back: Config = toml::from_str(&text).unwrap();
            assert_eq!(back.display.dashboard_ui, ui);
        }

        // GooglebookAccent round-trips and falls back to teal.
        assert_eq!(GooglebookAccent::parse("coral"), GooglebookAccent::Coral);
        assert_eq!(GooglebookAccent::parse("lavender"), GooglebookAccent::Lavender);
        assert_eq!(GooglebookAccent::parse("sand"), GooglebookAccent::Sand);
        assert_eq!(GooglebookAccent::parse("unknown"), GooglebookAccent::Teal);
        assert_eq!(GooglebookAccent::Teal.next().next().next().next(), GooglebookAccent::Teal);

        // RiverAccent round-trips and falls back to amber.
        assert_eq!(RiverAccent::parse("teal"), RiverAccent::Teal);
        assert_eq!(RiverAccent::parse("violet"), RiverAccent::Violet);
        assert_eq!(RiverAccent::parse("rose"), RiverAccent::Rose);
        assert_eq!(RiverAccent::parse("unknown"), RiverAccent::Amber);
        assert_eq!(RiverAccent::Amber.next().next().next().next(), RiverAccent::Amber);

        // A pre-1.15 config file still loads, as Metro.
        let old: Config = toml::from_str("[display]\ndashboard_ui = \"classic\"\n").unwrap();
        assert_eq!(old.display.dashboard_ui, DashboardUi::Metro);
    }

    #[test]
    fn dashboard_ui_all_has_no_duplicates_and_round_trips() {
        assert!(DashboardUi::ALL.contains(&DashboardUi::Metro));
        for (i, &a) in DashboardUi::ALL.iter().enumerate() {
            assert_eq!(DashboardUi::parse(a.as_str()), a);
            for &b in &DashboardUi::ALL[i + 1..] {
                assert_ne!(a, b);
            }
        }
        assert_eq!(DashboardUi::parse("unknown-ui"), DashboardUi::Metro);

        // next() visits every variant once, then comes back to Metro.
        let mut seen = vec![DashboardUi::Metro];
        let mut ui = DashboardUi::Metro.next();
        while ui != DashboardUi::Metro {
            assert!(!seen.contains(&ui));
            seen.push(ui);
            ui = ui.next();
        }
        assert_eq!(seen.len(), DashboardUi::ALL.len());
    }

    #[test]
    fn screensaver_face_falls_back_to_now_showing() {
        let mut s = ScreensaverConfig::default();
        assert_eq!((s.face(), s.face_label()), ("now-showing", "Now showing"));
        s.clock_face = "stack".into();
        assert_eq!((s.face(), s.face_label()), ("stack", "Stack"));
        for old in ["digital", "chronograph", "split-flap", "tape", "car-dash", "sundial", "dot-matrix"] {
            s.clock_face = old.into();
            assert_eq!((s.face(), s.face_label()), ("now-showing", "Now showing"), "old id {old}");
        }
        for (id, label) in [
            ("redacted", "Redacted"),
            ("first", "Which came first?"),
            ("thread", "Common thread"),
        ] {
            s.clock_face = id.into();
            assert_eq!((s.face(), s.face_label()), (id, label));
        }
        s.dim();
        assert_eq!(s.dim(), 0.65);
        s.night_dim = 3.0;
        assert_eq!(s.dim(), 0.9);
        let toml = toml::to_string(&Config::default()).unwrap();
        assert!(toml.contains("[screensaver]"), "{toml}");
    }

    #[test]
    fn my_dashboard_config_round_trips() {
        let mut c = Config::default();
        c.my_dashboard.url = "https://fedora.tail1234.ts.net".into();
        let text = toml::to_string_pretty(&c).unwrap();
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(back.my_dashboard.url, "https://fedora.tail1234.ts.net");
    }

    #[test]
    fn email_config_defaults_round_trip_and_redacts() {
        let mut c = Config::default();
        assert_eq!(c.email.smtp_host, "smtp.gmail.com");
        assert_eq!(c.email.smtp_port, 587);
        assert!(c.email.leaf_alerts);
        assert!(!c.email.is_configured());

        c.email.username = "sender@example.com".into();
        c.email.password = "app-password".into();
        c.email.to = "me@example.org".into();
        assert!(c.email.is_configured());
        assert_eq!(c.email.sender(), "sender@example.com");
        c.email.from = "Alerts <alerts@example.com>".into();
        assert_eq!(c.email.sender(), "Alerts <alerts@example.com>");

        let text = toml::to_string_pretty(&c).unwrap();
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(back.email, c.email);
        assert!(!format!("{:?}", c.email).contains("app-password"));

        // A config file without [email] still loads with the defaults.
        let partial: Config = toml::from_str("[my_dashboard]\nurl = \"\"\n").unwrap();
        assert_eq!(partial.email, EmailConfig::default());
    }

    #[test]
    fn removed_deck_paper_blades_config_loads_as_tv_and_metro() {
        let old: Config = toml::from_str(
            "[display]\nlayout = \"deck\"\ndeck_ui_output = \"eDP-1\"\ndashboard_ui = \"paper\"\n",
        )
        .unwrap();
        assert_eq!(old.display.layout, LayoutSetting::Tv);
        assert_eq!(old.display.dashboard_ui, DashboardUi::Metro);

        let blades: Config = toml::from_str(
            "[display]\nlayout = \"auto\"\ndashboard_ui = \"blades\"\n",
        )
        .unwrap();
        assert_eq!(blades.display.layout, LayoutSetting::Tv);
        assert_eq!(blades.display.dashboard_ui, DashboardUi::Metro);
    }
}
