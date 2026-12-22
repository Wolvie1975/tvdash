Removed. Its best parts live in Orbit: see docs/orbit-refresh/.

# tvdash — Circular dashboard UI: build spec for a coding agent (2026-12-20)

**What it is:** a new dashboard UI built around a **huge dial at the left edge** of the screen. Only the dial's rim shows; the sections are written around it, and **▲ ▼ turns the dial** so the current section sits at the **3 o'clock pointer**. Everything else on the page follows the same idea: lists run along **arcs**, some pages put a **second dial on the right edge** that turns posters or pages past a pointer, the Show page is a set of **rings**, live games are **filling rings**, and the startup is a ring that becomes the dial. Dark, quiet, one mint accent.

Circular is a **new UI** next to Metro, PS5, Orbit, Float, GNOME, River and Cinematic. It replaces nothing, and Metro stays the default. "Circular" is the working name; renaming it later only touches §2 and §9. It must not look like Orbit: Orbit uses bubbles and a curved app dial on the page; Circular's navigation itself is the dial.

- **Concepts:** design canvas https://claude.ai/artifact/HDa1q7Nz2wDREHNDQt4b3x (second row, **Circular menu · every section**; the **Pie ring** board below it is the reference the Show page grew from). Every chosen board is in [`concepts/`](concepts/) as a `.png` picture plus its `.dc.html` markup; [`concepts/README.md`](concepts/README.md) maps each file to its screen. Titles, times, scores, weather and counts are **sample data**. Posters and backdrops are **placeholder gradients**, app and team logos are coloured initials.
- **Base:** `development` merged into the branch at `4f07fa9` (**v1.20.0**, River and Cinematic merged). Branch: **`feature/circular-ui`**.
- **Already in this branch:** River (`ui-river`) and Cinematic (`ui-cinematic`). **Not in this branch:** Googlebook (`feature/googlebook-ui`). Both add an enum variant, a feature, a stub, a mount line and a picker tile (§2, §3, §9); whichever lands second merges those lists by keeping both entries. They share no other code. Circular sits **after** Cinematic in every list.
- Sizes are px at **1920×1080**. Scale with `TvUi.u`. For any size this spec doesn't give, **read the board's markup**: every element is inline-styled in px at 1920×1080.

---

## 0. Decisions (all made by Jason unless marked *default*)

| Topic | Decision |
|---|---|
| Role | **New UI** (`dashboard_ui = "circular"`). Metro stays the default |
| Idea | The section menu is a **huge dial at the left edge**; ▲ ▼ turns it, the current section sits at the 3 o'clock pointer, neighbours shrink and fade as they turn away |
| Home | **v2 · Up next as the backdrop** (revised 2026-12-20, replaces B): the Up next item's backdrop fills the whole screen behind the dial and the page (no small still); title 130, episode line, progress, **Resume** · Episodes; along the bottom **Tonight** (3 lines), **Recently played** (last 4 titles as small posters with progress) and **Apps** (4 round logos, 2 × 2). No sports on Home |
| Apps | **1 · App arc**: all apps A–Z on a **second arc** just outside the dial's rim; ▶ moves onto it, ▲ ▼ slides along it, the focused app grows; its details (name, last opened, how it opens, **Open**) on the right |
| Information | **3 · Clock face**: a 12-hour clock with each hour's temperature around the outside, the rain window marked on the rim, an inner arc showing **Leaf charging from now until full**, the hand at now; key + advisory + **Check Leaf** on the right; 5-day forecast along the bottom |
| Library | **2 · Facing dials**: a **second dial at the right edge** (mirror of the section dial) turns the posters past its pointer; Movies · TV Series · Browse all tabs and shelf chips at the top, the focused title's details in the middle on a soft glow of its colour. Movies is the default |
| Browse all | **2 · Letter arc + poster dial**: All, #, A–Z as round keys on an arc beside the section dial; results turn on the right poster dial; details in the middle. ‹ Library and Movies | TV Series in the header. "All" = 10 random titles in A–Z order |
| Movie page | **3 · Page dial**: the right dial turns through the movie's own pages: **Overview · Cast & crew · Trailer & extras · Collection**; the selected page fills the middle. Backdrop behind the page |
| Show page | **3 · Season + episode rings** (from the **Pie ring** idea): inner ring = seasons as wedges, outer ring = the focused season's episodes as wedges (watched / in progress / not started shading), hub = Up next. Must handle **Grimm: 6 seasons × 22 episodes** |
| Collections | **1 · Collection arc**: collections A–Z on the arc beside the dial (poster thumbnail + name + count); poster and details on the right. Default sort **A–Z** |
| Collection page | **2 · Year dial**: the movies turn on the right dial in **release order** with their years; **decade buttons** with counts at the top; ▲ ▼ one movie, ◀ ▶ jumps a decade (for 200+ title collections). Every movie shows its year |
| Sports | **Scoreboard 2 · Live game rings**: each live game is a ring that **fills as the game clock runs**, with logos and score inside; **Upcoming** and **Final** lists below. Scoreboard · Competitions tabs, league pills on their own line |
| Competitions | Same layout: live events as rings in their **event-type colour**, filling with holes / laps / sets played; Upcoming and Results sorted by event type; event-type pills (All · Golf · Tennis · Motorsport · Combat · Darts) |
| Settings | **3 · Section dial**: the right dial turns through the sections (Display · Accounts · Streaming sites · Sports & Ticker · Server · Diagnostics · What's new · **Quit tvdash** in red); the selected section's options in the middle. Same options as the other UIs |
| Dashboard UI row | Opens the **shared `TvDashboardPicker`** (`Page::DashboardPicker`) |
| Startup | **B · Ring becomes the dial**: a ring draws itself around "tvdash" in the centre, then grows and slides left until it is the edge dial's rim (§8) |
| Accent | Settings › Display › Accent: **Mint** (default) · Amber · Sky · Rose (*default*: Circular-only setting) |
| Hover | Anything an air mouse can hover gets the same highlight as remote focus; the mouse wheel over a dial turns it |
| Scrolling | Vertical only (dials and arcs turn with ▲ ▼), never sideways |
| Time zone | **Central Time** everywhere |

---

## 1. What was checked while writing this

Checked against the branch at `4f07fa9` (v1.20.0). Line numbers in C3–C5 are from v1.19.0 and may have moved a few lines with Cinematic's merge; search for the River entries.

| # | Fact | Where |
|---|---|---|
| C1 | `DashboardUi { #[default] Metro (aliases "classic", "paper", "blades"), Ps5, Orbit, Float, Gnome, River, Cinematic }` with `ALL`, `as_str`, `name`, `sub`, `description`, `parse` | `crates/core/src/config.rs:167` |
| C2 | Features `ui-metro, ui-ps5, ui-orbit, ui-float, ui-gnome, ui-river, ui-cinematic`, all in `default`. `build.rs` maps `("UI_RIVER", …)` and `("UI_CINEMATIC", "shell-cinematic", "cinematic/shell.slint", "stubs/cinematic.slint")` and lists every feature in the "needs at least one" message | `crates/app/Cargo.toml`, `crates/app/build.rs` |
| C3 | `ui/laptop.slint`: `import { RiverShell } from "@shell-river"`, bg/font per UI, Metro's mount excludes every other UI, `if !FirstRun.active && Display.dashboard-ui == "river": RiverShell { … }` | `ui/laptop.slint:26–65` |
| C4 | `enum Skin { …, River }`, `From<DashboardUi>`, `logo_len` / `reveal_len` per skin | `crates/app/src/intro.rs:19,36,75,88` |
| C5 | **River's pattern** (use it): its own Rust module `src/river/` (`wire`, `sync`, `step_focus`, `focus_index`, `layout.rs`, `pages.rs`), wired from `callbacks.rs:57`, synced from `tv_nav.rs:825`, keys at `tv_nav.rs:5751`, rects at `tv_nav.rs:3725`. River also builds its line as a Slint `Path` from a Rust command string (`curve-commands`). **Don't** add dozens of functions to `tv_nav.rs` the way GNOME did | `src/river/`, `ui/river/river.slint`, `src/tv_nav.rs` |
| C6 | Orbit already places items around circles with `Math.sin` / `Math.cos` (`ui/orbit/apps.slint`, `ring.slint`) and draws arcs in `ui/shared/arc_ring.slint`; reuse the arc helper | `ui/orbit/`, `ui/shared/arc_ring.slint` |
| C7 | `Page { Home, Apps, Information, Library, Show(String), Movie, Collection(String), Collections, Sports, Search, Settings, DashboardPicker, QuickSwitchPicker, ClockFacePicker }` | `crates/app/src/shell_tv.rs:68` |
| C8 | Shared picker `TvDashboardPicker`: rows of 4, preview per `choice.id`, Back after the last tile | `ui/shared/dashboard_picker.slint` |
| C9 | Fonts bundled today: Archivo, Inter, JetBrains Mono, Manrope, Open Sans, Oswald, Rubik, Space Grotesk, Tilt Neon. **Sora is not bundled** | `assets/fonts/` |
| C10 | Weather (current, hourly, daily, advisory) and Leaf state / "full by" via the Info bridge (`bridge::river_weather()` is the River helper) | `bridge/info.rs`, `bridge/mod.rs:239` |
| C11 | Sports and competitions come from the events schedule (MyNewsFeed DB); no follows | sports models |

### 1.1 Find these first

Answer each row, write the answer into this table, and commit it with the first change. If an answer breaks an assumption here, **stop and report**.

| # | Question | Answer |
|---|---|---|
| F1 | Performance of a **1640 px circle** clipped mostly off screen (the dial) plus ~40 tick `Path`s, animated by rotation, at 1080p and 4K on the laptop. If it drops frames, pre-render the dial face to an image once and rotate only the labels | Pending live host test at 1080p/4K; fallback (confirmed): pre-render the dial face and rotate labels only |
| F2 | Can Slint `Path` arcs (wedges for the Show rings, live-game rings) be built from a Rust command string (River does this for its line)? | **Yes** — River uses `curve-commands` from Rust (`src/river/layout.rs`, `pages.rs`). `ui/shared/arc_ring.slint` is also available for simple rings |
| F3 | Does an episode in the season list carry watched state and `viewOffset`, so the episode ring can shade without a second request? | **Yes** — `crates/media/src/plex.rs` carries `view_offset_ms` and watched state (`view_count` / `viewed`) on episode records |
| F4 | Is there a game-clock fraction (period + time left) for live games? The rings fill by it; without it they fill by period only | **Yes** — `crates/events/src/scoreboard.rs` provides `period: Option<i32>`, `display_clock: Option<String>`, and `parse_clock_secs()`; fallback (confirmed): fill by period |
| F5 | For competitions: holes played / laps / sets — which events give a progress number? Without one the ring shows a slow pulse instead of a fill | **Partial** — `live_details_json` (via `parse_live_details`), `status_text`, and `period`/`display_clock` carry whatever the feed supplies; events with no numeric progress show a slow pulse |
| F6 | Does the Leaf data give a "full by" time? The clock face's inner arc ends there; without it the arc stops at the current charge level | **Yes** — `crates/app/src/leaf.rs` provides `stop_at: DateTime<Utc>` and `target_pct: u8` on `ChargeSession` (with `compute_now()` computing `target_frac` and time left) |
| F7 | **Recently played** on Home: does tvdash already load Plex watch history (`/status/sessions/history/all`, newest first), or only On Deck? Home needs the last 4 played items (movie or episode) with their progress / watched state | **Only On Deck** (`continue_watching` in `crates/media/src/plex.rs:1077`). Home v2 currently populates Recently played from `HomeState.up_next` items 1–4 (falling back to `Library.continue_watching`); true history needs a `/status/sessions/history/all` fetch |

---

## Ground rules

- **Data comes from what the other UIs already use.** Circular is a new way of drawing the same models.
- **Follow River's module pattern** (C5): `src/circular/` owns the dial maths, layout, focus and syncing; `tv_nav.rs` only gets River's three hooks.
- **Text stays upright** on every dial and arc (Slint can't set text along a curve); only positions follow the curve.
- **No blur, no 3D.** Far items get smaller and fainter instead of tilting.
- **One focus per screen**: mint fill on the focused pill / button with a 3–4 px mint ring, or a 4 px `#E9FBFF` outline on posters. Hover = focus.
- Tests per crate, lightest first, `-j 2` (as `GEMINI.md`). Dev loop: `--no-default-features --features ui-circular`.
- Do not bump the version; Jason runs the release build and RPM.

---

# Part A — Plumbing

## 2. `DashboardUi::Circular`

- Add `Circular` to the enum, `ALL`, `as_str` (`"circular"`), `parse`, and:
  - `name`: **Circular**
  - `sub`: **Edge dial · Rings**
  - `description`: **A big dial at the edge of the screen turns through the sections; lists run along arcs and rings.**
- Config: `[display] circular_accent = "mint" | "amber" | "sky" | "rose"` (default mint).

## 3. Features, build, wiring

| File | Change |
|---|---|
| `crates/app/Cargo.toml` | `ui-circular = []`; add to `default` |
| `crates/app/build.rs` | `("UI_CIRCULAR", "shell-circular", "circular/shell.slint", "stubs/circular.slint")`; add `ui-circular` to the "needs at least one" message |
| `ui/stubs/circular.slint` | `export component CircularShell inherits Rectangle { }` |
| `ui/laptop.slint` | Import `CircularShell` from `@shell-circular`; bg `CircTheme.bg`, font `CircTheme.font`; add `"circular"` to Metro's exclusion list; mount like River (C3) |
| `ui/app.slint` | Export the Circular globals (like River) |
| `src/main.rs` | `mod circular;` |
| `src/callbacks.rs` | `crate::circular::wire(laptop);` |
| `src/tv_nav.rs` | River's three hooks: sync, keys, `circular_tile_rects` (C5) |
| `src/intro.rs` | `Skin::Circular` + timings (§8) |
| `assets/fonts/` | `Sora[wght].ttf` (variable, OFL, from google/fonts) + `OFL-Sora.txt`. Import from `ui/circular/theme.slint` |

---

# Part B — Circular UI

## 4. Foundation

### 4.1 Tokens (`ui/circular/theme.slint`, `export global CircTheme`)

| Token | Value | Use |
|---|---|---|
| `bg` | `#0C1013`, with a radial `#1D2A2B` glow top-right | Page background |
| `dial-face` | radial `#0C1013` → `#121A1D` (60 %) → `#172225` | Both dials' faces |
| `dial-edge` | `#2A3A3D` (2 px) | Dial outline; inner guide circle `#1F2C2F` |
| `tick` | `#F2F5F7` @ 50 % (every 12°, 3 px, 34 long) / @ 18 % (every 2°, 2 px, 16 long) | Rim ticks |
| `ink` | `#F2F5F7` | Titles, focused text |
| `ink-2` | `#C9D3D5` | Summaries, list text |
| `muted` | `#B9C6C9` / `#9FB0B4` | Meta lines |
| `dim` | `#8A9A9E` / `#7D8D91` | Labels, hints |
| `line` | `#26363A` / `#34474A` | Rings, pill outlines, arc guides (`#F2F5F7` @ 10–14 %) |
| `accent` | Mint `#6EE7C8` · Amber `#FFBA66` · Sky `#7CC6F2` · Rose `#FF8F8F` | Pointer, focused pill, progress, current letter / decade |
| `on-accent` | `#062A22` | Text on accent |
| `focus-sel` | `#1F3A35` fill + 3 px accent ring | Focused list row |
| `live` | `#FF8A80` | Live dot, live rings |
| `rain` | `#7CC6F2` | Temperature gauge, rain window |
| `advisory` | `#FFD98A` | Advisory text |
| `danger` | `#FFB4AB` / `#FF8A80` | Quit tvdash |
| Event types | Golf `#4F9A5A` · Tennis `#C9B84A` · Motorsport `#D0553A` · Combat `#8A4AB0` · Darts `#3A7AC0` | Competition rings and badges |
| `font` | `"Sora"` | Everything |

### 4.2 Type scale

| Role | Size / weight |
|---|---|
| Dial label, current | 64 / 700 |
| Dial labels, ±1 / ±2 / ±3 | 34 / 26 / 20, 500, opacity 0.62 / 0.38 / 0.20 |
| Page title | 64–96 / 700, −2 % tracking |
| Eyebrow | 17–18 / 400, 0.18 em tracking, uppercase, accent |
| Body | 19–24 / 400, 1.45 line height |
| Arc items | focused 28–40 / 700; others 21–24 / 500 |
| Clock | 44 / 500 + `PM · 41° cloudy · Leaf 82%` 20 / 400 `muted`; **always drawn above the dials** (z-order) with a soft dark text shadow |
| Hints | 18 / 400 `dim` |

### 4.3 The dials (`ui/circular/dial.slint` + `src/circular/dial.rs`)

- **Section dial** (every page): centre (−300, 540), radius 820, so only the rim shows (right edge at x 520). Ticks from −40° to +40°. **Pointer**: a mint triangle at (524, 540) pointing left, with a soft mint band behind the current label (x 20 → 500, 96 high, fading in from the left).
- **Labels**: the current section at 0°, neighbours every 12° (±1, ±2, ±3), placed at radius 720, **right-aligned** to that point, upright. The list wraps (it's a wheel): above Home are Settings, Sports, Collections; below are Apps, Information, Library.
- **Turning**: ▲ ▼ (or the mouse wheel over the dial) rotates by 12° with a 260 ms ease-out; labels slide along the arc and resize / fade as they pass the steps above. Holding ▲ ▼ repeats. Changing section loads the page after 180 ms of rest (debounce), like the backdrop rule elsewhere.
- **Right dial** (Library, Browse all, Movie, Collection page, Settings): the mirror image, centre (2220, 540), radius 820 (left edge at x 1400), pointer a mint triangle at (1374, 540) pointing right. Items at radius 690–720, every 11–14°.
- **Arcs** beside the section dial (Apps, Browse all letters, Collections, Collection-style lists): radius 1000–1010 from the section dial's centre, items every 6.5–8°, the focused one at 0° (or where the board shows it), a faint guide arc.
- The geometry (angle → x, y; size and opacity per step) lives in `dial.rs`, so all pages share it. Positions are `property`s fed from Rust, animated in Slint.

### 4.4 Rings and wedges (`ui/circular/rings.slint`)

- `CircRing { fraction, color, radius, width }`: track in `line`, arc from 12 o'clock clockwise to `fraction` (live games, competitions, Leaf). Built with `Path` arcs (F2) or the shared arc helper (C6).
- `CircWedge { start, end, r1, r2, fill, pulled }`: one wedge; the focused one moves out 8–18 px along its bisector. Used by the Show rings.
- `CircKnob` is **not** used (the Knobs Settings concept wasn't picked).

### 4.5 Focus regions and `circular_tile_rects`

Regions: **section dial** (the current label is the target; ▲ ▼ turns) → **page header** (tabs, back button, pills, decade buttons) → **page body** (arc, right dial, rings, lists) → **action** (Resume / Open / Play). ▶ from the dial enters the page; ◀ from the page's leftmost target returns to the dial. When a right dial has focus, ▲ ▼ turns it instead of the section dial.

## 5. Shell (`ui/circular/shell.slint`)

- Section dial on the left (§4.3), clock top-right (right 96, top 52), hint line bottom-right (18 / `dim`).
- Content area from x 680 to 1824.
- Home and the detail pages (Movie, Show) put the item's backdrop full screen at 85 % behind a left-to-right scrim (`bg` 96 % → 35 %); the dial is drawn over it.
- Shared overlays mount as in every shell: ticker, screensaver, player HUD, Up Next, sleep warning, toasts, Quit dialog, Quick switch, weather card.

## 6. Pages

### 6.1 Home (`CircHome2.png`)

- **Backdrop:** the Up next item's art full screen, under a left gradient (`bg` 92 % → 72 % at 38 % width → 15 % at 75 % → 0) and a bottom gradient (380 px, `bg` 90 % → 0). The section dial is drawn over it. No small still.
- **Up next** (680, 210, 1000 wide): eyebrow `UP NEXT`; title 130 / 700; episode line 25; progress 600 wide (6 px, accent on `ink` @ 20 %); **Resume** (accent, focused) · Episodes (outline on a dark wash).
- **Bottom row** at y 720, three groups with small uppercase labels:
  - **Tonight** (680, 440 wide): 3 lines, time (86 wide, `muted`) + what (`9 PM The Bear · S4 E3 is new`, `11 PM Drizzle starts · 38°`, `Added The Brutalist · Conclave · Flow`).
  - **Recently played** (1150): the last **4** played titles (F7) as posters 104 × 156 with a progress bar at the bottom (accent; grey when watched), title (16 / 600, up to 2 lines) and `1h 12m left` / `S4 E2 · 18m left` / `Watched`. OK opens the item's page; Play key resumes it.
  - **Apps** (1676): the 4 most recent apps as 64 px round logos in a 2 × 2 grid.
- Focus: Resume on entry; ▼ moves to the bottom row (Tonight items → Recently played → Apps, ◀ ▶ across).
- Nothing up next → the newest addition takes the backdrop and title (eyebrow `JUST ADDED`, **Play**). Nothing played yet → Recently played is hidden and Tonight widens.

### 6.2 Apps (`CircApps1.png`)

- Apps on the arc at radius 1010, every 6.6°, A–Z; up to ±4 around the focus visible, sizes 104 (focused, with mint ring) / 64 / 56 / 48 / 42 and opacity 1 / 0.85 / 0.6 / 0.4 / 0.25; name beside each (40 focused, 24 others).
- Details (1290, 300): `APP 6 OF 10 · A–Z`, name 88, `Last opened yesterday`, `Opens full screen in Brave · F12 comes back` (Edge on Windows), **Open**.
- ▶ from the dial onto the arc, ▲ ▼ slides along it, ◀ back to the dial, OK opens.

### 6.3 Information (`CircInfo3.png`)

- **Clock face** centre (1160, 545), radius 330, face `#10171A`: hour numbers 1–12 inside (22 / `#6F8084`); each hour's temperature outside at radius 370 (22 / 600) for the next 12 hours from now; the **rain window** as a thick `rain` arc on the rim (from the hourly forecast's precipitation ≥ 50 %); the **Leaf arc** at radius 234 in accent from now to the "full by" time (F6), ending in a small ring; the hand points at now; centre: temperature 76 and condition.
- Label inside the top of the face: `Leaf 82% → full 6:10` in accent.
- **Key** (1560, 230): rain window, Leaf charging, advisory line, **Check Leaf** (10-minute gap as everywhere).
- **5 days** along the bottom (680, 966): day, high, low · condition.
- No Leaf → no inner arc and no key line; the label shows the sunrise time instead.

### 6.4 Library (`CircLib2.png` Movies, `CircLibTV.png` TV Series)

- Tabs **Movies · TV Series · Browse all** (680, 70), shelf chips below (Movies: Continue watching · Recently added · Recently released; TV: Continue watching · Start watching · Recently released).
- **Right dial** with posters at radius 700 every 13°: focused 170 × 255 with the focus outline, others 118 × 177 fading (1 / 0.8 / 0.55 / 0.35 / 0.25). The shelf wraps around.
- **Details** (680, 330, 600 wide): eyebrow with shelf + time left, title 68, meta, summary, **Resume** · From start. A soft radial glow in the focused poster's main colour behind the middle.
- ▲ ▼ turns the poster dial; ▲ from the top of the details reaches the chips, then the tabs.

### 6.5 Browse all (`CircBrowse2.png`)

- Header: ‹ Library · **Movies** | TV Series · `All · 10 random picks, A–Z`.
- **Letters** (All, #, A–Z) as 52 px round keys on the arc at radius 1000 beside the section dial, every 6.2°; the current one filled mint.
- **Results** on the right dial (as Library), **details** in the middle (`6 OF 10 · ALL`, title 76, meta, summary, **Play**).
- ▲ ▼ on the letters picks a letter; ▶ moves to the results dial.

### 6.6 Movie page (`CircMovie3.png`)

- Backdrop behind the page (§5).
- **Right dial** labels (left-aligned at radius 720, every 11°): **Overview · Cast & crew · Trailer & extras · Collection** (wrapping). Current 46 / 700, others smaller and fainter.
- Middle (680, 140, 660 wide): eyebrow `DUNE: PART TWO · 2024 · 2H 46M`, the selected page's title 72, then its content:
  - **Overview**: summary, meta, **Resume · 1h 12m** · From start · Trailer.
  - **Cast & crew**: up to 7 rows (round initials / photo 58, name, role), Resume + Trailer below.
  - **Trailer & extras**: rows with 16:9 thumbnails and lengths.
  - **Collection**: the collection's poster, count, **Open collection**.
- Entry: Overview. ▲ ▼ turns the page dial.

### 6.7 Show page (`CircShow3.png`, Grimm)

- Backdrop behind the page; header `‹ LIBRARY · TV SERIES`, title 64, meta (680, 120).
- **Rings** centre (1110, 650): **inner** seasons ring r 132–222, one wedge per season (S1…S6), current season filled mint; **outer** episodes ring r 234–340, one wedge per episode of the focused season: watched `#6EE7C8` @ 30 %, in progress full mint and pulled out 8–14 px, not started `#141C20` with a thin line. Wedge gap ~1–1.5°. Numbers upright in each wedge (17 / 700; focused 22).
- **Hub** (r 120): the season's poster colour, `UP NEXT`, `S3 · E10`, time left.
- **22 episodes fit** comfortably as wedges (16.4° each). Draw **as many wedges as there are episodes** (Jason's decision — no 24-wedge cap or paging).
- **Episode** (1540, 300, 284 wide): still, title, `Season 3 · 43 min`, **Resume**, **Cast & extras ›**.
- ◀ ▶ hops between rings, ▲ ▼ turns the ring that has focus; OK on an episode plays it.

### 6.8 Collections (`CircColl1.png`)

- Collections on the arc at radius 1010, every 7°: thumbnail (focused 80 × 120 with mint ring, others 52 × 78), name (34 focused / 22), `n movies`.
- Right: poster 200 × 300 (1290, 150) and details (1290, 500): `COLLECTION 7 OF 24 · A–Z`, name 60, count · years · watched, first 4 titles with years, `+ n more`, **Open collection**.

### 6.9 Collection page (`CircColPage2.png`)

- Header: ‹ Collections · name · count · years · watched.
- **Decade buttons** (680, 160): round 74 px, label `60s`, count below; current filled mint.
- **Right dial** with the movies in **release order**: focused 160 × 240, others 110 × 165; the year beside each poster on the left (focused one's year shows in the details instead, so it never sits under the pointer).
- **Details** (680, 330, 560 wide): `4 OF 25 · NEXT UNWATCHED`, title 64, meta, summary, **Play**.
- ▲ ▼ one movie, ◀ ▶ one decade (or OK on a decade button). Focus starts on the **first unwatched movie in release order**. 200+ titles: decade jump + turning; a decade with more than ~40 titles turns year by year with ◀ ▶ (*default*).

### 6.10 Sports — Scoreboard (`CircSports2.png`) and Competitions (`CircComp.png`)

- Tabs **Scoreboard · Competitions** (680, 70); pills on their own line below (leagues, or event types).
- **Live rings** (centres at x 840, 1170, 1500, y 420, radius 130, 12 px): track `line`, fill `live` (Competitions: the event-type colour) to the share played (F4 / F5); the focused ring gets an extra mint ring. Inside: league or type, logos (40) or type badge, score 50 / 700 or event name, `● Q2 · 3:05` / `● 12 of 18 holes`.
- **Upcoming** and **Final / Results** below (690, 620): two columns of rows (logos 38, matchup / event, time or result); Competitions lists sorted by event type.
- More than 3 live → the rings wrap to a second row and the lists move down (vertical only, no sideways scrolling). No live games → a `No live games` line and the lists move up.

### 6.11 Settings (`CircSet3.png`)

- **Right dial** with the sections (wrapping): Display · Accounts · Streaming sites · Sports & Ticker · Server · Diagnostics · What's new · **Quit tvdash** (danger colour).
- Middle (680, 120): section title 40, then rows 76 high (label left, control right): pills for choices (Accent: Mint · Amber · Sky · Rose; Time format; Sleep warning), a switch for Startup animation, `value ›` for Dashboard UI (`Circular ›` → shared picker) and Screensaver, an outline button for Clear recent apps. Other sections: the same rows as the other UIs.
- Quit → shared Quit dialog, **Cancel** focused first.

## 7. Search

No Search page of its own in v1 (*default*); the shared search keeps working where it opens today.

## 8. Startup animation (*Jason's pick: **B · Ring becomes the dial***, `Skin::Circular`)

**See it move:** the canvas board *Circular · Startup · CHOSEN* loops it every 5 s; `concepts/CircStartB.dc.html` holds the exact keyframes (CSS) and `concepts/CircStartB-frames.png` shows five key frames.

| Stage | Time | What moves |
|---|---|---|
| Draw | 0.3 → 1.8 s | A 300 px-radius ring centred on the screen draws clockwise from 12 o'clock (6 px accent over a 3 px `line` track) |
| Name | 0.7 → 2.2 s | **tvdash** (40 / 700) fades in and out in the middle of the ring |
| Become the dial | 2.0 → 2.9 s | The ring grows (× 2.73) and slides left (−1260 px) until it matches the section dial's rim, then hands over to the real dial |
| Home | 2.8 → 3.9 s | Dial face, ticks and pointer fade in; section labels slide in from the left along the arc; the clock and Home content rise 40 px into place |

Hold on the drawn ring while Home data isn't ready (max `startup.max_hold_secs`). Reduce motion: no movement, cut straight to Home. Settings › Startup animation **Off** skips it; **Preview** replays it.

```rust
// src/intro.rs
Skin::Circular => (Duration::from_millis(2000), Duration::from_millis(1900)), // logo_len, reveal_len
```

---

# Part C — Shared change

## 9. Picker: Circular tile

In `ui/shared/dashboard_picker.slint` add the `"circular"` preview: background `#0C1013`; a large dark circle whose right edge shows at ~30 % of the tile width, with a few tick marks and a mint pointer at its middle; a bold label "Home" beside the pointer; on the right a rounded block (the Up next still) and a mint pill. Name / sub / description from §2.

---

## 10. Open questions

| # | Question | Default |
|---|---|---|
| 1 | Accent options | Mint, Amber, Sky, Rose |
| 2 | Seasons longer than ~26 episodes | **As many wedges as there are episodes** (no cap / no paging) |
| 3 | Big decades on the collection page | Year steps when a decade has more than ~40 titles |
| 4 | No game-clock fraction (F4) | Rings fill by period |
| 5 | Dial too slow to animate (F1) | Pre-render the face, rotate labels only |
| 6 | Name | "Circular" until Jason renames it |

## 11. Task list

1. **Find-first table** (§1.1), committed.
2. **Plumbing** (§2–3): enum, feature, stub, laptop mount, font, `Skin::Circular`, `src/circular/` skeleton with River's three `tv_nav.rs` hooks.
3. **Dial maths and the section dial** (§4.3), turning + debounce; **right dial**; **arcs**.
4. **Rings and wedges** (§4.4).
5. **Shell** (§5) and focus regions (§4.5), `circular_tile_rects`.
6. **Home** (§6.1) · **Apps** (§6.2) · **Information clock face** (§6.3).
7. **Library** Movies + TV (§6.4) · **Browse all** (§6.5).
8. **Movie page dial** (§6.6) · **Show rings** with Grimm-sized data (§6.7).
9. **Collections** (§6.8) · **Collection page** with decade jump (§6.9).
10. **Sports** Scoreboard + Competitions (§6.10).
11. **Settings** (§6.11) · **picker tile** (§9) · **startup** (§8).
12. **Polish**: 1080p / 1440p / 4K, hover = focus, wheel turns dials, Reduce motion, long titles (ellipsis), tests per crate.

## 12. Done when

- [ ] Settings › Display › Dashboard UI offers **Circular** in every UI (shared picker with its preview); the choice survives a restart.
- [ ] Every page in §6 matches its board at 1080p; the clock is never covered by a dial; no text runs into another element or off screen.
- [ ] ▲ ▼ turns the section dial smoothly (no dropped frames at 1080p), labels stay upright and wrap around.
- [ ] Show page handles **Grimm (6 seasons × 22 episodes)** with both rings readable.
- [ ] Collection page jumps by decade and starts on the first unwatched movie.
- [ ] Sports has **Scoreboard · Competitions**; live rings fill with the game or event progress.
- [ ] Settings has the same options as the other UIs; Quit asks first with Cancel focused.
- [ ] Hover gives the same highlight as focus; the wheel turns a dial; nothing scrolls sideways.
- [ ] Reduce motion: no startup movement, dials snap instead of turning.
- [ ] Builds with `--no-default-features --features ui-circular` and with default features.

## Change log

| Date | Change |
|---|---|
| 2026-12-20 | Base updated to v1.20.0 (Cinematic merged into the branch): C1, C2 and the branch notes |
| 2026-12-20 | Home revised to **v2**: Up next backdrop full screen, small still removed, Recently played (last 4) added between Tonight and Apps (F7) |
| 2026-12-20 | First version, from the chosen Circular boards (Home, Apps, Information, Library ×2, Browse all, Movie, Show, Collections, Collection page, Scoreboard, Competitions, Settings, Startup) and the Pie ring reference |
| 2026-12-20 | Updated base to `bbae37e` (v1.20.0 with Cinematic), filled §1.1 F2–F6 findings, and recorded Jason's decisions (all episodes as wedges, fallback font if Sora unavailable, Mint default, skip custom Search in v1) |
