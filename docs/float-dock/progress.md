# Float dock: progress

Last updated: Tuesday, December 29, 2026.

Branch: `feature/float-dock`. The plan is [`float-dock-build-spec.md`](float-dock-build-spec.md); the commit order is in its §15.

## Start here

**v1.25.0 is released**: tested with the default features, built as `releases/tvdash-1.25.0-1.x86_64.rpm`, installed and working, and merged into `development` on 2026-12-24.

Left: the unticked checks on screen below. None of them holds up the release.

## Next: Home update

Implemented 2026-12-29 (awaiting host tests & live check): [`home-update-build-spec.md`](home-update-build-spec.md) on branch `feature/float-homepage-UI-update`.

- Done in working tree:
  - Time card shrinks to fit its text (top right at 1810, 60; 200 px tall, or 430 × 310 with Leaf).
  - Shared `ui/float/card.slint` for Up next and Just added, with dark gradient behind progress bars.
  - Just added card at (1230, 606) with divider and `JUST ADDED` label, deduped by item id against Up next.
  - Live games count card under the time card (`FloatTheme.live-card` `#A63A3A`, 96 px tall), hidden when nothing is live / Sports hidden / filtered / another day / stale > 10 min, fading with an open shelf when Leaf is showing.
  - `on_minute` and Home entry refresh today's full scoreboard (`load("", "all", false)`), sharing `sports::games_due`.
  - Focus targets & full §7 `nav` table (with `added` + ◀ staying put when there are no Up next cards), focus moving from `sports` to `card` if it disappears.
  - Short `m` runtime for Home's hero note and for episodes in `up_next_meta` (leaving `left_note` untouched for Library).
  - Optional `line-height-factor` added to `FitTitle` (default `1`) and set to `0.79` on Float Home's hero title.
- Still needs checking:
  - Unit tests (`ui-float` and full `--bin tvdash`) and live test at 1080p / 1440p / 4K.
  - All §12 visual/interaction items in [`home-update-build-spec.md`](home-update-build-spec.md).

## Done

| Spec commit | What | Commit | Your verdict |
|---|---|---|---|
| 1 | Answers to the open questions | `39c941c` | – |
| 2 | Search removed, UI picker from Settings | `b5bcc95` | – |
| 3 | Icon dock, shelves, time bubble | `87d7c4f` | Looks good |
| – | Memory-capped Cargo commands in the docs | `f9e8ab9` | – |
| 4 | Home | `655e0f6` | Seen in a window |
| 4 | Home fixes: ▼ from the short time card; Up next art keeps its top | `db639d3` | Committed at your request |
| 9, first half | Apps | `7c1ad7b` | Looks good |
| 9, second half | Information | `e965cbf` | Committed at your request |
| 5 | Longer Library shelves for Float, bigger poster cache | `2c3cdc4` | Nothing to see yet |
| 6 | Library: backdrop landing, See all, Browse all | `b89cb94` | Browse all seen in a window |
| 7 | Movie and Show pages; page centred in wide windows | `87ac94b` | Tests pass; looks good on the TV |
| 8 | Collections and collection page | `80a7cbe` | Tests pass; looks good on the TV |
| 11 | Settings: icon row, two columns | `2a5ea34` | Tests pass; looks good on the TV |
| 12 | Startup: the panel folds into the dock | `c725b32` | Tests pass; looks good on the TV |
| 10 | Sports: Scoreboard and Competitions as a guide | `5022100` | Tests pass; looks good on the TV |
| 13 | Cleanup: old parts and the backdrop blur removed; picker and setup previews | `03aac7b` | Tests pass with all dashboards; looks good on the TV |

## Not checked yet

Jason looked at Float on the TV on December 24, 2026: "looks good". The items below were not confirmed one by one.

- [ ] Float's preview (dock, time card, Up next) and description in the dashboard picker and in first-run setup.
- [ ] Backdrops in the other dashboards, now without the blurred copy.
- [ ] Scoreboard: a day with live games (red blocks, the now line behind them, scores bold for the leader), Saturday's 5 leagues with `+N more`, one league alone, 22 college basketball games as a list, the smallest blocks (190 px), long team names on top, Top 25.
- [ ] Scoreboard: ‹ Today › and ↻, the last day, a day without games, what it says without a connection, scores following by themselves every minute.
- [ ] Competitions: 8 days, blocks with and without logos, a day opened as a list, the link buttons, long league names in the tag.
- [ ] Sports: the More › list, the two floodlights in a wide window, scrolling and the fade below 4 or 5 lanes.
- [ ] Startup: with and without a backdrop, the moment the real dock replaces the panel, no jump at the end, a window wider than 16:9, 6 icons (no Sports) and 7, smooth on the TV.
- [ ] Startup with slow Plex (the bar waits at 94 %), a key or click during the logo, the wait and the fold, and Settings › Display › Preview.
- [ ] The other dashboards on screen. They compile and their tests pass.
- [ ] Information: all 8 skies readable, an advisory, and Leaf charging, done, offline and unplugged. No look at it on screen has been reported yet.
- [ ] Library: the title block with a one-line and a two-line title (it must end above the shelf chips), text over light backdrops, the ring on posters, See all's art strip and fading third row, TV bars and "13 of 19 episodes watched" against Plex, the Watching now list.
- [ ] Browse all: the A–Z bar and letter disc after moving them, dragging along the bar with the air mouse.
- [ ] Wide windows (not 16:9): the page, dock and time are centred, and the sky, art and shadows still reach both edges.
- [ ] Movie: one-line and two-line titles, the collection card and its 4 posters, photos and initials, the fade under the 7th row.
- [ ] Show: a long title, Grimm (6 × 22), 20 seasons, one season, Specials, the highlighted episode, bars and ✓ against Plex.
- [ ] Does Plex return cast for shows (F2)? If it doesn't, the Show page has no Cast & crew tab.
- [ ] Collections: the lighter strip above posters, names over real collection posters, the bars, the panel with a long name.
- [ ] One collection: James Bond, one with 200+ movies, one with 10 or more decades (two lines), a long name in the header, Starring filled in.
- [ ] Settings is now the page every dashboard shares (`docs/unified-base/build-spec.md`, step 2). Check the 5 accents, long site addresses, the text field (typing, Enter, Esc, ▲ ▼), the ticker preview and the release notes' line breaks.
- [ ] Settings › Server with someone else watching: Stop, then Press again to stop.
- [ ] Home and Apps on the TV itself. The screenshots were from a window on the desktop.
- [ ] Apps with more than 4 cards + 8 others, so that it scrolls. The usual 12 apps fit without scrolling.

## Commands

Run one at a time, always with this prefix. Without it, a build can use up the memory and close VS Code.

Tests:

```bash
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo test -j 1 -p tvdash --no-default-features --features ui-float -- --test-threads=1
```

All dashboards (default features), for code they share. `--bin tvdash` skips the example programs, which have no tests:

```bash
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo test -j 1 -p tvdash --bin tvdash -- --test-threads=1
```

App in a window (leave out `--windowed` for the TV):

```bash
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo run -j 1 -p tvdash --no-default-features --features ui-float -- --windowed --layout tv
```

If a page still looks like the old one, that window is an older build: close it and run the command again.

## Notes for building the next page

- Follow `crates/app/src/float/apps.rs` or `home.rs`: the page lists `Target { id, rect }`, fills `FloatState`, and handles OK in `activate`.
- Then add the page to `IdPage`, `id_page`, `targets`, `activate_id`, `sync_page` and `page_key` in `crates/app/src/float/mod.rs`, and point its branches in `crates/app/src/tv_nav.rs` (`float_tile_rects`, `activate_tile`) there.
- `tv_nav::tile_rects` runs while `tv_nav`'s state is borrowed, so a page's target list must not call back into `tv_nav`. Read the app state with `try_borrow`.
- Pages with rows in a fixed order use `crates/app/src/float/nav.rs` (`Group`, `Grid`) instead of the nearest-target search. `titles.rs` has the texts, buttons, posters and backdrop of a title; reuse it for Collections.
- Put the default target first in a page's list: focus starts at index 0, also when the data comes later (`Runtime::fresh`).
- Leave `InfoState.hours` at 8 and `InfoState.days` at 5, because other dashboards loop over them. Float has its own lists.
- The shell centres pages in windows wider than 16:9. A layer that must fill the window needs `x: -FloatState.side` and `width: … + 2 * FloatState.side`.
- A page without targets gives focus to the dock (`float::sync`); Information does this without an advisory and Leaf.

## Different from the spec

- Cleanup: the blurred backdrops (`FloatFrost`, `src/float/frost.rs`) are gone too, not only the old components. Nothing showed them any more, but every dashboard still made them.
- Sports: the ring is on the edge of a block, as in the picture, not 5 px outside it: neighbours are only 6 px away.
- Sports: the date stepper is only on Scoreboard. The chips start with the leagues that have games that day; `More ›` lists the others.
- Sports: "Next day" on a day without games always goes one day on; the next day with games isn't known.
- Sports: a day opened as a list has `‹ All days` next to the tabs, for the mouse.
- Scoreboard: today's scores load again every minute while a game is on or due. They only changed with ↻ before.
- Startup: a key or click also skips the fold, not only the logo. If Home's data isn't there yet, Home appears as soon as it is.
- Startup: the panel has no shadow while it folds; the dock's shadow and border fade in over 0.3 s after it lands. A big blurred shadow on every frame could make it stutter on the TV.
- Settings: the ticker's sources and choices are option rows like the rest, with one live preview. The latest headlines per source, which the shared ticker pane lists, aren't shown.
- Settings: Accent is the app theme, as before, but now has an effect in Float. The dark theme is Galaxy blue, so that one looks the same as until now. The other dashboards change with it, as they always did.
- Settings: release notes are broken into lines in Rust, and long versions go on in a second block.
- Settings opens on the section shown last, not always on Display. Run setup again only shows when first-run setup is enabled, as before.
- Settings: stopping a stream takes two presses.
- One collection: the summary and stars come from the collection's own movie list, not from a second request per movie.
- "Next" is a movie stopped halfway, otherwise the first one not watched, in the order on screen.
- Without decade buttons the posters start at y 130 instead of 196. The order and Hide watched start over each time a collection opens.
- Collections sort without "The", "A" and "An".
- Movie and Show share `crates/app/src/float/detail.rs`. The Show page asks Plex for the cast separately and hides the tab when there is none, so F2 needs no answer first.
- Movie titles shrink from 84 to 64 px before they take two lines, so long ones aren't cut off.
- Extras rows are 104 px high, as in the picture; the 78 px in the table are for the cast.
- 6 episodes fit in full, not 7: the 7th fades out at the panel's edge.
- ◀ from the panel goes back to the button you came from. OK on the open season goes to its episodes.
- Start watching stays at 10 titles instead of up to 60: they are the week's picks, saved until Monday. Continue watching is at most 30, movies and TV together (Plex).
- Information's data is in `FloatState` (`info-…`), like Home's and Apps', not in a separate `FloatInfoState`.
- The forecast is fetched for 6 days instead of 5: "next 5 days, starting tomorrow" needs one more. Other dashboards still show 5 with today.
- Rain bars are to scale: 60 px is 100 %. In the picture 70 % already fills them.
- Apps was built before commits 5–8, and commit 9 is split in two.
- On Apps, the dimmed row that hints at more apps runs to y 862 (the dock's top edge) instead of 842.
- Focusing a shelf chip opens it at once by remote, but only after 0.35 s with the pointer. Otherwise the way from the posters up to the buttons would change the shelf.
- Watching now opens a list over the page. It had no list at all in Float before, only invisible focus.
- An episode in Continue watching shows its show's year and summary, not its own. The show and its episode counts are fetched separately, so they appear a moment later.
- Without a backdrop yet, the page shows the plain background instead of the previous title's art.
- Browse all's A–Z bar starts at y 58 instead of 50 (782 high, a letter every 27.1 px), so its focus ring clears the time bubble. The letter disc sits 10 px further left.
