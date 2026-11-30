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

/// The browser to run for `[browser] binary`. `auto` (or empty) picks the first
/// installed of Brave, Edge and Chrome on Windows, and `brave-browser` elsewhere.
/// On Windows the Linux default `brave-browser` also means `auto`.
pub fn resolve_binary(configured: &str) -> String {
    let configured = configured.trim();
    let auto = configured.is_empty() || configured.eq_ignore_ascii_case("auto");
    #[cfg(windows)]
    if auto || configured == "brave-browser" {
        if let Some(found) = find_windows_browser() {
            return found.to_string_lossy().into_owned();
        }
        warn!("no Brave, Edge or Chrome found; set [browser] binary in config.toml");
        return "msedge.exe".into();
    }
    if auto { "brave-browser".into() } else { configured.to_owned() }
}

/// Brave first (it still loads the Back pill with `--load-extension`), then Edge, then Chrome.
#[cfg(windows)]
fn find_windows_browser() -> Option<PathBuf> {
    let roots: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .iter()
        .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
        .collect();
    let apps = [
        r"BraveSoftware\Brave-Browser\Application\brave.exe",
        r"Microsoft\Edge\Application\msedge.exe",
        r"Google\Chrome\Application\chrome.exe",
    ];
    apps.iter().flat_map(|app| roots.iter().map(move |root| root.join(app))).find(|p| p.is_file())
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
            if let Some(ext_dir) = back_pill_extension_dir() {
                a.push(format!("--load-extension={}", ext_dir.display()));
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
        cmd.args(build_args(opts, url)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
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
        #[cfg(not(windows))]
        assert_eq!(resolve_binary("auto"), "brave-browser");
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
        assert!(is_brave("brave-browser-beta"));
        assert!(!is_brave("google-chrome"));
        assert_eq!(BrowserKind::detect("brave-browser"), BrowserKind::Chromium);
    }

    #[test]
    fn firefox_args() {
        assert_eq!(BrowserKind::detect("/opt/firefox/firefox"), BrowserKind::Firefox);
        let a = build_args(&opts("firefox"), "https://tv.apple.com");
        assert_eq!(a, ["--new-instance", "--profile", "/p", "--kiosk", "https://tv.apple.com"]);
    }
}
