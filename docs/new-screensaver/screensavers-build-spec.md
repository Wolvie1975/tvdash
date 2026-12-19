# tvdash: Plex screensavers build spec for a coding agent (2026-12-15)

Four new screensavers built from Plex data **replace all five current faces** (Digital, Chronograph, Split-flap, Tape, Car dash) in every TV dashboard UI.

| Id | Name | What it is |
|---|---|---|
| `now-showing` (default) | **Now showing** | A theater marquee for the Up Next title, with posters below |
| `guess` | **Guess the movie** | A pixelated backdrop sharpens while clues turn over, then the answer |
| `stack` | **Stack** | A falling-block game that plays itself with pieces cut from movie posters |
| `bounce` | **Bounce** | The plain tvdash logo bounces off the edges of the screen |

- **Design canvas:** https://claude.ai/artifact/Hz4WLeaLzwGyuRHDBMG5TM. Full-size pictures of every screen are next to this file; their markup is in [`concepts/`](concepts/).
- **Base:** `development` at `8517c73` (v1.17.1) or later. **Branch:** `feature/plex-screensavers`. Line numbers below are for `8517c73`.
- **Sizes** are px at 1920×1080, multiplied by `TvUi.u`. For any size not given here, read the board's markup.
- **Tested Rust is included** in [`rust/`](rust/): Stack's engine, Bounce's motion, Guess's timing and letters, and Now showing's text. Use those files as they are.

---

## 0. Decisions

Decided by Jason unless marked *default*.

| Topic | Decision |
|---|---|
| Old faces | **Removed** from the TV UIs, not kept behind a setting |
| Keys | **Any key, click or pointer move closes the screensaver** and goes back to the dashboard. **OK never opens a movie.** No "Press OK" text anywhere. (Preview returns to Settings, where it was opened.) |
| Pointer move | **Moving the mouse closes it, even with no button held.** Today's `TouchArea.moved` (`clock_screensaver.slint:164`) only fires while a button is held, so handle `pointer-event` with `PointerEventKind.move` too. *Default:* ignore input for the first 1 s after opening, so the OK or click that opened it doesn't close it at once |
| Jellyfin | Not supported here: Jellyfin isn't in active use. The screensavers read Plex only; without Plex, the §3.2 fallbacks apply |
| Movies only in B and C | Yes. A can also show a TV episode, because Up Next often is one |
| Bounce | **Just the plain tvdash logo bouncing off the screen edges.** No movies, no Plex data, no corner screen, no movie change on a wall hit |
| Triggers | Unchanged: 5 minutes idle on Home, the Screensaver buttons, Preview in Settings |
| Skin | The same four looks in every dashboard UI |
| Steam Deck | *Default:* Control Deck **keeps the Car dash** as its screen while something plays on the monitor. It's part of that layout, not one of the TV faces. See §8 |
| Sleep timer | *Default:* when one is set, it joins the weather line: `34° and cloudy  ·  Sleep in 42 min` (A and C) |
| Dropped from the screen | *Default:* week number, time zone, the 24-hour timeline, the Leaf text and seconds |
| Night mode | Unchanged: the existing black overlay and `night_dim` still apply on top |
| Existing configs | Any old or unknown `clock_face` loads as `now-showing`, with no error |

**Rules that always apply:** vertical movement only for lists; hover looks the same as remote focus (the picker is the only focusable page here); no blur, 3D or shaders (Slint 1.18); times follow the app's clock zone and the 12/24 h setting.

Follow `GEMINI.md`: **don't run cargo yourself.** Give Jason the commands in §10 and wait for the results.

---

## 1. Find first

Check these before writing code, and note the answers in this file.

| # | Question | Why |
|---|---|---|
| F1 | Does `/library/sections/{key}/all?sort=random` return `Role` and `Genre` for movies on the real server? **Handled:** `LoadSaverArt` automatically calls `items_by_keys` if `genres` or `cast` is empty | B needs a star and a genre. If not, call `items_by_keys` for the current movie |
| F2 | Can `Text` in Slint 1.18 draw a glow or shadow? **No:** used §4's radial-gradient rectangle fallback behind the clock and server name | A's neon. If not, use §4's fallback |
| F3 | Do variable fonts pick the right weight (the repo already ships `Oswald.ttf`)? **Yes:** bundled Google Fonts OFL variable TTFs (`TiltNeon`, `Archivo`, `Archivo-Italic`, `Rubik`) | If not, bundle static weights |
| F4 | Who else uses `ClockTheme`, `ClockLabel` and JetBrains Mono? **Answered:** `ClockTheme` and `ClockLabel` are used by `clock_face_picker.slint` (kept); JetBrains Mono is used by `shared/clock/theme.slint`, `deck/theme.slint` and `ticker_bar.slint` (kept) | Don't delete what they need |

---

## 2. Files

```text
assets/fonts/                         + TiltNeon, Archivo, Archivo-Italic, Rubik (+ their OFL texts)
assets/screensavers/                  + the 4 PNGs from docs/new-screensaver/thumbs/
crates/app/src/saver/
├─ mod.rs                             NEW: start / stop / tick, fills the Saver global
├─ stack.rs  bounce.rs                NEW: copy from docs/new-screensaver/rust/
├─ guess.rs  marquee.rs               NEW: copy from docs/new-screensaver/rust/
crates/app/ui/shared/saver/
├─ now_showing.slint  guess.slint     NEW
├─ stack.slint        bounce.slint    NEW
crates/app/ui/shared/clock_screensaver.slint   picks one of the four; keeps night dim + TouchArea
crates/app/ui/shared/clock_face_picker.slint   four cards + Back (§7)
crates/app/ui/state.slint             + global Saver; trim ClockFace
crates/app/src/clock_face.rs          trim to what's still used (§9)
crates/core/src/config.rs             FACES
crates/core/src/events.rs             LoadSaverPool, LoadSaverArt and their events
crates/media/src/plex.rs              random_movies
crates/app/src/controller.rs          the two commands
```

Keep the names `ClockFace`, `ClockFacePicker`, `ClockScreensaver` and the config key `clock_face`. Seven shells and the setup wizard use them, and renaming adds risk for nothing visible.

**Fonts:** all four families are under the Open Font License on Google Fonts.

| Font | Used by |
|---|---|
| Tilt Neon | A: clock, server name, date |
| Oswald (already bundled) | A: board and poster labels |
| Archivo, Archivo Italic | B and D |
| Rubik | C |

---

## 3. Data

### 3.1 Movie pool

```rust
// crates/media/src/plex.rs, next to unstarted_random_shows
/// Random movies for the screensavers.
pub async fn random_movies(&self, section_key: &str, limit: u32) -> Result<Vec<MediaItem>> {
    let q = [
        ("type", "1".to_owned()),
        ("sort", "random".to_owned()),
        ("X-Plex-Container-Start", "0".into()),
        ("X-Plex-Container-Size", limit.to_string()),
    ];
    let meta = self.metadata(&format!("/library/sections/{section_key}/all"), &q, "random movies").await?;
    Ok(Self::items(meta))
}
```

| Command | Does | Event |
|---|---|---|
| `LoadSaverPool { generation }` | 40 random movies across every movie section, with a poster and a known runtime. With several sections, ask each for its share of 40 by size, then shuffle | `SaverPool { generation, items }`, then one `SaverPoster { generation, item_id, image }` per poster |
| `LoadSaverArt { generation, item }` | The backdrop at 1920×1080, decoded off the UI thread, plus four small mosaics (16×9, 32×18, 64×36, 128×72, box-averaged) | `SaverArt { generation, item_id, backdrop, mosaics }` |

- **Keep these images apart from `UiState.posters` and `backdrops`.** A screensaver running overnight must not push the Library's posters out of its cache. The saver holds one pool of posters and **at most two backdrops** (now and next), and drops everything when it closes.
- At most 4 downloads at once, like `fetch_posters`. Posters at about 300×450 (*default*): enough for Stack's blocks and the poster cases, and small enough for a pool of 40.
- `generation` goes up each time the screensaver opens. Ignore events from an older one.
- Load a new pool every 60 minutes. Swap it in at a natural break: next round (B), an empty or just-cleared well (C).
- Remember the last 200 movie ids shown in B this session and skip them, so nights don't repeat. Jason's library has over 2000 titles, so this won't run dry. As a safety net, if every movie in a pool is skipped, use the pool anyway.

### 3.2 When Plex is missing or slow

| Case | Show |
|---|---|
| Pool not here yet | A: from data already loaded. B: the panel with `Finding a movie…`. C: empty well and the clock. D needs no Plex data |
| Plex offline, no library, or no movies | A if there's an Up Next title; otherwise D |
| A poster or backdrop fails | Skip that movie |

The screensaver must never show an error or a blank screen.

### 3.3 The `Saver` global

One Slint global filled from `saver/mod.rs`. Use persistent `VecModel`s and change only the rows that changed. Shared fields: `time` (`6:09`), `ampm` (empty in 24 h), `date-line` (`Tuesday, December 15`), `weather-line` (`34° and cloudy`, plus the sleep timer). Each screensaver adds its own fields, listed in §4 to §6.

**Nothing runs while the screensaver is closed:** start timers in `start_ambient`, stop them and free images when `TvUi.ambient` goes false. It can be closed in several places (`tv_nav.rs` 213, 234, 249, 6462; `callbacks.rs` 292; `weather_alerts.rs` 252; `setup/mod.rs` 176), so use one `changed` handler on `TvUi.ambient` rather than editing each.

---

## 4. A · Now showing

![Now showing](A-now-showing.png)

Board: `Main`. Background `#0e1122`.

| Part | Content |
|---|---|
| Top left | Neon clock, Tilt Neon 270, `#ff7a59` |
| Top right | Plex server name (`#7fd8ff`), date, weather line (`#ffd98a`) |
| Board line 1 | Title in capitals, Oswald 600. Size from `marquee::title_px` so long titles shrink instead of being cut |
| Board line 2 | Movie: the cast names tvdash has (two at most). Episode: `S1 · E8 · Episode title` |
| Board line 3 | `marquee::out_by`: `Resume now, out by 7:37 PM`, or `Start now, out by 8:01 PM` |
| Poster cases | Two **Just added** (newest movies), two **Start watching** (the app's existing weekly picks) |
| Booth | `Paused at 24 min`, `1 h 28 m left`, `PG-13 · Mystery · 2019`. Not started: `Ready when you are`, then the full length. For an episode, use the show's rating, genre and year |

- **The end time uses the time left, not the full runtime.** Update it every minute.
- **Rotation:** the board shows Up Next for 60 s, then each of the two Just added movies from the poster cases for 30 s, then starts again. Change the text with a 250 ms fade.
- **Nothing in Up Next:** rotate Just added only.
- **Missing data:** leave out a missing line or booth part, never an empty separator. An empty case is hidden and the rest stay put.
- **Bulbs:** 98 circles in three groups. One timer at 600 ms dims one group at a time to 35 %. Don't animate each bulb.
- **Neon glow fallback (F2):** one soft radial-gradient rectangle behind the clock and one behind the server name.

---

## 5. B · Guess the movie

![Clues](B-guess-the-movie-clues.png)
![Reveal](B-guess-the-movie-reveal.png)

Boards: `GuessClue`, `GuessReveal`. Timing and letters come from `guess.rs`.

| Seconds | Picture | Clue card turned over | Letters |
|---|---|---|---|
| 0 | 16×9 blocks | Year | None |
| 15 | 32×18 | Genre | None |
| 30 | 64×36 | Length | First letter of each word |
| 45 | 128×72 | Rated | 2 more |
| 60 | 128×72 | Starring | 2 more (4 extra in all) |
| 75 to 95 | **Sharp** | All | Whole title, heading `It was…` |

- Draw mosaics with `image-rendering: pixelated`. The picture is 1920×1080 placed at y −220, with the panel from y 626.
- **Only movies where `guess::playable(title)` is true** and that have a backdrop, year and runtime. If rating, genre or star is missing, that card says `Not listed`.
- **Tiles:** 124×132 with a 12 gap and a 36 space between words. If the title is wider than 1760, shrink tile width, gap, word space and letter size together, down to 60 px wide with a 10 gap (24 letters fit). Punctuation is drawn without a tile.
- Top right counts down: `Next clue in 14 s`, `Answer in 9 s`, `Next movie in 20 s`.
- Load the next movie's art during the current round. If it isn't ready, hold the reveal until it is.
- Backdrops sometimes include the title as text. The mosaic hides it until the reveal, which is fine.

---

## 6. C · Stack and D · Bounce

### 6.1 C · Stack

![Playing](C-stack-playing.png)
![Rows cleared](C-stack-rows-cleared.png)

Boards: `Stack`, `StackClear`. Background `#07282d`. The engine is `stack.rs`.

> **Name and look:** call it **Stack** everywhere (code, Settings, changelog). It has its own board size, its own piece set (3 to 5 blocks) and poster art. Don't add another game's name, colours, logo or music.

| Setting | Value |
|---|---|
| Well | 12 × 19 blocks of 54 px, at x 690, y 27 |
| Piece size | `blocks_for(runtime)`: one block per half hour, 3 to 5 |
| Step | One `Game::step` every **400 ms**. No animation between steps |
| Clearing | When `full` isn't empty, draw cream bars (`#fff3d1`, 82 %) over those rows for 1.6 s, then step |
| Block art | `poster_clip` gives the source rectangle; use `source-clip-x/y/width/height` on `Image`, plus a 6 px light strip on top |
| Clock | Digits from 3×5 blocks of 42 px. With a two-digit hour use 33 px so it stays left of the well |
| Bottom left | `Falling now`, title, `1 h 52 min, so 4 blocks`. While clearing: `Cleared`, `3 rows`, `18 hours of movies` (rows × 6) |
| Right | `Next`, poster, title, length; then the number of rows cleared, with `rows cleared tonight` (`today` before 5 PM). Resets at midnight |

- Long titles: two lines at 64 px, then cut with `…`.
- Each opening starts a new game, because the movies are new too. Run 600 steps before the first draw so the well is already part full, and don't count those rows. Keep only the rows-cleared total between openings.
- If the stack reaches the top, the engine empties the well by itself.

### 6.2 D · Bounce

![Moving](D-bounce-moving.png)

Board: `Bounce` (ignore its time-and-title line, and ignore `BounceCorner`). Background `#050608`. The motion is `bounce.rs`.

> **Plain logo only.** Only the tvdash logo moves: the TV (drawn with `Path` and `Rectangle`) and `tvdash` in Archivo ExtraBold Italic 138, in one fixed orange, `#ff9f5a` (decided by Jason). No time, no movie title, no Plex data. Nothing changes when it hits a wall or a corner. It just bounces.

| Setting | Value |
|---|---|
| Block that moves | The TV and wordmark only, sized from the board without the text line under them. Call its size `w × h` |
| Position | `x = spot.x × (1920 − w)`, `y = spot.y × (1080 − h)` |
| Clock for `t` | `std::time::Instant` in Rust as `f64`. Don't use `animation-tick()`: it loses precision over a long night |
| Start | A random `t` from 0 to 900 s, so it doesn't start in the same place every time |

- `bounce.rs` is used as it is. Only `x` and `y` are read; `bounces` and `corners` are ignored.
- Move it with a 16 ms timer. If the CPU check in §10 is too high, try 33 ms and report which one you kept.
- The picker picture `thumbs/bounce.png` shows the old title line. Make a new one with only the logo (*default*).

### 6.3 Burn-in

D never stays still. For A and C, move everything by `Dash.screensaver-dx/dy` as today. For B, move only the panel's contents and the clock text, and draw the picture 16 px larger on each side so no edge shows.

---

## 7. Settings and setup

**Picker** (`clock_face_picker.slint`, `clock_face_rects()` at `tv_nav.rs:707`):

- Heading `SETTINGS › DISPLAY › SCREENSAVER`, title `Choose a screensaver`.
- Four cards in one row: **x = 160 + i × 410, y 400, 370 × 290**. Picture 342 × 192 (the PNGs from `thumbs/`), then the name and `✓ CURRENT`.
- **Back button** at x 160, y 740, 220 × 64 (*default*, to match the dashboard picker). It's tile 4; ↓ from any card reaches it.
- Pictures instead of live previews: four live screensavers at once would need Plex art and timers.
- Hint text: `OK Use this · ‹ › Pick · Back Cancel`.

**Everywhere else:**

| Place | Change |
|---|---|
| Settings › Display in Metro, PS5, Orbit, Float, Paper, GNOME, Blades | Row label becomes **Screensaver** (in each UI's own letter case), value = the name |
| Toast (`callbacks.rs:1587`) | `Screensaver · Stack` |
| First-run setup (`look.slint:205`, `FirstRun.face-pick`) | Label `Screensaver`, default `now-showing` |
| `examples/snapshot.rs:532` | The four new ids |

```rust
pub const FACES: [(&'static str, &'static str); 4] = [
    ("now-showing", "Now showing"),
    ("guess", "Guess the movie"),
    ("stack", "Stack"),
    ("bounce", "Bounce"),
];
```

`face()`, `face_label()` and `Default` fall back to `now-showing` / `Now showing`. Update the existing config test, and add one that each old id loads as `now-showing`.

---

## 8. Steam Deck and the Car dash

Control Deck always shows the Car dash while something plays, whatever face is chosen. Its startup animation also uses `DashGauge`. So **keep `car_dash.rs`, `car_dash.slint` and the `CarDash` global**, and keep refreshing them when the Deck layout is active.

- `deck/face_picker.slint`: list the four new ones, heading `TV SCREENSAVER`. Drop the "(Deck default)" text.
- Fix three Car dash bugs while you're here:

| Bug | Cause | Fix |
|---|---|---|
| Day theme never shows | Nothing calls `CarDash.set_day` | Set it from the weather's `is_day`; with no weather, use night |
| Rain light never turns on | Nothing calls `set_light_rain` | On when any of the next 8 hours has a 50 % or higher chance of rain |
| Alert light is blank | `icons.slint` has no `"alert"` icon, which the Deck startup also uses | Add a warning triangle |

---

## 9. Remove

1. `ui/shared/clock/faces.slint` and `timeline.slint`. Keep `theme.slint` and `label.slint`: the picker uses them.
2. In `clock_face.rs`: `FaceText`, `face_text`, `info_strip`, `day_fraction`, `marker_pos`, `set_night_band` and their tests. Keep `init`, `apply_face` and the night dim.
3. `ClockFace` fields that nothing uses any more.
4. The Car dash branch in `clock_screensaver.slint`.
5. `AmbientState` stays: A uses it, and so does the Car dash.

`clock.rs` refreshes the screensaver every second today. B needs that; A and C only need the minute. Update a field only when its text changes.

---

## 10. Commits and checks

1. `Screensavers: spec, boards and tested logic`
2. `Screensavers: saver module (stack, bounce, guess, marquee)`
3. `Plex: random movies and screensaver art`
4. `Screensaver: Now showing`
5. `Screensaver: Guess the movie`
6. `Screensaver: Stack`
7. `Screensaver: Bounce`
8. `Screensaver picker: four new screensavers, Back button; remove the old faces`
9. `Car dash: day theme, rain light, alert icon`
10. Version bump (**minor**), changelog and docs, per `GEMINI.md`

Until commit 8, add each new one to the end of `FACES` as it lands. The old picker has no room for more than five, so try them by setting `clock_face` under `[screensaver]` in `config.toml`.

```bash
cargo test -j 2 -p tvdash-core
cargo test -j 2 -p tvdash-media
cargo test -j 2 -p tvdash -- --test-threads=1
cargo run -j 2 -p tvdash --no-default-features --features ui-gnome -- --windowed --layout tv
```

Before the version bump, also run the final live test with default features (all seven TV UIs' Settings rows) and the Deck layout (Car dash, day theme, rain light, startup alert icon):

```bash
cargo run -j 2 -- --windowed --layout tv
cargo run -j 2 -- --windowed --layout deck
```

**Checks for Jason on the TV:**

1. Each screensaver opens from Preview, the Screensaver button and after 5 idle minutes on Home.
2. Any key, click or pointer move closes it, OK included, and nothing starts or opens. Moving the mouse with no button held closes it too. The OK or click that opened it doesn't close it straight away.
3. **A:** pause a movie partway. The end time equals now plus the time left.
4. **B:** watch one full round. The picture sharpens four times and the answer matches.
5. **C:** runs for an hour. Rows clear in twos and threes; posters line up across each piece.
6. **D:** watch it hit each of the four edges. It really touches them and doesn't change on a hit.
7. CPU with each one open for 2 minutes, and after closing (it should drop back). Put the numbers in the PR.
8. Leave one on overnight. Memory in the morning is close to where it started, and Library posters still load at once.
9. Turn the Plex server off and open each one: no error and no blank screen.
10. A config that says `clock_face = "car-dash"` opens on Now showing.
11. A severe-weather warning still closes the screensaver and shows the takeover.

---

## 11. Done when

- [ ] The picker shows exactly four screensavers in every TV UI, with a Back button.
- [ ] All four match their boards at 1080p and 4K, in 12 h and 24 h.
- [ ] No key opens a movie from the screensaver.
- [ ] The old faces' code is gone, and Control Deck's Car dash and startup still work.
- [ ] Timers stop and images are freed when the screensaver closes.

## Change log

| Date | Change |
|---|---|
| 2026-12-15 | Spec written. Jason kept all four, with Stack replacing a skyline idea; they replace the current faces; any key only goes back to the dashboard |
| 2026-12-15 | Bounce simplified: the plain tvdash logo bouncing off the edges. No movies, colour change or corner screen |
| 2026-12-15 | Review answers: a mouse move with no button held closes it (1 s grace after opening); Plex only, no Jellyfin; the 200-movie skip list stays (2000+ title library); rotation uses the two Just added posters; episode booth uses the show's details. Added poster size, section split, fixed Guess letter counts, and added the default-features and Deck live tests |
| 2026-12-18 | Control Deck and the Car dash were removed in v1.18.1 (see `docs/remove-paper-blades-deck/`) |
