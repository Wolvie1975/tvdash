# tvdash on CachyOS / Arch Linux (Build & `pacman` Install)

## One-time prerequisites
```bash
sudo pacman -S --needed base-devel git rust pkgconf fontconfig
```

- **Codecs & libmpv:** Arch / CachyOS ships full `ffmpeg` (H.264 / HEVC included) and bundles `libmpv.so.2` inside `mpv`, which `pacman -U` pulls in automatically when installing the package.
- **Streaming browser (Widevine DRM):** `tvdash` automatically detects `brave-browser`, `brave`, `brave-origin`, `google-chrome-stable`, `microsoft-edge-stable`, and `vivaldi-stable` on `PATH` (when `[browser] binary = "auto"`). If you don't have one yet, install e.g.:
  ```bash
  paru -S brave-bin          # or brave-origin-bin / google-chrome
  ```
  Enable **Widevine** when Brave prompts on the first DRM stream. (Or set `[browser] binary` explicitly in `~/.config/tvdash/config.toml`.)
- **Keyring (Secret Service):** Make sure a Secret Service provider such as `gnome-keyring` (GNOME / COSMIC) or `kwallet` (KDE Plasma) is running so Plex, TMDB, Tautulli, and SQL sign-ins can be saved. Check with `tvdash --check-keyring`.

## Build, package, and install / upgrade

From the repository root:

```bash
git pull
cargo build --release -j 2
./packaging/arch.sh
cp dist/tvdash-1.18.0-1-x86_64.pkg.tar.zst releases/
sudo pacman -U ./releases/tvdash-1.18.0-1-x86_64.pkg.tar.zst
```

*(Or build and install directly in one step from the PKGBUILD folder: `cd packaging/arch && makepkg -si`.)*

`pacman -U` handles both fresh installs and upgrades cleanly, installs `/usr/bin/tvdash`, the app-menu entry, icon, and `/usr/share/tvdash/back-pill/`, and runs pacman's desktop/icon cache hooks automatically. Your settings (`~/.config/tvdash/`), browser profile (`~/.local/share/tvdash/`), and keyring entries are preserved across upgrades.

## Optional polish

- **Hardware decoding (4K / low CPU):** Add `hwdec=auto` to `~/.config/mpv/mpv.conf` (AMD uses `mesa` VA-API out of the box; Intel needs `intel-media-driver`).
- **Home shortcut from streaming apps:** Bind `F12` (or your remote's Back key) to `/usr/bin/tvdash --home` in your desktop environment's keyboard shortcut settings (COSMIC Settings › Input Devices › Keyboard › Shortcuts, KDE System Settings › Keyboard › Shortcuts, or GNOME Settings › Keyboard).
- **Uninstall:**
  ```bash
  sudo pacman -R tvdash
  ```
