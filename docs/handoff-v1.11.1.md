# tvdash Handoff — v1.11.1 (2026-12-07)

## Current Git & Version State
- **Branch:** `development`
- **HEAD:** `af609e3` (`v1.11.1: Float Tab parade startup intro`), up to date with `origin/development`
- **Workspace version:** `1.11.1` (`Cargo.toml`)

## What's Landed on `development`
- **v1.11.1 (Float Tab parade intro):** Replaced the Float startup intro with Tab parade (`crates/app/ui/float/intro.slint`, `crates/app/ui/float/shell.slint`, `crates/app/src/intro.rs`, `logo_len` 2200 ms / `reveal_len` 1700 ms).
- **v1.11.0 (Control Deck & Car dash):**
  - Steam Deck **Control Deck** UI (`ui-deck` feature, `--layout deck`, `crates/app/ui/deck/*`, `crates/app/src/deck_nav.rs`, `crates/app/src/bridge/deck.rs`, `crates/app/src/layout.rs`).
  - **Car dash** (`car-dash`) screensaver face for TV UIs and Control Deck (`crates/app/src/car_dash.rs`, `crates/app/ui/shared/car_dash.slint`, `crates/app/ui/shared/clock_face_picker.slint`).
- **v1.10.1 (Leaf alerts & email):** 30 s tick alert tracking (`leaf::AlertTracker`), 5-minute warning toast, and optional `[email]` SMTP alerts (`tvdash --email-test`).
- **v1.10.0 (Float Dashboard UI):** `ui-float` enabled in default features (`classic`, `ps5`, `orbit`, `float`).

## Packaging / RPM Status
- **Latest committed RPM in `releases/`:** `tvdash-1.7.0-1.x86_64.rpm` (`tvdash-1.10.1-1.x86_64.rpm` is present locally/untracked in `releases/`).
- **`tvdash-1.11.1-1.x86_64.rpm`:** Not built yet.

## Next Steps (Host)
1. **Run unit tests:**
   ```bash
   cargo test -j 2 -p tvdash-core
   cargo test -j 2 -p tvdash -- --test-threads=1
   ```
2. **Run default-features live test:**
   ```bash
   cargo run -j 2 -- --windowed --layout tv
   ```
   - Optional feature checks:
     - Steam Deck UI: `cargo run -j 2 -p tvdash --no-default-features --features ui-deck -- --windowed --layout deck`
     - Leaf alert email test: `tvdash --email-test`
3. **Build and install the `1.11.1` RPM:**
   ```bash
   cargo build --release -j 2
   ./packaging/rpm.sh
   cp dist/tvdash-1.11.1-1.x86_64.rpm releases/
   sudo dnf upgrade ./releases/tvdash-1.11.1-1.x86_64.rpm
   ```
   - **Note on Steam Deck (`ui-deck`):** `ui-deck` is not enabled in `default` features (`crates/app/Cargo.toml`: `default = ["ui-classic", "ui-ps5", "ui-orbit", "ui-float"]`). A plain `cargo build --release -j 2` includes **Car dash** and the 4 TV UIs, not Control Deck. To include Control Deck in the release/RPM build:
     - Default TV UIs + Control Deck: `cargo build --release -j 2 --features ui-deck`
     - Control Deck only: `cargo build --release -j 2 --no-default-features --features ui-deck`
4. **Commit & push:** Commit the new RPM in `releases/` (and this handoff note), then `git push`.
