# tvdash — Game controller support — Build spec (2026-12-10)

This spec lets you drive the **TV layout** with a game controller: Xbox, DualSense or any pad the kernel knows, over USB or Bluetooth. It works in every dashboard UI compiled in. On `development` (v1.15.0) those are **Metro, PS5, Orbit, Float and Paper** by default, plus Blades behind `ui-blades`. Blueprint is specced but not built yet; it gets controller support for free once it has a `tv_nav` focus table.

**The idea:** a controller makes the **same nav keys** the remote and keyboard already send. Every UI's focus tables in `tv_nav.rs` stay as they are. All the new code goes in one module, `gamepad.rs`, which reads the pad and calls the existing key entry point.

---

## 0. Ground rules

1. **No new nav logic.** The controller only turns buttons into the existing keys (arrows, OK, Back, plus a few shortcuts). If a page works with the remote, it works with the pad.
2. **Mapping is a pure function** with unit tests. So is stick repeat, which takes the time as an argument so tests need no clock.
3. **The UI is only touched on the Slint event loop** (`slint::invoke_from_event_loop` + a `Weak` handle).
4. **Off switch:** `[input] gamepad = false` turns it off completely, and the thread doesn't start.
5. **The Deck layout is out of scope.** The Deck spec says "no gamepad in v1", and Steam Input takes over the buttons when tvdash is launched through Steam. That needs its own follow-up.
6. Per `GEMINI.md`: don't run cargo yourself; give the user the per-crate test commands.

---

## 1. Decisions

| Topic | Decision |
|---|---|
| Crate | `gilrs` (current 0.11.x; confirm on crates.io). It reads evdev directly, whatever window has focus |
| Pads | Anything with a kernel driver: `xpad` / `hid-microsoft` (Xbox), `hid-playstation` (DualSense / DS4), generic HID |
| Multiple pads | All connected pads work at once, and any of them can drive tvdash |
| Scope | TV layout only (`layout = "tv"`). Ignored in the two-screen and Deck layouts |
| When an app is in front (Brave) | Only **Guide** reaches tvdash (back to tvdash). Other buttons are left to the site (§5) |
| During Plex playback (mpv) | All buttons go to tvdash, as the remote does. mpv doesn't read gamepads itself (`input-gamepad` is off by default) |
| Feedback | Toasts: "Controller connected · {name}" / "Controller disconnected" |
| Settings UI | **None in v1.** Config only. An optional Settings row is in commit 4 |
| Guide during Plex playback | **Stops playback and goes Home**, exactly like F12 / `tvdash --home` (decided 2026-12-11) |
| Steam running alongside | **Ignore Steam's virtual pad** (vendor id `28de`) so presses don't count twice; Steam sometimes runs on the TV box (decided 2026-12-11) |
| Test pads | Xbox (USB / Bluetooth) and DualSense / DS4 |
| Release | **v1.16.0** on `feature/gamepad`, branched off `development` after v1.15.1 ships |

---

## 2. Button map (defaults)

gilrs names in brackets. "Key" means the key the remote / keyboard path already uses.

| Controller | gilrs | tvdash |
|---|---|---|
| D-pad ↑ ↓ ← → | `DPadUp/Down/Left/Right` | Arrow keys |
| Left stick | `LeftStickX/Y` | Arrow keys (deadzone + repeat, §3) |
| A / Cross | `South` | OK (Enter) |
| B / Circle | `East` | Back (Escape) |
| X / Square | `West` | `tv_nav::secondary(X)` (§7a); nothing if the page has no X action |
| Y / Triangle | `North` | `tv_nav::secondary(Y)` first (§7a); otherwise, during full-screen video: toggle the ticker (same as `[ticker] key`, default F8) |
| Start / Options | `Start` | `tv_nav::secondary(Menu)` first (§7a); otherwise, while video plays: open the player HUD (same as OK with the HUD closed) |
| View / Create | `Select` | — |
| Guide / Xbox / PS | `Mode` | **Back to tvdash** (same path as F12 / `tvdash --home`) |
| LB / L1 | `LeftTrigger` | Previous tab |
| RB / R1 | `RightTrigger` | Next tab |
| LT / L2 | `LeftTrigger2` | While video plays: back 10 s (`Dash.transport("back")`). Elsewhere: nothing |
| RT / R2 | `RightTrigger2` | While video plays: forward 30 s (`Dash.transport("forward")`). Elsewhere: nothing |

- **Tabs:** there's no tab shortcut key today; tabs change with ←/→ only while the nav bar is focused. Add `PageUp` / `PageDown` to `tv_nav::key` (outside the video branch) that call the existing `s.shell.switch_tab(s.shell.prev_tab())` / `next_tab()` then `sync(laptop)`. The pad sends those keys, and keyboards get them too.
- **Seek:** the HUD's ⏪ / ⏩ tiles call `Dash.transport("back")` (−10 s) and `"forward"` (+30 s). The triggers call the same thing, so they match the HUD. Don't add new seek commands.
- **Quick switch is not on the pad in v1.** Its overlay lives in the Brave back-pill extension (F9 inside the page; it switches through `POST /quick`), and tvdash can't open it from outside. Revisit if the extension ever polls tvdash for an "open overlay" flag.
- **Trigger threshold:** LT/RT count as pressed above 0.5 (`ButtonChanged` value), so analog triggers act once per pull.

---

## 3. Stick and D-pad repeat

Holding a direction should scroll like a held key.

| Setting | Default |
|---|---|
| Stick deadzone | 0.5 (on the larger axis; the smaller axis is ignored, so diagonals pick one direction) |
| First repeat | 400 ms after the press |
| Repeat rate | every 120 ms |
| Applies to | Left stick and D-pad (some pads' D-pads send no OS key repeat) |

Pure state machine in `gamepad.rs`:

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir { Up, Down, Left, Right }

/// Turns "which direction is held right now" into key presses, with repeat.
pub struct Repeater { held: Option<Dir>, next_at: Option<Instant>, first: Duration, rate: Duration }

impl Repeater {
    /// Call on every input change and on every tick. Returns a direction to send, if one is due.
    pub fn update(&mut self, held: Option<Dir>, now: Instant) -> Option<Dir> { … }
}

/// Stick position → held direction (deadzone, larger axis wins). gilrs Y is +up.
pub fn stick_dir(x: f32, y: f32, deadzone: f32) -> Option<Dir> { … }
```

Rules: a new direction sends at once and starts the 400 ms wait; the same direction sends again when `now >= next_at`, then every 120 ms; `None` clears it. The stick and D-pad are combined: the D-pad wins if both are held.

---

## 4. Config

`crates/core/src/config.rs`:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct InputConfig {
    /// Read game controllers (TV layout only).
    pub gamepad: bool,
    /// Stick deadzone, 0.1–0.9.
    pub gamepad_deadzone: f32,
    /// Milliseconds before a held direction repeats, then between repeats.
    pub gamepad_repeat_delay_ms: u64,
    pub gamepad_repeat_rate_ms: u64,
}

impl Default for InputConfig {
    fn default() -> Self {
        Self { gamepad: true, gamepad_deadzone: 0.5, gamepad_repeat_delay_ms: 400, gamepad_repeat_rate_ms: 120 }
    }
}
```

Add `pub input: InputConfig` (with `#[serde(default)]`) to the top-level `Config`. Clamp the deadzone and the delays when loading.

```toml
[input]
gamepad = true
gamepad_deadzone = 0.5
gamepad_repeat_delay_ms = 400
gamepad_repeat_rate_ms = 120
```

A remappable button table can come later. v1 ships the map in §2.

---

## 5. Apps in front (Brave)

gilrs reads the pad even while Brave has focus. That's how **Guide** brings you back from a streaming site without the F12 shortcut. But some sites (e.g. YouTube TV's TV interface) read the controller themselves through the browser's Gamepad API, so one press could act twice.

**Rule:** while a streaming app is open on the TV, `gamepad.rs` forwards **only Guide** (back to tvdash) and drops every other button. Use whatever state `tv_nav` / the shell already uses to know an app is open (the same thing that shows the Back pill and makes F12 close it).

**Code note (corrected 2026-12-11):** use `UiState.browser` (set from `AppEvent::Browser(Option<site>)`), read through `bridge::browser_open()`. Not `streaming_opened`: that's the saved "recently opened" history.

Later, if a site doesn't support controllers and you want tvdash to drive it, that's a per-app setting. Not v1.

---

## 5a. Per-UI check (development, v1.15.0)

All UIs share one key path: `tv_nav::key` → the overlay checks → the video branch → `go_back` / nav bar → `tile_rects()`, which picks `metro_` / `ps5_` / `orbit_` / `float_` / `paper_` / `blades_tile_rects`. Each has its own Movie page rects, and the Weather card and Quick switch picker share rects. So a pad needs nothing per UI.

| UI | Notes |
|---|---|
| Metro | Default UI; `"classic"` in config loads it |
| PS5 | **Known gap (revisit later, low priority):** PS5 Home's focus table only reaches Resume, From start and the Information card; the app row and Up Next aren't reachable by keys or pad (mouse only). Same with the keyboard; tracked in `docs/status.md` › Next |
| Orbit | Nothing special |
| Float | The nav bar is at the **bottom**, so `tv_nav` doesn't move Down from the bar (Up leaves it). Stick/D-pad handle this the same as arrow keys |
| Paper | Nothing special |
| Blades | Only with `--features ui-blades`; same path |
| Blueprint | Not built yet; works once it has `blueprint_tile_rects` |

`key()` also sets `last_key = Instant::now()` (idle timer) and skips the startup intro, so a pad press does both with no extra code.

---

## 6. Files

```text
crates/core/src/config.rs     # InputConfig (§4)
crates/app/
├─ Cargo.toml                 # gilrs
├─ src/gamepad.rs             # mapping, Repeater, stick_dir, the reader thread (§7)
├─ src/main.rs                # start gamepad::spawn() for the TV layout when enabled
└─ src/tv_nav.rs              # PageUp / PageDown tab keys (§2)
```

---

## 7. The reader thread

```rust
pub enum PadAction { Key(Dir), Ok, Back, Ticker, Hud, Home, PrevTab, NextTab, SeekBack, SeekFwd }

pub fn spawn(laptop: slint::Weak<crate::LaptopWindow>, cfg: InputConfig) {
    std::thread::Builder::new().name("gamepad".into()).spawn(move || {
        let Ok(mut gilrs) = gilrs::Gilrs::new() else {
            tracing::warn!("gamepad: gilrs init failed; controller support off");
            return;
        };
        let mut rep = Repeater::new(cfg.repeat_delay(), cfg.repeat_rate());
        loop {
            // Wake at least every 30 ms so held directions can repeat.
            while let Some(ev) = gilrs.next_event_blocking(Some(Duration::from_millis(30))) {
                // map ev → Option<PadAction>; Connected/Disconnected → toast
                // dispatch(&laptop, action)
            }
            // held = D-pad state, else stick_dir(…) across all pads
            // if let Some(d) = rep.update(held, Instant::now()) { dispatch(&laptop, PadAction::Key(d)) }
        }
    }).ok();
}

fn dispatch(laptop: &slint::Weak<crate::LaptopWindow>, a: PadAction) {
    let weak = laptop.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(l) = weak.upgrade() {
            // if an app is in front and a != Home → return (§5)
            // Home → same function F12 / `tvdash --home` calls (`go_home_from_key` in main.rs:
            //        private today and needs the command sender; move it somewhere shared, e.g. home_cmd.rs)
            // SeekBack / SeekFwd → l.global::<Dash>().invoke_transport("back" / "forward")
            // Ticker → the ticker key string (TickerState.key, default F8)
            // everything else → crate::tv_nav::key(&l, <the key string for a>)
        }
    });
}
```

The entry point is `pub fn key(laptop: &LaptopWindow, text: &str) -> bool` in `tv_nav.rs` (~line 4029). Send it the **same key strings** the `keys := FocusScope` passes (Slint's `Key.UpArrow`, `Key.Return`, `Key.Escape`, …). It already skips the startup intro on any key, so a pad press skips it too. Going through that path means the pad also:

- dismisses the screensaver (any key),
- resets the idle timer (`key()` sets `last_key`),
- respects every overlay that takes all keys (weather takeover, Quick switch, sleep picker).

### 7a. For UIs that use the controller directly (Blueprint)

Blueprint (`docs/blueprint/blueprint-build-spec.md` §4.7) shows button prompts, so it needs two small additions. Other UIs ignore both.

- **`TvUi.pad-kind`** (`"none"` · `"xbox"` · `"ps"`) and **`TvUi.pad-name`**: set in `dispatch`-style `invoke_from_event_loop` calls on `Connected` / `Disconnected`. Sony vendor id `054c` → `"ps"`, anything else → `"xbox"`, no pads left → `"none"`.
- **`tv_nav::secondary(laptop, Secondary::X | Y | Menu) -> bool`**: X, Y and Start call this first. If it returns `false` (the page has no such action, or the UI isn't Blueprint) the default mapping in §2 applies. Keyboard aliases `i` / `r` / `m` call the same function, so the remote and keyboard can reach those actions too.

**Steam guard:** skip every gamepad whose vendor id is `28de` (Valve; Steam Input's virtual pad and the Steam Controller), in events, held-direction polling and the connect toasts.

**Build note:** gilrs uses udev on Linux. If the build fails on `libudev`, run `sudo dnf install systemd-devel`.

**Permissions:** on Fedora, logind gives the logged-in user access to joystick devices (`uaccess`), so no udev rule should be needed. Check with `evtest` first.

---

## 8. Commits

### Commit 1 — Gamepad mapping and repeat (pure)

- `InputConfig` (§4) with defaults and clamping.
- `gamepad.rs`: `Dir`, `PadAction`, `map_button(button, video_playing) -> Option<PadAction>`, `stick_dir`, `Repeater`. No gilrs calls yet except the button/axis types.

Tests:
- [ ] `map_button`: South → Ok, East → Back, Mode → Home, LB/RB → tabs; LT/RT → seek and North → ticker only when `video_playing`, else `None`; Start → Hud only when `video_playing`.
- [ ] `stick_dir`: inside the deadzone → `None`; (0.9, 0.2) → Right; (0.1, −0.8) → Down (gilrs Y is +up); diagonal picks the larger axis.
- [ ] `Repeater`: new direction fires at once; nothing at 399 ms; fires at 400 ms, then 520, 640; changing direction fires at once and restarts the wait; `None` resets.
- [ ] Config: missing `[input]` → defaults; deadzone 2.0 → clamped to 0.9.
- [ ] Steam guard: `is_ignored_pad(0x28de)` → true; Microsoft `045e` and Sony `054c` → false.

```
Gamepad: button map, stick deadzone and repeat

Pure pieces for controller support: map gilrs buttons to the nav
actions the remote already uses, turn the left stick into arrows with
a deadzone, and repeat held directions (400 ms, then every 120 ms).
Adds [input] gamepad settings. Nothing reads a controller yet.
```

### Commit 2 — Reader thread and dispatch

- Add `gilrs` to `crates/app/Cargo.toml`.
- `gamepad::spawn` (§7), started from `main.rs` only for the TV layout when `input.gamepad` is on.
- `dispatch` through the existing key path, the app-in-front rule (§5), and Guide → the F12 / `--home` path.
- Add the `PageUp` / `PageDown` tab keys to `tv_nav::key` (§2).
- `TvUi.pad-kind` / `pad-name` and the `tv_nav::secondary` hook (§7a), returning `false` everywhere until Blueprint lands.

```
Gamepad: drive the TV layout with a controller

A background thread reads controllers with gilrs and sends the same
keys as the remote through tv_nav, so every page and overlay works
without new focus tables. Guide goes back to tvdash from any app;
while a streaming app is open, the other buttons are left to the site.
```

### Commit 3 — Connect / disconnect toasts

- `Connected` → `bridge::toast("Controller connected · {gamepad.name()}")`. `Disconnected` → "Controller disconnected". Skip the toast for pads already connected at start-up.

```
Gamepad: toast when a controller connects or disconnects
```

### Commit 4 (optional) — Settings row

A "Controller" row in Settings › Display (or a new Input section) for every active UI (Metro, PS5, Orbit, Float, Paper, and Blueprint once it lands): **On / Off** plus a status line ("Xbox Wireless Controller" / "None connected"). This means a new rect in each UI's focus table, the same way the Dashboard UI row works. Skip it if config-only is enough.

---

## 9. Check (user)

```bash
cargo test -j 2 -p tvdash-core -- --test-threads=1
cargo test -j 2 -p tvdash -- --test-threads=1
cargo run -j 2 -- --windowed --layout tv
```

Manual, with an Xbox pad and a DualSense if you have both:

1. Connect the pad: the toast shows its name.
2. Home: the D-pad and stick move focus; holding a direction scrolls with repeat; A opens, B goes back; LB/RB change tabs.
3. Play a Plex episode: Start (or A) opens the HUD; LT goes back 10 s and RT forward 30 s; Y toggles the ticker; B closes the HUD; a second B minimises to Home.
4. Leave the screensaver to start: any button dismisses it.
5. Open a streaming app: buttons other than Guide do nothing in tvdash; **Guide** brings you back to tvdash.
6. Repeat 2–3 in Metro, PS5, Orbit, Float and Paper.
7. Unplug the pad: the "disconnected" toast appears and the remote / keyboard still work.
8. `[input] gamepad = false`: nothing reacts to the pad.

---

## 10. Open questions (defaults in bold)

| # | Question | Default |
|---|---|---|
| 1 | What should X / Square do? | **Blueprint: detail sheet** via `secondary` (§7a); nothing in other UIs |
| 1b | Quick switch from the pad while in Brave | **Not in v1** (overlay is inside the extension) |
| 2 | Let pad buttons through to a streaming app that doesn't read controllers itself? | **No** (Guide only) |
| 3 | Settings row (commit 4) in v1? | **No**, config only |
| 4 | Rumble on Guide / errors? | **No** |
| 5 | Deck layout support (Steam Input in the way) | **Later**, own spec |

---

## Change log

| Date | Change |
|---|---|
| 2026-12-10 | First version: gilrs reader, button map, stick repeat, app-in-front rule, toasts, optional Settings row |
| 2026-12-11 | UI list checked against `development` (b645ac1, v1.15.0): Classic → Metro, added Float and Paper; real `tv_nav::key` signature and `LaptopWindow` type |
| 2026-12-11 | §7a: `pad-kind` / `pad-name` and the `secondary` hook for X / Y / Start, for Blueprint's controller-first design |
| 2026-12-11 | Decisions: Guide stops Plex and goes Home; ignore Steam's virtual pad (`28de`); test with Xbox + DualSense; v1.16.0 on `feature/gamepad` after v1.15.1. Code notes: app-in-front state is `streaming_opened` in the controller; `go_home_from_key` is private in `main.rs` |
| 2026-12-11 | Commit 1 built: `gamepad.rs` uses its own `PadButton` (gilrs names; the reader maps `gilrs::Button` to it in commit 2), so the pure code and its tests need no gilrs. X / Y / Start map to `PadAction::Secondary(..)`; `secondary_fallback(sec, video_playing)` gives Ticker (Y) / Hud (Start) when the page declines. D-pad goes through `dpad_dir` + `Repeater`, not `map_button`. `InputConfig` clamps through accessors (`deadzone()`, `repeat_delay()`, `repeat_rate()`), like `TickerConfig::max_age()` |
| 2026-12-11 | Commit 2 (+3) built: gilrs 0.11 reader thread; Guide calls the F12 closure (`go_home_from_key`) from the reader thread, so it needn't move; app-in-front via `bridge::browser_open()`; PageUp / PageDown tab keys; `TvUi.pad-kind` / `pad-name`; `tv_nav::secondary` returns `false`. Toasts folded in. Triggers use gilrs' own press threshold (`ButtonPressed`) instead of a 0.5 check. Keyboard aliases `i` / `r` / `m` wait for Blueprint (they'd do nothing yet) |
| 2026-12-11 | Per-UI check (§5a). Seek matches the HUD (−10 / +30). Tabs use the shell's `prev_tab` / `next_tab`. Y toggles the ticker instead of Quick switch, which lives in the Brave extension |
