//! Put each window full screen on its configured output (plan §7) and watch
//! for display changes to switch layouts automatically (Part A).
//!
//! Wayland apps can't position windows, but they can request full screen on a
//! specific monitor. Monitors are matched by connector name (`HDMI-A-1`, `eDP-1`).

use std::{cell::RefCell, time::{Duration, Instant}};

#[cfg(target_os = "linux")]
use futures_util::StreamExt;
use slint::{ComponentHandle, Timer};
use slint::winit_030::{
    WinitWindowAccessor,
    winit::{monitor::MonitorHandle, window::Fullscreen},
};
use tokio::sync::mpsc::UnboundedSender;
use tracing::{info, warn};
use tvdash_core::{
    AppEvent, Command, Layout, LayoutSetting,
    config::DisplayConfig,
    layout::{decide, is_internal},
    models::Geometry,
};

use crate::{Accounts, LaptopWindow, SiteEditor, TvWindow, Watch};

#[cfg(target_os = "linux")]
const DEBOUNCE: Duration = Duration::from_secs(3);
const POLL_FALLBACK: Duration = Duration::from_secs(5);
const DEFER_MAX: Duration = Duration::from_secs(30);

/// What switching layouts while running needs.
struct Shell {
    tv: TvWindow,
    display: DisplayConfig,
    fullscreen: bool,
    commands: UnboundedSender<Command>,
    events: UnboundedSender<AppEvent>,
    setting: LayoutSetting,
    cli_override: Option<Layout>,
    last_outputs: Vec<String>,
    defer_started: Option<Instant>,
    defer_timer: Option<Timer>,
}

thread_local! {
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
}

/// Keep what's needed to switch layouts later (call once at startup).
pub fn remember(
    tv: &TvWindow,
    display: &DisplayConfig,
    fullscreen: bool,
    cli_override: Option<Layout>,
    commands: UnboundedSender<Command>,
    events: UnboundedSender<AppEvent>,
) {
    SHELL.set(Some(Shell {
        tv: tv.clone_strong(),
        display: display.clone(),
        fullscreen,
        commands,
        events,
        setting: display.layout,
        cli_override,
        last_outputs: Vec::new(),
        defer_started: None,
        defer_timer: None,
    }));
}

/// Active output names and each one's current pixel height.
/// Returns `None` if the platform can't say (e.g. a non-GNOME Linux session).
pub async fn startup_display_state() -> Option<(Vec<String>, std::collections::HashMap<String, i32>)> {
    #[cfg(target_os = "linux")]
    return startup_display_state_dbus().await;
    #[cfg(windows)]
    return win::display_state();
    #[cfg(not(any(target_os = "linux", windows)))]
    return None;
}

/// Query GNOME Mutter for currently active logical monitor connector names
/// and each active monitor's current pixel height.
/// Returns `None` if Mutter D-Bus isn't available (e.g. non-GNOME session).
#[cfg(target_os = "linux")]
async fn startup_display_state_dbus() -> Option<(Vec<String>, std::collections::HashMap<String, i32>)> {
    let conn = zbus::Connection::session().await.ok()?;
    let reply = conn
        .call_method(
            Some("org.gnome.Mutter.DisplayConfig"),
            "/org/gnome/Mutter/DisplayConfig",
            Some("org.gnome.Mutter.DisplayConfig"),
            "GetCurrentState",
            &(),
        )
        .await
        .ok()?;

    // GetCurrentState returns:
    // (u serial, a((ssss)a(siiddada{sv})a{sv}) monitors, a(iiduba(ssss)a{sv}) logical_monitors, a{sv} properties)
    type MonitorId = (String, String, String, String);
    type Mode = (String, i32, i32, f64, f64, Vec<f64>, std::collections::HashMap<String, zbus::zvariant::OwnedValue>);
    type Monitor = (MonitorId, Vec<Mode>, std::collections::HashMap<String, zbus::zvariant::OwnedValue>);
    type LogicalMonitor = (i32, i32, f64, u32, bool, Vec<MonitorId>, std::collections::HashMap<String, zbus::zvariant::OwnedValue>);

    let (_, monitors, logical_monitors, _): (
        u32,
        Vec<Monitor>,
        Vec<LogicalMonitor>,
        std::collections::HashMap<String, zbus::zvariant::OwnedValue>,
    ) = reply.body().deserialize().ok()?;

    let mut heights = std::collections::HashMap::new();
    for ((connector, _, _, _), modes, _) in monitors {
        for (_, _, height, _, _, _, props) in modes {
            let is_current = props.get("is-current").and_then(|v| bool::try_from(v).ok()).unwrap_or(false);
            if is_current {
                heights.insert(connector.clone(), height);
                break;
            }
        }
    }

    let mut connectors = Vec::new();
    for (_, _, _, _, _, logical_mons, _) in logical_monitors {
        for (connector, _, _, _) in logical_mons {
            if !connectors.contains(&connector) {
                connectors.push(connector);
            }
        }
    }
    Some((connectors, heights))
}

#[cfg(target_os = "linux")]
#[zbus::proxy(
    interface = "org.gnome.Mutter.DisplayConfig",
    default_service = "org.gnome.Mutter.DisplayConfig",
    default_path = "/org/gnome/Mutter/DisplayConfig"
)]
trait DisplayConfigProxy {
    #[zbus(signal)]
    fn monitors_changed(&self) -> zbus::Result<()>;
}

/// Watch for display changes and notify the UI thread after a 3 s debounce.
/// Falls back to 5 s polling if Mutter's D-Bus signal isn't available.
pub async fn watch(events: UnboundedSender<AppEvent>) {
    #[cfg(target_os = "linux")]
    let polling = watch_dbus(&events).await.map_err(|e| {
        warn!(error = %e, "Mutter DisplayConfig watcher unavailable; polling displays every 5 s");
    });
    // Windows: no change signal without a window procedure; polling is cheap.
    #[cfg(not(target_os = "linux"))]
    let polling: Result<(), ()> = Err(());
    if polling.is_err() {
        let mut tick = tokio::time::interval(POLL_FALLBACK);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        tick.tick().await;
        loop {
            tick.tick().await;
            if events.send(AppEvent::DisplaysChanged).is_err() {
                break;
            }
        }
    }
}

#[cfg(target_os = "linux")]
async fn watch_dbus(events: &UnboundedSender<AppEvent>) -> zbus::Result<()> {
    let conn = zbus::Connection::session().await?;
    let proxy = DisplayConfigProxyProxy::new(&conn).await?;
    let mut changes = proxy.receive_monitors_changed().await?;
    while changes.next().await.is_some() {
        // Closing a lid or plugging a TV can fire multiple signals; debounce 3 s.
        let _ = tokio::time::timeout(DEBOUNCE, async {
            while changes.next().await.is_some() {}
        })
        .await;
        if events.send(AppEvent::DisplaysChanged).is_err() {
            break;
        }
    }
    Ok(())
}

/// User changed Settings › Display › Layout (`auto` | `dual` | `tv`).
pub fn apply_layout_setting(laptop: &LaptopWindow, setting: LayoutSetting) {
    SHELL.with_borrow_mut(|shell| {
        if let Some(s) = shell {
            s.setting = setting;
            s.cli_override = None;
        }
    });
    recheck_displays(laptop, true);
}

fn sync_display_ui(laptop: &LaptopWindow, names: &[String], display: &DisplayConfig) {
    let (tv_pick, laptop_pick) = resolve_outputs(names, &display.tv_output, &display.laptop_output);
    let tv_name = tv_pick
        .and_then(|(i, _)| names.get(i))
        .cloned()
        .unwrap_or_else(|| display.tv_output.clone());
    let laptop_name = laptop_pick
        .and_then(|(i, _)| names.get(i))
        .cloned()
        .unwrap_or_else(|| display.laptop_output.clone());
    let disp = laptop.global::<crate::Display>();
    disp.set_tv_output(tv_name.into());
    disp.set_laptop_output(laptop_name.into());
    disp.set_can_swap_screens(names.len() >= 2);
}

/// Swap the TV and dashboard monitors, persist to config, and re-place windows immediately.
pub fn swap_screens(laptop: &LaptopWindow) {
    let laptop_weak = laptop.as_weak();
    let _ = slint::spawn_local(async move {
        let Some(laptop) = laptop_weak.upgrade() else { return };
        let names: Vec<String> = match laptop.window().winit_window().await {
            Ok(w) => w.available_monitors().filter_map(|m| m.name()).collect(),
            Err(_) => SHELL.with_borrow(|s| s.as_ref().map(|x| x.last_outputs.clone()).unwrap_or_default()),
        };
        if names.len() < 2 {
            return;
        }
        let updated = SHELL.with_borrow_mut(|shell| {
            let Some(s) = shell else { return None };
            s.last_outputs = names.clone();
            let (tv_pick, laptop_pick) = resolve_outputs(&names, &s.display.tv_output, &s.display.laptop_output);
            let cur_tv = tv_pick.and_then(|(i, _)| names.get(i)).cloned()?;
            let cur_laptop = laptop_pick.and_then(|(i, _)| names.get(i)).cloned()?;
            if cur_tv == cur_laptop {
                return None;
            }
            s.display.tv_output = cur_laptop;
            s.display.laptop_output = cur_tv;
            let _ = s.commands.send(Command::SetDisplayOutputs {
                tv_output: s.display.tv_output.clone(),
                laptop_output: s.display.laptop_output.clone(),
            });
            sync_display_ui(&laptop, &names, &s.display);
            Some((s.tv.clone_strong(), s.display.clone(), s.fullscreen, s.commands.clone()))
        });
        if let Some((tv, display, fullscreen, commands)) = updated {
            match crate::tv_nav::current(&laptop) {
                Layout::Dual => place(&tv, &laptop, &display, fullscreen, commands),
                Layout::Tv => place_tv_only(&laptop, &display, fullscreen, commands),
            }
        }
    });
}

/// Called on the UI thread when `AppEvent::DisplaysChanged` arrives.
pub fn on_displays_changed(laptop: &LaptopWindow) {
    recheck_displays(laptop, false);
}

fn has_unsaved_or_search(laptop: &LaptopWindow) -> bool {
    !laptop.global::<Watch>().get_query().is_empty()
        || laptop.global::<SiteEditor>().get_open()
        || !laptop.global::<Accounts>().get_editing().is_empty()
}

fn recheck_displays(laptop: &LaptopWindow, force_eval: bool) {
    let laptop_weak = laptop.as_weak();
    let _ = slint::spawn_local(async move {
        let Some(laptop) = laptop_weak.upgrade() else { return };
        let window = match laptop.window().winit_window().await {
            Ok(w) => w,
            Err(_) => return,
        };
        // Refresh which outputs are built-in panels before deciding.
        #[cfg(windows)]
        let _ = win::display_state();
        let names: Vec<String> = window
            .available_monitors()
            .filter_map(|m| m.name())
            .collect();

        enum Action {
            None,
            Switch { layout: Layout, toast: Option<&'static str> },
            Defer,
        }

        let action = SHELL.with_borrow_mut(|shell| {
            let Some(s) = shell else { return Action::None };
            if !force_eval && s.last_outputs == names {
                return Action::None;
            }
            s.last_outputs = names.clone();
            sync_display_ui(&laptop, &names, &s.display);

            let decision = decide(
                s.setting,
                &names,
                &s.display.tv_output,
                &s.display.laptop_output,
            );
            let _ = s.events.send(AppEvent::TvConnected(decision.tv_connected));

            let target = s.cli_override.unwrap_or(decision.layout);
            let current = crate::tv_nav::current(&laptop);
            if target == current {
                s.defer_started = None;
                s.defer_timer = None;
                return Action::None;
            }

            // Respect switch_while_running = false when in auto mode (unless user just changed the setting).
            if !force_eval && s.setting == LayoutSetting::Auto && !s.display.switch_while_running {
                return Action::None;
            }

            if !force_eval && has_unsaved_or_search(&laptop) {
                let started = *s.defer_started.get_or_insert_with(Instant::now);
                if started.elapsed() < DEFER_MAX {
                    return Action::Defer;
                }
            }
            s.defer_started = None;
            s.defer_timer = None;

            let toast = if !force_eval && s.setting == LayoutSetting::Auto {
                Some(match target {
                    Layout::Tv => "Switched to TV only — laptop screen is off",
                    Layout::Dual => "Switched to two screens — laptop screen is back",
                })
            } else {
                None
            };
            Action::Switch { layout: target, toast }
        });

        match action {
            Action::None => {}
            Action::Defer => {
                let weak = laptop.as_weak();
                let timer = Timer::default();
                timer.start(slint::TimerMode::SingleShot, Duration::from_secs(1), move || {
                    if let Some(l) = weak.upgrade() {
                        recheck_displays(&l, false);
                    }
                });
                SHELL.with_borrow_mut(|shell| {
                    if let Some(s) = shell {
                        s.defer_timer = Some(timer);
                    }
                });
            }
            Action::Switch { layout, toast } => {
                switch_layout(&laptop, layout);
                if let Some(msg) = toast {
                    SHELL.with_borrow(|shell| {
                        if let Some(s) = shell {
                            let _ = s.events.send(AppEvent::Toast(msg.into()));
                        }
                    });
                }
            }
        }
    });
}

/// Switch between two screens and TV only while running.
pub fn switch_layout(laptop: &LaptopWindow, layout: Layout) {
    SHELL.with_borrow(|shell| {
        let Some(s) = shell else { return };
        if crate::tv_nav::current(laptop) == layout {
            return;
        }
        info!(?layout, "switching layout");
        crate::tv_nav::set_layout(laptop, layout);
        match layout {
            Layout::Tv => {
                let _ = s.tv.hide();
                if !s.fullscreen {
                    laptop.window().set_size(slint::LogicalSize::new(1920.0, 1080.0));
                }
                spawn_placement(
                    laptop,
                    "tv",
                    s.display.tv_output.clone(),
                    s.display.laptop_output.clone(),
                    s.fullscreen,
                    Some(s.commands.clone()),
                    Some(laptop.as_weak()),
                );
            }
            Layout::Dual => {
                if let Err(e) = s.tv.show() {
                    warn!(error = %e, "couldn't show the TV window");
                }
                if !s.fullscreen {
                    laptop.window().set_size(slint::LogicalSize::new(1600.0, 1000.0));
                }
                place(&s.tv, laptop, &s.display, s.fullscreen, s.commands.clone());
            }
        }
        let _ = s.commands.send(Command::SetLayout(layout));
        laptop.window().request_redraw();
        s.tv.window().request_redraw();
    });
}

/// `commands` receives the TV output's geometry (for placing the streaming browser).
pub fn place(
    tv: &TvWindow,
    laptop: &LaptopWindow,
    display: &DisplayConfig,
    fullscreen: bool,
    commands: UnboundedSender<Command>,
) {
    spawn_placement(tv, "tv", display.tv_output.clone(), display.laptop_output.clone(), fullscreen, Some(commands), None);
    spawn_placement(
        laptop,
        "laptop",
        display.laptop_output.clone(),
        display.tv_output.clone(),
        fullscreen,
        None,
        Some(laptop.as_weak()),
    );
}

/// TV-only layout: the main window goes full screen on the TV output.
pub fn place_tv_only(
    laptop: &LaptopWindow,
    display: &DisplayConfig,
    fullscreen: bool,
    commands: UnboundedSender<Command>,
) {
    spawn_placement(
        laptop,
        "tv",
        display.tv_output.clone(),
        display.laptop_output.clone(),
        fullscreen,
        Some(commands),
        Some(laptop.as_weak()),
    );
}

/// Desktop (logical) geometry. winit reports Wayland outputs as logical × scale.
fn geometry(m: &MonitorHandle) -> Geometry {
    let scale = m.scale_factor();
    let pos = m.position().to_logical::<i32>(scale);
    let size = m.size().to_logical::<u32>(scale);
    Geometry { x: pos.x, y: pos.y, width: size.width, height: size.height }
}

fn spawn_placement<C: ComponentHandle + 'static>(
    component: &C,
    role: &'static str,
    output: String,
    other_output: String,
    fullscreen: bool,
    // Set for the TV window only.
    tv_commands: Option<UnboundedSender<Command>>,
    laptop_for_ui: Option<slint::Weak<LaptopWindow>>,
) {
    let is_tv = tv_commands.is_some();
    let component = component.clone_strong();
    let spawned = slint::spawn_local(async move {
        let window = match component.window().winit_window().await {
            Ok(w) => w,
            Err(e) => {
                warn!(role, error = %e, "no winit window; can't place it");
                return;
            }
        };

        let monitors: Vec<MonitorHandle> = window.available_monitors().collect();
        if is_tv {
            // Logged once, so config.toml's [display] names are easy to fill in.
            for m in &monitors {
                info!(
                    name = m.name().as_deref().unwrap_or("?"),
                    size = ?m.size(),
                    scale = m.scale_factor(),
                    "available monitor"
                );
            }
            // Nobody should see a mouse pointer on the TV.
            window.set_cursor_visible(false);
        } else {
            // Back on the laptop panel after a layout switch.
            window.set_cursor_visible(true);
        }

        let names: Vec<String> = monitors.iter().map(|m| m.name().unwrap_or_default()).collect();
        if let Some(l) = laptop_for_ui.as_ref().and_then(|w| w.upgrade()) {
            let (tv_cfg, laptop_cfg) = if is_tv { (&output, &other_output) } else { (&other_output, &output) };
            let disp = DisplayConfig {
                tv_output: tv_cfg.clone(),
                laptop_output: laptop_cfg.clone(),
                ..Default::default()
            };
            sync_display_ui(&l, &names, &disp);
        }
        let picked = if is_tv {
            resolve_outputs(&names, &output, &other_output).0
        } else {
            resolve_outputs(&names, &other_output, &output).1
        };
        let target = match picked {
            Some((i, exact)) => {
                if !exact {
                    warn!(
                        role,
                        configured = %output,
                        using = %names[i],
                        "configured output not found; picked one automatically \
                         (set [display] in config.toml to make it explicit)"
                    );
                }
                monitors.into_iter().nth(i)
            }
            None => None,
        };
        if let (Some(m), Some(tx)) = (&target, &tv_commands) {
            let g = geometry(m);
            info!(?g, "TV output geometry");
            let _ = tx.send(Command::TvGeometry(g));
            if let Some(name) = m.name() {
                let _ = tx.send(Command::TvOutput(name));
            }
        }

        if !fullscreen {
            info!(role, "windowed mode; not going full screen");
            return;
        }

        match target {
            Some(m) => {
                info!(role, output = %output, "full screen on configured output");
                window.set_fullscreen(Some(Fullscreen::Borderless(Some(m))));
            }
            None => {
                warn!(
                    role,
                    output = %output,
                    "configured output not found; going full screen on the current display \
                     (check [display] in config.toml against the monitor list above)"
                );
                window.set_fullscreen(Some(Fullscreen::Borderless(None)));
            }
        }
    });
    if let Err(e) = spawned {
        warn!(role, error = %e, "couldn't schedule window placement");
    }
}

/// Index of the monitor to use, and whether it matched the configured name.
/// Without an exact match: the laptop window takes the built-in panel and the
/// TV window the first external output.
fn pick_output(names: &[String], configured: &str, is_tv: bool) -> Option<(usize, bool)> {
    if let Some(i) = names.iter().position(|n| n == configured) {
        return Some((i, true));
    }
    names.iter().position(|n| is_internal(n) != is_tv).map(|i| (i, false))
}

/// Resolve `(tv_pick, laptop_pick)` together so two external monitors never collide on fallback.
fn resolve_outputs(
    names: &[String],
    tv_cfg: &str,
    laptop_cfg: &str,
) -> (Option<(usize, bool)>, Option<(usize, bool)>) {
    let tv = pick_output(names, tv_cfg, true).or_else(|| {
        if names.len() >= 2 { Some((1, false)) } else { None }
    });
    let tv_idx = tv.map(|(i, _)| i);
    let laptop = if let Some(i) = names.iter().position(|n| n == laptop_cfg) {
        Some((i, true))
    } else if let Some(i) = names.iter().position(|n| is_internal(n))
        && Some(i) != tv_idx
    {
        Some((i, false))
    } else {
        (0..names.len()).find(|&i| Some(i) != tv_idx).map(|i| (i, false))
    };
    (tv, laptop)
}

/// Windows: active outputs from `QueryDisplayConfig`, named like winit names them
/// (`\\.\DISPLAY1`), with built-in panels recorded via `layout::set_internal_outputs`.
#[cfg(windows)]
mod win {
    use std::collections::HashMap;

    use tracing::debug;
    use windows_sys::Win32::{
        Devices::Display::{
            DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
            DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
            DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
        },
        Foundation::ERROR_SUCCESS,
    };

    pub fn display_state() -> Option<(Vec<String>, HashMap<String, i32>)> {
        let (paths, modes) = query()?;
        let mut names = Vec::new();
        let mut heights = HashMap::new();
        let mut internal = Vec::new();
        for path in &paths {
            let Some(name) = source_name(path) else { continue };
            let tech = path.targetInfo.outputTechnology;
            if tech == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL
                || tech == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED
                || tech == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED
            {
                internal.push(name.clone());
            }
            // SAFETY: reading the plain index variant of the source-info union.
            let mode_idx = unsafe { path.sourceInfo.Anonymous.modeInfoIdx } as usize;
            if let Some(mode) = modes.get(mode_idx)
                && mode.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE
            {
                // SAFETY: infoType says this mode holds a source mode.
                let height = unsafe { mode.Anonymous.sourceMode.height };
                heights.insert(name.clone(), height as i32);
            }
            if !names.contains(&name) {
                names.push(name);
            }
        }
        debug!(?names, ?internal, "Windows display paths");
        tvdash_core::layout::set_internal_outputs(internal);
        Some((names, heights))
    }

    fn query() -> Option<(Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>)> {
        // The display set can change between the two calls; retry a few times.
        for _ in 0..3 {
            let (mut n_paths, mut n_modes) = (0u32, 0u32);
            // SAFETY: out-pointers to two u32 counts.
            if unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n_paths, &mut n_modes) } != ERROR_SUCCESS
            {
                return None;
            }
            // SAFETY: both structs are plain C data; all-zero is a valid value.
            let mut paths: Vec<DISPLAYCONFIG_PATH_INFO> = vec![unsafe { std::mem::zeroed() }; n_paths as usize];
            let mut modes: Vec<DISPLAYCONFIG_MODE_INFO> = vec![unsafe { std::mem::zeroed() }; n_modes as usize];
            // SAFETY: the buffers hold the counts passed in; Windows writes back how many it used.
            let status = unsafe {
                QueryDisplayConfig(
                    QDC_ONLY_ACTIVE_PATHS,
                    &mut n_paths,
                    paths.as_mut_ptr(),
                    &mut n_modes,
                    modes.as_mut_ptr(),
                    std::ptr::null_mut(),
                )
            };
            if status == ERROR_SUCCESS {
                paths.truncate(n_paths as usize);
                modes.truncate(n_modes as usize);
                return Some((paths, modes));
            }
        }
        None
    }

    /// GDI name of the path's source (`\\.\DISPLAY1`), which is what winit reports.
    fn source_name(path: &DISPLAYCONFIG_PATH_INFO) -> Option<String> {
        // SAFETY: plain C struct; all-zero is valid before the header is filled in.
        let mut req: DISPLAYCONFIG_SOURCE_DEVICE_NAME = unsafe { std::mem::zeroed() };
        req.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
        req.header.size = std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
        req.header.adapterId = path.sourceInfo.adapterId;
        req.header.id = path.sourceInfo.id;
        // SAFETY: `req` is a correctly sized and typed request.
        if unsafe { DisplayConfigGetDeviceInfo(&mut req.header) } != ERROR_SUCCESS as i32 {
            return None;
        }
        let raw = &req.viewGdiDeviceName;
        let len = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
        Some(String::from_utf16_lossy(&raw[..len]))
    }
}

#[cfg(test)]
mod tests {
    use super::pick_output;

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn exact_name_wins() {
        let n = names(&["eDP-1", "HDMI-1", "DP-2"]);
        assert_eq!(pick_output(&n, "DP-2", true), Some((2, true)));
        assert_eq!(pick_output(&n, "eDP-1", false), Some((0, true)));
    }

    #[test]
    fn falls_back_to_internal_and_external() {
        // The default config says HDMI-A-1, but this machine calls it HDMI-1.
        let n = names(&["eDP-1", "HDMI-1"]);
        assert_eq!(pick_output(&n, "HDMI-A-1", true), Some((1, false)));
        assert_eq!(pick_output(&n, "eDP-2", false), Some((0, false)));
        // Only one screen: the TV gets nothing to pick; it stays where it opened.
        assert_eq!(pick_output(&names(&["eDP-1"]), "HDMI-A-1", true), None);
    }

    #[test]
    fn two_external_monitors_never_collide() {
        let n = names(&["DP-1", "HDMI-1"]);
        let (tv, laptop) = super::resolve_outputs(&n, "HDMI-A-1", "eDP-1");
        assert_eq!(tv, Some((0, false)));
        assert_eq!(laptop, Some((1, false)));
    }
}
