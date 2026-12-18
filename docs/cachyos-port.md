# CachyOS / Arch Linux Port & Build Notes

Summary of the CachyOS / Arch Linux support added to `tvdash` and the host steps to test, verify, and package it. For the standing install & upgrade guide, see [cachyos.md](cachyos.md).

## What Changed

- **Linux browser auto-detection** (`crates/core/src/config.rs`, `crates/player/src/browser.rs`):
  - Default `[browser] binary` is now `"auto"` on Linux as well as Windows (legacy `"brave-browser"` configs fall through the same lookup when `brave-browser` isn't on `PATH`).
  - Probes `PATH` for executable Widevine-capable Chromium binaries in order: `brave-browser`, `brave`, `brave-origin`, `brave-browser-beta`, `brave-beta`, `google-chrome-stable`, `google-chrome`, `microsoft-edge-stable`, `microsoft-edge`, `vivaldi-stable`, `vivaldi`.
  - Added `"Vivaldi"` to `display_name()` and unit tests covering Linux probing and `PATH` ordering.
- **Native Arch / CachyOS package** (`packaging/arch/PKGBUILD`, `packaging/arch.sh`, `.gitignore`):
  - Packages `/usr/bin/tvdash`, `/usr/share/applications/tvdash.desktop`, `/usr/share/icons/hicolor/scalable/apps/tvdash.svg`, and `/usr/share/tvdash/back-pill/*` into `dist/tvdash-<version>-1-x86_64.pkg.tar.zst` (matching the `.rpm` and `.deb` file lists).
  - Declares runtime `depends` including `mpv` (which provides `libmpv.so.2` and full H.264/HEVC `ffmpeg` on CachyOS/Arch), `fontconfig`, `wayland`, `libxkbcommon`, `libglvnd`, and `hicolor-icon-theme`, with `options=('!debug' '!strip' '!lto')`.
- **Docs** (`docs/cachyos.md`, `docs/rpm-and-deb-packaging.md`):
  - Documented prerequisites, building/installing via `pacman -U`, Widevine browser setup, keyring check, and `tvdash --home` shortcuts.

## Next Steps on the Host

### 1. Run unit tests for the modified crates
```bash
cargo test -j 2 -p tvdash-core
cargo test -j 2 -p tvdash-player
```

### 2. Live test before packaging
*(Install `mpv` first if you want video playback during `cargo run`, or let `pacman -U` pull it in during step 3.)*
```bash
sudo pacman -S --needed mpv
cargo run -j 2 -- --windowed --layout tv
```

### 3. Build and install the native CachyOS package
*(After live testing passes, bump the version and update `CHANGELOG.md` / `releases/README.md` if cutting a release.)*
```bash
cargo build --release -j 2
./packaging/arch.sh
sudo pacman -U ./dist/tvdash-1.18.0-1-x86_64.pkg.tar.zst
```
