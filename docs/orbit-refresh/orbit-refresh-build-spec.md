# tvdash: Orbit refresh build spec for a coding agent (2026-12-21)

**What it is:** the best parts of the Circular UI, moved into **Orbit**. Orbit keeps its colours, font, pill nav and every other page. Four things change:

1. **Home** gets Circular's look (full backdrop, big title) without the dial, with a round bottom row.
2. **Leaf ring** around the clock on every page while the car is charging.
3. **Show page** gets a wedge wheel: seasons inside, episodes outside. It replaces the season list and the bubble ring.
4. **Sports** (Scoreboard and Competitions) gets one big ring with the others in orbit.

- **Base:** `development` at `c2442c2` (v1.21.1). Branch: `feature/orbit-refresh`.
- **Concepts:** [`concepts/`](concepts/), a `.png` and its `.dc.html` markup per screen (every element is inline-styled in px at 1920 × 1080; read it for any size not given here). Canvas: https://claude.ai/artifact/S4Jb5k9smJ4ndbf5RVzxi2. Titles, scores, times and names are sample data; art is placeholder gradients.
- All sizes are px at **1920 × 1080**, scaled by `TvUi.u`.

| Concept file | Section |
|---|---|
| `OrbitHome` | §3 |
| `OrbitShow`, `OrbitShow-22-seasons` | §4 |
| `OrbitScoreboard`, `OrbitScoreboard-9-live`, `OrbitScoreboard-none-live` | §5 |
| `OrbitCompetitions` | §6 |

---

## 0. Decisions

| Topic | Decision |
|---|---|
| Circular UI | Its ideas go into Orbit, then **the Circular code is removed completely** as the last step (§7), once Jason has tested the new Orbit on the TV |
| Home | Full backdrop, big title, progress bar, Resume + Episodes; bottom row = Recently played (round) · Tonight · Apps (round) |
| Leaf | Ring around the clock. Home also has the label under it. Other pages: ring + small bolt inside the clock |
| Show page | Wedge wheel. As many wedges as there are episodes (no paging) |
| Scoreboard, Competitions | One big ring, others in orbit, lists on the right |
| Unchanged | Apps, Information, Library, Browse all, Movie page, Collections, Collection page, Search, Settings, startup animation |

**Defaults chosen in this spec** (Jason can change any of them):

| Topic | Default |
|---|---|
| Removed from Home | The Up next curve, Just Added capsule, Information card and apps dial. Their content moves: recent items → Recently played, new titles → Tonight, Leaf → clock ring, All apps → the Apps tab |
| Something is playing | The hero shows it, exactly as today (`HeroPick` order is unchanged) |
| Information page | Plain clock: the big Leaf ring is already there |
| Live ring colour | `OrbitTheme.live`. Green is only ever the Leaf |

---

## 1. What was checked in the code

| # | Fact | Where |
|---|---|---|
| C1 | Hero order is already right: player → browser → unfinished → up next → empty. `HomeState.whats-on` carries art, title, subtitle, progress, status; `activate-hero()` acts on it | `src/whats_on.rs:14`, `src/bridge/home.rs` |
| C2 | The backdrop already draws `HomeState.whats-on.art` full screen, with two scrims | `ui/orbit/shell.slint` |
| C3 | Clock badge is 144 px with a 3 px accent border; its text is 34 / 13 px | `ui/orbit/shell.slint`, `ClockBadgeContent` in `ui/orbit/controls.slint` |
| C4 | Leaf values are ready: `InfoState.leaf-state` (`off`, `idle`, `charging`, `done`, `offline`), `leaf-now`, `leaf-target`, `leaf-stop-time` | `ui/state.slint:1572`, `src/bridge/info.rs:177` |
| C5 | Quick circles today are **Screensaver** and **Sleep timer** only, bottom-left, on Home and Library | `ui/orbit/shell.slint` |
| C6 | `dial::wedge_path()` builds a wedge and its label point for any count, with a test | `src/circular/dial.rs:144` |
| C7 | Circular's wedges only click in a 40 px square at the number and have no hover | `ui/circular/rings.slint:170` |
| C8 | Orbit's Show focus rects stop at **24 episodes** | `src/tv_nav.rs:3166` |
| C9 | `ScoreCard` has logos, totals, period scores, status and `game-url`, but **no game-clock fraction**. Circular hard-codes 0.5 for every ring | `ui/state.slint:1360`, `src/circular/mod.rs:2025` |
| C10 | `ScoreboardGame` has `sport`, `league`, `status`, `period` and `display_clock`, so the fraction can be computed | `crates/events/src/scoreboard.rs:655` |
| C11 | `Scoreboard.live-cards`, `upcoming-cards` and `final-cards` are ready to use | `ui/state.slint:1403` |
| C12 | **Competitions is a schedule**, not a live feed: `SportsRowData` has sport, teams, time, place, TV and links, with no score, status or progress | `ui/state.slint:1251` |
| C13 | Plex has `continue_watching()` but **no watch-history call** | `crates/media/src/plex.rs:1077` |
| C14 | Orbit's Library already intercepts arrow keys with its own zone function; copy that pattern | `orbit_library_nav`, `src/tv_nav.rs:4568` and `:5964` |

### 1.1 Find these first

Write the answers into this table and commit it with the first change. **Stop and report** if one breaks the design.

| # | Question | Answer |
|---|---|---|
| F1 | Does `/status/sessions/history/all` (newest first) work with the current Plex token, and does it need an `accountID` filter so only Jason's plays show? | Single-user Plex server (no `accountID` filter needed); verify live with token during testing |
| F2 | Can the hero's show key be read when the hero is an episode, so **Episodes** can open the Show page? | Yes — `s.hero_item` already stores the full `MediaItem` for `Unfinished`/`UpNext` (and `st.item` for `Player`); just expose/store the show key for `Player` |
| F3 | Does the recently-added list include episodes with season and episode numbers, for the Tonight **New** line? | Yes — `recently_added()` queries `/library/recentlyAdded` and maps via `Metadata::into_media_item()` |
| F4 | Which `sport` / `league` values does the Scoreboard table hold today? Check them against §5.3 | `competition_label` lists `nfl`, `mlb`, `nhl`, `wnba`, `usa.1` (MLS), `usa.nwsl` (NWSL), `eng.1`, `eng.2`, `college-football`, `mens-college-basketball`, `usa.ncaa.w.1` (women's college soccer), `womens-college-volleyball`. `nba` / `womens-college-basketball` aren't labeled yet but are handled by §5.3; volleyball returns `-1` (pulsing ring) |

---

## 2. Shared pieces

### 2.1 Ground rules

- **Hover = focus** on everything. Click = OK.
- **Nothing scrolls sideways.** Rings turn with ▲ ▼.
- One focus ring at a time: 4 px `text` with a 5 px `bg` gap. For a wedge, focus is a `text` fill plus the pull-out (§4.2).
- No blur, no 3D. Central Time everywhere.
- **No other UI changes.** New fields on shared structs must be filled for every UI but only drawn by Orbit.
- Don't run `cargo fmt` on the workspace, don't bump the version, don't run Cargo builds or tests: Jason runs them (`GEMINI.md`).
- You can't see the screen. Don't claim visual results; list what needs checking on the TV.

### 2.2 Ring geometry (`src/ring_geom.rs`, new)

Move `clock_polar`, `clock_arc_path`, `ring_fraction_path` and `wedge_path` (with their tests) out of `src/circular/dial.rs`, and re-export them there so Circular still builds until §7 removes it. Then add:

```rust
/// Which wedge is under a point? `None` in the hub, in the gap between rings, or outside.
/// Angles are clockwise from 12 o'clock, like `wedge_path`.
pub fn wedge_hit(cx: f32, cy: f32, r1: f32, r2: f32, n: usize, x: f32, y: f32) -> Option<usize> {
    let (dx, dy) = (x - cx, y - cy);
    let r = dx.hypot(dy);
    if n == 0 || r < r1 || r > r2 {
        return None;
    }
    let deg = dx.atan2(-dy).to_degrees().rem_euclid(360.0);
    Some(((deg / (360.0 / n as f32)) as usize).min(n - 1))
}

/// Angles (clockwise from 12 o'clock) for `n` small rings on the right side of the orbit.
pub fn orbit_angles(n: usize) -> &'static [f32] {
    match n {
        0 => &[],
        1 => &[90.0],
        2 => &[65.0, 115.0],
        3 => &[40.0, 90.0, 140.0],
        4 => &[37.0, 72.0, 108.0, 143.0],
        _ => &[30.0, 60.0, 90.0, 120.0, 150.0],
    }
}
```

Tests:

- `wedge_hit` with n = 4 around (0, 0), r 10–20: (1, −15) → 0, (15, 1) → 1, (−1, 15) → 2, (−15, −1) → 3; (0, 5) and (0, 25) → `None`; n = 0 → `None`.
- With n = 22 and n = 40, the label point from `wedge_path` always hits its own index.
- `orbit_angles(n)` returns `min(n, 5)` angles.

### 2.3 Leaf ring on the clock (`ui/orbit/clock_badge.slint`, new)

One component, `OrbitClockBadge { big: bool }`, replaces the badge in `shell.slint`.

| | Home (`big`) | Other pages |
|---|---|---|
| Clock disc | centre (1690, 150), 196 px | centre (1765, 105), 150 px |
| Ring | 224 px, 12 thick | 176 px, 9 thick |
| Text | time 58 / 300, line 18 | time 43 / 300, line 17 |
| Extra | Label pill (1535, 282, 310 × 54): bolt + `Leaf 53%` 600 + ` · 85% at 12:10 AM`, 19 px, green | 20 px bolt under the text |

- **Ring:** `ring_fraction_path` arcs. 0 → `leaf-now` in `#7EE0B0`; `leaf-now` → `leaf-target` in `#7EE0B0` at 33 %; the rest `#FFFFFF1A`.
- **Text line** stays `PM · 41°F`. The label never repeats the temperature.
- **OK / click** on the Home label opens Information.

| `leaf-state` | Ring | Home label |
|---|---|---|
| `charging` | As above | `Leaf 53% · 85% at 12:10 AM` |
| `done` | Full arc to `leaf-now` | `Leaf 85% · Done` |
| `idle`, `offline`, `off` | None: today's 3 px accent border | Hidden |

- **Information page:** always the plain clock.
- The startup animation's traveller ring lands on this badge (`ui/orbit/intro.slint`, `src/orbit/intro_frame.rs`). Update its end position and size to the Home clock disc, and keep the badge hidden until `IntroStage.done`.

---

## 3. Home (`OrbitHome.png`)

### 3.1 Layout

| Part | Spec |
|---|---|
| Backdrop | `whats-on.art` as today. Scrims: left → right `bg` 94 % → 65 % at 38 % → 0 at 70 %; bottom → top `bg` 100 % → 90 % at 24 % → 0 at 52 % |
| Quick circles | Screensaver and Sleep timer move to the **top-left** (110, 45) on Home only. Library keeps them bottom-left |
| Kicker | (110, 205) 20 / 600, tracking 3, accent. `UP NEXT` for unfinished / up-next items; `WHAT'S ON · PLEX` (or the app) while something is loaded or open |
| Title | 130 / 700, tracking −3, max width 1100. `FitTitle`: shrink to 84, then wrap to 2 lines |
| Line | 26 px `#D6DBE1`: `S2 · E5 “Trojan’s Horse” · 48 min left` |
| Progress | (110, 455) 600 × 8, accent on white 20 %. Hidden when progress ≤ 0 |
| Buttons | y 500, h 64: **Resume** / **Play** (`text` fill, play glyph) · **Episodes** for an episode (F2), **Details** for a movie. Nothing for an open app |
| Section labels | y 715, 18 / 600, tracking 2.5, `sub` |
| **Recently played** | 4 discs, 140 px art in a 160 px ring (7 thick, `text` = progress), centres x 190 / 384 / 578 / 772, y 840. Title 20 / 600 and meta 18 `sub`, centred under each, one line, elided at 184 |
| **Tonight** | (940, 715), up to 3 rows, 21 px, label column 66 `sub` |
| **Apps** | 4 most recent apps, 96 px discs, centres x 1444 + 108·i, y 840 |

A 2-line title pushes the line, bar and buttons down by one title line. The bottom row never moves.

**Nothing to show:** kicker `READY`, title `Nothing queued`, one button **Browse Library**.

### 3.2 Recently played (new data)

`crates/media/src/plex.rs`:

```rust
/// Last played movies and episodes, newest first (`/status/sessions/history/all`).
async fn recently_played(&self, limit: u32) -> Result<Vec<MediaItem>>;
```

- Ask for 20, sorted `viewedAt:desc`. Keep the newest entry per movie or **per show**, drop the current hero item, take **4**.
- History entries carry no progress. Fetch current metadata for the 4 kept keys (`items_by_keys` already exists) for art, `viewOffset` and watched state.
- Meta: `1 h 12 m left`, `S4 E2 · 18 m left`, or `Watched` (full ring).
- New `HomeState.recently-played: [UpNextCard]`, refreshed with the rest of Home and when playback stops. Off the UI thread.
- If the call fails or is empty, fall back to `up-next` items 1–4 and change the section label to `UP NEXT`, so the label is never wrong.
- OK opens the Movie or Show page. The Play key resumes it.

### 3.3 Tonight

Up to 3 rows, in this order; skip any without data. **No sports and no temperatures.**

| Label | Content | Source |
|---|---|---|
| `New` | Newest episode added in the last 24 h: `The Bear · S4 E3` | Recently added (F3) |
| `11 PM` | First hour before 6 AM with rain or snow ≥ 50 %: `Drizzle starts`. An active advisory replaces it: `Now` · `Winter Weather Advisory` | `InfoState.hours`, `has-alert` |
| `Added` | Up to 3 movies added in the last 7 days | Recently added |

No rows → hide the section. OK on **New** opens the show, on weather opens Information, on **Added** opens the newest movie.

### 3.4 Focus

`focused-tile` index order, with only visible targets counted: Resume · second button · Leaf label · Recently played 0–3 · Tonight rows · Apps 0–3.

| From | Key | Goes to |
|---|---|---|
| Hero buttons | ▲ / ▼ | Nav / Recently played 0 |
| Hero buttons | ▶ from the last | Leaf label, if shown |
| Leaf label | ▼ / ◀ | Apps 0 / last hero button |
| Bottom row | ◀ ▶ | Across all three groups. Entering Tonight lands on its first row |
| Tonight | ▲ ▼ | Its rows; ▲ from the first goes to Resume |
| Bottom row | ▲ | Resume |
| Any | Back | Resume |

Default focus: Resume. Replace the `Page::Home` branch of `orbit_tile_rects` and its activation code.

---

## 4. Show page (`OrbitShow.png`, `OrbitShow-22-seasons.png`)

### 4.1 Layout

| Part | Spec |
|---|---|
| Backdrop | `ShowPageState.backdrop` full screen with `scrim-left` |
| Hero (110, 215, w 680) | Kicker 18 / 600 accent · title 92 / 700 (`FitTitle`) · summary 21 / 1.45, **3 lines reserved** (max width 640) |
| Play | (110, 490) `OrbitPlay` 112 px, ring = `up-next-progress`. Right of it: `Resume S3 · E10` 26 / 600, `26 min left · 53 of 132 episodes watched` 19, pills **From start** · **Trailer** (only if `has-trailer`) |
| Episode card | (110, 660, 690 × 170), radius 38, `row`: still 266 × 150 (radius 28), `S3 · E10` accent, title 28 / 600, meta 19, 2-line summary 18. **Follows the focused episode** |
| Legend | (110, 870) Watched · Up next · Not started, 18 px |
| Wheel | Centre **(1370, 625)**. Seasons r 140–252, episodes r 262–412, hub 256 px |

Remove the season list, the bubble ring and `episode_ring.rs` paging.

### 4.2 Wedges

| State | Fill | Number |
|---|---|---|
| Watched, or a season before the current one with everything watched | accent at 40 % | `text` |
| Selected season | accent | `bg` |
| Focused wedge | `text`, **pulled out 16 px** | `bg`, 30 / 700 |
| Part-watched | `#1A1F29` with an accent arc 8 px thick along its outer edge, as long as its progress | `text` |
| Not started | `#1A1F29` + 1.5 px `#FFFFFF24` | `text` |

- Gap between wedges: `min(1.4°, 12 % of the step)`. Numbers stay upright, 22 / 600.
- Season labels: `S3` up to 12 seasons, `3` above that. Specials = `Sp`, placed last.
- **As many wedges as episodes.** Above 40, label every 5th wedge plus the focused one.
- When focus is on the episode ring, the selected season stays accent. When focus is on the season ring, the focused season is the `text` one.
- Hub: `UP NEXT` / `S3 · E10` 40 / 700 / `26 min left`. When another episode is focused, the kicker reads `SELECTED` and the hub shows that episode.

### 4.3 Hover and clicks

**One `TouchArea` covers the wheel** (824 × 824 around the centre), not one per wedge. Send the pointer position to Rust in design px and use `wedge_hit` for each ring.

- Moving onto a wedge focuses it, the same as the remote. Ignore repeats of the same wedge.
- **Hovering a season only highlights it.** Clicking it, or 250 ms of rest on it with the remote, loads that season. This stops the episode ring from flickering as the pointer crosses the season ring.
- Click an episode = play it. Click the hub = play the episode it shows.
- The mouse wheel turns the ring that has focus.

### 4.4 Remote

| From | Key | Goes to |
|---|---|---|
| Hero (Play, pills) | ◀ ▶ | Between them; ▶ from the last goes to the episode ring |
| Hero | ▲ | Nav |
| Episode ring | ▲ ▼ | Previous / next episode; wraps |
| Episode ring | ◀ | Season ring, on the selected season |
| Episode ring | ▶ | Nothing |
| Season ring | ▲ ▼ | Previous / next season; wraps; loads after 250 ms |
| Season ring | ▶ or OK | Episode ring, on that season's first unwatched episode, else E1 |
| Season ring | ◀ | Play |
| Episode ring | OK | `play-episode(key, can-resume)` |
| Any | Back | Library |

Entry: episode ring, on the up-next episode. Write it as `orbit_show_nav`, called next to `orbit_library_nav` (C14). `focused-tile`: hero buttons, then seasons, then episodes. Remove the 24-episode limit in `orbit_tile_rects` (C8).

---

## 5. Scoreboard (`OrbitScoreboard*.png`)

### 5.1 Layout

| Part | Spec |
|---|---|
| Sub-tabs + date | y 130, as built: **Scoreboard** · **Competitions** (Scoreboard first), date stepper, Today, ↻ |
| League filter | x 110, as built (`OrbitBubble`, league logos), 78 px circles every 124 px. Scrolls vertically when there are more than 6 |
| Header | (530, 214) `LIVE · 1 OF 4` in `#FF9A9A`, or `NOTHING LIVE · NEXT UP` in accent |
| **Big ring** | Centre (770, 560), 430 px, 16 thick. League 18 × 1.6, logos 89 px, score 80 / 700, `● Q2 · 3:05`, period scores below |
| Orbit line | Radius 380, right half only, 2 px `#FFFFFF38` |
| **Small rings** | On the orbit line at `orbit_angles(n)`: 196 px for 1–3, 168 px for 4–5. League, logos, score, status |
| Action | (440, 872) **OK · Open game** (`game-url`; hidden when empty) |
| Lists | x 1330, w 480. **UPCOMING** at y 214 and **FINAL** at y 604: 4 visible rows each, 68 high, every 78 px; both scroll vertically |
| Data age | `Scoreboard.fresh` at (440, 960), amber when `stale` |

The small rings are the only place besides the lists where text gets close to 16 px. Don't go below it.

### 5.2 Turning the orbit

- `live-cards` is a wheel. The big ring shows card `i`; the orbit shows the next 5, top to bottom. With more than 6 live, the rest wait their turn and the header count says where you are.
- ▼ brings the top small ring to the middle; ▲ goes back. Wraps.
- **Animate:** 260 ms ease-out on x, y and size. If text can't scale smoothly, crossfade the contents.
- Hovering a small ring only highlights it. OK / click brings it to the middle; a second OK opens the game.
- A score refresh must **not** move the wheel. Track the focused game by `event-id`. If it ends, stay on it until the user moves, then drop it.

### 5.3 How full a ring is (new)

Add `progress: float` to `ScoreCard` (0–1, or −1 for unknown), computed in `src/scoreboard_view.rs` from `sport`, `league`, `status`, `status_text`, `period` and `display_clock`.

| Sport | Periods × minutes | Clock |
|---|---|---|
| NFL, college football | 4 × 15 | Counts down |
| NBA | 4 × 12 | Counts down |
| WNBA, women's college basketball | 4 × 10 | Counts down |
| Men's college basketball | 2 × 20 | Counts down |
| NHL | 3 × 20 | Counts down |
| Soccer | 90 total | Counts **up** (`67'`, `45'+2'`) |
| Baseball | 9 innings, no clock | `(inning − 1) / 9`, plus half an inning in the bottom |
| Anything else | – | −1 |

```text
counts down:  ((period − 1) × len + (len − left)) / (periods × len)
```

- Halftime / intermission = the end of the period just played. Overtime and extra time = 1.0. Final = 1.0 (`#FFFFFF59`). Upcoming = 0. Clamp to 0–1.
- **−1:** draw the track plus a slowly pulsing thin `live` ring. Never invent a fraction.
- Fill it for every UI. Only Orbit draws it here. 

Tests: NFL Q2 3:05 → 0.449; NBA Q4 5:20 → 0.889; NHL P2 11:40 → 0.472; men's college halftime → 0.5; soccer 67' → 0.744; baseball bottom of the 5th → 0.5; any OT → 1.0; missing clock mid-period → the start of that period; unknown sport → −1.

### 5.4 States

| State | What shows |
|---|---|
| Nothing live | The next upcoming game takes the big ring: time instead of score, day below, empty track. The next 3 orbit it |
| Only finals (late, or a past day) | The most recent final takes the big ring with a full grey ring; header `FINAL · 1 OF 8`. The next 5 finals orbit |
| No games | `empty-message` in the big ring. No orbit, no lists |
| Loading / error | Keep the last data and show the age line; on first load, an empty track with `Loading` |

### 5.5 Focus

Sub-tabs → filter (▲ ▼) → ▶ big ring (▲ ▼ turn, OK opens) → ▶ Upcoming list (▲ ▼, runs on into Final). ◀ goes back one step. ▲ from the first filter goes to the sub-tabs, then the nav. OK on a list row opens its game. Back: list → ring → filter → All leagues → nav. Default: the big ring.

---

## 6. Competitions (`OrbitCompetitions.png`)

Same layout and code as §5, always in its "next up" form, because the data is a schedule (C12).

| Part | Spec |
|---|---|
| Filter | Heading `SCHEDULE`, from `Sports.choices` |
| Header | `NEXT UP`; `NEXT UP · 2 OF 8` once turned |
| Big ring | Sport, both logos, **time** 76 / 700, day (`Tonight`, `Tue`), then venue and TV on one line. `TBD` when `is-tbd` |
| Orbit | The next 3 games |
| Actions | **Stream** (primary) · **Live stats** · **Audio** · **Details**, only those with a URL; the first one shown is primary |
| Lists | **THIS WEEK** and **LATER**, with day, time and sport. Request the next `Sports` page at the last row |

**Ring fill:** in the last 24 hours before a start, the ring fills with `accent` toward game time. Further out, it's an empty track.

**Not in this build:** live golf, tennis, racing, combat and darts rings (the Circular Competitions idea). tvdash has no feed for them today. If MyNewsFeed gains one, §5 already draws it: the feed needs an event type, a name, a status line and a progress number (holes, laps, sets). Don't use green for golf.

---

## 7. Remove the Circular UI (last, after Jason's OK)

Everything Orbit needed has moved out by now (§2.2). Do this as **one commit**, so it can be reverted cleanly. Line numbers are from `c2442c2`; search for the names.

### 7.1 Delete

- `crates/app/src/circular/` (`mod.rs`, `dial.rs`)
- `crates/app/ui/circular/` (`circular.slint`, `dial.slint`, `rings.slint`, `shell.slint`, `theme.slint`)
- `crates/app/ui/stubs/circular.slint`

### 7.2 Edit

| File | Remove |
|---|---|
| `crates/app/Cargo.toml` | `ui-circular = []` |
| `crates/app/build.rs` | The `UI_CIRCULAR` line, and `ui-circular` in the "needs at least one" message |
| `crates/app/src/main.rs` | `mod circular;`, and `circular_accent` where the display state is built |
| `crates/app/src/callbacks.rs` | `crate::circular::wire(laptop)` and the `on_set_circular_accent` block with its `s_circ` sender |
| `crates/app/src/controller.rs`, `crates/core/src/events.rs` | `Command::SetCircularAccent` |
| `crates/app/src/tv_nav.rs` | The sync, `tile_rects` and `handle_key` calls, the `DashboardUi::Circular` arm, and `circular_accent` in the test config |
| `crates/app/src/intro.rs` | `Skin::Circular`, its timings and conversion, and every `CircState` use |
| `crates/app/src/bridge/mod.rs`, `bridge/display.rs`, `bridge/tests.rs` | `circular_accent`, and the `DashboardUi::Circular` arm |
| `crates/app/ui/app.slint`, `ui/laptop.slint` | The `Circ…` exports and imports, the background and font cases, the `CircularShell` mount, and `"circular"` in Metro's exclusion list |
| `crates/app/ui/state.slint` | `circular-accent`, `set-circular-accent`, and `"circular"` in the comment |
| `crates/app/ui/shared/dashboard_picker.slint` | The Circular preview |
| `crates/core/src/config.rs` | `DashboardUi::Circular`, `CircularAccent`, `circular_accent`, and their tests. Cinematic's `next()` goes back to Metro |

### 7.3 Old configs

A saved `dashboard_ui = "circular"` must open **Orbit**, not fail or reset the config:

- Add `#[serde(alias = "circular")]` to `Orbit`, and `"circular"` to Orbit's case in `parse()`. Same idea as Metro's `classic` / `paper` / `blades` aliases.
- A leftover `circular_accent` line in `config.toml` must be ignored.
- Test both: TOML with `dashboard_ui = "circular"` and `circular_accent = "sky"` loads as Orbit.

### 7.4 Check

```bash
rg -n 'CircState|CircTheme|Circ[A-Z]\w+|circular_accent|circular-accent|ui-circular|UI_CIRCULAR|shell-circular|crate::circular' crates
```

Only the alias, its test and the ignored-key test may be left. Ordinary uses of the word stay: `orbit/collections.slint`, `orbit/shell.slint` and `shared/arc_ring.slint` say "circular" and have nothing to do with this UI.

**Keep** `src/ring_geom.rs` (Orbit uses it; drop any function that nothing calls), and `docs/circular/` as design history. Add one line at the top of `docs/circular/circular-build-spec.md`: `Removed. Its best parts live in Orbit: see docs/orbit-refresh/.` Note the removal in `CHANGELOG.md` and `docs/status.md`.

---

## 8. Files

| File | Change |
|---|---|
| `src/ring_geom.rs` | New: shared geometry, `wedge_hit`, `orbit_angles` (§2.2) |
| `src/circular/dial.rs` | Re-export the moved functions (temporary: §7 deletes the file) |
| `src/orbit/` | New `home.rs` (Tonight rows), `wheel.rs` (wedge models), `orbit_ring.rs` (Sports wheel state); delete `episode_ring.rs` |
| `src/scoreboard_view.rs`, `src/bridge/mod.rs` | `progress` on the card (§5.3) |
| `src/bridge/home.rs`, `crates/media/src/plex.rs` | Recently played (§3.2) |
| `src/tv_nav.rs` | Orbit Home, Show and Sports rects; `orbit_home_nav`, `orbit_show_nav`, `orbit_sports_nav`. Keep the logic in `src/orbit/`, with thin calls here |
| `ui/state.slint` | `HomeState.recently-played`; `ScoreCard.progress`; an `OrbitWheel` global for wedges, the pointer callback and orbit positions |
| `ui/orbit/` | `clock_badge.slint` and `wheel.slint` (new); `home`, `show`, `sports`, `shell`, `intro` (changed) |
| `ui/app.slint`, `ui/stubs/orbit.slint` | Export / stub the new global so builds without `ui-orbit` compile |

## 9. Commits, in order

1. `Shared ring geometry: wedges, hit test, orbit angles`
2. `Orbit: Leaf ring around the clock on every page`
3. `Plex: recently played history for Home`
4. `Orbit Home: backdrop hero, round Recently played, Tonight, apps`
5. `Orbit Show: season and episode wedge wheel`
6. `Scoreboard cards carry how far a game has run`
7. `Orbit Scoreboard: big ring with live games in orbit`
8. `Orbit Competitions: the same layout for the schedule`
9. `Orbit: remove the old apps dial, Up next curve and episode ring`

**Stop here.** Jason runs the checks in §10 and tests on the TV. When he says Orbit is good:

10. `Remove the Circular dashboard UI` (§7)

Commits 2, 5 and 7 can each ship alone if time runs short. Commit 10 only goes in after all the others.

## 10. Checks for Jason to run

```bash
cargo test -j 2 -p tvdash-media
cargo test -j 2 -p tvdash -- --test-threads=1
cargo run -j 2 -p tvdash --no-default-features --features ui-orbit -- --windowed --layout tv
```

Before commit 10, also build once with `--features ui-circular` (its geometry moved) and once with default features. After commit 10, repeat the tests and the default-features build, plus `cargo test -j 2 -p tvdash-core`.

## 11. Done when

- [ ] Home matches its board; the bottom row stays put with 1-line and 2-line titles.
- [ ] Recently played shows the last 4 titles actually played, one per show, and updates after playback stops.
- [ ] Home still shows and controls whatever is playing.
- [ ] Charging shows the ring on every page but Information, and the label on Home only. Not charging shows today's plain badge.
- [ ] The startup animation still lands on the clock.
- [ ] The wheel works for Grimm (6 seasons), a 22-season show, a one-season show, one with Specials, and a season of 40+ episodes.
- [ ] With the air mouse, the **whole wedge** highlights and clicks, right to its edges.
- [ ] Crossing the season ring with the pointer doesn't load seasons.
- [ ] Rings fill to the right amount for each sport in §5.3; unknown sports pulse.
- [ ] 0, 1, 2, 4, 6 and 9 live games all look right, and a refresh never moves the wheel.
- [ ] Competitions shows only links that exist.
- [ ] Everything works by remote alone and by air mouse alone, at 1080p and 4K.
- [ ] The other UIs look and behave as before.
- [ ] After commit 10: the search in §7.4 finds only the `circular` alias and its tests, a config that says `circular` opens Orbit, and the picker has no Circular tile.

## Change log

| Date | Change |
|---|---|
| 2026-12-21 | Added §7: remove the Circular code once the new Orbit is tested (Jason's decision) |
| 2026-12-21 | First version: Home D, Show B, Scoreboard B and Competitions B, chosen on the Orbit and Circular canvas |
