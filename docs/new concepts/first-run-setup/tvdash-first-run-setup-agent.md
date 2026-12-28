# tvdash — First-run setup (H1 "Scan, then walk") + Edge on Windows: implementation brief for a coding agent

> Pictures, mockups and sample code named here were removed from the repo on 2026-12-27. To get them back: `git restore --source=22fe4c0 -- "docs/new concepts"`. This also restores the old text of this spec.

This adds a **first-run setup** to tvdash (Rust + Slint 1.18). tvdash scans the laptop and the network first, ticks off what it finds on a vertical step rail, and then walks you only through the steps that still need you. The last step is always **Pick your dashboard**. It also makes the streaming browser platform-aware: **Edge on Windows, Brave on Linux**.

Make **eight commits**, in the order below. Code is given where the shape matters. Where this brief says "find", look the code up first: it was written without access to the current source.

**Design canvas:** https://claude.ai/artifact/2epE1yPGEAD5Qv8ugXDWT1

| Board | Used for |
|---|---|
| **H1a — Scan, then walk · Scan fills the step rail** | Welcome / scan page and the rail (§4) |
| **H1b — Guided step: only the ones that need you** | Step page layout, Plex step (§5.3) |
| **B2 — Plex side sheet (pick server)** | Plex step, part 2: server connection and libraries (§5.3) |
| **A3 — Location (ZIP keypad)** | Location step (§5.5) |
| **C3 — Pick your dashboard** | Look step (§6) |

Decision: on Windows, streaming apps open in Edge instead of Brave, never with `--kiosk`.

---

## Decisions (from the 2026-11-30 design session)

- **Flow:** H1. The scan runs first and fills the rail. Continue goes to the first step marked **Needs you**, and each Continue after that skips to the next one. Steps marked **Found** are skipped but can be opened from the rail to check or change them.
- **Last step is always Pick your dashboard**, with C3's three tall preview tiles (Classic, Blades, Orbit) and a screensaver clock face row. It's asked even when everything else was found.
- **Streaming sign-ins are not a setup step.** You sign in the first time you open each app. tvdash never claims an app is "signed in" (it can't know); at most it says "opened".
- **Optional extras** (Sports DB, Tautulli, TMDB) are shown as found or not set, with "Set up later in Settings". Setup has no forms for them.
- **Skippable:** every step except Pick your dashboard has **Do this later**. A skipped step stays amber on the rail and in Settings.
- **Neutral look:** setup uses the shared base theme, not one of the dashboards, because you pick the dashboard inside setup.
- **Hover = focus** everywhere (air mouse), as in every dashboard UI.
- **Existing installs never see setup** after this update (§1.3).
- **Browser:** Linux keeps Brave. Windows uses Edge only, with no fallback chain, because Edge always comes with Windows. Launch with `--start-fullscreen --app=…` on a dedicated profile, **never `--kiosk`** (Edge kiosk mode is InPrivate and would sign you out of every app on each close).

---

## Ground rules

- **Base:** `development` at `2e46603` ("Release v1.4.1") or later. Work on a new branch, `first-run-setup`.
- **Don't run `cargo fmt` on the workspace.** Keep new code in the style around it (`rustfmt.toml`: `max_width = 120`).
- **Don't change anything else:** no refactors, no dependency bumps, no clippy fixes outside the lines you touch.
- **Reuse what exists.** The Plex PIN sign-in, server discovery, Open-Meteo weather, the dashboard picker data (`DashboardUi::ALL`, `dashboard_choices`, `set_dashboard_ui`), the clock faces (`ScreensaverConfig::FACES`, `ClockDisplay`) and the F12 GNOME shortcut script all exist. Call them; don't write second copies.
- **Templates:** for a new shared sub-page with one focus table, follow commit `1a9ff37` ("Settings › Quick switch"). For the dashboard picker tiles, follow `tvdash-classic-ui-picker.md`.
- If a snippet doesn't match the current code, find the equivalent code and make the same change. **Stop and report** if the intent no longer applies.
- **You can't see the screen.** Don't claim visual results. List what needs checking on the TV in your final report.

```bash
git checkout development && git pull
git checkout -b first-run-setup
```

**Find these first** and note the paths in your report. Later commits refer to them by name:

```bash
rg -n "fn .*pin|plex.tv/api/v2/pins" crates/media           # Plex PIN sign-in      → PLEX_PIN
rg -n "api/v2/resources" crates/media                        # server discovery      → PLEX_RESOURCES
rg -n "brave-browser|remote-debugging-port" crates           # browser launch        → BROWSER_LAUNCH
rg -n "custom-keybindings|tvdash-home" .                     # F12 shortcut install  → F12_SCRIPT
rg -n "fn set_dashboard_ui|fn dashboard_choices" crates/app  # dashboard picker      → DASH_PICKER
rg -n "available_monitors" crates/app                        # screen detection      → MONITORS
rg -n "geocod" crates                                        # location search, if any → GEOCODE
```

---

## Commit 1: Config: `[setup]`, platform browser defaults, and the first-run decision

### 1.1 `crates/core/src/config.rs`: `SetupConfig`

```rust
/// First-run setup. `done` is set when setup finishes (or for an existing install, §1.3).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SetupConfig {
    pub done: bool,
    /// Steps you chose "Do this later" on, by id (`plex`, `location`, …). Settings shows them amber.
    pub skipped: Vec<String>,
}
```

- In `pub struct Config`, add `pub setup: SetupConfig,` **before `streaming`**. TOML arrays of tables must stay last.
- In `impl Default for Config`, add `setup: SetupConfig::default(),` in the same place.

### 1.2 `[browser]` platform defaults

Find the existing browser config (`[browser] binary`, `profile_dir`). Keep the keys and make empty mean "platform default":

```rust
impl BrowserConfig {
    /// The browser binary to launch: the configured one, or the platform default.
    pub fn binary_or_default(&self) -> String {
        if !self.binary.trim().is_empty() {
            return self.binary.trim().to_string();
        }
        default_browser_binary()
    }

    /// The tvdash-only browser profile: the configured one, or the platform default.
    pub fn profile_dir_or_default(&self) -> std::path::PathBuf {
        if !self.profile_dir.trim().is_empty() {
            return crate::paths::expand_tilde(self.profile_dir.trim()); // use the existing helper if there is one
        }
        default_profile_dir()
    }
}

#[cfg(windows)]
fn default_browser_binary() -> String { "msedge".into() } // resolved to a full path in the player crate (§7.2)
#[cfg(not(windows))]
fn default_browser_binary() -> String { "brave-browser".into() }

#[cfg(windows)]
fn default_profile_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("tvdash").join("edge")
}
#[cfg(not(windows))]
fn default_profile_dir() -> std::path::PathBuf {
    directories::BaseDirs::new().map(|d| d.data_dir().join("tvdash").join("brave")).unwrap_or_default()
}
```

- **Don't change** a value already saved in `config.toml`. If today's default writes `binary = "brave-browser"` into new configs, change the default to `""` so new configs follow the platform. Existing Linux configs keep `brave-browser`, which is still correct.
- Match the profile path tvdash uses today on Linux (`~/.local/share/tvdash/brave`). If the code currently uses a different path, keep **that** path, so nobody loses their streaming sign-ins.

### 1.3 The first-run decision (pure function)

```rust
/// Whether to show first-run setup at startup.
/// `config_existed`: config.toml was on disk before this run.
/// `has_plex_token`: the keyring holds `plex_token`.
pub fn needs_setup(config_existed: bool, setup: &SetupConfig, has_plex_token: bool) -> SetupDecision {
    match (config_existed, setup.done, has_plex_token) {
        (false, _, _) => SetupDecision::Show,           // fresh install
        (true, true, _) => SetupDecision::Skip,         // finished before
        (true, false, true) => SetupDecision::MarkDone, // installed before setup existed: don't bother them
        (true, false, false) => SetupDecision::Show,    // config but never signed in
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupDecision { Show, Skip, MarkDone }
```

Tests in the existing `mod tests`:

```rust
#[test]
fn setup_decision() {
    let d = SetupConfig::default();
    let done = SetupConfig { done: true, ..Default::default() };
    assert_eq!(needs_setup(false, &d, false), SetupDecision::Show);
    assert_eq!(needs_setup(false, &done, true), SetupDecision::Show); // a config file that didn't exist can't say done
    assert_eq!(needs_setup(true, &done, false), SetupDecision::Skip);
    assert_eq!(needs_setup(true, &d, true), SetupDecision::MarkDone);
    assert_eq!(needs_setup(true, &d, false), SetupDecision::Show);
    let toml = toml::to_string(&Config::default()).unwrap();
    assert!(toml.contains("[setup]"), "{toml}");
}

#[test]
fn browser_defaults_follow_platform() {
    let b = BrowserConfig { binary: String::new(), ..Default::default() };
    if cfg!(windows) { assert_eq!(b.binary_or_default(), "msedge") } else { assert_eq!(b.binary_or_default(), "brave-browser") }
    let b = BrowserConfig { binary: " chromium ".into(), ..Default::default() };
    assert_eq!(b.binary_or_default(), "chromium");
}
```

> **Check:** the config loader must report whether the file existed **before** it creates a default one. If `Config::load()` creates the file silently, add `Config::load_with_status() -> (Config, bool /* existed */)` and use that in `main.rs` only.

### 1.4 Command line

In `main.rs`, next to the existing `--home` / `--layout` handling:

- `tvdash --setup` forces setup to show for that run (for testing and for "Run setup again").

### Check

```bash
cargo test -j 2 -p tvdash-core setup_decision browser_defaults
cargo check -p tvdash
```

### Commit message

```
Setup: [setup] config, first-run decision, platform browser default

Add [setup] done/skipped and needs_setup(): fresh installs get setup,
installs that already have a Plex token are marked done silently.
[browser] binary/profile_dir now mean "platform default" when empty:
Brave on Linux, Edge on Windows. Saved values are left as they are.
```

---

## Commit 2: The scan (`crates/app/src/setup/scan.rs`)

The scan runs every check in parallel, each with its own timeout, and reports each result as soon as it's ready, so the rail ticks off live.

### 2.1 Types

```rust
//! First-run scan: what tvdash can find by itself before asking anything.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StepId { Screens, Players, Plex, Remote, Location, Units, Streaming, Extras, Look }

impl StepId {
    /// Rail order. Look is always last.
    pub const ORDER: [StepId; 9] = [
        StepId::Screens, StepId::Players, StepId::Plex, StepId::Remote, StepId::Location,
        StepId::Units, StepId::Streaming, StepId::Extras, StepId::Look,
    ];
    pub fn id(self) -> &'static str { /* "screens", "players", "plex", … */ }
    pub fn title(self) -> &'static str {
        match self {
            Self::Screens => "Screens", Self::Players => "Players", Self::Plex => "Plex",
            Self::Remote => "Remote", Self::Location => "Location", Self::Units => "Units and clock",
            Self::Streaming => "Streaming apps", Self::Extras => "Extras", Self::Look => "Pick your dashboard",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepStatus {
    Checking,
    /// Set up already; the text says what was found ("TV only, HDMI-A-1").
    Found(String),
    /// tvdash needs an answer ("Republic City found · sign in needed").
    NeedsYou(String),
    /// Not required; shown grey ("Optional · sign in when you open each").
    Optional(String),
    /// You chose "Do this later".
    Skipped,
}
```

### 2.2 What each check does

| Step | Found when | Needs you when | Timeout |
|---|---|---|---|
| **Screens** | Exactly one active output that isn't the laptop panel (MONITORS). Text: `TV only · <connector> · <w> × <h>` | No external output, or more than one | 2 s |
| **Players** | `mpv` and the browser (`binary_or_default`) both resolve on `PATH` (Windows: §7.2) | Either is missing. Text names the missing one | 2 s |
| **Plex** | The keyring has `plex_token` **and** `PLEX_RESOURCES` answers with it | No token or it's rejected. If GDM (§2.3) found a server, the text is `<name> found · sign in needed` | 4 s |
| **Remote** | Linux: the `tvdash-home` GNOME shortcut is installed (read `custom-keybindings`, F12_SCRIPT). Windows: always Found (tvdash registers F12 itself, §8) | The shortcut is missing | 2 s |
| **Location** | `[general] latitude/longitude` are set (not 0, 0) | Not set: guess from the time zone (§2.4); text `Guessed · <City, ST>` | 4 s |
| **Units** | Always Found: from config, or from the locale on a fresh install (`LC_MEASUREMENT` / `LC_TIME`; US → °F, 12-hour). Text `°F · 12-hour` | — | — |
| **Streaming** | Always `Optional("Sign in when you open each")` | — | — |
| **Extras** | `Found` listing the ones that work (Sports DB test query, Tautulli `get_server_info`, TMDB key), else `Optional("Sports, Tautulli, search · in Settings")` | — | 5 s |
| **Look** | Always `NeedsYou("Always asked · last step")` | — | — |

- A check that times out becomes `NeedsYou` for Screens, Players, Plex and Location, and `Optional` for Extras. Log why.
- **Never** change the system during the scan. Installing the F12 shortcut is a button on the Remote step (§5.4), not part of the scan.

### 2.3 Plex GDM discovery (before sign-in)

Lets the rail say `Republic City found` before you've signed in. Send one UDP datagram and collect replies for 2 s:

```rust
/// Plex servers on the LAN via GDM. Name and address only; no token needed.
pub async fn gdm_discover(wait: Duration) -> Vec<(String /* name */, SocketAddr)> {
    // Bind 0.0.0.0:0, set_broadcast(true), send b"M-SEARCH * HTTP/1.1\r\n\r\n" to 239.0.0.250:32414
    // (also try 255.255.255.255:32414). Each reply is header lines; read "Name:" and "Port:".
    // De-duplicate by "Resource-Identifier:".
}
```

> **Verify first (user):** on the laptop, `printf 'M-SEARCH * HTTP/1.1\r\n\r\n' | socat - UDP-DATAGRAM:239.0.0.250:32414,broadcast` should print a reply with `Name: Republic City`. If GDM gets no reply on this network, skip it: the Plex step then says `Sign in needed` without a server name.

### 2.4 Location guess from the time zone

Read the system IANA zone (`iana-time-zone` crate, or whatever `clock.rs` already uses). Take the last path part as a city (`America/Chicago` → `Chicago`), and look it up with the Open-Meteo geocoding API (no key):

```text
https://geocoding-api.open-meteo.com/v1/search?name=Chicago&count=1&language=en&format=json
```

Use `results[0]`: `name`, `admin1` (state), `country_code`, `latitude`, `longitude`. Show `City, ST` (the state abbreviation if you have a table, otherwise `admin1`). It's only a guess, so the Location step always confirms it.

### 2.5 Driving the scan

```rust
pub fn spawn_scan(cfg: Config, tx: tokio::sync::mpsc::UnboundedSender<(StepId, StepStatus)>) {
    // One tokio task per check; each sends (id, status) when done.
    // Send (id, Checking) for every step first, so the rail shows spinners straight away.
}

/// Which step Continue opens next: the first NeedsYou after `from` in ORDER, else Look.
pub fn next_step(statuses: &HashMap<StepId, StepStatus>, from: Option<StepId>) -> StepId { … }
```

Tests (pure functions only):

- `next_step` with everything Found returns `Look`.
- `next_step` skips Found, Optional and Skipped, and returns NeedsYou steps in `ORDER`.
- `next_step(from = Some(Look))` returns `Look` (setup never runs off the end).
- The time-zone-to-city split: `America/Chicago` → `Chicago`, `America/Indiana/Indianapolis` → `Indianapolis`, `America/New_York` → `New York` (underscore to space), `UTC` → none.
- A GDM reply parser test with a captured reply string (put the user's `socat` output in a fixture).

### Check

```bash
cargo test -j 2 -p tvdash --bin tvdash setup::scan
cargo check -p tvdash
```

### Commit message

```
Setup: scan

Check screens, players, Plex (keyring token, GDM discovery), the F12
shortcut, location (time-zone guess via Open-Meteo geocoding), units,
and the optional extras in parallel, each with a timeout. Results
stream in as they finish. next_step() picks the next step that needs
you; Pick your dashboard is always last.
```

---

## Commit 3: Setup state, startup wiring and the shell

### 3.1 `crates/app/ui/state.slint`: `Setup` global

```slint
export struct SetupStep {
    id: string,          // "screens", "plex", …
    title: string,       // "Screens"
    sub: string,         // the status text
    state: string,       // "checking" | "found" | "need" | "optional" | "skipped" | "current"
}

// First-run setup. Filled by setup/mod.rs.
export global Setup {
    in property <bool> active: false;
    in property <[SetupStep]> steps;
    in property <string> page: "scan";     // "scan" | a step id
    in property <int> done-count;          // for the ring: Found + Optional + Skipped
    in property <int> need-count;          // "2 need you so far"
    in property <bool> scanning: true;
    in property <string> scan-line: "Checking your remote…";   // the live line on the scan page

    // Plex step
    in property <string> plex-code;        // "K7QX"
    in property <image> plex-qr;
    in property <string> plex-expires;     // "14:32"
    in property <string> plex-server;      // "Republic City"
    in property <bool> plex-linked;

    // Location step
    in property <string> loc-label;        // "[City, ST]"
    in property <string> loc-weather;      // "38° · Cloudy · H 44° L 31°"
    in property <string> zip-typed;        // up to 5 digits
    in property <bool> nws-ok;

    callback continue-next();
    callback do-later();
    callback open-step(string);
    callback back();
    callback plex-new-code();
    callback remote-add-shortcut();
    callback zip-key(string);              // "0".."9", "del", "ok"
    callback location-confirm();
    callback set-units(string, string);    // ("temp", "f") …
    callback finish();                     // from the Look page
}
```

Add `Setup` to the `export { … } from "state.slint";` list in `ui/app.slint`.

### 3.2 `crates/app/src/setup/mod.rs` (new; `scan.rs` moves under it)

- Holds `HashMap<StepId, StepStatus>`, the current page, and the Plex PIN state.
- Receives scan results and turns them into `Vec<SetupStep>` for `Setup.steps`. The step being shown gets `state: "current"`.
- `continue-next` → `next_step(…, Some(current))`; on the scan page, `next_step(…, None)`.
- `do-later` → mark the step `Skipped`, add its id to `config.setup.skipped`, go to the next step.
- `open-step(id)` → show that step even if it's Found (review or change).
- `back` → previous page in the order you visited them; on the scan page, Back skips the scan (all steps become NeedsYou except Streaming, Extras and Units).

### 3.3 Startup

In `main.rs`, after the config loads and before the dashboard shell shows:

```rust
let decision = if args.setup { SetupDecision::Show } else { needs_setup(existed, &config.setup, has_plex_token) };
match decision {
    SetupDecision::Show => setup::start(&laptop, &config),  // Setup.active = true; spawns the scan
    SetupDecision::MarkDone => update_config(|c| c.setup.done = true),
    SetupDecision::Skip => {}
}
```

- While `Setup.active`, **no startup animation**, no idle screensaver, no sports or weather toasts. Find where the idle timer and alert queue start, and gate them on `!Setup.active`.
- Pollers that need Plex or a location (Continue Watching, weather) start as they do today. They simply have nothing to show until those steps are done.

### 3.4 `crates/app/ui/setup/shell.slint` (new)

Mount it in `laptop.slint` (or wherever the four dashboard shells are switched): `if Setup.active: SetupShell { }`, **instead of** the dashboard shell, not on top of it.

**Look:** the shared base theme (`ui/shared/theme.slint`) at TV sizes: background `#0B0D10`, rail `#101317` with a 2 px `#1E232A` right border, cards `#14171C` / `#22272F`, text `#E8EAED` / `#A0A6AF` / `#8A9099`, accent `#5B9DFF`, found `#4CC38A`, needs-you `#E5A84B`. Inter. Design coordinates are 2560 × 1440 on the canvas; build at 1920 × 1080 × `TvUi.u` like the rest of the app (multiply canvas px by 0.75).

| Part | Spec (1080p design px) |
|---|---|
| Rail | Left, 540 wide. "tvdash setup" 33 px bold at the top; one row per step: 39 px status dot + title 26 px + status 18 px. Row 12 px padding, 12 px radius; the current row gets `#1B2230` |
| Dot | Found ✓ green on 16 % green, Needs you ! amber on 14 % amber, Checking = spinner (rotating arc), Optional = grey ring, Current = accent fill with ▶ |
| Status text colour | Found green, Needs you amber, Optional and Skipped grey, Current `#C4C8CE` |
| Main area | Right of the rail, 120 px padding at the sides, 96 px at the top |
| Footer | Bottom of the main area: Back (left), **Do this later** + **Continue** (right), 78 px tall pills |

### Check

```bash
cargo check -p tvdash
cargo run -- --setup    # the shell appears; the rail fills as checks finish
```

### Commit message

```
Setup: state, startup and shell

Show first-run setup instead of the dashboard when needs_setup() says
so (or with --setup). The Setup global carries the rail and the page;
setup/mod.rs turns scan results into rail rows. Idle screensaver,
startup animation and alert toasts wait until setup finishes.
```

---

## Commit 4: Scan page and focus

### 4.1 `ui/setup/scan.slint` (board H1a)

- Progress ring (126 px; `done-count / 9`), "Welcome to tvdash" 78 px / 600, then one line: "tvdash is checking this laptop and your network first, so you only answer what it can't work out." (32 px / 300, `#A0A6AF`).
- Live line card: spinner + `Setup.scan-line` (for example "Checking your remote…").
- Three chips: `N set up automatically` (green), `N need you so far` (amber), `N optional · later` (grey).
- Footer: hint "Takes about 10 seconds · Back skips the scan and asks everything", and **Continue**, disabled while `Setup.scanning`.
- When the scan finishes, Continue gets focus automatically.

### 4.2 Focus (`crates/app/src/setup/nav.rs`, new)

Setup has its own small focus table, like the pickers in `tv_nav.rs`. One `Vec<Rect>` per page, in 1080p design px:

- **Rail rows** are always focusable (← from the main area goes to the rail; → from the rail goes back). OK on a row calls `open-step(id)`, except while scanning.
- Each page lists its own controls (§5). Footer buttons come last.
- **Hover = focus:** every rect gets a `TouchArea` with `moved => hovered(i)` and `clicked => activated(i)`, exactly as other pages do it.
- **Back** = `Setup.back()`. **F12 does nothing** during setup (there's no streaming app to close).

### Commit message

```
Setup: scan page and focus

Welcome page with the live scan (ring, current check, found / needs
you / optional counts). Setup has its own focus table; the rail is
always reachable with ←, and hover works like remote focus.
```

---

## Commit 5: Step pages

Every step page has the same frame: eyebrow (22 px, 0.12 em tracking, accent), title (72–78 px / 600), one line of explanation (30 px / 300 `#A0A6AF`), the content, then the footer. The eyebrow reads `N OF M THINGS THAT NEED YOU` when the step needs you, or `FOUND BY TVDASH · REVIEW` when it was opened from the rail.

### 5.1 Screens

Card with a TV outline (accent border), `[TV name] on HDMI-A-1`, `2560 × 1440 · 60 Hz`, `Layout: TV only`. Buttons: **Yes, that's it** · **Use two screens** · **Wrong screen** (lists the other outputs). Saves `[display] tv_output`, `layout`.

### 5.2 Players

Lists `mpv` and the browser with ✓ or "Not installed". For a missing one, show the install command as text (Fedora: `sudo dnf install mpv`; Brave: link text `brave.com/linux`; Edge is never missing on Windows) and **Check again**. tvdash doesn't install packages.

### 5.3 Plex (boards H1b, then B2)

**Part 1, link:** "Link your Plex account". The explanation names the server if GDM found one ("tvdash found **Republic City** on your network. Go to **plex.tv/link** on your phone and enter this code."). Four 126 × 156 code boxes (99 px digits), spinner + "Waiting for the code…" + `expires in mm:ss`, **Get a new code**. QR card on the right (270 px).

- Use PLEX_PIN as it is. Poll every 2 s, as today.
- QR: `qrcode` crate → RGBA → `slint::Image`, rendered dark on `#E8EAED`. Encode `https://plex.tv/link`. If plex.tv supports a prefilled code (`https://plex.tv/link/?pin=<code>` or similar), use that. **Check by hand before relying on it**; otherwise leave the plain URL.
- Code expired → new code automatically, once. After that, show **Get a new code**.

**Part 2, server (after the token arrives):** the B2 sheet's content, as the second half of this page: "Signed in as `<username>`" (green), then the server's connections from PLEX_RESOURCES as radio rows (Local / Remote / Relay, local preselected, with the measured latency), then **Libraries to show** (checkboxes, Movies and TV Shows on by default). Continue saves the server and library choices exactly where Settings › Accounts saves them today.

### 5.4 Remote

"Press Back on your remote". Pulsing dot + "Listening for the key…". When a key arrives, it shows `Got it · <key name>`.

- **Linux:** if the shortcut isn't installed, show **Add the F12 shortcut** (runs F12_SCRIPT's `gsettings` lines from Rust: same keys, same values; don't shell out to a script file). Then ask for the key press. If the key the remote sends isn't F12 (read it from the Slint key event), say so and show the `wev` / `evtest` hint from `tvdash-tv-only-build.md` §6.3.
- **Windows:** nothing to install (§8). Just the key test.
- **My remote has no Back key** → Found with text `F12 on a keyboard`.

### 5.5 Location (board A3)

- With a guess: a weather card (`[38°]`, `[City, ST]`, conditions, `NWS alerts available here` when NWS answers for the point). Buttons: **Yes, that's home** · **Enter ZIP code**.
- **Enter ZIP code:** five digit boxes and a 3 × 4 round keypad (1–9, ⌫, 0, OK). Number keys on a keyboard or remote type too. Look up the ZIP with the same geocoding API (`name=<zip>&country_code=US`). **Check by hand that Open-Meteo resolves US ZIP codes**; if it doesn't, report it, and use the city name search on the same keypad page instead (a text field typed with a keyboard).
- Saves `[general] latitude`, `longitude`, `timezone`, and the label.

### 5.6 Units and clock

Two segmented toggles: Temperature °F / °C, Clock 12-hour / 24-hour. Saved straight away.

### 5.7 Streaming apps (opened from the rail only)

Information only, no buttons except Continue: the ten app logos (existing `AppLogo` assets), and "Sign in the first time you open each app. tvdash keeps you signed in, in its own `Brave` / `Edge` profile." (the browser name from the platform). Never shows "signed in" per app.

### 5.8 Extras (opened from the rail only)

Three rows (Sports database, Tautulli, Where to watch), each with its scan status and the text "Set up in Settings › Accounts". No forms.

### Check

```bash
cargo check -p tvdash
cargo test -j 2 -p tvdash --bin tvdash setup
```

### Commit message

```
Setup: step pages

Screens, Players, Plex (code + QR, then server and libraries), Remote
(adds the F12 shortcut on Linux, then a key test), Location (time-zone
guess or ZIP keypad), Units and clock, plus info-only Streaming apps
and Extras pages. Each step saves where Settings saves it today.
```

---

## Commit 6: Pick your dashboard and finishing (board C3)

### 6.1 `ui/setup/look.slint`

- Eyebrow `TVDASH SETUP · LAST STEP`, title "Pick your dashboard", right-aligned hint "Change it any time in Settings › Display".
- **Three tall tiles**, one per UI in `DashboardUi::ALL` that is active (Classic, Blades, Orbit; PS5 stays out while it's deactivated). Use `dashboard_choices()` and its bundled previews (DASH_PICKER), at 450 × 450 each with name (36 px / 600) and description (22 px). Focus: 2 px accent border, `#1B2230` fill, 6 px soft accent ring.
- **Default focus:** the UI in `config.display.dashboard_ui` (Classic on a fresh install).
- **Screensaver clock face** row: one pill per `ScreensaverConfig::FACES` entry, current one in accent.
- Footer: hint "Opens with the <UI> startup animation", and **Open tvdash**.

### 6.2 Finish

`Setup.finish()`:

1. Save the chosen UI through `set_dashboard_ui` (without its "land on Settings › Display" step: add a `land_on_settings: bool` parameter, or a second small function, whichever touches less code).
2. Save the clock face (`Command::SetClockFace`).
3. Set `[setup] done = true` and save.
4. `Setup.active = false`, which shows the dashboard shell.
5. Play the chosen UI's **startup animation**, once, as on a cold start.
6. Start the idle timer and the alert queue that §3.3 held back.

### 6.3 Settings: "Run setup again" and skipped steps

- Settings › Display (every active UI) gets one row: **Run setup again**. It sets `Setup.active = true` and starts the scan, the same as `--setup`. Follow how `1a9ff37` added a row in each UI.
- Steps in `config.setup.skipped` show an amber "Not set up" value on their matching Settings row (Plex in Accounts, Location in Display). Remove the id from `skipped` when that setting is saved later.

### Commit message

```
Setup: Pick your dashboard, finish, Run setup again

Last step: three dashboard tiles with previews and a clock face row.
Finishing saves the choice, marks setup done, opens the dashboard with
its startup animation, and starts the idle timer and alerts.
Settings › Display gets "Run setup again"; skipped steps show amber.
```

---

## Commit 7: Browser launch per platform

### 7.1 One launch-args builder (pure, testable on Linux)

In BROWSER_LAUNCH, replace the hard-coded Brave command with:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserKind { Brave, Edge, OtherChromium }

impl BrowserKind {
    pub fn from_binary(bin: &str) -> Self {
        let b = bin.to_ascii_lowercase();
        if b.contains("msedge") || b.contains("microsoft-edge") { Self::Edge }
        else if b.contains("brave") { Self::Brave }
        else { Self::OtherChromium }
    }
    pub fn display_name(self) -> &'static str {
        match self { Self::Brave => "Brave", Self::Edge => "Edge", Self::OtherChromium => "the browser" }
    }
}

/// Arguments for a full-screen streaming app in tvdash's own profile.
pub fn streaming_args(kind: BrowserKind, profile: &Path, url: &str, debug_port: u16, extension: Option<&Path>) -> Vec<String> {
    let mut a = vec![
        format!("--user-data-dir={}", profile.display()),
        format!("--remote-debugging-port={debug_port}"),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
    ];
    if let Some(ext) = extension {
        a.push(format!("--load-extension={}", ext.display()));
    }
    match kind {
        // Edge kiosk mode is always InPrivate: it would sign you out of every app on close.
        BrowserKind::Edge => {
            a.push("--start-fullscreen".into());
            a.push(format!("--app={url}"));
        }
        // Keep today's Linux behaviour exactly (copy the flags BROWSER_LAUNCH uses now).
        BrowserKind::Brave | BrowserKind::OtherChromium => {
            a.push("--kiosk".into());
            a.push(url.into());
        }
    }
    a
}
```

Tests:

```rust
#[test]
fn edge_never_kiosk() {
    let a = streaming_args(BrowserKind::Edge, Path::new("C:/p"), "https://www.netflix.com", 9222, None);
    assert!(!a.iter().any(|x| x == "--kiosk"), "{a:?}");
    assert!(a.contains(&"--start-fullscreen".to_string()));
    assert!(a.contains(&"--app=https://www.netflix.com".to_string()));
    assert!(a.iter().any(|x| x.starts_with("--user-data-dir=")));
}

#[test]
fn brave_args_unchanged() {
    // Compare against the exact argument list tvdash builds today (copy it from the old code).
}

#[test]
fn kind_from_binary() {
    assert_eq!(BrowserKind::from_binary(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"), BrowserKind::Edge);
    assert_eq!(BrowserKind::from_binary("brave-browser"), BrowserKind::Brave);
    assert_eq!(BrowserKind::from_binary("chromium"), BrowserKind::OtherChromium);
}
```

- If today's Brave launch doesn't use `--kiosk`, keep whatever it uses. **Linux behaviour must not change.**
- Use `binary_or_default()` and `profile_dir_or_default()` from §1.2 everywhere the binary or profile was hard-coded.
- Every user-facing "Brave" string that's about the streaming browser (toasts, Settings › Accounts, Diagnostics, the Streaming apps setup page) uses `BrowserKind::display_name()`. Leave code comments alone.

### 7.2 Finding `msedge.exe` (`#[cfg(windows)]` only)

```rust
#[cfg(windows)]
pub fn resolve_edge() -> Option<PathBuf> {
    // 1. HKLM / HKCU \SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\msedge.exe → (default) value
    // 2. %ProgramFiles(x86)%\Microsoft\Edge\Application\msedge.exe
    // 3. %ProgramFiles%\Microsoft\Edge\Application\msedge.exe
}
```

Use the `winreg` crate, added as a `[target.'cfg(windows)'.dependencies]` entry **only** in the crate that launches the browser.

### Check

```bash
cargo test -j 2 -p <player crate> streaming_args edge_never_kiosk kind_from_binary
cargo check -p tvdash
```

### Commit message

```
Browser: Edge on Windows, Brave on Linux

One streaming_args() builder for both. Edge launches full screen in
app mode on tvdash's own profile, never --kiosk (Edge kiosk is
InPrivate and would sign you out on every close). Linux arguments are
unchanged. User-facing text names the browser in use.
```

---

## Commit 8: Back to tvdash on Windows (`#[cfg(windows)]` only)

- **F12 / remote key:** on Windows, register F12 with `RegisterHotKey` on a small dedicated thread with its own message loop (`GetMessageW`). On `WM_HOTKEY`, send the same `home` command the Unix socket sends on Linux (find where `home_cmd.rs` handles `b"home\n"` and call that function). Use the `windows` crate (`Win32_UI_Input_KeyboardAndMouse`, `Win32_UI_WindowsAndMessaging`), Windows-only dependency.
- **Single instance / `--home` client:** the Linux `tvdash --home` client talks to `$XDG_RUNTIME_DIR/tvdash.sock`. On Windows, the hotkey makes that client unnecessary. **Leave the socket code Linux-only** (`#[cfg(unix)]`) and don't port it.
- **Pill extension:** no code change. `--load-extension` may be ignored by current Edge, as it is by branded Chrome 137+. The Streaming apps setup page (§5.7) gets one Windows-only line: "Back pill: install once from `edge://extensions` → Developer mode → Load unpacked → `<install dir>\back-pill`."

### Windows build check

The rest of tvdash may not build for Windows yet (mpv IPC on a Unix socket, the GNOME shortcut, Secret Service). **Don't port those in this change.** Instead:

```bash
rustup target add x86_64-pc-windows-gnu   # if allowed on this machine; skip and say so if not
cargo check -p <player crate> --target x86_64-pc-windows-gnu
```

In your report, list each thing that stops `cargo check -p tvdash --target x86_64-pc-windows-gnu`, with the file and a one-line reason. That list is the input for a separate Windows port spec.

### Commit message

```
Windows: F12 back key via RegisterHotKey

On Windows, tvdash registers F12 itself and routes WM_HOTKEY to the
same home command the Linux socket uses. The Unix-socket client stays
Linux-only. No change on Linux.
```

---

## Final verification

```bash
cargo build --release
cargo clippy --workspace --all-targets   # no new warnings in files you touched, no errors
cargo test --workspace                   # all pass
```

Compare clippy against `development` (`git stash; cargo clippy …; git stash pop`). Only new warnings count.

Version bump as usual (`Cargo.toml`, `CHANGELOG.md`, `docs/fedora-install.txt`, `docs/status.md`, `releases/README.md`). The user runs the release build.

**Manual checks on the TV.** Report each one as "needs checking"; don't mark it done.

1. **Fresh install:** move `~/.config/tvdash/config.toml` aside and start tvdash. Setup appears instead of the dashboard, and the rail fills within about 10 s.
2. **Existing install:** with your normal config (Plex token in the keyring), start the new build. No setup; `[setup] done = true` is now in `config.toml`.
3. `tvdash --setup` and Settings › Display › **Run setup again** both open setup with the scan.
4. Continue skips every green step and stops only at amber ones; Pick your dashboard is always last.
5. Any green step opens from the rail for review; changes there save.
6. Plex: the code links on plex.tv/link, the server page shows Local preselected, and libraries save. Let a code expire: a new one appears once.
7. Remote (Linux): **Add the F12 shortcut** adds it (check GNOME Settings › Keyboard › Custom Shortcuts); the remote's Back key is detected.
8. Location: the time-zone guess is right; a ZIP code resolves; weather shows after finishing.
9. Do this later on Plex: the rail and Settings › Accounts show it amber; linking later clears it.
10. Pick your dashboard: each of Classic, Blades and Orbit opens with its own startup animation; the clock face choice shows on the screensaver.
11. No screensaver, sports toast or weather toast appears during setup; they work after.
12. Hover with the air mouse gives the focus effect on every setup control; everything also works by remote alone; 1080p, 1440p and 4K.
13. Linux streaming apps behave exactly as before (same Brave profile, still signed in).
14. **Windows (if a Windows machine is available):** Netflix opens full screen in Edge, stays signed in after close and reopen, and F12 returns to tvdash. Otherwise mark as "not tested: no Windows build yet".

Then push and open a PR to `development`:

```bash
git push -u origin first-run-setup
gh pr create --base development --title "First-run setup (scan, then walk) + Edge on Windows" \
  --body "Implements tvdash-first-run-setup-agent.md: first-run setup that scans first and asks only what it can't find, ending with Pick your dashboard; streaming browser is Edge on Windows, Brave on Linux."
```

---

## Change log

| Date | Change |
|---|---|
| 2026-11-30 | Brief created: H1 first-run setup, streaming sign-ins on first open, Edge on Windows (no `--kiosk`), F12 via `RegisterHotKey` |
