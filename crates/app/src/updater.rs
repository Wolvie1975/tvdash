//! In-app source update & release build runner for Windows, Fedora, and Ubuntu/Debian.

use std::{
    fs::OpenOptions,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use slint::{ComponentHandle, Weak};
use tracing::{error, info, warn};

use crate::{LaptopWindow, SelfUpdate};

static BUSY: AtomicBool = AtomicBool::new(false);
static CONFIGURED_REPO_DIR: OnceLock<String> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TargetOs {
    Windows,
    Fedora,
    Debian,
    Other,
}

fn detect_os() -> TargetOs {
    if cfg!(target_os = "windows") {
        return TargetOs::Windows;
    }
    if let Ok(text) = std::fs::read_to_string("/etc/os-release") {
        return classify_os_release(&text);
    }
    TargetOs::Other
}

fn classify_os_release(text: &str) -> TargetOs {
    let mut id = "";
    let mut id_like = "";
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("ID=") {
            id = v.trim_matches('"');
        } else if let Some(v) = line.strip_prefix("ID_LIKE=") {
            id_like = v.trim_matches('"');
        }
    }
    if id == "fedora" || id_like.split_whitespace().any(|w| w == "fedora" || w == "rhel") {
        TargetOs::Fedora
    } else if matches!(id, "ubuntu" | "debian" | "linuxmint" | "pop")
        || id_like.split_whitespace().any(|w| w == "debian" || w == "ubuntu")
    {
        TargetOs::Debian
    } else {
        TargetOs::Other
    }
}

fn is_valid_repo(dir: &Path) -> bool {
    dir.join(".git").exists() && dir.join("Cargo.toml").is_file()
}

/// Find the local `tvdash` git checkout: `[general] repo_dir`, compile-time workspace root, or common paths.
pub fn resolve_repo_dir(configured: &str) -> Option<PathBuf> {
    if !configured.trim().is_empty() {
        let p = PathBuf::from(configured.trim());
        if is_valid_repo(&p) {
            return Some(p);
        }
    }
    if let Some(root) = Path::new(env!("CARGO_MANIFEST_DIR")).parent().and_then(|p| p.parent())
        && is_valid_repo(root)
    {
        return Some(root.to_path_buf());
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let home = PathBuf::from(home);
        for rel in ["tvdash", "Projects/tvdash", "projects/tvdash"] {
            let p = home.join(rel);
            if is_valid_repo(&p) {
                return Some(p);
            }
        }
    }
    if cfg!(target_os = "windows") {
        let p = PathBuf::from(r"D:\Projects\tvdash");
        if is_valid_repo(&p) {
            return Some(p);
        }
    }
    None
}

fn hidden_cmd(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn git_output(repo: &Path, args: &[&str]) -> Result<String, String> {
    let out = hidden_cmd("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|e| format!("git failed to start: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let msg = if err.is_empty() {
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        } else {
            err
        };
        Err(if msg.is_empty() {
            format!("git {} exited with {}", args.first().copied().unwrap_or(""), out.status)
        } else {
            msg
        })
    }
}

fn set_state(
    weak: &Weak<LaptopWindow>,
    busy: Option<bool>,
    status: Option<&str>,
    last_log: Option<&str>,
    commits_behind: Option<i32>,
    branch: Option<&str>,
) {
    let weak = weak.clone();
    let status = status.map(str::to_string);
    let last_log = last_log.map(str::to_string);
    let branch = branch.map(str::to_string);
    let _ = slint::invoke_from_event_loop(move || {
        let Some(l) = weak.upgrade() else { return };
        let su = l.global::<SelfUpdate>();
        if let Some(b) = busy {
            su.set_busy(b);
        }
        if let Some(s) = status {
            su.set_status(s.into());
        }
        if let Some(line) = last_log {
            su.set_last_log(line.into());
        }
        if let Some(n) = commits_behind {
            su.set_commits_behind(n);
        }
        if let Some(br) = branch {
            su.set_branch(br.into());
        }
    });
}

fn log_path() -> PathBuf {
    directories::ProjectDirs::from("", "", "tvdash")
        .map(|d| d.data_local_dir().join("update.log"))
        .unwrap_or_else(|| std::env::temp_dir().join("tvdash-update.log"))
}

fn run_logged(
    weak: &Weak<LaptopWindow>,
    program: &str,
    args: &[&str],
    cwd: &Path,
    log: &mut std::fs::File,
) -> Result<(), String> {
    let _ = writeln!(log, "> {program} {}", args.join(" "));
    let mut child = hidden_cmd(program)
        .args(args)
        .current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{program} failed to start: {e}"))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let weak_err = weak.clone();

    let err_handle = std::thread::spawn(move || -> String {
        let Some(err) = stderr else { return String::new() };
        let mut last = String::new();
        let mut last_ui = Instant::now() - Duration::from_secs(1);
        for line in BufReader::new(err).lines().map_while(Result::ok) {
            let trimmed = line.trim().to_string();
            if !trimmed.is_empty() {
                last = trimmed.clone();
                if last_ui.elapsed() >= Duration::from_millis(200) {
                    last_ui = Instant::now();
                    set_state(&weak_err, None, None, Some(&trimmed), None, None);
                }
            }
        }
        last
    });

    if let Some(out) = stdout {
        let mut last_ui = Instant::now() - Duration::from_secs(1);
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            let _ = writeln!(log, "{line}");
            let trimmed = line.trim();
            if !trimmed.is_empty() && last_ui.elapsed() >= Duration::from_millis(200) {
                last_ui = Instant::now();
                set_state(weak, None, None, Some(trimmed), None, None);
            }
        }
    }

    let last_err = err_handle.join().unwrap_or_default();
    if !last_err.is_empty() {
        let _ = writeln!(log, "[stderr last] {last_err}");
    }
    let status = child.wait().map_err(|e| format!("{program} wait failed: {e}"))?;
    if status.success() {
        Ok(())
    } else if last_err.is_empty() {
        Err(format!("{program} exited with {status}"))
    } else {
        Err(last_err)
    }
}

/// Populate initial `SelfUpdate` availability and branch on startup.
pub fn init(laptop: &LaptopWindow, configured_repo_dir: &str) {
    let _ = CONFIGURED_REPO_DIR.set(configured_repo_dir.to_string());
    let su = laptop.global::<SelfUpdate>();
    if let Some(repo) = resolve_repo_dir(configured_repo_dir) {
        su.set_available(true);
        if let Ok(branch) = git_output(&repo, &["rev-parse", "--abbrev-ref", "HEAD"]) {
            su.set_branch(branch.into());
        }
        su.set_status("Ready".into());
    } else {
        su.set_available(false);
        su.set_status("Source checkout not found (set [general] repo_dir)".into());
    }
}

/// Fetch from origin and report how many commits `HEAD` is behind `@{u}`.
pub fn check(laptop: &LaptopWindow) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let configured = CONFIGURED_REPO_DIR.get().map(String::as_str).unwrap_or("");
    let Some(repo) = resolve_repo_dir(configured) else {
        BUSY.store(false, Ordering::SeqCst);
        let su = laptop.global::<SelfUpdate>();
        su.set_available(false);
        su.set_status("Source checkout not found".into());
        return;
    };

    let weak = laptop.as_weak();
    set_state(&weak, Some(true), Some("Checking GitHub…"), Some(""), None, None);

    std::thread::spawn(move || {
        let res = (|| -> Result<(String, i32), String> {
            let branch = git_output(&repo, &["rev-parse", "--abbrev-ref", "HEAD"])?;
            git_output(&repo, &["fetch", "--quiet"])?;
            let count_str = git_output(&repo, &["rev-list", "--count", "HEAD..@{u}"])?;
            let behind = count_str.parse::<i32>().unwrap_or(0);
            Ok((branch, behind))
        })();

        match res {
            Ok((branch, behind)) => {
                let status = if behind > 0 {
                    format!("{behind} update{} available", if behind == 1 { "" } else { "s" })
                } else {
                    "Up to date".into()
                };
                set_state(&weak, Some(false), Some(&status), Some(""), Some(behind), Some(&branch));
            }
            Err(e) => {
                warn!(error = %e, "self-update check failed");
                set_state(&weak, Some(false), Some(&format!("Check failed: {e}")), None, None, None);
            }
        }
        BUSY.store(false, Ordering::SeqCst);
    });
}

/// Pull, build release (`-j 2`), install for the current OS, and relaunch `tvdash`.
pub fn update_and_restart(laptop: &LaptopWindow) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let configured = CONFIGURED_REPO_DIR.get().map(String::as_str).unwrap_or("");
    let Some(repo) = resolve_repo_dir(configured) else {
        BUSY.store(false, Ordering::SeqCst);
        return;
    };

    let weak = laptop.as_weak();
    set_state(&weak, Some(true), Some("Checking working tree…"), Some(""), None, None);

    std::thread::spawn(move || {
        let lp = log_path();
        if let Some(parent) = lp.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut log = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&lp)
            .unwrap_or_else(|_| OpenOptions::new().write(true).open(if cfg!(windows) { "NUL" } else { "/dev/null" }).unwrap());

        let result = run_pipeline(&weak, &repo, &mut log);
        if let Err(e) = result {
            error!(error = %e, log = %lp.display(), "self-update failed");
            set_state(
                &weak,
                Some(false),
                Some(&format!("Failed: {e}")),
                Some(&format!("Log: {}", lp.display())),
                None,
                None,
            );
            BUSY.store(false, Ordering::SeqCst);
        }
    });
}

fn run_pipeline(weak: &Weak<LaptopWindow>, repo: &Path, log: &mut std::fs::File) -> Result<(), String> {
    let dirty = git_output(repo, &["status", "--porcelain"])?;
    if !dirty.is_empty() {
        return Err("Working tree has uncommitted changes — commit or stash first".into());
    }

    set_state(weak, None, Some("Pulling from GitHub…"), None, None, None);
    git_output(repo, &["pull", "--ff-only"])?;

    set_state(weak, None, Some("Building release (this takes several minutes)…"), None, None, None);
    run_logged(weak, "cargo", &["build", "--release", "-j", "2"], repo, log)?;

    set_state(weak, None, Some("Installing update…"), None, None, None);
    match detect_os() {
        TargetOs::Windows => install_and_relaunch_windows(repo)?,
        TargetOs::Fedora => install_and_relaunch_fedora(weak, repo, log)?,
        TargetOs::Debian => install_and_relaunch_debian(weak, repo, log)?,
        TargetOs::Other => return Err("Unsupported OS for automatic package install".into()),
    }
    Ok(())
}

fn install_and_relaunch_windows(repo: &Path) -> Result<(), String> {
    let script = repo.join("packaging").join("windows").join("install.ps1");
    info!(script = %script.display(), "launching Windows install.ps1 -Relaunch");
    hidden_cmd("powershell")
        .args(["-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg("-Relaunch")
        .current_dir(repo)
        .spawn()
        .map_err(|e| format!("Failed to start install.ps1: {e}"))?;
    Ok(())
}

fn newest_file(dir: &Path, prefix: &str, suffix: &str) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|e| {
            let name = e.file_name();
            let s = name.to_string_lossy();
            s.starts_with(prefix) && s.ends_with(suffix)
        })
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path())
}

fn install_and_relaunch_fedora(weak: &Weak<LaptopWindow>, repo: &Path, log: &mut std::fs::File) -> Result<(), String> {
    run_logged(weak, "./packaging/rpm.sh", &[], repo, log)?;
    let rpm = newest_file(&repo.join("dist"), "tvdash-", ".rpm")
        .ok_or_else(|| "No .rpm produced in dist/".to_string())?;
    let rpm_str = rpm.to_string_lossy().to_string();
    set_state(weak, None, Some("Installing RPM (enter password if prompted)…"), Some(&rpm_str), None, None);
    run_logged(weak, "pkexec", &["dnf", "upgrade", "-y", &rpm_str], repo, log)?;
    relaunch_linux_and_quit(weak);
    Ok(())
}

fn install_and_relaunch_debian(weak: &Weak<LaptopWindow>, repo: &Path, log: &mut std::fs::File) -> Result<(), String> {
    run_logged(weak, "./packaging/deb.sh", &["--host"], repo, log)?;
    let deb = newest_file(&repo.join("dist"), "tvdash_", ".deb")
        .ok_or_else(|| "No .deb produced in dist/".to_string())?;
    let deb_str = deb.to_string_lossy().to_string();
    set_state(weak, None, Some("Installing DEB (enter password if prompted)…"), Some(&deb_str), None, None);
    run_logged(weak, "pkexec", &["apt", "install", "-y", &deb_str], repo, log)?;
    relaunch_linux_and_quit(weak);
    Ok(())
}

fn relaunch_linux_and_quit(weak: &Weak<LaptopWindow>) {
    // Wait briefly for the single-instance socket to close before starting the new binary.
    let _ = Command::new("sh")
        .args(["-c", "sleep 0.6; exec /usr/bin/tvdash >/dev/null 2>&1"])
        .spawn();
    let weak = weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(l) = weak.upgrade() {
            l.global::<crate::Dash>().invoke_quit();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_release_classification() {
        assert_eq!(classify_os_release("ID=fedora\nVERSION_ID=41\n"), TargetOs::Fedora);
        assert_eq!(classify_os_release("ID=ubuntu\nID_LIKE=debian\n"), TargetOs::Debian);
        assert_eq!(classify_os_release("ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n"), TargetOs::Debian);
        assert_eq!(classify_os_release("ID=arch\n"), TargetOs::Other);
    }

    #[test]
    fn resolve_finds_workspace_root() {
        let repo = resolve_repo_dir("");
        assert!(repo.is_some());
        assert!(repo.unwrap().join("Cargo.toml").is_file());
    }
}
