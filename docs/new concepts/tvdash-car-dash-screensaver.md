# tvdash — Car dash screensaver (TV face now, Steam Deck later) — Build spec (2026-12-06)

A new screensaver look styled like an analog car instrument cluster. It has two round gauges with a centre display. The left gauge tracks what's playing (or Up Next, or the time), the right gauge is the **Leaf battery**, and a row of warning lights sits in the middle. It comes in a **night** and a **day** version that fade into each other at sunrise and sunset.

Two parts, in this order:

- **Part A — TV UIs (build now).** "Car dash" becomes a **fifth face** in the existing screensaver face picker (Settings › Display), next to Digital, Chronograph, Split-flap and Tape. It works in **Orbit, Classic and PS5** (Blades is off).
- **Part B — Steam Deck variant (later).** The same cluster is the Deck screen's screensaver **while content plays on the external monitor**. Part B depends on the Deck layout, which doesn't exist yet. It's recorded here with the Deck design decisions so nothing is lost. A full Deck build spec comes when that layout is planned.

**Design canvas:** https://claude.ai/artifact/TjQBAHsuS6qgSsn4fS2STJ

| Board | Section |
|---|---|
| TV screensaver · Car dash · Up Next | §A3, §A4 |
| TV screensaver · Car dash · Clock (nothing to resume) | §A3, §A4 |
| Screensaver · Car dash (night), Deck 1280×800 | §A5 night theme, Part B |
| Screensaver · Car dash (day), Deck 1280×800 | §A5 day theme, Part B |
| C · Control Deck, Deck home | Part B |

All numbers on the boards (31:12, 68 %, 6:09 …) are sample data. TV sizes are **1920 × 1080 design units × `TvUi.u`**.

The usual rules apply:

- **Hover = focus** (air mouse) on anything focusable. Only the picker card is focusable here; the screensaver itself isn't.
- **Vertical scrolling only. No horizontal scrolling** anywhere.
- No blur, no 3D, no shaders (Slint 1.18). Everything below uses `Path`, rotated `Rectangle`s, gradients, `drop-shadow` and opacity.
- No Shuffle, no Star, no sports on the screensaver.
- Per `GEMINI.md`: don't run cargo yourself; give the user the per-crate test commands.

**Depends on:** the clock screensaver (`tvdash-clock-screensaver-agent.md`: `ScreensaverConfig`, `ClockFace`, `ClockScreensaver`, `ClockFacePicker`) and the Information section (`tvdash-information-section.md`: `InfoState`, the Leaf view from My-Dashboard, the extended weather with `is_day` and hourly data). If either isn't on `development` yet, build it first.

---

## Part A — Car dash face for the TV UIs

### A0. Decisions

| Topic | Decision |
|---|---|
| Where it lives | A fifth face, id `car-dash`, label **Car dash**, in Settings › Display › Screensaver picker. Same screensaver triggers as today (idle timeout, quick tile, Preview) |
| Left gauge on the TV | **Switches by context (option 3):** shows **Up Next** when there's something to resume; otherwise a **clock gauge**. The choice is made **when the screensaver opens**, and it never flips while it's on screen |
| Right gauge | **Leaf battery**, read from `InfoState` (My-Dashboard). Red zone below 20 %. While charging, a dotted arc runs from the needle to the charge target |
| Scale | **Dynamic** from the runtime, with round steps (§A2). Red **END** tick at the real runtime, red zone over the last 5 minutes |
| Centre display | Warning lights row, large clock and date/temperature, then a lower block: poster + title (Up Next) or today's forecast (clock state) |
| Day / night | Two themes; **cross-fade over 60 s** when the weather's `is_day` flips (sunrise/sunset) |
| Night mode dimming | The existing `ClockScreensaver` night dim overlay still applies on top |
| Burn-in | Reuse `Dash.screensaver-dx/dy`, as the clock faces do |
| Settings row text | Rename **"Screensaver clock" → "Screensaver face"** now that one face isn't a clock (open question 1) |

### A1. What the cluster shows

| Part | Up Next state | Clock state |
|---|---|---|
| Left gauge label | `UP NEXT · MIN` | `CLOCK · HOURS` |
| Left gauge scale | §A2 from the item's runtime | Fixed **0–12**, labels every 2 |
| Left needle | Resume point (`viewOffset`) | Hour hand: `(h % 12) + m / 60` |
| Left lit arc colour | Orange `#FF9A3D` | Blue `#6FB4FF` |
| Red zone + END tick | Yes (§A2) | No |
| Value text (inside gauge) | `12:20` (resume point, `m:ss`, or `h:mm:ss` from 1 h) | `6:09` |
| Third line | `35:40 left` | `AM` / `PM` (empty in 24 h) |
| Centre lower block | Poster, `UP NEXT`, title, `S1 · E8 · resume at 12:20` (movie: `Movie · 2019 · resume at 1:14:05`) | `TODAY`, `Cloudy · H 48° L 33°`, `Rain from 3 PM` (or the next hour line from `InfoState`) |

"Something to resume" means `AmbientState.up-next-title != ""` **and** the item's runtime is known. Otherwise use the clock state.

### A2. Dynamic scale (pure Rust, tested)

`crates/app/src/car_dash.rs` (new):

```rust
/// Gauge scale for a runtime: (scale max in minutes, step between labels in minutes).
pub fn gauge_scale(runtime_secs: u32) -> (u32, u32) {
    let mins = (runtime_secs as f32 / 60.0).ceil().max(1.0) as u32;
    let step = match mins {
        0..=30 => 5,
        31..=60 => 10,
        61..=120 => 20,
        121..=180 => 30,
        _ => 60,
    };
    (mins.div_ceil(step) * step, step)
}
```

| Runtime | Step | Scale | Labels |
|---|---|---|---|
| 22 min | 5 | 0–25 | 0 5 10 15 20 25 |
| 54 min | 10 | 0–60 | 0 10 … 60 |
| 48 min | 10 | 0–50 | 0 10 … 50 |
| 1 h 52 m | 20 | 0–120 | 0 20 … 120 |
| 2 h 50 m | 30 | 0–180 | 0 30 … 180 |
| 3 h 20 m | 60 | 0–240 | 0 60 … 240 |

Also in `car_dash.rs`:

- `fn frac(pos_secs, scale_max_min) -> f32`: needle position 0..1, clamped.
- `fn end_frac(runtime_secs, scale_max_min) -> f32`: where the END tick goes.
- `fn red_zone(runtime_secs, scale_max_min) -> (f32, f32)`: from `runtime − 5 min` to `runtime`. Under 10 minutes total, use the last **10 %** instead.
- `fn labels(scale_max, step) -> Vec<String>`.
- `fn clock_frac(hour, minute) -> f32`: `((h % 12) as f32 + m as f32 / 60.0) / 12.0`.
- `fn time_text(secs) -> String`: `31:12`, or `1:14:05` from one hour.

Tests: every row of the table above; a runtime that's an exact step (60 min → 0–60, not 0–70); 1 s → 0–5; red zone for a 54 min episode is (49/60, 54/60); red zone for an 8 min short is the last 10 %; `clock_frac(18, 9)` = 6.15/12; `time_text` under and over an hour.

### A3. Data

**Up Next runtime and offset.** `bridge/ambient.rs` already fills `AmbientState.up-next-*` from Plex. Add two fields, set from the same Plex item (`duration` and `viewOffset`, both ms):

```slint
// AmbientState
in property <int> up-next-duration-s;   // 0 = unknown
in property <int> up-next-offset-s;     // resume point
in property <bool> up-next-is-movie;
```

Keep `up-next-progress` as it is (the clock faces' Up Next card uses it).

**Car dash state.** One global, filled by `car_dash::refresh(laptop)`. It's called from the same place and with the same rules as `clock_face::refresh`: only while the screensaver (or the picker preview) is up, at open and on the clock tick.

```slint
export struct DashTick { frac: float, major: bool, label: string, red: bool }

export global CarDash {
    in property <string> mode;              // "up-next" | "clock"
    in property <bool> day;                 // theme target; the component animates the cross-fade
    // Left gauge
    in property <string> left-label;        // "UP NEXT · MIN" / "CLOCK · HOURS"
    in property <[DashTick]> left-ticks;
    in property <float> left-needle;        // 0..1
    in property <bool> left-has-end;
    in property <float> left-end;           // 0..1
    in property <float> left-red-from;  in property <float> left-red-to;
    in property <string> left-value;        // "12:20" / "6:09"
    in property <string> left-sub;          // "35:40 left" / "AM"
    // Right gauge (Leaf)
    in property <string> leaf-state;        // mirrors InfoState.leaf-state
    in property <float> leaf-needle;        // InfoState.leaf-now (0 when unknown)
    in property <float> leaf-target;        // InfoState.leaf-target
    in property <string> leaf-value;        // "68%" / "—"
    in property <string> leaf-sub;          // "⚡ full ~7:40 PM" / "Turn the charger off" / "No charge set"
    // Centre
    in property <string> clock;  in property <string> clock-sub;      // "6:09" / "AM · Sunday, Dec 6 · 41°F"
    in property <bool> light-playing;  in property <bool> light-rain;
    in property <bool> light-charging; in property <bool> light-sleep;  in property <bool> light-alert;
    in property <string> lower-kicker;      // "UP NEXT" / "TODAY"
    in property <string> lower-title;       // "Harbor Lights" / "Cloudy · H 48° L 33°"
    in property <string> lower-line;        // "S1 · E8 · resume at 12:20" / "Rain from 3 PM"
    in property <bool> has-poster;  in property <image> poster;
}
```

Sources:

| Field | From |
|---|---|
| `mode` | §A1 rule, decided in `refresh` **only when the screensaver opens** (keep it in bridge state until it closes) |
| `day` | `models::Weather.is_day` (Information section, §B2). No weather → night |
| Left gauge | `car_dash.rs` helpers + `AmbientState.up-next-*`, or the clock |
| Leaf fields | `InfoState` (`leaf-state`, `leaf-now`, `leaf-target`, `leaf-centre`, `leaf-stop-time`). Nothing new is fetched |
| `light-playing` | Always **off** on the TV (the screensaver doesn't run during playback) |
| `light-rain` | Any of the next 8 `InfoState.hours` with `precip ≥ 50`. `lower-line` / clock-state text: `Rain from 3 PM` from the first such hour |
| `light-charging` | `leaf-state == "charging"` |
| `light-sleep` | `SleepState.active` |
| `light-alert` | `InfoState.has-alert` |
| Clock text | `clock.rs` / `clock_face::face_text` (12/24 h), weather temp from `Dash` |

Leaf gauge by state:

| `leaf-state` | Needle | Value / sub | Charge arc |
|---|---|---|---|
| `charging` | `leaf-now` | `68%` / `⚡ full ~7:40 PM` (`leaf-stop-time`) | Dotted, needle → **target** |
| `done` | target | `85%` / `Turn the charger off` (amber) | None |
| `idle` | Parked at E, dimmed | `—` / `No charge set` | None |
| `offline`, `off` | Parked at E, dimmed | `—` / `Leaf offline` or `Leaf not set up` | None |

My-Dashboard only knows the battery level during a charge session, so the needle can't show a level when there's no session.

### A4. The component (`crates/app/ui/shared/car_dash.slint`, new)

`CarDashScreensaver` fills the screen (`1920 × 1080 × TvUi.u`). It takes a `k: length` input (default `1px * TvUi.u`) that scales every size, so the picker can show a small copy (§A6).

Layout (design units, centred row, gap 56):

| Part | Size | Notes |
|---|---|---|
| Left gauge | 560 × 560 | `DashGauge` |
| Centre panel | 460 × 540, radius 30, padding 32 / 34 | Lights row (5 × 34 px icons), clock 112 / 300, sub 21, divider, lower block (poster 84 × 124 radius 10, kicker 15 / 700 letter-spacing 2, title 28 / 600, line 19) |
| Right gauge | 560 × 560 | `DashGauge` (Leaf) |

**`DashGauge`** (in the same file). Drawn in a 400 × 400 box scaled to the gauge size, 270° sweep from −135° to +135° (0° = straight up, clockwise):

- Face: circle r 194, fill `face`, 4 px `rim` stroke. Night only: an inner 2 px ring in the lit colour at 35 % and an outer `drop-shadow` (blur 46) in the lit colour at ~22 %, the **rim backlight**.
- Track: arc r 165, 10 px, `track` colour, round caps. In Slint: a `Path` with `MoveTo` + `ArcTo` (radius 165, `large-arc` when the sweep > 180°, `sweep: true`).
- Red zone: the same arc between `red-from` and `red-to`, `#E5484D` at 85 %.
- Lit arc: −135° → needle, lit colour, round caps.
- Charge arc (Leaf, charging only): small circles r 3 every 7° from needle + 4° to the target, lit colour at 55 %. Position each with `sin`/`cos` in a `for` over a precomputed list. **Slint has no dashed strokes**, so they're dots.
- Ticks: from `ticks`. Each one is a rotated `Rectangle` (major 3 × 14, minor 1.5 × 8) at r 134–148 / 146–154. Labels at r 110 (Inter 20 / 600), positioned with `sin`/`cos`. Ticks and labels flagged `red` use `#E5484D`.
- END tick: 3 px red line r 134–176 at `end`, with `END` (12 / 700) just inside it.
- Needle: a `Rectangle` 5 px wide, `#FF5A2E`, radius 2.5, from r −24 to r 150, rotated by `−135° + 270° × needle` around the centre (`rotation-angle`, `rotation-origin-x/y`). Animate the angle with a 600 ms ease so it never jumps.
- Hub: circle r 20, `track` fill, 3 px `rim`.
- Text inside: label at y 300 (14 / 600, letter-spacing 3, `sub`), value at y 340 (34 / 700, lit colour), third line at y 366 (14 / 600, `sub`).

Gauge glow on the night theme: the screensaver container sits on `radial-gradient` ≈ `#1B1E24 → #08090B`. Day: linear `#EEF1F4 → #D9DEE4`.

**Icons** (24 × 24 stroke, 2 px, round caps): play triangle, cloud + rain, bolt, stopwatch (sleep), warning triangle. Lit colours: play `#4D9BFF`, rain `#F5A524`, charging `#3FC779`, sleep `#4D9BFF`, alert `#E5484D`; off = theme `off`. Reuse glyphs from `ui/icons.slint` where they already exist.

### A5. Themes and the fade

| Token | Night | Day |
|---|---|---|
| Background | radial `#1B1E24 → #08090B` | linear `#EEF1F4 → #D9DEE4` |
| Gauge face / rim | `#0D0F12` / `#2A2E35` | `#FAFBFC` / `#BFC6D0` |
| Track | `#23272E` | `#E2E6EB` |
| Ticks / labels | `#C9CED6` / `#E3E7EC` | `#39404A` / `#1E242C` |
| Sub text | `#8E96A2` | `#5B636F` |
| Panel / border | `#0B0D10` / `#262A31` | `#FFFFFF` / `#CDD3DB` |
| Text | `#E3E7EC` | `#1E242C` |
| Light off | `#343941` | `#C3C9D1` |
| Leaf green | `#5BD68A` | `#3FC779` |
| Rim backlight | Yes | No (soft drop shadow `0 8 24 #1E283C1F` instead) |

**Cross-fade:** draw both themes stacked and animate the day layer's opacity (`animate opacity { duration: 60s; easing: ease-in-out; }`) from `CarDash.day`. Colour tokens don't need to animate, since the two layers carry their own. On open, set the opacity with no animation so it doesn't fade in from the wrong theme. To keep the cost down, only the static parts (background, faces, ticks, labels, panel) are doubled. The needle, arcs and text sit once on top, in colours that read on both themes, or bind them to the theme with a 60 s colour animation.

### A6. Picker and config

- `ScreensaverConfig::FACES` gains `("car-dash", "Car dash")` as the **fifth** entry. Update the `FACES` array length and the existing test, and add: `car-dash` round-trips; unknown still falls back to `digital`.
- `ClockScreensaver`: when `ClockFace.face == "car-dash"`, show `CarDashScreensaver { }` **instead of** the clock layout (inside the same drift container and under the same night-dim overlay). The other four faces are unchanged.
- **Picker layout:** 5 cards at **320 × 220**, gap 16 → 1664 px wide, x = **128 + i·336**, y 420. Update `tile_rects` for `Page::ClockFacePicker` (`(0..5)`, x 128 + i × 336) and the clamp to 0–4.
- **Picker preview for Car dash:** a `CarDashScreensaver` with `k` set so the 1920-wide layout fits the card's 280 × 120 preview area (≈ `0.14px * TvUi.u`), showing the current mode's data. If the small copy is too busy, show a static image of the cluster instead (open question 3).
- Settings rows (Classic, PS5, Orbit): label **Screensaver face**, value `ClockFace.face-label` (`Car dash`). Picker heading: `SETTINGS › DISPLAY › SCREENSAVER FACE` / `Choose a screensaver face`.
- Toast on choose: `Screensaver · Car dash` (and `Screensaver · Digital` etc. for the others).

### A7. Files

| File | Change |
|---|---|
| `crates/core/src/config.rs` | `FACES` + `car-dash`, tests |
| `crates/app/src/car_dash.rs` (new), `main.rs` | Scale helpers + tests, `refresh(laptop)` |
| `crates/app/src/bridge/ambient.rs` | Up Next `duration` / `viewOffset` / is-movie into `AmbientState`; call `car_dash::refresh` at open |
| `crates/app/src/clock.rs` | Call `car_dash::refresh` next to `clock_face::refresh` in the tick |
| `crates/app/ui/state.slint` | `AmbientState` new fields, `DashTick`, `CarDash` global; export in `ui/app.slint` |
| `crates/app/ui/shared/car_dash.slint` (new) | `CarDashScreensaver`, `DashGauge`, icons |
| `crates/app/ui/shared/clock_screensaver.slint` | `if face == "car-dash"` branch |
| `crates/app/ui/shared/clock_face_picker.slint` | Five cards, Car dash preview, new heading |
| `crates/app/src/tv_nav.rs` | Picker rects 0–4 at x 128 + i·336 |
| `ui/tv/settings.slint`, `ui/ps5/settings.slint`, `ui/orbit/settings.slint` | Row label "Screensaver face" |
| `crates/app/ui/stubs/*.slint` | `CarDash` and new `AmbientState` fields, so single-UI builds compile |
| `docs/status.md`, `CHANGELOG.md` | Car dash face |

### A8. Commits (in order)

1. `Car dash: scale helpers (dynamic runtime scale, END, red zone) + tests`
2. `Up Next: runtime and resume offset in AmbientState`
3. `Car dash: CarDash state + refresh (Up Next / clock mode, Leaf, lights, day/night)`
4. `Car dash: CarDashScreensaver + DashGauge (night and day, 60 s fade)`
5. `Screensaver picker: fifth face Car dash, "Screensaver face" label`
6. Version bump (**minor**) per `GEMINI.md`

### A9. Things not to break

- The four clock faces, their picker previews, the info strip, the day timeline and the Up Next card.
- Night-mode dimming, burn-in drift, and the severe-weather takeover closing the screensaver.
- `InfoState` and the Information page (Car dash only reads them).
- 12/24 h and °F/°C everywhere.
- Single-UI builds (`--no-default-features --features ui-orbit` etc.) via the stubs.

### A10. Tests and checks

`tvdash-core`: `FACES` has 5 entries; `car-dash` round-trips; unknown → `digital`.

`tvdash` (`car_dash.rs`): the scale table, exact-step runtimes, red zone (5 min / 10 %), `clock_frac`, `time_text`, mode choice (Up Next with runtime → `up-next`; Up Next with runtime 0 → `clock`; none → `clock`), the rain light from hourly precip, and the Leaf gauge by state (§A3 table).

Per `GEMINI.md`, the user runs:

- `cargo test -j 2 -p tvdash-core`
- `cargo test -j 2 -p tvdash -- --test-threads=1`
- Live, one UI at a time: `cargo run -j 2 -p tvdash --no-default-features --features ui-orbit -- --windowed --layout tv` (then `ui-classic`, `ui-ps5`)

**Manual checks on the TV** (report as "needs checking"):

1. Settings › Display › Screensaver face shows five cards; Car dash previews; choosing it saves and survives a restart.
2. With an episode paused mid-way, Preview shows the Up Next gauge with the right scale (e.g. a 48 min episode → 0–50), the needle at the resume point, END and the red zone.
3. With nothing to resume, it shows the blue clock gauge with the needle on the hour.
4. A 2-hour movie in Up Next gives a 0–120 scale.
5. Leaf charging: needle, dotted arc to the target, "full ~" time. Idle: needle parked, `—`.
6. Rain light on when the hourly forecast has ≥ 50 % in the next 8 hours; alert light during an NWS alert; sleep light with a sleep timer.
7. Force `is_day` to flip (or test at sunset): the theme cross-fades over about 60 s.
8. Looks right at 1080p and 4K; night dim and drift still work.

### A11. Done when

- [ ] Car dash is the fifth face in all three UIs' pickers, with the "Screensaver face" label.
- [ ] Up Next and clock modes match their boards, chosen at open and never flipping mid-screensaver.
- [ ] The scale follows §A2 for any runtime, with END and the red zone.
- [ ] The Leaf gauge matches §A3 for every state.
- [ ] The warning lights reflect rain, charging, sleep timer and alerts.
- [ ] Night and day themes match the boards and cross-fade at sunrise and sunset.

### A12. Open questions (defaults in bold)

| # | Question | Default |
|---|---|---|
| 1 | Rename the Settings row "Screensaver clock" → "Screensaver face"? | **Yes** |
| 2 | The Leaf charge arc runs to the **charge target** (e.g. 85 %), not to F as the Deck board shows. OK? | **Yes, to the target**: it matches the Information page ring and shows where charging stops |
| 3 | Live mini cluster in the picker card, or a static image? | **Live**; fall back to a static image if it's unreadable at that size |
| 4 | Fade length at sunrise/sunset | **60 s** |
| 5 | Should the clock gauge get a red zone (e.g. bedtime / night-mode start)? | **No** |

---

## Part B — Steam Deck variant (later; design record)

Not for building yet. The Deck needs its own layout first. This records what's been decided so the later spec starts from here.

### B0. The setup

- A **Steam Deck running Fedora**, docked to an **external monitor**, used like a desktop.
- **tvdash's UI runs on the Deck's built-in 1280 × 800 screen.** The **external monitor is the content display**: Plex (mpv) and Brave streaming play there, full screen.
- Input is **mouse, keyboard and touch** (gamepad support not needed). **First tap acts**: a tap on a button does its job straight away, even on the screensaver.
- Rules: **vertical scrolling only, no horizontal scrolling**; no sports on Home (the Sports page is enough).

### B1. Home: "Control Deck" (board **C · Control Deck**)

A hardware-panel look: chunky raised buttons with soft shadows, green readout windows, orange accent.

| Area | Content |
|---|---|
| Readouts (top, 3) | **Time**, **Weather** (temp + rain time), **Leaf**: a 10-segment battery with %, "charging" and "full ~" time. *No Next Game.* |
| Grid row 1 | The **last 4 apps used** (chunky buttons) |
| Grid row 2 | The **last 4 Plex videos played**: poster, title, S/E or year + runtime, progress bar; the one playing is labelled "Plex · Playing" |
| Playback strip | "On the monitor · Plex", title + S/E, elapsed / total, progress bar, −10, Pause, +10, Skip intro, Sleep timer, **Stop** |
| Side column | Library, Search, Sports, Settings |

### B2. Deck screensaver while playing

- The **car dash** from Part A, at 1280 × 800 (boards **Car dash (night)** / **(day)**: gauges 400 px, panel 300 × 380).
- Starts after a short idle time, **only while something plays on the monitor**. When playback stops or ends, it returns straight to Home. Any tap wakes it.
- Left gauge = **live playback position** of what's on the monitor (`EPISODE · MIN` / `MOVIE · MIN`, same scale rules), with the needle moving in real time. The **Playing** light is on.
- Leaf gauge, lights, and the night/day fade as in Part A.
- Possible later addition: the Dimmed-remote idea (big Pause/±10 on the screensaver), dropped for now in favour of the car dash.

### B3. To work out in the Deck spec

- Layout detection: the Deck panel (eDP, 1280 × 800) plus an external monitor → "Deck" layout. Opening the tvdash window on the panel and mpv/Brave on the monitor (Wayland output selection).
- Remaining Deck pages in the Control Deck style (Library with vertical scroll and a clickable A–Z column, Settings, Apps).
- Control focus maps (mouse/touch first, so `tv_nav.rs` cost may be lower).

---

## Change log

| Date | Change |
|---|---|
| 2026-12-06 | Steam Deck variant concepted: Sidekick concepts A/B/C → **C · Control Deck** chosen; recent apps + recent Plex rows, Leaf battery readout, no sports on Home, content on the external monitor. Screensaver explored (Standby LCD, Tape, Dimmed remote, VU, Moon/Sun, Nixie, then car dash Analog / EV / Retro) → **Analog car dash** chosen, refined (red zones, rim backlight, warning lights, Leaf charge arc, day/night). Dynamic runtime scale agreed. Car dash added to the **TV UIs** as a screensaver face with **Up Next or clock** left gauge (option 3) |
