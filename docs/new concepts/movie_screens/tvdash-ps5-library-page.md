# PS5 UI — Library Page Reference

Current implementation reference for the PS5 **Library** page (`crates/app/ui/ps5/library.slint`), to use as a baseline when designing the PS5 **Movie** and **Show** detail pages.

---

## 1. Files & Wiring

- **Library page:** `crates/app/ui/ps5/library.slint` (`PsLibrary`)
- **Shell & backdrop:** `crates/app/ui/ps5/shell.slint` (`Ps5Shell` renders `LibraryLanding.backdrop_a` / `backdrop_b` behind `PsLibrary` with `scrim-left` and `scrim-bottom`)
- **Theme tokens:** `crates/app/ui/ps5/theme.slint` (`PsTheme`)
- **Shared controls:** `crates/app/ui/ps5/buttons.slint` (`PsPillButton`), `crates/app/ui/ps5/controls.slint` (`PsSegmented`)
- **Navigation & callbacks:** `crates/app/src/tv_nav.rs` (`Page::Library`, `movies_first = true`), `crates/app/src/bridge/library.rs` (`on_library_focus_changed`, `select`)

---

## 2. Visual Tokens (`PsTheme`)

| Token | Value | Usage |
| --- | --- | --- |
| `bg` | `#050608` | Base dark background |
| `card` | `#14171CDB` | Card fill |
| `card-border` | `#E8EAED1A` | 1px subtle border on cards & glass boxes |
| `glass` | `#E8EAED29` | Secondary pill / track fill |
| `text` | `#E8EAED` | Primary text |
| `sub` | `#C9CDD3` | Secondary text |
| `muted` | `#8A9099` | Muted metadata |
| `accent` | `Theme.accent` | Kicker labels, progress bars, rank badges |
| `highlight` | `#FFD60A` | Focus & hover rings/borders (`4px` focus, `2.5px` hover) |
| Hero glass box | `#050608B8` | Translucent box behind hero text (`20px` radius, `1px` `card-border`) |
| Filter bar glass | `#050608C4` | Translucent pill around A–Z filter (`24px` radius, `1px` `card-border`) |

---

## 3. Top Sub-Navigation Bar (`y: 124px * TvUi.u`)

- **Left (`x: 96`):** `PsSegmented` with `["Movies", "TV Series", "Browse all"]`
  - `Movies` → `Library.set-browse-all(false)`, `Library.set-media-tab("movies")`
  - `TV Series` → `Library.set-browse-all(false)`, `Library.set-media-tab("tv")`
  - `Browse all` → `Library.set-browse-all(true)`
- **Browse-all section pill (`x: 500`, shown when `Library.browse-all`):**
  - Displays `(TV Series | Movies) · <count>  ⇄`
  - Clicking toggles `Library.set-media-tab("movies" | "tv")` directly without leaving Browse all.
- **Watching now pill (right-aligned at `parent.width - width - 96`, shown when `LibraryLanding.watching-now-count > 0`):**
  - Green dot + `Watching now · <count>`, opens `LibraryLanding.open-watching-now()`.

---

## 4. Landing View (`!Library.browse-all`)

Scrollable `Flickable` starting at `y: 190px * TvUi.u`:

1. **Full-screen backdrop (`Ps5Shell`):**
   - Renders `LibraryLanding.backdrop_a` / `backdrop_b` with `image-fit: cover` + `scrim-left` + `scrim-bottom`.
   - Updates dynamically (with 300ms debounce + Plex prefetch) whenever a shelf card is hovered via `LibraryLanding.focus-changed(idx)`.
2. **Hero translucent box (`hero-box`, `x: 96`, `y: 8`, `w: 1000`, `20px` radius, `#050608B8`):**
   - **Kicker:** `LibraryLanding.focus.kicker` (`20px`, `PsTheme.accent`)
   - **Title:** `LibraryLanding.focus.title` (`64px`, `PsTheme.text`, elided)
   - **Meta:** `LibraryLanding.focus.meta` (`22px`, `PsTheme.sub`)
   - **Summary:** `LibraryLanding.focus.summary` (`21px`, `PsTheme.sub`, `54px` height, `word-wrap`, elided; hidden if empty)
   - **Action buttons:**
     - `▶  Play` (primary `PsPillButton` → `Library.play-detail(false)`)
     - `Show page` (when `Library.media-tab == "tv"` → `Library.open-show(Library.detail.show-key)`) or `From start` (when `"movies"` → `Library.play-detail(true)`)
3. **Shelves (`shelves-col` at `y: hero-box.y + hero-box.height + 36px * TvUi.u`):**
   - **Shelf 1** (Continue Watching / Finish the Season, max 12 items, 6 columns):
     - `268×216` landscape cards (`20px` radius), `tile.art` + `scrim-bottom`, title + `right-label` inside bottom, left-aligned (`x: 0`) `5px` progress bar.
     - Hover calls `LibraryLanding.focus-changed(4 + i)`; click calls `Library.select("shelf1", i)`.
   - **Shelf 2** (Recently Added / Start Watching, max 12 items, 6 columns):
     - `268×268` square poster (`x: 0; y: 0;`, `20px` radius) + rank badge (`1..N`) top-left + title below at `y: 278`.
     - Hover calls `LibraryLanding.focus-changed(4 + shelf1.length + i)`; click calls `Library.select("shelf2", i)`.
   - **Shelf 3** (Recently Released, max 12 items, 6 columns):
     - `268×268` square poster (`x: 0; y: 0;`, `20px` radius) + title below at `y: 278`.
     - Hover calls `LibraryLanding.focus-changed(4 + shelf1.length + shelf2.length + i)`; click calls `Library.select("shelf3", i)`.

---

## 5. Browse All View (`Library.browse-all`)

- **A–Z Filter Bar (`x: 96`, `y: 0`, `h: 48`, `#050608C4` pill):**
  - `All`, `#`, `A`–`Z` pills (`56×36` for `All`, `40×36` for characters), yellow hover border (`PsTheme.highlight`), selected pill in `PsTheme.text` with `PsTheme.on-light` text.
- **Grid (`Flickable` at `y: 64px * TvUi.u`, 6 columns):**
  - `268×268` poster (`x: 0; y: 0;`) + title below at `y: 278`, yellow hover border (`PsTheme.highlight`), click calls `Library.select("browse", i)`.

---

## 6. Notes for Designing PS5 Movie & Show Detail Pages

- **Show detail (`crates/app/ui/ps5/show.slint`):** Already exists using `ShowPageState` (has `backdrop`, `title`, `meta`, `summary`, `up-next`, `can-resume`, `seasons`, `episodes`, `extras`, `has-trailer`), and hasn't been reviewed/updated in this pass yet.
- **Movie detail:** PS5 does not have a `movie.slint` yet (`MoviePageState` is wired in `crates/app/ui/state.slint` and implemented in Classic, Blades, and Orbit).
- **Consistent PS5 patterns established here:**
  - Full-screen backdrop + `scrim-left` / `scrim-bottom`
  - Translucent `#050608B8` glass box with `1px` `PsTheme.card-border` (`20px` radius) for hero text over backdrops
  - `height: self.preferred-height; alignment: start;` on all `VerticalLayout` / `HorizontalLayout` containers
  - `x: 0; y: 0;` on card artwork when titles sit below the card
  - `x: 0;` on all progress bar fills
  - `PsTheme.highlight` (`#FFD60A`) for all focus and hover borders/highlights
