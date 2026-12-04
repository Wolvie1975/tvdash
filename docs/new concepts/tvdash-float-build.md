# tvdash — Float Dashboard UI — Build spec (rev. 2026-12-03)

This spec applies to **TV-only** tvdash. It adds a fifth Dashboard UI, **Float** (`float`), inspired by Samsung One UI 9: graphite background, rounded cards, a right-hand **Quick panel**, a compact frosted **pill nav at the bottom**, Now Bar capsules and One UI index bars. It sits next to **Classic**, **PS5**, **Orbit** (and **Blades**, which is off in default builds).

**Design canvas:** https://claude.ai/artifact/7TFUvQwFXoVHZbG36u5FvD, page **Float · One UI 9-inspired (Dec 3)**. Each screen has one approved board.

| Board | Section |
|---|---|
| Home · C · Quick panel | §3 Home |
| Apps · 3 · List panel | §4 Apps |
| Information · 3 · Widget columns | §5 Information |
| Library · 1 · Grid + detail panel (Movies) · Library · TV Series | §6 Library |
| Browse all · 2 · Contacts-style index | §6.3 Browse all |
| Show page · 2 · Season index | §6.4 Show page |
| Movie page · 1 · Hero + panel | §6.5 Movie page |
| Collections · 2 · Albums | §7.1 Collections landing |
| Collection page · 1 · Open album | §7.2 Collection page |
| Scoreboard · 2 · Now Bar (with Scoreboard 1's score rows) | §8.2 Scoreboard |
| Competitions · 1 · Now Bar + rows | §8.3 Competitions |
| Settings · 1 · Two-pane · Settings · Quit tvdash | §9 Settings |
| Startup · Now Bar → nav | §10 Startup animation |

All sizes are in **1920 × 1080 design units**, scaled by `TvUi.u`. The safe area is **110 px** left and right. Titles, teams, opponents and counts on the canvas are sample data.

---

## 0. Decisions and rules (apply to every screen)

- **Option, not replacement.** `dashboard_ui = "float"` sits beside `classic`, `blades`, `ps5` and `orbit`. Classic stays the default.
- **Parity.** Features, links and tiles stay **close to 1:1** with the other UIs. Float binds the **same globals** (`HomeState`, `AppsPage`, `InfoState`, `Library`, `LibraryLanding`, `ShowPageState`, `MoviePageState`, `CollectionPageState`, `Scoreboard`, `Sports`, `Watch`, `SleepState`, `Display` …), fed by the same Rust. **Nothing is computed per UI.**
- **Hover = focus.** Anything the air mouse can hover gets the **same hover colour effect as remote focus**: the focus ring plus the focused fill. Hover moves focus, and click = OK. This covers every button, pill, chip, tile, row, card, capsule and index-bar item.
- **Vertical scrolling only.** Long lists scroll ↑ ↓, and nothing scrolls sideways. Fixed rows (Up next cards, the Now Bar capsules, the Cast & crew switch) hold a fixed number of slots.
- **Bottom nav is centred on the full screen on every page.** Pages with a right panel keep the panel at **top 50, height 910** so it ends above the nav.
- **One focus ring at a time**, drawn as a sibling **behind** the element (see the PS5 spec, §1.3 note).
- **No Shuffle, no Star.** Sports uses read-only **★ Following** (`tvdash-follows-replace-star.md`).
- **No live blur, no 3D** (Slint 1.18). "Frosted" = a semi-opaque fill (`frost`, `panel`, §1.1) over a **pre-blurred copy of the backdrop** (§1.5). Rust blurs each backdrop image **once**, caches the blurred copy next to the sharp one, and the frosted surfaces (Quick panel, nav pill, capsules, chips) clip that copy to their own shape. Nothing is blurred per frame.
- **Not v2.** Float is a dashboard UI, not part of the Leaf / Multiview 2.0 work.

---

## 1. Shared foundation

### 1.1 Tokens (`ui/float/theme.slint`, `export global FloatTheme`)

| Token | Value | Use |
|---|---|---|
| `bg` | `#24272E` (graphite) | Behind everything; scrims and the focus-ring gap are built from it |
| `card` | `#33373F` + 1 px `#FFFFFF14` | Solid cards (Information widgets, focused rows) |
| `frost` | `#2E323A` at 90% (`E6`) + 1 px `#FFFFFF1F` | Nav pill, chips, capsules' secondary surfaces, Settings cards |
| `panel` | `#2A2E36` at 92% (`EB`) + 1 px `#FFFFFF1F`, shadow `0 30 80 #00000088` | The right Quick panel |
| `row` | `#FFFFFF0A` | List rows |
| `row-alt` | `#FFFFFF0F` | Detail rows inside panels |
| `nowbar` | `#101216` + 1 px `#FFFFFF1A` | Now Bar capsules |
| `text` / `sub` / `muted` | `#F2F4F7` / `#C3C9D2` / `#A9B0BA` | Text (`#9CA3AE` for the smallest hints) |
| `accent` | `Theme.accent` (Float default **Galaxy blue `#6AA8FF`**, ink on accent `#10141A`) | Primary buttons, progress, selected tile, kickers |
| `live` | `#FF6B6B` (text on dark `#FF8A8A`) | Live dots, LIVE labels, Quit |
| `leaf` | `#7EE0B0` | Leaf charge |
| `warn` | `#F5C56B` | NWS advisory, Done state |
| `track` | `#FFFFFF2E` | Progress tracks |
| `focus` | ring 4 px `text`, **5 px gap** in the surface colour behind; large items add shadow `0 20 50 #000000AA` | Focus and hover |
| `fade` | surface → transparent over 140–220 px | Bottom of every scrolling list |
| `scrim-left` / `scrim-bottom` | `bg` F2 → 99 40% → 33 62% → 0 75% / `bg` → CC 22% → 0 50% | Text over backdrops |

**Radii:** pills, chips and rows use radius = ½ height. Cards 28–44. Panel 48. Posters 30. Dialog 56. **No square corners.**

**Font:** **Manrope** 300 / 400 / 500 / 600 / 700 / 800 (OFL; bundle the `.ttf`s). Use tabular numerals for clocks, scores, times and progress times.

### 1.2 Type scale

| Role | Size / weight |
|---|---|
| Hero title | 84–92 / 700, −2.5 tracking (Movie 80, Library panel 40–44) |
| Clock | 76 (panel) – 150 (Information Now) / 300 |
| Section title | 48–72 / 700 (Settings 40–48, Apps app name 104) |
| Kicker | 15–18 / 700 uppercase, 2–2.5 tracking, `accent` |
| Section label | 14–16 / 700 uppercase, 2 tracking, `muted` |
| Nav tab | 19 / 500 (active 700, `text` fill, ink `#1B1E24`) |
| Row title | 17–21 / 700 |
| Meta | 14–17 `sub` / `muted` |
| Summary | 17–21, line-height 1.5, `sub`, **fixed line count** per screen |

### 1.3 Shell (`ui/float/shell.slint`)

`FloatShell` owns the backdrop, the bottom nav and the page area. Pages switch on `TvUi.screen` / `TvUi.active-tab`, as in the other shells.

| Element | Spec |
|---|---|
| **Pill nav** | **Bottom, centred on the screen**, bottom 30–34, padding 6, gap 4, `frost` capsule + shadow `0 16 40 #00000066`. Tabs h54–56, padding 0 20–22: **Home · Apps · Information · Library · Collections · Sports · Settings** (Sports hidden when `SportsAlertsSettings.tab-visible` is off). Active = `text` fill / dark ink. Sub-pages keep the parent tab active |
| **Quick panel** (pages that have one) | x 1250, y 50, 590 × 910, `panel`, radius 48, padding 24–34 |
| Back pill | Sub-pages: `‹ Library` / `‹ Collections` at x 110, y 44–50, h48–52, `frost` |
| Clock | Lives in the Home Quick panel (76 / 300 + `PM · Thu, Dec 3 · 28°F`). Other pages don't repeat it unless their board shows it |
| Quick actions | Home: **Search · Screensaver · Sleep timer** as 56 px round buttons in the Quick panel header |
| Focus | **↓ from a page's bottom row goes to the nav**; in the nav, ← → moves between tabs (switch immediately), **↑ goes to the page's default focus**. Back from a tab page → Home; from Home → the nav's Home tab |

### 1.4 Components (`ui/float/*.slint`)

| Component | Spec |
|---|---|
| `FloatPill` | h40–70 pill. Primary = `accent` fill / dark ink 700 (with ▶ when it plays). Secondary = `#FFFFFF14` fill or 1 px `#FFFFFF2E` outline on `frost` |
| `FloatChip` | h44–52 filter chip: selected = `text` fill / dark ink; others `frost`. Optional count at 70% opacity, optional red live dot |
| `FloatSegmented` | Two-or-more segment switch in a `frost` track (padding 4): Competitions \| Scoreboard, Movies \| TV Series, Cast & crew \| Trailers & extras |
| `FloatProgress` | Elapsed · 8 px bar (`track` + `accent`) with an 18 px white knob · total. **Display only**, never a seek control. Hidden when the item hasn't been started |
| `FloatRow` | h60–98 row, radius ½ height, `row`; focused = `accent` fill + dark ink + `focus` (Apps, lists in panels) or `card` fill + `focus` (score / event rows) |
| `FloatPoster` | 2:3 poster, radius 30, 5 px progress bar inset at the bottom (part-watched), 34–36 px `accent` ✓ badge top-right (watched) |
| `FloatIndexBar` | One UI fast-scroll index: 54–64 × 830 `frost` capsule at the right edge (right 110, top 130); items spread evenly; current item in `accent` 800; a **104 px bubble** (radius 52/52/8/52, `accent`, dark ink) pops out to its left at the current item's height. The bubble shows the current letter / season / league and **is not a focus ring** |
| `FloatNowBar` | `nowbar` capsule, radius ½ height, h190–200: two 110–150 px circles (team / time disc) + centre text. Focus = `focus` ring |
| `SlotList` | Shared fixed-slot vertical list (as in the Orbit spec §1.7): focus stays in view, `fade` at the ends, `N of M` in the hint line over 20 items, hold-↓ accelerates |

### 1.5 Backdrop

Reuse **`FocusBackdrop`** (two layers, 250 ms crossfade, 300 ms debounce) through the bounded **`ImageCache`** (`BACKDROP_CAP = 40`), with `scrim-left` + `scrim-bottom`. Pages without art (Apps, Information, Sports, Settings, Browse all) use fixed radial glows as drawn on their boards (Apps: the focused app's brand colour).

**Pre-blurred backdrop (frosted surfaces).**

| Rule | Spec |
|---|---|
| Where | `crates/app/src/float/frost.rs` (new), called from the backdrop loader off the UI thread |
| How | Downscale the decoded backdrop to **1/8** (240 × 135 for 1080p art), Gaussian blur (`image::imageops::blur`, sigma ≈ 6 at that size), darken 10%, upscale is left to Slint (`image-rendering: smooth`) |
| Cache | Store the blurred `SharedPixelBuffer` beside the sharp image in `ImageCache` under the same key (`key + "#frost"`); it counts toward `BACKDROP_CAP` as part of the same entry and is evicted with it |
| Slint | `FocusBackdrop` exposes `frost-image`. Each frosted surface draws a clipped `Image { source: frost-image; }` positioned at the surface's **screen** coordinates (so it lines up with the backdrop), then its `frost` / `panel` fill on top |
| Crossfade | The frost layer crossfades with the backdrop (same 250 ms) |
| No art | Pages with fixed glows skip the frost image; the fill alone is used |
| Tests | 1920 × 1080 input → 240 × 135 output; same key returns the cached buffer; eviction drops both |

---

## 2. Plumbing (fifth Dashboard UI)

Build on the four-way switch from the Orbit spec §2 and the Cargo features from the Information spec Part A.

```rust
// crates/core/src/config.rs
pub enum DashboardUi { #[default] Classic, Blades, Ps5, Orbit, Float }

impl DashboardUi {
    pub fn as_str(self) -> &'static str {
        match self { Self::Classic => "classic", Self::Blades => "blades", Self::Ps5 => "ps5", Self::Orbit => "orbit", Self::Float => "float" }
    }
    pub fn parse(s: &str) -> Self {
        match s { "blades" => Self::Blades, "ps5" => Self::Ps5, "orbit" => Self::Orbit, "float" => Self::Float, _ => Self::Classic }
    }
    pub fn next(self) -> Self {
        match self { Self::Classic => Self::Blades, Self::Blades => Self::Ps5, Self::Ps5 => Self::Orbit, Self::Orbit => Self::Float, Self::Float => Self::Classic }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Classic => "Classic · top tabs", Self::Blades => "Blades · side tabs",
            Self::Ps5 => "PS5 · header tabs · app row", Self::Orbit => "Orbit · pill nav · dials · rings",
            Self::Float => "Float · panels · Now Bar · pill nav",
        }
    }
}
```

```toml
# crates/app/Cargo.toml
[features]
default = ["ui-classic", "ui-ps5", "ui-orbit", "ui-float"]
ui-float = []
```

| File | Change |
|---|---|
| `ui/state.slint` | `Display.dashboard-ui` accepts `"float"` |
| `ui/laptop.slint` | `if Display.dashboard-ui == "float" : FloatShell {}`; bg + font from `FloatTheme` |
| `ui/stubs/*.slint` | Float stubs so builds without `ui-float` compile |
| `bridge::display::enabled_uis()` | include `Float` behind `ui-float` |
| `ui/shared/sports_alert.slint` | Float branch: `card` bg, radius ½ height, `accent` |
| `src/tv_nav.rs` `tile_rects()` | `DashboardUi::Float => float_tile_rects(page)` (rects per board; nav is **below** the page) |
| `src/callbacks.rs`, `src/intro.rs` | `Skin::Float` (§10) |
| Settings pickers (all UIs) + first-run setup dashboard step | one card per enabled `DashboardUi` |
| `GEMINI.md` | default features now classic, ps5, orbit, float |

Tests: `parse("float")`, TOML round-trip, `next()` cycles all five, and `rg -n 'DashboardUi::|Skin::' crates/` shows no non-exhaustive match.

---

## 3. Home (board "Home · C · Quick panel")

| Element | Spec |
|---|---|
| Backdrop | What's On art, `scrim-left` + `scrim-bottom` |
| What's On hero | x 110, top 150, w1000: kicker `WHAT'S ON · <source>` · title 92 · meta 22 · **2-line** plot · **`FloatProgress`** (w780, 26 px under the plot) · pills **Resume** (primary) · **From start** · **···** (Stop · Audio · Subtitles) · `46 min left · ends 11:06 PM` |
| Up next | x 110, top 650: label `UP NEXT` + **4 cards** 250 × 140 (16:9, radius 26, 5 px progress inset), title 18 / 700 + time left |
| Quick panel | Header: clock 76 / 300 + `PM · Thu, Dec 3 · 28°F`; round **Search · Screensaver · Sleep timer** (56 px). Then **app tiles 2 across** (h92, radius 46): 64 px brand circle + name + last-opened; the most recent app = `accent` tile. Apps from `HomeState.apps-bar` (8 slots: 7 recent + **All apps**). Then the **Information tile** (§5.2), then **Just added** (64 px round art + `JUST ADDED · MOVIE` + title) |

No Next Game (removed from Home in all UIs). The Information tile never shows the temperature.

Focus: Resume is the default · → From start → ··· · ↓ from the hero to Up next (← → between the 4 cards) · → from the hero's last pill into the panel (header buttons → tiles grid → Information → Just added, ↑ ↓) · ← from the panel back to the hero · ↓ from the bottom row → nav. OK on an app tile launches it + `push_recent`.

---

## 4. Apps (board "Apps · 3 · List panel")

| Element | Spec |
|---|---|
| Background | `bg` + radial glow in the **focused app's brand colour** (~55% → transparent) |
| Left | `APPS · N` label (x 110, y 60) · clock line `10:20 PM · 28°F` centred over the left area · **260 px** brand circle (logo or name) · app name **104 / 700** · `Opened 3 days ago · opens full screen in Brave` · **Open** pill + a hint pill `Close with the Back to tvdash pill or F12` |
| Panel | `A–Z` label + `↑ ↓ · OK opens`; **every app A–Z** as `FloatRow` h60 (gap 6): 46 px brand circle · name · last opened (`Today`, `Yesterday`, `This week` … from `recent.rs`, else `Not opened yet`). Focused row = `accent` fill + `focus` |

Navigation: ↑ ↓ in the list (the left side follows focus); OK opens + `push_recent`; the Open pill is a hover/click target. 12 apps fit without scrolling; more than 13 → `SlotList`.

---

## 5. Information (board "Information · 3 · Widget columns")

### 5.1 Page

Same data and states as the Information spec (`tvdash-information-section.md` §B1–§B4, `InfoState`). **Nothing on this page is focusable**; Back → Home.

| Column | Spec |
|---|---|
| **Now** (x 110, y 50, 620 × 420, `frost`, radius 44) | `NOW · <PLACE>` kicker · `temp` 150 / 300 + glyph 140 · `condition` 38 / 700 · `feels · wind · humidity` 19 `sub` |
| **Next 8 hours** (x 110, y 494, 620 × 446) | 4 × 2 tiles (h172, radius 30): label · glyph · temp 26 / 700 · precip % in `accent`; `now` tile brighter (`#FFFFFF26`) |
| **5 days** (x 754, y 50, 520 × 716) | Title `5 DAYS · TODAY 34° / 22°`; 5 rows h112 (radius 56): day · glyph · lo · range bar (8 px, gradient `#8FC1FF → #F5C56B`, placed with `lo-frac` / `hi-frac`) · hi |
| **Advisory** (x 754, y 790, 520 × 150) | `warn` fill, ink `bg`, radius 44: glyph + `alert-event` 24 / 800 + `alert-until` 19. Hidden when `has-alert` is false (the space stays empty) |
| **Leaf battery** (x 1298, y 50, 512 × 890) | `LEAF · CHARGING` kicker in `leaf` with bolt. A **190 × 470 battery** (cap on top, 3 px `#FFFFFF2E` outline, radius 56, inner radius 46): fill from the bottom — solid `leaf` to `leaf-now`, `leaf` 20% to `leaf-target`, a faint line at `leaf-start`. `leaf-centre` 64 / 300 in dark ink inside the fill. Labels to the right at their heights: `STOP · 85%` + stop time (green), `NOW · ~53%` + `estimated`, `START · 34%` + plug-in time. Under it: `leaf-headline` 34 / 700, `leaf-line2`, `leaf-rate`, `leaf-source` at the bottom |

Leaf states follow the Information spec §B3: Done = headline in `warn`; Idle / Offline / Off = empty grey battery with the spec's text.

### 5.2 Home Information tile (Quick panel)

`#FFFFFF0F`, radius 32, padding 20 / 24: glyph 34 + `condition` 20 / 700 + advisory chip (`warn` 15%, `warn` text, `alert-event`) on the right; then `Leaf 53%` · 26 px bar (solid `leaf` to now, 20% to target) · `stop 12:10 AM` in `leaf`. Leaf line hidden when off / idle / offline. **No temperature.** OK → `Tab::Information`.

---

## 6. Library

### 6.1 Landing — Movies (board "Library · 1 · Grid + detail panel")

| Element | Spec |
|---|---|
| Sub-tabs | x 110, y 56: **Movies · TV Series · Browse all** (Movies **first and the default** when opening Library, as in the other UIs) + `● Watching now · N` (`leaf` 15% pill) |
| Shelf chips | y 146: **Continue Watching · Recently Added · Recently Released** with counts; selected = `accent` fill |
| Grid | x 110, y 226: `FloatPoster` **252 × 300, 4 across**, gap 24 / 26, title under each; rows scroll ↑ ↓ (`SlotList` by rows), hint `↑ ↓ rows · 1 of 12` |
| Panel | Focused title: poster 190 × 280 + kicker (shelf name) + title 40 + meta · `FloatProgress` · **Resume · From start · Movie page** · **3-line** summary · rows **Collection · Starring · Ends at** (Collection row hidden when not in one) |
| Backdrop | Focused title's art |

Focus: grid by default (first poster) · ↑ from row 1 → shelf chips → sub-tabs · → from the right-most poster into the panel buttons · OK on a poster → **Movie page** (§6.5).

### 6.2 Landing — TV Series (board "Library · TV Series")

Same layout. Shelves **Continue Watching · Start Watching · Recently Released**; poster bars = episodes watched in the show. Panel: kicker `CONTINUE WATCHING · S2 · E6 NEXT` · show title · `2019 · Drama · 4 seasons · TV-14` · episode `FloatProgress` · **Resume S2 · E6 · From start · Show page** · `E6 · <episode title> — <summary, 2 lines>` · rows **Season 2 · 5 of 8 watched**, **Show · 13 of 32**, **Ends at**. OK on a poster → **Show page** (§6.4).

### 6.3 Browse all (board "Browse all · 2 · Contacts-style index")

Browse all is its **own screen** (not a sub-tab look):

| Element | Spec |
|---|---|
| Header | `‹ Library` back pill (and Back) → Library landing · **Browse all** 32 / 700 · `FloatSegmented` **Movies \| TV Series** with counts. Opens on the tab you came from (Movies by default); switching keeps the current letter |
| Focused title pill | Right of the letter header: title + `year · genre · runtime · state` · **Movie page** · **OK · Play** |
| Letter header | `M` 64 / 700 + `84 movies · ↑ ↓ rows · → index` (for **All**: `All` + `10 random picks, A–Z · new picks each visit`) |
| Grid | x 110, y 240: `FloatPoster` 230 × 330, **6 across**, gap 40 / 26; rows scroll ↑ ↓ |
| Index bar | `FloatIndexBar`: **All · # · A–Z** (28 items); bubble shows the current letter |

Data: unchanged rules (`tvdash-browse-all-random-and-letters.md`): **All = 10 random titles in A–Z order**, a letter = every title under it.

Focus: grid by default · → from the right-most poster (or ← → at the grid edge) to the **index bar**; ↑ ↓ on the bar moves the letter (bubble follows, grid reloads, debounced 300 ms) · ← back into the grid · Back → Library.

### 6.4 Show page (board "Show page · 2 · Season index")

| Element | Spec |
|---|---|
| Back | `‹ Library` (or where you came from) |
| Hero | x 110, y 130, w1300: kicker `TV SERIES · YEAR · N SEASONS · RATING` · title 72 · `N of M episodes watched` + 300 px show bar · **2-line** summary · **Resume S9 · E4 · From start · Trailers & extras · ···** |
| Season header | y 546: `Season 9` 34 / 700 + `22 episodes · 3 watched · ↑ ↓ rows · → seasons` |
| Episodes | y 600: **cards 366 × 206, 4 across**, gap 32 / 22; ✓ badge (watched) / progress bar (part-watched); `E4  <title>` under each; rows scroll ↑ ↓ |
| Season index | `FloatIndexBar` with **1 … N** (one item per season; watched seasons in `muted`); the bubble reads `SEASON` / `9`. For **1–3 seasons** the bar shows those items spaced out (no special case) |
| Trailers & extras | Opens the existing trailers & extras list (`tvdash-feature-pack-1.md`) as a `panel` sheet on the right; OK plays in mpv |

Opens on the season with the next episode, focused on it. Focus: episode cards ↑ ↓ ← → · → from the right column to the index bar (↑ ↓ changes the season; cards reload, focus to that season's next unwatched or E1) · ↑ from row 1 → hero buttons · Back → where you came from.

### 6.5 Movie page (board "Movie page · 1 · Hero + panel")

| Element | Spec |
|---|---|
| Background | The movie's **backdrop art** + scrims |
| Hero | `‹ Library` · kicker `MOVIE · YEAR · RATING · RUNTIME` · title 80 · genres / video / audio · `FloatProgress` · **Resume · From start · ···** + `43 m left · ends 10:03 PM` · **3-line** summary · **collection pill** (2 × 2 mini mosaic + `PART OF A COLLECTION` + `<name> · 2 of 5 watched ›`, hidden when none; OK → collection page) |
| Panel | `FloatSegmented` **Cast & crew \| Trailers & extras · N**. Cast & crew: **Director** and **Writers** tiles, then `CAST` rows h78 (62 px round photo from Plex, name, character) scrolling ↑ ↓. Trailers & extras: trailers first, then extras, as rows with a 16:9 thumb + title + length; OK plays in mpv |

Focus: Resume is the default · → across the pills · ↓ to the collection pill · → from the hero into the panel switch, then ↓ into its list · Back → where you came from.

---

## 7. Collections

### 7.1 Landing (board "Collections · 2 · Albums")

| Element | Spec |
|---|---|
| Hero strip | x 110, y 50, w1700: kicker `COLLECTION · N MOVIES · N WATCHED` (over 24: `%`) · title 70 · watched bar (620 px) + `40% watched · next: <title>` · on the right **Resume <next title>** (or **Play <first>** when unstarted) |
| Albums | y 330: **300 × 300 tiles, 5 across**, gap 50 / 40, radius 44, **2 × 2 poster mosaic** (first four posters, 4 px gaps); name 20 / 700 + count on one line; 4 px watched bar under |
| Order | Existing rule: something left to watch first, then most recently added |
| Scroll | Rows ↑ ↓ (`SlotList` by rows); hint `↑ ↓ rows · 1 of 24` |

Focus: albums grid; ↑ from row 1 → the hero's Resume pill. OK → collection page.

### 7.2 Collection page (board "Collection page · 1 · Open album")

| Element | Spec |
|---|---|
| Header | `‹ Collections` · right side `ORDER` **Collection order · Release date · A–Z** (`set-order`) + **Hide watched** (`set-hide-watched`) |
| Title row | Name 60 + `N movies · years · N watched` + watched bar; on the right a **focused-movie pill**: title + `year · runtime · time left` + **OK · Resume / Play** |
| Grid | Posters 230 × 345 with ✓ / progress; **grouped under decade headers** (`2010s · 4 movies · 2 watched`) for Collection order and Release date; **A–Z = one plain grid** |
| Open at | First unwatched movie |
| Big collections | Rows scroll ↑ ↓; `SlotList` by rows; hint `N of M` |

Focus: grid · ↑ from the first row → ORDER pills · OK → `play-item(key, resume)` · Back → Collections.

---

## 8. Sports

### 8.1 Shell

Fixed backdrop: `bg` + glows `#0051BA40` top-left, `#6B2C9133` top-right. `FloatSegmented` **Competitions \| Scoreboard** at x 110, y 50 (`TvUi.sports-tab`).

### 8.2 Scoreboard (board "Scoreboard · 2 · Now Bar")

Bound to the shared `Scoreboard` view model (`tvdash-scoreboard-build.md` §10).

| Element | Spec |
|---|---|
| Header right | `Updates ~10m · last 9:31 PM` · date stepper `‹ Thu, Dec 3 ›` · ↻ refresh |
| **Now Bar capsules** | y 170, w1560: `FloatNowBar` h190, team circles 110 px, score 64 / 300, clock in `live`, `league · TV · ★ Following` |
| Capsule rule | **Up to 2 live games**: ★ Following first, then the closest games (smallest margin, then least time left). **1 live** = one full-width capsule. **3+ live** = the rest go into a red **LIVE** section at the top of the rows. **0 live** = one **Next up** capsule with the next game (followed first) and its start time |
| Rows | y 396: sections **LIVE (overflow) · UPCOMING · FINAL** with a coloured dot (live = `live`); **score rows** (from Scoreboard 1): h74, 54 px away circle · away score · – · home score · home circle (leader 800, other 400) · status 17 / 700 over league 14 · ★ Following · TV. Empty sections are hidden. Within a section: league, then start time |
| League index | `FloatIndexBar` with round 52 px items: **All** + one per league with games (CBB, NBA, NFL, NHL …, A–Z); red dot on leagues with a live game. Changes apply immediately |

Focus: first capsule by default · ← → between capsules · ↓ into the rows · → from a capsule or row to the league bar · OK opens the game (`open-game`) · Back: bar → rows → All leagues → nav.

### 8.3 Competitions (board "Competitions · 1 · Now Bar + rows")

Bound to the `Sports` global (schedule rows, `open-url`).

| Element | Spec |
|---|---|
| Header | Switch + `SCH` chip `[School] · ★ Following`; right: `All types · N events · sorted by type` |
| **Next up capsules** | Label `NEXT UP`; the **next 2 events** as `FloatNowBar` h200: 150 px disc split school / opponent colour with time + `TONIGHT · PM` / `SAT · PM`; kicker `TYPE · HOME/AWAY`; title `vs / at <opponent>`; `venue · TV`; link pills (**Stream** primary · Live stats · Audio · Details — only those with URLs) |
| Rows | y 400: grouped by type headers (`MEN'S BASKETBALL · 4`), **sorted by type (A–Z), then date**; rows h74: time disc (school colour when home) · day · `vs / at <opponent>` · **Home / Away / Neutral** (accent / sub / warn) · TV |
| Type index | `FloatIndexBar`: **All · FB · MBB · VB · WBB …** (types with events, A–Z) |
| Paging | Continuous: the next `Sports` page loads at the last row |

Focus: first capsule; → across its link pills; ↓ into rows; OK on a row moves it into the first capsule slot, a second OK opens Details; links open in the TV browser. Back: bar → rows → All types → nav.

---

## 9. Settings (boards "Settings · 1 · Two-pane", "Settings · Quit tvdash")

| Element | Spec |
|---|---|
| Section pane | x 110, y 50, 500 × 880, `panel`, radius 48: `Settings` 40 / 700; rows h76 with **54 px coloured round icons**: **Display** `#3E7BFA` · **Accounts** `#2FA36B` · **Sites** `#E0822F` · **Sports** `#D9483B` · **Server** `#7A5AD9` · **Diagnostics** `#22999B` · **What's new** `#6B7280` (keys `display`, `accounts`, `sites`, `sports`, `server`, `diagnostics`, `changelog`). Selected = `accent` fill + `focus`. After a divider: **Quit tvdash** (`#FF6B6B14` row, `#3A1418` icon with 2 px `#FF6B6B66`, power glyph `#FF8A8A`, hint `Stops playback · closes Brave · asks first`) |
| Content | x 660, y 60, w1150: section title 48 / 700, then grouped `frost` cards (radius 40), rows h78 separated by 1 px `#FFFFFF12`: name 19 / 700 + hint 14 `muted` · value `›` / toggle (76 × 42, `accent` on) / button |
| Nav | Centred at the bottom like every page |

### 9.1 Display

| Row | Control | Binds |
|---|---|---|
| **Dashboard UI** | Card of 4 previews (h140, radius 26): **Classic** · **PS5** · **Orbit** · **Float** (`Panels · Now Bar · pill nav`); selected = `accent` ring + ✓. Blades appears only in builds with `ui-blades` | `Display.set-dashboard-ui` |
| Theme | `Galaxy blue ›` (hint `Accent colour in Float`) | existing cycle |
| Time format | `12h ›` | existing |
| Weather | `[City] · °F ›` | existing location + units |
| Startup animation | toggle + **Preview** | `Intro.preview` |
| Screensaver clock face | `Instrument ›` | existing face picker (`tvdash-clock-screensaver.md`) |
| Clear recent apps | **Clear** (`Resets the order on Home`) | existing |

Other sections: same content as the PS5 spec §9.3, as Float rows.

### 9.2 Quit

OK on **Quit tvdash** dims the screen (`#0C0E12D9`) and opens a 680-wide dialog (radius 56, `#2E323A`): 110 px power bubble · **Quit tvdash?** 40 / 700 · what stops (`<Title> stops and your place is saved to Plex. Brave closes too.` or `Nothing is playing.`) · **Cancel** (`text` fill, **focused first**) · **Quit** (`live` fill). Back = Cancel.

Quit runs the existing path: `callbacks::request_quit` → `Command::Quit` → `release_tv()` → end the event loop, with the 8 s `QUIT_FALLBACK`. **No new quit logic.**

---

## 10. Startup animation (board "Startup · Now Bar → nav")

`Skin::Float` plugs into the existing `IntroGate` (`logo → hold → reveal → done`). Timings are from the **8 s board loop**.

| Stage | Time | What moves |
|---|---|---|
| Capsule in | 0 → 0.65 s | A `nowbar` capsule **420 × 96** at the screen centre fades in: 76 px `accent` play circle + `tvdash` 30 / 700 + `FLOAT` 14 / 700 (5 tracking, `accent`) |
| Loading bar | 0.8 → 2.55 s | A 6 px bar under the wordmark fills 0 → 100% (`accent` on `#FFFFFF1F`) |
| Hold | Only while Home data isn't ready (max `startup.max_hold_secs`) | Bar stops at 90% and the capsule breathes (opacity 1 ↔ 0.8, 1.2 s); finishes to 100% when ready |
| Contents out | 2.7 → 3.2 s | Play circle, wordmark and bar fade out |
| Capsule → nav | 2.9 → 4.3 s | The capsule moves to the nav position (centre y 1013), grows **420 × 96 → 930 × 68**, and its fill changes `nowbar` → `frost` (ease 0.4, 0, 0.2, 1) |
| Swap | 4.2 → 4.6 s | The real nav fades in over it; the capsule fades out |
| Home in | 3.5 → 5.3 s | Backdrop fades in (3.5 → 4.8 s); hero rises 40 px → 0 + fades (3.85 → 5.1 s); Quick panel rises 60 px → 0 + fades (4.0 → 5.3 s) |

```rust
// src/intro.rs
Skin::Float => (Duration::from_millis(2900), Duration::from_millis(2400)), // logo_len (to capsule move), reveal_len (move + Home in)
```

- All movement is opacity / position / size / one colour change (`animate` on `x`, `y`, `width`, `height`, `background`, `opacity`). No blur, no 3D.
- **Preview** in Settings replays it; Startup animation **Off** goes straight to Home.

---

## 11. Files

```text
crates/core/src/config.rs        # DashboardUi::Float, next(), label() + tests
crates/app/
├─ Cargo.toml                    # ui-float feature, default features
├─ src/intro.rs                  # Skin::Float + timings (§10)
├─ src/tv_nav.rs                 # Float dispatch; float_tile_rects() per page (nav below the page)
├─ src/callbacks.rs              # intro preview skin; dashboard label
├─ src/bridge/display.rs         # enabled_uis() includes Float
└─ ui/float/
   ├─ theme.slint  shell.slint  nav.slint  intro.slint
   ├─ pill.slint  chip.slint  segmented.slint  progress.slint  row.slint  poster.slint
   ├─ index_bar.slint  now_bar.slint  panel.slint  slot_list.slint (or reuse Orbit's)
   ├─ (src/float/frost.rs)       # pre-blurred backdrop copy, cached in ImageCache
   ├─ home.slint  apps.slint  info.slint
   ├─ library.slint  browse.slint  show.slint  movie.slint
   ├─ collections.slint  collection.slint
   ├─ scoreboard.slint  competitions.slint
   └─ settings.slint  quit_dialog.slint
ui/stubs/*.slint                 # Float stubs for builds without ui-float
```

---

## 12. Open questions

| # | Question | Default |
|---|---|---|
| 1 | Movies first + default in the Library sub-tabs | **Decided:** already done in Classic, PS5 and Orbit; Float matches |
| 2 | Pre-blurred backdrop behind the panel and nav | **Decided: yes** (§1.5) |
| 3 | Show page index bar for shows with 1–3 seasons | **Same bar**, items spaced out |
| 4 | Competitions: OK on a row | **Decided:** moves it into the first capsule; a second OK opens Details |
| 5 | Settings › Search pill (from a rejected concept) | **Not added** |

---

## 13. Task list

1. **Plumbing:** `DashboardUi::Float` + tests · `ui-float` feature + stubs · `enabled_uis()` · pickers + first-run step · `FloatTheme`, `FloatShell`, bottom nav, Manrope fonts.
2. **Components + frost:** pill, chip, segmented, progress, row, poster, index bar, Now Bar, panel, `SlotList` (§1.4); pre-blurred backdrop (`frost.rs`, `FocusBackdrop.frost-image`, §1.5).
3. **Home** (§3) and **Apps** (§4).
4. **Information** page + Home tile (§5).
5. **Library:** Movies + TV Series landing (§6.1–6.2), Browse all (§6.3), Show page (§6.4), Movie page (§6.5).
6. **Collections:** Albums landing + Open album page (§7).
7. **Sports:** Scoreboard with the capsule rule (§8.2), Competitions (§8.3).
8. **Settings** + Quit dialog (§9).
9. **Startup animation** + Preview (§10).
10. **Polish & release:** hover = focus on every target (air mouse); 1080p / 1440p / 4K; hold-arrow test on every list, grid and index bar (no flicker, no jumps); toasts / Sleep warning / Up Next modal readable over every page; tests per crate, lightest first (`cargo test -j 2 -p tvdash-core`, `cargo test -j 2 -p tvdash-widgets`, `cargo test -j 2 -p tvdash -- --test-threads=1`); live test `cargo run -j 2 -p tvdash --no-default-features --features ui-float -- --windowed --layout tv`, then default features; **minor** version bump in `Cargo.toml`, `CHANGELOG.md`, `docs/fedora-install.txt`, `docs/status.md`, `releases/README.md`; the user runs the release build and RPM (`GEMINI.md`). Don't run cargo yourself; give the user the commands.

## 14. Done when

- [ ] Settings › Display switches between Classic, PS5, Orbit and Float from every UI (and first-run setup offers Float); the choice survives a restart.
- [ ] Every tab and sub-page opens in the Float look; nothing falls back to another UI.
- [ ] The bottom nav is centred on every page and never overlaps a panel.
- [ ] Home shows the same What's On, Up next, apps, Information tile and Just added as the other UIs at the same moment, with the What's On progress bar.
- [ ] Library opens on Movies; Browse all has the back pill, the Movies \| TV Series switch and a working index bar; Show page seasons switch from the index bar; Movie page switches Cast & crew / Trailers & extras.
- [ ] Collections albums show 2 × 2 mosaics; the collection page groups by decade (plain grid for A–Z) and opens at the first unwatched movie.
- [ ] Scoreboard follows the capsule rule (2 / 1 / 3+ / 0 live); Competitions shows the next 2 events as capsules and sorts rows by type then date.
- [ ] Every hoverable element shows the hover colour effect, and hover + click behaves like focus + OK.
- [ ] Nothing scrolls sideways.
- [ ] Quit asks first (Cancel focused) and exits cleanly through `Command::Quit`.
- [ ] The Float intro plays with the §10 timings, holds only while loading, and Preview replays it.
- [ ] Looks right at 1080p, 1440p and 4K; works by remote alone.

---

## Change log

| Date | Change |
|---|---|
| 2026-12-03 b | Open questions settled: Movies-first already in every UI; pre-blurred backdrop **yes** (§1.5 spec added); Competitions row OK confirmed |
| 2026-12-03 | Spec created from the Float design canvas: Home C (Quick panel + What's On progress bar), Apps 3, Information 3, Library 1 (Movies first) + TV Series, Browse all 2 (own screen with back + Movies \| TV Series), Show page 2, Movie page 1, Collections 2 + Collection page 1, Scoreboard 2 with Scoreboard 1's rows (capsule rule), Competitions 1, Settings 1 + Quit, startup Now Bar → nav. Bottom nav centred everywhere |
