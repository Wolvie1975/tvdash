# tvdash: trivia screensavers build spec for a coding agent (2026-12-18)

Three new **trivia screensavers** built from Plex data join the four that shipped in v1.18 (Now showing, Guess the movie, Stack, Bounce). Each one asks about something different from Guess the movie, which works from the picture.

| Id | Name | Asks about | What it is |
|---|---|---|---|
| `redacted` | **Redacted** | The plot | A typed case file: the Plex summary with names and title blacked out; bars lift one by one, then it's declassified |
| `first` | **Which came first?** | The year | Two posters from the library face off; the years drop in and the older one gets a gold ring |
| `thread` | **Common thread** | Cast, crew, collection or year | Three framed posters in a gallery; hints appear until a gold thread pins them together with the answer |

- **Design canvas:** https://claude.ai/artifact/Hz4WLeaLzwGyuRHDBMG5TM (rows **E**, **F**, **G**). Full-size pictures are next to this file; their markup is in [`concepts/`](concepts/). Titles, plot text, years and names in the boards are **sample data** (the Redacted summary is written for the board, not Plex's text).
- **Base:** `development` at `66cde59` (v1.18.0). **Branch:** `feature/trivia-screensavers`. Line numbers below are for `66cde59`.
- **Sizes** are px at 1920×1080, multiplied by `TvUi.u`. For any size not given here, read the board's markup.
- **Tested Rust is included** in [`rust/`](rust/): `redact.rs` (which words hide, when bars lift, wrapping to a monospace grid), `first.rs` (picking a fair pair, the answer words), `thread.rs` (finding three films that share something, hints, answer). 19 tests; use the files as they are.

| Picture | File |
|---|---|
| E · Redacted, a bar lifted | `E-redacted-clue.png` |
| E · Redacted, declassified | `E-redacted-reveal.png` |
| F · Which came first?, question | `F-which-came-first-question.png` |
| F · Which came first?, answer | `F-which-came-first-answer.png` |
| G · Common thread, hint 2 | `G-common-thread-hint.png` |
| G · Common thread, the thread | `G-common-thread-reveal.png` |
| Picker thumbnails (680 × 382) | `thumbs/redacted.png`, `thumbs/first.png`, `thumbs/thread.png` |

---

## 0. Decisions

Decided by Jason unless marked *default*.

| Topic | Decision |
|---|---|
| Which | **Redacted** and **Which came first?** from the first set; **Common thread** replaces the "Cast call" idea |
| The existing four | **Stay** as they are. This adds three; nothing is removed |
| Keys, triggers, skins | Exactly as the existing screensavers (`docs/new-screensaver/screensavers-build-spec.md` §0): any key, click or pointer move closes it, OK never opens a movie, same look in every dashboard UI, night dim on top, the app's clock zone and 12/24 h |
| Movies only | Yes, all three |
| Picker | Seven screensavers: **two rows of four** (§7) |
| "Streak" | *Default:* dropped (nobody is playing). Which came first? shows `Round n` instead |
| Rotated cards | The boards tilt the case file, evidence card and poster by 1–3°. *Default:* keep the tilt if Slint can rotate them (F5); otherwise draw them straight |

Follow `GEMINI.md`: **don't run cargo yourself.** Give Jason the commands in §10 and wait for the results.

---

## 1. Find first

Check these before writing code, and note the answers in this file.

| # | Question | Why |
|---|---|---|
| F1 | Do `Role` tags from `/library/sections/{key}/all?sort=random` carry the **character name** (`role` attribute) as well as the actor (`tag`)? | Redacted hides character names in the plot. If not, hide actor names only (the plot rarely names actors, so fewer bars, which `redact::build` handles) |
| F2 | Does the same list call return `Director`, `Collection` and `summary` for movies, or only in `items_by_keys`? | Common thread needs directors and collections; Redacted needs the summary |
| F3 | How many `Role` tags does the list call give per movie (usually 3)? | Common thread links on the top three billed (`thread.rs` takes three) |
| F4 | How often does a 120-movie pool contain a thread (3 films sharing an actor, director, collection or year)? Log it for a week of nights | Decides whether the pool size in §3.1 is enough |
| F5 | Can a Slint 1.18 `Rectangle` with children be rotated (`transform-rotation`), or only `Image`/`Text`? | The tilted cards (§0) |

---

## 2. Files

```text
assets/fonts/                         + SpecialElite (Apache 2.0), CourierPrime (+ Bold), Anton, DMSerifDisplay (+ Italic), with their licence texts
assets/screensavers/                  + redacted.png, first.png, thread.png (from thumbs/)
crates/app/src/saver/
├─ redact.rs  first.rs  thread.rs     NEW: copy from docs/trivia-screensavers/rust/
├─ mod.rs                             + the three faces (start, tick, pool, poster)
crates/app/ui/shared/saver/
├─ redacted.slint  first.slint  thread.slint   NEW
crates/app/ui/shared/clock_screensaver.slint   + the three faces
crates/app/ui/shared/clock_face_picker.slint   two rows, Back after the last card (§7)
crates/app/ui/state.slint             + Saver fields for the three faces (§4–§6)
crates/core/src/config.rs             FACES grows to seven
crates/core/src/models.rs             + MediaExtra.directors, collections, characters
crates/media/src/plex.rs              map Director, Collection and Role.role into MediaExtra
crates/core/src/events.rs             LoadSaverPool gains `size`
crates/app/src/controller.rs          pool size per face
crates/app/src/tv_nav.rs              clock_face_rects for two rows
```

Archivo is already bundled (Guess the movie, Bounce). All new fonts are on Google Fonts: Special Elite under Apache 2.0, the rest under the Open Font License.

| Font | Used by |
|---|---|
| Special Elite | E: clock, case title, typed lines |
| Courier Prime (400, 700) | E: the plot and the evidence card |
| Archivo (bundled) | E labels, F, G labels |
| Anton | F: years, VS, the gap |
| DM Serif Display (+ Italic) | G: heading, clock, placards, hints, answer |

---

## 3. Data

### 3.1 Pool

The three faces use the same random movie pool as Guess and Stack (`LoadSaverPool`, 60-minute refresh, generation numbers, last 200 ids skipped).

| Change | Detail |
|---|---|
| `LoadSaverPool { generation, size }` | `size` was a constant 40 (`SAVER_POOL_SIZE`). **Common thread asks for 120**, the others keep 40. `section_shares` already splits any size across sections |
| `MediaExtra` | Add `directors: Vec<String>`, `collections: Vec<String>`, `characters: Vec<String>` (from `Role.role`, same order as `cast`). Map them in `plex.rs` where `cast` and `genres` are mapped (~line 313); the `Media` struct already parses `Director`, `Collection` and `Role` (~line 1527) |
| Missing fields | `LoadSaverArt` already calls `items_by_keys` when `genres` or `cast` is empty. Do the same for a Redacted movie with no `summary`, and for Common thread when **every** pool movie has empty `directors` (F2) |
| Posters | `on_poster` (`saver/mod.rs` ~586) only keeps posters for `stack`. Keep them for `first` and `thread` too, for the movies on screen and the next round's. Redacted needs one poster, at its reveal |

Images stay in the saver's own small cache, never `UiState.posters`. At most the posters for the current and next round are held; everything is freed when the screensaver closes.

### 3.2 When Plex is missing or slow

| Case | E · Redacted | F · Which came first? | G · Common thread |
|---|---|---|---|
| Pool not here yet | Empty case file with only the header and `Retrieving files…` | Two empty poster frames, `Finding a pair…` | Three empty gold frames, `Hanging the gallery…` |
| No usable movie / pair / thread | Skip to the next movie; after the whole pool fails, the desk with the clock alone | Same, after the pool fails: the clock alone | Load a new pool (at most 3 times), then the empty gallery with `The gallery is rehanging…` and a retry in 10 min |
| A poster fails | Reveal without the clipped poster | Skip that pair | Skip that thread |

Never an error or a blank screen.

---

## 4. E · Redacted

![Clue](E-redacted-clue.png)
![Reveal](E-redacted-reveal.png)

Boards: `RedactedClue`, `RedactedReveal`. Logic: `redact.rs`.

**Look.** A desk (`radial-gradient` `#3A2F25` → `#1B1612`). Clock top-right in Special Elite 150 (`#E9E1CF`), the day line under it (`PM · Tuesday`, 34, `#C9BDA2`).

| Part | Where / how |
|---|---|
| Case file | Paper `#EFE7D4`, 1080 × 820 at (120, 150), tilted −1.2°, deep shadow, padding 60 / 70 |
| Header | `TVDASH · CASE FILE No. {year}-{4 digits from the item id}` Archivo 600 24, 6 px tracking, `#7A705F` |
| Title row | Before the reveal: one black bar 520 wide. At the reveal: the title in capitals, Special Elite 64, typed in at 30 letters a second, then `(year)` at 34 `#5A5246` |
| Rule | 3 px `#1A1A1A`, 26 px above and 28 below |
| Plot | Courier Prime 36 on a 62 px line, `#1A1A1A`, laid out by `redact::wrap(file, 43)`: each span at `x = col × 21.6 px`. Bars are `#151515`, 38 px tall, as wide as the hidden word, so **lifting never moves text**. A lifted word gets a `#F3DC62` highlight |
| Stamp | `CLASSIFIED` (`#B03A2E`, top-right of the card, −8°) before the reveal; `DECLASSIFIED` (`#C0392B`, bottom-right, −8°) at the reveal. Archivo 700 44, 6 px border, 6 px tracking |
| Footer | Special Elite 28 `#5A5246`: `Bar lifts in 9 s · 1 of 4 lifted`, then `Next file in 22 s` |
| Evidence card | `#E4DCC6`, 440 wide at (1300, 300), tilted 2°: `EVIDENCE` then YEAR, GENRE (two at most, `Mystery · Comedy`), LENGTH, RATED; unseen ones read `— sealed —` in `#A99F8B`. At the reveal it moves to (1300, 740) and becomes three lines: `2019 · 2 h 10 min`, `Mystery · PG-13`, the first two cast names |
| Poster | Reveal only: 300 × 450 at (1240, 250), tilted 3°, with a paper clip at the top |

**Round** (from `redact.rs`):

| Seconds | What changes |
|---|---|
| 0 | All names and the title hidden; evidence shows year and genre |
| 10, 20, 30, 40 | One **name group** lifts (all words of that person, everywhere in the text), in the order they first appear. Evidence adds length at 10 s and rating at 20 s |
| after the last lift (max 4) + 10 s | **Reveal**: title words lift, the title types in, the stamp changes, the poster clips on |
| + 20 s | Next movie |

- `redact::build(summary, title, names)`: `names` = characters (F1), then the top three cast, then directors, in that order. It returns `None` (skip the movie) when the summary is under 120 letters or fewer than two words would hide. Summaries are cut at a sentence end near 420 letters.
- Movies that need a summary over 120 letters, a year and a poster. Rating and genre may be missing (`— not listed —`).
- Fade each lift (bar opacity 1 → 0, highlight 0 → 1) over 300 ms. Reduce motion: switch at once.

---

## 5. F · Which came first?

![Question](F-which-came-first-question.png)
![Answer](F-which-came-first-answer.png)

Boards: `FirstClue`, `FirstReveal`. Logic: `first.rs`.

**Look.** Navy `#0C1029` with a soft pink radial in the middle. Archivo throughout, Anton for numbers. Clock top-right Archivo 700 130 + `PM` 40 `#FFD23F`; `Round n` (rounds since the screensaver opened) under it, 26 `#7F89C9`.

| Part | Question | Answer |
|---|---|---|
| Heading (80, 56) | `Which came out first?` Archivo 800 64 | `first::answer_heading`: `Alien came first` |
| Sub (80, 140) | `Answer in 6 s · both from your library` 30 `#FFD23F` | `Next pair in 12 s` |
| Posters | 400 × 600, radius 18, at x 320 and 1200, y 210; title under each (Archivo 700 40) | The older one: 10 px `#FFD23F` ring + glow and a `CAME FIRST` badge on its top edge; the newer one at 55 % |
| Years | `????` in Anton 120 `#2C3678` | Anton: the older 150 `#FFD23F`, the newer 120 `#9AA6E6` |
| Middle | 200 px `#FF5D73` disc with `VS` (Anton 92) and a 260 px countdown ring around it (`#2C3678` track, `#FFD23F` arc = `stage().ring`) | `first::gap_text` (`3 YEARS`, Anton 84), `apart` (30 `#AAB4EE`), a 320 × 6 gradient bar |

**Round:** 15 s question, 12 s answer (`first::ROUND_SECS` = 27). `first::pick(pool, round, recent)` gives a pair 1–25 years apart, never the same year, never a movie shown in the last 200; sides alternate each round. Years drop in with a 250 ms fall-and-fade; the ring and badge fade in 200 ms later. Reduce motion: no fall, no ring sweep (the ring shows full, then empty).

---

## 6. G · Common thread

![Hint](G-common-thread-hint.png)
![Thread](G-common-thread-reveal.png)

Boards: `ThreadClue`, `ThreadReveal`. Logic: `thread.rs`.

**Look.** A gallery wall (`#3A2A22` → `#2B1F19` → `#1C1410`), a skirting line at y 890 (6 px `#5A4233`), a soft warm spotlight above each frame. Heading `What links these three?` DM Serif Display 68 `#F4ECDC` at (80, 60); sub at (82, 150) Archivo 600 28 `#E3B866` (`Answer in 14 s`, then `Next gallery in 18 s`). Clock top-right DM Serif Display 130 + `PM · TUESDAY` Archivo 600 24, 5 px tracking, `#A8977A`.

| Part | Where / how |
|---|---|
| Frames | Three, 400 wide at x 250, 760, 1270, y 236, **oldest left** (`thread.films` is sorted). Gold frame (gradient `#C9A15A` → `#8A6A2E`, 22 px), mat `#F1EAD8` (16 px), poster 324 × 486 |
| Placards | 300 wide, 22 px under each frame, `#EFE6CF`: title DM Serif Display 30, year Archivo 600 20 `#7A6A52` |
| Hint (y 952, centred, 1000 wide) | `HINT n OF 3` Archivo 700 24, 8 px tracking, `#A8977A`; the hint in DM Serif Display Italic 56 `#F4ECDC` |
| Reveal | A gold thread (5 px `#E3B866`) hangs from a pin on each frame top, sagging between them; `THE THREAD` (`#E3B866`) and `thread::answer` (`All three star Oscar Isaac`, DM Serif Display 72) replace the hint |

**Round:** three hints 15 s each (hint 1 shows at once), reveal 18 s (`thread::ROUND_SECS` = 63).

- `thread::find(pool, recent)` picks three films that share an **actor** (top three billed), else a **director**, else a **collection**, else a **release year**, skipping values used tonight (`recent`, keep the last 30). Ties go to the value shared by the most films; the three oldest are shown.
- `thread::hints` gives three hints, vaguest first (`It's a person` → `It's someone in front of the camera` → `Their initials are O. I.`).
- The thread draws in left to right over 600 ms; the answer fades up after it. Reduce motion: both appear at once.

---

## 7. Picker: seven screensavers

`clock_face_picker.slint` and `tv_nav.rs::clock_face_rects` (line 707) assume one row of four and put **Back at tile 4**. With seven:

| Thing | Change |
|---|---|
| Cards | Two rows of four, 370 × 290: `x = 160 + col × 410`, `y = 300 + row × 330` (row 0 at y 300, row 1 at y 630) |
| Back | Tile **`FACES.len()`** (7), at (160, 960), 220 × 64. Replace the hard-coded `4` in the slint (`TvUi.focused-tile == 4`, line 83) and the rect comment |
| Heading | Move up 100 px (`SETTINGS › DISPLAY › SCREENSAVER` to y 100, title to y 132) |
| Hint text | `OK Use this · ‹ › Pick · Back Cancel` to y 1036 |
| Keys | ‹ › move along a row and wrap to the next; ▲ ▼ move between rows (same column, or the last card of row 2); ▼ from row 2 goes to Back |
| Order | `now-showing`, `guess`, `stack`, `bounce`, `redacted`, `first`, `thread` |

```rust
pub const FACES: [(&'static str, &'static str); 7] = [
    ("now-showing", "Now showing"),
    ("guess", "Guess the movie"),
    ("stack", "Stack"),
    ("bounce", "Bounce"),
    ("redacted", "Redacted"),
    ("first", "Which came first?"),
    ("thread", "Common thread"),
];
```

Anything else that lists the faces follows `FACES` (Settings rows, the toast, first-run setup, `examples/snapshot.rs`). Add a config test that each new id round-trips.

---

## 8. The `Saver` global

Add only what each face needs (persistent `VecModel`s, change only rows that change):

| Face | Fields |
|---|---|
| Redacted | `case-no`, `title-typed`, `year`, `revealed`, `lines: [[{col, text, bar: bool, lifted: bool}]]`, `evidence: [{label, value, sealed}]`, `footer`, `poster` |
| Which came first? | `left/right: {title, year, poster, older: bool}`, `revealed`, `ring: float`, `heading`, `sub`, `round`, `gap` |
| Common thread | `films: [{title, year, poster}]`, `hint-no`, `hint`, `revealed`, `answer`, `sub` |

One 1 s timer drives all three (as Guess does); the clock fields stay shared.

---

## 9. Commits

1. `Trivia screensavers: spec, boards and tested logic`
2. `Plex: directors, collections and character names in MediaExtra`
3. `Saver pool: size per face`
4. `Screensaver: Redacted`
5. `Screensaver: Which came first?`
6. `Screensaver: Common thread`
7. `Screensaver picker: two rows, seven screensavers`
8. Version bump (**minor**), changelog and docs, per `GEMINI.md`

## 10. Checks

```bash
cargo test -j 2 -p tvdash-core
cargo test -j 2 -p tvdash-media
cargo test -j 2 -p tvdash -- --test-threads=1
cargo run -j 2 -p tvdash --no-default-features --features ui-gnome -- --windowed --layout tv
```

**For Jason on the TV:**

1. Each new screensaver opens from Preview, the Screensaver button and after 5 idle minutes on Home; any key closes it and nothing opens.
2. **Redacted:** watch one file. Bars lift in text order without moving any words; the title types in; the stamp and poster appear.
3. **Which came first?:** five rounds. Never the same year, never a repeat; the older film always gets the ring.
4. **Common thread:** an hour. Threads vary (not all years); the three frames are oldest-left; hints match the answer.
5. The picker shows seven cards in two rows; ▲ ▼ ‹ › and Back behave as §7.
6. CPU with each open for 2 minutes, and after closing. Memory after a night is close to where it started.
7. Plex off: each shows its waiting state, never an error.

## 11. Done when

- [ ] Seven screensavers in the picker of every TV UI, two rows, Back after the last.
- [ ] The three new ones match their boards at 1080p and 4K, in 12 h and 24 h.
- [ ] `redact.rs`, `first.rs`, `thread.rs` are used unchanged and their tests pass.
- [ ] Timers stop and images are freed when the screensaver closes.
- [ ] Reduce motion: no typing, falling, sweeping or drawing animations; every state still shows.

## Change log

| Date | Change |
|---|---|
| 2026-12-18 | Spec written. Jason picked Redacted and Which came first?; Common thread replaced the Cast call idea |
