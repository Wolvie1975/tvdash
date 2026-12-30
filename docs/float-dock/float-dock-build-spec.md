# tvdash: Float dock build spec for a coding agent (2026-12-23)

> Pictures, mockups and sample code named here were removed from the repo on 2026-12-27. To get them back: `git restore --source=22fe4c0 -- docs/float-dock`. This also restores the old text of this spec.

**What it is:** a redesign of the existing **Float** dashboard around an iPad-style **dock**. The text pill nav at the bottom becomes a dock of icons that opens **upward into a shelf** showing what's inside the focused section. Every Float page is laid out again to fit above it. Float keeps its name, id (`float`), feature (`ui-float`), font and colours.

- **Base:** `development` at `3038139` (v1.23.0). Branch: `feature/float-dock`.
- **Concepts:** `concepts/`, a `.png` and its `.dc.html` markup per screen. Every element is inline-styled in px at 1920 × 1080; read the markup for any size, colour or icon path not given here. Canvas: https://claude.ai/artifact/Se9Lmb8SFsmJhAMAEJebpg.
- All sizes are px at **1920 × 1080**, scaled by `TvUi.u`. "76 / 700" means font size / weight. "(110, 50, 520 × 786)" means x, y, width × height.
- Paths starting `src/` and `ui/` are under `crates/app/`.

| Concept file | Section |
|---|---|
| `FloatHome`, `FloatHome-dock-open` | §3, §4 |
| `FloatLibrary-movies`, `FloatLibrary-tv`, `FloatLibrary-see-all` | §5.1, §5.2 |
| `FloatBrowse-all`, `FloatBrowse-letter` | §5.3 |
| `FloatMovie`, `FloatShow` | §6 |
| `FloatCollections`, `FloatCollection` | §7 |
| `FloatApps` | §8 |
| `FloatInformation` | §9 |
| `FloatScoreboard`, `FloatCompetitions` | §10 |
| `FloatSettings` | §11 |
| `FloatStart`, `FloatStart-frames` | §12 |

---

## 0. Decisions

### 0.1 Chosen by Jason

| Topic | Decision |
|---|---|
| Nav | A centred dock, on every page. It opens upward into a shelf |
| Home | Hero left, Up next row, one time card top right. No icons under the time, no app tiles. **Changed 2026-12-29:** a live games card under the time card and a Just added card after Up next ([`home-update-build-spec.md`](home-update-build-spec.md)) |
| Screensaver, Sleep timer | Only in the dock's **Settings** shelf |
| Search | Removed from Float. Other UIs keep theirs |
| `···` buttons | None. Every action has its own named button or isn't there |
| Dashboard UI | Settings and the dock open the shared picker page with all the UIs, not a row of small cards |
| Dock on a sub-page | OK on the section's own icon opens its main page: from a Movie page to Library › Movies, from a Show page to Library › TV Series, from a collection to Collections |
| Settings shelf | Also opens while you're on the Settings page |
| Competitions | 8 days, loaded for Float only; other UIs keep today + 3 |
| Library | Full-screen backdrop that follows focus, one poster row, **See all** |
| Movie page | Hero left, cast / extras panel right |
| Show page | Hero left, wide panel with Episodes · Cast & crew · Extras |
| Collections | 5 × 2 posters, panel lists the focused collection's movies |
| One collection | Posters with decade buttons, details panel right |
| Apps | Last 4 used as big cards, everything else A–Z |
| Information | Sky artwork, one timeline to the morning |
| Sports | A TV guide: leagues × hours, and leagues × days |
| Settings | An icon row that grows on focus, options in two columns |
| Time and temperature | Upper right on **every** page: the card on Home, a see-through bubble everywhere else |
| Startup | The full-screen panel folds down into the dock, then the icons drop in and ripple (§12) |

### 0.2 Where the build differs from the pictures

The boards were drawn before the data was checked. **Follow this table, not the pictures.**

| Picture shows | Build this | Why |
|---|---|---|
| Leaf "full by 6:10 AM", a Full mark, miles | **`85% by 12:10 AM`**: the target and its time. No miles, no Full mark | The app only knows the target % and its stop time (C6) |
| Golf, tennis, darts and other events that run for days | Rows from the real schedule, one block per day (§10.2) | Competitions holds single games with no end date (C9) |
| 12 app names | The apps in the user's config, in any number | Names were guesses |
| Settings › Display's 8 options | The 11 real rows in §11.2 | Some were guesses |
| Scoreboard always 1–11 PM | Hours that fit the day's games (§10.1) | Real days start and end at other times |

### 0.3 Defaults chosen in this spec

Jason can change any of these.

| Topic | Default |
|---|---|
| Old Float | Replaced in place. No switch to go back to the pill nav |
| Opening a shelf with the air mouse | Click, or 350 ms of rest on an icon. Just passing over doesn't open it |
| Sports hidden in Settings | The dock has 6 icons, is 172 px narrower and stays centred |
| Long shelves | See all holds up to 60 titles per shelf (F1) |
| Weather in fog | The cloudy sky |

---

## 1. What was checked in the code

| # | Fact | Where |
|---|---|---|
| C1 | The shell draws the backdrop, scrims, page, nav, video HUD, screensaver and startup layer. The nav is hidden on the three shared picker pages | `ui/float/shell.slint` |
| C2 | Float moves focus by tile **index** through hard-coded rects, with Float branches spread over `tv_nav.rs` | `float_tile_rects` `src/tv_nav.rs:3188`; `:4221`, `:4322`, `:4818`, `:5104`, `:5931`, `:6019` |
| C3 | Googlebook uses a cleaner way: each page publishes focus targets (**string id + rect**); one `handle_key`, `tile_rects` and `sync` serve all pages; hover sets the same id | `src/googlebook/mod.rs`; hooks at `src/tv_nav.rs:853`, `:3727`, `:5899` |
| C4 | Library shelves are capped twice: `SHELF_LIMIT` = 10 when fetching, and `shelf_cap()` = 6 for Float when showing | `src/orbit/library_rail.rs:29`, `src/controller.rs:1824`, `src/bridge/library.rs:151` |
| C5 | Hourly weather goes out 72 h, but `InfoState.hours` is cut to **8**. Other UIs loop over that list | `crates/widgets/src/weather.rs:107`, `src/bridge/info.rs:123` |
| C6 | Leaf data: `start_pct`, `minutes_per_pct`, `plugged_in_at`, `target_pct`, `stop_at`. The % stops at the target. No range in miles | `crates/core/src/models.rs:213`, `src/leaf.rs:87` |
| C7 | Eight weather skies are already bundled: clear, cloudy, rain, snow × day, night | `assets/cinematic/weather/`, `ui/cinematic/theme.slint:40` |
| C8 | `ScoreCard` has no start time. `ScoreboardGame` has `starts_at_utc`, `time_tbd`, `broadcasts`, `sport` and `league` | `ui/state.slint:1377`, `src/scoreboard_view.rs` |
| C9 | Competitions is a schedule of single games: `event_date` and one start time, no end, no score. 200 rows per page | `crates/events/src/format.rs:9`, `crates/events/src/lib.rs:18` |
| C10 | `SportsRowData` has `start-minute`, `day-heading`, teams, logos, `tv` and four links | `ui/state.slint:1265` |
| C11 | A focused collection can be loaded **without opening it**: `GnomeNav.preview-collection(key)` fills `CollectionPageState`. Googlebook already uses it | `src/callbacks.rs:741`, `src/googlebook/collections.rs:149` |
| C12 | Recent apps with "20 min ago" wording exist: `googlebook::apps::last_used()` | `src/googlebook/apps.rs:28` |
| C13 | The show page has extras but **no cast** in `ShowPageState` | `ui/state.slint:457` |
| C14 | "First hour with rain or snow ≥ 50 % before 6 AM" is already written for Orbit's Tonight | `build_tonight_rows`, `src/orbit/home.rs:48` |
| C15 | Googlebook's settings rows cover every section and are wired to their actions | `src/googlebook/settings.rs` |
| C16 | `Browse` already gives 10 random picks for All, letter counts, and `preview(index)` for the backdrop | `ui/state.slint:330` |
| C17 | `go_search()` pushes `Page::Search`, but Float's shell has **no search page**: the screen would be empty | `src/tv_nav.rs:259`, `ui/float/shell.slint` |
| C18 | Orbit and PS5 startups are drawn from a pure `frame(t)` function pushed by a timer; Float's uses Slint `animate` blocks | `src/orbit/intro_frame.rs`, `src/intro.rs` |

### 1.1 Find these first

Write the answers into this table and commit it with the first change. **Stop and report** if one breaks the design.

| # | Question | Answer |
|---|---|---|
| F1 | Can Float ask for 60 titles per shelf without changing the other UIs' shelves? Is the poster cache (`POSTER_CAP` = 300) still enough? | Yes for the fetch: `controller.rs` sets the limit, `shelf_cap()` the display. Continue watching is capped at 30 by Plex, movies and TV together. Full shelves can use about 250 of the 300 slots, so raise the cache with commit 5 |
| F2 | Does `plex.movie_detail(key)` also return cast for a **show** key? If not, what does the show's metadata call return under `Role`? | The parser isn't limited to movies and reads `Role`. **Still to check on the real server** |
| F3 | Which leagues does the Scoreboard table hold, and what is the most games one league has on one day? | Counted Dec 24, 2026: 12 leagues (MLB, men's college basketball, WNBA, college football, NFL, NHL, Premier League, EFL Championship, MLS, women's college soccer, NWSL, women's college volleyball), no NBA. Most on one day: 22, men's college basketball; 50 in all |
| F4 | Which entries does `Sports.choices` have today, and how many games do the next 8 days hold? (Does one 200-row page cover it?) | Counted Dec 24, 2026: All, Big 12 (all, football, men's basketball), EFL Championship, NFL, NHL, NWSL, Premier League, WNBA. 129 games in 8 days, so one page covers it. Test `sports_counts` counts again |
| F5 | Can the hero's playing position and length be read for Home, so the bar can show `58:39` and `1:45:00`? | Yes: `MediaItem.resume_ms` and `duration_ms` on the hero item |
| F6 | Can Home's hero open its Movie or Show page? See `GnomeNav.hero-page` and `googlebook::home` | Yes for Plex items: `hero-page` is `movie`, `show` or empty |
| F7 | Does Orbit's search page work if it is mounted in Float's shell, or does Float need its own? (C17) | Not needed: Float has no Search |

---

## 2. Shared pieces

### 2.1 Ground rules

- **Hover = focus** on everything. Click = OK.
- **Nothing scrolls sideways.** Lists scroll vertically; a partly visible row at the bottom fades out with `FloatTheme.fade` and is the hint that there is more.
- One focus ring at a time.
- **The dock is centred on every page.** Nothing else sits below y 842.
- No live blur, no 3D. Central Time everywhere.
- **No other UI changes.** New fields on shared structs must be filled for every UI but only drawn by Float. Never lengthen a list another UI loops over; add a new one.
- Don't run `cargo fmt` on the workspace, don't bump the version, don't run Cargo builds or tests: Jason runs them (`GEMINI.md`). `cargo check` with only `ui-float` is allowed, in its own memory-capped scope so it can't take VS Code down.
- You can't see the screen. Don't claim visual results; list what needs checking on the TV.

### 2.2 Tokens

Keep `FloatTheme`. Add:

| Token | Value | Used for |
|---|---|---|
| `dock` / `dock-border` | `#2A2E36F2` / `#FFFFFF2B` | Dock |
| `dock-icon` | `#474D59` | Icon tile at rest |
| `ring` | `#F2F4F7`, 4 px, with a 5 px gap | Focus on everything except the dock |
| `bubble` / `bubble-border` | `#14181FB8` / `#FFFFFF2B` | Time bubble |

The focused dock icon uses its own ring: 4 px gap, then 4 px `accent`. `Theme.accent` still changes the accent everywhere, dock ring included.

### 2.3 Focus model

Move Float to **Googlebook's pattern** (C3) instead of adding more index branches:

- `src/float/mod.rs` gets `sync`, `handle_key`, `tile_rects`, `wire` and a list of `Target { id, rect }`, with one file per page next to it.
- A new `FloatState` global in `ui/float/state.slint` carries `focus-id`, `activate(id)` and `hover(id)`, plus the dock state (§3).
- `tv_nav.rs` keeps three thin hooks, like Googlebook's. When the last page has moved, delete `float_tile_rects` and every Float branch listed in C2. In `bridge/library.rs`, Float then uses `focus_orbit_cell()` like Googlebook and leaves the index code in `on_library_focus_changed`.
- The shared pickers, video HUD, sleep warning and screensaver keep working the way they do now.

Ids used below: `dock:<section>`, `shelf:<n>`, and per-page ids such as `poster:3`.

### 2.4 Shared parts

| Part | Spec |
|---|---|
| Main button | Radius 33, h 66 on heroes, 64 on Library, 60 in strips. Primary = `accent` fill, `on-accent` text 22 / 700 with a play glyph. Others = `card` with a 1 px border, 20 / 600 |
| Segmented | Outer h 56, radius 30; inner h 46–48. Selected = `text` fill, `ink` text |
| Chip | h 46, radius 23, 17 / 700; the count in 16 / 600. Selected = `accent` |
| Back button | (110, 50) h 52, radius 26, 19 / 700, `‹ Library` |
| Poster | Radius 24. Title 17 / 800 at the bottom left over a dark fade, 2 lines at most. Progress bar 6 px, 14 px in from the sides, 14 px up. ✓ = 34 px `accent` disc, top right |
| Right panel | Top 50, height 786, radius 48, inner padding 25. `FloatPanel` |
| Panel row | Radius = half the height; `row` fill; the up-next row gets an `accent` border and a 30 % `accent` fill |

Text over a poster is new: the poster art often has its own title. Draw the title only when the poster image is **missing**. With a real poster, show just the bar and ✓.

### 2.5 Time bubble

One component, `FloatTimeBubble`, drawn by the shell on **every page except Home** (and not on the pickers).

- Right edge at x 1810, y 7, h 36, radius 18, padding 0 17, `bubble` fill, 1 px `bubble-border`.
- `5:05 PM` 22 / 700 `text`, then a 10 px gap, then `41°` 22 / 600 `#E3E7EC`.
- Uses the same clock and unit settings as Home (`12 / 24 h`, `°F / °C`). Without weather, only the time.
- It isn't focusable.
- Content starts at y 50, so the bubble never covers a control. It's close to the top edge: check that the TV doesn't crop it.

---

## 3. The dock (`FloatHome.png`, `FloatHome-dock-open.png`)

New `ui/float/dock.slint`. It replaces `nav.slint`.

### 3.1 Closed

| Part | Spec |
|---|---|
| Dock | (340, 862, 1240 × 178), radius 52, `dock` fill, 1 px `dock-border`, soft shadow |
| Items | 7, one every 172 px, first centre x 444: **Home · Apps · Information · Library · Collections · Sports · Settings** (the order of `nav.slint`) |
| Icon tile | 70 px, radius 28 % of its size, `dock-icon`, white line icon |
| Label | 18 / 700, always visible |
| Current page | 8 px white dot under the label |
| Icons | `icons.slint` has no home, trophy, stacked-cards or sliders icon. Add them from the paths in `FloatHome.dc.html` |

Without Sports: 6 items, dock 1068 wide, x 426, first centre x 530.

### 3.2 Focus

| State | Tile |
|---|---|
| Focused | 96 px, `text` fill, icon `#1B1E24`, accent ring |
| Next to it | 80 px |
| Others | 70 px |

Tiles grow **upward** from the same bottom line; labels don't move. Animate size 160 ms ease-out.

### 3.3 Open: the shelf

The dock grows upward from 178 px to 558 px (y 482) in 220 ms ease-out; the bottom edge doesn't move. The shelf fades in over the last 120 ms.

| Part | Spec |
|---|---|
| Header | (375, 511) section name 30 / 700. Right: `▲ to pick · OK for all` 18 / 500 `sub` |
| Tiles | From y 572: posters 173 × 210, radius 26, six across from x 375. Title 18 / 700 and meta 16 / 500 under each, one line, elided |
| Divider | 1 px `#FFFFFF1F` between the shelf and the icons |

| Section | Shelf | OK on a tile |
|---|---|---|
| **Home** | None: the dock stays closed | – |
| **Apps** | The 6 most recent apps, 130 px cards in the app's colour, name and "20 min ago" under each | Opens the app |
| **Information** | The next 6 hours (label, icon, temp, rain %), then tomorrow's high / low, then Leaf % and its line | Opens Information |
| **Library** | 5 continue-watching posters (`HomeState.up-next`), a thin line, then the **Just added** poster with a tag (`HomeState.just-added`; hidden when `!visible`) | Resumes it; Just added opens its page |
| **Collections** | The first 6 collections with something left to watch, posters | Opens that collection |
| **Sports** | Three cards: `3 live`, `5 later today`, `8 this week`. Counts only | Scoreboard, Scoreboard, Competitions |
| **Settings** | **Screensaver · Sleep timer · Dashboard UI · Quit tvdash** | Does it. Quit asks first |

- On a section's **main page**, that section has **no shelf**; its icon just grows. Sub-pages (Movie, Show, Browse all, one collection) do get the shelf. Settings always has its shelf.
- Moving between icons swaps the shelf content without closing the dock.
- An empty shelf shows one line in its place (`Nothing to continue`), and ▲ goes back to the page.
- The shelf covers the bottom of the page. It must **never** cover the hero's buttons or the time card on Home.

### 3.4 Remote

| From | Key | Goes to |
|---|---|---|
| Page | ▼ from the lowest row | Dock, on the current section |
| Dock icon | ◀ ▶ | Previous / next icon. Stops at the ends |
| Dock icon | ▲ | The shelf's first tile, or back to the page when there's no shelf |
| Dock icon | OK | Opens that page. On the current section's main page: back to the page. On one of its sub-pages: its main page |
| Shelf | ◀ ▶ | Between tiles |
| Shelf | ▲ | Back to the page, where focus was. The dock closes |
| Shelf | ▼ | Its icon |
| Shelf or icon | Back | Back to the page. The dock closes |

◀ ▶ on the dock **must not** switch pages any more. Today it does (`switch_tab`, `src/tv_nav.rs:5936`). Load shelf data after 120 ms of rest so that running along the dock doesn't fire requests.

Air mouse: the icon under the pointer grows at once. Its shelf opens on click or after 350 ms (§0.3); a second click opens the page. Moving off the dock for 400 ms closes it.

---

## 4. Home (`FloatHome.png`)

> **Changed 2026-12-29.** The time card, Up next row and focus below are replaced by [`home-update-build-spec.md`](home-update-build-spec.md). The hero stays as described here.

| Part | Spec |
|---|---|
| Backdrop | `whats-on.art`, with the shell's two scrims, as today |
| Kicker | (110, 110) 18 / 700, tracking 2.5, `accent`: `WHAT'S ON · PLEX`, as today |
| Title | (110, 148) 92 / 700, tracking −2.5, max width 980. `FitTitle`: shrink to 64, then wrap to 2 lines |
| Line | 22 / 400 |
| Progress | Bar 635 × 8 at x 175, times 18 / 600 either side (F5; without them the bar starts at x 110). Hidden when progress ≤ 0 |
| Buttons | y 370: **Resume** / **Play** · **From start** (only while it's playing, as today) · **Movie page** / **Show page** (F6; hidden for anything that isn't in Plex). Then `46 min left · ends 4:31 PM` 18 px |
| Up next | Label (110, 570) 16 / 700. 4 cards, 250 × 140, radius 26, every 270 px from x 110, y 606. Title 19 / 700, meta 16 |
| Time card | (1380, 60, 430 × 340), radius 44, padding 33. See below |

A 2-line title starts higher instead of pushing the buttons down: the buttons stay at y 370, clear of the open shelf (y 482). Up next never moves.

**Time card**, top to bottom:

| Line | Spec |
|---|---|
| Time | `3:45` 92 / 300 |
| Date | `PM · Wed, Dec 23 · 41°` 20 / 500 |
| Weather | `Cloudy · light rain after midnight` 18 / 400: the condition, then the first hour before 6 AM with rain or snow ≥ 50 % (C14). An active advisory replaces the second half |
| Divider | y 274 |
| Leaf | `Leaf 82%` 22 / 700, right: `85% by 12:10 AM` 18 / 600 `leaf`. Bar 364 × 26, radius 13, filled to `leaf-now`, with a 2 px mark at `leaf-target` |

| `leaf-state` | Leaf part |
|---|---|
| `charging` | As above |
| `done` | `Leaf 85%`, right: `Done` |
| `idle`, `offline`, `off` | Hidden with its divider; the card is 220 px high |

OK on the card opens Information.

**Focus:** Resume · From start · Movie / Show page · time card · Up next 0–3. ▶ from the last button goes to the card; ▼ from the card goes to the nearest Up next card; ▼ from Up next opens the dock. Default and Back: Resume.

**Nothing to show:** title `Nothing queued`, one button **Browse Library**, which opens Browse all.

Remove the quick panel: Search / Screensaver / Sleep icons, app tiles, Information tile and Just added tile.

---

## 5. Library

### 5.1 Landing (`FloatLibrary-movies.png`, `FloatLibrary-tv.png`)

| Part | Spec |
|---|---|
| Backdrop | The focused poster's art, full screen, changing 300 ms after focus settles, as today |
| Sub-tabs | y 50, h 52: **Movies** · **TV Series** · **Browse all**, then the green **Watching now · 2** pill (only when > 0) |
| Title | (110, 142) 76 / 700, max 860. Line 21 px, summary 20 px on at most 2 lines |
| Progress | 760 × 8. Hidden when not started |
| Buttons | h 64: **Resume** / **Play** · **From start** (only when part-watched) · **Movie page** / **Show page** · `1 h 15 m left · ends 5:41 PM` |
| Shelf chips | y 544, with counts. Movies: Continue watching · Recently added · Recently released. TV: Continue watching · Start watching · Recently released |
| Row | y 610: **9 posters** 152 × 226, every 172 px, then a **See all 24** card. With 10 titles or fewer: up to 10 posters and no See all |

- TV: the main button reads `Resume S2 E5`; the line says `13 of 19 episodes watched`; poster bars show **episodes watched**, not time.
- The hero grows down from y 142 and must end above y 530.

**Focus:** row ◀ ▶ · ▲ to the chips (▲ again to the hero buttons, ▲ again to the sub-tabs) · ▼ to the dock. Focusing a chip switches the shelf. OK on a poster opens its Movie or Show page; the Play key resumes it. Default: the first poster. Back: row → sub-tabs → Home.

### 5.2 See all (`FloatLibrary-see-all.png`)

The same page in a second state, not a new page.

- The backdrop shrinks to a strip at the top; the rest is `bg`.
- Sub-tabs stay. The chips move to the right on the same line (y 53).
- Focused title 46 / 700 at (110, 133), line at y 192. Buttons h 60, right-aligned to x 1810.
- Posters 152 × 228, **10 across**, every 172 px; rows every 248 px from y 252. Vertical scroll, one row at a time.
- **Back** returns to the single row, on the poster you were on (or See all if it isn't one of the nine).

### 5.3 Browse all (`FloatBrowse-all.png`, `FloatBrowse-letter.png`)

| Part | Spec |
|---|---|
| Header | **‹ Library**, `Browse all` 28 / 700, and a **Movies \| TV Series** switch ending at x 1622. No Library sub-tabs here |
| Focused title | The letter 84 / 800 `accent` at (110, 132), title 40 / 700, line 19 px. Buttons h 60, right-aligned to x 1622: **Play** / **Resume** · **Movie page** |
| **All** | 10 random picks, new each visit: 2 rows of 5, every 170 px, with the focused title's art open to the right |
| **A letter** | 9 across, every 170 px; rows every 248 px from y 252; vertical scroll. Line reads `1999 · 7 of 27` |
| A–Z bar | (1746, 50, 64 × 790), radius 32: All, #, A–Z, 18 px, every 27.4 px. The current letter in `accent` |
| Bubble | 84 px `accent` disc left of the bar with the letter at 36 / 800, only while the bar has focus or the pointer is on it |

- Letters with no titles are dimmed and skipped by the remote.
- On the bar, ▲ ▼ moves the letter; the posters load after 250 ms of rest or on OK. Dragging with the air mouse works the same.
- ◀ from the bar goes to the posters; ▶ from the last column goes to the bar.
- Default: the first poster. Back: posters → Library.

---

## 6. Movie and Show pages

### 6.1 Movie (`FloatMovie.png`)

| Part | Spec |
|---|---|
| Back | `‹ Library`, or `‹ Collections` / `‹ Home` when opened from there |
| Hero | Title (110, 170) 84 / 700, max 900, 2 lines. Line 21, summary 20 on at most 3 lines, bar 780 × 8 |
| Buttons | h 66: **Resume** · **From start** · **Trailer** (only if `has-trailer`) · `43 m left · ends 5:30 PM` |
| Collection | (110, 698) h 104, radius 36: 4 small posters 50 × 76, `The Hunger Games collection ›` 20 / 700, `2 of 5 watched` 17. Hidden when `!in-collection`. The app has one collection poster today; the other three need the collection's first items. If that costs another request, show one |
| Panel | (1290, 50, 520 × 786). Segmented **Cast & crew \| Trailers & extras** at y 75; rows 78 high every 88 px from y 149 |
| Cast row | 60 px photo or initials, name 20 / 700, role 17. Crew first, then cast. OK does nothing: Search is gone |
| Extra row | 16 : 9 thumb, title, `Trailer · 2 m`. OK plays it |

**Focus:** hero buttons ◀ ▶, ▶ from the last goes to the panel; ◀ from the panel goes back. ▲ from the panel's first row goes to its tabs. ▼ from the buttons goes to the collection button, then the dock. Default: Resume. No extras → no tabs, just `Cast & crew`.

### 6.2 Show (`FloatShow.png`)

| Part | Spec |
|---|---|
| Hero | Title (110, 230) 110 / 700, max 700 (`FitTitle`, down to 64, then 2 lines). `2011 · TV-14 · 6 seasons · 53 of 123 episodes watched`. Summary on at most 3 lines. Then `S3 E10 · Eyes of the Beholder` 20 / 700, bar 620 × 8 |
| Buttons | **Resume S3 E10** · **From start** · `26 m left`. The trailer is in Extras |
| Panel | (910, 50, 900 × 786) |
| Tabs | Segmented 850 wide: **Episodes · Cast & crew · Extras**. A tab with nothing in it is hidden (F2 decides Cast & crew) |
| Seasons | x 935, 210 × 86, radius 30, every 96 px from y 151. `Season 3` 20 / 700; `9 of 22`, `Watched` or `22 episodes` 16. 7 visible, then it scrolls vertically. Specials last |
| Episodes | x 1165, 620 × 100, radius 34, every 110 px from y 151. Thumb 142 × 80, `10 · Eyes of the Beholder` 19 / 700, `26 min left` / `43 min` / `Watched` 17, ✓ when watched, bar on the thumb when part-watched |

- The list opens with the **previous episode on top** and the up-next episode highlighted under it.
- Focusing a season loads it after 250 ms. Hovering only highlights it; a click loads it.
- Episodes stay in order. Must work for Grimm (6 × 22) and for a 20-season show.

**Focus:** hero ▶ → the up-next episode. Episodes ◀ → seasons, ◀ again → hero. ▲ from the first row → tabs. OK on an episode plays it (resumes if part-watched). Default: Resume.

---

## 7. Collections

### 7.1 All collections (`FloatCollections.png`)

| Part | Spec |
|---|---|
| Header | (110, 57) `Collections` 28 / 700, `24 · A–Z` 18 |
| Grid | 5 across, 200 × 300 every 222 px; rows every 336 px from y 138; 2 rows visible, vertical scroll. A thin lighter strip above each poster hints at a stack. Name, `5 movies` and a bar for how many are watched |
| Panel | (1250, 50, 560 × 786), the focused collection: name 34 / 700, `5 movies · 1979–2024 · 2 watched`, **Play next** · **Open collection**, then its movies: poster, title 19 / 700, year, ✓. The next unwatched one is highlighted and says `Up next` |
| Backdrop | Art of the focused collection's next movie, under the scrims |

- Sorted A–Z. This list only, not the shared `Library.collections` order.
- Load the panel with `preview-collection` (C11) after 250 ms of rest. Keep the old content until the new one is ready.
- More movies than fit: open the list on the next unwatched one; it scrolls when focused.

**Focus:** grid; ▶ from the last column → Play next; ◀ from the panel → the poster you came from. OK on a poster opens the collection. OK on a movie row opens its Movie page.

### 7.2 One collection (`FloatCollection.png`)

| Part | Spec |
|---|---|
| Header | **‹ Collections**, name 28 / 700, `3 of 25 watched`, then **Order: Release date** and **Hide watched**, ending at x 1218 |
| Decades | y 122, chips with counts: `1960s 6`. Only for release order and 2 or more decades. More than fit in 1108 px → a second line, and the posters start 56 px lower |
| Posters | 6 across, 168 × 252 every 188 px; rows every 274 px from y 196. The year shows under each poster's title, always, on a dark fade |
| Panel | (1250, 50, 560 × 786): poster 180 × 270, `Up next` / `Watched`, title 38 / 700, line, **Play** / **Resume** · **Movie page**, summary, `Starring`, `In this collection 4 of 25` |

- Picking a decade **scrolls** to its first movie. It doesn't filter. The current decade follows the scroll.
- Order cycles Release date → A–Z → Collection order (`set-order`). Hide watched is `set-hide-watched`.
- Opens on the **first unwatched** movie.
- The panel's summary and stars come from `MoviePageState`, loaded for the focused movie after 250 ms, the way Googlebook does it (`src/googlebook/collections.rs`).

**Focus:** posters; ▲ → decades → header; ▶ from the last column → the panel's buttons. OK on a poster opens its Movie page; the Play key plays it.

---

## 8. Apps (`FloatApps.png`)

| Part | Spec |
|---|---|
| Labels | `Last used` (110, 58) 22 / 700. Right: `Full screen in Brave · F12 or the pill comes back` 18 (use the configured browser's name) |
| Last used | 4 cards, 407 × 370 every 431 px from (110, 106), radius 48, in the app's colour. Its logo large at the top; name 38 / 800 and `20 min ago` 19 / 600 at the bottom left |
| Everything else | Label (110, 520). 8 across, 170 px tiles, radius 44, every 214 px from x 125, y 572; name 19 / 700 and last used 17 under each. A–Z |
| Background | A soft wash of the focused app's colour over `bg`, 300 ms fade. Near-white and near-black apps use the default `bg` |

- More than 8 others: rows scroll vertically; the Last used row scrolls away with them.
- Fewer than 4 apps with history: show only those, and start `Everything else` right after with the rest. No history at all: only the A–Z grid, starting at y 106.
- Apps never used show no time line.
- Use the real logos (`AppTile.logo`), not the initials in the picture.

**Focus:** a plain grid. Default: the first card.

---

## 9. Information (`FloatInformation.png`)

| Part | Spec |
|---|---|
| Sky | `assets/cinematic/weather/`: clear, cloudy, rain or snow × day or night (C7). `storm` → rain; `fog`, `partly`, `cloud` → cloudy. Dark scrim so white text stays readable. Needs a new `is-day` value |
| Now | `41°` 230 / 200 at (110, 70); condition 44 / 700 at (439, 76); two lines 21 px: feels · wind · humidity, then today's range · place |
| Advisory | Pill (439, 226) h 56, `warn` fill, `Dense Fog Advisory` 700 + `until 9 AM Thursday` 600. OK opens the shared warning details. Hidden when there's none |
| Next 5 days | Top right, one every 114 px from x 1250, starting **tomorrow**: day, icon, high 26 / 700, low 20 / 600 |
| Timeline card | (110, 344, 1700 × 492), radius 48. **15 points: now + 14 hours**, one every 112 px from x 170 |

Inside the card:

| Layer | Spec |
|---|---|
| Temperature | A smooth `warn`-coloured line between y 405 and 525, 6 px, a white dot at now, each hour's temperature 24 / 700 above it. Scale to the 15 hours' own min and max; use at least a 10° range so a flat night doesn't look dramatic |
| Rain | Blue bars, bottom at y 616, up to 60 px high, 60 wide, `60%` above. Hidden under 20 %. The bars must not touch the temperature line |
| Hours | y 646, 18 px |
| Leaf | Track y 692, h 58, radius 29, on the **same time axis**: `leaf` at 50 % from now to `stop_at`, a pill at the left end with `Leaf 82%`, a mark at `stop_at` with `85% · 12:10 AM` under it |

| `leaf-state` | Timeline |
|---|---|
| `charging` | As above. `stop_at` after the last hour → fill the track and put the label at the right end with an arrow |
| `done` | Full pill `Leaf 85% · Done` at the left; the rest is an empty track |
| `offline` | An empty track with `leaf-warning` |
| `idle`, `off` | No Leaf layer; the temperature and rain layers use the whole card height |

**New data:** `FloatInfoState` with `is-day: bool`, `points: [{ label, temp, temp-value: float, glyph, precip }]` (15) and `leaf-stop-frac: float` (0–1 along the axis; > 1 = past the end). Fill it in `src/bridge/info.rs`. Leave `InfoState.hours` at 8 (C5). Build the curve path in Rust: `temp_path(points, w, h) -> String`.

**Focus:** advisory (if any) · **Leaf** (OK = `check-leaf`). With neither, focus starts on the dock.

---

## 10. Sports

Shared by both tabs: segmented **Scoreboard \| Competitions** at (110, 50); filter chips right-aligned to x 1810 on the same line; the selected item large at y 140–230; the guide card at (110, 270, 1700 × 566), radius 48, with row labels at x 143 and the time axis from **x 296 to 1794**. Background: `bg` with two soft floodlight glows.

Too many chips for one line: the last chip is **More ›** and opens a list. Don't scroll sideways.

### 10.1 Scoreboard (`FloatScoreboard.png`)

**Selected game (above the guide):** away logo 88, name 38 / 700, score 84; mirrored for home. The winner's or leader's score in 800, the other in 500. Centre: `● Live · Q2 3:05` 28 / 700, then `NBA · ESPN` 19. Upcoming: no scores, the start time in the centre. OK opens `game-url`.

**Hours.** Pure function with tests, in `src/float/guide.rs`:

- `first` = the hour of the first start; `last` = the hour the last game ends, rounded up.
- Show at least 11 hours. A longer day is **squeezed to fit**: `px_per_hour = 1498 / hours`. Never less than 84 px (17 h 50 m).
- If the day is still longer, drop hours from the start and show `2 earlier` as a small chip at the left end of that row; OK on it selects those games one after the other in the header.

**Blocks:** from start time, as wide as the sport's usual length, minus 6 px, and at least 190 px. 114 high, radius 34, every 124 px from y 333. Line 1: logos 40, scores 20 / 800; line 2: status and channel 17.

| Sport | Hours |
|---|---|
| Football (NFL, college) | 3.5 |
| Baseball | 3 |
| NBA, NHL | 2.5 |
| College basketball, WNBA, soccer, anything else | 2 |

A game that runs over stretches to the now line, until something else starts in that lane.

| State | Fill |
|---|---|
| Live | `#5B2B33` |
| Upcoming | `#33425F` |
| Final | `#3E434D` |
| Postponed, cancelled | Final's fill, `sub` text, the word instead of a score |

**Now line:** 3 px `live` with a dot on top, today only, drawn **behind** the blocks.

**Lanes.** Most NBA nights have several games at the same time, so a league needs more than one lane:

- Place games by start time in the first free lane of their league. Use the **drawn** width (after the 190 px minimum), so blocks never overlap.
- **All leagues:** at most 2 lanes per league. If more are needed, the second lane ends in a `+6 more` block; OK on it picks that league's chip.
- **One league:** all its lanes, 4 visible, vertical scroll.
- **One league needing more than 6 lanes** (college Saturdays): show a **plain list** instead of the guide: rows 74 high with time, teams, score, status, channel; live first, then upcoming, then final.
- Leagues with a live game come first, then by first start time. Vertical scroll for more than 4 lanes in total.
- `time-tbd` games sit at the right end of their league as `TBD`.

**New data:** `ScoreCard` has no start time (C8). Don't add layout fields to it; build `FloatGuide` rows in Rust from `ScoreboardGame`: `{ event-id, league, x, w, lane, state, line2, … }`.

**Focus:** ◀ ▶ previous / next game by start time in the league; ▲ ▼ the game nearest in time in the lane above / below; ▲ from the top lane → chips. Default: the first live game, else the next one, else the last final. A refresh keeps the focused `event-id`.

**Other days:** the date stepper from today's Float (‹ Today › and ↻) goes on the header line, right of the segmented switch.

| State | What shows |
|---|---|
| No games | `empty-message` in the card, and a button to the next day with games if known |
| Loading, error, stale | Keep the last data; `Scoreboard.fresh` small at the bottom right of the card, `warn` when stale |

### 10.2 Competitions (`FloatCompetitions.png`)

The same guide with **days** instead of hours. The rows and chips come from the real schedule (`Sports.choices`), not from the picture's sample types.

| Part | Spec |
|---|---|
| Axis | 8 days from today, 188 px each from x 296. `Today`, then `Thu 24` |
| Rows | One per schedule (Premier League, Men's College Basketball, NHL …) with a game in the 8 days, by next game. 90 high, every 98 px from y 333; 5 visible, vertical scroll |
| Block, one game | Both logos 34, or the matchup elided, and `7:00 PM · ESPN` |
| Block, several games that day | `4 games` 19 / 700, `from 11:00 AM` 17 |
| Colour | One muted colour per row from a fixed set of 6, reused in order. Never `live` red |
| Selected | Row name as a tag; matchup 46 / 700; `Sat 26 · 7:00 PM · venue` 20; right: channel. Then **Stream · Live stats · Audio · Details**, only those with a URL |
| Now line | Today's column, at the time of day |

- OK on a one-game block moves to its link buttons. OK on `4 games` replaces the guide with that day's list (rows 74 high); Back returns to the block.
- Default: the first block from today on.
- The shared query stops at today + 3 (`UPCOMING_FROM_WHERE`, `crates/events/src/lib.rs`). Give `fetch_page` a day count that only Float raises to 7. If one 200-row page doesn't cover it (F4), request the next pages, 4 at most.
- Block width is `188 × days − 6`, with `days` = 1 for now. If the schedule ever gets events that last several days, only this number changes.

---

## 11. Settings (`FloatSettings.png`)

### 11.1 Layout

| Part | Spec |
|---|---|
| Title | (110, 62) 28 / 700 |
| Icon row | 8 sections, one every 214 px, first centre x 210, bottom line of the tiles at y 252, name 19 / 700 at y 267. Focused 124 px, next to it 104, others 94; radius 27 % |
| Colours | Display `#3568D4` · Accounts `#27804F` · Streaming sites `#B3601C` · Sports & Ticker `#B13A30` · Server `#6748C4` · Diagnostics `#1D7577` · What's new `#5B6473` · Quit `#A32C38` |
| Options | Card (110, 326, 1700 × 510). Rows 814 × 102, radius 36, **two columns** (x 139 and 967), every 116 px from y 355. 4 rows visible, vertical scroll |
| Option row | Name 20 / 700, hint 16, right: the value with `›`, a switch (72 × 42), or a button |

When focus is in the options, the section's icon stays at 124 px without a ring.

### 11.2 Content

Use the rows and actions Googlebook already has (C15). Move the row building out of `src/googlebook/settings.rs` into a shared file both can call, **without changing Googlebook**.

| Section | Rows |
|---|---|
| Display | Dashboard UI · Accent · Time format · Weather (place, units) · Screensaver · Preview screensaver · Startup animation · Preview startup animation · Display layout · Sleep warning · Clear recent apps |
| Accounts | One per account, with its status and buttons. Text entry as today |
| Streaming sites | Add · one per site: Edit, Hide / Show, ↑ ↓ |
| Sports & Ticker | Show Sports in the dock · the shared ticker settings |
| Server | Name and status, Scan all · one row per library · streams with Stop · activity. Streams and activity use the full width |
| Diagnostics | Run setup again · services · files, full width |
| What's new | Release notes, full width, one block per version |
| Quit tvdash | No options. OK opens the existing `quit_dialog.slint` with **Cancel** focused |

Float's settings offer an accent colour today (`Theme`, "Accent colour in Float"). Keep it.

**Focus:** the icon row ◀ ▶ (options change after 200 ms); ▼ or OK → the first option; ▲ from the first option row → the icon. Back: options → icon row → Home. Default: Display.

---

## 12. Startup (`FloatStart-frames.png`, `FloatStart`)

One dark panel fills the screen with the wordmark, folds down into the dock, then the icons drop in, bounce, ripple once and lose their colour as Home arrives. The canvas board plays it on a loop.

Replace the "tab parade". Write it like Orbit's (C18): a pure `frame(logo_ms, reveal_ms) -> Frame` in `src/float/intro_frame.rs`, pushed by the timer in `src/intro.rs` into a `FloatIntro` global. `logo_len` = **2000 ms**, `reveal_len` = **3700 ms**.

**Logo** (from 0 ms), full-screen panel `#2A2E36`:

| ms | What |
|---|---|
| 160 → 640 | `tvdash` 700, centred, fades in and rises 24 px |
| 560 → 1840 | Loading bar under it: 34 % at 1040, 71 % at 1440, 100 % at 1840 |

**Hold:** if Home's data isn't ready, the bar waits at 94 % and finishes in 200 ms once it is. The fold never starts before that. `max_hold_secs` works as today.

**Reveal** (times from its start):

| ms | What | Easing |
|---|---|---|
| 0 → 80 | Loading bar fades out | linear |
| 0 → 1200 | Panel goes from (0, 0, 1920 × 1080), radius 0, to the closed dock's rect, radius 52 | `(.6, 0, .15, 1)` |
| 0 → 1120 | Word shrinks to 36 %, moving with the panel; fades out from 800 | same |
| 0 → 1840 | Home's artwork behind it goes from 114 % to 100 % | `(.3, 0, .15, 1)` |
| 1200 | The real dock takes over from the panel. Same rect, so nobody sees it | – |
| 1160 + 90·i | Icon `i` falls from 620 px above, coloured; lands 400 ms later | `(.5, 0, .9, .6)` |
| +400 → +560 → +720 | It bounces up 34 px and lands again | out, in |
| +1080 → +1320 → +1640 | Ripple: to 124 % and 14 px up, then back | out, in-out |
| +1400 → +1960 | Its colour fades to `dock-icon` | ease |
| 2000 → 3120 | Hero fades in, rising 50 px | `(.2, .7, .2, 1)` |
| 2320 → 3440 | Up next rises 60 px; the time card slides in 50 px from the right | same |

"+" times count from that icon's own start. Icon colours, in dock order: `#3568D4`, `#27804F`, `#1D7577`, `#B3601C`, `#6748C4`, `#B13A30`, `#5B6473`.

- The dock and Home read their offsets from `FloatIntro`; they aren't drawn twice.
- Any key skips to the finished Home, as today. With the startup animation off, Home is there at once.
- With 6 icons, the same timing without the Sports one.
- **No backdrop art yet:** the panel folds away over plain `bg`.
- Tests: `frame` at the end equals the resting state exactly (panel rect = dock rect, offsets 0, scales 1, colours gone); the fold never starts while holding; the bar never goes backwards.

---

## 13. Other places Float shows up

- `ui/shared/dashboard_picker.slint:347` and `ui/setup/look.slint:49`: redraw the small Float preview with the dock and time card instead of the pill nav and quick panel.
- `crates/core/src/config.rs:229`, `:242`, `:288`: `sub` → `Dock · shelves · big artwork`; `description` → `Graphite panels and an icon dock that opens upward into what's inside each section.`; `label` to match.
- `ui/stubs/float.slint` and `ui/app.slint`: export and stub the new globals so builds without `ui-float` compile.
- `docs/status.md`, `CHANGELOG.md`: note the change under *Unreleased*.
- Delete once unused: `nav.slint`, `now_bar.slint`, `chip.slint`, `row.slint` and `index_bar.slint`, if nothing in Float draws them any more.

## 14. Files

| File | Change |
|---|---|
| `src/float/mod.rs` | Targets, `sync`, `handle_key`, `tile_rects`, `wire` (§2.3) |
| `src/float/{dock,home,library,browse,movie,show,collections,apps,info,sports,settings}.rs` | One per page |
| `src/float/guide.rs` | Hours, widths, lanes. Pure, with tests (§10) |
| `src/float/intro_frame.rs` | Startup frames. Pure, with tests (§12) |
| `src/tv_nav.rs` | Three hooks in, old Float code out |
| `src/intro.rs` | Float's timings and frame pushing |
| `src/bridge/info.rs`, `src/bridge/library.rs`, `src/controller.rs` | Timeline data; shelf size per UI |
| `ui/float/state.slint`, `dock.slint`, `time_bubble.slint`, `buttons.slint` | New |
| `ui/float/*.slint` | Every page, the shell and the intro, rewritten |
| `ui/icons.slint` | `home`, `trophy`, `stack`, `sliders` |

## 15. Commits, in order

1. `Float dock: answers to the open questions`
2. `Float: remove Search, open the UI picker from Settings`
3. `Float: icon dock with magnify and shelves; time bubble on every page` (focus by id starts with the dock; each page moves over in its own commit)
4. `Float Home: hero, Up next, one time card`
5. `Library shelves can be longer for Float`
6. `Float Library: backdrop landing, See all, Browse all`
7. `Float Movie and Show pages`
8. `Float Collections and collection page`
9. `Float Apps and Information`
10. `Float Sports: guide for Scoreboard and Competitions`
11. `Float Settings: icon row and two columns`
12. `Float startup: the panel folds into the dock`
13. `Float: remove the old nav and unused parts; picker previews`

After commit 3, stop and let Jason try the dock on the TV before building the pages on top of it.

## 16. Checks for Jason to run

```bash
# One at a time. The scope keeps a build that runs out of memory from closing VS Code.
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo test -j 1 -p tvdash-core

systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo test -j 1 -p tvdash --no-default-features --features ui-float -- --test-threads=1

systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo run -j 1 -p tvdash --no-default-features --features ui-float -- --windowed --layout tv
```

After the last commit, also build once **without** Float (`--features ui-orbit`) to check the stub, and once with default features.

**Tests to write**

- Dock: item centres and widths with 6 and 7 icons; the dock is centred in both; every shelf tile lies inside the open dock.
- Every page: no target below y 842 except the dock's; no two targets overlap; every target can be reached from the default one with the arrow keys; Back always ends at Home.
- Guide hours: a 1–11 PM day → 11 hours, 136 px each; an 11 AM–midnight day is squeezed; an 18-hour day drops its first hours.
- Lanes: 5 games at 7 PM → 2 lanes and `+4 more` in All, 5 lanes for one league; 7 at once → the list; 0 games → no row.
- `temp_path` with equal temperatures (no divide by zero) and with below-zero values.
- `leaf-stop-frac` before now, inside and past the axis.

## 17. Done when

- [ ] The dock is centred on every page, with 6 and with 7 icons.
- [ ] ◀ ▶ on the dock moves between icons **without** changing the page.
- [ ] The open shelf never covers Home's buttons or the time card.
- [ ] Passing the pointer across the dock doesn't open shelves; resting or clicking does.
- [ ] Screensaver, Sleep timer, Dashboard UI and Quit work from the Settings shelf, also on the Settings page.
- [ ] Nothing in Float opens Search.
- [ ] Settings › Dashboard UI opens the picker page, by remote and by mouse.
- [ ] Time and temperature are on every page, not cut off by the TV and not covering anything.
- [ ] Home has no app tiles or quick icons, and no sports except the live games card.
- [ ] Leaf shows the 85 % time, never "full" or miles. It disappears cleanly when unplugged, on Home and Information.
- [ ] See all keeps your place going in and coming back.
- [ ] The Show page works for Grimm (6 × 22), a 20-season show, one season, and Specials.
- [ ] Hide watched, the three orders and the decade buttons work for James Bond and for a collection of 200+.
- [ ] The guide works on a full NBA night, a college Saturday, a day with morning soccer, and a day with nothing.
- [ ] A score refresh never moves focus.
- [ ] Every setting that Float has today is still there.
- [ ] Startup ends exactly on Home with no jump, also when Plex is slow and when a key is pressed halfway.
- [ ] Everything works by remote alone, by air mouse alone and by gamepad, at 1080p and 4K.
- [ ] Nothing scrolls sideways.
- [ ] The other UIs look and behave as before.

## Change log

| Date | Change |
|---|---|
| 2026-12-23 | First version, from the boards chosen on the Float dock canvas |
| 2026-12-23 | Jason's answers: no Search, no `···`, UI picker page, dock behaviour on sub-pages, 8 days of Competitions. §1.1 filled in |
| 2026-12-29 | Home: smaller time card, live games card, Just added. See [`home-update-build-spec.md`](home-update-build-spec.md) |
