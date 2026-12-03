# tvdash — Orbit · Library landing: Spotlight — Build spec (rev. 2026-12-02, for v1.8.0)

This replaces the Orbit **Library landing** (Movies and TV Series tabs) from `tvdash-orbit-library-shelf-rail.md` (Concept 2C, shipped in v1.0.2). Jason didn't like 2C on the TV: the big count circles wasted the left column, the 3 × 2 grid left the bottom third empty, and the detail card was half blank.

The new landing is **one item at a time**:

1. **Shelf chips** across the top (replacing the rail)
2. A **spotlight**: one large round poster on the left and the full details beside it, with real buttons
3. A **bubble row** along the bottom: the shelf's items (up to 6). ← → moves through them, and the spotlight follows

**Design canvas:** https://claude.ai/artifact/7TFUvQwFXoVHZbG36u5FvD, page **Orbit Library · new concepts (Dec 2)**, boards **C · Spotlight · Movies** and **C · Spotlight · TV Series**.

**Scope**

- Orbit only. Classic, Blades and PS5 Library landings and their `LibraryLanding.shelf1/2/3` data don't change.
- Home, Browse all, the Show page, the Movie page and the Watching now overlay don't change.
- **No new Plex queries.** The shelves, items, rings and focus text all come from what `rebuild_orbit_rail` / `build_orbit_grid` / `apply_focus_item` already build.

The usual Orbit rules apply:

- **Hover = focus**: anything that can be hovered (air mouse) gets the same white focus ring as remote focus, and click = OK.
- **Vertical scrolling only.** Nothing on this page scrolls at all.
- **Ring segments ≤ 24, then a single % arc.**
- One focus ring: 4 px `text` + 5 px `bg` gap.
- `OrbitTheme` tokens (Storm grey `#2B313D` background) and the Outfit font.
- No blur and no 3D (Slint 1.18).

---

## 1. Shelves (data, unchanged)

Same three shelves per tab as 2C, same sources, **max 6 items each**:

| Tab | Shelf 0 | Shelf 1 | Shelf 2 |
|---|---|---|---|
| Movies | **Continue Watching** (% rings) | **Recently Added** | **Recently Released** |
| TV Series | **Continue Watching** (`tv_continue`, episode-segment rings) | **Start Watching** (1–6 rank badges) | **Recently Released** |

- Keep `library_rail::rail_for`, `tv_continue`, `tv_continue_meta`, `movie_meta`, `build_orbit_grid` and the per-tab remembered shelf/cell (`orbit_rail_movies/tv`, `orbit_cell_movies/tv`) as they are.
- `LibraryLanding.rail` → the chips. `LibraryLanding.grid` → the bubble row. `LibraryLanding.focus` → the spotlight.
- `grid-header` is no longer drawn. Leave the property in place (other code sets it), but don't show it.

**Empty shelf:** the chip stays, at 50 % opacity with a `0` count. ← → on the chips skips it, and hovering it does nothing. If all three shelves are empty, the spotlight shows the `LIBRARY` fallback that `rebuild_landing` already builds, the bubble row shows `Nothing here yet` (19 px, `sub`), and there are no buttons.

**Chip counts** are the real shelf lengths (0–6), the same numbers 2C's rail showed.

---

## 2. Layout (1920 × 1080 base, × `TvUi.u`)

Everything below has a **fixed position**, so focus rects never depend on text length.

| Part | Spec |
|---|---|
| Top nav, clock, quick circles | Unchanged |
| Sub-tabs | Unchanged: y 130, **Movies · TV Series · Browse all** + **Watching now · N** |
| Backdrop | Unchanged: focused item's art, crossfading (`backdrop-a/b`). Scrims: left→right `bg` at 80 % → 60 % (45 %) → 20 % (100 %), plus bottom→top `bg` 100 % → 90 % (22 %) → 0 (48 %), so the bubble row always sits on solid ground |
| **Shelf chips** | y 200, h 44, three chips at **x 110 / 380 / 650, each w 260** (fixed). Label 18 px (`600` selected, `400` others) + a count bubble (28 px, radius 14, 14 / 600) at the right end. **Selected:** fill `#FFFFFF26`, 1 px `#FFFFFF40` border, count bubble filled accent with `bg` ink. **Others:** no fill, 1 px `glass-border`, count bubble `#FFFFFF1F`. Focused chip gets the standard focus ring |
| **Spotlight poster** | x 140, y 300, **440 px** circle. `OrbitRing` with ring thickness 14, ring = `focus.ring-lit` / `ring-unlit` (accent), 3 px `bg` gap, drop shadow `0 30 80 #000C`. Poster image `focus.poster`, or the hashed-tint initials fallback. Rank badge (Start Watching) top-left, 72 px. Not focusable |
| Kicker | x 660, y 300, 16 / 600, letter-spacing 3, accent: `focus.kicker` |
| Title | x 660, y 324, w 1000, **box h 134 (always 2 lines' room)**, 64 / 700, line-height 1.04. Use the shared `FitTitle` (shrink, then wrap to 2 lines) |
| Info chips | x 660, y 476, h 32 pills (radius 16, 15 / 500, fill `#FFFFFF14`, 1 px `#FFFFFF1F`), gap 8: `LibraryLanding.focus-chips` (§4) |
| Summary | x 660, y 524, w 900, 19 / 29, **2 lines reserved (58 px)**, elided |
| Status line | x 660, y 596, 17 px, `#D6DBE1`: `focus.sub-line` |
| **Buttons** | y 640, h 64, radius 32, gap 14. **Primary:** fill `text`, ink `bg`, play glyph + `focus.play-label` (21 / 600). **Secondary:** fill `#0B0E12B3`, 1 px `#FFFFFF2E`, 20 / 500. Fixed rects, see §3.1. Movies: **Primary · From start · Movie page**. TV: **Primary · Show page** |
| Footer line (TV only) | x 660, y 720, 16 px `sub`: `LibraryLanding.focus-foot`, e.g. `12 of 22 watched this season`. Empty → not drawn |
| **Bubble row** | Up to 6 slots, **centred** on 1920, slot w 150, gap 22, top y 820. Bubble 100 px (`OrbitRing`, ring thickness 4, rings and badges as 2C's grid); **focused/current bubble 118 px** + focus ring (when the row has focus) or a 3 px `text` ring (when focus is elsewhere, so you can always see which item the spotlight shows). Name under it, 15 px, one line, ellipsis, max 150; `600 text` for the current item, `400 sub` for the others. Bubbles sit bottom-aligned so the bigger one grows upward |
| Hint | right 110, bottom 40, 16 px `#9CA3AE`: `← → through the shelf · ↑ to the buttons · ↑ again to the shelf chips` |

**Button labels:**

| Item | Primary | Others |
|---|---|---|
| Movie, part-watched | `Resume` | `From start` · `Movie page` |
| Movie, unwatched | `Play` | `From start` (hidden: §3) · `Movie page` |
| TV, Continue Watching | `Resume S2 · E13` / `Play S2 · E13` (from `focus.play-label`) | `Show page` |
| TV, Start Watching | `Play S1 · E1` | `Show page` |
| TV, Recently Released | `Play` (resumes if started) | `Show page` |

For an unwatched movie, **From start** is hidden (it would do the same as Play) and **Movie page** moves into its slot.

**Status line** (`sub-line`) and **footer** per item:

| Item | Status line | Footer |
|---|---|---|
| Movie, Continue Watching | `Stopped at 0:36:05 · 1 h 27 min left` | — |
| Movie, other shelves | `Added 3 days ago` / `Released Nov 28, 2026`, or `Never started` | — |
| TV, Continue Watching | `Up next: S2 · E13 · <episode title> · 42 m` (`· 31 min left` instead of the runtime when part-watched) | `12 of 22 watched this season` |
| TV, Start Watching | `Starts with S1 · E1 · <episode title>` (or `Never started` if the title isn't loaded) | `3 seasons` |
| TV, Recently Released | release line, as 2C's card | season / episode count |

---

## 3. Focus and navigation

Zones, top to bottom: **sub-tabs → shelf chips → buttons → bubble row**.

| From | Key | Goes to |
|---|---|---|
| Sub-tabs | ↓ | The selected shelf chip |
| Chips | ← → | Previous / next **enabled** chip. The shelf switches **at once** (no OK): the bubble row swaps, and the spotlight shows the shelf's remembered item (default item 1). Stops at the ends |
| Chips | ↓ | Primary button |
| Chips | ↑ | Sub-tabs (same tab it came from, default Movies/TV Series for the current tab) |
| Buttons | ← → | Between the visible buttons. Stops at the ends |
| Buttons | ↑ | Selected chip |
| Buttons | ↓ | Bubble row, on the current item |
| Buttons | OK | Primary: movie → `play-key(key, true)` (resume) / show → plays the episode named on it (same as 2C's card Play). **From start:** `play-key(key, false)`. **Movie page:** `open-movie(key)`. **Show page:** `open-show(key)` |
| Bubbles | ← → | Previous / next item. **Stops at the ends (no wrap).** The spotlight text and poster update immediately; the backdrop uses the existing 300 ms settle |
| Bubbles | ↑ | Primary button |
| Bubbles | OK | Movie → **Movie page** (`open-movie`). Show → **Show page** (`open-show`). Same as 2C's grid |
| Any | Back | Bubbles / buttons → selected chip. Chips → sub-tabs. Sub-tabs → Home (unchanged) |

- **Entering Library** (from the tab bar, or Back from a Movie/Show page): focus returns to where it was. A fresh start lands on the **bubble row**, current item = remembered cell (default 1) of the remembered shelf (default: Continue Watching, or the first enabled shelf).
- The spotlight **always shows the current bubble**, whichever zone has focus.
- Remember shelf + cell per tab for the session, as today (`orbit_rail_*`, `orbit_cell_*`). A bubble move updates the remembered cell.

**Hover** (air mouse):

- Hovering a chip selects that shelf (same as ← →); hovering a disabled chip does nothing.
- Hovering a button focuses it; hovering a bubble focuses it and moves the spotlight to it.
- Click = OK everywhere.

### 3.1 Focus rects (`tv_nav.rs` → `orbit_tile_rects`, `Page::Library`, landing branch only)

Only visible items get a rect, so indices after a hidden one shift (the existing "only when visible" pattern).

| Index | Rect (x, y, w, h) |
|---|---|
| 0–3 | Sub-tabs + Watching now: unchanged |
| chips | Enabled shelves only: `(110 + 270·shelf, 200, 260, 44)` |
| buttons | Movies: Primary `(660, 640, 280, 64)`, From start `(954, 640, 200, 64)` (only if shown), Movie page `(954 or 1168, 640, 210, 64)`. TV: Primary `(660, 640, 320, 64)`, Show page `(994, 640, 210, 64)`. None when the shelf is empty |
| bubbles | `n` = grid length (≤ 6). `x0 = (1920 − (150·n + 22·(n − 1))) / 2`. Bubble `i`: `(x0 + 172·i + 16, 820, 118, 118)` |

The primary button's width is fixed (280 / 320) and the label is elided inside it if it ever runs long. Don't size buttons to their text, since the rects are fixed.

Replace `orbit_library_nav`'s rail/grid/card logic with the zone table above. Keep `orbit_rail_focus_for_shelf` / `orbit_rail_shelf_for_focus` (now mapping chip index ↔ shelf), and update `go_back` to the new Back order. The **Browse all** branch of `orbit_tile_rects` is unchanged.

---

## 4. New data

In `crates/app/ui/state.slint`, `LibraryLanding` gets two Orbit-only properties:

```slint
in property <[string]> focus-chips;   // "2014", "PG-13", "2 h 3 m", "Sci-Fi, Adventure", "4K · HDR"
in property <string> focus-foot;      // TV footer, "" for movies
```

Also add `callback play-from-start(string);` to `LibraryLanding` if `play-key(key, false)` isn't reachable from the Orbit file. Prefer reusing `Library.play-key`.

Fill them wherever `apply_focus_item` runs for Orbit, from pure helpers in `crates/app/src/orbit/library_rail.rs`:

| Helper | Returns |
|---|---|
| `spotlight_chips(item, is_tv) -> Vec<String>` | Movie: year · content rating · runtime (`2 h 3 m`) · up to 2 genres joined with `, ` · `4K · HDR` / `4K` / `HDR` when known. Show: year range (`2011–2017`, or `2024–` if continuing) · content rating · `N seasons` · up to 2 genres. Skip any part that's missing. Max 5 chips |
| `spotlight_foot(item, fin, is_tv) -> String` | TV Continue Watching with a known season: `12 of 22 watched this season`. Start Watching / Recently Released: `3 seasons` or `10 episodes`. Movies: `""` |
| `spotlight_buttons(item, is_tv) -> Vec<SpotlightButton>` | The visible buttons in order (`Primary`, `FromStart`, `MoviePage`, `ShowPage`), applying the "From start hidden when unwatched" rule |
| `bubble_rects(n) -> Vec<(f32, f32, f32, f32)>` | §3.1 bubble rects, used by `tv_nav.rs` and tested |

`focus.sub-line` already exists. Update `focus_info_for` so Orbit gets the status-line text from §2 (the TV `Up next: …` form is new; the movie lines match 2C).

---

## 5. Files

| File | Change |
|---|---|
| `crates/app/ui/orbit/library.slint` | Replace the landing branch (rail column, 3 × 2 grid, detail card) with `OrbitShelfChips`, `OrbitSpotlight` and `OrbitBubbleRow`. Sub-tabs, Watching now and the Browse all branch stay. Delete the 2C rail/grid/card code once the new branch works |
| `crates/app/ui/orbit/controls.slint` | Add `OrbitShelfChip` (label + count bubble, selected/disabled/focus/hover states) and `OrbitActionButton` (primary/secondary pill). Reuse `OrbitRing` for the poster and bubbles. Remove `OrbitRailRow` if nothing else uses it |
| `crates/app/ui/state.slint` | `focus-chips`, `focus-foot` on `LibraryLanding` (§4) |
| `crates/app/src/orbit/library_rail.rs` | `spotlight_chips`, `spotlight_foot`, `spotlight_buttons`, `bubble_rects` + tests |
| `crates/app/src/bridge/library.rs` | Orbit branch of `apply_focus_item` / `rebuild_orbit_rail`: set `focus-chips`, `focus-foot`, the TV status line. `select_rail_shelf` keeps swapping the grid and calling `apply_focus_item` for the remembered item |
| `crates/app/src/tv_nav.rs` | §3.1 rects, zone navigation, Back order, entry focus on the bubble row, hover |
| `crates/app/src/callbacks.rs` | Wire the buttons: Primary → existing card-Play path, From start → `play-key(key, false)`, Movie page → `open-movie`, Show page → `open-show`. Bubble OK → existing `grid-activated` |
| `ui/stubs/orbit.slint` | Add the new globals/properties so builds without `ui-orbit` still compile |
| `docs/status.md`, `CHANGELOG.md` | Note the new Orbit Library landing |

---

## 6. Commits (in order)

1. `Orbit Library: spotlight data helpers + tests` (`library_rail.rs`, state properties)
2. `Orbit Library: shelf chips, spotlight and bubble row layout` (Slint)
3. `Orbit Library: spotlight buttons wired (Resume/Play, From start, Movie/Show page)`
4. `Orbit Library: focus rects, zone navigation, hover, Back order`
5. `Orbit Library: remove shelf rail / grid / detail card landing`
6. Version bump to **1.8.0** (a feature change), per `GEMINI.md`

---

## 7. Things not to break

- **Classic, Blades and PS5 Library landings:** same shelves, titles and data as now (TV shelf 1 there is still Finish the season when non-empty).
- **Watching now:** the pill, count and overlay.
- **Browse all:** letter column, grid, the random-10 "All" view, `lib_scroll`.
- **Home → Library → Movie/Show page → Back:** Back returns to the same shelf, the same item, and the zone you left from.
- **Backdrop crossfade and tint updates** on every item change.
- **Up Next card, sports alert cards, screensaver** still appear over this page.

---

## 8. Tests

`orbit/library_rail.rs`:

- `spotlight_chips`:
  - movie with everything → 5 chips in order; missing rating/HDR → those chips skipped
  - show → year range, `2024–` for a continuing show, `1 season` vs `6 seasons`
- `spotlight_foot`: `12 of 22 watched this season`; Start Watching → `3 seasons`; movie → `""`
- `spotlight_buttons`:
  - part-watched movie → Primary, FromStart, MoviePage
  - unwatched movie → Primary, MoviePage
  - any show → Primary, ShowPage
- `bubble_rects`: n = 6 → x0 455, first rect x 471, last x 1331 (+ check centring for n = 1, 4); n = 0 → empty
- Existing `rail_for` / `tv_continue` / meta tests still pass

Per `GEMINI.md`, the user runs:

- `cargo test -j 2 -p tvdash-core`
- `cargo test -j 2 -p tvdash -- --test-threads=1`
- Live: `cargo run -j 2 -p tvdash --no-default-features --features ui-orbit -- --windowed --layout tv`
- Final live test with default features.

---

## 9. Done when

- [ ] Orbit Library › Movies shows chips **Continue Watching · Recently Added · Recently Released**, the 440 px spotlight poster with details and **Resume/Play · From start · Movie page**, and the bubble row.
- [ ] Orbit Library › TV Series shows chips **Continue Watching · Start Watching · Recently Released**, episode-segment rings on the spotlight and bubbles, **Resume/Play S·E · Show page**, and the season footer.
- [ ] ← → on the bubble row moves the spotlight and stops at the ends; ← → on the chips switches shelves at once and skips empty ones.
- [ ] ↑ ↓ moves bubbles ↔ buttons ↔ chips ↔ sub-tabs; Back goes bubbles/buttons → chips → sub-tabs → Home.
- [ ] OK on a bubble opens the Movie/Show page; each button does what its label says.
- [ ] Hover and click work on every chip, button and bubble.
- [ ] Nothing moves when the item changes: the title always has room for 2 lines, the summary for 2, and the buttons and bubbles stay put.
- [ ] Empty shelves are dimmed and skipped; all-empty shows `Nothing here yet` and no buttons.
- [ ] Leaving and coming back restores the shelf, item and zone per tab.
- [ ] Classic, Blades and PS5 Library landings are unchanged.
- [ ] Looks right at 1080p, 1440p and 4K in Dark, Stone and Mist.

---

## 10. Open questions (defaults in bold)

| # | Question | Default |
|---|---|---|
| 1 | More than 6 items per shelf? | **No, 6 max**, matching today's fetch limits. Browse all covers the rest |
| 2 | Wrap around at the ends of the bubble row? | **No**, stop at each end |
| 3 | Should Recently Released stay as the third shelf even when it's empty (it shows 0 today)? | **Yes**: dimmed and skipped while empty |
| 4 | A `Trailer` button in the spotlight (Movie page already has one)? | **No** for now: keep the buttons to the three above |
| 5 | Remember shelf/item across restarts (`config.toml`)? | **No**, session only |

---

## Change log

| Date | Change |
|---|---|
| 2026-12-02 | Concept C (Spotlight) chosen over A (Capsule list) and B (Three lanes) to replace 2C (Shelf rail). Defaults accepted: 6 per shelf, empty shelves dimmed and skipped, real counts on the chips, no wrap, A and B cleared from the canvas |
