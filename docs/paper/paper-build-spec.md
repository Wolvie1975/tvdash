# tvdash — Paper dashboard UI: build spec for a coding agent (2026-12-10)

**What it is:** a new dashboard UI inspired by the Android **Paper Launcher** (`com.paperlauncher`): a newsprint page in black ink on warm paper with **one red accent**, a huge condensed clock, the **weekday printed sideways** down the left edge, a ruled ink grid of boxes, square checkbox **markers** for menus, and **halftone** pictures.

Paper is a **new UI** beside Metro, PS5, Orbit, Float and Blueprint. It replaces nothing.

- **Concepts:** design canvas https://claude.ai/artifact/UvukvM4dDzbzDCyiYd5Q1F, page **Paper**. The markup of every Paper artboard is copied into [`concepts/`](concepts/) with a `.png` picture of each, and [`concepts/README.md`](concepts/README.md) says which screen each one is. Titles, scores, weather and times in the concepts are sample data.
- **Base:** `development` (currently `1b94f09`, before Metro Part A; `Classic` is still present, and `TvPlayerHud` / `TvDashboardPicker` are in their current pre-Metro locations). Branch: `feature/paper-ui`.
- Sizes are px at **1920×1080**. Scale with `TvUi.u`. For any size this spec doesn't give, **read the board's markup** (`concepts/*.dc.html`): every element is inline-styled in px at 1920×1080.

---

## 0. Decisions (all made by Jason unless marked *default*)

| Topic | Decision |
|---|---|
| Role | **New UI** (`dashboard_ui = "paper"`). Metro stays the default |
| Look | Paper `#EEE9DF`, ink `#141414`, **one red** `#D7262B`. Oswald (condensed) for titles and menus, Roboto Mono for labels and values. Pictures are **halftone** (black dots on paper) |
| Home | **Board `PaperCombo`** (A with B's clock / date / weather area and B's menu) |
| Header (every page) | **B's huge clock** `3:02` (250 px) with the date **in red** as `DEC 09` (**no weekday here**: the weekday is the sideways word on the left) and `PM · 41°F CLOUDY` under it |
| Weekday | **`WEDNESDAY` printed vertically** up the left edge, outside the grid, on every page |
| Menu | **B's square markers** in two columns of three: `HOME · APPS · INFO` / `LIBRARY · COLLECTIONS · SETTINGS`. Current = **filled red square + red bold text**. With the Sports tab on: **7 items in three columns** (`… · COLLECTIONS · SPORTS` / `SETTINGS`) |
| Focus | A **red triangle in the top-right corner** of the focused box / poster / row, plus red text or a red border on it (see boards). Buttons: red fill = primary |
| Library | **Movies is first and the default** every time Library opens |
| Collections | Ruled index with big film counts + a **3-poster stack**: front = the **Plex collection poster** (tagged `PLEX POSTER`), behind = the first 2 films; **fixed size** however many films |
| Movies | **Release year on every movie** in every list and collection row; poster grids show it in the detail box |
| Settings | **Same options as Metro and Blueprint** (§7); only the look differs |
| Startup | **P2 → P1 combo** (board `StartupP21`, §8): the weekday **slams up** like P2, then the page prints like P1 |
| Scrolling | **Vertical only**; nothing scrolls sideways |
| Hover | **Hover = focus** on every target; hover moves focus, click = OK |
| Follows / alerts | Gone app-wide (ticker spec Part B) |
| Time zone | **Central Time** everywhere (the clock, `DEC 09`, the weekday) |

---

## 1. What was checked while writing this

Checked against `development` at `4b4cc64` (v1.13.0) plus the Metro spec's Part A. Re-check anything that has moved.

| # | Fact | Where |
|---|---|---|
| R1 | `DashboardUi` after Metro: `{ #[default] Metro, Blades, Ps5, Orbit, Float }` (+ `Blueprint` if its spec has landed) with `ALL`, `as_str`, `name`, `sub`, `description`, `parse`, `next`, `label` | `crates/core/src/config.rs` |
| R2 | One Cargo feature per UI, mapped in `build.rs` to `(ENV, "shell-x", "x/shell.slint", "stubs/x.slint")` | `crates/app/Cargo.toml`, `crates/app/build.rs`, `ui/stubs/` |
| R3 | `ui/laptop.slint` mounts each shell when `Display.dashboard-ui == "x"` and picks bg + font per UI | `ui/laptop.slint` |
| R4 | `enabled_uis()` / `usable_ui()` / `dashboard_choices()` | `crates/app/src/bridge/display.rs` |
| R5 | `Skin` per UI with `logo_len` / `reveal_len`, `IntroGate` (`logo → hold → reveal → done`) | `crates/app/src/intro.rs` |
| R6 | `tile_rects()` dispatches per UI; `open_settings_display_focused_on_picker` picks the Dashboard UI row per UI | `crates/app/src/tv_nav.rs` |
| R7 | `ui/float/` is the model per-screen file set; `src/float/frost.rs` shows how to pre-process backdrop images off the UI thread and cache them in `ImageCache` next to the original | `crates/app/ui/float/`, `crates/app/src/float/frost.rs` |
| R8 | Shared pieces every shell mounts: `TvPlayerHud`, `TvDashboardPicker` (both in `ui/shared/` after Metro), `QuickSwitchPicker`, `ClockFacePicker`, `TickerBar`, `ClockScreensaver`, Sleep warning | `ui/shared/` |
| R9 | Fonts live in `assets/fonts/`, imported from the theme file; variable `.ttf`s work (`Manrope.ttf`) | `ui/float/theme.slint` |
| R10 | `SportsSettings.tab-visible` shows the Sports tab | `ui/state.slint` |

### 1.1 Find these first

Answer each row, write the answer into this table, and commit it with the first change. If an answer breaks an assumption here, **stop and report**.

| # | Question | Where to look | Answer |
|---|---|---|---|
| F1 | Where the clock text, the date and the weekday come from (so `DEC 09` and `WEDNESDAY` use the same CT clock and the Time format setting) | `rg -n "clock-hh\|date-text\|weekday" crates/app/src` | `crates/app/src/clock.rs`: `clock_text(now_local(), format)` sets `Dash.clock-hh`, `clock-mm`, `clock-ampm`, `weekday` (`%A`), `date-text` (`%B %-d`). Paper needs `DEC 09` (`%b %d` uppercased) and uppercased `weekday`, driven from the same `clock.rs` tick. |
| F2 | Does Slint 1.18 render Oswald's tight letter-spacing (`letter-spacing: -2px`) and `transform-rotation: -90deg` on a 150 px `Text` without clipping? (5-line test) | Slint docs + test | Slint 1.18 supports `letter-spacing` and `transform-rotation: -90deg` (rotates around center); must size/position the rotated `Text` box explicitly and verify visually in Task 3. |
| F3 | How the Plex collection poster (`thumb`) and each collection's first two films reach the UI | `rg -n "thumb" crates/app/src/bridge/library.rs` | `bridge/library.rs` puts Plex collection `poster` on `CollectionCardData` (`Library.collections`) and `CollectionPageState`. `CollectionCardData` does not yet carry the first 2 film posters (only `CollectionDetail` has items), so Task 7 will extend `CollectionSummary`/`CollectionCardData` or look up the first 2 item posters for the 3-poster stack. |
| F4 | Where Metro's spec put the shared HUD and picker | `git log --oneline -- crates/app/ui/shared` | Metro has not landed yet on `development` (`1b94f09`). `ui/shared/` currently holds `car_dash.slint`, `clock_face_picker.slint`, `clock_screensaver.slint`, `quick_switch_picker.slint`, `sleep.slint`, `ticker_bar.slint`, `ticker_settings.slint`, `up_next_card.slint`, `weather_card.slint`, `weather_warning.slint`. |

---

## Ground rules

- Follow **`GEMINI.md`**: never run `cargo` yourself; hand test/build commands to Jason (`-j 2`, one crate at a time, lightest first). Dev loop: `--no-default-features --features ui-paper`. Final live test with default features.
- One commit per task (§10), in order. No refactors or `cargo fmt` outside touched lines.
- **Bind the same globals as the other UIs** (`HomeState`, `AppsPage`, `InfoState`, `Library`, `LibraryLanding`, `Browse`, `ShowPageState`, `MoviePageState`, `CollectionPageState`, `Scoreboard`, `Sports`, `Watch`, `SleepState`, `Display`, `TickerState` …). **Nothing is computed per UI** except the halftone images (§4.5).
- **Slint 1.18 limits:** no blur or CSS filters (halftone is pre-rendered in Rust); no 3D; no shaders; no dashed borders or clip-path; `clip` only on rects. Fine: `Path` (the focus triangle), `transform-rotation` on `Text` (the weekday, rotated titles), gradients, opacity, scale, `animate`.

---

# Part A — Plumbing (a new Dashboard UI)

## 2. `DashboardUi::Paper`

```rust
// crates/core/src/config.rs
pub enum DashboardUi { #[default] Metro, Blades, Ps5, Orbit, Float, /* Blueprint, */ Paper }
// ALL: add Paper last
// as_str: "paper"   name: "Paper"   sub: "Newsprint · big clock · markers"
// description: "Black ink on warm paper, one red, a huge clock and the day printed down the side."
// parse: "paper" => Self::Paper
// next: (last before Paper) => Paper, Paper => Metro
// label: "Paper · newsprint · markers"
```

Tests: `parse("paper")`, TOML round-trip, `next()` cycles every variant, and `rg -n 'DashboardUi::|Skin::' crates/` shows no non-exhaustive match.

## 3. Features, build, wiring

| File | Change |
|---|---|
| `crates/app/Cargo.toml` | `ui-paper = []`; add to `default` |
| `crates/app/build.rs` | `("UI_PAPER","shell-paper","paper/shell.slint","stubs/paper.slint")` |
| `ui/stubs/paper.slint` | `export component PaperShell inherits Rectangle { }` |
| `ui/laptop.slint` | `import { PaperShell } from "@shell-paper";` · mount when `"paper"` · bg `#EEE9DF`, font `PaperTheme.mono` |
| `bridge/display.rs` | `DashboardUi::Paper => cfg!(feature = "ui-paper")` |
| `src/intro.rs` | `Skin::Paper` (§8) |
| `src/tv_nav.rs` | `if ui == "paper" { return paper_tile_rects(laptop, page); }`; picker row index for Paper (`0`, the Dashboard UI row) |
| Settings pickers (all UIs) + first-run "Pick your dashboard" | one more card: **Paper** · `Newsprint · big clock · markers` |
| `GEMINI.md`, `docs/status.md` | default features list |

---

# Part B — Paper UI

## 4. Foundation

### 4.1 Tokens (`ui/paper/theme.slint`, `export global PaperTheme`)

| Token | Value | Use |
|---|---|---|
| `paper` | `#EEE9DF` | Background |
| `ink` | `#141414` | Text, rules, grid lines, filled bars |
| `red` | `#D7262B` | The **only** colour: date, current menu item, focus triangle, primary buttons, live, up next, advisory |
| `grey` | `#141414` at 55% (`#1414148C`) | Watched rows, finals, secondary numbers |
| `label` | `ink` | Mono labels (tracking does the work, not colour) |
| `rule` | 3 px `ink` (grid), 2 px `ink` (row rules inside boxes) | The ruled ink grid |

**Corners:** 0. **Shadows:** none.

**Fonts:** **Oswald** 400 / 500 / 600 / 700 (titles, menus, clock; OFL) and **Roboto Mono** 400 / 500 (labels, values; Apache 2.0). Bundle `assets/fonts/Oswald.ttf` and `RobotoMono.ttf` (variable) + their licences.

### 4.2 Type scale

| Role | Font / size / weight |
|---|---|
| Clock `3:02` | Oswald **250 / 700**, letter-spacing −6, line-height 0.85 |
| Date `DEC 09` | Oswald 84 / 700, `red` |
| Under the date `PM · 41°F CLOUDY` | Roboto Mono 18, 2 px tracking |
| Weekday `WEDNESDAY` | Oswald ~150 / 700, rotated **−90°**, `ink`, bottom-aligned with the grid's bottom |
| Menu item | Oswald 44 / 400 (current: 600, `red`); 18 px square marker (2 px `ink` border; current = filled `red`) |
| Box label (`UP NEXT`, `VIEW`, `SHELF`, `WEATHER · NOW`) | Roboto Mono 15, 4 px tracking, upper case |
| Headline (`SLOW HORSES`, `DUNE: PART TWO`, `ALIEN`) | Oswald 84–150 / 700, upper case, line-height 0.9 |
| Row title | Oswald 28–34 / 600, upper case |
| Row meta | Roboto Mono 13–14, 1 px tracking |
| Big numbers (list numbers, counts, scores, temps) | Oswald 44–64 / 600–700 |
| Body (summaries) | Oswald 26 / 300 |
| Buttons | Oswald 26 / 600, 2 px tracking, upper case |

### 4.3 Shell (`ui/paper/shell.slint`)

| Element | Spec |
|---|---|
| Weekday | `WEDNESDAY` (today, CT) rotated up the left edge at x ~60–160, with a **3 px vertical rule** at x 188 from y 48 to y 1030 |
| Grid | The page is one big box x 216 → 1870, y 48 → 1030 with **3 px `ink` lines**. The header row is y 48 → 288; a vertical line at x 1043 splits **clock / date** (left) from the **menu** (right). Pages divide the area below with more 3 px lines (see each board) |
| Clock box | `3:02` + `DEC 09` + `PM · 41°F CLOUDY` (12-hour standard; `PM ·` omitted in 24-hour; if weather is unavailable, show `PM` or blank in 24-hour) |
| Menu box | §0 Menu. Markers are 18 px squares at x 1075 / 1254 (/ 1552 for the third column) |
| Sub-pages | A small **paper tab** at the top-left of the art band: `‹ LIBRARY · MOVIES` (Roboto Mono 15, 4 px tracking, `paper` fill, 1 px `ink` border). The menu keeps the parent current |
| Focus | Page default first. ↑ from a page's top box → the menu (← → ↑ ↓ moves between markers; OK or a 400 ms rest opens that section). ↓ from the menu → page default. Back on a tab page → Home; on Home → the menu. Back on a sub-page → where you came from |
| Always mounted | `TvPlayerHud`, `TvDashboardPicker`, `QuickSwitchPicker`, `ClockFacePicker`, `TickerBar`, `ClockScreensaver` (when `TvUi.ambient`), Sleep warning |

### 4.4 Components (`ui/paper/*.slint`)

| Component | Spec |
|---|---|
| `PaperMarker` | 18 px square + label; checked = `red` fill (current section / view / shelf / league), focused = `red` text + bold |
| `PaperCorner` | The focus mark: a **red right triangle** 46 × 46 in the **top-right corner** of the focused box / poster / panel (`Path`: `M 0 0 L 46 0 L 46 46 Z`). Shown on the element that has focus (and on the "current" panel where the board shows it) |
| `PaperButton` | h 60, padding 0 30, Oswald 26 / 600 upper case. Primary = `red` fill, `paper` text. Secondary = 3 px `ink` border. Focus = `PaperCorner` (small, 20 × 20) + `red` border |
| `PaperRow` | Ruled row: 2 px `ink` rule under it; optional big number on the left (Oswald 44–64); title + mono meta; a square marker on the right (empty / grey-filled watched / red-filled current) |
| `PaperBar` | Progress / charge bar: 3 px `ink` border, `ink` fill (Leaf: 10 segments with 4 px gaps) |
| `PaperPoster` | Halftone poster (§4.5), 3 px `ink` border, title under it (Oswald 22 / 600). Focus = `red` border + `PaperCorner` |
| `PaperArtBand` | Full-width halftone backdrop band (y 288 → 620 on Movie / Show) with the headline **overlapping its bottom edge** on a `paper` patch, a `red` info tag top-right (`NEW · 4K HDR10 · ATMOS`) |
| `SlotList` | Shared fixed-slot vertical list (focus stays in view, hold-↓ accelerates) |

### 4.5 Halftone art (pre-rendered in Rust)

Every poster, still and backdrop is shown as **black-on-paper halftone** (round dots on a 6 px grid for posters/bands, and a finer 2–3 px dot pitch for small thumbnails like 34 × 50 list thumbs and 44 × 44 cast circles; dot size from luminance; a light-to-dark left-to-right falloff on bands as on the boards). **Pre-render in Rust** when the image is decoded, off the UI thread, like `src/float/frost.rs`: greyscale → dot screen into a `SharedPixelBuffer` with `paper` as the background; cache under `key + "#ht"` in `ImageCache`, evicted with the original. Render at the size it's shown (poster ~180 × 270, band 1650 × 330) so the dots stay crisp. No per-frame work. Brand colours on Apps are **not** used (Paper is black ink only; see §6.1).

---

## 5. Home (board `PaperCombo`)

Below the header the page is divided by 3 px lines into:

| Box | Spec |
|---|---|
| **Now showing** (x 216 → 1320, y 288 → 776) | Halftone still band (y 288 → 605) with `PaperCorner`; under it `NOW SHOWING · PLEX` (`red` mono), **`SLOW HORSES`** Oswald 84 / 700, `S4 · E3 · HELLO GOODBYE · 32 MIN LEFT`; **RESUME** (primary, focused) · **FROM START** right-aligned |
| **Up next** (x 1320 → 1870) | `UP NEXT` label + 4 ruled rows: number `1`–`4` (Oswald 44 / 300) + title (Oswald 34 / 600) + `S3 · E6 · 18 MIN LEFT` |
| **Information** (x 216 → 768, y 776 → 1030) | `INFORMATION` label, `RAIN AFTER 9 PM` Oswald 44 / 600 (the condition line; **never the temperature**, it's in the header), `LEAF · CHARGING → 6:30 AM · 68%` + `PaperBar`. Leaf line hidden when off / idle / offline. OK → Info |
| **Just added** (x 768 → 1043) | `JUST ADDED` (`red` label), title Oswald 44 / 700 at the bottom. OK → its page |
| **Apps** (x 1043 → 1595) | `APPS` label + **ruled rows in two columns of four** (`YOUTUBE TV ↗`, `NETFLIX ↗` …), Oswald 26 / 600 black, no brand colours. These are the recent apps from `HomeState.apps-bar` **without** its All apps slot (7 today; an 8th if the bar model offers one, else the cell stays empty). **ALL APPS** lives in the Actions box |
| **Actions** (x 1595 → 1870) | **SEARCH · SCREENSAVER · SLEEP · ALL APPS** with line icons (magnifier, monitor, moon, grid) |

What's On idle: the band shows a plain paper box with the idle text instead of a still, and the `RESUME` / `FROM START` buttons are hidden (default focus moves to Up Next / Information).

Focus: **RESUME** default · → FROM START → up next rows · ↓ from Now showing → Information → Just added → Apps (↑ ↓ ← → in the two columns) → Actions. OK on an app launches + `push_recent`.

## 6. Pages

### 6.1 Apps (board `PaperApps`)

| Box | Spec |
|---|---|
| `ALL APPS · A–Z` (x 248 → 1288) | `10 APPS` right; **two columns** (500 wide, gap 44) of ruled rows h 133, five per column: name Oswald 54 / 700 + mono meta (`STREAMING · 3 DAYS AGO`), an 18 px square marker right. **Black ink only — no brand colours, no letters**. More than 10 apps → rows scroll ↑ ↓ |
| `LAST PLAYED · 2 H AGO` (x 1320 → 1870) | `red` label + `PaperCorner`; a **halftone grey block** 490 × 428 (a flat grey run through the halftone screen; apps have no art), `NETFLIX` Oswald ~100 / 700 under it, `OPENS FULL SCREEN ON THE TV. / BACK RETURNS TO TVDASH.`, **OPEN** (primary) |

The focused row turns `red` (title, meta and a filled `red` marker) and updates the right-hand detail panel to show that app (`LAST PLAYED · <TIME>` or `SELECTED · <CATEGORY>`, plus `OPEN`). Focus: the list; OK opens + `push_recent`.

### 6.2 Information (board `PaperInfo`)

| Box | Spec |
|---|---|
| `WEATHER · NOW` (x 216 → 1043, y 288 → 858) | `41°` Oswald ~220 / 700; `CLOUDY` Oswald 50 / 700; `FEELS 35° · HI 46 · LO 33`, `WIND N 12 · SUNSET 4:58` (mono). At the bottom a ruled **8-hour strip**: `4 PM` / `41°` cells with 2 px dividers, `RAIN` in `red` under rainy hours |
| `LEAF · CHARGING · LEVEL 2` (x 1043 → 1870) | `PaperCorner` (focused box); `68%` Oswald ~210 / 700; `≈ 102 MI` Oswald 54 / 600 + `6.6 KW · STOPS 6:30 AM` + `LAST CHECK 2:51 PM`; a **10-segment** `PaperBar` (770 × 46); **CHECK NOW** (primary; the only focusable thing on the page) |
| 5 days (y 858 → 1030) | Five boxes: `THU`, `44°` Oswald 54 / 700 + `/ 31°` 34 / 400, `RAIN AM` |
| **Advisory** (x 1320 → 1870) | `red` fill, `paper` text: `ADVISORY · 9 PM – 6 AM`, `WINTER WEATHER` Oswald 44 / 700, `SLICK ROADS OVERNIGHT`. When there's no alert, the five day boxes widen to fill the row |

Leaf states follow the Information spec; Back → Home.

### 6.3 Library (boards `PaperLibrary`, `PaperLibraryTV`)

| Box | Spec |
|---|---|
| Left (x 216 → 492) | `VIEW`: **MOVIES · TV SERIES · BROWSE ALL A–Z** markers (**Movies checked every time Library opens**). `SHELF`: **CONTINUE · RECENTLY ADDED · RELEASED** (TV: **CONTINUE · START WATCHING · RELEASED**). At the bottom, after a rule: `● WATCHING NOW` (only when something is playing) |
| Grid (x 492 → 1320) | `MOVIES · RECENTLY ADDED` + `8 OF 40 · ↑↓`; `PaperPoster` **178 × 268, 4 across**, gap 20 / 46, 2 rows visible; rows scroll ↑ ↓. TV **Start watching**: 2 × 3 **landscape halftone prints** with big numbers `1`–`6` (Oswald 44 / 700; the focused one `red`) and `2 SEASONS` captions |
| Detail (x 1320 → 1870) | `NEW · ADDED TODAY` (`red` mono); title Oswald 84 / 700 (2 lines); `2024 · 2 H 46 M · PG-13 · 4K HDR10`; 3-line summary (Oswald 26 / 300); ruled `FILED IN · DUNE COLLECTION · 2 FILMS ↗` (OK → collection; hidden when none); **PLAY · TRAILER · ···** at the bottom (TV: **PLAY S1 E1 · SEASONS · ···**) |

Focus: first poster · ← from the grid → SHELF / VIEW markers · → from the right column → detail buttons · OK on a movie → Movie page; on a show → Show page.

### 6.4 Browse all (boards `PaperBrowse`, `PaperBrowseTV`)

| Box | Spec |
|---|---|
| Left (x 216 → 530) | `‹ BACK TO LIBRARY` tab; `BROWSING` **MOVIES / TV SERIES** markers; `A–Z` key: a 4-wide grid of 42 × 42 boxes (`ALL · # · A … Z`, Roboto Mono 15), current = `red` fill |
| Letter (x 530 → 660) | A **giant red letter** `D` (Oswald ~200 / 700) with `74 MOVIES · A–Z` and `ROWS 1–6 OF 37 · ↑↓` under it |
| List (x 660 → 1870) | **Two columns** of ruled rows h 58: 34 × 50 halftone thumb + title Oswald 26 / 600 + `1993 · 1 H 42 M` (TV: `4 SEASONS · 36 EPISODES`) + square marker right. Focused row = `red` title + `red` filled marker |
| Data | **All = 10 random titles in A–Z order**; a letter = every title under it |

Focus: list by default · ← from the left column → A–Z key (OK reloads, debounce 300 ms) · Back → Library.

### 6.5 Movie page (board `PaperMovie`)

| Box | Spec |
|---|---|
| Art band (y 288 → 620) | `PaperArtBand`: the movie's halftone backdrop, tab `‹ LIBRARY · MOVIES`, `red` tag `NEW · 4K HDR10 · ATMOS` top-right, headline **`DUNE: PART TWO`** Oswald ~150 / 700 on a `paper` patch overlapping the band's bottom-left (one line; shrink to fit, never wrap past 2 lines) |
| Left (x 216 → 1043, y 620 → 1030) | `PaperCorner`; `2024 · 2 H 46 M · PG-13 · SCI-FI · ADVENTURE` (mono); 2-line summary (Oswald 30 / 300); progress `PaperBar` (772 × 22) with `1 H 20 M WATCHED` / `1 H 26 M LEFT · ENDS 4:28 PM`; **RESUME** (primary) · **FROM START · TRAILER · ···**; ruled `FILED IN · DUNE COLLECTION · 2 FILMS ↗` (hidden when none) |
| Right (x 1043 → 1870) | Markers **CAST & CREW / TRAILER & EXTRAS · 6**; crew line `DIRECTED · D. VILLENEUVE  MUSIC · HANS ZIMMER  STUDIO · LEGENDARY`; cast in **two columns** of ruled rows h 70: 44 px halftone circle (Plex photo, else initials) + name Oswald 26 / 600 + `AS PAUL`; scroll ↑ ↓. Trailers & extras: ruled rows with a halftone 16:9 thumb + title + length; OK plays in mpv |

Focus: **RESUME** default · → across buttons · ↓ to FILED IN · → into the right box (markers, then the list).

### 6.6 Show page (board `PaperShow`)

| Box | Spec |
|---|---|
| Art band | As Movie: tab `‹ LIBRARY · TV SERIES`, `red` tag `2022 – 2025 · TV-MA · 2 SEASONS`, headline `SEVERANCE` |
| Left (x 216 → 768) | `SEASONS`: markers `SEASON 1 · ✓ 9 EP` / `SEASON 2 · 3 / 10` (current checked, `red`); scroll ↑ ↓ if many. After a rule: `UP NEXT · 22 MIN LEFT` (`red`), `S2 · E4 · WOE'S HOLLOW` Oswald 40 / 700, `PaperBar`, **RESUME** (primary) · **EXTRAS · 4** |
| Episodes (x 768 → 1870) | `SEASON 2 · 10 EPISODES` + `3 WATCHED` right; **two columns** of ruled rows h 68: number Oswald 44 / 700 + title Oswald 28 / 600 + meta (`✓ WATCHED · 54 MIN` in `grey`, `UP NEXT · 22 MIN LEFT` in `red`, `47 MIN`) + marker (grey-filled watched, `red` up next, empty) |

Opens on the season with the next episode. Focus: **RESUME** default · → into the episodes (lands on the next one) · ← from the first column → SEASONS (↑ ↓ changes season; episodes reload) · OK on an episode plays it.

### 6.7 Collections (board `PaperCollections`)

| Box | Spec |
|---|---|
| Index (x 216 → 1320) | `COLLECTIONS · A–Z` + `42 · ROWS 1–6 OF 21 · ↑↓`; **two columns** of ruled rows h 111: **big film count** (Oswald 64 / 700) + name Oswald 34 / 600 + `1979 – 2024 · 3 OF 8` (or `✓ ALL`) + marker. Focused = `red` count, name and filled marker |
| Detail (x 1320 → 1870) | `PaperCorner`; `COLLECTION · 8 FILMS` (`red` mono); the **3-poster stack**: back two = the collection's **first 2 films** (halftone, offset +75 / +150 px right, −22 / −44 px up), front = the **Plex collection poster** (`thumb`, halftone) 170 × 255 with a `red` border and a `red` `PLEX POSTER` tag. **Fixed size for every collection** (1 film: front only; 2: one behind). Caption `FRONT · COLLECTION POSTER (PLEX) · BEHIND · FIRST 2 FILMS`; name Oswald 100 / 700; `1979 – 2024 · 3 OF 8 WATCHED`, `NEXT · ALIEN³ (1992)`; **OPEN COLLECTION** (primary) |
| Order | **A–Z** (matching `COLLECTIONS · A–Z`) |

Focus: index; the detail follows focus; OK → Collection page.

### 6.8 Collection page (board `PaperCollection`)

| Box | Spec |
|---|---|
| Left (x 216 → 768) | `PaperCorner`; `‹ COLLECTIONS` tab; the Plex collection poster (halftone) 200 × 300 with a `red` `PLEX POSTER` tag; beside its bottom `ALIEN` Oswald ~110 / 700 + `COLLECTION` (mono); a rule; `8 FILMS · 1979 – 2024 · 3 WATCHED`, `UP NEXT · ALIEN³ (1992)` (`red`); at the bottom **PLAY NEXT** (primary) · **PLAY ALL IN ORDER** |
| Timeline (x 800 → 1840) | `BY DECADE · OLDEST FIRST` + `8 FILMS ↑↓` + `···` button on the right (opens a ruled Paper overlay with square markers for `set-order` and `set-hide-watched`). A **decade gutter**: `1970s`, `1980s` … (Oswald 54 / 700) in a left gutter (w 175), each decade's films ruled to its right (3 px rule between decades, 1 px between films of one decade): title Oswald 34 / 600 + `1979 · 1 H 57 M · ✓` right + marker. Watched rows `grey` with a grey-filled marker; up next `red` with a `red` marker and `UP NEXT`. **A–Z = no gutter**, one ruled list. Every row shows the **year** |
| Order | Chronological (`BY DECADE · OLDEST FIRST`) by default; `set-order` + `set-hide-watched` via `···` |

Opens focused on the first unwatched film. Focus: timeline; ← → PLAY NEXT; OK plays (resume if part-watched); Back → Collections.

### 6.9 Sports (board `PaperSports`)

Menu becomes 7 items (§0). Shown only when `SportsSettings.tab-visible`.

| Box | Spec |
|---|---|
| Left (x 216 → 492) | `VIEW`: **SCOREBOARD / COMPETITIONS** markers; `LEAGUE`: **ALL · UCL · NBA · NHL · NCAAB · NFL** (leagues with games, A–Z); footnote `TIMES IN CT` |
| Columns (x 492 → 1870, 3 columns with 3 px dividers) | **LIVE · 3** (`red` Oswald 44 / 700), **TONIGHT**, **FINAL**. Each game: league (mono, full name `CHAMPIONS LEAGUE`) + clock `● 67'` in `red` / start time / `FT`, then two team rows Oswald 30 / 600 with scores right (Oswald 54 / 700). Finals in `grey`. Ruled between games. Focused game = `PaperCorner` |
| Competitions | The school schedule (`Sports` global) in the same three columns: **NEXT · UPCOMING · RESULTS** (date/time, `VS / AT OPPONENT`, HOME/AWAY, TV) with link buttons (STREAM · LIVE STATS · AUDIO · DETAILS — only those with URLs) under the focused event |

Empty columns are hidden and the others widen. Focus: first live game (else first tonight) · ← → between columns · ← from the first column → LEAGUE / VIEW · OK opens the game (`Scoreboard.open-url`, as the other UIs).

### 6.10 Search (no board; build in the Paper style)

Below the header: a box with `SEARCH` label, a 3 px-ruled field (Oswald 54 / 600 text, `red` caret), and two columns of ruled result rows `MOVIES` / `TV SERIES` (title + year). Same `Watch` search bindings as `ui/orbit/search.slint`. OK → Movie / Show page.

---

## 7. Settings (board `PaperSettings`)

**The option list is identical in Metro, Blueprint and Paper.** The board shows Display; every other section keeps today's rows (Float's `settings.slint` is the reference), drawn as ruled Paper rows.

| Box | Spec |
|---|---|
| Sections (x 216 → 768) | `SETTINGS` label; markers with mono sub-lines: **DISPLAY** `7 OPTIONS` · **ACCOUNTS** `PLEX · LEAF · WEATHER · MYNEWSFEED` · **STREAMING SITES** `10 APPS` · **SPORTS & TICKER** `SPORTS TAB OFF · TICKER ON` · **SERVER** `2 LIBRARIES · IDLE` · **DIAGNOSTICS** `LOGS · RUN SETUP AGAIN` · **WHAT'S NEW** `V1.13.0`. Current = `red` checked. At the bottom in its own ruled box: **QUIT TVDASH** `STOPS PLAYBACK · CLOSES BRAVE · ASKS FIRST` |
| Content (x 768 → 1870) | Headline `DISPLAY` Oswald 54 / 700 `red` + `7 OPTIONS` right; ruled rows h 90: name Oswald 34 / 600 + hint (mono 13), value right (Oswald 30 / 600) + control: `›` picker, `⇄` cycle, or a toggle box 44 × 34 (`ink` fill with `ON` in `paper` mono when on; 3 px `ink` border with `OFF` when off) |
| Keys | `display`, `accounts`, `sites`, `sports`, `server`, `diagnostics`, `changelog` |

**Display (the 7 options, in this order):** **DASHBOARD UI** `PAPER ›` (`OPENS "CHOOSE A DASHBOARD"`) · **THEME** `DARK ⇄` (`LIGHT · DARK · FOLLOW TIME OF DAY`) · **TIME FORMAT** `12-HOUR ⇄` · **SCREENSAVER CLOCK FACE** `CAR DASH ›` · **SLEEP WARNING** `ON` (toggle) · **STARTUP ANIMATION** `ON` (toggle) (OK also offers **PREVIEW**) · **DISPLAY LAYOUT** `AUTO · TV ONLY ⇄`. The focused row = `red` name + value + `PaperCorner`.

Other sections hold today's rows, including Accounts (Plex, Leaf, **Weather** location + units, MyNewsFeed), Streaming sites (list, **Add streaming site**, **Clear recent apps**), Sports & Ticker (**Show Sports tab**, the shared `TickerSettingsPane`), Server, Diagnostics (logs, **Run setup again**), What's new. No follows / alerts rows.

**Theme in Paper (*default*, §9 Q1):** Paper has one look. The Theme row still sets the shared theme (setup, pickers, other UIs) and shows its value; Paper itself doesn't change.

**Quit:** OK on QUIT TVDASH replaces the content box with `QUIT TVDASH?` (Oswald 84 / 700), the what-stops line, **CANCEL** (secondary, focused first) · **QUIT** (primary `red`). Back = Cancel. Existing `request_quit` path.

---

## 8. Startup animation — P2 → P1 (board `StartupP21`)

`Skin::Paper` on the existing `IntroGate`. The finished Home is the end frame; the animation brings Home's own elements in.

| Stage | Time | What moves |
|---|---|---|
| Slam | 0.15 → 0.7 s | `WEDNESDAY` **slams up** from below the screen: `y` +1080 → −24 (at 70%) → 0, ease `cubic-bezier(.2,.8,.2,1)` |
| Rules print | 0.75 → 2.2 s | The grid prints line by line: verticals grow top → bottom (`height` 0 → full, 0.35 s each) and horizontals left → right (`width`, 0.35 s), staggered 0.1 s: weekday rule → outer box → header split → body lines |
| Hold | to 2.1 s, then only while Home data isn't ready (max `startup.max_hold_secs`) | The printed grid stays |
| Clock stamp | 2.1 → 2.45 s | `3:02` stamps in: scale 1.6 → 0.97 → 1, opacity 0 → 1 |
| Date stamp | 2.35 → 2.7 s | `DEC 09` stamps in the same way |
| Halftone | 2.55 → 3.25 s | The Now showing still appears in **6 steps** of opacity (a `Timer` sets `step` 0…6 every ~117 ms; `opacity: step / 6`) — Slint has no `steps()` easing |
| Text in | 2.65 → 3.4 s | Menu, labels, titles, buttons fade in (0.4 s, staggered 0.08 s) |
| Corners | 3.15 → 3.45 s | The `red` corner marks stamp in |

```rust
// src/intro.rs
Skin::Paper => (Duration::from_millis(2100), Duration::from_millis(1450)), // logo_len (slam + rules), reveal_len (stamps + halftone + text)
```

- Movement is `y`, `width` / `height`, `opacity` and `scale` only.
- Settings › Startup animation **Off** goes straight to Home; **PREVIEW** replays it.

---

## 9. Open questions

| # | Question | Default |
|---|---|---|
| 1 | Theme row in Paper | **Shared setting, Paper look unchanged** (one look) |
| 2 | Brand colours anywhere in Paper | **None.** Apps are black ink; the only colour is the one red |
| 3 | Very long titles in the art-band headline | Shrink to fit one line down to 96 px, then wrap to 2 lines; never cover the info tag |
| 4 | Menu with Sports on | 7 items in three columns (as on the Sports board) |

---

## 10. Task list

1. **Find-first table** (§1.1), committed.
2. **Plumbing** (§2–§3): `DashboardUi::Paper` + tests · `ui-paper` feature + stub · build.rs · laptop.slint · `enabled_uis()` · pickers + first-run card · `Skin::Paper` · `paper_tile_rects()` skeleton.
3. **Foundation** (§4): tokens, fonts, shell (weekday, grid, clock box, menu), components, halftone pre-render.
4. **Home** (§5).
5. **Apps, Information** (§6.1–6.2).
6. **Library, Browse all, Movie, Show** (§6.3–6.6).
7. **Collections, Collection page** (§6.7–6.8).
8. **Sports, Search** (§6.9–6.10).
9. **Settings + Quit** (§7).
10. **Startup** (§8).
11. **Polish & release:** focus map for every page, hover = focus on every target, hold-arrow test on every list and grid, 1080p / 1440p / 4K (halftone crisp, 3 px rules stay whole pixels), toasts / Sleep warning / Up Next modal / ticker readable over every page; tests lightest first (`cargo test -j 2 -p tvdash-core`, `cargo test -j 2 -p tvdash-widgets`, `cargo test -j 2 -p tvdash -- --test-threads=1`); live test `cargo run -j 2 -p tvdash --no-default-features --features ui-paper -- --windowed --layout tv`, then default features; **minor** version bump in `Cargo.toml`, `CHANGELOG.md`, `docs/fedora.md`, `docs/ubuntu.md`, `docs/fedora-install.txt`, `docs/status.md`, `releases/README.md`. Jason runs the release build and RPM (`GEMINI.md`). Don't run cargo yourself; give Jason the commands.

## 11. Done when

- [ ] Settings › Display (and first-run setup) offers Paper from every UI; the choice survives a restart.
- [ ] Every tab and sub-page opens in the Paper look; nothing falls back to another UI.
- [ ] The header shows the big clock, `DEC 09` in red and no weekday; `WEDNESDAY` (today, CT) runs up the left edge on every page.
- [ ] The menu uses square markers, current in red; with Sports on it shows 7 items in three columns.
- [ ] Library opens on Movies; every movie row shows its year; Collections show the fixed-size 3-poster stack with the Plex poster in front.
- [ ] All pictures are halftone, pre-rendered once (no per-frame work).
- [ ] Settings has the same options as Metro and Blueprint.
- [ ] Every hoverable element shows its focus look on hover; hover + click behaves like focus + OK; nothing scrolls sideways.
- [ ] The P2 → P1 intro plays with the §8 timings, holds only while loading, and PREVIEW replays it.
- [ ] Looks right at 1080p, 1440p and 4K; works by remote alone.

---

## Change log

| Date | Change |
|---|---|
| 2026-12-10 | Spec created from the Paper canvas page: new UI, Home A + B's clock / date / menu, DEC 09 in red with the weekday sideways, markers, halftone art, 3-poster stack with the Plex poster, same Settings options as Metro and Blueprint, P2 → P1 intro |
