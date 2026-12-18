# Building Release Packages for `tvdash` (`development`)

Standing release-packaging reference for **Fedora (`.rpm`)**, **Debian / Ubuntu (`.deb`)**, **CachyOS / Arch Linux (`.pkg.tar.zst`)**, and **Windows (install / USB bundle)**.

Before packaging a release on any platform, make sure the version is bumped in `Cargo.toml`, `CHANGELOG.md`, `docs/fedora-install.txt`, `docs/status.md`, and `releases/README.md`, and pull the latest `development` branch:

```bash
git checkout development
git pull
```

---

## 1. Fedora `.rpm` (`packaging/rpm.sh`)

### One-time prerequisite
```bash
cargo install cargo-generate-rpm
```

### Build & package
1. Build the release binary:
   ```bash
   cargo build --release -j 2
   ```
2. Generate the `.rpm` in `dist/`:
   ```bash
   ./packaging/rpm.sh
   ```
   Output: `dist/tvdash-<version>-1.x86_64.rpm`
3. Copy to `releases/` and install or upgrade on Fedora:
   ```bash
   cp dist/tvdash-<version>-1.x86_64.rpm releases/
   sudo dnf upgrade ./releases/tvdash-<version>-1.x86_64.rpm
   # (or for a fresh install: sudo dnf install ./releases/tvdash-<version>-1.x86_64.rpm)
   ```

---

## 2. Debian / Ubuntu `.deb` (`packaging/deb.sh`)

### One-time prerequisite
```bash
sudo apt install dpkg-dev
```
(`packaging/deb.sh --host` installs `cargo-deb` automatically if needed.)

### Build & package
1. Generate the `.deb` natively in `dist/` (builds into `target/deb`):
   ```bash
   ./packaging/deb.sh --host
   ```
   Output: `dist/tvdash_<version>-1_amd64.deb`
2. Copy to `releases/` and install or upgrade on Debian / Ubuntu:
   ```bash
   cp dist/tvdash_<version>-1_amd64.deb releases/
   sudo apt install ./releases/tvdash_<version>-1_amd64.deb
   ```

---

## 3. CachyOS / Arch Linux `.pkg.tar.zst` (`packaging/arch.sh`)

### One-time prerequisite
```bash
sudo pacman -S --needed base-devel rust pkgconf fontconfig
```

### Build & package
1. Build the release binary:
   ```bash
   cargo build --release -j 2
   ```
2. Generate the `.pkg.tar.zst` in `dist/`:
   ```bash
   ./packaging/arch.sh
   ```
   Output: `dist/tvdash-<version>-1-x86_64.pkg.tar.zst`
3. Copy to `releases/` and install or upgrade on CachyOS / Arch:
   ```bash
   cp dist/tvdash-<version>-1-x86_64.pkg.tar.zst releases/
   sudo pacman -U ./releases/tvdash-<version>-1-x86_64.pkg.tar.zst
   ```
   (See `docs/cachyos.md` for browser, keyring, and shortcut notes.)

---

## 4. Windows (`packaging/windows/`)

### One-time prerequisite
Ensure the mpv runtime is in `.vendor\` (see `docs/windows.md` / `packaging/windows/dev-setup.ps1`).

### Build & install for the current user
```powershell
cargo build --release -j 2
powershell -ExecutionPolicy Bypass -File .\packaging\windows\install.ps1
```
Optional flags: `-Autostart` (start `tvdash` at sign-in) or `-Uninstall` (keeps config, sign-ins, and browser profile).

### Pack a portable / USB-ready folder or `.zip`
```powershell
powershell -ExecutionPolicy Bypass -File .\packaging\windows\bundle.ps1
# or include a .zip archive:
powershell -ExecutionPolicy Bypass -File .\packaging\windows\bundle.ps1 -Zip
```
Output: `dist\tvdash-<version>-windows-x64\` (and `dist\tvdash-<version>-windows-x64.zip` with `-Zip`). Runs in place via `tvdash.exe` or installs on another PC via `Install.cmd`.
