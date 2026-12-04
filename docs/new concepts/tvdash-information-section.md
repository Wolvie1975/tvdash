# tvdash — Blades off + Information section (Orbit · Classic · PS5) — Build spec (rev. 2026-12-03, for the next minor version after 1.8.0)

Two changes, in this order:

- **Part A — Turn Blades off** (small, do first).
- **Part B — Information section**: a new top-level section after **Apps** that shows the **weather** (now, the next 8 hours, 5 days, NWS advisory) and the **Leaf charging session** read from **My-Dashboard**, plus an **Information card on Home** in each UI. Built for **Orbit, Classic and PS5**. Blades gets nothing (it's off).

Also in Part B: **Next Game leaves Home** in every UI (Just Added takes its slot), since scores are no longer shown on Home.

**Design canvas:** https://claude.ai/artifact/7TFUvQwFXoVHZbG36u5FvD, page **Information · Orbit, Classic, PS5 (Dec 3)**

| Board | Section |
|---|---|
| Orbit · Information — A · Twin dials (chosen) | §B5.1 |
| Orbit · Home — Information card | §B6.1 |
| Classic · Information | §B5.2 |
| Classic · Home — Information tile | §B6.2 |
| PS5 · Information | §B5.3 |
| PS5 · Home — Information card | §B6.3 |

All numbers on the boards (28°, 53 %, 12:10 AM …) are sample data. Sizes are **1920 × 1080 design units × `TvUi.u`**. Each UI keeps its own tokens and fonts (Orbit: Storm grey `#2B313D` + Outfit; Classic: `Theme` + Inter; PS5: `PsTheme` + Inter).

The usual rules apply to every new element:

- **Hover = focus** (air mouse): anything focusable gets the same focus look on hover, and click = OK.
- **Vertical scrolling only.** Nothing on the Information page scrolls at all.
- No blur, no 3D (Slint 1.18). Rings use the existing ring components (`OrbitRing` etc.) or the same conic/arc technique they use.
- No Shuffle, no Star.
- Per `GEMINI.md`: don't run cargo yourself; give the user the per-crate test commands.

---

## Part A — Turn Blades off

Everything that lists UIs (the Dashboard UI picker, first-run setup, `usable_ui` at startup) already goes through `bridge::display::enabled_uis()`, which filters on the Cargo features. So turning Blades off is a build-feature change only.

| File | Change |
|---|---|
| `crates/app/Cargo.toml` | `default = ["ui-classic", "ui-ps5", "ui-orbit"]` (drop `"ui-blades"`). Keep the `ui-blades = []` feature and all Blades code, so `--features ui-blades` still builds it |
| `GEMINI.md` | The features line says `ui-ps5` is excluded from default builds. That's out of date: say **default = classic, ps5, orbit; `ui-blades` is off for now (revisit later)** |
| `docs/status.md`, `CHANGELOG.md` | "Blades is switched off in default builds (code kept)" |

Behaviour to confirm in the live test:

- **Settings › Display › Dashboard UI** picker shows **Classic, PS5, Orbit** only.
- A `config.toml` with `dashboard_ui = "blades"` starts in **Classic** (`usable_ui` falls back to the first enabled UI). Don't rewrite the config on startup. It switches only when the user picks a UI.
- First-run setup's dashboard step shows the three UIs. `ui/setup/look.slint` keeps its `blades` branch (harmless).
- `DashboardUi::next()` and the `DashboardUi` tests in `tvdash-core` stay as they are (they're about the enum, not the build).

Commit: `Turn Blades off in default builds (code kept behind ui-blades)`.

---

## Part B — Information section

### B0. Decisions

| Topic | Decision |
|---|---|
| Name and place | **Information**, a top-level section right **after Apps**: Home · Apps · **Information** · Library · Collections · (Sports) · Settings. **Classic labels the tab `Info`** (7 tabs at Classic's tab size don't fit beside the clock, see §B5.2) |
| Layout | **A · Twin dials** in every UI: weather on the left, Leaf charge on the right; under the weather: 5 days, then the advisory |
| Weather source | tvdash's own Open-Meteo poller (extended, §B2) + the NWS alerts tvdash already polls (`bridge/weather_alerts.rs`) |
| Leaf source | **Read-only from My-Dashboard** (`GET /api/snapshot` → `charge`). tvdash never starts, changes or cancels a charge: that's done on the phone or the My-Dashboard desktop app |
| Home card | One card on Home in each UI. **OK opens Information.** It **never shows the temperature**: the temperature stays with the clock. Classic's Clock tile becomes the Information tile and shows **no time or temperature** (the top-right pill has both) |
| Next Game | Removed from Home in every UI. **Just Added** fills its slot (the existing fallback). The sports alerts, Scoreboard and `next_game.rs` logic used elsewhere stay |
| Focus on the Information page | **Nothing on the page is focusable.** ↓ from the tab bar does nothing, Back → Home. (Keeps the `tv_nav.rs` cost near zero) |
| Blades | Off (Part A). No Information page, no Home card |

---

### B1. My-Dashboard: what tvdash reads

My-Dashboard (`Wolvie1975/My-Dashboard`, `dash-server`) serves JSON at **`GET /api/snapshot`**. tvdash uses **only** these fields:

```jsonc
{
  "tz": "America/Chicago",
  "charge": {
    "target_pct": 85,
    "reminders": true,
    "session": null | {
      "start_pct": 34,
      "band": "normal" | "cold" | "deep",
      "minutes_per_pct": 3.5,
      "plugged_in_at": "2026-12-04T03:11:00Z",
      "needed_pct": 51,
      "minutes": 179,
      "stop_at": "2026-12-04T06:10:00Z",
      "event_id": "…",          // ignore
      "reminder_error": null     // ignore
    }
  }
}
```

- `session` is `null` when no charge is set. My-Dashboard clears a session itself **30 minutes after `stop_at`**.
- Band labels (match My-Dashboard's `TempBand::label`): `normal` → `32°F and above`, `cold` → `15–31°F`, `deep` → `Below 15°F`.

**Access.** My-Dashboard listens on `127.0.0.1:8080` and is reached through `tailscale serve`. Its middleware lets in requests **without** a `Tailscale-User-Login` header (same machine) and tailnet users listed in `DASH_ALLOWED_USERS`. So:

- tvdash on the **same machine** → `http://127.0.0.1:8080`.
- tvdash on **another machine on the tailnet**, signed in as the same user → `https://<fedora-name>.<tailnet>.ts.net`. That login must be in `DASH_ALLOWED_USERS` (or the list empty). **No My-Dashboard code change is needed.**

#### Config (`tvdash-core` `config.rs`)

```toml
[my_dashboard]
url = ""          # empty = Leaf part off; e.g. "https://fedora.tail1234.ts.net" or "http://127.0.0.1:8080"
```

- `#[serde(default)]` struct `MyDashboardConfig { url: String }` on `Config`, round-trip test like the others.
- No Settings UI for it in this change (config file only). Add a **Diagnostics** health row `My-Dashboard` (Ok "charging · stop 12:10 AM" / Ok "no charge set" / Err message), the same way `Service::Weather` reports.

#### Poller (`crates/widgets/src/my_dashboard.rs`, new)

- `pub async fn fetch_charge(http, base) -> Result<ChargeInfo>`: GET `{base}/api/snapshot`, deserialize **only** `tz` and `charge` (serde ignores the rest). Time-out 10 s.
- Refresh **every 60 s**; after an error retry in 60 s. Skip entirely when `url` is empty (send `AppEvent::Charge(ChargeEvent::Off)` once).
- New event in `tvdash-core` `events.rs`: `Charge(ChargeEvent)` with `ChargeEvent::{Off, Session(Option<ChargeSession>), Error(String)}`. `ChargeSession` (in `models.rs`) mirrors the JSON above minus `event_id` / `reminder_error`, with `band: ChargeBand` (`Normal | Cold | Deep`, `#[serde(rename_all = "snake_case")]`).
- Wire it in `tvdash_widgets::spawn` next to the weather and NWS tasks, with an `Endpoints.my_dashboard` override for tests (like `weather` / `nws`).

---

### B2. Weather: extend the Open-Meteo fetch

`crates/widgets/src/weather.rs` today asks for the current temperature + code and today's high/low. Extend the **same request** (still every 10 min):

| Param | Value |
|---|---|
| `current` | `temperature_2m,apparent_temperature,weather_code,is_day,wind_speed_10m,relative_humidity_2m` |
| `hourly` | `temperature_2m,weather_code,is_day,precipitation_probability` |
| `forecast_hours` | `8` (check the response: the first hour must be the **current** hour. If Open-Meteo starts at 00:00 instead, keep the 8 entries from `current.time`'s hour on) |
| `daily` | `temperature_2m_max,temperature_2m_min,weather_code,precipitation_probability_max` |
| `forecast_days` | `5` |
| `wind_speed_unit` | `mph` for Fahrenheit, `kmh` for Celsius |

`models::Weather` keeps its existing fields (so nothing else changes) and gains:

```rust
pub feels_like: Option<f64>,
pub is_day: bool,
pub wind: Option<f64>,          // in the unit above
pub humidity: Option<u8>,
pub hourly: Vec<HourWeather>,   // up to 8, first = now
pub daily: Vec<DayWeather>,     // up to 5, first = today
// HourWeather { at: DateTime<Utc> (or local NaiveDateTime), temp: f64, code: u8, is_day: bool, precip_pct: Option<u8> }
// DayWeather  { date: NaiveDate, high: f64, low: f64, code: u8, precip_pct: Option<u8> }
```

Update `crates/widgets/tests/pollers.rs` fixtures and the `bridge/tests.rs` weather fixture. `setup/mod.rs` (first-run scan) uses the same `fetch` and just ignores the new fields.

**Icons.** One glyph id per WMO code + day/night, in a pure helper `weather_glyph(code, is_day) -> &'static str`: `clear-day`, `clear-night`, `partly-day`, `partly-night`, `cloud`, `fog`, `drizzle`, `rain`, `snow`, `sleet` (freezing drizzle/rain, 66/67/56/57), `storm`. Reuse the glyphs already drawn for the weather card / takeover (`ui/shared/weather_*.slint`) if they cover these. Otherwise add them to `ui/icons.slint` as stroke paths (the canvas uses a 24 × 24 stroke style).

---

### B3. Leaf charge math (`crates/app/src/leaf.rs`, new, pure + tested)

All times are computed against `now` and shown in the display time zone, in the user's 12/24-hour setting (reuse `format.rs`).

```rust
pub enum LeafView { Off, Offline { last: Option<ChargeSession>, since: DateTime<Utc> }, Idle, Charging(LeafNow), Done(LeafNow) }
pub struct LeafNow {
    pub pct_now: u8,        // start + elapsed / minutes_per_pct, clamped to start..=target
    pub start_frac: f32,    // start_pct / 100
    pub now_frac: f32,      // pct_now / 100
    pub target_frac: f32,   // target_pct / 100
    pub time_frac: f32,     // (now − plugged_in_at) / (stop_at − plugged_in_at), 0..=1 — the "tonight" bar
    pub minutes_left: i64,  // (stop_at − now) in whole minutes, ≥ 0
}
pub fn view(ev: &ChargeState, target: u8, now: DateTime<Utc>) -> LeafView
```

| State | When |
|---|---|
| `Off` | `url` empty |
| `Idle` | Last fetch OK and `session == null` |
| `Charging` | Session and `now < stop_at` |
| `Done` | Session and `now ≥ stop_at` (until My-Dashboard clears it 30 min later) |
| `Offline` | Last fetch failed. **Keep showing the last good session for up to 15 min** (as `Charging`/`Done`, plus a "Couldn't reach My-Dashboard · last update 10:19 PM" line). After 15 min, or if there never was one, show the offline state |

Recompute every **30 s** on the existing UI tick (no new fetch), so the % and "left" move between fetches.

**Text** (pure helpers, tested):

| Field | Charging | Done | Idle | Offline (no session) |
|---|---|---|---|---|
| Ring centre | `53%` + `estimated` | `85%` + `reached` | `—` | `—` |
| Headline | `Stop at 12:10 AM` | `Turn the charger off` | `No charge set` | `My-Dashboard offline` |
| Line 2 | `1 h 50 m left · to 85%` (`48 m left` under an hour) | `85% reached at 12:10 AM` | `Start one on your phone` | `Leaf charging shows here when it's back` |
| Line 3 | `Plugged in 9:11 PM at 34%` | same | — | — |
| Rate | `Cold band (15–31°F) · 3.5 min per 1%` | same | — | — |
| Source | `From My-Dashboard · updated 10:19 PM` | same | same | — |

- The ring: **lit** `start→now` is drawn solid green, `now→target` green at 30 %, `target→100 %` the UI's "unlit" grey. Idle/offline: all grey.
- Leaf green: Orbit `#7EE0B0`, Classic `#7EE0B0`, PS5 `PsTheme.green` (`#30D158`).
- **Done** uses amber for the headline (Orbit `#F5C56B`, Classic `#E5A84B`, PS5 `PsTheme.highlight`) so it reads as "do something".
- When `Off`, the Leaf half of the page shows the idle look with `Leaf charging isn't set up` / `Add [my_dashboard] url to config.toml`.

---

### B4. Shared state, page and navigation

#### State (`ui/state.slint`)

```slint
export struct InfoHour { label: string, temp: string, glyph: string, precip: int, now: bool }   // "Now", "11 PM" / "23:00"
export struct InfoDay  { label: string, glyph: string, hi: string, lo: string, today: bool, lo-frac: float, hi-frac: float }

export global InfoState {
    // Weather
    in property <bool> has-weather;
    in property <string> place;          // short label: "Raymore, MO" (first part of the configured place + region)
    in property <string> temp;           // "28°"
    in property <string> glyph;          // weather_glyph()
    in property <string> condition;      // "Light snow"
    in property <string> feels;          // "Feels 19°"
    in property <string> wind;           // "Wind 12 mph"
    in property <string> humidity;       // "Humidity 78%"
    in property <string> today-range;    // "34° / 22°"
    in property <[InfoHour]> hours;      // ≤ 8
    in property <[InfoDay]> days;        // ≤ 5
    // Advisory (most severe active NWS alert)
    in property <bool> has-alert;
    in property <string> alert-event;    // "Winter Weather Advisory"
    in property <string> alert-until;    // "until 6 AM Fri"
    // Leaf
    in property <string> leaf-state;     // "off" | "idle" | "charging" | "done" | "offline"
    in property <float> leaf-start;  in property <float> leaf-now;  in property <float> leaf-target;   // 0..1
    in property <float> leaf-time;       // tonight bar position 0..1
    in property <string> leaf-centre;    // "53%"
    in property <string> leaf-centre-sub;// "estimated"
    in property <string> leaf-headline;  // "Stop at 12:10 AM"
    in property <string> leaf-line2;     // "1 h 50 m left · to 85%"
    in property <string> leaf-line3;     // "Plugged in 9:11 PM at 34%"
    in property <string> leaf-start-time;// "9:11 PM"
    in property <string> leaf-start-pct; // "34%"
    in property <string> leaf-stop-time; // "12:10 AM"
    in property <string> leaf-rate;      // "Cold band (15–31°F) · 3.5 min per 1%"
    in property <string> leaf-source;    // "From My-Dashboard · updated 10:19 PM"
    in property <string> leaf-warning;   // "Couldn't reach My-Dashboard · last update 10:19 PM" or ""
    // Home card
    in property <string> card-line;      // "Light snow · Advisory" / "Light snow"
    in property <string> card-leaf;      // "Leaf stop 12:10 AM" / "Leaf · turn the charger off" / "" (off/idle/offline)
}
```

- **Fill it in one place** (`crates/app/src/bridge/info.rs`, new) from `AppEvent::Weather`, `AppEvent::WeatherAlerts` (reuse `weather_alerts.rs`'s active list: most severe first, the same ranking it already uses) and `AppEvent::Charge`, plus the 30 s tick. **Nothing is computed per UI.**
- `precip` is 0–100 (`0` when missing). `lo-frac` / `hi-frac` place each day's range on the 5-day min..max scale (used by Classic/PS5 only if wanted; Orbit ignores them).
- Units follow Settings (°F/°C, 12/24 h).
- Add `InfoState` to the stubs (`ui/stubs/*.slint`) so builds with fewer UI features still compile.

#### Tab and page (`shell_tv.rs`, `tv_nav.rs`)

- `Tab::Information = 7` (**not 6**: PS5's header already calls `tab-clicked(6)` for Search). `from_index(7)`, `page() → Page::Information`.
- Order for ← → on the tab bar: `Apps.next() = Information`, `Information.next() = Library`, `Library.prev() = Information`, `Information.prev() = Apps`.
- `Page::Information`. `page_name` → `"info"` (so `TvUi.screen == "info"`), `hint_for` → `"Back Home"`.
- Tile rects for `Page::Information`: **empty** in every UI. Check `leave_bar_to_page` copes with zero rects (↓ stays on the bar). Back → Home (the normal tab-page Back).
- The Sports tab can be hidden (`SportsAlertsSettings.tab-visible`). Add Information to **both** tab lists in each UI.

---

### B5. The Information page, per UI

All three are **Twin dials**: weather block left, Leaf block right; under the weather: the 5 days, then the advisory. Positions below are fixed, so nothing moves when text changes. Text that can grow is elided.

#### B5.1 Orbit (`ui/orbit/info.slint`, new)

Board: **Orbit · Information — A · Twin dials (chosen)**.

| Part | Spec |
|---|---|
| Nav, clock circle, quick circles | Unchanged. Nav: Home · Apps · **Information** · Library · Collections · (Sports) · Settings |
| Background | Storm grey + two faint radial glows behind the dials (`#3C4A63` left, `#2F4A45` right, fading to transparent by 70 %) |
| **Weather dial** | 520 px circle, centre **(560, 490)**, fill `#0B0E1299`, 2 px `#FFFFFF1F` border, drop shadow `0 30 80 #00000099`. Inside, centred: kicker `place` uppercased (16 / 600, letter-spacing 3, accent), glyph 84 px, `temp` 132 / 300, `condition` 28 / 600, `feels · wind · humidity` joined with ` · ` (18, `#B7BEC7`; humidity shown as `78%`) |
| **Hour bubbles** | The 8 `hours` on an arc around the dial: radius **320**, angles **−112° + 32°·i** (0° = straight up, clockwise). Bubble **76 px** (`now`: **92 px** with the focus-style ring `0 0 0 4 bg, 0 0 0 7 text`). Ring = `precip` % in accent over `#FFFFFF26`, 4 px. Inside: `label` 13 px `#B7BEC7`, `temp` 21 / 600 (26 for now). Fill `#20252F` |
| **Leaf ring** | 520 px circle, centre **(1360, 490)**, ring 24 px: `start→now` green, `now→target` green 30 %, rest `#FFFFFF1A`. Inner disc `#1F2530` with a 4 px Storm-grey gap. Inside: `LEAF · CHARGING` kicker with a bolt glyph (16 / 600, green; reads `LEAF` in idle/off/offline), `leaf-centre` 132 / 300 (the `%` at 60), `leaf-centre-sub` 17 `#B7BEC7`, `leaf-headline` 30 / 600, `leaf-line2` 19 `#B7BEC7` |
| Ring labels | Two chips on the ring's outside, radius 310: at `leaf-start` angle `34% · 9:11 PM` (`#0B0E12CC`, 1 px `#FFFFFF2E`), at `leaf-target` angle `Stop · 85%` (green fill, dark ink). 38 px high, 16 px text. Hidden when idle/off/offline |
| **5 days** | Under the weather dial, top **782**, centred on x 560: 5 × (92 px bubble + label), slot 110, gap 24. Bubble: `day` 15 / 600 + glyph 30; fill `#0B0E1299` (`today`: `#FFFFFF26`), 1 px `#FFFFFF24`. Under it `hi` 17 / 600 + `lo` `#9CA3AE` |
| **Advisory** | Under the 5 days, top **930**, centred on x 560, 48 px pill, fill `#F5C56B`, ink `#2B313D`: warning glyph + `alert-event` (19 / 600) + `alert-until` (17). Not drawn when `has-alert` is false |
| Under the Leaf ring | Top **790**, centred on x 1360, width 520: `leaf-line3 · to 85%` (19), `leaf-rate` (17, `#B7BEC7`), `leaf-source` (15, `#9CA3AE`), `leaf-warning` (15, amber) when set |
| Hint | Bottom-right 16 px `#9CA3AE`: `Ring on each hour = chance of snow or rain · set or change a charge on your phone` |

No weather yet (`has-weather` false): the dial shows `—` and `Weather unavailable`, no hour bubbles, no days.

#### B5.2 Classic (`ui/tv/info.slint`, new)

Board: **Classic · Information**.

- **Tabs:** Classic's `TabBar` (`tv/tabs.slint`) goes from **54 px / spacing 56** to **48 px / spacing 44** so seven tabs fit beside the top-right clock pill. The new tab reads **`Info`**. This changes the tab size on every Classic page.
- Tiles use `Theme.surface`, radius 6, Inter, tint = `Dash.tint.sec`.

| Part | Rect | Contents |
|---|---|---|
| **Weather tile** | (96, 136, 856, 590), padding 32 | `WEATHER · RAYMORE, MO` kicker (20 / 500, letter-spacing 1.2, tint). Row: 300 px circle (4 px `#2A2F37` ring, `#0F1216` disc) with glyph 64 + `temp` 104 / 300; beside it `condition` 44, `feels · wind · humidity` 22 secondary, `Today 34° / 22°` 22 secondary. `NEXT 8 HOURS` label (17, letter-spacing 1.2, `#8A9099`), then 8 hour tiles **89 × 104**, gap 10, radius 6 (`now` fill `#2A2F37`, others `#0F1216`): `label` 15 secondary, `temp` 26, and a 5 px bar along the bottom edge = `precip` % in tint |
| **Leaf tile** | (968, 136, 856, 590), padding 32 | `LEAF · CHARGING` kicker in green with bolt. Row: 300 px ring (18 px: green / green 30 % / `#2A2F37`), `#0F1216` disc with `leaf-centre` 104 / 300 + `leaf-centre-sub`; beside it `leaf-headline` 44, `leaf-line2` 22 secondary, `leaf-line3` 22 secondary. `TONIGHT` label, then the **tonight bar**: 10 px track `#2A2F37`, solid green `0→leaf-time`, green 30 % `leaf-time→1`; a 4 × 26 white tick at `leaf-time`; under the bar: left `leaf-start-time` / `leaf-start-pct`, centre at the tick `Now` / `~53%`, right `leaf-stop-time` / `85% · off` (green) |
| **5 day tiles** | Five **160 × 160** at x 96 + 174·i, y 742 | `day` 18 (today in primary, others secondary), glyph 34, `hi` 22 + `lo` `#8A9099` |
| **Advisory bar** | (96, 916, 856, 56) | Fill `#E5A84B`, ink `#0B0D10`, radius 6: glyph + `alert-event` 21 / 600 + `alert-until` 19. Hidden when no alert (the area stays empty) |
| **Charge rate tile** | (968, 742, 856, 230), padding 28 / 32 | `CHARGE RATE` label, `leaf-rate` 26, `Picked from the coldest hour while it charges` 20 secondary, `leaf-source` 17 `#6E747D` at the bottom (`leaf-warning` above it in amber when set) |

The board shows a focus outline on the weather tile for illustration only: **nothing on this page is focusable** (§B0).

#### B5.3 PS5 (`ui/ps5/info.slint`, new)

Board: **PS5 · Information**.

- Header tabs: Home · Apps · **Information** · Library · Collections · (Sports) · Settings, 30 px, active underline as today. Information = idx **7**.
- Cards: `PsTheme.card` fill, 1 px `PsTheme.card-border`, radius 22, Inter.

| Part | Rect | Contents |
|---|---|---|
| **Weather card** | (96, 140, 840, 610), padding 32 | `WEATHER · RAYMORE, MO` (22 / 600, letter-spacing 1.4, accent). Row: 280 px circle (`#E8EAED14` fill, 2 px `PsTheme.glass`) with glyph 60 + `temp` 104 / 600; beside it `condition` 52 / 600, `Feels 19° · Wind 12 mph` 24 `sub`, `Humidity 78% · Today 34° / 22°` 24 `sub`. `NEXT 8 HOURS` (18 / 600, `muted`), 8 hour tiles **87 × 110**, gap 10, radius 16 (`now` `#E8EAED29`, others `#E8EAED0F`), 5 px precip bar in accent |
| **Leaf card** | (984, 140, 840, 610), padding 32 | `LEAF · CHARGING` (green). 280 px ring (16 px: `PsTheme.green` / 30 % / `#E8EAED1F`), `#0F1216` disc with `leaf-centre` 100 / 600. Beside it `leaf-headline` 52 / 600, `leaf-line2`, `leaf-line3` 24 `sub`. `TONIGHT`, then the tonight bar: 8 px track `#E8EAED33`, green fill to `leaf-time`, a 24 px white knob at `leaf-time`, and the three labels as Classic |
| **5 day cards** | Five **153 × 120** at x 96 + 171·i, y 790, radius 16 | glyph 26 + `day` 18 on one line, `hi` 26 / 600 + `lo` `muted` |
| **Advisory** | (96, 934, 840, 60) | Pill, fill `PsTheme.highlight` (`#FFD60A`), ink `on-light`: glyph + `alert-event` 22 / 600 + `alert-until` 20. Hidden when no alert |
| **Charge rate card** | (984, 790, 840, 204), padding 26 / 32 | as Classic's tile, PS5 type |

Backdrop: PS5's plain `bg` with two faint radial glows (`#1C2A44` left, `#12302A` right). No art.

---

### B6. Home cards, per UI

The card **never shows the temperature** (the clock already does). It shows the weather glyph, the alert badge, `card-line`, and the Leaf ring + `card-leaf` when charging/done. **OK / click opens Information** (`Tab::Information`). When `leaf-state` is off/idle/offline, the Leaf bubble and line are hidden and the card shrinks to the weather part.

#### B6.1 Orbit Home

Board: **Orbit · Home — Information card**.

- **Where:** directly **under the What's On Resume row**, left-aligned with the hero (x 110), 30 px gap below the Resume / From start row. In today's Orbit Home the play button rect is (110, 420, 104, 104), so the card sits at about **y 560**. Lay it out in the hero column so it follows the hero if the title wraps, and make sure it clears the apps dial (the leftmost dial node).
- Capsule: `#0B0E12CC`, 1 px `#FFFFFF1F`, radius 60, padding 10 / 26 / 10 / 10, gap 16:
  - **Weather bubble** 96 px (`#20252F`, 1 px `#FFFFFF2E`) with the glyph at 46 px. A 26 px amber badge (`#F5C56B`, `!`) top-right when `has-alert`.
  - **Leaf bubble** 96 px: ring 6 px (green / green 30 % / `#FFFFFF1A`) with `leaf-centre` 26 / 300.
  - Text: `INFORMATION` 13 / 600 letter-spacing 2 `#B7BEC7`, `card-line` 19 / 600, `card-leaf` 16 green.
- Nav: append a rect **(110, 560, 460, 116)** at the end of `orbit_tile_rects` `Page::Home` (after the dial node). If the card's real y differs once laid out, use the real one. `activate_tile` for that index → switch to `Tab::Information`. Focus ring as the other Orbit Home items (white ring with the Storm-grey gap), hover = focus.
- Nav tabs gain **Information** after Apps.

#### B6.2 Classic Home

Board: **Classic · Home — Information tile**.

- The **Clock tile** at **(96, 742, 230, 230)** becomes the **Information tile**. It **becomes focusable** (today it isn't). No time and no temperature (the top-right pill keeps both):
  - `INFORMATION` (16, letter-spacing 1.2, `#8A9099`)
  - glyph 40 + `condition` 22
  - `alert-event` 16 in `#E5A84B` when `has-alert`
  - bottom: `Leaf 53%` (green) ↔ `stop 12:10` (secondary) on one line, then a 6 px bar (`#2A2F37` track, green to `leaf-now`, a 2 px white tick at `leaf-target`). Hidden when off/idle/offline
- Nav: append the rect to `tile_rects` `Page::Home` and handle it in `activate_tile` → `Tab::Information`. Focus = Classic's white outline (4 px, offset 4) + shadow. Work out ↑ ↓ ← → neighbours with the existing nearest-rect logic (↑ from it goes to the hero, → to Up next 1).
- Tab bar: `Info` after Apps (§B5.2).

#### B6.3 PS5 Home

Board: **PS5 · Home — Information card**.

- **Where:** over the backdrop, right of the hero block, above the cards row: **(1364, 590, 460, ~136)** (right edge on the 96 px safe line).
- Card: `PsTheme.card`, 1 px `card-border`, radius 22, padding 20 / 24, gap 20: weather bubble 96 px (`#E8EAED14`, 2 px `glass`) with glyph 46; Leaf bubble 96 px (ring 7 px, `leaf-centre` 26 / 600); text `INFORMATION` (16 / 600 `muted`), `card-line` 22 / 600, `card-leaf` 18 green.
- Nav: append the rect to `ps5_tile_rects` `Page::Home`. Activate → `Tab::Information`. Focus = PS5's white outline (4 px, offset 5). Neighbours: ← goes to the hero's primary button, ↓ to the cards row.
- Header tabs gain **Information** after Apps.

#### B6.4 Next Game leaves Home (all UIs)

- Home no longer shows **Next Game** in Orbit, Classic or PS5. The bottom-right slot shows **Just Added** whenever it's available, and is empty otherwise.
- Simplest: in the Home builder, stop setting `HomeState.next-game` (keep it `visible: false`), and leave `next_game.rs`, sports alerts and the Scoreboard alone. Remove the `open_game` branch from the Home `activate_tile` arms only if nothing else uses it.
- If this was already done on `development`, skip it.

---

### B7. Files

| File | Change |
|---|---|
| `crates/core/src/config.rs` | `MyDashboardConfig { url }` + test |
| `crates/core/src/models.rs` | `Weather` new fields, `HourWeather`, `DayWeather`, `ChargeSession`, `ChargeBand` |
| `crates/core/src/events.rs` | `AppEvent::Charge(ChargeEvent)` |
| `crates/widgets/src/weather.rs` | Extended request + parsing, `weather_glyph` (or put the glyph helper in `app`) |
| `crates/widgets/src/my_dashboard.rs` (new), `lib.rs` | Snapshot fetch + 60 s poller, `Endpoints.my_dashboard` |
| `crates/widgets/tests/pollers.rs` | New fixtures: weather with hourly/daily; My-Dashboard snapshot with and without a session; error |
| `crates/app/src/leaf.rs` (new) | §B3 view + text helpers + tests |
| `crates/app/src/bridge/info.rs` (new), `bridge/mod.rs` | Fill `InfoState` from Weather / WeatherAlerts / Charge + 30 s tick, Diagnostics row |
| `crates/app/src/shell_tv.rs` | `Tab::Information = 7`, `Page::Information`, next/prev |
| `crates/app/src/tv_nav.rs` | `page_name` `"info"`, `hint_for`, empty rects on the page, Home card rects + activation in Orbit / Classic / PS5 |
| `crates/app/ui/state.slint` | `InfoHour`, `InfoDay`, `InfoState` |
| `crates/app/ui/orbit/info.slint` (new), `orbit/shell.slint`, `orbit/home.slint` | Page, nav tab, Home card |
| `crates/app/ui/tv/info.slint` (new), `tv/shell.slint`, `tv/tabs.slint`, `tv/home.slint` | Page, `Info` tab + smaller tab size, Clock tile → Information tile |
| `crates/app/ui/ps5/info.slint` (new), `ps5/shell.slint`, `ps5/home.slint` | Page, header tab, Home card |
| `crates/app/ui/icons.slint` | Weather glyphs if not already there |
| `crates/app/ui/stubs/*.slint` | `InfoState` and any new globals, so single-UI builds compile |
| Home builders | Next Game off on Home (§B6.4) |
| `config.example.toml` (or wherever the sample config lives), `docs/status.md`, `CHANGELOG.md` | `[my_dashboard] url`, the new section, Blades off |

---

### B8. Commits (in order)

1. `Turn Blades off in default builds (code kept behind ui-blades)` (Part A)
2. `Weather: hourly (8) and daily (5) forecast, feels like, wind, humidity + glyph helper`
3. `My-Dashboard charge poller + config + Diagnostics row`
4. `Leaf charge view and text helpers + tests`
5. `InfoState + bridge (weather, advisory, Leaf) + Tab/Page Information`
6. `Orbit: Information page (Twin dials) + Home card`
7. `Classic: Information page + Info tab + Clock tile → Information tile`
8. `PS5: Information page + Home card`
9. `Home: Next Game removed in all UIs (Just Added only)`
10. Version bump (**minor**, a feature change) per `GEMINI.md`

---

### B9. Things not to break

- The **top-right clock + temperature** in every UI, the Orbit clock circle, the weather **takeover / card / advisory** alerts and `--weather-test`.
- **First-run setup** weather scan (uses the same `fetch`).
- Weather **units** (°F/°C) and **12/24 h** everywhere, including the new page.
- **Library, Collections, Sports, Settings** tab positions and focus (indexes 0–5 and Search 6 unchanged).
- **Sports tab hidden** still works with Information present.
- **Up Next card, sports alert cards, screensaver** still appear over the Information page.
- Blades still **compiles** with `--features ui-blades` (stubs updated).

---

### B10. Tests

`tvdash-core`: config round-trip with `[my_dashboard]`, `ChargeSession` serde from the My-Dashboard JSON (band `"cold"` → `Cold`).

`tvdash-widgets`:

- weather: hourly/daily parse; `forecast_hours` alignment (first hour = current hour); mph vs km/h.
- my_dashboard: snapshot with a session, with `null`, 500 / timeout → error, unknown extra fields ignored.

`tvdash` (`leaf.rs`, `bridge/info.rs`):

- `view`: Off (empty url), Idle, Charging, Done (now ≥ stop_at), Offline with a last session < 15 min (still Charging + warning) and > 15 min (Offline).
- `pct_now`: 34 % at 9:11, 3.5 min/% → 53 % at 10:20 (clamped to 85 after stop).
- `minutes_left` text: `1 h 50 m left · to 85%`, `48 m left · to 85%`, `0 m` never negative.
- `time_frac` 0 at plug-in, 1 at stop, clamped.
- Band labels; 12 h vs 24 h times.
- `weather_glyph` for each code group, day vs night.
- `InfoState.card-line`: `Light snow · Advisory` with an alert, `Light snow` without.
- `Tab::Information` from_index(7), next/prev order; Search (6) unchanged.

Per `GEMINI.md`, the user runs:

- `cargo test -j 2 -p tvdash-core`
- `cargo test -j 2 -p tvdash-widgets`
- `cargo test -j 2 -p tvdash -- --test-threads=1`
- Live, one UI at a time: `cargo run -j 2 -p tvdash --no-default-features --features ui-orbit -- --windowed --layout tv` (then `ui-classic`, `ui-ps5`)
- Final live test with default features (now Classic + PS5 + Orbit).

---

### B11. Done when

- [ ] Default build has no Blades in the picker or first-run setup; a `blades` config opens Classic.
- [ ] **Information** sits after Apps in Orbit, Classic (`Info`) and PS5, in both tab lists (Sports shown or hidden).
- [ ] Each Information page matches its board: weather block with glyph, temperature, condition, feels/wind/humidity; 8 hours with precip rings/bars; 5 days; the advisory **below the 5 days** only while an NWS alert is active.
- [ ] The Leaf block shows Charging (estimated % moving every 30 s, stop time, time left, plugged-in line, rate, source), Done (amber "Turn the charger off"), Idle, Offline and Off correctly.
- [ ] Each Home has the Information card (Classic: the Clock tile turned Information tile). It never shows the temperature, and OK / click / hover work and open Information.
- [ ] Next Game is gone from Home in all three UIs. Just Added fills the slot.
- [ ] Nothing on the Information page is focusable. Back returns Home.
- [ ] Looks right at 1080p, 1440p and 4K, in each UI's themes.

---

### B12. Open questions (defaults in bold)

| # | Question | Default |
|---|---|---|
| 1 | A toast when the charge reaches its stop time? | **No**: My-Dashboard already adds a Google Calendar reminder |
| 2 | Settings field for the My-Dashboard address? | **No**, `config.toml` only for now |
| 3 | Show the charge on the screensaver info strip too? | **No** for now |
| 4 | Use the WebSocket (`/api/ws`) instead of polling? | **No**: a 60 s poll + 30 s local recompute is enough |
| 5 | Classic tab size change (54 → 48 px) on every Classic page | **Yes**, needed for the 7th tab |

---

## Change log

| Date | Change |
|---|---|
| 2026-12-03 | Information concepts A (Twin dials), B (Sky arc), C (Section bubbles) for Orbit; **A chosen**, advisory moved below the 5 days; B and C cleared. Orbit Home card placed under the Resume area. Classic and PS5 versions designed (PS5 replaces Blades: PS5 is active on `development`). Blades turned off. Next Game removed from Home. Home cards drop the temperature (it stays with the clock); Classic's Clock tile drops time/temp too |
