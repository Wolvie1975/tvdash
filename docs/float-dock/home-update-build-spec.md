# Float Home update: build spec for a coding agent (2026-12-29)

**What it is:** four changes to Float's Home page. The time card shrinks to fit its text, a live games card sits under it, a Just added card ends the Up next row, and a few details are tidied. Nothing else in Float changes.

- **Base:** `development` at `7d378ca` (v1.29.1). Branch: `feature/float-homepage-UI-update`.
- **Replaces** the time card, Up next and focus parts of [`float-dock-build-spec.md`](float-dock-build-spec.md) §4. The rest of that spec still applies, above all its ground rules (§2.1).
- **Pictures:** [`concepts/`](concepts/), a `.png` and its `.dc.html` markup per state. Canvas: https://claude.ai/artifact/Se9Lmb8SFsmJhAMAEJebpg, page **Home · open space**.
- All sizes are px at **1920 × 1080**, scaled by `TvUi.u`. "76 / 700" means font size / weight. "(1230, 606, 250 × 140)" means x, y, width × height.
- Paths starting `src/` and `ui/` are under `crates/app/`.

| Picture | State |
|---|---|
| `FloatHome-live` | Games live, Leaf not charging |
| `FloatHome-live-leaf` | Games live, Leaf charging |
| `FloatHome-quiet` | Nothing live |

---

## 1. Decisions

| Topic | Decision |
|---|---|
| Time card | As small as its text allows. It covered the actor's face on some backdrops |
| Live games | A card right under the time card, the same width. It works like Metro's Sports live tile |
| Nothing live, or Sports hidden in Settings | **No card and no placeholder** |
| Just added | One card at the end of the Up next row |
| The rest of the open space | Stays open, for the artwork |

This changes one earlier rule: Home had **no sports**. Now it has this one card and nothing more.

### 1.1 Where the build differs from the pictures

**Follow this table, not the pictures.**

| Picture shows | Build this | Why |
|---|---|---|
| Title, bar and buttons up to 46 px lower than today | Leave the hero where it is: line at y 257, bar at y 315, buttons at y 370 | The buttons must stay clear of the open shelf (y 482) |
| `Added today · 1 h 52 m` | `2026 · 1 h 52 m`, or `S2 · E5` for an episode | The card's data has no date added |
| A drawn figure and mountains | The hero's real backdrop, as today | Placeholder art |

Titles, games, scores, weather and Leaf numbers are sample data.

---

## 2. What was checked in the code

| # | Fact | Where |
|---|---|---|
| C1 | The time card is always 430 wide, and 220 or 340 high | `ui/float/home.slint`, `time-card` |
| C2 | Its focus rect is always 340 high. At 220 it would end above the buttons, and ▼ would go to them | `CARD` in `src/float/home.rs` |
| C3 | Live games are already there for every dashboard: `Scoreboard.live-cards`, with teams, scores, league and status | `ui/state/sports.slint`, `src/bridge/sports.rs` |
| C4 | Metro's tile uses `Scoreboard.live-lines`: ready-made text, all lower case | `ui/metro/home.slint`, `sports-live` |
| C5 | **Scores don't refresh on Home.** `on_minute` only calls `sports::refresh` on the Sports page, and that also requires the Scoreboard tab | `src/float/mod.rs`, `src/float/sports/mod.rs` |
| C6 | `live-cards` follows the day and league picked on the Scoreboard, so after choosing one league it no longer counts every game | `src/bridge/sports.rs` |
| C7 | Just added is loaded for every dashboard, and Float can already open it | `HomeState.just-added`, `open_just_added` in `src/float/mod.rs` |
| C8 | The dock's Sports shelf already uses `#A63A3A` when games are live | `sports_tiles` in `src/float/shelf.rs` |
| C9 | Wide artwork on Home's cards is already done (v1.29.0) | `src/bridge/home.rs` |

---

## 3. Time card

Its top right corner stays at **(1810, 60)**. It shrinks to the left and upward.

| Part | Spec |
|---|---|
| Width | The widest of the three lines + 66, at most **430**. With the Leaf part: always 430 |
| Height | **200**. With the Leaf part: **310** |
| Look | Radius 44, `frost`, 1 px `frost-border`, as today |

Positions inside the card. Every line starts at x 33:

| Line | y | Height | Text |
|---|---|---|---|
| Time | 29 | 74 | 92 / 300, tracking −3, centred in its box. The font's own line is taller than 74: don't clip it |
| Date | 117 | 26 | 20 / 500 |
| Weather | 147 | 24 | 18 / 400. Elided only when the card is at 430 |
| Divider | 191 | 1 px | Leaf only |
| Leaf % and target | 210 | 31 | 22 / 700 and 18 / 600, as today |
| Leaf bar | 255 | 26 | 364 wide, as today |

- Measure with each line's `preferred-width`. Don't bind a line's width to the card's while the card's width depends on that line: that is a binding loop.
- The width may change when the minute or the weather changes. Don't animate it.
- The ring and the click area follow the card's real size.

## 4. Live games card

**Shown when** `SportsSettings.tab-visible` is on **and** at least one game is live. It also needs today's full list: `Scoreboard.is-today`, and no league filter (`Scoreboard.show` is `""` then, also after asking for `"all"`).

| Part | Spec |
|---|---|
| Place | 20 px under the time card: y **280**, or y **390** with the Leaf part. Right edge at x 1810 |
| Size | The time card's width × **148** |
| Look | Radius 36, fill `#A63A3A`. Add it to `FloatTheme` as `live-card` and use it in the dock's Sports shelf too (C8) |
| Count | (33, 18): `3`, 64 / 300, tracking −2, in a 54 px high box |
| Label | 16 px right of the count: `games` over `live now`, 20 / 700, 24 px per line. `game` when there is one |
| Game | y 84: `Knicks 88 – 81 Celtics`, 19 / 700. Without scores: `Knicks vs Celtics` |
| Under it | y 110: `NBA · Q4 3:05 · 1 of 3`, 16 / 400, `#F7DEDE`. With one game, leave out `1 of 1` |

- Game and Under it are 66 px narrower than the card, one line each, elided.
- Use `Scoreboard.live-cards` (`away.short`, `away.total`, `home.short`, `home.total`, `league`, `status`), not `live-lines` (C4).
- **Every 4 s** it goes to the next live game, in the Scoreboard's order. It pauses while the card has focus or the pointer is on it. It doesn't run with one game, or when Home isn't on screen.
- When the list gets shorter, keep the position inside it (`mod`, as Metro does).
- **OK or click:** Sports › Scoreboard. That is what `Action::Sports("scoreboard")` does today; reuse it.
- **An open dock shelf** starts at y 482 and would cover the lower part of this card when the Leaf part is showing. In that case, fade the card out while the shelf is open (`FloatState.open`, 160 ms, like Up next) and set `visible: false`, so the pointer can't hit it. Without the Leaf part it ends at y 428 and stays.
- **Startup:** it moves and fades with the time card (`FloatIntro.card-dx`, `card-hide`).

### 4.1 Keeping the scores fresh

Without this the card shows scores from when the app started (C5).

- While Home is on screen and Sports is on, check every minute (`on_minute`). Load when a game in today's list is live, or should have started by now. This is `sports::refresh`'s own rule, minus its tab check.
- Also load when Home opens and the list is older than 60 s, and when the date changes.
- Home always asks for **today, all leagues**: `Scoreboard.load("", "all", false)`. After visiting Home, the Scoreboard therefore starts on today with all leagues again.
- Never start a load while one is running. If a load fails, keep the last list; after 10 minutes without a successful load, hide the card.
- No other timers, and no loading while another dashboard is in use.

## 5. Just added card

| Part | Spec |
|---|---|
| Divider | (1200, 606), 1 px × 140, `#FFFFFF40` |
| Label | (1230, 570): `JUST ADDED`, 16 / 700, tracking 2, `accent` |
| Card | (1230, 606, 250 × 140), radius 26. The same card as Up next, without a progress bar |
| Title | `just-added.title`, 19 / 700, one line, elided |
| Line | `up_next::up_next_meta` of `bridge::just_added_item()`, 16 / 400. Put it in `FloatState` as `home-added-line` |

- Shown when `HomeState.just-added.visible`, and the title isn't already one of the Up next cards: `build_up_next` fills empty places with recently added titles. Otherwise the divider, label and card are all gone.
- With fewer than 4 Up next cards it **stays at x 1230**.
- OK opens its page with `open_just_added`.
- It fades with Up next while a shelf is open, and rises with it at startup.
- It stays in the dock's Library shelf too.
- Draw Up next and Just added with **one** shared card component, not a copy.

## 6. Small fixes

| What | Change |
|---|---|
| Up next progress bars | A dark fade behind the bar, only on cards that have one: from `#000000B3` at the bottom to clear at 45 % of the height |
| Time left | Use `m` everywhere on Home. Today the hero's note and episodes say `min`, movies say `m`. Hero: use `whats_on::short_runtime` for Home's note only; `left_note` is also used by Library, so leave that one. Episodes: change `up_next_meta` |
| Two-line titles | The lines are too far apart: about 87 px at 64 px text. Aim for 69. The title's bottom edge stays at y 257 and the kicker follows its top |

- `up_next_meta` is shared, so `S1 · E1 · 8 m left` shows in the other dashboards' Up next as well. It is the only change outside Float.
- For the title, first check whether Slint 1.19.1 can set a line height on `Text`. If it can, add it to `FitTitle` as an option that is off by default. **If it can't, skip this fix and say so.** Don't build your own line breaking for it.

## 7. Focus

New targets: `sports` and `added`. Order: hero buttons · `card` · `sports` · `up:0–3` · `added`.

| From | Key | Goes to |
|---|---|---|
| Last hero button | ▶ | Time card, also when the sports card is nearer |
| Time card | ◀ | Last hero button |
| Time card | ▼ | Sports card; without it, Just added; without that, the nearest Up next card |
| Sports card | ▲ | Time card |
| Sports card | ◀ | Last hero button |
| Sports card | ▼ | Just added; without it, the nearest Up next card |
| Up next, last card | ▶ | Just added |
| Just added | ◀ | Last Up next card |
| Just added | ▲ | Sports card; without it, the time card |
| Just added | ▼ | Dock |

- Without any card in the bottom row, ▼ from the time card or the sports card goes to the dock.
- If the sports card disappears while it has focus, focus goes to the time card.
- Put these moves in `home::nav`. With the sports card showing, `CARD` must use its real height (200 or 310) so the two don't overlap. Without it, keep the 340 (C2).
- Default and Back stay on the first hero button.
- Hover = focus on both new cards.

---

## 8. Files

| File | Change |
|---|---|
| `ui/float/home.slint` | Time card size, sports card, Just added, bar fade |
| `ui/float/card.slint` | New: the card Up next and Just added share |
| `ui/float/state.slint` | `home-added-line`, plus what the sports card needs |
| `ui/float/theme.slint` | `live-card` |
| `src/float/home.rs` | Targets, `nav`, `sync`, `activate`, tests |
| `src/float/mod.rs` | `on_minute` for Home; share `open_just_added` and the Scoreboard action with Home |
| `src/float/sports/mod.rs` | The "a game is on or due" rule, usable from Home |
| `src/float/shelf.rs` | `live-card` colour |
| `src/up_next.rs` | `m` for episodes, and its test |
| `ui/shared/fit_title.slint` | Only if §6 turns out to be possible |
| `CHANGELOG.md`, `docs/float-dock/progress.md` | Under *Unreleased*; what was done and what still needs checking |

Don't bump the version. Don't run Cargo: Jason does (`GEMINI.md`).

## 9. Commits, in order

1. `Float Home: time card fits its text`
2. `Float Home: Just added after Up next`
3. `Float Home: live games card under the time`
4. `Float Home: keep live scores fresh`
5. `Float Home: bar fade, time left, title lines`

## 10. Tests to write

- Targets don't overlap and stay above y 842, for every mix of: Leaf on or off, sports on or off, Just added on or off, 0, 1 and 4 Up next cards.
- Every row of the §7 table, plus the cases where a card is missing. The existing `arrows_follow_the_spec` expects ▼ from the card to go to `up:3`: that is now only right without Just added.
- `targets_stay_apart_and_above_the_dock` wants everything outside Up next above y 482. Exempt `added`, and `sports` when the Leaf part shows, because both are hidden while a shelf is open.
- The sports card is off when: nothing is live, Sports is hidden, another day is picked, one league is picked.
- Just added is off when its title is already in Up next.
- The game text with scores, without scores, with one game and with several.
- The refresh rule: a live game, a game that should have started, only finished games, a new day, a load already running.
- `up_next_meta` for an episode: `S1 · E1 · 8 m left`.

## 11. Commands for Jason

One at a time:

```bash
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo test -j 1 -p tvdash --no-default-features --features ui-float -- --test-threads=1
```

```bash
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo run -j 1 -p tvdash --no-default-features --features ui-float -- --windowed --layout tv
```

`up_next_meta` is shared, so before merging also run all dashboards:

```bash
systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=14G choom -n 1000 -- nice -n 10 \
  cargo test -j 1 -p tvdash --bin tvdash -- --test-threads=1
```

## 12. Done when

- [ ] The time card is only as wide as its text, with short and long weather lines, in 12 h and 24 h.
- [ ] The sports card is always exactly as wide as the time card, 20 px under it.
- [ ] With games live, the count matches the Scoreboard, and the score changes on Home without opening Sports.
- [ ] The card disappears when the last game ends and when Sports is turned off, and focus is never lost.
- [ ] After picking one league or another day on the Scoreboard, Home counts all of today's games again.
- [ ] Leaf charging: the sports card slides down, ends above Just added, and hides while a shelf is open.
- [ ] Just added opens the right page for a movie and for an episode.
- [ ] Progress bars are readable on bright artwork.
- [ ] Startup still ends without a jump.
- [ ] Everything works by remote, air mouse and gamepad, at 1080p, 1440p and 4K.
- [ ] Other dashboards look the same, apart from `m` in Up next.
