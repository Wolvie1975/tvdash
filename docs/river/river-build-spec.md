# tvdash — River dashboard UI: build spec for a coding agent (2026-12-18)

**What it is:** a new dashboard UI where every page is **one horizontal line**, the river. A glowing **Now point** sits on the left of it, the focused thing opens up above that point, and everything else hangs off the line as a dot with a small label, above or below. What the line *means* changes per page: time on Home, Sports and Information; last use on Apps; A→Z in Browse all and Collections; the runtime of a movie; the episodes of a show; the release years of a collection. Moving is always **◀ ▶ along the line**.

River is a **new UI** beside Metro, PS5, Orbit, Float, Paper and GNOME. It replaces nothing. Metro stays the default.

- **Concepts:** design canvas https://claude.ai/artifact/JucEsy6MpQLxabVKYSo2Uc (the rows **3 · River**, **River · every section**). Every River board is copied into [`concepts/`](concepts/) as `.dc.html` markup plus a `.png` picture; [`concepts/README.md`](concepts/README.md) maps each file to its screen and section. Titles, times, scores, weather, counts and versions in the concepts are **sample data**.
- **Base:** `development` at `66cde59` (v1.18.0). Branch: **`feature/river-ui`**.
- **Not in this branch:** removing Paper, Blades and Control Deck, and the **Cinematic** UI. They get their own specs. The picker board (`RiverPicker`) already shows the set *after* those changes; in this branch the picker simply gains a River tile (§10).
- Sizes are px at **1920×1080**. Scale with `TvUi.u`. For any size this spec doesn't give, **read the board's markup**: every element is inline-styled in px at 1920×1080.

---

## 0. Decisions (all made by Jason unless marked *default*)

| Topic | Decision |
|---|---|
| Role | **New UI** (`dashboard_ui = "river"`). Metro stays the default |
| Idea | Every page is one line. Focused item at the **Now point** (x 325) opens upward; the rest hang off the line, labels alternating above / below |
| Look | Deep navy `#0C0F1C`, off-white ink, one warm **accent** (amber) for the line's lit part and the Now point, plus meaning colours (§4.1). **Space Grotesk** everywhere. No cards, no panels, no tiles |
| Home | **"Tonight"**: what's up next, new episodes, weather changes, the Leaf. **No sports scores on Home** — sports live only in the Sports section |
| Apps | The line is **last use**: last opened app at Now, the rest by recency; never-opened apps in a row along the bottom with **+ Add site** |
| Information | **The line follows the temperature** (it rises and falls with the forecast); Now = current conditions; advisory, Leaf "full by", days ahead along it |
| Sports | Two views under the nav: **Scoreboard · Competitions**. Scoreboard: the line is the **schedule**: finals fade left, live game at Now (big scoreboard), tonight → weekend to the right; **league filter row** along the bottom |
| Competitions | Golf, Tennis, Motorsport, MMA and Boxing events on the line by date, each dot in its **type colour**; the next/current event at Now; **type filter** along the bottom (§6.4.1). No leaderboards |
| Empty states | Every page has a designed empty state: nothing up next → **Just added** at Now; no games today → the next game at a hollow Now point + "quiet until …"; no Leaf → weather nodes fill its place (§6.11) |
| Library landings | Movies / TV Series: Continue watching (Up next) at Now, then continue → added today → this week → earlier. Posters hang off the line with each label |
| Browse all | **The line runs A→Z**, round **letter markers** on the line, **A–Z strip** along the bottom, sort pills (A–Z · Year · Recently added · Unwatched). Loads the current letter and its neighbors lazily; clicking a letter jumps and loads it |
| Movie page | **The line is the movie's runtime**: chapters as ticks, lit up to where you stopped, an END diamond, then a dotted line into **More like this** |
| Show page | **The line is the whole show**: season pills on the line, finished seasons folded into short ticks, every episode of the current season as a dot with its title, lit up to **Up next** |
| Collections | **Default sort A→Z** (letter markers). Sort pills: **A–Z · Recently updated · Unwatched**. Collection covers are the **Plex collection poster** |
| Collection page | **The line is the release years**; lit up to the first unwatched movie in release order; movies watched out of order still show amber ✓. Sort: **Release year · Timeline · Unwatched** |
| Settings | The line holds the **categories**; the open one shows its rows above the Now point as a plain list (thin dividers, no cards). **Same options as the other UIs** |
| Dashboard UI row | Opens the **shared `TvDashboardPicker`** (`Page::DashboardPicker`), full screen — no River-styled picker |
| Mouse | **Hover** highlights a dot (no movement). **Click** a dot → it slides to Now. **Wheel / sideways swipe** = one item per notch. **Drag** the line to scrub, snaps on release. **Click time-scale / A–Z labels** to jump. Edge arrows appear near the ends. Pointer hides after idle |
| Motion | One offset drives the line; keys, wheel, drag and clicks all animate it. Live dots pulse. Reduce motion is skipped for v1 |
| Accent | Settings › Display › Accent: **Amber** (default), Teal, Violet, Rose (*default*: River-only setting) |
| Startup | **Sunrise** (Jason's pick from three concepts): a sun rises from below the line at the Now point, its light spreads along the line, then labels fade in (§9, `RiverOpenSunrise`) |
| Time zone | **Central Time** (`America/Chicago`) everywhere in River |

---

## 1. What was checked while writing this

Checked against `development` at `66cde59` (v1.18.0).

| # | Fact | Where |
|---|---|---|
| R1 | `DashboardUi { #[default] Metro (alias "classic"), Blades, Ps5, Orbit, Float, Paper, Gnome }` with `ALL`, `as_str`, `name`, `sub`, `description`, `parse` | `crates/core/src/config.rs` |
| R2 | Features `ui-metro … ui-gnome, ui-deck`; `default` lists all but Blades. `build.rs` maps `("UI_GNOME", "shell-gnome", "gnome/shell.slint", "stubs/gnome.slint")`; stubs are one-line components | `crates/app/Cargo.toml`, `crates/app/build.rs`, `ui/stubs/` |
| R3 | `ui/laptop.slint`: `import { GnomeShell } from "@shell-gnome";`, bg/font chosen per UI (`GnomeTheme.bg`, `GnomeTheme.font`), mount `if !FirstRun.active && !DeckUi.active && Display.dashboard-ui == "gnome": GnomeShell { … }` | `ui/laptop.slint` |
| R4 | `enum Skin { Metro, Blades, Ps5, Orbit, Float, Paper, Gnome }`, `From<DashboardUi>`, `logo_len` / `reveal_len` per skin (Gnome 1500 / 3800) | `crates/app/src/intro.rs` |
| R5 | `tile_rects()` checks overlays (weather card, Quick switch …) then dispatches by `get_dashboard_ui()` string to `blades_ / ps5_ / orbit_ / float_ / paper_ / gnome_ / metro_tile_rects` (~line 4445); `gnome_tile_rects` at ~2776 | `crates/app/src/tv_nav.rs` |
| R6 | Per-UI string checks such as `get_dashboard_ui() == "gnome"` in `tv_nav.rs` (~300, 313, 608, 637, 830, 857, 931, 941, 1146) and `callbacks.rs:31` — River needs its own branch wherever GNOME has one | `tv_nav.rs`, `callbacks.rs` |
| R7 | `Page { Home, Apps, Information, Library, Show(String), Movie, Collection(String), Collections, Sports, Search, Settings, DashboardPicker, QuickSwitchPicker, ClockFacePicker }` | `crates/app/src/shell_tv.rs` |
| R8 | `ui/gnome/` is the newest full file set: `apps collection collections components home info intro library movie settings shell show sports theme` — use it as the model | `crates/app/ui/gnome/` |
| R9 | Shared picker `TvDashboardPicker`: rows of 4 when > 4 UIs (410 × 330, gap 22, from y 300), preview drawn per `choice.id`, Back button = focus index `count` | `ui/shared/dashboard_picker.slint` |
| R10 | Hourly weather and `added_at` already exist in the models; **Plex chapters are not fetched anywhere** | `crates/core/src/models.rs`, `bridge/info.rs` |
| R11 | Account rows come from `bridge/accounts.rs` (`plex`, `jellyfin`, `tmdb`, `tautulli`, `events`) as `AccountRow { name, status, detail, state, primary, secondary … }` | `crates/app/src/bridge/accounts.rs`, `ui/state.slint` |
| R12 | App last-opened data exists for Apps (`recent.rs`, sites' "opened N days ago") | `crates/app/src/recent.rs`, `bridge/accounts.rs` |

### 1.1 Find these first

Answer each row, write the answer into this table, and commit it with the first change. If an answer breaks an assumption here, **stop and report**.

| # | Question | Answer |
|---|---|---|
| F1 | Where does Continue watching / On deck come from, and does each item carry `viewOffset` + `duration`? | `bridge/home.rs` / `s.continue_watching` and `s.lib_continue`; each `MediaItem` carries `resume_ms` and `duration_ms` |
| F2 | Is there a "last opened" time per **collection**? | **Removed** — collection "last opened" is no longer used |
| F3 | Plex chapters: does `/library/metadata/{id}?includeChapters=1` work on Jason's server, and what fields come back? | Not fetched anywhere yet; will add a Plex call when building Movie page, falling back to 10-min ticks when missing |
| F4 | Followed teams: where is the list kept? | **Removed** — followed teams is no longer used |
| F5 | Hourly forecast: how many hours and days are available? | Currently `forecast_hours = 8` and `forecast_days = 5` in `crates/widgets/src/weather.rs`; bumped to **72 hours (3 days)** for River's curve |
| F7 | How is an event's **type** stored (golf / tennis / motorsport / MMA / boxing) — a column, or inferred from the league? Competitions colour and filter by it (§6.4.1) | No separate enum — `SportsRowData` / `SportsGameRow` carry `sport` and `league` strings, so Competitions infers type color and filter from `sport` / `league` |
| F6 | Does any shell already animate a horizontal offset with `animate x { … }` over a `for` of 50+ items without frame drops on the laptop? | No — existing shells only animate small indicators and intro wipes, so Rust filters visible nodes (`-200 .. 2120`) |

---

## Ground rules

- **Data comes from what the other UIs already use.** River is a new way of drawing the same models; only F3 (chapters) and raising weather `forecast_hours` to 72 (3 days) are new data.
- **Rust lays the line out, Slint draws it.** Positions, sides and colours are computed in Rust (`src/river/`), so Slint holds no layout maths beyond `x - offset`.
- **One offset per page.** Every way of moving (keys, wheel, drag, clicks) sets a target offset that Slint animates (§4.4).
- Tests per crate, lightest first, `-j 2` (as `GEMINI.md`). Dev loop: `--no-default-features --features ui-river`.
- Do not bump the version; the user runs the release build and RPM.

---

# Part A — Plumbing (a new Dashboard UI)

## 2. `DashboardUi::River`

- Add `River` to the enum, `ALL`, `as_str` (`"river"`), `parse`, and:
  - `name`: **River**
  - `sub`: **Timeline · Now point**
  - `description`: **Your evening as one line through time; everything sits where it happens.**
- Config: `[display] river_accent = "amber" | "teal" | "violet" | "rose"` (default amber).

## 3. Features, build, wiring

| File | Change |
|---|---|
| `crates/app/Cargo.toml` | `ui-river = []`; add to `default` |
| `crates/app/build.rs` | `("UI_RIVER", "shell-river", "river/shell.slint", "stubs/river.slint")`; add `ui-river` to the "needs at least one" message |
| `ui/stubs/river.slint` | `export component RiverShell inherits Rectangle { }` |
| `ui/laptop.slint` | Import `RiverShell` from `@shell-river`; bg `RiverTheme.bg`, font `RiverTheme.font`; mount like GNOME (R3) |
| `src/intro.rs` | `Skin::River` + timings (§9) |
| `src/tv_nav.rs` | `river_tile_rects(laptop, page)` (§4.5) and a `"river"` branch everywhere GNOME has one (R6) |
| `assets/fonts/` | `SpaceGrotesk[wght].ttf` (variable, OFL) + its `OFL.txt`; import it from `ui/river/theme.slint` |

---

# Part B — River UI

## 4. Foundation

### 4.1 Tokens (`ui/river/theme.slint`, `export global RiverTheme`)

| Token | Value | Use |
|---|---|---|
| `bg` | `#0C0F1C` | Every page |
| `ink` | `#EEF0F7` | Titles, focused text, the line's right part (at 12–55 % alpha) |
| `ink-2` | `#C6CADB` | Meta lines |
| `muted` | `#9EA3B8` | Labels, unfocused nav, upcoming dots |
| `dim` | `#7C8299` | Time scale, hints |
| `accent` | Amber `#FFBA66` · Teal `#7CC6D6` · Violet `#C9A7FF` · Rose `#FF8F8F` (Settings) | Now point, lit line, primary button, eyebrows |
| `on-accent` | `#1A1208` | Text on the primary button |
| `new` | `#C9A7FF` | New episodes, added items, More like this |
| `weather` | `#5FE0CF` | Weather nodes |
| `leaf` | `#7EE8A8` | Leaf nodes |
| `live` | `#FF8F8F` | Live games, Quit |
| `advisory` | `#F5A524` | Weather advisories, warn states |
| `font` | `"Space Grotesk"` | Everything |

### 4.2 Type scale

| Role | Size / weight |
|---|---|
| Clock | 44 / 500, "PM" 20 / 400 muted |
| Section nav | 20 / 400 muted; current 700 ink |
| Focus title | 84 / 700 (list pages), 68 / 700 (library, with poster), 84 / 700 (detail pages); −2 % tracking, 0.95 line height |
| Eyebrow | 17 / 400, 0.18 em tracking, accent |
| Node kicker | 14–15 / 400, 0.16 em tracking, node colour |
| Node title | 22–26 / 500 |
| Node sub | 15–16 / 400 muted |
| Time scale | 16 / 400, 0.14 em tracking, dim; NOW in accent |

### 4.3 The river component (`ui/river/river.slint`)

One component draws a whole line from a model:

```slint
export enum RiverKind { dot, gate, tick, end }       // dot = item, gate = letter/season pill, tick = chapter/episode tick, end = diamond
export enum RiverSide { above, below, none }
export struct RiverNode {
    id: string, kind: RiverKind, x: length,           // x in line space (before offset)
    side: RiverSide, kicker: string, title: string, sub: string,
    color: color, poster: image, has-poster: bool,
    dim: bool, ring: bool, live: bool, lit: bool,      // lit = left of Now / watched
    label: string,                                     // gate text ("C", "S2")
}
export global RiverState {
    in property <[RiverNode]> nodes;
    in property <length> line-y;                       // 640 / 700 / 730 / 780 per page (boards)
    in property <length> target-offset;                // set by Rust; Slint animates `offset` to it
    in property <int> focus;                           // index into nodes, or -1 when focus is above/below the line
    in property <length> lit-to;                       // line is accent up to here (Now point, or progress)
    in property <[length]> curve;                      // Information only: y per x step (§6.2)
    callback node-clicked(int); callback node-hovered(int);
    callback scrub(length); callback scrub-end();
}
```

- Labels **alternate sides** and keep a minimum gap so they never overlap; Rust (`src/river/layout.rs`) assigns `x` and `side` from estimated label widths (`kicker`, `title`, `sub` widths at their sizes + 82 px when a poster is shown) — the boards were laid out by exactly this rule (min 20 px between labels on the same side; above-labels never start under the focused block).
- The **focused block** (big title / poster / buttons above the Now point) is page-specific markup, not a node.
- Above-labels sit with their bottom 30–36 px above the line; below-labels with their top 30–36 px below. Poster thumbnails in labels are 56 × 84, radius 4.

### 4.4 Moving along the line

- **◀ ▶** move focus one node; Rust sets `target-offset` so the focused node lands on the **Now point (x 325)** on list pages. On detail pages (Movie, Show, Collection) the line is fixed and the focus ring moves along it; it scrolls only when focus would leave the screen.
- `animate offset { duration: 260ms; easing: ease-out; }`. (Reduce motion skipped for v1.)
- **Hold ◀ ▶** (or **hold** on Show / Collection): jump to the next gate (letter, season, year).
- **Mouse**: wheel / horizontal swipe = ±1 node per notch; drag = `scrub(dx)` live, `scrub-end` snaps to the nearest node; click a dot = focus it; click a time-scale, A–Z or season label = jump; edge arrows fade in within 160 px of either end; pointer hides after 3 s idle. Hover highlights only (dot grows 1.4×, label to ink), never moves the line.
- Only nodes with `x - offset` within −200 … 2120 are instantiated (filter in Rust) so long lines stay cheap (F6).

### 4.5 Focus regions and `river_tile_rects`

Each page has up to four regions, top to bottom: **section nav** → **page controls** (sub-tabs, sort pills) → **the line** (focus node; Up from it goes to the focused block's buttons when it has any) → **bottom row** (league filters, A–Z strip, Not opened yet). `river_tile_rects` returns rects for the visible targets only (same "only when visible" pattern as the Movie page elsewhere). The node rect is its dot + label.

## 5. Shell (`ui/river/shell.slint`)

- Section nav top-left at (96, 56): **Tonight · Library · Collections · Sports · Apps · Information · Settings** (Sports only when `SportsSettings.tab-visible`). Clock top-right (44 px) with a page-specific note ("PM · 41° cloudy", "PM · Kansas City", "PM · Thu, Dec 17").
- A soft accent glow (radial, ~20 % alpha) sits behind the line around the Now point.
- Shared overlays mount as in every shell: `TickerBar`, screensaver, `TvPlayerHud`, Up Next, Sleep warning, toasts, Quit dialog, Quick switch, Weather card.
- Detail pages replace the nav with **‹ Back-to** + a breadcrumb ("‹ Library · Movies · Continue watching").

## 6. Pages

### 6.1 Home — "Tonight" (board `RiverHome`, line y 640)

- Now: **Up next** with a 400 × 225 still, eyebrow `NOW · UP NEXT`, title, `S2 · E5 "…" · 48 min left`, **Resume** below the line.
- Left of Now, faded: `EARLIER` + the last thing you were watching.
- Along the line (time scale NOW · 9 PM · MIDNIGHT · MORNING · SAT · SUN): **new episodes** of shows you watch (violet), **weather changes** (teal), **Leaf full by** (green), coming days' weather. **No sports.**
- Bottom: "New today drifted in: …" (recently added titles, max 3).
- **Nothing up next** (board `RiverHomeEmpty`): the newest addition takes the Now point — still, eyebrow `NOTHING UP NEXT · JUST ADDED`, title, `2024 · Brady Corbet · 3h 35m · added today`, **Play** · Details below the line. EARLIER shows what you finished (`Finished Dune: Part Two · last night`). The bottom line becomes `You're all caught up · also new: …` (the next additions). The rest of the line is unchanged.

### 6.2 Information (board `RiverInfo`, curve)

- **The line is a curve**: y = `700 − (temp − 33) × 6` scaled to the forecast's min / max, smoothed (Catmull-Rom → Bézier; the board's path is the reference). Nodes sit on the curve.
- Now: big temperature (150 / 700) + condition, `Feels like · wind · humidity`; under the line: H / L today and Leaf charge.
- Nodes: hours (teal), **advisory** (amber, always above), **Leaf full** (green), days ahead across **3 days (72 hourly points)**. Time scale follows those 3 days.
- **No Leaf** (board `RiverInfoNoLeaf`; no Leaf account, or no report in 24 h): no Leaf line under the H / L, and the Leaf node's slot goes to the next weather event (`7:31 AM · Sunrise · 34° · fog`). Nothing else moves.

### 6.3 Apps (board `RiverApps`, line y 640)

- Now: last opened app — brand tile 400 × 225 (brand colour + name), `LAST OPENED · 20 MIN AGO`, title, "opens in Brave · Guide brings you back", **Open**.
- Line: every opened app by last use, dot in its brand colour; time scale NOW · TODAY · YESTERDAY · THIS WEEK · EARLIER.
- Bottom: `Not opened yet: …` + **+ Add site** (opens the existing site editor).

### 6.4 Sports (board `RiverSports`, line y 640)

- Now: the live (or next) game: eyebrow `● LIVE · NFL · Q3 8:12` (live colour, pulsing), two team rows at 76 px with scores right-aligned, venue · channel, **Watch** / **Box score** below the line. The Now point is the live colour.
- Left: finals, faded. Right: other live games, then tonight, then the weekend.
- Bottom: league filters **All · NFL · NBA · NHL · NCAA · EPL** (from the leagues the app already knows). ▼ from the line enters it.
- **Views:** sub-tabs under the nav (x 96, y 132, 22 px, like Library's): **Scoreboard** (default) · **Competitions**. ▲ from the line (or from the Now block's buttons) reaches them. Competitions events are not on the Scoreboard line.
- **No games today** (board `RiverSportsQuiet`): the Now point is **hollow** (3 px accent ring, no glow, no pulse); above it `NO GAMES TODAY · NEXT UP`, the next game and its day · time · league · venue · channel; **Remind me** · Details. A dim italic `quiet until Saturday` sits on the empty stretch of line, then the weekend's games. Nothing in the next 7 days → title `Nothing scheduled`, no buttons, the line stays empty with the time scale.

#### 6.4.1 Competitions (board `RiverCompetitions`, line y 640)

- **Type colours** (shared with Cinematic): Golf `#7EE8A8` · Tennis `#E8D66A` · Motorsport `#FF8F8F` · MMA `#C9A7FF` · Boxing `#FFBA66` (F7). Dots and label kickers use them; the Now point stays the accent.
- Now: the event on now or next — eyebrow `TONIGHT · 9 PM · BOXING` (or `ON NOW · …`, pulsing), title (68 / 700, one line), venue · channel · main-event time; **Remind me** (or **Watch** while on now, when the channel maps to an app) · Details.
- Line: events by date, kicker `SAT 11 AM · GOLF` + name; multi-day events (golf, tennis, rallies) get one dot per day with the day's round. Left of Now, faded: last week's events. Time scale LAST WEEK · NOW · SATURDAY · SUNDAY · JANUARY (week / month labels as the line gets longer).
- Bottom: type filter **All · ● Golf · ● Tennis · ● Motorsport · ● MMA · ● Boxing** (only types that have events).
- No live leaderboards, standings or results in v1 (the events source has none).

### 6.5 Library landings (boards `RiverLibraryMovies`, `RiverLibraryTV`, line y 700)

- Sub-tabs under the nav: **Movies · TV Series · Browse all** (current underlined in accent).
- Now: poster 200 × 300 + eyebrow (`CONTINUE WATCHING` / `UP NEXT`), title, meta, progress bar 360 wide; **Resume** + **Details / Episodes** below the line.
- Line, Movies: CONTINUE (amber) → ADDED TODAY (violet) → THIS WEEK (teal) → EARLIER (muted); left: `WATCHED` faded.
- Line, TV: NEW TONIGHT / NEXT UP (amber, violet for new) → NEW THIS WEEK → ADDED; left: `FINISHED` faded.

### 6.6 Browse all (boards `RiverBrowseMovies`, `RiverBrowseTV`, line y 700)

- Sort pills top-right: **A–Z** (default) · Year · Recently added · Unwatched. Year turns gates into years; Recently added gives the landing's time line.
- **Letter gates** (40 px circles on the line) where the letter changes. Titles hang off with poster, year, runtime / seasons.
- Now: poster + `D · 16 OF 1,248 MOVIES` + title + meta; **Play / Details** (TV: **Episodes / Shuffle**).
- Bottom: **A–Z strip** `# A … Z` (22 / 500), current letter in accent; ▼ enters it, OK jumps.

### 6.7 Movie page (board `RiverMovie`, line y 780)

- Top: ‹ Library breadcrumb; poster 260 × 390; title, meta, overview, cast; **Resume · 1h 12m left** · From start · Trailer.
- **Line = runtime** from x 96 (0:00) to x 1300 (end). Lit (accent gradient) to the resume point; the Now point sits there with `YOU STOPPED HERE · 1:34 · CH 4` above.
- **Chapter ticks** (4 × 24) with `CH n · m:ss` below; ◀ ▶ step chapters, OK plays from that chapter. Click anywhere on the line = play from there.
- **No chapters** in the file (F3) → ticks every 10 min.
- END diamond; then a **dotted line** (violet) into **More like this** (3 titles with posters; same source as the other UIs).

### 6.8 Show page (board `RiverShow`, line y 780)

- Top: as the Movie page; buttons **Resume S2 · E5 · From S1 · E1 · Shuffle**.
- **Season pills** (`S1`, `S2`, 44 × 36) on the line, each with a label above (`SEASON 2 · 2025 · 4 of 10 watched`).
- **Finished seasons fold** into short amber ticks (48 px apart) with a one-line summary under them; the current season shows every episode as a 14 px dot with `En` + title below, staggered on **two rows** (44 px apart).
- Lit up to **Up next**; label above it: `UP NEXT · S2 · E5`, title, minutes left.
- After the last episode: dotted line + `MORE LIKE THIS ›`. Many seasons → the line scrolls; ◀ ▶ = episodes, hold = seasons.

### 6.9 Collections (board `RiverCollections`, line y 700)

- Sub-tabs **All · Movies · TV**; sort pills **A–Z** (default) · Recently updated · Unwatched. The chosen sort is remembered for the session.
- A–Z: letter gates; each label = Plex collection cover + `n OF m WATCHED` + title + `Next: …`; finished collections amber with ✓.
- Now: cover 200 × 300, `A · 1 OF 18 COLLECTIONS`, title, counts, progress; **Continue** (plays the next unwatched) · **Open collection**.

### 6.10 Collection page (board `RiverCollection`, line y 780)

- Top: ‹ Collections; Plex cover 260 × 390; title, `33 movies · 2008–2025 · 12 watched`, progress; **Play {next}** · **Shuffle unwatched**. Sort pills: **Release year** (default) · Timeline · Unwatched.
- **Line = release years** at 137 px per year; the years along the bottom (y 900), current year in accent. Movies are 14 px dots at their year, clustered ±11 px when a year has several.
- Under each year: **one title + "+n"**, two staggered rows. Watched = amber with ✓.
- Lit up to the **first unwatched in release order**; label above it with a 70 × 105 poster: `UP NEXT · 2013`, title, runtime, "first unwatched in order". Watched-out-of-order movies after it stay amber.
- Past the visible years: dotted line + `2021 → 2025 · 10 MORE ›` at the right edge; moving that way scrolls.
- **Timeline** sort keeps the line but orders movies by story order (from the collection's own sort, if Plex has one; else hide the pill).

### 6.11 Empty states (summary)

| Page | When | What shows |
|---|---|---|
| Home | nothing up next | Just added at Now (§6.1, `RiverHomeEmpty`) |
| Home | nothing up next **and** nothing added in 30 days | a random unwatched film at Now, eyebrow `YOUR LIBRARY` |
| Information | no Leaf | weather nodes fill its slot (§6.2, `RiverInfoNoLeaf`) |
| Information | no weather | the line is flat and dim; Now shows `Weather unavailable` + reason + **Retry** |
| Sports | no games today / none this week | hollow Now point, next game (§6.4, `RiverSportsQuiet`) |
| Competitions | no events in 30 days | hollow Now point, `No competitions scheduled`, filter hidden |
| Library landings | a group is empty | its time label and dots are skipped; all empty → `Your library is empty` + **Open Settings › Server** |
| Collections | no collections | `No collections yet` at Now, `Collections you make in Plex appear here`; no gates |
| Apps | nothing opened yet | the first app A–Z at Now with `NOT OPENED YET`; the line runs A–Z |

## 7. Settings (boards `RiverSettings`, `RiverAccounts`, line y 700 / 730)

- The line holds the categories: Display · Screensaver · Ticker · Accounts · Streaming sites · Server · Sports · What's new · Diagnostics · **Quit tvdash** (live colour). Each label = name + one-line status.
- The open category shows its rows **above the Now point** as a list: 21 px label, optional 15 px note, value + `›` or a switch on the right; 1 px dividers; the focused row gets an accent-tinted background and a 3 px accent bar on its left.
- **Same rows as the other UIs.** Display adds **Accent** (§0). **Dashboard UI** opens the shared picker (§10).
- **Accounts** (board `RiverAccounts`): one row per `AccountRow` (R11): status dot (`ok` green, `off` muted, `warn` amber), `name · status`, detail line, buttons from `primary` / `secondary` (focused primary uses the accent). Then **Run setup again ›** when first-run is enabled.
- ◀ ▶ categories, ▲ ▼ rows, ▶ from a row moves onto its buttons, OK acts.

## 8. Search

River has no Search page of its own in v1 (*default*); the shared search keeps working where it opens today.

## 9. Startup animation (*Jason's pick: **Sunrise***, `Skin::River`)

**See it move:** `concepts/RiverOpenSunrise.dc.html` plays it on a 5 s loop (open it in a browser, or the canvas page **Openings**, board *River · CHOSEN · Sunrise*); `concepts/RiverOpenSunrise-frames.png` shows four key frames. The thin timeline along the bottom of the preview is not part of the UI.

The line is a **horizon**: a warm sun rises from below it at the Now point, its light runs along the line, and the sun shrinks into the Now dot.

| Stage | Time | What moves |
|---|---|---|
| Horizon | 0 → 0.5 s | The line fades in across the screen (no drawing), dim ink |
| Sunrise | 0.2 → 1.2 s | A soft sun (160 px radial: `#FFF1D6` core → accent → transparent, drawn at 1.6× scale) rises 170 px from **below** the line to sit on it at x 325. Everything under the line is clipped, so only its top shows, like a real horizon. A warm sky glow (radial, ~28 % accent at the horizon) grows above it |
| Light | 0.8 → 2.0 s | A band of warm light spreads out along the line from the sun in both directions (scaleX 0.05 → 1.3 from x 325) and fades; the sky glow settles to 35 % and stays |
| Now | 1.2 → 1.75 s | The sun shrinks (1.6 → 0.25) into the Now point; the Now dot pops (0 → 1.25 → 1) and the lit part fills from the left edge to it |
| Hold | to 1.5 s, then only while Home data isn't ready (max `startup.max_hold_secs`) | The sun stays on the horizon, breathing gently (scale ±4 %, 1.6 s) |
| Labels | 1.6 → 2.9 s | Focused block rises 12 px into place; nav, clock and time scale fade in; node labels fade up left → right, 60 ms apart (the preview spaces them 150 ms so the order is visible) |

Slint: the clip is a `Rectangle { clip: true; height: line-y; }` holding the sun; the light band and sky glow are `Rectangle`s with radial `@radial-gradient` brushes animated on `opacity` / `width`. Reduce motion: no rise or spread — the line, Now point and labels fade in together over 300 ms.

```rust
// src/intro.rs
Skin::River => (Duration::from_millis(1500), Duration::from_millis(1400)), // logo_len, reveal_len
```

Settings › Startup animation **Off** goes straight to Home; **Preview** replays it.

---

# Part C — Shared change

## 10. Picker: River tile

In `ui/shared/dashboard_picker.slint` add the `"river"` preview (board `RiverPicker`): navy `#0C0F1C`, a 3 px line across at 60 % height (accent → ink fading), an 18 px accent Now dot with glow at the left, a bold title above it, and four small coloured dots along the line. Name / sub / description from §2. With River added there are more than four choices, so the picker already uses rows of four (R9). The Cinematic tile on the board is **not** part of this branch.

---

## 11. Open questions

| # | Question | Default |
|---|---|---|
| 1 | Accent options | Amber, Teal, Violet, Rose (decided) |
| 2 | Chapters missing | Ticks every 10 min (decided) |
| 3 | Collection "last opened" | **Removed** (decided) |
| 4 | Search page in River | None in v1 (decided) |
| 5 | How far the Home line looks ahead | Through Sunday / 3–4 days (decided) |
| 6 | Sports league filter list | Leagues the app already has (no followed teams) |
| 7 | Information curve range | 3 days / 72 hourly points (decided) |
| 8 | Reduce motion | Skipped for v1 (decided) |
| 9 | Browse all loading | Lazy: current letter + neighbors, jump on letter click (decided) |

## 12. Task list

1. **Find-first table** (§1.1), committed.
2. **Plumbing** (§2–3): enum, feature, stub, laptop mount, font, `Skin::River`.
3. **River component + layout** (§4.3–4.4): `ui/river/river.slint`, `src/river/{mod.rs, layout.rs}` with unit tests for side assignment, spacing and offset maths.
4. **Shell + focus** (§4.5, §5): nav, clock, overlays, `river_tile_rects`, the `"river"` branches (R6).
5. **Home** (§6.1) · **Information** (§6.2) · **Apps** (§6.3) · **Sports** (§6.4) · **Competitions** (§6.4.1, F7).
6. **Library landings** (§6.5) · **Browse all** (§6.6).
7. **Movie** (§6.7, incl. chapters F3) · **Show** (§6.8).
8. **Collections** (§6.9) · **Collection** (§6.10).
9. **Settings + Accounts** (§7) · **picker tile** (§10) · **startup** (§9).
10. **Mouse pass** (§4.4): hover, click, wheel, drag + snap, label jumps, edge arrows, pointer hide.
11. **Empty states** (§6.11) — each reachable with a debug flag or by clearing the data source.
12. **Polish**: 1080p / 1440p / 4K, Reduce motion, long titles (ellipsis), tests per crate.

## 13. Done when

- [ ] Settings › Display › Dashboard UI offers **River** in every UI (shared picker, with its preview); the choice survives a restart.
- [ ] Every page in §6–7 matches its board at 1080p; labels never overlap; nothing runs off-screen.
- [ ] ◀ ▶ always moves along the line, and the focused item ends up at the Now point (list pages).
- [ ] Mouse: hover, click, wheel, drag + snap and label jumps all work and stay in step with the remote.
- [ ] Home shows **no sports**; Sports filters by league.
- [ ] Movie page plays from a chapter (or a 10-min tick); Show page folds finished seasons; Collection page lights up to the first unwatched in release order.
- [ ] Collections default to **A–Z**.
- [ ] Sports has **Scoreboard · Competitions**; Competitions shows golf, tennis, motorsport, MMA and boxing events in their type colours and filters by type.
- [ ] Every row of §6.11 matches its board or description.
- [ ] The intro respects Off / Preview.
- [ ] Builds with `--no-default-features --features ui-river` and with default features.

## Change log

| Date | Change |
|---|---|
| 2026-12-18 | First version, from the River boards (Home, Apps, Information, Sports, Settings, Accounts, Library ×2, Browse all ×2, Movie, Show, Collections, Collection, picker) |
| 2026-12-18 | Review answers & F1–F6: removed followed teams and collection "last opened"; Information curve set to 3 days (72 hourly points); Central Time (`America/Chicago`); Reduce motion skipped for v1; lazy Browse all by letter |
| 2026-12-18 | Added Competitions (§6.4.1), Scoreboard · Competitions tabs, empty states (§6.11: `RiverHomeEmpty`, `RiverInfoNoLeaf`, `RiverSportsQuiet`), startup storyboard `RiverIntro` and animated `RiverIntroLive` |
| 2026-12-18 | Startup replaced with **Sunrise** (picked from three concepts on the canvas Openings page); `RiverIntro` / `RiverIntroLive` removed, `RiverOpenSunrise` + key-frame sheet added |
