# tvdash: new top menus for PS5, River and Cinematic (build spec for a coding agent, 2026-12-23)

**Why:** PS5, River and Cinematic all have the same menu today: a row of plain words top left and a clock top right. Each gets its own.

| UI | New menu | Jason's pick |
|---|---|---|
| **PS5** | **Drop sheet.** One pill, `Home ⌄`. Opening it drops a panel with a big card per section | Concept C |
| **River** | **Upstream.** The menu is a small river: seven stops on a line, lit up to where you are | Concept A |
| **Cinematic** | **Letterbox.** The menu sits in a black widescreen bar across the top | Concept B |

- **Base:** `development` at `3038139` (v1.23.0). Suggested branch: `feature/top-menus`.
- **Concepts:** [`concepts/`](concepts/), a `.png` and its `.dc.html` markup per state. Every element is inline-styled in px at 1920 × 1080; read the markup for any size not given here. Titles, times and weather are sample data, and backdrops are placeholder gradients.
- **Only the menus change.** Where the page under a menu differs from the app today, the app is right.
- Sizes are px at **1920 × 1080**, scaled by `TvUi.u`.

| File | Shows | Section |
|---|---|---|
| `PS5Menu-closed` | Pill only | §3.1 |
| `PS5Menu-open` | Sheet open, Home is the current section | §3.2 |
| `PS5Menu-open-focus` | Same, remote focus moved to Library | §3.4 |
| `RiverMenu-home` | Tonight is current | §4 |
| `RiverMenu-library` | Library is current, line lit up to it | §4 |
| `RiverMenu-focus` | Remote focus is on the menu | §4.3 |
| `CinematicMenu-home` | Top and bottom bars | §5 |
| `CinematicMenu-library` | Top bar only | §5.2 |
| `CinematicMenu-focus` | Remote focus is on the menu | §5.3 |

---

## 0. Decisions

| Topic | Decision |
|---|---|
| Menu per UI | Jason's picks, above |
| Hover | Anything hoverable gets the hover colour effect, like remote focus (standing rule for every UI) |
| Sections and their order | Unchanged in each UI |
| Scrolling | None. Every section fits on screen in all three menus |

**Defaults chosen in this spec** (Jason can change any of them):

| Topic | Default |
|---|---|
| PS5 Screensaver, Sleep timer, Theme buttons | Move from the header into the sheet, as a row under the cards |
| PS5 Search button | Removed from the header. Jason doesn't use search, and the button looks dead anyway: it calls `tab-clicked(6)`, which `Tab::from_index` doesn't map. The Search page and Home's empty-state Search button stay |
| PS5 switching | Moving inside the sheet does **not** change the page; OK does. River and Cinematic switch as you move, as they do today |
| Cinematic bottom bar | Only on pages with room for it (§5.2) |
| Detail pages | River and Cinematic keep today's `‹ Library` / `‹ Collections` line instead of the menu |

---

## 1. What the code does today

Checked at `3038139`. Paths are under `crates/app/`.

| # | Fact | Where |
|---|---|---|
| T1 | PS5 header: tabs, 4 icon buttons, weather, clock, in one 56 px strip at y 44. Its opacity follows `Ps5Intro.header` during the intro | `ui/ps5/shell.slint` "3. Header" |
| T2 | River menu: `NavLink` row at y 56; replaced by `‹ Back` when `is-detail` | `ui/river/shell.slint` |
| T3 | Cinematic menu: `NavLink` row at y 68; clock block 300 × 100 at y 44 | `ui/cinematic/shell.slint` |
| T4 | Remote focus on the menu is `ShellState.bar_focused` → `TvUi.bar-focused`. In the bar, ◀ ▶ switch the page at once, ▼ or OK leaves | `src/tv_nav.rs` `key()` |
| T5 | `Tab::next` / `prev` order: Home, Apps, Information, Library, Collections, Sports, Settings | `src/shell_tv.rs` |
| T6 | `tab-clicked(idx)` clears `bar_focused` and switches. Indexes: 0 Home, 1 Apps, 2 Library, 3 Collections, 4 Sports, 5 Settings, 7 Information | `src/tv_nav.rs` |

### 1.1 Bugs to fix as part of this

These make the River and Cinematic menus unreliable with the remote today. The new menus depend on the fixes.

| # | Bug | Fix |
|---|---|---|
| B1 | **River: the menu can't be used by remote.** ▲ sets `bar_focused`, but the `"river"` block in `key()` runs first, so ◀ ▶ still move the river line and OK still plays the hero | Skip that block's ◀ ▶ and OK while `bar_focused` is true |
| B2 | **River: ▼ can't leave the menu.** `leave_bar_to_page` returns early when `tile_rects` is empty, and River's always is | For River, clear `bar_focused` even with no rects. Keep the early return for the other UIs |
| B3 | **River and Cinematic: ◀ ▶ jump around the menu.** T5's order isn't the order drawn, so ▶ from Home goes to Apps, skipping past Library, Collections and Sports | Per-UI order (§2.1) |
| B4 | **River and Cinematic don't show that the menu has focus.** Neither reads `TvUi.bar-focused` | Focus looks in §4.3 and §5.3 |

---

## 2. Shared changes

### 2.1 Order per UI (`src/shell_tv.rs`)

River and Cinematic draw: **Home (River: Tonight), Library, Collections, Sports, Apps, Information, Settings**. Every other UI keeps the current order.

- Add an ordered tab list per UI and make `next_tab` / `prev_tab` walk it, skipping tabs where `tab_shown` is false and stopping at the ends.
- `ShellState` has no access to the config, so pass the order in, or store it on `ShellState` when the dashboard UI is set or changed.
- Tests: River order forwards and back, with Sports shown and hidden; the default order unchanged; the existing `home_arrows_tab_bar_and_service_launch` test still passes.

### 2.2 Data for the menus

The menus use only what already exists: `TvUi.screen`, `TvUi.bar-focused`, `SportsSettings.tab-visible`, `Dash` clock and weather, and the globals in §3.3. No new commands or fetches.

---

## 3. PS5: drop sheet

### 3.1 Closed (`PS5Menu-closed`)

Header strip: x 96 to 1824, y 40, h 64.

| Element | Spec |
|---|---|
| Section pill | Left. h 64, r 32, padding 0 26, `PsTheme.glass`. Label 30 / 600 `text`, gap 14, chevron 24 px, stroke 2.4: `M5 9l7 7 7-7` closed, `M5 15l7-7 7 7` open |
| Label | Name of the current section (`eff-tab`). On the Search page: `Search` |
| Detail pages | The existing `‹ Back` pill stays, left of the section pill, gap 16. The section pill shows the parent section |
| Right | Weather 26 `sub`, then clock 30 / 500 `text`, gap 28. Nothing else |

Remove the tab row and the four `PsIconButton`s from the header. Leave the `PsIconButton` component in place if anything else uses it.

### 3.2 Open (`PS5Menu-open`)

Drawn **above** the page and **below** the header strip, so the pill, weather and clock stay on top of the sheet.

| Element | Spec |
|---|---|
| Dimmer | Full screen, `#050608` at 60 %. Click = close |
| Sheet | x 0, y 0, 1920 × 440, `#14171C`, bottom corners r 36 |
| Cards | Row at x 96, y 136, 1728 wide, gap 16, h 200, equal widths (7 cards ≈ 233; 6 when Sports is hidden) |
| Card | r 20, padding 22, `#262A31`. Icon 40 px top left; name 28 / 600 near the bottom; hint 19 / 400 below it, one line, elided |
| Current section's card | Fill `PsTheme.text`, content `PsTheme.on-light` |
| Actions | Row at x 96, y 356, gap 16: **Screensaver · Sleep timer · Theme**. h 56, r 28, padding 0 26, `glass`, 26 px icon, label 22 / 500 |

- Card order: Home, Apps, Information, Library, Collections, Sports, Settings (as today).
- Icons: the 24-grid paths are in the markup. Slint `Path` has no `<rect>` or `<circle>`, so convert those to path commands. Reuse the existing `screensaver`, `sleep` and `theme` glyph paths.
- Action callbacks are the ones the header buttons call now: `Dash.open-screensaver()`, `SleepState.open-picker()`, and the `Dash.set-theme(…)` cycle. Screensaver and Sleep timer close the sheet first. Theme keeps it open so the change is visible.
- Action labels: `Sleep timer · Off` or `Sleep timer · <SleepState.label>`; `Theme · <name>`.

### 3.3 Card hints

| Card | Hint | Empty |
|---|---|---|
| Home | `HomeState.whats-on.title` when `has-item` | `What's on` |
| Apps | `Last: ` + `AppsPage.last-app-name` when `has-last-app` | `All your apps` |
| Information | `Dash.weather-temp`, `Dash.weather-condition` when `weather-on` | `Weather and Leaf` |
| Library | `Movies and TV` | |
| Collections | `A to Z` | |
| Sports | `<n> live` when `Scoreboard.live-lines` isn't empty | `Scores, events` |
| Settings | `Display, server` | |

### 3.4 Focus and input

**`bar_focused` means "the sheet is open"** in PS5, so nothing else in the shell has to learn a new state. Add a `menu_focus` index (Rust state → `TvUi.menu-focus`): cards first in drawn order, then the three actions. It starts on the current section each time the sheet opens.

| Input | Sheet closed | Sheet open |
|---|---|---|
| ▲ from the top of a page | Opens the sheet | From an action → the card above it. On a card → nothing |
| ◀ ▶ | Page | Moves within the row, no wrap, **page doesn't change** |
| ▼ | Page | From a card → actions. From an action → closes |
| OK | Page | Card → goes to that section and closes (same path as `tab-clicked`). The current section's card on a detail page goes to that section's landing page. Action → runs it |
| Back | As today | **Only closes the sheet**, focus returns where it was |
| Click the pill | Opens | Closes |
| Click outside | | Closes |

- `key()` checks `is_back` before `bar_focused`, so today Back would jump to Home. In PS5 with the sheet open, handle Back first.
- Closing must also work on pages with no `tile_rects` (Information). `leave_bar_to_page` returns early there, so PS5 needs its own close that always clears `bar_focused`.
- Focused card or action: 4 px `PsTheme.highlight` outline, 4 px offset (`PS5Menu-open-focus`). Draw it as a sibling behind the card.
- Hover: fill `PsTheme.highlight`, content `on-light`, 120 ms. Hover doesn't move `menu_focus`.

### 3.5 Motion

Sheet slides down from y −440 to 0 and the dimmer fades in, both 220 ms ease-out. Closing is 160 ms. Once closed, the sheet must not take clicks. The startup animation still fades in the header strip through `Ps5Intro.header`, and the sheet is always closed during it.

---

## 4. River: Upstream

### 4.1 Layout (`RiverMenu-home`, `RiverMenu-library`)

| Element | Spec |
|---|---|
| Line | y 71, h 2, x 0 to 1340. `ink` at 35 %, fading to transparent over its last 20 % |
| Lit part | Same y and height, `accent`, x 0 to the current stop's centre |
| Stops | Centres at x `104 + i × 190`, y 72. i = 0 … 6 |
| Stop, current | 20 px dot, `accent`; 7 px halo of `accent` at 20 %; soft 24 px `accent` glow |
| Stop, passed | 10 px dot, `accent` |
| Stop, ahead | 10 px dot, `muted` |
| Label | Left edge 12 px left of the stop's centre, y 100, 22 px. Current 700 `ink`; others 400 `#B4B8CA` |
| Hit area | 180 × 76 from (centre − 12, y 60) |
| Clock | Unchanged |

- Stops: **Tonight, Library, Collections, Sports, Apps, Information, Settings.** With Sports hidden there are 6 stops at the same spacing, and the line ends 96 px after the last one.
- Use `RiverTheme.accent` everywhere so the Accent setting still works.
- The menu ends at y 136. River's focused block starts at `max(124, line-y − 420)`, which is y 220 or lower with today's line heights (640 to 780), so nothing collides.
- Library, Collections and other view pills stay where they are now.
- Detail pages: keep the current `‹ Library` / `‹ Collections` link. No line, no stops.

### 4.2 Motion

When the section changes, the lit part grows or shrinks to the new stop and the dots change size, 260 ms ease-out (the same as the main river). There is no Reduce motion setting in these UIs yet, so nothing to check for.

### 4.3 Focus and hover

- **Menu focused** (`bar-focused`, `RiverMenu-focus`): the current dot gets a 4 px `ink` ring with a 5 px `bg` gap in place of its halo.
- While the menu is focused, the river line below must not look focused too: drop the Now point's glow to 40 %.
- **Hover:** label and dot go to `accent`, 120 ms.
- ▲ from the page enters the menu; ◀ ▶ switch section; ▼ or OK returns to the page (B1 to B3).

---

## 5. Cinematic: Letterbox

### 5.1 Top bar (`CinematicMenu-home`)

| Element | Spec |
|---|---|
| Bar | x 0, y 0, 1920 × 138, solid `#000000` |
| Items | From x 92, full bar height, padding 0 4, gap 48, centred vertically. `CinematicTheme.sans` 20 px, uppercase, 4 px letter-spacing |
| Current | 600, `accent`, with a 4 px `accent` underline on the bar's bottom edge, as wide as the item |
| Others | 500, `soft` |
| Clock | Right edge 1824, centred vertically. `serif` 56 / 300 `ink`, then the note in `sans` 18 `soft` on the same baseline |
| Clock note | Home: `PM` (weather is already in the footer). Other pages: `PM · 41° Cloudy`, elided at 260 px. No AM/PM in 24-hour mode |

- Items: **Home, Library, Collections, Sports, Apps, Information, Settings** (Sports only when `tab-visible`). Write the labels in capitals; Slint has no text-transform.
- The bar replaces the old nav row and the 300 × 100 clock block.
- On detail pages the bar stays. `‹ Library` / `‹ Collections` and the breadcrumb sit inside it, centred vertically, at their current sizes.
- The Library and Sports sub-tabs (y 150 to 192) start 12 px under the bar. Move both rows down 10 px so they don't crowd it.

### 5.2 Bottom bar

138 px, solid `#000000`, from y 942 to 1080.

| Pages | Bottom bar |
|---|---|
| Home, Apps, Information, Sports, Movie | **Yes.** Their content ends above y 942 and their footers fall inside the bar |
| Library, Browse all, Collections, Collection, Show, Settings | **No.** Their lists run below y 942 |

- Draw it behind page content and above the backdrop, so footers stay on top.
- Home: the Up next progress line moves onto the bar's top edge, full width, h 3 (`ink` at 18 %, `accent` for the watched part). No progress → no line.
- Going between pages with and without it: slide 138 px in or out, 200 ms ease-out.

### 5.3 Focus and hover

- **Menu focused** (`bar-focused`, `CinematicMenu-focus`): the current item gets an `accent` at 16 % block the full height of the bar, 20 px wider than the item on each side.
- While the menu is focused, the page's own button loses its ring.
- **Hover:** text goes to `accent`, 120 ms.

### 5.4 Startup animation

The intro's letterbox bars are already 138 px (`bar-h` in `ui/cinematic/intro.slint`). On reveal they shrink to 0 today. Now they should **stay and become the menu bars**:

- Top bar: stays at 138. `NOW SHOWING` fades out and the menu and clock fade in on the same black.
- Bottom bar: the intro always opens onto Home, so it stays at 138 too. Its caption fades out and Home's footer fades in.
- Everything else in the intro is unchanged.

---

## 6. Files

```text
crates/app/
├─ src/shell_tv.rs           # tab order per UI (§2.1), menu_focus + tests
├─ src/tv_nav.rs             # B1–B3, PS5 sheet keys, push menu-focus
├─ ui/state.slint            # TvUi.menu-focus; callbacks to toggle the sheet and close it
├─ ui/ps5/shell.slint        # header strip
├─ ui/ps5/menu.slint         # new: PsMenuSheet
├─ ui/river/shell.slint      # mount the new menu
├─ ui/river/menu.slint       # new: RiverMenu
├─ ui/river/river.slint      # Now point glow while the menu is focused
├─ ui/cinematic/shell.slint  # bars, clock, back link
├─ ui/cinematic/menu.slint   # new: CinematicMenu
├─ ui/cinematic/{home,library,sports}.slint   # progress line, sub-tab offset
└─ ui/cinematic/intro.slint  # bars stay (§5.4)
```

## 7. Task list

Commit after each step.

1. **Shared:** tab order per UI, B1 to B3, tests.
2. **River:** menu, focus, motion.
3. **Cinematic:** top bar, bottom bar, focus, intro.
4. **PS5:** header strip, sheet, `menu_focus`, keys, actions, motion.
5. **Check** at 1080p, 1440p and 4K, with Sports shown and hidden, by remote and by mouse.

Follow `GEMINI.md`: don't run Cargo builds or tests yourself; give Jason the `-j 2` commands. To try one UI at a time:

```bash
cargo run -j 2 -p tvdash --no-default-features --features ui-river -- --windowed --layout tv
```

Use `ui-cinematic` or `ui-ps5` for the others, then finish with default features. Jason decides the version bump.

## 8. Done when

- [ ] Each menu matches its concept PNG at 1080p; nothing overlaps at 1440p or 4K.
- [ ] **River, by remote only:** ▲ reaches the menu, ◀ ▶ step through it in the order drawn, ▼ and OK return to the page, and the river line doesn't move while the menu has focus.
- [ ] **Cinematic, by remote only:** ◀ ▶ step through in the order drawn, and it's clear when the menu has focus.
- [ ] **PS5:** ▲ opens the sheet; moving in it doesn't change the page; OK goes there; Back only closes it. It also opens and closes on Information.
- [ ] PS5 Screensaver, Sleep timer and Theme work from the sheet.
- [ ] Hiding Sports removes it from all three menus with no gap.
- [ ] Hover shows the colour effect on every menu item.
- [ ] Accent settings recolour the River and Cinematic menus.
- [ ] Cinematic's startup bars settle into the menu bars with no jump.
- [ ] Metro, Orbit, Float, GNOME and Googlebook menus behave exactly as before.
