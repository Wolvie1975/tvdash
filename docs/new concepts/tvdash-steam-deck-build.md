# tvdash — Steam Deck layout ("Control Deck") — Design + build spec (2026-12-06)

A new **Deck layout** for tvdash. The Steam Deck runs Fedora, is docked to an external monitor and is used like a desktop. **tvdash's UI lives on the Deck's own 1280 × 800 screen** and the **external monitor is the content display**: Plex (mpv) and the streaming apps (Brave) play there, full screen. The Deck screen works as the control panel and remote for whatever is on the monitor.

It has its own look, **Control Deck**: a hardware panel with chunky raised buttons, green readout windows, an orange accent and, on the media pages, a cream "insert card".

**Design canvas:** https://claude.ai/artifact/TjQBAHsuS6qgSsn4fS2STJ ("tvdash Steam Deck Sidekick concepts")

| Board | Section |
|---|---|
| C · Control Deck | §4 Home |
| Screensaver · Car dash (night) / (day) | §11 (spec: `tvdash-car-dash-screensaver.md`) |
| Deck Library · List + detail (chosen) | §5.1 Movies |
| Deck Library · TV Series tab | §5.2 |
| Deck Collections (chosen · index cards) | §5.3 |
| Deck Movie page (chosen · spec sheet + insert card) | §6.1 |
| Deck Show page (chosen · track listing) | §6.2 |
| Deck Collection page (chosen · track listing by decade) | §6.3 |
| Deck Apps (chosen · radio presets) | §7 |
| Deck Sports · Scoreboard (green stadium board) / Competitions | §8 |
| Deck Settings (manual card + switches), › Screens picker, › Screensaver face picker | §9 |
| Startup · Ignition storyboard + animated | §10 |
| TV screensaver · Car dash · Up Next / Clock | Not this spec (`tvdash-car-dash-screensaver.md` Part A) |

All titles, numbers, team names, players and outputs on the boards are **sample data**. Sizes below are **Deck design pixels at 1280 × 800** (multiply by a `DeckUi.u` scale, normally 1.0).

---

## 0. Ground rules (apply to every Deck page)

1. **Vertical scrolling only. No horizontal scrolling anywhere.** Rows that could grow sideways (recent apps, recent Plex, posters) are fixed-count; long lists scroll down.
2. **Focus rings are never clipped.** Any scrolling list or grid has inner padding at least as wide as its focus ring (3 px ring → ≥ 7 px padding on each side), so the first, last and edge items show the full ring. This was a fix on Library and applies everywhere.
3. **Hover = focus** (mouse) with the same orange ring; **click/tap = OK**. Touch targets ≥ 44 px.
4. **First tap acts.** A tap on a control does its job straight away, including on the screensaver and on Apps presets. No "select first, then confirm" unless a page says so.
5. **No Search page.** Search is dropped for the Deck.
6. **No sports on Home.** Sports lives on its own page.
7. No Shuffle, no Star. Followed teams come from the MyNewsFeed DB follows (read-only), as on the TV.
8. Slint 1.18 limits: no blur, no 3D, no shaders, **no dashed strokes** (use solid hairlines or dot rows), **no skew**, no text glow (use a soft shadow rectangle behind, or pre-rendered images).
9. Per `GEMINI.md`: don't run cargo yourself; give the user the per-crate test commands.

---

## 1. Decisions

| Topic | Decision |
|---|---|
| Hardware | Steam Deck, Fedora (assumed GNOME on Wayland, like the laptop), docked to a monitor, mouse + keyboard + touch. No gamepad support needed |
| Screens | tvdash UI on the Deck panel (`eDP-1`, 1280 × 800); content full screen on the monitor (e.g. `DP-1`). Changeable in Settings › Screens (§9.2) |
| Look | Control Deck (own look, not a skin of Orbit/Classic/PS5) |
| Navigation | Right-hand side column: **Home · Library · Apps · Sports · Settings**, current page lit orange |
| Library | List + detail, with a **Movies · TV Series · Collections** switch |
| Detail pages | Shared left column (poster + green readouts + play buttons) + cream insert card in the middle |
| Apps | Radio presets: tap a preset = open it on the monitor at once |
| Sports | Green stadium board for Scoreboard and Competitions |
| Settings | Owner's-manual card with inline switches and small segmented controls; bigger choices open a picker page |
| Screensaver | Analog car dash while something plays on the monitor (`tvdash-car-dash-screensaver.md`) |
| Startup | Ignition: bulb check, needle sweep, two revs, launch (~3.4 s) |

---

## 2. Layout, screens and windows

### 2.1 Config

```toml
[display]
layout = "auto"            # "auto" | "tv" | "deck"
deck_ui_output = "eDP-1"   # where tvdash's window goes in the Deck layout
deck_content_output = ""   # empty = first output that isn't deck_ui_output
deck_unplugged = "pause"   # "pause" | "play_on_deck" — what to do if the content screen disappears
```

- Command line override: `tvdash --layout deck` (wins for that run).
- A Cargo feature `ui-deck` builds the Deck UI (default **off** until it's ready; `ui/stubs/` gets the new globals so other builds compile).

### 2.2 Detecting the Deck (pure, tested)

`layout = "auto"` picks **deck** when all of these are true:

- `/sys/class/dmi/id/board_vendor` is `Valve` **or** `product_name` is `Jupiter` (LCD) / `Galileo` (OLED);
- the `deck_ui_output` is connected and on;
- at least one **other** output is connected (the content screen).

Otherwise it falls back to `tv` (today's behaviour). Keep the decision a pure function `decide_layout(dmi, outputs, config) -> Layout` with unit tests for each case, the same way the old auto-layout doc proposed.

The Deck panel is native portrait (800 × 1280) but GNOME presents it rotated. Use the **logical** size GNOME reports, expected 1280 × 800.

### 2.3 Placing windows

- **tvdash window:** full screen on `deck_ui_output` (winit `Fullscreen::Borderless(Some(monitor))` chosen by connector name).
- **mpv and Brave:** full screen on the content output, using the existing **`tvdash-windows@jcarpio` GNOME extension** (`org.tvdash.Windows` → `Fullscreen(id, monitor)`), the same path split-view spike 2 tested. Map connector names → monitor index at start-up and whenever outputs change.
- **Content screen unplugged while playing:** `pause` (default) pauses mpv / leaves Brave paused; `play_on_deck` moves playback full screen onto the Deck panel, and the Deck UI comes back when it stops.
- **Spike first (M0):** on the Deck, confirm (1) the extension loads, (2) mpv and Brave land on the monitor, (3) the tvdash window stays on the panel when Brave opens, and (4) touch on the panel maps to the panel (`gsettings`/Settings › Displays › touchscreen mapping if not).

### 2.4 Input

- Mouse and touch drive everything (hover = focus, tap = OK).
- Keyboard: arrows move focus, Enter = OK, Esc/Backspace = Back, F12 = "Back to tvdash" (closes the open app on the monitor), as on the TV.
- Focus maps are simple per page (lists + a few buttons), so `deck_nav.rs` should cost much less than a TV skin's `tv_nav.rs` table. Prefer layout-driven focus order (rows top-to-bottom, left-to-right) over hand-placed rects where Slint allows.

---

## 3. Shared look (tokens and components)

### 3.1 Colours

| Token | Value | Use |
|---|---|---|
| `bg` | `#24272D` | Page background |
| `panel` | `#2F333A` | Side column, panels, list rows |
| `panel-2` | `#2A2E34` | Inner panels |
| `line` | `#3A3F47` | 2 px panel borders |
| `well` | `#1B1E22` | Insets, progress tracks, segmented-control backs |
| `text` / `text-2` | `#F1F3F6` / `#B8BEC8` | Text |
| `accent` | `#FF8A3D` (gradient `#FF9A55 → #F27A2A`, shadow `#8A3E10`, ink `#2A1406`) | Active nav, main buttons, focus ring, progress |
| `accent-text` | `#FFA066` | Kickers (MOVIE, NEXT UP …) |
| `lcd-bg` / `lcd-text` / `lcd-label` / `lcd-off` | `#0E1712` / `#92E8A8` / `#63B07A` / `#1E3325` | Readout windows, Sports board |
| `paper` / `ink` / `ink-2` / `paper-line` | `#EDE5D2` / `#2A2620` / `#6A6152` / `#D9CFB8` | Insert cards |
| `paper-accent` | `#E2702A` (focus ring on paper), `#3E8A55` (ticks/switch on) | Insert cards |
| `live` / `upcoming` / `final` | `#FF6B57` / `#FFA066` / `#8E96A2` | Sports status |
| `danger` | bg `#3A1F1F`, text `#FF8A80` | Quit tvdash |

Fonts: **Inter** (UI), **JetBrains Mono** (readouts, insert cards, numbers), both bundled.

### 3.2 Components

| Component | Spec |
|---|---|
| `RaisedButton` | Radius 14–18, gradient `#4C525C → #3C414A`, bottom shadow `0 5–6 0 #16181C`, 1 px top highlight `#FFFFFF24`. Pressed: move down 3 px, shadow 2 px. Active/primary variant = accent gradient |
| `Readout` | `lcd-bg`, 2 px `line` border, inner shadow, radius 12–14. Mono label 11–12 px `lcd-label` letter-spacing 2, value 20–36 px bold `lcd-text` |
| `SegmentBattery` | 10 cells in a 2 px `lcd-text` outline with a nub. Lit `lcd-text`, the partial cell at 55 %, off `lcd-off` |
| `Switch` (dark) | `RaisedButton`-styled toggle segments, or `SegmentedSwitch`: `#15171A` tray, 2 px border, active segment = accent |
| `InsertCard` | `paper`, radius 10, 1 px inner `#D6CCB4` line, mono 13–14 px `ink`, section headers bold letter-spacing 2 with a 2 px `ink` rule, rows split by 1 px `paper-line`, bottom fade to `paper` when it scrolls |
| `PaperSwitch` | 52 × 28 pill: on `#3E8A55`, off `#CFC5AE`, knob `#FFFDF7` with `0 2 0 #8F887A` |
| `PaperSegment` | `#E2D8C2` tray; selected segment `#E2702A` with `#FFFDF7` text |
| `JumpColumn` | 30–56 px wide `well` column of small buttons (A–Z, seasons, decades, sections), selected = accent |
| `FocusRing` | 3 px `accent` (dark surfaces) or `paper-accent` (paper), plus a 4 px `bg` gap for raised tiles. Never clipped (rule 0.2) |
| `SideColumn` | 132 px wide, `panel`, 2 px `line`, radius 22, padding 16, 5 equal `RaisedButton`s (Home, Library, Apps, Sports, Settings), current = accent with `aria-current` |

### 3.3 Page frame

Every page: padding 24, the content column (`flex: 1`), gap 20, then the `SideColumn` on the right. The content column is **1080 px** wide.

---

## 4. Home — Control Deck

Board: **C · Control Deck**.

| Area | Rect / size | Contents |
|---|---|---|
| Readouts | Top, 116 px tall, 3 equal (gap 14) | **TIME** `05:58` · **WEATHER** `41°F RAIN 3P` · **LEAF · CHARGING** `68%` + `SegmentBattery` + `FULL ~7:40P`. Leaf from `InfoState` (Information section); idle/off shows `—` and `NO CHARGE SET` / `NOT SET UP`. No sports readout |
| Grid row 1 | 4 × `RaisedButton`, gap 16 | The **last 4 apps used** (same list as Quick switch's Apps tab). Tap = open on the monitor |
| Grid row 2 | 4 tiles | The **last 4 Plex items played**: poster 92 px wide, kicker (`PLEX · PLAYING` in accent for the one playing, else `PLEX` / `PLEX · MOVIE`), title, `S2 · E5` or `2019 · 1h 52m`, progress bar. Tap = resume on the monitor |
| Playback strip | 232 px tall | `ON THE MONITOR · PLEX` (or the app's name for Brave), title + S/E, `31:12 / 54:05`, 10 px progress bar, then **−10**, **Pause/Play** (80 px accent circle), **+10**, spacer, **Skip intro** (only when a Plex intro marker is active), **Sleep timer**, **Stop**. For Brave apps: Pause/±10 hidden; **Close app** instead of Stop |
| Nothing playing | | The strip shows `NOTHING ON THE MONITOR` and the Up Next item with a **Play** button (from `AmbientState.up-next-*`) |

---

## 5. Library

Library has a **Movies · TV Series · Collections** `SegmentedSwitch` at the top left. **Movies is the default.**

### 5.1 Movies (list + detail)

Board: **Deck Library · List + detail (chosen)**.

- Top bar (64): switch, **Sort · A–Z** button (A–Z / Recently added / Year), spacer, `Readout` `MOVIES 1,912`.
- **List** (470 px incl. the A–Z column): letter header (`N`, accent-text), rows 66 px (poster 34 × 50, title 16/600, `2019 · 1h 52m` 13 px, progress bar when started, `✓ Watched` in `lcd-text`). Inner padding `2 7 0` (rule 0.2). Scrolls down.
- **A–Z column** 30 px: `#` + A–Z, 27 equal rows, current letter = accent. Tap = jump.
- **Detail panel** (rest): poster 190 × 285, kicker `MOVIE`, title 28/700, meta line, summary (4 lines, fade), progress + `1:14:05 watched · 37:55 left`; buttons **Resume on monitor** (accent, flex), **From start**, **Trailer**, **Details** (→ Movie page §6.1). Unstarted: **Play on monitor**.
- Browse rule from the TV carries over: with no letter picked, "All" shows **10 random titles in A–Z order**; a letter shows that letter's titles.

### 5.2 TV Series

Board: **Deck Library · TV Series tab**. Same layout. Readout `TV SERIES 148`. Rows show `3 seasons · 30 episodes` and a badge: `6 new` (accent pill) or `✓ Watched`. Detail: kicker `TV SERIES`, `2019–2023 · 3 seasons · TV-14 · Drama`, summary, a **Next up** box (`S1 · E8 · "Low Water"`, progress, `12:20 watched · 35:40 left · 6 unwatched`), buttons **Resume S1 · E8 on monitor**, **Show page** (→ §6.2), **Trailer**.

### 5.3 Collections (index cards)

Board: **Deck Collections (chosen · index cards)**. Switch on Collections, **Sort · A–Z**, readout `COLLECTIONS 64`.

- Each collection is an `InsertCard`-style **index card** with a letter tab on top: name (18/700), `48 FILMS · 1937–2019`, `12 OF 48 WATCHED` (or `✓ ALL WATCHED` in `#3E8A55`), and a fixed strip of up to **5 posters** (58 × 87) plus `+N`. Cards stack vertically (gap 30 for the tab), A–Z column on the right. Tap = open the Collection page (§6.3).

---

## 6. Detail pages

All three share a **left column (300 px)** and a middle area (762 px) with an `InsertCard`. A **‹ Back** button (`‹ Movies` / `‹ TV Series` / `‹ Collections`) sits top-left of the middle area.

### 6.1 Movie page

Board: **Deck Movie page (chosen · spec sheet + insert card)**.

| Left column | |
|---|---|
| Poster | 300 × 360 |
| Readouts (2 × 2) | `RUNTIME 1:52:00` · `LEFT 37:55` · `YEAR 2019` · `ENDS 7:52P` (end time if resumed now) |
| Buttons | **Resume on monitor** (accent, 60 px); **From start** + **Trailer** (50 px). Unstarted: **Play on monitor** + **Trailer** |

| Insert card (scrolls) | |
|---|---|
| Header | `NORTHERN LINE` (28/700), `1H 52M · PG-13 · DRAMA · 2019` |
| Summary | Full Plex summary |
| Progress | Bar + `WATCHED 1:14:05 of 1:52:00 · 37:55 left` row |
| Collection | `COLLECTION  Northern Line Collection · 3 movies ›` (tap → §6.3); row hidden if none |
| Cast & crew | Wrapping chips (`Actor Name`, `Director` …, `+10`). Tap a chip → that person's movies in the library (list page, same pattern as §5.1, or skip in v1, see §14) |
| Extras (below the card) | 2 × 2 `RaisedButton`s: `▶ Trailer 2:21`, `▶ Behind the scenes 8:04` … (Plex extras). Tap = play on the monitor |

### 6.2 Show page — track listing

Board: **Deck Show page (chosen · track listing)**.

- **Left column:** poster; readouts `SEASONS 3` · `UNWATCHED 6` · `NEXT S1·E8` · `LEFT 35:40`; **Resume S1 · E8 on monitor**; **From start** + **Trailer**.
- **Insert card:** `HARBOR LIGHTS`, `2019–2023 · 3 SEASONS · TV-14 · CAST & CREW ›`, then **every season in one vertical scroll**: header `SEASON 1 · SIDE A` with `10 EPS · 7 ✓`, then numbered episode lines (`01  PILOT  ✓  48m`). Watched lines in `ink-2` with a green ✓; the in-progress episode is highlighted (`#F7E2C8` + `paper-accent` ring) with `▶ 12:20`. Season 2 = `SIDE B`, 3 = `SIDE C` … (after Z, just `SEASON n`).
- **Season jump column** (56 px) on the right: `S1 S2 S3 …`; tap scrolls the card to that season. Long-show rule: if more than 10 seasons, the column scrolls down too.
- Tap an episode line = play it on the monitor (resume if started). Long-press / right-click = **Mark watched / unwatched**.

### 6.3 Collection page — track listing by decade

Board: **Deck Collection page (chosen · track listing by decade)**. Built for collections with **hundreds of films**.

- **Left column:** 2 × 2 poster collage (first 4 by year); readouts `FILMS 48` · `WATCHED 12` · `SPAN 1937–2019` · `TOTAL 72H`; **Resume {title}** (the in-progress film; else **Play next unwatched**); **Next unwatched** + **Sort · Year** (Year / A–Z).
- **Insert card:** `ANIMATED CLASSICS`, `48 FILMS · 1937–2019 · BY YEAR`, decade headers (`1950S · 4 FILMS`) with film lines `1951  LOOKING GLASS  ✓  1h 15m`; in-progress film highlighted with `▶ 0:41`.
- **Decade jump column**: `30 40 50 … 10` (only decades present). Sorted A–Z, the column becomes A–Z.
- Tap a line → the Movie page (§6.1). Use a virtualised list (`ListView`) so hundreds of rows stay smooth.

---

## 7. Apps — radio presets

Board: **Deck Apps (chosen · radio presets)**.

- **Display** (250 px `Readout`-style window): `NOW ON THE MONITOR · PRESET 6` / `OUTPUT · MONITOR`, the app name in 72 px mono (`NETFLIX`), `OPENED 6:02 PM` and a 10-segment strip. With nothing open: `MONITOR IDLE` and the last app used.
- **Presets:** the 10 apps **A–Z** as numbered `RaisedButton`s in **2 rows of 5** (number, name, a 36 × 5 brand-colour bar; names as text, no logos). The open one has the focus/active ring.
- **Tap a preset = open that app full screen on the monitor straight away** (rule 0.4). If another app is open, it's replaced.
- Bottom row: hint `Tap a preset to open it full screen on the monitor.` and **Close {app}** (hidden when nothing is open).
- Apps: Apple TV, Crunchyroll, Disney+, Fandango at Home, Hulu, Netflix, Prime Video, Tubi, YouTube, YouTube TV. Opening one updates Home's recent apps.

---

## 8. Sports — green stadium board

### 8.1 Scoreboard

Board: **Deck Sports · Scoreboard (chosen · green stadium board)**.

- Top: **Scoreboard · Competitions** switch; **● Followed only** toggle.
- League presets (one row, equal width): **All · NFL · NBA · NHL · NCAAF · NCAAM · MLS** (whichever leagues the Sports data has; wrap to a second row if more than 7 — never scroll sideways).
- **Board:** `lcd-bg` panel, 3 px `line`, header `SCOREBOARD · SUN DEC 6` / `3 LIVE · 3 UPCOMING · 2 FINAL`. Each game is one 62 px line in mono: followed dot (orange `#FF9A55` if a followed team/conference, else `lcd-off`), league (13 px `lcd-label`), away team (right-aligned), away score box, `@`, home score box, home team, status (`Q3 · 8:12` live red / `7:20 PM · NBC` upcoming orange / `FINAL` grey), and **Watch** (accent) on live games. Score boxes `#08100B`, 30 px bold `lcd-text`.
- Order: Live → Upcoming → Final, followed games first inside each group. Scrolls down.
- **Watch** opens **YouTube TV** on the monitor (the TV's existing "watch" rule). Tapping a row with no Watch does nothing in v1.

### 8.2 Competitions

Board: **Deck Sports · Competitions (green board)**. Same frame, switch on Competitions.

- Presets = **event types** (All · Golf · Racing · Combat · Tennis …, from the data). Board header `COMPETITIONS · SUN DEC 6` / `BY EVENT TYPE`.
- Grouped and **sorted by event type** (green type headers). Each event line: followed dot, event name, stage (`FINAL ROUND · HOLE 14`, `RACE · LAP 34/58`), leader/result in an inset box, status, **Watch** when live.

Data: the same Sports SQL / MyNewsFeed follows the TV Scoreboard and Competitions use. Nothing new is fetched.

---

## 9. Settings — owner's-manual card

Board: **Deck Settings (chosen · manual card + switches)**.

- Header: **Settings**, hint `Switches change right away · › opens a picker`, **Quit tvdash** (danger) top-right → confirm dialog with **Cancel** focused first (TV rule).
- **Card:** `TVDASH · OWNER'S SETTINGS`, numbered sections, scrolls down; **section jump column 01–08** on the right.
- Row types: on/off → `PaperSwitch`; 2–4 short options → `PaperSegment`; anything bigger → value + **›** opens a picker page (same card look, `‹ Settings` back, **Done**/**Use …** top-right).

### 9.1 Sections

| # | Section | Rows |
|---|---|---|
| 01 | Display | Clock format `12 H / 24 H` · Units `°F / °C` · **Screens ›** (§9.2) · Night mode (switch) · Night hours › (picker: start/end time) |
| 02 | Screensaver | Face › (§9.3) · Start after `30S / 1M / 2M / 5M` · Day / night fade (switch) · Burn-in shift (switch) · Preview |
| 03 | Playback | Auto skip intro (switch) · Skip credits (switch) · Sleep timer default `OFF / 30 / 60 / 90` · Resume behaviour `ASK / RESUME / START` |
| 04 | Plex | Server (status readout, e.g. `● ONLINE`) · Sign in again › · Libraries › |
| 05 | Weather | Location › · Severe-weather takeover (switch) |
| 06 | Leaf | My-Dashboard address (read-only, from config) · status |
| 07 | Sports | Game alerts · Starting soon · Finals · Competitions (switches) · Follows: `14 teams · from MyNewsFeed` (read-only) |
| 08 | System | Version · Diagnostics › · Startup animation (switch) + Preview · Restart tvdash |

### 9.2 Screens picker

Board: **Deck Settings › Screens picker**.

- A drawing of the connected outputs to scale: **1 · STEAM DECK SCREEN** (`eDP-1 · 1280×800`, role `TVDASH UI` in `lcd-text`) and **2 · MONITOR** (`DP-1 · 2560×1440`, role `CONTENT` in accent). Real names and modes come from the system.
- **Roles:** `TVDASH UI ON` `DECK / MONITOR` · `CONTENT PLAYS ON` `MONITOR / DECK` · `MONITOR UNPLUGGED` `PLAY ON DECK / PAUSE`.
- **Identify screens:** shows a big **1** / **2** full screen on each output for 3 s.
- **Done** saves to `[display]` (`deck_ui_output`, `deck_content_output`, `deck_unplugged`) and re-places windows. Picking UI and content on the **same** screen is allowed only as "Deck only" mode (content plays full screen on the Deck, UI returns when it stops); warn in a line under the roles.

### 9.3 Screensaver face picker

Board: **Deck Settings › Screensaver face picker**. The five faces (Digital, Chronograph, Split-flap, Tape, Car dash) as live preview tiles (3 + 2 grid), current = `paper-accent` ring + `✓ CURRENT`; **Preview** and **Use {face}**. Same config key as the TV (`[screensaver] clock_face`). Default on the Deck: **Car dash**.

---

## 10. Startup animation — Ignition

Boards: **Startup · Ignition storyboard (chosen)** and **Startup · Ignition — animated (chosen)**. Total ≈ **3.4 s**, then Home.

| Time | Step | Slint |
|---|---|---|
| 0.0–0.5 s | **Bulb check:** black; the five warning lights (play, rain, charging, sleep, alert, in their lit colours with a soft glow) blink on: on at 0.1, dip to 25 % at 0.3, full at 0.5 | Opacity animations |
| 0.5–1.2 s | **Needle sweep:** both car-dash gauges (episode orange `#FF9A3D`, Leaf green `#5BD68A`, 300 px) sweep E → full; lit arc and rim glow follow | Needle `rotation-angle` −135° → 135°; lit arc = `Path` redrawn from the same value |
| 1.2–1.6 s | Needles fall to 15 %; lights fade out by 1.6 | |
| 1.6–2.8 s | **Two revs:** 15 % → 65 % (1.85) → 20 % (2.15) → 80 % (2.4) → 0 (2.8). `TVDASH` (22 px mono, letter-spacing 8) fades in from 1.6 to 1.9 | Chained property animations, ease-in-out |
| 2.8–3.4 s | **Launch:** the gauge stage scales 1 → 1.8 and fades out (ease-in); the black backdrop fades; Home scales 0.9 → 1 and fades in (ease-out) | Two layers, `scale` + `opacity` |

- Setting: System › **Startup animation** on/off + **Preview** (shares the TV's `[startup] intro` switch; the Deck always uses Ignition).
- Any tap or key **skips** straight to Home.
- Gauges reuse `DashGauge` from the car-dash spec.

---

## 11. Screensaver (Deck)

Fully specified in `tvdash-car-dash-screensaver.md` Part B. In short:

- **Car dash** at 1280 × 800 (gauges 400 px, centre panel 300 × 380), night and day themes, **60 s cross-fade at sunrise/sunset**.
- Starts after **Settings › Screensaver › Start after** (default 1 min) of no input, **only while something plays on the monitor**. Stops and returns to Home when playback ends.
- Left gauge = **live position** of what's playing (`EPISODE · MIN` / `MOVIE · MIN`), dynamic scale rules, END tick + 5-minute red zone; Playing light on.
- Any tap wakes it (first tap acts: a tap on nothing just wakes).

---

## 12. Data and state

| Data | Source (existing) |
|---|---|
| Plex library, recents, Continue Watching, extras, markers, collections, cast | Plex client (same as TV) |
| Last 4 apps | Quick switch's recent-apps list |
| Weather, advisory, Leaf | `InfoState` / Information section pollers (Open-Meteo, NWS, My-Dashboard) |
| Sports / Competitions / follows | Sports SQL + MyNewsFeed `ResultFollowTeams` (read-only) |
| Playback state (position, duration, playing app) | mpv IPC + Brave session state (as the TV's player bar) |
| Screens | GNOME / winit monitor list + connector names; `[display]` config |

New Slint globals (in `ui/state.slint`, stubbed in `ui/stubs/`):

```slint
export global DeckUi {
    in property <float> u: 1.0;
    in property <string> page;            // "home" | "library" | "movie" | "show" | "collection" | "apps" | "sports" | "settings" | "screens" | "face"
    in property <string> library-tab;     // "movies" | "tv" | "collections"
    in property <string> sports-tab;      // "scoreboard" | "competitions"
    in property <bool> monitor-connected;
    in property <string> monitor-name;    // "MONITOR · DP-1"
    callback nav(string);                 // side column + back
}
export global DeckNowPlaying {
    in property <bool> active;
    in property <string> source;          // "plex" | app id
    in property <string> title;  in property <string> subtitle;   // "The Long Road" / "S2 · E5"
    in property <int> position-s;  in property <int> duration-s;
    in property <bool> paused;  in property <bool> intro-marker;
    callback play-pause();  callback seek(int);  callback skip-intro();  callback stop();
}
```

Reuse the existing `AmbientState`, `InfoState`, `CarDash`, `ClockFace`, `SleepState` and the Plex/Library models; don't duplicate them per layout.

---

## 13. Files

| File | Change |
|---|---|
| `crates/core/src/config.rs` | `DisplayConfig`: `layout = "deck"`, `deck_ui_output`, `deck_content_output`, `deck_unplugged` + tests |
| `crates/app/src/layout.rs` (new) | `decide_layout` (DMI + outputs + config), output → monitor index map, change watcher |
| `crates/app/src/windows.rs` (or existing placement code) | Place tvdash on the UI output; mpv/Brave on the content output via `org.tvdash.Windows`; unplug handling |
| `crates/app/src/deck_nav.rs` (new) | Page stack, focus order, keys |
| `crates/app/src/bridge/deck.rs` (new) | Fill `DeckUi`, `DeckNowPlaying`, page models (recents, library lists, sports lines) |
| `crates/app/ui/deck/` (new) | `theme.slint` (tokens), `components.slint` (§3.2), `shell.slint` (frame + side column), `home.slint`, `library.slint`, `movie.slint`, `show.slint`, `collection.slint`, `apps.slint`, `sports.slint`, `settings.slint`, `screens.slint`, `face_picker.slint`, `startup.slint` |
| `crates/app/ui/state.slint`, `ui/app.slint`, `ui/stubs/*.slint` | `DeckUi`, `DeckNowPlaying`; exports; stubs |
| `crates/app/Cargo.toml` | `ui-deck = []` feature (off by default) |
| `docs/status.md`, `CHANGELOG.md`, `GEMINI.md` | Deck layout, `--layout deck`, feature flag |

---

## 14. Milestones and commits

| M | Goal | Done when |
|---|---|---|
| M0 | **Spike on the Deck** (§2.3) | Extension works; mpv/Brave on the monitor; tvdash stays on the panel; touch mapped |
| M1 | Config + `decide_layout` + window placement | `--layout deck` opens on the panel; playback goes to the monitor; unplug rule works |
| M2 | Theme + components + shell + Home | Home matches its board with live readouts, recents and the playback strip |
| M3 | Library (Movies, TV, Collections) | List + detail, A–Z, switch, sort; focus rings unclipped |
| M4 | Movie, Show, Collection pages | Insert cards, jump columns, play/resume on the monitor, extras |
| M5 | Apps + Sports | Presets open on tap; Scoreboard + Competitions boards with Watch |
| M6 | Settings + pickers | All sections; Screens and Face pickers save and apply |
| M7 | Screensaver + Startup | Car dash on the Deck (car-dash spec Part B); Ignition, skippable |
| M8 | Polish | Hover/focus everywhere, keyboard paths, Back from every page, version bump (**minor**) |

Commit after each milestone, e.g. `Deck: layout detection and window placement`, `Deck: Control Deck shell and Home`, …

---

## 15. Tests and checks

Unit tests (`cargo test`): `decide_layout` (Valve DMI + 2 outputs → deck; Valve + 1 output → tv; non-Valve → tv; forced `deck`/`tv`), output-name → index mapping, unplug policy, `[display]` round-trip, Settings value formatting (12/24 h, °F/°C), sports line ordering (live → upcoming → final, followed first), collection decade grouping and the jump list, season "side" letters, Apps recents update.

Per `GEMINI.md`, the user runs:

- `cargo test -j 2 -p tvdash-core`
- `cargo test -j 2 -p tvdash -- --test-threads=1`
- On the Deck: `cargo run -j 2 -p tvdash --no-default-features --features ui-deck -- --layout deck`

**Manual checks on the Deck** (report as "needs checking"):

1. tvdash opens full screen on the Deck panel; Plex and every app open full screen on the monitor; the Deck UI stays put.
2. Touch, mouse hover and keyboard all move the orange ring; nothing scrolls sideways; no focus ring is clipped at a list edge.
3. Home recents, Leaf battery and the playback strip update live; Skip intro only appears during an intro.
4. Library A–Z jumps; Movies/TV/Collections switch; Show season column and Collection decade column scroll the card.
5. Apps: one tap opens; Close works; Home's recent apps change.
6. Sports: followed dots match MyNewsFeed follows; Watch opens YouTube TV on the monitor.
7. Settings: switches apply at once; Screens picker Identify shows 1/2; Done re-places windows; Quit asks first with Cancel focused.
8. Unplug the monitor mid-episode: pauses (or moves to the Deck with `play_on_deck`).
9. Screensaver appears after the delay only during playback; any tap wakes it.
10. Ignition plays at start, a tap skips it, and it can be turned off.

---

## 16. Open questions (defaults in bold)

| # | Question | Default |
|---|---|---|
| 1 | Cast chips on the Movie page: open a person page now or later? | **Later** (chips shown, not tappable in v1) |
| 2 | Tapping a non-live Sports line | **Nothing in v1** |
| 3 | Deck-only mode (no monitor): allow the Deck layout at all? | **Yes**, content full screen on the Deck, UI returns when it stops |
| 4 | Gamepad buttons (if launched through Steam) | **Not supported in v1** |
| 5 | Show page side letters past Z | **Plain `SEASON n`** |
| 6 | Should the Deck have its own `[screensaver] clock_face`, separate from the TV's? | **Shared**, since a machine runs one layout at a time |

---

## Change log

| Date | Change |
|---|---|
| 2026-12-06 | Steam Deck concepting → Control Deck chosen. Home refined (recent apps + recent Plex, Leaf battery, content on the monitor, no sports). Car dash screensaver (own spec). Library list + detail (focus-ring padding fix), TV tab, Collections index cards; Movie page (spec sheet + insert card, concept 4), Show page track listing, Collection page track listing by decade; Search dropped, Apps added to the side column; Apps radio presets (tap opens); Sports green stadium board (concept 4) + Competitions; Settings manual card with switches (concept 4) + Screens and Face pickers; Startup Ignition with two revs and a launch |
