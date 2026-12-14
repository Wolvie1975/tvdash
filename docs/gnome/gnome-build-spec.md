# tvdash — GNOME dashboard UI: build spec for a coding agent (2026-12-13)

**What it is:** a new dashboard UI in the style of the **GNOME desktop / libadwaita**, where **every section is a workspace**. The screen is laid out like GNOME 3's overview:

- a black **top bar**
- a vertical **dash** of app icons down the left
- a vertical **workspace rail** of section thumbnails down the right (Home, Apps, Information, Library, Collections, (Sports), Settings), where **▲ ▼ switches workspace**
- each section drawn as **tiled libadwaita-style windows** on a wallpaper. Detail pages (Movie, Show, Collection) replace the wallpaper with the title's backdrop or poster and put **sheets** on top.

GNOME is a **new UI** beside Metro, PS5, Orbit, Float and Paper. It replaces nothing. (Blueprint is dormant: ignore it everywhere in this spec.)

**Target machine: Windows 11**, TV-only layout, Edge (see [`../windows.md`](../windows.md)). It is used **mostly with a mouse**; the remote / keyboard still has to work.

- **Concepts:** design canvas https://claude.ai/artifact/UvukvM4dDzbzDCyiYd5Q1F, page **GNOME (workspaces)**. The markup of every chosen artboard is copied into [`concepts/`](concepts/) with a `.png` picture of each, and [`concepts/README.md`](concepts/README.md) says which screen each one is. Titles, scores, weather, times and version numbers in the concepts are sample data.
- **Base:** `development` at `0e03d82` (one docs merge after the v1.16.0 merge `ff7488a`; Metro, PS5, Orbit, Float and Paper built; Blades off; the Steam Deck layout `ui-deck` is a separate layout, not a `DashboardUi`). Branch: **`feature/add-Gnome-UI`** (this spec is its first commit).
- Sizes are px at **1920×1080**. Scale with `TvUi.u`. For any size this spec doesn't give, **read the board's markup** (`concepts/*.dc.html`): every element is inline-styled in px at 1920×1080.
- **Three parts:**
  - Part A is the plumbing for a new UI.
  - Part B is the GNOME UI itself.
  - Part C is a **shared change to the "Choose a dashboard" picker** (Back button, two rows) that every UI gets.

---

## 0. Decisions (all made by Jason unless marked *default*)

| Topic | Decision |
|---|---|
| Role | **New UI** (`dashboard_ui = "gnome"`). Metro stays the default |
| Idea | **Sections are workspaces.** The workspace rail on the right is the main navigation; ▲ ▼ on the rail (or LB / RB, PageUp / PageDown) moves between them with a vertical slide |
| Layout (every page) | Top bar 52 px · dash (left, 132 px) · rail (right, 300 px) · content area **x 160 → 1592, y 80 → 1052** (1432 × 972) |
| Look | Dark Adwaita: windows `#222226`, headerbars `#2E2E32`, accent `#3584E4`, rounded corners, soft shadows, **Inter** |
| Home | **C** (board `GnomeTiled`): What's On window (left half) + Up next window + Information window, tiled |
| Apps | **2** (`GnomeAppsTiled`): A–Z list window + Last used window |
| Information | **1** (`GnomeInfoTiled`): Weather window + Leaf window; advisory **under** the 5-day list |
| Library | **1** (`GnomeLib1Movies`, `GnomeLib1TV`): shelf window + Details window. **Movies first and the default** every time Library opens |
| Browse all | **1** (`GnomeBrowse1`, `GnomeBrowse1TV`): A–Z letter window + results + Details. Shows Movies vs TV and a **‹ Library** back button |
| Movie page | **3** (`GnomeMovie3`): backdrop as the page background, title + buttons on it, bottom sheet |
| Show page | **1** (`GnomeShow1`, `GnomeShow1Seasons4`): backdrop + bottom sheet; **seasons as a 2-across grid of small posters for every show** (grows down, scrolls ↑ ↓) |
| Collections | **1** (`GnomeColl1`): poster grid + Details window; **Open collection sits above the movie list** in Details |
| Collection page | **3, edited** (`GnomeCollPage3`): the **Plex collection poster fills the whole left side**; side sheet with movies by decade |
| Sports | **3** (`GnomeSports3`, `GnomeSports3Comp`): widgets on the wallpaper; Scoreboard and Competitions |
| Settings | **2** (`GnomeSettings2`): quick-settings panel. **Same options as the other UIs** |
| Dashboard UI | Opens the **shared "Choose a dashboard" picker**; no GNOME-only picker |
| Picker | **Shared change (Part C):** an on-screen **‹ Back** button, and tiles in rows of 4 |
| Startup | **G2 → G3** (`GnomeStartup23`): logo + dots on black, then a sweep up through every workspace to Home |
| Movies | **Release year on every movie** in every grid, list and collection |
| Scrolling | **Vertical only**; nothing scrolls sideways |
| Input | **Mouse first.** Every target is clickable; the mouse wheel scrolls every list and grid. Remote / keyboard still works everywhere |
| Hover | **Hover = focus** on every target; hover moves focus, click = OK. **Exception: the rail.** Hovering a thumbnail only highlights it; a **click** switches workspace |
| Sub-pages | **Movie page and Show page belong to Library; Collection page belongs to Collections.** While one is open, that section is current in the rail and in the top bar |
| Search | **Removed for now** (no dash button, no page) |
| Dash apps | The 4 most recent apps; when there are fewer than 4, **fill the rest with random configured apps** |
| Sports follows / alerts | **Gone app-wide.** (Leaf charge alerts stay) |
| Startup hold | The animation **pauses at the logo until Home is ready** |
| Theme row | Shared setting; GNOME stays dark |
| Time zone | **Central Time** everywhere |

---

## 1. What was checked while writing this

Checked against `development` at `0e03d82` (v1.16.0). Re-check anything that has moved.

| # | Fact | Where |
|---|---|---|
| R1 | `DashboardUi { #[default] Metro (alias "classic"), Blades, Ps5, Orbit, Float, Paper }` with `ALL`, `as_str`, `name`, `sub`, `description`, `parse`, `next` | `crates/core/src/config.rs` |
| R2 | One Cargo feature per UI (`ui-metro` … `ui-paper`, `ui-deck`), default = metro, ps5, orbit, float, paper, deck; `build.rs` maps `("UI_PAPER","shell-paper","paper/shell.slint","stubs/paper.slint")` | `crates/app/Cargo.toml`, `crates/app/build.rs`, `ui/stubs/` |
| R3 | `ui/laptop.slint` mounts each shell by `Display.dashboard-ui` and picks bg + font per UI | `ui/laptop.slint` |
| R4 | `enabled_uis()` / `dashboard_choices()` | `crates/app/src/bridge/display.rs` |
| R5 | `Skin` per UI with `logo_len` / `reveal_len` (Paper 2100 / 1450 ms), `IntroGate` | `crates/app/src/intro.rs` |
| R6 | `tile_rects()` dispatches per UI (`if ui == "paper" { return paper_tile_rects(...) }`); `Page { Home, Apps, Information, Library, Show, Movie, Collection, Collections, Sports, Search, Settings, DashboardPicker, QuickSwitchPicker, ClockFacePicker }` | `crates/app/src/tv_nav.rs`, `crates/app/src/shell_tv.rs` |
| R7 | `ui/paper/` and `ui/float/` are model per-screen file sets; `src/float/frost.rs` shows how to pre-process images off the UI thread and cache them in `ImageCache` | `crates/app/ui/paper/`, `crates/app/src/float/frost.rs` |
| R8 | Shared pieces every shell mounts: `TvPlayerHud`, `TvDashboardPicker` (`ui/shared/dashboard_picker.slint`), `QuickSwitchPicker`, `ClockFacePicker`, `TickerBar`, `ClockScreensaver`, Sleep warning | `ui/shared/` |
| R9 | Fonts in `assets/fonts/`: **Inter Light / Regular / Medium / SemiBold** + licence already bundled; **no Bold / ExtraBold** | `assets/fonts/`, `ui/theme.slint` |
| R10 | Globals to bind: `HomeState`, `AppsPage`, `InfoState`, `Library`, `LibraryLanding`, `Browse`, `ShowPageState`, `MoviePageState`, `CollectionPageState`, `Scoreboard`, `Sports`, `SportsSettings`, `Watch`, `SleepState`, `Display`, `TickerState`, `WeatherAlertState`, `WeatherCardState` | `ui/state.slint` |
| R11 | Picker today: one row; card width shrinks when there are more than 4 UIs (`1728 / n`); Back only by key (`pop_picker`); focus rects in `dashboard_picker_rects()` | `ui/shared/dashboard_picker.slint`, `tv_nav.rs` |

### 1.1 Find these first

Answer each row, write the answer into this table, and commit it with the first change. If an answer breaks an assumption here, **stop and report**.

| # | Question | Where to look | Answer |
|---|---|---|---|
| F1 | Where the dash's "recent apps" come from (Home's apps bar model) and how many it holds | `rg -n "apps-bar\|push_recent" crates/app` | `HomeState.apps-bar` (`[AppTile]`), built in `bridge/home.rs` by `apps::apps_bar(recent, fixed, 7)`: recent first, **already padded from config order** to 7, no dups. `recent.rs::push_recent` keeps 12. The dash takes the first 4. Random fill (§0): GNOME shuffles only the padded (non-recent) part, once per launch, in its own helper; the shared `apps_bar` is unchanged |
| F2 | How each existing UI moves between tabs (`Tab` / `ShellState.tab`), so ▲ ▼ on the rail can reuse it (with Sports skipped when hidden) | `crates/app/src/shell_tv.rs`, `tv_nav.rs` | `ShellState::switch_tab(tab)`; `next_tab()` / `prev_tab()` skip Sports when `sports_hidden` and stop at the ends. Tab order is already the rail order (Home, Apps, Information, Library, Collections, Sports, Settings). A click calls `TvUi.tab-clicked(idx)` (`Tab::from_index`; Information = 7). LB / RB → `prev_tab` / `next_tab` in `tv_nav::key` (~l. 4380) |
| F3 | Whether every page's data stays loaded when its tab is not shown (so the workspace slide in §4.6 can show the neighbour page while moving), or only the current page | `shell_tv.rs`, each `bridge/*` | Globals stay set once loaded. Home, Apps and Information are always filled; Library and Collections load on first visit (`ensure_library_loaded` / `ensure_collections_loaded` in `sync`); Sports loads on visit. So a neighbour can be empty the first time: use the §4.6 fallback (wallpaper + 150 ms fade) |
| F4 | Where the backdrop / art for Movie, Show and the collection poster reach the UI (`MoviePageState`, `ShowPageState`, `CollectionPageState`) | `rg -n "backdrop\|art\|poster" crates/app/src/bridge` | `MoviePageState.backdrop` / `has-backdrop` / `poster` / `collection-poster`; `ShowPageState.backdrop` / `has-backdrop`; `CollectionPageState.poster` / `has-poster` + `tint` (no backdrop: §6.8 fallback uses `tint`) |
| F5 | Where the version string shown in Settings comes from (the board's `v1.11.5` is sample) | `rg -n "CARGO_PKG_VERSION" crates/app/src` | `Dash.version`, set from `env!("CARGO_PKG_VERSION")` in `bridge/mod.rs` |

---

## Ground rules

- **Cargo on the Windows machine:** the agent may run `cargo` itself, always `-j 2`, one crate at a time, lightest first, never `--workspace`. Follow **[`../build-disk-space.md`](../build-disk-space.md)**:
  - `cargo check` (or `clippy`) when you only need to know it compiles; `build` / `run` / `test` only to run something.
  - Keep one build configuration for the whole branch: the dev loop is `--no-default-features --features ui-gnome`; switch to default features only for the final live test and the release build. Don't set `RUSTFLAGS` or `CARGO_TARGET_DIR`; keep the `[profile.dev]` debug settings.
  - Nothing but build output in `target/`; never commit `target/`, `dist/` or `releases/` binaries.
  - End of every session: `du -sh target` (Git Bash). Over 15 GB → `cargo sweep --installed`, `cargo sweep --time 7`, then `cargo clean` if still over. Never `rm -rf`.
- One commit per task (§11), in order. No refactors or `cargo fmt` outside touched lines.
- **Bind the same globals as the other UIs** (R10). **Nothing is computed per UI** except the pre-blurred wallpaper (§4.5) and the rail thumbnails (drawn, not captured).
- **Slint 1.18 limits:**
  - Not available: blur or CSS filters (pre-blur in Rust if blur is wanted), 3D, shaders, dashed borders, clip-path.
  - Fine: rounded rects, `drop-shadow-*`, linear and radial gradients, opacity, 2D translate / scale (`transform-scale`), `animate`, `clip` on rects.

---

# Part A — Plumbing (a new Dashboard UI)

## 2. `DashboardUi::Gnome`

```rust
// crates/core/src/config.rs
pub enum DashboardUi { #[default] Metro, Blades, Ps5, Orbit, Float, Paper, Gnome }
// ALL: add Gnome last
// as_str: "gnome"   name: "GNOME"   sub: "Workspaces · dash · windows"
// description: "Each section is a workspace: a dash on the left, workspace thumbnails on the right, tiled windows in between."
// parse: "gnome" => Self::Gnome
// next: Paper => Gnome, Gnome => Metro
```

Tests: `parse("gnome")`, TOML round-trip, `next()` cycles every variant, `ALL` has no duplicates, and `rg -n 'DashboardUi::|Skin::' crates/` shows no non-exhaustive match.

## 3. Features, build, wiring

| File | Change |
|---|---|
| `crates/app/Cargo.toml` | `ui-gnome = []`; add to `default` (the Windows release build and `packaging/windows/bundle.ps1` use default features, so this puts GNOME in the Windows build) |
| `crates/app/build.rs` | `("UI_GNOME","shell-gnome","gnome/shell.slint","stubs/gnome.slint")` |
| `ui/stubs/gnome.slint` | `export component GnomeShell inherits Rectangle { }` |
| `ui/laptop.slint` | `import { GnomeShell } from "@shell-gnome";` · mount when `"gnome"` · bg `#0E1220`, font `GnomeTheme.font` |
| `bridge/display.rs` | `DashboardUi::Gnome => cfg!(feature = "ui-gnome")` |
| `src/intro.rs` | `Skin::Gnome` (§8) |
| `src/tv_nav.rs` | `if ui == "gnome" { return gnome_tile_rects(laptop, page); }`; picker row index for GNOME (`0`, the Dashboard UI pill); rail ▲ ▼ handling (§4.6) |
| Settings pickers (all UIs) + first-run "Pick your dashboard" | one more card: **GNOME** · `Workspaces · dash · windows` (the shared picker in Part C draws it) |
| `GEMINI.md`, `docs/status.md`, `docs/windows.md` | default features list |

---

# Part B — GNOME UI

## 4. Foundation

### 4.1 Tokens (`ui/gnome/theme.slint`, `export global GnomeTheme`)

| Token | Value | Use |
|---|---|---|
| `wallpaper` | linear 170° `#1B2440 → #121829 (60%) → #0B0F1A` + radial `#3584E4` 50% at (40%, 20%) + radial `#E66100` 30% at (70%, 90%) | Desktop background (§4.5) |
| `bar` | `#000000` | Top bar |
| `panel` | `#00000080` | Dash and rail backgrounds |
| `window` | `#222226` | Window body |
| `headerbar` | `#2E2E32` | Window headerbar, boxed lists, cards inside windows |
| `sidebar` | `#2A2A2E` | (reserved; sidebars) |
| `raised` | `#38383E` | Settings menus, tiles |
| `button` | `#45454C` | Secondary buttons, off switches |
| `row-rule` | `#3A3A40` | 1 px rules between boxed-list rows |
| `text` / `text-2` / `text-3` | `#FFFFFF` / `#C8C8CE` / `#A8A8AE` | Primary / secondary / dim |
| `accent` / `accent-light` | `#3584E4` / `#99C1F1` | Primary buttons, focus ring, selected rows (`#3584E4` at 30%), kickers |
| `green` / `green-light` | `#57E389` / `#8FF0A4` | Leaf charge, watched ✓ |
| `live` / `live-light` | `#F66151` / `#F8B4AC` | LIVE dot and text, Quit |
| `amber` | fill `#E5A50A` at 22%, border at 55%, icon `#F8E45C` | Weather advisory |
| `sheet` | `#1C1C20` at 95% | Bottom / side sheets and widgets on the wallpaper |

**Corners:** windows 14, sheets 24 (top corners), widgets 24–32, buttons fully rounded (pill), list boxes 12, posters 10, app icons 20 (84 px) / 32 (140 px). **Shadow:** windows and sheets `0 18 44 #00000080`.

**Font:** **Inter** (GNOME's Adwaita Sans is built on it). Bundled: Light / Regular / Medium / SemiBold. **Add `Inter-Bold.ttf` and `Inter-ExtraBold.ttf`** (OFL, same licence file); the boards use 700 and 800 throughout.

### 4.2 Type scale

| Role | Size / weight |
|---|---|
| Hero title (What's On, Movie, Show, Collection) | 76–96 / 800 |
| Window title (Details: `Dune: Part Two`) | 38–44 / 800 |
| Big numbers (41°, 68%, scores) | 56–100 / 800 |
| Headerbar title | 17–20 / 700 (subtitle 14 / 400 `text-3`) |
| Section label in a window (`Up next`, `Next 5 days`) | 18 / 700 `text-2` |
| Caps label (`WEATHER`, `LIVE · NFL`) | 14–15 / 700–800, 1 px tracking |
| Row title / meta | 19–24 / 600 · 15–17 / 400 `text-3` |
| Button | 18–20 / 700 (primary) · 600 (secondary) |
| Top bar | 18–20 / 700 |

### 4.3 Shell (`ui/gnome/shell.slint`)

| Element | Spec |
|---|---|
| Top bar | y 0 → 52, `bar`. Left: `Activities` 18 / 700 + the current section name in `text-3` 500 (on a sub-page, its section: `Library` on Movie / Show, `Collections` on Collection page). Centre (x 760 → 1160): `Sun Dec 13   3:02 PM` 20 / 700 (CT, Time format setting). Right: weather icon + temp, battery icon + Leaf %, power icon (18 / 600). The Leaf % hides when Leaf is off |
| Dash | x 0 → 132, y 52 → 1080, `panel`, radius 0 24 24 0, padding 24 0, gap 16. Top: the **4 most recent apps** as 84 px rounded squares in brand colour with a short mark (`YTTV`, `N`, `D+`, `tv`; use the real app logos from `ui/shared/brand.slint` where they exist). **Fewer than 4 recent apps** (first run) → fill the empty slots with **random configured apps**, no repeats, picked once per launch. A 56 × 2 rule. **Screensaver**, **Sleep timer** (84 px, `raised`-dark `#3A3A40`, line icons). **No Search button** (Search is removed for now; the boards show one, leave it out). Bottom (pushed down): **Show all apps** (9-dot grid) → Apps workspace |
| Workspace rail | x 1620 → 1920, y 52 → 1080, `panel`, radius 24 0 0 24, padding 24, gap 18. One thumbnail per section, **252 × 124**, radius 10, a section-coloured mini layout (§4.4) with its name in a dark pill bottom-left (15 / 600; current 800). Current = **3 px white outline, offset 3**; others at 80% opacity. With the Sports tab on, 7 thumbnails at **252 × 112, gap 14**. Bottom: `▲ ▼ switch workspace` (15, `text-3`). **Mouse:** hover highlights a thumbnail (100% opacity + `accent-light` 2 px outline) but **does not switch**; **click switches**; the mouse wheel over the rail steps one workspace per notch (*default*). On a sub-page the parent section is current (§0) and clicking any thumbnail, the current one included, leaves the sub-page for that section |
| Content | x 160 → 1592, y 80 → 1052. Pages draw their windows / widgets here |
| Focus | Page default first. → from the page's rightmost item → the rail (on the current thumbnail). ← from the page's leftmost item → the dash. On the rail (keyboard / remote): ▲ ▼ moves focus **and switches workspace as focus lands** (§4.6), OK / ← → back into the page. Mouse hover over the rail does not switch (see Workspace rail). On the dash: ▲ ▼ moves, OK launches. Back on a section page → Home; on Home → the rail. Back on a sub-page → where you came from |
| Always mounted | `TvPlayerHud`, `TvDashboardPicker`, `QuickSwitchPicker`, `ClockFacePicker`, `TickerBar`, `ClockScreensaver` (when `TvUi.ambient`), Sleep warning |

### 4.4 Components (`ui/gnome/*.slint`)

| Component | Spec |
|---|---|
| `GnomeWindow` | radius 14, `window` fill, shadow. **Headerbar** h 52 (h 64 when it holds a switcher, back button or subtitle), `headerbar` fill, centred title (+ optional subtitle), optional left slot (back button) and right slot |
| `GnomeBoxedList` | radius 12, `headerbar` fill, rows separated by 1 px `row-rule`. Selected / focused row: `accent` at 30% fill + 3 px `accent` outline inset (−3) |
| `GnomeButton` | Pill. Primary: `accent` fill, white 700. Secondary: `button` fill (or white 18% on art), 600. h 52–56, padding 0 28–34. Focus: 3 px `accent-light` outline, offset 3 |
| `GnomeBackButton` | Headerbar button: `button` fill, radius 10, h 44, `‹` chevron icon + label (`Library`, `Back`). On art: a dark pill (`#0000008C`, radius 24, h 48) |
| `GnomeViewSwitcher` | libadwaita view switcher: buttons h 44, radius 10; current = white 14% fill + 800 weight |
| `GnomeSegmented` | Two-way switch (Movies \| TV Series, Scoreboard \| Competitions): track `#1E1E22` radius 12 padding 4; current = `accent` fill radius 8 |
| `GnomePoster` | radius 10, art fill, title in white 800 bottom-left on art (when no art); optional progress bar (5 px, bottom), number (Start watching), ✓ badge. Focus: 4 px `accent` outline, offset 3. Caption under it: year (movies) or `2022 · 2 seasons` (shows), 14–16 `text-3` |
| `GnomeAppIcon` | Rounded square (84 / 140 px), brand colour, short mark or logo |
| `GnomeSwitch` | 56 × 32 track (`accent` on / `button` off), 26 px white knob |
| `GnomeRailThumb` | 252 × 124 (112): fill = linear 160° `#2A3A64 → #3A2A58`, 2–3 white 50% blocks showing the section's chosen layout (see the boards' `ws` arrays), name pill |
| `GnomeSheet` | Bottom sheet: radius 24 24 0 0, `sheet` fill, a 64 × 6 grab handle at top centre (decorative). Side sheet: radius 24 |
| `GnomeSlotList` | A fixed-slot vertical list / grid for everything that can overflow: focus stays in view, hold-↓ accelerates, the **mouse wheel scrolls** it. **There is no shared component for this yet**: build it in `ui/gnome/` from the slot pattern in `ui/orbit/browse.slint` / `ui/orbit/show.slint` |

### 4.5 Wallpaper and backdrops

- **Wallpaper:** the gradient in §4.1, drawn with Slint gradients (no image needed). It is the same on every section page.
- **Detail pages:** Movie, Show and Collection page put the title's **backdrop** (Collection page: the **collection poster**, §6.8) in place of the wallpaper, behind everything except the top bar, dash and rail. When there is no art, use a gradient from the poster tint (`card_tint()` in `crates/app/src/tint.rs`).
- **Blur (optional, *default* off):** GNOME's overview blurs the wallpaper; the chosen boards don't need it. If added later, pre-blur once in Rust like `float/frost.rs`.

### 4.6 Workspace switching

- The sections sit in a **vertical stack** in rail order. Switching (a click on a thumbnail, the wheel over the rail, ▲ ▼ on the rail, LB / RB, PageUp / PageDown) **slides the content area vertically**: the old page moves out up (going down the rail) or down (going up), and the new one comes in from the other side. Use `y` animation over **280 ms**, `ease-in-out`. The top bar's section name and the rail outline update at the start.
- Only the content area slides; the top bar, dash and rail stay put.
- If F3 says only the current page is loaded, slide a **blank wallpaper** in front of the new page and fade the new page's windows in (150 ms) when its data is ready. Don't block the switch on data.
- **As built:** pages are mounted one at a time (`if TvUi.screen == …`), so only the **incoming** workspace slides (from below going down the rail, from above going up); the outgoing one is gone at once. The direction comes from `GnomeNav.current-ws` changes in `shell.slint`, so every switch slides, including opening Movie / Show from Home (Home → Library) and Back.
- Holding ▲ / ▼ on the rail steps one workspace every 300 ms; the slide for skipped workspaces is cut short (jump to the last). Fast wheel notches do the same.
- Switching from a sub-page (Movie, Show, Collection page) closes it; the slide starts from the sub-page.
- With the Sports tab off, Sports isn't in the rail and is skipped.

---

## 5. Home (board `GnomeTiled`)

Three windows in a grid: columns **840 | rest**, rows **560 | rest**, gap 16.

| Window | Spec |
|---|---|
| **What's On** (x 160, y 80, 840 × 972, rows 1–2) | Headerbar `What's On`. Body: the title's backdrop (art; else tint gradient) with a dark fade at the bottom. Bottom-left: `RESUME · 32 MIN LEFT` (`accent-light` 17 / 700), title 76 / 800, `S4 · E3 · Hello Goodbye` 22, the episode summary (18, `text-2`, max 3 lines), progress bar (6 px, `accent`), **Resume** (primary, default focus) · **From start** · **Show page** (Movie page for a movie) |
| **Up next** (x 1016, y 80, 576 × 560) | Headerbar `Up next`. 4 rows h 104: 80 px thumb (radius 10) + title 24 / 700 + meta 17 `text-3` (`S3 · E6 · 18 min left`, `Movie · 2017 · 1 h 12 m left`). OK resumes |
| **Information** (x 1016, y 656, 576 × 396) | Headerbar `Information`. Two cards (`headerbar` fill, radius 16): `WEATHER` + `41°` 64 / 800 + `Cloudy, rain after 9 pm` + `H 46° · L 33°`; `LEAF` + `68%` + 12 px charge bar (`green`) + status (`Not charging` / `Charging · 75% in ~40 min`). The Leaf card hides when Leaf is off (Weather widens). OK → Information workspace |

What's On idle (nothing to resume): the window shows the idle suggestion text on the wallpaper gradient; the buttons hide and default focus goes to Up next.

Focus: **Resume** default · → From start → Show page → Up next rows · ↓ from Up next → Information · ← from What's On → dash · → from Up next / Information → rail.

## 6. Pages

### 6.1 Apps (board `GnomeAppsTiled`)

Two windows: **840 | rest**, gap 16.

| Window | Spec |
|---|---|
| **All apps · A–Z** | Boxed list, rows h 84: 60 px app icon + name 22 / 600 + `›`. All installed / configured apps A–Z; more than fit → `SlotList` (↑ ↓) |
| **Last used** | Big 160 px icon, name 36 / 800, `Opened 2 h ago`, **Open** (primary). Then `Recent`: a boxed list of the next 3 recent apps (56 px icon, name, `Yesterday` / `Thursday` / `Dec 9`). Not enough history → the same random fill as the dash (no "Opened" line for filled ones) |

Focus: the A–Z list; → Last used card → Recent. OK launches + `push_recent`.

### 6.2 Information (board `GnomeInfoTiled`)

Two windows, equal width, gap 16.

| Window | Spec |
|---|---|
| **Weather** | 120 px weather icon + `41°` 100 / 800 + `Cloudy, rain after 9 pm` 22 + `H 46° · L 33° · feels like 36°`. `Next 5 days`: boxed list rows h 76 — day (`Mon`, 20 / 700), condition, low, a **160 px temperature bar** (blue → yellow gradient, positioned on a common scale), high. **Advisory** below the list (only when active): amber box with a warning icon, title 18 / 700 and time range |
| **Leaf** | A 340 px **charge ring** (24 px stroke, `green` arc on `#3A3A40`, starting at 12 o'clock) with `68%` 88 / 800 and the state (`Charging` in `green-light`; `Not charging`, `Done`, `Offline`) in the middle. Three chips: **75 % · 85 % · 100 %** with their ETA (`in ~40 min`) — only while charging; reached ones show ✓. Boxed list: `Last checked · 10:42 AM`, `Alerts · at 75% · 85% · 100%`, **Check now** (`accent-light`) with `10 min between checks` (disabled with a countdown inside the cooldown) |

Leaf states and the check / cooldown rules follow the Information spec (manual checks only, 10-minute cooldown, milestone alerts). Leaf off → the Leaf window shows a short "Leaf is off · Settings › Accounts" message. Focus: Check now (the only focusable item); Back → Home.

### 6.3 Library (boards `GnomeLib1Movies`, `GnomeLib1TV`)

Two windows: **900 | rest**, gap 16.

| Window | Spec |
|---|---|
| **Shelves** | Headerbar h 64 with a `GnomeViewSwitcher`: **Movies · TV Series · Browse all** (Movies current every time Library opens). Body: **three shelves** stacked, each a title (20 / 700) + `See all ›` (`accent-light`) + **6 posters 130 × 195** (gap 14) with the year under each. Movies: **Continue watching** (with progress bars), **Recently added**, **Recently released**. TV: **Continue watching**, **Start watching** (numbered **1–6** on the posters), **Recently released** (caption `2025 · S2`) |
| **Details** (follows focus) | Headerbar `Details`. Backdrop band h 300 fading into the window; kicker (`RECENTLY ADDED · PART-WATCHED`), title 44 / 800, `2024 · 2 h 46 m · PG-13 · Sci-fi`, summary (4 lines max), progress + `58 min left` when part-watched. **Resume** / **Play** (primary, full width) · **From start** · **Movie page** (TV: **Play S1 · E1** · **Show page** · **Trailer**) |

Focus: first poster of the first shelf · ← → along a shelf · ↑ ↓ between shelves (keep the column) · ↑ from the top shelf → view switcher · → from the last poster → Details buttons · OK on a poster → Movie / Show page · `See all ›` → that shelf as a full grid in the same window (scrolls ↓). Shelves never scroll sideways: 6 is the limit, `See all` shows the rest.

### 6.4 Browse all (boards `GnomeBrowse1`, `GnomeBrowse1TV`)

Three windows: **208 | rest | 380**, gap 16.

| Window | Spec |
|---|---|
| **A–Z** | Headerbar `A–Z`. **All · # · A … Z** in two columns of 84 × 54 cells (radius 10, 20 / 600); current = `accent` fill + 800 |
| **Results** | Headerbar h 64: **‹ Library** back button (left), title `Browse all · Movies` + subtitle `D · 84 movies` (centred), **Movies \| TV Series** `GnomeSegmented` (right). Grid of posters **150 × 225**, 5 across, year (or `2017 · 3 seasons`) under each; scrolls ↓ |
| **Details** | As Library's Details (kicker, title 38 / 800, meta, summary, progress) with **Resume / Play** and **Movie page** (TV: **Play S1 · E1** · **Show page**) |

Data: **All = 10 random titles shown A–Z**; a letter = every title under it. Focus: results; ← from the first column → A–Z (OK reloads, debounce 300 ms); Back → Library (same as ‹ Library).

### 6.5 Movie page (board `GnomeMovie3`)

The movie's **backdrop replaces the wallpaper** (§4.5). No window on top.

| Area | Spec |
|---|---|
| Back | Dark pill `‹ Back` at the content's top-left |
| Title block (x 184, y 176, w 1000) | Kicker `PART-WATCHED · 58 MIN LEFT`, title **96 / 800**, `2024 · 2 h 46 m · PG-13 · Sci-fi, Adventure`, summary (2 lines), progress bar (600 px), then **Resume** (primary, default focus) · **From start** · **Trailer**. Text has a soft shadow over the art |
| Bottom sheet (y 612 → 1052, full content width) | `GnomeSheet`, three columns **1fr | 1fr | 360**: **Cast & crew** (boxed list, rows h 62: 48 px avatar circle — Plex photo, else initials — + name + role; director and composer included), **Trailer & extras** (rows h 62: 80 × 46 thumb with ▶ + title + kind; OK plays in mpv), **Collection** (card: collection poster 120 × 180, name, `2 movies · 2021–2024`, `Open collection ›`; hidden when none, the other two widen) |

Focus: **Resume** · → across the buttons · ↓ into the sheet (first column) · ← → between columns · lists scroll ↑ ↓.

### 6.6 Show page (boards `GnomeShow1`, `GnomeShow1Seasons4`)

The show's **backdrop replaces the wallpaper**.

| Area | Spec |
|---|---|
| Back | `‹ Back` pill |
| Title block | Kicker `CONTINUE · S2 · E5 · 22 MIN LEFT`, title **84 / 800**, `2022 · 2 seasons · 19 episodes · TV-MA · Drama, Sci-fi`, summary, then **Resume S2 · E5** (primary) · **From S1 · E1** · **Trailer** |
| Bottom sheet (h 520) | Columns **150 | rest | 380**. **Seasons:** a **2-across grid of 64 × 96 season posters** (each season's own Plex poster), label `S1` on the poster, `2022 · 9 eps` under it, ✓ on fully watched seasons, current = 3 px white outline; more seasons add rows and the column scrolls ↓ (**the same grid for every show**). **Episodes:** `Season 2 · 10 episodes · 4 watched` + boxed list rows h 50–58: number + title + `✓ Watched` (`green-light`) / `22 min left` (`accent-light`) / `—`; the next episode is focused when the page opens. **Episode panel:** `Episode 5`, still (h 200, radius 12), title 22 / 800, summary (2 lines), progress |

Opens on the season with the next episode. Focus: **Resume** · ↓ into the episode list (lands on the next one) · ← → Seasons grid (OK changes season; episodes reload) · OK on an episode plays it.

### 6.7 Collections (board `GnomeColl1`)

Two windows: **900 | rest**.

| Window | Spec |
|---|---|
| **Collections** | Headerbar `Collections` + `42 collections · A–Z`. Grid of **Plex collection posters 170 × 255**, 4 across, with `7 movies · 1979–2024` under each; scrolls ↓ |
| **Details** (follows focus) | Poster 140 × 210 + name 36 / 800 + `7 movies · 1979–2024` + `3 watched` (`green-light`). **Open collection** (primary, full width) **directly under that block, above the list**. Then a boxed list of the collection's movies (title + **year**), release order; long collections scroll inside the list |

Focus: the grid; → Details (Open collection first). OK → Collection page.

### 6.8 Collection page (board `GnomeCollPage3`)

| Area | Spec |
|---|---|
| **Poster panel** (x 160 → 936, full height, radius 24) | The **Plex collection poster fills the whole panel** (`image-fit: cover`, cropped to fit). A dark fade over its lower ~560 px. Top-left: `‹ Collections` pill. Bottom-left over the fade: kicker `COLLECTION · NEXT UNWATCHED: ALIEN RESURRECTION`, name **96 / 800**, `7 movies · 1979–2024 · 3 watched · in release order`, a 420 px watched bar (`green`), **Play Alien Resurrection** (primary, default focus; "Play next" when the next one hasn't started, "Resume" when part-watched) |
| **Side sheet** (x 952 → 1592, full height) | Movies **grouped by decade** (`1970s`, `1980s` … 15 / 800, a rule under it), **4 across**, posters 124 × 186, **year** under each (+ ✓ when watched). Scrolls ↓; built for collections of hundreds |

The poster stays put while the sheet scrolls. No poster → the backdrop of the first movie, else a tint gradient. Focus: Play · → into the sheet (lands on the next unwatched) · OK plays (resume if part-watched); Back → Collections.

### 6.9 Sports (boards `GnomeSports3`, `GnomeSports3Comp`)

Only when `SportsSettings.tab-visible` (rail shows 7 workspaces). No windows: widgets on the wallpaper.

| Area | Spec |
|---|---|
| Top row | **Filter pills** (h 48, wrap): Scoreboard → leagues with games today (**All** first, `accent` when current); Competitions → event types (**All · Golf · Tennis · Motorsport · MMA · Boxing**, only types with events). Right: **Scoreboard \| Competitions** `GnomeSegmented` |
| Live (3 across, h 260 / 280) | Scoreboard: widget per live game: `● LIVE · NFL · Q3 · 8:21` (`live-light`), team · **score 64 / 800** · team, `Open for the box score`. Competitions: event name, status line (`Round 4`, `Set 3 · 4–3`, `Lap 41 of 58`) and the top 2–3 (position, name, score / gap). More than 3 → a second row (scrolls ↓) |
| Upcoming / Final (two widgets side by side) | Boxed lists rows h 64: matchup (`Eagles at Cowboys`) or event name + league / type underneath, time (CT) or `Final` on the right. Final games drop off after the usual window |

No live games → the Upcoming / Final widgets move up. Focus: first live widget (else first upcoming) · ↑ → pills · ← → across widgets · OK opens the game (`Scoreboard.open-url`, as the other UIs).

**As built:** Competitions has no live leaderboard data (golf, tennis, …), so it shows the events schedule (`Sports`: schedule pills, one widget listing every game with its time, day, league and TV, paging at the list ends). Up to 7 pills show. More than 3 live games: one row of 3 at a time, ↓ / the wheel scrolls to the next row ("Live 1 of 2 ↓"). Opens on Scoreboard the first time per launch; Final also lists postponed games. Fixed on the way: league pills (`c:sport|league`) emptied the shared grouped scoreboard in every UI (`scoreboard_view::build_view`).

### 6.10 Search

**Removed for now.** No dash button and no page. `Page::Search` is never reached in GNOME; `gnome_tile_rects()` returns nothing for it.

---

## 7. Settings (board `GnomeSettings2`)

One **quick-settings panel** (w 1180, radius 36, `#242428` at 94%, centred in the content area, padding 36). **The option list is identical to Metro and Paper**; only the look differs.

| Area | Spec |
|---|---|
| Header | `Settings` 28 / 800. Right: a version pill (`tvdash v1.16.0`, the real version, F5) and a **red power button** (52 px circle, `live` at 20%) = **Quit tvdash** |
| `DISPLAY` | 3-column grid of pills h 88 (radius 44): **menu pills** (`raised`, name 19 / 700 + value 14 `text-3` + `›`) for **Dashboard UI** (`GNOME · opens Choose a dashboard`), **Theme**, **Time format**, **Screensaver clock face**, **Display layout**; **toggle pills** (icon + name + state; `accent` when on, `button` when off) for **Sleep warning** and **Startup animation** |
| `MORE SETTINGS` | 3-column tiles h 110 (radius 20, `raised`): icon + name + summary — **Accounts** (`Plex · Leaf · Weather · MyNewsFeed`), **Streaming sites**, **Sports & Ticker**, **Server**, **Diagnostics**, **What's new**. OK opens that section as a **window** in the content area (`GnomeWindow` + boxed lists with `GnomeSwitch`es), with a `‹ Settings` back button in its headerbar |

- **Dashboard UI:** OK opens the shared **Choose a dashboard** picker (Part C). Back or the picker's ‹ Back button returns here with focus on the pill.
- **Theme / Time format / Display layout:** OK cycles, the same as the other UIs.
- **Screensaver clock face:** OK opens the shared `ClockFacePicker`.
- **Startup animation:** OK toggles; a **Preview** action replays it (long-press OK or a small `Preview` button on the pill when focused).
- **Theme in GNOME (decided):** GNOME has one dark look. The Theme pill still sets the shared theme and shows its value; no extra note.
- **Quit:** OK on the power button shows a centred dialog in GNOME style: `Quit tvdash?`, the what-stops line, **Cancel** (focused first) · **Quit** (`live` fill). Back = Cancel. Existing `request_quit` path.

Focus: Dashboard UI pill · arrows across the grid · ↑ from the top row → the power button.

**As built:** Sleep warning is a menu pill that cycles 30 s / 60 s / 2 min (it has no off state), so it is not a toggle. The Preview button always shows on the Startup animation pill. Windows: **Accounts** puts each account's buttons on its row, and when one is set up, an inline text field with Save · Cancel appears under the list; Weather units and location search sit on the right. **Streaming sites** has `+ Add site` and `Clear recent apps` in the headerbar, and 12 rows scroll. **Sports & Ticker** has the Sports workspace switch plus the shared ticker pane. **Server** has `Scan all` plus a row per library (OK scans it). **Diagnostics** has `Run setup again`, the service rows and the paths. **What's new** shows four release cards at a time. Back closes a window to its tile and closes the Quit dialog to Cancel. Switching workspaces closes both.

---

## 8. Startup animation — G2 → G3 (board `GnomeStartup23`)

`Skin::Gnome` on the existing `IntroGate`. The finished Home is the end frame.

| Stage | Time | What moves |
|---|---|---|
| Logo | 0 → 2.1 s | Black screen; centred **tvdash logo tile** (120 px, radius 30, `accent`) + `tvdash` 48 / 800 + **three dots** pulsing (opacity 0.25 ↔ 1, 0.9 s, staggered 0.2 s). The group fades in 0 → 0.25 s (scale 0.9 → 1) and out 1.5 → 2.1 s (scale 1 → 1.05) |
| Hold | at 1.5 s, while Home data isn't ready (max `startup.max_hold_secs`) | **The whole timeline pauses** before the logo fades out; the logo and dots keep pulsing. When Home is ready it carries on from 1.5 s, and every later time below shifts by the wait |
| Rail in | 1.8 → 2.2 s | The workspace rail and the wallpaper fade in |
| Sweep | 2.1 → 4.7 s | The content area **slides up through every workspace** from the bottom of the rail to Home (Settings → Collections → Library → Information → Apps → Home), `cubic-bezier(.6, 0, .2, 1)`. Each passing workspace shows its wallpaper with its **name** (96 / 800, white 85%) — not live pages. An `accent` outline climbs the rail in step and lands on Home |
| Bars | 4.2 → 4.8 s | Top bar slides down from y −56; dash slides in from x −140 (`cubic-bezier(.2, .8, .2, 1)`) |
| Windows | 4.5 → 5.3 s | Home's three windows settle: opacity 0 → 1, y +30 → 0, 0.5 s each, staggered 0.15 s |

```rust
// src/intro.rs
Skin::Gnome => (Duration::from_millis(1500), Duration::from_millis(3800)), // logo_len (logo + dots, up to the hold point), reveal_len (logo fade-out 1.5 → 2.1 s, rail, sweep, bars, windows → 5.3 s)
```

The `IntroGate` already holds between `logo` and `reveal` until Home data is ready, so ending `logo_len` at 1.5 s gives the §8 pause for free. The intro layer draws reveal times relative to 1.5 s.

- Movement is `x` / `y`, `opacity` and `scale` only.
- With the Sports tab on, the sweep passes Sports too (same total time).
- Settings › Startup animation **Off** goes straight to Home; **Preview** replays it.

**As built** (`ui/gnome/intro.slint`, plus offsets in `shell.slint` and `home.slint`): Slint `animate … delay` keyed off `Intro.stage`, with no per-frame Rust. Things only animate on the way in; going back to `idle` for a Preview snaps them hidden. The sweep lands on the **current** workspace, which is always Home at startup. From Settings (Preview), it runs the other way, Home → Settings, so it never stands still, and the next workspace always comes in from below. The workspace it lands on is the live page; Home's windows stay hidden until they settle. On a **debug** build, the first seconds after the window opens are busy, so the logo can be missed. Check it on the release build (task 13).

---

# Part C — Shared change: the "Choose a dashboard" picker (all UIs)

Board `GnomePicker` (drawn in the GNOME frame; the picker itself keeps the shared `Theme` look).

## 9. Picker: Back button and rows of four

`ui/shared/dashboard_picker.slint` and `tv_nav.rs` (`dashboard_picker_rects`, `pop_picker`).

| Change | Spec |
|---|---|
| **‹ Back button** | New on-screen button at the **top-left** (x 96, y 120; h 52, radius 12, `Theme.surface` fill, `‹` chevron + `Back` 20 / 600). Same as the Back key: `pop_picker()`, returns to Settings › Display with focus on the Dashboard UI row; nothing changes. Hover = focus; click = OK. Focus: ↑ from any tile in the top row → Back; ↓ from Back → the current UI's tile |
| **Rows of four** | With **more than 4 UIs**, lay tiles out in **rows of 4** instead of shrinking them into one row: tile **410 × 330** (preview 410 × 160), gap 22, rows starting at y 300 (2 rows for 5–8 UIs: 300 → 982, inside 1080). The last row is left-aligned. With 4 or fewer, keep today's single row of 420 × 600 tiles. Expected count: Metro, PS5, Orbit, Float, Paper, GNOME = 6 (+ Blades when built, + the Steam Deck card on a Deck), so never more than 2 rows |
| Focus map | `dashboard_picker_rects()` returns the grid rects (+ the Back button rect). ← → move within a row, ↑ ↓ between rows (keep the column, clamp to the last tile) |
| Hint bar | `OK Switch · ‹ › ▲ ▼ Pick · Back Cancel` |
| Previews | Add a **GNOME** preview (shapes: dark blue wallpaper, a black top strip, a narrow left column, a right column of small thumbs, two dark windows) |

This applies to the picker as opened from **every** UI (Metro, PS5, Orbit, Float, Paper, GNOME) and from first-run setup if it uses the same page. The ‹ Back button and every tile are clickable (hover = focus).

---

## 10. Open questions

| # | Question | Default |
|---|---|---|
| 1 | Theme row in GNOME | **Decided:** shared setting, GNOME stays dark, pill stays as is |
| 2 | Live rail thumbnails (scaled copies of each page) | **No:** drawn mini-layouts (cheap, always readable) |
| 3 | Blurred wallpaper | **Off** (§4.5); add later with a pre-blur if wanted |
| 4 | Real app logos on the dash / Apps | **Yes where `brand.slint` has them**, else brand colour + short mark as on the boards |
| 5 | Very long titles on Movie / Show / Collection | Shrink to fit one line down to 64 px, then wrap to 2 lines |

---

## 11. Task list

1. **Find-first table** (§1.1), committed.
2. **Plumbing** (§2–§3): `DashboardUi::Gnome` + tests · `ui-gnome` feature + stub · build.rs · laptop.slint · `enabled_uis()` · first-run card · `Skin::Gnome` · `gnome_tile_rects()` skeleton.
3. **Shared picker** (Part C, §9): Back button, rows of four, focus map, GNOME preview. Check it from every UI.
4. **Foundation** (§4): tokens, Inter Bold / ExtraBold, shell (top bar, dash, rail), components, workspace switching (§4.6).
5. **Home** (§5).
6. **Apps, Information** (§6.1–6.2).
7. **Library, Browse all** (§6.3–6.4).
8. **Movie page, Show page** (§6.5–6.6), backdrops as background.
9. **Collections, Collection page** (§6.7–6.8).
10. **Sports** (§6.9). (Search is removed, §6.10.)
11. **Settings + Quit** (§7).
12. **Startup** (§8).
13. **Polish & release:**
    - Check the focus map for every page, the rail and the dash.
    - Check the whole UI **by mouse alone** (hover = focus, click = OK, wheel scrolls; the rail switches on click, not hover), then by remote alone. Check hold-arrow on every list, grid and the rail.
    - Check at 1080p, 1440p and 4K.
    - Check that toasts, the Sleep warning, the Up Next modal and the ticker are readable over every page.
    - Tests, lightest first: `cargo test -j 2 -p tvdash-core`, `cargo test -j 2 -p tvdash-widgets`, `cargo test -j 2 -p tvdash -- --test-threads=1`.
    - Live test on Windows: `cargo run -j 2 -p tvdash --no-default-features --features ui-gnome -- --windowed --layout tv`, then with default features.
    - **Minor** version bump in `Cargo.toml`, `CHANGELOG.md`, `docs/windows.md`, `docs/status.md`, `releases/README.md` (and `docs/fedora.md`, `docs/ubuntu.md`, `docs/fedora-install.txt`, which carry the version too).
    - Release is the **Windows build**: `cargo build --release -j 2`, then `powershell -ExecutionPolicy Bypass -File .\packaging\windows\bundle.ps1 -Zip`. Only when Jason says to go. The Linux RPM only if Jason asks.
    - End of session: the `target/` size check from Ground rules (`../build-disk-space.md`).
14. **Windows installer** (added 2026-12-13): a Windows installer `.exe` for the app, built after task 13's release build. It installs the bundle `packaging/windows/bundle.ps1` makes. Choose the installer tool and what it does (Start menu shortcut, uninstaller, per-user or per-machine) when this task starts. Only build it when Jason says to go.

## 12. Done when

- [ ] Settings › Display (and first-run setup) offers GNOME from every UI; the choice survives a restart.
- [ ] Every tab and sub-page opens in the GNOME look; nothing falls back to another UI.
- [ ] The top bar, dash and workspace rail are on every page; ▲ ▼ on the rail (and LB / RB) switches section with a vertical slide; Sports appears in the rail only when its tab is on.
- [ ] Home, Apps, Information, Library, Browse all and Collections use tiled windows; Movie, Show and Collection pages use the title's backdrop / poster as the background with sheets on top.
- [ ] Library opens on Movies; every movie shows its year; seasons use the 2-across grid on every show; Collections' Details has Open collection above the list; the Collection page poster fills the left side.
- [ ] Settings has the same options as the other UIs; Dashboard UI opens the shared picker.
- [ ] The shared picker has a working ‹ Back button and shows 5+ UIs in rows of four, in every UI.
- [ ] Every hoverable element shows its focus look on hover; hover + click behaves like focus + OK; nothing scrolls sideways.
- [ ] The G2 → G3 intro plays with the §8 timings, holds only while loading, and Preview replays it.
- [ ] Looks right at 1080p, 1440p and 4K; works by mouse alone and by remote alone, on the Windows machine.
- [ ] The dash has no Search button; with little history the dash and Apps › Recent are filled with random apps.

---

## Change log

| Date | Change |
|---|---|
| 2026-12-13 | Spec created from the GNOME canvas page: new UI where sections are workspaces (top bar, dash, vertical workspace rail, tiled windows); picks Home C, Apps 2, Information 1, Library 1, Browse all 1, Movie 3, Show 1 (season grid), Collections 1 (Open above the list), Collection page 3 (poster fills the left), Sports 3, Settings 2, startup G2 → G3; shared picker gets a Back button and rows of four |
| 2026-12-13 | Review answers: Windows 11 is the target (GNOME in default features, Windows bundle is the release); agent may run cargo on Windows under `build-disk-space.md`; mouse first (rail switches on click, not hover; wheel scrolls); Movie / Show belong to Library, Collection page to Collections; Search removed; dash fills with random apps; startup pauses at the logo until Home is ready; Blueprint dormant and dropped from the spec; sports alerts gone (Leaf alerts stay); fixed base commit, `SlotList` (doesn't exist: build `GnomeSlotList`), Deck wording and the tint helper (`card_tint`) |
