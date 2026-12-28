# tvdash — Cinematic dashboard UI: build spec for a coding agent (2026-12-18)

> Pictures, mockups and sample code named here were removed from the repo on 2026-12-27. To get them back: `git restore --source=22fe4c0 -- docs/cinematic`. This also restores the old text of this spec.

**What it is:** a new dashboard UI where every page looks like a film's **title card**. The focused item's artwork fills the whole screen as a **backdrop**, dark gradients hold the left and bottom, and the page is set in **big serif type** laid straight over the picture. There are no tiles, cards or panels; lists are **rows of words** (titles with italic years, like a credits roll), and posters appear only where the poster *is* the content (library shelves, collections). Moving changes the backdrop: **the backdrop always follows focus**.

Cinematic is a **new UI** beside Metro, PS5, Orbit, Float, Paper, GNOME and (on its own branch) River. It replaces nothing. Metro stays the default.

- **Concepts:** design canvas https://claude.ai/artifact/JucEsy6MpQLxabVKYSo2Uc (the rows **Cinematic · every section**). Every Cinematic board is copied into `concepts/` as `.dc.html` markup plus a `.png` picture; `concepts/README.md` maps each file to its screen and section. Titles, times, scores, weather, counts and versions in the concepts are **sample data**. Backdrops in the boards are **placeholder gradients** marked "Backdrop · …"; the real thing is the item's artwork (§4.3).
- **Base:** `development` at `66cde59` (v1.18.0). Branch: **`feature/cinematic-ui`**.
- **Not in this branch:** River (`feature/river-ui`, its own spec), and removing Paper, Blades and Control Deck. If River lands first, merge its picker tile and enum variant alongside this one; the two touch the same lists (§2, §3, §10) but no shared code.
- Sizes are px at **1920×1080**. Scale with `TvUi.u`. For any size this spec doesn't give, **read the board's markup**: every element is inline-styled in px at 1920×1080.

---

## 0. Decisions (all made by Jason unless marked *default*)

| Topic | Decision |
|---|---|
| Role | **New UI** (`dashboard_ui = "cinematic"`). Metro stays the default |
| Idea | Full-bleed backdrop of the focused thing + big serif title over it, like an opening title card. Lists are words, not tiles |
| Look | Near-black base `#05080A`, warm off-white ink, one **accent** (amber) for eyebrows, progress and the current nav item. **Fraunces** (serif) for titles, the clock, list items and numerals; **Inter** for everything else |
| Backdrop | The focused item's artwork, full screen, under three gradients (left, bottom, top). Crossfades when focus moves. **Backdrop motion** setting: Off / **Gentle** / Lively (*default*: new Cinematic-only setting) |
| Home | **Up next** as the title card; footer line = weather · Leaf · New tonight. **No sports on Home** — sports live only in the Sports section |
| Apps | Last opened app as the title card on a **brand-colour backdrop** with its name huge and faint; the rest as a row of serif names **in order of last use**; "Not opened yet" + **+ Add site** below |
| Information | Huge temperature on the left; **the Leaf on the right** (car drawing, %, range, "full by", charge bar) with an **animated, on-theme charging effect**; days ahead as a row of big serif temperatures |
| Sports | Two views under the nav: **Scoreboard · Competitions**. Scoreboard: one game as the title card (★ followed teams), **The game so far** (by quarter) on the right; **busy rule** in §6.4: 0 live → next game, 1 live → that game, 2+ live → **Live now** list |
| Competitions | Golf, Tennis, Motorsport, MMA and Boxing events from the schedule: the next/current event as the title card, **Coming up** on the right, a type filter with one colour per type (§6.4.1). No leaderboards |
| Empty states | Every page has a designed empty state: nothing up next → **Just added** takes the card; no games today → the next game + **This weekend**; no Leaf → **Tonight, hour by hour** fills the right side (§6.11) |
| Library landings | Focused title's backdrop + title card; **poster shelves** (Continue watching / Recently added / Unwatched for Movies; Up next / New episodes / Recently added for TV) |
| Browse all | **A credits roll**: A–Z list of titles with italic years, the focused one centred and larger; a giant faint letter behind it; A–Z strip along the bottom |
| Movie page | Title card + tagline + **credits block** (Directed by / Starring / Screenplay / Music) set like a poster's billing block; **More like this** as a row of serif titles |
| Show page | Title card; **season names** as a serif row (Season 2 underlined, "3 of 10 watched"); **episodes as a row of big italic numerals** with titles; the focused episode opens into a card with its summary and progress |
| Collections | **Default sort A–Z**. Collection covers are the **single Plex collection poster** in a shelf; the focused one is larger with a white ring. Sort: **A–Z · Recently added · Most films** |
| Collection page | All films in **release order** with **Roman numerals** and years; watched films dimmed with ✓; focus starts on the **first unwatched in release order**. Order: **Release · A–Z** |
| Settings | Serif category list on the left, the open category's rows on the right. **Same options as the other UIs**, plus Accent and Backdrop motion |
| Dashboard UI row | Opens the **shared `TvDashboardPicker`** (`Page::DashboardPicker`), full screen — no Cinematic-styled picker |
| Focus | Exactly **one** focused thing per screen: white fill + 4 px ring for buttons, white 4 px ring for posters/cards, accent bar + ink for list rows. Nothing else glows |
| Accent | Settings › Display › Accent: **Amber** (default), Teal, Red, Violet (*default*: Cinematic-only setting) |
| Startup | **Leader + Letterbox** (Jason's pick): a widescreen letterbox opens on a 3 · 2 · 1 film countdown, a flash cuts to the **tvdash** title card, then the bars open onto Home (§9, `CinemaOpenLeaderLetterbox`) |
| Time zone | **Central Time** everywhere |

---

## 1. What was checked while writing this

Checked against `development` at `66cde59` (v1.18.0). Same facts the River spec relies on.

| # | Fact | Where |
|---|---|---|
| C1 | `DashboardUi { #[default] Metro (alias "classic"), Blades, Ps5, Orbit, Float, Paper, Gnome }` with `ALL`, `as_str`, `name`, `sub`, `description`, `parse` | `crates/core/src/config.rs` |
| C2 | Features `ui-metro … ui-gnome, ui-deck`; `default` lists all but Blades. `build.rs` maps `("UI_GNOME", "shell-gnome", "gnome/shell.slint", "stubs/gnome.slint")`; stubs are one-line components | `crates/app/Cargo.toml`, `crates/app/build.rs`, `ui/stubs/` |
| C3 | `ui/laptop.slint`: `import { GnomeShell } from "@shell-gnome";`, bg/font chosen per UI, mount `if !FirstRun.active && !DeckUi.active && Display.dashboard-ui == "gnome": GnomeShell { … }` | `ui/laptop.slint` |
| C4 | `enum Skin { Metro, Blades, Ps5, Orbit, Float, Paper, Gnome }`, `From<DashboardUi>`, `logo_len` / `reveal_len` per skin (Gnome 1500 / 3800) | `crates/app/src/intro.rs` |
| C5 | `tile_rects()` checks overlays then dispatches by `get_dashboard_ui()` string to the per-UI `*_tile_rects` (~line 4445); `gnome_tile_rects` at ~2776 | `crates/app/src/tv_nav.rs` |
| C6 | Per-UI string checks such as `get_dashboard_ui() == "gnome"` in `tv_nav.rs` (~300, 313, 608, 637, 830, 857, 931, 941, 1146) and `callbacks.rs:31` — Cinematic needs its own branch wherever GNOME has one | `tv_nav.rs`, `callbacks.rs` |
| C7 | `Page { Home, Apps, Information, Library, Show(String), Movie, Collection(String), Collections, Sports, Search, Settings, DashboardPicker, QuickSwitchPicker, ClockFacePicker }` | `crates/app/src/shell_tv.rs` |
| C8 | `ui/gnome/` is the newest full file set: `apps collection collections components home info intro library movie settings shell show sports theme` — use it as the model | `crates/app/ui/gnome/` |
| C9 | Shared picker `TvDashboardPicker`: rows of 4 when > 4 UIs (410 × 330, gap 22, from y 300), preview drawn per `choice.id`, Back button = focus index `count` | `ui/shared/dashboard_picker.slint` |
| C10 | Hourly weather and `added_at` exist in the models | `crates/core/src/models.rs`, `bridge/info.rs` |
| C11 | Account rows from `bridge/accounts.rs` (`plex`, `jellyfin`, `tmdb`, `tautulli`, `events`) as `AccountRow { name, status, detail, state, primary, secondary … }` | `bridge/accounts.rs`, `ui/state.slint` |
| C12 | App last-opened data exists (`recent.rs`, sites' "opened N days ago") | `recent.rs`, `bridge/accounts.rs` |
| C13 | Sports data = the events schedule (`events` account, SQL Server). Competitions (Golf, Tennis, Motorsport, MMA, Boxing) are schedule entries only — **no live leaderboards** | `bridge/accounts.rs`, sports models |

### 1.1 Find these first

Answer each row, write the answer into this table, and commit it with the first change. If an answer breaks an assumption here, **stop and report**.

| # | Question | Answer |
|---|---|---|
| F1 | **Backdrops:** does the Plex client fetch `art` (the 16:9 background) for movies, shows and collections, or only `thumb`? What resolution does the image cache keep, and what are its limits (`claude/tvdash-image-cache-limits.md`)? Cinematic needs one **1920-wide** `art` per focused item | Movies & shows: yes (`Metadata.art` / `grandparent_art`, `MediaExtra.art`, `MovieDetail.art`, `MediaSource::backdrop`). **Collections: no** (`CollectionInfo` has only `thumb`). `fetch_backdrops` requests **1300×660** (`controller.rs:4226`); cache caps in `image_cache.rs:9-12`: `BACKDROP_CAP = 40`, `POSTER_CAP = 300`, `SPORTS_LOGO_CAP = 200`, `WATCH_POSTER_CAP = 120`. Doc is at `docs/new concepts/save/tvdash-image-cache-limits.md`. |
| F2 | Does an episode carry its own `summary`, `duration` and `viewOffset` in the season listing, or is a second request needed for the focused-episode card (§6.8)? | **Yes**, all three (`summary`, `duration_ms`, `view_offset_ms`) are already returned in `PlexClient::season_episodes` → `EpisodeInfo` (`crates/media/src/plex.rs:321`, `crates/core/src/models.rs:394`). No second request needed. |
| F3 | **Credits:** are director, writers, composer and top-billed cast in the metadata the movie page already loads (`Director`, `Writer`, `Role` tags)? Is music/composer available at all (TMDB `crew` job "Original Music Composer")? | Director, Writer, and Cast (`Role`) are loaded in `PlexClient::movie_detail` (`crew` capped at 3, `cast` up to 20). **Composer/music is not available** in `plex.rs` or `tvdash-discover` — leave the `MUSIC` role out per §11 #7. |
| F4 | **Tagline**: is Plex `tagline` fetched? | **No** (`Metadata` in `plex.rs:1484` has no `tagline` field; zero matches across `crates/`). Omit if none (or add `#[serde(default)] tagline: Option<String>` to `Metadata` / `MovieDetail`). |
| F5 | **Live game by quarter** (§6.4 "The game so far"): does the events source give per-period scores and game clock / possession text, or only the score? | **Per-period scores & clock: yes** (`g.Period`, `g.DisplayClock`, `g.StatusText`, `away_periods` / `home_periods` parsed from `LiveDetailsJson` in `crates/events/src/scoreboard.rs:486-561`). **Possession / down & distance text: not parsed.** |
| F6 | Are **Fraunces** and **Inter** already in `assets/fonts/`? (Inter may be bundled by another UI) | **Inter** static weights (`Inter-Light` through `Inter-ExtraBold`) are already in `assets/fonts/`. **Fraunces** was not present — downloaded variable `Fraunces.ttf`, `Fraunces-Italic.ttf`, and `OFL-Fraunces.txt` into `assets/fonts/`. |
| F7 | Cost of a full-screen image crossfade + slow scale (Backdrop motion) on the laptop's GPU at 1080p and 4K — measure before choosing the default (Gentle vs Off) | No existing `reduce_motion` setting or backdrop motion benchmarks in `crates/`. Default Slint 1.18 renderer (`unstable-winit-030`, no explicit backend feature). Defaulting to `gentle` per §11 #2; measure on host during live test. |
| F8 | How is an event's **type** stored (golf / tennis / motorsport / MMA / boxing) — a column, or inferred from the league? Competitions colour and filter by it (§6.4.1) | `dbo.SportsScoreboard` has `Sport` and `League`; `dbo.SportsEvents` has `Sport`, `ProviderKey`, and `SportsEventsTypeId`. None of golf/tennis/motorsport/MMA/boxing are currently matched in `competition_label` (`crates/events/src/scoreboard.rs:314-330`) — we'll map from `sport`/`league` and gracefully show the empty state when none are present. |

---

## Ground rules

- **Data comes from what the other UIs already use.** Cinematic is a new way of drawing the same models; only F1 (`art` at full width), F3 (crew), F4 (tagline) and F5 (per-period scores) may be new data, and each has a fallback (§11).
- **One focus per screen.** Never draw a focus ring and a focused button at the same time (see the Show board: Resume is white but has no ring while the episode card is focused).
- **The backdrop is shared**: one `CinematicBackdrop` element in the shell, fed by the page (§4.3); pages never draw their own full-screen image.
- Tests per crate, lightest first, `-j 2` (as `GEMINI.md`). Dev loop: `--no-default-features --features ui-cinematic`.
- Do not bump the version; the user runs the release build and RPM.

---

# Part A — Plumbing (a new Dashboard UI)

## 2. `DashboardUi::Cinematic`

- Add `Cinematic` to the enum, `ALL`, `as_str` (`"cinematic"`), `parse`, and:
  - `name`: **Cinematic**
  - `sub`: **Backdrops · Title cards**
  - `description`: **Full-screen backdrops with big film-title type laid over them; no panels or tiles.**
- Config: `[display] cinematic_accent = "amber" | "teal" | "red" | "violet"` (default amber), `[display] backdrop_motion = "off" | "gentle" | "lively"` (default gentle; F7 may change it to off).

## 3. Features, build, wiring

| File | Change |
|---|---|
| `crates/app/Cargo.toml` | `ui-cinematic = []`; add to `default` |
| `crates/app/build.rs` | `("UI_CINEMATIC", "shell-cinematic", "cinematic/shell.slint", "stubs/cinematic.slint")`; add `ui-cinematic` to the "needs at least one" message |
| `ui/stubs/cinematic.slint` | `export component CinematicShell inherits Rectangle { }` |
| `ui/laptop.slint` | Import `CinematicShell` from `@shell-cinematic`; bg `CinematicTheme.bg`, font `CinematicTheme.sans`; mount like GNOME (C3) |
| `src/intro.rs` | `Skin::Cinematic` + timings (§9) |
| `src/tv_nav.rs` | `cinematic_tile_rects(laptop, page)` (§4.5) and a `"cinematic"` branch everywhere GNOME has one (C6) |
| `assets/fonts/` | `Fraunces[SOFT,WONK,opsz,wght].ttf` and `Fraunces-Italic[…].ttf` (variable, OFL) + `OFL.txt`; `Inter[opsz,wght].ttf` if not already bundled (F6). Import from `ui/cinematic/theme.slint` |

---

# Part B — Cinematic UI

## 4. Foundation

### 4.1 Tokens (`ui/cinematic/theme.slint`, `export global CinematicTheme`)

| Token | Value | Use |
|---|---|---|
| `bg` | `#05080A` | Base under the backdrop; gradient colour |
| `ink` | `#F4EFE8` | Titles, focused text, primary button fill |
| `ink-2` | `#E8E1D7` | Serif list items, credits |
| `body` | `#D6CEC3` | Overviews, summaries |
| `soft` | `#C9C1B6` | Clock note, meta lines |
| `muted` | `#A59D92` | Unfocused nav, small labels, eyebrows that aren't accent |
| `dim` | `#7D766D` | Hints, runtimes, far list items |
| `faint` | `#6F6860` | Separators (`/`), watched numerals |
| `watched` | `#8FC7A6` | ✓ marks, "connected", Leaf |
| `live` | `#FF6B5E` | Live dot (Sports) |
| `accent` | Amber `#F2B066` · Teal `#7CC6D6` · Red `#E8796B` · Violet `#C9A7FF` (Settings) | Eyebrows, progress, current nav underline, focused numeral |
| `on-ink` | `#0B0D10` | Text on the primary (white) button |
| `serif` | `"Fraunces"` | Titles, clock, list items, numerals, temperatures |
| `sans` | `"Inter"` | Everything else |

### 4.2 Type scale

| Role | Font / size / weight |
|---|---|
| Clock | serif 64 / 300; note below (`PM · 41° Cloudy`, `PM · Thursday`) sans 17 / 400 `soft` |
| Section nav | sans 22 / 400 `muted`, gap 44; current 600 `ink` with a 3 px accent underline |
| Eyebrow | sans 17 / 600, 0.22 em tracking, uppercase, accent |
| Title (Home, Movie, Show) | serif 140–168 / 600, −2 % tracking, 0.92 line height |
| Title (library, browse, collections) | serif 120–132 / 600 (boards) |
| Tagline / italic meta | serif italic 30–40 / 300, `#F0E2CF` |
| Overview | sans 21 / 400, 1.55 line height, `body`, max 820 wide |
| Serif list item | serif 30–36 / 400 `ink-2`; year in serif italic 20 `muted` |
| Buttons | sans 21 / 600 (primary), 21 / 400 (secondary), height 64, radius 32 |
| Hints (footer right) | sans 16 / 400 `dim` |

### 4.3 The backdrop (`ui/cinematic/backdrop.slint`)

```slint
export global Backdrop {
    in property <image> current;       // the focused item's art (F1), 1920 wide
    in property <image> previous;      // for the crossfade
    in property <color> tint;          // fallback / Apps brand colour
    in property <bool> has-image;
    in property <int> motion;          // 0 off, 1 gentle, 2 lively
    in property <float> shade-left: 0.88;   // board values; Info/Sports/Settings use more
    in property <float> shade-bottom: 0.96;
    in property <length> bottom-from: 560px; // where the bottom gradient starts (per page)
}
```

- **Layers** (bottom → top): `bg` → image (or a radial gradient of `tint` when there is no art) → **left gradient** `bg` at `shade-left` → transparent by 70 % width → **bottom gradient** from `bottom-from` to `bg` at `shade-bottom` → **top gradient** 200 px, `bg` at 0.7 → transparent (keeps the nav and clock readable). The boards hold the exact stops per page.
- **Crossfade** 400 ms when `current` changes. Debounce focus by **180 ms** before loading a new backdrop so holding ◀ ▶ doesn't thrash the cache; while debouncing, the old backdrop stays.
- **Backdrop motion**: Gentle = scale 1.00 → 1.06 and a 2 % pan over 30 s, ping-pong; Lively = 1.00 → 1.10 over 18 s. Off and **Reduce motion** = static.
- **No art** (F1 fallback): radial gradient of the item's dominant colour if known, else `#1C2430`; the board label "Backdrop · …" is never drawn.
- Which picture each page uses: listed per page in §6 (`Backdrop:` line).

### 4.4 Shared pieces (`ui/cinematic/components.slint`)

- `CineButton { primary: bool, focused: bool, text }` — primary = `ink` fill / `on-ink` text; secondary = 1.5 px `ink` @ 50 % border, transparent; focused adds a 4 px `ink` @ 25 % outer ring.
- `CineEyebrow`, `CineTitle`, `CineMeta` (italic serif line), `CineProgress { fraction, width, label }` (3 px track `ink` @ 20 %, accent fill).
- `CineWordRow { items: [ {title, year, dim} ], focus }` — a row of serif titles with italic years; far items step down in colour (`ink-2` → `body` → `soft` → `dim`) as on the Movie board's More like this.
- `CinePosterShelf { items, focus, big-w: 250, w: 200 }` — focused poster larger with a 4 px `ink` ring and a deep shadow; neighbours ±2 at 85 % opacity, the rest 55 %; the row fades to transparent over its last 20 % (mask).
- `CineCreditsRoll` (Browse all), `CineNumeralRow` (Show episodes, Collection films) — see their pages.

### 4.5 Focus regions and `cinematic_tile_rects`

Each page has up to four regions, top to bottom: **section nav** (or **‹ Back** on detail pages) → **page controls** (sub-tabs, sort) → **the title card's buttons** → **the page's row** (shelf, list, episodes, films, schedule) → **footer row** (league filters, A–Z strip, links). `cinematic_tile_rects` returns rects for the visible targets only (same "only when visible" pattern as the Movie page elsewhere).

## 5. Shell (`ui/cinematic/shell.slint`)

- `CinematicBackdrop` fills the screen behind everything.
- Header at (96, 64), right edge 96: section nav **Home · Library · Collections · Sports · Apps · Information · Settings** (Sports only when `SportsSettings.tab-visible`), baseline-aligned; clock top-right (§4.2).
- Detail pages (Movie, Show, Collection) replace the nav with **‹ Library** / **‹ Collections** (sans 22 / 600 `ink`) + a breadcrumb in sans 20 `muted` ("Movies · Continue watching", "H · 9 of 38").
- Footer at bottom 44: links on the left, remote hints on the right (sans 16 `dim`).
- Shared overlays mount as in every shell: `TickerBar`, screensaver, `TvPlayerHud`, Up Next, Sleep warning, toasts, Quit dialog, Quick switch, Weather card.

## 6. Pages

### 6.1 Home (board `CinemaHome`)

- **Backdrop:** the Up next item's art.
- Eyebrow `UP NEXT · SEASON 2, EPISODE 5`; title (168); italic line `"Trojan's Horse" — 48 minutes left`; **Resume** · Episodes.
- Footer line above the bottom edge, sans 20, separated by `/`: `41° Cloudy · drizzle after 11 PM` · `Leaf 82% · full by 6:10 AM` · `New tonight: Dune: Part Two, The Brutalist` (titles in serif italic, max 3, each focusable → its page).
- ▼ from the buttons enters the footer items; OK opens Weather card / Information / the title. **No sports.**
- **Nothing up next** (board `CinemaHomeEmpty`): the most recently added title takes the card and the backdrop — eyebrow `NOTHING UP NEXT · JUST ADDED`, title, italic `2024 — Brady Corbet — 3h 35m — added today`, **Play** · Details, no progress line. The footer's third item becomes `You're all caught up · also new: Conclave, Flow` (the next two additions).

### 6.2 Apps (board `CinemaApps`)

- **Backdrop:** no art — the focused app's **brand colour** as a radial gradient (`tint`), plus its short name in serif 600 at ~420 px, ink @ 6 %, bleeding off the right edge.
- Eyebrow `LAST OPENED · 20 MINUTES AGO` (or `NEVER OPENED`); title = app name; italic line = how it opens ("Live television — opens in Brave, Guide brings you back"); **Open** · Edit site.
- Row: every opened app as serif 30 names **in order of last use**, the focused one `ink` with a 3 px accent underline. ◀ ▶ moves along it and the backdrop follows.
- Below: `In order of last use / Not opened yet: Tubi, Pluto TV, … / + Add site` (opens the existing site editor).

### 6.3 Information (board `CinemaInfo`)

- **Backdrop:** the sky right now — a condition picture picked by `condition × day/night` from a small bundled set (*default*: 8 images, 1920 × 1080 JPEG, ~250 KB each), else a gradient.
- **Left:** eyebrow `KANSAS CITY · RIGHT NOW`; temperature serif 300 at 260 with a small `°`; italic condition sentence; feels-like · wind · humidity · high/low line; an **advisory** line in amber italic when there is one.
- **Right — the Leaf** (x 1130, from y 250, 700 wide; only when the Leaf account is set up — otherwise see **No Leaf** below):
  - Eyebrow `NISSAN LEAF · CHARGING` (or `PLUGGED IN`, `NOT PLUGGED IN`) in `watched`.
  - The car as a side-view outline (inline path in the board's SVG), with a **cable** to a charger post.
  - `82%` serif 96 + `about 120 miles` italic; `Plugged in since 6:02 PM · full by 6:10 AM · limit 100%`.
  - Charge bar 0 → 100 with **NOW 82** above the fill's end and `100 · 6:10 AM` at the right.
  - **Charging animation** (only while charging): `lfFlow` dashes moving along the cable (1.1 s), `lfWave` liquid edge on the fill (2.4 s), `lfEdge` shimmer (3.2 s), `lfBeam` a skewed projector-light sweep across the car (5.5 s), `lfGlint` a light tracing the car outline (6 s), `lfPulse` on the bolt and the NOW dot (1.6 s). All stop under Reduce motion (the beam is hidden). The board's CSS is the reference for timings and opacities; in Slint use `animate` with `iteration-count: -1` or a `Timer`-driven phase.
- **Days row:** `TONIGHT 33° drizzle · SAT 45° · SUN 49° · MON 53° · TUE 56°` — serif 44 temperatures with small sans labels. ◀ ▶ days, OK opens the hourly Weather card, ▲ focuses the Leaf (OK opens the Leaf detail if one exists, else nothing).
- Footer: `Next hours: 40° at 9 · 38° at 11 · 35° by 3 AM / Sunrise 7:31 AM`.
- **No Leaf** (board `CinemaInfoNoLeaf`; no Leaf account, or it hasn't reported in 24 h): the right side shows **Tonight, hour by hour** (x 1180, from y 250, 644 wide) — eyebrow, then 7 rows from now to 9 AM every 1–3 h: time (sans 15 / 600 `muted`), temperature (serif 300 / 40), condition (serif italic 24; advisory hours in `#F5A524`), 1 px dividers. The footer drops "Next hours" for `Sunset 4:59 PM / Sunrise 7:31 AM`; ▲ from the days row enters the hours instead of the Leaf.

### 6.4 Sports (boards `CinemaSports`, `CinemaSportsBusy`)

- **Views:** sub-tabs under the nav (x 96, y 156, sans 19, like Library's): **Scoreboard** (default) · **Competitions**. ▲ from the title card reaches them. Every Sports board shows them.
- **Backdrop:** the home team's stadium if there is a picture for it (*default*: none bundled in v1 → a dark gradient in the home team's colour), with four soft **floodlight** glows across the top (drawn above the gradients, as on the board).
- **Title card:** eyebrow `● LIVE · NFL · THIRD QUARTER · 8:12` (dot in `live`, pulsing `csLive` 1.8 s); two lines in serif — `★ Chiefs 17` (600, ink) and `Broncos 10` (300, `soft`, the trailing team lighter); italic line `Arrowhead Stadium, on CBS — Chiefs lead by seven`; **Watch** · Box score. ★ = followed team, in accent.
- **Busy rule** — what sits on the right:

| Live games | Title card | Right column |
|---|---|---|
| 0 | the **next** game (eyebrow `NEXT · SUN NOON · NFL`, no scores, **Remind me** instead of Watch) | **Today's schedule** (time · league · teams); if nothing is on today, **This weekend** (board `CinemaSportsQuiet`) |
| 1 | that game | **The game so far**: per-period table (F5), a game-clock bar from `KICKOFF 7:20` to `ENDS ~10:35` with a dot at now, and the play line ("Chiefs ball, 2nd and 6 at their own 41") |
| 2+ | a followed team's game if one is live, else the closest game | **Live now · n games**: one row per game `★ Chiefs 17 – 10 Broncos · Q3 8:12`, focused row ink with accent bar; `1–5 of 6 ›` when it overflows; ◀ ▶ (or ▲ ▼ inside it) changes which game is the title card |

- Bottom row (both): the **schedule strip** — `LIVE · NBA · Q4 Knicks 91, Celtics 88 · 9:30 PM · NBA Lakers at Warriors · …` in serif 26 with small sans kickers; on the busy board it groups as **Later today · Final · Tomorrow · …** tabs. Then the **league filter** row: `All · ★ Following · NFL · NBA · NHL · NCAA · EPL` and `/ Final: ★ Kansas 31, Iowa State 24`.
- No per-period data (F5) → the right column shows only the score line and game clock.
- **No games today** (board `CinemaSportsQuiet`): eyebrow `NO GAMES TODAY · NEXT · SAT 2:30 PM · NCAA`; the two teams on two lines (`★ Kansas` / `v Missouri`, the `v` in small italic); italic venue line; **Remind me** · Details. Right: `THIS WEEKEND` rows (time · league in sans 14, game in serif 28, ★ in accent). The schedule strip is replaced by one italic line (`Quiet tonight. Last night: ★ Kansas 31, Iowa State 24`); the footer note reads `Nothing on today in any league`. Nothing in the next 7 days → title `Nothing scheduled`, italic `The schedule is empty for the next week`, no buttons, no right column.
- Competitions events are **not** in the Scoreboard schedule strip; they live in the Competitions view (§6.4.1).

#### 6.4.1 Competitions (board `CinemaCompetitions`)

- **Types and colours** (shared with River): Golf `#7EE8A8` · Tennis `#E8D66A` · Motorsport `#FF8F8F` · MMA `#C9A7FF` · Boxing `#FFBA66` (F8). The colour shows only as a small `●` before the type — never as a fill.
- **Backdrop:** the venue (none bundled in v1 → the same dark warm gradient + floodlights as Scoreboard).
- **Title card:** the event happening now or next — eyebrow `TONIGHT · 9 PM · BOXING` (or `ON NOW · …` while it runs); the event name in serif 600 / 132, a second line in serif italic 300 / 96 when the name is long (`Fight Night` / `at the Garden`); italic venue · channel · main-event time; **Remind me** (or **Watch** while on now, when the channel maps to an app) · Details.
- **Right — `COMING UP`** (x 1240, from y 300, 584 wide): the next 5 events, each `● SAT 11 AM · GOLF` (sans 14) over `PNC Championship` (serif 28) + italic detail (round, city, channel). Multi-day events (golf, tennis, rallies) appear once per day they run, with the day's round.
- **Bottom line:** italic `Last weekend: …` (finished events, max 2). Footer: type filter **All · ● Golf · ● Tennis · ● Motorsport · ● MMA · ● Boxing** (only types that have events), hints right.
- No live leaderboards, standings or results in v1 (C13). ▲ ▼ moves through Coming up and the title card follows; ▼ from the list enters the filter; OK sets a reminder.

### 6.5 Library landings (boards `CinemaLibraryMovies`, `CinemaLibraryTV`)

- **Backdrop:** the focused poster's title's art.
- Sub-tabs under the nav, sans 18: **Movies · TV Series · Browse all** (current underlined in accent).
- Title card (title 128): eyebrow `CONTINUE WATCHING · 1H 12M LEFT` / `UP NEXT · SEASON 2, EPISODE 5`, meta `2024 — Denis Villeneuve — Sci-fi, adventure — 2h 46m`, **Resume** · Details (TV: Episodes), progress bar.
- **Shelves** (`CinePosterShelf`): shelf names as a tab row (`CONTINUE WATCHING · 8 / RECENTLY ADDED · 12 / UNWATCHED · 214`; TV: `UP NEXT · 7 / NEW EPISODES · 4 / RECENTLY ADDED · 9`). Posters 132 × 198, focused 172 × 258; label below (title + `38m left` / `New · S4 E3`). The shelf fades into the right edge with a mask (no hard corner).
- ◀ ▶ along the shelf, ▲ ▼ shelves; the title card and backdrop follow the focused poster. Bottom-left: `1,248 movies` / `214 shows`.

### 6.6 Browse all (boards `CinemaBrowseMovies`, `CinemaBrowseTV`)

- **Backdrop:** the centred title's art.
- Sort row under the sub-tabs: **A–Z** (default) · Year · Recently added · Unwatched.
- **Left:** eyebrow `D · 14 OF 1,248 MOVIES` (TV: `S · 8 OF 214 SHOWS`), title, meta (TV: `2022– — Dan Erickson — 2 seasons, 19 episodes`), overview, **Play** · Details (TV: **Episodes** · Shuffle).
- **Right — the credits roll** (`CineCreditsRoll`, x 1180, 644 wide, y 210–890): ~15 visible titles in serif with italic years, **the focused one always in the vertical centre**, larger (serif 40 / 600, ink) with a 3 px accent bar on its left; items fade toward the top and bottom (`dim` → transparent). Behind it, the **current letter** in serif 600 at 760 px (x 1120), ink @ 5 %.
- ▲ ▼ moves one title (the roll scrolls, focus stays centred; 220 ms ease-out). Hold ▲ ▼ = fast scroll. ▼▼ (▼ past the last row of hints) enters the **A–Z strip** (`# A … Z`, serif 24, the current letter accent); OK jumps.
- Year sort: the giant letter becomes the decade ("2010s"); Recently added / Unwatched: no giant letter.

### 6.7 Movie page (board `CinemaMovie`)

- **Backdrop:** the movie's art.
- ‹ Library + breadcrumb. Eyebrow `2024 · PG-13 · 2H 46M · SCI-FI, ADVENTURE`; title (148); **tagline** in serif italic 40 (F4; omitted if none); overview; **Resume · 1h 12m left** · From the start · Trailer (Trailer only when the other UIs have one); progress `1:34 of 2:46` (420 wide). Not started → **Play** · Trailer, no progress.
- **Credits block** (right, x 1240–1824, from y 560, centred): small sans 13 / 600 0.3 em labels in `muted` over serif lines — `DIRECTED BY` / name (30), `STARRING` / up to 7 names in three lines ending "and {last}" (24), then `SCREENPLAY` and `MUSIC` side by side (20). Missing roles are left out (F3). OK on the block → Cast & crew.
- **More like this**: `CineWordRow` at bottom 120 with the label `MORE LIKE THIS`; same source as the other UIs. Footer: `Part of the Dune collection ›` (when the movie is in a collection) / `Cast & crew ›`.

### 6.8 Show page (board `CinemaShow`)

- **Backdrop:** the show's art.
- ‹ Library + breadcrumb. Eyebrow `2022– · TV-MA · DRAMA, THRILLER · CREATED BY DAN ERICKSON`; title (140); overview; **Resume S2 · E4** · Shuffle · Trailer.
- **Seasons row** at y 600: serif 36 season names; finished seasons `soft` with `✓ 9 of 9` in `watched`; the current season `ink`, accent underline, `3 of 10 watched`; `Specials · n` on the right when there are specials. 1 px rule under it.
- **Episodes row** (`CineNumeralRow`) at y 690: each episode = italic serif numeral 64 / 300 + title (serif 24) + runtime; watched ones in `faint` / `muted` with `✓ watched`. The **focused episode opens into a card** (1.7× width, 18 px radius, ink @ 10 % fill, 2 px ink @ 75 % ring): accent numeral, `UP NEXT · 21M LEFT` (or runtime), title (32), summary (F2, 3 lines max), progress. Six episodes fit; `n more ›` at the end, and the row scrolls by one as focus moves past the fifth.
- Focus on entry: the up-next episode. ◀ ▶ episodes, ▲ seasons (◀ ▶ there switches season, the row reloads), ▲▲ the buttons. OK plays the episode.

### 6.9 Collections (board `CinemaCollections`)

- **Backdrop:** the focused collection's art (Plex collection `art`; else the first film's art).
- Title card: eyebrow `COLLECTION · 4 OF 38`; title (132); italic `2 films · 2021 – 2024 · 5h 21m`; one line listing the films with ✓ / `57% watched` (up to 4 titles, then `+ n more`). No buttons — OK on the shelf opens the collection.
- Row header `ALL COLLECTIONS` + sort on the right: **A–Z** (default) · Recently added · Most films.
- **Shelf** (`CinePosterShelf`, 200 × 300, focused 250 × 375): the **single Plex collection cover**; no title painted on the cover (the art has its own) — name and `n films` below it.
- Footer: a letter strip of **only the letters that have collections** (current in `ink`), hints on the right. ▼ from the shelf enters it; OK jumps.

### 6.10 Collection page (board `CinemaCollection`)

- **Backdrop:** the collection's art.
- ‹ Collections + `H · 9 of 38`. Eyebrow `COLLECTION · 8 FILMS · 2001 – 2011 · 19H 39M`; title (120); progress 320 wide + `5 of 8 watched`; **Play next · VI** · Play all in order · Shuffle. All watched → **Play again** · Shuffle.
- Row header `IN RELEASE ORDER` + order: **Release** (default) · A–Z.
- **Films row** (`CineNumeralRow` with posters): every film gets a Roman numeral (italic serif 28, focused 34 accent) and its year above a poster (186 × 279, focused 236 × 354), title (serif 18, fixed 50 px height so two-line titles don't push posters out of line) and runtime below. Watched films at 72 % opacity with a ✓ badge top-right.
- Up to **8 films fit without scrolling**; more → the row scrolls and `n more ›` appears at the right. Numerals only in Release order; A–Z shows no numerals.
- Focus on entry: the **first unwatched film in release order**. OK opens the Movie page; ▶▶ (play key) plays it.

### 6.11 Empty states (summary)

| Page | When | What shows |
|---|---|---|
| Home | nothing up next | Just added title card (§6.1, `CinemaHomeEmpty`) |
| Home | nothing up next **and** nothing added in 30 days | eyebrow `YOUR LIBRARY`, a random unwatched film as the card (same as Browse all ›  Random elsewhere) |
| Information | no Leaf | Tonight, hour by hour (§6.3, `CinemaInfoNoLeaf`) |
| Information | no weather | title `Weather unavailable`, italic reason (no location / no connection), **Retry**; days row hidden |
| Sports | no games today / none this week | §6.4 (`CinemaSportsQuiet`) |
| Competitions | no events in 30 days | title `No competitions scheduled`, italic `Golf, tennis, motorsport, MMA and boxing events appear here`; filter hidden |
| Library shelves | a shelf is empty | the shelf tab is hidden; if all are empty, title `Your library is empty` + **Open Settings › Server** |
| Collections | no collections | title `No collections yet`, italic `Collections you make in Plex appear here`; no shelf |
| Apps | nothing opened yet | the card shows the first app A–Z with eyebrow `NOT OPENED YET`; the row lists all apps A–Z |

Empty states use the page's normal backdrop rules; with nothing to show, the backdrop is the `bg` + a faint warm radial (as Settings).

## 7. Settings (boards `CinemaSettings`, `CinemaAccounts`)

- **Backdrop:** none — `bg` with a faint warm radial at the right.
- **Left (x 96, from y 230, 520 wide):** serif 30 category list: Display · Screensaver · Ticker · Accounts · Streaming sites · Server · Sports · Diagnostics · What's new · **Quit tvdash** (serif italic, `live`). The open one `ink` with a 3 px accent bar.
- **Right (x 720 → 1824, from y 230):** eyebrow `SETTINGS`, the category title in serif 64, then rows: sans 21 label + optional 16 `muted` note on the left; value in serif italic 30 + `›` (or a switch) on the right; 1 px `ink` @ 12 % dividers. The focused row: `ink` @ 6 % fill + 3 px accent left bar.
- **Same rows as the other UIs.** Display adds **Accent** and **Backdrop motion** (§0). **Dashboard UI** shows `Cinematic` and opens the shared picker (§10).
- **Accounts** (board `CinemaAccounts`): one row per `AccountRow` (C11): status dot (`ok` `watched`, `off` `muted`, `warn` amber), `name — status` in serif with the status in italic, detail line, buttons from `primary` / `secondary` on the right (pill buttons, focused primary = ink fill). Then **Run setup again ›** when first-run is enabled.
- Footer: `tvdash · Cinematic` left, hints right. ◀ from a row → categories, ▲ ▼ rows, ▶ onto a row's buttons, OK acts.

## 8. Search

Cinematic has no Search page of its own in v1 (*default*); the shared search keeps working where it opens today.

## 9. Startup animation (*Jason's pick: **Leader + Letterbox***, `Skin::Cinematic`)

**See it move:** `concepts/CinemaOpenLeaderLetterbox.dc.html` plays it on a 5 s loop (open it in a browser, or the canvas page **Openings**, board *Cinematic · CHOSEN · Leader + Letterbox*); `concepts/CinemaOpenLeaderLetterbox-frames.png` shows four key frames. The thin timeline along the bottom of the preview is not part of the UI.

Like the start of a film at the cinema: a widescreen letterbox opens on a **3 · 2 · 1 countdown leader**, a flash cuts to the **tvdash** title card, then the bars open to full screen on Home. It is deliberately not a line (that is River's).

| Stage | Time | What moves |
|---|---|---|
| Letterbox | 0 → 0.55 s | Two black bars, each starting at half the screen (fully closed), slide apart to a **2.39 : 1** letterbox (bars 138 px each at 1080p) |
| Leader | 0.45 → 1.95 s | Inside the letterbox, a sepia film leader (radial `#3A352E` → `#1A1714`, heavy vignette): thin crosshair lines, a 520 px ring with a second faint ring outside it, and a **sweeping hand** (conic wedge, `#FFF0D7` @ 32 % → 10 %, one turn per 0.5 s) behind serif numerals **3**, **2**, **1** (Fraunces 600 / 330, `#EFE6D6`), 0.5 s each, cut, not faded |
| Flash | 1.95 → 2.25 s | A warm white flash (`#FFF6E8`, 85 % → 0) cuts the leader away |
| Title card | 2.0 → 2.8 s | Home's backdrop shows dimly (45 %) at 110 % scale inside the letterbox; **tvdash** (Fraunces 300 / 118, centred) fades in as its letter-spacing closes from 0.32 em to 0.16 em. In the bars: `NOW SHOWING` (sans 14 / 600, 0.5 em tracking) top, `Thursday evening · 8:42` (serif italic 22, today's day and the time) bottom |
| Hold | to 2.75 s, then only while Home data isn't ready (max `startup.max_hold_secs`) | The title card stays, the backdrop slowly pushing in |
| Open | 2.75 → 3.4 s | The bars slide off screen; the backdrop comes to full strength and 100 % scale by 3.5 s; the title and bar captions fade out by 3.2 s |
| Settle | 3.2 → 3.9 s | Home's title card rises 12 px into place; nav and clock fade in |

Slint: the bars are two black `Rectangle`s animating `height`; the sweeping hand is a wedge `Path` (or a rotated image) under a circular clip, rotated by a `Timer`; numerals switch on a 500 ms `Timer`. Reduce motion: no sweep and no flash — show **1**, then the title card, then cut to Home (bars snap open).

```rust
// src/intro.rs
Skin::Cinematic => (Duration::from_millis(2750), Duration::from_millis(1150)), // logo_len, reveal_len
```

It is the longest opening of all the UIs (≈ 3.9 s). Settings › Startup animation **Off** goes straight to Home; **Preview** replays it.

---

# Part C — Shared change

## 10. Picker: Cinematic tile

In `ui/shared/dashboard_picker.slint` add the `"cinematic"` preview: a 160 px preview with a teal-grey radial backdrop (`#3F6A73` → `#0B1419`), the left gradient, "Severance" in Fraunces 600 at 40, a 60 × 14 white pill (the button) and a thin rule along the bottom. Name / sub / description from §2. With Cinematic added there are more than four choices, so the picker already uses rows of four (C9).

---

## 11. Open questions

| # | Question | Default |
|---|---|---|
| 1 | Accent options | Amber, Teal, Red, Violet |
| 2 | Backdrop motion default | Gentle, unless F7 shows frame drops → Off |
| 3 | No `art` for an item | Dominant-colour gradient, else `#1C2430` |
| 4 | Information backdrops | 8 bundled condition pictures (day/night × clear, cloudy, rain, snow) |
| 5 | Stadium backdrops | None in v1; team-colour gradient |
| 6 | No per-period scores (F5) | Score + game clock only |
| 7 | No composer / writer (F3) | Leave the role out |
| 8 | Search page in Cinematic | None in v1 |

## 12. Task list

1. **Find-first table** (§1.1), committed.
2. **Plumbing** (§2–3): enum, feature, stub, laptop mount, fonts, `Skin::Cinematic`.
3. **Backdrop** (§4.3): layers, crossfade, debounce, motion, fallbacks; cache sizing from F1.
4. **Components** (§4.4) and **shell + focus** (§4.5, §5): nav, clock, footer, overlays, `cinematic_tile_rects`, the `"cinematic"` branches (C6).
5. **Home** (§6.1) · **Apps** (§6.2) · **Information + Leaf animation** (§6.3) · **Sports + busy rule** (§6.4) · **Competitions** (§6.4.1, F8).
6. **Library landings** (§6.5) · **Browse all credits roll** (§6.6).
7. **Movie** (§6.7, credits F3, tagline F4) · **Show** (§6.8, episode card F2).
8. **Collections** (§6.9) · **Collection** (§6.10).
9. **Settings + Accounts** (§7) · **picker tile** (§10) · **startup** (§9).
10. **Empty states** (§6.11) — each one reachable with a debug flag or by clearing the data source.
11. **Polish**: 1080p / 1440p / 4K, Reduce motion, long titles (ellipsis; serif titles shrink one step before ellipsis), tests per crate.

## 13. Done when

- [ ] Settings › Display › Dashboard UI offers **Cinematic** in every UI (shared picker, with its preview); the choice survives a restart.
- [ ] Every page in §6–7 matches its board at 1080p; text never runs into another element; nothing runs off-screen.
- [ ] The backdrop follows focus on every page with a 400 ms crossfade, and holding ◀ ▶ / ▲ ▼ never stutters (debounce).
- [ ] Exactly one thing looks focused on every screen.
- [ ] Home shows **no sports**; Sports follows the busy rule (0 / 1 / 2+ live) and shows ★ followed teams.
- [ ] Information shows the Leaf on the right with the charging animation while charging; it stops under Reduce motion.
- [ ] Browse all keeps the focused title centred while the list rolls.
- [ ] Show page opens the focused episode into its card; Collection page starts on the first unwatched film in release order.
- [ ] Collections default to **A–Z** and show the single Plex collection cover.
- [ ] Sports has **Scoreboard · Competitions**; Competitions lists golf, tennis, motorsport, MMA and boxing events with their type colours and filters by type.
- [ ] Every row of §6.11 matches its board or description.
- [ ] Reduce motion: no backdrop drift, no pulses, no charging animation, instant moves; the intro respects Off / Preview.
- [ ] Builds with `--no-default-features --features ui-cinematic` and with default features.

## Change log

| Date | Change |
|---|---|
| 2026-12-18 | First version, from the Cinematic boards (Home, Apps, Information, Sports ×2, Settings, Accounts, Library ×2, Browse all ×2, Movie, Show, Collections, Collection) |
| 2026-12-18 | Added Competitions (§6.4.1), Scoreboard · Competitions tabs, empty states (§6.11: `CinemaHomeEmpty`, `CinemaInfoNoLeaf`, `CinemaSportsQuiet`) and the startup storyboard (`CinemaIntro`) + live preview (`CinemaIntroLive`) |
| 2026-12-18 | Startup reworked: projector title card + iris instead of the title-and-rule fade, so it no longer looks like River's |
| 2026-12-18 | Startup replaced with **Leader + Letterbox** (countdown leader inside a widescreen letterbox, then the tvdash title card), picked from the canvas Openings page; `CinemaIntro` / `CinemaIntroLive` removed, `CinemaOpenLeaderLetterbox` + key-frame sheet added |
