//! First-run setup ("scan, then walk").
//!
//! The scan ([`scan`]) fills the step rail; Continue walks only the steps that need
//! you; Pick your dashboard is always last. Each step saves where Settings saves
//! it today. While setup is up, the idle screensaver and alert cards wait.
//!
//! Turned off for now ([`ENABLED`]): the design is being revisited in
//! `docs/new concepts/first-run-setup/`. `tvdash --setup` still opens it for a look.

/// Whether first-run setup shows on a fresh install and in Settings › Display
/// (Run setup again). Off while the concept is reworked; `--setup` ignores it.
pub const ENABLED: bool = false;

pub mod f12;
pub mod scan;

use std::{cell::RefCell, collections::HashMap};

use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel, platform::Key};
use tokio::sync::mpsc::UnboundedSender;
use tracing::{info, warn};
use tvdash_core::{
    Command, Config,
    config::{DashboardUi, ScreensaverConfig, SetupConfig, Units},
    models::{Place, SignInState, SourceKind},
};

use crate::{DashboardChoice, Display, FirstRun, LaptopWindow, SetupStep, TvUi};
use scan::{Finding, StepId, StepStatus};

/// Wired once at startup.
struct Ctx {
    cmd: UnboundedSender<Command>,
    rt: tokio::runtime::Handle,
    cfg: Config,
}

#[derive(Default)]
struct Run {
    statuses: HashMap<StepId, StepStatus>,
    /// `None` = the scan page.
    page: Option<StepId>,
    history: Vec<Option<StepId>>,
    /// Steps that needed you when found (for "N OF M THINGS THAT NEED YOU").
    need_order: Vec<StepId>,
    focus: String,
    rail: bool,
    scanning: bool,
    skipped: Vec<String>,
    guessed: Option<Place>,
    loc_confirmed: bool,
    zip: String,
    zip_mode: bool,
    plex_server: Option<String>,
    plex_retried: bool,
    plex_started: bool,
    heard: String,
    dash: String,
    face: String,
}

thread_local! {
    static CTX: RefCell<Option<Ctx>> = const { RefCell::new(None) };
    static RUN: RefCell<Run> = RefCell::new(Run::default());
}

fn send(cmd: Command) {
    CTX.with_borrow(|c| {
        if let Some(c) = c {
            let _ = c.cmd.send(cmd);
        }
    });
}

fn cfg() -> Config {
    CTX.with_borrow(|c| c.as_ref().map(|c| c.cfg.clone()).unwrap_or_default())
}

fn spawn(fut: impl Future<Output = ()> + Send + 'static) {
    CTX.with_borrow(|c| {
        if let Some(c) = c {
            c.rt.spawn(fut);
        }
    });
}

/// Run `f` on the UI thread with the window.
fn on_ui(weak: slint::Weak<LaptopWindow>, f: impl FnOnce(&LaptopWindow) + Send + 'static) {
    if let Err(e) = slint::invoke_from_event_loop(move || {
        if let Some(l) = weak.upgrade() {
            f(&l);
        }
    }) {
        warn!(error = %e, "setup: couldn't reach the UI thread");
    }
}

pub fn is_active(laptop: &LaptopWindow) -> bool {
    laptop.global::<FirstRun>().get_active()
}

/// Wire the setup callbacks. Call once, before [`start`].
pub fn init(laptop: &LaptopWindow, cmd: UnboundedSender<Command>, rt: tokio::runtime::Handle, cfg: &Config) {
    CTX.with_borrow_mut(|c| *c = Some(Ctx { cmd, rt, cfg: cfg.clone() }));
    let fr = laptop.global::<FirstRun>();
    fr.set_enabled(ENABLED);
    fr.set_windows(cfg!(windows));
    fr.set_skipped_summary(skipped_summary(&cfg.setup.skipped).into());
    fr.set_remote_linux(cfg!(target_os = "linux"));
    let weak = laptop.as_weak();
    fr.on_activate(move |id| {
        if let Some(l) = weak.upgrade() {
            activate(&l, &id);
        }
    });
    let weak = laptop.as_weak();
    fr.on_hover(move |id| {
        if let Some(l) = weak.upgrade() {
            hover(&l, &id);
        }
    });
}

/// Show setup and start the scan (fresh install, `--setup`, or Settings › Run setup again).
pub fn start(laptop: &LaptopWindow) {
    let mut cfg = cfg();
    // Settings may have changed since startup; re-read what's on disk.
    if let Ok(loaded) = Config::load_or_create() {
        cfg = loaded.config;
        CTX.with_borrow_mut(|c| {
            if let Some(c) = c {
                c.cfg = cfg.clone();
            }
        });
    }
    let current_ui = crate::dashboards::usable(
        DashboardUi::parse(&laptop.global::<Display>().get_dashboard_ui()),
    );
    RUN.with_borrow_mut(|r| {
        *r = Run {
            scanning: true,
            focus: "continue".into(),
            skipped: cfg.setup.skipped.clone(),
            dash: current_ui.as_str().into(),
            face: cfg.screensaver.face().into(),
            ..Run::default()
        };
        for s in StepId::ORDER {
            r.statuses.insert(s, StepStatus::Checking);
        }
    });
    let fr = laptop.global::<FirstRun>();
    fr.set_active(true);
    fr.set_page("scan".into());
    fr.set_scanning(true);
    fr.set_scan_line("Starting…".into());
    fr.set_plex_state("idle".into());
    fr.set_plex_chars(ModelRc::default());
    fr.set_remote_heard("".into());
    fr.set_remote_message("".into());
    fr.set_loc_confirmed(false);
    fr.set_celsius(cfg.general.units == Units::Celsius);
    fr.set_h12(cfg.general.clock == tvdash_core::config::ClockFormat::H12);
    fr.set_layout_setting(laptop.global::<Display>().get_layout_setting());
    fr.set_tv_output(cfg.display.tv_output.as_str().into());
    let dashboards: Vec<DashboardChoice> = crate::bridge::display::dashboard_choices(current_ui);
    fr.set_dashboards(ModelRc::new(VecModel::from(dashboards)));
    let faces: Vec<(SharedString, SharedString)> =
        ScreensaverConfig::FACES.iter().map(|(id, name)| ((*id).into(), (*name).into())).collect();
    fr.set_faces(ModelRc::new(VecModel::from(faces)));
    fr.set_mpv_hint(
        if cfg!(windows) { "mpv.exe goes next to tvdash.exe" } else { "sudo dnf install mpv" }.into(),
    );
    fr.set_browser_hint(if cfg!(windows) { "install Microsoft Edge" } else { "see brave.com/linux" }.into());
    let tv = laptop.global::<TvUi>();
    tv.set_ambient(false);
    tv.set_focus_ticket(tv.get_focus_ticket() + 1);
    info!("first-run setup started");

    let weak = laptop.as_weak();
    CTX.with_borrow(|c| {
        if let Some(c) = c {
            scan::spawn_scan(&c.rt, cfg.clone(), move |f| {
                let weak = weak.clone();
                on_ui(weak, move |l| on_finding(l, f));
            });
        }
    });
    render(laptop);
}

fn on_finding(laptop: &LaptopWindow, f: Finding) {
    tracing::debug!(?f, active = is_active(laptop), "setup finding");
    if !is_active(laptop) {
        return;
    }
    let fr = laptop.global::<FirstRun>();
    match f {
        Finding::Status(id, status) => {
            info!(step = id.id(), ?status, "setup scan result");
            RUN.with_borrow_mut(|r| {
                // A step you already answered or skipped keeps its state.
                let keep = matches!(r.statuses.get(&id), Some(StepStatus::Skipped))
                    || (r.page == Some(id) && !matches!(r.statuses.get(&id), Some(StepStatus::Checking)));
                if !keep {
                    if matches!(status, StepStatus::NeedsYou(_)) && id != StepId::Look && !r.need_order.contains(&id)
                    {
                        r.need_order.push(id);
                    }
                    let status = if r.skipped.iter().any(|s| s == id.id()) && matches!(status, StepStatus::NeedsYou(_))
                    {
                        StepStatus::Skipped
                    } else {
                        status
                    };
                    r.statuses.insert(id, status);
                }
            });
            if id == StepId::Remote {
                let installed = RUN.with_borrow(|r| matches!(r.statuses.get(&id), Some(StepStatus::Found(_))));
                fr.set_remote_installed(installed || cfg!(windows));
            }
        }
        Finding::Activity(line) => fr.set_scan_line(line.into()),
        Finding::GuessedPlace(place) => {
            fr.set_loc_label(scan::short_place(&place.label).into());
            fr.set_loc_detail(format!("Guessed from your time zone · {}", place.timezone).into());
            fetch_weather(laptop, place.clone());
            RUN.with_borrow_mut(|r| r.guessed = Some(place));
        }
        Finding::PlexServer(name) => {
            fr.set_plex_server(name.as_str().into());
            RUN.with_borrow_mut(|r| r.plex_server = Some(name));
        }
        Finding::Outputs { all, tv, height } => {
            let model: Vec<SharedString> = all.iter().map(|s| s.as_str().into()).collect();
            fr.set_outputs(ModelRc::new(VecModel::from(model)));
            if let Some(tv) = &tv {
                fr.set_tv_output(tv.as_str().into());
            }
            fr.set_screen_title(tv.as_deref().map(scan::pretty_output).unwrap_or("No TV found").into());
            let res = height.map(|h| format!("{h}p")).unwrap_or_default();
            let layout = if all.len() == 1 { "TV only" } else { "Computer + TV" };
            fr.set_screen_detail(
                [res.as_str(), layout].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ").into(),
            );
        }
        Finding::Players { mpv_ok, browser_ok, browser } => {
            fr.set_mpv_ok(mpv_ok);
            fr.set_browser_ok(browser_ok);
            fr.set_browser_name(browser.into());
        }
        Finding::ExtrasDetail(rows) => {
            let rows: Vec<SetupStep> = rows
                .into_iter()
                .map(|(name, ok)| SetupStep {
                    id: name.into(),
                    title: name.into(),
                    sub: if ok { "Set up".into() } else { "Not set · set up in Settings › Accounts".into() },
                    state: if ok { "found" } else { "optional" }.into(),
                    current: false,
                })
                .collect();
            fr.set_extras(ModelRc::new(VecModel::from(rows)));
        }
        Finding::Done => {
            RUN.with_borrow_mut(|r| {
                r.scanning = false;
                if r.page.is_none() && !r.rail {
                    r.focus = "continue".into();
                }
            });
        }
    }
    render(laptop);
}

fn fetch_weather(laptop: &LaptopWindow, place: Place) {
    let units = if laptop.global::<FirstRun>().get_celsius() { Units::Celsius } else { Units::Fahrenheit };
    let weak = laptop.as_weak();
    spawn(async move {
        let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(8)).build().unwrap_or_default();
        let w = tvdash_widgets::weather::fetch(
            &http,
            tvdash_widgets::weather::DEFAULT_BASE,
            (place.latitude, place.longitude),
            units,
            &place.timezone,
        )
        .await;
        let text = match w {
            Ok(w) => {
                let hl = match (w.high, w.low) {
                    (Some(h), Some(l)) => format!(" · H {h:.0}° L {l:.0}°"),
                    _ => String::new(),
                };
                format!("{:.0}°|{}{hl}", w.temperature, w.condition)
            }
            Err(e) => {
                warn!(error = %e, "setup: couldn't fetch weather for the location card");
                String::new()
            }
        };
        on_ui(weak, move |l| {
            let fr = l.global::<FirstRun>();
            let (temp, rest) = text.split_once('|').unwrap_or(("", ""));
            fr.set_loc_weather(temp.into());
            if !rest.is_empty() {
                let tz = RUN.with_borrow(|r| r.guessed.as_ref().map(|p| p.timezone.clone()).unwrap_or_default());
                let detail = if RUN.with_borrow(|r| r.loc_confirmed) { rest.to_string() } else { format!("{rest} · {tz}") };
                fr.set_loc_detail(detail.into());
            }
        });
    });
}

// ── Rendering ───────────────────────────────────────────────────────

fn state_name(s: &StepStatus) -> &'static str {
    match s {
        StepStatus::Checking => "checking",
        StepStatus::Found(_) => "found",
        StepStatus::NeedsYou(_) => "need",
        StepStatus::Optional(_) => "optional",
        StepStatus::Skipped => "skipped",
    }
}

fn render(laptop: &LaptopWindow) {
    let fr = laptop.global::<FirstRun>();
    RUN.with_borrow(|r| {
        fr.set_skipped_summary(skipped_summary(&r.skipped).into());
        let steps: Vec<SetupStep> = StepId::ORDER
            .iter()
            .map(|s| {
                let st = r.statuses.get(s).cloned().unwrap_or(StepStatus::Checking);
                SetupStep {
                    id: s.id().into(),
                    title: s.title().into(),
                    sub: st.text().into(),
                    state: state_name(&st).into(),
                    current: r.page == Some(*s),
                }
            })
            .collect();
        fr.set_steps(ModelRc::new(VecModel::from(steps)));
        let count = |f: fn(&StepStatus) -> bool| {
            r.statuses.iter().filter(|(id, s)| **id != StepId::Look && f(s)).count() as i32
        };
        fr.set_done_count(count(|s| matches!(s, StepStatus::Found(_) | StepStatus::Optional(_) | StepStatus::Skipped)));
        fr.set_need_count(count(|s| matches!(s, StepStatus::NeedsYou(_))));
        fr.set_optional_count(count(|s| matches!(s, StepStatus::Optional(_))));
        fr.set_scanning(r.scanning);
        fr.set_page(r.page.map_or("scan", StepId::id).into());
        fr.set_focus_id(r.focus.as_str().into());
        fr.set_rail_focused(r.rail);
        let eyebrow = match r.page {
            Some(p) => match (r.need_order.iter().position(|s| *s == p), r.statuses.get(&p)) {
                (Some(i), _) => format!("{} OF {} THINGS THAT NEED YOU", i + 1, r.need_order.len()),
                (None, Some(StepStatus::Optional(_))) => "OPTIONAL · REVIEW".into(),
                _ => "FOUND BY TVDASH · REVIEW".into(),
            },
            None => String::new(),
        };
        fr.set_eyebrow(eyebrow.into());
        fr.set_loc_mode(if r.zip_mode { "zip" } else { "guess" }.into());
        fr.set_loc_confirmed(r.loc_confirmed);
        fr.set_zip_typed(r.zip.as_str().into());
        let chars: Vec<SharedString> =
            (0..5).map(|i| r.zip.chars().nth(i).map(|c| c.to_string()).unwrap_or_default().into()).collect();
        fr.set_zip_chars(ModelRc::new(VecModel::from(chars)));
        fr.set_remote_heard(r.heard.as_str().into());
        fr.set_dash_pick(r.dash.as_str().into());
        let skin = crate::intro::Skin::from(DashboardUi::parse(&r.dash));
        fr.set_intro_after_setup(skin.plays_after_setup() && CTX.with_borrow(|c| c.as_ref().is_some_and(|c| c.cfg.startup.intro_on())));
        fr.set_face_pick(r.face.as_str().into());
    });
}

// ── Focus ───────────────────────────────────────────────────────────

/// The page's focusable controls, row by row (footer last).
fn rows(laptop: &LaptopWindow, r: &Run) -> Vec<Vec<String>> {
    let fr = laptop.global::<FirstRun>();
    let s = |v: &[&str]| v.iter().map(|x| (*x).to_string()).collect::<Vec<_>>();
    let footer = s(&["back", "later", "continue"]);
    let Some(page) = r.page else {
        return vec![s(&["continue"])];
    };
    let mut rows = match page {
        StepId::Screens => {
            let mut v = vec![s(&["layout:auto", "layout:tv"])];
            let outs: Vec<String> = fr.get_outputs().iter().map(|o| format!("out:{o}")).collect();
            if outs.len() > 1 {
                v.push(outs);
            }
            v
        }
        StepId::Players => vec![s(&["recheck"])],
        StepId::Plex => vec![s(&["plex:new"])],
        StepId::Remote => {
            if fr.get_remote_linux() && !fr.get_remote_installed() {
                vec![s(&["remote:add", "remote:nokey"])]
            } else {
                vec![s(&["remote:nokey"])]
            }
        }
        StepId::Location if r.zip_mode => vec![
            s(&["k1", "k2", "k3"]),
            s(&["k4", "k5", "k6"]),
            s(&["k7", "k8", "k9"]),
            s(&["kdel", "k0", "kok"]),
        ],
        StepId::Location => vec![s(&["loc:yes", "loc:zip"])],
        StepId::Units => vec![s(&["unit:f", "unit:c"]), s(&["clock:12", "clock:24"])],
        StepId::Streaming | StepId::Extras => vec![],
        StepId::Look => {
            let dash: Vec<String> = fr.get_dashboards().iter().map(|d| format!("dash:{}", d.id)).collect();
            let faces: Vec<String> = ScreensaverConfig::FACES.iter().map(|(id, _)| format!("face:{id}")).collect();
            vec![dash, faces, s(&["back", "finish"])]
        }
    };
    if page != StepId::Look {
        rows.push(if matches!(page, StepId::Streaming | StepId::Extras) { s(&["back", "continue"]) } else { footer });
    }
    rows
}

/// Where focus lands when a page opens.
fn default_focus(laptop: &LaptopWindow, r: &Run) -> String {
    match r.page {
        Some(StepId::Look) => format!("dash:{}", r.dash),
        Some(StepId::Location) if r.zip_mode => "k1".into(),
        Some(StepId::Location) if r.guessed.is_some() && !r.loc_confirmed => "loc:yes".into(),
        Some(StepId::Remote) if laptop.global::<FirstRun>().get_remote_linux()
            && !laptop.global::<FirstRun>().get_remote_installed() =>
        {
            "remote:add".into()
        }
        _ => "continue".into(),
    }
}

fn move_focus(laptop: &LaptopWindow, dir: crate::focus::Dir) {
    use crate::focus::Dir;
    let rows = RUN.with_borrow(|r| rows(laptop, r));
    RUN.with_borrow_mut(|r| {
        if r.rail {
            let i = StepId::ORDER
                .iter()
                .position(|s| r.focus == format!("rail:{}", s.id()))
                .unwrap_or(0);
            match dir {
                Dir::Up if i > 0 => r.focus = format!("rail:{}", StepId::ORDER[i - 1].id()),
                Dir::Down if i + 1 < StepId::ORDER.len() => r.focus = format!("rail:{}", StepId::ORDER[i + 1].id()),
                Dir::Right => {
                    r.rail = false;
                    r.focus = default_focus(laptop, r);
                }
                _ => {}
            }
            return;
        }
        let pos = rows.iter().enumerate().find_map(|(ri, row)| row.iter().position(|c| *c == r.focus).map(|ci| (ri, ci)));
        let Some((ri, ci)) = pos else {
            r.focus = default_focus(laptop, r);
            return;
        };
        match dir {
            Dir::Up if ri > 0 => r.focus = rows[ri - 1][ci.min(rows[ri - 1].len() - 1)].clone(),
            Dir::Down if ri + 1 < rows.len() => r.focus = rows[ri + 1][ci.min(rows[ri + 1].len() - 1)].clone(),
            Dir::Right if ci + 1 < rows[ri].len() => r.focus = rows[ri][ci + 1].clone(),
            Dir::Left if ci > 0 => r.focus = rows[ri][ci - 1].clone(),
            Dir::Left => {
                r.rail = true;
                r.focus = format!("rail:{}", r.page.unwrap_or(StepId::Screens).id());
            }
            _ => {}
        }
    });
    render(laptop);
}

fn hover(laptop: &LaptopWindow, id: &str) {
    let changed = RUN.with_borrow_mut(|r| {
        if r.focus == id {
            return false;
        }
        r.focus = id.to_owned();
        r.rail = id.starts_with("rail:");
        true
    });
    if changed {
        let fr = laptop.global::<FirstRun>();
        fr.set_focus_id(id.into());
        fr.set_rail_focused(id.starts_with("rail:"));
    }
}

// ── Keys ────────────────────────────────────────────────────────────

fn is_key(text: &str, key: Key) -> bool {
    text == SharedString::from(key).as_str()
}

/// A key while setup is up. Always handled (setup owns the remote).
pub fn key(laptop: &LaptopWindow, text: &str) -> bool {
    use crate::focus::Dir;
    let page = RUN.with_borrow(|r| r.page);
    let back = is_key(text, Key::Escape) || is_key(text, Key::Back) || is_key(text, Key::Backspace);

    // The remote test hears Back / F12 instead of acting on them.
    if page == Some(StepId::Remote) && (back || is_key(text, Key::F12)) {
        heard_key(laptop, if is_key(text, Key::F12) { "F12" } else { "Back" });
        return true;
    }
    // Number keys type the ZIP code.
    if page == Some(StepId::Location) && RUN.with_borrow(|r| r.zip_mode) {
        if let Some(d) = text.chars().next().filter(|c| c.is_ascii_digit() && text.len() == 1) {
            activate(laptop, &format!("k{d}"));
            return true;
        }
        if is_key(text, Key::Backspace) {
            activate(laptop, "kdel");
            return true;
        }
    }
    if back {
        if page.is_none() {
            skip_scan(laptop);
        } else {
            go_back(laptop);
        }
        return true;
    }
    let dir = if is_key(text, Key::UpArrow) {
        Some(Dir::Up)
    } else if is_key(text, Key::DownArrow) {
        Some(Dir::Down)
    } else if is_key(text, Key::LeftArrow) {
        Some(Dir::Left)
    } else if is_key(text, Key::RightArrow) {
        Some(Dir::Right)
    } else {
        None
    };
    if let Some(dir) = dir {
        move_focus(laptop, dir);
        return true;
    }
    if text == "\n" || text == "\r" || text == " " || is_key(text, Key::Return) {
        let focus = RUN.with_borrow(|r| r.focus.clone());
        activate(laptop, &focus);
    }
    true
}

/// `tvdash --home` (the F12 shortcut / Windows hotkey) while setup is up.
pub fn on_home(laptop: &LaptopWindow) {
    if RUN.with_borrow(|r| r.page) == Some(StepId::Remote) {
        heard_key(laptop, "F12");
    }
}

fn heard_key(laptop: &LaptopWindow, key: &str) {
    let fr = laptop.global::<FirstRun>();
    let linux = fr.get_remote_linux();
    let installed = fr.get_remote_installed();
    let (msg, ok) = match key {
        "F12" => ("Your remote's Back key will bring you back from streaming apps.".to_string(), true),
        _ if linux => (
            "tvdash heard Back, but streaming apps need F12. Map the remote's Back key to F12 \
             (check what it sends with wev or evtest)."
                .to_string(),
            false,
        ),
        _ => ("tvdash heard Back. In streaming apps it needs F12: map the remote's Back key to F12.".to_string(), false),
    };
    let msg = if ok && linux && !installed {
        "tvdash heard F12. Add the shortcut so it also works inside streaming apps.".to_string()
    } else {
        msg
    };
    fr.set_remote_message(msg.into());
    RUN.with_borrow_mut(|r| {
        r.heard = key.to_owned();
        if ok && (installed || !linux) {
            r.statuses.insert(StepId::Remote, StepStatus::Found("F12 · works".into()));
        }
    });
    render(laptop);
}

// ── Navigation ──────────────────────────────────────────────────────

fn skip_scan(laptop: &LaptopWindow) {
    RUN.with_borrow_mut(|r| {
        r.scanning = false;
        for s in StepId::ORDER {
            if matches!(r.statuses.get(&s), Some(StepStatus::Checking)) {
                let st = match s {
                    StepId::Units | StepId::Streaming | StepId::Extras => {
                        StepStatus::Optional("Set up later in Settings".into())
                    }
                    _ => StepStatus::NeedsYou("Not checked".into()),
                };
                if matches!(st, StepStatus::NeedsYou(_)) && s != StepId::Look && !r.need_order.contains(&s) {
                    r.need_order.push(s);
                }
                r.statuses.insert(s, st);
            }
        }
    });
    continue_next(laptop);
}

fn go_to(laptop: &LaptopWindow, page: Option<StepId>) {
    RUN.with_borrow_mut(|r| {
        if r.page != page {
            r.history.push(r.page);
        }
        r.page = page;
        r.rail = false;
        if page == Some(StepId::Location) {
            r.zip_mode = r.guessed.is_none() && !r.loc_confirmed && !matches!(r.statuses.get(&StepId::Location), Some(StepStatus::Found(_)));
        }
        r.focus = default_focus(laptop, r);
    });
    on_enter(laptop, page);
    render(laptop);
}

fn on_enter(laptop: &LaptopWindow, page: Option<StepId>) {
    let fr = laptop.global::<FirstRun>();
    match page {
        Some(StepId::Plex) => {
            let start = RUN.with_borrow_mut(|r| {
                let need = !matches!(r.statuses.get(&StepId::Plex), Some(StepStatus::Found(_))) && !r.plex_started;
                r.plex_started |= need;
                need
            });
            if start {
                send(Command::SignIn(SourceKind::Plex));
            } else if matches!(RUN.with_borrow(|r| r.statuses.get(&StepId::Plex).cloned()), Some(StepStatus::Found(_)))
                && fr.get_plex_state() != "done"
            {
                fr.set_plex_state("done".into());
                fr.set_plex_message(RUN.with_borrow(|r| r.statuses[&StepId::Plex].text().to_owned()).into());
            }
            set_qr(laptop);
        }
        Some(StepId::Location) => {
            let label = cfg().general.location;
            if RUN.with_borrow(|r| r.guessed.is_none()) && !label.is_empty() && fr.get_loc_label().is_empty() {
                fr.set_loc_label(scan::short_place(&label).into());
                fr.set_loc_detail("Your saved location".into());
            }
        }
        _ => {}
    }
}

fn go_back(laptop: &LaptopWindow) {
    let zip_back = RUN.with_borrow_mut(|r| {
        if r.page == Some(StepId::Location) && r.zip_mode && (r.guessed.is_some() || r.loc_confirmed) {
            r.zip_mode = false;
            r.focus = "loc:zip".into();
            true
        } else {
            false
        }
    });
    if zip_back {
        render(laptop);
        return;
    }
    let prev = RUN.with_borrow_mut(|r| r.history.pop());
    if let Some(prev) = prev {
        RUN.with_borrow_mut(|r| {
            r.page = prev;
            r.rail = false;
            r.focus = default_focus(laptop, r);
        });
        on_enter(laptop, prev);
        render(laptop);
    }
}

fn continue_next(laptop: &LaptopWindow) {
    let next = RUN.with_borrow(|r| scan::next_step(&r.statuses, r.page));
    go_to(laptop, Some(next));
}

fn save_progress(done: bool) {
    let skipped = RUN.with_borrow(|r| r.skipped.clone());
    CTX.with_borrow_mut(|c| {
        if let Some(c) = c {
            c.cfg.setup = SetupConfig { done, skipped: skipped.clone() };
        }
    });
    send(Command::SetSetup(SetupConfig { done, skipped }));
}

// ── Actions ─────────────────────────────────────────────────────────

fn activate(laptop: &LaptopWindow, id: &str) {
    let fr = laptop.global::<FirstRun>();
    let page = RUN.with_borrow(|r| r.page);
    if let Some(step) = id.strip_prefix("rail:") {
        if RUN.with_borrow(|r| r.scanning) {
            return;
        }
        if let Some(step) = StepId::parse(step) {
            go_to(laptop, Some(step));
        }
        return;
    }
    if let Some(rest) = id.strip_prefix("layout:") {
        fr.set_layout_setting(rest.into());
        laptop.global::<Display>().invoke_set_layout_setting(rest.into());
        RUN.with_borrow_mut(|r| {
            if !matches!(r.statuses.get(&StepId::Screens), Some(StepStatus::Found(_))) {
                r.statuses.insert(StepId::Screens, StepStatus::Found(layout_text(rest).into()));
            }
        });
        render(laptop);
        return;
    }
    if let Some(name) = id.strip_prefix("out:") {
        fr.set_tv_output(name.into());
        fr.set_screen_title(scan::pretty_output(name).into());
        send(Command::SetTvOutput(name.to_owned()));
        RUN.with_borrow_mut(|r| {
            r.statuses.insert(StepId::Screens, StepStatus::Found(format!("TV · {}", scan::pretty_output(name))));
        });
        render(laptop);
        return;
    }
    if let Some(ui) = id.strip_prefix("dash:") {
        RUN.with_borrow_mut(|r| r.dash = ui.to_owned());
        render(laptop);
        return;
    }
    if let Some(face) = id.strip_prefix("face:") {
        RUN.with_borrow_mut(|r| r.face = face.to_owned());
        render(laptop);
        return;
    }
    if let Some(k) = id.strip_prefix('k').filter(|k| matches!(*k, "del" | "ok") || k.parse::<u8>().is_ok()) {
        zip_key(laptop, k);
        return;
    }
    match id {
        "continue" => {
            if page.is_none() && RUN.with_borrow(|r| r.scanning) {
                return;
            }
            if page == Some(StepId::Location) && !RUN.with_borrow(|r| r.loc_confirmed || r.zip_mode) {
                confirm_guess(laptop);
            }
            continue_next(laptop);
        }
        "later" => {
            if let Some(p) = page.filter(|p| *p != StepId::Look) {
                RUN.with_borrow_mut(|r| {
                    if !r.skipped.iter().any(|s| s == p.id()) {
                        r.skipped.push(p.id().to_owned());
                    }
                    if !matches!(r.statuses.get(&p), Some(StepStatus::Found(_))) {
                        r.statuses.insert(p, StepStatus::Skipped);
                    }
                });
                save_progress(false);
                continue_next(laptop);
            }
        }
        "back" => go_back(laptop),
        "finish" => finish(laptop),
        "recheck" => {
            let (finding, status) = scan::players_now(&cfg());
            on_finding(laptop, finding);
            RUN.with_borrow_mut(|r| {
                r.statuses.insert(StepId::Players, status);
            });
            render(laptop);
        }
        "plex:new" => {
            RUN.with_borrow_mut(|r| {
                r.plex_started = true;
                r.plex_retried = false;
            });
            fr.set_plex_state("busy".into());
            send(Command::SignIn(SourceKind::Plex));
        }
        "remote:add" => add_f12_shortcut(laptop),
        "remote:nokey" => {
            RUN.with_borrow_mut(|r| {
                r.statuses.insert(StepId::Remote, StepStatus::Found("F12 on a keyboard".into()));
            });
            continue_next(laptop);
        }
        "loc:yes" => {
            confirm_guess(laptop);
            continue_next(laptop);
        }
        "loc:zip" => {
            RUN.with_borrow_mut(|r| {
                r.zip_mode = true;
                r.zip.clear();
                r.focus = "k1".into();
            });
            fr.set_loc_message("".into());
            render(laptop);
        }
        "unit:f" | "unit:c" | "clock:12" | "clock:24" => {
            let d = laptop.global::<Display>();
            match id {
                "unit:f" => d.set_celsius(false),
                "unit:c" => d.set_celsius(true),
                "clock:12" => d.set_h12(true),
                _ => d.set_h12(false),
            }
            fr.set_celsius(d.get_celsius());
            fr.set_h12(d.get_h12());
            d.invoke_changed();
            let text = format!(
                "{} · {}",
                if d.get_celsius() { "°C" } else { "°F" },
                if d.get_h12() { "12-hour" } else { "24-hour" }
            );
            RUN.with_borrow_mut(|r| {
                r.statuses.insert(StepId::Units, StepStatus::Found(text));
            });
            render(laptop);
        }
        _ => {}
    }
}

fn layout_text(setting: &str) -> &'static str {
    match setting {
        "tv" => "TV only",
        _ => "Automatic",
    }
}

fn confirm_guess(laptop: &LaptopWindow) {
    let Some(place) = RUN.with_borrow(|r| r.guessed.clone()) else {
        return;
    };
    set_place(laptop, place);
}

fn set_place(laptop: &LaptopWindow, place: Place) {
    let label = scan::short_place(&place.label);
    send(Command::SetLocation(place.clone()));
    let fr = laptop.global::<FirstRun>();
    fr.set_loc_label(label.as_str().into());
    RUN.with_borrow_mut(|r| {
        r.loc_confirmed = true;
        r.zip_mode = false;
        // The place you picked replaces the time-zone guess ("Yes, that's home" keeps it).
        r.guessed = Some(place.clone());
        r.statuses.insert(StepId::Location, StepStatus::Found(label));
        r.skipped.retain(|s| s != StepId::Location.id());
    });
    fetch_weather(laptop, place);
    render(laptop);
}

fn zip_key(laptop: &LaptopWindow, k: &str) {
    let fr = laptop.global::<FirstRun>();
    if fr.get_loc_busy() {
        return;
    }
    let lookup = RUN.with_borrow_mut(|r| {
        match k {
            "del" => {
                r.zip.pop();
            }
            "ok" => return (r.zip.len() == 5).then(|| r.zip.clone()),
            d if r.zip.len() < 5 => r.zip.push_str(d),
            _ => {}
        }
        None
    });
    if k == "ok" && lookup.is_none() {
        fr.set_loc_message("Enter all five digits".into());
    }
    render(laptop);
    let Some(zip) = lookup else { return };
    fr.set_loc_busy(true);
    let weak = laptop.as_weak();
    spawn(async move {
        let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(8)).build().unwrap_or_default();
        let found =
            tvdash_widgets::weather::geocode(&http, tvdash_widgets::weather::GEOCODING_BASE, &zip).await.map(|v| {
                // Prefer a US match (ZIP codes), else the first.
                let us = v.iter().position(|p| p.label.ends_with("United States")).unwrap_or(0);
                v.into_iter().nth(us)
            });
        on_ui(weak, move |l| {
            let fr = l.global::<FirstRun>();
            fr.set_loc_busy(false);
            match found {
                Ok(Some(place)) => {
                    fr.set_loc_detail(format!("ZIP {zip}").into());
                    set_place(l, place);
                    RUN.with_borrow_mut(|r| r.focus = "continue".into());
                    render(l);
                }
                Ok(None) => fr.set_loc_message(format!("No place found for {zip}").into()),
                Err(e) => fr.set_loc_message(format!("Couldn't look it up: {e}").into()),
            }
        });
    });
}

fn add_f12_shortcut(laptop: &LaptopWindow) {
    let fr = laptop.global::<FirstRun>();
    fr.set_remote_busy(true);
    let weak = laptop.as_weak();
    spawn(async move {
        let result = f12::install().await;
        on_ui(weak, move |l| {
            let fr = l.global::<FirstRun>();
            fr.set_remote_busy(false);
            match result {
                Ok(()) => {
                    info!("setup: F12 shortcut added");
                    fr.set_remote_installed(true);
                    fr.set_remote_message("Shortcut added. Now press your remote's Back key.".into());
                    RUN.with_borrow_mut(|r| {
                        r.statuses.insert(StepId::Remote, StepStatus::Found("F12 shortcut installed".into()));
                        r.focus = "remote:nokey".into();
                    });
                }
                Err(e) => {
                    warn!(error = %e, "setup: couldn't add the F12 shortcut");
                    fr.set_remote_message(format!("Couldn't add the shortcut: {e}").into());
                }
            }
            render(l);
        });
    });
}

/// Plex sign-in progress (from the controller), for the Plex step.
pub fn on_sign_in(laptop: &LaptopWindow, kind: SourceKind, state: &SignInState, server: Option<&str>) {
    if kind != SourceKind::Plex || !is_active(laptop) {
        if kind == SourceKind::Plex && *state == SignInState::Done {
            step_done(laptop, StepId::Plex);
        }
        return;
    }
    let fr = laptop.global::<FirstRun>();
    match state {
        SignInState::Starting => fr.set_plex_state("busy".into()),
        SignInState::Code(code) => {
            fr.set_plex_state("code".into());
            fr.set_plex_code(code.as_str().into());
            let chars: Vec<SharedString> = code.chars().map(|c| c.to_string().into()).collect();
            fr.set_plex_chars(ModelRc::new(VecModel::from(chars)));
        }
        SignInState::Failed(e) => {
            let retry = e.contains("expired") && !RUN.with_borrow(|r| r.plex_retried);
            if retry {
                RUN.with_borrow_mut(|r| r.plex_retried = true);
                send(Command::SignIn(SourceKind::Plex));
            } else {
                fr.set_plex_state("error".into());
                fr.set_plex_message(format!("Sign-in failed: {e}").into());
            }
        }
        SignInState::Done => {
            let name = RUN.with_borrow(|r| r.plex_server.clone()).unwrap_or_else(|| "Plex".into());
            let msg = match server {
                Some(url) => format!("Signed in · connected to {url}"),
                None => "Signed in".into(),
            };
            fr.set_plex_state("done".into());
            fr.set_plex_message(msg.into());
            RUN.with_borrow_mut(|r| {
                r.statuses.insert(StepId::Plex, StepStatus::Found(format!("Signed in · {name}")));
                r.skipped.retain(|s| s != StepId::Plex.id());
                if r.page == Some(StepId::Plex) {
                    r.focus = "continue".into();
                }
            });
            save_progress(false);
            render(laptop);
        }
        SignInState::Cancelled => fr.set_plex_state("idle".into()),
    }
}

/// QR code for plex.tv/link, dark on light.
fn set_qr(laptop: &LaptopWindow) {
    let fr = laptop.global::<FirstRun>();
    if fr.get_plex_has_qr() {
        return;
    }
    let Ok(code) = qrcode::QrCode::new(b"https://plex.tv/link") else { return };
    let w = code.width();
    let colors = code.to_colors();
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(w as u32, w as u32);
    for (px, c) in buf.make_mut_slice().iter_mut().zip(colors) {
        let v = if c == qrcode::Color::Dark { 0x0B } else { 0xE8 };
        *px = Rgba8Pixel { r: v, g: v, b: v, a: 255 };
    }
    fr.set_plex_qr(Image::from_rgba8(buf));
    fr.set_plex_has_qr(true);
}

// ── Finish ──────────────────────────────────────────────────────────

fn finish(laptop: &LaptopWindow) {
    let (dash, face) = RUN.with_borrow(|r| (r.dash.clone(), r.face.clone()));
    let ui = crate::dashboards::usable(DashboardUi::parse(&dash));
    if laptop.global::<Display>().get_dashboard_ui().as_str() != ui.as_str() {
        crate::bridge::display::refresh_dashboard_choices(laptop, ui);
        send(Command::SetDashboardUi(ui));
    }
    let face_cfg = ScreensaverConfig { clock_face: face.clone(), ..Default::default() };
    crate::clock_face::apply_face(laptop, &face_cfg);
    send(Command::SetClockFace(face));
    if laptop.global::<FirstRun>().get_plex_state() != "done" && RUN.with_borrow(|r| r.plex_started) {
        send(Command::CancelSignIn(SourceKind::Plex));
    }
    save_progress(true);
    info!(ui = ui.as_str(), "first-run setup finished");

    laptop.global::<FirstRun>().set_active(false);
    crate::tv_nav::go_home(laptop);
    if cfg().startup.intro_on() {
        laptop.global::<crate::Intro>().set_enabled(true);
        let skin = crate::intro::Skin::from(ui);
        if skin.plays_after_setup() { crate::intro::preview(laptop, skin); }
    }
}


/// "Not set up: Plex, Location" for Settings › Display, or empty.
fn skipped_summary(ids: &[String]) -> String {
    let names: Vec<&str> = ids.iter().filter_map(|id| StepId::parse(id)).map(StepId::title).collect();
    if names.is_empty() { String::new() } else { format!("Not set up: {}", names.join(", ")) }
}

/// A skipped step was set up later from Settings (the controller already saved it).
pub fn step_done(laptop: &LaptopWindow, step: StepId) {
    if is_active(laptop) {
        return;
    }
    let summary = CTX.with_borrow_mut(|c| {
        let c = c.as_mut()?;
        c.cfg.setup.skipped.retain(|s| s != step.id());
        Some(skipped_summary(&c.cfg.setup.skipped))
    });
    if let Some(summary) = summary {
        laptop.global::<FirstRun>().set_skipped_summary(summary.into());
    }
}
