# tvdash: where things stand

Last updated 2026-12-29 (`v1.30.0` on `feature/float-homepage-UI-update`).

## Current development

**Float Home update (`v1.30.0`, `feature/float-homepage-UI-update`).** Smaller time card that fits its text, compact live games count card under it (refreshing every minute on Home, hiding when nothing is live / Sports hidden / filtered / another day / stale > 10 min), Just added card after Up next sharing one `FloatHomeCard` component, progress bar dark gradient fade, short `m` time left (including episodes across dashboards), and tighter two-line hero titles (`line-height-factor: 0.79` in `FitTitle`). `ui-float` tests passed and live check done; ready for default-features release build and RPM.

**Windows dashboard (`v1.29.1`).** Selecting All sections again returns to the original section, even after focus moves. The Windows tests passed (38 passed, one snapshot test skipped), and the live check passed.

**Sharper pictures, and no Jellyfin (`v1.29.0`, `feature/resolution-minor-adjustments`):** full-screen backdrops come at the display's resolution in every dashboard, and posters are larger above 1440p. Home's Up next and Just added cards and PS5's Search use wide artwork. PS5's Browse all shows the selected title's backdrop. Jellyfin is removed; Plex is the only media server.

App tests pass with default features, and the live test at 2560 × 1440 was fine. Merged into `development`. Built the unsigned Fedora package `releases/tvdash-1.29.0-1.x86_64.rpm`. Installed on the Fedora build host and confirmed working.

Waiting on you:

- On the 4K TV: sharpness of backdrops and posters, smooth scrolling in Browse all, and memory use (posters alone can take about 525 MB there).

## Earlier releases

**Beam dashboard (`v1.28.0`, `feature/beam-ui`):** a seventh dashboard next to Metro, PS5, Orbit, Float, Cinematic and Windows. The sections are rays around a lens with the clock. Notes: [`docs/beam/README.md`](beam/README.md). Plan: [`docs/beam/beam-build-spec.md`](beam/beam-build-spec.md).

All tests pass with default features, and the live test was fine. Built the unsigned Fedora package `releases/tvdash-1.28.0-1.x86_64.rpm`. Installed on the Fedora build host and confirmed working. The item-by-item [TV checklist](beam/beam-build-spec.md#to-check-on-the-tv) has not been ticked off. Merged into `development`.

**Windows dashboard (`v1.27.0`, `feature/windows-ui`):** a sixth dashboard next to Metro, PS5, Orbit, Float and Cinematic. Every section is a window, and Back zooms out to all of them. The Leaf button now asks My-Dashboard at once. Plan, and what was built differently: [`docs/windows/windows-build-spec.md`](windows/windows-build-spec.md).

Tested and walked through. Built the unsigned Fedora package `releases/tvdash-1.27.0-1.x86_64.rpm`. Installed on the Fedora build host and confirmed working. Still to check: the zoom and startup at 4K and on the TV computer.

**Unified base (`v1.26.0`):** Metro, PS5, Orbit, Float and Cinematic share their focus code, Settings and texts. GNOME and Googlebook are removed; their saved settings open Metro. Plan and results: [`docs/unified-base/build-spec.md`](unified-base/build-spec.md).

All tests pass with default features. Built the unsigned Fedora package `releases/tvdash-1.26.0-1.x86_64.rpm`. Installed on the Fedora build host and confirmed working. The page-by-page [TV checklist](unified-base/tv-checklist.md) has not been ticked off.

**Float dock redesign (`v1.25.0`, `feature/float-dock`):** every Float page, its Settings and its startup are rebuilt around an icon dock. Done, open checks and commands: [`docs/float-dock/progress.md`](float-dock/progress.md).

It is merged into `development`. All tests pass with default features.

Built the unsigned Fedora package `releases/tvdash-1.25.0-1.x86_64.rpm`. Installed on the Fedora build host and confirmed working.

The 1.24.0 release includes the PS5 section menu, full-width Cinematic bars and active league filters on the shared Scoreboard.
Its default build included seven dashboards. Existing River selections load Metro.

Built and verified the unsigned Fedora package `releases/tvdash-1.24.0-1.x86_64.rpm`. Confirmed installed on the Fedora build host.

- **`v1.23.0` (`feature/googlebook-ui`, Googlebook dashboard UI) — version bumped; ready for the Fedora build & RPM:**
  - Added the **Googlebook** dashboard UI (`ui-googlebook`, enabled in default features) alongside Metro, PS5, Orbit, Float, GNOME, River, and Cinematic — navigation rail, tonal surfaces, expressive shapes and wavy progress, Teal / Coral / Lavender / Sand accents, every spec page (Home, Apps, Information, Library, Browse all, Movie, Show, Collections, Collection page, Sports, Settings), "Shapes bloom to the rail" startup, and shared picker tile. Also a TMDB backdrop fallback for titles without server art.
  - Waiting on you: release build and RPM on Fedora (`./packaging/rpm.sh`).

- **`v1.21.1` (`development`) — Cinematic letter-strip polish & Circular disabled from default features; ready for RPM build:**
  - Fixed Cinematic **Library › Browse all** letter filter strip overlap and light-poster contrast with a dark translucent pill backing.
  - Removed `ui-circular` from default Cargo features (source stays intact behind opt-in `--features ui-circular` while design work continues). Includes Circular rescale, intro progress/skip, and right-dial length fixes.
  - Waiting on you: default-features live test, release build (`cargo build --release -j 1`), RPM build (`./packaging/rpm.sh`), and `dnf upgrade`.

- **`v1.21.0` (`feature/circular-ui`, Circular dashboard UI) — live-tested & version bumped; ready for Windows/release build & RPM:**
  - Added the **Circular** dashboard UI (`ui-circular`, enabled in default features) alongside Metro, PS5, Orbit, Float, GNOME, River, and Cinematic — left-edge section dial, Home v2 with full-screen Up Next backdrop and 4 most-recently-used apps, Apps arc with wheel scrolling, circular Information weather ring, Library & Browse all facing dials, Movie right-dial pages, Show season/all-episode wedge rings synced to `selected_season`, Collections & Collection page, Sports with wrapped real league pills, all 8 Settings sections wired, Ring-becomes-the-dial startup intro, and shared picker preview tile.
  - Waiting on you: Windows release build / installer (`cargo build --release -j 1`, `.\packaging\windows\bundle.ps1`) and Fedora RPM build (`./packaging/rpm.sh`).

- **`v1.20.0` (`feature/cinematic-ui`, Cinematic dashboard UI) — merged with `origin/development` (`v1.19.0`: River UI), live-tested & version bumped; ready for release build & RPM:**
  - Added the **Cinematic** dashboard UI (`ui-cinematic`, enabled in default features) alongside Metro, PS5, Orbit, Float, GNOME, and River — Fraunces/Inter title cards, 8 bundled weather sky backdrops, vertical scrolling lists/grids across Show, Collections, Collection, Apps, and Competitions, chronological Sports competitions with league labels, all 10 Settings categories wired with Quit confirmation, Leader + Letterbox startup intro, and shared picker preview tile.
  - Waiting on you: release build (`cargo build --release -j 2`), RPM build (`./packaging/rpm.sh`), and `dnf upgrade` on Fedora.

- **`v1.19.0` (`feature/river-ui`, River dashboard UI) — merged with `origin/development` (`v1.18.1` + `v1.18.2`), unit-tested & version bumped; ready for release build & RPM:**
  - Added the **River** dashboard UI (`ui-river`, enabled in default features) with horizontal timeline around the Now point, Space Grotesk typography, Central Time (`America/Chicago`), Accent setting (`Amber` / `Teal` / `Violet` / `Rose`), Sunrise startup animation, Tonight/Home (no sports), Information (3-day / 72-hour temperature curve), Apps (last use), Sports (league filters & competitions), Library & Browse all (lazy A–Z), Movie (runtime ticks fallback), Show (folded seasons), Collections (A–Z default + release years), Settings & Accounts, empty states, and shared picker preview tile.
  - Resolved merge conflicts with `origin/development` (`0c0dc1d`), keeping Paper/Blades/Control Deck/Car dash removed and keeping the three trivia screensavers.
  - Waiting on you: release build (`cargo build --release -j 2`), RPM build (`./packaging/rpm.sh`), and `dnf upgrade`.

- **`v1.18.2` (`feature/trivia-screensavers`, Redacted, Which came first?, Common thread) — unit-tested & version bumped; ready for fonts & release build:**
  - Added three movie-trivia screensavers (**Redacted**, **Which came first?**, **Common thread**) alongside the existing four, and updated the picker to two rows of four (Back at tile 7).
  - Added `characters`, `directors`, and `collections` to `MediaExtra`, raised Plex cast limit to 3, added per-face `LoadSaverPool` size (120 for Common thread), and added `items_by_keys` fallback.
  - Waiting on you: drop optional Google Fonts into `assets/fonts/`, uncomment the font imports in `redacted.slint` / `first.slint` / `thread.slint`, final live test, release build (`cargo build --release -j 2`), and RPM build (`./packaging/rpm.sh`).

- **`v1.18.1` (`feature/remove-paper-blades-deck`, remove Paper, Blades, Control Deck & Car dash) — unit-tested & version bumped; ready for live check and release build:**
  - Removed **Paper** (`ui-paper`), **Blades** (`ui-blades`), **Control Deck** (`ui-deck`, `Layout::Deck`, `LayoutSetting::Auto`/`Deck`, `deck_*` config keys), and **Car dash** (`car_dash.rs`, `shared/car_dash.slint`, `CarDash` global), plus `NunitoSans-*.ttf` and `RobotoMono.ttf`.
  - Remaining UIs: **Metro** (default), **PS5**, **Orbit**, **Float**, and **GNOME**.
  - Old configs with `dashboard_ui = "paper"` / `"blades"` load as **Metro**, `layout = "deck"` / `"auto"` load as **TV**, and `deck_*` keys are ignored.
  - Waiting on you: live TV checks, release build (`cargo build --release -j 2`), and RPM build (`./packaging/rpm.sh`).

- **`v1.18.0` (`feature/plex-screensavers`, Plex screensavers + Car dash fixes) — unit-tested and live-tested; ready for release build & installer:**
  - Four new screensavers (**Now showing**, **Guess the movie**, **Stack**, **Bounce**) replace the five old clock faces across all TV UIs, with a 4-card thumbnail picker + Back button, plain-pointer-move wake (1 s grace), separate saver image caches freed on close, and Plex-offline fallback.
  - Control Deck keeps Car dash while playing, with day theme (`is_day`), rain light (≥ 50 % in next 8 h), and `"alert"` warning triangle icon fixed.
  - Waiting on you: release build (`cargo build --release -j 2`) and Windows installer (`packaging\windows\bundle.ps1 -Installer`).

- **`v1.17.1` (`feature/add-Gnome-UI`, GNOME Library hover fixes) — `cargo check` passes; waiting on your live test:**
  - Shelf hover no longer shows the previous poster in Details; Browse all Details follows hover immediately (`tv_nav::hover_tile` → `gnome_library_follow_focus`).
  - Ticker Strip over streaming apps: the wheel scrolls again (the pinned `<body>` scrolls itself; back pill 1.5). Check a few sites that load more rows as you scroll; one that listens only for window scroll may stop loading more rows while Strip is on.
  - Windows installer built: `releases/tvdash-1.17.1-windows-x64-setup.exe` (release build of a3bb225, back pill 1.5).

- **`v1.17.0` (`feature/add-Gnome-UI`, GNOME Dashboard UI) — built, unit-tested and live-checked on Windows (debug):**
  - All GNOME pages, Settings + Quit and the startup animation. The shared picker with Back and rows of four was checked from Float and GNOME.
  - Waiting on you: say go for the release build (`cargo build --release -j 2`, then `packaging\windows\bundle.ps1 -Zip`). Check the startup logo on that build; debug builds can miss it. Then task 14, the Windows installer `.exe`.
  - `target/` is about 496 GB (490 GB of it debug). It's left alone until you say to clean it (`docs/build-disk-space.md`).

- **`v1.16.0` (`bugfix/paper-fix`, Ticker v2 + Windows Edge) — built & unit-tested; waiting on your live test:**
  - Ticker **Strip** style over Plex and streaming apps, the **Style** button in the HUD and the pill, and **Settings › Ticker** as its own section (STYLE capsule, live preview) in Metro, PS5, Orbit, Float, Paper and Blades. Settings content tiles start at `tv_nav::SETTINGS_FIRST` = 8 (`TvUi.settings-first`).
  - Windows always uses Edge (Chrome fallback, separate `-edge` profile next to an old Brave one); the UI names the real browser. One screen only (Dual removed).
  - Waiting on you: live test (spec §A7, §B5), then release build, `git push` and merge into `development`.

- **`v1.15.1` (`development`, Paper art in full colour, Metro dark-only, Classic config alias) — built & installed (RPM rebuilt 2026-12-11 10:13 after the first one held the old binary); ready to push:**
  - Paper content art (posters, stills, backdrops) shows as-is instead of halftone; `render_halftone` is kept but unused (Apps placeholder still uses the grey halftone block).
  - Paper smart crop (`paper/crop.rs`, `Slot::Hero` / `Slot::Band`): backdrops are cut to each slot's aspect around their detail; separate `paper_heroes` cache for the Home hero; Paper cover images use `vertical-alignment: top`.
  - Metro is dark-only (`MetroTheme.light: false`); its Settings › Display row 8 is now **accent** and cycles the accent instead of the app theme.
  - `DashboardUi::Metro` accepts `"classic"` so pre-1.15 configs load.
  - `releases/tvdash-1.15.0-1.x86_64.rpm` and `releases/tvdash-1.15.1-1.x86_64.rpm` committed.
  - Waiting on you: `git push`.

- **`v1.15.0` (`feature/metro-ui` → `development`, Metro dashboard UI) — tested & live-checked in Metro; merged with Paper (v1.14.0); waiting on tests and the release build:**
  - Metro replaces Classic (steps 1–12), plus step 13 polish: wheel and focus scrolling, layout fixes, Show episode detail, Settings › Accounts key editor and weather location / units. Spec: `docs/metro/metro-build-spec.md`.
  - Merge with Paper: Paper's Classic fallbacks now point at Metro (default features `ui-metro, ui-ps5, ui-orbit, ui-float, ui-paper, ui-deck`; Settings cycle Float → Paper → Metro).
  - Still open: Sports competitions three-column layout (§8.9), Collection decade headings, Leaf / MyNewsFeed account rows.
  - Waiting on you: tests, live check of Metro and Paper, release build off `development` (`cargo build --release -j 2`, `./packaging/rpm.sh`, `cp dist/tvdash-1.15.0-1.x86_64.rpm releases/`), then `git push`.

- **`v1.14.0` (`feature/paper-ui`, Paper Dashboard UI) — live-checked; ready for release build & RPM:**
  - Added the **Paper** Dashboard UI (`ui-paper` enabled by default), bundled Oswald & Roboto Mono fonts, pre-rendered black-on-paper halftone pipeline (`crates/app/src/paper/halftone.rs`), all Paper screens (Home, Apps with black-ink logos, Information, Library, Browse all, Movie, Show, Collections, Collection, Sports, Search, Settings + Quit), and P2 → P1 startup animation.
  - Waiting on you: run release build (`cargo build --release -j 2` / `./packaging/rpm.sh`), install/upgrade the `.rpm`, then commit & `git push`.

- **`v1.13.0` (`feature/ticker`, ticker team logos + YouTube full-screen fix) — built, installed & checked; ready to push & merge:**
  - Ticker scores show team logos on a light gray disc (both bars). `guard.js` skips YouTube, whose full-screen button the guard broke.
  - The tvdash Brave profile had a second, manually loaded copy of the extension from `/usr/share/tvdash/back-pill` (old `guard.js`); removed in `brave://extensions`. Look there first if a pill change seems to have no effect.
  - `releases/tvdash-1.13.0-1.x86_64.rpm` committed. Waiting on you: `git push`, then merge `feature/ticker` into `development`.

- **`v1.12.0` (`feature/ticker`, news & sports ticker) — built, installed & checked; ready to push & merge:**
  - Ticker over Plex and over streaming apps (back pill + `guard.js`), HUD tile / pill button / F8 / `--ticker`, and **Settings › Sports & ticker** (source bubbles, panel, five capsules) in Classic, Orbit, Float and PS5 (split into Sports and Ticker sections in v1.16.0). Sports follows and alerts removed.
  - Extension 1.3: after an update Brave can keep the old background worker; the pill then shows a **Reload needed** card (reload the extension in `brave://extensions` with Developer mode on, then F5). Seen and cleared once after installing the RPM.
  - `releases/tvdash-1.12.0-1.x86_64.rpm` committed. Waiting on you: `git push`, then merge `feature/ticker` into `development`.

- **`v1.11.5` (`development`, Float UI polish) — ready for tests, release build & commit:**
  - Float progress bars fill from the left; Quick/detail panel more transparent (~55%) and moved 30 px right.
  - Waiting on you: `cargo test -j 2 -p tvdash -- --test-threads=1`, release build (`cargo build --release -j 2` / `./packaging/rpm.sh`), then commit & `git push`.

- **`v1.11.4` (`development`, Fedora `.rpm` rebuild) — ready for release build & commit:**
  - Version bump to `1.11.4` to rebuild the Fedora `.rpm` package for deployment.
  - Waiting on you: run release build (`cargo build --release -j 2` / `./packaging/rpm.sh`), then commit & `git push`.

- **`v1.11.3` (`development`, Control Deck Layout & UI switchers) — ready for release build & commit:**
  - Added **Layout** (`AUTO | DUAL | TV | DECK`) and **TV Dashboard UI** (`Classic | PS5 | Orbit | Float`) controls to `01 · DISPLAY` in `crates/app/ui/deck/settings.slint`, and added **Control Deck** to the Dashboard UI selector on Steam Deck (`is_steam_deck`) so you can switch back and forth from any UI.
  - Waiting on you: run release build (`cargo build --release -j 2` / `packaging/rpm.sh`), then commit & `git push`.

- **`v1.11.2` (`development`, Control Deck enabled in default builds) — ready for release build & commit:**
  - Added `ui-deck` to `default` features in `crates/app/Cargo.toml` so release/RPM builds include `DeckShell` instead of the blank stub.
  - Waiting on you: run release build (`cargo build --release -j 2` / `packaging/rpm.sh`), then commit & `git push`.

- **`v1.11.1` (`development`, Float "Tab parade" startup intro) — ready for release build & commit:**
  - Replaced the Float Now Bar startup intro with **Tab parade** (`ui/float/intro.slint`, `ui/float/shell.slint`, `intro.rs`: `logo_len` 2200 ms, `reveal_len` 1700 ms).
  - Waiting on you: run release build (`cargo build --release -j 2` / `packaging/rpm.sh`), then commit & `git push`.

- **`v1.11.0` (`feature/control-deck`, Steam Deck Control Deck + Car dash screensaver) — merged into `development`:**
  - Added **Control Deck** (`ui-deck` feature, `--layout deck`, pure `decide_layout` DMI/output detection, window placement + unplug policy, Home, Library, Movie/Show/Collection insert cards, Apps radio presets, Sports green board, Settings + Screens/Face pickers, Ignition intro) and **Car dash** (`car-dash` screensaver face for TV + Deck).
  - Waiting on you: test on Steam Deck (`M0` extension/placement spike + `--features ui-deck -- --layout deck`), run release build, then commit & `git push`.

- **`v1.10.1` (`development`, Leaf alert fixes + 5-minute warning + alert emails) — needs tests & live check:**
  - Leaf alerts now run on the 30 s tick too (`leaf::AlertTracker`), fixing the often-missed "charge done" toast; added the 5-minute warning; optional `[email]` (SMTP via `lettre`) for the warning and done alerts.
  - Waiting on you: `cargo test -j 2 -p tvdash-core`, `cargo test -j 2 -p tvdash-widgets`, `cargo test -j 2 -p tvdash -- --test-threads=1`; fill in `[email]` in config.toml and do a live check; then commit & push.

- **`v1.10.0` (`development`, Float Dashboard UI + Leaf charging toasts) — ready for release build & push:**
  - Added the **Float** Dashboard UI (`ui-float` enabled by default alongside Classic, PS5, and Orbit), bundled OFL Manrope font, `FloatFrost` pre-blurred backdrop pipeline, all Float screens (Home, Apps, Information, Library, Browse, Show, Movie, Collections, Collection, Sports, Settings, Quit dialog), Float startup intro, and Leaf charging state-transition toasts across all UIs.
  - Waiting on you: run release build (`cargo build --release -j 2` / `packaging/rpm.sh`) & `git push`.

- **`v1.9.1` (`bugfix/appui`, PS5 Home row tile overlap fix) — merged:**
  - Fixed PS5 Home horizontal app row positioning (`ui/ps5/home.slint`, `ui/ps5/row_tile.slint`) so tiles slide dynamically around the expanded focused tile without leaving a gap after **What's On** or overlapping adjacent app tiles.

- **`v1.9.0` (`feature/info-section`, Blades off + Information section & Leaf charging) — ready for commit/merge/push:**
  - Turned `ui-blades` off in default builds; added **Information** section (weather, 8h/5d, NWS advisory, My-Dashboard Leaf charging) and Home cards across Orbit, Classic, and PS5, plus Leaf status on the screensaver strip, and removed Next Game from Home.
  - Waiting on you: commit & merge to `development`, `git push`, then pull via the in-app **Software update** (or build `.rpm` / `.deb`).

- **Blades:** switched off in default builds (code kept behind `ui-blades`).

- **`v1.8.0` (`development`, Orbit Library · Spotlight) — ready for commit/push & release builds:**
  - Replaced the Orbit Library 2C shelf rail, 3 × 2 grid, and detail card with the **Spotlight** landing (`ui/orbit/library.slint`, `ui/orbit/controls.slint`, `orbit/library_rail.rs`, `bridge/library.rs`, `tv_nav.rs`).
  - Waiting on you: commit & `git push`, then pull via the in-app **Software update** (or build/package `.rpm` / `.deb`).

- **`v1.7.0` (`development`, In-app Self-Update & Source Build) — committed, ready for Windows/RPM/DEB builds:**
  - Added **Software update** card (`Check` + `Build & update`) to **Settings › What's new** in Classic, Blades, Orbit, and PS5 (`updater.rs`, `config.rs` `[general] repo_dir`, `install.ps1 -Relaunch`).
  - Waiting on you: build/install on Windows, and build the `.rpm` / `.deb` on Fedora/Ubuntu (`docs/rpm-and-deb-packaging.md`).

- **`v1.6.3` (`development`, Player HUD Audio & Subtitles track picker) — committed:**
  - Added Audio and Subtitles track picker popover to the player HUD (`ui/tv/player_hud.slint`, `crates/player/src/mpv.rs`, `libmpv.rs`, `controller.rs`).
  - Waiting on you: build/install on Windows, and build the `.rpm` / `.deb` on Fedora/Ubuntu (`docs/rpm-and-deb-packaging.md`).

- **`v1.6.2` (`development`, PS5 Library landing hero buttons) — committed:**
  - Fixed **Play**, **From start** (Movies), and **Show page** (TV Series) in the PS5 Library landing hero (`ui/ps5/library.slint`) to use `LibraryLanding.focus.rating-key`.
  - Waiting on you: build/install on Windows, and build the `.rpm` / `.deb` on Fedora/Ubuntu (`docs/rpm-and-deb-packaging.md`).

- **`v1.6.1` (`development`, PS5 Home spacing & Settings Quit) — committed:**
  - Added spacing after the PS5 Home What's On tile (`ui/ps5/home.slint`) and added **Quit tvdash** with two-click confirmation to the PS5 Settings left rail (`ui/ps5/settings.slint`), on top of `v1.6.0` (PS5 UI reactivation, `PsMovie`, `PsShow`, `Line-to-tile` intro, and Orbit/PS5 Home cleanup).
  - Waiting on you: build the release/RPM on Fedora (`cargo build --release -j 2`, `./packaging/rpm.sh`, `cp dist/tvdash-1.6.1-1.x86_64.rpm releases/`, `sudo dnf upgrade ./releases/tvdash-1.6.1-1.x86_64.rpm`), then merge to `development`.

- **`v1.5.1` (`feature/disable-first-run-setup`, setup off & screensaver seconds) — committed, not packaged:**
  - First-run setup turned off (`ENABLED = false` in `src/setup/mod.rs`): no setup on fresh installs, Run setup again hidden in every UI, `tvdash --setup` still opens it. Brief moved to `docs/new concepts/first-run-setup/` for a rethink.
  - Screensaver clock always shows seconds and updates every second (`clock.rs`, `clock_face.rs`).
  - Waiting on you: build the RPM on Fedora (`packaging/rpm.sh`; `docs/fedora-install.txt` and `releases/README.md` already point to `1.5.1`), merge to `development`.
  - Open: Brave not found on Ubuntu. On Linux `[browser] binary` is the literal `brave-browser`; a Snap (`brave`) or Flatpak (`com.brave.Browser`) install isn't found. Workaround: set the full path in `config.toml`, or install Brave from its apt repo.

- **`v1.5.0` (`development`, first-run setup, Edge first and F12 on Windows) — committed & packaged (`releases/tvdash-1.5.0-1.x86_64.rpm`):**
  - First-run setup ("scan, then walk") for fresh installs, `tvdash --setup` and Settings › Display › Run setup again (`src/setup/`, `ui/setup/`); Edge first on Windows with existing Brave profiles kept; F12 global hotkey on Windows (`src/hotkey.rs`). Brief (now in concepts): `docs/new concepts/first-run-setup/`.
  - RPM built and packaged (`docs/fedora-install.txt` and `releases/README.md` point to `1.5.0`). Run `git push` when ready.
- **`v1.4.1` (`development`, Orbit Settings parity & Blades site reorder) — committed & packaged (`releases/tvdash-1.4.1-1.x86_64.rpm`):**
  - Brought Orbit Settings to parity with Classic/Blades (`Theme`, `Sleep warning`, `Weather location`, full `Sites` list with reorder/hide/edit, `Sports` tab, `Server` libraries/activity/`Scan all`, `Diagnostics` services/files, and `What's new` changelog) and added `↑`/`↓` reorder buttons to Blades Sites (`ui/orbit/settings.slint`, `ui/v3/settings.slint`).
  - Run `git push` when ready.
- **`v1.4.0` (Windows build, Sports tab toggle, Movies-first Library, Orbit clock ring) — committed & packaged (`releases/tvdash-1.4.0-1.x86_64.rpm`):**
  - Windows 10/11 build and install (`docs/windows.md`) plus a USB bundle (`packaging/windows/bundle.ps1`); `[sports] show_tab` toggle (off by default) in every skin; Movies before TV Series on the Blades and Classic Library landing; accent ring on the Orbit clock badge.
  - RPM built and installed on Fedora; `docs/fedora-install.txt` and `releases/README.md` point to `1.4.0`. Waiting on you: `git push`.
  - Fixed (machine setup, no code change): Fedora sign-ins lost after restart. After the oo7 0.7.3 upgrade, `oo7-daemon.service` was disabled; enabled it with `systemctl --user enable --now oo7-daemon.service`. See `docs/fedora-signin-lost-on-restart.md` on `feature/fedora-fix`.

- **`v1.3.0` (`development`, Dual-screen TV idle suggestions) — committed & packaged (`releases/tvdash-1.3.0-1.x86_64.rpm`):**
  - Replaced the two-screen TV idle screen with `TvIdle` (1440p, display-only): 12 h clock + date/weather + hint header, 6-slot deduplicated content suggestions (`Up next`, `Finish the season`, `Added this week`, `Popular here`, `Continue`, `New episode`), and an 8-app A–Z row with 24 h recent accent borders (`ui/dual/tv_idle.slint`, `ui/tv.slint`, `idle_suggestions.rs`, `plex.rs`).
  - Run `git push` when ready.
- **`v1.2.0` (`development`, Clock screensaver & face picker) — committed & packaged (`releases/tvdash-1.2.0-1.x86_64.rpm`):**
  - Replaced `TvAmbient` and `V3Ambient` with SmartClock's Instrument-styled `ClockScreensaver` (`Digital`, `Chronograph`, `Split-flap`, `Tape`), info strip, 24 h `DayTimeline`, night-mode dimming, and restyled **Up Next** card; added **Settings › Display › Screensaver clock** (`ClockFacePicker`) & **Preview screensaver** across **Classic**, **Blades**, **Orbit**, and **PS5**; removed the poster wall and `tiny-skia`.
  - Run `git push` when ready.
- **`v1.1.2` (`development`, hide Quick Switch) — committed (`4710cd6`) & packaged (`releases/tvdash-1.1.2-1.x86_64.rpm`):**
  - Hid Quick Switch from Apps and Settings › Display across **Classic**, **Blades**, and **Orbit**, and updated `tv_nav.rs` focus rects/activation.
  - Run `git push` when ready.
  - Untracked design specs ready for next work in `docs/new concepts/movie_screens/`: `tvdash-clock-screensaver.md` and `tvdash-clock-screensaver-agent.md`.
- **`v1.1.1` (`development`, dual-screen playback stutter fix) — committed & packaged (`releases/tvdash-1.1.1-1.x86_64.rpm`):**
  - Scoped `video::install`'s per-frame `request_redraw()` to `TvWindow` only in `dual` mode and `LaptopWindow` only in `tv` mode (`video.rs`, `tv_nav.rs`).
- **`v1.1.0` (`development`, 2-screen mode & shared floating player dock) — committed & packaged (`releases/tvdash-1.1.0-1.x86_64.rpm`):**
  - Re-enabled `Automatic` / `Dual screen` / `TV only` layout switching (`main.rs`, `displays.rs`, `tv_nav.rs`, Classic/Blades/Orbit Settings) and added `DualPlayerBar` across all UIs (`ui/shared/dual_player_bar.slint`, `ui/laptop.slint`).
    - `cp dist/tvdash-1.1.0-1.x86_64.rpm releases/`
    - `sudo dnf upgrade ./releases/tvdash-1.1.0-1.x86_64.rpm`
- **`v1.0.2` (`development`, Orbit Library Shelf rail) — packaged (`releases/tvdash-1.0.2-1.x86_64.rpm`):**
  - Replaced Orbit Library landing with the 3-column **Shelf rail → 3 × 2 poster grid → Detail card** layout (`ui/orbit/library.slint`, `ui/orbit/controls.slint`, `orbit/library_rail.rs`, `bridge/library.rs`, `tv_nav.rs`).
  - **Next (on host):**
    - `cargo test -j 2 -p tvdash -- --test-threads=1`
    - `cargo run -j 2 -- --windowed --layout tv`
    - `cargo build --release -j 2`
    - `./packaging/rpm.sh`
    - `cp dist/tvdash-1.0.2-1.x86_64.rpm releases/`
    - `sudo dnf upgrade ./releases/tvdash-1.0.2-1.x86_64.rpm`
- **`v1.0.1` (`development`, Classic Settings & Classic/Blades Apps polish) — packaged (`releases/tvdash-1.0.1-1.x86_64.rpm`):**
  - Classic Settings Display two-column grouped layout, Classic Settings Sites 2-column grid, `QuickSwitchPicker` `← Back` / `TabBar` fix, and **Last played** + **Quick Switch** added to Classic & Blades Apps (`ui/tv/settings.slint`, `ui/tv/shell.slint`, `ui/tv/apps.slint`, `ui/v3/apps.slint`, `tv_nav.rs`).
  - **Next (on host):**
    - `cargo test -j 2 -p tvdash -- --test-threads=1`
    - `cargo run -j 2 -- --windowed --layout tv`
    - `cargo build --release -j 2`
    - `./packaging/rpm.sh`
    - `cp dist/tvdash-1.0.1-1.x86_64.rpm releases/`
    - `sudo dnf upgrade ./releases/tvdash-1.0.1-1.x86_64.rpm`
- **`v1.0.0` (`development`, v1.0 release) — packaged (`releases/tvdash-1.0.0-1.x86_64.rpm`):**
  - Orbit Apps center logo, left-hand **Quick Switch** summary + **`Adjust in Settings ›`**, and right-hand **Last played** app card (`ui/orbit/apps.slint`, `state.slint`, `bridge/home.rs`, `tv_nav.rs`).
  - **Next (on host):**
    - `cargo test -j 2 -p tvdash -- --test-threads=1`
    - `cargo run -j 2 -- --windowed --layout tv`
    - `cargo build --release -j 2`
    - `./packaging/rpm.sh`
    - `cp dist/tvdash-1.0.0-1.x86_64.rpm releases/`
    - `sudo dnf upgrade ./releases/tvdash-1.0.0-1.x86_64.rpm`
- **`v0.1.83` (`development`, Orbit Apps center logo & Quick Switch summary) — built:**
  - Centered app logo in the Orbit Apps dial (`ui/orbit/apps.slint`), left-hand Quick Switch summary + **`Adjust in Settings ›`** link (`ui/orbit/apps.slint`, `tv_nav.rs`), and updated roadmap decisions (`docs/status.md`).
  - **Next (on host):**
    - `cargo build --release -j 2`
    - `./packaging/rpm.sh`
    - `cp dist/tvdash-0.1.83-1.x86_64.rpm releases/`
- **`v0.1.82` (`development`, Orbit Library landing polish) — committed & packaged (`releases/tvdash-0.1.82-1.x86_64.rpm`):**
  - Hero description in a glass box; time-left line above the title hidden when it repeats the Play label; Recently added label in an accent-blue pill; Continue watching pill lined up with the first row (`ui/orbit/library.slint`).
  - Pushed to `origin/development`. Nothing is waiting on you.
  - **Open polish items (optional):** gradients that fade to `transparent` remain in 7 files (Classic Show, Blades Movie/Show/Apps, ambient and focus backdrops) and can show a grey band on light themes; fix by fading to `<color>.with-alpha(0)` as in `ui/tv/movie.slint`. The Movie page collection link is missing for some movies (e.g. Bourne); accepted, since the Collections page covers it.
- **`v0.1.81` (`movie-page`, Orbit Library row pills) — committed & packaged (`releases/tvdash-0.1.81-1.x86_64.rpm`):**
  - Library landing Continue watching / Finish the season rows on glass pills running to the right edge, as on Home (`ui/orbit/library.slint`).
- **`v0.1.80` (`movie-page`, Orbit Library & Home polish) — committed & packaged (`releases/tvdash-0.1.80-1.x86_64.rpm`):**
  - Continue watching / Finish the season label in an accent-blue glass pill; Screensaver / Sleep glyphs centred with hover labels (`ui/orbit/library.slint`, `ui/orbit/shell.slint`).
- **`v0.1.79` (`movie-page`, Movie page in Orbit · Classic · Blades) — committed & packaged (`releases/tvdash-0.1.79-1.x86_64.rpm`):**
  - `PlexClient::movie_detail` & `PlexClient::scrobble` (`crates/media/src/plex.rs`), `MovieDetail`/`MovieExtras`/`MovieCollection`/`OpenMovie`/`SetMovieWatched` (`crates/core/src/events.rs`), `play_label` + collection link (`crates/app/src/movie.rs`), controller (`crates/app/src/controller.rs`), shared `MoviePageState` (`ui/state.slint` + `bridge/movie.rs` + `callbacks.rs`), `Page::Movie` + `open-movie` navigation (`shell_tv.rs`, `tv_nav.rs`), and UI pages (`ui/orbit/movie.slint`, `ui/tv/movie.slint`, `ui/v3/movie.slint`).
  - Live-check fixes: shared `FitTitle` for Movie/Show titles, Classic scrim fix, Blades framed backdrop card, Orbit play ring centring.
  - Known gaps: Home still plays movies directly; PS5 has no Movie page; the collection link sometimes doesn't appear (accepted).
- **`v0.1.78` (`feature/feature-pack-1`, Feature Pack 1: Quick switch, Credits Up Next, Weather alerts, Show extras) — committed & packaged (`releases/tvdash-0.1.78-1.x86_64.rpm`):**
  - **Part A (Quick switch):** Added `[tv] quick_switch` / `quick_switch_key` (`F9`), `GET/POST /quick`, the Back pill **Switch** button & overlay (`extras/back-pill/`), and **Settings › Display › Quick switch** (`QuickSwitchPicker` across Classic, Blades, and Orbit).
  - **Part B (Credits Up Next & shared Up Next card):** Added Plex `credits` marker reading (`includeMarkers=1`), controller `PlayNextNow` / `WatchCredits` handling, and shared `NextEpisodeCard` mounted once in `laptop.slint` (with 10 s countdown at credits, replacing the per-UI modals and fixing the invisible prompt in Orbit).
  - **Part C (Severe-weather alerts):** Added NWS alerts poller (`[weather_alerts]`), `WeatherWarning` takeover + `WeatherBanner` + `WeatherCard` + playback pause + Back pill `/weather` overlay + `--weather-test`.
  - **Part D (Show trailers & extras):** Added Plex `extras()` reader, `Command::PlayExtra`, `ShowPageState` Trailer button + Extras tab across Classic, Blades, and Orbit.
  - **Next (on host):**
    - `cargo build --release -j 2`
    - `./packaging/rpm.sh`
    - `cp dist/tvdash-0.1.78-1.x86_64.rpm releases/`
- **`v0.1.77` (`development`, efficiency & parity phase 1 + Orbit Library focus fix) — tests & live check passed, version bumped, ready for RPM build:**
  - **Done since `v0.1.75`:**
    - **Orbit Library landing focus (`state.slint`, `orbit/library.slint`, `bridge/library.rs`):** Wired the Play button, time-remaining label, progress ring, and `"Show page"` pill to `LibraryLanding.focus` so hovering other items updates them instead of staying pinned to `shelf1[0]`.
    - **Smaller release binary (`Cargo.toml`):** Added `[profile.release] strip = "symbols"` (~70 MB binary, ~18.0 MB RPM).
    - **Idle & refresh efficiency (`bridge/mod.rs`, `tv/ambient.slint`, `v3/ambient.slint`):** Cached bundled league logos in a thread-local `OnceCell` (plus `espn-championship` match), slowed screensaver wall drift to 15 fps (`66ms` / `0.8px`), and skipped unchanged empty `NowPlaying` session refreshes.
    - **Screensaver & Settings focus (`callbacks.rs`, `tv_nav.rs`):** Fixed the Screensaver quick button to start ambient and set `TvUi.ambient = true`, and focused the Dashboard UI row per UI after switching.
    - **UI Cargo features (`crates/app/Cargo.toml`, `build.rs`, `ui/laptop.slint`, `ui/stubs/`):** Added `ui-classic`, `ui-blades`, `ui-ps5`, `ui-orbit` features; `ui-ps5` is excluded from `default` builds while its design is reworked.
  - **Next (on host):**
    - Build and package `v0.1.77`:
      - `cargo build --release -j 2`
      - `./packaging/rpm.sh`
      - `cp dist/tvdash-0.1.77-1.x86_64.rpm releases/`
- **PS5 Dashboard UI (`v0.1.70`)** is complete on `feature/add-uis` with [tvdash-0.1.70-1.x86_64.rpm](releases/tvdash-0.1.70-1.x86_64.rpm).
- Reference to build/upgrade an RPM on the TV machine:
  ```bash
  cargo build --release -j 2
  ./packaging/rpm.sh
  cp dist/tvdash-<version>-1.x86_64.rpm releases/
  sudo dnf upgrade ./releases/tvdash-<version>-1.x86_64.rpm
  ```

## Done

| Area | State |
|---|---|
| v1 (M1–M6) | Built: Plex + Jellyfin sign-in, Continue Watching, mpv playback with progress sync, streaming sites in Brave, weather, first-run setup, Library |
| Laptop redesign | Built: two columns, poster tint, Dark / Stone / Mist, touch-first, 5-column service grid with Add service and long-press edit |
| v1.1 | Built: manage streaming sites, Where to watch (TMDB), service logos, Display settings, stale/error states, Diagnostics, pixel shift, crossfades |
| Tile logos | TMDB logos kept on disk in `~/.local/share/tvdash/logos/`; per-site `logo = "path"` override in `[[streaming]]` |
| TV-only layout, step 1 | Built: side rail, 10-foot screens, arrow/OK/Back navigation, ambient clock, `tvdash --home`, live layout switch |
| TV-only layout, step 2 | Built: Plex/Jellyfin video plays inside the tvdash window through libmpv; floating player HUD and live PIP mini-player |
| Library v0.1.3 | Built: smart shelves, full-width Browse All with A–Z filter, shelf caching |
| TV-only step 3 (v0.1.4–v0.1.5) | Built: 10-foot Search (6×6 keyboard + physical typing + detail), Library parity (smart shelves, 8-col A–Z Browse All ignoring leading articles + Show detail), scrollable Settings + version number, Audio/Subs/Vol/Prev-Next Episode controls (also Prev/Next Ep on dashboard), Night mode forcing Dark on TV, local HTTP Phone Remote (`:8765`) |
| Cleanup | `bridge.rs` split into `bridge/` (home, library, accounts, status); repeated controller code folded |
| TV-only v2 Tile Hub (v0.1.13–v0.1.24) | Complete on branch `tv-tile-hub-v2`: top TabBar, spatial focus (`focus.rs`), page stack (`shell_tv.rs`), proportional 1080p→1440p/4K scaling (`TvUi.u`), Home 2×3 Continue Watching (movies + TV via `/hubs/continueWatching/items`, capped at 6) + Weather tile + Clock/Plex Up Next left tile + Hero poster with play overlay when paused (`v0.1.24`), Services 5×2 brand tiles with scaled SVGs + last-3 recent tracking (`recent.rs`), Back-to-tvdash Brave extension (`extras/back-pill`, `:47800/home`), vertical Library shelves (Finish the Season on TV, Collections on Movies, Browse All A–Z 8-col grid), 3-col vertical Show episodes + Collection panorama, Search 6×6 keyboard, Settings sub-tabs (Display + Phone Remote QR + Weather Location lookup, Accounts, Server, What's new), Player HUD with Subtitles & Audio toggles, Up Next modal (`Play Next` / `Back to Dashboard`), Ambient idle |
| Blades, Sleep Timer & Themes (v0.1.46–v0.1.52) | Built: **Blades** (`ui/v3/`) dashboard UI with Up Next prompt, Next ep HUD control (both UIs), Accounts actions/editing, Screensaver activation, Browse-all poster fetching & `#`/`A–Z` alignment, Library Continue Watching freshness (`X-Plex-Container-Size=30`, refresh on load, 5 min shelf cache TTL), **Sleep Timer** (`sleep.rs`, picker, chip, warning card, Brave pill overlay, `tvdash --sleep` CLI, `GET/POST /sleep`, `state.json` persistence, `hold_sleep_timer` for Google Meet), and **Espresso** / **Aubergine** / **Kansas** (KU Crimson & Blue) themes |

Decisions made along the way:
- **Themes:** no "Follow system" option. Keep the three explicit themes (Dark / Stone / Mist).
- **Favicon fallback for tile logos:** skipped. Without a logo, tiles show the name.
- **Calendar and homelab:** removed from scope for good (2026-11-11).
- **Two-screen layout:** keeps using mpv's own window. In-window video is TV-only.
- **Home Hero when returning from video:** pauses playback and shows the still poster with a play-icon overlay instead of rendering minimized live video (`v0.1.24`).
- **HDMI-CEC & v4 roadmap (2026-11-27):** removed from scope (using a dedicated remote; PC hardware doesn't support CEC; Ollama / watch stats / Home Assistant / cross-service watchlist dropped).

## Next

In the order agreed or planned:

1. **Skip intro:** wire Plex `intro` markers to the HUD/player skip-intro action.
2. **Sports alerts redesign:** rethink how sports alerts work.

## Things to check on the TV machine

- Switch to TV only (Settings › Display › Layout) and play something from Continue Watching.
  It should open full screen inside tvdash. Enter shows the overlay, Space pauses, ←/→ seek,
  Esc goes to Home with the video still playing behind it.
- If there's sound but a black or frozen picture, that's not caught by the automatic
  fallback. Run `MPV_LOG=v tvdash` from a terminal to see mpv's log (look for the
  `GL_VERSION` line and which `hwdec` it picked).
- Without signing in to anything: `cargo run --release --example video -- ~/Videos/film.mkv`
  plays a file through the same drawing code.
- The log line `video drawing in the window` means the in-window path is active;
  `in-window video failed` means it fell back to mpv's window (the reason follows).

## Build, test, deploy

```bash
cargo build --release                       # target/release/tvdash
cargo test                                  # unit + headless UI tests
cargo test -- --include-ignored             # + end-to-end (python3) and libmpv tests
cargo run --example snapshot -- out.png tv  # render a screen to PNG without a display
cargo run --example video -- <file|URL> [snapshot dir]   # in-window video check
packaging/install.sh [--autostart]          # install on this machine
packaging/bundle.sh                         # dist/tvdash-<version>-x86_64.tar.gz for another machine
```

The binary needs glibc 2.39+ and fontconfig. libmpv is loaded at runtime, not linked.
More: [running.md](running.md) (day to day), [deploying.md](deploying.md) (another machine).

## Dev container notes

- The container is Debian (trixie); the TV machine is Fedora 44. Builds from the container
  run on the host.
- Installed by hand on 2026-11-12, and lost if the container is rebuilt: `libmpv2`,
  `libmpv-dev`, `mpv`, `xvfb`, Mesa GL. Without libmpv, `cargo test -- --include-ignored`
  fails the three libmpv unit tests (the controller's in-window test skips itself). To keep
  them, add to `../.devcontainer/devcontainer.json`:
  `"postCreateCommand": "sudo apt-get update && sudo apt-get install -y libmpv2 xvfb libgl1-mesa-dri"`.
- Visual check of in-window video in the container:
  ```bash
  Xvfb :99 -screen 0 1920x1080x24 &
  DISPLAY=:99 WAYLAND_DISPLAY= target/debug/examples/video "av://lavfi:testsrc2=size=1280x720:rate=25" /tmp/shots
  ```
  Mesa's *software* GLES draws YUV video black, standalone mpv included. That's why tvdash
  asks Slint for desktop OpenGL (`require_opengl()` in `main.rs`).

## Where things live

| Piece | File |
|---|---|
| Startup, CLI, libmpv load | `crates/app/src/main.rs` |
| Everything with side effects (sign-in, playback, browser, config) | `crates/app/src/controller.rs` |
| Events → UI models | `crates/app/src/bridge/` (`home`, `library`, `accounts`, `status`) |
| TV-only keys and focus | `crates/app/src/tv_nav.rs`; UI in `crates/app/ui/tv/shell.slint` |
| In-window video drawing (UI thread, OpenGL) | `crates/app/src/video.rs` |
| libmpv bindings, player, render context | `crates/player/src/libmpv.rs` |
| mpv in its own window (JSON IPC) | `crates/player/src/mpv.rs` |
| TMDB, logos, Where to watch | `crates/app/src/watch.rs`, `crates/discover/` |
| Config, keyring, state | `crates/core/src/` |

Gotchas worth remembering:
- libmpv only starts video once the render context exists, so the file is loaded from
  `RenderContext::new`. The core runs with `idle=yes` and is told to quit when the file ends.
- The render context must be created and freed on the UI thread, and before the mpv core is
  destroyed. The render context holds a reference to the core so the order is guaranteed.
- Slint's renderer leaves some GL state changed (pixel unpacking, blending). `video.rs`
  resets it before mpv draws and restores it afterwards.
