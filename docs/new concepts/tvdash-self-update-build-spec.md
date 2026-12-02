# Self-Update & Source Build Spec (`tvdash`)

Allow `tvdash` to check GitHub for new commits, pull, compile a release build, install the updated package/binary for the current OS (**Windows**, **Fedora**, **Ubuntu/Debian**), and relaunch itself—without opening VS Code or a terminal.

---

## 1. Prerequisites & Repo Discovery

- **Config (`crates/core/src/config.rs`):**
  - Add `pub repo_dir: Option<String>` under `[general]`.
  - Resolution order at startup:
    1. `[general] repo_dir` if set and contains `.git` + `Cargo.toml`.
    2. Compile-time `env!("CARGO_MANIFEST_DIR")` parent workspace root (if it exists on disk and contains `.git` + `Cargo.toml`).
    3. Common fallback (`~/tvdash` on Linux, `D:\Projects\tvdash` or `%USERPROFILE%\tvdash` on Windows).
  - If no valid checkout is found, hide or disable the update action with `"Source checkout not found (set [general] repo_dir)"`.

---

## 2. Slint State & UI (`crates/app/ui/state.slint` + Settings)

Add a `SelfUpdate` global in `crates/app/ui/state.slint`:

```slint
export global SelfUpdate {
    in property <bool> available: false;      // valid git checkout found
    in property <string> branch: "";          // e.g. "development"
    in property <int> commits-behind: 0;
    in property <string> status: "";          // "", "Checking…", "Pulling…", "Building release…", "Installing…", "Up to date", "Failed: …"
    in property <string> last-log: "";        // latest stdout/stderr line during build
    in property <bool> busy: false;
    callback check();
    callback update-and-restart();
}
```

### Placement in Settings
Add a **Software update** card at the top of **Settings › What's new** (and/or **Diagnostics**) in **Classic**, **Blades**, **Orbit**, and **PS5**:
- **Check for updates** button (`SelfUpdate.check()`, disabled while `busy`).
- **Build & update** button (`SelfUpdate.update-and-restart()`, enabled when `!busy`, highlighted when `commits-behind > 0`).
- Live status line (`SelfUpdate.status`) + single-line build progress (`SelfUpdate.last-log`) so the dashboard remains responsive while compiling.

---

## 3. Update & Build Pipeline (`crates/app/src/updater.rs`)

All steps run on a background thread/Tokio task (`tokio::process::Command`), guarded by an `AtomicBool` so only one update can run at a time.

### Step 1 — Check (`SelfUpdate.check()`)
1. `git -C <repo> rev-parse --abbrev-ref HEAD` → populate `branch`.
2. `git -C <repo> fetch --quiet`
3. `git -C <repo> rev-list --count HEAD..@{u}` → populate `commits-behind`.
4. Set `status` to `"N updates available"` or `"Up to date"`.

### Step 2 — Pull (`SelfUpdate.update_and_restart()`)
1. Check `git -C <repo> status --porcelain`:
   - If non-empty, abort with `"Working tree has uncommitted changes — commit or stash first"`.
2. Run `git -C <repo> pull --ff-only`.
   - On failure, abort with the git error message.

### Step 3 — Build
1. Run `cargo build --release -j 2` in `<repo>`, streaming stdout/stderr lines to `SelfUpdate.last-log` (throttled to ~200 ms so the UI thread isn't flooded).
2. On non-zero exit, abort and surface the last error line.

### Step 4 — OS-Specific Install & Relaunch

Detect OS at runtime (`cfg!(target_os = "windows")`, or `/etc/os-release` `ID` / `ID_LIKE` on Linux):

- **Windows (`packaging/windows/install.ps1`):**
  - Add a `-Relaunch` switch to `packaging/windows/install.ps1` that starts `$dest\tvdash.exe` after copying files.
  - Because Windows locks the running `.exe`, `tvdash` spawns a **detached** PowerShell process:
    ```powershell
    powershell -ExecutionPolicy Bypass -File <repo>\packaging\windows\install.ps1 -Relaunch
    ```
  - `install.ps1` stops the running `tvdash.exe`, copies the new `target\release\tvdash.exe` (and `extras\back-pill`), and launches the updated `tvdash.exe`.

- **Fedora (`.rpm` via `packaging/rpm.sh`):**
  - Verify `cargo-generate-rpm` is installed (or run `cargo install cargo-generate-rpm`).
  - Run `./packaging/rpm.sh` in `<repo>` to produce `dist/tvdash-<ver>-1.<arch>.rpm`.
  - Run `pkexec dnf upgrade -y <rpm_path>` (triggers one GNOME PolicyKit password prompt).
  - Spawn the newly installed `/usr/bin/tvdash` detached, then exit the current process (`Dash.quit()`).

- **Ubuntu / Debian (`.deb` via `packaging/deb.sh --host`):**
  - Verify `dpkg-shlibdeps` (`dpkg-dev`) is present; if missing, fail with `"Install dpkg-dev: sudo apt install dpkg-dev"`.
  - Run `./packaging/deb.sh --host` in `<repo>` to produce `dist/tvdash_<ver>-1_amd64.deb`.
  - Run `pkexec apt install -y <deb_path>` (triggers one PolicyKit password prompt).
  - Spawn `/usr/bin/tvdash` detached, then exit the current process (`Dash.quit()`).

---

## 4. Safety & Edge Cases

- **Playback protection:** Warn or disable `Build & update` while video is actively playing (`TvUi.video-on`), or note that restarting will stop playback.
- **No silent overwrites:** `git pull --ff-only` + `git status --porcelain` ensures local edits are never clobbered.
- **No zombie processes:** On Linux, spawn the new `tvdash` in a new session (`setsid` / detached `Command`) before exiting the old process so the single-instance lock doesn't race (or wait briefly for the lock file to clear on startup).
- **Build logs:** Write full output to `<app_data_dir>/update.log` so failed builds can be inspected easily.

---

## 5. Planned Implementation Files

- `crates/core/src/config.rs` — `[general] repo_dir`
- `crates/app/src/updater.rs` — `check()`, `update_and_restart()`, OS detection
- `crates/app/src/callbacks.rs` — wire `SelfUpdate` callbacks
- `crates/app/ui/state.slint` — `SelfUpdate` global
- `crates/app/ui/{tv,v3,orbit,ps5}/settings.slint` — Software update card in Settings › What's new
- `packaging/windows/install.ps1` — `-Relaunch` switch
