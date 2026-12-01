//! First-run scan: what tvdash can find by itself before asking anything.
//!
//! Every check runs at the same time with its own timeout and reports as soon as it
//! finishes, so the step rail ticks off live. The scan never changes the system.

use std::{
    collections::HashMap,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use tracing::{debug, info, warn};
use tvdash_core::{Config, SecretKey, config::ClockFormat, config::Units, models::Place, secrets};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StepId {
    Screens,
    Players,
    Plex,
    Remote,
    Location,
    Units,
    Streaming,
    Extras,
    Look,
}

impl StepId {
    /// Rail order. Look is always last.
    pub const ORDER: [StepId; 9] = [
        StepId::Screens,
        StepId::Players,
        StepId::Plex,
        StepId::Remote,
        StepId::Location,
        StepId::Units,
        StepId::Streaming,
        StepId::Extras,
        StepId::Look,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Screens => "screens",
            Self::Players => "players",
            Self::Plex => "plex",
            Self::Remote => "remote",
            Self::Location => "location",
            Self::Units => "units",
            Self::Streaming => "streaming",
            Self::Extras => "extras",
            Self::Look => "look",
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        Self::ORDER.into_iter().find(|s| s.id() == id)
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Screens => "Screens",
            Self::Players => "Players",
            Self::Plex => "Plex",
            Self::Remote => "Remote",
            Self::Location => "Location",
            Self::Units => "Units and clock",
            Self::Streaming => "Streaming apps",
            Self::Extras => "Extras",
            Self::Look => "Pick your dashboard",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepStatus {
    Checking,
    /// Set up already; the text says what was found ("TV only · HDMI-A-1").
    Found(String),
    /// tvdash needs an answer ("Republic City found · sign in needed").
    NeedsYou(String),
    /// Not required; shown grey ("Sign in when you open each").
    Optional(String),
    /// You chose "Do this later".
    Skipped,
}

impl StepStatus {
    pub fn text(&self) -> &str {
        match self {
            Self::Checking => "Checking…",
            Self::Found(t) | Self::NeedsYou(t) | Self::Optional(t) => t,
            Self::Skipped => "Skipped · set up later in Settings",
        }
    }
}

/// One result from the scan.
#[derive(Debug, Clone)]
pub enum Finding {
    Status(StepId, StepStatus),
    /// The live line on the scan page ("Checking your remote…").
    Activity(&'static str),
    /// Location guessed from the time zone (Location step confirms it).
    GuessedPlace(Place),
    /// A Plex server answered GDM on the LAN (before sign-in).
    PlexServer(String),
    /// Active outputs and the one that looks like the TV.
    Outputs { all: Vec<String>, tv: Option<String>, height: Option<i32> },
    /// Players detail for the Players page.
    Players { mpv_ok: bool, browser_ok: bool, browser: String },
    /// Extras detail for the Extras page: (name, set up).
    ExtrasDetail(Vec<(&'static str, bool)>),
    /// Every check has reported.
    Done,
}

/// Which step Continue opens next: the first `NeedsYou` after `from` in `ORDER`
/// (from the start when `from` is `None`), else `Look`.
pub fn next_step(statuses: &HashMap<StepId, StepStatus>, from: Option<StepId>) -> StepId {
    let start = from.and_then(|f| StepId::ORDER.iter().position(|s| *s == f)).map_or(0, |i| i + 1);
    StepId::ORDER[start.min(StepId::ORDER.len())..]
        .iter()
        .copied()
        .find(|s| *s != StepId::Look && matches!(statuses.get(s), Some(StepStatus::NeedsYou(_))))
        .unwrap_or(StepId::Look)
}

/// `America/Chicago` → `Chicago`, `America/New_York` → `New York`. `UTC` and `Etc/*` → none.
pub fn tz_city(zone: &str) -> Option<String> {
    let mut parts = zone.split('/');
    let area = parts.next()?;
    let city = parts.last()?;
    if area == "Etc" || city.is_empty() {
        return None;
    }
    Some(city.replace('_', " "))
}

/// Output name for on-screen text (Windows names look like `\\.\DISPLAY1`).
pub fn pretty_output(name: &str) -> &str {
    name.trim_start_matches(r"\\.\")
}

/// "Chicago, Illinois, United States" → "Chicago, Illinois".
pub fn short_place(label: &str) -> String {
    label.split(", ").take(2).collect::<Vec<_>>().join(", ")
}

/// A Plex server that answered GDM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GdmServer {
    pub name: String,
    pub id: String,
    pub port: u16,
}

/// Parse one GDM reply (HTTP-style header lines).
pub fn parse_gdm_reply(text: &str) -> Option<GdmServer> {
    let mut name = None;
    let mut id = String::new();
    let mut port = 32400;
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        let v = v.trim();
        match k.trim().to_ascii_lowercase().as_str() {
            "name" => name = Some(v.to_owned()),
            "resource-identifier" => id = v.to_owned(),
            "port" => port = v.parse().unwrap_or(32400),
            _ => {}
        }
    }
    Some(GdmServer { name: name.filter(|n| !n.is_empty())?, id, port })
}

/// Plex servers on the LAN via GDM. Name and address only; no token needed.
pub async fn gdm_discover(wait: Duration) -> Vec<(GdmServer, SocketAddr)> {
    let Ok(sock) = tokio::net::UdpSocket::bind("0.0.0.0:0").await else {
        return Vec::new();
    };
    let _ = sock.set_broadcast(true);
    let msg = b"M-SEARCH * HTTP/1.1\r\n\r\n";
    for target in ["239.0.0.250:32414", "255.255.255.255:32414"] {
        if let Err(e) = sock.send_to(msg, target).await {
            debug!(%target, error = %e, "GDM send failed");
        }
    }
    let mut found: Vec<(GdmServer, SocketAddr)> = Vec::new();
    let deadline = tokio::time::Instant::now() + wait;
    let mut buf = [0u8; 2048];
    while let Ok(Ok((n, from))) = tokio::time::timeout_at(deadline, sock.recv_from(&mut buf)).await {
        if let Some(server) = parse_gdm_reply(&String::from_utf8_lossy(&buf[..n]))
            && !found.iter().any(|(s, _)| (!s.id.is_empty() && s.id == server.id) || s.name == server.name)
        {
            found.push((server, from));
        }
    }
    found
}

/// A program on `PATH` (or an absolute path, or next to tvdash.exe).
pub fn find_program(name: &str) -> Option<PathBuf> {
    let p = Path::new(name);
    if p.is_absolute() {
        return p.is_file().then(|| p.to_path_buf());
    }
    let exts: &[&str] = if cfg!(windows) && p.extension().is_none() { &["exe", ""] } else { &[""] };
    let beside_exe = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    let path_dirs = std::env::var_os("PATH").map(|v| std::env::split_paths(&v).collect::<Vec<_>>()).unwrap_or_default();
    beside_exe.into_iter().chain(path_dirs).find_map(|dir| {
        exts.iter().map(|ext| dir.join(name).with_extension(ext)).find(|c| c.is_file())
    })
}

fn units_text(cfg: &Config) -> String {
    let t = match cfg.general.units {
        Units::Fahrenheit => "°F",
        Units::Celsius => "°C",
    };
    let c = match cfg.general.clock {
        ClockFormat::H12 => "12-hour",
        ClockFormat::H24 => "24-hour",
    };
    format!("{t} · {c}")
}

fn http() -> reqwest::Client {
    reqwest::Client::builder().timeout(Duration::from_secs(4)).build().unwrap_or_default()
}

/// Run every check. `report` is called from runtime threads as results arrive.
pub fn spawn_scan(rt: &tokio::runtime::Handle, cfg: Config, report: impl Fn(Finding) + Send + Sync + 'static) {
    let report: Arc<dyn Fn(Finding) + Send + Sync> = Arc::new(report);
    let cfg = Arc::new(cfg);
    report(Finding::Status(StepId::Units, StepStatus::Found(units_text(&cfg))));
    report(Finding::Status(StepId::Streaming, StepStatus::Optional("Sign in when you open each".into())));
    report(Finding::Status(StepId::Look, StepStatus::NeedsYou("Always asked · last step".into())));

    type Check = fn(Arc<Config>, Arc<dyn Fn(Finding) + Send + Sync>) -> futures_util::future::BoxFuture<'static, ()>;
    let checks: [(StepId, u64, Check, &'static str); 6] = [
        (StepId::Screens, 2, |c, r| Box::pin(check_screens(c, r)), "Looking at your screens…"),
        (StepId::Players, 2, |c, r| Box::pin(check_players(c, r)), "Looking for mpv and the browser…"),
        (StepId::Plex, 5, |c, r| Box::pin(check_plex(c, r)), "Looking for Plex on your network…"),
        (StepId::Remote, 2, |c, r| Box::pin(check_remote(c, r)), "Checking your remote…"),
        (StepId::Location, 5, |c, r| Box::pin(check_location(c, r)), "Working out where you are…"),
        (StepId::Extras, 5, |c, r| Box::pin(check_extras(c, r)), "Checking the extras…"),
    ];
    let remaining = Arc::new(std::sync::atomic::AtomicUsize::new(checks.len()));
    for (id, secs, check, line) in checks {
        let (cfg, report, remaining) = (cfg.clone(), report.clone(), remaining.clone());
        rt.spawn(async move {
            report(Finding::Activity(line));
            if tokio::time::timeout(Duration::from_secs(secs), check(cfg, report.clone())).await.is_err() {
                warn!(step = id.id(), secs, "setup check timed out");
                let status = if id == StepId::Extras {
                    StepStatus::Optional("Sports, Tautulli, search · in Settings".into())
                } else {
                    StepStatus::NeedsYou("Couldn't check · timed out".into())
                };
                report(Finding::Status(id, status));
            }
            if remaining.fetch_sub(1, std::sync::atomic::Ordering::SeqCst) == 1 {
                info!("setup scan finished");
                report(Finding::Done);
            }
        });
    }
}

type Report = Arc<dyn Fn(Finding) + Send + Sync>;

async fn check_screens(cfg: Arc<Config>, report: Report) {
    let state = crate::displays::startup_display_state().await;
    let Some((outputs, heights)) = state else {
        report(Finding::Status(StepId::Screens, StepStatus::NeedsYou("Couldn't list the screens".into())));
        return;
    };
    let external: Vec<&String> = outputs.iter().filter(|o| !tvdash_core::layout::is_internal(o)).collect();
    let configured = outputs.iter().find(|o| !cfg.display.tv_output.is_empty() && **o == cfg.display.tv_output);
    let tv = configured.or(if external.len() == 1 { Some(external[0]) } else { None }).cloned();
    let height = tv.as_ref().and_then(|t| heights.get(t).copied());
    report(Finding::Outputs { all: outputs.clone(), tv: tv.clone(), height });
    let status = match (&tv, external.len()) {
        (Some(name), _) => {
            let only = if outputs.len() == 1 { "TV only" } else { "TV" };
            let res = height.map(|h| format!(" · {h}p")).unwrap_or_default();
            StepStatus::Found(format!("{only} · {}{res}", pretty_output(name)))
        }
        (None, 0) => StepStatus::NeedsYou("No TV found · laptop screen only".into()),
        (None, n) => StepStatus::NeedsYou(format!("{n} screens · which one is the TV?")),
    };
    report(Finding::Status(StepId::Screens, status));
}

async fn check_players(cfg: Arc<Config>, report: Report) {
    let (finding, status) = players_now(&cfg);
    report(finding);
    report(Finding::Status(StepId::Players, status));
}

/// Look for mpv and the streaming browser now (cheap: file checks only).
pub fn players_now(cfg: &Config) -> (Finding, StepStatus) {
    let browser = tvdash_player::browser::resolve_binary(
        &cfg.browser.binary,
        &tvdash_core::config::expand_home(&cfg.browser.profile_dir),
    );
    let mpv_ok = find_program(&cfg.player.mpv).is_some();
    let browser_ok = find_program(&browser).is_some();
    let name = browser_name(&browser);
    let status = match (mpv_ok, browser_ok) {
        (true, true) => StepStatus::Found(format!("mpv and {name}")),
        (false, true) => StepStatus::NeedsYou("mpv isn't installed".into()),
        (true, false) => StepStatus::NeedsYou(format!("{name} isn't installed")),
        (false, false) => StepStatus::NeedsYou(format!("mpv and {name} aren't installed")),
    };
    (Finding::Players { mpv_ok, browser_ok, browser: name.to_owned() }, status)
}

/// User-facing name of the streaming browser ("Edge", "Brave", …).
pub fn browser_name(binary: &str) -> &'static str {
    tvdash_player::browser::display_name(binary)
}

async fn check_plex(cfg: Arc<Config>, report: Report) {
    let token = tokio::task::spawn_blocking(|| secrets::get(SecretKey::PlexToken).ok().flatten())
        .await
        .ok()
        .flatten();
    if let Some(token) = token
        && !cfg.plex.server_url.is_empty()
    {
        let url = format!("{}/", cfg.plex.server_url.trim_end_matches('/'));
        let resp = http()
            .get(&url)
            .header("Accept", "application/json")
            .header("X-Plex-Token", token)
            .header("X-Plex-Client-Identifier", cfg.plex.client_id.as_str())
            .send()
            .await;
        match resp {
            Ok(r) if r.status().is_success() => {
                let name = r
                    .json::<serde_json::Value>()
                    .await
                    .ok()
                    .and_then(|v| v["MediaContainer"]["friendlyName"].as_str().map(str::to_owned))
                    .unwrap_or_else(|| "Plex server".into());
                report(Finding::PlexServer(name.clone()));
                report(Finding::Status(StepId::Plex, StepStatus::Found(format!("Signed in · {name}"))));
                return;
            }
            Ok(r) if r.status().as_u16() == 401 => {
                report(Finding::Status(StepId::Plex, StepStatus::NeedsYou("Sign-in expired · sign in again".into())));
                return;
            }
            other => debug!(?other, "Plex server didn't answer during setup scan"),
        }
    }
    let servers = gdm_discover(Duration::from_secs(2)).await;
    let status = match servers.first() {
        Some((s, addr)) => {
            info!(server = %s.name, %addr, "Plex server found with GDM");
            report(Finding::PlexServer(s.name.clone()));
            StepStatus::NeedsYou(format!("{} found · sign in needed", s.name))
        }
        None => StepStatus::NeedsYou("Sign in needed".into()),
    };
    report(Finding::Status(StepId::Plex, status));
}

async fn check_remote(_cfg: Arc<Config>, report: Report) {
    let status = if cfg!(windows) {
        StepStatus::Found("F12 · built in".into())
    } else {
        match super::f12::installed().await {
            Some(true) => StepStatus::Found("F12 shortcut installed".into()),
            Some(false) => StepStatus::NeedsYou("F12 shortcut not set up".into()),
            None => StepStatus::NeedsYou("Couldn't read GNOME shortcuts".into()),
        }
    };
    report(Finding::Status(StepId::Remote, status));
}

/// The system's IANA time zone (`[general] timezone` wins when set).
pub fn system_zone(cfg: &Config) -> Option<String> {
    if !cfg.general.timezone.is_empty() {
        return Some(cfg.general.timezone.clone());
    }
    iana_time_zone::get_timezone().ok()
}

async fn check_location(cfg: Arc<Config>, report: Report) {
    let g = &cfg.general;
    if g.latitude != 0.0 || g.longitude != 0.0 {
        let label = if g.location.is_empty() { format!("{:.2}, {:.2}", g.latitude, g.longitude) } else { short_place(&g.location) };
        report(Finding::Status(StepId::Location, StepStatus::Found(label)));
        return;
    }
    let guess = match system_zone(&cfg).as_deref().and_then(tz_city) {
        Some(city) => {
            tvdash_widgets::weather::geocode(&http(), tvdash_widgets::weather::GEOCODING_BASE, &city)
                .await
                .ok()
                .and_then(|v| v.into_iter().next())
        }
        None => None,
    };
    let status = match guess {
        Some(place) => {
            let text = format!("Guessed · {}", short_place(&place.label));
            report(Finding::GuessedPlace(place));
            StepStatus::NeedsYou(text)
        }
        None => StepStatus::NeedsYou("Not set".into()),
    };
    report(Finding::Status(StepId::Location, status));
}

async fn check_extras(cfg: Arc<Config>, report: Report) {
    let keys = tokio::task::spawn_blocking(|| {
        (
            secrets::get(SecretKey::TmdbToken).ok().flatten().is_some(),
            secrets::get(SecretKey::TautulliApiKey).ok().flatten().is_some(),
        )
    })
    .await
    .unwrap_or((false, false));
    let mut have = Vec::new();
    if !cfg.events.host.is_empty() {
        have.push("Sports database");
    }
    if !cfg.tautulli.url.is_empty() && keys.1 {
        have.push("Tautulli");
    }
    if keys.0 {
        have.push("Where to watch");
    }
    report(Finding::ExtrasDetail(vec![
        ("Sports database", !cfg.events.host.is_empty()),
        ("Tautulli", !cfg.tautulli.url.is_empty() && keys.1),
        ("Where to watch", keys.0),
    ]));
    let status = if have.is_empty() {
        StepStatus::Optional("Sports, Tautulli, search · in Settings".into())
    } else {
        StepStatus::Found(have.join(" · "))
    };
    report(Finding::Status(StepId::Extras, status));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(StepId, StepStatus)]) -> HashMap<StepId, StepStatus> {
        pairs.iter().cloned().collect()
    }

    #[test]
    fn next_step_all_found_is_look() {
        let m: HashMap<_, _> = StepId::ORDER.iter().map(|s| (*s, StepStatus::Found(String::new()))).collect();
        assert_eq!(next_step(&m, None), StepId::Look);
    }

    #[test]
    fn next_step_skips_found_optional_skipped() {
        let need = || StepStatus::NeedsYou(String::new());
        let m = map(&[
            (StepId::Screens, StepStatus::Found(String::new())),
            (StepId::Players, StepStatus::Skipped),
            (StepId::Plex, need()),
            (StepId::Remote, StepStatus::Optional(String::new())),
            (StepId::Location, need()),
            (StepId::Look, need()),
        ]);
        assert_eq!(next_step(&m, None), StepId::Plex);
        assert_eq!(next_step(&m, Some(StepId::Plex)), StepId::Location);
        assert_eq!(next_step(&m, Some(StepId::Location)), StepId::Look);
        assert_eq!(next_step(&m, Some(StepId::Look)), StepId::Look);
    }

    #[test]
    fn time_zone_to_city() {
        assert_eq!(tz_city("America/Chicago").as_deref(), Some("Chicago"));
        assert_eq!(tz_city("America/Indiana/Indianapolis").as_deref(), Some("Indianapolis"));
        assert_eq!(tz_city("America/New_York").as_deref(), Some("New York"));
        assert_eq!(tz_city("UTC"), None);
        assert_eq!(tz_city("Etc/UTC"), None);
        assert_eq!(short_place("Chicago, Illinois, United States"), "Chicago, Illinois");
        assert_eq!(pretty_output(r"\\.\DISPLAY1"), "DISPLAY1");
        assert_eq!(pretty_output("HDMI-A-1"), "HDMI-A-1");
    }

    #[test]
    fn gdm_reply() {
        let reply = "HTTP/1.0 200 OK\r\nContent-Type: plex/media-server\r\nResource-Identifier: 0123abcd\r\n\
                     Name: Republic City\r\nPort: 32400\r\nUpdated-At: 1700000000\r\nVersion: 1.41.0\r\n\r\n";
        assert_eq!(
            parse_gdm_reply(reply),
            Some(GdmServer { name: "Republic City".into(), id: "0123abcd".into(), port: 32400 })
        );
        assert_eq!(parse_gdm_reply("HTTP/1.0 200 OK\r\n\r\n"), None);
    }
}
