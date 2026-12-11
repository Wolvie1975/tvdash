//! tvdash: laptop control dashboard + TV playback window, one process.

// Windows release builds are GUI apps (no console window); see `attach_console`.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod apps;
mod brand;
mod bridge;
mod browse_rotation;
mod callbacks;
mod car_dash;
mod clock;
mod clock_face;
mod controller;
mod deck_nav;
mod displays;
mod float;
mod focus;
mod format;
mod gamepad;
mod leaf;
mod home_cmd;
mod hotkey;
mod idle_suggestions;
mod image_cache;
mod instance;
mod intro;
mod layout;
mod intro_math;
mod movie;
mod orbit;
mod paper;
mod portal;
mod ps5;
mod recent;
mod scoreboard_view;
mod setup;
mod shell_tv;
mod sleep;
mod ticker;
mod tint;
mod tv_nav;
mod up_next;
mod video;
mod watch;
mod watch_ui;
mod whats_on;

use std::{sync::Arc, time::Duration};

use anyhow::{Context, bail};
use slint::{CloseRequestResponse, ComponentHandle};
use tokio::sync::mpsc;
use tracing::{info, warn};
use tvdash_core::{AppEvent, Command, Config, SecretKey, secrets};

slint::include_modules!();

const USAGE: &str = "\
Usage: tvdash [OPTIONS]

Options:
  --windowed        Don't go full screen (development on a single display)
  --layout tv|dual  Override [display] layout for this run
  --setup           Show first-run setup for this run (it's off otherwise)
  --home            Tell the running tvdash to go Home (stops what's on the TV);
                    bind it to a GNOME keyboard shortcut
  --sleep [ARG]     Control the sleep timer: MINUTES (1-480), end, now, off, or status (default)
  --ticker [ARG]    Ticker over the video: toggle, show, hide (until the video ends), or status (default)
  --weather-test K  Inject a weather alert: takeover, card, advisory, or clear
  --email-test      Send one test email with the [email] settings in config.toml, and exit
  --check-keyring   Test GNOME Keyring read/write, list which secrets are set, and exit
  --set-secret KEY  Read a value from stdin and store it in the keyring, e.g.
                    tvdash --set-secret tmdb_api_key
  --clear-secret KEY  Remove a secret from the keyring
                    KEY: plex_token, tmdb_api_key, tautulli_api_key, events_sql_password
  -h, --help        Show this help

Logging: set RUST_LOG (default: info), e.g. RUST_LOG=tvdash=debug";

#[derive(Debug, Default)]
struct Args {
    windowed: bool,
    setup: bool,
    home: bool,
    sleep: Option<String>,
    ticker: Option<String>,
    weather_test: Option<String>,
    layout: Option<tvdash_core::config::Layout>,
    check_keyring: bool,
    email_test: bool,
    set_secret: Option<SecretKey>,
    clear_secret: Option<SecretKey>,
}

fn secret_arg(value: Option<String>) -> anyhow::Result<SecretKey> {
    let name = value.ok_or_else(|| anyhow::anyhow!("missing KEY\n\n{USAGE}"))?;
    SecretKey::parse(&name).ok_or_else(|| anyhow::anyhow!("unknown secret {name:?}\n\n{USAGE}"))
}

fn parse_args() -> anyhow::Result<Args> {
    let mut args = Args::default();
    let mut argv = std::env::args().skip(1).peekable();
    while let Some(arg) = argv.next() {
        match arg.as_str() {
            "--windowed" => args.windowed = true,
            "--setup" => args.setup = true,
            "--home" => args.home = true,
            "--sleep" => {
                let next = match argv.peek() {
                    Some(v) if !v.starts_with('-') => argv.next().unwrap(),
                    _ => "status".into(),
                };
                args.sleep = Some(next);
            }
            "--ticker" => {
                let next = match argv.peek() {
                    Some(v) if !v.starts_with('-') => argv.next().unwrap(),
                    _ => "status".into(),
                };
                if !matches!(next.as_str(), "toggle" | "show" | "hide" | "status") {
                    bail!("--ticker takes toggle, show, hide, or status\n\n{USAGE}");
                }
                args.ticker = Some(next);
            }
            "--weather-test" => {
                let kind = argv.next().unwrap_or_else(|| "takeover".into());
                if !matches!(kind.as_str(), "takeover" | "card" | "advisory" | "clear") {
                    bail!("--weather-test takes takeover, card, advisory, or clear\n\n{USAGE}");
                }
                args.weather_test = Some(kind);
            }
            "--layout" => {
                let v = argv.next().unwrap_or_default();
                args.layout = Some(
                    tvdash_core::config::Layout::parse(&v)
                        .ok_or_else(|| anyhow::anyhow!("--layout takes tv or dual\n\n{USAGE}"))?,
                );
            }
            "--check-keyring" => args.check_keyring = true,
            "--email-test" => args.email_test = true,
            "--set-secret" => args.set_secret = Some(secret_arg(argv.next())?),
            "--clear-secret" => args.clear_secret = Some(secret_arg(argv.next())?),
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other => bail!("unknown argument: {other}\n\n{USAGE}"),
        }
    }
    Ok(args)
}

/// `~/.local/state/tvdash/tvdash.log` (the previous run's is kept as `tvdash.log.1`).
pub fn log_path() -> Option<std::path::PathBuf> {
    let base = tvdash_core::state_base_dir()?;
    Some(base.join("tvdash").join("tvdash.log"))
}

/// The log file, once [`open_log_file`] has run. Until then file output is dropped.
static LOG_FILE: std::sync::OnceLock<std::sync::Mutex<std::fs::File>> = std::sync::OnceLock::new();

/// Writes to [`LOG_FILE`] if it's open; otherwise discards.
struct LogFile;

impl std::io::Write for LogFile {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match LOG_FILE.get() {
            Some(file) => file.lock().map_err(|_| std::io::Error::other("log file lock poisoned"))?.write(buf),
            None => Ok(buf.len()),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match LOG_FILE.get() {
            Some(file) => file.lock().map_err(|_| std::io::Error::other("log file lock poisoned"))?.flush(),
            None => Ok(()),
        }
    }
}

/// Log to stderr, and to the log file (shown in Settings › Diagnostics) once
/// [`open_log_file`] runs.
fn init_logging() {
    use tracing_subscriber::{EnvFilter, Layer, layer::SubscriberExt, util::SubscriberInitExt};
    let filter = || EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr).with_filter(filter()))
        .with(tracing_subscriber::fmt::layer().with_ansi(false).with_writer(|| LogFile).with_filter(filter()))
        .init();
}

/// Rotate the log (`tvdash.log` → `tvdash.log.1`) and start writing to a fresh one.
/// Only the instance that holds the lock calls this, so `tvdash --home` and a
/// second `tvdash` can't move the running app's log out from under it.
fn open_log_file() {
    let file = log_path().and_then(|path| {
        std::fs::create_dir_all(path.parent()?).ok()?;
        let _ = std::fs::rename(&path, path.with_extension("log.1"));
        std::fs::File::create(&path).ok()
    });
    if let Some(file) = file {
        let _ = LOG_FILE.set(std::sync::Mutex::new(file));
    }
}

/// Windows release builds have no console of their own; borrow the terminal's,
/// if started from one, so `tvdash --sleep status` and errors still print.
fn attach_console() {
    #[cfg(all(windows, not(debug_assertions)))]
    // SAFETY: plain Win32 call; fails harmlessly when there's no parent console.
    unsafe {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// `tvdash --email-test`: send one email with `[email]` from config.toml and report the result.
fn email_test() -> anyhow::Result<()> {
    let loaded = Config::load_or_create().context("loading config")?;
    let cfg = loaded.config.email;
    if !cfg.is_configured() {
        bail!(
            "email isn't set up: fill in username, password and to under [email] in {}",
            loaded.path.display()
        );
    }
    println!("Sending a test email from {} to {} via {}:{} …", cfg.sender(), cfg.to.trim(), cfg.smtp_host, cfg.smtp_port);
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    let subject = "tvdash: test email";
    let body = "This is a test from tvdash --email-test. Leaf alerts (5 minutes left, charge done) will arrive like this.\n\n— tvdash";
    runtime
        .block_on(tvdash_widgets::email::send(&cfg, subject, body))
        .map_err(|e| anyhow::anyhow!(e))?;
    println!("Sent. Check the inbox (and spam) of {}.", cfg.to.trim());
    if !cfg.leaf_alerts {
        println!("Note: leaf_alerts = false, so Leaf alerts won't be emailed until you set it to true.");
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    attach_console();
    init_logging();

    let args = parse_args()?;
    if args.check_keyring {
        return check_keyring();
    }
    if args.email_test {
        return email_test();
    }
    if let Some(key) = args.set_secret {
        return set_secret(key);
    }
    if let Some(key) = args.clear_secret {
        secrets::delete(key)?;
        println!("{} removed from the keyring", key.as_str());
        return Ok(());
    }

    let socket = instance::socket_path();
    if args.home {
        return match instance::send(&socket, instance::Message::Home) {
            Ok(true) => Ok(()),
            Ok(false) => bail!("tvdash isn't running"),
            Err(e) => Err(e).context("talking to the running tvdash"),
        };
    }
    if let Some(arg) = args.sleep {
        return match instance::send_reply(&socket, instance::Message::Sleep(arg.clone())) {
            Ok(Some(reply)) => {
                if let Some(err) = reply.strip_prefix("error:") {
                    bail!("{}", err.trim());
                }
                if arg == "status" {
                    println!("{reply}");
                }
                Ok(())
            }
            Ok(None) => bail!("tvdash isn't running"),
            Err(e) => Err(e).context("talking to the running tvdash"),
        };
    }
    if let Some(arg) = args.ticker {
        return match instance::send_reply(&socket, instance::Message::Ticker(arg.clone())) {
            Ok(Some(reply)) => {
                if let Some(err) = reply.strip_prefix("error:") {
                    bail!("{}", err.trim());
                }
                println!("{reply}");
                Ok(())
            }
            Ok(None) => bail!("tvdash isn't running"),
            Err(e) => Err(e).context("talking to the running tvdash"),
        };
    }
    if let Some(kind) = args.weather_test {
        return match instance::send(&socket, instance::Message::WeatherTest(kind)) {
            Ok(true) => Ok(()),
            Ok(false) => bail!("tvdash isn't running"),
            Err(e) => Err(e).context("talking to the running tvdash"),
        };
    }
    if matches!(instance::send(&socket, instance::Message::Ping), Ok(true)) {
        println!("tvdash is already running.");
        return Ok(());
    }
    let Some(_lock) = instance::acquire_lock(Duration::from_secs(2)) else {
        println!("tvdash is already running.");
        return Ok(());
    };
    open_log_file();

    let loaded = Config::load_or_create().context("loading config")?;
    if loaded.created {
        info!(path = %loaded.path.display(), "created default config; edit it to set outputs and location");
    } else {
        info!(path = %loaded.path.display(), "loaded config");
    }
    let config = Arc::new(loaded.config.clone());

    // All network/IPC work runs here; the UI thread only receives finished data.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("tvdash-rt")
        .build()
        .context("starting tokio runtime")?;

    // Desktop OpenGL rather than GLES (Slint's default): mpv's hardware decoding (VAAPI)
    // needs it for video inside the window. Slint falls back if the driver says no.
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .require_opengl()
        .select()
        .context("selecting the Slint winit backend")?;

    let startup_state = runtime.block_on(displays::startup_display_state());
    let decision = match &startup_state {
        Some((outputs, _)) => {
            info!(?outputs, "active outputs at startup");
            crate::layout::decide_for_host(
                outputs,
                config.display.layout,
                &config.display,
            )
        }
        None => {
            let d = crate::layout::decide_for_host(
                &[],
                config.display.layout,
                &config.display,
            );
            // Without Mutter D-Bus we don't know yet; assume TV is connected until winit checks.
            tvdash_core::Decision { tv_connected: true, ..d }
        }
    };
    let layout = args.layout.unwrap_or(decision.layout);

    // Design units for TV-only are 1920x1080; scale 1440p/4K proportionally.
    if layout == tvdash_core::Layout::Tv && !args.windowed && std::env::var_os("SLINT_SCALE_FACTOR").is_none() {
        if let Some((_, heights)) = &startup_state {
            let h = heights
                .get(&config.display.tv_output)
                .copied()
                .or_else(|| {
                    heights
                        .iter()
                        .find(|(name, _)| *name != &config.display.laptop_output)
                        .map(|(_, &h)| h)
                })
                .or_else(|| heights.values().copied().max());
            if let Some(h) = h {
                if h > 0 {
                    let scale = h as f32 / 1080.0;
                    if (scale - 1.0).abs() > 0.01 {
                        info!(height = h, scale, "setting SLINT_SCALE_FACTOR for TV-only 1080p design units");
                        // SAFETY: called on the main thread before Slint creates any windows.
                        unsafe { std::env::set_var("SLINT_SCALE_FACTOR", format!("{scale:.3}")) };
                    }
                }
            }
        }
    }

    let tv = TvWindow::new()?;
    let laptop = LaptopWindow::new()?;

    let dashboard_ui = bridge::display::usable_ui(config.display.dashboard_ui);

    bridge::init(
        &laptop,
        bridge::UiConfig {
            tz: config.general.tz(),
            clock: config.general.clock,
            location: config.general.location.clone(),
            seconds: config.general.seconds,
            paths: [
                ("Log file", log_path()),
                ("Settings", Some(loaded.path.clone())),
                ("App state", tvdash_core::state::default_path()),
                ("Where to watch cache", tvdash_core::state::default_path().map(|p| p.with_file_name("cache.db"))),
            ]
            .into_iter()
            .filter_map(|(what, p)| Some(format!("{what}: {}", p?.display())))
            .collect(),
            units: config.general.units,
            theme: config.general.theme,
            layout_setting: config.display.layout,
            dashboard_ui,
            metro_accent: config.display.metro_accent,
            tv_connected: decision.tv_connected,
            sites: config.streaming.clone(),
            browse_sort_tv: config.general.browse_sort_tv.clone(),
            browse_sort_movies: config.general.browse_sort_movies.clone(),
        },
    );
    bridge::set_night_config(&laptop, config.display.clone());
    bridge::set_recent_services(&laptop, config.tv.recent.clone());
    laptop.global::<Setup>().set_jellyfin_url(config.jellyfin.server_url.as_str().into());

    // Background → UI events.
    let (event_tx, event_rx) = mpsc::unbounded_channel::<AppEvent>();
    runtime.spawn(bridge::forward(event_rx, laptop.as_weak(), tv.as_weak()));
    runtime.spawn(portal::watch_color_scheme(event_tx.clone()));

    // Header widgets (weather).
    let (general_tx, general_rx) = tokio::sync::watch::channel(config.general.clone());
    let _widgets = {
        let _rt = runtime.enter();
        tvdash_widgets::spawn(&config, tvdash_widgets::Endpoints::default(), event_tx.clone(), general_rx)
    };

    // UI → background commands, handled by the controller.
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<Command>();
    bridge::set_command_sender(cmd_tx.clone());
    let (mut controller, internal_rx) =
        controller::Controller::new((*config).clone(), loaded.path.clone(), args.windowed, event_tx.clone());
    controller.set_general_tx(general_tx);
    info!(?layout, tv_connected = decision.tv_connected, "screen layout");
    controller.set_layout(layout);
    // Video inside the window (TV-only layout) needs libmpv; without it mpv opens its own window.
    match tvdash_player::libmpv::load() {
        Ok(version) => {
            info!(version, "libmpv loaded: videos play inside the window");
            let slot = tvdash_player::libmpv::VideoSlot::new();
            video::install(&laptop, Some(&tv), slot.clone(), cmd_tx.clone());
            controller.set_video(slot);
        }
        Err(e) => warn!(error = %e, "videos play in mpv's own window (install mpv-libs for in-window video)"),
    }
    let (sleep_http_tx, sleep_http_rx) = tokio::sync::watch::channel(home_cmd::SleepHttpState::off());
    controller.set_sleep_tx(sleep_http_tx);
    let (quick_http_tx, quick_http_rx) = tokio::sync::watch::channel(home_cmd::QuickHttpState::default());
    controller.set_quick_tx(quick_http_tx);
    let (ticker_tx, ticker_rx) = tokio::sync::watch::channel(ticker::TickerFeed::default());
    let (preview_tx, preview_rx) = tokio::sync::watch::channel(ticker::TickerPreview::default());
    controller.set_ticker_tx(ticker_tx, preview_tx);
    runtime.spawn(bridge::ticker::forward(ticker_rx.clone(), preview_rx, laptop.as_weak()));
    let (weather_http_tx, weather_http_rx) = tokio::sync::watch::channel(home_cmd::WeatherHttpState::default());
    bridge::weather_alerts::set_channel(weather_http_tx);
    bridge::weather_alerts::set_takeover_list(config.weather_alerts.takeover.clone());
    bridge::weather_alerts::start_timer(laptop.as_weak());
    runtime.spawn(controller.run(cmd_rx, internal_rx));
    callbacks::wire(&laptop, cmd_tx.clone());
    let ticker_cmd = cmd_tx.clone();
    bridge::ticker::init_settings(&laptop, config.ticker.clone(), move |c| {
        let _ = ticker_cmd.send(c);
    });
    laptop.global::<SleepState>().set_warn_before(config.sleep.warn_before.clone().into());

    tv_nav::init(&laptop, layout);
    tv_nav::set_sports_visible(&laptop, config.sports.show_tab);

    // First-run setup: fresh installs (and `--setup`) see it instead of the dashboard.
    setup::init(&laptop, cmd_tx.clone(), runtime.handle().clone(), &config);
    let setup_decision = if args.setup {
        tvdash_core::config::SetupDecision::Show
    } else if !setup::ENABLED {
        tvdash_core::config::SetupDecision::Skip
    } else {
        match secrets::get(SecretKey::PlexToken) {
            Ok(token) => {
                let has_plex = token.is_some() || !config.plex.server_url.is_empty();
                tvdash_core::config::needs_setup(!loaded.created, &config.setup, has_plex)
            }
            // A locked or missing keyring says nothing about whether this is a new install.
            Err(e) => {
                warn!(error = %e, "keyring unavailable; not showing first-run setup this time");
                tvdash_core::config::SetupDecision::Skip
            }
        }
    };
    info!(?setup_decision, "first-run setup");
    if setup_decision == tvdash_core::config::SetupDecision::MarkDone {
        let _ = cmd_tx.send(Command::SetSetup(tvdash_core::config::SetupConfig {
            done: true,
            ..config.setup.clone()
        }));
    }
    let show_setup = setup_decision == tvdash_core::config::SetupDecision::Show;

    // `tvdash --home` / `tvdash --sleep` (and refusing a second copy).
    {
        let _rt = runtime.enter();
        let (tx, weak) = (cmd_tx.clone(), laptop.as_weak());
        let sleep_rx_sock = sleep_http_rx.clone();
        let ticker_rx_sock = ticker_rx.clone();
        let listening = instance::listen(socket.clone(), move |m| match m {
            instance::Message::Ping => None,
            instance::Message::Home => {
                go_home_from_key(&tx, weak.clone());
                None
            }
            instance::Message::Sleep(arg) => match arg.as_str() {
                "status" => {
                    let st = sleep_rx_sock.borrow();
                    if st.phase == "off" {
                        Some("Off".into())
                    } else if st.ends_at.is_empty() {
                        Some(st.label.clone())
                    } else {
                        Some(format!("{} · ends {}", st.label, st.ends_at))
                    }
                }
                "off" => {
                    let _ = tx.send(Command::SleepOff);
                    None
                }
                "now" => {
                    let _ = tx.send(Command::SleepNow);
                    None
                }
                "end" => {
                    if sleep_rx_sock.borrow().plex_playing {
                        let _ = tx.send(Command::SleepSetEndOfItem);
                        None
                    } else {
                        Some("error: end of item requires Plex playback".into())
                    }
                }
                other => match other.parse::<i64>() {
                    Ok(mins) if (1..=480).contains(&mins) => {
                        let _ = tx.send(Command::SleepSetMinutes(mins));
                        None
                    }
                    _ => Some(format!("error: invalid sleep argument {other:?} (use 1-480, end, now, off, status)")),
                },
            },
            instance::Message::Ticker(arg) => {
                let hidden = match arg.as_str() {
                    "toggle" => None,
                    "hide" => Some(true),
                    "show" => Some(false),
                    "status" => return Some(ticker_rx_sock.borrow().status.clone()),
                    other => return Some(format!("error: invalid ticker argument {other:?} (use toggle, show, hide, status)")),
                };
                let (now_hidden, active) = {
                    let feed = ticker_rx_sock.borrow();
                    (hidden.unwrap_or(!feed.hidden), feed.active)
                };
                let _ = tx.send(Command::TickerSetHidden(hidden));
                let what = if now_hidden { "Hidden until this video ends" } else { "Shown" };
                Some(if active { what.into() } else { format!("{what} (nothing the ticker covers is playing)") })
            }
            instance::Message::WeatherTest(kind) => {
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(l) = weak.upgrade() {
                        bridge::weather_alerts::inject_test(&l, &kind);
                    }
                });
                None
            }
        });
        if let Err(e) = listening {
            warn!(error = %e, "no instance socket; tvdash --home won't work");
        }
        // Windows: F12 does the same as `tvdash --home` (Linux uses a GNOME shortcut).
        let (tx, weak) = (cmd_tx.clone(), laptop.as_weak());
        hotkey::start(move || go_home_from_key(&tx, weak.clone()));
        // Game controllers drive the TV layout; Guide takes the same path as F12.
        if layout == tvdash_core::Layout::Tv && config.input.gamepad {
            let (tx, weak) = (cmd_tx.clone(), laptop.as_weak());
            gamepad::spawn(laptop.as_weak(), &config.input, move || go_home_from_key(&tx, weak.clone()));
        }
        home_cmd::serve_pill(
            home_cmd::PILL_PORT,
            cmd_tx.clone(),
            laptop.as_weak(),
            sleep_http_rx,
            quick_http_rx,
            weather_http_rx,
            ticker_rx.clone(),
        );
    }

    // M1 done-check: keyring round-trip, reported in the laptop footer.
    {
        let tx = event_tx.clone();
        runtime.spawn_blocking(move || {
            let result = secrets::self_test().map_err(|e| e.to_string());
            match &result {
                Ok(()) => info!("keyring self-test passed"),
                Err(e) => warn!(error = %e, "keyring self-test failed"),
            }
            let ok = result.is_ok();
            let _ = tx.send(AppEvent::KeyringStatus(result));
            // Calendar and homelab were removed; drop their old entries.
            if ok && let Err(e) = secrets::purge_retired() {
                warn!(error = %e, "couldn't remove old calendar/homelab keyring entries");
            }
        });
    }

    let _clock = clock::start(&laptop, &tv, &config.general);
    clock_face::init(&laptop, &config);

    // Closing either window quits the app.
    for window in [laptop.window(), tv.window()] {
        let tx = cmd_tx.clone();
        window.on_close_requested(move || {
            callbacks::request_quit(&tx);
            CloseRequestResponse::HideWindow
        });
    }

    displays::remember(&tv, &config.display, !args.windowed, args.layout, cmd_tx.clone(), event_tx.clone());
    runtime.spawn(displays::watch(event_tx.clone()));
    match layout {
        tvdash_core::config::Layout::Dual => {
            // TV first so it lands on the primary display even if output matching fails.
            tv.show()?;
            laptop.show()?;
            displays::place(&tv, &laptop, &config.display, !args.windowed, cmd_tx);
        }
        tvdash_core::config::Layout::Tv => {
            // One window, full screen on the TV; the idle TV window isn't used.
            laptop.window().set_size(slint::LogicalSize::new(1920.0, 1080.0));
            laptop.show()?;
            displays::place_tv_only(&laptop, &config.display, !args.windowed, cmd_tx);
        }
        tvdash_core::config::Layout::Deck => {
            // Control Deck on the Deck panel (1280x800); content plays full screen on the monitor.
            laptop.window().set_size(slint::LogicalSize::new(1280.0, 800.0));
            laptop.show()?;
            displays::place_deck(&laptop, &config.display, !args.windowed, cmd_tx);
        }
    }
    if startup_state.is_none() {
        displays::on_displays_changed(&laptop);
    }

    // During setup the startup animation waits; it plays when setup finishes.
    let startup = if show_setup {
        tvdash_core::config::StartupConfig { intro: "off".into(), ..config.startup.clone() }
    } else {
        config.startup.clone()
    };
    intro::start(&laptop, dashboard_ui.into(), &startup);
    if show_setup {
        setup::start(&laptop);
    }

    slint::run_event_loop_until_quit()?;
    instance::cleanup(&socket);

    drop(event_tx);
    runtime.shutdown_timeout(Duration::from_secs(1));
    Ok(())
}

/// `tvdash --home` or the F12 hotkey: stop what's on the TV and show Home
/// (during first-run setup it's the Remote step's key test instead).
fn go_home_from_key(tx: &mpsc::UnboundedSender<Command>, weak: slint::Weak<LaptopWindow>) {
    let _ = tx.send(Command::Home);
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(l) = weak.upgrade() {
            if setup::is_active(&l) {
                setup::on_home(&l);
                return;
            }
            l.global::<Nav>().set_page("home".into());
            tv_nav::go_home(&l);
            let _ = l.window().show();
        }
    });
}

fn set_secret(key: SecretKey) -> anyhow::Result<()> {
    use std::io::{IsTerminal, Read};
    if std::io::stdin().is_terminal() {
        eprint!("Paste the value for {} and press Enter: ", key.as_str());
    }
    let mut value = String::new();
    if std::io::stdin().is_terminal() {
        std::io::stdin().read_line(&mut value)?;
    } else {
        std::io::stdin().read_to_string(&mut value)?;
    }
    let value = value.trim();
    if value.is_empty() {
        bail!("empty value; nothing stored");
    }
    secrets::set(key, value).context("storing in the keyring")?;
    println!("{} stored in the keyring (service \"{}\")", key.as_str(), tvdash_core::APP_NAME);
    Ok(())
}

fn check_keyring() -> anyhow::Result<()> {
    secrets::self_test().context("keyring self-test failed")?;
    println!("keyring: write/read/delete OK (service \"{}\")", tvdash_core::APP_NAME);
    for (key, present) in secrets::presence()? {
        println!("  {:<20} {}", key.as_str(), if present { "set" } else { "—" });
    }
    Ok(())
}
