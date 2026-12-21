# tvdash — Googlebook dashboard UI: build spec for a coding agent (2026-12-20)

**What it is:** a new dashboard UI in the style of **Googlebook OS / Material 3 Expressive**: a **navigation rail** on the left, dark **tonal surfaces** with big rounded corners, **expressive shapes** (cookie, clover, squircle, flower, sunny) for icons and logos, **wavy progress lines**, and large, heavy type for the thing in focus. It reads like an Android desktop app on the TV. No blur anywhere.

Googlebook is a **new UI** next to Metro, PS5, Orbit, Float, GNOME, River, Cinematic and Circular. It replaces nothing, and Metro stays the default. "Googlebook" is the working name; renaming it later only touches §2 and §9.

- **Concepts:** design canvas https://claude.ai/artifact/HDa1q7Nz2wDREHNDQt4b3x (top row, **Googlebook OS · every section**). Every chosen board is in [`concepts/`](concepts/) as a `.png` picture plus its `.dc.html` markup; [`concepts/README.md`](concepts/README.md) maps each file to its screen. Titles, times, scores, weather and counts are **sample data**. Backdrops and posters are **placeholder gradients**, and app logos are coloured initials; the real ones come from Plex and the existing app logos.
- **Base:** `development` at `599bb67` (v1.21.0, River, Cinematic, and Circular merged). Branch: **`feature/googlebook-ui`**.
- **Already in this branch:** River (`ui-river`), Cinematic (`ui-cinematic`), and Circular (`ui-circular`). Append Googlebook **after** Circular in every enum/feature/stub/mount/picker list (§2, §3, §9).
- Sizes are px at **1920×1080**. Scale with `TvUi.u`. For any size this spec doesn't give, **read the board's markup**: every element is inline-styled in px at 1920×1080.

---

## 0. Decisions (all made by Jason unless marked *default*)

| Topic | Decision |
|---|---|
| Role | **New UI** (`dashboard_ui = "googlebook"`). Metro stays the default |
| Idea | Googlebook OS / Material 3 Expressive: navigation rail, tonal surfaces, expressive shapes, wavy progress |
| Home | **C · Rail & hero**: big **Up next** hero over the backdrop (heavy 136 px title, wavy progress, Resume · Episodes · Trailer); three cards below: **Recent apps** (4, in shapes), **Tonight** temperature line, **Leaf** wavy ring. No sports on Home |
| Apps | **2 · List & detail**: A–Z list with each app's last-used time; the focused app's detail card on the right (logo in a cookie shape, "Last opened …", how it opens, **Open**) |
| Information | **Info 2's weather + Info 1's Leaf**: scalloped current-temperature shape, **Tonight** hourly bars with rain %, **Next 5 days** list + advisory; on the right a **tall Leaf battery pill**, 75/85/100 % alert chips, last checked, **Check now** |
| Library | **3 · Shelf list + arched posters**: left panel with Movies / TV Series toggle and the shelves as a list (Movies: Continue watching · Recently added · Recently released · Browse all; TV: Continue watching · Start watching · Recently released · Browse all); 5 × 2 grid of **arch-topped posters**; details bar along the bottom. Movies is the default |
| Browse all | **2 · Shape keypad + list**: All, #, A–Z as keys in Material shapes (4 columns), results list with a small poster and year, details card with backdrop + Play. ‹ Library and Movies | TV Series in the header. "All" = 10 random titles in A–Z order |
| Movie page | **1 · Hero + tabs**: title block over the backdrop, Resume · From start · Trailer, then tabs **Cast & crew · Trailer & extras · Collection**; cast as shaped avatars with initials |
| Show page | **2 · Hero + bottom sheet**: hero over the backdrop; a bottom sheet with **seasons** as compact poster pills (2 across), the **episode list** (scrolls), and the current episode's still + Resume. Must handle **Grimm: 6 seasons × 22 episodes** |
| Collections | **1 · Stacked grid + details**: 5 × 2 grid of Plex collection posters with a stacked-card edge, details pane (poster, count, years, first titles, **Open collection**). Default sort **A–Z** |
| Collection page | **3 · Year timeline**: arched collection poster on the left, a **vertical timeline** of release years with a movie card at each stop, details on the right. **Decade jump** buttons with counts across the top for 200+ title collections. Every movie shows its year |
| Sports | **Scoreboard 2 · Big live game**: Scoreboard · Competitions switch, league chips; the focused live game as a big card, other live games stacked beside it, **Upcoming** and **Final** lists |
| Competitions | Same layout: event-type chips (All · Golf · Tennis · Motorsport · Combat · Darts), featured live event big, other live events beside it, **Upcoming** and **Results** sorted by event type |
| Settings | **3 · Section cards**: one card per section with an expressive-shape icon, **Quit tvdash** as a red card (asks first, Cancel focused). OK opens the section full width. Same options as the other UIs |
| Dashboard UI row | Opens the **shared `TvDashboardPicker`** (`Page::DashboardPicker`) |
| Startup | **C · Shapes bloom to the rail**: the seven section icons pop up in a row as coloured shapes, then fly to their rail spots as Home rises (§8) |
| Accent | Settings › Display › Accent: **Teal** (default) · Coral · Lavender · Sand (*default*: Googlebook-only setting) |
| Hover | Anything an air mouse can hover gets the same highlight as remote focus |
| Scrolling | Vertical only, never sideways |
| Time zone | **Central Time** everywhere |

---

## 1. What was checked while writing this

Checked against `development` at `a5d7f18` (v1.19.0); re-checked at `599bb67` (v1.21.0) on 2026-12-21, where C1–C3 also list Cinematic and Circular.

| # | Fact | Where |
|---|---|---|
| C1 | `DashboardUi { #[default] Metro (aliases "classic", "paper", "blades"), Ps5, Orbit, Float, Gnome, River, Cinematic, Circular }` with `ALL`, `as_str`, `name`, `sub`, `description`, `parse`, `next`, `label` | `crates/core/src/config.rs:161` |
| C2 | Features `ui-metro, ui-ps5, ui-orbit, ui-float, ui-gnome, ui-river`, all in `default`. `build.rs` maps `("UI_RIVER", "shell-river", "river/shell.slint", "stubs/river.slint")` and lists every feature in the "needs at least one" message | `crates/app/Cargo.toml`, `crates/app/build.rs:14,26` |
| C3 | `ui/laptop.slint`: `import { RiverShell } from "@shell-river"`, bg/font per UI (`RiverTheme.bg`, `RiverTheme.font`), Metro's mount excludes every other UI, `if !FirstRun.active && Display.dashboard-ui == "river": RiverShell { … }` | `ui/laptop.slint:26–65` |
| C4 | `enum Skin { …, River }`, `From<DashboardUi>`, `logo_len` / `reveal_len` per skin (River 1500 / 1400) | `crates/app/src/intro.rs:19,36,75,88` |
| C5 | **River's pattern** (use it): its own Rust module `src/river/` (`mod.rs` with `wire`, `sync`, `step_focus`, `focus_index`; `layout.rs`; `pages.rs`), wired from `callbacks.rs:57`, synced from `tv_nav.rs:825`, keys at `tv_nav.rs:5751`, rects at `tv_nav.rs:3725` (`river_tile_rects`). GNOME instead put ~80 functions into `tv_nav.rs`; **don't repeat that** | `src/river/`, `src/tv_nav.rs` |
| C6 | Slint side of River: `ui/river/{shell,river,focus,theme}.slint`, globals exported from `ui/app.slint:8–9` | `crates/app/ui/river/`, `ui/app.slint` |
| C7 | `Page { Home, Apps, Information, Library, Show(String), Movie, Collection(String), Collections, Sports, Search, Settings, DashboardPicker, QuickSwitchPicker, ClockFacePicker }` | `crates/app/src/shell_tv.rs:68` |
| C8 | Shared picker `TvDashboardPicker`: rows of 4, preview drawn per `choice.id`, Back button after the last tile | `ui/shared/dashboard_picker.slint` |
| C9 | Fonts bundled today: Archivo, Fraunces, Inter (static weights 300–800), JetBrains Mono, Manrope, Open Sans, Oswald, Rubik, Space Grotesk, Tilt Neon. **Roboto Flex is not bundled**; Googlebook uses Inter (§10 Q6) | `assets/fonts/` |
| C10 | Weather (current, hourly, daily, advisory) via `bridge/info.rs` and `bridge::river_weather()`; Leaf state and milestones via the Info bridge | `crates/app/src/bridge/info.rs`, `bridge/mod.rs:239` |
| C11 | App last-opened data exists | `recent.rs`, `bridge/accounts.rs` |
| C12 | Sports and competitions come from the events schedule (MyNewsFeed DB). No sports follows | sports models, `bridge/accounts.rs` |

### 1.1 Find these first

Answer each row, write the answer into this table, and commit it with the first change. If an answer breaks an assumption here, **stop and report**.

| # | Question | Answer |
|---|---|---|
| F1 | Can a Slint `Path` take its `commands` from a Rust string property (River's `curve-commands` does this)? Expressive shapes and wavy lines are built that way (§4.3) | **Yes** — proven in both River (`curve-commands`) and Circular (`dial.rs` / `rings.slint`) |
| F2 | Does the Plex client fetch `art` (16:9 background) for movies and shows? Home's hero, the Movie page and the Show page use it as the backdrop | **Yes** — exposed via `MoviePageState.backdrop`, `ShowPageState.backdrop`, and `HomeState.up_next` thumb |
| F3 | Does an episode in the season list carry `duration`, `viewOffset` and watched state, so the bottom sheet can show progress without a second request? | **Yes** — `EpisodeRowData` carries `progress`, `watched`, `can_resume`, `left`, `summary`, and `thumb` |
| F4 | Is there a per-period score and game clock for live games, or only the score? The big live card shows clock + a wavy progress line only | **Yes** — `ScoreCard` has `status` + `ScoreSide` (`total`, `periods`, `initials`, `short`); raw `period`/`display_clock` exist in `crates/events/src/scoreboard.rs` |
| F5 | How is an event's type stored (golf / tennis / motorsport / combat / darts)? Competitions filter and colour by it | **`g.Sport` / `g.League`** in `crates/events/src/scoreboard.rs`. **Decision:** use real `Scoreboard.get_choices()` wrapped pills (like Circular) instead of hardcoded sample categories |
| F6 | Is there a "last opened" time for every app, including ones never opened ("Not opened yet")? | **Yes** — `crates/app/src/recent.rs` tracks `Recent` entries with `ago(at, now)` (`"5 min ago"`, `"3 h ago"`, `"Yesterday"`, `"Earlier"`); apps absent from `recent` show `"Not opened yet"` |

---

## Ground rules

- **Data comes from what the other UIs already use.** Googlebook is a new way of drawing the same models. Nothing here needs a new data source.
- **Follow River's module pattern** (C5): `src/googlebook/` owns layout, focus and syncing; `tv_nav.rs` only gets the three small hooks River has (sync, keys, rects).
- **No blur, no 3D.** Tonal colours stand in for frosted surfaces.
- **One focus per screen**: a 4 px `#E9FBFF` outline with a 5–8 px offset (buttons, cards, posters) or the tonal fill + outline on list rows. Hover = focus.
- Tests per crate, lightest first, `-j 2` (as `GEMINI.md`). Dev loop: `--no-default-features --features ui-googlebook`.
- Do not bump the version; Jason runs the release build and RPM.

---

# Part A — Plumbing

## 2. `DashboardUi::Googlebook`

- Add `Googlebook` to the enum, `ALL`, `as_str` (`"googlebook"`), `parse`, and:
  - `name`: **Googlebook**
  - `sub`: **Rail · Expressive shapes**
  - `description`: **A Material-style rail with rounded tonal cards, expressive shapes and wavy progress lines.**
- Config: `[display] googlebook_accent = "teal" | "coral" | "lavender" | "sand"` (default teal).

## 3. Features, build, wiring

| File | Change |
|---|---|
| `crates/app/Cargo.toml` | `ui-googlebook = []`; add to `default` |
| `crates/app/build.rs` | `("UI_GOOGLEBOOK", "shell-googlebook", "googlebook/shell.slint", "stubs/googlebook.slint")`; add `ui-googlebook` to the "needs at least one" message |
| `ui/stubs/googlebook.slint` | `export component GooglebookShell inherits Rectangle { }` |
| `ui/laptop.slint` | Import `GooglebookShell` from `@shell-googlebook`; bg `GbTheme.bg`, font `GbTheme.font`; add `"googlebook"` to Metro's exclusion list; mount like River (C3) |
| `ui/app.slint` | Export the Googlebook globals (like River, C6) |
| `src/main.rs` | `mod googlebook;` |
| `src/callbacks.rs` | `crate::googlebook::wire(laptop);` |
| `src/tv_nav.rs` | The three River-style hooks: sync, keys, `googlebook_tile_rects` (C5) |
| `src/intro.rs` | `Skin::Googlebook` + timings (§8) |
| `assets/fonts/` | Nothing new: `ui/googlebook/theme.slint` imports the bundled Inter weights (§10 Q6). Inter tops out at 800, so the 850 hero weight renders as 800 |

---

# Part B — Googlebook UI

## 4. Foundation

### 4.1 Tokens (`ui/googlebook/theme.slint`, `export global GbTheme`)

| Token | Value | Use |
|---|---|---|
| `bg` | `#0F1617` | Page background |
| `rail` | `#141D1F` | Navigation rail |
| `surface` | `#172427` | Cards, panels, lists |
| `surface-hi` | `#1D3034` | Focused card fill |
| `tonal` | `#22383C` | Chips, unfocused segments, tracks |
| `tonal-sel` | `#2F4A4F` | Active rail item, selected list row |
| `ink` | `#EAF6F8` | Titles, primary text |
| `ink-2` | `#CFE6EA` | Secondary text |
| `muted` | `#B9D3D8` | Meta lines |
| `dim` | `#9FB7BC` | Labels, last-used times |
| `focus` | `#E9FBFF` | Focus outline (4 px) |
| `accent` | Teal `#8FD3DD` · Coral `#F0B9A6` · Lavender `#C7B8F5` · Sand `#F3D28A` | Primary buttons, wavy progress, selected chips |
| `on-accent` | `#00363D` | Text on accent |
| `leaf` | `#9BE7A8` | Leaf fill, ✓ watched |
| `rain` | `#9FC8F4` | Temperature line, hourly bars |
| `advisory-bg` / `advisory` | `#3B3220` / `#FFD98A` | Weather advisory pill |
| `live` | `#FF8A80` | Live dot / text |
| `danger-bg` / `danger` | `#3A2424` / `#FFB4AB` | Quit card |
| Shape colours | `#8FD3DD #F0B9A6 #C7B8F5 #A9D8B0 #F3D28A #9FC8F4 #D3C7BF` | Settings icons, avatars, startup shapes (in this order) |
| `font` | `"Inter"` (stand-in for Roboto Flex, §10 Q6) | Everything |

### 4.2 Type scale

| Role | Size / weight |
|---|---|
| Page title (header) | 52 / 600 (Home: "Good evening" 52 / 500) |
| Hero title (Home, Movie, Show) | 104–136 / 850, −2 % tracking, 0.95 line height |
| Card / detail title | 46–72 / 800 |
| Eyebrow | 18–20 / 400, 0.16 em tracking, uppercase, accent |
| Body / summary | 19–21 / 400, 1.45 line height, `ink-2` |
| List row | 22–24 / 500 (focused 700) |
| Labels, times | 15–18 / 400, `dim` |
| Clock (header) | 44 / 500 |
| Buttons | 22–28 / 750 (primary), 22 / 400–600 (tonal) |

### 4.3 Shapes and lines (`ui/googlebook/shapes.slint` + `src/googlebook/shapes.rs`)

Every expressive shape is a `Path` whose `commands` string is built in Rust (F1) and cached per (kind, size):

| Kind | How it's built (from the boards' generator) |
|---|---|
| `circle` | plain circle |
| `cookie` | scallop, 9 lobes, depth 5 % of size |
| `clover` | scallop, 4 lobes, depth 12 % |
| `flower` | scallop, 6 lobes, depth 9 % |
| `sunny` | scallop, 12 lobes, depth 2.5 % |
| `squircle` | rounded square, corner control at 30 % |
| `arch` | poster with fully round top: radius = half the width on the top corners, 24–26 px at the bottom |

Scallop = polar curve `r(θ) = R − depth + depth·cos(lobes·θ)` sampled at 360 points. Shape order for lists (apps, avatars, letter keys): `squircle, cookie, circle, clover, flower, sunny`, repeating.

**Wavy progress** (`GbWave { fraction, width, amplitude: 4–7, wavelength: 26–40 }`): a sine `Path` from 0 to `fraction × width`, 5–7 px round stroke in accent, then a straight `tonal` track to the end. **Wavy ring** (Leaf on Home): radius + amplitude · sin(14θ), drawn to the charge fraction over a `tonal` circle.

### 4.4 Shared pieces (`ui/googlebook/components.slint`)

- `GbButton { kind: primary | tonal | outline, text, icon }`: height 64–88, radius 28 (primary) or fully round (tonal), focus outline.
- `GbChip { selected }`: 52 high, radius 16, ✓ prefix when selected (filter chips); `GbSegment { options, selected }` connected buttons with 32 px outer radius and 10 px inner.
- `GbListRow { leading, title, trailing, selected }`: 70–74 high, fully round, `tonal-sel` fill when selected.
- `GbCard`: `surface`, radius 40–52.
- `GbPoster { arch: bool, progress, title }`: title at the top for square posters and at the **bottom** for arched ones (so the arch doesn't clip it).
- `GbShape { kind, color, size }` + an icon or initials in the middle.

### 4.5 Focus regions and `googlebook_tile_rects`

Regions, left to right then top to bottom: **rail** (7 sections) → **page header controls** (back button, segments, chips) → **page body** (list, grid, cards) → **detail/action** (detail card buttons, bottom bar). ◀ from the leftmost body item goes to the rail. Rects are returned only for visible targets.

## 5. Shell (`ui/googlebook/shell.slint`)

- **Rail** (0, 0, 168 × full height, `rail`): **no search button** (removed, §7); 7 items from top 56, 80 high on a 110 px pitch: **Home · Apps · Information · Library · Collections · Sports · Settings** (Sports only when `SportsSettings.tab-visible`). Each item: 96 × 52 pill (tonal-sel when current) + label 17 px.
- **Header** at (232, 56) to the right edge 96: page title on the left; on the right, chips `41° cloudy` and `Leaf 82%` (60 high, radius 30, `tonal`) and the clock (44 / 500, Central Time). Detail pages show a **‹ Library** / **‹ Collections** outline button instead of the title.
- Detail pages (Movie, Show) put the item's **backdrop** behind everything right of the rail, with a left-to-right scrim (`bg` 95 % → 15 %).
- Shared overlays mount as in every shell: ticker, screensaver, player HUD, Up Next, sleep warning, toasts, Quit dialog, Quick switch, weather card.

## 6. Pages

### 6.1 Home (`GbookRail.png`)

- Header title **Good evening** (Good morning / afternoon by time).
- **Hero** (232, 160, 1592 × 520, radius 52): the Up next item's backdrop with the left scrim; eyebrow `UP NEXT · S2 E5`; title 136 / 850; episode line; wavy progress 860 wide; **Resume** (88 high, radius 28, focus) · Episodes · Trailer.
- **Cards** at y 720, height 300: **Recent apps** (600 wide, last 4 apps, each logo in a different shape, name below), **Tonight** (560 wide, temperature line for the next 8 hours with values and hours), **Leaf** (352 wide, wavy ring 220, `82%` + `full by 6:10 AM`). OK on Tonight → Information; on Leaf → Information.
- Nothing up next → the hero shows the newest addition (eyebrow `JUST ADDED`, **Play**), like the other UIs.

### 6.2 Apps (`GbookApps2.png`)

- **List** (232, 150, 700 × 874): `A–Z · 10 APPS` label; rows 70 high with the logo in its shape (54), name, last-used time right (`20 min ago`, `Yesterday`, `Not opened yet`).
- **Detail** (972, 150, 852 × 874, radial tint of the app's brand colour): logo in a **cookie** 300; name 72 / 800; `Last opened …`; how it opens (`Live TV · opens full screen in Brave · F12 or the pill comes back`, Edge on Windows); **Open**.
- ▲ ▼ list, the detail follows focus; ▶ / OK → Open.

### 6.3 Information (`GbookInfo.png`)

- **Current** (232, 170): a 340 px **sunny** shape with the temperature 120 / 300 and `Cloudy · feels 36°`.
- **Tonight** card (612, 170, 720 × 340): 8 hourly columns: hour, a vertical bar (height from temperature), temperature, rain % (blue when ≥ 50 %).
- **Next 5 days** card (232, 550, 1100 × 474): day · condition · high · low rows, then the advisory pill when there is one.
- **Leaf** card (1372, 170, 452 × 854): **tall battery pill** 200 × 360 filled to the charge in `leaf` with the % inside; `Charging · full by 6:10 AM · ~190 mi`; alert chips **75 % · 85 % · 100 %** (passed ones filled with ✓); `Last checked 8:31 PM`; **Check now** (respects the existing 10-minute gap).
- No Leaf account → the Leaf card shows the hourly forecast as a list instead (same rule as the other UIs).

### 6.4 Library (`GbookLib3.png` Movies, `GbookLibTV.png` TV Series)

- **Shelf panel** (232, 150, 380 × 874): Movies | TV Series toggle at the top; shelves as rows with counts; **Browse all ›** last.
- **Grid** (652, 150, 1172 wide): 5 × 2 **arched posters** 200 × 300; progress bar along the bottom of each poster for in-progress items; TV **Start watching** shows the numbers 1–6 on the posters.
- **Details bar** (652, 836, 1172 × 188): title 38 / 800, meta + time left, summary (2 lines), **Resume** / **Play**.
- ▲ ▼ in the panel switches shelf; ▶ into the grid; ▼ from the last grid row goes to the details bar.

### 6.5 Browse all (`GbookBrowse2.png`)

- Header: **‹ Library** · Movies | TV Series · `All · 10 random picks, A–Z`.
- **Keypad** (232, 250, 470 × 774): All, #, A–Z as 84 px keys in shapes (order of §4.3), 4 columns; the current key in accent.
- **Results** (742, 250, 620 × 774): rows 72 high: small poster, title, year. Scrolls vertically for long letters.
- **Details** (1402, 250, 422 × 774): backdrop 260 high, title, meta, summary, **Play**.

### 6.6 Movie page (`GbookMovie1.png`)

- Backdrop behind the page; ‹ Library.
- Eyebrow `CONTINUE WATCHING · 1H 12M LEFT`; title 112 / 850; meta with director; summary (860 wide); **Resume** · From start · Trailer.
- **Tabs** at y 680: **Cast & crew** (default) · Trailer & extras · Collection, 4 px accent underline.
- Cast & crew: up to 7 people as 120 px shaped avatars with initials (or the person's Plex photo cropped into the shape when there is one), name and role. Trailer & extras: thumbnails 16:9 with titles and lengths. Collection: one card that opens the collection page.

### 6.7 Show page (`GbookShow2.png`, Grimm)

- Backdrop behind the page; ‹ Library; eyebrow `UP NEXT · S3 E10 · 26 MIN LEFT`; title 92 / 850; meta; summary; **Resume S3 E10** · Trailer.
- **Bottom sheet** (from the rail's edge to the right edge, 470 high, radius 48 top, `#121C1E`):
  - **Seasons** (340 wide): 2-across pills 96 high: mini arched poster, `S3`, year · episode count, ✓ when watched. Six seasons fit in three rows; more scroll down.
  - **Episodes** (flex): rows 62 high: number, 16:9 thumbnail with progress or watched bar, title, `✓ Watched` / time left / runtime. **22 episodes scroll vertically**; on entry the list scrolls so the up-next episode is visible.
  - **Episode** (380 wide): still 200 high, title, `S3 · 43 min · 26 min left`, **Resume**.
- Cast & crew and Trailer & extras open from the hero (▲) as on the Movie page.

### 6.8 Collections (`GbookColl1.png`)

- `10 of 24 collections · A–Z` (sort A–Z default).
- **Grid** (232, 210, 1080 wide): 5 × 2 posters 180 × 270 with a **stacked-card edge** (two lighter strips behind the top); `n movies` below.
- **Details pane** (1352, 150, 472 × 874): poster 220 × 330, name, `25 movies · 1962–2021 · 3 watched`, the first 4 titles with years, `+ n more`, **Open collection**.

### 6.9 Collection page (`GbookColPage3.png`)

- ‹ Collections. **Left**: arched collection poster 400 × 600, name, count · years · watched.
- **Decade buttons** across the top of the timeline (700, 150): one per decade with movies, showing the count (`1960s · 6`). OK jumps the timeline to that decade.
- **Timeline** (line at x 760): a year pill at each stop and a movie card (640 × 88: poster, title, ✓). Vertical scroll; focus starts on the **first unwatched movie in release order**.
- **Details** (1540, 150, 284 wide): poster, title, meta, summary, **Play**.
- Collections with 200+ titles: decade jump + scroll; a decade with more than ~40 titles shows year buttons instead (*default*).

### 6.10 Sports — Scoreboard (`GbookSports2.png`) and Competitions (`GbookComp.png`)

- Header row (232, 150): **Scoreboard | Competitions** segments, then wrapped filter chips pulled directly from **`Scoreboard.get_choices()`** (same pattern as Circular — no hardcoded sample categories).
- **Big card** (232, 250, 1010 wide): league / event type, `● LIVE · Q2 3:05`, team logos 76 and scores 72 / 750 (Competitions: type badge, event name 44, stage), wavy progress = share of the game or event played.
- **Other live** (1304, 250, 520 wide): smaller cards of the same kind, stacked.
- **Upcoming** (232, 560, 1010 wide) and **Final / Results** (1304, 640, 520 wide): pill rows 74 high; the winning score bold; Competitions lists sorted by event type.
- No live games → the next game takes the big card (`NEXT · 9:00 PM`, no score). Nothing today → `No games today` + this weekend's games.

### 6.11 Settings (`GbookSet3.png`)

- **Cards** (232, 160, 4 columns, 300 high, gap 36): **Display · Accounts · Streaming sites · Sports & Ticker · Server · Diagnostics · What's new · Quit tvdash**. Each: 120 px shape in its shape colour with the section icon, name 25 / 750, one-line summary (`Dashboard, theme, screensaver`, `10 apps · Brave` …). Quit is `danger-bg` with a power icon and `Asks first`.
- OK opens the section **full width** in the same shell: rows 88 high with switches / connected segments / `value ›` like the other UIs' Settings. Display: Dashboard UI (`Googlebook ›` → shared picker), Accent, Screensaver, Startup animation, Time format, Sleep warning, Clear recent apps. Accounts, Streaming sites, Sports & Ticker, Server, Diagnostics, What's new: the same rows as the other UIs.
- Quit → the shared Quit dialog, **Cancel** focused first.

## 7. Search

No search in Googlebook v1 (Jason, 2026-12-21): the rail has **no search button**. There is no shared search page to open (only Metro, PS5, Orbit and Float draw `Page::Search` in their own shells).

## 8. Startup animation (*Jason's pick: **C · Shapes bloom to the rail***, `Skin::Googlebook`)

**See it move:** the canvas board *Googlebook · Startup · CHOSEN* loops it every 5 s; `concepts/GbookStartC.dc.html` holds the exact keyframes (CSS) and `concepts/GbookStartC-frames.png` shows five key frames.

| Stage | Time | What moves |
|---|---|---|
| Bloom | 0.2 → 2.1 s | Seven 120 px shapes (circle, cookie, clover, squircle, flower, sunny, cookie) in the seven shape colours, each with its section icon, pop up one after another in a row across the centre (scale 0 → 1, 0.3 s each, 0.2 s apart) |
| Fly | 2.0 → 2.9 s | Each shape shrinks to 45 % and flies to its rail position (Home first, Settings last, 0.1 s apart), fading as it lands |
| Rail | 2.6 → 3.2 s | The rail slides in from the left |
| Home | 2.8 → 4.0 s | Header and hero rise 60 px into place, then the three cards; the hero's wavy progress draws in last |

Hold on the bloomed row while Home data isn't ready (max `startup.max_hold_secs`). Reduce motion: no movement, cut straight to Home. Settings › Startup animation **Off** skips it; **Preview** replays it.

```rust
// src/intro.rs
Skin::Googlebook => (Duration::from_millis(2100), Duration::from_millis(1900)), // logo_len, reveal_len
```

---

# Part C — Shared change

## 9. Picker: Googlebook tile

In `ui/shared/dashboard_picker.slint` add the `"googlebook"` preview: background `#0F1617`, a 20 % wide rail strip in `#141D1F` with a teal rounded square at the top, a teal-grey rounded hero block, three small rounded cards below, and a short wavy line in teal on the hero. Name / sub / description from §2.

---

## 10. Open questions

| # | Question | Default |
|---|---|---|
| 1 | Accent options | Teal (default), Coral, Lavender, Sand (confirmed) |
| 2 | Cast photos in shapes | Use the Plex photo when present, else initials (confirmed) |
| 3 | Big decades on the collection page | Year buttons when a decade has more than ~40 titles (confirmed) |
| 4 | Search page | Skip custom Search page in v1 (confirmed) |
| 5 | Name | "Googlebook" (confirmed) |
| 6 | Font | Bundled **`Inter`** fallback for `Roboto Flex` (confirmed) |
| 7 | Sports pills | Real `Scoreboard.get_choices()` wrapped pills, like Circular (confirmed) |
| 8 | Show page | Bottom sheet with 2-across season pills + scrolling episodes + episode detail pane, synced to `selected_season`, `Sp` for Specials, and episode summary (confirmed) |
| 9 | Search, given no shared page exists (§7) | **Removed** in v1: no rail search button (confirmed) |

## 11. Task list

1. **Find-first table** (§1.1), committed.
2. **Plumbing** (§2–3): enum, feature, stub, laptop mount, font, `Skin::Googlebook`, `src/googlebook/` skeleton with the three `tv_nav.rs` hooks.
3. **Shapes and waves** (§4.3) and **components** (§4.4).
4. **Shell** (§5): rail, header, backdrop for detail pages, overlays, `googlebook_tile_rects`.
5. **Home** (§6.1) · **Apps** (§6.2) · **Information** (§6.3).
6. **Library** Movies + TV (§6.4) · **Browse all** (§6.5).
7. **Movie** (§6.6) · **Show** with Grimm-sized data (§6.7).
8. **Collections** (§6.8) · **Collection page** with decade jump (§6.9).
9. **Sports** Scoreboard + Competitions (§6.10).
10. **Settings** (§6.11) · **picker tile** (§9) · **startup** (§8).
11. **Polish**: 1080p / 1440p / 4K, hover = focus everywhere, Reduce motion, long titles (ellipsis), tests per crate.

## 12. Done when

- [ ] Settings › Display › Dashboard UI offers **Googlebook** in every UI (shared picker with its preview); the choice survives a restart.
- [ ] Every page in §6 matches its board at 1080p; no text runs into another element or off screen.
- [ ] Expressive shapes and wavy lines render from Rust-built paths at every size used.
- [ ] Show page handles **Grimm (6 seasons × 22 episodes)**: seasons and episodes scroll vertically, the up-next episode is visible on entry.
- [ ] Collection page jumps by decade and starts on the first unwatched movie.
- [ ] Sports has **Scoreboard · Competitions** with league / event-type filters.
- [ ] Settings has the same options as the other UIs; Quit asks first with Cancel focused.
- [ ] Hover gives the same highlight as focus; nothing scrolls sideways.
- [ ] Reduce motion: no startup movement, instant focus moves.
- [ ] Builds with `--no-default-features --features ui-googlebook` and with default features.

## Change log

| Date | Change |
|---|---|
| 2026-12-20 | First version, from the chosen Googlebook boards (Home, Apps, Information, Library ×2, Browse all, Movie, Show, Collections, Collection page, Scoreboard, Competitions, Settings, Startup) |
| 2026-12-21 | Re-checked C1–C9 at `599bb67`; font row now Inter; noted that no shared Search page exists (§7, Q9). Focus model: per-page targets (id + rect) in `src/googlebook/`, fed to `focus::next` and `tile_rects` |
| 2026-12-21 | Updated base to `599bb67` (v1.21.0 with River, Cinematic, and Circular), filled §1.1 F1–F6 findings, and recorded Jason's confirmed decisions (Inter fallback font, real `Scoreboard.choices` pills like Circular, skip Search in v1, Show bottom sheet synced to `selected_season`) |
