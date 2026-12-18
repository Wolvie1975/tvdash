//! Streaming sites in a dedicated, full-screen browser profile (M4).
//!
//! ```text
//! brave-browser --user-data-dir=$HOME/.local/share/tvdash/browser \
//!   --app=<url> --start-fullscreen --no-first-run
//! ```
//!
//! Placement: native Wayland windows can't choose an output, so by default Chrome
//! runs through XWayland (`--ozone-platform=x11`) with `--window-position` set to
//! the TV's position, which GNOME honours for X11 windows.
//!
//! The browser runs in its own process group; [`Browser::close`] sends SIGTERM to
//! the whole group (Chrome saves cookies and sign-ins on SIGTERM), then SIGKILL if
//! it hasn't exited after a few seconds.
//!
//! Any Chromium-based browser works if it has Widevine DRM: Brave (enable it when
//! prompted), Google Chrome, Edge, Vivaldi. Fedora's `chromium` lacks Widevine, so
//! streaming sites won't play in it. Firefox works with DRM enabled.
//!
//! Windows: there are no process groups or signals. [`Browser::close`] asks the
//! browser to close with `taskkill /PID` (Chrome saves its profile on WM_CLOSE),
//! then ends the whole tree with `taskkill /F /T`.

use std::{
    path::{Path, PathBuf},
    process::{ExitStatus, Stdio},
    time::{Duration, Instant},
};

use thiserror::Error;
use tokio::process::{Child, Command};
use tracing::{info, warn};
use tvdash_core::models::Geometry;

#[derive(Debug, Error)]
pub enum BrowserError {
    #[error("couldn't create the browser profile at {path}: {source}")]
    Profile {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{binary} isn't installed. Install it, or set [browser] binary in config.toml")]
    NotInstalled { binary: String },
    #[error("couldn't start {binary}: {source}")]
    Spawn {
        binary: String,
        #[source]
        source: std::io::Error,
    },
}

pub type Result<T> = std::result::Result<T, BrowserError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserKind {
    /// Brave, Chrome, Edge, Vivaldi, Chromium: anything Chromium-based.
    Chromium,
    Firefox,
}

/// The streaming browser's name for on-screen text ("Edge", "Brave", …).
pub fn display_name(binary: &str) -> &'static str {
    let name = Path::new(binary).file_name().and_then(|n| n.to_str()).unwrap_or(binary).to_ascii_lowercase();
    if name.contains("msedge") || name.contains("microsoft-edge") {
        "Edge"
    } else if name.contains("brave") {
        "Brave"
    } else if name.contains("chrome") {
        "Chrome"
    } else if name.contains("vivaldi") {
        "Vivaldi"
    } else if name.contains("firefox") {
        "Firefox"
    } else {
        "the browser"
    }
}

/// Brave ships Widevine switched off and asks before enabling it.
pub fn is_brave(binary: &str) -> bool {
    Path::new(binary).file_name().and_then(|n| n.to_str()).unwrap_or(binary).contains("brave")
}

impl BrowserKind {
    pub fn detect(binary: &str) -> Self {
        let name = Path::new(binary).file_name().and_then(|n| n.to_str()).unwrap_or(binary);
        if name.contains("firefox") { Self::Firefox } else { Self::Chromium }
    }
}

/// The browser to run for `[browser] binary`.
/// - Windows: `auto` (or empty, or the Linux default `brave-browser` copied over) picks Edge
///   (always installed; PlayReady allows 4K), then Chrome, and never Brave (newer Brave builds
///   keep stale copies of the back pill's worker).
/// - Linux/Unix: `auto` (or empty, or `brave-browser`) probes `PATH` for common Widevine-capable
///   Chromium browsers (`brave-browser`, `brave`, `brave-origin`, Chrome, Edge, Vivaldi), falling
///   back to `brave-browser` if none are found.
/// - Any other path or executable name typed in is used as given.
pub fn resolve_binary(configured: &str) -> String {
    #[cfg(windows)]
    let find = find_windows_browser;
    #[cfg(not(windows))]
    let find = find_linux_browser;
    resolve_with(configured, cfg!(windows), find)
}

/// [`resolve_binary`] with the platform and browser search passed in (for tests).
fn resolve_with(configured: &str, windows: bool, find: impl FnOnce() -> Option<PathBuf>) -> String {
    let configured = configured.trim();
    let auto = configured.is_empty() || configured.eq_ignore_ascii_case("auto");
    if auto || configured == "brave-browser" {
        if let Some(found) = find() {
            return found.to_string_lossy().into_owned();
        }
        if windows {
            warn!("no Edge or Chrome found; set [browser] binary in config.toml");
            return "msedge.exe".into();
        }
        return "brave-browser".into();
    }
    if windows && is_brave(configured) {
        warn!(binary = configured, "tvdash on Windows is meant to use Edge; [browser] binary points at Brave");
    }
    configured.to_owned()
}

/// The profile folder to give `binary`. A profile Brave created stays Brave's: any other browser
/// gets the sibling `<profile>-edge` instead (the Brave one is left alone), so after the move to
/// Edge each app is signed in to once more.
pub fn effective_profile(binary: &str, profile: &Path) -> PathBuf {
    let other = sibling_profile(binary, profile, is_brave_profile(profile));
    if other != profile {
        static LOGGED: std::sync::Once = std::sync::Once::new();
        LOGGED.call_once(|| {
            info!(
                brave = %profile.display(),
                using = %other.display(),
                "Brave profile found; {} uses another one instead (sign in to each app once)",
                display_name(binary)
            );
        });
    }
    other
}

fn sibling_profile(binary: &str, profile: &Path, made_by_brave: bool) -> PathBuf {
    if !made_by_brave || is_brave(binary) {
        return profile.to_path_buf();
    }
    let mut name = profile.file_name().map(|n| n.to_os_string()).unwrap_or_else(|| "browser".into());
    name.push("-edge");
    profile.with_file_name(name)
}

/// Whether Brave created this profile (its `Local State` has a top-level `brave` key).
pub fn is_brave_profile(profile: &Path) -> bool {
    std::fs::read_to_string(profile.join("Local State")).is_ok_and(|s| local_state_is_brave(&s))
}

fn local_state_is_brave(local_state: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(local_state).is_ok_and(|v| v.get("brave").is_some())
}

/// Edge (App Paths, then Program Files), then Chrome.
#[cfg(windows)]
fn find_windows_browser() -> Option<PathBuf> {
    let roots: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .iter()
        .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
        .collect();
    let find = |app: &str| roots.iter().map(|root| root.join(app)).find(|p| p.is_file());
    app_path("msedge.exe")
        .or_else(|| find(r"Microsoft\Edge\Application\msedge.exe"))
        .or_else(|| find(r"Google\Chrome\Application\chrome.exe"))
}

/// Widevine-capable Chromium browsers on Linux, in preference order.
/// Covers Fedora/Ubuntu (`brave-browser`), Arch/CachyOS (`brave`, `brave-origin`), Chrome, Edge,
/// and Vivaldi. Distro `chromium` is omitted because it lacks Widevine DRM.
#[cfg(not(windows))]
const LINUX_BROWSERS: &[&str] = &[
    "brave-browser",
    "brave",
    "brave-origin",
    "brave-browser-beta",
    "brave-beta",
    "google-chrome-stable",
    "google-chrome",
    "microsoft-edge-stable",
    "microsoft-edge",
    "vivaldi-stable",
    "vivaldi",
];

#[cfg(not(windows))]
fn find_linux_browser() -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    let dirs: Vec<PathBuf> = std::env::split_paths(&path_var).collect();
    find_in_dirs(LINUX_BROWSERS, &dirs)
}

#[cfg(not(windows))]
fn find_in_dirs(candidates: &[&str], dirs: &[PathBuf]) -> Option<PathBuf> {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    for name in candidates {
        for dir in dirs {
            let full = dir.join(name);
            let Ok(meta) = std::fs::metadata(&full) else { continue };
            if !meta.is_file() {
                continue;
            }
            #[cfg(unix)]
            if meta.permissions().mode() & 0o111 == 0 {
                continue;
            }
            return Some(full);
        }
    }
    None
}

/// `HKLM` / `HKCU` `…\CurrentVersion\App Paths\<exe>` (default value).
#[cfg(windows)]
fn app_path(exe: &str) -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    let key: Vec<u16> = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe}")
        .encode_utf16()
        .chain(Some(0))
        .collect();
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let mut buf = [0u16; 1024];
        let mut size = (buf.len() * 2) as u32;
        // SAFETY: key is NUL-terminated; buf/size describe a valid writable buffer.
        let rc = unsafe {
            RegGetValueW(
                root,
                key.as_ptr(),
                std::ptr::null(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if rc == 0 {
            let len = (size as usize / 2).saturating_sub(1).min(buf.len());
            let path = PathBuf::from(String::from_utf16_lossy(&buf[..len]).trim_matches('"'));
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct BrowserOptions {
    pub binary: String,
    pub profile_dir: PathBuf,
    /// Chromium only: run through XWayland so the position below is honoured.
    pub use_xwayland: bool,
    /// Where to open (the TV output). `None` = wherever the desktop puts it.
    pub geometry: Option<Geometry>,
    /// False for development on one display.
    pub fullscreen: bool,
}

fn back_pill_extension_dir() -> Option<PathBuf> {
    // Prefer the workspace copy when running from a checkout, even if an older RPM is installed.
    // The Windows zip puts it next to tvdash.exe.
    let beside_exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("back-pill")));
    let candidates = [PathBuf::from("extras/back-pill"), PathBuf::from("/usr/share/tvdash/back-pill")];
    for dir in candidates.into_iter().chain(beside_exe) {
        if dir.join("manifest.json").is_file() {
            return Some(std::fs::canonicalize(&dir).map(strip_verbatim).unwrap_or(dir));
        }
    }
    None
}

/// Windows `canonicalize` returns `\\?\C:\...`, which Chromium's flags don't accept.
fn strip_verbatim(p: PathBuf) -> PathBuf {
    match p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => p,
    }
}

pub fn build_args(opts: &BrowserOptions, url: &str) -> Vec<String> {
    build_args_with(opts, url, back_pill_extension_dir())
}

/// Chromium (Brave, Edge) never registers an unpacked extension's service worker again once it
/// has one, even when the extension's version and files change and the browser restarts: the
/// old worker keeps running, and the pill shows its "Reload needed" card. So each pill version is
/// loaded from its own copy, `<profile_dir's folder>/back-pill/<version>`, a path (and so an
/// extension id) the browser hasn't seen. The copy is refreshed on every launch (so content-script
/// edits show at once) and other versions' copies are removed.
pub fn prepare_back_pill(src: &Path, profile: &Path) -> std::io::Result<PathBuf> {
    let manifest = std::fs::read_to_string(src.join("manifest.json"))?;
    let version = serde_json::from_str::<serde_json::Value>(&manifest)
        .ok()
        .and_then(|v| v.get("version")?.as_str().map(str::to_owned))
        .filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '.'))
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "back pill manifest has no version"))?;
    let base = profile.parent().unwrap_or(profile).join("back-pill");
    let dest = base.join(&version);
    std::fs::create_dir_all(&dest)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            std::fs::copy(entry.path(), dest.join(entry.file_name()))?;
        }
    }
    for old in std::fs::read_dir(&base)?.flatten() {
        if old.file_name() != version.as_str() {
            let _ = std::fs::remove_dir_all(old.path());
        }
    }
    Ok(std::fs::canonicalize(&dest).map(strip_verbatim).unwrap_or(dest))
}

fn build_args_with(opts: &BrowserOptions, url: &str, back_pill: Option<PathBuf>) -> Vec<String> {
    let profile = opts.profile_dir.display();
    match BrowserKind::detect(&opts.binary) {
        BrowserKind::Chromium => {
            let mut a = vec![
                format!("--user-data-dir={profile}"),
                format!("--app={url}"),
                "--no-first-run".into(),
                "--no-default-browser-check".into(),
                "--disable-session-crashed-bubble".into(),
                "--autoplay-policy=no-user-gesture-required".into(),
                "--class=tvdash-browser".into(),
            ];
            if let Some(ext_dir) = back_pill {
                a.push(format!("--load-extension={}", ext_dir.display()));
                // Edge 158 switches unpacked extensions off unless developer mode is on
                // (DISABLE_UNSUPPORTED_DEVELOPER_EXTENSION), once its feature rollout reaches the
                // profile: the back pill would load but never run.
                if display_name(&opts.binary) == "Edge" {
                    a.push("--disable-features=msTieUnpackedExtensionsToDevMode".into());
                }
            }
            if opts.fullscreen {
                a.push("--start-fullscreen".into());
            }
            if opts.use_xwayland && cfg!(target_os = "linux") {
                a.push("--ozone-platform=x11".into());
            }
            if let Some(g) = opts.geometry {
                a.push(format!("--window-position={},{}", g.x, g.y));
                a.push(format!("--window-size={},{}", g.width, g.height));
            }
            a
        }
        BrowserKind::Firefox => {
            // Firefox can't be positioned; it opens where GNOME puts it.
            let mut a = vec!["--new-instance".into(), "--profile".into(), profile.to_string()];
            if opts.fullscreen {
                a.push("--kiosk".into());
            }
            a.push(url.into());
            a
        }
    }
}

/// A running browser. Dropping it kills the process group unless [`Browser::detach`] is called.
pub struct Browser {
    child: Option<Child>,
    pgid: Option<i32>,
    started: Instant,
    detached: bool,
    /// Site name, for logs and the UI.
    pub site: String,
}

/// Process control: signals and process groups on Unix, `taskkill` on Windows.
#[cfg(unix)]
mod proc {
    pub fn is_alive(pid: i32) -> bool {
        // SAFETY: kill(pid, 0) checks process existence without sending a signal.
        unsafe { libc::kill(pid, 0) == 0 }
    }

    /// SIGTERM the main process only, so it can flush cookies/storage before
    /// tearing down its helpers.
    pub fn ask_to_close(pid: i32) {
        // SAFETY: plain syscall on the browser's main process.
        unsafe {
            libc::kill(pid, libc::SIGTERM);
        }
    }

    /// SIGKILL the whole process group the browser was started in.
    pub fn kill_tree(pgid: i32) {
        // SAFETY: plain syscall; a negative pid targets the process group we created.
        unsafe {
            libc::kill(-pgid, libc::SIGKILL);
        }
    }

    pub fn own_group(cmd: &mut tokio::process::Command) {
        cmd.process_group(0); // own group, so close() reaches every helper process
    }
}

#[cfg(windows)]
mod proc {
    use std::os::windows::process::CommandExt;

    use windows_sys::Win32::{
        Foundation::{CloseHandle, STILL_ACTIVE},
        System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    };

    /// No console window flashing up for `taskkill`.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub fn is_alive(pid: i32) -> bool {
        // SAFETY: OpenProcess/GetExitCodeProcess with a valid out-pointer; the handle is closed.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid as u32);
            if handle.is_null() {
                return false;
            }
            let mut code = 0u32;
            let ok = GetExitCodeProcess(handle, &mut code) != 0;
            CloseHandle(handle);
            ok && code == STILL_ACTIVE as u32
        }
    }

    fn taskkill(args: &[&str]) {
        let _ = std::process::Command::new("taskkill")
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }

    /// `taskkill /PID` without `/F` sends WM_CLOSE, so Chrome saves its profile.
    pub fn ask_to_close(pid: i32) {
        taskkill(&["/PID", &pid.to_string()]);
    }

    /// End the browser and every helper it started.
    pub fn kill_tree(pid: i32) {
        if is_alive(pid) {
            taskkill(&["/F", "/T", "/PID", &pid.to_string()]);
        }
    }

    pub fn own_group(_cmd: &mut tokio::process::Command) {}
}

fn is_pid_alive(pid: i32) -> bool {
    proc::is_alive(pid)
}

impl Browser {
    pub async fn launch(opts: &BrowserOptions, site: &str, url: &str) -> Result<Self> {
        std::fs::create_dir_all(&opts.profile_dir)
            .map_err(|source| BrowserError::Profile { path: opts.profile_dir.clone(), source })?;
        let mut cmd = Command::new(&opts.binary);
        let back_pill = back_pill_extension_dir().map(|src| match prepare_back_pill(&src, &opts.profile_dir) {
            Ok(copy) => copy,
            Err(e) => {
                warn!(error = %e, from = %src.display(), "couldn't copy the back pill; loading it in place");
                src
            }
        });
        cmd.args(build_args_with(opts, url, back_pill)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        proc::own_group(&mut cmd);
        let child = cmd
            .kill_on_drop(true)
            .spawn()
            .map_err(|source| match source.kind() {
                std::io::ErrorKind::NotFound => BrowserError::NotInstalled { binary: opts.binary.clone() },
                _ => BrowserError::Spawn { binary: opts.binary.clone(), source },
            })?;
        let pgid = child.id().map(|p| p as i32);
        info!(site, binary = %opts.binary, pid = ?pgid, "browser started");
        Ok(Self { child: Some(child), pgid, started: Instant::now(), detached: false, site: site.to_owned() })
    }

    /// Reattach to an already-running browser process if it is still alive.
    pub fn reconnect(pid: i32, site: String) -> Option<Self> {
        if !is_pid_alive(pid) {
            return None;
        }
        Some(Self { child: None, pgid: Some(pid), started: Instant::now(), detached: false, site })
    }

    /// The browser process that owns `profile` now, if it's running. Chromium marks the owner with
    /// a hidden `Chrome_MessageWindow` titled with the profile path (its single-instance lock);
    /// Edge too. Used when the launched process exits at once: Edge does that on a new profile and
    /// carries on in a fresh process.
    #[cfg(windows)]
    pub fn profile_owner(profile: &Path) -> Option<i32> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId, HWND_MESSAGE};
        let class: Vec<u16> = "Chrome_MessageWindow".encode_utf16().chain(Some(0)).collect();
        let title: Vec<u16> = profile.as_os_str().to_string_lossy().encode_utf16().chain(Some(0)).collect();
        // SAFETY: both strings are NUL-terminated and outlive the calls; pid is a valid out pointer.
        unsafe {
            let hwnd = FindWindowExW(HWND_MESSAGE, std::ptr::null_mut(), class.as_ptr(), title.as_ptr());
            if hwnd.is_null() {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            (pid != 0).then_some(pid as i32)
        }
    }

    #[cfg(not(windows))]
    pub fn profile_owner(_profile: &Path) -> Option<i32> {
        None
    }

    pub fn pid(&self) -> Option<i32> {
        self.pgid
    }

    /// Keep the browser running when this handle is dropped (e.g. during re-exec).
    pub fn detach(mut self) {
        self.detached = true;
        if let Some(child) = self.child.take() {
            std::mem::forget(child);
        }
    }

    /// Resolves when the browser exits on its own.
    pub async fn wait(&mut self) -> std::io::Result<ExitStatus> {
        if let Some(child) = &mut self.child {
            return child.wait().await;
        }
        if let Some(pid) = self.pgid {
            while is_pid_alive(pid) {
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
        #[cfg(unix)]
        use std::os::unix::process::ExitStatusExt;
        #[cfg(windows)]
        use std::os::windows::process::ExitStatusExt;
        Ok(ExitStatus::from_raw(0))
    }

    /// Exited almost immediately: Chrome does this when another instance already
    /// owns the profile and it just handed the URL over.
    pub fn exited_immediately(&self) -> bool {
        self.started.elapsed() < Duration::from_secs(3)
    }

    /// SIGTERM the main browser process so it flushes cookies and sign-ins,
    /// then SIGKILL the process group if anything hasn't exited within 5 s.
    pub async fn close(mut self) {
        self.detached = true;
        self.ask_to_close();
        if let Some(mut child) = self.child.take() {
            match tokio::time::timeout(Duration::from_secs(5), child.wait()).await {
                Ok(_) => info!(site = %self.site, "browser closed"),
                Err(_) => {
                    warn!(site = %self.site, "browser ignored the close request; killing it");
                    self.kill_tree();
                    let _ = child.wait().await;
                }
            }
        } else if let Some(pid) = self.pgid {
            let deadline = Instant::now() + Duration::from_secs(5);
            while is_pid_alive(pid) && Instant::now() < deadline {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            if is_pid_alive(pid) {
                warn!(site = %self.site, "browser ignored the close request; killing it");
                self.kill_tree();
            }
        }
        // Helpers can outlive the main process for a moment; make sure they go too.
        self.kill_tree();
    }

    fn ask_to_close(&self) {
        if let Some(pid) = self.pgid {
            proc::ask_to_close(pid);
        }
    }

    fn kill_tree(&self) {
        if let Some(pgid) = self.pgid {
            proc::kill_tree(pgid);
        }
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        if !self.detached {
            self.ask_to_close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(binary: &str) -> BrowserOptions {
        BrowserOptions {
            binary: binary.into(),
            profile_dir: "/p".into(),
            use_xwayland: true,
            geometry: Some(Geometry { x: 1920, y: 0, width: 3840, height: 2160 }),
            fullscreen: true,
        }
    }

    #[test]
    fn chrome_args() {
        let a = build_args(&opts("/usr/bin/brave-browser"), "https://www.netflix.com");
        for want in [
            "--user-data-dir=/p",
            "--app=https://www.netflix.com",
            "--start-fullscreen",
            "--no-first-run",
            "--window-position=1920,0",
            "--window-size=3840,2160",
        ] {
            assert!(a.contains(&want.to_string()), "missing {want}: {a:?}");
        }
        // XWayland only exists on Linux.
        assert_eq!(a.contains(&"--ozone-platform=x11".to_string()), cfg!(target_os = "linux"), "{a:?}");
    }

    #[test]
    fn resolves_explicit_binary_unchanged() {
        assert_eq!(resolve_binary("/opt/vivaldi/vivaldi"), "/opt/vivaldi/vivaldi");
        assert_eq!(resolve_binary("firefox"), "firefox");
    }

    #[test]
    fn windows_auto_is_edge_or_chrome_never_brave() {
        let edge = || Some(PathBuf::from(r"C:\Edge\msedge.exe"));
        let none = || None;
        for configured in ["auto", "", " AUTO ", "brave-browser"] {
            assert_eq!(resolve_with(configured, true, edge), r"C:\Edge\msedge.exe", "{configured:?}");
            assert_eq!(resolve_with(configured, true, none), "msedge.exe", "{configured:?}");
        }
        // Typed in: used as given, Brave included (with a warning).
        let brave = r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe";
        assert_eq!(resolve_with(brave, true, edge), brave);
        assert_eq!(resolve_with("chrome.exe", true, edge), "chrome.exe");
    }

    #[test]
    fn linux_auto_probes_installed_browsers() {
        let brave_origin = || Some(PathBuf::from("/usr/bin/brave-origin"));
        let none = || None;
        for configured in ["auto", "", " AUTO ", "brave-browser"] {
            assert_eq!(resolve_with(configured, false, brave_origin), "/usr/bin/brave-origin", "{configured:?}");
            assert_eq!(resolve_with(configured, false, none), "brave-browser", "{configured:?}");
        }
        // Explicit binary is left alone even when another browser is found.
        assert_eq!(resolve_with("google-chrome-stable", false, brave_origin), "google-chrome-stable");
        assert_eq!(resolve_with("/usr/bin/vivaldi-stable", false, brave_origin), "/usr/bin/vivaldi-stable");
    }

    #[cfg(unix)]
    #[test]
    fn find_in_dirs_prefers_order_and_skips_non_executable() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("tvdash-browser-path-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let make = |name: &str, mode: u32| {
            let p = dir.join(name);
            std::fs::write(&p, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).unwrap();
            p
        };

        // Non-executable brave-browser is skipped in favour of executable brave-origin.
        let _non_exec = make("brave-browser", 0o644);
        let origin = make("brave-origin", 0o755);
        let _chrome = make("google-chrome-stable", 0o755);

        let found = find_in_dirs(LINUX_BROWSERS, std::slice::from_ref(&dir));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(found, Some(origin));
    }

    #[test]
    fn brave_profile_gets_a_sibling_for_other_browsers() {
        let p = Path::new("/home/x/AppData/Local/tvdash/browser");
        let edge = r"C:\Edge\msedge.exe";
        assert_eq!(sibling_profile(edge, p, true), Path::new("/home/x/AppData/Local/tvdash/browser-edge"));
        assert_eq!(sibling_profile("chrome.exe", p, true), Path::new("/home/x/AppData/Local/tvdash/browser-edge"));
        assert_eq!(sibling_profile(edge, p, false), p);
        assert_eq!(sibling_profile("brave.exe", p, true), p);
        // No profile yet: nothing to move away from.
        assert_eq!(effective_profile(edge, Path::new("/nonexistent-profile")), Path::new("/nonexistent-profile"));
    }

    #[test]
    fn effective_profile_reads_local_state() {
        let dir = std::env::temp_dir().join(format!("tvdash-brave-profile-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Local State"), r#"{"brave":{},"browser":{}}"#).unwrap();
        let got = effective_profile("msedge.exe", &dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(got.file_name().unwrap().to_str().unwrap(), format!("tvdash-brave-profile-{}-edge", std::process::id()));
    }

    #[test]
    fn edge_never_kiosk() {
        // Edge kiosk mode is always InPrivate: it would sign you out of every app on close.
        let a = build_args(&opts(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"), "https://www.netflix.com");
        assert!(!a.iter().any(|x| x == "--kiosk"), "{a:?}");
        assert!(a.contains(&"--start-fullscreen".to_string()), "{a:?}");
        assert!(a.contains(&"--app=https://www.netflix.com".to_string()), "{a:?}");
        assert!(a.iter().any(|x| x.starts_with("--user-data-dir=")), "{a:?}");
    }

    #[test]
    fn back_pill_copied_per_version() {
        let root = std::env::temp_dir().join(format!("tvdash-pill-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let src = root.join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("manifest.json"), r#"{"version":"1.4"}"#).unwrap();
        std::fs::write(src.join("worker.js"), "v14").unwrap();
        let profile = root.join("browser-edge");
        std::fs::create_dir_all(root.join("back-pill").join("1.3")).unwrap();
        let got = prepare_back_pill(&src, &profile).unwrap();
        let worker = std::fs::read_to_string(got.join("worker.js")).unwrap();
        let old_gone = !root.join("back-pill").join("1.3").exists();
        let bad = std::fs::write(src.join("manifest.json"), r#"{"version":"../x"}"#).map(|_| prepare_back_pill(&src, &profile));
        let _ = std::fs::remove_dir_all(&root);
        assert!(got.ends_with(Path::new("back-pill").join("1.4")), "{got:?}");
        assert_eq!(worker, "v14");
        assert!(old_gone);
        assert!(bad.unwrap().is_err());
    }

    #[test]
    fn edge_keeps_the_back_pill_enabled() {
        // Only when the pill is found (tests run from the crate dir, so look for it the same way).
        let edge = build_args(&opts(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"), "https://x");
        let chrome = build_args(&opts("google-chrome"), "https://x");
        let flag = "--disable-features=msTieUnpackedExtensionsToDevMode".to_string();
        assert!(!chrome.contains(&flag), "{chrome:?}");
        assert_eq!(edge.contains(&flag), edge.iter().any(|x| x.starts_with("--load-extension=")), "{edge:?}");
    }

    #[test]
    fn brave_profile_detected_from_local_state() {
        assert!(local_state_is_brave(r#"{"brave":{"stats":{}},"browser":{}}"#));
        assert!(!local_state_is_brave(r#"{"browser":{},"edge":{}}"#));
        assert!(!local_state_is_brave("not json"));
        assert!(!is_brave_profile(Path::new("/nonexistent-profile")));
    }

    #[test]
    fn browser_display_names() {
        assert_eq!(display_name(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"), "Edge");
        assert_eq!(display_name("microsoft-edge-stable"), "Edge");
        assert_eq!(display_name("brave-browser"), "Brave");
        assert_eq!(display_name("/usr/bin/brave-origin"), "Brave");
        assert_eq!(display_name("brave"), "Brave");
        assert_eq!(display_name("google-chrome"), "Chrome");
        assert_eq!(display_name("google-chrome-stable"), "Chrome");
        assert_eq!(display_name("vivaldi-stable"), "Vivaldi");
    }

    #[test]
    fn strips_windows_verbatim_prefix() {
        assert_eq!(strip_verbatim(PathBuf::from(r"\\?\C:\tvdash\back-pill")), PathBuf::from(r"C:\tvdash\back-pill"));
        assert_eq!(strip_verbatim(PathBuf::from("/usr/share/tvdash")), PathBuf::from("/usr/share/tvdash"));
    }

    #[test]
    fn chrome_native_wayland_windowed() {
        let o = BrowserOptions { use_xwayland: false, geometry: None, fullscreen: false, ..opts("google-chrome") };
        let a = build_args(&o, "u");
        assert!(!a.iter().any(|x| x.contains("ozone") || x.contains("window-") || x.contains("fullscreen")));
    }

    #[test]
    fn detects_brave() {
        assert!(is_brave("/usr/bin/brave-browser"));
        assert!(is_brave("/usr/bin/brave-origin"));
        assert!(is_brave("brave"));
        assert!(is_brave("brave-browser-beta"));
        assert!(!is_brave("google-chrome"));
        assert_eq!(BrowserKind::detect("brave-browser"), BrowserKind::Chromium);
        assert_eq!(BrowserKind::detect("/usr/bin/brave-origin"), BrowserKind::Chromium);
    }

    #[test]
    fn firefox_args() {
        assert_eq!(BrowserKind::detect("/opt/firefox/firefox"), BrowserKind::Firefox);
        let a = build_args(&opts("firefox"), "https://tv.apple.com");
        assert_eq!(a, ["--new-instance", "--profile", "/p", "--kiosk", "https://tv.apple.com"]);
    }

    /// pill.js tells an old background worker from the current one by the version worker.js
    /// reports, so that has to move with manifest.json's.
    #[test]
    fn back_pill_worker_version_matches_manifest() {
        let manifest = include_str!("../../../extras/back-pill/manifest.json");
        let worker = include_str!("../../../extras/back-pill/worker.js");
        let version = manifest
            .lines()
            .find_map(|l| l.trim().strip_prefix("\"version\": \""))
            .and_then(|r| r.split('"').next())
            .expect("manifest version");
        assert!(worker.contains(&format!("const VERSION = '{version}';")), "worker.js VERSION should be {version}");
    }
}
