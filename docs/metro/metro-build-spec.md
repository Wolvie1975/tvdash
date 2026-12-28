# tvdash — Metro dashboard UI (replaces Classic): build spec for a coding agent (2026-12-10)

> Pictures, mockups and sample code named here were removed from the repo on 2026-12-27. To get them back: `git restore --source=22fe4c0 -- docs/metro`. This also restores the old text of this spec.

**What it is:** a Windows Phone–style dashboard: black background, huge thin **pivot headers** that run off the right edge, square **live tiles** in brand and accent colours, and plain thin text everywhere else. **Metro replaces Classic.** Jason's words: "it's basically an evolution of it." Classic's code is removed in this spec; anyone who had `classic` saved lands on Metro.

- **Concepts:** design canvas https://claude.ai/artifact/UvukvM4dDzbzDCyiYd5Q1F, page **Metro**. The markup of every Metro artboard is copied into `concepts/` with a `.png` picture of each, and `concepts/README.md` says which screen each one is. Titles, scores, weather and times in the concepts are sample data.
- **Base:** `development` at `4b4cc64` (v1.13.0) or later. Branch: `feature/metro-ui`.
- **Do this spec first.** Blueprint and Paper (specs since removed) are new UIs that build on Part A here (the shared moves and the new `DashboardUi` plumbing).
- Sizes are px at **1920×1080**. Scale with `TvUi.u` as on every other page. For any size this spec doesn't give, **read the board's markup** (`concepts/*.dc.html`): every element is inline-styled in px at 1920×1080.

---

## 0. Decisions (all made by Jason unless marked *default*)

| Topic | Decision |
|---|---|
| Classic | **Removed.** Metro takes its place as the default UI and the fallback for unknown or old values (`"classic"` → Metro) |
| Look | Black `#000000`, white text, Open Sans Light, one **accent** colour (default blue `#1BA1E2`). Square corners everywhere. No shadows, no blur |
| Navigation | **Pivot**: the current section's name is first and white, the others follow in grey at the same size and run off the right edge. ← → on the pivot changes section |
| Home | **Board "MetroCombo"** (B with A's What's On + two tiles): What's On live tile over the Information and Just added tiles · up next list · 3×3 app tiles · **Sports live tile** · Search / Screensaver / Sleep timer links |
| Sports live tile | Shows **how many games are live**, slides through each live game, opens the Scoreboard. Shown **only when the Sports tab is on AND at least one game is live**; otherwise **hidden, no placeholder** |
| Apps | A–Z in two columns with **brand-colour squares and no letters on them** ("we don't need to worry about the letters beside the apps") plus a Last played tile |
| Library | **Movies is the first sub-pivot and the default** every time Library opens. Sub-pivot `movies · tv series · browse all` |
| Collections | Tiles use the **Plex collection poster** (the collection's `thumb`: custom art or Plex's mosaic). The title runs **up the left edge, rotated** (like Paper's WEDNESDAY), over a dark fade |
| Movies | **Release year on every movie** in every list and collection page row; in poster grids it's in the focused title's detail (as on the boards) |
| Settings | **Same options as Blueprint and Paper** (§9); only the look differs |
| Startup | **M3 "Accent wipe"** (board `StartupM3`, §10) |
| Scrolling | **Vertical only.** Nothing scrolls sideways. (The pivot is a section switcher, not a scroller: it re-orders the header words; content never slides sideways) |
| Hover | **Hover = focus.** The air mouse gets the exact focus look on every target; hover moves focus, click = OK |
| Follows / alerts | **Gone app-wide** (ticker spec Part B). No ★, no "following" anywhere |
| Time zone | **Central Time** (`America/Chicago`) for every time shown, as elsewhere |
| Steam Deck (`ui-deck`) | Out of scope; unchanged |

---

## 1. What was checked while writing this

Checked against `development` at `4b4cc64`. Re-check anything that has moved.

| # | Fact | Where |
|---|---|---|
| R1 | `DashboardUi { #[default] Classic, Blades, Ps5, Orbit, Float }` with `ALL`, `as_str`, `name`, `sub`, `description`, `parse` (unknown → Classic with a `warn!`), `next`, `label`. Config default `dashboard_ui: DashboardUi::Classic` (~line 891); tests ~1241–1264 (`Classic.next()==Blades`, `Float.next()==Classic`, `parse("unknown-ui")==Classic`) | `crates/core/src/config.rs` |
| R2 | Features: `default = ["ui-classic","ui-ps5","ui-orbit","ui-float","ui-deck"]`, `ui-blades` off | `crates/app/Cargo.toml` |
| R3 | `build.rs` maps each feature to a Slint library: `("UI_CLASSIC","shell-classic","tv/shell.slint","stubs/classic.slint")` and the same for blades (`v3/`), ps5, orbit, float, deck; asserts at least one is on | `crates/app/build.rs` |
| R4 | `ui/laptop.slint` imports `TvShell` from `@shell-classic` and mounts each shell with `if !FirstRun.active && !DeckUi.active && Display.dashboard-ui == "x": XShell {}` | `crates/app/ui/laptop.slint` |
| R5 | **Shared Classic files used by other UIs:** `ui/tv/player_hud.slint` (`TvPlayerHud`) and `ui/tv/dashboard_picker.slint` (`TvDashboardPicker`) are imported by `ui/{orbit,ps5,float,v3}/shell.slint`. `player_hud.slint` imports `IconTile` from `ui/tv/tile.slint` | `rg -n '"\.\./tv/' crates/app/ui` |
| R6 | `enabled_uis()` uses `cfg!(feature = …)`; `usable_ui()` falls back to `enabled.first()` or Classic; `dashboard_choices()` feeds Settings and first-run | `crates/app/src/bridge/display.rs` |
| R7 | Intro: `enum Skin { Tiles, Blades, Ps5, Orbit, Float }`, `From<DashboardUi>` (Classic → Tiles), `logo_len` / `reveal_len` per skin (Tiles 2400 / 1300), `IntroGate` stage machine; tests use `Skin::Tiles` (~lines 367–401) | `crates/app/src/intro.rs` |
| R8 | Focus maps: `tile_rects()` dispatches blades / ps5 / orbit / float and **falls through to Classic's rects** for everything else (~line 1799). `ui == "classic" \|\| ui == "blades"` at ~651; picker tile per UI at ~661 (`Classic => 13`); test config at ~3754 uses Classic | `crates/app/src/tv_nav.rs` |
| R9 | Pages: `Page { Home, Apps, Information, Library, Show(String), Movie, Collection(String), Collections, Sports, Search, Settings, DashboardPicker, QuickSwitchPicker, ClockFacePicker }` | `crates/app/src/shell_tv.rs` |
| R10 | Classic's shell mounts `TvSearch` for `TvUi.screen == "search"`; Orbit and PS5 have their own Search page; Float has none | `ui/tv/shell.slint`, `ui/{orbit,ps5}/search.slint` |
| R11 | Every shell draws `TickerBar {}` and `if TvUi.ambient: ClockScreensaver {}` from `ui/shared/` | `ui/float/shell.slint` |
| R12 | Fonts live in `assets/fonts/` and are imported from the theme file (`import "../../../../assets/fonts/Manrope.ttf";`). `Manrope.ttf` is a **variable** font and works, so variable `.ttf`s are fine | `ui/float/theme.slint` |
| R13 | `ThemeMode { FollowSystem, Dark, Aubergine, Ku, Stone, Mist }`, `is_light()` for Stone / Mist. Float reads the Theme row as its accent | `crates/core/src/config.rs`, `ui/float/settings.slint` |
| R14 | `SportsSettings.tab-visible` (`[sports] show_tab`) shows the Sports tab | `ui/state.slint` |

### 1.1 Find these first

Answer each row, write the answer into this table, and commit it with the first change. If an answer breaks an assumption here, **stop and report**.

| # | Question | Where to look | Answer |
|---|---|---|---|
| F1 | Every place that names `Classic`, `"classic"`, `Skin::Tiles`, `TvShell`, `shell-classic`, `ui-classic` | `rg -n 'Classic\|"classic"\|Skin::Tiles\|TvShell\|shell-classic\|ui-classic' crates GEMINI.md docs/status.md packaging` | `crates/core/src/config.rs` (18), `crates/core/src/events.rs` (1), `crates/app/Cargo.toml`, `crates/app/build.rs`, `crates/app/examples/snapshot.rs` (2), `crates/app/src/{intro.rs,tv_nav.rs,scoreboard_view.rs}`, `crates/app/src/bridge/{display.rs,library.rs,movie.rs,tests.rs}`, `crates/app/ui/{laptop.slint,state.slint,ps5/shell.slint,setup/look.slint,shared/ticker_settings.slint,shared/up_next_card.slint,stubs/classic.slint,tv/*}`, `GEMINI.md`, `docs/status.md` (18) |
| F2 | Anything else outside `ui/tv/` that imports from `ui/tv/` (beyond R5) | `rg -n '"\.\./tv/\|"tv/' crates/app/ui` | None beyond R5 (`float/shell.slint`, `orbit/shell.slint`, `ps5/shell.slint`, `v3/shell.slint` import `player_hud.slint` and/or `dashboard_picker.slint`) |
| F3 | Which global carries "games live now" and each live game (league, teams, scores, clock) for the Home live tile | `Scoreboard` in `ui/state.slint`, `crates/events/src/scoreboard.rs` | `Scoreboard.groups` (`ScoreGroup { is-live, cards: [ScoreCard] }`) and `Scoreboard.rows`. Note: `Command::LoadScoreboard` is currently only called from `callbacks.rs` when opening/refreshing Sports, so an initial startup/background load is needed when `[sports] show_tab = true` |
| F4 | How Home's What's On, Up next, apps bar, Information tile and Just added are fed (`HomeState`), so Metro binds the same properties | `rg -n "HomeState" crates/app/src/bridge/home.rs` | `bridge/home.rs` sets `HomeState.{whats-on, up-next, just-added, apps-bar}` (`WhatsOn`, `[UpNextCard]`, `JustAddedCard`, `[AppTile]`); Info tile binds `InfoState` (`WeatherData` + `LeafData`) |
| F5 | Where first-run setup lists dashboards and which one it pre-selects | `crates/app/src/setup/mod.rs` ~137, ~1018 | `setup/mod.rs` ~137 reads `Display.dashboard-ui` via `DashboardUi::parse` and passes it to `bridge::display::dashboard_choices(current_ui)` to populate `FirstRun.dashboards`; ~1018 applies the chosen dashboard via `usable_ui(DashboardUi::parse(&dash))` |
| F6 | How the Plex collection poster (`thumb`) reaches the Collections grid today, and whether it falls back to the mosaic | `rg -n "thumb" crates/plex crates/app/src/bridge/library.rs` | `crates/media/src/plex.rs` (`collections()` maps `m.thumb`, Plex's `/library/collections/{id}/composite` mosaic or custom poster); `bridge/library.rs` ~427 looks up `s.posters.peek(&(SourceKind::Plex, c.rating_key))` into `CollectionCardData.{has_poster, poster}` |

---

## Ground rules

- Follow **`GEMINI.md`**: never run `cargo` yourself; hand test/build commands to Jason (`-j 2`, one crate at a time, lightest first). Dev loop: one UI (`--no-default-features --features ui-metro`). Final live test with default features.
- One commit per section of the task list (§12), in order. No refactors or `cargo fmt` outside touched lines. Line numbers are approximate.
- **Bind the same globals as the other UIs** (`HomeState`, `AppsPage`, `InfoState`, `Library`, `LibraryLanding`, `Browse`, `ShowPageState`, `MoviePageState`, `CollectionPageState`, `Scoreboard`, `Sports`, `Watch`, `SleepState`, `Display`, `TickerState` …), fed by the same Rust. **Nothing is computed per UI** except the few Metro-only things this spec names.
- **Slint 1.18 limits** (Jason asked that these be remembered): no backdrop blur or CSS filters (pre-blur in Rust if ever needed); no 3D or perspective; no custom shaders; no dashed borders or clip-path (use `Path` or images); `clip` only on rects and rounded rects. Fine to use: `Path` (SVG commands), per-corner radii, `transform-rotation` on `Text`, gradients, opacity, scale, `animate`.

---

# Part A — Retire Classic, add Metro (plumbing)

## 2. Move the shared pieces out of `ui/tv/`

Do this **first**, before anything is deleted, and check that Orbit, PS5, Float and Blades still build.

| Move | To | Then |
|---|---|---|
| `ui/tv/player_hud.slint` | `ui/shared/player_hud.slint` | Update imports in `ui/{orbit,ps5,float}/shell.slint` (and `v3` if it uses it). Keep the component name `TvPlayerHud` (renaming is churn) |
| `ui/tv/dashboard_picker.slint` | `ui/shared/dashboard_picker.slint` | Update imports in `ui/{orbit,ps5,float,v3}/shell.slint` |
| `IconTile` (and only what it needs) from `ui/tv/tile.slint` | `ui/shared/icon_tile.slint` | `player_hud.slint` imports it from there. Leave `Tile`, `MediaTile`, `ServiceTile`, `ValueTile` behind; they go with Classic |
| Anything F2 finds | `ui/shared/` | Same pattern |

Fix the relative paths inside the moved files (`"../theme.slint"`, `"../state.slint"`, `"../icons.slint"` stay valid from `ui/shared/`).

## 3. `DashboardUi::Metro` replaces `Classic`

```rust
// crates/core/src/config.rs
pub enum DashboardUi { #[default] Metro, Blades, Ps5, Orbit, Float }

impl DashboardUi {
    pub const ALL: &'static [DashboardUi] = &[Self::Metro, Self::Blades, Self::Ps5, Self::Orbit, Self::Float];
    pub fn as_str(self) -> &'static str { match self { Self::Metro => "metro", /* … */ } }
    pub fn name(self) -> &'static str { match self { Self::Metro => "Metro", /* … */ } }
    pub fn sub(self) -> &'static str { match self { Self::Metro => "Pivots · live tiles", /* … */ } }
    pub fn description(self) -> &'static str {
        match self { Self::Metro => "Big thin headings, square live tiles and one accent colour.", /* … */ }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "metro" | "classic" => Self::Metro,   // old configs move to Metro silently
            "blades" => Self::Blades, "ps5" => Self::Ps5, "orbit" => Self::Orbit, "float" => Self::Float,
            other => { if !other.is_empty() { tracing::warn!(dashboard_ui = %other, "unknown dashboard_ui; falling back to metro"); } Self::Metro }
        }
    }
    pub fn next(self) -> Self {
        match self { Self::Metro => Self::Blades, Self::Blades => Self::Ps5, Self::Ps5 => Self::Orbit, Self::Orbit => Self::Float, Self::Float => Self::Metro }
    }
    pub fn label(self) -> &'static str { match self { Self::Metro => "Metro · pivots · live tiles", /* … */ } }
}
```

- Config default (~line 891): `dashboard_ui: DashboardUi::Metro`.
- **Saving:** a config that said `classic` is written back as `metro` the next time config is saved. No other migration.
- Tests: replace the Classic tests with `Metro.next()==Blades`, `Float.next()==Metro`, `parse("unknown-ui")==Metro`, **`parse("classic")==Metro`**, TOML round-trip of `metro`.
- Blueprint and Paper are added to this enum by their own specs.

## 4. Features, build, wiring

| File | Change |
|---|---|
| `crates/app/Cargo.toml` | `ui-classic` → **`ui-metro`**; `default = ["ui-metro","ui-ps5","ui-orbit","ui-float","ui-deck"]` |
| `crates/app/build.rs` | `("UI_METRO","shell-metro","metro/shell.slint","stubs/metro.slint")` replaces the Classic line |
| `ui/stubs/metro.slint` | `export component MetroShell inherits Rectangle { }` (replaces `stubs/classic.slint`) |
| `ui/laptop.slint` | `import { MetroShell } from "@shell-metro";` · `if … Display.dashboard-ui == "metro": MetroShell {}` · theme bg `#000000` and font `MetroTheme.font` when `metro` |
| `ui/state.slint` | `Display.dashboard-ui` comment lists `"metro"` |
| `bridge/display.rs` | `DashboardUi::Metro => cfg!(feature = "ui-metro")`; `usable_ui()` fallback → `Metro` |
| `src/intro.rs` | `Skin::Tiles` → **`Skin::Metro`** (§10); tests use `Skin::Metro` |
| `src/tv_nav.rs` | Classic's rects become **`metro_tile_rects(page)`** (new, per board); `tile_rects()` gets `if ui == "metro" { return metro_tile_rects(laptop, page); }` and the fall-through at the end **panics in debug / returns Metro in release**, so nothing silently uses dead rects. `ui == "classic" \|\| ui == "blades"` (~651) → `"metro"`; picker tile (~661) `Metro => <index of the Dashboard UI row on the Metro Settings board = 0>`; test config (~3754) → Metro |
| `src/setup/mod.rs` | First-run "Pick your dashboard" offers Metro first and pre-selects it |
| `GEMINI.md`, `docs/status.md` | default features list; "Classic" → "Metro" |

## 5. Delete Classic

After §2–§4 build and Metro shows something on every page (even unfinished):

- Delete `ui/tv/` **except** anything still imported (there should be nothing left after §2; `rg '"\.\./tv/' crates/app/ui` must be empty).
- Delete `ui/stubs/classic.slint`, `TilesIntro` / `intro_tiles.slint`, and any Rust used only by Classic (F1).
- `rg -n 'Classic|"classic"|Skin::Tiles|TvShell|ui-classic' crates` returns only the `"classic" => Self::Metro` parse line and its test.

---

# Part B — Metro UI

## 6. Foundation

### 6.1 Tokens (`ui/metro/theme.slint`, `export global MetroTheme`)

| Token | Value | Use |
|---|---|---|
| `bg` | `#000000` | Everything |
| `text` | `#FFFFFF` | Titles, current pivot item, values |
| `sub` | `#A0A0A0` | Clock line, secondary text |
| `muted` | `#8C8C8C` | Hints, small notes |
| `dim` | `#4A4A4A` | Pivot items that aren't current |
| `rule` | `#262626` | Thin dividers (Settings, Sports) |
| `accent` | user's accent (below), default **`#1BA1E2`** | Section labels ("up next", "apps"), Information tile, sub-pivot underline, progress fill, selected shelf, toggles on, decade headings |
| `live` | `#A20025` (crimson) | Sports live tile |
| `warn` | `#F09609` | Weather advisory bar (Information) |
| `track` | `#FFFFFF33` | Progress track |
| `focus` | **4 px `text` outline, 4–8 px outside the element** (see each board) | Focus and hover. Never a fill change alone |

**Accent choices:** blue `#1BA1E2` (default) · lime `#8CBF26` · orange `#F09609` · pink `#E671B8`. Stored as `[display] metro_accent = "blue" | "lime" | "orange" | "pink"` (*default*; see §11 Q1).

**Light look (*default*, §11 Q2):** when the Theme resolves to a light theme (`ThemeMode::is_light()`), Metro uses `bg #FFFFFF`, `text #000000`, `sub #5A5A5A`, `muted #737373`, `dim #C8C8C8`, focus outline in `text`. Tiles keep their colours. All boards are drawn in the dark look.

**Corners:** 0 everywhere. **Shadows:** none.

**Font:** **Open Sans** 300 / 400 / 600 (OFL, `assets/fonts/OpenSans.ttf` variable + `OFL-OpenSans.txt`). Tabular numerals for clocks, scores and times.

### 6.2 Type scale

| Role | Size / weight |
|---|---|
| Pivot | **104 / 300**, line-height 1.15; current `text`, others `dim`; gap 44 |
| Sub-pivot (Library, Sports) | 52 / 300; current `text` with a 4 px `accent` underline, others `dim` |
| Section label | 40 / 300 `accent`, lower case ("up next", "apps", "all apps · a–z", "last played") |
| Big title | 64–72 / 300 (Movie / Show / Collection title) |
| Row title | 38 / 300 (Apps, Up next), 30–34 elsewhere |
| Meta | 18–22 / 400 `sub` / `muted` |
| Tile label | 16–18 / 400, bottom-left inside the tile, 12 px inset |
| Brand line | `TVDASH` 20 / 600, 3 px tracking, top-left; clock line `3:02 · 41° cloudy` 22 `sub`, top-right |
| Words | **Lower case** for headings, pivots, buttons and links (Windows Phone style). Titles keep their own case |

### 6.3 Shell (`ui/metro/shell.slint`)

`MetroShell` owns the brand line, the pivot and the page area. Pages switch on `TvUi.screen` as in the other shells. Padding: **48 top, 80 left**; content stops 80 from the right; pivots run off the right edge (they're clipped by the window, not by a box).

| Element | Spec |
|---|---|
| Brand line | `TVDASH` left, clock line right (time · temp · condition, CT) |
| **Pivot** | One `Text` per section in a row. Order is **cyclic**, starting with the current section: `home · apps · info · library · collections · [sports] · settings` (Sports only when `SportsSettings.tab-visible`). The current word is `text`; the rest `dim` |
| Pivot change | ← / → on the pivot (or OK on a grey word) opens the previous / next section. Animate: the row slides left by the old current word's width + gap over **300 ms** (ease-out) while colours swap, then re-orders. **Slint:** animate the row's `x`; re-order the model when the animation ends |
| Sub-pages (Movie, Show, Collection, Search) | No section pivot. A **breadcrumb** `‹ TVDASH · LIBRARY · SEVERANCE` (20 / 600, 3 px tracking) replaces the brand line, and the page's own pivot (overview / cast & crew / extras, or seasons) takes the pivot's place |
| Focus | Page default focus first. ↑ from the page's top row → pivot. ↓ from the pivot → page default. Back on a tab page → Home; Back on Home → pivot. Back on a sub-page → where you came from |
| Always mounted | `TvPlayerHud` (shared), `TickerBar`, `ClockScreensaver` when `TvUi.ambient`, the shared pickers (`dashboard_picker`, `quick_switch_picker`, `clock_face_picker`), Sleep warning |

### 6.4 Components (`ui/metro/*.slint`)

| Component | Spec |
|---|---|
| `MetroPivot` | §6.3 |
| `MetroTile` | Square or wide tile: solid colour or art, label bottom-left 16–18 / 400, optional count top-right. Sizes from the boards (Home apps 104 × 104 gap 8; Apps 96 × 96) |
| `MetroLiveTile` | A `MetroTile` whose content **slides up** to the next item every **4 s** (300 ms, ease-out), with `n/N` bottom-right. Used for What's On (one item, no slide) and **Sports** (§7.2) |
| `MetroButton` | h 64, padding 0 40, 3 px `text` border, label 26 / 400 lower case. **Primary** = `text` fill, `bg` ink. `···` = 64 × 64 |
| `MetroLink` | Plain `Text` 34–40 / 300 (search, screensaver, sleep timer, shelf names). Focus = outline |
| `MetroToggle` | 84 × 34, 3 px `text` border, 3 px padding, knob = half width in `accent` on the right when on, `dim` on the left when off |
| `MetroProgress` | 6 px track, `accent` fill. Display only |
| `MetroRow` | List row: optional square thumb, title 30–38 / 300, meta under. Focus outline around the whole row |
| `MetroPoster` | 2:3 poster, square corners, title 22 under it (and **year** where the board shows meta). Watched = small `✓` top-right; part-watched = 6 px `MetroProgress` along the bottom |
| `SlotList` | Shared fixed-slot vertical list (Orbit spec §1.7): focus stays in view, fade at the ends, hold-↓ accelerates |

---

## 7. Home (board `MetroCombo`)

### 7.1 Layout

Three columns under the pivot (x 80 → 1840):

| Column | Spec |
|---|---|
| **Left** (x 80, w 820) | **What's On live tile** 820 × 548: the item's art with a bottom fade, `what's on` top-left, `resume · 32 min left`, title 64 / 300, `S4 · E3 · Hello Goodbye`, then `MetroProgress` (w 764). Under it two tiles 404 × 230 (gap 12): **Information** (`accent` fill: condition line, hi / lo, `information` bottom-left, `leaf 68%` bottom-right) and **Just added** (art + `just added` + title) |
| **Middle** (x 956, w 520) | `up next` label, then **4 rows**: 112 × 112 thumb + title 38 / 300 + meta (`S3 · E6 · 18 min left`, `movie · 1 h 12 m left`) |
| **Right** (x 1512, w 328) | `apps` label, **3 × 3 app tiles** 104 × 104 (gap 8): 8 from `HomeState.apps-bar` (brand colour + name) and **all apps** (`#333333`). Then the **Sports live tile** 328 × 150 (§7.2). Then three links at the bottom: **search · screensaver · sleep timer** (40 / 300) |

What's On with nothing playing: the existing idle state from `HomeState` (as in the other UIs), drawn as a plain `#1A1A1A` tile with the idle text. The Information tile **never shows the temperature twice** (the clock line has it); Leaf part hidden when Leaf is off / idle / offline.

### 7.2 Sports live tile

| Rule | Spec |
|---|---|
| Shown when | `SportsSettings.tab-visible` **and** the live-game count ≥ 1 (F3). Otherwise the tile is **not drawn at all** and the links move up into its space |
| Face | `live` fill. Count 64 / 300 top-left, `games\nlive now` 20 beside it (`game` when 1). A 1 px `#FFFFFF33` rule, then the current game: `real madrid 1–1 man city · 67'` (18 / 400, lower case, CT clock) and `1/3` right |
| Cycle | Every **4 s** the game line slides up to the next live game (`MetroLiveTile`). Order = the Scoreboard's live order. Pause cycling while the tile has focus |
| Updates | Re-reads the shared Scoreboard data when it refreshes; the count and lines change in place. If the count drops to 0 the tile disappears (focus, if it was on it, moves to **search**) |
| OK | Opens **Sports → Scoreboard** (`TvUi.sports-tab = "scoreboard"`) |

### 7.3 Focus

What's On is the default · ↓ → Information → → Just added · → from What's On / Just added into up next (↑ ↓ rows) · → from up next into the app grid (← → ↑ ↓ in the 3 × 3) · ↓ from the grid → Sports live tile (if shown) → search → screensaver → sleep timer · ↑ from the top of any column → pivot. OK on an app launches it + `push_recent` (as now). OK on search → Search page; screensaver → `TvUi.ambient`; sleep timer → the existing sleep picker.

---

## 8. Pages

### 8.1 Apps (board `MetroApps`)

| Element | Spec |
|---|---|
| Left (w ~1150) | `all apps · a–z` label; **every app A–Z** in **two columns** (fill down, then across), rows 96 high (gap 18): **96 × 96 brand-colour square with no letter or logo on it** · name 38 / 300 · note 18 `muted` (`last played · 2 h ago`, `rent or buy`, `free`, `live tv` from the site's existing note, else empty) |
| Right (w 560) | `last played` label; a 560 × 300 tile in the last app's brand colour (name bottom-left, `2 h ago` top-right); `Opens full screen on the TV. Press back to return to tvdash.` 30 / 300; footnote `Home shows your last apps automatically. Nothing to pin.` |
| Scroll | More than 10 apps → the columns scroll ↑ ↓ (`SlotList` by rows) |

Focus: first app (or the last played one). ↑ ↓ ← → in the columns; OK opens + `push_recent`; the Last played tile is a hover/OK target too.

### 8.2 Information (board `MetroInfo`)

Same data and states as the Information spec (`InfoState`). **Only the Leaf `check now` button is focusable**; Back → Home.

| Area | Spec |
|---|---|
| Clock line | On this page the top-right line is `3:02 · wednesday` (the weather is on the page) |
| Now (x 80) | `now` label, `41°` **~220 / 300**, `cloudy` 44 / 300 + `feels · hi · lo` and `wind · sunset` lines 20 `sub` |
| 5 days (x 920, w 420) | `5 days` label; 5 rows h 90 with 1 px `rule` under each: day 40 / 300 + condition 18 `sub`, `44°` `31°` right (low in `sub`) |
| Leaf (x 1400, w 440) | `leaf` label; `accent` tile 440 × 300: `charging · level 2`, `68%` ~120 / 300, 6 px bar (`#FFFFFF` on `#FFFFFF66`), `≈ 102 mi · stops 6:30 am`; under it `6.6 kW · last check 2:51 pm` and **check now** (`MetroButton`) |
| Next 8 hours (x 80, y ~840) | 8 columns 97 apart: time 18 `sub`, temp 40 / 300, `rain` 16 `accent` when precipitation is likely |
| Advisory (x 80 → 1340, y 951, h 68) | `warn` fill, white ink: `advisory` 18 + `winter weather advisory · 9 pm – 6 am` 34 / 300 + `slick roads overnight` right. Hidden when there's no alert |

Leaf states follow the Information spec (Done / Idle / Offline / Off).

### 8.3 Library (boards `MetroLibrary`, `MetroLibraryTV`)

| Element | Spec |
|---|---|
| Sub-pivot | `movies · tv series · browse all` (52 / 300). **Movies is first and selected every time Library opens** |
| Shelf links | Right side, same row: `continue watching · recently added · recently released` (Movies) / `continue watching · start watching · recently released` (TV). Selected = `accent`, others `sub`. Default shelf = today's `LibraryLanding` default |
| Movies grid | `MetroPoster` **183 × 275**, **6 across**, 2 rows visible (gap 16 / 56), title under each; rows scroll ↑ ↓ |
| Detail (x 1320, w 520) | Kicker in `accent` (`new · added today`), title 64 / 300, `2024 · 2 h 46 m · PG-13 · 4K HDR`, 3-line summary 26 / 300, `part of the Dune collection · 2 films` `muted`; buttons at the bottom **play · trailer · ···** |
| TV shelf | **Start watching** shows **6 landscape tiles** (3 × 2) with a big number `1`–`6` bottom-left (64 / 300) and title + `2 seasons` under each; kicker `6 shows you haven't started · new picks every monday`. Detail: title, `2015 – 2022 · 6 seasons · 62 episodes · TV-14`, summary, `0 of 62 watched · Prime Video`; buttons **play s1 e1 · seasons · ···** |
| Backdrop | None (black). Posters carry the colour |

Focus: first poster · ↑ from row 1 → shelf links → sub-pivot → pivot · → from the right column into the detail buttons · OK on a movie → Movie page, on a show → Show page.

### 8.4 Browse all (boards `MetroBrowse`, `MetroBrowseTV`)

Its own screen (Library's third sub-pivot item stays highlighted).

| Element | Spec |
|---|---|
| Header right | `browsing · movies · tv series` (switch, current in `accent`) + **back to library** (small `MetroButton`) |
| Jump grid (x 80) | **Accent squares 64 × 64**, 4 across, gap 6: `all · # · a … z` (lower case, 26 / 300). Current letter = `text` fill with `accent` ink. Letters with no titles = `#1A1A1A` with `dim` text and skipped by focus |
| List (x 400 → 1840) | Header `d · 74 movies · a–z · scroll for more`; titles in **two columns** of rows (42 × 60 thumb + title 26 / 300 + `1993 · 1 h 42 m`), rows scroll ↑ ↓. TV rows show `4 seasons · 36 episodes` |
| Data | Unchanged rules: **All = 10 random titles in A–Z order**, a letter = every title under it |

Focus: list by default · ← from the left column of the list → jump grid; OK on a letter reloads the list (debounce 300 ms) and moves focus into it · Back → Library.

### 8.5 Movie page (board `MetroMovie`)

| Element | Spec |
|---|---|
| Background | The movie's backdrop, darkened with a 60% black overlay and a bottom fade |
| Breadcrumb | `‹ TVDASH · LIBRARY · MOVIES` |
| Item pivot | **overview · cast & crew · extras · 6** (count = trailers + extras). ← → switches; the content below swaps (no sideways slide of content) |
| Overview | Title 64 / 300, `2024 · 2 h 46 m · PG-13 · sci-fi · 4K HDR10 · Atmos`, 3-line summary, progress (`1 h 20 m watched` · bar · `1 h 26 m left · ends 4:28 pm`). Right column (x 1070): `starring` with 4 cast rows (64 × 64 square: the Plex photo, else initials on `#FFFFFF1A`; name 30 / 300; role 18 `muted`) and `directed by … · music by …`. Bottom-left: **resume · from start · trailer · ···**; bottom-right the **collection tile** 770 × 92 (`accent`, `part of` / `Dune collection · 2 films`; hidden when not in one; OK → Collection page) |
| Cast & crew | Director / writers rows, then every cast row (as above), scroll ↑ ↓ |
| Extras | Trailers first, then extras: 16:9 thumb + title + length; OK plays in mpv |

Focus: **resume** is the default · ← → across buttons · → from the last button to the collection tile · ↑ → item pivot.

### 8.6 Show page (board `MetroShow`)

| Element | Spec |
|---|---|
| Breadcrumb | `‹ TVDASH · LIBRARY · SEVERANCE` |
| Item pivot | **The seasons are pivot items**, current season first (`season 2 · season 1`), then **overview · extras**. Opens on the season with the next episode |
| Left (x 80) | Poster 220 × 330; title 64 / 300; `2025 · 10 episodes · 3 watched · TV-MA`; `up next · 22 min left` (`accent`); `4 · Woe's Hollow` 34 / 300; progress; **resume · ···** |
| Episodes (x 800 → 1840) | Rows h 58: number 34 / 300 · title 30 / 300 · right `✓ watched` (`muted`, row text `dim`) / `22 m left` (`accent`) / runtime. Scroll ↑ ↓ |
| Overview | Show summary, genres, network, cast rows (as Movie) |
| Extras | As Movie |

Focus: **resume** default · → into the episode list (lands on the next episode) · OK on an episode plays it (resume if part-watched) · ↑ → item pivot.

### 8.7 Collections (board `MetroCollections`)

| Element | Spec |
|---|---|
| Header line | Left `42 collections · a–z · posters from plex · scroll for more`; right `alien · 8 films · 1979 – 2024 · 3 watched · next: Alien³` for the focused one (`accent` name) |
| Grid | **Plex collection posters**, **8 across**, 183 × 275 (gap 14), 2 rows visible, scroll ↑ ↓ |
| Poster | The collection's Plex `thumb` (F6; falls back to Plex's own mosaic image). A **black fade** up the left 60 px; the **collection name rotated −90° up the left edge** (`transform-rotation: -90deg` on `Text`, 22 / 400 white, bottom-aligned 12 px from the bottom). A **40 × 40 `accent` count block** bottom-right with the film count (20 / 600) |
| Order | Existing rule (something left to watch first, then recently added) — the board's "a–z" note follows whatever the current rule is |

Focus: grid; OK → Collection page.

### 8.8 Collection page (board `MetroCollection`)

| Element | Spec |
|---|---|
| Breadcrumb | `‹ TVDASH · COLLECTIONS` |
| Title | `alien collection` 64 / 300 (name + " collection", lower case unless the name has its own case) |
| Left (x 80 → 590) | The Plex collection poster 240 × 360 with the 56 × 56 count block; beside it `8 films · 1979 – 2024`, `3 watched`, `up next` (`accent`) + next title 38 / 300, **play next** (primary, 240 wide) and **play all in order** |
| Right (x 720 → 1840, two columns 545 wide) | **Decade headings** `1970s`, `1980s` … in `accent` 38 / 300, films under each: 56 × 84 thumb · title 34 / 300 · `✓ watched · 1979 · 1 h 57 m` (watched rows in `dim`) / `1992 · 1 h 54 m · up next`. Decades flow **down the first column, then the second**; scroll ↑ ↓ when they don't fit. **A–Z order = one plain list** without headings |
| Order | Existing `set-order` (Collection order / Release date / A–Z) and `set-hide-watched`, from the `···` menu |

Focus: **play next** default · → into the film list · OK plays (resume if part-watched) · Back → Collections.

### 8.9 Sports (board `MetroSports`)

| Element | Spec |
|---|---|
| Sub-pivot | `scoreboard · competitions` |
| League filter | Right of the sub-pivot: `all · ucl · nba · nhl · ncaab · nfl` (leagues with games, A–Z after `all`); current `accent` |
| Scoreboard | Three columns: **live · 3** (games in 1 px `#FFFFFF66` boxes: league 14 `muted` + clock `67'` right; two team rows 26 / 300 with scores right; focused box = 4 px white outline), **upcoming · tonight** (league, start time right, two teams), **final · today** (`dim` text, scores right). Empty columns are hidden, others close up. Within a column: league, then start time |
| Competitions | Same three-column idea for the school schedule (`Sports` global): **next · upcoming · results**, rows show date/time, `vs / at opponent`, home/away, TV. Link buttons (stream · live stats · audio · details — only those with URLs) under the focused event |
| Updates | The shared Scoreboard refresh; no Metro-only polling |

Focus: first live game (else first upcoming) · ← → between columns · ↑ from a column top → league filter → sub-pivot → pivot · OK opens the game (`Scoreboard.open-url`, as the other UIs) / event details.

### 8.10 Search (no board; build in the Metro style)

Breadcrumb `‹ TVDASH · SEARCH`; pivot word `search`; a 3 px white-bordered field 760 wide (typed text 38 / 300); results as `MetroRow`s in two groups `movies` / `tv series` (section labels in `accent`), each with year. Same `Watch` search bindings and callbacks as `ui/orbit/search.slint`. OK opens the Movie / Show page.

---

## 9. Settings (board `MetroSettings`)

**The option list is identical in Metro, Blueprint and Paper.** The board shows Display; every other section keeps today's rows (Float's `settings.slint` is the reference for what each section holds), drawn as Metro rows.

| Element | Spec |
|---|---|
| Sections (x 80, w 380) | `display` (current: 6 px `accent` bar on the left, `text`) · `accounts` · `streaming sites` · `sports & ticker` · `server` · `diagnostics` · `what's new`, each 34 / 300 with a 14 `muted` sub-line (`7 options`, `Plex · Leaf · Weather · MyNewsFeed`, `10 apps`, `Sports tab off · Ticker on`, `2 libraries · idle`, `Logs · run setup again`, `v1.13.0`). At the bottom, after a gap: **quit tvdash** (`Stops playback · closes Brave · asks first`) |
| Content (x 1140 → 1840) | Section name in `accent` 40 / 300, then rows: name 30 / 300 + hint 14 `muted`, value right in `accent` 22 (lower case) with `›` when it opens a picker, or a `MetroToggle` |
| Keys | `display`, `accounts`, `sites`, `sports`, `server`, `diagnostics`, `changelog` (as Float) |

**Display (the 7 options, in this order):**

| Row | Value / control | Hint | Binds |
|---|---|---|---|
| Dashboard UI | `metro ›` | `Opens "Choose a dashboard"` | shared dashboard picker |
| Theme | `dark` | `Light · Dark · Follow time of day` (+ accent, §11 Q1) | existing theme setting |
| Time format | `12-hour` | `12-hour · 24-hour` | existing |
| Screensaver clock face | `car dash ›` | `Instrument · Car dash · …` | shared clock face picker |
| Sleep warning | toggle | `Warns 5 min before the sleep timer ends` | existing |
| Startup animation | toggle | `Plays when tvdash opens` | `Intro` enabled (+ **preview** on OK, as other UIs) |
| Display layout | `auto · tv only` | `Auto · TV only · Two-screen` | existing |

Other sections hold today's rows, including: Accounts (Plex, Leaf, **Weather** location + units, MyNewsFeed), Streaming sites (the list, **Add streaming site**, **Clear recent apps**), Sports & Ticker (**Show Sports tab**, the shared `TickerSettingsPane`), Server (Libraries, Activity, Files), Diagnostics (logs, **Run setup again**), What's new. **No follows / alerts rows.**

**Quit:** OK on quit tvdash dims the screen (`#000000CC`) and opens a full-width black band (h 360) with `quit tvdash?` 64 / 300, the what-stops line, and **cancel** (primary, focused first) · **quit**. Back = cancel. Runs the existing `callbacks::request_quit` path. No new quit logic.

Focus: sections list; → into the content rows; ↑ from the top → pivot.

---

## 10. Startup animation — M3 "Accent wipe" (board `StartupM3`)

`Skin::Metro` plugs into the existing `IntroGate` (`logo → hold → reveal → done`). Home is drawn **fully underneath from the start**; the accent panel covers it.

| Stage | Time | What moves |
|---|---|---|
| Panel | 0 s | A full-screen `accent` panel covers the window |
| Word in | 0.1 → 0.65 s | `tvdash` 240 / 300 white at x 160, y 380 fades in and slides 60 px → 0 (ease-out) |
| Hold | to 1.31 s, then only while Home data isn't ready (max `startup.max_hold_secs`) | Panel and word stay |
| Wipe | 1.31 → 2.3 s | Panel and word move **left** off the screen (`x: 0 → -width`, ease `cubic-bezier(.7,0,.3,1)`), revealing Home |

```rust
// src/intro.rs
Skin::Metro => (Duration::from_millis(1300), Duration::from_millis(1000)), // logo_len (word in + hold), reveal_len (wipe)
```

- Accent = the user's Metro accent.
- Movement is `x` and `opacity` only. Settings › Startup animation **Off** goes straight to Home; **preview** replays it.

---

## 11. Open questions

| # | Question | Default |
|---|---|---|
| 1 | Where the user picks the Metro accent | **Inside the Theme picker** (a row of 4 accent squares under Light · Dark · Follow), stored as `metro_accent`. Keeps Settings at the same 7 Display options in all three UIs |
| 2 | Light themes in Metro | **Honour them** with the white Metro look (§6.1), because Classic honoured light themes and Metro replaces it |
| 3 | Sports live tile cycle speed | 4 s per game |
| 4 | Pivot slide animation | 300 ms; if it ever stutters on the laptop GPU, swap instantly (no animation) |

---

## 12. Task list

1. **Find-first table** (§1.1), committed.
2. **Shared moves** (§2): `player_hud`, `dashboard_picker`, `IconTile` → `ui/shared/`; other UIs build.
3. **Plumbing** (§3–§4): `DashboardUi::Metro` + tests · `ui-metro` feature + stub · build.rs · laptop.slint · `enabled_uis()` · first-run · `Skin::Metro` · `metro_tile_rects()` skeleton.
4. **Foundation** (§6): `MetroTheme` (+ accent, light look), Open Sans, `MetroShell`, pivot, components.
5. **Home** (§7) incl. the Sports live tile.
6. **Apps, Information** (§8.1–8.2).
7. **Library, Browse all, Movie, Show** (§8.3–8.6).
8. **Collections, Collection page** (§8.7–8.8).
9. **Sports, Search** (§8.9–8.10).
10. **Settings + Quit** (§9).
11. **Startup** (§10).
12. **Delete Classic** (§5) — only after every page above is in.
13. **Polish & release:** focus map for every page (`metro_tile_rects`), hover = focus on every target, hold-arrow test on every list, 1080p / 1440p / 4K, toasts / Sleep warning / Up Next modal / ticker readable over every page; tests lightest first (`cargo test -j 2 -p tvdash-core`, `cargo test -j 2 -p tvdash-widgets`, `cargo test -j 2 -p tvdash -- --test-threads=1`); live test `cargo run -j 2 -p tvdash --no-default-features --features ui-metro -- --windowed --layout tv`, then default features; **minor** version bump in `Cargo.toml`, `CHANGELOG.md`, `docs/fedora-install.txt`, `docs/status.md`, `releases/README.md`. Jason runs the release build and RPM (`GEMINI.md`). Don't run cargo yourself; give Jason the commands.

## 13. Done when

- [ ] A config with `dashboard_ui = "classic"` opens in Metro and is saved back as `metro`; a fresh install opens in Metro.
- [ ] `ui/tv/` is gone; Orbit, PS5, Float (and Blades with `ui-blades`) still show the player HUD and the dashboard picker.
- [ ] Every tab and sub-page opens in the Metro look; nothing falls back to another UI.
- [ ] The pivot always starts with the current section and changes section with ← →; Sports appears in it only when the Sports tab is on.
- [ ] Home matches the board, and the Sports live tile shows only when Sports is on and a game is live, cycles through the live games and opens the Scoreboard.
- [ ] Apps shows plain brand squares (no letters); Library opens on Movies every time; every movie shows its year; Collections use the Plex poster with the rotated title.
- [ ] Settings has the same options as Blueprint and Paper.
- [ ] Every hoverable element shows the focus outline on hover; hover + click behaves like focus + OK; nothing scrolls sideways.
- [ ] The accent wipe plays with the §10 timings, holds only while loading, and preview replays it.
- [ ] Looks right at 1080p, 1440p and 4K; works by remote alone.

---

## Change log

| Date | Change |
|---|---|
| 2026-12-10 | Spec created from the Metro canvas page: Metro replaces Classic (shared moves, `DashboardUi::Metro`, `"classic"` → Metro), Home B+A with the Sports live tile (hidden when nothing is live), all screens, same Settings options as Blueprint and Paper, M3 accent wipe |
