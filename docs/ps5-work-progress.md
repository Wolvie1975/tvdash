# `feature/ps5_work` — Progress Summary

Branch off `development` (`3f40d2c`), last updated 2026-12-02.

---

## 1. Completed Work

### Feature Activation & Shared Tokens
- Reactivated `ui-ps5` in `default` features (`crates/app/Cargo.toml`).
- Added `PsTheme.highlight` (`#FFD60A`, `crates/app/ui/ps5/theme.slint`) and unified yellow focus (`4px`) and hover (`2.5px`) rings/borders across PS5 buttons, controls, row tiles, cards, and grids.
- Fixed progress bar fills (`x: 0;`) across `home.slint`, `library.slint`, `collections.slint`, and `show.slint` so bars grow from the left instead of centering.

### Home (`ui/ps5/home.slint`, `shell.slint`, `buttons.slint`, `row_tile.slint`)
- Fixed hero `VerticalLayout` sizing/alignment (`height: self.preferred-height; alignment: start;`) and wrapped hero text in a dark translucent glass box (`#050608B8` + `PsTheme.card-border`).
- Removed the duplicate `PsRowLabel` next to the app row.
- Fixed header right-alignment (`width: parent.width - 192px * TvUi.u; alignment: center;`) and replaced Unicode header glyphs with centered `22×22` SVG `Path` icons (`search`, `screensaver`, `sleep`, `theme`).
- Added bottom-card hover highlights (`PsCard.hovered`) and a pill badge + scrim on `JUST ADDED`.

### Apps (`ui/ps5/apps.slint`, `src/tv_nav.rs`)
- Added hover highlight rings on app tiles and fixed focused tile scaling/logo sizing (including Apple TV).
- Added the right-hand `LAST PLAYED` `PsCard` (`388×240`) and switched the grid to 5 columns when `AppsPage.has-last-app` is true (matching `ps5_tile_rects`).

### Collections & Collection Detail (`ui/ps5/collections.slint`, `collection.slint`, `controls.slint`, `shell.slint`, `src/tv_nav.rs`)
- **Collections landing:** Removed the backdrop image (`PsTheme.bg` only), removed the redundant hero block and `"Smart"` poster pill, and made the full page scroll from `y: 136px * TvUi.u`.
- **Collection detail:** Fixed left-column `VerticalLayout` alignment, anchored poster `Rectangle`s to `x: 0; y: 0;` so titles/status sit underneath posters, replaced `#1` number badges with `item.year`, and fixed `PsSegmented` + `Hide watched` alignment.

### Library (`ui/ps5/library.slint`, `src/bridge/library.rs`, `src/callbacks.rs`, `src/tv_nav.rs`)
- Fixed hero `VerticalLayout` stretch, wrapped hero in a translucent glass box, and removed the non-interactive `ON THIS PAGE` box.
- Swapped `Movies` before `TV Series` in `PsSegmented` and removed the `!= "ps5"` exception in `tv_nav.rs`.
- Wired `LibraryLanding.focus-changed(...)` on shelf hover so the hero and backdrop update dynamically.
- **Browse all:** Added the `TV Series · N  ⇄` / `Movies · N  ⇄` toggle pill and wrapped the A–Z filter row in a dark translucent bar (`#050608C4`).
- **Clickable posters:** Added `"shelf1"`, `"shelf2"`, `"shelf3"` to `bridge::select` and updated `lib.on_select` so clicking any PS5 Library card opens its Show or Movie detail page directly.
- Added design reference doc: `docs/new concepts/movie_screens/tvdash-ps5-library-page.md`.

### Movie Page (`ui/ps5/movie.slint`, `shell.slint`, `state.slint`, `src/bridge/movie.rs`, `src/callbacks.rs`, `src/tv_nav.rs`)
- Removed the four `dashboard_ui == "ps5"` movie exceptions so OK/click on a movie in Library, Browse all, Collection detail, Search, and Watching opens `PsMovie`.
- Added `poster` / `has-poster` to `MoviePageState` and populated them in `bridge/movie.rs`.
- Built `PsMovie` (Concept E · Poster hub): 2:3 poster (`380×570`) with progress bar, kicker/title/tech chips/3-line summary, `Play` · `From start` · `Trailer` + `play-meta`, collection progress-ring pill, `Cast & crew` (8-across) / `Extras` (5-across) switch, `TvUi.show-scroll` vertical scrolling, and `ps5_movie_rects`.

### Show Page (`ui/ps5/show.slint`, `src/tv_nav.rs`)
- Rewrote `PsShow` in the Library look:
  - **Hub (`!scrolled`):** Translucent glass hero, `Seasons` / `Extras` switch, 6-across season squares (with `All N seasons` → `PsSeasonPicker` for 7+ s easons), and bottom cue pill.
  - **Episodes (`scrolled`):** Glass hero following `focused-episode` (on remote focus and hover), season switch, 6-across landscape episode cards with `UP NEXT`, watched ticks, progress bars, and `Continue to Season N` card.
- Updated `Page::Show(_)` rects and `scroll_show_to_focus` in `tv_nav.rs` for both states.

### Sports (`ui/ps5/sports.slint`, `box_score.slint`)
- Aligned period scoring headers and rows (`HorizontalLayout { spacing: 4px * TvUi.u; }` with `28px` cells) and widened the upcoming `Away` / `Home` column (`68px`, `18px` muted) so labels don't clip.
- Fixed `Upcoming` / `Live` group header alignment (`height: 34px * TvUi.u; alignment: start;`) and right-aligned the `Updates ~10m` status to `parent.width - 192px * TvUi.u`.
- Wired `Scoreboard.load(...)` when clicking the `Scoreboard` tab with empty groups, and added yellow hover highlights to date stepper buttons, game cards, and filter dropdown rows.

### Settings & Pickers (`ui/ps5/settings.slint`, `shell.slint`)
- Made `Dashboard UI`, `Screensaver clock`, and `Run setup again` buttons `compact: true` centered inside `76px` rows, added `"Preview ›"` to `Preview screensaver`, and added yellow hover highlights.
- Hid the PS5 header and `bottom-fade` on `dashboard_picker` and `clock_face_picker`, and added a `← Back` pill to `clock_face_picker`.

### Startup Animation — D · Line to tile (`src/intro_math.rs`, `src/ps5/intro_frame.rs`, `src/intro.rs`, `ui/ps5/intro.slint`, `ui/ps5/home.slint`, `ui/ps5/shell.slint`, `ui/app.slint`)
- Shared `cl`, `out`, `in_out`, `lerp` in `intro_math.rs` between Orbit and PS5.
- Added `ps5::intro_frame::frame(t, reveal_at, &ROW)` + unit tests (`LOGO = 2.0`, `REVEAL = 2.15`, `TILES = 8`, `center_weight` for horizontal centering across aspect ratios).
- Replaced `PsIntro`'s shimmer track with the radial glow strip, wordmark, and line-to-square art morph driven at 16 ms by `frame_timer` in `intro.rs`, and bound `PsHome` / `Ps5Shell` directly to `Ps5Intro`.

### Changelog
- Added `## Unreleased` entries in `CHANGELOG.md` (version left at `1.5.1`).

---

## 2. Running on Another Computer

1. Make sure the latest changes on `feature/ps5_work` are committed and pushed from the current machine, then pull on the other machine:
   ```bash
   git checkout feature/ps5_work
   git pull
   ```
2. Run the `tvdash` unit tests (only `crates/app` was modified):
   ```bash
   cargo test -j 2 -p tvdash -- --test-threads=1
   ```
3. Run the final live test with default features:
   ```bash
   cargo run -j 2 -- --windowed --layout tv
   ```
