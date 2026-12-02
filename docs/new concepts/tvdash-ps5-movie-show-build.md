# tvdash — PS5 Movie page + Show page — Build spec (rev. 2026-12-01)

Applies to the **PS5 Dashboard UI** (`ui/ps5/`), branch `feature/ps5_work`. Adds a PS5 **Movie page** (none today) and redraws the PS5 **Show page** in the look the Library page already uses (`docs/…/tvdash-ps5-library-page.md`). **Replaces §5 of `tvdash-ps5-a-build.md`.**

**Design canvas:** https://claude.ai/artifact/7TFUvQwFXoVHZbG36u5FvD, page **PlayStation-inspired**

| Board | Section |
|---|---|
| E · Poster hub (row "Movie page · two more concepts") | §2 Movie page (**chosen**) |
| Show · Hub (row "Movie & Show pages · Library look") | §3.2 Show · Hub |
| Show · Episodes (same row) | §3.3 Show · Episodes |

Movie · Cast & crew, Movie · Extras and F · Cinema + sheet were not chosen. Movie E's **Extras** tab isn't drawn; §2.3 defines it from the same parts. Titles, names and art on the boards are placeholders.

All sizes are **1920 × 1080 design units** × `TvUi.u`. Safe area 96 / 54.

---

## 0. Decisions

| Topic | Decision |
|---|---|
| Look | Same as PS5 Library: full-screen backdrop with `scrim-left` + `scrim-bottom`, `PsPillButton`, `PsSegmented`, 20 px card radius, titles **below** square art, **`PsTheme.highlight` (#FFD60A) focus**: 4 px ring, 5 px offset; 2.5 px on hover |
| Movie page | Concept **E · Poster hub**: 2:3 poster left, text on the backdrop (no glass box), collection as a slim pill, one row of cast below |
| Show page | **Hub** (show-level glass hero + season squares) and **Episodes** (glass hero follows the focused episode, season switch, 6-across episode cards). `ShowPageState.scrolled` switches between them, as today |
| Data | **No new Rust data.** Movie uses `MoviePageState` (already filled by `bridge/movie.rs` for Orbit / Classic / Blades). Show uses `ShowPageState`; show extras already arrive as a season tab with key `"extras"` (`bridge/library.rs` `on_show_extras`, `show_extras_tab`) |
| Opening a movie | **OK on a movie opens the Movie page in PS5 too.** Today four places skip it when `dashboard_ui == "ps5"` (§4.1); remove those checks |
| Scrolling | Vertical only |
| No Shuffle, no Star | As everywhere |

---

## 1. Shared pieces

Reuse what PS5 already has; nothing new in `theme.slint`.

| Piece | From | Use here |
|---|---|---|
| `PsPillButton` | `buttons.slint` | Primary h72 `text` fill / `on-light` ink; secondary `glass`; compact h52 |
| `PsSegmented` | `controls.slint` | Tab switches (h56 track, options h46) |
| Glass hero box | Library §4 | `#050608B8`, 1 px `card-border`, radius 20, padding 28 / 32 / 30 (Show only) |
| Square card | Library shelf 2 / 3 | 268 or 200 square art r20 at `x: 0; y: 0;`, title 22 / 600 + sub 18 `muted` **below** |
| Landscape card | Library shelf 1 | 268 × 216 r20, art + `scrim-bottom`, title + right label inside the bottom, 5 px progress (`x: 0;`) |
| Bottom fade | `PsTheme.bottom-fade` | 140 px at the bottom of every scrolling area |
| Chips | new local `PsChip` in `movie.slint` | h36 r18 `glass`, 18 `sub`, padding 0 × 16 |

Focus is drawn as a **sibling behind** the element (`x: -9px`, size + 18, radius + 9), as on the Library page, because art clips its children.

---

## 2. Movie page (`ui/ps5/movie.slint`, `PsMovie`) — board "E · Poster hub"

Bound to `MoviePageState`. Header: `‹ Library` pill (or `‹ Collections` / `‹ Search`, from the page it was opened from) + tabs with **Library** underlined.

### 2.1 Layout

| Part | Spec |
|---|---|
| Backdrop | `MoviePageState.backdrop` full screen in `Ps5Shell` (add `if TvUi.screen == "movie" && MoviePageState.has-backdrop: Image { … }` next to the show line), same scrims. No backdrop → `tint` glow (as Library's fallback) |
| Poster | x 96, y 150, **380 × 570**, r22: the movie's poster (use `collection-poster`'s image path: the bridge already loads posters; add `poster` / `has-poster` to `MoviePageState` only if it isn't there — §5 Q1). 8 px progress strip along its bottom edge (`progress`, `accent` on `#FFFFFF24`), hidden when `progress == 0` |
| Text column | x 532, y 150, w1292 |
| Kicker | `kicker` 20 / 600, 1.4 tracking, `accent` (`MOVIE · 2019 · PG-13 · 1 H 52 M`) |
| Title | 80 / 600, −2 tracking, line-height 1.02, one line, elide |
| Chips | `tech-chips` as `PsChip`, gap 10, 18 below the title |
| Summary | 22 / line-height 32, `sub`, **w900, fixed 3 lines** (96), 20 below the chips |
| Buttons | 26 below: **▶ `play-label`** primary (initial focus) · **From start** (only `show-from-start`) · **▶ Trailer** (only `has-trailer`) · then `play-meta` 20 `sub` (`40 min left · ends at 11:12 PM`) |
| Collection pill | 26 below, only `in-collection`: h64 r32 `#050608B8` + 1 px `card-border`; 40 px ring (`collection-watched` / `collection-total` as an arc in `accent` on `#FFFFFF38`) · `collection-title · collection-position` 20 / 600 · `N of M watched` 18 `muted` · `›` |
| Switch | x 96, y 770: `PsSegmented` **Cast & crew · `cast-count`** \| **Extras · N** (Extras option only when `extras` isn't empty); right of it, the crew line 18 `muted`: `Directed by … · Written by …` from `crew` |
| Cast | x 96, y 846: rows of **8**, 200 × 200 r20 photo (initials 50 / 300 on `tint` when `!has-photo`) · name 20 / 600 · character 16 `muted`, both elided; column gap 22, row gap 32. Cast is up to 20 → 3 rows; the lower area scrolls |

### 2.2 Scrolling

The page is one `Flickable` (content top = 0). Focus in cast row 1 keeps the page at the top; focus in row 2 or 3 scrolls so that row sits 120 above the bottom (200 ms ease-out), like Library shelves. ↑ from cast row 1 scrolls back to the top.

### 2.3 Extras tab (not drawn; same parts)

Switch on **Extras**: the crew line becomes `N extras · trailers first · OK plays in mpv`; the cast area shows **5 across 16:9 cards** 328 × 184 r20 (gap 22): thumb + `scrim-bottom`, kind chip top-left (`TRAILER` in `accent` / `on-accent`; other kinds `#050608CC` / `text`), duration chip bottom-right, ▶ disc in the centre; title 20 / 600 + kind 16 `muted` below. OK → `play-extra(key)`; Back after it plays returns to that card.

### 2.4 Focus

| From | ← → | ↓ | ↑ |
|---|---|---|---|
| Buttons (Play · From start · Trailer) | along the row | collection pill (if shown), else the switch | header |
| Collection pill | — | switch | Play |
| Switch (Cast & crew · Extras) | changes the tab at once (`set-tab`) | first cast photo / first extra | collection pill or Play |
| Cast / extras grid | within a row (no wrap) | next row, same column (clamped) | previous row; from row 1 → the switch |

OK: Play → `play()` · From start → `play-from-start()` · Trailer → `play-trailer()` · pill → `open-collection()` · person → `search-person(name)` · extra → `play-extra(key)`. Back: grid → switch → Play → the page it came from (focus on the movie that opened it).

### 2.5 Focus rects (`ps5_movie_rects` in `tv_nav.rs`)

Same pattern as the other UIs' `*_movie_rects`: conditional items only when visible, indices shifted.

| Index | Rect (1080p units) |
|---|---|
| 0 Play | x 532, y 462, w 232, h 72 |
| 1 From start | x 780, y 462, w 214, h 72 (only `show-from-start`) |
| 2 Trailer | next, w 204 (only `has-trailer`) |
| 3 Collection pill | x 532, y 560, w = laid-out width, h 64 (only `in-collection`) |
| 4 / 5 Switch options | x 101 / next, y 775, h 46, widths from `PsSegmented` |
| 6… Cast | x 96 + c × 222, y 846 + r × 300 − scroll, 200 × 200 (8 per row) |
| 6… Extras | x 96 + c × 350, y 846 + r × 262 − scroll, 328 × 184 (5 per row) |

> Take button widths from the laid-out `PsPillButton`s if the Library page already does that; otherwise give the three pills these fixed widths in `movie.slint` so the rects can't drift.

---

## 3. Show page (`ui/ps5/show.slint`, `PsShow`, rewritten) — boards "Show · Hub", "Show · Episodes"

Bound to `ShowPageState` (unchanged). Backdrop: the existing `if TvUi.screen == "show"` image in `Ps5Shell`. Header: `‹ Library` + tabs, Library underlined. `PsSeasonPicker` stays for 7+ seasons (§3.3).

**Seasons list:** `ShowPageState.seasons` minus the `"extras"` entry (`rating-key == "extras"`), which the bridge appends when the show has extras. Extras count = `extras-count`.

### 3.1 The glass hero (both states)

x 96, y 150, w1000, glass box (§1). Inside: kicker 20 / 600 `accent` · title 64 / 600 (−1.5, one line, elide) · meta 22 `sub` · summary 21 / line-height 27, **fixed 2 lines** (54) · optional progress row (440 × 6 bar + text 20 `sub`) · buttons 22 below.

### 3.2 Hub (`!scrolled`)

| Part | Spec |
|---|---|
| Hero | kicker `UP NEXT · ` + `up-next` uppercased (or `TV SERIES`) · `title` · `meta` · `summary` · progress row when `can-resume` (`up-next-progress`, text = `up-next` + `trailer-meta`-style time left; reuse what Classic shows) · **▶ Resume `up-next`** / **▶ Play `up-next`** (initial focus) · **From S1 · E1** · **▶ Trailer** (only `has-trailer`) |
| Switch | y 588: `PsSegmented` **Seasons · N** \| **Extras · `extras-count`** (Extras only when > 0). Right: hint 18 `muted` `OK on a season opens its episodes` |
| Season squares | y 676, **6 across** 268 × 268 r20, gap 24: season poster (from `SeasonColumnData.poster` cache; fallback tint gradient + `fallback-label`), `UP NEXT` chip (`accent`) on the season holding `up-next-key`, 5 px progress at the bottom (`fraction`); below: `title` 22 / 600 + `progress` 18 `muted`. **7+ seasons:** 5 squares + a `glass` square **All N seasons** → `PsSeasonPicker` |
| Cue | x 96, y 1010: compact pill **↓ Season N episodes** (N = the up-next season) |

OK on a season square → `select-season(key)` + `scrolled = true`, focus on that season's up-next episode (else E1). OK on **Extras** → `select-season("extras")` + `scrolled = true`.

### 3.3 Episodes (`scrolled`)

| Part | Spec |
|---|---|
| Dim | `#05060859` over the backdrop (slightly darker than Hub) |
| Hero | **follows the focused episode** (`focused-episode`), like Library's hero follows the focused card: kicker `title` uppercased + ` · ` + `num` (+ ` · UP NEXT` when it's `up-next-key`) · title = episode `title` · meta = episode `meta` · summary = episode `summary` (2 lines) · **▶ Resume / ▶ Play** (`can-resume`) · **From start**. No progress row (the card shows it) |
| Switch | y 540: `PsSegmented` with **Season 1 … Season N** + **Extras · n** (when present); selected = `selected-season`. **7+ seasons:** the 5 seasons around the selected one + **All N seasons** (opens `PsSeasonPicker`). Right: `season-summary-line` 18 `muted` (`8 episodes · 2 watched · 6 left · 5 h 52 m`) |
| Grid | y 624, **6 across** landscape cards 268 × 216 r20, gap 24: `thumb` (fallback tint), `scrim-bottom`, `num · title` 20 / 600 + right label 16 `sub` (`meta` length, or `N m left` when `can-resume`) inside the bottom; `UP NEXT` chip top-left on the up-next episode; watched tick (32 disc, `#050608B3`) top-right when `watched`; 5 px progress when `0 < progress < 1` |
| Last slot | When `next-season-key != ""`: `glass` card **`next-season-label` ›** (`Continue to Season 3 ›` 22 / 600 + episode count 17 `muted`) → `select-season(next-season-key)` |
| Extras | `select-season("extras")` already fills `episodes` with the extras (kind · duration in `meta`); same cards, no UP NEXT / ticks. OK plays the extra (existing path) |
| Scroll | Hero and switch stay put; only the grid scrolls (viewport y 624 → 1080, bottom fade). Focused row kept fully visible (row pitch 240), 200 ms |

`ShowPageState.focused-episode` must update on **focus**, not only on OK, so the hero follows the remote (§5 Q2).

### 3.4 Focus

| State | Map |
|---|---|
| Hub | Buttons ← → · ↓ switch · ↓ season squares (← → no wrap) · ↓ cue pill. ↑ reverses; ↑ from buttons → header |
| Episodes | Hero buttons ← → · ↓ switch (← → changes season at once) · ↓ grid (6 per row; ↓ ↑ by rows; ↑ from row 1 → switch) |
| Back | Episodes → Hub (focus on that season's square) → the page it came from |

OK on an episode card → `play-episode(key, can-resume)`; hero **From start** → `play-episode(focused key, false)` from 0.

### 3.5 Focus rects (`ps5_tile_rects`, `Page::Show(_)`, replaces today's)

| State | Index | Rect |
|---|---|---|
| Hub | 0 Resume / Play | x 128, y 444, w 300, h 72 |
| | 1 From S1 · E1 · 2 Trailer | next along the row (Trailer only `has-trailer`) |
| | switch options | y 593, h 46 |
| | seasons | x 96 + c × 292, y 676, 268 × 268 (6, or 5 + All N) |
| | cue pill | x 96, y 1010, h 52 |
| Episodes | 0 Resume / Play · 1 From start | x 128, y 406, h 72 |
| | switch options | y 545, h 46 |
| | episodes | x 96 + c × 292, y 624 + r × 240 − scroll, 268 × 216 (+ the Continue card) |

---

## 4. Wiring

### 4.1 Let PS5 open the Movie page

Remove the PS5 exceptions so PS5 behaves like the other UIs:

| File | Today | Change |
|---|---|---|
| `src/callbacks.rs` ~668 `on_open_movie` | `if ui == "ps5" { PlayRatingKey … return; }` | delete the branch |
| `src/callbacks.rs` ~854 `cp.on_play_item` | `&& ui != "ps5"` | drop the condition |
| `src/callbacks.rs` ~1190 `w.on_select` (Search) | `&& ui != "ps5"` | drop the condition |
| `src/tv_nav.rs` ~2266 (Library select) | `&& ui != "ps5"` | drop the condition |

Home (What's On, Up next) keeps playing directly, as in every UI.

### 4.2 Shell and navigation

- `ui/ps5/shell.slint`: `is-subpage` and the Library tab underline include `"movie"`; add `if TvUi.screen == "movie": PsMovie { focused-idx: … }` and the backdrop `Image` (§2.1).
- `src/tv_nav.rs`: `ps5_tile_rects` → `Page::Movie => ps5_movie_rects(laptop)` (§2.5); `Page::Show(_)` rects per §3.5 for both states; scroll offsets read from `TvUi.show-scroll` as the other UIs do.
- Back targets and "focus on the movie that opened it" come from the existing `Page::Movie` handling (shared).

---

## 5. Open questions (defaults in bold)

| # | Question | Default |
|---|---|---|
| 1 | Movie poster: `MoviePageState` has `collection-poster` but no movie poster. Add `poster` / `has-poster`? | **Add them** (the bridge already has the poster in the image cache); until then show the backdrop cropped 2:3 |
| 2 | Does `focused-episode` update on focus today, or only on OK? | **On focus** (PS5 calls a small `focus-episode(key)` if needed) |
| 3 | Crew on the Movie page is a text line (not focusable), so you can't search a director. OK? | **Yes** (as drawn); add crew to the cast row later if missed |
| 4 | Show Hub with 1 season | **Skip the Hub**: open straight in Episodes? Default **no**, keep both states for consistency |

---

## 6. Files

```text
crates/app/
├─ src/callbacks.rs        # remove 3 PS5 movie exceptions (§4.1)
├─ src/tv_nav.rs           # remove 1 exception; ps5_movie_rects; Show rects (§2.5, §3.5)
├─ src/bridge/movie.rs     # poster / has-poster (Q1) if added
└─ ui/
   ├─ state.slint          # MoviePageState.poster / has-poster (Q1)
   └─ ps5/
      ├─ movie.slint       # new: PsMovie, PsChip (§2)
      ├─ show.slint        # rewritten: Hub + Episodes (§3)
      └─ shell.slint       # movie screen, backdrop, subpage / tab underline (§4.2)
```

## 7. Task list

Follow `GEMINI.md` (one commit per step; `cargo` commands to the user, `-j 2`). Dev loop: `cargo run -j 2 -p tvdash --no-default-features --features ui-ps5 -- --windowed --layout tv`.

1. **Wiring:** remove the four PS5 exceptions; shell screen + backdrop for `movie` (§4).
2. **Movie page:** `movie.slint` layout, chips, collection pill, cast rows, Extras tab, scrolling, rects (§2).
3. **Show Hub:** glass hero, switch, season squares, All N seasons, cue, rects (§3.2).
4. **Show Episodes:** hero following focus, season switch, episode grid, Continue card, extras, rects (§3.3).
5. **Polish:** yellow focus everywhere; hover = 2.5 px highlight; 1080p / 1440p / 4K; Back targets; `CHANGELOG.md` (Unreleased). Don't bump the version.

## 8. Done when

- [ ] In PS5, OK on a movie in Library, Browse all, a Collection page, Search and Watching now opens the PS5 Movie page; Home still plays directly.
- [ ] Movie page matches board E: poster with progress, kicker / title / chips / 3-line summary, Play · From start · Trailer with `play-meta`, collection pill only when in a collection, Cast & crew and Extras.
- [ ] OK on a cast member opens Search with their name; extras play in mpv and Back returns to the card.
- [ ] Show Hub matches its board; OK on a season opens Episodes on that season; Extras appear only when the show has them.
- [ ] Episodes: the hero follows the focused episode; season switch works; 7+ seasons use All N seasons; Continue to Season N works.
- [ ] Nothing scrolls sideways; focus is the yellow ring everywhere; works by remote alone at 1080p, 1440p and 4K.

---

## Change log

| Date | Change |
|---|---|
| 2026-12-01 | Spec created from the approved boards: Movie page = **E · Poster hub**; Show page = **Hub** + **Episodes** in the Library look. Replaces §5 of the PS5 build spec; removes the PS5 "play movies directly" exceptions |
