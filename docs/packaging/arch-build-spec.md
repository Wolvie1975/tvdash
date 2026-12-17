# tvdash — Arch / CachyOS package — Build spec (2026-12-16)

Adds a native package, `tvdash-<version>-1-x86_64.pkg.tar.zst`, for CachyOS and other Arch-based distros. It's built **on Fedora** in an Arch container, the same way `packaging/deb.sh` builds the `.deb`. This is the recommended package for CachyOS. The Flatpak has its own spec: `docs/packaging/flatpak-build-spec.md`.

Written against `development` at `7224c93` (v1.18.0).

## 1. Decisions

| Topic | Decision |
|---|---|
| Format | pacman package, built with `makepkg` from `packaging/arch/PKGBUILD` |
| Where it builds | Arch container through podman (or docker). `--host` uses the local `makepkg` on an Arch-based machine |
| Source | The last commit (`git archive`), without `docs/` and `releases/`. Uncommitted changes are left out, with a warning |
| CPU | Plain `x86-64` by default. `--v3` makes a second package for AVX2 CPUs, named `_v3` |
| Brave | Optional dependency. tvdash finds either command name (§2) |
| Not now | Publishing to the AUR |

**Don't add `lto` or `codegen-units = 1` to the release profile.** Both raise compile memory, and the app crate already needs more than 6 GB (`docs/fedora-build-memory.md`).

## 2. Commit 1: find Brave as `brave-browser` or `brave`

tvdash's Linux default is the command `brave-browser`. Arch's `brave-bin` package, which CachyOS ships, installs `/usr/bin/brave`, so streaming apps would fail with "brave-browser isn't installed".

With this change, `auto` and `brave-browser` mean "whichever Brave command is on `PATH`". A path or other name that you typed into `config.toml` is still used as given, and Windows doesn't change. This covers the main case from `docs/ubuntu-brave-agent.md` Part 3. Flatpak and Snap copies of Brave stay out.

```diff
--- a/crates/player/src/browser.rs
+++ b/crates/player/src/browser.rs
@@ -91,10 +91,11 @@
 /// default `brave-browser` copied over) is Edge (always installed; PlayReady allows 4K), then
 /// Chrome, and never Brave: newer Brave builds keep stale copies of the back pill's worker.
-/// A path or `.exe` name typed in is used as given. Elsewhere `auto` is `brave-browser`.
+/// A path or `.exe` name typed in is used as given. On Linux `auto` and `brave-browser` mean
+/// whichever Brave command is installed: `brave-browser` (Fedora, Debian) or `brave` (Arch, CachyOS).
 pub fn resolve_binary(configured: &str) -> String {
-    resolve_with(configured, cfg!(windows), find_windows_browser)
+    resolve_with(configured, cfg!(windows), if cfg!(windows) { find_windows_browser } else { find_linux_brave })
 }
 
-/// [`resolve_binary`] with the platform and the Edge/Chrome search passed in (for tests).
+/// [`resolve_binary`] with the platform and its browser search passed in (for tests).
 fn resolve_with(configured: &str, windows: bool, find: impl FnOnce() -> Option<PathBuf>) -> String {
     let configured = configured.trim();
@@ -107,6 +108,6 @@
         return "msedge.exe".into();
     }
-    if auto {
-        return "brave-browser".into();
+    if auto || configured == "brave-browser" {
+        return find().map_or_else(|| "brave-browser".into(), |p| p.to_string_lossy().into_owned());
     }
     if windows && is_brave(configured) {
@@ -116,4 +117,17 @@
 }
 
+/// Brave's command name on Linux depends on the distro's package.
+const LINUX_BRAVE: [&str; 2] = ["brave-browser", "brave"];
+
+/// The first [`LINUX_BRAVE`] command on `PATH`, by name (so logs and the config stay readable).
+fn find_linux_brave() -> Option<PathBuf> {
+    let dirs: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH")?).collect();
+    first_command(&LINUX_BRAVE, &dirs)
+}
+
+fn first_command(names: &[&str], dirs: &[PathBuf]) -> Option<PathBuf> {
+    names.iter().find(|n| dirs.iter().any(|d| d.join(n).is_file())).map(PathBuf::from)
+}
+
 /// The profile folder to give `binary`. A profile Brave created stays Brave's: any other browser
 /// gets the sibling `<profile>-edge` instead (the Brave one is left alone), so after the move to
@@ -591,6 +605,25 @@
     fn resolves_explicit_binary_unchanged() {
         assert_eq!(resolve_binary("/opt/vivaldi/vivaldi"), "/opt/vivaldi/vivaldi");
-        #[cfg(not(windows))]
-        assert_eq!(resolve_binary("auto"), "brave-browser");
+    }
+
+    #[test]
+    fn linux_auto_finds_either_brave_command() {
+        for configured in ["auto", "", "brave-browser"] {
+            assert_eq!(resolve_with(configured, false, || Some("brave".into())), "brave", "{configured:?}");
+            assert_eq!(resolve_with(configured, false, || None), "brave-browser", "{configured:?}");
+        }
+        assert_eq!(resolve_with("/opt/brave/brave", false, || Some("brave".into())), "/opt/brave/brave");
+        assert!(is_brave("brave"));
+
+        let dir = std::env::temp_dir().join(format!("tvdash-brave-path-{}", std::process::id()));
+        std::fs::create_dir_all(&dir).unwrap();
+        let dirs = [PathBuf::from("/nonexistent"), dir.clone()];
+        let none = first_command(&LINUX_BRAVE, &dirs);
+        std::fs::write(dir.join("brave"), "").unwrap();
+        let arch = first_command(&LINUX_BRAVE, &dirs);
+        std::fs::write(dir.join("brave-browser"), "").unwrap();
+        let both = first_command(&LINUX_BRAVE, &dirs);
+        let _ = std::fs::remove_dir_all(&dir);
+        assert_eq!((none, arch, both), (None, Some("brave".into()), Some("brave-browser".into())));
     }
 
@@ -607,7 +640,4 @@
         assert_eq!(resolve_with(brave, true, edge), brave);
         assert_eq!(resolve_with("chrome.exe", true, edge), "chrome.exe");
-        // Linux is unchanged.
-        assert_eq!(resolve_with("auto", false, edge), "brave-browser");
-        assert_eq!(resolve_with("brave-browser", false, edge), "brave-browser");
     }
 
```

Commit message:

```
Linux: find Brave as brave-browser or brave

Arch and CachyOS install Brave as /usr/bin/brave. "auto" and the default
"brave-browser" now pick whichever command is on PATH.
```

## 3. Commit 2: the package

### `packaging/arch/PKGBUILD`

```bash
# tvdash for Arch, CachyOS and other Arch-based distros.
# Don't run this by hand: packaging/arch.sh makes the source tarball and fills in the version.
pkgname=tvdash
pkgver=@VERSION@
pkgrel=1
pkgdesc="TV dashboard for Plex and streaming sites"
arch=('x86_64')
url="https://github.com/Wolvie1975/tvdash"
license=('MIT')
# libmpv is part of Arch's mpv package. Wayland, xkbcommon and EGL are loaded at runtime,
# so they're listed by hand.
depends=('mpv' 'fontconfig' 'wayland' 'libxkbcommon' 'libglvnd' 'gcc-libs' 'glibc'
         'hicolor-icon-theme')
makedepends=('cargo' 'pkgconf')
optdepends=('brave-bin: streaming apps (Widevine DRM)'
            'xorg-xwayland: place the streaming browser on the TV'
            'gnome-keyring: save sign-ins on GNOME'
            'kwallet: save sign-ins on KDE Plasma')
# !lto: makepkg's C LTO flags break the C code inside Rust crates (SQLite, aws-lc) at link time.
# !debug: no separate tvdash-debug package.
options=('!lto' '!debug')
source=("tvdash-$pkgver.tar.gz")
sha256sums=('SKIP')   # made locally by arch.sh in the same run

prepare() {
    cd "tvdash-$pkgver"
    cargo fetch --locked --target "$CARCH-unknown-linux-gnu"
}

build() {
    cd "tvdash-$pkgver"
    # Outside $srcdir, so a rebuild only recompiles what changed.
    export CARGO_TARGET_DIR="${TVDASH_TARGET_DIR:-$PWD/target}"
    # Replaces makepkg.conf's value: target-cpu=native there would tie the package to the build PC.
    export RUSTFLAGS="-C target-cpu=${TVDASH_CPU:-x86-64}"
    # -j 2: the app crate alone needs more than 6 GB of RAM.
    cargo build --frozen --release -j 2 -p tvdash
}

package() {
    cd "tvdash-$pkgver"
    local target="${TVDASH_TARGET_DIR:-$PWD/target}"
    install -Dm755 "$target/release/tvdash" "$pkgdir/usr/bin/tvdash"
    install -Dm644 packaging/tvdash.desktop "$pkgdir/usr/share/applications/tvdash.desktop"
    install -Dm644 packaging/tvdash.svg "$pkgdir/usr/share/icons/hicolor/scalable/apps/tvdash.svg"
    install -Dm644 -t "$pkgdir/usr/share/tvdash/back-pill/" \
        extras/back-pill/{manifest.json,pill.js,worker.js,guard.js}
}
```

### `packaging/arch.sh` (mode 755)

```bash
#!/usr/bin/env bash
# Pack tvdash into an Arch package for CachyOS and other Arch-based distros:
#
#   packaging/arch.sh            → dist/tvdash-<version>-1-x86_64.pkg.tar.zst
#   packaging/arch.sh --v3       same, for CPUs with AVX2 only (x86-64-v3)
#   packaging/arch.sh --host     build with this machine's makepkg instead of a container
#
# By default the build runs in an Arch container (podman, or docker), so it works on
# Fedora. It packs the last commit: uncommitted changes are left out.
#
# On the destination machine:
#   sudo pacman -U ./tvdash-<version>-1-x86_64.pkg.tar.zst
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
repo="$(dirname "$here")"
image="docker.io/library/archlinux:base-devel"
out="$repo/dist"
mode=container
cpu=x86-64

# Runs as root inside the container. makepkg refuses root, so a normal user does the build.
if [[ "${1:-}" == "--in-container" ]]; then
    pacman -Syu --noconfirm --needed base-devel cargo pkgconf mpv fontconfig wayland \
        libxkbcommon libglvnd hicolor-icon-theme
    id builder >/dev/null 2>&1 || useradd -m builder
    install -d -o builder /cache/cargo /cache/target-"$TVDASH_CPU" /build
    cp /in/PKGBUILD /in/*.tar.gz /build/
    chown builder /build /build/*
    runuser -u builder -- env CARGO_HOME=/cache/cargo TVDASH_CPU="$TVDASH_CPU" \
        TVDASH_TARGET_DIR=/cache/target-"$TVDASH_CPU" \
        bash -c 'cd /build && makepkg --force --noconfirm'
    cp /build/*.pkg.tar.zst /out/
    exit 0
fi

for arg in "$@"; do
    case "$arg" in
        --host) mode=host ;;
        --v3) cpu=x86-64-v3 ;;
        *) echo "Unknown option: $arg" >&2; exit 2 ;;
    esac
done

version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$repo/Cargo.toml" | head -1)"
if [[ -n "$(git -C "$repo" status --porcelain --untracked-files=no)" ]]; then
    echo "Note: uncommitted changes are NOT in this package. Commit first to include them." >&2
fi

mkdir -p "$out"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
# Only what the build needs: docs/ and releases/ are hundreds of MB.
git -C "$repo" archive --format=tar.gz --prefix="tvdash-$version/" \
    -o "$stage/tvdash-$version.tar.gz" HEAD -- \
    Cargo.toml Cargo.lock CHANGELOG.md assets crates extras packaging
sed "s/@VERSION@/$version/" "$here/arch/PKGBUILD" > "$stage/PKGBUILD"

if [[ $mode == host ]]; then
    if ! command -v makepkg >/dev/null 2>&1; then
        echo "--host needs an Arch-based distro (makepkg). Leave it out to use a container." >&2
        exit 1
    fi
    (cd "$stage" && PKGDEST="$out" TVDASH_CPU="$cpu" \
        TVDASH_TARGET_DIR="$repo/target/arch-$cpu" makepkg --syncdeps --force)
else
    runtime="$(command -v podman || command -v docker || true)"
    if [[ -z "$runtime" ]]; then
        echo "Needs podman or docker (sudo dnf install podman), or run on Arch with --host." >&2
        exit 1
    fi
    # The named volume keeps crates and compiled dependencies between runs.
    # label=disable: let the container read these folders without relabelling them for SELinux.
    "$runtime" run --rm --pull=always \
        --security-opt label=disable \
        -v "$stage:/in:ro" \
        -v "$out:/out" \
        -v "$here/arch.sh:/arch.sh:ro" \
        -v tvdash-arch-cache:/cache \
        -e TVDASH_CPU="$cpu" \
        "$image" \
        bash /arch.sh --in-container
fi

pkg="$out/tvdash-$version-1-x86_64.pkg.tar.zst"
[[ -f "$pkg" ]] || { echo "The build finished but $pkg isn't there." >&2; exit 1; }
if [[ $cpu == x86-64-v3 ]]; then
    mv -f "$pkg" "${pkg%.pkg.tar.zst}_v3.pkg.tar.zst"
    pkg="${pkg%.pkg.tar.zst}_v3.pkg.tar.zst"
fi
echo "Wrote $pkg"
echo "Install on CachyOS / Arch:  sudo pacman -U ./$(basename "$pkg")"
```

### Docs in the same commit

- `docs/rpm-and-deb-packaging.md`: add an Arch / CachyOS section with the commands from §4.
- `releases/README.md`: add "Installing tvdash on CachyOS / Arch" with the commands from §5.
- `GEMINI.md`: add `./packaging/arch.sh` to the release commands that Jason runs.

Commit message: `Add Arch/CachyOS packaging (packaging/arch.sh)`

## 4. Build (Jason, on Fedora)

```bash
sudo dnf install podman        # once
./packaging/arch.sh            # any x86-64 PC
./packaging/arch.sh --v3       # optional: AVX2 CPUs only
cp dist/tvdash-<version>-1-x86_64.pkg.tar.zst releases/
```

The first run downloads the Arch image and compiles everything. Later runs reuse the `tvdash-arch-cache` volume. Have the disk swap from `docs/fedora-build-memory.md` switched on.

## 5. Install (on CachyOS)

```bash
sudo pacman -Syu               # update first: Arch doesn't support partial upgrades
sudo pacman -S --needed brave-bin xorg-xwayland
sudo pacman -U ./tvdash-<version>-1-x86_64.pkg.tar.zst
```

- **Upgrade:** run the same `pacman -U` with the newer file.
- **Remove:** `sudo pacman -R tvdash`. Settings in `~/.config/tvdash` and `~/.local/share/tvdash` stay.
- **Codecs:** Arch's `mpv` uses the full `ffmpeg`, so there's no RPM Fusion step.
- **Rebuild now and then:** Arch is a rolling release. If tvdash stops starting after a system update, rebuild the package.

## 6. GNOME or KDE Plasma

tvdash is built around GNOME. On Plasma (a common CachyOS choice) these parts differ:

| Feature | On GNOME | On Plasma |
|---|---|---|
| F12 back to tvdash | tvdash can add the shortcut | Add it by hand: System Settings › Keyboard › Shortcuts, command `tvdash --home`, key F12 |
| Screen names | Asked from GNOME at startup | Falls back to the window system's own list |
| Brave on the TV | `--window-position` through XWayland | Same flags, but KWin may place it differently (check 5) |
| Saved sign-ins | GNOME Keyring | KWallet, with its Secret Service support switched on |

## 7. Tests and checks

Cargo tests (Jason runs them):

```bash
cargo test -j 2 -p tvdash-player
```

Manual checks on the CachyOS machine. Report each as "needs checking" until Jason confirms it:

1. `pacman -U` installs cleanly, and tvdash shows in the app menu with its icon.
2. Plex sign-in survives a restart of tvdash and a reboot.
3. A Plex video plays inside the tvdash window, with hardware decoding (GPU use goes up, CPU stays low).
4. Screen blanking stays off during playback.
5. A streaming app opens full screen **on the TV**, keeps its sign-in, and shows the Back pill.
6. F12 returns to tvdash from Brave.

## 8. What was tested while writing this

| Part | Result |
|---|---|
| Brave lookup (§2) | Compiled; its new test passes |
| `arch.sh` and `package()` | Ran with a stand-in `makepkg`: right file names, and the same installed files as the RPM |
| Source list | The files it packs compile tvdash (Metro UI only) |
| Real build in the Arch container | **Not run.** The container image wasn't reachable. The first `./packaging/arch.sh` is the real test |

**Already failing on `development`:** `back_pill_worker_version_matches_manifest`. `extras/back-pill/manifest.json` says `1.5`, but `VERSION` in `worker.js` is still `1.4`. It isn't caused by this spec. The fix is to set `VERSION` to `'1.5'`.
