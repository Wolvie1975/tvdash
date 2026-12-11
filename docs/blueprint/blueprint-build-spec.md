# tvdash — Blueprint dashboard UI: build spec for a coding agent (2026-12-10)

**What it is:** a new dashboard UI drawn like an **architectural drawing set**: blueprint blue with a drafting grid, white line-work, numbered **sheet tabs** across the top, and every list drawn as a **register / schedule table** with reference numbers (`D-01`, `K-01`, `S-01.1`). Detail panels are labelled like drawing callouts (`DETAIL 1 · NOW SHOWING`), progress is drawn as **dimension lines**, and the clock sits in a **title block**.

Blueprint is a **new UI** beside Metro, PS5, Orbit and Float. It replaces nothing.

**Blueprint is the controller-first UI** (2026-12-11). Its drawing conventions double as controller prompts: split-circle **section markers** carry the button that triggers an action, **LB / RB** sit at the ends of the sheet tabs, **LT / RT** label the ends of the progress dimension line, and Home's title block holds a **controller legend** and a **key plan** showing where focus is. It still works fully by remote, mouse and keyboard (§4.7).

- **Controller Home:** design canvas https://claude.ai/artifact/AeQhsgHGaofVKz7RKPbgKr, board **A · Blueprint (controller) — Home**, copied here as [`concepts/BlueprintControllerHome.dc.html`](concepts/BlueprintControllerHome.dc.html). It **replaces the original `Blueprint` board** for Home (§5). All other screens keep their original boards plus the §4.7 rules.
- **Depends on:** the controller spec [`../tvdash-gamepad-support.md`](../tvdash-gamepad-support.md). Blueprint needs it for the pad itself, the `PageUp` / `PageDown` tab keys and the pad-kind / secondary-button additions in §4.7.
- **Concepts:** design canvas https://claude.ai/artifact/UvukvM4dDzbzDCyiYd5Q1F, page **Blueprint**. The markup of every Blueprint artboard is copied into [`concepts/`](concepts/) with a `.png` picture of each, and [`concepts/README.md`](concepts/README.md) says which screen each one is. Titles, scores, weather and times in the concepts are sample data.
- **Base:** `development` **after the Metro spec has landed** ([`../metro/metro-build-spec.md`](../metro/metro-build-spec.md) Part A: Classic removed, shared HUD and picker in `ui/shared/`, `DashboardUi::Metro`). Branch: `feature/blueprint-ui`.
- Sizes are px at **1920×1080**. Scale with `TvUi.u`. For any size this spec doesn't give, **read the board's markup** (`concepts/*.dc.html`): every element is inline-styled in px at 1920×1080.

---

## 0. Decisions (all made by Jason unless marked *default*)

| Topic | Decision |
|---|---|
| Role | **New UI** (`dashboard_ui = "blueprint"`). Metro stays the default |
| Look | Blueprint blue `#17457E` with a drafting grid (120 px major, 24 px minor), white ink. Archivo Narrow for titles, IBM Plex Mono for everything else. Upper case labels with wide tracking |
| Frame | Every screen sits inside a **2 px border inset 40 px**, with a **1 px outline 6 px outside it** (the sheet edge) |
| Navigation | **Sheet tabs** top-right: `01 HOME · 02 APPS · 03 INFO · 04 LIBRARY · 05 COLLECTIONS · 06 SETTINGS`; with the Sports tab on, `06 SPORTS · 07 SETTINGS`. Current tab = filled white with blue text |
| Focus | **Rows and list items: filled white with blue ink.** **Buttons and tiles: a dashed 2 px outline 6 px outside**, as on the boards |
| Lists | **Registers** (tables with REF / TITLE / … columns). **Browse all is a register with a detail callout**, deliberately not a poster grid ("it looks like a reskinned version of E" was fixed this way) |
| Library | **Movies is first and the default** every time Library opens |
| Collections | Register + a **3-poster stack**: front = the **Plex collection poster** (tagged `PLEX POSTER`), behind = the first 2 films. The stack is a **fixed size** however many films the collection has; the count is a dimension line (`8 FILMS`) |
| Movies | **Release year on every movie** in every register and collection row; poster grids show it in the detail callout |
| Settings | **Same options as Metro and Paper** (§7); only the look differs |
| Startup | **B3 → B1 combo** (board `StartupB31`, §8): B3's dimension-line sweep, then B1's line-work drawing in |
| Scrolling | **Vertical only.** Registers scroll ↑ ↓; nothing scrolls sideways |
| Hover | **Hover = focus** on every target; hover moves focus, click = OK |
| Controller | **Controller-first** (§4.7): section markers on actions, LB/RB on the tabs, LT/RT on progress, controller legend + key plan in Home's title block |
| Controller glyphs | Letters **A B X Y** for Xbox / generic pads; **✕ ○ □ △** when a DualSense / DS4 is connected (*default*) |
| No controller connected | Markers and the legend are **hidden**; the title block shows its non-controller cells (§5) (*default*) |
| Follows / alerts | Gone app-wide (ticker spec Part B) |
| Time zone | **Central Time** everywhere |

---

## 1. What was checked while writing this

Checked against `development` at `4b4cc64` (v1.13.0) plus the Metro spec's Part A. Re-check anything that has moved.

| # | Fact | Where |
|---|---|---|
| R1 | `DashboardUi` after Metro: `{ #[default] Metro, Blades, Ps5, Orbit, Float }` with `ALL`, `as_str`, `name`, `sub`, `description`, `parse`, `next`, `label` | `crates/core/src/config.rs` |
| R2 | One Cargo feature per UI, mapped in `build.rs` to `(ENV, "shell-x", "x/shell.slint", "stubs/x.slint")`; stubs are `export component XShell inherits Rectangle { }` | `crates/app/Cargo.toml`, `crates/app/build.rs`, `ui/stubs/` |
| R3 | `ui/laptop.slint` mounts each shell with `if !FirstRun.active && !DeckUi.active && Display.dashboard-ui == "x": XShell {}` and picks bg + font per UI | `ui/laptop.slint` |
| R4 | `enabled_uis()` / `usable_ui()` / `dashboard_choices()` | `crates/app/src/bridge/display.rs` |
| R5 | `Skin` per UI with `logo_len` / `reveal_len` and `IntroGate` (`logo → hold → reveal → done`) | `crates/app/src/intro.rs` |
| R6 | `tile_rects()` dispatches per UI to `xxx_tile_rects(page)`; `open_settings_display_focused_on_picker` picks the Dashboard UI row per UI | `crates/app/src/tv_nav.rs` |
| R7 | `ui/float/` is the most complete per-screen file set (apps, browse, collection(s), home, info, library, movie, settings, shell, show, sports, theme, intro, quit_dialog …) — use it as the model | `crates/app/ui/float/` |
| R8 | Shared pieces every shell mounts: `TvPlayerHud`, `TvDashboardPicker` (both in `ui/shared/` after Metro), `QuickSwitchPicker`, `ClockFacePicker`, `TickerBar`, `ClockScreensaver`, Sleep warning. `ui/shared/arc_ring.slint` draws arcs | `ui/shared/` |
| R9 | Fonts live in `assets/fonts/` and are imported from the theme file; variable `.ttf`s work (`Manrope.ttf`) | `ui/float/theme.slint` |
| R10 | `SportsSettings.tab-visible` shows the Sports tab | `ui/state.slint` |

### 1.1 Find these first

Answer each row, write the answer into this table, and commit it with the first change. If an answer breaks an assumption here, **stop and report**.

| # | Question | Where to look | Answer |
|---|---|---|---|
| F1 | Does Slint 1.18's `Image` support `horizontal-tiling` / `vertical-tiling: repeat`? (decides how the grid and hatch are drawn, §4.4) | Slint 1.18 docs, a 5-line test | _pending_ |
| F2 | Which property gives the app version for the `REV x.y` stamp | `rg -n "CARGO_PKG_VERSION\|app-version" crates/app` | _pending_ |
| F3 | How Metro's spec landed: `ui/shared/player_hud.slint` and `ui/shared/dashboard_picker.slint` paths, `DashboardUi::Metro` | `git log --oneline -- crates/app/ui/shared` | _pending_ |
| F4 | How the Plex collection poster (`thumb`) and each collection's first two films reach the UI | `rg -n "thumb" crates/app/src/bridge/library.rs` | _pending_ |

---

## Ground rules

- Follow **`GEMINI.md`**: never run `cargo` yourself; hand test/build commands to Jason (`-j 2`, one crate at a time, lightest first). Dev loop: `--no-default-features --features ui-blueprint`. Final live test with default features.
- One commit per task (§10), in order. No refactors or `cargo fmt` outside touched lines.
- **Bind the same globals as the other UIs** (`HomeState`, `AppsPage`, `InfoState`, `Library`, `LibraryLanding`, `Browse`, `ShowPageState`, `MoviePageState`, `CollectionPageState`, `Scoreboard`, `Sports`, `Watch`, `SleepState`, `Display`, `TickerState` …). **Nothing is computed per UI** except the reference numbers (`D-01` …), which are just row indexes formatted in Slint.
- **Slint 1.18 limits:** no backdrop blur or CSS filters; no 3D; no shaders; **no dashed borders and no clip-path** (§4.4 says how to draw dashes, hatching and the reveal); `clip` only on rects. Fine: `Path`, gradients, opacity, scale, `transform-rotation` on `Text`, `animate`.

---

# Part A — Plumbing (a new Dashboard UI)

## 2. `DashboardUi::Blueprint`

```rust
// crates/core/src/config.rs
pub enum DashboardUi { #[default] Metro, Blades, Ps5, Orbit, Float, Blueprint /* , Paper */ }
// ALL: add Blueprint after Float
// as_str: "blueprint"   name: "Blueprint"   sub: "Sheet tabs · registers"
// description: "A drawing set: blueprint blue, sheet tabs, registers and dimension lines."
// parse: "blueprint" => Self::Blueprint
// next: Float => Blueprint, Blueprint => Metro   (Paper slots in after Blueprint when its spec lands)
// label: "Blueprint · sheet tabs · registers"
```

Tests: `parse("blueprint")`, TOML round-trip, `next()` cycles every variant, and `rg -n 'DashboardUi::|Skin::' crates/` shows no non-exhaustive match.

## 3. Features, build, wiring

| File | Change |
|---|---|
| `crates/app/Cargo.toml` | `ui-blueprint = []`; add to `default` |
| `crates/app/build.rs` | `("UI_BLUEPRINT","shell-blueprint","blueprint/shell.slint","stubs/blueprint.slint")` |
| `ui/stubs/blueprint.slint` | `export component BlueprintShell inherits Rectangle { }` |
| `ui/laptop.slint` | `import { BlueprintShell } from "@shell-blueprint";` · mount when `"blueprint"` · bg `#17457E`, font `BlueprintTheme.mono` |
| `bridge/display.rs` | `DashboardUi::Blueprint => cfg!(feature = "ui-blueprint")` |
| `src/intro.rs` | `Skin::Blueprint` (§8) |
| `src/tv_nav.rs` | `if ui == "blueprint" { return blueprint_tile_rects(laptop, page); }`; picker row index for Blueprint (`0`, the Dashboard UI row) |
| Settings pickers (all UIs) + first-run "Pick your dashboard" | one more card: **Blueprint** · `Sheet tabs · registers` (a small preview drawn in the picker's style) |
| `GEMINI.md`, `docs/status.md` | default features list |

---

# Part B — Blueprint UI

## 4. Foundation

### 4.1 Tokens (`ui/blueprint/theme.slint`, `export global BlueprintTheme`)

| Token | Value | Use |
|---|---|---|
| `paper` | `#17457E` | Background |
| `grid-major` / `grid-minor` | `#FFFFFF12` every 120 px / `#FFFFFF08` every 24 px | Drafting grid (§4.4) |
| `ink` | `#F2F7FF` | Line-work, titles, filled focus |
| `ink-85` | `#F2F7FFD9` | Sheet border |
| `ink-50` | `#F2F7FF80` | Rules under the header, table cell lines |
| `ink-40` | `#F2F7FF66` | Sheet outline (outer) |
| `sub` | `#CFE0F7` | Secondary values |
| `label` | `#A9C6EE` | Labels (`DETAIL 1 · NOW SHOWING`), column heads, refs |
| `on-ink` | `#17457E` | Text on filled (focused / current) items |
| `art-top` → `art-bottom` | `#6E9AD3` → `#12335F` | **Blue duotone** for every poster, still and backdrop (§4.5) |
| `watched` | `ink` at 55% | Watched rows |

**Corners:** 0. **Shadows:** none.

**Fonts:** **Archivo Narrow** 500 / 600 / 700 (titles, tabs, row titles; OFL) and **IBM Plex Mono** 400 / 500 / 600 (labels, values, body; OFL). Bundle `assets/fonts/ArchivoNarrow.ttf` (variable) and `IBMPlexMono-{Regular,Medium,SemiBold}.ttf` + their OFL texts.

### 4.2 Type scale

| Role | Font / size / weight |
|---|---|
| Wordmark `TVDASH` | Archivo Narrow 46 / 700, 2 px tracking |
| Sheet label (`DRAWING SET · REV 1.13`, `SHEET 04.3 · BROWSE ALL`) | Plex Mono 16, 2 px tracking, `label` |
| Sheet tab | Archivo Narrow 20 / 700, 2 px tracking; the number in Plex Mono at 70% |
| Page title (`REGISTER D`, `SCHEDULE K · COLLECTIONS`) | Archivo Narrow 46 / 700 |
| Hero title (`SLOW HORSES`, `DUNE: PART TWO`, `SEVERANCE`) | Archivo Narrow 72–96 / 700, line-height 0.95 |
| Callout label | Plex Mono 14, 3 px tracking, `label`, upper case |
| Register column head | Plex Mono 13, 3 px tracking, `label` |
| Register row title | Archivo Narrow 24–26 / 700, upper case |
| Register values / refs | Plex Mono 15–16 |
| Body (summaries) | Plex Mono 16–17, line-height 1.6, `sub` |
| Buttons | Archivo Narrow 20–26 / 700, 3 px tracking, upper case |

The `REV` in the sheet label is the app's **major.minor** version (F2), not hard-coded.

### 4.3 Shell (`ui/blueprint/shell.slint`)

| Element | Spec |
|---|---|
| Background | `paper` + grid, full window |
| Sheet frame | Border 2 px `ink-85` inset 40; outline 1 px `ink-40` at 6 px outside it. Content padding inside the border 30 / 36 |
| Header | `TVDASH` + sheet label left; **sheet tabs** right (h 52, padding 0 18, 1 px `ink` border, gap 10). Current tab: `ink` fill, `on-ink` text. A 1 px `ink-50` rule under the header. With a controller connected, an **`LB` ◄** glyph sits left of the first tab and **► `RB`** right of the last (rounded-rect glyph, §4.7; arrows Plex Mono 13 `label`) |
| Sheet label per page | Home/Apps/Info/Library/Collections/Settings/Sports: `DRAWING SET · REV x.y`. Sub-pages: `SHEET 04.3 · BROWSE ALL`, `SHEET 04.5 · MOVIE`, `SHEET 04.6 · SHOW`, `SHEET 05.1 · COLLECTION` |
| Sub-pages | A **back box** replaces the wordmark: `‹ LIBRARY` / `‹ COLLECTIONS` (h 52, 2 px border). The sheet tabs stay, with the parent tab current |
| Title block | On Home and Library, a **title block** bottom-right (see boards): a 2 px-bordered table with `TIME 3:02 PM`, `SHEET 04 OF 06 · LIBRARY` (and on Home date/temp, conditions, Leaf, Just added) |
| Focus | Page default first. ↑ from a page's top row → sheet tabs (← → switches tab immediately). ↓ from the tabs → page default. Back on a tab page → Home; on Home → tabs. Back on a sub-page → where you came from |
| Always mounted | `TvPlayerHud`, `TvDashboardPicker`, `QuickSwitchPicker`, `ClockFacePicker`, `TickerBar`, `ClockScreensaver` (when `TvUi.ambient`), Sleep warning |

### 4.4 Drawing helpers (Slint workarounds)

| Need | How |
|---|---|
| **Drafting grid** | A pre-rendered **240 × 240 PNG** (`assets/blueprint/grid.png`, 2 × 2 major cells with their minor lines) tiled across the window — with `Image` tiling if F1 says yes, else a 1920 × 1080 PNG (and 2560 × 1440 / 3840 × 2160 variants picked by `TvUi.u`). Generate the PNGs with a small script in `tools/` (commit the script and the PNGs) |
| **Dashed outline** (focus on buttons, `WATCHING NOW`, `QUIT TVDASH`, Advisory note, trailer/extras box) | `DashedRect` component: four edges, each a `for` of 6 × 2 px `Rectangle`s with 4 px gaps (or 2 × 6 vertical). Draw it 6 px outside the element |
| **Hatched bars** (rainy hours on Info) | A 12 × 12 PNG with one 45° line, tiled or clipped from a large hatch PNG |
| **Dimension line** (progress, `8 FILMS`, `2 H 46 M`) | `DimensionLine` component: a 1 px line with 1 × 14 px end ticks; for progress, the watched part is **solid 3 px** and the rest **dashed 1 px** (`DashedRect`'s edge helper), with a tick at "now" |
| **Draw-in reveal** (startup) | Wrap the element in a `clip: true` `Rectangle` whose `width` and `height` animate from 0 to full (top-left anchored). This is the stand-in for `clip-path: inset()` |
| **Rotated text** (`2 H 46 M` up the side of a poster) | `Text { transform-rotation: 90deg; }` |
| **Weather dial ticks** | A `Path` whose `commands` string is built once in Rust (`InfoState` or a Blueprint helper) — 48 short radial strokes |
| **Leaf ring** | `ui/shared/arc_ring.slint` |

### 4.5 Art (duotone)

Every poster, still and backdrop is shown as a **blue duotone** so it sits in the drawing: shadows → `art-bottom`, highlights → `art-top`. **Pre-render in Rust** when the image is decoded (off the UI thread, beside the existing image cache): luminance → lerp between the two colours; cache under `key + "#bp"`, evicted with the original. No per-frame work. Every art box also gets a 2 px `ink` border with a 10 px inset frame line (see the Home still and the Library posters).

### 4.6 Components (`ui/blueprint/*.slint`)

| Component | Spec |
|---|---|
| `BpTab` | Sheet tab (§4.3) |
| `BpButton` | Primary: `ink` fill, `on-ink` text (`▶ RESUME`, `OPEN MOVIE PAGE ›`). Secondary: 2 px `ink` border. Focus: `DashedRect` 6 px outside |
| `BpRegister` | Table with a 2 px `ink` border, a header row (column heads in `label`), rows h 52–70 with 1 px `ink-50` lines. Focused / current row = `ink` fill + `on-ink` text. Watched rows in `watched`. First column = ref (`D-01`), optional thumb column (34 × 52 duotone) |
| `BpCallout` | A labelled box: label above (`DETAIL B1 · FOCUSED`), 2 px border, content |
| `BpKeyValue` | Two-column spec table (`YEAR · 2024`, `RUNTIME · 2 H 46 M` …), 1 px lines |
| `BpTitleBlock` | §4.3 |
| `DimensionLine`, `DashedRect` | §4.4 |
| `BpPoster` | Duotone poster + frame + a cell tag top-left (`A1`, `B1` … column letter + row number) and the title under it (upper case, 18 / 700) |
| `SlotList` | Shared fixed-slot vertical list (focus stays in view, hold-↓ accelerates) |
| `BpGlyph` | A controller button glyph: 30 px circle (face buttons, `≡`, `⌂`) or rounded rect radius 6 (`LB RB LT RT`), 2 px `ink` border, Archivo Narrow 15 / 700. Shows letters or PlayStation shapes from `TvUi.pad-kind` (§4.7) |
| `BpMarker` | **Section marker**: a 46 px circle (40 px on secondary buttons), 2 px border, split by a 2 px horizontal line. Top half = the button (`BpGlyph` text, Archivo Narrow 17 / 700); bottom half = where it goes or what it does (`OK`, `0:00`, `04.6`; Plex Mono 11, `label`). On a filled (primary) button it inverts: `ink` fill, `on-ink` text and lines. Hidden when `pad-kind == "none"` |
| `BpKeyPlan` | A small map of the current sheet: one 1 px `ink-50` box per focus zone, the zone holding focus filled `ink`. Zones and their rects come from the page's focus table (§4.7) |

### 4.7 Controller-first rules (every page)

**Data from the controller code** (added with [`../tvdash-gamepad-support.md`](../tvdash-gamepad-support.md) §7a):

| Addition | Spec |
|---|---|
| `TvUi.pad-kind` | `in property <string>`: `"none"` · `"xbox"` · `"ps"`. Set by `gamepad.rs` on connect / disconnect from the gilrs gamepad name / vendor (`054c` = Sony → `"ps"`; anything else → `"xbox"`). `"none"` when no pad is connected |
| `TvUi.pad-name` | e.g. `XBOX WIRELESS`, shown upper case in Home's footer cell |
| Secondary buttons | The pad's **X**, **Y** and **≡ (Start/Menu)** call `tv_nav::secondary(laptop, Secondary::X / Y / Menu) -> bool` **before** the gamepad spec's default mapping. A page that has nothing for that button returns `false` and the default applies (Y → ticker during video, Start → HUD during video). Keyboard aliases so the remote/keyboard can reach them too: **X = `i`**, **Y = `r`**, **≡ = `m`** (*default*) |
| LB / RB | The gamepad spec's `PageUp` / `PageDown` (previous / next sheet tab) |
| LT / RT | The gamepad spec's seek (−10 s / +30 s) while video plays. On Home they **also** seek the now-showing Plex item if it's paused in the background (*default*: no, only during playback; the labels on Home describe what they do in the player) |

**What each button does in Blueprint:**

| Button | Meaning everywhere | Marker bottom text |
|---|---|---|
| A | Open / play the focused thing | `OK` |
| B | Back, up one sheet (Home → tabs) | — (no marker; it's in the legend) |
| X | Open the **detail sheet** of the focused item: Show page / Movie page / Collection page; on Apps, nothing | the target sheet number (`04.5`, `04.6`, `05.1`) |
| Y | **From start** on anything resumable; on a register row with nothing to resume, nothing | `0:00` |
| ≡ | Menu: Search + All apps (a `BpCallout` `NOTE · MENU` with two rows) | — |
| ⌂ Guide | Back to tvdash from any app (gamepad spec) | — |

**Section markers (`BpMarker`)** go on every primary and secondary button that has a button shortcut: Home (§5), Movie page (**▶ RESUME** A·OK, **FROM START** Y·0:00, **TRAILER** — no marker), Show page **UP NEXT** box (A·OK, Y·0:00), Library detail (**▶ PLAY** A·OK; on a part-watched item **FROM START** Y·0:00; **X·04.5 / 04.6** on the detail callout's title row), Collection page (**▶ PLAY NEXT** A·OK). Register rows don't carry markers; the column-head line says `D-PAD ↑↓ · A PLAYS` (or `A OPENS`) right-aligned.

**Progress dimension lines** (Home, Movie, Show up next): with a pad, the left end reads `LT ◄ 10 S · 27:46 WATCHED` and the right end `32:14 LEFT · 30 S ► RT` (glyphs as `BpGlyph` 24 px). Without one, the original text (`27:46 WATCHED` / `32:14 REMAINING · ENDS 3:41 PM`).

**Key plan zones:** every Blueprint page's focus table (`blueprint_tile_rects`) also exports its **zones** (a zone = a group of rects that ↑↓←→ moves within: tabs, detail, hero buttons, register, legend …) as `[{x, y, w, h}]` in sheet-relative 0–1 coordinates, plus the index of the zone holding focus. `BpKeyPlan` draws them. Only Home and Library show a key plan (in their title blocks).

**D-pad routes cell:** the four lines `↑ …  ↓ …  → …  ← …` come from the same focus table: for the focused zone, the name of the zone each direction lands in (`SHEET TABS`, `SCHEDULE 2`, `LEGEND · APPS`, `DETAIL 1`), or `—`. Computed in Rust whenever focus changes.

**Focus look is unchanged** (§0): rows fill white, buttons get the dashed outline. Hover = focus still applies; markers are not separate targets.

**Mouse / air mouse stays fully supported.** Nothing in Blueprint is controller-only:

| Controller action | Mouse equivalent |
|---|---|
| A | Click (hover = focus, click = OK, as today) |
| B | The existing Back paths (`‹ LIBRARY` back boxes, Esc / Back key on the air mouse) |
| X (detail sheet) | Click the **SHOW PAGE / MOVIE PAGE** button; on a register row or poster, **right-click** = X (*default*) |
| Y (from start) | Click **FROM START** |
| LB / RB | Click a sheet tab; the `LB ◄` / `► RB` glyphs are also clickable (previous / next tab) |
| LT / RT | The HUD's ⏪ / ⏩ tiles |
| ≡ menu | The **`≡ MENU · ALL APPS`** label above the apps legend is a real button (secondary style, hover = dashed focus outline) that opens the same menu |

Markers and the legend are hidden when no pad is connected, so a mouse-only user sees the plain Blueprint buttons.

---

## 5. Home (board **A · Blueprint (controller) — Home**, `concepts/BlueprintControllerHome.dc.html`)

| Area | Spec |
|---|---|
| Header | Sheet label `DRAWING SET · REV x.y`, plus ` · CONTROLLER` when `pad-kind != "none"`. Tabs with `LB ◄` / `► RB` (§4.3) |
| **Detail 1 · Now showing** (x 78, y 160, w 620) | Label `DETAIL 1 · NOW SHOWING · PLEX`; the duotone still **620 × 330** in a frame; under it the **progress dimension line** with the LT / RT labels (§4.7) |
| **Section A–A · Episode** (hero, x 738, y 160, w 440, h 450) | Label `SECTION A–A · EPISODE`; title Archivo 78 / 700 (2 lines max); `S02 · E05 — LOW TIDE` (Plex Mono 17); 2-line summary; then at the bottom: **▶ RESUME** (primary, h 58, focused, `BpMarker` A·OK inverted at its right end) and below it two secondary buttons side by side (h 54): **FROM START** (Y·0:00) · **SHOW PAGE** (X·04.6; **MOVIE PAGE** X·04.5 for a movie). The `···` button is gone: its items live in the ≡ menu and on the detail sheet |
| **Schedule 2 · Continue watching** (x 78, y 640, w 1100) | `BpRegister` `NO. · TITLE · ITEM · PROGRESS`, 4 rows h 56; right of the label `D-PAD ↑↓ · A PLAYS`. X on a row → its detail sheet; Y → from start |
| **Legend · Apps** (x 1222, y 160, w 620) | **2 × 3** boxes h 52 (`A1 YOUTUBE TV` … `A6`), from `HomeState.apps-bar`. Right of the label a **`≡ MENU · ALL APPS`** button (focusable and clickable, §4.7; reads `MENU · ALL APPS` with no pad). **SEARCH · SCREENSAVER · SLEEP** boxes are removed from Home: Search and All apps are in the ≡ menu; Screensaver and Sleep stay reachable from Settings and the HUD |
| **Title block** (x 1222, y 380, 620 × 630) | A 2-column table, rows 118 / auto / 230 / 64: **TIME** (Archivo 54) · **DATE · TEMP · LEAF** (`THU 12.11.26 · 41°F`, `LEAF 78% · → 11:20 PM`, Leaf line `—` when Leaf is off) / **LEGEND · CONTROLLER SYMBOLS** across both columns, 8 entries in 2 columns: `A OPEN · PLAY`, `B BACK · UP ONE SHEET`, `X DETAIL SHEET`, `Y FROM START`, `LB RB PREV · NEXT SHEET`, `LT RT −10 S · +30 S`, `≡ SEARCH · ALL APPS`, `⌂ HOME FROM ANY APP` / **KEY PLAN · YOU ARE HERE** (`BpKeyPlan`) · **D-PAD ROUTES FROM HERE** / footer `SHEET 01 OF 06 · HOME` left, `CONTROLLER 1 · XBOX WIRELESS` right |
| No controller | Legend row → the original cells `CONDITIONS RAIN AFTER 9 PM / HI 46 · LO 33` and `JUST ADDED …` (focusable, OK → its page); key plan and routes stay (they help remote users too); footer right is empty |

Focus: **RESUME** default · ↓ → FROM START / SHOW PAGE · ↓ → Schedule 2 (↑ ↓ rows) · → from the hero → the app legend · ← from the hero → Detail 1 (OK = resume, same as RESUME) · ↑ from the top of any zone → sheet tabs. OK on an app launches + `push_recent`.

## 6. Pages

### 6.1 Apps (board `BlueprintApps`)

`SCHEDULE A · APPS` + `10 APPS · A→Z`; register `CODE · (swatch) · APP · TYPE · LAST OPENED`, codes `A1`…`A10`, a 42 × 42 brand-colour square (no letters) in the swatch column, every app A–Z, rows h 61. Right: `DETAIL A6 · FOCUSED · LAST PLAYED` callout — a 400 × 240 brand-colour block in a frame with a dashed focus outline and a vertical dimension line `FULL SCREEN`; the name 64 / 700; a key-value table (`LAST OPENED · TODAY · 12:58 PM`, `OPENS IN · BRAVE · FULL SCREEN`, `RETURN · BACK PILL · F12`); **▶ OPEN NETFLIX** bottom right. Focus: the register (the detail follows focus); OK opens + `push_recent`.

### 6.2 Information (board `BlueprintInfo`)

| Area | Spec |
|---|---|
| `DETAIL W1 · WEATHER · NOW` (x 78, 862 × 362) | A **dial**: 250 px circle with 48 radial ticks (`Path`), `41°` Archivo 120 / 700 inside, `CLOUDY` under it; beside it a key-value table `FEELS LIKE · HI / LO · WIND · HUMIDITY · SUNSET` |
| `DETAIL L1 · LEAF · CHARGING` (x 980, 862 × 362) | `arc_ring` 300 px (track `#FFFFFF26`, value `ink`, 14 px) with `68%` Archivo 110 / 700 and `≈ 102 MI`; key-value table `RATE · STOPS · LAST CHECK · NEXT CHECK`; **CHECK NOW** (the only focusable thing on the page) |
| `ELEVATION W2 · NEXT 8 HOURS · °F` | 8 bars (w 98) whose **height = temperature** (scaled between the day's lo and hi); temp label above; time under. Hours with rain are **hatched** and labelled `9P · RAIN` |
| `SCHEDULE W3 · 5 DAYS` | A 5-cell table: day, `44° / 31°` (lo in `label`), condition |
| `NOTE 1` (bottom, dashed box) | `!` circle + `WINTER WEATHER ADVISORY · 9 PM – 6 AM` + detail. Hidden when there's no alert |

Leaf states follow the Information spec; Back → Home.

### 6.3 Library (boards `BlueprintLibrary`, `BlueprintLibraryTV`)

| Area | Spec |
|---|---|
| `VIEW` (x 78, w 280) | Stacked boxes **MOVIES · TV SERIES · BROWSE ALL A–Z**; current = `ink` fill. **Movies is current every time Library opens** |
| `SHELF` | `4.1 CONTINUE WATCHING · 4.2 RECENTLY ADDED · 4.3 RECENTLY RELEASED` (TV: `CONTINUE WATCHING · START WATCHING · RECENTLY RELEASED`); current = lighter fill (`#FFFFFF1F`) + 2 px border |
| `WATCHING NOW` | Dashed box at the bottom of the left column with a dot; shown only when something is playing |
| `ELEVATION 4.2 · RECENTLY ADDED` (x 402, w 820) | `BpPoster` **150 × 226, 5 across**, gap 18 / 56, 2 rows visible, `10 ITEMS · ↑↓` right; rows scroll ↑ ↓. TV **Start watching** = 2 × 3 grid of landscape stills with numbered circles `1`–`6` and `2 SEASONS` captions |
| `DETAIL B1 · FOCUSED` (x 1266, w 576) | Title 64 / 700, 2-line summary, key-value table (`YEAR · RUNTIME · RATED · VIDEO · AUDIO · COLLECTION DUNE → 2 FILMS`); **▶ PLAY · TRAILER · ···** (TV: `▶ S1 · E1 · SEASONS · ···`) |
| Title block | `TIME` + `SHEET 04 OF 06 · LIBRARY` (TV: `04 OF 06 · LIBRARY · TV`) |

Focus: first poster · ← from the grid → SHELF / VIEW · → from the right column → detail buttons · OK on a movie → Movie page; on a show → Show page.

### 6.4 Browse all (boards `BlueprintBrowse`, `BlueprintBrowseTV`)

| Area | Spec |
|---|---|
| Left (w 320) | **‹ BACK TO LIBRARY** box; `BROWSING` **MOVIES \| TV SERIES** switch; `KEY · A–Z`: a 4-wide grid of 74 × 54 boxes `ALL · # · A … Z`; current = `ink` fill + `DashedRect` when focused |
| `REGISTER D` (x 442, w 920) | Title `REGISTER D` + `MOVIES · 74 TITLES` + `D-01–D-09 · ↑↓`. Columns `REF · (thumb) · TITLE · YEAR · RUNTIME · VIDEO` (TV: `REF · TITLE · YEARS · SEASONS · EPISODES`). Rows h 69 |
| `DETAIL D-06 · FOCUSED` (x 1402, w 440) | The focused poster 300 × 450 in a **dashed frame** with a vertical dimension line `2 H 46 M` (rotated text) and a horizontal one `2024 · PG-13`; title 44 / 700; `4K · HDR10 · ATMOS · ADDED TODAY`; **OPEN MOVIE PAGE ›** (TV: `OPEN SHOW PAGE ›`) at the bottom |
| Data | **All = 10 random titles in A–Z order**; a letter = every title under it. Register refs restart per letter (`D-01`…; `ALL` uses `R-01`…) |

Focus: register by default · ← from the register → KEY grid (OK reloads, debounce 300 ms) · Back → Library.

### 6.5 Movie page (board `BlueprintMovie`)

| Area | Spec |
|---|---|
| Header | `‹ LIBRARY` box + `SHEET 04.5 · MOVIE`; the movie's **duotone backdrop** fills the sheet at ~45% under the line-work |
| Left (w 620) | Label `DETAIL · MOVIE · 2024 · PG-13 · 2 H 46 M`; title 96 / 700 (2 lines); genres / video / audio line; 4-line summary; progress dimension line (`1 H 20 M WATCHED` · `1 H 26 M LEFT · ENDS 4:28 PM`); **▶ RESUME · FROM START · TRAILER · ···**; a **collection callout** at the bottom (a split circle `2` over `05`, like a drawing section marker, + `SEE ALSO · SHEET 05 · COLLECTIONS` / `DUNE COLLECTION · 2 FILMS ›`; hidden when not in one) |
| Right (w 760) | Switch **CAST & CREW \| TRAILER & EXTRAS · 6**; Cast & crew: a crew strip (`DIRECTED BY D. VILLENEUVE` · `WRITTEN BY J. SPAIHTS ET AL.` · `MUSIC HANS ZIMMER` · `STUDIO LEGENDARY`) then `SCHEDULE C · CAST` (`C-01–C-10 · ↑↓` right) in **two columns** of rows h 77 (58 px circle with the Plex photo, else initials; name Archivo 24 / 700; `AS PAUL ATREIDES`), scroll ↑ ↓. Trailers & extras: rows with a 16:9 duotone thumb + title + length; OK plays in mpv |

Focus: **RESUME** default · → across buttons · ↓ to the collection callout · → into the switch, then ↓ into its list.

### 6.6 Show page (board `BlueprintShow`)

| Area | Spec |
|---|---|
| Header | `‹ LIBRARY` + `SHEET 04.6 · SHOW`; duotone backdrop as on Movie |
| `SCHEDULE S · SEASONS` (x 78, w 380) | One box per season: poster 100 × 148 + `SEASON 2` 30 / 700 + `2025 · 10 EPISODES` + `3 OF 10 WATCHED` / `√ WATCHED`. Current season = `ink` fill. Scroll ↑ ↓ when there are many |
| Hero | `DETAIL · TV SERIES · 2022 – 2025 · TV-MA · 2 SEASONS`; title 96 / 700; 2-line summary |
| `UP NEXT · E-04` box (x 1322, w 520) | `22 MIN LEFT` right; `S2 · E4 · WOE'S HOLLOW`; progress dimension line; **▶ RESUME · FROM START** |
| `REGISTER E · SEASON 2 · 10 EPISODES` | Columns `REF · TITLE · LENGTH · STATE`; watched rows `√ WATCHED` in `watched`; next episode = `ink` fill with `▶ 22 MIN LEFT`; others `—` |
| `TRAILER & EXTRAS · 4 ›` | Dashed box bottom-left; opens the trailers & extras list |

Opens on the season with the next episode. Focus: **RESUME** default · ↓ into the register (lands on the next episode) · ← from the register → seasons (↑ ↓ changes season; the register reloads) · OK on an episode plays it.

### 6.7 Collections (board `BlueprintCollections`)

| Area | Spec |
|---|---|
| `SCHEDULE K · COLLECTIONS` (x 78, w 1196) | `42 COLLECTIONS · A→Z · K-01–K-12 ↑↓`; register `REF · (thumb) · COLLECTION · FILMS · YEARS · WATCHED` (`3 OF 8` or `√ ALL`), rows h 53; scroll ↑ ↓ |
| `DETAIL K-01 · FOCUSED SET` (x 1322, w 520) | The **3-poster stack**: back two = the collection's **first 2 films** (duotone, offset +60 / +120 px right and −22 / −44 px up), front = the **Plex collection poster** (`thumb`, duotone) 190 × 285 in a dashed frame with a `PLEX POSTER` tag. **Fixed size for every collection.** A vertical dimension line beside the stack reads `8 FILMS`. Caption `FRONT · COLLECTION POSTER (PLEX) · BEHIND · FIRST 2 FILMS` |
| Under the stack | Name 64 / 700; key-value `SPAN 1979 – 2024 · WATCHED 3 OF 8 · NEXT ALIEN³ (1992)`; **OPEN COLLECTION ›** |
| Collections with 1 film | Front poster only, no cards behind. 2 films: one card behind |
| Order | Existing rule (left-to-watch first, then recently added) |

Focus: register; the detail follows focus; OK → Collection page.

### 6.8 Collection page (board `BlueprintCollection`)

| Area | Spec |
|---|---|
| Header | Wordmark + `DRAWING SET · REV x.y`, Collections tab current |
| Left (x 78, w 440) | **‹ COLLECTIONS** box; the Plex collection poster (duotone) 220 × 330 in a frame, with `SET K-01` / name 64 / 700 / `COLLECTION` beside its bottom; key-value `FILMS 8 · SPAN 1979 – 2024 · WATCHED 3 OF 8`; at the bottom **▶ PLAY NEXT · ALIEN³** (primary) and **PLAY ALL IN ORDER** |
| `REGISTER K-01 · BY DECADE` (x 566, w 1276) | `8 FILMS · OLDEST FIRST · ↑↓` right. Columns `REF · (thumb) · TITLE · YEAR · RUNTIME · STATE`, refs `K-01.1`…. **Decade bands**: a thin full-width row with a small square + `1970s` (Plex Mono 14, `label`, `#FFFFFF14` fill) before each decade's films. **A–Z = no bands** (title becomes `REGISTER K-01 · A–Z`). Watched rows `√ WATCHED` in `watched`; up next row = `ink` fill with `▶ UP NEXT`; others `—`. Every row shows the **year** |
| Order | Existing `set-order` (Collection order / Release date / A–Z) + `set-hide-watched`, from the `···` button |

Opens focused on the first unwatched film. Focus: register; ← → PLAY NEXT; OK plays (resume if part-watched); Back → Collections.

### 6.9 Sports (board `BlueprintSports`)

Tab `06 SPORTS` (Settings becomes `07`). Shown only when `SportsSettings.tab-visible`.

| Area | Spec |
|---|---|
| `VIEW` (x 78, w 280) | **SCOREBOARD · COMPETITIONS** (current filled) |
| `LEAGUE KEY` | `ALL LEAGUES 8` then `L1 UCL 3`, `L2 NBA 2` … (leagues with games, A–Z; count right); current filled |
| `SCHEDULE L · LIVE · 3` | Register: `L-1 · UCL · REAL MADRID · 1 – 1 · MAN CITY · ● 67'`; teams right-/left-aligned around a centred score (Archivo 34 / 700); clock with a dot. `UPDATED 3:02 PM` right of the label |
| `SCHEDULE U · UPCOMING · 3` | Same, `@` in the score column, start time right; label right `TONIGHT` |
| `SCHEDULE F · FINAL · 2` | Same, rows in `watched`, `FT` / `FINAL`; label right `TODAY` |
| Footnote | `TIMES IN CT · FROM MYNEWSFEED DB` bottom-left |
| Competitions | The school schedule (`Sports` global) as `SCHEDULE N · NEXT` / `SCHEDULE R · RESULTS` registers (date, `VS / AT OPPONENT`, `HOME / AWAY / NEUTRAL`, TV), with link buttons (STREAM · LIVE STATS · AUDIO · DETAILS — only those with URLs) under the focused row |

Empty schedules are hidden. Focus: first live row (else first upcoming) · ← → LEAGUE KEY / VIEW · OK opens the game (`Scoreboard.open-url`, as the other UIs).

### 6.10 Search (no board; build in the Blueprint style)

`‹ HOME` box + `SHEET 00 · SEARCH`; a field box 760 wide (2 px border, Archivo 34 text, blinking 2 px caret); results as two registers `REGISTER M · MOVIES` / `REGISTER T · TV SERIES` with YEAR columns. Same `Watch` search bindings as `ui/orbit/search.slint`. OK → Movie / Show page.

---

## 7. Settings (board `BlueprintSettings`)

**The option list is identical in Metro, Blueprint and Paper.** The board shows Display; every other section keeps today's rows (Float's `settings.slint` is the reference), drawn as registers.

| Area | Spec |
|---|---|
| `INDEX · SETTINGS` (x 78, w 460) | Register of sections: `S-01 DISPLAY · 7 OPTIONS`, `S-02 ACCOUNTS · PLEX · LEAF · WEATHER · MYNEWSFEED`, `S-03 STREAMING SITES · 10 APPS`, `S-04 SPORTS & TICKER · SPORTS TAB OFF · TICKER ON`, `S-05 SERVER · 2 LIBRARIES · IDLE`, `S-06 DIAGNOSTICS · LOGS · RUN SETUP AGAIN`, `S-07 WHAT'S NEW · V1.13.0`. Current = `ink` fill |
| `✕ QUIT TVDASH` | Dashed box bottom-left, `STOPS PLAYBACK · CLOSES BRAVE · ASKS FIRST` |
| `SCHEDULE S-01 · DISPLAY` (x 586, w 1256) | `7 OPTIONS` right; register `REF · OPTION · SETTING · CONTROL`: option name (Archivo 28 / 700) + hint (Plex Mono 13, `label`), setting value, control (`›` opens a picker, `‹ ›` cycles, a toggle box `■ ON`) |
| Keys | `display`, `accounts`, `sites`, `sports`, `server`, `diagnostics`, `changelog` |

**Display (the 7 options, in this order):** `S-01.1 DASHBOARD UI · BLUEPRINT ›` (`OPENS "CHOOSE A DASHBOARD"`) · `S-01.2 THEME · DARK ‹ ›` (`LIGHT · DARK · FOLLOW TIME OF DAY`) · `S-01.3 TIME FORMAT · 12-HOUR ‹ ›` · `S-01.4 SCREENSAVER CLOCK FACE · CAR DASH ›` · `S-01.5 SLEEP WARNING · ON` (toggle) · `S-01.6 STARTUP ANIMATION · ON` (toggle; OK also offers **PREVIEW**) · `S-01.7 DISPLAY LAYOUT · AUTO · TV ONLY ‹ ›`.

Other sections hold today's rows, including Accounts (Plex, Leaf, **Weather** location + units, MyNewsFeed), Streaming sites (list, **Add streaming site**, **Clear recent apps**), Sports & Ticker (**Show Sports tab**, the shared `TickerSettingsPane`), Server, Diagnostics (logs, **Run setup again**), What's new. No follows / alerts rows.

**Theme in Blueprint (*default*, §9 Q1):** Blueprint has one look. The Theme row still sets the shared theme (setup, pickers, other UIs) and shows its value; Blueprint itself doesn't change.

**Quit:** OK on QUIT TVDASH draws a centred `BpCallout` `NOTE · QUIT TVDASH?` (720 wide) over a 70% `paper` scrim: what stops, **CANCEL** (primary, focused first) · **QUIT**. Back = Cancel. Existing `request_quit` path.

---

## 8. Startup animation — B3 → B1 (board `StartupB31`)

`Skin::Blueprint` on the existing `IntroGate`. The finished Home is the end frame; everything below animates **Home's own elements** in, so there's no separate end screen to swap.

| Stage | Time | What moves |
|---|---|---|
| Paper | 0 → 0.4 s | `paper` + grid fade in |
| Sweep | 0.1 → 2.0 s | A horizontal **dimension line** across the middle grows from the centre out (`width` 0 → 1600, 0 → 45%), holds, then fades (80% → 100%) |
| Ticks | 0.1 → 2.0 s | Its end ticks appear at 40–50%, fade at the end |
| Stamp | 0.1 → 2.0 s | `TVDASH · REV x.y` stamp on the line: scale 1.2 → 1 + fade in (25–45%), holds, fades out |
| Hold | to 2.0 s, then only while Home data isn't ready (max `startup.max_hold_secs`) | The line and stamp stay |
| Frames draw | 1.9 → 3.0 s | The sheet frame and each box **draw in** (clip reveal, 0.7 s each, staggered 0.22 s: sheet → still → legend → register → title block) |
| Tabs draw | 2.4 → 3.15 s | Sheet tabs draw in (0.35 s each, staggered 0.08 s) |
| Rules grow | 2.2 → 3.1 s | Header rule and register lines grow left → right (`width`, 0.5 s, staggered 0.1 s) |
| Text in | 3.5 → 4.36 s | Text fades in (0.5 s, staggered 0.12 s: titles first, then values) |

```rust
// src/intro.rs
Skin::Blueprint => (Duration::from_millis(2000), Duration::from_millis(2450)), // logo_len (sweep + stamp), reveal_len (draw-in + text)
```

- All movement is `width` / `height` (in clipped wrappers), `opacity` and `scale` on the stamp. No clip-path.
- Settings › Startup animation **Off** goes straight to Home; **PREVIEW** replays it.

---

## 9. Open questions

| # | Question | Default |
|---|---|---|
| 1 | Theme row in Blueprint | **Shared setting, Blueprint look unchanged** (one look) |
| 2 | Duotone for app brand colours on Apps | **No** — brand squares keep their colours (as on the board) |
| 3 | `REV` number | App **major.minor** (F2) |
| 4 | Grid on 1440p / 4K | Tiled image if F1 allows, else one PNG per resolution |
| 5 | Show markers and the legend with no controller? | **No**, hidden; the key plan and routes stay |
| 6 | Keyboard aliases for X / Y / ≡ | **`i` / `r` / `m`** |
| 7 | LT / RT on Home with nothing playing | **Do nothing**; the labels describe the player |
| 8 | Controller key plan on pages other than Home / Library | **No** (title blocks only exist there) |
| 9 | Right-click on a row / poster = X (detail sheet) | **Yes** |

---

## 10. Task list

1. **Find-first table** (§1.1), committed.
2. **Plumbing** (§2–§3): `DashboardUi::Blueprint` + tests · `ui-blueprint` feature + stub · build.rs · laptop.slint · `enabled_uis()` · pickers + first-run card · `Skin::Blueprint` · `blueprint_tile_rects()` skeleton.
3. **Foundation** (§4): tokens, fonts, shell (frame, tabs, title block), drawing helpers (grid, `DashedRect`, `DimensionLine`, hatch), duotone pre-render, components.
4. **Controller plumbing** (§4.7): needs the gamepad spec's commits 1–2 first. `TvUi.pad-kind` / `pad-name`, `tv_nav::secondary` + the `i` / `r` / `m` aliases, focus-zone export for the key plan and routes, `BpGlyph`, `BpMarker`, `BpKeyPlan`. Tests: `secondary` returns `false` on pages without an action; zone index follows focus; routes text for Home's default focus = `SHEET TABS / FROM START · SHOW PAGE / LEGEND · APPS / DETAIL 1`.
5. **Home** (§5).
6. **Apps, Information** (§6.1–6.2).
7. **Library, Browse all, Movie, Show** (§6.3–6.6), with the §4.7 markers.
8. **Collections, Collection page** (§6.7–6.8).
9. **Sports, Search** (§6.9–6.10).
10. **Settings + Quit** (§7).
11. **Startup** (§8).
12. **Polish & release:** a full pass with **only a controller** (Xbox, then DualSense for the glyph swap), then with only the remote; focus map for every page, hover = focus on every target, hold-arrow test on every register and grid, 1080p / 1440p / 4K (grid and dashes stay crisp), toasts / Sleep warning / Up Next modal / ticker readable over every page; tests lightest first (`cargo test -j 2 -p tvdash-core`, `cargo test -j 2 -p tvdash-widgets`, `cargo test -j 2 -p tvdash -- --test-threads=1`); live test `cargo run -j 2 -p tvdash --no-default-features --features ui-blueprint -- --windowed --layout tv`, then default features; **minor** version bump in `Cargo.toml`, `CHANGELOG.md`, `docs/fedora-install.txt`, `docs/status.md`, `releases/README.md`. Jason runs the release build and RPM (`GEMINI.md`). Don't run cargo yourself; give Jason the commands.

## 11. Done when

- [ ] Settings › Display (and first-run setup) offers Blueprint from every UI; the choice survives a restart.
- [ ] Every tab and sub-page opens in the Blueprint look; nothing falls back to another UI.
- [ ] Sheet tabs number themselves (`06 SPORTS · 07 SETTINGS` when Sports is on).
- [ ] Library opens on Movies; Browse all is a register with the detail callout; every movie row shows its year.
- [ ] Collections show the fixed-size 3-poster stack with the Plex poster in front; the collection page has decade bands (none for A–Z).
- [ ] Settings has the same options as Metro and Paper.
- [ ] Every hoverable element shows its focus look on hover; hover + click behaves like focus + OK; nothing scrolls sideways.
- [ ] The B3 → B1 intro plays with the §8 timings, holds only while loading, and PREVIEW replays it.
- [ ] Looks right at 1080p, 1440p and 4K; works by remote alone.
- [ ] Works by controller alone: LB / RB change sheets, X opens detail sheets, Y starts from the beginning, ≡ opens the menu, LT / RT seek in the player.
- [ ] Markers and the legend appear when a pad connects and disappear when it disconnects; glyphs switch to ✕ ○ □ △ for a DualSense.
- [ ] Home's key plan and D-pad routes follow focus.
- [ ] Works by mouse alone: every controller action has a clickable equivalent (§4.7), including the ≡ menu and right-click for detail sheets.

---

## Change log

| Date | Change |
|---|---|
| 2026-12-10 | Spec created from the Blueprint canvas page: new UI, sheet tabs + registers, Browse all as a register, 3-poster stack with the Plex poster, same Settings options as Metro and Paper, B3 → B1 intro |
| 2026-12-11 | **Blueprint becomes the controller-first UI.** New §4.7 (pad kind, secondary buttons X / Y / ≡ with keyboard aliases, section markers, LT / RT on progress, key plan, D-pad routes, mouse equivalents); `BpGlyph`, `BpMarker`, `BpKeyPlan`; Home redone from the controller board (title block holds the controller legend + key plan; `···` and the Search / Screensaver / Sleep boxes removed; apps legend 2 × 3); new task 4 and done-when items. Depends on `../tvdash-gamepad-support.md` |
