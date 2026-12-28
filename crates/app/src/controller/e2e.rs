//! Drives the real controller against fake servers + fake mpv (Python).
//! Run with: `cargo test -p tvdash -- --ignored`

use tvdash_core::config::StreamingSite;
use tvdash_core::models::SignInState;

use super::*;
use serde_json::{Value, json};
use std::{path::Path, process::Stdio};
use tokio::time::{sleep, timeout};

const FAKES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fakes");

/// The tests share env vars and the mpv socket path; run them one at a time.
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct Harness {
    dir: PathBuf,
    port: String,
    server_log: PathBuf,
    mpv_log: PathBuf,
    _server: tokio::process::Child,
    events: UnboundedReceiver<AppEvent>,
    cmd: UnboundedSender<Command>,
    config_path: PathBuf,
    /// Every event seen so far, whichever wait it arrived during.
    seen: Vec<AppEvent>,
}

impl Harness {
    /// Start `fake` and a controller whose config is tweaked by `configure(config, port)`.
    async fn start(fake: &str, configure: impl FnOnce(&mut Config, &str)) -> Self {
        Self::start_with(fake, configure, |_, _| {}).await
    }

    /// Like `start`, and `tweak(controller, dir)` runs before the controller does.
    async fn start_with(
        fake: &str,
        configure: impl FnOnce(&mut Config, &str),
        tweak: impl FnOnce(&mut Controller, &Path),
    ) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "tvdash-e2e-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let (port_file, server_log, mpv_log) = (dir.join("port"), dir.join("server.log"), dir.join("mpv.log"));
        let server = tokio::process::Command::new(format!("{FAKES}/{fake}"))
            .arg(&port_file)
            .arg(&server_log)
            .stdout(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .expect("start fake server");
        let port = timeout(Duration::from_secs(5), async {
            loop {
                if let Ok(p) = std::fs::read_to_string(&port_file)
                    && !p.is_empty()
                {
                    return p;
                }
                sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("fake server port");

        // SAFETY: test-only, serialized by SERIAL.
        unsafe {
            std::env::set_var("FAKE_MPV_LOG", &mpv_log);
            std::env::set_var("FAKE_BROWSER_LOG", dir.join("browser.log"));
            std::env::remove_var("FAKE_BROWSER_MODE");
            std::env::set_var("XDG_RUNTIME_DIR", &dir);
        }
        let mut config = Config::default();
        config.player.mpv = format!("{FAKES}/fake_mpv.py");
        config.browser.binary = format!("{FAKES}/fake_browser.py");
        config.browser.profile_dir = dir.join("profile").display().to_string();
        configure(&mut config, &port);
        let config_path = dir.join("config.toml");
        config.save_to(&config_path).unwrap();

        let (ev_tx, events) = unbounded_channel();
        let (cmd, cmd_rx) = unbounded_channel();
        let (mut controller, internal_rx) = Controller::new(config, config_path.clone(), false, ev_tx);
        controller.state_path = Some(dir.join("state.toml"));
        // Never touch the real cache in tests.
        controller.watch = Watch::new(controller.events.clone(), Some(dir.join("cache.db")));
        controller.watch.set_internal(controller.internal.clone());
        tweak(&mut controller, &dir);
        tokio::spawn(controller.run(cmd_rx, internal_rx));
        Self { dir, port, server_log, mpv_log, _server: server, events, cmd, config_path, seen: Vec::new() }
    }

    fn send(&self, c: Command) {
        self.cmd.send(c).unwrap();
    }

    async fn wait_for<T>(&mut self, mut pick: impl FnMut(&AppEvent) -> Option<T>) -> T {
        timeout(Duration::from_secs(15), async {
            loop {
                let ev = self.events.recv().await.expect("controller stopped");
                if std::env::var_os("E2E_DEBUG").is_some() {
                    eprintln!("event: {ev:?}");
                }
                self.seen.push(ev.clone());
                if let Some(v) = pick(&ev) {
                    return v;
                }
            }
        })
        .await
        .expect("timed out waiting for event")
    }

    /// Like `wait_for`, but also matches events that already arrived (latest first).
    async fn find_or_wait<T>(&mut self, mut pick: impl FnMut(&AppEvent) -> Option<T>) -> T {
        if let Some(v) = self.seen.iter().rev().find_map(&mut pick) {
            return v;
        }
        self.wait_for(pick).await
    }

    async fn wait_posters(&mut self, n: usize) {
        let mut seen = HashSet::new();
        while seen.len() < n {
            let id = self
                .wait_for(|e| match e {
                    AppEvent::Poster { item_id, image, .. } => {
                        assert_eq!((image.width, image.height), (4, 6));
                        Some(item_id.clone())
                    }
                    _ => None,
                })
                .await;
            seen.insert(id);
        }
    }

    /// Play → pause → seek → resume → stop, checking the events along the way.
    async fn play_pause_stop(&mut self, item: &MediaItem) {
        let start = item.resume_ms.unwrap_or(0);
        self.send(Command::Play(item.clone()));
        self.wait_for(|e| match e {
            AppEvent::Player(Some(s)) if s.position_ms >= start + 2_000 && s.duration_ms.is_some() => Some(()),
            _ => None,
        })
        .await;
        self.send(Command::Pause);
        self.wait_for(|e| matches!(e, AppEvent::Player(Some(s)) if s.state == PlayState::Paused).then_some(()))
            .await;
        self.send(Command::Seek(30));
        self.send(Command::Resume);
        self.wait_for(|e| matches!(e, AppEvent::Player(Some(s)) if s.state == PlayState::Playing).then_some(()))
            .await;
        self.send(Command::Stop);
        self.wait_for(|e| matches!(e, AppEvent::Player(None)).then_some(())).await;
        sleep(Duration::from_millis(500)).await; // let the Stopped report land
    }

    fn server_log(&self) -> Vec<Value> {
        read_log(&self.server_log)
    }

    fn mpv_log(&self) -> (Vec<String>, Vec<Value>) {
        let log = read_log(&self.mpv_log);
        let argv = serde_json::from_value(log[0]["argv"].clone()).unwrap();
        let cmds = log.iter().filter_map(|l| l.get("command").cloned()).collect();
        (argv, cmds)
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

fn read_log(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path).unwrap_or_default().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

fn assert_mpv_transport(cmds: &[Value]) {
    for want in [json!(["set_property", "pause", true]), json!(["seek", 30, "relative"]), json!(["quit"])] {
        assert!(cmds.contains(&want), "mpv never got {want}: {cmds:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs python3 and libmpv; run with --ignored"]
async fn tv_layout_plays_in_the_window_and_falls_back() {
    let _serial = SERIAL.lock().await;
    if let Err(e) = tvdash_player::libmpv::load() {
        eprintln!("skipped: {e}");
        return;
    }
    let slot = VideoSlot::new();
    let for_controller = slot.clone();
    let mut h = Harness::start_with(
        "fake_plex.py",
        |c, port| {
            c.plex.account_url = format!("http://127.0.0.1:{port}");
            c.plex.client_id = "plex-client-e2e".into();
        },
        move |c, _| {
            c.set_video(for_controller);
            c.set_layout(Layout::Tv);
        },
    )
    .await;
    h.send(Command::SignIn(SourceKind::Plex));
    h.wait_for(|e| matches!(e, AppEvent::SignIn(_, SignInState::Done)).then_some(())).await;
    let items = h
        .wait_for(|e| match e {
            AppEvent::ContinueWatching(SourceKind::Plex, items) => Some(items.clone()),
            _ => None,
        })
        .await;
    let playing =
        |id: String| move |e: &AppEvent| matches!(e, AppEvent::Player(Some(s)) if s.item.id == id).then_some(());

    // TV only: the item plays in the window (the slot holds the core), no mpv window.
    h.send(Command::Play(items[0].clone()));
    h.wait_for(playing(items[0].id.clone())).await;
    assert!(slot.current().is_some(), "handed to the window");
    assert!(!h.mpv_log.exists(), "mpv's own window wasn't started");
    // Home leaves it playing behind the Home screen.
    h.send(Command::Home);
    sleep(Duration::from_millis(300)).await;
    assert!(slot.current().is_some(), "still playing after Home");

    // The window can't draw: carry on in mpv's own window from the same place.
    h.send(Command::VideoFailed("no OpenGL".into()));
    h.wait_for(|e| matches!(e, AppEvent::Player(None)).then_some(())).await;
    h.wait_for(playing(items[0].id.clone())).await;
    assert!(slot.current().is_none(), "the window let go");
    let (argv, _) = h.mpv_log();
    assert!(argv.contains(&"--start=600.000".to_string()), "resumed where it was: {argv:?}");
    h.send(Command::Stop);
    h.wait_for(|e| matches!(e, AppEvent::Player(None)).then_some(())).await;

    // For the rest of the run, mpv's window straight away.
    h.send(Command::Play(items[1].clone()));
    h.wait_for(playing(items[1].id.clone())).await;
    assert!(slot.current().is_none());
    h.send(Command::Stop);
    h.wait_for(|e| matches!(e, AppEvent::Player(None)).then_some(())).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs python3; run with --ignored"]
async fn plex_pin_discovery_sessions_play_pause_stop() {
    let _serial = SERIAL.lock().await;
    let mut h = Harness::start("fake_plex.py", |c, port| {
        c.plex.account_url = format!("http://127.0.0.1:{port}");
        c.plex.client_id = "plex-client-e2e".into();
    })
    .await;

    h.wait_for(|e| matches!(e, AppEvent::Account(SourceKind::Plex, AccountStatus::NotSetUp)).then_some(())).await;

    // PIN: 4-char code, linked on second poll, then server discovery.
    h.send(Command::SignIn(SourceKind::Plex));
    let code = h
        .wait_for(|e| match e {
            AppEvent::SignIn(SourceKind::Plex, SignInState::Code(c)) => Some(c.clone()),
            _ => None,
        })
        .await;
    assert_eq!(code, "WXYZ");
    h.wait_for(|e| matches!(e, AppEvent::SignIn(SourceKind::Plex, SignInState::Done)).then_some(())).await;
    let server_url = format!("http://127.0.0.1:{}", h.port);
    let saved = Config::load_or_create_at(&h.config_path).unwrap().config;
    assert_eq!(saved.plex.server_url, server_url, "skipped the dead address, saved the live one");

    // On Deck → rows with the Plex badge, posters via the transcoder.
    let items = h
        .wait_for(|e| match e {
            AppEvent::ContinueWatching(SourceKind::Plex, items) => Some(items.clone()),
            _ => None,
        })
        .await;
    assert_eq!(items.len(), 2);
    assert!(items.iter().all(|i| i.source == SourceKind::Plex));
    assert_eq!((items[0].title.as_str(), items[0].resume_ms), ("Plex Show", Some(1_200_000)));
    h.wait_posters(2).await;

    // Sessions: the other device only; our own client id is filtered out.
    let sessions = h
        .find_or_wait(|e| match e {
            AppEvent::NowPlaying(s) if !s.is_empty() => Some(s.clone()),
            _ => None,
        })
        .await;
    assert_eq!(sessions.len(), 1);
    assert_eq!((sessions[0].device.as_str(), sessions[0].state), ("Bedroom TV", PlayState::Paused));
    assert_eq!(sessions[0].session_id.as_deref(), Some("200"));

    h.send(Command::ServerRefresh { refresh_libraries: true });
    let summary = h
        .wait_for(|e| match e {
            AppEvent::ServerSummary(summary) => Some(summary.clone()),
            _ => None,
        })
        .await;
    assert_eq!(summary.name, "Republic · Plex 1.40.0");
    assert_eq!((summary.streams, summary.transcodes, summary.bandwidth_mbps), (1, 0, 12));
    assert_eq!((summary.cpu_percent, summary.ram_percent), (40, 50));
    assert!(summary.plex_pass);
    assert_eq!(summary.libraries[0].item_count, 42);
    h.send(Command::ServerRefreshActivities);
    let activities = h
        .wait_for(|e| match e {
            AppEvent::ServerActivities(activities) => Some(activities.clone()),
            _ => None,
        })
        .await;
    assert_eq!(activities[0].uuid, "scan-1");

    h.send(Command::FetchArtwork { item: items[0].clone(), backdrop: false });
    let posters = h
        .wait_for(|e| match e {
            AppEvent::ArtworkChoices { item_id, backdrop: false, result: Ok(choices) } if item_id == "101" => {
                Some(choices.clone())
            }
            _ => None,
        })
        .await;
    assert_eq!(posters.len(), 2);
    assert!(posters.iter().all(|choice| choice.image.is_some()));
    h.send(Command::SetArtwork { item: items[0].clone(), key: "/art/poster/2".into(), backdrop: false });
    h.wait_for(|e| {
        matches!(e, AppEvent::Poster { source: SourceKind::Plex, item_id, .. } if item_id == "101").then_some(())
    })
    .await;
    h.send(Command::FetchArtwork { item: items[0].clone(), backdrop: true });
    let backdrops = h
        .wait_for(|e| match e {
            AppEvent::ArtworkChoices { item_id, backdrop: true, result: Ok(choices) } if item_id == "101" => {
                Some(choices.clone())
            }
            _ => None,
        })
        .await;
    assert_eq!(backdrops.len(), 1);
    h.send(Command::SetArtwork { item: items[0].clone(), key: "/art/backdrop/1".into(), backdrop: true });
    h.send(Command::RefreshMetadata(items[0].clone()));
    h.send(Command::ServerCancelActivity("scan-1".into()));
    h.wait_for(|e| matches!(e, AppEvent::Toast(text) if text.contains("Refreshing metadata")).then_some(())).await;

    h.send(Command::ServerScan { index: None });
    h.send(Command::ServerScan { index: Some(0) });
    h.send(Command::ServerTerminate { session_id: "200".into(), reason: "Stopped from test".into() });

    h.play_pause_stop(&items[0]).await;

    // What Plex saw.
    let log = h.server_log();
    let server_calls: Vec<&Value> = log.iter().filter(|r| r["path"] != "/api/v2/pins/77").collect();
    assert!(
        server_calls.iter().all(|r| r["client"] == "plex-client-e2e" && r["product"] == "tvdash"),
        "identifying headers on every call"
    );
    assert!(log.iter().any(|r| r["path"] == "/statistics/resources"));
    assert!(log.iter().any(|r| r["path"] == "/statistics/bandwidth"));
    assert!(log.iter().any(|r| r["path"] == "/activities"));
    assert!(log.iter().any(|r| r["path"] == "/library/sections/1/refresh"));
    assert!(log.iter().any(|r| r["path"] == "/library/sections/all/refresh"));
    assert!(log.iter().any(|r| r["path"] == "/library/metadata/101/posters"));
    assert!(log.iter().any(|r| r["path"] == "/library/metadata/101/arts"));
    assert!(
        log.iter().any(|r| r["path"] == "/library/metadata/101/poster" && r["query"]["url"][0] == "/art/poster/2")
    );
    assert!(
        log.iter().any(|r| r["path"] == "/library/metadata/101/art" && r["query"]["url"][0] == "/art/backdrop/1")
    );
    assert!(log.iter().any(|r| r["path"] == "/library/metadata/101/refresh"));
    assert!(log.iter().any(|r| r["method"] == "DELETE" && r["path"] == "/activities/scan-1"));
    assert!(log.iter().any(|r| r["path"] == "/status/sessions/terminate"
        && r["query"]["sessionId"][0] == "200"
        && r["query"]["reason"][0] == "Stopped from test"));
    let timeline: Vec<&str> = log
        .iter()
        .filter(|r| r["path"] == "/:/timeline")
        .map(|r| r["query"]["state"][0].as_str().unwrap())
        .collect();
    assert_eq!(timeline.first(), Some(&"playing"));
    assert!(timeline.contains(&"paused"));
    assert_eq!(timeline.last(), Some(&"stopped"));
    let stopped = log.iter().rfind(|r| r["path"] == "/:/timeline").unwrap();
    assert_eq!(stopped["query"]["ratingKey"][0], "101");
    assert_eq!(stopped["query"]["key"][0], "/library/metadata/101");
    assert_eq!(stopped["query"]["duration"][0], "3000000");
    assert!(stopped["query"]["time"][0].as_str().unwrap().parse::<u64>().unwrap() > 1_200_000);

    // Library: Recently Added and search (music hubs skipped).
    let recent = h
        .find_or_wait(|e| match e {
            AppEvent::RecentlyAdded(SourceKind::Plex, items) if !items.is_empty() => Some(items.clone()),
            _ => None,
        })
        .await;
    assert_eq!(recent[0].title, "Fresh Plex Film");
    h.send(Command::Search("film".into()));
    let found = h
        .wait_for(|e| match e {
            AppEvent::SearchResults { items, .. } => Some(items.clone()),
            _ => None,
        })
        .await;
    assert_eq!(found.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["Plex Film"]);

    let (argv, cmds) = h.mpv_log();
    assert!(argv.contains(&"--start=1200.000".into()));
    assert_eq!(argv.last().unwrap(), &format!("{server_url}/library/parts/9101/file.mkv?X-Plex-Token=ptok"));
    assert_mpv_transport(&cmds);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs python3; run with --ignored"]
async fn quit_reports_stopped_to_plex_and_quits_mpv() {
    let _serial = SERIAL.lock().await;
    let mut h = Harness::start("fake_plex.py", |c, port| {
        c.plex.account_url = format!("http://127.0.0.1:{port}");
        c.plex.client_id = "plex-client-e2e".into();
    })
    .await;
    h.wait_for(|e| matches!(e, AppEvent::Account(SourceKind::Plex, AccountStatus::NotSetUp)).then_some(())).await;
    h.send(Command::SignIn(SourceKind::Plex));
    h.wait_for(|e| matches!(e, AppEvent::SignIn(SourceKind::Plex, SignInState::Done)).then_some(())).await;
    let items = h
        .wait_for(|e| match e {
            AppEvent::ContinueWatching(SourceKind::Plex, items) => Some(items.clone()),
            _ => None,
        })
        .await;
    let start = items[0].resume_ms.unwrap_or(0);
    h.send(Command::Play(items[0].clone()));
    h.wait_for(|e| match e {
        AppEvent::Player(Some(s)) if s.position_ms >= start + 2_000 => Some(()),
        _ => None,
    })
    .await;

    // Settings › Quit while playing: playback ends cleanly before the app exits.
    h.send(Command::Quit);
    h.wait_for(|e| matches!(e, AppEvent::Player(None)).then_some(())).await;
    sleep(Duration::from_millis(500)).await;

    let states: Vec<String> = h
        .server_log()
        .iter()
        .filter(|r| r["path"] == "/:/timeline")
        .filter_map(|r| r["query"]["state"][0].as_str().map(str::to_owned))
        .collect();
    assert_eq!(states.last().map(String::as_str), Some("stopped"), "{states:?}");
    let (_, cmds) = h.mpv_log();
    assert!(cmds.contains(&json!(["quit"])), "mpv was asked to quit: {cmds:?}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs python3; run with --ignored"]
async fn streaming_sites_open_switch_stop_and_handoff() {
    let _serial = SERIAL.lock().await;
    // Any fake works as the "server"; this test only uses the browser.
    let mut h = Harness::start("fake_plex.py", |c, _| {
        c.plex.enabled = false;
        c.plex.enabled = false;
    })
    .await;
    let browser_log = h.dir.join("browser.log");
    let profile = h.dir.join("profile");

    // Nothing connected and setup never finished → first-run setup.
    h.find_or_wait(|e| matches!(e, AppEvent::ShowSetup).then_some(())).await;

    h.send(Command::TvGeometry(Geometry { x: 1920, y: 0, width: 3840, height: 2160 }));

    // First open: right site, profile, placement; first-visit hint.
    h.send(Command::OpenSite(0));
    h.wait_for(|e| matches!(e, AppEvent::Browser(Some(s)) if s == "Netflix").then_some(())).await;
    let toast = h
        .wait_for(|e| match e {
            AppEvent::LongToast(t) => Some(t.clone()),
            _ => None,
        })
        .await;
    assert!(toast.starts_with("First time on Netflix"), "{toast}");
    assert!(profile.is_dir(), "profile dir created");
    sleep(Duration::from_millis(300)).await;

    // Switching sites closes the old browser (main + helper) first.
    h.send(Command::OpenSite(2));
    h.wait_for(|e| matches!(e, AppEvent::Browser(None)).then_some(())).await;
    h.wait_for(|e| matches!(e, AppEvent::Browser(Some(s)) if s == "Hulu").then_some(())).await;
    sleep(Duration::from_millis(300)).await;

    // Stop closes it and the TV goes idle.
    h.send(Command::Stop);
    h.wait_for(|e| matches!(e, AppEvent::Browser(None)).then_some(())).await;

    let log = read_log(&browser_log);
    let starts: Vec<&Value> = log.iter().filter(|l| l["event"] == "start").collect();
    assert_eq!(starts.len(), 2);
    let argv: Vec<String> = serde_json::from_value(starts[0]["argv"].clone()).unwrap();
    for want in [
        "--app=https://www.netflix.com".to_string(),
        format!("--user-data-dir={}", profile.display()),
        "--start-fullscreen".into(),
        "--ozone-platform=x11".into(),
        "--window-position=1920,0".into(),
        "--window-size=3840,2160".into(),
    ] {
        assert!(argv.contains(&want), "missing {want}: {argv:?}");
    }
    assert!(serde_json::to_string(&starts[1]["argv"]).unwrap().contains("--app=https://www.hulu.com"));
    let terms = |role: &str| log.iter().filter(|l| l["event"] == "term" && l["role"] == role).count();
    assert_eq!(terms("main"), 2, "both main processes got SIGTERM: {log:?}");
    assert_eq!(terms("helper"), 2, "both helpers got SIGTERM: {log:?}");
    for s in &starts {
        assert_eq!(s["pid"], s["pgid"], "browser leads its own process group");
    }

    // Re-opening a known site: no first-visit hint; state remembers both.
    h.send(Command::OpenSite(0));
    h.wait_for(|e| matches!(e, AppEvent::Browser(Some(_))).then_some(())).await;
    h.send(Command::CloseBrowser);
    let next = h
        .wait_for(|e| match e {
            AppEvent::Toast(t) | AppEvent::LongToast(t) => Some(Some(t.clone())),
            AppEvent::Browser(None) => Some(None),
            _ => None,
        })
        .await;
    assert_eq!(next, None, "no first-visit toast for a known site");
    let state = AppState::load(&h.dir.join("state.toml"));
    assert!(state.streaming_opened.contains_key("Netflix") && state.streaming_opened.contains_key("Hulu"));

    // Hand-off: the browser exits at once → TV back to idle with an explanation.
    unsafe {
        std::env::set_var("FAKE_BROWSER_MODE", "exit-now");
    }
    h.send(Command::OpenSite(0));
    h.wait_for(|e| matches!(e, AppEvent::Browser(Some(_))).then_some(())).await;
    h.wait_for(|e| matches!(e, AppEvent::Browser(None)).then_some(())).await;
    let toast = h
        .wait_for(|e| match e {
            AppEvent::Toast(t) => Some(t.clone()),
            _ => None,
        })
        .await;
    assert!(toast.contains("handed off"), "{toast}");
    unsafe {
        std::env::remove_var("FAKE_BROWSER_MODE");
    }

    // Clear browser profile: directory gone, every site back to "not signed in".
    std::fs::write(profile.join("Cookies"), b"x").unwrap();
    h.send(Command::ClearBrowserProfile);
    h.wait_for(|e| matches!(e, AppEvent::Streaming(m) if m.is_empty()).then_some(())).await;
    assert!(!profile.exists(), "profile deleted");
    assert!(AppState::load(&h.dir.join("state.toml")).streaming_opened.is_empty());

    // Finishing setup is remembered.
    h.send(Command::SetupFinished);
    sleep(Duration::from_millis(200)).await;
    assert!(AppState::load(&h.dir.join("state.toml")).setup_complete);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs python3; run with --ignored"]
async fn streaming_site_management() {
    let _serial = SERIAL.lock().await;
    let mut h = Harness::start("fake_plex.py", |c, _| {
        c.plex.enabled = false;
        c.plex.enabled = false;
    })
    .await;
    let browser_log = h.dir.join("browser.log");
    let sites = |h: &Harness| Config::load_or_create_at(&h.config_path).unwrap().config.streaming;
    let names = |v: &[StreamingSite]| v.iter().map(|s| s.name.clone()).collect::<Vec<_>>();
    let initial = h
        .find_or_wait(|e| match e {
            AppEvent::Sites(v) => Some(v.clone()),
            _ => None,
        })
        .await;
    assert_eq!(initial.len(), 6);

    // Add: appended, saved to the config, the UI gets the new list.
    let peacock = StreamingSite {
        name: "Peacock".into(),
        url: "https://www.peacocktv.com".into(),
        search_url: Some("https://www.peacocktv.com/search?q={title}".into()),
        tmdb_providers: vec![386, 387],
        hidden: false,
        logo: None,
        ..Default::default()
    };
    h.send(Command::SaveSite { index: None, site: peacock.clone() });
    let v = h
        .wait_for(|e| match e {
            AppEvent::Sites(v) => Some(v.clone()),
            _ => None,
        })
        .await;
    assert_eq!(v.last(), Some(&peacock));
    assert_eq!(sites(&h).last(), Some(&peacock));

    // Open it, then rename it: "opened" history follows the new name.
    h.send(Command::OpenSite(6));
    h.wait_for(|e| matches!(e, AppEvent::Browser(Some(s)) if s == "Peacock").then_some(())).await;
    h.send(Command::CloseBrowser);
    h.wait_for(|e| matches!(e, AppEvent::Browser(None)).then_some(())).await;
    h.send(Command::SaveSite {
        index: Some(6),
        site: StreamingSite { name: "Peacock TV".into(), ..peacock.clone() },
    });
    h.wait_for(|e| matches!(e, AppEvent::Streaming(m) if m.contains_key("Peacock TV")).then_some(())).await;
    assert!(AppState::load(&h.dir.join("state.toml")).streaming_opened.contains_key("Peacock TV"));

    // Move to the front; hide it.
    h.send(Command::MoveSite { from: 6, to: 0 });
    h.wait_for(|e| matches!(e, AppEvent::Sites(v) if v[0].name == "Peacock TV").then_some(())).await;
    assert_eq!(names(&sites(&h))[..2], ["Peacock TV".to_string(), "Netflix".into()]);
    h.send(Command::SetSiteHidden(0, true));
    h.wait_for(|e| matches!(e, AppEvent::Sites(v) if v[0].hidden).then_some(())).await;
    assert!(sites(&h)[0].hidden);
    assert!(std::fs::read_to_string(&h.config_path).unwrap().contains("hidden = true"));

    // Test on TV opens any address.
    h.send(Command::OpenUrl { label: "Test".into(), url: "https://example.com/try".into() });
    h.wait_for(|e| matches!(e, AppEvent::Browser(Some(s)) if s == "Test").then_some(())).await;

    // Remove with "clear cookies": gone from config and state; the browser
    // opens its settings for that domain.
    h.send(Command::RemoveSite { index: 0, clear_cookies: true });
    h.wait_for(|e| matches!(e, AppEvent::Sites(v) if v.len() == 6).then_some(())).await;
    h.wait_for(|e| matches!(e, AppEvent::Browser(Some(s)) if s == "Peacock TV cookies").then_some(())).await;
    assert_eq!(names(&sites(&h)), names(&initial));
    assert!(!AppState::load(&h.dir.join("state.toml")).streaming_opened.contains_key("Peacock TV"));
    sleep(Duration::from_millis(300)).await;
    let log = read_log(&browser_log);
    let last = log.iter().rfind(|l| l["event"] == "start").unwrap();
    assert!(
        serde_json::to_string(&last["argv"])
            .unwrap()
            .contains("--app=chrome://settings/content/all?searchSubpage=www.peacocktv.com"),
        "{last:?}"
    );
    h.send(Command::CloseBrowser);
}

/// Start an extra fake server (besides the harness's own); returns (process, base URL, log path).
async fn spawn_fake(script: &str, dir: &Path) -> (tokio::process::Child, String, PathBuf) {
    let stem = script.trim_end_matches(".py");
    let (port_file, log) = (dir.join(format!("{stem}.port")), dir.join(format!("{stem}.log")));
    let child = tokio::process::Command::new(format!("{FAKES}/{script}"))
        .arg(&port_file)
        .arg(&log)
        .stdout(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .expect("start fake");
    let port = timeout(Duration::from_secs(5), async {
        loop {
            if let Ok(p) = std::fs::read_to_string(&port_file)
                && !p.is_empty()
            {
                return p;
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("fake port");
    (child, format!("http://127.0.0.1:{port}"), log)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs python3; run with --ignored"]
async fn where_to_watch_ranks_by_library_and_services() {
    use tvdash_core::models::WatchTier;
    let _serial = SERIAL.lock().await;
    let tmp = std::env::temp_dir().join(format!("tvdash-tmdb-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let (_tmdb, tmdb_url, tmdb_log) = spawn_fake("fake_tmdb.py", &tmp).await;
    let site = |name: &str, url: &str, ids: &[u32], hidden| StreamingSite {
        name: name.into(),
        url: url.into(),
        search_url: (name == "Netflix").then(|| "https://www.netflix.com/search?q={title}".into()),
        tmdb_providers: ids.to_vec(),
        hidden,
        logo: None,
        ..Default::default()
    };
    let endpoints = tvdash_discover::Endpoints { api: tmdb_url.clone(), images: format!("{tmdb_url}/t/p") };
    let mut h = Harness::start_with(
        "fake_plex.py",
        |c, port| {
            c.plex.account_url = format!("http://127.0.0.1:{port}");
            c.plex.client_id = "plex-client-e2e".into();
            c.streaming = vec![
                site("Netflix", "https://www.netflix.com", &[8, 1796], false),
                site("Hulu", "https://www.hulu.com", &[15], true),
                // No IDs yet: matched by name once TMDB is connected.
                site("Max", "https://www.max.com", &[], false),
            ];
        },
        move |c, _| {
            c.watch.endpoints = endpoints;
            c.watch.token_override = Some("good".into());
        },
    )
    .await;
    let tmdb_calls =
        |pat: &str| read_log(&tmdb_log).iter().filter(|r| r["path"].as_str().unwrap().contains(pat)).count();

    h.find_or_wait(|e| matches!(e, AppEvent::Tmdb(AccountStatus::Connected)).then_some(())).await;
    // Tile logos: Netflix has a TMDB logo; Hulu (hidden) too.
    let logos = h
        .find_or_wait(|e| match e {
            AppEvent::SiteLogos(l) if !l.is_empty() => Some(l.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()),
            _ => None,
        })
        .await;
    assert_eq!(logos, ["Netflix", "Hulu", "Max"]);
    let saved = Config::load_or_create_at(&h.config_path).unwrap().config.streaming;
    assert_eq!(saved[2].tmdb_providers, [1899], "Max matched by name and saved");

    // Logos are kept on disk, and a logo file in the config wins over TMDB's.
    let downloads = tmdb_calls("/t/p/w92");
    assert!(downloads >= 1);
    assert!(h.dir.join("logos").read_dir().unwrap().count() >= 1, "logos saved");
    let own = h.dir.join("max.png");
    image::RgbaImage::from_pixel(3, 3, image::Rgba([1, 2, 3, 255])).save(&own).unwrap();
    let max = StreamingSite { logo: Some(own.display().to_string()), ..saved[2].clone() };
    h.send(Command::SaveSite { index: Some(2), site: max });
    let all = h
        .wait_for(|e| match e {
            AppEvent::SiteLogos(l) => {
                Some(l.iter().map(|(n, i)| (n.clone(), (i.width, i.height))).collect::<Vec<_>>())
            }
            _ => None,
        })
        .await;
    assert_eq!(all.len(), 3, "{all:?}");
    assert_eq!(all[2], ("Max".to_string(), (3, 3)), "the config's file, not TMDB's");
    assert_eq!(tmdb_calls("/t/p/w92"), downloads, "saved logos aren't downloaded again");

    // Sign in to Plex so its library's TMDB IDs are known.
    h.send(Command::SignIn(SourceKind::Plex));
    h.wait_for(|e| matches!(e, AppEvent::SignIn(_, SignInState::Done)).then_some(())).await;
    sleep(Duration::from_millis(500)).await;

    // Search: everything starts as "checking", then lands in its group.
    h.send(Command::WhereToWatch("matrix".into()));
    let first = h
        .wait_for(|e| match e {
            AppEvent::WatchResults { hits, .. } => Some(hits.clone()),
            _ => None,
        })
        .await;
    assert_eq!(first.len(), 5, "people are left out");
    assert!(first.iter().all(|h| h.tier == WatchTier::Checking || h.tier == WatchTier::Library));
    let done = h
        .wait_for(|e| match e {
            AppEvent::WatchResults { hits, .. } if hits.iter().all(|h| h.tier != WatchTier::Checking) => {
                Some(hits.clone())
            }
            _ => None,
        })
        .await;
    let order: Vec<(u32, WatchTier)> = done.iter().map(|h| (h.tmdb_id, h.tier)).collect();
    assert_eq!(
        order,
        [
            (604, WatchTier::Library),
            (603, WatchTier::Included),
            (1399, WatchTier::Included),
            (606, WatchTier::CostsExtra),
            (605, WatchTier::NotStreaming),
        ]
    );
    assert_eq!(done[0].library.as_ref().map(|i| i.id.as_str()), Some("m604"));
    assert_eq!(done[1].services, [(0, "Netflix".to_string())]);
    assert_eq!(done[1].elsewhere, ["Rent · Apple TV"]);
    assert_eq!(done[1].link.as_deref(), Some("https://tmdb.example/603/watch"));
    // Max is one of yours now, so the show is included.
    assert_eq!(done[2].services, [(2, "Max".to_string())]);
    assert!(done[2].is_tv && done[2].year == Some(2011));
    h.find_or_wait(|e| matches!(e, AppEvent::WatchPoster { tmdb_id: 603, wide: false, .. }).then_some(())).await;
    h.find_or_wait(|e| matches!(e, AppEvent::WatchPoster { tmdb_id: 603, wide: true, .. }).then_some(())).await;

    // Same search again within a day: answered from the cache.
    let before = tmdb_calls("/watch/providers");
    h.send(Command::WhereToWatch("matrix".into()));
    h.wait_for(|e| match e {
        AppEvent::WatchResults { hits, .. } if hits.iter().all(|h| h.tier != WatchTier::Checking) => Some(()),
        _ => None,
    })
    .await;
    assert_eq!(tmdb_calls("/watch/providers"), before, "no availability calls on a cache hit");

    // Open on a service: its search page with the title filled in.
    h.send(Command::OpenOnService { site: 0, title: "The Matrix".into() });
    h.wait_for(|e| matches!(e, AppEvent::Browser(Some(s)) if s == "Netflix").then_some(())).await;
    sleep(Duration::from_millis(300)).await;
    let log = read_log(&h.dir.join("browser.log"));
    let start = log.iter().rfind(|l| l["event"] == "start").unwrap();
    assert!(
        serde_json::to_string(&start["argv"])
            .unwrap()
            .contains("--app=https://www.netflix.com/search?q=The%20Matrix")
    );
    h.send(Command::CloseBrowser);

    // The editor's Find button.
    h.send(Command::FindProviders("Netflix".into()));
    let ids = h
        .wait_for(|e| match e {
            AppEvent::ProviderMatches { ids, .. } => Some(ids.clone()),
            _ => None,
        })
        .await;
    assert_eq!(ids, [8, 1796]);

    // A bad token is reported, not stored.
    h.send(Command::SetTmdbToken("bad".into()));
    let status = h
        .wait_for(|e| match e {
            AppEvent::Tmdb(s) => Some(s.clone()),
            _ => None,
        })
        .await;
    assert!(matches!(status, AccountStatus::Unreachable(ref e) if e.contains("didn't accept")), "{status:?}");
    std::fs::remove_dir_all(&tmp).ok();
}

#[test]
fn sports_logo_decode_resizes_to_fit_128() {
    let big = image::RgbaImage::from_pixel(500, 500, image::Rgba([10, 20, 30, 255]));
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(big).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let decoded = decode_sports_logo(png.get_ref()).expect("decode_sports_logo");
    assert!(decoded.width <= 128 && decoded.height <= 128, "{}x{}", decoded.width, decoded.height);
    assert_eq!((decoded.width, decoded.height), (128, 128));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs python3; run with --ignored"]
async fn forget_images_allows_refetch() {
    let _serial = SERIAL.lock().await;
    let mut h = Harness::start("fake_plex.py", |_, _| {}).await;
    h.wait_for(|e| matches!(e, AppEvent::ContinueWatching(SourceKind::Plex, _)).then_some(())).await;

    let item = MediaItem {
        id: "1".into(),
        source: SourceKind::Plex,
        kind: tvdash_core::models::MediaKind::Movie,
        title: "Test".into(),
        subtitle: None,
        summary: None,
        poster: Some("/library/metadata/1/thumb".into()),
        episode_label: None,
        resume_ms: None,
        duration_ms: None,
        extra: tvdash_core::models::MediaExtra { art: Some("/library/metadata/1/art".into()), ..Default::default() },
    };

    h.send(Command::PrefetchBackdrop(item.clone()));
    h.wait_for(|e| matches!(e, AppEvent::Backdrop { item_id, .. } if item_id == "1").then_some(())).await;

    // Second prefetch without ForgetImages is a no-op; after ForgetImages it fetches again.
    h.send(Command::ForgetImages {
        posters: Vec::new(),
        backdrops: vec![(SourceKind::Plex, "1".into())],
        logos: Vec::new(),
    });
    h.send(Command::PrefetchBackdrop(item));
    h.wait_for(|e| matches!(e, AppEvent::Backdrop { item_id, .. } if item_id == "1").then_some(())).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs python3; run with --ignored"]
async fn setting_the_location_saves_it() {
    let _serial = SERIAL.lock().await;
    let mut h = Harness::start("fake_plex.py", |c, _| {
        c.plex.enabled = false;
        c.plex.enabled = false;
    })
    .await;
    let place = tvdash_core::models::Place {
        label: "Chicago, Illinois, United States".into(),
        latitude: 41.85,
        longitude: -87.65,
        timezone: "America/Chicago".into(),
    };
    h.send(Command::SetLocation(place));
    let (name, tz) = h
        .wait_for(|e| match e {
            AppEvent::Location { name, timezone } => Some((name.clone(), timezone.clone())),
            _ => None,
        })
        .await;
    assert_eq!((name.as_str(), tz.as_str()), ("Chicago, Illinois, United States", "America/Chicago"));
    let g = Config::load_or_create_at(&h.config_path).unwrap().config.general;
    assert_eq!((g.latitude, g.longitude, g.location.as_str()), (41.85, -87.65, "Chicago, Illinois, United States"));
    assert_eq!(g.timezone, "America/Chicago");
}
