# tvdash — Flatpak — Build spec (2026-12-16)

Adds a single-file Flatpak, `tvdash-<version>-x86_64.flatpak`, built on Fedora and installable on any distro with Flatpak. For CachyOS, the native package is still the better choice: `docs/packaging/arch-build-spec.md`.

Written against `development` at `7224c93` (v1.18.0). **Build the Arch spec's commit 1 first.** It finds Brave under either name, and commit 1 here builds on the same file.

## 1. Decisions

| Topic | Decision |
|---|---|
| App ID | `io.github.wolvie1975.tvdash` |
| Runtime | `org.freedesktop.Platform` 26.08, to match Flathub's current mpv recipe |
| mpv and libmpv | Built from Flathub's own mpv recipe, pinned to one commit |
| Brave | The **host's** Brave, started with `flatpak-spawn --host`. The Flatpak and Snap versions of Brave aren't supported |
| Distribution | A `.flatpak` file. Not submitted to Flathub: the host access below would need their approval |

> **The sandbox doesn't protect anything here.** Starting the host's Brave needs `--talk-name=org.freedesktop.Flatpak`, which lets tvdash run any command on the host. Treat the Flatpak as a way to package tvdash, not as extra security.

## 2. Why code changes are needed

| Today | Problem in Flatpak | Fix |
|---|---|---|
| The socket and lock sit in `$XDG_RUNTIME_DIR` | Each `flatpak run` gets a private one, so `--home` never reaches the running tvdash | Use `$XDG_RUNTIME_DIR/app/<app id>`, which every sandbox of the app shares |
| A lock left by a crash is checked by process ID | IDs restart in each sandbox, so a stale lock can look alive and block startup | Go by the socket ping only |
| Reattaches to Brave by saved process ID | The ID may belong to something else in a new sandbox | Save the sandbox's instance ID, and skip the reattach if it differs |
| The F12 shortcut runs `'/app/bin/tvdash' --home` | That path doesn't exist on the host | Call the host's `gsettings` and save `flatpak run io.github.wolvie1975.tvdash --home` |
| The Back pill is read from `/usr/share/tvdash` | Flatpak apps install under `/app` | Look there too |

None of this changes how the RPM, `.deb`, Arch or Windows builds behave: the new branches depend on `FLATPAK_ID`, and `/app` only exists in Flatpak.

## 3. Commit 1: code

### New file: `crates/core/src/sandbox.rs`

```rust
//! Running inside Flatpak: where shared runtime files go and how to tell sandboxes apart.

use std::{ffi::OsString, path::PathBuf};

/// The Flatpak app id, or `None` when tvdash runs as a normal package.
pub fn flatpak_id() -> Option<String> {
    std::env::var("FLATPAK_ID").ok().filter(|id| !id.is_empty())
}

/// Where the instance socket, lock and mpv socket live: `$XDG_RUNTIME_DIR`, or
/// `$XDG_RUNTIME_DIR/app/<id>` in Flatpak, the one runtime folder that every sandbox of
/// the same app shares (so `flatpak run <id> --home` reaches the running tvdash).
pub fn runtime_base() -> PathBuf {
    runtime_base_from(std::env::var_os("XDG_RUNTIME_DIR"), flatpak_id().as_deref())
}

fn runtime_base_from(xdg: Option<OsString>, flatpak: Option<&str>) -> PathBuf {
    let base = xdg.map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    match flatpak {
        Some(id) => base.join("app").join(id),
        None => base,
    }
}

/// This sandbox's instance id (`/.flatpak-info`). Process ids are only meaningful within one.
pub fn instance_id() -> Option<String> {
    flatpak_id()?;
    parse_instance_id(&std::fs::read_to_string("/.flatpak-info").ok()?)
}

fn parse_instance_id(info: &str) -> Option<String> {
    info.lines().find_map(|l| l.trim().strip_prefix("instance-id=")).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_base_is_shared_between_flatpak_sandboxes() {
        let xdg = || Some(OsString::from("/run/user/1000"));
        assert_eq!(runtime_base_from(xdg(), None), PathBuf::from("/run/user/1000"));
        assert_eq!(runtime_base_from(xdg(), Some("io.x.tvdash")), PathBuf::from("/run/user/1000/app/io.x.tvdash"));
        assert_eq!(runtime_base_from(None, None), std::env::temp_dir());
    }

    #[test]
    fn reads_the_instance_id() {
        assert_eq!(parse_instance_id("[Instance]\ninstance-id=42\nbranch=stable\n").as_deref(), Some("42"));
        assert_eq!(parse_instance_id("[Application]\nname=x\n"), None);
    }
}
```

### Changes

```diff
--- a/crates/player/src/browser.rs
+++ b/crates/player/src/browser.rs
@@ -235,5 +235,6 @@
     // The Windows zip puts it next to tvdash.exe.
     let beside_exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("back-pill")));
-    let candidates = [PathBuf::from("extras/back-pill"), PathBuf::from("/usr/share/tvdash/back-pill")];
+    // Flatpak installs under /app.
+    let candidates = ["extras/back-pill", "/usr/share/tvdash/back-pill", "/app/share/tvdash/back-pill"].map(PathBuf::from);
     for dir in candidates.into_iter().chain(beside_exe) {
         if dir.join("manifest.json").is_file() {
diff --git a/crates/app/src/controller.rs b/crates/app/src/controller.rs
index c19dbd3..dfd0f7f 100644
--- a/crates/app/src/controller.rs
+++ b/crates/app/src/controller.rs
@@ -643,4 +643,5 @@ impl Controller {
             rt.browser_pid = b.pid();
             rt.browser_site = Some(b.site.clone());
+            rt.sandbox = tvdash_core::sandbox::instance_id();
         }
         rt.sleep = self.sleep.clone();
@@ -716,5 +717,8 @@ impl Controller {
         }
 
-        if let Some(pid) = rt.browser_pid {
+        // Another Flatpak sandbox's process ids mean nothing here (and its browser closed with it).
+        if let Some(pid) = rt.browser_pid
+            && rt.sandbox == tvdash_core::sandbox::instance_id()
+        {
             let site = rt.browser_site.clone().unwrap_or_else(|| "Streaming".into());
             if let Some(b) = Browser::reconnect(pid, site.clone()) {
diff --git a/crates/app/src/instance.rs b/crates/app/src/instance.rs
index d1c017d..d5a22d4 100644
--- a/crates/app/src/instance.rs
+++ b/crates/app/src/instance.rs
@@ -76,6 +76,5 @@ impl Message {
 #[cfg(unix)]
 pub fn socket_path() -> PathBuf {
-    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
-    dir.join("tvdash.sock")
+    tvdash_core::sandbox::runtime_base().join("tvdash.sock")
 }
 
@@ -219,6 +218,5 @@ async fn serve(stream: impl AsyncRead + AsyncWrite + Send + 'static, on_message:
 
 pub fn runtime_dir() -> PathBuf {
-    let base = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
-    base.join("tvdash")
+    tvdash_core::sandbox::runtime_base().join("tvdash")
 }
 
@@ -235,4 +233,6 @@ pub struct RuntimeState {
     pub browser_pid: Option<i32>,
     pub browser_site: Option<String>,
+    /// Flatpak sandbox that `browser_pid` belongs to (`None` outside Flatpak).
+    pub sandbox: Option<String>,
     pub plex_rating_key: Option<String>,
     pub source: Option<SourceKind>,
@@ -309,5 +309,6 @@ pub fn acquire_lock(wait: Duration) -> Option<LockGuard> {
 /// Whether a process with this id is still running.
 fn process_alive(pid: u32) -> bool {
-    if pid == std::process::id() {
+    // Flatpak: the id came from another sandbox, so it says nothing here. The socket ping decides.
+    if pid == std::process::id() || tvdash_core::sandbox::flatpak_id().is_some() {
         return false;
     }
diff --git a/crates/app/src/setup/f12.rs b/crates/app/src/setup/f12.rs
index 1d908a2..5bbf60a 100644
--- a/crates/app/src/setup/f12.rs
+++ b/crates/app/src/setup/f12.rs
@@ -8,5 +8,14 @@ const PATH: &str = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybind
 
 async fn gsettings(args: &[&str]) -> Result<String, String> {
-    let out = Command::new("gsettings").args(args).output().await.map_err(|e| format!("gsettings: {e}"))?;
+    // In Flatpak the shortcut belongs to the host's GNOME, so ask the host.
+    let mut cmd = match tvdash_core::sandbox::flatpak_id() {
+        Some(_) => {
+            let mut c = Command::new("flatpak-spawn");
+            c.args(["--host", "gsettings"]);
+            c
+        }
+        None => Command::new("gsettings"),
+    };
+    let out = cmd.args(args).output().await.map_err(|e| format!("gsettings: {e}"))?;
     if out.status.success() {
         Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
@@ -31,4 +40,12 @@ pub fn with_ours(list: &str) -> Option<String> {
 }
 
+/// What F12 runs. `/app/bin/tvdash` doesn't exist outside the sandbox, so Flatpak goes through `flatpak run`.
+fn home_command(flatpak: Option<&str>, exe: &str) -> String {
+    match flatpak {
+        Some(id) => format!("flatpak run {id} --home"),
+        None => format!("'{exe}' --home"),
+    }
+}
+
 /// Add the F12 shortcut (keeps existing custom shortcuts).
 pub async fn install() -> Result<(), String> {
@@ -39,5 +56,5 @@ pub async fn install() -> Result<(), String> {
     let schema = format!("{SCHEMA}.custom-keybinding:{PATH}");
     let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "tvdash".into());
-    let command = format!("'{exe}' --home");
+    let command = home_command(tvdash_core::sandbox::flatpak_id().as_deref(), &exe);
     gsettings(&["set", &schema, "name", "tvdash home"]).await?;
     gsettings(&["set", &schema, "command", &command]).await?;
@@ -50,4 +67,10 @@ mod tests {
     use super::*;
 
+    #[test]
+    fn home_command_per_package() {
+        assert_eq!(home_command(None, "/usr/bin/tvdash"), "'/usr/bin/tvdash' --home");
+        assert_eq!(home_command(Some("io.x.tvdash"), "/app/bin/tvdash"), "flatpak run io.x.tvdash --home");
+    }
+
     #[test]
     fn adds_to_keybinding_list() {
diff --git a/crates/core/src/lib.rs b/crates/core/src/lib.rs
index 7258897..97945b0 100644
--- a/crates/core/src/lib.rs
+++ b/crates/core/src/lib.rs
@@ -7,4 +7,5 @@ pub mod events;
 pub mod layout;
 pub mod models;
+pub mod sandbox;
 pub mod secrets;
 pub mod state;
diff --git a/crates/player/src/mpv.rs b/crates/player/src/mpv.rs
index 6e5d6fe..a310aab 100644
--- a/crates/player/src/mpv.rs
+++ b/crates/player/src/mpv.rs
@@ -60,5 +60,5 @@ pub type Result<T> = std::result::Result<T, MpvError>;
 #[cfg(unix)]
 pub fn socket_path() -> PathBuf {
-    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("tvdash-mpv.sock")
+    tvdash_core::sandbox::runtime_base().join("tvdash-mpv.sock")
 }
 
```

Commit message:

```
Flatpak: share the socket between sandboxes, host F12 shortcut

Inside Flatpak the instance socket and lock move to the runtime folder all
sandboxes of the app share, process ids from another sandbox are ignored,
and the GNOME F12 shortcut runs "flatpak run". No change elsewhere.
```

## 4. Commit 2: packaging files

### `packaging/flatpak/io.github.wolvie1975.tvdash.yml`

```yaml
# tvdash as a Flatpak. Built by packaging/flatpak.sh, which puts the files named here side by side.
id: io.github.wolvie1975.tvdash
runtime: org.freedesktop.Platform
runtime-version: '26.08'
sdk: org.freedesktop.Sdk
sdk-extensions:
  - org.freedesktop.Sdk.Extension.rust-stable
command: tvdash

finish-args:
  # Window, video and sound
  - --share=ipc
  - --socket=wayland
  - --socket=fallback-x11
  - --device=dri
  - --socket=pulseaudio
  # Plex, weather, sports, and the Back pill's http://127.0.0.1:47800
  - --share=network
  # Sign-ins (GNOME Keyring / KWallet)
  - --talk-name=org.freedesktop.secrets
  # Screen names and sizes on GNOME
  - --talk-name=org.gnome.Mutter.DisplayConfig
  # Start Brave and set the F12 shortcut on the host. This lets tvdash run any host
  # command, so the sandbox is packaging, not protection.
  - --talk-name=org.freedesktop.Flatpak
  # The browser profile and Back pill: both tvdash and the host's Brave use them here.
  - --filesystem=~/.local/share/tvdash:create

cleanup:
  - /include
  - /lib/pkgconfig
  - /share/man
  - /share/doc
  - /share/applications/mpv.desktop
  - /share/metainfo/mpv.metainfo.xml
  - '*.la'
  - '*.a'

modules:
  # Flathub's own mpv recipe (with libmpv), at the commit pinned in flatpak.sh.
  - io.mpv.Mpv/modules/mpv.yaml

  - name: tvdash
    buildsystem: simple
    build-options:
      append-path: /usr/lib/sdk/rust-stable/bin
      env:
        CARGO_HOME: /run/build/tvdash/cargo
        CARGO_NET_OFFLINE: 'true'
    build-commands:
      # -j 2: the app crate alone needs more than 6 GB of RAM.
      - cargo build --offline --locked --release -j 2 -p tvdash
      - install -Dm755 target/release/tvdash /app/bin/tvdash
      - install -Dm755 packaging/flatpak/brave-browser.sh /app/bin/brave-browser
      - install -Dm644 packaging/tvdash.svg /app/share/icons/hicolor/scalable/apps/io.github.wolvie1975.tvdash.svg
      - install -Dm644 packaging/flatpak/io.github.wolvie1975.tvdash.desktop -t /app/share/applications/
      - install -Dm644 packaging/flatpak/io.github.wolvie1975.tvdash.metainfo.xml -t /app/share/metainfo/
      - install -Dm644 extras/back-pill/*.js extras/back-pill/manifest.json -t /app/share/tvdash/back-pill/
    sources:
      - type: archive
        path: tvdash.tar.gz
      - cargo-sources.json
```

### `packaging/flatpak/brave-browser.sh` (mode 755)

```bash
#!/bin/sh
# Inside the tvdash Flatpak, `brave-browser` is this script: it starts the host's Brave.
# exec keeps the process id, and flatpak-spawn passes SIGTERM on, so tvdash can still close
# Brave cleanly. --watch-bus closes Brave if tvdash goes away.
for name in brave-browser brave; do
    if flatpak-spawn --host sh -c 'command -v "$1" >/dev/null 2>&1' sh "$name"; then
        exec flatpak-spawn --host --watch-bus --directory="$HOME" "$name" "$@"
    fi
done
echo "Brave isn't installed on this computer (looked for brave-browser and brave)" >&2
exit 127
```

### `packaging/flatpak/io.github.wolvie1975.tvdash.desktop`

```ini
[Desktop Entry]
Type=Application
Name=tvdash
GenericName=TV Dashboard
Comment=TV dashboard for Plex and streaming sites
Exec=tvdash
Icon=io.github.wolvie1975.tvdash
Terminal=false
Categories=AudioVideo;Video;Player;
StartupWMClass=tvdash
```

### `packaging/flatpak/io.github.wolvie1975.tvdash.metainfo.xml`

```xml
<?xml version="1.0" encoding="UTF-8"?>
<component type="desktop-application">
  <id>io.github.wolvie1975.tvdash</id>
  <metadata_license>CC0-1.0</metadata_license>
  <project_license>MIT</project_license>
  <name>tvdash</name>
  <summary>TV dashboard for Plex and streaming sites</summary>
  <developer id="io.github.wolvie1975">
    <name>Wolvie1975</name>
  </developer>
  <description>
    <p>A full-screen dashboard for a TV: browse and play your Plex library, and open streaming sites in Brave.</p>
  </description>
  <launchable type="desktop-id">io.github.wolvie1975.tvdash.desktop</launchable>
  <url type="homepage">https://github.com/Wolvie1975/tvdash</url>
  <content_rating type="oars-1.1"/>
</component>
```

### `packaging/flatpak.sh` (mode 755)

Before committing, replace `@MPV_COMMIT@` and `@TOOLS_COMMIT@` with the full hashes these print:

```bash
git ls-remote https://github.com/flathub/io.mpv.Mpv HEAD
git ls-remote https://github.com/flatpak/flatpak-builder-tools HEAD
```

If the mpv recipe's `runtime-version` is no longer `26.08`, change the manifest to match it.

```bash
#!/usr/bin/env bash
# Pack tvdash into a single-file Flatpak that runs on any distro:
#
#   packaging/flatpak.sh              → dist/tvdash-<version>-x86_64.flatpak
#   packaging/flatpak.sh --install    also install it for this user, to test
#
# Requires (Fedora): sudo dnf install flatpak flatpak-builder uv
# It packs the last commit: uncommitted changes are left out.
#
# On the destination machine:
#   flatpak install --user ./tvdash-<version>-x86_64.flatpak
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
repo="$(dirname "$here")"
id="io.github.wolvie1975.tvdash"
flathub="https://dl.flathub.org/repo/flathub.flatpakrepo"
work="$repo/target/flatpak"
stage="$work/stage"
out="$repo/dist"

# Pinned so a build can't change by itself. Move these on purpose, then retest playback.
mpv_commit="@MPV_COMMIT@"       # github.com/flathub/io.mpv.Mpv
tools_commit="@TOOLS_COMMIT@"   # github.com/flatpak/flatpak-builder-tools

for tool in flatpak flatpak-builder uv git; do
    command -v "$tool" >/dev/null 2>&1 || {
        echo "$tool not found. Install:  sudo dnf install flatpak flatpak-builder uv git" >&2
        exit 1
    }
done

# Check out one exact commit (with submodules) into a folder.
checkout() {
    local url="$1" commit="$2" dir="$3"
    [[ -d "$dir/.git" ]] || git clone --quiet "$url" "$dir"
    git -C "$dir" cat-file -e "$commit^{commit}" 2>/dev/null || git -C "$dir" fetch --quiet origin
    git -C "$dir" checkout --quiet --force "$commit"
    git -C "$dir" submodule --quiet update --init --recursive
}

version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$repo/Cargo.toml" | head -1)"
if [[ -n "$(git -C "$repo" status --porcelain --untracked-files=no)" ]]; then
    echo "Note: uncommitted changes are NOT in this package. Commit first to include them." >&2
fi

mkdir -p "$stage" "$out"
flatpak remote-add --user --if-not-exists flathub "$flathub"
checkout https://github.com/flathub/io.mpv.Mpv "$mpv_commit" "$stage/io.mpv.Mpv"
checkout https://github.com/flatpak/flatpak-builder-tools "$tools_commit" "$work/tools"

# Only what the build needs: docs/ and releases/ are hundreds of MB.
git -C "$repo" archive --format=tar.gz --prefix="tvdash-$version/" -o "$stage/tvdash.tar.gz" HEAD -- \
    Cargo.toml Cargo.lock CHANGELOG.md assets crates extras packaging
cp "$here/flatpak/$id.yml" "$stage/"

# Builds have no network, so every crate in Cargo.lock becomes a listed download.
git -C "$repo" show HEAD:Cargo.lock > "$work/Cargo.lock"
if [[ ! -f "$stage/cargo-sources.json" ]] || ! cmp -s "$work/Cargo.lock" "$work/Cargo.lock.done"; then
    uv run --with tomlkit --with aiohttp "$work/tools/cargo/flatpak-cargo-generator.py" \
        "$work/Cargo.lock" -o "$stage/cargo-sources.json"
    cp "$work/Cargo.lock" "$work/Cargo.lock.done"
fi

extra=()
[[ "${1:-}" == "--install" ]] && extra=(--install)
flatpak-builder --user --force-clean --ccache \
    --install-deps-from=flathub \
    --default-branch=stable \
    --state-dir="$work/state" \
    --repo="$work/repo" \
    "${extra[@]}" \
    "$work/build" "$stage/$id.yml"

file="$out/tvdash-$version-$(uname -m).flatpak"
flatpak build-bundle --runtime-repo="$flathub" "$work/repo" "$file" "$id" stable
echo "Wrote $file"
echo "Install on any distro:  flatpak install --user ./$(basename "$file")"
```

### Docs in the same commit

- `docs/rpm-and-deb-packaging.md`: add a Flatpak section with the commands from §5.
- `releases/README.md`: add "Installing tvdash as a Flatpak" with the commands from §6.

Commit message: `Add Flatpak packaging (packaging/flatpak.sh)`

## 5. Build (Jason, on Fedora)

```bash
sudo dnf install flatpak flatpak-builder uv     # once
./packaging/flatpak.sh --install                # build, and install here to test
flatpak run io.github.wolvie1975.tvdash
```

The first build is slow: it downloads the SDK and compiles mpv and its libraries as well as tvdash. Later builds reuse `target/flatpak/state`. `cargo clean` deletes that folder.

## 6. Install (any distro)

```bash
sudo pacman -S --needed flatpak brave-bin       # CachyOS
flatpak install --user ./tvdash-<version>-x86_64.flatpak
flatpak run io.github.wolvie1975.tvdash
```

The first install needs internet to fetch the runtime from Flathub. Log out and back in if tvdash isn't in the app menu.

**Coming from the RPM or Arch package on the same machine:**

- **Settings** live in a different folder, so copy them once:
  ```bash
  mkdir -p ~/.var/app/io.github.wolvie1975.tvdash/config/tvdash
  cp ~/.config/tvdash/config.toml ~/.var/app/io.github.wolvie1975.tvdash/config/tvdash/
  ```
- **Streaming sign-ins** carry over, because the browser profile stays in `~/.local/share/tvdash`.
- **Plex sign-in** carries over, because both use the system keyring.
- **Don't run both at once.** They don't see each other's lock, and they share port 47800 and the browser profile.

On KDE Plasma, add F12 by hand with the command `flatpak run io.github.wolvie1975.tvdash --home`.

## 7. Known limits

- If Brave isn't installed on the host, the check still says it's found, and opening an app fails without the usual message. The script's error is only on stderr.
- Gamepad support will need one more permission: `--device=input` on Flatpak 1.16 or newer, or `--device=all`.

## 8. Tests and checks

Cargo tests (Jason runs them):

```bash
cargo test -j 2 -p tvdash-core
cargo test -j 2 -p tvdash-player
cargo test -j 2 -p tvdash -- --test-threads=1
```

Manual checks. Report each as "needs checking" until Jason confirms it:

1. tvdash starts full screen on the TV, with its icon in the app menu.
2. With tvdash running, `flatpak run io.github.wolvie1975.tvdash --home` goes back to Home, and a second plain `flatpak run` doesn't open a second copy.
3. After `flatpak kill io.github.wolvie1975.tvdash`, tvdash starts again normally.
4. H.264 and HEVC Plex videos play inside the window with hardware decoding. Check Intel/AMD and NVIDIA separately.
5. A streaming app opens in the host's Brave on the TV. The sign-in survives a restart, and the Back pill shows and works.
6. Closing the app from tvdash closes Brave, and quitting tvdash closes it too.
7. F12 works from inside Brave.

## 9. What was tested while writing this

| Part | Result |
|---|---|
| Code in §3 | Compiled (Metro UI only); the new tests pass |
| `brave-browser.sh` | Ran with a stand-in `flatpak-spawn`: finds `brave`, keeps arguments intact, exits 127 if Brave is missing |
| Closing Brave | Read in flatpak-spawn's source: it forwards SIGTERM to the host program |
| Manifest and scripts | Syntax only |
| Real Flatpak build | **Not run.** Flathub wasn't reachable, and the crate-list generator wasn't run either. The first `./packaging/flatpak.sh` is the real test |

`back_pill_worker_version_matches_manifest` already fails on `development`. See the end of the Arch spec for the fix.
