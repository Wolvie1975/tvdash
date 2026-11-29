# tvdash: Clock screensaver (from SmartClock)

Build spec, 2026-11-28. **Agent brief:** `tvdash-clock-screensaver-agent.md` (exact code, commit by commit; it wins where the two differ). This replaces tvdash's poster-wall screensaver with SmartClock's idle screen and four of its clock faces. A face picker goes in Settings › Display.

| Source | Where |
|---|---|
| SmartClock repo | `Wolvie1975/SmartClock`, branch `development`, commit `f394249` |
| Faces | `crates/app/ui/widgets/clock-faces.slint` (343 lines) |
| Idle screen | `crates/app/ui/idle.slint`, `widgets/timeline.slint`, `widgets/label.slint`, `theme.slint` |
| Face text and drift | `crates/app/src/main.rs`, the 4 Hz tick (lines 389–440) |
| tvdash target | `Wolvie1975/tvdash` v1.1.1 (`8862afb`) |

## 1. Decisions

| Area | Decision |
|---|---|
| Scope | **Screensaver only.** Dashboard clocks stay as they are in every UI |
| What replaces what | The clock screen replaces **both** `TvAmbient` (Classic, PS5, Orbit) and `V3Ambient` (Blades) |
| Poster wall | **Removed**, along with the library footer. `tiny-skia` goes too, since `bridge/ambient.rs` is its only user |
| Up Next | **Kept** as the card, bottom right, restyled in the Instrument look |
| Look | SmartClock's **Instrument** look in every skin: warm black, lime accent, JetBrains Mono. Dark values only |
| Info strip | Weather and the sleep timer (when set). Up Next already has its own card, so the strip doesn't repeat it |
| Day timeline | 24 h bar with the now line. Markers: the sleep timer's end (when set) and shading for night-mode hours |
| Faces | Four: Digital (default), Chronograph, Split-flap, Tape. **Dot matrix is left out** (2026-11-29: hard to read) |
| Picker | Settings › Display › **Screensaver clock**, a sub-page with four live previews, the same in every skin |
| 12/24 h and seconds | Follow the existing Display settings. SmartClock was 12 h only, so the faces get 24 h support |
| Night mode | Uses tvdash's existing `display.night_mode` hours. The screen dims to 35% brightness (SmartClock's `dim_level` 0.65) |
| Burn-in | tvdash's existing per-minute drift (`Dash.screensaver-dx/dy`, set in `bridge::on_minute`) |
| Trigger | Unchanged: 5 min idle on Home (`AMBIENT_AFTER`), the Screensaver quick tile, and the laptop's `open-screensaver` |

> **Note:** SmartClock's `clock-faces.slint` also has a Dot matrix face (its own picker never offered it). It isn't ported: delete its block, the `DotRow` / `DotDigit` helpers and the `hour-tens` … `minute-ones` properties when copying the file.

## 2. Files

```text
assets/fonts/                            # + JetBrainsMono-{Light,Regular,Medium,Bold}.ttf, OFL-JetBrainsMono.txt (repo root)
crates/app/
├─ ui/shared/clock/
│  ├─ theme.slint                        # global ClockTheme (Instrument tokens, scaled by TvUi.u)
│  ├─ label.slint                        # ClockLabel (uppercase mono)
│  ├─ faces.slint                        # ClockDisplay, ported; + show-seconds, 24 h
│  └─ timeline.slint                     # DayTimeline, ported; tvdash markers
├─ ui/shared/clock_screensaver.slint     # ClockScreensaver (replaces TvAmbient and V3Ambient)
├─ ui/shared/clock_face_picker.slint     # ClockFacePicker sub-page (all skins)
├─ ui/state.slint                        # + global ClockFace; AmbientState loses wall/footer
├─ ui/{tv,ps5,orbit,v3}/shell.slint      # mount ClockScreensaver and ClockFacePicker
├─ ui/{tv,ps5,orbit,v3}/settings.slint # + rows 22 and 23
├─ src/clock_face.rs                     # FaceText, drift, info strip, markers + tests
├─ src/clock.rs                          # call clock_face::update from the tick
├─ src/bridge/ambient.rs                 # keep Up Next only; delete the poster wall
└─ src/tv_nav.rs                         # picker keys/rects, rows 22–23
crates/core/src/config.rs                # + [screensaver] clock_face, night_dim
```

Delete `ui/tv/ambient.slint` and `ui/v3/ambient.slint` once every shell mounts `ClockScreensaver`.

## 3. Theme and fonts

Copy the four JetBrains Mono weights and the OFL licence from SmartClock's `crates/app/ui/fonts/` into tvdash's root `assets/fonts/`, next to Inter. Inter Tight isn't needed, because the faces only use the mono font.

```slint
// ui/shared/clock/theme.slint
import "../../../../../assets/fonts/JetBrainsMono-Light.ttf";
import "../../../../../assets/fonts/JetBrainsMono-Regular.ttf";
import "../../../../../assets/fonts/JetBrainsMono-Medium.ttf";
import "../../../../../assets/fonts/JetBrainsMono-Bold.ttf";
import { TvUi } from "../../state.slint";

// SmartClock "Instrument", dark only. 1u = 1px at 1920×1080.
export global ClockTheme {
    out property <length> u: 1px * TvUi.u;

    out property <color> bg:          #0E0E0C;
    out property <color> panel:       #151512;
    out property <color> line:        #2E2E29;
    out property <color> text:        #EDEBE3;
    out property <color> muted:       #9C9A8F;
    out property <color> accent-fill: #C6F36B;
    out property <color> accent-text: #C6F36B;
    out property <color> on-accent:   #0E0E0C;

    out property <string> mono: "JetBrains Mono";
    out property <length> clock-idle: 480 * u;
    out property <length> label: 13 * u;
    out property <length> label-spacing: 1.5 * u;
    out property <length> radius: 4 * u;
    out property <length> hairline: 1px;
    out property <length> page-pad: 48 * u;
}
```

Port the faces, timeline and label with a find-and-replace of `Theme.` → `ClockTheme.`. Of SmartClock's tokens, the faces use only `accent-fill`, `accent-text`, `bg`, `clock-dashboard`, `hairline`, `line`, `mono`, `muted`, `panel`, `text` and `u`. Replace `clock-dashboard` with `clock-idle` (the picker passes its own `size`).

> **Tip:** Slint resolves font imports relative to the `.slint` file. `ui/theme.slint` uses `../../../assets/fonts/`, so a file two folders deeper needs `../../../../../assets/fonts/`.

## 4. `ClockDisplay` changes

Port it as-is, with these changes:

1. **`in property <bool> show-seconds: true;`**
   - Digital: hide the seconds `Text` when false (keep AM/PM).
   - Chronograph: hide the second hand when false.
   - The others show no seconds already.
2. **24 h:** no Slint change beyond `if root.ampm != ""` around the AM/PM text. Chronograph already does `Math.mod(root.hour, 12)`, and Rust supplies 24 h labels (§5).
3. **Width:** keep `width: size * 3.5` and `height: size * 1.25`. "19:05" is as wide as "12:05" in a mono font.

## 5. Rust: `clock_face.rs`

One pure function makes every string the faces need. It's tested like `clock::clock_text`.

```rust
//! Text for the screensaver clock faces (ported from SmartClock's 4 Hz tick).

use chrono::{Datelike, NaiveDateTime, Timelike};
use tvdash_core::config::ClockFormat;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceText {
    pub time_hm: String,        // "7:05" (12 h) / "07:05" (24 h)
    pub time_ss: String,        // "09"
    pub ampm: String,           // "AM" / "PM" / "" (24 h)
    pub hour_label: String,     // "07" / "19"   (split-flap)
    pub minute_label: String,   // "05"
    pub previous_minute: String, // tape: "04"
    pub next_minute: String,     // tape: "06"
    pub hour: i32,              // 0–23 (chronograph does mod 12)
    pub minute: i32,
    pub second: i32,
    pub date_label: String,     // "SATURDAY, 28 NOVEMBER 2026"
    pub week_label: String,     // "WEEK 48"
    pub day_progress: f32,      // 0..1
}

pub fn face_text(now: NaiveDateTime, format: ClockFormat) -> FaceText {
    let (h, m) = (now.hour(), now.minute());
    let shown = match format {
        ClockFormat::H24 => h,
        ClockFormat::H12 => match h % 12 { 0 => 12, x => x },
    };
    FaceText {
        time_hm: match format {
            ClockFormat::H24 => format!("{shown:02}:{m:02}"),
            ClockFormat::H12 => format!("{shown}:{m:02}"),
        },
        time_ss: format!("{:02}", now.second()),
        ampm: match format {
            ClockFormat::H12 => if h >= 12 { "PM" } else { "AM" }.into(),
            ClockFormat::H24 => String::new(),
        },
        hour_label: format!("{shown:02}"),
        minute_label: format!("{m:02}"),
        previous_minute: format!("{:02}", (m + 59) % 60),
        next_minute: format!("{:02}", (m + 1) % 60),
        hour: h as i32,
        minute: m as i32,
        second: now.second() as i32,
        date_label: now.format("%A, %-d %B %Y").to_string().to_uppercase(),
        week_label: format!("WEEK {}", now.iso_week().week()),
        day_progress: now.num_seconds_from_midnight() as f32 / 86_400.0,
    }
}

/// Burn-in drift, one step per minute (design px; Slint multiplies by TvUi.u).
pub const DRIFT: [(f32, f32); 6] = [(0., 0.), (3., 2.), (-2., 3.), (-3., -1.), (2., -3.), (1., 1.)];

pub fn drift(minute: u32) -> (f32, f32) {
    DRIFT[minute as usize % DRIFT.len()]
}
```

Tests to include:

| Test | Checks |
|---|---|
| `h12_midnight_and_noon` | 00:05 → "12:05" AM, hour label "12"; 12:30 → "12:30" PM |
| `h24_labels` | 19:05 → "19:05", ampm "", hour label "19", hour 19 |
| `tape_wraps` | :59 → previous "58", next "00"; :00 → previous "59" |
| `date_and_week` | 2026-11-28 → "SATURDAY, 28 NOVEMBER 2026", "WEEK 48" |
| `drift_cycles` | minute 6 → (0, 0) |

### 5.1 Updating `ClockFace`

In `clock.rs`, the tick already works out `now` in the weather location's time zone, so the screensaver gets the right zone for free. Add one call after `last = Some(text)`:

```rust
if let Some(l) = laptop.upgrade() {
    crate::clock_face::update(&l, now, format, seconds); // cheap no-op unless visible
}
```

- `update` returns early unless `TvUi.ambient` is true or `TvUi.screen == "clock_face_picker"`, so nothing is computed while the screensaver is closed.
- The tick only fires when the text changes. With seconds off that's once a minute, which is what you want for the screensaver too.
- `update` also sets:
  - `drift-x` and `drift-y`;
  - `tz-label` (`now` formatted with `%Z`, or the IANA name's abbreviation via `chrono-tz`);
  - `night` (`display.is_night_now(now.time())`);
  - `info-strip` and `markers` (§6).

> **Note:** with seconds on, the screensaver repaints once a second. Digital and Chronograph are the only faces that show seconds, and the Blades poster wall repainted at 15 fps, so this is still far less work.

## 6. Info strip and timeline markers

**Info strip**, joined with `  ·  `, with empty parts skipped:

| Part | Source | Example |
|---|---|---|
| Weather | `UiState.weather` (temp, condition, high/low) | `34° CLOUDY · H 41° L 28°` |
| Sleep timer | `Sleep::timer` + `sleep::label` | `SLEEP · 42 MIN` |

If both are empty, show `TVDASH · <server name>` so the strip isn't blank.

**Timeline markers.** Use a new struct, so SmartClock's `Marker` kinds don't come along:

```slint
export struct ClockMarker {
    pos: float,     // 0..1 of the day
    kind: int,      // 0 = sleep timer end (accent stripe + caption), 1 = night start, 2 = night end
    label: string,  // "11:42 PM" for kind 0
}
```

- Kind 0 is drawn like SmartClock's alarm marker: a 4u accent stripe with its time centred above it.
- Night-mode hours are a band at `ClockTheme.panel` with 50% opacity, behind the elapsed fill. It wraps past midnight as two rectangles.
- Times follow the 12/24 h setting.

## 7. `ClockScreensaver`

The layout is SmartClock's `IdleScreen`, plus the Up Next card. Every length is in `ClockTheme.u`.

```text
┌──────────────────────────────────────────────────────────────┐
│ SATURDAY, 28 NOVEMBER 2026                    CST    WEEK 48 │  date row, 24u
│                                                              │
│                 [ ClockDisplay, size ≤ 480u ]                │  centred
│                                                              │
│──────────────────────────────────────────────────────────────│  hairline
│ 34° CLOUDY · H 41° L 28°  ·  SLEEP · 42 MIN   ┌────────────┐ │
│                                               │▌ UP NEXT   │ │  card 480×112u
│                                               │▌ Title     │ │  (only if Dash.tv.title != "")
│                                               └────────────┘ │
│ [====== day timeline, markers, now line ===================] │  76u
└──────────────────────────────────────────────────────────────┘
```

- Root: `width: 1920px * TvUi.u; height: 1080px * TvUi.u; background: ClockTheme.bg;`
- Clock size: `min(ClockTheme.clock-idle, (root.width - 2 * ClockTheme.page-pad) / 3.5)`, as in SmartClock.
- The whole content layer moves by `ClockFace.drift-x/y * ClockTheme.u`.
- **Up Next card.** It's restyled from `V3Ambient`'s card: a `ClockTheme.panel` fill, a 1px `line` border and a 4u radius. It has the 54×80 poster, a `UP NEXT` `ClockLabel` in `accent-text`, the title in `text`, the episode line in `muted`, and the progress bar in `accent-fill`. Data stays in `AmbientState.up-next-*`, filled by the existing `bridge/ambient.rs` code.
- **Night dim:** a full-screen black rectangle on top, `opacity: ClockFace.night ? ClockFace.night-dim : 0;` with `animate opacity { duration: 2s; }`.
- **No controls.** Any key closes it, as `TvAmbient` does today. `tv_nav.rs` needs no change for this.

Mount it in each shell in place of the old one:

| Shell | Line today | Change |
|---|---|---|
| `ui/tv/shell.slint` | 196 `if TvUi.ambient: TvAmbient { }` | `ClockScreensaver { }` |
| `ui/ps5/shell.slint` | 314 | same |
| `ui/orbit/shell.slint` | 318 | same |
| `ui/v3/shell.slint` | 291 `if TvUi.ambient \|\| Dash.screensaver-open: V3Ambient {` | same condition, `ClockScreensaver` |

## 8. Settings › Display

Add two rows to the Display tab in all four settings files, using the next free focus ids:

| Id | Row | Value | OK does |
|---|---|---|---|
| 22 | **Screensaver clock** | `ClockFace.face-label` ("Digital") | Opens the picker (`TvUi.screen = "clock_face_picker"`, focus on the current face) |
| 23 | **Preview screensaver** | — | `TvUi.ambient = true` (the same as the Screensaver quick tile) |

| Skin | File | Copy the style of |
|---|---|---|
| Classic | `ui/tv/settings.slint` | Row 13 "Dashboard UI"; place both rows after it |
| PS5 | `ui/ps5/settings.slint` | Its Dashboard UI row |
| Orbit | `ui/orbit/settings.slint` | Its Dashboard UI row. Orbit's focus table only covers the left rail (see `open_settings_display_focused_on_picker`), so check how it reaches Display rows before adding ids |
| Blades | `ui/v3/settings.slint` | Row 20 "Preview startup animation"; place both rows after the Startup animation rows |

## 9. `ClockFacePicker` sub-page

One component for every skin, following `TvDashboardPicker`. Classic, PS5 and Orbit already mount that picker on `TvUi.screen == "dashboard_picker"`; Blades gets the same mount.

- Background: `ClockTheme.bg`. The previews are in the Instrument look, so the page is too.
- Breadcrumb `SETTINGS › DISPLAY › SCREENSAVER CLOCK`, title `Choose a clock face`.
- Four cards in one row, 320×220u each with a 16u gap (1328u total, centred with 296u margins).
  - Each card has a live `ClockDisplay` at `size: 56u` (fed by `ClockFace`), the name under it, and a 2u accent border when focused.
  - The current face gets a `✓ CURRENT` label.
- Under the row: `← → Choose · OK Use this face · Back Cancel`.

```slint
export global ClockFace {
    in-out property <string> face: "digital";
    in property <string> face-label: "Digital";
    in-out property <int> picker-focus: 0;              // 0..3
    callback choose-face(string);                       // OK on a card
    // + the FaceText fields, drift-x, drift-y, tz-label, night, night-dim,
    //   info-strip, markers: [ClockMarker], show-seconds
}
```

Face ids in picker order: `digital`, `chronograph`, `split-flap`, `tape`.

**Keys** (`tv_nav::key`, while `screen == "clock_face_picker"`):

| Key | Action |
|---|---|
| ← / → | Move `picker-focus`, clamped 0–3 |
| OK | `choose-face(id)` → save config, set `face`, toast `Clock face · Split-flap`, return to Settings › Display with focus on row 22 |
| Back | Return to Settings › Display without saving |

Add the four card rects to `tile_rects()` for this screen so mouse and touch on the laptop work too.

## 10. Config

```toml
[screensaver]
clock_face = "digital"   # digital | chronograph | split-flap | tape
night_dim = 0.65         # 0.0–0.9; black overlay opacity during night-mode hours
```

- Add `ScreensaverConfig` with `#[serde(default)]` and an `is_valid_face` check. An unknown face becomes `digital`, with a `tracing::warn!`, as SmartClock does.
- `choose-face` sends a new `Command::SetClockFace(String)`, the same way `SetDisplay` is handled.

## 11. Removing the poster wall

1. In `bridge/ambient.rs`:
   - Delete `image_to_pixmap`, `build_poster_wall`, the wall constants and the `set_wall` / `set_has_wall` / `set_repeat_height` calls.
   - Delete the footer (`set_footer_line`).
   - Keep `apply_up_next_item` and the Up Next part of `start_ambient`. Rename the function to `start_screensaver` if you like.
2. In `AmbientState` (`state.slint`), remove `wall`, `has-wall`, `repeat-height` and `footer-line`.
3. Remove `tiny-skia` from `crates/app/Cargo.toml` and from the workspace dependencies.
4. Delete `ui/tv/ambient.slint` and `ui/v3/ambient.slint`.
5. `UiState.posters` may only have existed for the wall. Check `grep -rn posters crates/app/src` before removing it.

## 12. Milestones

| M | Goal | Done when |
|---|---|---|
| C1 | Port the widgets | `ui/shared/clock/*` compiles; fonts load; a throwaway `ClockDisplay` shows all four faces |
| C2 | `clock_face.rs` | `face_text` and `drift` tests pass; `update` fills `ClockFace` only while visible |
| C3 | `ClockScreensaver` | Replaces the old screensaver in all four shells; info strip, timeline and Up Next card show; night dim works |
| C4 | Picker | Rows 22–23 in Classic, PS5, Blades and Orbit; the sub-page works with the remote; the choice survives a restart |
| C5 | Clean-up | Poster wall code, the two old ambient files and `tiny-skia` are gone; `cargo clippy --workspace --all-targets` is clean |

Commit after each milestone:

1. `Clock faces: port SmartClock widgets`
2. `Clock faces: face text and drift`
3. `Screensaver: SmartClock clock screen in all UIs`
4. `Settings: screensaver clock face picker`
5. `Screensaver: remove poster wall`

## 13. Done when

- [ ] After 5 minutes idle on Home, every Dashboard UI shows the clock screensaver, and any key closes it.
- [ ] The Screensaver quick tile, the laptop button and Preview screensaver all open it.
- [ ] All four faces look right at 1080p and 4K, in both 12 h and 24 h.
- [ ] Seconds off hides the Digital seconds and the Chronograph second hand.
- [ ] The time zone matches the Home clock when the weather location is in another zone.
- [ ] The Up Next card appears only when there's an Up Next item.
- [ ] The info strip shows weather, and the sleep timer while it's set; the timeline shows the sleep-timer marker.
- [ ] During night-mode hours the screen dims over 2 s, and it returns when the hours end.
- [ ] The clock drifts a few pixels each minute.
- [ ] The picker remembers the choice across restarts; Back cancels.

## 14. Open questions

- [ ] Should the screensaver timeout be a setting (`[screensaver] after_minutes`) instead of the fixed 5 minutes? It's easy to add in C4.
- [x] ~~Should the chosen face also replace the clock on Home?~~ **No** (2026-11-29). Dashboard clocks match their UI's look; the faces are for the screensaver only.
- [ ] Should a weather **warning** (the takeover) close the screensaver? Today the takeover sets `TvUi.ambient = false`, and that should keep working unchanged. Check it in C3.
